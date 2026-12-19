// =====================================================================
// REALIZATION (imagelib.h:273-326): тела из img_main.c / img_utils.c.
// Byte-buffer (state) варианты — основная логика; C-обёртки работают
// через глобал `image` под IMAGE_LOCK и аллокатор с заголовком размера
// (аналог Mem_Alloc host.imagepool: указатели для освобождения должны
// происходить из mem_alloc/alloc_from_slice/load-ов этого крейта).
// =====================================================================
use std::sync::{Mutex, MutexGuard};

pub static IMAGE_LOCK: Mutex<()> = Mutex::new(());

pub fn img_lock() -> MutexGuard<'static, ()> {
    IMAGE_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

#[inline]
pub fn img_mut() -> &'static mut imglib_t {
    unsafe { &mut *(&raw mut image) }
}

// ---- константы из common.h (pixformat_t / ilFlags_t / imgFlags_t) ----
pub const PF_UNKNOWN: uint = 0;
pub const PF_INDEXED_24: uint = 1;
pub const PF_INDEXED_32: uint = 2;
pub const PF_RGBA_32: uint = 3;
pub const PF_BGRA_32: uint = 4;
pub const PF_RGB_24: uint = 5;
pub const PF_BGR_24: uint = 6;
pub const PF_DXT1: uint = 7;
pub const PF_DXT3: uint = 8;
pub const PF_DXT5: uint = 9;
pub const PF_TOTALCOUNT: uint = 10;

pub const IL_USE_LERPING: c_int = 1 << 0;
pub const IL_KEEP_8BIT: c_int = 1 << 1;
pub const IL_ALLOW_OVERWRITE: c_int = 1 << 2;
pub const IL_DONTFLIP_TGA: c_int = 1 << 3;
pub const IL_DDS_HARDWARE: c_int = 1 << 4;

pub const IMAGE_CUBEMAP: uint = 1 << 0;
pub const IMAGE_HAS_ALPHA: uint = 1 << 1;
pub const IMAGE_HAS_COLOR: uint = 1 << 2;
pub const IMAGE_COLORINDEX: uint = 1 << 3;
pub const IMAGE_HAS_LUMA: uint = 1 << 4;
pub const IMAGE_SKYBOX: uint = 1 << 5;
pub const IMAGE_QUAKESKY: uint = 1 << 6;
pub const IMAGE_DDS_FORMAT: uint = 1 << 7;

pub const IMAGE_FLIP_X: c_int = 1 << 16;
pub const IMAGE_FLIP_Y: c_int = 1 << 17;
pub const IMAGE_ROT_90: c_int = 1 << 18;
pub const IMAGE_ROT180: c_int = IMAGE_FLIP_X | IMAGE_FLIP_Y;
pub const IMAGE_ROT270: c_int = IMAGE_FLIP_X | IMAGE_FLIP_Y | IMAGE_ROT_90;
pub const IMAGE_ROUND: c_int = 1 << 19;
pub const IMAGE_RESAMPLE: c_int = 1 << 20;
pub const IMAGE_PALTO24: c_int = 1 << 21;
pub const IMAGE_ROUNDFILLER: c_int = 1 << 22;
pub const IMAGE_FORCE_RGBA: c_int = 1 << 23;
pub const IMAGE_MAKE_LUMA: c_int = 1 << 24;
pub const IMAGE_QUANTIZE: c_int = 1 << 25;
pub const IMAGE_LIGHTGAMMA: c_int = 1 << 26;
pub const IMAGE_REMAP: c_int = 1 << 27;

pub const DXT_ENCODE_DEFAULT: word = 0;
pub const DXT_ENCODE_COLOR_YCOCG: word = 0x1A01;
pub const DXT_ENCODE_ALPHA_1BIT: word = 0x1A02;
pub const DXT_ENCODE_ALPHA_8BIT: word = 0x1A03;
pub const DXT_ENCODE_ALPHA_SDF: word = 0x1A04;
pub const DXT_ENCODE_NORMAL_AG_ORTHO: word = 0x1A05;
pub const DXT_ENCODE_NORMAL_AG_STEREO: word = 0x1A06;
pub const DXT_ENCODE_NORMAL_AG_PARABOLOID: word = 0x1A07;
pub const DXT_ENCODE_NORMAL_AG_QUARTIC: word = 0x1A08;
pub const DXT_ENCODE_NORMAL_AG_AZIMUTHAL: word = 0x1A09;

pub const QCHAR_WIDTH: c_int = 16;
pub const STUDIO_NF_TRANSPARENT: uint = 0x0040;

/// C: `bpc_desc_t` (common.h) + `PFDesc[]` (img_main.c:84-96).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct bpc_desc_s {
    pub format: c_int,
    pub name: [byte; 16],
    pub glFormat: uint,
    pub bpp: c_int,
}
pub type bpc_desc_t = bpc_desc_s;

const fn pf_name(s: &[u8]) -> [byte; 16] {
    let mut out = [0u8; 16];
    let mut i = 0;
    while i < s.len() && i < 16 {
        out[i] = s[i];
        i += 1;
    }
    out
}

pub static PF_DESC: [bpc_desc_t; 10] = [
    bpc_desc_t { format: PF_UNKNOWN as c_int, name: pf_name(b"raw"), glFormat: 0x1908, bpp: 0 },
    bpc_desc_t { format: PF_INDEXED_24 as c_int, name: pf_name(b"pal 24"), glFormat: 0x1908, bpp: 1 },
    bpc_desc_t { format: PF_INDEXED_32 as c_int, name: pf_name(b"pal 32"), glFormat: 0x1908, bpp: 1 },
    bpc_desc_t { format: PF_RGBA_32 as c_int, name: pf_name(b"RGBA 32"), glFormat: 0x1908, bpp: 4 },
    bpc_desc_t { format: PF_BGRA_32 as c_int, name: pf_name(b"BGRA 32"), glFormat: 0x80E1, bpp: 4 },
    bpc_desc_t { format: PF_RGB_24 as c_int, name: pf_name(b"RGB 24"), glFormat: 0x1908, bpp: 3 },
    bpc_desc_t { format: PF_BGR_24 as c_int, name: pf_name(b"BGR 24"), glFormat: 0x80E0, bpp: 3 },
    bpc_desc_t { format: PF_DXT1 as c_int, name: pf_name(b"DXT 1"), glFormat: 0x83F1, bpp: 4 },
    bpc_desc_t { format: PF_DXT3 as c_int, name: pf_name(b"DXT 3"), glFormat: 0x83F2, bpp: 4 },
    bpc_desc_t { format: PF_DXT5 as c_int, name: pf_name(b"DXT 5"), glFormat: 0x83F3, bpp: 4 },
];

#[inline]
pub fn pf_bpp(r#type: uint) -> usize {
    if (r#type as usize) < PF_DESC.len() { PF_DESC[r#type as usize].bpp as usize } else { 0 }
}
#[inline]
pub fn pf_is_dxt(r#type: uint) -> bool {
    r#type == PF_DXT1 || r#type == PF_DXT3 || r#type == PF_DXT5
}

// ---- аллокатор в духе Mem_AllocPool: заголовок 16 байт с размером ----
const ALLOC_HDR: usize = 16;
const ALLOC_ALIGN: usize = 16;

pub fn mem_alloc(size: usize) -> *mut byte {
    let total = size + ALLOC_HDR;
    let layout = std::alloc::Layout::from_size_align(total, ALLOC_ALIGN).expect("alloc layout");
    let base = unsafe { std::alloc::alloc_zeroed(layout) };
    if base.is_null() { return std::ptr::null_mut(); }
    unsafe { (base as *mut u64).write(size as u64); }
    unsafe { base.add(ALLOC_HDR) }
}

pub fn mem_free(p: *mut byte) {
    if p.is_null() { return; }
    unsafe {
        let base = p.sub(ALLOC_HDR);
        let size = (base as *const u64).read() as usize;
        if let Ok(layout) = std::alloc::Layout::from_size_align(size + ALLOC_HDR, ALLOC_ALIGN) {
            std::alloc::dealloc(base, layout);
        }
    }
}

pub fn alloc_from_slice(data: &[u8]) -> *mut byte {
    let p = mem_alloc(data.len());
    if !p.is_null() && !data.is_empty() {
        unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len()); }
    }
    p
}

pub fn mem_realloc(p: *mut byte, new_size: usize) -> *mut byte {
    if p.is_null() { return mem_alloc(new_size); }
    let old_size = unsafe { (p.sub(ALLOC_HDR) as *const u64).read() as usize };
    let np = mem_alloc(new_size);
    if !np.is_null() {
        let n = old_size.min(new_size);
        unsafe { std::ptr::copy_nonoverlapping(p, np, n); }
    }
    mem_free(p);
    np
}

/// SAFETY: `p` должно указывать на `len` живых байт (или быть null при len=0).
pub unsafe fn slice_from_raw<'a>(p: *const byte, len: usize) -> &'a [u8] {
    if p.is_null() || len == 0 { &[] } else { unsafe { std::slice::from_raw_parts(p, len) } }
}
/// SAFETY: аналогично slice_from_raw, память не должна алиаситься на время жизни.
pub unsafe fn slice_mut_from_raw<'a>(p: *mut byte, len: usize) -> &'a mut [u8] {
    if p.is_null() || len == 0 { &mut [] } else { unsafe { std::slice::from_raw_parts_mut(p, len) } }
}

/// C-строка -> String (lossy); null -> пустая.
pub fn cstr_to_string(p: *const c_char) -> String {
    if p.is_null() { return String::new(); }
    let mut len = 0usize;
    unsafe {
        while *p.add(len) != 0 { len += 1; }
        String::from_utf8_lossy(std::slice::from_raw_parts(p as *const u8, len)).into_owned()
    }
}

pub fn name_contains_ci(haystack: &str, needle: &str) -> bool {
    haystack.to_ascii_lowercase().contains(&needle.to_ascii_lowercase())
}

/// Аналог FS_FileExtension: после последней точки последнего компонента пути.
pub fn file_extension(name: &str) -> &str {
    let base = name.rsplit(|c| c == '/' || c == '\\').next().unwrap_or(name);
    match base.rfind('.') {
        Some(i) => &base[i + 1..],
        None => "",
    }
}

pub fn strip_extension(name: &str) -> String {
    let base_start = name.rfind(|c| c == '/' || c == '\\').map(|i| i + 1).unwrap_or(0);
    match name[base_start..].rfind('.') {
        Some(i) => name[..base_start + i].to_string(),
        None => name.to_string(),
    }
}

pub fn le16(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}
pub fn le32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}
pub fn put_le32(out: &mut [u8], off: usize, v: u32) {
    out[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
pub fn put_le16(out: &mut [u8], off: usize, v: u16) {
    out[off..off + 2].copy_from_slice(&v.to_le_bytes());
}

// ---- палитры (img_utils.c:26-84) ----
pub static mut d_8toQ1table: [uint; 256] = [0; 256];
pub static mut d_8toHLtable: [uint; 256] = [0; 256];
pub static mut d_8to24table: [uint; 256] = [0; 256];
pub static mut q1palette_init: qboolean = qboolean::False;
pub static mut hlpalette_init: qboolean = qboolean::False;

/// C: `gl_round_down` cvar (img_utils.c:21), значение по умолчанию 0.
pub static mut gl_round_down: c_int = 0;

pub static PALETTE_Q1: [byte; 768] = [0,0,0,15,15,15,31,31,31,47,47,47,63,63,63,75,75,75,91,91,91,107,107,107,123,123,123,139,139,139,155,155,155,171,171,171,187,187,187,203,203,203,219,219,219,235,235,235,15,11,7,23,15,11,31,23,11,39,27,15,47,35,19,55,43,23,63,47,23,75,55,27,83,59,27,91,67,31,99,75,31,107,83,31,115,87,31,123,95,35,131,103,35,143,111,35,11,11,15,19,19,27,27,27,39,39,39,51,47,47,63,55,55,75,63,63,87,71,71,103,79,79,115,91,91,127,99,99,139,107,107,151,115,115,163,123,123,175,131,131,187,139,139,203,0,0,0,7,7,0,11,11,0,19,19,0,27,27,0,35,35,0,43,43,7,47,47,7,55,55,7,63,63,7,71,71,7,75,75,11,83,83,11,91,91,11,99,99,11,107,107,15,7,0,0,15,0,0,23,0,0,31,0,0,39,0,0,47,0,0,55,0,0,63,0,0,71,0,0,79,0,0,87,0,0,95,0,0,103,0,0,111,0,0,119,0,0,127,0,0,19,19,0,27,27,0,35,35,0,47,43,0,55,47,0,67,55,0,75,59,7,87,67,7,95,71,7,107,75,11,119,83,15,131,87,19,139,91,19,151,95,27,163,99,31,175,103,35,35,19,7,47,23,11,59,31,15,75,35,19,87,43,23,99,47,31,115,55,35,127,59,43,143,67,51,159,79,51,175,99,47,191,119,47,207,143,43,223,171,39,239,203,31,255,243,27,11,7,0,27,19,0,43,35,15,55,43,19,71,51,27,83,55,35,99,63,43,111,71,51,127,83,63,139,95,71,155,107,83,167,123,95,183,135,107,195,147,123,211,163,139,227,179,151,171,139,163,159,127,151,147,115,135,139,103,123,127,91,111,119,83,99,107,75,87,95,63,75,87,55,67,75,47,55,67,39,47,55,31,35,43,23,27,35,19,19,23,11,11,15,7,7,187,115,159,175,107,143,163,95,131,151,87,119,139,79,107,127,75,95,115,67,83,107,59,75,95,51,63,83,43,55,71,35,43,59,31,35,47,23,27,35,19,19,23,11,11,15,7,7,219,195,187,203,179,167,191,163,155,175,151,139,163,135,123,151,123,111,135,111,95,123,99,83,107,87,71,95,75,59,83,63,51,67,51,39,55,43,31,39,31,23,27,19,15,15,11,7,111,131,123,103,123,111,95,115,103,87,107,95,79,99,87,71,91,79,63,83,71,55,75,63,47,67,55,43,59,47,35,51,39,31,43,31,23,35,23,15,27,19,11,19,11,7,11,7,255,243,27,239,223,23,219,203,19,203,183,15,187,167,15,171,151,11,155,131,7,139,115,7,123,99,7,107,83,0,91,71,0,75,55,0,59,43,0,43,31,0,27,15,0,11,7,0,0,0,255,11,11,239,19,19,223,27,27,207,35,35,191,43,43,175,47,47,159,47,47,143,47,47,127,47,47,111,47,47,95,43,43,79,35,35,63,27,27,47,19,19,31,11,11,15,43,0,0,59,0,0,75,7,0,95,7,0,111,15,0,127,23,7,147,31,7,163,39,11,183,51,15,195,75,27,207,99,43,219,127,59,227,151,79,231,171,95,239,191,119,247,211,139,167,123,59,183,155,55,199,195,55,231,227,87,127,191,255,171,231,255,215,255,255,103,0,0,139,0,0,179,0,0,215,0,0,255,0,0,255,243,147,255,247,199,255,255,255,159,91,83];

pub const fn palette_hl() -> [byte; 768] {
    let mut p = PALETTE_Q1;
    // единственное отличие HL от Q1 в C: entry 244 [127,191,255] -> [0,255,0]
    p[244 * 3] = 0;
    p[244 * 3 + 1] = 255;
    p[244 * 3 + 2] = 0;
    p
}
pub static PALETTE_HL: [byte; 768] = palette_hl();

/// Порт `Image_SetPalette` (img_utils.c:289-348) на срезы.
pub fn set_palette_bytes(pal: &[u8], rendermode: c_int, d_table: &mut [uint; 256]) {
    let mut rgba = [0u8; 4];
    match rendermode {
        LUMP_DECAL => {
            for i in 0..256 {
                rgba[0] = pal[765]; rgba[1] = pal[766]; rgba[2] = pal[767]; rgba[3] = i as u8;
                d_table[i] = u32::from_le_bytes(rgba);
            }
        }
        LUMP_TRANSPARENT => {
            for i in 0..256 {
                rgba[0] = pal[i * 3]; rgba[1] = pal[i * 3 + 1]; rgba[2] = pal[i * 3 + 2];
                rgba[3] = if pal[i] == 255 { pal[i] } else { 0xFF };
                d_table[i] = u32::from_le_bytes(rgba);
            }
        }
        LUMP_QFONT | LUMP_NORMAL => {
            for i in 0..256 {
                rgba[0] = pal[i * 3]; rgba[1] = pal[i * 3 + 1]; rgba[2] = pal[i * 3 + 2]; rgba[3] = 0xFF;
                d_table[i] = u32::from_le_bytes(rgba);
            }
        }
        LUMP_EXTENDED => {
            for i in 0..256 {
                rgba[0] = pal[i * 4]; rgba[1] = pal[i * 4 + 1]; rgba[2] = pal[i * 4 + 2]; rgba[3] = pal[i * 4 + 3];
                d_table[i] = u32::from_le_bytes(rgba);
            }
        }
        _ => {}
    }
}

pub fn check_flag_state(st: &imglib_t, bit: c_int) -> qboolean {
    qboolean::from((st.force_flags & bit) != 0 || (st.cmd_flags & bit) != 0)
}

pub fn nearest_pow(value: c_int, round_down: bool) -> c_int {
    let mut n: c_int = 1;
    if value <= 0 { return 1; }
    while n < value { n <<= 1; }
    if round_down && n > value { n >>= 1; }
    n
}

pub fn image_reset_state(st: &mut imglib_t) {
    st.width = 0; st.height = 0; st.depth = 0;
    st.source_width = 0; st.source_height = 0;
    st.num_sides = 0; st.flags = 0;
    st.source_type = 0; st.num_mips = 0;
    st.r#type = PF_UNKNOWN;
    st.fogParams = [0; 4];
    st.encode = 0;
    st.palette = std::ptr::null_mut();
    st.cubemap = std::ptr::null_mut();
    st.rgba = std::ptr::null_mut();
    st.ptr = 0;
    st.size = 0;
}

pub fn image_pack_state(st: &mut imglib_t) -> *mut rgbdata_t {
    st.force_flags = 0;
    if !st.cubemap.is_null() && st.num_sides != 6 {
        // как в C ImagePack: inconsistent cubemap pack -> NULL (Mem_Free(pack) там был no-op утечкой пустого)
        return std::ptr::null_mut();
    }
    let pack = Box::into_raw(Box::new(rgbdata_t::default()));
    let p = unsafe { &mut *pack };
    if !st.cubemap.is_null() {
        st.flags |= IMAGE_CUBEMAP;
        p.buffer = st.cubemap;
        p.width = st.source_width as word;
        p.height = st.source_height as word;
        p.r#type = st.source_type;
        p.size = st.size * st.num_sides as usize;
    } else {
        p.buffer = st.rgba;
        p.width = st.width;
        p.height = st.height;
        p.depth = st.depth;
        p.r#type = st.r#type;
        p.size = st.size;
    }
    p.fogParams = st.fogParams;
    p.flags = st.flags;
    p.numMips = st.num_mips;
    p.palette = st.palette;
    p.encode = st.encode;
    pack
}

pub fn valid_size_state(st: &imglib_t) -> bool {
    !(st.width as c_int > IMAGE_MAXWIDTH || st.height as c_int > IMAGE_MAXHEIGHT || st.width == 0 || st.height == 0)
}
pub fn lump_valid_size_state(st: &imglib_t) -> bool {
    !(st.width as c_int > LUMP_MAXWIDTH || st.height as c_int > LUMP_MAXHEIGHT || st.width == 0 || st.height == 0)
}

pub fn compare_palette_bytes(pal: &[u8]) -> c_int {
    if pal.len() < 768 { return PAL_INVALID; }
    if pal[..768] == PALETTE_Q1 { PAL_QUAKE1 }
    else if pal[..768] == PALETTE_HL { PAL_HALFLIFE }
    else { PAL_CUSTOM }
}

pub fn get_palette_q1_state(st: &mut imglib_t) {
    st.d_rendermode = LUMP_NORMAL;
    unsafe {
        if q1palette_init == qboolean::False {
            let tbl = &mut *(&raw mut d_8toQ1table);
            set_palette_bytes(&PALETTE_Q1, LUMP_NORMAL, tbl);
            tbl[255] = 0;
            q1palette_init = qboolean::True;
        }
        st.d_currentpal = &raw mut d_8toQ1table as *mut uint;
    }
}

pub fn get_palette_hl_state(st: &mut imglib_t) {
    st.d_rendermode = LUMP_NORMAL;
    unsafe {
        if hlpalette_init == qboolean::False {
            let tbl = &mut *(&raw mut d_8toHLtable);
            set_palette_bytes(&PALETTE_HL, LUMP_NORMAL, tbl);
            tbl[255] = 0;
            hlpalette_init = qboolean::True;
        }
        st.d_currentpal = &raw mut d_8toHLtable as *mut uint;
    }
}

pub fn get_palette_bmp_state(st: &mut imglib_t, pal: Option<&[u8]>) {
    st.d_rendermode = LUMP_EXTENDED;
    if let Some(p) = pal {
        if p.len() >= 1024 {
            unsafe {
                set_palette_bytes(p, LUMP_EXTENDED, &mut *(&raw mut d_8to24table));
                st.d_currentpal = &raw mut d_8to24table as *mut uint;
            }
        }
    }
}

pub fn get_palette_lmp_state(st: &mut imglib_t, pal: Option<&[u8]>, rendermode: c_int) {
    st.d_rendermode = rendermode;
    match pal {
        Some(p) if p.len() >= 768 => {
            unsafe {
                let tbl = &mut *(&raw mut d_8to24table);
                set_palette_bytes(p, rendermode, tbl);
                if rendermode != LUMP_DECAL { tbl[255] &= 0x00FF_FFFF; }
                st.d_currentpal = &raw mut d_8to24table as *mut uint;
            }
        }
        _ if rendermode == LUMP_QFONT => {
            unsafe {
                let tbl = &mut *(&raw mut d_8to24table);
                set_palette_bytes(&PALETTE_Q1, LUMP_NORMAL, tbl);
                tbl[0] = 0;
                st.d_currentpal = &raw mut d_8to24table as *mut uint;
            }
        }
        _ => get_palette_hl_state(st),
    }
}

pub fn copy_palette32_state(st: &mut imglib_t) {
    if !st.palette.is_null() { return; }
    if st.d_currentpal.is_null() { return; }
    st.palette = mem_alloc(1024);
    if !st.palette.is_null() {
        unsafe {
            let src = std::slice::from_raw_parts(st.d_currentpal as *const u8, 1024);
            std::ptr::copy_nonoverlapping(src.as_ptr(), st.palette, 1024);
        }
    }
}

/// Тела в C нет (только объявление): по аналогии с CopyPalette32bit —
/// 768 байт RGB из текущего 32-битного d_currentpal.
pub fn copy_palette24_state(st: &mut imglib_t) {
    if !st.palette.is_null() || st.d_currentpal.is_null() { return; }
    st.palette = mem_alloc(768);
    if st.palette.is_null() { return; }
    unsafe {
        let src = std::slice::from_raw_parts(st.d_currentpal as *const u8, 1024);
        let dst = slice_mut_from_raw(st.palette, 768);
        for i in 0..256 {
            dst[i * 3] = src[i * 4];
            dst[i * 3 + 1] = src[i * 4 + 1];
            dst[i * 3 + 2] = src[i * 4 + 2];
        }
    }
}

pub fn convert_pal_to24_state(st: &mut imglib_t, pic: &mut rgbdata_t) {
    let _ = st;
    if pic.palette.is_null() { return; }
    if pic.r#type == PF_INDEXED_24 { return; }
    let old = pic.palette;
    let pal32 = unsafe { slice_from_raw(old, 1024) };
    let mut converted = vec![0u8; 768];
    for i in 0..256 {
        converted[i * 3] = pal32[i * 4];
        converted[i * 3 + 1] = pal32[i * 4 + 1];
        converted[i * 3 + 2] = pal32[i * 4 + 2];
    }
    pic.palette = alloc_from_slice(&converted);
    mem_free(old);
    pic.r#type = PF_INDEXED_24;
}

/// Порт Image_PaletteHueReplace (img_utils.c:448-520) на срез.
pub fn palette_hue_replace_bytes(pal: &mut [u8], new_hue: c_int, start: c_int, end: c_int) {
    let hue = new_hue as f32 * (360.0f32 / 255.0f32);
    let max_i = (pal.len() / 3) as c_int;
    let e = end.min(max_i - 1);
    let mut i = start.max(0);
    while i <= e {
        let idx = (i * 3) as usize;
        let (r0, g0, b0) = (pal[idx] as f32, pal[idx + 1] as f32, pal[idx + 2] as f32);
        let maxcol = r0.max(g0).max(b0) / 255.0f32;
        let mincol0 = r0.min(g0).min(b0) / 255.0f32;
        if maxcol == 0.0 { i += 1; continue; }
        let val = maxcol;
        let sat = (maxcol - mincol0) / maxcol;
        let mincol = val * (1.0f32 - sat);
        let (mut r, mut g, mut b) = (r0, g0, b0);
        if hue <= 120.0 {
            b = mincol;
            if hue < 60.0 { r = val; g = mincol + hue * (val - mincol) / (120.0 - hue); }
            else { g = val; r = mincol + (120.0 - hue) * (val - mincol) / hue; }
        } else if hue <= 240.0 {
            r = mincol;
            if hue < 180.0 { g = val; b = mincol + (hue - 120.0) * (val - mincol) / (240.0 - hue); }
            else { b = val; g = mincol + (240.0 - hue) * (val - mincol) / (hue - 120.0); }
        } else {
            g = mincol;
            if hue < 300.0 { b = val; r = mincol + (hue - 240.0) * (val - mincol) / (360.0 - hue); }
            else { r = val; b = mincol + (360.0 - hue) * (val - mincol) / (hue - 240.0); }
        }
        pal[idx] = (r * 255.0) as u8;
        pal[idx + 1] = (g * 255.0) as u8;
        pal[idx + 2] = (b * 255.0) as u8;
        i += 1;
    }
}

pub fn copy_parms_state(st: &mut imglib_t, src: &rgbdata_t) {
    image_reset_state(st);
    st.width = src.width;
    st.height = src.height;
    st.r#type = src.r#type;
    st.flags = src.flags;
    st.size = src.size;
    st.palette = src.palette;
    st.fogParams = src.fogParams;
    st.depth = src.depth;
    st.num_mips = src.numMips;
    st.encode = src.encode;
}

/// Порт Image_Copy8bitRGBA (img_utils.c:543-620) на срезы.
pub fn copy_8bit_rgba_bytes(st: &mut imglib_t, inp: &mut [u8], out: &mut [u8], pixels: c_int) -> qboolean {
    if st.d_currentpal.is_null() { return qboolean::False; }
    if pixels < 0 || inp.len() < pixels as usize || out.len() < pixels as usize * 4 { return qboolean::False; }
    let n = pixels as usize;
    // base image with luma — clear luma pixels (мутация входа как в C)
    if (st.flags & IMAGE_HAS_LUMA) != 0 {
        let lim = (st.width as usize * st.height as usize).min(n);
        let fin = &mut inp[..lim];
        for v in fin.iter_mut() { if *v >= 224 { *v = 0; } }
    }
    let pal = unsafe { std::slice::from_raw_parts(st.d_currentpal as *const u8, 1024) };
    for i in 0..256 {
        if pal[i * 4] != pal[i * 4 + 1] || pal[i * 4 + 1] != pal[i * 4 + 2] {
            st.flags |= IMAGE_HAS_COLOR;
            break;
        }
    }
    for i in 0..n {
        let c = inp[i] as usize;
        out[i * 4..i * 4 + 4].copy_from_slice(&pal[c * 4..c * 4 + 4]);
    }
    st.r#type = PF_RGBA_32;
    qboolean::True
}

// ---- Resample (img_utils.c:622-1069): nolerp — дословно, lerp — двухстадийный эквивалент C ----
pub fn resample_bytes(indata: &[u8], in_w: c_int, in_h: c_int, out_w: c_int, out_h: c_int, r#type: uint, quality: bool) -> Option<Vec<u8>> {
    if in_w <= 0 || in_h <= 0 || out_w <= 0 || out_h <= 0 { return None; }
    let bpp = pf_bpp(r#type);
    if bpp == 0 { return None; }
    let (iw, ih, ow, oh) = (in_w as usize, in_h as usize, out_w as usize, out_h as usize);
    if indata.len() < iw * ih * bpp { return None; }
    let mut out = vec![0u8; ow * oh * bpp];
    if !quality || bpp == 1 {
        // Image_Resample8Nolerp / *Nolerp: fracstep с frac=fracstep>>1
        let fracstep: u32 = (iw * 0x10000 / ow) as u32;
        for y in 0..oh {
            let sy = (y * ih / oh).min(ih - 1);
            let mut frac: u32 = fracstep >> 1;
            for x in 0..ow {
                let sx = ((frac >> 16) as usize).min(iw - 1);
                let si = (sy * iw + sx) * bpp;
                let di = (y * ow + x) * bpp;
                out[di..di + bpp].copy_from_slice(&indata[si..si + bpp]);
                frac = frac.wrapping_add(fracstep);
            }
        }
        return Some(out);
    }
    // Lerp: сначала горизонтальная интерполяция каждой входной строки с усечением в byte
    // (как Image_Resample{24,32}LerpLine), затем вертикальная между строками yi/yi+1.
    let mut rows = vec![0u8; ih * ow * bpp];
    let fstep_x: i64 = (iw as i64) * 65536 / ow as i64;
    for y in 0..ih {
        for x in 0..ow {
            let f = fstep_x * x as i64;
            let xi = (f >> 16) as usize;
            let di = (y * ow + x) * bpp;
            if xi < iw.saturating_sub(1) {
                let lerp = (f & 0xFFFF) as i32;
                let si = (y * iw + xi) * bpp;
                for c in 0..bpp {
                    let a = indata[si + c] as i32;
                    let b = indata[si + bpp + c] as i32;
                    rows[di + c] = (((b - a) * lerp) >> 16).wrapping_add(a) as u8;
                }
            } else {
                let sx = xi.min(iw - 1);
                rows[di..di + bpp].copy_from_slice(&indata[(y * iw + sx) * bpp..(y * iw + sx) * bpp + bpp]);
            }
        }
    }
    let fstep_y: i64 = (ih as i64) * 65536 / oh as i64;
    for y in 0..oh {
        let f = fstep_y * y as i64;
        let yi = ((f >> 16) as usize).min(ih - 1);
        let lerp = (f & 0xFFFF) as i32;
        for x in 0..ow {
            let di = (y * ow + x) * bpp;
            if yi < ih - 1 {
                let s1 = (yi * ow + x) * bpp;
                let s2 = ((yi + 1) * ow + x) * bpp;
                for c in 0..bpp {
                    let a = rows[s1 + c] as i32;
                    let b = rows[s2 + c] as i32;
                    out[di + c] = (((b - a) * lerp) >> 16).wrapping_add(a) as u8;
                }
            } else {
                let s1 = (yi * ow + x) * bpp;
                out[di..di + bpp].copy_from_slice(&rows[s1..s1 + bpp]);
            }
        }
    }
    Some(out)
}

/// Порт Image_FlipInternal (img_utils.c:1133-1198) на срезы; возвращает (буфер, new_w, new_h).
pub fn flip_bytes(inp: &[u8], width: word, height: word, r#type: uint, flags: c_int) -> Option<(Vec<u8>, word, word)> {
    let bpp = pf_bpp(r#type);
    if bpp == 0 || ![PF_INDEXED_24, PF_INDEXED_32, PF_RGB_24, PF_BGR_24, PF_RGBA_32, PF_BGRA_32].contains(&r#type) {
        return None;
    }
    let (w, h) = (width as usize, height as usize);
    if inp.len() < w * h * bpp { return None; }
    let flip_x = (flags & IMAGE_FLIP_X) != 0;
    let flip_y = (flags & IMAGE_FLIP_Y) != 0;
    let flip_i = (flags & IMAGE_ROT_90) != 0;
    let mut out = vec![0u8; w * h * bpp];
    let mut dst = 0usize;
    if flip_i {
        for x in 0..w {
            let sx = if flip_x { w - 1 - x } else { x };
            for y in 0..h {
                let sy = if flip_y { h - 1 - y } else { y };
                let si = (sy * w + sx) * bpp;
                out[dst..dst + bpp].copy_from_slice(&inp[si..si + bpp]);
                dst += bpp;
            }
        }
        Some((out, height, width))
    } else {
        for y in 0..h {
            let sy = if flip_y { h - 1 - y } else { y };
            for x in 0..w {
                let sx = if flip_x { w - 1 - x } else { x };
                let si = (sy * w + sx) * bpp;
                out[dst..dst + bpp].copy_from_slice(&inp[si..si + bpp]);
                dst += bpp;
            }
        }
        Some((out, width, height))
    }
}

/// Порт Image_AddIndexedImageToPack (img_utils.c:1248-1270); Host_IsDedicated здесь false (клиент).
pub fn add_indexed_bytes(st: &mut imglib_t, inp: &[u8], width: c_int, height: c_int) -> qboolean {
    if width < 0 || height < 0 { return qboolean::False; }
    let mipsize = width as usize * height as usize;
    if inp.len() < mipsize { return qboolean::False; }
    let mut expand_to_rgba = true;
    if check_flag_state(st, IL_KEEP_8BIT) == qboolean::True {
        expand_to_rgba = false;
    } else if (st.flags & (IMAGE_HAS_LUMA | IMAGE_QUAKESKY)) != 0 {
        expand_to_rgba = false;
    }
    st.size = mipsize;
    if expand_to_rgba { st.size *= 4; } else { copy_palette32_state(st); }
    let buf = mem_alloc(st.size);
    if buf.is_null() { return qboolean::False; }
    st.rgba = buf;
    if !expand_to_rgba {
        unsafe { std::ptr::copy_nonoverlapping(inp.as_ptr(), st.rgba, st.size); }
        qboolean::True
    } else {
        let mut owned: Vec<u8>;
        let inp_mut: &mut [u8] = if (st.flags & IMAGE_HAS_LUMA) != 0 {
            owned = inp[..mipsize].to_vec();
            &mut owned
        } else {
            // luma-мутация не нужна; копия ради &mut-интерфейса copy_8bit_rgba_bytes
            owned = inp[..mipsize].to_vec();
            &mut owned
        };
        let out = unsafe { slice_mut_from_raw(st.rgba, st.size) };
        let r = copy_8bit_rgba_bytes(st, inp_mut, out, mipsize as c_int);
        // C копирует в image.rgba из входного буфера; вход вызывающего при luma уже очищен там.
        r
    }
}

// ===================== C-обёртки img_utils / img_main =====================

/// C: `void Image_RoundDimensions( int *scaled_width, int *scaled_height );`
pub fn Image_RoundDimensions(scaled_width: *mut c_int, scaled_height: *mut c_int) {
    if scaled_width.is_null() || scaled_height.is_null() { return; }
    let down = unsafe { gl_round_down != 0 };
    unsafe {
        *scaled_width = nearest_pow(*scaled_width, down);
        *scaled_height = nearest_pow(*scaled_height, down);
    }
}

/// C: `byte *Image_ResampleInternal( ... )` (img_utils.c:1030-1069).
pub fn Image_ResampleInternal(indata: *const c_void, in_w: c_int, in_h: c_int, out_w: c_int, out_h: c_int, intype: c_int, done: *mut qboolean) -> *mut byte {
    let _g = img_lock();
    let st = img_mut();
    let same = in_w == out_w && in_h == out_h;
    if same {
        if !done.is_null() { unsafe { *done = qboolean::False; } }
        return indata as *mut byte;
    }
    let bpp = pf_bpp(intype as uint);
    if bpp == 0 || indata.is_null() || in_w <= 0 || in_h <= 0 || out_w <= 0 || out_h <= 0 {
        if !done.is_null() { unsafe { *done = qboolean::False; } }
        return indata as *mut byte;
    }
    let quality = check_flag_state(st, IL_USE_LERPING) == qboolean::True;
    let in_len = in_w as usize * in_h as usize * bpp;
    let slice = unsafe { slice_from_raw(indata as *const byte, in_len) };
    match resample_bytes(slice, in_w, in_h, out_w, out_h, intype as uint, quality) {
        Some(v) => {
            let old = st.tempbuffer;
            st.tempbuffer = alloc_from_slice(&v);
            if !old.is_null() { mem_free(old); }
            if !done.is_null() { unsafe { *done = qboolean::True; } }
            st.tempbuffer
        }
        None => {
            if !done.is_null() { unsafe { *done = qboolean::False; } }
            indata as *mut byte
        }
    }
}

/// C: `byte *Image_FlipInternal( ... )` (img_utils.c:1133-1198).
pub fn Image_FlipInternal(inp: *const byte, srcwidth: *mut word, srcheight: *mut word, r#type: c_int, flags: c_int) -> *mut byte {
    let _g = img_lock();
    if inp.is_null() || srcwidth.is_null() || srcheight.is_null() { return inp as *mut byte; }
    if (flags & (IMAGE_FLIP_X | IMAGE_FLIP_Y | IMAGE_ROT_90)) == 0 { return inp as *mut byte; }
    let (w, h) = unsafe { (*srcwidth, *srcheight) };
    let bpp = pf_bpp(r#type as uint);
    if bpp == 0 { return inp as *mut byte; }
    let len = w as usize * h as usize * bpp;
    let slice = unsafe { slice_from_raw(inp, len) };
    match flip_bytes(slice, w, h, r#type as uint, flags) {
        Some((v, nw, nh)) => {
            let st = img_mut();
            let old = st.tempbuffer;
            st.tempbuffer = alloc_from_slice(&v);
            if !old.is_null() { mem_free(old); }
            unsafe { *srcwidth = nw; *srcheight = nh; }
            st.tempbuffer
        }
        None => inp as *mut byte,
    }
}

/// C: `void Image_PaletteHueReplace( byte *palSrc, int newHue, int start, int end );`
/// SAFETY: palSrc должен указывать на 768 байт палитры (контекст вызова в C).
pub fn Image_PaletteHueReplace(palSrc: *mut byte, newHue: c_int, start: c_int, end: c_int) {
    if palSrc.is_null() { return; }
    let _g = img_lock();
    let pal = unsafe { slice_mut_from_raw(palSrc, 768) };
    palette_hue_replace_bytes(pal, newHue, start, end);
}

/// C: `qboolean Image_Copy8bitRGBA( const byte *in, byte *out, int pixels );`
pub fn Image_Copy8bitRGBA(inp: *const byte, outp: *mut byte, pixels: c_int) -> qboolean {
    let _g = img_lock();
    if inp.is_null() || outp.is_null() || pixels < 0 { return qboolean::False; }
    let st = img_mut();
    let in_len = pixels as usize;
    let inp_mut = unsafe { slice_mut_from_raw(inp as *mut byte, in_len) };
    let out_slice = unsafe { slice_mut_from_raw(outp, in_len * 4) };
    copy_8bit_rgba_bytes(st, inp_mut, out_slice, pixels)
}

/// C: `qboolean Image_AddIndexedImageToPack( const byte *in, int width, int height );`
pub fn Image_AddIndexedImageToPack(inp: *const byte, width: c_int, height: c_int) -> qboolean {
    let _g = img_lock();
    if inp.is_null() || width < 0 || height < 0 { return qboolean::False; }
    let st = img_mut();
    let need = width as usize * height as usize;
    let slice = unsafe { slice_from_raw(inp, need) };
    add_indexed_bytes(st, slice, width, height)
}

/// C: `qboolean Image_AddRGBAImageToPack( uint imageSize, const void* data );`
/// Тела в C не найдено (только объявление): по аналогии с AddIndexed —
/// size/alloc/memcpy в image.rgba; type ставится PF_RGBA_32, если не задан.
pub fn Image_AddRGBAImageToPack(imageSize: uint, data: *const c_void) -> qboolean {
    let _g = img_lock();
    if data.is_null() { return qboolean::False; }
    let st = img_mut();
    st.size = imageSize as usize;
    let buf = mem_alloc(st.size);
    if buf.is_null() { return qboolean::False; }
    st.rgba = buf;
    unsafe { std::ptr::copy_nonoverlapping(data as *const byte, st.rgba, st.size); }
    if st.r#type == PF_UNKNOWN { st.r#type = PF_RGBA_32; }
    qboolean::True
}

/// C: `void Image_ConvertPalTo24bit( rgbdata_t *pic );`
pub fn Image_ConvertPalTo24bit(pic: *mut rgbdata_t) {
    let _g = img_lock();
    if pic.is_null() { return; }
    let st = img_mut();
    let p = unsafe { &mut *pic };
    convert_pal_to24_state(st, p);
}

/// C: `void Image_GetPaletteLMP( const byte *pal, int rendermode );`
pub fn Image_GetPaletteLMP(pal: *const byte, rendermode: c_int) {
    let _g = img_lock();
    let st = img_mut();
    let slice = if pal.is_null() { None } else { Some(unsafe { slice_from_raw(pal, 1024) }) };
    let sliced = slice.map(|s| &s[..s.len().min(1024.max(768))]);
    get_palette_lmp_state(st, sliced, rendermode);
}

/// C: `void Image_GetPaletteBMP( const byte *pal );`
pub fn Image_GetPaletteBMP(pal: *const byte) {
    let _g = img_lock();
    let st = img_mut();
    let slice = if pal.is_null() { None } else { Some(unsafe { slice_from_raw(pal, 1024) }) };
    get_palette_bmp_state(st, slice);
}

/// C: `int Image_ComparePalette( const byte *pal );`
pub fn Image_ComparePalette(pal: *const byte) -> c_int {
    if pal.is_null() { return PAL_INVALID; }
    let _g = img_lock();
    let slice = unsafe { slice_from_raw(pal, 768) };
    compare_palette_bytes(slice)
}

/// C: `void Image_FreeImage( rgbdata_t *pack );` — тело FS_FreeImage (img_main.c:466-475).
pub fn Image_FreeImage(pack: *mut rgbdata_t) {
    if pack.is_null() { return; }
    let _g = img_lock();
    unsafe {
        let p = &mut *pack;
        if !p.buffer.is_null() { mem_free(p.buffer); p.buffer = std::ptr::null_mut(); }
        if !p.palette.is_null() { mem_free(p.palette); p.palette = std::ptr::null_mut(); }
        let _ = Box::from_raw(pack);
    }
}

/// C: `void Image_CopyPalette24bit( void );` (тела в C нет — см. copy_palette24_state)
pub fn Image_CopyPalette24bit() {
    let _g = img_lock();
    let st = img_mut();
    copy_palette24_state(st);
}

/// C: `void Image_CopyPalette32bit( void );`
pub fn Image_CopyPalette32bit() {
    let _g = img_lock();
    let st = img_mut();
    copy_palette32_state(st);
}

/// C: `void Image_SetPixelFormat( void );` — тела в C нет; `image.bpp = PFDesc[image.type].bpp`
/// (поле bpp в imagelib.h: «PFDesc[type].bpp»).
pub fn Image_SetPixelFormat() {
    let _g = img_lock();
    let st = img_mut();
    st.bpp = PF_DESC.get(st.r#type as usize).map(|d| d.bpp).unwrap_or(0);
}

/// C: `void Image_GetPaletteQ1( void );`
pub fn Image_GetPaletteQ1() {
    let _g = img_lock();
    get_palette_q1_state(img_mut());
}

/// C: `void Image_GetPaletteHL( void );`
pub fn Image_GetPaletteHL() {
    let _g = img_lock();
    get_palette_hl_state(img_mut());
}

/// C: `void Image_Reset( void );` (img_main.c:98-119)
pub fn Image_Reset() {
    let _g = img_lock();
    image_reset_state(img_mut());
}

/// C: `rgbdata_t *ImagePack( void );` (img_main.c:121-167)
pub fn ImagePack() -> *mut rgbdata_t {
    let _g = img_lock();
    image_pack_state(img_mut())
}

/// C: `byte *Image_Copy( size_t size );` (img_utils.c:195-203): копия tempbuffer.
pub fn Image_Copy(size: usize) -> *mut byte {
    let _g = img_lock();
    let st = img_mut();
    let out = mem_alloc(size);
    if !out.is_null() && !st.tempbuffer.is_null() && size > 0 {
        unsafe { std::ptr::copy_nonoverlapping(st.tempbuffer, out, size); }
    }
    out
}

/// C: `void Image_CopyParms( rgbdata_t *src );` (img_utils.c:522-534)
pub fn Image_CopyParms(src: *mut rgbdata_t) {
    let _g = img_lock();
    if src.is_null() { return; }
    let st = img_mut();
    let s = unsafe { &*src }.clone();
    copy_parms_state(st, &s);
}

/// C: `qboolean Image_ValidSize( const char *name );`
pub fn Image_ValidSize(_name: *const c_char) -> qboolean {
    let _g = img_lock();
    qboolean::from(valid_size_state(img_mut()))
}

/// C: `qboolean Image_LumpValidSize( const char *name );`
pub fn Image_LumpValidSize(_name: *const c_char) -> qboolean {
    let _g = img_lock();
    qboolean::from(lump_valid_size_state(img_mut()))
}

/// C: `qboolean Image_CheckFlag( int bit );` (img_utils.c:210-219)
pub fn Image_CheckFlag(bit: c_int) -> qboolean {
    let _g = img_lock();
    check_flag_state(img_mut(), bit)
}
