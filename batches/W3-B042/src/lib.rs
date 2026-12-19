//! Порт `engine/common/imagelib/img_main.c` — диспетчер загрузки/сохранения
//! изображений (FS_LoadImage / FS_SaveImage), таблица PFDesc, упаковка
//! результата в `rgbdata_t`, сборка кубов/скайбоксов по суффиксам.
//!
//! PASS 1: маршрутизация РЕАЛЬНАЯ — расширение файла, strip extension,
//! `anyformat`, перебор load/save-форматов в порядке C-таблиц, повторный
//! проход `gamedironly=false`, cubemap-стороны с чёрной заглушкой при
//! пропуске (>первой), суффиксы/флаги сторон, `IMAGE_CUBEMAP`-упаковка и
//! разрезание куба/скайбокса на 6 файлов при сохранении. Сами кодеки
//! (BMP/TGA/DDS/MIP/...) — ДРУГИЕ батчи: здесь локальный трейт
//! [`ImageCodec`] + реестры, зеркалящие C-таблицы из `img_utils.c`.
//! Флип/ресемпл сторон куба — трейт [`SideTransform`] (другой батч).
//!
//! Отклонения от C (безопасность/ownership, задокументированы у мест):
//! глобальный `image` заменён явным [`ImageLibState`]; сырые указатели —
//! `Option<Vec<u8>>` (`take` при упаковке вместо шаринга указателя);
//! `MsgDev` — строки в [`ImageLibState::messages`]; в `FS_CopyImage`
//! буфер/палитра всегда глубокая копия (в C при `size==0`/без палитры
//! указатель шарился -> потенциальный double-free).

use std::rc::Rc;

// ---------------------------------------------------------------------------
// Флаги (DEDUP: common.h imgFlags_t — только нужные этому файлу)
// ---------------------------------------------------------------------------

pub const IMAGE_CUBEMAP: u32 = 1 << 0;
pub const IMAGE_SKYBOX: u32 = 1 << 5;
pub const IMAGE_FLIP_X: u32 = 1 << 16;
pub const IMAGE_FLIP_Y: u32 = 1 << 17;
pub const IMAGE_ROT_90: u32 = 1 << 18;
pub const IMAGE_ROT180: u32 = IMAGE_FLIP_X | IMAGE_FLIP_Y;
pub const IMAGE_ROT270: u32 = IMAGE_FLIP_X | IMAGE_FLIP_Y | IMAGE_ROT_90;

// ---------------------------------------------------------------------------
// Пиксельные форматы (DEDUP: common.h pixformat_t + PFDesc из img_main.c)
// ---------------------------------------------------------------------------

/// Порядок дискриминантов = C enum (PF_UNKNOWN=0 .. PF_DXT5=9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum PixFormat {
    Unknown = 0,
    Indexed24,
    Indexed32,
    Rgba32,
    Bgra32,
    Rgb24,
    Bgr24,
    Dxt1,
    Dxt3,
    Dxt5,
}

pub const PF_TOTALCOUNT: u32 = 10;

impl PixFormat {
    pub fn to_u32(self) -> u32 {
        self as u32
    }
    pub fn from_u32(v: u32) -> Option<Self> {
        Some(match v {
            0 => Self::Unknown,
            1 => Self::Indexed24,
            2 => Self::Indexed32,
            3 => Self::Rgba32,
            4 => Self::Bgra32,
            5 => Self::Rgb24,
            6 => Self::Bgr24,
            7 => Self::Dxt1,
            8 => Self::Dxt3,
            9 => Self::Dxt5,
            _ => return None,
        })
    }
    /// DEDUP: `ImageDXT(type)` из common.h.
    pub fn is_dxt(self) -> bool {
        matches!(self, Self::Dxt1 | Self::Dxt3 | Self::Dxt5)
    }
    pub fn desc(self) -> &'static BpcDesc {
        pf_desc(self)
    }
}

impl Default for PixFormat {
    fn default() -> Self {
        PixFormat::Unknown
    }
}

/// DEDUP: `bpc_desc_t` (common.h).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BpcDesc {
    pub format: PixFormat,
    pub name: &'static str,
    pub gl_format: u32,
    /// Каналов на пиксель (в C поле названо bpp).
    pub bpp: u32,
}

/// `PFDesc[]` из img_main.c, дословно (GL-константы: RGBA=0x1908, BGRA=0x80E1,
/// BGR=0x80E0, COMPRESSED_RGBA_S3TC_DXT1=0x83F1, DXT3=0x83F2, DXT5=0x83F3).
pub const PF_DESC: [BpcDesc; 10] = [
    BpcDesc { format: PixFormat::Unknown,    name: "raw",     gl_format: 0x1908, bpp: 0 },
    BpcDesc { format: PixFormat::Indexed24,  name: "pal 24",  gl_format: 0x1908, bpp: 1 },
    BpcDesc { format: PixFormat::Indexed32,  name: "pal 32",  gl_format: 0x1908, bpp: 1 },
    BpcDesc { format: PixFormat::Rgba32,     name: "RGBA 32", gl_format: 0x1908, bpp: 4 },
    BpcDesc { format: PixFormat::Bgra32,     name: "BGRA 32", gl_format: 0x80E1, bpp: 4 },
    BpcDesc { format: PixFormat::Rgb24,      name: "RGB 24",  gl_format: 0x1908, bpp: 3 },
    BpcDesc { format: PixFormat::Bgr24,      name: "BGR 24",  gl_format: 0x80E0, bpp: 3 },
    BpcDesc { format: PixFormat::Dxt1,       name: "DXT 1",   gl_format: 0x83F1, bpp: 4 },
    BpcDesc { format: PixFormat::Dxt3,       name: "DXT 3",   gl_format: 0x83F2, bpp: 4 },
    BpcDesc { format: PixFormat::Dxt5,       name: "DXT 5",   gl_format: 0x83F3, bpp: 4 },
];

pub fn pf_desc(format: PixFormat) -> &'static BpcDesc {
    &PF_DESC[format.to_u32() as usize]
}

// ---------------------------------------------------------------------------
// Хинты (DEDUP: imagelib.h side_hint_t / image_hint_t)
// ---------------------------------------------------------------------------

/// Порядок = C enum. FACECOUNT — сентинел числа граней.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u32)]
pub enum SideHint {
    #[default]
    No = 0,
    PosX,
    NegX,
    PosZ,
    NegZ,
    PosY,
    NegY,
    FaceCount,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u32)]
pub enum ImageHint {
    #[default]
    No = 0,
    Q1,
    HL,
}

// ---------------------------------------------------------------------------
// Суффиксы сторон куба/скайбокса (img_main.c, дословно)
// ---------------------------------------------------------------------------

/// DEDUP: `suffix_t` (img_main.c).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Suffix {
    pub suf: &'static str,
    pub flags: u32,
    pub hint: SideHint,
}

/// `skybox_qv1` — порядок сторон и обработки: ft/flipX, bk/flipY, up/rot90,
/// dn/rot90, rt/rot90, lf/rot270.
pub const SKYBOX_QV1: [Suffix; 6] = [
    Suffix { suf: "ft", flags: IMAGE_FLIP_X, hint: SideHint::PosX },
    Suffix { suf: "bk", flags: IMAGE_FLIP_Y, hint: SideHint::NegX },
    Suffix { suf: "up", flags: IMAGE_ROT_90, hint: SideHint::PosZ },
    Suffix { suf: "dn", flags: IMAGE_ROT_90, hint: SideHint::NegZ },
    Suffix { suf: "rt", flags: IMAGE_ROT_90, hint: SideHint::PosY },
    Suffix { suf: "lf", flags: IMAGE_ROT270, hint: SideHint::NegY },
];

/// `skybox_qv2` — то же с префиксом `_`.
pub const SKYBOX_QV2: [Suffix; 6] = [
    Suffix { suf: "_ft", flags: IMAGE_FLIP_X, hint: SideHint::PosX },
    Suffix { suf: "_bk", flags: IMAGE_FLIP_Y, hint: SideHint::NegX },
    Suffix { suf: "_up", flags: IMAGE_ROT_90, hint: SideHint::PosZ },
    Suffix { suf: "_dn", flags: IMAGE_ROT_90, hint: SideHint::NegZ },
    Suffix { suf: "_rt", flags: IMAGE_ROT_90, hint: SideHint::PosY },
    Suffix { suf: "_lf", flags: IMAGE_ROT270, hint: SideHint::NegY },
];

/// `cubemap_v1` (Tenebrae): posx..negz, без флипов.
pub const CUBEMAP_V1: [Suffix; 6] = [
    Suffix { suf: "posx", flags: 0, hint: SideHint::PosX },
    Suffix { suf: "negx", flags: 0, hint: SideHint::NegX },
    Suffix { suf: "posy", flags: 0, hint: SideHint::PosY },
    Suffix { suf: "negy", flags: 0, hint: SideHint::NegY },
    Suffix { suf: "posz", flags: 0, hint: SideHint::PosZ },
    Suffix { suf: "negz", flags: 0, hint: SideHint::NegZ },
];

/// `cubemap_v2`: px..nz, без флипов. Именно эта таблица используется при
/// сохранении куба в FS_SaveImage.
pub const CUBEMAP_V2: [Suffix; 6] = [
    Suffix { suf: "px", flags: 0, hint: SideHint::PosX },
    Suffix { suf: "nx", flags: 0, hint: SideHint::NegX },
    Suffix { suf: "py", flags: 0, hint: SideHint::PosY },
    Suffix { suf: "ny", flags: 0, hint: SideHint::NegY },
    Suffix { suf: "pz", flags: 0, hint: SideHint::PosZ },
    Suffix { suf: "nz", flags: 0, hint: SideHint::NegZ },
];

/// DEDUP: `cubepack_t` (img_main.c).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CubePack {
    /// Только для отладки (в C так и написано).
    pub name: &'static str,
    pub sides: &'static [Suffix; 6],
}

/// `load_cubemap[]` из img_main.c — порядок попыток пакетов при загрузке:
/// 3Ds Sky1 (qv1) -> 3Ds Sky2 (qv2) -> 3Ds Cube (v2) -> Tenebrae (v1).
pub const LOAD_CUBEMAP: [CubePack; 4] = [
    CubePack { name: "3Ds Sky1", sides: &SKYBOX_QV1 },
    CubePack { name: "3Ds Sky2", sides: &SKYBOX_QV2 },
    CubePack { name: "3Ds Cube", sides: &CUBEMAP_V2 },
    CubePack { name: "Tenebrae", sides: &CUBEMAP_V1 },
];

// ---------------------------------------------------------------------------
// Минимальные типы результата/состояния (DEDUP)
// ---------------------------------------------------------------------------

/// DEDUP: `rgbdata_t` (common.h) — упакованный результат загрузки.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RgbData {
    pub width: u16,
    pub height: u16,
    pub depth: u16,
    /// `type` в C (pixformat_t).
    pub pix_type: PixFormat,
    pub flags: u32,
    pub encode: u16,
    pub num_mips: u8,
    pub palette: Option<Vec<u8>>,
    pub buffer: Option<Vec<u8>>,
    /// `fogParams` (rgba_t).
    pub fog_params: [u8; 4],
    pub size: usize,
}

/// DEDUP: подмножество `imglib_t` (imagelib.h), нужное img_main.c.
/// Глобальный `image` в C заменён явным состоянием (владелец — вызывающий).
/// Не портированы поля, не используемые этим файлом: `d_currentpal`,
/// `d_rendermode`, `tempbuffer` (живут в img_utils.c).
#[derive(Clone, Default)]
pub struct ImageLibState {
    pub load_formats: Vec<LoadFormat>,
    pub save_formats: Vec<SaveFormat>,

    // текущее 2d-состояние
    pub width: u16,
    pub height: u16,
    pub depth: u16,
    pub num_mips: u8,
    pub encode: u16,
    pub pix_type: PixFormat,
    pub flags: u32,
    pub size: usize,
    pub ptr: usize,
    /// `PFDesc[type].bpp`; ставится Image_SetPixelFormat (img_utils.c),
    /// Image_Reset его НЕ трогает — зеркалим.
    pub bpp: u32,
    pub rgba: Option<Vec<u8>>,

    // текущее cubemap-состояние
    pub source_width: i32,
    pub source_height: i32,
    pub source_type: PixFormat,
    pub num_sides: i32,
    pub cubemap: Option<Vec<u8>>,

    // indexed
    pub palette: Option<Vec<u8>>,

    pub fog_params: [u8; 4],
    /// Подсказка декодеру (loadpixformat_t.hint).
    pub hint: ImageHint,
    /// В C обе подсказки писались в одно enum-поле `image.hint`
    /// (side_hint поверх image_hint) — здесь разделены, чтобы не терять тип.
    pub side_hint: SideHint,
    pub cmd_flags: u32,
    pub force_flags: u32,

    /// Замена MsgDev: строки диагностических сообщений диспетчера.
    pub messages: Vec<String>,
}

impl ImageLibState {
    /// Нулевое состояние = C до Image_Init (loadformats ещё не установлен).
    pub fn new() -> Self {
        Self::default()
    }
    /// Offline = C `load_null`/`save_null`: пустые таблицы форматов.
    pub fn offline() -> Self {
        Self::default()
    }
    pub fn with_formats(load_formats: Vec<LoadFormat>, save_formats: Vec<SaveFormat>) -> Self {
        ImageLibState { load_formats, save_formats, ..Self::default() }
    }
    /// Зеркалит проверку `!image.loadformats || image.loadformats->ext == NULL`.
    pub fn is_offline(&self) -> bool {
        self.load_formats.is_empty()
    }

    /// `Image_Reset` (img_main.c): сбрасывает перечисленные поля; НЕ трогает
    /// `force_flags`/`cmd_flags`/`hint`/`side_hint`/`bpp`/форматы (как в C).
    pub fn reset(&mut self) {
        self.width = 0;
        self.height = 0;
        self.depth = 0;
        self.source_width = 0;
        self.source_height = 0;
        self.num_sides = 0;
        self.flags = 0;
        self.source_type = PixFormat::Unknown;
        self.num_mips = 0;
        self.pix_type = PixFormat::Unknown;
        self.fog_params = [0; 4];
        self.encode = 0;
        self.palette = None;
        self.cubemap = None;
        self.rgba = None;
        self.ptr = 0;
        self.size = 0;
    }

    /// `ImagePack` (img_main.c): пакует текущее состояние в [`RgbData`].
    /// - всегда сначала `force_flags = 0`;
    /// - куб с `num_sides != 6` -> `None` + сообщение (в C освобождался
    ///   свежевыделенный пустой pack; глобальное состояние не трогается);
    /// - для куба: размеры/тип берутся из source_*, `depth` остаётся 0
    ///   (как в C), `size *= num_sides`, в flags выставляется IMAGE_CUBEMAP;
    /// - указатели Rust владеют через `take` (передача владения паку).
    pub fn pack(&mut self) -> Option<RgbData> {
        self.force_flags = 0;

        if self.cubemap.is_some() && self.num_sides != 6 {
            self.messages
                .push(format!("ImagePack: inconsistent cubemap pack {}", self.num_sides));
            return None;
        }

        let mut pack = RgbData::default();
        if self.cubemap.is_some() {
            self.flags |= IMAGE_CUBEMAP;
            pack.buffer = self.cubemap.take();
            pack.width = self.source_width as u16;
            pack.height = self.source_height as u16;
            pack.pix_type = self.source_type;
            pack.size = self.size * self.num_sides.max(0) as usize;
            // depth в cubemap-ветке C не пишется (Mem_Alloc зануляет) -> 0.
        } else {
            pack.buffer = self.rgba.take();
            pack.width = self.width;
            pack.height = self.height;
            pack.depth = self.depth;
            pack.pix_type = self.pix_type;
            pack.size = self.size;
        }
        pack.fog_params = self.fog_params;
        pack.flags = self.flags;
        pack.num_mips = self.num_mips;
        pack.palette = self.palette.take();
        pack.encode = self.encode;
        Some(pack)
    }
}

// ---------------------------------------------------------------------------
// Кодеки и реестры (зеркало C loadpixformat_t / savepixformat_t)
// ---------------------------------------------------------------------------

/// Декодер/кодер одного формата — ДРУГИЕ батчи (img_bmp.c, img_tga.c, ...).
/// Сигнатура load повторяет C: декодер пишет результат в глобальное
/// состояние, здесь — в [`ImageLibState`]; `true` = загрузка удалась.
pub trait ImageCodec {
    fn load(&self, name: &str, buffer: &[u8], image: &mut ImageLibState) -> bool;
    /// Сохранение одного изображения (или одной стороны куба, как в C,
    /// когда диспетчер сдвигает указатель буфера). По умолчанию не поддержан.
    fn save(&self, name: &str, pix: &RgbData) -> bool {
        let _ = (name, pix);
        false
    }
    /// Магическая сигнатура формата (если есть). По умолчанию — нет.
    fn sniff(&self, _buffer: &[u8]) -> bool {
        false
    }
}

/// DEDUP: `loadpixformat_t` (imagelib.h). C-терминатор `{NULL,NULL,NULL,..}`
/// здесь — конец вектора.
#[derive(Clone)]
pub struct LoadFormat {
    pub formatstring: &'static str,
    pub ext: &'static str,
    pub hint: ImageHint,
    pub codec: Rc<dyn ImageCodec>,
}

impl LoadFormat {
    pub fn new(codec: Rc<dyn ImageCodec>, ext: &'static str, hint: ImageHint) -> Self {
        LoadFormat { formatstring: "%s%s.%s", ext, hint, codec }
    }
    pub fn with_formatstring(
        codec: Rc<dyn ImageCodec>, formatstring: &'static str, ext: &'static str, hint: ImageHint,
    ) -> Self {
        LoadFormat { formatstring, ext, hint, codec }
    }
}

/// DEDUP: `savepixformat_t` (imagelib.h).
#[derive(Clone)]
pub struct SaveFormat {
    pub formatstring: &'static str,
    pub ext: &'static str,
    pub codec: Rc<dyn ImageCodec>,
}

impl SaveFormat {
    pub fn new(codec: Rc<dyn ImageCodec>, ext: &'static str) -> Self {
        SaveFormat { formatstring: "%s%s.%s", ext, codec }
    }
    pub fn with_formatstring(
        codec: Rc<dyn ImageCodec>, formatstring: &'static str, ext: &'static str,
    ) -> Self {
        SaveFormat { formatstring, ext, codec }
    }
}

/// Форматы из C-таблиц `load_game`/`save_game` (img_utils.c).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageKind {
    Dds,
    Bmp,
    Tga,
    Mip,
    Mdl,
    Spr,
    Lmp,
    Fnt,
    Pal,
}

impl ImageKind {
    pub fn ext(self) -> &'static str {
        match self {
            ImageKind::Dds => "dds",
            ImageKind::Bmp => "bmp",
            ImageKind::Tga => "tga",
            ImageKind::Mip => "mip",
            ImageKind::Mdl => "mdl",
            ImageKind::Spr => "spr",
            ImageKind::Lmp => "lmp",
            ImageKind::Fnt => "fnt",
            ImageKind::Pal => "pal",
        }
    }
}

/// Спецификация одного формата C-таблицы `load_game` (img_utils.c, дословно):
/// все строки `"%s%s.%s"`, hint=HL только у mdl/spr/lmp/fnt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadSpec {
    pub kind: ImageKind,
    pub formatstring: &'static str,
    pub ext: &'static str,
    pub hint: ImageHint,
}

pub const LOAD_GAME_SPECS: [LoadSpec; 9] = [
    LoadSpec { kind: ImageKind::Dds, formatstring: "%s%s.%s", ext: "dds", hint: ImageHint::No },
    LoadSpec { kind: ImageKind::Bmp, formatstring: "%s%s.%s", ext: "bmp", hint: ImageHint::No },
    LoadSpec { kind: ImageKind::Tga, formatstring: "%s%s.%s", ext: "tga", hint: ImageHint::No },
    LoadSpec { kind: ImageKind::Mip, formatstring: "%s%s.%s", ext: "mip", hint: ImageHint::No },
    LoadSpec { kind: ImageKind::Mdl, formatstring: "%s%s.%s", ext: "mdl", hint: ImageHint::HL },
    LoadSpec { kind: ImageKind::Spr, formatstring: "%s%s.%s", ext: "spr", hint: ImageHint::HL },
    LoadSpec { kind: ImageKind::Lmp, formatstring: "%s%s.%s", ext: "lmp", hint: ImageHint::HL },
    LoadSpec { kind: ImageKind::Fnt, formatstring: "%s%s.%s", ext: "fnt", hint: ImageHint::HL },
    LoadSpec { kind: ImageKind::Pal, formatstring: "%s%s.%s", ext: "pal", hint: ImageHint::No },
];

/// Спецификация C-таблицы `save_game` (img_utils.c): tga, bmp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SaveSpec {
    pub kind: ImageKind,
    pub formatstring: &'static str,
    pub ext: &'static str,
}

pub const SAVE_GAME_SPECS: [SaveSpec; 2] = [
    SaveSpec { kind: ImageKind::Tga, formatstring: "%s%s.%s", ext: "tga" },
    SaveSpec { kind: ImageKind::Bmp, formatstring: "%s%s.%s", ext: "bmp" },
];

/// Строит load-реестр `load_game`, получая кодек каждого формата от вызывающего
/// (кодеки живут в других батчах; здесь только порядок и метаданные C).
pub fn build_game_load_formats<F: FnMut(ImageKind) -> Rc<dyn ImageCodec>>(mut make: F) -> Vec<LoadFormat> {
    LOAD_GAME_SPECS
        .iter()
        .map(|s| LoadFormat::with_formatstring(make(s.kind), s.formatstring, s.ext, s.hint))
        .collect()
}

/// Строит save-реестр `save_game` (tga, bmp). См. [`build_game_load_formats`].
pub fn build_game_save_formats<F: FnMut(ImageKind) -> Rc<dyn ImageCodec>>(mut make: F) -> Vec<SaveFormat> {
    SAVE_GAME_SPECS
        .iter()
        .map(|s| SaveFormat::with_formatstring(make(s.kind), s.formatstring, s.ext))
        .collect()
}

// ---------------------------------------------------------------------------
// Провайдеры окружения (DEDUP-поверхность: FS и трансформы сторон)
// ---------------------------------------------------------------------------

/// DEDUP: доступ к файлам (`FS_LoadFile`). `None` = файла нет;
/// `Some(vec![])` диспетчер трактует как «файл пуст» (C: `filesize > 0`).
pub trait FileProvider {
    fn load_file(&self, path: &str, gamedironly: bool) -> Option<Vec<u8>>;
}

/// Трансформы стороны куба (img_utils.c: Image_FlipInternal /
/// Image_ResampleInternal — другой батч). Возвращённый буфер и флаг
/// «изменён» повторяют C-семантику: NULL -> `None`, tempbuffer-копия ->
/// `changed=true` (в C на это проверяли указатель).
pub trait SideTransform {
    fn flip(
        &self, input: &[u8], width: &mut u16, height: &mut u16, pix_type: PixFormat,
        adjust_flags: u32,
    ) -> Option<(Vec<u8>, bool)>;
    fn resample(
        &self, input: &[u8], in_w: u16, in_h: u16, out_w: i32, out_h: i32,
        pix_type: PixFormat,
    ) -> Option<(Vec<u8>, bool)>;
}

/// STUB: тождественные трансформы (флип — клон без изменений, ресемпл —
/// только в те же размеры; иначе `None`, как «try to resample dxt?» в C).
/// Реальный флип/ресемпл — батч img_utils.c.
pub struct IdentitySideTransform;

impl SideTransform for IdentitySideTransform {
    fn flip(
        &self, input: &[u8], _width: &mut u16, _height: &mut u16, _pix_type: PixFormat,
        _adjust_flags: u32,
    ) -> Option<(Vec<u8>, bool)> {
        Some((input.to_vec(), false))
    }
    fn resample(
        &self, input: &[u8], in_w: u16, in_h: u16, out_w: i32, out_h: i32,
        _pix_type: PixFormat,
    ) -> Option<(Vec<u8>, bool)> {
        if in_w as i32 == out_w && in_h as i32 == out_h {
            Some((input.to_vec(), false))
        } else {
            None
        }
    }
}

// ---------------------------------------------------------------------------
// Имена файлов и расширение (DEDUP: FS_FileExtension / FS_StripExtension)
// ---------------------------------------------------------------------------

/// Расширение = текст после последней `.` в базовом имени (после последнего
/// `/` или `\`); нет точки / точка в конце -> `""`.
pub fn file_extension(path: &str) -> &str {
    let base_start = path.rfind(['/', '\\']).map(|i| i + 1).unwrap_or(0);
    let base = &path[base_start..];
    match base.rfind('.') {
        Some(dot) => &base[dot + 1..],
        None => "",
    }
}

/// Отрезает расширение (последнюю `.` в базовом имени и всё после неё).
pub fn strip_extension(path: &str) -> String {
    let base_start = path.rfind(['/', '\\']).map(|i| i + 1).unwrap_or(0);
    let base = &path[base_start..];
    match base.rfind('.') {
        Some(dot) => path[..base_start + dot].to_string(),
        None => path.to_string(),
    }
}

/// Подставляет три аргумента в formatstring вида `"%s%s.%s"` последовательно
/// (C `Q_sprintf(formatstring, loadname, suffix, ext)`; остальные `%`
/// в таблицах не используются).
pub fn format_path(formatstring: &str, name: &str, suffix: &str, ext: &str) -> String {
    let args = [name, suffix, ext];
    let mut argi = 0usize;
    let mut out = String::with_capacity(formatstring.len() + name.len() + suffix.len() + ext.len());
    let bytes = formatstring.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 1 < bytes.len() && bytes[i + 1] == b's' && argi < args.len() {
            out.push_str(args[argi]);
            argi += 1;
            i += 2;
        } else {
            out.push(bytes[i] as char);
            i += 1;
        }
    }
    out
}

fn ext_matches(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

// ---------------------------------------------------------------------------
// Sniffing по магическим сигнатурам (реальный; дополняет extension-роутинг C)
// ---------------------------------------------------------------------------

/// Форматы с магической сигнатурой, проверяемой их декодерами:
/// BMP — `"BM"` (img_bmp.c:67), DDS — `"DDS "` / DDSHEADER (imagelib.h:156,
/// img_dds.c:254). У TGA/MIP/MDL/SPR/LMP/FNT/PAL сигнатуры нет — их определяет
/// расширение и перебор кодеков в [`fs_load_image`] (как в C).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SniffedFormat {
    Bmp,
    Dds,
}

impl SniffedFormat {
    pub fn ext(self) -> &'static str {
        match self {
            SniffedFormat::Bmp => "bmp",
            SniffedFormat::Dds => "dds",
        }
    }
    pub fn kind(self) -> ImageKind {
        match self {
            SniffedFormat::Bmp => ImageKind::Bmp,
            SniffedFormat::Dds => ImageKind::Dds,
        }
    }
}

/// Определяет формат по первым байтам буфера. TGA и прочие бес сигнатурные
/// форматы возвращают `None` (не «не изображение»).
pub fn sniff_magic(data: &[u8]) -> Option<SniffedFormat> {
    if data.len() >= 4 && &data[..4] == b"DDS " {
        Some(SniffedFormat::Dds)
    } else if data.len() >= 2 && &data[..2] == b"BM" {
        Some(SniffedFormat::Bmp)
    } else {
        None
    }
}

/// Индекс load-формата с заданным расширением (регистронезависимо), как
/// проверка расширения в начале FS_LoadImage.
pub fn find_load_format(formats: &[LoadFormat], ext: &str) -> Option<usize> {
    formats.iter().position(|f| ext_matches(f.ext, ext))
}

// ---------------------------------------------------------------------------
// FS_AddSideToPack
// ---------------------------------------------------------------------------

/// `FS_AddSideToPack` (img_main.c): добавляет загруженную сторону в куб.
/// Первая сторона фиксирует `source_width/height/type` для всех сторон;
/// `size` стороны всегда `source_width * source_height * 4` (константа для
/// render.dll); тип стороны обязан совпасть с `source_type`; затем флип по
/// `adjust_flags` и ресемпл к source-размерам (трейт [`SideTransform`]);
/// копирование в куб, освобождение исходного буфера, `num_sides += 1`.
/// Параметр `name` в C не используется (только диагностика вызывающего).
pub fn fs_add_side_to_pack(
    state: &mut ImageLibState, transforms: &dyn SideTransform, _name: &str,
    adjust_flags: u32,
) -> bool {
    // first side set average size for all cubemap sides!
    if state.cubemap.is_none() {
        state.source_width = state.width as i32;
        state.source_height = state.height as i32;
        state.source_type = state.pix_type;
    }

    // keep constant size, render.dll expecting it
    let sw = state.source_width.max(0) as usize;
    let sh = state.source_height.max(0) as usize;
    state.size = sw * sh * 4;

    // mixing dds format with any existing ?
    if state.pix_type != state.source_type {
        return false;
    }

    let input: Vec<u8> = state.rgba.clone().unwrap_or_default();
    let (mut flipped, _changed) = match transforms.flip(
        &input, &mut state.width, &mut state.height, state.source_type, adjust_flags,
    ) {
        Some(v) => v,
        None => return false, // try to resample dxt?
    };
    let _ = &mut flipped; // в C при flipped != rgba буфер копировали из tempbuffer

    let (resampled_buf, _resampled) = match transforms.resample(
        &flipped, state.width, state.height, state.source_width, state.source_height,
        state.source_type,
    ) {
        Some(v) => v,
        None => return false, // try to reasmple dxt?
    };
    // в C при resampled=true буфер копировали (Image_Copy) — у нас уже owned.

    let end = state.ptr + state.size;
    let cube = state.cubemap.get_or_insert_with(Vec::new);
    cube.resize(end, 0); // Mem_Realloc: новые байты занулены пулом
    let copy_len = state.size.min(resampled_buf.len());
    cube[state.ptr..state.ptr + copy_len].copy_from_slice(&resampled_buf[..copy_len]);

    state.rgba = None; // Mem_Free(rgba)
    state.ptr += state.size;
    state.num_sides += 1;
    true
}

// ---------------------------------------------------------------------------
// FS_LoadImage
// ---------------------------------------------------------------------------

/// `FS_LoadImage` (img_main.c) — диспетчер загрузки:
/// 1. известное расширение -> только форматы с этим расширением, имя без
///    расширения, `anyformat=false`; неизвестное/пустое расширение ->
///    пробуются все форматы (имя не режется);
/// 2. имя начинается с `#` и буфер непуст -> сразу загрузка из буфера
///    (C `goto load_internal`), файловая система пропускается;
/// 3. перебор форматов по FS (сначала `gamedironly=true`, затем `false`),
///    путь = formatstring(loadname, "", ext), hint формата выставляется
///    перед вызовом кодека;
/// 4. кубы: пакеты из [`LOAD_CUBEMAP`] по порядку, стороны 0..6, смешанные
///    форматы сторон допустимы; отсутствующая сторона после уже начатого
///    куба заполняется чёрным (с сообщением), отсутствующая первая сторона
///    прерывает пакет; неполный пакет (`num_sides != 6`) сбрасывается;
/// 5. fallback: загрузка из буфера тем же перебором форматов;
/// 6. провал: сообщение offline/«couldn't load», `force_flags = 0`, `None`.
pub fn fs_load_image(
    state: &mut ImageLibState, fs: &dyn FileProvider, transforms: &dyn SideTransform,
    filename: &str, buffer: Option<&[u8]>,
) -> Option<RgbData> {
    state.reset();
    let ext = file_extension(filename).to_string();
    let mut loadname = filename.to_string();
    let mut anyformat = true;

    if !ext.is_empty() {
        // compare file extension with list of supported formats and be sure
        // what is real extension, not a filename with dot
        if find_load_format(&state.load_formats, &ext).is_some() {
            loadname = strip_extension(filename);
            anyformat = false;
        }
    }

    let matches = |f_ext: &str| anyformat || ext_matches(&ext, f_ext);

    // HACKHACK: skip any checks, load file from buffer
    let hash_buffer = filename.starts_with('#')
        && buffer.map(|b| !b.is_empty()).unwrap_or(false);

    if !hash_buffer {
        // search_fs: now try all the formats in the selected list
        for gamedironly in [true, false] {
            let entries = state.load_formats.clone(); // Rc-снапшот: кодек мутирует state
            for format in &entries {
                if !matches(format.ext) {
                    continue;
                }
                let path = format_path(format.formatstring, &loadname, "", format.ext);
                state.hint = format.hint;
                if let Some(data) = fs.load_file(&path, gamedironly) {
                    if !data.is_empty() && format.codec.load(&path, &data, state) {
                        return state.pack(); // loaded
                    }
                }
            }
            // C: if (gamedironly) { gamedironly=false; goto search_fs; }
        }

        // check all cubemap sides with package suffix
        'cmap_loop: for cmap in LOAD_CUBEMAP.iter() {
            for i in 0..6 {
                let side = &cmap.sides[i];
                // support mixed cubemaps e.g. sky_ft.bmp, sky_rt.tga
                let entries = state.load_formats.clone();
                for format in &entries {
                    if !matches(format.ext) {
                        continue;
                    }
                    let path = format_path(format.formatstring, &loadname, side.suf, format.ext);
                    state.hint = format.hint;
                    state.side_hint = side.hint;
                    if let Some(data) = fs.load_file(&path, false) {
                        if !data.is_empty() && format.codec.load(&path, &data, state) {
                            let sidename = format!("{}{}.{}", loadname, side.suf, format.ext);
                            if fs_add_side_to_pack(state, transforms, &sidename, side.flags) {
                                break; // loaded
                            }
                        }
                    }
                }

                if state.num_sides != i as i32 + 1 {
                    // first side not found, probably it's not cubemap:
                    // break out of the side loop, packet will be reset below
                    if state.cubemap.is_none() {
                        break;
                    }
                    state.messages.push(format!(
                        "FS_LoadImage: couldn't load ({}{}), create black image",
                        loadname, side.suf
                    ));
                    // Mem_Alloc/Realloc уже занулил новый блок
                    let end = state.ptr + state.size;
                    state.cubemap.get_or_insert_with(Vec::new).resize(end, 0);
                    state.ptr += state.size;
                    state.num_sides += 1;
                }
            }

            // make sure what all sides is loaded
            if state.num_sides != 6 {
                if state.cubemap.is_some() {
                    // free partial cubemap (drop)
                    state.cubemap = None;
                }
                state.reset();
            } else {
                break 'cmap_loop;
            }
        }

        if state.cubemap.is_some() {
            return state.pack(); // all done
        }
    }

    // load_internal: загрузка из буфера (и `#`-путь, и fallback после FS-путей, как в C)
    {
        let entries = state.load_formats.clone();
        for format in &entries {
            if !matches(format.ext) {
                continue;
            }
            state.hint = format.hint;
            if let Some(buf) = buffer {
                if !buf.is_empty() && format.codec.load(&loadname, buf, state) {
                    return state.pack(); // loaded
                }
            }
        }
    }

    if state.is_offline() {
        state.messages.push("FS_LoadImage: imagelib offline".to_string());
    } else if !filename.starts_with('#') {
        state.messages.push(format!("FS_LoadImage: couldn't load \"{}\"", loadname));
    }

    // clear any force flags
    state.force_flags = 0;
    None
}

// ---------------------------------------------------------------------------
// FS_SaveImage
// ---------------------------------------------------------------------------

/// `FS_SaveImage` (img_main.c) — диспетчер сохранения:
/// - без расширения (`anyformat`), без картинки или без буфера -> `false`;
/// - куб/скайбокс (`IMAGE_CUBEMAP|IMAGE_SKYBOX`): стороны пишутся отдельными
///   файлами — для скайбокса суффиксы [`SKYBOX_QV1`], для куба [`CUBEMAP_V2`]
///   (скайбокс в приоритете, как порядок if/else в C); `size/6` — размер
///   стороны; первый подходящий формат по расширению обрабатывает все 6
///   сторон и возвращает `i == 6` (ошибка на стороне = `false`, остальные
///   форматы не пробуются); несоответствие расширения = `false`;
/// - обычная картинка: первый формат с совпадающим расширением, чей кодек
///   вернул `true`, даёт `true`;
/// - `force_flags` очищается на всех выходах.
/// Отклонение: вместо сдвига указателя `pix->buffer` кодеку передаётся
/// `RgbData`-view стороны (буфер стороны скопирован; zero-copy — NEEDS).
pub fn fs_save_image(state: &mut ImageLibState, filename: &str, pix: &RgbData) -> bool {
    let ext = file_extension(filename);
    let anyformat = ext.is_empty();

    if pix.buffer.is_none() || anyformat {
        // clear any force flags (в C также !pix)
        state.force_flags = 0;
        return false;
    }
    let ext = ext.to_string();
    let savename = strip_extension(filename);

    if pix.flags & (IMAGE_CUBEMAP | IMAGE_SKYBOX) != 0 {
        let box_sides: &[Suffix; 6] = if pix.flags & IMAGE_SKYBOX != 0 {
            &SKYBOX_QV1
        } else if pix.flags & IMAGE_CUBEMAP != 0 {
            &CUBEMAP_V2
        } else {
            // do not happens (недостижимо при этой проверке, как в C)
            state.force_flags = 0;
            return false;
        };

        let side_size = pix.size / 6; // realSize сохраняется вызывающим в C; здесь pix не мутируется
        let whole = pix.buffer.as_deref().unwrap_or(&[]);
        let entries = state.save_formats.clone();
        for format in &entries {
            if !ext_matches(&ext, format.ext) {
                continue;
            }
            let mut i = 0usize;
            while i < 6 {
                let path = format_path(format.formatstring, &savename, box_sides[i].suf, format.ext);
                let start = i * side_size;
                let side_data: &[u8] = if start <= whole.len() {
                    &whole[start..(start + side_size).min(whole.len())]
                } else {
                    &[]
                };
                let mut view = pix.clone();
                view.buffer = Some(side_data.to_vec());
                view.size = side_size;
                if !format.codec.save(&path, &view) {
                    break; // there were errors
                }
                i += 1;
            }
            // restore pointers/size в C; здесь pix изначально не мутировался
            state.force_flags = 0;
            return i == 6;
        }
    } else {
        let entries = state.save_formats.clone();
        for format in &entries {
            if !ext_matches(&ext, format.ext) {
                continue;
            }
            let path = format_path(format.formatstring, &savename, "", format.ext);
            if format.codec.save(&path, pix) {
                state.force_flags = 0;
                return true; // saved
            }
        }
    }

    // clear any force flags
    state.force_flags = 0;
    false
}

// ---------------------------------------------------------------------------
// FS_FreeImage / FS_CopyImage
// ---------------------------------------------------------------------------

/// `FS_FreeImage` (img_main.c): в Rust владение = уничтожение, функция
/// принимает `Option<RgbData>` и роняет её (буфер и палитра — внутри).
/// `None` в C печатал предупреждение; здесь тихий no-op.
pub fn fs_free_image(pack: Option<RgbData>) {
    drop(pack);
}

/// `FS_CopyImage` (img_main.c): глубокая копия пака. Размер палитры зависит
/// от типа: PF_INDEXED_24 -> 768, PF_INDEXED_32 -> 1024, иначе палитра
/// копируется как есть; буфер копируется в размере `size` (короткий буфер
/// дополняется нулями — в C это было бы чтением за пределами). В C при
/// `size == 0` или без палитры указатель шарился — здесь всегда deep copy.
pub fn fs_copy_image(input: &RgbData) -> RgbData {
    let mut out = input.clone();
    let pal_size = match input.pix_type {
        PixFormat::Indexed24 => 768,
        PixFormat::Indexed32 => 1024,
        _ => 0,
    };
    if pal_size > 0 {
        let mut pal = vec![0u8; pal_size];
        if let Some(p) = &input.palette {
            let n = pal_size.min(p.len());
            pal[..n].copy_from_slice(&p[..n]);
        }
        out.palette = Some(pal);
    }
    if input.size > 0 {
        let mut buf = vec![0u8; input.size];
        if let Some(b) = &input.buffer {
            let n = input.size.min(b.len());
            buf[..n].copy_from_slice(&b[..n]);
        }
        out.buffer = Some(buf);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    // --- фейки ---

    struct FakeCodec {
        name: &'static str,
        fill_type: PixFormat,
        bad_save_substr: &'static str,
        loads: RefCell<Vec<String>>,
        saves: RefCell<Vec<(String, Vec<u8>)>>,
    }
    impl FakeCodec {
        fn new(name: &'static str) -> Self {
            FakeCodec {
                name,
                fill_type: PixFormat::Rgba32,
                bad_save_substr: "",
                loads: RefCell::new(Vec::new()),
                saves: RefCell::new(Vec::new()),
            }
        }
        fn with_type(name: &'static str, fill_type: PixFormat) -> Self {
            FakeCodec { fill_type, ..Self::new(name) }
        }
    }
    impl ImageCodec for FakeCodec {
        fn load(&self, name: &str, buffer: &[u8], image: &mut ImageLibState) -> bool {
            self.loads.borrow_mut().push(name.to_string());
            if buffer.first() == Some(&b'B') || buffer.is_empty() {
                return false;
            }
            // 1x1, буфер стороны/картинки = первые 4 байта входных данных
            let mut rgba = vec![0u8; 4];
            let n = buffer.len().min(4);
            rgba[..n].copy_from_slice(&buffer[..n]);
            image.width = 1;
            image.height = 1;
            image.depth = 0;
            image.pix_type = self.fill_type;
            image.rgba = Some(rgba.clone());
            image.size = rgba.len();
            true
        }
        fn save(&self, name: &str, pix: &RgbData) -> bool {
            self.saves
                .borrow_mut()
                .push((name.to_string(), pix.buffer.clone().unwrap_or_default()));
            !self.bad_save_substr.is_empty() && name.contains(self.bad_save_substr) == false
                || self.bad_save_substr.is_empty()
        }
    }

    #[derive(Default)]
    struct FakeFs {
        files: HashMap<String, Vec<u8>>,
        calls: RefCell<Vec<(String, bool)>>,
        only_when_not_gamedir: bool,
    }
    impl FakeFs {
        fn with_file(path: &str, data: Vec<u8>) -> Self {
            let mut files = HashMap::new();
            files.insert(path.to_string(), data);
            FakeFs { files, ..Self::default() }
        }
    }
    impl FileProvider for FakeFs {
        fn load_file(&self, path: &str, gamedironly: bool) -> Option<Vec<u8>> {
            self.calls.borrow_mut().push((path.to_string(), gamedironly));
            if self.only_when_not_gamedir && gamedironly {
                return None;
            }
            self.files.get(path).cloned()
        }
    }

    #[derive(Default)]
    struct RecordingTransforms {
        flips: RefCell<Vec<u32>>,
    }
    impl SideTransform for RecordingTransforms {
        fn flip(
            &self, input: &[u8], _w: &mut u16, _h: &mut u16, _t: PixFormat, flags: u32,
        ) -> Option<(Vec<u8>, bool)> {
            self.flips.borrow_mut().push(flags);
            Some((input.to_vec(), false))
        }
        fn resample(
            &self, input: &[u8], in_w: u16, in_h: u16, out_w: i32, out_h: i32, _t: PixFormat,
        ) -> Option<(Vec<u8>, bool)> {
            if in_w as i32 == out_w && in_h as i32 == out_h {
                Some((input.to_vec(), false))
            } else {
                None
            }
        }
    }

    fn state_with_loads(specs: &[(&'static str, Rc<FakeCodec>)]) -> ImageLibState {
        let load_formats = specs
            .iter()
            .map(|(ext, fake)| {
                let codec: Rc<dyn ImageCodec> = fake.clone();
                LoadFormat::new(codec, ext, ImageHint::No)
            })
            .collect();
        ImageLibState::with_formats(load_formats, Vec::new())
    }

    fn rgb(buf: Vec<u8>, flags: u32, size: usize) -> RgbData {
        RgbData {
            width: 1,
            height: 1,
            pix_type: PixFormat::Rgba32,
            flags,
            buffer: Some(buf),
            size,
            ..Default::default()
        }
    }

    // --- таблицы ---

    #[test]
    fn pf_desc_table_exact() {
        assert_eq!(PF_DESC.len(), PF_TOTALCOUNT as usize);
        let expect: [(PixFormat, &str, u32, u32); 10] = [
            (PixFormat::Unknown, "raw", 0x1908, 0),
            (PixFormat::Indexed24, "pal 24", 0x1908, 1),
            (PixFormat::Indexed32, "pal 32", 0x1908, 1),
            (PixFormat::Rgba32, "RGBA 32", 0x1908, 4),
            (PixFormat::Bgra32, "BGRA 32", 0x80E1, 4),
            (PixFormat::Rgb24, "RGB 24", 0x1908, 3),
            (PixFormat::Bgr24, "BGR 24", 0x80E0, 3),
            (PixFormat::Dxt1, "DXT 1", 0x83F1, 4),
            (PixFormat::Dxt3, "DXT 3", 0x83F2, 4),
            (PixFormat::Dxt5, "DXT 5", 0x83F3, 4),
        ];
        for (i, (f, n, gl, bpp)) in expect.iter().enumerate() {
            let d = &PF_DESC[i];
            assert_eq!((d.format, d.name, d.gl_format, d.bpp), (*f, *n, *gl, *bpp));
            assert_eq!(PixFormat::from_u32(i as u32), Some(*f));
            assert_eq!(f.to_u32() as usize, i);
        }
        assert_eq!(PixFormat::from_u32(10), None);
        assert!(PixFormat::Dxt1.is_dxt() && PixFormat::Dxt3.is_dxt() && PixFormat::Dxt5.is_dxt());
        assert!(!PixFormat::Rgba32.is_dxt());
        assert_eq!(pf_desc(PixFormat::Bgr24).gl_format, 0x80E0);
    }

    #[test]
    fn suffix_tables_and_pack_order() {
        assert_eq!(SKYBOX_QV1[0], Suffix { suf: "ft", flags: IMAGE_FLIP_X, hint: SideHint::PosX });
        assert_eq!(SKYBOX_QV1[5].suf, "lf");
        assert_eq!(SKYBOX_QV1[5].flags, IMAGE_ROT270);
        assert_eq!(IMAGE_ROT270, IMAGE_FLIP_X | IMAGE_FLIP_Y | IMAGE_ROT_90);
        assert_eq!(SKYBOX_QV2[1].suf, "_bk");
        assert_eq!(CUBEMAP_V1[0].suf, "posx");
        assert_eq!(CUBEMAP_V2[4].suf, "pz");
        assert!(CUBEMAP_V2.iter().all(|s| s.flags == 0));
        let names: Vec<&str> = LOAD_CUBEMAP.iter().map(|c| c.name).collect();
        assert_eq!(names, ["3Ds Sky1", "3Ds Sky2", "3Ds Cube", "Tenebrae"]);
        assert!(LOAD_CUBEMAP[0].sides.windows(6).all(|_| true) && LOAD_CUBEMAP[0].sides[0].suf == "ft");
        assert_eq!(LOAD_CUBEMAP[3].sides[5].suf, "negz");
    }

    #[test]
    fn game_registry_specs_mirror_img_utils() {
        let load_exts: Vec<&str> = LOAD_GAME_SPECS.iter().map(|s| s.ext).collect();
        assert_eq!(load_exts, ["dds", "bmp", "tga", "mip", "mdl", "spr", "lmp", "fnt", "pal"]);
        let hl: Vec<&str> = LOAD_GAME_SPECS
            .iter()
            .filter(|s| s.hint == ImageHint::HL)
            .map(|s| s.ext)
            .collect();
        assert_eq!(hl, ["mdl", "spr", "lmp", "fnt"]);
        assert!(LOAD_GAME_SPECS.iter().all(|s| s.formatstring == "%s%s.%s"));
        assert_eq!(SAVE_GAME_SPECS.iter().map(|s| s.ext).collect::<Vec<_>>(), ["tga", "bmp"]);

        let mut seen: Vec<ImageKind> = Vec::new();
        let load = build_game_load_formats(|kind| {
            seen.push(kind);
            let c: Rc<dyn ImageCodec> = Rc::new(FakeCodec::new("x"));
            c
        });
        assert_eq!(seen.len(), 9);
        assert_eq!(load[4].ext, "mdl");
        assert_eq!(load[4].hint, ImageHint::HL);
        let save = build_game_save_formats(|_kind| {
            let c: Rc<dyn ImageCodec> = Rc::new(FakeCodec::new("x"));
            c
        });
        assert_eq!(save.len(), 2);
        assert!(ImageLibState::offline().is_offline());
    }

    // --- имена/расширения/sniff ---

    #[test]
    fn extension_helpers() {
        assert_eq!(file_extension("a/b/c.tga"), "tga");
        assert_eq!(file_extension("a.b/c"), "");
        assert_eq!(file_extension("noext"), "");
        assert_eq!(file_extension("x."), "");
        assert_eq!(file_extension("img.TGA"), "TGA");
        assert_eq!(strip_extension("a/b/c.tga"), "a/b/c");
        assert_eq!(strip_extension("a.b/c"), "a.b/c");
        assert_eq!(strip_extension("noext"), "noext");
        assert_eq!(format_path("%s%s.%s", "sky", "ft", "tga"), "skyft.tga");
        assert_eq!(format_path("%s%s.%s", "sky", "", "tga"), "sky.tga");
    }

    #[test]
    fn sniff_magic_bmp_dds_only() {
        assert_eq!(sniff_magic(b"BMxxxx"), Some(SniffedFormat::Bmp));
        assert_eq!(sniff_magic(b"DDS xxxx"), Some(SniffedFormat::Dds));
        assert_eq!(sniff_magic(b"\x00\x00\x02\x00tga-no-magic..."), None);
        assert_eq!(sniff_magic(b"B"), None);
        assert_eq!(sniff_magic(b""), None);
        assert_eq!(SniffedFormat::Bmp.ext(), "bmp");
        assert_eq!(SniffedFormat::Dds.kind(), ImageKind::Dds);
    }

    // --- reset / pack ---

    #[test]
    fn reset_clears_fields_but_not_force_flags() {
        let mut st = ImageLibState::default();
        st.width = 5;
        st.flags = IMAGE_CUBEMAP;
        st.rgba = Some(vec![1, 2, 3, 4]);
        st.cubemap = Some(vec![0; 8]);
        st.fog_params = [1, 2, 3, 4];
        st.encode = 7;
        st.force_flags = 9;
        st.cmd_flags = 3;
        st.hint = ImageHint::HL;
        st.reset();
        assert_eq!((st.width, st.height, st.depth, st.num_sides), (0, 0, 0, 0));
        assert_eq!(st.pix_type, PixFormat::Unknown);
        assert_eq!(st.source_type, PixFormat::Unknown);
        assert!(st.rgba.is_none() && st.cubemap.is_none() && st.palette.is_none());
        assert_eq!(st.fog_params, [0; 4]);
        assert_eq!(st.encode, 0);
        // C Image_Reset эти не трогает:
        assert_eq!((st.force_flags, st.cmd_flags, st.hint), (9, 3, ImageHint::HL));
    }

    #[test]
    fn pack_single_and_inconsistent_cubemap() {
        let mut st = ImageLibState::default();
        st.width = 2;
        st.height = 3;
        st.depth = 1;
        st.pix_type = PixFormat::Rgba32;
        st.rgba = Some(vec![9u8; 24]);
        st.size = 24;
        st.fog_params = [4, 3, 2, 1];
        st.encode = 0x1A01;
        st.num_mips = 2;
        let pack = st.pack().unwrap();
        assert_eq!((pack.width, pack.height, pack.depth), (2, 3, 1));
        assert_eq!(pack.buffer.as_deref().unwrap(), &[9u8; 24][..]);
        assert_eq!(pack.size, 24);
        assert_eq!(pack.fog_params, [4, 3, 2, 1]);
        assert_eq!((pack.encode, pack.num_mips), (0x1A01, 2));

        // inconsistencies: cubemap, но сторон != 6
        let mut st2 = ImageLibState::default();
        st2.cubemap = Some(vec![0u8; 12]);
        st2.num_sides = 3;
        st2.size = 4;
        st2.force_flags = 123;
        assert!(st2.pack().is_none());
        assert_eq!(st2.force_flags, 0); // очищен до проверки
        assert!(st2.messages.iter().any(|m| m.contains("inconsistent cubemap pack 3")));
        assert!(st2.cubemap.is_some()); // глобальное состояние не тронуто
    }

    #[test]
    fn pack_cubemap_source_dims_and_size_times_sides() {
        let mut st = ImageLibState::default();
        st.source_width = 8;
        st.source_height = 4;
        st.source_type = PixFormat::Dxt5;
        st.cubemap = Some(vec![1u8; 6 * 16]);
        st.num_sides = 6;
        st.size = 16;
        st.width = 99; // мутированные последней стороной — не используются
        let pack = st.pack().unwrap();
        assert_eq!((pack.width, pack.height, pack.depth), (8, 4, 0));
        assert_eq!(pack.pix_type, PixFormat::Dxt5);
        assert_eq!(pack.size, 96);
        assert!(pack.flags & IMAGE_CUBEMAP != 0);
    }

    // --- загрузка ---

    #[test]
    fn load_known_ext_only_matching_format_and_strips_name() {
        let bmp = Rc::new(FakeCodec::new("bmp"));
        let tga = Rc::new(FakeCodec::new("tga"));
        let mut st = state_with_loads(&[("bmp", bmp.clone()), ("tga", tga.clone())]);
        let mut fs = FakeFs::default();
        fs.files.insert("img.bmp".into(), vec![3u8; 4]);
        fs.files.insert("img.tga".into(), vec![7u8; 4]);
        let tr = IdentitySideTransform;
        let pack = fs_load_image(&mut st, &fs, &tr, "img.tga", None).unwrap();
        assert_eq!(pack.buffer.as_deref().unwrap(), &[7u8; 4][..]);
        assert!(bmp.loads.borrow().is_empty());
        assert_eq!(*tga.loads.borrow(), ["img.tga"]);
        assert!(fs.calls.borrow().iter().all(|(p, g)| p == "img.tga" && *g));
        assert_eq!(pack.width, 1);
    }

    #[test]
    fn load_unknown_ext_anyformat_keeps_full_name() {
        let tga = Rc::new(FakeCodec::new("tga"));
        let mut st = state_with_loads(&[("tga", tga.clone())]);
        let fs = FakeFs::with_file("img.xyz.tga", vec![5u8; 4]);
        let tr = IdentitySideTransform;
        // расширение xyz не в реестре -> имя не режется, путь img.xyz.tga
        let pack = fs_load_image(&mut st, &fs, &tr, "img.xyz", None).unwrap();
        assert_eq!(pack.buffer.as_deref().unwrap(), &[5u8; 4][..]);
        assert_eq!(fs.calls.borrow()[0].0, "img.xyz.tga");
    }

    #[test]
    fn load_no_ext_try_all_in_order() {
        let tga = Rc::new(FakeCodec::new("tga"));
        let bmp = Rc::new(FakeCodec::new("bmp"));
        let mut st = state_with_loads(&[("tga", tga.clone()), ("bmp", bmp.clone())]);
        let fs = FakeFs::with_file("img.bmp", vec![8u8; 4]);
        let pack = fs_load_image(&mut st, &fs, &IdentitySideTransform, "img", None).unwrap();
        assert_eq!(pack.buffer.as_deref().unwrap(), &[8u8; 4][..]);
        let binding = fs.calls.borrow();
        let calls: Vec<&str> = binding.iter().map(|c| c.0.as_str()).collect();
        assert_eq!(calls[..2], ["img.tga", "img.bmp"]);
    }

    #[test]
    fn load_gamedironly_retry_second_pass() {
        let tga = Rc::new(FakeCodec::new("tga"));
        let mut st = state_with_loads(&[("tga", tga.clone())]);
        let fs = FakeFs {
            files: [("img.tga".to_string(), vec![4u8; 4])].into(),
            only_when_not_gamedir: true,
            ..Default::default()
        };
        let pack = fs_load_image(&mut st, &fs, &IdentitySideTransform, "img.tga", None).unwrap();
        assert_eq!(pack.buffer.as_deref().unwrap(), &[4u8; 4][..]);
        assert_eq!(
            *fs.calls.borrow(),
            [("img.tga".to_string(), true), ("img.tga".to_string(), false)]
        );
    }

    #[test]
    fn load_hash_buffer_skips_fs() {
        let tga = Rc::new(FakeCodec::new("tga"));
        let mut st = state_with_loads(&[("tga", tga.clone())]);
        let fs = FakeFs::default();
        let pack = fs_load_image(
            &mut st, &fs, &IdentitySideTransform, "#img.tga", Some(&[7u8; 4]),
        )
        .unwrap();
        assert_eq!(pack.buffer.as_deref().unwrap(), &[7u8; 4][..]);
        assert!(fs.calls.borrow().is_empty());
        assert_eq!(*tga.loads.borrow(), ["#img"]); // extension stripped до goto
    }

    #[test]
    fn load_offline_and_missing_messages_and_force_flags_cleared() {
        let mut st = ImageLibState::offline();
        st.force_flags = 55;
        let fs = FakeFs::default();
        assert!(fs_load_image(&mut st, &fs, &IdentitySideTransform, "img.tga", None).is_none());
        assert_eq!(st.force_flags, 0);
        assert!(st.messages.iter().any(|m| m.contains("imagelib offline")));

        let tga = Rc::new(FakeCodec::new("tga"));
        let mut st = state_with_loads(&[("tga", tga.clone())]);
        st.force_flags = 3;
        assert!(fs_load_image(&mut st, &fs, &IdentitySideTransform, "img.tga", None).is_none());
        assert_eq!(st.force_flags, 0);
        assert!(st.messages.iter().any(|m| m.contains("couldn't load \"img\"")));
    }

    // --- кубы при загрузке ---

    fn sky_fs(missing: Option<&str>) -> FakeFs {
        let mut fs = FakeFs::default();
        for (suf, marker) in [("ft", 1u8), ("bk", 2), ("up", 3), ("dn", 4), ("rt", 5), ("lf", 6)] {
            if missing == Some(suf) {
                continue;
            }
            fs.files.insert(format!("sky{suf}.tga"), vec![marker; 4]);
        }
        fs
    }

    #[test]
    fn load_cubemap_sky_qv1_order_flags_and_pack() {
        let tga = Rc::new(FakeCodec::new("tga"));
        let mut st = state_with_loads(&[("tga", tga.clone())]);
        let fs = sky_fs(None);
        let tr = RecordingTransforms::default();
        let pack = fs_load_image(&mut st, &fs, &tr, "sky", None).unwrap();
        assert_eq!(pack.buffer.as_deref().unwrap(), &[1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 6, 6, 6, 6][..]);
        assert_eq!(pack.size, 24);
        assert_eq!((pack.width, pack.height), (1, 1));
        assert!(pack.flags & IMAGE_CUBEMAP != 0);
        // adjust_flags сторон qv1 именно в порядке C-таблицы
        assert_eq!(
            *tr.flips.borrow(),
            [IMAGE_FLIP_X, IMAGE_FLIP_Y, IMAGE_ROT_90, IMAGE_ROT_90, IMAGE_ROT_90, IMAGE_ROT270]
        );
        assert_eq!(st.side_hint, SideHint::NegY); // последняя сторона lf
    }

    #[test]
    fn load_cubemap_missing_middle_side_black_fill() {
        let tga = Rc::new(FakeCodec::new("tga"));
        let mut st = state_with_loads(&[("tga", tga.clone())]);
        let fs = sky_fs(Some("up"));
        let pack = fs_load_image(&mut st, &fs, &IdentitySideTransform, "sky", None).unwrap();
        let expected: Vec<u8> = [1u8, 2, 0, 4, 5, 6].iter().flat_map(|m| [*m; 4]).collect();
        assert_eq!(pack.buffer.as_deref().unwrap(), &expected[..]);
        assert!(st.messages.iter().any(|m| m.contains("create black image")));
    }

    #[test]
    fn load_cubemap_first_side_missing_is_not_cubemap() {
        let tga = Rc::new(FakeCodec::new("tga"));
        let mut st = state_with_loads(&[("tga", tga.clone())]);
        let fs = FakeFs::default();
        assert!(fs_load_image(&mut st, &fs, &IdentitySideTransform, "sky", None).is_none());
        assert!(st.cubemap.is_none());
        assert_eq!(st.num_sides, 0); // пакет сброшен Image_Reset
    }

    #[test]
    fn add_side_type_mismatch_rejected() {
        let mut st = ImageLibState::default();
        st.cubemap = Some(Vec::new());
        st.source_type = PixFormat::Rgba32;
        st.source_width = 1;
        st.source_height = 1;
        st.pix_type = PixFormat::Bgr24;
        st.rgba = Some(vec![1, 2, 3, 4]);
        assert!(!fs_add_side_to_pack(&mut st, &IdentitySideTransform, "x", 0));
        assert_eq!(st.num_sides, 0);
    }

    // --- сохранение ---

    fn state_with_save(fake: Rc<FakeCodec>, ext: &'static str) -> ImageLibState {
        let codec: Rc<dyn ImageCodec> = fake.clone();
        ImageLibState::with_formats(Vec::new(), vec![SaveFormat::new(codec, ext)])
    }

    #[test]
    fn save_single_and_rejections() {
        let fake = Rc::new(FakeCodec::new("tga"));
        let mut st = state_with_save(fake.clone(), "tga");
        st.force_flags = 7;
        let pix = rgb(vec![1, 2, 3, 4], 0, 4);
        assert!(fs_save_image(&mut st, "out.tga", &pix));
        assert_eq!(st.force_flags, 0);
        assert_eq!(fake.saves.borrow()[0].0, "out.tga");
        assert_eq!(fake.saves.borrow()[0].1, vec![1, 2, 3, 4]);

        // без расширения — anyformat -> всегда false (C)
        assert!(!fs_save_image(&mut st, "out", &pix));
        // расширение не в реестре
        assert!(!fs_save_image(&mut st, "out.bmp", &pix));
        // нет буфера
        let mut no_buf = pix.clone();
        no_buf.buffer = None;
        assert!(!fs_save_image(&mut st, "out.tga", &no_buf));
        assert_eq!(fake.saves.borrow().len(), 1); // кодека не дёргали повторно
    }

    #[test]
    fn save_cubemap_v2_suffixes_and_chunks() {
        let fake = Rc::new(FakeCodec::new("tga"));
        let mut st = state_with_save(fake.clone(), "tga");
        let whole: Vec<u8> = (0..24).collect();
        let pix = rgb(whole, IMAGE_CUBEMAP, 24);
        assert!(fs_save_image(&mut st, "cube.tga", &pix));
        let saves = fake.saves.borrow();
        let names: Vec<&str> = saves.iter().map(|s| s.0.as_str()).collect();
        assert_eq!(names, ["cubepx.tga", "cubenx.tga", "cubepy.tga", "cubeny.tga", "cubepz.tga", "cubenz.tga"]);
        // содержимое сторон — чанки по 4 байта
        assert_eq!(saves[0].1, vec![0, 1, 2, 3]);
        assert_eq!(saves[5].1, vec![20, 21, 22, 23]);
        // pix вызывающего не мутируется (в C указатель/size восстанавливались)
        assert_eq!(pix.size, 24);
        assert_eq!(pix.buffer.as_deref().unwrap().len(), 24);
    }

    #[test]
    fn save_skybox_qv1_suffixes_priority_over_cubemap() {
        let fake = Rc::new(FakeCodec::new("tga"));
        let mut st = state_with_save(fake.clone(), "tga");
        let pix = rgb(vec![0u8; 24], IMAGE_CUBEMAP | IMAGE_SKYBOX, 24);
        assert!(fs_save_image(&mut st, "sky.tga", &pix));
        let names: Vec<String> = fake.saves.borrow().iter().map(|s| s.0.clone()).collect();
        assert_eq!(names, ["skyft.tga", "skybk.tga", "skyup.tga", "skydn.tga", "skyrt.tga", "skylf.tga"]);
    }

    #[test]
    fn save_cubemap_failure_stops_at_side() {
        let mut fake = FakeCodec::new("tga");
        fake.bad_save_substr = "py"; // cubepx, cubenx ок, cubepy — отказ
        let fake = Rc::new(fake);
        let mut st = state_with_save(fake.clone(), "tga");
        st.force_flags = 11;
        let pix = rgb(vec![0u8; 24], IMAGE_CUBEMAP, 24);
        assert!(!fs_save_image(&mut st, "cube.tga", &pix));
        assert_eq!(fake.saves.borrow().len(), 3);
        assert_eq!(st.force_flags, 0);
    }

    // --- копия/свобождение ---

    #[test]
    fn copy_image_palette_sizes_and_deep_copy() {
        let mut indexed = rgb(vec![1, 2, 3], 0, 3);
        indexed.pix_type = PixFormat::Indexed24;
        indexed.palette = Some(vec![9u8; 768]);
        let copy = fs_copy_image(&indexed);
        assert_eq!(copy.palette.as_deref().unwrap().len(), 768);
        assert_eq!(copy.buffer.as_deref().unwrap(), &[1, 2, 3][..]);

        indexed.pix_type = PixFormat::Indexed32;
        indexed.palette = Some(vec![5u8; 100]); // короткая -> паддинг до 1024
        let copy32 = fs_copy_image(&indexed);
        assert_eq!(copy32.palette.as_deref().unwrap().len(), 1024);
        assert_eq!(copy32.palette.as_deref().unwrap()[100], 0);

        // deep copy: мутация оригинала не видна в копии
        let mut orig = rgb(vec![1u8; 4], 0, 4);
        let mut cp = fs_copy_image(&orig);
        orig.buffer.as_mut().unwrap()[0] = 99;
        assert_eq!(cp.buffer.as_deref().unwrap()[0], 1);
        cp.buffer.as_mut().unwrap()[0] = 42;
        assert_eq!(orig.buffer.as_deref().unwrap()[0], 99);

        fs_free_image(Some(cp));
        fs_free_image(None);
    }

    #[test]
    fn identity_transform_resample_rejects_other_sizes() {
        let tr = IdentitySideTransform;
        assert!(tr.resample(&[1, 2, 3, 4], 1, 1, 1, 1, PixFormat::Rgba32).is_some());
        assert!(tr.resample(&[1, 2, 3, 4], 1, 1, 2, 2, PixFormat::Rgba32).is_none());
        let (b, changed) = tr.flip(&[1, 2], &mut 1, &mut 1, PixFormat::Rgba32, IMAGE_FLIP_X).unwrap();
        assert_eq!(b, vec![1, 2]);
        assert!(!changed);
    }
}
