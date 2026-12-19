# W3-B005 — `xash3d/engine/client/gl_cull.c` → Rust (crate `w3_b005`)

## Files
- `Cargo.toml` — package `w3_b005`, edition 2021, zero dependencies.
- `src/lib.rs` — ported module + `#[cfg(test)]` tests.
- `SUMMARY.md` — this file.

Source: 228 lines (204 code incl. `#ifndef XASH_DEDICATED` guard; the
whole file is excluded for dedicated builds — not modelled, the crate
is always the client variant). GL calls: none (only `GL_FRONT`/`GL_BACK`
enum comparisons against `glState.faceCull`).

## Public API (count: 41 items = 23 consts + 1 alias + 6 structs + 2 free fns + 3 helpers + 2 `MPlane` ctors + 4 `CullCtx` methods)
- **4 ported functions** (C names snake_cased):
  - `r_cull_box(frustum, r_nocull, mins, maxs, clipflags) -> bool` — pure
    core of `R_CullBox` over an explicit plane slice.
  - `r_cull_sphere(frustum, r_nocull, centre, radius, clipflags) -> bool`
    — pure core of `R_CullSphere`.
  - `CullCtx::r_cull_model(e, is_viewent, origin, mins, maxs, radius) -> i32`
    — `R_CullModel`.
  - `CullCtx::r_cull_surface(surf, info, e, clipflags) -> bool` —
    `R_CullSurface`.
  - plus `CullCtx::r_cull_box` / `CullCtx::r_cull_sphere` wrappers reading
    `ctx.frustum` / `ctx.r_nocull` (the C globals `RI.frustum`/`r_nocull`).
- **6 local minimal types** (all marked `dedup` in code): `MPlane`
  (com_model.h `mplane_t`; C `type` → `plane_type`), `EntityState` +
  `ClEntity` (entity_state.h/cl_entity.h, only `effects`/`rendermode`/
  `entity_type`/`index`), `Msurface` (com_model.h, only
  `plane`/`flags`/`visframe`/`has_texinfo`/`has_texture`/`has_decals`),
  `MExtraSurf` (com_model.h `mextrasurf_t`, only `mins`/`maxs`),
  `CullCtx` (bundles every global read: `RI.frustum/clip_flags/params/
  third_person/draw_ortho/current_wave_height`, `r_nocull`,
  `r_faceplanecull`, `glState.face_cull`, `tr.modelorg/framecount`,
  `cl.refdef_viewentity/playernum`, local-player index; pointer
  identities `e == &clgame.viewent` and `RI.currententity ==
  clgame.entities` become caller booleans `is_viewent` /
  `current_entity_is_world`).
- **1 type alias**: `Vec3 = [f32; 3]` (dedup: mathlib `vec3_t`).
- **3 helpers** (dedup: mathlib.c/h, needed by the port):
  `signbits_for_plane`, `plane_diff`, `vector_is_null`;
  `MPlane::new` (computes signbits) / `MPlane::with_signbits`.
- **23 constants**: `BACKFACE_EPSILON=0.01`, `PLANE_X/Y/Z/NONAXIAL=0..3`,
  `RP_MIRRORVIEW/ENVVIEW/OLDVIEWLEAF/CLIPPLANE/FLIPFRONTFACE` +
  `RP_NONVIEWERREF`, `EF_NOREFLECT/REFLECTONLY/NOWATERCSG` (1<<24/25/26),
  `SURF_NOCULL/PLANEBACK/WATERCSG` (BIT0/1/3), `ET_PLAYER=1`,
  `K_RENDER_TRANS_TEXTURE=2`, `K_RENDER_TRANS_ADD=5`, `GL_FRONT=0x0404`,
  `GL_BACK=0x0405`, `FRUSTUM_PLANES=6`.

## Exact semantics preserved (not paraphrased)
- Box: corner per `signbits` 0..7 picked exactly as the C switch (neg
  normal component ⇒ `mins`, else `maxs`); strict `< dist`; unknown
  `signbits > 7` returns `false` immediately (C `default:`), aborting
  the whole test even if a later plane would cull.
- Sphere: `dot(centre, normal) - dist <= -radius` (`<=` boundary culls;
  box boundary does not — asymmetry kept and tested).
- Bit loop `1<<i` vs `clipflags`; `r_nocull` ⇒ `false` for box/sphere.
- `R_CullModel`: viewent ⇒ `1` iff `RP_NONVIEWERREF` else `0` (sphere
  not consulted); `EF_NOREFLECT`+mirror ⇒ 1; `EF_REFLECTONLY`+no-mirror
  ⇒ 1; first-person local player (`RP_LOCALCLIENT` = local index match
  + `ET_PLAYER`, `!third_person`, `viewentity == playernum+1`) ⇒ 1 only
  when not mirror view, otherwise falls through to the sphere test.
  `mins`/`maxs` params unused in C — kept, ignored (tested).
- `R_CullSurface` check order verbatim: null surf/texinfo/texture ⇒
  true → `SURF_WATERCSG` w/o `EF_NOWATERCSG` ⇒ true → `SURF_NOCULL` ⇒
  false → decals+`kRenderTransTexture|Add` ⇒ false → `r_nocull` ⇒
  false (so `r_nocull` does **not** save a water-CSG surface) → world
  `visframe != framecount` ⇒ true → face-plane cull → final
  `clipflags != 0 && R_CullBox(info.mins, info.maxs, clipflags)`.
  Face-plane: only when `r_faceplanecull && face_cull != 0 &&
  current_wave_height == 0.0 && !VectorIsNull(normal)`; ortho quirk
  `dist = normal[2]` (modelorg ignored) kept; `GL_FRONT || mirror` and
  `GL_BACK` branches with `>= -EPS` / `<= EPS` kept; other non-zero
  `face_cull` values fall through (no cull), as in C.
- `PlaneDiff`: axial `type<3` ⇒ `point[type] - dist`, else full dot.

## Deviations (only these)
- `SURF_INFO(surf, RI.currentmodel)` pointer arithmetic replaced by a
  caller-passed `&MExtraSurf`.
- `surf.plane: None` (NULL in C) skips the face-plane test instead of
  dereferencing NULL (unreachable in C only by loader invariant).
- Frustum slice longer than 32 planes: planes with `i >= 32` are
  skipped (`checked_shl`); C `RI.frustum[6]` never reaches this.

## Tests (in `src/lib.rs`, 12 tests)
Numeric/exact: signbits & axial/nonaxial `plane_diff`; box
inside/straddle/touching(`==dist` kept)/outside, negative-normal corner
pick, unknown-signbits abort, per-plane clip bits (plane 1 = bit 2),
`r_nocull`; sphere boundary `<=`; model viewent/mirror/reflect/local-
client matrix incl. fall-through and ignored mins/maxs; surface
early-out order incl. water-CSG-before-`r_nocull`, decals, world
visframe, `GL_FRONT`/`GL_BACK`/`PLANEBACK`/mirror/wave/null-normal,
ortho `normal[2]` quirk, final box with `clipflags==0`.

## NEEDS (for integrator)
- Dedup marked locals with owning modules: `Vec3`/`MPlane`/
  `signbits_for_plane`/`plane_diff`/`vector_is_null`/`PLANE_*` →
  mathlib/com_model; `ClEntity`/`EntityState`/`ET_PLAYER` →
  cl_entity/entity_state/entity_types; `Msurface`/`MExtraSurf`/`SURF_*`
  → com_model/bspfile; `RP_*` → gl_local (`RI`); `EF_*`/
  `K_RENDER_TRANS_*` → consts; `GL_FRONT/BACK` → glvars. Replace the
  local structs with the real ones (only the listed fields are read).
- Wire `CullCtx` from the real globals at call sites: `RI.frustum/
  clipFlags/params/thirdPerson/drawOrtho/currentWaveHeight/currententity`,
  cvars `r_nocull`/`r_faceplanecull`, `cl.refdef.viewentity`,
  `cl.playernum`, `CL_GetLocalPlayer()`, `tr.modelorg/framecount`,
  `glState.faceCull`, `&clgame.viewent` identity, `clgame.entities`
  identity, and `SURF_INFO(surf, RI.currentmodel)` → `&MExtraSurf`.
- `Msurface.has_texinfo/has_texture/has_decals` are flattened nullable
  pointers; map from the real `Option` fields (`texinfo`,
  `texinfo.texture`, `pdecals`) at the boundary.
- Decide whether the real `Msurface.plane` stays `Option<MPlane>` or a
  required plane (the None-skip deviation above then disappears).
