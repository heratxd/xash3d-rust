//! Port of `xash3d/engine/common/identification.c` (723 lines): unique-id
//! generation based on a 64-bit one-hash bloom filter over hardware serials
//! (CPU serial, disk CIDs, network MACs, WMIC output on Windows), persisted
//! XOR-masked in system/game `.xash_id` files, with an MD5 hex digest.
//!
//! The original file is *not* about game-directory detection; it ports the
//! actual C logic. Two upstream quirks are preserved verbatim and documented
//! (see `SUMMARY.md`):
//!
//! * `ID_VerifyHEX` has `while (*hex++)` with the body reading `*hex`, so the
//!   first character is never examined.
//! * `ID_ValidateNetDevice` requires a device name to match *both* the
//!   `"ccmni"` (6 incl. NUL) and `"ifb"` (4 incl. NUL) prefixes via
//!   `Q_strnicmp(...) || Q_strnicmp(...)`, which is impossible, so it always
//!   returns `false` and net devices never contribute to the raw id.
//!
//! Filesystem/console/platform deps are behind local traits (`IdFs`,
//! `RawIdSources`); `StdFs` is the real `std::fs` implementation. Windows
//! registry/WMIC-process execution and Android/iOS helpers are stubs fed
//! through `RawIdSources` text instead of spawning processes.

use std::collections::HashMap;

// ---------------------------------------------------------------------------
// Constants (identification.c / common.h)
// ---------------------------------------------------------------------------

/// `bf64_mask` — bloom index mask (6 low bits of each CRC chunk).
pub const BF64_MASK: u64 = (1 << 6) - 1;
/// `MAXBITS_GEN`: generation stops once the filter weight reaches this.
pub const MAXBITS_GEN: u32 = 30;
/// `MAXBITS_CHECK`: stored ids heavier than this are rejected outright.
pub const MAXBITS_CHECK: u32 = MAXBITS_GEN + 6;
/// `SYSTEM_XOR_MASK`: mask for the per-system (home-dir) `.xash_id`.
pub const SYSTEM_XOR_MASK: u64 = 0x1033_1c2d_ce4c_91db;
/// `GAME_XOR_MASK`: mask for the per-game (working dir) `.xash_id`.
pub const GAME_XOR_MASK: u64 = 0x7ffc_48fb_ac17_11f1;
/// `MAX_STRING` (common.h): size of `id_customid`, incl. NUL terminator.
pub const MAX_STRING: usize = 256;
/// `BloomFilter_Process` rejects `size <= 0 || size > 512`.
pub const BLOOM_MAX_SIZE: usize = 512;
/// Bytes read from a serial file by `ID_ProcessFile` (`buffer[256]`, 255 read).
pub const SERIAL_FILE_READ_LEN: usize = 255;
/// Bytes read from `/proc/cpuinfo` (`buffer[1024]`, 1023 read).
pub const CPUINFO_READ_LEN: usize = 1023;

/// `bloomfilter` console command (`ID_BloomFilter_f`).
pub const CMD_BLOOMFILTER: &str = "bloomfilter";
/// `verifyhex` console command (`ID_VerifyHEX_f`).
pub const CMD_VERIFYHEX: &str = "verifyhex";
/// `testcpuinfo` console command (`ID_TestCPUInfo_f`, Linux only in C).
pub const CMD_TESTCPUINFO: &str = "testcpuinfo";

/// `/proc/cpuinfo` path used by `ID_ProcessCPUInfo`.
pub const PROC_CPUINFO_PATH: &str = "/proc/cpuinfo";
/// `/sys/class/net` prefix used by the net-device helpers.
pub const SYS_CLASS_NET_PREFIX: &str = "/sys/class/net";
/// `/sys/block` prefix used for disk CIDs.
pub const SYS_BLOCK_PREFIX: &str = "/sys/block";
/// Postfix appended per block device (`device/cid`).
pub const BLOCK_CID_POSTFIX: &str = "device/cid";
/// Postfix appended per net device (`address`).
pub const NET_ADDRESS_POSTFIX: &str = "address";

/// Windows WMIC command for physical-media serials (`ID_GenerateRawId`).
pub const WMIC_PHYSICALMEDIA_CMD: &str = "wmic path win32_physicalmedia get SerialNumber ";
/// Windows WMIC command for BIOS serial (`ID_GenerateRawId`).
pub const WMIC_BIOS_CMD: &str = "wmic bios get serialnumber ";

pub type BloomFilter = u64;

// ---------------------------------------------------------------------------
// CRC32 (crclib.c semantics, as used by BloomFilter_Process):
// init 0xFFFFFFFF, process buffer, *no* final XOR (unlike CRC32_Final users).
// ---------------------------------------------------------------------------

const fn build_crc32_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
}

static CRC32_TABLE: [u32; 256] = build_crc32_table();

/// Raw CRC state after `CRC32_Init` + `CRC32_ProcessBuffer`, without the
/// final `^ 0xFFFFFFFF` that `CRC32_Final` would apply. Byte-wise loop,
/// equivalent to the word-at-a-time version in crclib.c on little-endian.
pub fn crc32_raw(buffer: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &ch in buffer {
        let idx = ((crc ^ ch as u32) & 0xFF) as usize;
        crc = CRC32_TABLE[idx] ^ (crc >> 8);
    }
    crc
}

// ---------------------------------------------------------------------------
// Bloom filter (BloomFilter_*)
// ---------------------------------------------------------------------------

/// `BloomFilter_Process(buffer, size)`: `0` for empty/overlong input,
/// otherwise folds each 6-bit chunk of the raw CRC into a 64-bit mask.
pub fn bloom_filter_process(buffer: &[u8]) -> u64 {
    if buffer.is_empty() || buffer.len() > BLOOM_MAX_SIZE {
        return 0;
    }
    let mut crc = crc32_raw(buffer);
    let mut value: u64 = 0;
    while crc != 0 {
        value |= 1u64 << ((crc as u64) & BF64_MASK);
        crc >>= 6;
    }
    value
}

/// Sized variant mirroring the C `(buffer, size)` pair. Sizes outside
/// `1..=512` yield 0; a size past the slice is clamped (C would read on).
pub fn bloom_filter_process_sized(buffer: &[u8], size: usize) -> u64 {
    if size == 0 || size > BLOOM_MAX_SIZE {
        return 0;
    }
    bloom_filter_process(&buffer[..size.min(buffer.len())])
}

/// `BloomFilter_ProcessStr`: C-string length, i.e. stops at the first NUL.
pub fn bloom_filter_process_str(buffer: &str) -> u64 {
    let bytes = buffer.as_bytes();
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    bloom_filter_process(&bytes[..end])
}

/// `BloomFilter_Weight`: population count of the 64-bit filter.
pub fn bloom_filter_weight(value: BloomFilter) -> u32 {
    value.count_ones()
}

/// `BloomFilter_ContainsString`: `(filter & value) == value`.
/// Note this is trivially true when `value == 0`, exactly as in C.
pub fn bloom_filter_contains_string(filter: BloomFilter, s: &str) -> bool {
    let value = bloom_filter_process_str(s);
    (filter & value) == value
}

/// Combination loop of the `bloomfilter` console command (`ID_BloomFilter_f`
/// over `argv[1..]`). Returns `(weight, value)`.
pub fn bloom_filter_from_args(args: &[&str]) -> (u32, u64) {
    let mut value: u64 = 0;
    for a in args {
        value |= bloom_filter_process_str(a);
    }
    (bloom_filter_weight(value), value)
}

/// `"%d %016llX\n"` output of `ID_BloomFilter_f`.
pub fn bloom_filter_command_output(args: &[&str]) -> String {
    let (weight, value) = bloom_filter_from_args(args);
    format!("{} {:016X}\n", weight, value)
}

// ---------------------------------------------------------------------------
// ID_VerifyHEX — fake-serial heuristic, first-char bug preserved.
// ---------------------------------------------------------------------------

fn hex_digit_value(ch: u8) -> Option<u32> {
    // Q_tolower first: A-F fold onto a-f.
    let ch = ch.to_ascii_lowercase();
    match ch {
        b'a'..=b'f' => Some((ch - b'a' + 10) as u32),
        b'0'..=b'9' => Some((ch - b'0') as u32),
        _ => None,
    }
}

/// `ID_VerifyHEX` on raw bytes. Faithful translation of
/// `while (*hex++) { ch = tolower(*hex); ... }`: index 0 is skipped, the
/// terminating NUL is "processed" (ignored) and ends the scan. Non-hex
/// bytes are ignored without resetting `prev`.
pub fn verify_hex_bytes(hex: &[u8]) -> bool {
    let mut chars: u32 = 0;
    let mut prev: u8 = 0;
    let mut monotonic = true;
    for &raw in hex.iter().skip(1) {
        if raw == 0 {
            break;
        }
        let ch = raw.to_ascii_lowercase();
        if let Some(v) = hex_digit_value(ch) {
            if prev != 0 && ((ch as i16 - prev as i16) < -1 || (ch as i16 - prev as i16) > 1) {
                monotonic = false;
            }
            chars |= 1 << v;
            prev = ch;
        }
    }
    if monotonic {
        return false;
    }
    // C returns true as soon as the third distinct class bit is seen.
    chars.count_ones() > 2
}

/// `ID_VerifyHEX(const char *)`.
pub fn verify_hex(hex: &str) -> bool {
    verify_hex_bytes(hex.as_bytes())
}

/// `ID_VerifyHEX_f` output for one argument: `"Good\n"` / `"Bad\n"`.
pub fn verify_hex_command_output(hex: &str) -> &'static str {
    if verify_hex(hex) {
        "Good\n"
    } else {
        "Bad\n"
    }
}

// ---------------------------------------------------------------------------
// Filesystem abstraction
// ---------------------------------------------------------------------------

/// Local FS surface used by identification.c: existence, byte reads,
/// directory listing (names only, as `readdir`), and byte writes for the
/// `.xash_id` persistence done by `ID_Init`.
pub trait IdFs {
    fn exists(&self, path: &str) -> bool {
        self.read_bytes(path).is_some() || !self.list_dir(path).is_empty()
    }
    fn read_bytes(&self, path: &str) -> Option<Vec<u8>>;
    /// Entry names of `prefix` (excluding `.`/`..` is the caller's job,
    /// but `open/read_dir` semantics never yield them anyway).
    fn list_dir(&self, prefix: &str) -> Vec<String>;
    /// Default: read-only FS (the Linux generators never write).
    fn write_bytes(&mut self, _path: &str, _data: &[u8]) -> bool {
        false
    }
}

/// Real implementation on top of `std::fs`.
#[derive(Debug, Clone, Copy, Default)]
pub struct StdFs;

impl IdFs for StdFs {
    fn exists(&self, path: &str) -> bool {
        std::path::Path::new(path).exists()
    }
    fn read_bytes(&self, path: &str) -> Option<Vec<u8>> {
        std::fs::read(path).ok()
    }
    fn list_dir(&self, prefix: &str) -> Vec<String> {
        // C: `opendir` failure is not fatal — caller just sees no entries.
        let rd = match std::fs::read_dir(prefix) {
            Ok(rd) => rd,
            Err(_) => return Vec::new(),
        };
        let mut out = Vec::new();
        for entry in rd.flatten() {
            out.push(entry.file_name().to_string_lossy().into_owned());
        }
        out
    }
    fn write_bytes(&mut self, path: &str, data: &[u8]) -> bool {
        // Like fopen("w"): parents are *not* created, so callers can fall
        // through to the next candidate path on failure.
        std::fs::write(path, data).is_ok()
    }
}

/// In-memory FS for tests / embedding: exact-path byte files plus
/// explicit directory listings keyed by prefix.
#[derive(Debug, Clone, Default)]
pub struct MemFs {
    files: HashMap<String, Vec<u8>>,
    dirs: HashMap<String, Vec<String>>,
}

impl MemFs {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn insert_file(&mut self, path: &str, data: impl Into<Vec<u8>>) -> &mut Self {
        self.files.insert(path.to_string(), data.into());
        self
    }
    pub fn insert_dir(&mut self, prefix: &str, entries: Vec<String>) -> &mut Self {
        self.dirs.insert(prefix.to_string(), entries);
        self
    }
}

impl IdFs for MemFs {
    fn exists(&self, path: &str) -> bool {
        self.files.contains_key(path) || self.dirs.contains_key(path)
    }
    fn read_bytes(&self, path: &str) -> Option<Vec<u8>> {
        self.files.get(path).cloned()
    }
    fn list_dir(&self, prefix: &str) -> Vec<String> {
        self.dirs.get(prefix).cloned().unwrap_or_default()
    }
    fn write_bytes(&mut self, path: &str, data: &[u8]) -> bool {
        self.files.insert(path.to_string(), data.to_vec());
        true
    }
}

// ---------------------------------------------------------------------------
// Serial collection over the FS (Linux branches of identification.c)
// ---------------------------------------------------------------------------

/// `ID_ProcessFile`: read up to 255 bytes, require `ID_VerifyHEX`, OR the
/// bloom of the bytes actually read (size = bytes read, NULs included).
pub fn process_file<F: IdFs>(fs: &F, value: &mut BloomFilter, path: &str) -> bool {
    let Some(mut data) = fs.read_bytes(path) else {
        return false;
    };
    data.truncate(SERIAL_FILE_READ_LEN);
    if data.is_empty() {
        return false;
    }
    if !verify_hex_bytes(&data) {
        return false;
    }
    *value |= bloom_filter_process(&data);
    true
}

/// `ID_ProcessCPUInfo` (Linux): read up to 1023 bytes of `/proc/cpuinfo`,
/// take the text after the first `"Serial"` (6 chars, colon included in the
/// slice), up to newline; verify and fold it in.
pub fn process_cpu_info<F: IdFs>(fs: &F, value: &mut BloomFilter) -> bool {
    process_cpu_info_at(fs, PROC_CPUINFO_PATH, value)
}

/// Path-parameterised form of [`process_cpu_info`] (the C path is fixed).
pub fn process_cpu_info_at<F: IdFs>(fs: &F, path: &str, value: &mut BloomFilter) -> bool {
    let Some(mut data) = fs.read_bytes(path) else {
        return false;
    };
    data.truncate(CPUINFO_READ_LEN);
    if data.is_empty() {
        return false;
    }
    let Some(pos) = find_subslice(&data, b"Serial") else {
        return false;
    };
    let start = pos + 6;
    let end = data[start..]
        .iter()
        .position(|&b| b == b'\n')
        .map(|p| start + p)
        .unwrap_or(data.len());
    let slice = &data[start..end];
    if !verify_hex_bytes(slice) {
        return false;
    }
    *value |= bloom_filter_process(slice);
    true
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// Case-insensitive equality of the first `n` bytes, NUL-padded, mirroring
/// `Q_strnicmp(s, pat, sizeof(pat))` where `sizeof` includes the terminator.
fn strnicmp_eq(s: &str, pat: &str, n: usize) -> bool {
    let sb = s.as_bytes();
    let pb = pat.as_bytes();
    for i in 0..n {
        let a = sb.get(i).copied().unwrap_or(0).to_ascii_lowercase();
        let b = pb.get(i).copied().unwrap_or(0).to_ascii_lowercase();
        if a != b {
            return false;
        }
    }
    true
}

/// C `Q_atoi`: skip whitespace, optional sign, leading decimal digits.
pub fn atoi_bytes(data: &[u8]) -> i32 {
    let mut i = 0;
    while i < data.len() && matches!(data[i], b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) {
        i += 1;
    }
    let mut neg = false;
    if i < data.len() && (data[i] == b'-' || data[i] == b'+') {
        neg = data[i] == b'-';
        i += 1;
    }
    let mut v: i64 = 0;
    let mut any = false;
    while i < data.len() && data[i].is_ascii_digit() {
        any = true;
        v = v.saturating_mul(10).saturating_add((data[i] - b'0') as i64);
        i += 1;
    }
    if !any {
        return 0;
    }
    if neg {
        v = -v;
    }
    v.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// `ID_ValidateNetDevice` — **verbatim, including the upstream bug**:
///
/// ```c
/// if( Q_strnicmp( dev, "ccmni", sizeof( "ccmni" ) ) ||
///     Q_strnicmp( dev, "ifb",   sizeof( "ifb" ) ) )
///     return false;
/// ```
///
/// Passing requires *both* prefix comparisons (widths 6 and 4, NUL
/// included) to be equal, which no device name satisfies, so this always
/// returns `false` before ever reading `addr_assign_type`. The file check
/// is kept below for a future upstream fix; net devices therefore never
/// contribute to the id (see SUMMARY.md NEEDS).
pub fn validate_net_device<F: IdFs>(fs: &F, dev: &str) -> bool {
    if !strnicmp_eq(dev, "ccmni", 6) || !strnicmp_eq(dev, "ifb", 4) {
        return false;
    }
    let path = format!("{}/{}/addr_assign_type", SYS_CLASS_NET_PREFIX, dev);
    if let Some(data) = fs.read_bytes(&path) {
        if atoi_bytes(&data) != 0 {
            return false;
        }
    }
    true
}

fn skipped_entry(name: &str) -> bool {
    name == "." || name == ".."
}

/// `ID_ProcessNetDevices` (Linux): fold each validated device's
/// `address` file in until the filter weight reaches `MAXBITS_GEN`.
/// (Always 0 today because `validate_net_device` never passes — faithful.)
pub fn process_net_devices<F: IdFs>(fs: &F, value: &mut BloomFilter) -> i32 {
    let mut count: i32 = 0;
    for entry in fs.list_dir(SYS_CLASS_NET_PREFIX) {
        if bloom_filter_weight(*value) >= MAXBITS_GEN {
            break;
        }
        if skipped_entry(&entry) || !validate_net_device(fs, &entry) {
            continue;
        }
        let path = format!("{}/{}/{}", SYS_CLASS_NET_PREFIX, entry, NET_ADDRESS_POSTFIX);
        if process_file(fs, value, &path) {
            count += 1;
        }
    }
    count
}

/// `ID_CheckNetDevices` (Linux): how many validated devices' address
/// filters are fully contained in `value`.
pub fn check_net_devices<F: IdFs>(fs: &F, value: BloomFilter) -> u32 {
    let mut count: u32 = 0;
    for entry in fs.list_dir(SYS_CLASS_NET_PREFIX) {
        if skipped_entry(&entry) || !validate_net_device(fs, &entry) {
            continue;
        }
        let path = format!("{}/{}/{}", SYS_CLASS_NET_PREFIX, entry, NET_ADDRESS_POSTFIX);
        let mut filter: BloomFilter = 0;
        if process_file(fs, &mut filter, &path) {
            count += ((value & filter) == filter) as u32;
        }
    }
    count
}

/// `ID_ProcessFiles` (`#ifndef _WIN32`): fold `<prefix>/<entry>/<postfix>`
/// for each directory entry until the weight reaches `MAXBITS_GEN`.
pub fn process_files<F: IdFs>(fs: &F, value: &mut BloomFilter, prefix: &str, postfix: &str) -> i32 {
    let mut count: i32 = 0;
    for entry in fs.list_dir(prefix) {
        if bloom_filter_weight(*value) >= MAXBITS_GEN {
            break;
        }
        if skipped_entry(&entry) {
            continue;
        }
        let path = format!("{}/{}/{}", prefix, entry, postfix);
        if process_file(fs, value, &path) {
            count += 1;
        }
    }
    count
}

/// `ID_CheckFiles`: count entries whose per-file filter is a subset of
/// `value` (fresh temp filter per entry, reset on each successful read).
pub fn check_files<F: IdFs>(fs: &F, value: BloomFilter, prefix: &str, postfix: &str) -> u32 {
    let mut count: u32 = 0;
    for entry in fs.list_dir(prefix) {
        if skipped_entry(&entry) {
            continue;
        }
        let path = format!("{}/{}/{}", prefix, entry, postfix);
        let mut filter: BloomFilter = 0;
        if process_file(fs, &mut filter, &path) {
            count += ((value & filter) == filter) as u32;
        }
    }
    count
}

// ---------------------------------------------------------------------------
// Windows WMIC text handling (process execution stubbed)
// ---------------------------------------------------------------------------

/// `ID_ProcessWMIC` over already-captured WMIC output: first whitespace
/// token is the header and is skipped (the `COM_ParseFile` header call),
/// each remaining token passing `ID_VerifyHEX` is folded in (as a string).
pub fn process_wmic_text(value: &mut BloomFilter, output: &str) -> i32 {
    let mut count: i32 = 0;
    for token in output.split_whitespace().skip(1) {
        if !verify_hex(token) {
            continue;
        }
        *value |= bloom_filter_process_str(token);
        count += 1;
    }
    count
}

/// `ID_CheckWMIC` over already-captured WMIC output.
pub fn check_wmic_text(value: BloomFilter, output: &str) -> u32 {
    let mut count: u32 = 0;
    for token in output.split_whitespace().skip(1) {
        if !verify_hex(token) {
            continue;
        }
        let filter = bloom_filter_process_str(token);
        count += ((filter & value) == filter) as u32;
    }
    count
}

// ---------------------------------------------------------------------------
// Platform sources that cannot be read through the FS (Android/iOS/WMIC)
// ---------------------------------------------------------------------------

/// Non-FS id sources. In C these come from `Android_GetAndroidID()`,
/// `IOS_GetUDID()` and running WMIC; here the caller supplies the values
/// (or captured WMIC stdout), keeping this crate free of process spawning.
#[derive(Debug, Clone, Default)]
pub struct RawIdSources {
    pub android_id: Option<String>,
    pub ios_udid: Option<String>,
    /// Captured outputs of [`WMIC_PHYSICALMEDIA_CMD`] / [`WMIC_BIOS_CMD`].
    pub wmic_outputs: Vec<String>,
}

// ---------------------------------------------------------------------------
// Raw id generation / checking (`ID_GenerateRawId` / `ID_CheckRawId`)
// ---------------------------------------------------------------------------

/// Linux composition of `ID_GenerateRawId` (no Android/iOS/WMIC):
/// CPU info, then `/sys/block/*/device/cid`, then net devices.
pub fn generate_raw_id<F: IdFs>(fs: &F) -> BloomFilter {
    generate_raw_id_with_sources(fs, &RawIdSources::default())
}

/// `ID_GenerateRawId` with injectable platform sources. Order follows C:
/// Android id, CPU info, block CIDs, net devices (Linux); iOS UDID and
/// WMIC outputs are applied afterwards (mutually exclusive in C builds).
pub fn generate_raw_id_with_sources<F: IdFs>(fs: &F, sources: &RawIdSources) -> BloomFilter {
    let mut value: BloomFilter = 0;
    if let Some(android_id) = &sources.android_id {
        if verify_hex(android_id) {
            value |= bloom_filter_process_str(android_id);
        }
    }
    if process_cpu_info(fs, &mut value) {
        // count only, as in C
    }
    process_files(fs, &mut value, SYS_BLOCK_PREFIX, BLOCK_CID_POSTFIX);
    process_net_devices(fs, &mut value);
    if let Some(udid) = &sources.ios_udid {
        value |= bloom_filter_process_str(udid);
    }
    for output in &sources.wmic_outputs {
        process_wmic_text(&mut value, output);
    }
    value
}

/// Leaf of `ID_CheckRawId`'s Linux composition: net, block files, CPU.
/// (Android/iOS/WMIC branches live in [`check_raw_id_with_sources`].)
pub fn check_raw_id<F: IdFs>(fs: &F, filter: BloomFilter) -> u32 {
    check_raw_id_with_sources(fs, filter, &RawIdSources::default())
}

/// `ID_CheckRawId`: count of current hardware serials whose bloom filter
/// is fully contained in `filter`. Order: Android, net, files, CPU,
/// iOS, WMIC — as in C.
pub fn check_raw_id_with_sources<F: IdFs>(fs: &F, filter: BloomFilter, sources: &RawIdSources) -> u32 {
    let mut count: u32 = 0;
    if let Some(android_id) = &sources.android_id {
        if verify_hex(android_id) {
            let v = bloom_filter_process_str(android_id);
            count += ((filter & v) == v) as u32;
        }
    }
    count += check_net_devices(fs, filter);
    count += check_files(fs, filter, SYS_BLOCK_PREFIX, BLOCK_CID_POSTFIX);
    let mut value: BloomFilter = 0;
    if process_cpu_info(fs, &mut value) {
        count += ((filter & value) == value) as u32;
    }
    if let Some(udid) = &sources.ios_udid {
        let v = bloom_filter_process_str(udid);
        count += ((filter & v) == v) as u32;
    }
    for output in &sources.wmic_outputs {
        count += check_wmic_text(filter, output);
    }
    count
}

/// `ID_Check` logic on a bare value: returns the id unchanged when it
/// still validates, else 0. Rejects weight > `MAXBITS_CHECK`; otherwise
/// requires at least `weight >> 2` (min 1) matching hardware serials.
pub fn check_id_value<F: IdFs>(fs: &F, id: BloomFilter) -> BloomFilter {
    check_id_value_with_sources(fs, id, &RawIdSources::default())
}

/// [`check_id_value`] with injectable platform sources.
pub fn check_id_value_with_sources<F: IdFs>(
    fs: &F,
    id: BloomFilter,
    sources: &RawIdSources,
) -> BloomFilter {
    let weight = bloom_filter_weight(id);
    let mut mincount = weight >> 2;
    if mincount < 1 {
        mincount = 1;
    }
    if weight > MAXBITS_CHECK {
        return 0;
    }
    if check_raw_id_with_sources(fs, id, sources) < mincount {
        return 0;
    }
    id
}

// ---------------------------------------------------------------------------
// Hex id persistence (`%016llX` scan/format, XOR masks)
// ---------------------------------------------------------------------------

/// Emulates `sscanf(text, "%016llX", &id)`: skips leading whitespace,
/// accepts an optional sign and `0x` prefix, consumes at most 16 input
/// characters (sign/prefix included in the width), needs >= 1 hex digit.
pub fn parse_hex_id(text: &[u8]) -> Option<u64> {
    let mut i = 0usize;
    while i < text.len() && matches!(text[i], b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) {
        i += 1;
    }
    let mut budget: usize = 16;
    let mut neg = false;
    if budget > 0 && i < text.len() && (text[i] == b'-' || text[i] == b'+') {
        neg = text[i] == b'-';
        i += 1;
        budget -= 1;
    }
    if budget >= 2 && i + 1 < text.len() && text[i] == b'0' && (text[i + 1] == b'x' || text[i + 1] == b'X') {
        i += 2;
        budget -= 2;
    }
    let mut value: u64 = 0;
    let mut any = false;
    while budget > 0 && i < text.len() {
        let Some(v) = hex_digit_value(text[i]) else {
            break;
        };
        any = true;
        value = value.wrapping_mul(16).wrapping_add(v as u64);
        i += 1;
        budget -= 1;
    }
    if !any {
        return None;
    }
    Some(if neg { value.wrapping_neg() } else { value })
}

/// `"%016llX"` formatting used for both `.xash_id` files.
pub fn format_hex_id(value: u64) -> String {
    format!("{:016X}", value)
}

// ---------------------------------------------------------------------------
// MD5 (crclib.c MD5Init/MD5Update/MD5Final/MD5Transform semantics)
// ---------------------------------------------------------------------------

fn md5_f1(x: u32, y: u32, z: u32) -> u32 {
    z ^ (x & (y ^ z))
}
fn md5_f2(x: u32, y: u32, z: u32) -> u32 {
    md5_f1(z, x, y)
}
fn md5_f3(x: u32, y: u32, z: u32) -> u32 {
    x ^ y ^ z
}
fn md5_f4(x: u32, y: u32, z: u32) -> u32 {
    y ^ (x | !z)
}

fn md5_step(w: &mut u32, f: fn(u32, u32, u32) -> u32, x: u32, y: u32, z: u32, data: u32, s: u32) {
    *w = w.wrapping_add(f(x, y, z)).wrapping_add(data);
    *w = w.rotate_left(s);
    *w = w.wrapping_add(x);
}

/// One 64-byte MD5 block; steps/constants/shifts transcribed from
/// `MD5Transform` in crclib.c (round order, per-step message indices).
fn md5_transform(buf: &mut [u32; 4], block: &[u8]) {
    let mut m = [0u32; 16];
    for i in 0..16 {
        m[i] = u32::from_le_bytes([
            block[i * 4],
            block[i * 4 + 1],
            block[i * 4 + 2],
            block[i * 4 + 3],
        ]);
    }
    let (mut a, mut b, mut c, mut d) = (buf[0], buf[1], buf[2], buf[3]);
    // Round 1 (F1, s = 7/12/17/22)
    md5_step(&mut a, md5_f1, b, c, d, m[0].wrapping_add(0xd76a_a478), 7);
    md5_step(&mut d, md5_f1, a, b, c, m[1].wrapping_add(0xe8c7_b756), 12);
    md5_step(&mut c, md5_f1, d, a, b, m[2].wrapping_add(0x2420_70db), 17);
    md5_step(&mut b, md5_f1, c, d, a, m[3].wrapping_add(0xc1bd_ceee), 22);
    md5_step(&mut a, md5_f1, b, c, d, m[4].wrapping_add(0xf57c_0faf), 7);
    md5_step(&mut d, md5_f1, a, b, c, m[5].wrapping_add(0x4787_c62a), 12);
    md5_step(&mut c, md5_f1, d, a, b, m[6].wrapping_add(0xa830_4613), 17);
    md5_step(&mut b, md5_f1, c, d, a, m[7].wrapping_add(0xfd46_9501), 22);
    md5_step(&mut a, md5_f1, b, c, d, m[8].wrapping_add(0x6980_98d8), 7);
    md5_step(&mut d, md5_f1, a, b, c, m[9].wrapping_add(0x8b44_f7af), 12);
    md5_step(&mut c, md5_f1, d, a, b, m[10].wrapping_add(0xffff_5bb1), 17);
    md5_step(&mut b, md5_f1, c, d, a, m[11].wrapping_add(0x895c_d7be), 22);
    md5_step(&mut a, md5_f1, b, c, d, m[12].wrapping_add(0x6b90_1122), 7);
    md5_step(&mut d, md5_f1, a, b, c, m[13].wrapping_add(0xfd98_7193), 12);
    md5_step(&mut c, md5_f1, d, a, b, m[14].wrapping_add(0xa679_438e), 17);
    md5_step(&mut b, md5_f1, c, d, a, m[15].wrapping_add(0x49b4_0821), 22);
    // Round 2 (F2, s = 5/9/14/20, index (5i+1) mod 16)
    md5_step(&mut a, md5_f2, b, c, d, m[1].wrapping_add(0xf61e_2562), 5);
    md5_step(&mut d, md5_f2, a, b, c, m[6].wrapping_add(0xc040_b340), 9);
    md5_step(&mut c, md5_f2, d, a, b, m[11].wrapping_add(0x265e_5a51), 14);
    md5_step(&mut b, md5_f2, c, d, a, m[0].wrapping_add(0xe9b6_c7aa), 20);
    md5_step(&mut a, md5_f2, b, c, d, m[5].wrapping_add(0xd62f_105d), 5);
    md5_step(&mut d, md5_f2, a, b, c, m[10].wrapping_add(0x0244_1453), 9);
    md5_step(&mut c, md5_f2, d, a, b, m[15].wrapping_add(0xd8a1_e681), 14);
    md5_step(&mut b, md5_f2, c, d, a, m[4].wrapping_add(0xe7d3_fbc8), 20);
    md5_step(&mut a, md5_f2, b, c, d, m[9].wrapping_add(0x21e1_cde6), 5);
    md5_step(&mut d, md5_f2, a, b, c, m[14].wrapping_add(0xc337_07d6), 9);
    md5_step(&mut c, md5_f2, d, a, b, m[3].wrapping_add(0xf4d5_0d87), 14);
    md5_step(&mut b, md5_f2, c, d, a, m[8].wrapping_add(0x455a_14ed), 20);
    md5_step(&mut a, md5_f2, b, c, d, m[13].wrapping_add(0xa9e3_e905), 5);
    md5_step(&mut d, md5_f2, a, b, c, m[2].wrapping_add(0xfcef_a3f8), 9);
    md5_step(&mut c, md5_f2, d, a, b, m[7].wrapping_add(0x676f_02d9), 14);
    md5_step(&mut b, md5_f2, c, d, a, m[12].wrapping_add(0x8d2a_4c8a), 20);
    // Round 3 (F3, s = 4/11/16/23, index (3i+5) mod 16)
    md5_step(&mut a, md5_f3, b, c, d, m[5].wrapping_add(0xfffa_3942), 4);
    md5_step(&mut d, md5_f3, a, b, c, m[8].wrapping_add(0x8771_f681), 11);
    md5_step(&mut c, md5_f3, d, a, b, m[11].wrapping_add(0x6d9d_6122), 16);
    md5_step(&mut b, md5_f3, c, d, a, m[14].wrapping_add(0xfde5_380c), 23);
    md5_step(&mut a, md5_f3, b, c, d, m[1].wrapping_add(0xa4be_ea44), 4);
    md5_step(&mut d, md5_f3, a, b, c, m[4].wrapping_add(0x4bde_cfa9), 11);
    md5_step(&mut c, md5_f3, d, a, b, m[7].wrapping_add(0xf6bb_4b60), 16);
    md5_step(&mut b, md5_f3, c, d, a, m[10].wrapping_add(0xbebf_bc70), 23);
    md5_step(&mut a, md5_f3, b, c, d, m[13].wrapping_add(0x289b_7ec6), 4);
    md5_step(&mut d, md5_f3, a, b, c, m[0].wrapping_add(0xeaa1_27fa), 11);
    md5_step(&mut c, md5_f3, d, a, b, m[3].wrapping_add(0xd4ef_3085), 16);
    md5_step(&mut b, md5_f3, c, d, a, m[6].wrapping_add(0x0488_1d05), 23);
    md5_step(&mut a, md5_f3, b, c, d, m[9].wrapping_add(0xd9d4_d039), 4);
    md5_step(&mut d, md5_f3, a, b, c, m[12].wrapping_add(0xe6db_99e5), 11);
    md5_step(&mut c, md5_f3, d, a, b, m[15].wrapping_add(0x1fa2_7cf8), 16);
    md5_step(&mut b, md5_f3, c, d, a, m[2].wrapping_add(0xc4ac_5665), 23);
    // Round 4 (F4, s = 6/10/15/21, index (7i) mod 16)
    md5_step(&mut a, md5_f4, b, c, d, m[0].wrapping_add(0xf429_2244), 6);
    md5_step(&mut d, md5_f4, a, b, c, m[7].wrapping_add(0x432a_ff97), 10);
    md5_step(&mut c, md5_f4, d, a, b, m[14].wrapping_add(0xab94_23a7), 15);
    md5_step(&mut b, md5_f4, c, d, a, m[5].wrapping_add(0xfc93_a039), 21);
    md5_step(&mut a, md5_f4, b, c, d, m[12].wrapping_add(0x655b_59c3), 6);
    md5_step(&mut d, md5_f4, a, b, c, m[3].wrapping_add(0x8f0c_cc92), 10);
    md5_step(&mut c, md5_f4, d, a, b, m[10].wrapping_add(0xffef_f47d), 15);
    md5_step(&mut b, md5_f4, c, d, a, m[1].wrapping_add(0x8584_5dd1), 21);
    md5_step(&mut a, md5_f4, b, c, d, m[8].wrapping_add(0x6fa8_7e4f), 6);
    md5_step(&mut d, md5_f4, a, b, c, m[15].wrapping_add(0xfe2c_e6e0), 10);
    md5_step(&mut c, md5_f4, d, a, b, m[6].wrapping_add(0xa301_4314), 15);
    md5_step(&mut b, md5_f4, c, d, a, m[13].wrapping_add(0x4e08_11a1), 21);
    md5_step(&mut a, md5_f4, b, c, d, m[4].wrapping_add(0xf753_7e82), 6);
    md5_step(&mut d, md5_f4, a, b, c, m[11].wrapping_add(0xbd3a_f235), 10);
    md5_step(&mut c, md5_f4, d, a, b, m[2].wrapping_add(0x2ad7_d2bb), 15);
    md5_step(&mut b, md5_f4, c, d, a, m[9].wrapping_add(0xeb86_d391), 21);

    buf[0] = buf[0].wrapping_add(a);
    buf[1] = buf[1].wrapping_add(b);
    buf[2] = buf[2].wrapping_add(c);
    buf[3] = buf[3].wrapping_add(d);
}

/// MD5 digest of `data` (Init/Update/Final of crclib.c).
pub fn md5_digest(data: &[u8]) -> [u8; 16] {
    let mut state: [u32; 4] = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());
    for chunk in msg.chunks_exact(64) {
        md5_transform(&mut state, chunk);
    }
    let mut out = [0u8; 16];
    for (i, word) in state.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_le_bytes());
    }
    out
}

/// Lowercase hex, `"%02hhx"` per digest byte (as `ID_Init` builds `id_md5`).
pub fn md5_hex(data: &[u8]) -> String {
    let digest = md5_digest(data);
    let mut s = String::with_capacity(32);
    for b in digest {
        s.push_str(&format!("{:02x}", b));
    }
    s
}

/// `ID_Init`'s digest input: MD5 of the raw id's 8 in-memory bytes.
/// C hashes `(byte *)&id`, i.e. native endian; little-endian bytes are
/// used here (all supported Xash targets are LE in practice).
pub fn md5_hex_of_id(id: BloomFilter) -> String {
    md5_hex(&id.to_le_bytes())
}

// ---------------------------------------------------------------------------
// Identification state (`static id / id_md5 / id_customid`, ID_Init)
// ---------------------------------------------------------------------------

/// Holds the three file-statics of identification.c.
#[derive(Debug, Clone, Default)]
pub struct Identification {
    raw_id: BloomFilter,
    md5: String,
    custom_id: String,
}

impl Identification {
    pub fn new() -> Self {
        Self::default()
    }

    /// Current raw bloom id (`static id`).
    pub fn raw_id(&self) -> BloomFilter {
        self.raw_id
    }
    /// Alias for [`Identification::raw_id`].
    pub fn id(&self) -> BloomFilter {
        self.raw_id
    }
    /// Computed MD5 hex (empty until `init_*` ran), i.e. `id_md5`.
    pub fn id_md5(&self) -> &str {
        &self.md5
    }
    /// Custom id override (`id_customid`), empty when unset.
    pub fn custom_id(&self) -> &str {
        &self.custom_id
    }

    /// `ID_GetMD5`: custom id wins when non-empty, else the MD5 hex.
    pub fn get_md5(&self) -> &str {
        if !self.custom_id.is_empty() {
            &self.custom_id
        } else {
            &self.md5
        }
    }

    /// `ID_SetCustomClientID`: `None` is a no-op (C NULL guard); `Some`
    /// copies up to `MAX_STRING - 1` chars (`Q_strncpy` into 256 bytes).
    pub fn set_custom_client_id(&mut self, id: Option<&str>) {
        let Some(id) = id else {
            return;
        };
        self.custom_id = id.chars().take(MAX_STRING - 1).collect();
    }

    /// `ID_Check` on this state (Linux source composition).
    pub fn check<F: IdFs>(&mut self, fs: &F) {
        self.raw_id = check_id_value(fs, self.raw_id);
    }

    /// `ID_Check` with injectable platform sources.
    pub fn check_with_sources<F: IdFs>(&mut self, fs: &F, sources: &RawIdSources) {
        self.raw_id = check_id_value_with_sources(fs, self.raw_id, sources);
    }

    /// `ID_Init`, Linux/home-dir branch (the portable one; Android and
    /// Windows-registry branches are represented by `home`/sources):
    ///
    /// 1. Try `$HOME/.config/.xash_id`, `$HOME/.local/.xash_id`,
    ///    `$HOME/.xash_id` — first readable file wins; `%016llX` parse,
    ///    XOR `SYSTEM_XOR_MASK`, then `ID_Check`.
    /// 2. Else try game-dir `.xash_id` through the FS, XOR `GAME_XOR_MASK`,
    ///    then `ID_Check`.
    /// 3. Else generate a raw id from current hardware.
    /// 4. Recompute `id_md5`.
    /// 5. Persist: first writable of the three home paths with
    ///    `id ^ SYSTEM_XOR_MASK`, and `.xash_id` with `id ^ GAME_XOR_MASK`.
    ///
    /// Console command registration in C (`bloomfilter`, `verifyhex`,
    /// `testcpuinfo`) has no equivalent here; see the `*_command_*` helpers.
    pub fn init_linux<F: IdFs>(&mut self, fs: &mut F, home: Option<&str>) {
        self.init_linux_with_sources(fs, home, &RawIdSources::default());
    }

    /// [`Identification::init_linux`] with injectable platform sources
    /// (used by the generate/check steps when no stored id validates).
    pub fn init_linux_with_sources<F: IdFs>(
        &mut self,
        fs: &mut F,
        home: Option<&str>,
        sources: &RawIdSources,
    ) {
        // 1. system id from home dir
        if let Some(home) = home {
            for cand in [
                format!("{}/.config/.xash_id", home),
                format!("{}/.local/.xash_id", home),
                format!("{}/.xash_id", home),
            ] {
                if let Some(data) = fs.read_bytes(&cand) {
                    if let Some(parsed) = parse_hex_id(&data) {
                        self.raw_id = parsed ^ SYSTEM_XOR_MASK;
                        self.check_with_sources(fs, sources);
                    }
                    break; // fopen succeeded: no further candidates, as in C
                }
            }
        }
        // 2. game id
        if self.raw_id == 0 {
            if let Some(data) = fs.read_bytes(".xash_id") {
                if let Some(parsed) = parse_hex_id(&data) {
                    self.raw_id = parsed ^ GAME_XOR_MASK;
                    self.check_with_sources(fs, sources);
                }
            }
        }
        // 3. generate
        if self.raw_id == 0 {
            self.raw_id = generate_raw_id_with_sources(fs, sources);
        }
        // 4. md5
        self.md5 = md5_hex_of_id(self.raw_id);
        // 5. persist system id (first writable path), then game id
        if let Some(home) = home {
            let text = format_hex_id(self.raw_id ^ SYSTEM_XOR_MASK);
            for cand in [
                format!("{}/.config/.xash_id", home),
                format!("{}/.local/.xash_id", home),
                format!("{}/.xash_id", home),
            ] {
                if fs.write_bytes(&cand, text.as_bytes()) {
                    break;
                }
            }
        }
        let game = format_hex_id(self.raw_id ^ GAME_XOR_MASK);
        fs.write_bytes(".xash_id", game.as_bytes());
    }
}
