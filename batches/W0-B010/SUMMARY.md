# W0-B010 — port of `xash3d/engine/common/crclib.c`

Source: `crclib.c` (608 lines) + declarations in `common.h` (lines 325–331
`MD5Context_t`, 862–876 the crclib prototypes). No `crclib.h` exists.
**There is no CRC16 anywhere in this file** — only CRC32, MD5 and
`Com_HashKey`. Location touched: only `batches/W0-B010/`.

## API (Rust, `src/lib.rs`, zero deps, no `unsafe`)

| C | Rust |
|---|---|
| `crc32table[256]` | `CRC32_TABLE: [u32; 256]` (literal, copied from C) + `generate_crc32_table()` const (reflected poly `0xEDB88320`); test asserts they are equal |
| `CRC32_INIT_VALUE` / `CRC32_XOR_VALUE` | `CRC32_INIT_VALUE` / `CRC32_XOR_VALUE` / `CRC32_POLY` |
| `CRC32_Init(dword*)` | `crc32_init(&mut u32)` |
| `CRC32_Final(dword*)` | `crc32_final(&mut u32)` |
| `CRC32_ProcessByte(dword*, byte)` | `crc32_process_byte(&mut u32, u8)` |
| `CRC32_ProcessBuffer(dword*, void*, int)` | `crc32_process_buffer(&mut u32, &[u8])` |
| — (convenience) | `crc32(&[u8]) -> u32` (init+process+final) |
| `CRC32_BlockSequence(byte*, int, int) -> byte` | `crc32_block_sequence(&[u8], i32, i32) -> u8` |
| `MD5Context_t { uint buf[4], bits[2]; byte in[64]; }` | `Md5Context { buf, bits, input }` (`in` renamed, Rust keyword; manual `Default` = all-zero, matching C zero-init) |
| `MD5Init(MD5Context_t*)` | `md5_init(&mut Md5Context)` |
| `MD5Update(MD5Context_t*, const byte*, uint)` | `md5_update(&mut Md5Context, &[u8])` |
| `MD5Final(byte[16], MD5Context_t*)` | `md5_final(&mut Md5Context) -> [u8; 16]` (also zeroes the context, as C) |
| `MD5Transform(uint[4], const uint[16])` | `md5_transform(&mut [u32; 4], &[u32; 16])` (all 64 steps, same F1–F4, constants, rotations) |
| — (convenience) | `md5(&[u8]) -> [u8; 16]` |
| `Com_HashKey(const char*, uint) -> uint` | `com_hash_key(&str, u32) -> u32` and `com_hash_key_bytes(&[u8], u32) -> u32` |

## Semantics notes / deviations (only where C is UB or unsafe)

- **CRC32 seed/XOR match the standard exactly**: init `0xFFFFFFFF`, final
  XOR `0xFFFFFFFF`, reflected IEEE table. So no derived expectations were
  needed: `crc32(b"123456789") == 0xCBF43926` (zlib/binascii value).
- `CRC32_ProcessBuffer`: the C unrolled alignment/`LittleLong` fast path
  is replaced by the plain byte loop (`ProcessByte` body). Mathematically
  identical on little-endian for every length (verified: byte loop ==
  buffer loop for lengths 0..=260). A slice removes the C negative-length
  UB case.
- `CRC32_BlockSequence`: faithful, including the odd C behaviour of
  reading 4 bytes from the table's little-endian memory image at offset
  `abs(sequence) % 0x3FC` (reproduced byte-wise, endian-explicit).
  `length > 60` clamped to 60 as in C; negative `length` clamped to 0
  (C `memcpy` is UB there). `abs(i32::MIN)` handled via `i64`.
- MD5: the C casts of the byte buffer to `uint*` (little-endian assumed)
  become explicit `from_le_bytes`/`to_le_bytes`; all arithmetic
  `wrapping_*`. `MD5Final` padding (incl. the two-block path when
  `count % 64 >= 56`) and context zeroing preserved.
- `Com_HashKey`: wrapping `u32`, stops at first NUL (bytes variant).
  `Q_tolower` is libc `tolower`; ported as ASCII `to_ascii_lowercase`
  (identical for ASCII; non-ASCII bytes may differ under exotic locales).
  `hash_size == 0` panics, like the C division by zero.

## Stubbed (`todo!()`, engine state) — see NEEDS

- `crc32_file(&mut u32, &str) -> bool` — C `CRC32_File`: needs the engine
  virtual filesystem (`FS_Open`/`FS_Read`/`FS_Eof`/`FS_Close`, search paths).
- `crc32_map_file(&mut u32, &str, bool) -> bool` — C `CRC32_MapFile`:
  needs the engine filesystem plus BSP parsing (`dheader_t`/`dlump_t`,
  `HEADER_LUMPS`/`XTBSP_VERSION`/`Q1BSP_VERSION`/`HLBSP_VERSION`,
  `LUMP_ENTITIES`/`LUMP_PLANES`, Blue-Shift quirk) from `bspfile.h`.
  Note its singleplayer shortcut (`multiplayer == false` ⇒
  `crcvalue = 'HSAX'` packed) is *not* implemented because the whole
  function is stubbed; port it together with the FS/BSP layer.
- `md5_hash_file(&mut [u8; 16], &str, Option<&[u32; 4]>) -> bool` —
  C `MD5_HashFile`: needs the engine filesystem. (C hashes the optional
  16-byte seed through `MD5Update` first; the seed type above keeps the
  same four words.)

Each stub has a `#[should_panic]` test so it cannot silently "work".

## Tests (14, all green)

CRC32: standard vectors (`123456789`→`0xCBF43926`, `""`→0, `"a"`, `"abc"`,
quick-brown-fox), init/final semantics, literal table == generated table +
C spot entries (`[1]=0x77073096`, `[255]=0x2D02EF8D`), byte==buffer for
lengths 0..=260, split-buffer equivalence. `CRC32_BlockSequence` vectors
were derived from the C logic with an independent Python replica
(`binascii.crc32` over the LE-table-byte buffer): `("hello",5,0)→225`,
`("hello",5,±1)→144`, `("hello world",11,42)→88`, `("",0,0)→28`; plus
clamp/period (`seq + 0x3FC`) properties.
MD5: full RFC 1321 suite (incl. the 80-byte two-block-padding case),
streaming == one-shot for lengths 0/1/55/56/57/63/64/65/119/120/127/128/129/255
× chunk sizes 1/3/7/63/64/65, init constants, final zeroes context.
`Com_HashKey`: `""→0`, `"a"/"A"→97`, `"ab"→3724`, `"halflife"%1024→639`,
NUL termination.

## NEEDS

Engine filesystem abstraction (`FS_Open`/read/eof/close over the virtual
FS) to implement `crc32_file`, `crc32_map_file`, `md5_hash_file`; BSP
header/lump definitions (`bspfile.h`: `dheader_t`, `dlump_t`, lump indices,
version constants) for `crc32_map_file` (incl. its `'HSAX'` singleplayer
shortcut and Blue-Shift plane-lump skip). Nothing else — all pure
CRC32/MD5/hash logic is ported and verified.
