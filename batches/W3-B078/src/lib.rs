//! Порт `xash3d/engine/platform/sdl/snd_sdl.c` (262 строки) — SDL-аудиобэкенд движка Xash3D.
//!
//! Все вызовы SDL вынесены за локальный трейт [`SdlAudioBackend`] (стабы-моки
//! [`MockSdlAudio`]); логика формата/буфера/callback/времени — настоящая, без SDL.
//! Глобалы C (`dma`, `paintedtime`, статики `GetSoundtime`) стали полями [`SdlSound`],
//! `paintedtime` пробрасывается снаружи (`&mut i32`), как глобал в оригинале.

/// `SAMPLE_16BIT_SHIFT` (16-битный сэмпл = 2 байта, сдвиг <<1).
pub const SAMPLE_16BIT_SHIFT: i32 = 1;
/// `SECONDARY_BUFFER_SIZE` (в C не используется, сохранён для полноты).
pub const SECONDARY_BUFFER_SIZE: usize = 0x1_0000;
/// `SOUND_DMA_SPEED = SOUND_44k` из sound.h.
pub const SOUND_DMA_SPEED: i32 = 44_100;
/// `AUDIO_S16LSB` (SDL2), little-endian signed 16-bit.
pub const AUDIO_S16LSB: u16 = 0x8010;
/// `desired.samples` при открытии устройства.
pub const DESIRED_SAMPLES: u16 = 1024;
/// `desired.channels` при открытии устройства.
pub const DESIRED_CHANNELS: u16 = 2;
/// Значение `s_samplecount` по умолчанию, если cvar == 0: `0x8000`.
pub const DEFAULT_SAMPLECOUNT: i32 = 0x8000;
/// Порог `paintedtime > 0x40000000` в `SNDDMA_GetSoundtime`.
pub const PAINTEDTIME_CHOP: i32 = 0x4000_0000;

// ── Минимальные типы (dedup: snd_format_t / dma_t из sound.h) ───────────────

/// dedup: `snd_format_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SndFormat {
    pub speed: u32,
    pub width: u32,
    pub channels: u32,
}

/// dedup: `dma_t` (`byte *buffer` → `Vec<u8>`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DmaBuffer {
    /// mono samples in buffer (interleaved по каналам).
    pub samples: i32,
    /// текущая позиция, в mono samples.
    pub samplepos: i32,
    pub sampleframes: i32,
    /// `samples * 2` байт (16-бит).
    pub buffer: Vec<u8>,
    pub initialized: bool,
    pub format: SndFormat,
}

/// Подмножество `SDL_AudioSpec` (freq/format/samples/channels).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioSpec {
    pub freq: i32,
    pub format: u16,
    pub samples: u16,
    pub channels: u16,
}

impl AudioSpec {
    /// `desired`, который C собирает в `SNDDMA_Init`.
    pub fn desired() -> Self {
        AudioSpec {
            freq: SOUND_DMA_SPEED,
            format: AUDIO_S16LSB,
            samples: DESIRED_SAMPLES,
            channels: DESIRED_CHANNELS,
        }
    }
}

// ── SDL за трейтом (стабы) ────────────────────────────────────────────────────

/// Локальные стабы всех SDL-вызовов из snd_sdl.c.
pub trait SdlAudioBackend {
    /// `SDL_Init(SDL_INIT_AUDIO)`; `Err(SDL_GetError())` при провале.
    fn init_audio(&mut self) -> Result<(), String>;
    /// `SDL_GetError()`.
    fn get_error(&self) -> String;
    /// Задать env-переменную (`setenv`, только Linux/Pulse в C).
    fn set_env(&mut self, name: &str, value: &str);
    /// `SDL_OpenAudioDevice(NULL, 0, &desired, &obtained, 0)`; в C `0` = провал.
    fn open_audio_device(&mut self, desired: AudioSpec) -> Result<(u32, AudioSpec), String>;
    /// `SDL_GetCurrentAudioDriver()`.
    fn current_driver(&self) -> String;
    /// `SDL_PauseAudioDevice(dev, pause)`.
    fn pause_device(&mut self, dev: u32, pause: bool);
    /// `SDL_CloseAudioDevice(dev)`.
    fn close_device(&mut self, dev: u32);
    /// `SDL_CloseAudio()`.
    fn close_audio(&mut self);
    /// `SDL_WasInit(SDL_INIT_AUDIO)`.
    fn was_init_audio(&self) -> bool;
    /// `SDL_QuitSubSystem(SDL_INIT_AUDIO)`.
    fn quit_subsystem_audio(&mut self);
    /// `SDL_LockAudio()`.
    fn lock_audio(&mut self);
    /// `SDL_UnlockAudio()`.
    fn unlock_audio(&mut self);
}

/// Мок-бэкенд для тестов/стаба: настраиваемые ошибки и `obtained`-spec,
/// записывает все вызовы, значений SDL не трогает.
#[derive(Debug, Clone)]
pub struct MockSdlAudio {
    pub init_error: Option<String>,
    pub open_error: Option<String>,
    /// Spec, которую «obtained» вернёт open_audio_device (None = desired как есть).
    pub obtained: Option<AudioSpec>,
    pub dev: u32,
    pub driver: String,
    pub was_init: bool,
    pub calls: Vec<String>,
    pub env: Vec<(String, String)>,
    pub paused: Vec<(u32, bool)>,
    pub lock_count: u32,
    pub unlock_count: u32,
    pub closed_devices: Vec<u32>,
    pub close_audio_count: u32,
    pub quit_count: u32,
}

impl Default for MockSdlAudio {
    fn default() -> Self {
        MockSdlAudio {
            init_error: None,
            open_error: None,
            obtained: None,
            dev: 1,
            driver: "mock".to_string(),
            was_init: true,
            calls: Vec::new(),
            env: Vec::new(),
            paused: Vec::new(),
            lock_count: 0,
            unlock_count: 0,
            closed_devices: Vec::new(),
            close_audio_count: 0,
            quit_count: 0,
        }
    }
}

impl SdlAudioBackend for MockSdlAudio {
    fn init_audio(&mut self) -> Result<(), String> {
        self.calls.push("init".to_string());
        match &self.init_error {
            Some(e) => Err(e.clone()),
            None => {
                self.was_init = true;
                Ok(())
            }
        }
    }
    fn get_error(&self) -> String {
        self.init_error
            .clone()
            .or_else(|| self.open_error.clone())
            .unwrap_or_default()
    }
    fn set_env(&mut self, name: &str, value: &str) {
        self.calls.push(format!("setenv:{name}"));
        self.env.push((name.to_string(), value.to_string()));
    }
    fn open_audio_device(&mut self, desired: AudioSpec) -> Result<(u32, AudioSpec), String> {
        self.calls.push(format!("open:{}Hz/{}ch", desired.freq, desired.channels));
        match &self.open_error {
            Some(e) => Err(e.clone()),
            None => Ok((self.dev, self.obtained.unwrap_or(desired))),
        }
    }
    fn current_driver(&self) -> String {
        self.driver.clone()
    }
    fn pause_device(&mut self, dev: u32, pause: bool) {
        self.calls.push(format!("pause:{dev}:{}", if pause { 1 } else { 0 }));
        self.paused.push((dev, pause));
    }
    fn close_device(&mut self, dev: u32) {
        self.calls.push(format!("close_device:{dev}"));
        self.closed_devices.push(dev);
    }
    fn close_audio(&mut self) {
        self.calls.push("close_audio".to_string());
        self.close_audio_count += 1;
    }
    fn was_init_audio(&self) -> bool {
        self.was_init
    }
    fn quit_subsystem_audio(&mut self) {
        self.calls.push("quit_subsystem".to_string());
        self.quit_count += 1;
        self.was_init = false;
    }
    fn lock_audio(&mut self) {
        self.calls.push("lock".to_string());
        self.lock_count += 1;
    }
    fn unlock_audio(&mut self) {
        self.calls.push("unlock".to_string());
        self.unlock_count += 1;
    }
}

// ── Чистая логика формата/буфера (REAL) ───────────────────────────────────────

/// `s_samplecount->integer`, если 0 → `0x8000`.
pub fn resolve_samplecount(cvar: i32) -> i32 {
    if cvar == 0 {
        DEFAULT_SAMPLECOUNT
    } else {
        cvar
    }
}

/// Раскладка dma-буфера как в C:
/// `samples = samplecount * channels`, `buffer = samples * 2`,
/// `sampleframes = samples / channels` (при channels==0 → 0, в C это UB/деление на 0).
pub fn compute_layout(samplecount: i32, channels: u32) -> (i32, i32, usize) {
    let samples = samplecount.wrapping_mul(channels as i32);
    let frames = if channels == 0 {
        0
    } else {
        samples / channels as i32
    };
    let bytes = (samples.max(0) as usize).saturating_mul(2);
    (samples, frames, bytes)
}

/// Проверки `obtained` из `SNDDMA_Init` (порядок и тексты — как в C).
pub fn validate_obtained(obtained: &AudioSpec) -> Result<(), String> {
    if obtained.format != AUDIO_S16LSB {
        return Err(format!("SDL audio format {} unsupported.", obtained.format));
    }
    if obtained.channels != 1 && obtained.channels != 2 {
        return Err(format!("SDL audio channels {} unsupported.", obtained.channels));
    }
    Ok(())
}

// ── Бэкенд-движок ─────────────────────────────────────────────────────────────

/// Аналог статики файла `sdl_dev` + глобала `dma` + статиков `GetSoundtime`.
pub struct SdlSound<B: SdlAudioBackend> {
    backend: B,
    /// `static int sdl_dev` (0 = нет устройства; в C shutdown его не сбрасывает —
    /// здесь сброс делает shutdown идемпотентным).
    sdl_dev: u32,
    /// Глобал `dma`.
    pub dma: DmaBuffer,
    // Статики SNDDMA_GetSoundtime.
    buffers: i32,
    oldsamplepos: i32,
    /// Перехваченные `Con_Printf`/`MsgDev`/`Msg` (для тестов и хоста).
    pub messages: Vec<String>,
}

impl<B: SdlAudioBackend> SdlSound<B> {
    pub fn new(backend: B) -> Self {
        SdlSound {
            backend,
            sdl_dev: 0,
            dma: DmaBuffer::default(),
            buffers: 0,
            oldsamplepos: 0,
            messages: Vec::new(),
        }
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }
    pub fn device(&self) -> u32 {
        self.sdl_dev
    }
    pub fn is_initialized(&self) -> bool {
        self.dma.initialized
    }

    fn log(&mut self, msg: String) {
        self.messages.push(msg);
    }

    /// `SDL_SoundCallback`: копирует `len` байт из кольцевого dma-буфера в `stream`,
    /// продвигая `samplepos` (все сдвиги — `<<1`/`>>1`, как в C).
    /// Отличие от C: безопасно при пустом буфере/выходе `pos` за пределы
    /// (в C — UB memcpy); при `len <= size` результат байт-в-байт как C.
    pub fn sound_callback(&mut self, stream: &mut [u8]) {
        let size = self.dma.samples << SAMPLE_16BIT_SHIFT;
        if size <= 0 || stream.is_empty() || self.dma.buffer.is_empty() {
            return;
        }
        let mut pos = self.dma.samplepos << SAMPLE_16BIT_SHIFT;
        if pos < 0 || pos >= size {
            pos %= size;
            if pos < 0 {
                pos += size;
            }
        }
        let len = stream.len() as i32;
        let wrapped = pos + len - size;
        if wrapped < 0 {
            let end = (pos + len).min(self.dma.buffer.len() as i32);
            let n = (end - pos).max(0) as usize;
            stream[..n].copy_from_slice(&self.dma.buffer[pos as usize..pos as usize + n]);
            // Хвост, если буфер короче declared size (невозможен в норме).
            for b in &mut stream[n..] {
                *b = 0;
            }
            self.dma.samplepos += len >> 1;
        } else {
            let remaining = size - pos;
            let first = remaining.min(self.dma.buffer.len() as i32).max(0) as usize;
            let n_first = first.min(stream.len());
            stream[..n_first]
                .copy_from_slice(&self.dma.buffer[pos as usize..pos as usize + n_first]);
            let rest = &mut stream[n_first..];
            let second = (wrapped as usize).min(rest.len()).min(self.dma.buffer.len());
            rest[..second].copy_from_slice(&self.dma.buffer[..second]);
            self.dma.samplepos = wrapped >> 1;
        }
    }

    /// `SNDDMA_Init` (`hInst` в SDL-варианте не используется).
    /// `samplecount_cvar` — значение `s_samplecount->integer`; `title` — `GI->title`
    /// для Pulse-свойств на Linux. При провале идёт через [`shutdown`](Self::shutdown),
    /// как `goto fail` в C.
    pub fn init(&mut self, samplecount_cvar: i32, title: &str) -> bool {
        if let Err(e) = self.backend.init_audio() {
            let msg = if e.is_empty() {
                let ge = self.backend.get_error();
                format!("Audio: SDL: {ge} \n")
            } else {
                format!("Audio: SDL: {e} \n")
            };
            self.log(msg);
            return false;
        }

        // Как `#ifdef __linux__` в C (cfg! компилируется везде, выполняется только на Linux).
        if cfg!(target_os = "linux") {
            self.backend.set_env("PULSE_PROP_application.name", title);
            self.backend.set_env("PULSE_PROP_media.role", "game");
        }
        let _ = title;

        let desired = AudioSpec::desired();
        let (dev, obtained) = match self.backend.open_audio_device(desired) {
            Ok((0, _)) => {
                let e = self.backend.get_error();
                let e = if e.is_empty() { "open failed".to_string() } else { e };
                self.log(format!("Couldn't open SDL audio: {e}\n"));
                return false;
            }
            Ok(pair) => pair,
            Err(e) => {
                let e = if e.is_empty() {
                    let ge = self.backend.get_error();
                    if ge.is_empty() { "open failed".to_string() } else { ge }
                } else {
                    e
                };
                self.log(format!("Couldn't open SDL audio: {e}\n"));
                return false;
            }
        };
        self.sdl_dev = dev;

        if let Err(msg) = validate_obtained(&obtained) {
            self.log(format!("{msg}\n"));
            self.shutdown();
            return false;
        }

        let samplecount = resolve_samplecount(samplecount_cvar);
        let (samples, sampleframes, bytes) = compute_layout(samplecount, obtained.channels as u32);

        self.dma.format = SndFormat {
            speed: obtained.freq.max(0) as u32,
            width: 2,
            channels: obtained.channels as u32,
        };
        self.dma.samples = samples;
        self.dma.buffer = vec![0u8; bytes];
        self.dma.samplepos = 0;
        self.dma.sampleframes = sampleframes;

        let driver = self.backend.current_driver();
        self.log(format!("Using SDL audio driver: {driver} @ {} Hz\n", obtained.freq));

        self.backend.pause_device(self.sdl_dev, false);
        self.dma.initialized = true;
        true
    }

    /// `SNDDMA_GetDMAPos`.
    pub fn get_dma_pos(&self) -> i32 {
        self.dma.samplepos
    }

    /// `SNDDMA_GetSoundtime`. `paintedtime` — внешний глобал C;
    /// `stop_all` вызывается вместо `S_StopAllSounds()` при сбросе по `> 0x40000000`.
    pub fn get_soundtime(&mut self, paintedtime: &mut i32, stop_all: &mut dyn FnMut()) -> i32 {
        let fullsamples = self.dma.samples / 2;
        let samplepos = self.get_dma_pos();

        if samplepos < self.oldsamplepos {
            self.buffers += 1; // buffer wrapped
            if *paintedtime > PAINTEDTIME_CHOP {
                // time to chop things off to avoid 32 bit limits
                self.buffers = 0;
                *paintedtime = fullsamples;
                stop_all();
            }
        }

        self.oldsamplepos = samplepos;
        self.buffers
            .wrapping_mul(fullsamples)
            .wrapping_add(samplepos / 2)
    }

    /// `SNDDMA_BeginPainting` → `SDL_LockAudio()`.
    pub fn begin_painting(&mut self) {
        self.backend.lock_audio();
    }

    /// `SNDDMA_Submit` → `SDL_UnlockAudio()`.
    pub fn submit(&mut self) {
        self.backend.unlock_audio();
    }

    /// `SNDDMA_Shutdown`. В отличие от C, `sdl_dev` сбрасывается в 0,
    /// поэтому повторный вызов не закрывает устройство дважды.
    pub fn shutdown(&mut self) {
        self.log("Shutting down audio.\n".to_string());
        self.dma.initialized = false;

        if self.sdl_dev != 0 {
            let dev = self.sdl_dev;
            self.backend.pause_device(dev, true);
            self.backend.close_device(dev);
            self.backend.close_audio();
            self.sdl_dev = 0;
        }

        if self.backend.was_init_audio() {
            self.backend.quit_subsystem_audio();
        }

        self.dma.buffer = Vec::new();
    }

    /// `S_PrintDeviceName`: строка драйвера + запись в лог (как `Msg`).
    pub fn print_device_name(&mut self) -> String {
        let driver = self.backend.current_driver();
        let msg = format!("Audio: SDL (driver: {driver})\n");
        self.log(msg.clone());
        msg
    }

    /// `S_Activate` → `SDL_PauseAudioDevice(sdl_dev, !active)`.
    pub fn activate(&mut self, active: bool) {
        let dev = self.sdl_dev;
        self.backend.pause_device(dev, !active);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stereo() -> SdlSound<MockSdlAudio> {
        let mut s = SdlSound::new(MockSdlAudio::default());
        assert!(s.init(0, "Xash3D"));
        s
    }

    #[test]
    fn layout_defaults() {
        assert_eq!(resolve_samplecount(0), 0x8000);
        assert_eq!(resolve_samplecount(1234), 1234);
        // stereo: samples=count*2, frames=count, bytes=samples*2
        assert_eq!(compute_layout(0x8000, 2), (0x10000, 0x8000, 0x20000));
        assert_eq!(compute_layout(0x8000, 1), (0x8000, 0x8000, 0x10000));
        assert_eq!(compute_layout(100, 0), (0, 0, 0));
    }

    #[test]
    fn desired_matches_c() {
        let d = AudioSpec::desired();
        assert_eq!(d.freq, SOUND_DMA_SPEED);
        assert_eq!(d.format, AUDIO_S16LSB);
        assert_eq!(d.samples, 1024);
        assert_eq!(d.channels, 2);
    }

    #[test]
    fn validate_obtained_order() {
        let ok = AudioSpec { freq: 44100, format: AUDIO_S16LSB, samples: 1024, channels: 2 };
        assert!(validate_obtained(&ok).is_ok());
        let bad_fmt = AudioSpec { format: 0x10, ..ok };
        assert_eq!(validate_obtained(&bad_fmt).unwrap_err(), "SDL audio format 16 unsupported.");
        let bad_ch = AudioSpec { channels: 4, ..ok };
        assert_eq!(validate_obtained(&bad_ch).unwrap_err(), "SDL audio channels 4 unsupported.");
        // mono разрешён
        assert!(validate_obtained(&AudioSpec { channels: 1, ..ok }).is_ok());
    }

    #[test]
    fn init_success_fields() {
        let s = stereo();
        assert!(s.is_initialized());
        assert_eq!(s.dma.format.speed, 44100);
        assert_eq!(s.dma.format.channels, 2);
        assert_eq!(s.dma.format.width, 2);
        assert_eq!(s.dma.samples, 0x8000 * 2);
        assert_eq!(s.dma.sampleframes, 0x8000);
        assert_eq!(s.dma.buffer.len(), 0x8000 * 2 * 2);
        assert_eq!(s.dma.samplepos, 0);
        assert_eq!(s.backend().paused, vec![(1, false)]);
        assert!(s.messages.iter().any(|m| m.contains("Using SDL audio driver: mock @ 44100 Hz")));
        if cfg!(target_os = "linux") {
            assert!(s.backend().env.contains(&("PULSE_PROP_application.name".into(), "Xash3D".into())));
            assert!(s.backend().env.contains(&("PULSE_PROP_media.role".into(), "game".into())));
        }
    }

    #[test]
    fn init_mono_obtained() {
        let mut mock = MockSdlAudio::default();
        mock.obtained = Some(AudioSpec { freq: 22050, format: AUDIO_S16LSB, samples: 512, channels: 1 });
        let mut s = SdlSound::new(mock);
        assert!(s.init(1000, "t"));
        assert_eq!(s.dma.samples, 1000);
        assert_eq!(s.dma.sampleframes, 1000);
        assert_eq!(s.dma.format.speed, 22050);
    }

    #[test]
    fn init_failures() {
        // SDL_Init упал
        let mut mock = MockSdlAudio::default();
        mock.init_error = Some("no audio".into());
        let mut s = SdlSound::new(mock);
        assert!(!s.init(0, "t"));
        assert!(!s.is_initialized());
        assert!(s.messages[0].contains("Audio: SDL: no audio"));

        // open упал
        let mut mock = MockSdlAudio::default();
        mock.open_error = Some("busy".into());
        let mut s = SdlSound::new(mock);
        assert!(!s.init(0, "t"));
        assert!(s.messages.iter().any(|m| m.contains("Couldn't open SDL audio: busy")));

        // dev == 0 как провал в C
        let mut mock = MockSdlAudio::default();
        mock.dev = 0;
        let mut s = SdlSound::new(mock);
        assert!(!s.init(0, "t"));

        // плохой формат -> fail: shutdown закрывает устройство, initialized=false
        let mut mock = MockSdlAudio::default();
        mock.obtained = Some(AudioSpec { freq: 44100, format: 0x10, samples: 1024, channels: 2 });
        let mut s = SdlSound::new(mock);
        assert!(!s.init(0, "t"));
        assert!(!s.is_initialized());
        assert!(s.dma.buffer.is_empty());
        assert_eq!(s.backend().closed_devices, vec![1]);
        assert_eq!(s.backend().close_audio_count, 1);
        assert_eq!(s.backend().quit_count, 1);
        assert!(s.messages.iter().any(|m| m.contains("unsupported.")));
        assert!(s.messages.iter().any(|m| *m == "Shutting down audio.\n"));
    }

    #[test]
    fn callback_no_wrap() {
        let mut s = stereo();
        // samples=0x10000 mono, buffer 0x20000 байт; заполняем по возрастанию
        for (i, b) in s.dma.buffer.iter_mut().enumerate() {
            *b = (i % 251) as u8;
        }
        s.dma.samplepos = 10;
        let mut stream = vec![0xEEu8; 8];
        s.sound_callback(&mut stream);
        assert_eq!(&stream[..], &s.dma.buffer[20..28]);
        assert_eq!(s.dma.samplepos, 14);
        assert_eq!(s.get_dma_pos(), 14);
    }

    #[test]
    fn callback_wrap() {
        let mut s = stereo();
        for (i, b) in s.dma.buffer.iter_mut().enumerate() {
            *b = (i % 251) as u8;
        }
        let size = s.dma.samples << 1; // 0x20000
        s.dma.samplepos = (size / 2) - 2; // pos байт = size-4, осталось 4 байта
        let mut stream = vec![0u8; 12];
        s.sound_callback(&mut stream);
        let mut expect = Vec::new();
        expect.extend_from_slice(&s.dma.buffer[(size - 4) as usize..]);
        expect.extend_from_slice(&s.dma.buffer[..8]);
        assert_eq!(stream, expect);
        assert_eq!(s.dma.samplepos, 4); // wrapped>>1 = 8>>1
    }

    #[test]
    fn callback_empty_and_guard() {
        let mut s = SdlSound::new(MockSdlAudio::default());
        let mut stream = vec![7u8; 4];
        s.sound_callback(&mut stream); // пустой dma — no-op, не паника
        assert_eq!(stream, vec![7, 7, 7, 7]);
        let mut s = stereo();
        s.dma.samplepos = i32::MAX; // битый pos — нормализуется, не паника
        let mut stream = vec![0u8; 4];
        s.sound_callback(&mut stream);
    }

    #[test]
    fn soundtime_wrap_and_chop() {
        let mut s = stereo();
        let mut painted = 0i32;
        let mut stopped = 0;
        // fullsamples = samples/2 = 0x8000
        s.dma.samplepos = 100;
        assert_eq!(s.get_soundtime(&mut painted, &mut || stopped += 1), 50);
        s.dma.samplepos = 200;
        assert_eq!(s.get_soundtime(&mut painted, &mut || stopped += 1), 100);
        // wrap: pos уменьшился -> buffers=1
        s.dma.samplepos = 10;
        assert_eq!(s.get_soundtime(&mut painted, &mut || stopped += 1), 0x8000 + 5);
        assert_eq!(stopped, 0);

        // chop: paintedtime > 0x40000000 при wrap (нужен pos > следующего: 20 < 200)
        s.dma.samplepos = 200;
        assert_eq!(s.get_soundtime(&mut painted, &mut || stopped += 1), 0x8000 + 100);
        painted = 0x4000_0001;
        s.dma.samplepos = 20;
        let v = s.get_soundtime(&mut painted, &mut || stopped += 1);
        assert_eq!(v, 0 * 0x8000 + 10);
        assert_eq!(painted, 0x8000);
        assert_eq!(stopped, 1);
    }

    #[test]
    fn painting_activate_print_shutdown() {
        let mut s = stereo();
        s.begin_painting();
        s.submit();
        assert_eq!(s.backend().lock_count, 1);
        assert_eq!(s.backend().unlock_count, 1);

        s.activate(false);
        assert_eq!(*s.backend().paused.last().unwrap(), (1, true));
        s.activate(true);
        assert_eq!(*s.backend().paused.last().unwrap(), (1, false));

        let msg = s.print_device_name();
        assert_eq!(msg, "Audio: SDL (driver: mock)\n");
        assert!(s.messages.contains(&msg));

        s.shutdown();
        assert!(!s.is_initialized());
        assert!(s.dma.buffer.is_empty());
        assert_eq!(s.device(), 0);
        assert_eq!(s.backend().closed_devices, vec![1]);
        assert_eq!(s.backend().quit_count, 1);
        // идемпотентность (в C повторный shutdown закрывал бы stale dev)
        s.shutdown();
        assert_eq!(s.backend().closed_devices.len(), 1);
        assert_eq!(s.backend().quit_count, 1);
    }

    #[test]
    fn shutdown_without_init_wasinit_false() {
        let mut mock = MockSdlAudio::default();
        mock.was_init = false;
        let mut s = SdlSound::new(mock);
        s.shutdown();
        assert_eq!(s.backend().quit_count, 0);
        assert!(s.backend().closed_devices.is_empty());
    }
}
