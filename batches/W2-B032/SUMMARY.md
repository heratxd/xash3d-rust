# W2-B032 — порт `xash3d/engine/client/sound.h` (350 строк)

Standalone-крейт `w2_b032`, edition 2021, ноль зависимостей. `cargo test` зелёный: 7 unit + 1 integration, 0 failed (doc-tests 0).

## API

Все struct'ы `#[repr(C)]`, порядок и типы полей как в C, указатели nullable (`null_mut()` через `Default`).

Структуры из sound.h (11 типов):

- `portable_samplepair_t { left: i32, right: i32 }` — 8 Б.
- `paintbuffer_t { factive: qboolean @0, pbuf: *mut portable_samplepair_t @8, ifilter: i32 @16, fltmem: [[portable_samplepair_t; CPAINTFILTERMEM]; CPAINTFILTERS] @20 }` — 120 Б, align 8.
- `sfx_s` / алиас `sfx_t { name: string @0, cache: *mut wavdata_t @256, touchFrame: i32 @264, hashValue: uint @268, hashNext: *mut sfx_s @272 }` — 280 Б.
- `soundfade_t` — 6×`f32` (`initial_percent, percent, starttime, fadeouttime, holdtime, fadeintime`), 24 Б.
- `musicfade_t { percent: f32 }` — 4 Б.
- `snd_format_s` / алиас `snd_format_t { speed, width, channels: uint }` — 12 Б.
- `dma_t { samples, samplepos, sampleframes: i32, buffer: *mut byte @16, initialized: qboolean @24, format: snd_format_t @28 }` — 40 Б.
- `mixer_t { sample: f64 @0, forcedEndSample: f64 @8, pData: *mut wavdata_t @16, finished: qboolean @24 }` — 32 Б.
- `channel_s` / алиас `channel_t` — порядок полей дословно как в C: `name: [c_char; 16] @0, sfx @16, leftvol @24, rightvol @28, entnum @32, entchannel @36, origin: vec3_t @40, dist_mult @52, master_vol @56, isSentence @60, basePitch @64, pitch @68, use_loop @72, staticsound @76, localsound @80, pMixer: mixer_t @88, bfirstpass @120, ob_gain @124, ob_gain_target @128, ob_gain_inc @132, bTraced @136, radius @140, wordIndex @144, currentWord: *mut mixer_t @152, words: [voxword_t; CVOXWORDMAX] @160` — 2720 Б, align 8 (хвост `words[64]×40`).
- `listener_t` — 5×`vec3_t` (`origin, velocity, forward, right, up` @0..60), `entnum @60, waterlevel @64, frametime @68, active..stream_paused: qboolean @72..92` — 96 Б.
- `bg_track_t { current: string @0, loopName: string @256, stream: *mut stream_t @512, source: i32 @520 }` — 528 Б.

Константы из sound.h (30): `SND_LOCALSOUND=1<<9`, `SND_STOP_LOOPING=1<<10`, `SOUND_11k/16k/22k/32k/44k=11025/16000/22050/32000/44100`, `SOUND_DMA_SPEED=SOUND_44k`, `SND_TRACE_UPDATE_MAX=2`, `SND_RADIUS_MAX=240.0`, `SND_RADIUS_MIN=24.0`, `SND_OBSCURED_LOSS_DB=-2.70`, `SND_GAIN_COMP_EXP_MAX=2.5`, `SND_GAIN_FADE_TIME=0.25`, `SND_GAIN_COMP_EXP_MIN=0.8`, `SND_GAIN_COMP_THRESH=0.5`, `SND_DB_MAX=140.0`, `SND_DB_MED=90.0`, `SND_DB_MIN=60.0`, `SND_GAIN_PLAYER_WEAPON_DB=2.0`, `FIX_BITS=28`, `FIX_SCALE=1<<28`, `FIX_MASK=FIX_SCALE-1`, `PAINTBUFFER_SIZE=1024`, `CPAINTBUFFERS=3`, `CPAINTFILTERMEM=3`, `CPAINTFILTERS=4`, `MAX_DYNAMIC_CHANNELS=28+NUM_AMBIENTS=32`, `MAX_CHANNELS=128+MAX_DYNAMIC_CHANNELS=160`, `MAX_RAW_SAMPLES=8192`.

Function-like макросы (11, как функции): `FIX_FLOAT/FIX/FIX_INTPART/FIX_FRACTION/FIX_FRACPART` (`const fn`), `CLIP` (const fn, i32, порог ±32760), `AVG/AVG4` (const fn, `wrapping_add`), `SWAP<T>(&mut,&mut)` (общий `mem::swap`; C был макрос-стейтмент с временным типом), `SNDLVL_TO_DIST_MULT(sndlvl, refdb, refdist)` и `DIST_MULT_TO_SNDLVL(dist_mult, refdb, refdist)` — значения глобалок `s_refdb`/`s_refdist` (в заголовке не объявлены) переданы параметрами. Макрос `PAINTBUFFER` — это extern `g_curpaintbuffer` ниже.

Интерфейс (`extern "C"`, только декларации, реализаций нет): 61 функция — DMA (`SNDDMA_Init/GetSoundtime/Shutdown/BeginPainting/Submit`), `S_InitScaletable/S_LoadSound/S_GetMasterVolume/S_GetMusicVolume/S_PrintDeviceName/S_Activate`, `S_FreeChannel`, микшер (`S_MixDataToDevice`, `MIX_ClearAllPaintBuffers/InitAllPaintbuffers/FreeAllPaintbuffers/PaintChannels`), загрузка (`S_TestSoundChar/S_SkipSoundChar/S_FindName/S_RegisterSound/S_FreeSound`), DSP (`AllocDsps/FreeDsps/CheckNewDspPresets/DSP_Process/DSP_ClearState`), `S_Init/S_Shutdown/S_SoundList_f/S_SoundInfo_f`, подбор каналов и списки (`SND_PickDynamicChannel/PickStaticChannel`, `S_GetCurrentStaticSounds/DynamicSounds`, `S_GetSfxByHandle`, `S_StopSound/StopAllSounds/FreeSounds`), mouth (`SND_InitMouth/MoveMouth8/MoveMouth16/CloseMouth`), stream (`S_StreamSoundTrack/BackgroundTrack/GetCurrentState/StopBackgroundTrack/PrintBackgroundTrackState/FadeMusicVolume`), utils (`S_ZeroCrossingAfter/Before`, `S_GetOutputData`, `S_SetSampleStart/SetSampleEnd`, `S_SimpleSpline`), vox (`VOX_Init/Shutdown/SetChanVol/LoadSound/ModifyPitch/MixDataToDevice`). Сигнатуры 1:1, включая `SND_PickStaticChannel(pos: *const vec3_t)` (в C `vec3_t`-массив распадается в указатель) и `S_GetOutputData(pData: *mut *mut c_void)`.

Extern-глобалы (29): `sndpool`, `drybuffer/paintbuffer/roombuffer/temppaintbuffer` (неполные C-массивы → `[portable_samplepair_t; 0]`), `g_curpaintbuffer`, `paintbuffers` (`[paintbuffer_t; 0]`), `ambient_sfx: [sound_t; NUM_AMBIENTS]`, `snd_ambient`, `channels: [channel_t; MAX_CHANNELS]`, `total_channels/paintedtime/s_rawend/soundtime`, `dma`, `s_listener`, `idsp_room`, 11 convar-указателей (`s_volume, s_musicvolume, s_show, s_mixahead, s_lerping, dsp_off, s_test, s_phs, s_reverse_channels, dsp_room, s_samplecount`), `s_rawsamples: [portable_samplepair_t; MAX_RAW_SAMPLES]`.

Размеры/оффсеты (x86_64) и нулевые `Default` закреплены тестами `sizes_match_c64`/`offsets_match_c64`/`defaults_are_zero` + roundtrip полей `channel_s`.

## NEEDS (интегратору)

- **dedup зависимых типов** (все помечены `integrator: dedup` в lib.rs): `byte/uint/word/vec_t/vec3_t(Vec3)/sound_t/qboolean` из `xash3d_types.h` (`qboolean` — repr(C) enum False=0/True=1, 4 Б, + `FALSE/TRUE` + `From<bool>`; в главном крейте возможен `bool`-алиас — нужно единое решение), `MAX_STRING/string/fs_offset_t(i64)/wavdata_t/soundlist_t` из `common.h`, `convar_s/convar_t` из `crtlib.h`, `NUM_AMBIENTS=4` из `com_model.h`, `CVOXWORDMAX=64/voxword_s/voxword_t` из `vox.h` (нужен размеру `channel_s.words`). Полные `wavdata_t` (40 Б), `soundlist_t` (112 Б), `convar_t` (64 Б) портированы локально — при слиянии заменить общими определениями, сверив оффсеты из тестов.
- `stream_s/stream_t` — только opaque forward (`[u8; 0]`): полное определение в `soundlib.h` тянет `file_t`, `streamfmt_t`, `OUTBUF_SIZE`. Подключить настоящий тип при порте soundlib; сейчас годен только указатель в `bg_track_t`.
- Extern-функции/глобалы — декларации без реализаций: в тестах их адреса не берутся (линковать нечего), при интеграции привязать к `s_main.c/s_mix.c/s_load.c/s_dsp.c/s_mouth.c/s_stream.c/s_utils.c/s_vox.c` и платформенному `SNDDMA_*`. Неполные массивы (`drybuffer[]` и т.п.) даны как `[T; 0]` — реальный размер задаёт определение.
- Макросы-отклонения (документированы в коде): `SNDLVL_TO_DIST_MULT/DIST_MULT_TO_SNDLVL` принимают `s_refdb->value`/`s_refdist->value` параметрами вместо глобалок; `CLIP/AVG/AVG4` типизированы `i32` (в C дженерик); `SWAP` — не макрос, а `fn(&mut T, &mut B)`.
- Указатели в struct'ах сырые (`*mut`, nullable): владение/освобождение (`sfx_t.cache`, `channel_s.sfx/currentWord`, `bg_track_t.stream` и т.п.) остаётся на вызывающем коде движка; разыменование — только валидных указателей.

## DEDUP wave1G

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`).

- **Заменено (7 имён + 2 константы)**: `byte` (`u8`), `uint` (`u32`), `word` (`u16`), `vec_t` (`f32`) — тождественны канону; `Vec3` (`#[repr(C)] {x,y,z: f32}`, `new` в каноне; канон также даёт `ZERO`/`From`/`Index`/`IndexMut` — суперсет), `vec3_t = Vec3`; `qboolean` — тот же `#[repr(C)]` enum `False=0`/`True=1`, 4 Б, `Default=False`, `From<bool>`/`From<qboolean> for bool` в каноне; `FALSE`/`TRUE` — `QFALSE`/`QTRUE` под исходными именами. Локальные определения/impl'ы удалены → `pub use xtypes::{byte, qboolean, uint, vec_t, word, Vec3, vec3_t, QFALSE as FALSE, QTRUE as TRUE};`
- **Оставлено локально (1)**: `sound_t` — локальный `i32` (`typedef int`, `ambient_sfx: [sound_t; NUM_AMBIENTS]`) против канонического `u8` — другая ширина/знаковость.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup1G-W2-B032 cargo test`): unit `test result: ok. 7 passed; 0 failed; 0 ignored`, интеграционный `tests/api.rs`: `1 passed; 0 failed`, doc-tests `0 passed` — как в baseline.
- Артефакты: локального `target/` нет (цель в `/tmp`).
