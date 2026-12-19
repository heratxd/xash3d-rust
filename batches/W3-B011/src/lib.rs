//! Порт `xash3d/engine/client/gl_local.h` (724 строки) — внутренние объявления
//! рендерера ref_gl.
//!
//! PASS 1: только типы, константы, макрос-хелперы и `extern "C"`-декларации.
//! Реализации живут в .c-файлах движка (другие батчи). Дублирующиеся в C
//! ре-декларации (R_DrawMirrors, R_Init/R_Shutdown, VID_CheckChanges,
//! GL_LoadTexture, GL_FreeImage, GL_SetRenderMode, R_ClearScene, R_CullBox)
//! в Rust сведены в одну (см. SUMMARY.md).
//!
//! Конвенции:
//! - все собственные struct — `#[repr(C)]`, поля/порядок как в C;
//! - типы из соседних заголовков — локальные зеркала в [`deps`], помечены
//!   `dedup`: при слиянии заменить каноническими типами канонических батчей
//!   (com_model/cl_entity/render_api/ref_params/protocol/dlight/crtlib/common);
//! - C-параметры `vec3_t`/`vec4_t`/`matrix4x4` (array decay) → `*const/*mut Vec*`;
//!   `cmatrix3x4`/`cmatrix4x4` (`vec4_t *const`) → `*const Vec4T`;
//! - extern-глобалы C объявлены `extern "C"`-статиками с теми же именами;
//!   cvar-указатели дополнительно собраны в [`RendererCvars`] (struct-поля,
//!   снимок — [`RendererCvars::from_externs`], unsafe).

#![allow(non_snake_case, dead_code)]

use std::os::raw::{c_char, c_float, c_int, c_uchar, c_uint, c_void};
use std::ptr;

pub mod deps {
    //! Локальные зеркала типов из соседних заголовков (dedup при слиянии).
    use super::{c_char, c_void};
    use std::ptr;

    /// `byte` (xash3d_types.h)
    pub type Byte = u8;
    /// `word` (const.h)
    pub type Word = u16;
    /// `uint`
    pub type Uint = u32;
    /// `qboolean` (C: enum {false,true} = int; в C++ — int). Значения 0/1.
    pub type Qboolean = i32;
    /// `false`
    pub const QFALSE: Qboolean = 0;
    /// `true`
    pub const QTRUE: Qboolean = 1;

    /// `vec_t`
    pub type VecT = f32;
    /// `vec3_t[3]`
    pub type Vec3T = [f32; 3];
    /// `vec4_t[4]`
    pub type Vec4T = [f32; 4];
    /// `matrix4x4[4][4]`
    pub type Matrix4x4 = [[f32; 4]; 4];
    /// `rgba_t[4]`
    pub type RgbaT = [u8; 4];

    /// GLenum (gl_export.h: `typedef uint GLenum`)
    pub type GLenum = u32;
    /// GLboolean (`typedef byte GLboolean`)
    pub type GLboolean = u8;
    /// GLint (`typedef int GLint`)
    pub type GLint = i32;
    /// GLuint (`typedef uint GLuint`)
    pub type GLuint = u32;
    /// GLfloat (`typedef float GLfloat`)
    pub type GLfloat = f32;

    /// `color24` (const.h) — полный порт, dedup.
    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Color24 {
        pub r: u8,
        pub g: u8,
        pub b: u8,
    }
    impl Color24 {
        pub const ZERO: Self = Self { r: 0, g: 0, b: 0 };
    }

    /// `mplane_t` (com_model.h) — полный порт, dedup.
    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default)]
    pub struct MplaneT {
        pub normal: Vec3T,
        pub dist: f32,
        pub r#type: u8,
        pub signbits: u8,
        pub pad: [u8; 2],
    }
    impl MplaneT {
        pub const ZERO: Self = Self {
            normal: [0.0; 3],
            dist: 0.0,
            r#type: 0,
            signbits: 0,
            pad: [0; 2],
        };
    }

    /// `dlight_t` (dlight.h) — полный порт, dedup.
    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default)]
    pub struct DlightT {
        pub origin: Vec3T,
        pub radius: f32,
        pub color: Color24,
        pub die: f32,
        pub decay: f32,
        pub minlight: f32,
        pub key: i32,
        pub dark: Qboolean,
    }
    impl DlightT {
        pub const ZERO: Self = Self {
            origin: [0.0; 3],
            radius: 0.0,
            color: Color24::ZERO,
            die: 0.0,
            decay: 0.0,
            minlight: 0.0,
            key: 0,
            dark: 0,
        };
    }

    /// Непрозрачный `struct usercmd_s *` (ref_params.h) — только указатель, dedup.
    #[repr(C)]
    #[derive(Debug)]
    pub struct UsercmdS {
        _private: [u8; 0],
    }
    /// Непрозрачный `struct movevars_s *` (ref_params.h) — только указатель, dedup.
    #[repr(C)]
    #[derive(Debug)]
    pub struct MovevarsS {
        _private: [u8; 0],
    }

    /// `ref_params_t` (ref_params.h) — полный порт, dedup.
    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default)]
    pub struct RefParamsT {
        pub vieworg: Vec3T,
        pub viewangles: Vec3T,
        pub forward: Vec3T,
        pub right: Vec3T,
        pub up: Vec3T,
        pub frametime: f32,
        pub time: f32,
        pub intermission: i32,
        pub paused: i32,
        pub spectator: i32,
        pub onground: i32,
        pub waterlevel: i32,
        pub simvel: Vec3T,
        pub simorg: Vec3T,
        pub viewheight: Vec3T,
        pub idealpitch: f32,
        pub cl_viewangles: Vec3T,
        pub health: i32,
        pub crosshairangle: Vec3T,
        pub viewsize: f32,
        pub punchangle: Vec3T,
        pub maxclients: i32,
        pub viewentity: i32,
        pub playernum: i32,
        pub max_entities: i32,
        pub demoplayback: i32,
        pub hardware: i32,
        pub smoothing: i32,
        pub cmd: *mut UsercmdS,
        pub movevars: *mut MovevarsS,
        pub viewport: [i32; 4],
        pub nextView: i32,
        pub onlyClientDraw: i32,
        pub fov_x: f32,
        pub fov_y: f32,
    }
    impl RefParamsT {
        pub const ZERO: Self = Self {
            vieworg: [0.0; 3],
            viewangles: [0.0; 3],
            forward: [0.0; 3],
            right: [0.0; 3],
            up: [0.0; 3],
            frametime: 0.0,
            time: 0.0,
            intermission: 0,
            paused: 0,
            spectator: 0,
            onground: 0,
            waterlevel: 0,
            simvel: [0.0; 3],
            simorg: [0.0; 3],
            viewheight: [0.0; 3],
            idealpitch: 0.0,
            cl_viewangles: [0.0; 3],
            health: 0,
            crosshairangle: [0.0; 3],
            viewsize: 0.0,
            punchangle: [0.0; 3],
            maxclients: 0,
            viewentity: 0,
            playernum: 0,
            max_entities: 0,
            demoplayback: 0,
            hardware: 0,
            smoothing: 0,
            cmd: ptr::null_mut(),
            movevars: ptr::null_mut(),
            viewport: [0; 4],
            nextView: 0,
            onlyClientDraw: 0,
            fov_x: 0.0,
            fov_y: 0.0,
        };
    }

    /// `imgfilter_t` (common.h) — полный порт, dedup. `flags` в C — `flFlags_t`.
    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default)]
    pub struct ImgfilterT {
        pub filter: i32,
        pub factor: f32,
        pub bias: f32,
        pub flags: i32,
        pub blendFunc: u32,
    }

    /// `convar_t` (crtlib.h) — полный порт, dedup.
    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default)]
    pub struct ConvarT {
        pub name: *const c_char,
        pub string: *mut c_char,
        pub flags: i32,
        pub value: f32,
        pub next: *mut ConvarT,
        pub integer: i32,
        pub modified: Qboolean,
        pub reset_string: *mut c_char,
        pub latched_string: *mut c_char,
        pub description: *mut c_char,
    }

    /// `texFlags_t` (render_api.h): C enum = int.
    pub type TexFlagsT = i32;
    pub const TF_NEAREST: TexFlagsT = 1 << 0;
    pub const TF_KEEP_RGBDATA: TexFlagsT = 1 << 1;
    pub const TF_NOFLIP_TGA: TexFlagsT = 1 << 2;
    pub const TF_KEEP_8BIT: TexFlagsT = 1 << 3;
    pub const TF_NOPICMIP: TexFlagsT = 1 << 4;
    pub const TF_UNCOMPRESSED: TexFlagsT = 1 << 5;
    pub const TF_CUBEMAP: TexFlagsT = 1 << 6;
    pub const TF_DEPTHMAP: TexFlagsT = 1 << 7;
    pub const TF_INTENSITY: TexFlagsT = 1 << 8;
    pub const TF_LUMINANCE: TexFlagsT = 1 << 9;
    pub const TF_SKYSIDE: TexFlagsT = 1 << 10;
    pub const TF_CLAMP: TexFlagsT = 1 << 11;
    pub const TF_NOMIPMAP: TexFlagsT = 1 << 12;
    pub const TF_HAS_LUMA: TexFlagsT = 1 << 13;
    pub const TF_MAKELUMA: TexFlagsT = 1 << 14;
    pub const TF_NORMALMAP: TexFlagsT = 1 << 15;
    pub const TF_HAS_ALPHA: TexFlagsT = 1 << 16;
    pub const TF_FORCE_COLOR: TexFlagsT = 1 << 17;
    pub const TF_TEXTURE_1D: TexFlagsT = 1 << 18;
    pub const TF_BORDER: TexFlagsT = 1 << 19;
    pub const TF_TEXTURE_3D: TexFlagsT = 1 << 20;
    pub const TF_STATIC: TexFlagsT = 1 << 21;
    pub const TF_TEXTURE_RECTANGLE: TexFlagsT = 1 << 22;
    pub const TF_ALPHA_BORDER: TexFlagsT = 1 << 23;
    pub const TF_ALPHACONTRAST: TexFlagsT = 1 << 25;
    pub const TF_FLOAT: TexFlagsT = 1 << 26;
    pub const TF_NOCOMPARE: TexFlagsT = 1 << 27;
    pub const TF_FLOATDATA: TexFlagsT = 1 << 28;

    /// `MAX_VISIBLE_PACKET` (protocol.h)
    pub const MAX_VISIBLE_PACKET: usize = 512;
    /// `MAX_DLIGHTS` (protocol.h)
    pub const MAX_DLIGHTS: usize = 32;
    /// `MAX_ELIGHTS` (protocol.h)
    pub const MAX_ELIGHTS: usize = 64;
    /// `MAX_LIGHTSTYLES` (protocol.h)
    pub const MAX_LIGHTSTYLES: usize = 256;

    /// `ET_PLAYER` (entity_types.h)
    pub const ET_PLAYER: i32 = 1;
    /// `kRenderNormal` (const.h)
    pub const K_RENDER_NORMAL: i32 = 0;
    /// `kRenderTransAlpha` (const.h)
    pub const K_RENDER_TRANS_ALPHA: i32 = 4;

    /// SDL GL-контекст в сборке `XASH_SDL` (`SDL_GLContext`); иначе `void*`.
    pub type GlContext = *mut c_void;

    macro_rules! opaque {
        ($(#[$meta:meta])* $name:ident) => {
            $(#[$meta])*
            #[repr(C)]
            #[derive(Debug)]
            pub struct $name { _private: [u8; 0] }
        };
    }
    opaque! {
        /// `cl_entity_t` (cl_entity.h) — непрозрачно, dedup.
        ClEntityT
    }
    opaque! {
        /// `model_t` (com_model.h) — непрозрачно, dedup.
        ModelT
    }
    opaque! {
        /// `msurface_t` (com_model.h) — непрозрачно, dedup.
        MsurfaceT
    }
    opaque! {
        /// `mleaf_t` (com_model.h) — непрозрачно, dedup.
        MleafT
    }
    opaque! {
        /// `mnode_t` (com_model.h) — непрозрачно, dedup.
        MnodeT
    }
    opaque! {
        /// `efrag_t` (com_model.h/cl_entity.h) — непрозрачно, dedup.
        EfragT
    }
    opaque! {
        /// `decal_t` (com_model.h) — непрозрачно, dedup.
        DecalT
    }
    opaque! {
        /// `rgbdata_t` (common.h) — непрозрачно, dedup.
        RgbdataT
    }
    opaque! {
        /// `mspriteframe_t` — непрозрачно, dedup.
        MspriteframeT
    }
    opaque! {
        /// `glpoly_t` — непрозрачно, dedup.
        GlpolyT
    }
    opaque! {
        /// `struct mip_s` — непрозрачно, dedup.
        MipS
    }
    opaque! {
        /// `struct texture_s` — непрозрачно, dedup.
        TextureS
    }
    opaque! {
        /// `struct beam_s` — непрозрачно, dedup.
        BeamS
    }
    opaque! {
        /// `struct particle_s` — непрозрачно, dedup.
        ParticleS
    }
    opaque! {
        /// `struct mstudiotex_s` — непрозрачно, dedup.
        MstudiotexS
    }
}

pub use deps::{
    Color24, ConvarT, DlightT, GLboolean, GLenum, GLint, GLfloat, GLuint, ImgfilterT, Matrix4x4,
    MplaneT, Qboolean, RefParamsT, RgbaT, TexFlagsT, Vec3T, Vec4T, Word,
};
// C-имена типов (как в заголовке) — алиасы на dedup-типы deps.
pub type byte = deps::Byte;
pub type word = deps::Word;
pub type uint = deps::Uint;
pub type qboolean = deps::Qboolean;
pub type vec3_t = deps::Vec3T;
pub type vec4_t = deps::Vec4T;
pub type matrix4x4 = deps::Matrix4x4;
pub type rgba_t = deps::RgbaT;
pub type color24 = deps::Color24;
pub type mplane_t = deps::MplaneT;
pub type dlight_t = deps::DlightT;
pub type ref_params_t = deps::RefParamsT;
pub type imgfilter_t = deps::ImgfilterT;
pub type texFlags_t = deps::TexFlagsT;
pub type convar_t = deps::ConvarT;
pub type cl_entity_t = deps::ClEntityT;
pub type model_t = deps::ModelT;
pub type msurface_t = deps::MsurfaceT;
pub type mleaf_t = deps::MleafT;
pub type mnode_t = deps::MnodeT;
pub type efrag_t = deps::EfragT;
pub type decal_t = deps::DecalT;
pub type rgbdata_t = deps::RgbdataT;
pub type mspriteframe_t = deps::MspriteframeT;
pub type glpoly_t = deps::GlpolyT;

/// `BIT(n)` (const.h)
pub const fn bit(n: u32) -> u32 {
    1 << n
}

// ---------------------------------------------------------------------------
// Константы gl_local.h
// ---------------------------------------------------------------------------

/// `BLOCK_SIZE_DEFAULT` (для обратной совместимости); сам `BLOCK_SIZE` в C —
/// макрос `world.block_size`, не константа (см. [`block_size`]).
pub const BLOCK_SIZE_DEFAULT: i32 = 128;
/// `BLOCK_SIZE_MAX`
pub const BLOCK_SIZE_MAX: i32 = 1024;

pub const MAX_TEXTURES: usize = 4096;
pub const MAX_DETAIL_TEXTURES: usize = 256;
pub const MAX_LIGHTMAPS: usize = 256;
pub const SUBDIVIDE_SIZE: usize = 64;
/// per one frame!
pub const MAX_MIRRORS: usize = 32;

pub const NUMVERTEXNORMALS: usize = 162;
/// precalculated dot products for quantized angles
pub const SHADEDOT_QUANT: usize = 16;

/// `RP_NONE`
pub const RP_NONE: i32 = 0;
/// `RP_MIRRORVIEW` — lock pvs at vieworg
pub const RP_MIRRORVIEW: i32 = bit(0) as i32;
/// `RP_ENVVIEW` — used for cubemapshot
pub const RP_ENVVIEW: i32 = bit(1) as i32;
/// `RP_OLDVIEWLEAF`
pub const RP_OLDVIEWLEAF: i32 = bit(2) as i32;
/// `RP_CLIPPLANE` — mirrors used
pub const RP_CLIPPLANE: i32 = bit(3) as i32;
/// `RP_FLIPFRONTFACE` — e.g. for mirrors drawing
pub const RP_FLIPFRONTFACE: i32 = bit(4) as i32;
/// `RP_NONVIEWERREF` = RP_MIRRORVIEW|RP_ENVVIEW
pub const RP_NONVIEWERREF: i32 = RP_MIRRORVIEW | RP_ENVVIEW;

/// `TF_SKY` = TF_SKYSIDE|TF_UNCOMPRESSED|TF_NOMIPMAP|TF_NOPICMIP
pub const TF_SKY: TexFlagsT =
    deps::TF_SKYSIDE | deps::TF_UNCOMPRESSED | deps::TF_NOMIPMAP | deps::TF_NOPICMIP;
/// `TF_FONT` = TF_UNCOMPRESSED|TF_NOPICMIP|TF_NOMIPMAP|TF_CLAMP
pub const TF_FONT: TexFlagsT =
    deps::TF_UNCOMPRESSED | deps::TF_NOPICMIP | deps::TF_NOMIPMAP | deps::TF_CLAMP;
/// `TF_IMAGE` = TF_FONT
pub const TF_IMAGE: TexFlagsT = TF_FONT;
/// `TF_DECAL` = TF_CLAMP|TF_UNCOMPRESSED
pub const TF_DECAL: TexFlagsT = deps::TF_CLAMP | deps::TF_UNCOMPRESSED;

// ---------------------------------------------------------------------------
// gltexture_t / gl_entity_t
// ---------------------------------------------------------------------------

/// `gltexture_t`
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct GltextureT {
    pub name: [c_char; 256],
    pub srcWidth: Word,
    pub srcHeight: Word,
    pub width: Word,
    pub height: Word,
    pub cacheframe: uint,
    pub target: GLuint,
    pub texnum: GLuint,
    pub format: GLint,
    pub encode: GLint,
    pub flags: TexFlagsT,
    pub fogParams: RgbaT,
    pub original: *mut deps::RgbdataT,
    pub texType: byte,
    pub size: usize,
    pub xscale: f32,
    pub yscale: f32,
    pub nextHash: *mut GltextureT,
}
pub type gltexture_t = GltextureT;
impl GltextureT {
    pub const ZERO: Self = Self {
        name: [0; 256],
        srcWidth: 0,
        srcHeight: 0,
        width: 0,
        height: 0,
        cacheframe: 0,
        target: 0,
        texnum: 0,
        format: 0,
        encode: 0,
        flags: 0,
        fogParams: [0; 4],
        original: ptr::null_mut(),
        texType: 0,
        size: 0,
        xscale: 0.0,
        yscale: 0.0,
        nextHash: ptr::null_mut(),
    };
}
impl Default for GltextureT {
    fn default() -> Self {
        Self::ZERO
    }
}

/// `gl_entity_s` (mirror entity)
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct GlEntityT {
    pub ent: *mut deps::ClEntityT,
    pub chain: *mut MextraSurfT,
}
/// `mextrasurf_t` — тип поля `chain`; в заголовках движка полный тип не нужен, dedup.
#[repr(C)]
#[derive(Debug)]
pub struct MextraSurfT {
    _private: [u8; 0],
}
pub type mextrasurf_t = MextraSurfT;
pub type gl_entity_t = GlEntityT;
impl GlEntityT {
    pub const ZERO: Self = Self {
        ent: ptr::null_mut(),
        chain: ptr::null_mut(),
    };
}

// ---------------------------------------------------------------------------
// ref_instance_t / ref_globals_t (tr) / ref_speeds_t (r_stats)
// ---------------------------------------------------------------------------

/// Анонимный `ref_instance_t` (RI)
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RefInstanceT {
    pub params: i32,
    pub drawWorld: Qboolean,
    pub thirdPerson: Qboolean,
    pub isSkyVisible: Qboolean,
    pub drawOrtho: Qboolean,
    pub refdef: RefParamsT,
    pub currententity: *mut deps::ClEntityT,
    pub currentmodel: *mut deps::ModelT,
    pub currentbeam: *mut deps::ClEntityT,
    pub viewport: [i32; 4],
    pub frustum: [MplaneT; 6],
    pub pvsorigin: Vec3T,
    pub vieworg: Vec3T,
    pub vforward: Vec3T,
    pub vright: Vec3T,
    pub vup: Vec3T,
    pub cullorigin: Vec3T,
    pub cull_vforward: Vec3T,
    pub cull_vright: Vec3T,
    pub cull_vup: Vec3T,
    pub farClip: f32,
    pub clipFlags: uint,
    pub fogCustom: Qboolean,
    pub fogEnabled: Qboolean,
    pub fogColor: Vec3T,
    pub fogDensity: f32,
    pub fogStart: f32,
    pub fogEnd: f32,
    pub cached_contents: i32,
    pub waveHeight: f32,
    pub currentWaveHeight: f32,
    pub skyMins: [[f32; 6]; 2],
    pub skyMaxs: [[f32; 6]; 2],
    pub objectMatrix: Matrix4x4,
    pub worldviewMatrix: Matrix4x4,
    pub modelviewMatrix: Matrix4x4,
    pub projectionMatrix: Matrix4x4,
    pub worldviewProjectionMatrix: Matrix4x4,
    pub lightstylevalue: [i32; deps::MAX_LIGHTSTYLES],
    pub lightcache: [f32; deps::MAX_LIGHTSTYLES],
    pub viewplanedist: f32,
    pub clipPlane: MplaneT,
}
pub type ref_instance_t = RefInstanceT;
impl RefInstanceT {
    pub const ZERO: Self = Self {
        params: 0,
        drawWorld: 0,
        thirdPerson: 0,
        isSkyVisible: 0,
        drawOrtho: 0,
        refdef: RefParamsT::ZERO,
        currententity: ptr::null_mut(),
        currentmodel: ptr::null_mut(),
        currentbeam: ptr::null_mut(),
        viewport: [0; 4],
        frustum: [MplaneT::ZERO; 6],
        pvsorigin: [0.0; 3],
        vieworg: [0.0; 3],
        vforward: [0.0; 3],
        vright: [0.0; 3],
        vup: [0.0; 3],
        cullorigin: [0.0; 3],
        cull_vforward: [0.0; 3],
        cull_vright: [0.0; 3],
        cull_vup: [0.0; 3],
        farClip: 0.0,
        clipFlags: 0,
        fogCustom: 0,
        fogEnabled: 0,
        fogColor: [0.0; 3],
        fogDensity: 0.0,
        fogStart: 0.0,
        fogEnd: 0.0,
        cached_contents: 0,
        waveHeight: 0.0,
        currentWaveHeight: 0.0,
        skyMins: [[0.0; 6]; 2],
        skyMaxs: [[0.0; 6]; 2],
        objectMatrix: [[0.0; 4]; 4],
        worldviewMatrix: [[0.0; 4]; 4],
        modelviewMatrix: [[0.0; 4]; 4],
        projectionMatrix: [[0.0; 4]; 4],
        worldviewProjectionMatrix: [[0.0; 4]; 4],
        lightstylevalue: [0; deps::MAX_LIGHTSTYLES],
        lightcache: [0.0; deps::MAX_LIGHTSTYLES],
        viewplanedist: 0.0,
        clipPlane: MplaneT::ZERO,
    };
}
impl Default for RefInstanceT {
    fn default() -> Self {
        Self::ZERO
    }
}

/// Анонимный `ref_globals_t` (tr)
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RefGlobalsT {
    pub cinTexture: i32,
    pub skyTexture: i32,
    pub whiteTexture: i32,
    pub grayTexture: i32,
    pub blackTexture: i32,
    pub acontTexture: i32,
    pub defaultTexture: i32,
    pub particleTexture: i32,
    pub oldParticleTexture: i32,
    pub particleTexture2: i32,
    pub solidskyTexture: i32,
    pub alphaskyTexture: i32,
    pub lightmapTextures: [i32; MAX_LIGHTMAPS],
    pub dlightTexture: i32,
    pub dlightTexture2: i32,
    pub attenuationTexture: i32,
    pub attenuationTexture2: i32,
    pub attenuationTexture3: i32,
    pub attenuationTexture3D: i32,
    pub attenuationStubTexture: i32,
    pub blankbumpTexture: i32,
    pub blankdeluxeTexture: i32,
    pub normalizeTexture: i32,
    pub dlightCubeTexture: i32,
    pub vsdctCubeTexture: i32,
    pub grayCubeTexture: i32,
    pub whiteCubeTexture: i32,
    pub skyboxTextures: [i32; 6],
    pub mirrorTextures: [i32; MAX_MIRRORS],
    pub num_mirrors_used: i32,
    pub skytexturenum: i32,
    pub skyboxbasenum: i32,
    pub static_entities: [*mut deps::ClEntityT; deps::MAX_VISIBLE_PACKET],
    pub mirror_entities: [GlEntityT; deps::MAX_VISIBLE_PACKET],
    pub solid_entities: [*mut deps::ClEntityT; deps::MAX_VISIBLE_PACKET],
    pub trans_entities: [*mut deps::ClEntityT; deps::MAX_VISIBLE_PACKET],
    pub child_entities: [*mut deps::ClEntityT; deps::MAX_VISIBLE_PACKET],
    pub num_static_entities: uint,
    pub num_mirror_entities: uint,
    pub num_solid_entities: uint,
    pub num_trans_entities: uint,
    pub num_child_entities: uint,
    pub modelviewIdentity: Qboolean,
    pub fResetVis: Qboolean,
    pub visframecount: i32,
    pub dlightframecount: i32,
    pub realframecount: i32,
    pub framecount: i32,
    pub modelorg: Vec3T,
    pub deluxemapTextures: [i32; MAX_LIGHTMAPS],
    pub deluxemap: *mut Color24,
}
pub type ref_globals_t = RefGlobalsT;
impl RefGlobalsT {
    pub const ZERO: Self = Self {
        cinTexture: 0,
        skyTexture: 0,
        whiteTexture: 0,
        grayTexture: 0,
        blackTexture: 0,
        acontTexture: 0,
        defaultTexture: 0,
        particleTexture: 0,
        oldParticleTexture: 0,
        particleTexture2: 0,
        solidskyTexture: 0,
        alphaskyTexture: 0,
        lightmapTextures: [0; MAX_LIGHTMAPS],
        dlightTexture: 0,
        dlightTexture2: 0,
        attenuationTexture: 0,
        attenuationTexture2: 0,
        attenuationTexture3: 0,
        attenuationTexture3D: 0,
        attenuationStubTexture: 0,
        blankbumpTexture: 0,
        blankdeluxeTexture: 0,
        normalizeTexture: 0,
        dlightCubeTexture: 0,
        vsdctCubeTexture: 0,
        grayCubeTexture: 0,
        whiteCubeTexture: 0,
        skyboxTextures: [0; 6],
        mirrorTextures: [0; MAX_MIRRORS],
        num_mirrors_used: 0,
        skytexturenum: 0,
        skyboxbasenum: 0,
        static_entities: [ptr::null_mut(); deps::MAX_VISIBLE_PACKET],
        mirror_entities: [GlEntityT::ZERO; deps::MAX_VISIBLE_PACKET],
        solid_entities: [ptr::null_mut(); deps::MAX_VISIBLE_PACKET],
        trans_entities: [ptr::null_mut(); deps::MAX_VISIBLE_PACKET],
        child_entities: [ptr::null_mut(); deps::MAX_VISIBLE_PACKET],
        num_static_entities: 0,
        num_mirror_entities: 0,
        num_solid_entities: 0,
        num_trans_entities: 0,
        num_child_entities: 0,
        modelviewIdentity: 0,
        fResetVis: 0,
        visframecount: 0,
        dlightframecount: 0,
        realframecount: 0,
        framecount: 0,
        modelorg: [0.0; 3],
        deluxemapTextures: [0; MAX_LIGHTMAPS],
        deluxemap: ptr::null_mut(),
    };
}
impl Default for RefGlobalsT {
    fn default() -> Self {
        Self::ZERO
    }
}

/// Анонимный `ref_speeds_t` (r_stats)
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RefSpeedsT {
    pub c_world_polys: uint,
    pub c_brush_polys: uint,
    pub c_studio_polys: uint,
    pub c_sprite_polys: uint,
    pub c_world_leafs: uint,
    pub c_view_beams_count: uint,
    pub c_active_tents_count: uint,
    pub c_studio_models_drawn: uint,
    pub c_sprite_models_drawn: uint,
    pub c_particle_count: uint,
    pub c_mirror_passes: uint,
    pub c_client_ents: uint,
}
pub type ref_speeds_t = RefSpeedsT;
impl RefSpeedsT {
    pub const ZERO: Self = Self {
        c_world_polys: 0,
        c_brush_polys: 0,
        c_studio_polys: 0,
        c_sprite_polys: 0,
        c_world_leafs: 0,
        c_view_beams_count: 0,
        c_active_tents_count: 0,
        c_studio_models_drawn: 0,
        c_sprite_models_drawn: 0,
        c_particle_count: 0,
        c_mirror_passes: 0,
        c_client_ents: 0,
    };
}

// ---------------------------------------------------------------------------
// GL state machine: enum расширений, enum текстурных юнитов
// ---------------------------------------------------------------------------

pub const GL_OPENGL_110: i32 = 0;
pub const GL_WGL_SWAPCONTROL: i32 = 1;
pub const GL_WGL_PROCADDRESS: i32 = 2;
pub const GL_HARDWARE_GAMMA_CONTROL: i32 = 3;
pub const GL_ARB_VERTEX_BUFFER_OBJECT_EXT: i32 = 4;
pub const GL_ENV_COMBINE_EXT: i32 = 5;
pub const GL_ARB_MULTITEXTURE: i32 = 6;
pub const GL_TEXTURECUBEMAP_EXT: i32 = 7;
pub const GL_DOT3_ARB_EXT: i32 = 8;
pub const GL_ANISOTROPY_EXT: i32 = 9;
pub const GL_TEXTURE_LODBIAS: i32 = 10;
pub const GL_OCCLUSION_QUERIES_EXT: i32 = 11;
pub const GL_TEXTURE_COMPRESSION_EXT: i32 = 12;
pub const GL_SHADER_GLSL100_EXT: i32 = 13;
pub const GL_SGIS_MIPMAPS_EXT: i32 = 14;
pub const GL_DRAW_RANGEELEMENTS_EXT: i32 = 15;
pub const GL_LOCKARRAYS_EXT: i32 = 16;
pub const GL_TEXTURE_3D_EXT: i32 = 17;
pub const GL_CLAMPTOEDGE_EXT: i32 = 18;
pub const GL_BLEND_MINMAX_EXT: i32 = 19;
pub const GL_STENCILTWOSIDE_EXT: i32 = 20;
pub const GL_BLEND_SUBTRACT_EXT: i32 = 21;
pub const GL_SHADER_OBJECTS_EXT: i32 = 22;
pub const GL_VERTEX_SHADER_EXT: i32 = 23;
pub const GL_FRAGMENT_SHADER_EXT: i32 = 24;
pub const GL_EXT_POINTPARAMETERS: i32 = 25;
pub const GL_SEPARATESTENCIL_EXT: i32 = 26;
pub const GL_ARB_TEXTURE_NPOT_EXT: i32 = 27;
pub const GL_CUSTOM_VERTEX_ARRAY_EXT: i32 = 28;
pub const GL_TEXTURE_ENV_ADD_EXT: i32 = 29;
pub const GL_CLAMP_TEXBORDER_EXT: i32 = 30;
pub const GL_ARB_TEXTURE_FLOAT_EXT: i32 = 31;
pub const GL_ARB_DEPTH_FLOAT_EXT: i32 = 32;
pub const GL_ARB_SEAMLESS_CUBEMAP: i32 = 33;
pub const GL_DEPTH_TEXTURE: i32 = 34;
pub const GL_DEBUG_OUTPUT: i32 = 35;
pub const GL_SHADOW_EXT: i32 = 36;
/// must be last
pub const GL_EXTCOUNT: usize = 37;

pub const GL_KEEP_UNIT: i32 = -1;
pub const XASH_TEXTURE0: usize = 0;
pub const XASH_TEXTURE1: usize = 1;
pub const XASH_TEXTURE2: usize = 2;
/// g-cont. 4 units should be enough
pub const XASH_TEXTURE3: usize = 3;
/// mittorn. bump+detail needs 5 for single-pass
pub const XASH_TEXTURE4: usize = 4;
/// can't access to all over units without GLSL or cg
pub const MAX_TEXTURE_UNITS: usize = 32;

/// `glconfig_t`
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct GlconfigT {
    pub renderer_string: *const c_char,
    pub vendor_string: *const c_char,
    pub version_string: *const c_char,
    pub extensions_string: *const c_char,
    pub extension: [byte; GL_EXTCOUNT],
    pub max_texture_units: i32,
    pub max_texture_coords: i32,
    pub max_teximage_units: i32,
    pub max_texture_units_cached: i32,
    pub max_2d_texture_size: GLint,
    pub max_2d_rectangle_size: GLint,
    pub max_3d_texture_size: GLint,
    pub max_cubemap_size: GLint,
    pub texRectangle: GLint,
    pub max_texture_anisotropy: GLfloat,
    pub max_texture_lodbias: GLfloat,
    pub max_vertex_uniforms: GLint,
    pub max_vertex_attribs: GLint,
    pub color_bits: i32,
    pub alpha_bits: i32,
    pub depth_bits: i32,
    pub stencil_bits: i32,
    pub msaasamples: i32,
    pub softwareGammaUpdate: Qboolean,
    pub prev_mode: i32,
    pub prev_height: i32,
    pub prev_width: i32,
}
pub type glconfig_t = GlconfigT;
impl GlconfigT {
    pub const ZERO: Self = Self {
        renderer_string: ptr::null(),
        vendor_string: ptr::null(),
        version_string: ptr::null(),
        extensions_string: ptr::null(),
        extension: [0; GL_EXTCOUNT],
        max_texture_units: 0,
        max_texture_coords: 0,
        max_teximage_units: 0,
        max_texture_units_cached: 0,
        max_2d_texture_size: 0,
        max_2d_rectangle_size: 0,
        max_3d_texture_size: 0,
        max_cubemap_size: 0,
        texRectangle: 0,
        max_texture_anisotropy: 0.0,
        max_texture_lodbias: 0.0,
        max_vertex_uniforms: 0,
        max_vertex_attribs: 0,
        color_bits: 0,
        alpha_bits: 0,
        depth_bits: 0,
        stencil_bits: 0,
        msaasamples: 0,
        softwareGammaUpdate: 0,
        prev_mode: 0,
        prev_height: 0,
        prev_width: 0,
    };
}
impl Default for GlconfigT {
    fn default() -> Self {
        Self::ZERO
    }
}

/// `glstate_t`
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct GlstateT {
    pub width: i32,
    pub height: i32,
    pub fullScreen: Qboolean,
    pub wideScreen: Qboolean,
    pub activeTMU: i32,
    pub currentTextures: [GLint; MAX_TEXTURE_UNITS],
    pub currentTextureTargets: [GLuint; MAX_TEXTURE_UNITS],
    pub texIdentityMatrix: [GLboolean; MAX_TEXTURE_UNITS],
    pub genSTEnabled: [GLint; MAX_TEXTURE_UNITS],
    pub texCoordArrayMode: [GLint; MAX_TEXTURE_UNITS],
    pub faceCull: i32,
    pub frontFace: i32,
    pub drawTrans: Qboolean,
    pub stencilEnabled: Qboolean,
    pub in2DMode: Qboolean,
}
pub type glstate_t = GlstateT;
impl GlstateT {
    pub const ZERO: Self = Self {
        width: 0,
        height: 0,
        fullScreen: 0,
        wideScreen: 0,
        activeTMU: 0,
        currentTextures: [0; MAX_TEXTURE_UNITS],
        currentTextureTargets: [0; MAX_TEXTURE_UNITS],
        texIdentityMatrix: [0; MAX_TEXTURE_UNITS],
        genSTEnabled: [0; MAX_TEXTURE_UNITS],
        texCoordArrayMode: [0; MAX_TEXTURE_UNITS],
        faceCull: 0,
        frontFace: 0,
        drawTrans: 0,
        stencilEnabled: 0,
        in2DMode: 0,
    };
}
impl Default for GlstateT {
    fn default() -> Self {
        Self::ZERO
    }
}

/// `glwstate_t` (context: SDL_GLContext при XASH_SDL, иначе void* — [`deps::GlContext`])
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct GlwstateT {
    pub context: deps::GlContext,
    pub desktopBitsPixel: i32,
    pub desktopWidth: i32,
    pub desktopHeight: i32,
    pub software: Qboolean,
    pub initialized: Qboolean,
    pub extended: Qboolean,
    pub safe: i32,
}
pub type glwstate_t = GlwstateT;
impl GlwstateT {
    pub const ZERO: Self = Self {
        context: ptr::null_mut(),
        desktopBitsPixel: 0,
        desktopWidth: 0,
        desktopHeight: 0,
        software: 0,
        initialized: 0,
        extended: 0,
        safe: 0,
    };
}
impl Default for GlwstateT {
    fn default() -> Self {
        Self::ZERO
    }
}

// ---------------------------------------------------------------------------
// Чистые макрос-хелперы (логика макросов C без доступа к глобалам)
// ---------------------------------------------------------------------------

/// `BLOCK_SIZE` = `world.block_size` (макрос, не константа).
pub const fn block_size(world_block_size: i32) -> i32 {
    world_block_size
}

/// `RP_NORMALPASS()` = `((RI.params & RP_NONVIEWERREF) == 0)`
pub const fn rp_normalpass(params: i32) -> bool {
    (params & RP_NONVIEWERREF) == 0
}

/// `R_StudioOpaque(e)`: `e->curstate.rendermode == kRenderNormal ||
/// e->curstate.rendermode == kRenderTransAlpha`
pub const fn r_studio_opaque(rendermode: i32) -> bool {
    rendermode == deps::K_RENDER_NORMAL || rendermode == deps::K_RENDER_TRANS_ALPHA
}

/// `RP_LOCALCLIENT(e)` =
/// `CL_GetLocalPlayer() && e->index == CL_GetLocalPlayer()->index &&
///  e->curstate.entityType == ET_PLAYER`.
/// Здесь локальный игрок уже разрешён в `has_local`/`local_index`.
pub const fn rp_localclient(
    has_local: bool,
    local_index: i32,
    e_index: i32,
    e_entity_type: i32,
) -> bool {
    has_local && e_index == local_index && e_entity_type == deps::ET_PLAYER
}

/// `r_numEntities` = сумма solid+trans+child+static из `tr`.
pub const fn r_num_entities(globals: &RefGlobalsT) -> uint {
    globals.num_solid_entities
        + globals.num_trans_entities
        + globals.num_child_entities
        + globals.num_static_entities
}

/// `r_numStatics` = `r_stats.c_client_ents`
pub const fn r_num_statics(stats: &RefSpeedsT) -> uint {
    stats.c_client_ents
}

/// Макрос `GL_CheckForErrors()` → `GL_CheckForErrors_(__FILE__, __LINE__)`.
#[macro_export]
macro_rules! GL_CheckForErrors {
    () => {
        unsafe {
            $crate::GL_CheckForErrors_(
                ::std::concat!(file!(), "\0").as_ptr() as *const ::std::os::raw::c_char,
                line!() as ::std::os::raw::c_int,
            )
        }
    };
}

// ---------------------------------------------------------------------------
// Renderer cvars: extern-указатели C как поля одной struct (статик-снимок)
// ---------------------------------------------------------------------------

/// Все renderer-cvar extern-указатели `gl_local.h` (64 шт.) как поля struct.
/// В C это отдельные `extern convar_t *`; здесь — снимок в момент вызова
/// [`RendererCvars::from_externs`]. Порядок полей = порядок в заголовке.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RendererCvars {
    // gl_* (28)
    pub gl_allow_software: *mut ConvarT,
    pub gl_texture_anisotropy: *mut ConvarT,
    pub gl_extensions: *mut ConvarT,
    pub gl_stencilbits: *mut ConvarT,
    pub gl_swapInterval: *mut ConvarT,
    pub gl_check_errors: *mut ConvarT,
    pub gl_round_down: *mut ConvarT,
    pub gl_texturemode: *mut ConvarT,
    pub gl_texture_lodbias: *mut ConvarT,
    pub gl_showtextures: *mut ConvarT,
    pub gl_compress_textures: *mut ConvarT,
    pub gl_luminance_textures: *mut ConvarT,
    pub gl_compensate_gamma_screenshots: *mut ConvarT,
    pub gl_keeptjunctions: *mut ConvarT,
    pub gl_detailscale: *mut ConvarT,
    pub gl_overview: *mut ConvarT,
    pub gl_wireframe: *mut ConvarT,
    pub gl_allow_static: *mut ConvarT,
    pub gl_allow_mirrors: *mut ConvarT,
    pub gl_picmip: *mut ConvarT,
    pub gl_skymip: *mut ConvarT,
    pub gl_finish: *mut ConvarT,
    pub gl_nosort: *mut ConvarT,
    pub gl_clear: *mut ConvarT,
    pub gl_test: *mut ConvarT,
    pub gl_msaa: *mut ConvarT,
    pub gl_overbright: *mut ConvarT,
    pub gl_overbright_studio: *mut ConvarT,
    // r_* (29)
    pub r_ypos: *mut ConvarT,
    pub r_xpos: *mut ConvarT,
    pub r_width: *mut ConvarT,
    pub r_height: *mut ConvarT,
    pub r_speeds: *mut ConvarT,
    pub r_fullbright: *mut ConvarT,
    pub r_norefresh: *mut ConvarT,
    pub r_lighting_extended: *mut ConvarT,
    pub r_lighting_modulate: *mut ConvarT,
    pub r_lighting_ambient: *mut ConvarT,
    pub r_detailtextures: *mut ConvarT,
    pub r_faceplanecull: *mut ConvarT,
    pub r_drawentities: *mut ConvarT,
    pub r_adjust_fov: *mut ConvarT,
    pub r_lefthand: *mut ConvarT,
    pub r_flaresize: *mut ConvarT,
    pub r_decals: *mut ConvarT,
    pub r_novis: *mut ConvarT,
    pub r_nocull: *mut ConvarT,
    pub r_lockpvs: *mut ConvarT,
    pub r_lockcull: *mut ConvarT,
    pub r_dynamic: *mut ConvarT,
    pub r_lightmap: *mut ConvarT,
    pub r_fastsky: *mut ConvarT,
    pub r_vbo: *mut ConvarT,
    pub r_vbo_dlightmode: *mut ConvarT,
    pub r_strobe: *mut ConvarT,
    pub r_bump: *mut ConvarT,
    pub r_underwater_distortion: *mut ConvarT,
    // прочее (1 + 6)
    pub mp_decals: *mut ConvarT,
    pub vid_displayfrequency: *mut ConvarT,
    pub vid_fullscreen: *mut ConvarT,
    pub vid_gamma: *mut ConvarT,
    pub vid_texgamma: *mut ConvarT,
    pub vid_mode: *mut ConvarT,
    pub vid_highdpi: *mut ConvarT,
}

impl RendererCvars {
    /// Все указатели NULL (например, до регистрации cvar движком).
    pub const ALL_NULL: Self = Self {
        gl_allow_software: ptr::null_mut(),
        gl_texture_anisotropy: ptr::null_mut(),
        gl_extensions: ptr::null_mut(),
        gl_stencilbits: ptr::null_mut(),
        gl_swapInterval: ptr::null_mut(),
        gl_check_errors: ptr::null_mut(),
        gl_round_down: ptr::null_mut(),
        gl_texturemode: ptr::null_mut(),
        gl_texture_lodbias: ptr::null_mut(),
        gl_showtextures: ptr::null_mut(),
        gl_compress_textures: ptr::null_mut(),
        gl_luminance_textures: ptr::null_mut(),
        gl_compensate_gamma_screenshots: ptr::null_mut(),
        gl_keeptjunctions: ptr::null_mut(),
        gl_detailscale: ptr::null_mut(),
        gl_overview: ptr::null_mut(),
        gl_wireframe: ptr::null_mut(),
        gl_allow_static: ptr::null_mut(),
        gl_allow_mirrors: ptr::null_mut(),
        gl_picmip: ptr::null_mut(),
        gl_skymip: ptr::null_mut(),
        gl_finish: ptr::null_mut(),
        gl_nosort: ptr::null_mut(),
        gl_clear: ptr::null_mut(),
        gl_test: ptr::null_mut(),
        gl_msaa: ptr::null_mut(),
        gl_overbright: ptr::null_mut(),
        gl_overbright_studio: ptr::null_mut(),
        r_ypos: ptr::null_mut(),
        r_xpos: ptr::null_mut(),
        r_width: ptr::null_mut(),
        r_height: ptr::null_mut(),
        r_speeds: ptr::null_mut(),
        r_fullbright: ptr::null_mut(),
        r_norefresh: ptr::null_mut(),
        r_lighting_extended: ptr::null_mut(),
        r_lighting_modulate: ptr::null_mut(),
        r_lighting_ambient: ptr::null_mut(),
        r_detailtextures: ptr::null_mut(),
        r_faceplanecull: ptr::null_mut(),
        r_drawentities: ptr::null_mut(),
        r_adjust_fov: ptr::null_mut(),
        r_lefthand: ptr::null_mut(),
        r_flaresize: ptr::null_mut(),
        r_decals: ptr::null_mut(),
        r_novis: ptr::null_mut(),
        r_nocull: ptr::null_mut(),
        r_lockpvs: ptr::null_mut(),
        r_lockcull: ptr::null_mut(),
        r_dynamic: ptr::null_mut(),
        r_lightmap: ptr::null_mut(),
        r_fastsky: ptr::null_mut(),
        r_vbo: ptr::null_mut(),
        r_vbo_dlightmode: ptr::null_mut(),
        r_strobe: ptr::null_mut(),
        r_bump: ptr::null_mut(),
        r_underwater_distortion: ptr::null_mut(),
        mp_decals: ptr::null_mut(),
        vid_displayfrequency: ptr::null_mut(),
        vid_fullscreen: ptr::null_mut(),
        vid_gamma: ptr::null_mut(),
        vid_texgamma: ptr::null_mut(),
        vid_mode: ptr::null_mut(),
        vid_highdpi: ptr::null_mut(),
    };

    /// Снимок extern-cvar указателей движка (имена символов совпадают с C).
    ///
    /// # Safety
    /// Читает 64 extern-статика; вызывающий обязан гарантировать, что
    /// символы определены (линк с объектом движка).
    pub unsafe fn from_externs() -> Self {
        Self {
            gl_allow_software: gl_allow_software,
            gl_texture_anisotropy: gl_texture_anisotropy,
            gl_extensions: gl_extensions,
            gl_stencilbits: gl_stencilbits,
            gl_swapInterval: gl_swapInterval,
            gl_check_errors: gl_check_errors,
            gl_round_down: gl_round_down,
            gl_texturemode: gl_texturemode,
            gl_texture_lodbias: gl_texture_lodbias,
            gl_showtextures: gl_showtextures,
            gl_compress_textures: gl_compress_textures,
            gl_luminance_textures: gl_luminance_textures,
            gl_compensate_gamma_screenshots: gl_compensate_gamma_screenshots,
            gl_keeptjunctions: gl_keeptjunctions,
            gl_detailscale: gl_detailscale,
            gl_overview: gl_overview,
            gl_wireframe: gl_wireframe,
            gl_allow_static: gl_allow_static,
            gl_allow_mirrors: gl_allow_mirrors,
            gl_picmip: gl_picmip,
            gl_skymip: gl_skymip,
            gl_finish: gl_finish,
            gl_nosort: gl_nosort,
            gl_clear: gl_clear,
            gl_test: gl_test,
            gl_msaa: gl_msaa,
            gl_overbright: gl_overbright,
            gl_overbright_studio: gl_overbright_studio,
            r_ypos: r_ypos,
            r_xpos: r_xpos,
            r_width: r_width,
            r_height: r_height,
            r_speeds: r_speeds,
            r_fullbright: r_fullbright,
            r_norefresh: r_norefresh,
            r_lighting_extended: r_lighting_extended,
            r_lighting_modulate: r_lighting_modulate,
            r_lighting_ambient: r_lighting_ambient,
            r_detailtextures: r_detailtextures,
            r_faceplanecull: r_faceplanecull,
            r_drawentities: r_drawentities,
            r_adjust_fov: r_adjust_fov,
            r_lefthand: r_lefthand,
            r_flaresize: r_flaresize,
            r_decals: r_decals,
            r_novis: r_novis,
            r_nocull: r_nocull,
            r_lockpvs: r_lockpvs,
            r_lockcull: r_lockcull,
            r_dynamic: r_dynamic,
            r_lightmap: r_lightmap,
            r_fastsky: r_fastsky,
            r_vbo: r_vbo,
            r_vbo_dlightmode: r_vbo_dlightmode,
            r_strobe: r_strobe,
            r_bump: r_bump,
            r_underwater_distortion: r_underwater_distortion,
            mp_decals: mp_decals,
            vid_displayfrequency: vid_displayfrequency,
            vid_fullscreen: vid_fullscreen,
            vid_gamma: vid_gamma,
            vid_texgamma: vid_texgamma,
            vid_mode: vid_mode,
            vid_highdpi: vid_highdpi,
        }
    }
}
impl Default for RendererCvars {
    fn default() -> Self {
        Self::ALL_NULL
    }
}

// ---------------------------------------------------------------------------
// extern "C": глобалы и функции ref_gl (реализации — в .c движка)
// ---------------------------------------------------------------------------

extern "C" {
    // --- глобалы (19 + 64 cvar-указателя) ---
    /// `extern byte *r_temppool`
    pub static r_temppool: *mut byte;
    /// `extern ref_speeds_t r_stats`
    pub static r_stats: RefSpeedsT;
    /// `extern ref_params_t r_lastRefdef`
    pub static r_lastRefdef: RefParamsT;
    /// `extern ref_instance_t RI`
    pub static RI: RefInstanceT;
    /// `extern ref_globals_t tr`
    pub static tr: RefGlobalsT;
    pub static gldepthmin: c_float;
    pub static gldepthmax: c_float;
    pub static r_viewleaf: *mut deps::MleafT;
    pub static r_oldviewleaf: *mut deps::MleafT;
    pub static r_viewleaf2: *mut deps::MleafT;
    pub static r_oldviewleaf2: *mut deps::MleafT;
    pub static cl_dlights: [DlightT; deps::MAX_DLIGHTS];
    pub static cl_elights: [DlightT; deps::MAX_ELIGHTS];
    pub static cl_active_beams: *mut deps::BeamS;
    pub static cl_free_beams: *mut deps::BeamS;
    pub static cl_free_trails: *mut deps::ParticleS;
    /// `extern glconfig_t glConfig`
    pub static glConfig: GlconfigT;
    /// `extern glstate_t glState`
    pub static glState: GlstateT;
    /// `extern glwstate_t glw_state`
    pub static glw_state: GlwstateT;

    // renderer cvars (extern convar_t*); снимок в RendererCvars::from_externs
    pub static gl_allow_software: *mut ConvarT;
    pub static gl_texture_anisotropy: *mut ConvarT;
    pub static gl_extensions: *mut ConvarT;
    pub static gl_stencilbits: *mut ConvarT;
    pub static gl_swapInterval: *mut ConvarT;
    pub static gl_check_errors: *mut ConvarT;
    pub static gl_round_down: *mut ConvarT;
    pub static gl_texturemode: *mut ConvarT;
    pub static gl_texture_lodbias: *mut ConvarT;
    pub static gl_showtextures: *mut ConvarT;
    pub static gl_compress_textures: *mut ConvarT;
    pub static gl_luminance_textures: *mut ConvarT;
    pub static gl_compensate_gamma_screenshots: *mut ConvarT;
    pub static gl_keeptjunctions: *mut ConvarT;
    pub static gl_detailscale: *mut ConvarT;
    pub static gl_overview: *mut ConvarT;
    pub static gl_wireframe: *mut ConvarT;
    pub static gl_allow_static: *mut ConvarT;
    pub static gl_allow_mirrors: *mut ConvarT;
    pub static gl_picmip: *mut ConvarT;
    pub static gl_skymip: *mut ConvarT;
    pub static gl_finish: *mut ConvarT;
    pub static gl_nosort: *mut ConvarT;
    pub static gl_clear: *mut ConvarT;
    pub static gl_test: *mut ConvarT;
    pub static gl_msaa: *mut ConvarT;
    pub static gl_overbright: *mut ConvarT;
    pub static gl_overbright_studio: *mut ConvarT;
    pub static r_ypos: *mut ConvarT;
    pub static r_xpos: *mut ConvarT;
    pub static r_width: *mut ConvarT;
    pub static r_height: *mut ConvarT;
    pub static r_speeds: *mut ConvarT;
    pub static r_fullbright: *mut ConvarT;
    pub static r_norefresh: *mut ConvarT;
    pub static r_lighting_extended: *mut ConvarT;
    pub static r_lighting_modulate: *mut ConvarT;
    pub static r_lighting_ambient: *mut ConvarT;
    pub static r_detailtextures: *mut ConvarT;
    pub static r_faceplanecull: *mut ConvarT;
    pub static r_drawentities: *mut ConvarT;
    pub static r_adjust_fov: *mut ConvarT;
    pub static r_lefthand: *mut ConvarT;
    pub static r_flaresize: *mut ConvarT;
    pub static r_decals: *mut ConvarT;
    pub static r_novis: *mut ConvarT;
    pub static r_nocull: *mut ConvarT;
    pub static r_lockpvs: *mut ConvarT;
    pub static r_lockcull: *mut ConvarT;
    pub static r_dynamic: *mut ConvarT;
    pub static r_lightmap: *mut ConvarT;
    pub static r_fastsky: *mut ConvarT;
    pub static r_vbo: *mut ConvarT;
    pub static r_vbo_dlightmode: *mut ConvarT;
    pub static r_strobe: *mut ConvarT;
    pub static r_bump: *mut ConvarT;
    pub static r_underwater_distortion: *mut ConvarT;
    pub static mp_decals: *mut ConvarT;
    pub static vid_displayfrequency: *mut ConvarT;
    pub static vid_fullscreen: *mut ConvarT;
    pub static vid_gamma: *mut ConvarT;
    pub static vid_texgamma: *mut ConvarT;
    pub static vid_mode: *mut ConvarT;
    pub static vid_highdpi: *mut ConvarT;

    // --- gl_backend.c ---
    pub fn GL_BackendStartFrame();
    pub fn GL_BackendEndFrame();
    pub fn GL_CleanUpTextureUnits(last: c_int);
    pub fn GL_Bind(tmu: GLint, texnum: GLenum);
    pub fn GL_MultiTexCoord2f(texture: GLenum, s: GLfloat, t: GLfloat);
    pub fn GL_SetTexCoordArrayMode(mode: GLenum);
    pub fn GL_LoadTexMatrix(m: *mut Vec4T);
    pub fn GL_LoadTexMatrixExt(glmatrix: *const c_float);
    pub fn GL_LoadMatrix(source: *mut Vec4T);
    pub fn GL_TexGen(coord: GLenum, mode: GLenum);
    pub fn GL_SelectTexture(texture: GLint);
    pub fn GL_LoadIdentityTexMatrix();
    pub fn GL_DisableAllTexGens();
    pub fn GL_SetRenderMode(mode: c_int);
    pub fn GL_FrontFace(front: GLenum);
    pub fn GL_TextureTarget(target: uint);
    pub fn GL_Cull(cull: GLenum);
    pub fn R_ShowTextures();

    // --- gl_cull.c ---
    pub fn R_CullModel(
        e: *mut deps::ClEntityT,
        origin: *const Vec3T,
        mins: *const Vec3T,
        maxs: *const Vec3T,
        radius: c_float,
    ) -> c_int;
    pub fn R_CullBox(mins: *const Vec3T, maxs: *const Vec3T, clipflags: uint) -> Qboolean;
    pub fn R_CullSphere(centre: *const Vec3T, radius: c_float, clipflags: uint) -> Qboolean;
    pub fn R_CullSurface(surf: *mut deps::MsurfaceT, clipflags: uint) -> Qboolean;

    // --- gl_decals.c ---
    pub fn DrawSurfaceDecals(fa: *mut deps::MsurfaceT);
    pub fn R_DecalSetupVerts(
        pDecal: *mut deps::DecalT,
        surf: *mut deps::MsurfaceT,
        texture: c_int,
        outCount: *mut c_int,
    ) -> *mut c_float;
    pub fn DrawSingleDecal(pDecal: *mut deps::DecalT, fa: *mut deps::MsurfaceT);
    pub fn R_EntityRemoveDecals(model: *mut deps::ModelT);
    pub fn R_ClearDecals();

    // --- gl_draw.c ---
    pub fn R_Set2DMode(enable: Qboolean);
    pub fn R_DrawTileClear(x: c_int, y: c_int, w: c_int, h: c_int);
    pub fn R_UploadStretchRaw(
        texture: c_int,
        cols: c_int,
        rows: c_int,
        width: c_int,
        height: c_int,
        data: *const byte,
    );

    // --- gl_image.c ---
    pub fn R_SetTextureParameters();
    pub fn R_GetTexture(texnum: GLenum) -> *mut GltextureT;
    pub fn GL_SetTextureType(texnum: GLenum, tex_type: GLenum);
    pub fn GL_LoadTexture(
        name: *const c_char,
        buf: *const byte,
        size: usize,
        flags: c_int,
        filter: *mut ImgfilterT,
    ) -> c_int;
    pub fn GL_LoadTextureInternal(
        name: *const c_char,
        pic: *mut deps::RgbdataT,
        flags: TexFlagsT,
        update: Qboolean,
    ) -> c_int;
    pub fn GL_ResampleTexture(
        source: *const byte,
        in_w: c_int,
        in_h: c_int,
        out_w: c_int,
        out_h: c_int,
        isNormalMap: Qboolean,
    ) -> *mut byte;
    pub fn GL_CreateTexture(
        name: *const c_char,
        width: c_int,
        height: c_int,
        buffer: *const c_void,
        flags: TexFlagsT,
    ) -> c_int;
    pub fn GL_ProcessTexture(texnum: c_int, gamma: c_float, topColor: c_int, bottomColor: c_int);
    pub fn GL_TexFilter(tex: *mut GltextureT, update: Qboolean);
    pub fn R_FreeImage(image: *mut GltextureT);
    pub fn GL_FindTexture(name: *const c_char) -> c_int;
    pub fn GL_FreeTexture(texnum: GLenum);
    pub fn GL_FreeImage(name: *const c_char);
    pub fn GL_Target(target: GLenum) -> *const c_char;
    pub fn R_TextureList_f();
    pub fn R_InitImages();
    pub fn R_ShutdownImages();

    // --- gl_mirror.c ---
    pub fn R_BeginDrawMirror(fa: *mut deps::MsurfaceT);
    pub fn R_EndDrawMirror();
    pub fn R_DrawMirrors();
    pub fn R_FindMirrors(fd: *const RefParamsT);

    // --- gl_refrag.c ---
    pub fn R_StoreEfrags(ppefrag: *mut *mut deps::EfragT, framecount: c_int);

    // --- gl_rlight.c ---
    pub fn R_PushDlights();
    pub fn R_AnimateLight();
    pub fn R_GetLightSpot(lightspot: *mut Vec3T);
    pub fn R_MarkLights(light: *mut DlightT, bit: c_int, node: *mut deps::MnodeT);
    pub fn R_LightDir(origin: *const Vec3T, lightDir: *mut Vec3T, radius: c_float);
    pub fn R_LightForPoint(
        point: *const Vec3T,
        ambientLight: *mut Color24,
        invLight: Qboolean,
        useAmbient: Qboolean,
        radius: c_float,
    );
    pub fn R_CountSurfaceDlights(surf: *mut deps::MsurfaceT) -> c_int;
    pub fn R_CountDlights() -> c_int;

    // --- gl_rmain.c ---
    pub fn R_ClearScene();
    pub fn R_LoadIdentity();
    pub fn R_RenderScene(fd: *const RefParamsT);
    pub fn R_DrawCubemapView(origin: *const Vec3T, angles: *const Vec3T, size: c_int);
    pub fn R_TranslateForEntity(e: *mut deps::ClEntityT);
    pub fn R_RotateForEntity(e: *mut deps::ClEntityT);
    pub fn R_ComputeFxBlend(e: *mut deps::ClEntityT) -> c_int;
    pub fn R_InitRenderAPI() -> Qboolean;
    pub fn R_SetupFrustum();
    pub fn R_FindViewLeaf();
    pub fn R_DrawFog();

    // --- gl_rmath.c --- (`matrix4x4` param в C затухает в `vec4_t*`)
    pub fn V_CalcFov(fov_x: *mut c_float, width: c_float, height: c_float) -> c_float;
    pub fn V_AdjustFov(
        fov_x: *mut c_float,
        fov_y: *mut c_float,
        width: c_float,
        height: c_float,
        lock_x: Qboolean,
    );
    pub fn Matrix4x4_ToArrayFloatGL(input: *const Vec4T, out: *mut c_float);
    pub fn Matrix4x4_FromArrayFloatGL(out: *mut Vec4T, input: *const c_float);
    pub fn Matrix4x4_Concat(out: *mut Vec4T, in1: *const Vec4T, in2: *const Vec4T);
    pub fn Matrix4x4_ConcatTranslate(out: *mut Vec4T, x: c_float, y: c_float, z: c_float);
    pub fn Matrix4x4_ConcatRotate(
        out: *mut Vec4T,
        angle: c_float,
        x: c_float,
        y: c_float,
        z: c_float,
    );
    pub fn Matrix4x4_ConcatScale(out: *mut Vec4T, x: c_float);
    pub fn Matrix4x4_ConcatScale3(out: *mut Vec4T, x: c_float, y: c_float, z: c_float);
    pub fn Matrix4x4_CreateTranslate(out: *mut Vec4T, x: c_float, y: c_float, z: c_float);
    pub fn Matrix4x4_CreateRotate(
        out: *mut Vec4T,
        angle: c_float,
        x: c_float,
        y: c_float,
        z: c_float,
    );
    pub fn Matrix4x4_CreateScale(out: *mut Vec4T, x: c_float);
    pub fn Matrix4x4_CreateScale3(out: *mut Vec4T, x: c_float, y: c_float, z: c_float);
    pub fn Matrix4x4_CreateProjection(
        out: *mut Vec4T,
        xMax: c_float,
        xMin: c_float,
        yMax: c_float,
        yMin: c_float,
        zNear: c_float,
        zFar: c_float,
    );
    pub fn Matrix4x4_CreateOrtho(
        m: *mut Vec4T,
        xLeft: c_float,
        xRight: c_float,
        yBottom: c_float,
        yTop: c_float,
        zNear: c_float,
        zFar: c_float,
    );
    pub fn Matrix4x4_CreateModelview(out: *mut Vec4T);

    // --- gl_rmisc.c ---
    pub fn R_ParseTexFilters(filename: *const c_char);
    pub fn R_FindTexFilter(texname: *const c_char) -> *mut ImgfilterT;

    // --- gl_rsurf.c ---
    pub fn R_MarkLeaves();
    pub fn R_DrawWorld();
    pub fn R_DrawWaterSurfaces();
    pub fn R_DrawBrushModel(e: *mut deps::ClEntityT);
    pub fn GL_SubdivideSurface(fa: *mut deps::MsurfaceT);
    pub fn GL_BuildPolygonFromSurface(model: *mut deps::ModelT, fa: *mut deps::MsurfaceT);
    pub fn GL_SetupFogColorForSurfaces();
    pub fn GL_RebuildLightmaps();
    pub fn GL_BuildLightmaps();
    pub fn GL_ResetFogColor();
    pub fn R_GenerateVBO();
    pub fn R_ClearVBO();
    pub fn R_AddDecalVBO(pdecal: *mut deps::DecalT, surf: *mut deps::MsurfaceT);

    // --- gl_sprite.c ---
    pub fn R_SpriteInit();
    pub fn Mod_LoadSpriteModel(
        model: *mut deps::ModelT,
        buffer: *mut byte,
        loaded: *mut Qboolean,
        texFlags: uint,
    );
    pub fn R_GetSpriteFrame(
        pModel: *const deps::ModelT,
        frame: c_int,
        yaw: c_float,
    ) -> *mut deps::MspriteframeT;
    pub fn R_DrawSpriteModel(e: *mut deps::ClEntityT);

    // --- gl_studio.c ---
    pub fn R_StudioInit();
    pub fn Mod_LoadStudioModel(model: *mut deps::ModelT, buffer: *const c_void, loaded: *mut Qboolean);
    pub fn Mod_StudioBigEndian(model: *mut deps::ModelT, buffer: *mut byte);
    pub fn R_StudioGetTexture(e: *mut deps::ClEntityT) -> *mut deps::MstudiotexS;
    pub fn R_DrawStudioModel(e: *mut deps::ClEntityT);

    // --- gl_warp.c ---
    pub fn R_InitSky(mt: *mut deps::MipS, buf: *mut byte, tx: *mut deps::TextureS);
    pub fn R_AddSkyBoxSurface(fa: *mut deps::MsurfaceT);
    pub fn R_ClearSkyBox();
    pub fn R_DrawSkyBox();
    pub fn EmitSkyLayers(fa: *mut deps::MsurfaceT);
    pub fn EmitSkyPolys(fa: *mut deps::MsurfaceT);
    pub fn EmitWaterPolys(polys: *mut deps::GlpolyT, noCull: Qboolean);
    pub fn R_DrawSkyChain(s: *mut deps::MsurfaceT);

    // --- gl_rstrobe.c ---
    pub fn R_Strobe_DrawDebugInfo();
    pub fn R_Strobe_Tick();
    pub fn R_Strobe_Init();

    // --- gl_vidnt.c / renderer exports ---
    pub fn GL_CheckForErrors_(filename: *const c_char, fileline: c_int);
    pub fn GL_UpdateSwapInterval();
    pub fn GL_DeleteContext() -> Qboolean;
    pub fn GL_SetExtension(r_ext: c_int, enable: c_int);
    pub fn GL_Support(r_ext: c_int) -> Qboolean;
    pub fn VID_CheckChanges();
    pub fn GL_MaxTextureUnits() -> c_int;
    pub fn R_Init() -> Qboolean;
    pub fn R_Shutdown();
    pub fn VID_ScreenShot(filename: *const c_char, shot_type: c_int) -> Qboolean;
    pub fn VID_CubemapShot(
        base: *const c_char,
        size: uint,
        vieworg: *const c_float,
        skyshot: Qboolean,
    ) -> Qboolean;
    pub fn VID_RestoreGamma();
    pub fn R_BeginFrame(clearScene: Qboolean);
    pub fn R_RenderFrame(fd: *const RefParamsT, drawWorld: Qboolean);
    pub fn R_EndFrame();
    pub fn R_GetTextureParms(w: *mut c_int, h: *mut c_int, texnum: c_int);
    pub fn R_GetSpriteParms(
        frameWidth: *mut c_int,
        frameHeight: *mut c_int,
        numFrames: *mut c_int,
        curFrame: c_int,
        pSprite: *const deps::ModelT,
    );
    pub fn R_DrawStretchRaw(
        x: c_float,
        y: c_float,
        w: c_float,
        h: c_float,
        cols: c_int,
        rows: c_int,
        data: *const byte,
        dirty: Qboolean,
    );
    pub fn R_DrawStretchPic(
        x: c_float,
        y: c_float,
        w: c_float,
        h: c_float,
        s1: c_float,
        t1: c_float,
        s2: c_float,
        t2: c_float,
        texnum: c_int,
    );
    pub fn R_SpeedsMessage(out: *mut c_char, size: usize) -> Qboolean;
    pub fn R_SetupSky(skyboxname: *const c_char);
    pub fn R_WorldToScreen(point: *const Vec3T, screen: *mut Vec3T) -> Qboolean;
    pub fn R_ScreenToWorld(screen: *const Vec3T, point: *mut Vec3T);
    pub fn R_AddEntity(pRefEntity: *mut deps::ClEntityT, entityType: c_int) -> Qboolean;
    pub fn Mod_LoadMapSprite(
        model: *mut deps::ModelT,
        buffer: *const c_void,
        size: usize,
        loaded: *mut Qboolean,
    );
    pub fn Mod_UnloadSpriteModel(model: *mut deps::ModelT);
    pub fn Mod_UnloadStudioModel(model: *mut deps::ModelT);
    pub fn Mod_UnloadBrushModel(model: *mut deps::ModelT);
    pub fn R_RunViewmodelEvents();
    pub fn R_DrawViewModel();
    pub fn R_GetSpriteTexture(m_pSpriteModel: *const deps::ModelT, frame: c_int) -> c_int;
    pub fn R_DecalShoot(
        textureIndex: c_int,
        entityIndex: c_int,
        modelIndex: c_int,
        pos: *const Vec3T,
        flags: c_int,
        saxis: *const Vec3T,
        scale: c_float,
    );
    pub fn R_RemoveEfrags(ent: *mut deps::ClEntityT);
    pub fn R_AddEfrags(ent: *mut deps::ClEntityT);
    pub fn R_DecalRemoveAll(texture: c_int);
    pub fn Mod_GetCurrentVis() -> *mut byte;
    pub fn Mod_SetOrthoBounds(mins: *mut c_float, maxs: *mut c_float);
    pub fn R_NewMap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn const_values() {
        assert_eq!(BLOCK_SIZE_DEFAULT, 128);
        assert_eq!(BLOCK_SIZE_MAX, 1024);
        assert_eq!(MAX_TEXTURES, 4096);
        assert_eq!(MAX_DETAIL_TEXTURES, 256);
        assert_eq!(MAX_LIGHTMAPS, 256);
        assert_eq!(SUBDIVIDE_SIZE, 64);
        assert_eq!(MAX_MIRRORS, 32);
        assert_eq!(NUMVERTEXNORMALS, 162);
        assert_eq!(SHADEDOT_QUANT, 16);
        assert_eq!(RP_NONE, 0);
        assert_eq!(RP_MIRRORVIEW, 1);
        assert_eq!(RP_ENVVIEW, 2);
        assert_eq!(RP_OLDVIEWLEAF, 4);
        assert_eq!(RP_CLIPPLANE, 8);
        assert_eq!(RP_FLIPFRONTFACE, 16);
        assert_eq!(RP_NONVIEWERREF, 3);
        assert_eq!(GL_EXTCOUNT, 37);
        assert_eq!(GL_OPENGL_110, 0);
        assert_eq!(GL_SHADOW_EXT, 36);
        assert_eq!(GL_KEEP_UNIT, -1);
        assert_eq!(MAX_TEXTURE_UNITS, 32);
        assert_eq!(XASH_TEXTURE4, 4);
        assert_eq!(deps::MAX_VISIBLE_PACKET, 512);
        assert_eq!(deps::MAX_DLIGHTS, 32);
        assert_eq!(deps::MAX_ELIGHTS, 64);
        assert_eq!(deps::MAX_LIGHTSTYLES, 256);
    }

    #[test]
    fn tf_combos() {
        assert_eq!(TF_SKY, deps::TF_SKYSIDE | deps::TF_UNCOMPRESSED | deps::TF_NOMIPMAP | deps::TF_NOPICMIP);
        assert_eq!(TF_FONT, deps::TF_UNCOMPRESSED | deps::TF_NOPICMIP | deps::TF_NOMIPMAP | deps::TF_CLAMP);
        assert_eq!(TF_IMAGE, TF_FONT);
        assert_eq!(TF_DECAL, deps::TF_CLAMP | deps::TF_UNCOMPRESSED);
        assert_eq!(TF_SKY & deps::TF_SKYSIDE, deps::TF_SKYSIDE);
        assert_eq!(TF_DECAL & deps::TF_CLAMP, deps::TF_CLAMP);
    }

    #[test]
    fn macro_helpers() {
        assert_eq!(block_size(256), 256);
        assert!(rp_normalpass(0));
        assert!(rp_normalpass(RP_CLIPPLANE));
        assert!(!rp_normalpass(RP_MIRRORVIEW));
        assert!(!rp_normalpass(RP_ENVVIEW));
        assert!(r_studio_opaque(deps::K_RENDER_NORMAL));
        assert!(r_studio_opaque(deps::K_RENDER_TRANS_ALPHA));
        assert!(!r_studio_opaque(1));
        assert!(rp_localclient(true, 3, 3, deps::ET_PLAYER));
        assert!(!rp_localclient(true, 3, 4, deps::ET_PLAYER));
        assert!(!rp_localclient(true, 3, 3, 0));
        assert!(!rp_localclient(false, 3, 3, deps::ET_PLAYER));
    }

    #[test]
    fn num_entities_macros() {
        let mut globals = RefGlobalsT::ZERO;
        globals.num_static_entities = 1;
        globals.num_solid_entities = 2;
        globals.num_trans_entities = 3;
        globals.num_child_entities = 4;
        assert_eq!(r_num_entities(&globals), 10);
        let mut st = RefSpeedsT::ZERO;
        st.c_client_ents = 7;
        assert_eq!(r_num_statics(&st), 7);
    }

    #[test]
    fn struct_layout_spot_checks() {
        // gltexture_t: name[256] затем srcWidth
        assert_eq!(offset_of!(GltextureT, srcWidth), 256);
        assert_eq!(offset_of!(GltextureT, cacheframe), 264);
        // ref_speeds_t: 12 x uint подряд
        assert_eq!(size_of::<RefSpeedsT>(), 12 * 4);
        assert_eq!(offset_of!(RefSpeedsT, c_client_ents), 11 * 4);
        // glconfig_t: extension[GL_EXTCOUNT] после 4 указателей
        assert_eq!(offset_of!(GlconfigT, extension), 4 * size_of::<usize>());
        assert_eq!(GlconfigT::ZERO.extension.len(), GL_EXTCOUNT);
        // glstate_t: массивы по MAX_TEXTURE_UNITS=32
        assert_eq!(GlstateT::ZERO.currentTextures.len(), MAX_TEXTURE_UNITS);
        assert_eq!(GlstateT::ZERO.currentTextureTargets.len(), 32);
        // ref_globals_t: len массивов
        assert_eq!(RefGlobalsT::ZERO.static_entities.len(), deps::MAX_VISIBLE_PACKET);
        assert_eq!(RefGlobalsT::ZERO.mirror_entities.len(), 512);
        assert_eq!(RefGlobalsT::ZERO.lightmapTextures.len(), MAX_LIGHTMAPS);
        assert_eq!(RefGlobalsT::ZERO.mirrorTextures.len(), MAX_MIRRORS);
        // ref_instance_t
        assert_eq!(RefInstanceT::ZERO.frustum.len(), 6);
        assert_eq!(RefInstanceT::ZERO.lightstylevalue.len(), deps::MAX_LIGHTSTYLES);
        assert_eq!(RefInstanceT::ZERO.lightcache.len(), 256);
        assert_eq!(RefInstanceT::ZERO.viewport.len(), 4);
        // gl_entity_t: два указателя
        assert_eq!(size_of::<GlEntityT>(), 2 * size_of::<usize>());
        assert_eq!(offset_of!(GlEntityT, chain), size_of::<usize>());
    }

    #[test]
    fn zero_inits_are_null_and_zero() {
        let g = RefGlobalsT::ZERO;
        assert!(g.static_entities.iter().all(|p| p.is_null()));
        assert!(g.mirror_entities.iter().all(|e| e.ent.is_null() && e.chain.is_null()));
        assert!(g.deluxemap.is_null());
        assert_eq!(g.num_mirrors_used, 0);
        let c = GlconfigT::ZERO;
        assert!(c.renderer_string.is_null() && c.vendor_string.is_null());
        assert!(GlwstateT::ZERO.context.is_null());
        let t = GltextureT::default();
        assert!(t.original.is_null() && t.nextHash.is_null());
        assert_eq!(t.name.len(), 256);
        let ri = RefInstanceT::ZERO;
        assert!(ri.currententity.is_null() && ri.currentmodel.is_null() && ri.currentbeam.is_null());
        assert_eq!(ri.refdef.viewport, [0; 4]);
    }

    #[test]
    fn cvars_all_null() {
        let c = RendererCvars::ALL_NULL;
        assert!(c.gl_allow_software.is_null());
        assert!(c.gl_msaa.is_null());
        assert!(c.r_vbo.is_null());
        assert!(c.r_strobe.is_null());
        assert!(c.mp_decals.is_null());
        assert!(c.vid_highdpi.is_null());
        // 64 поля * указатель
        assert_eq!(size_of::<RendererCvars>(), 64 * size_of::<*mut ConvarT>());
    }

    #[test]
    fn deps_shapes() {
        assert_eq!(size_of::<Color24>(), 3);
        assert_eq!(offset_of!(MplaneT, dist), 12);
        assert_eq!(DlightT::ZERO.key, 0);
        assert_eq!(RefParamsT::ZERO.fov_x, 0.0);
        assert_eq!(RefParamsT::ZERO.viewport.len(), 4);
    }
}
