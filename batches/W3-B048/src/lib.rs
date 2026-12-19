//! Port of `xash3d/engine/common/soundlib/snd_mp3.c` (274 lines, pass 1).
//!
//! MP3 streaming glue is real: loading loop, frame-chunk feeding, stream
//! buffer/`pos`/`buffsize` bookkeeping, seek/getpos/free. The actual
//! minimp3/mpg123 decoding is behind the local [`Mp3Decoder`] trait:
//! [`LibMpgDecoder`] is a concrete adapter over the sibling libmpg glue
//! (`w3_b061`, itself over the mpg123 driver `w3_b063`) with the core
//! injected as a `w3_b061::Mpg123Core`; [`TodoMp3Decoder`] (name kept for
//! compatibility) is a neutral no-decoder fallback — `Err`/`false`/
//! `MP3_ERR`/`-1`, never panics.
//! File access is behind [`Mp3File`] (`FS_Open`/`FS_Read`/`FS_Seek`/`FS_Close`
//! in C, callbacks `pfread`/`pfseek` in `libmpg.h`).
//!
//! dedup: [`WavInfo`], [`SoundLib`], [`MpgStream`] and the `WF_*`/`MP3_*`
//! constants are minimal local copies of types from `libmpg.h`,
//! `soundlib.h` (`sndlib_t`/`stream_s`) and `common.h` (`sndformat_t`);
//! canonical definitions live in the engine crate.

use std::io::{Read, Seek, SeekFrom};

/// `FRAME_SIZE` in snd_mp3.c: must match with mp3 frame size.
pub const FRAME_SIZE: usize = 32768;
/// `OUTBUF_SIZE` ("don't change!") in soundlib.h / libmpg.h.
pub const OUTBUF_SIZE: usize = 8192;

/// MP3 status codes from libmpg.h.
pub const MP3_ERR: i32 = -1;
pub const MP3_OK: i32 = 0;
pub const MP3_NEED_MORE: i32 = 1;

/// `sndformat_t` values from common.h (only the ones used here).
pub const WF_UNKNOWN: i32 = 0;
pub const WF_PCMDATA: i32 = 1;
pub const WF_MPGDATA: i32 = 2;

// dedup: minimal local copy of `wavinfo_t` (libmpg.h:30-35).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WavInfo {
    /// num samples per second (e.g. 11025 - 11 khz)
    pub rate: i32,
    /// num channels (1 - mono, 2 - stereo)
    pub channels: i32,
    /// stream size in milliseconds
    pub playtime: i32,
}

// dedup: minimal local copy of the used fields of `sndlib_t` (soundlib.h:42-60);
// the C global `sound` becomes an explicit `&mut SoundLib` parameter.
#[derive(Clone, Debug, Default)]
pub struct SoundLib {
    pub snd_type: i32, // `type` in C
    pub rate: i32,
    pub width: i32, // resolution - bit depth divided by 8 (16 bit is 2)
    pub channels: i32,
    pub loopstart: i32,
    pub samples: u32,
    pub size: usize, // sound unpacked size (for bounds checking)
    pub wav: Vec<u8>, // `byte *wav` in C; owned buffer here
}

/// File side of the decoder (`FS_Open` result + `pfread`/`pfseek` callbacks).
pub trait Mp3File {
    /// `FS_Read` / `pfread`: returns number of bytes read.
    fn read(&mut self, buf: &mut [u8]) -> usize;
    /// `FS_Seek` / `pfseek`: returns new position (or -1 on failure, C-style).
    fn seek(&mut self, offset: i64, whence: i32) -> i64;
    /// `FS_Close`. Default: dropping the handle closes it.
    fn close(&mut self) {}
}

impl Mp3File for std::fs::File {
    fn read(&mut self, buf: &mut [u8]) -> usize {
        // `FS_Read` returns a byte count and never reports errors.
        Read::read(self, buf).unwrap_or(0)
    }
    fn seek(&mut self, offset: i64, whence: i32) -> i64 {
        let from = match whence {
            1 => SeekFrom::Current(offset), // SEEK_CUR
            2 => SeekFrom::End(offset),     // SEEK_END
            _ => SeekFrom::Start(offset.max(0) as u64), // SEEK_SET
        };
        Seek::seek(self, from).map(|p| p as i64).unwrap_or(-1)
    }
}

/// Decoder side of `libmpg` (mpg123 wrapper). All methods map 1:1 to the
/// `extern` functions in libmpg.h; `create_decoder` also returns the C
/// `*error` out-parameter as the second tuple element (`Err(())` = NULL).
pub trait Mp3Decoder: Sized {
    fn create_decoder() -> Result<(Self, i32), ()>;
    fn feed_mpeg_header(
        &mut self,
        data: &[u8],
        bufsize: usize,
        streamsize: usize,
        sc: &mut WavInfo,
    ) -> bool;
    fn feed_mpeg_stream(
        &mut self,
        data: Option<&[u8]>, // None = NULL, 0 in C
        outbuf: &mut [u8],
        outsize: &mut usize,
    ) -> i32;
    fn open_mpeg_stream<F: Mp3File>(&mut self, file: &mut F, sc: &mut WavInfo) -> bool;
    fn read_mpeg_stream(&mut self, outbuf: &mut [u8], outsize: &mut usize) -> i32;
    fn get_stream_pos(&mut self) -> i32;
    fn set_stream_pos(&mut self, curpos: i32) -> i32;
    fn close_decoder(&mut self);
    fn get_error(&self) -> &str {
        ""
    }
}

/// Neutral decoder (name kept from the PASS-1 stub): no codec behind it,
/// every method fails cleanly instead of panicking — `create_decoder` is
/// `Err(())`, header/open are `false`, feed/read are [`MP3_ERR`] with
/// `*outsize = 0`, positions are `-1`, close is a no-op (idempotent),
/// `get_error` is the trait default `""`. Callers therefore take their
/// existing corrupted/no-decoder branches.
pub struct TodoMp3Decoder;

impl Mp3Decoder for TodoMp3Decoder {
    fn create_decoder() -> Result<(Self, i32), ()> {
        Err(())
    }
    fn feed_mpeg_header(
        &mut self,
        _data: &[u8],
        _bufsize: usize,
        _streamsize: usize,
        _sc: &mut WavInfo,
    ) -> bool {
        false
    }
    fn feed_mpeg_stream(
        &mut self,
        _data: Option<&[u8]>,
        _outbuf: &mut [u8],
        outsize: &mut usize,
    ) -> i32 {
        *outsize = 0;
        MP3_ERR
    }
    fn open_mpeg_stream<F: Mp3File>(&mut self, _file: &mut F, _sc: &mut WavInfo) -> bool {
        false
    }
    fn read_mpeg_stream(&mut self, _outbuf: &mut [u8], outsize: &mut usize) -> i32 {
        *outsize = 0;
        MP3_ERR
    }
    fn get_stream_pos(&mut self) -> i32 {
        -1
    }
    fn set_stream_pos(&mut self, _curpos: i32) -> i32 {
        -1
    }
    fn close_decoder(&mut self) {}
}

/// Concrete [`Mp3Decoder`] adapter over the sibling libmpg glue crate
/// `w3_b061` (port of `libmpg.{c,h}` over the mpg123 driver `w3_b063`):
/// feed-header/feed-stream/read-stream/getpos/setpos/close/error delegate
/// 1:1 to `w3_b061::*`, so the MP3_* mapping, `NEW_FORMAT` header probe,
/// forced `ENC_SIGNED_16` and `playtime = songlen*1000` are that crate's
/// real glue logic. The decode core is the injected
/// `B: w3_b061::Mpg123Core`; `create_decoder` (no-arg, per the trait)
/// therefore requires `B: Default`. With `w3_b061::DriverCore` over a
/// real `w3_b063` backend (none merged yet — B063 ships only a panicking
/// `TodoBackend` and test fakes) or `w3_b061::TodoBackend` (neutral:
/// `create_decoder` fails, everything else `MPG123_ERR`/`-1`/`0`) plugged
/// in as `B`, this adapter is respectively real or neutral — never panics.
///
/// `open_mpeg_stream` is the one deliberate exception: `w3_b061` opens a
/// stream through C reader callbacks (`*mut c_void` + `PfRead`/`PfSeek`
/// fn pointers stored in the handle), while here the file is a generic
/// Rust [`Mp3File`] that `Stream_OpenMPG` moves into [`MpgStream`] — a
/// raw pointer to it stored in the decoder would dangle on that move.
/// It returns `false` (corrupted branch in `Stream_OpenMPG`); the feed
/// path above is unaffected.
pub struct LibMpgDecoder<B: w3_b061::Mpg123Core> {
    decoder: Option<w3_b061::Decoder<B>>,
}

impl<B: w3_b061::Mpg123Core> LibMpgDecoder<B> {
    /// Build with an explicit core instance (no `Default` needed):
    /// runs `w3_b061::create_decoder`; a core whose `mpg123_new` fails
    /// (e.g. neutral `TodoBackend`) yields a not-created adapter whose
    /// trait methods all return the neutral `false`/`MP3_ERR`/`-1`.
    pub fn with_backend(backend: B) -> Self {
        let mut err: i32 = 0;
        Self {
            decoder: w3_b061::create_decoder(backend, Some(&mut err)),
        }
    }
    /// Whether the underlying `w3_b061` decoder was created.
    pub fn is_created(&self) -> bool {
        self.decoder.is_some()
    }
    /// Borrow the underlying sibling decoder, if created.
    pub fn decoder(&self) -> Option<&w3_b061::Decoder<B>> {
        self.decoder.as_ref()
    }
}

impl<B: w3_b061::Mpg123Core + Default> Mp3Decoder for LibMpgDecoder<B> {
    fn create_decoder() -> Result<(Self, i32), ()> {
        let mut err: i32 = 0;
        match w3_b061::create_decoder(B::default(), Some(&mut err)) {
            Some(decoder) => Ok((Self { decoder: Some(decoder) }, err)),
            None => Err(()),
        }
    }
    fn feed_mpeg_header(
        &mut self,
        data: &[u8],
        _bufsize: usize, // slice length is authoritative, as in w3_b061
        streamsize: usize,
        sc: &mut WavInfo,
    ) -> bool {
        let Some(dec) = self.decoder.as_mut() else {
            return false;
        };
        let mut local = w3_b061::WavInfo::default();
        if w3_b061::feed_mpeg_header(dec, data, streamsize as i64, &mut local) != 1 {
            return false;
        }
        *sc = WavInfo {
            rate: local.rate,
            channels: local.channels,
            playtime: local.playtime,
        };
        true
    }
    fn feed_mpeg_stream(
        &mut self,
        data: Option<&[u8]>,
        outbuf: &mut [u8],
        outsize: &mut usize,
    ) -> i32 {
        match self.decoder.as_mut() {
            Some(dec) => w3_b061::feed_mpeg_stream(dec, data, outbuf, outsize),
            None => {
                *outsize = 0;
                MP3_ERR
            }
        }
    }
    fn open_mpeg_stream<F: Mp3File>(&mut self, _file: &mut F, _sc: &mut WavInfo) -> bool {
        // See type docs: w3_b061's C-callback reader handle cannot safely
        // borrow a generic Mp3File that Stream_OpenMPG moves afterwards.
        false
    }
    fn read_mpeg_stream(&mut self, outbuf: &mut [u8], outsize: &mut usize) -> i32 {
        match self.decoder.as_mut() {
            Some(dec) => w3_b061::read_mpeg_stream(dec, outbuf, outsize),
            None => {
                *outsize = 0;
                MP3_ERR
            }
        }
    }
    fn get_stream_pos(&mut self) -> i32 {
        match self.decoder.as_mut() {
            Some(dec) => w3_b061::get_stream_pos(dec),
            None => -1,
        }
    }
    fn set_stream_pos(&mut self, curpos: i32) -> i32 {
        match self.decoder.as_mut() {
            Some(dec) => w3_b061::set_stream_pos(dec, curpos),
            None => -1,
        }
    }
    fn close_decoder(&mut self) {
        if let Some(dec) = self.decoder.take() {
            w3_b061::close_decoder(dec);
        }
    }
    fn get_error(&self) -> &str {
        w3_b061::get_error(self.decoder.as_ref())
    }
}

/// dedup: minimal local copy of `stream_s` (soundlib.h:62-78), MPG side only.
/// `ptr`/`file` are `Option`s mirroring the C NULL checks in Stream_FreeMPG.
pub struct MpgStream<D: Mp3Decoder, F: Mp3File> {
    pub file: Option<F>,
    pub decoder: Option<D>, // `void *ptr` in C
    pub width: i32,
    pub rate: i32,
    pub channels: i32,
    pub snd_type: i32, // `type` in C
    pub size: usize,   // total stream size (unused by snd_mp3.c, kept for parity)
    /// Actual track position in C; reused by Stream_ReadMPG as the
    /// "bytes left in current temp frame" scratch, exactly as in C.
    pub pos: i32,
    pub temp: [u8; OUTBUF_SIZE], // mpeg decoder stuff
    /// Offset of already-copied bytes inside `temp` ("how many samples left
    /// from previous frame" per Stream_OpenMPG comment; 0 = need new frame).
    pub buffsize: i32,
    pub timejump: bool,
}

impl<D: Mp3Decoder, F: Mp3File> MpgStream<D, F> {
    /// NULL-checking half of Stream_FreeMPG: close decoder, close file.
    /// Idempotent (second call is a no-op), like the C `ptr = NULL` guards.
    pub fn close(&mut self) {
        if let Some(mut dec) = self.decoder.take() {
            dec.close_decoder();
        }
        if let Some(mut file) = self.file.take() {
            file.close();
        }
    }
}

/// `Sound_LoadMPG`: decode a whole in-memory MP3 into 16-bit PCM in `sound`.
///
/// `msg` replaces `MsgDev(D_ERROR, ...)`; the C `#ifdef _DEBUG` variants are
/// merged into the plain corrupted-file message except for the decoder
/// `get_error` strings, which are logged whenever `ret != 0`.
#[allow(non_snake_case)]
pub fn Sound_LoadMPG<D: Mp3Decoder>(
    name: &str,
    buffer: Option<&[u8]>,
    filesize: usize,
    sound: &mut SoundLib,
    msg: &mut dyn FnMut(&str),
) -> bool {
    // load the file
    let Some(buffer) = buffer else {
        return false;
    };
    if filesize < FRAME_SIZE {
        return false;
    }

    // couldn't create decoder
    let (mut mpeg, ret) = match D::create_decoder() {
        Ok(v) => v,
        Err(()) => return false,
    };
    if ret != 0 {
        let err = mpeg.get_error().to_owned();
        msg(&err);
    }

    // trying to read header
    let mut sc = WavInfo::default();
    let header = &buffer[..buffer.len().min(FRAME_SIZE)];
    if !mpeg.feed_mpeg_header(header, FRAME_SIZE, filesize, &mut sc) {
        msg(&format!("Sound_LoadMPG: ({name}) is probably corrupted\n"));
        mpeg.close_decoder();
        return false;
    }

    sound.channels = sc.channels;
    sound.rate = sc.rate;
    sound.width = 2; // always 16-bit PCM
    sound.loopstart = -1;
    // in bytes; C computes in `int`, kept via i64 so the result clamps to 0
    // (and takes the `!sound.size` branch) instead of wrapping.
    let size = sc.channels as i64 * sc.rate as i64 * sound.width as i64 * (sc.playtime as i64 / 1000);
    sound.size = if size > 0 { size as usize } else { 0 };
    let mut pos = FRAME_SIZE; // evaluate pos

    if sound.size == 0 {
        // bad mpeg file ?
        msg(&format!("Sound_LoadMPG: ({name}) is probably corrupted\n"));
        mpeg.close_decoder();
        return false;
    }

    sound.snd_type = WF_PCMDATA;
    sound.wav = vec![0u8; sound.size];

    // decompress mpg into pcm wav format
    let mut out = [0u8; OUTBUF_SIZE];
    let mut bytes_write: usize = 0;
    while bytes_write < sound.size {
        let mut outsize: usize = 0;

        if mpeg.feed_mpeg_stream(None, &mut out, &mut outsize) != MP3_OK && outsize == 0 {
            // if there are no bytes remaining so we can decompress the new frame
            let bufsize = if pos + FRAME_SIZE > filesize {
                filesize.saturating_sub(pos)
            } else {
                FRAME_SIZE
            };
            let start = pos.min(buffer.len());
            let end = (pos + bufsize).min(buffer.len());
            pos += bufsize;

            if mpeg.feed_mpeg_stream(Some(&buffer[start..end]), &mut out, &mut outsize) != MP3_OK {
                break; // there was end of the stream
            }
        }

        let size = if bytes_write + outsize > sound.size {
            sound.size - bytes_write
        } else {
            outsize
        };
        // C copies `size` bytes from the 8192-byte stack buffer; the clamp
        // only matters if a decoder reports outsize > OUTBUF_SIZE (UB in C).
        let copy = size.min(out.len());
        sound.wav[bytes_write..bytes_write + copy].copy_from_slice(&out[..copy]);
        // Preserved C quirk: advances by the full `outsize`, not by the
        // clamped `size`, so `samples` below can exceed wav.len()/frame.
        // (Also preserved: outsize == 0 with MP3_OK loops forever, as in C.)
        bytes_write += outsize;
    }

    let denom = sound.width as i64 * sound.channels as i64;
    sound.samples = if denom > 0 {
        (bytes_write as i64 / denom) as u32
    } else {
        0
    };
    mpeg.close_decoder();

    true
}

/// `Stream_OpenMPG`: open file through `open_file` (`FS_Open`) and attach a
/// decoder created by `D::create_decoder`.
#[allow(non_snake_case)]
pub fn Stream_OpenMPG<D: Mp3Decoder, F: Mp3File>(
    filename: &str,
    open_file: impl FnOnce(&str) -> Option<F>,
    msg: &mut dyn FnMut(&str),
) -> Option<MpgStream<D, F>> {
    let mut file = open_file(filename)?;

    // at this point we have valid stream; C allocates stream_t here and
    // frees it (plus FS_Close) on every failure path below.
    // couldn't create decoder
    let (mut mpeg, ret) = match D::create_decoder() {
        Ok(v) => v,
        Err(()) => {
            msg("Stream_OpenMPG: couldn't create decoder\n");
            return None; // `file` dropped = FS_Close in C
        }
    };
    if ret != 0 {
        let err = mpeg.get_error().to_owned();
        msg(&err);
    }

    // trying to open stream and read header
    let mut sc = WavInfo::default();
    if !mpeg.open_mpeg_stream(&mut file, &mut sc) {
        msg(&format!(
            "Stream_OpenMPG: ({filename}) is probably corrupted\n"
        ));
        mpeg.close_decoder();
        return None;
    }

    Some(MpgStream {
        file: Some(file),
        decoder: Some(mpeg),
        width: 2, // always 16 bit
        rate: sc.rate,
        channels: sc.channels,
        snd_type: WF_MPGDATA,
        size: 0,
        pos: 0,
        temp: [0u8; OUTBUF_SIZE],
        buffsize: 0, // how many samples left from previous frame
        timejump: false,
    })
}

/// `Stream_ReadMPG`: copy decoded PCM into `buffer`, serving a partially
/// consumed frame from `temp[buffsize..pos+buffsize]` across calls.
///
/// Safety deviations from C (behavior identical for well-behaved callers):
/// negative `need_bytes` is treated as 0, and `need_bytes` is clamped to
/// `buffer.len()` instead of overflowing the caller's buffer.
/// Preserved C quirks: returns 0 (discarding `bytesWritten` of this call)
/// on end-of-stream, and `need_bytes == 0` still decodes one frame and
/// loses it (buffsize stays 0, next call re-reads).
#[allow(non_snake_case)]
pub fn Stream_ReadMPG<D: Mp3Decoder, F: Mp3File>(
    stream: &mut MpgStream<D, F>,
    need_bytes: i32,
    buffer: &mut [u8],
) -> i32 {
    let need = (need_bytes.max(0) as usize).min(buffer.len());
    let mut bytes_written: usize = 0;

    loop {
        if stream.buffsize == 0 {
            let dec = stream
                .decoder
                .as_mut()
                .expect("Stream_ReadMPG: assume stream is valid");
            let mut local = [0u8; OUTBUF_SIZE];
            let mut outsize: usize = 0;
            let status = dec.read_mpeg_stream(&mut local, &mut outsize);
            if status != MP3_OK {
                break; // there was end of the stream
            }
            stream.temp.copy_from_slice(&local);
            stream.pos = outsize as i32;
        }

        // check remaining size
        let remaining = stream.pos.max(0) as usize;
        let outsize = if bytes_written + remaining > need {
            need - bytes_written
        } else {
            remaining
        };

        // copy raw sample to output buffer
        let off = stream.buffsize.max(0) as usize;
        let copy = outsize
            .min(stream.temp.len().saturating_sub(off))
            .min(buffer.len() - bytes_written);
        buffer[bytes_written..bytes_written + copy]
            .copy_from_slice(&stream.temp[off..off + copy]);
        bytes_written += outsize;
        stream.pos -= outsize as i32;
        stream.buffsize += outsize as i32;

        // continue from this sample on a next call
        if bytes_written >= need {
            return bytes_written as i32;
        }

        stream.buffsize = 0; // no bytes remaining
    }

    0
}

/// `Stream_SetPosMPG`: seek; on success flush the cached frame remainder.
/// Returns 1/0 like the C `qboolean` (`set_stream_pos(...) != -1`).
#[allow(non_snake_case)]
pub fn Stream_SetPosMPG<D: Mp3Decoder, F: Mp3File>(
    stream: &mut MpgStream<D, F>,
    newpos: i32,
) -> i32 {
    let dec = stream
        .decoder
        .as_mut()
        .expect("Stream_SetPosMPG: assume stream is valid");
    if dec.set_stream_pos(newpos) != -1 {
        stream.buffsize = 0;
        1
    } else {
        0
    }
}

/// `Stream_GetPosMPG`.
#[allow(non_snake_case)]
pub fn Stream_GetPosMPG<D: Mp3Decoder, F: Mp3File>(stream: &mut MpgStream<D, F>) -> i32 {
    stream
        .decoder
        .as_mut()
        .expect("Stream_GetPosMPG: assume stream is valid")
        .get_stream_pos()
}

/// `Stream_FreeMPG`: close decoder (if any), close file (if any), free stream
/// (ownership consumption here).
#[allow(non_snake_case)]
pub fn Stream_FreeMPG<D: Mp3Decoder, F: Mp3File>(mut stream: MpgStream<D, F>) {
    stream.close();
}

pub use Sound_LoadMPG as sound_load_mpg;
pub use Stream_FreeMPG as stream_free_mpg;
pub use Stream_GetPosMPG as stream_get_pos_mpg;
pub use Stream_OpenMPG as stream_open_mpg;
pub use Stream_ReadMPG as stream_read_mpg;
pub use Stream_SetPosMPG as stream_set_pos_mpg;

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    /// Scripted decoder: feed responses replayed in order, read frames
    /// replayed in order. `closed` is shared so tests can observe it
    /// after the decoder was moved into a stream.
    #[derive(Clone)]
    struct FakeDecoder {
        header: WavInfo,
        feed_script: Vec<(i32, Vec<u8>)>,
        feed_idx: usize,
        read_frames: Vec<Vec<u8>>,
        read_idx: usize,
        pos: i32,
        closed: Rc<Cell<bool>>,
    }

    impl FakeDecoder {
        fn new() -> Self {
            Self {
                header: WavInfo {
                    rate: 1000,
                    channels: 1,
                    playtime: 2000,
                },
                feed_script: vec![
                    (MP3_NEED_MORE, vec![]),
                    (MP3_OK, vec![10, 20, 30]),
                    (MP3_OK, vec![40, 50]),
                ],
                feed_idx: 0,
                read_frames: vec![vec![1, 2, 3, 4], vec![5, 6, 7]],
                read_idx: 0,
                pos: 0,
                closed: Rc::new(Cell::new(false)),
            }
        }
    }

    impl Mp3Decoder for FakeDecoder {
        fn create_decoder() -> Result<(Self, i32), ()> {
            Ok((Self::new(), 0))
        }
        fn feed_mpeg_header(
            &mut self,
            _data: &[u8],
            _bufsize: usize,
            _streamsize: usize,
            sc: &mut WavInfo,
        ) -> bool {
            *sc = self.header;
            true
        }
        fn feed_mpeg_stream(
            &mut self,
            _data: Option<&[u8]>,
            outbuf: &mut [u8],
            outsize: &mut usize,
        ) -> i32 {
            if self.feed_idx >= self.feed_script.len() {
                *outsize = 0;
                return MP3_ERR;
            }
            let (status, bytes) = &self.feed_script[self.feed_idx];
            self.feed_idx += 1;
            outbuf[..bytes.len()].copy_from_slice(bytes);
            *outsize = bytes.len();
            *status
        }
        fn open_mpeg_stream<F: Mp3File>(&mut self, _file: &mut F, sc: &mut WavInfo) -> bool {
            *sc = WavInfo {
                rate: 44100,
                channels: 2,
                playtime: 1234,
            };
            true
        }
        fn read_mpeg_stream(&mut self, outbuf: &mut [u8], outsize: &mut usize) -> i32 {
            if self.read_idx >= self.read_frames.len() {
                *outsize = 0;
                return MP3_ERR;
            }
            let frame = &self.read_frames[self.read_idx];
            self.read_idx += 1;
            outbuf[..frame.len()].copy_from_slice(frame);
            *outsize = frame.len();
            MP3_OK
        }
        fn get_stream_pos(&mut self) -> i32 {
            self.pos
        }
        fn set_stream_pos(&mut self, curpos: i32) -> i32 {
            if curpos < 0 {
                -1
            } else {
                self.pos = curpos;
                curpos
            }
        }
        fn close_decoder(&mut self) {
            self.closed.set(true);
        }
        fn get_error(&self) -> &str {
            "fake error"
        }
    }

    struct FailCreateDecoder;
    impl Mp3Decoder for FailCreateDecoder {
        fn create_decoder() -> Result<(Self, i32), ()> {
            Err(())
        }
        fn feed_mpeg_header(
            &mut self,
            _d: &[u8],
            _b: usize,
            _s: usize,
            _sc: &mut WavInfo,
        ) -> bool {
            unreachable!()
        }
        fn feed_mpeg_stream(
            &mut self,
            _d: Option<&[u8]>,
            _o: &mut [u8],
            _os: &mut usize,
        ) -> i32 {
            unreachable!()
        }
        fn open_mpeg_stream<F: Mp3File>(&mut self, _f: &mut F, _sc: &mut WavInfo) -> bool {
            unreachable!()
        }
        fn read_mpeg_stream(&mut self, _o: &mut [u8], _os: &mut usize) -> i32 {
            unreachable!()
        }
        fn get_stream_pos(&mut self) -> i32 {
            unreachable!()
        }
        fn set_stream_pos(&mut self, _p: i32) -> i32 {
            unreachable!()
        }
        fn close_decoder(&mut self) {
            unreachable!()
        }
    }

    /// Header with playtime 0 -> sound.size == 0 -> corrupted branch.
    struct ZeroSizeDecoder;
    impl Mp3Decoder for ZeroSizeDecoder {
        fn create_decoder() -> Result<(Self, i32), ()> {
            Ok((Self, 0))
        }
        fn feed_mpeg_header(
            &mut self,
            _d: &[u8],
            _b: usize,
            _s: usize,
            sc: &mut WavInfo,
        ) -> bool {
            sc.rate = 44100;
            sc.channels = 2;
            sc.playtime = 0;
            true
        }
        fn feed_mpeg_stream(
            &mut self,
            _d: Option<&[u8]>,
            _o: &mut [u8],
            _os: &mut usize,
        ) -> i32 {
            unreachable!()
        }
        fn open_mpeg_stream<F: Mp3File>(&mut self, _f: &mut F, _sc: &mut WavInfo) -> bool {
            unreachable!()
        }
        fn read_mpeg_stream(&mut self, _o: &mut [u8], _os: &mut usize) -> i32 {
            unreachable!()
        }
        fn get_stream_pos(&mut self) -> i32 {
            unreachable!()
        }
        fn set_stream_pos(&mut self, _p: i32) -> i32 {
            unreachable!()
        }
        fn close_decoder(&mut self) {}
    }

    #[derive(Clone)]
    struct FakeFile {
        closed: Rc<Cell<bool>>,
    }
    impl FakeFile {
        fn new() -> Self {
            Self {
                closed: Rc::new(Cell::new(false)),
            }
        }
    }
    impl Mp3File for FakeFile {
        fn read(&mut self, _buf: &mut [u8]) -> usize {
            0
        }
        fn seek(&mut self, _offset: i64, _whence: i32) -> i64 {
            0
        }
        fn close(&mut self) {
            self.closed.set(true);
        }
    }

    fn open_fake() -> (MpgStream<FakeDecoder, FakeFile>, Rc<Cell<bool>>, Rc<Cell<bool>>) {
        // Clone the flags out of a probe instance by opening through a
        // closure that records the decoder/file it created is impossible
        // (decoder is created inside), so track via err-free path instead:
        // we grab file flag from the closure, decoder flag is checked
        // through stream fields before close.
        let file_flag = Rc::new(Cell::new(false));
        let ff = file_flag.clone();
        let mut log = String::new();
        let mut stream = Stream_OpenMPG::<FakeDecoder, FakeFile>(
            "music.mp3",
            move |_| {
                Some(FakeFile {
                    closed: ff.clone(),
                })
            },
            &mut |s: &str| log.push_str(s),
        )
        .expect("open fake stream");
        let dec_flag = stream.decoder.as_ref().unwrap().closed.clone();
        // silence unused warnings for the owned fields
        stream.size = 0;
        (stream, dec_flag, file_flag)
    }

    #[test]
    fn load_too_small_and_none_buffer_rejected() {
        let mut sound = SoundLib::default();
        let mut sink = |_: &str| {};
        assert!(!Sound_LoadMPG::<FakeDecoder>(
            "x.mp3",
            Some(&[0u8; 100]),
            100,
            &mut sound,
            &mut sink
        ));
        assert!(!Sound_LoadMPG::<FakeDecoder>(
            "x.mp3",
            None,
            FRAME_SIZE + 1,
            &mut sound,
            &mut sink
        ));
    }

    #[test]
    fn load_create_decoder_failure() {
        let data = vec![0u8; FRAME_SIZE + 16];
        let mut sound = SoundLib::default();
        let mut sink = |_: &str| {};
        assert!(!Sound_LoadMPG::<FailCreateDecoder>(
            "x.mp3",
            Some(&data),
            data.len(),
            &mut sound,
            &mut sink
        ));
    }

    #[test]
    fn load_zero_size_is_corrupted() {
        let data = vec![0u8; FRAME_SIZE + 16];
        let mut sound = SoundLib::default();
        let mut msgs = String::new();
        assert!(!Sound_LoadMPG::<ZeroSizeDecoder>(
            "bad.mp3",
            Some(&data),
            data.len(),
            &mut sound,
            &mut |s: &str| msgs.push_str(s),
        ));
        assert!(msgs.contains("bad.mp3"));
        assert_eq!(sound.size, 0);
    }

    #[test]
    fn load_decodes_frames_into_pcm_buffer() {
        let data = vec![0u8; FRAME_SIZE + 16];
        let mut sound = SoundLib::default();
        let mut sink = |_: &str| {};
        assert!(Sound_LoadMPG::<FakeDecoder>(
            "ok.mp3",
            Some(&data),
            data.len(),
            &mut sound,
            &mut sink
        ));
        assert_eq!(sound.snd_type, WF_PCMDATA);
        assert_eq!(sound.width, 2);
        assert_eq!(sound.rate, 1000);
        assert_eq!(sound.channels, 1);
        assert_eq!(sound.loopstart, -1);
        assert_eq!(sound.size, 1 * 1000 * 2 * (2000 / 1000)); // 4000
        assert_eq!(&sound.wav[..5], &[10, 20, 30, 40, 50]);
        assert_eq!(sound.samples, 5 / (2 * 1)); // bytesWrite / (width*channels)
    }

    #[test]
    fn stream_read_spans_frames_and_keeps_remainder() {
        let (mut stream, _df, _ff) = open_fake();
        assert_eq!(stream.snd_type, WF_MPGDATA);
        assert_eq!(stream.rate, 44100);
        assert_eq!(stream.channels, 2);
        assert_eq!(stream.width, 2);
        assert_eq!(stream.buffsize, 0);

        let mut buf = [0u8; 3];
        assert_eq!(Stream_ReadMPG(&mut stream, 3, &mut buf), 3);
        assert_eq!(buf, [1, 2, 3]);
        assert_eq!(stream.buffsize, 3); // 1 byte of frame 1 remains
        assert_eq!(stream.pos, 1);

        // Remainder [4] served from temp, then next frame [5,6].
        assert_eq!(Stream_ReadMPG(&mut stream, 3, &mut buf), 3);
        assert_eq!(buf, [4, 5, 6]);
        assert_eq!(stream.buffsize, 2);
        assert_eq!(stream.pos, 1);

        // Last byte [7], then EOS: C returns 0 discarding bytesWritten.
        let mut big = [0u8; 10];
        assert_eq!(Stream_ReadMPG(&mut stream, 10, &mut big), 0);
    }

    #[test]
    fn stream_setpos_flushes_and_getpos() {
        let (mut stream, _df, _ff) = open_fake();
        let mut buf = [0u8; 3];
        assert_eq!(Stream_ReadMPG(&mut stream, 3, &mut buf), 3);
        assert_eq!(stream.buffsize, 3);

        assert_eq!(Stream_SetPosMPG(&mut stream, 123), 1);
        assert_eq!(stream.buffsize, 0);
        assert_eq!(Stream_GetPosMPG(&mut stream), 123);

        // Failed seek (-1 from decoder) keeps buffsize untouched.
        stream.buffsize = 5;
        assert_eq!(Stream_SetPosMPG(&mut stream, -1), 0);
        assert_eq!(stream.buffsize, 5);
    }

    #[test]
    fn stream_close_is_idempotent_and_closes_both() {
        let (mut stream, dec_flag, file_flag) = open_fake();
        stream.close();
        assert!(dec_flag.get());
        assert!(file_flag.get());
        assert!(stream.decoder.is_none());
        assert!(stream.file.is_none());
        stream.close(); // second close: no-op, like NULL checks in C
    }

    #[test]
    fn stream_open_file_failure_returns_none() {
        let mut sink = |_: &str| {};
        let stream: Option<MpgStream<FakeDecoder, FakeFile>> =
            Stream_OpenMPG("missing.mp3", |_| None, &mut sink);
        assert!(stream.is_none());
    }

    #[test]
    fn stream_free_consumes_and_closes() {
        let (stream, dec_flag, file_flag) = open_fake();
        Stream_FreeMPG(stream);
        assert!(dec_flag.get());
        assert!(file_flag.get());
    }

    /// Scripted `w3_b061` core for the `LibMpgDecoder` adapter tests:
    /// header probe (`out=None`) -> `NEW_FORMAT`, decode fills
    /// `[10,20,30]`, read fills `[7,8]`, format 44100/2, songlen 2s.
    #[derive(Default)]
    struct FakeCore;
    impl w3_b061::Mpg123Core for FakeCore {
        fn mpg123_init(&mut self) -> i32 {
            w3_b061::MPG123_OK
        }
        fn mpg123_exit(&mut self) {}
        fn mpg123_new(&mut self, error: &mut i32) -> bool {
            *error = 0;
            true
        }
        fn mpg123_delete(&mut self) {}
        fn mpg123_param(&mut self, _key: i32, _val: i64) -> i32 {
            w3_b061::MPG123_OK
        }
        fn mpg123_open_feed(&mut self) -> i32 {
            w3_b061::MPG123_OK
        }
        fn mpg123_decode(
            &mut self,
            _input: Option<&[u8]>,
            out: Option<&mut [u8]>,
            done: Option<&mut usize>,
        ) -> i32 {
            match out {
                None => w3_b061::MPG123_NEW_FORMAT, // header probe in w3_b061 glue
                Some(o) => {
                    let n = 3.min(o.len());
                    o[..n].copy_from_slice(&[10, 20, 30][..n]);
                    if let Some(d) = done {
                        *d = 3;
                    }
                    w3_b061::MPG123_OK
                }
            }
        }
        fn mpg123_getformat(
            &mut self,
            rate: &mut i32,
            channels: &mut i32,
            encoding: &mut i32,
        ) -> i32 {
            *rate = 44100;
            *channels = 2;
            *encoding = w3_b061::MPG123_ENC_SIGNED_16;
            w3_b061::MPG123_OK
        }
        fn mpg123_format_none(&mut self) -> i32 {
            w3_b061::MPG123_OK
        }
        fn mpg123_format(&mut self, _rate: i64, _channels: i32, _encodings: i32) -> i32 {
            w3_b061::MPG123_OK
        }
        fn mpg123_replace_reader_handle(
            &mut self,
            _read: Option<w3_b061::PfRead>,
            _seek: Option<w3_b061::PfSeek>,
        ) -> i32 {
            w3_b061::MPG123_OK
        }
        fn mpg123_open_handle(&mut self, _file: *mut std::ffi::c_void) -> i32 {
            w3_b061::MPG123_OK
        }
        fn mpg123_read(&mut self, out: &mut [u8], done: &mut usize) -> i32 {
            let n = 2.min(out.len());
            out[..n].copy_from_slice(&[7, 8][..n]);
            *done = 2;
            w3_b061::MPG123_OK
        }
        fn mpg123_tell(&mut self) -> i64 {
            42
        }
        fn mpg123_seek(&mut self, sampleoff: i64, _whence: std::ffi::c_int) -> i64 {
            sampleoff
        }
        fn get_songlen(&mut self, _no: i32) -> i32 {
            2
        }
        fn error_code(&self) -> i32 {
            0
        }
        fn plain_strerror(errcode: i32) -> &'static str {
            w3_b061::TodoBackend::plain_strerror(errcode)
        }
    }

    #[test]
    fn todo_decoder_is_neutral_and_never_panics() {
        assert!(TodoMp3Decoder::create_decoder().is_err());
        let mut d = TodoMp3Decoder;
        let mut sc = WavInfo::default();
        assert!(!d.feed_mpeg_header(&[0u8; 16], 16, 16, &mut sc));
        let mut out = [0u8; 8];
        let mut outsize = 99usize;
        assert_eq!(d.feed_mpeg_stream(None, &mut out, &mut outsize), MP3_ERR);
        assert_eq!(outsize, 0);
        assert_eq!(
            d.feed_mpeg_stream(Some(&[1]), &mut out, &mut outsize),
            MP3_ERR
        );
        assert!(!d.open_mpeg_stream(&mut FakeFile::new(), &mut sc));
        assert_eq!(d.read_mpeg_stream(&mut out, &mut outsize), MP3_ERR);
        assert_eq!(outsize, 0);
        assert_eq!(d.get_stream_pos(), -1);
        assert_eq!(d.set_stream_pos(3), -1);
        d.close_decoder();
        d.close_decoder(); // idempotent
        assert_eq!(d.get_error(), "");

        // Integration: load/open take their failure branches, no panic.
        let data = vec![0u8; FRAME_SIZE + 16];
        let mut sound = SoundLib::default();
        let mut sink = |_: &str| {};
        assert!(!Sound_LoadMPG::<TodoMp3Decoder>(
            "x.mp3",
            Some(&data),
            data.len(),
            &mut sound,
            &mut sink
        ));
        let stream: Option<MpgStream<TodoMp3Decoder, FakeFile>> =
            Stream_OpenMPG("x.mp3", |_| Some(FakeFile::new()), &mut sink);
        assert!(stream.is_none());
    }

    #[test]
    fn libmpg_adapter_delegates_to_w3_b061_glue() {
        let (mut dec, ret) = LibMpgDecoder::<FakeCore>::create_decoder().expect("fake core");
        assert_eq!(ret, 0);
        assert!(dec.is_created());

        let mut sc = WavInfo::default();
        assert!(dec.feed_mpeg_header(&[0xFF; 16], 16, 12345, &mut sc));
        assert_eq!((sc.rate, sc.channels, sc.playtime), (44100, 2, 2000));

        let mut out = [0u8; OUTBUF_SIZE];
        let mut outsize = 0usize;
        assert_eq!(
            dec.feed_mpeg_stream(Some(&[1, 2]), &mut out, &mut outsize),
            MP3_OK
        );
        assert_eq!(outsize, 3);
        assert_eq!(&out[..3], &[10, 20, 30]);
        assert_eq!(dec.read_mpeg_stream(&mut out, &mut outsize), MP3_OK);
        assert_eq!(outsize, 2);
        assert_eq!(&out[..2], &[7, 8]);
        assert_eq!(dec.get_stream_pos(), 42);
        assert_eq!(dec.set_stream_pos(9), 9);
        assert_eq!(dec.get_error(), "No error... (code 0)");
        // Generic-Mp3File open is the documented neutral exception.
        assert!(!dec.open_mpeg_stream(&mut FakeFile::new(), &mut sc));

        dec.close_decoder();
        dec.close_decoder(); // idempotent
        assert!(!dec.is_created());
        let mut gone = 5usize;
        assert_eq!(dec.feed_mpeg_stream(None, &mut out, &mut gone), MP3_ERR);
        assert_eq!(gone, 0);
        assert_eq!(dec.get_stream_pos(), -1);
        assert_eq!(dec.get_error(), "Invalid mpg123 handle. (code 10)");
    }

    #[test]
    fn libmpg_adapter_neutral_backend_and_load_end_to_end() {
        // w3_b061::TodoBackend core: mpg123_new fails -> not created.
        let neutral = LibMpgDecoder::<w3_b061::TodoBackend>::with_backend(w3_b061::TodoBackend);
        assert!(!neutral.is_created());

        // Sound_LoadMPG through LibMpgDecoder<FakeCore> + w3_b061 glue:
        // header 44100/2ch/2000ms -> size 2*44100*2*2, fake frames of 3 bytes.
        let data = vec![0u8; FRAME_SIZE + 16];
        let mut sound = SoundLib::default();
        let mut sink = |_: &str| {};
        assert!(Sound_LoadMPG::<LibMpgDecoder<FakeCore>>(
            "ok.mp3",
            Some(&data),
            data.len(),
            &mut sound,
            &mut sink
        ));
        assert_eq!(sound.size, 2 * 44100 * 2 * 2);
        assert_eq!(&sound.wav[..3], &[10, 20, 30]);
        assert_eq!(sound.samples as usize, sound.size / (2 * 2));
    }
}
