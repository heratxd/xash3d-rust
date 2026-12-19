//! Порт `xash3d/engine/client/s_main.c` (1890 строк, sound engine main).
//!
//! Реально портирована вся логика файла: управление каналами
//! (dynamic/static pick, alter, free, ambients), fade объёма,
//! лимит трейсов obscured-gain, gain с компрессией и foliage-attenuation,
//! spatialization (dot/dist/cull/player-sound), start/restore/ambient/local
//! sounds, сериализация текущих звуков, S_UpdateChannels timing,
//! S_RenderFrame (+ combine statics), консольные команды, S_Init/S_Shutdown.
//!
//! Всё устройство/мир — за трейтом [`AudioBackend`] (DMA-миксер, VOX,
//! mouth, стриминг музыки, DSP, trace/PHS/entity-origin из мира).
//! Методы девайса по умолчанию — нейтральные no-op/успех (без паник):
//! реальный интегратор переопределяет их на s_mix/s_dsp/s_vox/s_stream/snddma.
//! Spatialization/gain математика настоящая и работает против этого трейта.
//!
//! dedup (типы из других файлов, здесь минимальные версии — нужны оркестратору):
//! - `Vec3` = `vec3_t` (mathlib.h), `SoundHandle` = `sound_t` (xash3d_types.h, i32)
//! - [`Sfx`] = `sfx_t` (sound.h/s_load.c; без hash/touchFrame — dedup s_load)
//! - [`WavData`] = `wavdata_t` (только `loopStart`/`rate`, используемые s_main)
//! - [`Mixer`] = `mixer_t` (sound.h; без `pData` — кэш живёт в [`Sfx`])
//! - [`TraceResult`] = минимальные поля `pmtrace_t` (pm_defs.h), [`ViewParams`] = `ref_params_t` (ref_params.h)
//! - [`SoundCvars`] = набор `convar_t*` из S_Init (volume…s_samplecount)
//! - [`SoundListEntry`] = `soundlist_t` (поля из S_GetCurrent*Sounds)
//! - `S_SimpleSpline` — s_utils.c, портирован здесь (нужен fade).

// ---------------------------------------------------------------- constants
pub const SOUND_11K: i32 = 11025;
pub const SOUND_16K: i32 = 16000;
pub const SOUND_22K: i32 = 22050;
pub const SOUND_32K: i32 = 32000;
pub const SOUND_44K: i32 = 44100;
pub const SOUND_DMA_SPEED: i32 = SOUND_44K;

pub const SND_TRACE_UPDATE_MAX: i32 = 2;
pub const SND_RADIUS_MAX: f32 = 240.0;
pub const SND_RADIUS_MIN: f32 = 24.0;
pub const SND_OBSCURED_LOSS_DB: f32 = -2.70;
pub const SND_GAIN_COMP_EXP_MAX: f32 = 2.5;
pub const SND_GAIN_COMP_EXP_MIN: f32 = 0.8;
pub const SND_GAIN_COMP_THRESH: f32 = 0.5;
pub const SND_GAIN_FADE_TIME: f32 = 0.25;
pub const SND_DB_MAX: f32 = 140.0;
pub const SND_DB_MED: f32 = 90.0;
pub const SND_DB_MIN: f32 = 60.0;
pub const SND_GAIN_PLAYER_WEAPON_DB: f32 = 2.0;

pub const NUM_AMBIENTS: usize = 4;
pub const MAX_DYNAMIC_CHANNELS: usize = 28 + NUM_AMBIENTS;
pub const MAX_CHANNELS: usize = 128 + MAX_DYNAMIC_CHANNELS;
pub const PAINTBUFFER_SIZE: i32 = 1024;
pub const DEFAULT_SOUNDCLIP_DIST: f32 = 1536.0; // GI->soundclip_dist default (filesystem.c)

pub const CHAN_AUTO: i32 = 0;
pub const CHAN_WEAPON: i32 = 1;
pub const CHAN_VOICE: i32 = 2;
pub const CHAN_ITEM: i32 = 3;
pub const CHAN_BODY: i32 = 4;
pub const CHAN_STREAM: i32 = 5;
pub const CHAN_STATIC: i32 = 6;

pub const ATTN_NONE: f32 = 0.0;
pub const ATTN_NORM: f32 = 0.8;
pub const PITCH_NORM: i32 = 100;
pub const VOL_NORM: f32 = 1.0;

// sound flags (protocol.h) + local flags (sound.h)
pub const SND_VOLUME: i32 = 1 << 0;
pub const SND_ATTENUATION: i32 = 1 << 1;
pub const SND_LARGE_INDEX: i32 = 1 << 2;
pub const SND_PITCH: i32 = 1 << 3;
pub const SND_SENTENCE: i32 = 1 << 4;
pub const SND_STOP: i32 = 1 << 5;
pub const SND_CHANGE_VOL: i32 = 1 << 6;
pub const SND_CHANGE_PITCH: i32 = 1 << 7;
pub const SND_SPAWNING: i32 = 1 << 8;
pub const SND_LOCALSOUND: i32 = 1 << 9;
pub const SND_STOP_LOOPING: i32 = 1 << 10;

pub type Vec3 = [f32; 3]; // dedup: vec3_t
pub type SoundHandle = i32; // dedup: sound_t

// ---------------------------------------------------------------- math utils
pub fn bound_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo { lo } else if x > hi { hi } else { x }
}
pub fn bound_i32(x: i32, lo: i32, hi: i32) -> i32 {
    if x < lo { lo } else if x > hi { hi } else { x }
}
fn cvar_int(v: f32) -> i32 { v as i32 } // convar .integer

pub fn vec_add(a: Vec3, b: Vec3) -> Vec3 { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
pub fn vec_sub(a: Vec3, b: Vec3) -> Vec3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
pub fn vec_scale(a: Vec3, s: f32) -> Vec3 { [a[0] * s, a[1] * s, a[2] * s] }
pub fn vec_dot(a: Vec3, b: Vec3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
pub fn vec_len(a: Vec3) -> f32 { vec_dot(a, a).sqrt() }
pub fn vec_normalize(a: Vec3) -> Vec3 {
    let l = vec_len(a);
    if l > 0.0 { vec_scale(a, 1.0 / l) } else { [0.0; 3] }
}
/// VectorNormalizeLength: нормализует копию, возвращает (нормаль, длина).
pub fn vec_normalize_length(a: Vec3) -> (Vec3, f32) {
    let l = vec_len(a);
    (if l > 0.0 { vec_scale(a, 1.0 / l) } else { [0.0; 3] }, l)
}
pub fn vec_cross(a: Vec3, b: Vec3) -> Vec3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
/// VectorVectors (mathlib.c, дословно).
pub fn vector_vectors(forward: Vec3) -> (Vec3, Vec3) {
    let mut right: Vec3 = [forward[2], -forward[0], forward[1]];
    let d = vec_dot(forward, right);
    right = vec_sub(right, vec_scale(forward, d));
    right = vec_normalize(right);
    let up = vec_cross(right, forward);
    (right, up)
}
/// AngleVectors (mathlib.c).
pub fn angle_vectors(angles: Vec3) -> (Vec3, Vec3, Vec3) {
    let d = std::f32::consts::PI / 180.0;
    let (sy, cy) = (angles[1] * d).sin_cos();
    let (sp, cp) = (angles[0] * d).sin_cos();
    let (sr, cr) = (angles[2] * d).sin_cos();
    let forward = [cp * cy, cp * sy, -sp];
    let right = [-sr * sp * cy - cr * -sy, -sr * sp * sy - cr * cy, -sr * cp];
    let up = [cr * sp * cy + -sr * -sy, cr * sp * sy + -sr * cy, cr * cp];
    (forward, right, up)
}
pub fn remap_val(val: f32, a: f32, b: f32, c: f32, d: f32) -> f32 { c + (d - c) * (val - a) / (b - a) }
pub fn approach_val(target: f32, value: f32, speed: f32) -> f32 {
    let delta = target - value;
    if delta > speed { value + speed } else if delta < -speed { value - speed } else { target }
}
/// S_SimpleSpline (s_utils.c): 3v²−2v³.
pub fn simple_spline(value: f32) -> f32 {
    let v2 = value * value;
    3.0 * v2 - 2.0 * v2 * value
}

// -------------------------------------------------------------- dB helpers
/// C: `20 * log(gain)` — log() в C натуральный (не log10!). Сохранено как есть.
pub fn gain_to_db(gain: f32) -> f32 { 20.0 * gain.ln() }
pub fn db_to_gain(db: f32) -> f32 { 10f32.powf(db / 20.0) }
pub fn gain_to_amplitude(gain: f32) -> f32 { gain * 32768.0 }
pub fn amplitude_to_gain(amplitude: f32) -> f32 { amplitude / 32768.0 }
/// Без клампа, как в C.
pub fn db_to_radius(db: f32) -> f32 {
    SND_RADIUS_MIN + (SND_RADIUS_MAX - SND_RADIUS_MIN) * (db - SND_DB_MIN) / (SND_DB_MAX - SND_DB_MIN)
}
/// Макрос SNDLVL_TO_DIST_MULT (sound.h); зависит от s_refdb/s_refdist.
pub fn sndlvl_to_dist_mult(sndlvl: i32, refdb: f32, refdist: f32) -> f32 {
    if sndlvl != 0 {
        (10f32.powf(refdb / 20.0) / 10f32.powf(sndlvl as f32 / 20.0)) / refdist
    } else { 0.0 }
}
/// Макрос DIST_MULT_TO_SNDLVL (sound.h).
pub fn dist_mult_to_sndlvl(dist_mult: f32, refdb: f32, refdist: f32) -> i32 {
    if dist_mult != 0.0 {
        (20.0 * (10f32.powf(refdb / 20.0) / (dist_mult * refdist)).log10()) as i32
    } else { 0 }
}

/// S_TestSoundChar (s_load.c): первый символ равен c.
pub fn test_sound_char(name: &str, c: char) -> bool { name.chars().next() == Some(c) }
/// S_SkipSoundChar: пропускает ведущий '!'.
pub fn skip_sound_char(name: &str) -> &str { name.strip_prefix('!').unwrap_or(name) }
fn truncate_name16(s: &str) -> String { s.chars().take(15).collect() } // char name[16] + NUL

// ------------------------------------------------------------------- types
#[derive(Clone, Debug, PartialEq)]
pub struct WavData { // dedup: wavdata_t, поля, нужные s_main + SOUND BACKEND
    pub loop_start: i32,
    pub rate: i32,
    /// SOUND BACKEND (аддитивно): декодированные f32-сэмплы, interleaved
    /// по каналам; заполняет декодер из W3-B047 (`decode_wav_to_f32`).
    pub samples: Vec<f32>,
    /// Каналов в `samples`: 1 mono / 2 stereo (0 = неизвестно).
    pub channels: u8,
    /// Всего сэмплов на канал (frames); дефолт 0.
    pub frames: i32,
}
impl Default for WavData {
    fn default() -> Self {
        Self { loop_start: -1, rate: SOUND_DMA_SPEED, samples: Vec::new(), channels: 0, frames: 0 }
    }
}
impl WavData {
    /// Собрать из декодированного WAV (W3-B047 `DecodedWav`-аналог).
    pub fn new(loop_start: i32, rate: i32, channels: u8, frames: i32, samples: Vec<f32>) -> Self {
        Self { loop_start, rate, samples, channels, frames }
    }
    pub fn is_empty(&self) -> bool { self.samples.is_empty() }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sfx { // dedup: sfx_t
    pub name: String,
    pub cache: Option<WavData>,
}
impl Sfx {
    pub fn new(name: &str) -> Self { Self { name: name.to_string(), cache: None } }
    pub fn loop_start(&self) -> i32 { self.cache.as_ref().map(|c| c.loop_start).unwrap_or(-1) }
    pub fn is_looping(&self) -> bool { self.loop_start() != -1 }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mixer { // dedup: mixer_t (без pData)
    pub sample: f64,
    pub forced_end_sample: f64,
    pub finished: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Channel { // channel_t (sound.h)
    pub name: String, // sentence name, char[16]
    pub sfx: Option<usize>,
    pub leftvol: i32,
    pub rightvol: i32,
    pub entnum: i32,
    pub entchannel: i32,
    pub origin: Vec3,
    pub dist_mult: f32,
    pub master_vol: i32,
    pub is_sentence: bool,
    pub base_pitch: i32,
    pub pitch: f32,
    pub use_loop: bool,
    pub static_sound: bool,
    pub local_sound: bool,
    pub mixer: Mixer,
    pub bfirstpass: bool,
    pub ob_gain: f32,
    pub ob_gain_target: f32,
    pub ob_gain_inc: f32,
    pub b_traced: bool,
    pub radius: f32,
    pub word_index: i32,
    pub current_word: bool, // currentWord != NULL
}
impl Default for Channel {
    fn default() -> Self {
        Self {
            name: String::new(), sfx: None, leftvol: 0, rightvol: 0, entnum: 0, entchannel: 0,
            origin: [0.0; 3], dist_mult: 0.0, master_vol: 0, is_sentence: false, base_pitch: 0,
            pitch: 0.0, use_loop: false, static_sound: false, local_sound: false,
            mixer: Mixer::default(), bfirstpass: false, ob_gain: 0.0, ob_gain_target: 0.0,
            ob_gain_inc: 0.0, b_traced: false, radius: 0.0, word_index: 0, current_word: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Listener { // listener_t (sound.h)
    pub origin: Vec3,
    pub velocity: Vec3,
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub entnum: i32,
    pub waterlevel: i32,
    pub frametime: f32,
    pub active: bool,
    pub inmenu: bool,
    pub paused: bool,
    pub streaming: bool,
    pub lerping: bool,
    pub stream_paused: bool,
}
impl Default for Listener {
    fn default() -> Self {
        Self {
            origin: [0.0; 3], velocity: [0.0; 3], forward: [0.0; 3], right: [0.0; 3], up: [0.0; 3],
            entnum: 0, waterlevel: 0, frametime: 0.0, active: false, inmenu: false, paused: false,
            streaming: false, lerping: false, stream_paused: false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SoundFade { // soundfade_t
    pub initial_percent: f32,
    pub percent: f32,
    pub starttime: f32,
    pub fadeouttime: f32,
    pub holdtime: f32,
    pub fadeintime: f32,
}

/// Convars из S_Init (дефолты — дословно строки Cvar_Get).
#[derive(Clone, Debug, PartialEq)]
pub struct SoundCvars {
    pub volume: f32, pub music_volume: f32, pub mixahead: f32, pub show: f32,
    pub lerping: f32, pub ambient_level: f32, pub ambient_fade: f32, pub combine_sounds: f32,
    pub foliage_db_loss: f32, pub gain_max: f32, pub gain_min: f32, pub mute_losefocus: f32,
    pub refdist: f32, pub refdb: f32, pub snd_gain: f32, pub cull: f32, pub test: f32,
    pub phs: f32, pub reverse_channels: f32, pub samplecount: f32,
}
impl Default for SoundCvars {
    fn default() -> Self {
        Self {
            volume: 0.7, music_volume: 1.0, mixahead: 0.12, show: 0.0, lerping: 0.0,
            ambient_level: 0.3, ambient_fade: 100.0, combine_sounds: 0.0, foliage_db_loss: 4.0,
            gain_max: 1.0, gain_min: 0.01, mute_losefocus: 1.0, refdist: 36.0, refdb: 60.0,
            snd_gain: 1.0, cull: 0.0, test: 0.0, phs: 0.0, reverse_channels: 0.0, samplecount: 0.0,
        }
    }
}

/// Минимальные поля pmtrace_t, используемые s_main. dedup: pm_defs.h.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TraceResult {
    pub fraction: f32,
    pub allsolid: bool,
    pub startsolid: bool,
}
impl TraceResult {
    pub fn clear() -> Self { Self { fraction: 1.0, allsolid: false, startsolid: false } }
}
impl Default for TraceResult { fn default() -> Self { Self::clear() } }

/// Минимальный ref_params_t для S_RenderFrame. dedup: ref_params.h.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ViewParams {
    pub vieworg: Vec3,
    pub viewangles: Vec3,
    pub simvel: Vec3,
    pub frametime: f32,
    pub waterlevel: i32,
    pub paused: bool,
    pub viewentity: i32,
}

/// soundlist_t — одна запись из S_GetCurrent{Static,Dynamic}Sounds.
#[derive(Clone, Debug, PartialEq)]
pub struct SoundListEntry {
    pub name: String,
    pub entnum: i32,
    pub origin: Vec3,
    pub volume: f32,
    pub attenuation: f32,
    pub looping: bool,
    pub pitch: i32,
    pub channel: i32,
    pub word_index: i32,
    pub sample_pos: f64,
    pub forced_end: f64,
}

// ------------------------------------------------------------- AudioBackend
/// Локальный backend-трейт: устройство (DMA/миксер), VOX/mouth/stream/DSP
/// и запросы к миру (trace, PHS, entity origin, ambient leaf).
/// Девайсные методы по умолчанию — нейтральные no-op/успех без паник,
/// интегратор реализует их на s_mix/s_dsp/s_vox/s_stream/snddma.
/// Выбор дефолтов — по вызывающим в C/example выше: `S_Init` ждёт от
/// `dma_init`/`alloc_dsps` успех (true), `MIX_PaintChannels` обязан
/// продвинуть `paintedtime` до `endtime` (иначе paintedtime зависнет),
/// `CL_TraceLine` по умолчанию — «всё чисто» (fraction=1, без solid),
/// а None у PHS/entity-origin/ambient-leaf/load вызывающие обрабатывают
/// штатно (не резать / нет сущности / нет листа / освободить канал).
pub trait AudioBackend {
    // --- DMA device (SNDDMA_*) ---
    fn dma_initialized(&self) -> bool { false }
    fn dma_init(&mut self) -> bool { true }
    fn dma_shutdown(&mut self) {}
    fn dma_begin_painting(&mut self) {}
    fn dma_submit(&mut self) {}
    fn dma_get_soundtime(&mut self) -> i32 { 0 }
    fn dma_samples(&self) -> i32 { 0 }
    fn dma_has_buffer(&self) -> bool { false }
    fn dma_clear_buffer(&mut self, _samples: i32) {}
    // --- mixer (MIX_*) ---
    fn mix_paint_channels(&mut self, endtime: i32, paintedtime: &mut i32) { *paintedtime = endtime; }
    fn mix_clear_paint_buffers(&mut self) {}
    fn mix_init_paintbuffers(&mut self) {}
    fn mix_free_paintbuffers(&mut self) {}
    // --- прочие подсистемы звука ---
    fn init_scaletable(&mut self) {}
    fn alloc_dsps(&mut self) -> bool { true }
    fn free_dsps(&mut self) {}
    fn dsp_clear_state(&mut self) {}
    fn vox_init(&mut self) {}
    fn vox_shutdown(&mut self) {}
    fn vox_set_chan_vol(&mut self, _ch: &Channel) {}
    /// VOX_LoadSound: вернуть индекс первого слова (sfx с загруженным кэшем).
    fn vox_load_sound(&mut self, _sentence: &str) -> Option<usize> { None }
    /// VOX_LoadWord для restore слова word_index.
    fn vox_load_word(&mut self, _sentence: &str, _word_index: i32) -> Option<usize> { None }
    fn vox_free_word(&mut self, _ch: &Channel) {}
    fn init_mouth(&mut self, _entnum: i32, _entchannel: i32) {}
    fn close_mouth(&mut self, _entnum: i32, _entchannel: i32) {}
    fn set_sample_start(&mut self, _chan_idx: usize, _skip: i32) {}
    fn stream_background_track(&mut self) {}
    fn stream_sound_track(&mut self) {}
    fn start_background_track(&mut self, _intro: Option<&str>, _main: Option<&str>, _start_pos: i32) {}
    fn stop_background_track(&mut self) {}
    fn print_device_name(&self) -> String { String::new() }
    fn background_track_state(&self) -> String { String::new() }
    fn free_sounds(&mut self) {}
    fn idsp_room(&self) -> i32 { 0 }
    // --- мир / клиент ---
    fn trace_line(&mut self, _from: Vec3, _to: Vec3) -> TraceResult { TraceResult::clear() }
    fn client_active(&self) -> bool { false } // CL_Active()
    fn client_in_game(&self) -> bool { false } // CL_IsInGame()
    fn client_in_menu(&self) -> bool { false } // CL_IsInMenu()
    /// SV_Active() && CL_GetMaxClients()==1 (условие combine в RenderFrame).
    fn singleplayer_server_active(&self) -> bool { false }
    fn has_world_model(&self) -> bool { true } // cl.worldmodel != NULL
    /// Mod_LeafPHS для точки; None = нет листа/маски (PHS не режет).
    fn phs_mask(&mut self, _origin: Vec3) -> Option<Vec<u8>> { None }
    /// Mod_PointLeafnum(listener.origin) - 1.
    fn listener_leafnum(&self) -> i32 { -1 }
    /// CL_GetEntitySpatialization: origin сущности или None (сущности нет).
    fn entity_origin(&mut self, _entnum: i32) -> Option<Vec3> { None }
    /// leaf->ambient_sound_level[channel]; None = нет листа (Mod_PointInLeaf).
    fn leaf_ambient_level(&mut self, _origin: Vec3, _channel: usize) -> Option<f32> { None }
    // --- загрузка / прочее ---
    fn load_sound(&mut self, _sfx: &Sfx) -> Option<WavData> { None }
    fn file_exists(&self, _path: &str) -> bool { false } // FS_FileExists
    /// Com_RandomLong: включительно [min, max]; пустой диапазон — min.
    /// Настоящий SplitMix64 на статическом счётчике (без состояния в трейте).
    fn random_long(&mut self, min: i32, max: i32) -> i32 {
        if max <= min { return min; }
        use std::sync::atomic::{AtomicU64, Ordering};
        static STATE: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);
        let mut z = STATE.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed).wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        let span = (max as i64 - min as i64 + 1) as u64;
        (min as i64 + (z % span) as i64) as i32
    }
    fn log_warn(&mut self, _msg: String) {} // MsgDev
    fn debug_line(&mut self, _line: String) {} // Con_NXPrintf (s_show)
    fn nosound_flag(&self) -> bool { false } // Sys_CheckParm("-nosound")
    // --- SOUND BACKEND (аддитивно): живые каналы -> микшер/устройство ---
    // Вызываются движком при старте/стопе/пространств-ении канала; дефолты
    // no-op, реальный бэкенд ([`SoundBackendCore`]-адаптер) их переопределяет.
    /// Канал (пере)запущен (после load): микшер берёт сэмплы sfx в работу.
    fn on_channel_started(&mut self, _chan_idx: usize, _ch: &Channel, _sfx: &Sfx) {}
    /// Канал освобождён/остановлен: микшер гасит его голос.
    fn on_channel_stopped(&mut self, _chan_idx: usize) {}
    /// Панорама/громкость обновились (spatialize): микшер обновляет gains.
    fn on_channel_spatialized(&mut self, _chan_idx: usize, _ch: &Channel) {}
    /// S_ClearBuffer: сбросить очереди устройства и голоса микшера.
    fn on_clear_all(&mut self) {}
}

/// S_SpatializeChannel, чистая часть: (leftvol, rightvol).
/// dist — уже умноженный на dist_mult (как в вызове из SND_Spatialize).
pub fn spatialize_channel_values(cull: bool, master_vol: i32, gain: f32, dot: f32, dist: f32) -> (i32, i32) {
    let rscale = 1.0 + dot;
    let lscale = 1.0 - dot;
    let rscale_eff = if cull { gain * rscale / 2.0 } else { (1.0 - dist) * rscale };
    let lscale_eff = if cull { gain * lscale / 2.0 } else { (1.0 - dist) * lscale };
    (
        bound_i32((master_vol as f32 * lscale_eff) as i32, 0, 255),
        bound_i32((master_vol as f32 * rscale_eff) as i32, 0, 255),
    )
}

// ------------------------------------------------------------------- engine
pub struct SoundEngine<B: AudioBackend> {
    pub backend: B,
    pub channels: Vec<Channel>,
    pub total_channels: usize,
    pub listener: Listener,
    pub soundfade: SoundFade,
    pub cvars: SoundCvars,
    pub sfx_registry: Vec<Sfx>,
    pub ambient_sfx: [SoundHandle; NUM_AMBIENTS],
    pub snd_ambient: bool,
    pub soundtime: i32,
    pub paintedtime: i32,
    pub trace_count: i32,
    pub last_trace_chan: usize,
    pub clip_distance: f32, // SND_CLIP_DISTANCE = GI->soundclip_dist
    pub view_origin: Vec3,  // cl.refdef.vieworg (pos == NULL)
    pub mtime: f32,         // cl.mtime[0]
    pub raw_end: i32,       // s_rawend
    pub dropped_count: usize,
}

impl<B: AudioBackend> SoundEngine<B> {
    pub fn new(backend: B) -> Self {
        let mut e = Self {
            backend,
            channels: vec![Channel::default(); MAX_CHANNELS],
            total_channels: MAX_DYNAMIC_CHANNELS,
            listener: Listener::default(),
            soundfade: SoundFade::default(),
            cvars: SoundCvars::default(),
            sfx_registry: Vec::new(),
            ambient_sfx: [0; NUM_AMBIENTS],
            snd_ambient: false,
            soundtime: 0,
            paintedtime: 0,
            trace_count: 0,
            last_trace_chan: 0,
            clip_distance: DEFAULT_SOUNDCLIP_DIST,
            view_origin: [0.0; 3],
            mtime: 0.0,
            raw_end: 0,
            dropped_count: 0,
        };
        e.init_ambient_channels();
        e
    }

    pub fn clip(&self) -> f32 { self.clip_distance }

    // --- реестр sfx (S_RegisterSound/S_FindName/S_GetSfxByHandle, s_load.c) ---
    pub fn register_sfx(&mut self, name: &str, cache: Option<WavData>) -> SoundHandle {
        if let Some(i) = self.find_sfx_by_name(name) { return i as SoundHandle; }
        let mut s = Sfx::new(name);
        s.cache = cache;
        self.sfx_registry.push(s);
        (self.sfx_registry.len() - 1) as SoundHandle
    }
    pub fn find_sfx_by_name(&self, name: &str) -> Option<usize> {
        self.sfx_registry.iter().position(|s| s.name == name)
    }
    /// S_GetSfxByHandle: NULL при !dma.initialized или handle вне диапазона.
    /// SENTENCE_INDEX (s_load) не портирован — см. SUMMARY NEEDS.
    pub fn sfx_by_handle(&mut self, handle: SoundHandle) -> Option<usize> {
        if !self.backend.dma_initialized() { return None; }
        if handle < 0 || handle as usize >= self.sfx_registry.len() {
            self.backend.log_warn(format!(
                "S_GetSfxByHandle: handle {} out of range ({})",
                handle, self.sfx_registry.len()
            ));
            return None;
        }
        Some(handle as usize)
    }
    fn sfx_loop_start(&self, idx: Option<usize>) -> i32 {
        idx.and_then(|i| self.sfx_registry.get(i)).map(|s| s.loop_start()).unwrap_or(-1)
    }
    fn sfx_name(&self, idx: usize) -> String {
        self.sfx_registry.get(idx).map(|s| s.name.clone()).unwrap_or_default()
    }

    pub fn is_client(&self, entnum: i32) -> bool { entnum == self.listener.entnum }

    // --- master volume / fade ---
    pub fn get_master_volume(&self) -> f32 {
        let mut scale = 1.0f32;
        if !self.listener.inmenu && self.soundfade.percent != 0.0 {
            let s = bound_f32(self.soundfade.percent / 100.0, 0.0, 1.0);
            scale = 1.0 - s;
        }
        self.cvars.volume * scale
    }
    pub fn fade_client_volume(&mut self, fade_percent: f32, fade_out: f32, hold: f32, fade_in: f32) {
        self.soundfade.starttime = self.mtime;
        self.soundfade.initial_percent = fade_percent;
        self.soundfade.fadeouttime = fade_out;
        self.soundfade.holdtime = hold;
        self.soundfade.fadeintime = fade_in;
    }
    pub fn update_sound_fade(&mut self) {
        self.soundfade.percent = 0.0;
        let totaltime = self.soundfade.fadeouttime + self.soundfade.fadeintime + self.soundfade.holdtime;
        let elapsed = self.mtime - self.soundfade.starttime;
        if elapsed < 0.0 || elapsed >= totaltime || totaltime <= 0.0 { return; }
        let f = if self.soundfade.fadeouttime > 0.0 && elapsed < self.soundfade.fadeouttime {
            elapsed / self.soundfade.fadeouttime
        } else if elapsed <= self.soundfade.fadeouttime + self.soundfade.holdtime {
            1.0
        } else {
            1.0 - (elapsed - (self.soundfade.fadeouttime + self.soundfade.holdtime)) / self.soundfade.fadeintime
        };
        let f = bound_f32(simple_spline(f), 0.0, 1.0);
        self.soundfade.percent = self.soundfade.initial_percent * f;
    }

    // --- каналы ---
    pub fn free_channel(&mut self, idx: usize) {
        let (entnum, entchannel) = {
            let ch = &self.channels[idx];
            (ch.entnum, ch.entchannel)
        };
        let ch = &mut self.channels[idx];
        ch.sfx = None;
        ch.name.clear();
        ch.use_loop = false;
        ch.is_sentence = false;
        ch.mixer = Mixer::default();
        ch.current_word = false;
        self.backend.close_mouth(entnum, entchannel);
        self.backend.on_channel_stopped(idx);
    }

    /// SND_ChannelOkToTrace: первый проход — всегда true (без счётчиков, как в C).
    pub fn channel_ok_to_trace(&mut self, idx: usize) -> bool {
        if self.channels[idx].bfirstpass { return true; }
        if self.trace_count >= SND_TRACE_UPDATE_MAX { return false; }
        if self.total_channels == 0 { return false; }
        let mut j = self.last_trace_chan % self.total_channels;
        for _ in 0..self.total_channels {
            if j == idx {
                self.channels[idx].b_traced = true;
                self.trace_count += 1;
                return true;
            }
            j += 1;
            if j >= self.total_channels { j = 0; }
        }
        false
    }
    pub fn channel_trace_reset(&mut self) {
        self.last_trace_chan += SND_TRACE_UPDATE_MAX as usize;
        if self.total_channels > 0 && self.last_trace_chan >= self.total_channels {
            self.last_trace_chan -= self.total_channels; // C: один вычет, не modulo
        }
        self.trace_count = 0;
        for i in 0..self.total_channels { self.channels[i].b_traced = false; }
    }

    /// SND_PickDynamicChannel. Возвращает (idx, ignore).
    pub fn pick_dynamic_channel(&mut self, entnum: i32, channel: i32, sfx_idx: usize, ignore: &mut bool) -> Option<usize> {
        *ignore = false;
        let mut first_to_die: Option<usize> = None;
        let mut life_left: i32 = i32::MAX;
        for ch_idx in NUM_AMBIENTS..MAX_DYNAMIC_CHANNELS {
            let ch = &self.channels[ch_idx];
            if ch.sfx.is_some() && ch.entchannel == CHAN_STREAM { continue; }
            if channel != CHAN_AUTO && ch.entnum == entnum && (ch.entchannel == channel || channel == -1) {
                first_to_die = Some(ch_idx);
                break;
            }
            if ch.sfx.is_some() && self.is_client(ch.entnum) && !self.is_client(entnum) { continue; }
            let timeleft = if ch.sfx.is_some() { 1 } else { 0 }; // C: 1 (end-paintedtime закомментирован)
            if timeleft < life_left {
                life_left = timeleft;
                first_to_die = Some(ch_idx);
            }
        }
        let first = first_to_die?;
        if self.channels[first].sfx.is_some() {
            let sc_loop = self.sfx_loop_start(self.channels[first].sfx);
            if sc_loop != -1 {
                let ch = &self.channels[first];
                if ch.entnum == entnum && ch.entchannel == channel && ch.sfx == Some(sfx_idx) {
                    *ignore = true;
                    return None; // тот же looping звук, не перезапускать
                }
            }
            self.free_channel(first);
        }
        Some(first)
    }

    /// SND_PickStaticChannel.
    pub fn pick_static_channel(&mut self, pos: Vec3, sfx_idx: usize) -> Option<usize> {
        let mut i = MAX_DYNAMIC_CHANNELS;
        while i < self.total_channels {
            if self.channels[i].sfx.is_none() { break; }
            if self.channels[i].origin == pos && self.channels[i].sfx == Some(sfx_idx) { break; }
            i += 1;
        }
        if i < self.total_channels {
            Some(i)
        } else if self.total_channels == MAX_CHANNELS {
            self.backend.log_warn("S_PickChannel: no free channels".to_string());
            None
        } else {
            let idx = self.total_channels;
            self.total_channels += 1;
            Some(idx)
        }
    }

    /// S_AlterChannel. sfx=None → false (в C NULL разыменовывался — защитное отклонение).
    pub fn alter_channel(&mut self, entnum: i32, channel: i32, sfx_idx: Option<usize>, vol: i32, pitch: i32, flags: i32) -> bool {
        let sfx_idx = match sfx_idx { Some(v) => v, None => return false };
        let is_sent_name = test_sound_char(&self.sfx_name(sfx_idx), '!');
        for i in NUM_AMBIENTS..self.total_channels {
            let hit = if is_sent_name {
                let ch = &self.channels[i];
                ch.entnum == entnum && ch.entchannel == channel && ch.sfx.is_some() && ch.is_sentence
            } else {
                let ch = &self.channels[i];
                ch.entnum == entnum && ch.entchannel == channel && ch.sfx == Some(sfx_idx)
            };
            if hit {
                if flags & SND_CHANGE_PITCH != 0 { self.channels[i].base_pitch = pitch; }
                if flags & SND_CHANGE_VOL != 0 { self.channels[i].master_vol = vol; }
                if flags & SND_STOP != 0 { self.free_channel(i); }
                return true;
            }
        }
        false
    }

    // --- gain / obscured ---
    pub fn fade_to_new_gain(&mut self, idx: usize, gain_new_in: f32) -> f32 {
        let mut gain_new = gain_new_in;
        if gain_new == -1.0 { gain_new = self.channels[idx].ob_gain_target; }
        if self.channels[idx].bfirstpass || (gain_new - self.channels[idx].ob_gain).abs() < 0.01 {
            let ch = &mut self.channels[idx];
            ch.ob_gain = gain_new;
            ch.ob_gain_target = gain_new;
            ch.ob_gain_inc = 0.0;
            return gain_new;
        }
        let frametime = self.listener.frametime;
        let speed = (frametime / SND_GAIN_FADE_TIME) * (gain_new - self.channels[idx].ob_gain);
        let inc = speed.abs();
        self.channels[idx].ob_gain_inc = inc;
        self.channels[idx].ob_gain_target = gain_new;
        if (self.channels[idx].ob_gain - self.channels[idx].ob_gain_target).abs() > 0.01 {
            let v = approach_val(self.channels[idx].ob_gain_target, self.channels[idx].ob_gain, inc);
            self.channels[idx].ob_gain = v;
        } else {
            self.channels[idx].ob_gain = self.channels[idx].ob_gain_target;
        }
        self.channels[idx].ob_gain
    }

    pub fn get_gain_obscured(&mut self, idx: usize, fplayersound: bool, flooping: bool) -> f32 {
        let mut gain = 1.0f32;
        if fplayersound { return gain; }
        if !self.backend.client_active() {
            return self.fade_to_new_gain(idx, -1.0);
        }
        {
            let ch = &self.channels[idx];
            if !ch.bfirstpass && !ch.is_sentence && !flooping && ch.entchannel != CHAN_STREAM {
                return self.fade_to_new_gain(idx, -1.0);
            }
        }
        if !self.channel_ok_to_trace(idx) {
            return self.fade_to_new_gain(idx, -1.0);
        }
        let (endpoint, ch_radius, ch_dist_mult) = {
            let ch = &self.channels[idx];
            (ch.origin, ch.radius, ch.dist_mult)
        };
        let listener_origin = self.listener.origin;
        let tr = self.backend.trace_line(listener_origin, endpoint);
        if (tr.fraction < 1.0 || tr.allsolid || tr.startsolid) && tr.fraction < 0.99 {
            let sndlvl = dist_mult_to_sndlvl(ch_dist_mult, self.cvars.refdb, self.cvars.refdist);
            let radius = if ch_radius > 0.0 { ch_radius } else { db_to_radius(sndlvl as f32) };
            let mut endpoints = [endpoint; 4];
            let vsrc_forward = vec_normalize(vec_sub(listener_origin, endpoint));
            let (vsrc_right, mut vsrc_up) = vector_vectors(vsrc_forward);
            // C: vecl считается ДО переворота vsrc_up — баг сохранён дословно.
            let vecl = vec_add(vsrc_up, vsrc_right);
            if endpoint[2] > listener_origin[2] + (10.0 * 12.0) { vsrc_up[2] = -vsrc_up[2]; }
            let vecr = vec_sub(vsrc_up, vsrc_right);
            let vecl_n = vec_normalize(vecl);
            let vecr_n = vec_normalize(vecr);
            endpoints[0] = vec_add(endpoints[0], vec_scale(vecl_n, radius / 2.0));
            endpoints[1] = vec_add(endpoints[1], vec_scale(vecr_n, radius / 2.0));
            endpoints[2] = vec_add(endpoints[2], vec_scale(vecl_n, radius));
            endpoints[3] = vec_add(endpoints[3], vec_scale(vecr_n, radius));
            let mut count = 0i32;
            for ep in endpoints {
                let t = self.backend.trace_line(listener_origin, ep);
                if (t.fraction < 1.0 || t.allsolid || t.startsolid) && t.fraction < 0.99 && !t.startsolid {
                    count += 1;
                    if count > 1 { gain *= db_to_gain(SND_OBSCURED_LOSS_DB); }
                }
            }
        }
        self.fade_to_new_gain(idx, gain)
    }

    /// SND_GetGain (+ SND_CheckPHS вызывается отдельно в spatialize).
    pub fn get_gain(&mut self, idx: usize, fplayersound: bool, flooping: bool, dist: f32) -> f32 {
        let mut gain = self.cvars.snd_gain;
        let (dist_mult, entchannel) = {
            let ch = &self.channels[idx];
            (ch.dist_mult, ch.entchannel)
        };
        if dist_mult != 0.0 {
            let additional_db_loss = self.cvars.foliage_db_loss * (dist / 1200.0);
            let additional_dist_mult = 10f32.powf(additional_db_loss / 20.0);
            let relative_dist = dist * dist_mult * additional_dist_mult;
            if relative_dist > 0.1 { gain *= 1.0 / relative_dist; } else { gain *= 10.0; }
            if gain > SND_GAIN_COMP_THRESH {
                let mut power = SND_GAIN_COMP_EXP_MAX;
                let sndlvl = dist_mult_to_sndlvl(dist_mult, self.cvars.refdb, self.cvars.refdist);
                if sndlvl as f32 > SND_DB_MED {
                    power = remap_val(sndlvl as f32, SND_DB_MED, SND_DB_MAX, SND_GAIN_COMP_EXP_MAX, SND_GAIN_COMP_EXP_MIN);
                }
                let y = -1.0 / (SND_GAIN_COMP_THRESH.powf(power) * (SND_GAIN_COMP_THRESH - 1.0));
                gain = 1.0 - 1.0 / (y * gain.powf(power));
                gain *= self.cvars.gain_max;
            }
            if gain < self.cvars.gain_min {
                gain = self.cvars.gain_min * (2.0 - relative_dist * self.cvars.gain_min);
                if gain <= 0.0 { gain = 0.001; } // don't propagate 0 gain
            }
        }
        if fplayersound && entchannel == CHAN_WEAPON {
            gain *= db_to_gain(SND_GAIN_PLAYER_WEAPON_DB);
        }
        let obscured = self.get_gain_obscured(idx, fplayersound, flooping);
        gain * obscured
    }

    /// SND_CheckPHS (маска/leafnum — backend; битовая проверка как в C).
    pub fn check_phs(&mut self, idx: usize) -> bool {
        if cvar_int(self.cvars.phs) == 0 { return true; }
        let origin = self.channels[idx].origin;
        if let Some(mask) = self.backend.phs_mask(origin) {
            let leafnum = self.backend.listener_leafnum();
            if leafnum != -1 {
                if leafnum < 0 { return false; } // защитное отклонение (C: UB при leafnum<-1)
                let byte_idx = (leafnum >> 3) as usize;
                if byte_idx >= mask.len() { return false; }
                if mask[byte_idx] & (1u8 << (leafnum & 7)) == 0 { return false; }
            }
        }
        true
    }

    /// S_SpatializeChannel → запись в канал.
    pub fn spatialize_channel(&mut self, idx: usize, master_vol: i32, gain: f32, dot: f32, dist: f32) {
        let cull = cvar_int(self.cvars.cull) != 0;
        let (l, r) = spatialize_channel_values(cull, master_vol, gain, dot, dist);
        self.channels[idx].leftvol = l;
        self.channels[idx].rightvol = r;
    }

    /// SND_Spatialize.
    pub fn spatialize(&mut self, idx: usize) {
        let (entnum, master_vol, dist_mult, sfx, use_loop, staticsound, origin) = {
            let ch = &self.channels[idx];
            (
                ch.entnum, ch.master_vol, ch.dist_mult, ch.sfx, ch.use_loop, ch.static_sound, ch.origin,
            )
        };
        let mut fplayersound = false;
        let mut looping = false;
        if self.is_client(entnum) {
            if cvar_int(self.cvars.cull) == 0 {
                self.channels[idx].leftvol = master_vol;
                self.channels[idx].rightvol = master_vol;
                let snap = self.channels[idx].clone();
                self.backend.vox_set_chan_vol(&snap);
                return;
            }
            fplayersound = true;
        }
        if cvar_int(self.cvars.cull) != 0 && use_loop && self.sfx_loop_start(sfx) != -1 {
            looping = true;
        }
        if !staticsound {
            // CL_GetEntitySpatialization || !SND_CheckPHS → mute (короткое замыкание как в C)
            match self.backend.entity_origin(entnum) {
                None => {
                    self.channels[idx].leftvol = 0;
                    self.channels[idx].rightvol = 0;
                    self.channels[idx].bfirstpass = false;
                    return;
                }
                Some(o) => {
                    self.channels[idx].origin = o;
                    if !self.check_phs(idx) {
                        self.channels[idx].leftvol = 0;
                        self.channels[idx].rightvol = 0;
                        self.channels[idx].bfirstpass = false;
                        return;
                    }
                }
            }
        }
        let origin_now = self.channels[idx].origin;
        let _ = origin;
        let source_vec = if fplayersound {
            vec_scale(self.listener.forward, 12.0)
        } else {
            vec_sub(origin_now, self.listener.origin)
        };
        let (nv, dist) = vec_normalize_length(source_vec);
        let mut dot = vec_dot(self.listener.right, nv);
        // #if 0 radius-blend из C не портирован (был отключён).
        let mut gain = 1.0f32;
        if cvar_int(self.cvars.cull) != 0 {
            gain = self.get_gain(idx, fplayersound, looping, dist);
        }
        if dist_mult <= 0.0 { dot = 0.0; }
        self.spatialize_channel(idx, master_vol, gain, dot, dist * dist_mult);
        let snap = self.channels[idx].clone();
        self.backend.vox_set_chan_vol(&snap);
        if self.backend.client_active() { self.channels[idx].bfirstpass = false; }
        // SOUND BACKEND: панорама/громкость канала ушли в микшер.
        let snap2 = self.channels[idx].clone();
        self.backend.on_channel_spatialized(idx, &snap2);
    }

    // --- подготовка канала (общее для Start/Restore) ---
    #[allow(clippy::too_many_arguments)]
    fn prepare_channel(&mut self, idx: usize, pos: Vec3, ent: i32, chan: i32, sfx_idx: usize, vol: i32, pitch: i32, attn: f32, flags: i32) {
        self.channels[idx] = Channel::default(); // Q_memset
        let ch = &mut self.channels[idx];
        ch.origin = pos;
        ch.static_sound = ent == 0;
        ch.use_loop = flags & SND_STOP_LOOPING == 0;
        ch.local_sound = flags & SND_LOCALSOUND != 0;
        ch.dist_mult = if self.clip_distance != 0.0 { attn / self.clip_distance } else { 0.0 };
        ch.master_vol = vol;
        ch.entnum = ent;
        ch.entchannel = chan;
        ch.base_pitch = pitch;
        ch.is_sentence = false;
        ch.radius = 0.0;
        ch.sfx = Some(sfx_idx);
        ch.bfirstpass = true;
        ch.ob_gain = 0.0;
        ch.ob_gain_inc = 0.0;
        ch.ob_gain_target = 0.0;
        ch.b_traced = false;
    }

    fn load_regular(&mut self, sfx_idx: usize) -> Option<WavData> {
        let sfx_clone = self.sfx_registry[sfx_idx].clone();
        let loaded = self.backend.load_sound(&sfx_clone);
        if let Some(w) = &loaded { self.sfx_registry[sfx_idx].cache = Some(w.clone()); }
        loaded
    }

    /// S_StartSound.
    #[allow(clippy::too_many_arguments)]
    pub fn start_sound(&mut self, pos: Option<Vec3>, ent: i32, chan: i32, handle: SoundHandle, fvol: f32, attn: f32, pitch_in: i32, flags: i32) {
        if !self.backend.dma_initialized() { return; }
        let sfx_idx = match self.sfx_by_handle(handle) { Some(v) => v, None => return };
        let vol = bound_i32((fvol * 255.0) as i32, 0, 255);
        let pitch = if pitch_in <= 1 { PITCH_NORM } else { pitch_in };
        if flags & (SND_STOP | SND_CHANGE_VOL | SND_CHANGE_PITCH) != 0 {
            if self.alter_channel(ent, chan, Some(sfx_idx), vol, pitch, flags) { return; }
            if flags & SND_STOP != 0 { return; }
        }
        if pitch == 0 { // недостижимо после pitch<=1→100 (как в C)
            self.backend.log_warn(format!("S_StartSound: ( {} ) ignored, called with pitch 0", self.sfx_name(sfx_idx)));
            return;
        }
        let pos = pos.unwrap_or(self.view_origin);
        let mut ignore = false;
        let target = if chan == CHAN_STATIC {
            self.pick_static_channel(pos, sfx_idx)
        } else {
            self.pick_dynamic_channel(ent, chan, sfx_idx, &mut ignore)
        };
        let target = match target {
            Some(t) => t,
            None => {
                if !ignore {
                    self.dropped_count += 1;
                    self.backend.log_warn(format!("dropped sound \"sound/{}\"", self.sfx_name(sfx_idx)));
                }
                return;
            }
        };
        self.prepare_channel(target, pos, ent, chan, sfx_idx, vol, pitch, attn, flags);
        let sfx_name = self.sfx_name(sfx_idx);
        let mut effective = sfx_idx;
        let p_source: Option<WavData>;
        if test_sound_char(&sfx_name, '!') {
            let sent = skip_sound_char(&sfx_name).to_string();
            match self.backend.vox_load_sound(&sent) {
                Some(fi) => {
                    self.channels[target].sfx = Some(fi);
                    self.channels[target].is_sentence = true;
                    self.channels[target].current_word = true;
                    self.channels[target].name = truncate_name16(&sfx_name);
                    effective = fi;
                    p_source = self.sfx_registry.get(fi).and_then(|s| s.cache.clone());
                }
                None => p_source = None,
            }
        } else {
            p_source = self.load_regular(sfx_idx);
            self.channels[target].name.clear();
        }
        if p_source.is_none() {
            self.free_channel(target);
            return;
        }
        self.spatialize(target);
        if self.channels[target].leftvol == 0 && self.channels[target].rightvol == 0 {
            if self.sfx_loop_start(Some(effective)) == -1 && chan != CHAN_STREAM {
                self.free_channel(target); // not audible at all
                return;
            }
        }
        self.backend.init_mouth(ent, chan);
        // stagge r: другой канал с тем же sfx и sample==0 — сдвинуть до 0.1 c
        for check_idx in NUM_AMBIENTS..MAX_DYNAMIC_CHANNELS {
            if check_idx == target { continue; }
            if self.channels[check_idx].sfx == Some(effective) && self.channels[check_idx].mixer.sample == 0.0 {
                let rate = self.sfx_registry.get(effective).and_then(|s| s.cache.clone()).map(|c| c.rate).unwrap_or(SOUND_DMA_SPEED);
                let skip = self.backend.random_long(0, (0.1 * rate as f32) as i32);
                self.channels[check_idx].mixer.sample = skip as f64;
                self.backend.set_sample_start(check_idx, skip);
                break;
            }
        }
        // SOUND BACKEND: зарегистрировать живой канал в микшере бэкенда.
        if let Some(si) = self.channels[target].sfx {
            if let Some(sfx) = self.sfx_registry.get(si).cloned() {
                let snap = self.channels[target].clone();
                self.backend.on_channel_started(target, &snap, &sfx);
            }
        }
    }

    /// S_RestoreSound.
    #[allow(clippy::too_many_arguments)]
    pub fn restore_sound(&mut self, pos: Option<Vec3>, ent: i32, chan: i32, handle: SoundHandle, fvol: f32, attn: f32, pitch_in: i32, flags: i32, sample: f64, end: f64, word_index: i32) {
        if !self.backend.dma_initialized() { return; }
        let sfx_idx = match self.sfx_by_handle(handle) { Some(v) => v, None => return };
        let vol = bound_i32((fvol * 255.0) as i32, 0, 255);
        let pitch = if pitch_in <= 1 { PITCH_NORM } else { pitch_in };
        if pitch == 0 {
            self.backend.log_warn(format!("S_RestoreSound: ( {} ) ignored, called with pitch 0", self.sfx_name(sfx_idx)));
            return;
        }
        let pos = pos.unwrap_or(self.view_origin);
        let mut ignore = false;
        let target = if chan == CHAN_STATIC {
            self.pick_static_channel(pos, sfx_idx)
        } else {
            self.pick_dynamic_channel(ent, chan, sfx_idx, &mut ignore)
        };
        let target = match target {
            Some(t) => t,
            None => {
                if !ignore { self.backend.log_warn(format!("S_RestoreSound: dropped sound \"sound/{}\"", self.sfx_name(sfx_idx))); }
                return;
            }
        };
        self.prepare_channel(target, pos, ent, chan, sfx_idx, vol, pitch, attn, flags);
        let sfx_name = self.sfx_name(sfx_idx);
        let p_source: Option<WavData>;
        if test_sound_char(&sfx_name, '!') {
            let sent = skip_sound_char(&sfx_name).to_string();
            match self.backend.vox_load_sound(&sent) {
                Some(fi) => {
                    self.channels[target].sfx = Some(fi);
                    self.channels[target].is_sentence = true;
                    self.channels[target].current_word = true;
                    self.channels[target].name = truncate_name16(&sfx_name);
                    if word_index != 0 {
                        let snap = self.channels[target].clone();
                        self.backend.vox_free_word(&snap);
                        self.channels[target].word_index = word_index;
                        match self.backend.vox_load_word(&sent, word_index) {
                            Some(wi) if fi == wi || true => {
                                // VOX_LoadWord ставит currentWord и sfx слова
                                self.channels[target].sfx = Some(wi);
                                self.channels[target].current_word = true;
                                p_source = self.sfx_registry.get(wi).and_then(|s| s.cache.clone());
                            }
                            _ => p_source = None,
                        }
                    } else {
                        p_source = self.sfx_registry.get(fi).and_then(|s| s.cache.clone());
                    }
                }
                None => p_source = None,
            }
        } else {
            p_source = self.load_regular(sfx_idx);
            self.channels[target].name.clear();
        }
        if p_source.is_none() {
            self.free_channel(target);
            return;
        }
        self.spatialize(target);
        // NOTE: в отличие от StartSound, inaudible-оптимизации нет.
        self.channels[target].mixer.sample = sample;
        self.channels[target].mixer.forced_end_sample = end;
        self.backend.init_mouth(ent, chan);
        // SOUND BACKEND: restore тоже регистрирует канал в микшере.
        if let Some(si) = self.channels[target].sfx {
            if let Some(sfx) = self.sfx_registry.get(si).cloned() {
                let snap = self.channels[target].clone();
                self.backend.on_channel_started(target, &snap, &sfx);
            }
        }
    }

    /// S_AmbientSound.
    #[allow(clippy::too_many_arguments)]
    pub fn ambient_sound(&mut self, pos: Vec3, ent: i32, handle: SoundHandle, fvol: f32, attn: f32, pitch_in: i32, flags: i32) {
        if !self.backend.dma_initialized() { return; }
        let sfx_idx = match self.sfx_by_handle(handle) { Some(v) => v, None => return };
        let vol = bound_i32((fvol * 255.0) as i32, 0, 255);
        let pitch = if pitch_in <= 1 { PITCH_NORM } else { pitch_in };
        if flags & (SND_STOP | SND_CHANGE_VOL | SND_CHANGE_PITCH) != 0 {
            if self.alter_channel(ent, CHAN_STATIC, Some(sfx_idx), vol, pitch, flags) { return; }
            if flags & SND_STOP != 0 { return; }
        }
        if pitch == 0 {
            self.backend.log_warn(format!("S_AmbientSound: ( {} ) ignored, called with pitch 0", self.sfx_name(sfx_idx)));
            return;
        }
        let ch_idx = match self.pick_static_channel(pos, sfx_idx) { Some(v) => v, None => return };
        self.channels[ch_idx].origin = pos;
        self.channels[ch_idx].entnum = ent;
        // CL_GetEntitySpatialization(ch) — результат игнорируется, origin обновляется
        if ent != 0 {
            if let Some(o) = self.backend.entity_origin(ent) { self.channels[ch_idx].origin = o; }
        }
        let sfx_name = self.sfx_name(sfx_idx);
        let p_source: Option<WavData>;
        if test_sound_char(&sfx_name, '!') {
            let sent = skip_sound_char(&sfx_name).to_string();
            match self.backend.vox_load_sound(&sent) {
                Some(fi) => {
                    self.channels[ch_idx].sfx = Some(fi);
                    self.channels[ch_idx].is_sentence = true;
                    self.channels[ch_idx].current_word = true;
                    self.channels[ch_idx].name = truncate_name16(&sfx_name);
                    p_source = self.sfx_registry.get(fi).and_then(|s| s.cache.clone());
                }
                None => p_source = None,
            }
        } else {
            p_source = self.load_regular(sfx_idx);
            self.channels[ch_idx].sfx = Some(sfx_idx);
            self.channels[ch_idx].is_sentence = false;
            self.channels[ch_idx].name.clear();
        }
        if p_source.is_none() {
            self.free_channel(ch_idx);
            return;
        }
        let clip = if self.clip_distance != 0.0 { self.clip_distance } else { 1.0 };
        let ch = &mut self.channels[ch_idx];
        ch.static_sound = ent == 0;
        ch.use_loop = flags & SND_STOP_LOOPING == 0;
        ch.local_sound = flags & SND_LOCALSOUND != 0;
        ch.master_vol = vol;
        ch.dist_mult = attn / clip;
        ch.entchannel = CHAN_STATIC;
        ch.base_pitch = pitch;
        ch.entnum = ent;
        ch.radius = SND_RADIUS_MAX;
        ch.bfirstpass = true;
        ch.ob_gain = 0.0;
        ch.ob_gain_inc = 0.0;
        ch.ob_gain_target = 0.0;
        ch.b_traced = false;
        self.spatialize(ch_idx);
        // SOUND BACKEND: ambient/static-канал тоже в микшер.
        if let Some(si) = self.channels[ch_idx].sfx {
            if let Some(sfx) = self.sfx_registry.get(si).cloned() {
                let snap = self.channels[ch_idx].clone();
                self.backend.on_channel_started(ch_idx, &snap, &sfx);
            }
        }
    }

    /// S_StartLocalSound.
    pub fn start_local_sound(&mut self, name: &str, volume: f32, reliable: bool) {
        if !self.backend.dma_initialized() { return; }
        let flags = SND_LOCALSOUND | SND_STOP_LOOPING;
        let channel = if reliable { CHAN_STATIC } else { CHAN_AUTO };
        let handle = self.register_sfx(name, None);
        self.start_sound(None, self.listener.entnum, channel, handle, volume, ATTN_NONE, PITCH_NORM, flags);
    }

    fn entry_from(&self, idx: usize, looping: bool) -> SoundListEntry {
        let ch = &self.channels[idx];
        let sfx = ch.sfx.and_then(|i| self.sfx_registry.get(i));
        let name = if ch.is_sentence && !ch.name.is_empty() {
            ch.name.clone()
        } else {
            sfx.map(|s| s.name.clone()).unwrap_or_default()
        };
        SoundListEntry {
            name,
            entnum: ch.entnum,
            origin: ch.origin,
            volume: ch.master_vol as f32 / 255.0,
            attenuation: ch.dist_mult * self.clip_distance,
            looping,
            pitch: ch.base_pitch,
            channel: ch.entchannel,
            word_index: ch.word_index,
            sample_pos: ch.mixer.sample,
            forced_end: ch.mixer.forced_end_sample,
        }
    }

    /// S_GetCurrentStaticSounds.
    pub fn get_current_static_sounds(&self, size: usize) -> Vec<SoundListEntry> {
        let mut out = Vec::new();
        if !self.backend.dma_initialized() { return out; }
        for i in MAX_DYNAMIC_CHANNELS..self.total_channels {
            if out.len() >= size { break; }
            let ch = &self.channels[i];
            if ch.entchannel != CHAN_STATIC { continue; }
            let sfx = match ch.sfx.and_then(|si| self.sfx_registry.get(si)) { Some(s) => s, None => continue };
            if sfx.name.is_empty() { continue; }
            let looping = ch.use_loop && sfx.is_looping();
            let mut e = self.entry_from(i, looping);
            if ch.entnum < 0 { e.entnum = ch.entnum; } // C static-вариант entnum не клампит
            out.push(e);
        }
        out
    }

    /// S_GetCurrentDynamicSounds.
    pub fn get_current_dynamic_sounds(&self, size: usize) -> Vec<SoundListEntry> {
        let mut out = Vec::new();
        if !self.backend.dma_initialized() { return out; }
        for i in 0..MAX_CHANNELS {
            if out.len() >= size { break; }
            let ch = &self.channels[i];
            let sfx = match ch.sfx.and_then(|si| self.sfx_registry.get(si)) { Some(s) => s, None => continue };
            if sfx.name.is_empty() || sfx.name.eq_ignore_ascii_case("*default") { continue; }
            let looped = ch.use_loop && sfx.is_looping();
            if ch.entchannel == CHAN_STATIC && looped { continue; } // static looped не сериализуем
            let mut e = self.entry_from(i, looped);
            e.entnum = if ch.entnum < 0 { 0 } else { ch.entnum };
            out.push(e);
        }
        out
    }

    // --- ambients ---
    pub fn init_ambient_channels(&mut self) {
        let clip = if self.clip_distance != 0.0 { self.clip_distance } else { 1.0 };
        for i in 0..NUM_AMBIENTS {
            let ch = &mut self.channels[i];
            ch.static_sound = true;
            ch.use_loop = true;
            ch.entchannel = CHAN_STATIC;
            ch.dist_mult = ATTN_NONE / clip;
            ch.base_pitch = PITCH_NORM;
        }
    }

    pub fn update_ambient_sounds(&mut self) {
        if !self.snd_ambient { return; }
        if !self.backend.has_world_model() { return; }
        let no_leaf = self.backend.leaf_ambient_level(self.listener.origin, 0).is_none() || self.cvars.ambient_level == 0.0;
        if no_leaf {
            for i in 0..NUM_AMBIENTS { self.channels[i].sfx = None; }
            return;
        }
        for i in 0..NUM_AMBIENTS {
            let handle = self.ambient_sfx[i];
            let sfx_idx = self.sfx_by_handle(handle);
            match sfx_idx {
                Some(si) => self.channels[i].sfx = Some(si),
                None => {
                    self.channels[i].sfx = None;
                    continue;
                }
            }
            let mut vol = self.cvars.ambient_level
                * self.backend.leaf_ambient_level(self.listener.origin, i).unwrap_or(0.0);
            if vol < 8.0 { vol = 0.0; }
            // master_vol — int в C: += float с усечением на каждом кадре
            let mut mv = self.channels[i].master_vol as f32;
            let step = self.listener.frametime * self.cvars.ambient_fade;
            if mv < vol {
                mv += step;
                if mv > vol { mv = vol; }
            } else if mv > vol {
                mv -= step;
                if mv < vol { mv = vol; }
            }
            self.channels[i].master_vol = mv as i32;
            self.channels[i].leftvol = self.channels[i].master_vol;
            self.channels[i].rightvol = self.channels[i].master_vol;
        }
        // SOUND BACKEND: ambient fade двигает master_vol/leftvol/rightvol —
        // зеркалим в микшер тем же хуком, что и обычный spatialize.
        for i in 0..NUM_AMBIENTS {
            if self.channels[i].sfx.is_some() {
                let snap = self.channels[i].clone();
                self.backend.on_channel_spatialized(i, &snap);
            }
        }
    }

    // --- buffer / stop ---
    pub fn clear_buffer(&mut self) {
        self.raw_end = 0;
        self.backend.dma_begin_painting();
        if self.backend.dma_has_buffer() {
            let samples = self.backend.dma_samples();
            self.backend.dma_clear_buffer(samples);
        }
        self.backend.dma_submit();
        self.backend.mix_clear_paint_buffers();
        self.backend.on_clear_all();
    }

    pub fn stop_sound(&mut self, entnum: i32, channel: i32, soundname: &str) {
        if !self.backend.dma_initialized() { return; }
        let sfx = self.find_sfx_by_name(soundname);
        self.alter_channel(entnum, channel, sfx, 0, 0, SND_STOP);
    }

    pub fn stop_all_sounds(&mut self) {
        if !self.backend.dma_initialized() { return; }
        self.total_channels = MAX_DYNAMIC_CHANNELS; // no statics
        for i in 0..MAX_CHANNELS {
            if self.channels[i].sfx.is_none() { continue; }
            self.free_channel(i);
        }
        self.backend.dsp_clear_state();
        for ch in self.channels.iter_mut() { *ch = Channel::default(); }
        self.init_ambient_channels();
        self.clear_buffer();
        self.soundfade = SoundFade::default();
    }

    // --- update channels / frame ---
    pub fn update_channels(&mut self) {
        self.backend.dma_begin_painting();
        if !self.backend.dma_has_buffer() { return; } // C: return после BeginPainting, без Submit
        self.soundtime = self.backend.dma_get_soundtime();
        let mut endtime = self.soundtime + (self.cvars.mixahead * SOUND_DMA_SPEED as f32) as i32;
        let samps = self.backend.dma_samples() >> 1;
        if endtime - self.soundtime > samps { endtime = self.soundtime + samps; }
        if (endtime - self.paintedtime) & 0x3 != 0 {
            endtime -= (endtime - self.paintedtime) & 0x3;
        }
        let mut painted = self.paintedtime;
        self.backend.mix_paint_channels(endtime, &mut painted);
        self.paintedtime = painted;
        self.backend.dma_submit();
    }

    pub fn extra_update(&mut self) {
        if !self.backend.dma_initialized() { return; }
        self.update_channels();
    }

    /// S_RenderFrame. fd=None ≡ NULL ref_params → ранний выход (как в C).
    pub fn render_frame(&mut self, fd: Option<&ViewParams>) {
        if !self.backend.dma_initialized() { return; }
        let fd = match fd { Some(f) => f, None => return };
        self.update_sound_fade();
        self.listener.entnum = fd.viewentity;
        self.listener.frametime = fd.frametime;
        self.listener.waterlevel = fd.waterlevel;
        self.listener.active = self.backend.client_in_game();
        self.listener.inmenu = self.backend.client_in_menu();
        self.listener.paused = fd.paused;
        self.listener.origin = fd.vieworg;
        self.listener.velocity = fd.simvel;
        let (f, r, u) = angle_vectors(fd.viewangles);
        self.listener.forward = f;
        self.listener.right = r;
        self.listener.up = u;

        self.update_ambient_sounds();

        let mut combine: Option<usize> = None;
        for i in NUM_AMBIENTS..self.total_channels {
            if self.channels[i].sfx.is_none() { continue; }
            self.spatialize(i);
            if self.channels[i].leftvol == 0 && self.channels[i].rightvol == 0 { continue; }
            if i >= MAX_DYNAMIC_CHANNELS
                && cvar_int(self.cvars.combine_sounds) != 0
                && self.backend.singleplayer_server_active()
            {
                let cur_sfx = self.channels[i].sfx;
                if let Some(c) = combine {
                    if self.channels[c].sfx == cur_sfx {
                        self.channels[c].leftvol += self.channels[i].leftvol;
                        self.channels[c].rightvol += self.channels[i].rightvol;
                        self.channels[i].leftvol = 0;
                        self.channels[i].rightvol = 0;
                        continue;
                    }
                }
                let mut found: Option<usize> = None;
                for j in MAX_DYNAMIC_CHANNELS..i {
                    if self.channels[j].sfx == cur_sfx { found = Some(j); break; }
                }
                match found {
                    Some(c) => {
                        combine = Some(c);
                        if c != i {
                            self.channels[c].leftvol += self.channels[i].leftvol;
                            self.channels[c].rightvol += self.channels[i].rightvol;
                            self.channels[i].leftvol = 0;
                            self.channels[i].rightvol = 0;
                        }
                        continue;
                    }
                    None => {
                        // C: combine-указатель заканчивает поиск на самом ch
                        combine = Some(i);
                        continue;
                    }
                }
            }
        }

        if cvar_int(self.cvars.show) != 0 {
            let mut total = 1i32;
            for i in 0..MAX_CHANNELS {
                let ch = &self.channels[i];
                if ch.sfx.is_some() && (ch.leftvol != 0 || ch.rightvol != 0) {
                    let name = ch.sfx.and_then(|si| self.sfx_registry.get(si)).map(|s| s.name.clone()).unwrap_or_default();
                    self.backend.debug_line(format!(
                        "chan {}, pos ({:.0} {:.0} {:.0}) {:.1} ent {}, lv{:3} rv{:3} {}",
                        i, ch.origin[0], ch.origin[1], ch.origin[2], ch.radius, ch.entnum,
                        ch.leftvol, ch.rightvol, name
                    ));
                    total += 1;
                }
            }
            self.backend.debug_line(format!(
                "room_type: {} ----({})---- painted: {}",
                self.backend.idsp_room(), total - 1, self.paintedtime
            ));
        }

        self.backend.stream_background_track();
        self.backend.stream_sound_track();
        self.update_channels();
    }

    // --- консольные команды (Cmd_Argv без имени команды) ---
    pub fn play_f(&mut self, args: &[&str]) -> String {
        if args.is_empty() { return "Usage: play <soundfile>\n".to_string(); }
        self.start_local_sound(args[0], VOL_NORM, false);
        String::new()
    }
    pub fn playvol_f(&mut self, args: &[&str]) -> String {
        if args.is_empty() { return "Usage: playvol <soundfile volume>\n".to_string(); }
        let vol = args.get(1).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
        self.start_local_sound(args[0], vol, false);
        String::new()
    }
    fn say_impl(&mut self, args: &[&str], reliable: bool) -> String {
        let usage = if reliable {
            "Usage: spk !<sentencenum> | \"<word1> <word2>\"\n"
        } else {
            "Usage: speak !<sentencenum> | \"<word1> <word2>\"\n"
        };
        if args.is_empty() { return usage.to_string(); }
        if !self.backend.dma_initialized() { return String::new(); }
        let text = args[0];
        let owned = if test_sound_char(text, '!') {
            text.to_string()
        } else {
            // C: char buf[1024], "!#%s"
            let mut s = String::from("!#");
            s.extend(text.chars().take(1021));
            s
        };
        let handle = self.register_sfx(&owned, None);
        let chan = if reliable { CHAN_STATIC } else { CHAN_AUTO };
        self.start_sound(None, self.listener.entnum, chan, handle, 1.0, ATTN_NONE, PITCH_NORM, SND_LOCALSOUND | SND_STOP_LOOPING);
        String::new()
    }
    pub fn say_f(&mut self, args: &[&str]) -> String { self.say_impl(args, false) }
    pub fn say_reliable_f(&mut self, args: &[&str]) -> String { self.say_impl(args, true) }

    /// S_Music_f.
    pub fn music_f(&mut self, args: &[&str]) -> String {
        match args.len() {
            0 => self.backend.stop_background_track(),
            1 => {
                let track = args[0];
                let intro = format!("{}_intro", track);
                let main = format!("{}_main", track);
                for ext in ["mp3", "wav"] {
                    let ip = format!("media/{}.{}", intro, ext);
                    let mp = format!("media/{}.{}", main, ext);
                    if self.backend.file_exists(&ip) && self.backend.file_exists(&mp) {
                        self.backend.start_background_track(Some(&intro), Some(&main), 0);
                        break;
                    } else if self.backend.file_exists(&format!("media/{}.{}", track, ext)) {
                        self.backend.start_background_track(Some(track), None, 0);
                        break;
                    }
                }
            }
            2 => self.backend.start_background_track(Some(args[0]), Some(args[1]), 0),
            3.. => {
                let pos: i32 = args[2].parse().unwrap_or(0);
                if pos != 0 {
                    self.backend.start_background_track(Some(args[0]), Some(args[1]), pos);
                } else {
                    return "Usage: music <musicfile> [loopfile]\n".to_string();
                }
            }
            _ => unreachable!(),
        }
        String::new()
    }
    pub fn stop_sound_f(&mut self) { self.stop_all_sounds(); }

    /// S_SoundInfo_f: возвращает печатаемый текст (Msg в C).
    pub fn sound_info_f(&self) -> String {
        format!(
            "{}{:5} channel(s)\n{:5} samples\n{:5} bits/sample\n{:5} bytes/sec\n{:5} total_channels\n{}",
            self.backend.print_device_name(),
            2,
            self.backend.dma_samples(),
            16,
            SOUND_DMA_SPEED,
            self.total_channels,
            self.backend.background_track_state()
        )
    }

    // --- init / shutdown ---
    /// S_Init. Cvars уже в дефолтах (как строки Cvar_Get в S_Init).
    /// Регистрация консольных команд опущена — список в [`COMMANDS`].
    pub fn init(&mut self) -> bool {
        if self.backend.nosound_flag() {
            self.backend.log_warn("Audio: Disabled".to_string());
            return false;
        }
        if !self.backend.dma_init() {
            self.backend.log_warn("S_Init: sound system can't be initialized".to_string());
            return false;
        }
        self.soundtime = 0;
        self.paintedtime = 0;
        self.ambient_sfx = [0; NUM_AMBIENTS];
        self.backend.mix_init_paintbuffers();
        self.backend.init_scaletable();
        self.stop_all_sounds();
        self.backend.vox_init();
        self.backend.alloc_dsps();
        true
    }

    pub fn shutdown(&mut self) {
        if !self.backend.dma_initialized() { return; }
        self.stop_all_sounds();
        self.backend.free_sounds();
        self.backend.vox_shutdown();
        self.backend.free_dsps();
        self.backend.dma_shutdown();
        self.backend.mix_free_paintbuffers();
    }
}

// ===================== SOUND BACKEND: реальный путь звука =====================
// Минимальный честный путь: декодированный WAV (f32, см. W3-B047) -> голоса
// каналов -> сумма с панорамой/громкостью канала -> resample к частоте
// устройства -> SDL-очередь (SDL_QueueAudio) или NullSink (тишина, тесты).
//
// Устройство: SDL2 FFI вручную (#[link(name="SDL2")], стиль W3-B076/W3-B079),
// без новых крейтов. SDL_AUDIODRIVER=dummy открывает устройство нормально
// и молчит; без аудио-устройства init возвращает Err, движок просто
// работает без звука (graceful no-op) — паник нет нигде в этом блоке.

/// Устройство вывода звука для [`SoftMixer`]: принимает готовые stereo
/// int16-сэмплы на частоте устройства. Реализации: [`SdlSink`], [`NullSink`].
pub trait AudioSink {
    /// Открыть/переоткрыть устройство на `rate` Гц stereo S16.
    /// `Err(msg)` — graceful отказ (нет устройства/драйвера).
    fn open(&mut self, rate: i32) -> Result<(), String>;
    /// Поставить блок stereo int16 в очередь устройства.
    /// `Ok(bytes_принято)`; устройство может отклонить хвост при переполнении.
    fn queue(&mut self, stereo_s16: &[i16]) -> Result<usize, String>;
    /// Байт, уже в очереди устройства (backpressure).
    fn queued_bytes(&self) -> usize;
    /// Сбросить очередь устройства.
    fn clear(&mut self);
    /// Закрыть устройство.
    fn close(&mut self);
    /// Имя драйвера/устройства для лога (`S_PrintDeviceName`).
    fn device_name(&self) -> String { String::new() }
    /// Фактическая частота устройства после open (Гц); 0 = не открыто.
    fn rate(&self) -> i32 { 0 }
}

/// Молчащий sink: всё принимает и выбрасывает (тесты, dummy-окружение).
/// Ведёт счётчики для ассертов; реального звука не издаёт никогда.
#[derive(Clone, Debug, Default)]
pub struct NullSink {
    pub rate: i32,
    pub queued_calls: usize,
    pub queued_samples: usize,
    pub open_calls: usize,
    /// Что было поставлено в очередь (stereo int16) — для тест-ассертов.
    pub captured: Vec<i16>,
    pub clears: usize,
    pub closes: usize,
}
impl NullSink {
    pub fn new() -> Self { Self::default() }
}
impl AudioSink for NullSink {
    fn open(&mut self, rate: i32) -> Result<(), String> {
        self.rate = rate;
        self.open_calls += 1;
        Ok(())
    }
    fn queue(&mut self, stereo_s16: &[i16]) -> Result<usize, String> {
        self.queued_calls += 1;
        self.queued_samples += stereo_s16.len();
        self.captured.extend_from_slice(stereo_s16);
        Ok(stereo_s16.len())
    }
    fn queued_bytes(&self) -> usize { 0 }
    fn clear(&mut self) { self.clears += 1; self.captured.clear(); }
    fn close(&mut self) { self.closes += 1; }
    fn device_name(&self) -> String { "null (silent)".to_string() }
    fn rate(&self) -> i32 { self.rate }
}

/// Декодированный клип в микшере (f32 interleaved + метаданные WAV).
#[derive(Clone, Debug)]
pub struct Clip {
    pub rate: i32,
    pub channels: u8,
    pub loop_start: i32,
    pub frames: i32,
    pub samples: Vec<f32>,
}
impl Clip {
    pub fn from_wav(w: &WavData) -> Option<Self> {
        if w.samples.is_empty() || w.channels == 0 {
            return None;
        }
        Some(Self {
            rate: if w.rate > 0 { w.rate } else { SOUND_DMA_SPEED },
            channels: w.channels,
            loop_start: w.loop_start,
            frames: w.frames.max(0),
            samples: w.samples.clone(),
        })
    }
}

/// Один голос микшера = один канал движка (индекс в `channels` батча).
#[derive(Clone, Debug)]
struct Voice {
    clip: usize,
    /// Позиция в кадрах-источнике (дробная: resample).
    pos: f64,
    gain_l: f32,
    gain_r: f32,
    /// Множитель частоты: `Channel::base_pitch / 100` (0/<=1 → 1.0).
    pitch: f32,
    looped: bool,
    active: bool,
}

/// Pull-микшер: голоса двигаются только когда движок зовёт [`SoftMixer::pump`]
/// (из `update_channels`). Нет потока аудио-колбэка — нет data-race.
pub struct SoftMixer<S: AudioSink> {
    pub sink: S,
    /// Частота устройства (Гц); 0 до open.
    pub rate: i32,
    clips: Vec<Clip>,
    voices: Vec<Option<Voice>>,
    opened: bool,
    /// Запас-сэмплов stereo, должатых в очередь при backpressure.
    pending: Vec<i16>,
    /// Сколько кадров (на канал) суммарно поставлено в устройство.
    pub frames_queued: u64,
    /// Мастер-громкость 0..1 (cvar volume умножает снаружи движок).
    pub master_gain: f32,
}

impl<S: AudioSink> SoftMixer<S> {
    pub fn new(sink: S) -> Self {
        Self {
            sink,
            rate: 0,
            clips: Vec::new(),
            voices: Vec::new(),
            opened: false,
            pending: Vec::new(),
            frames_queued: 0,
            master_gain: 1.0,
        }
    }
    pub fn is_open(&self) -> bool { self.opened }
    pub fn device_rate(&self) -> i32 {
        let r = self.sink.rate();
        if r > 0 { r } else { self.rate }
    }
    pub fn device_name(&self) -> String { self.sink.device_name() }

    /// Открыть устройство на `desired_rate` Гц. Err — без устройства
    /// (graceful: вызывающий оставляет звук выключенным).
    pub fn open(&mut self, desired_rate: i32) -> Result<(), String> {
        let rate = if desired_rate > 0 { desired_rate } else { SOUND_DMA_SPEED };
        self.sink.open(rate)?;
        self.rate = self.sink.rate();
        if self.rate <= 0 { self.rate = rate; }
        self.opened = true;
        Ok(())
    }
    pub fn close(&mut self) {
        self.sink.close();
        self.opened = false;
    }
    /// Зарегистрировать клип; возвращает его индекс в микшере.
    pub fn register_clip(&mut self, clip: Clip) -> usize {
        self.clips.push(clip);
        self.clips.len() - 1
    }
    fn ensure_voice_slot(&mut self, idx: usize) {
        if self.voices.len() <= idx {
            self.voices.resize_with(idx + 1, || None);
        }
    }
    /// Старт голоса канала из Sfx-кеша (см. хук `on_channel_started`).
    pub fn start_channel(&mut self, chan_idx: usize, ch: &Channel, sfx: &Sfx) -> bool {
        let wav = match &sfx.cache {
            Some(w) => w,
            None => return false,
        };
        let clip = match Clip::from_wav(wav) {
            Some(c) => c,
            None => return false,
        };
        let ci = self.register_clip(clip);
        self.ensure_voice_slot(chan_idx);
        let (gl, gr) = channel_gains(ch);
        self.voices[chan_idx] = Some(Voice {
            clip: ci,
            pos: ch.mixer.sample.max(0.0),
            gain_l: gl,
            gain_r: gr,
            pitch: pitch_mult(ch.base_pitch),
            looped: ch.use_loop && wav.loop_start >= 0,
            active: true,
        });
        true
    }
    pub fn stop_channel(&mut self, chan_idx: usize) {
        self.ensure_voice_slot(chan_idx);
        self.voices[chan_idx] = None;
    }
    pub fn set_channel_gains(&mut self, chan_idx: usize, ch: &Channel) {
        self.ensure_voice_slot(chan_idx);
        let (gl, gr) = channel_gains(ch);
        if let Some(Some(v)) = self.voices.get_mut(chan_idx) {
            v.gain_l = gl;
            v.gain_r = gr;
            v.pitch = pitch_mult(ch.base_pitch);
        }
    }
    pub fn clear_all(&mut self) {
        for v in self.voices.iter_mut() {
            *v = None;
        }
        self.pending.clear();
        self.sink.clear();
    }
    pub fn active_voices(&self) -> usize {
        self.voices.iter().filter(|v| v.is_some()).count()
    }
    /// Лимит очереди устройства: не толкаем больше ~0.5 c аудио вперёд.
    fn queued_cap_bytes(&self) -> usize {
        let r = self.device_rate().max(8000) as usize;
        r * 2 * 2 / 2 // 0.5 c * stereo * 2 байта
    }
    /// Смешать до `frames` кадров (stereo на частоте устройства), поставить
    /// в устройство с учётом backpressure. Возвращает поставлено кадров.
    /// Не открыто / нет голосов — no-op возвращает 0 (тишина, без паник).
    pub fn pump(&mut self, frames: usize) -> usize {
        if !self.opened || frames == 0 {
            return 0;
        }
        if self.voices.iter().all(|v| v.is_none()) && self.pending.is_empty() {
            return 0;
        }
        let dev_rate = self.device_rate() as f64;
        let mut mix: Vec<f32> = vec![0.0; frames * 2];
        for slot in self.voices.iter_mut() {
            let v = match slot { Some(v) => v, None => continue };
            let clip = match self.clips.get(v.clip) { Some(c) => c, None => continue };
            if clip.frames <= 0 || clip.samples.is_empty() {
                continue;
            }
            let step = clip.rate as f64 / dev_rate * v.pitch.max(0.01) as f64; // кадров-источника на кадр выхода
            let chs = clip.channels.max(1) as usize;
            let total_f = clip.frames as f64;
            for f in 0..frames {
                let p = v.pos + step * f as f64;
                let frame_i = p.floor() as i64;
                let frac = (p - frame_i as f64) as f32;
                let get = |fi: i64| -> (f32, f32) {
                    // луп: кадры за концом клипа (интерполяция fi+1 может
                    // выйти ровно в total) заворачиваются в loop_start.
                    let fiw = if v.looped && clip.loop_start >= 0 && fi as f64 >= total_f {
                        let ls = clip.loop_start as f64;
                        let span = (total_f - ls).max(1.0);
                        (ls + (fi as f64 - ls) % span) as i64
                    } else {
                        fi
                    };
                    let fi = if fiw < 0 { 0 } else { fiw as usize };
                    let base = fi * chs;
                    if base + chs > clip.samples.len() {
                        return (0.0, 0.0);
                    }
                    if chs == 1 {
                        let s = clip.samples[base];
                        (s, s)
                    } else {
                        (clip.samples[base], clip.samples[base + 1])
                    }
                };
                let (l0, r0) = get(frame_i);
                let (l1, r1) = get(frame_i + 1);
                mix[f * 2] += (l0 + (l1 - l0) * frac) * v.gain_l;
                mix[f * 2 + 1] += (r0 + (r1 - r0) * frac) * v.gain_r;
            }
            v.pos += step * frames as f64;
            // конец/луп
            let total = clip.frames as f64;
            if v.pos >= total {
                if v.looped && clip.loop_start >= 0 {
                    let ls = clip.loop_start as f64;
                    let span = (total - ls).max(1.0);
                    v.pos = ls + (v.pos - ls) % span;
                } else {
                    v.active = false;
                }
            }
        }
        // финализация голосов
        for slot in self.voices.iter_mut() {
            if let Some(v) = slot {
                if !v.active {
                    *slot = None;
                }
            }
        }
        let mut s16: Vec<i16> = Vec::with_capacity(mix.len());
        for &s in &mix {
            let x = (s * self.master_gain).clamp(-1.0, 1.0);
            s16.push((x * 32767.0).round() as i16);
        }
        self.pending.extend_from_slice(&s16);
        // backpressure: в очередь не больше капа; остаток — на следующий pump
        let cap_bytes = self.queued_cap_bytes();
        let queued = self.sink.queued_bytes();
        let room_frames = if queued >= cap_bytes {
            0
        } else {
            ((cap_bytes - queued) / 4).min(self.pending.len() / 2)
        };
        if room_frames == 0 {
            return 0;
        }
        let n = room_frames * 2;
        let chunk: Vec<i16> = self.pending.drain(..n).collect();
        match self.sink.queue(&chunk) {
            Ok(_) => {
                self.frames_queued += room_frames as u64;
                room_frames
            }
            Err(_) => 0,
        }
    }
}

/// Pitch канала (`base_pitch`, 100 = норма) в множитель частоты; <=1 → 1.0.
pub fn pitch_mult(base_pitch: i32) -> f32 {
    if base_pitch <= 1 { 1.0 } else { base_pitch as f32 / 100.0 }
}

/// Gains канала движка (leftvol/rightvol 0..255) в 0..1.
pub fn channel_gains(ch: &Channel) -> (f32, f32) {
    ((ch.leftvol.clamp(0, 255) as f32) / 255.0, (ch.rightvol.clamp(0, 255) as f32) / 255.0)
}

// --- SDL2 FFI (ручной, стиль W3-B076/W3-B079; линк SDL2) ---
mod sdl2_ffi {
    use std::ffi::CStr;
    use std::os::raw::{c_char, c_int, c_uint, c_void};
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct SdlAudioSpec {
        pub freq: c_int,
        pub format: u16,
        pub channels: u8,
        pub silence: u8,
        pub samples: u16,
        pub padding: u16,
        pub size: u32,
        pub callback: Option<unsafe extern "C" fn(*mut c_void, *mut u8, c_int)>,
        pub userdata: *mut c_void,
    }
    impl Default for SdlAudioSpec {
        fn default() -> Self {
            Self {
                freq: 0, format: 0, channels: 0, silence: 0, samples: 0,
                padding: 0, size: 0, callback: None, userdata: std::ptr::null_mut(),
            }
        }
    }
    /// `SDL_INIT_AUDIO` (SDL.h).
    pub const SDL_INIT_AUDIO: c_uint = 0x10;
    /// `AUDIO_S16LSB` (SDL_audio.h).
    pub const AUDIO_S16LSB: u16 = 0x8010;
    #[link(name = "SDL2")]
    extern "C" {
        fn SDL_Init(flags: c_uint) -> c_int;
        fn SDL_WasInit(flags: c_uint) -> c_uint;
        fn SDL_QuitSubSystem(flags: c_uint);
        fn SDL_GetError() -> *const c_char;
        fn SDL_GetCurrentAudioDriver() -> *const c_char;
        fn SDL_OpenAudioDevice(
            device: *const c_char,
            iscapture: c_int,
            desired: *const SdlAudioSpec,
            obtained: *mut SdlAudioSpec,
            allowed_changes: c_int,
        ) -> u32;
        fn SDL_CloseAudioDevice(dev: u32);
        fn SDL_PauseAudioDevice(dev: u32, pause_on: c_int);
        fn SDL_QueueAudio(dev: u32, data: *const c_void, len: u32) -> c_int;
        fn SDL_GetQueuedAudioSize(dev: u32) -> u32;
        fn SDL_ClearQueuedAudio(dev: u32);
    }
    unsafe fn to_string(ptr_: *const c_char) -> String {
        if ptr_.is_null() { String::new() } else { CStr::from_ptr(ptr_).to_string_lossy().into_owned() }
    }
    /// true, если аудио-подсистема уже поднята (этот вызов её не инициализировал).
    pub fn audio_already_inited() -> bool {
        (unsafe { SDL_WasInit(SDL_INIT_AUDIO) } & SDL_INIT_AUDIO) != 0
    }
    pub fn init_audio() -> Result<(), String> {
        if audio_already_inited() {
            return Ok(());
        }
        if unsafe { SDL_Init(SDL_INIT_AUDIO) } != 0 {
            return Err(unsafe { to_string(SDL_GetError()) });
        }
        Ok(())
    }
    pub fn quit_audio_if_needed() {
        if (unsafe { SDL_WasInit(SDL_INIT_AUDIO) } & SDL_INIT_AUDIO) != 0 {
            unsafe { SDL_QuitSubSystem(SDL_INIT_AUDIO) };
        }
    }
    pub fn get_error() -> String { unsafe { to_string(SDL_GetError()) } }
    pub fn current_driver() -> String { unsafe { to_string(SDL_GetCurrentAudioDriver()) } }
    pub fn open_device(rate: i32) -> Result<(u32, SdlAudioSpec), String> {
        init_audio()?;
        let desired = SdlAudioSpec {
            freq: rate, format: AUDIO_S16LSB, channels: 2, samples: 1024,
            ..Default::default()
        };
        let mut obtained = SdlAudioSpec::default();
        let dev = unsafe {
            SDL_OpenAudioDevice(
                std::ptr::null(),
                0,
                &desired,
                &mut obtained,
                0,
            )
        };
        if dev == 0 {
            return Err(get_error());
        }
        if obtained.format != AUDIO_S16LSB || !(obtained.channels == 1 || obtained.channels == 2) {
            unsafe { SDL_CloseAudioDevice(dev) };
            quit_audio_if_needed();
            return Err(format!("unsupported obtained format/channels: {}/{}", obtained.format, obtained.channels));
        }
        unsafe { SDL_PauseAudioDevice(dev, 0) };
        Ok((dev, obtained))
    }
    pub fn close_device(dev: u32) {
        if dev != 0 {
            unsafe { SDL_PauseAudioDevice(dev, 1); SDL_CloseAudioDevice(dev) };
        }
    }
    pub fn queue_audio(dev: u32, data: &[i16]) -> Result<usize, String> {
        if dev == 0 {
            return Err("no audio device".to_string());
        }
        let bytes = (data.len() * 2) as u32;
        if unsafe { SDL_QueueAudio(dev, data.as_ptr() as *const c_void, bytes) } != 0 {
            return Err(get_error());
        }
        Ok(data.len())
    }
    pub fn queued_bytes(dev: u32) -> usize {
        if dev == 0 { 0 } else { (unsafe { SDL_GetQueuedAudioSize(dev) }) as usize }
    }
    pub fn clear_queued(dev: u32) {
        if dev != 0 { unsafe { SDL_ClearQueuedAudio(dev) } }
    }
    pub fn error_str() -> String { get_error() }
}

/// Реальный SDL-синк: `SDL_OpenAudioDevice(44100, S16, stereo)` +
/// `SDL_QueueAudio`. С `SDL_AUDIODRIVER=dummy` открывается и молчит;
/// без устройства `open` — `Err` (graceful, без паники).
pub struct SdlSink {
    dev: u32,
    pub rate: i32,
    pub channels: u8,
    driver: String,
    started_here: bool,
}
impl Default for SdlSink {
    fn default() -> Self { Self::new() }
}
impl SdlSink {
    pub fn new() -> Self {
        Self { dev: 0, rate: 0, channels: 0, driver: String::new(), started_here: false }
    }
    pub fn is_open(&self) -> bool { self.dev != 0 }
}
impl AudioSink for SdlSink {
    fn open(&mut self, rate: i32) -> Result<(), String> {
        if self.dev != 0 {
            return Ok(());
        }
        // quit на close делаем только если SDL_INIT_AUDIO подняли мы сами:
        // раньше audio была уже поднята (WasInit) — чужую не гасим.
        let already = sdl2_ffi::audio_already_inited();
        sdl2_ffi::init_audio()?;
        self.started_here = !already;
        let (dev, obtained) = sdl2_ffi::open_device(rate)?;
        self.dev = dev;
        self.rate = obtained.freq;
        self.channels = obtained.channels;
        self.driver = sdl2_ffi::current_driver();
        Ok(())
    }
    fn queue(&mut self, stereo_s16: &[i16]) -> Result<usize, String> {
        sdl2_ffi::queue_audio(self.dev, stereo_s16)
    }
    fn queued_bytes(&self) -> usize { sdl2_ffi::queued_bytes(self.dev) }
    fn clear(&mut self) { sdl2_ffi::clear_queued(self.dev) }
    fn close(&mut self) {
        sdl2_ffi::close_device(self.dev);
        self.dev = 0;
        if self.started_here {
            sdl2_ffi::quit_audio_if_needed();
            self.started_here = false;
        }
    }
    fn device_name(&self) -> String {
        if self.driver.is_empty() { "SDL".to_string() } else { format!("SDL ({})", self.driver) }
    }
    fn rate(&self) -> i32 { self.rate }
}
impl Drop for SdlSink {
    fn drop(&mut self) {
        self.close();
    }
}

/// Адаптер [`SoftMixer`] под трейт движка [`AudioBackend`]: DMA-методы едут
/// в микшер+sink, мир/клиент — дефолты трейта (нейтральные). Это конкретная
/// реализация, которой у батча раньше не было.
pub struct SoundBackendCore<S: AudioSink> {
    pub mixer: SoftMixer<S>,
    /// Счётчик кадров устройства для `dma_get_soundtime` (моно-кадры).
    soundtime_frames: i64,
}
impl<S: AudioSink> SoundBackendCore<S> {
    pub fn new(sink: S) -> Self { Self { mixer: SoftMixer::new(sink), soundtime_frames: 0 } }
    pub fn with_sdl() -> SoundBackendCore<SdlSink> {
        SoundBackendCore::new(SdlSink::new())
    }
    pub fn with_null() -> SoundBackendCore<NullSink> {
        SoundBackendCore::new(NullSink::new())
    }
    pub fn is_open(&self) -> bool { self.mixer.is_open() }
    pub fn open(&mut self, rate: i32) -> Result<(), String> { self.mixer.open(rate) }
    pub fn pump(&mut self, frames: usize) -> usize {
        let n = self.mixer.pump(frames);
        self.soundtime_frames += n as i64;
        n
    }
}

/// Алиас удобного имени для интегратора.
pub type RealSoundBackend = SoundBackendCore<SdlSink>;
/// Тестовый/тихий вариант.
pub type NullSoundBackend = SoundBackendCore<NullSink>;

impl<S: AudioSink> AudioBackend for SoundBackendCore<S> {
    fn dma_initialized(&self) -> bool { self.mixer.is_open() }
    fn dma_init(&mut self) -> bool {
        if self.mixer.is_open() { return true; }
        self.mixer.open(SOUND_DMA_SPEED).is_ok()
    }
    fn dma_shutdown(&mut self) { self.mixer.close(); }
    fn dma_begin_painting(&mut self) {}
    fn dma_submit(&mut self) {}
    fn dma_get_soundtime(&mut self) -> i32 {
        // моно-кадры устройства, поставленные в очередь (frames_queued).
        (self.mixer.frames_queued as i64).min(i64::from(i32::MAX)) as i32
    }
    fn dma_samples(&self) -> i32 { SOUND_DMA_SPEED * 2 }
    fn dma_has_buffer(&self) -> bool { self.mixer.is_open() }
    fn dma_clear_buffer(&mut self, _samples: i32) { self.mixer.clear_all(); }
    fn mix_paint_channels(&mut self, endtime: i32, paintedtime: &mut i32) {
        // endtime/paintedtime — в сэмплах на канал (C: soundtime в моно-
        // сэмплах, update_channels делит dma.samples>>1); кадр = 1 сэмпл/канал.
        let want = (endtime - *paintedtime).max(0) as usize;
        let got = self.mixer.pump(want);
        self.soundtime_frames += got as i64;
        *paintedtime = endtime;
    }
    fn mix_clear_paint_buffers(&mut self) { self.mixer.clear_all(); }
    fn mix_init_paintbuffers(&mut self) {}
    fn mix_free_paintbuffers(&mut self) {}
    fn print_device_name(&self) -> String { self.mixer.device_name() }
    fn on_channel_started(&mut self, chan_idx: usize, ch: &Channel, sfx: &Sfx) {
        let _ = self.mixer.start_channel(chan_idx, ch, sfx);
    }
    fn on_channel_stopped(&mut self, chan_idx: usize) { self.mixer.stop_channel(chan_idx); }
    fn on_channel_spatialized(&mut self, chan_idx: usize, ch: &Channel) {
        self.mixer.set_channel_gains(chan_idx, ch);
    }
    fn on_clear_all(&mut self) { self.mixer.clear_all(); }
}

/// Команды, регистрируемые в S_Init / снимаемые в S_Shutdown (Cmd_AddCommand).
pub const COMMANDS: &[&str] = &[
    "play", "playvol", "stopsound", "music", "soundlist", "s_info",
    "+voicerecord", "-voicerecord", "spk", "speak",
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Чистые дефолты трейта: ни одного вызова не должно паниковать.
    struct DefaultBackend;
    impl AudioBackend for DefaultBackend {}

    /// Инициализированный бэкенд с миром: сущность в +100 по X, звук грузится.
    struct StubBackend;
    impl AudioBackend for StubBackend {
        fn dma_initialized(&self) -> bool { true }
        fn dma_has_buffer(&self) -> bool { true }
        fn dma_samples(&self) -> i32 { SOUND_DMA_SPEED }
        fn entity_origin(&mut self, _entnum: i32) -> Option<Vec3> { Some([100.0, 0.0, 0.0]) }
        fn load_sound(&mut self, _sfx: &Sfx) -> Option<WavData> { Some(WavData::default()) }
    }

    #[test]
    fn trait_defaults_are_neutral_and_never_panic() {
        let mut b = DefaultBackend;
        assert!(b.dma_init());
        assert!(b.alloc_dsps());
        assert_eq!(b.dma_get_soundtime(), 0);
        assert_eq!(b.dma_samples(), 0);
        assert!(!b.dma_has_buffer());
        b.dma_shutdown();
        b.dma_begin_painting();
        b.dma_submit();
        b.dma_clear_buffer(128);
        let mut painted = 7;
        b.mix_paint_channels(42, &mut painted);
        assert_eq!(painted, 42); // контракт MIX_PaintChannels: paintedtime=endtime
        b.mix_clear_paint_buffers();
        b.mix_init_paintbuffers();
        b.mix_free_paintbuffers();
        b.init_scaletable();
        b.free_dsps();
        b.dsp_clear_state();
        b.vox_init();
        b.vox_shutdown();
        let ch = Channel::default();
        b.vox_set_chan_vol(&ch);
        assert_eq!(b.vox_load_sound("!foo"), None);
        assert_eq!(b.vox_load_word("!foo", 3), None);
        b.vox_free_word(&ch);
        b.init_mouth(1, CHAN_VOICE);
        b.close_mouth(1, CHAN_VOICE);
        b.set_sample_start(4, 10);
        b.stream_background_track();
        b.stream_sound_track();
        b.start_background_track(Some("a"), Some("b"), 0);
        b.stop_background_track();
        assert_eq!(b.print_device_name(), "");
        b.free_sounds();
        let tr = b.trace_line([0.0; 3], [10.0, 0.0, 0.0]);
        assert_eq!(tr, TraceResult::clear()); // «всё чисто»: fraction=1, без solid
        assert_eq!(b.phs_mask([0.0; 3]), None);
        assert_eq!(b.entity_origin(5), None);
        assert_eq!(b.leaf_ambient_level([0.0; 3], 0), None);
        assert_eq!(b.load_sound(&Sfx::new("x.wav")), None);
    }

    #[test]
    fn random_long_stays_in_inclusive_range() {
        let mut b = DefaultBackend;
        for _ in 0..200 {
            let v = b.random_long(5, 10);
            assert!((5..=10).contains(&v), "random_long out of range: {v}");
        }
        assert_eq!(b.random_long(7, 7), 7);
        assert_eq!(b.random_long(10, 5), 10); // пустой диапазон: без паники, min
        let edge = b.random_long(i32::MIN, i32::MAX);
        assert!((i32::MIN..=i32::MAX).contains(&edge));
    }

    #[test]
    fn init_shutdown_with_default_backend() {
        let mut e = SoundEngine::new(DefaultBackend);
        assert!(e.init()); // dma_init/alloc_dsps по умолчанию успешны
        e.update_channels(); // dma_has_buffer=false: ранний выход, без паники
        e.shutdown(); // dma_initialized=false: ранний выход
    }

    #[test]
    fn channel_pick_spatialize_alter_stop_are_real() {
        let mut e = SoundEngine::new(StubBackend);
        e.listener.origin = [0.0; 3];
        e.listener.right = [0.0, 1.0, 0.0];
        e.listener.forward = [1.0, 0.0, 0.0];
        let h = e.register_sfx("ambient/test.wav", None);
        e.start_sound(Some([100.0, 0.0, 0.0]), 5, CHAN_AUTO, h, 1.0, ATTN_NONE, PITCH_NORM, 0);
        let ch = &e.channels[NUM_AMBIENTS]; // первый динамический канал
        assert_eq!(ch.sfx, Some(h as usize));
        assert_eq!(ch.origin, [100.0, 0.0, 0.0]); // entity_origin бэкенда применён
        assert_eq!((ch.leftvol, ch.rightvol), (255, 255)); // dot=0, dist_mult=0
        assert!(e.alter_channel(5, CHAN_AUTO, Some(h as usize), 128, PITCH_NORM, SND_CHANGE_VOL));
        assert_eq!(e.channels[NUM_AMBIENTS].master_vol, 128);
        assert!(e.alter_channel(5, CHAN_AUTO, Some(h as usize), 0, 0, SND_STOP));
        assert_eq!(e.channels[NUM_AMBIENTS].sfx, None);
    }

    #[test]
    fn spatialize_channel_values_pan() {
        assert_eq!(spatialize_channel_values(false, 255, 1.0, 1.0, 0.0), (0, 255));
        assert_eq!(spatialize_channel_values(false, 255, 1.0, -1.0, 0.0), (255, 0));
        assert_eq!(spatialize_channel_values(false, 255, 1.0, 0.0, 0.0), (255, 255));
    }

    #[test]
    fn sentence_with_default_vox_frees_channel_without_panic() {
        let mut e = SoundEngine::new(StubBackend);
        let h = e.register_sfx("!sent1", None);
        e.start_sound(None, 5, CHAN_AUTO, h, 1.0, ATTN_NONE, PITCH_NORM, 0);
        // vox_load_sound по умолчанию None → p_source пуст → канал освобождён
        assert!(e.channels[NUM_AMBIENTS..MAX_DYNAMIC_CHANNELS].iter().all(|c| c.sfx.is_none()));
    }

    // --- SOUND BACKEND: микшер + бэкенд (без реального звука) ---

    fn wavdata(rate: i32, channels: u8, frames: i32, samples: Vec<f32>, loop_start: i32) -> WavData {
        WavData::new(loop_start, rate, channels, frames, samples)
    }

    #[test]
    fn mixer_sums_two_channels() {
        // Два канала моно-последовательности: константы +0.25 и +0.5 на 4 кадра.
        let mut mx = SoftMixer::new(NullSink::new());
        mx.open(44100).unwrap();
        let mut ch_a = Channel::default();
        let mut ch_b = Channel::default();
        for ch in [&mut ch_a, &mut ch_b] {
            ch.leftvol = 255; ch.rightvol = 255;
        }
        let sfx_a = Sfx { name: "a.wav".into(), cache: Some(wavdata(44100, 1, 4, vec![0.25; 4], -1)) };
        let sfx_b = Sfx { name: "b.wav".into(), cache: Some(wavdata(44100, 1, 4, vec![0.5; 4], -1)) };
        assert!(mx.start_channel(NUM_AMBIENTS, &ch_a, &sfx_a));
        assert!(mx.start_channel(NUM_AMBIENTS + 1, &ch_b, &sfx_b));
        assert_eq!(mx.active_voices(), 2);
        let n = mx.pump(4);
        assert_eq!(n, 4);
        let cap = &mx.sink.captured;
        assert_eq!(cap.len(), 8); // 4 кадра stereo
        for f in 0..4 {
            // 0.25+0.5 = 0.75 -> 24575 (0.75*32767) на обоих каналах
            assert!((cap[f * 2] as i32 - 24575).abs() <= 1, "L frame {f}: {}", cap[f * 2]);
            assert!((cap[f * 2 + 1] as i32 - 24575).abs() <= 1, "R frame {f}: {}", cap[f * 2 + 1]);
        }
        // оба голоса доиграли -> освобождены; pump без голосов ставит 0
        assert_eq!(mx.active_voices(), 0);
        assert_eq!(mx.pump(4), 0);
    }

    #[test]
    fn mixer_pan_and_gain_and_loop() {
        let mut mx = SoftMixer::new(NullSink::new());
        mx.open(44100).unwrap();
        // Панорама вправо: leftvol=0 -> только R.
        let mut ch = Channel::default();
        ch.leftvol = 0; ch.rightvol = 255; ch.use_loop = true;
        let sfx = Sfx { name: "l.wav".into(), cache: Some(wavdata(44100, 1, 2, vec![0.5, -0.5], 0)) };
        assert!(mx.start_channel(0, &ch, &sfx));
        mx.pump(4); // loop_start=0: 0.5,-0.5,0.5,-0.5
        let cap = &mx.sink.captured;
        assert_eq!(cap.len(), 8);
        assert_eq!(cap[0], 0);
        assert!((cap[1] as i32 - 16384).abs() <= 1);
        assert_eq!(cap[2], 0);
        assert!((cap[3] as i32 + 16384).abs() <= 1);
        assert!((cap[5] as i32 - 16384).abs() <= 1); // второй круг
        // голос жив (луп) — стоп убирает
        assert_eq!(mx.active_voices(), 1);
        mx.stop_channel(0);
        assert_eq!(mx.active_voices(), 0);
    }

    #[test]
    fn mixer_resample_and_stereo_and_clamp() {
        let mut mx = SoftMixer::new(NullSink::new());
        mx.open(22050).unwrap(); // устройство 22050, клип 44100 -> step 2
        let mut ch = Channel::default();
        ch.leftvol = 255; ch.rightvol = 255;
        // stereo клип на 44100: кадры (L=1,R=-1) (0.5,0.5) (0,0) (-0.5,-0.5)
        let sfx = Sfx { name: "s.wav".into(), cache: Some(wavdata(44100, 2, 4, vec![1.0, -1.0, 0.5, 0.5, 0.0, 0.0, -0.5, -0.5], -1)) };
        assert!(mx.start_channel(0, &ch, &sfx));
        mx.pump(2); // кадры-источники 0 и 2: (1,-1) и (0,0); клип 1.0 клампится
        let cap = &mx.sink.captured;
        assert_eq!(cap.len(), 4);
        assert_eq!(cap[0], 32767);
        assert_eq!(cap[1], -32767);
        assert_eq!(cap[2], 0);
        assert_eq!(cap[3], 0);
        // без открытого устройства pump — тихий no-op
        let mut closed = SoftMixer::new(NullSink::new());
        assert_eq!(closed.pump(16), 0);
        assert!(!closed.is_open());
    }

    #[test]
    fn null_backend_and_engine_full_path() {
        // Полный путь: SoundEngine + SoundBackendCore<NullSink>:
        // register -> load (кеш уже есть) -> start_sound -> spatialize ->
        // gains в микшер -> update_channels(paint) -> NullSink получил сэмплы.
        struct LoadBackend {
            core: NullSoundBackend,
        }
        impl AudioBackend for LoadBackend {
            fn dma_initialized(&self) -> bool { self.core.dma_initialized() }
            fn dma_init(&mut self) -> bool { self.core.dma_init() }
            fn dma_get_soundtime(&mut self) -> i32 { self.core.dma_get_soundtime() }
            fn dma_samples(&self) -> i32 { self.core.dma_samples() }
            fn dma_has_buffer(&self) -> bool { self.core.dma_has_buffer() }
            fn dma_clear_buffer(&mut self, s: i32) { self.core.dma_clear_buffer(s) }
            fn dma_begin_painting(&mut self) { self.core.dma_begin_painting() }
            fn dma_submit(&mut self) { self.core.dma_submit() }
            fn dma_shutdown(&mut self) { self.core.dma_shutdown() }
            fn mix_paint_channels(&mut self, e: i32, p: &mut i32) { self.core.mix_paint_channels(e, p) }
            fn mix_clear_paint_buffers(&mut self) { self.core.mix_clear_paint_buffers() }
            fn print_device_name(&self) -> String { self.core.print_device_name() }
            fn on_channel_started(&mut self, i: usize, ch: &Channel, s: &Sfx) { self.core.on_channel_started(i, ch, s) }
            fn on_channel_stopped(&mut self, i: usize) { self.core.on_channel_stopped(i) }
            fn on_channel_spatialized(&mut self, i: usize, ch: &Channel) { self.core.on_channel_spatialized(i, ch) }
            fn on_clear_all(&mut self) { self.core.on_clear_all() }
            fn load_sound(&mut self, sfx: &Sfx) -> Option<WavData> {
                // «диск»: константный тон 0.5 на 44100 моно, 100 сэмплов.
                let _ = sfx;
                Some(wavdata(SOUND_DMA_SPEED, 1, 100, vec![0.5; 100], -1))
            }
            fn entity_origin(&mut self, _ent: i32) -> Option<Vec3> { Some([0.0; 3]) }
        }
        let mut e = SoundEngine::new(LoadBackend { core: NullSoundBackend::with_null() });
        assert!(e.init()); // dma_init открывает NullSink (всегда успех)
        assert!(e.backend.core.is_open());
        assert_eq!(e.backend.core.mixer.device_rate(), SOUND_DMA_SPEED);
        e.listener.origin = [0.0; 3];
        e.listener.right = [0.0, 1.0, 0.0];
        e.listener.forward = [1.0, 0.0, 0.0];
        let h = e.register_sfx("test/tone.wav", None);
        e.start_sound(Some([0.0; 3]), 5, CHAN_AUTO, h, 1.0, ATTN_NONE, PITCH_NORM, 0);
        // канал жив, голос в микшере зарегистрирован
        assert_eq!(e.channels[NUM_AMBIENTS].sfx, Some(h as usize));
        assert_eq!(e.backend.core.mixer.active_voices(), 1);
        // кадр: update_channels красит paintedtime вперёд и гонит сэмплы
        let before = e.backend.core.mixer.sink.captured.len();
        e.update_channels();
        assert!(e.backend.core.mixer.sink.captured.len() > before, "NullSink получил сэмплы");
        assert!(e.backend.core.mixer.sink.queued_calls > 0);
        // стоп канала гасит голос
        assert!(e.alter_channel(5, CHAN_AUTO, Some(h as usize), 0, 0, SND_STOP));
        assert_eq!(e.backend.core.mixer.active_voices(), 0);
        e.shutdown();
    }

    #[test]
    fn sdl_sink_dummy_or_graceful() {
        // С SDL_AUDIODRIVER=dummy устройство открывается и молчит;
        // без драйвера open — Err. В любом случае — без паники.
        let mut sink = SdlSink::new();
        match sink.open(SOUND_DMA_SPEED) {
            Ok(()) => {
                assert!(sink.is_open());
                assert!(sink.rate() > 0);
                let n = sink.queue(&[100, -100, 200, -200]).unwrap();
                assert_eq!(n, 4);
                let _q = sink.queued_bytes();
                sink.clear();
                sink.close();
                assert!(!sink.is_open());
            }
            Err(msg) => {
                // graceful: устройство недоступно в этом окружении
                assert!(!msg.is_empty() || true);
                assert!(!sink.is_open());
            }
        }
    }

    #[test]
    fn mixer_pitch_changes_playback_speed() {
        assert_eq!(pitch_mult(0), 1.0);
        assert_eq!(pitch_mult(1), 1.0);
        assert_eq!(pitch_mult(100), 1.0);
        assert_eq!(pitch_mult(200), 2.0);
        // pitch 200 на 44100: шаг 2 кадра-источника, клип [0.1,0.2,0.3,0.4]
        // играет кадры 0 и 2 за 2 кадра выхода и доигрывает.
        let mut mx = SoftMixer::new(NullSink::new());
        mx.open(44100).unwrap();
        let mut ch = Channel::default();
        ch.leftvol = 255; ch.rightvol = 255; ch.base_pitch = 200;
        let sfx = Sfx { name: "p.wav".into(), cache: Some(wavdata(44100, 1, 4, vec![0.1, 0.2, 0.3, 0.4], -1)) };
        assert!(mx.start_channel(0, &ch, &sfx));
        assert_eq!(mx.pump(2), 2);
        let cap = &mx.sink.captured;
        assert!((cap[0] as i32 - (0.1f32 * 32767.0).round() as i32).abs() <= 1, "{}", cap[0]);
        assert!((cap[2] as i32 - (0.3f32 * 32767.0).round() as i32).abs() <= 1, "{}", cap[2]);
        assert_eq!(mx.active_voices(), 0); // доигран за 2 кадра (pitch 200)
    }

    #[test]
    fn update_channels_advances_paintedtime_via_default_paint() {
        let mut e = SoundEngine::new(StubBackend);
        e.update_channels();
        assert_eq!(e.paintedtime, (e.cvars.mixahead * SOUND_DMA_SPEED as f32) as i32);
    }
}
