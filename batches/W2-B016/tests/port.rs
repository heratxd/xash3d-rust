use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use w2_b016::*;

// ---------- фейки движка ----------

struct FakeReader {
    ubits: VecDeque<i32>,
    bits: VecDeque<bool>,
    words: VecDeque<u16>,
}
impl FakeReader {
    fn new(ubits: &[i32], bits: &[bool], words: &[u16]) -> Self {
        Self {
            ubits: ubits.iter().copied().collect(),
            bits: bits.iter().copied().collect(),
            words: words.iter().copied().collect(),
        }
    }
}
impl BitReader for FakeReader {
    fn read_ubit_long(&mut self, _bits: u32) -> i32 {
        self.ubits.pop_front().expect("scripted ubits exhausted")
    }
    fn read_one_bit(&mut self) -> bool {
        self.bits.pop_front().expect("scripted bits exhausted")
    }
    fn read_word(&mut self) -> u16 {
        self.words.pop_front().expect("scripted words exhausted")
    }
}

/// Дельта-декодер: выдаёт заранее заданные EventArgs по очереди.
struct FakeDecoder {
    presets: VecDeque<EventArgs>,
}
impl FakeDecoder {
    fn new(presets: Vec<EventArgs>) -> Self {
        Self {
            presets: presets.into(),
        }
    }
}
impl DeltaEventDecoder<FakeReader> for FakeDecoder {
    fn read_delta_event(&mut self, _msg: &mut FakeReader, _from: &EventArgs, to: &mut EventArgs) {
        *to = self.presets.pop_front().expect("decoder preset exhausted");
    }
}

fn snap(origin: [f32; 3], angles: [f32; 3], velocity: [f32; 3]) -> EntityStateSnapshot {
    EntityStateSnapshot {
        origin,
        angles,
        velocity,
    }
}

fn args_with_ent(entindex: i32) -> EventArgs {
    EventArgs {
        entindex,
        ..Default::default()
    }
}

fn recorder_hook(sink: Rc<RefCell<Vec<EventArgs>>>) -> Option<EventHook> {
    Some(Box::new(move |a: &EventArgs| sink.borrow_mut().push(*a)))
}

// ---------- константы ----------

#[test]
fn constants_match_c_headers() {
    assert_eq!(MAX_EVENTS, 1024);
    assert_eq!(MAX_EVENT_BITS, 10);
    assert_eq!(MAX_ENTITY_BITS, 12);
    assert_eq!(MAX_EVENT_QUEUE, 64);
    assert_eq!(CS_SIZE, 64);
    assert_eq!(FEV_NOTHOST, 1 << 0);
    assert_eq!(FEV_RELIABLE, 1 << 1);
    assert_eq!(FEV_GLOBAL, 1 << 2);
    assert_eq!(FEV_UPDATE, 1 << 3);
    assert_eq!(FEV_HOSTONLY, 1 << 4);
    assert_eq!(FEV_SERVER, 1 << 5);
    assert_eq!(FEV_CLIENT, 1 << 6);
    assert_eq!((PITCH, YAW, ROLL), (0, 1, 2));
}

#[test]
fn helpers_vector_is_null_and_bound() {
    assert!(vector_is_null(&[0.0, 0.0, 0.0]));
    assert!(!vector_is_null(&[0.0, 1.0, 0.0]));
    assert_eq!(bound(1, 0, MAX_EVENTS as i32), 1);
    assert_eq!(bound(1, 5, MAX_EVENTS as i32), 5);
    assert_eq!(bound(1, 2000, MAX_EVENTS as i32), MAX_EVENTS as i32);
}

#[test]
fn reset_event_zeroes() {
    let mut ei = EventInfo {
        index: 7,
        fire_time: 3.5,
        flags: FEV_RELIABLE,
        args: args_with_ent(9),
        ..Default::default()
    };
    ClientEvents::reset_event(&mut ei);
    assert_eq!(ei, EventInfo::default());
    ei.index = 1;
    reset_event(&mut ei);
    assert_eq!(ei.index, 0);
}

// ---------- precache / индексы ----------

#[test]
fn event_index_search_case_insensitive_and_stops_at_gap() {
    let mut c = ClientEvents::new();
    assert_eq!(c.event_index(""), 0);
    assert_eq!(c.event_index("nope"), 0);
    c.set_precache(1, "ev_one");
    c.set_precache(2, "EV_Two");
    // slot 3 пуст -> поиск дальше не идёт
    c.set_precache(4, "ev_late");
    assert_eq!(c.event_index("ev_one"), 1);
    assert_eq!(c.event_index("ev_two"), 2);
    assert_eq!(c.event_index("ev_late"), 0, "gap at 3 stops the scan (C loop condition)");
}

#[test]
fn index_event_bounds() {
    let mut c = ClientEvents::new();
    c.set_precache(1, "foo");
    assert_eq!(c.index_event(0), Some(""));
    assert_eq!(c.index_event(1), Some("foo"));
    assert_eq!(c.index_event(MAX_EVENTS as u16), None);
    assert_eq!(c.index_event(u16::MAX), None);
}

// ---------- регистрация / set_event_index ----------

#[test]
fn register_event_allocates_replaces_and_rejects_max() {
    let mut c = ClientEvents::new();
    assert!(c.register_event(0, "MyEvent", None));
    assert!(c.set_event_index("myevent", 42));
    assert_eq!(c.user_events[0].as_ref().unwrap().index, 42);
    // повторная регистрация затирает в ноль (index сброшен)
    assert!(c.register_event(0, "Other", None));
    let ev = c.user_events[0].as_ref().unwrap();
    assert_eq!(ev.name, "Other");
    assert_eq!(ev.index, 0);
    // MAX_EVENTS hit
    assert!(!c.register_event(MAX_EVENTS, "x", None));
    assert!(c.logs.iter().any(|l| l.contains("MAX_EVENTS hit")));
}

#[test]
fn register_event_truncates_name_to_cs_size_minus_nul() {
    let mut c = ClientEvents::new();
    let long = "a".repeat(200);
    assert!(c.register_event(0, &long, None));
    assert_eq!(c.user_events[0].as_ref().unwrap().name.len(), CS_SIZE - 1);
}

#[test]
fn set_event_index_blank_ignored_and_none_gap_stops() {
    let mut c = ClientEvents::new();
    assert!(!c.set_event_index("", 5));
    assert!(!c.set_event_index("anything", 5)); // первый слот None -> break
    assert!(c.register_event(0, "first", None));
    // slot 1 остаётся None
    assert!(c.register_event(2, "third", None));
    assert!(c.set_event_index("FIRST", 7));
    assert_eq!(c.user_events[0].as_ref().unwrap().index, 7);
    assert!(!c.set_event_index("third", 9), "поиск останавливается на None (continue в C нет)");
    assert_eq!(c.user_events[2].as_ref().unwrap().index, 0);
}

// ---------- очередь ----------

#[test]
fn queue_event_empty_slot_delay_and_fire_time() {
    let mut c = ClientEvents::new();
    c.time = 10.0;
    let a = args_with_ent(3);
    assert_eq!(c.queue_event(0, 5, 0.0, &a), Some(0));
    assert_eq!(c.queue.ei[0].fire_time, 0.0);
    assert_eq!(c.queue_event(0, 6, 1.5, &a), Some(1));
    assert_eq!(c.queue.ei[1].fire_time, 11.5);
    assert_eq!(c.queue.ei[1].index, 6);
    assert_eq!(c.queue.ei[1].args.entindex, 3);
}

#[test]
fn queue_event_unreliable_dropped_reliable_evicts_unreliable() {
    let mut c = ClientEvents::new();
    let a = EventArgs::default();
    // слот 0 reliable, слоты 1.. unreliable до заполнения
    c.queue_event(FEV_RELIABLE, 1, 0.0, &a);
    for i in 2..=MAX_EVENT_QUEUE as i32 {
        c.queue_event(0, i, 0.0, &a);
    }
    assert!(c.find_empty_event().is_none());
    // unreliable при полной очереди — молча мимо
    assert_eq!(c.queue_event(0, 99, 0.0, &a), None);
    assert!(c.queue.ei.iter().all(|e| e.index != 99));
    // reliable вытесняет первый unreliable (слот 1), reliable-слот 0 не тронут
    assert_eq!(c.queue_event(FEV_RELIABLE | FEV_SERVER, 100, 0.0, &a), Some(1));
    assert_eq!(c.queue.ei[0].index, 1);
    assert_eq!(c.queue.ei[1].index, 100);
    assert_eq!(c.queue.ei[1].flags, FEV_RELIABLE | FEV_SERVER);
}

#[test]
fn find_unreliable_returns_empty_slot_quirk() {
    let mut c = ClientEvents::new();
    let a = EventArgs::default();
    c.queue_event(FEV_RELIABLE, 1, 0.0, &a); // слот 0 reliable
    // слот 1 пуст: C возвращает именно его (не "занятый unreliable")
    assert_eq!(c.find_unreliable_event(), Some(1));
    assert_eq!(c.find_empty_event(), Some(1));
}

#[test]
fn find_unreliable_none_when_all_reliable_occupied() {
    let mut c = ClientEvents::new();
    let a = EventArgs::default();
    for i in 1..=MAX_EVENT_QUEUE as i32 {
        c.queue_event(FEV_RELIABLE, i, 0.0, &a);
    }
    assert_eq!(c.find_unreliable_event(), None);
}

// ---------- fire ----------

fn system_with_recorder() -> (ClientEvents, Rc<RefCell<Vec<EventArgs>>>) {
    let sink = Rc::new(RefCell::new(Vec::new()));
    let mut c = ClientEvents::new();
    c.set_precache(1, "boom");
    assert!(c.register_event(0, "boom", recorder_hook(sink.clone())));
    assert!(c.set_event_index("boom", 1));
    (c, sink)
}

#[test]
fn fire_event_zero_index_and_success() {
    let (mut c, sink) = system_with_recorder();
    let mut ei = EventInfo {
        args: args_with_ent(4),
        ..Default::default()
    };
    assert!(!c.fire_event(&ei), "index 0 -> false без поиска");
    ei.index = 1;
    assert!(c.fire_event(&ei));
    assert_eq!(sink.borrow().len(), 1);
    assert_eq!(sink.borrow()[0].entindex, 4);
}

#[test]
fn fire_event_not_precached_when_registry_empty() {
    let mut c = ClientEvents::new();
    c.set_precache(3, "ghost");
    let ei = EventInfo {
        index: 3,
        ..Default::default()
    };
    assert!(!c.fire_event(&ei));
    assert!(c.logs.iter().any(|l| l.contains("ghost not precached")));
}

#[test]
fn fire_event_not_hooked() {
    let mut c = ClientEvents::new();
    c.set_precache(1, "boom");
    assert!(c.register_event(0, "boom", None));
    assert!(c.set_event_index("boom", 1));
    let ei = EventInfo {
        index: 1,
        ..Default::default()
    };
    assert!(!c.fire_event(&ei));
    assert!(c.logs.iter().any(|l| l.contains("boom not hooked")));
}

#[test]
fn fire_event_unknown_index_no_match_returns_false_without_hook() {
    let (mut c, sink) = system_with_recorder();
    let ei = EventInfo {
        index: 555,
        ..Default::default()
    };
    // регистр: слот0 есть (index1), дальше None -> "not precached", false
    assert!(!c.fire_event(&ei));
    assert!(sink.borrow().is_empty());
}

#[test]
fn fire_event_trace_log_format() {
    let (mut c, _sink) = system_with_recorder();
    c.trace_events = true;
    let mut ei = EventInfo::default();
    ei.index = 1;
    ei.args.origin = [1.0, 2.0, 3.0];
    ei.args.fparam1 = 0.5;
    ei.args.iparam2 = -2;
    ei.args.bparam1 = 1;
    assert!(c.fire_event(&ei));
    let trace = c.logs.last().unwrap();
    assert!(trace.contains("EVENT  boom AT 1.00 2.00 3.00"), "{trace}");
    assert!(trace.contains("TRUE") && trace.contains("FALSE"), "{trace}");
}

#[test]
fn fire_events_skips_delayed_and_resets_fired() {
    let (mut c, sink) = system_with_recorder();
    c.time = 10.0;
    let a = EventArgs::default();
    c.queue_event(0, 1, 0.0, &a); // немедленно
    c.queue_event(0, 1, 5.0, &a); // fire_time 15 > time 10
    c.fire_events();
    assert_eq!(sink.borrow().len(), 1, "только немедленное");
    assert_eq!(c.queue.ei[0].index, 0, "сработанное сброшено");
    assert_ne!(c.queue.ei[1].index, 0, "отложенное осталось");
    c.time = 15.0;
    c.fire_events();
    assert_eq!(sink.borrow().len(), 2, "при fire_time == time срабатывает (не >)");
    assert_eq!(c.queue.ei[1].index, 0);
}

// ---------- parse reliable ----------

#[test]
fn parse_reliable_delay_and_entity_fill_only_nulls() {
    let mut c = ClientEvents::new();
    c.time = 2.0;
    c.entities = vec![
        None,
        None,
        None,
        Some(snap([9.0, 9.0, 9.0], [1.0, 2.0, 3.0], [4.0, 5.0, 6.0])),
    ];
    let mut preset = args_with_ent(3);
    preset.origin = [7.0, 0.0, 0.0]; // не null целиком -> не трогаем
    let mut reader = FakeReader::new(&[77], &[true], &[150]);
    let mut dec = FakeDecoder::new(vec![preset]);
    c.parse_reliable_event(&mut reader, &mut dec);
    let ei = &c.queue.ei[0];
    assert_eq!(ei.index, 77);
    assert_eq!(ei.flags, FEV_RELIABLE | FEV_SERVER);
    assert_eq!(ei.fire_time, 2.0 + 1.5);
    assert_eq!(ei.args.origin, [7.0, 0.0, 0.0]);
    assert_eq!(ei.args.angles, [1.0, 2.0, 3.0], "null angles из энтити");
    assert_eq!(ei.args.velocity, [4.0, 5.0, 6.0]);
}

#[test]
fn parse_reliable_no_delay_bit_no_entity() {
    let mut c = ClientEvents::new();
    let mut reader = FakeReader::new(&[3], &[false], &[]);
    let mut dec = FakeDecoder::new(vec![args_with_ent(12345)]);
    c.parse_reliable_event(&mut reader, &mut dec);
    assert_eq!(c.queue.ei[0].index, 3);
    assert_eq!(c.queue.ei[0].fire_time, 0.0);
    assert_eq!(c.queue.ei[0].args.origin, [0.0; 3]);
}

// ---------- parse event ----------

#[test]
fn parse_event_no_packet_nonclient_no_state() {
    let mut c = ClientEvents::new();
    // num=1, idx=7, без packet_ent (bit false), delay bit true, word 50
    let mut reader = FakeReader::new(&[1, 7], &[false, true], &[50]);
    let mut dec = FakeDecoder::new(vec![]);
    c.time = 100.0;
    c.parse_event(&mut reader, &mut dec);
    assert_eq!(c.queue.ei[0].index, 7);
    assert_eq!(c.queue.ei[0].fire_time, 100.5);
    assert_eq!(c.queue.ei[0].flags, 0);
}

#[test]
fn parse_event_nonclient_state_fills_nulls_with_modulo_slot() {
    let mut c = ClientEvents::new();
    c.first_entity = 10;
    c.num_client_entities = 4;
    c.maxclients = 0; // entindex 0 не клиент
    c.packet_entities = vec![
        snap([0.0; 3], [0.0; 3], [0.0; 3]),
        snap([0.0; 3], [0.0; 3], [0.0; 3]),
        snap([0.0; 3], [0.0; 3], [0.0; 3]),
        snap([8.0, 8.0, 8.0], [0.5, 0.25, 0.0], [2.0, 2.0, 2.0]),
    ]; // slot = (10+1)%4 = 3
    let mut reader = FakeReader::new(&[1, 9, 1], &[true, true, false], &[]);
    let mut dec = FakeDecoder::new(vec![args_with_ent(0)]);
    c.parse_event(&mut reader, &mut dec);
    let a = &c.queue.ei[0].args;
    assert_eq!(a.origin, [8.0, 8.0, 8.0]);
    assert_eq!(a.angles, [0.5, 0.25, 0.0]);
    assert_eq!(a.velocity, [2.0, 2.0, 2.0]);
}

#[test]
fn parse_event_local_player_predicted_uses_viewangles_and_frame() {
    let mut c = ClientEvents::new();
    c.maxclients = 4;
    c.playernum = 1; // локальный entindex = 2
    c.viewangles = [10.0, 20.0, 30.0];
    c.frame_client_origin = [100.0, 0.0, 0.0];
    c.frame_client_velocity = [0.0, 50.0, 0.0];
    c.is_predicted = true;
    c.first_entity = 0;
    c.num_client_entities = 8;
    c.packet_entities = vec![snap([1.0; 3], [9.0, 9.0, 9.0], [1.0; 3])];
    let mut preset = args_with_ent(2);
    preset.origin = [5.0, 5.0, 5.0]; // всё равно перезапишется frame
    let mut reader = FakeReader::new(&[1, 4, 0], &[true, true, false], &[]);
    let mut dec = FakeDecoder::new(vec![preset]);
    c.parse_event(&mut reader, &mut dec);
    let a = &c.queue.ei[0].args;
    assert_eq!(a.angles, [10.0, 20.0, 30.0], "predicted -> viewangles");
    assert_eq!(a.origin, [100.0, 0.0, 0.0]);
    assert_eq!(a.velocity, [0.0, 50.0, 0.0]);
}

#[test]
fn parse_event_local_player_not_predicted_restores_viewangles_from_state() {
    let mut c = ClientEvents::new();
    c.maxclients = 4;
    c.playernum = 1;
    c.viewangles = [10.0, 20.0, 30.0];
    c.frame_client_origin = [100.0, 0.0, 0.0];
    c.frame_client_velocity = [0.0, 50.0, 0.0];
    c.is_predicted = false;
    c.first_entity = 0;
    c.num_client_entities = 8;
    c.packet_entities = vec![snap([1.0; 3], [2.0, 3.0, 4.0], [1.0; 3])];
    let mut reader = FakeReader::new(&[1, 4, 0], &[true, true, false], &[]);
    let mut dec = FakeDecoder::new(vec![args_with_ent(2)]);
    c.parse_event(&mut reader, &mut dec);
    let a = &c.queue.ei[0].args;
    assert_eq!(a.angles, [-6.0, 3.0, 0.0], "-pitch*3, yaw, 0");
    assert_eq!(a.origin, [100.0, 0.0, 0.0]);
}

#[test]
fn parse_event_other_client_state_restores_angles_fills_origin_velocity() {
    let mut c = ClientEvents::new();
    c.maxclients = 4;
    c.playernum = 0; // локальный entindex 1, событие от 3
    c.first_entity = 0;
    c.num_client_entities = 8;
    c.packet_entities = vec![snap([8.0; 3], [2.0, 3.0, 4.0], [6.0; 3])];
    let mut preset = args_with_ent(3);
    preset.origin = [7.0, 7.0, 7.0]; // не null -> сохраняется
    let mut reader = FakeReader::new(&[1, 4, 0], &[true, true, false], &[]);
    let mut dec = FakeDecoder::new(vec![preset]);
    c.parse_event(&mut reader, &mut dec);
    let a = &c.queue.ei[0].args;
    assert_eq!(a.angles, [-6.0, 3.0, 0.0]);
    assert_eq!(a.origin, [7.0, 7.0, 7.0]);
    assert_eq!(a.velocity, [6.0; 3], "null velocity из state");
}

#[test]
fn parse_event_other_client_without_state_no_entity_fallback_quirk() {
    // C: ветка "клиент, не локальный" без state НЕ доходит до else-if энтити.
    // Достижимо: packet_ent есть, delta выставил entindex=3, но packet_entities
    // пуст -> state=None. Фолбэк на entities[3] не должен сработать.
    let mut c = ClientEvents::new();
    c.maxclients = 4;
    c.playernum = 0;
    c.num_client_entities = 8;
    c.entities = vec![None, None, None, Some(snap([9.0; 3], [9.0; 3], [9.0; 3]))];
    let mut reader = FakeReader::new(&[1, 4, 0], &[true, true, false], &[]);
    let mut dec = FakeDecoder::new(vec![args_with_ent(3)]);
    c.parse_event(&mut reader, &mut dec);
    assert_eq!(c.queue.ei[0].args.entindex, 3);
    assert_eq!(c.queue.ei[0].args.origin, [0.0; 3], "entity fallback пропущен (quirk C)");
    assert_eq!(c.queue.ei[0].index, 4);
}

#[test]
fn identity_delta_decoder_copies_from_without_panic_or_reads() {
    // бывший TodoDeltaDecoder (алиас сохранён): нейтральная копия, без todo!/panic
    let mut reader = FakeReader::new(&[1, 2], &[true], &[7]);
    let mut dec = TodoDeltaDecoder;
    let from = args_with_ent(9);
    let mut to = EventArgs {
        entindex: -1,
        fparam1: 42.0,
        ..Default::default()
    };
    dec.read_delta_event(&mut reader, &from, &mut to);
    assert_eq!(to, from, "identity: *to = *from");
    assert_eq!(reader.ubits.len(), 2, "поток не потреблён");
    assert_eq!(reader.bits.len(), 1);
    assert_eq!(reader.words.len(), 1);
    let mut dec2 = IdentityDeltaDecoder;
    let mut to2 = EventArgs::default();
    dec2.read_delta_event(&mut reader, &from, &mut to2);
    assert_eq!(to2, from);
}

// ---------- адаптер над w1_b042 (реальный MSG_ReadDeltaEvent) ----------

fn buf_put_i32(buf: &mut [u8], off: usize, v: i32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
fn buf_put_f32(buf: &mut [u8], off: usize, v: f32) {
    buf[off..off + 4].copy_from_slice(&v.to_bits().to_le_bytes());
}

/// LE-байты event_args_t в раскладке w1_b042 (поля 1-в-1 с локальным EventArgs).
fn w1_event_bytes(a: &EventArgs) -> Vec<u8> {
    use std::mem::offset_of;
    type W1 = w1_b042::EventArgs;
    let mut b = vec![0u8; w1_b042::EVENT_ARGS_SIZE];
    buf_put_i32(&mut b, offset_of!(W1, flags), a.flags);
    buf_put_i32(&mut b, offset_of!(W1, entindex), a.entindex);
    for i in 0..3 {
        buf_put_f32(&mut b, offset_of!(W1, origin) + i * 4, a.origin[i]);
        buf_put_f32(&mut b, offset_of!(W1, angles) + i * 4, a.angles[i]);
        buf_put_f32(&mut b, offset_of!(W1, velocity) + i * 4, a.velocity[i]);
    }
    buf_put_i32(&mut b, offset_of!(W1, ducking), a.ducking);
    buf_put_f32(&mut b, offset_of!(W1, fparam1), a.fparam1);
    buf_put_f32(&mut b, offset_of!(W1, fparam2), a.fparam2);
    buf_put_i32(&mut b, offset_of!(W1, iparam1), a.iparam1);
    buf_put_i32(&mut b, offset_of!(W1, iparam2), a.iparam2);
    buf_put_i32(&mut b, offset_of!(W1, bparam1), a.bparam1);
    buf_put_i32(&mut b, offset_of!(W1, bparam2), a.bparam2);
    b
}

const EVENT_SCRIPT: &[u8] = b"event_t none {\
    DEFINE_DELTA( flags, DT_INTEGER, 16, 1.0 ),\
    DEFINE_DELTA( origin[0], DT_FLOAT | DT_SIGNED, 16, 8.0 ) }";

#[test]
fn net_encode_decoder_real_delta_via_parse_reliable() {
    // пишущая сторона: отдельный DeltaState с тем же скриптом (как w1_b042-тест)
    let mut wst = w1_b042::DeltaState::new();
    wst.Delta_Init(EVENT_SCRIPT, false).unwrap();
    let from_w = EventArgs::default(); // в parse_reliable_event from = nullargs
    let mut to_w = EventArgs::default();
    to_w.flags = 5;
    to_w.origin[0] = 2.5;
    to_w.velocity[0] = 3.0;

    let mut data = vec![0u8; 256];
    {
        let mut bf = w1_b042::Sizebuf::new(&mut data, None);
        bf.BF_WriteUBitLong(77, MAX_EVENT_BITS as i32);
        bf.BF_WriteOneBit(1); // delay-bit
        bf.BF_WriteWord(150); // -> 1.5 c
        wst.MSG_WriteDeltaEvent(&mut bf, &w1_event_bytes(&from_w), &w1_event_bytes(&to_w));
    }

    // читающая сторона: адаптер поверх Sizebuf (BitReader) + parse_reliable_event
    let mut dec = NetEncodeDeltaDecoder::new(EVENT_SCRIPT).unwrap();
    assert!(dec.event_table_ready());
    let mut bf = w1_b042::Sizebuf::new(&mut data, None);
    let mut c = ClientEvents::new();
    c.time = 2.0;
    c.parse_reliable_event(&mut bf, &mut dec);
    let ei = &c.queue.ei[0];
    assert_eq!(ei.index, 77);
    assert_eq!(ei.flags, FEV_RELIABLE | FEV_SERVER);
    assert_eq!(ei.fire_time, 3.5, "delay через Sizebuf-BitReader (word=150)");
    assert_eq!(ei.args.flags, 5);
    assert_eq!(ei.args.origin[0], 2.5);
    assert_eq!(ei.args.velocity, [3.0, 0.0, 0.0], "авто-поле velocity[0] из Delta_InitFields");
}

#[test]
fn net_encode_decoder_uninitialized_state_identity_no_panic() {
    // guard адаптера: таблица не поднята -> identity, поток не тронут, без паники w1_b042
    let mut dec = NetEncodeDeltaDecoder::from_state(w1_b042::DeltaState::new());
    assert!(!dec.event_table_ready());
    let mut data = vec![0xFFu8; 16];
    let mut bf = w1_b042::Sizebuf::new(&mut data, None);
    let mut from = args_with_ent(9);
    from.origin = [1.0, 2.0, 3.0];
    let mut to = EventArgs::default();
    dec.read_delta_event(&mut bf, &from, &mut to);
    assert_eq!(to, from);
    assert_eq!(bf.i_cur_bit, 0, "ни один бит не прочитан");
}

#[test]
fn net_encode_decoder_empty_script_velocity_ready() {
    // пустой скрипт: подняты только авто-поля velocity[0..2] (Delta_InitFields)
    let mut dec = NetEncodeDeltaDecoder::new(b"").unwrap();
    assert!(dec.event_table_ready());
    let mut from = EventArgs::default();
    from.velocity = [3.0, 0.0, 0.0];
    from.flags = 7; // не в таблице -> копируется из from как есть
    let mut data = vec![0u8; 64];
    {
        let mut bf = w1_b042::Sizebuf::new(&mut data, None);
        dec.state_mut()
            .MSG_WriteDeltaEvent(&mut bf, &w1_event_bytes(&from), &w1_event_bytes(&from));
    }
    let mut bf = w1_b042::Sizebuf::new(&mut data, None);
    let mut to = EventArgs::default();
    dec.read_delta_event(&mut bf, &from, &mut to);
    assert_eq!(to.velocity, [3.0, 0.0, 0.0], "unchanged velocity[0] из from");
    assert_eq!(to.flags, 7);
}

#[test]
fn parse_event_multiple_events_and_zero_count() {
    let mut c = ClientEvents::new();
    let mut reader = FakeReader::new(&[2, 11, 12], &[false, false, false, false], &[]);
    let mut dec = FakeDecoder::new(vec![]);
    c.parse_event(&mut reader, &mut dec);
    assert_eq!(c.queue.ei[0].index, 11);
    assert_eq!(c.queue.ei[1].index, 12);
    let mut reader0 = FakeReader::new(&[0], &[], &[]);
    c.parse_event(&mut reader0, &mut dec);
    assert_eq!(c.find_empty_event(), Some(2));
}

// ---------- playback ----------

fn playback_ready() -> ClientEvents {
    let mut c = ClientEvents::new();
    c.set_precache(1, "shoot");
    c.playernum = 2;
    c.viewangles = [1.0, 2.0, 3.0];
    c.predicted_origin = [10.0, 0.0, 0.0];
    c.predicted_velocity = [0.0, 5.0, 0.0];
    c.predicted_usehull = 1;
    c.time = 20.0;
    c
}

#[test]
fn playback_success_defaults_and_flag_fixup() {
    let mut c = playback_ready();
    let ok = c.playback_event(
        FEV_NOTHOST | FEV_GLOBAL | FEV_HOSTONLY,
        1,
        -3.0,
        None,
        Some([0.0, 0.0, 0.0]), // null-вектор -> viewangles
        1.5,
        2.5,
        3,
        4,
        1,
        0,
    );
    assert!(ok);
    let ei = &c.queue.ei[0];
    assert_eq!(ei.index, 1);
    assert_eq!(ei.flags, FEV_CLIENT, "CLIENT добавлен, NOTHOST/GLOBAL/HOSTONLY сняты");
    assert_eq!(ei.fire_time, 0.0, "отрицательная задержка -> 0");
    assert_eq!(ei.args.entindex, 3, "playernum+1");
    assert_eq!(ei.args.angles, [1.0, 2.0, 3.0]);
    assert_eq!(ei.args.origin, [10.0, 0.0, 0.0], "predicted origin");
    assert_eq!(ei.args.velocity, [0.0, 5.0, 0.0]);
    assert_eq!(ei.args.ducking, 1, "usehull==1");
    assert_eq!((ei.args.fparam1, ei.args.fparam2), (1.5, 2.5));
    assert_eq!((ei.args.iparam1, ei.args.iparam2), (3, 4));
    assert_eq!((ei.args.bparam1, ei.args.bparam2), (1, 0));
    assert_eq!(ei.args.flags, 0);
}

#[test]
fn playback_explicit_origin_angles_and_delay() {
    let mut c = playback_ready();
    c.predicted_usehull = 0;
    assert!(c.playback_event(0, 1, 0.25, Some([7.0; 3]), Some([8.0; 3]), 0.0, 0.0, 0, 0, 0, 0));
    let ei = &c.queue.ei[0];
    assert_eq!(ei.args.origin, [7.0; 3]);
    assert_eq!(ei.args.angles, [8.0; 3]);
    assert_eq!(ei.fire_time, 20.25);
    assert_eq!(ei.args.ducking, 0);
}

#[test]
fn playback_rejections() {
    let mut c = playback_ready();
    // index 0
    assert!(!c.playback_event(0, 0, 0.0, None, None, 0.0, 0.0, 0, 0, 0, 0));
    // index == MAX_EVENTS: в C это OOB precache[MAX_EVENTS], здесь reject
    assert!(!c.playback_event(0, MAX_EVENTS as u16, 0.0, None, None, 0.0, 0.0, 0, 0, 0, 0));
    // FEV_SERVER
    assert!(!c.playback_event(FEV_SERVER, 1, 0.0, None, None, 0.0, 0.0, 0, 0, 0, 0));
    assert!(c.logs.iter().any(|l| l.contains("FEV_SERVER")));
    // не precached: precache[2] пуст, event_index("")==0
    assert!(!c.playback_event(0, 2, 0.0, None, None, 0.0, 0.0, 0, 0, 0, 0));
    assert_eq!(c.find_empty_event(), Some(0), "ничего не встало в очередь");
}
