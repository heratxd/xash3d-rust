//! Порт `engine/common/imagelib/img_quant.c` — квантователь цвета на 256 цветов.
//!
//! ВНИМАНИЕ: в C это НЕ popularity и НЕ median-cut, а нейросетевой
//! квантователь Antony Dekker (NeuQuant): сеть из 256 нейронов учится на
//! пикселях картинки (`contest`/`altersingle`/`alterneigh`/`learn`),
//! затем `unbiasnet`+`inxbuild` строят палитру и быстрый поиск индекса.
//! Порт повторяет C-алгоритм и целочисленную арифметику 1:1.
//!
//! C-глобалы (`thepicture`, `network`, `netindex`, `bias`, `freq`,
//! `radpower`, `alphadec`, глобальный `image` из imagelib) заменены
//! состоянием [`Quantizer`] и параметрами. Память пула `host.imagepool`
//! (`Mem_Alloc`/`Mem_Realloc`) заменена `Vec`. Сайд-эффект
//! `Image_CopyParms` (копирование parms в глобальный `image`) не
//! воспроизводится — глобального состояния здесь нет.
//!
//! Отклонения от C — только там, где C имел UB/крэш (задокументированы
//! у мест): деление на ноль при `delta == 0` на картинках < 100
//! сэмплируемых пикселей, `p += step` при `step >= lengthcount`,
//! чтение за концом буфера, `contest` без победителя (`bestpos == -1`).

// ========================================================================
// Константы из img_quant.c
// ========================================================================

/// Число цветов / нейронов (`netsize`).
pub const NETSIZE: usize = 256;
pub const PRIME1: i32 = 499;
pub const PRIME2: i32 = 491;
pub const PRIME3: i32 = 487;
pub const PRIME4: i32 = 503;
/// Минимум байт входной картинки (`minpicturebytes`), в C не используется.
pub const MINPICTUREBYTES: i32 = 3 * PRIME4;
/// `maxnetpos`.
pub const MAXNETPOS: i32 = (NETSIZE - 1) as i32;
/// Bias цветовых значений (`netbiasshift`).
pub const NETBIASSHIFT: i32 = 4;
/// Число циклов обучения (`ncycles`).
pub const NCYCLES: i32 = 100;

pub const INTBIASSHIFT: i32 = 16;
pub const INTBIAS: i32 = 1 << INTBIASSHIFT;
pub const GAMMASHIFT: i32 = 10;
pub const GAMMA: i32 = 1 << GAMMASHIFT;
pub const BETASHIFT: i32 = 10;
pub const BETA: i32 = INTBIAS >> BETASHIFT;
pub const BETAGAMMA: i32 = INTBIAS << (GAMMASHIFT - BETASHIFT);

pub const INITRAD: i32 = (NETSIZE >> 3) as i32; // 32
pub const RADIUSBIASSHIFT: i32 = 6;
pub const RADIUSBIAS: i32 = 1 << RADIUSBIASSHIFT;
pub const INITRADIUS: i32 = INITRAD * RADIUSBIAS;
pub const RADIUSDEC: i32 = 30;

pub const ALPHABIASSHIFT: i32 = 10;
/// C-имя: `initalpha`.
pub const INITALPHA: i32 = 1 << ALPHABIASSHIFT;

pub const RADBIASSHIFT: i32 = 8;
pub const RADBIAS: i32 = 1 << RADBIASSHIFT;
pub const ALPHARADBSHIFT: i32 = ALPHABIASSHIFT + RADBIASSHIFT;
pub const ALPHARADBIAS: i32 = 1 << ALPHARADBSHIFT;

/// Фиксированный samplefac в `Image_Quantize` (`initnet(..., 10)`).
pub const SAMPLEFAC_DEFAULT: i32 = 10;

// ========================================================================
// DEDUP-типы imagelib/common (канонические определения — в C-хедерах)
// ========================================================================

/// DEDUP: `pixformat_t` из `common.h`, дискриминанты совпадают.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PixFormat {
    Unknown = 0,
    Indexed24 = 1,
    Indexed32 = 2,
    Rgba32 = 3,
    Bgra32 = 4,
    Rgb24 = 5,
    Bgr24 = 6,
    Dxt1 = 7,
    Dxt3 = 8,
    Dxt5 = 9,
    TotalCount = 10,
}

impl PixFormat {
    pub fn from_raw(v: u32) -> Option<Self> {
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
            10 => Self::TotalCount,
            _ => return None,
        })
    }

    /// Байт/пиксель по таблице `PFDesc` (`img_main.c`).
    pub fn bpp(self) -> i32 {
        let idx = self as u32;
        if (idx as usize) < PF_DESC.len() {
            PF_DESC[idx as usize].bpp
        } else {
            0
        }
    }

    pub fn is_indexed(self) -> bool {
        matches!(self, Self::Indexed24 | Self::Indexed32)
    }
}

/// DEDUP: `bpc_desc_t` из `common.h` (подмножество полей + `bpp`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BpcDesc {
    pub format: PixFormat,
    pub name: &'static str,
    pub gl_format: u32,
    pub bpp: i32,
}

/// DEDUP: таблица `PFDesc` из `img_main.c` (10 записей).
pub const PF_DESC: [BpcDesc; 10] = [
    BpcDesc { format: PixFormat::Unknown, name: "raw", gl_format: 0x1908, bpp: 0 },
    BpcDesc { format: PixFormat::Indexed24, name: "pal 24", gl_format: 0x1908, bpp: 1 },
    BpcDesc { format: PixFormat::Indexed32, name: "pal 32", gl_format: 0x1908, bpp: 1 },
    BpcDesc { format: PixFormat::Rgba32, name: "RGBA 32", gl_format: 0x1908, bpp: 4 },
    BpcDesc { format: PixFormat::Bgra32, name: "BGRA 32", gl_format: 0x80E1, bpp: 4 },
    BpcDesc { format: PixFormat::Rgb24, name: "RGB 24", gl_format: 0x1908, bpp: 3 },
    BpcDesc { format: PixFormat::Bgr24, name: "BGR 24", gl_format: 0x80E0, bpp: 3 },
    BpcDesc { format: PixFormat::Dxt1, name: "DXT 1", gl_format: 0x83F1, bpp: 4 },
    BpcDesc { format: PixFormat::Dxt3, name: "DXT 3", gl_format: 0x83F2, bpp: 4 },
    BpcDesc { format: PixFormat::Dxt5, name: "DXT 5", gl_format: 0x83F3, bpp: 4 },
];

/// DEDUP: минимальное подмножество `rgbdata_t` из `common.h` (поля, нужные
/// этому файлу: `width`/`height`/`type`/`palette`/`buffer`/`size`;
/// остальные поля сохранены для совместимости layouts, но квантователем
/// не читаются). В C `palette`/`buffer` — указатели пула, здесь — `Vec`;
/// поле `type` -> `typ`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RgbData {
    pub width: u16,
    pub height: u16,
    pub depth: u16,
    pub typ: PixFormat,
    pub flags: u32,
    pub encode: u16,
    pub num_mips: u8,
    pub palette: Vec<u8>,
    pub buffer: Vec<u8>,
    pub fog_params: [u8; 4],
    pub size: usize,
}

impl RgbData {
    pub fn new(width: u16, height: u16, typ: PixFormat, buffer: Vec<u8>) -> Self {
        let size = buffer.len();
        Self {
            width,
            height,
            depth: 0,
            typ,
            flags: 0,
            encode: 0,
            num_mips: 0,
            palette: Vec::new(),
            buffer,
            fog_params: [0; 4],
            size,
        }
    }

    pub fn pixel_count(&self) -> usize {
        self.width as usize * self.height as usize
    }
}

// ========================================================================
// Ошибки (в C все эти случаи — краш/UB или молчаливое чтение за буфером)
// ========================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuantError {
    /// `bpp == 0` (`PF_UNKNOWN`/`PF_TOTALCOUNT`) или `bpp < 3` для сырого буфера.
    UnsupportedBpp(i32),
    /// Формат с нулевым bpp в `image_quantize`.
    UnsupportedPixelFormat(PixFormat),
    /// `samplefac <= 0`.
    InvalidSampleFactor(i32),
    /// Буфер короче, чем `width*height*bpp`.
    BufferTooSmall { needed: usize, actual: usize },
    /// Переполнение `width*height*bpp`.
    DimensionsOverflow,
}

impl std::fmt::Display for QuantError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedBpp(b) => write!(f, "unsupported bpp {b}"),
            Self::UnsupportedPixelFormat(t) => write!(f, "unsupported pixel format {t:?}"),
            Self::InvalidSampleFactor(s) => write!(f, "invalid sample factor {s}"),
            Self::BufferTooSmall { needed, actual } => {
                write!(f, "buffer too small: need {needed} bytes, got {actual}")
            }
            Self::DimensionsOverflow => write!(f, "dimensions overflow"),
        }
    }
}
impl std::error::Error for QuantError {}

/// Результат квантования сырого буфера.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuantizedImage {
    /// 768 байт: 256 цветов RGB в порядке нейронов (до сортировки `inxbuild`).
    pub palette: Vec<u8>,
    /// По одному индексу цвета на пиксель.
    pub indices: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

impl QuantizedImage {
    pub fn palette_rgb(&self, index: usize) -> [u8; 3] {
        let b = index * 3;
        [self.palette[b], self.palette[b + 1], self.palette[b + 2]]
    }
}

// ========================================================================
// Quantizer — замена C-статиков img_quant.c
// ========================================================================

/// Состояние нейросети Dekker. Публичные поля повторяют C-глобалы
/// (`network`, `netindex`, `bias`, `freq`, `radpower`, `alphadec`);
/// `network[i] = [r, g, b, original_index]` в biased-шкале до `unbiasnet`.
pub struct Quantizer<'a> {
    /// Входная картинка (`thepicture`), длина = `lengthcount`.
    pub picture: &'a [u8],
    pub lengthcount: i32,
    pub samplefac: i32,
    /// Байт на пиксель входа (`image.bpp`/`PFDesc[type].bpp` в C).
    pub bpp: i32,
    pub network: [[i32; 4]; NETSIZE],
    pub netindex: [i32; NETSIZE],
    pub bias: [i32; NETSIZE],
    pub freq: [i32; NETSIZE],
    pub radpower: [i32; INITRAD as usize],
    pub alphadec: i32,
}

type Neuron = [i32; 4];

#[inline]
fn byte_at(picture: &[u8], index: usize) -> i32 {
    // В C при обрезанном/некратном буфере это чтение за концом (UB);
    // здесь отсутствующий байт читается как 0 (на валидном входе — без изменений).
    picture.get(index).copied().unwrap_or(0) as i32
}

#[inline]
fn alter_neuron(n: &mut Neuron, a: i32, r: i32, g: i32, b: i32, divisor: i32) {
    n[0] -= (a * (n[0] - r)) / divisor;
    n[1] -= (a * (n[1] - g)) / divisor;
    n[2] -= (a * (n[2] - b)) / divisor;
}

impl<'a> Quantizer<'a> {
    /// C: `initnet(thepic, len, sample)`. `len` в C передаётся отдельно и
    /// должен совпадать с длиной картинки; здесь длина берётся из среза.
    pub fn initnet(picture: &'a [u8], samplefac: i32, bpp: i32) -> Self {
        let mut q = Self {
            picture,
            lengthcount: picture.len() as i32,
            samplefac,
            bpp,
            network: [[0; 4]; NETSIZE],
            netindex: [0; NETSIZE],
            bias: [0; NETSIZE],
            freq: [0; NETSIZE],
            radpower: [0; INITRAD as usize],
            alphadec: 0,
        };
        for (i, p) in q.network.iter_mut().enumerate() {
            let v = ((i as i32) << (NETBIASSHIFT + 8)) / NETSIZE as i32;
            p[0] = v;
            p[1] = v;
            p[2] = v;
            q.freq[i] = INTBIAS / NETSIZE as i32;
            q.bias[i] = 0;
        }
        q
    }

    /// Алиас конструктора.
    pub fn new(picture: &'a [u8], samplefac: i32, bpp: i32) -> Self {
        Self::initnet(picture, samplefac, bpp)
    }

    /// C: `unbiasnet()` — округление `+8 >>4`, кламп только сверху 255,
    /// позиция `i` пишется в `network[i][3]`.
    pub fn unbiasnet(&mut self) {
        for i in 0..NETSIZE {
            for j in 0..3 {
                let mut temp = (self.network[i][j] + (1 << (NETBIASSHIFT - 1))) >> NETBIASSHIFT;
                if temp > 255 {
                    temp = 255;
                }
                self.network[i][j] = temp;
            }
            self.network[i][3] = i as i32;
        }
    }

    /// C: `inxbuild()` — сортировка сети по зелёному (`network[][1]`) и
    /// построение `netindex[0..255]` (селективная сортировка 1:1 с C).
    pub fn inxbuild(&mut self) {
        let mut previouscol: i32 = 0;
        let mut startpos: i32 = 0;

        for i in 0..NETSIZE as i32 {
            let mut smallpos = i;
            let mut smallval = self.network[i as usize][1];

            for j in (i + 1)..NETSIZE as i32 {
                let v = self.network[j as usize][1];
                if v < smallval {
                    smallpos = j;
                    smallval = v;
                }
            }

            if i != smallpos {
                self.network.swap(i as usize, smallpos as usize);
            }

            if smallval != previouscol {
                self.netindex[previouscol as usize] = (startpos + i) >> 1;
                for j in (previouscol + 1)..smallval {
                    self.netindex[j as usize] = i;
                }
                previouscol = smallval;
                startpos = i;
            }
        }

        self.netindex[previouscol as usize] = (startpos + MAXNETPOS) >> 1;
        for j in (previouscol + 1)..256 {
            self.netindex[j as usize] = MAXNETPOS;
        }
    }

    /// C: `inxsearch(r, g, b)` по unbiased-сети; возвращает исходный
    /// индекс нейрона (`network[][3]`) или -1.
    /// Отклонение: `g` вне 0..255 даёт -1 вместо UB-индексации (в C сюда
    /// всегда приходил байт буфера).
    pub fn inxsearch(&self, r: i32, g: i32, b: i32) -> i32 {
        if !(0..256).contains(&g) {
            return -1;
        }
        let mut bestd: i32 = 1000;
        let mut best: i32 = -1;
        let mut i: i32 = self.netindex[g as usize];
        let mut j: i32 = i - 1;

        while i < NETSIZE as i32 || j >= 0 {
            if i < NETSIZE as i32 && i >= 0 {
                let p = self.network[i as usize];
                let mut dist = p[1] - g;
                if dist >= bestd {
                    i = NETSIZE as i32;
                } else {
                    i += 1;
                    if dist < 0 {
                        dist = -dist;
                    }
                    let mut a = p[2] - b;
                    if a < 0 {
                        a = -a;
                    }
                    dist += a;
                    if dist < bestd {
                        a = p[0] - r;
                        if a < 0 {
                            a = -a;
                        }
                        dist += a;
                        if dist < bestd {
                            bestd = dist;
                            best = p[3];
                        }
                    }
                }
            }

            if j >= 0 {
                let p = self.network[j as usize];
                let mut dist = g - p[1];
                if dist >= bestd {
                    j = -1;
                } else {
                    j -= 1;
                    if dist < 0 {
                        dist = -dist;
                    }
                    let mut a = p[2] - b;
                    if a < 0 {
                        a = -a;
                    }
                    dist += a;
                    if dist < bestd {
                        a = p[0] - r;
                        if a < 0 {
                            a = -a;
                        }
                        dist += a;
                        if dist < bestd {
                            bestd = dist;
                            best = p[3];
                        }
                    }
                }
            }
        }

        best
    }

    /// C: `contest(r, g, b)` по biased-сети. Находит ближайший нейрон,
    /// обновляет `freq`/`bias` всех нейронов и победителя, возвращает
    /// позицию лучшего по `dist - bias`.
    pub fn contest(&mut self, r: i32, g: i32, b: i32) -> i32 {
        let mut bestd: i32 = i32::MAX; // C: ~(1U<<31)
        let mut bestbiasd: i32 = bestd;
        let mut bestpos: i32 = -1;
        let mut bestbiaspos: i32 = -1;

        for i in 0..NETSIZE {
            let n = self.network[i];
            let mut dist = (n[2] - b).abs();
            dist += (n[1] - g).abs();
            dist += (n[0] - r).abs();

            if dist < bestd {
                bestd = dist;
                bestpos = i as i32;
            }

            let biasdist = dist - (self.bias[i] >> (INTBIASSHIFT - NETBIASSHIFT));
            if biasdist < bestbiasd {
                bestbiasd = biasdist;
                bestbiaspos = i as i32;
            }

            let betafreq = self.freq[i] >> BETASHIFT;
            self.freq[i] -= betafreq;
            self.bias[i] += betafreq << GAMMASHIFT;
        }

        // В C при bestpos==-1 здесь UB; на валидной сети победитель всегда есть.
        if bestpos >= 0 {
            self.freq[bestpos as usize] += BETA;
            self.bias[bestpos as usize] -= BETAGAMMA;
        }

        bestbiaspos
    }

    /// C: `altersingle(alpha, i, r, g, b)`.
    pub fn altersingle(&mut self, alpha: i32, i: i32, r: i32, g: i32, b: i32) {
        if !(0..NETSIZE as i32).contains(&i) {
            return; // в C — UB за границами сети
        }
        let n = &mut self.network[i as usize];
        alter_neuron(n, alpha, r, g, b, INITALPHA);
    }

    /// C: `alterneigh(rad, i, r, g, b)`. Сохранён C-порядок обхода:
    /// указатель `radpower` прединкрементируется на каждой итерации
    /// (первая итерация читает `radpower[1]`, `radpower[0]` не используется).
    pub fn alterneigh(&mut self, rad: i32, i: i32, r: i32, g: i32, b: i32) {
        let mut lo = i - rad;
        if lo < -1 {
            lo = -1;
        }
        let mut hi = i + rad;
        if hi > NETSIZE as i32 {
            hi = NETSIZE as i32;
        }

        let mut j = i + 1;
        let mut k = i - 1;
        let mut q: usize = 0;

        while j < hi || k > lo {
            q += 1; // C: *(++q)
            let a = self.radpower.get(q).copied().unwrap_or(0);
            if j < hi && (0..NETSIZE as i32).contains(&j) {
                let n = &mut self.network[j as usize];
                alter_neuron(n, a, r, g, b, ALPHARADBIAS);
                j += 1;
            }
            if k > lo && (0..NETSIZE as i32).contains(&k) {
                let n = &mut self.network[k as usize];
                alter_neuron(n, a, r, g, b, ALPHARADBIAS);
                k -= 1;
            }
        }
    }

    fn rebuild_radpower(&mut self, alpha: i32, rad: i32) {
        if rad <= 0 {
            return; // C: цикл по 0..rad не выполняется (деления нет)
        }
        let limit = rad.min(INITRAD);
        for j in 0..limit {
            self.radpower[j as usize] =
                alpha * (((rad * rad - j * j) * RADBIAS) / (rad * rad));
        }
    }

    /// C: `learn()`. Главный цикл обучения: сэмплирование пикселей
    /// с шагом `prime` (выбор простого числа по образцу из C), `contest`,
    /// сдвигwinner+соседей, затухание `alpha`/`radius` каждые `delta` шагов.
    pub fn learn(&mut self) {
        // samplefac/bpp<=0 в C — деление на ноль (UB); здесь клампим к 1.
        let samplefac = self.samplefac.max(1);
        let bpp = self.bpp.max(1);
        self.alphadec = 30 + ((samplefac - 1) / 3);

        let picture = self.picture;
        let lengthcount = self.lengthcount.max(0);
        let samplepixels = if lengthcount == 0 {
            0
        } else {
            lengthcount / (bpp * samplefac)
        };
        let delta = samplepixels / NCYCLES;
        let mut alpha = INITALPHA;
        let mut radius = INITRADIUS;

        let mut rad = radius >> RADIUSBIASSHIFT;
        if rad <= 1 {
            rad = 0;
        }
        self.rebuild_radpower(alpha, rad);

        let step: i32 = if lengthcount % PRIME1 != 0 {
            bpp * PRIME1
        } else if lengthcount % PRIME2 != 0 {
            bpp * PRIME2
        } else if lengthcount % PRIME3 != 0 {
            bpp * PRIME3
        } else {
            bpp * PRIME4
        };

        let mut offset: usize = 0;
        let mut i: i32 = 0;
        while i < samplepixels {
            let r = byte_at(picture, offset) << NETBIASSHIFT;
            let g = byte_at(picture, offset + 1) << NETBIASSHIFT;
            let b = byte_at(picture, offset + 2) << NETBIASSHIFT;

            let j = self.contest(r, g, b);
            self.altersingle(alpha, j, r, g, b);
            if rad != 0 {
                self.alterneigh(rad, j, r, g, b);
            }

            // C: p += step; if (p >= lim) p -= lengthcount; (один раз).
            // Модуль эквивалентен при step < lengthcount и безопасен при
            // step >= lengthcount, где C уходил за буфер.
            if lengthcount > 0 {
                offset = (offset + step as usize) % lengthcount as usize;
            }

            i += 1;
            // C: if (i % delta == 0) — при delta==0 в C деление на ноль.
            if delta > 0 && i % delta == 0 {
                alpha -= alpha / self.alphadec;
                radius -= radius / RADIUSDEC;
                rad = radius >> RADIUSBIASSHIFT;
                if rad <= 1 {
                    rad = 0;
                }
                self.rebuild_radpower(alpha, rad);
            }
        }
    }

    /// Палитра 256x3 из текущей сети. В C вызывается после `unbiasnet`
    /// и ДО `inxbuild`, поэтому порядок — исходный порядок нейронов.
    /// `(value as u8)` повторяет C-приведение `int -> byte`.
    pub fn palette_bytes(&self) -> [u8; NETSIZE * 3] {
        let mut palette = [0u8; NETSIZE * 3];
        for i in 0..NETSIZE {
            palette[i * 3] = self.network[i][0] as u8;
            palette[i * 3 + 1] = self.network[i][1] as u8;
            palette[i * 3 + 2] = self.network[i][2] as u8;
        }
        palette
    }

    pub fn network_color(&self, i: usize) -> [i32; 4] {
        self.network[i]
    }

    pub fn netindex_at(&self, g: usize) -> i32 {
        self.netindex[g]
    }
}

// ========================================================================
// Высокий уровень: Image_Quantize и квантование сырого буфера
// ========================================================================

fn quantize_core(picture: &[u8], pixels: usize, bpp: i32, samplefac: i32) -> QuantizedImage {
    let mut q = Quantizer::initnet(picture, samplefac, bpp);
    q.learn();
    q.unbiasnet();
    let palette = q.palette_bytes().to_vec();
    q.inxbuild();

    let mut indices = Vec::with_capacity(pixels);
    let stride = bpp as usize;
    for i in 0..pixels {
        let base = i * stride;
        let r = byte_at(picture, base);
        let g = byte_at(picture, base + 1);
        let b = byte_at(picture, base + 2);
        indices.push(q.inxsearch(r, g, b) as u8);
    }

    QuantizedImage { palette, indices, width: 0, height: 0 }
}

/// Квантование сырого буфера с заданным samplefac (C-`Image_Quantize`
/// использует 10). Каналы кадра берутся как `[0]=r, [1]=g, [2]=b`
/// независимо от формата — как в C, без свопа каналов для BGR/BGRA.
pub fn quantize_buffer_with_samplefac(
    buffer: &[u8],
    width: u32,
    height: u32,
    bpp: i32,
    samplefac: i32,
) -> Result<QuantizedImage, QuantError> {
    if samplefac <= 0 {
        return Err(QuantError::InvalidSampleFactor(samplefac));
    }
    if bpp < 3 {
        return Err(QuantError::UnsupportedBpp(bpp));
    }
    let pixels = (width as usize)
        .checked_mul(height as usize)
        .ok_or(QuantError::DimensionsOverflow)?;
    let needed = pixels
        .checked_mul(bpp as usize)
        .ok_or(QuantError::DimensionsOverflow)?;
    if buffer.len() < needed {
        return Err(QuantError::BufferTooSmall { needed, actual: buffer.len() });
    }

    let mut out = quantize_core(&buffer[..needed], pixels, bpp, samplefac);
    out.width = width;
    out.height = height;
    Ok(out)
}

/// `quantize_buffer` с C-фиксом `Image_Quantize` (samplefac = 10).
pub fn quantize_buffer(
    buffer: &[u8],
    width: u32,
    height: u32,
    bpp: i32,
) -> Result<QuantizedImage, QuantError> {
    quantize_buffer_with_samplefac(buffer, width, height, bpp, SAMPLEFAC_DEFAULT)
}

/// C: `Image_Quantize(pic)`. Если картинка уже индексированная
/// (`PF_INDEXED_24`/`PF_INDEXED_32`) — no-op, как ранний выход в C.
/// Иначе: палитра в `pic.palette`, буфер заменяется индексами (длина
/// `width*height`), `type = PF_INDEXED_24`, `size = width*height`.
/// Отклонения: `bpp == 0` и обрезанный буфер дают `Err` вместо крэша C;
/// на вход берётся ровно `width*height*bpp` байт (в C — `pic->size`,
/// который для валидной картинки равен тому же).
pub fn image_quantize(pic: &mut RgbData) -> Result<(), QuantError> {
    if pic.typ.is_indexed() {
        return Ok(());
    }
    let bpp = pic.typ.bpp();
    if bpp == 0 {
        return Err(QuantError::UnsupportedPixelFormat(pic.typ));
    }
    let pixels = pic.pixel_count();
    let needed = pixels
        .checked_mul(bpp as usize)
        .ok_or(QuantError::DimensionsOverflow)?;
    if pic.buffer.len() < needed {
        return Err(QuantError::BufferTooSmall { needed, actual: pic.buffer.len() });
    }

    let out = quantize_core(&pic.buffer[..needed], pixels, bpp, SAMPLEFAC_DEFAULT);
    pic.palette = out.palette;
    pic.buffer = out.indices;
    pic.typ = PixFormat::Indexed24;
    pic.size = pixels;
    Ok(())
}

// ========================================================================
// Тесты (детерминированные, тривиальные инварианты/точные значения C)
// ========================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh_q() -> Quantizer<'static> {
        Quantizer::initnet(&[0u8; 3], 10, 3)
    }

    #[test]
    fn constants_and_pfdesc_bpp() {
        assert_eq!(NETSIZE, 256);
        assert_eq!(MAXNETPOS, 255);
        assert_eq!(MINPICTUREBYTES, 1509);
        assert_eq!(INTBIAS, 65536);
        assert_eq!(BETA, 64);
        assert_eq!(BETAGAMMA, 65536);
        assert_eq!(INITRAD, 32);
        assert_eq!(INITRADIUS, 2048);
        assert_eq!(INITRAD * RADIUSBIAS, INITRADIUS);
        assert_eq!(INIT_ALPHAPATH(), 1024);
        assert_eq!(ALPHARADBIAS, 262144);
        assert_eq!(SAMPLEFAC_DEFAULT, 10);

        assert_eq!(PixFormat::Unknown as u32, 0);
        assert_eq!(PixFormat::Indexed24 as u32, 1);
        assert_eq!(PixFormat::Rgb24 as u32, 5);
        assert_eq!(PixFormat::Dxt5 as u32, 9);
        assert_eq!(PF_DESC.len(), 10);
        assert_eq!(PF_DESC[0].bpp, 0);
        assert_eq!(PF_DESC[1].bpp, 1);
        assert_eq!(PF_DESC[3].bpp, 4);
        assert_eq!(PF_DESC[5].name, "RGB 24");
        assert_eq!(PF_DESC[5].bpp, 3);
        assert_eq!(PF_DESC[5].format, PixFormat::Rgb24);
        assert_eq!(PixFormat::Rgb24.bpp(), 3);
        assert_eq!(PixFormat::Rgba32.bpp(), 4);
        assert_eq!(PixFormat::Unknown.bpp(), 0);
        assert!(PixFormat::Indexed32.is_indexed());
        assert!(!PixFormat::Rgb24.is_indexed());
        assert_eq!(PixFormat::from_raw(5), Some(PixFormat::Rgb24));
        assert_eq!(PixFormat::from_raw(11), None);
    }

    fn INIT_ALPHAPATH() -> i32 {
        INITALPHA
    }

    #[test]
    fn initnet_gradient_freq_bias() {
        let q = fresh_q();
        // (i << 12) / 256 == i * 16
        assert_eq!(q.network[0], [0, 0, 0, 0]);
        assert_eq!(q.network[1][0], 16);
        assert_eq!(q.network[128][1], 2048);
        assert_eq!(q.network[255], [4080, 4080, 4080, 0]);
        assert!(q.freq.iter().all(|&f| f == 256)); // INTBIAS/256
        assert!(q.bias.iter().all(|&b| b == 0));
        assert_eq!(q.lengthcount, 3);
        assert_eq!(q.samplefac, 10);
        assert_eq!(q.bpp, 3);
    }

    #[test]
    fn unbias_rounds_and_clamps_upper_only() {
        let mut q = fresh_q();
        q.unbiasnet();
        // (16*i + 8) >> 4 == i для свежей сети
        for i in 0..NETSIZE {
            assert_eq!(q.network[i][0], i as i32);
            assert_eq!(q.network[i][1], i as i32);
            assert_eq!(q.network[i][2], i as i32);
            assert_eq!(q.network[i][3], i as i32);
        }

        let mut q = fresh_q();
        q.network[0] = [100_000, -100, 4080, 77];
        q.unbiasnet();
        assert_eq!(q.network[0][0], 255); // кламп сверху
        assert_eq!(q.network[0][1], -6); // (-100 + 8) >> 4, нижнего клампа в C нет
        assert_eq!(q.network[0][2], 255); // (4080+8)>>4 == 255
        assert_eq!(q.network[0][3], 0); // перезаписывается позицией
    }

    #[test]
    fn inxbuild_sorts_by_green_and_inxsearch_exact() {
        let mut q = fresh_q();
        for i in 0..NETSIZE {
            q.network[i] = [i as i32, (255 - i) as i32, i as i32, i as i32];
        }
        q.inxbuild();
        // сортировка по green по возрастанию обращает порядок
        assert_eq!(q.network[0], [255, 0, 255, 255]);
        assert_eq!(q.network[255], [0, 255, 0, 0]);
        assert_eq!(q.netindex[0], 0);
        assert_eq!(q.netindex[128], 128);
        assert_eq!(q.netindex[255], 255);
        // точное попадание в цвет нейрона
        assert_eq!(q.inxsearch(255, 0, 255), 255);
        assert_eq!(q.inxsearch(0, 255, 0), 0);
        assert_eq!(q.inxsearch(200, 55, 200), 200);
    }

    #[test]
    fn inxsearch_fresh_gray_and_out_of_range_green() {
        let mut q = fresh_q();
        q.unbiasnet();
        let palette = q.palette_bytes();
        assert_eq!(palette.len(), 768);
        assert_eq!(palette[7 * 3], 7);
        assert_eq!(palette[255 * 3 + 2], 255);

        q.inxbuild();
        assert_eq!(q.inxsearch(0, 0, 0), 0);
        assert_eq!(q.inxsearch(7, 7, 7), 7);
        assert_eq!(q.inxsearch(255, 255, 255), 255);
        assert_eq!(q.inxsearch(1, 300, 1), -1); // g вне байта: -1 вместо UB
        assert_eq!(q.inxsearch(1, -1, 1), -1);
    }

    #[test]
    fn contest_updates_freq_bias_and_returns_best_bias() {
        let mut q = fresh_q();
        // biased-цвет нейрона 0 — нули
        let best = q.contest(0, 0, 0);
        assert_eq!(best, 0);
        // freq: 256 - (256>>10 == 0) + BETA(64) = 320 у победителя
        assert_eq!(q.freq[0], 320);
        assert_eq!(q.bias[0], -BETAGAMMA);
        assert_eq!(q.freq[1], 256);
        assert_eq!(q.bias[1], 0);
        assert_eq!(q.freq[255], 256);

        let mut q = fresh_q();
        // biased-цвет нейрона 128: 128*16 == 2048 по всем каналам
        let best = q.contest(2048, 2048, 2048);
        assert_eq!(best, 128);
        assert_eq!(q.freq[128], 320);
        assert_eq!(q.bias[128], -65536);
        assert_eq!(q.freq[0], 256);
    }

    #[test]
    fn altersingle_half_and_full_alpha() {
        let mut q = fresh_q();
        q.network[5] = [0, 0, 0, 5];
        q.altersingle(INITALPHA, 5, 160, 320, 480); // полный alpha: точно в цель
        assert_eq!(q.network[5], [160, 320, 480, 5]);

        q.network[6] = [0, 0, 0, 6];
        q.altersingle(INITALPHA / 2, 6, 160, 320, 480); // 512/1024: половина пути
        assert_eq!(q.network[6], [80, 160, 240, 6]);

        // выход за сеть — no-op (в C UB)
        q.altersingle(INITALPHA, -1, 0, 0, 0);
        q.altersingle(INITALPHA, 256, 0, 0, 0);
    }

    #[test]
    fn alterneigh_moves_only_neighbors_within_radius() {
        let mut q = fresh_q();
        for idx in [126usize, 127, 128, 129, 130] {
            q.network[idx] = [100, 100, 100, idx as i32];
        }
        // первая итерация читает radpower[1] (C: *(++q))
        q.radpower[1] = ALPHARADBIAS; // полный сдвиг соседа в цель
        q.radpower[2] = ALPHARADBIAS;
        q.alterneigh(2, 128, 16, 32, 48);

        assert_eq!(q.network[127], [16, 32, 48, 127]);
        assert_eq!(q.network[129], [16, 32, 48, 129]);
        assert_eq!(q.network[128], [100, 100, 100, 128]); // центр не трогается
        assert_eq!(q.network[126], [100, 100, 100, 126]); // за радиусом
        assert_eq!(q.network[130], [100, 100, 100, 130]);
    }

    fn solid_rgb(w: usize, h: usize, rgb: [u8; 3]) -> Vec<u8> {
        let mut buf = Vec::with_capacity(w * h * 3);
        for _ in 0..w * h {
            buf.extend_from_slice(&rgb);
        }
        buf
    }

    fn palette_has_close(q: &QuantizedImage, rgb: [u8; 3], tol: u8) -> bool {
        (0..NETSIZE).any(|i| {
            let c = q.palette_rgb(i);
            c.iter().zip(rgb.iter()).all(|(&a, &b)| a.abs_diff(b) <= tol)
        })
    }

    #[test]
    fn quantize_buffer_uniform_color() {
        let buf = solid_rgb(128, 128, [200, 30, 60]);
        let out = quantize_buffer(&buf, 128, 128, 3).unwrap();
        assert_eq!(out.palette.len(), 768);
        assert_eq!(out.indices.len(), 128 * 128);
        assert_eq!(out.width, 128);
        // одинаковые входные пиксели — гарантированно один индекс
        assert!(out.indices.iter().all(|&v| v == out.indices[0]));
        // сеть выучилась: где-то в палитре цвет около цели
        assert!(palette_has_close(&out, [200, 30, 60], 32));
        let idx = out.indices[0] as usize;
        let c = out.palette_rgb(idx);
        assert!(c.iter().zip([200u8, 30, 60].iter()).all(|(&a, &b)| a.abs_diff(b) <= 32));
    }

    #[test]
    fn quantize_buffer_rgba_ignores_alpha_channel() {
        let mut buf = Vec::with_capacity(32 * 32 * 4);
        for _ in 0..32 * 32 {
            buf.extend_from_slice(&[200, 30, 60, 99]);
        }
        let out = quantize_buffer(&buf, 32, 32, 4).unwrap();
        assert_eq!(out.indices.len(), 32 * 32);
        assert!(out.indices.iter().all(|&v| v == out.indices[0]));
        assert!(palette_has_close(&out, [200, 30, 60], 32));
    }

    #[test]
    fn quantize_buffer_rejects_bad_inputs() {
        let buf = vec![0u8; 48];
        assert_eq!(
            quantize_buffer(&buf, 4, 4, 2),
            Err(QuantError::UnsupportedBpp(2))
        );
        assert_eq!(
            quantize_buffer(&buf[..47], 4, 4, 3),
            Err(QuantError::BufferTooSmall { needed: 48, actual: 47 })
        );
        assert_eq!(
            quantize_buffer_with_samplefac(&buf, 4, 4, 3, 0),
            Err(QuantError::InvalidSampleFactor(0))
        );
        // u32::MAX * 2 * 3 укладывается в 64-битный usize: переполнения нет,
        // needed считается точно и ловится проверкой длины буфера. На
        // 32-битном usize тот же вход давал бы DimensionsOverflow.
        if cfg!(target_pointer_width = "64") {
            assert_eq!(
                quantize_buffer(&buf, u32::MAX, 2, 3),
                Err(QuantError::BufferTooSmall { needed: 25769803770, actual: 48 })
            );
        }
        // (2^32-1)^2 влезает в u64, но *3 уже переполняет usize (а на
        // 32 битах переполняется само произведение) — вот DimensionsOverflow.
        assert_eq!(
            quantize_buffer(&buf, u32::MAX, u32::MAX, 3),
            Err(QuantError::DimensionsOverflow)
        );
    }

    #[test]
    fn image_quantize_replaces_buffer_and_sets_indexed24() {
        let mut pic = RgbData::new(16, 16, PixFormat::Rgb24, solid_rgb(16, 16, [10, 200, 90]));
        image_quantize(&mut pic).unwrap();
        assert_eq!(pic.typ, PixFormat::Indexed24);
        assert_eq!(pic.buffer.len(), 256);
        assert_eq!(pic.size, 256);
        assert_eq!(pic.palette.len(), 768);
        assert!(pic.buffer.iter().all(|&v| v == pic.buffer[0]));
    }

    #[test]
    fn image_quantize_already_indexed_is_noop() {
        let mut pic = RgbData::new(2, 1, PixFormat::Indexed24, vec![7, 8]);
        pic.palette = vec![1, 2, 3];
        let before = pic.clone();
        image_quantize(&mut pic).unwrap();
        assert_eq!(pic, before);

        let mut pic32 = RgbData::new(1, 1, PixFormat::Indexed32, vec![9]);
        image_quantize(&mut pic32).unwrap();
        assert_eq!(pic32.typ, PixFormat::Indexed32);
        assert_eq!(pic32.buffer, vec![9]);
    }

    #[test]
    fn image_quantize_errors_on_truncated_and_unknown() {
        let mut trunc = RgbData::new(4, 4, PixFormat::Rgb24, vec![0u8; 10]);
        assert_eq!(
            image_quantize(&mut trunc),
            Err(QuantError::BufferTooSmall { needed: 48, actual: 10 })
        );
        assert_eq!(trunc.typ, PixFormat::Rgb24); // картинка не изменена

        let mut unk = RgbData::new(4, 4, PixFormat::Unknown, vec![0u8; 48]);
        assert_eq!(
            image_quantize(&mut unk),
            Err(QuantError::UnsupportedPixelFormat(PixFormat::Unknown))
        );
    }

    #[test]
    fn learn_tiny_image_does_not_panic_on_zero_delta() {
        // 4x4 RGB: samplepixels = 48/(3*10) = 1, delta = 0 (в C — div-by-zero).
        let buf = solid_rgb(4, 4, [90, 90, 200]);
        let out = quantize_buffer(&buf, 4, 4, 3).unwrap();
        assert_eq!(out.indices.len(), 16);
        assert_eq!(out.palette.len(), 768);
        assert!(out.indices.iter().all(|&v| v == out.indices[0]));
    }
}
