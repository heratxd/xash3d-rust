//! Port of `xash3d/engine/client/cl_remap.c` — per-entity studio-model
//! texture remapping (top/bottom colour player skins).
//!
//! Faithful logic kept in Rust:
//! * the slot table (`clgame.remap_info[]`): entity number is the slot,
//!   the view entity uses the extra slot at index `maxEntities`;
//! * [`cmp_studio_textures`] — texture-list equality that skips
//!   colormap entries (which legitimately get new indexes);
//! * [`alloc_remap_info`] / [`update_remap_info`] / [`free_remap_info`] /
//!   [`clear_all_remaps`] state transitions, including freeing the old
//!   info on model-type change or on a model with no textures, and
//!   keeping it when the studio header is missing;
//! * [`create_raw_texture_from_pixels`] — raw `mstudiotexture_t` +
//!   pixels + palette blob, with the top range
//!   `[anim_min, anim_max]` and the bottom range
//!   `[anim_max + 1, anim_total]` hue-replaced via
//!   [`palette_hue_replace`] (a line-for-line port of
//!   `Image_PaletteHueReplace` from `img_utils.c`);
//! * [`duplicate_texture`] / [`update_texture`] naming:
//!   `#<entity>_<name-without-#>` for duplicates and
//!   `#<model-base>/<texture-base>.mdl` for updates.
//!
//! Engine dependencies (GL texture registry `R_GetTexture`/`GL_*`,
//! FS image loading, `RI.currentmodel/currententity`, `clgame`
//! globals) are abstracted behind the local [`RemapBackend`] trait
//! and the minimal `dedup` types [`MStudioTexture`], [`Texture`],
//! [`StudioModel`], [`EntityRef`]. Those types mirror the C structs
//! field-for-field where the ported logic touches them; they are
//! marked `dedup` in `SUMMARY.md` and are meant to be replaced by the
//! real engine types when batches are merged.
//!
//! Deviations from C (safety, same observable result on valid data):
//! * C mutates the source palette in place and restores it from a
//!   backup after loading (and leaks the mutation on the
//!   `FS_LoadImage` failure path of `CL_UpdateTexture`). The Rust port
//!   copies pixels+palette into [`RawTexture`] and hue-replaces the
//!   copy, so the source texture is never touched.
//! * C `ASSERT(tx != NULL)` / `ASSERT(index == ptexture->index)` abort;
//!   here they are [`RemapError`]s.
//! * Out-of-range entity numbers / palette indexes are rejected
//!   instead of being undefined behaviour.
//! * `CL_UpdateTexture` failures propagate as `Err` and stop
//!   [`update_remap_info`] before the cached colours are stored
//!   (C logs, continues the loop and stores the colours anyway).

#![forbid(unsafe_code)]

// ---------------------------------------------------------------------------
// Constants from the original headers (dedup)
// ---------------------------------------------------------------------------

/// C (`studio.h`): `#define STUDIO_NF_COLORMAP 0x0008` — texture may be
/// changed by the colormap (top/bottom colour) command.
pub const STUDIO_NF_COLORMAP: u32 = 0x0008;

/// C (`render_api.h`): `TF_FORCE_COLOR = (1 << 17)`.
pub const TF_FORCE_COLOR: u32 = 1 << 17;

/// C (`render_api.h`, `texType_t`): texture kind tag. Only `TexRemap`
/// is assigned by this file, the rest is listed for dedup fidelity.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TexType {
    TexInvalid = 0,
    TexSystem = 1,
    TexNomip = 2,
    TexBrush = 3,
    TexSprite = 4,
    TexStudio = 5,
    TexLightmap = 6,
    TexDecal = 7,
    TexVgui = 8,
    TexCubemap = 9,
    TexDetail = 10,
    /// Local copy of a remap texture (`CL_DuplicateTexture`).
    TexRemap = 11,
    TexScreencopy = 12,
    TexCustom = 13,
    TexDepthmap = 14,
}

/// C: `pin.name` initialised once (static) to this literal.
pub const RAW_REMAP_IMAGE_NAME: &str = "#raw_remap_image.mdl";

/// Palette size in bytes: 256 RGB entries (`768` in the C code).
pub const PALETTE_SIZE: usize = 768;

// ---------------------------------------------------------------------------
// Minimal engine types (dedup: replace with real ones on merge)
// ---------------------------------------------------------------------------

/// Minimal `mstudiotexture_t` (`studio.h`, lines 316-323).
/// `#[repr(C)]`, 80 bytes on every supported target.
#[repr(C)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MStudioTexture {
    pub name: [u8; 64],
    pub flags: u32,
    pub width: i32,
    pub height: i32,
    pub index: i32,
}

impl MStudioTexture {
    pub fn new(name: &str, flags: u32, width: i32, height: i32, index: i32) -> Self {
        let mut tex = MStudioTexture {
            name: [0; 64],
            flags,
            width,
            height,
            index,
        };
        tex.set_name(name);
        tex
    }

    /// C string view of `name[64]`: bytes up to the first NUL.
    pub fn name_str(&self) -> String {
        let end = self.name.iter().position(|&b| b == 0).unwrap_or(64);
        String::from_utf8_lossy(&self.name[..end]).into_owned()
    }

    /// `Q_strncpy(dst, src, 64)`: at most 63 chars + NUL padding is
    /// kept zeroed here (inputs shorter than 64 are the norm).
    pub fn set_name(&mut self, name: &str) {
        self.name = [0; 64];
        let bytes = name.as_bytes();
        let n = bytes.len().min(63);
        self.name[..n].copy_from_slice(&bytes[..n]);
    }

    pub fn is_colormap(&self) -> bool {
        self.flags & STUDIO_NF_COLORMAP != 0
    }
}

impl Default for MStudioTexture {
    fn default() -> Self {
        MStudioTexture {
            name: [0; 64],
            flags: 0,
            width: 0,
            height: 0,
            index: 0,
        }
    }
}

/// Minimal `texture_t` (`common/com_model.h`, lines 67-82), reduced to
/// the fields `cl_remap.c` reads: size, `gl_texturenum`, the hue-range
/// hack fields `anim_min/anim_max/anim_total` (see `gl_studio.c`
/// `R_StudioLoadTexture`) plus the trailing pixel buffer
/// (`(byte *)(tx + 1)`, `width * height` bytes) and 768-byte palette.
#[derive(Debug, Clone, PartialEq)]
pub struct Texture {
    pub name: String,
    pub width: u32,
    pub height: u32,
    /// Real GL texture number.
    pub gl_texturenum: i32,
    /// Bottom-colour range end (and sequence total in the C struct).
    pub anim_total: i32,
    /// Top-colour range start.
    pub anim_min: i32,
    /// Top-colour range end; bottom range starts at `anim_max + 1`.
    pub anim_max: i32,
    /// Index pixels, exactly `width * height` bytes.
    pub pixels: Vec<u8>,
    /// 256-entry RGB palette.
    pub palette: [u8; PALETTE_SIZE],
}

impl Texture {
    pub fn new(
        width: u32,
        height: u32,
        gl_texturenum: i32,
        anim_min: i32,
        anim_max: i32,
        anim_total: i32,
        pixels: Vec<u8>,
        palette: [u8; PALETTE_SIZE],
    ) -> Self {
        debug_assert_eq!(pixels.len(), (width * height) as usize);
        Texture {
            name: String::new(),
            width,
            height,
            gl_texturenum,
            anim_total,
            anim_min,
            anim_max,
            pixels,
            palette,
        }
    }
}

/// Minimal `model_t` view (`mod_studio` check + `numtextures` +
/// texture list + name). `id` stands in for the C pointer identity
/// used in `info->model != RI.currentmodel`.
#[derive(Debug, Clone, PartialEq)]
pub struct StudioModel {
    pub id: u32,
    /// `model->type == mod_studio`.
    pub is_studio: bool,
    pub name: String,
    pub textures: Vec<Texture>,
}

/// Minimal `cl_entity_t` view: `e == &clgame.viewent` becomes
/// `is_viewent`, `e->curstate.number` becomes `number`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntityRef {
    pub number: i32,
    pub is_viewent: bool,
}

impl EntityRef {
    pub fn normal(number: i32) -> Self {
        EntityRef {
            number,
            is_viewent: false,
        }
    }

    pub fn view() -> Self {
        EntityRef {
            number: 0,
            is_viewent: true,
        }
    }
}

// ---------------------------------------------------------------------------
// Backend trait (dedup: GL registry / FS image loader)
// ---------------------------------------------------------------------------

/// Engine services used by `cl_remap.c`, abstracted for standalone use.
pub trait RemapBackend {
    /// `R_GetTexture(index)->name` (names keep their leading `#`).
    fn texture_name(&self, index: i32) -> Option<String>;

    /// `GL_FindTexture(name)`; `0` means "not found".
    fn find_texture(&self, name: &str) -> i32;

    /// `GL_LoadTexture(name, raw, size, TF_FORCE_COLOR, NULL)`.
    /// Returns the new texture index.
    fn load_texture(&mut self, name: &str, raw: &RawTexture, flags: u32) -> i32;

    /// `FS_LoadImage(name, raw, size) != NULL` shape check (the parsed
    /// image itself is not needed by the ported logic).
    fn load_image_ok(&self, name: &str, raw: &RawTexture) -> bool;

    /// `GL_LoadTextureInternal(glt->name, pic, 0, true)`.
    fn load_texture_internal(&mut self, name: &str, raw: &RawTexture) -> i32;

    /// `GL_SetTextureType(index, type)`.
    fn set_texture_type(&mut self, index: i32, ty: TexType);

    /// `GL_FreeTexture(index)`.
    fn free_texture(&mut self, index: i32);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemapError {
    /// Texture with this `gl_texturenum` not in the model
    /// (C: `ASSERT(tx != NULL)` after the search loop).
    TextureNotFound(i32),
    /// `R_GetTexture(index)` returned no name.
    TextureNameNotFound(i32),
    /// `FS_LoadImage` failed in `CL_UpdateTexture` (C: `MsgDev(D_ERROR, ...)`).
    LoadImageFailed(String),
    /// `GL_LoadTextureInternal` index differs from `ptexture->index`
    /// (C: `ASSERT(index == ptexture->index)`).
    IndexMismatch { expected: i32, got: i32 },
}

// ---------------------------------------------------------------------------
// Remap info + slot table (the mapping table logic)
// ---------------------------------------------------------------------------

/// `remap_info_t` (`client.h`, lines 342-349). `ptexture` (allocated
/// right after the struct in C) is a plain `Vec` copy here.
#[derive(Debug, Clone, PartialEq)]
pub struct RemapInfo {
    pub textures: Vec<MStudioTexture>,
    pub topcolor: i16,
    pub bottomcolor: i16,
    /// Identity of the model this copy was built from.
    pub model_id: u32,
}

impl RemapInfo {
    pub fn numtextures(&self) -> usize {
        self.textures.len()
    }
}

/// `clgame.remap_info[]` + `clgame.maxEntities`: slots
/// `0..max_entities` for entities, slot `max_entities` for the view
/// entity (`maxRemapInfos == maxEntities + 1`).
#[derive(Debug, Clone)]
pub struct RemapTable {
    pub slots: Vec<Option<RemapInfo>>,
    pub max_entities: i32,
}

impl RemapTable {
    pub fn new(max_entities: i32) -> Self {
        let max_entities = max_entities.max(0);
        RemapTable {
            slots: (0..=max_entities).map(|_| None).collect(),
            max_entities,
        }
    }

    /// `CL_GetRemapInfoForEntity` index math:
    /// view entity -> `maxEntities`, otherwise `curstate.number`.
    /// `None` for numbers outside the table (UB in C).
    pub fn slot_index(&self, entity: &EntityRef) -> Option<usize> {
        if entity.is_viewent {
            return Some(self.max_entities as usize);
        }
        if entity.number < 0 || entity.number > self.max_entities {
            return None;
        }
        Some(entity.number as usize)
    }

    /// `CL_GetRemapInfoForEntity(e)`: `NULL` entity -> `None`.
    pub fn get_for_entity(&self, entity: Option<&EntityRef>) -> Option<&RemapInfo> {
        let entity = entity?;
        let slot = self.slot_index(entity)?;
        self.slots.get(slot)?.as_ref()
    }

    pub fn get_for_entity_mut(
        &mut self,
        entity: Option<&EntityRef>,
    ) -> Option<&mut RemapInfo> {
        let entity = entity?;
        let slot = self.slot_index(entity)?;
        self.slots.get_mut(slot)?.as_mut()
    }

    pub fn get_slot(&self, slot: usize) -> Option<&RemapInfo> {
        self.slots.get(slot).and_then(|s| s.as_ref())
    }

    /// Free one slot's remap info through the backend.
    pub fn free_slot<B: RemapBackend>(&mut self, slot: usize, backend: &mut B) -> bool {
        match self.slots.get_mut(slot) {
            Some(entry) => match entry.take() {
                Some(info) => {
                    free_remap_info(&info, backend);
                    true
                }
                None => false,
            },
            None => false,
        }
    }

    /// Slot number of an entity, freeing its info. Mirrors the
    /// release branches inside `CL_AllocRemapInfo`.
    pub fn free_for_entity<B: RemapBackend>(
        &mut self,
        entity: Option<&EntityRef>,
        backend: &mut B,
    ) -> bool {
        let entity = match entity {
            Some(e) => e,
            None => return false,
        };
        match self.slot_index(entity) {
            Some(slot) => self.free_slot(slot, backend),
            None => false,
        }
    }
}

// ---------------------------------------------------------------------------
// Texture-list comparison: CL_CmpStudioTextures
// ---------------------------------------------------------------------------

/// Port of `CL_CmpStudioTextures(numtexs, p1, p2)`.
///
/// Returns `false` if either list is missing (`NULL` in C). Entries
/// flagged `STUDIO_NF_COLORMAP` **in `p1`** are skipped (their indexes
/// legitimately differ after duplication); every other entry must
/// have the same `index` in both lists. Lists shorter than
/// `numtexs` compare unequal (out-of-bounds read in C).
pub fn cmp_studio_textures(
    numtexs: usize,
    p1: Option<&[MStudioTexture]>,
    p2: Option<&[MStudioTexture]>,
) -> bool {
    let (p1, p2) = match (p1, p2) {
        (Some(a), Some(b)) => (a, b),
        _ => return false,
    };
    if p1.len() < numtexs || p2.len() < numtexs {
        return false;
    }
    for i in 0..numtexs {
        if p1[i].flags & STUDIO_NF_COLORMAP != 0 {
            continue; // colormaps always has different indexes
        }
        if p1[i].index != p2[i].index {
            return false;
        }
    }
    true
}

// ---------------------------------------------------------------------------
// Palette hue replacement (Image_PaletteHueReplace, img_utils.c)
// ---------------------------------------------------------------------------

/// Line-for-line port of `Image_PaletteHueReplace(pal, newHue, start,
/// end)`: entries `start..=end` of a 256-entry RGB palette get their
/// hue replaced by `newHue * 360/255`, keeping value/saturation.
/// Black entries (`maxcol == 0`) are skipped. Indexes are clipped to
/// `0..=255` (C reads out of bounds otherwise).
pub fn palette_hue_replace(pal: &mut [u8; PALETTE_SIZE], new_hue: i32, start: i32, end: i32) {
    let hue = new_hue as f32 * (360.0f32 / 255.0f32);
    let start = start.max(0);
    let end = end.min(255);
    for i in start..=end {
        let idx = i as usize;
        let mut r = pal[idx * 3] as f32;
        let mut g = pal[idx * 3 + 1] as f32;
        let mut b = pal[idx * 3 + 2] as f32;

        let maxcol = r.max(g).max(b) / 255.0f32;
        let mincol0 = r.min(g).min(b) / 255.0f32;

        if maxcol == 0.0 {
            continue;
        }

        let val = maxcol;
        let sat = (maxcol - mincol0) / maxcol;

        let mincol = val * (1.0f32 - sat);

        if hue <= 120.0f32 {
            b = mincol;
            if hue < 60.0f32 {
                r = val;
                g = mincol + hue * (val - mincol) / (120.0f32 - hue);
            } else {
                g = val;
                r = mincol + (120.0f32 - hue) * (val - mincol) / hue;
            }
        } else if hue <= 240.0f32 {
            r = mincol;
            if hue < 180.0f32 {
                g = val;
                b = mincol + (hue - 120.0f32) * (val - mincol) / (240.0f32 - hue);
            } else {
                b = val;
                g = mincol + (240.0f32 - hue) * (val - mincol) / (hue - 120.0f32);
            }
        } else {
            g = mincol;
            if hue < 300.0f32 {
                b = val;
                r = mincol + (hue - 240.0f32) * (val - mincol) / (360.0f32 - hue);
            } else {
                r = val;
                b = mincol + (360.0f32 - hue) * (val - mincol) / (hue - 240.0f32);
            }
        }

        pal[idx * 3] = (r * 255.0f32) as u8;
        pal[idx * 3 + 1] = (g * 255.0f32) as u8;
        pal[idx * 3 + 2] = (b * 255.0f32) as u8;
    }
}

// ---------------------------------------------------------------------------
// Raw texture blob: CL_CreateRawTextureFromPixels
// ---------------------------------------------------------------------------

/// `sizeof(mstudiotexture_t) + width*height + 768` (C `*size` out-param).
pub fn raw_texture_size(width: u32, height: u32) -> usize {
    core::mem::size_of::<MStudioTexture>() + (width * height) as usize + PALETTE_SIZE
}

/// In-memory form of the static `pin` + pixel/palette buffer returned
/// by `CL_CreateRawTextureFromPixels`. `Image_SetMDLPointer` (global
/// imagelib pointer to the pixel buffer) has no equivalent: the rows
/// travel inside this struct.
#[derive(Debug, Clone, PartialEq)]
pub struct RawTexture {
    pub header: MStudioTexture,
    /// Index pixels (`width * height` bytes).
    pub pixels: Vec<u8>,
    /// Hue-replaced palette copy.
    pub palette: [u8; PALETTE_SIZE],
}

impl RawTexture {
    /// Total byte size, matching C `*size`.
    pub fn size(&self) -> usize {
        self.header_bytes().len() + self.pixels.len() + self.palette.len()
    }

    /// Serialised `C` layout: header (little-endian fields), pixels,
    /// palette — exactly `size` bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.size());
        out.extend_from_slice(&self.header_bytes());
        out.extend_from_slice(&self.pixels);
        out.extend_from_slice(&self.palette);
        out
    }

    fn header_bytes(&self) -> [u8; 80] {
        let mut b = [0u8; 80];
        b[..64].copy_from_slice(&self.header.name);
        b[64..68].copy_from_slice(&self.header.flags.to_le_bytes());
        b[68..72].copy_from_slice(&self.header.width.to_le_bytes());
        b[72..76].copy_from_slice(&self.header.height.to_le_bytes());
        b[76..80].copy_from_slice(&self.header.index.to_le_bytes());
        b
    }
}

/// Port of `CL_CreateRawTextureFromPixels(tx, &size, top, bottom)`.
///
/// Header: name `#raw_remap_image.mdl` (C sets it once on the static
/// `pin`; it never changes afterwards), `flags = STUDIO_NF_COLORMAP`,
/// `width/height` from `tx`, `index` stays `0`. The palette copy gets
/// the top colour applied to `[anim_min, anim_max]` and the bottom
/// colour to `[anim_max + 1, anim_total]`. Source `tx` is untouched
/// (C mutates it and relies on the caller to back up/restore).
pub fn create_raw_texture_from_pixels(
    tx: &Texture,
    topcolor: i32,
    bottomcolor: i32,
) -> RawTexture {
    let mut palette = tx.palette;
    palette_hue_replace(&mut palette, topcolor, tx.anim_min, tx.anim_max);
    palette_hue_replace(
        &mut palette,
        bottomcolor,
        tx.anim_max + 1,
        tx.anim_total,
    );

    let mut pixels = vec![0u8; (tx.width * tx.height) as usize];
    let n = pixels.len().min(tx.pixels.len());
    pixels[..n].copy_from_slice(&tx.pixels[..n]);

    RawTexture {
        header: MStudioTexture::new(
            RAW_REMAP_IMAGE_NAME,
            STUDIO_NF_COLORMAP,
            tx.width as i32,
            tx.height as i32,
            0,
        ),
        pixels,
        palette,
    }
}

// ---------------------------------------------------------------------------
// Path helpers used by CL_UpdateTexture (filesystem.c, dedup)
// ---------------------------------------------------------------------------

/// `FS_FileBase`: base name without directory and without extension
/// (`'/'` assumed the separator, `'\\'` also honoured, as in C).
pub fn file_base(in_path: &str) -> String {
    let bytes = in_path.as_bytes();
    if bytes.is_empty() {
        return String::new();
    }
    // scan backward for '.'
    let mut end = bytes.len() - 1;
    while end > 0 && bytes[end] != b'.' && bytes[end] != b'/' && bytes[end] != b'\\' {
        end -= 1;
    }
    if bytes[end] != b'.' {
        end = bytes.len() - 1;
    } else if end > 0 {
        end -= 1;
    }
    // scan backward for '/'
    let mut start = bytes.len() as i32 - 1;
    while start >= 0 && bytes[start as usize] != b'/' && bytes[start as usize] != b'\\' {
        start -= 1;
    }
    let start = if start < 0 {
        0
    } else {
        (start + 1) as usize
    };
    if end < start {
        return String::new();
    }
    in_path[start..=end].to_string()
}

/// `FS_StripExtension`: drop the last `.ext` of the final path
/// component (`/`, `\` or `:` stop the scan, as in C).
pub fn strip_extension(path: &str) -> String {
    let bytes = path.as_bytes();
    if bytes.is_empty() {
        return String::new();
    }
    let mut length = bytes.len() - 1;
    while length > 0 && bytes[length] != b'.' {
        length -= 1;
        if bytes[length] == b'/' || bytes[length] == b'\\' || bytes[length] == b':' {
            return path.to_string();
        }
    }
    if length > 0 {
        path[..length].to_string()
    } else {
        path.to_string()
    }
}

// ---------------------------------------------------------------------------
// Duplicate / update one texture: CL_DuplicateTexture / CL_UpdateTexture
// ---------------------------------------------------------------------------

fn find_texture_in_model<'a>(
    model: &'a StudioModel,
    gl_texturenum: i32,
) -> Option<&'a Texture> {
    // C search loop: first texture whose gl_texturenum matches.
    model
        .textures
        .iter()
        .find(|tx| tx.gl_texturenum == gl_texturenum)
}

/// Port of `CL_DuplicateTexture(ptexture, top, bottom)`: builds
/// `#<entity>_<glt-name-without-#>` and loads a hue-replaced copy of
/// the source pixels, `TF_FORCE_COLOR`, tagged `TEX_REMAP`. The
/// source palette backup/restore of the C version is unnecessary
/// here because [`create_raw_texture_from_pixels`] works on a copy.
pub fn duplicate_texture<B: RemapBackend>(
    ptexture: &mut MStudioTexture,
    model: &StudioModel,
    entity_number: i32,
    topcolor: i32,
    bottomcolor: i32,
    backend: &mut B,
) -> Result<(), RemapError> {
    let index = ptexture.index;
    let glt_name = backend
        .texture_name(index)
        .ok_or(RemapError::TextureNameNotFound(index))?;
    // C: Q_snprintf(texname, "#%i_%s", number, glt->name + 1)
    let stripped = glt_name.strip_prefix('#').unwrap_or(&glt_name);
    let texname = format!("#{}_{}", entity_number, stripped);

    let tx = find_texture_in_model(model, index)
        .ok_or(RemapError::TextureNotFound(index))?;

    let raw = create_raw_texture_from_pixels(tx, topcolor, bottomcolor);
    ptexture.index = backend.load_texture(&texname, &raw, TF_FORCE_COLOR);
    backend.set_texture_type(ptexture.index, TexType::TexRemap);
    Ok(())
}

/// Outcome of [`update_texture`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateTextureOutcome {
    /// Re-uploaded in place; index unchanged.
    Updated,
    /// `GL_FindTexture("#<model>/<tex>.mdl")` returned 0: early return.
    NotFound,
}

/// Port of `CL_UpdateTexture(ptexture, top, bottom)`: locates the
/// original texture by the `#<model-base>/<tex-base>.mdl` name,
/// re-decodes the hue-replaced raw image and reloads it into the
/// same GL slot (`assert index == ptexture->index` in C).
pub fn update_texture<B: RemapBackend>(
    ptexture: &MStudioTexture,
    model: &StudioModel,
    topcolor: i32,
    bottomcolor: i32,
    backend: &mut B,
) -> Result<UpdateTextureOutcome, RemapError> {
    let glt_name = backend
        .texture_name(ptexture.index)
        .ok_or(RemapError::TextureNameNotFound(ptexture.index))?;

    let mdlname = strip_extension(&model.name);
    let name = file_base(&ptexture.name_str());
    let texname = format!("#{}/{}.mdl", mdlname, name);

    let index = backend.find_texture(&texname);
    if index == 0 {
        return Ok(UpdateTextureOutcome::NotFound); // couldn't find texture
    }

    let tx = find_texture_in_model(model, index)
        .ok_or(RemapError::TextureNotFound(index))?;

    let raw = create_raw_texture_from_pixels(tx, topcolor, bottomcolor);
    if !backend.load_image_ok(&glt_name, &raw) {
        return Err(RemapError::LoadImageFailed(glt_name));
    }

    let new_index = backend.load_texture_internal(&glt_name, &raw);
    if new_index != ptexture.index {
        return Err(RemapError::IndexMismatch {
            expected: ptexture.index,
            got: new_index,
        });
    }
    Ok(UpdateTextureOutcome::Updated)
}

// ---------------------------------------------------------------------------
// Alloc / update / free: CL_AllocRemapInfo / CL_UpdateRemapInfo / ...
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllocOutcome {
    /// No model, or model is not a studio model: old info freed.
    FreedNonStudio,
    /// Model has no textures: old info freed.
    FreedNoTextures,
    /// Studio header missing (`phdr == NULL`): existing info kept.
    MissedHeader,
    /// Existing info still describes this model: nothing done
    /// (colours are handled by [`update_remap_info`]).
    Unchanged,
    /// New info allocated and colormap textures duplicated.
    Created,
}

/// Port of `CL_AllocRemapInfo(topcolor, bottomcolor)` for one slot.
/// `entity_number` is only used for duplicate texture naming
/// (`RI.currententity->curstate.number`; for the view entity the C
/// number is whatever `viewent.curstate.number` holds).
pub fn alloc_remap_info<B: RemapBackend>(
    table: &mut RemapTable,
    slot: usize,
    model: Option<&StudioModel>,
    header_textures: Option<&[MStudioTexture]>,
    entity_number: i32,
    topcolor: i32,
    bottomcolor: i32,
    backend: &mut B,
) -> Result<AllocOutcome, RemapError> {
    // Model changed to another type (or disappeared): release info.
    let model = match model {
        Some(m) if m.is_studio => m,
        _ => {
            table.free_slot(slot, backend);
            return Ok(AllocOutcome::FreedNonStudio);
        }
    };

    // Model has no remap textures: release info.
    let src = match header_textures {
        Some(t) if !t.is_empty() => t,
        Some(_) => {
            table.free_slot(slot, backend);
            return Ok(AllocOutcome::FreedNoTextures);
        }
        None => return Ok(AllocOutcome::MissedHeader), // missed header ???
    };

    // C: `!CL_CmpStudioTextures(...) || info->model != RI.currentmodel`.
    // Short-circuit keeps the model deref safe: cmp is false when the
    // old copy is missing, true only when it exists.
    let existing = table.get_slot(slot);
    let reusable = cmp_studio_textures(src.len(), Some(src), existing.map(|i| i.textures.as_slice()))
        && existing.map(|i| i.model_id) == Some(model.id);
    if reusable {
        return Ok(AllocOutcome::Unchanged); // studiomodel is valid
    }

    table.free_slot(slot, backend);

    let mut info = RemapInfo {
        textures: src.to_vec(), // copy unchanged first (memcpy in C)
        topcolor: topcolor as i16,
        bottomcolor: bottomcolor as i16,
        model_id: model.id,
    };

    for tex in info.textures.iter_mut() {
        if tex.flags & STUDIO_NF_COLORMAP != 0 {
            duplicate_texture(tex, model, entity_number, topcolor, bottomcolor, backend)?;
        }
    }

    if let Some(entry) = table.slots.get_mut(slot) {
        *entry = Some(info);
    }
    Ok(AllocOutcome::Created)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateOutcome {
    /// No remap info in the slot.
    NoInfo,
    /// Cached colours already equal the requested ones.
    Unchanged,
    /// Colormap textures re-uploaded, cached colours updated.
    Updated,
}

/// Port of `CL_UpdateRemapInfo(topcolor, bottomcolor)` for one slot.
/// C compares the cached `short` colours against the `int` args.
pub fn update_remap_info<B: RemapBackend>(
    table: &mut RemapTable,
    slot: usize,
    model: &StudioModel,
    topcolor: i32,
    bottomcolor: i32,
    backend: &mut B,
) -> Result<UpdateOutcome, RemapError> {
    let (cur_top, cur_bottom, textures) = match table.get_slot(slot) {
        Some(info) => (info.topcolor as i32, info.bottomcolor as i32, info.textures.clone()),
        None => return Ok(UpdateOutcome::NoInfo), // no remap info
    };
    if cur_top == topcolor && cur_bottom == bottomcolor {
        return Ok(UpdateOutcome::Unchanged); // values is valid
    }

    for tex in &textures {
        if tex.flags & STUDIO_NF_COLORMAP != 0 {
            update_texture(tex, model, topcolor, bottomcolor, backend)?;
        }
    }

    if let Some(info) = table.get_slot_mut(slot) {
        info.topcolor = topcolor as i16;
        info.bottomcolor = bottomcolor as i16;
    }
    Ok(UpdateOutcome::Updated)
}

impl RemapTable {
    fn get_slot_mut(&mut self, slot: usize) -> Option<&mut RemapInfo> {
        self.slots.get_mut(slot).and_then(|s| s.as_mut())
    }
}

/// Port of `CL_FreeRemapInfo(info)`: free every colormap copy, then
/// (in Rust) the caller drops the struct.
pub fn free_remap_info<B: RemapBackend>(info: &RemapInfo, backend: &mut B) {
    for tex in &info.textures {
        if tex.flags & STUDIO_NF_COLORMAP != 0 {
            backend.free_texture(tex.index);
        }
    }
}

/// Port of `CL_ClearAllRemaps()`: free every slot. C also frees the
/// slot array itself (`remap_info = NULL`); here the table stays
/// allocated and reusable, all slots reset to `None`.
pub fn clear_all_remaps<B: RemapBackend>(table: &mut RemapTable, backend: &mut B) {
    for slot in 0..table.slots.len() {
        table.free_slot(slot, backend);
    }
}
