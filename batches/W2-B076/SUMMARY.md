# W2-B076 — sv_world.c → Rust

- Source: `xash3d/engine/server/sv_world.c` (1735 lines)
- Crate: `batches/W2-B076/` — package `w2_b076`, edition 2021, zero deps, `src/lib.rs` (~3460 lines incl. tests)
- Local verification: `cargo test` — 24 passed, 0 failed (central re-test by orchestrator).

## Done (real logic)

- **Box hull**: `init_box_hull` (= `SV_InitBoxHull`, 6 planes/clipnodes chain), `hull_for_box` (= `SV_HullForBox`). Bool fn `studio_player_blend` (= `SV_StudioPlayerBlend`).
- **Hull selection**: `hull_auto_select` (= `SV_HullAutoSelect`), `hull_for_bsp_select` (= HL/Quake1/Quake2 branches of `SV_HullForBsp`), `SvWorld::hull_for_bsp` / `hull_for_entity` (= `SV_HullFor*`, incl. origin add + design-error recording instead of NULL return path).
- **Area tree**: `create_area_node` (= `SV_CreateAreaNode`, depth 4 → 31 nodes, axis/dist/child order faithful), `clear_world` (= `SV_ClearWorld`, lightstyle reset + box hull re-init), `unlink_edict`, `link_edict` (= `SV_LinkEdict`: FOLLOW leaf copy, leaf overflow → headnode, solid/trigger/water list choice, touch semaphore), `touch_links` (= `SV_TouchLinks` incl. groupinfo + brush-trigger accuracy + rotational triggers).
- **BSP tree walks**: `find_touched_leafs` (= `SV_FindTouchedLeafs`, leaf overflow sentinel, straddle headnode), `headnode_visible` (= `SV_HeadnodeVisible`), `box_on_plane_side_macro` + `box_on_plane_side` (= `BOX_ON_PLANE_SIDE`/`BoxOnPlaneSide`).
- **Point contents**: `true_point_contents` / `point_contents` (= `SV_TruePointContents`/`SV_PointContents`, CURRENT_* → WATER mapping), `water_links` (= `SV_WaterLinks`).
- **Hull tracing (core)**: `pm_hull_point_contents` (dedup from pm_trace.c), `recursive_hull_check` (= `SV_RecursiveHullCheck`, DIST_EPSILON crosspoint, backup loop), `clip_move_to_entity` (= `SV_ClipMoveToEntity`, rotated BSP + transform-bbox branch + studio multi-hull merge), `clip_to_links` / `clip_to_world_brush_h` (all filters: groupinfo, monsterclip, glass, owner, trigger-in-list, point-vs-size), `sv_move` / `sv_move_no_ents` (= `SV_Move`/`SV_MoveNoEnts`, missile mins2, fraction rescale), `custom_clip_move_to_entity`, `test_entity_position`, `move_toss` (+ dedup `check_velocity`).
- **Surface/texture**: `trace_surface` / `trace_texture` (= `SV_TraceSurface`/`SV_TraceTexture`) over a local dedup copy of `PM_RecursiveSurfCheck` (pm_surface.c).
- **Lighting**: `run_light_styles`, `set_light_style`, `get_light_style`, `recursive_light_point` (= `SV_RecursiveLightPoint` incl. SURF_DRAWTILED skip + lightmap sampling), `light_for_entity` (= `SV_LightForEntity`).
- **Matrix dedup helpers** (`matrix_create_from_entity`, `matrix_vector_itransform`, `matrix_transform_positive_plane`, `matrix_invert_simple`) and **world.c dedup helpers** (`world_move_bounds`, `world_combine_traces`, `world_transform_aabb`, `rank_for_contents`) — real math, local copies marked `dedup:`.

## Stub / adapted (NEEDS)

- **Dedup structs** (local minimal, marked `// dedup:`): `Plane`(=mplane_t), `ClipNode`(=dclipnode_t), `Hull`(=hull_t, owned Vecs), `Model`(=model_t subset), `BspTree`/`BspNode`/`NodeChild`(=mnode_t/mleaf_t via indices; leafs[0] solid dummy, leafnum = idx-1 as in C), `Surface`/`TexInfo`/`Color24`, `SeqDesc`, `Edict`(=edict_t+entvars subset), `AreaNode`(=areanode_t with `Vec<usize>` id lists instead of intrusive `link_t`), `LightStyle`, `Trace`(=trace_t, ent = edict id).
- **`SV_HullForStudioModel`**: selection logic + point-trace/clienttrace scaling real; hitbox hull construction delegated to `Hooks::studio_hulls` (dedup: `Mod_HullForStudio`) — default `NoHooks` falls back to bbox hull like C. `Mod_HitgroupForStudioHull` → `Hooks::hitgroup_for_studio_hull` (default 0).
- **Game DLL callbacks stubbed via `Hooks` trait**: `pfnTouch` (recorded in `SvWorld::touched` + `on_touch`), `SV_TriggerTouch` override, `pfnShouldCollide`, custom-physics `ClipMoveToEntity` (None = C's "function missed" allsolid=false path). `SV_CopyTraceToGlobal` → `SvWorld::last_trace`. `svc_lightstyle` BF writes → `reliable_lightstyles` log.
- **`pfnSetAbsBox`** replaced by local abs-box computation (origin+mins/maxs, HL default semantics) — verify against game DLL if a custom one is used.
- **Errors**: `Host_MapDesignError`/`Host_Error` recorded in `SvWorld::errors`; bad clipnode in `recursive_hull_check` returns `false` instead of aborting; `get_light_style` still panics for style ≥ 256 (mirrors Host_Error), negative clamps to 0 as in C. `set_light_style` guards out-of-range (C would overflow).
- **`hull_for_box` aliasing**: C returns pointer to shared static `box_hull` mutated per call; Rust returns a snapshot clone of `SvWorld::box_hull` — callers must not rely on C aliasing.
- **`check_angles`** ported exactly from world.h macro ((int)x ∈ ±90/180/270).

## Tests

24 unit tests in `src/lib.rs`: box hull structure/contents/trace hit+miss+startsolid, studio blend branches, BSP hull selection (HL/Quake/auto/liquid), area tree link/unlink/water routing, touch-links fire/no-fire, point contents + water CURRENT mapping, `SV_Move` wall hit, move-bounds/combine-traces, BoxOnPlaneSide, leaf finding/visibility, lightstyles run/set/get, light-for-entity branches, recursive light point sampling, trace surface/texture, move-toss restore, test-entity-position, studio hull hook fallback, check-velocity clamp, matrix round-trip, clip-to-links blocker hit.
