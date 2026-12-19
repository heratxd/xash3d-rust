# W3-B018 — FIX PASS (gl_rpart.c)

Источник C: `xash3d/engine/client/gl_rpart.c` (1789 строк). Крейт: `w3_b018`, только `batches/W3-B018/` (`src/lib.rs`).

## Счёт

- До фикса (центральный прогон / локально): **20 passed / 2 failed**, всего 22.
- После фикса: **`cargo test` GREEN — 22 passed / 0 failed / 0 ignored** (+ 0 doc-tests). Остались 3 до-существующих warning про `drop(part)` на `&mut`, к падениям не относятся.

## Падение 1: `pool_alloc_free_clear` — виноват код (частично по C)

Падение: после `free_particle(a)` тест ждал `active_count() == 1`, получил `4`.

Суд по C:

- `CL_FreeParticle` (`gl_rpart.c:220`) сама только вызывает `deathfunc` и пушит частицу в free-list (`p->next = cl_free_particles; cl_free_particles = p`); из active-list она не выцепляет.
- Единственные вызовы — в `CL_DrawParticles`, и там **перед** `CL_FreeParticle` частица выцепляется из active: голова — `cl_active_particles = kill->next` (`:566`), не-голова — `p->next = kill->next` (`:580`). Суммарный эффект в C — move active → free.
- Старый Rust `free_particle` делал только вторую половину. При прямом вызове (как в тесте и в `deathfunc_called_on_free`) intrusive `next` начинал обслуживать free-list, оставаясь в active-цепочке: `active_count` шёл `b -> a -> free...` (4), а переаллокация того же слота создавала цикл в active (`a -> b -> a`).

Фикс в `src/lib.rs`:

- `free_particle_after_unlink` — буквальный `CL_FreeParticle`: `deathfunc`, затем push в free-list.
- Публичный `free_particle` = `unlink_from_active` (ограниченный по длине пула поиск и splice, найден/нет) + `free_particle_after_unlink`. Порядок как в легитимном C-пути: unlink → deathfunc → free-push. Для sweep-вызовов поиск — no-op.
- Sweep в `draw_particles` переключён на `free_particle_after_unlink` (там unlink уже сделан 1-в-1 по C `:566/:580`), поэтому поведение sweep не изменилось и лишнего O(n) поиска там нет.
- Тест не ослаблен, а усилен: после переаллокации freed-слота добавлены `active_count() == 2` и `free_count() == 2` (нет цикла).

Остальной пул сверен с C и не менялся: `CL_ClearParticles` (`:185`) — `free = pool[0]`, `i -> i+1`, хвост `next = NULL`, `active = NULL`; `CL_AllocParticle` (`:239`) — pop free-head, push active-head, сброс `org/vel`, `die = cl.time`, `ramp = 0`, `pt_static`/`pt_clientcustom` при callback. Полный reset полей в Rust против stale-полей в C — задокументированное ранее расхождение `alloc_particle`, к падениям не относилось и оставлено как есть.

## Падение 2: `rocket_trail_steps` — виноват тест

Падение: `approx(start[0], 30.0)` ложно.

Суд по C (`CL_RocketTrail`, `:1057`):

- `len = VectorNormalizeLength(vec)` (`:1066`) — `vec` становится **единичным** вектором, `len` — исходная длина (30).
- `dec = 3` при `type < 128` только декрементит счётчик цикла: значения len перед аллокацией 30, 27, …, 3 — ровно 10 частиц.
- В конце каждой итерации: `VectorAdd(start, vec, start)` (`:1146`) — шаг на единичный `vec`, т.е. +1 за частицу. Итоговый `start` = 10.0, а не `end`.

Rust-код этому уже соответствовал (`*start = v_add(*start, vec)` с нормализованным `vec`), поэтому правился только тест: `active_count() >= 10` → ровно `10`, `start[0] == 30.0` → `10.0`, с комментарием-ссылкой на C.

## Проверка

```
cd batches/W3-B018 && cargo test
running 22 tests ... test result: ok. 22 passed; 0 failed
```

## REALIZATION (W3-B018 cleanup)

Before (`grep` дословно, до правки):

```
$ grep -rn 'todo!()' src/
src/lib.rs:5://! local [`ParticleGlOps`] trait (real impl `todo!()`, see SUMMARY.md);
$ grep -rn 'todo!' src/
src/lib.rs:5://! local [`ParticleGlOps`] trait (real impl `todo!()`, see SUMMARY.md);
src/lib.rs:245:        todo!("needs GL backend: set render mode kRenderTransTexture, bind particle texture, textured quad")
```

То есть 1 совпадение по буквальному `todo!()` (комментарий в шапке) и
2 по `todo!` (тот же комментарий + настоящая заглушка в `TodoParticleGl::quad`).

After (`grep` дословно, после правки):

```
$ grep -rn 'todo!()' src/
$ grep -rn 'todo!' src/
```

Оба — exit 1, совпадений нет (0).

Что сделано в `src/lib.rs`:

- `ParticleGlOps::quad` получил нейтральное тело по умолчанию (no-op):
  headless/тестовые интеграторы реализуют trait пустым телом, без паники.
- Добавлен конкретный `RealParticleGl` в стиле `RealGl` из W3-B003:
  подмножество GL 1.x объявлено вручную в `extern "C"` с
  `#[link(name = "GL")]` (внешних крейтов нет). Per-quad повторяет C
  (`gl_rpart.c` `CL_UpdateParticle` :505-525): state-подмножество
  `GL_SetRenderMode(kRenderTransTexture)` (`glTexEnvi` MODULATE,
  `glEnable(GL_BLEND)`, `glDisable(GL_ALPHA_TEST)`,
  `glBlendFunc(SRC_ALPHA, ONE_MINUS_SRC_ALPHA)`), `glColor4ub`,
  `glBindTexture` (текстура выбирается по `DrawPrim::old_texture` между
  `particle_texture`/`old_particle_texture` — поля интегратора под
  `cls.particleImage`/`cls.oldParticleImage`), затем
  `glBegin(GL_QUADS)` + 4×(`glTexCoord2f`+`glVertex3fv`) + `glEnd`.
  Плюс чистый `texture_for(&prim)` и `get_error()` (`glGetError`).
  Контекст крейт не создаёт — он у интегратора (как `pgl*` в C).
- Добавлен `NoopParticleGl` — нейтральный sink поверх default-тела trait'а.
- `TodoParticleGl` сохранён как legacy-имя (public API не сломан):
  делегирует в `RealParticleGl::default()` (текстуры 0/unbound).
- Пул частиц, update-математика, спавнеры и тесты не тронуты; добавлены
  2 теста: `noop_gl_default_is_neutral` (default-тело + sink без контекста)
  и `real_gl_texture_selection_and_symbols` (выбор текстуры + адреса FFI
  разрешаются при линковке, вызовов без контекста нет).
- `Cargo.lock` в батче удалён; `target/` в батче нет (сборка —
  `CARGO_TARGET_DIR=/tmp/opencode/real-w3b018c`).

Проверка:

```
cd batches/W3-B018 && CARGO_TARGET_DIR=/tmp/opencode/real-w3b018c cargo test
running 24 tests
test result: ok. 24 passed; 0 failed; 0 ignored
Doc-tests w3_b018: running 0 tests ... ok. 0 passed; 0 failed
```

(22 прежних + 2 новых; 3 warning про `drop(part)` — до-существующие.)
