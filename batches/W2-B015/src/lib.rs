//! Порт `xash3d/engine/client/cl_demo.c` — запись и воспроизведение демо.
//!
//! Формат файла (байт-в-байт, little-endian, без выравнивания в потоке):
//! `demoheader_t` (144 байта) | данные секций (`demoentry_t` по 20 байт в описании)
//! | каталог в конце: `i32 numentries` + записи по 20 байт, offset — в заголовке.
//! Внутри секций — команды: `u8 cmd` + `f32 dt`, далее по типу команды
//! (последовательности netchan 7×i32, длина+данные и т.д.).
//!
//! FS/движок вынесены в локальные трейты [`DemoStream`]/[`DemoClock`] и
//! [`DemoEngineHooks`]; чистая логика формата/парсинга — настоящая.

use std::io::{self, Read, Seek, SeekFrom, Write};

// ---------------------------------------------------------------------------
// Константы из cl_demo.c (+ dedup-константы из чужих заголовков)
// ---------------------------------------------------------------------------

pub const DEM_UNKNOWN: u8 = 0; // unknown command
pub const DEM_NOREWIND: u8 = 1; // startup message
pub const DEM_READ: u8 = 2; // it's a normal network packet
pub const DEM_JUMPTIME: u8 = 3; // move the demostart time value forward by this amount
pub const DEM_USERDATA: u8 = 4; // userdata from the client.dll
pub const DEM_USERCMD: u8 = 5; // read usercmd_t
pub const DEM_STOP: u8 = 6; // end of time
pub const DEM_LASTCMD: u8 = DEM_STOP;

/// `demo_cmd[dem_lastcmd+1]` из оригинала.
pub const DEMO_CMD_NAMES: [&str; 7] = [
    "dem_unknown",
    "dem_norewind",
    "dem_read",
    "dem_jumptime",
    "dem_userdata",
    "dem_usercmd",
    "dem_stop",
];

pub const DEMO_STARTUP: i32 = 0; // this lump contains startup info needed to spawn into the server
pub const DEMO_NORMAL: i32 = 1; // this lump contains playback info of messages, etc., needed during playback.

/// `IDEMOHEADER` = (('M'<<24)+('E'<<16)+('D'<<8)+'I'); в LE-потоке байты `I D E M`.
pub const IDEMOHEADER: i32 = 0x4D45_4449;
pub const DEMO_PROTOCOL: i32 = 1;

/// dedup: `PROTOCOL_VERSION` из engine/common/protocol.h.
pub const PROTOCOL_VERSION: i32 = 48;
/// dedup: `NET_MAX_PAYLOAD` из engine/common/netchan.h.
pub const NET_MAX_PAYLOAD: i32 = 80_000;
/// dedup: `MAX_DEMOS` из engine/client/client.h.
pub const MAX_DEMOS: i32 = 32;
/// dedup: `CS_SIZE` из engine/common/common.h.
pub const CS_SIZE: usize = 64;
/// dedup: `CS_TIME` из engine/common/common.h.
pub const CS_TIME: usize = 16;

pub const DEMO_HEADER_SIZE: usize = 144; // 3*i32 + 64 + 64 + i32
pub const DEMO_ENTRY_SIZE: usize = 20; // i32 + f32 + 3*i32
pub const SEQUENCE_SIZE: usize = 28; // 7*i32
pub const CMD_HEADER_SIZE: usize = 5; // u8 + f32
pub const MAX_DIRECTORY_ENTRIES: i32 = 1024; // граница из CL_GetComment/CL_PlayDemo_f
pub const USERCMD_DATA_MAX: usize = 1024; // стековый буфер в CL_Write/ReadDemoUserCmd

// ---------------------------------------------------------------------------
// Трейты зависимостей (FS / время / движок)
// ---------------------------------------------------------------------------

/// Поток байт демофайла: чтение, запись, поиск (аналог `file_t*` + FS_Read/Write/Seek/Tell).
pub trait DemoStream: Read + Write + Seek {}
impl<T: Read + Write + Seek> DemoStream for T {}

/// Часы: запись — `cl.mtime[0]`, воспроизведение — `host.realtime + host.frametime`.
pub trait DemoClock {
    fn record_clock(&self) -> f32;
    fn playback_clock(&self) -> f32;
}

/// Ручные часы для тестов/инструментов.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ManualClock {
    pub record: f32,
    pub playback: f32,
}
impl DemoClock for ManualClock {
    fn record_clock(&self) -> f32 {
        self.record
    }
    fn playback_clock(&self) -> f32 {
        self.playback
    }
}

/// dedup: минимальная копия полей `cls.netchan` (netchan.h), нужных демо.
/// Порядок записи в файле — как в `CL_WriteDemoSequence`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NetchanSequences {
    pub incoming_sequence: i32,
    pub incoming_acknowledged: i32,
    pub incoming_reliable_acknowledged: i32,
    pub incoming_reliable_sequence: i32,
    pub outgoing_sequence: i32,
    pub reliable_sequence: i32,
    pub last_reliable_sequence: i32,
}

/// Движковые хуки. Реализации по умолчанию — нейтральные no-op: без реального
/// движка (game DLL, звук, меню, Cbuf) эти действия выполнить нельзя, но
/// вызывающая логика записи/воспроизведения при этом не падает и не меняет
/// состояния. Реальный движок переопределяет нужные методы.
pub trait DemoEngineHooks {
    /// `clgame.dllFuncs.pfnReset()`
    fn reset_game(&self) {}
    /// `Cbuf_InsertText()+Cbuf_Execute()` (напр. "fullupdate\n")
    fn execute_text(&self, _text: &str) {}
    /// `clgame.dllFuncs.pfnDemo_ReadBuffer(size, userbuf)` для `dem_userdata`.
    fn on_demo_read_buffer(&self, _data: &[u8]) {}
    /// Применение usercmd при воспроизведении: `MSG_ReadDeltaUsercmd` + prediction
    /// (полная часть `CL_ReadDemoUserCmd` при `!discard`).
    fn apply_usercmd(&self, _cmd: &ParsedUserCmd) {}
    /// `S_StopAllSounds()`
    fn stop_all_sounds(&self) {}
    /// `S_StopBackgroundTrack()`
    fn stop_background_track(&self) {}
    /// `CL_DemoCompleted()` целиком: changedemo, остановка, следующее демо/меню.
    fn demo_completed(&self) {}
    /// Сторонние эффекты `CL_StopPlayback` в движке (звук, состояние клиента).
    fn stop_playback_engine(&self) {}
    /// `Cvar_SetFloat("v_dark", 1.0f)` в `CL_StartDemos_f`.
    fn set_v_dark(&self, _value: f32) {}
    /// `Con_DrawString` в `CL_DrawDemoRecording`.
    fn draw_recording_string(&self, _text: &str) {}
}

// ---------------------------------------------------------------------------
// Ошибки
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub enum DemoError {
    Io(io::Error),
    /// ASSERT(cmd>=1 && cmd<=dem_lastcmd) в оригинале — здесь ошибка, а не abort.
    InvalidCmd(u8),
    /// `demohdr.id != IDEMOHEADER`
    NotDemo(i32),
    /// `net_protocol != PROTOCOL_VERSION || dem_protocol != DEMO_PROTOCOL`
    InvalidProtocol {
        net_protocol: i32,
        dem_protocol: i32,
        expected_net: i32,
        expected_dem: i32,
    },
    /// `numentries < 1 || numentries > 1024`
    InvalidDirectoryCount(i32),
    /// Отрицательный `directory_offset` в заголовке.
    InvalidDirectoryOffset(i32),
    /// `msglen < 0` в `CL_ReadRawNetworkData`.
    NegativeMessageLength(i32),
    /// `msglen > NET_MAX_PAYLOAD` (или отрицательный размер userdata).
    MessageTooLarge(i32),
    /// Сообщение больше переданного буфера (в C буфер обязан быть >= NET_MAX_PAYLOAD).
    BufferTooSmall { needed: usize, capacity: usize },
    /// Короткое чтение полезной нагрузки usercmd/userdata.
    InvalidUserCmdSize(u16),
    /// Не нашлось свободного имени demoNNNN (скан 0..10000 в `CL_Record_f`).
    NoFreeDemoSlot,
    /// Слишком короткий входной буфер для разбора заголовка/записи.
    Truncated(&'static str),
}

impl From<io::Error> for DemoError {
    fn from(e: io::Error) -> Self {
        DemoError::Io(e)
    }
}

impl std::fmt::Display for DemoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DemoError::Io(e) => write!(f, "io: {e}"),
            DemoError::InvalidCmd(c) => write!(f, "invalid demo cmd {c}"),
            DemoError::NotDemo(id) => write!(f, "not a demo file (id={id:#x})"),
            DemoError::InvalidProtocol {
                net_protocol,
                dem_protocol,
                expected_net,
                expected_dem,
            } => write!(
                f,
                "demo protocol outdated: network({net_protocol}) demo({dem_protocol}), \
                 expected network({expected_net}) demo({expected_dem})"
            ),
            DemoError::InvalidDirectoryCount(n) => {
                write!(f, "demo had bogus # of directory entries: {n}")
            }
            DemoError::InvalidDirectoryOffset(o) => write!(f, "invalid directory offset {o}"),
            DemoError::NegativeMessageLength(n) => write!(f, "demo message length < 0 ({n})"),
            DemoError::MessageTooLarge(n) => write!(f, "demo message too large ({n})"),
            DemoError::BufferTooSmall { needed, capacity } => {
                write!(f, "demo message {needed} > buffer {capacity}")
            }
            DemoError::InvalidUserCmdSize(n) => write!(f, "usercmd size too large ({n})"),
            DemoError::NoFreeDemoSlot => write!(f, "no free slots for demo recording"),
            DemoError::Truncated(what) => write!(f, "truncated {what}"),
        }
    }
}
impl std::error::Error for DemoError {}

type Result<T> = std::result::Result<T, DemoError>;

// ---------------------------------------------------------------------------
// Фиксированные строки [N] (Q_strncpy-семантика: усечение с NUL в конце)
// ---------------------------------------------------------------------------

fn fixed_from_str(s: &str, dst: &mut [u8]) {
    dst.fill(0);
    let bytes = s.as_bytes();
    let n = bytes.len().min(dst.len().saturating_sub(1));
    dst[..n].copy_from_slice(&bytes[..n]);
}

fn fixed_to_string(src: &[u8]) -> String {
    let end = src.iter().position(|&b| b == 0).unwrap_or(src.len());
    String::from_utf8_lossy(&src[..end]).into_owned()
}

// ---------------------------------------------------------------------------
// demoheader_t / demoentry_t
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DemoHeader {
    pub id: i32,
    pub dem_protocol: i32,
    pub net_protocol: i32,
    pub mapname: [u8; 64],
    pub gamedir: [u8; 64],
    pub directory_offset: i32,
}

impl Default for DemoHeader {
    fn default() -> Self {
        // Q_memset(&demo.header, 0, ...) в CL_WriteDemoHeader.
        DemoHeader {
            id: 0,
            dem_protocol: 0,
            net_protocol: 0,
            mapname: [0; 64],
            gamedir: [0; 64],
            directory_offset: 0,
        }
    }
}

impl DemoHeader {
    pub fn new(mapname: &str, gamedir: &str, net_protocol: i32) -> Self {
        let mut h = DemoHeader {
            id: IDEMOHEADER,
            dem_protocol: DEMO_PROTOCOL,
            net_protocol,
            ..Default::default()
        };
        fixed_from_str(mapname, &mut h.mapname);
        fixed_from_str(gamedir, &mut h.gamedir);
        h
    }

    pub fn mapname_str(&self) -> String {
        fixed_to_string(&self.mapname)
    }
    pub fn gamedir_str(&self) -> String {
        fixed_to_string(&self.gamedir)
    }

    pub fn to_bytes(&self) -> [u8; DEMO_HEADER_SIZE] {
        let mut b = [0u8; DEMO_HEADER_SIZE];
        b[0..4].copy_from_slice(&self.id.to_le_bytes());
        b[4..8].copy_from_slice(&self.dem_protocol.to_le_bytes());
        b[8..12].copy_from_slice(&self.net_protocol.to_le_bytes());
        b[12..76].copy_from_slice(&self.mapname);
        b[76..140].copy_from_slice(&self.gamedir);
        b[140..144].copy_from_slice(&self.directory_offset.to_le_bytes());
        b
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < DEMO_HEADER_SIZE {
            return Err(DemoError::Truncated("demoheader_t"));
        }
        let rd = |o: usize| i32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
        let mut mapname = [0u8; 64];
        let mut gamedir = [0u8; 64];
        mapname.copy_from_slice(&bytes[12..76]);
        gamedir.copy_from_slice(&bytes[76..140]);
        Ok(DemoHeader {
            id: rd(0),
            dem_protocol: rd(4),
            net_protocol: rd(8),
            mapname,
            gamedir,
            directory_offset: rd(140),
        })
    }

    pub fn write_to<W: Write>(&self, w: &mut W) -> Result<()> {
        w.write_all(&self.to_bytes())?;
        Ok(())
    }

    pub fn read_from<R: Read>(r: &mut R) -> Result<Self> {
        let mut buf = [0u8; DEMO_HEADER_SIZE];
        r.read_exact(&mut buf)?;
        Self::from_bytes(&buf)
    }

    /// Проверки из `CL_PlayDemo_f` / `CL_GetComment` (тот же порядок).
    pub fn validate(&self, expected_net_protocol: i32) -> Result<()> {
        if self.id != IDEMOHEADER {
            return Err(DemoError::NotDemo(self.id));
        }
        if self.net_protocol != expected_net_protocol || self.dem_protocol != DEMO_PROTOCOL {
            return Err(DemoError::InvalidProtocol {
                net_protocol: self.net_protocol,
                dem_protocol: self.dem_protocol,
                expected_net: expected_net_protocol,
                expected_dem: DEMO_PROTOCOL,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DemoEntry {
    pub entrytype: i32, // DEMO_STARTUP or DEMO_NORMAL
    pub playback_time: f32,
    pub playback_frames: i32,
    pub offset: i32,
    pub length: i32,
}

impl DemoEntry {
    pub fn to_bytes(&self) -> [u8; DEMO_ENTRY_SIZE] {
        let mut b = [0u8; DEMO_ENTRY_SIZE];
        b[0..4].copy_from_slice(&self.entrytype.to_le_bytes());
        b[4..8].copy_from_slice(&self.playback_time.to_le_bytes());
        b[8..12].copy_from_slice(&self.playback_frames.to_le_bytes());
        b[12..16].copy_from_slice(&self.offset.to_le_bytes());
        b[16..20].copy_from_slice(&self.length.to_le_bytes());
        b
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < DEMO_ENTRY_SIZE {
            return Err(DemoError::Truncated("demoentry_t"));
        }
        let rd = |o: usize| i32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
        Ok(DemoEntry {
            entrytype: rd(0),
            playback_time: f32::from_le_bytes(bytes[4..8].try_into().unwrap()),
            playback_frames: rd(8),
            offset: rd(12),
            length: rd(16),
        })
    }

    pub fn write_to<W: Write>(&self, w: &mut W) -> Result<()> {
        w.write_all(&self.to_bytes())?;
        Ok(())
    }

    pub fn read_from<R: Read>(r: &mut R) -> Result<Self> {
        let mut buf = [0u8; DEMO_ENTRY_SIZE];
        r.read_exact(&mut buf)?;
        Self::from_bytes(&buf)
    }
}

/// Каталог целиком (аналог `demodirectory_t`), читается по `directory_offset`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DemoDirectory {
    pub entries: Vec<DemoEntry>,
}

impl DemoDirectory {
    pub fn numentries(&self) -> i32 {
        self.entries.len() as i32
    }

    pub fn write_to<W: Write>(&self, w: &mut W) -> Result<()> {
        w.write_all(&self.numentries().to_le_bytes())?;
        for e in &self.entries {
            e.write_to(w)?;
        }
        Ok(())
    }

    /// Читает `i32 numentries` + записи; граница 1..=1024 как в оригинале.
    pub fn read_from<R: Read>(r: &mut R) -> Result<Self> {
        let mut raw = [0u8; 4];
        r.read_exact(&mut raw)?;
        let numentries = i32::from_le_bytes(raw);
        if !(1..=MAX_DIRECTORY_ENTRIES).contains(&numentries) {
            return Err(DemoError::InvalidDirectoryCount(numentries));
        }
        let mut entries = Vec::with_capacity(numentries as usize);
        for _ in 0..numentries {
            entries.push(DemoEntry::read_from(r)?);
        }
        Ok(DemoDirectory { entries })
    }
}

/// Результат разбора всего файла (чистая часть `CL_PlayDemo_f`/`CL_GetComment`).
#[derive(Clone, Debug, PartialEq)]
pub struct ParsedDemo {
    pub header: DemoHeader,
    pub directory: DemoDirectory,
}

/// Заголовок + каталог по `directory_offset`; проверки в порядке оригинала:
/// id -> протоколы -> seek(directory_offset) -> numentries -> записи.
pub fn parse_demo_file<R: Read + Seek>(
    r: &mut R,
    expected_net_protocol: i32,
) -> Result<ParsedDemo> {
    let header = DemoHeader::read_from(r)?;
    header.validate(expected_net_protocol)?;
    if header.directory_offset < 0 {
        return Err(DemoError::InvalidDirectoryOffset(
            header.directory_offset,
        ));
    }
    r.seek(SeekFrom::Start(header.directory_offset as u64))?;
    let directory = DemoDirectory::read_from(r)?;
    Ok(ParsedDemo { header, directory })
}

// ---------------------------------------------------------------------------
// Заголовок команды и последовательности
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DemoCmdHeader {
    pub cmd: u8,
    pub dt: f32,
}

impl DemoCmdHeader {
    pub fn to_bytes(&self) -> [u8; CMD_HEADER_SIZE] {
        let mut b = [0u8; CMD_HEADER_SIZE];
        b[0] = self.cmd;
        b[1..5].copy_from_slice(&self.dt.to_le_bytes());
        b
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < CMD_HEADER_SIZE {
            return Err(DemoError::Truncated("demo cmd header"));
        }
        let cmd = bytes[0];
        if !(1..=DEM_LASTCMD).contains(&cmd) {
            return Err(DemoError::InvalidCmd(cmd));
        }
        Ok(DemoCmdHeader {
            cmd,
            dt: f32::from_le_bytes(bytes[1..5].try_into().unwrap()),
        })
    }

    pub fn write_to<W: Write>(&self, w: &mut W) -> Result<()> {
        if !(1..=DEM_LASTCMD).contains(&self.cmd) {
            return Err(DemoError::InvalidCmd(self.cmd));
        }
        w.write_all(&self.to_bytes())?;
        Ok(())
    }

    pub fn read_from<R: Read>(r: &mut R) -> Result<Self> {
        let mut buf = [0u8; CMD_HEADER_SIZE];
        r.read_exact(&mut buf)?;
        Self::from_bytes(&buf)
    }
}

/// `CL_WriteDemoCmdHeader`: cmd + (record_clock - starttime).
pub fn write_demo_cmd_header<W: Write>(
    stream: &mut W,
    cmd: u8,
    record_clock: f32,
    starttime: f32,
) -> Result<()> {
    DemoCmdHeader {
        cmd,
        dt: record_clock - starttime,
    }
    .write_to(stream)
}

/// `CL_ReadDemoCmdHeader`.
pub fn read_demo_cmd_header<R: Read>(stream: &mut R) -> Result<DemoCmdHeader> {
    DemoCmdHeader::read_from(stream)
}

impl NetchanSequences {
    pub fn to_bytes(&self) -> [u8; SEQUENCE_SIZE] {
        let mut b = [0u8; SEQUENCE_SIZE];
        let fields = [
            self.incoming_sequence,
            self.incoming_acknowledged,
            self.incoming_reliable_acknowledged,
            self.incoming_reliable_sequence,
            self.outgoing_sequence,
            self.reliable_sequence,
            self.last_reliable_sequence,
        ];
        for (i, v) in fields.iter().enumerate() {
            b[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        b
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < SEQUENCE_SIZE {
            return Err(DemoError::Truncated("netchan sequences"));
        }
        let rd = |i: usize| i32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        Ok(NetchanSequences {
            incoming_sequence: rd(0),
            incoming_acknowledged: rd(1),
            incoming_reliable_acknowledged: rd(2),
            incoming_reliable_sequence: rd(3),
            outgoing_sequence: rd(4),
            reliable_sequence: rd(5),
            last_reliable_sequence: rd(6),
        })
    }

    pub fn write_to<W: Write>(&self, w: &mut W) -> Result<()> {
        w.write_all(&self.to_bytes())?;
        Ok(())
    }

    pub fn read_from<R: Read>(r: &mut R) -> Result<Self> {
        let mut buf = [0u8; SEQUENCE_SIZE];
        r.read_exact(&mut buf)?;
        Self::from_bytes(&buf)
    }
}

/// `CL_WriteDemoSequence`.
pub fn write_demo_sequence<W: Write>(stream: &mut W, seq: &NetchanSequences) -> Result<()> {
    seq.write_to(stream)
}

/// `CL_ReadDemoSequence`: при `discard` вызывающий просто игнорирует результат
/// (в движке поля netchan не трогаются).
pub fn read_demo_sequence<R: Read>(stream: &mut R, _discard: bool) -> Result<NetchanSequences> {
    NetchanSequences::read_from(stream)
}

// ---------------------------------------------------------------------------
// Состояние (аналог глобального `demo`)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DemoState {
    pub header: DemoHeader,
    pub entries: Vec<DemoEntry>,
    /// Индекс текущей записи воспроизведения (`demo.entryIndex`, i32 как в C).
    pub entry_index: i32,
    /// Индекс записи, на которую указывает `demo.entry`.
    pub entry: usize,
    pub framecount: i32,
    pub starttime: f32,
    pub realstarttime: f32,
}

impl DemoState {
    pub fn directory(&self) -> DemoDirectory {
        DemoDirectory {
            entries: self.entries.clone(),
        }
    }
    pub fn current_entry(&self) -> Option<&DemoEntry> {
        self.entries.get(self.entry)
    }
}

// ---------------------------------------------------------------------------
// Запись
// ---------------------------------------------------------------------------

/// `CL_WriteDemoJumpTime`: `starttime = record_clock`, затем заголовок dem_jumptime.
pub fn write_demo_jump_time<W: Write, C: DemoClock>(
    stream: &mut W,
    state: &mut DemoState,
    clock: &C,
) -> Result<()> {
    state.starttime = clock.record_clock();
    write_demo_cmd_header(stream, DEM_JUMPTIME, clock.record_clock(), state.starttime)
}

/// `CL_WriteDemoMessage`: заголовок(dem_norewind|dem_read) + sequence + i32 len + данные.
/// `startup=true` — файл/семантика стартовой секции: framecount не растёт (в C файл
/// выбирается по этому флагу, здесь поток передаёт вызывающий). `start` — пропуск
/// префикса сетевого пакета в `msg`, как `BF_GetNumBytesWritten(msg)-start`.
/// Возвращает `true`, если что-то записано (`swlen>0`).
#[allow(clippy::too_many_arguments)]
pub fn write_demo_message<W: Write, C: DemoClock>(
    stream: &mut W,
    state: &mut DemoState,
    clock: &C,
    sequences: &NetchanSequences,
    startup: bool,
    start: usize,
    msg: &[u8],
    is_active: bool,
) -> Result<bool> {
    let swlen = msg.len().saturating_sub(start);
    if swlen == 0 || start > msg.len() {
        return Ok(false);
    }
    if !startup {
        state.framecount += 1;
    }
    let cmd = if is_active { DEM_READ } else { DEM_NOREWIND };
    write_demo_cmd_header(stream, cmd, clock.record_clock(), state.starttime)?;
    write_demo_sequence(stream, sequences)?;
    stream.write_all(&(swlen as i32).to_le_bytes())?;
    stream.write_all(&msg[start..])?;
    Ok(true)
}

/// `CL_WriteDemoUserMessage`: заголовок dem_userdata + i32 size + данные.
/// Пустой буфер — пропуск, как при `!buffer || size<=0`.
pub fn write_demo_user_message<W: Write, C: DemoClock>(
    stream: &mut W,
    state: &DemoState,
    clock: &C,
    buffer: &[u8],
) -> Result<bool> {
    if buffer.is_empty() {
        return Ok(false);
    }
    write_demo_cmd_header(stream, DEM_USERDATA, clock.record_clock(), state.starttime)?;
    stream.write_all(&(buffer.len() as i32).to_le_bytes())?;
    stream.write_all(buffer)?;
    Ok(true)
}

/// Разобранная запись `dem_usercmd` (сырые байты уже закодированного usercmd_t).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedUserCmd {
    pub outgoing_sequence: i32,
    pub cmdnumber: i32,
    pub data: Vec<u8>,
}

/// Фрейминг `CL_WriteDemoUserCmd` без кодирования usercmd_t (кодирование —
/// `CL_WriteUsercmd`/`BF_*`, движковая часть): заголовок + i32 outgoing_sequence
/// + i32 cmdnumber + u16 bytes + data. `encoded` — готовые байты usercmd.
pub fn write_demo_usercmd<W: Write, C: DemoClock>(
    stream: &mut W,
    state: &DemoState,
    clock: &C,
    outgoing_sequence: i32,
    cmdnumber: i32,
    encoded: &[u8],
) -> Result<()> {
    if encoded.len() > USERCMD_DATA_MAX {
        return Err(DemoError::InvalidUserCmdSize(encoded.len() as u16));
    }
    write_demo_cmd_header(stream, DEM_USERCMD, clock.record_clock(), state.starttime)?;
    stream.write_all(&outgoing_sequence.to_le_bytes())?;
    stream.write_all(&cmdnumber.to_le_bytes())?;
    stream.write_all(&(encoded.len() as u16).to_le_bytes())?;
    stream.write_all(encoded)?;
    Ok(())
}

/// Фрейминг `CL_ReadDemoUserCmd` без применения: читает поля и данные; при
/// `!discard` зовёт движковый хук [`DemoEngineHooks::apply_usercmd`] (по умолчанию no-op).
pub fn read_demo_usercmd<R: Read, H: DemoEngineHooks>(
    stream: &mut R,
    discard: bool,
    hooks: &H,
) -> Result<ParsedUserCmd> {
    let mut raw = [0u8; 4];
    let mut read_i32 = |s: &mut R| -> Result<i32> {
        s.read_exact(&mut raw)?;
        Ok(i32::from_le_bytes(raw))
    };
    let outgoing_sequence = read_i32(stream)?;
    let cmdnumber = read_i32(stream)?;
    let mut b2 = [0u8; 2];
    stream.read_exact(&mut b2)?;
    let bytes = u16::from_le_bytes(b2);
    if bytes as usize > USERCMD_DATA_MAX {
        return Err(DemoError::InvalidUserCmdSize(bytes));
    }
    let mut data = vec![0u8; bytes as usize];
    stream.read_exact(&mut data)?;
    let parsed = ParsedUserCmd {
        outgoing_sequence,
        cmdnumber,
        data,
    };
    if !discard {
        hooks.apply_usercmd(&parsed);
    }
    Ok(parsed)
}

/// `CL_WriteDemoHeader`: заголовок в демофайл, секция 0 = спул стартовых сообщений
/// из `demoheader.tmp` (поток `spool`, заканчивается записью dem_stop по текущей
/// позиции), секция 1 = обычные данные с первым dem_jumptime.
/// Движковые хвосты (`pfnReset`, "fullupdate") — через хуки.
pub fn write_demo_header<D, S, C, H>(
    demofile: &mut D,
    spool: &mut S,
    state: &mut DemoState,
    mapname: &str,
    gamedir: &str,
    net_protocol: i32,
    clock: &C,
    hooks: &H,
) -> Result<()>
where
    D: DemoStream,
    S: DemoStream,
    C: DemoClock,
    H: DemoEngineHooks,
{
    *state = DemoState::default();
    state.header = DemoHeader::new(mapname, gamedir, net_protocol);
    state.header.write_to(demofile)?;

    state.entries = vec![
        DemoEntry {
            entrytype: DEMO_STARTUP,
            playback_time: 0.0,
            ..Default::default()
        },
        DemoEntry {
            entrytype: DEMO_NORMAL,
            playback_time: 0.0,
            ..Default::default()
        },
    ];
    state.entry = 0;
    state.entries[0].offset = demofile.stream_position()? as i32;

    // finish off the startup info: dem_stop в спул по текущей позиции.
    write_demo_cmd_header(
        spool,
        DEM_STOP,
        clock.record_clock(),
        state.starttime,
    )?;

    // Копия спула целиком в демофайл; позиция спула восстанавливается (savepos).
    let savepos = spool.stream_position()?;
    spool.seek(SeekFrom::Start(0))?;
    io::copy(&mut Read::take(&mut *spool, savepos), &mut *demofile)?;
    spool.seek(SeekFrom::Start(savepos))?;

    state.starttime = clock.record_clock();
    state.realstarttime = state.starttime;
    state.framecount = 0;

    let curpos = demofile.stream_position()? as i32;
    state.entries[0].length = curpos - state.entries[0].offset;

    state.entry = 1;
    state.entries[1].offset = demofile.stream_position()? as i32;
    write_demo_cmd_header(
        demofile,
        DEM_JUMPTIME,
        clock.record_clock(),
        state.starttime,
    )?;

    hooks.reset_game();
    hooks.execute_text("fullupdate\n");
    Ok(())
}

/// Итог `CL_StopRecord`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StopRecordSummary {
    pub directory_offset: i32,
    pub playback_time: f32,
    pub playback_frames: i32,
}

/// `CL_StopRecord`: dem_stop, закрыть текущую запись, записать каталог,
/// переписать заголовок с `directory_offset`, закрыть файл — закрытие на вызывающем.
/// Движковый `pfnReset` между dem_stop и подсчётом позиции — через хуки.
pub fn stop_record<D, C, H>(
    demofile: &mut D,
    state: &mut DemoState,
    clock: &C,
    hooks: &H,
) -> Result<StopRecordSummary>
where
    D: DemoStream,
    C: DemoClock,
    H: DemoEngineHooks,
{
    write_demo_cmd_header(
        demofile,
        DEM_STOP,
        clock.record_clock(),
        state.starttime,
    )?;
    let stoptime = clock.record_clock();
    hooks.reset_game();

    let curpos = demofile.stream_position()? as i32;
    let playback_time = stoptime - state.realstarttime;
    let playback_frames = state.framecount;
    if let Some(entry) = state.entries.get_mut(state.entry) {
        entry.length = curpos - entry.offset;
        entry.playback_time = playback_time;
        entry.playback_frames = playback_frames;
    }

    state.directory().write_to(demofile)?;

    state.header.directory_offset = curpos;
    demofile.seek(SeekFrom::Start(0))?;
    state.header.write_to(demofile)?;

    Ok(StopRecordSummary {
        directory_offset: curpos,
        playback_time,
        playback_frames,
    })
}

/// Строка `CL_DrawDemoRecording` (чистое форматирование; отрисовка — хук).
pub fn format_demo_recording(demoname: &str, file_pos: u64) -> String {
    format!("RECORDING {demoname}: {}k", file_pos / 1024)
}

/// `CL_DrawDemoRecording` без проверки developer/recording (это глобальное состояние движка).
pub fn draw_demo_recording<H: DemoEngineHooks>(demoname: &str, file_pos: u64, hooks: &H) {
    hooks.draw_recording_string(&format_demo_recording(demoname, file_pos));
}

// ---------------------------------------------------------------------------
// Воспроизведение
// ---------------------------------------------------------------------------

/// Контекст из глобального состояния движка (`CL_DemoReadMessage`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlaybackCtx {
    /// Сверно `( !background && (paused || key_dest!=game) ) || key_dest==console`.
    pub paused: bool,
    /// `cls.changelevel`
    pub changelevel: bool,
    /// `host.frametime`
    pub frametime: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaybackResult {
    /// Прочитано обычное сетевое сообщение, байт — в буфере.
    Message(usize),
    /// Ещё не время этого сообщения (позиция потока откачена, как в C).
    NotYet,
    /// Пауза: `starttime += frametime`, ничего не прочитано.
    Paused,
    /// Демо завершено/битое (в C — `CL_DemoCompleted` + `false`).
    Completed,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DemoPlayer {
    pub state: DemoState,
    /// Текущие последовательности netchan (dedup), обновляются из потока.
    pub sequences: NetchanSequences,
    /// Есть ли открытый демофайл (`cls.demofile != NULL`).
    pub has_file: bool,
}

/// `CL_ReadRawNetworkData`: i32 msglen + payload. Ошибки-терминаторы оригинала
/// (msglen<0, msglen>NET_MAX_PAYLOAD, короткое чтение данных) — отдельные варианты.
pub fn read_raw_network_data<R: Read>(stream: &mut R, buffer: &mut [u8]) -> Result<usize> {
    let mut raw = [0u8; 4];
    stream.read_exact(&mut raw)?;
    let msglen = i32::from_le_bytes(raw);
    if msglen < 0 {
        return Err(DemoError::NegativeMessageLength(msglen));
    }
    if msglen > NET_MAX_PAYLOAD {
        return Err(DemoError::MessageTooLarge(msglen));
    }
    let msglen = msglen as usize;
    // msglen < 8 в C — лишь D_NOTE "runt demo message", чтение продолжается.
    if msglen > buffer.len() {
        return Err(DemoError::BufferTooSmall {
            needed: msglen,
            capacity: buffer.len(),
        });
    }
    if msglen > 0 {
        stream.read_exact(&mut buffer[..msglen])?;
    }
    Ok(msglen)
}

impl DemoPlayer {
    pub fn new(parsed: ParsedDemo, playback_clock: f32) -> Self {
        let mut state = DemoState {
            header: parsed.header,
            entries: parsed.directory.entries,
            ..Default::default()
        };
        state.entry_index = 0;
        state.entry = 0;
        state.starttime = playback_clock;
        DemoPlayer {
            state,
            sequences: NetchanSequences::default(),
            has_file: true,
        }
    }

    /// `CL_DemoMoveToNextSection`: `false` — секции кончились (вызван хук завершения).
    pub fn move_to_next_section<S, C, H>(
        &mut self,
        stream: &mut S,
        clock: &C,
        hooks: &H,
    ) -> Result<bool>
    where
        S: Seek,
        C: DemoClock,
        H: DemoEngineHooks,
    {
        self.state.entry_index += 1;
        if self.state.entry_index >= self.state.entries.len() as i32 {
            hooks.demo_completed();
            return Ok(false);
        }
        let idx = self.state.entry_index as usize;
        self.state.entry = idx;
        let offset = self.state.entries[idx].offset;
        if offset < 0 {
            return Err(DemoError::InvalidDirectoryOffset(offset));
        }
        stream.seek(SeekFrom::Start(offset as u64))?;
        self.state.starttime = clock.playback_clock();
        self.state.framecount = 0;
        Ok(true)
    }

    /// `CL_StopPlayback` (локальная часть): очистить состояние; звуки и прочее — хук.
    pub fn stop_playback<H: DemoEngineHooks>(&mut self, hooks: &H) {
        self.has_file = false;
        self.state.framecount = 0;
        self.state.entries.clear();
        self.state.entry_index = 0;
        self.state.entry = 0;
        hooks.stop_all_sounds();
        hooks.stop_background_track();
        hooks.stop_playback_engine();
    }

    /// `CL_DemoReadMessage` (ядро, с теми же хак-ветками и таймингом).
    /// `stream=None` — демофайла нет (`CL_DemoCompleted` + отказ).
    pub fn read_message<S, C, H>(
        &mut self,
        stream: Option<&mut S>,
        buffer: &mut [u8],
        ctx: &PlaybackCtx,
        clock: &C,
        hooks: &H,
    ) -> Result<PlaybackResult>
    where
        S: DemoStream,
        C: DemoClock,
        H: DemoEngineHooks,
    {
        let Some(stream) = stream else {
            hooks.demo_completed();
            return Ok(PlaybackResult::Completed);
        };
        if ctx.paused {
            self.state.starttime += ctx.frametime;
            return Ok(PlaybackResult::Paused);
        }

        let mut swallowmessages = true;
        loop {
            let curpos = stream.stream_position()?;
            let header = read_demo_cmd_header(stream)?;
            let f = header.dt;
            let elapsed = clock.playback_clock() - self.state.starttime;
            let b_skip = f >= elapsed;
            if ctx.changelevel {
                self.state.framecount = 1;
            }
            if self.state.framecount <= 10 && (elapsed - f) > ctx.frametime {
                self.state.starttime = clock.playback_clock();
            }
            if header.cmd != DEM_NOREWIND && header.cmd != DEM_STOP && b_skip {
                // never skip first message
                if self.state.framecount != 0 {
                    stream.seek(SeekFrom::Start(curpos))?;
                    return Ok(PlaybackResult::NotYet);
                }
            }

            match header.cmd {
                DEM_JUMPTIME => {
                    self.state.starttime = clock.playback_clock();
                }
                DEM_STOP => {
                    if !self.move_to_next_section(stream, clock, hooks)? {
                        return Ok(PlaybackResult::Completed);
                    }
                    // в C после перехода цикл продолжается (swallowmessages==true)
                }
                DEM_USERDATA => {
                    let mut raw = [0u8; 4];
                    stream.read_exact(&mut raw)?;
                    let size = i32::from_le_bytes(raw);
                    if size < 0 {
                        return Err(DemoError::MessageTooLarge(size));
                    }
                    let mut userbuf = vec![0u8; size as usize];
                    stream.read_exact(&mut userbuf)?;
                    hooks.on_demo_read_buffer(&userbuf);
                }
                DEM_USERCMD => {
                    read_demo_usercmd(stream, false, hooks)?;
                }
                _ => {
                    swallowmessages = false;
                }
            }
            if !swallowmessages {
                break;
            }
        }

        if self.state.entry_index != 0 && self.state.framecount == 1 {
            self.state.starttime = clock.playback_clock();
        }
        self.state.framecount += 1;
        self.sequences = read_demo_sequence(stream, false)?;

        match read_raw_network_data(stream, buffer) {
            Ok(len) => Ok(PlaybackResult::Message(len)),
            Err(e @ (DemoError::NegativeMessageLength(_) | DemoError::MessageTooLarge(_))) => {
                let _ = &e;
                hooks.demo_completed();
                Ok(PlaybackResult::Completed)
            }
            Err(e) => {
                // короткое чтение данных / мал буфер — в C Error reading -> completed;
                // ошибку чтения длины пробрасываем (в C она не проверялась).
                if matches!(e, DemoError::BufferTooSmall { .. })
                    || matches!(e, DemoError::Io(ref io_err) if io_err.kind() == io::ErrorKind::UnexpectedEof)
                {
                    hooks.demo_completed();
                    Ok(PlaybackResult::Completed)
                } else {
                    Err(e)
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// CL_GetComment
// ---------------------------------------------------------------------------

/// Комментарий демо в смысле `CL_GetComment`: секции CS_SIZE/CS_SIZE/CS_TIME.
#[derive(Clone, Debug, PartialEq)]
pub struct DemoComment {
    pub mapname: String,
    pub title: String, // всегда "<No Title>" (TODO оригинала)
    pub playtime: f32,
    /// `va("%g sec", playtime)`; Rust-формат f32 близок к %g на обычных значениях.
    pub time_text: String,
}

/// Текст-заглушка при ошибке, как присваивает `CL_GetComment` в `comment`.
pub fn comment_placeholder(err: &DemoError) -> &'static str {
    match err {
        DemoError::InvalidProtocol { .. } => "<invalid protocol>",
        _ => "<corrupted>",
    }
}

/// Чистый разбор комментария; открытие файла и пустой комментарий при его
/// отсутствии — на вызывающем (FS).
pub fn get_comment<R: Read + Seek>(
    r: &mut R,
    expected_net_protocol: i32,
) -> Result<DemoComment> {
    let parsed = parse_demo_file(r, expected_net_protocol)?;
    let playtime: f32 = parsed.directory.entries.iter().map(|e| e.playback_time).sum();
    Ok(DemoComment {
        mapname: parsed.header.mapname_str(),
        title: "<No Title>".to_string(),
        playtime,
        time_text: format!("{playtime} sec"),
    })
}

// ---------------------------------------------------------------------------
// Имена, record/playdemo-хелперы, demoloop
// ---------------------------------------------------------------------------

/// `CL_DemoGetName`: вне 0..=9999 — "demo9999", иначе "demo%04d".
pub fn demo_get_name(lastnum: i32) -> String {
    if !(0..=9999).contains(&lastnum) {
        return "demo9999".to_string();
    }
    format!("demo{lastnum:04}")
}

/// Путь демо: `demos/<name>.dem`.
pub fn demo_path(demoname: &str) -> String {
    format!("demos/{demoname}.dem")
}

/// План записи из `CL_Record_f` (без проверок уже-идет-записи/активного уровня —
/// это состояние движка у вызывающего; отказ при отсутствии свободных слотов —
/// как в оригинале после скана 0..10000).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordPlan {
    pub demoname: String,
    pub demopath: String,
    pub demoshot: String,
}

/// `exists_path` — предикат `FS_FileExists(path, true)`.
pub fn resolve_record_name(
    arg: Option<&str>,
    exists_path: &dyn Fn(&str) -> bool,
) -> Result<RecordPlan> {
    let name = arg.unwrap_or("new");
    let demoname = if name.eq_ignore_ascii_case("new") {
        let mut found = None;
        for n in 0..10000 {
            let cand = demo_get_name(n);
            if !exists_path(&demo_path(&cand)) {
                found = Some(cand);
                break;
            }
        }
        found.ok_or(DemoError::NoFreeDemoSlot)?
    } else {
        name.to_string()
    };
    Ok(RecordPlan {
        demoshot: format!("demos/{demoname}.bmp"),
        demopath: demo_path(&demoname),
        demoname,
    })
}

/// Состояние demoloop (`cls.demos`/`demonum`/`olddemonum`/`changedemo`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DemoLoop {
    pub demos: Vec<String>,
    pub demonum: i32,
    pub olddemonum: i32,
    pub changedemo: bool,
}

impl DemoLoop {
    /// `CL_NextDemo`: команда `playdemo ...` для Cbuf; `None` —(loop) нечего/стоп.
    pub fn next_demo<H: DemoEngineHooks>(&mut self, hooks: &H) -> Option<String> {
        if self.demonum == -1 {
            return None; // don't play demos
        }
        hooks.stop_all_sounds();
        let idx = self.demonum;
        let empty_here = idx < 0
            || idx >= MAX_DEMOS
            || self
                .demos
                .get(idx as usize)
                .map(|s| s.is_empty())
                .unwrap_or(true);
        if empty_here {
            self.demonum = 0;
            if self.demos.first().map(|s| s.is_empty()).unwrap_or(true) {
                // no demos listed with startdemos
                self.demonum = -1;
                return None;
            }
        }
        let cmd = format!("playdemo {}\n", self.demos[self.demonum as usize]);
        self.demonum += 1;
        Some(cmd)
    }

    /// `CL_StartDemos_f` (проверку key_dest делает вызывающий/флаг `from_menu`).
    /// Возвращает команду запуска, если цикл стартует сразу.
    pub fn start_demos<H: DemoEngineHooks>(
        &mut self,
        args: &[&str],
        from_menu: bool,
        server_active: bool,
        demoplayback: bool,
        hooks: &H,
    ) -> Option<String> {
        if !from_menu {
            return None;
        }
        let c = args.len().min(MAX_DEMOS as usize);
        self.demos = args[..c].iter().map(|s| s.to_string()).collect();
        if !server_active && !demoplayback {
            hooks.set_v_dark(1.0);
            self.demonum = 0;
            self.next_demo(hooks)
        } else {
            self.demonum = -1;
            None
        }
    }

    /// `CL_Demos_f` (флаг `from_menu` — проверка key_dest у вызывающего).
    pub fn demos_command<H: DemoEngineHooks>(
        &mut self,
        from_menu: bool,
        server_active: bool,
        demoplayback: bool,
        hooks: &H,
    ) -> Option<String> {
        if !from_menu {
            return None;
        }
        self.demonum = self.olddemonum;
        if self.demonum == -1 {
            self.demonum = 0;
        }
        if !server_active && !demoplayback {
            self.changedemo = true;
            self.next_demo(hooks)
        } else {
            None
        }
    }
}

/// Имя команды по коду (`demo_cmd[]`), `None` вне 0..=6.
pub fn demo_cmd_name(cmd: u8) -> Option<&'static str> {
    DEMO_CMD_NAMES.get(cmd as usize).copied()
}
