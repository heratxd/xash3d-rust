# W2-B061 — world.c (256) + world.h (108) → Rust

Пакет `w2_b061`, edition 2021, zero deps. PASS 1: только файлы
(`Cargo.toml`, `src/lib.rs`, `tests/api.rs`, этот SUMMARY) — cargo test
гоняет оркестратор.

## Готово (real, дословно по C)

Функции из world.c — все 8:
- `clear_link` / `remove_link` / `insert_link_before` — unsafe, `*mut link_t`, 1-в-1 как C (headnode-семантика: prev=next=self и т.д.).
- `world_move_bounds` (+ `move_bounds` с возвратом) — заметённый бокс ±1.0, else-ветка при `end <= start`.
- `world_combine_traces` — замена при allsolid/startsolid/fraction<, `ent=touch`, startsolid старого cliptrace форсится обратно в true (как в C).
- `world_transform_aabb` (+ `transform_aabb`) — 8 углов × обратная простая матрица, ClearBounds-инициализация, sanity-clear в ноль. Как в C: только первые 3 элемента строк (vec3 dot), translation-столбец не применяется.
- `rank_for_contents` — 0..12 по таблице C, user-contents → 13.
- `box_on_plane_side` — signbits 0..7 дословно, default → dist1=dist2=0.
- Макросы: `box_on_plane_side_macro` (BOX_ON_PLANE_SIDE, axial fast-path при type<3), `check_angles`.
- `ET_NAME`/`et_name` = ["normal","player","tempentity","beam","fragmented"].

Константы world.h: MOVE_NORMAL/NOMONSTERS/MISSILE, FMOVE_IGNORE_GLASS/SIMPLEBOX, CONTENTS_NONE, MAX_TOTAL_ENT_LEAFS=128, AREA_NODES=32, AREA_DEPTH=4, MAX_EVENT_QUEUE=64.

Типы хвоста world.h: `event_args_t` (полный, из event_args.h, + FEVENT_ORIGIN/ANGLES), `event_info_t`, `event_state_t` (ei[64]).

Бонус-real (нужен трейсу через халлы): `sv_recursive_hull_check` — объявлен в world.h, тело в `engine/server/sv_world.c` (не в паре): рекурсия по clipnode, DIST_EPSILON-сдвиг точки пересечения, backup-цикл frac-=0.1, заполнение plane/fraction/endpos, bad-node → panic (Host_Error). Работает через трейс `HullTrace`; конкретный `LocalHull` с настоящим обходом `hull_point_contents` (= PM_HullPointContents из pm_trace.c) и `plane_diff`. Плюс real dedup-хелперы: `matrix4x4_invert_simple`, `clear_bounds`.

## Dedup (локальные минимальные, marked)

- `link_t`/`link_s` (const.h), `edict_t` (opaque, только как `trace_t.ent`), `plane_t`, `trace_t` (const.h, поля/порядок как в C; qboolean — repr(C)-enum, как W2-B007).
- `mplane_t` (com_model.h; поле `type` → `type_`), `dclipnode_t` (bspfile.h, children i16).
- `LocalHull`/`hull_t` — комомодельный hull_t, но clipnodes/planes — Vec вместо указателей.
- CONTENTS_* (const.h, −1..−19), DIST_EPSILON (mod_local.h), vec/mat typedefs.

## Stub / нет

- Функций-заглушек нет. `edict_t` — opaque-заглушка по сути C.
- Не портировано (вне пары): areanode/area-tree (только лимиты-константы), lightstyle.h include, вызовы SV_ClipMoveToEntity и т.п.

## NEEDS (интегратору)

- Свести dedup-типы с каноническими: link_t, trace_t/plane_t, mplane_t, dclipnode_t, hull_t (Vec→поинтеры/slice), edict_t, qboolean, CONTENTS_*.
- `sv_recursive_hull_check`: сверить с каноническим PM/SV-вариантом при слиянии (здесь тело из sv_world.c); ASSERTNAN заменён на debug_assert.
- MsgDev(D_ERROR) в TransformAABB и D_WARN в backup-цикле — опущены (только clear/return как в C).

## Тесты

Inline (8) + `tests/api.rs` (1): константы, rank-порядок, move-bounds обе ветви, combine-правила incl. startsolid, link-цепочка, box-plane стороны incl. macro и неизвестные signbits, check_angles, transform identity+rot90, hull point-contents, recursive hit/miss/startsolid, event_state default.
