//! Порт `xash3d/engine/client/s_dsp.c` (947 строк) — цифровой DSP для звуковых
//! эффектов: моно-задержка (DLY), стерео-задержка, реверберация на двух линиях
//! задержки (RVB), амплитудная модуляция / room-lowpass (AMod), пресеты комнат.
//!
//! Вся математика (`>>`, `*`, `/`, кроссфейды, LP-фильтры) перенесена 1-в-1 с C на
//! целочисленных буферах `SamplePair`; реальные вызовы дают эхо/реверберацию.
//! Глобалы C (`rgsxdly`, `rgsxlp`, `sxamod*`, cvars, `paintto`) свёрнуты в
//! [`DspProcessor`] + [`DspCvars`]; `paintto` заменён явным `&mut [SamplePair]`.
//!
//! Отклонения только в точках, где C имеет UB (см. SUMMARY.md): индексы
//! нормализуются `rem_euclid`, `idsp_room == MAX_ROOM_TYPES`/отрицательный —
//! ранний return вместо OOB-чтения пресета, invalid `sxhires` зажимается в
//! сдвиге. Заведомо странное поведение C (необновление `delaysamples`,
//! инвертированное условие модуляции ревербера, сдвиг `rgsxlp` с перемешиванием
//! левого/правого, `if (idsp_room > MAX_ROOM_TYPES)` вместо `>=`) сохранено как есть
//! и помечено в коде.

#![allow(dead_code)]

// --- dedup: минимальные звуковые типы (канон — sound.h, заменить при дедупликации) ---
/// `portable_samplepair_t` из sound.h:78-82.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct SamplePair {
    pub left: i32,
    pub right: i32,
}

/// sound.h: `SOUND_11k`.
pub const SOUND_11K: i32 = 11025;
/// sound.h: `SOUND_22k` (в этом файле не используется, для полноты канона).
pub const SOUND_22K: i32 = 22050;
/// sound.h: `SOUND_44k`.
pub const SOUND_44K: i32 = 44100;
/// sound.h: `SOUND_DMA_SPEED == SOUND_44k`.
pub const SOUND_DMA_SPEED: i32 = SOUND_44K;
/// sound.h: `#define CLIP(x)` — клип в ±32760.
pub const CLIP_MAX: i32 = 32760;
/// `CLIP(x)` из sound.h:69.
#[inline]
pub fn clip(x: i32) -> i32 {
    if x > CLIP_MAX {
        CLIP_MAX
    } else if x < -CLIP_MAX {
        -CLIP_MAX
    } else {
        x
    }
}

/// Хост окружения движка, нужен только снаружи DSP (dedup: в каноне это
/// `Com_RandomLong`, `cls.key_dest == key_menu`, `s_listener.waterlevel`).
pub trait DspHost {
    /// `Com_RandomLong(min, max)` — включительно с обеих сторон.
    fn random_long(&mut self, min: i32, max: i32) -> i32;
    /// `cls.key_dest == key_menu` (DSP_Process пропускается в меню).
    fn in_menu(&self) -> bool;
    /// `s_listener.waterlevel` (> 2 — под водой, берётся waterroom_type).
    fn water_level(&self) -> i32;
}

/// Автономный хост (детерминированный LCG) для тестов/standalone; в движке
/// заменить реальным `Com_RandomLong`/`cls`/`s_listener` (dedup).
#[derive(Clone, Debug)]
pub struct SimpleDspHost {
    pub water_level: i32,
    pub in_menu: bool,
    state: u64,
}

impl SimpleDspHost {
    pub fn new(seed: u64) -> Self {
        Self {
            water_level: 0,
            in_menu: false,
            state: seed.max(1),
        }
    }
}

impl Default for SimpleDspHost {
    fn default() -> Self {
        Self::new(0x853c_49e6_748f_ea9b)
    }
}

impl DspHost for SimpleDspHost {
    fn random_long(&mut self, min: i32, max: i32) -> i32 {
        if max <= min {
            return min;
        }
        // LCG (Knuth MMIX константы), output из старших бит.
        self.state = self
            .state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let span = (max - min + 1) as u64;
        min + ((self.state >> 33) % span) as i32
    }
    fn in_menu(&self) -> bool {
        self.in_menu
    }
    fn water_level(&self) -> i32 {
        self.water_level
    }
}

// --- Пресеты комнат (s_dsp.c:25-101) ---

/// `sx_preset_t`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SxPreset {
    pub room_lp: f32,
    pub room_mod: f32,
    pub room_size: f32,
    pub room_refl: f32,
    pub room_rvblp: f32,
    pub room_delay: f32,
    pub room_feedback: f32,
    pub room_dlylp: f32,
    pub room_left: f32,
}

/// `rgsxpre[29]` — ровно по таблице C.
pub const RGSXPRE: [SxPreset; 29] = [
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.0, room_refl: 0.0, room_rvblp: 1.0, room_delay: 0.0, room_feedback: 0.0, room_dlylp: 2.0, room_left: 0.0 }, // 0 off
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.0, room_refl: 0.0, room_rvblp: 1.0, room_delay: 0.065, room_feedback: 0.1, room_dlylp: 0.0, room_left: 0.01 }, // 1 generic
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.0, room_refl: 0.0, room_rvblp: 1.0, room_delay: 0.02, room_feedback: 0.75, room_dlylp: 0.0, room_left: 0.01 }, // 2 metalic
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.0, room_refl: 0.0, room_rvblp: 1.0, room_delay: 0.03, room_feedback: 0.78, room_dlylp: 0.0, room_left: 0.02 },
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.0, room_refl: 0.0, room_rvblp: 1.0, room_delay: 0.06, room_feedback: 0.77, room_dlylp: 0.0, room_left: 0.03 },
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.05, room_refl: 0.85, room_rvblp: 1.0, room_delay: 0.008, room_feedback: 0.96, room_dlylp: 2.0, room_left: 0.01 }, // 5 tunnel
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.05, room_refl: 0.88, room_rvblp: 1.0, room_delay: 0.01, room_feedback: 0.98, room_dlylp: 2.0, room_left: 0.02 },
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.05, room_refl: 0.92, room_rvblp: 1.0, room_delay: 0.015, room_feedback: 0.995, room_dlylp: 2.0, room_left: 0.04 },
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.05, room_refl: 0.84, room_rvblp: 1.0, room_delay: 0.0, room_feedback: 0.0, room_dlylp: 2.0, room_left: 0.012 }, // 8 chamber
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.05, room_refl: 0.9, room_rvblp: 1.0, room_delay: 0.0, room_feedback: 0.0, room_dlylp: 2.0, room_left: 0.008 },
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.05, room_refl: 0.95, room_rvblp: 1.0, room_delay: 0.0, room_feedback: 0.0, room_dlylp: 2.0, room_left: 0.004 },
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.05, room_refl: 0.7, room_rvblp: 0.0, room_delay: 0.0, room_feedback: 0.0, room_dlylp: 2.0, room_left: 0.012 }, // 11 brite
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.055, room_refl: 0.78, room_rvblp: 0.0, room_delay: 0.0, room_feedback: 0.0, room_dlylp: 2.0, room_left: 0.008 },
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.05, room_refl: 0.86, room_rvblp: 0.0, room_delay: 0.0, room_feedback: 0.0, room_dlylp: 2.0, room_left: 0.002 },
    SxPreset { room_lp: 1.0, room_mod: 0.0, room_size: 0.0, room_refl: 0.0, room_rvblp: 1.0, room_delay: 0.0, room_feedback: 0.0, room_dlylp: 2.0, room_left: 0.01 }, // 14 water
    SxPreset { room_lp: 1.0, room_mod: 0.0, room_size: 0.0, room_refl: 0.0, room_rvblp: 1.0, room_delay: 0.06, room_feedback: 0.85, room_dlylp: 2.0, room_left: 0.02 },
    SxPreset { room_lp: 1.0, room_mod: 0.0, room_size: 0.0, room_refl: 0.0, room_rvblp: 1.0, room_delay: 0.2, room_feedback: 0.6, room_dlylp: 2.0, room_left: 0.05 },
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.05, room_refl: 0.8, room_rvblp: 1.0, room_delay: 0.0, room_feedback: 0.48, room_dlylp: 2.0, room_left: 0.016 }, // 17 concrete
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.06, room_refl: 0.9, room_rvblp: 1.0, room_delay: 0.0, room_feedback: 0.52, room_dlylp: 2.0, room_left: 0.01 },
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.07, room_refl: 0.94, room_rvblp: 1.0, room_delay: 0.3, room_feedback: 0.6, room_dlylp: 2.0, room_left: 0.008 },
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.0, room_refl: 0.0, room_rvblp: 1.0, room_delay: 0.3, room_feedback: 0.42, room_dlylp: 2.0, room_left: 0.0 }, // 20 outside
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.0, room_refl: 0.0, room_rvblp: 1.0, room_delay: 0.35, room_feedback: 0.48, room_dlylp: 2.0, room_left: 0.0 },
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.0, room_refl: 0.0, room_rvblp: 1.0, room_delay: 0.38, room_feedback: 0.6, room_dlylp: 2.0, room_left: 0.0 },
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.05, room_refl: 0.9, room_rvblp: 1.0, room_delay: 0.2, room_feedback: 0.28, room_dlylp: 0.0, room_left: 0.0 }, // 23 cavern
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.07, room_refl: 0.9, room_rvblp: 1.0, room_delay: 0.3, room_feedback: 0.4, room_dlylp: 0.0, room_left: 0.0 },
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.09, room_refl: 0.9, room_rvblp: 1.0, room_delay: 0.35, room_feedback: 0.5, room_dlylp: 0.0, room_left: 0.0 },
    SxPreset { room_lp: 0.0, room_mod: 1.0, room_size: 0.01, room_refl: 0.9, room_rvblp: 0.0, room_delay: 0.0, room_feedback: 0.0, room_dlylp: 2.0, room_left: 0.05 }, // 26 weirdo
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.0, room_refl: 0.0, room_rvblp: 1.0, room_delay: 0.009, room_feedback: 0.999, room_dlylp: 2.0, room_left: 0.04 },
    SxPreset { room_lp: 0.0, room_mod: 0.0, room_size: 0.001, room_refl: 0.999, room_rvblp: 0.0, room_delay: 0.2, room_feedback: 0.8, room_dlylp: 2.0, room_left: 0.05 }, // 28
];

/// Пресет по индексу (`rgsxpre + idsp_room` в C); `None` вне 0..28.
pub fn preset(index: i32) -> Option<&'static SxPreset> {
    RGSXPRE.get(index as usize).filter(|_| index >= 0)
}

/// Индексы линий задержки (enum в s_dsp.c:103-110).
pub const MONODLY: usize = 0;
pub const REVERBPOS: usize = 1;
pub const REVERBPOS2: usize = 2;
pub const STEREODLY: usize = 3;
pub const MAXDLY: usize = 4;

pub const MAX_DELAY: f32 = 0.4;
pub const MAX_MONO_DELAY: f32 = 0.4;
pub const MAX_REVERB_DELAY: f32 = 0.1;
pub const MAX_STEREO_DELAY: f32 = 0.1;
/// `MAX_ROOM_TYPES == ARRAYSIZE(rgsxpre)` = 29.
pub const MAX_ROOM_TYPES: usize = RGSXPRE.len();
/// `REVERB_XFADE` (s_dsp.c:609).
pub const REVERB_XFADE: i32 = 32;
/// `SX_Profiling_f`: размер тестового буфера и число вызовов.
pub const PROFILE_SAMPLES: usize = 512;
pub const PROFILE_CALLS: usize = 10000;

/// convar `.integer` = `(int)`.value (усечение к нулю, как в C).
#[inline]
pub fn cvar_int(v: f32) -> i32 {
    v as i32
}

/// `val << sxhires`; невалидный hires в C — UB, здесь зажат в 0..=16 (safety).
#[inline]
fn shl_hires(val: i32, sxhires: i32) -> i32 {
    val.wrapping_shl(sxhires.clamp(0, 16) as u32)
}

/// `(int)(delay * speed) << sxhires`.
#[inline]
fn samples_for_delay(delay: f32, speed: i32, sxhires: i32) -> i32 {
    shl_hires((delay * speed as f32) as i32, sxhires)
}

#[inline]
fn euclid_mod(a: i32, m: i32) -> i32 {
    if m > 0 {
        a.rem_euclid(m)
    } else {
        0
    }
}

// --- Линия задержки (dly_t, s_dsp.c:41-65) ---

/// `dly_t`. Поле `mod` из C названо `mod_period` (ключевое слово Rust);
/// `lpdelayline == NULL` смоделирован `Option<Vec<i32>>` (`None` = освобождена).
#[derive(Clone, Debug, Default)]
pub struct DelayLine {
    pub cdelaysamplesmax: i32,
    pub lpdelayline: Option<Vec<i32>>,
    pub idelayinput: usize,
    pub idelayoutput: usize,
    pub idelayoutputxf: i32,
    pub xfade: i32,
    pub delaysamples: i32,
    pub delayfeedback: i32,
    pub lp: i32,
    pub lp0: i32,
    pub lp1: i32,
    pub mod_period: i32,
    pub modcur: i32,
}

/// Алиас под имя C-типа.
pub type Dly = DelayLine;

impl DelayLine {
    pub fn new() -> Self {
        Self::default()
    }
    #[inline]
    pub fn is_active(&self) -> bool {
        self.lpdelayline.is_some()
    }
    /// `DLY_Free` для одной линии: в C освобождается только указатель,
    /// остальные поля остаются stale — поведение сохранено.
    pub fn free_line(&mut self) {
        self.lpdelayline = None;
    }
    /// `DLY_MovePointer` (s_dsp.c:310-317).
    pub fn move_pointer(&mut self) {
        if self.cdelaysamplesmax <= 0 {
            return;
        }
        let max = self.cdelaysamplesmax as usize;
        self.idelayinput += 1;
        if self.idelayinput >= max {
            self.idelayinput = 0;
        }
        self.idelayoutput += 1;
        if self.idelayoutput >= max {
            self.idelayoutput = 0;
        }
    }
    /// Чтение линии по signed индексу. В C отрицательный/-over индекс — UB;
    /// здесь euclid-нормализация (safety, на валидных путях тождественна C).
    #[inline]
    pub fn delay_at(&self, idx: i32) -> i32 {
        match &self.lpdelayline {
            Some(line) if self.cdelaysamplesmax > 0 && !line.is_empty() => {
                line[euclid_mod(idx, self.cdelaysamplesmax) as usize]
            }
            _ => 0,
        }
    }
    #[inline]
    fn delay_at_out(&self) -> i32 {
        match &self.lpdelayline {
            Some(line) if self.cdelaysamplesmax > 0 && !line.is_empty() => {
                line[self.idelayoutput % self.cdelaysamplesmax as usize]
            }
            _ => 0,
        }
    }
    /// `lpdelayline[idelayinput] = val` (с guard на пустую линию).
    #[inline]
    fn set_input(&mut self, val: i32) {
        if let Some(line) = &mut self.lpdelayline {
            if self.cdelaysamplesmax > 0 && !line.is_empty() {
                let i = self.idelayinput % self.cdelaysamplesmax as usize;
                line[i] = val;
            }
        }
    }
    /// `RVB_DoReverbForOneDly` (s_dsp.c:610-677) для одной линии.
    /// В C вызывающий гарантирует непустую линию; здесь пустая — return 0 (safety).
    pub fn do_reverb_for_one(
        &mut self,
        host: &mut dyn DspHost,
        vlr: i32,
        samplepair: &SamplePair,
    ) -> i32 {
        if !self.is_active() || self.cdelaysamplesmax <= 0 {
            return 0;
        }
        // В C: безусловный --modcur (без проверки mod) — сохранено.
        self.modcur -= 1;
        if self.modcur < 0 {
            self.modcur = self.mod_period;
        }
        let mut delay = self.delay_at_out();
        let voutm: i32;
        if self.xfade != 0 || delay != 0 || samplepair.left != 0 || samplepair.right != 0 {
            // В C условие именно `if (!dly->mod)` (комментарий про модуляцию не
            // соответствует коду) — сохранено как есть.
            if self.mod_period == 0 {
                let r = host.random_long(0, 255);
                self.idelayoutputxf = self.idelayoutput as i32 + ((r * delay) >> 9);
                if self.idelayoutputxf >= self.cdelaysamplesmax {
                    self.idelayoutputxf -= self.cdelaysamplesmax;
                }
                self.xfade = REVERB_XFADE;
            }
            if self.xfade != 0 {
                let samplexf = (self.delay_at(self.idelayoutputxf)
                    * (REVERB_XFADE - self.xfade))
                    / REVERB_XFADE;
                delay = ((delay * self.xfade) / REVERB_XFADE) + samplexf;
                self.idelayoutputxf += 1;
                if self.idelayoutputxf >= self.cdelaysamplesmax {
                    self.idelayoutputxf = 0;
                }
                self.xfade -= 1;
                if self.xfade == 0 {
                    self.idelayoutput =
                        euclid_mod(self.idelayoutputxf, self.cdelaysamplesmax) as usize;
                }
            }
            let val = if delay != 0 {
                clip(vlr + ((self.delayfeedback * delay) >> 8))
            } else {
                vlr
            };
            let valt = if self.lp != 0 {
                let t = (self.lp0 + val) >> 1;
                self.lp0 = val;
                t
            } else {
                val
            };
            voutm = valt;
            self.set_input(valt);
        } else {
            voutm = 0;
            self.set_input(0);
            self.lp0 = 0;
        }
        self.move_pointer();
        voutm
    }
}

/// `DLY_MovePointer` как свободная функция (сигнатура C: указатель на dly_t).
pub fn dly_move_pointer(dly: &mut DelayLine) {
    dly.move_pointer();
}

// --- Cvars (s_dsp.c:120-144, дефолты из SX_Init) ---

/// Значения cvar'ов движка, читаемых DSP, плюс флаги `modified` для тех,
/// которые реально проверяет C (`room_type`, `room_hires`/`hisound`,
/// `room_size`, `room_delay`, `room_left`). Флаг `room_refl_modified`
/// (`sxrvb_feedback->modified` в `SX_ReloadRoomFX`) в C выставляется, но нигде
/// не проверяется — сохранён для точности состояния.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DspCvars {
    pub dsp_off: f32,
    pub waterroom_type: f32,
    pub room_type: f32,
    pub room_lp: f32,
    pub room_mod: f32,
    pub room_size: f32,
    pub room_refl: f32,
    pub room_rvblp: f32,
    pub room_delay: f32,
    pub room_feedback: f32,
    pub room_dlylp: f32,
    pub room_left: f32,
    /// `room_hires` (`hisound`).
    pub room_hires: f32,
    pub room_type_modified: bool,
    pub room_hires_modified: bool,
    pub room_size_modified: bool,
    pub room_delay_modified: bool,
    pub room_left_modified: bool,
    pub room_refl_modified: bool,
}

impl DspCvars {
    /// Дефолты `Cvar_Get(..., default, ...)` из `SX_Init`.
    pub fn new() -> Self {
        Self {
            dsp_off: 0.0,
            waterroom_type: 14.0,
            room_type: 0.0,
            room_lp: 0.0,
            room_mod: 0.0,
            room_size: 0.0,
            room_refl: 0.0,
            room_rvblp: 1.0,
            room_delay: 0.8,
            room_feedback: 0.2,
            room_dlylp: 1.0,
            room_left: 0.0,
            room_hires: 2.0,
            room_type_modified: false,
            room_hires_modified: false,
            room_size_modified: false,
            room_delay_modified: false,
            room_left_modified: false,
            room_refl_modified: false,
        }
    }
    /// `Cvar_SetFloat(name, v)`: присваивает и ставит relevant `modified`
    /// (в движке SetFloat ставит modified всем; важны только перечисленные).
    pub fn set_cvar_float(&mut self, name: &str, v: f32) {
        match name {
            "dsp_off" => self.dsp_off = v,
            "waterroom_type" => self.waterroom_type = v,
            "room_type" => {
                self.room_type = v;
                self.room_type_modified = true;
            }
            "room_hires" => {
                self.room_hires = v;
                self.room_hires_modified = true;
            }
            "room_lp" => self.room_lp = v,
            "room_mod" => self.room_mod = v,
            "room_size" => {
                self.room_size = v;
                self.room_size_modified = true;
            }
            "room_refl" => {
                self.room_refl = v;
                self.room_refl_modified = true;
            }
            "room_rvblp" => self.room_rvblp = v,
            "room_delay" => {
                self.room_delay = v;
                self.room_delay_modified = true;
            }
            "room_feedback" => self.room_feedback = v,
            "room_dlylp" => self.room_dlylp = v,
            "room_left" => {
                self.room_left = v;
                self.room_left_modified = true;
            }
            _ => {}
        }
    }
}

impl Default for DspCvars {
    fn default() -> Self {
        Self::new()
    }
}

// --- Процессор (глобалы s_dsp.c:146-156) ---

/// Состояние DSP. `new()` = ноль-статики C + `SX_Init()`.
#[derive(Clone, Debug)]
pub struct DspProcessor {
    pub cvars: DspCvars,
    /// `rgsxdly[MAXDLY]`; stereo — последний (STEREODLY).
    pub delays: [DelayLine; MAXDLY],
    /// `rgsxlp[10]` — история room-lowpass (AMod).
    pub rgsxlp: [i32; 10],
    pub sxamodl: i32,
    pub sxamodr: i32,
    pub sxamodlt: i32,
    pub sxamodrt: i32,
    pub sxmod1: i32,
    pub sxmod2: i32,
    pub sxmod1cur: i32,
    pub sxmod2cur: i32,
    /// Биты hires-апсемплинга (`hisound`); в C `sxhires = 2` в SX_Init.
    pub sxhires: i32,
    /// `speed` — private sample speed DSP (при XASH_DSP_FIXES = SOUND_11K).
    pub speed: i32,
    pub room_typeprev: i32,
    pub idsp_room: i32,
    /// Бывший null-чек `dsp_room` в `SX_ReloadRoomFX`.
    pub initialized: bool,
}

impl DspProcessor {
    pub fn new() -> Self {
        let mut p = Self {
            cvars: DspCvars::new(),
            delays: std::array::from_fn(|_| DelayLine::default()),
            rgsxlp: [0; 10],
            sxamodl: 0,
            sxamodr: 0,
            sxamodlt: 0,
            sxamodrt: 0,
            sxmod1: 0,
            sxmod2: 0,
            sxmod1cur: 0,
            sxmod2cur: 0,
            sxhires: 0,
            speed: 0,
            room_typeprev: 0,
            idsp_room: 0,
            initialized: false,
        };
        p.sx_init();
        p
    }

    /// `SX_Init` (s_dsp.c:184-226) без регистрации cvar/команды движка:
    /// дефолты cvar уже в [`DspCvars::new`]; `room_typeprev`/`idsp_room`
    /// в C здесь не сбрасываются (статики) — сохранено.
    pub fn sx_init(&mut self) {
        self.delays = std::array::from_fn(|_| DelayLine::default());
        self.rgsxlp = [0; 10];
        // XASH_DSP_FIXES всегда определён: DSP работает на 11k, микс вверх.
        self.speed = SOUND_11K;
        self.sxamodl = 255;
        self.sxamodr = 255;
        self.sxamodlt = 255;
        self.sxamodrt = 255;
        self.sxhires = 2;
        let ratio = self.speed / SOUND_11K;
        self.sxmod1 = 350 * ratio;
        self.sxmod1cur = self.sxmod1;
        self.sxmod2 = 450 * ratio;
        self.sxmod2cur = self.sxmod2;
        self.initialized = true;
        self.sx_reload_room_fx();
    }

    /// `SX_ReloadRoomFX`: ставит modified на sxste_delay, sxrvb_feedback,
    /// sxdly_delay, room_type. No-op до инициализации (null dsp_room в C).
    pub fn sx_reload_room_fx(&mut self) {
        if !self.initialized {
            return;
        }
        self.cvars.room_left_modified = true;
        self.cvars.room_refl_modified = true;
        self.cvars.room_delay_modified = true;
        self.cvars.room_type_modified = true;
    }

    /// `DLY_Free(idelay)`: frees the line pointer only.
    pub fn dly_free(&mut self, idelay: usize) {
        debug_assert!(idelay < MAXDLY);
        if idelay < MAXDLY {
            self.delays[idelay].free_line();
        }
    }

    /// `SX_Free`: освобождает все 4 линии (цикл `i <= 3`). Регистрация
    /// команды `dsp_profile` — хост движка (dedup).
    pub fn sx_free(&mut self) {
        for i in 0..MAXDLY {
            self.dly_free(i);
        }
    }

    /// `AllocDsps`: `SX_Init()` и return 1.
    pub fn alloc_dsps(&mut self) -> bool {
        self.sx_init();
        true
    }

    /// `FreeDsps` = `SX_Free()`.
    pub fn free_dsps(&mut self) {
        self.sx_free();
    }

    /// `DLY_Init(idelay, delay)` (s_dsp.c:268-301).
    /// ВАЖНО как в C: `delaysamples` должен быть выставлен ДО вызова
    /// (`idelayoutput = cdelaysamplesmax - delaysamples`).
    /// `Z_Malloc` в C не обязан занулять — Rust зануляет (детерминизм/safety).
    pub fn dly_init(&mut self, idelay: usize, delay: f32) -> bool {
        debug_assert!(idelay < MAXDLY);
        debug_assert!(delay > 0.0 && delay <= MAX_DELAY);
        if idelay >= MAXDLY {
            return false;
        }
        self.dly_free(idelay);
        let size = samples_for_delay(delay, self.speed, self.sxhires) + 1;
        if size <= 0 {
            return false;
        }
        let cur = &mut self.delays[idelay];
        cur.cdelaysamplesmax = size;
        cur.lpdelayline = Some(vec![0; size as usize]);
        cur.xfade = 0;
        cur.mod_period = 0;
        cur.modcur = 0;
        cur.lp = 1;
        cur.lp0 = 0;
        cur.lp1 = 0;
        cur.idelayinput = 0;
        cur.idelayoutput = euclid_mod(size - cur.delaysamples, size) as usize;
        true
    }

    /// `DLY_CheckNewStereoDelayVal` (s_dsp.c:328-367).
    /// Как в C: `delaysamples` обновляется только при init; при смене задержки
    /// на живой линии поле остаётся старым (кроссфейд всё равно ведёт выход
    /// по новому смещению) — баг оригинала сохранён.
    pub fn dly_check_new_stereo_delay_val(&mut self) {
        let delay0 = self.cvars.room_left;
        if !self.cvars.room_left_modified {
            return;
        }
        self.cvars.room_left_modified = false;
        if delay0 == 0.0 {
            self.dly_free(STEREODLY);
        } else {
            let delay = delay0.min(MAX_STEREO_DELAY);
            let samples = samples_for_delay(delay, self.speed, self.sxhires);
            if !self.delays[STEREODLY].is_active() {
                self.delays[STEREODLY].delaysamples = samples;
                self.dly_init(STEREODLY, MAX_STEREO_DELAY);
            }
            let should_free = {
                let d = &mut self.delays[STEREODLY];
                if d.delaysamples != samples {
                    d.xfade = 128;
                    let mut xf = d.idelayinput as i32 - samples;
                    if xf < 0 {
                        xf += d.cdelaysamplesmax;
                    }
                    d.idelayoutputxf = xf;
                }
                d.modcur = 0;
                d.mod_period = 0;
                d.delaysamples == 0
            };
            if should_free {
                self.dly_free(STEREODLY);
            }
        }
    }

    /// `DLY_DoStereoDelay(count)` (s_dsp.c:376-430); count = `buf.len()`.
    pub fn dly_do_stereo_delay(&mut self, host: &mut dyn DspHost, buf: &mut [SamplePair]) {
        if !self.delays[STEREODLY].is_active() {
            return;
        }
        for paint in buf.iter_mut() {
            let d = &mut self.delays[STEREODLY];
            if d.cdelaysamplesmax <= 0 {
                return;
            }
            if d.mod_period != 0 {
                d.modcur -= 1;
                if d.modcur < 0 {
                    d.modcur = d.mod_period;
                }
            }
            let mut delay = d.delay_at_out();
            if delay != 0 || paint.left != 0 || d.xfade != 0 {
                if d.xfade == 0 && d.modcur == 0 && d.mod_period != 0 {
                    let r = host.random_long(0, 255);
                    d.idelayoutputxf =
                        d.idelayoutput as i32 + ((r * d.delaysamples) >> 9);
                    d.xfade = 128;
                }
                d.idelayoutputxf %= d.cdelaysamplesmax;
                if d.xfade != 0 {
                    let samplexf =
                        d.delay_at(d.idelayoutputxf) * (128 - d.xfade) >> 7;
                    delay = samplexf + ((delay * d.xfade) >> 7);
                    d.idelayoutputxf += 1;
                    if d.idelayoutputxf >= d.cdelaysamplesmax {
                        d.idelayoutputxf = 0;
                    }
                    d.xfade -= 1;
                    if d.xfade == 0 {
                        d.idelayoutput =
                            euclid_mod(d.idelayoutputxf, d.cdelaysamplesmax) as usize;
                    }
                }
                d.set_input(clip(paint.left));
                paint.left = delay;
            } else {
                d.set_input(0);
            }
            d.move_pointer();
        }
    }

    /// `DLY_CheckNewDelayVal` (s_dsp.c:440-476).
    pub fn dly_check_new_delay_val(&mut self) {
        let delay0 = self.cvars.room_delay;
        if !self.cvars.room_delay_modified {
            return;
        }
        self.cvars.room_delay_modified = false;
        if delay0 == 0.0 {
            self.dly_free(MONODLY);
        } else {
            let delay = delay0.min(MAX_MONO_DELAY);
            let samples = samples_for_delay(delay, self.speed, self.sxhires);
            self.delays[MONODLY].delaysamples = samples;
            if !self.delays[MONODLY].is_active() {
                self.dly_init(MONODLY, MAX_MONO_DELAY);
            }
            if let Some(line) = &mut self.delays[MONODLY].lpdelayline {
                for v in line.iter_mut() {
                    *v = 0;
                }
            }
            let should_free = {
                let d = &mut self.delays[MONODLY];
                if d.lpdelayline.is_some() {
                    d.lp0 = 0;
                    d.lp1 = 0;
                }
                d.idelayinput = 0;
                d.idelayoutput =
                    euclid_mod(d.cdelaysamplesmax - d.delaysamples, d.cdelaysamplesmax)
                        as usize;
                d.delaysamples == 0
            };
            if should_free {
                self.dly_free(MONODLY);
            }
        }
        // Вне if/else и именно после modified-проверки — как в C.
        self.delays[MONODLY].lp = cvar_int(self.cvars.room_dlylp);
        self.delays[MONODLY].delayfeedback = (255.0 * self.cvars.room_feedback) as i32;
    }

    /// `DLY_DoDelay(count)` (s_dsp.c:485-531).
    pub fn dly_do_delay(&mut self, buf: &mut [SamplePair]) {
        if !self.delays[MONODLY].is_active() {
            return;
        }
        for paint in buf.iter_mut() {
            let d = &mut self.delays[MONODLY];
            if d.cdelaysamplesmax <= 0 {
                return;
            }
            let delay = d.delay_at_out();
            if delay != 0 || paint.left != 0 || paint.right != 0 {
                let mut val =
                    ((paint.left + paint.right) >> 1) + ((d.delayfeedback * delay) >> 8);
                val = clip(val);
                if d.lp != 0 {
                    let newval = (d.lp0 + d.lp1 + (val << 1)) >> 2;
                    d.lp0 = d.lp1;
                    d.lp1 = val;
                    val = newval;
                }
                d.set_input(val);
                val >>= 2;
                paint.left = clip(paint.left + val);
                paint.right = clip(paint.right + val);
            } else {
                d.set_input(0);
                d.lp0 = 0;
                d.lp1 = 0;
            }
            d.move_pointer();
        }
    }

    /// `RVB_SetUpDly(pos, delay, kmod)` (s_dsp.c:540-566).
    /// Как в C: `delaysamples` живой линии не обновляется (см. stereo выше);
    /// `if (!delaysamples) free` проверяет поле, а не только что посчитанное.
    pub fn rvb_set_up_dly(&mut self, pos: usize, delay_in: f32, kmod: i32) {
        debug_assert!(pos < MAXDLY);
        if pos >= MAXDLY {
            return;
        }
        let delay = delay_in.min(MAX_REVERB_DELAY);
        let samples = samples_for_delay(delay, self.speed, self.sxhires);
        if !self.delays[pos].is_active() {
            self.delays[pos].delaysamples = samples;
            self.dly_init(pos, MAX_REVERB_DELAY);
        }
        let should_free = {
            let d = &mut self.delays[pos];
            d.modcur = 0;
            d.mod_period = 0;
            let m = shl_hires((kmod * self.speed) / SOUND_11K, self.sxhires);
            d.mod_period = m;
            d.modcur = m;
            if d.delaysamples != samples {
                let mut xf = d.idelayinput as i32 - samples;
                if xf < 0 {
                    xf += d.cdelaysamplesmax;
                }
                d.idelayoutputxf = xf;
                d.xfade = REVERB_XFADE;
            }
            d.delaysamples == 0
        };
        if should_free {
            self.dly_free(pos);
        }
    }

    /// `RVB_CheckNewReverbVal` (s_dsp.c:576-600).
    pub fn rvb_check_new_reverb_val(&mut self) {
        if !self.cvars.room_size_modified {
            return;
        }
        self.cvars.room_size_modified = false;
        let size = self.cvars.room_size;
        if size == 0.0 {
            self.dly_free(REVERBPOS);
            self.dly_free(REVERBPOS + 1);
        } else {
            self.rvb_set_up_dly(REVERBPOS, size, 500);
            self.rvb_set_up_dly(REVERBPOS + 1, size * 0.71, 700);
        }
        let lp = cvar_int(self.cvars.room_rvblp);
        let fb = (255.0 * self.cvars.room_refl) as i32;
        self.delays[REVERBPOS].lp = lp;
        self.delays[REVERBPOS2].lp = lp;
        self.delays[REVERBPOS].delayfeedback = fb;
        self.delays[REVERBPOS2].delayfeedback = fb;
    }

    /// `RVB_DoReverbForOneDly` по индексу линии (C-сигнатура — указатель).
    pub fn rvb_do_reverb_for_one_dly(
        &mut self,
        host: &mut dyn DspHost,
        pos: usize,
        vlr: i32,
        samplepair: &SamplePair,
    ) -> i32 {
        if pos >= MAXDLY {
            return 0;
        }
        self.delays[pos].do_reverb_for_one(host, vlr, samplepair)
    }

    /// `RVB_DoReverb(count)` (s_dsp.c:686-709).
    /// В C проверяется только первая линия; вторая при освобождённой линии —
    /// UB/null-deref. Здесь guard в `do_reverb_for_one` даёт 0 (safety).
    pub fn rvb_do_reverb(&mut self, host: &mut dyn DspHost, buf: &mut [SamplePair]) {
        if !self.delays[REVERBPOS].is_active() {
            return;
        }
        for paint in buf.iter_mut() {
            let pair = *paint;
            let vlr = (pair.left + pair.right) >> 1;
            let v1 = self.delays[REVERBPOS].do_reverb_for_one(host, vlr, &pair);
            let v2 = self.delays[REVERBPOS2].do_reverb_for_one(host, vlr, &pair);
            let voutm = (11 * (v1 + v2)) >> 6;
            paint.left = clip(paint.left + voutm);
            paint.right = clip(paint.right + voutm);
        }
    }

    /// Legacy-ветка амплитудной модуляции из `#ifndef XASH_DSP_FIXES`
    /// (s_dsp.c:749-773). В C при `XASH_DSP_FIXES` не компилируется и не
    /// вызывается; сохранена дословно для полноты (dead_code).
    #[allow(dead_code)]
    fn rvb_do_amod_modulation_legacy(
        &mut self,
        host: &mut dyn DspHost,
        res: &mut SamplePair,
    ) {
        self.sxmod1cur -= 1;
        if self.sxmod1cur < 0 {
            self.sxmod1cur = self.sxmod1;
        }
        if self.sxmod1 == 0 {
            self.sxamodlt = host.random_long(32, 255);
        }
        self.sxmod2cur -= 1;
        if self.sxmod2cur < 0 {
            self.sxmod2cur = self.sxmod2;
        }
        if self.sxmod2 == 0 {
            self.sxamodrt = host.random_long(32, 255);
        }
        res.left = (self.sxamodl * res.left) >> 8;
        res.right = (self.sxamodr * res.right) >> 8;
        if self.sxamodl < self.sxamodlt {
            self.sxamodl += 1;
        } else if self.sxamodl > self.sxamodlt {
            self.sxamodl -= 1;
        }
        if self.sxamodr < self.sxamodrt {
            self.sxamodr += 1;
        } else if self.sxamodr > self.sxamodrt {
            self.sxamodr -= 1;
        }
    }

    /// `RVB_DoAMod(count)` (s_dsp.c:718-784). При XASH_DSP_FIXES ветка
    /// `room_mod` — `(255 * x) >> 8` (sxamod* навсегда 255).
    /// Сдвиг `rgsxlp` перенесён дословно, включая перемешивание L/R истории.
    pub fn rvb_do_amod(&mut self, buf: &mut [SamplePair]) {
        let use_lp = cvar_int(self.cvars.room_lp) != 0;
        let use_mod = cvar_int(self.cvars.room_mod) != 0;
        if !use_lp && !use_mod {
            return;
        }
        for paint in buf.iter_mut() {
            let mut res = *paint;
            if use_lp {
                res.left = (self.rgsxlp[0]
                    + self.rgsxlp[1]
                    + self.rgsxlp[2]
                    + self.rgsxlp[3]
                    + self.rgsxlp[4]
                    + res.left)
                    >> 2;
                res.right = (self.rgsxlp[5]
                    + self.rgsxlp[6]
                    + self.rgsxlp[7]
                    + self.rgsxlp[8]
                    + self.rgsxlp[9]
                    + res.right)
                    >> 2;
                self.rgsxlp[4] = paint.left;
                self.rgsxlp[9] = paint.right;
                self.rgsxlp[0] = self.rgsxlp[1];
                self.rgsxlp[1] = self.rgsxlp[2];
                self.rgsxlp[2] = self.rgsxlp[3];
                self.rgsxlp[3] = self.rgsxlp[4];
                self.rgsxlp[4] = self.rgsxlp[5];
                self.rgsxlp[5] = self.rgsxlp[6];
                self.rgsxlp[6] = self.rgsxlp[7];
                self.rgsxlp[7] = self.rgsxlp[8];
                self.rgsxlp[8] = self.rgsxlp[9];
            }
            if use_mod {
                res.left = (255 * res.left) >> 8;
                res.right = (255 * res.right) >> 8;
            }
            paint.left = clip(res.left);
            paint.right = clip(res.right);
        }
    }

    /// `DSP_Process(idsp, pbfront, sampleCount)` (s_dsp.c:794-813).
    /// `idsp` в C не используется (кроме передачи в профилирование) — сохранён
    /// в сигнатуре. `sampleCount` = `buf.len()`; см. `dsp_process_count`.
    pub fn dsp_process(
        &mut self,
        host: &mut dyn DspHost,
        _idsp: i32,
        buf: &mut [SamplePair],
    ) {
        if cvar_int(self.cvars.dsp_off) != 0 {
            return;
        }
        if host.in_menu() {
            return;
        }
        if buf.is_empty() {
            return;
        }
        self.rvb_do_amod(buf);
        self.rvb_do_reverb(host, buf);
        self.dly_do_delay(buf);
        self.dly_do_stereo_delay(host, buf);
    }

    /// Вариант с явным count (как C): обрабатывает `min(count, buf.len())`
    /// сэмплов (в C count > буфера — OOB; здесь safety-clamp).
    pub fn dsp_process_count(
        &mut self,
        host: &mut dyn DspHost,
        idsp: i32,
        buf: &mut [SamplePair],
        count: usize,
    ) {
        let n = count.min(buf.len());
        self.dsp_process(host, idsp, &mut buf[..n]);
    }

    /// `DSP_ClearState`: `room_type = 0` + `SX_ReloadRoomFX`.
    pub fn dsp_clear_state(&mut self) {
        self.cvars.set_cvar_float("room_type", 0.0);
        self.sx_reload_room_fx();
    }

    /// `CheckNewDspPresets` (s_dsp.c:862-905). `host` даёт только waterlevel;
    /// cvars — внутренние [`DspCvars`] (применение пресета пишет в них).
    /// В C проверка `idsp_room > MAX_ROOM_TYPES` пропускает `== 29` и затем
    /// читает OOB; здесь `== MAX_ROOM_TYPES` и отрицательные — return (safety).
    pub fn check_new_dsp_presets(&mut self, host: &dyn DspHost) {
        if cvar_int(self.cvars.dsp_off) != 0 {
            return;
        }
        self.idsp_room = if host.water_level() > 2 {
            cvar_int(self.cvars.waterroom_type)
        } else {
            cvar_int(self.cvars.room_type)
        };
        if self.cvars.room_hires_modified {
            self.sxhires = cvar_int(self.cvars.room_hires);
            self.cvars.room_hires_modified = false;
        }
        if self.idsp_room == self.room_typeprev && self.idsp_room == 0 {
            return;
        }
        if self.idsp_room > MAX_ROOM_TYPES as i32 {
            return;
        }
        if self.idsp_room < 0 || self.idsp_room as usize >= RGSXPRE.len() {
            return;
        }
        if self.idsp_room != self.room_typeprev {
            let cur = RGSXPRE[self.idsp_room as usize];
            self.cvars.set_cvar_float("room_lp", cur.room_lp);
            self.cvars.set_cvar_float("room_mod", cur.room_mod);
            self.cvars.set_cvar_float("room_size", cur.room_size);
            self.cvars.set_cvar_float("room_refl", cur.room_refl);
            self.cvars.set_cvar_float("room_rvblp", cur.room_rvblp);
            self.cvars.set_cvar_float("room_delay", cur.room_delay);
            self.cvars.set_cvar_float("room_feedback", cur.room_feedback);
            self.cvars.set_cvar_float("room_dlylp", cur.room_dlylp);
            self.cvars.set_cvar_float("room_left", cur.room_left);
        }
        self.room_typeprev = self.idsp_room;
        self.rvb_check_new_reverb_val();
        self.dly_check_new_delay_val();
        self.dly_check_new_stereo_delay_val();
    }

    /// `SX_Profiling_f` с параметрами (s_dsp.c:907-946): буфер из случайных
    /// 0..3000 значений, `calls` вызовов `DSP_Process`, замер `Instant`.
    /// Печать в консоль движка заменена возвратом [`ProfilingReport`].
    pub fn profiling_with(
        &mut self,
        host: &mut dyn DspHost,
        room_arg: Option<f32>,
        calls: usize,
        sample_count: usize,
    ) -> ProfilingReport {
        let mut testbuffer = vec![SamplePair::default(); sample_count];
        for s in testbuffer.iter_mut() {
            s.left = host.random_long(0, 3000);
            s.right = host.random_long(0, 3000);
        }
        let oldroom = self.cvars.room_type;
        if let Some(v) = room_arg {
            self.cvars.set_cvar_float("room_type", v);
            self.sx_reload_room_fx();
            self.check_new_dsp_presets(&*host);
        }
        let room = self.idsp_room;
        let start = std::time::Instant::now();
        for _ in 0..calls {
            self.dsp_process(host, self.idsp_room, &mut testbuffer);
        }
        let seconds = start.elapsed().as_secs_f64();
        if room_arg.is_some() {
            self.cvars.set_cvar_float("room_type", oldroom);
            self.sx_reload_room_fx();
            self.check_new_dsp_presets(&*host);
        }
        ProfilingReport {
            seconds,
            room_type: room,
            calls,
            samples_per_call: sample_count,
        }
    }

    /// `SX_Profiling_f` как в C: 512 сэмплов, 10000 вызовов.
    pub fn sx_profiling(
        &mut self,
        host: &mut dyn DspHost,
        room_arg: Option<f32>,
    ) -> ProfilingReport {
        self.profiling_with(host, room_arg, PROFILE_CALLS, PROFILE_SAMPLES)
    }
}

impl Default for DspProcessor {
    fn default() -> Self {
        Self::new()
    }
}

/// Результат `SX_Profiling_f` (в C — только `MsgDev` строки).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProfilingReport {
    pub seconds: f64,
    pub room_type: i32,
    pub calls: usize,
    pub samples_per_call: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(l: i32, r: i32) -> SamplePair {
        SamplePair { left: l, right: r }
    }

    #[test]
    fn preset_table_shape_and_spots() {
        assert_eq!(RGSXPRE.len(), 29);
        assert_eq!(MAX_ROOM_TYPES, 29);
        assert_eq!(preset(0).unwrap().room_delay, 0.0);
        assert_eq!(preset(14).unwrap().room_lp, 1.0); // water
        assert_eq!(preset(14).unwrap().room_left, 0.01);
        assert_eq!(preset(26).unwrap().room_mod, 1.0); // weirdo
        assert_eq!(preset(28).unwrap().room_refl, 0.999);
        assert!(preset(29).is_none());
        assert!(preset(-1).is_none());
    }

    #[test]
    fn clip_bounds() {
        assert_eq!(clip(40000), 32760);
        assert_eq!(clip(-40000), -32760);
        assert_eq!(clip(123), 123);
    }

    #[test]
    fn init_defaults() {
        let p = DspProcessor::new();
        assert_eq!(p.speed, SOUND_11K); // XASH_DSP_FIXES
        assert_eq!(p.sxhires, 2);
        assert_eq!(p.sxmod1, 350);
        assert_eq!(p.sxmod2, 450);
        assert_eq!(p.sxamodl, 255);
        assert!(p.initialized);
        assert_eq!(p.cvars.room_hires, 2.0);
        assert_eq!(p.cvars.waterroom_type, 14.0);
        assert_eq!(p.cvars.room_delay, 0.8);
    }

    #[test]
    fn dly_init_size_formula() {
        let mut p = DspProcessor::new();
        // delaysamples должен быть выставлен до init (как в C).
        p.delays[MONODLY].delaysamples = 440;
        assert!(p.dly_init(MONODLY, 0.1));
        // ((int)(0.1*11025) << 2) + 1 = (1102 << 2) + 1 = 4409
        assert_eq!(p.delays[MONODLY].cdelaysamplesmax, 4409);
        assert_eq!(p.delays[MONODLY].idelayoutput, 4409 - 440);
        assert_eq!(p.delays[MONODLY].idelayinput, 0);
        assert_eq!(p.delays[MONODLY].lp, 1);
        assert!(p.delays[MONODLY].is_active());
        p.dly_free(MONODLY);
        assert!(!p.delays[MONODLY].is_active());
        // size stale как в C (Free чистит только указатель)
        assert_eq!(p.delays[MONODLY].cdelaysamplesmax, 4409);
    }

    #[test]
    fn mono_delay_echoes_impulse() {
        let mut p = DspProcessor::new();
        p.cvars.set_cvar_float("room_delay", 0.01);
        p.cvars.set_cvar_float("room_feedback", 1.0);
        p.cvars.set_cvar_float("room_dlylp", 0.0);
        p.dly_check_new_delay_val();
        let d = &p.delays[MONODLY];
        assert!(d.is_active());
        // (int)(0.01*11025)=110 <<2 = 440; линия под MAX_MONO_DELAY=0.4
        assert_eq!(d.delaysamples, 440);
        assert_eq!(d.cdelaysamplesmax, ((0.4f32 * 11025.0) as i32) * 4 + 1);
        assert_eq!(d.lp, 0);
        assert_eq!(d.delayfeedback, 255);
        let mut buf = vec![pair(0, 0); 1000];
        buf[0] = pair(10000, 10000);
        p.dly_do_delay(&mut buf);
        // В C моно-эхо идёт только через feedback: на индексе 440
        // val = (255*10000)>>8 = 9960, выход += 9960>>2 = 2490.
        // (на индексе 0 тот же >>2 от текущего входа: 10000+2500)
        assert_eq!(buf[0].left, 12500);
        assert_eq!(buf[440].left, 2490);
        assert_eq!(buf[440].right, 2490);
        assert_eq!(buf[100].left, 0);
    }

    #[test]
    fn stereo_delay_replaces_left_with_delayed() {
        let mut p = DspProcessor::new();
        p.cvars.set_cvar_float("room_left", 0.01);
        p.dly_check_new_stereo_delay_val();
        assert!(p.delays[STEREODLY].is_active());
        assert_eq!(p.delays[STEREODLY].delaysamples, 440);
        let mut buf = vec![pair(0, 7000); 1000];
        buf[0].left = 9000;
        let mut host = SimpleDspHost::default();
        p.dly_do_stereo_delay(&mut host, &mut buf);
        assert_eq!(buf[440].left, 9000);
        assert_eq!(buf[440].right, 7000); // правый канал стереозадержка не трогает
        assert_eq!(buf[100].left, 0);
    }

    #[test]
    fn reverb_tail_after_room_size() {
        let mut p = DspProcessor::new();
        p.cvars.set_cvar_float("room_size", 0.05);
        p.cvars.set_cvar_float("room_rvblp", 0.0);
        p.cvars.set_cvar_float("room_refl", 1.0);
        p.rvb_check_new_reverb_val();
        assert!(p.delays[REVERBPOS].is_active());
        assert!(p.delays[REVERBPOS2].is_active());
        // 0.05*11025=551.25 -> 551 <<2 = 2204
        assert_eq!(p.delays[REVERBPOS].delaysamples, 2204);
        let mut buf = vec![pair(0, 0); 3000];
        buf[0] = pair(10000, 10000);
        let mut host = SimpleDspHost::default();
        p.rvb_do_reverb(&mut host, &mut buf);
        assert_eq!(buf[100].left, 0);
        // Хвост идёт через feedback: val=(255*10000)>>8=9960 на индексе 2204,
        // vout=(11*9960)>>6=1711 (вторая линия на этом индексе ещё пуста)
        assert_eq!(buf[2204].left, (11 * ((255 * 10000) >> 8)) >> 6);
        assert_ne!(buf[2204].right, 0);
    }

    #[test]
    fn amod_lowpass_and_mod_fixes() {
        let mut p = DspProcessor::new();
        // room_lp: первый сэмпл = (0+0+0+0+0+left)>>2
        p.cvars.room_lp = 1.0;
        let mut buf = vec![pair(8000, -8000)];
        p.rvb_do_amod(&mut buf);
        assert_eq!(buf[0], pair(2000, -2000));
        // room_mod (FIXES): (255*x)>>8; 255*8000>>8 = 7968
        let mut p2 = DspProcessor::new();
        p2.cvars.room_mod = 1.0;
        let mut buf2 = vec![pair(8000, 8000)];
        p2.rvb_do_amod(&mut buf2);
        assert_eq!(buf2[0].left, (255 * 8000) >> 8);
        // оба флага 0 — no-op
        let mut p3 = DspProcessor::new();
        let mut buf3 = vec![pair(8000, 8000)];
        p3.rvb_do_amod(&mut buf3);
        assert_eq!(buf3[0].left, 8000);
    }

    #[test]
    fn dsp_process_off_menu_and_silence() {
        let mut host = SimpleDspHost::default();
        let mut p = DspProcessor::new();
        let mut buf = vec![pair(5000, -5000); 16];
        p.cvars.dsp_off = 1.0;
        p.dsp_process(&mut host, 0, &mut buf);
        assert_eq!(buf[0], pair(5000, -5000));
        // в меню — тоже no-op
        p.cvars.dsp_off = 0.0;
        host.in_menu = true;
        p.dsp_process(&mut host, 0, &mut buf);
        assert_eq!(buf[0], pair(5000, -5000));
        host.in_menu = false;
        let mut silence = vec![pair(0, 0); 64];
        p.dsp_process(&mut host, 0, &mut silence);
        assert!(silence.iter().all(|s| *s == pair(0, 0)));
    }

    #[test]
    fn check_new_presets_water_and_off() {
        let mut p = DspProcessor::new();
        let mut host = SimpleDspHost::default();
        host.water_level = 3; // > 2
        p.cvars.set_cvar_float("room_type", 0.0);
        p.check_new_dsp_presets(&host);
        assert_eq!(p.idsp_room, 14); // waterroom_type default
        assert_eq!(p.cvars.room_lp, 1.0);
        assert_eq!(p.cvars.room_left, 0.01);
        // стереолиния поднята пресетом 14 (room_left=0.01)
        assert!(p.delays[STEREODLY].is_active());
        // повторный вызов с тем же номером и не 0: пресет не перезаписывается,
        // но modified-флаги уже сброшены check'ами — состояние стабильно
        let lp_before = p.cvars.room_lp;
        p.check_new_dsp_presets(&host);
        assert_eq!(p.cvars.room_lp, lp_before);
        assert_eq!(p.room_typeprev, 14);
    }

    #[test]
    fn check_new_invalid_room_is_safe() {
        let mut p = DspProcessor::new();
        let host = SimpleDspHost::default();
        p.cvars.set_cvar_float("room_type", 29.0); // == MAX: в C OOB read
        p.check_new_dsp_presets(&host);
        assert_eq!(p.room_typeprev, 0);
        p.cvars.set_cvar_float("room_type", -3.0);
        p.check_new_dsp_presets(&host);
        assert_eq!(p.room_typeprev, 0);
    }

    #[test]
    fn clear_state_resets_room_type() {
        let mut p = DspProcessor::new();
        p.cvars.set_cvar_float("room_type", 5.0);
        p.dsp_clear_state();
        assert_eq!(p.cvars.room_type, 0.0);
        assert!(p.cvars.room_delay_modified);
        assert!(p.cvars.room_left_modified);
    }

    #[test]
    fn profiling_small_run() {
        let mut p = DspProcessor::new();
        let mut host = SimpleDspHost::default();
        let report = p.profiling_with(&mut host, Some(1.0), 3, 16);
        assert_eq!(report.calls, 3);
        assert_eq!(report.samples_per_call, 16);
        assert_eq!(report.room_type, 1);
        assert_eq!(p.cvars.room_type, 0.0); // восстановлен oldroom
    }

    #[test]
    fn simple_host_range_inclusive() {
        let mut h = SimpleDspHost::new(42);
        for _ in 0..1000 {
            let v = h.random_long(0, 255);
            assert!((0..=255).contains(&v));
        }
        assert_eq!(h.random_long(5, 5), 5);
    }
}
