//! Порт `stb_truetype.h` v1.17 (Sean Barrett, public domain / MIT) на Rust.
//!
//! PASS 1. Реально портировано ядро TrueType: разбор заголовка и таблиц
//! (`head`/`hhea`/`hmtx`/`maxp`/`loca`/`kern`/`cmap`/`OS/2`/`name`),
//! cmap форматов 0/4/6/12/13, извлечение контуров `glyf` (простые и
//! составные/compound), метрики, кернинг, flatten кривых, AA-растеризация
//! (собственная точная по покрытию пикселя, не байт-в-байт копия
//! inside `stbtt__rasterize_sorted_edges` v2), SDF, baked/packed атласы,
//! поиск шрифта по имени.
//!
//! CFF/Type2: парсинг индексов/словарей и интерпретатор charstring
//! портированы (без hinting, как в оригинале).
//!
//! Todo-стабов в этом порте нет. Единственное сознательное упрощение —
//! compound-глифы с matching point (в C это TODO/assert; здесь такой
//! компонент пропускается, остальные компоненты продолжают собираться).
//! Подробности и таблица API — в SUMMARY.md.
//!
//! Отличия от C ради безопасности: все чтения из файла защищены от
//! выхода за границы (в C — UB); `FontInfo` заимствует срез данных
//! вместо сырого указателя; глубина рекурсии compound ограничена 32.

#![forbid(unsafe_code)]

// ---------------------------------------------------------------------------
// Константы (enum / #define из заголовка)
// ---------------------------------------------------------------------------

pub const STBTT_MAX_OVERSAMPLE: i32 = 8;

pub const VMOVE: u8 = 1; // STBTT_vmove
pub const VLINE: u8 = 2; // STBTT_vline
pub const VCURVE: u8 = 3; // STBTT_vcurve
pub const VCUBIC: u8 = 4; // STBTT_vcubic

/// `STBTT_POINT_SIZE(x)` — размер в пунктах для PackFontRange(s).
pub fn point_size(x: f32) -> f32 {
    -x
}

pub const MACSTYLE_DONTCARE: i32 = 0;
pub const MACSTYLE_BOLD: i32 = 1;
pub const MACSTYLE_ITALIC: i32 = 2;
pub const MACSTYLE_UNDERSCORE: i32 = 4;
pub const MACSTYLE_NONE: i32 = 8;

pub const PLATFORM_ID_UNICODE: i32 = 0;
pub const PLATFORM_ID_MAC: i32 = 1;
pub const PLATFORM_ID_ISO: i32 = 2;
pub const PLATFORM_ID_MICROSOFT: i32 = 3;

pub const UNICODE_EID_UNICODE_1_0: i32 = 0;
pub const UNICODE_EID_UNICODE_1_1: i32 = 1;
pub const UNICODE_EID_ISO_10646: i32 = 2;
pub const UNICODE_EID_UNICODE_2_0_BMP: i32 = 3;
pub const UNICODE_EID_UNICODE_2_0_FULL: i32 = 4;

pub const MS_EID_SYMBOL: i32 = 0;
pub const MS_EID_UNICODE_BMP: i32 = 1;
pub const MS_EID_SHIFTJIS: i32 = 2;
pub const MS_EID_UNICODE_FULL: i32 = 10;

pub const MS_LANG_ENGLISH: i32 = 0x0409;
pub const MS_LANG_RUSSIAN: i32 = 0x0419;

pub const MAC_EID_ROMAN: i32 = 0;

// ---------------------------------------------------------------------------
// Низкоуровневые big-endian чтения: ttUSHORT/ttSHORT/ttULONG/ttLONG.
// В C это разыменование указателей (UB при битых данных); здесь OOB -> 0.
// ---------------------------------------------------------------------------

#[inline]
pub fn tt_ushort(data: &[u8], off: usize) -> u16 {
    let b0 = data.get(off).copied().unwrap_or(0) as u16;
    let b1 = data.get(off.wrapping_add(1)).copied().unwrap_or(0) as u16;
    (b0 << 8) | b1
}

#[inline]
pub fn tt_short(data: &[u8], off: usize) -> i16 {
    tt_ushort(data, off) as i16
}

#[inline]
pub fn tt_ulong(data: &[u8], off: usize) -> u32 {
    let mut v: u32 = 0;
    for i in 0..4 {
        v = (v << 8) | data.get(off.wrapping_add(i)).copied().unwrap_or(0) as u32;
    }
    v
}

#[inline]
pub fn tt_long(data: &[u8], off: usize) -> i32 {
    tt_ulong(data, off) as i32
}

#[inline]
fn u16_at(data: &[u8], off: i32) -> u16 {
    if off < 0 {
        0
    } else {
        tt_ushort(data, off as usize)
    }
}

#[inline]
fn u8_at(data: &[u8], off: i32) -> u8 {
    if off < 0 {
        0
    } else {
        data.get(off as usize).copied().unwrap_or(0)
    }
}

// ---------------------------------------------------------------------------
// stbtt__buf — курсорный доступ к куску данных (CFF-парсер).
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Buf<'a> {
    pub data: &'a [u8],
    pub cursor: usize,
    pub size: usize,
}

impl<'a> Buf<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Buf {
            data,
            cursor: 0,
            size: data.len(),
        }
    }

    pub fn empty() -> Self {
        Buf {
            data: &[],
            cursor: 0,
            size: 0,
        }
    }

    /// `stbtt__new_buf(p, size)`: size зажат границами имеющегося среза.
    pub fn new_buf(data: &'a [u8], size: usize) -> Self {
        Buf {
            data,
            cursor: 0,
            size: size.min(data.len()),
        }
    }

    pub fn buf_range(&self, o: i32, s: i32) -> Buf<'a> {
        if o < 0 || s < 0 || o as usize > self.size || s as usize > self.size - o as usize {
            return Buf::empty();
        }
        Buf {
            data: &self.data[o as usize..],
            cursor: 0,
            size: s as usize,
        }
    }

    pub fn get8(&mut self) -> u8 {
        if self.cursor >= self.size {
            return 0;
        }
        let v = self.data.get(self.cursor).copied().unwrap_or(0);
        self.cursor += 1;
        v
    }

    pub fn peek8(&self) -> u8 {
        if self.cursor >= self.size {
            0
        } else {
            self.data.get(self.cursor).copied().unwrap_or(0)
        }
    }

    pub fn seek(&mut self, o: i32) {
        if o < 0 || o as usize > self.size {
            self.cursor = self.size;
        } else {
            self.cursor = o as usize;
        }
    }

    pub fn skip(&mut self, o: i32) {
        let n = self.cursor as i64 + o as i64;
        if n < 0 || n > self.size as i64 {
            self.cursor = self.size;
        } else {
            self.cursor = n as usize;
        }
    }

    pub fn get(&mut self, n: u32) -> u32 {
        let mut v: u32 = 0;
        for _ in 0..n.min(4) {
            v = (v << 8) | self.get8() as u32;
        }
        v
    }

    pub fn get16(&mut self) -> u32 {
        self.get(2)
    }

    pub fn get32(&mut self) -> u32 {
        self.get(4)
    }
}

// --- CFF helper-ы (парсинг, без интерпретатора charstring) ----------------

pub fn cff_get_index<'a>(b: &mut Buf<'a>) -> Buf<'a> {
    let start = b.cursor as i32;
    let count = b.get16();
    if count != 0 {
        let offsize = b.get8() as i32;
        if offsize >= 1 && offsize <= 4 {
            b.skip(offsize * count as i32);
            let last = b.get(offsize as u32) as i32;
            b.skip(last - 1);
        }
    }
    b.buf_range(start, b.cursor as i32 - start)
}

pub fn cff_int(b: &mut Buf) -> u32 {
    let b0 = b.get8() as i32;
    match b0 {
        32..=246 => (b0 - 139) as u32,
        247..=250 => ((b0 - 247) * 256 + b.get8() as i32 + 108) as u32,
        251..=254 => (-(b0 - 251) * 256 - b.get8() as i32 - 108) as u32,
        28 => b.get16(),
        29 => b.get32(),
        _ => 0, // в C: STBTT_assert(0)
    }
}

pub fn cff_skip_operand(b: &mut Buf) {
    let b0 = b.peek8();
    if b0 == 30 {
        b.skip(1);
        while b.cursor < b.size {
            let v = b.get8();
            if (v & 0xF) == 0xF || (v >> 4) == 0xF {
                break;
            }
        }
    } else {
        let _ = cff_int(b);
    }
}

pub fn dict_get<'a>(b: &mut Buf<'a>, key: i32) -> Buf<'a> {
    b.seek(0);
    while b.cursor < b.size {
        let start = b.cursor as i32;
        while b.peek8() >= 28 {
            let before = b.cursor;
            cff_skip_operand(b);
            if b.cursor == before {
                break; // защита от зацикливания на битых данных
            }
        }
        let end = b.cursor as i32;
        let mut op = b.get8() as i32;
        if op == 12 {
            op = b.get8() as i32 | 0x100;
        }
        if op == key {
            return b.buf_range(start, end - start);
        }
    }
    Buf::empty()
}

/// Как `stbtt__dict_get_ints`, но отсутствующие значения остаются дефолтами.
pub fn dict_get_ints(b: &mut Buf, key: i32, defaults: &[u32]) -> Vec<u32> {
    let mut out: Vec<u32> = defaults.to_vec();
    let mut operands = dict_get(b, key);
    for slot in out.iter_mut() {
        if operands.cursor >= operands.size {
            break;
        }
        *slot = cff_int(&mut operands);
    }
    out
}

pub fn cff_index_count(b: &mut Buf) -> usize {
    b.seek(0);
    b.get16() as usize
}

pub fn cff_index_get<'a>(mut b: Buf<'a>, i: usize) -> Buf<'a> {
    b.seek(0);
    let count = b.get16() as usize;
    let offsize = b.get8() as i32;
    if offsize < 1 || offsize > 4 || i >= count {
        return Buf::empty();
    }
    b.skip(i as i32 * offsize);
    let start = b.get(offsize as u32) as i32;
    let end = b.get(offsize as u32) as i32;
    let base = 2 + (count as i32 + 1) * offsize;
    b.buf_range(base + start, end - start)
}

fn get_subrs<'a>(cff: Buf<'a>, fontdict: Buf<'a>) -> Buf<'a> {
    let mut fd = fontdict;
    let private_loc = dict_get_ints(&mut fd, 18, &[0, 0]);
    if private_loc[1] == 0 || private_loc[0] == 0 {
        return Buf::empty();
    }
    let mut cff_m = cff;
    let mut pdict = cff_m.buf_range(private_loc[1] as i32, private_loc[0] as i32);
    let subrsoff = dict_get_ints(&mut pdict, 19, &[0])[0];
    if subrsoff == 0 {
        return Buf::empty();
    }
    cff_m.seek(private_loc[1] as i32 + subrsoff as i32);
    cff_get_index(&mut cff_m)
}

/// Нужен будущему интерпретатору charstring (callsubr); пока ворнинг глушим.
#[allow(dead_code)]
fn get_subr<'a>(mut idx: Buf<'a>, n: i32) -> Buf<'a> {
    let count = cff_index_count(&mut idx) as i32;
    let bias: i32 = if count >= 33900 {
        32768
    } else if count >= 1240 {
        1131
    } else {
        107
    };
    let n = n + bias;
    if n < 0 || n >= count {
        return Buf::empty();
    }
    cff_index_get(idx, n as usize)
}

// ---------------------------------------------------------------------------
// Поиск таблиц, TTC
// ---------------------------------------------------------------------------

fn tag_eq(data: &[u8], off: usize, tag: &[u8; 4]) -> bool {
    data.get(off..off + 4) == Some(&tag[..])
}

/// `stbtt__isfont`
pub fn is_font(data: &[u8]) -> bool {
    is_font_at(data, 0)
}

fn is_font_at(data: &[u8], off: usize) -> bool {
    if data.len() < off + 4 {
        return false;
    }
    tag_eq(data, off, b"1\0\0\0")
        || tag_eq(data, off, b"typ1")
        || tag_eq(data, off, b"OTTO")
        || tag_eq(data, off, b"\0\x01\0\0")
        || tag_eq(data, off, b"true")
}

/// `stbtt__find_table`: смещение таблицы от начала файла, 0 если нет.
pub fn find_table(data: &[u8], fontstart: u32, tag: &[u8; 4]) -> u32 {
    let fs = fontstart as usize;
    let num_tables = tt_ushort(data, fs + 4) as usize;
    let tabledir = fs + 12;
    for i in 0..num_tables {
        let loc = tabledir + 16 * i;
        if tag_eq(data, loc, tag) {
            return tt_ulong(data, loc + 8);
        }
    }
    0
}

/// `stbtt_GetFontOffsetForIndex`
pub fn get_font_offset_for_index(data: &[u8], index: i32) -> i32 {
    if is_font(data) {
        return if index == 0 { 0 } else { -1 };
    }
    if tag_eq(data, 0, b"ttcf") {
        let ver = tt_ulong(data, 4);
        if ver == 0x0001_0000 || ver == 0x0002_0000 {
            let n = tt_long(data, 8);
            if index < 0 || index >= n {
                return -1;
            }
            return tt_ulong(data, 12 + index as usize * 4) as i32;
        }
    }
    -1
}

/// `stbtt_GetNumberOfFonts`
pub fn get_number_of_fonts(data: &[u8]) -> i32 {
    if is_font(data) {
        return 1;
    }
    if tag_eq(data, 0, b"ttcf") {
        let ver = tt_ulong(data, 4);
        if ver == 0x0001_0000 || ver == 0x0002_0000 {
            return tt_long(data, 8);
        }
    }
    0
}

// ---------------------------------------------------------------------------
// Вершина контура
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vertex {
    pub x: i16,
    pub y: i16,
    pub cx: i16,
    pub cy: i16,
    pub cx1: i16,
    pub cy1: i16,
    pub ty: u8,
    pub padding: u8,
}

impl Vertex {
    /// `stbtt_setvertex`
    pub fn new(ty: u8, x: i32, y: i32, cx: i32, cy: i32) -> Self {
        Vertex {
            x: x as i16,
            y: y as i16,
            cx: cx as i16,
            cy: cy as i16,
            cx1: 0,
            cy1: 0,
            ty,
            padding: 0,
        }
    }
}

pub type BBox = (i32, i32, i32, i32); // (x0, y0, x1, y1)

// ---------------------------------------------------------------------------
// stbtt_fontinfo
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct FontInfo<'a> {
    pub data: &'a [u8],
    pub fontstart: i32,
    pub num_glyphs: i32,
    pub loca: i32,
    pub head: i32,
    pub glyf: i32,
    pub hhea: i32,
    pub hmtx: i32,
    pub kern: i32,
    pub index_map: i32,
    pub index_to_loc_format: i32,
    // CFF (только для OTTO/CFF; у TT все пустые)
    pub cff: Buf<'a>,
    pub charstrings: Buf<'a>,
    pub gsubrs: Buf<'a>,
    pub subrs: Buf<'a>,
    pub fontdicts: Buf<'a>,
    pub fdselect: Buf<'a>,
}

/// `stbtt_InitFont`
pub fn init_font<'a>(data: &'a [u8], offset: i32) -> Option<FontInfo<'a>> {
    FontInfo::new(data, offset)
}

impl<'a> FontInfo<'a> {
    pub fn new(data: &'a [u8], fontstart: i32) -> Option<FontInfo<'a>> {
        let fs = fontstart.max(0) as u32;
        let cmap = find_table(data, fs, b"cmap");
        let loca = find_table(data, fs, b"loca") as i32;
        let head = find_table(data, fs, b"head") as i32;
        let glyf = find_table(data, fs, b"glyf") as i32;
        let hhea = find_table(data, fs, b"hhea") as i32;
        let hmtx = find_table(data, fs, b"hmtx") as i32;
        let kern = find_table(data, fs, b"kern") as i32;

        if cmap == 0 || head == 0 || hhea == 0 || hmtx == 0 {
            return None;
        }

        let mut info = FontInfo {
            data,
            fontstart,
            num_glyphs: 0,
            loca,
            head,
            glyf,
            hhea,
            hmtx,
            kern,
            index_map: 0,
            index_to_loc_format: 0,
            cff: Buf::empty(),
            charstrings: Buf::empty(),
            gsubrs: Buf::empty(),
            subrs: Buf::empty(),
            fontdicts: Buf::empty(),
            fdselect: Buf::empty(),
        };

        if glyf != 0 {
            if loca == 0 {
                return None;
            }
        } else {
            // --- CFF / Type2 (OTF): парсинг заголовка/индексов/словарей ---
            let cff_off = find_table(data, fs, b"CFF ");
            if cff_off == 0 || cff_off as usize >= data.len() {
                return None;
            }
            // В C: new_buf(data+cff, 512MB); здесь срез обрезан концом файла.
            let cff_buf =
                Buf::new_buf(&data[cff_off as usize..], 512 * 1024 * 1024);
            let mut b = cff_buf;
            b.skip(2);
            let hdrsize = b.get8() as i32;
            b.seek(hdrsize);
            let _ = cff_get_index(&mut b); // name INDEX
            let topdictidx = cff_get_index(&mut b);
            let mut topdict = cff_index_get(topdictidx, 0);
            let _ = cff_get_index(&mut b); // string INDEX
            info.gsubrs = cff_get_index(&mut b);

            let charstrings_off = dict_get_ints(&mut topdict, 17, &[0])[0];
            let cstype = dict_get_ints(&mut topdict, 0x100 | 6, &[2])[0];
            let fdarrayoff = dict_get_ints(&mut topdict, 0x100 | 36, &[0])[0];
            let fdselectoff = dict_get_ints(&mut topdict, 0x100 | 37, &[0])[0];
            info.subrs = get_subrs(b, topdict);

            if cstype != 2 || charstrings_off == 0 {
                return None;
            }
            if fdarrayoff != 0 {
                if fdselectoff == 0 {
                    return None;
                }
                let mut bb = b;
                bb.seek(fdarrayoff as i32);
                info.fontdicts = cff_get_index(&mut bb);
                let remain = bb.size as i32 - fdselectoff as i32;
                info.fdselect = bb.buf_range(fdselectoff as i32, remain);
            }
            b.seek(charstrings_off as i32);
            info.charstrings = cff_get_index(&mut b);
            info.cff = cff_buf;
        }

        let t = find_table(data, fs, b"maxp");
        info.num_glyphs = if t != 0 {
            tt_ushort(data, t as usize + 4) as i32
        } else {
            0xffff
        };

        // Выбор cmap-подтаблицы: цикл идёт по всем записям, поздние
        // подходящие перезаписывают ранние (как в C).
        let num_tables = u16_at(data, cmap as i32 + 2) as i32;
        info.index_map = 0;
        for i in 0..num_tables {
            let rec = cmap as i32 + 4 + 8 * i;
            match u16_at(data, rec) as i32 {
                PLATFORM_ID_MICROSOFT => match u16_at(data, rec + 2) as i32 {
                    MS_EID_UNICODE_BMP | MS_EID_UNICODE_FULL => {
                        info.index_map = cmap as i32 + tt_ulong(data, (rec + 4) as usize) as i32;
                    }
                    _ => {}
                },
                PLATFORM_ID_UNICODE => {
                    info.index_map = cmap as i32 + tt_ulong(data, (rec + 4) as usize) as i32;
                }
                _ => {}
            }
        }
        if info.index_map == 0 {
            return None;
        }

        info.index_to_loc_format = u16_at(data, info.head + 50) as i32;
        Some(info)
    }

    #[inline]
    fn u16o(&self, off: i32) -> u16 {
        u16_at(self.data, off)
    }
    #[inline]
    fn i16o(&self, off: i32) -> i16 {
        self.u16o(off) as i16
    }
    #[inline]
    fn u32o(&self, off: i32) -> u32 {
        if off < 0 {
            0
        } else {
            tt_ulong(self.data, off as usize)
        }
    }
    #[inline]
    fn u8o(&self, off: i32) -> u8 {
        u8_at(self.data, off)
    }

    // -- cmap ---------------------------------------------------------------

    /// `stbtt_FindGlyphIndex`. Форматы 0, 4, 6, 12, 13; формат 2 -> 0
    /// (в C там assert/TODO для CJK high-byte mapping).
    pub fn find_glyph_index(&self, codepoint: i32) -> i32 {
        let m = self.index_map;
        let format = self.u16o(m);
        match format {
            0 => {
                let bytes = self.u16o(m + 2) as i32;
                if bytes >= 6 && codepoint >= 0 && codepoint < bytes - 6 {
                    self.u8o(m + 6 + codepoint) as i32
                } else {
                    0
                }
            }
            6 => {
                let first = self.u16o(m + 6) as i32;
                let count = self.u16o(m + 8) as i32;
                if codepoint >= first && codepoint < first + count {
                    self.u16o(m + 10 + (codepoint - first) * 2) as i32
                } else {
                    0
                }
            }
            2 => 0,
            4 => {
                let segcount = (self.u16o(m + 6) >> 1) as i32;
                let mut search_range = (self.u16o(m + 8) >> 1) as i32;
                let mut entry_selector = self.u16o(m + 10) as i32;
                let range_shift = (self.u16o(m + 12) >> 1) as i32;
                let end_count = m + 14;
                let mut search = end_count;
                if codepoint > 0xffff {
                    return 0;
                }
                if codepoint >= self.u16o(search + range_shift * 2) as i32 {
                    search += range_shift * 2;
                }
                search -= 2;
                while entry_selector != 0 {
                    search_range >>= 1;
                    let end = self.u16o(search + search_range * 2) as i32;
                    if codepoint > end {
                        search += search_range * 2;
                    }
                    entry_selector -= 1;
                }
                search += 2;
                let item = (search - end_count) >> 1;
                let start = self.u16o(m + 14 + segcount * 2 + 2 + 2 * item) as i32;
                if codepoint < start {
                    return 0;
                }
                let offset = self.u16o(m + 14 + segcount * 6 + 2 + 2 * item);
                if offset == 0 {
                    let delta = self.i16o(m + 14 + segcount * 4 + 2 + 2 * item) as i32;
                    return (codepoint + delta) as u16 as i32;
                }
                let pos = offset as i32 + (codepoint - start) * 2 + m + 14 + segcount * 6 + 2 + 2 * item;
                self.u16o(pos) as i32
            }
            12 | 13 => {
                let ngroups = self.u32o(m + 12) as i32;
                let (mut low, mut high) = (0i32, ngroups);
                while low < high {
                    let mid = low + ((high - low) >> 1);
                    let base = m + 16 + mid * 12;
                    let start_char = self.u32o(base) as i32;
                    let end_char = self.u32o(base + 4) as i32;
                    if codepoint < start_char {
                        high = mid;
                    } else if codepoint > end_char {
                        low = mid + 1;
                    } else {
                        let start_glyph = self.u32o(base + 8) as i32;
                        return if format == 12 {
                            start_glyph + (codepoint - start_char)
                        } else {
                            start_glyph
                        };
                    }
                }
                0
            }
            _ => 0,
        }
    }

    // -- glyf смещение -------------------------------------------------------

    fn get_glyf_offset(&self, glyph_index: i32) -> i32 {
        if glyph_index < 0 || glyph_index >= self.num_glyphs {
            return -1;
        }
        if self.index_to_loc_format >= 2 {
            return -1;
        }
        let (g1, g2) = if self.index_to_loc_format == 0 {
            (
                self.glyf + self.u16o(self.loca + glyph_index * 2) as i32 * 2,
                self.glyf + self.u16o(self.loca + glyph_index * 2 + 2) as i32 * 2,
            )
        } else {
            (
                self.glyf + self.u32o(self.loca + glyph_index * 4) as i32,
                self.glyf + self.u32o(self.loca + glyph_index * 4 + 4) as i32,
            )
        };
        if g1 == g2 {
            -1
        } else {
            g1
        }
    }

    /// `stbtt_GetGlyphBox` -> None если глиф пуст/отсутствует.
    /// Для CFF вызывает todo-стаб (см. SUMMARY).
    pub fn glyph_box(&self, glyph_index: i32) -> Option<BBox> {
        if self.cff.size != 0 {
            // В C GetGlyphBox для CFF возвращает 1 всегда (bbox может быть нулями)
            return Some(self.get_glyph_info_t2(glyph_index).0);
        }
        let g = self.get_glyf_offset(glyph_index);
        if g < 0 {
            return None;
        }
        Some((
            self.i16o(g + 2) as i32,
            self.i16o(g + 4) as i32,
            self.i16o(g + 6) as i32,
            self.i16o(g + 8) as i32,
        ))
    }

    pub fn codepoint_box(&self, codepoint: i32) -> Option<BBox> {
        self.glyph_box(self.find_glyph_index(codepoint))
    }

    /// `stbtt_IsGlyphEmpty` (1 = пусто)
    pub fn is_glyph_empty(&self, glyph_index: i32) -> bool {
        if self.cff.size != 0 {
            return self.get_glyph_info_t2_count(glyph_index) == 0;
        }
        let g = self.get_glyf_offset(glyph_index);
        if g < 0 {
            return true;
        }
        self.i16o(g) == 0
    }

    // -- Форма глифа (TT) ----------------------------------------------------

    /// `stbtt_GetGlyphShapeTT` + compound. Возвращает Vec вершин.
    pub fn glyph_shape_tt(&self, glyph_index: i32) -> Vec<Vertex> {
        self.glyph_shape_tt_depth(glyph_index, 0)
    }

    fn glyph_shape_tt_depth(&self, glyph_index: i32, depth: u32) -> Vec<Vertex> {
        if depth > 32 {
            return Vec::new(); // защита от самозамкнутых compound (в C рекурсия без лимита)
        }
        let g = self.get_glyf_offset(glyph_index);
        if g < 0 {
            return Vec::new();
        }
        let data = self.data;
        let number_of_contours = self.i16o(g);

        if number_of_contours > 0 {
            let nc = number_of_contours as usize;
            let end_pts = g + 10;
            let ins = self.u16o(g + 10 + nc as i32 * 2) as usize;
            let n = 1 + self.u16o(end_pts + nc as i32 * 2 - 2) as usize;
            let mut points = (g + 10 + nc as i32 * 2 + 2 + ins as i32).max(0) as usize;

            #[derive(Clone, Copy, Default)]
            struct Raw {
                flags: u8,
                x: i32,
                y: i32,
            }
            let mut raw: Vec<Raw> = vec![Raw::default(); n];

            // Флаги (с повторами: бит 8)
            let mut flags: u8 = 0;
            let mut flagcount: i32 = 0;
            for i in 0..n {
                if flagcount == 0 {
                    flags = data.get(points).copied().unwrap_or(0);
                    points += 1;
                    if flags & 8 != 0 {
                        flagcount = data.get(points).copied().unwrap_or(0) as i32;
                        points += 1;
                    }
                } else {
                    flagcount -= 1;
                }
                raw[i].flags = flags;
            }

            // X-дельты
            let mut x: i32 = 0;
            for i in 0..n {
                let f = raw[i].flags;
                if f & 2 != 0 {
                    let dx = data.get(points).copied().unwrap_or(0) as i32;
                    points += 1;
                    x += if f & 16 != 0 { dx } else { -dx };
                } else if f & 16 == 0 {
                    x += tt_short(data, points) as i32;
                    points += 2;
                }
                raw[i].x = x;
            }
            // Y-дельты
            let mut y: i32 = 0;
            for i in 0..n {
                let f = raw[i].flags;
                if f & 4 != 0 {
                    let dy = data.get(points).copied().unwrap_or(0) as i32;
                    points += 1;
                    y += if f & 32 != 0 { dy } else { -dy };
                } else if f & 32 == 0 {
                    y += tt_short(data, points) as i32;
                    points += 2;
                }
                raw[i].y = y;
            }

            // Конверсия к формату stbtt_vertex (on/off-curve логика как в C)
            let mut vertices: Vec<Vertex> = Vec::with_capacity(n + 2 * nc);
            let (mut sx, mut sy, mut cx, mut cy, mut scx, mut scy) = (0i32, 0i32, 0i32, 0i32, 0i32, 0i32);
            let mut was_off = false;
            let mut start_off = false;
            let mut next_move: i32 = 0;
            let mut j: usize = 0;
            let mut i: usize = 0;
            while i < n {
                let f = raw[i].flags;
                let (px, py) = (raw[i].x, raw[i].y);
                if next_move == i as i32 {
                    if i != 0 {
                        close_shape(&mut vertices, was_off, start_off, sx, sy, scx, scy, cx, cy);
                    }
                    start_off = f & 1 == 0;
                    if start_off {
                        scx = px;
                        scy = py;
                        if i + 1 >= n {
                            sx = px; // защита от битых данных (в C — доступ за грань)
                            sy = py;
                        } else if raw[i + 1].flags & 1 == 0 {
                            sx = (px + raw[i + 1].x) >> 1;
                            sy = (py + raw[i + 1].y) >> 1;
                        } else {
                            sx = raw[i + 1].x;
                            sy = raw[i + 1].y;
                            i += 1; // точка i+1 использована как старт
                        }
                    } else {
                        sx = px;
                        sy = py;
                    }
                    vertices.push(Vertex::new(VMOVE, sx, sy, 0, 0));
                    was_off = false;
                    next_move = 1 + self.u16o(end_pts + j as i32 * 2) as i32;
                    j += 1;
                } else if f & 1 == 0 {
                    if was_off {
                        vertices.push(Vertex::new(VCURVE, (cx + px) >> 1, (cy + py) >> 1, cx, cy));
                    }
                    cx = px;
                    cy = py;
                    was_off = true;
                } else {
                    if was_off {
                        vertices.push(Vertex::new(VCURVE, px, py, cx, cy));
                    } else {
                        vertices.push(Vertex::new(VLINE, px, py, 0, 0));
                    }
                    was_off = false;
                }
                i += 1;
            }
            close_shape(&mut vertices, was_off, start_off, sx, sy, scx, scy, cx, cy);
            vertices
        } else if number_of_contours == -1 {
            // Compound shape — арифметика трансформации как в C
            // (включая повторное умножение на m/n, как в оригинале).
            let mut comp = (g + 10).max(0) as usize;
            let mut vertices: Vec<Vertex> = Vec::new();
            loop {
                if comp + 4 > data.len() {
                    break;
                }
                let flags = tt_ushort(data, comp);
                comp += 2;
                let gidx = tt_ushort(data, comp);
                comp += 2;
                let mut mtx: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
                let mut matching_point = false;
                if flags & 2 != 0 {
                    // XY values
                    if flags & 1 != 0 {
                        mtx[4] = tt_short(data, comp) as f32;
                        comp += 2;
                        mtx[5] = tt_short(data, comp) as f32;
                        comp += 2;
                    } else {
                        mtx[4] = data.get(comp).copied().unwrap_or(0) as i8 as f32;
                        comp += 1;
                        mtx[5] = data.get(comp).copied().unwrap_or(0) as i8 as f32;
                        comp += 1;
                    }
                } else {
                    // Matching point: в C — TODO/assert, координат нет.
                    // Пропускаем аргументы (номера точек) и сам компонент,
                    // но курсор двигаем корректно и остальные компоненты
                    // собираем (см. SUMMARY).
                    matching_point = true;
                    if flags & 1 != 0 {
                        comp += 4;
                    } else {
                        comp += 2;
                    }
                }
                if flags & (1 << 3) != 0 {
                    let s = tt_short(data, comp) as f32 / 16384.0;
                    comp += 2;
                    mtx[0] = s;
                    mtx[3] = s;
                    mtx[1] = 0.0;
                    mtx[2] = 0.0;
                } else if flags & (1 << 6) != 0 {
                    mtx[0] = tt_short(data, comp) as f32 / 16384.0;
                    comp += 2;
                    mtx[1] = 0.0;
                    mtx[2] = 0.0;
                    mtx[3] = tt_short(data, comp) as f32 / 16384.0;
                    comp += 2;
                } else if flags & (1 << 7) != 0 {
                    mtx[0] = tt_short(data, comp) as f32 / 16384.0;
                    comp += 2;
                    mtx[1] = tt_short(data, comp) as f32 / 16384.0;
                    comp += 2;
                    mtx[2] = tt_short(data, comp) as f32 / 16384.0;
                    comp += 2;
                    mtx[3] = tt_short(data, comp) as f32 / 16384.0;
                    comp += 2;
                }
                let m = (mtx[0] * mtx[0] + mtx[1] * mtx[1]).sqrt();
                let n = (mtx[2] * mtx[2] + mtx[3] * mtx[3]).sqrt();
                let mut comp_verts = if matching_point {
                    Vec::new()
                } else {
                    self.glyph_shape_tt_depth(gidx as i32, depth + 1)
                };
                for v in comp_verts.iter_mut() {
                    let (vx, vy) = (v.x as i32, v.y as i32);
                    v.x = (m * (mtx[0] * vx as f32 + mtx[2] * vy as f32 + mtx[4])) as i16;
                    v.y = (n * (mtx[1] * vx as f32 + mtx[3] * vy as f32 + mtx[5])) as i16;
                    let (vcx, vcy) = (v.cx as i32, v.cy as i32);
                    v.cx = (m * (mtx[0] * vcx as f32 + mtx[2] * vcy as f32 + mtx[4])) as i16;
                    v.cy = (n * (mtx[1] * vcx as f32 + mtx[3] * vcy as f32 + mtx[5])) as i16;
                }
                vertices.extend_from_slice(&comp_verts);
                if flags & (1 << 5) == 0 {
                    break;
                }
            }
            vertices
        } else {
            Vec::new()
        }
    }

    /// `stbtt__cid_get_glyph_subrs`: fdselect формат 0/3 -> subrs - FD.
    /// (В C при fdselector==-1 результат new_buf выбрасывается; здесь пусто.)
    #[allow(dead_code)]
    fn cid_get_glyph_subrs(&self, glyph_index: i32) -> Buf<'a> {
        let mut fdselect = self.fdselect;
        fdselect.seek(0);
        let fmt = fdselect.get8();
        let mut fdselector: i32 = -1;
        if fmt == 0 {
            fdselect.skip(glyph_index);
            fdselector = fdselect.get8() as i32;
        } else if fmt == 3 {
            let nranges = fdselect.get16() as i32;
            let mut start = fdselect.get16() as i32;
            for _ in 0..nranges {
                let v = fdselect.get8() as i32;
                let end = fdselect.get16() as i32;
                if glyph_index >= start && glyph_index < end {
                    fdselector = v;
                    break;
                }
                start = end;
            }
        }
        if fdselector == -1 {
            return Buf::empty();
        }
        get_subrs(self.cff, cff_index_get(self.fontdicts, fdselector as usize))
    }

    /// `stbtt__GetGlyphInfoT2` -> (bbox, num_vertices). При ошибке
    /// интерпретатора bbox нулевой и count 0 (как в C).
    fn get_glyph_info_t2(&self, glyph_index: i32) -> (BBox, i32) {
        let mut c = CsCtx::init(true);
        let r = run_charstring(self, glyph_index, &mut c);
        let bbox = if r {
            (c.min_x, c.min_y, c.max_x, c.max_y)
        } else {
            (0, 0, 0, 0)
        };
        (bbox, if r { c.num_vertices as i32 } else { 0 })
    }

    fn get_glyph_info_t2_count(&self, glyph_index: i32) -> i32 {
        self.get_glyph_info_t2(glyph_index).1
    }

    /// `stbtt__GetGlyphShapeT2`: charstring гоняется дважды (count, output).
    pub fn glyph_shape_t2(&self, glyph_index: i32) -> Vec<Vertex> {
        let mut count_ctx = CsCtx::init(true);
        if !run_charstring(self, glyph_index, &mut count_ctx) {
            return Vec::new();
        }
        let mut output_ctx = CsCtx::init(false);
        if run_charstring(self, glyph_index, &mut output_ctx) {
            debug_assert_eq!(output_ctx.num_vertices, count_ctx.num_vertices);
            output_ctx.vertices
        } else {
            Vec::new()
        }
    }

    /// `stbtt_GetGlyphShape`: TT и CFF/Type2 — обе ветки настоящие.
    pub fn glyph_shape(&self, glyph_index: i32) -> Vec<Vertex> {
        if self.cff.size == 0 {
            self.glyph_shape_tt(glyph_index)
        } else {
            self.glyph_shape_t2(glyph_index)
        }
    }

    pub fn codepoint_shape(&self, codepoint: i32) -> Vec<Vertex> {
        self.glyph_shape(self.find_glyph_index(codepoint))
    }

    // -- Метрики --------------------------------------------------------------

    /// `stbtt_GetGlyphHMetrics` -> (advanceWidth, leftSideBearing)
    pub fn glyph_h_metrics(&self, glyph_index: i32) -> (i32, i32) {
        if glyph_index < 0 {
            return (0, 0);
        }
        let num_long = self.u16o(self.hhea + 34) as i32;
        if num_long <= 0 {
            return (0, 0); // в C при 0 — чтение hmtx-4; защита
        }
        if glyph_index < num_long {
            (
                self.i16o(self.hmtx + 4 * glyph_index) as i32,
                self.i16o(self.hmtx + 4 * glyph_index + 2) as i32,
            )
        } else {
            (
                self.i16o(self.hmtx + 4 * (num_long - 1)) as i32,
                self.i16o(self.hmtx + 4 * num_long + 2 * (glyph_index - num_long)) as i32,
            )
        }
    }

    pub fn codepoint_h_metrics(&self, codepoint: i32) -> (i32, i32) {
        self.glyph_h_metrics(self.find_glyph_index(codepoint))
    }

    /// `stbtt_GetGlyphKernAdvance`: только первая kern-подтаблица,
    /// horizontal (coverage==1), формат 0, бинарный поиск — как в C.
    pub fn glyph_kern_advance(&self, glyph1: i32, glyph2: i32) -> i32 {
        if self.kern == 0 {
            return 0;
        }
        let data = self.kern;
        if self.u16o(data + 2) < 1 {
            return 0;
        }
        if self.u16o(data + 8) != 1 {
            return 0;
        }
        let mut l: i32 = 0;
        let mut r: i32 = self.u16o(data + 10) as i32 - 1;
        let needle: u32 = ((glyph1 as u32) << 16) | (glyph2 as u32);
        while l <= r {
            let m = (l + r) >> 1;
            let straw = self.u32o(data + 18 + m * 6);
            if needle < straw {
                r = m - 1;
            } else if needle > straw {
                l = m + 1;
            } else {
                return self.i16o(data + 22 + m * 6) as i32;
            }
        }
        0
    }

    pub fn codepoint_kern_advance(&self, ch1: i32, ch2: i32) -> i32 {
        if self.kern == 0 {
            return 0;
        }
        self.glyph_kern_advance(self.find_glyph_index(ch1), self.find_glyph_index(ch2))
    }

    /// `stbtt_GetFontVMetrics` -> (ascent, descent, lineGap)
    pub fn font_v_metrics(&self) -> (i32, i32, i32) {
        (
            self.i16o(self.hhea + 4) as i32,
            self.i16o(self.hhea + 6) as i32,
            self.i16o(self.hhea + 8) as i32,
        )
    }

    /// `stbtt_GetFontVMetricsOS2` -> Some((typoAscent, typoDescent, typoLineGap))
    pub fn font_v_metrics_os2(&self) -> Option<(i32, i32, i32)> {
        let tab = find_table(self.data, self.fontstart.max(0) as u32, b"OS/2") as i32;
        if tab == 0 {
            return None;
        }
        Some((
            self.i16o(tab + 68) as i32,
            self.i16o(tab + 70) as i32,
            self.i16o(tab + 72) as i32,
        ))
    }

    /// `stbtt_GetFontBoundingBox` (head+36..42)
    pub fn font_bounding_box(&self) -> BBox {
        (
            self.i16o(self.head + 36) as i32,
            self.i16o(self.head + 38) as i32,
            self.i16o(self.head + 40) as i32,
            self.i16o(self.head + 42) as i32,
        )
    }

    /// `stbtt_ScaleForPixelHeight`
    pub fn scale_for_pixel_height(&self, pixels: f32) -> f32 {
        let fheight = self.i16o(self.hhea + 4) as i32 - self.i16o(self.hhea + 6) as i32;
        pixels / fheight as f32
    }

    /// `stbtt_ScaleForMappingEmToPixels`
    pub fn scale_for_mapping_em_to_pixels(&self, pixels: f32) -> f32 {
        let units_per_em = self.u16o(self.head + 18);
        pixels / units_per_em as f32
    }

    // -- Bitmap box -----------------------------------------------------------

    /// `stbtt_GetGlyphBitmapBoxSubpixel` -> (ix0, iy0, ix1, iy1)
    pub fn glyph_bitmap_box_subpixel(
        &self,
        glyph: i32,
        scale_x: f32,
        scale_y: f32,
        shift_x: f32,
        shift_y: f32,
    ) -> (i32, i32, i32, i32) {
        match self.glyph_box(glyph) {
            None => (0, 0, 0, 0),
            Some((x0, y0, x1, y1)) => (
                (x0 as f32 * scale_x + shift_x).floor() as i32,
                (-y1 as f32 * scale_y + shift_y).floor() as i32,
                (x1 as f32 * scale_x + shift_x).ceil() as i32,
                (-y0 as f32 * scale_y + shift_y).ceil() as i32,
            ),
        }
    }

    pub fn glyph_bitmap_box(&self, glyph: i32, scale_x: f32, scale_y: f32) -> (i32, i32, i32, i32) {
        self.glyph_bitmap_box_subpixel(glyph, scale_x, scale_y, 0.0, 0.0)
    }

    pub fn codepoint_bitmap_box_subpixel(
        &self,
        codepoint: i32,
        scale_x: f32,
        scale_y: f32,
        shift_x: f32,
        shift_y: f32,
    ) -> (i32, i32, i32, i32) {
        self.glyph_bitmap_box_subpixel(
            self.find_glyph_index(codepoint),
            scale_x,
            scale_y,
            shift_x,
            shift_y,
        )
    }

    pub fn codepoint_bitmap_box(
        &self,
        codepoint: i32,
        scale_x: f32,
        scale_y: f32,
    ) -> (i32, i32, i32, i32) {
        self.codepoint_bitmap_box_subpixel(codepoint, scale_x, scale_y, 0.0, 0.0)
    }
}

fn close_shape(
    vertices: &mut Vec<Vertex>,
    was_off: bool,
    start_off: bool,
    sx: i32,
    sy: i32,
    scx: i32,
    scy: i32,
    cx: i32,
    cy: i32,
) {
    if start_off {
        if was_off {
            vertices.push(Vertex::new(VCURVE, (cx + scx) >> 1, (cy + scy) >> 1, cx, cy));
        }
        vertices.push(Vertex::new(VCURVE, sx, sy, scx, scy));
    } else if was_off {
        vertices.push(Vertex::new(VCURVE, sx, sy, cx, cy));
    } else {
        vertices.push(Vertex::new(VLINE, sx, sy, 0, 0));
    }
}

// ---------------------------------------------------------------------------
// CFF Type2 charstring interpreter (stbtt__run_charstring + stbtt__csctx)
// ---------------------------------------------------------------------------

struct CsCtx {
    bounds: bool,
    started: bool,
    first_x: f32,
    first_y: f32,
    x: f32,
    y: f32,
    min_x: i32,
    max_x: i32,
    min_y: i32,
    max_y: i32,
    vertices: Vec<Vertex>,
    num_vertices: usize,
}

impl CsCtx {
    fn init(bounds: bool) -> Self {
        CsCtx {
            bounds,
            started: false,
            first_x: 0.0,
            first_y: 0.0,
            x: 0.0,
            y: 0.0,
            min_x: 0,
            max_x: 0,
            min_y: 0,
            max_y: 0,
            vertices: Vec::new(),
            num_vertices: 0,
        }
    }

    fn track_vertex(&mut self, x: i32, y: i32) {
        if x > self.max_x || !self.started {
            self.max_x = x;
        }
        if y > self.max_y || !self.started {
            self.max_y = y;
        }
        if x < self.min_x || !self.started {
            self.min_x = x;
        }
        if y < self.min_y || !self.started {
            self.min_y = y;
        }
        self.started = true;
    }

    fn v(&mut self, ty: u8, x: i32, y: i32, cx: i32, cy: i32, cx1: i32, cy1: i32) {
        if self.bounds {
            self.track_vertex(x, y);
            if ty == VCUBIC {
                self.track_vertex(cx, cy);
                self.track_vertex(cx1, cy1);
            }
        } else {
            let mut vtx = Vertex::new(ty, x, y, cx, cy);
            vtx.cx1 = cx1 as i16;
            vtx.cy1 = cy1 as i16;
            self.vertices.push(vtx);
        }
        self.num_vertices += 1;
    }

    fn close_shape(&mut self) {
        if self.first_x != self.x || self.first_y != self.y {
            self.v(VLINE, self.first_x as i32, self.first_y as i32, 0, 0, 0, 0);
        }
    }

    fn rmove_to(&mut self, dx: f32, dy: f32) {
        self.close_shape();
        self.x += dx;
        self.y += dy;
        self.first_x = self.x;
        self.first_y = self.y;
        self.v(VMOVE, self.x as i32, self.y as i32, 0, 0, 0, 0);
    }

    fn rline_to(&mut self, dx: f32, dy: f32) {
        self.x += dx;
        self.y += dy;
        self.v(VLINE, self.x as i32, self.y as i32, 0, 0, 0, 0);
    }

    fn rccurve_to(&mut self, dx1: f32, dy1: f32, dx2: f32, dy2: f32, dx3: f32, dy3: f32) {
        let cx1 = self.x + dx1;
        let cy1 = self.y + dy1;
        let cx2 = cx1 + dx2;
        let cy2 = cy1 + dy2;
        self.x = cx2 + dx3;
        self.y = cy2 + dy3;
        self.v(VCUBIC, self.x as i32, self.y as i32, cx1 as i32, cy1 as i32, cx2 as i32, cy2 as i32);
    }
}

/// `stbtt__run_charstring`. Возвращает false при любой ошибке данных
/// (в C `STBTT__CSERR(s)` раскрывается в 0). Hinting игнорируется,
/// как в оригинале. Flex-операторы рисуют кривые (depth не учитывается).
fn run_charstring(info: &FontInfo, glyph_index: i32, c: &mut CsCtx) -> bool {
    let mut in_header = true;
    let mut maskbits: i32 = 0;
    let mut subr_stack: [Buf; 10] = [Buf::empty(); 10];
    let mut subr_stack_height: i32 = 0;
    let mut has_subrs = false;
    let mut subrs = info.subrs;
    let mut s = [0f32; 48];
    let mut sp: usize = 0;

    if glyph_index < 0 {
        return false;
    }
    let mut b = cff_index_get(info.charstrings, glyph_index as usize);

    while b.cursor < b.size {
        let mut i: usize = 0;
        let mut clear_stack = true;
        let b0 = b.get8();
        match b0 {
            0x13 | 0x14 => {
                // hintmask / cntrmask
                if in_header {
                    maskbits += (sp / 2) as i32;
                }
                in_header = false;
                b.skip((maskbits + 7) / 8);
            }
            0x01 | 0x03 | 0x12 | 0x17 => {
                maskbits += (sp / 2) as i32;
            }
            0x15 => {
                in_header = false;
                if sp < 2 {
                    return false;
                }
                let (dx, dy) = (s[sp - 2], s[sp - 1]);
                c.rmove_to(dx, dy);
            }
            0x04 => {
                in_header = false;
                if sp < 1 {
                    return false;
                }
                let dy = s[sp - 1];
                c.rmove_to(0.0, dy);
            }
            0x16 => {
                in_header = false;
                if sp < 1 {
                    return false;
                }
                let dx = s[sp - 1];
                c.rmove_to(dx, 0.0);
            }
            0x05 => {
                if sp < 2 {
                    return false;
                }
                while i + 1 < sp {
                    c.rline_to(s[i], s[i + 1]);
                    i += 2;
                }
            }
            0x06 | 0x07 => {
                // hlineto (0x06) / vlineto (0x07): чередование H/V
                if sp < 1 {
                    return false;
                }
                let mut horiz = b0 == 0x06;
                loop {
                    if i >= sp {
                        break;
                    }
                    if horiz {
                        c.rline_to(s[i], 0.0);
                    } else {
                        c.rline_to(0.0, s[i]);
                    }
                    i += 1;
                    horiz = !horiz;
                }
            }
            0x1E | 0x1F => {
                // vhcurveto (0x1E) / hvcurveto (0x1F): чередование
                if sp < 4 {
                    return false;
                }
                let mut horiz = b0 == 0x1F;
                loop {
                    if i + 3 >= sp {
                        break;
                    }
                    let extra = if sp - i == 5 { s[i + 4] } else { 0.0 };
                    if horiz {
                        c.rccurve_to(s[i], 0.0, s[i + 1], s[i + 2], extra, s[i + 3]);
                    } else {
                        c.rccurve_to(0.0, s[i], s[i + 1], s[i + 2], s[i + 3], extra);
                    }
                    i += 4;
                    horiz = !horiz;
                }
            }
            0x08 => {
                if sp < 6 {
                    return false;
                }
                while i + 5 < sp {
                    c.rccurve_to(s[i], s[i + 1], s[i + 2], s[i + 3], s[i + 4], s[i + 5]);
                    i += 6;
                }
            }
            0x18 => {
                if sp < 8 {
                    return false;
                }
                while i + 5 < sp.saturating_sub(2) {
                    c.rccurve_to(s[i], s[i + 1], s[i + 2], s[i + 3], s[i + 4], s[i + 5]);
                    i += 6;
                }
                if i + 1 >= sp {
                    return false;
                }
                c.rline_to(s[i], s[i + 1]);
            }
            0x19 => {
                if sp < 8 {
                    return false;
                }
                while i + 1 < sp.saturating_sub(6) {
                    c.rline_to(s[i], s[i + 1]);
                    i += 2;
                }
                if i + 5 >= sp {
                    return false;
                }
                c.rccurve_to(s[i], s[i + 1], s[i + 2], s[i + 3], s[i + 4], s[i + 5]);
            }
            0x1A | 0x1B => {
                // vvcurveto (0x1A) / hhcurveto (0x1B)
                if sp < 4 {
                    return false;
                }
                let mut f = 0.0f32;
                if sp & 1 == 1 {
                    f = s[i];
                    i += 1;
                }
                while i + 3 < sp {
                    if b0 == 0x1B {
                        c.rccurve_to(s[i], f, s[i + 1], s[i + 2], s[i + 3], 0.0);
                    } else {
                        c.rccurve_to(f, s[i], s[i + 1], s[i + 2], 0.0, s[i + 3]);
                    }
                    f = 0.0;
                    i += 4;
                }
            }
            0x0A | 0x1D => {
                // callsubr / callgsubr
                if b0 == 0x0A && !has_subrs {
                    if info.fdselect.size != 0 {
                        subrs = info.cid_get_glyph_subrs(glyph_index);
                    }
                    has_subrs = true;
                }
                if sp < 1 {
                    return false;
                }
                sp -= 1;
                let v = s[sp] as i32;
                if subr_stack_height >= 10 {
                    return false;
                }
                subr_stack[subr_stack_height as usize] = b;
                subr_stack_height += 1;
                b = get_subr(if b0 == 0x0A { subrs } else { info.gsubrs }, v);
                if b.size == 0 {
                    return false;
                }
                b.cursor = 0;
                clear_stack = false;
            }
            0x0B => {
                if subr_stack_height <= 0 {
                    return false;
                }
                subr_stack_height -= 1;
                b = subr_stack[subr_stack_height as usize];
                clear_stack = false;
            }
            0x0E => {
                c.close_shape();
                return true;
            }
            0x0C => {
                let b1 = b.get8();
                match b1 {
                    0x22 => {
                        // hflex
                        if sp < 7 {
                            return false;
                        }
                        let (dx1, dx2, dy2, dx3, dx4, dx5, dx6) =
                            (s[0], s[1], s[2], s[3], s[4], s[5], s[6]);
                        c.rccurve_to(dx1, 0.0, dx2, dy2, dx3, 0.0);
                        c.rccurve_to(dx4, 0.0, dx5, -dy2, dx6, 0.0);
                    }
                    0x23 => {
                        // flex
                        if sp < 13 {
                            return false;
                        }
                        c.rccurve_to(s[0], s[1], s[2], s[3], s[4], s[5]);
                        c.rccurve_to(s[6], s[7], s[8], s[9], s[10], s[11]);
                    }
                    0x24 => {
                        // hflex1
                        if sp < 9 {
                            return false;
                        }
                        // dx1=s0 dy1=s1 dx2=s2 dy2=s3 dx3=s4 dx4=s5 dx5=s6 dy5=s7 dx6=s8
                        c.rccurve_to(s[0], s[1], s[2], s[3], s[4], 0.0);
                        c.rccurve_to(s[5], 0.0, s[6], s[7], s[8], -(s[1] + s[3] + s[7]));
                    }
                    0x25 => {
                        // flex1
                        if sp < 11 {
                            return false;
                        }
                        let dx = s[0] + s[2] + s[4] + s[6] + s[8];
                        let dy = s[1] + s[3] + s[5] + s[7] + s[9];
                        let (mut dx6, mut dy6) = (s[10], s[10]);
                        if dx.abs() > dy.abs() {
                            dy6 = -dy;
                        } else {
                            dx6 = -dx;
                        }
                        c.rccurve_to(s[0], s[1], s[2], s[3], s[4], s[5]);
                        c.rccurve_to(s[6], s[7], s[8], s[9], dx6, dy6);
                    }
                    _ => return false,
                }
            }
            _ => {
                // число на стек
                let f = if b0 == 255 {
                    b.get32() as f32 / 0x10000 as f32
                } else {
                    b.skip(-1);
                    cff_int(&mut b) as i16 as f32
                };
                if sp >= 48 {
                    return false;
                }
                s[sp] = f;
                sp += 1;
                clear_stack = false;
            }
        }
        if clear_stack {
            sp = 0;
        }
    }
    false // нет endchar
}

// ---------------------------------------------------------------------------
// Flatten кривых + растеризатор
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

struct FlatCtx<'x> {
    points: Option<&'x mut Vec<Point>>,
    num_points: usize,
}

impl<'x> FlatCtx<'x> {
    fn add_point(&mut self, x: f32, y: f32) {
        if let Some(p) = self.points.as_deref_mut() {
            p.push(Point { x, y });
        }
        self.num_points += 1;
    }
}

/// `stbtt__tesselate_curve` (рекурсивное деление пополам, как в C).
fn tesselate_curve(
    points: &mut FlatCtx,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    flatness_sq: f32,
    n: i32,
) {
    let mx = (x0 + 2.0 * x1 + x2) / 4.0;
    let my = (y0 + 2.0 * y1 + y2) / 4.0;
    let dx = (x0 + x2) / 2.0 - mx;
    let dy = (y0 + y2) / 2.0 - my;
    if n > 16 {
        points.add_point(x2, y2);
        return;
    }
    if dx * dx + dy * dy > flatness_sq {
        tesselate_curve(points, x0, y0, (x0 + x1) / 2.0, (y0 + y1) / 2.0, mx, my, flatness_sq, n + 1);
        tesselate_curve(points, mx, my, (x1 + x2) / 2.0, (y1 + y2) / 2.0, x2, y2, flatness_sq, n + 1);
    } else {
        points.add_point(x2, y2);
    }
}

/// `stbtt__tesselate_cubic` (арифметика flatness — как в C).
fn tesselate_cubic(
    points: &mut FlatCtx,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    x3: f32,
    y3: f32,
    flatness_sq: f32,
    n: i32,
) {
    let dx0 = x1 - x0;
    let dy0 = y1 - y0;
    let dx1 = x2 - x1;
    let dy1 = y2 - y1;
    let dx2 = x3 - x2;
    let dy2 = y3 - y2;
    let dx = x3 - x0;
    let dy = y3 - y0;
    let longlen = (dx0 * dx0 + dy0 * dy0).sqrt()
        + (dx1 * dx1 + dy1 * dy1).sqrt()
        + (dx2 * dx2 + dy2 * dy2).sqrt();
    let shortlen = (dx * dx + dy * dy).sqrt();
    let flatness_squared = longlen * longlen - shortlen * shortlen;
    if n > 16 {
        return;
    }
    if flatness_squared > flatness_sq {
        let x01 = (x0 + x1) / 2.0;
        let y01 = (y0 + y1) / 2.0;
        let x12 = (x1 + x2) / 2.0;
        let y12 = (y1 + y2) / 2.0;
        let x23 = (x2 + x3) / 2.0;
        let y23 = (y2 + y3) / 2.0;
        let xa = (x01 + x12) / 2.0;
        let ya = (y01 + y12) / 2.0;
        let xb = (x12 + x23) / 2.0;
        let yb = (y12 + y23) / 2.0;
        let mx = (xa + xb) / 2.0;
        let my = (ya + yb) / 2.0;
        tesselate_cubic(points, x0, y0, x01, y01, xa, ya, mx, my, flatness_sq, n + 1);
        tesselate_cubic(points, mx, my, xb, yb, x23, y23, x3, y3, flatness_sq, n + 1);
    } else {
        points.add_point(x3, y3);
    }
}

/// `stbtt_FlattenCurves`: полилинии контуров + длины контуров.
/// (Двухпроходная схема C схлопнута в один проход; результат тот же.)
pub fn flatten_curves(vertices: &[Vertex], objspace_flatness: f32) -> (Vec<Point>, Vec<usize>) {
    let flatness_sq = objspace_flatness * objspace_flatness;
    let mut points: Vec<Point> = Vec::new();
    let mut contour_lengths: Vec<usize> = Vec::new();
    let mut start: usize = 0;
    let mut contour_started = false;
    let mut ctx = FlatCtx {
        points: Some(&mut points),
        num_points: 0,
    };
    let (mut x, mut y) = (0.0f32, 0.0f32);
    for v in vertices {
        match v.ty {
            VMOVE => {
                if contour_started {
                    contour_lengths.push(ctx.num_points - start);
                }
                contour_started = true;
                start = ctx.num_points;
                x = v.x as f32;
                y = v.y as f32;
                ctx.add_point(x, y);
            }
            VLINE => {
                x = v.x as f32;
                y = v.y as f32;
                ctx.add_point(x, y);
            }
            VCURVE => {
                tesselate_curve(
                    &mut ctx,
                    x,
                    y,
                    v.cx as f32,
                    v.cy as f32,
                    v.x as f32,
                    v.y as f32,
                    flatness_sq,
                    0,
                );
                x = v.x as f32;
                y = v.y as f32;
            }
            VCUBIC => {
                tesselate_cubic(
                    &mut ctx,
                    x,
                    y,
                    v.cx as f32,
                    v.cy as f32,
                    v.cx1 as f32,
                    v.cy1 as f32,
                    v.x as f32,
                    v.y as f32,
                    flatness_sq,
                    0,
                );
                x = v.x as f32;
                y = v.y as f32;
            }
            _ => {}
        }
    }
    if contour_started {
        contour_lengths.push(ctx.num_points - start);
    }
    let pts = ctx.points.take().map(|v| v.clone()).unwrap_or_default();
    // pts — клон не нужен, но FlatCtx держит &mut; восстанавливаем через clone
    // (flatten вызывается редко, цена приемлема для PASS1).
    (pts, contour_lengths)
}

/// Одноканальный битмап для растеризации (аналог `stbtt__bitmap`).
pub struct Bitmap<'a> {
    pub w: i32,
    pub h: i32,
    pub stride: i32,
    pub pixels: &'a mut [u8],
}

fn clip_segment_to_y(p0: Point, p1: Point, y0: f32, y1: f32) -> Option<(Point, Point)> {
    let dy = p1.y - p0.y;
    if dy == 0.0 {
        return None;
    }
    let (ta, tb) = if dy > 0.0 {
        ((y0 - p0.y) / dy, (y1 - p0.y) / dy)
    } else {
        ((y1 - p0.y) / dy, (y0 - p0.y) / dy)
    };
    let lo = ta.max(0.0);
    let hi = tb.min(1.0);
    if hi <= lo {
        return None;
    }
    let lerp = |t: f32| Point {
        x: p0.x + (p1.x - p0.x) * t,
        y: p0.y + (p1.y - p0.y) * t,
    };
    Some((lerp(lo), lerp(hi)))
}

fn clip_segment_rect(p0: Point, p1: Point, xmin: f32, ymin: f32, xmax: f32, ymax: f32) -> Option<(Point, Point)> {
    let dx = p1.x - p0.x;
    let dy = p1.y - p0.y;
    let mut t0 = 0.0f32;
    let mut t1 = 1.0f32;
    // Liang-Barsky: (p, q) для четырёх границ
    let bounds = [(-dx, p0.x - xmin), (dx, xmax - p0.x), (-dy, p0.y - ymin), (dy, ymax - p0.y)];
    for &(p, q) in &bounds {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t0 {
                    t0 = r;
                }
            } else if r < t1 {
                t1 = r;
            }
            if t0 > t1 {
                return None;
            }
        }
    }
    let lerp = |t: f32| Point {
        x: p0.x + dx * t,
        y: p0.y + dy * t,
    };
    Some((lerp(t0), lerp(t1)))
}

/// AA-растеризация flattened-контуров точным покрытием пикселя:
/// рёбра режутся по строкам и по столбцам пикселей, вклад — подписанная
/// площадь (как `stbtt__handle_clipped_edge` + scanline_fill в v2),
/// итог — nonzero winding, |cov|*255+0.5 с клэмпом (округление как в C).
/// Не байт-в-байт совпадает с `stbtt__rasterize_sorted_edges` v2
/// в перекрывающихся областях (там AA сознательно завышено, см. шапку .h).
fn rasterize_points(
    result: &mut Bitmap,
    pts: &[Point],
    contour_lengths: &[usize],
    scale_x: f32,
    scale_y: f32,
    shift_x: f32,
    shift_y: f32,
    off_x: i32,
    off_y: i32,
    invert: bool,
) {
    let w = result.w;
    let h = result.h;
    if w <= 0 || h <= 0 {
        return;
    }
    let stride = if result.stride > 0 { result.stride } else { w };
    let y_scale_inv = if invert { -scale_y } else { scale_y };

    // Трансформированные контуры
    let mut contours: Vec<Vec<Point>> = Vec::new();
    let mut m = 0usize;
    for &len in contour_lengths {
        let slice = &pts[m..(m + len).min(pts.len())];
        m += len;
        let c: Vec<Point> = slice
            .iter()
            .map(|p| Point {
                x: p.x * scale_x + shift_x - off_x as f32,
                y: p.y * y_scale_inv + shift_y - off_y as f32,
            })
            .collect();
        if c.len() >= 2 {
            contours.push(c);
        }
    }

    let (w_u, h_u) = (w as usize, h as usize);
    let mut partial = vec![0f32; w_u];
    let mut fill = vec![0f32; w_u];

    for row in 0..h_u {
        for v in partial.iter_mut() {
            *v = 0.0;
        }
        for v in fill.iter_mut() {
            *v = 0.0;
        }
        let y_top = row as f32;
        let y_bot = y_top + 1.0;
        let mut virtual_fill = 0.0f32; // вклад кусочков рёбер слева от битмапа

        for contour in &contours {
            let np = contour.len();
            for i in 0..np {
                let a = contour[i];
                let b = contour[(i + 1) % np];
                if a.y == b.y {
                    continue; // горизонтальные рёбра пропускаем (как в C)
                }
                let Some((c0, c1)) = clip_segment_to_y(a, b, y_top, y_bot) else {
                    continue;
                };
                if c0.y == c1.y {
                    continue;
                }
                // Нормализуем сверху вниз, знак — исходное направление
                let (sign, s0, s1) = if c1.y > c0.y {
                    (1.0f32, c0, c1)
                } else {
                    (-1.0f32, c1, c0)
                };
                let xmin = s0.x.min(s1.x);
                let xmax = s0.x.max(s1.x);
                let col_start = xmin.floor() as i32;
                let col_end = xmax.floor() as i32;
                // Ограничиваем диапазон разумным (битые данные)
                let col_start = col_start.max(-100_000);
                let col_end = col_end.min(100_000);
                for col in col_start..=col_end {
                    let Some((q0, q1)) = clip_segment_rect(
                        s0,
                        s1,
                        col as f32,
                        y_top,
                        col as f32 + 1.0,
                        y_bot,
                    ) else {
                        continue;
                    };
                    let dy = q1.y - q0.y;
                    if dy <= 0.0 {
                        continue;
                    }
                    if col < 0 {
                        virtual_fill += sign * dy;
                    } else if (col as usize) < w_u {
                        let avg_frac = ((q0.x - col as f32) + (q1.x - col as f32)) / 2.0;
                        partial[col as usize] += sign * dy * (1.0 - avg_frac);
                        fill[col as usize] += sign * dy;
                    }
                }
            }
        }

        let mut sum = virtual_fill;
        for col in 0..w_u {
            let k = partial[col] + sum;
            sum += fill[col];
            let mut mv = (k.abs() * 255.0 + 0.5) as i32;
            if mv > 255 {
                mv = 255;
            }
            let idx = row * stride as usize + col;
            if idx < result.pixels.len() {
                result.pixels[idx] = mv as u8;
            }
        }
    }
}

/// `stbtt_Rasterize`
pub fn rasterize(
    result: &mut Bitmap,
    flatness_in_pixels: f32,
    vertices: &[Vertex],
    scale_x: f32,
    scale_y: f32,
    shift_x: f32,
    shift_y: f32,
    x_off: i32,
    y_off: i32,
    invert: bool,
) {
    let scale = if scale_x > scale_y { scale_y } else { scale_x };
    if scale == 0.0 {
        return; // в C здесь деление на 0 -> flatness=inf; защита
    }
    let (points, lengths) = flatten_curves(vertices, flatness_in_pixels / scale);
    if !points.is_empty() {
        rasterize_points(
            result,
            &points,
            &lengths,
            scale_x,
            scale_y,
            shift_x,
            shift_y,
            x_off,
            y_off,
            invert,
        );
    }
}

// ---------------------------------------------------------------------------
// Битмапы глифов (Get/Make, subpixel, prefilter)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct GlyphBitmap {
    pub pixels: Vec<u8>,
    pub width: i32,
    pub height: i32,
    pub xoff: i32,
    pub yoff: i32,
}

impl<'a> FontInfo<'a> {
    /// `stbtt_GetGlyphBitmapSubpixel`. None только если оба scale == 0
    /// (в C — NULL); пустой глиф — Some с пустыми пикселями и размерами 0.
    pub fn glyph_bitmap_subpixel(
        &self,
        mut scale_x: f32,
        mut scale_y: f32,
        shift_x: f32,
        shift_y: f32,
        glyph: i32,
    ) -> Option<GlyphBitmap> {
        if scale_x == 0.0 {
            scale_x = scale_y;
        }
        if scale_y == 0.0 {
            if scale_x == 0.0 {
                return None;
            }
            scale_y = scale_x;
        }
        let vertices = self.glyph_shape(glyph);
        let (ix0, iy0, ix1, iy1) =
            self.glyph_bitmap_box_subpixel(glyph, scale_x, scale_y, shift_x, shift_y);
        let (w, h) = (ix1 - ix0, iy1 - iy0);
        let mut pixels = Vec::new();
        if w > 0 && h > 0 {
            pixels = vec![0u8; (w * h) as usize];
            let mut bm = Bitmap {
                w,
                h,
                stride: w,
                pixels: &mut pixels,
            };
            rasterize(&mut bm, 0.35, &vertices, scale_x, scale_y, shift_x, shift_y, ix0, iy0, true);
        }
        Some(GlyphBitmap {
            pixels,
            width: w,
            height: h,
            xoff: ix0,
            yoff: iy0,
        })
    }

    pub fn glyph_bitmap(&self, scale_x: f32, scale_y: f32, glyph: i32) -> Option<GlyphBitmap> {
        self.glyph_bitmap_subpixel(scale_x, scale_y, 0.0, 0.0, glyph)
    }

    pub fn codepoint_bitmap_subpixel(
        &self,
        scale_x: f32,
        scale_y: f32,
        shift_x: f32,
        shift_y: f32,
        codepoint: i32,
    ) -> Option<GlyphBitmap> {
        self.glyph_bitmap_subpixel(
            scale_x,
            scale_y,
            shift_x,
            shift_y,
            self.find_glyph_index(codepoint),
        )
    }

    pub fn codepoint_bitmap(
        &self,
        scale_x: f32,
        scale_y: f32,
        codepoint: i32,
    ) -> Option<GlyphBitmap> {
        self.codepoint_bitmap_subpixel(scale_x, scale_y, 0.0, 0.0, codepoint)
    }

    /// `stbtt_MakeGlyphBitmapSubpixel` в пользовательский буфер.
    pub fn make_glyph_bitmap_subpixel(
        &self,
        output: &mut [u8],
        out_w: i32,
        out_h: i32,
        out_stride: i32,
        scale_x: f32,
        scale_y: f32,
        shift_x: f32,
        shift_y: f32,
        glyph: i32,
    ) {
        if out_w <= 0 || out_h <= 0 {
            return;
        }
        let vertices = self.glyph_shape(glyph);
        let (ix0, iy0, _, _) =
            self.glyph_bitmap_box_subpixel(glyph, scale_x, scale_y, shift_x, shift_y);
        let mut bm = Bitmap {
            w: out_w,
            h: out_h,
            stride: out_stride,
            pixels: output,
        };
        rasterize(&mut bm, 0.35, &vertices, scale_x, scale_y, shift_x, shift_y, ix0, iy0, true);
    }

    pub fn make_glyph_bitmap(
        &self,
        output: &mut [u8],
        out_w: i32,
        out_h: i32,
        out_stride: i32,
        scale_x: f32,
        scale_y: f32,
        glyph: i32,
    ) {
        self.make_glyph_bitmap_subpixel(output, out_w, out_h, out_stride, scale_x, scale_y, 0.0, 0.0, glyph)
    }

    pub fn make_codepoint_bitmap_subpixel(
        &self,
        output: &mut [u8],
        out_w: i32,
        out_h: i32,
        out_stride: i32,
        scale_x: f32,
        scale_y: f32,
        shift_x: f32,
        shift_y: f32,
        codepoint: i32,
    ) {
        self.make_glyph_bitmap_subpixel(
            output,
            out_w,
            out_h,
            out_stride,
            scale_x,
            scale_y,
            shift_x,
            shift_y,
            self.find_glyph_index(codepoint),
        )
    }

    pub fn make_codepoint_bitmap(
        &self,
        output: &mut [u8],
        out_w: i32,
        out_h: i32,
        out_stride: i32,
        scale_x: f32,
        scale_y: f32,
        codepoint: i32,
    ) {
        self.make_codepoint_bitmap_subpixel(output, out_w, out_h, out_stride, scale_x, scale_y, 0.0, 0.0, codepoint)
    }

    /// `stbtt_MakeGlyphBitmapSubpixelPrefilter` -> (sub_x, sub_y).
    #[allow(clippy::too_many_arguments)]
    pub fn make_glyph_bitmap_subpixel_prefilter(
        &self,
        output: &mut [u8],
        out_w: i32,
        out_h: i32,
        out_stride: i32,
        scale_x: f32,
        scale_y: f32,
        shift_x: f32,
        shift_y: f32,
        prefilter_x: i32,
        prefilter_y: i32,
        glyph: i32,
    ) -> (f32, f32) {
        let inner_w = out_w - (prefilter_x - 1).max(0);
        let inner_h = out_h - (prefilter_y - 1).max(0);
        self.make_glyph_bitmap_subpixel(
            output,
            inner_w,
            inner_h,
            out_stride,
            scale_x,
            scale_y,
            shift_x,
            shift_y,
            glyph,
        );
        if prefilter_x > 1 {
            h_prefilter(output, out_w, out_h, out_stride, prefilter_x as u32);
        }
        if prefilter_y > 1 {
            v_prefilter(output, out_w, out_h, out_stride, prefilter_y as u32);
        }
        (oversample_shift(prefilter_x), oversample_shift(prefilter_y))
    }

    pub fn make_codepoint_bitmap_subpixel_prefilter(
        &self,
        output: &mut [u8],
        out_w: i32,
        out_h: i32,
        out_stride: i32,
        scale_x: f32,
        scale_y: f32,
        shift_x: f32,
        shift_y: f32,
        prefilter_x: i32,
        prefilter_y: i32,
        codepoint: i32,
    ) -> (f32, f32) {
        self.make_glyph_bitmap_subpixel_prefilter(
            output,
            out_w,
            out_h,
            out_stride,
            scale_x,
            scale_y,
            shift_x,
            shift_y,
            prefilter_x,
            prefilter_y,
            self.find_glyph_index(codepoint),
        )
    }
}

/// `stbtt__h_prefilter`: скользящее среднее по строке, kernel_width <= 8.
/// (Ветки switch по 2..5 в C схлопнуты в общий цикл — результат тот же.)
pub fn h_prefilter(pixels: &mut [u8], w: i32, h: i32, stride_in_bytes: i32, kernel_width: u32) {
    if w <= 0 || h <= 0 || kernel_width == 0 {
        return;
    }
    let stride = if stride_in_bytes != 0 { stride_in_bytes } else { w };
    let mut buffer: [u8; 8];
    let mask = (STBTT_MAX_OVERSAMPLE - 1) as usize;
    for row in 0..h {
        buffer = [0u8; 8];
        let mut total: i64 = 0;
        for i in 0..w {
            let idx = (row * stride + i) as usize;
            let Some(slot) = pixels.get_mut(idx) else { continue };
            let old = *slot;
            total += old as i64 - buffer[(i as usize) & mask] as i64;
            buffer[(i as usize + kernel_width as usize) & mask] = old;
            *slot = (total / kernel_width as i64) as u8;
        }
    }
}

/// `stbtt__v_prefilter`
pub fn v_prefilter(pixels: &mut [u8], w: i32, h: i32, stride_in_bytes: i32, kernel_width: u32) {
    if w <= 0 || h <= 0 || kernel_width == 0 {
        return;
    }
    let stride = if stride_in_bytes != 0 { stride_in_bytes } else { w };
    let mut buffer: [u8; 8];
    let mask = (STBTT_MAX_OVERSAMPLE - 1) as usize;
    for col in 0..w {
        buffer = [0u8; 8];
        let mut total: i64 = 0;
        for i in 0..h {
            let idx = (i * stride + col) as usize;
            let Some(slot) = pixels.get_mut(idx) else { continue };
            let old = *slot;
            total += old as i64 - buffer[(i as usize) & mask] as i64;
            buffer[(i as usize + kernel_width as usize) & mask] = old;
            *slot = (total / kernel_width as i64) as u8;
        }
    }
}

/// `stbtt__oversample_shift`
pub fn oversample_shift(oversample: i32) -> f32 {
    if oversample == 0 {
        return 0.0;
    }
    -(oversample - 1) as f32 / (2.0 * oversample as f32)
}

// ---------------------------------------------------------------------------
// Baked atlas (простая упаковка из stb_truetype)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default)]
pub struct BakedChar {
    pub x0: u16,
    pub y0: u16,
    pub x1: u16,
    pub y1: u16,
    pub xoff: f32,
    pub yoff: f32,
    pub xadvance: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AlignedQuad {
    pub x0: f32,
    pub y0: f32,
    pub s0: f32,
    pub t0: f32,
    pub x1: f32,
    pub y1: f32,
    pub s1: f32,
    pub t1: f32,
}

/// `stbtt_BakeFontBitmap` / internal: возвращает bottom_y при успехе,
/// -i если i-й символ не влез, -1 если шрифт не инициализировался.
pub fn bake_font_bitmap(
    data: &[u8],
    offset: i32,
    pixel_height: f32,
    pixels: &mut [u8],
    pw: i32,
    ph: i32,
    first_char: i32,
    num_chars: i32,
    chardata: &mut [BakedChar],
) -> i32 {
    let Some(f) = FontInfo::new(data, offset) else {
        return -1;
    };
    for p in pixels.iter_mut().take((pw.max(0) * ph.max(0)) as usize) {
        *p = 0;
    }
    let (mut x, mut y, mut bottom_y) = (1i32, 1i32, 1i32);
    let scale = f.scale_for_pixel_height(pixel_height);
    for i in 0..num_chars {
        if i as usize >= chardata.len() {
            return -i;
        }
        let g = f.find_glyph_index(first_char + i);
        let (advance, _lsb) = f.glyph_h_metrics(g);
        let (x0, y0, x1, y1) = f.glyph_bitmap_box(g, scale, scale);
        let (gw, gh) = (x1 - x0, y1 - y0);
        if x + gw + 1 >= pw {
            y = bottom_y;
            x = 1;
        }
        if y + gh + 1 >= ph {
            return -i;
        }
        let start = (x + y * pw) as usize;
        if start < pixels.len() {
            f.make_glyph_bitmap(&mut pixels[start..], gw, gh, pw, scale, scale, g);
        }
        chardata[i as usize] = BakedChar {
            x0: x as u16,
            y0: y as u16,
            x1: (x + gw) as u16,
            y1: (y + gh) as u16,
            xadvance: scale * advance as f32,
            xoff: x0 as f32,
            yoff: y0 as f32,
        };
        x = x + gw + 1;
        if y + gh + 1 > bottom_y {
            bottom_y = y + gh + 1;
        }
    }
    bottom_y
}

/// `stbtt_GetBakedQuad`
pub fn get_baked_quad(
    chardata: &[BakedChar],
    pw: i32,
    ph: i32,
    char_index: i32,
    xpos: &mut f32,
    ypos: &mut f32,
    opengl_fillrule: bool,
) -> AlignedQuad {
    let d3d_bias = if opengl_fillrule { 0.0 } else { -0.5 };
    let ipw = 1.0 / pw as f32;
    let iph = 1.0 / ph as f32;
    let b = chardata[char_index.max(0) as usize];
    let round_x = (*xpos + b.xoff + 0.5).floor();
    let round_y = (*ypos + b.yoff + 0.5).floor();
    let q = AlignedQuad {
        x0: round_x + d3d_bias,
        y0: round_y + d3d_bias,
        x1: round_x + (b.x1 - b.x0) as f32 + d3d_bias,
        y1: round_y + (b.y1 - b.y0) as f32 + d3d_bias,
        s0: b.x0 as f32 * ipw,
        t0: b.y0 as f32 * iph,
        s1: b.x1 as f32 * ipw,
        t1: b.y1 as f32 * iph,
    };
    *xpos += b.xadvance;
    q
}

// ---------------------------------------------------------------------------
// Packed atlas. Упаковщик — shelf-вариант из самого stb_truetype.h
// (stbrp_pack_rects fallback, когда нет stb_rect_pack.h).
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default)]
pub struct PackedChar {
    pub x0: u16,
    pub y0: u16,
    pub x1: u16,
    pub y1: u16,
    pub xoff: f32,
    pub yoff: f32,
    pub xadvance: f32,
    pub xoff2: f32,
    pub yoff2: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub id: i32,
    pub w: i32,
    pub h: i32,
    pub was_packed: bool,
}

pub struct PackRange {
    pub font_size: f32,
    pub first_unicode_codepoint_in_range: i32,
    pub array_of_unicode_codepoints: Option<Vec<i32>>,
    pub num_chars: usize,
    pub chardata_for_range: Vec<PackedChar>,
    pub h_oversample: u8,
    pub v_oversample: u8,
}

impl PackRange {
    pub fn new(font_size: f32, first_codepoint: i32, num_chars: usize) -> Self {
        PackRange {
            font_size,
            first_unicode_codepoint_in_range: first_codepoint,
            array_of_unicode_codepoints: None,
            num_chars,
            chardata_for_range: vec![PackedChar::default(); num_chars],
            h_oversample: 1,
            v_oversample: 1,
        }
    }

    pub fn with_codepoints(font_size: f32, codepoints: &[i32]) -> Self {
        PackRange {
            font_size,
            first_unicode_codepoint_in_range: 0,
            array_of_unicode_codepoints: Some(codepoints.to_vec()),
            num_chars: codepoints.len(),
            chardata_for_range: vec![PackedChar::default(); codepoints.len()],
            h_oversample: 1,
            v_oversample: 1,
        }
    }

    pub fn codepoint_at(&self, j: usize) -> i32 {
        match &self.array_of_unicode_codepoints {
            Some(a) => a.get(j).copied().unwrap_or(0),
            None => self.first_unicode_codepoint_in_range + j as i32,
        }
    }
}

pub struct PackContext {
    pub width: i32,
    pub height: i32,
    pub stride_in_bytes: i32,
    pub padding: i32,
    pub h_oversample: u32,
    pub v_oversample: u32,
    pub pixels: Vec<u8>,
    // shelf-pack состояние (stbrp fallback)
    pack_width: i32,
    pack_height: i32,
    pack_x: i32,
    pack_y: i32,
    bottom_y: i32,
}

impl PackContext {
    /// `stbtt_PackBegin`: пиксели у нас свои (Vec), в C — внешний буфер.
    pub fn new(pw: i32, ph: i32, stride_in_bytes: i32, padding: i32) -> Self {
        let stride = if stride_in_bytes != 0 { stride_in_bytes } else { pw };
        let len = (stride.max(0) * ph.max(0)) as usize;
        PackContext {
            width: pw,
            height: ph,
            stride_in_bytes: stride,
            padding,
            h_oversample: 1,
            v_oversample: 1,
            pixels: vec![0u8; len],
            pack_width: (pw - padding).max(0),
            pack_height: (ph - padding).max(0),
            pack_x: 0,
            pack_y: 0,
            bottom_y: 0,
        }
    }

    /// `stbtt_PackEnd`: в Rust освобождение — Drop; метод оставлен для
    /// паритета API (no-op).
    pub fn pack_end(&mut self) {}

    /// `stbtt_PackSetOversampling`
    pub fn set_oversampling(&mut self, h_oversample: u32, v_oversample: u32) {
        if h_oversample <= STBTT_MAX_OVERSAMPLE as u32 {
            self.h_oversample = h_oversample;
        }
        if v_oversample <= STBTT_MAX_OVERSAMPLE as u32 {
            self.v_oversample = v_oversample;
        }
    }

    /// `stbtt_PackFontRangesGatherRects`
    pub fn gather_rects(&mut self, info: &FontInfo, ranges: &mut [PackRange]) -> Vec<Rect> {
        let mut rects = Vec::new();
        for range in ranges.iter_mut() {
            let fh = range.font_size;
            let scale = if fh > 0.0 {
                info.scale_for_pixel_height(fh)
            } else {
                info.scale_for_mapping_em_to_pixels(-fh)
            };
            range.h_oversample = self.h_oversample as u8;
            range.v_oversample = self.v_oversample as u8;
            for j in 0..range.num_chars {
                let glyph = info.find_glyph_index(range.codepoint_at(j));
                let (x0, y0, x1, y1) = info.glyph_bitmap_box_subpixel(
                    glyph,
                    scale * self.h_oversample as f32,
                    scale * self.v_oversample as f32,
                    0.0,
                    0.0,
                );
                rects.push(Rect {
                    x: 0,
                    y: 0,
                    id: 0,
                    w: x1 - x0 + self.padding + self.h_oversample as i32 - 1,
                    h: y1 - y0 + self.padding + self.v_oversample as i32 - 1,
                    was_packed: false,
                });
            }
        }
        rects
    }

    /// `stbtt_PackFontRangesPackRects` (shelf fallback из .h)
    pub fn pack_rects(&mut self, rects: &mut [Rect]) {
        let mut i = 0usize;
        while i < rects.len() {
            let r = rects[i];
            if self.pack_x + r.w > self.pack_width {
                self.pack_x = 0;
                self.pack_y = self.bottom_y;
            }
            if self.pack_y + r.h > self.pack_height {
                break;
            }
            rects[i].x = self.pack_x;
            rects[i].y = self.pack_y;
            rects[i].was_packed = true;
            self.pack_x += r.w;
            if self.pack_y + r.h > self.bottom_y {
                self.bottom_y = self.pack_y + r.h;
            }
            i += 1;
        }
        while i < rects.len() {
            rects[i].was_packed = false;
            i += 1;
        }
    }

    /// `stbtt_PackFontRangesRenderIntoRects`
    pub fn render_into_rects(
        &mut self,
        info: &FontInfo,
        ranges: &mut [PackRange],
        rects: &[Rect],
    ) -> bool {
        let old_h = self.h_oversample;
        let old_v = self.v_oversample;
        let mut return_value = true;
        let mut k: usize = 0;

        for ri in 0..ranges.len() {
            let fh = ranges[ri].font_size;
            let scale = if fh > 0.0 {
                info.scale_for_pixel_height(fh)
            } else {
                info.scale_for_mapping_em_to_pixels(-fh)
            };
            self.h_oversample = ranges[ri].h_oversample as u32;
            self.v_oversample = ranges[ri].v_oversample as u32;
            let h_over = self.h_oversample as i32;
            let v_over = self.v_oversample as i32;
            let recip_h = 1.0 / self.h_oversample as f32;
            let recip_v = 1.0 / self.v_oversample as f32;
            let sub_x = oversample_shift(h_over);
            let sub_y = oversample_shift(v_over);
            let pad = self.padding;
            let stride = self.stride_in_bytes;

            for j in 0..ranges[ri].num_chars {
                let Some(mut r) = rects.get(k).copied() else {
                    return_value = false;
                    break;
                };
                if r.was_packed {
                    let codepoint = ranges[ri].codepoint_at(j);
                    let glyph = info.find_glyph_index(codepoint);
                    r.x += pad;
                    r.y += pad;
                    r.w -= pad;
                    r.h -= pad;
                    let (advance, _lsb) = info.glyph_h_metrics(glyph);
                    let (x0, y0, _x1, _y1) = info.glyph_bitmap_box(
                        glyph,
                        scale * h_over as f32,
                        scale * v_over as f32,
                    );
                    let offset = (r.x + r.y * stride).max(0) as usize;
                    if offset < self.pixels.len() {
                        info.make_glyph_bitmap_subpixel(
                            &mut self.pixels[offset..],
                            r.w - h_over + 1,
                            r.h - v_over + 1,
                            stride,
                            scale * h_over as f32,
                            scale * v_over as f32,
                            0.0,
                            0.0,
                            glyph,
                        );
                        if h_over > 1 {
                            h_prefilter(&mut self.pixels[offset..], r.w, r.h, stride, h_over as u32);
                        }
                        if v_over > 1 {
                            v_prefilter(&mut self.pixels[offset..], r.w, r.h, stride, v_over as u32);
                        }
                    }
                    if j < ranges[ri].chardata_for_range.len() {
                        ranges[ri].chardata_for_range[j] = PackedChar {
                            x0: r.x as u16,
                            y0: r.y as u16,
                            x1: (r.x + r.w) as u16,
                            y1: (r.y + r.h) as u16,
                            xadvance: scale * advance as f32,
                            xoff: x0 as f32 * recip_h + sub_x,
                            yoff: y0 as f32 * recip_v + sub_y,
                            xoff2: (x0 + r.w) as f32 * recip_h + sub_x,
                            yoff2: (y0 + r.h) as f32 * recip_v + sub_y,
                        };
                    }
                } else {
                    return_value = false;
                }
                k += 1;
            }
        }
        self.h_oversample = old_h;
        self.v_oversample = old_v;
        return_value
    }

    /// `stbtt_PackFontRanges`
    pub fn pack_font_ranges(
        &mut self,
        fontdata: &[u8],
        font_index: i32,
        ranges: &mut [PackRange],
    ) -> bool {
        for range in ranges.iter_mut() {
            for c in range.chardata_for_range.iter_mut() {
                c.x0 = 0;
                c.y0 = 0;
                c.x1 = 0;
                c.y1 = 0;
            }
        }
        let offset = get_font_offset_for_index(fontdata, font_index);
        let Some(info) = FontInfo::new(fontdata, offset) else {
            return false;
        };
        let mut rects = self.gather_rects(&info, ranges);
        self.pack_rects(&mut rects);
        self.render_into_rects(&info, ranges, &rects)
    }

    /// `stbtt_PackFontRange`
    pub fn pack_font_range(
        &mut self,
        fontdata: &[u8],
        font_index: i32,
        font_size: f32,
        first_codepoint: i32,
        num_chars: usize,
        chardata: &mut [PackedChar],
    ) -> bool {
        let mut range = PackRange::new(font_size, first_codepoint, num_chars);
        range.chardata_for_range = chardata.to_vec();
        let ok = self.pack_font_ranges(fontdata, font_index, std::slice::from_mut(&mut range));
        chardata.clone_from_slice(&range.chardata_for_range);
        ok
    }
}

/// `stbtt_GetPackedQuad`
pub fn get_packed_quad(
    chardata: &[PackedChar],
    pw: i32,
    ph: i32,
    char_index: i32,
    xpos: &mut f32,
    ypos: &mut f32,
    align_to_integer: bool,
) -> AlignedQuad {
    let ipw = 1.0 / pw as f32;
    let iph = 1.0 / ph as f32;
    let b = chardata[char_index.max(0) as usize];
    let (x0, y0, x1, y1) = if align_to_integer {
        let x = (*xpos + b.xoff + 0.5).floor();
        let y = (*ypos + b.yoff + 0.5).floor();
        (x, y, x + b.xoff2 - b.xoff, y + b.yoff2 - b.yoff)
    } else {
        (*xpos + b.xoff, *ypos + b.yoff, *xpos + b.xoff2, *ypos + b.yoff2)
    };
    let q = AlignedQuad {
        x0,
        y0,
        x1,
        y1,
        s0: b.x0 as f32 * ipw,
        t0: b.y0 as f32 * iph,
        s1: b.x1 as f32 * ipw,
        t1: b.y1 as f32 * iph,
    };
    *xpos += b.xadvance;
    q
}

// ---------------------------------------------------------------------------
// SDF
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct SdfBitmap {
    pub pixels: Vec<u8>,
    pub width: i32,
    pub height: i32,
    pub xoff: i32,
    pub yoff: i32,
}

fn cuberoot(x: f32) -> f32 {
    if x < 0.0 {
        -(-x).powf(1.0 / 3.0)
    } else {
        x.powf(1.0 / 3.0)
    }
}

/// `stbtt__solve_cubic`: x^3 + c*x^2 + b*x + a = 0 -> (n, roots).
fn solve_cubic(a: f32, b: f32, c: f32) -> (usize, [f32; 3]) {
    let s = -a / 3.0;
    let p = b - a * a / 3.0;
    let q = a * (2.0 * a * a - 9.0 * b) / 27.0 + c;
    let p3 = p * p * p;
    let d = q * q + 4.0 * p3 / 27.0;
    if d >= 0.0 {
        let z = d.sqrt();
        let u = cuberoot((-q + z) / 2.0);
        let v = cuberoot((-q - z) / 2.0);
        (1, [s + u + v, 0.0, 0.0])
    } else {
        let u = (-p / 3.0).sqrt();
        let v = (-(-27.0 / p3).sqrt() * q / 2.0).acos() / 3.0;
        let m = v.cos();
        let n = (v - 3.141592 / 2.0).cos() * 1.732050808;
        (
            3,
            [s + u * 2.0 * m, s - u * (m + n), s - u * (m - n)],
        )
    }
}

/// `stbtt__ray_intersect_bezier` -> (num_hits, hits)
fn ray_intersect_bezier(
    orig: [f32; 2],
    ray: [f32; 2],
    q0: [f32; 2],
    q1: [f32; 2],
    q2: [f32; 2],
) -> (usize, [[f32; 2]; 2]) {
    let mut hits = [[0.0f32; 2]; 2];
    let q0perp = q0[1] * ray[0] - q0[0] * ray[1];
    let q1perp = q1[1] * ray[0] - q1[0] * ray[1];
    let q2perp = q2[1] * ray[0] - q2[0] * ray[1];
    let roperp = orig[1] * ray[0] - orig[0] * ray[1];
    let a = q0perp - 2.0 * q1perp + q2perp;
    let b = q1perp - q0perp;
    let c = q0perp - roperp;
    let (mut s0, mut s1) = (0.0f32, 0.0f32);
    let mut num_s = 0usize;
    if a != 0.0 {
        let discr = b * b - a * c;
        if discr > 0.0 {
            let rcpna = -1.0 / a;
            let d = discr.sqrt();
            s0 = (b + d) * rcpna;
            s1 = (b - d) * rcpna;
            if (0.0..=1.0).contains(&s0) {
                num_s = 1;
            }
            if d > 0.0 && (0.0..=1.0).contains(&s1) {
                if num_s == 0 {
                    s0 = s1;
                }
                num_s += 1;
            }
        }
    } else {
        s0 = c / (-2.0 * b);
        if (0.0..=1.0).contains(&s0) {
            num_s = 1;
        }
    }
    if num_s == 0 {
        return (0, hits);
    }
    let rcp_len2 = 1.0 / (ray[0] * ray[0] + ray[1] * ray[1]);
    let (rayn_x, rayn_y) = (ray[0] * rcp_len2, ray[1] * rcp_len2);
    let q0d = q0[0] * rayn_x + q0[1] * rayn_y;
    let q1d = q1[0] * rayn_x + q1[1] * rayn_y;
    let q2d = q2[0] * rayn_x + q2[1] * rayn_y;
    let rod = orig[0] * rayn_x + orig[1] * rayn_y;
    let q10d = q1d - q0d;
    let q20d = q2d - q0d;
    let q0rd = q0d - rod;
    hits[0][0] = q0rd + s0 * (2.0 - 2.0 * s0) * q10d + s0 * s0 * q20d;
    hits[0][1] = a * s0 + b;
    if num_s > 1 {
        hits[1][0] = q0rd + s1 * (2.0 - 2.0 * s1) * q10d + s1 * s1 * q20d;
        hits[1][1] = a * s1 + b;
        (2, hits)
    } else {
        (1, hits)
    }
}

/// `stbtt__compute_crossings_x`: winding вдоль горизонтального луча.
fn compute_crossings_x(x: f32, y_in: f32, verts: &[Vertex]) -> i32 {
    let mut y = y_in;
    let y_frac = y % 1.0;
    if y_frac < 0.01 {
        y += 0.01;
    } else if y_frac > 0.99 {
        y -= 0.01;
    }
    let orig = [x, y];
    let ray = [1.0f32, 0.0];
    let mut winding: i32 = 0;
    for i in 0..verts.len() {
        if i == 0 {
            continue; // в C verts[i-1] при i==0 — UB; первая всегда move
        }
        let prev = verts[i - 1];
        let cur = verts[i];
        if cur.ty == VLINE {
            let (x0, y0) = (prev.x as i32, prev.y as i32);
            let (x1, y1) = (cur.x as i32, cur.y as i32);
            if y > y0.min(y1) as f32 && y < y0.max(y1) as f32 && x > x0.min(x1) as f32 {
                let x_inter = (y - y0 as f32) / (y1 - y0) as f32 * (x1 - x0) as f32 + x0 as f32;
                if x_inter < x {
                    winding += if y0 < y1 { 1 } else { -1 };
                }
            }
        }
        if cur.ty == VCURVE {
            let (x0, y0) = (prev.x as i32, prev.y as i32);
            let (x1, y1) = (cur.cx as i32, cur.cy as i32);
            let (x2, y2) = (cur.x as i32, cur.y as i32);
            let (ax, ay) = (x0.min(x1).min(x2), y0.min(y1).min(y2));
            let by = y0.max(y1).max(y2);
            if y > ay as f32 && y < by as f32 && x > ax as f32 {
                let q0 = [x0 as f32, y0 as f32];
                let q1 = [x1 as f32, y1 as f32];
                let q2 = [x2 as f32, y2 as f32];
                if q0 == q1 || q1 == q2 {
                    let (lx0, ly0) = (prev.x as i32, prev.y as i32);
                    let (lx1, ly1) = (cur.x as i32, cur.y as i32);
                    if y > ly0.min(ly1) as f32 && y < ly0.max(ly1) as f32 && x > lx0.min(lx1) as f32 {
                        let x_inter = (y - ly0 as f32) / (ly1 - ly0) as f32 * (lx1 - lx0) as f32 + lx0 as f32;
                        if x_inter < x {
                            winding += if ly0 < ly1 { 1 } else { -1 };
                        }
                    }
                } else {
                    let (num_hits, hits) = ray_intersect_bezier(orig, ray, q0, q1, q2);
                    if num_hits >= 1 && hits[0][0] < 0.0 {
                        winding += if hits[0][1] < 0.0 { -1 } else { 1 };
                    }
                    if num_hits >= 2 && hits[1][0] < 0.0 {
                        winding += if hits[1][1] < 0.0 { -1 } else { 1 };
                    }
                }
            }
        }
    }
    winding
}

impl<'a> FontInfo<'a> {
    /// `stbtt_GetGlyphSDF`. None если оба scale==0 или глиф пуст
    /// (в C — NULL в обоих случаях).
    pub fn glyph_sdf(
        &self,
        scale: f32,
        glyph: i32,
        padding: i32,
        onedge_value: u8,
        pixel_dist_scale: f32,
    ) -> Option<SdfBitmap> {
        let scale_x = scale;
        let mut scale_y = scale;
        if scale_x == 0.0 && scale_y == 0.0 {
            return None;
        }
        let (mut ix0, mut iy0, mut ix1, mut iy1) =
            self.glyph_bitmap_box_subpixel(glyph, scale, scale, 0.0, 0.0);
        if ix0 == ix1 || iy0 == iy1 {
            return None;
        }
        ix0 -= padding;
        iy0 -= padding;
        ix1 += padding;
        iy1 += padding;
        let (w, h) = (ix1 - ix0, iy1 - iy0);
        if w <= 0 || h <= 0 {
            return None;
        }
        scale_y = -scale_y; // y вниз в битмапе

        let verts = self.glyph_shape(glyph);
        let num_verts = verts.len();
        let mut precompute = vec![0f32; num_verts];
        for i in 0..num_verts {
            let j = if i == 0 { num_verts - 1 } else { i - 1 };
            let v = verts[i];
            if v.ty == VLINE {
                let (x0, y0) = (v.x as f32 * scale_x, v.y as f32 * scale_y);
                let (x1, y1) = (verts[j].x as f32 * scale_x, verts[j].y as f32 * scale_y);
                let dist = ((x1 - x0) * (x1 - x0) + (y1 - y0) * (y1 - y0)).sqrt();
                precompute[i] = if dist == 0.0 { 0.0 } else { 1.0 / dist };
            } else if v.ty == VCURVE {
                let (x2, y2) = (verts[j].x as f32 * scale_x, verts[j].y as f32 * scale_y);
                let (x1, y1) = (v.cx as f32 * scale_x, v.cy as f32 * scale_y);
                let (x0, y0) = (v.x as f32 * scale_x, v.y as f32 * scale_y);
                let bx = x0 - 2.0 * x1 + x2;
                let by = y0 - 2.0 * y1 + y2;
                let len2 = bx * bx + by * by;
                precompute[i] = if len2 != 0.0 { 1.0 / len2 } else { 0.0 };
            }
        }

        let mut data = vec![0u8; (w * h) as usize];
        for yy in iy0..iy1 {
            for xx in ix0..ix1 {
                let (sx, sy) = (xx as f32 + 0.5, yy as f32 + 0.5);
                let (x_g, y_g) = (sx / scale_x, sy / scale_y);
                let winding = compute_crossings_x(x_g, y_g, &verts);
                let mut min_dist = 999999.0f32;

                for i in 0..num_verts {
                    let v = verts[i];
                    let (x0, y0) = (v.x as f32 * scale_x, v.y as f32 * scale_y);
                    let dist2 = (x0 - sx) * (x0 - sx) + (y0 - sy) * (y0 - sy);
                    if dist2 < min_dist * min_dist {
                        min_dist = dist2.sqrt();
                    }
                    if v.ty == VLINE && i > 0 {
                        let pv = verts[i - 1];
                        let (x1, y1) = (pv.x as f32 * scale_x, pv.y as f32 * scale_y);
                        let dist = ((x1 - x0) * (y0 - sy) - (y1 - y0) * (x0 - sx)).abs() * precompute[i];
                        if dist < min_dist {
                            let (dx, dy) = (x1 - x0, y1 - y0);
                            let (px, py) = (x0 - sx, y0 - sy);
                            let denom = dx * dx + dy * dy;
                            if denom != 0.0 {
                                let t = -(px * dx + py * dy) / denom;
                                if (0.0..=1.0).contains(&t) {
                                    min_dist = dist;
                                }
                            }
                        }
                    } else if v.ty == VCURVE && i > 0 {
                        let pv = verts[i - 1];
                        let (x2, y2) = (pv.x as f32 * scale_x, pv.y as f32 * scale_y);
                        let (x1, y1) = (v.cx as f32 * scale_x, v.cy as f32 * scale_y);
                        let box_x0 = x0.min(x1).min(x2);
                        let box_y0 = y0.min(y1).min(y2);
                        let box_x1 = x0.max(x1).max(x2);
                        let box_y1 = y0.max(y1).max(y2);
                        if sx > box_x0 - min_dist
                            && sx < box_x1 + min_dist
                            && sy > box_y0 - min_dist
                            && sy < box_y1 + min_dist
                        {
                            let (ax, ay) = (x1 - x0, y1 - y0);
                            let (bx, by) = (x0 - 2.0 * x1 + x2, y0 - 2.0 * y1 + y2);
                            let (mx, my) = (x0 - sx, y0 - sy);
                            let a_inv = precompute[i];
                            let (num, res): (usize, [f32; 3]) = if a_inv == 0.0 {
                                let a = 3.0 * (ax * bx + ay * by);
                                let b = 2.0 * (ax * ax + ay * ay) + (mx * bx + my * by);
                                let c = mx * ax + my * ay;
                                if a == 0.0 {
                                    if b != 0.0 {
                                        (1, [-c / b, 0.0, 0.0])
                                    } else {
                                        (0, [0.0; 3])
                                    }
                                } else {
                                    let discr = b * b - 4.0 * a * c;
                                    if discr < 0.0 {
                                        (0, [0.0; 3])
                                    } else {
                                        let root = discr.sqrt();
                                        (2, [(-b - root) / (2.0 * a), (-b + root) / (2.0 * a), 0.0])
                                    }
                                }
                            } else {
                                let b = 3.0 * (ax * bx + ay * by) * a_inv;
                                let c = (2.0 * (ax * ax + ay * ay) + (mx * bx + my * by)) * a_inv;
                                let d = (mx * ax + my * ay) * a_inv;
                                solve_cubic(b, c, d)
                            };
                            for r_idx in 0..num.min(3) {
                                let t = res[r_idx];
                                if (0.0..=1.0).contains(&t) {
                                    let it = 1.0 - t;
                                    let px = it * it * x0 + 2.0 * t * it * x1 + t * t * x2;
                                    let py = it * it * y0 + 2.0 * t * it * y1 + t * t * y2;
                                    let d2 = (px - sx) * (px - sx) + (py - sy) * (py - sy);
                                    if d2 < min_dist * min_dist {
                                        min_dist = d2.sqrt();
                                    }
                                }
                            }
                        }
                    }
                }

                let signed = if winding == 0 { -min_dist } else { min_dist };
                let mut val = onedge_value as f32 + pixel_dist_scale * signed;
                if val < 0.0 {
                    val = 0.0;
                } else if val > 255.0 {
                    val = 255.0;
                }
                data[((yy - iy0) * w + (xx - ix0)) as usize] = val as u8;
            }
        }

        Some(SdfBitmap {
            pixels: data,
            width: w,
            height: h,
            xoff: ix0,
            yoff: iy0,
        })
    }

    pub fn codepoint_sdf(
        &self,
        scale: f32,
        codepoint: i32,
        padding: i32,
        onedge_value: u8,
        pixel_dist_scale: f32,
    ) -> Option<SdfBitmap> {
        self.glyph_sdf(scale, self.find_glyph_index(codepoint), padding, onedge_value, pixel_dist_scale)
    }
}

// ---------------------------------------------------------------------------
// Имена шрифтов / поиск по имени
// ---------------------------------------------------------------------------

/// `stbtt__CompareUTF8toUTF16_bigendian_prefix`:
/// длина совпавшего utf8-префикса или -1.
pub fn compare_utf8_to_utf16_bigendian_prefix(s1: &[u8], s2: &[u8]) -> i32 {
    let (len1, mut len2) = (s1.len() as i32, s2.len() as i32);
    let (mut i, mut j) = (0i32, 0usize); // j — индекс в s2
    let get = |k: usize| s2.get(k).copied().unwrap_or(0) as i32;
    while len2 >= 2 {
        let ch = get(j) * 256 + get(j + 1);
        if ch < 0x80 {
            if i >= len1 {
                return -1;
            }
            if s1[i as usize] as i32 != ch {
                return -1;
            }
            i += 1;
        } else if ch < 0x800 {
            if i + 1 >= len1 {
                return -1;
            }
            if s1[i as usize] as i32 != 0xc0 + (ch >> 6) {
                return -1;
            }
            i += 1;
            if s1[i as usize] as i32 != 0x80 + (ch & 0x3f) {
                return -1;
            }
            i += 1;
        } else if (0xd800..0xdc00).contains(&ch) {
            if len2 < 4 || i + 3 >= len1 {
                return -1;
            }
            let ch2 = get(j + 2) * 256 + get(j + 3);
            let c = ((ch - 0xd800) << 10) + (ch2 - 0xdc00) + 0x10000;
            if s1[i as usize] as i32 != 0xf0 + (c >> 18) {
                return -1;
            }
            i += 1;
            if s1[i as usize] as i32 != 0x80 + ((c >> 12) & 0x3f) {
                return -1;
            }
            i += 1;
            if s1[i as usize] as i32 != 0x80 + ((c >> 6) & 0x3f) {
                return -1;
            }
            i += 1;
            if s1[i as usize] as i32 != 0x80 + (c & 0x3f) {
                return -1;
            }
            i += 1;
            j += 2;
            len2 -= 2;
        } else if (0xdc00..0xe000).contains(&ch) {
            return -1;
        } else {
            if i + 2 >= len1 {
                return -1;
            }
            if s1[i as usize] as i32 != 0xe0 + (ch >> 12) {
                return -1;
            }
            i += 1;
            if s1[i as usize] as i32 != 0x80 + ((ch >> 6) & 0x3f) {
                return -1;
            }
            i += 1;
            if s1[i as usize] as i32 != 0x80 + (ch & 0x3f) {
                return -1;
            }
            i += 1;
        }
        j += 2;
        len2 -= 2;
    }
    if len2 != 0 {
        // исходный цикл крутится, пока len2 != 0; нечётная длина — в C
        // чтение за границей. Здесь считаем несовпадением.
        return -1;
    }
    i
}

/// `stbtt_CompareUTF8toUTF16_bigendian`
pub fn compare_utf8_to_utf16_bigendian(s1: &[u8], s2: &[u8]) -> bool {
    s1.len() as i32 == compare_utf8_to_utf16_bigendian_prefix(s1, s2)
}

impl<'a> FontInfo<'a> {
    /// `stbtt_GetFontNameString`: сырые байты строки (могут быть BE UTF-16).
    pub fn font_name_string(
        &self,
        platform_id: i32,
        encoding_id: i32,
        language_id: i32,
        name_id: i32,
    ) -> Option<&'a [u8]> {
        let fc = self.data;
        let nm = find_table(fc, self.fontstart.max(0) as u32, b"name") as usize;
        if nm == 0 {
            return None;
        }
        let count = tt_ushort(fc, nm + 2) as usize;
        let string_offset = nm + tt_ushort(fc, nm + 4) as usize;
        for i in 0..count {
            let loc = nm + 6 + 12 * i;
            if platform_id == tt_ushort(fc, loc) as i32
                && encoding_id == tt_ushort(fc, loc + 2) as i32
                && language_id == tt_ushort(fc, loc + 4) as i32
                && name_id == tt_ushort(fc, loc + 6) as i32
            {
                let len = tt_ushort(fc, loc + 8) as usize;
                let off = string_offset + tt_ushort(fc, loc + 10) as usize;
                return fc.get(off..off + len);
            }
        }
        None
    }
}

fn match_pair(data: &[u8], nm: usize, name: &[u8], target_id: i32, next_id: i32) -> bool {
    let count = tt_ushort(data, nm + 2) as i32;
    let string_offset = (nm + tt_ushort(data, nm + 4) as usize) as i32;
    for i in 0..count {
        let loc = nm as i32 + 6 + 12 * i;
        let id = tt_short(data, loc as usize + 6) as i32;
        if id != target_id {
            continue;
        }
        let platform = tt_ushort(data, loc as usize) as i32;
        let encoding = tt_ushort(data, loc as usize + 2) as i32;
        let language = tt_ushort(data, loc as usize + 4) as i32;
        let is_unicode =
            platform == 0 || (platform == 3 && encoding == 1) || (platform == 3 && encoding == 10);
        if !is_unicode {
            continue;
        }
        let slen = tt_ushort(data, loc as usize + 8) as i32;
        let off = string_offset + tt_ushort(data, loc as usize + 10) as i32;
        let s2 = slice_or_empty(data, off, slen);
        let matchlen = compare_utf8_to_utf16_bigendian_prefix(name, s2);
        if matchlen < 0 {
            continue;
        }
        // target_id+1 сразу следом, с той же кодировкой/языком?
        let next_loc = loc as usize + 12;
        let has_next = i + 1 < count
            && tt_ushort(data, next_loc + 6) as i32 == next_id
            && tt_ushort(data, next_loc) as i32 == platform
            && tt_ushort(data, next_loc + 2) as i32 == encoding
            && tt_ushort(data, next_loc + 4) as i32 == language;
        if has_next {
            let slen2 = tt_ushort(data, next_loc + 8) as i32;
            let off2 = string_offset + tt_ushort(data, next_loc + 10) as i32;
            if slen2 == 0 {
                if matchlen == name.len() as i32 {
                    return true;
                }
            } else if matchlen < name.len() as i32 && name[matchlen as usize] == b' ' {
                let m2 = matchlen + 1;
                let tail = &name[m2 as usize..];
                if compare_utf8_to_utf16_bigendian(tail, slice_or_empty(data, off2, slen2)) {
                    return true;
                }
            }
        } else if matchlen == name.len() as i32 {
            return true;
        }
    }
    false
}

fn slice_or_empty<'a>(data: &'a [u8], off: i32, len: i32) -> &'a [u8] {
    if off < 0 || len < 0 {
        return &[];
    }
    data.get(off as usize..off as usize + len as usize)
        .unwrap_or(&[])
}

fn matches_font(data: &[u8], offset: i32, name: &[u8], flags: i32) -> bool {
    if offset < 0 || !is_font_at(data, offset as usize) {
        return false;
    }
    let off = offset as u32;
    if flags != 0 {
        let hd = find_table(data, off, b"head") as usize;
        if hd == 0 {
            return false; // в C чтение с offset 0; защита
        }
        if (tt_ushort(data, hd + 44) & 7) as i32 != (flags & 7) {
            return false;
        }
    }
    let nm = find_table(data, off, b"name") as usize;
    if nm == 0 {
        return false;
    }
    if flags != 0 {
        match_pair(data, nm, name, 16, -1)
            || match_pair(data, nm, name, 1, -1)
            || match_pair(data, nm, name, 3, -1)
    } else {
        match_pair(data, nm, name, 16, 17)
            || match_pair(data, nm, name, 1, 2)
            || match_pair(data, nm, name, 3, -1)
    }
}

/// `stbtt_FindMatchingFont`: смещение шрифта или -1.
pub fn find_matching_font(fontdata: &[u8], name_utf8: &[u8], flags: i32) -> i32 {
    let mut i = 0i32;
    loop {
        let off = get_font_offset_for_index(fontdata, i);
        if off < 0 {
            return off;
        }
        if matches_font(fontdata, off, name_utf8, flags) {
            return off;
        }
        i += 1;
    }
}

// ---------------------------------------------------------------------------
// Свободные C-обёртки (паритет с именами stbtt_* из заголовка)
// ---------------------------------------------------------------------------

pub fn get_glyph_box(info: &FontInfo, glyph_index: i32) -> Option<BBox> {
    info.glyph_box(glyph_index)
}

pub fn get_codepoint_box(info: &FontInfo, codepoint: i32) -> Option<BBox> {
    info.codepoint_box(codepoint)
}

pub fn get_glyph_shape(info: &FontInfo, glyph_index: i32) -> Vec<Vertex> {
    info.glyph_shape(glyph_index)
}

pub fn get_codepoint_shape(info: &FontInfo, codepoint: i32) -> Vec<Vertex> {
    info.codepoint_shape(codepoint)
}

pub fn get_glyph_h_metrics(info: &FontInfo, glyph_index: i32) -> (i32, i32) {
    info.glyph_h_metrics(glyph_index)
}

pub fn get_codepoint_h_metrics(info: &FontInfo, codepoint: i32) -> (i32, i32) {
    info.codepoint_h_metrics(codepoint)
}

pub fn get_glyph_kern_advance(info: &FontInfo, g1: i32, g2: i32) -> i32 {
    info.glyph_kern_advance(g1, g2)
}

pub fn get_codepoint_kern_advance(info: &FontInfo, c1: i32, c2: i32) -> i32 {
    info.codepoint_kern_advance(c1, c2)
}

pub fn get_font_v_metrics(info: &FontInfo) -> (i32, i32, i32) {
    info.font_v_metrics()
}

pub fn get_font_v_metrics_os2(info: &FontInfo) -> Option<(i32, i32, i32)> {
    info.font_v_metrics_os2()
}

pub fn scale_for_pixel_height(info: &FontInfo, pixels: f32) -> f32 {
    info.scale_for_pixel_height(pixels)
}

pub fn scale_for_mapping_em_to_pixels(info: &FontInfo, pixels: f32) -> f32 {
    info.scale_for_mapping_em_to_pixels(pixels)
}

// ---------------------------------------------------------------------------
// Тесты: синтетический TTF, собранный байт-в-байт здесь же.
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn w16(buf: &mut [u8], off: usize, v: u16) {
        buf[off] = (v >> 8) as u8;
        buf[off + 1] = v as u8;
    }
    fn wi16(buf: &mut [u8], off: usize, v: i16) {
        w16(buf, off, v as u16);
    }
    fn w32(buf: &mut [u8], off: usize, v: u32) {
        buf[off] = (v >> 24) as u8;
        buf[off + 1] = (v >> 16) as u8;
        buf[off + 2] = (v >> 8) as u8;
        buf[off + 3] = v as u8;
    }

    /// Простой глиф: 1 контур, точки (x, y, on_curve), дельты i16.
    fn simple_glyph(points: &[(i16, i16, bool)], bbox: (i16, i16, i16, i16)) -> Vec<u8> {
        let n = points.len();
        let mut v = vec![0u8; 10 + 2 + 2 + n + 2 * n + 2 * n];
        wi16(&mut v, 0, 1);
        wi16(&mut v, 2, bbox.0);
        wi16(&mut v, 4, bbox.1);
        wi16(&mut v, 6, bbox.2);
        wi16(&mut v, 8, bbox.3);
        w16(&mut v, 10, (n - 1) as u16);
        // instructionLength = 0 уже
        let mut p = 14;
        for &(_, _, on) in points {
            v[p] = if on { 1 } else { 0 };
            p += 1;
        }
        let (mut px, mut py) = (0i16, 0i16);
        for &(x, _, _) in points {
            wi16(&mut v, p, x - px);
            px = x;
            p += 2;
        }
        for &(_, y, _) in points {
            wi16(&mut v, p, y - py);
            py = y;
            p += 2;
        }
        v.truncate(p);
        v
    }

    fn pad_even(v: &mut Vec<u8>) {
        if v.len() % 2 == 1 {
            v.push(0);
        }
    }

    /// Минимальный TTF: 4 глифа (0 пустой, 1 квадрат, 2 кривая, 3 compound=1+сдвиг).
    fn build_font() -> Vec<u8> {
        // glyf + loca (short format)
        let g1 = simple_glyph(
            &[(0, 0, true), (500, 0, true), (500, 500, true), (0, 500, true)],
            (0, 0, 500, 500),
        );
        let g2 = simple_glyph(
            &[(0, 0, true), (250, 600, false), (500, 0, true)],
            (0, 0, 500, 600),
        );
        // compound: flags=ARG_WORDS|XY_VALUES|WE_HAVE_A_SCALE(0xB), glyph 1, dx=100, dy=0, scale=1.0
        let mut g3 = vec![0u8; 10 + 2 + 2 + 2 + 2 + 2];
        wi16(&mut g3, 0, -1);
        wi16(&mut g3, 2, 100);
        wi16(&mut g3, 4, 0);
        wi16(&mut g3, 6, 600);
        wi16(&mut g3, 8, 500);
        w16(&mut g3, 10, 0x000B);
        w16(&mut g3, 12, 1);
        wi16(&mut g3, 14, 100);
        wi16(&mut g3, 16, 0);
        wi16(&mut g3, 18, 16384);

        let mut glyf: Vec<u8> = Vec::new();
        let mut loca_offsets: Vec<u16> = Vec::new();
        loca_offsets.push(0); // glyph0 пуст: начало == конец
        let off1 = glyf.len() as u16 / 2;
        loca_offsets.push(off1);
        glyf.extend_from_slice(&g1);
        pad_even(&mut glyf);
        loca_offsets.push((glyf.len() / 2) as u16);
        glyf.extend_from_slice(&g2);
        pad_even(&mut glyf);
        loca_offsets.push((glyf.len() / 2) as u16);
        glyf.extend_from_slice(&g3);
        pad_even(&mut glyf);
        loca_offsets.push((glyf.len() / 2) as u16);
        let mut loca = vec![0u8; loca_offsets.len() * 2];
        for (i, o) in loca_offsets.iter().enumerate() {
            w16(&mut loca, i * 2, *o);
        }

        // head (54)
        let mut head = vec![0u8; 54];
        w16(&mut head, 18, 2048); // unitsPerEm
        wi16(&mut head, 36, 0);
        wi16(&mut head, 38, -200);
        wi16(&mut head, 40, 600);
        wi16(&mut head, 42, 600);
        wi16(&mut head, 50, 0); // indexToLocFormat = 0 (short)
        // hhea (36)
        let mut hhea = vec![0u8; 36];
        wi16(&mut hhea, 4, 800);
        wi16(&mut hhea, 6, -200);
        wi16(&mut hhea, 8, 100);
        w16(&mut hhea, 34, 4); // numOfLongHorMetrics
        // hmtx: (advance, lsb) * 4
        let mut hmtx = vec![0u8; 16];
        let mets = [(600i16, 0i16), (600, 10), (600, 0), (600, 100)];
        for (i, (a, l)) in mets.iter().enumerate() {
            wi16(&mut hmtx, i * 4, *a);
            wi16(&mut hmtx, i * 4 + 2, *l);
        }
        // maxp
        let mut maxp = vec![0u8; 6];
        w16(&mut maxp, 4, 4);
        // cmap format 4: 'A'(65) -> glyph 1, sentinel
        let mut cmap = vec![0u8; 12 + 32];
        w16(&mut cmap, 2, 1); // numTables
        w16(&mut cmap, 4, 3); // platform MS
        w16(&mut cmap, 6, 1); // encoding BMP
        w32(&mut cmap, 8, 12); // offset to subtable
        let s = 12;
        w16(&mut cmap, s, 4); // format
        w16(&mut cmap, s + 2, 32); // length
        w16(&mut cmap, s + 6, 4); // segCountX2 (segCount=2)
        w16(&mut cmap, s + 8, 4); // searchRange
        w16(&mut cmap, s + 10, 1); // entrySelector
        // rangeShift = 0
        w16(&mut cmap, s + 14, 65);
        w16(&mut cmap, s + 16, 0xFFFF); // endCount
        // reservedPad at s+18 = 0
        w16(&mut cmap, s + 20, 65);
        w16(&mut cmap, s + 22, 0xFFFF); // startCount
        wi16(&mut cmap, s + 24, 1 - 65); // idDelta[0]
        wi16(&mut cmap, s + 26, 1); // idDelta[1] sentinel
        // idRangeOffset = 0,0
        // kern: 1 пара (1,1) -> -50
        let mut kern = vec![0u8; 24];
        w16(&mut kern, 2, 1); // numTables
        w16(&mut kern, 6, 24); // subtable length
        w16(&mut kern, 8, 1); // coverage: horizontal, format 0
        w16(&mut kern, 10, 1); // nPairs
        w16(&mut kern, 18, 1);
        w16(&mut kern, 20, 1);
        wi16(&mut kern, 22, -50);
        // name: "Test" UTF-16BE, platform3 enc1 lang0x409 nameID1
        let mut name = vec![0u8; 18 + 8];
        w16(&mut name, 2, 1); // count
        w16(&mut name, 4, 18); // stringOffset
        w16(&mut name, 6, 3);
        w16(&mut name, 8, 1);
        w16(&mut name, 10, 0x0409);
        w16(&mut name, 12, 1);
        w16(&mut name, 14, 8); // length bytes
        // offset 0
        let utf16 = [0u8, b'T', 0, b'e', 0, b's', 0, b't'];
        name[18..26].copy_from_slice(&utf16);
        // OS/2 (78)
        let mut os2 = vec![0u8; 78];
        wi16(&mut os2, 68, 700);
        wi16(&mut os2, 70, -300);
        wi16(&mut os2, 72, 25);

        let tables: Vec<(&[u8; 4], Vec<u8>)> = vec![
            (b"cmap", cmap),
            (b"glyf", glyf),
            (b"head", head),
            (b"hhea", hhea),
            (b"hmtx", hmtx),
            (b"kern", kern),
            (b"loca", loca),
            (b"maxp", maxp),
            (b"name", name),
            (b"OS/2", os2),
        ];
        let n = tables.len();
        let header_len = 12 + 16 * n;
        let total: usize = tables.iter().map(|(_, d)| d.len()).sum::<usize>() + header_len + 4 * n;
        let mut font = vec![0u8; total];
        w32(&mut font, 0, 0x0001_0000);
        w16(&mut font, 4, n as u16);
        let mut off = header_len;
        for (i, (tag, data)) in tables.iter().enumerate() {
            let loc = 12 + 16 * i;
            font[loc..loc + 4].copy_from_slice(&tag[..]);
            w32(&mut font, loc + 8, off as u32);
            w32(&mut font, loc + 12, data.len() as u32);
            font[off..off + data.len()].copy_from_slice(data);
            off += data.len();
            off = (off + 3) & !3;
        }
        font.truncate(off);
        font
    }

    #[test]
    fn ttc_offsets_and_counts() {
        let font = build_font();
        assert_eq!(get_number_of_fonts(&font), 1);
        assert_eq!(get_font_offset_for_index(&font, 0), 0);
        assert_eq!(get_font_offset_for_index(&font, 1), -1);
        assert_eq!(get_font_offset_for_index(&font, -1), -1);

        // Синтетический TTC из двух копий.
        // В настоящем TTC смещения таблиц абсолютны от начала файла,
        // поэтому копии сдвигаем (как сделал бы реальный сборщик TTC).
        let shifted = |base: usize| -> Vec<u8> {
            let mut f = font.clone();
            let n = tt_ushort(&f, 4) as usize;
            for i in 0..n {
                let loc = 12 + 16 * i;
                let off = tt_ulong(&f, loc + 8);
                w32(&mut f, loc + 8, off + base as u32);
            }
            f
        };
        let mut ttc = vec![0u8; 20];
        ttc[0..4].copy_from_slice(b"ttcf");
        w32(&mut ttc, 4, 0x0001_0000);
        w32(&mut ttc, 8, 2);
        w32(&mut ttc, 12, 20);
        w32(&mut ttc, 16, 20 + font.len() as u32);
        ttc.extend_from_slice(&shifted(20));
        ttc.extend_from_slice(&shifted(20 + font.len()));
        assert_eq!(get_number_of_fonts(&ttc), 2);
        assert_eq!(get_font_offset_for_index(&ttc, 0), 20);
        assert_eq!(get_font_offset_for_index(&ttc, 1), 20 + font.len() as i32);
        assert_eq!(get_font_offset_for_index(&ttc, 2), -1);
        let info = FontInfo::new(&ttc, get_font_offset_for_index(&ttc, 1)).unwrap();
        assert_eq!(info.find_glyph_index(b'A' as i32), 1);
    }

    #[test]
    fn init_and_tables() {
        let font = build_font();
        let info = FontInfo::new(&font, 0).expect("init");
        assert_eq!(info.num_glyphs, 4);
        assert_ne!(info.index_map, 0);
        assert_eq!(info.index_to_loc_format, 0);
        assert!(info.head > 0 && info.hhea > 0 && info.hmtx > 0 && info.glyf > 0 && info.loca > 0);
        assert_ne!(info.kern, 0);
        assert_eq!(info.cff.size, 0);
        // битый/пустой вход
        assert!(FontInfo::new(&[], 0).is_none());
        assert!(FontInfo::new(&font[..20], 0).is_none());
    }

    #[test]
    fn cmap4_and_metrics() {
        let font = build_font();
        let info = FontInfo::new(&font, 0).unwrap();
        assert_eq!(info.find_glyph_index('A' as i32), 1);
        assert_eq!(info.find_glyph_index(' ' as i32), 0); // нет в cmap -> 0
        assert_eq!(info.find_glyph_index('B' as i32), 0); // попадёт в sentinel-сегмент -> 0
        assert_eq!(info.find_glyph_index(0x1_0000), 0);

        assert_eq!(info.font_v_metrics(), (800, -200, 100));
        assert_eq!(info.font_v_metrics_os2(), Some((700, -300, 25)));
        assert_eq!(info.font_bounding_box(), (0, -200, 600, 600));
        assert_eq!(info.glyph_h_metrics(1), (600, 10));
        assert_eq!(info.glyph_h_metrics(3), (600, 100));
        assert_eq!(info.codepoint_h_metrics('A' as i32), (600, 10));
        assert_eq!(info.glyph_kern_advance(1, 1), -50);
        assert_eq!(info.glyph_kern_advance(1, 2), 0);
        assert_eq!(info.codepoint_kern_advance('A' as i32, 'A' as i32), -50);
        assert!((info.scale_for_pixel_height(1000.0) - 1.0).abs() < 1e-6);
        assert!((info.scale_for_mapping_em_to_pixels(2048.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn glyph_boxes_and_shapes() {
        let font = build_font();
        let info = FontInfo::new(&font, 0).unwrap();
        assert_eq!(info.glyph_box(1), Some((0, 0, 500, 500)));
        assert_eq!(info.glyph_box(2), Some((0, 0, 500, 600)));
        assert_eq!(info.codepoint_box('A' as i32), Some((0, 0, 500, 500)));
        assert_eq!(info.glyph_box(0), None); // пустой глиф 0
        assert!(info.is_glyph_empty(0));
        assert!(!info.is_glyph_empty(1));
        assert!(info.is_glyph_empty(99));

        // Квадрат: move + 3 line + close line
        let sq = info.glyph_shape(1);
        assert_eq!(sq.len(), 5);
        assert_eq!(sq[0].ty, VMOVE);
        assert_eq!((sq[0].x, sq[0].y), (0, 0));
        assert!(sq[1..].iter().all(|v| v.ty == VLINE));
        assert_eq!((sq[1].x, sq[1].y), (500, 0));
        assert_eq!((sq[2].x, sq[2].y), (500, 500));
        assert_eq!((sq[4].x, sq[4].y), (0, 0));

        // Кривая: move + curve(cx,cy=250,600) + close line
        let cv = info.glyph_shape(2);
        assert_eq!(cv.len(), 3);
        assert_eq!(cv[1].ty, VCURVE);
        assert_eq!((cv[1].cx, cv[1].cy), (250, 600));
        assert_eq!((cv[1].x, cv[1].y), (500, 0));

        // Compound: квадрат компонента сдвинут на +100 по X, scale=1
        let comp = info.glyph_shape(3);
        assert_eq!(comp.len(), 5);
        assert_eq!((comp[0].x, comp[0].y), (100, 0));
        assert_eq!((comp[2].x, comp[2].y), (600, 500));

        let sh = info.codepoint_shape('A' as i32);
        assert_eq!(sh.len(), 5);
    }

    #[test]
    fn bitmaps() {
        let font = build_font();
        let info = FontInfo::new(&font, 0).unwrap();
        let scale = info.scale_for_pixel_height(20.0); // 0.02
        assert_eq!(info.glyph_bitmap_box(1, scale, scale), (0, -10, 10, 0));
        assert_eq!(info.codepoint_bitmap_box('A' as i32, scale, scale), (0, -10, 10, 0));

        let bm = info.codepoint_bitmap(scale, scale, 'A' as i32).unwrap();
        assert_eq!((bm.width, bm.height), (10, 10));
        assert_eq!((bm.xoff, bm.yoff), (0, -10));
        assert_eq!(bm.pixels.len(), 100);
        // Квадрат глифа ровно заполняет bitmap box 10x10 — все пиксели 255
        assert_eq!(bm.pixels[5 * 10 + 5], 255);
        assert_eq!(bm.pixels[0], 255);
        assert_eq!(bm.pixels[9 * 10 + 9], 255);
        assert_eq!(bm.pixels.iter().filter(|&&p| p > 0).count(), 100);

        // Make в буфер 10x10 со страйдом 12
        let mut out = vec![0u8; 12 * 10];
        info.make_codepoint_bitmap(&mut out, 10, 10, 12, scale, scale, 'A' as i32);
        assert_eq!(out[5 * 12 + 5], 255);
        assert_eq!(out[5 * 12 + 11], 0); // паддинг страйда не тронут

        // Пустой кодпоинт: размеры 0
        let empty = info.codepoint_bitmap(scale, scale, ' ' as i32).unwrap();
        assert_eq!((empty.width, empty.height), (0, 0));
        // Оба scale == 0 -> None
        assert!(info.glyph_bitmap(0.0, 0.0, 1).is_none());
    }

    #[test]
    fn rasterize_manual_square() {
        let mut verts = vec![
            Vertex::new(VMOVE, 0, 0, 0, 0),
            Vertex::new(VLINE, 10, 0, 0, 0),
            Vertex::new(VLINE, 10, 10, 0, 0),
            Vertex::new(VLINE, 0, 10, 0, 0),
            Vertex::new(VLINE, 0, 0, 0, 0),
        ];
        let mut pixels = vec![0u8; 12 * 12];
        {
            let mut bm = Bitmap {
                w: 12,
                h: 12,
                stride: 12,
                pixels: &mut pixels,
            };
            // invert: y_down = -y + shift_y; shift_y=11 -> квадрат в строках 1..11
            rasterize(&mut bm, 0.35, &verts, 1.0, 1.0, 1.0, 11.0, 0, 0, true);
        }
        verts.clear();
        // квадрат [1..11]x[1..11] в y-вниз
        assert_eq!(pixels[6 * 12 + 6], 255);
        assert_eq!(pixels[0], 0);
        let filled = pixels.iter().filter(|&&p| p == 255).count();
        assert!(filled >= 90, "filled={filled}");
    }

    #[test]
    fn sdf_basic() {
        let font = build_font();
        let info = FontInfo::new(&font, 0).unwrap();
        let scale = info.scale_for_pixel_height(20.0);
        let sdf = info
            .codepoint_sdf(scale, 'A' as i32, 3, 180, 36.0)
            .expect("sdf");
        assert_eq!((sdf.width, sdf.height), (16, 16));
        let center = sdf.pixels[8 * 16 + 8] as i32;
        assert!(center > 180, "center={center} должен быть внутри контура");
        let corner = sdf.pixels[0] as i32;
        assert!(corner < 180, "corner={corner} должен быть снаружи");
        assert!(info.glyph_sdf(0.0, 1, 3, 180, 36.0).is_none());
    }

    #[test]
    fn baked_and_packed() {
        let font = build_font();
        let mut pixels = vec![0u8; 128 * 128];
        let mut chardata = vec![BakedChar::default(); 1];
        let bottom = bake_font_bitmap(&font, 0, 20.0, &mut pixels, 128, 128, 'A' as i32, 1, &mut chardata);
        assert!(bottom > 1);
        assert_eq!(chardata[0].x1 - chardata[0].x0, 10);
        assert_eq!(chardata[0].y1 - chardata[0].y0, 10);
        assert!(pixels.iter().any(|&p| p > 0));

        let (mut x, mut y) = (0.0f32, 0.0f32);
        let q = get_baked_quad(&chardata, 128, 128, 0, &mut x, &mut y, true);
        assert!((q.s1 - q.s0 - 10.0 / 128.0).abs() < 1e-6);
        assert!(x > 0.0); // xpos продвинулся на xadvance

        // Packed
        let mut ctx = PackContext::new(128, 128, 128, 1);
        ctx.set_oversampling(1, 1);
        let mut ranges = vec![PackRange::new(20.0, 'A' as i32, 1)];
        assert!(ctx.pack_font_ranges(&font, 0, &mut ranges));
        let pc = ranges[0].chardata_for_range[0];
        assert!(pc.x1 > pc.x0 && pc.y1 > pc.y0);
        assert!(ctx.pixels.iter().any(|&p| p > 0));
        let (mut px, mut py) = (0.0f32, 0.0f32);
        let q2 = get_packed_quad(&ranges[0].chardata_for_range, 128, 128, 0, &mut px, &mut py, true);
        assert!(q2.x1 > q2.x0);
        ctx.pack_end();

        // Oversampling 2x2 через prefilter-путь
        let mut ctx2 = PackContext::new(256, 256, 256, 1);
        ctx2.set_oversampling(2, 2);
        let mut ranges2 = vec![PackRange::new(20.0, 'A' as i32, 1)];
        assert!(ctx2.pack_font_ranges(&font, 0, &mut ranges2));
        assert!(ctx2.pixels.iter().any(|&p| p > 0));
    }

    #[test]
    fn name_matching() {
        let font = build_font();
        let info = FontInfo::new(&font, 0).unwrap();
        let s = info.font_name_string(3, 1, MS_LANG_ENGLISH, 1).expect("name");
        assert_eq!(s, &[0, b'T', 0, b'e', 0, b's', 0, b't']);
        assert!(info.font_name_string(3, 1, MS_LANG_ENGLISH, 99).is_none());
        assert!(compare_utf8_to_utf16_bigendian(b"Test", s));
        assert!(!compare_utf8_to_utf16_bigendian(b"Tesx", s));
        assert!(!compare_utf8_to_utf16_bigendian(b"Test", b"Test")); // не UTF16BE
        assert_eq!(find_matching_font(&font, b"Test", 0), 0);
        assert_eq!(find_matching_font(&font, b"Nope", 0), -1);
    }

    #[test]
    fn buf_helpers() {
        let data = [1u8, 2, 3, 4, 5];
        let mut b = Buf::new(&data);
        assert_eq!(b.get8(), 1);
        assert_eq!(b.peek8(), 2);
        assert_eq!(b.get16(), 0x0203);
        b.seek(99);
        assert_eq!(b.cursor, b.size);
        assert_eq!(b.get8(), 0);
        let r = Buf::new(&data).buf_range(1, 2);
        assert_eq!(r.size, 2);
        assert_eq!(r.data, &[2, 3, 4, 5]);
        let bad = Buf::new(&data).buf_range(4, 9);
        assert_eq!(bad.size, 0);
    }

    /// Реальный системный шрифт, если есть: Liberation Sans.
    #[test]
    fn real_system_font_if_present() {
        let path = "/usr/share/fonts/liberation/LiberationSans-Regular.ttf";
        let Ok(data) = std::fs::read(path) else {
            return; // нет шрифта в окружении — синтетические тесты выше достаточны
        };
        let info = FontInfo::new(&data, 0).expect("real font init");
        assert!(info.num_glyphs > 100);
        let ga = info.find_glyph_index('A' as i32);
        assert!(ga > 0, "A glyph={ga}");
        let shape = info.glyph_shape(ga);
        assert!(!shape.is_empty(), "shape A пустой");
        assert_eq!(info.codepoint_shape('A' as i32).len(), shape.len());
        let scale = info.scale_for_pixel_height(20.0);
        let bm = info.codepoint_bitmap(scale, scale, 'A' as i32).expect("bitmap");
        assert!(bm.width > 0 && bm.height > 0);
        assert!(bm.pixels.iter().any(|&p| p > 0));
        assert!(bm.pixels.iter().any(|&p| p == 255));
        let (adv, _) = info.codepoint_h_metrics('A' as i32);
        assert!(adv > 0);
        // SDF на настоящем глифе
        let sdf = info.codepoint_sdf(scale, 'A' as i32, 3, 180, 36.0).expect("sdf");
        assert!(sdf.pixels.iter().any(|&p| p > 180));
        assert!(sdf.pixels.iter().any(|&p| p < 180));
    }

    /// Реальный CFF/OTF (Type2 charstrings), если есть в окружении.
    #[test]
    fn real_cff_font_if_present() {
        let path = "/usr/share/fonts/gsfonts/C059-Roman.otf";
        let Ok(data) = std::fs::read(path) else {
            return;
        };
        let info = FontInfo::new(&data, 0).expect("cff init");
        assert_ne!(info.cff.size, 0);
        let ga = info.find_glyph_index('A' as i32);
        assert!(ga > 0);
        let shape = info.glyph_shape(ga);
        assert!(!shape.is_empty(), "CFF shape A пустой");
        assert!(shape.iter().any(|v| v.ty == VCUBIC), "ожидаются кубики Type2");
        assert!(!info.is_glyph_empty(ga));
        let scale = info.scale_for_pixel_height(20.0);
        let bm = info.codepoint_bitmap(scale, scale, 'A' as i32).expect("cff bitmap");
        assert!(bm.pixels.iter().any(|&p| p == 255));
    }
}
