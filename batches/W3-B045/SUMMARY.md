# W3-B045 — `img_utils.c` → Rust (FIX PASS)

## Было / стало

- Было (BATCH_TEST_REPORT3.md, `## W3-B045`): FAIL 0/0, compile error —
  `expected one of ! or ::, found #` at `src/lib.rs:148` (`#[derive(...)]`
  for `PixFormat`); виновная строка — голый идентификатор
  `dead_placeholder_remove_me` на `src/lib.rs:142` между `PALETTE_Q1`
  и секцией `PixFormat`.
- Стало: `cargo test` GREEN — **22 passed / 0 failed / 0 ignored**,
  doc-tests 0 passed / 0 failed.

## FIX PASS (только `batches/W3-B045/`)

### 1. Синтаксис из центрального лога

- Удалён `dead_placeholder_remove_me` (`src/lib.rs:142`). Это был не
  макрос-CALL, а мусорный плейсхолдер: парсер ждал продолжения пути/
  макроса и падал на следующем `#[derive]`. Семантики у строки не было.

### 2. Ошибки компиляции, замаскированные синтаксической

После снятия синтаксической ошибки `cargo test` вскрыл (все правки
минимальные, семантика сохранена):

- **E0425 `PALETTE_HL`** (6 использований: `compare_palette`,
  `build_palette_hl_table`, фолбэк LMP, `get_palette_hl`, тесты) —
  константы не было. Добавлена по `palette_hl` из `img_utils.c:60-84`:
  побайтно сверено скриптом с обеих C-таблиц — HL-768 совпадает с Q1
  во всём, кроме записи 244: `[127,191,255]` → `[0,255,0]`. Реализовано
  const-копией `PALETTE_Q1` с тремя присваиваниями записи 244 (таблица
  не дублируется, значения — точные C).
- **E0502 `light_gamma`**: `self.pixel_count()` вынесен в `let pixels =
  ...` перед `&mut self.buffer` (`pixel_count` — чистый `width*height`,
  побочных эффектов нет).
- **E0382 (только тест `convert_pal32_to_24`)**: `pic.palette.unwrap()`
  → `pic.palette.as_ref().unwrap()` — `unwrap` уносил поле, а ниже
  тест ещё зовёт `pic.convert_pal_to24bit()` (при `Indexed24` как
  раньше возвращает `false`).
- **`0..256u8` (только тест)**: `overflowing_literals` → `0..=255u8`,
  те же 256 значений, `wrapping_add(1/2)` без изменений.

### 3. Runtime: по C виноват тест, не реализация

Тесты `filter_blur_uniform_and_grayscale` и
`process_filter_and_gamma_flags` ждали для uniform-90 + blur 1/9 +
`GL_MODULATE` неизменный `[90,90,90,200]`. Прод-код `apply_filter`
дословно повторяет C `Image_ApplyFilter` (`img_utils.c:1476-1537`):
`vout = 90` остаётся в байтовой шкале (в 0..1 нормирует только ветка
`FILTER_GRAYSCALE`), `src = 90/255`, Modulate:
`tmp = vout * src * 255 = 8100` → clamp **255**. Прод-код не тронут;
в тестах ожидание Modulate-кейсов исправлено на `[255,255,255,200]`
(альфа 200 сохраняется). Подкейс grayscale+Replace ожидаемо даёт 90
и не менялся.

## Counts

- Центральный прогон до фикса: 0 passed / 0 failed (не компилировалось).
- После FIX PASS: **22 passed / 0 failed / 0 ignored**, doc-tests 0/0.
- Файлы: только `src/lib.rs` (правки выше) + этот `SUMMARY.md`.
