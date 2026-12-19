//! Bit/byte stream buffer — TYPED STUB (wave 0 implements the bodies).
//!
//! Source: `xash3d/engine/common/net_buffer.h` (`sizebuf_t`, `BF_*`
//! functions; bodies live in `xash3d/engine/common/net_buffer.c`).
//!
//! Deviation from C, by design for a safe Rust port: C `sizebuf_t` points
//! at an externally owned buffer (`byte *pData`) with `nDataBits` as the
//! capacity. Here the buffer is owned (`Vec<u8>`), so no raw pointers are
//! needed. Wave 0 must preserve the C bit-level semantics (LSB-first bit
//! packing, `BF_ReadAngle` = `char * 360/256`, overflow flag behaviour)
//! and may adjust this struct — but only via the orchestrator (see
//! PORTING.md, "NEEDS:" rule).
//!
//! The `BF_Get*` inline helpers from the C header are implemented for real
//! below (they are pure arithmetic on the counters); all read/write IO
//! functions are `todo!()` stubs.

use crate::mathlib::Vec3;
use crate::types::qboolean;

/// C: `#define PAD_NUMBER( num, boundary ) (((num)+((boundary)-1))/(boundary))*(boundary)`
pub fn pad_number(num: i32, boundary: i32) -> i32 {
    ((num + (boundary - 1)) / boundary) * boundary
}

/// C: `_inline int BitByte( int bits )` — bytes needed to hold `bits` bits.
pub fn bit_byte(bits: i32) -> i32 {
    pad_number(bits, 8) >> 3
}

/// C: `sizebuf_t`
#[derive(Debug, Default, Clone, PartialEq)]
pub struct NetBuffer {
    /// C: `qboolean bOverflow` — overflow reading or writing
    pub overflow: qboolean,
    /// C: `const char *pDebugName` — buffer name
    pub debug_name: String,
    /// C: `byte *pData` — buffer storage (owned here, see module docs)
    pub data: Vec<u8>,
    /// C: `int iCurBit` — current bit position
    pub cur_bit: i32,
    /// C: `int nDataBits` — capacity in bits
    pub max_bits: i32,
}

impl NetBuffer {
    // ---- helpers (C inline BF_Get* in net_buffer.h, implemented) ----

    /// C: `BF_GetNumBitsWritten`
    pub fn get_num_bits_written(&self) -> i32 {
        self.cur_bit
    }

    /// C: `BF_GetNumBytesWritten` (= `BF_GetNumBytesRead`)
    pub fn get_num_bytes_written(&self) -> i32 {
        bit_byte(self.cur_bit)
    }

    /// C: `BF_GetRealBytesWritten` (= `BF_GetRealBytesRead`), unpadded
    pub fn get_real_bytes_written(&self) -> i32 {
        self.cur_bit >> 3
    }

    /// C: `BF_GetMaxBits`
    pub fn get_max_bits(&self) -> i32 {
        self.max_bits
    }

    /// C: `BF_GetMaxBytes`
    pub fn get_max_bytes(&self) -> i32 {
        self.max_bits >> 3
    }

    /// C: `BF_GetNumBitsLeft`
    pub fn get_num_bits_left(&self) -> i32 {
        self.max_bits - self.cur_bit
    }

    /// C: `BF_GetNumBytesLeft`
    pub fn get_num_bytes_left(&self) -> i32 {
        self.get_num_bits_left() >> 3
    }

    // ---- init / seek (stubs) ----

    /// C: `BF_InitExt` (and macro `BF_Init` with `nMaxBits = -1`)
    pub fn init_ext(&mut self, _debug_name: &str, _data: Vec<u8>, _max_bits: i32) {
        todo!()
    }

    /// C: `BF_StartWriting` (alias `BF_StartReading`)
    pub fn start_writing(&mut self, _data: Vec<u8>, _start_bit: i32, _num_bits: i32) {
        todo!()
    }

    /// C: `BF_Clear`
    pub fn clear(&mut self) {
        todo!()
    }

    /// C: `BF_CheckOverflow`
    pub fn check_overflow(&mut self) -> qboolean {
        todo!()
    }

    /// C: `BF_SeekToBit`
    pub fn seek_to_bit(&mut self, _bit_pos: i32) {
        todo!()
    }

    /// C: `BF_SeekToByte`
    pub fn seek_to_byte(&mut self, _byte_pos: i32) {
        todo!()
    }

    /// C: `BF_ExciseBits`
    pub fn excise_bits(&mut self, _start_bit: i32, _bits_to_remove: i32) {
        todo!()
    }

    // ---- bit-write (stubs) ----

    /// C: `BF_WriteOneBit`
    pub fn write_one_bit(&mut self, _value: i32) {
        todo!()
    }

    /// C: `BF_WriteUBitLongExt` (macro `BF_WriteUBitLong` checks range)
    pub fn write_u_bit_long_ext(&mut self, _data: u32, _num_bits: i32, _check_range: qboolean) {
        todo!()
    }

    /// C: `BF_WriteSBitLong`
    pub fn write_s_bit_long(&mut self, _data: i32, _num_bits: i32) {
        todo!()
    }

    /// C: `BF_WriteBitLong`
    pub fn write_bit_long(&mut self, _data: u32, _num_bits: i32, _signed: qboolean) {
        todo!()
    }

    /// C: `BF_WriteBits`
    pub fn write_bits(&mut self, _data: &[u8], _num_bits: i32) -> qboolean {
        todo!()
    }

    /// C: `BF_WriteBitAngle`
    pub fn write_bit_angle(&mut self, _angle: f32, _num_bits: i32) {
        todo!()
    }

    /// C: `BF_WriteBitFloat`
    pub fn write_bit_float(&mut self, _value: f32) {
        todo!()
    }

    // ---- byte-write (stubs) ----

    /// C: `BF_WriteChar`
    pub fn write_char(&mut self, _value: i32) {
        todo!()
    }

    /// C: `BF_WriteByte`
    pub fn write_byte(&mut self, _value: i32) {
        todo!()
    }

    /// C: `BF_WriteShort`
    pub fn write_short(&mut self, _value: i32) {
        todo!()
    }

    /// C: `BF_WriteWord`
    pub fn write_word(&mut self, _value: i32) {
        todo!()
    }

    /// C: `BF_WriteLong`
    pub fn write_long(&mut self, _value: i32) {
        todo!()
    }

    /// C: `BF_WriteCoord`
    pub fn write_coord(&mut self, _value: f32) {
        todo!()
    }

    /// C: `BF_WriteFloat`
    pub fn write_float(&mut self, _value: f32) {
        todo!()
    }

    /// C: `BF_WriteVec3Coord`
    pub fn write_vec3_coord(&mut self, _value: Vec3) {
        todo!()
    }

    /// C: `BF_WriteBytes`
    pub fn write_bytes(&mut self, _data: &[u8]) -> qboolean {
        todo!()
    }

    /// C: `BF_WriteString`
    pub fn write_string(&mut self, _s: &str) -> qboolean {
        todo!()
    }

    // ---- bit-read (stubs) ----

    /// C: `BF_ReadOneBit`
    pub fn read_one_bit(&mut self) -> i32 {
        todo!()
    }

    /// C: `BF_ReadBitFloat`
    pub fn read_bit_float(&mut self) -> f32 {
        todo!()
    }

    /// C: `BF_ReadBits`
    pub fn read_bits(&mut self, _out: &mut [u8], _num_bits: i32) -> qboolean {
        todo!()
    }

    /// C: `BF_ReadBitAngle`
    pub fn read_bit_angle(&mut self, _num_bits: i32) -> f32 {
        todo!()
    }

    /// C: `BF_ReadSBitLong`
    pub fn read_s_bit_long(&mut self, _num_bits: i32) -> i32 {
        todo!()
    }

    /// C: `BF_ReadUBitLong`
    pub fn read_u_bit_long(&mut self, _num_bits: i32) -> u32 {
        todo!()
    }

    /// C: `BF_ReadBitLong`
    pub fn read_bit_long(&mut self, _num_bits: i32, _signed: qboolean) -> u32 {
        todo!()
    }

    // ---- byte-read (stubs) ----

    /// C: `BF_ReadChar`
    pub fn read_char(&mut self) -> i32 {
        todo!()
    }

    /// C: `BF_ReadByte`
    pub fn read_byte(&mut self) -> i32 {
        todo!()
    }

    /// C: `BF_ReadShort`
    pub fn read_short(&mut self) -> i32 {
        todo!()
    }

    /// C: `BF_ReadWord`
    pub fn read_word(&mut self) -> i32 {
        todo!()
    }

    /// C: `BF_ReadLong`
    pub fn read_long(&mut self) -> i32 {
        todo!()
    }

    /// C: `BF_ReadCoord`
    pub fn read_coord(&mut self) -> f32 {
        todo!()
    }

    /// C: `BF_ReadFloat`
    pub fn read_float(&mut self) -> f32 {
        todo!()
    }

    /// C: `BF_ReadVec3Coord` (macro alias `BF_ReadBitAngles`)
    pub fn read_vec3_coord(&mut self) -> Vec3 {
        todo!()
    }

    /// C: `BF_ReadBytes`
    pub fn read_bytes(&mut self, _out: &mut [u8]) -> qboolean {
        todo!()
    }

    /// C: `BF_ReadStringExt` (macros `BF_ReadString` / `BF_ReadStringLine`)
    pub fn read_string_ext(&mut self, _line: qboolean) -> String {
        todo!()
    }
}

/// C: `void BF_InitMasks( void )` — called once at engine startup.
pub fn bf_init_masks() {
    todo!()
}

/// C: `short BF_BigShort( short swap )`
pub fn bf_big_short(_value: i16) -> i16 {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers_match_c_inline_definitions() {
        // C: PAD_NUMBER(0,4)=0, PAD_NUMBER(1,4)=4; BitByte(9)=2
        assert_eq!(pad_number(0, 4), 0);
        assert_eq!(pad_number(1, 4), 4);
        assert_eq!(bit_byte(0), 0);
        assert_eq!(bit_byte(8), 1);
        assert_eq!(bit_byte(9), 2);

        let mut bf = NetBuffer::default();
        bf.cur_bit = 9;
        bf.max_bits = 80;
        assert_eq!(bf.get_num_bits_written(), 9);
        assert_eq!(bf.get_num_bytes_written(), 2);
        assert_eq!(bf.get_real_bytes_written(), 1);
        assert_eq!(bf.get_max_bytes(), 10);
        assert_eq!(bf.get_num_bits_left(), 71);
        assert_eq!(bf.get_num_bytes_left(), 8);
    }
}
