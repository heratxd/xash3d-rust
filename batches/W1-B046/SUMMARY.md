# W1-B046 — pm_surface.c

Порт `xash3d/engine/common/pm_surface.c` (175 строк) в standalone Rust crate
`w1_b046` (edition 2021, zero deps): `src/lib.rs` (544 строки) +
`tests/port.rs` (389 строк, 19 тестов).

## ⚠ Расхождение с постановкой

В `pm_surface.c` **нет таблиц «имя текстуры → материал/флаги поверхности»**:
файл только идёт по BSP-дереву кисти-модели (`mnode_t` → `mplane_t`),
находит пересечённую линию `msurface_t` и возвращает её
`texinfo->texture->name`. Таблиц выдумывать не стал — порт 1-в-1 по
фактическому C, а «известные имена текстур» в тестах — это репрезентативные
BSP/WAD-имена (`brickwall`, `metal1`, `{water`, `*sky`, …), проверяющие
verbatim pass-through имени найденной поверхности.

## API done (реальная логика, без todo!())

- `PM_RecursiveSurfCheck(model, node_idx, p1, p2) -> Option<usize>` —
  рекурсия по нодам: `contents < 0` → None (leaf); fast-path плоскостей
  `type < 3`, иначе `DotProduct − dist`; спуск в `children[0/1]` при
  одностороннем трейсе; `frac = t1/(t1−t2)` с clamp 0..1; рекурсия в
  `children[side]` с сохранённым C-условием «now this is weird»
  (мёртвая вторая часть — как в оригинале); скан поверхностей ноды:
  `ds/dt = (int)(dot(mid, vecs[i]) + vecs[i][3])` (truncation toward zero,
  как C cast), проверка `texturemins/extents` включительно; финальная
  рекурсия в `children[side^1]`.
- `PM_TraceSurface(pe, start, end) -> Option<usize>` и
  `PM_TraceTexture(pe, start, end) -> Option<&str>` — guard
  `model != NULL && type == mod_brush`, `offset = hulls[0].clip_mins +
  pe.origin`, локальные координаты, старт с `hulls[0].firstclipnode`.
  В C тело трансформирования продублировано в обеих функциях; здесь
  общий приватный `trace_surface` (поведение идентично).
  - **C-ксяк сохранён**: при `angles != 0` в `Matrix4x4_VectorITransform`
    передаётся исходный `start`/`end`, а не `start_l`/`end_l`.
  - `PM_TraceTexture`: `None` при отсутствии поверхности / `texinfo` /
    `texture`, иначе имя текстуры до первого NUL.
- `Matrix4x4_CreateFromEntity` (все 4 ветки: roll/pitch/yaw/identity,
  non-vectorized вариант из matrixlib.c; `XASH_VECTORIZE_SINCOS` даёт те
  же sin/cos — не портирован) и `Matrix4x4_VectorITransform` — порт
  `engine/common/matrixlib.c:345/268`.
- Хелперы: `MPlane::plane_diff` (= C `PlaneDiff`), `MPlane::axial`,
  `Texture::from_name`/`name_str`; константы `PITCH/YAW/ROLL`, `M_PI2`,
  `CONTENTS_EMPTY`, `mod_brush`; enum `ModType` (repr i32: −1/0/1/2/3).

## Stub (dedup, только читаемые этим файлом поля)

Указатели C заменены owned-аренами + индексами (`Option<usize>` =
`NULL`-указатель; leaf-ребёнок = арена-нода с `contents < 0`), типы —
минимальные локальные версии, поля вне `pm_surface.c` опущены:

- `Model` (C `model_t`: только `typ`, `nodes`, `surfaces`, `hulls`),
  `MNode` (C `mnode_t`: `contents`, inline `plane`, `children:[usize;2]`,
  `firstsurface`, `numsurfaces`), `MPlane` (= C `mplane_t`, все поля,
  `typ` = C `type`), `MSurface` (только `texturemins`, `extents`,
  `texinfo: Option<MTexInfo>`), `MTexInfo` (все 4 поля, `texture:
  Option<Texture>`), `Texture` (только `name: [u8;16]`), `Hull`
  (`firstclipnode`, `clip_mins/maxs`), `PhysEnt` (только `origin`,
  `angles`, `model: Option<Model>`). Все — с алиасами-подписями C-имён
  (`model_t`, `mnode_t`, …).

Безопасные отклонения от UB в C: `texinfo = None` → поверхность
пропускается (в C — null-deref), выход за границы `surfaces`/`nodes` и
отрицательный `firstclipnode` → `None`.

## NEEDS

- Dedup при интеграции: `Model/MNode/MSurface/MTexInfo/Texture/Hull`
  → полные версии из `xash3d/common/com_model.h`; `PhysEnt` → из
  `pm_shared/pm_defs.h`; `ModType` → `modtype_t` оттуда же;
  `Matrix4x4_*`, `dot_product/vector_lerp/vector_is_null`, `M_PI2`,
  `PITCH/YAW/ROLL` → общие mathlib/matrixlib. `todo!()` в крейтете нет.
- Если объединённому коду нужны настоящие указатели на ноды/поверхности —
  заменить индексы на `Rc`/ссылки одним проходом по трём функциям.

## Проверка

`cargo test` — 19 тестов в `tests/port.rs`, все зелёные, без варнингов:
crossing hit/miss, first-match и граница `extents` (включительно),
same-side спуск без проверки поверхностей, leaf-root, двух-уровневая
рекурсия в `children[side^1]`, generic plane (`type >= 3`), truncation
`16.9 → 16` и отрицательные texcoords, null-texinfo пропуск /
null-texture = hit без имени, non-brush/no-model, offset
`clip_mins + origin`, выбор `firstclipnode`, yaw-90 поворот трейса,
verbatim имена текстур (7 шт.), NUL/усечение поля `name[16]`,
`plane_diff`, все ветки матрицы и `VectorITransform`.
