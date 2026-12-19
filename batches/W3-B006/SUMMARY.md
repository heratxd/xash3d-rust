# W3-B006 — SUMMARY

Статус: **PASS (cargo test GREEN)**

## Проверка на диске
- Папка `batches/W3-B006/` существовала до фикса (`src/lib.rs`, `Cargo.toml`, `Cargo.lock`), поэтому PASS1 (создание с нуля) не применялся.
- Лог в `BATCH_TEST_REPORT2.md` (`## W3-B006`): FAIL, 0/0 — не компилировался.

## Исходные ошибки (3)
1. `E0502` (lib.rs:1673): `list[..total.min(list.len())]` — immutable borrow внутри mutable slice.
2. `E0277`: `[u8; 64]: Default` не реализован у `DecalListEntry` (derive `Default`).
3. Синтаксис (lib.rs:2109): `node.num surfaces = 1;` — пробел вместо поля `numsurfaces`.

## Что исправлено (только `batches/W3-B006/`)
- E0502: длина вынесена в локальную переменную `let n = total.min(list.len()); list[..n].sort_by(...)`.
- `DecalListEntry`: убран `Default` из derive, сделан ручной `impl Default` (`name: [0; 64]`, остальные — нули/`ModelState::default()`).
- `node.num surfaces` → `node.numsurfaces` (поле `BspNode` из `com_model.h`).
- `decal_alloc` был заглушкой (всегда `None`/мёртвый код, из-за неё падали `decal_surface`/`placed_system`-тесты): реализована логика C (`R_DecalAlloc`, `gl_decals.c:113`) — round-robin по `decal_count`, пропуск `FDECAL_PERMANENT` до `limit` попыток, `limit <= 0` → `None`, unlink выбранной/переданной декали.
- Тест `clip_intersect_top_preserves_c_bug`: код верно повторяет баг C (`out[5] = one[5] + (two[4] - one[5]) * t`), но ожидание считалось при `two[4]=0.8` вместо фактических `1.0` → исправлено ожидание `0.5 → 0.6` и комментарий.

## Результат
```
cargo test: 18 passed; 0 failed; 0 ignored
Doc-tests: 0 passed; 0 failed
```
Предупреждений компилятора нет.

## REALIZATION (W3-B006)

До: **26 вхождений макроса-заглушки** в `src/lib.rs` (20 тел в трёх хост-трейтах — текстуры 2, GL 15, мир 3 — плюс 6 упоминаний в доках; в постановке фигурировало «6» — это, видимо, счёт групп/упоминаний, факт по диску выше). После: **0**.

- **GL — прямой FFI (`RealDecalGl`, алиас `RealGl`), стиль W3-B003:** `#[link(name = "GL")] extern "C"` — подмножество immediate-GL из gl_decals.c/gl_backend.c/gl_image.c: `glActiveTexture`/`glBindTexture` (`GL_Bind`; `unit < 0` = `GL_KEEP_UNIT`, `texture <= 0`/промах реестра = `default_texture`, аналог `tr.defaultTexture`), `glBegin(GL_POLYGON)`/`glEnd`, `glTexCoord2f`, `glVertex3fv`, `glDepthMask`, `glEnable`/`glDisable`, `glBlendFunc`, `glTexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, …)`, `glCullFace` (семантика `GL_Cull`: None → disable, Front → enable+face), `glStencilFunc`/`glStencilOp`, `glColorMask`. Маппинги enum→GL — публичные чистые функции (`gl_cap_value`, `blend_factor_value`, …), покрыты тестом. Контекст крейт не создаёт (интегратор: glX/EGL/SDL) — как W3-B003.
- **VBO (`R_AddDecalVBO`, gl_rsurf.c) — реальная логика + документированный шов:** `DecalVboStaging` — CPU пул `vbos.decaldata` (слоты `numVerts`, `DECAL_VERTS_CUT=8`, `>8` → слот `-1`/fallback client arrays, копирование `VERTEXSIZE` float на вершину, `byte_offset`/`byte_len`/`byte_size`); `RealDecalGl::create_decal_vbo` (`glGenBuffers`+`glBufferData`), `upload_decal_verts` (`glBindBuffer`+`glBufferSubData`+unbind; без буфера — C-семантика `if (!vbos.decaldata) return;`, слот не трогается), `destroy_decal_vbo`. В `DecalSystem::add_decal_to_surface` (build_surfmeshes) вершины из `R_DecalSetupVerts` теперь уходят в новый аддитивный метод трейта `add_decal_vbo_mesh` (дефолт проксирует в старый `add_decal_vbo` — API/тесты сохранены); `RealDecalGl` его переопределяет в upload. Сам индексированный `add_decal_vbo` остался швом renderer-батча: без вершин и без владения `vbos.decaldata` (gl_rsurf.c) грузить нечего — interleaved страйд `vbovertex_t` тоже renderer. Задокументировано в доке трейта и `RealDecalGl`.
- **Текстуры (gl_image.c) и мир (client) — реестр-хосты, дефолты трейтов больше не падают:** `RegistryDecalTextureHost` (индекс → `GlTextureInfo`, интегратор заполняет из `r_textures[]`; промах → `(0,0)`/пусто), `RegistryDecalWorldHost` (сущности/модели/worldmodel; промах → `None`). Дефолты трейтов: текстуры → пусто, мир → `None`, GL → no-op («GL не подключён»). Легаси-имена `Todo*` сохранены как API: текстурный/мировой — алиасы пустых реестров, GL — пустой no-op хост (+ алиас `NoOpDecalGlHost`).
- API сохранён (добавлены только новые типы/методы с дефолтами); все 18 исходных тестов проходят без изменений, Mock-хосты в тестах не тронуты.

## Результат REALIZATION
```
cargo test: 23 passed; 0 failed; 0 ignored   (18 исходных + 5 новых)
Doc-tests: 0 passed; 0 failed
```
Лог: `/tmp/opencode/real-w3b006/after1.log` (before: `before.log`, 18 passed). Бинарь тестов линкуется с libGL (`nm -D`: glBegin/glBindTexture/glBufferSubData/glStencilFunc/glTexEnvi/glVertex3fv…, `ldd` → libGL.so.1). GL-вызовы в тестах не исполняются (нет контекста): проверяются маппинги, реестр, staging-слоты и ранний return upload без буфера; реальный путь размещения через `RealDecalGl` идёт без единого GL-вызова именно из-за этого guard'а.
