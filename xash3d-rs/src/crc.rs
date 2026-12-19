//! CRC32 (IEEE) and related checksums.
//!
//! Ported from `xash3d/engine/common/crclib.c`:
//! `CRC32_Init` / `CRC32_ProcessByte` / `CRC32_ProcessBuffer` / `CRC32_Final`,
//! using the same 256-entry table. The table below is generated at compile
//! time from the reflected polynomial `0xEDB88320` that the C table encodes
//! (C table entry 1 is `0x77073096`, entry 2 is `0xEE0E612C`, ...).
//!
//! Seed semantics: the C API is incremental — a running `dword` starts at
//! `CRC32_INIT_VALUE = 0xFFFFFFFF` (`CRC32_Init`), is updated per byte, and
//! is finished with `^ CRC32_XOR_VALUE = 0xFFFFFFFF` (`CRC32_Final`).
//! [`crc32`] takes that *finished* value as `seed` (zlib-style chaining):
//! `crc = seed ^ 0xFFFFFFFF` is the internal state before processing, and
//! the result is XORed with `0xFFFFFFFF` again. Hence `crc32(data, 0)` is
//! exactly Init+Process+Final on `data`, and
//! `crc32(b, crc32(a, 0)) == crc32(a ++ b, 0)`.
//!
//! Not yet ported (depend on FS/BSP, later waves): `CRC32_File`,
//! `CRC32_MapFile`, `CRC32_BlockSequence`, and the MD5 functions that share
//! `crclib.c` (`MD5Init`/`MD5Update`/`MD5Final`/`MD5Transform`).

const CRC32_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut crc = i as u32;
        let mut j = 0;
        while j < 8 {
            if crc & 1 != 0 {
                crc = 0xEDB8_8320 ^ (crc >> 1);
            } else {
                crc >>= 1;
            }
            j += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
};

/// C: `CRC32_Init` + `CRC32_ProcessBuffer` + `CRC32_Final` over one buffer.
///
/// `seed` is a previously finished CRC (0 = fresh CRC), see module docs.
pub fn crc32(data: &[u8], seed: u32) -> u32 {
    let mut crc = seed ^ 0xFFFF_FFFF;
    for &byte in data {
        crc = CRC32_TABLE[((crc ^ u32::from(byte)) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

/// Convenience: CRC32 of a string's bytes (no trailing NUL included).
/// Fresh CRC, i.e. `crc32(s.as_bytes(), 0)`.
pub fn crc32_str(s: &str) -> u32 {
    crc32(s.as_bytes(), 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_check_value() {
        // Standard CRC-32 check value for "123456789".
        assert_eq!(crc32(b"123456789", 0), 0xCBF4_3926);
    }

    #[test]
    fn empty_is_zero() {
        assert_eq!(crc32(b"", 0), 0);
    }

    #[test]
    fn chaining() {
        let whole = crc32(b"123456789", 0);
        let split = crc32(b"56789", crc32(b"1234", 0));
        assert_eq!(whole, split);
    }

    #[test]
    fn str_matches_bytes() {
        assert_eq!(crc32_str("123456789"), 0xCBF4_3926);
        assert_eq!(crc32_str("123456789"), crc32(b"123456789", 0));
    }
}
