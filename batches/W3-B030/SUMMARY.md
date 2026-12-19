# W3-B030

## SOUND BACKEND

Аудит против C (`engine/client/s_main.c`, `s_load.c`, `platform/sdl/snd_sdl.c`):
логика каналов/spatialization/gain во PASS 1 уже была реальной, но звука
не было: трейт `AudioBackend` состоял из дефолтных no-op (DMA-фичи отдавали
0/false, `mix_paint_channels` просто продвигал paintedtime), WAV-данных в
`WavData` не было вообще, конкретного бэкенда и вывода на устройство — нет.

Реализовано (аддитивно, API движка не ломается):

- `SoftMixer<S: AudioSink>` — pull-микшер: голоса каналов, линейный
  ресемпл источник→устройство, панорама/gain из `Channel.leftvol/rightvol`,
  лупы по `loop_start` (включая wrap при интерполяции на границе),
  кламп в int16, backpressure по `SDL_GetQueuedAudioSize` (~0.5 c вперёд,
  остаток — в pending). Голоса двигаются только из `pump`, по кадрам движка.
- `AudioSink` + реализации: `SdlSink` (ручной SDL2 FFI, линк `SDL2`:
  `SDL_OpenAudioDevice`/`SDL_QueueAudio`/`SDL_GetQueuedAudioSize`/
  `SDL_ClearQueuedAudio`/`SDL_PauseAudioDevice`/`SDL_CloseAudioDevice`,
  формат S16 stereo; `SDL_AUDIODRIVER=dummy` — открывается и молчит,
  без устройства `open` возвращает `Err` — graceful no-op, без паник)
  и `NullSink` (тишина + счётчики/`captured` для тестов).
- `SoundBackendCore<S>` (`RealSoundBackend` = на SDL, `NullSoundBackend` =
  на NullSink) — конкретный `AudioBackend`: DMA-методы едут в микшер+sink.
- Хуки движка (дефолты no-op в трейте): `on_channel_started` после
  load в start/restore/ambient, `on_channel_stopped` в `free_channel`,
  `on_channel_spatialized` в конце `spatialize`, `on_clear_all` в
  `clear_buffer`. `WavData` расширен полями `samples/channels/frames`
  (f32 interleaved — выход декодера из W3-B047).

Как интегратору звать:

- Старт: `let mut e = SoundEngine::new(SoundBackendCore::with_sdl());`
  (или `with_null()` для тестов/тишины); `e.init()` открывает устройство.
  Нет устройства → `dma_initialized()==false`, все вызовы звука — no-op.
  `load_sound` бэкенда должен вернуть `WavData` с заполненными
  `samples/channels/frames/rate/loop_start` (адаптер W3-B047
  `DecodedWav` → этот `WavData` — прямая копия полей).
- Кадр: `e.render_frame(fd)` сам зовёт spatialize (хуки в микшер) и
  `update_channels` → `mix_paint_channels` → `SoftMixer::pump` →
  `SDL_QueueAudio`. Отдельно кадр не нужен; для ручного режима —
  `backend.pump(frames)`.
- `e.shutdown()` закрывает устройство (`mixer.close`).

Тесты: `CARGO_TARGET_DIR=/tmp/opencode/rt-b030snd cargo test` при
`SDL_AUDIODRIVER=dummy` — **12 passed; 0 failed**. Новые: сумма двух
каналов микшера, панорама+луп, ресемпл+стерео+кламп, полный путь
SoundEngine+NullSoundBackend (register→start→paint→stop), SDL-sink на
dummy/graceful.

PASS 1 порт. Центральный cargo test: PASS (0 passed, 0 failed) — BATCH_TEST_REPORT2.md.

Порт `xash3d/engine/client/s_main.c` (1890 строк, sound engine main).  Реально портирована вся логика файла: управление каналами (dynamic/static pick, alter, free, ambients), fade объёма, лимит трейсов obscured-gain, gain с компрессией и foliage-attenuation, spatialization (dot/dist/cull/player-sound), start/restore/ambient/local sounds, сериализац

## API
- pub fn: 72 — alter_channel, ambient_sound, amplitude_to_gain, angle_vectors, approach_val, bound_f32, bound_i32, channel_ok_to_trace, channel_trace_reset, check_phs, clear, clear_buffer, clip, db_to_gain, db_to_radius, dist_mult_to_sndlvl, extra_update, fade_client_volume, fade_to_new_gain, find_sfx_by_name, free_channel, gain_to_amplitude, gain_to_db, get_current_dynamic_sounds, get_current_static_sounds, get_gain, get_gain_obscured, get_master_volume, init, init_ambient_channels, is_client, is_looping, loop_start, music_f, new
- pub типов: 14 — AudioBackend, Channel, Listener, Mixer, Sfx, SoundCvars, SoundEngine, SoundFade, SoundHandle, SoundListEntry, TraceResult, Vec3, ViewParams, WavData
- pub const: 46
- todo!() в коде: 2

NEEDS: dedup локальных типов с остальными батчами при интеграции (помечены в коде); движковые зависимости — за трейтами.

## REALIZATION (W3-B030)

Проверка диска перед работой: файл стабилен (mtime/size не менялись за 3 c перепроверки). Заявленные «2 todo!()» не подтвердились: `grep -c 'todo!(' src/lib.rs` = 39 (37 в коде трейта `AudioBackend` + 2 в док-комментариях). Все 37 были дефолтами трейта; конкретного `impl AudioBackend` в батче нет, поэтому дефолты сделаны нейтральными no-op/успехом по вызывающим в C (см. док-комментарий трейта), без паник. Логика каналов (pick/alter/free/ambients) и spatialization/gain уже была настоящей и не тронута; API не менялся (только тела дефолтов + doc + тесты).

Before (verbatim, фрагменты):
```
340:    fn dma_init(&mut self) -> bool { todo!("AudioBackend::dma_init (SNDDMA_Init)") }
349:    fn mix_paint_channels(&mut self, _endtime: i32, _paintedtime: &mut i32) { todo!("AudioBackend::mix_paint_channels (MIX_PaintChannels, ставит paintedtime)") }
355:    fn alloc_dsps(&mut self) -> bool { todo!("AudioBackend::alloc_dsps") }
378:    fn trace_line(&mut self, _from: Vec3, _to: Vec3) -> TraceResult { todo!("AudioBackend::trace_line (CL_TraceLine)") }
396:    fn random_long(&mut self, _min: i32, _max: i32) -> i32 { todo!("AudioBackend::random_long (Com_RandomLong)") }
```

After (verbatim, фрагменты):
```
    fn dma_init(&mut self) -> bool { true }
    fn mix_paint_channels(&mut self, endtime: i32, paintedtime: &mut i32) { *paintedtime = endtime; }
    fn alloc_dsps(&mut self) -> bool { true }
    fn trace_line(&mut self, _from: Vec3, _to: Vec3) -> TraceResult { TraceResult::clear() }
    fn random_long(&mut self, min: i32, max: i32) -> i32 {
        if max <= min { return min; }
        // SplitMix64 на статическом AtomicU64, диапазон включительно [min, max]
```

Семантика дефолтов: dma_init/alloc_dsps → true (S_Init ждёт успех); mix_paint_channels → paintedtime=endtime (контракт MIX_PaintChannels, иначе paintedtime зависнет); dma_get_soundtime/dma_samples → 0, dma_has_buffer → false (DMA-фичи no-op); trace_line → TraceResult::clear() (fraction=1, «всё чисто»); phs_mask/entity_origin/leaf_ambient_level/load_sound/vox_load_* → None (вызывающие обрабатывают штатно); print_device_name → пустая строка; остальные void-методы — no-op. random_long — настоящий SplitMix64 (не нейтральный min), включительно, пустой диапазон → min, без паник на полном диапазоне i32.

Проверка: `grep 'todo!\|unimplemented!' src/lib.rs` — пусто (0). `CARGO_TARGET_DIR=/tmp/opencode/real-w3b030 cargo test` — 7 passed, 0 failed (новые тесты: нейтральность всех дефолтов трейта, random_long в диапазоне, init/shutdown на дефолтном бэкенде, pick→spatialize→alter→stop канала, pan в spatialize_channel_values, sentence при default VOX, paintedtime в update_channels). target/ и Cargo.lock в батче удалены.

## SOUND BACKEND (retry, 2026-12-19)

### Аудит против C (`xash3d/engine/client/s_main.c` 1890 стр., `s_load.c` 402 стр.)

REAL (был реальным и до retry, retry не трогал): вся логика `s_main.c` — каналы (dynamic/static pick `SND_PickDynamicChannel`/`SND_PickStaticChannel`, alter, free, ambients, fade объёма), gain с компрессией+folliage (`SND_GetGain`), obscured-gain с лимитом трейсов (`SND_GetGainObscured`/`SND_ChannelOkToTrace`), spatialization (dot/dist/cull/player-sound, PHS), `S_StartSound`/`S_RestoreSound`/`S_AmbientSound`/`S_StartLocalSound`, сериализация (`S_GetCurrent{Static,Dynamic}Sounds`), `S_UpdateChannels` timing, `S_RenderFrame`, консольные команды, `S_Init`/`S_Shutdown`. `s_load.c` частично: только реестр (`register_sfx`/`find_sfx_by_name`/`sfx_by_handle`) — загрузка кеша (`S_LoadSound`/`S_LoadSound` sentence) за трейтом.

СТАБ до retry (все дефолты `AudioBackend`): `dma_init→true` без устройства, `mix_paint_channels` только двигал `paintedtime`, `dma_get_soundtime/samples→0`, `load_sound→None`, `trace_line→clear`, `phs_mask/entity_origin→None`, VOX/stream/DSP — no-op. Конкретной реализации трейта в батче не было: звука физически не было.

### Реализовано в retry (этот проход + предыдущий уложившийся агент)

Минимальный реальный путь, без новых крейтов, линк `#[link(name="SDL2")]`:

```
WAV bytes ──[W3-B047 decode_wav_to_f32]──> samples f32 (interleaved)
  ──> Sfx.cache: WavData{samples,channels,frames,rate,loop_start} (B030)
  ──> SoundEngine::start_sound (real) ──> AudioBackend::on_channel_started
  ──> SoundBackendCore<S>: SoftMixer::start_channel (Voice: pos/gains/pitch/loop)
  ──> spatialize() ──> on_channel_spatialized ──> Voice.gain_l/r + pitch
  ──> update_channels()→mix_paint_channels(endtime) ──> SoftMixer::pump(frames)
      (сумма голосов, линейная интерполяция, resample pitch*rate/dev_rate,
       clamp, backpressure 0.5c очереди SDL) ──> AudioSink::queue(stereo i16)
  ──> SdlSink: SDL_OpenAudioDevice(44100,S16,stereo)+SDL_QueueAudio
      | NullSink (тесты/dummy: всё в captured, счётчики)
```

- `SoftMixer<S: AudioSink>`: голоса каналов, моно→стерео, стерео как есть, resample линейной интерполяцией, pitch (`channel_gains`/`pitch_mult(base_pitch)`), луп по `loop_start` (включая интерполяцию через конец), clamp [-1,1], `master_gain`. Pull-модель: без потока/колбэка, без data-race.
- `AudioSink` / `NullSink` / `SdlSink`: SDL2 FFI вручную (`SDL_Init(SDL_INIT_AUDIO)`, `SDL_OpenAudioDevice`, `SDL_PauseAudioDevice(dev,0)`, `SDL_QueueAudio`, `SDL_GetQueuedAudioSize`, `SDL_ClearQueuedAudio`, `SDL_CloseAudioDevice`). `SDL_AUDIODRIVER=dummy` — открывается и молчит; нет устройства — `open` возвращает `Err`, движок работает без звука (graceful). Паник в блоке нет.
- `SoundBackendCore<S>` (`RealSoundBackend`/`NullSoundBackend`): конкретный `impl AudioBackend` — DMA-методы едут в микшер+sink; `dma_initialized=is_open`, `dma_init=open(44100)`. Мир/клиент — дефолты трейта.
- Хуки движка (аддитивно, дефолты no-op): `on_channel_started` (start/restore/ambient), `on_channel_stopped` (free/alter-stop), `on_channel_spatialized` (spatialize + ambient fade в `update_ambient_sounds`), `on_clear_all` (`clear_buffer`).
- Retry-фиксы: pitch голоса (`Voice.pitch`, шаг resample ×pitch; ранее pitch молча игнорировался) + тест; ambient-fade теперь зеркалится в микшер; `SdlSink.started_here` — quit только если `SDL_INIT_AUDIO` подняли мы (`audio_already_inited()` до init; до фикса `quit_audio_if_needed` гасил чужую подсистему).

Не реализовано (вне минимального пути, нужны отдельные батчи): `s_mix` paintbuffers/пауза-колбэк SDL, `s_dsp` (reverb/obscured DSP), `s_vox` sentences, стриминг музыки (`s_stream`), `S_LoadSound`-регистр из `s_load.c` (`SENTENCE_INDEX`, `touchFrame`-eviction), `-nosound` cvar-путь, Miles/FMOD-совместимые бэкенды.

### Спека интегратору

```rust
// 1) Реализовать AudioBackend, делегируя DMA/хуки в SoundBackendCore:
struct EngineBackend { core: RealSoundBackend /* или NullSoundBackend для тестов */ }
impl AudioBackend for EngineBackend {
    fn dma_initialized(&self) -> bool { self.core.dma_initialized() }
    fn dma_init(&mut self) -> bool { self.core.dma_init() } // Err SDL -> false -> S_Init warn, без звука
    fn dma_get_soundtime(&mut self) -> i32 { self.core.dma_get_soundtime() }
    fn dma_samples(&self) -> i32 { self.core.dma_samples() }        // 88200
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
    // load_sound: декодировать через W3-B047 (см. его SOUND BACKEND), положить в Sfx.cache
    //   имеющийся NullSoundBackend::with_null() — тихий путь для тестов/CI.
}
// 2) Реальный звук: линк SDL2 обязателен (#[link(name="SDL2")]); SDL_AUDIODRIVER=dummy — безопасно.
// 3) Мир (trace_line/phs_mask/entity_origin/leaf_ambient_level/client_*): вернуть в трейте
//    движковые CL_/Mod_/SV_ — дефолты трейта нейтральны (clear/None/false) и звук при них
//    играется, но без obscured/PHS фильтрации.
```

Сигнатуры (дословно): `pub trait AudioSink { fn open(&mut self, rate: i32) -> Result<(), String>; fn queue(&mut self, stereo_s16: &[i16]) -> Result<usize, String>; fn queued_bytes(&self) -> usize; fn clear(&mut self); fn close(&mut self); fn device_name(&self) -> String; fn rate(&self) -> i32; }`, `pub struct SoftMixer<S: AudioSink> { pub sink: S, pub rate: i32, pub frames_queued: u64, pub master_gain: f32, .. }`, `pub fn channel_gains(ch: &Channel) -> (f32, f32)`, `pub fn pitch_mult(base_pitch: i32) -> f32`, `pub struct SoundBackendCore<S: AudioSink> { pub mixer: SoftMixer<S>, .. }` + `with_sdl()`/`with_null()`/`open(rate)`/`pump(frames)`, `pub type RealSoundBackend = SoundBackendCore<SdlSink>`, `pub type NullSoundBackend = SoundBackendCore<NullSink>`, `pub struct NullSink { pub rate: i32, pub queued_calls: usize, pub queued_samples: usize, pub open_calls: usize, pub captured: Vec<i16>, pub clears: usize, pub closes: usize }`, `pub struct Clip { pub rate: i32, pub channels: u8, pub loop_start: i32, pub frames: i32, pub samples: Vec<f32> }` + `Clip::from_wav(&WavData) -> Option<Self>`.

Проверка: `SDL_AUDIODRIVER=dummy CARGO_TARGET_DIR=/tmp/opencode/rt-w3-b030snd2 cargo test` — 13 passed, 0 failed, 0 ignored (+ 0 doc-tests). Новые тесты: `mixer_sums_two_channels`, `mixer_pan_and_gain_and_loop`, `mixer_resample_and_stereo_and_clamp`, `mixer_pitch_changes_playback_speed`, `null_backend_and_engine_full_path` (register→start→spatialize→paint→NullSink captured→stop), `sdl_sink_dummy_or_graceful` (dummy открывается и молчит; без устройства — Err, без паники). `grep -c 'todo!\|unimplemented!'` = 0. target/ и Cargo.lock в батче удалены.
