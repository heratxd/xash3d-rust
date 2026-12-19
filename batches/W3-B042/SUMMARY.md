# W3-B042 fix pass vs PASS1

Батч: `batches/W3-B042/` (`w3_b042`, C: `engine/common/imagelib/img_main.c`).
PASS1 был на месте (`src/lib.rs`, ~1500 строк) — не переписывался, только минимальный фикс.

## Ошибки до фикса (по хвосту BATCH_TEST_REPORT2.md, воспроизведено `cargo test`)

- lib: 4 previous errors — `E0277` (`ImageHint: Default` не реализован, `ImageLibState` derive Default, src/lib.rs:275), `E0277` (`SideHint: Default`, :278), C-метка `load_internal:` (:839, в Rust метки только у циклов — 2 диагностических ошибки на одно место).
- lib test: +2 — `E0716` temporary dropped while borrowed (:1334, `fs.calls.borrow()` во временном), `E0308` mismatched types (:1490, `String` в массиве `&str`).

## Фиксы (5 правок, семантика сохранена)

1. `SideHint` / `ImageHint`: добавлен `#[derive(Default)]` + `#[default]` на вариант `No` — нулевое состояние = C, `ImageLibState::default()` как раньше.
2. `load_internal:` -> комментарий `// load_internal:` (fallthrough в коде был обычным продолжением блока, goto не требовался).
3. Тест `load_no_ext_try_all_in_order`: `let binding = fs.calls.borrow();` — биндинг живёт дольше `calls`, ожидаемые значения те же.
4. Тест `save_cubemap_v2_suffixes_and_chunks`: битые `String`-выражения `.replace(' ', "")` / `.replace("边", "")` заменены литералами с тем же итоговым значением: `"cubeny.tga"`, `"cubenz.tga"` (суффиксы CUBEMAP_V2: px/nx/py/ny/pz/nz на базу `cube`).

Изменён только `src/lib.rs`. Продакшн-логика (диспетчер FS_LoadImage/FS_SaveImage, pack/reset, cubemap-стороны) не трогалась.

## Результат

```
cargo test  (batches/W3-B042)
running 24 tests ... ok
test result: ok. 24 passed; 0 failed; 0 ignored
Doc-tests: 0 passed; 0 failed
```

GREEN: 24 passed / 0 failed. Осталось 2 dead_code warning в тестах (`FakeCodec.name`, `with_type`) — не ошибки, не трогал.
