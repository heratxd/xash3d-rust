// =====================================================================
// Форматные загрузчики/сохранения (img_tga.c/img_bmp.c/img_dds.c/img_wad.c)
// и dispatch Image_Load/Image_Save (FS_LoadImage/FS_SaveImage, img_main.c).
// Логика — state+slice варианты; C-обёртки — глобал `image` + std::fs.
// Трейты ByteImageCodec/ByteImageSaver: конкретные кодеки отделены от
// dispatch (интегратор сможет подменить на sibling-крейты без изменения тел).
// =====================================================================

pub trait ByteImageCodec {
    fn load_state(&self, st: &mut imglib_t, name: &str, buf: &[u8]) -> qboolean;
}
pub trait ByteImageSaver {
    fn encode(&self, pix: &rgbdata_t, pixels: &[u8], palette: &[u8]) -> Option<Vec<u8>>;
}

pub struct TgaCodec;
pub struct BmpCodec;
pub struct DdsCodec;
pub struct WadCodec(pub fn(&mut imglib_t, &str, &[u8]) -> qboolean);
pub struct TgaSaver;
pub struct BmpSaver;

impl ByteImageCodec for TgaCodec {
    fn load_state(&self, st: &mut imglib_t, name: &str, buf: &[u8]) -> qboolean { load_tga_state(st, name, buf) }
}
impl ByteImageCodec for BmpCodec {
    fn load_state(&self, st: &mut imglib_t, name: &str, buf: &[u8]) -> qboolean { load_bmp_state(st, name, buf) }
}
impl ByteImageCodec for DdsCodec {
    fn load_state(&self, st: &mut imglib_t, name: &str, buf: &[u8]) -> qboolean { load_dds_state(st, name, buf) }
}
impl ByteImageCodec for WadCodec {
    fn load_state(&self, st: &mut imglib_t, name: &str, buf: &[u8]) -> qboolean { (self.0)(st, name, buf) }
}
impl ByteImageSaver for TgaSaver {
    fn encode(&self, pix: &rgbdata_t, pixels: &[u8], _palette: &[u8]) -> Option<Vec<u8>> { encode_tga_bytes(pix, pixels) }
}
impl ByteImageSaver for BmpSaver {
    fn encode(&self, pix: &rgbdata_t, pixels: &[u8], palette: &[u8]) -> Option<Vec<u8>> { encode_bmp_bytes(pix, pixels, palette) }
}

pub static TGA_CODEC: TgaCodec = TgaCodec;
pub static BMP_CODEC: BmpCodec = BmpCodec;
pub static DDS_CODEC: DdsCodec = DdsCodec;
pub static MIP_CODEC: WadCodec = WadCodec(load_mip_state);
pub static MDL_CODEC: WadCodec = WadCodec(load_mdl_state);
pub static SPR_CODEC: WadCodec = WadCodec(load_spr_state);
pub static LMP_CODEC: WadCodec = WadCodec(load_lmp_state);
pub static FNT_CODEC: WadCodec = WadCodec(load_fnt_state);
pub static PAL_CODEC: WadCodec = WadCodec(load_pal_state);
pub static TGA_SAVER: TgaSaver = TgaSaver;
pub static BMP_SAVER: BmpSaver = BmpSaver;

/// Порядок и hint — таблица load_game из img_utils.c:131-143.
pub fn load_codec_for_ext(ext: &str) -> Option<(&'static dyn ByteImageCodec, image_hint_t)> {
    Some(match ext.to_ascii_lowercase().as_str() {
        "dds" => (&DDS_CODEC as &dyn ByteImageCodec, image_hint_t::IL_HINT_NO),
        "bmp" => (&BMP_CODEC as &dyn ByteImageCodec, image_hint_t::IL_HINT_NO),
        "tga" => (&TGA_CODEC as &dyn ByteImageCodec, image_hint_t::IL_HINT_NO),
        "mip" => (&MIP_CODEC as &dyn ByteImageCodec, image_hint_t::IL_HINT_NO),
        "mdl" => (&MDL_CODEC as &dyn ByteImageCodec, image_hint_t::IL_HINT_HL),
        "spr" => (&SPR_CODEC as &dyn ByteImageCodec, image_hint_t::IL_HINT_HL),
        "lmp" => (&LMP_CODEC as &dyn ByteImageCodec, image_hint_t::IL_HINT_HL),
        "fnt" => (&FNT_CODEC as &dyn ByteImageCodec, image_hint_t::IL_HINT_HL),
        "pal" => (&PAL_CODEC as &dyn ByteImageCodec, image_hint_t::IL_HINT_NO),
        _ => return None,
    })
}

pub fn load_order() -> [&'static str; 9] { ["dds", "bmp", "tga", "mip", "mdl", "spr", "lmp", "fnt", "pal"] }

pub fn saver_for_ext(ext: &str) -> Option<&'static dyn ByteImageSaver> {
    Some(match ext.to_ascii_lowercase().as_str() {
        "tga" => &TGA_SAVER as &dyn ByteImageSaver,
        "bmp" => &BMP_SAVER as &dyn ByteImageSaver,
        _ => return None,
    })
}

fn write_file_bytes(name: &str, data: &[u8]) -> bool {
    if name.is_empty() { return false; }
    std::fs::write(name, data).is_ok()
}

// ===================== TGA (img_tga.c) =====================

pub fn load_tga_state(st: &mut imglib_t, name: &str, buf: &[u8]) -> qboolean {
    if buf.len() < 18 { return qboolean::False; }
    let id_length = buf[0] as usize;
    let image_type = buf[2];
    let colormap_index = le16(buf, 4);
    let colormap_length = le16(buf, 6) as usize;
    let colormap_size = buf[8];
    let width = le16(buf, 12);
    let height = le16(buf, 14);
    let pixel_size = buf[16];
    let attributes = buf[17];
    let mut pos = 18usize + id_length;
    if pos > buf.len() { return qboolean::False; }
    st.width = width;
    st.height = height;
    if !valid_size_state(st) { return qboolean::False; }
    st.r#type = PF_RGBA_32;
    let mut palette = [[0u8; 4]; 256];
    match image_type {
        1 | 9 => {
            if pixel_size != 8 { return qboolean::False; }
            if colormap_length > 256 { return qboolean::False; }
            if colormap_index != 0 { return qboolean::False; }
            let entry = match colormap_size { 24 => 3, 32 => 4, _ => return qboolean::False };
            if pos + colormap_length * entry > buf.len() { return qboolean::False; }
            for i in 0..colormap_length {
                palette[i][2] = buf[pos]; palette[i][1] = buf[pos + 1]; palette[i][0] = buf[pos + 2];
                palette[i][3] = if entry == 4 { buf[pos + 3] } else { 255 };
                pos += entry;
            }
        }
        2 | 10 => {
            if pixel_size != 32 && pixel_size != 24 { return qboolean::False; }
        }
        3 | 11 => {
            if pixel_size != 8 && pixel_size != 16 { return qboolean::False; }
        }
        _ => return qboolean::False,
    }
    if name_contains_ci(name, "_luma") { st.flags |= IMAGE_HAS_LUMA; }
    let (columns, rows) = (width as usize, height as usize);
    st.size = columns * rows * 4;
    let mut out = vec![0u8; st.size];
    let dontflip = check_flag_state(st, IL_DONTFLIP_TGA) == qboolean::True;
    let (mut pixbuf, row_inc): (i64, i64) = if !dontflip && (attributes & 0x20) != 0 {
        (0, 0)
    } else {
        ((rows as i64 - 1) * columns as i64 * 4, -(columns as i64) * 4 * 2)
    };
    let compressed = image_type == 9 || image_type == 10 || image_type == 11;
    let (mut row, mut col) = (0usize, 0usize);
    let (mut red, mut green, mut blue, mut alpha) = (0u8, 0u8, 0u8, 0u8);
    while row < rows {
        let (mut pixelcount, mut readpixelcount): (i64, i64) = (0x10000, 0x10000);
        if compressed {
            if pos >= buf.len() { return qboolean::False; }
            pixelcount = buf[pos] as i64; pos += 1;
            if (pixelcount & 0x80) != 0 { readpixelcount = 1; }
            pixelcount = 1 + (pixelcount & 0x7F);
        }
        while pixelcount > 0 && row < rows {
            pixelcount -= 1;
            if readpixelcount > 0 {
                readpixelcount -= 1;
                match image_type {
                    1 | 9 => {
                        if pos >= buf.len() { return qboolean::False; }
                        blue = buf[pos]; pos += 1;
                        if (blue as usize) < colormap_length {
                            let e = palette[blue as usize];
                            red = e[0]; green = e[1]; alpha = e[3]; blue = e[2];
                            if alpha != 255 { st.flags |= IMAGE_HAS_ALPHA; }
                        } else { red = 255; green = 255; blue = 255; alpha = 255; }
                    }
                    2 | 10 => {
                        if pos + 3 > buf.len() { return qboolean::False; }
                        blue = buf[pos]; green = buf[pos + 1]; red = buf[pos + 2]; pos += 3;
                        alpha = 255;
                        if pixel_size == 32 {
                            if pos >= buf.len() { return qboolean::False; }
                            alpha = buf[pos]; pos += 1;
                            if alpha != 255 { st.flags |= IMAGE_HAS_ALPHA; }
                        }
                    }
                    3 | 11 => {
                        if pos >= buf.len() { return qboolean::False; }
                        blue = buf[pos]; green = buf[pos]; red = buf[pos]; pos += 1;
                        if pixel_size == 16 {
                            if pos >= buf.len() { return qboolean::False; }
                            alpha = buf[pos]; pos += 1;
                            if alpha != 255 { st.flags |= IMAGE_HAS_ALPHA; }
                        } else { alpha = 255; }
                    }
                    _ => return qboolean::False,
                }
            }
            if red != green || green != blue { st.flags |= IMAGE_HAS_COLOR; }
            let p = pixbuf as usize;
            if p + 4 > out.len() { return qboolean::False; }
            out[p] = red; out[p + 1] = green; out[p + 2] = blue; out[p + 3] = alpha;
            pixbuf += 4;
            col += 1;
            if col == columns {
                row += 1; col = 0; pixbuf += row_inc;
            }
        }
    }
    st.rgba = alloc_from_slice(&out);
    qboolean::from(!st.rgba.is_null() || st.size == 0)
}

pub fn encode_tga_bytes(pix: &rgbdata_t, pixels: &[u8]) -> Option<Vec<u8>> {
    let pixel_size = match pix.r#type {
        PF_RGB_24 | PF_BGR_24 => 3usize,
        PF_RGBA_32 | PF_BGRA_32 => 4usize,
        _ => return None,
    };
    let has_alpha = (pix.flags & IMAGE_HAS_ALPHA) != 0;
    if has_alpha && pixel_size == 3 { return None; } // в C тут выход за буфер
    let (w, h) = (pix.width as usize, pix.height as usize);
    if pixels.len() < w * h * pixel_size { return None; }
    const COMMENT: &[u8] = b"Generated by Xash ImageLib";
    let mut out = vec![0u8; 18 + COMMENT.len() + w * h * if has_alpha { 4 } else { 3 }];
    out[0] = COMMENT.len() as u8;
    out[2] = 2;
    put_le16(&mut out, 12, pix.width);
    put_le16(&mut out, 14, pix.height);
    out[16] = if has_alpha { 32 } else { 24 };
    out[17] = if has_alpha { 8 } else { 0 };
    out[18..18 + COMMENT.len()].copy_from_slice(COMMENT);
    let mut o = 18 + COMMENT.len();
    let swap_rb = pix.r#type == PF_RGB_24 || pix.r#type == PF_RGBA_32;
    for y in (0..h).rev() {
        let row = y * w * pixel_size;
        for x in 0..w {
            let s = row + x * pixel_size;
            if swap_rb {
                out[o] = pixels[s + 2]; out[o + 1] = pixels[s + 1]; out[o + 2] = pixels[s];
            } else {
                out[o] = pixels[s]; out[o + 1] = pixels[s + 1]; out[o + 2] = pixels[s + 2];
            }
            o += 3;
            if has_alpha { out[o] = pixels[s + 3]; o += 1; }
        }
    }
    Some(out)
}

/// C: `qboolean Image_LoadTGA( const char *name, const byte *buffer, size_t filesize );`
pub fn Image_LoadTGA(name: *const c_char, buffer: *const byte, filesize: usize) -> qboolean {
    let _g = img_lock();
    if buffer.is_null() { return qboolean::False; }
    let n = cstr_to_string(name);
    let buf = unsafe { slice_from_raw(buffer, filesize) };
    load_tga_state(img_mut(), &n, buf)
}

/// C: `qboolean Image_SaveTGA( const char *name, rgbdata_t *pix );`
pub fn Image_SaveTGA(name: *const c_char, pix: *mut rgbdata_t) -> qboolean {
    let _g = img_lock();
    if pix.is_null() || name.is_null() { return qboolean::False; }
    let n = cstr_to_string(name);
    let overwrite = check_flag_state(img_mut(), IL_ALLOW_OVERWRITE) == qboolean::True;
    if std::path::Path::new(&n).exists() && !overwrite { return qboolean::False; }
    let p = unsafe { &*pix };
    if p.buffer.is_null() { return qboolean::False; }
    let bpp = pf_bpp(p.r#type);
    let need = p.width as usize * p.height as usize * bpp;
    if bpp == 0 || p.size < need { return qboolean::False; }
    let pixels = unsafe { slice_from_raw(p.buffer, need) };
    match encode_tga_bytes(p, pixels) {
        Some(bytes) => qboolean::from(write_file_bytes(&n, &bytes)),
        None => qboolean::False,
    }
}

// ===================== BMP (img_bmp.c) =====================

pub fn load_bmp_state(st: &mut imglib_t, name: &str, buf: &[u8]) -> qboolean {
    if buf.len() < 54 { return qboolean::False; }
    let rd = |off: usize| le32(buf, off);
    let file_size = rd(2);
    let reserved0 = rd(6);
    let header_size = rd(14);
    let width_u = rd(18);
    let height_i = rd(22) as i32;
    let planes = le16(buf, 26);
    let bits = le16(buf, 28);
    let compression = rd(30);
    let mut colors = rd(46) as usize;
    let _ = file_size;
    if reserved0 != 0 || planes != 1 { return qboolean::False; }
    if &buf[0..2] != b"BM" { return qboolean::False; }
    if header_size != 0x28 { return qboolean::False; }
    if compression != 0 { return qboolean::False; }
    st.width = width_u as word;
    st.height = height_i.unsigned_abs() as word;
    if !valid_size_state(st) { return qboolean::False; }
    let load_qfont = name.get(..20) == Some("#XASH_SYSTEMFONT_001");
    let columns = st.width as usize;
    let rows = st.height as usize;
    let mut pos = 54usize;
    let mut palette = [[0u8; 4]; 256];
    if bits <= 8 {
        let cb: usize = if colors == 0 {
            colors = 256;
            (1usize << bits) * 4
        } else { colors * 4 };
        if cb > 1024 || pos + cb > buf.len() { return qboolean::False; }
        for i in 0..(cb / 4) {
            palette[i].copy_from_slice(&buf[pos + i * 4..pos + i * 4 + 4]);
        }
        pos += cb;
    }
    let keep8 = check_flag_state(st, IL_KEEP_8BIT) == qboolean::True && bits == 8;
    let mut allocated_palette = false;
    if keep8 {
        st.palette = mem_alloc(1024);
        if st.palette.is_null() { return qboolean::False; }
        allocated_palette = true;
        st.flags |= IMAGE_HAS_COLOR;
        let dst = unsafe { slice_mut_from_raw(st.palette, 1024) };
        for i in 0..colors.min(256) {
            dst[i * 4] = palette[i][2]; dst[i * 4 + 1] = palette[i][1];
            dst[i * 4 + 2] = palette[i][0]; dst[i * 4 + 3] = palette[i][3];
        }
        st.r#type = PF_INDEXED_32;
    } else {
        st.palette = std::ptr::null_mut();
        st.r#type = PF_RGBA_32;
    }
    let bpp_out = if keep8 { 1usize } else { 4usize };
    st.size = columns * rows * bpp_out;
    let mut out = vec![0u8; st.size];
    let pad: usize = match bits {
        1 => ((32 - ((width_u as usize) % 32)) / 8) % 4,
        4 => ((8 - ((width_u as usize) % 8)) / 2) % 4,
        16 => (4 - ((columns * 2) % 4)) % 4,
        8 | 24 => {
            let bps = columns * (bits as usize >> 3);
            (4 - (bps % 4)) % 4
        }
        _ => 0,
    };
    let mut fail = false;
    'rows: for row in (0..rows).rev() {
        let mut dst = row * columns * bpp_out;
        let mut column = 0usize;
        while column < columns {
            let (mut red, mut green, mut blue, mut alpha) = (0u8, 0u8, 0u8, 0u8);
            match bits {
                1 => {
                    if pos >= buf.len() { fail = true; break 'rows; }
                    let byte = buf[pos]; pos += 1;
                    for c in 0..8 {
                        let k = 128u8 >> c;
                        let v = if (byte & k) != 0 { 0xFF } else { 0x00 };
                        red = v; green = v; blue = v;
                        if dst + 4 > out.len() { fail = true; break 'rows; }
                        out[dst] = red; out[dst + 1] = green; out[dst + 2] = blue; out[dst + 3] = 0;
                        dst += 4; column += 1;
                        if column >= columns { break; }
                    }
                }
                4 => {
                    if pos >= buf.len() { fail = true; break 'rows; }
                    let byte = buf[pos]; pos += 1;
                    for nib in [byte >> 4, byte & 0x0F] {
                        let e = palette[nib as usize];
                        if load_qfont {
                            red = 255; green = 255; blue = 255; alpha = e[2];
                            out[dst] = 255; out[dst + 1] = 255; out[dst + 2] = 255; out[dst + 3] = e[2];
                        } else {
                            red = e[2]; green = e[1]; blue = e[0]; alpha = e[3];
                            out[dst] = red; out[dst + 1] = green; out[dst + 2] = blue; out[dst + 3] = alpha;
                        }
                        dst += 4; column += 1;
                        if column >= columns { break; }
                    }
                }
                8 => {
                    if pos >= buf.len() { fail = true; break 'rows; }
                    let idx = buf[pos]; pos += 1;
                    let e = palette[idx as usize];
                    red = e[2]; green = e[1]; blue = e[0]; alpha = e[3];
                    if keep8 {
                        out[dst] = idx; dst += 1;
                    } else {
                        out[dst] = red; out[dst + 1] = green; out[dst + 2] = blue; out[dst + 3] = alpha;
                        dst += 4;
                    }
                    column += 1;
                }
                16 => {
                    if pos + 2 > buf.len() { fail = true; break 'rows; }
                    let px = le16(buf, pos) as u32; pos += 2;
                    blue = ((px & (31 << 10)) >> 7) as u8;
                    green = ((px & (31 << 5)) >> 2) as u8;
                    red = ((px & 31) << 3) as u8;
                    alpha = 0xFF;
                    out[dst] = blue; out[dst + 1] = green; out[dst + 2] = red; out[dst + 3] = 0xFF;
                    // ВНИМАНИЕ: порядок в C именно B,G,R в запись (pixbuf++ = blue первой).
                    dst += 4; column += 1;
                }
                24 => {
                    if pos + 3 > buf.len() { fail = true; break 'rows; }
                    blue = buf[pos]; green = buf[pos + 1]; red = buf[pos + 2]; pos += 3;
                    out[dst] = red; out[dst + 1] = green; out[dst + 2] = blue; out[dst + 3] = 0xFF;
                    dst += 4; column += 1;
                }
                32 => {
                    if pos + 4 > buf.len() { fail = true; break 'rows; }
                    blue = buf[pos]; green = buf[pos + 1]; red = buf[pos + 2]; alpha = buf[pos + 3]; pos += 4;
                    out[dst] = red; out[dst + 1] = green; out[dst + 2] = blue; out[dst + 3] = alpha;
                    if alpha != 255 { st.flags |= IMAGE_HAS_ALPHA; }
                    dst += 4; column += 1;
                }
                _ => { fail = true; break 'rows; }
            }
            if !keep8 && (red != green || green != blue) { st.flags |= IMAGE_HAS_COLOR; }
        }
        pos += pad;
    }
    if fail {
        // host.overview_loading в этом крейту отсутствует (как флаг хоста) — ветка пропущена.
        if allocated_palette {
            mem_free(st.palette);
            st.palette = std::ptr::null_mut();
        }
        return qboolean::False;
    }
    st.rgba = alloc_from_slice(&out);
    if keep8 {
        let mut flat = [0u8; 1024];
        for i in 0..256 {
            flat[i * 4] = palette[i][2]; flat[i * 4 + 1] = palette[i][1];
            flat[i * 4 + 2] = palette[i][0]; flat[i * 4 + 3] = palette[i][3];
        }
        get_palette_bmp_state(st, Some(&flat));
    }
    qboolean::from(!st.rgba.is_null() || st.size == 0)
}

pub fn encode_bmp_bytes(pix: &rgbdata_t, pixels: &[u8], palette: &[u8]) -> Option<Vec<u8>> {
    let pixel_size: usize = match pix.r#type {
        PF_INDEXED_24 | PF_INDEXED_32 => 1,
        PF_RGB_24 => 3,
        PF_RGBA_32 => 4,
        _ => return None,
    };
    let (w, h) = (pix.width as usize, pix.height as usize);
    if pixels.len() < w * h * pixel_size { return None; }
    if pixel_size == 1 && palette.is_empty() { return None; }
    let true_width = (w + 3) & !3usize;
    let cb_bits = true_width * h * pixel_size;
    let cb_pal = if pixel_size == 1 { 1024usize } else { 0 };
    let file_size = 2u32 + 52 + cb_bits as u32 + cb_pal as u32;
    let mut out = vec![0u8; (file_size) as usize];
    out[0] = b'B'; out[1] = b'M';
    // bmp_t (54..6) LE: fileSize,reserved,offset,headersize,width,height,planes,bits,compression,size,hRes,vRes,colors,important
    put_le32(&mut out, 2, file_size);
    put_le32(&mut out, 6, 0);
    put_le32(&mut out, 10, (54 + cb_pal) as u32);
    put_le32(&mut out, 14, 40);
    put_le32(&mut out, 18, true_width as u32);
    put_le32(&mut out, 22, pix.height as u32);
    put_le16(&mut out, 26, 1);
    put_le16(&mut out, 28, (pixel_size * 8) as u16);
    put_le32(&mut out, 30, 0);
    put_le32(&mut out, 34, cb_bits as u32);
    put_le32(&mut out, 38, 0);
    put_le32(&mut out, 42, 0);
    put_le32(&mut out, 46, if pixel_size == 1 { 256 } else { 0 });
    put_le32(&mut out, 50, 0);
    if pixel_size == 1 {
        let n = (palette.len() / if pix.r#type == PF_INDEXED_32 { 4 } else { 3 }).min(256);
        for i in 0..n {
            let s = if pix.r#type == PF_INDEXED_32 { i * 4 } else { i * 3 };
            let d = 54 + i * 4;
            out[d] = palette[s + 2]; out[d + 1] = palette[s + 1]; out[d + 2] = palette[s];
            out[d + 3] = if pix.r#type == PF_INDEXED_32 { palette[s + 3] } else { 0 };
        }
    }
    let bits_off = 54 + cb_pal;
    for y in 0..h {
        let dst_row = (h - 1 - y) * true_width;
        for x in 0..w {
            let s = (y * w + x) * pixel_size;
            let d = bits_off + (dst_row + x) * pixel_size;
            if pixel_size == 1 {
                out[d] = pixels[s];
            } else {
                out[d] = pixels[s + 2]; out[d + 1] = pixels[s + 1]; out[d + 2] = pixels[s];
                if pixel_size == 4 { out[d + 3] = pixels[s + 3]; }
            }
        }
    }
    Some(out)
}

/// C: `qboolean Image_LoadBMP( const char *name, const byte *buffer, size_t filesize );`
pub fn Image_LoadBMP(name: *const c_char, buffer: *const byte, filesize: usize) -> qboolean {
    let _g = img_lock();
    if buffer.is_null() { return qboolean::False; }
    let n = cstr_to_string(name);
    let buf = unsafe { slice_from_raw(buffer, filesize) };
    load_bmp_state(img_mut(), &n, buf)
}

/// C: `qboolean Image_SaveBMP( const char *name, rgbdata_t *pix );`
/// Clipboard-ветка C опущена (host.write_to_clipboard отсутствует).
pub fn Image_SaveBMP(name: *const c_char, pix: *mut rgbdata_t) -> qboolean {
    let _g = img_lock();
    if pix.is_null() || name.is_null() { return qboolean::False; }
    let n = cstr_to_string(name);
    let overwrite = check_flag_state(img_mut(), IL_ALLOW_OVERWRITE) == qboolean::True;
    if std::path::Path::new(&n).exists() && !overwrite { return qboolean::False; }
    let p = unsafe { &*pix };
    if p.buffer.is_null() { return qboolean::False; }
    let bpp = pf_bpp(p.r#type);
    if bpp == 0 { return qboolean::False; }
    let need = p.width as usize * p.height as usize * bpp;
    if p.size < need { return qboolean::False; }
    let pixels = unsafe { slice_from_raw(p.buffer, need) };
    let pal_len = match p.r#type {
        PF_INDEXED_24 => 768usize,
        PF_INDEXED_32 => 1024usize,
        _ => 0,
    };
    let palette: &[u8] = if pal_len > 0 && !p.palette.is_null() {
        unsafe { slice_from_raw(p.palette, pal_len) }
    } else { &[] };
    match encode_bmp_bytes(p, pixels, palette) {
        Some(bytes) => qboolean::from(write_file_bytes(&n, &bytes)),
        None => qboolean::False,
    }
}

// ===================== DDS (img_dds.c) =====================

pub fn dxt_linear_size(r#type: uint, width: usize, height: usize, depth: usize) -> usize {
    match r#type {
        PF_DXT1 => ((width + 3) / 4) * ((height + 3) / 4) * depth * 8,
        PF_DXT3 | PF_DXT5 => ((width + 3) / 4) * ((height + 3) / 4) * depth * 16,
        PF_BGR_24 | PF_RGB_24 => width * height * depth * 3,
        PF_BGRA_32 | PF_RGBA_32 => width * height * depth * 4,
        _ => 0,
    }
}

pub fn check_dxt3_alpha(w: u32, h: u32, fin: &[u8]) -> bool {
    let mut fo = 0usize;
    let mut y = 0u32;
    while y < h {
        let mut x = 0u32;
        while x < w {
            if fo + 16 > fin.len() { return false; }
            let alpha = &fin[fo..fo + 8];
            for j in 0..4u32 {
                let mut salpha: u32 = alpha[(2*j) as usize] as u32 + 256 * alpha[(2*j+1) as usize] as u32;
                for i in 0..4u32 {
                    if x + i < w && y + j < h && salpha == 0 { return true; }
                    salpha >>= 4;
                }
            }
            fo += 16;
            x += 4;
        }
        y += 4;
    }
    false
}

pub fn check_dxt5_alpha(w: u32, h: u32, fin: &[u8]) -> bool {
    let mut fo = 0usize;
    let mut y = 0u32;
    while y < h {
        let mut x = 0u32;
        while x < w {
            if y >= h || x >= w { break; }
            if fo + 16 > fin.len() { return false; }
            let block = &fin[fo..fo + 16];
            let mut bits: u32 = block[5] as u32 | ((block[6] as u32) << 8) | ((block[7] as u32) << 16);
            for j in 2..4 {
                for i in 0..4 {
                    if x + i < w && y + j < h && (bits & 0x07) != 0 { return true; }
                    bits >>= 3;
                }
            }
            fo += 16;
            x += 4;
        }
        y += 4;
    }
    false
}

struct DdsHdr {
    flags: u32,
    width: u32,
    height: u32,
    linear_size: u32,
    depth: u32,
    mipcount: u32,
    pf_flags: u32,
    fourcc: u32,
    rgb_bits: u32,
    caps1: u32,
    caps2: u32,
    reserved0: u32,
}

fn dxt_calc_mipmap_size(st: &imglib_t, hdr: &DdsHdr) -> usize {
    let mut buffsize = 0usize;
    for i in 0..hdr.mipcount {
        let width = ((hdr.width >> i).max(1)) as usize;
        let height = ((hdr.height >> i).max(1)) as usize;
        buffsize += dxt_linear_size(st.r#type, width, height, st.depth as usize);
    }
    buffsize
}

pub fn load_dds_state(st: &mut imglib_t, _name: &str, buf: &[u8]) -> qboolean {
    if buf.len() < 128 { return qboolean::False; }
    let mut hdr = DdsHdr {
        flags: le32(buf, 8),
        width: le32(buf, 16),
        height: le32(buf, 12),
        linear_size: le32(buf, 20),
        depth: le32(buf, 24),
        mipcount: le32(buf, 28),
        pf_flags: le32(buf, 80),
        fourcc: le32(buf, 84),
        rgb_bits: le32(buf, 88),
        caps1: le32(buf, 108),
        caps2: le32(buf, 112),
        reserved0: le32(buf, 36),
    };
    if le32(buf, 0) != DDSHEADER { return qboolean::False; }
    if le32(buf, 4) != 124 { return qboolean::False; }
    if le32(buf, 76) != 32 { return qboolean::False; }
    st.width = hdr.width as word;
    st.height = hdr.height as word;
    st.depth = if (hdr.flags & DDS_DEPTH) != 0 { hdr.depth as word } else { 1 };
    if !valid_size_state(st) { return qboolean::False; }
    // Image_DXTGetPixelFormat
    if (hdr.caps2 & DDS_VOLUME) == 0 { hdr.depth = 1; }
    if (hdr.pf_flags & DDS_FOURCC) != 0 {
        match hdr.fourcc {
            TYPE_DXT1 => st.r#type = PF_DXT1,
            TYPE_DXT2 => { st.flags &= !IMAGE_HAS_ALPHA; st.r#type = PF_DXT3; }
            TYPE_DXT3 => st.r#type = PF_DXT3,
            TYPE_DXT4 => { st.flags &= !IMAGE_HAS_ALPHA; st.r#type = PF_DXT5; }
            TYPE_DXT5 => st.r#type = PF_DXT5,
            _ => st.r#type = PF_UNKNOWN,
        }
    } else if (hdr.pf_flags & DDS_DUDV) != 0 || (hdr.pf_flags & DDS_LUMINANCE) != 0 {
        st.r#type = PF_UNKNOWN;
    } else {
        st.r#type = match hdr.rgb_bits { 32 => PF_BGRA_32, 24 => PF_BGR_24, _ => PF_UNKNOWN };
    }
    if (hdr.caps1 & DDS_COMPLEX) != 0 && (hdr.caps2 & DDS_CUBEMAP) != 0 { st.flags |= IMAGE_CUBEMAP; }
    if (hdr.flags & DDS_MIPMAPCOUNT) != 0 { st.num_mips = hdr.mipcount as u8; }
    // Image_DXTAdjustVolume
    if hdr.depth > 1 {
        hdr.linear_size = dxt_linear_size(st.r#type, hdr.width as usize, hdr.height as usize, hdr.depth as usize) as u32;
        hdr.flags |= DDS_LINEARSIZE;
    }
    if check_flag_state(st, IL_DDS_HARDWARE) != qboolean::True && pf_is_dxt(st.r#type) {
        return qboolean::False;
    }
    if st.r#type == PF_UNKNOWN { return qboolean::False; }
    // Image_DXTCalcSize
    let buffsize: usize = if (hdr.caps2 & DDS_CUBEMAP) != 0 {
        dxt_calc_mipmap_size(st, &hdr) * 6
    } else if (hdr.flags & DDS_MIPMAPCOUNT) != 0 {
        dxt_calc_mipmap_size(st, &hdr)
    } else if (hdr.flags & (DDS_LINEARSIZE | DDS_PITCH)) != 0 {
        hdr.linear_size as usize
    } else {
        dxt_calc_mipmap_size(st, &hdr)
    };
    let filesize = buf.len() - 128;
    if filesize != buffsize { return qboolean::False; }
    st.size = buffsize;
    if st.size == 0 { return qboolean::False; }
    st.encode = hdr.reserved0 as word;
    let fin = &buf[128..];
    match st.encode {
        DXT_ENCODE_COLOR_YCOCG | DXT_ENCODE_NORMAL_AG_ORTHO | DXT_ENCODE_NORMAL_AG_STEREO
        | DXT_ENCODE_NORMAL_AG_PARABOLOID | DXT_ENCODE_NORMAL_AG_QUARTIC
        | DXT_ENCODE_NORMAL_AG_AZIMUTHAL => { st.flags |= IMAGE_HAS_COLOR; }
        _ => {
            if st.r#type == PF_DXT3 && check_dxt3_alpha(hdr.width, hdr.height, fin) { st.flags |= IMAGE_HAS_ALPHA; }
            else if st.r#type == PF_DXT5 && check_dxt5_alpha(hdr.width, hdr.height, fin) { st.flags |= IMAGE_HAS_ALPHA; }
            st.flags |= IMAGE_HAS_COLOR;
        }
    }
    st.rgba = alloc_from_slice(&fin[..st.size]);
    st.flags |= IMAGE_DDS_FORMAT;
    qboolean::from(!st.rgba.is_null())
}

/// C: `qboolean Image_LoadDDS( const char *name, const byte *buffer, size_t filesize );`
pub fn Image_LoadDDS(name: *const c_char, buffer: *const byte, filesize: usize) -> qboolean {
    let _g = img_lock();
    let _ = name;
    if buffer.is_null() { return qboolean::False; }
    let buf = unsafe { slice_from_raw(buffer, filesize) };
    load_dds_state(img_mut(), "", buf)
}

// ===================== WAD: PAL/LMP/MIP/SPR/FNT/MDL (img_wad.c) =====================

pub fn load_pal_state(st: &mut imglib_t, name: &str, buf: &[u8]) -> qboolean {
    if buf.len() != 768 { return qboolean::False; }
    let mut rendermode = LUMP_NORMAL;
    let mut pal: Option<&[u8]> = Some(buf);
    if name.starts_with('#') {
        if name_contains_ci(name, "normal") { rendermode = LUMP_NORMAL; }
        else if name_contains_ci(name, "transparent") { rendermode = LUMP_TRANSPARENT; }
        else if name_contains_ci(name, "decal") { rendermode = LUMP_DECAL; }
        else if name_contains_ci(name, "qfont") { rendermode = LUMP_QFONT; }
        else if name_contains_ci(name, "valve") { pal = None; }
    }
    get_palette_lmp_state(st, pal, rendermode);
    copy_palette32_state(st);
    st.rgba = std::ptr::null_mut();
    st.size = 1024;
    st.width = 0; st.height = 0;
    qboolean::True
}

pub fn load_lmp_state(st: &mut imglib_t, name: &str, buf: &[u8]) -> qboolean {
    if buf.len() < 8 { return qboolean::False; }
    if name_contains_ci(name, "palette.lmp") { return load_pal_state(st, name, buf); }
    let (fin_off, rendermode, eff_len): (usize, c_int, usize);
    if st.hint != image_hint_t::IL_HINT_HL && name_contains_ci(name, "conchars") {
        st.width = 128; st.height = 128;
        st.flags |= IMAGE_HAS_ALPHA;
        rendermode = LUMP_QFONT;
        fin_off = 0;
        eff_len = buf.len() + 8;
    } else {
        st.width = le32(buf, 0) as word;
        st.height = le32(buf, 4) as word;
        rendermode = LUMP_NORMAL;
        fin_off = 8;
        eff_len = buf.len();
    }
    let pixels = st.width as usize * st.height as usize;
    if eff_len < 8 + pixels { return qboolean::False; }
    if !valid_size_state(st) { return qboolean::False; }
    let pal: Option<&[u8]> = if st.hint != image_hint_t::IL_HINT_Q1 && eff_len > 8 + pixels {
        let pal_off = fin_off + pixels;
        if pal_off + 2 + 768 <= buf.len() && le16(buf, pal_off) == 256 {
            Some(&buf[pal_off + 2..pal_off + 2 + 768])
        } else { None }
    } else if st.hint != image_hint_t::IL_HINT_HL {
        None
    } else { return qboolean::False; };
    if fin_off < buf.len() && buf[fin_off] == 255 { st.flags |= IMAGE_HAS_ALPHA; }
    get_palette_lmp_state(st, pal, rendermode);
    st.r#type = PF_INDEXED_32;
    if fin_off + pixels > buf.len() { return qboolean::False; }
    add_indexed_bytes(st, &buf[fin_off..fin_off + pixels], st.width as c_int, st.height as c_int)
}

pub fn load_mip_state(st: &mut imglib_t, name: &str, buf: &[u8]) -> qboolean {
    if buf.len() < 40 { return qboolean::False; }
    let mut owned = buf.to_vec();
    let mip_name: Vec<u8> = owned[..16].iter().take_while(|&&b| b != 0).cloned().collect();
    st.width = le32(&owned, 16) as word;
    st.height = le32(&owned, 20) as word;
    if !valid_size_state(st) { return qboolean::False; }
    let ofs0 = le32(&owned, 24) as usize;
    let pixels = st.width as usize * st.height as usize;
    let mip_bytes = (pixels * 85) >> 6;
    let mut hl_texture = false;
    let (fin_off, pal_range): (usize, Option<(usize, usize)>);
    if st.hint != image_hint_t::IL_HINT_Q1 && owned.len() >= 40 + mip_bytes + 2 + 768 {
        fin_off = ofs0;
        if fin_off + pixels > owned.len() { return qboolean::False; }
        let pal_off = fin_off + mip_bytes;
        let pal_data = if pal_off + 2 + 768 <= owned.len() && le16(&owned, pal_off) == 256 {
            Some((pal_off + 2, pal_off + 2 + 768))
        } else { None };
        hl_texture = true;
        let pal_slice: &[u8] = match pal_data { Some((a, b)) => &owned[a..b], None => &[] };
        let pal_type = compare_palette_bytes(pal_slice);
        let rendermode: c_int;
        if name.contains('{') {
            // host.decal_loading отсутствует -> false (transparent-ветка C)
            rendermode = LUMP_TRANSPARENT;
            if let Some((a, _)) = pal_data {
                owned[a + 255 * 3] = 0; owned[a + 255 * 3 + 1] = 0; owned[a + 255 * 3 + 2] = 0;
            }
            st.flags |= IMAGE_HAS_ALPHA;
        } else {
            if !mip_name.is_empty() && mip_name[0] != b'!' && pal_type == PAL_QUAKE1 {
                for i in 0..pixels {
                    if owned[fin_off + i] > 224 { st.flags |= IMAGE_HAS_LUMA; break; }
                }
            }
            rendermode = LUMP_NORMAL;
        }
        let pal_ref: Option<&[u8]> = match pal_data { Some((a, b)) => Some(&owned[a..b]), None => None };
        get_palette_lmp_state(st, pal_ref, rendermode);
        if !st.d_currentpal.is_null() {
            unsafe {
                let e = st.d_currentpal.add(255);
                *e &= 0x00FF_FFFF;
            }
        }
        pal_range = pal_data;
    } else if st.hint != image_hint_t::IL_HINT_HL && owned.len() >= 40 + mip_bytes {
        fin_off = ofs0;
        if fin_off + pixels > owned.len() { return qboolean::False; }
        pal_range = None;
        hl_texture = false;
        for i in 0..pixels {
            if owned[fin_off + i] > 224 {
                if mip_name.is_empty() || (mip_name[0] != b'*' && mip_name[0] != b'!') {
                    st.flags |= IMAGE_HAS_LUMA;
                }
                break;
            }
        }
        get_palette_q1_state(st);
    } else {
        return qboolean::False;
    }
    if mip_name.starts_with(b"sky") && st.width as usize == st.height as usize * 2 {
        st.flags |= IMAGE_QUAKESKY;
    }
    let name_lower: Vec<u8> = mip_name.iter().map(|b| b.to_ascii_lowercase()).collect();
    if hl_texture && (!mip_name.is_empty() && mip_name[0] == b'!' || name_lower.starts_with(b"water")) {
        if let Some((a, _)) = pal_range {
            if a + 13 <= owned.len() {
                st.fogParams[0] = owned[a + 9];
                st.fogParams[1] = owned[a + 10];
                st.fogParams[2] = owned[a + 11];
                st.fogParams[3] = owned[a + 12];
            }
        }
    }
    // host.decal_loading == false: fogParams-ветка carbon decal пропущена.
    st.r#type = PF_INDEXED_32;
    if fin_off + pixels > owned.len() { return qboolean::False; }
    let fin: Vec<u8> = owned[fin_off..fin_off + pixels].to_vec();
    add_indexed_bytes(st, &fin, st.width as c_int, st.height as c_int)
}

pub fn load_spr_state(st: &mut imglib_t, _name: &str, buf: &[u8]) -> qboolean {
    match st.hint {
        image_hint_t::IL_HINT_HL => {
            if st.d_currentpal.is_null() { return qboolean::False; }
        }
        image_hint_t::IL_HINT_Q1 => get_palette_q1_state(st),
        _ => return qboolean::False,
    }
    if buf.len() < 16 { return qboolean::False; }
    st.width = le32(buf, 8) as word;
    st.height = le32(buf, 12) as word;
    let pixels = st.width as usize * st.height as usize;
    if buf.len() < pixels { return qboolean::False; }
    if !lump_valid_size_state(st) { return qboolean::False; }
    st.r#type = PF_INDEXED_32;
    match st.d_rendermode {
        LUMP_DECAL | LUMP_TRANSPARENT => st.flags |= IMAGE_HAS_ALPHA,
        _ => {}
    }
    if st.d_rendermode == LUMP_TRANSPARENT && !st.d_currentpal.is_null() {
        unsafe { *st.d_currentpal.add(255) = 0; }
    }
    if 16 + pixels > buf.len() { return qboolean::False; }
    add_indexed_bytes(st, &buf[16..16 + pixels], st.width as c_int, st.height as c_int)
}

pub fn load_fnt_state(st: &mut imglib_t, _name: &str, buf: &[u8]) -> qboolean {
    if st.hint == image_hint_t::IL_HINT_Q1 { return qboolean::False; }
    const QFONT_SIZE: usize = 1044; // 4 int + 256*4 charinfo + data[4]
    if buf.len() < QFONT_SIZE { return qboolean::False; }
    let font_w = le32(buf, 0) as i32;
    let font_h = le32(buf, 4) as i32;
    let calc = (QFONT_SIZE as i64 - 4) + (font_h as i64 * font_w as i64 * QCHAR_WIDTH as i64) + 2 + 768 + 64;
    if calc != buf.len() as i64 {
        st.width = 256;
        st.height = font_h as word;
    } else {
        st.width = (font_w * QCHAR_WIDTH) as word;
        st.height = font_h as word;
    }
    if !lump_valid_size_state(st) { return qboolean::False; }
    let fin_off = QFONT_SIZE - 4;
    let pixels = st.width as usize * st.height as usize;
    let pal_off = fin_off + pixels;
    if pal_off + 2 > buf.len() { return qboolean::False; }
    let numcolors = le16(buf, pal_off);
    if numcolors == 768 || numcolors == 256 {
        if pal_off + 2 + 768 > buf.len() { return qboolean::False; }
        get_palette_lmp_state(st, Some(&buf[pal_off + 2..pal_off + 2 + 768]), LUMP_QFONT);
        st.flags |= IMAGE_HAS_ALPHA;
    } else {
        return qboolean::False;
    }
    st.r#type = PF_INDEXED_32;
    if fin_off + pixels > buf.len() { return qboolean::False; }
    add_indexed_bytes(st, &buf[fin_off..fin_off + pixels], st.width as c_int, st.height as c_int)
}

/// C: `void *g_mdltexdata; void Image_SetMDLPointer(byte *p);` (img_wad.c:144-148)
pub static mut g_mdltexdata: *mut byte = std::ptr::null_mut();

pub fn Image_SetMDLPointer(p: *mut byte) {
    let _g = img_lock();
    unsafe { g_mdltexdata = p; }
}

pub fn load_mdl_state(st: &mut imglib_t, _name: &str, buf: &[u8]) -> qboolean {
    if buf.len() < 80 { return qboolean::False; }
    let flags = le32(buf, 64);
    st.width = le32(buf, 68) as word;
    st.height = le32(buf, 72) as word;
    let pixels = st.width as usize * st.height as usize;
    let fin_ptr = unsafe {
        let p = g_mdltexdata;
        g_mdltexdata = std::ptr::null_mut();
        p
    };
    if fin_ptr.is_null() { return qboolean::False; } // C: ASSERT(fin)
    if !valid_size_state(st) { return qboolean::False; }
    let fin = unsafe { slice_mut_from_raw(fin_ptr, pixels + 768) };
    if st.hint == image_hint_t::IL_HINT_HL {
        if buf.len() < 80 + pixels + 768 { return qboolean::False; }
        if (flags & STUDIO_NF_TRANSPARENT) != 0 {
            fin[pixels + 255 * 3] = 0; fin[pixels + 255 * 3 + 1] = 0; fin[pixels + 255 * 3 + 2] = 0;
            let pal: Vec<u8> = fin[pixels..pixels + 768].to_vec();
            get_palette_lmp_state(st, Some(&pal), LUMP_TRANSPARENT);
            st.flags |= IMAGE_HAS_ALPHA;
        } else {
            let pal: Vec<u8> = fin[pixels..pixels + 768].to_vec();
            get_palette_lmp_state(st, Some(&pal), LUMP_NORMAL);
        }
    } else {
        return qboolean::False;
    }
    st.r#type = PF_INDEXED_32;
    let pix: Vec<u8> = fin[..pixels].to_vec();
    add_indexed_bytes(st, &pix, st.width as c_int, st.height as c_int)
}

/// C: `qboolean Image_LoadMIP( ... )`
pub fn Image_LoadMIP(name: *const c_char, buffer: *const byte, filesize: usize) -> qboolean {
    let _g = img_lock();
    if buffer.is_null() { return qboolean::False; }
    let n = cstr_to_string(name);
    let buf = unsafe { slice_from_raw(buffer, filesize) };
    load_mip_state(img_mut(), &n, buf)
}
/// C: `qboolean Image_LoadMDL( ... )`
pub fn Image_LoadMDL(name: *const c_char, buffer: *const byte, filesize: usize) -> qboolean {
    let _g = img_lock();
    if buffer.is_null() { return qboolean::False; }
    let n = cstr_to_string(name);
    let buf = unsafe { slice_from_raw(buffer, filesize) };
    load_mdl_state(img_mut(), &n, buf)
}
/// C: `qboolean Image_LoadSPR( ... )`
pub fn Image_LoadSPR(name: *const c_char, buffer: *const byte, filesize: usize) -> qboolean {
    let _g = img_lock();
    if buffer.is_null() { return qboolean::False; }
    let n = cstr_to_string(name);
    let buf = unsafe { slice_from_raw(buffer, filesize) };
    load_spr_state(img_mut(), &n, buf)
}
/// C: `qboolean Image_LoadLMP( ... )`
pub fn Image_LoadLMP(name: *const c_char, buffer: *const byte, filesize: usize) -> qboolean {
    let _g = img_lock();
    if buffer.is_null() { return qboolean::False; }
    let n = cstr_to_string(name);
    let buf = unsafe { slice_from_raw(buffer, filesize) };
    load_lmp_state(img_mut(), &n, buf)
}
/// C: `qboolean Image_LoadFNT( ... )`
pub fn Image_LoadFNT(name: *const c_char, buffer: *const byte, filesize: usize) -> qboolean {
    let _g = img_lock();
    if buffer.is_null() { return qboolean::False; }
    let n = cstr_to_string(name);
    let buf = unsafe { slice_from_raw(buffer, filesize) };
    load_fnt_state(img_mut(), &n, buf)
}
/// C: `qboolean Image_LoadPAL( ... )`
pub fn Image_LoadPAL(name: *const c_char, buffer: *const byte, filesize: usize) -> qboolean {
    let _g = img_lock();
    if buffer.is_null() { return qboolean::False; }
    let n = cstr_to_string(name);
    let buf = unsafe { slice_from_raw(buffer, filesize) };
    load_pal_state(img_mut(), &n, buf)
}

// ===================== Dispatch: Image_Load / Image_Save =====================

/// Byte-buffer ветка FS_LoadImage (img_main.c:343-365, load_internal) +
/// выбор по расширению из load_game. FS-поиск и cubemap-стороны с диска
/// в byte-окружении отсутствуют (см. SUMMARY); лоадеры получают исходное имя.
pub fn Image_Load(filename: *const c_char, buffer: *const byte, buffsize: usize) -> *mut rgbdata_t {
    let _g = img_lock();
    if buffer.is_null() || buffsize == 0 {
        img_mut().force_flags = 0;
        return std::ptr::null_mut();
    }
    let name = cstr_to_string(filename);
    let st = img_mut();
    image_reset_state(st);
    let ext = file_extension(&name).to_ascii_lowercase();
    let anyformat = load_codec_for_ext(&ext).is_none();
    let buf = unsafe { slice_from_raw(buffer, buffsize) };
    for kind_ext in load_order() {
        if !anyformat && kind_ext != ext { continue; }
        let (codec, hint) = load_codec_for_ext(kind_ext).expect("known ext");
        st.hint = hint;
        if codec.load_state(st, &name, buf) == qboolean::True {
            return image_pack_state(st);
        }
    }
    st.force_flags = 0;
    std::ptr::null_mut()
}

const SKYBOX_QV1_SUFFIXES: [&str; 6] = ["ft", "bk", "up", "dn", "rt", "lf"];
const CUBEMAP_V2_SUFFIXES: [&str; 6] = ["px", "nx", "py", "ny", "pz", "nz"];

/// FS_SaveImage (img_main.c:375-457) с записью через std::fs; Image_Save — void-обёртка.
pub fn FS_SaveImage(filename: *const c_char, pix: *mut rgbdata_t) -> qboolean {
    let _g = img_lock();
    let name = cstr_to_string(filename);
    let result = save_image_inner(&name, pix);
    img_mut().force_flags = 0;
    qboolean::from(result)
}

fn pix_slices(p: &rgbdata_t) -> Option<(Vec<u8>, Vec<u8>)> {
    let bpp = pf_bpp(p.r#type);
    if bpp == 0 || p.buffer.is_null() { return None; }
    let need = p.width as usize * p.height as usize * bpp;
    if p.size < need { return None; }
    let pixels = unsafe { slice_from_raw(p.buffer, need) }.to_vec();
    let pal_len = match p.r#type { PF_INDEXED_24 => 768, PF_INDEXED_32 => 1024, _ => 0 };
    let palette = if pal_len > 0 && !p.palette.is_null() {
        unsafe { slice_from_raw(p.palette, pal_len) }.to_vec()
    } else { Vec::new() };
    Some((pixels, palette))
}

fn save_image_inner(name: &str, pix: *mut rgbdata_t) -> bool {
    if pix.is_null() || name.is_empty() { return false; }
    let p = unsafe { &*pix };
    if p.buffer.is_null() { return false; }
    let ext = file_extension(name);
    if ext.is_empty() { return false; }
    let Some(saver) = saver_for_ext(ext) else { return false };
    let base = strip_extension(name);
    if (p.flags & (IMAGE_CUBEMAP | IMAGE_SKYBOX)) != 0 {
        let suffixes = if (p.flags & IMAGE_SKYBOX) != 0 { &SKYBOX_QV1_SUFFIXES } else { &CUBEMAP_V2_SUFFIXES };
        let side = p.size / 6;
        let bpp = pf_bpp(p.r#type);
        if bpp == 0 || side == 0 { return false; }
        // плоский буфер всех сторон одним срезом
        let all = unsafe { slice_from_raw(p.buffer, side * 6) };
        if all.is_empty() { return false; }
        let mut side_pix = p.clone();
        side_pix.size = side;
        let cubemap_palette: Vec<u8> = pix_slices(p).map(|(_, pal)| pal).unwrap_or_default();
        for (i, suf) in suffixes.iter().enumerate() {
            let chunk = &all[i * side..(i + 1) * side];
            let Some(bytes) = saver.encode(&side_pix, chunk, &cubemap_palette) else { return false };
            let path = format!("{}{}.{}", base, suf, ext);
            if !write_file_bytes(&path, &bytes) { return false; }
        }
        true
    } else {
        let Some(ext_ok) = saver_for_ext(ext) else { return false };
        let _ = ext_ok;
        let Some((pixels, palette)) = pix_slices(p) else { return false };
        let Some(bytes) = saver.encode(p, &pixels, &palette) else { return false };
        let path = format!("{}.{}", base, ext);
        write_file_bytes(&path, &bytes)
    }
}

/// C: `void Image_Save( const char *filename, rgbdata_t *pix );` (FS_SaveImage)
pub fn Image_Save(filename: *const c_char, pix: *mut rgbdata_t) {
    let _ = FS_SaveImage(filename, pix);
}

// ===================== Таблицы форматов + Image_Init (img_utils.c) =====================

const fn cstr_ptr(s: &'static [u8]) -> *const c_char { s.as_ptr() as *const c_char }

unsafe extern "C" fn shim_load_dds(n: *const c_char, b: *const byte, s: usize) -> qboolean { Image_LoadDDS(n, b, s) }
unsafe extern "C" fn shim_load_bmp(n: *const c_char, b: *const byte, s: usize) -> qboolean { Image_LoadBMP(n, b, s) }
unsafe extern "C" fn shim_load_tga(n: *const c_char, b: *const byte, s: usize) -> qboolean { Image_LoadTGA(n, b, s) }
unsafe extern "C" fn shim_load_mip(n: *const c_char, b: *const byte, s: usize) -> qboolean { Image_LoadMIP(n, b, s) }
unsafe extern "C" fn shim_load_mdl(n: *const c_char, b: *const byte, s: usize) -> qboolean { Image_LoadMDL(n, b, s) }
unsafe extern "C" fn shim_load_spr(n: *const c_char, b: *const byte, s: usize) -> qboolean { Image_LoadSPR(n, b, s) }
unsafe extern "C" fn shim_load_lmp(n: *const c_char, b: *const byte, s: usize) -> qboolean { Image_LoadLMP(n, b, s) }
unsafe extern "C" fn shim_load_fnt(n: *const c_char, b: *const byte, s: usize) -> qboolean { Image_LoadFNT(n, b, s) }
unsafe extern "C" fn shim_load_pal(n: *const c_char, b: *const byte, s: usize) -> qboolean { Image_LoadPAL(n, b, s) }
unsafe extern "C" fn shim_save_tga(n: *const c_char, p: *mut rgbdata_t) -> qboolean { Image_SaveTGA(n, p) }
unsafe extern "C" fn shim_save_bmp(n: *const c_char, p: *mut rgbdata_t) -> qboolean { Image_SaveBMP(n, p) }

// Таблицы read-only после инициализации; Sync нужен для pub static.
unsafe impl Sync for loadformat_s {}
unsafe impl Sync for saveformat_s {}

pub static LOAD_FORMATS_NULL: [loadpixformat_t; 1] = [
    loadpixformat_t { formatstring: std::ptr::null(), ext: std::ptr::null(), loadfunc: None, hint: image_hint_t::IL_HINT_NO },
];
pub static SAVE_FORMATS_NULL: [savepixformat_t; 1] = [
    savepixformat_t { formatstring: std::ptr::null(), ext: std::ptr::null(), savefunc: None },
];

pub static LOAD_FORMATS_GAME: [loadpixformat_t; 10] = [
    loadpixformat_t { formatstring: cstr_ptr(b"%s%s.%s\0"), ext: cstr_ptr(b"dds\0"), loadfunc: Some(shim_load_dds), hint: image_hint_t::IL_HINT_NO },
    loadpixformat_t { formatstring: cstr_ptr(b"%s%s.%s\0"), ext: cstr_ptr(b"bmp\0"), loadfunc: Some(shim_load_bmp), hint: image_hint_t::IL_HINT_NO },
    loadpixformat_t { formatstring: cstr_ptr(b"%s%s.%s\0"), ext: cstr_ptr(b"tga\0"), loadfunc: Some(shim_load_tga), hint: image_hint_t::IL_HINT_NO },
    loadpixformat_t { formatstring: cstr_ptr(b"%s%s.%s\0"), ext: cstr_ptr(b"mip\0"), loadfunc: Some(shim_load_mip), hint: image_hint_t::IL_HINT_NO },
    loadpixformat_t { formatstring: cstr_ptr(b"%s%s.%s\0"), ext: cstr_ptr(b"mdl\0"), loadfunc: Some(shim_load_mdl), hint: image_hint_t::IL_HINT_HL },
    loadpixformat_t { formatstring: cstr_ptr(b"%s%s.%s\0"), ext: cstr_ptr(b"spr\0"), loadfunc: Some(shim_load_spr), hint: image_hint_t::IL_HINT_HL },
    loadpixformat_t { formatstring: cstr_ptr(b"%s%s.%s\0"), ext: cstr_ptr(b"lmp\0"), loadfunc: Some(shim_load_lmp), hint: image_hint_t::IL_HINT_HL },
    loadpixformat_t { formatstring: cstr_ptr(b"%s%s.%s\0"), ext: cstr_ptr(b"fnt\0"), loadfunc: Some(shim_load_fnt), hint: image_hint_t::IL_HINT_HL },
    loadpixformat_t { formatstring: cstr_ptr(b"%s%s.%s\0"), ext: cstr_ptr(b"pal\0"), loadfunc: Some(shim_load_pal), hint: image_hint_t::IL_HINT_NO },
    loadpixformat_t { formatstring: std::ptr::null(), ext: std::ptr::null(), loadfunc: None, hint: image_hint_t::IL_HINT_NO },
];

pub static SAVE_FORMATS_GAME: [savepixformat_t; 3] = [
    savepixformat_t { formatstring: cstr_ptr(b"%s%s.%s\0"), ext: cstr_ptr(b"tga\0"), savefunc: Some(shim_save_tga) },
    savepixformat_t { formatstring: cstr_ptr(b"%s%s.%s\0"), ext: cstr_ptr(b"bmp\0"), savefunc: Some(shim_save_bmp) },
    savepixformat_t { formatstring: std::ptr::null(), ext: std::ptr::null(), savefunc: None },
];

/// img_utils.c:166-187 Image_Init (HOST_NORMAL ветка).
pub fn Image_Init() {
    let _g = img_lock();
    let st = img_mut();
    st.cmd_flags = IL_USE_LERPING | IL_ALLOW_OVERWRITE;
    st.loadformats = LOAD_FORMATS_GAME.as_ptr();
    st.saveformats = SAVE_FORMATS_GAME.as_ptr();
    if !st.tempbuffer.is_null() { mem_free(st.tempbuffer); }
    st.tempbuffer = std::ptr::null_mut();
}

/// img_utils.c:226-239 (не в imagelib.h, добавлено для полноты пары с CheckFlag).
pub fn Image_SetForceFlags(flags: uint) {
    let _g = img_lock();
    img_mut().force_flags = flags as c_int;
}
pub fn Image_AddCmdFlags(flags: uint) {
    let _g = img_lock();
    img_mut().cmd_flags |= flags as c_int;
}

// ===================== REALIZATION тесты =====================
#[cfg(test)]
mod realization_tests {
    use super::*;

    fn tga_2x2_24(attr: u8) -> Vec<u8> {
        let mut v = vec![0u8; 18];
        v[2] = 2;
        v[12] = 2; v[14] = 2; v[16] = 24; v[17] = attr;
        // file order BGR: (10,20,30)(40,50,60)(70,80,90)(100,110,120)
        v.extend_from_slice(&[10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120]);
        v
    }

    fn local_state() -> imglib_t { imglib_t::default() }

    fn st_rgba(st: &imglib_t) -> Vec<u8> {
        unsafe { slice_from_raw(st.rgba, st.size) }.to_vec()
    }

    #[test]
    fn tga_bottom_up_and_top_origin() {
        let mut st = local_state();
        assert_eq!(load_tga_state(&mut st, "x.tga", &tga_2x2_24(0)), qboolean::True);
        assert_eq!(st.r#type, PF_RGBA_32);
        // bottom-up: первая строка файла — низ изображения
        assert_eq!(st_rgba(&st), vec![90,80,70,255, 120,110,100,255, 30,20,10,255, 60,50,40,255]);
        assert_ne!(st.flags & IMAGE_HAS_COLOR, 0);
        mem_free(st.rgba);

        let mut st2 = local_state();
        assert_eq!(load_tga_state(&mut st2, "x.tga", &tga_2x2_24(0x20)), qboolean::True);
        assert_eq!(st_rgba(&st2), vec![30,20,10,255, 60,50,40,255, 90,80,70,255, 120,110,100,255]);
        mem_free(st2.rgba);
    }

    #[test]
    fn tga_rle_run() {
        let mut v = vec![0u8; 18];
        v[2] = 10; v[12] = 2; v[14] = 1; v[16] = 24; v[17] = 0x20;
        v.extend_from_slice(&[0x81, 10, 20, 30]); // run of 2
        let mut st = local_state();
        assert_eq!(load_tga_state(&mut st, "x.tga", &v), qboolean::True);
        assert_eq!(st_rgba(&st), vec![30, 20, 10, 255, 30, 20, 10, 255]);
        mem_free(st.rgba);
        // плохой тип
        let mut bad = tga_2x2_24(0); bad[2] = 7;
        let mut st3 = local_state();
        assert_eq!(load_tga_state(&mut st3, "x.tga", &bad), qboolean::False);
    }

    fn rgb_pix(w: word, h: word, pixels: &[u8]) -> Box<rgbdata_t> {
        let mut p = Box::new(rgbdata_t::default());
        p.width = w; p.height = h; p.r#type = PF_RGB_24; p.size = pixels.len();
        p.buffer = alloc_from_slice(pixels);
        p
    }

    #[test]
    fn bmp_roundtrip_and_bad_magic() {
        let pixels: Vec<u8> = vec![255,0,0, 0,255,0, 0,0,255, 10,20,30]; // 2x2 RGB
        let p = rgb_pix(2, 2, &pixels);
        let enc = encode_bmp_bytes(&p, &pixels, &[]).expect("encode");
        assert_eq!(&enc[0..2], b"BM");
        let mut st = local_state();
        assert_eq!(load_bmp_state(&mut st, "x.bmp", &enc), qboolean::True);
        assert_eq!(st.r#type, PF_RGBA_32);
        // BMP хранит строки снизу вверх; загрузчик разворачивает -> исходный порядок RGBA
        // BMP width в файле = true_width (4): паддинг-столбцы нули, как в C SaveBMP
        assert_eq!(st_rgba(&st), vec![255,0,0,255, 0,255,0,255, 0,0,0,255, 0,0,0,255, 0,0,255,255, 10,20,30,255, 0,0,0,255, 0,0,0,255]);
        mem_free(st.rgba);
        let mut bad = enc.clone(); bad[1] = b'X';
        let mut st2 = local_state();
        assert_eq!(load_bmp_state(&mut st2, "x.bmp", &bad), qboolean::False);
        mem_free(p.buffer);
    }

    fn dds_header(w: u32, h: u32, fourcc: u32, bits: u32, linear: u32) -> Vec<u8> {
        let mut v = vec![0u8; 128];
        put_le32(&mut v, 0, DDSHEADER);
        put_le32(&mut v, 4, 124);
        put_le32(&mut v, 8, DDS_HEIGHT | DDS_WIDTH | DDS_PIXELFORMAT | DDS_LINEARSIZE | DDS_CAPS);
        put_le32(&mut v, 12, h);
        put_le32(&mut v, 16, w);
        put_le32(&mut v, 20, linear);
        put_le32(&mut v, 76, 32);
        if fourcc != 0 {
            put_le32(&mut v, 80, DDS_FOURCC);
            put_le32(&mut v, 84, fourcc);
        } else {
            put_le32(&mut v, 80, DDS_RGB);
            put_le32(&mut v, 88, bits);
        }
        put_le32(&mut v, 108, DDS_TEXTURE);
        v
    }

    #[test]
    fn dds_uncompressed_and_dxt_gate() {
        let mut buf = dds_header(2, 1, 0, 32, 8);
        buf.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
        let mut st = local_state();
        assert_eq!(load_dds_state(&mut st, "x.dds", &buf), qboolean::True);
        assert_eq!(st.r#type, PF_BGRA_32);
        assert_eq!(st.size, 8);
        assert_eq!(st_rgba(&st), vec![1, 2, 3, 4, 5, 6, 7, 8]);
        assert_ne!(st.flags & IMAGE_DDS_FORMAT, 0);
        mem_free(st.rgba);

        // DXT1 без IL_DDS_HARDWARE отклоняется как в C
        let mut buf2 = dds_header(4, 4, TYPE_DXT1, 0, 8);
        buf2.extend_from_slice(&[0u8; 8]);
        let mut st2 = local_state();
        assert_eq!(load_dds_state(&mut st2, "x.dds", &buf2), qboolean::False);
        st2.cmd_flags = IL_DDS_HARDWARE;
        assert_eq!(load_dds_state(&mut st2, "x.dds", &buf2), qboolean::True);
        assert_eq!(st2.r#type, PF_DXT1);
        mem_free(st2.rgba);
    }

    #[test]
    fn resample_and_flip_bytes() {
        let inp = [1u8, 2, 3, 4];
        let out = resample_bytes(&inp, 2, 2, 4, 4, PF_INDEXED_24, false).unwrap();
        assert_eq!(out, vec![1,1,2,2, 1,1,2,2, 3,3,4,4, 3,3,4,4]);
        // lerp RGBA 2x1 -> 3x1
        let inp2 = [0u8,0,0,255, 255,255,255,255];
        let out2 = resample_bytes(&inp2, 2, 1, 3, 1, PF_RGBA_32, true).unwrap();
        assert_eq!(out2[0], 0); assert_eq!(out2[4], 169); assert_eq!(out2[8], 255); // усечение (255*43690)>>16

        let px: Vec<u8> = vec![1,0,0,255, 2,0,0,255, 3,0,0,255, 4,0,0,255]; // rows y0:1,2 y1:3,4
        let (fx, nw, nh) = flip_bytes(&px, 2, 2, PF_RGBA_32, IMAGE_FLIP_X).unwrap();
        assert_eq!((nw, nh), (2, 2));
        assert_eq!(fx, vec![2,0,0,255, 1,0,0,255, 4,0,0,255, 3,0,0,255]);
        let (rot, nw2, nh2) = flip_bytes(&px, 2, 2, PF_RGBA_32, IMAGE_ROT_90).unwrap();
        assert_eq!((nw2, nh2), (2, 2));
        assert_eq!(rot, vec![1,0,0,255, 3,0,0,255, 2,0,0,255, 4,0,0,255]);
        assert!(flip_bytes(&px, 2, 2, PF_DXT1, IMAGE_FLIP_X).is_none());
    }

    #[test]
    fn palettes_compare_hue_convert() {
        assert_eq!(compare_palette_bytes(&PALETTE_Q1), PAL_QUAKE1);
        assert_eq!(compare_palette_bytes(&PALETTE_HL), PAL_HALFLIFE);
        assert_eq!(compare_palette_bytes(&[0u8; 768]), PAL_CUSTOM);
        assert_eq!(compare_palette_bytes(&[0u8; 10]), PAL_INVALID);
        assert_eq!(PALETTE_HL[244*3..244*3+3], [0, 255, 0]);

        let mut pal = vec![128u8, 128, 128, 0, 0, 0];
        palette_hue_replace_bytes(&mut pal, 85, 0, 1);
        assert_eq!(&pal[0..3], &[128, 128, 128]); // gray unchanged
        assert_eq!(&pal[3..6], &[0, 0, 0]); // black skipped (maxcol==0)
        let mut pal2 = vec![255u8, 0, 0];
        palette_hue_replace_bytes(&mut pal2, 85, 0, 0);
        assert_eq!(pal2, vec![0, 255, 0]); // red -> green at hue 120

        // convert 32->24
        let mut p = rgbdata_t::default();
        p.r#type = PF_INDEXED_32;
        let mut pal32 = vec![0u8; 1024];
        pal32[0] = 10; pal32[1] = 20; pal32[2] = 30; pal32[3] = 40;
        p.palette = alloc_from_slice(&pal32);
        let mut st = local_state();
        convert_pal_to24_state(&mut st, &mut p);
        assert_eq!(p.r#type, PF_INDEXED_24);
        let got = unsafe { slice_from_raw(p.palette, 768) };
        assert_eq!(&got[0..3], &[10, 20, 30]);
        mem_free(p.palette);
        // повторный вызов — no-op (уже 24)
        p.palette = std::ptr::null_mut();
        convert_pal_to24_state(&mut st, &mut p);
    }

    #[test]
    fn quantize_bytes_deterministic() {
        let (w, h) = (32u16, 32u16);
        let mut pix = Vec::new();
        for y in 0..h { for x in 0..w { pix.extend_from_slice(&[(x*8) as u8, (y*8) as u8, ((x+y)*4) as u8]); } }
        let (pal1, idx1) = quantize_bytes(&pix, w, h, 3).expect("quantize");
        let (pal2, idx2) = quantize_bytes(&pix, w, h, 3).expect("quantize2");
        assert_eq!(pal1.len(), 768); assert_eq!(idx1.len(), 1024);
        assert_eq!(pal1, pal2); assert_eq!(idx1, idx2);
        assert!(quantize_bytes(&pix, w, h, 2).is_none());
    }

    #[test]
    fn lmp_state_loads_indexed() {
        let mut st = local_state();
        st.hint = image_hint_t::IL_HINT_HL;
        let mut buf = Vec::new();
        buf.extend_from_slice(&2u32.to_le_bytes()); buf.extend_from_slice(&2u32.to_le_bytes());
        buf.extend_from_slice(&[255, 1, 2, 3]);
        buf.extend_from_slice(&256u16.to_le_bytes());
        for i in 0..256u16 { buf.extend_from_slice(&[(i & 0xFF) as u8, 7, 9]); }
        assert_eq!(load_lmp_state(&mut st, "x.lmp", &buf), qboolean::True);
        // AddIndexed развернул в RGBA и Copy8bitRGBA выставил PF_RGBA_32 (как в C)
        assert_eq!(st.r#type, PF_RGBA_32);
        assert_ne!(st.flags & IMAGE_HAS_ALPHA, 0);
        let rgba = st_rgba(&st);
        assert_eq!(rgba.len(), 16);
        assert_eq!(&rgba[4..8], &[1, 7, 9, 255]); // entry 1
        mem_free(st.rgba);
        if !st.palette.is_null() { mem_free(st.palette); }
    }

    // единственный тест, трогающий глобал `image` и таблицы палитр
    #[test]
    fn global_state_realization() {
        Image_Init();
        assert!(!img_mut().loadformats.is_null());
        assert_eq!(Image_CheckFlag(IL_USE_LERPING), qboolean::True);
        assert_eq!(Image_CheckFlag(IL_KEEP_8BIT), qboolean::False);
        Image_SetForceFlags(IL_KEEP_8BIT as uint);
        assert_eq!(Image_CheckFlag(IL_KEEP_8BIT), qboolean::True);
        Image_SetForceFlags(0);

        let (mut w, mut h) = (5, 3);
        Image_RoundDimensions(&mut w, &mut h);
        assert_eq!((w, h), (8, 4));

        Image_Reset();
        assert_eq!(img_mut().width, 0);
        assert_eq!(img_mut().r#type, PF_UNKNOWN);
        img_mut().width = 9000; img_mut().height = 2;
        assert_eq!(Image_ValidSize(std::ptr::null()), qboolean::False);
        img_mut().width = 2;
        assert_eq!(Image_ValidSize(std::ptr::null()), qboolean::True);
        assert_eq!(Image_LumpValidSize(std::ptr::null()), qboolean::True);
        img_mut().height = 2000;
        assert_eq!(Image_LumpValidSize(std::ptr::null()), qboolean::False);
        img_mut().height = 2;

        img_mut().r#type = PF_RGBA_32;
        Image_SetPixelFormat();
        assert_eq!(img_mut().bpp, 4);

        Image_GetPaletteQ1();
        let inp = [1u8];
        let mut out = [0u8; 4];
        assert_eq!(Image_Copy8bitRGBA(inp.as_ptr(), out.as_mut_ptr(), 1), qboolean::True);
        assert_eq!(out, [15, 15, 15, 255]);
        assert_eq!(Image_ComparePalette(PALETTE_Q1.as_ptr()), PAL_QUAKE1);
        assert_eq!(Image_ComparePalette(std::ptr::null()), PAL_INVALID);

        // Image_Load dispatch: TGA
        let tga = tga_2x2_24(0x20);
        let pack = Image_Load(b"pic.tga\0".as_ptr() as *const c_char, tga.as_ptr(), tga.len());
        assert!(!pack.is_null());
        assert_eq!(unsafe { (*pack).width }, 2);
        assert_eq!(unsafe { (*pack).r#type }, PF_RGBA_32);
        Image_FreeImage(pack);
        assert!(Image_Load(b"pic.tga\0".as_ptr() as *const c_char, std::ptr::null(), 0).is_null());

        // quantize через C-API
        let mut pix = vec![0u8; 16 * 16 * 3];
        for i in 0..16*16 { pix[i*3] = (i*16) as u8; pix[i*3+1] = 128; pix[i*3+2] = 200; }
        let qp = Box::into_raw(Box::new({
            let mut q = rgbdata_t::default();
            q.width = 16; q.height = 16; q.r#type = PF_RGB_24; q.size = pix.len();
            q.buffer = alloc_from_slice(&pix);
            q
        }));
        let qr = Image_Quantize(qp);
        assert_eq!(qr, qp);
        assert_eq!(unsafe { (*qp).r#type }, PF_INDEXED_24);
        assert_eq!(unsafe { (*qp).size }, 256);
        assert!(!unsafe { (*qp).palette }.is_null());
        Image_FreeImage(qp);

        // MIP (Q1) и SPR (Q1) — через state на глобале
        Image_Reset();
        img_mut().hint = image_hint_t::IL_HINT_Q1;
        let mut mip = vec![0u8; 40 + 16];
        mip[0..4].copy_from_slice(b"test");
        mip[16..20].copy_from_slice(&2u32.to_le_bytes());
        mip[20..24].copy_from_slice(&2u32.to_le_bytes());
        mip[24..28].copy_from_slice(&40u32.to_le_bytes());
        mip[40..44].copy_from_slice(&[230, 1, 2, 3]);
        assert_eq!(Image_LoadMIP(b"x\0".as_ptr() as *const c_char, mip.as_ptr(), mip.len()), qboolean::True);
        assert_ne!(img_mut().flags & IMAGE_HAS_LUMA, 0);
        assert_eq!(img_mut().r#type, PF_INDEXED_32);

        Image_Reset();
        img_mut().hint = image_hint_t::IL_HINT_Q1;
        let mut spr = vec![0u8; 16 + 4];
        spr[8..12].copy_from_slice(&2u32.to_le_bytes());
        spr[12..16].copy_from_slice(&2u32.to_le_bytes());
        spr[16..20].copy_from_slice(&[5, 6, 7, 8]);
        assert_eq!(Image_LoadSPR(b"x\0".as_ptr() as *const c_char, spr.as_ptr(), spr.len()), qboolean::True);

        // PAL через C-API
        let pal768: Vec<u8> = (0..768).map(|i| i as u8).collect();
        assert_eq!(Image_LoadPAL(b"#normal.pal\0".as_ptr() as *const c_char, pal768.as_ptr(), pal768.len()), qboolean::True);
        assert_eq!(img_mut().size, 1024);

        // MDL через SetMDLPointer
        let mut fin_data = vec![1u8, 2, 3, 4];
        fin_data.extend((0..768).map(|i| i as u8));
        let fin_ptr = alloc_from_slice(&fin_data);
        Image_SetMDLPointer(fin_ptr);
        Image_Reset();
        img_mut().hint = image_hint_t::IL_HINT_HL;
        let mut hdr = vec![0u8; 80 + 4 + 768]; // filesize как размер буфера модели в C
        hdr[68..72].copy_from_slice(&2u32.to_le_bytes());
        hdr[72..76].copy_from_slice(&2u32.to_le_bytes());
        assert_eq!(Image_LoadMDL(b"x.mdl\0".as_ptr() as *const c_char, hdr.as_ptr(), hdr.len()), qboolean::True);
        mem_free(fin_ptr);


        // FNT (HL qfont): calc-size совпадает с длиной буфера
        {
            Image_Reset();
            img_mut().hint = image_hint_t::IL_HINT_HL;
            let mut fbuf = vec![0u8; 1040 + 16 + 2 + 768 + 64];
            fbuf[0..4].copy_from_slice(&1u32.to_le_bytes());
            fbuf[4..8].copy_from_slice(&1u32.to_le_bytes());
            for i in 0..16 { fbuf[1040 + i] = i as u8; }
            fbuf[1056..1058].copy_from_slice(&256u16.to_le_bytes());
            assert_eq!(Image_LoadFNT(b"x.fnt\0".as_ptr() as *const c_char, fbuf.as_ptr(), fbuf.len()), qboolean::True);
            assert_eq!(img_mut().width, 16);
        }

        // DDS через dispatch: без IL_DDS_HARDWARE DXT отклоняется, с флагом грузится
        {
            let mut dbuf = dds_header(4, 4, TYPE_DXT1, 0, 8);
            dbuf.extend_from_slice(&[9u8; 8]);
            assert!(Image_Load(b"x.dds\0".as_ptr() as *const c_char, dbuf.as_ptr(), dbuf.len()).is_null());
            Image_SetForceFlags(IL_DDS_HARDWARE as uint);
            let dpack = Image_Load(b"x.dds\0".as_ptr() as *const c_char, dbuf.as_ptr(), dbuf.len());
            assert!(!dpack.is_null());
            assert_eq!(unsafe { (*dpack).r#type }, PF_DXT1);
            Image_FreeImage(dpack);
            Image_SetForceFlags(0);
        }

        // Flip/Resample через C-API на глобале
        {
            Image_Reset();
            let px: Vec<u8> = vec![1,0,0,255, 2,0,0,255, 3,0,0,255, 4,0,0,255];
            let (mut fw, mut fh) = (2u16, 2u16);
            let fout = Image_FlipInternal(px.as_ptr(), &mut fw, &mut fh, PF_RGBA_32 as c_int, IMAGE_FLIP_X);
            assert!(!fout.is_null());
            assert_eq!(unsafe { slice_from_raw(fout, 16) }, &[2,0,0,255, 1,0,0,255, 4,0,0,255, 3,0,0,255]);
            let mut done = qboolean::True;
            let same = Image_ResampleInternal(px.as_ptr() as *const c_void, 2, 2, 2, 2, PF_RGBA_32 as c_int, &mut done);
            assert_eq!(same, px.as_ptr() as *mut byte);
            assert_eq!(done, qboolean::False);
            let rs = Image_ResampleInternal(px.as_ptr() as *const c_void, 2, 2, 4, 4, PF_RGBA_32 as c_int, &mut done);
            assert!(!rs.is_null() && rs != px.as_ptr() as *mut byte);
            assert_eq!(done, qboolean::True);
        }

        // SaveTGA в файл (overwrite разрешён force-флагом) + Image_Save dispatch
        let p2 = rgb_pix(2, 2, &[255,0,0, 0,255,0, 0,0,255, 9,9,9]);
        let raw = Box::into_raw(p2);
        Image_SetForceFlags(IL_ALLOW_OVERWRITE as uint);
        let path = "/tmp/opencode/w3b039_savetga_test.tga";
        let cpath = std::ffi::CString::new(path).unwrap();
        assert_eq!(Image_SaveTGA(cpath.as_ptr(), raw), qboolean::True);
        assert_eq!(std::fs::metadata(path).unwrap().len(), 18 + 26 + 12);
        let _ = std::fs::remove_file(path);
        Image_Save(cpath.as_ptr(), raw);
        assert!(std::path::Path::new(path).exists());
        let _ = std::fs::remove_file(path);
        Image_SetForceFlags(0);
        unsafe { let b = Box::from_raw(raw); mem_free(b.buffer); }

        // tempbuffer от Flip/Resample глобала не течёт в тесты дальше: освобождаем
        let t = img_mut().tempbuffer;
        if !t.is_null() { mem_free(t); img_mut().tempbuffer = std::ptr::null_mut(); }
    }
}
