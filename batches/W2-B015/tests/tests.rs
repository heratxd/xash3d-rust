use std::io::Cursor;
use std::sync::{Arc, Mutex};

use w2_b015::*;

// ---- движковые хуки для тестов (переопределяют нужные методы; дефолты трейта — no-op) ----

#[derive(Default, Clone)]
struct TestHooks {
    userdata: Arc<Mutex<Vec<Vec<u8>>>>,
    applied_usercmds: Arc<Mutex<Vec<ParsedUserCmd>>>,
    completed: Arc<Mutex<u32>>,
    texts: Arc<Mutex<Vec<String>>>,
}

impl DemoEngineHooks for TestHooks {
    fn reset_game(&self) {}
    fn execute_text(&self, text: &str) {
        self.texts.lock().unwrap().push(text.to_string());
    }
    fn on_demo_read_buffer(&self, data: &[u8]) {
        self.userdata.lock().unwrap().push(data.to_vec());
    }
    fn apply_usercmd(&self, cmd: &ParsedUserCmd) {
        self.applied_usercmds.lock().unwrap().push(cmd.clone());
    }
    fn stop_all_sounds(&self) {}
    fn stop_background_track(&self) {}
    fn demo_completed(&self) {
        *self.completed.lock().unwrap() += 1;
    }
    fn stop_playback_engine(&self) {}
    fn set_v_dark(&self, _v: f32) {}
    fn draw_recording_string(&self, _t: &str) {}
}

// ---- ручные строители байт (независимы от to_bytes) ----

fn push_str64(buf: &mut Vec<u8>, s: &str) {
    let mut field = [0u8; 64];
    field[..s.len()].copy_from_slice(s.as_bytes());
    buf.extend_from_slice(&field);
}

fn hand_header(mapname: &str, gamedir: &str, net: i32, dem: i32, dir_off: i32) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&IDEMOHEADER.to_le_bytes());
    b.extend_from_slice(&dem.to_le_bytes());
    b.extend_from_slice(&net.to_le_bytes());
    push_str64(&mut b, mapname);
    push_str64(&mut b, gamedir);
    b.extend_from_slice(&dir_off.to_le_bytes());
    assert_eq!(b.len(), DEMO_HEADER_SIZE);
    b
}

fn hand_entry(ty: i32, time: f32, frames: i32, off: i32, len: i32) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&ty.to_le_bytes());
    b.extend_from_slice(&time.to_le_bytes());
    b.extend_from_slice(&frames.to_le_bytes());
    b.extend_from_slice(&off.to_le_bytes());
    b.extend_from_slice(&len.to_le_bytes());
    assert_eq!(b.len(), DEMO_ENTRY_SIZE);
    b
}

fn hand_seven_i32(vals: [i32; 7]) -> Vec<u8> {
    let mut b = Vec::new();
    for v in vals {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b
}

fn cmd_bytes(cmd: u8, dt: f32) -> Vec<u8> {
    let mut b = vec![cmd];
    b.extend_from_slice(&dt.to_le_bytes());
    b
}

// ---- header parse/build ----

#[test]
fn header_roundtrip_and_offsets() {
    let mut h = DemoHeader::new("crossfire", "valve", PROTOCOL_VERSION);
    h.directory_offset = 154;
    let bytes = h.to_bytes();
    assert_eq!(bytes.len(), 144);
    assert_eq!(&bytes[0..4], b"IDEM"); // IDEMOHEADER в LE
    assert_eq!(i32::from_le_bytes(bytes[4..8].try_into().unwrap()), DEMO_PROTOCOL);
    assert_eq!(i32::from_le_bytes(bytes[8..12].try_into().unwrap()), 48);
    assert_eq!(&bytes[12..21], b"crossfire");
    assert_eq!(bytes[21], 0);
    assert_eq!(&bytes[76..81], b"valve");
    assert_eq!(i32::from_le_bytes(bytes[140..144].try_into().unwrap()), 154);

    // разбор ручного буфера
    let raw = hand_header("de_dust2", "cstrike", 48, 1, 999);
    let parsed = DemoHeader::from_bytes(&raw).unwrap();
    assert_eq!(parsed, {
        let mut e = DemoHeader::new("de_dust2", "cstrike", 48);
        e.directory_offset = 999;
        e
    });
    assert_eq!(parsed.mapname_str(), "de_dust2");
    assert_eq!(parsed.gamedir_str(), "cstrike");

    // roundtrip через поток
    let mut cur = Cursor::new(Vec::new());
    h.write_to(&mut cur).unwrap();
    cur.set_position(0);
    assert_eq!(DemoHeader::read_from(&mut cur).unwrap(), h);

    // усечение длинного имени: 63 символа + NUL
    let long = "a".repeat(100);
    let h2 = DemoHeader::new(&long, "", 48);
    assert_eq!(h2.mapname[63], 0);
    assert_eq!(h2.mapname_str().len(), 63);
}

#[test]
fn header_validation_errors() {
    let mut bad_id = hand_header("m", "g", 48, 1, 0);
    bad_id[0] = b'X';
    let h = DemoHeader::from_bytes(&bad_id).unwrap();
    assert!(matches!(h.validate(48), Err(DemoError::NotDemo(_))));

    let bad_net = DemoHeader::from_bytes(&hand_header("m", "g", 47, 1, 0)).unwrap();
    assert!(matches!(
        bad_net.validate(48),
        Err(DemoError::InvalidProtocol { net_protocol: 47, .. })
    ));
    let bad_dem = DemoHeader::from_bytes(&hand_header("m", "g", 48, 2, 0)).unwrap();
    assert!(matches!(
        bad_dem.validate(48),
        Err(DemoError::InvalidProtocol { dem_protocol: 2, .. })
    ));

    assert!(matches!(
        DemoHeader::from_bytes(&[0u8; 10]),
        Err(DemoError::Truncated(_))
    ));
}

#[test]
fn entry_and_directory_roundtrip() {
    let raw = hand_entry(DEMO_NORMAL, 2.5, 7, 160, 123);
    let e = DemoEntry::from_bytes(&raw).unwrap();
    assert_eq!(
        e,
        DemoEntry {
            entrytype: 1,
            playback_time: 2.5,
            playback_frames: 7,
            offset: 160,
            length: 123
        }
    );
    assert_eq!(e.to_bytes(), raw.as_slice());

    // каталог: ручной буфер -> разбор -> запись байт-в-байт
    let mut dir_raw = Vec::new();
    dir_raw.extend_from_slice(&2i32.to_le_bytes());
    dir_raw.extend_from_slice(&hand_entry(0, 0.0, 0, 144, 10));
    dir_raw.extend_from_slice(&hand_entry(1, 2.5, 7, 154, 20));
    let mut cur = Cursor::new(dir_raw.clone());
    let dir = DemoDirectory::read_from(&mut cur).unwrap();
    assert_eq!(dir.numentries(), 2);
    assert_eq!(dir.entries[1].playback_time, 2.5);
    let mut out = Vec::new();
    dir.write_to(&mut out).unwrap();
    assert_eq!(out, dir_raw);

    // границы numentries: 0 и 1025 — corrupted
    for n in [0i32, -1, 1025] {
        let mut c = Cursor::new(n.to_le_bytes().to_vec());
        assert!(matches!(
            DemoDirectory::read_from(&mut c),
            Err(DemoError::InvalidDirectoryCount(m)) if m == n
        ));
    }
}

#[test]
fn parse_demo_file_handmade_and_get_comment() {
    let dir_off = (DEMO_HEADER_SIZE + 10) as i32;
    let mut file = hand_header("crossfire", "valve", 48, 1, dir_off);
    file.extend_from_slice(&[0xEE; 10]); // тело startup-секции (10 байт)
    file.extend_from_slice(&2i32.to_le_bytes());
    file.extend_from_slice(&hand_entry(DEMO_STARTUP, 0.0, 0, 144, 10));
    file.extend_from_slice(&hand_entry(DEMO_NORMAL, 2.5, 7, 154, 44));

    let mut cur = Cursor::new(file.clone());
    let parsed = parse_demo_file(&mut cur, 48).unwrap();
    assert_eq!(parsed.header.mapname_str(), "crossfire");
    assert_eq!(parsed.header.directory_offset, dir_off);
    assert_eq!(parsed.directory.entries.len(), 2);
    assert_eq!(parsed.directory.entries[0].offset, 144);
    assert_eq!(parsed.directory.entries[1].playback_frames, 7);

    let mut cur = Cursor::new(file);
    let comment = get_comment(&mut cur, 48).unwrap();
    assert_eq!(comment.mapname, "crossfire");
    assert_eq!(comment.title, "<No Title>");
    assert_eq!(comment.playtime, 2.5);
    assert_eq!(comment.time_text, "2.5 sec");

    // битый id -> "<corrupted>", протокол -> "<invalid protocol>"
    let mut bad = hand_header("m", "g", 48, 1, 144);
    bad[0] = 0;
    let err = parse_demo_file(&mut Cursor::new(bad), 48).unwrap_err();
    assert_eq!(comment_placeholder(&err), "<corrupted>");
    let badp = hand_header("m", "g", 47, 1, 144);
    let err = parse_demo_file(&mut Cursor::new(badp), 48).unwrap_err();
    assert_eq!(comment_placeholder(&err), "<invalid protocol>");
}

// ---- cmd header / sequence framing ----

#[test]
fn cmd_header_and_sequence_bytes() {
    let mut buf = Vec::new();
    write_demo_cmd_header(&mut buf, DEM_READ, 12.5, 10.0).unwrap();
    assert_eq!(buf, cmd_bytes(DEM_READ, 2.5));
    let h = read_demo_cmd_header(&mut &buf[..]).unwrap();
    assert_eq!(h, DemoCmdHeader { cmd: 2, dt: 2.5 });
    assert_eq!(demo_cmd_name(0), Some("dem_unknown"));
    assert_eq!(demo_cmd_name(6), Some("dem_stop"));
    assert_eq!(demo_cmd_name(7), None);

    // ASSERT(1..=6): 0 и 7 отклоняются и в записи, и в чтении
    let mut sink = Vec::new();
    assert!(matches!(
        write_demo_cmd_header(&mut sink, 0, 0.0, 0.0),
        Err(DemoError::InvalidCmd(0))
    ));
    assert!(matches!(
        read_demo_cmd_header(&mut &cmd_bytes(7, 0.0)[..]),
        Err(DemoError::InvalidCmd(7))
    ));

    // sequence: порядок полей как в CL_WriteDemoSequence
    let seq = NetchanSequences {
        incoming_sequence: 1,
        incoming_acknowledged: 2,
        incoming_reliable_acknowledged: 3,
        incoming_reliable_sequence: 4,
        outgoing_sequence: 5,
        reliable_sequence: 6,
        last_reliable_sequence: 7,
    };
    let mut buf = Vec::new();
    write_demo_sequence(&mut buf, &seq).unwrap();
    assert_eq!(buf, hand_seven_i32([1, 2, 3, 4, 5, 6, 7]));
    assert_eq!(buf.len(), SEQUENCE_SIZE);
    let back = read_demo_sequence(&mut &buf[..], false).unwrap();
    assert_eq!(back, seq);
    assert_eq!(back.outgoing_sequence, 5);
}

// ---- запись: сообщение / userdata / usercmd ----

#[test]
fn write_message_userdata_usercmd_framing() {
    let clock = ManualClock { record: 10.0, playback: 0.0 };
    let mut state = DemoState { starttime: 4.0, ..Default::default() };
    let seq = NetchanSequences { outgoing_sequence: 9, ..Default::default() };

    // msg с префиксом пакета: start=2 пропускает первые 2 байта
    let mut buf: Vec<u8> = Vec::new();
    let written = write_demo_message(
        &mut buf, &mut state, &clock, &seq, false, 2, &[0xFF, 0xFF, 1, 2, 3], true,
    )
    .unwrap();
    assert!(written);
    assert_eq!(state.framecount, 1);
    let mut expect = cmd_bytes(DEM_READ, 6.0);
    expect.extend_from_slice(&hand_seven_i32([0, 0, 0, 0, 9, 0, 0]));
    expect.extend_from_slice(&3i32.to_le_bytes());
    expect.extend_from_slice(&[1, 2, 3]);
    assert_eq!(buf, expect);

    // неактивное состояние -> dem_norewind; startup не растит framecount
    let mut buf2: Vec<u8> = Vec::new();
    write_demo_message(&mut buf2, &mut state, &clock, &seq, true, 0, &[7], false).unwrap();
    assert_eq!(buf2[0], DEM_NOREWIND);
    assert_eq!(state.framecount, 1);
    // пустое сообщение не пишется
    assert!(!write_demo_message(&mut buf2, &mut state, &clock, &seq, false, 0, &[], true).unwrap());

    // userdata framing
    let mut buf3: Vec<u8> = Vec::new();
    assert!(write_demo_user_message(&mut buf3, &state, &clock, b"xyz").unwrap());
    let mut expect = cmd_bytes(DEM_USERDATA, 6.0);
    expect.extend_from_slice(&3i32.to_le_bytes());
    expect.extend_from_slice(b"xyz");
    assert_eq!(buf3, expect);
    assert!(!write_demo_user_message(&mut buf3, &state, &clock, &[]).unwrap());

    // usercmd framing: hdr + i32 seq + i32 cmdnumber + u16 len + data
    let hooks = TestHooks::default();
    let mut buf4: Vec<u8> = Vec::new();
    write_demo_usercmd(&mut buf4, &state, &clock, 42, 17, &[9, 8, 7]).unwrap();
    let mut expect = cmd_bytes(DEM_USERCMD, 6.0);
    expect.extend_from_slice(&42i32.to_le_bytes());
    expect.extend_from_slice(&17i32.to_le_bytes());
    expect.extend_from_slice(&3u16.to_le_bytes());
    expect.extend_from_slice(&[9, 8, 7]);
    assert_eq!(buf4, expect);
    let parsed = read_demo_usercmd(&mut &buf4[5..], false, &hooks).unwrap();
    assert_eq!(parsed.outgoing_sequence, 42);
    assert_eq!(parsed.cmdnumber, 17);
    assert_eq!(parsed.data, vec![9, 8, 7]);
    assert_eq!(hooks.applied_usercmds.lock().unwrap().len(), 1);
}

// ---- запись целиком: header+startup+stop_record, затем parse ----

#[test]
fn record_full_cycle_parse() {
    let hooks = TestHooks::default();
    let mut clock = ManualClock { record: 100.0, playback: 0.0 };
    let mut state = DemoState::default();
    let mut demo = Cursor::new(Vec::new());
    let mut spool = Cursor::new(Vec::new());

    write_demo_header(&mut demo, &mut spool, &mut state, "crossfire", "valve", 48, &clock, &hooks)
        .unwrap();

    // заголовок 144; startup-секция = dem_stop заголовок (5 байт, dt=100-0);
    // затем dem_jumptime (5 байт, dt=0). Спул возвращён в savepos=5.
    assert_eq!(demo.get_ref().len(), 144 + 5 + 5);
    assert_eq!(spool.get_ref().len(), 5);
    assert_eq!(spool.position(), 5);
    assert_eq!(state.entries[0].offset, 144);
    assert_eq!(state.entries[0].length, 5);
    assert_eq!(state.entries[1].offset, 149);
    assert_eq!(state.entries[1].entrytype, DEMO_NORMAL);

    // одно сообщение, живые часы 102.5 к моменту стопа
    let seq = NetchanSequences::default();
    write_demo_message(&mut demo, &mut state, &clock, &seq, false, 0, &[1, 2], true).unwrap();
    assert_eq!(state.framecount, 1);
    clock.record = 102.5;
    let summary = stop_record(&mut demo, &mut state, &clock, &hooks).unwrap();
    assert_eq!(summary.playback_time, 2.5);
    assert_eq!(summary.playback_frames, 1);

    let bytes = demo.into_inner();
    let mut cur = Cursor::new(bytes);
    let parsed = parse_demo_file(&mut cur, 48).unwrap();
    assert_eq!(parsed.header.mapname_str(), "crossfire");
    assert_eq!(parsed.header.directory_offset, summary.directory_offset);
    assert_eq!(parsed.directory.entries[0].length, 5);
    let e1 = parsed.directory.entries[1];
    assert_eq!(e1.offset, 149);
    assert_eq!(e1.playback_time, 2.5);
    assert_eq!(e1.playback_frames, 1);
    // directory_offset указывает ровно на numentries=2
    let off = parsed.header.directory_offset as usize;
    // (перечитать из исходного буфера нельзя — файл уже в курсоре; проверяем через seek)
    cur.set_position(off as u64);
    let mut raw = [0u8; 4];
    use std::io::Read;
    cur.read_exact(&mut raw).unwrap();
    assert_eq!(i32::from_le_bytes(raw), 2);
}

// ---- raw network data ----

#[test]
fn read_raw_network_data_cases() {
    let mut stream = Vec::new();
    stream.extend_from_slice(&3i32.to_le_bytes());
    stream.extend_from_slice(b"abc");
    let mut buf = [0u8; 16];
    let n = read_raw_network_data(&mut &stream[..], &mut buf).unwrap();
    assert_eq!(n, 3);
    assert_eq!(&buf[..3], b"abc");

    // msglen < 0 -> терминальная ошибка
    let neg = (-5i32).to_le_bytes().to_vec();
    assert!(matches!(
        read_raw_network_data(&mut &neg[..], &mut buf),
        Err(DemoError::NegativeMessageLength(-5))
    ));
    // > NET_MAX_PAYLOAD
    let big = (NET_MAX_PAYLOAD + 1).to_le_bytes().to_vec();
    assert!(matches!(
        read_raw_network_data(&mut &big[..], &mut buf),
        Err(DemoError::MessageTooLarge(_))
    ));
    // runt (<8) при этом не ошибка сама по себе: len=2 читается нормально
    let mut runt = Vec::new();
    runt.extend_from_slice(&2i32.to_le_bytes());
    runt.extend_from_slice(b"hi");
    assert_eq!(read_raw_network_data(&mut &runt[..], &mut buf).unwrap(), 2);
    // мал буфер
    let mut small = [0u8; 2];
    assert!(matches!(
        read_raw_network_data(&mut &stream[..], &mut small),
        Err(DemoError::BufferTooSmall { needed: 3, capacity: 2 })
    ));
}

// ---- воспроизведение: read_message ----

fn played_player(entry_index: i32, framecount: i32, entries: Vec<DemoEntry>) -> DemoPlayer {
    DemoPlayer {
        state: DemoState {
            entries,
            entry_index,
            entry: entry_index.max(0) as usize,
            framecount,
            starttime: 10.0,
            ..Default::default()
        },
        sequences: NetchanSequences::default(),
        has_file: true,
    }
}

fn seq_and_raw(seq_vals: [i32; 7], payload: &[u8]) -> Vec<u8> {
    let mut b = hand_seven_i32(seq_vals);
    b.extend_from_slice(&(payload.len() as i32).to_le_bytes());
    b.extend_from_slice(payload);
    b
}

#[test]
fn playback_jumptime_then_message() {
    let hooks = TestHooks::default();
    let clock = ManualClock { record: 0.0, playback: 10.0 };
    let ctx = PlaybackCtx { paused: false, changelevel: false, frametime: 0.016 };
    let mut player = played_player(0, 0, vec![DemoEntry::default(), DemoEntry::default()]);

    let mut data = cmd_bytes(DEM_JUMPTIME, 0.0);
    data.extend_from_slice(&cmd_bytes(DEM_READ, -1.0));
    data.extend_from_slice(&seq_and_raw([1, 2, 3, 4, 5, 6, 7], b"abc"));

    let mut buf = [0u8; 64];
    let res = player
        .read_message(Some(&mut Cursor::new(data)), &mut buf, &ctx, &clock, &hooks)
        .unwrap();
    assert_eq!(res, PlaybackResult::Message(3));
    assert_eq!(&buf[..3], b"abc");
    assert_eq!(player.sequences.incoming_sequence, 1);
    assert_eq!(player.sequences.outgoing_sequence, 5);
    assert_eq!(player.sequences.last_reliable_sequence, 7);
    assert_eq!(player.state.framecount, 1);
}

#[test]
fn playback_not_yet_seeks_back_and_first_message_never_skipped() {
    let hooks = TestHooks::default();
    let clock = ManualClock { record: 0.0, playback: 10.0 };
    let ctx = PlaybackCtx { paused: false, changelevel: false, frametime: 0.016 };

    // dt=100 при elapsed=0, framecount!=0 -> NotYet, позиция откачена в 0
    let mut data = cmd_bytes(DEM_READ, 100.0);
    data.extend_from_slice(&seq_and_raw([0; 7], b"x"));
    let mut player = played_player(1, 5, vec![DemoEntry::default(), DemoEntry::default()]);
    let mut cur = Cursor::new(data.clone());
    let mut buf = [0u8; 64];
    let res = player
        .read_message(Some(&mut cur), &mut buf, &ctx, &clock, &hooks)
        .unwrap();
    assert_eq!(res, PlaybackResult::NotYet);
    assert_eq!(cur.position(), 0);

    // framecount==0 -> "never skip first message": несмотря на dt=100, читает
    let mut player = played_player(0, 0, vec![DemoEntry::default(), DemoEntry::default()]);
    let mut cur = Cursor::new(data);
    let res = player
        .read_message(Some(&mut cur), &mut buf, &ctx, &clock, &hooks)
        .unwrap();
    assert_eq!(res, PlaybackResult::Message(1));
}

#[test]
fn playback_paused_and_no_file() {
    let hooks = TestHooks::default();
    let clock = ManualClock { record: 0.0, playback: 10.0 };
    let mut player = played_player(0, 0, vec![DemoEntry::default()]);
    let mut buf = [0u8; 16];

    let ctx = PlaybackCtx { paused: true, changelevel: false, frametime: 0.5 };
    let res = player
        .read_message(Some(&mut Cursor::new(Vec::new())), &mut buf, &ctx, &clock, &hooks)
        .unwrap();
    assert_eq!(res, PlaybackResult::Paused);
    assert_eq!(player.state.starttime, 10.5); // starttime += frametime

    let ctx = PlaybackCtx::default();
    let res: PlaybackResult = player
        .read_message::<Cursor<Vec<u8>>, _, _>(None, &mut buf, &ctx, &clock, &hooks)
        .unwrap();
    assert_eq!(res, PlaybackResult::Completed);
    assert_eq!(*hooks.completed.lock().unwrap(), 1);
}

#[test]
fn playback_stop_moves_to_next_section() {
    let hooks = TestHooks::default();
    let clock = ManualClock { record: 0.0, playback: 10.0 };
    let ctx = PlaybackCtx { paused: false, changelevel: false, frametime: 0.016 };

    // секция 1 начинается по offset=5 (сразу после dem_stop заголовка)
    let entries = vec![
        DemoEntry { entrytype: DEMO_STARTUP, offset: 0, length: 5, ..Default::default() },
        DemoEntry { entrytype: DEMO_NORMAL, offset: 5, ..Default::default() },
    ];
    let mut player = played_player(0, 3, entries);

    let mut data = cmd_bytes(DEM_STOP, 0.0);
    data.extend_from_slice(&cmd_bytes(DEM_JUMPTIME, 0.0));
    data.extend_from_slice(&cmd_bytes(DEM_READ, -1.0));
    data.extend_from_slice(&seq_and_raw([9; 7], b"x"));

    let mut buf = [0u8; 16];
    let res = player
        .read_message(Some(&mut Cursor::new(data)), &mut buf, &ctx, &clock, &hooks)
        .unwrap();
    assert_eq!(res, PlaybackResult::Message(1));
    assert_eq!(player.state.entry_index, 1);
    assert_eq!(player.sequences.outgoing_sequence, 9);

    // dem_stop на последней секции -> Completed + хук
    let mut player = played_player(1, 0, vec![DemoEntry::default(), DemoEntry::default()]);
    let data = cmd_bytes(DEM_STOP, 0.0);
    let res = player
        .read_message(Some(&mut Cursor::new(data)), &mut buf, &ctx, &clock, &hooks)
        .unwrap();
    assert_eq!(res, PlaybackResult::Completed);
    assert!(*hooks.completed.lock().unwrap() >= 1);
}

#[test]
fn playback_userdata_goes_to_hook_and_usercmd_applied() {
    let hooks = TestHooks::default();
    let clock = ManualClock { record: 0.0, playback: 10.0 };
    let ctx = PlaybackCtx::default();
    let mut player = played_player(0, 0, vec![DemoEntry::default(), DemoEntry::default()]);

    let mut data = cmd_bytes(DEM_USERDATA, 0.0);
    data.extend_from_slice(&3i32.to_le_bytes());
    data.extend_from_slice(b"xyz");
    // dem_usercmd: outgoing=42 cmdnumber=17 bytes=2 data
    data.extend_from_slice(&cmd_bytes(DEM_USERCMD, 0.0));
    data.extend_from_slice(&42i32.to_le_bytes());
    data.extend_from_slice(&17i32.to_le_bytes());
    data.extend_from_slice(&2u16.to_le_bytes());
    data.extend_from_slice(&[7, 7]);
    data.extend_from_slice(&cmd_bytes(DEM_READ, -1.0));
    data.extend_from_slice(&seq_and_raw([0; 7], b"q"));

    let mut buf = [0u8; 16];
    let res = player
        .read_message(Some(&mut Cursor::new(data)), &mut buf, &ctx, &clock, &hooks)
        .unwrap();
    assert_eq!(res, PlaybackResult::Message(1));
    assert_eq!(*hooks.userdata.lock().unwrap(), vec![b"xyz".to_vec()]);
    let applied = hooks.applied_usercmds.lock().unwrap();
    assert_eq!(applied.len(), 1);
    assert_eq!(applied[0].cmdnumber, 17);
}

// ---- имена / record resolution / demoloop ----

#[test]
fn demo_get_name_bounds() {
    assert_eq!(demo_get_name(0), "demo0000");
    assert_eq!(demo_get_name(42), "demo0042");
    assert_eq!(demo_get_name(9999), "demo9999");
    assert_eq!(demo_get_name(-1), "demo9999");
    assert_eq!(demo_get_name(10000), "demo9999");
    assert_eq!(demo_path("demo0042"), "demos/demo0042.dem");
}

#[test]
fn resolve_record_name_new_and_custom() {
    // "new" (и без аргумента): первый свободный demoNNNN
    let plan = resolve_record_name(None, &|p: &str| p == "demos/demo0000.dem" || p == "demos/demo0001.dem").unwrap();
    assert_eq!(plan.demoname, "demo0002");
    assert_eq!(plan.demopath, "demos/demo0002.dem");
    assert_eq!(plan.demoshot, "demos/demo0002.bmp");

    let plan = resolve_record_name(Some("NEW"), &|_| false).unwrap();
    assert_eq!(plan.demoname, "demo0000");

    let plan = resolve_record_name(Some("mymap"), &|_| false).unwrap();
    assert_eq!(plan.demoname, "mymap");
    assert_eq!(plan.demopath, "demos/mymap.dem");

    // все 10000 заняты -> NoFreeDemoSlot
    assert!(matches!(
        resolve_record_name(Some("new"), &|_| true),
        Err(DemoError::NoFreeDemoSlot)
    ));
}

#[test]
fn demo_loop_next_start_demos() {
    let hooks = TestHooks::default();

    // demonum=-1 -> ничего; пустой список -> стоп
    let mut lp = DemoLoop { demos: vec!["a".into()], demonum: -1, ..Default::default() };
    assert_eq!(lp.next_demo(&hooks), None);
    let mut lp = DemoLoop { demos: vec![], demonum: 0, ..Default::default() };
    assert_eq!(lp.next_demo(&hooks), None);
    assert_eq!(lp.demonum, -1);

    // обычный проход и wrap после конца списка
    let mut lp = DemoLoop {
        demos: vec!["one".into(), "two".into()],
        demonum: 0,
        ..Default::default()
    };
    assert_eq!(lp.next_demo(&hooks).as_deref(), Some("playdemo one\n"));
    assert_eq!(lp.next_demo(&hooks).as_deref(), Some("playdemo two\n"));
    assert_eq!(lp.next_demo(&hooks).as_deref(), Some("playdemo one\n")); // wrap на пустом слоте
    assert_eq!(lp.demonum, 1);

    // startdemos вне меню — игнор; в меню без сервера/плейбэка — старт цикла
    let mut lp = DemoLoop::default();
    assert_eq!(lp.start_demos(&["a", "b"], false, false, false, &hooks), None);
    assert_eq!(lp.demos.len(), 0);
    let cmd = lp.start_demos(&["a", "b"], true, false, false, &hooks);
    assert_eq!(cmd.as_deref(), Some("playdemo a\n"));
    // обрезание до MAX_DEMOS
    let many: Vec<&str> = (0..40).map(|_| "x").collect::<Vec<_>>().iter().map(|s| *s).collect();
    let mut lp2 = DemoLoop::default();
    lp2.start_demos(&many, true, true, false, &hooks);
    assert_eq!(lp2.demos.len(), MAX_DEMOS as usize);
    assert_eq!(lp2.demonum, -1); // сервер активен -> без автозапуска

    // demos: возврат к olddemonum
    let mut lp3 = DemoLoop {
        demos: vec!["a".into(), "b".into()],
        demonum: -1,
        olddemonum: 1,
        ..Default::default()
    };
    assert_eq!(lp3.demos_command(true, false, false, &hooks).as_deref(), Some("playdemo b\n"));
    assert!(lp3.changedemo);
}

#[test]
fn recording_string_format() {
    assert_eq!(format_demo_recording("demo0001", 2048), "RECORDING demo0001: 2k");
    assert_eq!(format_demo_recording("x", 1023), "RECORDING x: 0k");
}
