//! Port of `xash3d/engine/common/crclib.c` (+ CRC/MD5 decls in `common.h`).
//!
//! CRC32 is the standard reflected IEEE 802.3 CRC (poly `0xEDB88320`),
//! seed `0xFFFF_FFFF`, final XOR `0xFFFF_FFFF` — i.e. the same semantics
//! as `binascii.crc32` / zlib: `crc32(b"123456789") == 0xCBF4_3926`.
//! MD5 is RFC 1321. No CRC16 exists in the C file (checked: only
//! CRC32 + MD5 + `Com_HashKey`).

// ---------------------------------------------------------------- CRC32

pub const CRC32_INIT_VALUE: u32 = 0xFFFF_FFFF;
pub const CRC32_XOR_VALUE: u32 = 0xFFFF_FFFF;

/// Reflected IEEE polynomial.
pub const CRC32_POLY: u32 = 0xEDB8_8320;

/// Literal table from `crclib.c` (`crc32table[256]`, little-endian host).
pub const CRC32_TABLE: [u32; 256] = [
    0x0000_0000, 0x7707_3096, 0xEE0E_612C, 0x9909_51BA,
    0x076D_C419, 0x706A_F48F, 0xE963_A535, 0x9E64_95A3,
    0x0EDB_8832, 0x79DC_B8A4, 0xE0D5_E91E, 0x97D2_D988,
    0x09B6_4C2B, 0x7EB1_7CBD, 0xE7B8_2D07, 0x90BF_1D91,
    0x1DB7_1064, 0x6AB0_20F2, 0xF3B9_7148, 0x84BE_41DE,
    0x1ADA_D47D, 0x6DDD_E4EB, 0xF4D4_B551, 0x83D3_85C7,
    0x136C_9856, 0x646B_A8C0, 0xFD62_F97A, 0x8A65_C9EC,
    0x1401_5C4F, 0x6306_6CD9, 0xFA0F_3D63, 0x8D08_0DF5,
    0x3B6E_20C8, 0x4C69_105E, 0xD560_41E4, 0xA267_7172,
    0x3C03_E4D1, 0x4B04_D447, 0xD20D_85FD, 0xA50A_B56B,
    0x35B5_A8FA, 0x42B2_986C, 0xDBBB_C9D6, 0xACBC_F940,
    0x32D8_6CE3, 0x45DF_5C75, 0xDCD6_0DCF, 0xABD1_3D59,
    0x26D9_30AC, 0x51DE_003A, 0xC8D7_5180, 0xBFD0_6116,
    0x21B4_F4B5, 0x56B3_C423, 0xCFBA_9599, 0xB8BD_A50F,
    0x2802_B89E, 0x5F05_8808, 0xC60C_D9B2, 0xB10B_E924,
    0x2F6F_7C87, 0x5868_4C11, 0xC161_1DAB, 0xB666_2D3D,
    0x76DC_4190, 0x01DB_7106, 0x98D2_20BC, 0xEFD5_102A,
    0x71B1_8589, 0x06B6_B51F, 0x9FBF_E4A5, 0xE8B8_D433,
    0x7807_C9A2, 0x0F00_F934, 0x9609_A88E, 0xE10E_9818,
    0x7F6A_0DBB, 0x086D_3D2D, 0x9164_6C97, 0xE663_5C01,
    0x6B6B_51F4, 0x1C6C_6162, 0x8565_30D8, 0xF262_004E,
    0x6C06_95ED, 0x1B01_A57B, 0x8208_F4C1, 0xF50F_C457,
    0x65B0_D9C6, 0x12B7_E950, 0x8BBE_B8EA, 0xFCB9_887C,
    0x62DD_1DDF, 0x15DA_2D49, 0x8CD3_7CF3, 0xFBD4_4C65,
    0x4DB2_6158, 0x3AB5_51CE, 0xA3BC_0074, 0xD4BB_30E2,
    0x4ADF_A541, 0x3DD8_95D7, 0xA4D1_C46D, 0xD3D6_F4FB,
    0x4369_E96A, 0x346E_D9FC, 0xAD67_8846, 0xDA60_B8D0,
    0x4404_2D73, 0x3303_1DE5, 0xAA0A_4C5F, 0xDD0D_7CC9,
    0x5005_713C, 0x2702_41AA, 0xBE0B_1010, 0xC90C_2086,
    0x5768_B525, 0x206F_85B3, 0xB966_D409, 0xCE61_E49F,
    0x5EDE_F90E, 0x29D9_C998, 0xB0D0_9822, 0xC7D7_A8B4,
    0x59B3_3D17, 0x2EB4_0D81, 0xB7BD_5C3B, 0xC0BA_6CAD,
    0xEDB8_8320, 0x9ABF_B3B6, 0x03B6_E20C, 0x74B1_D29A,
    0xEAD5_4739, 0x9DD2_77AF, 0x04DB_2615, 0x73DC_1683,
    0xE363_0B12, 0x9464_3B84, 0x0D6D_6A3E, 0x7A6A_5AA8,
    0xE40E_CF0B, 0x9309_FF9D, 0x0A00_AE27, 0x7D07_9EB1,
    0xF00F_9344, 0x8708_A3D2, 0x1E01_F268, 0x6906_C2FE,
    0xF762_575D, 0x8065_67CB, 0x196C_3671, 0x6E6B_06E7,
    0xFED4_1B76, 0x89D3_2BE0, 0x10DA_7A5A, 0x67DD_4ACC,
    0xF9B9_DF6F, 0x8EBE_EFF9, 0x17B7_BE43, 0x60B0_8ED5,
    0xD6D6_A3E8, 0xA1D1_937E, 0x38D8_C2C4, 0x4FDF_F252,
    0xD1BB_67F1, 0xA6BC_5767, 0x3FB5_06DD, 0x48B2_364B,
    0xD80D_2BDA, 0xAF0A_1B4C, 0x3603_4AF6, 0x4104_7A60,
    0xDF60_EFC3, 0xA867_DF55, 0x316E_8EEF, 0x4669_BE79,
    0xCB61_B38C, 0xBC66_831A, 0x256F_D2A0, 0x5268_E236,
    0xCC0C_7795, 0xBB0B_4703, 0x2202_16B9, 0x5505_262F,
    0xC5BA_3BBE, 0xB2BD_0B28, 0x2BB4_5A92, 0x5CB3_6A04,
    0xC2D7_FFA7, 0xB5D0_CF31, 0x2CD9_9E8B, 0x5BDE_AE1D,
    0x9B64_C2B0, 0xEC63_F226, 0x756A_A39C, 0x026D_930A,
    0x9C09_06A9, 0xEB0E_363F, 0x7207_6785, 0x0500_5713,
    0x95BF_4A82, 0xE2B8_7A14, 0x7BB1_2BAE, 0x0CB6_1B38,
    0x92D2_8E9B, 0xE5D5_BE0D, 0x7CDC_EFB7, 0x0BDB_DF21,
    0x86D3_D2D4, 0xF1D4_E242, 0x68DD_B3F8, 0x1FDA_836E,
    0x81BE_16CD, 0xF6B9_265B, 0x6FB0_77E1, 0x18B7_4777,
    0x8808_5AE6, 0xFF0F_6A70, 0x6606_3BCA, 0x1101_0B5C,
    0x8F65_9EFF, 0xF862_AE69, 0x616B_FFD3, 0x166C_CF45,
    0xA00A_E278, 0xD70D_D2EE, 0x4E04_8354, 0x3903_B3C2,
    0xA767_2661, 0xD060_16F7, 0x4969_474D, 0x3E6E_77DB,
    0xAED1_6A4A, 0xD9D6_5ADC, 0x40DF_0B66, 0x37D8_3BF0,
    0xA9BC_AE53, 0xDEBB_9EC5, 0x47B2_CF7F, 0x30B5_FFE9,
    0xBDBD_F21C, 0xCABA_C28A, 0x53B3_9330, 0x24B4_A3A6,
    0xBAD0_3605, 0xCDD7_0693, 0x54DE_5729, 0x23D9_67BF,
    0xB366_7A2E, 0xC461_4AB8, 0x5D68_1B02, 0x2A6F_2B94,
    0xB40B_BE37, 0xC30C_8EA1, 0x5A05_DF1B, 0x2D02_EF8D,
];

/// Regenerate the table from [`CRC32_POLY`] (reflected bit-by-bit).
/// Must equal [`CRC32_TABLE`] (asserted in tests).
pub const fn generate_crc32_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { CRC32_POLY ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
}

/// `CRC32_Init`: `*crc = 0xFFFFFFFF`.
pub fn crc32_init(crc: &mut u32) {
    *crc = CRC32_INIT_VALUE;
}

/// `CRC32_Final`: `*crc ^= 0xFFFFFFFF`.
pub fn crc32_final(crc: &mut u32) {
    *crc ^= CRC32_XOR_VALUE;
}

/// `CRC32_ProcessByte`.
pub fn crc32_process_byte(crc: &mut u32, ch: u8) {
    let mut ul = *crc ^ ch as u32;
    ul = CRC32_TABLE[(ul & 0xFF) as usize] ^ (ul >> 8);
    *crc = ul;
}

/// `CRC32_ProcessBuffer`.
///
/// The C version is an unrolled/alignment/LittleLong fast path; it is
/// mathematically identical (on little-endian) to the byte loop used here,
/// so results match for every length. A Rust slice removes the C
/// negative-length UB case.
pub fn crc32_process_buffer(crc: &mut u32, buffer: &[u8]) {
    let mut ul = *crc;
    for &b in buffer {
        ul = CRC32_TABLE[((ul ^ b as u32) & 0xFF) as usize] ^ (ul >> 8);
    }
    *crc = ul;
}

/// One-shot convenience: init + process + final.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0u32;
    crc32_init(&mut crc);
    crc32_process_buffer(&mut crc, data);
    crc32_final(&mut crc);
    crc
}

/// `CRC32_BlockSequence`: low byte of CRC32 over `base[..length]` plus
/// the 4 table bytes at offset `abs(sequence) % 0x3FC` in the table's
/// little-endian memory image (C casts `crc32table` to `char*`).
///
/// Deviations forced by safety, only where C is UB/out-of-range:
/// negative `length` is clamped to 0 (C `memcpy` would explode) and
/// `length > 60` is clamped to 60 exactly as in C. `base` must hold the
/// (clamped) length, as in C.
pub fn crc32_block_sequence(base: &[u8], length: i32, sequence: i32) -> u8 {
    let len = length.clamp(0, 60) as usize;
    let offset = (sequence as i64).unsigned_abs() as usize % 0x3FC;
    let mut buffer = [0u8; 64];
    buffer[..len].copy_from_slice(&base[..len]);
    for i in 0..4 {
        let pos = offset + i;
        buffer[len + i] = CRC32_TABLE[pos / 4].to_le_bytes()[pos % 4];
    }
    let mut crc = 0u32;
    crc32_init(&mut crc);
    crc32_process_buffer(&mut crc, &buffer[..len + 4]);
    crc32_final(&mut crc);
    crc as u8
}

/// `CRC32_File` (crclib.c): FS_Open("rb") -> CRC32_Init -> ProcessBuffer
/// по 1024 байта -> Final. Здесь FS заменён на `std::fs::read` (путь —
/// как есть; поиск по search-path — периметр интегратора/FS-хоста).
pub fn crc32_file(crcvalue: &mut u32, filename: &str) -> bool {
    let Ok(mut f) = std::fs::File::open(filename) else { return false };
    use std::io::Read as _;
    crc32_init(crcvalue);
    let mut buf = [0u8; 1024];
    loop {
        match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => crc32_process_buffer(crcvalue, &buf[..n]),
            Err(_) => return false,
        }
    }
    crc32_final(crcvalue);
    true
}

/// `CRC32_MapFile` (crclib.c): singleplayer (не dedicated) — константа
/// 'XASH'; иначе CRC по всем лампам кроме ENTITIES (и PLANES при
/// blue-shift: entities.fileofs<=1024 && filelen%sizeof(dplane)==0).
/// Версии: Q1 28 / HL 30 / XT 32(17 лампов). FS -> std::fs.
pub fn crc32_map_file(crcvalue: &mut u32, filename: &str, multiplayer: bool) -> bool {
    if !multiplayer {
        *crcvalue = u32::from_le_bytes(*b"HSAX");
        return true;
    }
    let Ok(data) = std::fs::read(filename) else { return false };
    if data.len() < 4 {
        return false;
    }
    let version = i32::from_le_bytes(data[0..4].try_into().unwrap());
    let num_lumps = if version == 32 { 17 } else { 15 };
    if !(version == 28 || version == 30 || version == 32) {
        return false;
    }
    let hdr_size = 4 + num_lumps * 8;
    if data.len() < hdr_size {
        return false;
    }
    let lump = |i: usize| -> (i32, i32) {
        let o = 4 + i * 8;
        (
            i32::from_le_bytes(data[o..o + 4].try_into().unwrap()),
            i32::from_le_bytes(data[o + 4..o + 8].try_into().unwrap()),
        )
    };
    const LUMP_ENTITIES: usize = 0;
    const LUMP_PLANES: usize = 1;
    let (ent_ofs, ent_len) = lump(LUMP_ENTITIES);
    let blue_shift = ent_ofs <= 1024 && ent_len % 20 == 0;
    crc32_init(crcvalue);
    for i in 0..num_lumps {
        if i == LUMP_ENTITIES || (blue_shift && i == LUMP_PLANES) {
            continue;
        }
        let (ofs, len) = lump(i);
        if ofs < 0 || len < 0 {
            continue;
        }
        let end = (ofs as usize).saturating_add(len as usize).min(data.len());
        if (ofs as usize) < end {
            crc32_process_buffer(crcvalue, &data[ofs as usize..end]);
        }
    }
    crc32_final(crcvalue);
    true
}

// ---------------------------------------------------------------- MD5

/// `MD5Context_t` from `common.h` (`in` renamed: Rust keyword).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Md5Context {
    pub buf: [u32; 4],
    pub bits: [u32; 2],
    pub input: [u8; 64],
}

impl Default for Md5Context {
    fn default() -> Self {
        Md5Context {
            buf: [0; 4],
            bits: [0; 2],
            input: [0; 64],
        }
    }
}

/// `MD5Init`.
pub fn md5_init(ctx: &mut Md5Context) {
    ctx.buf = [0x6745_2301, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476];
    ctx.bits = [0, 0];
}

/// `MD5Update`: append `buf` (any length, split-safe).
pub fn md5_update(ctx: &mut Md5Context, mut buf: &[u8]) {
    let len = buf.len() as u32;
    let t_bits0 = ctx.bits[0];
    ctx.bits[0] = t_bits0.wrapping_add(len << 3);
    if ctx.bits[0] < t_bits0 {
        ctx.bits[1] = ctx.bits[1].wrapping_add(1);
    }
    ctx.bits[1] = ctx.bits[1].wrapping_add(len >> 29);

    let t = ((t_bits0 >> 3) & 0x3F) as usize; // bytes already buffered
    if t != 0 {
        let need = 64 - t;
        if buf.len() < need {
            ctx.input[t..t + buf.len()].copy_from_slice(buf);
            return;
        }
        ctx.input[t..64].copy_from_slice(&buf[..need]);
        let block = words_from_le_bytes(&ctx.input);
        md5_transform(&mut ctx.buf, &block);
        buf = &buf[need..];
    }
    while buf.len() >= 64 {
        let mut block_bytes = [0u8; 64];
        block_bytes.copy_from_slice(&buf[..64]);
        let block = words_from_le_bytes(&block_bytes);
        md5_transform(&mut ctx.buf, &block);
        buf = &buf[64..];
    }
    ctx.input[..buf.len()].copy_from_slice(buf);
}

/// `MD5Final`: pad, append bit length, emit 16-byte digest, zero context
/// (C `memset(ctx, 0, sizeof)`, kept here).
pub fn md5_final(ctx: &mut Md5Context) -> [u8; 16] {
    let count_old = ((ctx.bits[0] >> 3) & 0x3F) as usize;
    ctx.input[count_old] = 0x80;
    let count = 64 - 1 - count_old; // padding bytes after 0x80

    if count < 8 {
        for i in 0..count {
            ctx.input[count_old + 1 + i] = 0;
        }
        let block = words_from_le_bytes(&ctx.input);
        md5_transform(&mut ctx.buf, &block);
        for b in ctx.input[..56].iter_mut() {
            *b = 0;
        }
    } else {
        for i in 0..count - 8 {
            ctx.input[count_old + 1 + i] = 0;
        }
    }

    ctx.input[56..60].copy_from_slice(&ctx.bits[0].to_le_bytes());
    ctx.input[60..64].copy_from_slice(&ctx.bits[1].to_le_bytes());
    let block = words_from_le_bytes(&ctx.input);
    md5_transform(&mut ctx.buf, &block);

    let mut digest = [0u8; 16];
    for (i, word) in ctx.buf.iter().enumerate() {
        digest[i * 4..i * 4 + 4].copy_from_slice(&word.to_le_bytes());
    }
    *ctx = Md5Context::default();
    digest
}

fn words_from_le_bytes(bytes: &[u8; 64]) -> [u32; 16] {
    let mut words = [0u32; 16];
    for i in 0..16 {
        words[i] = u32::from_le_bytes([
            bytes[i * 4],
            bytes[i * 4 + 1],
            bytes[i * 4 + 2],
            bytes[i * 4 + 3],
        ]);
    }
    words
}

#[inline]
fn f1(x: u32, y: u32, z: u32) -> u32 {
    z ^ (x & (y ^ z))
}
#[inline]
fn f2(x: u32, y: u32, z: u32) -> u32 {
    f1(z, x, y)
}
#[inline]
fn f3(x: u32, y: u32, z: u32) -> u32 {
    x ^ y ^ z
}
#[inline]
fn f4(x: u32, y: u32, z: u32) -> u32 {
    y ^ (x | !z)
}

#[inline]
fn md5_step<F: Fn(u32, u32, u32) -> u32>(
    w: &mut u32,
    x: u32,
    y: u32,
    z: u32,
    data: u32,
    s: u32,
    f: F,
) {
    *w = w.wrapping_add(f(x, y, z)).wrapping_add(data);
    *w = w.rotate_left(s);
    *w = w.wrapping_add(x);
}

/// `MD5Transform`: one 64-byte block (16 little-endian words), in place.
pub fn md5_transform(buf: &mut [u32; 4], inp: &[u32; 16]) {
    let (mut a, mut b, mut c, mut d) = (buf[0], buf[1], buf[2], buf[3]);

    md5_step(&mut a, b, c, d, inp[0].wrapping_add(0xD76A_A478), 7, f1);
    md5_step(&mut d, a, b, c, inp[1].wrapping_add(0xE8C7_B756), 12, f1);
    md5_step(&mut c, d, a, b, inp[2].wrapping_add(0x2420_70DB), 17, f1);
    md5_step(&mut b, c, d, a, inp[3].wrapping_add(0xC1BD_CEEE), 22, f1);
    md5_step(&mut a, b, c, d, inp[4].wrapping_add(0xF57C_0FAF), 7, f1);
    md5_step(&mut d, a, b, c, inp[5].wrapping_add(0x4787_C62A), 12, f1);
    md5_step(&mut c, d, a, b, inp[6].wrapping_add(0xA830_4613), 17, f1);
    md5_step(&mut b, c, d, a, inp[7].wrapping_add(0xFD46_9501), 22, f1);
    md5_step(&mut a, b, c, d, inp[8].wrapping_add(0x6980_98D8), 7, f1);
    md5_step(&mut d, a, b, c, inp[9].wrapping_add(0x8B44_F7AF), 12, f1);
    md5_step(&mut c, d, a, b, inp[10].wrapping_add(0xFFFF_5BB1), 17, f1);
    md5_step(&mut b, c, d, a, inp[11].wrapping_add(0x895C_D7BE), 22, f1);
    md5_step(&mut a, b, c, d, inp[12].wrapping_add(0x6B90_1122), 7, f1);
    md5_step(&mut d, a, b, c, inp[13].wrapping_add(0xFD98_7193), 12, f1);
    md5_step(&mut c, d, a, b, inp[14].wrapping_add(0xA679_438E), 17, f1);
    md5_step(&mut b, c, d, a, inp[15].wrapping_add(0x49B4_0821), 22, f1);

    md5_step(&mut a, b, c, d, inp[1].wrapping_add(0xF61E_2562), 5, f2);
    md5_step(&mut d, a, b, c, inp[6].wrapping_add(0xC040_B340), 9, f2);
    md5_step(&mut c, d, a, b, inp[11].wrapping_add(0x265E_5A51), 14, f2);
    md5_step(&mut b, c, d, a, inp[0].wrapping_add(0xE9B6_C7AA), 20, f2);
    md5_step(&mut a, b, c, d, inp[5].wrapping_add(0xD62F_105D), 5, f2);
    md5_step(&mut d, a, b, c, inp[10].wrapping_add(0x0244_1453), 9, f2);
    md5_step(&mut c, d, a, b, inp[15].wrapping_add(0xD8A1_E681), 14, f2);
    md5_step(&mut b, c, d, a, inp[4].wrapping_add(0xE7D3_FBC8), 20, f2);
    md5_step(&mut a, b, c, d, inp[9].wrapping_add(0x21E1_CDE6), 5, f2);
    md5_step(&mut d, a, b, c, inp[14].wrapping_add(0xC337_07D6), 9, f2);
    md5_step(&mut c, d, a, b, inp[3].wrapping_add(0xF4D5_0D87), 14, f2);
    md5_step(&mut b, c, d, a, inp[8].wrapping_add(0x455A_14ED), 20, f2);
    md5_step(&mut a, b, c, d, inp[13].wrapping_add(0xA9E3_E905), 5, f2);
    md5_step(&mut d, a, b, c, inp[2].wrapping_add(0xFCEF_A3F8), 9, f2);
    md5_step(&mut c, d, a, b, inp[7].wrapping_add(0x676F_02D9), 14, f2);
    md5_step(&mut b, c, d, a, inp[12].wrapping_add(0x8D2A_4C8A), 20, f2);

    md5_step(&mut a, b, c, d, inp[5].wrapping_add(0xFFFA_3942), 4, f3);
    md5_step(&mut d, a, b, c, inp[8].wrapping_add(0x8771_F681), 11, f3);
    md5_step(&mut c, d, a, b, inp[11].wrapping_add(0x6D9D_6122), 16, f3);
    md5_step(&mut b, c, d, a, inp[14].wrapping_add(0xFDE5_380C), 23, f3);
    md5_step(&mut a, b, c, d, inp[1].wrapping_add(0xA4BE_EA44), 4, f3);
    md5_step(&mut d, a, b, c, inp[4].wrapping_add(0x4BDE_CFA9), 11, f3);
    md5_step(&mut c, d, a, b, inp[7].wrapping_add(0xF6BB_4B60), 16, f3);
    md5_step(&mut b, c, d, a, inp[10].wrapping_add(0xBEBF_BC70), 23, f3);
    md5_step(&mut a, b, c, d, inp[13].wrapping_add(0x289B_7EC6), 4, f3);
    md5_step(&mut d, a, b, c, inp[0].wrapping_add(0xEAA1_27FA), 11, f3);
    md5_step(&mut c, d, a, b, inp[3].wrapping_add(0xD4EF_3085), 16, f3);
    md5_step(&mut b, c, d, a, inp[6].wrapping_add(0x0488_1D05), 23, f3);
    md5_step(&mut a, b, c, d, inp[9].wrapping_add(0xD9D4_D039), 4, f3);
    md5_step(&mut d, a, b, c, inp[12].wrapping_add(0xE6DB_99E5), 11, f3);
    md5_step(&mut c, d, a, b, inp[15].wrapping_add(0x1FA2_7CF8), 16, f3);
    md5_step(&mut b, c, d, a, inp[2].wrapping_add(0xC4AC_5665), 23, f3);

    md5_step(&mut a, b, c, d, inp[0].wrapping_add(0xF429_2244), 6, f4);
    md5_step(&mut d, a, b, c, inp[7].wrapping_add(0x432A_FF97), 10, f4);
    md5_step(&mut c, d, a, b, inp[14].wrapping_add(0xAB94_23A7), 15, f4);
    md5_step(&mut b, c, d, a, inp[5].wrapping_add(0xFC93_A039), 21, f4);
    md5_step(&mut a, b, c, d, inp[12].wrapping_add(0x655B_59C3), 6, f4);
    md5_step(&mut d, a, b, c, inp[3].wrapping_add(0x8F0C_CC92), 10, f4);
    md5_step(&mut c, d, a, b, inp[10].wrapping_add(0xFFEF_F47D), 15, f4);
    md5_step(&mut b, c, d, a, inp[1].wrapping_add(0x8584_5DD1), 21, f4);
    md5_step(&mut a, b, c, d, inp[8].wrapping_add(0x6FA8_7E4F), 6, f4);
    md5_step(&mut d, a, b, c, inp[15].wrapping_add(0xFE2C_E6E0), 10, f4);
    md5_step(&mut c, d, a, b, inp[6].wrapping_add(0xA301_4314), 15, f4);
    md5_step(&mut b, c, d, a, inp[13].wrapping_add(0x4E08_11A1), 21, f4);
    md5_step(&mut a, b, c, d, inp[4].wrapping_add(0xF753_7E82), 6, f4);
    md5_step(&mut d, a, b, c, inp[11].wrapping_add(0xBD3A_F235), 10, f4);
    md5_step(&mut c, d, a, b, inp[2].wrapping_add(0x2AD7_D2BB), 15, f4);
    md5_step(&mut b, c, d, a, inp[9].wrapping_add(0xEB86_D391), 21, f4);

    buf[0] = buf[0].wrapping_add(a);
    buf[1] = buf[1].wrapping_add(b);
    buf[2] = buf[2].wrapping_add(c);
    buf[3] = buf[3].wrapping_add(d);
}

/// One-shot MD5 convenience.
pub fn md5(data: &[u8]) -> [u8; 16] {
    let mut ctx = Md5Context::default();
    md5_init(&mut ctx);
    md5_update(&mut ctx, data);
    md5_final(&mut ctx)
}

/// `MD5_HashFile` (crclib.c): seed (16 байт слов) первым, затем файл
/// кусками по 1024 (FS -> std::fs). false при провале открытия.
pub fn md5_hash_file(
    digest: &mut [u8; 16],
    psz_file_name: &str,
    seed: Option<&[u32; 4]>,
) -> bool {
    let Ok(mut f) = std::fs::File::open(psz_file_name) else { return false };
    use std::io::Read as _;
    let mut ctx = Md5Context::default();
    md5_init(&mut ctx);
    if let Some(seed) = seed {
        let mut seed_bytes = [0u8; 16];
        for (i, w) in seed.iter().enumerate() {
            seed_bytes[i * 4..i * 4 + 4].copy_from_slice(&w.to_le_bytes());
        }
        md5_update(&mut ctx, &seed_bytes);
    }
    let mut buf = [0u8; 1024];
    loop {
        match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => md5_update(&mut ctx, &buf[..n]),
            Err(_) => return false,
        }
    }
    *digest = md5_final(&mut ctx);
    true
}

// ------------------------------------------------------------ Com_HashKey

/// `Com_HashKey` over bytes: stops at first NUL (C string semantics),
/// `hash = (hash + i) * 37 + tolower(byte)` (wrapping `u32`), result
/// `hash % hash_size`. `Q_tolower` is C `tolower`; ASCII behaviour is
/// identical, non-ASCII bytes use ASCII rules here.
/// Panics on `hash_size == 0`, like the C division by zero.
pub fn com_hash_key_bytes(bytes: &[u8], hash_size: u32) -> u32 {
    let mut hash_key: u32 = 0;
    for (i, &b) in bytes.iter().enumerate() {
        if b == 0 {
            break;
        }
        hash_key = hash_key
            .wrapping_add(i as u32)
            .wrapping_mul(37)
            .wrapping_add(b.to_ascii_lowercase() as u32);
    }
    hash_key % hash_size
}

/// `Com_HashKey` over a `&str`.
pub fn com_hash_key(string: &str, hash_size: u32) -> u32 {
    com_hash_key_bytes(string.as_bytes(), hash_size)
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    // ---- CRC32 ----

    #[test]
    fn crc32_standard_vectors() {
        // Standard zlib/IEEE values; C seed/XOR (0xFFFFFFFF/0xFFFFFFFF)
        // is exactly the standard parametrisation.
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"a"), 0xE8B7_BE43);
        assert_eq!(crc32(b"abc"), 0x3524_41C2);
        assert_eq!(
            crc32(b"The quick brown fox jumps over the lazy dog"),
            0x414F_A339
        );
    }

    #[test]
    fn crc32_init_final_semantics() {
        let mut crc = 0u32;
        crc32_init(&mut crc);
        assert_eq!(crc, 0xFFFF_FFFF);
        crc32_process_buffer(&mut crc, b"123456789");
        crc32_final(&mut crc);
        assert_eq!(crc, 0xCBF4_3926);
        crc32_final(&mut crc); // XOR again undoes it
        assert_ne!(crc, 0xCBF4_3926);
    }

    #[test]
    fn crc32_table_matches_generation_and_c_spots() {
        assert_eq!(generate_crc32_table(), CRC32_TABLE);
        // spot entries straight from crclib.c
        assert_eq!(CRC32_TABLE[0], 0x0000_0000);
        assert_eq!(CRC32_TABLE[1], 0x7707_3096);
        assert_eq!(CRC32_TABLE[2], 0xEE0E_612C);
        assert_eq!(CRC32_TABLE[255], 0x2D02_EF8D);
    }

    #[test]
    fn crc32_byte_loop_equals_buffer_for_many_lengths() {
        // deterministic pseudo-data, lengths crossing the C unrolled
        // fast-path boundaries (1..8, alignment, 8-byte main loop).
        let mut data = Vec::new();
        let mut x: u32 = 0x1234_5678;
        for _ in 0..300 {
            x = x.wrapping_mul(1_664_525).wrapping_add(1013904223);
            data.push((x >> 24) as u8);
        }
        for n in 0..=260usize {
            let slice = &data[..n];
            let mut by_byte = 0u32;
            crc32_init(&mut by_byte);
            for &b in slice {
                crc32_process_byte(&mut by_byte, b);
            }
            crc32_final(&mut by_byte);

            let mut by_buf = 0u32;
            crc32_init(&mut by_buf);
            crc32_process_buffer(&mut by_buf, slice);
            crc32_final(&mut by_buf);

            assert_eq!(by_byte, by_buf, "len={n}");
            assert_eq!(by_buf, crc32(slice), "len={n}");
        }
    }

    #[test]
    fn crc32_split_buffers_equal_one_shot() {
        let data = b"1234567890".repeat(20);
        for split in [1usize, 7, 8, 9, 63, 64, 65, 100] {
            let mut crc = 0u32;
            crc32_init(&mut crc);
            crc32_process_buffer(&mut crc, &data[..split]);
            crc32_process_buffer(&mut crc, &data[split..]);
            crc32_final(&mut crc);
            assert_eq!(crc, crc32(&data), "split={split}");
        }
    }

    #[test]
    fn crc32_block_sequence_vectors() {
        // Expected values derived from the C logic (LE table byte image,
        // offset seq%0x3FC) by an independent Python replica using
        // binascii.crc32 over the constructed buffer.
        assert_eq!(crc32_block_sequence(b"hello", 5, 0), 225);
        assert_eq!(crc32_block_sequence(b"hello", 5, 1), 144);
        assert_eq!(crc32_block_sequence(b"hello", 5, -1), 144); // abs()
        assert_eq!(crc32_block_sequence(b"hello world", 11, 42), 88);
        assert_eq!(crc32_block_sequence(b"", 0, 0), 28);
    }

    #[test]
    fn crc32_block_sequence_clamps_and_period() {
        let long = [b'x'; 100];
        assert_eq!(
            crc32_block_sequence(&long, 100, 7),
            crc32_block_sequence(&long, 60, 7)
        );
        assert_eq!(
            crc32_block_sequence(b"hello", 5, 3),
            crc32_block_sequence(b"hello", 5, 3 + 0x3FC)
        );
        assert_eq!(
            crc32_block_sequence(b"hello", -5, 0),
            crc32_block_sequence(b"", 0, 0)
        );
    }

    // ---- MD5 (RFC 1321 test suite) ----

    #[test]
    fn md5_rfc1321_vectors() {
        assert_eq!(hex(&md5(b"")), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex(&md5(b"a")), "0cc175b9c0f1b6a831c399e269772661");
        assert_eq!(hex(&md5(b"abc")), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            hex(&md5(b"message digest")),
            "f96b697d7cb7938d525a2f31aaf161d0"
        );
        assert_eq!(
            hex(&md5(b"abcdefghijklmnopqrstuvwxyz")),
            "c3fcd3d76192e4007dfb496cca67e13b"
        );
        assert_eq!(
            hex(&md5(b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789")),
            "d174ab98d277d9f5a5611c2c9f419d9f"
        );
        // 80 bytes: exercises the two-block padding path (len % 64 >= 56)
        assert_eq!(
            hex(&md5(b"1234567890".repeat(8).as_slice())),
            "57edf4a22be3c955ac49da2e2107b67a"
        );
    }

    #[test]
    fn md5_streaming_equals_one_shot_at_block_boundaries() {
        let mut data = Vec::new();
        let mut x: u32 = 0xDEAD_BEEF;
        for _ in 0..300 {
            x = x.wrapping_mul(1_664_525).wrapping_add(1013904223);
            data.push((x >> 24) as u8);
        }
        for n in [0usize, 1, 55, 56, 57, 63, 64, 65, 119, 120, 127, 128, 129, 255] {
            let slice = &data[..n];
            let expected = md5(slice);
            for chunk in [1usize, 3, 7, 63, 64, 65] {
                let mut ctx = Md5Context::default();
                md5_init(&mut ctx);
                for part in slice.chunks(chunk) {
                    md5_update(&mut ctx, part);
                }
                assert_eq!(md5_final(&mut ctx), expected, "n={n} chunk={chunk}");
            }
            // empty updates are no-ops
            let mut ctx = Md5Context::default();
            md5_init(&mut ctx);
            md5_update(&mut ctx, slice);
            md5_update(&mut ctx, b"");
            assert_eq!(md5_final(&mut ctx), expected, "n={n} empty-update");
        }
    }

    #[test]
    fn md5_init_values_and_final_zeroes_context() {
        let mut ctx = Md5Context::default();
        md5_init(&mut ctx);
        assert_eq!(ctx.buf, [0x6745_2301, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476]);
        assert_eq!(ctx.bits, [0, 0]);
        md5_update(&mut ctx, b"abc");
        let _ = md5_final(&mut ctx);
        assert_eq!(ctx, Md5Context::default());
    }

    // ---- Com_HashKey ----

    #[test]
    fn com_hash_key_vectors() {
        assert_eq!(com_hash_key("", 16), 0);
        assert_eq!(com_hash_key("a", 1000), 97);
        assert_eq!(com_hash_key("A", 1000), 97); // tolower
        assert_eq!(com_hash_key("ab", 100_000), 3724);
        assert_eq!(com_hash_key("halflife", 1024), 639);
        // modulo behaviour
        assert_eq!(com_hash_key("ab", 100), 3724 % 100);
        // NUL terminates like a C string
        assert_eq!(com_hash_key_bytes(b"ab\0zz", 100_000), 3724);
        assert_eq!(com_hash_key_bytes(b"\0ab", 1000), 0);
    }

    // ---- stubs ----

    #[test]
    fn crc32_file_is_stub() {
        // Реализация: нет файла -> false; файл -> CRC == one-shot.
        let mut crc = 0u32;
        assert!(!crc32_file(&mut crc, "nonexistent.pak"));
        let dir = std::env::temp_dir().join("w0b010-crc-test.txt");
        std::fs::write(&dir, b"123456789").unwrap();
        let mut crc = 0u32;
        assert!(crc32_file(&mut crc, dir.to_str().unwrap()));
        let mut expect = 0u32;
        crc32_init(&mut expect);
        crc32_process_buffer(&mut expect, b"123456789");
        crc32_final(&mut expect);
        assert_eq!(crc, expect);
        let _ = std::fs::remove_file(&dir);
    }

    #[test]
    fn crc32_map_file_is_stub() {
        // sp: константа 'XASH' без файла; mp без файла -> false.
        let mut crc = 0u32;
        assert!(crc32_map_file(&mut crc, "maps/test.bsp", false));
        assert_eq!(crc, u32::from_le_bytes(*b"HSAX"));
        assert!(!crc32_map_file(&mut crc, "maps/test.bsp", true));
    }

    #[test]
    fn md5_hash_file_is_stub() {
        let mut digest = [0u8; 16];
        assert!(!md5_hash_file(&mut digest, "nonexistent.dat", None));
        let dir = std::env::temp_dir().join("w0b010-md5-test.txt");
        std::fs::write(&dir, b"abc").unwrap();
        assert!(md5_hash_file(&mut digest, dir.to_str().unwrap(), None));
        assert_eq!(digest, md5(b"abc"));
        let _ = std::fs::remove_file(&dir);
    }
}
