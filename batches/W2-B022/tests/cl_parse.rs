use w2_b022::*;

// -- бит-билдер: LSB-first, как пишет net_buffer -----------------------------
#[derive(Default)]
struct Bw {
    bytes: Vec<u8>,
    cur: usize,
}
impl Bw {
    fn bits(&mut self, v: u32, n: u32) -> &mut Self {
        for j in 0..n {
            let p = self.cur + j as usize;
            if p >> 3 >= self.bytes.len() {
                self.bytes.push(0);
            }
            if (v >> j) & 1 != 0 {
                self.bytes[p >> 3] |= 1 << (p & 7);
            }
        }
        self.cur += n as usize;
        self
    }
    fn byte(&mut self, v: u8) -> &mut Self { self.bits(v as u32, 8) }
    fn char(&mut self, v: i8) -> &mut Self { self.bits(v as u8 as u32, 8) }
    fn word(&mut self, v: u16) -> &mut Self { self.bits(v as u32, 16) }
    fn short(&mut self, v: i16) -> &mut Self { self.bits(v as u16 as u32, 16) }
    fn long(&mut self, v: i32) -> &mut Self { self.bits(v as u32, 32) }
    fn float(&mut self, v: f32) -> &mut Self { self.bits(v.to_bits(), 32) }
    fn one(&mut self, v: bool) -> &mut Self { self.bits(v as u32, 1) }
    fn ubit(&mut self, v: u32, n: u32) -> &mut Self { self.bits(v, n) }
    fn string(&mut self, s: &str) -> &mut Self {
        for &b in s.as_bytes() {
            self.byte(b);
        }
        self.byte(0)
    }
    fn raw(&mut self, data: &[u8]) -> &mut Self {
        for &b in data {
            self.byte(b);
        }
        self
    }
    fn coord3(&mut self, x: i16, y: i16, z: i16) -> &mut Self {
        self.short(x).short(y).short(z)
    }
    fn done(self) -> Vec<u8> { self.bytes }
}

fn reg() -> Vec<UserMessageDef> {
    vec![
        UserMessageDef { number: 64, name: "VarMsg".into(), size: -1, hooked: true },
        UserMessageDef { number: 65, name: "FixedMsg".into(), size: 3, hooked: true },
    ]
}

// ----------------------------- ридер ---------------------------------------

#[test]
fn reader_byte_eof_is_silent_zero() {
    let mut r = MsgReader::new(&[]);
    assert_eq!(r.read_byte(), 0);
    assert!(!r.overflow_flag());
    let mut r = MsgReader::new(&[0xAB]);
    assert_eq!(r.read_byte(), 0xAB);
    assert_eq!(r.read_byte(), 0);
    assert!(!r.overflow_flag());
}

#[test]
fn reader_ubit_overflow_sets_flag_and_clamps_cursor() {
    let mut r = MsgReader::new(&[0xFF]);
    assert_eq!(r.read_ubit_long(16), 0);
    assert!(r.overflow_flag());
    assert!(r.check_overflow());
    assert_eq!(r.bits_left(), 0);
}

#[test]
fn reader_signed_short_long_char() {
    let mut bw = Bw::default();
    bw.short(-2).long(-123456).char(-1).char(-128).short(32767);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(r.read_short(), -2);
    assert_eq!(r.read_long(), -123456);
    assert_eq!(r.read_char(), -1);
    assert_eq!(r.read_char(), -128);
    assert_eq!(r.read_short(), 32767);
}

#[test]
fn reader_float_and_onebits() {
    let mut bw = Bw::default();
    bw.float(-0.5).byte(0b0000_0101);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(r.read_float(), -0.5);
    let bits: Vec<i32> = (0..8).map(|_| r.read_one_bit()).collect();
    assert_eq!(bits, vec![1, 0, 1, 0, 0, 0, 0, 0]);
}

#[test]
fn reader_unaligned_ubit() {
    let mut bw = Bw::default();
    bw.ubit(0b101, 3).ubit(0xAB, 8).ubit(1, 1);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(r.read_ubit_long(3), 0b101);
    assert_eq!(r.read_ubit_long(8), 0xAB);
    assert_eq!(r.read_one_bit(), 1);
}

#[test]
fn reader_string_percent_and_line() {
    let mut bw = Bw::default();
    bw.string("%s%n").string("ab\ncd");
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(r.read_string(), ".s.n");
    assert_eq!(r.read_string_line(), "ab");
    assert_eq!(r.read_byte(), b'c' as i32);
}

#[test]
fn reader_coord_normal_vs_large_and_angle_clamp() {
    let mut bw = Bw::default();
    bw.short(16).ubit(49152, 16).ubit(32768, 16).ubit(0, 16);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(r.read_coord(), 2.0); // 16 * 1/8
    assert_eq!(r.read_bit_angle(16), -90.0); // 270 -> -90
    assert_eq!(r.read_bit_angle(16), 180.0); // ==180 не клампится (строго >)
    assert_eq!(r.read_bit_angle(16), 0.0);

    let mut bw = Bw::default();
    bw.short(16);
    let data = bw.done();
    let mut r = MsgReader::new(&data).with_large_coord(true);
    assert_eq!(r.read_coord(), 8.0); // 16 * 1/2
}

#[test]
fn reader_with_bit_len_limits_user_message() {
    let data = [1u8, 2, 3, 4];
    let mut r = MsgReader::with_bit_len(&data, 16);
    assert_eq!(r.bits_left(), 16);
    assert_eq!(r.read_byte(), 1);
    assert_eq!(r.read_byte(), 2);
    assert_eq!(r.read_byte(), 0);
    assert!(!r.overflow_flag());
}

// ----------------------------- sound ---------------------------------------

#[test]
fn sound_packet_defaults() {
    let mut bw = Bw::default();
    bw.word(0).byte(5).byte(3).word(42).coord3(8, -16, 80);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let p = parse_sound_packet(&mut r);
    assert_eq!((p.sound, p.chan, p.entnum), (5, 3, 42));
    assert_eq!((p.volume, p.attn, p.pitch), (VOL_NORM, ATTN_NONE, PITCH_NORM));
    assert_eq!(p.pos, [1.0, -2.0, 10.0]);
    assert_eq!(r.bits_left(), 0);
}

#[test]
fn sound_packet_all_flags_large_index() {
    let flags = (SND_VOLUME | SND_ATTENUATION | SND_PITCH | SND_LARGE_INDEX) as u16;
    let mut bw = Bw::default();
    bw.word(flags)
        .word(300)
        .byte(1)
        .byte(255)
        .byte(128)
        .byte(90)
        .word(0)
        .coord3(0, 0, 0);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let p = parse_sound_packet(&mut r);
    assert_eq!(p.sound, 300);
    assert_eq!((p.volume, p.attn, p.pitch), (1.0, 2.0, 90));
    assert_eq!(r.bits_left(), 0);
}

#[test]
fn restore_sound_packet_trailing_doubles() {
    let mut bw = Bw::default();
    bw.word(0)
        .byte(9)
        .byte(2)
        .word(7)
        .coord3(0, 0, 0)
        .byte(4)
        .raw(&1.5f64.to_le_bytes())
        .raw(&2.5f64.to_le_bytes());
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let p = parse_restore_sound_packet(&mut r);
    assert_eq!((p.base.sound, p.base.entnum, p.word_index), (9, 7, 4));
    assert_eq!((p.sample_pos, p.forced_end), (1.5, 2.5));
    assert_eq!(r.bits_left(), 0);
}

// ----------------------------- particles / statics / decals ----------------

#[test]
fn particle_packet_255_becomes_1024() {
    let mut bw = Bw::default();
    bw.coord3(8, 0, -8).char(16).char(-32).char(8).byte(255).byte(7).byte(16);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let p = parse_particles(&mut r);
    assert_eq!(p.org, [1.0, 0.0, -1.0]);
    assert_eq!(p.dir, [1.0, -2.0, 0.5]);
    assert_eq!((p.count, p.color, p.life), (1024, 7, 2.0));
    assert!(!is_single_static_particle(&p));
}

#[test]
fn particle_single_static_classification() {
    let mut bw = Bw::default();
    bw.coord3(0, 0, 0).char(0).char(0).char(0).byte(1).byte(3).byte(8);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert!(is_single_static_particle(&parse_particles(&mut r)));
}

#[test]
fn static_entity_normal_vs_render() {
    let mut bw = Bw::default();
    // C: origin[i]/angles[i] читаются вперемешку в одном цикле
    bw.short(300).byte(2).byte(3).word(0x1234).byte(1)
        .short(8).ubit(16384, 16)
        .short(16).ubit(32768, 16)
        .short(24).ubit(49152, 16)
        .byte(0);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let e = parse_static_entity(&mut r);
    assert_eq!((e.modelindex, e.sequence, e.frame, e.colormap, e.skin), (300, 2, 3, 0x1234, 1));
    assert_eq!(e.origin, [1.0, 2.0, 3.0]);
    assert_eq!(e.angles, [90.0, 180.0, -90.0]);
    assert_eq!(e.renderamt, None);
    assert_eq!(r.bits_left(), 0);

    let mut bw = Bw::default();
    bw.short(1).byte(0).byte(0).word(0).byte(0).coord3(0, 0, 0)
        .ubit(0, 16).ubit(0, 16).ubit(0, 16)
        .byte(2).byte(200).byte(1).byte(2).byte(3).byte(5);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let e = parse_static_entity(&mut r);
    assert_eq!(e.renderamt, Some(200));
    assert_eq!(e.rendercolor, Some([1, 2, 3]));
    assert_eq!(e.renderfx, Some(5));
    assert_eq!(r.bits_left(), 0);
}

#[test]
fn static_decal_entity_zero_skips_model() {
    let mut bw = Bw::default();
    bw.coord3(0, 0, 0).word(9).short(0).byte(0x41).word(4096);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let d = parse_static_decal(&mut r);
    assert_eq!((d.decal_index, d.entity_index, d.model_index), (9, 0, 0));
    assert_eq!((d.flags, d.scale), (0x41, 1.0));
    assert_eq!(r.bits_left(), 0);

    let mut bw = Bw::default();
    bw.coord3(0, 0, 0).word(9).short(5).word(77).byte(0).word(2048);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let d = parse_static_decal(&mut r);
    assert_eq!((d.entity_index, d.model_index, d.scale), (5, 77, 0.5));
}

#[test]
fn studio_decal_layout() {
    let mut bw = Bw::default();
    bw.coord3(8, 0, 0).coord3(0, 16, 0)
        .word(3).word(4).byte(1)
        .short(5).short(6)
        .byte(7).byte(8)
        .byte(9).byte(10).byte(11).byte(12)
        .word(13).byte(14).byte(15);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let d = parse_studio_decal(&mut r);
    assert_eq!(d.pos, [1.0, 0.0, 0.0]);
    assert_eq!(d.start, [0.0, 2.0, 0.0]);
    assert_eq!((d.decal_index, d.entity_index, d.flags, d.sequence, d.frame), (3, 4, 1, 5, 6));
    assert_eq!(d.blending, [7, 8]);
    assert_eq!(d.controller, [9, 10, 11, 12]);
    assert_eq!((d.model_index, d.body, d.skin), (13, 14, 15));
    assert_eq!(r.bits_left(), 0);
}

#[test]
fn sound_fade_raw_bytes() {
    let mut bw = Bw::default();
    bw.byte(10).byte(20).byte(30).byte(40);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let f = parse_sound_fade(&mut r);
    assert_eq!(
        (f.fade_percent, f.hold_time, f.fade_out_seconds, f.fade_in_seconds),
        (10.0, 20.0, 30.0, 40.0)
    );
}

// ----------------------------- serverdata / misc ---------------------------

#[test]
fn server_data_valid_and_bounds() {
    let mut bw = Bw::default();
    bw.long(48)
        .long(7)
        .long(-12345)
        .byte(2)
        .byte(16)
        .word(100)
        .string("maps/c1.bsp")
        .string("Title")
        .one(true)
        .string("valve")
        .long(0x1234);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let sd = parse_server_data(&mut r).unwrap();
    assert_eq!(sd.servercount, 7);
    assert_eq!(sd.checksum, -12345);
    assert_eq!((sd.playernum, sd.maxclients), (2, 16));
    assert_eq!(sd.max_entities, 600); // bound(600, 100, 4096)
    assert_eq!(sd.mapname, "maps/c1.bsp");
    assert_eq!(sd.maptitle, "Title");
    assert!(sd.background);
    assert_eq!(sd.gamefolder, "valve");
    assert_eq!(sd.features, 0x1234);
    // 1 бит background сдвигает поток: в последнем байте 7 бит padding билдера
    assert_eq!(r.bits_left(), 7);
}

#[test]
fn server_data_maxentities_upper_bound_and_truncation() {
    let long_name = "a".repeat(300);
    let mut bw = Bw::default();
    bw.long(48).long(0).long(0).byte(0).byte(1).word(9999)
        .string(&long_name).string("t").one(false).string("v").long(0);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let sd = parse_server_data(&mut r).unwrap();
    assert_eq!(sd.max_entities, 4096);
    assert_eq!(sd.mapname.len(), MAX_STRING - 1);
    assert!(!sd.background);
}

#[test]
fn server_data_bad_protocol_stops_after_long() {
    let mut bw = Bw::default();
    bw.long(47).byte(9).byte(9);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(
        parse_server_data(&mut r),
        Err(ParseError::InvalidProtocol { got: 47, want: PROTOCOL_VERSION })
    );
    assert_eq!(r.bytes_read(), 4);
}

#[test]
fn lightstyle_and_angles() {
    let mut bw = Bw::default();
    bw.byte(3).string("abc").float(0.75);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let l = parse_light_style(&mut r);
    assert_eq!((l.style, l.pattern, l.value), (3, "abc".to_string(), 0.75));

    let mut bw = Bw::default();
    bw.ubit(16384, 16).ubit(32768, 16).ubit(0, 16);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(parse_set_angle(&mut r), [90.0, 180.0, 0.0]);

    let mut bw = Bw::default();
    bw.char(-5).char(10);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(parse_crosshair_angle(&mut r), [-1.0, 2.0, 0.0]);
}

#[test]
fn q_atoi_and_info_value() {
    assert_eq!(q_atoi("  -42x"), -42);
    assert_eq!(q_atoi("0x1f"), 31);
    assert_eq!(q_atoi("-0X10z"), -16);
    assert_eq!(q_atoi("'A"), 65);
    assert_eq!(q_atoi(""), 0);
    assert_eq!(info_value_for_key("\\name\\Bob\\model\\gordon", "name"), "Bob");
    assert_eq!(info_value_for_key("\\name\\Bob\\model\\gordon", "model"), "gordon");
    assert_eq!(info_value_for_key("name\\Bob", "missing"), "");
    assert_eq!(info_value_for_key("\\a\\1\\b\\2\\a\\3", "a"), "1");
}

#[test]
fn updateuserinfo_active_and_inactive() {
    let mut bw = Bw::default();
    bw.ubit(3, MAX_CLIENT_BITS);
    bw.one(true);
    bw.string("\\name\\Bob\\model\\gordon\\topcolor\\5\\bottomcolor\\6");
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let u = parse_update_userinfo(&mut r).unwrap();
    assert_eq!((u.slot, u.name.as_str(), u.model.as_str()), (3, "Bob", "gordon"));
    assert_eq!((u.topcolor, u.bottomcolor), (5, 6));

    let mut bw = Bw::default();
    bw.ubit(1, MAX_CLIENT_BITS).one(false).byte(0xFF);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let u = parse_update_userinfo(&mut r).unwrap();
    assert!(!u.active && u.userinfo.is_empty());
    assert_eq!(r.bits_left(), 10); // 16 бит буфера - 5 (slot) - 1 (active): строка не читалась
}

#[test]
fn precache_entries_at_max_index() {
    let mut bw = Bw::default();
    bw.ubit(2047, MAX_MODEL_BITS).string("models/x.mdl");
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let e = parse_precache_model(&mut r).unwrap();
    assert_eq!((e.index, e.path.as_str()), (2047, "models/x.mdl"));

    let mut bw = Bw::default();
    bw.ubit(12, MAX_SOUND_BITS).string("a.wav");
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(parse_precache_sound(&mut r).unwrap().index, 12);

    let mut bw = Bw::default();
    bw.ubit(1023, MAX_EVENT_BITS).string("ev");
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(parse_precache_event(&mut r).unwrap().index, 1023);
}

#[test]
fn update_pings_loop() {
    let mut bw = Bw::default();
    bw.one(true).ubit(2, MAX_CLIENT_BITS).ubit(250, 12).ubit(3, 7)
        .one(true).ubit(0, MAX_CLIENT_BITS).ubit(0, 12).ubit(127, 7)
        .one(false);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let v = parse_update_pings(&mut r).unwrap();
    assert_eq!(v.len(), 2);
    assert_eq!((v[0].slot, v[0].ping, v[0].packet_loss), (2, 250, 3));
    assert_eq!((v[1].slot, v[1].ping, v[1].packet_loss), (0, 0, 127));
}

#[test]
fn serverinfo_and_resourcelist() {
    let mut bw = Bw::default();
    bw.string("hostname").string("srv");
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let e = parse_server_info(&mut r);
    assert_eq!((e.key.as_str(), e.value.as_str()), ("hostname", "srv"));

    let mut bw = Bw::default();
    bw.word(3).word(0).string("a.wav").word(2).string("b.mdl");
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let l = parse_resource_list(&mut r);
    assert_eq!(l.rescount, 2);
    assert_eq!((l.entries[0].restype, l.entries[0].name.as_str()), (T_SOUND, "a.wav"));
    assert_eq!((l.entries[1].restype, l.entries[1].name.as_str()), (2, "b.mdl"));

    let mut bw = Bw::default();
    bw.word(0);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let l = parse_resource_list(&mut r);
    assert_eq!((l.rescount, l.entries.len()), (-1, 0));
}

#[test]
fn director_payload() {
    let mut bw = Bw::default();
    bw.byte(3).raw(&[1, 2, 3]);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(parse_director(&mut r), vec![1, 2, 3]);
}

// ----------------------------- shake / fade / cvar -------------------------

#[test]
fn screen_shake_calc() {
    let mut bw = Bw::default();
    bw.short(4096).short(0).short(512);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let s = parse_screen_shake(&mut r, 10.0);
    assert_eq!((s.amplitude, s.duration, s.frequency), (1.0, 0.0, 2.0));
    assert!((s.time - 10.01).abs() < 1e-6);
    assert_eq!(s.next_shake, 0.0);
}

#[test]
fn screen_fade_out_and_in_branches() {
    // FFADE_OUT: fadeEnd += now; fadeReset += fadeEnd
    let mut bw = Bw::default();
    bw.short(4096).short(2048).short(FFADE_OUT as i16)
        .byte(10).byte(20).byte(30).byte(255);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let f = parse_screen_fade(&mut r, 5.0);
    assert_eq!((f.duration, f.hold_time), (1.0, 0.5));
    assert_eq!(f.fade_speed, -255.0);
    assert_eq!((f.fade_end, f.fade_reset), (6.0, 6.5));

    // FFADE_IN + LONGFADE (масштаб 1/256): fadeReset += now; fadeEnd += fadeReset
    let mut bw = Bw::default();
    bw.short(256).short(128).short(FFADE_LONGFADE as i16)
        .byte(0).byte(0).byte(0).byte(100);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let f = parse_screen_fade(&mut r, 2.0);
    assert_eq!((f.duration, f.hold_time), (1.0, 0.5));
    assert_eq!(f.fade_speed, 100.0);
    assert_eq!((f.fade_end, f.fade_reset), (3.5, 2.5));
}

#[test]
fn cvar_value_parse_and_reply() {
    let mut bw = Bw::default();
    bw.string("sv_cheats");
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(parse_cvar_value(&mut r), "sv_cheats");
    assert_eq!(build_cvar_value_reply(Some("1")), vec![9u8, b'1', 0]);
    assert_eq!(build_cvar_value_reply(None), {
        let mut v = vec![9u8];
        v.extend_from_slice(b"Not Found\0");
        v
    });

    let mut bw = Bw::default();
    bw.long(42).string("name");
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(parse_cvar_value2(&mut r), (42, "name".to_string()));
    let reply = build_cvar_value2_reply(42, "name", None);
    assert_eq!(reply[0], CLC_REQUESTCVARVALUE2);
    assert_eq!(&reply[1..5], &42i32.to_le_bytes());
    assert!(reply.ends_with(b"Not Found\0"));
}

// ----------------------------- user messages -------------------------------

#[test]
fn register_user_message_var_size() {
    let mut bw = Bw::default();
    bw.byte(67).byte(0xFF).string("HudText");
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let m = parse_register_user_message(&mut r);
    assert_eq!((m.svc_num, m.size, m.name.as_str()), (67, -1, "HudText"));
}

#[test]
fn user_message_fixed_variable_and_errors() {
    let registry = reg();
    let mut bw = Bw::default();
    bw.byte(3).raw(b"abc");
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let m = parse_user_message(&mut r, 64, &registry).unwrap();
    assert_eq!((m.index, m.payload.as_slice()), (0, b"abc".as_slice()));

    let mut bw = Bw::default();
    bw.raw(b"xyz");
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let m = parse_user_message(&mut r, 65, &registry).unwrap();
    assert_eq!(m.payload, b"xyz");

    let mut r = MsgReader::new(&[0u8; 4]);
    assert_eq!(parse_user_message(&mut r, 10, &registry), Err(ParseError::UserMessageOutOfRange { svc_num: 10 }));
    assert_eq!(r.bytes_read(), 0);
    let mut r = MsgReader::new(&[0u8; 4]);
    assert_eq!(parse_user_message(&mut r, 100, &registry), Err(ParseError::UserMessageUnregistered { svc_num: 100 }));
}

#[test]
fn hud_text_end_hack() {
    assert!(is_hud_text_end("HudText", "valve", b"END3"));
    assert!(is_hud_text_end("hudtext", "VALVE", b"END3\0junk"));
    assert!(!is_hud_text_end("HudText", "valve", b"END2"));
    assert!(!is_hud_text_end("HudText", "czero", b"END3"));
    assert!(!is_hud_text_end("Other", "valve", b"END3"));
}

#[test]
fn msg_info_engine_user_unknown() {
    let registry = reg();
    assert_eq!(msg_info(0, &registry), "svc_bad");
    assert_eq!(msg_info(63, &registry), "svc_unused63");
    assert_eq!(msg_info(64, &registry), "VarMsg");
    assert_eq!(msg_info(200, &registry), "???");
    assert_eq!(msg_info(-1, &registry), "???");
    assert_eq!(msg_info(64, &[]), "???");
}

#[test]
fn stufftext_progress_state_machine() {
    let (t1, t2) = stufftext_tokens("cmd getresourcelist");
    assert_eq!((t1.as_deref(), t2.as_deref()), (Some("cmd"), Some("getresourcelist")));

    let mut p = StuffTextParser::default();
    let (pct, desc) = p.progress_for("getresourcelist").unwrap();
    assert_eq!(desc, "Getting resource list");
    assert!((pct - 0.1864665).abs() < 1e-5, "pct={pct}");
    let (pct, _) = p.progress_for("getresourcelist").unwrap();
    assert!((pct - 0.1981684).abs() < 1e-5, "pct={pct}");
    assert_eq!(p.counter, 2);
    let (pct, desc) = p.progress_for("modellist").unwrap();
    assert_eq!((pct, desc), (0.2, "Getting model list"));
    assert_eq!(p.counter, 0);
    assert!(p.progress_for("nope").is_none());
    assert_eq!(sound_res_file_path("x.wav"), "sound/x.wav");
}

// ----------------------------- baseline / clientdata headers ---------------

#[test]
fn baseline_header_bounds() {
    let mut bw = Bw::default();
    bw.word(5);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(parse_baseline_header(&mut r, 100), Ok(5));

    let mut bw = Bw::default();
    bw.word(5);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(
        parse_baseline_header(&mut r, 3),
        Err(ParseError::BaselineOutOfRange { newnum: 5, max_entities: 3 })
    );
}

#[test]
fn clientdata_header_delta() {
    let mut bw = Bw::default();
    bw.one(true).byte(9);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(parse_client_data_header(&mut r), Some(9));

    let mut bw = Bw::default();
    bw.one(false);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(parse_client_data_header(&mut r), None);
}

#[test]
fn latency_and_dropped_helpers() {
    assert_eq!(dropped_frame_numbers(10, 13), vec![11, 12]);
    assert_eq!(dropped_frame_numbers(10, 11), Vec::<i32>::new());
    assert_eq!(updated_latency(0.5, 0.2), Some(0.2));
    assert_eq!(updated_latency(0.5, 0.6), Some(0.5 + 0.001));
    assert_eq!(updated_latency(0.5, 3.0), None);
    assert_eq!(updated_latency(0.5, -1.0), None);
}

#[test]
fn customization_is_noop() {
    let mut r = MsgReader::new(&[1, 2, 3]);
    parse_customization(&mut r);
    assert_eq!(r.bytes_read(), 0);
    assert_eq!(CL_UPDATE_BACKUP.load(std::sync::atomic::Ordering::SeqCst), SINGLEPLAYER_BACKUP);
}

// ----------------------------- history / error dump ------------------------

#[test]
fn history_skips_nop_and_wraps() {
    let registry = reg();
    let mut h = MessageHistory::default();
    h.record(SVC_NOP, 99, 1);
    assert_eq!(h.currentcmd, 0);
    h.record(SVC_TIME, 10, 1);
    h.record(SVC_PRINT, 20, 2);
    assert_eq!(h.currentcmd, 2);
    let (entries, fail) = h.history_entries(&registry);
    assert_eq!(entries.len(), 31);
    assert_eq!((fail.command, fail.starting_offset), (SVC_PRINT, 20));
    // последняя записанная — в entries после failing по кольцу; проверяем wrap:
    let mut h = MessageHistory::default();
    for i in 0..40 {
        h.record(SVC_TIME, i, i);
    }
    let (_, fail) = h.history_entries(&registry);
    assert_eq!(fail.starting_offset, 39);
}

#[test]
fn error_message_bytes_layout() {
    let b = error_message_bytes(7, 9, &[1, 2, 3]);
    assert_eq!(&b[0..4], &7i32.to_le_bytes());
    assert_eq!(&b[4..8], &9i32.to_le_bytes());
    assert_eq!(&b[8..], &[1, 2, 3]);
    assert_eq!(user_msg_stub("x", 3, &[0]), 1);
}

// ----------------------------- dispatch ------------------------------------

#[test]
fn dispatch_sequence_of_pure_messages() {
    let registry = reg();
    let mut bw = Bw::default();
    bw.byte(SVC_TIME as u8).float(10.5)
        .byte(SVC_NOP as u8)
        .byte(SVC_SETVIEW as u8).word(9)
        .byte(SVC_PRINT as u8).byte(PRINT_CHAT as u8).string("hi")
        .byte(SVC_INTERMISSION as u8);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let mut hist = MessageHistory::default();
    let out = parse_server_message(&mut r, &registry, Some(&mut hist), 7, 4096).unwrap();
    assert_eq!(out.starting_count, 0);
    assert_eq!(out.messages.len(), 5);
    assert!(matches!(out.messages[0], ParsedMessage::Time { time } if time == 10.5));
    assert!(matches!(out.messages[1], ParsedMessage::Nop));
    assert!(matches!(out.messages[2], ParsedMessage::SetView { entity: 9 }));
    assert!(matches!(&out.messages[3], ParsedMessage::Print { level: 3, text } if text == "hi"));
    assert!(matches!(out.messages[4], ParsedMessage::Intermission));
    assert_eq!(hist.currentcmd, 4); // nop не записан
    assert!(!hist.parsing);
}

#[test]
fn dispatch_empty_and_bad_and_disconnect() {
    let mut r = MsgReader::new(&[]);
    let out = parse_server_message(&mut r, &[], None, 0, 4096).unwrap();
    assert!(out.messages.is_empty());

    let mut bw = Bw::default();
    bw.byte(SVC_BAD as u8).byte(1);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(parse_server_message(&mut r, &[], None, 0, 4096), Err(ParseError::SvcBad));

    let mut bw = Bw::default();
    bw.byte(SVC_DISCONNECT as u8).byte(SVC_TIME as u8).float(1.0);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let out = parse_server_message(&mut r, &[], None, 0, 4096).unwrap();
    assert_eq!(out.messages, vec![ParsedMessage::Disconnect]);
}

#[test]
fn dispatch_external_clientdata_stops_loop() {
    let mut bw = Bw::default();
    bw.byte(SVC_CLIENTDATA as u8).one(true).byte(5)
        .byte(SVC_TIME as u8).float(1.0);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let out = parse_server_message(&mut r, &[], None, 0, 4096).unwrap();
    assert_eq!(
        out.messages,
        vec![ParsedMessage::External {
            cmd: SVC_CLIENTDATA,
            header: ExternalHeader::ClientData { delta_sequence: Some(5) },
        }]
    );
    // прочитано: cmd(8) + bit(1) + delta(8) = 17 бит
    assert_eq!(r.bytes_read(), 2);
}

#[test]
fn dispatch_baseline_external_and_error() {
    let mut bw = Bw::default();
    bw.byte(SVC_SPAWNBASELINE as u8).word(5).byte(0xFF);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let out = parse_server_message(&mut r, &[], None, 0, 100).unwrap();
    assert_eq!(
        out.messages,
        vec![ParsedMessage::External {
            cmd: SVC_SPAWNBASELINE,
            header: ExternalHeader::Baseline { newnum: 5 },
        }]
    );

    let mut bw = Bw::default();
    bw.byte(SVC_SPAWNBASELINE as u8).word(5);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(
        parse_server_message(&mut r, &[], None, 0, 3),
        Err(ParseError::BaselineOutOfRange { newnum: 5, max_entities: 3 })
    );
}

#[test]
fn dispatch_user_message_and_unhandled_svc() {
    let registry = reg();
    let mut bw = Bw::default();
    bw.byte(64).byte(2).raw(b"ab").byte(65).raw(b"xyz");
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let out = parse_server_message(&mut r, &registry, None, 0, 4096).unwrap();
    assert_eq!(out.messages.len(), 2);
    assert!(matches!(&out.messages[0], ParsedMessage::UserMessage(m) if m.name=="VarMsg" && m.payload==b"ab"));
    assert!(matches!(&out.messages[1], ParsedMessage::UserMessage(m) if m.name=="FixedMsg"));

    // svc_version (4) не в switch -> default -> out of range (< svc_lastmsg)
    let mut bw = Bw::default();
    bw.byte(SVC_VERSION as u8).long(1);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(
        parse_server_message(&mut r, &registry, None, 0, 4096),
        Err(ParseError::UserMessageOutOfRange { svc_num: SVC_VERSION })
    );
}

#[test]
fn dispatch_serverdata_error_and_changing_bit() {
    let mut bw = Bw::default();
    bw.byte(SVC_SERVERDATA as u8).long(1);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(
        parse_server_message(&mut r, &[], None, 0, 4096),
        Err(ParseError::InvalidProtocol { got: 1, want: PROTOCOL_VERSION })
    );

    let mut bw = Bw::default();
    bw.byte(SVC_CHANGING as u8).one(true);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    let out = parse_server_message(&mut r, &[], None, 0, 4096).unwrap();
    assert_eq!(out.messages, vec![ParsedMessage::Changing { change: true }]);
}

#[test]
fn svc_table_shape() {
    assert_eq!(SVC_STRINGS.len(), 64);
    assert_eq!(SVC_STRINGS[SVC_SOUND as usize], "svc_sound");
    assert_eq!(SVC_STRINGS[SVC_RESOURCELIST as usize], "svc_resourcelist");
    assert_eq!(SVC_STRINGS[46], "svc_unused46");
    assert_eq!(bd(1, 999, MAX_CDTRACKS), 32);
}

fn bd(a: i32, v: i32, b: i32) -> i32 {
    bound(a, v, b)
}

// ----------------------------- apply-слой ----------------------------------

#[derive(Default)]
struct Rec {
    sounds: Vec<(bool, Option<String>)>,
    restores: usize,
    static_particles: usize,
    particle_effects: usize,
    statics: usize,
    server_data: usize,
    baselines: Vec<i32>,
    clientdata: Vec<Option<u8>>,
    movevars: usize,
    userinfos: Vec<bool>,
    pings: Vec<i32>,
    checked: Vec<String>,
    counted: Vec<String>,
    continue_loading: usize,
    choked: Vec<i32>,
    packet_entities: Vec<bool>,
    temp_entities: usize,
    events: usize,
    reliable_events: usize,
    delta_tables: usize,
    user_calls: usize,
    not_hooked: usize,
    filter_text: Vec<String>,
    progress_precache: usize,
    progress_stufftext: Vec<(f32, String)>,
    transmitted: Vec<usize>,
    error_writes: Vec<usize>,
    misc_hooks: usize,
}

impl ClientEffects for Rec {
    fn start_sound(&mut self, _pkt: &SoundPacket, ambient: bool, sentence: Option<&str>) {
        self.sounds.push((ambient, sentence.map(|s| s.to_string())));
    }
    fn restore_sound(&mut self, _pkt: &RestoreSoundPacket, sentence: Option<&str>) {
        self.restores += 1;
        self.sounds.push((false, sentence.map(|s| s.to_string())));
    }
    fn alloc_static_particle(&mut self, _pkt: &ParticlePacket) {
        self.static_particles += 1;
    }
    fn run_particle_effect(&mut self, _pkt: &ParticlePacket) {
        self.particle_effects += 1;
    }
    fn add_static_entity(&mut self, _ent: &StaticEntity) {
        self.statics += 1;
    }
    fn fire_custom_decal(&mut self, _d: &StaticDecal) {
        self.misc_hooks += 1;
    }
    fn fade_client_volume(&mut self, _f: &SoundFade) {
        self.misc_hooks += 1;
    }
    fn server_data_received(&mut self, _sd: &ServerData) {
        self.server_data += 1;
    }
    fn set_light_style(&mut self, _l: &LightStyle) {
        self.misc_hooks += 1;
    }
    fn baseline_body<R: MsgRead>(&mut self, _r: &mut R, newnum: i32) {
        self.baselines.push(newnum);
    }
    fn client_data_body<R: MsgRead>(&mut self, _r: &mut R, delta: Option<u8>) {
        self.clientdata.push(delta);
    }
    fn movevars_body<R: MsgRead>(&mut self, _r: &mut R) {
        self.movevars += 1;
    }
    fn link_user_message(&mut self, _reg: &UserMessageRegistration) {
        self.misc_hooks += 1;
    }
    fn update_userinfo(&mut self, u: &UserInfoUpdate) {
        self.userinfos.push(u.active);
    }
    fn register_model(&mut self, _e: &PrecacheEntry) {
        self.misc_hooks += 1;
    }
    fn register_sound(&mut self, _e: &PrecacheEntry) {
        self.misc_hooks += 1;
    }
    fn set_event_index(&mut self, _e: &PrecacheEntry) {
        self.misc_hooks += 1;
    }
    fn set_player_ping(&mut self, e: &PingEntry) {
        self.pings.push(e.slot);
    }
    fn set_server_info(&mut self, _e: &ServerInfoEntry) {
        self.misc_hooks += 1;
    }
    fn check_res_file(&mut self, path: &str) -> bool {
        self.checked.push(path.to_string());
        self.counted.iter().any(|p| p == path)
    }
    fn send_continue_loading(&mut self) {
        self.continue_loading += 1;
    }
    fn director_message(&mut self, _bytes: &[u8]) {
        self.misc_hooks += 1;
    }
    fn studio_decal_shoot(&mut self, _d: &StudioDecal) {
        self.misc_hooks += 1;
    }
    fn mark_frame_choked(&mut self, seq: i32) {
        self.choked.push(seq);
    }
    fn parse_packet_entities(&mut self, delta: bool) -> usize {
        self.packet_entities.push(delta);
        if delta {
            7
        } else {
            3
        }
    }
    fn parse_temp_entity(&mut self) {
        self.temp_entities += 1;
    }
    fn parse_event(&mut self) {
        self.events += 1;
    }
    fn parse_reliable_event(&mut self) {
        self.reliable_events += 1;
    }
    fn parse_delta_table(&mut self) {
        self.delta_tables += 1;
    }
    fn call_user_message(&mut self, _m: &ParsedUserMessage) -> i32 {
        self.user_calls += 1;
        1
    }
    fn user_message_not_hooked(&mut self, _m: &ParsedUserMessage) {
        self.not_hooked += 1;
    }
    fn add_filter_text(&mut self, s: &str) {
        self.filter_text.push(s.to_string());
    }
    fn connection_progress_precache(&mut self) {
        self.progress_precache += 1;
    }
    fn connection_progress_stufftext(&mut self, percent: f32, description: &str) {
        self.progress_stufftext.push((percent, description.to_string()));
    }
    fn transmit_reply(&mut self, bytes: &[u8]) {
        self.transmitted.push(bytes.len());
    }
    fn write_error_buffer(&mut self, bytes: &[u8]) {
        self.error_writes.push(bytes.len());
    }
}

fn sound_pkt(flags: i32, sound: i32) -> SoundPacket {
    SoundPacket {
        flags,
        sound,
        chan: 0,
        volume: VOL_NORM,
        attn: ATTN_NONE,
        pitch: PITCH_NORM,
        entnum: 0,
        pos: [0.0; 3],
    }
}

#[test]
fn apply_sound_sentence_and_ambient_dispatch() {
    let mut rec = Rec::default();
    let sentence = sound_pkt(SND_SENTENCE, 7);
    assert_eq!(sound_sentence_name(&sentence), Some("!7".to_string()));
    apply_sound_packet_with(&mut rec, &sentence, false);
    apply_sound_packet_with(&mut rec, &sound_pkt(0, 7), true);
    assert_eq!(rec.sounds, vec![(false, Some("!7".to_string())), (true, None)]);

    let restore = RestoreSoundPacket {
        base: sound_pkt(SND_SENTENCE, 3),
        word_index: 1,
        sample_pos: 0.0,
        forced_end: 0.0,
    };
    apply_restore_sound_packet_with(&mut rec, &restore);
    assert_eq!(rec.restores, 1);
    assert_eq!(rec.sounds[2], (false, Some("!3".to_string())));
    // свободные формы на нейтральном эффекте не падают
    apply_sound_packet(&sentence, true);
    apply_restore_sound_packet(&restore);
}

#[test]
fn apply_particle_and_static_entity_branches() {
    let mut rec = Rec::default();
    let static_p = ParticlePacket { org: [0.0; 3], dir: [0.0; 3], count: 1, color: 5, life: 2.0 };
    let effect_p = ParticlePacket { count: 9, ..static_p.clone() };
    apply_particle_effect_with(&mut rec, &static_p);
    apply_particle_effect_with(&mut rec, &effect_p);
    assert_eq!((rec.static_particles, rec.particle_effects), (1, 1));

    let ent = StaticEntity {
        modelindex: 1,
        sequence: 0,
        frame: 0,
        colormap: 0,
        skin: 0,
        origin: [0.0; 3],
        angles: [0.0; 3],
        rendermode: K_RENDER_NORMAL,
        renderamt: None,
        rendercolor: None,
        renderfx: None,
    };
    assert!(apply_static_entity_with(&mut rec, &ent, MAX_STATIC_ENTITIES - 1));
    assert!(!apply_static_entity_with(&mut rec, &ent, MAX_STATIC_ENTITIES));
    assert_eq!(rec.statics, 1);
    apply_particle_effect(&static_p);
    assert!(apply_static_entity(&ent, 0));
    assert!(!apply_static_entity(&ent, MAX_STATIC_ENTITIES));
}

#[test]
fn apply_server_data_viewentity_and_misc_hooks() {
    let sd = ServerData {
        protocol: PROTOCOL_VERSION,
        servercount: 1,
        checksum: 0,
        playernum: 3,
        maxclients: 4,
        max_entities: 600,
        mapname: "m".into(),
        maptitle: String::new(),
        background: false,
        gamefolder: "valve".into(),
        features: 0,
    };
    assert_eq!(server_data_view_entity(&sd), 4);
    let mut rec = Rec::default();
    assert_eq!(apply_server_data_with(&mut rec, &sd), 4);
    assert_eq!(rec.server_data, 1);
    assert_eq!(apply_server_data(&sd), 4);

    apply_static_decal_with(&mut rec, &StaticDecal {
        origin: [0.0; 3], decal_index: 1, entity_index: 0, model_index: 0, flags: 0, scale: 1.0,
    });
    apply_sound_fade_with(&mut rec, &SoundFade {
        fade_percent: 1.0, hold_time: 2.0, fade_out_seconds: 3.0, fade_in_seconds: 4.0,
    });
    apply_light_style_with(&mut rec, &LightStyle {
        style: 1, pattern: "m".into(), value: 0.5,
    });
    apply_register_user_message_with(&mut rec, &UserMessageRegistration {
        svc_num: 64, size: -1, name: "M".into(),
    });
    let entry = PrecacheEntry { index: 1, path: "p".into() };
    apply_precache_model_with(&mut rec, &entry);
    apply_precache_sound_with(&mut rec, &entry);
    apply_precache_event_with(&mut rec, &entry);
    apply_server_info_with(&mut rec, &ServerInfoEntry { key: "k".into(), value: "v".into() });
    apply_director_with(&mut rec, &[1, 2, 3]);
    apply_studio_decal_with(&mut rec, &StudioDecal {
        pos: [0.0; 3], start: [0.0; 3], decal_index: 1, entity_index: 2, flags: 0,
        sequence: 0, frame: 0, blending: [0; 2], controller: [0; 4], model_index: 1,
        body: 0, skin: 0,
    });
    // decal, fade, lightstyle, link, model, sound, event, serverinfo, director, studio
    assert_eq!(rec.misc_hooks, 10);

    let active = UserInfoUpdate {
        slot: 1, active: true, userinfo: String::new(), name: "n".into(), model: String::new(),
        topcolor: 0, bottomcolor: 0,
    };
    let inactive = UserInfoUpdate { active: false, ..active.clone() };
    assert!(apply_update_userinfo_with(&mut rec, &active));
    assert!(!apply_update_userinfo_with(&mut rec, &inactive));
    assert_eq!(rec.userinfos, vec![true, false]);

    assert_eq!(send_cvar_value_reply_with(&mut rec, &[9, 0]), 2);
    apply_write_error_message_file_with(&mut rec, &[0; 11]);
    assert_eq!(rec.transmitted, vec![2]);
    assert_eq!(rec.error_writes, vec![11]);
    // свободные формы всех выше — без паники и с теми же нейтральными возвратами
    apply_director(&[1]);
    apply_write_error_message_file(&[0; 3]);
    assert_eq!(send_cvar_value_reply(&[1, 2, 3]), 3);
}

#[test]
fn apply_baseline_and_clientdata_headers_reach_hooks() {
    let mut rec = Rec::default();
    let mut bw = Bw::default();
    bw.word(5);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(apply_baseline_with(&mut rec, &mut r, 600), Ok(5));
    assert_eq!(rec.baselines, vec![5]);

    let mut bw = Bw::default();
    bw.word(600);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(
        apply_baseline_with(&mut rec, &mut r, 600),
        Err(ParseError::BaselineOutOfRange { newnum: 600, max_entities: 600 })
    );
    assert_eq!(rec.baselines, vec![5]);

    let mut bw = Bw::default();
    bw.one(true).byte(9);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(apply_client_data_with(&mut rec, &mut r), Some(9));
    let mut bw = Bw::default();
    bw.one(false);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(apply_client_data_with(&mut rec, &mut r), None);
    assert_eq!(rec.clientdata, vec![Some(9), None]);

    let mut bw = Bw::default();
    bw.word(5);
    let data = bw.done();
    let mut r = MsgReader::new(&data);
    assert_eq!(apply_baseline(&mut r, 600), Ok(5));
    apply_movevars_with(&mut rec, &mut r);
    apply_movevars(&mut r);
    assert_eq!(rec.movevars, 1);
}

#[test]
fn apply_pings_and_resource_list_paths_and_continue_loading() {
    let mut rec = Rec::default();
    let pings = vec![
        PingEntry { slot: 2, ping: 10, packet_loss: 0 },
        PingEntry { slot: 5, ping: 20, packet_loss: 1 },
    ];
    apply_update_pings_with(&mut rec, &pings);
    assert_eq!(rec.pings, vec![2, 5]);
    apply_update_pings(&pings);

    let list = ResourceList {
        rescount: 2,
        entries: vec![
            ResourceEntry { restype: T_SOUND, name: "a.wav".into() },
            ResourceEntry { restype: 1, name: "b.mdl".into() },
        ],
    };
    rec.counted = vec!["sound/a.wav".into()];
    assert_eq!(apply_resource_list_downloads_with(&mut rec, &list), 1);
    assert_eq!(rec.checked, vec!["sound/a.wav".to_string(), "b.mdl".to_string()]);
    assert_eq!(rec.continue_loading, 0);

    let mut rec2 = Rec::default();
    assert_eq!(apply_resource_list_downloads_with(&mut rec2, &list), 0);
    assert_eq!(rec2.continue_loading, 1);
    assert_eq!(apply_resource_list_downloads(&list), 0);
    assert!(!apply_checking_res_file("b.mdl"));
    assert!(!apply_checking_res_file_with(&mut rec2, "b.mdl"));
}

#[test]
fn apply_choke_count_sequences_and_minus3_skip() {
    assert_eq!(choke_marked_sequences(3, 10, 0), vec![9, 8, 7]);
    // граница окна: j > outgoing - CL_UPDATE_BACKUP (backup по умолчанию 16)
    let bounded = choke_marked_sequences(100, 10, 5);
    assert_eq!(bounded.len(), 20);
    assert_eq!(*bounded.first().unwrap(), 9);
    assert_eq!(*bounded.last().unwrap(), -10);
    // кадр с receivedtime == -3 пропускается, i не уменьшается
    assert_eq!(choke_marked_sequences_with(2, 10, 0, |j| j == 8), vec![9, 7]);

    let mut rec = Rec::default();
    assert_eq!(apply_choke_count_with(&mut rec, 3, 10, 0), vec![9, 8, 7]);
    assert_eq!(rec.choked, vec![9, 8, 7]);
    assert_eq!(apply_choke_count(3, 10, 0), vec![9, 8, 7]);
    assert!(choke_marked_sequences(0, 10, 0).is_empty());
}

#[test]
fn invoke_user_message_hooked_stub_and_empty() {
    let mut rec = Rec::default();
    let m = ParsedUserMessage {
        index: 0,
        name: "VarMsg".into(),
        svc_num: 64,
        payload: vec![1, 2],
    };
    assert_eq!(invoke_user_message_with(&mut rec, &m, true), 1);
    assert_eq!(invoke_user_message_with(&mut rec, &m, false), 1);
    assert_eq!((rec.user_calls, rec.not_hooked), (1, 1));
    let empty = ParsedUserMessage { name: String::new(), ..m.clone() };
    assert_eq!(invoke_user_message_with(&mut rec, &empty, true), 0);
    assert_eq!(invoke_user_message(&m, false), 1);
    assert_eq!(invoke_user_message(&empty, true), 0);
}

#[test]
fn apply_stuff_text_execution_tokens() {
    let mut rec = Rec::default();
    apply_stuff_text_execution_with(&mut rec, "precache");
    apply_stuff_text_execution_with(&mut rec, "cmd modellist");
    apply_stuff_text_execution_with(&mut rec, "cmd unknownstep");
    apply_stuff_text_execution_with(&mut rec, "say hello");
    assert_eq!(rec.progress_precache, 1);
    assert_eq!(rec.progress_stufftext, vec![(0.2, "Getting model list".to_string())]);
    assert_eq!(
        rec.filter_text,
        vec![
            "precache".to_string(),
            "cmd modellist".to_string(),
            "cmd unknownstep".to_string(),
            "say hello".to_string()
        ]
    );
    apply_stuff_text_execution("cmd baselines");
}

#[test]
fn apply_external_codecs_delegate_to_hooks() {
    let mut rec = Rec::default();
    assert_eq!(apply_packet_entities_with(&mut rec, true), 7);
    assert_eq!(apply_packet_entities_with(&mut rec, false), 3);
    assert_eq!(rec.packet_entities, vec![true, false]);
    apply_temp_entity_with(&mut rec);
    apply_event_with(&mut rec);
    apply_reliable_event_with(&mut rec);
    apply_delta_table_with(&mut rec);
    assert_eq!(
        (rec.temp_entities, rec.events, rec.reliable_events, rec.delta_tables),
        (1, 1, 1, 1)
    );
    // нейтральные свободные формы: playerbytes 0, остальные — no-op без паники
    assert_eq!(apply_packet_entities(true), 0);
    apply_temp_entity();
    apply_event();
    apply_reliable_event();
    apply_delta_table();
}
