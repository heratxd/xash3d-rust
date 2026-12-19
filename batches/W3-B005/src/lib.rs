//! Port of `xash3d/engine/client/gl_cull.c` (228 lines): frustum / PVS
//! culling routines `R_CullBox`, `R_CullSphere`, `R_CullModel`,
//! `R_CullSurface`.
//!
//! Faithfulness notes:
//! - Box: per-plane corner picked by `mplane_t.signbits` (0..=7), strict
//!   `< dist` test; unknown `signbits` (>7) aborts the whole test with
//!   `false` exactly as the C `default:` branch does.
//! - Sphere: `dot(centre, normal) - dist <= -radius` (`<=`, not `<`).
//! - Loop bit `1,2,4,...` matched against `clipflags`; disabled planes
//!   are skipped. `r_nocull` short-circuits box/sphere to `false`.
//! - `R_CullSurface` keeps the exact C check order (see fn docs),
//!   including `r_nocull` being consulted only *after* the water-CSG /
//!   no-cull / decal early-outs, and the ortho `dist = normal[2]` quirk.
//!
//! Globals in C (`RI.*`, `r_nocull`, `r_faceplanecull`, `cl.*`, `tr.*`,
//! `glState.faceCull`, `clgame.viewent/entities`) are replaced by the
//! explicit [`CullCtx`] plus caller-supplied identity booleans
//! (`is_viewent`, `current_entity_is_world`). No GL calls exist in the
//! source file (only GL enum comparisons against `glState.faceCull`).
//!
//! Local minimal types marked `dedup` must be merged with the owning
//! types at integration: [`MPlane`] (com_model.h), [`Vec3`]
//! (mathlib.h `vec3_t`), [`ClEntity`]/[`EntityState`]
//! (cl_entity.h / entity_state.h), [`Msurface`]/[`MExtraSurf`]
//! (com_model.h), constants (bspfile.h, const.h, gl_local.h,
//! entity_types.h, mod_local.h, mathlib.h) and helpers
//! [`signbits_for_plane`]/[`plane_diff`]/[`vector_is_null`]
//! (mathlib.c/h).

/// `vec3_t` (dedup: mathlib).
pub type Vec3 = [f32; 3];

/// `BACKFACE_EPSILON` (mod_local.h).
pub const BACKFACE_EPSILON: f32 = 0.01;
/// `PLANE_X` (mathlib.h, dedup).
pub const PLANE_X: u8 = 0;
/// `PLANE_Y` (mathlib.h, dedup).
pub const PLANE_Y: u8 = 1;
/// `PLANE_Z` (mathlib.h, dedup).
pub const PLANE_Z: u8 = 2;
/// `PLANE_NONAXIAL` (mathlib.h, dedup): `type >= 3` uses full dot product.
pub const PLANE_NONAXIAL: u8 = 3;

/// `RP_MIRRORVIEW` (gl_local.h, dedup).
pub const RP_MIRRORVIEW: i32 = 1 << 0;
/// `RP_ENVVIEW` (gl_local.h, dedup).
pub const RP_ENVVIEW: i32 = 1 << 1;
/// `RP_OLDVIEWLEAF` (gl_local.h, dedup).
pub const RP_OLDVIEWLEAF: i32 = 1 << 2;
/// `RP_CLIPPLANE` (gl_local.h, dedup).
pub const RP_CLIPPLANE: i32 = 1 << 3;
/// `RP_FLIPFRONTFACE` (gl_local.h, dedup).
pub const RP_FLIPFRONTFACE: i32 = 1 << 4;
/// `RP_NONVIEWERREF` = `RP_MIRRORVIEW|RP_ENVVIEW` (gl_local.h, dedup).
pub const RP_NONVIEWERREF: i32 = RP_MIRRORVIEW | RP_ENVVIEW;

/// `EF_NOREFLECT` (const.h, dedup).
pub const EF_NOREFLECT: u32 = 1 << 24;
/// `EF_REFLECTONLY` (const.h, dedup).
pub const EF_REFLECTONLY: u32 = 1 << 25;
/// `EF_NOWATERCSG` (const.h, dedup).
pub const EF_NOWATERCSG: u32 = 1 << 26;

/// `SURF_NOCULL` (bspfile.h, dedup). `msurface_t.flags` is C `int`.
pub const SURF_NOCULL: i32 = 1 << 0;
/// `SURF_PLANEBACK` (bspfile.h, dedup).
pub const SURF_PLANEBACK: i32 = 1 << 1;
/// `SURF_WATERCSG` (bspfile.h, dedup).
pub const SURF_WATERCSG: i32 = 1 << 3;

/// `ET_PLAYER` (entity_types.h, dedup).
pub const ET_PLAYER: i32 = 1;

/// `kRenderTransTexture` (const.h enum, dedup): `kRenderNormal`=0,
/// `kRenderTransColor`=1, `kRenderTransTexture`=2, `kRenderGlow`=3,
/// `kRenderTransAlpha`=4, `kRenderTransAdd`=5, `kRenderWorldGlow`=6.
pub const K_RENDER_TRANS_TEXTURE: i32 = 2;
/// `kRenderTransAdd` (const.h enum, dedup).
pub const K_RENDER_TRANS_ADD: i32 = 5;

/// `GL_FRONT` (loader/glvars.h, dedup).
pub const GL_FRONT: u32 = 0x0404;
/// `GL_BACK` (loader/glvars.h, dedup).
pub const GL_BACK: u32 = 0x0405;

/// `RI.frustum[6]` length (gl_local.h, dedup).
pub const FRUSTUM_PLANES: usize = 6;

/// `mplane_t` (com_model.h, dedup): C fields `normal, dist, type,
/// signbits, pad[2]`; `type` renamed `plane_type` (Rust keyword).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MPlane {
    pub normal: Vec3,
    pub dist: f32,
    pub plane_type: u8,
    pub signbits: u8,
}

impl Default for MPlane {
    fn default() -> Self {
        Self {
            normal: [0.0; 3],
            dist: 0.0,
            plane_type: 0,
            signbits: 0,
        }
    }
}

impl MPlane {
    /// Plane with `signbits` computed via [`signbits_for_plane`]
    /// (as `R_SetFrustum` does in gl_rmain.c).
    pub fn new(normal: Vec3, dist: f32, plane_type: u8) -> Self {
        let signbits = signbits_for_plane(&normal);
        Self {
            normal,
            dist,
            plane_type,
            signbits,
        }
    }
    /// Plane with explicit `signbits` (C allows any byte; >7 exercises
    /// the `default:` branch of `R_CullBox`).
    pub fn with_signbits(normal: Vec3, dist: f32, plane_type: u8, signbits: u8) -> Self {
        Self {
            normal,
            dist,
            plane_type,
            signbits,
        }
    }
}

/// `SignbitsForPlane` (mathlib.c, dedup): bit `i` set iff `normal[i] < 0`.
pub fn signbits_for_plane(normal: &Vec3) -> u8 {
    let mut bits = 0u8;
    for i in 0..3 {
        if normal[i] < 0.0 {
            bits |= 1 << i;
        }
    }
    bits
}

/// `VectorIsNull` (mathlib.h, dedup): all components exactly `0.0`.
pub fn vector_is_null(v: &Vec3) -> bool {
    v[0] == 0.0 && v[1] == 0.0 && v[2] == 0.0
}

fn dot(a: &Vec3, b: &Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `PlaneDiff` (mathlib.h, dedup):
/// `((type < 3 ? point[type] : DotProduct(point, normal)) - dist)`.
pub fn plane_diff(point: &Vec3, plane: &MPlane) -> f32 {
    if plane.plane_type < 3 {
        point[plane.plane_type as usize] - plane.dist
    } else {
        dot(point, &plane.normal) - plane.dist
    }
}

/// Minimal `entity_state_t` subset used here (dedup: entity_state.h).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EntityState {
    /// `curstate.effects` (`EF_*` bits).
    pub effects: u32,
    /// `curstate.rendermode` (`kRender*`).
    pub rendermode: i32,
    /// `curstate.entityType` (`ET_*`).
    pub entity_type: i32,
}

/// Minimal `cl_entity_t` subset used here (dedup: cl_entity.h).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClEntity {
    pub curstate: EntityState,
    /// `cl_entity_t.index`.
    pub index: i32,
}

/// Minimal `msurface_t` subset used here (dedup: com_model.h).
/// `has_texinfo`/`has_texture` split the C `!texinfo ||
/// !texinfo->texture` check; `has_decals` is `pdecals != NULL`;
/// `plane: None` models a NULL `plane` pointer (see `r_cull_surface`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Msurface {
    pub plane: Option<MPlane>,
    /// `SURF_*` bits (C `int`).
    pub flags: i32,
    pub visframe: i32,
    pub has_texinfo: bool,
    pub has_texture: bool,
    pub has_decals: bool,
}

impl Default for Msurface {
    fn default() -> Self {
        Self {
            plane: None,
            flags: 0,
            visframe: 0,
            has_texinfo: false,
            has_texture: false,
            has_decals: false,
        }
    }
}

/// Minimal `mextrasurf_t` subset (dedup: com_model.h). In C this is
/// obtained by pointer arithmetic `SURF_INFO(surf, RI.currentmodel)`;
/// here the caller passes the already-resolved extra surface.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MExtraSurf {
    pub mins: Vec3,
    pub maxs: Vec3,
}

/// The C globals read by gl_cull.c, bundled (dedup: `RI` in gl_local.h,
/// `r_nocull`/`r_faceplanecull` cvars, `cl`, `tr`, `glState`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CullCtx {
    /// `RI.frustum[6]`.
    pub frustum: [MPlane; FRUSTUM_PLANES],
    /// `RI.clipFlags` (used by `R_CullModel` only).
    pub clip_flags: u32,
    /// `RI.params` (`RP_*` bits).
    pub params: i32,
    /// `r_nocull->integer != 0`.
    pub r_nocull: bool,
    /// `r_faceplanecull->integer != 0`.
    pub r_faceplanecull: bool,
    /// `RI.thirdPerson`.
    pub third_person: bool,
    /// `RI.drawOrtho`.
    pub draw_ortho: bool,
    /// `RI.currentWaveHeight`.
    pub current_wave_height: f32,
    /// `glState.faceCull` (`0`, `GL_FRONT`, `GL_BACK`, ...).
    pub face_cull: u32,
    /// `tr.modelorg`.
    pub modelorg: Vec3,
    /// `tr.framecount`.
    pub framecount: i32,
    /// `RI.currententity == clgame.entities` (pointer identity in C).
    pub current_entity_is_world: bool,
    /// `cl.refdef.viewentity`.
    pub refdef_viewentity: i32,
    /// `cl.playernum`.
    pub playernum: i32,
    /// `CL_GetLocalPlayer()->index`, `None` if there is no local player.
    pub local_player_index: Option<i32>,
}

impl Default for CullCtx {
    fn default() -> Self {
        Self {
            frustum: [MPlane::default(); FRUSTUM_PLANES],
            clip_flags: 0,
            params: 0,
            r_nocull: false,
            r_faceplanecull: false,
            third_person: false,
            draw_ortho: false,
            current_wave_height: 0.0,
            face_cull: 0,
            modelorg: [0.0; 3],
            framecount: 0,
            current_entity_is_world: false,
            refdef_viewentity: 0,
            playernum: 0,
            local_player_index: None,
        }
    }
}

/// `R_CullBox`: true iff the box is completely outside the frustum.
/// Pure core over an explicit plane slice (C: `RI.frustum[6]`, so the
/// slice has length 6 in engine use); `r_nocull` is `r_nocull->integer`.
pub fn r_cull_box(
    frustum: &[MPlane],
    r_nocull: bool,
    mins: &Vec3,
    maxs: &Vec3,
    clipflags: u32,
) -> bool {
    // client.dll may use additional passes for render custom mirrors etc
    if r_nocull {
        return false;
    }

    for (i, p) in frustum.iter().enumerate() {
        let Some(bit) = 1u32.checked_shl(i as u32) else {
            continue;
        };
        if clipflags & bit == 0 {
            continue;
        }

        match p.signbits {
            0 => {
                if p.normal[0] * maxs[0] + p.normal[1] * maxs[1] + p.normal[2] * maxs[2]
                    < p.dist
                {
                    return true;
                }
            }
            1 => {
                if p.normal[0] * mins[0] + p.normal[1] * maxs[1] + p.normal[2] * maxs[2]
                    < p.dist
                {
                    return true;
                }
            }
            2 => {
                if p.normal[0] * maxs[0] + p.normal[1] * mins[1] + p.normal[2] * maxs[2]
                    < p.dist
                {
                    return true;
                }
            }
            3 => {
                if p.normal[0] * mins[0] + p.normal[1] * mins[1] + p.normal[2] * maxs[2]
                    < p.dist
                {
                    return true;
                }
            }
            4 => {
                if p.normal[0] * maxs[0] + p.normal[1] * maxs[1] + p.normal[2] * mins[2]
                    < p.dist
                {
                    return true;
                }
            }
            5 => {
                if p.normal[0] * mins[0] + p.normal[1] * maxs[1] + p.normal[2] * mins[2]
                    < p.dist
                {
                    return true;
                }
            }
            6 => {
                if p.normal[0] * maxs[0] + p.normal[1] * mins[1] + p.normal[2] * mins[2]
                    < p.dist
                {
                    return true;
                }
            }
            7 => {
                if p.normal[0] * mins[0] + p.normal[1] * mins[1] + p.normal[2] * mins[2]
                    < p.dist
                {
                    return true;
                }
            }
            _ => return false,
        }
    }
    false
}

/// `R_CullSphere`: true iff the sphere is completely outside the frustum.
/// Pure core over an explicit plane slice; `<= -radius` as in C.
pub fn r_cull_sphere(
    frustum: &[MPlane],
    r_nocull: bool,
    centre: &Vec3,
    radius: f32,
    clipflags: u32,
) -> bool {
    // client.dll may use additional passes for render custom mirrors etc
    if r_nocull {
        return false;
    }

    for (i, p) in frustum.iter().enumerate() {
        let Some(bit) = 1u32.checked_shl(i as u32) else {
            continue;
        };
        if clipflags & bit == 0 {
            continue;
        }
        if dot(centre, &p.normal) - p.dist <= -radius {
            return true;
        }
    }
    false
}

impl CullCtx {
    /// `R_CullBox` over `RI.frustum` / `r_nocull` from this context.
    pub fn r_cull_box(&self, mins: &Vec3, maxs: &Vec3, clipflags: u32) -> bool {
        r_cull_box(&self.frustum, self.r_nocull, mins, maxs, clipflags)
    }

    /// `R_CullSphere` over `RI.frustum` / `r_nocull` from this context.
    pub fn r_cull_sphere(&self, centre: &Vec3, radius: f32, clipflags: u32) -> bool {
        r_cull_sphere(&self.frustum, self.r_nocull, centre, radius, clipflags)
    }

    /// `R_CullModel`: 1 = culled, 0 = draw. `is_viewent` is the C
    /// pointer comparison `e == &clgame.viewent` precomputed by the
    /// caller. `mins`/`maxs` are unused in C (only origin/radius reach
    /// `R_CullSphere`); kept for signature parity.
    #[allow(clippy::too_many_arguments)]
    pub fn r_cull_model(
        &self,
        e: &ClEntity,
        is_viewent: bool,
        origin: &Vec3,
        mins: &Vec3,
        maxs: &Vec3,
        radius: f32,
    ) -> i32 {
        let _ = (mins, maxs); // unused in C as well

        if is_viewent {
            if self.params & RP_NONVIEWERREF != 0 {
                return 1;
            }
            return 0;
        }

        // don't reflect this entity in mirrors
        if e.curstate.effects & EF_NOREFLECT != 0 && self.params & RP_MIRRORVIEW != 0 {
            return 1;
        }

        // draw only in mirrors
        if e.curstate.effects & EF_REFLECTONLY != 0 && self.params & RP_MIRRORVIEW == 0 {
            return 1;
        }

        // RP_LOCALCLIENT(e): local player exists, same index, ET_PLAYER
        let local_client = matches!(self.local_player_index, Some(idx) if e.index == idx)
            && e.curstate.entity_type == ET_PLAYER;
        if local_client
            && !self.third_person
            && self.refdef_viewentity == self.playernum + 1
        {
            if self.params & RP_MIRRORVIEW == 0 {
                return 1;
            }
        }

        if self.r_cull_sphere(origin, radius, self.clip_flags) {
            return 1;
        }

        0
    }

    /// `R_CullSurface`: true = cull (do not draw). `e` is
    /// `RI.currententity`; `info` is `SURF_INFO(surf, RI.currentmodel)`
    /// resolved by the caller. Check order is exactly C's:
    /// 1. null surf/texinfo/texture -> true
    /// 2. `SURF_WATERCSG` without `EF_NOWATERCSG` -> true
    /// 3. `SURF_NOCULL` -> false
    /// 4. decals + trans texture/add rendermode -> false
    /// 5. `r_nocull` -> false
    /// 6. world surface with stale `visframe` -> true
    /// 7. face-plane cull (see below)
    /// 8. `clipflags != 0 && R_CullBox(info.mins, info.maxs, clipflags)`
    ///
    /// Deviation for safety: a `None` plane skips step 7 (C would
    /// dereference `surf->plane` unconditionally there).
    pub fn r_cull_surface(
        &self,
        surf: Option<&Msurface>,
        info: &MExtraSurf,
        e: &ClEntity,
        clipflags: u32,
    ) -> bool {
        let Some(surf) = surf else {
            return true;
        };
        if !surf.has_texinfo || !surf.has_texture {
            return true;
        }

        if surf.flags & SURF_WATERCSG != 0 && e.curstate.effects & EF_NOWATERCSG == 0 {
            return true;
        }

        if surf.flags & SURF_NOCULL != 0 {
            return false;
        }

        // don't cull transparent surfaces because we should be draw decals on them
        if surf.has_decals
            && (e.curstate.rendermode == K_RENDER_TRANS_TEXTURE
                || e.curstate.rendermode == K_RENDER_TRANS_ADD)
        {
            return false;
        }

        if self.r_nocull {
            return false;
        }

        // world surfaces can be culled by vis frame too
        if self.current_entity_is_world && surf.visframe != self.framecount {
            return true;
        }

        if self.r_faceplanecull && self.face_cull != 0 {
            if self.current_wave_height == 0.0 {
                if let Some(plane) = &surf.plane {
                    if !vector_is_null(&plane.normal) {
                        let dist = if self.draw_ortho {
                            plane.normal[2]
                        } else {
                            plane_diff(&self.modelorg, plane)
                        };

                        if self.face_cull == GL_FRONT || self.params & RP_MIRRORVIEW != 0 {
                            if surf.flags & SURF_PLANEBACK != 0 {
                                if dist >= -BACKFACE_EPSILON {
                                    return true; // wrong side
                                }
                            } else if dist <= BACKFACE_EPSILON {
                                return true; // wrong side
                            }
                        } else if self.face_cull == GL_BACK {
                            if surf.flags & SURF_PLANEBACK != 0 {
                                if dist <= BACKFACE_EPSILON {
                                    return true; // wrong side
                                }
                            } else if dist >= -BACKFACE_EPSILON {
                                return true; // wrong side
                            }
                        }
                    }
                }
            }
        }

        clipflags != 0 && self.r_cull_box(&info.mins, &info.maxs, clipflags)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plane_x(dist: f32) -> MPlane {
        // normal +X, inside is x >= dist; signbits = 0
        MPlane::new([1.0, 0.0, 0.0], dist, PLANE_NONAXIAL)
    }

    fn ctx_with(frustum: [MPlane; FRUSTUM_PLANES]) -> CullCtx {
        CullCtx {
            frustum,
            ..Default::default()
        }
    }

    fn visible_surf() -> Msurface {
        Msurface {
            plane: Some(MPlane::new([0.0, 0.0, 1.0], 0.0, PLANE_NONAXIAL)),
            flags: 0,
            visframe: 0,
            has_texinfo: true,
            has_texture: true,
            has_decals: false,
        }
    }

    fn info() -> MExtraSurf {
        MExtraSurf {
            mins: [-1.0, -1.0, -1.0],
            maxs: [1.0, 1.0, 1.0],
        }
    }

    #[test]
    fn signbits_and_plane_diff() {
        assert_eq!(signbits_for_plane(&[-1.0, 2.0, -3.0]), 0b101);
        assert_eq!(signbits_for_plane(&[0.0, 0.0, 0.0]), 0);
        assert!(vector_is_null(&[0.0, 0.0, 0.0]));
        assert!(!vector_is_null(&[0.0, 1.0, 0.0]));

        let axial_x = MPlane::new([1.0, 0.0, 0.0], 2.0, PLANE_X);
        assert_eq!(plane_diff(&[5.0, 9.0, 9.0], &axial_x), 3.0);
        let axial_z = MPlane::new([0.0, 0.0, 1.0], 2.0, PLANE_Z);
        assert_eq!(plane_diff(&[9.0, 9.0, 5.0], &axial_z), 3.0);
        let nonaxial = MPlane::new([1.0, 1.0, 0.0], 2.0, PLANE_NONAXIAL);
        assert_eq!(plane_diff(&[3.0, 4.0, 9.0], &nonaxial), 5.0);
    }

    #[test]
    fn cull_box_inside_outside_straddling() {
        let f = [plane_x(0.0)];
        // inside / straddling: furthest corner (maxs.x) >= dist
        assert!(!r_cull_box(&f, false, &[-1.0, -1.0, -1.0], &[1.0, 1.0, 1.0], 1));
        assert!(!r_cull_box(&f, false, &[-5.0, -1.0, -1.0], &[1.0, 1.0, 1.0], 1));
        // exactly touching: dot == dist is NOT culled (strict <)
        assert!(!r_cull_box(&f, false, &[-5.0, -1.0, -1.0], &[0.0, 1.0, 1.0], 1));
        // completely outside
        assert!(r_cull_box(&f, false, &[-5.0, -1.0, -1.0], &[-1.0, 1.0, 1.0], 1));
        // clipflags bit clear -> plane skipped
        assert!(!r_cull_box(&f, false, &[-5.0, -1.0, -1.0], &[-1.0, 1.0, 1.0], 0));
        assert!(!r_cull_box(&f, false, &[-5.0, -1.0, -1.0], &[-1.0, 1.0, 1.0], 2));
        // r_nocull disables
        assert!(!r_cull_box(&f, true, &[-5.0, -1.0, -1.0], &[-1.0, 1.0, 1.0], 1));
    }

    #[test]
    fn cull_box_negative_normal_picks_mins() {
        // normal -X: inside is -x >= 0 i.e. x <= 0; signbits bit0 set
        let p = MPlane::new([-1.0, 0.0, 0.0], 0.0, PLANE_NONAXIAL);
        assert_eq!(p.signbits, 1);
        let f = [p];
        assert!(!r_cull_box(&f, false, &[-5.0, -1.0, -1.0], &[-1.0, 1.0, 1.0], 1));
        assert!(r_cull_box(&f, false, &[1.0, -1.0, -1.0], &[5.0, 1.0, 1.0], 1));
    }

    #[test]
    fn cull_box_unknown_signbits_aborts_false() {
        // C default: return false immediately, even though box is outside
        let p = MPlane::with_signbits([1.0, 0.0, 0.0], 0.0, PLANE_NONAXIAL, 8);
        let f = [p];
        assert!(!r_cull_box(&f, false, &[-5.0, -1.0, -1.0], &[-1.0, 1.0, 1.0], 1));
    }

    #[test]
    fn cull_box_second_plane_bit() {
        let mut f = [MPlane::default(); FRUSTUM_PLANES];
        f[0] = plane_x(-100.0); // never culls these boxes
        f[1] = plane_x(0.0); // culls entirely-negative-x box
        f[1].normal = [1.0, 0.0, 0.0];
        let mins = [-5.0, -1.0, -1.0];
        let maxs = [-1.0, 1.0, 1.0];
        assert!(!r_cull_box(&f, false, &mins, &maxs, 0b01));
        assert!(r_cull_box(&f, false, &mins, &maxs, 0b10));
        assert!(r_cull_box(&f, false, &mins, &maxs, 0b11));
    }

    #[test]
    fn cull_sphere_boundary_is_le() {
        let f = [plane_x(0.0)];
        // dot - dist = -3 <= -2 -> culled
        assert!(r_cull_sphere(&f, false, &[-3.0, 0.0, 0.0], 2.0, 1));
        // boundary: -2 <= -2 -> culled (<= semantics)
        assert!(r_cull_sphere(&f, false, &[-2.0, 0.0, 0.0], 2.0, 1));
        // overlapping plane -> visible
        assert!(!r_cull_sphere(&f, false, &[-1.0, 0.0, 0.0], 2.0, 1));
        assert!(!r_cull_sphere(&f, false, &[5.0, 0.0, 0.0], 2.0, 1));
        // disabled plane / r_nocull
        assert!(!r_cull_sphere(&f, false, &[-3.0, 0.0, 0.0], 2.0, 0));
        assert!(!r_cull_sphere(&f, true, &[-3.0, 0.0, 0.0], 2.0, 1));
    }

    #[test]
    fn cull_model_viewent_and_mirror_effects() {
        let mut frustum = [MPlane::default(); FRUSTUM_PLANES];
        frustum[0] = plane_x(0.0);
        let mut ctx = ctx_with(frustum);
        ctx.clip_flags = 1;
        let e = ClEntity::default();
        let origin = [5.0, 0.0, 0.0]; // sphere-visible
        let mins = [-1.0; 3];
        let maxs = [1.0; 3];

        // viewent: drawn in normal pass, culled in mirror/env passes.
        // Sphere is visible, so 0 here proves the early return, not sphere.
        assert_eq!(ctx.r_cull_model(&e, true, &origin, &mins, &maxs, 1.0), 0);
        ctx.params = RP_MIRRORVIEW;
        assert_eq!(ctx.r_cull_model(&e, true, &origin, &mins, &maxs, 1.0), 1);
        ctx.params = RP_ENVVIEW;
        assert_eq!(ctx.r_cull_model(&e, true, &origin, &mins, &maxs, 1.0), 1);
        ctx.params = 0;

        // EF_NOREFLECT: only in mirror view
        let e_nr = ClEntity {
            curstate: EntityState {
                effects: EF_NOREFLECT,
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(ctx.r_cull_model(&e_nr, false, &origin, &mins, &maxs, 1.0), 0);
        ctx.params = RP_MIRRORVIEW;
        assert_eq!(ctx.r_cull_model(&e_nr, false, &origin, &mins, &maxs, 1.0), 1);
        ctx.params = 0;

        // EF_REFLECTONLY: only outside mirror view
        let e_ro = ClEntity {
            curstate: EntityState {
                effects: EF_REFLECTONLY,
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(ctx.r_cull_model(&e_ro, false, &origin, &mins, &maxs, 1.0), 1);
        ctx.params = RP_MIRRORVIEW;
        assert_eq!(ctx.r_cull_model(&e_ro, false, &origin, &mins, &maxs, 1.0), 0);
        ctx.params = 0;

        // falls through to sphere test
        assert_eq!(ctx.r_cull_model(&e, false, &origin, &mins, &maxs, 1.0), 0);
        assert_eq!(
            ctx.r_cull_model(&e, false, &[-5.0, 0.0, 0.0], &mins, &maxs, 1.0),
            1
        );
        // mins/maxs ignored in C: degenerate box + visible sphere -> 0
        assert_eq!(
            ctx.r_cull_model(&e, false, &origin, &[100.0; 3], &[-100.0; 3], 1.0),
            0
        );
    }

    #[test]
    fn cull_model_local_client() {
        let mut frustum = [MPlane::default(); FRUSTUM_PLANES];
        frustum[0] = plane_x(0.0);
        let mut ctx = ctx_with(frustum);
        ctx.clip_flags = 1;
        ctx.local_player_index = Some(2);
        ctx.playernum = 1; // viewentity must be 2
        ctx.refdef_viewentity = 2;
        let origin = [5.0, 0.0, 0.0];
        let local = ClEntity {
            curstate: EntityState {
                entity_type: ET_PLAYER,
                ..Default::default()
            },
            index: 2,
        };
        // first-person local player, normal pass -> culled, sphere visible
        assert_eq!(
            ctx.r_cull_model(&local, false, &origin, &[0.0; 3], &[0.0; 3], 1.0),
            1
        );
        // mirror: falls through to sphere (visible) -> drawn
        ctx.params = RP_MIRRORVIEW;
        assert_eq!(
            ctx.r_cull_model(&local, false, &origin, &[0.0; 3], &[0.0; 3], 1.0),
            0
        );
        ctx.params = 0;
        // third person -> drawn
        ctx.third_person = true;
        assert_eq!(
            ctx.r_cull_model(&local, false, &origin, &[0.0; 3], &[0.0; 3], 1.0),
            0
        );
        ctx.third_person = false;
        // wrong viewentity / wrong index / not a player -> drawn
        ctx.refdef_viewentity = 3;
        assert_eq!(
            ctx.r_cull_model(&local, false, &origin, &[0.0; 3], &[0.0; 3], 1.0),
            0
        );
        ctx.refdef_viewentity = 2;
        let not_player = ClEntity {
            curstate: EntityState {
                entity_type: 0,
                ..Default::default()
            },
            index: 2,
        };
        assert_eq!(
            ctx.r_cull_model(&not_player, false, &origin, &[0.0; 3], &[0.0; 3], 1.0),
            0
        );
        let other = ClEntity {
            curstate: EntityState {
                entity_type: ET_PLAYER,
                ..Default::default()
            },
            index: 7,
        };
        assert_eq!(
            ctx.r_cull_model(&other, false, &origin, &[0.0; 3], &[0.0; 3], 1.0),
            0
        );
    }

    #[test]
    fn cull_surface_early_outs_in_c_order() {
        let mut frustum = [MPlane::default(); FRUSTUM_PLANES];
        frustum[0] = plane_x(0.0);
        let mut ctx = ctx_with(frustum);
        let e = ClEntity::default();
        let outside = MExtraSurf {
            mins: [-5.0, -1.0, -1.0],
            maxs: [-1.0, 1.0, 1.0],
        };
        let mut surf = visible_surf();

        assert!(ctx.r_cull_surface(None, &info(), &e, 0));
        surf.has_texinfo = false;
        assert!(ctx.r_cull_surface(Some(&surf), &info(), &e, 0));
        surf.has_texinfo = true;
        surf.has_texture = false;
        assert!(ctx.r_cull_surface(Some(&surf), &info(), &e, 0));
        surf.has_texture = true;

        // SURF_WATERCSG without EF_NOWATERCSG -> culled, checked before
        // r_nocull, so even r_nocull does not save it (C order)
        surf.flags = SURF_WATERCSG;
        assert!(ctx.r_cull_surface(Some(&surf), &info(), &e, 0));
        ctx.r_nocull = true;
        assert!(ctx.r_cull_surface(Some(&surf), &info(), &e, 0));
        ctx.r_nocull = false;
        let e_nowater = ClEntity {
            curstate: EntityState {
                effects: EF_NOWATERCSG,
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(!ctx.r_cull_surface(Some(&surf), &info(), &e_nowater, 0));
        surf.flags = 0;

        // SURF_NOCULL -> never culled, even for an outside box
        surf.flags = SURF_NOCULL;
        assert!(!ctx.r_cull_surface(Some(&surf), &outside, &e, 1));
        surf.flags = 0;

        // decals + transparent rendermodes -> not culled
        surf.has_decals = true;
        for mode in [K_RENDER_TRANS_TEXTURE, K_RENDER_TRANS_ADD] {
            let et = ClEntity {
                curstate: EntityState {
                    rendermode: mode,
                    ..Default::default()
                },
                ..Default::default()
            };
            assert!(!ctx.r_cull_surface(Some(&surf), &outside, &et, 1));
        }
        // decals + normal rendermode -> box cull applies
        assert!(ctx.r_cull_surface(Some(&surf), &outside, &e, 1));
        surf.has_decals = false;

        // r_nocull -> not culled (after the early-outs above)
        ctx.r_nocull = true;
        assert!(!ctx.r_cull_surface(Some(&surf), &outside, &e, 1));
        ctx.r_nocull = false;

        // final box test: clipflags==0 disables it entirely
        assert!(!ctx.r_cull_surface(Some(&surf), &outside, &e, 0));
        assert!(ctx.r_cull_surface(Some(&surf), &outside, &e, 1));
        assert!(!ctx.r_cull_surface(Some(&surf), &info(), &e, 1));
    }

    #[test]
    fn cull_surface_world_visframe() {
        let ctx0 = CullCtx::default();
        let mut ctx = ctx0;
        ctx.current_entity_is_world = true;
        ctx.framecount = 7;
        let e = ClEntity::default();
        let mut surf = visible_surf();
        surf.visframe = 6;
        assert!(ctx.r_cull_surface(Some(&surf), &info(), &e, 0));
        surf.visframe = 7;
        assert!(!ctx.r_cull_surface(Some(&surf), &info(), &e, 0));
        // not the world entity: visframe ignored
        ctx.current_entity_is_world = false;
        surf.visframe = 6;
        assert!(!ctx.r_cull_surface(Some(&surf), &info(), &e, 0));
    }

    #[test]
    fn cull_surface_faceplane_front_back() {
        // plane +Z through origin (type NONAXIAL): dist = modelorg.z
        let e = ClEntity::default();
        let surf = visible_surf();
        let mut ctx = CullCtx::default();
        ctx.r_faceplanecull = true;
        ctx.face_cull = GL_FRONT;

        ctx.modelorg = [0.0, 0.0, 0.0]; // dist 0 <= eps -> wrong side
        assert!(ctx.r_cull_surface(Some(&surf), &info(), &e, 0));
        ctx.modelorg = [0.0, 0.0, 1.0]; // dist 1 > eps -> kept
        assert!(!ctx.r_cull_surface(Some(&surf), &info(), &e, 0));

        // PLANEBACK flips the comparison under GL_FRONT
        let mut back = visible_surf();
        back.flags = SURF_PLANEBACK;
        ctx.modelorg = [0.0, 0.0, 0.0]; // dist 0 >= -eps -> culled
        assert!(ctx.r_cull_surface(Some(&back), &info(), &e, 0));
        ctx.modelorg = [0.0, 0.0, -1.0]; // dist -1 < -eps -> kept
        assert!(!ctx.r_cull_surface(Some(&back), &info(), &e, 0));

        // GL_BACK mirrors GL_FRONT
        ctx.face_cull = GL_BACK;
        ctx.modelorg = [0.0, 0.0, 1.0];
        assert!(ctx.r_cull_surface(Some(&surf), &info(), &e, 0));
        ctx.modelorg = [0.0, 0.0, -1.0];
        assert!(!ctx.r_cull_surface(Some(&surf), &info(), &e, 0));
        ctx.modelorg = [0.0, 0.0, 1.0];
        assert!(!ctx.r_cull_surface(Some(&back), &info(), &e, 0));

        // mirror view forces the GL_FRONT branch even for GL_BACK state
        ctx.params = RP_MIRRORVIEW;
        assert!(!ctx.r_cull_surface(Some(&surf), &info(), &e, 0));
        ctx.params = 0;

        // face_cull == 0 or r_faceplanecull off -> no face culling
        ctx.face_cull = 0;
        ctx.modelorg = [0.0, 0.0, 0.0];
        assert!(!ctx.r_cull_surface(Some(&surf), &info(), &e, 0));
        ctx.face_cull = GL_FRONT;
        ctx.r_faceplanecull = false;
        assert!(!ctx.r_cull_surface(Some(&surf), &info(), &e, 0));
        ctx.r_faceplanecull = true;

        // animated water (wave height != 0) skips face culling
        ctx.current_wave_height = 1.0;
        assert!(!ctx.r_cull_surface(Some(&surf), &info(), &e, 0));
        ctx.current_wave_height = 0.0;

        // null normal skips face culling
        let mut nulln = visible_surf();
        nulln.plane = Some(MPlane::new([0.0, 0.0, 0.0], 0.0, PLANE_NONAXIAL));
        assert!(!ctx.r_cull_surface(Some(&nulln), &info(), &e, 0));
    }

    #[test]
    fn cull_surface_faceplane_ortho_uses_normal_z() {
        // C quirk: ortho dist = plane.normal[2], modelorg ignored
        let e = ClEntity::default();
        let mut surf = visible_surf();
        surf.plane = Some(MPlane::new([0.0, 0.0, -1.0], 0.0, PLANE_NONAXIAL));
        let mut ctx = CullCtx::default();
        ctx.r_faceplanecull = true;
        ctx.face_cull = GL_FRONT;
        ctx.draw_ortho = true;
        ctx.modelorg = [0.0, 0.0, -100.0]; // non-ortho dist would be +100
        // ortho dist = -1 <= eps -> culled under GL_FRONT, not planeback
        assert!(ctx.r_cull_surface(Some(&surf), &info(), &e, 0));
        ctx.draw_ortho = false;
        assert!(!ctx.r_cull_surface(Some(&surf), &info(), &e, 0));
    }
}
