//! Порт `xash3d/engine/client/cl_events.c` (513 строк, клиентская система событий).
//!
//! Чистая логика (очередь, precache-индексы, регистрация хуков, fire/queue,
//! parse-override'ы, playback-валидация) перенесена реально. Движковые
//! зависимости сведены к локальным trait'ам/минимальным типам:
//! - `BitReader` — dedup `BF_ReadUBitLong/BF_ReadOneBit/BF_ReadWord` (`sizebuf_t`).
//! - `DeltaEventDecoder` — dedup `MSG_ReadDeltaEvent` (`net_encode.c`).
//!   Реальный декодер: `NetEncodeDeltaDecoder` (адаптер над `w1_b042`
//!   `DeltaState::MSG_ReadDeltaEvent`, таблица `event_t` поднимается из
//!   текста `delta.lst` в конструкторе). Нейтральная заглушка без паник:
//!   `IdentityDeltaDecoder` (+ legacy `TodoDeltaDecoder` тем же телом) — `*to = *from`,
//!   поток не читает; только для офлайн/тестовых путей без дельта-бит.
//! - `EventArgs`/`EventInfo`/`EventState`/`UserEvent`/`EntityStateSnapshot` —
//!   dedup `event_args_t`/`event_info_t`/`event_state_t`/`cl_user_event_t`/
//!   `entity_state_t`+`cl_entity_t.curstate` (только нужные поля).
//! - `MsgDev` — `ClientEvents::logs` (запись строк, без печати).
//!
//! Отличия ради безопасности Rust (в C — UB/out-of-bounds), задокументированы
//! у мест: индекс `== MAX_EVENTS` в `CL_PlaybackEvent`/`CL_FireEvent`
//! (C проверяет `> MAX_EVENTS` и лезет в `precache[MAX_EVENTS]`),
//! modulo по `num_client_entities == 0`, `lastnum > MAX_EVENTS` в регистрации.

#![forbid(unsafe_code)]

/// C: `MAX_EVENT_BITS`.
pub const MAX_EVENT_BITS: u32 = 10;
/// C: `MAX_EVENTS = (1 << MAX_EVENT_BITS)`.
pub const MAX_EVENTS: usize = 1 << MAX_EVENT_BITS;
/// C: `MAX_ENTITY_BITS`.
pub const MAX_ENTITY_BITS: u32 = 12;
/// C: `MAX_EVENT_QUEUE`.
pub const MAX_EVENT_QUEUE: usize = 64;
/// C: `CS_SIZE`.
pub const CS_SIZE: usize = 64;

// --- event_flags.h (dedup) ---
/// C: `FEV_NOTHOST`.
pub const FEV_NOTHOST: i32 = 1 << 0;
/// C: `FEV_RELIABLE`.
pub const FEV_RELIABLE: i32 = 1 << 1;
/// C: `FEV_GLOBAL`.
pub const FEV_GLOBAL: i32 = 1 << 2;
/// C: `FEV_UPDATE`.
pub const FEV_UPDATE: i32 = 1 << 3;
/// C: `FEV_HOSTONLY`.
pub const FEV_HOSTONLY: i32 = 1 << 4;
/// C: `FEV_SERVER`.
pub const FEV_SERVER: i32 = 1 << 5;
/// C: `FEV_CLIENT`.
pub const FEV_CLIENT: i32 = 1 << 6;

// --- event_args.h (dedup) ---
/// C: `FEVENT_ORIGIN`.
pub const FEVENT_ORIGIN: i32 = 1 << 0;
/// C: `FEVENT_ANGLES`.
pub const FEVENT_ANGLES: i32 = 1 << 1;

// --- mathlib.h (dedup) ---
pub const PITCH: usize = 0;
pub const YAW: usize = 1;
pub const ROLL: usize = 2;

/// C: `VectorIsNull(v)` — все три компоненты ровно `0.0`.
pub fn vector_is_null(v: &[f32; 3]) -> bool {
    v[0] == 0.0 && v[1] == 0.0 && v[2] == 0.0
}

/// C: `bound(min, val, max)` — кламп в `[min, max]`.
pub fn bound(min: i32, val: i32, max: i32) -> i32 {
    if val < min {
        min
    } else if val > max {
        max
    } else {
        val
    }
}

fn truncate_cs_name(s: &str) -> String {
    // C: Q_strncpy(name, sz, CS_SIZE) с NUL — помещается CS_SIZE-1 байт.
    let mut out = String::new();
    for ch in s.chars() {
        if out.len() + ch.len_utf8() > CS_SIZE - 1 {
            break;
        }
        out.push(ch);
    }
    out
}

/// dedup: `event_args_t` (`common/event_args.h`), поля/порядок как в C.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[repr(C)]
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

/// dedup: `event_info_t` (`common/world.h`); `index == 0` — слот свободен.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EventInfo {
    pub index: u16,
    pub packet_index: i16,
    pub entity_index: i16,
    pub fire_time: f32,
    pub args: EventArgs,
    pub flags: i32,
}

/// dedup: `event_state_t`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EventState {
    pub ei: [EventInfo; MAX_EVENT_QUEUE],
}
impl Default for EventState {
    fn default() -> Self {
        Self {
            ei: std::array::from_fn(|_| EventInfo::default()),
        }
    }
}

/// dedup: хук `pfnEventHook` (`client.h`); в C — function pointer.
pub type EventHook = Box<dyn FnMut(&EventArgs)>;

/// dedup: `cl_user_event_t` (`client.h`), имя усечено до `CS_SIZE-1`.
pub struct UserEvent {
    pub name: String,
    pub index: u16,
    pub func: Option<EventHook>,
}

/// dedup: нужные поля `entity_state_t` / `cl_entity_t.curstate`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EntityStateSnapshot {
    pub origin: [f32; 3],
    pub angles: [f32; 3],
    pub velocity: [f32; 3],
}

/// dedup: `BF_Read*` по `sizebuf_t`.
pub trait BitReader {
    fn read_ubit_long(&mut self, bits: u32) -> i32;
    fn read_one_bit(&mut self) -> bool;
    fn read_word(&mut self) -> u16;
}

/// dedup: `MSG_ReadDeltaEvent(msg, from, to)` (`net_encode.c`, вне этого файла).
pub trait DeltaEventDecoder<R: BitReader> {
    fn read_delta_event(&mut self, msg: &mut R, from: &EventArgs, to: &mut EventArgs);
}

/// Нейтральный декодер: `*to = *from`, поток не читает (бит не потребляет).
/// Без паник; годится только для путей без дельта-бит (офлайн/тесты) —
/// на реальном потоке биты рассинхронизируются, нужен `NetEncodeDeltaDecoder`.
pub struct IdentityDeltaDecoder;
impl<R: BitReader> DeltaEventDecoder<R> for IdentityDeltaDecoder {
    fn read_delta_event(&mut self, _msg: &mut R, from: &EventArgs, to: &mut EventArgs) {
        *to = *from;
    }
}

/// Legacy-имя (сохранено ради совместимости API, в т.ч. как значение):
/// тот же identity-декодер, что и `IdentityDeltaDecoder`.
pub struct TodoDeltaDecoder;
impl<R: BitReader> DeltaEventDecoder<R> for TodoDeltaDecoder {
    fn read_delta_event(&mut self, _msg: &mut R, from: &EventArgs, to: &mut EventArgs) {
        *to = *from;
    }
}

// --- Адаптер над w1_b042 (net_encode): реальный MSG_ReadDeltaEvent ---
//
// Совпадение API: w1_b042::EventArgs поле-в-поле идентичен локальному
// (assert'ы ниже — compile-time), Sizebuf::BF_Read* маппится на BitReader
// 1-в-1. Расхождения закрыты адаптером: байт-слайс-интерфейс w1_b042 ->
// безопасная LE-конверсия без unsafe (`#![forbid(unsafe_code)]` сохранён);
// требование инициализированной таблицы -> скрипт delta.lst в конструкторе
// + guard: неинициализированная `event_t` => identity-копия, без паники
// (сам w1_b042 в этом месте паникует, table_or_panic).

const EVENT_ARGS_BYTES: usize = core::mem::size_of::<EventArgs>();

const _: () = {
    use std::mem::{align_of, offset_of, size_of};
    assert!(size_of::<EventArgs>() == size_of::<w1_b042::EventArgs>());
    assert!(align_of::<EventArgs>() == align_of::<w1_b042::EventArgs>());
    assert!(offset_of!(EventArgs, flags) == offset_of!(w1_b042::EventArgs, flags));
    assert!(offset_of!(EventArgs, entindex) == offset_of!(w1_b042::EventArgs, entindex));
    assert!(offset_of!(EventArgs, origin) == offset_of!(w1_b042::EventArgs, origin));
    assert!(offset_of!(EventArgs, angles) == offset_of!(w1_b042::EventArgs, angles));
    assert!(offset_of!(EventArgs, velocity) == offset_of!(w1_b042::EventArgs, velocity));
    assert!(offset_of!(EventArgs, ducking) == offset_of!(w1_b042::EventArgs, ducking));
    assert!(offset_of!(EventArgs, fparam1) == offset_of!(w1_b042::EventArgs, fparam1));
    assert!(offset_of!(EventArgs, fparam2) == offset_of!(w1_b042::EventArgs, fparam2));
    assert!(offset_of!(EventArgs, iparam1) == offset_of!(w1_b042::EventArgs, iparam1));
    assert!(offset_of!(EventArgs, iparam2) == offset_of!(w1_b042::EventArgs, iparam2));
    assert!(offset_of!(EventArgs, bparam1) == offset_of!(w1_b042::EventArgs, bparam1));
    assert!(offset_of!(EventArgs, bparam2) == offset_of!(w1_b042::EventArgs, bparam2));
};

fn put_i32(buf: &mut [u8], off: usize, v: i32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
fn put_f32(buf: &mut [u8], off: usize, v: f32) {
    buf[off..off + 4].copy_from_slice(&v.to_bits().to_le_bytes());
}
fn put_vec3(buf: &mut [u8], off: usize, v: &[f32; 3]) {
    for (i, c) in v.iter().enumerate() {
        put_f32(buf, off + i * 4, *c);
    }
}
fn get_i32(buf: &[u8], off: usize) -> i32 {
    i32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}
fn get_f32(buf: &[u8], off: usize) -> f32 {
    f32::from_bits(u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]]))
}
fn get_vec3(buf: &[u8], off: usize) -> [f32; 3] {
    [get_f32(buf, off), get_f32(buf, off + 4), get_f32(buf, off + 8)]
}

/// `EventArgs` -> LE-байты в раскладке `event_args_t` (совпадение с
/// `w1_b042::EV_FIELDS`-оффсетами гарантировано const-assert'ами выше).
fn event_args_to_bytes(a: &EventArgs) -> [u8; EVENT_ARGS_BYTES] {
    use std::mem::offset_of;
    let mut b = [0u8; EVENT_ARGS_BYTES];
    put_i32(&mut b, offset_of!(EventArgs, flags), a.flags);
    put_i32(&mut b, offset_of!(EventArgs, entindex), a.entindex);
    put_vec3(&mut b, offset_of!(EventArgs, origin), &a.origin);
    put_vec3(&mut b, offset_of!(EventArgs, angles), &a.angles);
    put_vec3(&mut b, offset_of!(EventArgs, velocity), &a.velocity);
    put_i32(&mut b, offset_of!(EventArgs, ducking), a.ducking);
    put_f32(&mut b, offset_of!(EventArgs, fparam1), a.fparam1);
    put_f32(&mut b, offset_of!(EventArgs, fparam2), a.fparam2);
    put_i32(&mut b, offset_of!(EventArgs, iparam1), a.iparam1);
    put_i32(&mut b, offset_of!(EventArgs, iparam2), a.iparam2);
    put_i32(&mut b, offset_of!(EventArgs, bparam1), a.bparam1);
    put_i32(&mut b, offset_of!(EventArgs, bparam2), a.bparam2);
    b
}

fn event_args_from_bytes(b: &[u8; EVENT_ARGS_BYTES]) -> EventArgs {
    use std::mem::offset_of;
    EventArgs {
        flags: get_i32(b, offset_of!(EventArgs, flags)),
        entindex: get_i32(b, offset_of!(EventArgs, entindex)),
        origin: get_vec3(b, offset_of!(EventArgs, origin)),
        angles: get_vec3(b, offset_of!(EventArgs, angles)),
        velocity: get_vec3(b, offset_of!(EventArgs, velocity)),
        ducking: get_i32(b, offset_of!(EventArgs, ducking)),
        fparam1: get_f32(b, offset_of!(EventArgs, fparam1)),
        fparam2: get_f32(b, offset_of!(EventArgs, fparam2)),
        iparam1: get_i32(b, offset_of!(EventArgs, iparam1)),
        iparam2: get_i32(b, offset_of!(EventArgs, iparam2)),
        bparam1: get_i32(b, offset_of!(EventArgs, bparam1)),
        bparam2: get_i32(b, offset_of!(EventArgs, bparam2)),
    }
}

/// `Sizebuf` из w1_b042 как локальный `BitReader` (BF_Read* 1-в-1).
impl BitReader for w1_b042::Sizebuf<'_> {
    fn read_ubit_long(&mut self, bits: u32) -> i32 {
        // w1_b042 принимает numbits: i32; >32 sibling сам метит overflow и даёт 0.
        self.BF_ReadUBitLong(bits.min(i32::MAX as u32) as i32) as i32
    }
    fn read_one_bit(&mut self) -> bool {
        self.BF_ReadOneBit() != 0
    }
    fn read_word(&mut self) -> u16 {
        self.BF_ReadWord() as u16
    }
}

/// Реальный дельта-декодер событий поверх `w1_b042::DeltaState`.
/// NEEDS интегратору: передать текст `delta.lst` (секция `event_t`) в `new`;
/// на клиенте поля могут приходить по `svc_deltatable` — тогда `from_state`
/// с состоянием, уже поднятым снаружи. Пустой скрипт = только авто-поля
/// `velocity[0..2]` (как в C после `Delta_InitFields`).
pub struct NetEncodeDeltaDecoder {
    state: w1_b042::DeltaState,
}

impl NetEncodeDeltaDecoder {
    /// Поднять таблицы из текста `delta.lst`; ошибка парсинга — `Err`, не паника.
    pub fn new(script: &[u8]) -> Result<Self, String> {
        let mut state = w1_b042::DeltaState::new();
        state.Delta_Init(script, false)?;
        // Как Delta_InitClient: таблица с полями активна. В w1_b042 после
        // Delta_Init флаг delta_init уже взведён и InitClient — no-op, а
        // авто-поля velocity из пустого скрипта иначе остаются неподнятыми.
        if let Some(i) = state.Delta_FindStruct("event_t") {
            if !state.tables[i].pFields.is_empty() {
                state.tables[i].bInitialized = true;
            }
        }
        Ok(Self { state })
    }

    /// Декодер поверх состояния, инициализированного снаружи (политика guard'а та же).
    pub fn from_state(state: w1_b042::DeltaState) -> Self {
        Self { state }
    }

    pub fn state(&self) -> &w1_b042::DeltaState {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut w1_b042::DeltaState {
        &mut self.state
    }

    /// Таблица `event_t` найдена и инициализирована (иначе сработал бы паничный путь w1_b042).
    pub fn event_table_ready(&self) -> bool {
        self.state
            .Delta_FindStruct("event_t")
            .map(|i| self.state.tables[i].bInitialized)
            .unwrap_or(false)
    }
}

impl<'a> DeltaEventDecoder<w1_b042::Sizebuf<'a>> for NetEncodeDeltaDecoder {
    fn read_delta_event(&mut self, msg: &mut w1_b042::Sizebuf<'a>, from: &EventArgs, to: &mut EventArgs) {
        if !self.event_table_ready() {
            // Нейтральный fallback: без паники и без чтения потока (см. NEEDS в SUMMARY.md).
            *to = *from;
            return;
        }
        let from_bytes = event_args_to_bytes(from);
        let mut to_bytes = from_bytes;
        self.state.MSG_ReadDeltaEvent(msg, &from_bytes, &mut to_bytes);
        *to = event_args_from_bytes(&to_bytes);
    }
}

/// Восстановление viewangles из state angles (два места в `CL_ParseEvent`):
/// `angles[PITCH] = -state.angles[PITCH] * 3; angles[YAW] = state.angles[YAW]; angles[ROLL] = 0`.
pub fn restore_viewangles(state_angles: &[f32; 3]) -> [f32; 3] {
    [-state_angles[PITCH] * 3.0, state_angles[YAW], 0.0]
}

/// Заполнить только нулевые векторы `args` из снимка (origin/angles/velocity).
pub fn fill_null_vectors(args: &mut EventArgs, src: &EntityStateSnapshot) {
    if vector_is_null(&args.origin) {
        args.origin = src.origin;
    }
    if vector_is_null(&args.angles) {
        args.angles = src.angles;
    }
    if vector_is_null(&args.velocity) {
        args.velocity = src.velocity;
    }
}

/// Состояние клиента+регистра, нужное `cl_events.c` (dedup полей
/// `cl`/`clgame`/`cls`/`cl.refdef`/`cl.frame`/`cl.predicted`).
pub struct ClientEvents {
    /// C: `cl.events` — очередь.
    pub queue: EventState,
    /// C: `cl.event_precache[MAX_EVENTS][CS_SIZE]`.
    pub event_precache: Vec<String>,
    /// C: `clgame.events[MAX_EVENTS]` — плотный с начала массив, `None` = NULL.
    pub user_events: Vec<Option<UserEvent>>,
    /// C: `cl.time`.
    pub time: f32,
    /// C: `cl_trace_events->integer`.
    pub trace_events: bool,
    /// C: `cl.playernum` (0-based).
    pub playernum: i32,
    /// C: `cl.maxclients`.
    pub maxclients: i32,
    /// C: `cl.refdef.cl_viewangles`.
    pub viewangles: [f32; 3],
    /// C: `cl.frame.client.origin` / `.velocity`.
    pub frame_client_origin: [f32; 3],
    pub frame_client_velocity: [f32; 3],
    /// C: `cl.predicted.origin` / `.velocity` / `.usehull`.
    pub predicted_origin: [f32; 3],
    pub predicted_velocity: [f32; 3],
    pub predicted_usehull: i32,
    /// C: `CL_IsPredicted()`.
    pub is_predicted: bool,
    /// C: `cl.frame.first_entity`.
    pub first_entity: i32,
    /// C: `cls.num_client_entities`.
    pub num_client_entities: i32,
    /// C: `cls.packet_entities[]` (dedup-снимки).
    pub packet_entities: Vec<EntityStateSnapshot>,
    /// C: `CL_GetEntityByIndex` — снимок curstate по entindex.
    pub entities: Vec<Option<EntityStateSnapshot>>,
    /// C: `MsgDev(...)` — записанные строки (для тестов/диагностики).
    pub logs: Vec<String>,
}

impl Default for ClientEvents {
    fn default() -> Self {
        Self::new()
    }
}

impl ClientEvents {
    pub fn new() -> Self {
        Self {
            queue: EventState::default(),
            event_precache: vec![String::new(); MAX_EVENTS],
            user_events: (0..MAX_EVENTS).map(|_| None).collect(),
            time: 0.0,
            trace_events: false,
            playernum: 0,
            maxclients: 0,
            viewangles: [0.0; 3],
            frame_client_origin: [0.0; 3],
            frame_client_velocity: [0.0; 3],
            predicted_origin: [0.0; 3],
            predicted_velocity: [0.0; 3],
            predicted_usehull: 0,
            is_predicted: false,
            first_entity: 0,
            num_client_entities: 0,
            packet_entities: Vec::new(),
            entities: Vec::new(),
            logs: Vec::new(),
        }
    }

    fn log(&mut self, level: &str, msg: String) {
        self.logs.push(format!("{level}: {msg}"));
    }

    /// Заполнить precache (C: заполняется вне этого файла при загрузке ресурсов).
    pub fn set_precache(&mut self, index: usize, name: &str) {
        if index < MAX_EVENTS {
            self.event_precache[index] = truncate_cs_name(name);
        }
    }

    /// C: `CL_ResetEvent` — полный ноль структуры.
    pub fn reset_event(ei: &mut EventInfo) {
        *ei = EventInfo::default();
    }

    /// C: `CL_SetEventIndex`. Пустое имя игнорируется; поиск по плотному
    /// массиву до первого `None` (break, не continue). Возвращает, нашлось ли.
    pub fn set_event_index(&mut self, name: &str, ev_index: i32) -> bool {
        if name.is_empty() {
            return false;
        }
        for slot in self.user_events.iter_mut() {
            let Some(ev) = slot else { break };
            if ev.name.eq_ignore_ascii_case(name) {
                ev.index = ev_index as u16;
                return true;
            }
        }
        false
    }

    /// C: `CL_EventIndex` — с 1, пока precache[i] непуст (разрыв = стоп), 0 если нет.
    pub fn event_index(&self, name: &str) -> u16 {
        if name.is_empty() {
            return 0;
        }
        for (i, entry) in self.event_precache.iter().enumerate().skip(1).take(MAX_EVENTS - 1) {
            if entry.is_empty() {
                break;
            }
            if entry.eq_ignore_ascii_case(name) {
                return i as u16;
            }
        }
        0
    }

    /// C: `CL_IndexEvent` — `None` при `index >= MAX_EVENTS`, иначе строка (в т.ч. пустая).
    pub fn index_event(&self, index: u16) -> Option<&str> {
        if index as usize >= MAX_EVENTS {
            return None;
        }
        self.event_precache.get(index as usize).map(String::as_str)
    }

    /// C: `CL_RegisterEvent`. `lastnum == MAX_EVENTS` (и `>`, в C — UB) — D_ERROR и возврат.
    /// Существующий слот затирается в ноль (index сбрасывается, проставится позже).
    /// Возвращает, зарегистрировалось ли.
    pub fn register_event(&mut self, lastnum: usize, name: &str, func: Option<EventHook>) -> bool {
        if lastnum >= MAX_EVENTS {
            self.log("D_ERROR", "CL_RegisterEvent: MAX_EVENTS hit!".to_string());
            return false;
        }
        self.user_events[lastnum] = Some(UserEvent {
            name: truncate_cs_name(name),
            index: 0,
            func,
        });
        true
    }

    fn precache_name_bounded(&self, index: u16) -> String {
        // C: bound(1, index, MAX_EVENTS) затем precache[idx]; в Rust idx клампим
        // к MAX_EVENTS-1, чтобы не выйти за массив при index == MAX_EVENTS.
        let idx = bound(1, index as i32, MAX_EVENTS as i32).min(MAX_EVENTS as i32 - 1);
        self.event_precache
            .get(idx.max(0) as usize)
            .cloned()
            .unwrap_or_default()
    }

    /// C: `CL_FireEvent`. `index == 0` — сразу false; trace-лог при включённом
    /// `cl_trace_events`; `true` только если найден хук и вызван.
    pub fn fire_event(&mut self, ei: &EventInfo) -> bool {
        if ei.index == 0 {
            return false;
        }
        let bounded_name = self.precache_name_bounded(ei.index);
        if self.trace_events {
            let a = &ei.args;
            self.log(
                "D_INFO",
                format!(
                    "^3EVENT  {} AT {:.2} {:.2} {:.2}\n     {:.2} {:.2}\n     {} {}\n     {} {}",
                    bounded_name,
                    a.origin[0],
                    a.origin[1],
                    a.origin[2],
                    a.fparam1,
                    a.fparam2,
                    a.iparam1,
                    a.iparam2,
                    if a.bparam1 != 0 { "TRUE" } else { "FALSE" },
                    if a.bparam2 != 0 { "TRUE" } else { "FALSE" },
                ),
            );
        }
        for slot in self.user_events.iter_mut() {
            let Some(ev) = slot else {
                self.log("D_ERROR", format!("CL_FireEvent: {bounded_name} not precached"));
                break;
            };
            if ev.index == ei.index {
                if ev.func.is_some() {
                    let args = ei.args;
                    ev.func.as_mut().expect("checked above")(&args);
                    return true;
                }
                let name = self
                    .event_precache
                    .get(ei.index as usize)
                    .cloned()
                    .unwrap_or_default();
                self.log("D_ERROR", format!("CL_FireEvent: {name} not hooked"));
                break;
            }
        }
        false
    }

    /// C: `CL_FireEvents` — перед отрисовкой кадра: пропустить пустые и
    /// отложенные (`fire_time != 0 && fire_time > time`), остальные fired +
    /// безусловный reset слота.
    pub fn fire_events(&mut self) {
        for i in 0..MAX_EVENT_QUEUE {
            let ei = self.queue.ei[i];
            if ei.index == 0 {
                continue;
            }
            if ei.fire_time != 0.0 && ei.fire_time > self.time {
                continue;
            }
            let _success = self.fire_event(&ei);
            Self::reset_event(&mut self.queue.ei[i]);
        }
    }

    /// C: `CL_FindEmptyEvent` — первый слот с `index == 0` (в Rust — его позиция).
    pub fn find_empty_event(&self) -> Option<usize> {
        (0..MAX_EVENT_QUEUE).find(|&i| self.queue.ei[i].index == 0)
    }

    /// C: `CL_FindUnreliableEvent` — первый слот, где НЕ (занят и reliable);
    /// т.е. пустой слот тоже возвращается (особенность оригинала сохранена).
    pub fn find_unreliable_event(&self) -> Option<usize> {
        for i in 0..MAX_EVENT_QUEUE {
            let ei = &self.queue.ei[i];
            if ei.index != 0 && (ei.flags & FEV_RELIABLE) != 0 {
                continue;
            }
            return Some(i);
        }
        None
    }

    /// C: `CL_QueueEvent`. Unreliable при полной очереди молча отбрасывается;
    /// reliable вытесняет первый unreliable-слот. `fire_time = delay != 0
    /// ? time + delay : 0`. Возвращает позицию слота, если поставлено.
    pub fn queue_event(&mut self, flags: i32, index: i32, delay: f32, args: &EventArgs) -> Option<usize> {
        let unreliable = (flags & FEV_RELIABLE) == 0;
        let mut slot = self.find_empty_event();
        if slot.is_none() && unreliable {
            return None;
        }
        if slot.is_none() {
            slot = self.find_unreliable_event();
            if slot.is_none() {
                return None;
            }
        }
        let ei = &mut self.queue.ei[slot.expect("resolved above")];
        ei.index = index as u16;
        ei.fire_time = if delay != 0.0 { self.time + delay } else { 0.0 };
        ei.flags = flags;
        ei.args = *args;
        slot
    }

    fn entity_by_index(&self, entindex: i32) -> Option<EntityStateSnapshot> {
        if entindex < 0 {
            return None;
        }
        self.entities.get(entindex as usize).copied().flatten()
    }

    fn packet_entity_state(&self, packet_ent: i32) -> Option<&EntityStateSnapshot> {
        // C: &cls.packet_entities[(first_entity + packet_ent) % num_client_entities]
        if self.num_client_entities <= 0 {
            return None;
        }
        let slot = (self.first_entity + packet_ent).rem_euclid(self.num_client_entities);
        self.packet_entities.get(slot as usize)
    }

    /// C: `CL_ParseReliableEvent`. Порядок чтения: индекс, [delay-bit + word/100],
    /// delta-событие; нулевые векторы добиваются из энтити; очередь — reliable|server.
    pub fn parse_reliable_event<R: BitReader, D: DeltaEventDecoder<R>>(
        &mut self,
        msg: &mut R,
        decoder: &mut D,
    ) {
        let nullargs = EventArgs::default();
        let mut args = EventArgs::default();
        let event_index = msg.read_ubit_long(MAX_EVENT_BITS);
        let mut delay = 0.0f32;
        if msg.read_one_bit() {
            delay = msg.read_word() as f32 * (1.0 / 100.0);
        }
        decoder.read_delta_event(msg, &nullargs, &mut args);
        if let Some(p_ent) = self.entity_by_index(args.entindex) {
            fill_null_vectors(&mut args, &p_ent);
        }
        self.queue_event(FEV_RELIABLE | FEV_SERVER, event_index, delay, &args);
    }

    /// C: `CL_ParseEvent` — пакет из до 32 событий (5 бит). Добивка
    /// origin/angles/velocity по ветвлениям оригинала 1-в-1 (включая то, что
    /// для нелокального клиента-в-рекруте без state фолбэк на энтити не сработает).
    pub fn parse_event<R: BitReader, D: DeltaEventDecoder<R>>(&mut self, msg: &mut R, decoder: &mut D) {
        let nullargs = EventArgs::default();
        let num_events = msg.read_ubit_long(5);
        for _ in 0..num_events {
            let event_index = msg.read_ubit_long(MAX_EVENT_BITS);
            let mut args = EventArgs::default();
            let mut has_update = false;
            let packet_ent: i32;
            if msg.read_one_bit() {
                packet_ent = msg.read_ubit_long(MAX_ENTITY_BITS);
                if msg.read_one_bit() {
                    decoder.read_delta_event(msg, &nullargs, &mut args);
                    has_update = true;
                }
            } else {
                packet_ent = -1;
            }
            let _ = has_update; // в C тоже только выставляется, дальше не читается
            let state = if packet_ent != -1 {
                self.packet_entity_state(packet_ent).copied()
            } else {
                None
            };

            if args.entindex >= 1 && args.entindex <= self.maxclients {
                if (args.entindex - 1) == self.playernum {
                    if state.is_some() && !self.is_predicted {
                        args.angles = restore_viewangles(&state.expect("checked").angles);
                    } else {
                        args.angles = self.viewangles;
                    }
                    args.origin = self.frame_client_origin;
                    args.velocity = self.frame_client_velocity;
                } else if let Some(state) = state {
                    args.angles = restore_viewangles(&state.angles);
                    if vector_is_null(&args.origin) {
                        args.origin = state.origin;
                    }
                    if vector_is_null(&args.velocity) {
                        args.velocity = state.velocity;
                    }
                }
            } else if let Some(state) = state {
                fill_null_vectors(&mut args, &state);
            } else if let Some(p_ent) = self.entity_by_index(args.entindex) {
                fill_null_vectors(&mut args, &p_ent);
            }

            let delay = if msg.read_one_bit() {
                msg.read_word() as f32 * (1.0 / 100.0)
            } else {
                0.0
            };
            self.queue_event(0, event_index, delay, &args);
        }
    }

    /// C: `CL_PlaybackEvent` (параметр `pInvoker` в C не используется —
    /// `entindex` всегда `playernum + 1`, поэтому здесь опущен).
    /// Отклонения ради безопасности: `eventindex == MAX_EVENTS` отбраковывается
    /// (в C проверка `> MAX_EVENTS` пропускает его в `precache[MAX_EVENTS]` — OOB).
    pub fn playback_event(
        &mut self,
        flags: i32,
        eventindex: u16,
        delay: f32,
        origin: Option<[f32; 3]>,
        angles: Option<[f32; 3]>,
        fparam1: f32,
        fparam2: f32,
        iparam1: i32,
        iparam2: i32,
        bparam1: i32,
        bparam2: i32,
    ) -> bool {
        if eventindex < 1 || eventindex as usize >= MAX_EVENTS {
            self.log(
                "D_ERROR",
                format!("CL_PlaybackEvent: invalid eventindex {eventindex}"),
            );
            return false;
        }
        if (flags & FEV_SERVER) != 0 {
            self.log(
                "D_WARN",
                "CL_PlaybackEvent: event with FEV_SERVER flag!".to_string(),
            );
            return false;
        }
        let precached_name = self.index_event(eventindex).unwrap_or("").to_string();
        if self.event_index(&precached_name) == 0 {
            self.log(
                "D_ERROR",
                format!("CL_PlaybackEvent: event {eventindex} was not precached"),
            );
            return false;
        }
        let flags = (flags | FEV_CLIENT) & !(FEV_NOTHOST | FEV_HOSTONLY | FEV_GLOBAL);
        let delay = if delay < 0.0 { 0.0 } else { delay };

        let mut args = EventArgs::default();
        args.flags = 0;
        args.entindex = self.playernum + 1;
        args.angles = match angles {
            Some(a) if !vector_is_null(&a) => a,
            _ => self.viewangles,
        };
        args.origin = match origin {
            Some(o) if !vector_is_null(&o) => o,
            _ => self.predicted_origin,
        };
        args.velocity = self.predicted_velocity;
        args.ducking = i32::from(self.predicted_usehull == 1);
        args.fparam1 = fparam1;
        args.fparam2 = fparam2;
        args.iparam1 = iparam1;
        args.iparam2 = iparam2;
        args.bparam1 = bparam1;
        args.bparam2 = bparam2;
        self.queue_event(flags, eventindex as i32, delay, &args).is_some()
    }
}

/// Свободная форма C: `CL_ResetEvent`.
pub fn reset_event(ei: &mut EventInfo) {
    ClientEvents::reset_event(ei);
}
