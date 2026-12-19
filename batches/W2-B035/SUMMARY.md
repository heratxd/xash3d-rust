# W2-B035 — SUMMARY

- Крейт: `w2_b035` (`batches/W2-B035/`), C-источник: `engine/common/avikit.c`.
- Статус после REALIZATION: **GREEN** — `cargo test`: 28 passed, 0 failed, 0 ignored
  (doc-tests: 0), без предупреждений. Ранее (FIX PASS): 26 passed.

## REALIZATION (W2-B035)

Было: 2 паникующих `todo!()` в кодек-хуках (`UnimplementedVideoDecoder::decode_frame`,
`AcmAudioConverter::convert_block`) + упоминания в комментах. Стало — без единого
`todo`/`unimplemented` в `src/lib.rs`:

- **AVI parse/write — собственная реальная логика крейта (сохранена как была)**:
  `parse_avi` (RIFF/avih/strh/strf/strn, LIST movi + разворот `rec `, `idx1`,
  паддинг до чётной границы, ошибки `Truncated/BadMagic/BadFormType`) и
  `write_avi`/`write_chunk`/`write_list`/`avi_index_chunk` (пересчёт riff_size).
  В оригинальном `avikit.c` такого нет: разбор и декод делегируются VFW
  (`avifil32/msvfw32/msacm32`), на не-Windows всё возвращает NULL/false.
- **Кодек-хуки → trait seam с нейтральными Err-дефолтами**:
  - `VideoFrameDecoder::decode_frame(...) -> Result<(), AviError>` — дефолт
    `Err(AviError::CodecUnsupported)`; `UnimplementedVideoDecoder` — пустой
    `impl` (только дефолт). `MovieState::get_video_frame` превращает `Err` в `None`
    (его публичный `Option<Vec<u8>>` API не изменён).
  - `AudioCodecConverter::open_dest(bits) -> bool` — дефолт `false`;
    `convert_block(src) -> Result<Vec<u8>, AviError>` — дефолт
    `Err(AviError::CodecUnsupported)`. `AcmAudioConverter` — пустой `impl`
    (дефолты). Внутренний путь `read_and_convert_block` трактует `Err` как пустой
    блок (`unwrap_or_default`), поэтому `prepare_compressed_audio`/`seek_position`/
    `get_audio_chunk` на кодеке без адаптера не падают.
  - Добавлен вариант `AviError::CodecUnsupported` с message
    `"codec not available (no VFW/ACM decoder registered).\n"`; остальные варианты
    и тексты не тронуты.
- **Совместимость**: все публичные имена/сигнатуры сохранены, кроме возвращаемых
  типов двух trait-методов выше (`()` → `Result<(), AviError>`,
  `Vec<u8>` → `Result<Vec<u8>, AviError>`): внешним имплементаторам нужно вернуть
  `Ok(...)`. `IdentityAudioConverter` адаптирован (`Ok(src)`), поведение прежнее.
- **Тесты**: прежние 26 сохранены (фейки `FakeConv`/`EmptyConv`/`StripHeaderDecoder`
  переведены на `Ok(...)`); добавлены 2: `codec_seams_neutral_err_defaults_not_panic`
  (дефолты у голых имплов и заглушек, `get_video_frame` → None, сжатое аудио с
  нейтральным ACM отбрасывается без паники) и `err_convert_block_is_empty_block_not_panic`
  (открывающийся, но всегда Err-конвертер → пустые блоки/нули). Починена
  единственная warning (`unused_mut` в тесте сжатого аудио) — сборка чистая.
- **Проверка**: `cargo test` в `batches/W2-B035/` — 28 passed, 0 failed, 0 ignored;
  лог: `/tmp/opencode/real-w2b035`.
- Остаётся за интегратором: реальный VFW/ACM-адаптер (DrawDib/ICDecompress,
  acmStream*) как имплементации трейтов; здесь их нет сознательно (в C — DLL-вызовы).

## Исправления (только внутри `batches/W2-B035/`)

1. **Синтаксис, `src/lib.rs:830`** (`seek_position`, цикл продвижения вперёд):
   ```rust
   // было: while self.cpa_blockoffset as u64 + self.cpa_dst_used as u64 < offset as u64 {
   while self.cpa_blockoffset as u64 + (self.cpa_dst_used as u64) < offset as u64 {
   ```
   Без скобок `<` после каста в условии `while` парсился как начало generic-аргументов
   `u64<...>`, из-за чего тело цикла (`let` на строке 831) падало с
   `expected identifier, found keyword let`. Скобки — подсказка компилятора,
   семантика условия не изменена.

2. **Тест `fourcc_and_ckid`, `src/lib.rs:1200`** (вскрылся после починки компиляции):
   ожидание `make_avickid(*b"db", 10) == *b"0adb"` исправлено на `*b"0Adb"`.
   Прод-код не тронут: `to_hex` даёт верхний регистр (`'A'`), как `ToHex` в
   `loader/wine/avifmt.h:150` (`(n) - 10 + 'A'`), и как уже требовала соседняя
   строка теста (`0x1a -> *b"1Awb"`). Нижний регистр в парсинге (`0adb`)
   по-прежнему проверяется отдельной строкой и проходит (`hex_val` принимает оба).

## Проверка (FIX PASS, superseded REALIZATION выше)

- `cargo test` в `batches/W2-B035/`: **26 passed; 0 failed; 0 ignored** (на тот момент).
- 1 pre-existing warning (`unused_mut`) убран уже в REALIZATION-проходе.
