//! Port of Xash3D `engine/common/net_chan.c` (1840 lines) — network channel.
//!
//! PASS 1 scope: connectionless (out-of-band) packets, connection-oriented
//! reliable/unreliable sequencing, per-stream fragmentation (normal + file),
//! choke (`cleartime`/rate) and ack/resend logic, flow accounting, and the
//! `NetSplit_*` long-packet splitter — all *real* logic, with every socket
//! call behind the local [`Transport`] trait (send/recv of raw bytes).
//!
//! `SizeBuf` and `NetAdr` are deliberately minimal local stand-ins (marked
//! `DEDUP` below) mirroring the semantics of `net_buffer.h` / `netadr.h`
//! only as far as this file needs them; the orchestrator dedups them against
//! the canonical net_buffer/netadr ports later.
//!
//! Wire format (from net_chan.c header comment + `netchan.h`):
//! ```text
//! u32 LE  outgoing seq | reliable<<31 | frag<<30
//! u32 LE  ack seq      | reliable-ack<<31
//! u16 LE  qport        (only written by NS_CLIENT, only read by NS_SERVER)
//! if frag bit: for each of MAX_STREAMS streams:
//!   u8    has-frag
//!   u32   fragid = MAKE_FRAGID(id,count)   (only if has-frag)
//!   i32   frag_startpos (bits, within reliable payload)
//!   i32   frag_length   (bits)
//! ... reliable payload bits (regular message ++ fragment chunks)
//! ... unreliable payload bits (if room)
//! packet padded with 0x01 bytes to >= 16 bytes
//! ```
//! Out-of-band (connectionless): `i32 -1` followed by raw bytes.
//!
//! Known deviations/stubs are listed in SUMMARY.md (Huffman, FS access,
//! the literal `BF_ReadBits(msg,...)` bug in upstream fragment copy).

// ===========================================================================
// Constants (netchan.h / net_chan.c)
// ===========================================================================

pub const MAX_STREAMS: usize = 2;
pub const FRAG_NORMAL_STREAM: usize = 0;
pub const FRAG_FILE_STREAM: usize = 1;

pub const MAX_RATE: f64 = 20000.0;
pub const MIN_RATE: f64 = 1000.0;
pub const DEFAULT_RATE: f64 = 9999.0;

pub const NET_MAX_PAYLOAD: usize = 80000;
pub const HEADER_BYTES: usize = 8 + MAX_STREAMS * 9;
/// PAD_NUMBER(NET_MAX_PAYLOAD + HEADER_BYTES, 16)
pub const NET_MAX_MESSAGE: usize = ((NET_MAX_PAYLOAD + HEADER_BYTES + 15) / 16) * 16;

pub const PORT_MASTER: u16 = 27010;
pub const PORT_CLIENT: u16 = 27005;
pub const PORT_SERVER: u16 = 27015;

pub const MAX_FLOWS: usize = 2;
pub const FLOW_OUTGOING: usize = 0;
pub const FLOW_INCOMING: usize = 1;
pub const MAX_LATENT: usize = 32;

/// Size of the fragmentation buffer internal buffers (frag_message_buf).
pub const FRAGMENT_SIZE: usize = 1400;

pub const NET_EXT_HUFF: u32 = 1 << 0;
pub const NET_EXT_SPLIT: u32 = 1 << 1;
pub const NET_EXT_SPLITHUFF: u32 = 1 << 2;

// net_chan.c locals
pub const UDP_HEADER_SIZE: usize = 28;
pub const FLOW_AVG: f64 = 2.0 / 3.0;
pub const FLOW_INTERVAL: f64 = 0.1;
pub const MAX_RELIABLE_PAYLOAD: usize = 1200;
pub const MAX_RESEND_PAYLOAD: usize = 1400;

pub const NETSPLIT_BACKUP: usize = 8;
pub const NETSPLIT_BACKUP_MASK: u32 = (NETSPLIT_BACKUP - 1) as u32;
pub const NETSPLIT_HEADER_SIZE: usize = 18;
pub const NETSPLIT_SIGNATURE: u32 = 0xFFFF_FFFE;

/// `MAKE_FRAGID(id, count)` — id in high 16 bits, total count in low 16.
pub fn make_fragid(id: u32, count: u32) -> u32 {
    ((id & 0xffff) << 16) | (count & 0xffff)
}
pub fn frag_getid(fragid: u32) -> u32 {
    (fragid >> 16) & 0xffff
}
pub fn frag_getcount(fragid: u32) -> u32 {
    fragid & 0xffff
}

/// `bound(lo, x, hi)` from mathlib.h.
pub fn bound(lo: i64, x: i64, hi: i64) -> i64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

// ===========================================================================
// DEDUP: minimal NetAdr (mirrors common/netadr.h + NET_CompareAdr /
// NET_CompareBaseAdr / NET_IsLocalAddress from network.c).
// Host-order port here; C stores it network-order. Dedup against the real
// netadr port at integration time.
// ===========================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetAdrType {
    Unused = 0,
    Loopback = 1,
    Broadcast = 2,
    Ip = 3,
    Ipx = 4,
    BroadcastIpx = 5,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NetAdr {
    pub kind: NetAdrType,
    pub ip: [u8; 4],
    pub ipx: [u8; 10],
    pub port: u16,
}

impl Default for NetAdr {
    fn default() -> Self {
        NetAdr {
            kind: NetAdrType::Unused,
            ip: [0; 4],
            ipx: [0; 10],
            port: 0,
        }
    }
}

impl NetAdr {
    pub fn new(kind: NetAdrType, ip: [u8; 4], ipx: [u8; 10], port: u16) -> Self {
        NetAdr { kind, ip, ipx, port }
    }
    pub fn loopback() -> Self {
        NetAdr { kind: NetAdrType::Loopback, ..Default::default() }
    }
    pub fn ip(a: u8, b: u8, c: u8, d: u8, port: u16) -> Self {
        NetAdr { kind: NetAdrType::Ip, ip: [a, b, c, d], ipx: [0; 10], port }
    }
    pub fn is_local_address(&self) -> bool {
        self.kind == NetAdrType::Loopback
    }
    /// `NET_CompareAdr`: same type; loopback always matches; IP/IPX also port.
    /// Any other type is an error in C and returns false.
    pub fn compare_adr(&self, other: &NetAdr) -> bool {
        if self.kind != other.kind {
            return false;
        }
        match self.kind {
            NetAdrType::Loopback => true,
            NetAdrType::Ip => self.ip == other.ip && self.port == other.port,
            NetAdrType::Ipx => self.ipx == other.ipx && self.port == other.port,
            _ => false,
        }
    }
    /// `NET_CompareBaseAdr`: like compare_adr but without the port
    /// (used with qport matching in the original design comment).
    pub fn compare_base_adr(&self, other: &NetAdr) -> bool {
        if self.kind != other.kind {
            return false;
        }
        match self.kind {
            NetAdrType::Loopback => true,
            NetAdrType::Ip => self.ip == other.ip,
            NetAdrType::Ipx => self.ipx == other.ipx,
            _ => false,
        }
    }
    pub fn to_string_adr(&self) -> String {
        match self.kind {
            NetAdrType::Loopback => "loopback".to_string(),
            NetAdrType::Ip => format!(
                "{}.{}.{}.{}:{}",
                self.ip[0], self.ip[1], self.ip[2], self.ip[3], self.port
            ),
            NetAdrType::Ipx => {
                let mut s = String::new();
                for (i, b) in self.ipx.iter().enumerate() {
                    if i > 0 {
                        s.push(':');
                    }
                    s.push_str(&format!("{:02x}", b));
                }
                format!("{}:{}", s, self.port)
            }
            _ => String::new(),
        }
    }
}

/// `netsrc_t`: NS_CLIENT = 0, NS_SERVER = 1 (common.h).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetSrc {
    Client = 0,
    Server = 1,
}
impl NetSrc {
    pub fn as_int(&self) -> i32 {
        *self as i32
    }
}

// ===========================================================================
// DEDUP: minimal SizeBuf (mirrors net_buffer.h semantics as used by
// net_chan.c: byte writes are LE, bit cursor, overflow flag, excise bits).
// Bits are LSB-first within each byte, matching BF_WriteBits/BF_ReadBits
// for the byte-aligned payloads this channel carries.
// ===========================================================================

pub fn get_bit(data: &[u8], bit: usize) -> bool {
    let byte = bit / 8;
    if byte >= data.len() {
        return false;
    }
    (data[byte] >> (bit % 8)) & 1 != 0
}

pub fn set_bit(data: &mut [u8], bit: usize, val: bool) {
    let byte = bit / 8;
    if byte >= data.len() {
        return;
    }
    let mask = 1u8 << (bit % 8);
    if val {
        data[byte] |= mask;
    } else {
        data[byte] &= !mask;
    }
}

/// Copy `nbits` LSB-first from `src[src_bit..]` into `dst[dst_bit..]`.
pub fn copy_bits(dst: &mut [u8], dst_bit: usize, src: &[u8], src_bit: usize, nbits: usize) {
    for i in 0..nbits {
        let v = get_bit(src, src_bit + i);
        set_bit(dst, dst_bit + i, v);
    }
}

/// Extract bits starting at `start_bit` into a fresh zero-padded byte vec.
pub fn extract_bits(data: &[u8], start_bit: usize, nbits: usize) -> Vec<u8> {
    let nbytes = (nbits + 7) / 8;
    let mut out = vec![0u8; nbytes];
    copy_bits(&mut out, 0, data, start_bit, nbits);
    out
}

/// Append bits to a growable bit buffer (`dst_bits` may be unaligned).
pub fn append_bits(dst: &mut Vec<u8>, dst_bits: &mut usize, src: &[u8], src_bits: usize) {
    let need = (*dst_bits + src_bits + 7) / 8;
    if dst.len() < need {
        dst.resize(need, 0);
    }
    copy_bits(dst, *dst_bits, src, 0, src_bits);
    *dst_bits += src_bits;
}

/// Remove bits `[start, start+count)` from a growable bit buffer.
pub fn excise_bits_vec(data: &mut Vec<u8>, bits_len: &mut usize, start: usize, count: usize) {
    if count == 0 || start >= *bits_len {
        return;
    }
    let end = (start + count).min(*bits_len);
    let removed = end - start;
    let cur = *bits_len;
    for i in start..(cur - removed) {
        let v = get_bit(data, i + removed);
        set_bit(data, i, v);
    }
    for i in (cur - removed)..cur {
        set_bit(data, i, false);
    }
    *bits_len -= removed;
}

#[derive(Debug, Clone)]
pub struct SizeBuf {
    pub name: &'static str,
    data: Vec<u8>,
    cur_bit: usize,
    max_bits: usize,
    overflow: bool,
}

impl SizeBuf {
    pub fn new(name: &'static str, capacity_bytes: usize) -> Self {
        SizeBuf {
            name,
            data: vec![0; capacity_bytes],
            cur_bit: 0,
            max_bits: capacity_bytes * 8,
            overflow: false,
        }
    }
    /// Reader/writer over an owned copy of `bytes` (cur_bit = 0).
    pub fn from_slice(name: &'static str, bytes: &[u8]) -> Self {
        SizeBuf {
            name,
            data: bytes.to_vec(),
            cur_bit: 0,
            max_bits: bytes.len() * 8,
            overflow: false,
        }
    }
    pub fn clear(&mut self) {
        self.cur_bit = 0;
        self.overflow = false;
        // C BF_Clear does not zero the backing store either.
    }
    pub fn check_overflow(&self) -> bool {
        self.overflow || self.cur_bit > self.max_bits
    }
    pub fn is_overflow(&self) -> bool {
        self.overflow
    }
    pub fn seek_to_bit(&mut self, bit: usize) {
        self.cur_bit = bit;
    }
    pub fn seek_to_byte(&mut self, byte_pos: usize) {
        self.cur_bit = byte_pos * 8;
    }
    /// BF_GetNumBytesWritten = BitByte(iCurBit) = ceil(bits/8).
    pub fn num_bytes_written(&self) -> usize {
        (self.cur_bit + 7) / 8
    }
    pub fn num_bits_written(&self) -> usize {
        self.cur_bit
    }
    pub fn num_bits_read(&self) -> usize {
        self.cur_bit
    }
    pub fn max_bits(&self) -> usize {
        self.max_bits
    }
    pub fn max_bytes(&self) -> usize {
        self.max_bits / 8
    }
    pub fn num_bits_left(&self) -> usize {
        self.max_bits.saturating_sub(self.cur_bit)
    }
    pub fn data(&self) -> &[u8] {
        &self.data
    }
    pub fn written_data(&self) -> &[u8] {
        let n = self.num_bytes_written().min(self.data.len());
        &self.data[..n]
    }
    pub fn written_len_bits(&self) -> usize {
        self.cur_bit
    }

    pub fn write_bits(&mut self, src: &[u8], nbits: usize) {
        for i in 0..nbits {
            if self.cur_bit >= self.max_bits {
                self.overflow = true;
                return;
            }
            if self.cur_bit / 8 >= self.data.len() {
                self.overflow = true;
                return;
            }
            let v = get_bit(src, i);
            set_bit(&mut self.data, self.cur_bit, v);
            self.cur_bit += 1;
        }
    }
    pub fn write_bytes(&mut self, bytes: &[u8]) {
        self.write_bits(bytes, bytes.len() * 8);
    }
    pub fn write_byte(&mut self, v: u8) {
        self.write_bytes(&[v]);
    }
    pub fn write_char(&mut self, v: i8) {
        self.write_byte(v as u8);
    }
    pub fn write_word(&mut self, v: u16) {
        self.write_bytes(&v.to_le_bytes());
    }
    pub fn write_short(&mut self, v: i16) {
        self.write_word(v as u16);
    }
    pub fn write_long(&mut self, v: u32) {
        self.write_bytes(&v.to_le_bytes());
    }
    pub fn write_string(&mut self, s: &str) {
        self.write_bytes(s.as_bytes());
        self.write_byte(0);
    }

    pub fn try_read_bits(&mut self, nbits: usize) -> Option<Vec<u8>> {
        if self.cur_bit + nbits > self.max_bits {
            self.overflow = true;
            return None;
        }
        let out = extract_bits(&self.data, self.cur_bit, nbits);
        self.cur_bit += nbits;
        Some(out)
    }
    /// Legacy-style read: zero-padded past the end, sets overflow (like C).
    pub fn read_bits_vec(&mut self, nbits: usize) -> Vec<u8> {
        match self.try_read_bits(nbits) {
            Some(v) => v,
            None => {
                self.overflow = true;
                vec![0u8; (nbits + 7) / 8]
            }
        }
    }
    pub fn try_read_byte(&mut self) -> Option<u8> {
        self.try_read_bits(8).map(|v| v[0])
    }
    pub fn read_byte(&mut self) -> u8 {
        self.try_read_byte().unwrap_or(0)
    }
    pub fn try_read_word(&mut self) -> Option<u16> {
        self.try_read_bits(16)
            .map(|v| u16::from_le_bytes([v[0], v[1]]))
    }
    pub fn read_word(&mut self) -> u16 {
        self.try_read_word().unwrap_or(0)
    }
    pub fn read_short(&mut self) -> i16 {
        self.read_word() as i16
    }
    pub fn try_read_long(&mut self) -> Option<u32> {
        self.try_read_bits(32)
            .map(|v| u32::from_le_bytes([v[0], v[1], v[2], v[3]]))
    }
    pub fn read_long(&mut self) -> u32 {
        self.try_read_long().unwrap_or(0)
    }
    pub fn try_read_string(&mut self) -> Option<String> {
        let start = self.cur_bit;
        let mut bytes = Vec::new();
        loop {
            match self.try_read_byte() {
                Some(0) => break,
                Some(b) => bytes.push(b),
                None => {
                    self.cur_bit = start;
                    return None;
                }
            }
        }
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }
    pub fn read_string(&mut self) -> String {
        self.try_read_string().unwrap_or_default()
    }
    pub fn excise_bits(&mut self, start_bit: usize, count: usize) {
        let mut len = self.cur_bit;
        excise_bits_vec(&mut self.data, &mut len, start_bit, count);
        self.cur_bit = len;
    }
}

// ===========================================================================
// Transport trait — every socket call lives behind this (PASS 1 rule).
// ===========================================================================

pub trait Transport {
    /// NET_SendPacket equivalent.
    fn send_packet(&mut self, sock: NetSrc, to: &NetAdr, data: &[u8]);
    /// NET_GetPacket equivalent. Default: no packets (send-only transports).
    fn recv_packet(&mut self, _sock: NetSrc) -> Option<(NetAdr, Vec<u8>)> {
        None
    }
}

// ===========================================================================
// Flow accounting (flow_t / Netchan_UpdateFlow)
// ===========================================================================

#[derive(Debug, Clone, Copy, Default)]
pub struct FlowStats {
    pub size: i32,
    pub time: f64,
}

#[derive(Debug, Clone)]
pub struct Flow {
    pub stats: [FlowStats; MAX_LATENT],
    pub current: i32,
    pub nextcompute: f64,
    pub kbytespersec: f64,
    pub avgkbytespersec: f64,
    pub totalbytes: i64, // C: int (widened)
}

impl Default for Flow {
    fn default() -> Self {
        Flow {
            stats: [FlowStats::default(); MAX_LATENT],
            current: 0,
            nextcompute: 0.0,
            kbytespersec: 0.0,
            avgkbytespersec: 0.0,
            totalbytes: 0,
        }
    }
}

/// `Q_pretifymem` stand-in for Netchan_ReportFlow (DEDUP candidate).
pub fn pretify_mem(bytes: f64) -> String {
    const UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
    let mut v = bytes;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{} {}", v as i64, UNITS[i])
    } else {
        format!("{:.3} {}", v, UNITS[i])
    }
}

#[derive(Debug, Clone, Copy)]
pub struct FlowReport {
    pub incoming_bytes: i64,
    pub outgoing_bytes: i64,
}
impl FlowReport {
    pub fn incoming_pretty(&self) -> String {
        pretify_mem(self.incoming_bytes as f64)
    }
    pub fn outgoing_pretty(&self) -> String {
        pretify_mem(self.outgoing_bytes as f64)
    }
    /// C message: "Signon network traffic: %s from server, %s to server\n"
    pub fn message(&self) -> String {
        format!(
            "Signon network traffic:  {} from server, {} to server\n",
            self.incoming_pretty(),
            self.outgoing_pretty()
        )
    }
}

// ===========================================================================
// Fragments (fragbuf_t / fragbufwaiting_t)
// ===========================================================================

#[derive(Debug, Clone)]
pub struct FragBuf {
    pub bufferid: u32, // plain 1..N while sending; MAKE_FRAGID(..) when received
    pub data: Vec<u8>, // frag_message bytes
    pub isfile: bool,
    pub isbuffer: bool, // file fragment held in memory (vs. on-disk file)
    pub filename: String,
    pub foffset: usize, // offset in file (non-buffer file fragments)
    pub size: usize,    // chunk size for non-buffer file fragments
}

impl FragBuf {
    pub fn new(bufferid: u32) -> Self {
        FragBuf {
            bufferid,
            data: Vec::new(),
            isfile: false,
            isbuffer: false,
            filename: String::new(),
            foffset: 0,
            size: 0,
        }
    }
    pub fn num_bytes(&self) -> usize {
        self.data.len()
    }
}

#[derive(Debug, Clone, Default)]
pub struct FragBufWaiting {
    pub fragbufs: std::collections::VecDeque<FragBuf>,
}
impl FragBufWaiting {
    pub fn fragbufcount(&self) -> usize {
        self.fragbufs.len()
    }
}

/// Netchan_AddBufferToList: insert into the incoming list in fragment-id
/// order ("Find best slot"). Deviation note: the C linked-list walk never
/// inserts before the head element (inserting id 1 into [2,3] appends it at
/// the tail); this port implements the intended sorted insertion, which is
/// what CheckForCompletion/CopyNormalFragments assume (ids 1..N in order).
pub fn add_buffer_to_list(list: &mut Vec<FragBuf>, buf: FragBuf) {
    let id2 = frag_getid(buf.bufferid);
    let pos = list
        .iter()
        .position(|n| frag_getid(n.bufferid) > id2)
        .unwrap_or(list.len());
    list.insert(pos, buf);
}

/// Netchan_AddFragbufToTail.
pub fn add_fragbuf_to_tail(wait: &mut FragBufWaiting, buf: FragBuf) {
    wait.fragbufs.push_back(buf);
}

// ===========================================================================
// NetSplit (long packet splitter): netsplit_t / NetSplit_GetLong / _SendLong
// ===========================================================================

#[derive(Debug, Clone)]
pub struct NetSplitChain {
    pub received_v: [u32; 8], // bool vector over part indices (32 per word)
    pub id: u32,
    pub data: Vec<u8>, // NET_MAX_PAYLOAD backing, grown on demand
    pub received: u8,
    pub count: u8,
}
impl Default for NetSplitChain {
    fn default() -> Self {
        NetSplitChain {
            received_v: [0; 8],
            id: 0,
            data: Vec::new(),
            received: 0,
            count: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Netsplit {
    pub packets: Vec<NetSplitChain>, // NETSPLIT_BACKUP slots
    pub total_received: i64,
    pub total_received_uncompressed: i64,
    pub lost_warnings: u64,
}
impl Default for Netsplit {
    fn default() -> Self {
        Netsplit {
            packets: (0..NETSPLIT_BACKUP).map(|_| NetSplitChain::default()).collect(),
            total_received: 0,
            total_received_uncompressed: 0,
            lost_warnings: 0,
        }
    }
}

impl Netsplit {
    pub fn new() -> Self {
        Self::default()
    }

    /// NetSplit_GetLong. Returns the reassembled packet when the last part
    /// arrives, else None. `decompress` is accepted for signature parity;
    /// Huffman is a stub (identity) — see SUMMARY NEEDS.
    pub fn get_long(&mut self, packet: &[u8], decompress: bool) -> Option<Vec<u8>> {
        let _ = decompress; // NEEDS: Huff_DecompressData
        if packet.len() <= NETSPLIT_HEADER_SIZE {
            return None;
        }
        let rd32 = |off: usize| -> u32 {
            u32::from_le_bytes([packet[off], packet[off + 1], packet[off + 2], packet[off + 3]])
        };
        let _signature = rd32(0);
        let length = rd32(4) as usize;
        let part = rd32(8) as usize;
        let id = rd32(12);
        let count = packet[16];
        let index = packet[17] as usize;

        let slot_idx = (id & NETSPLIT_BACKUP_MASK) as usize;
        // Hoist slot to appease borrow rules around self.lost_warnings.
        let mut lost = false;
        let result = {
            let p = &mut self.packets[slot_idx];
            if id != p.id {
                if p.received < p.count {
                    lost = true; // CL_WarnLostSplitPacket in C
                }
                p.id = id;
                p.count = count;
                p.received = 0;
                p.received_v = [0; 8];
                p.data.clear();
            }
            // dup detection (bool vector)
            let word = index >> 5;
            if word < p.received_v.len() && (p.received_v[word] & (1u32 << (index & 31))) != 0 {
                return None;
            }
            // C increments + marks BEFORE the bounds checks; preserved.
            p.received = p.received.wrapping_add(1);
            if word < p.received_v.len() {
                p.received_v[word] |= 1u32 << (index & 31);
            }
            if part.wrapping_mul(index) > NET_MAX_PAYLOAD {
                return None;
            }
            if length > NET_MAX_PAYLOAD {
                return None;
            }
            let chunk = &packet[NETSPLIT_HEADER_SIZE..];
            let offset = part * index;
            if offset + chunk.len() > NET_MAX_PAYLOAD {
                return None; // safe-guard: C would memcpy past the slot buffer
            }
            if p.data.len() < offset + chunk.len() {
                p.data.resize(offset + chunk.len(), 0);
            }
            p.data[offset..offset + chunk.len()].copy_from_slice(chunk);

            if p.received == count {
                // C copies `length` bytes out (after optional decompress).
                let n = length.min(p.data.len());
                let out = p.data[..n].to_vec();
                Some((out, length))
            } else {
                None
            }
        };
        if lost {
            self.lost_warnings += 1;
        }
        match result {
            Some((out, len)) => {
                self.total_received += len as i64;
                self.total_received_uncompressed += len as i64; // identity w/o Huff
                Some(out)
            }
            None => None,
        }
    }
}

/// Pure splitter used by NetSplit_SendLong: builds all wire packets.
/// Header: sig u32, length u32, part u32, id u32, count u8, index u8,
/// then up to `part` payload bytes. `part = maxpacket - 18`.
pub fn split_into_packets(data: &[u8], maxpacket: u32, id: u32) -> Vec<Vec<u8>> {
    if data.is_empty() || maxpacket <= NETSPLIT_HEADER_SIZE as u32 {
        return Vec::new();
    }
    let part = (maxpacket as usize) - NETSPLIT_HEADER_SIZE;
    if part == 0 {
        return Vec::new();
    }
    let count = (data.len() - 1) / part + 1;
    let mut out = Vec::new();
    let mut index = 0usize;
    let mut offset = 0usize;
    while offset < data.len() {
        let size = part.min(data.len() - offset);
        let mut pkt = Vec::with_capacity(NETSPLIT_HEADER_SIZE + size);
        pkt.extend_from_slice(&NETSPLIT_SIGNATURE.to_le_bytes());
        pkt.extend_from_slice(&(data.len() as u32).to_le_bytes());
        pkt.extend_from_slice(&(part as u32).to_le_bytes());
        pkt.extend_from_slice(&id.to_le_bytes());
        pkt.push(count as u8); // C: byte count (wraps past 256 parts — NEEDS)
        pkt.push(index as u8);
        pkt.extend_from_slice(&data[offset..offset + size]);
        out.push(pkt);
        offset += size;
        index += 1;
    }
    out
}

/// NetSplit_SendLong via the transport trait. `compress` is a stub
/// (identity; Huff_CompressData is NEEDS in SUMMARY).
pub fn net_split_send_long(
    transport: &mut dyn Transport,
    sock: NetSrc,
    to: &NetAdr,
    data: &[u8],
    maxpacket: u32,
    id: u32,
    compress: bool,
) -> usize {
    let _ = compress;
    let packets = split_into_packets(data, maxpacket, id);
    let n = packets.len();
    for p in &packets {
        transport.send_packet(sock, to, p);
    }
    n
}

// ===========================================================================
// NetChan
// ===========================================================================

#[derive(Debug, Clone)]
pub struct NetChan {
    pub sock: NetSrc,
    pub remote_address: NetAdr,
    pub qport: i32,

    pub compress: bool, // Huff stub: flag kept, no-op (NEEDS)
    pub last_received: f64,
    pub last_sent: f64,
    pub rate: f64,       // bytes/sec choke
    pub cleartime: f64,  // free to send when now >= cleartime
    pub connect_time: f64,

    pub drop_count: u32,
    pub good_count: u32,
    /// C global `net_drop` from the last Netchan_Process call.
    pub last_net_drop: i32,

    // Sequencing (u32; C int/uint mix)
    pub incoming_sequence: u32,
    pub incoming_acknowledged: u32,
    pub incoming_reliable_acknowledged: u32, // 0/1 toggle seen from peer
    pub incoming_reliable_sequence: u32,     // 0/1 local toggle
    pub outgoing_sequence: u32,              // starts at 1 (Setup)
    pub reliable_sequence: u32,              // 0/1 toggle for current reliable
    pub last_reliable_sequence: u32,

    // Staging: reliable message being accumulated by the caller.
    pub message: SizeBuf,
    // Unacked reliable payload (bits).
    pub reliable_buf: Vec<u8>,
    pub reliable_length: usize, // bits in reliable_buf

    // Per-stream fragment state
    pub waitlist: [std::collections::VecDeque<FragBufWaiting>; MAX_STREAMS],
    pub fragbufs: [std::collections::VecDeque<FragBuf>; MAX_STREAMS],
    pub fragbufcount: [usize; MAX_STREAMS],
    pub reliable_fragment: [bool; MAX_STREAMS],
    pub reliable_fragid: [u32; MAX_STREAMS],
    pub frag_startpos: [i32; MAX_STREAMS], // bits, within reliable payload
    pub frag_length: [i32; MAX_STREAMS],   // bits

    pub incomingbufs: [Vec<FragBuf>; MAX_STREAMS], // sorted by frag id
    pub incomingready: [bool; MAX_STREAMS],
    pub incomingfilename: String,

    pub flow: [Flow; MAX_FLOWS],

    pub total_sended: usize,
    pub total_sended_uncompressed: usize,
    pub total_received: usize,
    pub total_received_uncompressed: usize,

    pub split: bool,
    pub splitcompress: bool,
    pub maxpacket: u32,
    pub splitid: u32,
    pub netsplit: Netsplit,

    // Config that lives in cvars/globals in C, injected per-channel here.
    pub blocksize: i32,       // net_blocksize, default 1024
    pub choke_loopback: bool, // net_chokeloop, default false
    pub playback_demo: bool,  // CL_IsPlaybackDemo()

    // Diagnostic counters (C prints these via MsgDev).
    pub unreliable_overflow_count: u64,
    pub lost_fragment_warnings: u64,
    pub last_seen_qport: i32,
}

impl NetChan {
    /// Netchan_Setup: open a channel to `adr`.
    pub fn new(sock: NetSrc, remote_address: NetAdr, qport: i32, now: f64) -> Self {
        let mut chan = NetChan {
            sock,
            remote_address,
            qport,
            compress: false,
            last_received: now,
            last_sent: 0.0,
            rate: DEFAULT_RATE,
            cleartime: 0.0,
            connect_time: now,
            drop_count: 0,
            good_count: 0,
            last_net_drop: 0,
            incoming_sequence: 0,
            incoming_acknowledged: 0,
            incoming_reliable_acknowledged: 0,
            incoming_reliable_sequence: 0,
            outgoing_sequence: 1,
            reliable_sequence: 0,
            last_reliable_sequence: 0,
            message: SizeBuf::new("NetData", NET_MAX_PAYLOAD),
            reliable_buf: Vec::new(),
            reliable_length: 0,
            waitlist: [std::collections::VecDeque::new(), std::collections::VecDeque::new()],
            fragbufs: [std::collections::VecDeque::new(), std::collections::VecDeque::new()],
            fragbufcount: [0, 0],
            reliable_fragment: [false; MAX_STREAMS],
            reliable_fragid: [0; MAX_STREAMS],
            frag_startpos: [0; MAX_STREAMS],
            frag_length: [0; MAX_STREAMS],
            incomingbufs: [Vec::new(), Vec::new()],
            incomingready: [false; MAX_STREAMS],
            incomingfilename: String::new(),
            flow: [Flow::default(), Flow::default()],
            total_sended: 0,
            total_sended_uncompressed: 0,
            total_received: 0,
            total_received_uncompressed: 0,
            split: false,
            splitcompress: false,
            maxpacket: 0,
            splitid: 0,
            netsplit: Netsplit::new(),
            blocksize: 1024,
            choke_loopback: false,
            playback_demo: false,
            unreliable_overflow_count: 0,
            lost_fragment_warnings: 0,
            last_seen_qport: 0,
        };
        // Netchan_Setup calls Netchan_Clear first (on a zeroed chan in C
        // after the memset below it); net effect: everything zeroed except
        // the fields set above. clear() here is a no-op reset for reuse:
        chan.clear();
        chan.last_received = now;
        chan.connect_time = now;
        chan.outgoing_sequence = 1;
        chan.rate = DEFAULT_RATE;
        chan
    }

    /// Netchan_Clear (keeps sock/remote/qport/rate/config).
    pub fn clear(&mut self) {
        self.clear_fragments();
        self.cleartime = 0.0;
        self.reliable_length = 0;
        self.reliable_buf.clear();
        for i in 0..MAX_STREAMS {
            self.reliable_fragid[i] = 0;
            self.reliable_fragment[i] = false;
            self.fragbufcount[i] = 0;
            self.frag_startpos[i] = 0;
            self.frag_length[i] = 0;
            self.incomingready[i] = false;
        }
        self.flow = [Flow::default(), Flow::default()];
    }

    /// Netchan_ClearFragments.
    pub fn clear_fragments(&mut self) {
        for i in 0..MAX_STREAMS {
            self.waitlist[i].clear();
            self.fragbufs[i].clear();
            self.fragbufcount[i] = 0;
            self.flush_incoming(i);
        }
    }

    /// Netchan_FlushIncoming (the C `BF_Clear(&net_message)` global side
    /// effect is dropped; net_message is a caller-supplied buffer there).
    pub fn flush_incoming(&mut self, stream: usize) {
        self.incomingbufs[stream].clear();
        self.incomingready[stream] = false;
    }

    /// Netchan_IncomingReady.
    pub fn incoming_ready(&self) -> bool {
        self.incomingready.iter().any(|&r| r)
    }

    /// Netchan_CanPacket: bandwidth choke gate.
    /// Loopback is never choked unless net_chokeloop is set.
    pub fn can_packet(&mut self, now: f64) -> bool {
        if !self.choke_loopback && self.remote_address.is_local_address() {
            self.cleartime = now;
            return true;
        }
        self.cleartime < now
    }

    fn note_flow(&mut self, flow: usize, size: i32, now: f64) {
        let idx = (self.flow[flow].current & (MAX_LATENT as i32 - 1)) as usize;
        self.flow[flow].stats[idx].size = size;
        self.flow[flow].stats[idx].time = now;
        self.flow[flow].totalbytes += size as i64;
        self.flow[flow].current = self.flow[flow].current.wrapping_add(1);
    }

    /// Netchan_UpdateFlow. NOTE faithful quirk: in C `bytes` is declared
    /// OUTSIDE the per-flow loop, so flow 1 accumulates flow 0's bytes.
    /// Preserved here (see SUMMARY).
    pub fn update_flow(&mut self, now: f64) {
        let mut bytes: i32 = 0;
        for flow in 0..2 {
            let pflow = &mut self.flow[flow];
            if (now - pflow.nextcompute) < FLOW_INTERVAL {
                continue;
            }
            pflow.nextcompute = now + FLOW_INTERVAL;
            let start = pflow.current - 1;
            let mask = MAX_LATENT as i32 - 1;
            let mut pprev_idx = (start & mask) as usize;
            let mut faccumulatedtime: f64 = 0.0;
            for i in 1..(MAX_LATENT / 2) {
                let idx = ((start - i as i32) & mask) as usize;
                bytes += pflow.stats[idx].size;
                faccumulatedtime += pflow.stats[pprev_idx].time - pflow.stats[idx].time;
                pprev_idx = idx;
            }
            if faccumulatedtime == 0.0 {
                pflow.kbytespersec = 0.0;
            } else {
                pflow.kbytespersec = (bytes as f64) / faccumulatedtime / 1024.0;
            }
            pflow.avgkbytespersec =
                FLOW_AVG * pflow.avgkbytespersec + (1.0 - FLOW_AVG) * pflow.kbytespersec;
        }
    }

    /// Netchan_ReportFlow.
    pub fn report_flow(&self) -> FlowReport {
        FlowReport {
            incoming_bytes: self.flow[FLOW_INCOMING].totalbytes,
            outgoing_bytes: self.flow[FLOW_OUTGOING].totalbytes,
        }
    }

    // -- fragment creation -------------------------------------------------

    /// Netchan_CreateFragments_ (normal stream). Returns chunk count.
    /// `bufferid` restarts at 1 for every message, as in C.
    pub fn create_fragments_(&mut self, data: &[u8]) -> usize {
        if data.is_empty() {
            return 0;
        }
        let chunksize = bound(16, self.blocksize as i64, 1400) as usize;
        let mut wait = FragBufWaiting::default();
        let mut bufferid: u32 = 1;
        let mut pos = 0usize;
        while pos < data.len() {
            let send = chunksize.min(data.len() - pos);
            let mut buf = FragBuf::new(bufferid);
            bufferid += 1;
            buf.data.extend_from_slice(&data[pos..pos + send]);
            pos += send;
            add_fragbuf_to_tail(&mut wait, buf);
        }
        let n = wait.fragbufcount();
        self.waitlist[FRAG_NORMAL_STREAM].push_back(wait);
        n
    }

    /// Netchan_CreateFragments: pending reliable staging (`chan.message`)
    /// is always queued ahead of `msg`, then cleared.
    pub fn create_fragments(&mut self, msg: &[u8]) -> usize {
        let mut n = 0;
        if self.message.num_bytes_written() > 0 {
            let staged: Vec<u8> = self.message.written_data().to_vec();
            n += self.create_fragments_(&staged);
            self.message.clear();
        }
        n += self.create_fragments_(msg);
        n
    }

    /// Shared core of Netchan_CreateFileFragments[FromBuffer].
    /// First chunk carries the NUL-terminated filename and is shortened by
    /// the filename length (C quirk preserved; saturating_sub guards the
    /// filename>=chunksize case where C would go negative).
    /// Deviation: C's non-buffer variant references an on-disk file and
    /// reads chunks at transmit time; here the caller supplies the bytes
    /// up front (`isbuffer=false` still records size/foffset/filename and
    /// the transmit-time size check uses `size`, exactly like C).
    fn create_file_fragments_inner(
        &mut self,
        filename: &str,
        data: &[u8],
        isbuffer: bool,
    ) -> usize {
        if data.is_empty() {
            return 0;
        }
        let chunksize = bound(16, self.blocksize as i64, 512) as usize;
        let mut wait = FragBufWaiting::default();
        let mut bufferid: u32 = 1;
        let mut first = true;
        let mut pos = 0usize;
        let mut remaining = data.len();
        while remaining > 0 {
            let mut send = chunksize.min(remaining);
            let mut buf = FragBuf::new(bufferid);
            bufferid += 1;
            if first {
                first = false;
                buf.data.extend_from_slice(filename.as_bytes());
                buf.data.push(0);
                send = send.saturating_sub(buf.data.len());
            }
            buf.isfile = true;
            buf.isbuffer = isbuffer;
            buf.size = send;
            buf.foffset = pos;
            buf.filename = filename.to_string();
            let end = (pos + send).min(data.len());
            buf.data.extend_from_slice(&data[pos..end]);
            pos += send;
            remaining -= send;
            if send == 0 && buf.data.is_empty() {
                break; // unreachable guard against pathological loops
            }
            add_fragbuf_to_tail(&mut wait, buf);
            // If the (saturating) first send was 0, `remaining` is unchanged
            // but the next iteration is no longer "first", so we progress.
        }
        let n = wait.fragbufcount();
        self.waitlist[FRAG_FILE_STREAM].push_back(wait);
        n
    }

    /// Netchan_CreateFileFragmentsFromBuffer.
    pub fn create_file_fragments_from_buffer(&mut self, filename: &str, data: &[u8]) -> usize {
        self.create_file_fragments_inner(filename, data, true)
    }

    /// Netchan_CreateFileFragments — caller supplies file bytes (no FS here).
    /// Returns 0 for an empty/unreadable "file", like C's filesize<=0 path.
    pub fn create_file_fragments(&mut self, filename: &str, file_bytes: &[u8]) -> usize {
        if file_bytes.is_empty() {
            return 0;
        }
        self.create_file_fragments_inner(filename, file_bytes, false)
    }

    /// Netchan_FragSend: promote waitlists whose current queue is empty.
    pub fn frag_send(&mut self) {
        for i in 0..MAX_STREAMS {
            if !self.fragbufs[i].is_empty() {
                continue;
            }
            if let Some(wait) = self.waitlist[i].pop_front() {
                self.fragbufcount[i] = wait.fragbufcount();
                self.fragbufs[i] = wait.fragbufs;
            }
        }
    }

    /// Netchan_FindBufferById over one incoming stream.
    pub fn find_buffer_by_id(
        &mut self,
        stream: usize,
        id: u32,
        allocate: bool,
    ) -> Option<&mut FragBuf> {
        if let Some(pos) = self.incomingbufs[stream]
            .iter()
            .position(|b| b.bufferid == id)
        {
            return Some(&mut self.incomingbufs[stream][pos]);
        }
        if !allocate {
            return None;
        }
        let mut list = std::mem::take(&mut self.incomingbufs[stream]);
        add_buffer_to_list(&mut list, FragBuf::new(id));
        self.incomingbufs[stream] = list;
        let pos = self
            .incomingbufs[stream]
            .iter()
            .position(|b| b.bufferid == id)?;
        Some(&mut self.incomingbufs[stream][pos])
    }

    /// Netchan_CheckForCompletion. Sets incomingready when the buffer
    /// count equals `intotalbuffers`. A non-contiguous id sequence (lost
    /// fragment) is counted in `lost_fragment_warnings` (C: client-side
    /// "reconnect" command — caller decides; see SUMMARY).
    pub fn check_for_completion(&mut self, stream: usize, intotalbuffers: u32) -> CompletionInfo {
        let mut size: usize = 0;
        let mut c: u32 = 0;
        let mut lost = false;
        for b in &self.incomingbufs[stream] {
            size += b.data.len();
            c += 1;
            if frag_getid(b.bufferid) != c {
                lost = true;
            }
        }
        if self.incomingbufs[stream].is_empty() {
            return CompletionInfo { size: 0, count: 0, complete: false, contiguous: true };
        }
        if lost {
            self.lost_fragment_warnings += 1;
        }
        let complete = c == intotalbuffers;
        if complete {
            self.incomingready[stream] = true;
        }
        CompletionInfo { size, count: c, complete, contiguous: !lost }
    }

    /// Netchan_CopyNormalFragments -> Some(payload) when ready.
    pub fn copy_normal_fragments(&mut self) -> Option<Vec<u8>> {
        if !self.incomingready[FRAG_NORMAL_STREAM] {
            return None;
        }
        if self.incomingbufs[FRAG_NORMAL_STREAM].is_empty() {
            self.incomingready[FRAG_NORMAL_STREAM] = false;
            return None;
        }
        let bufs = std::mem::take(&mut self.incomingbufs[FRAG_NORMAL_STREAM]);
        let mut out = Vec::new();
        for b in &bufs {
            out.extend_from_slice(&b.data);
        }
        self.incomingready[FRAG_NORMAL_STREAM] = false;
        Some(out)
    }

    /// Netchan_CopyFileFragments (exists-check injected; no FS write here —
    /// the reassembled file is returned to the caller).
    pub fn copy_file_fragments(&mut self) -> FileCopyResult {
        self.copy_file_fragments_with(&|_| false)
    }

    pub fn copy_file_fragments_with(
        &mut self,
        file_exists: &dyn Fn(&str) -> bool,
    ) -> FileCopyResult {
        if !self.incomingready[FRAG_FILE_STREAM] {
            return FileCopyResult::NotReady;
        }
        if self.incomingbufs[FRAG_FILE_STREAM].is_empty() {
            self.incomingready[FRAG_FILE_STREAM] = false;
            return FileCopyResult::NotReady;
        }
        // Filename = NUL-terminated string at the head of the first buffer.
        let first = &self.incomingbufs[FRAG_FILE_STREAM][0];
        let name_end = first.data.iter().position(|&b| b == 0).unwrap_or(first.data.len());
        let raw_name = String::from_utf8_lossy(&first.data[..name_end]).into_owned();
        let filename = format!("downloaded/{}", raw_name);
        if filename.is_empty() || raw_name.is_empty() {
            self.flush_incoming(FRAG_FILE_STREAM);
            return FileCopyResult::Rejected;
        }
        if filename.contains("..") {
            self.flush_incoming(FRAG_FILE_STREAM);
            return FileCopyResult::Rejected;
        }
        self.incomingfilename = filename.clone();
        if file_exists(&filename) {
            self.flush_incoming(FRAG_FILE_STREAM);
            return FileCopyResult::AlreadyExists(filename);
        }
        // Assemble: first buffer minus its filename prefix, then the rest.
        let bufs = std::mem::take(&mut self.incomingbufs[FRAG_FILE_STREAM]);
        let mut data = Vec::new();
        for (i, b) in bufs.iter().enumerate() {
            if i == 0 {
                let skip = (name_end + 1).min(b.data.len());
                data.extend_from_slice(&b.data[skip..]);
            } else {
                data.extend_from_slice(&b.data);
            }
        }
        self.incomingready[FRAG_FILE_STREAM] = false;
        FileCopyResult::Written { filename, data }
    }

    /// Netchan_UpdateProgress -> best percent across streams (0.0 = none).
    /// The cvar gating (`net_drawslider`) is left to the caller, as is the
    /// `scr_download` cvar write.
    pub fn update_progress(&self) -> f32 {
        let mut bestpercent: f32 = 0.0;
        for i in 0..MAX_STREAMS {
            if !self.incomingbufs[i].is_empty() {
                let total = frag_getcount(self.incomingbufs[i][0].bufferid);
                let c = self.incomingbufs[i].len() as u32;
                if total > 0 {
                    let percent = 100.0f32 * c as f32 / total as f32;
                    if percent > bestpercent {
                        bestpercent = percent;
                    }
                }
            } else if let Some(front) = self.fragbufs[i].front() {
                if self.fragbufcount[i] > 0 {
                    // C uses the raw bufferid of the head fragment here.
                    let percent = 100.0f32 * front.bufferid as f32 / self.fragbufcount[i] as f32;
                    if percent > bestpercent {
                        bestpercent = percent;
                    }
                }
            }
        }
        bestpercent
    }

    /// Convenience: queue bytes into the reliable staging buffer
    /// (`BF_Write*(&chan->message, ...)` in C caller code).
    pub fn write_reliable(&mut self, bytes: &[u8]) {
        self.message.write_bytes(bytes);
    }
    pub fn write_reliable_string(&mut self, s: &str) {
        self.message.write_string(s);
    }

    // -- transmit -----------------------------------------------------------

    /// Netchan_TransmitBits. `data`/`length_bits` is the unreliable payload.
    pub fn transmit_bits(
        &mut self,
        transport: &mut dyn Transport,
        data: &[u8],
        length_bits: usize,
        now: f64,
    ) -> TransmitOutcome {
        let mut out = TransmitOutcome::default();
        // check for message overflow
        if self.message.check_overflow() {
            out.message_overflow = true;
            return out;
        }

        // If the remote side dropped the last reliable message, resend it.
        let mut send_reliable = false;
        let mut send_resending = false;
        if self.incoming_acknowledged > self.last_reliable_sequence
            && self.incoming_reliable_acknowledged != self.reliable_sequence
        {
            send_reliable = true;
            send_resending = true;
        }
        out.send_resending = send_resending;

        // Prepare a fresh reliable buffer only when none is unacked.
        if self.reliable_length == 0 {
            self.frag_send();

            let mut send_from_regular = self.message.num_bytes_written() > 0;
            let mut send_from_frag = [false; MAX_STREAMS];
            for i in 0..MAX_STREAMS {
                if !self.fragbufs[i].is_empty() {
                    send_from_frag[i] = true;
                }
            }

            // Stall regular reliable payload while a normal-stream fragment
            // is in flight; if it grows past MAX_RELIABLE_PAYLOAD, push it
            // through fragmentation instead (queued behind current frags).
            if send_from_regular && send_from_frag[FRAG_NORMAL_STREAM] {
                send_from_regular = false;
                if self.message.num_bytes_written() > MAX_RELIABLE_PAYLOAD {
                    let staged: Vec<u8> = self.message.written_data().to_vec();
                    self.message.clear();
                    self.create_fragments_(&staged);
                }
            }

            let mut send_frag = false;
            for i in 0..MAX_STREAMS {
                self.frag_startpos[i] = 0;
                self.reliable_fragment[i] = false;
                self.reliable_fragid[i] = 0;
                self.frag_length[i] = 0;
                if send_from_frag[i] {
                    send_frag = true;
                }
            }

            if send_from_regular || send_frag {
                self.reliable_sequence ^= 1;
                send_reliable = true;
            }

            if send_from_regular {
                let staged_bits = self.message.num_bits_written();
                self.reliable_buf.clear();
                self.reliable_length = 0;
                append_bits(
                    &mut self.reliable_buf,
                    &mut self.reliable_length,
                    self.message.written_data(),
                    staged_bits,
                );
                self.message.clear();
                for i in 0..MAX_STREAMS {
                    self.frag_startpos[i] = self.reliable_length as i32;
                }
            }

            for i in 0..MAX_STREAMS {
                if !send_from_frag[i] {
                    continue;
                }
                let (fragment_size_check, frag_bytes_len) = match self.fragbufs[i].front() {
                    Some(pbuf) => {
                        let check = if pbuf.isfile && !pbuf.isbuffer {
                            pbuf.size // C quirk: excludes filename prefix
                        } else {
                            pbuf.data.len()
                        };
                        (check, pbuf.data.len())
                    }
                    None => continue,
                };
                let newpayloadsize =
                    ((self.reliable_length + (fragment_size_check << 3)) + 7) >> 3;
                if newpayloadsize < MAX_RELIABLE_PAYLOAD {
                    let pbuf = self.fragbufs[i].pop_front().expect("checked front");
                    self.reliable_fragid[i] =
                        make_fragid(pbuf.bufferid, self.fragbufcount[i] as u32);
                    // Deviation: C reads non-buffer file chunks from disk
                    // here; this port preloads the bytes (see SUMMARY).
                    let frag_bits = pbuf.data.len() * 8;
                    append_bits(&mut self.reliable_buf, &mut self.reliable_length, &pbuf.data, frag_bits);
                    self.frag_length[i] = frag_bits as i32;
                    self.reliable_fragment[i] = true;
                    for j in (i + 1)..MAX_STREAMS {
                        self.frag_startpos[j] += self.frag_length[i];
                    }
                    let _ = frag_bytes_len;
                }
            }
        }

        // Build packet.
        let mut send = SizeBuf::new("NetSend", NET_MAX_MESSAGE);
        let mut w1 = self.outgoing_sequence;
        if send_reliable {
            w1 |= 1u32 << 31;
        }
        let mut w2 = self.incoming_sequence;
        if self.incoming_reliable_sequence != 0 {
            w2 |= 1u32 << 31;
        }
        let mut send_reliable_fragment = false;
        for i in 0..MAX_STREAMS {
            if self.reliable_fragment[i] {
                send_reliable_fragment = true;
                break;
            }
        }
        if send_reliable && send_reliable_fragment {
            w1 |= 1u32 << 30;
        }
        self.outgoing_sequence = self.outgoing_sequence.wrapping_add(1);
        self.last_sent = now;

        send.write_long(w1);
        send.write_long(w2);
        if self.sock == NetSrc::Client {
            send.write_word(self.qport as u16);
        }
        if send_reliable && send_reliable_fragment {
            for i in 0..MAX_STREAMS {
                if self.reliable_fragment[i] {
                    send.write_byte(1);
                    send.write_long(self.reliable_fragid[i]);
                    send.write_long(self.frag_startpos[i] as u32);
                    send.write_long(self.frag_length[i] as u32);
                } else {
                    send.write_byte(0);
                }
            }
        }
        let hdr_size = send.num_bytes_written();

        if send_reliable {
            let bits = self.reliable_length;
            // clone to satisfy the borrow checker (self vs send is fine,
            // but write_bits takes &mut send and &[u8] of self buffer)
            let rel = self.reliable_buf.clone();
            send.write_bits(&rel, bits);
            self.last_reliable_sequence = self.outgoing_sequence.wrapping_sub(1);
        }

        // Unreliable payload only if it fits.
        if send.num_bits_left() >= length_bits {
            send.write_bits(data, length_bits);
        } else {
            self.unreliable_overflow_count += 1;
            out.unreliable_overflow = true;
        }

        // Pad tiny packets to 16 bytes (svc_nop = 1).
        if send.num_bytes_written() < 16 {
            let start = send.num_bytes_written();
            for _ in start..16 {
                send.write_byte(1);
            }
        }

        let pkt_len = send.num_bytes_written();
        self.note_flow(
            FLOW_OUTGOING,
            (pkt_len + UDP_HEADER_SIZE) as i32,
            now,
        );
        self.update_flow(now);

        let size1 = pkt_len;
        // NEEDS: Huff_CompressPacket when self.compress (stub: identity).
        let size2 = pkt_len;
        self.total_sended += size2;
        self.total_sended_uncompressed += size1;

        if !self.playback_demo {
            if self.split && pkt_len > self.maxpacket as usize && self.maxpacket > 0 {
                let id = self.splitid;
                self.splitid = self.splitid.wrapping_add(1);
                let packets = split_into_packets(send.written_data(), self.maxpacket, id);
                for p in &packets {
                    transport.send_packet(self.sock, &self.remote_address, p);
                }
                out.via_split = true;
            } else {
                let bytes = send.written_data().to_vec();
                transport.send_packet(self.sock, &self.remote_address, &bytes);
            }
        }

        if self.rate == 0.0 {
            self.rate = DEFAULT_RATE;
        }
        let frate = 1.0 / self.rate;
        if self.cleartime < now {
            self.cleartime = now;
        }
        self.cleartime += (pkt_len + UDP_HEADER_SIZE) as f64 * frate;

        out.packet_len = pkt_len;
        out.header_bytes = hdr_size;
        out.send_reliable = send_reliable;
        out.send_reliable_fragment = send_reliable && send_reliable_fragment;
        out
    }

    /// Netchan_Transmit (byte-length unreliable payload).
    pub fn transmit(
        &mut self,
        transport: &mut dyn Transport,
        data: &[u8],
        now: f64,
    ) -> TransmitOutcome {
        self.transmit_bits(transport, data, data.len() * 8, now)
    }

    // -- receive ------------------------------------------------------------

    /// Netchan_Process. `packet` is the full datagram payload (post
    /// NET_GetPacket / NetSplit reassembly), `from` its source address.
    pub fn process(&mut self, from: &NetAdr, packet: &[u8], now: f64) -> ProcessOutcome {
        if !self.playback_demo && !from.compare_adr(&self.remote_address) {
            return ProcessOutcome::WrongAddress;
        }
        if packet.len() < 8 {
            return ProcessOutcome::TooShort;
        }
        let mut msg = SizeBuf::from_slice("NetMessage", packet);
        let sequence_raw = match msg.try_read_long() {
            Some(v) => v,
            None => return ProcessOutcome::TooShort,
        };
        let sequence_ack_raw = match msg.try_read_long() {
            Some(v) => v,
            None => return ProcessOutcome::TooShort,
        };
        if self.sock == NetSrc::Server {
            // C reads qport into an unused local (compare is by full
            // address above); recorded here for parity/diagnostics.
            match msg.try_read_word() {
                Some(q) => self.last_seen_qport = q as i32,
                None => return ProcessOutcome::TooShort,
            }
        }

        let reliable_message = sequence_raw >> 31;
        let reliable_ack = sequence_ack_raw >> 31;
        let message_contains_fragments = (sequence_raw & (1u32 << 30)) != 0;

        let mut fragid = [0u32; MAX_STREAMS];
        let mut frag_message = [false; MAX_STREAMS];
        let mut frag_offset = [0i32; MAX_STREAMS];
        let mut frag_length = [0i32; MAX_STREAMS];
        if message_contains_fragments {
            for i in 0..MAX_STREAMS {
                match msg.try_read_byte() {
                    Some(0) => {}
                    Some(_) => {
                        frag_message[i] = true;
                        let fid = match msg.try_read_long() {
                            Some(v) => v,
                            None => return ProcessOutcome::TooShort,
                        };
                        let off = match msg.try_read_long() {
                            Some(v) => v,
                            None => return ProcessOutcome::TooShort,
                        };
                        let len = match msg.try_read_long() {
                            Some(v) => v,
                            None => return ProcessOutcome::TooShort,
                        };
                        fragid[i] = fid;
                        frag_offset[i] = off as i32;
                        frag_length[i] = len as i32;
                    }
                    None => return ProcessOutcome::TooShort,
                }
            }
        }

        let mut sequence = sequence_raw;
        sequence &= !(1u32 << 31);
        sequence &= !(1u32 << 30);
        let mut sequence_ack = sequence_ack_raw;
        sequence_ack &= !(1u32 << 31);

        // Discard stale or duplicated packets.
        if sequence <= self.incoming_sequence {
            return if sequence == self.incoming_sequence {
                ProcessOutcome::Duplicate(sequence)
            } else {
                ProcessOutcome::OutOfOrder(sequence)
            };
        }

        let net_drop = sequence as i64 - (self.incoming_sequence as i64 + 1);
        self.last_net_drop = net_drop as i32;
        if net_drop > 0 {
            self.drop_count += 1;
        }

        // Ack clearing uses the OLD incoming_acknowledged (C order).
        if reliable_ack == self.reliable_sequence {
            if self.incoming_acknowledged.wrapping_add(1) >= self.last_reliable_sequence {
                self.reliable_length = 0;
                self.reliable_buf.clear();
            }
        }

        self.incoming_sequence = sequence;
        self.incoming_acknowledged = sequence_ack;
        self.incoming_reliable_acknowledged = reliable_ack;
        if reliable_message != 0 {
            self.incoming_reliable_sequence ^= 1;
        }
        self.last_received = now;

        self.note_flow(FLOW_INCOMING, (packet.len() + UDP_HEADER_SIZE) as i32, now);
        self.update_flow(now);
        let _hdr_bits = msg.num_bits_read();
        // NEEDS: Huff_DecompressPacket when self.compress (stub: identity).
        self.total_received += packet.len();
        self.total_received_uncompressed += packet.len();
        self.good_count += 1;

        // Payload = everything after the header.
        let hdr_bytes = msg.num_bytes_written();
        let mut work: Vec<u8> = packet[hdr_bytes.min(packet.len())..].to_vec();
        let mut work_bits = work.len() * 8;
        // Trailing bits of the last byte beyond the sender's bit count are
        // not tracked in C either (BF_GetMaxBytes based); byte payloads are
        // the norm for this channel.

        if message_contains_fragments {
            for i in 0..MAX_STREAMS {
                if !frag_message[i] {
                    continue;
                }
                let inbufferid = frag_getid(fragid[i]);
                let intotalbuffers = frag_getcount(fragid[i]);
                let _ = inbufferid;
                let off = frag_offset[i];
                let flen = frag_length[i];
                if fragid[i] != 0 && off >= 0 && flen >= 0 {
                    // Correct-offset copy (C literally reads via msg at the
                    // header position, ignoring frag_offset for the copy —
                    // see SUMMARY deviation). Destination: incoming buffer.
                    let off_u = off as usize;
                    let len_u = (flen as usize).min(work_bits.saturating_sub(off_u));
                    if off_u <= work_bits {
                        let chunk = extract_bits(&work, off_u, len_u);
                        if let Some(pbuf) = self.find_buffer_by_id(i, fragid[i], true) {
                            pbuf.data = chunk;
                        }
                    }
                    self.check_for_completion(i, intotalbuffers);
                }
                // Excise this fragment from the payload stream (C does so
                // even when fragid==0) and shift later offsets left.
                if off >= 0 && flen > 0 {
                    excise_bits_vec(&mut work, &mut work_bits, off as usize, flen as usize);
                }
                for j in (i + 1)..MAX_STREAMS {
                    frag_offset[j] -= frag_length[i];
                }
            }
            if work_bits == 0 {
                return ProcessOutcome::NoPayload;
            }
        }

        let nbytes = (work_bits + 7) / 8;
        let mut payload = work;
        payload.truncate(nbytes.min(payload.len()));
        ProcessOutcome::Accepted(payload)
    }

    /// Pull one packet from the transport and process it
    /// (NET_GetPacket + Netchan_Process, minus NetSplit reassembly which
    /// the caller may run beforehand via `netsplit.get_long`).
    pub fn receive_one(
        &mut self,
        transport: &mut dyn Transport,
        now: f64,
    ) -> Option<ProcessOutcome> {
        let (from, packet) = transport.recv_packet(self.sock)?;
        Some(self.process(&from, &packet, now))
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct CompletionInfo {
    pub size: usize,
    pub count: u32,
    pub complete: bool,
    pub contiguous: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FileCopyResult {
    NotReady,
    Rejected,
    AlreadyExists(String),
    Written { filename: String, data: Vec<u8> },
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TransmitOutcome {
    pub packet_len: usize,
    pub header_bytes: usize,
    pub send_reliable: bool,
    pub send_resending: bool,
    pub send_reliable_fragment: bool,
    pub unreliable_overflow: bool,
    pub message_overflow: bool,
    pub via_split: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ProcessOutcome {
    Accepted(Vec<u8>),
    /// Valid packet, payload fully consumed by fragments (C returns false).
    NoPayload,
    WrongAddress,
    TooShort,
    Duplicate(u32),
    OutOfOrder(u32),
}
impl ProcessOutcome {
    pub fn is_accepted(&self) -> bool {
        matches!(self, ProcessOutcome::Accepted(_))
    }
}

// ===========================================================================
// Connectionless (out-of-band) — Netchan_OutOfBand[Print]
// ===========================================================================

/// Build + (unless playback) send an out-of-band datagram: `i32 -1` + data.
pub fn netchan_out_of_band(
    transport: &mut dyn Transport,
    sock: NetSrc,
    adr: &NetAdr,
    data: &[u8],
    playback_demo: bool,
) -> Vec<u8> {
    let mut send = SizeBuf::new("SequencePacket", NET_MAX_PAYLOAD);
    send.write_long(u32::MAX); // -1
    send.write_bytes(data);
    let packet: Vec<u8> = send.written_data().to_vec();
    if !playback_demo {
        transport.send_packet(sock, adr, &packet);
    }
    packet
}

/// Netchan_OutOfBandPrint: text form (no varargs in Rust).
pub fn netchan_out_of_band_print(
    transport: &mut dyn Transport,
    sock: NetSrc,
    adr: &NetAdr,
    text: &str,
    playback_demo: bool,
) -> Vec<u8> {
    netchan_out_of_band(transport, sock, adr, text.as_bytes(), playback_demo)
}

/// True if `packet` starts with the -1 connectionless sequence word.
pub fn is_out_of_band(packet: &[u8]) -> bool {
    packet.len() >= 4 && u32::from_le_bytes([packet[0], packet[1], packet[2], packet[3]]) == u32::MAX
}

// ===========================================================================
// Tests
// ===========================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[derive(Default)]
    struct MockTransport {
        sent: Vec<(NetSrc, NetAdr, Vec<u8>)>,
        inbox: VecDeque<(NetAdr, Vec<u8>)>,
    }
    impl Transport for MockTransport {
        fn send_packet(&mut self, sock: NetSrc, to: &NetAdr, data: &[u8]) {
            self.sent.push((sock, *to, data.to_vec()));
        }
        fn recv_packet(&mut self, _sock: NetSrc) -> Option<(NetAdr, Vec<u8>)> {
            self.inbox.pop_front()
        }
    }
    impl MockTransport {
        fn take_last(&mut self) -> Vec<u8> {
            self.sent.pop().expect("packet sent").2
        }
        fn drain(&mut self) -> Vec<Vec<u8>> {
            self.sent.drain(..).map(|t| t.2).collect()
        }
    }

    fn pair() -> (NetChan, NetChan) {
        let server_adr = NetAdr::ip(127, 0, 0, 1, PORT_SERVER);
        let client_adr = NetAdr::ip(127, 0, 0, 1, 27005);
        // Note: port stored host-order in this port (see dedup note).
        let client = NetChan::new(NetSrc::Client, server_adr, 4242, 0.0);
        let server = NetChan::new(NetSrc::Server, client_adr, 0, 0.0);
        (client, server)
    }

    #[test]
    fn fragid_roundtrip() {
        assert_eq!(make_fragid(3, 7), 0x0003_0007);
        assert_eq!(frag_getid(make_fragid(3, 7)), 3);
        assert_eq!(frag_getcount(make_fragid(3, 7)), 7);
        assert_eq!(make_fragid(0x1_ffff, 0x2_1234), make_fragid(0xffff, 0x1234));
    }

    #[test]
    fn setup_defaults() {
        let (c, _s) = pair();
        assert_eq!(c.incoming_sequence, 0);
        assert_eq!(c.outgoing_sequence, 1);
        assert_eq!(c.rate, DEFAULT_RATE);
        assert!(!c.compress);
        assert_eq!(c.qport, 4242);
    }

    #[test]
    fn out_of_band_is_connectionless() {
        let mut t = MockTransport::default();
        let adr = NetAdr::ip(10, 0, 0, 1, PORT_MASTER);
        let pkt = netchan_out_of_band_print(&mut t, NetSrc::Client, &adr, "ping", false);
        assert!(is_out_of_band(&pkt));
        assert_eq!(&pkt[4..], b"ping");
        assert_eq!(t.sent.len(), 1);
        assert_eq!(t.sent[0].2, pkt);
        // playback demo: built but not sent
        let pkt2 = netchan_out_of_band(&mut t, NetSrc::Client, &adr, b"x", true);
        assert!(is_out_of_band(&pkt2));
        assert_eq!(t.sent.len(), 1);
        assert!(!is_out_of_band(b"\x01\x00\x00\x00rest"));
        assert!(!is_out_of_band(b"\xff"));
    }

    #[test]
    fn unreliable_roundtrip_and_ack_fields() {
        let (mut a, mut b) = pair();
        let mut ta = MockTransport::default();
        let mut tb = MockTransport::default();
        let out = a.transmit(&mut ta, b"hello", 1.0);
        assert_eq!(out.packet_len, 16); // header 10 (client qport) + 5 -> padded to 16
        assert!(out.packet_len >= 16);
        let pkt = ta.take_last();
        let b_addr = b.remote_address;
        let res = b.process(&b_addr, &pkt, 1.0);
        // payload after header; padding 0x01 bytes trail the payload
        match res {
            ProcessOutcome::Accepted(payload) => {
                assert_eq!(&payload[..5], b"hello");
            }
            other => panic!("expected Accepted, got {:?}", other),
        }
        assert_eq!(b.incoming_sequence, 1);
        assert_eq!(b.incoming_reliable_sequence, 0); // packet had no reliable bit
        assert_eq!(b.good_count, 1);
        assert_eq!(b.last_seen_qport, 4242);
        // B replies: its ack word must name seq 1
        b.transmit(&mut tb, b"", 1.1);
        let reply = tb.take_last();
        let a_addr = a.remote_address;
        let r = a.process(&a_addr, &reply, 1.1);
        assert!(matches!(r, ProcessOutcome::Accepted(_)));
        assert_eq!(a.incoming_acknowledged, 1);
    }

    #[test]
    fn reliable_ack_clears_buffer_and_toggles() {
        let (mut a, mut b) = pair();
        let mut ta = MockTransport::default();
        let mut tb = MockTransport::default();
        a.write_reliable(b"RELIABLE");
        let out1 = a.transmit(&mut ta, b"", 1.0);
        assert!(out1.send_reliable);
        assert_eq!(a.reliable_sequence, 1);
        assert_eq!(a.last_reliable_sequence, 1);
        assert!(a.reliable_length > 0);
        let pkt1 = ta.take_last();
        let b_addr = b.remote_address;
        let r1 = b.process(&b_addr, &pkt1, 1.0);
        assert!(r1.is_accepted());
        assert_eq!(b.incoming_reliable_sequence, 1);
        // B acks back (empty transmit still carries ack+reliable-ack bits)
        b.transmit(&mut tb, b"", 1.05);
        let ack = tb.take_last();
        let a_addr = a.remote_address;
        let _ = a.process(&a_addr, &ack, 1.05);
        assert_eq!(a.reliable_length, 0, "reliable payload must be cleared on ack");
        // Next reliable message toggles the sequence bit back to 0.
        a.write_reliable(b"NEXT");
        a.transmit(&mut ta, b"", 1.1);
        assert_eq!(a.reliable_sequence, 0);
        assert_eq!(a.last_reliable_sequence, 2);
    }

    #[test]
    fn resend_detected_after_higher_ack_without_reliable() {
        let (mut a, mut b) = pair();
        let mut ta = MockTransport::default();
        let mut tb = MockTransport::default();
        a.write_reliable(b"LOST");
        a.transmit(&mut ta, b"", 1.0);
        let _lost = ta.take_last(); // reliable seq 1 dropped on the floor
        // seq 2: reliable still pending, no resend yet (ack not advanced)
        let out2 = a.transmit(&mut ta, b"u", 1.01);
        assert!(!out2.send_reliable);
        let pkt2 = ta.take_last();
        let b_addr = b.remote_address;
        let r = b.process(&b_addr, &pkt2, 1.01);
        assert!(r.is_accepted());
        // B's next packet acks seq 2 but its reliable-ack bit (0) != A's (1)
        b.transmit(&mut tb, b"", 1.02);
        let back = tb.take_last();
        let a_addr = a.remote_address;
        let _ = a.process(&a_addr, &back, 1.02);
        assert_eq!(a.incoming_acknowledged, 2);
        assert!(a.incoming_acknowledged > a.last_reliable_sequence);
        // ... so the next transmit must resend the reliable payload.
        let out3 = a.transmit(&mut ta, b"", 1.03);
        assert!(out3.send_resending);
        assert!(out3.send_reliable);
        let pkt3 = ta.take_last();
        let r3 = b.process(&b_addr, &pkt3, 1.03);
        match r3 {
            ProcessOutcome::Accepted(p) => assert_eq!(&p[..4], b"LOST"),
            other => panic!("resent reliable not delivered: {:?}", other),
        }
    }

    #[test]
    fn duplicate_and_stale_and_wrong_address_dropped() {
        let (mut a, mut b) = pair();
        let mut ta = MockTransport::default();
        a.transmit(&mut ta, b"x", 1.0);
        let pkt = ta.take_last();
        let b_addr = b.remote_address;
        assert!(b.process(&b_addr, &pkt, 1.0).is_accepted());
        assert_eq!(
            b.process(&b_addr, &pkt, 1.0),
            ProcessOutcome::Duplicate(1)
        );
        let wrong = NetAdr::ip(9, 9, 9, 9, PORT_SERVER);
        assert_eq!(
            b.process(&wrong, &pkt, 1.0),
            ProcessOutcome::WrongAddress
        );
        // a later genuine packet advances the window; the old one is stale
        a.transmit(&mut ta, b"y", 1.01);
        let pkt2 = ta.take_last();
        assert!(b.process(&b_addr, &pkt2, 1.01).is_accepted());
        assert_eq!(
            b.process(&b_addr, &pkt, 1.02),
            ProcessOutcome::OutOfOrder(1)
        );
        assert_eq!(b.process(&b_addr, b"\x01\x00", 1.02), ProcessOutcome::TooShort);
    }

    #[test]
    fn dropped_packets_counted() {
        let (mut a, mut b) = pair();
        let mut ta = MockTransport::default();
        a.transmit(&mut ta, b"1", 1.0);
        let _ = ta.take_last(); // seq1 lost
        a.transmit(&mut ta, b"2", 1.01);
        let pkt = ta.take_last();
        let b_addr = b.remote_address;
        assert!(b.process(&b_addr, &pkt, 1.01).is_accepted());
        assert_eq!(b.drop_count, 1);
        assert_eq!(b.last_net_drop, 1);
    }

    /// Interleaved pump: A transmits one fragment, B processes, B transmits
    /// ack back, A processes (clears reliable) — repeat until B is ready.
    /// Mirrors how the engine loop drives Netchan_Transmit/Process.
    fn pump_until_ready(
        a: &mut NetChan,
        b: &mut NetChan,
        ta: &mut MockTransport,
        tb: &mut MockTransport,
        stream: usize,
        max_rounds: usize,
    ) {
        let mut now = 2.0f64;
        let b_addr = b.remote_address;
        let a_addr = a.remote_address;
        for _ in 0..max_rounds {
            a.transmit(ta, b"", now);
            for pkt in ta.drain() {
                let _ = b.process(&b_addr, &pkt, now);
            }
            if b.incomingready[stream] {
                return;
            }
            b.transmit(tb, b"", now + 0.001);
            for pkt in tb.drain() {
                let _ = a.process(&a_addr, &pkt, now + 0.001);
            }
            now += 0.01;
        }
        panic!("channel never became ready on stream {}", stream);
    }

    #[test]
    fn normal_fragments_roundtrip() {
        let (mut a, mut b) = pair();
        a.blocksize = 16;
        let mut ta = MockTransport::default();
        let mut tb = MockTransport::default();
        let data: Vec<u8> = (0..40u8).collect();
        let chunks = a.create_fragments(&data);
        assert_eq!(chunks, 3); // 16 + 16 + 8
        pump_until_ready(&mut a, &mut b, &mut ta, &mut tb, FRAG_NORMAL_STREAM, 10);
        assert!(b.incoming_ready());
        let got = b.copy_normal_fragments().expect("ready fragments");
        assert_eq!(got, data);
        assert!(!b.incoming_ready());
        assert_eq!(b.copy_normal_fragments(), None);
    }

    #[test]
    fn file_fragments_roundtrip_and_path_rejection() {
        let (mut a, mut b) = pair();
        a.blocksize = 32;
        let mut ta = MockTransport::default();
        let mut tb = MockTransport::default();
        let data: Vec<u8> = (0..100u8).map(|i| i.wrapping_mul(7)).collect();
        let n = a.create_file_fragments_from_buffer("decal.dat", &data);
        assert!(n >= 4);
        pump_until_ready(&mut a, &mut b, &mut ta, &mut tb, FRAG_FILE_STREAM, 20);
        match b.copy_file_fragments() {
            FileCopyResult::Written { filename, data: got } => {
                assert_eq!(filename, "downloaded/decal.dat");
                assert_eq!(got, data);
            }
            other => panic!("expected Written, got {:?}", other),
        }
        assert_eq!(b.incomingfilename, "downloaded/decal.dat");

        // ".." in the requested name must be rejected and flushed.
        let (mut a2, mut b2) = pair();
        a2.blocksize = 32;
        let mut ta2 = MockTransport::default();
        let mut tb2 = MockTransport::default();
        a2.create_file_fragments_from_buffer("../evil", b"payload-bytes-1234567890");
        pump_until_ready(&mut a2, &mut b2, &mut ta2, &mut tb2, FRAG_FILE_STREAM, 20);
        assert_eq!(b2.copy_file_fragments(), FileCopyResult::Rejected);
        assert!(b2.incomingbufs[FRAG_FILE_STREAM].is_empty());
    }

    #[test]
    fn choke_can_packet_and_cleartime() {
        let (mut a, _b) = pair();
        let mut t = MockTransport::default();
        // Remote (non-loopback): free at first, choked right after a send.
        assert!(a.can_packet(5.0));
        a.transmit(&mut t, b"1234567890", 5.0);
        let ct = a.cleartime;
        assert!(ct > 5.0);
        assert!(!a.can_packet(5.0));
        assert!(a.can_packet(ct + 1.0));
        // Loopback: never choked (net_chokeloop off), cleartime reset to now.
        let mut lb = NetChan::new(NetSrc::Client, NetAdr::loopback(), 1, 0.0);
        let mut t2 = MockTransport::default();
        lb.transmit(&mut t2, b"abc", 3.0);
        assert!(lb.can_packet(3.0));
        assert_eq!(lb.cleartime, 3.0);
    }

    #[test]
    fn reliable_plus_unreliable_in_one_packet() {
        let (mut a, mut b) = pair();
        let mut ta = MockTransport::default();
        a.write_reliable(b"REL!");
        a.transmit(&mut ta, b"UNREL", 1.0);
        let pkt = ta.take_last();
        let b_addr = b.remote_address;
        let r = b.process(&b_addr, &pkt, 1.0);
        match r {
            ProcessOutcome::Accepted(p) => {
                assert_eq!(&p[..9], b"REL!UNREL");
            }
            other => panic!("{:?}", other),
        }
        assert_eq!(b.incoming_reliable_sequence, 1);
    }

    #[test]
    fn netsplit_roundtrip_out_of_order_and_dup() {
        let data: Vec<u8> = (0..3000u32).map(|i| (i % 251) as u8).collect();
        let packets = split_into_packets(&data, 512, 77);
        assert!(packets.len() > 5);
        for p in &packets {
            assert!(is_out_of_band(p) == false);
            assert_eq!(
                u32::from_le_bytes([p[0], p[1], p[2], p[3]]),
                NETSPLIT_SIGNATURE
            );
            assert!(p.len() <= 512);
        }
        let mut rx = Netsplit::new();
        let mut got = None;
        // deliver in reverse order, with the first packet duplicated
        let mut order: Vec<usize> = (0..packets.len()).rev().collect();
        order.push(0);
        for idx in order {
            if let Some(full) = rx.get_long(&packets[idx], false) {
                got = Some(full);
            }
        }
        assert_eq!(got.expect("reassembled"), data);
        assert_eq!(rx.total_received, 3000);
        // too-short packet ignored
        assert!(rx.get_long(b"\xff\xff\xff\xff", false).is_none());
        // send via transport produces identical packets
        let mut t = MockTransport::default();
        let n = net_split_send_long(
            &mut t, NetSrc::Server, &NetAdr::loopback(), &data, 512, 77, false,
        );
        assert_eq!(n, packets.len());
        assert_eq!(t.sent[0].2, packets[0]);
    }

    #[test]
    fn split_channel_uses_netsplit_when_oversized() {
        let (mut a, _b) = pair();
        a.split = true;
        a.maxpacket = 64;
        let mut t = MockTransport::default();
        let big = vec![42u8; 500];
        a.write_reliable(&big);
        a.transmit(&mut t, b"", 1.0);
        // header(10) + 500 reliable bytes > maxpacket -> split packets
        assert!(t.sent.len() > 1);
        assert_eq!(a.splitid, 1);
        let mut rx = Netsplit::new();
        let mut got = None;
        for (_, _, p) in &t.sent {
            if let Some(full) = rx.get_long(p, false) {
                got = Some(full);
            }
        }
        let full = got.expect("split packet reassembled");
        assert_eq!(&full[10..510], big.as_slice());
    }

    #[test]
    fn sizebuf_bit_semantics() {
        let mut sb = SizeBuf::new("t", 64);
        sb.write_long(0xDEAD_BEEF);
        sb.write_word(0x1234);
        sb.write_byte(0xAB);
        sb.write_string("hi");
        assert_eq!(sb.num_bytes_written(), 4 + 2 + 1 + 3);
        let mut rd = SizeBuf::from_slice("t", sb.written_data());
        assert_eq!(rd.read_long(), 0xDEAD_BEEF);
        assert_eq!(rd.read_word(), 0x1234);
        assert_eq!(rd.read_byte(), 0xAB);
        assert_eq!(rd.read_string(), "hi");
        // excise middle bits: C BF_ExciseBits(startbit=8, bitstoremove=16)
        // удаляет ровно байты [1,2) i.e. биты [8,24): второй A и первый B.
        let mut b2 = SizeBuf::new("t", 16);
        b2.write_bytes(b"AABBCC");
        b2.excise_bits(8, 16);
        assert_eq!(b2.written_data(), b"ABCC");
        assert_eq!(b2.num_bits_written(), 48 - 16);
        // overflow sticks once capacity exceeded
        let mut small = SizeBuf::new("s", 2);
        small.write_bytes(b"toolong!");
        assert!(small.check_overflow());
    }

    #[test]
    fn flow_accounting_advances() {
        let (mut a, mut b) = pair();
        let mut ta = MockTransport::default();
        a.transmit(&mut ta, b"12345678", 10.0);
        let pkt = ta.take_last();
        let b_addr = b.remote_address;
        let _ = b.process(&b_addr, &pkt, 10.0);
        assert!(a.flow[FLOW_OUTGOING].totalbytes > 0);
        assert!(b.flow[FLOW_INCOMING].totalbytes > 0);
        // after FLOW_INTERVAL has passed, recompute touches nextcompute
        a.update_flow(10.0 + FLOW_INTERVAL + 0.01);
        assert!(a.flow[FLOW_OUTGOING].nextcompute > 10.0);
        let rep = a.report_flow();
        assert!(rep.outgoing_bytes > 0);
        assert!(rep.message().contains("from server"));
    }

    #[test]
    fn progress_and_receive_via_transport_trait() {
        let (mut a, mut b) = pair();
        a.blocksize = 16;
        let mut t = MockTransport::default();
        a.create_fragments(&[7u8; 20]);
        assert!(a.update_progress() >= 0.0);
        a.transmit(&mut t, b"", 1.0);
        let pkt = t.take_last();
        // deliver through recv_packet queue
        t.inbox.push_back((b.remote_address, pkt));
        let r = b.receive_one(&mut t, 1.0).expect("packet received");
        assert!(matches!(r, ProcessOutcome::NoPayload | ProcessOutcome::Accepted(_)));
        assert_eq!(b.incomingbufs[FRAG_NORMAL_STREAM].len(), 1);
        // progress reflects 1 of 2 fragments
        assert_eq!(b.update_progress(), 50.0);
    }

    #[test]
    fn netadr_compare_semantics() {
        let ip1 = NetAdr::ip(1, 2, 3, 4, 100);
        let ip2 = NetAdr::ip(1, 2, 3, 4, 200);
        assert!(!ip1.compare_adr(&ip2)); // port differs
        assert!(ip1.compare_base_adr(&ip2));
        assert!(NetAdr::loopback().compare_adr(&NetAdr::loopback()));
        assert!(NetAdr::loopback().is_local_address());
        assert!(!ip1.is_local_address());
        assert_eq!(NetAdr::loopback().to_string_adr(), "loopback");
        assert_eq!(ip1.to_string_adr(), "1.2.3.4:100");
    }

    #[test]
    fn empty_reliable_and_empty_unreliable_still_sends_packet() {
        let (mut a, _b) = pair();
        let mut t = MockTransport::default();
        let out = a.transmit(&mut t, b"", 1.0);
        assert!(!out.send_reliable);
        assert_eq!(t.sent.len(), 1);
        assert!(t.sent[0].2.len() >= 16); // padded
        assert!(t.sent[0].2.iter().skip(10).all(|&x| x == 1));
    }
}
