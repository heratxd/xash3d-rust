# W2-B073 — `xash3d/engine/server/sv_move.c` → Rust (FIX PASS)

Источник: `xash3d/engine/server/sv_move.c` (564 строки). Пакет `w2_b073` в `batches/W2-B073/`, тронута только эта папка (+ лог в `BATCH_TEST_REPORT2.md`).

## FIX PASS: было 21 passed / 2 failed → стало 23 / 0

Падавшие тесты (центральный прогон, `BATCH_TEST_REPORT2.md`):

- `anglemod_wraps_like_c` — `(anglemod(725.3) - 5.0).abs() < 0.01` падал.
- `water_move_drowning_and_breathing` — `ent.air_finished`: left 0.0, right 17.0.

### Суд по C (реализация не виновата в обоих местах, чинил тесты)

- `anglemod` (`src/lib.rs:223-225`) дословно повторяет C `mathlib.c:46`: `(360.0f/65536) * ((int)(a*(65536/360.0f)) & 65535)`. Для 725.3: `(int)(725.3*65536/360) = 132036`, `132036 & 65535 = 964`, `964*360/65536 = 5.29541015625`. Ожидание теста `5.0` было неверно (725.3−720=5.3, не 5.0). Фикс только теста: ожидание `5.29541015625` (<1e-6) + `anglemod(725.3) == anglemod(5.3)`.
- `sv_water_move` (`src/lib.rs:452-467`) дословно повторяет C `sv_move.c:123-141`, включая условие утопления `((flags & FL_SWIM) && waterlevel > drownlevel) || waterlevel <= drownlevel` (sv_move.c:125). Тест брал мёртвого (`deadflag=2` → `drownlevel=1`), `FL_SWIM`, `waterlevel=3` и ждал else-ветку (дыхание, `air_finished=17`). По C при `FL_SWIM && 3 > 1` срабатывает первая часть условия — это drown-ветка; else достижима только при `!FL_SWIM && waterlevel > drownlevel`. Фикс только теста: закреплён квирк C (FL_SWIM-сценарий → `air_finished` остаётся 0, `dmg` 0, т.к. `air_finished=0` не `> time`), а дыхательная проверка перенесена на тот же сценарий без `FL_SWIM` (`air_finished=17`, `dmg=2`).

Прод-код не тронут.

## Проверка

- До фикса (воспроизведено локально): `21 passed; 2 failed`.
- После фикса: `cargo test` — **23 passed; 0 failed; 0 ignored** (+ 0 doc-tests), GREEN.
