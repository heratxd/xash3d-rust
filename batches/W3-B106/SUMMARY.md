# W3-B106 — xash3d/loader/wine/mmreg.h → Rust (PASS 1)

Источник: `xash3d/loader/wine/mmreg.h` (249 строк, Wine/MPlayer multimedia registry header).
Цель: `batches/W3-B106/` (пакет `w3_b106`, edition 2021, ноль зависимостей, `src/lib.rs`).
PASS 1: только записаны файлы, `cargo test` не запускался — проверка на стороне оркестратора.

## API

Структуры (имена и порядок полей — как в C, `repr(C)`):

- `WAVEFILTER` — `#[repr(C, packed)]`, 32 байта: `cbStruct, dwFilterTag, fdwFilter: DWORD`, `dwReserved: [DWORD; 5]`. Алиасы-указатели `PWAVEFILTER/NPWAVEFILTER/LPWAVEFILTER = *mut WAVEFILTER`.
- `WAVEFILTER_VOLUME` (= typedef `VOLUMEWAVEFILTER`), packed, 36 байт: `wfltr: WAVEFILTER, dwVolume: DWORD`. Указатели `PVOLUME…/NPVOLUME…/LPVOLUME…`.
- `WAVEFILTER_ECHO` (= `ECHOWAVEFILTER`), packed, 40 байт: `wfltr, dwVolume, dwDelay`. Указатели `PECHO…/NPECHO…/LPECHO…`.
- `WAVEFORMATEX` — `#[repr(C, packed)]`, **18 байт** (2+2+4+4+2+2+2, align 1): `wFormatTag, nChannels: WORD; nSamplesPerSec, nAvgBytesPerSec: DWORD; nBlockAlign, wBitsPerSample, cbSize: WORD`. Указатели `PWAVEFORMATEX/NP…/LP…`.
- `GUID` — `#[repr(C)]`, 16 байт: `f1: ULONG, f2, f3: WORD, f4: [u8; 8]`.
- `WAVEFORMATEXTENSIBLE` — `#[repr(C)]`, 40 байт: `Format: WAVEFORMATEX @0`, `Samples @18`, `dwChannelMask: DWORD @20`, `SubFormat: GUID @24`. Вложенный C-union вынесен в `WAVEFORMATEXTENSIBLE_Samples` (`#[repr(C)]` union из трёх `WORD`: `wValidBitsPerSample/wSamplesPerBlock/wReserved`, ручные `Default/Debug/PartialEq/Eq`, `new()`); удобные безопасные доступы — методы `w_valid_bits_per_sample()/w_samples_per_block()/w_reserved()` и `set_*()` на `WAVEFORMATEXTENSIBLE`. Указатель `PWAVEFORMATEXTENSIBLE`.
- `MPEGLAYER3WAVEFORMAT` — `#[repr(C, packed)]` (`WINE_PACKED`), 30 байт: поля `WAVEFORMATEX` + `wID: WORD @18, fdwFlags: DWORD @20, nBlockSize @24, nFramesPerBlock @26, nCodecDelay @28`.

Все структуры: `Debug, Clone, Copy, PartialEq, Eq, Default`.

Константы (все `: WORD`, значения и вендор-комментарии справа — как в исходнике):

- 4 × `WAVE_FILTER_*`: `UNKNOWN=0x0000, DEVELOPMENT=0xFFFF, VOLUME=0x0001, ECHO=0x0002`.
- 129 × `WAVE_FORMAT_*` wFormatTag ID (mmreg.h:110-246), включая `WAVE_FORMAT_IMA_ADPCM = WAVE_FORMAT_DVI_ADPCM` (алиас, не литерал), `WAVE_FORMAT_MPEGLAYER3=0x0055`, `WAVE_FORMAT_EXTENSIBLE=0xFFFE`, `WAVE_FORMAT_DEVELOPMENT=0xFFFF`, `WAVE_FORMAT_DVM=0x2000`.

Тесты (в `src/lib.rs`, 4 теста): размеры/align всех структур, `offset_of!` каждого поля (включая extensible @18/20/24 и mpeg-layer3), union-алиасы Samples, спот-проверка format-tag'ов.

## NEEDS

- dedup (локально, при склейке заменить общими из `windef.h`): `WORD = u16`, `DWORD = u32`, `ULONG = u32`.
  - `ULONG=u32` принципиально: `GUID.f1` в C — `unsigned long`, в Win32 ABI это 32 бита; нативный LP64-`u64` дал бы 24 байта вместо 16.
- Guard-макросы (`ACM_WAVEFILTER`, `_WAVEFORMATEX_`, `GUID_TYPE`, …) не портированы — в Rust не нужны.
- Packed-структуры: доступ к полям `WAVEFORMATEX`/`WAVEFILTER*`/`MPEGLAYER3WAVEFORMAT` по ссылке в безопасном Rust ограничен (unaligned) — копировать значениями/`addr_of!`, как в C-потребителях.
- В заголовке нет функций/extern — NEEDS по линковке нет, крейт самодостаточен.
