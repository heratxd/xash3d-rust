//! Порт `xash3d/engine/server/sv_frame.c` (913 строк) — построение и отправка
//! серверных кадров (мировой снапшот): видимые entity → packet/delta entities,
//! события, пинги, clientdata, reliable-датаграммы, тайминг отправки.
//!
//! Реально перенесено (чистая секвенс/тайминг-логика):
//! - компаратор/сортировка entity по номеру (дубли — ошибка как `Host_Error`);
//! - `add_entities_to_packet`: пропуск free и уже добавленных в этом кадре
//!   (`pushmsec == net_framenum`), PVS/PHS по `EF_REQUEST_PHS`, кастомная
//!   модель игрока, мерж камер (`EF_MERGE_VISIBILITY`, лимит `MAX_CAMERAS`),
//!   ёмкость `MAX_VISIBLE_PACKET-1` с `break` при переполнении, портал-
//!   рекурсия под `SVF_PORTALPASS`, `fullvis` при отсутствии PVS;
//! - `emit_packet_entities`: выбор `svc_packetentities`/`svc_deltapacketentities`,
//!   устаревший delta → fallback + warning, merge-цикл old/new по номерам,
//!   force при полном удалении entity, терминальный `0`;
//! - `emit_events`: кап 31, поиск entity в пакете, очистка origin/angles/
//!   velocity по `FEVENT_*`, `-1`-сентинелы, `fire_time` через `Q_rint*100`;
//! - `emit_pings`, `write_clientdata_to_message` (chokecount, fixangle 1/2,
//!   HLTV early-return, delta-bit, 64 weapondata);
//! - `write_entities_to_client` (инкремент `net_framenum`, сортировка, кольцевой
//!   `packet_entities`, guard переполнения `0x7FFFFFFE` → `SV_FinalMessage`);
//! - `send_client_datagram`, `update_to_reliable_messages` (bad-message 1/512,
//!   копирование reliable/datagram/spectator, HLTV), `send_client_messages`
//!   (timing `next_messagetime`, `>2.0` hose-guard, `sv_failuretime`, choke счётчик,
//!   overflow → drop), `send_messages_to_all`, `skip_updates`, `inactivate_clients`;
//! - чистые хелперы из `sv_client.c`: `is_player_index`, `should_update_ping` (+2.0с).
//!
//! Engine/game/net зависимости — трейт [`SvFrameHost`] (integrator: dedup):
//! game DLL (`SetupVisibility`/`AddToFullPack`/`UpdateClientData`/`GetWeaponData`),
//! дельта-энкодеры `MSG_Write*`, `SV_DropClient`/`SV_FinalMessage`/
//! `SV_FullClientUpdate`/`SV_FullUpdateMovevars`/`SV_BroadcastPrintf`,
//! нетчан (`Transmit`/`CanPacket` — CanPacket как поле стаба клиента),
//! `Com_RandomLong`/`rand`, `MsgDev`. Запись в битовый буфер — трейт [`FrameMsg`]
//! (реальная реализация — `net_encode`/`sizebuf`). Минимальные типы помечены
//! `dedup` (entity_state/edict/client_frame/sv_client/server — заменить на
//! канонические при интеграции).
//!
//! Безопасные отклонения от C:
//! - указатели edict/clients → индексы (`usize`/`Option<usize>`);
//! - `SV_UPDATE_BACKUP` — параметр сервера (`16`/`128`), индекс кадра через
//!   `rem_euclid` (для seq≥0 тот же `& mask`);
//! - дубли entity при сортировке — `Err(DuplicateEntityNumber)` вместо `Host_Error`;
//! - пустой кольцевой буфер (`num_client_entities==0`) — guard вместо C div-by-0;
//! - `qsort` → стабильная сортировка по тому же компаратору (порядок равных
//!   неважен: дубли — ошибка).

#![allow(non_camel_case_types, non_snake_case, dead_code)]

use std::cmp::Ordering;

// ============================== константы (dedup: protocol.h/server.h/world.h/const.h) ==============================

/// C: `MAX_VISIBLE_PACKET` (protocol.h).
pub const MAX_VISIBLE_PACKET: usize = 512;
/// C: `MAX_CLIENT_BITS` / `MAX_CLIENTS` (protocol.h).
pub const MAX_CLIENT_BITS: usize = 5;
pub const MAX_CLIENTS: usize = 1 << MAX_CLIENT_BITS; // 32
/// C: `MAX_ENTITY_BITS` (protocol.h).
pub const MAX_ENTITY_BITS: usize = 12;
/// C: `MAX_EVENT_BITS` / `MAX_EVENTS` (protocol.h).
pub const MAX_EVENT_BITS: usize = 10;
pub const MAX_EVENTS: usize = 1 << MAX_EVENT_BITS; // 1024
/// C: `MAX_EVENT_QUEUE` (world.h).
pub const MAX_EVENT_QUEUE: usize = 64;
/// C: `MAX_CAMERAS` (server.h).
pub const MAX_CAMERAS: usize = 32;
/// C: `MAX_ENTNUMBER` (common.h) — сентинел «конца списка» в merge-цикле.
pub const MAX_ENTNUMBER: i32 = 99999;
/// C: `MAX_EDICTS` (protocol.h).
pub const MAX_EDICTS: usize = 1 << MAX_ENTITY_BITS;
/// C: `MULTIPLAYER_BACKUP` / `SINGLEPLAYER_BACKUP` (netchan.h); `SV_UPDATE_BACKUP` в C — переменная.
pub const MULTIPLAYER_BACKUP: usize = 128;
pub const SINGLEPLAYER_BACKUP: usize = 16;
/// C: `NET_MAX_PAYLOAD` — только для комментария; реального буфера здесь нет (FrameMsg).
pub const NET_MAX_PAYLOAD_BITS_FALLBACK: usize = 0;

/// C: svc_* (protocol.h), только используемые в этом файле.
pub const svc_bad: u8 = 0;
pub const svc_time: u8 = 7;
pub const svc_setangle: u8 = 10;
pub const svc_clientdata: u8 = 15;
pub const svc_updatepings: u8 = 17;
pub const svc_event: u8 = 27;
pub const svc_addangle: u8 = 38;
pub const svc_packetentities: u8 = 40;
pub const svc_deltapacketentities: u8 = 41;
pub const svc_chokecount: u8 = 42;

/// C: hostflags (server.h).
pub const SVF_SKIPLOCALHOST: i32 = 1 << 0;
pub const SVF_PLAYERSONLY: i32 = 1 << 1;
pub const SVF_PORTALPASS: i32 = 1 << 2;

/// C: effects (const.h).
pub const EF_NOINTERP: u32 = 32;
pub const EF_MERGE_VISIBILITY: u32 = 1 << 29;
pub const EF_REQUEST_PHS: u32 = 1 << 30;
/// C: `FL_FAKECLIENT` (const.h).
pub const FL_FAKECLIENT: u32 = 1 << 13;
/// C: `FEVENT_ORIGIN`/`FEVENT_ANGLES` (event_args.h).
pub const FEVENT_ORIGIN: i32 = 1 << 0;
pub const FEVENT_ANGLES: i32 = 1 << 1;
/// C: `PRINT_HIGH` (dedup: сверить с eiface.h при интеграции).
pub const PRINT_HIGH: i32 = 2;
/// C: порог в `SV_WriteEntitiesToClient`.
pub const NEXT_CLIENT_ENTITIES_LIMIT: u32 = 0x7FFF_FFFE;

/// C: `SV_UPDATE_MASK = SV_UPDATE_BACKUP - 1`.
pub fn sv_update_mask(update_backup: usize) -> usize {
    update_backup.saturating_sub(1)
}

/// Индекс кадра в кольцевом `frames[]`: C — `seq & SV_UPDATE_MASK`.
/// Для `seq < 0` (в C UB/отрицательный индекс) — `rem_euclid` (безопасный вариант).
pub fn frame_index(sequence: i32, update_backup: usize) -> usize {
    if update_backup == 0 {
        return 0;
    }
    sequence.rem_euclid(update_backup as i32) as usize
}

/// C: `Q_rint(float)`.
pub fn q_rint(v: f32) -> i32 {
    v.round() as i32
}

// ============================== минимальные типы (dedup) ==============================

/// C: `typedef enum { ss_dead, ss_loading, ss_active } sv_state_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum sv_state_t {
    #[default]
    ss_dead = 0,
    ss_loading = 1,
    ss_active = 2,
}
impl sv_state_t {
    pub fn to_i32(self) -> i32 { self as i32 }
    pub fn is_dead(self) -> bool { self == sv_state_t::ss_dead }
}

/// C: `typedef enum { cs_free=0, cs_zombie, cs_connected, cs_spawned } cl_state_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum cl_state_t {
    #[default]
    cs_free = 0,
    cs_zombie = 1,
    cs_connected = 2,
    cs_spawned = 3,
}
impl cl_state_t {
    pub fn to_i32(self) -> i32 { self as i32 }
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::cs_free),
            1 => Some(Self::cs_zombie),
            2 => Some(Self::cs_connected),
            3 => Some(Self::cs_spawned),
            _ => None,
        }
    }
}

/// dedup: минимальный `entity_state_t` (нужны лишь number/modelindex).
/// Интегратор заменяет канонической структурой; дельта-энкодер работает через трейт.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EntityState {
    pub number: i32,
    pub modelindex: i32,
}
impl EntityState {
    pub fn new(number: i32) -> Self {
        Self { number, modelindex: 0 }
    }
}

/// dedup: минимальный `edict_t::v` (поля, читаемые sv_frame.c).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Edict {
    pub free: bool,
    pub effects: u32,
    pub flags: u32,
    /// C: `v.pushmsec` — метка «уже добавлен в кадре net_framenum» / сброс в clientdata.
    pub pushmsec: i32,
    /// C: `v.aiment` — индекс edict или None.
    pub aiment: Option<usize>,
    pub fixangle: i32,
    pub angles: [f32; 3],
    pub avelocity: [f32; 3],
}
impl Edict {
    /// C: `SV_IsValidEdict(e)` = `e && !e->free`.
    pub fn is_valid(&self) -> bool { !self.free }
}

/// dedup: непрозрачные `clientdata_t` / `weapon_data_t` (пишутся game DLL и MSG_Write* через хост).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClientData {
    pub words: [u32; 4],
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WeaponData {
    pub words: [u32; 4],
}

/// dedup: `event_args_t` (event_args.h) целиком.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EventArgs {
    pub flags: i32,
    pub entindex: i32,
    pub origin: [f32; 3],
    pub angles: [f32; 3],
    pub velocity: [f32; 3],
    pub ducking: i32,
    pub fparam1: f32,
    pub fparam2: f32,
    pub iparam1: i32,
    pub iparam2: i32,
    pub bparam1: i32,
    pub bparam2: i32,
}
impl EventArgs {
    /// C: `Q_memcmp(&nullargs, &args) == 0` (нулевая структура; -0.0 в Rust даст false — как memcmp).
    pub fn is_zero(&self) -> bool {
        self == &Self::default()
    }
}

/// dedup: `event_info_t` (world.h). `word` в C — u16.
#[derive(Debug, Clone, PartialEq)]
pub struct EventInfo {
    pub index: u16, // 0 = не используется
    pub packet_index: i16, // -1 = отдельная инфа события
    pub entity_index: i16,
    pub fire_time: f32,
    pub args: EventArgs,
    pub flags: i32,
}
impl Default for EventInfo {
    fn default() -> Self {
        Self {
            index: 0,
            packet_index: -1,
            entity_index: -1,
            fire_time: 0.0,
            args: EventArgs::default(),
            flags: 0,
        }
    }
}

/// dedup: `client_frame_t` (server.h), weapondata[64] сохранены.
#[derive(Debug, Clone, PartialEq)]
pub struct ClientFrame {
    pub senttime: f64,
    pub ping_time: f32,
    pub latency: f32,
    pub clientdata: ClientData,
    pub weapondata: [WeaponData; 64],
    pub num_entities: i32,
    pub first_entity: i32, // индекс в кольцевом svs.packet_entities[]
}
impl Default for ClientFrame {
    fn default() -> Self {
        Self {
            senttime: 0.0,
            ping_time: 0.0,
            latency: 0.0,
            clientdata: ClientData::default(),
            weapondata: [WeaponData::default(); 64],
            num_entities: 0,
            first_entity: 0,
        }
    }
}

/// dedup: размер бит-буфера клиента/сервера без содержимого (bits + overflow).
/// Реальная интеграция заменяет на канонический `sizebuf_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SizeBufStub {
    pub bits_written: usize,
    pub overflow: bool,
}
impl SizeBufStub {
    pub fn clear(&mut self) {
        self.bits_written = 0;
        self.overflow = false;
    }
    pub fn check_overflow(&self) -> bool { self.overflow }
    /// Аналог `BF_WriteBits(src, n)`: прибавляет биты.
    pub fn write_bits(&mut self, nbits: usize) {
        self.bits_written = self.bits_written.saturating_add(nbits);
    }
}

/// dedup: минимальный `sv_client_t::netchan_t` — только поля, читаемые sv_frame.c.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NetChanStub {
    pub outgoing_sequence: i32,
    pub last_received: f64,
    pub cleartime: f64,
    pub message: SizeBufStub,
    /// `Netchan_CanPacket` в C — функция канала; здесь поле-стаб (детерминированно для тестов).
    pub can_packet: bool,
    /// `NET_IsLocalAddress(remote_address)` в C; здесь поле-стаб.
    pub remote_is_local: bool,
}
impl Default for NetChanStub {
    fn default() -> Self {
        Self {
            outgoing_sequence: 0,
            last_received: 0.0,
            cleartime: 0.0,
            message: SizeBufStub::default(),
            can_packet: true,
            remote_is_local: false,
        }
    }
}

/// dedup: минимальный `sv_client_t` (поля sv_frame.c + кадры/события/камеры).
#[derive(Debug, Clone)]
pub struct SvClient {
    pub state: cl_state_t,
    pub name: String,
    pub send_message: bool,
    pub skip_message: bool,
    pub local_weapons: bool,
    pub hltv_proxy: bool,
    pub fakeclient: bool,
    pub sendinfo: bool,
    pub sendmovevars: bool,
    pub netchan: NetChanStub,
    pub chokecount: i32,
    /// -1 = без дельта-сжатия.
    pub delta_sequence: i32,
    pub next_messagetime: f64,
    pub cl_updaterate: f64,
    pub next_checkpingtime: f64,
    pub timebase: f64,
    pub modelindex: i32,
    pub packet_loss: i32,
    pub ping: f32, // C: float; в пингах пишется как int (усечение)
    pub edict: Option<usize>,
    pub p_view_entity: Option<usize>,
    pub cameras: [Option<usize>; MAX_CAMERAS],
    pub num_cameras: usize,
    pub datagram: SizeBufStub,
    pub frames: Vec<ClientFrame>,
    pub events: [EventInfo; MAX_EVENT_QUEUE],
}
impl SvClient {
    pub fn new(update_backup: usize) -> Self {
        Self {
            state: cl_state_t::cs_free,
            name: String::new(),
            send_message: false,
            skip_message: false,
            local_weapons: false,
            hltv_proxy: false,
            fakeclient: false,
            sendinfo: false,
            sendmovevars: false,
            netchan: NetChanStub::default(),
            chokecount: 0,
            delta_sequence: -1,
            next_messagetime: 0.0,
            cl_updaterate: 0.0,
            next_checkpingtime: 0.0,
            timebase: 0.0,
            modelindex: 0,
            packet_loss: 0,
            ping: 0.0,
            edict: None,
            p_view_entity: None,
            cameras: [None; MAX_CAMERAS],
            num_cameras: 0,
            datagram: SizeBufStub::default(),
            frames: vec![ClientFrame::default(); update_backup.max(1)],
            events: std::array::from_fn(|_| EventInfo::default()),
        }
    }
    pub fn frame(&self, sequence: i32) -> &ClientFrame {
        let idx = frame_index(sequence, self.frames.len());
        &self.frames[idx]
    }
    pub fn frame_mut(&mut self, sequence: i32) -> &mut ClientFrame {
        let idx = frame_index(sequence, self.frames.len());
        &mut self.frames[idx]
    }
}

/// C: `typedef struct { int num_entities; entity_state_t entities[MAX_VISIBLE_PACKET]; } sv_ents_t;`
#[derive(Debug, Clone, Copy)]
pub struct SvEnts {
    pub num_entities: usize,
    pub entities: [EntityState; MAX_VISIBLE_PACKET],
}
impl Default for SvEnts {
    fn default() -> Self {
        Self {
            num_entities: 0,
            entities: [EntityState::default(); MAX_VISIBLE_PACKET],
        }
    }
}
impl SvEnts {
    pub fn as_slice(&self) -> &[EntityState] {
        &self.entities[..self.num_entities.min(MAX_VISIBLE_PACKET)]
    }
    pub fn numbers(&self) -> Vec<i32> {
        self.as_slice().iter().map(|e| e.number).collect()
    }
    /// C: `qsort(..., SV_EntityNumbers)` — дубли ловит компаратор (`Host_Error`).
    pub fn sort(&mut self) -> Result<(), DuplicateEntityNumber> {
        sort_entities(&mut self.entities[..self.num_entities.min(MAX_VISIBLE_PACKET)])
    }
}

/// C: замер счётчика `c_fullsend` (debug) живёт в сервере (см. SvServer::c_fullsend).

// ============================== сообщения (dedup: sizebuf/bitbuf/net_encode) ==============================

/// Минимальная поверхность битового буфера, нужная sv_frame.c.
/// Интегратор: реальная реализация — `BF_*` из net_encode.
pub trait FrameMsg {
    fn write_byte(&mut self, v: u8);
    fn write_word(&mut self, v: u16);
    fn write_ubits(&mut self, value: u32, bits: u32);
    fn write_one_bit(&mut self, v: bool);
    fn write_float(&mut self, v: f32);
    fn write_bit_angle(&mut self, v: f32, bits: u32);
    fn write_long(&mut self, v: i32);
    fn write_string(&mut self, s: &str);
    /// `BF_WriteBits(src, nbits)` — здесь только счётчик бит источника.
    fn write_bits_count(&mut self, nbits: usize);
    fn clear(&mut self);
    fn overflow(&self) -> bool;
    fn num_bits_written(&self) -> usize;
}

/// Записанная операция (для тестов/отладки; в проде интегратор подставит настоящий buf).
#[derive(Debug, Clone, PartialEq)]
pub enum MsgOp {
    Byte(u8),
    Word(u16),
    UBitLong { value: u32, bits: u32 },
    OneBit(bool),
    Float(f32),
    BitAngle(f32, u32),
    Long(i32),
    Str(String),
    Bits(usize),
    Clear,
}

/// Рекордер-буфер: сохраняет историю операций и счётчик бит.
/// `clear()` сбрасывает биты/overflow, но историю операций сохраняет (отличие от C `BF_Clear` — только для тестов).
#[derive(Debug, Clone, Default)]
pub struct RecordingSizeBuf {
    pub ops: Vec<MsgOp>,
    pub bits_written: usize,
    pub overflow_flag: bool,
}
impl RecordingSizeBuf {
    pub fn new() -> Self { Self::default() }
    /// Удобство для тестов: только байты/ворды по порядку.
    pub fn bytes(&self) -> Vec<u8> {
        self.ops.iter().filter_map(|op| match op { MsgOp::Byte(b) => Some(*b), _ => None }).collect()
    }
    pub fn words(&self) -> Vec<u16> {
        self.ops.iter().filter_map(|op| match op { MsgOp::Word(w) => Some(*w), _ => None }).collect()
    }
}
impl FrameMsg for RecordingSizeBuf {
    fn write_byte(&mut self, v: u8) { self.ops.push(MsgOp::Byte(v)); self.bits_written += 8; }
    fn write_word(&mut self, v: u16) { self.ops.push(MsgOp::Word(v)); self.bits_written += 16; }
    fn write_ubits(&mut self, value: u32, bits: u32) {
        self.ops.push(MsgOp::UBitLong { value, bits });
        self.bits_written += bits as usize;
    }
    fn write_one_bit(&mut self, v: bool) { self.ops.push(MsgOp::OneBit(v)); self.bits_written += 1; }
    fn write_float(&mut self, v: f32) { self.ops.push(MsgOp::Float(v)); self.bits_written += 32; }
    fn write_bit_angle(&mut self, v: f32, bits: u32) {
        self.ops.push(MsgOp::BitAngle(v, bits));
        self.bits_written += bits as usize;
    }
    fn write_long(&mut self, v: i32) { self.ops.push(MsgOp::Long(v)); self.bits_written += 32; }
    fn write_string(&mut self, s: &str) {
        self.ops.push(MsgOp::Str(s.to_owned()));
        self.bits_written += (s.len() + 1) * 8;
    }
    fn write_bits_count(&mut self, nbits: usize) {
        self.ops.push(MsgOp::Bits(nbits));
        self.bits_written += nbits;
    }
    fn clear(&mut self) {
        self.ops.push(MsgOp::Clear);
        self.bits_written = 0;
        self.overflow_flag = false;
    }
    fn overflow(&self) -> bool { self.overflow_flag }
    fn num_bits_written(&self) -> usize { self.bits_written }
}

// ============================== хост движка (dedup) ==============================

/// Буфер видимости (FatPVS/FatPHS в C — непрозрачные битовые векторы).
pub type VisBits = Vec<u8>;

/// Ошибка компаратора: дубли entity (`Host_Error("SV_SortEntities: duplicated entity\n")` в C).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DuplicateEntityNumber {
    pub number: i32,
}
impl std::fmt::Display for DuplicateEntityNumber {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SV_SortEntities: duplicated entity (number {})", self.number)
    }
}
impl std::error::Error for DuplicateEntityNumber {}

/// Поверхность движка/game DLL, нужная `sv_frame.c`.
/// Интегратор: делегирует в канонические `svgame.dllFuncs`, `MSG_Write*`,
/// `SV_DropClient`/`SV_FinalMessage`/… и нетчан.
pub trait SvFrameHost {
    // --- game DLL ---
    /// C: `pfnSetupVisibility(pViewEnt, pClient, &clientpvs, &clientphs)`.
    /// Возврат `(pvs, phs)`; `None` у pvs в C означает fullvis.
    fn setup_visibility(&mut self, view_ent: Option<usize>, client_ent: Option<usize>) -> (Option<VisBits>, Option<VisBits>);
    /// C: `pfnAddToFullPack(state, e, ent, pClient, hostflags, player, pset)`.
    /// `pset_is_phs` — какой набор выбрал вызывающий (PHS при `EF_REQUEST_PHS`, иначе PVS); `pset` — сам набор, если есть.
    fn add_to_full_pack(
        &mut self,
        state: &mut EntityState,
        ent_num: i32,
        ent: &Edict,
        client_ent: Option<usize>,
        hostflags: i32,
        player: bool,
        pset_is_phs: bool,
        pset: Option<&VisBits>,
    ) -> bool;
    /// C: `pfnUpdateClientData(clent, local_weapons, &frame->clientdata)`.
    fn update_client_data(&mut self, client_edict: usize, local_weapons: bool, out: &mut ClientData);
    /// C: `pfnGetWeaponData(clent, frame->weapondata)` → есть ли данные.
    fn get_weapon_data(&mut self, client_edict: usize, out: &mut [WeaponData; 64]) -> bool;

    // --- MSG_Write* дельта-энкодеры (net_encode) ---
    /// C: `MSG_WriteDeltaEntity(old, new, msg, force, is_player, time)`; `new=None` — удаление, `old` при этом Some.
    fn write_delta_entity(
        &mut self,
        msg: &mut dyn FrameMsg,
        old: Option<&EntityState>,
        new: Option<&EntityState>,
        force: bool,
        is_player: bool,
        time: f64,
    );
    /// C: `MSG_WriteDeltaEvent(msg, &nullargs, &args)`.
    fn write_delta_event(&mut self, msg: &mut dyn FrameMsg, nullargs: &EventArgs, args: &EventArgs);
    /// C: `MSG_WriteClientData(msg, from, to, time)`.
    fn write_client_data(&mut self, msg: &mut dyn FrameMsg, from: &ClientData, to: &ClientData, time: f64);
    /// C: `MSG_WriteWeaponData(msg, from, to, time, i)`.
    fn write_weapon_data(&mut self, msg: &mut dyn FrameMsg, from: &WeaponData, to: &WeaponData, time: f64, index: i32);

    // --- движок/сервер ---
    /// C: `SV_DropClient(cl)` (клиент по индексу; имя — для логов хоста).
    fn drop_client(&mut self, client: usize, name: &str);
    /// C: `SV_FinalMessage(message, reconnect)`.
    fn final_message(&mut self, message: &str, reconnect: bool);
    /// C: `SV_FullClientUpdate(cl, &sv.reliable_datagram)`.
    fn full_client_update(&mut self, client: usize, reliable: &mut RecordingSizeBuf);
    /// C: `SV_FullUpdateMovevars(cl, &cl->netchan.message)`.
    fn full_update_movevars(&mut self, client: usize, message: &mut SizeBufStub);
    /// C: `SV_BroadcastPrintf(level, ...)`.
    fn broadcast_printf(&mut self, level: i32, message: &str);
    /// C: `MsgDev(D_*, ...)` — текст уже отформатирован (с `\n`, как в C).
    fn msg_dev(&mut self, message: &str);
    /// C: `Netchan_TransmitBits(&cl->netchan, numbits, data)`.
    fn transmit_bits(&mut self, client: usize, num_bits: usize);
    /// C: `Netchan_Transmit(&cl->netchan, 0, NULL)` (только reliable).
    fn transmit_reliable_only(&mut self, client: usize);
    /// C: `Com_RandomLong(min, max)` inclusive (дефолт 0 — никогда не 404).
    fn random_long(&mut self, min: i32, max: i32) -> i32 { let _ = (min, max); 0 }
    /// C: `rand()` (дефолт 0).
    fn rand_i32(&mut self) -> i32 { 0 }
    /// C: `host.finalmsg` для bad-message (дефолт пустая строка).
    fn finalmsg(&self) -> &str { "" }
}

/// Пустой хост: ничего не пишет/не добавляет (заглушка для интегратора/тестов дыма).
/// Реальная интеграция обязана переопределить game DLL и энкодеры.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultSvFrameHost;
impl SvFrameHost for DefaultSvFrameHost {
    fn setup_visibility(&mut self, _v: Option<usize>, _c: Option<usize>) -> (Option<VisBits>, Option<VisBits>) {
        (None, None)
    }
    fn add_to_full_pack(&mut self, _s: &mut EntityState, _e: i32, _ent: &Edict, _c: Option<usize>, _h: i32, _p: bool, _phs: bool, _pset: Option<&VisBits>) -> bool {
        false
    }
    fn update_client_data(&mut self, _e: usize, _l: bool, _out: &mut ClientData) {}
    fn get_weapon_data(&mut self, _e: usize, _out: &mut [WeaponData; 64]) -> bool { false }
    fn write_delta_entity(&mut self, _m: &mut dyn FrameMsg, _o: Option<&EntityState>, _n: Option<&EntityState>, _f: bool, _p: bool, _t: f64) {}
    fn write_delta_event(&mut self, _m: &mut dyn FrameMsg, _n: &EventArgs, _a: &EventArgs) {}
    fn write_client_data(&mut self, _m: &mut dyn FrameMsg, _f: &ClientData, _t: &ClientData, _time: f64) {}
    fn write_weapon_data(&mut self, _m: &mut dyn FrameMsg, _f: &WeaponData, _t: &WeaponData, _time: f64, _i: i32) {}
    fn drop_client(&mut self, _c: usize, _n: &str) {}
    fn final_message(&mut self, _m: &str, _r: bool) {}
    fn full_client_update(&mut self, _c: usize, _r: &mut RecordingSizeBuf) {}
    fn full_update_movevars(&mut self, _c: usize, _m: &mut SizeBufStub) {}
    fn broadcast_printf(&mut self, _l: i32, _m: &str) {}
    fn msg_dev(&mut self, _m: &str) {}
    fn transmit_bits(&mut self, _c: usize, _n: usize) {}
    fn transmit_reliable_only(&mut self, _c: usize) {}
}

// ============================== компаратор ==============================

/// C: `SV_EntityNumbers(a, b)` — -1/0(+Host_Error)/1 по `entity_state_t::number`.
pub fn sv_entity_numbers(a: &EntityState, b: &EntityState) -> Result<Ordering, DuplicateEntityNumber> {
    if a.number == b.number {
        return Err(DuplicateEntityNumber { number: a.number });
    }
    Ok(if a.number < b.number { Ordering::Less } else { Ordering::Greater })
}

/// Сортировка по тому же ключу; дубль — Err (вместо C Host_Error при первом же сравнении).
pub fn sort_entities(entities: &mut [EntityState]) -> Result<(), DuplicateEntityNumber> {
    // Проверка дублей заранее: qsort в C мог и не сравнить пару дублей — но Host_Error там фатален в любом сравнении.
    for i in 0..entities.len() {
        for j in (i + 1)..entities.len() {
            if entities[i].number == entities[j].number {
                return Err(DuplicateEntityNumber { number: entities[i].number });
            }
        }
    }
    entities.sort_by(|a, b| a.number.cmp(&b.number));
    Ok(())
}

// ============================== сервер (dedup: server_t + server_static_t + svgame часть) ==============================

/// Состояние сервера для sv_frame.c. Поля-константы времени/лимитов лежат здесь
/// вместо `host.*`/`sv_*` cvar (dedup: подставить реальные при интеграции).
#[derive(Debug, Clone)]
pub struct SvServer {
    pub state: sv_state_t,
    pub time: f64, // sv.time
    pub realtime: f64, // host.realtime
    pub frametime: f64, // host.frametime
    pub net_framenum: i32,
    pub hostflags: i32,
    pub write_bad_message: bool,
    pub finalmsg: String, // host.finalmsg (bad-message дебаг)
    pub failuretime: f64, // sv_failuretime->value
    pub limitlocal: bool, // host_limitlocal->integer != 0
    /// SV_UPDATE_BACKUP (16 SP / 128 MP).
    pub update_backup: usize,
    pub maxclients: usize,

    pub edicts: Vec<Edict>,
    /// C: `svgame.numEntities` (верхняя граница цикла; может быть меньше edicts.len()).
    pub num_entities: usize,
    pub clients: Vec<SvClient>,

    pub packet_entities: Vec<EntityState>,
    pub num_client_entities: usize,
    pub next_client_entities: i32,
    pub baselines: Vec<EntityState>,

    pub c_fullsend: i32,
    pub current_player: Option<usize>,
    pub current_player_num: usize,

    // серверные буферы (C: sv.datagram / sv.reliable_datagram / sv.spectator_datagram)
    pub datagram: RecordingSizeBuf,
    pub reliable_datagram: RecordingSizeBuf,
    pub spectator_datagram: RecordingSizeBuf,
}

impl SvServer {
    /// Сервер с `maxclients` клиентами (кадры по `update_backup`), кольцом
    /// packet_entities на `num_client_entities` и baselines на `MAX_EDICTS`.
    pub fn new(maxclients: usize, update_backup: usize, num_client_entities: usize) -> Self {
        Self {
            state: sv_state_t::ss_dead,
            time: 0.0,
            realtime: 0.0,
            frametime: 0.0,
            net_framenum: 0,
            hostflags: 0,
            write_bad_message: false,
            finalmsg: String::new(),
            failuretime: 30.0,
            limitlocal: false,
            update_backup: update_backup.max(1),
            maxclients,
            edicts: Vec::new(),
            num_entities: 0,
            clients: (0..maxclients).map(|_| SvClient::new(update_backup.max(1))).collect(),
            packet_entities: vec![EntityState::default(); num_client_entities],
            num_client_entities,
            next_client_entities: 0,
            baselines: vec![EntityState::default(); MAX_EDICTS],
            c_fullsend: 0,
            current_player: None,
            current_player_num: 0,
            datagram: RecordingSizeBuf::new(),
            reliable_datagram: RecordingSizeBuf::new(),
            spectator_datagram: RecordingSizeBuf::new(),
        }
    }

    /// Добавить edict в конец; возвращает индекс (мир = 0, как в C цикл с 1).
    pub fn push_edict(&mut self, edict: Edict) -> usize {
        self.edicts.push(edict);
        self.num_entities = self.edicts.len();
        self.edicts.len() - 1
    }

    pub fn client(&self, idx: usize) -> Option<&SvClient> { self.clients.get(idx) }
    pub fn client_mut(&mut self, idx: usize) -> Option<&mut SvClient> { self.clients.get_mut(idx) }

    /// C: `SV_IsValidEdict` по индексу.
    pub fn is_valid_edict(&self, idx: Option<usize>) -> bool {
        match idx {
            Some(i) => self.edicts.get(i).map(|e| e.is_valid()).unwrap_or(false),
            None => false,
        }
    }

    /// C: `SV_ClientFromEdict(edict, spawned_only)` — индекс клиента или None.
    /// spawned_only=true: только `cs_spawned`.
    pub fn client_from_edict(&self, edict_idx: Option<usize>, spawned_only: bool) -> Option<usize> {
        let target = edict_idx?;
        self.clients.iter().position(|cl| {
            cl.edict == Some(target) && (!spawned_only || cl.state == cl_state_t::cs_spawned)
        })
    }

    /// C (sv_client.c): `SV_IsPlayerIndex(idx)` = `idx > 0 && idx <= sv_maxclients`.
    pub fn is_player_index(&self, idx: i32) -> bool {
        idx > 0 && (idx as usize) <= self.maxclients
    }

    /// C (sv_client.c): `SV_ShouldUpdatePing(cl)` — раз в 2.0с по host.realtime.
    pub fn should_update_ping(&mut self, client: usize) -> bool {
        if let Some(cl) = self.clients.get_mut(client) {
            if self.realtime > cl.next_checkpingtime {
                cl.next_checkpingtime = self.realtime + 2.0;
                return true;
            }
        }
        false
    }

    /// Entity из кольцевого буфера по `(first_entity + idx) % num_client_entities` (клон; None при пустом буфере/выходе).
    fn packet_entity_at(&self, first_entity: i32, index: i32) -> Option<EntityState> {
        if self.num_client_entities == 0 || self.packet_entities.is_empty() {
            return None;
        }
        let n = self.num_client_entities.min(self.packet_entities.len());
        if n == 0 {
            return None;
        }
        let pos = (first_entity.wrapping_add(index)).rem_euclid(n as i32) as usize;
        self.packet_entities.get(pos).copied()
    }

    fn baseline_at(&self, number: i32) -> EntityState {
        if number >= 0 {
            if let Some(b) = self.baselines.get(number as usize) {
                // C: `&svs.baselines[newnum]` — слот индексируется номером сущности;
                // baseline.number в C выставлен при создании (SV_CreateBaseline), здесь штампуем по индексу.
                let mut b = *b;
                b.number = number;
                return b;
            }
        }
        EntityState { number, modelindex: 0 }
    }

    // ======================= SV_AddEntitiesToPacket =======================

    /// C: `SV_AddEntitiesToPacket(pViewEnt, pClient, frame, ents)` (frame в C не используется).
    /// Рекурсия по порталам — внутренний вызов с тем же pClient.
    pub fn add_entities_to_packet<H: SvFrameHost>(
        &mut self,
        view_ent: Option<usize>,
        client_ent: Option<usize>,
        ents: &mut SvEnts,
        host: &mut H,
    ) {
        // `if (!sv.state) return;`
        if self.state.is_dead() {
            return;
        }
        let cl_idx = match self.client_from_edict(client_ent, true) {
            Some(i) => i,
            None => return,
        };

        if client_ent.is_some() && !(self.hostflags & SVF_PORTALPASS != 0) {
            // portals can't change hostflags
            self.hostflags &= !SVF_SKIPLOCALHOST;
            let local_weapons = self.clients[cl_idx].local_weapons;
            if local_weapons {
                self.hostflags |= SVF_SKIPLOCALHOST;
            }
            // reset cameras each frame
            if let Some(cl) = self.clients.get_mut(cl_idx) {
                cl.num_cameras = 0;
            }
        }

        let (clientpvs, clientphs) = host.setup_visibility(view_ent, client_ent);
        let fullvis = clientpvs.is_none();

        let upper = self.num_entities.min(self.edicts.len());
        let mut e = 1usize;
        while e < upper {
            // снимок edict (хост может не зависеть от мира, но borrow прощает только снимок)
            let ent = self.edicts[e].clone();
            if ent.free {
                e += 1;
                continue;
            }
            // already added through a portal
            if ent.pushmsec == self.net_framenum {
                e += 1;
                continue;
            }

            let request_phs = ent.effects & EF_REQUEST_PHS != 0;
            let (pset_is_phs, pset): (bool, Option<&VisBits>) = if request_phs {
                (true, clientphs.as_ref())
            } else {
                (false, clientpvs.as_ref())
            };

            let netclient_idx = self.client_from_edict(Some(e), true);
            let player = netclient_idx.is_some();

            let mut state = EntityState::default();
            let added = host.add_to_full_pack(
                &mut state,
                e as i32,
                &ent,
                client_ent,
                self.hostflags,
                player,
                pset_is_phs,
                pset,
            );

            if added {
                // to prevent adds twice through portals
                self.edicts[e].pushmsec = self.net_framenum;

                if let Some(nidx) = netclient_idx {
                    let mi = self.clients[nidx].modelindex;
                    if mi != 0 {
                        state.modelindex = mi;
                    }
                }

                if self.is_valid_edict(ent.aiment) {
                    let aim_effects = ent.aiment.map(|a| self.edicts[a].effects).unwrap_or(0);
                    if aim_effects & EF_MERGE_VISIBILITY != 0 {
                        if let Some(cl) = self.clients.get_mut(cl_idx) {
                            if cl.num_cameras < MAX_CAMERAS {
                                cl.cameras[cl.num_cameras] = ent.aiment;
                                cl.num_cameras += 1;
                            }
                        }
                    }
                }

                // if we are full, silently discard entities (кроме лога и break)
                if ents.num_entities < MAX_VISIBLE_PACKET - 1 {
                    let slot = ents.num_entities.min(MAX_VISIBLE_PACKET - 1);
                    ents.entities[slot] = state;
                    ents.num_entities += 1;
                    self.c_fullsend += 1;
                } else {
                    host.msg_dev("too many entities in visible packet list\n");
                    break;
                }
            }

            if fullvis {
                e += 1;
                continue; // portal ents will be added anyway, ignore recursion
            }

            // portal entity: add everything visible from its camera position
            if !(self.hostflags & SVF_PORTALPASS != 0) && ent.effects & EF_MERGE_VISIBILITY != 0 {
                self.hostflags |= SVF_PORTALPASS;
                self.add_entities_to_packet(Some(e), client_ent, ents, host);
                self.hostflags &= !SVF_PORTALPASS;
            }
            e += 1;
        }
    }

    // ======================= SV_EmitPacketEntities =======================

    /// C: `SV_EmitPacketEntities(cl, to, msg)`; `to` — кадр `frames[outgoing & MASK]`.
    pub fn emit_packet_entities<H: SvFrameHost>(
        &mut self,
        client: usize,
        msg: &mut dyn FrameMsg,
        host: &mut H,
    ) {
        let (delta_sequence, to_first, to_num) = match self.clients.get(client) {
            Some(cl) => {
                let f = cl.frame(cl.netchan.outgoing_sequence);
                (cl.delta_sequence, f.first_entity, f.num_entities)
            }
            None => return,
        };

        let mut from_first: i32 = 0;
        let mut from_num_entities: i32 = 0;
        let mut have_from = false;

        if delta_sequence != -1 {
            let from = self.clients[client].frame(delta_sequence).clone();
            from_first = from.first_entity;
            from_num_entities = from.num_entities;
            // snapshot may have rolled off the circular buffer
            let oldest = self.next_client_entities.wrapping_sub(self.num_client_entities as i32);
            if from.first_entity <= oldest {
                let name = self.clients[client].name.clone();
                host.msg_dev(&format!("{}: delta request from out of date entities.\n", name));
                have_from = false;
                from_num_entities = 0;
                msg.write_byte(svc_packetentities);
                msg.write_word(to_num as u16);
            } else {
                have_from = true;
                msg.write_byte(svc_deltapacketentities);
                msg.write_word(to_num as u16);
                msg.write_byte(delta_sequence as u8);
            }
        } else {
            msg.write_byte(svc_packetentities);
            msg.write_word(to_num as u16);
        }
        let _ = have_from;

        let (mut oldindex, mut newindex): (i32, i32) = (0, 0);
        while newindex < to_num || oldindex < from_num_entities {
            let (newent, newnum): (Option<EntityState>, i32) = if newindex >= to_num {
                (None, MAX_ENTNUMBER)
            } else {
                let ent = self.packet_entity_at(to_first, newindex);
                (ent, ent.map(|e| e.number).unwrap_or(MAX_ENTNUMBER))
            };
            let (oldent, oldnum): (Option<EntityState>, i32) = if oldindex >= from_num_entities {
                (None, MAX_ENTNUMBER)
            } else {
                let ent = self.packet_entity_at(from_first, oldindex);
                (ent, ent.map(|e| e.number).unwrap_or(MAX_ENTNUMBER))
            };

            if newnum == oldnum {
                // delta from old position (force=false)
                if let (Some(new_e), Some(old_e)) = (newent, oldent) {
                    let is_player = self.is_player_index(new_e.number);
                    host.write_delta_entity(msg, Some(&old_e), Some(&new_e), false, is_player, self.time);
                }
                oldindex += 1;
                newindex += 1;
                continue;
            }

            if newnum < oldnum {
                // new entity: from baseline, force=true
                if let Some(new_e) = newent {
                    let baseline = self.baseline_at(new_e.number);
                    let is_player = self.is_player_index(new_e.number);
                    host.write_delta_entity(msg, Some(&baseline), Some(&new_e), true, is_player, self.time);
                }
                newindex += 1;
                continue;
            }

            // newnum > oldnum: removal from delta-message
            if let Some(old_e) = oldent {
                let force = match self.edicts.get(old_e.number.max(0) as usize) {
                    Some(ed) => ed.free, // completely removed from server
                    None => true,
                };
                host.write_delta_entity(msg, Some(&old_e), None, force, false, self.time);
            }
            oldindex += 1;
        }

        msg.write_word(0); // end of packetentities
    }

    // ======================= SV_EmitEvents =======================

    /// C: `SV_EmitEvents(cl, to, msg)` (static в C).
    pub fn emit_events<H: SvFrameHost>(
        &mut self,
        client: usize,
        msg: &mut dyn FrameMsg,
        host: &mut H,
    ) {
        let (to_first, to_num) = match self.clients.get(client) {
            Some(cl) => {
                let f = cl.frame(cl.netchan.outgoing_sequence);
                (f.first_entity, f.num_entities)
            }
            None => return,
        };

        let nullargs = EventArgs::default();

        // count events
        let mut ev_count: i32 = 0;
        {
            let cl = &self.clients[client];
            for ev in 0..MAX_EVENT_QUEUE {
                if cl.events[ev].index != 0 {
                    ev_count += 1;
                }
            }
        }
        if ev_count == 0 {
            return; // nothing to send
        }
        if ev_count >= 31 {
            ev_count = 31;
        }

        // resolve packet_index / args per pending event
        for i in 0..MAX_EVENT_QUEUE {
            if self.clients[client].events[i].index == 0 {
                continue;
            }
            let ent_index = self.clients[client].events[i].entity_index as i32;
            let mut found_at: Option<i32> = None;
            let mut j = 0i32;
            while j < to_num {
                if let Some(state) = self.packet_entity_at(to_first, j) {
                    if state.number == ent_index {
                        found_at = Some(j);
                        break;
                    }
                }
                j += 1;
            }
            let info = &mut self.clients[client].events[i];
            match found_at {
                None => {
                    info.packet_index = to_num as i16;
                    info.args.entindex = ent_index;
                }
                Some(j) => {
                    info.packet_index = j as i16;
                    info.args.ducking = 0;
                    if info.args.flags & FEVENT_ORIGIN == 0 {
                        info.args.origin = [0.0; 3];
                    }
                    if info.args.flags & FEVENT_ANGLES == 0 {
                        info.args.angles = [0.0; 3];
                    }
                    info.args.velocity = [0.0; 3];
                }
            }
        }

        msg.write_byte(svc_event);
        msg.write_ubits(ev_count as u32, 5);

        let mut count: i32 = 0;
        for i in 0..MAX_EVENT_QUEUE {
            let (idx, packet_index, fire_time, args_snapshot, is_empty) = {
                let info = &self.clients[client].events[i];
                (info.index, info.packet_index, info.fire_time, info.args.clone(), info.index == 0)
            };
            if is_empty {
                let info = &mut self.clients[client].events[i];
                info.packet_index = -1;
                info.entity_index = -1;
                continue;
            }

            if count < ev_count {
                msg.write_ubits(idx as u32, MAX_EVENT_BITS as u32); // up to 1024 events

                if packet_index == -1 {
                    msg.write_one_bit(false);
                } else {
                    msg.write_one_bit(true);
                    msg.write_ubits(packet_index as u32, MAX_ENTITY_BITS as u32);
                    if args_snapshot.is_zero() {
                        msg.write_one_bit(false);
                    } else {
                        msg.write_one_bit(true);
                        host.write_delta_event(msg, &nullargs, &args_snapshot);
                    }
                }

                if fire_time != 0.0 {
                    msg.write_one_bit(true);
                    msg.write_word(q_rint(fire_time * 100.0) as u16);
                } else {
                    msg.write_one_bit(false);
                }
            }

            let info = &mut self.clients[client].events[i];
            info.index = 0;
            info.packet_index = -1;
            info.entity_index = -1;
            count += 1;
        }
    }

    // ======================= SV_EmitPings =======================

    /// C: `SV_EmitPings(msg)` — по spawned клиентам: 1 + idx(5) + ping(12) + loss(7) = 25 бит.
    pub fn emit_pings(&self, msg: &mut dyn FrameMsg) {
        msg.write_byte(svc_updatepings);
        for i in 0..self.maxclients {
            let cl = match self.clients.get(i) {
                Some(c) => c,
                None => continue,
            };
            if cl.state != cl_state_t::cs_spawned {
                continue;
            }
            let ping = cl.ping as u32; // C: float→int в BF_WriteUBitLong
            let packet_loss = cl.packet_loss as u32;
            msg.write_one_bit(true);
            msg.write_ubits(i as u32, MAX_CLIENT_BITS as u32);
            msg.write_ubits(ping, 12);
            msg.write_ubits(packet_loss, 7);
        }
        msg.write_one_bit(false); // end marker
    }

    // ======================= SV_WriteClientdataToMessage =======================

    /// C: `SV_WriteClientdataToMessage(cl, msg)`.
    pub fn write_clientdata_to_message<H: SvFrameHost>(
        &mut self,
        client: usize,
        msg: &mut dyn FrameMsg,
        host: &mut H,
    ) {
        let (outgoing_sequence, delta_sequence, chokecount, hltv_proxy, local_weapons, edict_idx) = {
            let cl = match self.clients.get(client) {
                Some(c) => c,
                None => return,
            };
            (
                cl.netchan.outgoing_sequence,
                cl.delta_sequence,
                cl.chokecount,
                cl.hltv_proxy,
                cl.local_weapons,
                cl.edict,
            )
        };
        let clent_idx = edict_idx.unwrap_or(0);

        // frame stamp
        {
            let cl = &mut self.clients[client];
            let fr = cl.frame_mut(outgoing_sequence);
            fr.senttime = self.realtime;
            fr.ping_time = -1.0;
            fr.latency = -1.0;
        }

        if chokecount != 0 {
            msg.write_byte(svc_chokecount);
            msg.write_byte(chokecount as u8);
            self.clients[client].chokecount = 0;
        }

        // fixangle (C читает clent->v напрямую; отсутствующий edict трактуем как fixangle=0)
        let fixangle = self.edicts.get(clent_idx).map(|e| e.fixangle).unwrap_or(0);
        match fixangle {
            1 => {
                let angles = self.edicts.get(clent_idx).map(|e| e.angles).unwrap_or([0.0; 3]);
                msg.write_byte(svc_setangle);
                msg.write_bit_angle(angles[0], 16);
                msg.write_bit_angle(angles[1], 16);
                msg.write_bit_angle(angles[2], 16);
                if let Some(ed) = self.edicts.get_mut(clent_idx) {
                    ed.effects |= EF_NOINTERP;
                }
            }
            2 => {
                let av1 = self.edicts.get(clent_idx).map(|e| e.avelocity[1]).unwrap_or(0.0);
                msg.write_byte(svc_addangle);
                msg.write_bit_angle(av1, 16);
                if let Some(ed) = self.edicts.get_mut(clent_idx) {
                    ed.avelocity[1] = 0.0;
                }
            }
            _ => {}
        }
        if let Some(ed) = self.edicts.get_mut(clent_idx) {
            ed.fixangle = 0;
            ed.pushmsec = 0;
        }

        // memset frame->clientdata, затем game DLL заполняет
        let mut to_cd = ClientData::default();
        host.update_client_data(clent_idx, local_weapons, &mut to_cd);
        {
            let cl = &mut self.clients[client];
            cl.frame_mut(outgoing_sequence).clientdata = to_cd;
        }

        msg.write_byte(svc_clientdata);
        if hltv_proxy {
            return; // don't send more nothing
        }

        let nullcd = ClientData::default();
        let from_cd: ClientData = if delta_sequence == -1 {
            nullcd
        } else {
            self.clients[client].frame(delta_sequence).clientdata
        };
        let to_cd = self.clients[client].frame(outgoing_sequence).clientdata;

        if delta_sequence == -1 {
            msg.write_one_bit(false); // no delta-compression
        } else {
            msg.write_one_bit(true);
            msg.write_byte(delta_sequence as u8);
        }

        host.write_client_data(msg, &from_cd, &to_cd, self.time);

        if local_weapons {
            let mut weapons = [WeaponData::default(); 64];
            if host.get_weapon_data(clent_idx, &mut weapons) {
                {
                    let cl = &mut self.clients[client];
                    cl.frame_mut(outgoing_sequence).weapondata = weapons;
                }
                let nullwd = WeaponData::default();
                for i in 0..64 {
                    let from_wd = if delta_sequence == -1 {
                        nullwd
                    } else {
                        self.clients[client].frame(delta_sequence).weapondata[i]
                    };
                    let to_wd = self.clients[client].frame(outgoing_sequence).weapondata[i];
                    host.write_weapon_data(msg, &from_wd, &to_wd, self.time, i as i32);
                }
            }
        }

        msg.write_one_bit(false); // end marker
    }

    // ======================= SV_WriteEntitiesToClient =======================

    /// C: `SV_WriteEntitiesToClient(cl, msg)`.
    /// Err(DuplicateEntityNumber) — аналог C `Host_Error` при сортировке.
    pub fn write_entities_to_client<H: SvFrameHost>(
        &mut self,
        client: usize,
        msg: &mut dyn FrameMsg,
        host: &mut H,
    ) -> Result<(), DuplicateEntityNumber> {
        let (clent, viewent, outgoing_sequence) = match self.clients.get(client) {
            Some(cl) => (cl.edict, cl.p_view_entity, cl.netchan.outgoing_sequence),
            None => return Ok(()),
        };
        if !self.is_valid_edict(clent) {
            let name = self.clients[client].name.clone();
            host.drop_client(client, &name);
            return Ok(());
        }

        let send_pings = self.should_update_ping(client);

        self.net_framenum = self.net_framenum.wrapping_add(1);
        self.hostflags &= !SVF_PORTALPASS;

        let mut frame_ents = SvEnts::default();
        self.c_fullsend = 0;
        self.add_entities_to_packet(viewent, clent, &mut frame_ents, host);

        frame_ents.sort()?;

        // overflow guard кольца (C: проверка до копирования)
        if ((self.next_client_entities as u32).wrapping_add(frame_ents.num_entities as u32)) >= NEXT_CLIENT_ENTITIES_LIMIT {
            self.next_client_entities = 0;
            host.final_message("Server is running to long, reconnecting!", true);
        }

        let first_entity = self.next_client_entities;
        {
            let cl = &mut self.clients[client];
            let fr = cl.frame_mut(outgoing_sequence);
            fr.first_entity = first_entity;
            fr.num_entities = 0;
        }

        let n = frame_ents.num_entities.min(MAX_VISIBLE_PACKET);
        for i in 0..n {
            let state = frame_ents.entities[i];
            if self.num_client_entities > 0 && !self.packet_entities.is_empty() {
                let ncap = self.num_client_entities.min(self.packet_entities.len());
                let pos = (self.next_client_entities.rem_euclid(ncap as i32)) as usize;
                self.packet_entities[pos] = state;
            }
            self.next_client_entities = self.next_client_entities.wrapping_add(1);
            let cl = &mut self.clients[client];
            cl.frame_mut(outgoing_sequence).num_entities += 1;
        }

        self.emit_packet_entities(client, msg, host);
        self.emit_events(client, msg, host);
        if send_pings {
            self.emit_pings(msg);
        }
        Ok(())
    }

    // ======================= SV_SendClientDatagram =======================

    /// C: `SV_SendClientDatagram(cl)` — svc_time + clientdata + entities + multicast-датаграмма клиента.
    pub fn send_client_datagram<H: SvFrameHost>(&mut self, client: usize, host: &mut H) {
        self.current_player = Some(client);
        self.current_player_num = client;

        let mut msg = RecordingSizeBuf::new();
        msg.write_byte(svc_time);
        msg.write_float(self.time as f32);

        self.write_clientdata_to_message(client, &mut msg, host);
        // C не проверяет результат сортировки (Host_Error фатален); здесь ошибка хоста уже невозможна после
        // успешного write_entities выше — но дубли entity пробрасываем тем же путём: просто игнорируем Err,
        // т.к. сигнатура C void (интегратор обязан гарантировать отсутствие дублей через AddToFullPack).
        let _ = self.write_entities_to_client(client, &mut msg, host);

        let (datagram_overflow, datagram_bits, name) = {
            let cl = &self.clients[client];
            (cl.datagram.overflow, cl.datagram.bits_written, cl.name.clone())
        };
        if datagram_overflow {
            host.msg_dev(&format!("datagram overflowed for {}\n", name));
        } else {
            msg.write_bits_count(datagram_bits);
        }
        self.clients[client].datagram.clear();

        if msg.overflow() {
            let name = self.clients[client].name.clone();
            host.msg_dev(&format!("msg overflowed for {}\n", name));
            msg.clear();
        }

        host.transmit_bits(client, msg.num_bits_written());
    }

    // ======================= SV_UpdateToReliableMessages =======================

    /// C: `SV_UpdateToReliableMessages()` — sendinfo/sendmovevars, bad-message дебаг,
    /// overflow-чистка серверных буферов, копирование в клиентов, очистка.
    pub fn update_to_reliable_messages<H: SvFrameHost>(&mut self, host: &mut H) {
        for i in 0..self.maxclients {
            let cl = match self.clients.get(i) {
                Some(c) => c,
                None => continue,
            };
            if cl.edict.is_none() {
                continue; // not in game yet
            }
            if cl.state != cl_state_t::cs_spawned {
                continue;
            }
            let (sendinfo, sendmovevars) = (cl.sendinfo, cl.sendmovevars);
            if sendinfo {
                self.clients[i].sendinfo = false;
                host.full_client_update(i, &mut self.reliable_datagram);
            }
            if sendmovevars {
                self.clients[i].sendmovevars = false;
                host.full_update_movevars(i, &mut self.clients[i].netchan.message);
            }
        }

        // 1% chance for simulate random network bugs (в C: Com_RandomLong(0,512)==404 — ~0.2%)
        if self.write_bad_message && host.random_long(0, 512) == 404 {
            let rand_v = host.rand_i32();
            let finalmsg = if !self.finalmsg.is_empty() {
                self.finalmsg.clone()
            } else {
                host.finalmsg().to_owned()
            };
            self.datagram.write_byte(svc_bad);
            self.datagram.write_long(rand_v);
            self.datagram.write_string(&finalmsg);
            self.write_bad_message = false;
        }

        if self.datagram.overflow() {
            host.msg_dev("sv.datagram overflowed!\n");
            self.datagram.clear();
        }
        if self.spectator_datagram.overflow() {
            host.msg_dev("sv.spectator_datagram overflowed!\n");
            self.spectator_datagram.clear();
        }

        let reliable_bits = self.reliable_datagram.num_bits_written();
        let datagram_bits = self.datagram.num_bits_written();
        let spectator_bits = self.spectator_datagram.num_bits_written();
        for i in 0..self.maxclients {
            let cl = match self.clients.get(i) {
                Some(c) => c,
                None => continue,
            };
            if cl.state.to_i32() < cl_state_t::cs_connected.to_i32() || cl.fakeclient {
                continue; // reliables go to all connected or spawned
            }
            let cl = &mut self.clients[i];
            cl.netchan.message.write_bits(reliable_bits);
            cl.datagram.write_bits(datagram_bits);
            if cl.hltv_proxy {
                cl.datagram.write_bits(spectator_bits);
            }
        }

        // clear buffers
        self.spectator_datagram.clear();
        self.reliable_datagram.clear();
        self.datagram.clear();
    }

    // ======================= SV_SendClientMessages =======================

    /// C: `SV_SendClientMessages()` — тайминг/чок/overflow по каждому клиенту.
    pub fn send_client_messages<H: SvFrameHost>(&mut self, host: &mut H) {
        self.current_player = None;
        self.current_player_num = 0;

        if self.state.is_dead() {
            return;
        }

        self.update_to_reliable_messages(host);

        for i in 0..self.maxclients {
            // снимок полей клиента (дальше мутируем по индексу)
            let snap = match self.clients.get(i) {
                Some(cl) => cl.clone(),
                None => continue,
            };
            if snap.state == cl_state_t::cs_free || snap.fakeclient {
                continue;
            }
            if snap.skip_message {
                self.clients[i].skip_message = false;
                continue;
            }

            if !self.limitlocal && snap.netchan.remote_is_local {
                self.clients[i].send_message = true;
            }

            let mut send_message = self.clients[i].send_message;
            if snap.state == cl_state_t::cs_spawned {
                // try to send as soon as we can (within next frame interval)
                let time_until_next_message = snap.next_messagetime - (self.realtime + self.frametime);
                if time_until_next_message <= 0.0 {
                    send_message = true;
                }
                // something got hosed
                if time_until_next_message > 2.0 {
                    send_message = true;
                }
                self.clients[i].send_message = send_message;
            }

            if snap.netchan.message.overflow {
                self.clients[i].netchan.message.clear();
                self.clients[i].datagram.clear();
                let name = snap.name.clone();
                host.broadcast_printf(PRINT_HIGH, &format!("{} overflowed\n", name));
                host.msg_dev(&format!("reliable overflow for {}\n", name));
                host.drop_client(i, &name);
                self.clients[i].send_message = true;
                self.clients[i].netchan.cleartime = 0.0; // don't choke this message
                send_message = true;
            } else if send_message {
                // no packet within sv_failuretime → stop sending until next from client
                if (self.realtime - snap.netchan.last_received) > self.failuretime {
                    self.clients[i].send_message = false;
                    send_message = false;
                }
            }

            if !self.clients[i].send_message {
                continue;
            }

            // bandwidth choke active?
            if !snap.netchan.can_packet {
                self.clients[i].chokecount += 1;
                continue;
            }

            self.clients[i].send_message = false;
            self.clients[i].next_messagetime = self.realtime + self.frametime + snap.cl_updaterate;

            if snap.state == cl_state_t::cs_spawned {
                self.send_client_datagram(i, host);
            } else {
                host.transmit_reliable_only(i);
            }
        }

        self.current_player = None;
        self.current_player_num = 0;
    }

    // ======================= SV_SendMessagesToAll / SkipUpdates / Inactivate =======================

    /// C: `SV_SendMessagesToAll()` — перед сменой уровня (fakeclient в C НЕ фильтруется).
    pub fn send_messages_to_all<H: SvFrameHost>(&mut self, host: &mut H) {
        if self.state.is_dead() {
            return;
        }
        for i in 0..self.maxclients {
            if let Some(cl) = self.clients.get_mut(i) {
                if cl.state.to_i32() >= cl_state_t::cs_connected.to_i32() {
                    cl.send_message = true;
                }
            }
        }
        self.send_client_messages(host);
    }

    /// C: `SV_SkipUpdates()` — перед сменой уровня.
    pub fn skip_updates(&mut self) {
        if self.state.is_dead() {
            return;
        }
        for i in 0..self.maxclients {
            if let Some(cl) = self.clients.get_mut(i) {
                if cl.state == cl_state_t::cs_spawned && !cl.fakeclient {
                    cl.skip_message = true;
                }
            }
        }
    }

    /// C: `SV_InactivateClients()` — подготовка к level transition.
    /// (Двойная проверка `!cl->edict` в C — взаимно дублирующая; сохранена одна.)
    pub fn inactivate_clients<H: SvFrameHost>(&mut self, host: &mut H) {
        if self.state.is_dead() {
            return;
        }
        for i in 0..self.maxclients {
            let (state, edict_idx, name) = match self.clients.get(i) {
                Some(cl) => (cl.state, cl.edict, cl.name.clone()),
                None => continue,
            };
            if state == cl_state_t::cs_free || edict_idx.is_none() {
                continue;
            }
            let edict_idx = edict_idx.unwrap();
            let flags = self.edicts.get(edict_idx).map(|e| e.flags).unwrap_or(0);
            if flags & FL_FAKECLIENT != 0 {
                host.drop_client(i, &name);
                continue;
            }
            if self.clients[i].state.to_i32() > cl_state_t::cs_connected.to_i32() {
                self.clients[i].state = cl_state_t::cs_connected;
            }
            self.clients[i].netchan.message.clear();
        }
    }
}

// ============================== тесты ==============================

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Debug, Clone, PartialEq)]
    struct AddCall {
        ent_num: i32,
        player: bool,
        pset_is_phs: bool,
        has_pset: bool,
        modelindex_set_by_dll: i32,
    }
    #[derive(Debug, Clone, PartialEq)]
    struct DeltaCall {
        old_number: Option<i32>,
        new_number: Option<i32>,
        force: bool,
        is_player: bool,
    }

    #[derive(Debug)]
    struct FakeHost {
        pvs: Option<VisBits>,
        phs: Option<VisBits>,
        add_result: bool,
        setup_calls: usize,
        add_calls: Vec<AddCall>,
        delta_calls: Vec<DeltaCall>,
        delta_event_calls: usize,
        clientdata_calls: usize,
        weapon_calls: Vec<i32>,
        get_weapon_result: bool,
        drops: Vec<(usize, String)>,
        finals: Vec<(String, bool)>,
        full_updates: Vec<usize>,
        movevars_updates: Vec<usize>,
        broadcasts: Vec<(i32, String)>,
        msg_devs: Vec<String>,
        transmits: Vec<(usize, usize)>,
        transmits_reliable: Vec<usize>,
        random_value: i32,
        rand_value: i32,
        finalmsg_text: String,
        // для проверки, что DLL реально вызывалась с local_weapons/edict
        last_clientdata_edict: Option<(usize, bool)>,
    }
    impl Default for FakeHost {
        fn default() -> Self {
            Self {
                pvs: Some(vec![0xFF; 8]),
                phs: Some(vec![0xAA; 8]),
                add_result: true,
                setup_calls: 0,
                add_calls: Vec::new(),
                delta_calls: Vec::new(),
                delta_event_calls: 0,
                clientdata_calls: 0,
                weapon_calls: Vec::new(),
                get_weapon_result: false,
                drops: Vec::new(),
                finals: Vec::new(),
                full_updates: Vec::new(),
                movevars_updates: Vec::new(),
                broadcasts: Vec::new(),
                msg_devs: Vec::new(),
                transmits: Vec::new(),
                transmits_reliable: Vec::new(),
                random_value: 0,
                rand_value: 7,
                finalmsg_text: String::new(),
                last_clientdata_edict: None,
            }
        }
    }
    impl SvFrameHost for FakeHost {
        fn setup_visibility(&mut self, _v: Option<usize>, _c: Option<usize>) -> (Option<VisBits>, Option<VisBits>) {
            self.setup_calls += 1;
            (self.pvs.clone(), self.phs.clone())
        }
        fn add_to_full_pack(
            &mut self,
            state: &mut EntityState,
            ent_num: i32,
            _ent: &Edict,
            _c: Option<usize>,
            _h: i32,
            player: bool,
            pset_is_phs: bool,
            pset: Option<&VisBits>,
        ) -> bool {
            state.number = ent_num;
            state.modelindex = 77; // «DLL» ставит свой; сервер может перетереть клиентским
            self.add_calls.push(AddCall {
                ent_num,
                player,
                pset_is_phs,
                has_pset: pset.is_some(),
                modelindex_set_by_dll: 77,
            });
            self.add_result
        }
        fn update_client_data(&mut self, client_edict: usize, local_weapons: bool, out: &mut ClientData) {
            self.clientdata_calls += 1;
            self.last_clientdata_edict = Some((client_edict, local_weapons));
            out.words = [1, 2, 3, 4];
        }
        fn get_weapon_data(&mut self, _e: usize, _out: &mut [WeaponData; 64]) -> bool {
            self.get_weapon_result
        }
        fn write_delta_entity(
            &mut self,
            _msg: &mut dyn FrameMsg,
            old: Option<&EntityState>,
            new: Option<&EntityState>,
            force: bool,
            is_player: bool,
            _time: f64,
        ) {
            self.delta_calls.push(DeltaCall {
                old_number: old.map(|e| e.number),
                new_number: new.map(|e| e.number),
                force,
                is_player,
            });
        }
        fn write_delta_event(&mut self, _m: &mut dyn FrameMsg, _n: &EventArgs, _a: &EventArgs) {
            self.delta_event_calls += 1;
        }
        fn write_client_data(&mut self, _m: &mut dyn FrameMsg, _f: &ClientData, _t: &ClientData, _time: f64) {}
        fn write_weapon_data(&mut self, _m: &mut dyn FrameMsg, _f: &WeaponData, _t: &WeaponData, _time: f64, index: i32) {
            self.weapon_calls.push(index);
        }
        fn drop_client(&mut self, client: usize, name: &str) {
            self.drops.push((client, name.to_owned()));
        }
        fn final_message(&mut self, message: &str, reconnect: bool) {
            self.finals.push((message.to_owned(), reconnect));
        }
        fn full_client_update(&mut self, client: usize, reliable: &mut RecordingSizeBuf) {
            self.full_updates.push(client);
            reliable.write_byte(0xEE);
        }
        fn full_update_movevars(&mut self, client: usize, message: &mut SizeBufStub) {
            self.movevars_updates.push(client);
            message.write_bits(8);
        }
        fn broadcast_printf(&mut self, level: i32, message: &str) {
            self.broadcasts.push((level, message.to_owned()));
        }
        fn msg_dev(&mut self, message: &str) {
            self.msg_devs.push(message.to_owned());
        }
        fn transmit_bits(&mut self, client: usize, num_bits: usize) {
            self.transmits.push((client, num_bits));
        }
        fn transmit_reliable_only(&mut self, client: usize) {
            self.transmits_reliable.push(client);
        }
        fn random_long(&mut self, _min: i32, _max: i32) -> i32 { self.random_value }
        fn rand_i32(&mut self) -> i32 { self.rand_value }
        fn finalmsg(&self) -> &str { &self.finalmsg_text }
    }

    fn server_with_client(edicts: Vec<Edict>) -> (SvServer, usize) {
        // мир(0) + edicts..., клиент 0 на edict 1, active
        let mut world = vec![Edict::default()];
        world.extend(edicts);
        let mut sv = SvServer::new(4, MULTIPLAYER_BACKUP, 4096);
        sv.state = sv_state_t::ss_active;
        sv.time = 10.0;
        sv.realtime = 100.0;
        sv.frametime = 0.01;
        // В C SV_WriteEntitiesToClient инкрементит net_framenum (0->1) до SV_AddEntitiesToPacket;
        // прямые вызовы add_entities_to_packet в тестах идут после этого инкремента, иначе pushmsec==0==net_framenum отсекает всех.
        sv.net_framenum = 1;
        for e in world {
            sv.push_edict(e);
        }
        sv.clients[0].state = cl_state_t::cs_spawned;
        sv.clients[0].name = "player".to_owned();
        sv.clients[0].edict = Some(1);
        sv.clients[0].p_view_entity = Some(1);
        (sv, 0)
    }

    #[test]
    fn constants_and_helpers_match_c() {
        assert_eq!(svc_packetentities, 40);
        assert_eq!(svc_deltapacketentities, 41);
        assert_eq!(svc_event, 27);
        assert_eq!(svc_clientdata, 15);
        assert_eq!(svc_updatepings, 17);
        assert_eq!(svc_chokecount, 42);
        assert_eq!(svc_time, 7);
        assert_eq!(MAX_VISIBLE_PACKET, 512);
        assert_eq!(MAX_CAMERAS, 32);
        assert_eq!(MAX_EVENT_QUEUE, 64);
        assert_eq!(SVF_PORTALPASS, 4);
        assert_eq!(EF_MERGE_VISIBILITY, 1 << 29);
        assert_eq!(EF_REQUEST_PHS, 1 << 30);
        assert_eq!(FL_FAKECLIENT, 1 << 13);
        assert_eq!(frame_index(0, 128), 0);
        assert_eq!(frame_index(129, 128), 1);
        assert_eq!(frame_index(128, 128), 0);
        assert_eq!(frame_index(-1, 16), 15);
        assert_eq!(sv_update_mask(128), 127);
        assert_eq!(sv_update_mask(16), 15);
        assert_eq!(q_rint(12.34 * 100.0), 1234);
        assert_eq!(q_rint(0.49), 0);
        assert_eq!(cl_state_t::cs_spawned.to_i32(), 3);
        assert_eq!(cl_state_t::from_i32(2), Some(cl_state_t::cs_connected));
        assert_eq!(cl_state_t::from_i32(9), None);
    }

    #[test]
    fn entity_numbers_comparator_and_sort() {
        let a = EntityState::new(5);
        let b = EntityState::new(3);
        assert_eq!(sv_entity_numbers(&a, &b), Ok(Ordering::Greater));
        assert_eq!(sv_entity_numbers(&b, &a), Ok(Ordering::Less));
        assert_eq!(
            sv_entity_numbers(&a, &EntityState::new(5)),
            Err(DuplicateEntityNumber { number: 5 })
        );
        let mut v = vec![EntityState::new(9), EntityState::new(1), EntityState::new(4)];
        sort_entities(&mut v).unwrap();
        assert_eq!(v.iter().map(|e| e.number).collect::<Vec<_>>(), vec![1, 4, 9]);
        let mut dup = vec![EntityState::new(2), EntityState::new(2)];
        assert_eq!(sort_entities(&mut dup), Err(DuplicateEntityNumber { number: 2 }));
    }

    #[test]
    fn is_player_index_and_should_update_ping() {
        let (mut sv, c) = server_with_client(vec![Edict::default()]);
        assert!(sv.is_player_index(1));
        assert!(sv.is_player_index(4));
        assert!(!sv.is_player_index(0));
        assert!(!sv.is_player_index(5));
        assert!(!sv.is_player_index(-3));

        sv.realtime = 10.0;
        sv.clients[c].next_checkpingtime = 9.0;
        assert!(sv.should_update_ping(c));
        assert_eq!(sv.clients[c].next_checkpingtime, 12.0);
        assert!(!sv.should_update_ping(c)); // 10 > 12 false
        sv.realtime = 12.0;
        assert!(!sv.should_update_ping(c)); // строго >
        sv.realtime = 12.01;
        assert!(sv.should_update_ping(c));
    }

    #[test]
    fn add_entities_skips_free_and_pushed_and_uses_phs() {
        // edict1 = клиент, 2 = free, 3 = pushmsec==framenum, 4 = EF_REQUEST_PHS
        let mut svNow = 5i32;
        let (mut sv, _c) = server_with_client(vec![
            Edict::default(), // 1 client
            Edict { free: true, ..Default::default() }, // 2
            Edict { pushmsec: 5, ..Default::default() }, // 3 already pushed this frame
            Edict { effects: EF_REQUEST_PHS, ..Default::default() }, // 4
        ]);
        sv.net_framenum = svNow;
        let mut ents = SvEnts::default();
        let mut host = FakeHost::default();
        sv.add_entities_to_packet(Some(1), Some(1), &mut ents, &mut host);
        // добавлены 1 (сам клиент) и 4; pset у 4 — PHS, у 1 — PVS
        assert_eq!(ents.numbers(), vec![1, 4]);
        assert_eq!(sv.c_fullsend, 2);
        let call1 = host.add_calls.iter().find(|c| c.ent_num == 1).unwrap();
        let call4 = host.add_calls.iter().find(|c| c.ent_num == 4).unwrap();
        assert!(!call1.pset_is_phs && call1.has_pset);
        assert!(call4.pset_is_phs && call4.has_pset);
        assert!(call1.player); // клиентский edict
        assert!(!call4.player);
        // pushmsec проставлен добавленным
        assert_eq!(sv.edicts[1].pushmsec, 5);
        assert_eq!(sv.edicts[4].pushmsec, 5);
        assert_eq!(sv.edicts[2].pushmsec, 0);
        let _ = &mut svNow;
    }

    #[test]
    fn add_entities_dead_and_no_client_early_return() {
        let (mut sv, _) = server_with_client(vec![Edict::default()]);
        let mut ents = SvEnts::default();
        let mut host = FakeHost::default();
        sv.state = sv_state_t::ss_dead;
        sv.add_entities_to_packet(Some(1), Some(1), &mut ents, &mut host);
        assert_eq!(ents.num_entities, 0);
        assert_eq!(host.setup_calls, 0);

        // активен, но клиента нет (edict не принадлежит spawned-клиенту)
        sv.state = sv_state_t::ss_active;
        sv.add_entities_to_packet(Some(1), None, &mut ents, &mut host);
        assert_eq!(ents.num_entities, 0);
        assert_eq!(host.setup_calls, 0);
    }

    #[test]
    fn add_entities_camera_merge_and_modelindex_override() {
        // клиент(1) modelindex=55; ent2 aiment=3 (MERGE), у 3 MERGE-эффект
        let (mut sv, c) = server_with_client(vec![
            Edict::default(), // 1
            Edict { aiment: Some(3), ..Default::default() }, // 2
            Edict { effects: EF_MERGE_VISIBILITY, ..Default::default() }, // 3 aim
        ]);
        sv.clients[c].modelindex = 55;
        let mut ents = SvEnts::default();
        let mut host = FakeHost::default();
        sv.add_entities_to_packet(Some(1), Some(1), &mut ents, &mut host);
        // ent1: модель перетёрта клиентской 55 (была 77 от DLL)
        let e1 = ents.entities.iter().find(|e| e.number == 1).unwrap();
        assert_eq!(e1.modelindex, 55);
        // ent2/3: DLL-модель 77 (клиентский override только для клиентских edict)
        let e2 = ents.entities.iter().find(|e| e.number == 2).unwrap();
        assert_eq!(e2.modelindex, 77);
        // камера ent2.aiment зарегистрирована
        assert_eq!(sv.clients[c].num_cameras, 1);
        assert_eq!(sv.clients[c].cameras[0], Some(3));
    }

    #[test]
    fn add_entities_portal_recursion_and_fullvis() {
        // ent2 — портал (MERGE); за порталом виден ent3, который иначе не попал бы... нужен setup по view:
        // здесь проверяем сам факт рекурсии: setup_visibility вызывается дважды (клиент + портал),
        // а при fullvis (pvs=None) рекурсии нет.
        let (mut sv, _) = server_with_client(vec![
            Edict::default(), // 1 client
            Edict { effects: EF_MERGE_VISIBILITY, ..Default::default() }, // 2 portal
            Edict::default(), // 3
        ]);
        let mut ents = SvEnts::default();
        let mut host = FakeHost::default();
        sv.add_entities_to_packet(Some(1), Some(1), &mut ents, &mut host);
        assert!(host.setup_calls >= 2, "portal recursion calls setup again, got {}", host.setup_calls);
        // все добавлены ровно один раз (pushmsec защищает от дублей через портал)
        let mut nums = ents.numbers();
        nums.sort();
        // дубли недопустимы после сортировки компаратором в write_entities; здесь набор без дублей
        let mut dedup = nums.clone();
        dedup.dedup();
        assert_eq!(nums, dedup);

        // fullvis: pvs=None → второй рекурсии нет
        let (mut sv2, _) = server_with_client(vec![
            Edict::default(),
            Edict { effects: EF_MERGE_VISIBILITY, ..Default::default() },
            Edict::default(),
        ]);
        let mut ents2 = SvEnts::default();
        let mut host2 = FakeHost { pvs: None, ..Default::default() };
        sv2.add_entities_to_packet(Some(1), Some(1), &mut ents2, &mut host2);
        assert_eq!(host2.setup_calls, 1);
        assert_eq!(ents2.numbers(), vec![1, 2, 3]);
    }

    #[test]
    fn add_entities_capacity_breaks_at_511() {
        let mut edicts = vec![Edict::default()]; // 1 client
        for _ in 0..600 {
            edicts.push(Edict::default());
        }
        let (mut sv, _) = server_with_client(edicts);
        let mut ents = SvEnts::default();
        let mut host = FakeHost::default();
        sv.add_entities_to_packet(Some(1), Some(1), &mut ents, &mut host);
        assert_eq!(ents.num_entities, MAX_VISIBLE_PACKET - 1);
        assert_eq!(sv.c_fullsend, (MAX_VISIBLE_PACKET - 1) as i32);
        assert!(host.msg_devs.iter().any(|m| m.contains("too many entities")));
        // break после 512-го успешного AddToFullPack (вызовы e=1..=512)
        assert_eq!(host.add_calls.len(), MAX_VISIBLE_PACKET);
    }

    #[test]
    fn add_entities_add_false_no_pushmsec_no_camera() {
        let (mut sv, c) = server_with_client(vec![
            Edict::default(),
            Edict { aiment: Some(3), ..Default::default() },
            Edict { effects: EF_MERGE_VISIBILITY, ..Default::default() },
        ]);
        let mut ents = SvEnts::default();
        let mut host = FakeHost { add_result: false, ..Default::default() };
        sv.add_entities_to_packet(Some(1), Some(1), &mut ents, &mut host);
        assert_eq!(ents.num_entities, 0);
        assert_eq!(sv.edicts[1].pushmsec, 0);
        assert_eq!(sv.clients[c].num_cameras, 0);
        assert_eq!(sv.c_fullsend, 0);
    }

    #[test]
    fn emit_packet_entities_no_delta_and_merge() {
        let (mut sv, c) = server_with_client(vec![Edict::default(), Edict::default(), Edict::default()]);
        // to-frame (outgoing=0): entities 1,3 ; from нет (delta=-1)
        sv.packet_entities[0] = EntityState::new(1);
        sv.packet_entities[1] = EntityState::new(3);
        {
            let cl = &mut sv.clients[c];
            let f = cl.frame_mut(0);
            f.first_entity = 0;
            f.num_entities = 2;
        }
        let mut msg = RecordingSizeBuf::new();
        let mut host = FakeHost::default();
        sv.emit_packet_entities(c, &mut msg, &mut host);
        assert_eq!(msg.bytes(), vec![svc_packetentities]);
        assert_eq!(msg.words(), vec![2, 0]); // count + end marker
        // обе — новые от baseline force=true
        assert_eq!(host.delta_calls.len(), 2);
        assert!(host.delta_calls.iter().all(|d| d.force && d.new_number.is_some()));
        assert_eq!(host.delta_calls[0].new_number, Some(1));
        assert!(host.delta_calls[0].is_player); // 1 <= maxclients
        assert_eq!(host.delta_calls[1].new_number, Some(3));
        assert!(host.delta_calls[1].is_player); // 3 <= 4
    }

    #[test]
    fn emit_packet_entities_delta_merge_removals() {
        let (mut sv, c) = server_with_client(vec![
            Edict::default(), // 1
            Edict { free: true, ..Default::default() }, // 2 — удалён полностью → force removal
            Edict::default(), // 3
            Edict::default(), // 4
        ]);
        // from (seq 5): 1,2,4 (first=10); to (seq 0): 1,3,4 (first=20)
        for (pos, n) in [(10, 1), (11, 2), (12, 4), (20, 1), (21, 3), (22, 4)] {
            sv.packet_entities[pos] = EntityState::new(n);
        }
        sv.next_client_entities = 100;
        sv.num_client_entities = 4096;
        {
            let cl = &mut sv.clients[c];
            cl.delta_sequence = 5;
            let from = cl.frame_mut(5);
            from.first_entity = 10;
            from.num_entities = 3;
            let to = cl.frame_mut(0);
            to.first_entity = 20;
            to.num_entities = 3;
        }
        let mut msg = RecordingSizeBuf::new();
        let mut host = FakeHost::default();
        sv.emit_packet_entities(c, &mut msg, &mut host);
        assert_eq!(msg.bytes(), vec![svc_deltapacketentities, 5]);
        assert_eq!(msg.words(), vec![3, 0]);
        // порядок merge: 1==1 (delta, no force), 2>... old 2 removal force=true(free), 3 new force=true, 4==4
        let seq: Vec<(Option<i32>, Option<i32>, bool)> = host
            .delta_calls
            .iter()
            .map(|d| (d.old_number, d.new_number, d.force))
            .collect();
        assert_eq!(
            seq,
            vec![
                (Some(1), Some(1), false),
                (Some(2), None, true),
                (Some(3), Some(3), true), // baseline old = number 3
                (Some(4), Some(4), false),
            ]
        );
    }

    #[test]
    fn emit_packet_entities_stale_delta_falls_back() {
        let (mut sv, c) = server_with_client(vec![Edict::default()]);
        sv.packet_entities[0] = EntityState::new(7);
        sv.next_client_entities = 100;
        sv.num_client_entities = 10; // oldest = 90; from.first=0 <= 90 → stale
        {
            let cl = &mut sv.clients[c];
            cl.delta_sequence = 2;
            let from = cl.frame_mut(2);
            from.first_entity = 0;
            from.num_entities = 5;
            let to = cl.frame_mut(0);
            to.first_entity = 0;
            to.num_entities = 1;
        }
        let mut msg = RecordingSizeBuf::new();
        let mut host = FakeHost::default();
        sv.emit_packet_entities(c, &mut msg, &mut host);
        assert_eq!(msg.bytes(), vec![svc_packetentities]);
        assert!(host.msg_devs.iter().any(|m| m.contains("out of date entities")));
        assert_eq!(host.delta_calls.len(), 1);
        assert!(host.delta_calls[0].force);
    }

    #[test]
    fn emit_events_found_notfound_firetime_and_clearing() {
        let (mut sv, c) = server_with_client(vec![Edict::default()]);
        sv.packet_entities[0] = EntityState::new(9);
        {
            let cl = &mut sv.clients[c];
            let f = cl.frame_mut(0);
            f.first_entity = 0;
            f.num_entities = 1;
            // слот 0: найден (ent 9), origin задан флагом → не чистится; без FEVENT_ANGLES angles чистятся
            cl.events[0].index = 5;
            cl.events[0].entity_index = 9;
            cl.events[0].args.flags = FEVENT_ORIGIN;
            cl.events[0].args.origin = [1.0, 2.0, 3.0];
            cl.events[0].args.angles = [4.0, 5.0, 6.0];
            cl.events[0].args.velocity = [7.0, 8.0, 9.0];
            cl.events[0].args.fparam1 = 1.5; // ненулевой → delta event пишется
            cl.events[0].fire_time = 0.12;
            // слот 1: не найден (ent 42)
            cl.events[1].index = 6;
            cl.events[1].entity_index = 42;
        }
        let mut msg = RecordingSizeBuf::new();
        let mut host = FakeHost::default();
        sv.emit_events(c, &mut msg, &mut host);
        assert_eq!(msg.bytes(), vec![svc_event]);
        assert!(msg.ops.contains(&MsgOp::UBitLong { value: 2, bits: 5 }));
        assert!(msg.ops.contains(&MsgOp::UBitLong { value: 5, bits: MAX_EVENT_BITS as u32 }));
        assert!(msg.ops.contains(&MsgOp::UBitLong { value: 0, bits: MAX_ENTITY_BITS as u32 })); // packet_index 0
        assert!(msg.ops.contains(&MsgOp::Word(12))); // q_rint(0.12*100)
        // C: delta-event пишется и для найденного (ненулевой args), и для не найденного (args.entindex=42 ≠ 0)
        assert_eq!(host.delta_event_calls, 2);
        // все слоты очищены
        for i in 0..MAX_EVENT_QUEUE {
            assert_eq!(sv.clients[c].events[i].index, 0);
            assert_eq!(sv.clients[c].events[i].packet_index, -1);
            assert_eq!(sv.clients[c].events[i].entity_index, -1);
        }
    }

    #[test]
    fn emit_events_empty_is_noop_and_cap31() {
        let (mut sv, c) = server_with_client(vec![Edict::default()]);
        let mut msg = RecordingSizeBuf::new();
        let mut host = FakeHost::default();
        sv.emit_events(c, &mut msg, &mut host);
        assert!(msg.ops.is_empty());

        // 64 события → пишется 31, но очищаются все
        for i in 0..MAX_EVENT_QUEUE {
            sv.clients[c].events[i].index = (i + 1) as u16;
            sv.clients[c].events[i].entity_index = 999;
        }
        let mut msg2 = RecordingSizeBuf::new();
        sv.emit_events(c, &mut msg2, &mut host);
        assert!(msg2.ops.contains(&MsgOp::UBitLong { value: 31, bits: 5 }));
        let written = msg2
            .ops
            .iter()
            .filter(|op| matches!(op, MsgOp::UBitLong { bits, .. } if *bits == MAX_EVENT_BITS as u32))
            .count();
        assert_eq!(written, 31);
        assert!(sv.clients[c].events.iter().all(|e| e.index == 0));
    }

    #[test]
    fn emit_pings_only_spawned_layout() {
        let (mut sv, _) = server_with_client(vec![Edict::default()]);
        sv.clients[0].state = cl_state_t::cs_spawned;
        sv.clients[0].ping = 123.9; // усечение до 123
        sv.clients[0].packet_loss = 7;
        sv.clients[1].state = cl_state_t::cs_connected; // не spawned → пропуск
        sv.clients[2].state = cl_state_t::cs_spawned;
        sv.clients[2].ping = 5.0;
        sv.clients[2].packet_loss = 0;
        let mut msg = RecordingSizeBuf::new();
        sv.emit_pings(&mut msg);
        assert_eq!(msg.bytes(), vec![svc_updatepings]);
        assert_eq!(
            msg.ops,
            vec![
                MsgOp::Byte(svc_updatepings),
                MsgOp::OneBit(true),
                MsgOp::UBitLong { value: 0, bits: 5 },
                MsgOp::UBitLong { value: 123, bits: 12 },
                MsgOp::UBitLong { value: 7, bits: 7 },
                MsgOp::OneBit(true),
                MsgOp::UBitLong { value: 2, bits: 5 },
                MsgOp::UBitLong { value: 5, bits: 12 },
                MsgOp::UBitLong { value: 0, bits: 7 },
                MsgOp::OneBit(false),
            ]
        );
    }

    #[test]
    fn write_clientdata_chokecount_fixangle1_and_delta() {
        let mut e1 = Edict::default();
        e1.fixangle = 1;
        e1.angles = [10.0, 20.0, 30.0];
        e1.pushmsec = 99;
        let (mut sv, c) = server_with_client(vec![e1]);
        sv.clients[c].chokecount = 3;
        sv.clients[c].netchan.outgoing_sequence = 7;
        sv.clients[c].delta_sequence = 6;
        let mut msg = RecordingSizeBuf::new();
        let mut host = FakeHost::default();
        sv.write_clientdata_to_message(c, &mut msg, &mut host);
        assert_eq!(msg.bytes()[0], svc_chokecount);
        assert_eq!(msg.bytes()[1], 3);
        assert_eq!(sv.clients[c].chokecount, 0);
        assert!(msg.bytes().contains(&svc_setangle));
        assert!(msg.ops.contains(&MsgOp::BitAngle(10.0, 16)));
        assert!(msg.ops.contains(&MsgOp::BitAngle(30.0, 16)));
        assert_ne!(sv.edicts[1].effects & EF_NOINTERP, 0);
        assert_eq!(sv.edicts[1].fixangle, 0);
        assert_eq!(sv.edicts[1].pushmsec, 0);
        assert!(msg.bytes().contains(&svc_clientdata));
        assert!(msg.ops.contains(&MsgOp::OneBit(true)));
        assert!(msg.bytes().contains(&6u8)); // delta_sequence байт
        // frame stamp
        let fr = sv.clients[c].frame(7);
        assert_eq!(fr.senttime, sv.realtime);
        assert_eq!(fr.ping_time, -1.0);
        assert_eq!(fr.latency, -1.0);
        assert_eq!(fr.clientdata.words, [1, 2, 3, 4]);
        assert_eq!(host.last_clientdata_edict, Some((1, false)));
        assert_eq!(*msg.ops.last().unwrap(), MsgOp::OneBit(false)); // end marker
        assert!(host.weapon_calls.is_empty()); // local_weapons=false
    }

    #[test]
    fn write_clientdata_fixangle2_hltv_and_weapons() {
        let mut e1 = Edict::default();
        e1.fixangle = 2;
        e1.avelocity = [0.0, 45.0, 0.0];
        let (mut sv, c) = server_with_client(vec![e1]);
        sv.clients[c].local_weapons = true;
        let mut msg = RecordingSizeBuf::new();
        let mut host = FakeHost { get_weapon_result: true, ..Default::default() };
        sv.write_clientdata_to_message(c, &mut msg, &mut host);
        assert!(msg.bytes().contains(&svc_addangle));
        assert!(msg.ops.contains(&MsgOp::BitAngle(45.0, 16)));
        assert_eq!(sv.edicts[1].avelocity[1], 0.0);
        assert_eq!(host.weapon_calls.len(), 64);
        assert_eq!(host.weapon_calls.first(), Some(&0));
        assert_eq!(host.weapon_calls.last(), Some(&63));
        assert!(msg.ops.contains(&MsgOp::OneBit(false))); // delta=-1 ветка + end marker

        // HLTV: после svc_clientdata — ранний return (нет delta-бита/end marker)
        let (mut sv2, c2) = server_with_client(vec![Edict::default()]);
        sv2.clients[c2].hltv_proxy = true;
        let mut msg2 = RecordingSizeBuf::new();
        let mut host2 = FakeHost::default();
        sv2.write_clientdata_to_message(c2, &mut msg2, &mut host2);
        assert_eq!(msg2.bytes(), vec![svc_clientdata]);
        assert!(!msg2.ops.iter().any(|op| matches!(op, MsgOp::OneBit(_))));
    }

    #[test]
    fn write_entities_sorts_copies_ring_and_pings_gate() {
        // портал ent2 добавляет вне порядка; DLL ставит номера = ent_num, сортировка обязана упорядочить.
        // Проще: три обычных edict 1,2,3 → после сортировки 1,2,3 в кольце с first=0.
        let (mut sv, c) = server_with_client(vec![Edict::default(), Edict::default(), Edict::default()]);
        sv.clients[c].next_checkpingtime = 0.0; // realtime=100 → should_update_ping true
        let mut msg = RecordingSizeBuf::new();
        let mut host = FakeHost::default();
        let framenum_before = sv.net_framenum;
        sv.write_entities_to_client(c, &mut msg, &mut host).unwrap();
        assert_eq!(sv.net_framenum, framenum_before + 1);
        let fr = sv.clients[c].frame(sv.clients[c].netchan.outgoing_sequence);
        assert_eq!(fr.first_entity, 0);
        assert_eq!(fr.num_entities, 3);
        assert_eq!(sv.next_client_entities, 3);
        assert_eq!(sv.packet_entities[0].number, 1);
        assert_eq!(sv.packet_entities[1].number, 2);
        assert_eq!(sv.packet_entities[2].number, 3);
        // pings были отправлены (svc_updatepings присутствует)
        assert!(msg.bytes().contains(&svc_updatepings));

        // второй вызов сразу: next_checkpingtime=102 > realtime=100 → без pings
        let mut msg2 = RecordingSizeBuf::new();
        sv.write_entities_to_client(c, &mut msg2, &mut host).unwrap();
        assert!(!msg2.bytes().contains(&svc_updatepings));
        let fr2 = sv.clients[c].frame(sv.clients[c].netchan.outgoing_sequence);
        assert_eq!(fr2.first_entity, 3);
    }

    #[test]
    fn write_entities_invalid_edict_drops_client() {
        let (mut sv, c) = server_with_client(vec![Edict { free: true, ..Default::default() }]);
        let mut msg = RecordingSizeBuf::new();
        let mut host = FakeHost::default();
        sv.write_entities_to_client(c, &mut msg, &mut host).unwrap();
        assert_eq!(host.drops.len(), 1);
        assert_eq!(host.drops[0].0, c);
    }

    #[test]
    fn write_entities_overflow_wraps_and_final_message() {
        let (mut sv, c) = server_with_client(vec![Edict::default()]);
        sv.next_client_entities = 0x7FFF_FFFE - 1; // +1 entity → >= limit
        let mut msg = RecordingSizeBuf::new();
        let mut host = FakeHost::default();
        sv.write_entities_to_client(c, &mut msg, &mut host).unwrap();
        assert_eq!(host.finals.len(), 1);
        assert_eq!(host.finals[0].0, "Server is running to long, reconnecting!");
        assert!(host.finals[0].1); // reconnect=true
        let fr = sv.clients[c].frame(sv.clients[c].netchan.outgoing_sequence);
        assert_eq!(fr.first_entity, 0); // сброшен до копирования
    }

    #[test]
    fn send_client_datagram_time_datagram_bits_and_overflow() {
        let (mut sv, c) = server_with_client(vec![Edict::default()]);
        sv.clients[c].datagram.write_bits(40);
        let mut host = FakeHost::default();
        sv.send_client_datagram(c, &mut host);
        assert_eq!(sv.current_player, Some(c));
        assert_eq!(sv.current_player_num, c);
        assert_eq!(host.transmits.len(), 1);
        assert_eq!(host.transmits[0].0, c);
        assert!(host.transmits[0].1 > 0);
        assert_eq!(sv.clients[c].datagram.bits_written, 0); // cleared

        // overflow клиентской датаграммы → warning, биты не копируются, всё равно clear
        sv.clients[c].datagram.write_bits(16);
        sv.clients[c].datagram.overflow = true;
        let mut host2 = FakeHost::default();
        sv.send_client_datagram(c, &mut host2);
        assert!(host2.msg_devs.iter().any(|m| m.contains("datagram overflowed")));
        assert_eq!(sv.clients[c].datagram.bits_written, 0);
        assert!(!sv.clients[c].datagram.overflow);
    }

    #[test]
    fn update_to_reliable_sendinfo_movevars_bad_and_copy() {
        let (mut sv, _) = server_with_client(vec![Edict::default()]);
        // клиент0 spawned + флаги; клиент1 connected; клиент2 fakeclient spawned; клиент3 zombie
        sv.clients[0].sendinfo = true;
        sv.clients[0].sendmovevars = true;
        sv.clients[1].state = cl_state_t::cs_connected;
        sv.clients[1].edict = Some(1);
        sv.clients[2].state = cl_state_t::cs_spawned;
        sv.clients[2].fakeclient = true;
        sv.clients[2].edict = Some(1);
        sv.clients[3].state = cl_state_t::cs_zombie;
        sv.clients[3].edict = Some(1);

        sv.reliable_datagram.write_byte(0x11);
        sv.datagram.write_byte(0x22);
        sv.spectator_datagram.write_byte(0x33);
        sv.clients[0].hltv_proxy = true;
        sv.write_bad_message = true;

        let mut host = FakeHost { random_value: 404, rand_value: 4242, ..Default::default() };
        sv.update_to_reliable_messages(&mut host);

        assert_eq!(host.full_updates, vec![0]);
        assert_eq!(host.movevars_updates, vec![0]);
        assert!(!sv.clients[0].sendinfo && !sv.clients[0].sendmovevars);
        assert!(!sv.write_bad_message); // bad-message сработал и сбросил флаг
        assert!(sv.datagram.ops.contains(&MsgOp::Byte(svc_bad)));
        assert!(sv.datagram.ops.contains(&MsgOp::Long(4242)));

        // клиент0: reliable(8) + movevars(8 от хоста до копирования) в netchan; datagram: 8(datagram+bad>8?) — проверяем ненулевое и spectator для HLTV
        assert!(sv.clients[0].netchan.message.bits_written >= 8);
        assert!(sv.clients[0].datagram.bits_written > 8);
        // клиент1 (connected): получил reliable+datagram
        assert!(sv.clients[1].netchan.message.bits_written >= 8);
        assert!(sv.clients[1].datagram.bits_written >= 8);
        // fakeclient и zombie — ничего
        assert_eq!(sv.clients[2].netchan.message.bits_written, 0);
        assert_eq!(sv.clients[3].netchan.message.bits_written, 0);
        // серверные буферы очищены по битам
        assert_eq!(sv.reliable_datagram.num_bits_written(), 0);
        assert_eq!(sv.datagram.num_bits_written(), 0);
        assert_eq!(sv.spectator_datagram.num_bits_written(), 0);
    }

    #[test]
    fn update_to_reliable_overflow_clears_and_warns() {
        let (mut sv, _) = server_with_client(vec![Edict::default()]);
        sv.datagram.overflow_flag = true;
        sv.spectator_datagram.write_byte(1);
        sv.spectator_datagram.overflow_flag = true;
        let mut host = FakeHost::default();
        sv.update_to_reliable_messages(&mut host);
        assert!(host.msg_devs.iter().any(|m| m.contains("sv.datagram overflowed")));
        assert!(host.msg_devs.iter().any(|m| m.contains("spectator_datagram overflowed")));
        assert_eq!(sv.datagram.num_bits_written(), 0);
        assert_eq!(sv.spectator_datagram.num_bits_written(), 0);
    }

    #[test]
    fn send_client_messages_timing_choke_overflow_and_dead() {
        // dead → ранний возврат (даже reliable не обновляется)
        let (mut sv, c) = server_with_client(vec![Edict::default()]);
        sv.state = sv_state_t::ss_dead;
        sv.clients[c].sendinfo = true;
        let mut host = FakeHost::default();
        sv.send_client_messages(&mut host);
        assert!(host.full_updates.is_empty());
        assert!(sv.clients[c].sendinfo);

        // живой spawned: next_messagetime в прошлом → отправка, next = realtime+frametime+updaterate
        let (mut sv, c) = server_with_client(vec![Edict::default()]);
        sv.clients[c].next_messagetime = 0.0; // realtime 100 → t<0
        sv.clients[c].cl_updaterate = 0.05;
        sv.clients[c].netchan.last_received = 100.0;
        let mut host = FakeHost::default();
        sv.send_client_messages(&mut host);
        assert_eq!(host.transmits.len(), 1);
        assert_eq!(sv.clients[c].next_messagetime, 100.0 + 0.01 + 0.05);
        assert!(!sv.clients[c].send_message);

        // choke: can_packet=false → chokecount++
        let (mut sv, c) = server_with_client(vec![Edict::default()]);
        sv.clients[c].send_message = true;
        sv.clients[c].netchan.can_packet = false;
        sv.clients[c].netchan.last_received = 100.0;
        let mut host = FakeHost::default();
        sv.send_client_messages(&mut host);
        assert_eq!(sv.clients[c].chokecount, 1);
        assert!(host.transmits.is_empty());

        // failuretime: давно не было пакетов → send подавлен (даже если стоял флаг)
        let (mut sv, c) = server_with_client(vec![Edict::default()]);
        sv.clients[c].send_message = true;
        sv.clients[c].next_messagetime = 1e9; // spawned-тайминг не взводит (t большой >2 → взведёт! нужен не-spawned)
        sv.clients[c].state = cl_state_t::cs_connected;
        sv.clients[c].netchan.last_received = 0.0; // realtime100 - 0 > 30
        sv.failuretime = 30.0;
        let mut host = FakeHost::default();
        sv.send_client_messages(&mut host);
        assert!(!sv.clients[c].send_message);
        assert!(host.transmits_reliable.is_empty() && host.transmits.is_empty());

        // overflow netchan.message → broadcast + drop + cleartime=0, сообщение всё равно уходит каналом reliable-only (connected)
        let (mut sv, c) = server_with_client(vec![Edict::default()]);
        sv.clients[c].state = cl_state_t::cs_connected;
        sv.clients[c].send_message = true;
        sv.clients[c].netchan.message.write_bits(8);
        sv.clients[c].netchan.message.overflow = true;
        sv.clients[c].netchan.cleartime = 5.0;
        sv.clients[c].name = "victim".to_owned();
        let mut host = FakeHost::default();
        sv.send_client_messages(&mut host);
        assert_eq!(host.broadcasts.len(), 1);
        assert_eq!(host.broadcasts[0].0, PRINT_HIGH);
        assert!(host.broadcasts[0].1.contains("victim overflowed"));
        assert_eq!(host.drops.len(), 1);
        assert_eq!(sv.clients[c].netchan.cleartime, 0.0);
        assert_eq!(sv.clients[c].netchan.message.bits_written, 0);
        assert_eq!(host.transmits_reliable, vec![c]);
    }

    #[test]
    fn send_client_messages_skip_local_and_hosed_guard() {
        // skip_message → пропуск одного раза
        let (mut sv, c) = server_with_client(vec![Edict::default()]);
        sv.clients[c].skip_message = true;
        sv.clients[c].send_message = true;
        let mut host = FakeHost::default();
        sv.send_client_messages(&mut host);
        assert!(!sv.clients[c].skip_message);
        assert!(host.transmits.is_empty());

        // local-адрес без limitlocal → send_message взводится
        let (mut sv, c) = server_with_client(vec![Edict::default()]);
        sv.clients[c].state = cl_state_t::cs_connected;
        sv.clients[c].netchan.remote_is_local = true;
        sv.limitlocal = false;
        sv.clients[c].netchan.last_received = 100.0;
        let mut host = FakeHost::default();
        sv.send_client_messages(&mut host);
        assert_eq!(host.transmits_reliable, vec![c]);

        // hosed: next_messagetime далеко в будущем (>2с) → принудительная отправка spawned
        let (mut sv, c) = server_with_client(vec![Edict::default()]);
        sv.clients[c].next_messagetime = 1000.0;
        sv.clients[c].netchan.last_received = 100.0;
        let mut host = FakeHost::default();
        sv.send_client_messages(&mut host);
        assert_eq!(host.transmits.len(), 1);
    }

    #[test]
    fn send_all_skip_and_inactivate() {
        let (mut sv, _) = server_with_client(vec![
            Edict::default(),
            Edict { flags: FL_FAKECLIENT, ..Default::default() },
        ]);
        // клиенты: 0 spawned(edict1), 1 connected, 2 spawned fakeclient, 3 spawned(edict2 fake-flag)
        sv.clients[1].state = cl_state_t::cs_connected;
        sv.clients[2].state = cl_state_t::cs_spawned;
        sv.clients[2].fakeclient = true;
        sv.clients[2].edict = Some(1);
        sv.clients[3].state = cl_state_t::cs_spawned;
        sv.clients[3].edict = Some(2);
        sv.clients[3].netchan.message.write_bits(24);

        // skip_updates: только spawned && !fakeclient
        sv.skip_updates();
        assert!(sv.clients[0].skip_message);
        assert!(!sv.clients[1].skip_message);
        assert!(!sv.clients[2].skip_message);
        assert!(sv.clients[3].skip_message);
        sv.clients[0].skip_message = false;
        sv.clients[3].skip_message = false;

        // inactivate: edict с FL_FAKECLIENT → drop; остальные spawned→connected, netchan.message cleared
        let mut host = FakeHost::default();
        sv.inactivate_clients(&mut host);
        assert_eq!(host.drops.len(), 1);
        assert_eq!(host.drops[0].0, 3);
        assert_eq!(sv.clients[0].state, cl_state_t::cs_connected);
        assert_eq!(sv.clients[0].netchan.message.bits_written, 0);
        assert_eq!(sv.clients[2].state, cl_state_t::cs_connected); // fakeclient-поле ≠ FL_FAKECLIENT на edict

        // dead: ничего
        let (mut svd, _) = server_with_client(vec![Edict::default()]);
        svd.state = sv_state_t::ss_dead;
        svd.skip_updates();
        assert!(!svd.clients[0].skip_message);
        let mut hostd = FakeHost::default();
        svd.inactivate_clients(&mut hostd);
        assert!(hostd.drops.is_empty());
        svd.send_messages_to_all(&mut hostd);
        assert!(hostd.transmits_reliable.is_empty() && hostd.transmits.is_empty());
    }

    #[test]
    fn send_messages_to_all_marks_connected_and_sends() {
        let (mut sv, _) = server_with_client(vec![Edict::default()]);
        sv.clients[0].netchan.last_received = 100.0; // иначе failuretime (100-0 > 30) подавляет отправку
        sv.clients[1].state = cl_state_t::cs_connected;
        sv.clients[1].edict = Some(1);
        sv.clients[1].netchan.last_received = 100.0;
        sv.clients[2].state = cl_state_t::cs_spawned;
        sv.clients[2].fakeclient = true; // SendMessagesToAll НЕ фильтрует fakeclient при выставлении (фильтр — в SendClientMessages)
        sv.clients[2].edict = Some(1);
        sv.clients[2].netchan.last_received = 100.0;
        let mut host = FakeHost::default();
        sv.send_messages_to_all(&mut host);
        // клиент1 (connected, не fake) получил reliable-only; клиент2 (fake) пропущен внутри SendClientMessages
        assert!(host.transmits_reliable.contains(&1));
        assert!(!host.transmits_reliable.contains(&2));
        assert!(host.transmits.iter().any(|(c, _)| *c == 0)); // spawned клиент0 — датаграмма
    }

    #[test]
    fn default_host_smoke() {
        let (mut sv, c) = server_with_client(vec![Edict::default()]);
        let mut host = DefaultSvFrameHost;
        let mut msg = RecordingSizeBuf::new();
        sv.write_clientdata_to_message(c, &mut msg, &mut host);
        assert!(msg.bytes().contains(&svc_clientdata));
        sv.send_client_messages(&mut host); // не паникует; Default ничего не добавляет
    }

    #[test]
    fn client_from_edict_spawned_only_semantics() {
        let (mut sv, _) = server_with_client(vec![Edict::default(), Edict::default()]);
        sv.clients[1].state = cl_state_t::cs_connected;
        sv.clients[1].edict = Some(2);
        assert_eq!(sv.client_from_edict(Some(1), true), Some(0));
        assert_eq!(sv.client_from_edict(Some(2), true), None); // connected, не spawned
        assert_eq!(sv.client_from_edict(Some(2), false), Some(1));
        assert_eq!(sv.client_from_edict(None, true), None);
        assert_eq!(sv.client_from_edict(Some(99), true), None);
        // RefCell-импорт не нужен; просто чтобы линтер не ругался на unused в тестах
        let _ = RefCell::new(0);
    }
}
