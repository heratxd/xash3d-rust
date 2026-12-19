//! Порт `xash3d/engine/common/soundlib/libmpg/layer3.c` (1566 строк) —
//! компактный mpg123, декодер MPEG Layer III.
//!
//! Реально перенесено (логика как в C, bit-exact где целочисленно):
//! - [`init_layer3`] / [`init_layer3_stuff`] — все глобальные таблицы
//!   C-файла (ispow, aa_ca/aa_cs, win/win1, tan/pow для intensity-stereo,
//!   mapbuf0/1/2 в виде `Layer3Tables.map`, n_slen2/i_slen2), заполняются
//!   теми же циклами и теми же f64-выражениями (`DOUBLE_TO_REAL*` в этой
//!   сборке = просто `(float)x`, см. `mpg123.h:86-90`);
//! - [`iii_get_side_info`] — MPEG1/MPEG2 side-info, включая silence-frame
//!   хак с перезаписью начала `bsbuf` и лимит bitreservoir 511/255;
//! - [`iii_get_scale_factors_1`] / [`iii_get_scale_factors_2`] — EOS/MPEG2
//!   slen-таблицы и запись scalefactor'ов;
//! - [`iii_dequantize_sample`] — главный цикл: Huffman-декодирование по
//!   `newhuff`-таблицам (negative-entry tree walk по старшему биту маски),
//!   linbits-расширение (`x==15`), requantize `±ispow[x]*v`, count1-quadruples,
//!   короткий/длинный/mixed пути, `maxband/maxb`;
//! - [`iii_i_stereo`], [`iii_antialias`], [`iii_hybrid`], [`do_layer3`] —
//!   как в C, с теми же индексными арифметиками (вкл. CVE-2006-1655 гарды
//!   `sfb > 21` и хак `xrpnt < &xr[SBLIMIT][0]+5` → `return 2`).
//!
//! Локально портированы зависимости (dedup при интеграции, помечены в коде):
//! - bitreader из `getbits.h` (методы [`Mpg123Handle::getbits`],
//!   `getbits_fast`, `get1bit`, `getbyte`, `backbits`, `skipbits`,
//!   `getbitoffset`, REFRESH_MASK) — макросы C переведены 1-в-1;
//! - [`set_pointer`] из `parse.c:61` (копирование хвоста `bsbufold`).
//!
//! Внешние зависимости (REALIZATION, path-deps на соседние батчи):
//! - [`dct36`] / [`dct12`] (IMDCT, файл `dct36.c`) — тонкие обёртки над
//!   `w3_b052::dct36`/`dct12` (батч W3-B052), сигнатуры этого батча
//!   сохранены; `dct36` из W3-B052 мутирует входной буфер in-place как
//!   в C, поэтому обёртка копирует 18 сэмплов в scratch (в C мутация
//!   `fs_in` видна вызывающему, здесь сигнатура `&[f32]` её не пропускает);
//! - synth — по умолчанию нейтральный шов: колбэк `None` и не установлен
//!   [`Mpg123Handle::synth_handle`] → вклад 0, клиппинга нет. Если
//!   установлен synth_handle (через [`install_synth_b067`], батч W3-B067),
//!   а колбэк `None`, [`do_layer3`] зовёт настоящий полифазный синтез
//!   W3-B067 (`synth_1to1` внутри использует свой порт dct64.c; прямой
//!   зависимости от W3-B053 здесь не нужно — B060 сам dct64 не зовёт).
//!   Колбэк, если задан, всегда в приоритете над synth_handle;
//! - Huffman-таблицы `ht`/`htc` (`huffman.h`) — поля реплики состояния
//!   [`Mpg123Handle::ht`] / [`Mpg123Handle::htc`] типа [`NewHuff`]; по
//!   умолчанию все указывают на [`TAB0`] (linbits=0, таблица `{0}` с x=y=0),
//!   интегратор заполняет настоящими tab1..tab24/tab_c0/tab_c1;
//! - synth-колбэки — поля [`Mpg123Handle::synth_mono`] /
//!   [`Mpg123Handle::synth_stereo`] (`Option<fn>`, приоритетнее
//!   synth_handle); `None` без synth_handle = вклад 0 (в C нулевой
//!   указатель был бы крашем).
//!
//! Реплика состояния [`Mpg123Handle`] (dedup-expanded): только поля,
//! используемые этим файлом, в C-порядке, где возможно. Отклонения
//! указателей: `wordpointer: *mut u8` → `wordpointer: usize` (смещение в
//! `bsbuf: Vec<u8>`); `gr_info.pow2gain/full_gain` — указатели в
//! `gainpow2` → абсолютные индексы `usize`; `hybrid_block[2][2][576]` →
//! плоский `[f32; 2304]` (тот же layout); `layer3.hybrid_in/out` в
//! [`do_layer3`] — локальные буферы (в C лежат в handle), копируются
//! обратно в поля handle после каждого гранула/на раннем выходе.
//! Глобальные таблицы C → [`Layer3Tables`], передаётся параметром
//! `tables` (или [`layer3_tables()`] — синглтон для C-образного
//! [`do_layer3_global`]).
//!
//! C-квirks сохранены намеренно:
//! - в `init_layer3` map0 длинный префикс: `*mp = (*bdf)>>1` читает
//!   *текущий* diff до `i += *bdf++` в update-части цикла — воспроизведено
//!   именно так;
//! - маска Huffman-цикла — `long` (i64 на linux64), `BITSHIFT = (8-1)*8 =
//!   56`; сдвиги — wrapping, как битовые операции C;
//! - в длинном пути `pretab` читается через `*pretab++` только при загрузке
//!   нового band'а (и в count1) — индекс `pre_pos`;
//! - scalefacs в [`do_layer3`] инициализированы нулями и живут между
//!   гранулами (в C — неинициализированный стек, scfsi-пропуски читают
//!   значения предыдущего гранула);
//! - `III_antialias` при `maxb==0` (sblim=-1) в C зацикливается/UB — здесь
//!   тот же `while sb != 0` со сдвигом вниз (валидные потоки maxb>=1);
//! - записи за пределы `xr[576]` в C — UB/переполнение, в Rust — паника
//!   индексирования (кроме явного гарда count1 `>= 576+5 → return 2`).

#![allow(non_camel_case_types, non_snake_case)]

use std::sync::OnceLock;

// ---- константы оригинала (mpg123.h / getbits.h) ----

/// C: `#define SBLIMIT 32` (mpg123.h).
pub const SBLIMIT: usize = 32;
/// C: `#define SSLIMIT 18` (mpg123.h).
pub const SSLIMIT: usize = 18;
/// C: `#define MPG_MD_JOINT_STEREO 1`.
pub const MPG_MD_JOINT_STEREO: i32 = 1;
/// C: `#define SINGLE_STEREO -1`.
pub const SINGLE_STEREO: i32 = -1;
/// C: `#define SINGLE_LEFT 0`.
pub const SINGLE_LEFT: i32 = 0;
/// C: `#define SINGLE_RIGHT 1`.
pub const SINGLE_RIGHT: i32 = 1;
/// C: `#define SINGLE_MIX 3`.
pub const SINGLE_MIX: i32 = 3;
/// C: `BITSHIFT ((sizeof(long) - 1) * 8)` — long = 64 бит на linux64.
pub const BITSHIFT: i32 = 56;
/// C: `float gainpow2[256+118+4]`.
pub const GAINPOW2_LEN: usize = 256 + 118 + 4;
/// C: `float hybrid_block[2][2][SBLIMIT*SSLIMIT]`.
pub const HYBRID_BLOCK_LEN: usize = 2 * 2 * SBLIMIT * SSLIMIT;

// ---- типы (integrator: dedup) ----

/// C: `struct newhuff { uint linbits; const short *table; }` (huffman.h).
/// integrator: dedup — настоящие таблицы tab0..tab24 живут в huffman-порте.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewHuff {
    pub linbits: u32,
    pub table: &'static [i16],
}

impl NewHuff {
    /// Пустая таблица tab0: `{0}` (x=0,y=0, linbits=0).
    pub const TAB0_ENTRY: NewHuff = NewHuff { linbits: 0, table: &[0] };
}

/// C: `static const short tab0[] = { 0 };` (huffman.h) — единственная
/// таблица, включённая в этот батч; остальные заполняет интегратор.
pub static TAB0: &[i16] = &[0];

const DEFAULT_HT: [NewHuff; 32] = [NewHuff::TAB0_ENTRY; 32];
const DEFAULT_HTC: [NewHuff; 2] = [NewHuff::TAB0_ENTRY; 2];

/// C: `typedef int (*func_synth_mono)(float*, mpg123_handle_t*)` (synth.h).
pub type FuncSynthMono = fn(&[f32], &mut Mpg123Handle) -> i32;
/// C: `typedef int (*func_synth_stereo)(float*, float*, mpg123_handle_t*)`.
pub type FuncSynthStereo = fn(&[f32], &[f32], &mut Mpg123Handle) -> i32;

/// C: `typedef struct gr_info_s` (layer3.c:51-73); указатели
/// `pow2gain`/`full_gain` → индексы в `Mpg123Handle.gainpow2`.
#[derive(Debug, Clone, Default)]
pub struct gr_info_t {
    pub scfsi: i32,
    pub part2_3_length: u32,
    pub big_values: u32,
    pub scalefac_compress: u32,
    pub block_type: u32,
    pub mixed_block_flag: u32,
    pub table_select: [u32; 3],
    pub maxband: [i32; 3],
    pub maxbandl: i32,
    pub maxb: u32,
    pub region1start: u32,
    pub region2start: u32,
    pub preflag: u32,
    pub scalefac_scale: u32,
    pub count1table_select: u32,
    pub full_gain: [usize; 3],
    pub pow2gain: usize,
}

/// C: `typedef struct { ... struct { gr_info_t gr[2]; } ch[2]; } III_sideinfo`.
#[derive(Debug, Clone, Default)]
pub struct III_sideinfo {
    pub main_data_begin: u32,
    pub private_bits: u32,
    pub ch: [III_sideinfo_ch; 2],
}

/// Вложенная часть `III_sideinfo` (C анонимная struct в struct).
#[derive(Debug, Clone, Default)]
pub struct III_sideinfo_ch {
    pub gr: [gr_info_t; 2],
}

/// C: `typedef struct { word longIdx[23]; byte longDiff[22];
/// word shortIdx[14]; byte shortDiff[13]; } bandInfoStruct`.
#[derive(Debug, Clone, Copy)]
pub struct bandInfoStruct {
    pub longIdx: [u16; 23],
    pub longDiff: [u8; 22],
    pub shortIdx: [u16; 14],
    pub shortDiff: [u8; 13],
}

/// C: `static const bandInfoStruct bandInfo[9]` (layer3.c:96-152) — значения
/// как в оригинале (bandInfo[5].shortDiff сверена по файлу: 13 значений).
pub const BAND_INFO: [bandInfoStruct; 9] = [
    {
        // MPEG 1.0
        bandInfoStruct {
            longIdx: [0, 4, 8, 12, 16, 20, 24, 30, 36, 44, 52, 62, 74, 90, 110, 134, 162, 196, 238, 288, 342, 418, 576],
            longDiff: [4, 4, 4, 4, 4, 4, 6, 6, 8, 8, 10, 12, 16, 20, 24, 28, 34, 42, 50, 54, 76, 158],
            shortIdx: [0, 12, 24, 36, 48, 66, 90, 120, 156, 198, 252, 318, 408, 576],
            shortDiff: [4, 4, 4, 4, 6, 8, 10, 12, 14, 18, 22, 30, 56],
        }
    },
    {
        bandInfoStruct {
            longIdx: [0, 4, 8, 12, 16, 20, 24, 30, 36, 42, 50, 60, 72, 88, 106, 128, 156, 190, 230, 276, 330, 384, 576],
            longDiff: [4, 4, 4, 4, 4, 4, 6, 6, 6, 8, 10, 12, 16, 18, 22, 28, 34, 40, 46, 54, 54, 192],
            shortIdx: [0, 12, 24, 36, 48, 66, 84, 114, 150, 192, 240, 300, 378, 576],
            shortDiff: [4, 4, 4, 4, 6, 6, 10, 12, 14, 16, 20, 26, 66],
        }
    },
    {
        bandInfoStruct {
            longIdx: [0, 4, 8, 12, 16, 20, 24, 30, 36, 44, 54, 66, 82, 102, 126, 156, 194, 240, 296, 364, 448, 550, 576],
            longDiff: [4, 4, 4, 4, 4, 4, 6, 6, 8, 10, 12, 16, 20, 24, 30, 38, 46, 56, 68, 84, 102, 26],
            shortIdx: [0, 12, 24, 36, 48, 66, 90, 126, 174, 234, 312, 414, 540, 576],
            shortDiff: [4, 4, 4, 4, 6, 8, 12, 16, 20, 26, 34, 42, 12],
        }
    },
    {
        // MPEG 2.0
        bandInfoStruct {
            longIdx: [0, 6, 12, 18, 24, 30, 36, 44, 54, 66, 80, 96, 116, 140, 168, 200, 238, 284, 336, 396, 464, 522, 576],
            longDiff: [6, 6, 6, 6, 6, 6, 8, 10, 12, 14, 16, 20, 24, 28, 32, 38, 46, 52, 60, 68, 58, 54],
            shortIdx: [0, 12, 24, 36, 54, 72, 96, 126, 168, 222, 300, 396, 522, 576],
            shortDiff: [4, 4, 4, 6, 6, 8, 10, 14, 18, 26, 32, 42, 18],
        }
    },
    {
        // twiddling 3 values here (not just 330->332!) fixed bug 1895025.
        bandInfoStruct {
            longIdx: [0, 6, 12, 18, 24, 30, 36, 44, 54, 66, 80, 96, 114, 136, 162, 194, 232, 278, 332, 394, 464, 540, 576],
            longDiff: [6, 6, 6, 6, 6, 6, 8, 10, 12, 14, 16, 18, 22, 26, 32, 38, 46, 54, 62, 70, 76, 36],
            shortIdx: [0, 12, 24, 36, 54, 78, 108, 144, 186, 240, 312, 408, 540, 576],
            shortDiff: [4, 4, 4, 6, 8, 10, 12, 14, 18, 24, 32, 44, 12],
        }
    },
    {
        bandInfoStruct {
            longIdx: [0, 6, 12, 18, 24, 30, 36, 44, 54, 66, 80, 96, 116, 140, 168, 200, 238, 284, 336, 396, 464, 522, 576],
            longDiff: [6, 6, 6, 6, 6, 6, 8, 10, 12, 14, 16, 20, 24, 28, 32, 38, 46, 52, 60, 68, 58, 54],
            shortIdx: [0, 12, 24, 36, 54, 78, 108, 144, 186, 240, 312, 402, 522, 576],
            shortDiff: [4, 4, 4, 6, 8, 10, 12, 14, 18, 24, 30, 40, 18],
        }
    },
    {
        // MPEG 2.5
        bandInfoStruct {
            longIdx: [0, 6, 12, 18, 24, 30, 36, 44, 54, 66, 80, 96, 116, 140, 168, 200, 238, 284, 336, 396, 464, 522, 576],
            longDiff: [6, 6, 6, 6, 6, 6, 8, 10, 12, 14, 16, 20, 24, 28, 32, 38, 46, 52, 60, 68, 58, 54],
            shortIdx: [0, 12, 24, 36, 54, 78, 108, 144, 186, 240, 312, 402, 522, 576],
            shortDiff: [4, 4, 4, 6, 8, 10, 12, 14, 18, 24, 30, 40, 18],
        }
    },
    {
        bandInfoStruct {
            longIdx: [0, 6, 12, 18, 24, 30, 36, 44, 54, 66, 80, 96, 116, 140, 168, 200, 238, 284, 336, 396, 464, 522, 576],
            longDiff: [6, 6, 6, 6, 6, 6, 8, 10, 12, 14, 16, 20, 24, 28, 32, 38, 46, 52, 60, 68, 58, 54],
            shortIdx: [0, 12, 24, 36, 54, 78, 108, 144, 186, 240, 312, 402, 522, 576],
            shortDiff: [4, 4, 4, 6, 8, 10, 12, 14, 18, 24, 30, 40, 18],
        }
    },
    {
        bandInfoStruct {
            longIdx: [0, 12, 24, 36, 48, 60, 72, 88, 108, 132, 160, 192, 232, 280, 336, 400, 476, 566, 568, 570, 572, 574, 576],
            longDiff: [12, 12, 12, 12, 12, 12, 16, 20, 24, 28, 32, 40, 48, 56, 64, 76, 90, 2, 2, 2, 2, 2],
            shortIdx: [0, 24, 48, 72, 108, 156, 216, 288, 372, 480, 486, 492, 498, 576],
            shortDiff: [8, 8, 8, 12, 16, 20, 24, 28, 36, 2, 2, 2, 26],
        }
    },
];

/// C: `static byte pretab_choice[2][22]`.
pub const PRETAB_CHOICE: [[u8; 22]; 2] = [
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 3, 3, 3, 2, 0],
];

// ---- глобальные таблицы layer3.c (C: file-scope statics) ----

/// Все file-scope таблицы layer3.c одним куском. В C заполняются
/// одноразово в `init_layer3()`; здесь — [`init_layer3`] возвращает
/// заполненный экземпляр, [`layer3_tables`] даёт синглтон.
#[derive(Debug, Clone)]
pub struct Layer3Tables {
    /// C: `float COS6_1` (нужна dct12).
    pub COS6_1: f32,
    /// C: `float COS6_2` (нужна dct12).
    pub COS6_2: f32,
    /// C: `float cos9[3]` (нужна dct36).
    pub cos9: [f32; 3],
    /// C: `float cos18[3]` (нужна dct36).
    pub cos18: [f32; 3],
    /// C: `float tfcos12[3]` (нужна dct12).
    pub tfcos12: [f32; 3],
    /// C: `float tfcos36[9]` (нужна dct36).
    pub tfcos36: [f32; 9],
    /// C: `static float ispow[8207]` — `i^(4/3)`, requantize-таблица.
    pub ispow: [f32; 8207],
    /// C: `static float COS9[9]`.
    pub COS9: [f32; 9],
    /// C: `static float aa_ca[8]` (antialias).
    pub aa_ca: [f32; 8],
    /// C: `static float aa_cs[8]` (antialias).
    pub aa_cs: [f32; 8],
    /// C: `static float win[4][36]` (окна IMDCT).
    pub win: [[f32; 36]; 4],
    /// C: `static float win1[4][36]` (знакопеременные окна IMDCT).
    pub win1: [[f32; 36]; 4],
    /// C: `static float tan1_1[16]` (intensity stereo).
    pub tan1_1: [f32; 16],
    /// C: `static float tan2_1[16]`.
    pub tan2_1: [f32; 16],
    /// C: `static float tan1_2[16]`.
    pub tan1_2: [f32; 16],
    /// C: `static float tan2_2[16]`.
    pub tan2_2: [f32; 16],
    /// C: `static float pow1_1[2][16]`.
    pub pow1_1: [[f32; 16]; 2],
    /// C: `static float pow2_1[2][16]`.
    pub pow2_1: [[f32; 16]; 2],
    /// C: `static float pow1_2[2][16]`.
    pub pow1_2: [[f32; 16]; 2],
    /// C: `static float pow2_2[2][16]`.
    pub pow2_2: [[f32; 16]; 2],
    /// C: `mapbuf0/1/2` + `map`/`mapend`: `map[j][k]` — плоский поток
    /// int из mapbuf, длина = mapend-map. Группы по 4 (map0/1) или 2 (map2).
    pub map: [[Vec<i32>; 3]; 9],
    /// C: `static uint n_slen2[512]` (MPEG2 slen, normal).
    pub n_slen2: [u32; 512],
    /// C: `static uint i_slen2[256]` (MPEG2 slen, intensity).
    pub i_slen2: [u32; 256],
}

impl Default for Layer3Tables {
    fn default() -> Self {
        Layer3Tables {
            COS6_1: 0.0,
            COS6_2: 0.0,
            cos9: [0.0; 3],
            cos18: [0.0; 3],
            tfcos12: [0.0; 3],
            tfcos36: [0.0; 9],
            ispow: [0.0; 8207],
            COS9: [0.0; 9],
            aa_ca: [0.0; 8],
            aa_cs: [0.0; 8],
            win: [[0.0; 36]; 4],
            win1: [[0.0; 36]; 4],
            tan1_1: [0.0; 16],
            tan2_1: [0.0; 16],
            tan1_2: [0.0; 16],
            tan2_2: [0.0; 16],
            pow1_1: [[0.0; 16]; 2],
            pow2_1: [[0.0; 16]; 2],
            pow1_2: [[0.0; 16]; 2],
            pow2_2: [[0.0; 16]; 2],
            map: std::array::from_fn(|_| std::array::from_fn(|_| Vec::new())),
            n_slen2: [0; 512],
            i_slen2: [0; 256],
        }
    }
}

/// C: `void init_layer3(void)` — заполняет все таблицы (те же циклы,
/// те же f64-выражения; `DOUBLE_TO_REAL*` = `(float)x` в этой сборке).
pub fn init_layer3() -> Layer3Tables {
    let mut t = Layer3Tables::default();
    const M_PI: f64 = std::f64::consts::PI;
    const M_SQRT2: f64 = 1.41421356237309504880;

    for i in 0..8207usize {
        t.ispow[i] = (i as f64).powf(4.0 / 3.0) as f32;
    }

    {
        const CI: [f64; 8] = [-0.6, -0.535, -0.33, -0.185, -0.095, -0.041, -0.0142, -0.0037];
        for i in 0..8usize {
            let sq = (1.0 + CI[i] * CI[i]).sqrt();
            t.aa_cs[i] = (1.0 / sq) as f32;
            t.aa_ca[i] = (CI[i] / sq) as f32;
        }
    }

    for i in 0..18usize {
        let f = i as f64;
        let v = (0.5 * (M_PI / 72.0 * (2.0 * f + 1.0)).sin() / (M_PI * (2.0 * f + 19.0) / 72.0).cos()) as f32;
        t.win[0][i] = v;
        t.win[1][i] = v;
        let f18 = (i + 18) as f64;
        let v18 = (0.5 * (M_PI / 72.0 * (2.0 * f18 + 1.0)).sin() / (M_PI * (2.0 * f18 + 19.0) / 72.0).cos()) as f32;
        t.win[0][i + 18] = v18;
        t.win[3][i + 18] = v18;
    }

    for i in 0..6usize {
        let f = i as f64;
        let f18 = (i + 18) as f64;
        let f24 = (i + 24) as f64;
        t.win[1][i + 18] = (0.5 / (M_PI * (2.0 * f18 + 19.0) / 72.0).cos()) as f32;
        t.win[3][i + 12] = (0.5 / (M_PI * (2.0 * f18 + 19.0) / 72.0).cos()) as f32;
        t.win[1][i + 24] =
            (0.5 * (M_PI / 24.0 * (2.0 * f + 13.0)).sin() / (M_PI * (2.0 * f24 + 19.0) / 72.0).cos()) as f32;
        t.win[1][i + 30] = 0.0;
        t.win[3][i] = 0.0;
        let f6 = (i + 6) as f64;
        t.win[3][i + 6] =
            (0.5 * (M_PI / 24.0 * (2.0 * f + 1.0)).sin() / (M_PI * (2.0 * f6 + 19.0) / 72.0).cos()) as f32;
    }

    for i in 0..9usize {
        t.COS9[i] = (M_PI / 18.0 * i as f64).cos() as f32;
    }
    for i in 0..9usize {
        t.tfcos36[i] = (0.5 / (M_PI * (i as f64 * 2.0 + 1.0) / 36.0).cos()) as f32;
    }
    for i in 0..3usize {
        t.tfcos12[i] = (0.5 / (M_PI * (i as f64 * 2.0 + 1.0) / 12.0).cos()) as f32;
    }

    t.COS6_1 = (M_PI / 6.0 * 1.0).cos() as f32;
    t.COS6_2 = (M_PI / 6.0 * 2.0).cos() as f32;

    t.cos9[0] = (1.0 * M_PI / 9.0).cos() as f32;
    t.cos9[1] = (5.0 * M_PI / 9.0).cos() as f32;
    t.cos9[2] = (7.0 * M_PI / 9.0).cos() as f32;
    t.cos18[0] = (1.0 * M_PI / 18.0).cos() as f32;
    t.cos18[1] = (11.0 * M_PI / 18.0).cos() as f32;
    t.cos18[2] = (13.0 * M_PI / 18.0).cos() as f32;

    for i in 0..12usize {
        let f = i as f64;
        t.win[2][i] =
            (0.5 * (M_PI / 24.0 * (2.0 * f + 1.0)).sin() / (M_PI * (2.0 * f + 7.0) / 24.0).cos()) as f32;
    }

    for i in 0..16usize {
        let f = i as f64;
        let tt = (f * M_PI / 12.0).tan();
        t.tan1_1[i] = (tt / (1.0 + tt)) as f32;
        t.tan2_1[i] = (1.0 / (1.0 + tt)) as f32;
        t.tan1_2[i] = (M_SQRT2 * tt / (1.0 + tt)) as f32;
        t.tan2_2[i] = (M_SQRT2 / (1.0 + tt)) as f32;

        for j in 0..2usize {
            let base = 2.0f64.powf(-0.25 * (j as f64 + 1.0));
            let (mut p1, mut p2) = (1.0f64, 1.0f64);
            if i > 0 {
                if i & 1 != 0 {
                    p1 = base.powf((f + 1.0) * 0.5);
                } else {
                    p2 = base.powf(f * 0.5);
                }
            }
            t.pow1_1[j][i] = p1 as f32;
            t.pow2_1[j][i] = p2 as f32;
            t.pow1_2[j][i] = (M_SQRT2 * p1) as f32;
            t.pow2_2[j][i] = (M_SQRT2 * p2) as f32;
        }
    }

    for j in 0..4usize {
        const LEN: [usize; 4] = [36, 36, 12, 36];
        let mut i = 0usize;
        while i < LEN[j] {
            t.win1[j][i] = t.win[j][i];
            i += 2;
        }
        let mut i = 1usize;
        while i < LEN[j] {
            t.win1[j][i] = -t.win[j][i];
            i += 2;
        }
    }

    for j in 0..9usize {
        let bi = &BAND_INFO[j];
        // map[j][0] (mixed): long prefix, затем short с cb=3.
        let mut mp: Vec<i32> = Vec::with_capacity(152);
        let mut bdf = 0usize;
        let mut i: i32 = 0;
        for cb in 0..8i32 {
            // C: *mp++ = (*bdf) >> 1; ...; i += *bdf++ (update после тела)
            mp.push((bi.longDiff[bdf] as i32) >> 1);
            mp.push(i);
            mp.push(3);
            mp.push(cb);
            i += bi.longDiff[bdf] as i32;
            bdf += 1;
        }
        let mut bdf = 3usize;
        for cb in 3..13i32 {
            let l = (bi.shortDiff[bdf] as i32) >> 1;
            bdf += 1;
            for lwin in 0..3i32 {
                mp.push(l);
                mp.push(i + lwin);
                mp.push(lwin);
                mp.push(cb);
            }
            i += 6 * l;
        }
        t.map[j][0] = mp;

        // map[j][1] (short): все 13 short bands.
        let mut mp: Vec<i32> = Vec::with_capacity(156);
        let mut bdf = 0usize;
        let mut i: i32 = 0;
        for cb in 0..13i32 {
            let l = (bi.shortDiff[bdf] as i32) >> 1;
            bdf += 1;
            for lwin in 0..3i32 {
                mp.push(l);
                mp.push(i + lwin);
                mp.push(lwin);
                mp.push(cb);
            }
            i += 6 * l;
        }
        t.map[j][1] = mp;

        // map[j][2] (long): пары (diff>>1, cb).
        let mut mp: Vec<i32> = Vec::with_capacity(44);
        let mut bdf = 0usize;
        for cb in 0..22i32 {
            mp.push((bi.longDiff[bdf] as i32) >> 1);
            bdf += 1;
            mp.push(cb);
        }
        t.map[j][2] = mp;
    }

    for i in 0..5i32 {
        for j in 0..6i32 {
            for k in 0..6i32 {
                let n = (k + j * 6 + i * 36) as usize;
                t.i_slen2[n] = (i | (j << 3) | (k << 6) | (3 << 12)) as u32;
            }
        }
    }
    for i in 0..4i32 {
        for j in 0..4i32 {
            for k in 0..4i32 {
                let n = (k + j * 4 + i * 16) as usize;
                t.i_slen2[n + 180] = (i | (j << 3) | (k << 6) | (4 << 12)) as u32;
            }
        }
    }
    for i in 0..4i32 {
        for j in 0..3i32 {
            let n = (j + i * 3) as usize;
            t.i_slen2[n + 244] = (i | (j << 3) | (5 << 12)) as u32;
            t.n_slen2[n + 500] = (i | (j << 3) | (2 << 12) | (1 << 15)) as u32;
        }
    }
    for i in 0..5i32 {
        for j in 0..5i32 {
            for k in 0..4i32 {
                for l in 0..4i32 {
                    let n = (l + k * 4 + j * 16 + i * 80) as usize;
                    t.n_slen2[n] = (i | (j << 3) | (k << 6) | (l << 9) | (0 << 12)) as u32;
                }
            }
        }
    }
    for i in 0..5i32 {
        for j in 0..5i32 {
            for k in 0..4i32 {
                let n = (k + j * 4 + i * 20) as usize;
                t.n_slen2[n + 400] = (i | (j << 3) | (k << 6) | (1 << 12)) as u32;
            }
        }
    }

    t
}

static LAYER3_TABLES: OnceLock<Layer3Tables> = OnceLock::new();

/// Синглтон таблиц (C: file-scope statics после `init_layer3()`).
pub fn layer3_tables() -> &'static Layer3Tables {
    LAYER3_TABLES.get_or_init(init_layer3)
}

/// C: `void init_layer3_stuff(mpg123_handle_t *fr)` — gainpow2 + limits.
pub fn init_layer3_stuff(fr: &mut Mpg123Handle) {
    for i in -256i32..(118 + 4) {
        fr.gainpow2[(i + 256) as usize] = 2.0f64.powf(-0.25 * (i + 210) as f64) as f32;
    }
    for j in 0..9usize {
        for i in 0..23usize {
            let mut v = (BAND_INFO[j].longIdx[i] as i32 - 1 + 8) / 18 + 1;
            if v > fr.down_sample_sblimit {
                v = fr.down_sample_sblimit;
            }
            fr.longLimit[j][i] = v;
        }
        for i in 0..14usize {
            let mut v = (BAND_INFO[j].shortIdx[i] as i32 - 1) / 18 + 1;
            if v > fr.down_sample_sblimit {
                v = fr.down_sample_sblimit;
            }
            fr.shortLimit[j][i] = v;
        }
    }
}

// ---- реплика состояния mpg123 (dedup-expanded) ----

/// C: `struct mpg123_handle_s` — только поля, используемые layer3.c
/// (и напрямую связанные getbits/set_pointer), в C-порядке.
pub struct Mpg123Handle {
    /// C: `float hybrid_block[2][2][SBLIMIT*SSLIMIT]` — плоский layout
    /// `[b][ch][576]` (смещение `(b*2+ch)*576`).
    pub hybrid_block: [f32; HYBRID_BLOCK_LEN],
    /// C: `int hybrid_blc[2]`.
    pub hybrid_blc: [i32; 2],
    /// C: `int longLimit[9][23]`.
    pub longLimit: [[i32; 23]; 9],
    /// C: `int shortLimit[9][14]`.
    pub shortLimit: [[i32; 14]; 9],
    /// C: `float gainpow2[256+118+4]`.
    pub gainpow2: [f32; GAINPOW2_LEN],
    /// C: `func_synth_mono synth_mono`.
    pub synth_mono: Option<FuncSynthMono>,
    /// C: `func_synth_stereo synth_stereo`.
    pub synth_stereo: Option<FuncSynthStereo>,
    /// REALIZATION (аддитивно): состояние полифазного синтеза W3-B067
    /// (`SynthHandle`: float_buffs/decwin/bo/выходной PCM-буфер).
    /// `None` по умолчанию — тогда [`do_layer3`] при отсутствующем
    /// колбэке даёт нейтральный вклад 0 (как раньше); устанавливается
    /// через [`install_synth_b067`]. Тип B067 не совпадает с
    /// [`FuncSynthMono`]/[`FuncSynthStereo`] (там `&mut SynthHandle`
    /// вместо `&mut Mpg123Handle`), поэтому прямая подстановка в поля
    /// колбэков невозможна — диспетчер в `do_layer3` зовёт B067-функции
    /// из этого поля, когда колбэк `None`.
    pub synth_handle: Option<Box<w3_b067::SynthHandle>>,
    /// C: `int stereo` (1=mono, 2=stereo).
    pub stereo: i32,
    /// C: `int single` (SINGLE_*).
    pub single: i32,
    /// C: `int down_sample_sblimit`.
    pub down_sample_sblimit: i32,
    /// C: `int lsf` (0=MPEG1, иначе MPEG2/2.5; bool и индекс массива).
    pub lsf: i32,
    /// C: `int mpeg25`.
    pub mpeg25: i32,
    /// C: `int mode` (MPG_MD_*).
    pub mode: i32,
    /// C: `int mode_ext`.
    pub mode_ext: i32,
    /// C: `int sampling_frequency` (индекс 0..8 в BAND_INFO/freqs).
    pub sampling_frequency: i32,
    /// C: `int framesize`.
    pub framesize: i32,
    /// C: `int error_protection`.
    pub error_protection: i32,
    /// C: `int bitindex`.
    pub bitindex: i32,
    /// C: `byte *wordpointer` → смещение в `bsbuf` (dedup-expanded).
    pub wordpointer: usize,
    /// C: `ulong ultmp`.
    pub ultmp: u64,
    /// C: `byte uctmp`.
    pub uctmp: u8,
    /// C: `int ssize`.
    pub ssize: i32,
    /// C: `uint bitreservoir`.
    pub bitreservoir: u32,
    /// C: `byte *bsbuf` (буфер текущего кадра; wordpointer указывает сюда).
    pub bsbuf: Vec<u8>,
    /// C: `byte *bsbufold` (предыдущий кадр, для set_pointer).
    pub bsbufold: Vec<u8>,
    /// C: `int fsizeold`.
    pub fsizeold: i32,
    /// C: `layer3.hybrid_in[2][SBLIMIT][SSLIMIT]` ([ch][sb][ss] плоский).
    pub layer3_hybrid_in: [[f32; SBLIMIT * SSLIMIT]; 2],
    /// C: `layer3.hybrid_out[2][SSLIMIT][SBLIMIT]` ([ch][ss][sb]).
    pub layer3_hybrid_out: [[[f32; SBLIMIT]; SSLIMIT]; 2],
    /// dedup-expanded: C-глобалка `ht[32]` из huffman.h.
    pub ht: [NewHuff; 32],
    /// dedup-expanded: C-глобалка `htc[2]` из huffman.h.
    pub htc: [NewHuff; 2],
}

impl Default for Mpg123Handle {
    fn default() -> Self {
        Mpg123Handle {
            hybrid_block: [0.0; HYBRID_BLOCK_LEN],
            hybrid_blc: [0; 2],
            longLimit: [[0; 23]; 9],
            shortLimit: [[0; 14]; 9],
            gainpow2: [0.0; GAINPOW2_LEN],
            synth_mono: None,
            synth_stereo: None,
            synth_handle: None,
            stereo: 0,
            single: SINGLE_STEREO,
            down_sample_sblimit: 0,
            lsf: 0,
            mpeg25: 0,
            mode: 0,
            mode_ext: 0,
            sampling_frequency: 0,
            framesize: 0,
            error_protection: 0,
            bitindex: 0,
            wordpointer: 0,
            ultmp: 0,
            uctmp: 0,
            ssize: 0,
            bitreservoir: 0,
            bsbuf: Vec::new(),
            bsbufold: Vec::new(),
            fsizeold: 0,
            layer3_hybrid_in: [[0.0; SBLIMIT * SSLIMIT]; 2],
            layer3_hybrid_out: [[[0.0; SBLIMIT]; SSLIMIT]; 2],
            ht: DEFAULT_HT,
            htc: DEFAULT_HTC,
        }
    }
}

// ---- bitreader (getbits.h, dedup-expanded; макросы C 1-в-1) ----

impl Mpg123Handle {
    /// C: `getbyte(fr)` — `*fr->wordpointer++`.
    pub fn getbyte(&mut self) -> u8 {
        let b = self.bsbuf[self.wordpointer];
        self.wordpointer += 1;
        b
    }

    /// C: `getbitoffset(fr)` — `((-fr->bitindex) & 0x7)`.
    pub fn getbitoffset(&self) -> i32 {
        (-self.bitindex) & 0x7
    }

    /// C: `backbits(fr, nob)`.
    pub fn backbits(&mut self, nob: i32) {
        self.bitindex -= nob;
        self.wordpointer = (self.wordpointer as i64 + (self.bitindex >> 3) as i64) as usize;
        self.bitindex &= 0x7;
    }

    /// C: `skipbits(fr, nob)` — возвращает `fr->ultmp` (в C значение
    /// макроса обычно отбрасывается).
    pub fn skipbits(&mut self, nob: i32) -> u32 {
        let mut v: u64 = self.bsbuf[self.wordpointer] as u64;
        v <<= 8;
        v |= self.bsbuf[self.wordpointer + 1] as u64;
        v <<= 8;
        v |= self.bsbuf[self.wordpointer + 2] as u64;
        v <<= self.bitindex;
        v &= 0xffffff;
        self.bitindex += nob;
        self.ultmp = v >> (24 - nob);
        self.wordpointer += (self.bitindex >> 3) as usize;
        self.bitindex &= 7;
        self.ultmp as u32
    }

    /// C: `getbits_fast(fr, nob)` (макрос, nob может быть 0).
    pub fn getbits_fast(&mut self, nob: i32) -> u32 {
        self.ultmp = ((self.bsbuf[self.wordpointer] << self.bitindex) as u8) as u64;
        self.ultmp |= ((self.bsbuf[self.wordpointer + 1] as u64) << self.bitindex) >> 8;
        self.ultmp <<= nob;
        self.ultmp >>= 8;
        self.bitindex += nob;
        self.wordpointer += (self.bitindex >> 3) as usize;
        self.bitindex &= 7;
        self.ultmp as u32
    }

    /// C: `get1bit(fr)`.
    pub fn get1bit(&mut self) -> u32 {
        self.uctmp = ((self.bsbuf[self.wordpointer] << 0) << self.bitindex) as u8;
        // C: uctmp = *wordpointer << bitindex (byte truncation при присваивании)
        self.uctmp = (self.bsbuf[self.wordpointer] << self.bitindex) as u8;
        self.bitindex += 1;
        self.wordpointer += (self.bitindex >> 3) as usize;
        self.bitindex &= 7;
        (self.uctmp >> 7) as u32
    }

    /// C: `getbits(fr, number_of_bits)` (getbits.h, 24-бит окно).
    pub fn getbits(&mut self, number_of_bits: i32) -> u32 {
        let mut rval: u64 = self.bsbuf[self.wordpointer] as u64;
        rval <<= 8;
        rval |= self.bsbuf[self.wordpointer + 1] as u64;
        rval <<= 8;
        rval |= self.bsbuf[self.wordpointer + 2] as u64;
        rval <<= self.bitindex;
        rval &= 0xffffff;
        self.bitindex += number_of_bits;
        rval >>= 24 - number_of_bits;
        self.wordpointer += (self.bitindex >> 3) as usize;
        self.bitindex &= 7;
        rval as u32
    }
}

/// C: `set_pointer(fr, backstep)` (parse.c:61; dedup-expanded).
/// `wordpointer = bsbuf + ssize - backstep`, копирует хвост bsbufold.
pub fn set_pointer(fr: &mut Mpg123Handle, backstep: i64) {
    fr.wordpointer = (fr.ssize as i64 - backstep) as usize;
    if backstep > 0 {
        let src = (fr.fsizeold as i64 - backstep) as usize;
        let dst = fr.wordpointer;
        for k in 0..backstep as usize {
            fr.bsbuf[dst + k] = fr.bsbufold[src + k];
        }
    }
    fr.bitindex = 0;
}

// ---- III_get_side_info ----

/// C: `III_get_side_info` (static в layer3.c). Возвращает 1 при
/// window_switch && block_type==0 (в C — ранний `return 1`).
pub fn iii_get_side_info(
    fr: &mut Mpg123Handle,
    si: &mut III_sideinfo,
    stereo: i32,
    ms_stereo: i32,
    sfreq: i32,
    single: i32,
) -> i32 {
    let powdiff: i32 = if single == SINGLE_MIX { 4 } else { 0 };
    const TABS: [[i32; 5]; 2] = [[2, 9, 5, 3, 4], [1, 8, 1, 2, 9]];
    let tab = TABS[fr.lsf as usize];

    si.main_data_begin = fr.getbits(tab[1]);

    if si.main_data_begin > fr.bitreservoir {
        // overwrite main_data_begin for the floatly available bit reservoir
        fr.backbits(tab[1]);

        if fr.lsf == 0 {
            fr.bsbuf[fr.wordpointer] = (fr.bitreservoir >> 1) as u8;
            fr.bsbuf[fr.wordpointer + 1] = (((fr.bitreservoir & 1) << 7) as u8);
        } else {
            fr.bsbuf[fr.wordpointer] = fr.bitreservoir as u8;
        }

        // zero "side-info" data for a silence-frame (без касания audio data)
        let wp = fr.wordpointer;
        let n = (fr.ssize - 2).max(0) as usize;
        for i in 0..n {
            if wp + 2 + i < fr.bsbuf.len() {
                fr.bsbuf[wp + 2 + i] = 0;
            }
        }

        // reread the new bit reservoir offset
        si.main_data_begin = fr.getbits(tab[1]);
    }

    // keep track of the available data bytes for the bit reservoir.
    let br: i64 = fr.bitreservoir as i64 + fr.framesize as i64 - fr.ssize as i64
        - if fr.error_protection != 0 { 2 } else { 0 };
    fr.bitreservoir = br as u32; // C: присваивание в uint (wrap)
    // limit the reservoir to the max for MPEG 1.0 or 2.x.
    if fr.bitreservoir > (if fr.lsf == 0 { 511 } else { 255 }) {
        fr.bitreservoir = if fr.lsf == 0 { 511 } else { 255 };
    }

    if stereo == 1 {
        si.private_bits = fr.getbits_fast(tab[2]);
    } else {
        si.private_bits = fr.getbits_fast(tab[3]);
    }

    if fr.lsf == 0 {
        for ch in 0..stereo {
            si.ch[ch as usize].gr[0].scfsi = -1;
            si.ch[ch as usize].gr[1].scfsi = fr.getbits_fast(4) as i32;
        }
    }

    for gr in 0..tab[0] {
        for ch in 0..stereo {
            let gr_info = &mut si.ch[ch as usize].gr[gr as usize];

            gr_info.part2_3_length = fr.getbits(12);
            gr_info.big_values = fr.getbits(9);
            if gr_info.big_values > 288 {
                gr_info.big_values = 288;
            }

            let global_gain = fr.getbits_fast(8) as i32;
            gr_info.pow2gain = (256 - global_gain + powdiff) as usize;
            if ms_stereo != 0 {
                gr_info.pow2gain += 2;
            }

            gr_info.scalefac_compress = fr.getbits(tab[4]);

            if fr.get1bit() != 0 {
                // window switch flag
                gr_info.block_type = fr.getbits_fast(2);
                gr_info.mixed_block_flag = fr.get1bit();
                gr_info.table_select[0] = fr.getbits_fast(5);
                gr_info.table_select[1] = fr.getbits_fast(5);
                // table_select[2] not needed, set to satisfy verification tools
                gr_info.table_select[2] = 0;

                for i in 0..3usize {
                    let sub = (fr.getbits_fast(3) << 3) as usize;
                    gr_info.full_gain[i] = gr_info.pow2gain + sub;
                }

                if gr_info.block_type == 0 {
                    return 1;
                }

                // region_count/start parameters are implicit in this case.
                if ((fr.lsf == 0 || gr_info.block_type == 2) && fr.mpeg25 == 0) {
                    gr_info.region1start = 36 >> 1;
                    gr_info.region2start = 576 >> 1;
                } else if fr.mpeg25 != 0 {
                    let r0c: i32 = if gr_info.block_type == 2 && gr_info.mixed_block_flag == 0 {
                        5
                    } else {
                        7
                    };
                    // r0c + 1 + r1c + 1 == 22, always.
                    let r1c: i32 = 20 - r0c;
                    gr_info.region1start =
                        (BAND_INFO[sfreq as usize].longIdx[(r0c + 1) as usize] as u32) >> 1;
                    gr_info.region2start =
                        (BAND_INFO[sfreq as usize].longIdx[(r0c + 1 + r1c + 1) as usize] as u32) >> 1;
                } else {
                    gr_info.region1start = 54 >> 1;
                    gr_info.region2start = 576 >> 1;
                }
            } else {
                let (r0c, r1c): (i32, i32);
                for i in 0..3usize {
                    gr_info.table_select[i] = fr.getbits_fast(5);
                }
                r0c = fr.getbits_fast(4) as i32; // 0 .. 15
                r1c = fr.getbits_fast(3) as i32; // 0 .. 7
                gr_info.region1start =
                    (BAND_INFO[sfreq as usize].longIdx[(r0c + 1) as usize] as u32) >> 1;
                // max( r0c + r1c + 2 ) = 15 + 7 + 2 = 24
                if r0c + 1 + r1c + 1 > 22 {
                    gr_info.region2start = 576 >> 1;
                } else {
                    gr_info.region2start =
                        (BAND_INFO[sfreq as usize].longIdx[(r0c + 1 + r1c + 1) as usize] as u32) >> 1;
                }
                gr_info.block_type = 0;
                gr_info.mixed_block_flag = 0;
            }

            if fr.lsf == 0 {
                gr_info.preflag = fr.get1bit();
            }
            gr_info.scalefac_scale = fr.get1bit();
            gr_info.count1table_select = fr.get1bit();
        }
    }

    0
}

// ---- scalefactors ----

/// C: `III_get_scale_factors_1` (MPEG1). Возвращает numbits.
pub fn iii_get_scale_factors_1(fr: &mut Mpg123Handle, scf: &mut [i32], gr_info: &gr_info_t) -> i32 {
    const SLEN: [[i32; 16]; 2] = [
        [0, 0, 0, 0, 3, 1, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4],
        [0, 1, 2, 3, 0, 1, 2, 3, 1, 2, 3, 1, 2, 3, 2, 3],
    ];
    let num0 = SLEN[0][gr_info.scalefac_compress as usize];
    let num1 = SLEN[1][gr_info.scalefac_compress as usize];
    let mut numbits: i32;
    let mut pos = 0usize;

    if gr_info.block_type == 2 {
        let mut i = 18i32;
        numbits = (num0 + num1) * 18;

        if gr_info.mixed_block_flag != 0 {
            for _ in 0..8 {
                scf[pos] = fr.getbits_fast(num0) as i32;
                pos += 1;
            }
            i = 9;
            numbits -= num0; // num0 * 17 + num1 * 18
        }

        for _ in 0..i {
            scf[pos] = fr.getbits_fast(num0) as i32;
            pos += 1;
        }
        for _ in 0..18 {
            scf[pos] = fr.getbits_fast(num1) as i32;
            pos += 1;
        }

        // short[13][0..2] = 0
        scf[pos] = 0;
        pos += 1;
        scf[pos] = 0;
        pos += 1;
        scf[pos] = 0;
    } else {
        let scfsi = gr_info.scfsi;
        if scfsi < 0 {
            // scfsi < 0 => granule == 0
            for _ in 0..11 {
                scf[pos] = fr.getbits_fast(num0) as i32;
                pos += 1;
            }
            for _ in 0..10 {
                scf[pos] = fr.getbits_fast(num1) as i32;
                pos += 1;
            }
            numbits = (num0 + num1) * 10 + num0;
            scf[pos] = 0;
        } else {
            numbits = 0;
            if scfsi & 0x8 == 0 {
                for _ in 0..6 {
                    scf[pos] = fr.getbits_fast(num0) as i32;
                    pos += 1;
                }
                numbits += num0 * 6;
            } else {
                pos += 6;
            }
            if scfsi & 0x4 == 0 {
                for _ in 0..5 {
                    scf[pos] = fr.getbits_fast(num0) as i32;
                    pos += 1;
                }
                numbits += num0 * 5;
            } else {
                pos += 5;
            }
            if scfsi & 0x2 == 0 {
                for _ in 0..5 {
                    scf[pos] = fr.getbits_fast(num1) as i32;
                    pos += 1;
                }
                numbits += num1 * 5;
            } else {
                pos += 5;
            }
            if scfsi & 0x1 == 0 {
                for _ in 0..5 {
                    scf[pos] = fr.getbits_fast(num1) as i32;
                    pos += 1;
                }
                numbits += num1 * 5;
            } else {
                pos += 5;
            }
            // no l[21] in original sources
            scf[pos] = 0;
        }
    }

    numbits
}

/// C: `III_get_scale_factors_2` (MPEG2/2.5). Возвращает numbits.
pub fn iii_get_scale_factors_2(
    fr: &mut Mpg123Handle,
    scf: &mut [i32],
    gr_info: &mut gr_info_t,
    i_stereo: i32,
    tables: &Layer3Tables,
) -> i32 {
    const STAB: [[[u8; 4]; 6]; 3] = [
        [
            [6, 5, 5, 5],
            [6, 5, 7, 3],
            [11, 10, 0, 0],
            [7, 7, 7, 0],
            [6, 6, 6, 3],
            [8, 8, 5, 0],
        ],
        [
            [9, 9, 9, 9],
            [9, 9, 12, 6],
            [18, 18, 0, 0],
            [12, 12, 12, 0],
            [12, 9, 9, 6],
            [15, 12, 9, 0],
        ],
        [
            [6, 9, 9, 9],
            [6, 9, 12, 6],
            [15, 18, 0, 0],
            [6, 15, 12, 0],
            [6, 12, 9, 6],
            [6, 18, 9, 0],
        ],
    ];

    let mut numbits = 0i32;
    let mut pos = 0usize;

    // i_stereo AND second channel -> do_layer3() checks this
    let mut slen: u32 = if i_stereo != 0 {
        tables.i_slen2[(gr_info.scalefac_compress >> 1) as usize]
    } else {
        tables.n_slen2[gr_info.scalefac_compress as usize]
    };

    gr_info.preflag = (slen >> 15) & 0x1;
    let mut n: i32 = 0;

    if gr_info.block_type == 2 {
        if gr_info.mixed_block_flag != 0 {
            n += 1;
        }
        n += 1;
    }

    let pnt = &STAB[n as usize][((slen >> 12) & 0x7) as usize];

    for i in 0..4usize {
        let num = (slen & 0x7) as i32;
        slen >>= 3;
        if num != 0 {
            for _ in 0..pnt[i] {
                scf[pos] = fr.getbits_fast(num) as i32;
                pos += 1;
            }
            numbits += pnt[i] as i32 * num;
        } else {
            for _ in 0..pnt[i] {
                scf[pos] = 0;
                pos += 1;
            }
        }
    }

    n = (n << 1) + 1;
    for _ in 0..n {
        scf[pos] = 0;
        pos += 1;
    }

    numbits
}

// ---- III_dequantize_sample ----

macro_rules! refresh_mask {
    ($fr:expr, $mask:expr, $num:expr, $rem:expr) => {{
        while $num < BITSHIFT {
            let b = $fr.getbyte();
            $mask |= ((b as u64) << ((BITSHIFT - $num) as u32)) as i64;
            $num += 8;
            $rem -= 8;
        }
    }};
}

/// C: `III_dequantize_sample`. Huffman tree-walk и requantize — реальные;
/// таблицы берутся из `fr.ht`/`fr.htc` (значения заполняет интегратор из
/// huffman.h). Возвращает 0/1/2 как в C. `xr` — плоский `[SBLIMIT][SSLIMIT]`.
pub fn iii_dequantize_sample(
    fr: &mut Mpg123Handle,
    xr: &mut [f32],
    scf: &mut [i32],
    gr_info: &mut gr_info_t,
    sfreq: i32,
    part2bits: i32,
    tables: &Layer3Tables,
) -> i32 {
    let shift: i32 = 1 + gr_info.scalefac_scale as i32;
    let mut part2remain: i32 = gr_info.part2_3_length as i32 - part2bits;
    let region1 = gr_info.region1start as i32;
    let region2 = gr_info.region2start as i32;
    let bv = gr_info.big_values as i32;
    let mut num: i32 = fr.getbitoffset();
    let mut scf_pos = 0usize;

    // we must split this, because for num == 0 the shift is undefined
    let mut mask: i64 = ((fr.getbits(num) as u64) << BITSHIFT) as i64;
    mask = mask.wrapping_shl((8 - num) as u32);
    part2remain -= num;

    let mut l3: i32 = ((576 >> 1) - bv) >> 1;

    // we may lose the 'odd' bit here !! check this later again
    let l: [i32; 3] = if bv <= region1 {
        [bv, 0, 0]
    } else if bv <= region2 {
        [region1, bv - region1, 0]
    } else {
        [region1, region2 - region1, bv - region2]
    };

    let mut xrp: usize = 0;

    if gr_info.block_type == 2 {
        // decoding with short or mixed mode BandIndex table
        let map_slice: &[i32] = if gr_info.mixed_block_flag != 0 {
            &tables.map[sfreq as usize][0]
        } else {
            &tables.map[sfreq as usize][1]
        };
        let me = map_slice.len();
        let mut max: [i32; 4] = if gr_info.mixed_block_flag != 0 {
            [2, 2, 2, -1]
        } else {
            [-1, -1, -1, -1]
        };
        let mut mi = 0usize;
        let mut mc: i32 = 0;
        let mut lwin: i32 = 3;
        let mut v: f32 = 0.0;
        let mut step: usize = 0;
        let mut cb: i32 = 0;

        for i in 0..2i32 {
            let h = fr.ht[gr_info.table_select[i as usize] as usize];
            let mut lp = l[i as usize];

            while lp != 0 {
                let (x, y): (i32, i32);
                if mc == 0 {
                    mc = map_slice[mi];
                    mi += 1;
                    xrp = map_slice[mi] as usize;
                    mi += 1;
                    lwin = map_slice[mi];
                    mi += 1;
                    cb = map_slice[mi];
                    mi += 1;
                    if lwin == 3 {
                        let s = scf[scf_pos];
                        scf_pos += 1;
                        v = fr.gainpow2[gr_info.pow2gain + ((s << shift) as usize)];
                        step = 1;
                    } else {
                        let s = scf[scf_pos];
                        scf_pos += 1;
                        v = fr.gainpow2[gr_info.full_gain[lwin as usize] + ((s << shift) as usize)];
                        step = 3;
                    }
                }
                {
                    let table = h.table;
                    let mut val_pos = 0usize;
                    refresh_mask!(fr, mask, num, part2remain);
                    loop {
                        let yv = table[val_pos] as i32;
                        val_pos += 1;
                        if yv >= 0 {
                            x = yv >> 4;
                            y = yv & 0xf;
                            break;
                        }
                        if mask < 0 {
                            val_pos = (val_pos as i32 - yv) as usize;
                        }
                        num -= 1;
                        mask = mask.wrapping_shl(1);
                    }
                }

                let mut x = x;
                let mut y = y;

                if x == 15 && h.linbits != 0 {
                    max[lwin as usize] = cb;
                    refresh_mask!(fr, mask, num, part2remain);
                    x += ((mask as u64) >> ((BITSHIFT + 8 - h.linbits as i32) as u32)) as i32;
                    num -= h.linbits as i32 + 1;
                    mask = mask.wrapping_shl(h.linbits);
                    if mask < 0 {
                        xr[xrp] = -tables.ispow[x as usize] * v;
                    } else {
                        xr[xrp] = tables.ispow[x as usize] * v;
                    }
                    mask = mask.wrapping_shl(1);
                } else if x != 0 {
                    max[lwin as usize] = cb;
                    if mask < 0 {
                        xr[xrp] = -tables.ispow[x as usize] * v;
                    } else {
                        xr[xrp] = tables.ispow[x as usize] * v;
                    }
                    num -= 1;
                    mask = mask.wrapping_shl(1);
                } else {
                    xr[xrp] = 0.0;
                }
                xrp += step;

                if y == 15 && h.linbits != 0 {
                    max[lwin as usize] = cb;
                    refresh_mask!(fr, mask, num, part2remain);
                    y += ((mask as u64) >> ((BITSHIFT + 8 - h.linbits as i32) as u32)) as i32;
                    num -= h.linbits as i32 + 1;
                    mask = mask.wrapping_shl(h.linbits);
                    if mask < 0 {
                        xr[xrp] = -tables.ispow[y as usize] * v;
                    } else {
                        xr[xrp] = tables.ispow[y as usize] * v;
                    }
                    mask = mask.wrapping_shl(1);
                } else if y != 0 {
                    max[lwin as usize] = cb;
                    if mask < 0 {
                        xr[xrp] = -tables.ispow[y as usize] * v;
                    } else {
                        xr[xrp] = tables.ispow[y as usize] * v;
                    }
                    num -= 1;
                    mask = mask.wrapping_shl(1);
                } else {
                    xr[xrp] = 0.0;
                }
                xrp += step;

                lp -= 1;
                mc -= 1;
            }
        }

        while l3 != 0 && (part2remain + num > 0) {
            // this is only a humble hack to prevent a special segfault.
            if xrp >= SBLIMIT * SSLIMIT + 5 {
                return 2;
            }

            let h = fr.htc[gr_info.count1table_select as usize];
            let table = h.table;
            let mut val_pos = 0usize;
            let a: i32;
            refresh_mask!(fr, mask, num, part2remain);
            loop {
                let av = table[val_pos] as i32;
                val_pos += 1;
                if av >= 0 {
                    a = av;
                    break;
                }
                if mask < 0 {
                    val_pos = (val_pos as i32 - av) as usize;
                }
                num -= 1;
                mask = mask.wrapping_shl(1);
            }

            if part2remain + num <= 0 {
                num -= part2remain + num;
                break;
            }

            for i in 0..4i32 {
                if i & 1 == 0 {
                    if mc == 0 {
                        mc = map_slice[mi];
                        mi += 1;
                        xrp = map_slice[mi] as usize;
                        mi += 1;
                        lwin = map_slice[mi];
                        mi += 1;
                        cb = map_slice[mi];
                        mi += 1;
                        if lwin == 3 {
                            let s = scf[scf_pos];
                            scf_pos += 1;
                            v = fr.gainpow2[gr_info.pow2gain + ((s << shift) as usize)];
                            step = 1;
                        } else {
                            let s = scf[scf_pos];
                            scf_pos += 1;
                            v = fr.gainpow2[gr_info.full_gain[lwin as usize] + ((s << shift) as usize)];
                            step = 3;
                        }
                    }
                    mc -= 1;
                }

                if a & (0x8 >> i) != 0 {
                    max[lwin as usize] = cb;
                    if part2remain + num <= 0 {
                        break;
                    }
                    if mask < 0 {
                        xr[xrp] = -v;
                    } else {
                        xr[xrp] = v;
                    }
                    num -= 1;
                    mask = mask.wrapping_shl(1);
                } else {
                    xr[xrp] = 0.0;
                }
                xrp += step;
            }
            l3 -= 1;
        }

        if lwin < 3 {
            // short band?
            loop {
                while mc > 0 {
                    xr[xrp] = 0.0;
                    xrp += 3; // short band -> step = 3
                    xr[xrp] = 0.0;
                    xrp += 3;
                    mc -= 1;
                }
                if mi >= me {
                    break;
                }
                mc = map_slice[mi];
                mi += 1;
                xrp = map_slice[mi] as usize;
                mi += 1;
                if map_slice[mi] == 0 {
                    mi += 1;
                    break; // optimize: field will be set to zero at the end
                }
                mi += 1; // lwin
                mi += 1; // cb
            }
        }

        gr_info.maxband[0] = max[0] + 1;
        gr_info.maxband[1] = max[1] + 1;
        gr_info.maxband[2] = max[2] + 1;
        gr_info.maxbandl = max[3] + 1;

        let mut rmax = if max[0] > max[1] { max[0] } else { max[1] };
        rmax = (if rmax > max[2] { rmax } else { max[2] }) + 1;
        gr_info.maxb = if rmax != 0 {
            fr.shortLimit[sfreq as usize][rmax as usize] as u32
        } else {
            fr.longLimit[sfreq as usize][(max[3] + 1) as usize] as u32
        };
    } else {
        // decoding with 'long' BandIndex table (block_type != 2)
        let pretab = PRETAB_CHOICE[gr_info.preflag as usize];
        let map_slice: &[i32] = &tables.map[sfreq as usize][2];
        let mut mi = 0usize;
        let mut max: i32 = -1;
        let mut cb: i32 = 0;
        let mut v: f32 = 0.0;
        let mut mc: i32 = 0;
        let mut pre_pos = 0usize;

        // long hash table values
        for i in 0..3i32 {
            let h = fr.ht[gr_info.table_select[i as usize] as usize];
            let mut lp = l[i as usize];

            while lp != 0 {
                let (x, y): (i32, i32);
                if mc == 0 {
                    mc = map_slice[mi];
                    mi += 1;
                    cb = map_slice[mi];
                    mi += 1;
                    let s = scf[scf_pos] + pretab[pre_pos] as i32;
                    scf_pos += 1;
                    pre_pos += 1;
                    v = fr.gainpow2[gr_info.pow2gain + ((s << shift) as usize)];
                }
                {
                    let table = h.table;
                    let mut val_pos = 0usize;
                    refresh_mask!(fr, mask, num, part2remain);
                    loop {
                        let yv = table[val_pos] as i32;
                        val_pos += 1;
                        if yv >= 0 {
                            x = yv >> 4;
                            y = yv & 0xf;
                            break;
                        }
                        if mask < 0 {
                            val_pos = (val_pos as i32 - yv) as usize;
                        }
                        num -= 1;
                        mask = mask.wrapping_shl(1);
                    }
                }

                let mut x = x;
                let mut y = y;

                if x == 15 && h.linbits != 0 {
                    max = cb;
                    refresh_mask!(fr, mask, num, part2remain);
                    x += ((mask as u64) >> ((BITSHIFT + 8 - h.linbits as i32) as u32)) as i32;
                    num -= h.linbits as i32 + 1;
                    mask = mask.wrapping_shl(h.linbits);
                    xr[xrp] = if mask < 0 {
                        -tables.ispow[x as usize] * v
                    } else {
                        tables.ispow[x as usize] * v
                    };
                    xrp += 1;
                    mask = mask.wrapping_shl(1);
                } else if x != 0 {
                    max = cb;
                    xr[xrp] = if mask < 0 {
                        -tables.ispow[x as usize] * v
                    } else {
                        tables.ispow[x as usize] * v
                    };
                    xrp += 1;
                    num -= 1;
                    mask = mask.wrapping_shl(1);
                } else {
                    xr[xrp] = 0.0;
                    xrp += 1;
                }

                if y == 15 && h.linbits != 0 {
                    max = cb;
                    refresh_mask!(fr, mask, num, part2remain);
                    y += ((mask as u64) >> ((BITSHIFT + 8 - h.linbits as i32) as u32)) as i32;
                    num -= h.linbits as i32 + 1;
                    mask = mask.wrapping_shl(h.linbits);
                    xr[xrp] = if mask < 0 {
                        -tables.ispow[y as usize] * v
                    } else {
                        tables.ispow[y as usize] * v
                    };
                    xrp += 1;
                    mask = mask.wrapping_shl(1);
                } else if y != 0 {
                    max = cb;
                    xr[xrp] = if mask < 0 {
                        -tables.ispow[y as usize] * v
                    } else {
                        tables.ispow[y as usize] * v
                    };
                    xrp += 1;
                    num -= 1;
                    mask = mask.wrapping_shl(1);
                } else {
                    xr[xrp] = 0.0;
                    xrp += 1;
                }

                lp -= 1;
                mc -= 1;
            }
        }

        // short (count1table) values
        while l3 != 0 && (part2remain + num > 0) {
            let h = fr.htc[gr_info.count1table_select as usize];
            let table = h.table;
            let mut val_pos = 0usize;
            let a: i32;
            refresh_mask!(fr, mask, num, part2remain);
            loop {
                let av = table[val_pos] as i32;
                val_pos += 1;
                if av >= 0 {
                    a = av;
                    break;
                }
                if mask < 0 {
                    val_pos = (val_pos as i32 - av) as usize;
                }
                num -= 1;
                mask = mask.wrapping_shl(1);
            }

            if part2remain + num <= 0 {
                num -= part2remain + num;
                break;
            }

            for i in 0..4i32 {
                if i & 1 == 0 {
                    if mc == 0 {
                        mc = map_slice[mi];
                        mi += 1;
                        cb = map_slice[mi];
                        mi += 1;
                        let s = scf[scf_pos] + pretab[pre_pos] as i32;
                        scf_pos += 1;
                        pre_pos += 1;
                        v = fr.gainpow2[gr_info.pow2gain + ((s << shift) as usize)];
                    }
                    mc -= 1;
                }

                if a & (0x8 >> i) != 0 {
                    max = cb;
                    if part2remain + num <= 0 {
                        break;
                    }
                    xr[xrp] = if mask < 0 { -v } else { v };
                    xrp += 1;
                    num -= 1;
                    mask = mask.wrapping_shl(1);
                } else {
                    xr[xrp] = 0.0;
                    xrp += 1;
                }
            }
            l3 -= 1;
        }

        gr_info.maxbandl = max + 1;
        gr_info.maxb = fr.longLimit[sfreq as usize][gr_info.maxbandl as usize] as u32;
    }

    part2remain += num;
    fr.backbits(num);
    num = 0;
    let _ = num;

    while xrp < SBLIMIT * SSLIMIT {
        xr[xrp] = 0.0;
        xrp += 1;
    }

    while part2remain > 16 {
        fr.skipbits(16); // dismiss stuffing Bits
        part2remain -= 16;
    }

    if part2remain > 0 {
        fr.skipbits(part2remain);
    } else if part2remain < 0 {
        // error
        return 1;
    }

    0
}

// ---- III_i_stereo ----

/// C: `III_i_stereo` (joint intensity stereo). `xr_buf` — плоский
/// `[2][SBLIMIT*SSLIMIT]`, как каст в C.
pub fn iii_i_stereo(
    xr_buf: &mut [[f32; SBLIMIT * SSLIMIT]; 2],
    scalefac: &[i32],
    gr_info: &gr_info_t,
    sfreq: i32,
    ms_stereo: i32,
    lsf: i32,
    tables: &Layer3Tables,
) {
    let bi = &BAND_INFO[sfreq as usize];

    // TODO: optimize as static (в C — локальная таблица указателей tabs)
    let tab: i32 = lsf + ((gr_info.scalefac_compress as i32) & lsf);
    let (tab1, tab2): (&[f32], &[f32]) = match (tab, ms_stereo != 0) {
        (0, false) => (&tables.tan1_1, &tables.tan2_1),
        (0, true) => (&tables.tan1_2, &tables.tan2_2),
        (1, false) => (&tables.pow1_1[0], &tables.pow2_1[0]),
        (1, true) => (&tables.pow1_2[0], &tables.pow2_2[0]),
        (2, false) => (&tables.pow1_1[1], &tables.pow2_1[1]),
        _ => (&tables.pow1_2[1], &tables.pow2_2[1]),
    };

    if gr_info.block_type == 2 {
        let mut do_l = 0i32;
        if gr_info.mixed_block_flag != 0 {
            do_l = 1;
        }

        for lwin in 0..3i32 {
            let mut sfb = gr_info.maxband[lwin as usize]; // sfb is minimal 3 for mixed mode
            if sfb > 3 {
                do_l = 0;
            }

            // process each window; get first band with zero values
            while sfb < 12 {
                let is_p = scalefac[(sfb * 3 + lwin - gr_info.mixed_block_flag as i32) as usize];
                if is_p != 7 {
                    let mut sb = bi.shortDiff[sfb as usize] as i32;
                    let mut idx = bi.shortIdx[sfb as usize] as i32 + lwin;
                    let t1 = tab1[is_p as usize];
                    let t2 = tab2[is_p as usize];
                    while sb > 0 {
                        let v = xr_buf[0][idx as usize];
                        xr_buf[0][idx as usize] = v * t1;
                        xr_buf[1][idx as usize] = v * t2;
                        sb -= 1;
                        idx += 3;
                    }
                }
                sfb += 1;
            }

            // in the original: copy 10 to 11 , here: copy 11 to 12
            let is_p = scalefac[(11 * 3 + lwin - gr_info.mixed_block_flag as i32) as usize];
            let mut sb = bi.shortDiff[12] as i32;
            let mut idx = bi.shortIdx[12] as i32 + lwin;
            if is_p != 7 {
                let t1 = tab1[is_p as usize];
                let t2 = tab2[is_p as usize];
                while sb > 0 {
                    let v = xr_buf[0][idx as usize];
                    xr_buf[0][idx as usize] = v * t1;
                    xr_buf[1][idx as usize] = v * t2;
                    sb -= 1;
                    idx += 3;
                }
            }
        }

        // also check l-part, if ALL bands in the three windows are 'empty'
        if do_l != 0 {
            let mut sfb = gr_info.maxbandl;
            if sfb > 21 {
                return; // similarity fix related to CVE-2006-1655
            }
            let mut idx = bi.longIdx[sfb as usize] as i32;
            while sfb < 8 {
                let sb = bi.longDiff[sfb as usize] as i32;
                let is_p = scalefac[sfb as usize];
                if is_p != 7 {
                    let t1 = tab1[is_p as usize];
                    let t2 = tab2[is_p as usize];
                    let mut s = sb;
                    while s > 0 {
                        let v = xr_buf[0][idx as usize];
                        xr_buf[0][idx as usize] = v * t1;
                        xr_buf[1][idx as usize] = v * t2;
                        s -= 1;
                        idx += 1;
                    }
                } else {
                    idx += sb;
                }
                sfb += 1;
            }
        }
    } else {
        let mut sfb = gr_info.maxbandl;
        if sfb > 21 {
            return; // tightened fix for CVE-2006-1655
        }
        let mut idx = bi.longIdx[sfb as usize] as i32;

        while sfb < 21 {
            let sb = bi.longDiff[sfb as usize] as i32;
            let is_p = scalefac[sfb as usize];
            if is_p != 7 {
                let t1 = tab1[is_p as usize];
                let t2 = tab2[is_p as usize];
                let mut s = sb;
                while s > 0 {
                    let v = xr_buf[0][idx as usize];
                    xr_buf[0][idx as usize] = v * t1;
                    xr_buf[1][idx as usize] = v * t2;
                    s -= 1;
                    idx += 1;
                }
            } else {
                idx += sb;
            }
            sfb += 1;
        }

        let is_p = scalefac[20];
        if is_p != 7 {
            let t1 = tab1[is_p as usize];
            let t2 = tab2[is_p as usize];
            // copy l-band 20 to l-band 21
            let mut sb = bi.longDiff[21] as i32;
            while sb > 0 {
                let v = xr_buf[0][idx as usize];
                xr_buf[0][idx as usize] = v * t1;
                xr_buf[1][idx as usize] = v * t2;
                sb -= 1;
                idx += 1;
            }
        }
    }
}

// ---- III_antialias ----

/// C: `III_antialias` (butterflies между соседними subbands).
pub fn iii_antialias(xr: &mut [f32], gr_info: &gr_info_t, tables: &Layer3Tables) {
    let sblim: i32 = if gr_info.block_type == 2 {
        if gr_info.mixed_block_flag == 0 {
            return;
        }
        1
    } else {
        gr_info.maxb as i32 - 1
    };

    // 31 alias-reduction operations between each pair of sub-bands
    // with 8 butterflies between each pair
    let mut xr1: usize = SSLIMIT; // (float *)xr[1]
    let mut sb = sblim;
    while sb != 0 {
        let mut cs_i = 0usize;
        let mut ca_i = 0usize;
        let mut xr2 = xr1;

        for _ss in (0..8i32).rev() {
            // upper and lower butterfly inputs
            xr2 -= 1; // bu = *--xr2
            let bu = xr[xr2];
            let bd = xr[xr1];

            xr[xr2] = bu * tables.aa_cs[cs_i] - bd * tables.aa_ca[ca_i];
            let cs = tables.aa_cs[cs_i];
            let ca = tables.aa_ca[ca_i];
            cs_i += 1;
            ca_i += 1;
            xr[xr1] = bd * cs + bu * ca;
            xr1 += 1;
        }
        sb -= 1;
        xr1 += 10;
    }
}

// ---- IMDCT (dct36.c — реализация в батче W3-B052, здесь обёртки) ----

/// C: `dct36(float *inbuf, float *o1, float *o2, float *wintab, float *tsbuf)`
/// (dct36.c). REALIZATION: настоящее тело — `w3_b052::dct36` (path-dep на
/// батч W3-B052, 1:1 порт dct36.c). Сигнатура этого батча сохранена (#1 —
/// `&[f32]` вместо C-указателя); так как тело W3-B052 мутирует `inbuf`
/// in-place (кумулятивные суммы, как в C), вход копируется в scratch-массив
/// на 18 элементов и мутация вызывающему не видна (в [`iii_hybrid`] каждый
/// сегмент `fs_in` потребляется один раз, поэтому результат тот же).
/// Константы `cos9/cos18/tfcos36` берутся из W3-B052 (точные f32-литералы
/// тех же выражений `init_layer3`), а не из [`Layer3Tables`].
///
/// Минимальные длины (в C ниже — UB, здесь паника): `inbuf>=18`, `o1>=18`,
/// `o2>=18`, `wintab>=36`, `tsbuf>17*SBLIMIT` (последний затронутый индекс
/// `17*SBLIMIT`; именно такой остаток даёт `&mut ts_out[tsp..]` в
/// [`iii_hybrid`] на последних субполосах).
pub fn dct36(inbuf: &[f32], o1: &mut [f32], o2: &mut [f32], wintab: &[f32], tsbuf: &mut [f32]) {
    assert!(inbuf.len() >= SSLIMIT, "dct36: inbuf shorter than 18");
    assert!(o1.len() >= SSLIMIT && o2.len() >= SSLIMIT, "dct36: o1/o2 shorter than 18");
    assert!(wintab.len() >= 36, "dct36: wintab shorter than 36");
    assert!(tsbuf.len() > 17 * SBLIMIT, "dct36: tsbuf shorter than 17*SBLIMIT+1");
    let mut scratch = [0.0f32; SSLIMIT];
    scratch.copy_from_slice(&inbuf[..SSLIMIT]);
    w3_b052::dct36(&mut scratch, o1, o2, wintab, tsbuf);
}

/// C: `dct12(float *in, float *rawout1, float *rawout2, float *wi, float *ts)`
/// (dct36.c). REALIZATION: настоящее тело — `w3_b052::dct12` (path-dep на
/// батч W3-B052). Сигнатура сохранена; `rawout1` у W3-B052 read-only
/// (`&[f32]`), здесь — `&mut [f32]` как было, обёртка перезаимствует его
/// immutably на время вызова (в C `rawout1` только читается).
///
/// Минимальные длины: `in>=18`, `rawout1>=18`, `rawout2>=18`, `wi>=12`
/// (в [`iii_hybrid`] передаётся `win[2]` длины 36 — читаются первые 12),
/// `ts>17*SBLIMIT` (см. [`dct36`]).
pub fn dct12(inbuf: &[f32], rawout1: &mut [f32], rawout2: &mut [f32], wi: &[f32], ts: &mut [f32]) {
    assert!(inbuf.len() >= SSLIMIT, "dct12: in shorter than 18");
    assert!(rawout1.len() >= SSLIMIT && rawout2.len() >= SSLIMIT, "dct12: rawout shorter than 18");
    assert!(wi.len() >= 12, "dct12: wi shorter than 12");
    assert!(ts.len() > 17 * SBLIMIT, "dct12: ts shorter than 17*SBLIMIT+1");
    w3_b052::dct12(inbuf, rawout1, rawout2, wi, ts);
}

/// Два непересекающихся среза плоского `hybrid_block` со смещений o1/o2
/// (порядкок кортежа: сначала o1, потом o2).
fn two_block_slices(v: &mut [f32], o1: usize, o2: usize) -> (&mut [f32], &mut [f32]) {
    if o1 < o2 {
        let (a, b) = v.split_at_mut(o2);
        (&mut a[o1..], &mut b[..])
    } else if o2 < o1 {
        let (a, b) = v.split_at_mut(o1);
        (&mut b[..], &mut a[o2..])
    } else {
        panic!("two_block_slices: одинаковые блоки hybrid_block")
    }
}

// ---- III_hybrid ----

/// C: `III_hybrid`. `fs_in` — плоский `[SBLIMIT][SSLIMIT]`, `ts_out` —
/// плоский `[SSLIMIT][SBLIMIT]`; `fr` нужен только ради
/// `hybrid_block`/`hybrid_blc` (как в C).
pub fn iii_hybrid(
    fs_in: &[f32],
    ts_out: &mut [f32],
    ch: i32,
    gr_info: &gr_info_t,
    fr: &mut Mpg123Handle,
    tables: &Layer3Tables,
) {
    let ch_u = ch as usize;
    let b_orig = fr.hybrid_blc[ch_u];
    let b1 = b_orig as usize;
    let b2 = (-b_orig + 1) as usize;
    fr.hybrid_blc[ch_u] = b2 as i32;

    let block_off = |b: usize| (b * 2 + ch_u) * (SBLIMIT * SSLIMIT);
    let mut ro1 = block_off(b1);
    let mut ro2 = block_off(b2);
    let mut sb: usize = 0;
    let mut tsp: usize = 0;

    if gr_info.mixed_block_flag != 0 {
        sb = 2;
        {
            let (o1, o2) = two_block_slices(&mut fr.hybrid_block, ro1, ro2);
            dct36(&fs_in[0..SSLIMIT], o1, o2, &tables.win[0], &mut ts_out[tsp..]);
        }
        {
            let (o1, o2) = two_block_slices(&mut fr.hybrid_block, ro1 + 18, ro2 + 18);
            dct36(&fs_in[SSLIMIT..2 * SSLIMIT], o1, o2, &tables.win1[0], &mut ts_out[tsp + 1..]);
        }
        ro1 += 36;
        ro2 += 36;
        tsp += 2;
    }

    let bt = gr_info.block_type;
    let maxb = gr_info.maxb as usize;

    if bt == 2 {
        while sb < maxb {
            {
                let (o1, o2) = two_block_slices(&mut fr.hybrid_block, ro1, ro2);
                dct12(
                    &fs_in[sb * SSLIMIT..(sb + 1) * SSLIMIT],
                    o1,
                    o2,
                    &tables.win[2],
                    &mut ts_out[tsp..],
                );
            }
            {
                let (o1, o2) = two_block_slices(&mut fr.hybrid_block, ro1 + 18, ro2 + 18);
                dct12(
                    &fs_in[(sb + 1) * SSLIMIT..(sb + 2) * SSLIMIT],
                    o1,
                    o2,
                    &tables.win1[2],
                    &mut ts_out[tsp + 1..],
                );
            }
            sb += 2;
            tsp += 2;
            ro1 += 36;
            ro2 += 36;
        }
    } else {
        while sb < maxb {
            let btu = bt as usize;
            {
                let (o1, o2) = two_block_slices(&mut fr.hybrid_block, ro1, ro2);
                dct36(
                    &fs_in[sb * SSLIMIT..(sb + 1) * SSLIMIT],
                    o1,
                    o2,
                    &tables.win[btu],
                    &mut ts_out[tsp..],
                );
            }
            {
                let (o1, o2) = two_block_slices(&mut fr.hybrid_block, ro1 + 18, ro2 + 18);
                dct36(
                    &fs_in[(sb + 1) * SSLIMIT..(sb + 2) * SSLIMIT],
                    o1,
                    o2,
                    &tables.win1[btu],
                    &mut ts_out[tsp + 1..],
                );
            }
            sb += 2;
            tsp += 2;
            ro1 += 36;
            ro2 += 36;
        }
    }

    while sb < SBLIMIT {
        for i in 0..SSLIMIT {
            ts_out[tsp + i * SBLIMIT] = fr.hybrid_block[ro1];
            ro1 += 1;
            fr.hybrid_block[ro2] = 0.0;
            ro2 += 1;
        }
        sb += 1;
        tsp += 1;
    }
}

// ---- synth (W3-B067): установка и диспетчеры для do_layer3 ----

/// REALIZATION: установить настоящий полифазный синтез W3-B067 в
/// [`Mpg123Handle::synth_handle`]: свежий `SynthHandle` (дефолты frame.c:
/// `bo=1`, `lastscale=-1`, `dec_enc=ENC_SIGNED_16`, `channels=2`,
/// `outscale=1.0`), затем `w3_b067::init_synth` +
/// `w3_b067::set_synth_functions` (выбирает mono2stereo/mono/stereo и
/// заполняет `decwin` через `make_decode_tables`).
///
/// Возврат: `0` — установлено; `-1` (нейтральный Err-шов) — B067 отклонил
/// конфигурацию, `synth_handle` не трогается (остаётся прежним).
/// Нужны другие `channels`/`outscale`: после установки правьте поля
/// `fr.synth_handle` и перевызывайте `w3_b067::set_synth_functions` на нём.
pub fn install_synth_b067(fr: &mut Mpg123Handle) -> i32 {
    let mut sh = w3_b067::SynthHandle::new();
    w3_b067::init_synth(&mut sh);
    let r = w3_b067::set_synth_functions(&mut sh);
    if r != 0 {
        return r;
    }
    fr.synth_handle = Some(Box::new(sh));
    0
}

/// Диспетчер mono-вызова для [`do_layer3`]: колбэк `fr.synth_mono` в
/// приоритете; иначе — установленный W3-B067 (его `synth_mono`:
/// mono2stereo при 2 каналах, иначе mono); иначе нейтральный 0.
fn synth_mono_dispatch(fr: &mut Mpg123Handle, band: &[f32]) -> i32 {
    if let Some(f) = fr.synth_mono {
        return f(band, fr);
    }
    match fr.synth_handle.as_deref_mut() {
        Some(sh) => match sh.synth_mono {
            Some(f) => f(band, sh),
            None => 0,
        },
        None => 0,
    }
}

/// Диспетчер stereo-вызова для [`do_layer3`]: аналогично
/// [`synth_mono_dispatch`], но через `synth_stereo`.
fn synth_stereo_dispatch(fr: &mut Mpg123Handle, band_l: &[f32], band_r: &[f32]) -> i32 {
    if let Some(f) = fr.synth_stereo {
        return f(band_l, band_r, fr);
    }
    match fr.synth_handle.as_deref_mut() {
        Some(sh) => match sh.synth_stereo {
            Some(f) => f(band_l, band_r, sh),
            None => 0,
        },
        None => 0,
    }
}

// ---- do_layer3 ----

/// C: `int do_layer3(mpg123_handle_t *fr)`. Глобальные таблицы C
/// переданы параметром `tables` (см. [`do_layer3_global`] для синглтона).
/// hybrid_in/hybrid_out — локальные буферы (в C в handle), копируются
/// обратно в `fr.layer3_*` после каждого гранула и на раннем выходе;
/// synth получает срезы локального hybrid_out напрямую.
pub fn do_layer3(fr: &mut Mpg123Handle, tables: &Layer3Tables) -> i32 {
    let mut clip: i32 = 0;
    let stereo = fr.stereo;
    let mut single = fr.single;
    let sfreq = fr.sampling_frequency;
    let (ms_stereo, i_stereo): (i32, i32);
    let stereo1: i32;

    if stereo == 1 {
        // stream is mono
        stereo1 = 1;
        single = SINGLE_LEFT;
    } else if single != SINGLE_STEREO {
        // stream is stereo, but force to mono
        stereo1 = 1;
    } else {
        stereo1 = 2;
    }

    if fr.mode == MPG_MD_JOINT_STEREO {
        ms_stereo = (fr.mode_ext & 0x2) >> 1;
        i_stereo = fr.mode_ext & 0x1;
    } else {
        ms_stereo = 0;
        i_stereo = 0;
    }

    let granules: i32 = if fr.lsf != 0 { 1 } else { 2 };

    let mut sideinfo = III_sideinfo::default();
    let mut scalefacs: [[i32; 39]; 2] = [[0; 39]; 2];
    let mut hybrid_in: [[f32; SBLIMIT * SSLIMIT]; 2] = [[0.0; SBLIMIT * SSLIMIT]; 2];
    let mut hybrid_out: [[[f32; SBLIMIT]; SSLIMIT]; 2] = [[[0.0; SBLIMIT]; SSLIMIT]; 2];

    // quick hack to keep the music playing after having seen this
    // nasty test file...
    if iii_get_side_info(fr, &mut sideinfo, stereo, ms_stereo, sfreq, single) != 0 {
        return clip;
    }

    set_pointer(fr, sideinfo.main_data_begin as i64);

    for gr in 0..granules {
        let gr_u = gr as usize;
        let part2bits: i32 = if fr.lsf != 0 {
            iii_get_scale_factors_2(fr, &mut scalefacs[0], &mut sideinfo.ch[0].gr[gr_u], 0, tables)
        } else {
            iii_get_scale_factors_1(fr, &mut scalefacs[0], &sideinfo.ch[0].gr[gr_u])
        };

        if iii_dequantize_sample(
            fr,
            &mut hybrid_in[0],
            &mut scalefacs[0],
            &mut sideinfo.ch[0].gr[gr_u],
            sfreq,
            part2bits,
            tables,
        ) != 0
        {
            fr.layer3_hybrid_in = hybrid_in;
            fr.layer3_hybrid_out = hybrid_out;
            return clip;
        }

        if stereo == 2 {
            let part2bits: i32 = if fr.lsf != 0 {
                iii_get_scale_factors_2(
                    fr,
                    &mut scalefacs[1],
                    &mut sideinfo.ch[1].gr[gr_u],
                    i_stereo,
                    tables,
                )
            } else {
                iii_get_scale_factors_1(fr, &mut scalefacs[1], &sideinfo.ch[1].gr[gr_u])
            };

            if iii_dequantize_sample(
                fr,
                &mut hybrid_in[1],
                &mut scalefacs[1],
                &mut sideinfo.ch[1].gr[gr_u],
                sfreq,
                part2bits,
                tables,
            ) != 0
            {
                fr.layer3_hybrid_in = hybrid_in;
                fr.layer3_hybrid_out = hybrid_out;
                return clip;
            }

            if ms_stereo != 0 {
                let mut maxb = sideinfo.ch[0].gr[gr_u].maxb;
                if sideinfo.ch[1].gr[gr_u].maxb > maxb {
                    maxb = sideinfo.ch[1].gr[gr_u].maxb;
                }
                for i in 0..(SSLIMIT * maxb as usize) {
                    let tmp0 = hybrid_in[0][i];
                    let tmp1 = hybrid_in[1][i];
                    hybrid_in[0][i] = tmp0 + tmp1;
                    hybrid_in[1][i] = tmp0 - tmp1;
                }
            }

            if i_stereo != 0 {
                let lsf = fr.lsf;
                iii_i_stereo(
                    &mut hybrid_in,
                    &scalefacs[1],
                    &sideinfo.ch[1].gr[gr_u],
                    sfreq,
                    ms_stereo,
                    lsf,
                    tables,
                );
            }

            if ms_stereo != 0 || i_stereo != 0 || single == SINGLE_MIX {
                if sideinfo.ch[1].gr[gr_u].maxb > sideinfo.ch[0].gr[gr_u].maxb {
                    sideinfo.ch[0].gr[gr_u].maxb = sideinfo.ch[1].gr[gr_u].maxb;
                } else {
                    sideinfo.ch[1].gr[gr_u].maxb = sideinfo.ch[0].gr[gr_u].maxb;
                }
            }

            match single {
                SINGLE_MIX => {
                    let n = SSLIMIT * sideinfo.ch[1].gr[gr_u].maxb as usize;
                    for i in 0..n {
                        let in1 = hybrid_in[1][i];
                        hybrid_in[0][i] += in1; // *0.5 done by pow-scale
                    }
                }
                SINGLE_RIGHT => {
                    let n = SSLIMIT * sideinfo.ch[1].gr[gr_u].maxb as usize;
                    for i in 0..n {
                        let v = hybrid_in[1][i];
                        hybrid_in[0][i] = v;
                    }
                }
                _ => {}
            }
        }

        for ch in 0..stereo1 {
            let ch_u = ch as usize;
            iii_antialias(&mut hybrid_in[ch_u], &sideinfo.ch[ch_u].gr[gr_u], tables);
            iii_hybrid(
                &hybrid_in[ch_u],
                hybrid_out[ch_u].as_flattened_mut(),
                ch,
                &sideinfo.ch[ch_u].gr[gr_u],
                fr,
                tables,
            );
        }

        for ss in 0..SSLIMIT {
            if single != SINGLE_STEREO {
                clip += synth_mono_dispatch(fr, &hybrid_out[0][ss]);
            } else {
                clip += synth_stereo_dispatch(fr, &hybrid_out[0][ss], &hybrid_out[1][ss]);
            }
        }

        fr.layer3_hybrid_in = hybrid_in;
        fr.layer3_hybrid_out = hybrid_out;
    }

    clip
}

/// C-образный [`do_layer3`] с глобальными таблицами-синглтоном.
pub fn do_layer3_global(fr: &mut Mpg123Handle) -> i32 {
    do_layer3(fr, layer3_tables())
}

// ---- тесты ----

#[cfg(test)]
mod tests {
    use super::*;

    fn handle_with_zeros(n: usize) -> Mpg123Handle {
        let mut fr = Mpg123Handle::default();
        fr.bsbuf = vec![0u8; n];
        fr.bsbufold = vec![0u8; n];
        fr
    }

    #[test]
    fn init_tables_sanity() {
        let t = init_layer3();
        assert_eq!(t.ispow[0], 0.0);
        assert_eq!(t.ispow[1], 1.0);
        // 8^(4/3) = 16
        assert!((t.ispow[8] - 16.0).abs() < 1e-4, "ispow[8]={}", t.ispow[8]);
        // aa поколение 0
        let sq = (1.0f64 + 0.6 * 0.6).sqrt();
        assert!((t.aa_cs[0] - (1.0 / sq) as f32).abs() < 1e-7);
        // map длины как mapbuf в C: 152 / 156 / 44 на каждый sfreq
        for j in 0..9 {
            assert_eq!(t.map[j][0].len(), 152, "map0 len sfreq {j}");
            assert_eq!(t.map[j][1].len(), 156, "map1 len sfreq {j}");
            assert_eq!(t.map[j][2].len(), 44, "map2 len sfreq {j}");
        }
        // суммы bandInfo = 576
        for bi in BAND_INFO.iter() {
            assert_eq!(bi.longIdx[22], 576);
            assert_eq!(bi.longDiff.iter().map(|&x| x as u32).sum::<u32>(), 576);
            assert_eq!(bi.shortIdx[13], 576);
        }
        // slen2 spot-checks
        assert_eq!(t.i_slen2[0], 3 << 12);
        assert_eq!(t.n_slen2[0], 0);
        assert_eq!(t.n_slen2[500], (2 << 12) | (1 << 15));
        // win стыки: win[1][30..36] и win[3][0..6] — нули по построению
        for i in 0..6 {
            assert_eq!(t.win[1][30 + i], 0.0);
            assert_eq!(t.win[3][i], 0.0);
        }
    }

    #[test]
    fn init_stuff_limits_and_gain() {
        let mut fr = Mpg123Handle::default();
        fr.down_sample_sblimit = 32;
        init_layer3_stuff(&mut fr);
        // i=-256: 2^(-0.25*(-46)) = 2^11.5
        let expect = 2.0f64.powf(11.5) as f32;
        assert!((fr.gainpow2[0] - expect).abs() < 1e-3);
        // (576-1+8)/18+1 = 33 -> cap 32
        assert_eq!(fr.longLimit[0][22], 32);
        // (0-1)/18+1 = 1
        assert_eq!(fr.shortLimit[0][0], 1);
    }

    #[test]
    fn bitreader_sequence() {
        let mut fr = handle_with_zeros(16);
        fr.bsbuf[0] = 0xB0;
        fr.bsbuf[1] = 0xC0;
        assert_eq!(fr.getbits_fast(4), 11);
        assert_eq!(fr.getbits_fast(4), 0);
        assert_eq!(fr.getbits_fast(4), 12);
        assert_eq!(fr.wordpointer, 1);
        assert_eq!(fr.bitindex, 4);

        let mut fr = handle_with_zeros(16);
        fr.bsbuf[0] = 0xFF;
        fr.bsbuf[1] = 0x80;
        assert_eq!(fr.getbits(9), 511);
        assert_eq!(fr.get1bit(), 0); // позиция 9: второй бит 0x80 (1000_0000) = 0
    }

    #[test]
    fn scale_factors_1_long_zero_bits() {
        let mut fr = handle_with_zeros(64);
        let mut gr = gr_info_t::default();
        // compress=4: slen0=3, slen1=0; scfsi по default 0, но для granule0
        // в C scfsi=-1 -> здесь выставляем вручную ветку else с scfsi=-1
        gr.scfsi = -1;
        gr.scalefac_compress = 4;
        let mut scf = [-99i32; 39];
        let numbits = iii_get_scale_factors_1(&mut fr, &mut scf, &gr);
        assert_eq!(numbits, (3 + 0) * 10 + 3);
        assert!(scf[..21].iter().all(|&x| x == 0));
        assert_eq!(scf[21], 0);
        assert_eq!(scf[22], -99);
    }

    #[test]
    fn scale_factors_2_compress0() {
        let t = init_layer3();
        let mut fr = handle_with_zeros(64);
        let mut gr = gr_info_t::default();
        gr.scalefac_compress = 0; // n_slen2[0]=0, preflag=0, все num=0
        let mut scf = [-99i32; 39];
        let numbits = iii_get_scale_factors_2(&mut fr, &mut scf, &mut gr, 0, &t);
        assert_eq!(numbits, 0);
        assert_eq!(gr.preflag, 0);
        // block_type!=2: stab[0][0]={6,5,5,5} -> 21 нулей + trailing n=1
        assert!(scf[..22].iter().all(|&x| x == 0));
        assert_eq!(scf[22], -99);
    }

    #[test]
    fn side_info_zero_stream_lsf() {
        let mut fr = handle_with_zeros(256);
        fr.lsf = 1;
        fr.framesize = 100;
        fr.ssize = 32;
        fr.bitreservoir = 0;
        let mut si = III_sideinfo::default();
        let r = iii_get_side_info(&mut fr, &mut si, 2, 0, 0, SINGLE_STEREO);
        assert_eq!(r, 0);
        assert_eq!(si.main_data_begin, 0);
        // bitreservoir = 0 + 100 - 32 - 0 = 68 (<=255)
        assert_eq!(fr.bitreservoir, 68);
        let gr = &si.ch[0].gr[0];
        assert_eq!(gr.part2_3_length, 0);
        assert_eq!(gr.big_values, 0);
        assert_eq!(gr.pow2gain, 256); // 256 - 0 + 0
        assert_eq!(gr.block_type, 0);
        // r0c=r1c=0 -> longIdx[1]>>1 = 2, longIdx[2]>>1 = 4 (sfreq 0)
        assert_eq!(gr.region1start, 2);
        assert_eq!(gr.region2start, 4);
    }

    #[test]
    fn dequantize_long_custom_huffman() {
        let t = init_layer3();
        let mut fr = handle_with_zeros(64);
        fr.gainpow2 = [1.0; GAINPOW2_LEN];
        // таблица: одно значение 0x11 (x=1,y=1), linbits=0, без ветвлений
        fr.ht[0] = NewHuff { linbits: 0, table: &[0x11] };
        let mut gr = gr_info_t::default();
        gr.block_type = 0;
        gr.big_values = 1; // одна пара (l[0]=1 при region1start=10)
        gr.region1start = 10;
        gr.region2start = 20;
        gr.part2_3_length = 2; // см. расчёт в комменте ниже: part2remain+num==0 после пары
        gr.pow2gain = 0;
        gr.table_select = [0, 0, 0];
        let mut xr = [0.0f32; SBLIMIT * SSLIMIT];
        let mut scf = [0i32; 39];
        let r = iii_dequantize_sample(&mut fr, &mut xr, &mut scf, &mut gr, 0, 0, &t);
        assert_eq!(r, 0);
        // знак положительный (маска из нулевых байт), ispow[1]=1, v=gainpow2[0]=1
        assert_eq!(xr[0], 1.0);
        assert_eq!(xr[1], 1.0);
        assert_eq!(xr[2], 0.0);
        // max = cb=0 -> maxbandl=1, maxb=longLimit[0][1]=(4-1+8)/18+1=1 (down_sample=0 -> cap в init_stuff не применялся, поле = 0? )
        // longLimit в fr по default нулевой, поэтому maxb=0 — проверяем только maxbandl
        assert_eq!(gr.maxbandl, 1);
    }

    #[test]
    fn dequantize_long_zero_bigvalues() {
        let t = init_layer3();
        let mut fr = handle_with_zeros(64);
        fr.gainpow2 = [1.0; GAINPOW2_LEN];
        init_layer3_stuff(&mut fr); // longLimit заполнится (down_sample=0 -> все 0)
        let mut gr = gr_info_t::default();
        gr.block_type = 0;
        gr.big_values = 0;
        gr.part2_3_length = 0;
        let mut xr = [7.0f32; SBLIMIT * SSLIMIT];
        let mut scf = [0i32; 39];
        let r = iii_dequantize_sample(&mut fr, &mut xr, &mut scf, &mut gr, 0, 0, &t);
        assert_eq!(r, 0);
        assert!(xr.iter().all(|&x| x == 0.0));
        assert_eq!(gr.maxbandl, 0);
        assert_eq!(gr.maxb, 0);
    }

    #[test]
    fn i_stereo_long_band21() {
        let t = init_layer3();
        let mut xr: [[f32; SBLIMIT * SSLIMIT]; 2] = [[0.0; SBLIMIT * SSLIMIT]; 2];
        // sfreq 0: longIdx[20]=342, longDiff[21]=158; scalefac[20]=0 (не 7)
        // lsf=0, ms=0 -> tab1=tan1_1[0]=0, tab2=tan2_1[0]=1
        let mut gr = gr_info_t::default();
        gr.block_type = 0;
        gr.maxbandl = 20;
        let mut scf = [7i32; 39];
        scf[20] = 0;
        xr[0][342] = 2.0;
        xr[0][343] = 3.0;
        iii_i_stereo(&mut xr, &scf, &gr, 0, 0, 0, &t);
        assert_eq!(xr[0][342], 0.0);
        assert_eq!(xr[1][342], 2.0);
        assert_eq!(xr[1][343], 3.0);
        // sfb>21 гард: ничего не трогает
        let mut gr2 = gr_info_t::default();
        gr2.maxbandl = 22;
        xr[0][0] = 5.0;
        iii_i_stereo(&mut xr, &scf, &gr2, 0, 0, 0, &t);
        assert_eq!(xr[0][0], 5.0);
    }

    #[test]
    fn antialias_first_butterfly() {
        let t = init_layer3();
        let mut xr = [0.0f32; SBLIMIT * SSLIMIT];
        let mut gr = gr_info_t::default();
        gr.block_type = 0;
        gr.maxb = 2; // sblim=1: одна пара subbands (offset 18)
        xr[SSLIMIT - 1] = 1.0; // bu для ss=7
        xr[SSLIMIT] = 0.0; // bd
        iii_antialias(&mut xr, &gr, &t);
        assert!((xr[SSLIMIT - 1] - t.aa_cs[0]).abs() < 1e-7);
        assert!((xr[SSLIMIT] - t.aa_ca[0]).abs() < 1e-7);
        // short !mixed -> ранний return
        let mut gr2 = gr_info_t::default();
        gr2.block_type = 2;
        gr2.mixed_block_flag = 0;
        let before = xr;
        iii_antialias(&mut xr, &gr2, &t);
        assert_eq!(xr, before);
    }

    #[test]
    fn do_layer3_short_block_maxb0() {
        let t = init_layer3();
        let mut fr = handle_with_zeros(1024);
        fr.lsf = 1;
        fr.stereo = 1;
        fr.single = SINGLE_STEREO;
        fr.sampling_frequency = 0;
        fr.framesize = 100;
        fr.ssize = 32;
        fr.down_sample_sblimit = 0; // все limits -> 0, maxb=0, IMDCT не зовётся
        init_layer3_stuff(&mut fr);
        // биты side-info (lsf=1, stereo=1, 1 гранул): window-switch=1, block_type=2, mixed=0
        let bits: [(u32, i32); 16] = [
            (0, 8),  // main_data_begin
            (0, 1),  // private_bits (tab[2]=1)
            (0, 12), // part2_3_length
            (0, 9),  // big_values
            (0, 8),  // global gain
            (0, 9),  // scalefac_compress
            (1, 1),  // window_switch
            (2, 2),  // block_type=2
            (0, 1),  // mixed=0
            (0, 5),  // table_select[0]
            (0, 5),  // table_select[1]
            (0, 3),  // subband gains x3
            (0, 3),
            (0, 3),
            (0, 1),  // scalefac_scale
            (0, 1),  // count1table_select
        ];
        let mut acc: u32 = 0;
        let mut nbits: i32 = 0;
        let mut bi = 0usize;
        for &(val, n) in &bits {
            acc = (acc << n) | val;
            nbits += n;
            while nbits >= 8 {
                nbits -= 8;
                fr.bsbuf[bi] = (acc >> nbits) as u8;
                bi += 1;
            }
        }
        if nbits > 0 {
            fr.bsbuf[bi] = (acc << (8 - nbits)) as u8;
        }
        let clip = do_layer3(&mut fr, &t);
        assert_eq!(clip, 0);
        assert_eq!(fr.hybrid_blc[0], 1); // переключён в III_hybrid
        assert!(fr.layer3_hybrid_out[0].iter().flatten().all(|&x| x == 0.0));
    }

    // ---- REALIZATION W3-B060: настоящие DCT (W3-B052) и synth (W3-B067) ----

    #[test]
    fn dct36_wrapper_zero_and_impulse() {
        let t = init_layer3();
        // zero -> zero
        let inbuf = [0.0f32; SSLIMIT];
        let mut o1 = [0.0f32; SSLIMIT];
        let mut o2 = [0.0f32; SSLIMIT];
        let mut ts = [0.0f32; SBLIMIT * SSLIMIT];
        dct36(&inbuf, &mut o1, &mut o2, &t.win[0], &mut ts);
        assert!(o2.iter().all(|&x| x == 0.0));
        assert!(ts.iter().all(|&x| x == 0.0));

        // impulse -> finite/nonzero; вход не мутирован (scratch в обёртке)
        let mut inp = [0.0f32; SSLIMIT];
        inp[0] = 1.0;
        let before = inp;
        let mut o1 = [0.0f32; SSLIMIT];
        let mut o2 = [0.0f32; SSLIMIT];
        let mut ts = [0.0f32; SBLIMIT * SSLIMIT];
        dct36(&inp, &mut o1, &mut o2, &t.win[0], &mut ts);
        assert_eq!(inp, before);
        assert!(o2.iter().all(|x| x.is_finite()) && ts.iter().all(|x| x.is_finite()));
        assert!(o2.iter().any(|&x| x != 0.0));
        assert!(ts.iter().any(|&x| x != 0.0));
    }

    #[test]
    fn dct12_wrapper_zero_and_impulse() {
        let t = init_layer3();
        let inp = [0.0f32; SSLIMIT];
        let mut raw1 = [0.0f32; SSLIMIT];
        let mut raw2 = [0.0f32; SSLIMIT];
        let mut ts = [0.0f32; SBLIMIT * SSLIMIT];
        dct12(&inp, &mut raw1, &mut raw2, &t.win[2], &mut ts);
        assert!(raw2.iter().all(|&x| x == 0.0));
        assert!(ts.iter().all(|&x| x == 0.0));

        let mut inp = [0.0f32; SSLIMIT];
        inp[0] = 1.0;
        inp[5] = 0.5;
        let mut raw1 = [0.25f32; SSLIMIT];
        let mut raw2 = [0.0f32; SSLIMIT];
        let mut ts = [0.0f32; SBLIMIT * SSLIMIT];
        dct12(&inp, &mut raw1, &mut raw2, &t.win[2], &mut ts);
        assert!(raw2.iter().all(|x| x.is_finite()) && ts.iter().all(|x| x.is_finite()));
        assert!(raw2.iter().any(|&x| x != 0.0));
    }

    #[test]
    fn iii_hybrid_real_dct_long_short_mixed() {
        let t = init_layer3();
        // (block_type, mixed_block_flag): long, short, mixed-long.
        // maxb=32 нарочно: ts_out[tsp..]/[tsp+1..] упирается в границу
        // 17*SBLIMIT на последних субполосах.
        for &(bt, mixed) in &[(0u32, 0u32), (2, 0), (0, 1)] {
            let mut fr = Mpg123Handle::default();
            let mut fs_in = [0.0f32; SBLIMIT * SSLIMIT];
            for (i, v) in fs_in.iter_mut().enumerate() {
                *v = (((i * 37) % 17) as i32 - 8) as f32 * 0.25;
            }
            let mut ts_out = [0.0f32; SBLIMIT * SSLIMIT];
            let mut gr = gr_info_t::default();
            gr.block_type = bt;
            gr.mixed_block_flag = mixed;
            gr.maxb = SBLIMIT as u32;
            iii_hybrid(&fs_in, &mut ts_out, 0, &gr, &mut fr, &t);
            assert!(ts_out.iter().all(|x| x.is_finite()), "bt={bt} mixed={mixed}");
            assert!(ts_out.iter().any(|&x| x != 0.0), "bt={bt} mixed={mixed}");
            assert_eq!(fr.hybrid_blc[0], 1, "bt={bt} mixed={mixed}");
        }
    }

    fn seven_clip(_band: &[f32], _fr: &mut Mpg123Handle) -> i32 {
        7
    }

    /// Тот же LSF-нулевой кадр, что в do_layer3_short_block_maxb0
    /// (maxb=0, hybrid_out нулевой, synth-цикл всё равно идёт 18 раз).
    fn lsf_zero_frame_handle() -> (Mpg123Handle, Layer3Tables) {
        let t = init_layer3();
        let mut fr = handle_with_zeros(1024);
        fr.lsf = 1;
        fr.stereo = 1;
        fr.single = SINGLE_STEREO;
        fr.sampling_frequency = 0;
        fr.framesize = 100;
        fr.ssize = 32;
        fr.down_sample_sblimit = 0;
        init_layer3_stuff(&mut fr);
        let bits: [(u32, i32); 16] = [
            (0, 8), (0, 1), (0, 12), (0, 9), (0, 8), (0, 9),
            (1, 1), (2, 2), (0, 1), (0, 5), (0, 5), (0, 3),
            (0, 3), (0, 3), (0, 1), (0, 1),
        ];
        let mut acc: u32 = 0;
        let mut nbits: i32 = 0;
        let mut bi = 0usize;
        for &(val, n) in &bits {
            acc = (acc << n) | val;
            nbits += n;
            while nbits >= 8 {
                nbits -= 8;
                fr.bsbuf[bi] = (acc >> nbits) as u8;
                bi += 1;
            }
        }
        if nbits > 0 {
            fr.bsbuf[bi] = (acc << (8 - nbits)) as u8;
        }
        (fr, t)
    }

    #[test]
    fn synth_b067_installed_runs_in_do_layer3() {
        let (mut fr, t) = lsf_zero_frame_handle();
        assert!(fr.synth_handle.is_none());
        assert_eq!(install_synth_b067(&mut fr), 0);
        {
            let sh = fr.synth_handle.as_deref().expect("synth_handle установлен");
            assert!(sh.synth_mono.is_some() && sh.synth_stereo.is_some());
            assert!(sh.decwin.iter().any(|&v| v != 0.0), "make_decode_tables заполнил decwin");
        }
        // stereo=1 -> single форсится в SINGLE_LEFT -> mono-ветка (m2s в B067),
        // 18 вызовов по 64 сэмпла * 2 байта.
        let clip = do_layer3(&mut fr, &t);
        assert_eq!(clip, 0);
        let sh = fr.synth_handle.as_deref().unwrap();
        assert_eq!(sh.buffer_fill, 18 * 128);
        assert!(sh.buffer_samples().iter().all(|&s| s == 0));
    }

    #[test]
    fn synth_callback_takes_precedence_over_b067() {
        let (mut fr, t) = lsf_zero_frame_handle();
        assert_eq!(install_synth_b067(&mut fr), 0);
        fr.synth_mono = Some(seven_clip);
        let clip = do_layer3(&mut fr, &t);
        assert_eq!(clip, 18 * 7);
        // B067 при этом не дёргался.
        assert_eq!(fr.synth_handle.as_deref().unwrap().buffer_fill, 0);
    }
}
