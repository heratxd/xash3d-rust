//! Port of `engine/common/net_buffer.c` + `net_buffer.h` (Xash3D).
//!
//! Bitstream reader/writer over a caller-owned byte slice — the C
//! `sizebuf_t.pData` pointer becomes `&mut [u8]`, so no `unsafe` is needed.
//! All bit/byte order, bounds and overflow semantics mirror the C code:
//! bits are LSB-first within the stream and dwords are little-endian.
//!
//! Deviations are only where C is UB / would read out of bounds, and are
//! marked `guard:` (invalid bit counts, negative positions, partial final
//! dword when the slice is not a multiple of 4 bytes, NaN angle casts) or
//! called out in SUMMARY.md (`BF_ReadBitFloat`, `BF_ReadStringExt`).

#![allow(non_snake_case, non_camel_case_types)]

// ---------------------------------------------------------------------------
// Types/constants pulled from common.h / engine_features.h.
// integrator: dedup these against the real common.h port.
// ---------------------------------------------------------------------------

pub use xtypes::{byte, uint, word};
pub type dword = u32;
pub type qboolean = bool;
pub type vec3_t = [f32; 3];

/// `MAX_SYSPATH` = `PATH_MAX` (common.h fallback 4096).
pub const MAX_SYSPATH: usize = 4096;
/// `ENGINE_WRITE_LARGE_COORD` (engine_features.h).
pub const ENGINE_WRITE_LARGE_COORD: u32 = 1 << 0;

/// `BIT(n)` = `1U << n` (common.h). Only defined for `n < 32`.
#[inline]
pub const fn BIT(n: u32) -> u32 {
    1u32 << n
}

/// `PAD_NUMBER(num, boundary)` (net_buffer.h).
#[inline]
pub const fn PAD_NUMBER(num: i32, boundary: i32) -> i32 {
    ((num + (boundary - 1)) / boundary) * boundary
}

/// `BitByte(bits)` (net_buffer.h).
#[inline]
pub fn BitByte(bits: i32) -> i32 {
    PAD_NUMBER(bits, 8) >> 3
}

/// `LittleLong` (common.h): identity on LE, byte-swap on BE.
#[inline]
pub fn LittleLong(x: u32) -> u32 {
    #[cfg(target_endian = "big")]
    {
        x.swap_bytes()
    }
    #[cfg(not(target_endian = "big"))]
    {
        x
    }
}

/// `LittleFloat` (common.h): identity on LE, byte-swap on BE.
#[inline]
pub fn LittleFloat(f: f32) -> f32 {
    #[cfg(target_endian = "big")]
    {
        f32::from_bits(f.to_bits().swap_bytes())
    }
    #[cfg(not(target_endian = "big"))]
    {
        f
    }
}

/// `BF_BigShort` (net_buffer.c): byte-swap on LE, identity on BE.
pub fn BF_BigShort(swap: i16) -> i16 {
    #[cfg(target_endian = "big")]
    {
        swap
    }
    #[cfg(not(target_endian = "big"))]
    {
        swap.swap_bytes()
    }
}

// Precalculated masks (net_buffer.c `BitWriteMasks[32][33]`, `ExtraMasks[32]`),
// built at compile time; `BF_InitMasks` in C filled them at startup.
const fn build_masks() -> ([[u32; 33]; 32], [u32; 32]) {
    let mut bit_write_masks = [[0u32; 33]; 32];
    let mut extra_masks = [0u32; 32];
    let mut startbit = 0u32;
    while startbit < 32 {
        extra_masks[startbit as usize] = BIT(startbit) - 1;
        let mut n_bits_left = 0u32;
        while n_bits_left < 33 {
            let endbit = startbit + n_bits_left;
            let mut mask = BIT(startbit) - 1;
            if endbit < 32 {
                mask |= !(BIT(endbit) - 1);
            }
            bit_write_masks[startbit as usize][n_bits_left as usize] = mask;
            n_bits_left += 1;
        }
        startbit += 1;
    }
    (bit_write_masks, extra_masks)
}

pub const BIT_WRITE_MASKS: [[u32; 33]; 32] = build_masks().0;
pub const EXTRA_MASKS: [u32; 32] = build_masks().1;

/// `BF_InitMasks` — no-op: the tables above are compile-time constants.
pub fn BF_InitMasks() {}

/// `sizebuf_t` (net_buffer.h), borrowing the caller's buffer.
///
/// `features` replaces the C global `host.features` for the
/// `ENGINE_WRITE_LARGE_COORD` checks in coord read/write;
/// integrator: dedup — initialise it from `host.features`.
pub struct Sizebuf<'a> {
    pub b_overflow: bool,
    pub p_debug_name: Option<&'a str>,
    pub p_data: &'a mut [u8],
    pub i_cur_bit: i32,
    pub n_data_bits: i32,
    pub features: u32,
}

/// C name kept for the integrator.
pub type sizebuf_t<'a> = Sizebuf<'a>;

impl<'a> Sizebuf<'a> {
    /// `BF_Init(name, data, bytes)` with `nMaxBits = -1`.
    pub fn new(p_data: &'a mut [u8], p_debug_name: &'a str) -> Self {
        let n_data_bits = (p_data.len() as i64 * 8).min(i32::MAX as i64) as i32;
        Sizebuf {
            b_overflow: false,
            p_debug_name: Some(p_debug_name),
            p_data,
            i_cur_bit: 0,
            n_data_bits,
            features: 0,
        }
    }

    /// `BF_InitExt(name, data, n_bytes, n_max_bits)` on a fresh buffer.
    pub fn init_ext(
        p_data: &'a mut [u8],
        p_debug_name: &'a str,
        n_bytes: i32,
        n_max_bits: i32,
    ) -> Self {
        let mut bf = Sizebuf {
            b_overflow: false,
            p_debug_name: Some(p_debug_name),
            p_data,
            i_cur_bit: 0,
            n_data_bits: 0,
            features: 0,
        };
        BF_InitExt(&mut bf, Some(p_debug_name), n_bytes, n_max_bits);
        bf
    }
}

// ---------------------------------------------------------------------------
// Internal helpers (safe versions of the C dword loads/stores).
// Partial final dword: missing bytes read as 0 / are not stored — C relied
// on the caller handing over a dword-aligned, dword-sized allocation.
// ---------------------------------------------------------------------------

fn load_dword(p_data: &[u8], i_dword: usize) -> u32 {
    let mut bytes = [0u8; 4];
    let start = i_dword.saturating_mul(4);
    if start < p_data.len() {
        let end = (start + 4).min(p_data.len());
        bytes[..end - start].copy_from_slice(&p_data[start..end]);
    }
    u32::from_le_bytes(bytes)
}

fn store_dword(p_data: &mut [u8], i_dword: usize, val: u32) {
    let bytes = val.to_le_bytes();
    let start = i_dword.saturating_mul(4);
    if start < p_data.len() {
        let end = (start + 4).min(p_data.len());
        p_data[start..end].copy_from_slice(&bytes[..end - start]);
    }
}

fn get_bit(p_data: &[u8], bit_pos: i32) -> i32 {
    if bit_pos < 0 {
        return 0;
    }
    let idx = (bit_pos >> 3) as usize;
    match p_data.get(idx) {
        Some(b) => ((b >> (bit_pos & 7)) & 1) as i32,
        None => 0,
    }
}

fn set_bit(p_data: &mut [u8], bit_pos: i32, val: i32) {
    if bit_pos < 0 {
        return;
    }
    let idx = (bit_pos >> 3) as usize;
    if let Some(b) = p_data.get_mut(idx) {
        if val != 0 {
            *b |= 1u8 << (bit_pos & 7);
        } else {
            *b &= !(1u8 << (bit_pos & 7));
        }
    }
}

/// `BF_Overflow` (static in C): sticky flag, set when the requested bits
/// would run past `n_data_bits`.
fn bf_overflow(bf: &mut Sizebuf, n_bits: i32) -> bool {
    if bf.i_cur_bit as i64 + n_bits as i64 > bf.n_data_bits as i64 {
        bf.b_overflow = true;
    }
    bf.b_overflow
}

// ---------------------------------------------------------------------------
// Common functions
// ---------------------------------------------------------------------------

pub fn BF_InitExt<'a>(
    bf: &mut Sizebuf<'a>,
    p_debug_name: Option<&'a str>,
    n_bytes: i32,
    n_max_bits: i32,
) {
    bf.p_debug_name = p_debug_name;
    // BF_StartWriting needs the data back; it only touches the cursor/limits,
    // so call the inner limit computation via a reborrow dance: temporarily
    // take the slice out is impossible, compute limits directly here.
    let cap_bits = ((n_bytes.max(0) as i64) * 8).min(bf.p_data.len() as i64 * 8);
    bf.n_data_bits = if n_max_bits == -1 {
        cap_bits.min(i32::MAX as i64) as i32
    } else {
        debug_assert!(n_max_bits <= n_bytes.saturating_mul(8));
        (n_max_bits as i64).clamp(0, cap_bits) as i32
    };
    bf.i_cur_bit = 0;
    bf.b_overflow = false;
}

/// `BF_StartWriting` (also `BF_StartReading` in C). guard: `n_bits`/`n_bytes`
/// are clamped to the actual slice length; the C dword-alignment assert is
/// dropped (Rust slices need no alignment).
pub fn BF_StartWriting<'a>(
    bf: &mut Sizebuf<'a>,
    p_data: &'a mut [u8],
    n_bytes: i32,
    i_start_bit: i32,
    n_bits: i32,
) {
    bf.p_data = p_data;
    let cap_bits = ((n_bytes.max(0) as i64) * 8).min(bf.p_data.len() as i64 * 8);
    bf.n_data_bits = if n_bits == -1 {
        cap_bits.min(i32::MAX as i64) as i32
    } else {
        debug_assert!(n_bits <= n_bytes.saturating_mul(8));
        (n_bits as i64).clamp(0, cap_bits) as i32
    };
    bf.i_cur_bit = i_start_bit;
    bf.b_overflow = false;
}

/// Alias from the C header (`#define BF_StartReading BF_StartWriting`).
pub fn BF_StartReading<'a>(
    bf: &mut Sizebuf<'a>,
    p_data: &'a mut [u8],
    n_bytes: i32,
    i_start_bit: i32,
    n_bits: i32,
) {
    BF_StartWriting(bf, p_data, n_bytes, i_start_bit, n_bits)
}

pub fn BF_Clear(bf: &mut Sizebuf) {
    bf.i_cur_bit = 0;
    bf.b_overflow = false;
}

pub fn BF_CheckOverflow(bf: &mut Sizebuf) -> qboolean {
    bf_overflow(bf, 0)
}

pub fn BF_SeekToBit(bf: &mut Sizebuf, bit_pos: i32) {
    bf.i_cur_bit = bit_pos;
}

pub fn BF_SeekToByte(bf: &mut Sizebuf, byte_pos: i32) {
    bf.i_cur_bit = byte_pos.wrapping_mul(8);
}

pub fn BF_ExciseBits(bf: &mut Sizebuf, startbit: i32, bitstoremove: i32) {
    debug_assert!(startbit >= 0 && bitstoremove >= 0);
    if startbit < 0 || bitstoremove < 0 {
        return; // guard: C would walk out of bounds
    }
    let endbit = startbit.wrapping_add(bitstoremove);
    let remaining_to_end = bf.n_data_bits.wrapping_sub(endbit);
    // C copies bit-by-bit through a second sizebuf aliasing the same data.
    // Writing at `startbit + i` never clobbers the not-yet-read source bit
    // at `endbit + i` (startbit <= endbit), so a direct in-place copy is
    // equivalent.
    let mut i = 0i32;
    while i < remaining_to_end {
        let src_pos = endbit + i;
        if src_pos >= bf.n_data_bits {
            bf.b_overflow = true; // BF_ReadOneBit overflow in C
        }
        let v = get_bit(bf.p_data, src_pos);
        set_bit(bf.p_data, startbit + i, v);
        i += 1;
    }
    bf.i_cur_bit = startbit;
    bf.n_data_bits = bf.n_data_bits.wrapping_sub(bitstoremove);
}

// ---------------------------------------------------------------------------
// Helper getters (inline in net_buffer.h)
// ---------------------------------------------------------------------------

pub fn BF_GetNumBytesWritten(bf: &Sizebuf) -> i32 {
    BitByte(bf.i_cur_bit)
}
pub fn BF_GetNumBytesRead(bf: &Sizebuf) -> i32 {
    BF_GetNumBytesWritten(bf)
}
pub fn BF_GetRealBytesWritten(bf: &Sizebuf) -> i32 {
    bf.i_cur_bit >> 3 // unpadded
}
pub fn BF_GetRealBytesRead(bf: &Sizebuf) -> i32 {
    BF_GetRealBytesWritten(bf)
}
pub fn BF_GetNumBitsWritten(bf: &Sizebuf) -> i32 {
    bf.i_cur_bit
}
pub fn BF_GetNumBitsRead(bf: &Sizebuf) -> i32 {
    BF_GetNumBitsWritten(bf)
}
pub fn BF_GetMaxBits(bf: &Sizebuf) -> i32 {
    bf.n_data_bits
}
pub fn BF_GetMaxBytes(bf: &Sizebuf) -> i32 {
    bf.n_data_bits >> 3
}
pub fn BF_GetNumBitsLeft(bf: &Sizebuf) -> i32 {
    bf.n_data_bits - bf.i_cur_bit
}
pub fn BF_GetNumBytesLeft(bf: &Sizebuf) -> i32 {
    BF_GetNumBitsLeft(bf) >> 3
}
pub fn BF_GetData<'s>(bf: &'s mut Sizebuf<'_>) -> &'s mut [u8] {
    bf.p_data
}

// ---------------------------------------------------------------------------
// Bit-write functions
// ---------------------------------------------------------------------------

pub fn BF_WriteOneBit(bf: &mut Sizebuf, n_value: i32) {
    if !bf_overflow(bf, 1) {
        set_bit(bf.p_data, bf.i_cur_bit, n_value);
        bf.i_cur_bit += 1;
    }
}

pub fn BF_WriteUBitLongExt(
    bf: &mut Sizebuf,
    cur_data_in: uint,
    numbits: i32,
    _b_check_range: qboolean, // unused in C, kept for signature parity
) {
    // guard: C asserts 0 <= numbits <= 32 (assert commented out) and then
    // indexes the mask tables out of bounds.
    if !(0..=32).contains(&numbits) || bf.i_cur_bit < 0 {
        bf.b_overflow = true;
        bf.i_cur_bit = bf.n_data_bits;
        return;
    }
    if bf.i_cur_bit + numbits > bf.n_data_bits {
        bf.b_overflow = true;
        bf.i_cur_bit = bf.n_data_bits;
    } else {
        let mut n_bits_left = numbits;
        let mut i_cur_bit = bf.i_cur_bit;
        let i_dword = (i_cur_bit >> 5) as usize;
        let i_cur_bit_masked = (i_cur_bit & 31) as usize;

        let mut data = load_dword(bf.p_data, i_dword);
        data &= BIT_WRITE_MASKS[i_cur_bit_masked][n_bits_left as usize];
        let mut cur_data = cur_data_in;
        data |= cur_data << i_cur_bit_masked;
        store_dword(bf.p_data, i_dword, data);

        // did it span a dword?
        let n_bits_written = 32 - i_cur_bit_masked as i32;
        if n_bits_written < n_bits_left {
            n_bits_left -= n_bits_written;
            i_cur_bit += n_bits_written;
            cur_data >>= n_bits_written;

            let masked2 = (i_cur_bit & 31) as usize;
            let mut data2 = load_dword(bf.p_data, i_dword + 1);
            data2 &= BIT_WRITE_MASKS[masked2][n_bits_left as usize];
            data2 |= cur_data << masked2;
            store_dword(bf.p_data, i_dword + 1, data2);
        }
        bf.i_cur_bit += numbits;
    }
}

/// `BF_WriteUBitLong(bf, data, bits)` macro in C (check_range = true).
pub fn BF_WriteUBitLong(bf: &mut Sizebuf, data: uint, numbits: i32) {
    BF_WriteUBitLongExt(bf, data, numbits, true)
}

/// Sign bit comes last (so it stays bit-compatible with raw integer data).
pub fn BF_WriteSBitLong(bf: &mut Sizebuf, data: i32, numbits: i32) {
    debug_assert!(numbits >= 1);
    if numbits < 1 {
        return; // guard
    }
    if data < 0 {
        BF_WriteUBitLongExt(bf, 0x8000_0000u32.wrapping_add(data as u32), numbits - 1, false);
        BF_WriteOneBit(bf, 1);
    } else {
        BF_WriteUBitLong(bf, data as u32, numbits - 1);
        BF_WriteOneBit(bf, 0);
    }
}

pub fn BF_WriteBitLong(bf: &mut Sizebuf, data: uint, numbits: i32, b_signed: qboolean) {
    if b_signed {
        BF_WriteSBitLong(bf, data as i32, numbits);
    } else {
        BF_WriteUBitLong(bf, data, numbits);
    }
}

pub fn BF_WriteBits(bf: &mut Sizebuf, p_data: &[u8], n_bits: i32) -> qboolean {
    if n_bits < 0 {
        bf.b_overflow = true;
        return false;
    }
    let mut n_bits_left = n_bits;
    let mut offset = 0usize;
    while n_bits_left >= 8 {
        if offset >= p_data.len() {
            break; // guard: C reads past the caller's buffer
        }
        BF_WriteUBitLongExt(bf, p_data[offset] as u32, 8, false);
        offset += 1;
        n_bits_left -= 8;
    }
    if n_bits_left > 0 && offset < p_data.len() {
        BF_WriteUBitLongExt(bf, p_data[offset] as u32, n_bits_left, false);
    }
    !bf.b_overflow
}

pub fn BF_WriteBitAngle(bf: &mut Sizebuf, f_angle_in: f32, numbits: i32) {
    debug_assert!((0..=32).contains(&numbits));
    if !(0..=32).contains(&numbits) {
        return; // guard: C shifts 1 by a UB amount
    }
    let mut f_angle = f_angle_in % 360.0f32; // fmod
    if f_angle < 0.0 {
        f_angle += 360.0;
    }
    let shift = (1u64 << numbits) as f32;
    let mask: u32 = if numbits == 32 {
        u32::MAX
    } else {
        (1u32 << numbits) - 1
    };
    // Rust `as` cast saturates/truncates like a C cast for in-range values
    // (and yields 0 for NaN, where C is UB).
    let d = ((f_angle * shift) / 360.0f32) as i32;
    BF_WriteUBitLong(bf, (d & mask as i32) as u32, numbits);
}

pub fn BF_WriteBitFloat(bf: &mut Sizebuf, val: f32) {
    BF_WriteUBitLong(bf, val.to_bits(), 32);
}

// ---------------------------------------------------------------------------
// Byte-write functions
// ---------------------------------------------------------------------------

pub fn BF_WriteChar(bf: &mut Sizebuf, val: i32) {
    BF_WriteSBitLong(bf, val, 8);
}
pub fn BF_WriteByte(bf: &mut Sizebuf, val: i32) {
    BF_WriteUBitLong(bf, val as u32, 8);
}
pub fn BF_WriteShort(bf: &mut Sizebuf, val: i32) {
    BF_WriteSBitLong(bf, val, 16);
}
pub fn BF_WriteWord(bf: &mut Sizebuf, val: i32) {
    BF_WriteUBitLong(bf, val as u32, 16);
}
pub fn BF_WriteLong(bf: &mut Sizebuf, val: i32) {
    BF_WriteSBitLong(bf, val, 32);
}

pub fn BF_WriteCoord(bf: &mut Sizebuf, val: f32) {
    // host.features & ENGINE_WRITE_LARGE_COORD -> bf.features here.
    if bf.features & ENGINE_WRITE_LARGE_COORD != 0 {
        BF_WriteShort(bf, (val * 2.0f32) as i32);
    } else {
        BF_WriteShort(bf, (val * 8.0f32) as i32);
    }
}

pub fn BF_WriteVec3Coord(bf: &mut Sizebuf, fa: &[f32]) {
    debug_assert!(fa.len() >= 3);
    if fa.len() < 3 {
        return; // guard
    }
    BF_WriteCoord(bf, fa[0]);
    BF_WriteCoord(bf, fa[1]);
    BF_WriteCoord(bf, fa[2]);
}

pub fn BF_WriteFloat(bf: &mut Sizebuf, val: f32) {
    // C: LittleFloat(val) then WriteBits of its in-memory bytes.
    // On LE that is the identity; the resulting stream bytes are the
    // little-endian bytes of the float bits on either host endianness.
    let bytes = val.to_bits().to_le_bytes();
    BF_WriteBits(bf, &bytes, 32);
}

pub fn BF_WriteBytes(bf: &mut Sizebuf, p_buf: &[u8], n_bytes: i32) -> qboolean {
    if n_bytes < 0 {
        bf.b_overflow = true;
        return false;
    }
    BF_WriteBits(bf, p_buf, n_bytes.saturating_mul(8))
}

pub fn BF_WriteString(bf: &mut Sizebuf, p_str: Option<&str>) -> qboolean {
    match p_str {
        Some(s) => {
            let bytes = s.as_bytes();
            if bytes.is_empty() {
                BF_WriteChar(bf, 0);
            } else {
                let mut terminated = false;
                for &b in bytes {
                    BF_WriteChar(bf, b as i8 as i32);
                    if b == 0 {
                        terminated = true;
                        break; // C do-while stops after the NUL
                    }
                }
                if !terminated {
                    BF_WriteChar(bf, 0);
                }
            }
        }
        None => BF_WriteChar(bf, 0),
    }
    !bf.b_overflow
}

// ---------------------------------------------------------------------------
// Bit-read functions
// ---------------------------------------------------------------------------

pub fn BF_ReadOneBit(bf: &mut Sizebuf) -> i32 {
    if !bf_overflow(bf, 1) {
        let value = get_bit(bf.p_data, bf.i_cur_bit);
        bf.i_cur_bit += 1;
        return if value != 0 { 1 } else { 0 };
    }
    0
}

pub fn BF_ReadUBitLong(bf: &mut Sizebuf, numbits: i32) -> uint {
    if numbits == 8 {
        let left_bits = BF_GetNumBitsLeft(bf);
        if (0..8).contains(&left_bits) {
            return 0; // end of message (C quirk: no overflow, no advance)
        }
    }
    // guard: C indexes EXTRA_MASKS/numbits without a range check.
    if !(1..=32).contains(&numbits) {
        if numbits == 0 {
            return 0;
        }
        bf.b_overflow = true;
        bf.i_cur_bit = bf.n_data_bits;
        return 0;
    }
    if bf.i_cur_bit < 0 || bf.i_cur_bit + numbits > bf.n_data_bits {
        bf.b_overflow = true;
        bf.i_cur_bit = bf.n_data_bits;
        return 0;
    }

    let idword1 = (bf.i_cur_bit >> 5) as usize;
    let mut dword1 = load_dword(bf.p_data, idword1);
    dword1 >>= bf.i_cur_bit & 31;

    bf.i_cur_bit += numbits;
    let mut ret = dword1;

    if (bf.i_cur_bit - 1) >> 5 == idword1 as i32 {
        if numbits != 32 {
            ret &= EXTRA_MASKS[numbits as usize];
        }
    } else {
        let n_extra_bits = bf.i_cur_bit & 31;
        let dword2 = load_dword(bf.p_data, idword1 + 1) & EXTRA_MASKS[n_extra_bits as usize];
        ret |= dword2.wrapping_shl((numbits - n_extra_bits) as u32);
    }
    ret
}

pub fn BF_ReadBitFloat(bf: &mut Sizebuf) -> f32 {
    // DEVIATION (see SUMMARY.md): the C byte-assembly below
    //   val = pData[byte+3] >> bit | pData[byte+2] << (8-bit) | ...
    // followed by a no-op LittleLongSW on LE produces a byte-swapped
    // bit pattern, so C WriteBitFloat->ReadBitFloat does not roundtrip
    // (unused in the tree). We return the semantic float — the same
    // 32 stream bits WriteBitFloat emitted — so the pair roundtrips.
    if bf_overflow(bf, 32) {
        return 0.0f32;
    }
    let bits = BF_ReadUBitLong(bf, 32);
    f32::from_bits(bits)
}

pub fn BF_ReadBits(bf: &mut Sizebuf, p_out: &mut [u8], n_bits: i32) -> qboolean {
    if n_bits < 0 {
        bf.b_overflow = true;
        return false;
    }
    let mut n_bits_left = n_bits;
    let mut offset = 0usize;
    while n_bits_left >= 8 {
        if offset >= p_out.len() {
            break; // guard: C writes past the caller's buffer
        }
        p_out[offset] = BF_ReadUBitLong(bf, 8) as u8;
        offset += 1;
        n_bits_left -= 8;
    }
    if n_bits_left > 0 && offset < p_out.len() {
        p_out[offset] = BF_ReadUBitLong(bf, n_bits_left) as u8;
    }
    !bf.b_overflow
}

pub fn BF_ReadBitAngle(bf: &mut Sizebuf, numbits: i32) -> f32 {
    debug_assert!((0..=32).contains(&numbits));
    if !(0..=32).contains(&numbits) {
        return 0.0; // guard
    }
    let shift = (1u64 << numbits) as f32;
    let i = BF_ReadUBitLong(bf, numbits) as i32;
    let mut f_return = i as f32 * (360.0f32 / shift);
    if f_return < -180.0 {
        f_return += 360.0;
    } else if f_return > 180.0 {
        f_return -= 360.0;
    }
    f_return
}

pub fn BF_ReadSBitLong(bf: &mut Sizebuf, numbits: i32) -> i32 {
    debug_assert!(numbits >= 1);
    if numbits < 1 {
        return 0; // guard
    }
    let r = BF_ReadUBitLong(bf, numbits - 1);
    let sign = BF_ReadOneBit(bf);
    if sign != 0 {
        // -(BIT(numbits-1) - r), computed in i64 so the i32::MIN case
        // (BIT(31) - 0) wraps to the correct result instead of overflowing.
        let v = BIT((numbits - 1) as u32).wrapping_sub(r) as i64;
        return (-v) as i32;
    }
    r as i32
}

pub fn BF_ReadBitLong(bf: &mut Sizebuf, numbits: i32, b_signed: qboolean) -> uint {
    if b_signed {
        BF_ReadSBitLong(bf, numbits) as u32
    } else {
        BF_ReadUBitLong(bf, numbits)
    }
}

// ---------------------------------------------------------------------------
// Byte-read functions
// ---------------------------------------------------------------------------

pub fn BF_ReadChar(bf: &mut Sizebuf) -> i32 {
    BF_ReadSBitLong(bf, 8)
}
pub fn BF_ReadByte(bf: &mut Sizebuf) -> i32 {
    BF_ReadUBitLong(bf, 8) as i32
}
pub fn BF_ReadShort(bf: &mut Sizebuf) -> i32 {
    BF_ReadSBitLong(bf, 16)
}
pub fn BF_ReadWord(bf: &mut Sizebuf) -> i32 {
    BF_ReadUBitLong(bf, 16) as i32
}
pub fn BF_ReadLong(bf: &mut Sizebuf) -> i32 {
    BF_ReadSBitLong(bf, 32)
}

/// `BF_ReadAngle` macro in the C header.
pub fn BF_ReadAngle(bf: &mut Sizebuf) -> f32 {
    (BF_ReadChar(bf) as f32) * (360.0f32 / 256.0f32)
}

pub fn BF_ReadCoord(bf: &mut Sizebuf) -> f32 {
    if bf.features & ENGINE_WRITE_LARGE_COORD != 0 {
        (BF_ReadShort(bf) as f32) * (1.0f32 / 2.0f32)
    } else {
        (BF_ReadShort(bf) as f32) * (1.0f32 / 8.0f32)
    }
}

/// `BF_ReadBitAngles` macro in C = `BF_ReadBitVec3Coord` (not in net_buffer.c).
pub fn BF_ReadVec3Coord(bf: &mut Sizebuf, fa: &mut vec3_t) {
    fa[0] = BF_ReadCoord(bf);
    fa[1] = BF_ReadCoord(bf);
    fa[2] = BF_ReadCoord(bf);
}

pub fn BF_ReadFloat(bf: &mut Sizebuf) -> f32 {
    // Stream bytes are little-endian float bits (see BF_WriteFloat);
    // on overflow ReadBits yields zero bytes -> 0.0, as in C.
    let mut bytes = [0u8; 4];
    BF_ReadBits(bf, &mut bytes, 32);
    f32::from_bits(u32::from_le_bytes(bytes))
}

pub fn BF_ReadBytes(bf: &mut Sizebuf, p_out: &mut [u8], n_bytes: i32) -> qboolean {
    if n_bytes < 0 {
        bf.b_overflow = true;
        return false;
    }
    BF_ReadBits(bf, p_out, n_bytes.saturating_mul(8))
}

/// `BF_ReadStringExt` (C returns a pointer to a static buffer).
/// Rust returns an owned `String`; bytes above 127 become U+FFFD via
/// lossy UTF-8 — use `BF_ReadStringExtBytes` for the raw byte-exact form.
pub fn BF_ReadStringExt(bf: &mut Sizebuf, b_line: qboolean) -> String {
    String::from_utf8_lossy(&BF_ReadStringExtBytes(bf, b_line)).into_owned()
}

/// Byte-exact form of `BF_ReadStringExt`.
pub fn BF_ReadStringExtBytes(bf: &mut Sizebuf, b_line: qboolean) -> Vec<u8> {
    let mut string: Vec<u8> = Vec::new();
    loop {
        // use BF_ReadByte so -1 is out of bounds (C comment)
        let mut c = BF_ReadByte(bf);
        if c == 0 {
            break;
        } else if b_line && c == b'\n' as i32 {
            break;
        }
        // translate all fmt spec to avoid crash bugs
        if c == b'%' as i32 {
            c = b'.' as i32;
        }
        string.push(c as u8);
        if string.len() >= MAX_SYSPATH - 1 {
            break; // C: while (l < sizeof(string) - 1)
        }
    }
    string
}

/// `BF_ReadString(bf)` macro in C.
pub fn BF_ReadString(bf: &mut Sizebuf) -> String {
    BF_ReadStringExt(bf, false)
}

/// `BF_ReadStringLine(bf)` macro in C.
pub fn BF_ReadStringLine(bf: &mut Sizebuf) -> String {
    BF_ReadStringExt(bf, true)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_and_bitbyte() {
        assert_eq!(BIT_WRITE_MASKS[0][32], 0);
        assert_eq!(BIT_WRITE_MASKS[0][0], u32::MAX);
        assert_eq!(BIT_WRITE_MASKS[4][4], 0xFFFF_FF0F);
        assert_eq!(EXTRA_MASKS[0], 0);
        assert_eq!(EXTRA_MASKS[1], 1);
        assert_eq!(EXTRA_MASKS[31], 0x7FFF_FFFF);
        assert_eq!(PAD_NUMBER(0, 4), 0);
        assert_eq!(PAD_NUMBER(1, 4), 4);
        assert_eq!(BitByte(0), 0);
        assert_eq!(BitByte(1), 1);
        assert_eq!(BitByte(8), 1);
        assert_eq!(BitByte(9), 2);
        BF_InitMasks(); // no-op, must not crash
    }

    #[test]
    fn big_short() {
        #[cfg(target_endian = "big")]
        assert_eq!(BF_BigShort(0x0102), 0x0102);
        #[cfg(not(target_endian = "big"))]
        assert_eq!(BF_BigShort(0x0102), 0x0201);
        assert_eq!(BF_BigShort(-1), -1);
    }

    #[test]
    fn byte_short_long_roundtrip() {
        let mut buf = vec![0u8; 64];
        {
            let mut bf = Sizebuf::new(&mut buf, "t");
            BF_WriteByte(&mut bf, 0xAB);
            BF_WriteChar(&mut bf, -42);
            BF_WriteChar(&mut bf, 127);
            BF_WriteChar(&mut bf, -128);
            BF_WriteShort(&mut bf, -12345);
            BF_WriteShort(&mut bf, 32767);
            BF_WriteShort(&mut bf, -32768);
            BF_WriteWord(&mut bf, 0xBEEF);
            BF_WriteLong(&mut bf, -1_234_567_890);
            BF_WriteLong(&mut bf, i32::MIN);
            BF_WriteLong(&mut bf, i32::MAX);
            BF_WriteLong(&mut bf, 0);
            assert!(!bf.b_overflow);
            BF_SeekToBit(&mut bf, 0);
            assert_eq!(BF_ReadByte(&mut bf), 0xAB);
            assert_eq!(BF_ReadChar(&mut bf), -42);
            assert_eq!(BF_ReadChar(&mut bf), 127);
            assert_eq!(BF_ReadChar(&mut bf), -128);
            assert_eq!(BF_ReadShort(&mut bf), -12345);
            assert_eq!(BF_ReadShort(&mut bf), 32767);
            assert_eq!(BF_ReadShort(&mut bf), -32768);
            assert_eq!(BF_ReadWord(&mut bf), 0xBEEF);
            assert_eq!(BF_ReadLong(&mut bf), -1_234_567_890);
            assert_eq!(BF_ReadLong(&mut bf), i32::MIN);
            assert_eq!(BF_ReadLong(&mut bf), i32::MAX);
            assert_eq!(BF_ReadLong(&mut bf), 0);
            assert!(!bf.b_overflow);
        }
    }

    #[test]
    fn ubitlong_unaligned_and_spanning() {
        let mut buf = vec![0u8; 32];
        {
            let mut bf = Sizebuf::new(&mut buf, "t");
            BF_WriteOneBit(&mut bf, 1);
            BF_WriteUBitLong(&mut bf, 0x5, 3); // unaligned
            BF_WriteUBitLong(&mut bf, 0xDEAD_BEEF, 32); // spans dwords
            BF_WriteUBitLong(&mut bf, 0x1_FFFF_FFFFu64 as u32, 32);
            BF_WriteUBitLong(&mut bf, 1, 1);
            BF_WriteUBitLong(&mut bf, 0, 17);
            BF_WriteBitLong(&mut bf, 0x3FF, 10, false);
            BF_WriteBitLong(&mut bf, (-777i32) as u32, 12, true);
            assert!(!bf.b_overflow);
            BF_SeekToBit(&mut bf, 0);
            assert_eq!(BF_ReadOneBit(&mut bf), 1);
            assert_eq!(BF_ReadUBitLong(&mut bf, 3), 0x5);
            assert_eq!(BF_ReadUBitLong(&mut bf, 32), 0xDEAD_BEEF);
            assert_eq!(BF_ReadUBitLong(&mut bf, 32), 0xFFFF_FFFF);
            assert_eq!(BF_ReadUBitLong(&mut bf, 1), 1);
            assert_eq!(BF_ReadUBitLong(&mut bf, 17), 0);
            assert_eq!(BF_ReadUBitLong(&mut bf, 10), 0x3FF);
            assert_eq!(BF_ReadBitLong(&mut bf, 12, true), (-777i32) as u32);
        }
    }

    #[test]
    fn float_and_bitfloat_roundtrip() {
        let mut buf = vec![0u8; 64];
        {
            let mut bf = Sizebuf::new(&mut buf, "t");
            for v in [0.0f32, -0.0, 1.0, -2.5, 3.1415927, 1e30, -1e-30] {
                BF_WriteFloat(&mut bf, v);
            }
            BF_WriteOneBit(&mut bf, 1); // unalign
            BF_WriteBitFloat(&mut bf, 1234.5678);
            BF_WriteBitFloat(&mut bf, -0.5);
            assert!(!bf.b_overflow);
            BF_SeekToBit(&mut bf, 0);
            for v in [0.0f32, -0.0, 1.0, -2.5, 3.1415927, 1e30, -1e-30] {
                assert_eq!(BF_ReadFloat(&mut bf).to_bits(), v.to_bits());
            }
            assert_eq!(BF_ReadOneBit(&mut bf), 1);
            assert_eq!(BF_ReadBitFloat(&mut bf).to_bits(), 1234.5678f32.to_bits());
            assert_eq!(BF_ReadBitFloat(&mut bf).to_bits(), (-0.5f32).to_bits());
        }
    }

    #[test]
    fn string_roundtrip_and_percent_translation() {
        let mut buf = vec![0u8; 64];
        {
            let mut bf = Sizebuf::new(&mut buf, "t");
            assert!(BF_WriteString(&mut bf, Some("hello")));
            assert!(BF_WriteString(&mut bf, Some("a%b")));
            assert!(BF_WriteString(&mut bf, Some("")));
            assert!(BF_WriteString(&mut bf, None));
            BF_SeekToBit(&mut bf, 0);
            assert_eq!(BF_ReadString(&mut bf), "hello");
            assert_eq!(BF_ReadString(&mut bf), "a.b"); // '%' -> '.'
            assert_eq!(BF_ReadString(&mut bf), "");
            assert_eq!(BF_ReadString(&mut bf), "");
            assert!(!bf.b_overflow);
        }
    }

    #[test]
    fn string_line_mode() {
        let mut buf = vec![0u8; 64];
        {
            let mut bf = Sizebuf::new(&mut buf, "t");
            BF_WriteString(&mut bf, Some("ab\ncd"));
            BF_SeekToBit(&mut bf, 0);
            assert_eq!(BF_ReadStringLine(&mut bf), "ab");
            assert_eq!(BF_ReadString(&mut bf), "cd");
        }
    }

    #[test]
    fn bytes_and_partial_bits() {
        let mut buf = vec![0u8; 64];
        let mut out = [0u8; 8];
        {
            let mut bf = Sizebuf::new(&mut buf, "t");
            assert!(BF_WriteBytes(&mut bf, &[1, 2, 3, 250], 4));
            assert!(BF_WriteBits(&mut bf, &[0b101], 3));
            assert!(BF_WriteBits(&mut bf, &[0xAB, 0xCD], 12));
            BF_SeekToBit(&mut bf, 0);
            assert!(BF_ReadBytes(&mut bf, &mut out, 4));
            assert_eq!(&out[..4], &[1, 2, 3, 250]);
            assert!(BF_ReadBits(&mut bf, &mut out, 3));
            assert_eq!(out[0], 0b101);
            assert!(BF_ReadBits(&mut bf, &mut out, 12));
            assert_eq!(out[0], 0xAB);
            assert_eq!(out[1], 0x0D); // high nibble of 0xCD
        }
    }

    #[test]
    fn coord_default_and_large() {
        let mut buf = vec![0u8; 64];
        {
            let mut bf = Sizebuf::new(&mut buf, "t");
            BF_WriteCoord(&mut bf, 1.5);
            BF_WriteVec3Coord(&mut bf, &[1.0, -2.0, 3.25]);
            BF_SeekToBit(&mut bf, 0);
            assert_eq!(BF_ReadCoord(&mut bf), 1.5);
            let mut v = [0.0f32; 3];
            BF_ReadVec3Coord(&mut bf, &mut v);
            assert_eq!(v, [1.0, -2.0, 3.25]);
        }
        {
            let mut bf = Sizebuf::new(&mut buf, "t");
            bf.features |= ENGINE_WRITE_LARGE_COORD;
            BF_WriteCoord(&mut bf, 1000.5); // *2 = 2001, read *1/2
            BF_SeekToBit(&mut bf, 0);
            assert_eq!(BF_ReadCoord(&mut bf), 1000.5);
        }
    }

    #[test]
    fn angles() {
        let mut buf = vec![0u8; 16];
        {
            let mut bf = Sizebuf::new(&mut buf, "t");
            BF_WriteBitAngle(&mut bf, 90.0, 8);
            BF_WriteBitAngle(&mut bf, -90.0, 8); // wraps to 270 -> reads -90
            BF_WriteBitAngle(&mut bf, 450.0, 8); // fmod -> 90
            BF_WriteChar(&mut bf, 64);
            BF_SeekToBit(&mut bf, 0);
            assert_eq!(BF_ReadBitAngle(&mut bf, 8), 90.0);
            assert_eq!(BF_ReadBitAngle(&mut bf, 8), -90.0);
            assert_eq!(BF_ReadBitAngle(&mut bf, 8), 90.0);
            assert_eq!(BF_ReadAngle(&mut bf), 90.0); // 64 * 360/256
        }
    }

    #[test]
    fn counters_and_seek() {
        let mut buf = vec![0u8; 16];
        {
            let mut bf = Sizebuf::new(&mut buf, "t");
            assert_eq!(BF_GetMaxBits(&bf), 128);
            assert_eq!(BF_GetMaxBytes(&bf), 16);
            BF_WriteOneBit(&mut bf, 1);
            assert_eq!(BF_GetNumBitsWritten(&bf), 1);
            assert_eq!(BF_GetNumBytesWritten(&bf), 1); // padded
            assert_eq!(BF_GetRealBytesWritten(&bf), 0); // unpadded
            assert_eq!(BF_GetNumBitsLeft(&bf), 127);
            assert_eq!(BF_GetNumBytesLeft(&bf), 15);
            for _ in 0..8 {
                BF_WriteOneBit(&mut bf, 0);
            }
            assert_eq!(BF_GetNumBytesWritten(&bf), 2);
            assert_eq!(BF_GetRealBytesWritten(&bf), 1);
            BF_SeekToByte(&mut bf, 3);
            assert_eq!(bf.i_cur_bit, 24);
            BF_SeekToBit(&mut bf, 5);
            assert_eq!(BF_GetNumBitsRead(&bf), 5);
            assert_eq!(BF_GetData(&mut bf).len(), 16);
        }
    }

    #[test]
    fn write_overflow_sets_flag_and_clamps_cursor() {
        let mut buf = vec![0u8; 2]; // 16 bits
        {
            let mut bf = Sizebuf::new(&mut buf, "t");
            BF_WriteLong(&mut bf, 0x1234_5678); // 32 bits into 16
            assert!(bf.b_overflow);
            assert_eq!(bf.i_cur_bit, 16); // clamped by WriteUBitLongExt
            assert!(BF_CheckOverflow(&mut bf));
            let before = bf.i_cur_bit;
            BF_WriteOneBit(&mut bf, 1); // no advance on overflow
            assert_eq!(bf.i_cur_bit, before);
            BF_Clear(&mut bf);
            assert!(!bf.b_overflow);
            assert_eq!(bf.i_cur_bit, 0);
            BF_WriteByte(&mut bf, 0xFF);
            BF_SeekToBit(&mut bf, 0);
            assert_eq!(BF_ReadByte(&mut bf), 0xFF);
        }
        // WriteString / WriteBytes report overflow as false
        let mut buf = vec![0u8; 2];
        {
            let mut bf = Sizebuf::new(&mut buf, "t");
            assert!(!BF_WriteString(&mut bf, Some("too long for two bytes")));
            assert!(bf.b_overflow);
        }
    }

    #[test]
    fn read_overflow_returns_zero() {
        let mut buf = vec![0u8; 4];
        {
            let mut bf = Sizebuf::new(&mut buf, "t");
            BF_WriteByte(&mut bf, 7);
            BF_SeekToBit(&mut bf, 24); // 8 bits left, ReadLong needs 32
            assert_eq!(BF_ReadLong(&mut bf), 0);
            assert!(bf.b_overflow);
            assert_eq!(bf.i_cur_bit, 32);
            assert_eq!(BF_ReadOneBit(&mut bf), 0);
            assert_eq!(BF_ReadFloat(&mut bf), 0.0);
            assert_eq!(BF_ReadBitFloat(&mut bf), 0.0);
        }
    }

    #[test]
    fn readbyte_partial_byte_quirk() {
        // C: ReadUBitLong(8) with 0 <= left < 8 returns 0 without
        // setting overflow and without advancing.
        let mut buf = vec![0xFFu8; 2];
        {
            let mut bf = Sizebuf::new(&mut buf, "t");
            BF_SeekToBit(&mut bf, 12); // 4 bits left
            assert_eq!(BF_ReadByte(&mut bf), 0);
            assert_eq!(bf.i_cur_bit, 12);
            assert!(!bf.b_overflow);
        }
    }

    #[test]
    fn excise_bits() {
        let mut buf = vec![0u8; 8];
        {
            let mut bf = Sizebuf::new(&mut buf, "t");
            for b in [1i32, 2, 3, 4] {
                BF_WriteByte(&mut bf, b);
            }
            BF_ExciseBits(&mut bf, 8, 8); // remove byte 1 (value 2)
            assert_eq!(bf.i_cur_bit, 8);
            assert_eq!(bf.n_data_bits, 56); // 64 capacity - 8 removed (C semantics)
            BF_SeekToBit(&mut bf, 0);
            assert_eq!(BF_ReadByte(&mut bf), 1);
            assert_eq!(BF_ReadByte(&mut bf), 3);
            assert_eq!(BF_ReadByte(&mut bf), 4);
        }
    }

    #[test]
    fn init_ext_and_start_writing_limits() {
        let mut buf = vec![0u8; 8];
        {
            let mut bf = Sizebuf::init_ext(&mut buf, "x", 2, -1);
            assert_eq!(bf.n_data_bits, 16);
            assert_eq!(bf.p_debug_name, Some("x"));
            BF_WriteShort(&mut bf, -5);
            BF_SeekToBit(&mut bf, 0);
            assert_eq!(BF_ReadShort(&mut bf), -5);
        }
        {
            let bf = Sizebuf::init_ext(&mut buf, "y", 8, 12);
            assert_eq!(bf.n_data_bits, 12);
            // BF_StartWriting over a fresh slice:
            let mut buf_a = [0u8; 4];
            let mut buf2 = [0u8; 4];
            let mut bf2 = Sizebuf::new(&mut buf_a, "z");
            BF_StartWriting(&mut bf2, &mut buf2, 4, 8, -1);
            assert_eq!(bf2.i_cur_bit, 8);
            assert_eq!(bf2.n_data_bits, 32);
        }
    }

    #[test]
    fn wire_bytes_match_c_layout() {
        // Expected bytes computed independently from the C bit layout
        // (LSB-first stream, SBitLong = low n-1 bits + sign bit last,
        // float = LE bytes), not from this implementation.
        let mut buf = vec![0u8; 16];
        {
            let mut bf = Sizebuf::new(&mut buf, "t");
            BF_WriteByte(&mut bf, 0xAB);
            BF_WriteChar(&mut bf, -42);
            BF_WriteShort(&mut bf, -12345);
            BF_WriteLong(&mut bf, 0x0102_0304);
            BF_WriteFloat(&mut bf, 1.0);
            assert_eq!(bf.i_cur_bit, 96);
        }
        assert_eq!(
            &buf[..12],
            &[0xAB, 0xD6, 0xC7, 0xCF, 0x04, 0x03, 0x02, 0x01, 0x00, 0x00, 0x80, 0x3F]
        );

        let mut buf = vec![0u8; 8];
        {
            let mut bf = Sizebuf::new(&mut buf, "t");
            BF_WriteUBitLong(&mut bf, 0x5, 3); // unaligned start
            BF_WriteUBitLong(&mut bf, 0xDEAD_BEEF, 32); // spans dwords
            BF_WriteUBitLong(&mut bf, 1, 1);
            assert_eq!(bf.i_cur_bit, 36);
        }
        assert_eq!(&buf[..6], &[0x7D, 0xF7, 0x6D, 0xF5, 0x0E, 0x00]);
    }

    #[test]
    fn non_multiple_of_4_buffer() {
        // C requires dword-sized buffers; Rust pads the final dword.
        let mut buf = vec![0u8; 5];
        {
            let mut bf = Sizebuf::new(&mut buf, "t");
            BF_WriteLong(&mut bf, 305_419_896);
            BF_WriteByte(&mut bf, 0x5A);
            assert!(!bf.b_overflow);
            BF_SeekToBit(&mut bf, 0);
            assert_eq!(BF_ReadLong(&mut bf), 305_419_896);
            assert_eq!(BF_ReadByte(&mut bf), 0x5A);
        }
    }
}
