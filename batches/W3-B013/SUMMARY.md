# W3-B013 — gl_refrag.c

Источник: `xash3d/engine/client/gl_refrag.c` (227 строк)
Крейт: `w3_b013`, edition 2021, ZERO deps, `src/lib.rs` (PASS 1: файлы, центральный cargo test — позже)

## API done (реальная логика, без заглушек)

- `Refrag` — арены `nodes/efrags/entities/models` + free-list пула efrag'ов
  (аналог `cl.worldmodel` + `clgame.free_efrags`); C-указатели заменены индексами.
- `r_remove_efrags` / `R_RemoveEfrags` (C:45-76) — отцепление от leaf-списка через prev-линковку, возврат в free-list, `ent->efrag=None`; освобождённые поля не чистятся (как в C).
- `r_split_entity_on_node` (C:83-138, приватная) — рекурсия: SOLID skip; leaf (`contents<0`) — pop из пула (`too_many_efrags_count` при пустом), append в entity-chain, вставка в голову листа, `topnode`=первый лист/сплиттер (`sides==3`); внутренний узел — `box_on_plane_side`, рекурсия по `sides&1`/`sides&2`.
- `r_add_efrags` / `R_AddEfrags` (C:145-183) — bounds: studio через `studio_bounds` (аналог `pseqdesc[0].bbmin/bbmax`, `None` = `!phdr` -> ранний return без перезаписи `topnode`), прочие — `origin+model.mins/maxs`; `topnode` пишется после сплита. Возвращает число добавленных efrag'ов.
- `r_store_efrags` / `R_StoreEfrags` (C:191-226) — проход по `leafnext`, `visframe`-дедуп по кадру, вызов sink с `ET_FRAGMENTED=4`; `mod_bad`/битый entity/model -> `Err(BadEntityType)` вместо `Host_Error` (обрыв там же). Возвращает число обработанных.
- `box_on_plane_side` (mathlib.h:81-95: аксиальный fast-path) + `box_on_plane_side_general` (world.c:204-256: signbits 0..7) — настоящая математика.
- Бидеры/аксессоры: `init_efrag_pool`, `add_model/add_entity/add_node`, `set_world_root`, `entity_efrag_chain`, `leaf_efrag_chain`, `free_efrag_count`.
- Dedup-локальные типы (секции `// --- dedup:` в коде): `Vec3`, `CONTENTS_EMPTY/SOLID/WATER/SLIME/LAVA/SKY`, `ModType` (Bad=-1..Studio=3), `MPlane`, `BspNode` (объединение mnode/mleaf), `Efrag`, `ModelInfo`, `ClEntity`.
- Тесты (17): аксиальный/general BOX_ON_PLANE_SIDE, straddle на оба листа, one-sided topnode=лист, SOLID skip, WATER-лист, исчерпание пула, remove (голова/середина leaf-списка, переиспользование пула), studio bounds + `!phdr`, no-model, store visframe once/false-sink/bad-type, C-алиасы.

## Stub

- `VisibleEntitySink` (трейт) — GL-сторона `CL_AddVisibleEntity`/`R_AddEntity`; `TodoVisibleSink` — `todo!("... GL draw ...")`.

## NEEDS (вне файла / для дедупликации)

- Реальный `CL_AddVisibleEntity` (cl_frame.c) + `R_AddEntity` (GL draw, ET_FRAGMENTED-путь в gl_rmain.c) — за `VisibleEntitySink`.
- Канон-типы при дедупликации: `mplane_t`/`mnode_t`/`mleaf_t` (com_model.h), `efrag_t`/`cl_entity_t` (cl_entity.h), `model_t`+`modtype_t`, `CONTENTS_*` (const.h), `studiohdr_t`/`mstudioseqdesc_t.bbmin/bbmax` + `Mod_Extradata` (mod_studio) вместо `ModelInfo.studio_bounds`, `BoxOnPlaneSide` (world.c).
- Пул efrag'ов (`clgame.free_efrags`) аллоцируется вне gl_refrag.c — здесь `init_efrag_pool`.
- `MsgDev(D_ERROR,"too many efrags!")` — здесь счётчик `too_many_efrags_count`; `Host_Error` — `Err(BadEntityType)`.
- Отклонения ради безопасности (Rust): нет `world_root` -> no-op вместо разыменования NULL; отсутствующий entity/model в efrag'е -> `Err(mod_bad)` вместо UB.

## REALIZATION

- Счёт `todo!()`: было 1 (`TodoVisibleSink` в `src/lib.rs`) -> стало 0; `unimplemented!`/`panic!` в `src/lib.rs` тоже 0.
- `VisibleEntitySink`: нейтральный дефолт `false` (стиль W3-B003); `NullVisibleSink` — пустой impl поверх дефолта; `TodoVisibleSink` сохранён как legacy-алиас на `NullVisibleSink` (API не сломан, паники нет).
- GL-подсет: trait `FragmentGlBackend` с нейтральными дефолтами (no-op/`GL_NO_ERROR`), `RecordingFragmentGl` (запись `FragmentGlCommand` для тестов без GPU), `RealFragmentGl` (алиас `RealRefragGl`) — прямой FFI `extern "C"` + `#[link(name = "GL")]`: `glPushMatrix`/`glPopMatrix`/`glTranslatef`/`glGetError`, плюс `resolve_gl_symbol` через dlopen/dlsym libGL.so.1 как в W3-B003 `RealGl`. Контекст GL крейт не создаёт.
- `GlVisibleSink<B, F>`: компонует `push_matrix -> translatef(origin[ent]) -> draw_geometry(gl, ent) -> pop_matrix`, успех = геометрия и `get_error() == GL_NO_ERROR`; не-`ET_FRAGMENTED`/нет origin — `false` без GL-вызовов. Меш (`R_AddEntity`/`R_Draw*` в gl_rmain.c) остаётся замыканием интегратора: в самом `gl_refrag.c` GL-вызовов нет, своя математика leaf/efrag (`R_AddEfrags`/`R_RemoveEfrags`/`R_StoreEfrags`, `box_on_plane_side*`) уже реальная и не тронута.
- Примечание по гонке: `src/lib.rs` к моменту проверки уже был переписан параллельным writer'ом (mtime 19:04:22, размер стабилен) — файл не перетирался, добавлен только алиас `RealRefragGl`; перед правкой md5 сверен.
- Тесты: `CARGO_TARGET_DIR=/tmp/opencode/real-w3b013c cargo test` — GREEN, 19 passed / 0 failed (было 17, +2 реальных: neutral-false sink'и и GlVisibleSink push/translate/draw/pop + RealGl-символы).
- Артефакты: `target/` в батче нет (сборка в `/tmp/opencode/real-w3b013c`), мусор не оставлен.

## REALIZATION (W3-B013 continuation)

`cargo test` GREEN — **19 passed, 0 failed** (`CARGO_TARGET_DIR=/tmp/opencode/real-w3b013`). Исполняемых `todo!()`/`unimplemented!()`/`panic!()`: **0** (было 1 `todo!()` в `TodoVisibleSink` + 1 should_panic-тест на нём). API сохранён (`TodoVisibleSink` остался unit-struct'ом, прежние 16 тестов без изменений); panic-тест заменён 3 новыми (итого 19).

1. **Нейтральный дефолт trait** (стиль W3-B003 `GlBackend`): `VisibleEntitySink::add_visible_entity` по умолчанию — `false` («не добавлено», как ложные ветки C `CL_AddVisibleEntity`/`R_AddEntity`), пустые реализации не паникуют и не помечают `visframe`. `NullVisibleSink` — пустая реализация поверх дефолта; `TodoVisibleSink` — то же нейтральное тело под старым именем PASS 1.
2. **`FragmentGlBackend` + `RealFragmentGl` — конкретное GL FFI-подмножество** (стиль RealGl из W3-B003, `#[link(name="GL")]`, без крейтов): `glPushMatrix`/`glPopMatrix`/`glTranslatef`/`glGetError` — единственные GL-операции вокруг submission'а фрагмента, которыми владеет шов этого файла. Дефолты trait нейтральные (no-op / `GL_NO_ERROR=0`). Плюс `resolve_gl_symbol` (dlopen/dlsym libGL.so.1, OnceLock-кэш, null без паники) для проверки экспортов. Контекст не создаётся — текущий, от интегратора.
3. **`RecordingFragmentGl` + `FragmentGlCommand`** — запись последовательности push/translate/pop для тестов без GPU.
4. **`GlVisibleSink<B,F>`** компонует реальный трансформ с геометрией интегратора: `push_matrix → translatef(origin[ent]) → draw_geometry(gl, ent) → pop_matrix`, успех = геометрия `true` и `get_error()==0`; не-`ET_FRAGMENTED`/нет origin — `false` без GL-вызовов; `false` геометрии всё равно закрывает pop. Честная граница (сверено с C): в `gl_refrag.c` и в `R_AddEntity` (gl_rmain.c:408+) GL-вызовов нет — C только ставит entity в static/solid/trans-списки, а меш рисует flush уже в gl_rmain; в `ModelInfo` этого крейта меша нет, поэтому рисование меша — замыкание `draw_geometry` интегратора, а не выдуманный draw здесь.
5. **Линковка проверена** отдельным бинарём в `/tmp/opencode/link_w3b013` (убран после проверки): ссылки только на fn-указатели методов `RealFragmentGl` (GL-вызовы не исполнялись) — `ldd` → `libGL.so.1`, `nm -D` → `U glPushMatrix/glPopMatrix/glTranslatef/glGetError`. В тестовом бинарье методы RealGl dead-strip'ятся (не инстанцируются), поэтому `ldd` там libGL не показывает — проверено именно скратч-бинарём.
6. **Новые тесты**: нейтральность `Null`/`Todo`-alias/пустой реализации + `visframe` не помечается через `R_StoreEfrags`; `GlVisibleSink` на `RecordingFragmentGl` (последовательность, false-геометрия с pop, wrong-type/missing-origin без команд, дефолты бэкенда); `RealFragmentGl` — все 4 символа экспортируются libGL.so.1 (dlsym), конструктор без GL-вызовов.
7. Снят `#![forbid(unsafe_code)]` (нужен FFI); unsafe изолирован в `RealFragmentGl`/`resolve_gl_symbol`. Рефраг-математика (split/remove/store, `box_on_plane_side`) была реальной и не менялась. Раздел Stub выше этим блоком superseded.
