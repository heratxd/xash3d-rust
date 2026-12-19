//! Port of `xash3d/engine/client/s_stream.c` (409 lines, sound streaming):
//! background-track (menu music) management, cinematic soundtrack streaming
//! and the raw-sample resampler `S_StreamRawSamples`.
//!
//! Faithfulness notes:
//! - All C globals (`dma`, `s_listener`, `s_bgTrack`, `musicfade`, `s_rawend`,
//!   `s_rawsamples`, `soundtime`, `paintedtime`, `s_musicvolume`, `s_lerping`,
//!   `cl.background`, `cls.key_dest`) are bundled into [`SoundStreamCtx`].
//! - The stream backend (`FS_OpenStream`/`FS_ReadStream`/`FS_SetStreamPos`/
//!   `FS_GetStreamPos`/`FS_FreeStream`/`FS_StreamInfo` from soundlib) is the
//!   local [`Decoder`] trait; stream *opening by name* is an `&dyn Fn`
//!   opener passed by the caller (the C `FS_OpenStream` fallback chain
//!   `media/<name>` then bare `<name>` is preserved in the port).
//! - Buffer-management logic is REAL: gating checks, `s_rawend` bookkeeping,
//!   fileBytes/fileSamples clamping to the `MAX_RAW_SAMPLES`-byte raw buffer,
//!   EOF loop/stop branches, and the full resampler (8/16-bit, mono/stereo,
//!   optional lerping) including C quirks (see [`SoundStreamCtx::s_stream_raw_samples`]).
//! - Concrete codec decoders: [`WavDecoder`] is a real RIFF/WAVE/fmt/data
//!   parser + PCM reader (`Stream_OpenWAV`/`Stream_ReadWAV`/...);
//!   [`Mp3Decoder`] is a concrete adapter over the sibling libmpg crates
//!   (`w3_b061` glue: `create_decoder`/`feed_mpeg_header`/
//!   `feed_mpeg_stream`/`get_stream_pos`/`set_stream_pos`, on
//!   `w3_b063::DriverCore`-fed `w3_b063::NeutralBackend`) with the C
//!   `Stream_ReadMPG` temp-buffer bookkeeping (`temp`/`buffsize`/`pos`);
//!   [`OggDecoder`] has no backend in this C tree and is neutral
//!   (`open` -> `None`, `read` -> 0, `set_pos`/`get_pos` -> -1). Their state
//!   mirrors `stream_t` (`soundlib.h`) field-for-field.
//!
//! Local minimal types marked `dedup` must be merged with the owning types
//! at integration: [`WavData`] (`wavdata_t`, common.h), [`PortableSamplepair`]
//! (sound.h), [`ListenerState`] (`listener_t`, sound.h), [`MusicFade`]
//! (`musicfade_t`, sound.h), [`StreamState`]/[`StreamFormat`] (`stream_t`/
//! `streamfmt_t`, soundlib.h), [`KeyDest`] (`keydest_t`, common.h), aliases
//! `byte`/`word`/`fs_offset_t` and [`bound_f32`] (mathlib.h).

// ---------------------------------------------------------------------------
// Minimal types (dedup)
// ---------------------------------------------------------------------------

/// `byte` (xash3d_types.h, dedup).
pub type byte = u8;
/// `word` (libmpg/mpg123.h & types, dedup): C `unsigned short`.
pub type word = u16;
/// `fs_offset_t` (common.h, dedup): C `off_t`.
pub type fs_offset_t = i64;

/// `portable_samplepair_t` (sound.h, dedup).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PortableSamplepair {
    pub left: i32,
    pub right: i32,
}

/// `SOUND_11k` (sound.h, dedup).
pub const SOUND_11K: i32 = 11025;
/// `SOUND_16k` (sound.h, dedup).
pub const SOUND_16K: i32 = 16000;
/// `SOUND_22k` (sound.h, dedup).
pub const SOUND_22K: i32 = 22050;
/// `SOUND_32k` (sound.h, dedup).
pub const SOUND_32K: i32 = 32000;
/// `SOUND_44k` (sound.h, dedup).
pub const SOUND_44K: i32 = 44100;
/// `SOUND_DMA_SPEED` (sound.h, dedup): hardware playback rate = 44k.
pub const SOUND_DMA_SPEED: i32 = SOUND_44K;

/// `MAX_RAW_SAMPLES` (sound.h, dedup).
pub const MAX_RAW_SAMPLES: i32 = 8192;
/// `MAX_STRING` (common.h, dedup): size of C `string` arrays incl. NUL.
pub const MAX_STRING: usize = 256;
/// `OUTBUF_SIZE` (soundlib.h, dedup): mpeg decoder temp buffer, "don't change!"
pub const OUTBUF_SIZE: usize = 8192;

/// `SOUND_LOOPED` (common.h `wavdata_t.flags`, dedup): `BIT(0)`.
pub const SOUND_LOOPED: u32 = 1 << 0;
/// `SOUND_STREAM` (common.h `wavdata_t.flags`, dedup): `BIT(1)`, streaminfo.
pub const SOUND_STREAM: u32 = 1 << 1;

/// `WF_PCMDATA` (common.h `sndformat_t`, dedup).
pub const WF_PCMDATA: i32 = 1;
/// `WF_MPGDATA` (common.h `sndformat_t`, dedup).
pub const WF_MPGDATA: i32 = 2;
/// `FRAME_SIZE` (snd_mp3.c, dedup): compressed chunk fed to libmpg at once.
pub const MPG_FRAME_SIZE: usize = 32768;

/// `bound(low, num, high)` from mathlib.h (dedup), exact macro form:
/// `boundmin(boundmax(num, high), low)` with
/// `boundmax(num,high) = num < high ? num : high`,
/// `boundmin(num,low) = num >= low ? num : low`.
/// (NaN therefore collapses to `high`, unlike `f32::clamp`.)
pub fn bound_f32(low: f32, num: f32, high: f32) -> f32 {
    let num = if num < high { num } else { high };
    if num >= low { num } else { low }
}

/// `keydest_t` (common.h, dedup).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeyDest {
    /// `key_console` = 0.
    #[default]
    Console = 0,
    /// `key_game` = 1.
    Game = 1,
    /// `key_menu` = 2.
    Menu = 2,
    /// `key_message` = 3.
    Message = 3,
}

/// `wavdata_t` (common.h, dedup). Field order/types as in C; the C
/// `byte *buffer` is `Option<Vec<u8>>` (integrator maps to the real type).
/// `type` field renamed `type_` (Rust keyword).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WavData {
    pub rate: u16,
    pub width: u8,
    pub channels: u8,
    pub loop_start: i32,
    pub samples: i32,
    pub type_: u32,
    pub flags: u32,
    pub buffer: Option<Vec<u8>>,
    pub size: usize,
}

/// Result shape of `FS_StreamInfo` (common.h/snd_main.c, dedup): always a
/// `wavdata_t` with `loopStart=-1`, `flags=SOUND_STREAM`, `samples=0`,
/// `buffer=NULL`, and rate/width/channels/type/size copied from the stream.
pub type StreamInfo = WavData;

/// `listener_t` (sound.h, dedup) — only the fields `s_stream.c` touches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ListenerState {
    pub lerping: bool,
    pub streaming: bool,
    pub stream_paused: bool,
    pub paused: bool,
    pub inmenu: bool,
}

/// `musicfade_t` (sound.h, dedup): only `percent` exists in C.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MusicFade {
    pub percent: f32,
}

// ---------------------------------------------------------------------------
// Stream shapes (soundlib.h, dedup) + Decoder trait (codec boundary)
// ---------------------------------------------------------------------------

/// Which codec a [`StreamFormat`] entry selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamKind {
    Mp3,
    Wav,
    Ogg,
}

/// `streamfmt_t` (soundlib.h, dedup) minus the C function pointers
/// (selected by [`StreamKind`] instead): `formatstring`, `ext`, ops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamFormat {
    pub formatstring: &'static str,
    pub ext: &'static str,
    pub kind: StreamKind,
}

/// `stream_game[]` (snd_utils.c) — mp3 first, then wav, both `"%s%s.%s"`.
/// The `ogg` entry is NOT present in this tree's `stream_game`; it is kept
/// here so the integrator can register an OGG backend (see SUMMARY NEEDS).
pub const STREAM_FORMATS: [StreamFormat; 3] = [
    StreamFormat { formatstring: "%s%s.%s", ext: "mp3", kind: StreamKind::Mp3 },
    StreamFormat { formatstring: "%s%s.%s", ext: "wav", kind: StreamKind::Wav },
    StreamFormat { formatstring: "%s%s.%s", ext: "ogg", kind: StreamKind::Ogg },
];

/// `stream_t` (soundlib.h, dedup) state — the "stream entry shape".
/// C `file_t *file` and `void *ptr` (internal decoder state) are dropped:
/// the decoder state lives in the concrete [`Decoder`] impl; `format`
/// becomes a `&'static StreamFormat`.
#[derive(Debug, Clone, PartialEq)]
pub struct StreamState {
    pub format: Option<&'static StreamFormat>,
    pub width: i32,
    pub rate: i32,
    pub channels: i32,
    pub type_: i32,
    pub size: usize,
    pub pos: i32,
    /// C `char temp[OUTBUF_SIZE]` — mpeg decoder scratch ("don't change!").
    pub temp: [u8; OUTBUF_SIZE],
    pub buffsize: i32,
    pub timejump: bool,
}

impl Default for StreamState {
    fn default() -> Self {
        StreamState {
            format: None,
            width: 0,
            rate: 0,
            channels: 0,
            type_: 0,
            size: 0,
            pos: 0,
            temp: [0; OUTBUF_SIZE],
            buffsize: 0,
            timejump: false,
        }
    }
}

impl StreamState {
    /// `FS_StreamInfo` (snd_main.c) body over a stream entry.
    pub fn stream_info(&self) -> StreamInfo {
        WavData {
            rate: self.rate as u16,
            width: self.width as u8,
            channels: self.channels as u8,
            loop_start: -1,
            samples: 0,
            type_: self.type_ as u32,
            flags: SOUND_STREAM,
            buffer: None,
            size: self.size,
        }
    }
}

/// Codec/stream backend behind `FS_*Stream*` (soundlib). This is the local
/// boundary the integrator wires to the real MP3/WAV/OGG backends
/// (`Stream_OpenMPG`/`Stream_ReadMPG`/..., `Stream_OpenWAV`/..., and an
/// OGG backend which does not exist in this tree yet).
pub trait Decoder {
    /// Stream parameters in `wavdata_t` shape (`FS_StreamInfo`).
    fn info(&self) -> StreamInfo;
    /// `FS_ReadStream`: decode up to `buf.len()` bytes of PCM into `buf`,
    /// return bytes written (0 = EOF).
    fn read(&mut self, buf: &mut [u8]) -> usize;
    /// `FS_SetStreamPos`: seek (bytes); returns new position or -1.
    fn set_pos(&mut self, newpos: i32) -> i32;
    /// `FS_GetStreamPos`: current position (bytes) or -1.
    fn get_pos(&self) -> i32;
}

/// Opens a stream by path (`FS_OpenStream`): `media/<name>` is tried by the
/// caller first, then the bare name, exactly as in C.
pub type StreamOpener<'a> = &'a dyn Fn(&str) -> Option<Box<dyn Decoder>>;

/// Concrete libmpg stack used by [`Mp3Decoder`]: `w3_b061` glue
/// (`Decoder`/`DriverCore`) over the `w3_b063` driver backend.
pub type Mp3Inner = w3_b061::Decoder<w3_b061::DriverCore<w3_b063::NeutralBackend>>;

/// MP3 stream entry (`stream_t` + libmpg decoder state): concrete adapter
/// over the sibling libmpg crates (`Stream_OpenMPG`/`Stream_ReadMPG`/
/// `Stream_SetPosMPG`/`Stream_GetPosMPG`/`Stream_FreeMPG`, snd_mp3.c;
/// `feed_mpeg_header` sets width=2 (16-bit PCM), rate/channels from header).
///
/// The compressed bytes are held whole (`data`, the in-memory equivalent of
/// the C `file_t*`) and fed in [`MPG_FRAME_SIZE`] chunks — the feed path of
/// `Sound_LoadMPG`, through `w3_b061::{create_decoder,feed_mpeg_header,
/// feed_mpeg_stream}` instead of the C `open_mpeg_stream` handle path.
/// `state.temp`/`state.buffsize`/`state.pos` keep the exact
/// `Stream_ReadMPG` bookkeeping: `pos` = decoded bytes left in `temp`,
/// `buffsize` = bytes of `temp` already handed out. `get_pos`/`set_pos`
/// delegate `mpg123_tell`/`mpg123_seek` (sample units, as in C glue).
/// A decoder assembled by hand (`inner == None`) is neutral:
/// `read` -> 0, `set_pos`/`get_pos` -> -1. NOTE: with the siblings'
/// current backend (`w3_b063::NeutralBackend` trait defaults: no
/// reader/parse/layer yet) `feed_mpeg_header` fails and `open` returns
/// `None` fail-closed; the adapter itself is complete glue and starts
/// decoding unchanged once that backend gains a real reader/parse.
pub struct Mp3Decoder {
    pub state: StreamState,
    /// Live libmpg glue decoder; `None` for a hand-built neutral entry.
    pub inner: Option<Mp3Inner>,
    /// Whole compressed input, fed chunk-wise (`feed_pos` = next offset).
    pub data: Vec<u8>,
    /// Next unfed offset into `data` (C: the `file_t*` read cursor).
    pub feed_pos: usize,
    /// Cached `mpg123_tell` (samples), refreshed after every decode/seek:
    /// `w3_b061::get_stream_pos` needs `&mut`, the [`Decoder`] getter only
    /// has `&self`. -1 while no libmpg handle is live.
    pub last_tell: i32,
}

impl Default for Mp3Decoder {
    fn default() -> Self {
        Mp3Decoder { state: StreamState::default(), inner: None, data: Vec::new(), feed_pos: 0, last_tell: -1 }
    }
}

impl Mp3Decoder {
    /// Hand-built entry over a bare `stream_t` shape (neutral: no libmpg
    /// handle until [`Mp3Decoder::open`]/[`Mp3Decoder::from_data`]).
    pub fn new(state: StreamState) -> Self {
        Mp3Decoder { state, inner: None, data: Vec::new(), feed_pos: 0, last_tell: -1 }
    }

    /// `Stream_OpenMPG(filename)`: read the file (`FS_Open` equivalent),
    /// create the libmpg decoder, parse the header chunk.
    pub fn open(filename: &str) -> Option<Box<dyn Decoder>> {
        let data = std::fs::read(filename).ok()?;
        Self::from_data(data)
    }

    /// Same open logic over in-memory compressed bytes.
    pub fn from_data(data: Vec<u8>) -> Option<Box<dyn Decoder>> {
        if data.is_empty() {
            return None;
        }
        let mut err = 0i32;
        let mut mpg = w3_b061::create_decoder(
            w3_b061::DriverCore::new(w3_b063::TodoBackend), // = NeutralBackend alias type
            Some(&mut err),
        )?;
        let first_len = data.len().min(MPG_FRAME_SIZE);
        let mut sc = w3_b061::WavInfo::default();
        if w3_b061::feed_mpeg_header(&mut mpg, &data[..first_len], data.len() as i64, &mut sc) == 0 {
            w3_b061::close_decoder(mpg); // C: close_decoder on failure
            return None;
        }
        let mut state = StreamState::default();
        state.format = Some(&STREAM_FORMATS[0]);
        state.width = 2; // always 16-bit PCM
        state.rate = sc.rate;
        state.channels = sc.channels;
        state.type_ = WF_MPGDATA;
        state.buffsize = 0;
        state.pos = 0;
        let last_tell = w3_b061::get_stream_pos(&mut mpg);
        Some(Box::new(Mp3Decoder { state, inner: Some(mpg), data, feed_pos: first_len, last_tell }))
    }
}

impl Drop for Mp3Decoder {
    /// `Stream_FreeMPG`: close the libmpg decoder (delete+exit) if live.
    fn drop(&mut self) {
        if let Some(mpg) = self.inner.take() {
            w3_b061::close_decoder(mpg);
        }
    }
}

impl Decoder for Mp3Decoder {
    fn info(&self) -> StreamInfo {
        self.state.stream_info()
    }
    fn read(&mut self, buf: &mut [u8]) -> usize {
        if buf.is_empty() || self.inner.is_none() {
            return 0;
        }
        let Mp3Decoder { state, inner, data, feed_pos, last_tell } = self;
        let mpg = inner.as_mut().unwrap();
        let need = buf.len();
        let mut written: usize = 0;
        loop {
            if state.buffsize == 0 {
                // Refill `temp`: drain first (C Sound_LoadMPG NULL-feed),
                // then feed chunks until one yields MP3_OK PCM. Refill
                // failure ends the stream: C Stream_ReadMPG breaks the
                // loop and returns 0 even mid-buffer (quirk preserved).
                let mut outsize: usize = 0;
                let mut ret = w3_b061::feed_mpeg_stream(mpg, None, &mut state.temp, &mut outsize);
                while ret != w3_b061::MP3_OK || outsize == 0 {
                    if *feed_pos >= data.len() {
                        state.pos = 0;
                        return 0;
                    }
                    let end = (*feed_pos + MPG_FRAME_SIZE).min(data.len());
                    ret = w3_b061::feed_mpeg_stream(
                        mpg,
                        Some(&data[*feed_pos..end]),
                        &mut state.temp,
                        &mut outsize,
                    );
                    *feed_pos = end;
                    if ret != w3_b061::MP3_OK {
                        if *feed_pos >= data.len() {
                            state.pos = 0;
                            return 0;
                        }
                        outsize = 0;
                    }
                }
                state.pos = outsize as i32;
                *last_tell = w3_b061::get_stream_pos(mpg);
            }
            // Copy from temp[buffsize..] (C memcpy + pos/buffsize update).
            let avail = state.pos.max(0) as usize;
            let take = avail.min(need - written).min(state.temp.len().saturating_sub(state.buffsize.max(0) as usize));
            if take == 0 {
                state.buffsize = 0;
                state.pos = 0;
                return written;
            }
            let off = state.buffsize.max(0) as usize;
            buf[written..written + take].copy_from_slice(&state.temp[off..off + take]);
            written += take;
            state.pos -= take as i32;
            state.buffsize += take as i32;
            if written >= need {
                return written;
            }
            state.buffsize = 0; // no bytes remaining in this temp chunk
        }
    }
    fn set_pos(&mut self, newpos: i32) -> i32 {
        let Some(mpg) = self.inner.as_mut() else { return -1 };
        // Stream_SetPosMPG: seek != -1 flushes the temp buffer.
        let r = w3_b061::set_stream_pos(mpg, newpos);
        if r != -1 {
            self.last_tell = r;
            self.state.buffsize = 0;
            self.state.pos = 0;
            // Fed chunks are stale after a seek in feed mode: drain only,
            // never feed wrong-context bytes (fail-closed reads -> EOF).
            self.feed_pos = self.data.len();
        }
        r
    }
    fn get_pos(&self) -> i32 {
        // Cached mpg123_tell (see `last_tell`); -1 without a live handle.
        if self.inner.is_some() { self.last_tell } else { -1 }
    }
}

/// OGG/Vorbis stream entry — neutral (no backend). There is no OGG
/// backend in this C tree (`stream_game` in snd_utils.c registers only
/// mp3+wav) and no sibling OGG decoder fits this trait, so every
/// operation fails closed instead of panicking: `open` -> `None`
/// (even for an existing file — `FS_OpenStream` then tries the next
/// format / reports not-opened, exactly its NULL path), `read` -> 0
/// (EOF), `set_pos`/`get_pos` -> -1 (the trait's error codes). `info`
/// still reflects `state` like the other entries. Kept so the third
/// `STREAM_FORMATS` slot has a decoder shape for a future backend.
pub struct OggDecoder {
    pub state: StreamState,
}

impl Default for OggDecoder {
    fn default() -> Self {
        OggDecoder { state: StreamState::default() }
    }
}

impl OggDecoder {
    /// OGG open — neutral: no backend in the C tree, always `None`.
    pub fn open(_filename: &str) -> Option<Box<dyn Decoder>> {
        None
    }
    /// Hand-built entry over a bare `stream_t` shape (neutral methods).
    pub fn new(state: StreamState) -> Self {
        OggDecoder { state }
    }
}

impl Decoder for OggDecoder {
    fn info(&self) -> StreamInfo {
        self.state.stream_info()
    }
    fn read(&mut self, _buf: &mut [u8]) -> usize {
        0
    }
    fn set_pos(&mut self, _newpos: i32) -> i32 {
        -1
    }
    fn get_pos(&self) -> i32 {
        -1
    }
}

/// `StreamFindNextChunk` (snd_wav.c) over a byte slice: walk chunks from
/// `start`, return the offset of the first chunk named `name`
/// (4-byte id at the returned offset, little-endian length at +4).
/// Negative/huge lengths and running off the end -> `None` (C: false).
fn wav_find_chunk(bytes: &[u8], name: &[u8; 4], mut pos: usize) -> Option<usize> {
    loop {
        if pos + 8 > bytes.len() {
            return None;
        }
        let len = i32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().ok()?);
        if len < 0 {
            return None;
        }
        let next = pos.checked_add(8)?.checked_add(((len as usize) + 1) & !1)?;
        if bytes[pos..pos + 4] == *name {
            return Some(pos);
        }
        pos = next;
    }
}

/// WAV stream entry (`stream_t` + held PCM): real port of
/// `Stream_OpenWAV`/`Stream_ReadWAV`/`Stream_SetPosWAV`/
/// `Stream_GetPosWAV` (snd_wav.c). The whole file is read by `open`
/// (the `file_t*` equivalent) and only the `data` chunk is kept
/// (`pcm`); `state.buffsize` = header length = data-chunk payload
/// offset, `state.pos` = position inside the PCM data without the
/// header, `state.size` = PCM bytes (`(len/width/channels)*frame`,
/// as in C). Deviation: the C stream WAVE check reads the RIFF
/// chunk-length field and compares it with "WAVE" (a bug — it can
/// only pass by accident); the intended check from `Sound_LoadWAV`
/// (bytes at RIFF+8 == "WAVE") is used instead. Supported shapes are
/// the `Sound_LoadWAV` ones: PCM fmt=1, mono/stereo, 8/16-bit.
pub struct WavDecoder {
    pub state: StreamState,
    /// `data`-chunk payload (`size` bytes, frame-aligned).
    pub pcm: Vec<u8>,
}

impl Default for WavDecoder {
    fn default() -> Self {
        WavDecoder { state: StreamState::default(), pcm: Vec::new() }
    }
}

impl WavDecoder {
    /// Hand-built entry over a bare `stream_t` shape (empty PCM: reads EOF).
    pub fn new(state: StreamState) -> Self {
        WavDecoder { state, pcm: Vec::new() }
    }

    /// `Stream_OpenWAV(filename)`: read the file (`FS_Open` equivalent),
    /// then [`WavDecoder::from_data`].
    pub fn open(filename: &str) -> Option<Box<dyn Decoder>> {
        let data = std::fs::read(filename).ok()?;
        Self::from_data(data)
    }

    /// Parse RIFF/WAVE/fmt/data over in-memory file bytes.
    pub fn from_data(mut data: Vec<u8>) -> Option<Box<dyn Decoder>> {
        let riff = wav_find_chunk(&data, b"RIFF", 0)?;
        if data.get(riff + 8..riff + 12) != Some(b"WAVE".as_slice()) {
            return None;
        }
        let chunks_from = riff + 12;
        let fmt = wav_find_chunk(&data, b"fmt ", chunks_from)?;
        // fmt payload: format u16, channels u16, rate u32, (skip 6), bits u16.
        let u16_at = |off: usize| -> Option<u16> {
            Some(u16::from_le_bytes(data.get(off..off + 2)?.try_into().ok()?))
        };
        if u16_at(fmt + 8)? != 1 {
            return None; // PCM only (Stream_OpenWAV rejects fmt != 1)
        }
        let channels = u16_at(fmt + 10)? as i32;
        let rate = u32::from_le_bytes(data.get(fmt + 12..fmt + 16)?.try_into().ok()?);
        let width = (u16_at(fmt + 22)? / 8) as i32;
        if !(channels == 1 || channels == 2) || !(width == 1 || width == 2) || rate == 0 || rate > i32::MAX as u32 {
            return None;
        }
        let data_pos = wav_find_chunk(&data, b"data", chunks_from)?;
        let chunk_len = i32::from_le_bytes(data.get(data_pos + 4..data_pos + 8)?.try_into().ok()?);
        if chunk_len < 0 {
            return None;
        }
        let data_start = data_pos + 8;
        let frame = (width * channels) as usize;
        let frames = chunk_len as usize / frame;
        let declared = frames * frame;
        let avail = data.len().saturating_sub(data_start) / frame * frame;
        let take = declared.min(avail);
        // Keep only the payload: drop the header, cut to `size` bytes.
        data.drain(..data_start);
        data.truncate(take);
        let mut state = StreamState::default();
        state.format = Some(&STREAM_FORMATS[1]);
        state.width = width;
        state.rate = rate as i32;
        state.channels = channels;
        state.type_ = WF_PCMDATA;
        state.size = take;
        state.buffsize = data_start as i32; // header length (C: FS_Tell)
        state.pos = 0;
        Some(Box::new(WavDecoder { state, pcm: data }))
    }
}

impl Decoder for WavDecoder {
    fn info(&self) -> StreamInfo {
        self.state.stream_info()
    }
    fn read(&mut self, buf: &mut [u8]) -> usize {
        // Stream_ReadWAV: remaining = size - pos; clamp, copy, advance pos.
        let pos = self.state.pos.max(0) as usize;
        let remaining = (self.state.size as i64 - self.state.pos.max(0) as i64).max(0) as usize;
        let avail = self.pcm.len().saturating_sub(pos);
        let n = buf.len().min(remaining).min(avail);
        if n == 0 {
            return 0;
        }
        buf[..n].copy_from_slice(&self.pcm[pos..pos + n]);
        self.state.pos += n as i32;
        n
    }
    fn set_pos(&mut self, newpos: i32) -> i32 {
        // Stream_SetPosWAV seeks to buffsize+newpos; negative is invalid
        // here (returns the trait's -1 error instead of seeking backwards).
        if newpos < 0 {
            return -1;
        }
        self.state.pos = newpos;
        newpos
    }
    fn get_pos(&self) -> i32 {
        self.state.pos
    }
}

/// Cinematic soundtrack source behind `SCR_GetMovieInfo` /
/// `SCR_GetAudioChunk` (cl_video.c, dedup).
pub trait MovieAudio {
    fn movie_info(&self) -> StreamInfo;
    /// Returns bytes written into `buf` (0 = no more samples this frame).
    fn audio_chunk(&mut self, buf: &mut [u8]) -> usize;
}

/// `bg_track_t` (sound.h, dedup): C `string current/loopName` (256 bytes
/// incl. NUL) become `String` truncated to 255 bytes; `stream_t *stream`
/// becomes the [`Decoder`] trait object; `int source` is [`KeyDest`].
pub struct BgTrack {
    pub current: String,
    pub loop_name: String,
    pub stream: Option<Box<dyn Decoder>>,
    pub source: KeyDest,
}

impl Default for BgTrack {
    fn default() -> Self {
        // `Q_memset(&s_bgTrack, 0, ...)` — source 0 == key_console.
        BgTrack { current: String::new(), loop_name: String::new(), stream: None, source: KeyDest::Console }
    }
}

/// Copy like `Q_strncpy(dst, src, sizeof dst)`: at most `MAX_STRING-1`
/// bytes, cut on a char boundary (C cuts mid-byte; names are ASCII paths).
fn copy_c_string(src: &str) -> String {
    let max = MAX_STRING - 1;
    if src.len() <= max {
        src.to_string()
    } else {
        let mut end = max;
        while !src.is_char_boundary(end) {
            end -= 1;
        }
        src[..end].to_string()
    }
}

/// `*track == '*'` check from `S_StartBackgroundTrack`: a leading `*`
/// (or NULL) means "no track".
fn none_if_star(track: Option<&str>) -> Option<&str> {
    match track {
        Some(s) if !s.starts_with('*') => Some(s),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Context: the C globals of s_stream.c, bundled
// ---------------------------------------------------------------------------

/// All `s_stream.c` file-scope / extern state, bundled for testability.
/// `s_rawsamples` is boxed (8192 pairs = 64 KiB in C BSS).
pub struct SoundStreamCtx {
    /// `dma.initialized`.
    pub dma_initialized: bool,
    /// `s_listener`.
    pub listener: ListenerState,
    /// `s_bgTrack`.
    pub bg_track: BgTrack,
    /// `musicfade` (controlled by game dlls).
    pub musicfade: MusicFade,
    /// `s_rawsamples[MAX_RAW_SAMPLES]` ring buffer.
    pub s_rawsamples: Box<[PortableSamplepair; MAX_RAW_SAMPLES as usize]>,
    /// `s_rawend` — write cursor (not masked; masked at store time).
    pub s_rawend: i32,
    /// `soundtime` (extern).
    pub soundtime: i32,
    /// `paintedtime` (extern).
    pub paintedtime: i32,
    /// `s_musicvolume->value`.
    pub musicvolume: f32,
    /// `s_lerping->integer`.
    pub lerping_cvar: i32,
    /// `cl.background`.
    pub cl_background: bool,
    /// `cls.key_dest`.
    pub key_dest: KeyDest,
}

impl Default for SoundStreamCtx {
    fn default() -> Self {
        SoundStreamCtx {
            dma_initialized: false,
            listener: ListenerState::default(),
            bg_track: BgTrack::default(),
            musicfade: MusicFade::default(),
            s_rawsamples: Box::new([PortableSamplepair::default(); MAX_RAW_SAMPLES as usize]),
            s_rawend: 0,
            soundtime: 0,
            paintedtime: 0,
            musicvolume: 0.0,
            lerping_cvar: 0,
            cl_background: false,
            key_dest: KeyDest::Console,
        }
    }
}

impl SoundStreamCtx {
    /// `S_PrintBackgroundTrackState` — returns the exact `Msg()` text
    /// (empty when neither track is set) instead of printing.
    pub fn s_print_background_track_state(&self) -> String {
        let cur = &self.bg_track.current;
        let loop_name = &self.bg_track.loop_name;
        if !cur.is_empty() && !loop_name.is_empty() {
            format!("BackgroundTrack: intro {}, loop {}\n", cur, loop_name)
        } else if !cur.is_empty() {
            format!("BackgroundTrack: {}\n", cur)
        } else if !loop_name.is_empty() {
            format!("BackgroundTrack: {} [loop]\n", loop_name)
        } else {
            String::new()
        }
    }

    /// `S_CheckLerpingState`: lerping is enabled only for streams at or
    /// above the DMA rate, and only when the `s_lerping` cvar is on.
    pub fn s_check_lerping_state(&mut self) {
        self.listener.lerping = false;
        let Some(stream) = self.bg_track.stream.as_ref() else { return };
        let info = stream.info();
        if (info.rate as f32 / SOUND_DMA_SPEED as f32) >= 1.0 {
            self.listener.lerping = self.lerping_cvar != 0;
        }
    }

    /// `S_FadeMusicVolume`: `musicfade.percent = bound(0, fadePercent, 100)`.
    pub fn s_fade_music_volume(&mut self, fade_percent: f32) {
        self.musicfade.percent = bound_f32(0.0, fade_percent, 100.0);
    }

    /// `S_GetMusicVolume`: fade only applies outside the menu;
    /// `scale = 1 - bound(0, percent/100, 1)`.
    pub fn s_get_music_volume(&self) -> f32 {
        let mut scale = 1.0f32;
        if !self.listener.inmenu && self.musicfade.percent != 0.0 {
            scale = bound_f32(0.0, self.musicfade.percent / 100.0, 1.0);
            scale = 1.0 - scale;
        }
        self.musicvolume * scale
    }

    /// `S_StartBackgroundTrack`. `opener` plays the role of
    /// `FS_OpenStream` (called with `media/<intro>`, then bare `<intro>`).
    /// C quirks preserved: previous track is stopped first; a `*`-prefixed
    /// or empty name means "no track"; `current` is recorded even when the
    /// open fails; `musicfade` is cleared; `source` snapshots `key_dest`.
    pub fn s_start_background_track(
        &mut self,
        intro_track: Option<&str>,
        main_track: Option<&str>,
        position: i32,
        opener: StreamOpener,
    ) {
        self.s_stop_background_track();

        if !self.dma_initialized {
            return;
        }

        let intro = none_if_star(intro_track);
        let main = none_if_star(main_track);

        if intro.map_or(true, str::is_empty) && main.map_or(true, str::is_empty) {
            return;
        }

        let intro = match intro {
            Some(s) => s,
            None => main.unwrap_or(""),
        };
        if intro.is_empty() {
            return;
        }

        self.bg_track.loop_name = match main {
            Some(s) if !s.is_empty() => copy_c_string(s),
            _ => String::new(),
        };

        // HACKHACK: try media/ first, then bare name (e.g. mp3 outside media/).
        self.bg_track.stream = opener(&format!("media/{}", intro)).or_else(|| opener(intro));

        self.bg_track.current = copy_c_string(intro);
        self.musicfade = MusicFade::default(); // clear any soundfade
        self.bg_track.source = self.key_dest;

        if position != 0 {
            if let Some(stream) = self.bg_track.stream.as_mut() {
                stream.set_pos(position);
            }
        }

        self.s_check_lerping_state();
    }

    /// `S_StopBackgroundTrack`. Faithful quirks: `stream_paused` is cleared
    /// even when DMA is off, but the track itself is only cleared when DMA
    /// is initialized AND a stream exists (otherwise it survives).
    pub fn s_stop_background_track(&mut self) {
        self.listener.stream_paused = false;

        if !self.dma_initialized {
            return;
        }
        if self.bg_track.stream.is_none() {
            return;
        }

        self.bg_track.stream = None;
        self.bg_track.current.clear();
        self.bg_track.loop_name.clear();
        self.bg_track.source = KeyDest::Console; // memset -> 0
        self.musicfade = MusicFade::default();
        self.listener.lerping = false;
        self.s_rawend = 0;
    }

    /// `S_StreamSetPause`: `s_listener.stream_paused = pause`.
    pub fn s_stream_set_pause(&mut self, pause: bool) {
        self.listener.stream_paused = pause;
    }

    /// `S_StreamGetCurrentState` (save/restore). Empty names report `"*"`.
    pub fn s_stream_get_current_state(
        &self,
        current_track: Option<&mut String>,
        loop_track: Option<&mut String>,
        position: Option<&mut fs_offset_t>,
    ) -> bool {
        let Some(stream) = self.bg_track.stream.as_ref() else {
            return false; // not active
        };

        if let Some(out) = current_track {
            *out = if self.bg_track.current.is_empty() { "*".to_string() } else { copy_c_string(&self.bg_track.current) };
        }
        if let Some(out) = loop_track {
            *out = if self.bg_track.loop_name.is_empty() { "*".to_string() } else { copy_c_string(&self.bg_track.loop_name) };
        }
        if let Some(out) = position {
            *out = stream.get_pos() as fs_offset_t;
        }
        true
    }

    /// `S_StreamBackgroundTrack`. Fills the raw ring buffer from the
    /// background stream until `s_rawend` reaches `soundtime +
    /// MAX_RAW_SAMPLES`; on EOF it loops (`loopName`) or stops the track.
    /// `opener` is `FS_OpenStream` for the `media/<loop>` reopen.
    ///
    /// Deviation guard: a stream reporting `width*channels == 0` returns
    /// instead of dividing by zero (UB in C).
    pub fn s_stream_background_track(&mut self, opener: StreamOpener) {
        if !self.dma_initialized {
            return;
        }
        if self.bg_track.stream.is_none() {
            return;
        }
        if self.listener.streaming {
            return; // we are playing movie or somewhat
        }

        // don't bother playing anything if musicvolume is 0
        if self.musicvolume == 0.0 || self.listener.paused || self.listener.stream_paused {
            return;
        }

        if !self.cl_background {
            // pause music by source type
            if self.bg_track.source == KeyDest::Game && self.key_dest == KeyDest::Menu {
                return;
            }
            if self.bg_track.source == KeyDest::Menu && self.key_dest != KeyDest::Menu {
                return;
            }
        } else if self.key_dest == KeyDest::Console {
            return;
        }

        let mut raw = [0u8; MAX_RAW_SAMPLES as usize];

        // see how many samples should be copied into the raw buffer
        if self.s_rawend < self.soundtime {
            self.s_rawend = self.soundtime;
        }

        while self.s_rawend < self.soundtime + MAX_RAW_SAMPLES {
            let info = self.bg_track.stream.as_ref().unwrap().info();
            let frame = info.width as i32 * info.channels as i32;
            if frame <= 0 {
                return; // guard: C would divide by zero
            }

            let buffer_samples = MAX_RAW_SAMPLES - (self.s_rawend - self.soundtime);

            // decide how much data needs to be read from the file
            let mut file_samples = (buffer_samples as f32 * (info.rate as f32 / SOUND_DMA_SPEED as f32)) as i32;
            if file_samples <= 1 {
                return; // no more samples need
            }

            // our max buffer size (raw[MAX_RAW_SAMPLES] bytes)
            let mut file_bytes = file_samples * frame;
            if file_bytes > MAX_RAW_SAMPLES {
                file_bytes = MAX_RAW_SAMPLES;
                file_samples = file_bytes / frame;
            }

            // read
            let r = self.bg_track.stream.as_mut().unwrap().read(&mut raw[..file_bytes as usize]) as i32;

            if r < file_bytes {
                file_bytes = r;
                file_samples = r / frame;
            }

            if r > 0 {
                // add to raw buffer
                self.s_stream_raw_samples(file_samples, info.rate as i32, info.width as i32, info.channels as i32, &raw);
            } else {
                // loop
                if !self.bg_track.loop_name.is_empty() {
                    let loop_name = self.bg_track.loop_name.clone();
                    self.bg_track.stream = opener(&format!("media/{}", loop_name)).or_else(|| opener(&loop_name));
                    self.bg_track.current = copy_c_string(&loop_name);
                    if self.bg_track.stream.is_none() {
                        return;
                    }
                    self.s_check_lerping_state();
                } else {
                    self.s_stop_background_track();
                    return;
                }
            }
        }
    }

    /// `S_StartStreaming`: begin streaming movie soundtrack.
    pub fn s_start_streaming(&mut self) {
        if !self.dma_initialized {
            return;
        }
        self.listener.streaming = true;
        self.listener.lerping = false;
    }

    /// `S_StopStreaming`.
    pub fn s_stop_streaming(&mut self) {
        if !self.dma_initialized {
            return;
        }
        self.listener.streaming = false;
        self.listener.lerping = false;
        self.s_rawend = 0;
    }

    /// `S_StreamSoundTrack`: same fill loop as the background track but fed
    /// by a cinematic (`SCR_GetMovieInfo`/`SCR_GetAudioChunk`); EOF breaks
    /// out of the loop for this frame instead of stopping anything.
    pub fn s_stream_sound_track(&mut self, movie: &mut dyn MovieAudio) {
        if !self.dma_initialized {
            return;
        }
        if !self.listener.streaming || self.listener.paused {
            return;
        }

        let mut raw = [0u8; MAX_RAW_SAMPLES as usize];

        if self.s_rawend < self.soundtime {
            self.s_rawend = self.soundtime;
        }

        while self.s_rawend < self.soundtime + MAX_RAW_SAMPLES {
            let info = movie.movie_info();
            let frame = info.width as i32 * info.channels as i32;
            if frame <= 0 {
                return; // guard: C would divide by zero
            }

            let buffer_samples = MAX_RAW_SAMPLES - (self.s_rawend - self.soundtime);

            let mut file_samples = (buffer_samples as f32 * (info.rate as f32 / SOUND_DMA_SPEED as f32)) as i32;
            if file_samples <= 1 {
                return;
            }

            let mut file_bytes = file_samples * frame;
            if file_bytes > MAX_RAW_SAMPLES {
                file_bytes = MAX_RAW_SAMPLES;
                file_samples = file_bytes / frame;
            }

            // read audio stream
            let r = movie.audio_chunk(&mut raw[..file_bytes as usize]) as i32;

            if r < file_bytes {
                file_bytes = r;
                file_samples = r / frame;
            }

            if r > 0 {
                self.s_stream_raw_samples(file_samples, info.rate as i32, info.width as i32, info.channels as i32, &raw);
            } else {
                break; // no more samples for this frame
            }
        }
    }

    /// `S_StreamRawSamples` — resample `samples` frames of `width`-byte
    /// (`width==2` → 16-bit LE, anything else → 8-bit unsigned) mono/stereo
    /// PCM into the `s_rawsamples` ring at DMA rate.
    ///
    /// C quirks preserved:
    /// - `fracstep = rate/dma * 256`, `outcount = samples*dma/rate` (trunc);
    /// - `s_rawend` is bumped to `paintedtime` first, then used as the
    ///   (unmasked) write cursor, masked only for the slot index;
    /// - 8-bit next-sample fallback is the literal `128` (not `128<<8`);
    /// - when lerping: `a + ((b-a) * (samplefrac & 255) >> 8)` with an
    ///   arithmetic shift; mono duplicates left into right.
    ///
    /// Deviation guards (C UB there): `rate <= 0` or `samples <= 0` return
    /// early; out-of-range source reads yield 0 instead of reading past
    /// `data`.
    pub fn s_stream_raw_samples(&mut self, samples: i32, rate: i32, width: i32, channels: i32, data: &[u8]) {
        if rate <= 0 || samples <= 0 {
            return;
        }

        let mut src: i32 = 0;
        let mut samplefrac: i32 = 0;
        let fracstep = ((rate as f64 / SOUND_DMA_SPEED as f64) * 256.0) as i32;
        let outcount = (samples as f64 * SOUND_DMA_SPEED as f64 / rate as f64) as i32;
        let incount = samples * channels;
        let is16 = width == 2;
        let lerping = self.listener.lerping;

        let get8 = |idx: i32| -> i32 {
            if idx >= 0 && (idx as usize) < data.len() { data[idx as usize] as i32 } else { 0 }
        };
        let get16 = |idx: i32| -> i32 {
            let b = idx * 2;
            if b >= 0 && (b as usize) + 1 < data.len() {
                i16::from_le_bytes([data[b as usize], data[b as usize + 1]]) as i32
            } else {
                0
            }
        };
        // TAKE_SAMPLE(s): (a, b) — current frame and next frame, channel s.
        let take = |src: i32, s: i32| -> (i32, i32) {
            if is16 {
                let a = get16(src + s);
                let b = if src < incount - channels { get16(src + channels + s) } else { 0 };
                (a, b)
            } else {
                let a = (get8(src + s) - 128) << 8;
                let b = if src < incount - channels { (get8(src + channels + s) - 128) << 8 } else { 128 };
                (a, b)
            }
        };
        // LERP_SAMPLE.
        let lerp = |a: i32, b: i32, samplefrac: i32| -> i32 {
            if lerping { (((b - a) * (samplefrac & 255)) >> 8) + a } else { a }
        };

        if self.s_rawend < self.paintedtime {
            self.s_rawend = self.paintedtime;
        }

        if channels == 2 {
            for _ in 0..outcount {
                let dst = (self.s_rawend & (MAX_RAW_SAMPLES - 1)) as usize;
                self.s_rawend += 1;
                let (a, b) = take(src, 0);
                self.s_rawsamples[dst].left = lerp(a, b, samplefrac);
                let (a, b) = take(src, 1);
                self.s_rawsamples[dst].right = lerp(a, b, samplefrac);
                samplefrac += fracstep;
                src = (samplefrac >> 8) << 1;
            }
        } else {
            for _ in 0..outcount {
                let dst = (self.s_rawend & (MAX_RAW_SAMPLES - 1)) as usize;
                self.s_rawend += 1;
                let (a, b) = take(src, 0);
                let v = lerp(a, b, samplefrac);
                self.s_rawsamples[dst].left = v;
                self.s_rawsamples[dst].right = v;
                samplefrac += fracstep;
                src = samplefrac >> 8;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// In-memory fake `stream_t`/decoder: serves `data` then EOF(0).
    struct FakeDecoder {
        rate: i32,
        width: i32,
        channels: i32,
        data: Vec<u8>,
        cursor: usize,
        set_pos_calls: Vec<i32>,
        read_calls: usize,
    }

    impl FakeDecoder {
        fn new(rate: i32, width: i32, channels: i32, data: Vec<u8>) -> Self {
            FakeDecoder { rate, width, channels, data, cursor: 0, set_pos_calls: Vec::new(), read_calls: 0 }
        }
        /// 100 stereo 16-bit frames at `rate`, sample i = i in both channels.
        fn frames100(rate: i32) -> Self {
            let mut data = Vec::new();
            for i in 0..100i16 {
                data.extend_from_slice(&i.to_le_bytes());
                data.extend_from_slice(&i.to_le_bytes());
            }
            FakeDecoder::new(rate, 2, 2, data)
        }
    }

    impl Decoder for FakeDecoder {
        fn info(&self) -> StreamInfo {
            StreamInfo {
                rate: self.rate as u16,
                width: self.width as u8,
                channels: self.channels as u8,
                loop_start: -1,
                samples: 0,
                type_: 0,
                flags: SOUND_STREAM,
                buffer: None,
                size: self.data.len(),
            }
        }
        fn read(&mut self, buf: &mut [u8]) -> usize {
            self.read_calls += 1;
            if self.cursor >= self.data.len() {
                return 0;
            }
            let n = buf.len().min(self.data.len() - self.cursor);
            buf[..n].copy_from_slice(&self.data[self.cursor..self.cursor + n]);
            self.cursor += n;
            n
        }
        fn set_pos(&mut self, newpos: i32) -> i32 {
            self.set_pos_calls.push(newpos);
            self.cursor = newpos.max(0) as usize;
            newpos
        }
        fn get_pos(&self) -> i32 {
            self.cursor as i32
        }
    }

    struct FakeMovie {
        rate: i32,
        width: i32,
        channels: i32,
        data: Vec<u8>,
        cursor: usize,
    }

    impl MovieAudio for FakeMovie {
        fn movie_info(&self) -> StreamInfo {
            StreamInfo {
                rate: self.rate as u16,
                width: self.width as u8,
                channels: self.channels as u8,
                loop_start: -1,
                samples: 0,
                type_: 0,
                flags: SOUND_STREAM,
                buffer: None,
                size: self.data.len(),
            }
        }
        fn audio_chunk(&mut self, buf: &mut [u8]) -> usize {
            if self.cursor >= self.data.len() {
                return 0;
            }
            let n = buf.len().min(self.data.len() - self.cursor);
            buf[..n].copy_from_slice(&self.data[self.cursor..self.cursor + n]);
            self.cursor += n;
            n
        }
    }

    fn ctx() -> SoundStreamCtx {
        let mut c = SoundStreamCtx::default();
        c.dma_initialized = true;
        c.musicvolume = 1.0;
        c
    }

    #[test]
    fn fade_and_music_volume() {
        let mut c = ctx();
        c.s_fade_music_volume(150.0);
        assert_eq!(c.musicfade.percent, 100.0);
        c.s_fade_music_volume(-5.0);
        assert_eq!(c.musicfade.percent, 0.0);
        c.s_fade_music_volume(25.0);
        assert_eq!(c.s_get_music_volume(), 0.75);
        c.listener.inmenu = true; // fade ignored in menu
        assert_eq!(c.s_get_music_volume(), 1.0);
        c.musicvolume = 0.5;
        c.listener.inmenu = false;
        assert_eq!(c.s_get_music_volume(), 0.375);
    }

    #[test]
    fn print_track_state() {
        let mut c = ctx();
        assert_eq!(c.s_print_background_track_state(), "");
        c.bg_track.current = "intro.mp3".into();
        assert_eq!(c.s_print_background_track_state(), "BackgroundTrack: intro.mp3\n");
        c.bg_track.loop_name = "loop.mp3".into();
        assert_eq!(c.s_print_background_track_state(), "BackgroundTrack: intro intro.mp3, loop loop.mp3\n");
        c.bg_track.current.clear();
        assert_eq!(c.s_print_background_track_state(), "BackgroundTrack: loop.mp3 [loop]\n");
    }

    #[test]
    fn start_track_star_media_fallback_and_position() {
        let mut c = ctx();
        c.key_dest = KeyDest::Game;
        let tried: RefCell<Vec<String>> = RefCell::new(Vec::new());
        let opener = |path: &str| -> Option<Box<dyn Decoder>> {
            tried.borrow_mut().push(path.to_string());
            if path == "intro.mp3" {
                Some(Box::new(FakeDecoder::frames100(SOUND_DMA_SPEED)))
            } else {
                None // media/intro.mp3 misses -> bare-name fallback
            }
        };
        // intro "*" -> falls back to main track
        c.s_start_background_track(Some("*"), Some("intro.mp3"), 1234, &opener);
        assert_eq!(*tried.borrow(), vec!["media/intro.mp3".to_string(), "intro.mp3".to_string()]);
        assert_eq!(c.bg_track.current, "intro.mp3");
        assert_eq!(c.bg_track.loop_name, "intro.mp3");
        assert_eq!(c.bg_track.source, KeyDest::Game);
        assert!(c.bg_track.stream.is_some());
        // set_pos was recorded inside the fake (position restored)
        let mut cur = String::new();
        let mut pos = 0i64;
        assert!(c.s_stream_get_current_state(Some(&mut cur), None, Some(&mut pos)));
        assert_eq!(cur, "intro.mp3");
        assert_eq!(pos, 1234);
    }

    #[test]
    fn start_track_both_empty_and_no_dma() {
        let mut c = ctx();
        let opener = |_p: &str| -> Option<Box<dyn Decoder>> { panic!("must not open") };
        c.s_start_background_track(Some("*"), None, 0, &opener);
        assert!(c.bg_track.stream.is_none());
        c.s_start_background_track(Some(""), Some(""), 0, &opener);
        assert!(c.bg_track.stream.is_none());

        let mut c2 = SoundStreamCtx::default(); // dma off
        c2.s_start_background_track(Some("x.mp3"), None, 0, &opener);
        assert!(c2.bg_track.stream.is_none());
        assert_eq!(c2.bg_track.current, "");
    }

    #[test]
    fn stop_track_clears_and_dma_quirk() {
        let mut c = ctx();
        let opener = |_p: &str| Some(Box::new(FakeDecoder::frames100(SOUND_DMA_SPEED)) as Box<dyn Decoder>);
        c.s_start_background_track(Some("a.mp3"), Some("b.mp3"), 0, &opener);
        c.s_rawend = 42;
        c.listener.stream_paused = true;
        c.s_stop_background_track();
        assert!(c.bg_track.stream.is_none());
        assert_eq!(c.bg_track.current, "");
        assert_eq!(c.s_rawend, 0);
        assert!(!c.listener.stream_paused);

        // DMA off: stop clears stream_paused but keeps the track (C quirk)
        c.s_start_background_track(Some("a.mp3"), None, 0, &opener);
        c.dma_initialized = false;
        c.listener.stream_paused = true;
        c.s_stop_background_track();
        assert!(!c.listener.stream_paused);
        assert!(c.bg_track.stream.is_some());
    }

    #[test]
    fn get_current_state_star_placeholders() {
        let mut c = ctx();
        assert!(!c.s_stream_get_current_state(None, None, None));
        let opener = |_p: &str| Some(Box::new(FakeDecoder::frames100(SOUND_DMA_SPEED)) as Box<dyn Decoder>);
        c.s_start_background_track(Some("only.mp3"), None, 0, &opener);
        let mut cur = String::new();
        let mut lp = String::new();
        assert!(c.s_stream_get_current_state(Some(&mut cur), Some(&mut lp), None));
        assert_eq!(cur, "only.mp3");
        assert_eq!(lp, "*");
    }

    #[test]
    fn lerping_state_by_rate_and_cvar() {
        let mut c = ctx();
        c.lerping_cvar = 1;
        let hi = |_p: &str| Some(Box::new(FakeDecoder::frames100(44100)) as Box<dyn Decoder>);
        c.s_start_background_track(Some("a.mp3"), None, 0, &hi);
        assert!(c.listener.lerping);
        let lo = |_p: &str| Some(Box::new(FakeDecoder::frames100(22050)) as Box<dyn Decoder>);
        c.s_start_background_track(Some("a.mp3"), None, 0, &lo);
        assert!(!c.listener.lerping);
        c.lerping_cvar = 0;
        c.s_start_background_track(Some("a.mp3"), None, 0, &hi);
        assert!(!c.listener.lerping);
    }

    #[test]
    fn background_track_fills_ring_then_eof_stop() {
        let mut c = ctx();
        let opener = |_p: &str| Some(Box::new(FakeDecoder::frames100(SOUND_DMA_SPEED)) as Box<dyn Decoder>);
        c.s_start_background_track(Some("a.mp3"), None, 0, &opener);
        c.s_stream_background_track(&opener);
        assert_eq!(c.s_rawsamples[0].left, 0);
        assert_eq!(c.s_rawsamples[99].right, 99);
        // EOF without loop_name -> track stopped (stop resets s_rawend)
        assert_eq!(c.s_rawend, 0);
        assert!(c.bg_track.stream.is_none());
        assert_eq!(c.bg_track.current, "");
    }

    #[test]
    fn background_track_eof_loops() {
        let mut c = ctx();
        let tried: RefCell<Vec<String>> = RefCell::new(Vec::new());
        let opener = |path: &str| -> Option<Box<dyn Decoder>> {
            tried.borrow_mut().push(path.to_string());
            // 1-frame decoder: first read yields it, next read EOF -> loop
            let mut d = FakeDecoder::new(SOUND_DMA_SPEED, 2, 2, vec![7, 0, 7, 0]);
            d.cursor = 0;
            Some(Box::new(d))
        };
        c.s_start_background_track(Some("intro.mp3"), Some("loop.mp3"), 0, &opener);
        tried.borrow_mut().clear();
        c.s_stream_background_track(&opener);
        // reopened the loop track via media/
        assert!(tried.borrow().iter().any(|p| p == "media/loop.mp3"));
        assert_eq!(c.bg_track.current, "loop.mp3");
        assert!(c.bg_track.stream.is_some());
    }

    #[test]
    fn background_track_gating() {
        let mut c = ctx();
        let opener = |_p: &str| Some(Box::new(FakeDecoder::frames100(SOUND_DMA_SPEED)) as Box<dyn Decoder>);
        c.s_start_background_track(Some("a.mp3"), None, 0, &opener);
        c.key_dest = KeyDest::Game;
        c.bg_track.source = KeyDest::Game;

        c.musicvolume = 0.0;
        c.s_stream_background_track(&opener);
        assert_eq!(c.s_rawend, 0);

        c.musicvolume = 1.0;
        c.listener.paused = true;
        c.s_stream_background_track(&opener);
        assert_eq!(c.s_rawend, 0);
        c.listener.paused = false;

        c.s_stream_set_pause(true);
        c.s_stream_background_track(&opener);
        assert_eq!(c.s_rawend, 0);
        c.s_stream_set_pause(false);

        c.listener.streaming = true; // movie playing
        c.s_stream_background_track(&opener);
        assert_eq!(c.s_rawend, 0);
        c.listener.streaming = false;

        // source=game but now in menu, not background -> paused by source
        c.key_dest = KeyDest::Menu;
        c.s_stream_background_track(&opener);
        assert_eq!(c.s_rawend, 0);
    }

    #[test]
    fn raw_samples_16bit_stereo_passthrough() {
        let mut c = ctx();
        let mut data = Vec::new();
        data.extend_from_slice(&100i16.to_le_bytes());
        data.extend_from_slice(&(-100i16).to_le_bytes());
        data.extend_from_slice(&200i16.to_le_bytes());
        data.extend_from_slice(&(-200i16).to_le_bytes());
        c.s_stream_raw_samples(2, SOUND_DMA_SPEED, 2, 2, &data);
        assert_eq!(c.s_rawend, 2);
        assert_eq!((c.s_rawsamples[0].left, c.s_rawsamples[0].right), (100, -100));
        assert_eq!((c.s_rawsamples[1].left, c.s_rawsamples[1].right), (200, -200));
    }

    #[test]
    fn raw_samples_8bit_mono() {
        let mut c = ctx();
        c.s_stream_raw_samples(3, SOUND_DMA_SPEED, 1, 1, &[128, 255, 0]);
        assert_eq!(c.s_rawsamples[0].left, 0);
        assert_eq!(c.s_rawsamples[1].left, 32512); // (255-128)<<8
        assert_eq!(c.s_rawsamples[2].left, -32768); // (0-128)<<8
        assert_eq!(c.s_rawsamples[1].right, 32512); // mono duplicates
    }

    #[test]
    fn raw_samples_resample_with_lerp() {
        let mut c = ctx();
        c.listener.lerping = true;
        let mut data = Vec::new();
        data.extend_from_slice(&0i16.to_le_bytes());
        data.extend_from_slice(&1000i16.to_le_bytes());
        // 22050 -> 44100: 2 in -> 4 out, midpoint lerped 0 -> 500 -> 1000 -> 500
        c.s_stream_raw_samples(2, SOUND_22K, 2, 1, &data);
        let got: Vec<i32> = (0..4).map(|i| c.s_rawsamples[i].left).collect();
        assert_eq!(got, vec![0, 500, 1000, 500]);
    }

    #[test]
    fn raw_samples_paintedtime_bump_and_ring_wrap() {
        let mut c = ctx();
        c.paintedtime = 5000;
        c.s_rawend = 10;
        c.s_stream_raw_samples(1, SOUND_DMA_SPEED, 2, 1, &42i16.to_le_bytes());
        assert_eq!(c.s_rawend, 5001);
        assert_eq!(c.s_rawsamples[5000].left, 42);
    }

    #[test]
    fn sound_track_streaming() {
        let mut c = ctx();
        let mut movie = FakeMovie { rate: SOUND_DMA_SPEED, width: 2, channels: 2, data: FakeDecoder::frames100(SOUND_DMA_SPEED).data, cursor: 0 };
        // not streaming yet -> no-op
        c.s_stream_sound_track(&mut movie);
        assert_eq!(c.s_rawend, 0);
        c.s_start_streaming();
        assert!(c.listener.streaming);
        c.s_stream_sound_track(&mut movie);
        assert_eq!(c.s_rawend, 100);
        assert_eq!(c.s_rawsamples[42].left, 42);
        c.s_stop_streaming();
        assert!(!c.listener.streaming);
        assert_eq!(c.s_rawend, 0);
    }

    #[test]
    fn stream_entry_shapes() {
        // STREAM_FORMATS mirrors snd_utils.c stream_game (+ ogg slot)
        assert_eq!(STREAM_FORMATS[0].ext, "mp3");
        assert_eq!(STREAM_FORMATS[0].kind, StreamKind::Mp3);
        assert_eq!(STREAM_FORMATS[1].ext, "wav");
        assert_eq!(STREAM_FORMATS[2].ext, "ogg");
        // FS_StreamInfo shape over a stream entry
        let mut st = StreamState::default();
        st.rate = 22050;
        st.width = 2;
        st.channels = 2;
        st.type_ = 1;
        st.size = 12345;
        let info = st.stream_info();
        assert_eq!(info.rate, SOUND_22K as u16);
        assert_eq!(info.loop_start, -1);
        assert_eq!(info.flags, SOUND_STREAM);
        assert_eq!(info.samples, 0);
        assert!(info.buffer.is_none());
        assert_eq!(info.size, 12345);
        assert_eq!(st.temp.len(), OUTBUF_SIZE);
    }

    /// Minimal RIFF/WAVE/fmt/data file (PCM fmt selectable for rejects).
    fn wav_file(rate: u32, channels: u16, bits: u16, payload: &[u8], format: u16) -> Vec<u8> {
        let mut v = Vec::new();
        let riff_size = 4 + (8 + 16) + (8 + payload.len() as u32);
        v.extend_from_slice(b"RIFF");
        v.extend_from_slice(&riff_size.to_le_bytes());
        v.extend_from_slice(b"WAVE");
        v.extend_from_slice(b"fmt ");
        v.extend_from_slice(&16u32.to_le_bytes());
        v.extend_from_slice(&format.to_le_bytes());
        v.extend_from_slice(&channels.to_le_bytes());
        v.extend_from_slice(&rate.to_le_bytes());
        v.extend_from_slice(&(rate * channels as u32 * bits as u32 / 8).to_le_bytes());
        v.extend_from_slice(&(channels * bits / 8).to_le_bytes());
        v.extend_from_slice(&bits.to_le_bytes());
        v.extend_from_slice(b"data");
        v.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        v.extend_from_slice(payload);
        v
    }

    #[test]
    fn wav_decoder_real_read_seek_eof() {
        let mut payload = Vec::new();
        for (l, r) in [(100i16, -100i16), (200, -200)] {
            payload.extend_from_slice(&l.to_le_bytes());
            payload.extend_from_slice(&r.to_le_bytes());
        }
        let mut dec = WavDecoder::from_data(wav_file(44100, 2, 16, &payload, 1)).expect("wav opens");
        let info = dec.info();
        assert_eq!((info.rate, info.width, info.channels, info.type_), (44100, 2, 2, WF_PCMDATA as u32));
        assert_eq!(info.size, payload.len());
        let mut buf = [0u8; 4];
        assert_eq!(dec.read(&mut buf), 4);
        assert_eq!(&buf, &payload[..4]);
        assert_eq!(dec.get_pos(), 4);
        let mut big = [0u8; 64];
        assert_eq!(dec.read(&mut big), 4); // clamped to remaining size (C)
        assert_eq!(&big[..4], &payload[4..]);
        assert_eq!(dec.get_pos(), 8);
        assert_eq!(dec.read(&mut big), 0); // EOF
        assert_eq!(dec.set_pos(-1), -1);
        assert_eq!(dec.get_pos(), 8); // unchanged on failed seek
        assert_eq!(dec.set_pos(0), 0);
        assert_eq!(dec.read(&mut big), 8);
        assert_eq!(&big[..8], &payload[..]);
    }

    #[test]
    fn wav_decoder_rejects_bad_files() {
        let payload = vec![0u8; 8];
        assert!(WavDecoder::from_data(wav_file(44100, 2, 16, &payload, 3)).is_none()); // fmt != PCM
        assert!(WavDecoder::from_data(wav_file(44100, 2, 24, &payload, 1)).is_none()); // width 3
        assert!(WavDecoder::from_data(wav_file(44100, 3, 16, &payload, 1)).is_none()); // channels 3
        assert!(WavDecoder::from_data(b"RIFF".to_vec()).is_none()); // truncated
        let mut not_wave = wav_file(44100, 2, 16, &payload, 1);
        not_wave[8..12].copy_from_slice(b"XXXX");
        assert!(WavDecoder::from_data(not_wave).is_none());
        assert!(WavDecoder::open("/nonexistent/w3b033/nope.wav").is_none());
    }

    #[test]
    fn wav_file_open_and_background_track_integration() {
        let mut payload = Vec::new();
        for i in 0..100i16 {
            payload.extend_from_slice(&i.to_le_bytes());
            payload.extend_from_slice(&i.to_le_bytes());
        }
        let path = std::env::temp_dir().join(format!("w3-b033-wav-test-{}.wav", std::process::id()));
        std::fs::write(&path, wav_file(SOUND_DMA_SPEED as u32, 2, 16, &payload, 1)).unwrap();
        let mut dec = WavDecoder::open(path.to_str().unwrap()).expect("fs wav opens");
        let mut buf = [0u8; 4];
        assert_eq!(dec.read(&mut buf), 4);
        let _ = std::fs::remove_file(&path);

        // Real WAV decoder behind FS_OpenStream fills the raw ring, then
        // EOF (no loop track) stops the background track, as with fakes.
        let mut c = ctx();
        let opener = |_p: &str| -> Option<Box<dyn Decoder>> {
            WavDecoder::from_data(wav_file(SOUND_DMA_SPEED as u32, 2, 16, &payload, 1))
        };
        c.s_start_background_track(Some("a.wav"), None, 0, &opener);
        c.s_stream_background_track(&opener);
        assert_eq!(c.s_rawsamples[0].left, 0);
        assert_eq!(c.s_rawsamples[99].right, 99);
        assert!(c.bg_track.stream.is_none());
    }

    #[test]
    fn mp3_decoder_neutral_without_handle_and_fail_closed_open() {
        let mut st = StreamState::default();
        st.rate = SOUND_22K;
        st.width = 2;
        st.channels = 2;
        let mut dec = Mp3Decoder::new(st);
        assert_eq!(dec.info().rate, SOUND_22K as u16);
        let mut buf = [0u8; 16];
        assert_eq!(dec.read(&mut buf), 0);
        assert_eq!(dec.set_pos(10), -1);
        assert_eq!(dec.get_pos(), -1);
        assert_eq!(Mp3Decoder::default().get_pos(), -1);
        // Open fails closed (None, no panic): missing file, garbage bytes.
        assert!(Mp3Decoder::open("/nonexistent/w3b033/nope.mp3").is_none());
        assert!(Mp3Decoder::from_data(vec![0u8; 4096]).is_none());
        assert!(Mp3Decoder::from_data(Vec::new()).is_none());
    }

    #[test]
    fn ogg_decoder_neutral_defaults() {
        assert!(OggDecoder::open("track.ogg").is_none()); // no backend in C tree
        let mut st = StreamState::default();
        st.rate = SOUND_44K;
        st.width = 2;
        st.channels = 1;
        let mut dec = OggDecoder::new(st);
        let info = dec.info();
        assert_eq!((info.rate, info.width, info.channels), (SOUND_44K as u16, 2, 1));
        let mut buf = [1u8; 16];
        assert_eq!(dec.read(&mut buf), 0);
        assert_eq!(dec.set_pos(123), -1);
        assert_eq!(dec.get_pos(), -1);
    }
}
