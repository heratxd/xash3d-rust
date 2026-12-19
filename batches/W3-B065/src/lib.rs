//! Port of `xash3d/engine/common/soundlib/libmpg/reader.c` (895 lines)
//! + `reader.h` (131 lines): the mpg123 compact reader — buffer chain
//! (`buffy`/`bufferchain` with a reusable-buffer pool), feed reader,
//! plain stream reader and buffered (non-seekable) stream reader over an
//! abstract `Read`+`Seek` source or a custom handle-I/O object.
//!
//! Faithfulness notes:
//! - Buffer chain: append/give/skip/seekback/forget semantics, the
//!   `firstpos` rewind on `bc_need_more` (returns `MPG123_NEED_MORE` and
//!   resets `pos` to `firstpos`), pool reuse (front of the pool list,
//!   capped at `pool_size`), `bc_fill_pool` trimming/growing — all kept.
//!   In C the chain/pool are linked lists; here `chain` is a Vec in list
//!   order (front = index 0, last = back) and the pool is a Vec used as a
//!   stack whose top is the list front. Behaviour identical, links not
//!   exposed.
//! - `plain_fullread` advances `filepos` only when `READER_BUFFERED` is
//!   not set; `buffered_fullread` refills through 4096-byte chunks via the
//!   plain reader into the buffer chain and shrinks the request to what
//!   was actually got at EOF — as in C.
//! - `get_fileinfo`: seek to end, read the last 128 bytes into `id3buf`,
//!   subtract 128 from the length when it starts with `"TAG"`, seek back
//!   to the start; any failure (or non-positive length) yields `-1`,
//!   which makes `default_init` either flag `READER_SEEKABLE` (+
//!   `READER_ID3TAG`/`MPG123_NEW_ID3` for a TAG) or, when the seek-buffer
//!   parameter is set, switch a plain stream to the buffered reader.
//! - Reader-kind dispatch (`READER_STREAM`/`READER_FEED`/
//!   `READER_BUF_STREAM`/bad) mirrors the C `reader_t` vtable:
//!   `fullread`, `head_read`, `head_shift`, `skip_bytes`, `back_bytes`,
//!   `read_frame_body`, `tell`, `rewind`, `forget`, `close`, `init`.
//!   Stream and feed share `generic_head_*`/`generic_read_frame_body`/
//!   `generic_tell`; the bad reader sets `err = MPG123_NO_READER` and
//!   returns `MPG123_ERR` from every op except `rewind`/`close` (no-ops).
//! - `stream_seek_frame` needs `frame_index_find` (frame.c) and
//!   `read_frame` (parse.c), which are outside this pair: the logic is
//!   ported exactly in [`Reader::seek_frame_with`] with those two steps
//!   as caller closures; [`Reader::seek_frame`] without hooks keeps the
//!   `MPG123_NO_SEEK` branch and otherwise returns `MPG123_ERR` (stub).
//!
//! Local minimal types marked `dedup` must be merged with the owning
//! types at integration: [`MpgOff`]/[`MpgSsize`] and the `MPG123_*`
//! error/flag codes (mpg123.h), the `Reader` handle fields `err`, `num`,
//! `metaflags`, `id3buf` (mpg123_handle_s, mpg123.h),
//! `DEFAULT_FEEDPOOL`/`DEFAULT_FEEDBUFFER` (frame.c
//! `frame_default_parm`), `SEEK_SET`/`SEEK_CUR`/`SEEK_END` and
//! `TRUE`/`FALSE` (libc / mpg123.h).
//!
//! Deviations from the C (also in SUMMARY.md):
//! - `open_stream(fr, path, fd)` is only *declared* in reader.h and not
//!   defined anywhere in this tree; [`Reader::open_stream`] reconstructs
//!   the path branch (open file, `READER_FD_OPENED`, raw fd on unix).
//!   The borrowed-fd branch has no safe Rust form and is not offered.
//! - `feed_forget` is only declared in reader.h; implemented here as the
//!   feed reader's `forget` vtable entry (`buffered_forget`).
//! - Custom C function pointers (`r_read`, `r_lseek`, `*_handle`,
//!   `cleanup_handle`, `fdread`, `fullread`) become the [`HandleIo`]
//!   trait object / `Box<dyn ReadSeek>`; `close` on a handle runs its
//!   `cleanup` exactly once (the C code would re-call it with NULL).
//! - Allocation failure codes (`-2` from `bc_append`) never occur: Rust
//!   allocation aborts instead of returning NULL.

use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

/// `mpg_off_t` (mpg123.h, dedup): C `long`.
pub type MpgOff = i64;
/// `mpg_ssize_t` (mpg123.h, dedup): C `ssize_t`.
pub type MpgSsize = i64;
/// `byte` (mpg123.h, dedup).
pub type Byte = u8;

/// `FALSE` (mpg123.h, dedup).
pub const FALSE: i32 = 0;
/// `TRUE` (mpg123.h, dedup).
pub const TRUE: i32 = 1;

/// `MPG123_OK` (mpg123.h enum, dedup).
pub const MPG123_OK: i32 = 0;
/// `MPG123_ERR` (mpg123.h enum, dedup).
pub const MPG123_ERR: i32 = -1;
/// `MPG123_NEED_MORE` (mpg123.h enum, dedup): feed reader ran dry; also
/// the `READER_MORE` result of head/skip ops (reader.h comments).
pub const MPG123_NEED_MORE: i64 = -10;
/// `MPG123_NO_SEEK` (mpg123.h enum, dedup; value 23 in the enum order).
pub const MPG123_NO_SEEK: i32 = 23;
/// `MPG123_NO_READER` (mpg123.h enum, dedup; value 24).
pub const MPG123_NO_READER: i32 = 24;
/// `MPG123_LSEEK_FAILED` (mpg123.h enum, dedup; value 40).
pub const MPG123_LSEEK_FAILED: i32 = 40;
/// `MPG123_NEW_ID3` (mpg123.h, dedup).
pub const MPG123_NEW_ID3: i32 = 0x1;
/// `MPG123_SEEKBUFFER` param flag (mpg123.h, dedup).
pub const MPG123_SEEKBUFFER: u32 = 0x100;

/// `READER_FD_OPENED` (reader.h).
pub const READER_FD_OPENED: i32 = 0x1;
/// `READER_ID3TAG` (reader.h).
pub const READER_ID3TAG: i32 = 0x2;
/// `READER_SEEKABLE` (reader.h).
pub const READER_SEEKABLE: i32 = 0x4;
/// `READER_BUFFERED` (reader.h).
pub const READER_BUFFERED: i32 = 0x8;
/// `READER_NONBLOCK` (reader.h; unused by reader.c).
pub const READER_NONBLOCK: i32 = 0x20;
/// `READER_HANDLEIO` (reader.h).
pub const READER_HANDLEIO: i32 = 0x40;

/// `READER_STREAM` (reader.c local).
pub const READER_STREAM: i32 = 0;
/// `READER_FEED` (reader.c local).
pub const READER_FEED: i32 = 1;
/// `READER_BUF_STREAM` (reader.c local).
pub const READER_BUF_STREAM: i32 = 2;

/// `SEEK_SET` (libc, dedup).
pub const SEEK_SET: i32 = 0;
/// `SEEK_CUR` (libc, dedup).
pub const SEEK_CUR: i32 = 1;
/// `SEEK_END` (libc, dedup).
pub const SEEK_END: i32 = 2;

/// `mp->feedpool` default (frame.c `frame_default_parm`, dedup).
pub const DEFAULT_FEEDPOOL: usize = 5;
/// `mp->feedbuffer` default (frame.c `frame_default_parm`, dedup).
pub const DEFAULT_FEEDBUFFER: usize = 4096;

/// Sequential read+seek source behind `Box<dyn ReadSeek>`
/// (the C reader's `read`/`lseek` pair over an fd).
pub trait ReadSeek: Read + Seek {}
impl<T: Read + Seek> ReadSeek for T {}

/// Custom opaque-handle I/O (the C `r_read_handle`/`r_lseek_handle`/
/// `cleanup_handle` triple). Return `-1` on error, like C.
pub trait HandleIo {
    /// Read up to `buf.len()` bytes; bytes read, `0` at EOF, `-1` error.
    fn read(&mut self, buf: &mut [u8]) -> MpgSsize;
    /// Seek like lseek(2); new absolute position or `-1`.
    fn lseek(&mut self, offset: MpgOff, whence: i32) -> MpgOff;
    /// Called once on close (C `cleanup_handle`).
    fn cleanup(&mut self) {}
}

/// Adapter: expose any `Read`+`Seek` value as a [`HandleIo`].
pub struct ReadSeekHandle<T: Read + Seek>(pub T);

impl<T: Read + Seek> HandleIo for ReadSeekHandle<T> {
    fn read(&mut self, buf: &mut [u8]) -> MpgSsize {
        match self.0.read(buf) {
            Ok(n) => n as MpgSsize,
            Err(_) => -1,
        }
    }
    fn lseek(&mut self, offset: MpgOff, whence: i32) -> MpgOff {
        seek_pos(&mut self.0, offset, whence)
    }
}

fn seek_pos(s: &mut dyn Seek, offset: MpgOff, whence: i32) -> MpgOff {
    let from = match whence {
        SEEK_SET => {
            if offset < 0 {
                return -1;
            }
            SeekFrom::Start(offset as u64)
        }
        SEEK_CUR => SeekFrom::Current(offset),
        SEEK_END => SeekFrom::End(offset),
        _ => return -1,
    };
    match s.seek(from) {
        Ok(p) => p as MpgOff,
        Err(_) => -1,
    }
}

/// One buffer block (`buffy_t`, reader.h). `data` has length `realsize`;
/// the first `size` bytes are valid.
#[derive(Debug, Clone, PartialEq)]
pub struct Buffy {
    pub data: Vec<Byte>,
    pub size: MpgSsize,
    pub realsize: MpgSsize,
}

impl Buffy {
    /// `buffy_new(size, minsize)`: `realsize = max(size, minsize)`.
    pub fn new(size: usize, minsize: usize) -> Self {
        let realsize = size.max(minsize);
        Self {
            data: vec![0; realsize],
            size: 0,
            realsize: realsize as MpgSsize,
        }
    }
}

/// The buffer chain (`bufferchain_t`, reader.h) with its buffer pool.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BufferChain {
    chain: Vec<Buffy>,
    pool: Vec<Buffy>,
    /// Aggregated valid bytes in the chain.
    pub size: MpgSsize,
    /// Read position relative to the chain beginning.
    pub pos: MpgSsize,
    /// Point of return on need-more (`firstpos`).
    pub firstpos: MpgSsize,
    /// File offset of the chain beginning (`fileoff + pos` = real pos).
    pub fileoff: MpgOff,
    /// Default (minimal) buffer size.
    pub bufblock: usize,
    /// How many buffers to keep in the pool.
    pub pool_size: usize,
}

impl BufferChain {
    /// Buffers currently in the chain, front first.
    pub fn chain_buffers(&self) -> &[Buffy] {
        &self.chain
    }
    /// Buffers currently parked in the pool (`pool_fill` in C).
    pub fn pool_fill(&self) -> usize {
        self.pool.len()
    }
    /// `bc_init`: empty chain, zeroed counters (pool untouched).
    pub fn init(&mut self) {
        self.chain.clear();
        self.size = 0;
        self.pos = 0;
        self.firstpos = 0;
        self.fileoff = 0;
    }
    /// `bc_prepare`: set pool params, drop the pool, init the chain.
    pub fn prepare(&mut self, pool_size: usize, bufblock: usize) {
        self.poolsize(pool_size, bufblock);
        self.pool.clear();
        self.init();
    }
    /// `bc_poolsize`: only records the instruction; no allocation here.
    pub fn poolsize(&mut self, pool_size: usize, bufblock: usize) {
        self.pool_size = pool_size;
        self.bufblock = bufblock;
    }
    /// `bc_cleanup`: free the pool (chain untouched, as in C).
    pub fn cleanup(&mut self) {
        self.pool.clear();
    }
    /// `bc_fill`: available bytes (`size - pos`; wraps like the C cast).
    pub fn fill(&self) -> usize {
        (self.size - self.pos) as usize
    }

    fn alloc(&mut self, size: usize) -> Buffy {
        if let Some(mut buf) = self.pool.pop() {
            buf.size = 0;
            return buf;
        }
        Buffy::new(size, self.bufblock)
    }

    fn free_buffer(&mut self, mut buf: Buffy) {
        if self.pool.len() < self.pool_size {
            buf.size = 0;
            self.pool.push(buf);
        }
    }

    /// `bc_fill_pool`: trim the pool front down to `pool_size`, then add
    /// missing `bufblock` buffers. Always `0` here (no alloc failure).
    pub fn fill_pool(&mut self) -> i32 {
        while self.pool.len() > self.pool_size {
            self.pool.pop();
        }
        while self.pool.len() < self.pool_size {
            let buf = Buffy::new(0, self.bufblock);
            self.pool.push(buf);
        }
        0
    }

    /// `bc_reset`: free the chain into the pool, refill pool, init.
    pub fn reset(&mut self) {
        while !self.chain.is_empty() {
            let buf = self.chain.remove(0);
            self.free_buffer(buf);
        }
        let _ = self.fill_pool();
        self.init();
    }

    /// `bc_append`: attach a fresh (or pooled) buffer at the end.
    /// `-1` for `size < 1`; `0` on success.
    pub fn append(&mut self, size: MpgSsize) -> i32 {
        if size < 1 {
            return -1;
        }
        let buf = self.alloc(size as usize);
        self.chain.push(buf);
        0
    }

    /// `bc_add`: copy `data` in, topping up the last buffer first.
    pub fn add(&mut self, data: &[u8]) -> i32 {
        let mut ret = 0;
        let mut size = data.len() as MpgSsize;
        let mut off = 0usize;
        while size > 0 {
            let part = {
                match self.chain.last_mut() {
                    Some(last) if last.size < last.realsize => {
                        let mut part = last.realsize - last.size;
                        if part > size {
                            part = size;
                        }
                        let p = part as usize;
                        let at = last.size as usize;
                        last.data[at..at + p].copy_from_slice(&data[off..off + p]);
                        last.size += part;
                        part
                    }
                    _ => 0,
                }
            };
            if part > 0 {
                size -= part;
                self.size += part;
                off += part as usize;
            }
            if size > 0 {
                ret = self.append(size);
                if ret != 0 {
                    break;
                }
            }
        }
        ret
    }

    /// `bc_need_more`: rewind to `firstpos`, report `MPG123_NEED_MORE`.
    pub fn need_more(&mut self) -> MpgSsize {
        self.pos = self.firstpos;
        MPG123_NEED_MORE
    }

    /// `bc_give`: copy `out.len()` bytes from `pos`, advancing it.
    /// Returns the count, or `MPG123_NEED_MORE` (pos reset) when short.
    pub fn give(&mut self, out: &mut [u8]) -> MpgSsize {
        let size = out.len() as MpgSsize;
        if self.size - self.pos < size {
            return self.need_more();
        }
        let mut gotcount: MpgSsize = 0;
        let mut offset: MpgSsize = 0;
        let mut idx = 0usize;
        while idx < self.chain.len() && offset + self.chain[idx].size <= self.pos {
            offset += self.chain[idx].size;
            idx += 1;
        }
        while gotcount < size && idx < self.chain.len() {
            let loff = self.pos - offset;
            let mut chunk = size - gotcount;
            if chunk > self.chain[idx].size - loff {
                chunk = self.chain[idx].size - loff;
            }
            if chunk > 0 {
                let g = gotcount as usize;
                let l = loff as usize;
                let c = chunk as usize;
                let bytes: Vec<u8> = self.chain[idx].data[l..l + c].to_vec();
                out[g..g + c].copy_from_slice(&bytes);
                gotcount += chunk;
                self.pos += chunk;
            }
            offset += self.chain[idx].size;
            idx += 1;
        }
        gotcount
    }

    /// `bc_skip`: advance `pos` by `count` (no data moved).
    pub fn skip(&mut self, count: MpgSsize) -> MpgSsize {
        if count >= 0 {
            if self.size - self.pos < count {
                return self.need_more();
            }
            self.pos += count;
            return self.pos;
        }
        MPG123_ERR as MpgSsize
    }

    /// `bc_seekback`: move `pos` back by `count` (bounded by 0).
    pub fn seekback(&mut self, count: MpgSsize) -> MpgSsize {
        if count >= 0 && count <= self.pos {
            self.pos -= count;
            return self.pos;
        }
        MPG123_ERR as MpgSsize
    }

    /// `bc_forget`: drop buffers fully below `pos`, shifting `fileoff`;
    /// `firstpos` becomes the new `pos`.
    pub fn forget(&mut self) {
        while !self.chain.is_empty() && self.pos >= self.chain[0].size {
            let buf = self.chain.remove(0);
            self.fileoff += buf.size;
            self.pos -= buf.size;
            self.size -= buf.size;
            self.free_buffer(buf);
        }
        self.firstpos = self.pos;
    }
}

/// `bc_prepare` (reader.h free-function form).
pub fn bc_prepare(bc: &mut BufferChain, pool_size: usize, bufblock: usize) {
    bc.prepare(pool_size, bufblock);
}
/// `bc_cleanup` (reader.h free-function form).
pub fn bc_cleanup(bc: &mut BufferChain) {
    bc.cleanup();
}
/// `bc_poolsize` (reader.h free-function form).
pub fn bc_poolsize(bc: &mut BufferChain, pool_size: usize, bufblock: usize) {
    bc.poolsize(pool_size, bufblock);
}
/// `bc_fill` (reader.h free-function form).
pub fn bc_fill(bc: &BufferChain) -> usize {
    bc.fill()
}

/// Which reader implementation is active (the C `reader_t` vtable slot).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReaderKind {
    /// `readers[READER_STREAM]`.
    Stream,
    /// `readers[READER_FEED]`.
    Feed,
    /// `readers[READER_BUF_STREAM]`.
    BufStream,
    /// `bad_reader` (no stream opened).
    Bad,
}

impl ReaderKind {
    /// The reader.c index of this kind (`READER_STREAM` etc., bad = -1).
    pub fn index(self) -> i32 {
        match self {
            ReaderKind::Stream => READER_STREAM,
            ReaderKind::Feed => READER_FEED,
            ReaderKind::BufStream => READER_BUF_STREAM,
            ReaderKind::Bad => -1,
        }
    }
}

enum IoInner {
    None,
    Stream(Box<dyn ReadSeek>),
    Handle(Box<dyn HandleIo>),
}

/// `reader_data_t` (reader.h): stream bookkeeping + buffered chain.
/// The C function-pointer members map to `io` (see module docs).
pub struct ReaderData {
    /// Total file length, or `-1` when unknown.
    pub filelen: MpgOff,
    /// Current position (kept in sync from the chain when buffered).
    pub filepos: MpgOff,
    /// OS fd when opened by path on unix (`-1`/`0` otherwise, as in C).
    pub filept: i32,
    /// `READER_*` flag bits.
    pub flags: i32,
    /// Stored timeout, unused by this compact reader (as in C).
    pub timeout_sec: i64,
    /// The buffer chain (embedded in C, by value here too).
    pub buffer: BufferChain,
    io: IoInner,
}

impl Default for ReaderData {
    fn default() -> Self {
        Self {
            filelen: -1,
            filepos: 0,
            filept: 0,
            flags: 0,
            timeout_sec: 0,
            buffer: BufferChain::default(),
            io: IoInner::None,
        }
    }
}

impl ReaderData {
    /// `io_read`: handle-I/O if `READER_HANDLEIO`, else the stream.
    pub fn io_read(&mut self, buf: &mut [u8]) -> MpgSsize {
        if self.flags & READER_HANDLEIO != 0 {
            return match &mut self.io {
                IoInner::Handle(h) => h.read(buf),
                _ => -1,
            };
        }
        match &mut self.io {
            IoInner::Stream(s) => match s.read(buf) {
                Ok(n) => n as MpgSsize,
                Err(_) => -1,
            },
            _ => -1,
        }
    }
    /// `io_seek`: handle-I/O if `READER_HANDLEIO`, else the stream.
    pub fn io_seek(&mut self, offset: MpgOff, whence: i32) -> MpgOff {
        if self.flags & READER_HANDLEIO != 0 {
            return match &mut self.io {
                IoInner::Handle(h) => h.lseek(offset, whence),
                _ => -1,
            };
        }
        match &mut self.io {
            IoInner::Stream(s) => seek_pos(&mut **s, offset, whence),
            _ => -1,
        }
    }
    /// Whether a stream/handle is currently attached.
    pub fn has_io(&self) -> bool {
        !matches!(self.io, IoInner::None)
    }
}

/// Minimal stand-in for `mpg123_handle_t` (mpg123.h, dedup): only the
/// fields reader.c touches — `err`, frame counter `num`, `metaflags`,
/// `id3buf` — plus the `MPG123_SEEKBUFFER` param as a bool.
pub struct Reader {
    /// `reader_data_t` (rdat).
    pub rdat: ReaderData,
    /// `fr->err` (mpg123.h error enum values).
    pub err: i32,
    /// `fr->num`: number of the frame currently being read.
    pub num: MpgOff,
    /// `fr->metaflags` (`MPG123_NEW_ID3` is set for TAG files).
    pub metaflags: i32,
    /// `fr->id3buf`: last-128-bytes scratch filled by `get_fileinfo`.
    pub id3buf: [u8; 128],
    /// `fr->p.flags & MPG123_SEEKBUFFER` at open time.
    pub seek_buffer: bool,
    kind: ReaderKind,
}

impl Default for Reader {
    fn default() -> Self {
        Self::new()
    }
}

impl Reader {
    /// Fresh handle in the bad-reader state (C: handle creation ends in
    /// `open_bad` via `frame_fixed_reset`), pool prepped with the
    /// frame.c defaults (5 x 4096).
    pub fn new() -> Self {
        let mut r = Self {
            rdat: ReaderData::default(),
            err: MPG123_OK,
            num: 0,
            metaflags: 0,
            id3buf: [0; 128],
            seek_buffer: false,
            kind: ReaderKind::Bad,
        };
        r.rdat
            .buffer
            .prepare(DEFAULT_FEEDPOOL, DEFAULT_FEEDBUFFER);
        r.open_bad();
        r
    }

    /// Active reader kind (the vtable slot).
    pub fn kind(&self) -> ReaderKind {
        self.kind
    }

    // -- open / init ---------------------------------------------------

    /// `open_bad`: install the bad reader, clear flags, `filelen = -1`.
    pub fn open_bad(&mut self) {
        self.kind = ReaderKind::Bad;
        self.rdat.flags = 0;
        self.rdat.buffer.init();
        self.rdat.filelen = -1;
    }

    /// `open_finish` + `default_init` for plain streams. Returns
    /// `MPG123_OK` (0) or `-1` when init fails.
    fn open_finish(&mut self) -> i32 {
        self.kind = ReaderKind::Stream;
        if self.default_init() < 0 {
            return -1;
        }
        MPG123_OK
    }

    /// `open_stream(fr, path, fd)` — path branch. The C definition is
    /// absent from this tree (declared only); this reconstruction opens
    /// the file, records its fd, sets `READER_FD_OPENED` and finishes
    /// like `open_stream_handle`. `-1` when the file cannot be opened.
    pub fn open_stream(&mut self, path: &Path) -> i32 {
        match std::fs::File::open(path) {
            Ok(f) => {
                #[cfg(unix)]
                let fd = {
                    use std::os::unix::io::AsRawFd;
                    f.as_raw_fd()
                };
                #[cfg(not(unix))]
                let fd = -1;
                self.rdat.filelen = -1;
                self.rdat.filept = fd;
                self.rdat.flags = READER_FD_OPENED;
                self.rdat.io = IoInner::Stream(Box::new(f));
                self.open_finish()
            }
            Err(_) => MPG123_ERR,
        }
    }

    /// `open_stream_io`: plain stream over any `Read`+`Seek` source
    /// (not owned as an fd: `READER_FD_OPENED` stays clear).
    pub fn open_stream_io<R: Read + Seek + 'static>(&mut self, io: R) -> i32 {
        self.rdat.filelen = -1;
        self.rdat.filept = -1;
        self.rdat.flags = 0;
        self.rdat.io = IoInner::Stream(Box::new(io));
        self.open_finish()
    }

    /// `open_stream_handle` (reader.h): custom opaque handle I/O.
    pub fn open_stream_handle(&mut self, handle: Box<dyn HandleIo>) -> i32 {
        self.rdat.filelen = -1;
        self.rdat.filept = -1;
        self.rdat.flags = READER_HANDLEIO;
        self.rdat.io = IoInner::Handle(handle);
        self.open_finish()
    }

    /// Convenience: `open_stream_handle` with an owned handle value.
    pub fn open_stream_handle_obj<H: HandleIo + 'static>(&mut self, handle: H) -> i32 {
        self.open_stream_handle(Box::new(handle))
    }

    /// `open_feed` (reader.h): switch to the feed reader. Returns 0/-1.
    pub fn open_feed(&mut self) -> i32 {
        self.kind = ReaderKind::Feed;
        self.rdat.flags = 0;
        if self.feed_init() < 0 {
            return -1;
        }
        0
    }

    /// Factory: reader opened on a path (see [`Reader::open_stream`]).
    pub fn from_path(path: &Path) -> Result<Self, i32> {
        let mut r = Self::new();
        if r.open_stream(path) < 0 {
            Err(MPG123_ERR)
        } else {
            Ok(r)
        }
    }

    /// Factory: plain reader over a `Read`+`Seek` source.
    /// Call `seek_buffer = true` handling via [`Reader::from_io_seekbuffer`]
    /// when the source may be non-seekable.
    pub fn from_io<R: Read + Seek + 'static>(io: R) -> Result<Self, i32> {
        let mut r = Self::new();
        if r.open_stream_io(io) < 0 {
            Err(MPG123_ERR)
        } else {
            Ok(r)
        }
    }

    /// Factory: plain reader with the `MPG123_SEEKBUFFER` param set, so
    /// a non-seekable source switches to the buffered reader.
    pub fn from_io_seekbuffer<R: Read + Seek + 'static>(io: R) -> Result<Self, i32> {
        let mut r = Self::new();
        r.seek_buffer = true;
        if r.open_stream_io(io) < 0 {
            Err(MPG123_ERR)
        } else {
            Ok(r)
        }
    }

    /// Factory: reader over a custom handle-I/O object.
    pub fn from_handle<H: HandleIo + 'static>(handle: H) -> Result<Self, i32> {
        let mut r = Self::new();
        if r.open_stream_handle_obj(handle) < 0 {
            Err(MPG123_ERR)
        } else {
            Ok(r)
        }
    }

    /// Factory: feed reader (see [`Reader::open_feed`]).
    pub fn feed_reader() -> Self {
        let mut r = Self::new();
        let _ = r.open_feed();
        r
    }

    /// `feed_init`: empty chain, pool filled, buffered flag, len 0.
    fn feed_init(&mut self) -> i32 {
        self.rdat.buffer.init();
        let _ = self.rdat.buffer.fill_pool();
        self.rdat.filelen = 0;
        self.rdat.filepos = 0;
        self.rdat.flags |= READER_BUFFERED;
        0
    }

    /// `default_init`: probe the file (TAG-aware length), flag seekable
    /// streams, or switch to the buffered reader for non-seekable ones
    /// when seek-buffering is allowed.
    fn default_init(&mut self) -> i32 {
        self.rdat.filelen = self.get_fileinfo();
        self.rdat.filepos = 0;
        if self.rdat.filelen >= 0 {
            self.rdat.flags |= READER_SEEKABLE;
            if self.id3buf[..3] == *b"TAG" {
                self.rdat.flags |= READER_ID3TAG;
                self.metaflags |= MPG123_NEW_ID3;
            }
        } else if self.seek_buffer {
            if self.kind == ReaderKind::Stream {
                self.kind = ReaderKind::BufStream;
            } else {
                return -1;
            }
            self.rdat.buffer.init();
            self.rdat.filelen = 0;
            self.rdat.flags |= READER_BUFFERED;
        }
        0
    }

    /// `get_fileinfo`: length of the stream, minus a trailing ID3v1
    /// TAG; the last 128 bytes land in `id3buf`. `-1` on any failure.
    fn get_fileinfo(&mut self) -> MpgOff {
        let mut len = self.rdat.io_seek(0, SEEK_END);
        if len < 0 {
            return -1;
        }
        if self.rdat.io_seek(-128, SEEK_END) < 0 {
            return -1;
        }
        let mut buf = [0u8; 128];
        if self.plain_fullread(&mut buf) != 128 {
            return -1;
        }
        self.id3buf = buf;
        if self.id3buf[..3] == *b"TAG" {
            len -= 128;
        }
        if self.rdat.io_seek(0, SEEK_SET) < 0 {
            return -1;
        }
        if len <= 0 {
            return -1;
        }
        len
    }

    // -- low-level stream io -------------------------------------------

    /// `plain_read` = `io_read` (timeout variant is not in this reader).
    pub fn plain_read(&mut self, buf: &mut [u8]) -> MpgSsize {
        self.rdat.io_read(buf)
    }

    /// `stream_lseek`: seek and sync `filepos`; sets
    /// `err = MPG123_LSEEK_FAILED` and returns `MPG123_ERR` on failure.
    pub fn stream_lseek(&mut self, pos: MpgOff, whence: i32) -> MpgOff {
        let ret = self.rdat.io_seek(pos, whence);
        if ret >= 0 {
            self.rdat.filepos = ret;
            ret
        } else {
            self.err = MPG123_LSEEK_FAILED;
            MPG123_ERR as MpgOff
        }
    }

    /// `plain_fullread`: read until `buf` is full or EOF (`0`); `-1`
    /// (MPG123_ERR) on read error. Advances `filepos` unless buffered.
    pub fn plain_fullread(&mut self, buf: &mut [u8]) -> MpgSsize {
        let count = buf.len() as MpgSsize;
        let mut cnt: MpgSsize = 0;
        while cnt < count {
            let at = cnt as usize;
            let ret = {
                let (_, rest) = buf.split_at_mut(at);
                self.rdat.io_read(rest)
            };
            if ret < 0 {
                return MPG123_ERR as MpgSsize;
            }
            if ret == 0 {
                break;
            }
            if self.rdat.flags & READER_BUFFERED == 0 {
                self.rdat.filepos += ret;
            }
            cnt += ret;
        }
        cnt
    }

    /// `buffered_fullread`: top up the chain from the plain reader
    /// (4096-byte chunks) until the request fits or EOF, then give.
    fn buffered_fullread(&mut self, out: &mut [u8]) -> MpgSsize {
        let mut count = out.len() as MpgSsize;
        if self.rdat.buffer.size - self.rdat.buffer.pos < count {
            let mut readbuf = [0u8; 4096];
            let mut need = count - (self.rdat.buffer.size - self.rdat.buffer.pos);
            while need > 0 {
                let got = self.plain_fullread(&mut readbuf);
                if got < 0 {
                    return MPG123_ERR as MpgSsize;
                }
                if got > 0 && self.rdat.buffer.add(&readbuf[..got as usize]) != 0 {
                    return MPG123_ERR as MpgSsize;
                }
                need -= got;
                if got < readbuf.len() as MpgSsize {
                    break;
                }
            }
            let avail = self.rdat.buffer.size - self.rdat.buffer.pos;
            if avail < count {
                count = avail;
            }
        }
        let gotcount = self.rdat.buffer.give(&mut out[..count as usize]);
        if gotcount != count {
            return MPG123_ERR as MpgSsize;
        }
        gotcount
    }

    /// `feed_read`: give from the chain; a short give is an error
    /// (`MPG123_NEED_MORE` from `bc_give` propagates unchanged).
    fn feed_read(&mut self, out: &mut [u8]) -> MpgSsize {
        let count = out.len() as MpgSsize;
        let gotcount = self.rdat.buffer.give(out);
        if gotcount >= 0 && gotcount != count {
            return MPG123_ERR as MpgSsize;
        }
        gotcount
    }

    fn bad_fullread(&mut self) -> MpgSsize {
        self.err = MPG123_NO_READER;
        MPG123_ERR as MpgSsize
    }

    /// `rd->fullread` dispatch (bad / feed / plain / buffered).
    pub fn fullread(&mut self, out: &mut [u8]) -> MpgSsize {
        match self.kind {
            ReaderKind::Bad => self.bad_fullread(),
            ReaderKind::Feed => self.feed_read(out),
            ReaderKind::Stream => self.plain_fullread(out),
            ReaderKind::BufStream => self.buffered_fullread(out),
        }
    }

    // -- generic head/body ops ------------------------------------------

    /// `generic_head_read`: 4 bytes big-endian into `*newhead`.
    /// `TRUE` on success, `FALSE` on short read, `MPG123_NEED_MORE`
    /// when the feed reader ran dry, `MPG123_ERR` for the bad reader.
    pub fn head_read(&mut self, newhead: &mut u32) -> i32 {
        if self.kind == ReaderKind::Bad {
            self.err = MPG123_NO_READER;
            return MPG123_ERR;
        }
        let mut hbuf = [0u8; 4];
        let ret = self.fullread(&mut hbuf);
        if ret == MPG123_NEED_MORE as MpgSsize {
            return MPG123_NEED_MORE as i32;
        }
        if ret != 4 {
            return FALSE;
        }
        *newhead = u32::from_be_bytes(hbuf);
        TRUE
    }

    /// `generic_head_shift`: shift one byte into `*head` (32-bit).
    pub fn head_shift(&mut self, head: &mut u32) -> i32 {
        if self.kind == ReaderKind::Bad {
            self.err = MPG123_NO_READER;
            return MPG123_ERR;
        }
        let mut hbuf = [0u8; 1];
        let ret = self.fullread(&mut hbuf);
        if ret == MPG123_NEED_MORE as MpgSsize {
            return MPG123_NEED_MORE as i32;
        }
        if ret != 1 {
            return FALSE;
        }
        *head = ((*head << 8) | hbuf[0] as u32) & 0xffff_ffff;
        TRUE
    }

    /// `generic_read_frame_body`: `buf.len()` bytes or `MPG123_ERR`;
    /// returns the byte count on success.
    pub fn read_frame_body(&mut self, buf: &mut [u8]) -> i32 {
        if self.kind == ReaderKind::Bad {
            self.err = MPG123_NO_READER;
            return MPG123_ERR;
        }
        let size = buf.len() as MpgSsize;
        let l = self.fullread(buf);
        if l != size {
            return MPG123_ERR;
        }
        l as i32
    }

    // -- skip / back / tell / rewind -------------------------------------

    /// `stream_skip_bytes` (also the BufStream vtable entry):
    /// seekable → relative lseek; forward over a plain stream → read
    /// and discard in 1024-byte chunks; backward over a buffered
    /// stream → move the chain cursor if it fits, else `MPG123_NO_SEEK`.
    fn stream_skip_bytes(&mut self, mut len: MpgOff) -> MpgOff {
        if self.rdat.flags & READER_SEEKABLE != 0 {
            let ret = self.stream_lseek(len, SEEK_CUR);
            return if ret < 0 { MPG123_ERR as MpgOff } else { ret };
        }
        if len >= 0 {
            let mut buf = [0u8; 1024];
            while len > 0 {
                let num = if len < buf.len() as MpgOff {
                    len as usize
                } else {
                    buf.len()
                };
                let ret = self.fullread(&mut buf[..num]);
                if ret < 0 {
                    return ret;
                }
                if ret == 0 {
                    break;
                }
                len -= ret;
            }
            return self.tell();
        }
        if self.rdat.flags & READER_BUFFERED != 0 {
            if self.rdat.buffer.pos >= -len {
                self.rdat.buffer.pos += len;
                return self.tell();
            }
            self.err = MPG123_NO_SEEK;
            return MPG123_ERR as MpgOff;
        }
        self.err = MPG123_NO_SEEK;
        MPG123_ERR as MpgOff
    }

    /// `feed_skip_bytes`: chain skip; result is the absolute position
    /// (`fileoff + pos`) or a negative error/`MPG123_NEED_MORE`.
    fn feed_skip_bytes(&mut self, len: MpgOff) -> MpgOff {
        let res = self.rdat.buffer.skip(len);
        if res < 0 {
            return res;
        }
        self.rdat.buffer.fileoff + res
    }

    /// `skip_bytes` vtable dispatch. Returns the reached position
    /// (>= 0), `MPG123_ERR`, or `MPG123_NEED_MORE` (feed, short).
    pub fn skip_bytes(&mut self, len: MpgOff) -> MpgOff {
        match self.kind {
            ReaderKind::Bad => {
                self.err = MPG123_NO_READER;
                MPG123_ERR as MpgOff
            }
            ReaderKind::Feed => self.feed_skip_bytes(len),
            ReaderKind::Stream | ReaderKind::BufStream => self.stream_skip_bytes(len),
        }
    }

    /// `stream_back_bytes`: skip `-bytes` and verify the landing spot.
    fn stream_back_bytes(&mut self, bytes: MpgOff) -> i32 {
        let want = self.tell() - bytes;
        if want < 0 {
            return MPG123_ERR;
        }
        if self.stream_skip_bytes(-bytes) != want {
            return MPG123_ERR;
        }
        0
    }

    /// `feed_back_bytes`: positive → chain seekback; negative → the
    /// feed skip path (forward).
    fn feed_back_bytes(&mut self, bytes: MpgOff) -> i32 {
        if bytes >= 0 {
            return if self.rdat.buffer.seekback(bytes) >= 0 {
                0
            } else {
                MPG123_ERR
            };
        }
        if self.feed_skip_bytes(bytes.wrapping_neg()) >= 0 {
            0
        } else {
            MPG123_ERR
        }
    }

    /// `back_bytes` vtable dispatch: 0 on success, `MPG123_ERR` else.
    pub fn back_bytes(&mut self, bytes: MpgOff) -> i32 {
        match self.kind {
            ReaderKind::Bad => {
                self.err = MPG123_NO_READER;
                MPG123_ERR
            }
            ReaderKind::Feed => self.feed_back_bytes(bytes),
            ReaderKind::Stream | ReaderKind::BufStream => self.stream_back_bytes(bytes),
        }
    }

    /// `generic_tell` / `bad_tell`: buffered readers report
    /// `fileoff + pos` (and cache it in `filepos`); bad reader errors.
    pub fn tell(&mut self) -> MpgOff {
        if self.kind == ReaderKind::Bad {
            self.err = MPG123_NO_READER;
            return MPG123_ERR as MpgOff;
        }
        if self.rdat.flags & READER_BUFFERED != 0 {
            self.rdat.filepos = self.rdat.buffer.fileoff + self.rdat.buffer.pos;
        }
        self.rdat.filepos
    }

    /// `stream_rewind` (also the feed reader's vtable entry; no-op for
    /// the bad reader as `bad_rewind`).
    pub fn rewind(&mut self) {
        if self.kind == ReaderKind::Bad {
            return;
        }
        if self.rdat.flags & READER_SEEKABLE != 0 {
            self.rdat.filepos = self.stream_lseek(0, SEEK_SET);
            self.rdat.buffer.fileoff = self.rdat.filepos;
        }
        if self.rdat.flags & READER_BUFFERED != 0 {
            self.rdat.buffer.pos = 0;
            self.rdat.buffer.firstpos = 0;
            self.rdat.filepos = self.rdat.buffer.fileoff;
        }
    }

    // -- forget / feed control -------------------------------------------

    /// `buffered_forget` (the forget vtable entry of feed/buf-stream;
    /// the plain stream entry is NULL = no-op, kept here).
    fn buffered_forget(&mut self) {
        self.rdat.buffer.forget();
        self.rdat.filepos = self.rdat.buffer.fileoff + self.rdat.buffer.pos;
    }

    /// `forget` vtable entry: buffered kinds compact the chain.
    pub fn forget(&mut self) {
        match self.kind {
            ReaderKind::Feed | ReaderKind::BufStream => self.buffered_forget(),
            ReaderKind::Stream | ReaderKind::Bad => {}
        }
    }

    /// `feed_forget` (reader.h; declared but not defined in C — the
    /// feed reader's forget entry).
    pub fn feed_forget(&mut self) {
        self.buffered_forget();
    }

    /// `feed_more`: append externally supplied bytes to the chain.
    /// `MPG123_OK` on success, `MPG123_ERR` when the chain rejects.
    pub fn feed_more(&mut self, input: &[u8]) -> i32 {
        if self.rdat.buffer.add(input) != 0 {
            return MPG123_ERR;
        }
        MPG123_OK
    }

    /// `feed_set_pos`: if `pos` is inside the buffered span, move the
    /// cursor there and return the next wanted feed offset (chain end);
    /// otherwise reset the chain, anchor `fileoff` at `pos`, and
    /// return `pos`.
    pub fn feed_set_pos(&mut self, pos: MpgOff) -> MpgOff {
        let bc = &mut self.rdat.buffer;
        if pos >= bc.fileoff && pos - bc.fileoff < bc.size {
            bc.pos = pos - bc.fileoff;
            bc.fileoff + bc.size
        } else {
            bc.reset();
            bc.fileoff = pos;
            pos
        }
    }

    // -- seek_frame -------------------------------------------------------

    /// `stream_seek_frame` logic with the frame-index lookup
    /// (`frame_index_find`, frame.c) and frame reader (`read_frame`,
    /// parse.c) supplied as closures: `find` maps a wanted frame to
    /// `(seek_to, preframe)`, `read_frame` must advance `self.num` on
    /// success. Returns `MPG123_OK`/`MPG123_ERR` exactly like C.
    pub fn seek_frame_with<F, G>(&mut self, newframe: MpgOff, mut find: F, mut read_frame: G) -> i32
    where
        F: FnMut(&mut Self, MpgOff) -> (MpgOff, MpgOff),
        G: FnMut(&mut Self) -> bool,
    {
        match self.kind {
            ReaderKind::Bad => {
                self.err = MPG123_NO_READER;
                return MPG123_ERR;
            }
            ReaderKind::Feed => return MPG123_ERR,
            ReaderKind::Stream | ReaderKind::BufStream => {}
        }
        if self.rdat.flags & READER_SEEKABLE != 0 || newframe >= self.num {
            let (seek_to, preframe) = find(self, newframe);
            if self.num >= newframe || self.num < preframe {
                let to_skip = seek_to - self.tell();
                if self.skip_bytes(to_skip) != seek_to {
                    return MPG123_ERR;
                }
                self.num = preframe - 1;
            }
            while self.num < newframe {
                if !read_frame(self) {
                    break;
                }
            }
            MPG123_OK
        } else {
            self.err = MPG123_NO_SEEK;
            MPG123_ERR
        }
    }

    /// `seek_frame` vtable entry without index/frame hooks: the bad
    /// and feed readers and the no-seek branch behave as in C; the
    /// seekable/forward case cannot run without frame.c/parse.c and
    /// returns `MPG123_ERR` (stub — use [`Reader::seek_frame_with`]).
    pub fn seek_frame(&mut self, newframe: MpgOff) -> i32 {
        match self.kind {
            ReaderKind::Bad => {
                self.err = MPG123_NO_READER;
                MPG123_ERR
            }
            ReaderKind::Feed => MPG123_ERR,
            ReaderKind::Stream | ReaderKind::BufStream => {
                if self.rdat.flags & READER_SEEKABLE == 0 && newframe < self.num {
                    self.err = MPG123_NO_SEEK;
                }
                MPG123_ERR
            }
        }
    }

    // -- close --------------------------------------------------------------

    /// `stream_close` (all non-bad vtable entries): close the owned fd
    /// (by dropping the stream), reset a buffered chain, run the
    /// handle cleanup once. `bad_rewind`'s sibling `bad_close` is a
    /// no-op for the bad reader.
    pub fn close(&mut self) {
        if self.kind == ReaderKind::Bad {
            return;
        }
        if self.rdat.flags & READER_FD_OPENED != 0
            && matches!(self.rdat.io, IoInner::Stream(_))
        {
            self.rdat.io = IoInner::None;
        }
        self.rdat.filept = 0;
        if self.rdat.flags & READER_BUFFERED != 0 {
            self.rdat.buffer.reset();
        }
        if self.rdat.flags & READER_HANDLEIO != 0 {
            if let IoInner::Handle(mut h) =
                std::mem::replace(&mut self.rdat.io, IoInner::None)
            {
                h.cleanup();
            }
        }
    }

    /// `init` vtable entry (bad handled: `MPG123_ERR` + NO_READER).
    /// Used by the open_* paths internally; exposed for parity.
    pub fn init(&mut self) -> i32 {
        match self.kind {
            ReaderKind::Bad => {
                self.err = MPG123_NO_READER;
                MPG123_ERR
            }
            ReaderKind::Feed => self.feed_init(),
            ReaderKind::Stream | ReaderKind::BufStream => self.default_init(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::io::{Cursor, Error, ErrorKind, Seek, SeekFrom};
    use std::rc::Rc;

    fn bc(pool: usize, block: usize) -> BufferChain {
        let mut b = BufferChain::default();
        b.prepare(pool, block);
        b
    }

    /// Non-seekable source: reads work, every seek fails.
    struct NoSeek<R>(R);
    impl<R: Read> Read for NoSeek<R> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.0.read(buf)
        }
    }
    impl<R: Read> Seek for NoSeek<R> {
        fn seek(&mut self, _pos: SeekFrom) -> io::Result<u64> {
            Err(Error::new(ErrorKind::Unsupported, "no seek"))
        }
    }

    fn tagged_file() -> Vec<u8> {
        // 300 bytes payload + ID3v1 TAG block (128 bytes).
        let mut v: Vec<u8> = (0..300u32).map(|i| (i % 251) as u8).collect();
        v.extend_from_slice(b"TAG");
        v.extend(std::iter::repeat(0u8).take(125));
        v
    }

    fn plain_file() -> Vec<u8> {
        let mut v: Vec<u8> = (0..300u32).map(|i| (i % 251) as u8).collect();
        v.extend(std::iter::repeat(0u8).take(128));
        v
    }

    #[test]
    fn bc_add_give_across_buffers() {
        let mut b = bc(2, 4);
        // C: bc_prepare alone leaves the pool empty, and bc_append(size)
        // allocates max(size, bufblock) — so a bare add(10) is ONE buffy.
        // bc_reset (bc_fill_pool) pre-fills the pool with 2x4-byte buffies;
        // bc_alloc reuses those first (size is only a hint in C), which is
        // what produces the 4+4+2 chain exercised here.
        b.reset();
        assert_eq!(b.add(b"abcdefghij"), 0);
        assert_eq!(b.chain_buffers().len(), 3); // 4 + 4 + 2
        assert_eq!(b.size, 10);
        assert_eq!(b.fill(), 10);
        let mut out = [0u8; 6];
        assert_eq!(b.give(&mut out), 6);
        assert_eq!(&out, b"abcdef");
        assert_eq!(b.pos, 6);
        let mut out = [0u8; 4];
        assert_eq!(b.give(&mut out), 4);
        assert_eq!(&out, b"ghij");
    }

    #[test]
    fn bc_need_more_rewinds_to_firstpos() {
        let mut b = bc(0, 16);
        b.add(b"abcdef");
        let mut out = [0u8; 3];
        assert_eq!(b.give(&mut out), 3);
        b.firstpos = 0;
        let mut big = [0u8; 10];
        assert_eq!(b.give(&mut big), MPG123_NEED_MORE);
        assert_eq!(b.pos, 0); // rewound by need_more
        assert_eq!(b.give(&mut out), 3);
        assert_eq!(&out, b"abc");
    }

    #[test]
    fn bc_skip_and_seekback_bounds() {
        let mut b = bc(0, 16);
        b.add(b"abcdef");
        assert_eq!(b.skip(2), 2);
        assert_eq!(b.skip(10), MPG123_NEED_MORE);
        assert_eq!(b.pos, 0); // need_more reset to firstpos
        assert_eq!(b.skip(-1), MPG123_ERR as MpgSsize);
        assert_eq!(b.skip(3), 3);
        assert_eq!(b.seekback(2), 1);
        assert_eq!(b.seekback(5), MPG123_ERR as MpgSsize);
        assert_eq!(b.seekback(-1), MPG123_ERR as MpgSsize);
        assert_eq!(b.pos, 1);
    }

    #[test]
    fn bc_forget_shifts_fileoff_and_pools() {
        let mut b = bc(1, 4);
        // Pre-fill pool with one 4-byte buffy (see bc_add test): without
        // this C's bc_add(8) makes a single 8-byte buffy and bc_forget
        // (drops only buffies fully below pos) would drop nothing.
        b.reset();
        b.add(b"abcdefgh");
        let mut out = [0u8; 4];
        assert_eq!(b.give(&mut out), 4);
        b.forget();
        assert_eq!(b.fileoff, 4);
        assert_eq!(b.pos, 0);
        assert_eq!(b.size, 4);
        assert_eq!(b.firstpos, 0);
        assert_eq!(b.pool_fill(), 1);
        assert_eq!(b.chain_buffers().len(), 1);
        // next give reads the second buffer
        assert_eq!(b.give(&mut out), 4);
        assert_eq!(&out, b"efgh");
    }

    #[test]
    fn bc_pool_grow_shrink_on_reset() {
        let mut b = bc(3, 4);
        b.reset();
        assert_eq!(b.pool_fill(), 3);
        b.add(b"abcdefgh");
        b.poolsize(1, 4);
        b.reset();
        assert_eq!(b.pool_fill(), 1); // trimmed by fill_pool
        assert_eq!(b.size, 0);
        b.cleanup();
        assert_eq!(b.pool_fill(), 0);
    }

    #[test]
    fn bc_append_rejects_nonpositive() {
        let mut b = bc(0, 4);
        assert_eq!(b.append(0), -1);
        assert_eq!(b.append(-3), -1);
        assert_eq!(b.append(8), 0);
        assert_eq!(b.chain_buffers()[0].realsize, 8);
    }

    #[test]
    fn feed_reader_head_skip_back() {
        let mut r = Reader::feed_reader();
        assert_eq!(r.kind(), ReaderKind::Feed);
        assert_ne!(r.rdat.flags & READER_BUFFERED, 0);
        assert_eq!(r.feed_more(&[0xFF, 0xFB, 0x90, 0x00] ), MPG123_OK);
        let mut head = 0u32;
        assert_eq!(r.head_read(&mut head), TRUE);
        assert_eq!(head, 0xfffb9000);
        assert_eq!(r.tell(), 4);
        assert_eq!(r.back_bytes(2), 0);
        assert_eq!(r.tell(), 2);
        assert_eq!(r.skip_bytes(2), 4);
        assert_eq!(r.feed_more(&[1, 2, 3, 4]), MPG123_OK);
        let mut body = [0u8; 4];
        assert_eq!(r.read_frame_body(&mut body), 4);
        assert_eq!(body, [1, 2, 3, 4]);
        assert_eq!(r.tell(), 8);
    }

    #[test]
    fn feed_head_read_need_more_then_retry() {
        let mut r = Reader::feed_reader();
        assert_eq!(r.feed_more(&[0x11, 0x22]), MPG123_OK);
        let mut head = 0u32;
        assert_eq!(r.head_read(&mut head), MPG123_NEED_MORE as i32);
        assert_eq!(r.rdat.buffer.pos, 0); // reset to firstpos
        assert_eq!(r.feed_more(&[0x33, 0x44]), MPG123_OK);
        assert_eq!(r.head_read(&mut head), TRUE);
        assert_eq!(head, 0x11223344);
    }

    #[test]
    fn feed_set_pos_inside_and_outside() {
        let mut r = Reader::feed_reader();
        assert_eq!(r.feed_more(b"0123456789"), MPG123_OK);
        // inside: cursor moves, next feed wanted at chain end (10)
        assert_eq!(r.feed_set_pos(4), 10);
        assert_eq!(r.tell(), 4);
        let mut out = [0u8; 3];
        assert_eq!(r.fullread(&mut out), 3);
        assert_eq!(&out, b"456");
        // outside: chain reset, request exactly the new position
        assert_eq!(r.feed_set_pos(1000), 1000);
        assert_eq!(r.rdat.buffer.size, 0);
        assert_eq!(r.tell(), 1000);
        assert_eq!(r.feed_more(b"xy"), MPG123_OK);
        let mut out2 = [0u8; 2];
        assert_eq!(r.fullread(&mut out2), 2);
        assert_eq!(&out2, b"xy");
        assert_eq!(r.tell(), 1002);
    }

    #[test]
    fn feed_forget_compacts() {
        let mut r = Reader::feed_reader();
        r.rdat.buffer.poolsize(2, 4);
        // C: bc_poolsize only records params (reader.h) — the pool still
        // holds feed_init's 5x4096 buffies, and bc_alloc pops one of those
        // regardless of the size hint, so feed_more would make one big
        // buffy that bc_forget cannot drop at pos=4. Clear the pool and
        // refill it at the new bufblock (bc_cleanup + bc_fill_pool in C)
        // to get the intended 2x4-byte chain.
        r.rdat.buffer.cleanup();
        let _ = r.rdat.buffer.fill_pool();
        assert_eq!(r.feed_more(b"abcdefgh"), MPG123_OK);
        let mut out = [0u8; 4];
        assert_eq!(r.fullread(&mut out), 4);
        r.feed_forget();
        assert_eq!(r.rdat.buffer.fileoff, 4);
        assert_eq!(r.tell(), 4);
        let mut out2 = [0u8; 4];
        assert_eq!(r.fullread(&mut out2), 4);
        assert_eq!(&out2, b"efgh");
    }

    #[test]
    fn stream_tagged_fileinfo_and_seek() {
        let data = tagged_file();
        let mut r = Reader::from_io(Cursor::new(data.clone())).unwrap();
        assert_eq!(r.rdat.filelen, 300); // TAG excluded
        assert_ne!(r.rdat.flags & READER_SEEKABLE, 0);
        assert_ne!(r.rdat.flags & READER_ID3TAG, 0);
        assert_ne!(r.metaflags & MPG123_NEW_ID3, 0);
        assert_eq!(&r.id3buf[..3], b"TAG");
        let mut out = [0u8; 5];
        assert_eq!(r.fullread(&mut out), 5);
        assert_eq!(&out, &data[..5]);
        assert_eq!(r.tell(), 5);
        // seekable skip forward and back
        assert_eq!(r.skip_bytes(10), 15);
        assert_eq!(r.tell(), 15);
        assert_eq!(r.back_bytes(3), 0);
        assert_eq!(r.tell(), 12);
        let mut out2 = [0u8; 3];
        assert_eq!(r.fullread(&mut out2), 3);
        assert_eq!(&out2, &data[12..15]);
        r.rewind();
        assert_eq!(r.tell(), 0);
        // head read from the start
        let mut head = 0u32;
        assert_eq!(r.head_read(&mut head), TRUE);
        assert_eq!(head, u32::from_be_bytes([data[0], data[1], data[2], data[3]]));
    }

    #[test]
    fn stream_untagged_no_id3() {
        let mut r = Reader::from_io(Cursor::new(plain_file())).unwrap();
        assert_eq!(r.rdat.filelen, 428);
        assert_ne!(r.rdat.flags & READER_SEEKABLE, 0);
        assert_eq!(r.rdat.flags & READER_ID3TAG, 0);
        assert_eq!(r.metaflags & MPG123_NEW_ID3, 0);
    }

    #[test]
    fn stream_short_eof_reads() {
        let mut r = Reader::from_io(Cursor::new(tagged_file())).unwrap();
        assert_eq!(r.skip_bytes(295), 295);
        let mut out = [0u8; 10];
        // plain reader does not stop at filelen: TAG bytes follow.
        assert_eq!(r.fullread(&mut out), 10);
        assert_eq!(r.tell(), 305);
        let mut tail = vec![0u8; 200];
        let got = r.fullread(&mut tail);
        assert_eq!(got, 428 - 305); // to real EOF
        let mut one = [0u8; 1];
        assert_eq!(r.fullread(&mut one), 0);
    }

    #[test]
    fn nonseekable_seekbuffer_switches_to_buffered() {
        let data: Vec<u8> = (0..5000u32).map(|i| (i % 251) as u8).collect();
        let src = NoSeek(Cursor::new(data.clone()));
        let mut r = Reader::from_io_seekbuffer(src).unwrap();
        assert_eq!(r.kind(), ReaderKind::BufStream);
        assert_ne!(r.rdat.flags & READER_BUFFERED, 0);
        assert_eq!(r.rdat.filelen, 0);
        let mut out = vec![0u8; 100];
        assert_eq!(r.fullread(&mut out), 100);
        assert_eq!(&out[..], &data[..100]);
        assert_eq!(r.tell(), 100);
        // small step back inside the buffer works
        assert_eq!(r.back_bytes(40), 0);
        assert_eq!(r.tell(), 60);
        assert_eq!(r.skip_bytes(-10), 50);
        // too far back: NO_SEEK
        assert_eq!(r.skip_bytes(-1000), MPG123_ERR as MpgOff);
        assert_eq!(r.err, MPG123_NO_SEEK);
        // forget compacts; tell stays absolute. C quirk: bc_forget drops
        // only buffies FULLY below pos. buffered_fullread pulled one
        // 4096-byte buffy, only 50 bytes consumed — nothing dropped,
        // fileoff stays 0, but firstpos still advances to pos (C sets
        // bc->firstpos = bc->pos unconditionally at the end).
        r.forget();
        assert_eq!(r.tell(), 50);
        assert_eq!(r.rdat.buffer.fileoff, 0);
        assert_eq!(r.rdat.buffer.pos, 50);
        assert_eq!(r.rdat.buffer.firstpos, 50);
        assert_eq!(r.rdat.buffer.size, 4096);
        assert_eq!(r.rdat.buffer.chain_buffers().len(), 1);
        // Consume to the end of that buffy: now forget does drop it.
        assert_eq!(r.skip_bytes(4046), 4096);
        r.forget();
        assert_eq!(r.rdat.buffer.fileoff, 4096);
        assert_eq!(r.rdat.buffer.pos, 0);
        assert_eq!(r.rdat.buffer.size, 0);
        assert_eq!(r.tell(), 4096);
        assert_eq!(r.rdat.buffer.pool_fill(), 1);
        // Remaining data still reads correctly after the compaction.
        let mut tail = vec![0u8; 904];
        assert_eq!(r.fullread(&mut tail), 904);
        assert_eq!(tail.as_slice(), &data[4096..]);
        assert_eq!(r.tell(), 5000);
    }

    #[test]
    fn nonseekable_plain_skip_forward_only() {
        let data: Vec<u8> = (0..1000u32).map(|i| (i % 251) as u8).collect();
        let mut r = Reader::from_io(NoSeek(Cursor::new(data.clone()))).unwrap();
        assert_eq!(r.kind(), ReaderKind::Stream);
        assert_eq!(r.rdat.filelen, -1);
        assert_eq!(r.rdat.flags & READER_SEEKABLE, 0);
        assert_eq!(r.skip_bytes(100), 100);
        assert_eq!(r.tell(), 100);
        assert_eq!(r.skip_bytes(-5), MPG123_ERR as MpgOff);
        assert_eq!(r.err, MPG123_NO_SEEK);
        assert_eq!(r.back_bytes(10), MPG123_ERR);
        let mut out = [0u8; 4];
        assert_eq!(r.fullread(&mut out), 4);
        assert_eq!(&out, &data[100..104]);
    }

    #[test]
    fn bad_reader_all_ops_err() {
        let mut r = Reader::new();
        assert_eq!(r.kind(), ReaderKind::Bad);
        let mut buf = [0u8; 4];
        assert_eq!(r.fullread(&mut buf), MPG123_ERR as MpgSsize);
        assert_eq!(r.err, MPG123_NO_READER);
        let mut head = 0u32;
        assert_eq!(r.head_read(&mut head), MPG123_ERR);
        assert_eq!(r.head_shift(&mut head), MPG123_ERR);
        assert_eq!(r.skip_bytes(1), MPG123_ERR as MpgOff);
        assert_eq!(r.back_bytes(1), MPG123_ERR);
        assert_eq!(r.read_frame_body(&mut buf), MPG123_ERR);
        assert_eq!(r.tell(), MPG123_ERR as MpgOff);
        assert_eq!(r.seek_frame(3), MPG123_ERR);
        r.rewind(); // no-op, must not panic
        r.close(); // no-op
        r.forget(); // NULL vtable entry: no-op
    }

    struct CountingHandle {
        inner: Cursor<Vec<u8>>,
        cleaned: Rc<Cell<i32>>,
    }
    impl HandleIo for CountingHandle {
        fn read(&mut self, buf: &mut [u8]) -> MpgSsize {
            match self.inner.read(buf) {
                Ok(n) => n as MpgSsize,
                Err(_) => -1,
            }
        }
        fn lseek(&mut self, offset: MpgOff, whence: i32) -> MpgOff {
            seek_pos(&mut self.inner, offset, whence)
        }
        fn cleanup(&mut self) {
            self.cleaned.set(self.cleaned.get() + 1);
        }
    }

    #[test]
    fn handle_io_open_read_close_cleanup() {
        let cleaned = Rc::new(Cell::new(0));
        let h = CountingHandle {
            inner: Cursor::new(tagged_file()),
            cleaned: Rc::clone(&cleaned),
        };
        let mut r = Reader::from_handle(h).unwrap();
        assert_ne!(r.rdat.flags & READER_HANDLEIO, 0);
        assert_eq!(r.rdat.filelen, 300);
        assert_eq!(r.rdat.filept, -1);
        let mut out = [0u8; 4];
        assert_eq!(r.fullread(&mut out), 4);
        r.close();
        assert_eq!(cleaned.get(), 1);
        r.close(); // cleanup must not run twice
        assert_eq!(cleaned.get(), 1);
    }

    #[test]
    fn seek_frame_with_hooks() {
        let data = tagged_file();
        let mut r = Reader::from_io(Cursor::new(data)).unwrap();
        r.num = 0;
        // find: frame 2 lives at byte 8, preframe 0 (already there).
        let ret = r.seek_frame_with(
            2,
            |_r, _want| (8, 0),
            |r| {
                let mut b = [0u8; 4];
                if r.fullread(&mut b) == 4 {
                    r.num += 1;
                    true
                } else {
                    false
                }
            },
        );
        assert_eq!(ret, MPG123_OK);
        assert_eq!(r.num, 2);
        assert_eq!(r.tell(), 8);
        // seek back to frame 2 from frame 5: skip to seek_to, then read.
        r.num = 5;
        let ret = r.seek_frame_with(
            2,
            |_r, _want| (0, 0),
            |r| {
                let mut b = [0u8; 4];
                if r.fullread(&mut b) == 4 {
                    r.num += 1;
                    true
                } else {
                    false
                }
            },
        );
        assert_eq!(ret, MPG123_OK);
        assert_eq!(r.num, 2);
        // C: skip to seek_to=0, fr->num = preframe-1 = -1, then
        // while (num < 2) read_frame — read_frame does num++ (0 for the
        // first frame, parse.c), so frames 0,1,2 are read: 3*4 bytes.
        assert_eq!(r.tell(), 12);
    }

    #[test]
    fn seek_frame_no_seek_branch() {
        let data: Vec<u8> = (0..1000u32).map(|i| 0u8).collect();
        let mut r = Reader::from_io(NoSeek(Cursor::new(data))).unwrap();
        r.num = 5;
        assert_eq!(r.seek_frame(2), MPG123_ERR);
        assert_eq!(r.err, MPG123_NO_SEEK);
        let ret = r.seek_frame_with(2, |_r, _w| (0, 0), |_r| true);
        assert_eq!(ret, MPG123_ERR);
        assert_eq!(r.err, MPG123_NO_SEEK);
    }

    #[test]
    fn read_frame_body_short_is_err() {
        let mut r = Reader::from_io(Cursor::new(b"ab".to_vec())).unwrap();
        let mut buf = [0u8; 4];
        assert_eq!(r.read_frame_body(&mut buf), MPG123_ERR);
    }

    #[test]
    fn open_stream_path_real_file() {
        let dir = std::env::temp_dir();
        let path = dir.join(format!(
            "w3_b065_reader_test_{}.mp3",
            std::process::id()
        ));
        std::fs::write(&path, tagged_file()).unwrap();
        let mut r = Reader::from_path(&path).unwrap();
        assert_ne!(r.rdat.flags & READER_FD_OPENED, 0);
        assert_eq!(r.rdat.filelen, 300);
        let mut out = [0u8; 4];
        assert_eq!(r.fullread(&mut out), 4);
        r.close();
        assert_eq!(r.rdat.filept, 0);
        let _ = std::fs::remove_file(&path);
    }
}
