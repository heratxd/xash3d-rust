//! W3-B074 — порт `xash3d/engine/platform/android/snd_opensles.c` (309 строк).
//!
//! Android OpenSL ES звуковой бэкенд движка (`#if XASH_SOUND ==
//! SOUND_OPENSLES`). В C оригинал динамически грузит `libOpenSLES.so`
//! (`dlopen`/`dlsym`: `slCreateEngine` + `SL_IID_ENGINE`/`SL_IID_PLAY`/
//! `SL_IID_BUFFERQUEUE`), создаёт engine → output mix → audio player
//! (buffer queue, 2 буфера, стерео 16 бит), а дальше колбэк OpenSL
//! по кругу гоняет две половины DMA-буфера.
//!
//! Что здесь реально, а что заглушка:
//! - РЕАЛЬНО: вся машина состояния поверх трейта платформы — точный
//!   порядок шагов инициализации и цепочка ошибок C-строками
//!   (`"dlopen for libOpenSLES.so"`, `"engine->Realize"`, ...),
//!   арифметика раскладки буфера (`s_samplecount==0` → 4096, стерео,
//!   16 бит, два полубуфера), `S_Activate` (зануление + enqueue первой
//!   половины + PLAYING / остановка + Clear), колбэк buffer queue
//!   (enqueue второй половины **до** копирования — как в C, затем
//!   `first→second`, зануление первой, `pos += dma.samples`),
//!   `BeginPainting`/`Submit` как lock/unlock мьютекса, `GetDMAPos`,
//!   `GetSoundtime` с wrap-счётчиком и сбросом при
//!   `paintedtime > 0x40000000`, `Shutdown` в порядке
//!   player→outputMix→engine, `S_PrintDeviceName`.
//! - REALIZATION (W3-B074): конкретная платформа
//!   [`OpenSlEsNativePlatform`] (алиас [`RealOpenSlEsPlatform`]).
//!   OpenSL ES — Android-only: под `#[cfg(target_os = "android")]`
//!   все 21 метод трейта делают настоящие extern-вызовы в
//!   `libOpenSLES.so` (dlopen/dlsym из C-оригинала, vtable-интерфейсы
//!   по `SLES/OpenSLES.h`). На десктопе библиотека недоступна, поэтому
//!   Result-методы возвращают точную C-ошибку шага (`Err(ERR_*)`, init
//!   завершается с `false` и логом, без паник), а void-методы —
//!   inert no-op с записью наблюдаемого состояния. Дефолты трейта —
//!   такие же нейтральные ответы; [`OpenSlEsStub`] — пустой impl на
//!   этих дефолтах.
//!
//! Глобальное состояние C (`dma`, `snddma_android_*`, pthread-мьютекс,
//! статики `buffers`/`oldsamplepos` в `SNDDMA_GetSoundtime`, extern
//! `paintedtime`) свёрнуто в [`OpenslesSound`]. Внешние вызовы движка
//! (`MsgDev`/`Msg`, `S_StopAllSounds`) вынесены в [`EngineHooks`] с
//! пустыми дефолтами, `()` их не печатает.
//!
//! Типы из `sound.h`/`common.h` — локальные минимальные копии,
//! помечены `dedup` (интегратор заменит общими; у [`dma_t`] здесь
//! `buffer: Vec<u8>` вместо `byte*` — владение и null=`empty`).

#![allow(non_camel_case_types, non_snake_case)]

use std::ffi::c_void;
#[cfg(target_os = "android")]
use std::ffi::{c_char, c_int};

// ---- consts: sound.h (dedup) ----

/// C: `#define SOUND_11k 11025` (`sound.h:28`, dedup).
pub const SOUND_11k: u32 = 11025;
/// C: `#define SOUND_16k 16000` (`sound.h:29`, dedup).
pub const SOUND_16k: u32 = 16000;
/// C: `#define SOUND_22k 22050` (`sound.h:30`, dedup).
pub const SOUND_22k: u32 = 22050;
/// C: `#define SOUND_32k 32000` (`sound.h:31`, dedup).
pub const SOUND_32k: u32 = 32000;
/// C: `#define SOUND_44k 44100` (`sound.h:32`, dedup).
pub const SOUND_44k: u32 = 44100;
/// C: `#define SOUND_DMA_SPEED SOUND_44k` (`sound.h:33`, dedup) —
/// частота из `SNDDMA_Android_Init`: `freq = SOUND_DMA_SPEED`.
pub const SOUND_DMA_SPEED: u32 = SOUND_44k;

/// C: `if( !samples ) samples = 4096;` — фолбэк `s_samplecount`
/// (константы в C нет, литерал в теле init).
pub const DEFAULT_SAMPLECOUNT: i32 = 4096;

// ---- consts: форматы OpenSL из оригинала (platform, без dedup) ----

/// C: `sourceLocator.numBuffers = 2;` — две половины DMA-буфера.
pub const OPENSL_NUM_BUFFERS: u32 = 2;
/// C: `sourceFormat.numChannels = 2; // always stereo, because engine
/// supports only stereo`.
pub const OPENSL_NUM_CHANNELS: u32 = 2;
/// C: `sourceFormat.bitsPerSample = 16; // always 16 bit audio`.
pub const OPENSL_BITS_PER_SAMPLE: u16 = 16;
/// C: `SL_DATALOCATOR_BUFFERQUEUE` (`SLES/OpenSLES.h`) — значение
/// сверено с NDK r25c заголовком в REALIZATION (в PASS 1 стояла
/// неверная 1).
pub const SL_DATALOCATOR_BUFFERQUEUE: u32 = 6;
/// C: `SL_DATALOCATOR_OUTPUTMIX` (`SLES/OpenSLES.h`, NDK r25c: 4;
/// в PASS 1 стояла неверная 2).
pub const SL_DATALOCATOR_OUTPUTMIX: u32 = 4;
/// C: `SL_DATAFORMAT_PCM` (`SLES/OpenSLES.h`, NDK r25c: 2, MIME=1;
/// в PASS 1 стояла неверная 1).
pub const SL_DATAFORMAT_PCM: u32 = 2;
/// C: `SL_SPEAKER_FRONT_LEFT` (`SLES/OpenSLES.h`); в маске канала:
/// `SL_SPEAKER_FRONT_LEFT|SL_SPEAKER_FRONT_RIGHT`.
pub const SL_SPEAKER_FRONT_LEFT: u32 = 0x1;
/// C: `SL_SPEAKER_FRONT_RIGHT` (`SLES/OpenSLES.h`).
pub const SL_SPEAKER_FRONT_RIGHT: u32 = 0x2;
/// C: `SL_BYTEORDER_LITTLEENDIAN` (`SLES/OpenSLES.h`, NDK r25c: 2,
/// BIGENDIAN=1; в PASS 1 стояла неверная 1).
pub const SL_BYTEORDER_LITTLEENDIAN: u32 = 0x2;
/// C: `SL_RESULT_SUCCESS` (`SLES/OpenSLES.h`); каждый шаг init
/// сравнивает результат именно с ним.
pub const SL_RESULT_SUCCESS: i32 = 0;
/// C: `SL_BOOLEAN_FALSE` / `SL_BOOLEAN_TRUE` (`SLES/OpenSLES.h`:
/// `typedef SLuint32 SLboolean`); `Realize(self, SL_BOOLEAN_FALSE)`,
/// `interfaceRequired = SL_BOOLEAN_TRUE` в `CreateAudioPlayer`.
pub const SL_BOOLEAN_FALSE: u32 = 0;
/// C: `SL_BOOLEAN_TRUE` (`SLES/OpenSLES.h`).
pub const SL_BOOLEAN_TRUE: u32 = 1;
/// C: `SL_PLAYSTATE_STOPPED` (`SLES/OpenSLES.h`).
pub const SL_PLAYSTATE_STOPPED: u32 = 1;
/// C: `SL_PLAYSTATE_PLAYING` (`SLES/OpenSLES.h`).
pub const SL_PLAYSTATE_PLAYING: u32 = 3;

// ---- consts: MsgDev уровни (dedup, common/common.h:144) ----

/// C: `D_INFO = 1` (`common/common.h:144`, dedup).
pub const D_INFO: i32 = 1;
/// C: `D_WARN` (`common/common.h:145`, dedup).
pub const D_WARN: i32 = 2;
/// C: `D_ERROR` (`common/common.h:146`, dedup) —
/// `MsgDev( D_ERROR, "SNDDMA_Init: %s failed.\n", initError )`.
pub const D_ERROR: i32 = 3;
/// C: `D_AICONSOLE` (`common/common.h:147`, dedup).
pub const D_AICONSOLE: i32 = 4;
/// C: `D_NOTE` (`common/common.h:148`, dedup) — все заметки бэкенда.
pub const D_NOTE: i32 = 5;

// ---- exact strings of the original ----

/// C: `return "dlopen for libOpenSLES.so";`
pub const ERR_DLOPEN: &str = "dlopen for libOpenSLES.so";
/// C: `return "resolve slCreateEngine";`
pub const ERR_RESOLVE_CREATE_ENGINE: &str = "resolve slCreateEngine";
/// C: `return "resolve SL_IID_ENGINE";`
pub const ERR_RESOLVE_IID_ENGINE: &str = "resolve SL_IID_ENGINE";
/// C: `return "resolve SL_IID_PLAY";`
pub const ERR_RESOLVE_IID_PLAY: &str = "resolve SL_IID_PLAY";
/// C: `return "resolve SL_IID_BUFFERQUEUE";`
pub const ERR_RESOLVE_IID_BUFFERQUEUE: &str = "resolve SL_IID_BUFFERQUEUE";
/// C: `return "slCreateEngine";`
pub const ERR_SL_CREATE_ENGINE: &str = "slCreateEngine";
/// C: `return "engine->Realize";`
pub const ERR_ENGINE_REALIZE: &str = "engine->Realize";
/// C: `return "engine->GetInterface(ENGINE)";`
pub const ERR_ENGINE_GET_INTERFACE_ENGINE: &str = "engine->GetInterface(ENGINE)";
/// C: `return "engine->CreateOutputMix";`
pub const ERR_CREATE_OUTPUT_MIX: &str = "engine->CreateOutputMix";
/// C: `return "outputMix->Realize";`
pub const ERR_OUTPUT_MIX_REALIZE: &str = "outputMix->Realize";
/// C: `return "engine->CreateAudioPlayer";`
pub const ERR_CREATE_AUDIO_PLAYER: &str = "engine->CreateAudioPlayer";
/// C: `return "player->Realize";`
pub const ERR_PLAYER_REALIZE: &str = "player->Realize";
/// C: `return "player->GetInterface(BUFFERQUEUE)";`
pub const ERR_PLAYER_GET_INTERFACE_BUFFERQUEUE: &str = "player->GetInterface(BUFFERQUEUE)";
/// C: `return "player->GetInterface(PLAY)";`
pub const ERR_PLAYER_GET_INTERFACE_PLAY: &str = "player->GetInterface(PLAY)";
/// C: `return "bufferQueue->RegisterCallback";`
pub const ERR_REGISTER_CALLBACK: &str = "bufferQueue->RegisterCallback";
/// C: `return "malloc";` (`Z_Malloc( snddma_android_size * 2 )`).
pub const ERR_MALLOC: &str = "malloc";

/// C: `MsgDev( D_NOTE, "OpenSL ES audio device initializing...\n" );`
pub const MSG_INITIALIZING: &str = "OpenSL ES audio device initializing...\n";
/// C: `MsgDev( D_NOTE, "OpenSL ES audio initialized.\n" );`
pub const MSG_INITIALIZED: &str = "OpenSL ES audio initialized.\n";
/// C: `MsgDev( D_NOTE, "Closing OpenSL ES audio device...\n" );`
pub const MSG_CLOSING: &str = "Closing OpenSL ES audio device...\n";
/// C: `MsgDev( D_NOTE, "OpenSL ES audio device shut down.\n" );`
pub const MSG_SHUT_DOWN: &str = "OpenSL ES audio device shut down.\n";
/// C: `MsgDev( D_ERROR, "SNDDMA_Init: %s failed.\n", initError );`
/// (формат; `%s` подставляется здесь).
pub const MSG_INIT_FAILED_FMT: &str = "SNDDMA_Init: %s failed.\n";
/// C: `Msg( "Audio: OpenSL\n" );` в `S_PrintDeviceName` (без "ES"!).
pub const MSG_DEVICE_NAME: &str = "Audio: OpenSL\n";
/// C: имя библиотеки: `dlopen( "libOpenSLES.so", RTLD_LAZY )`.
pub const OPENSL_LIBRARY_NAME: &str = "libOpenSLES.so";

// ---- dep: snd_format_t (integrator: dedup, sound.h:130) ----

/// C: `typedef struct snd_format_s { unsigned int speed; unsigned int
/// width; unsigned int channels; } snd_format_t;` (dedup, локальная копия).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct snd_format_s {
    pub speed: u32,
    pub width: u32,
    pub channels: u32,
}

/// C: `snd_format_t` (dedup).
pub type snd_format_t = snd_format_s;

// ---- dep: dma_t (integrator: dedup, sound.h:137) ----

/// C: `typedef struct { int samples; int samplepos; int sampleframes;
/// byte *buffer; qboolean initialized; snd_format_t format; } dma_t;`
/// (dedup, минимальная локальная копия для этого бэкенда).
///
/// Отличие от C: `buffer` — owned `Vec<u8>` вместо `byte*`
/// (`Z_Malloc(snddma_android_size * 2)` при init, `Z_Free`+NULL при
/// shutdown → здесь `clear()`, null ↔ `is_empty()`), а `initialized`
/// — `bool` вместо `qboolean`-enum (layout `dma_t` тут не обещается,
/// см. NEEDS в SUMMARY.md).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct dma_t {
    /// C: `int samples; // mono samples in buffer` — в этом бэкенде
    /// сюда пишется `s_samplecount * numChannels` (интерливированные
    /// стереосэмплы), как в оригинале.
    pub samples: i32,
    /// C: `int samplepos; // in mono samples` — init ставит 0; этот
    /// бэкенд позицию ведёт в отдельном `snddma_android_pos`.
    pub samplepos: i32,
    /// C: `int sampleframes;` — `dma.samples / dma.format.channels`.
    pub sampleframes: i32,
    /// C: `byte *buffer;` — двойной буфер (2 × `snddma_android_size`).
    pub buffer: Vec<u8>,
    /// C: `qboolean initialized; // sound engine is active`.
    pub initialized: bool,
    pub format: snd_format_t,
}

impl dma_t {
    /// C: `dma.buffer != NULL` (NULL ↔ пустой Vec в этой модели).
    pub fn has_buffer(&self) -> bool {
        !self.buffer.is_empty()
    }
}

// ---- platform config: SLDataSource/SLDataSink init (snd_opensles.c:145-163) ----

/// C: `SLDataLocator_BufferQueue sourceLocator` +
/// `SLDataFormat_PCM sourceFormat` + `SLDataSource source` —
/// собранный перед `CreateAudioPlayer` источник. Все поля — как в C.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PcmSourceConfig {
    /// C: `sourceLocator.locatorType = SL_DATALOCATOR_BUFFERQUEUE;`
    pub locator_type: u32,
    /// C: `sourceLocator.numBuffers = 2;`
    pub num_buffers: u32,
    /// C: `sourceFormat.formatType = SL_DATAFORMAT_PCM;`
    pub format_type: u32,
    /// C: `sourceFormat.numChannels = 2;`
    pub num_channels: u32,
    /// C: `sourceFormat.samplesPerSec = freq * 1000;` (freq в кГц).
    pub samples_per_sec: u32,
    /// C: `sourceFormat.bitsPerSample = 16;`
    pub bits_per_sample: u16,
    /// C: `sourceFormat.containerSize = sourceFormat.bitsPerSample;`
    pub container_size: u16,
    /// C: `sourceFormat.channelMask =
    /// SL_SPEAKER_FRONT_LEFT|SL_SPEAKER_FRONT_RIGHT;`
    pub channel_mask: u32,
    /// C: `sourceFormat.endianness = SL_BYTEORDER_LITTLEENDIAN;`
    pub endianness: u32,
}

/// Чистая сборка источника 1-в-1 как в C (строки 145-154):
/// `samplesPerSec = freq * 1000`, остальное — константы бэкенда.
/// Переполнение `freq * 1000` — wrapping (в C это `unsigned int`).
pub fn pcm_source_config(freq: u32) -> PcmSourceConfig {
    PcmSourceConfig {
        locator_type: SL_DATALOCATOR_BUFFERQUEUE,
        num_buffers: OPENSL_NUM_BUFFERS,
        format_type: SL_DATAFORMAT_PCM,
        num_channels: OPENSL_NUM_CHANNELS,
        samples_per_sec: freq.wrapping_mul(1000),
        bits_per_sample: OPENSL_BITS_PER_SAMPLE,
        container_size: OPENSL_BITS_PER_SAMPLE,
        channel_mask: SL_SPEAKER_FRONT_LEFT | SL_SPEAKER_FRONT_RIGHT,
        endianness: SL_BYTEORDER_LITTLEENDIAN,
    }
}

/// C: `SLDataLocator_OutputMix sinkLocator` + `SLDataSink sink` —
/// приёмник всегда output mix текущего engine, формата нет
/// (`sink.pFormat = NULL`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataSinkConfig {
    /// C: `sinkLocator.locatorType = SL_DATALOCATOR_OUTPUTMIX;`
    pub locator_type: u32,
    /// C: `sinkLocator.outputMix = snddma_android_outputMix;`
    /// (в модели OnOff: микс создаётся шагом раньше и живёт в state).
    pub from_output_mix: bool,
    /// C: `sink.pFormat = NULL;`
    pub has_format: bool,
}

/// Сборка приёмника как в C (строки 158-161).
pub fn output_mix_sink() -> DataSinkConfig {
    DataSinkConfig {
        locator_type: SL_DATALOCATOR_OUTPUTMIX,
        from_output_mix: true,
        has_format: false,
    }
}

/// C: состояния `SLPlayItf::SetPlayState`, используемые файлом:
/// `SL_PLAYSTATE_PLAYING` / `SL_PLAYSTATE_STOPPED` (`SL_PLAYSTATE_PAUSED`
/// оригиналу не нужен).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlayState {
    /// C: `SL_PLAYSTATE_STOPPED`.
    #[default]
    Stopped,
    /// C: `SL_PLAYSTATE_PLAYING`.
    Playing,
}

// ---- platform trait: все OpenSL-вызовы (REALIZATION: inert-дефолты) ----

/// Платформенный слой OpenSL ES. Реализация на Android — поверх
/// `dlopen("libOpenSLES.so")`/`dlsym` ([`OpenSlEsNativePlatform`],
/// `#[cfg(target_os = "android")]` extern-вызовы), на десктопе
/// недоступна. Порядок методов = порядок вызовов C-оригинала; шаги
/// инициализации возвращают `Err(&'static str)` с точной C-строкой
/// ошибки шага, `Ok(())` ↔ `SL_RESULT_SUCCESS`.
///
/// REALIZATION: дефолты не паникуют — Result-методы возвращают
/// свой `Err(ERR_*)` (init логирует ошибку и завершается `false`),
/// void-методы — пустой no-op (enqueue молча теряет данные у
/// реализации, забывшей переопределить метод; destroy/clear/
/// setPlayState без живой платформы безопасны). Конкретная
/// десктопная платформа [`OpenSlEsNativePlatform`] переопределяет
/// все 21 метод.
pub trait OpenSlEsPlatform {
    /// C: `dlopen( "libOpenSLES.so", RTLD_LAZY )`; нет хэндла →
    /// `"dlopen for libOpenSLES.so"`.
    fn dlopen_lib(&mut self) -> Result<(), &'static str> {
        Err(ERR_DLOPEN)
    }
    /// C: `dlsym( handle, "slCreateEngine" )`; нет → `"resolve slCreateEngine"`.
    fn resolve_sl_create_engine(&mut self) -> Result<(), &'static str> {
        Err(ERR_RESOLVE_CREATE_ENGINE)
    }
    /// C: `dlsym( handle, "SL_IID_ENGINE" )`; нет → `"resolve SL_IID_ENGINE"`.
    fn resolve_iid_engine(&mut self) -> Result<(), &'static str> {
        Err(ERR_RESOLVE_IID_ENGINE)
    }
    /// C: `dlsym( handle, "SL_IID_PLAY" )`; нет → `"resolve SL_IID_PLAY"`.
    fn resolve_iid_play(&mut self) -> Result<(), &'static str> {
        Err(ERR_RESOLVE_IID_PLAY)
    }
    /// C: `dlsym( handle, "SL_IID_BUFFERQUEUE" )`; нет →
    /// `"resolve SL_IID_BUFFERQUEUE"`.
    fn resolve_iid_bufferqueue(&mut self) -> Result<(), &'static str> {
        Err(ERR_RESOLVE_IID_BUFFERQUEUE)
    }
    /// C: `pslCreateEngine( &snddma_android_engine, 0, NULL, 0, NULL, NULL )`;
    /// не `SL_RESULT_SUCCESS` → `"slCreateEngine"`.
    fn sl_create_engine(&mut self) -> Result<(), &'static str> {
        Err(ERR_SL_CREATE_ENGINE)
    }
    /// C: `(*snddma_android_engine)->Realize( engine, SL_BOOLEAN_FALSE )`;
    /// → `"engine->Realize"`.
    fn engine_realize(&mut self) -> Result<(), &'static str> {
        Err(ERR_ENGINE_REALIZE)
    }
    /// C: `(*snddma_android_engine)->GetInterface( engine, *pSL_IID_ENGINE,
    /// &engine )`; → `"engine->GetInterface(ENGINE)"`.
    fn engine_get_interface_engine(&mut self) -> Result<(), &'static str> {
        Err(ERR_ENGINE_GET_INTERFACE_ENGINE)
    }
    /// C: `(*engine)->CreateOutputMix( engine, &snddma_android_outputMix,
    /// 0, NULL, NULL )`; → `"engine->CreateOutputMix"`.
    fn create_output_mix(&mut self) -> Result<(), &'static str> {
        Err(ERR_CREATE_OUTPUT_MIX)
    }
    /// C: `(*snddma_android_outputMix)->Realize( outputMix, SL_BOOLEAN_FALSE )`;
    /// → `"outputMix->Realize"`.
    fn output_mix_realize(&mut self) -> Result<(), &'static str> {
        Err(ERR_OUTPUT_MIX_REALIZE)
    }
    /// C: `(*engine)->CreateAudioPlayer( engine, &snddma_android_player,
    /// &source, &sink, 1, &interfaceID, &interfaceRequired )` с
    /// `interfaceID = *pSL_IID_BUFFERQUEUE`, `interfaceRequired = TRUE`;
    /// → `"engine->CreateAudioPlayer"`.
    fn create_audio_player(
        &mut self,
        _source: &PcmSourceConfig,
        _sink: &DataSinkConfig,
    ) -> Result<(), &'static str> {
        Err(ERR_CREATE_AUDIO_PLAYER)
    }
    /// C: `(*snddma_android_player)->Realize( player, SL_BOOLEAN_FALSE )`;
    /// → `"player->Realize"`.
    fn player_realize(&mut self) -> Result<(), &'static str> {
        Err(ERR_PLAYER_REALIZE)
    }
    /// C: `(*snddma_android_player)->GetInterface( player,
    /// *pSL_IID_BUFFERQUEUE, &snddma_android_bufferQueue )`;
    /// → `"player->GetInterface(BUFFERQUEUE)"`.
    fn player_get_interface_bufferqueue(&mut self) -> Result<(), &'static str> {
        Err(ERR_PLAYER_GET_INTERFACE_BUFFERQUEUE)
    }
    /// C: `(*snddma_android_player)->GetInterface( player, *pSL_IID_PLAY,
    /// &snddma_android_play )`; → `"player->GetInterface(PLAY)"`.
    fn player_get_interface_play(&mut self) -> Result<(), &'static str> {
        Err(ERR_PLAYER_GET_INTERFACE_PLAY)
    }
    /// C: `(*snddma_android_bufferQueue)->RegisterCallback(
    /// bufferQueue, SNDDMA_Android_Callback, NULL )`;
    /// → `"bufferQueue->RegisterCallback"`.
    fn register_callback(&mut self) -> Result<(), &'static str> {
        Err(ERR_REGISTER_CALLBACK)
    }
    /// C: `(*bq)->Enqueue( bq, buf, size )` — результат вызывающие
    /// в C игнорируют (в `S_Activate` и в колбэке). Дефолт: no-op.
    fn enqueue(&mut self, _data: &[u8]) {}
    /// C: `(*snddma_android_play)->SetPlayState( play, SL_PLAYSTATE_*)`.
    /// Дефолт: no-op.
    fn set_play_state(&mut self, _state: PlayState) {}
    /// C: `(*snddma_android_bufferQueue)->Clear( bufferQueue )`.
    /// Дефолт: no-op.
    fn clear_buffer_queue(&mut self) {}
    /// C: `(*snddma_android_player)->Destroy( player )` (shutdown).
    /// Дефолт: no-op.
    fn destroy_player(&mut self) {}
    /// C: `(*snddma_android_outputMix)->Destroy( outputMix )` (shutdown).
    /// Дефолт: no-op.
    fn destroy_output_mix(&mut self) {}
    /// C: `(*snddma_android_engine)->Destroy( engine )` (shutdown).
    /// Дефолт: no-op.
    fn destroy_engine(&mut self) {}
}

/// Пустой стаб на inert-дефолтах трейта (имя и `Copy` сохранены из
/// PASS 1): все Result-вызовы возвращают точную `Err(ERR_*)`, void-
/// вызовы — no-op, без паник. Настоящие вызовы — только через
/// [`OpenSlEsNativePlatform`] на Android.
#[derive(Debug, Clone, Copy, Default)]
pub struct OpenSlEsStub;

impl OpenSlEsPlatform for OpenSlEsStub {}

// ---- REALIZATION: FFI-типы libOpenSLES (SLES/OpenSLES.h, NDK r25c) ----
//
// Типы и vtable-раскладка объявлены на всех платформах (public-API
// не трогают, на десктопе не используются — только layout-тесты);
// настоящие extern-вызовы — строго под `#[cfg(target_os =
// "android")]`. Сверено по заголовку NDK r25c
// (`toolchains/llvm/prebuilt/windows-x86_64/sysroot/usr/include/
// SLES/OpenSLES.h`): SLresult=u32, SLboolean=u32, SLInterfaceID —
// указатель на 16-байтный GUID, SLObjectItf/SLEngineItf/
// SLBufferQueueItf/SLPlayItf — `const Itf_* * const *` (указатель на
// указатель на vtable), порядок методов vtable — как в хедере.

/// C: `typedef const struct SLInterfaceID_ { SLuint32 time_low;
/// SLuint16 time_mid; SLuint16 time_hi_and_version; SLuint16
/// clock_seq; SLuint8 node[6]; } *SLInterfaceID;` — `SLInterfaceID`
/// сам является указателем на GUID.
#[repr(C)]
#[allow(dead_code)]
struct SlInterfaceId {
    time_low: u32,
    time_mid: u16,
    time_hi_and_version: u16,
    clock_seq: u16,
    node: [u8; 6],
}

/// C: `SLInterfaceID` (указатель на GUID из `SL_IID_*` в libOpenSLES).
type SlInterfaceIdPtr = *const SlInterfaceId;

/// C: `SLObjectItf` = `const struct SLObjectItf_ * const *`.
type SlObjectItf = *const *const SlObjectVtable;
/// C: `SLresult (*Realize)(SLObjectItf, SLboolean)`.
type SlObjectRealizeFn = unsafe extern "C" fn(SlObjectItf, u32) -> u32;
/// C: `SLresult (*GetInterface)(SLObjectItf, const SLInterfaceID, void*)`.
type SlObjectGetInterfaceFn =
    unsafe extern "C" fn(SlObjectItf, SlInterfaceIdPtr, *mut c_void) -> u32;
/// C: `void (*Destroy)(SLObjectItf)`.
type SlObjectDestroyFn = unsafe extern "C" fn(SlObjectItf);

/// C: `struct SLObjectItf_` — только используемые слоты; пропущенные
/// методы (`Resume`/`GetState`/`RegisterCallback`/`AbortAsyncOperation`)
/// — плейсхолдеры по одному указателю, чтобы индексы совпадали.
#[repr(C)]
#[allow(dead_code)]
struct SlObjectVtable {
    realize: Option<SlObjectRealizeFn>,
    _resume: *const c_void,
    _get_state: *const c_void,
    get_interface: Option<SlObjectGetInterfaceFn>,
    _register_callback: *const c_void,
    _abort_async_operation: *const c_void,
    destroy: Option<SlObjectDestroyFn>,
}

/// C: `SLEngineItf` = `const struct SLEngineItf_ * const *`.
type SlEngineItf = *const *const SlEngineVtable;
/// C: `SLresult (*CreateOutputMix)(SLEngineItf, SLObjectItf*, SLuint32,
/// const SLInterfaceID*, const SLboolean*)`.
type SlEngineCreateOutputMixFn = unsafe extern "C" fn(
    SlEngineItf,
    *mut SlObjectItf,
    u32,
    *const SlInterfaceIdPtr,
    *const u32,
) -> u32;
/// C: `SLresult (*CreateAudioPlayer)(SLEngineItf, SLObjectItf*,
/// SLDataSource*, SLDataSink*, SLuint32, const SLInterfaceID*,
/// const SLboolean*)`.
type SlEngineCreateAudioPlayerFn = unsafe extern "C" fn(
    SlEngineItf,
    *mut SlObjectItf,
    *mut SlDataSource,
    *mut SlDataSink,
    u32,
    *const SlInterfaceIdPtr,
    *const u32,
) -> u32;

/// C: `struct SLEngineItf_` — `CreateAudioPlayer` слот 2,
/// `CreateOutputMix` слот 7 (перед ними LED/Vibra и Recorder/Midi/
/// Listener/3DGroup по хедеру).
#[repr(C)]
#[allow(dead_code)]
struct SlEngineVtable {
    _create_led_device: *const c_void,
    _create_vibra_device: *const c_void,
    create_audio_player: Option<SlEngineCreateAudioPlayerFn>,
    _create_audio_recorder: *const c_void,
    _create_midi_player: *const c_void,
    _create_listener: *const c_void,
    _create_3d_group: *const c_void,
    create_output_mix: Option<SlEngineCreateOutputMixFn>,
}

/// C: `SLBufferQueueItf` = `const struct SLBufferQueueItf_ * const *`.
type SlBufferQueueItf = *const *const SlBufferQueueVtable;
/// C: `typedef void (SLAPIENTRY *slBufferQueueCallback)(
/// SLBufferQueueItf, void*)`.
type SlBufferQueueCallback = unsafe extern "C" fn(SlBufferQueueItf, *mut c_void);
/// C: `SLresult (*Enqueue)(SLBufferQueueItf, const void*, SLuint32)`.
type SlBufferQueueEnqueueFn =
    unsafe extern "C" fn(SlBufferQueueItf, *const c_void, u32) -> u32;
/// C: `SLresult (*Clear)(SLBufferQueueItf)`.
type SlBufferQueueClearFn = unsafe extern "C" fn(SlBufferQueueItf) -> u32;
/// C: `SLresult (*RegisterCallback)(SLBufferQueueItf,
/// slBufferQueueCallback, void*)`.
type SlBufferQueueRegisterCallbackFn =
    unsafe extern "C" fn(SlBufferQueueItf, SlBufferQueueCallback, *mut c_void) -> u32;

/// C: `struct SLBufferQueueItf_` — Enqueue 0, Clear 1, GetState 2,
/// RegisterCallback 3.
#[repr(C)]
#[allow(dead_code)]
struct SlBufferQueueVtable {
    enqueue: Option<SlBufferQueueEnqueueFn>,
    clear: Option<SlBufferQueueClearFn>,
    _get_state: *const c_void,
    register_callback: Option<SlBufferQueueRegisterCallbackFn>,
}

/// C: `SLPlayItf` = `const struct SLPlayItf_ * const *`.
type SlPlayItf = *const *const SlPlayVtable;
/// C: `SLresult (*SetPlayState)(SLPlayItf, SLuint32)`.
type SlPlaySetPlayStateFn = unsafe extern "C" fn(SlPlayItf, u32) -> u32;

/// C: `struct SLPlayItf_` — `SetPlayState` слот 0.
#[repr(C)]
#[allow(dead_code)]
struct SlPlayVtable {
    set_play_state: Option<SlPlaySetPlayStateFn>,
}

/// C: `SL_API SLresult SLAPIENTRY slCreateEngine(SLObjectItf*,
/// SLuint32, const SLEngineOption*, SLuint32, const SLInterfaceID*,
/// const SLboolean*)` (все опции/интерфейсы в C — NULL/0).
type SlCreateEngineFn = unsafe extern "C" fn(
    *mut SlObjectItf,
    u32,
    *const c_void,
    u32,
    *const SlInterfaceIdPtr,
    *const u32,
) -> u32;

/// C: `typedef struct SLDataLocator_BufferQueue { SLuint32
/// locatorType; SLuint32 numBuffers; }`.
#[repr(C)]
#[allow(dead_code)]
struct SlDataLocatorBufferQueue {
    locator_type: u32,
    num_buffers: u32,
}

/// C: `typedef struct SLDataFormat_PCM_ { SLuint32 formatType;
/// SLuint32 numChannels; SLuint32 samplesPerSec; SLuint32
/// bitsPerSample; SLuint32 containerSize; SLuint32 channelMask;
/// SLuint32 endianness; }` — все поля u32 (в [`PcmSourceConfig`]
/// bits/container — u16, при сборке FFI расширяются).
#[repr(C)]
#[allow(dead_code)]
struct SlDataFormatPcm {
    format_type: u32,
    num_channels: u32,
    samples_per_sec: u32,
    bits_per_sample: u32,
    container_size: u32,
    channel_mask: u32,
    endianness: u32,
}

/// C: `typedef struct SLDataSource_ { void *pLocator; void *pFormat; }`.
#[repr(C)]
#[allow(dead_code)]
struct SlDataSource {
    p_locator: *mut c_void,
    p_format: *mut c_void,
}

/// C: `typedef struct SLDataLocator_OutputMix { SLuint32
/// locatorType; SLObjectItf outputMix; }`.
#[repr(C)]
#[allow(dead_code)]
struct SlDataLocatorOutputMix {
    locator_type: u32,
    output_mix: SlObjectItf,
}

/// C: `typedef struct SLDataSink_ { void *pLocator; void *pFormat; }`.
#[repr(C)]
#[allow(dead_code)]
struct SlDataSink {
    p_locator: *mut c_void,
    p_format: *mut c_void,
}

// Android: `dlopen`/`dlsym` (в C — из `<dlfcn.h>`, `RTLD_LAZY`=1).
#[cfg(target_os = "android")]
#[link(name = "dl")]
extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

/// C: `#define RTLD_LAZY 0x00001` (`dlfcn.h`, Android).
#[cfg(target_os = "android")]
const RTLD_LAZY: c_int = 0x00001;

#[cfg(target_os = "android")]
fn sl_ok(result: u32) -> bool {
    result == SL_RESULT_SUCCESS as u32
}

/// Android: `(*obj)->Realize(obj, SL_BOOLEAN_FALSE)` — общий шаг
/// engine/outputMix/player.
#[cfg(target_os = "android")]
fn sl_object_realize(obj: SlObjectItf, err: &'static str) -> Result<(), &'static str> {
    if obj.is_null() {
        return Err(err);
    }
    // SAFETY: obj — живой SLObjectItf из slCreateEngine/CreateOutputMix/
    // CreateAudioPlayer; *obj — его vtable. Читаем только слот realize.
    let vtable = unsafe { *obj };
    if vtable.is_null() {
        return Err(err);
    }
    let realize = unsafe { (*vtable).realize }.ok_or(err)?;
    // SAFETY: realize — Realize из vtable объекта, obj ему принадлежит.
    let result = unsafe { realize(obj, SL_BOOLEAN_FALSE) };
    if sl_ok(result) {
        Ok(())
    } else {
        Err(err)
    }
}

/// Android: `(*obj)->GetInterface(obj, iid, &iface)`; возвращает
/// адрес интерфейса как `*const c_void` (кастуется вызывающим в
/// нужный `Sl*Itf`).
#[cfg(target_os = "android")]
fn sl_object_get_interface(
    obj: SlObjectItf,
    iid: SlInterfaceIdPtr,
    err: &'static str,
) -> Result<*const c_void, &'static str> {
    if obj.is_null() || iid.is_null() {
        return Err(err);
    }
    // SAFETY: как в sl_object_realize.
    let vtable = unsafe { *obj };
    if vtable.is_null() {
        return Err(err);
    }
    let get_interface = unsafe { (*vtable).get_interface }.ok_or(err)?;
    let mut iface: *const c_void = std::ptr::null();
    // SAFETY: get_interface пишет SLEngineItf/SLBufferQueueItf/SLPlayItf
    // (указатель) в *mut iface; iid — указатель на GUID из dlsym.
    let result = unsafe { get_interface(obj, iid, &mut iface as *mut *const c_void as *mut c_void) };
    if sl_ok(result) {
        Ok(iface)
    } else {
        Err(err)
    }
}

/// Android: `(*obj)->Destroy(obj)`; null-гард — шаг shutdown в C
/// зовёт Destroy только по ненулевым указателям, здесь null тоже
/// безопасен.
#[cfg(target_os = "android")]
fn sl_object_destroy(obj: SlObjectItf) {
    if obj.is_null() {
        return;
    }
    // SAFETY: как в sl_object_realize; слот destroy по хедеру — 6.
    let vtable = unsafe { *obj };
    if vtable.is_null() {
        return;
    }
    if let Some(destroy) = unsafe { (*vtable).destroy } {
        // SAFETY: destroy — Object Destroy из vtable живого объекта.
        unsafe { destroy(obj) };
    }
}

// ---- REALIZATION: конкретная платформа поверх libOpenSLES ----

/// Конкретная платформенная реализация [`OpenSlEsPlatform`]
/// (алиас [`RealOpenSlEsPlatform`]).
///
/// Android (`#[cfg(target_os = "android")]`): настоящие extern-вызовы
/// в `libOpenSLES.so` в том же порядке, что C `SNDDMA_Android_Init`:
/// `dlopen("libOpenSLES.so", RTLD_LAZY)` → `dlsym` (`slCreateEngine`,
/// `SL_IID_ENGINE`/`SL_IID_PLAY`/`SL_IID_BUFFERQUEUE`) →
/// `slCreateEngine` → Realize/GetInterface(engine) → CreateOutputMix
/// (+Realize) → CreateAudioPlayer (buffer queue, 1 интерфейс
/// BUFFERQUEUE required) (+Realize, GetInterface BUFFERQUEUE/PLAY) →
/// RegisterCallback с платформой в качестве контекста (см.
/// [`Self::link_callback_sound`]). Результат каждого шага сверяется
/// с `SL_RESULT_SUCCESS`, при расхождении — точная строка `ERR_*`.
/// Enqueue/SetPlayState/Clear/Destroy зовут соответствующие слоты
/// vtable, если интерфейс жив, иначе no-op (результат в C у этих
/// вызовов игнорируется — здесь так же).
///
/// Desktop (`#[cfg(not(target_os = "android"))]`): библиотека
/// недоступна, Result-методы возвращают свою `Err(ERR_*)` (первый
/// же шаг `dlopen_lib` — `Err(ERR_DLOPEN)`, поэтому
/// `OpenslesSound::snddma_init` на десктопе завершается `false`,
/// логирует ошибку и зовёт shutdown по пустым флагам — без паник).
/// Void-методы записывают наблюдаемое состояние (`enqueued`,
/// `play_state`, счётчики clear/callback, флаги destroy) и ничего
/// не вызывают; `create_audio_player` запоминает source/sink и
/// возвращает `Err(ERR_CREATE_AUDIO_PLAYER)`. Сырые FFI-хэндлы на
/// десктопе всегда null.
///
/// Колбэк: [`Self::buffer_queue_trampoline`] регистрируется вместо
/// C `SNDDMA_Android_Callback`. Интегратор до `snddma_init` зовёт
/// [`Self::link_callback_sound`] с указателем на свой
/// [`OpenslesSound`] (в C эту роль играют глобалы
/// `dma`/`snddma_android_pos`/`snddma_android_size`); трамплин с
/// аудио-потока вызывает `OpenslesSound::snddma_android_callback`,
/// тот сдвигает половины буфера и зовёт настоящий `enqueue`.
/// Без линковки трамплин только считает вызовы. Реэнтерабельность
/// (повторный вход до возврата) подавляется флагом `in_callback`.
/// Хэндл `dlopen` не закрывается — как в C (`dlclose` там нет).
#[allow(dead_code)]
pub struct OpenSlEsNativePlatform {
    /// `dlopen("libOpenSLES.so")`-хэндл (C: локальный `handle` в init).
    handle: *mut c_void,
    /// Разрешённый `slCreateEngine` (C: `pslCreateEngine`).
    create_engine: Option<SlCreateEngineFn>,
    /// Разрешённые IID (C: `pSL_IID_ENGINE`/`pSL_IID_PLAY`/
    /// `pSL_IID_BUFFERQUEUE` — указатели на GUID-переменные либы).
    iid_engine: SlInterfaceIdPtr,
    iid_play: SlInterfaceIdPtr,
    iid_bufferqueue: SlInterfaceIdPtr,
    /// C-глобалы объектов: `snddma_android_engine` (+ SL_ENGINE iface),
    /// `snddma_android_outputMix`, `snddma_android_player`,
    /// `snddma_android_bufferQueue`, `snddma_android_play`.
    engine_obj: SlObjectItf,
    engine_itf: SlEngineItf,
    output_mix_obj: SlObjectItf,
    player_obj: SlObjectItf,
    buffer_queue_itf: SlBufferQueueItf,
    play_itf: SlPlayItf,
    /// Линковка [`OpenslesSound`] для трамплина колбэка (см. выше);
    /// null = трамплин только считает вызовы.
    callback_sound: *mut OpenslesSound,
    /// Флаг «мы уже внутри колбэка» против реэнтерабельного входа.
    in_callback: bool,
    /// `dlopen_lib` успешен (на Android — хэндл ненулевой).
    pub loaded: bool,
    /// `RegisterCallback` успешен.
    pub callback_registered: bool,
    /// Сколько раз сработал трамплин колбэка.
    pub callback_calls: usize,
    /// Запомненные source/sink последнего `create_audio_player`
    /// (на десктопе — единственный наблюдаемый эффект метода).
    pub last_source: Option<PcmSourceConfig>,
    pub last_sink: Option<DataSinkConfig>,
    /// Очередь реально отправленных на выход байт (только десктоп:
    /// на Android каждая половина уходит в Enqueue и не хранится).
    pub enqueued: Vec<Vec<u8>>,
    /// Последнее `set_play_state`.
    pub play_state: Option<PlayState>,
    /// Сколько раз звали `clear_buffer_queue`.
    pub clear_calls: usize,
    /// Флаги вызовов destroy (по объектам C `snddma_android_*`).
    pub destroyed_player: bool,
    pub destroyed_output_mix: bool,
    pub destroyed_engine: bool,
}

impl std::fmt::Debug for OpenSlEsNativePlatform {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenSlEsNativePlatform")
            .field("handle", &self.handle)
            .field("loaded", &self.loaded)
            .field("callback_registered", &self.callback_registered)
            .field("callback_calls", &self.callback_calls)
            .field("in_callback", &self.in_callback)
            .field("last_source", &self.last_source)
            .field("last_sink", &self.last_sink)
            .field("enqueued", &self.enqueued)
            .field("play_state", &self.play_state)
            .field("clear_calls", &self.clear_calls)
            .field("destroyed_player", &self.destroyed_player)
            .field("destroyed_output_mix", &self.destroyed_output_mix)
            .field("destroyed_engine", &self.destroyed_engine)
            .finish_non_exhaustive()
    }
}

impl Default for OpenSlEsNativePlatform {
    fn default() -> Self {
        OpenSlEsNativePlatform {
            handle: std::ptr::null_mut(),
            create_engine: None,
            iid_engine: std::ptr::null(),
            iid_play: std::ptr::null(),
            iid_bufferqueue: std::ptr::null(),
            engine_obj: std::ptr::null(),
            engine_itf: std::ptr::null(),
            output_mix_obj: std::ptr::null(),
            player_obj: std::ptr::null(),
            buffer_queue_itf: std::ptr::null(),
            play_itf: std::ptr::null(),
            callback_sound: std::ptr::null_mut(),
            in_callback: false,
            loaded: false,
            callback_registered: false,
            callback_calls: 0,
            last_source: None,
            last_sink: None,
            enqueued: Vec::new(),
            play_state: None,
            clear_calls: 0,
            destroyed_player: false,
            destroyed_output_mix: false,
            destroyed_engine: false,
        }
    }
}

/// Алиас для [`OpenSlEsNativePlatform`].
pub type RealOpenSlEsPlatform = OpenSlEsNativePlatform;

impl OpenSlEsNativePlatform {
    pub fn new() -> Self {
        Self::default()
    }

    /// Привязать [`OpenslesSound`] к трамплину колбэка (интегратор
    /// зовёт до `snddma_init`; указатель обязан оставаться валидным
    /// и не пересекаться с платформой, пока живёт линковка — аналог
    /// C-глобалов `dma`/`snddma_android_pos`).
    pub fn link_callback_sound(&mut self, sound: &mut OpenslesSound) {
        self.callback_sound = sound as *mut OpenslesSound;
    }

    /// Отвязать [`OpenslesSound`] от трамплина (перед drop звука).
    pub fn unlink_callback_sound(&mut self) {
        self.callback_sound = std::ptr::null_mut();
    }

    /// Трамлин на место C `SNDDMA_Android_Callback(bq, context)`:
    /// `context` — `*mut OpenSlEsNativePlatform` (ставит
    /// `register_callback` на Android). Считает вызов, при живой
    /// линковке гоняет `OpenslesSound::snddma_android_callback`
    /// (тот сам вызовет `enqueue` платформы). Без линковки и без
    /// валидного контекста — только счётчик/выход.
    #[allow(dead_code)] // Android: только адрес функции в RegisterCallback; десктоп: тесты.
    unsafe extern "C" fn buffer_queue_trampoline(
        _caller: SlBufferQueueItf,
        context: *mut c_void,
    ) {
        if context.is_null() {
            return;
        }
        // SAFETY: context получен из register_callback (Android) как
        // `self as *mut Self` этой платформы, либо установлен тестом
        // с живым экземпляром. Владелец на время колбэка не двигает.
        let platform = unsafe { &mut *(context as *mut Self) };
        platform.callback_calls += 1;
        if platform.in_callback || platform.callback_sound.is_null() {
            return;
        }
        platform.in_callback = true;
        let sound_ptr = platform.callback_sound;
        // SAFETY: link_callback_sound гарантирует валидный, не
        // пересекающийся с платформой OpenslesSound на время линковки.
        let sound = unsafe { &mut *sound_ptr };
        sound.snddma_android_callback(platform);
        platform.in_callback = false;
    }

    /// Android: `dlsym(handle, name)` как `*const c_void`
    /// (null-хэндл или отсутствующий символ → null).
    #[cfg(target_os = "android")]
    fn sym(&self, name: &'static [u8]) -> *const c_void {
        if self.handle.is_null() {
            return std::ptr::null();
        }
        // SAFETY: name — статическая NUL-терминированная строка;
        // handle — живой результат dlopen.
        unsafe { dlsym(self.handle, name.as_ptr() as *const c_char) as *const c_void }
    }
}

impl OpenSlEsPlatform for OpenSlEsNativePlatform {
    fn dlopen_lib(&mut self) -> Result<(), &'static str> {
        #[cfg(target_os = "android")]
        {
            // SAFETY: статическое NUL-имя библиотеки из C.
            let handle = unsafe {
                dlopen(b"libOpenSLES.so\0".as_ptr() as *const c_char, RTLD_LAZY)
            };
            if handle.is_null() {
                return Err(ERR_DLOPEN);
            }
            self.handle = handle;
            self.loaded = true;
            Ok(())
        }
        #[cfg(not(target_os = "android"))]
        {
            Err(ERR_DLOPEN)
        }
    }

    fn resolve_sl_create_engine(&mut self) -> Result<(), &'static str> {
        #[cfg(target_os = "android")]
        {
            let raw = self.sym(b"slCreateEngine\0");
            if raw.is_null() {
                return Err(ERR_RESOLVE_CREATE_ENGINE);
            }
            // SAFETY: raw — адрес экспортируемого slCreateEngine либы,
            // сигнатура совпадает с SlCreateEngineFn по OpenSLES.h.
            self.create_engine = Some(unsafe { std::mem::transmute(raw) });
            Ok(())
        }
        #[cfg(not(target_os = "android"))]
        {
            Err(ERR_RESOLVE_CREATE_ENGINE)
        }
    }

    fn resolve_iid_engine(&mut self) -> Result<(), &'static str> {
        #[cfg(target_os = "android")]
        {
            let raw = self.sym(b"SL_IID_ENGINE\0");
            if raw.is_null() {
                return Err(ERR_RESOLVE_IID_ENGINE);
            }
            self.iid_engine = raw as SlInterfaceIdPtr;
            Ok(())
        }
        #[cfg(not(target_os = "android"))]
        {
            Err(ERR_RESOLVE_IID_ENGINE)
        }
    }

    fn resolve_iid_play(&mut self) -> Result<(), &'static str> {
        #[cfg(target_os = "android")]
        {
            let raw = self.sym(b"SL_IID_PLAY\0");
            if raw.is_null() {
                return Err(ERR_RESOLVE_IID_PLAY);
            }
            self.iid_play = raw as SlInterfaceIdPtr;
            Ok(())
        }
        #[cfg(not(target_os = "android"))]
        {
            Err(ERR_RESOLVE_IID_PLAY)
        }
    }

    fn resolve_iid_bufferqueue(&mut self) -> Result<(), &'static str> {
        #[cfg(target_os = "android")]
        {
            let raw = self.sym(b"SL_IID_BUFFERQUEUE\0");
            if raw.is_null() {
                return Err(ERR_RESOLVE_IID_BUFFERQUEUE);
            }
            self.iid_bufferqueue = raw as SlInterfaceIdPtr;
            Ok(())
        }
        #[cfg(not(target_os = "android"))]
        {
            Err(ERR_RESOLVE_IID_BUFFERQUEUE)
        }
    }

    fn sl_create_engine(&mut self) -> Result<(), &'static str> {
        #[cfg(target_os = "android")]
        {
            let create = match self.create_engine {
                Some(f) => f,
                None => return Err(ERR_SL_CREATE_ENGINE),
            };
            let mut engine_obj: SlObjectItf = std::ptr::null();
            // SAFETY: create — slCreateEngine из либы; нули/NULL —
            // ровно аргументы C (0, NULL, 0, NULL, NULL), длинный
            // хвост SLEngineOption/SLInterfaceID не материализуется.
            let result = unsafe {
                create(
                    &mut engine_obj,
                    0,
                    std::ptr::null(),
                    0,
                    std::ptr::null(),
                    std::ptr::null(),
                )
            };
            if !sl_ok(result) || engine_obj.is_null() {
                return Err(ERR_SL_CREATE_ENGINE);
            }
            self.engine_obj = engine_obj;
            Ok(())
        }
        #[cfg(not(target_os = "android"))]
        {
            Err(ERR_SL_CREATE_ENGINE)
        }
    }

    fn engine_realize(&mut self) -> Result<(), &'static str> {
        #[cfg(target_os = "android")]
        {
            sl_object_realize(self.engine_obj, ERR_ENGINE_REALIZE)
        }
        #[cfg(not(target_os = "android"))]
        {
            Err(ERR_ENGINE_REALIZE)
        }
    }

    fn engine_get_interface_engine(&mut self) -> Result<(), &'static str> {
        #[cfg(target_os = "android")]
        {
            let iface = sl_object_get_interface(
                self.engine_obj,
                self.iid_engine,
                ERR_ENGINE_GET_INTERFACE_ENGINE,
            )?;
            self.engine_itf = iface as SlEngineItf;
            Ok(())
        }
        #[cfg(not(target_os = "android"))]
        {
            Err(ERR_ENGINE_GET_INTERFACE_ENGINE)
        }
    }

    fn create_output_mix(&mut self) -> Result<(), &'static str> {
        #[cfg(target_os = "android")]
        {
            if self.engine_itf.is_null() {
                return Err(ERR_CREATE_OUTPUT_MIX);
            }
            // SAFETY: engine_itf — живой SLEngineItf из GetInterface(ENGINE).
            let vtable = unsafe { *self.engine_itf };
            if vtable.is_null() {
                return Err(ERR_CREATE_OUTPUT_MIX);
            }
            let create = unsafe { (*vtable).create_output_mix }
                .ok_or(ERR_CREATE_OUTPUT_MIX)?;
            let mut mix_obj: SlObjectItf = std::ptr::null();
            // SAFETY: create — CreateOutputMix; аргументы (0, NULL, NULL)
            // как в C; &mut mix_obj — валидный SLObjectItf*.
            let result = unsafe {
                create(
                    self.engine_itf,
                    &mut mix_obj,
                    0,
                    std::ptr::null(),
                    std::ptr::null(),
                )
            };
            if !sl_ok(result) || mix_obj.is_null() {
                return Err(ERR_CREATE_OUTPUT_MIX);
            }
            self.output_mix_obj = mix_obj;
            Ok(())
        }
        #[cfg(not(target_os = "android"))]
        {
            Err(ERR_CREATE_OUTPUT_MIX)
        }
    }

    fn output_mix_realize(&mut self) -> Result<(), &'static str> {
        #[cfg(target_os = "android")]
        {
            sl_object_realize(self.output_mix_obj, ERR_OUTPUT_MIX_REALIZE)
        }
        #[cfg(not(target_os = "android"))]
        {
            Err(ERR_OUTPUT_MIX_REALIZE)
        }
    }

    fn create_audio_player(
        &mut self,
        source: &PcmSourceConfig,
        sink: &DataSinkConfig,
    ) -> Result<(), &'static str> {
        self.last_source = Some(*source);
        self.last_sink = Some(*sink);
        #[cfg(target_os = "android")]
        {
            if self.engine_itf.is_null() || self.output_mix_obj.is_null() {
                return Err(ERR_CREATE_AUDIO_PLAYER);
            }
            // SAFETY: engine_itf живой (см. create_output_mix).
            let vtable = unsafe { *self.engine_itf };
            if vtable.is_null() {
                return Err(ERR_CREATE_AUDIO_PLAYER);
            }
            let create = unsafe { (*vtable).create_audio_player }
                .ok_or(ERR_CREATE_AUDIO_PLAYER)?;
            let source_locator = SlDataLocatorBufferQueue {
                locator_type: source.locator_type,
                num_buffers: source.num_buffers,
            };
            let source_format = SlDataFormatPcm {
                format_type: source.format_type,
                num_channels: source.num_channels,
                samples_per_sec: source.samples_per_sec,
                bits_per_sample: source.bits_per_sample as u32,
                container_size: source.container_size as u32,
                channel_mask: source.channel_mask,
                endianness: source.endianness,
            };
            let mut source_ffi = SlDataSource {
                p_locator: &source_locator as *const _ as *mut c_void,
                p_format: &source_format as *const _ as *mut c_void,
            };
            let sink_locator = SlDataLocatorOutputMix {
                locator_type: sink.locator_type,
                output_mix: self.output_mix_obj,
            };
            let mut sink_ffi = SlDataSink {
                p_locator: &sink_locator as *const _ as *mut c_void,
                p_format: std::ptr::null_mut(),
            };
            let interface_ids: [SlInterfaceIdPtr; 1] = [self.iid_bufferqueue];
            let interface_required: [u32; 1] = [SL_BOOLEAN_TRUE];
            let mut player_obj: SlObjectItf = std::ptr::null();
            // SAFETY: все FFI-структуры живут до конца вызова; локаторы/
            // формат — ровно поля C (sink.pFormat = NULL); интерфейс
            // один, BUFFERQUEUE, required=TRUE.
            let result = unsafe {
                create(
                    self.engine_itf,
                    &mut player_obj,
                    &mut source_ffi,
                    &mut sink_ffi,
                    1,
                    interface_ids.as_ptr(),
                    interface_required.as_ptr(),
                )
            };
            if !sl_ok(result) || player_obj.is_null() {
                return Err(ERR_CREATE_AUDIO_PLAYER);
            }
            self.player_obj = player_obj;
            Ok(())
        }
        #[cfg(not(target_os = "android"))]
        {
            Err(ERR_CREATE_AUDIO_PLAYER)
        }
    }

    fn player_realize(&mut self) -> Result<(), &'static str> {
        #[cfg(target_os = "android")]
        {
            sl_object_realize(self.player_obj, ERR_PLAYER_REALIZE)
        }
        #[cfg(not(target_os = "android"))]
        {
            Err(ERR_PLAYER_REALIZE)
        }
    }

    fn player_get_interface_bufferqueue(&mut self) -> Result<(), &'static str> {
        #[cfg(target_os = "android")]
        {
            let iface = sl_object_get_interface(
                self.player_obj,
                self.iid_bufferqueue,
                ERR_PLAYER_GET_INTERFACE_BUFFERQUEUE,
            )?;
            self.buffer_queue_itf = iface as SlBufferQueueItf;
            Ok(())
        }
        #[cfg(not(target_os = "android"))]
        {
            Err(ERR_PLAYER_GET_INTERFACE_BUFFERQUEUE)
        }
    }

    fn player_get_interface_play(&mut self) -> Result<(), &'static str> {
        #[cfg(target_os = "android")]
        {
            let iface = sl_object_get_interface(
                self.player_obj,
                self.iid_play,
                ERR_PLAYER_GET_INTERFACE_PLAY,
            )?;
            self.play_itf = iface as SlPlayItf;
            Ok(())
        }
        #[cfg(not(target_os = "android"))]
        {
            Err(ERR_PLAYER_GET_INTERFACE_PLAY)
        }
    }

    fn register_callback(&mut self) -> Result<(), &'static str> {
        #[cfg(target_os = "android")]
        {
            if self.buffer_queue_itf.is_null() {
                return Err(ERR_REGISTER_CALLBACK);
            }
            // SAFETY: buffer_queue_itf — живой SLBufferQueueItf из
            // GetInterface(BUFFERQUEUE).
            let vtable = unsafe { *self.buffer_queue_itf };
            if vtable.is_null() {
                return Err(ERR_REGISTER_CALLBACK);
            }
            let register = unsafe { (*vtable).register_callback }
                .ok_or(ERR_REGISTER_CALLBACK)?;
            let context = self as *mut Self as *mut c_void;
            // SAFETY: register — RegisterCallback; трамплин — наш
            // buffer_queue_trampoline, контекст — эта платформа
            // (интегратор держит её живой на время игры, как C-глобалы).
            let result = unsafe {
                register(
                    self.buffer_queue_itf,
                    Self::buffer_queue_trampoline,
                    context,
                )
            };
            if !sl_ok(result) {
                return Err(ERR_REGISTER_CALLBACK);
            }
            self.callback_registered = true;
            Ok(())
        }
        #[cfg(not(target_os = "android"))]
        {
            Err(ERR_REGISTER_CALLBACK)
        }
    }

    fn enqueue(&mut self, data: &[u8]) {
        #[cfg(not(target_os = "android"))]
        {
            self.enqueued.push(data.to_vec());
        }
        #[cfg(target_os = "android")]
        {
            if self.buffer_queue_itf.is_null() {
                return;
            }
            // SAFETY: buffer_queue_itf живой; data валиден на вызов.
            let vtable = unsafe { *self.buffer_queue_itf };
            if vtable.is_null() {
                return;
            }
            if let Some(enqueue) = unsafe { (*vtable).enqueue } {
                let size = u32::try_from(data.len()).unwrap_or(u32::MAX);
                // SAFETY: enqueue — BufferQueue Enqueue; результат в C
                // вызывающие игнорируют, здесь так же.
                let _ = unsafe { enqueue(self.buffer_queue_itf, data.as_ptr() as *const c_void, size) };
            }
        }
    }

    fn set_play_state(&mut self, state: PlayState) {
        self.play_state = Some(state);
        #[cfg(target_os = "android")]
        {
            if self.play_itf.is_null() {
                return;
            }
            // SAFETY: play_itf — живой SLPlayItf из GetInterface(PLAY).
            let vtable = unsafe { *self.play_itf };
            if vtable.is_null() {
                return;
            }
            if let Some(set_state) = unsafe { (*vtable).set_play_state } {
                let sl_state = match state {
                    PlayState::Playing => SL_PLAYSTATE_PLAYING,
                    PlayState::Stopped => SL_PLAYSTATE_STOPPED,
                };
                // SAFETY: set_state — Play SetPlayState; результат в C
                // не проверяется.
                let _ = unsafe { set_state(self.play_itf, sl_state) };
            }
        }
    }

    fn clear_buffer_queue(&mut self) {
        self.clear_calls += 1;
        #[cfg(target_os = "android")]
        {
            if self.buffer_queue_itf.is_null() {
                return;
            }
            // SAFETY: как в enqueue.
            let vtable = unsafe { *self.buffer_queue_itf };
            if vtable.is_null() {
                return;
            }
            if let Some(clear) = unsafe { (*vtable).clear } {
                // SAFETY: clear — BufferQueue Clear; результат в C
                // не проверяется.
                let _ = unsafe { clear(self.buffer_queue_itf) };
            }
        }
    }

    fn destroy_player(&mut self) {
        self.destroyed_player = true;
        #[cfg(target_os = "android")]
        {
            sl_object_destroy(self.player_obj);
        }
        self.player_obj = std::ptr::null();
        // Интерфейсы плеера после Destroy недействительны.
        self.buffer_queue_itf = std::ptr::null();
        self.play_itf = std::ptr::null();
        self.callback_registered = false;
    }

    fn destroy_output_mix(&mut self) {
        self.destroyed_output_mix = true;
        #[cfg(target_os = "android")]
        {
            sl_object_destroy(self.output_mix_obj);
        }
        self.output_mix_obj = std::ptr::null();
    }

    fn destroy_engine(&mut self) {
        self.destroyed_engine = true;
        #[cfg(target_os = "android")]
        {
            sl_object_destroy(self.engine_obj);
        }
        self.engine_obj = std::ptr::null();
        self.engine_itf = std::ptr::null();
        // dlclose в C нет — хэндл и резолвы остаются (как C-глобалы
        // pSL_IID_*/pslCreateEngine после shutdown).
    }
}

// ---- engine hooks (dedup: внешние вызовы движка) ----

/// Внешние вызовы движка, нужные этому файлу. Дефолты — пустые no-op:
/// интегратор подставляет настоящие `MsgDev`/`Msg`/`S_StopAllSounds`.
pub trait EngineHooks {
    /// C: `Msg(...)`.
    fn msg(&self, _text: &str) {}
    /// C: `MsgDev( level, ... )` (`level` — `D_*` выше).
    fn msg_dev(&self, _level: i32, _text: &str) {}
    /// C: `S_StopAllSounds()` (`sound.h:309`, тело — `s_main.c`);
    /// вызывается из `SNDDMA_GetSoundtime` при сбросе `paintedtime`.
    fn stop_all_sounds(&self) {}
}

/// Пустые дефолтные хуки: `()` ничего не логирует.
impl EngineHooks for () {}

// ---- buffer layout: чистая арифметика init (строки 177-189) ----

/// Эффективный `s_samplecount` как в C:
/// `samples = s_samplecount->integer; if( !samples ) samples = 4096;`
pub fn effective_samplecount(samplecount: i32) -> i32 {
    if samplecount == 0 {
        DEFAULT_SAMPLECOUNT
    } else {
        samplecount
    }
}

/// Раскладка DMA-буфера после init:
/// `dma.samples = samples * numChannels`,
/// `snddma_android_size = dma.samples * (bitsPerSample >> 3)`,
/// буфер — `snddma_android_size * 2` (две половины на buffer queue),
/// `dma.sampleframes = dma.samples / channels`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BufferLayout {
    /// Эффективный сэмплкаунт после фолбэка 0 → 4096.
    pub samplecount: i32,
    /// C: `dma.samples` (= `samplecount * 2`, стерео-интерлив).
    pub dma_samples: i32,
    /// C: `snddma_android_size` — байты одной половины буфера.
    pub half_bytes: i32,
    /// C: `Z_Malloc( snddma_android_size * 2 )` — байты всего буфера.
    pub total_bytes: usize,
    /// C: `dma.sampleframes = dma.samples / dma.format.channels;`
    pub sampleframes: i32,
}

/// Чистый расчёт раскладки. `None` ↔ в C `Z_Malloc` вернул бы NULL
/// (отрицательный/огромный размер после приведения к `size_t`) и init
/// вернул бы `"malloc"`; в C `samplecount <= 0` (кроме 0→4096) и
/// переполнение `i32` — здесь `None`, без UB.
pub fn buffer_layout(samplecount: i32) -> Option<BufferLayout> {
    let samplecount = effective_samplecount(samplecount);
    let dma_samples = samplecount.checked_mul(OPENSL_NUM_CHANNELS as i32)?;
    let half_bytes = dma_samples.checked_mul((OPENSL_BITS_PER_SAMPLE >> 3) as i32)?;
    let total_bytes = (half_bytes as usize).checked_mul(2)?;
    let sampleframes = dma_samples / OPENSL_NUM_CHANNELS as i32;
    Some(BufferLayout {
        samplecount,
        dma_samples,
        half_bytes,
        total_bytes,
        sampleframes,
    })
}

// ---- state: C-глобалы файла + extern paintedtime ----

/// Состояние бэкенда: C-глобалы `snddma_android_engine/outputMix/
/// player/bufferQueue/play`, `snddma_android_pos/size`, pthread-мьютекс
/// `snddma_android_mutex` (здесь — флаг `mutex_locked`, без блокировки;
/// настоящий мьютекс — на стороне Android-адаптера), extern
/// `paintedtime` и статики `buffers`/`oldsamplepos` из
/// `SNDDMA_GetSoundtime`. Указатели объектов свёрнуты в
/// `has_engine`/`has_output_mix`/`has_player` («ненулевой в C»).
#[derive(Debug, Clone, PartialEq)]
pub struct OpenslesSound {
    /// C: `extern dma_t dma;`
    pub dma: dma_t,
    /// C: `extern int paintedtime;` (владелец — `s_main.c`).
    pub paintedtime: i32,
    /// C: `static int snddma_android_pos;` — монотонный счётчик
    /// колбэков (`pos += dma.samples` на каждый), без модуля!
    pub pos: i32,
    /// C: `static int snddma_android_size;` — байты одной половины.
    pub size: i32,
    /// C: `snddma_android_engine != NULL`.
    pub has_engine: bool,
    /// C: `snddma_android_outputMix != NULL`.
    pub has_output_mix: bool,
    /// C: `snddma_android_player != NULL`.
    pub has_player: bool,
    /// Последнее успешное `SetPlayState` (в C хранится только указатель
    /// `snddma_android_play`; здесь — зеркало для тестов/диагностики).
    pub play_state: PlayState,
    /// C: `pthread_mutex_t snddma_android_mutex` — флаг состояния:
    /// `BeginPainting` ставит, `Submit` снимает, колбэк берёт/снимает.
    /// Реальной блокировки нет (см. doc модуля).
    pub mutex_locked: bool,
    /// C: `static int buffers;` внутри `SNDDMA_GetSoundtime`.
    pub buffers: i32,
    /// C: `static int oldsamplepos;` внутри `SNDDMA_GetSoundtime`.
    pub oldsamplepos: i32,
}

impl Default for OpenslesSound {
    fn default() -> Self {
        OpenslesSound {
            dma: dma_t::default(),
            paintedtime: 0,
            pos: 0,
            size: 0,
            has_engine: false,
            has_output_mix: false,
            has_player: false,
            play_state: PlayState::Stopped,
            mutex_locked: false,
            buffers: 0,
            oldsamplepos: 0,
        }
    }
}

impl OpenslesSound {
    /// Размер одной половины буфера в байтах как `usize`
    /// (отрицательный C-`size` до init — 0).
    fn half_bytes(&self) -> usize {
        if self.size < 0 {
            0
        } else {
            self.size as usize
        }
    }

    /// C: `pthread_mutex_lock( &snddma_android_mutex )` — только флаг
    /// (повторный lock не блокирует и не паникует, в отличие от C).
    fn lock_mutex(&mut self) {
        self.mutex_locked = true;
    }

    /// C: `pthread_mutex_unlock( &snddma_android_mutex )`.
    fn unlock_mutex(&mut self) {
        self.mutex_locked = false;
    }

    /// C: `void S_Activate( qboolean active )` (строки 53-71).
    /// Неинициализированный DMA — ранний выход без вызовов платформы.
    /// `active`: занулить весь двойной буфер (`size*2`), enqueue первой
    /// половины, `SL_PLAYSTATE_PLAYING`. Иначе: `SL_PLAYSTATE_STOPPED`,
    /// затем `Clear` очереди. (Замедленный комментарий про
    /// `s_globalfocus` в C не действует.)
    pub fn s_activate<P: OpenSlEsPlatform>(&mut self, platform: &mut P, active: bool) {
        if !self.dma.initialized {
            return;
        }

        if active {
            let half = self.half_bytes();
            let total = (half * 2).min(self.dma.buffer.len());
            self.dma.buffer[..total].fill(0);
            let first = half.min(self.dma.buffer.len());
            platform.enqueue(&self.dma.buffer[..first]);
            platform.set_play_state(PlayState::Playing);
            self.play_state = PlayState::Playing;
        } else {
            platform.set_play_state(PlayState::Stopped);
            self.play_state = PlayState::Stopped;
            platform.clear_buffer_queue();
        }
    }

    /// C: `static void SNDDMA_Android_Callback( SLBufferQueueItf bq,
    /// void *context )` (строки 73-86). `context` в C не используется.
    ///
    /// Порядок как в C: lock → enqueue **второй** половины
    /// (`dma.buffer + size`, ещё старые данные той итерации!) →
    /// `memcpy(second, first, size)` → `memset(first, 0, size)` →
    /// `pos += dma.samples` → unlock. Короткий буфер (меньше
    /// `2*size`) — в C UB; здесь: lock/unlock и выход без enqueue.
    pub fn snddma_android_callback<P: OpenSlEsPlatform>(&mut self, platform: &mut P) {
        self.lock_mutex();

        let half = self.half_bytes();
        if self.dma.buffer.len() < half * 2 {
            self.unlock_mutex();
            return;
        }

        // Enqueue ДО memcpy — снимок второй половины как есть.
        let second_snapshot: Vec<u8> = self.dma.buffer[half..half * 2].to_vec();
        platform.enqueue(&second_snapshot);

        let (first, second) = self.dma.buffer.split_at_mut(half);
        second.copy_from_slice(&first[..half]);
        first.fill(0);

        self.pos = self.pos.wrapping_add(self.dma.samples);
        self.unlock_mutex();
    }

    /// C: `static const char *SNDDMA_Android_Init( void )`
    /// (строки 88-199): `NULL` при успехе, иначе точная строка ошибки
    /// шага. Флаги `has_*` выставляются по мере создания объектов —
    /// при ошибке посреди цепочки уже созданное остаётся «живым» для
    /// последующего [`OpenslesSound::snddma_shutdown`], как указатели
    /// в C. Поля `dma.*` при `"malloc"` выставлены, как в C до проверки.
    pub fn snddma_android_init<P: OpenSlEsPlatform>(
        &mut self,
        platform: &mut P,
        samplecount: i32,
    ) -> Result<(), &'static str> {
        platform.dlopen_lib()?;
        platform.resolve_sl_create_engine()?;
        platform.resolve_iid_engine()?;
        platform.resolve_iid_play()?;
        platform.resolve_iid_bufferqueue()?;

        platform.sl_create_engine()?;
        self.has_engine = true;
        platform.engine_realize()?;
        platform.engine_get_interface_engine()?;

        platform.create_output_mix()?;
        self.has_output_mix = true;
        platform.output_mix_realize()?;

        let freq = SOUND_DMA_SPEED;
        let source = pcm_source_config(freq);
        let sink = output_mix_sink();

        platform.create_audio_player(&source, &sink)?;
        self.has_player = true;
        platform.player_realize()?;
        platform.player_get_interface_bufferqueue()?;
        platform.player_get_interface_play()?;
        platform.register_callback()?;

        // Поля — в порядке C (до проверки malloc): channels, samples,
        // speed, size, samplepos, sampleframes, width.
        let effective = effective_samplecount(samplecount);
        self.dma.format.channels = source.num_channels;
        self.dma.samples = effective.wrapping_mul(source.num_channels as i32);
        self.dma.format.speed = freq;
        self.size = self
            .dma
            .samples
            .wrapping_mul((source.bits_per_sample >> 3) as i32);
        self.dma.samplepos = 0;
        self.dma.sampleframes = self.dma.samples / source.num_channels as i32;
        self.dma.format.width = (source.bits_per_sample >> 3) as u32;

        match buffer_layout(samplecount) {
            Some(layout) => {
                self.dma.buffer = vec![0u8; layout.total_bytes];
            }
            None => {
                // C: Z_Malloc=size*2 вернул NULL → dma.buffer = NULL.
                self.dma.buffer = Vec::new();
                return Err(ERR_MALLOC);
            }
        }

        self.pos = 0;
        self.dma.initialized = true;

        self.s_activate(platform, true);
        Ok(())
    }

    /// C: `qboolean SNDDMA_Init( void *hwnd )` (строки 201-218).
    /// `hwnd` не используется. При ошибке init — `MsgDev(D_ERROR,
    /// "SNDDMA_Init: %s failed.\n")`, `SNDDMA_Shutdown()` и `false`;
    /// при успехе — заметка и `true`. `samplecount` — значение
    /// `s_samplecount->integer` у интегратора (C берёт конвар сама).
    pub fn snddma_init<P: OpenSlEsPlatform, H: EngineHooks>(
        &mut self,
        platform: &mut P,
        hooks: &H,
        _hwnd: *mut c_void,
        samplecount: i32,
    ) -> bool {
        hooks.msg_dev(D_NOTE, MSG_INITIALIZING);

        match self.snddma_android_init(platform, samplecount) {
            Ok(()) => {
                hooks.msg_dev(D_NOTE, MSG_INITIALIZED);
                true
            }
            Err(init_error) => {
                hooks.msg_dev(
                    D_ERROR,
                    &MSG_INIT_FAILED_FMT.replace("%s", init_error),
                );
                self.snddma_shutdown(platform, hooks);
                false
            }
        }
    }

    /// C: `int SNDDMA_GetDMAPos( void ) { return snddma_android_pos; }`
    /// (строка 222) — именно глобальный `pos` колбэков, не
    /// `dma.samplepos` (в отличие от null-бэкенда!).
    pub fn snddma_get_dmapos(&self) -> i32 {
        self.pos
    }

    /// C: `int SNDDMA_GetSoundtime( void )` (строки 275-303) — как в
    /// студийном оригинале: `fullsamples = dma.samples / 2`; wrap
    /// (`samplepos < oldsamplepos`) → `buffers++`, а если
    /// `paintedtime > 0x40000000` — `buffers = 0`,
    /// `paintedtime = fullsamples`, `S_StopAllSounds()`; возврат
    /// `buffers * fullsamples + samplepos / 2`. Арифметика wrapping
    /// (в C переполнение `int` — UB; здесь определено).
    pub fn snddma_get_soundtime<H: EngineHooks>(&mut self, hooks: &H) -> i32 {
        let fullsamples = self.dma.samples / 2;

        // it is possible to miscount buffers
        // if it has wrapped twice between
        // calls to S_Update.  Oh well.
        let samplepos = self.snddma_get_dmapos();

        if samplepos < self.oldsamplepos {
            self.buffers = self.buffers.wrapping_add(1); // buffer wrapped

            if self.paintedtime > 0x4000_0000 {
                // time to chop things off to avoid 32 bit limits
                self.buffers = 0;
                self.paintedtime = fullsamples;
                hooks.stop_all_sounds();
            }
        }

        self.oldsamplepos = samplepos;

        self.buffers
            .wrapping_mul(fullsamples)
            .wrapping_add(samplepos / 2)
    }

    /// C: `void SNDDMA_BeginPainting( void )` — `pthread_mutex_lock`.
    pub fn snddma_begin_painting(&mut self) {
        self.lock_mutex();
    }

    /// C: `void SNDDMA_Submit( void )` — `pthread_mutex_unlock`
    /// (безусловно: даже если не лочилось — в C это UB, здесь просто
    /// снимает флаг).
    pub fn snddma_submit(&mut self) {
        self.unlock_mutex();
    }

    /// C: `void SNDDMA_Shutdown( void )` (строки 225-255): destroy в
    /// порядке player → outputMix → engine (только ненулевые), затем
    /// `Z_Free(dma.buffer)` если есть. `dma.initialized` здесь **не**
    /// сбрасывается — как в C (в отличие от null-бэкенда).
    pub fn snddma_shutdown<P: OpenSlEsPlatform, H: EngineHooks>(
        &mut self,
        platform: &mut P,
        hooks: &H,
    ) {
        hooks.msg_dev(D_NOTE, MSG_CLOSING);

        if self.has_player {
            platform.destroy_player();
            self.has_player = false;
        }
        if self.has_output_mix {
            platform.destroy_output_mix();
            self.has_output_mix = false;
        }
        if self.has_engine {
            platform.destroy_engine();
            self.has_engine = false;
        }

        if self.dma.has_buffer() {
            self.dma.buffer.clear();
        }

        hooks.msg_dev(D_NOTE, MSG_SHUT_DOWN);
    }

    /// C: `void S_PrintDeviceName( void )` — `Msg( "Audio: OpenSL\n" );`
    pub fn s_print_device_name<H: EngineHooks>(&self, hooks: &H) {
        hooks.msg(MSG_DEVICE_NAME);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct FakeHooks {
        msgs: RefCell<Vec<String>>,
        dev: RefCell<Vec<(i32, String)>>,
        stops: RefCell<i32>,
    }

    impl EngineHooks for FakeHooks {
        fn msg(&self, text: &str) {
            self.msgs.borrow_mut().push(text.to_owned());
        }
        fn msg_dev(&self, level: i32, text: &str) {
            self.dev.borrow_mut().push((level, text.to_owned()));
        }
        fn stop_all_sounds(&self) {
            *self.stops.borrow_mut() += 1;
        }
    }

    #[derive(Default)]
    struct FakePlatform {
        calls: Vec<String>,
        enqueued: Vec<Vec<u8>>,
        play_states: Vec<PlayState>,
        source: Option<PcmSourceConfig>,
        sink: Option<DataSinkConfig>,
        fail_at: Option<&'static str>,
    }

    impl FakePlatform {
        fn new(fail_at: Option<&'static str>) -> Self {
            FakePlatform {
                fail_at,
                ..Default::default()
            }
        }
        fn step(&mut self, name: &'static str, err: &'static str) -> Result<(), &'static str> {
            self.calls.push(name.to_owned());
            if self.fail_at == Some(name) {
                Err(err)
            } else {
                Ok(())
            }
        }
    }

    impl OpenSlEsPlatform for FakePlatform {
        fn dlopen_lib(&mut self) -> Result<(), &'static str> {
            self.step("dlopen_lib", ERR_DLOPEN)
        }
        fn resolve_sl_create_engine(&mut self) -> Result<(), &'static str> {
            self.step("resolve_sl_create_engine", ERR_RESOLVE_CREATE_ENGINE)
        }
        fn resolve_iid_engine(&mut self) -> Result<(), &'static str> {
            self.step("resolve_iid_engine", ERR_RESOLVE_IID_ENGINE)
        }
        fn resolve_iid_play(&mut self) -> Result<(), &'static str> {
            self.step("resolve_iid_play", ERR_RESOLVE_IID_PLAY)
        }
        fn resolve_iid_bufferqueue(&mut self) -> Result<(), &'static str> {
            self.step("resolve_iid_bufferqueue", ERR_RESOLVE_IID_BUFFERQUEUE)
        }
        fn sl_create_engine(&mut self) -> Result<(), &'static str> {
            self.step("sl_create_engine", ERR_SL_CREATE_ENGINE)
        }
        fn engine_realize(&mut self) -> Result<(), &'static str> {
            self.step("engine_realize", ERR_ENGINE_REALIZE)
        }
        fn engine_get_interface_engine(&mut self) -> Result<(), &'static str> {
            self.step("engine_get_interface_engine", ERR_ENGINE_GET_INTERFACE_ENGINE)
        }
        fn create_output_mix(&mut self) -> Result<(), &'static str> {
            self.step("create_output_mix", ERR_CREATE_OUTPUT_MIX)
        }
        fn output_mix_realize(&mut self) -> Result<(), &'static str> {
            self.step("output_mix_realize", ERR_OUTPUT_MIX_REALIZE)
        }
        fn create_audio_player(
            &mut self,
            source: &PcmSourceConfig,
            sink: &DataSinkConfig,
        ) -> Result<(), &'static str> {
            self.source = Some(*source);
            self.sink = Some(*sink);
            self.step("create_audio_player", ERR_CREATE_AUDIO_PLAYER)
        }
        fn player_realize(&mut self) -> Result<(), &'static str> {
            self.step("player_realize", ERR_PLAYER_REALIZE)
        }
        fn player_get_interface_bufferqueue(&mut self) -> Result<(), &'static str> {
            self.step("player_get_interface_bufferqueue", ERR_PLAYER_GET_INTERFACE_BUFFERQUEUE)
        }
        fn player_get_interface_play(&mut self) -> Result<(), &'static str> {
            self.step("player_get_interface_play", ERR_PLAYER_GET_INTERFACE_PLAY)
        }
        fn register_callback(&mut self) -> Result<(), &'static str> {
            self.step("register_callback", ERR_REGISTER_CALLBACK)
        }
        fn enqueue(&mut self, data: &[u8]) {
            self.calls.push("enqueue".to_owned());
            self.enqueued.push(data.to_vec());
        }
        fn set_play_state(&mut self, state: PlayState) {
            self.calls.push("set_play_state".to_owned());
            self.play_states.push(state);
        }
        fn clear_buffer_queue(&mut self) {
            self.calls.push("clear_buffer_queue".to_owned());
        }
        fn destroy_player(&mut self) {
            self.calls.push("destroy_player".to_owned());
        }
        fn destroy_output_mix(&mut self) {
            self.calls.push("destroy_output_mix".to_owned());
        }
        fn destroy_engine(&mut self) {
            self.calls.push("destroy_engine".to_owned());
        }
    }

    fn small_state() -> OpenslesSound {
        // half=4, samples=8 — удобный масштаб для колбэка/активации.
        let mut st = OpenslesSound::default();
        st.dma.initialized = true;
        st.dma.samples = 8;
        st.size = 4;
        st.dma.buffer = vec![0x11, 0x11, 0x11, 0x11, 0x22, 0x22, 0x22, 0x22];
        st
    }

    #[test]
    fn consts_and_strings_match_c() {
        assert_eq!(SOUND_DMA_SPEED, 44100);
        assert_eq!(SOUND_44k, 44100);
        assert_eq!(DEFAULT_SAMPLECOUNT, 4096);
        assert_eq!(D_ERROR, 3);
        assert_eq!(D_NOTE, 5);
        assert_eq!(SL_RESULT_SUCCESS, 0);
        assert_eq!(ERR_DLOPEN, "dlopen for libOpenSLES.so");
        assert_eq!(ERR_RESOLVE_IID_PLAY, "resolve SL_IID_PLAY");
        assert_eq!(ERR_ENGINE_GET_INTERFACE_ENGINE, "engine->GetInterface(ENGINE)");
        assert_eq!(
            ERR_PLAYER_GET_INTERFACE_BUFFERQUEUE,
            "player->GetInterface(BUFFERQUEUE)"
        );
        assert_eq!(ERR_REGISTER_CALLBACK, "bufferQueue->RegisterCallback");
        assert_eq!(ERR_MALLOC, "malloc");
        assert_eq!(MSG_DEVICE_NAME, "Audio: OpenSL\n");
        assert_eq!(MSG_INIT_FAILED_FMT, "SNDDMA_Init: %s failed.\n");
        assert_eq!(OPENSL_LIBRARY_NAME, "libOpenSLES.so");
    }

    #[test]
    fn pcm_source_config_matches_c() {
        let cfg = pcm_source_config(SOUND_DMA_SPEED);
        assert_eq!(cfg.locator_type, SL_DATALOCATOR_BUFFERQUEUE);
        assert_eq!(cfg.num_buffers, 2);
        assert_eq!(cfg.format_type, SL_DATAFORMAT_PCM);
        assert_eq!(cfg.num_channels, 2);
        assert_eq!(cfg.samples_per_sec, 44_100_000);
        assert_eq!(cfg.bits_per_sample, 16);
        assert_eq!(cfg.container_size, 16);
        assert_eq!(cfg.channel_mask, SL_SPEAKER_FRONT_LEFT | SL_SPEAKER_FRONT_RIGHT);
        assert_eq!(cfg.endianness, SL_BYTEORDER_LITTLEENDIAN);

        let sink = output_mix_sink();
        assert_eq!(sink.locator_type, SL_DATALOCATOR_OUTPUTMIX);
        assert!(sink.from_output_mix);
        assert!(!sink.has_format);
    }

    #[test]
    fn buffer_layout_default_and_explicit() {
        // 0 -> 4096 (фолбэк C), стерео: samples=8192, half=16384,
        // total=32768, sampleframes=4096.
        let l = buffer_layout(0).unwrap();
        assert_eq!(
            l,
            BufferLayout {
                samplecount: 4096,
                dma_samples: 8192,
                half_bytes: 16384,
                total_bytes: 32768,
                sampleframes: 4096,
            }
        );
        let l = buffer_layout(1024).unwrap();
        assert_eq!((l.dma_samples, l.half_bytes, l.total_bytes, l.sampleframes), (2048, 4096, 8192, 1024));
    }

    #[test]
    fn buffer_layout_rejects_bad_sizes() {
        assert!(buffer_layout(-1).is_none());
        assert!(buffer_layout(i32::MIN).is_none());
        assert!(buffer_layout(i32::MAX).is_none()); // checked_mul(2)
        assert_eq!(effective_samplecount(0), 4096);
        assert_eq!(effective_samplecount(7), 7);
        assert_eq!(effective_samplecount(-3), -3);
    }

    #[derive(Default)]
    struct MinimalPlatform;

    impl OpenSlEsPlatform for MinimalPlatform {}

    #[test]
    fn trait_defaults_are_inert_not_panicking() {
        // Пустой impl живёт только на дефолтах трейта (REALIZATION):
        // Result-методы — точная Err шага, void-методы — no-op.
        let mut p = MinimalPlatform;
        assert_eq!(p.dlopen_lib(), Err(ERR_DLOPEN));
        assert_eq!(p.resolve_sl_create_engine(), Err(ERR_RESOLVE_CREATE_ENGINE));
        assert_eq!(p.resolve_iid_engine(), Err(ERR_RESOLVE_IID_ENGINE));
        assert_eq!(p.resolve_iid_play(), Err(ERR_RESOLVE_IID_PLAY));
        assert_eq!(p.resolve_iid_bufferqueue(), Err(ERR_RESOLVE_IID_BUFFERQUEUE));
        assert_eq!(p.sl_create_engine(), Err(ERR_SL_CREATE_ENGINE));
        assert_eq!(p.engine_realize(), Err(ERR_ENGINE_REALIZE));
        assert_eq!(p.engine_get_interface_engine(), Err(ERR_ENGINE_GET_INTERFACE_ENGINE));
        assert_eq!(p.create_output_mix(), Err(ERR_CREATE_OUTPUT_MIX));
        assert_eq!(p.output_mix_realize(), Err(ERR_OUTPUT_MIX_REALIZE));
        assert_eq!(
            p.create_audio_player(&pcm_source_config(44100), &output_mix_sink()),
            Err(ERR_CREATE_AUDIO_PLAYER)
        );
        assert_eq!(p.player_realize(), Err(ERR_PLAYER_REALIZE));
        assert_eq!(p.player_get_interface_bufferqueue(), Err(ERR_PLAYER_GET_INTERFACE_BUFFERQUEUE));
        assert_eq!(p.player_get_interface_play(), Err(ERR_PLAYER_GET_INTERFACE_PLAY));
        assert_eq!(p.register_callback(), Err(ERR_REGISTER_CALLBACK));
        // void-методы не паникуют и ничего не делают.
        p.enqueue(&[1, 2, 3]);
        p.set_play_state(PlayState::Playing);
        p.set_play_state(PlayState::Stopped);
        p.clear_buffer_queue();
        p.destroy_player();
        p.destroy_output_mix();
        p.destroy_engine();
        // OpenSlEsStub — тот же пустой impl на дефолтах.
        let mut stub = OpenSlEsStub;
        assert_eq!(stub.dlopen_lib(), Err(ERR_DLOPEN));
        stub.enqueue(b"x");
        stub.destroy_engine();
    }

    #[test]
    fn concrete_desktop_result_methods_return_exact_errors() {
        // На десктопе libOpenSLES недоступна: каждый Result-шаг
        // возвращает свою C-ошибку (init упадёт на первом же).
        let mut p = OpenSlEsNativePlatform::new();
        assert_eq!(p.dlopen_lib(), Err(ERR_DLOPEN));
        assert!(!p.loaded);
        assert_eq!(p.resolve_sl_create_engine(), Err(ERR_RESOLVE_CREATE_ENGINE));
        assert_eq!(p.resolve_iid_engine(), Err(ERR_RESOLVE_IID_ENGINE));
        assert_eq!(p.resolve_iid_play(), Err(ERR_RESOLVE_IID_PLAY));
        assert_eq!(p.resolve_iid_bufferqueue(), Err(ERR_RESOLVE_IID_BUFFERQUEUE));
        assert_eq!(p.sl_create_engine(), Err(ERR_SL_CREATE_ENGINE));
        assert_eq!(p.engine_realize(), Err(ERR_ENGINE_REALIZE));
        assert_eq!(p.engine_get_interface_engine(), Err(ERR_ENGINE_GET_INTERFACE_ENGINE));
        assert_eq!(p.create_output_mix(), Err(ERR_CREATE_OUTPUT_MIX));
        assert_eq!(p.output_mix_realize(), Err(ERR_OUTPUT_MIX_REALIZE));
        let source = pcm_source_config(SOUND_DMA_SPEED);
        let sink = output_mix_sink();
        assert_eq!(p.create_audio_player(&source, &sink), Err(ERR_CREATE_AUDIO_PLAYER));
        // source/sink при этом запомнены — наблюдаемый эффект десктопа.
        assert_eq!(p.last_source, Some(source));
        assert_eq!(p.last_sink, Some(sink));
        assert_eq!(p.player_realize(), Err(ERR_PLAYER_REALIZE));
        assert_eq!(p.player_get_interface_bufferqueue(), Err(ERR_PLAYER_GET_INTERFACE_BUFFERQUEUE));
        assert_eq!(p.player_get_interface_play(), Err(ERR_PLAYER_GET_INTERFACE_PLAY));
        assert_eq!(p.register_callback(), Err(ERR_REGISTER_CALLBACK));
        assert!(!p.callback_registered);
    }

    #[test]
    fn concrete_desktop_init_fails_gracefully_without_panic() {
        // Сквозной путь: snddma_init на конкретной платформе падает
        // на dlopen, логирует C-строку и возвращает false.
        let hooks = FakeHooks::default();
        let mut plat = RealOpenSlEsPlatform::default();
        let mut st = OpenslesSound::default();

        assert!(!st.snddma_init(&mut plat, &hooks, std::ptr::null_mut(), 4096));
        assert!(!plat.loaded);
        assert!(plat.enqueued.is_empty());
        assert!(!plat.destroyed_player && !plat.destroyed_output_mix && !plat.destroyed_engine);
        assert!(!st.has_engine && !st.has_output_mix && !st.has_player);
        assert!(!st.dma.initialized);
        assert_eq!(
            hooks.dev.borrow().as_slice(),
            [
                (D_NOTE, MSG_INITIALIZING.to_owned()),
                (D_ERROR, "SNDDMA_Init: dlopen for libOpenSLES.so failed.\n".to_owned()),
                (D_NOTE, MSG_CLOSING.to_owned()),
                (D_NOTE, MSG_SHUT_DOWN.to_owned()),
            ]
        );
    }

    #[test]
    fn concrete_desktop_void_methods_record_state() {
        let mut p = OpenSlEsNativePlatform::default();
        p.enqueue(&[0xAA, 0xBB]);
        p.enqueue(&[]);
        assert_eq!(p.enqueued, vec![vec![0xAA, 0xBB], Vec::new()]);
        p.set_play_state(PlayState::Playing);
        assert_eq!(p.play_state, Some(PlayState::Playing));
        p.set_play_state(PlayState::Stopped);
        assert_eq!(p.play_state, Some(PlayState::Stopped));
        p.clear_buffer_queue();
        p.clear_buffer_queue();
        assert_eq!(p.clear_calls, 2);
        p.destroy_player();
        p.destroy_output_mix();
        p.destroy_engine();
        assert!(p.destroyed_player && p.destroyed_output_mix && p.destroyed_engine);
        // повторные destroy идемпотентны (null-гарды, как shutdown в C).
        p.destroy_player();
        p.destroy_engine();
    }

    #[test]
    fn concrete_trampoline_drives_linked_sound_callback() {
        // Симуляция железного колбэка: трамплин с контекстом-платформой
        // гоняет логику OpenslesSound::snddma_android_callback.
        let mut plat = OpenSlEsNativePlatform::default();
        let mut st = small_state();
        st.pos = 100;
        plat.link_callback_sound(&mut st);

        let ctx = &mut plat as *mut OpenSlEsNativePlatform as *mut c_void;
        // SAFETY: ctx — живой plat, st привязан link_callback_sound.
        unsafe {
            OpenSlEsNativePlatform::buffer_queue_trampoline(std::ptr::null(), ctx);
        }

        assert_eq!(plat.callback_calls, 1);
        assert_eq!(plat.enqueued.as_slice(), [vec![0x22u8; 4]]);
        assert_eq!(st.dma.buffer, vec![0, 0, 0, 0, 0x11, 0x11, 0x11, 0x11]);
        assert_eq!(st.pos, 108);
        assert!(!plat.in_callback);

        plat.unlink_callback_sound();
        // Без линковки трамплин только считает вызовы.
        // SAFETY: ctx как выше, plat жив.
        unsafe {
            OpenSlEsNativePlatform::buffer_queue_trampoline(std::ptr::null(), ctx);
        }
        assert_eq!(plat.callback_calls, 2);
        assert_eq!(plat.enqueued.len(), 1);
        // null-контекст — тихий выход.
        // SAFETY: null-контекст обработан гардом.
        unsafe {
            OpenSlEsNativePlatform::buffer_queue_trampoline(std::ptr::null(), std::ptr::null_mut());
        }
        assert_eq!(plat.callback_calls, 2);
    }

    #[test]
    fn opensles_consts_match_ndkr25c_header() {
        // Сверено с SLES/OpenSLES.h из NDK r25c (REALIZATION).
        assert_eq!(SL_DATALOCATOR_BUFFERQUEUE, 6);
        assert_eq!(SL_DATALOCATOR_OUTPUTMIX, 4);
        assert_eq!(SL_DATAFORMAT_PCM, 2);
        assert_eq!(SL_BYTEORDER_LITTLEENDIAN, 2);
        assert_eq!(SL_SPEAKER_FRONT_LEFT, 1);
        assert_eq!(SL_SPEAKER_FRONT_RIGHT, 2);
        assert_eq!(SL_PLAYSTATE_STOPPED, 1);
        assert_eq!(SL_PLAYSTATE_PLAYING, 3);
        assert_eq!(SL_BOOLEAN_FALSE, 0);
        assert_eq!(SL_BOOLEAN_TRUE, 1);
        // и конфиги источника/приёмника несут те же значения.
        let cfg = pcm_source_config(SOUND_DMA_SPEED);
        assert_eq!(cfg.locator_type, 6);
        assert_eq!(cfg.format_type, 2);
        assert_eq!(cfg.endianness, 2);
        assert_eq!(output_mix_sink().locator_type, 4);
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn ffi_layout_matches_opensles_h() {
        use std::mem::size_of;
        assert_eq!(size_of::<SlInterfaceId>(), 16);
        assert_eq!(size_of::<SlDataLocatorBufferQueue>(), 8);
        assert_eq!(size_of::<SlDataFormatPcm>(), 28); // 7 x u32
        assert_eq!(size_of::<SlDataLocatorOutputMix>(), 16); // u32 + pad + ptr
        assert_eq!(size_of::<SlDataSource>(), 16);
        assert_eq!(size_of::<SlDataSink>(), 16);
    }

    #[test]
    fn init_success_full_sequence_and_dma_fields() {
        let hooks = FakeHooks::default();
        let mut plat = FakePlatform::default();
        let mut st = OpenslesSound::default();

        assert!(st.snddma_init(&mut plat, &hooks, std::ptr::null_mut(), 0));

        assert_eq!(
            plat.calls.as_slice(),
            [
                "dlopen_lib",
                "resolve_sl_create_engine",
                "resolve_iid_engine",
                "resolve_iid_play",
                "resolve_iid_bufferqueue",
                "sl_create_engine",
                "engine_realize",
                "engine_get_interface_engine",
                "create_output_mix",
                "output_mix_realize",
                "create_audio_player",
                "player_realize",
                "player_get_interface_bufferqueue",
                "player_get_interface_play",
                "register_callback",
                // S_Activate(true) в конце init:
                "enqueue",
                "set_play_state",
            ]
        );
        assert_eq!(plat.source, Some(pcm_source_config(SOUND_DMA_SPEED)));
        assert_eq!(plat.sink, Some(output_mix_sink()));

        assert!(st.has_engine && st.has_output_mix && st.has_player);
        assert!(st.dma.initialized);
        assert_eq!(st.dma.buffer.len(), 32768);
        assert!(st.dma.buffer.iter().all(|&b| b == 0));
        assert_eq!(st.dma.samples, 8192);
        assert_eq!(st.dma.samplepos, 0);
        assert_eq!(st.dma.sampleframes, 4096);
        assert_eq!(
            st.dma.format,
            snd_format_t { speed: 44100, width: 2, channels: 2 }
        );
        assert_eq!(st.size, 16384);
        assert_eq!(st.pos, 0);
        assert_eq!(st.play_state, PlayState::Playing);
        assert_eq!(plat.play_states.as_slice(), [PlayState::Playing]);
        // активация enqueued первую половину (16384 нулей).
        assert_eq!(plat.enqueued.len(), 1);
        assert_eq!(plat.enqueued[0].len(), 16384);
        assert!(plat.enqueued[0].iter().all(|&b| b == 0));

        assert_eq!(
            hooks.dev.borrow().as_slice(),
            [
                (D_NOTE, MSG_INITIALIZING.to_owned()),
                (D_NOTE, MSG_INITIALIZED.to_owned()),
            ]
        );
    }

    #[test]
    fn init_failure_at_dlopen_logs_error_no_objects() {
        let hooks = FakeHooks::default();
        let mut plat = FakePlatform::new(Some("dlopen_lib"));
        let mut st = OpenslesSound::default();

        assert!(!st.snddma_init(&mut plat, &hooks, std::ptr::null_mut(), 4096));
        // shutdown после ошибки ничего не разрушает (объектов нет).
        assert_eq!(plat.calls.as_slice(), ["dlopen_lib"]);
        assert!(!st.has_engine && !st.has_output_mix && !st.has_player);
        assert!(!st.dma.initialized);
        assert!(st.dma.buffer.is_empty());
        assert_eq!(
            hooks.dev.borrow().as_slice(),
            [
                (D_NOTE, MSG_INITIALIZING.to_owned()),
                (D_ERROR, "SNDDMA_Init: dlopen for libOpenSLES.so failed.\n".to_owned()),
                (D_NOTE, MSG_CLOSING.to_owned()),
                (D_NOTE, MSG_SHUT_DOWN.to_owned()),
            ]
        );
    }

    #[test]
    fn init_failure_midway_destroys_created_objects_in_order() {
        let hooks = FakeHooks::default();
        // падаем на register_callback: player/mix/engine уже созданы.
        let mut plat = FakePlatform::new(Some("register_callback"));
        let mut st = OpenslesSound::default();

        assert!(!st.snddma_init(&mut plat, &hooks, std::ptr::null_mut(), 4096));
        assert_eq!(
            &plat.calls[plat.calls.len() - 3..],
            ["destroy_player", "destroy_output_mix", "destroy_engine"]
        );
        assert!(!st.has_engine && !st.has_output_mix && !st.has_player);
        assert!(
            hooks
                .dev
                .borrow()
                .iter()
                .any(|(lvl, txt)| *lvl == D_ERROR
                    && txt == "SNDDMA_Init: bufferQueue->RegisterCallback failed.\n")
        );
    }

    #[test]
    fn init_failure_at_create_player_destroys_engine_and_mix_only() {
        let hooks = FakeHooks::default();
        let mut plat = FakePlatform::new(Some("create_audio_player"));
        let mut st = OpenslesSound::default();

        assert!(!st.snddma_init(&mut plat, &hooks, std::ptr::null_mut(), 4096));
        assert_eq!(
            &plat.calls[plat.calls.len() - 2..],
            ["destroy_output_mix", "destroy_engine"]
        );
        assert!(!plat.calls.iter().any(|c| c == "destroy_player"));
    }

    #[test]
    fn init_malloc_failure_sets_dma_fields_like_c() {
        let hooks = FakeHooks::default();
        let mut plat = FakePlatform::default();
        let mut st = OpenslesSound::default();

        // samplecount=-1: в C samples=-2, size=-4, Z_Malloc(NULL) -> "malloc".
        assert!(!st.snddma_init(&mut plat, &hooks, std::ptr::null_mut(), -1));
        assert_eq!(st.dma.format.channels, 2);
        assert_eq!(st.dma.samples, -2);
        assert_eq!(st.dma.format.speed, 44100);
        assert_eq!(st.size, -4);
        assert_eq!(st.dma.samplepos, 0);
        assert_eq!(st.dma.sampleframes, -1);
        assert_eq!(st.dma.format.width, 2);
        assert!(st.dma.buffer.is_empty());
        assert!(!st.dma.initialized);
        // объекты созданы -> shutdown разрушил все три.
        assert_eq!(
            &plat.calls[plat.calls.len() - 3..],
            ["destroy_player", "destroy_output_mix", "destroy_engine"]
        );
        assert!(
            hooks
                .dev
                .borrow()
                .iter()
                .any(|(lvl, txt)| *lvl == D_ERROR && txt == "SNDDMA_Init: malloc failed.\n")
        );
    }

    #[test]
    fn activate_inactive_when_not_initialized_no_platform_calls() {
        let mut plat = FakePlatform::default();
        let mut st = OpenslesSound::default(); // initialized=false
        st.s_activate(&mut plat, true);
        st.s_activate(&mut plat, false);
        assert!(plat.calls.is_empty());
    }

    #[test]
    fn activate_true_zeroes_enqueues_first_then_plays() {
        let mut plat = FakePlatform::default();
        let mut st = small_state();

        st.s_activate(&mut plat, true);

        assert_eq!(plat.calls.as_slice(), ["enqueue", "set_play_state"]);
        assert_eq!(plat.enqueued.as_slice(), [vec![0u8; 4]]);
        assert_eq!(plat.play_states.as_slice(), [PlayState::Playing]);
        assert!(st.dma.buffer.iter().all(|&b| b == 0));
        assert_eq!(st.play_state, PlayState::Playing);
    }

    #[test]
    fn activate_false_stops_then_clears() {
        let mut plat = FakePlatform::default();
        let mut st = small_state();

        st.s_activate(&mut plat, false);

        assert_eq!(plat.calls.as_slice(), ["set_play_state", "clear_buffer_queue"]);
        assert_eq!(plat.play_states.as_slice(), [PlayState::Stopped]);
        assert!(plat.enqueued.is_empty());
        // буфер в ветке false не трогается (memset только в true).
        assert_eq!(st.dma.buffer, vec![0x11, 0x11, 0x11, 0x11, 0x22, 0x22, 0x22, 0x22]);
    }

    #[test]
    fn callback_enqueues_stale_second_then_copies_and_zeroes() {
        let mut plat = FakePlatform::default();
        let mut st = small_state();
        st.pos = 100;

        st.snddma_android_callback(&mut plat);

        // enqueue получил СТАРУЮ вторую половину (0x22) — до memcpy.
        assert_eq!(plat.enqueued.as_slice(), [vec![0x22u8; 4]]);
        // после: вторая = бывшая первая (0x11), первая занулёна.
        assert_eq!(st.dma.buffer, vec![0, 0, 0, 0, 0x11, 0x11, 0x11, 0x11]);
        assert_eq!(st.pos, 100 + 8); // pos += dma.samples
        assert!(!st.mutex_locked);
    }

    #[test]
    fn callback_with_short_buffer_only_unlocks() {
        let mut plat = FakePlatform::default();
        let mut st = small_state();
        st.dma.buffer = vec![1, 2, 3]; // < 2*size=8

        st.snddma_android_callback(&mut plat);

        assert!(plat.enqueued.is_empty());
        assert_eq!(st.dma.buffer, vec![1, 2, 3]);
        assert_eq!(st.pos, 0);
        assert!(!st.mutex_locked);
    }

    #[test]
    fn begin_painting_and_submit_toggle_mutex_flag() {
        let mut st = OpenslesSound::default();
        assert!(!st.mutex_locked);
        st.snddma_begin_painting();
        assert!(st.mutex_locked);
        st.snddma_submit();
        assert!(!st.mutex_locked);
        // submit без lock — просто снимает флаг (в C это UB).
        st.snddma_submit();
        assert!(!st.mutex_locked);
    }

    #[test]
    fn get_dmapos_returns_pos_not_samplepos() {
        let mut st = OpenslesSound::default();
        st.dma.samplepos = 777;
        st.pos = 12345;
        assert_eq!(st.snddma_get_dmapos(), 12345);
    }

    #[test]
    fn get_soundtime_no_wrap_then_wrap() {
        let hooks = FakeHooks::default();
        let mut st = OpenslesSound::default();
        st.dma.samples = 100; // fullsamples = 50

        st.pos = 20;
        // buffers=0, pos(20) >= old(0): 0*50 + 20/2 = 10
        assert_eq!(st.snddma_get_soundtime(&hooks), 10);
        assert_eq!(st.oldsamplepos, 20);

        st.pos = 10;
        // wrap: buffers=1 -> 1*50 + 10/2 = 55
        assert_eq!(st.snddma_get_soundtime(&hooks), 55);
        assert_eq!(st.buffers, 1);
        assert_eq!(*hooks.stops.borrow(), 0);

        st.pos = 30;
        // без wrap: 1*50 + 30/2 = 65
        assert_eq!(st.snddma_get_soundtime(&hooks), 65);
    }

    #[test]
    fn get_soundtime_wrap_over_paintedtime_resets_and_stops() {
        let hooks = FakeHooks::default();
        let mut st = OpenslesSound::default();
        st.dma.samples = 100;
        st.pos = 8;
        st.oldsamplepos = 40; // pos < old -> wrap
        st.buffers = 7;
        st.paintedtime = 0x4000_0001; // > 0x40000000

        assert_eq!(st.snddma_get_soundtime(&hooks), 4);
        assert_eq!(st.buffers, 0);
        assert_eq!(st.paintedtime, 50);
        assert_eq!(*hooks.stops.borrow(), 1);
    }

    #[test]
    fn get_soundtime_paintedtime_at_threshold_does_not_reset() {
        let hooks = FakeHooks::default();
        let mut st = OpenslesSound::default();
        st.dma.samples = 100;
        st.pos = 8;
        st.oldsamplepos = 40;
        st.paintedtime = 0x4000_0000; // ровно порог: условие C — строго >

        assert_eq!(st.snddma_get_soundtime(&hooks), 54);
        assert_eq!(st.paintedtime, 0x4000_0000);
        assert_eq!(*hooks.stops.borrow(), 0);
    }

    #[test]
    fn shutdown_destroys_in_order_clears_buffer_keeps_initialized() {
        let hooks = FakeHooks::default();
        let mut plat = FakePlatform::default();
        let mut st = small_state();
        st.has_engine = true;
        st.has_output_mix = true;
        st.has_player = true;

        st.snddma_shutdown(&mut plat, &hooks);

        assert_eq!(
            plat.calls.as_slice(),
            ["destroy_player", "destroy_output_mix", "destroy_engine"]
        );
        assert!(!st.has_player && !st.has_output_mix && !st.has_engine);
        assert!(st.dma.buffer.is_empty());
        // Квирк C: shutdown в snd_opensles.c initialized НЕ трогает.
        assert!(st.dma.initialized);
        assert_eq!(
            hooks.dev.borrow().as_slice(),
            [
                (D_NOTE, MSG_CLOSING.to_owned()),
                (D_NOTE, MSG_SHUT_DOWN.to_owned()),
            ]
        );
    }

    #[test]
    fn shutdown_without_objects_only_logs() {
        let hooks = FakeHooks::default();
        let mut plat = FakePlatform::default();
        let mut st = OpenslesSound::default();

        st.snddma_shutdown(&mut plat, &hooks);

        assert!(plat.calls.is_empty());
        assert_eq!(hooks.dev.borrow().len(), 2);
    }

    #[test]
    fn print_device_name_exact_text() {
        let hooks = FakeHooks::default();
        let st = OpenslesSound::default();
        st.s_print_device_name(&hooks);
        assert_eq!(hooks.msgs.borrow().as_slice(), ["Audio: OpenSL\n"]);

        // дефолтные хуки () — no-op, без паник.
        st.s_print_device_name(&());
        let _ = st.clone();
    }
}
