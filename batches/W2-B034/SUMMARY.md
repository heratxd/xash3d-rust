# W2-B034 — vox.h → Rust (standalone)

Источник: `xash3d/engine/client/vox.h` (51 строка). Крейт: `w2_b034`, edition 2021, ZERO deps.
Проверка: `cargo test` — 8 passed (5 unit в `src/lib.rs` + 3 интеграционных в `tests/api.rs`).
Размеры/оффсеты сверены с gcc (x86_64 Linux): voxword_t 40/align 8 (sfx@32),
sentence_t 16/align 8 (length@8), sfx_t 280 (cache@256), wavdata_t 40 (buffer@24).

## API (портировано точно)

Константы (`i32`, как C int-литералы):
- `CVOXWORDMAX = 64`, `CVOXZEROSCANMAX = 255`, `MAX_SENTENCES = 2048`, `SENTENCE_INDEX = -99999`.

Свои типы (`#[repr(C)]`, исходные имена полей/порядок):
- `voxword_s` / алиас `voxword_t` — 8×`i32` (volume, pitch, start, end, cbtrim,
  fKeepCached, samplefrac, timecompress) + `sfx: *mut sfx_t`.
- `sentence_t` (анонимная в C) — `pName: *mut c_char`, `length: f32`.
- `channel_s` / алиас `channel_t` — forward-decl в vox.h:46, полное определение в sound.h;
  здесь непрозрачная заглушка `_private: [u8; 0]` (только за указателями).

Dep-типы (локально, `integrator: dedup`):
- `sfx_s`/`sfx_t` полностью из `engine/client/sound.h:97` (name/cache/touchFrame/hashValue/hashNext).
- Транзитивно: `string = [c_char; 256]` + `MAX_STRING` и `wavdata_t` из `engine/common/common.h`,
  базовые алиасы `byte=u8`, `word=u16`.

## NEEDS

- `VOX_LoadWord(channel_t*)` / `VOX_FreeWord(channel_t*)` (vox.h:48-49) — только объявления,
  тела в `s_vox.c`; портировать вместе с полным `channel_s` из sound.h и звуковым движком.
- Dedup: свернуть локальные `sfx_t`/`wavdata_t`/`string`/`byte`/`word` с владельческими
  определениями главного крейта; заменить opaque `channel_s` настоящим.
- Указатели (`voxword_t.sfx`, `sentence_t.pName`, `sfx_t.cache/hashNext`, `wavdata_t.buffer`)
  nullable, `Default` = null/нули; разыменование — только по валидным живым указателям (unsafe у вызывающего).
