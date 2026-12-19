//! W3-B056: порт `libmpg/frame.c` + `frame.h` (mpg123 compact, Uncle Mike).
//!
//! Реально перенесено: параметры/состояние кадра, индекс и fuzzy-seek,
//! gapless-логика, RVA, буферы (в безопасной owned-модели вместо malloc/алиасов),
//! разбор MPEG-заголовка (`decode_header` из parse.c + маски mpeghead.h),
//! Layer3 side-info (`III_get_side_info` из layer3.c), минимальный BitReader.
//! Слои 1/2/3 декодируются через [`FrameDecoder`]; дефолтные методы —
//! нейтральный Err-шёв (`MPG123_ERR`): интегратор подставляет реальный
//! декодер переопределением (аналог C-указателей функций в хэндле).
//! Чужие таблицы/ридер помечены `DEDUP`/`NEEDS` для дедупликации
//! с батчами format.c/index.c/getbits.h/reader.c/layer3.c при сборке всего движка.

pub const MAXFRAMESIZE: usize = 3456;
pub const NUM_CHANNELS: usize = 2;
pub const SBLIMIT: usize = 32;
pub const SSLIMIT: usize = 18;
pub const GAPLESS_DELAY: i64 = 529;
pub const INDEX_SIZE: i64 = 1000;
pub const MPG123_RATES: usize = 9;
pub const MPG123_ENCODINGS: usize = 2;
pub const FRAME_ACCURATE: i32 = 0x1;
pub const FRAME_FRANKENSTEIN: i32 = 0x2;
pub const FRAME_FRESH_DECODER: i32 = 0x4;
pub const MPG123_CBR: i32 = 0;
pub const MPG123_VBR: i32 = 1;
pub const MPG123_ABR: i32 = 2;
pub const MPG_MD_STEREO: i32 = 0;
pub const MPG_MD_JOINT_STEREO: i32 = 1;
pub const MPG_MD_DUAL_CHANNEL: i32 = 2;
pub const MPG_MD_MONO: i32 = 3;
pub const SINGLE_STEREO: i32 = -1;
pub const SINGLE_LEFT: i32 = 0;
pub const SINGLE_RIGHT: i32 = 1;
pub const SINGLE_MIX: i32 = 3;
// mpg123_errors (только используемые здесь)
pub const MPG123_ERR: i32 = -1;
pub const MPG123_OK: i32 = 0;
pub const MPG123_BAD_OUTFORMAT: i32 = 1;
pub const MPG123_BAD_BUFFER: i32 = 6;
pub const MPG123_OUT_OF_MEM: i32 = 7;
pub const MPG123_BAD_HANDLE: i32 = 10;
// флаги
pub const MPG123_FORCE_MONO: i64 = 0x7;
pub const MPG123_FORCE_STEREO: i64 = 0x8;
pub const MPG123_GAPLESS: i64 = 0x40;
pub const MPG123_NO_RESYNC: i64 = 0x80;
pub const MPG123_FUZZY: i64 = 0x200;
pub const MPG123_IGNORE_INFOFRAME: i64 = 0x4000;
pub const MPG123_AUTO_RESAMPLE: i64 = 0x8000;
pub const MPG123_IGNORE_STREAMLENGTH: i64 = 0x1000;
// parse.c enum parse_codes
pub const PARSE_MORE: i32 = -10;
pub const PARSE_ERR: i32 = MPG123_ERR;
pub const PARSE_END: i32 = 10;
pub const PARSE_GOOD: i32 = 1;
pub const PARSE_BAD: i32 = 0;
pub const PARSE_RESYNC: i32 = 2;
pub const PARSE_AGAIN: i32 = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AlTable { pub bits: i16, pub d: i16 }

/// C: outbuffer_t. Указатели заменены owned-хранилищем + data_offset (выравнивание 16).
#[derive(Clone, Debug, Default)]
pub struct OutBuffer {
    pub p_off: usize, pub fill: usize, pub size: usize,
    pub rdata: Vec<u8>, pub data_offset: usize,
}
impl OutBuffer {
    pub fn data(&self) -> &[u8] {
        let e = self.data_offset.saturating_add(self.size).min(self.rdata.len());
        if self.data_offset <= e { &self.rdata[self.data_offset..e] } else { &[] }
    }
    pub fn data_mut(&mut self) -> &mut [u8] {
        let e = self.data_offset.saturating_add(self.size).min(self.rdata.len());
        if self.data_offset <= e { &mut self.rdata[self.data_offset..e] } else { &mut [] }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AudioFormat {
    pub encoding: i32, pub encsize: i32, pub dec_enc: i32, pub dec_encsize: i32,
    pub channels: i32, pub rate: i32,
}
pub fn invalidate_format(af: &mut AudioFormat) { af.encoding = 0; af.channels = 0; af.rate = 0; }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Parm {
    pub verbose: i32, pub flags: i64, pub down_sample: i32, pub rva: i32,
    pub halfspeed: i64, pub doublespeed: i64, pub timeout: i64,
    pub audio_caps: [[[u8; MPG123_ENCODINGS]; MPG123_RATES + 1]; NUM_CHANNELS],
    pub outscale: f64, pub resync_limit: i64, pub index_size: i64,
    pub preframes: i64, pub feedpool: i64, pub feedbuffer: i64,
}
/// format.c: обе my_encodings входят в good_encodings этого билда => caps=1 везде.
pub fn mpg123_fmt_all(mp: &mut Parm) -> i32 {
    for ch in 0..NUM_CHANNELS { for r in 0..=MPG123_RATES { for e in 0..MPG123_ENCODINGS { mp.audio_caps[ch][r][e] = 1; } } }
    MPG123_OK
}
pub fn frame_default_parm(mp: &mut Parm) {
    mp.outscale = 1.0; mp.flags = 0;
    mp.flags |= MPG123_GAPLESS; mp.flags |= MPG123_AUTO_RESAMPLE;
    mp.down_sample = 0; mp.rva = 0; mp.halfspeed = 0; mp.doublespeed = 0;
    mp.verbose = 0; mp.timeout = 0; mp.resync_limit = 1024;
    mp.index_size = INDEX_SIZE; mp.preframes = 4;
    mpg123_fmt_all(mp);
    mp.feedpool = 5; mp.feedbuffer = 4096;
}

/// frame_index_t (index.c) — минимальный верный порт, нужен frame_index_find.
#[derive(Clone, Debug)]
pub struct FrameIndex {
    pub data: Vec<i64>, pub step: i64, pub next: i64,
    pub size: usize, pub fill: usize, pub grow_size: usize,
}
impl Default for FrameIndex {
    fn default() -> Self { let mut f = Self { data: Vec::new(), step: 1, next: 0, size: 0, fill: 0, grow_size: 0 }; f.next = f.next_frame(); f }
}
impl FrameIndex {
    pub fn next_frame(&self) -> i64 { self.fill as i64 * self.step }
    pub fn init(&mut self) { self.data.clear(); self.step = 1; self.fill = 0; self.size = 0; self.grow_size = 0; self.next = self.next_frame(); }
    pub fn exit(&mut self) { self.init(); }
    pub fn reset(&mut self) { self.fill = 0; self.step = 1; self.next = self.next_frame(); }
    fn shrink(&mut self) {
        if self.fill >= 2 {
            self.step *= 2; self.fill /= 2;
            for c in 0..self.fill { let v = self.data[2 * c]; self.data[c] = v; }
        }
        self.next = self.next_frame();
    }
    pub fn resize(&mut self, newsize: usize) -> i32 {
        if newsize == self.size { return 0; }
        while self.fill > newsize { let before = self.fill; self.shrink(); if self.fill == before { self.fill = newsize; break; } }
        self.data.resize(newsize, 0); self.size = newsize;
        if self.fill > self.size { self.fill = self.size; }
        self.next = self.next_frame(); 0
    }
    pub fn add(&mut self, pos: i64) {
        if self.fill == self.size {
            let framenum = self.fill as i64 * self.step;
            let grew = self.grow_size != 0 && self.resize(self.size + self.grow_size) == 0;
            if !grew { self.shrink(); }
            if self.next != framenum { return; }
        }
        if self.fill < self.size && self.fill < self.data.len() {
            self.data[self.fill] = pos; self.fill += 1; self.next = self.next_frame();
        }
    }
    pub fn set(&mut self, offsets: &[i64], step: i64, fill: usize) -> i32 {
        if self.resize(fill) == -1 { return -1; }
        self.step = step;
        if !offsets.is_empty() {
            let n = fill.min(offsets.len()); self.data[..n].copy_from_slice(&offsets[..n]); self.fill = n;
        } else { self.fill = 0; }
        self.next = self.next_frame(); 0
    }
}

/// aligned_pointer из frame.c, в терминах адресов/смещений.
pub fn aligned_pointer(addr: usize, alignment: usize) -> usize {
    if alignment == 0 { return addr; }
    let off = addr % alignment; if off != 0 { addr + alignment - off } else { addr }
}
pub fn aligned_offset(base_addr: usize, alignment: usize) -> usize { aligned_pointer(base_addr, alignment) - base_addr }

// ---------- BitReader (DEDUP: getbits.h, минимальный) ----------
/// Big-endian чтение бит. `bit_pos` — абсолютная битовая позиция в `data`.
/// Методы getbits/getbits_fast/get1bit/backbits/skipbits повторяют macros getbits.h
/// (упрощённо побитно; side-info короткая). При слиянии батчей заменить общим getbits.
#[derive(Debug)]
pub struct BitReader<'a> { pub data: &'a mut [u8], pub bit_pos: usize }
impl<'a> BitReader<'a> {
    pub fn new(data: &'a mut [u8], byte_off: usize) -> Self { Self { data, bit_pos: byte_off * 8 } }
    pub fn from_bit_pos(data: &'a mut [u8], bit_pos: usize) -> Self { Self { data, bit_pos } }
    pub fn bitindex(&self) -> u32 { (self.bit_pos % 8) as u32 }
    pub fn word_off(&self) -> usize { self.bit_pos / 8 }
    pub fn getbits(&mut self, n: u32) -> u32 {
        let mut v: u32 = 0;
        for _ in 0..n {
            let byte = self.data.get(self.bit_pos / 8).copied().unwrap_or(0);
            let bit = (byte >> (7 - (self.bit_pos % 8))) & 1;
            v = (v << 1) | bit as u32; self.bit_pos += 1;
        }
        v
    }
    pub fn getbits_fast(&mut self, n: u32) -> u32 { self.getbits(n) }
    pub fn get1bit(&mut self) -> u32 { self.getbits(1) }
    pub fn skipbits(&mut self, n: u32) -> u32 { self.getbits(n) }
    pub fn backbits(&mut self, n: usize) { self.bit_pos = self.bit_pos.saturating_sub(n); }
    pub fn set_word_byte(&mut self, rel: usize, v: u8) { if let Some(b) = self.data.get_mut(self.word_off() + rel) { *b = v; } }
    pub fn zero_word_range(&mut self, rel: usize, len: usize) {
        let s = self.word_off() + rel;
        for i in s..(s + len).min(self.data.len()) { self.data[i] = 0; }
    }
}

// ---------- Заголовок кадра (mpeghead.h + parse.c decode_header) ----------
pub const HDR_SYNC: u32 = 0xffe0_0000;
pub const HDR_VERSION: u32 = 0x0018_0000;
pub const HDR_LAYER: u32 = 0x0006_0000;
pub const HDR_CRC: u32 = 0x0001_0000;
pub const HDR_BITRATE: u32 = 0x0000_f000;
pub const HDR_SAMPLERATE: u32 = 0x0000_0c00;
pub const HDR_PADDING: u32 = 0x0000_0200;
pub const HDR_PRIVATE: u32 = 0x0000_0100;
pub const HDR_CHANNEL: u32 = 0x0000_00c0;
pub const HDR_CHANEX: u32 = 0x0000_0030;
pub const HDR_COPYRIGHT: u32 = 0x8;
pub const HDR_ORIGINAL: u32 = 0x4;
pub const HDR_EMPHASIS: u32 = 0x3;
pub const HDR_CMPMASK: u32 = HDR_SYNC | HDR_VERSION | HDR_LAYER | HDR_SAMPLERATE;
pub const HDR_SAMEMASK: u32 = HDR_SYNC | HDR_VERSION | HDR_LAYER | HDR_BITRATE | HDR_SAMPLERATE | HDR_CHANNEL | HDR_CHANEX;
pub const HDR_SAMPMASK: u32 = HDR_VERSION | HDR_SAMPLERATE;
pub fn hdr_sync_val(h: u32) -> u32 { (h & HDR_SYNC) >> 21 }
pub fn hdr_version_val(h: u32) -> u32 { (h & HDR_VERSION) >> 19 }
pub fn hdr_layer_val(h: u32) -> u32 { (h & HDR_LAYER) >> 17 }
pub fn hdr_crc_val(h: u32) -> u32 { (h & HDR_CRC) >> 16 }
pub fn hdr_bitrate_val(h: u32) -> u32 { (h & HDR_BITRATE) >> 12 }
pub fn hdr_samplerate_val(h: u32) -> u32 { (h & HDR_SAMPLERATE) >> 10 }
pub fn hdr_padding_val(h: u32) -> u32 { (h & HDR_PADDING) >> 9 }
pub fn hdr_private_val(h: u32) -> u32 { (h & HDR_PRIVATE) >> 8 }
pub fn hdr_channel_val(h: u32) -> u32 { (h & HDR_CHANNEL) >> 6 }
pub fn hdr_chanex_val(h: u32) -> u32 { (h & HDR_CHANEX) >> 4 }
pub fn hdr_copyright_val(h: u32) -> u32 { (h & HDR_COPYRIGHT) >> 3 }
pub fn hdr_original_val(h: u32) -> u32 { (h & HDR_ORIGINAL) >> 2 }
pub fn hdr_emphasis_val(h: u32) -> u32 { h & HDR_EMPHASIS }
pub fn head_check(head: u32) -> bool {
    !((head & HDR_SYNC) != HDR_SYNC || hdr_layer_val(head) == 0 || hdr_bitrate_val(head) == 0xf || hdr_samplerate_val(head) == 0x3)
}
pub fn header_mono(newhead: u32) -> bool { hdr_channel_val(newhead) == MPG_MD_MONO as u32 }
pub fn head_compatible(fred: u32, bret: u32) -> bool {
    (fred & HDR_CMPMASK) == (bret & HDR_CMPMASK) && header_mono(fred) == header_mono(bret)
}
pub fn parse_header_bytes(b: &[u8]) -> Option<u32> {
    if b.len() < 4 { None } else { Some(((b[0] as u32) << 24) | ((b[1] as u32) << 16) | ((b[2] as u32) << 8) | b[3] as u32) }
}
// tabsel_123[lsf][lay-1][bitrate_index], 16-й элемент в C неявный ноль.
pub const TABSEL_123: [[i32; 16]; 2] = [
    [0, 32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448, 0],
    [0, 32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256, 0],
];
pub const TABSEL_123_L2: [[i32; 16]; 2] = [
    [0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384, 0],
    [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0],
];
pub const TABSEL_123_L3: [[i32; 16]; 2] = [
    [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0],
    [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0],
];
pub const FREQS: [i64; 9] = [44100, 48000, 32000, 22050, 24000, 16000, 11025, 12000, 8000];

// ---------- Layer3 side-info (layer3.c III_get_side_info + bandInfo.longIdx) ----------
pub const BAND_INFO_LONG_IDX: [[u16; 23]; 9] = [
    [0,4,8,12,16,20,24,30,36,44,52,62,74,90,110,134,162,196,238,288,342,418,576],
    [0,4,8,12,16,20,24,30,36,42,50,60,72,88,106,128,156,190,230,276,330,384,576],
    [0,4,8,12,16,20,24,30,36,44,54,66,82,102,126,156,194,240,296,364,448,550,576],
    [0,6,12,18,24,30,36,44,54,66,80,96,116,140,168,200,238,284,336,396,464,522,576],
    [0,6,12,18,24,30,36,44,54,66,80,96,114,136,162,194,232,278,332,394,464,540,576],
    [0,6,12,18,24,30,36,44,54,66,80,96,116,140,168,200,238,284,336,396,464,522,576],
    [0,6,12,18,24,30,36,44,54,66,80,96,116,140,168,200,238,284,336,396,464,522,576],
    [0,6,12,18,24,30,36,44,54,66,80,96,116,140,168,200,238,284,336,396,464,522,576],
    [0,12,24,36,48,60,72,88,108,132,160,192,232,280,336,400,476,566,568,570,572,574,576],
];
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GrInfo {
    pub scfsi: i32, pub part2_3_length: u32, pub big_values: u32, pub scalefac_compress: u32,
    pub block_type: u32, pub mixed_block_flag: u32, pub table_select: [u32; 3],
    pub maxband: [i32; 3], pub maxbandl: i32, pub maxb: u32,
    pub region1start: u32, pub region2start: u32, pub preflag: u32,
    pub scalefac_scale: u32, pub count1table_select: u32,
    /// Индексы в gainpow2 вместо float* (pow2gain / full_gain[i]).
    pub pow2gain_idx: i32, pub full_gain_idx: [i32; 3],
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChannelSideInfo { pub gr: [GrInfo; 2] }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SideInfo { pub main_data_begin: u32, pub private_bits: u32, pub ch: [ChannelSideInfo; 2] }

/// Точный порт III_get_side_info. Ридер должен стоять на начале side-info
/// (после 4 байт заголовка и, при CRC, 2 байт CRC — они уже в `ssize`).
/// Возвращает Err(1) там, где C возвращает 1 (window-switch при block_type==0);
/// Err(MPG123_ERR) на несовместимых аргументах. Обновляет `fr.bitreservoir`,
/// при main_data_begin > reservoir патчит байты в данных ридера, как C в bsbuf.
pub fn parse_side_info(fr: &mut FrameHandle, r: &mut BitReader, stereo: i32,
                      ms_stereo: bool, sfreq: usize, single: i32) -> Result<SideInfo, i32> {
    if !(1..=2).contains(&stereo) || sfreq > 8 { return Err(MPG123_ERR); }
    let lsf = fr.lsf != 0;
    let powdiff: i32 = if single == SINGLE_MIX { 4 } else { 0 };
    let tabs: [u32; 5] = if lsf { [1, 8, 1, 2, 9] } else { [2, 9, 5, 3, 4] };
    let mut si = SideInfo::default();
    si.main_data_begin = r.getbits(tabs[1]);
    if si.main_data_begin > fr.bitreservoir {
        r.backbits(tabs[1] as usize);
        if !lsf {
            r.set_word_byte(0, (fr.bitreservoir >> 1) as u8);
            r.set_word_byte(1, ((fr.bitreservoir & 1) << 7) as u8);
        } else { r.set_word_byte(0, fr.bitreservoir as u8); }
        let ssize = fr.ssize.max(2) as usize;
        r.zero_word_range(2, ssize - 2);
        si.main_data_begin = r.getbits(tabs[1]);
    }
    let res = fr.bitreservoir as i64 + fr.framesize as i64 - fr.ssize as i64 - if fr.error_protection != 0 { 2 } else { 0 };
    let cap = if lsf { 255 } else { 511 };
    fr.bitreservoir = res.clamp(0, cap) as u32; // clamp вместо wrap при битых полях
    si.private_bits = if stereo == 1 { r.getbits_fast(tabs[2]) } else { r.getbits_fast(tabs[3]) };
    if !lsf {
        for ch in 0..stereo as usize {
            si.ch[ch].gr[0].scfsi = -1;
            si.ch[ch].gr[1].scfsi = r.getbits_fast(4) as i32;
        }
    }
    for gr in 0..tabs[0] as usize {
        for ch in 0..stereo as usize {
            let g = &mut si.ch[ch].gr[gr];
            g.part2_3_length = r.getbits(12);
            g.big_values = r.getbits(9).min(288);
            g.pow2gain_idx = 256 - r.getbits_fast(8) as i32 + powdiff + if ms_stereo { 2 } else { 0 };
            g.scalefac_compress = r.getbits(tabs[4]);
            if r.get1bit() != 0 {
                g.block_type = r.getbits_fast(2);
                g.mixed_block_flag = r.get1bit();
                g.table_select[0] = r.getbits_fast(5);
                g.table_select[1] = r.getbits_fast(5);
                g.table_select[2] = 0;
                let base = g.pow2gain_idx;
                for i in 0..3 { g.full_gain_idx[i] = base + ((r.getbits_fast(3) as i32) << 3); }
                if g.block_type == 0 { return Err(1); }
                if (!lsf || g.block_type == 2) && fr.mpeg25 == 0 {
                    g.region1start = 36 >> 1; g.region2start = 576 >> 1;
                } else if fr.mpeg25 != 0 {
                    let r0c: usize = if g.block_type == 2 && g.mixed_block_flag == 0 { 5 } else { 7 };
                    let r1c = 20i32 - r0c as i32;
                    g.region1start = (BAND_INFO_LONG_IDX[sfreq][r0c + 1] >> 1) as u32;
                    g.region2start = (BAND_INFO_LONG_IDX[sfreq][(r0c as i32 + 1 + r1c + 1) as usize] >> 1) as u32;
                } else { g.region1start = 54 >> 1; g.region2start = 576 >> 1; }
            } else {
                for i in 0..3 { g.table_select[i] = r.getbits_fast(5); }
                let r0c = r.getbits_fast(4) as usize;
                let r1c = r.getbits_fast(3) as usize;
                g.region1start = (BAND_INFO_LONG_IDX[sfreq][r0c + 1] >> 1) as u32;
                if r0c + 1 + r1c + 1 > 22 { g.region2start = 576 >> 1; }
                else { g.region2start = (BAND_INFO_LONG_IDX[sfreq][r0c + 1 + r1c + 1] >> 1) as u32; }
                g.block_type = 0; g.mixed_block_flag = 0;
            }
            if !lsf { g.preflag = r.get1bit(); }
            g.scalefac_scale = r.get1bit();
            g.count1table_select = r.get1bit();
        }
    }
    Ok(si)
}

/// Аргументы side-info из состояния кадра (голова do_layer3).
pub fn layer3_side_info_args(fr: &FrameHandle) -> (i32, bool, usize, i32) {
    let mut single = fr.single;
    if fr.stereo == 1 { single = SINGLE_LEFT; }
    let ms = fr.mode == MPG_MD_JOINT_STEREO && (fr.mode_ext & 0x2) != 0;
    (fr.stereo, ms, fr.sampling_frequency.max(0) as usize, single)
}

// ---------- Декодеры слоёв (чужие файлы: layer1/layer2/layer3/synth/tabinit) ----------
// REALIZATION W3-B056: дефолты — нейтральные Err-швы (MPG123_ERR, без паники),
// интегратор переопределяет методы реальным декодером (в C это указатели
// do_layer/synth_* в хэндле, в frame.c-init равны NULL). Прямая привязка
// соседних батчей не стыкуется по типам: W3-B060 ждёт свой
// `w3_b060::Mpg123Handle`+`Layer3Tables` (а его dct36/dct12 — ещё заглушки
// интегратора), W3-B067 `synth_1to1` ждёт свой `w3_b067::SynthHandle` и
// band_ptr, отдельных layer1/layer2-батчей в компактном билде нет
// (parse.c ставит do_layer=do_layer3, decode_header ниже режет lay!=3).
pub trait FrameDecoder {
    fn do_layer1(&mut self, _fr: &mut FrameHandle) -> i32 { MPG123_ERR }
    fn do_layer2(&mut self, _fr: &mut FrameHandle) -> i32 { MPG123_ERR }
    fn do_layer3(&mut self, _fr: &mut FrameHandle) -> i32 { MPG123_ERR }
    fn do_layer(&mut self, fr: &mut FrameHandle) -> i32 {
        match fr.lay { 1 => self.do_layer1(fr), 2 => self.do_layer2(fr), 3 => self.do_layer3(fr), _ => MPG123_ERR }
    }
    /// C: fr->make_decode_tables (NULL в frame.c-init => no-op).
    fn make_decode_tables(&mut self, _fr: &mut FrameHandle) {}
    fn synth(&mut self, _fr: &mut FrameHandle) -> i32 { MPG123_ERR }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct StubFrameDecoder;
impl FrameDecoder for StubFrameDecoder {}

/// Верхнеуровневый декод кадра: заголовок уже разобран в fr (см. decode_header).
pub fn decode_frame<D: FrameDecoder>(fr: &mut FrameHandle, dec: &mut D) -> i32 { dec.do_layer(fr) }
/// Полный top-level путь: head_check -> decode_header -> decode_frame.
pub fn decode_frame_from_bytes<D: FrameDecoder>(fr: &mut FrameHandle, dec: &mut D, head4: &[u8], freeformat_count: &mut i32) -> i32 {
    let Some(h) = parse_header_bytes(head4) else { return PARSE_BAD };
    if !head_check(h) { return PARSE_BAD; }
    let r = decode_header(fr, h, freeformat_count);
    if r != PARSE_GOOD { return r; }
    decode_frame(fr, dec)
}

// ---------- Состояние кадра (mpg123_handle_t, только нужное frame.c/parse-head/side-info) ----------
pub struct FrameHandle {
    pub fresh: i32, pub new_format: i32,
    pub hybrid_block: [[[f32; SBLIMIT * SSLIMIT]; 2]; 2],
    pub hybrid_blc: [i32; 2],
    pub rawbuffs: Vec<u8>, pub rawbuffss: usize,
    pub short_buffs_off: [[usize; 2]; 2], pub float_buffs_off: [[usize; 2]; 2],
    pub rawdecwin: Vec<u8>, pub rawdecwins: usize, pub decwin: Vec<f32>,
    pub layerscratch: Vec<f32>,
    pub bo: i32, pub ssave: [u8; 34], pub halfphase: i32,
    pub long_limit: [[i32; 23]; 9], pub short_limit: [[i32; 14]; 9],
    pub gainpow2: [f32; 256 + 118 + 4],
    pub verbose: i32,
    pub stereo: i32, pub jsbound: i32, pub single: i32,
    pub ii_sblimit: i32, pub down_sample_sblimit: i32,
    pub lsf: i32, pub mpeg25: i32, pub down_sample: i32, pub header_change: i32,
    pub lay: i32, pub spf: i64,
    pub error_protection: i32, pub bitrate_index: i32, pub sampling_frequency: i32,
    pub padding: i32, pub extension: i32, pub mode: i32, pub mode_ext: i32,
    pub copyright: i32, pub original: i32, pub emphasis: i32,
    pub framesize: i32, pub freesize: i32, pub freeformat: i32,
    pub freeformat_framesize: i64,
    pub vbr: i32, pub num: i64, pub input_offset: i64, pub playnum: i64, pub audio_start: i64,
    pub state_flags: i32, pub silent_resync: i32,
    pub xing_toc: Option<Box<[u8; 100]>>,
    pub bitindex: i32, pub word_off: usize, pub ultmp: u64, pub uctmp: u8,
    pub maxoutburst: f64, pub lastscale: f64,
    pub rva_level: [i32; 2], pub rva_gain: [f32; 2], pub rva_peak: [f32; 2],
    pub track_frames: i64, pub track_samples: i64, pub mean_framesize: f64, pub mean_frames: i64,
    pub fsizeold: i32, pub ssize: i32,
    pub bitreservoir: u32,
    pub bsspace: [[u8; MAXFRAMESIZE + 512]; 2], pub bs_idx: usize, pub bsnum: i32,
    pub oldhead: u32, pub firsthead: u32, pub abr_rate: i32,
    pub index: FrameIndex,
    pub buffer: OutBuffer, pub af: AudioFormat,
    pub own_buffer: bool, pub outblock: usize, pub to_decode: bool, pub to_ignore: bool,
    pub firstframe: i64, pub lastframe: i64, pub ignoreframe: i64,
    pub gapless_frames: i64, pub firstoff: i64, pub lastoff: i64,
    pub begin_s: i64, pub begin_os: i64, pub end_s: i64, pub end_os: i64, pub fullend_os: i64,
    pub crc: u32, pub err: i32, pub decoder_change: i32, pub delayed_change: i32, pub clip: i64,
    pub metaflags: i32, pub id3buf: [u8; 128],
    pub p: Parm,
    // модели указателей/ридера из чужих файлов (NEEDS reader.c при слиянии)
    pub filelen: i64, pub reader_is_bad: bool,
    pub feedpool_len: usize, pub feedpool_bufsize: usize,
    pub synth_present: bool, pub make_decode_tables_present: bool,
    pub wrapper_present: bool,
    /// Результат guess_freeformat_framesize из parse.c/reader.c должен выставить вызывающий.
    pub pending_freeformat_framesize: Option<i32>,
}
// Вручную: derive(Default) не работает для массивов длиной > 32 (hybrid_block, ssave, gainpow2, bsspace, id3buf).
impl Default for FrameHandle {
    fn default() -> Self {
        Self {
            fresh: 0, new_format: 0,
            hybrid_block: [[[0.0; SBLIMIT * SSLIMIT]; 2]; 2],
            hybrid_blc: [0, 0],
            rawbuffs: Vec::new(), rawbuffss: 0,
            short_buffs_off: [[0; 2]; 2], float_buffs_off: [[0; 2]; 2],
            rawdecwin: Vec::new(), rawdecwins: 0, decwin: Vec::new(),
            layerscratch: Vec::new(),
            bo: 0, ssave: [0; 34], halfphase: 0,
            long_limit: [[0; 23]; 9], short_limit: [[0; 14]; 9],
            gainpow2: [0.0; 256 + 118 + 4],
            verbose: 0,
            stereo: 0, jsbound: 0, single: 0,
            ii_sblimit: 0, down_sample_sblimit: 0,
            lsf: 0, mpeg25: 0, down_sample: 0, header_change: 0,
            lay: 0, spf: 0,
            error_protection: 0, bitrate_index: 0, sampling_frequency: 0,
            padding: 0, extension: 0, mode: 0, mode_ext: 0,
            copyright: 0, original: 0, emphasis: 0,
            framesize: 0, freesize: 0, freeformat: 0,
            freeformat_framesize: 0,
            vbr: 0, num: 0, input_offset: 0, playnum: 0, audio_start: 0,
            state_flags: 0, silent_resync: 0,
            xing_toc: None,
            bitindex: 0, word_off: 0, ultmp: 0, uctmp: 0,
            maxoutburst: 0.0, lastscale: 0.0,
            rva_level: [0, 0], rva_gain: [0.0, 0.0], rva_peak: [0.0, 0.0],
            track_frames: 0, track_samples: 0, mean_framesize: 0.0, mean_frames: 0,
            fsizeold: 0, ssize: 0,
            bitreservoir: 0,
            bsspace: [[0; MAXFRAMESIZE + 512]; 2], bs_idx: 0, bsnum: 0,
            oldhead: 0, firsthead: 0, abr_rate: 0,
            index: FrameIndex::default(),
            buffer: OutBuffer::default(), af: AudioFormat::default(),
            own_buffer: false, outblock: 0, to_decode: false, to_ignore: false,
            firstframe: 0, lastframe: 0, ignoreframe: 0,
            gapless_frames: 0, firstoff: 0, lastoff: 0,
            begin_s: 0, begin_os: 0, end_s: 0, end_os: 0, fullend_os: 0,
            crc: 0, err: 0, decoder_change: 0, delayed_change: 0, clip: 0,
            metaflags: 0, id3buf: [0; 128],
            p: Parm::default(),
            filelen: 0, reader_is_bad: false,
            feedpool_len: 0, feedpool_bufsize: 0,
            synth_present: false, make_decode_tables_present: false,
            wrapper_present: false,
            pending_freeformat_framesize: None,
        }
    }
}
pub struct FrameData<'a> { pub header: u32, pub body: &'a [u8], pub body_bytes: usize }

impl FrameHandle {
    pub fn new() -> Self { let mut fr = Self::default(); fr.init_par(None); fr }
    /// open_bad (reader.c): bad_reader + filelen=-1 + bc_init.
    fn open_bad(&mut self) { self.reader_is_bad = true; self.filelen = -1; self.feedpool_len = 0; }
    pub fn fixed_reset(&mut self) {
        self.open_bad();
        self.to_decode = false; self.to_ignore = false; self.metaflags = 0; self.outblock = 0;
        self.num = -1; self.input_offset = -1; self.playnum = -1;
        self.state_flags = FRAME_ACCURATE; self.silent_resync = 0;
        self.audio_start = 0; self.clip = 0; self.oldhead = 0; self.firsthead = 0;
        self.vbr = MPG123_CBR; self.abr_rate = 0; self.track_frames = 0; self.track_samples = -1;
        self.framesize = 0; self.mean_frames = 0; self.mean_framesize = 0.0; self.freesize = 0;
        self.lastscale = -1.0;
        self.rva_level = [-1, -1]; self.rva_gain = [0.0, 0.0]; self.rva_peak = [0.0, 0.0];
        self.fsizeold = 0; self.firstframe = 0;
        self.ignoreframe = self.firstframe - self.p.preframes;
        self.header_change = 0; self.lastframe = -1; self.fresh = 1; self.new_format = 0;
        self.gapless_init(-1, 0, 0);
        self.lastoff = 0; self.firstoff = 0; self.bo = 1; self.halfphase = 0;
        self.error_protection = 0; self.freeformat_framesize = -1;
    }
    pub fn init_par(&mut self, mp: Option<&Parm>) {
        self.own_buffer = true;
        self.buffer = OutBuffer::default();
        self.rawbuffs.clear(); self.rawbuffss = 0; self.rawdecwin.clear(); self.rawdecwins = 0;
        self.layerscratch.clear(); self.xing_toc = None;
        invalidate_format(&mut self.af);
        self.reader_is_bad = true; self.wrapper_present = false;
        self.decoder_change = 1; self.err = MPG123_OK;
        if let Some(m) = mp { self.p = m.clone(); } else { self.p = Parm::default(); frame_default_parm(&mut self.p); }
        // bc_prepare (reader.c): только учёт пула, реальные буферы — в reader-батче.
        self.feedpool_len = self.p.feedpool.max(0) as usize;
        self.feedpool_bufsize = self.p.feedbuffer.max(0) as usize;
        self.down_sample = 0;
        self.fixed_reset();
        self.synth_present = false; self.make_decode_tables_present = false;
        self.index.init();
        self.index_setup();
    }
    pub fn init(&mut self) { self.init_par(None); }
    pub fn index_setup(&mut self) -> i32 {
        if self.p.index_size >= 0 {
            self.index.grow_size = 0;
            if self.index.resize(self.p.index_size as usize) == 0 { MPG123_OK } else { MPG123_ERR }
        } else {
            self.index.grow_size = (-self.p.index_size) as usize;
            if self.index.size < self.index.grow_size {
                if self.index.resize(self.index.grow_size) == 0 { MPG123_OK } else { MPG123_ERR }
            } else { MPG123_OK }
        }
    }
    fn decode_buffers_reset(&mut self) { for b in &mut self.rawbuffs { *b = 0; } }
    pub fn buffers(&mut self) -> i32 {
        let buffssize = 4352 + 15;
        if !self.rawbuffs.is_empty() && self.rawbuffss != buffssize { self.rawbuffs.clear(); self.rawbuffss = 0; }
        if self.rawbuffs.is_empty() { self.rawbuffs = vec![0; buffssize]; }
        self.rawbuffss = buffssize;
        let base = aligned_offset(self.rawbuffs.as_ptr() as usize, 16);
        self.short_buffs_off = [[base, base + 0x110], [base + 0x220, base + 0x330]];
        self.float_buffs_off = self.short_buffs_off;
        let decwin_size = (512 + 32) * core::mem::size_of::<f32>();
        if !self.rawdecwin.is_empty() && self.rawdecwins != decwin_size { self.rawdecwin.clear(); }
        if self.rawdecwin.is_empty() { self.rawdecwin = vec![0; decwin_size]; }
        self.rawdecwins = decwin_size;
        self.decwin = vec![0.0; 512 + 32];
        if self.layerscratch.is_empty() {
            let n = 2 * SBLIMIT * SSLIMIT + 2 * SSLIMIT * SBLIMIT;
            self.layerscratch = vec![0.0; n];
        }
        self.decode_buffers_reset();
        0
    }
    pub fn buffers_reset(&mut self) -> i32 {
        self.buffer.fill = 0; self.bsnum = 0; self.bs_idx = 1; // bsbuf = bsspace[1]
        self.bitreservoir = 0;
        self.decode_buffers_reset();
        self.bsspace = [[0; MAXFRAMESIZE + 512]; 2];
        self.ssave = [0; 34];
        self.hybrid_blc = [0, 0]; self.hybrid_block = [[[0.0; SBLIMIT * SSLIMIT]; 2]; 2];
        0
    }
    pub fn outbuffer(&mut self) -> i32 {
        let size = self.outblock;
        if !self.own_buffer && self.buffer.size < size { self.err = MPG123_BAD_BUFFER; return MPG123_ERR; }
        if !self.buffer.rdata.is_empty() && self.buffer.size != size { self.buffer.rdata.clear(); }
        self.buffer.size = size;
        if self.buffer.rdata.is_empty() { self.buffer.rdata = vec![0; size + 15]; }
        else if self.buffer.rdata.len() < size + 15 { self.buffer.rdata.resize(size + 15, 0); }
        self.buffer.data_offset = aligned_offset(self.buffer.rdata.as_ptr() as usize, 16);
        self.own_buffer = true; self.buffer.fill = 0;
        MPG123_OK
    }
    pub fn fill_toc(&mut self, input: &[u8]) -> bool {
        if input.len() < 100 { return false; }
        let mut toc = Box::new([0u8; 100]); toc.copy_from_slice(&input[..100]);
        self.xing_toc = Some(toc); true
    }
    fn free_toc(&mut self) { self.xing_toc = None; }
    pub fn reset(&mut self) -> i32 { self.buffers_reset(); self.fixed_reset(); self.free_toc(); self.index.reset(); 0 }
    pub fn exit(&mut self) {
        self.buffer.rdata.clear(); self.buffer.data_offset = 0;
        self.rawbuffs.clear(); self.rawbuffss = 0;
        self.rawdecwin.clear(); self.rawdecwins = 0; self.decwin.clear();
        self.layerscratch.clear();
        self.free_toc(); self.index.exit();
        self.wrapper_present = false;
        self.feedpool_len = 0; // bc_cleanup (reader.c)
    }
    pub fn framedata(&self) -> Result<FrameData<'_>, i32> {
        if !self.to_decode { return Err(MPG123_ERR); }
        let n = self.framesize.max(0) as usize;
        let body = &self.bsspace[self.bs_idx][..n.min(MAXFRAMESIZE + 512)];
        Ok(FrameData { header: self.oldhead, body, body_bytes: n })
    }
    pub fn bsbuf(&self) -> &[u8] { &self.bsspace[self.bs_idx] }
    pub fn bsbuf_mut(&mut self) -> &mut [u8] { &mut self.bsspace[self.bs_idx] }
    /// set_pointer (parse.c) в терминах word_off/bitindex.
    pub fn set_pointer(&mut self, backstep: i64) {
        let bs = backstep.max(0) as usize;
        let cur = self.bs_idx; let other = cur ^ 1;
        self.word_off = (self.ssize.max(0) as usize).saturating_sub(bs);
        self.bitindex = 0;
        if bs > 0 {
            let end = self.fsizeold.max(0) as usize;
            let src = end.saturating_sub(bs);
            let n = bs.min(end - src).min((MAXFRAMESIZE + 512).saturating_sub(self.word_off));
            for i in 0..n { let v = self.bsspace[other][src + i]; self.bsspace[cur][self.word_off + i] = v; }
        }
    }
    pub fn frame_skip(&mut self) { if self.lay == 3 { self.set_pointer(512); } }

    fn fuzzy_find(&mut self, want_frame: i64) -> (i64, i64) {
        let mut ret = self.audio_start; let mut get_frame: i64 = 0;
        if self.xing_toc.is_some() && self.track_frames > 0 && self.filelen > 0 {
            let mut e = (want_frame as f64 * 100.0 / self.track_frames as f64) as i32;
            e = e.clamp(0, 99);
            get_frame = (e as f64 / 100.0 * self.track_frames as f64) as i64;
            self.state_flags &= !FRAME_ACCURATE; self.silent_resync = 1;
            let byte = self.xing_toc.as_ref().map(|t| t[e as usize] as f64).unwrap_or(0.0);
            ret = (byte / 256.0 * self.filelen as f64) as i64;
        } else if self.mean_framesize > 0.0 {
            self.state_flags &= !FRAME_ACCURATE; self.silent_resync = 1;
            get_frame = want_frame;
            ret = (self.audio_start as f64 + self.mean_framesize * want_frame as f64) as i64;
        }
        (ret, get_frame)
    }
    pub fn index_find(&mut self, want_frame: i64) -> (i64, i64) {
        let mut gopos: i64 = 0;
        if self.index.fill > 0 {
            let step = if self.index.step == 0 { 1 } else { self.index.step };
            let mut fi = if want_frame >= 0 { (want_frame / step) as usize } else { 0 };
            if fi >= self.index.fill {
                if (self.p.flags & MPG123_FUZZY) != 0
                    && want_frame - (self.index.fill as i64 - 1) * step > 10 {
                    let (g, get) = self.fuzzy_find(want_frame);
                    if g > self.audio_start { return (g, get); }
                }
                fi = self.index.fill - 1;
            }
            let get_frame = fi as i64 * step;
            gopos = self.index.data.get(fi).copied().unwrap_or(0);
            self.state_flags |= FRAME_ACCURATE;
            (gopos, get_frame)
        } else if (self.p.flags & MPG123_FUZZY) != 0 {
            self.fuzzy_find(want_frame)
        } else {
            self.firsthead = 0; self.oldhead = 0; (gopos, 0)
        }
    }
    pub fn ins2outs(&self, ins: i64) -> i64 { match self.down_sample { 0 => ins >> self.down_sample, _ => 0 } }
    pub fn outs(&self, num: i64) -> i64 { match self.down_sample { 0 => (self.spf >> self.down_sample) * num, _ => 0 } }
    pub fn expect_outsamples(&self) -> i64 { match self.down_sample { 0 => self.spf >> self.down_sample, _ => 0 } }
    pub fn offset(&self, outs: i64) -> i64 {
        match self.down_sample {
            0 => { let d = self.spf >> self.down_sample; if d == 0 { 0 } else { outs / d } }
            _ => 0,
        }
    }
    pub fn gapless_init(&mut self, framecount: i64, bskip: i64, eskip: i64) {
        self.gapless_frames = framecount;
        if self.gapless_frames > 0 && bskip >= 0 && eskip >= 0 {
            self.begin_s = bskip + GAPLESS_DELAY;
            self.end_s = framecount * self.spf - eskip + GAPLESS_DELAY;
        } else { self.begin_s = 0; self.end_s = 0; }
        self.begin_os = 0; self.end_os = 0; self.fullend_os = 0;
    }
    pub fn gapless_realinit(&mut self) {
        self.begin_os = self.ins2outs(self.begin_s);
        self.end_os = self.ins2outs(self.end_s);
        self.fullend_os = if self.gapless_frames > 0 { self.ins2outs(self.gapless_frames * self.spf) } else { 0 };
    }
    pub fn gapless_update(&mut self, total_samples: i64) {
        let gapless_samples = self.gapless_frames * self.spf;
        if self.gapless_frames < 1 { return; }
        if gapless_samples > total_samples {
            self.gapless_init(-1, 0, 0); self.gapless_realinit();
            self.lastframe = -1; self.lastoff = 0;
        }
    }
    fn ignoreframe_calc(&self) -> i64 {
        let mut preshift = self.p.preframes;
        if self.lay == 3 && preshift < 1 { preshift = 1; }
        if self.lay != 3 && preshift > 2 { preshift = 2; }
        self.firstframe - preshift
    }
    pub fn set_frameseek(&mut self, fe: i64) {
        self.firstframe = fe;
        if (self.p.flags & MPG123_GAPLESS) != 0 && self.gapless_frames > 0 {
            let beg_f = self.offset(self.begin_os);
            if fe <= beg_f { self.firstframe = beg_f; self.firstoff = self.begin_os - self.outs(beg_f); }
            else { self.firstoff = 0; }
            if self.end_os > 0 {
                self.lastframe = self.offset(self.end_os);
                self.lastoff = self.end_os - self.outs(self.lastframe);
            } else { self.lastframe = -1; self.lastoff = 0; }
        } else { self.firstoff = 0; self.lastoff = 0; self.lastframe = -1; }
        self.ignoreframe = self.ignoreframe_calc();
    }
    pub fn set_seek(&mut self, sp: i64) {
        self.firstframe = self.offset(sp);
        self.ignoreframe = self.ignoreframe_calc();
        self.firstoff = sp - self.outs(self.firstframe);
    }
    fn get_rva(&self) -> (f64, f64, i32) {
        let (mut p, mut g, mut ret) = (-1.0f64, 0.0f64, 0i32);
        if self.p.rva != 0 {
            let rt = if self.p.rva == 2 && self.rva_level[1] != -1 { 1 } else { 0 };
            if self.rva_level[rt] != -1 { p = self.rva_peak[rt] as f64; g = self.rva_gain[rt] as f64; ret = 1; }
        }
        (p, g, ret)
    }
    pub fn do_rva<D: FrameDecoder>(&mut self, dec: &mut D) {
        let (peak, gain, ok) = self.get_rva();
        let rvafact = if ok == 1 { 10f64.powf(gain / 20.0) } else { 1.0 };
        let mut newscale = self.p.outscale * rvafact;
        if peak * newscale > 1.0 { newscale = 1.0 / peak; }
        if newscale != self.lastscale || self.decoder_change != 0 {
            self.lastscale = newscale;
            if self.make_decode_tables_present { dec.make_decode_tables(self); }
        }
    }
    pub fn do_rva_simple(&mut self) { let mut s = StubFrameDecoder; self.do_rva(&mut s); }
    // --- из parse.c, нужно decode_header ---
    pub fn frame_bitrate(&self) -> i32 {
        if (0..=1).contains(&self.lsf) && (1..=3).contains(&self.lay) && (0..16).contains(&self.bitrate_index) {
            match self.lay { 1 => TABSEL_123[self.lsf as usize][self.bitrate_index as usize], 2 => TABSEL_123_L2[self.lsf as usize][self.bitrate_index as usize], _ => TABSEL_123_L3[self.lsf as usize][self.bitrate_index as usize] }
        } else { 0 }
    }
    pub fn frame_freq(&self) -> i64 { FREQS.get(self.sampling_frequency.max(0) as usize).copied().unwrap_or(0) }
    pub fn compute_bpf(&self) -> f64 {
        let sf = self.sampling_frequency;
        if !(0..9).contains(&sf) { return 1.0; }
        let sh = FREQS[sf as usize] << self.lsf.max(0);
        match self.lay {
            1 => TABSEL_123[self.lsf as usize][self.bitrate_index as usize] as f64 * 12000.0 * 4.0 / sh as f64,
            2 | 3 => self.frame_bitrate() as f64 * 144000.0 / sh as f64,
            _ => 1.0,
        }
    }
    pub fn spf_of(&self) -> i32 { if self.firsthead != 0 { self.spf as i32 } else { MPG123_ERR } }
    pub fn tpf(&self) -> f64 {
        if self.firsthead == 0 || !(0..9).contains(&self.sampling_frequency) { return MPG123_ERR as f64; }
        let bs = [0, 384, 1152, 1152];
        if !(0..4).contains(&self.lay) { return MPG123_ERR as f64; }
        bs[self.lay as usize] as f64 / (FREQS[self.sampling_frequency as usize] << self.lsf.max(0)) as f64
    }
}

/// decode_header (parse.c): требует head_check до вызова. 1=GOOD, 0=BAD, <0 ошибка.
/// Compact-билд поддерживает только Layer3 (`default: PARSE_BAD`), как в C.
pub fn decode_header(fr: &mut FrameHandle, newhead: u32, freeformat_count: &mut i32) -> i32 {
    fr.lay = 4 - hdr_layer_val(newhead) as i32;
    if (hdr_version_val(newhead) & 0x2) != 0 {
        fr.lsf = if (hdr_version_val(newhead) & 0x1) != 0 { 0 } else { 1 };
        fr.sampling_frequency = hdr_samplerate_val(newhead) as i32 + fr.lsf * 3;
        fr.mpeg25 = 0;
    } else {
        fr.sampling_frequency = 6 + hdr_samplerate_val(newhead) as i32;
        fr.mpeg25 = 1; fr.lsf = 1;
    }
    fr.error_protection = hdr_crc_val(newhead) as i32 ^ 0x1;
    fr.bitrate_index = hdr_bitrate_val(newhead) as i32;
    fr.padding = hdr_padding_val(newhead) as i32;
    fr.extension = hdr_private_val(newhead) as i32;
    fr.mode = hdr_channel_val(newhead) as i32;
    fr.mode_ext = hdr_chanex_val(newhead) as i32;
    fr.copyright = hdr_copyright_val(newhead) as i32;
    fr.original = hdr_original_val(newhead) as i32;
    fr.emphasis = hdr_emphasis_val(newhead) as i32;
    fr.freeformat = if (newhead & HDR_BITRATE) == 0 { 1 } else { 0 };
    fr.stereo = if fr.mode == MPG_MD_MONO { 1 } else { 2 };
    if fr.freeformat != 0 {
        if fr.freeformat_framesize < 0 {
            *freeformat_count += 1;
            if *freeformat_count > 5 { return PARSE_BAD; }
            // NEEDS: guess_freeformat_framesize (parse.c + reader head_shift) — stream-доступ чужих батчей.
            let Some(sz) = fr.pending_freeformat_framesize else { return PARSE_BAD };
            fr.framesize = sz;
            fr.freeformat_framesize = (sz - fr.padding) as i64;
        } else {
            fr.framesize = (fr.freeformat_framesize + fr.padding as i64) as i32;
        }
    }
    match fr.lay {
        3 => {
            fr.spf = if fr.lsf != 0 { 576 } else { 1152 };
            fr.ssize = if fr.lsf != 0 { if fr.stereo == 1 { 9 } else { 17 } } else if fr.stereo == 1 { 17 } else { 32 };
            if fr.error_protection != 0 { fr.ssize += 2; }
            if fr.freeformat == 0 {
                let f = FREQS[fr.sampling_frequency as usize] << fr.lsf;
                fr.framesize = TABSEL_123_L3[fr.lsf as usize][fr.bitrate_index as usize] * 144000 / (f as i32) + fr.padding - 4;
            }
        }
        _ => return PARSE_BAD,
    }
    if fr.framesize > MAXFRAMESIZE as i32 { return PARSE_BAD; }
    PARSE_GOOD
}

// --- свободные C-имена из frame.h (тонкие делегаты к методам) ---
pub fn frame_init(fr: &mut FrameHandle) { fr.init(); }
pub fn frame_init_par(fr: &mut FrameHandle, mp: Option<&Parm>) { fr.init_par(mp); }
pub fn frame_outbuffer(fr: &mut FrameHandle) -> i32 { fr.outbuffer() }
pub fn frame_buffers(fr: &mut FrameHandle) -> i32 { fr.buffers() }
pub fn frame_buffers_reset(fr: &mut FrameHandle) -> i32 { fr.buffers_reset() }
pub fn frame_reset(fr: &mut FrameHandle) -> i32 { fr.reset() }
pub fn frame_exit(fr: &mut FrameHandle) { fr.exit(); }
pub fn frame_index_setup(fr: &mut FrameHandle) -> i32 { fr.index_setup() }
pub fn frame_expect_outsamples(fr: &mut FrameHandle) -> i64 { fr.expect_outsamples() }
pub fn frame_offset(fr: &mut FrameHandle, outs: i64) -> i64 { fr.offset(outs) }
pub fn frame_gapless_init(fr: &mut FrameHandle, c: i64, b: i64, e: i64) { fr.gapless_init(c, b, e); }
pub fn frame_gapless_realinit(fr: &mut FrameHandle) { fr.gapless_realinit(); }
pub fn frame_gapless_update(fr: &mut FrameHandle, t: i64) { fr.gapless_update(t); }
pub fn frame_index_find(fr: &mut FrameHandle, want: i64) -> (i64, i64) { fr.index_find(want) }
pub fn frame_outs(fr: &mut FrameHandle, num: i64) -> i64 { fr.outs(num) }
pub fn frame_set_seek(fr: &mut FrameHandle, sp: i64) { fr.set_seek(sp); }
pub fn frame_set_frameseek(fr: &mut FrameHandle, fe: i64) { fr.set_frameseek(fe); }
pub fn frame_fill_toc(fr: &mut FrameHandle, input: &[u8]) -> bool { fr.fill_toc(input) }
pub fn frame_skip(fr: &mut FrameHandle) { fr.frame_skip(); }
pub fn do_rva<D: FrameDecoder>(fr: &mut FrameHandle, dec: &mut D) { fr.do_rva(dec); }
pub fn mpg123_framedata<'a>(fr: &'a FrameHandle) -> Result<FrameData<'a>, i32> { fr.framedata() }
/// REALIZATION W3-B056: реальный порт `frame_output_format` (format.c)
/// под локальный `FrameHandle` (поля `af`/`p`/`stereo`/`err` совпадают с C;
/// отдельный соседний батч W3-B055 держит свой `Mpg123Handle`, поэтому
/// зависимость не тянем — логика та же, типы наши).
/// Возврат: -1 (в `fr.err` — `MPG123_BAD_OUTFORMAT`) — нет подходящего
/// формата; 0 — формат не изменился; 1 — формат изменился (записан в `fr.af`).
pub const MPG123_ENC_SIGNED_16: i32 = 0x40 | 0x80 | 0x10;
pub const MPG123_ENC_UNSIGNED_16: i32 = 0x40 | 0x20;
const FORMAT_RATES: [i32; MPG123_RATES] = [8000, 11025, 12000, 16000, 22050, 24000, 32000, 44100, 48000];
const FORMAT_ENCODINGS: [i32; MPG123_ENCODINGS] = [MPG123_ENC_SIGNED_16, MPG123_ENC_UNSIGNED_16];

fn format_rate2num(rate: i32) -> i32 {
    for i in 0..MPG123_RATES { if FORMAT_RATES[i] == rate { return i as i32; } }
    -1
}
fn format_cap_fit(fr: &FrameHandle, nf: &mut AudioFormat, f0: usize, f2: usize) -> bool {
    // C: c=nf->channels-1 индексирует caps без проверки (UB вне 1..=2);
    // здесь невалидная канальность — просто нет совпадения.
    if !(1..=NUM_CHANNELS as i32).contains(&nf.channels) { return false; }
    let rn = format_rate2num(nf.rate);
    if rn >= 0 {
        for i in f0..f2.min(MPG123_ENCODINGS) {
            if fr.p.audio_caps[(nf.channels - 1) as usize][rn as usize][i] != 0 {
                nf.encoding = FORMAT_ENCODINGS[i];
                return true;
            }
        }
    }
    false
}
fn format_freq_fit(fr: &FrameHandle, nf: &mut AudioFormat, f0: usize, f2: usize) -> bool {
    // frame_freq (parse.c) >> down_sample; сдвиг страхуем от отрицательных/больших.
    let ds = fr.p.down_sample;
    nf.rate = (if (0..63).contains(&ds) { fr.frame_freq() >> ds } else { fr.frame_freq() }) as i32;
    if format_cap_fit(fr, nf, f0, f2) { return true; }
    if fr.p.flags & MPG123_AUTO_RESAMPLE != 0 {
        nf.rate >>= 1;
        if format_cap_fit(fr, nf, f0, f2) { return true; }
        nf.rate >>= 1;
        if format_cap_fit(fr, nf, f0, f2) { return true; }
    }
    false
}
pub fn frame_output_format(fr: &mut FrameHandle) -> i32 {
    let f0: usize = 0;
    let f2: usize = MPG123_ENCODINGS;
    let mut nf = AudioFormat::default();
    nf.channels = fr.stereo;
    if fr.p.flags & MPG123_FORCE_MONO != 0 { nf.channels = 1; }
    if fr.p.flags & MPG123_FORCE_STEREO != 0 { nf.channels = 2; } // force stereo сильнее
    let mut found = format_freq_fit(fr, &mut nf, f0, 2.min(f2));
    if !found { found = format_freq_fit(fr, &mut nf, if f0 <= 2 { 2 } else { f0 }, f2); }
    if !found {
        if nf.channels == 2 && fr.p.flags & MPG123_FORCE_STEREO == 0 { nf.channels = 1; }
        else if nf.channels == 1 && fr.p.flags & MPG123_FORCE_MONO == 0 { nf.channels = 2; }
        found = format_freq_fit(fr, &mut nf, f0, 2.min(f2));
        if !found { found = format_freq_fit(fr, &mut nf, if f0 <= 2 { 2 } else { f0 }, f2); }
    }
    if !found { fr.err = MPG123_BAD_OUTFORMAT; return MPG123_ERR; }
    if nf.rate == fr.af.rate && nf.channels == fr.af.channels && nf.encoding == fr.af.encoding { return 0; }
    fr.af.rate = nf.rate; fr.af.channels = nf.channels; fr.af.encoding = nf.encoding;
    fr.af.encsize = core::mem::size_of::<i16>() as i32; // mpg123_encsize: всегда sizeof(short)
    if fr.af.encsize < 1 { fr.err = MPG123_BAD_OUTFORMAT; return MPG123_ERR; }
    fr.af.dec_enc = if fr.af.encsize > 2 {
        MPG123_ENC_SIGNED_16
    } else if fr.af.encoding == MPG123_ENC_UNSIGNED_16 { MPG123_ENC_SIGNED_16 } else { fr.af.encoding };
    fr.af.dec_encsize = core::mem::size_of::<i16>() as i32;
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    fn approx(a: f64, b: f64) -> bool { (a - b).abs() < 1e-6 } // gain хранится f32, ошибка ~1.6e-8
    #[test]
    fn default_parm_values() {
        let mut p = Parm::default(); frame_default_parm(&mut p);
        assert_eq!(p.outscale, 1.0); assert_ne!(p.flags & MPG123_GAPLESS, 0);
        assert_ne!(p.flags & MPG123_AUTO_RESAMPLE, 0);
        assert_eq!(p.resync_limit, 1024); assert_eq!(p.index_size, INDEX_SIZE);
        assert_eq!(p.preframes, 4); assert_eq!(p.feedpool, 5); assert_eq!(p.feedbuffer, 4096);
        assert_eq!(p.audio_caps[0][0][0], 1);
    }
    #[test]
    fn header_mpeg1_layer3_128k() {
        let mut fr = FrameHandle::new(); let mut cnt = 0;
        // sync+ver3+layer01+crc1(no prot)+bitrate9(128k)+rate0(44100)+stereo
        assert_eq!(decode_header(&mut fr, 0xFFFB_9000, &mut cnt), PARSE_GOOD);
        assert_eq!(fr.lay, 3); assert_eq!(fr.lsf, 0); assert_eq!(fr.mpeg25, 0);
        assert_eq!(fr.bitrate_index, 9); assert_eq!(fr.sampling_frequency, 0);
        assert_eq!(fr.error_protection, 0); assert_eq!(fr.stereo, 2); assert_eq!(fr.mode, MPG_MD_STEREO);
        assert_eq!(fr.spf, 1152); assert_eq!(fr.ssize, 32);
        assert_eq!(fr.framesize, 128 * 144000 / 44100 - 4);
        assert_eq!(fr.frame_bitrate(), 128); assert_eq!(fr.frame_freq(), 44100);
        assert!(!head_check(0xFFFB_F000)); // samplerate 3
        assert!(!head_check(0xFFFB_9000 & !HDR_LAYER)); // layer bits = 0
        assert!(head_check(0xFFFB_9000));
        assert!(head_compatible(0xFFFB_9000, 0xFFFA_B000)); // diff bitrate/padding ok
        assert!(!head_compatible(0xFFFB_9000, 0xFFFB_90C0)); // mono vs stereo
    }
    #[test]
    fn header_lsf_mono_ssize_and_crc() {
        let mut fr = FrameHandle::new(); let mut cnt = 0;
        // ver2 (10: lsf, not 2.5) layer01 crc0(prot) bitrate5 rate1 channel3(mono)
        let h = HDR_SYNC | (2 << 19) | (1 << 17) | (0 << 16) | (5 << 12) | (1 << 10) | (3 << 6);
        assert_eq!(decode_header(&mut fr, h, &mut cnt), PARSE_GOOD);
        assert_eq!(fr.lsf, 1); assert_eq!(fr.sampling_frequency, 1 + 3);
        assert_eq!(fr.error_protection, 1); assert_eq!(fr.stereo, 1);
        assert_eq!(fr.spf, 576); assert_eq!(fr.ssize, 9 + 2);
        assert_eq!(fr.framesize, TABSEL_123_L3[1][5] * 144000 / (24000 << 1) - 4);
    }
    #[test]
    fn gapless_and_seek_math() {
        let mut fr = FrameHandle::new();
        fr.spf = 1152; fr.lay = 3;
        fr.gapless_init(100, 1105, 576);
        assert_eq!(fr.begin_s, 1105 + GAPLESS_DELAY);
        assert_eq!(fr.end_s, 100 * 1152 - 576 + GAPLESS_DELAY);
        fr.gapless_realinit();
        assert_eq!(fr.begin_os, fr.begin_s); assert_eq!(fr.fullend_os, 100 * 1152);
        fr.set_frameseek(0);
        assert_eq!(fr.firstframe, 1); // begin_os/1152 = 1634/1152 = 1
        assert_eq!(fr.firstoff, 1634 - 1152);
        assert_eq!(fr.ignoreframe, 1 - 4); // preframes=4, lay3 >=1 уже
        fr.set_seek(1152 * 3 + 10);
        assert_eq!(fr.firstframe, 3); assert_eq!(fr.firstoff, 10);
        fr.gapless_update(10); // gapless 100*1152 > 10 -> reset
        assert_eq!(fr.gapless_frames, -1); assert_eq!(fr.lastframe, -1);
    }
    #[test]
    fn offset_zero_spf_safe() { let fr = FrameHandle::new(); assert_eq!(fr.offset(100), 0); assert_eq!(fr.expect_outsamples(), 0); }
    #[test]
    fn bitreader_roundtrip() {
        let mut buf = [0b1010_0110u8, 0b1100_0000];
        let mut r = BitReader::new(&mut buf, 0);
        assert_eq!(r.getbits(3), 0b101); assert_eq!(r.get1bit(), 0);
        assert_eq!(r.getbits_fast(4), 0b0110);
        r.backbits(4); assert_eq!(r.get1bit(), 0); assert_eq!(r.getbits(4), 0b1101); // биты 5..9 после get1bit
        assert_eq!(r.skipbits(2), 0b10); // биты 9..11
    }
    #[test]
    fn side_info_mpeg1_stereo_zero() {
        let mut fr = FrameHandle::new();
        fr.lsf = 0; fr.mpeg25 = 0; fr.framesize = 413; fr.ssize = 32; fr.bitreservoir = 0;
        let mut buf = vec![0u8; 64];
        let mut r = BitReader::new(&mut buf, 0);
        let si = parse_side_info(&mut fr, &mut r, 2, false, 0, SINGLE_STEREO).unwrap();
        assert_eq!(si.main_data_begin, 0);
        assert_eq!(fr.bitreservoir, 413 - 32);
        assert_eq!(si.ch[0].gr[0].region1start, 2); // bandInfo[0].longIdx[1]=4 >>1
        assert_eq!(si.ch[0].gr[0].region2start, 4);
        assert_eq!(si.ch[1].gr[1].scfsi, 0);
        assert_eq!(si.ch[0].gr[1].pow2gain_idx, 256);
    }
    #[test]
    fn side_info_reservoir_patch_lsf() {
        let mut fr = FrameHandle::new();
        fr.lsf = 1; fr.bitreservoir = 10; fr.framesize = 100; fr.ssize = 9;
        let mut buf = vec![0u8; 32]; buf[0] = 200;
        let mut r = BitReader::new(&mut buf, 0);
        let si = parse_side_info(&mut fr, &mut r, 1, false, 4, SINGLE_STEREO).unwrap();
        assert_eq!(si.main_data_begin, 10);
        assert_eq!(buf[0], 10);
        assert_eq!(fr.bitreservoir, 10 + 100 - 9);
    }
    #[test]
    fn side_info_window_switch_region() {
        // MPEG2/mpeg25, block_type=2, mixed=0 -> r0c=5 в ветке mpeg25
        let mut fr = FrameHandle::new();
        fr.lsf = 1; fr.mpeg25 = 1; fr.framesize = 200; fr.ssize = 17; fr.bitreservoir = 255;
        let mut buf = vec![0u8; 64];
        // main(8)=0, private mono? stereo=2 -> tab[3]=2 bits. Затем gr0/ch0:
        // part12,big9,pow8,sfc9 =38 бит; window1; block2; mixed0; ts0,0; gains 0,0,0
        let mut bits: Vec<u32> = Vec::new();
        for _ in 0..8 { bits.push(0); }
        for _ in 0..2 { bits.push(0); }
        for _ in 0..38 { bits.push(0); }
        bits.push(1); bits.extend([1, 0]); bits.push(0);
        for _ in 0..10 { bits.push(0); }
        for _ in 0..9 { bits.push(0); }
        // preflag нет (lsf), scalefac, count1
        bits.push(0); bits.push(0);
        for (i, b) in bits.iter().enumerate() { if *b != 0 { buf[i / 8] |= 0x80u8 >> (i % 8); } }
        let mut r = BitReader::new(&mut buf, 0);
        let si = parse_side_info(&mut fr, &mut r, 2, false, 3, SINGLE_STEREO).unwrap();
        let g = si.ch[0].gr[0];
        assert_eq!(g.block_type, 2); assert_eq!(g.mixed_block_flag, 0);
        assert_eq!(g.region1start, (BAND_INFO_LONG_IDX[3][6] >> 1) as u32); // r0c=5 -> [6]
        assert_eq!(g.region2start, (BAND_INFO_LONG_IDX[3][22] >> 1) as u32);
    }
    #[test]
    fn rva_scale() {
        let mut fr = FrameHandle::new();
        fr.p.rva = 1; fr.rva_level[0] = 0; fr.rva_gain[0] = 6.020599913; // ~+6.02dB => x2
        fr.rva_peak[0] = 0.0; fr.lastscale = 1.0;
        fr.do_rva_simple();
        assert!(approx(fr.lastscale, 2.0));
    }
    #[test]
    fn index_find_and_fuzzy() {
        let mut fr = FrameHandle::new();
        assert_eq!(fr.index.resize(10), 0);
        fr.index.data = vec![0, 100, 200]; fr.index.fill = 3; fr.index.step = 10; fr.index.next = 30;
        let (pos, get) = fr.index_find(25);
        assert_eq!(get, 20); assert_eq!(pos, 200);
        assert_ne!(fr.state_flags & FRAME_ACCURATE, 0);
        let mut fr2 = FrameHandle::new();
        fr2.mean_framesize = 417.0; fr2.audio_start = 1000;
        let (pos, get) = fr2.index_find(10); // нет FUZZY без индекса -> start
        assert_eq!((pos, get), (0, 0));
        fr2.p.flags |= MPG123_FUZZY;
        let (pos, get) = fr2.index_find(10);
        assert_eq!(get, 10); assert_eq!(pos, 1000 + 4170);
    }
    #[test]
    fn buffers_and_framedata() {
        let mut fr = FrameHandle::new();
        assert_eq!(fr.buffers(), 0);
        assert_eq!(fr.rawbuffss, 4352 + 15);
        assert_eq!(fr.layerscratch.len(), 2 * SBLIMIT * SSLIMIT * 2);
        assert_eq!((fr.rawbuffs.as_ptr() as usize + fr.short_buffs_off[0][0]) % 16, 0);
        fr.framesize = 4; fr.to_decode = true; fr.oldhead = 0xFFFB_9000;
        fr.bsbuf_mut()[..4].copy_from_slice(&[1, 2, 3, 4]);
        let d = fr.framedata().unwrap();
        assert_eq!(d.header, 0xFFFB_9000); assert_eq!(d.body, &[1, 2, 3, 4]); assert_eq!(d.body_bytes, 4);
        fr.to_decode = false; assert_eq!(fr.framedata().err(), Some(MPG123_ERR));
        assert!(fr.fill_toc(&[7u8; 100])); assert!(fr.xing_toc.is_some());
        assert!(!fr.fill_toc(&[7u8; 10]));
    }
    #[test]
    fn decode_top_level_stub_layer3_todos() {
        // StubFrameDecoder: нейтральные Err-швы дефолтов; проверяем диспетчер.
        let mut fr = FrameHandle::new(); fr.lay = 9;
        let mut dec = StubFrameDecoder;
        assert_eq!(decode_frame(&mut fr, &mut dec), MPG123_ERR);
    }
    #[test]
    fn stub_decoder_seams_are_err_not_panic() {
        let mut fr = FrameHandle::new();
        let mut dec = StubFrameDecoder;
        for lay in 1..=3 {
            fr.lay = lay;
            assert_eq!(dec.do_layer(&mut fr), MPG123_ERR);
        }
        assert_eq!(dec.do_layer1(&mut fr), MPG123_ERR);
        assert_eq!(dec.do_layer2(&mut fr), MPG123_ERR);
        assert_eq!(dec.do_layer3(&mut fr), MPG123_ERR);
        assert_eq!(dec.synth(&mut fr), MPG123_ERR);
        dec.make_decode_tables(&mut fr); // no-op дефолт, не паника
    }
    #[test]
    fn frame_output_format_real_port() {
        let mut fr = FrameHandle::new(); let mut cnt = 0;
        assert_eq!(decode_header(&mut fr, 0xFFFB_9000, &mut cnt), PARSE_GOOD);
        assert_eq!(fr.stereo, 2);
        assert_eq!(frame_output_format(&mut fr), 1); // формат изменился
        assert_eq!(fr.af.rate, 44100); assert_eq!(fr.af.channels, 2);
        assert_eq!(fr.af.encoding, MPG123_ENC_SIGNED_16);
        assert_eq!(fr.af.encsize, 2); assert_eq!(fr.af.dec_enc, MPG123_ENC_SIGNED_16);
        assert_eq!(fr.af.dec_encsize, 2);
        assert_eq!(frame_output_format(&mut fr), 0); // тот же формат
        fr.p.flags |= MPG123_FORCE_MONO;
        assert_eq!(frame_output_format(&mut fr), 1);
        assert_eq!(fr.af.channels, 1);
    }
    #[test]
    fn frame_output_format_no_caps_err() {
        let mut fr = FrameHandle::new(); let mut cnt = 0;
        assert_eq!(decode_header(&mut fr, 0xFFFB_9000, &mut cnt), PARSE_GOOD);
        fr.p.audio_caps = [[[0; MPG123_ENCODINGS]; MPG123_RATES + 1]; NUM_CHANNELS];
        assert_eq!(frame_output_format(&mut fr), MPG123_ERR);
        assert_eq!(fr.err, MPG123_BAD_OUTFORMAT);
    }
}
