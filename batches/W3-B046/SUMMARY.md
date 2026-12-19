# W3-B046 — FIX PASS (img_wad.c)

## Ошибки из BATCH_TEST_REPORT3.md (## W3-B046) и фикс

1. **E0308 ×2 (lib, «could not compile due to 2 previous errors`)**
   `PALETTE_Q1`/`PALETTE_HL` были пустыми плейсхолдерами
   (`[/*__PALETTE_Q1__*/]`, размер 0 вместо 768).
   Фикс: вставлена настоящая `palette_q1[768]` из
   `xash3d/engine/common/imagelib/img_utils.c` (проверено скриптом:
   768 значений, побайтовое равенство C-массиву).
   `PALETTE_HL` выведен const-блоком из Q1: только entry 244
   `[127,191,255] -> [0,255,0]` (единственное отличие в C, индексы
   732..734; проверено скриптом против `palette_hl`).

2. **E0502 ×2 (lib test, строки `image_load_spr(..., &mut buf, buf.len())`)**
   Фикс: `buf.len()` вынесен в `let fs` перед вызовом (в
   `invalid_sizes_rejected` и `word_truncation_like_c`). Семантика та же.

3. **Скрытые за ошибками компиляции падения тестов (исправлены ожидания,
   продакшн-код не тронут — он соответствует C):**
   - `palettes_are_768...`: ждал diff на entry 224 (`[87,127,191]` —
     это середина entry 243/244). В C diff на entry 244:
     Q1 `[127,191,255]`, HL `[0,255,0]`. Тест поправлен на 244.
   - `load_mip_hl_normal_palette`: первый пиксель = индекс 1, а цвет
     стоял в entry 0. Цвет перенесён в entry 1 (`pal[3..6]`).
   - `load_lmp_variants`: первый пиксель = 255 (HAS_ALPHA), а цвет
     стоял в entry 0 и ожидалась alpha 255. В C entry 255 при NORMAL
     маскируется `&= 0xFFFFFF` (alpha 0). Цвет перенесён в entry 255,
     ожидание `[11,22,33,0]`.

## Проверка

- `cargo test` в `batches/W3-B046`: **16 passed; 0 failed; 0 ignored**
  (doc-tests: 0). До фикса: lib не компилировался (2×E0308),
  lib test — 4 ошибки.
- Остались только warnings (unused assignments в ветке Q1-MIP и
  unused_mut в тесте) — ошибок нет, по minimal-fix не трогались.
