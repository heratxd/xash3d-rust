# W3-B001 — `xash3d/engine/client/cl_mobile.c` → Rust (FIX PASS)

Источник: `xash3d/engine/client/cl_mobile.c` (151 строка). Пакет `w3_b001` в `batches/W3-B001/`, тронута только эта папка (+ лог в `BATCH_TEST_REPORT2.md`).

## FIX PASS: было 16 passed / 2 failed → стало 18 / 0

Падавшие тесты (центральный прогон, `BATCH_TEST_REPORT2.md`):

- `vibrate_disabled_does_nothing` — `assert!(c.host.dev.is_empty())` падал.
- `vibrate_negative_warns_and_does_not_call_platform` — `dev.len()` был 2 вместо 1.

### Суд по C (реализация не виновата, чинил тесты)

- `src/lib.rs` (`vibrate_impl`) повторяет C `pfnVibrate` точно: сначала `if (!vibration_enable->integer) return;`, потом `if (life < 0.0f) { MsgDev(D_WARN, "Negative vibrate time: %f\n", life); return; }`, потом `Android_Vibrate(life * vibration_length->value, flags)`. Формат Rust `{life:.6}` совпадает с C `%f`.
- Причина падений — не вибрация, а `make_client()`: он зовёт `mobile_init()`, а в C `Mobile_Init` без клиентского экспорта делает `MsgDev(D_INFO, "Mobility interface not found\n")`. В тесте этот init-лог уже лежал в `host.dev`, поэтому `is_empty()` был ложным, а счётчик — на единицу больше, и `dev[0]` был Info, а не Warn.
- Фикс только в тестах: после `make_client()` сброс `c.host.dev.clear()` с комментарием про init-лог (в обоих тестах). Дополнительно в `vibrate_disabled_does_nothing` добавлен вызов с отрицательным временем при выключенной вибрации — по C тоже молчит (проверка enable раньше negative).

## Проверка

- До фикса (воспроизведено локально): `16 passed; 2 failed`.
- После фикса: `cargo test` — **18 passed; 0 failed; 0 ignored** (+ 0 doc-tests), GREEN.

## NEEDS (без изменений, как было)

- `pfnSys_Warn` в C variadic; в Rust-порте прокидывается только формат-строка.
- `Touch_*`, `Key_*`, `PIC_*`, cvar/cmd-реестр, `Com_GetProcAddress`, `ID_SetCustomClientID` — локальные трейты `MobileHost`/`MobilePlatform`; живой хост подставляет интегратор.
