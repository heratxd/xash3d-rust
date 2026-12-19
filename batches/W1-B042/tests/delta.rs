use std::mem::offset_of;
use w1_b042::*;

fn put_f32(buf: &mut [u8], off: usize, v: f32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
fn put_i32(buf: &mut [u8], off: usize, v: i32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
fn get_f32(buf: &[u8], off: usize) -> f32 {
    f32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}
fn get_i32(buf: &[u8], off: usize) -> i32 {
    i32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}
fn get_u32(buf: &[u8], off: usize) -> u32 {
    get_i32(buf, off) as u32
}
fn put_str(buf: &mut [u8], off: usize, s: &str) {
    let b = s.as_bytes();
    buf[off..off + b.len()].copy_from_slice(b);
    buf[off + b.len()] = 0;
}
fn get_str(buf: &[u8], off: usize) -> String {
    let mut end = off;
    while end < buf.len() && buf[end] != 0 {
        end += 1;
    }
    String::from_utf8_lossy(&buf[off..end]).into_owned()
}

/// Exact wire bytes for a usercmd delta:
///   [1][msec=20:8][1][forwardmove=12 signed:16][0]
/// = 1 | 20<<1 | 1<<9 | 12<<10 = 0x3229 -> LE bytes 29 32 00 00.
#[test]
fn usercmd_exact_bytes_and_roundtrip() {
    let script = b"usercmd_t none {\n\
        DEFINE_DELTA( msec, DT_BYTE, 8, 1.0 ),\n\
        DEFINE_DELTA( forwardmove, DT_FLOAT | DT_SIGNED, 16, 8.0 ),\n\
        DEFINE_DELTA( impulse, DT_BYTE, 8, 1.0 )\n\
    }";
    let mut st = DeltaState::new();
    st.Delta_Init(script, false).unwrap();

    let om = offset_of!(Usercmd, msec);
    let of = offset_of!(Usercmd, forwardmove);
    let oi = offset_of!(Usercmd, impulse);
    let mut from = vec![0u8; USERCMD_SIZE];
    let mut to = vec![0u8; USERCMD_SIZE];
    from[om] = 10;
    from[oi] = 7;
    to[om] = 20;
    to[oi] = 7;
    put_f32(&mut to, of, 1.5);

    let mut data = vec![0u8; 64];
    {
        let mut bf = Sizebuf::new(&mut data, None);
        st.MSG_WriteDeltaUsercmd(&mut bf, &from, &to);
        assert_eq!(bf.i_cur_bit, 27);
    }
    assert_eq!(&data[..4], &[0x29u8, 0x32, 0x00, 0x00]);

    let mut out = vec![0xAAu8; USERCMD_SIZE];
    let mut bf = Sizebuf::new(&mut data, None);
    st.MSG_ReadDeltaUsercmd(&mut bf, &from, &mut out);
    assert_eq!(out[om], 20);
    assert_eq!(get_f32(&out, of), 1.5);
    assert_eq!(out[oi], 7);
}

#[test]
fn movevars_defaults_roundtrip_and_rewind() {
    let mut st = DeltaState::new();
    st.Delta_Init(b"", false).unwrap();
    // built-in defaults: 31 fields, zmax 16 bits without large coord
    let mv = st.Delta_FindStruct("movevars_t").unwrap();
    assert_eq!(st.tables[mv].pFields.len(), 31);
    let zmax = st.tables[mv].pFields.iter().find(|f| f.name == "zmax").unwrap();
    assert_eq!(zmax.bits, 16);

    let from = vec![0u8; MOVE_VARS_SIZE];
    let mut to = vec![0u8; MOVE_VARS_SIZE];
    put_f32(&mut to, offset_of!(Movevars, gravity), 800.0);
    put_f32(&mut to, offset_of!(Movevars, waveHeight), 0.5);
    put_f32(&mut to, offset_of!(Movevars, skyangle), 90.0);
    put_i32(&mut to, offset_of!(Movevars, footsteps), 1);
    put_i32(&mut to, offset_of!(Movevars, fog_settings), 0x12345678);
    put_str(&mut to, offset_of!(Movevars, skyName), "desert");

    let mut data = vec![0u8; 4096];
    let mut bf = Sizebuf::new(&mut data, None);
    assert!(st.MSG_WriteDeltaMovevars(&mut bf, &from, &to));
    assert_eq!(bf.BF_GetData()[0], svc_deltamovevars); // 44, byte-aligned at start
    bf.BF_SeekToBit(8); // dispatcher consumed the svc byte (as in cl_parse)
    let mut out = vec![0xAAu8; MOVE_VARS_SIZE];
    st.MSG_ReadDeltaMovevars(&mut bf, &from, &mut out);
    assert_eq!(get_f32(&out, offset_of!(Movevars, gravity)), 800.0);
    // C quirk: waveHeight has multiplier 16 but post_multiplier 8 on read,
    // so 0.5 (8/16) comes back as 8 * (1/16) * 8 = 4.0.
    assert_eq!(get_f32(&out, offset_of!(Movevars, waveHeight)), 4.0);
    assert_eq!(get_f32(&out, offset_of!(Movevars, skyangle)), 90.0);
    assert_eq!(get_i32(&out, offset_of!(Movevars, footsteps)), 1);
    assert_eq!(get_u32(&out, offset_of!(Movevars, fog_settings)), 0x12345678);
    assert_eq!(get_str(&out, offset_of!(Movevars, skyName)), "desert");

    // no changes -> message rewound, returns false
    let mut data2 = vec![0u8; 64];
    let mut bf2 = Sizebuf::new(&mut data2, None);
    assert!(!st.MSG_WriteDeltaMovevars(&mut bf2, &from, &from));
    assert_eq!(bf2.i_cur_bit, 0);

    // large-coord variant: zmax 18 bits
    let mut st2 = DeltaState::new();
    st2.Delta_Init(b"", true).unwrap();
    let mv2 = st2.Delta_FindStruct("movevars_t").unwrap();
    let zmax2 = st2.tables[mv2].pFields.iter().find(|f| f.name == "zmax").unwrap();
    assert_eq!(zmax2.bits, 18);
}

#[test]
fn movevars_string_percent_quirk() {
    // BF_ReadStringExt translates '%' -> '.' (C behaviour, kept faithfully).
    let mut st = DeltaState::new();
    st.Delta_Init(b"", false).unwrap();
    let from = vec![0u8; MOVE_VARS_SIZE];
    let mut to = vec![0u8; MOVE_VARS_SIZE];
    put_str(&mut to, offset_of!(Movevars, skyName), "a%b");
    let mut data = vec![0u8; 1024];
    let mut bf = Sizebuf::new(&mut data, None);
    assert!(st.MSG_WriteDeltaMovevars(&mut bf, &from, &to));
    bf.BF_SeekToBit(8);
    let mut out = vec![0u8; MOVE_VARS_SIZE];
    st.MSG_ReadDeltaMovevars(&mut bf, &from, &mut out);
    assert_eq!(get_str(&out, offset_of!(Movevars, skyName)), "a.b");
}

#[test]
fn weapondata_timewindow_big_and_rewind() {
    let script = b"weapon_data_t none {\
        DEFINE_DELTA( m_iClip, DT_SHORT, 12, 1.0 ),\
        DEFINE_DELTA( m_flNextPrimaryAttack, DT_TIMEWINDOW_BIG, 16, 100.0 ) }";
    let mut st = DeltaState::new();
    st.Delta_Init(script, false).unwrap();
    let oc = offset_of!(WeaponData, m_iClip);
    let oa = offset_of!(WeaponData, m_flNextPrimaryAttack);
    let from = vec![0u8; WEAPON_DATA_SIZE];
    let mut to = vec![0u8; WEAPON_DATA_SIZE];
    put_i32(&mut to, oc, 30);
    put_f32(&mut to, oa, 9.5);

    let mut data = vec![0u8; 256];
    let mut bf = Sizebuf::new(&mut data, None);
    st.MSG_WriteWeaponData(&mut bf, &from, &to, 10.0, 3);
    assert_eq!(bf.i_cur_bit, 1 + 5 + (1 + 12) + (1 + 16));
    bf.BF_SeekToBit(0);
    assert_eq!(bf.BF_ReadOneBit(), 1);
    assert_eq!(bf.BF_ReadUBitLong(MAX_WEAPON_BITS), 3);
    let mut out = vec![0xAAu8; WEAPON_DATA_SIZE];
    st.MSG_ReadWeaponData(&mut bf, &from, &mut out, 10.0);
    assert_eq!(get_i32(&out, oc), 30);
    // C quirk: write encodes |(timebase - value) * mul| = 50, read reconstructs
    // timebase + 50/100 = 10.5 (not 9.5).
    assert_eq!(get_f32(&out, oa), 10.5);

    // unchanged -> rewound to the start (header killed too)
    let mut data2 = vec![0u8; 64];
    let mut bf2 = Sizebuf::new(&mut data2, None);
    st.MSG_WriteWeaponData(&mut bf2, &from, &from, 10.0, 3);
    assert_eq!(bf2.i_cur_bit, 0);
}

#[test]
fn clientdata_timewindow_8_and_float_trunc() {
    let script = b"clientdata_t none {\
        DEFINE_DELTA( health, DT_FLOAT, 16, 1.0 ),\
        DEFINE_DELTA( m_flNextAttack, DT_TIMEWINDOW_8, 16, 1.0 ) }";
    let mut st = DeltaState::new();
    st.Delta_Init(script, false).unwrap();
    let oh = offset_of!(Clientdata, health);
    let oa = offset_of!(Clientdata, m_flNextAttack);
    let mut from = vec![0u8; CLIENTDATA_SIZE];
    let mut to = vec![0u8; CLIENTDATA_SIZE];
    put_f32(&mut from, oh, 50.0);
    put_f32(&mut from, oa, 8.0);
    put_f32(&mut to, oh, 75.5); // DT_FLOAT 16 bits mul 1.0: (int)75.5 = 75
    put_f32(&mut to, oa, 9.0);

    let mut data = vec![0u8; 256];
    let mut bf = Sizebuf::new(&mut data, None);
    st.MSG_WriteClientData(&mut bf, &from, &to, 10.0);
    bf.BF_SeekToBit(0);
    let mut out = vec![0xAAu8; CLIENTDATA_SIZE];
    st.MSG_ReadClientData(&mut bf, &from, &mut out, 10.0);
    assert_eq!(get_f32(&out, oh), 75.0);
    // write: qrint(1000)-qrint(900)=100; read: (int)(100*0.01f)=1 -> 10.0+1.0
    assert_eq!(get_f32(&out, oa), 11.0);
}

#[test]
fn event_velocity_auto_added() {
    let script = b"event_t none {\
        DEFINE_DELTA( flags, DT_INTEGER, 16, 1.0 ),\
        DEFINE_DELTA( origin[0], DT_FLOAT | DT_SIGNED, 16, 8.0 ) }";
    let mut st = DeltaState::new();
    st.Delta_Init(script, false).unwrap();
    let ev = st.Delta_FindStruct("event_t").unwrap();
    // 2 script fields + 3 auto-added velocity fields (Delta_InitFields tail)
    assert_eq!(st.tables[ev].pFields.len(), 5);
    assert_eq!(st.tables[ev].pFields[2].name, "velocity[0]");

    let of = offset_of!(EventArgs, flags);
    let oo = offset_of!(EventArgs, origin);
    let ov = offset_of!(EventArgs, velocity);
    let mut from = vec![0u8; EVENT_ARGS_SIZE];
    let mut to = vec![0u8; EVENT_ARGS_SIZE];
    put_f32(&mut from, ov, 3.0);
    put_f32(&mut to, ov, 3.0);
    put_i32(&mut to, of, 5);
    put_f32(&mut to, oo, 2.5);

    let mut data = vec![0u8; 256];
    let mut bf = Sizebuf::new(&mut data, None);
    st.MSG_WriteDeltaEvent(&mut bf, &from, &to);
    bf.BF_SeekToBit(0);
    let mut out = vec![0xAAu8; EVENT_ARGS_SIZE];
    st.MSG_ReadDeltaEvent(&mut bf, &from, &mut out);
    assert_eq!(get_i32(&out, of), 5);
    assert_eq!(get_f32(&out, oo), 2.5);
    assert_eq!(get_f32(&out, ov), 3.0); // unchanged, copied from `from`
}

const ENT_SCRIPT: &[u8] = b"\
entity_state_t none { DEFINE_DELTA( origin[0], DT_FLOAT | DT_SIGNED, 16, 8.0 ), DEFINE_DELTA( health, DT_INTEGER | DT_SIGNED, 16, 1.0 ), DEFINE_DELTA( modelindex, DT_SHORT, 12, 1.0 ) }\n\
entity_state_player_t none { DEFINE_DELTA( origin[0], DT_FLOAT | DT_SIGNED, 16, 8.0 ), DEFINE_DELTA( health, DT_INTEGER | DT_SIGNED, 16, 1.0 ) }\n\
custom_entity_state_t none { DEFINE_DELTA( origin[0], DT_FLOAT | DT_SIGNED, 16, 8.0 ), DEFINE_DELTA( renderamt, DT_INTEGER, 16, 1.0 ) }\n";

fn ent_state(type_: i32, number: i32, origin0: f32, health: i32, modelindex: i32, renderamt: i32) -> Vec<u8> {
    let mut b = vec![0u8; ENTITY_STATE_SIZE];
    put_i32(&mut b, offset_of!(EntityState, entityType), type_);
    put_i32(&mut b, offset_of!(EntityState, number), number);
    put_f32(&mut b, offset_of!(EntityState, origin), origin0);
    put_i32(&mut b, offset_of!(EntityState, health), health);
    put_i32(&mut b, offset_of!(EntityState, modelindex), modelindex);
    put_i32(&mut b, offset_of!(EntityState, renderamt), renderamt);
    b
}

#[test]
fn delta_entity_normal_beam_and_remove() {
    let mut st = DeltaState::new();
    st.Delta_Init(ENT_SCRIPT, false).unwrap();
    let oo = offset_of!(EntityState, origin);
    let oh = offset_of!(EntityState, health);
    let omi = offset_of!(EntityState, modelindex);
    let ora = offset_of!(EntityState, renderamt);
    let oty = offset_of!(EntityState, entityType);
    let onu = offset_of!(EntityState, number);

    // normal entity, same type (1)
    let from = ent_state(ENTITY_NORMAL, 5, 0.0, 100, 1, 0);
    let to = ent_state(ENTITY_NORMAL, 5, 1.25, 42, 300, 0);
    let mut data = vec![0u8; 1024];
    let mut bf = Sizebuf::new(&mut data, None);
    st.MSG_WriteDeltaEntity(Some(&from), Some(&to), &mut bf, false, false, 0.0, 1024);
    bf.BF_SeekToBit(16); // entity number word consumed by packetentities reader
    let mut out = vec![0xAAu8; ENTITY_STATE_SIZE];
    assert!(st.MSG_ReadDeltaEntity(&mut bf, &from, &mut out, 5, false, 0.0, 1024));
    assert_eq!(get_i32(&out, onu), 5);
    assert_eq!(get_i32(&out, oty), ENTITY_NORMAL);
    assert_eq!(get_f32(&out, oo), 1.25);
    assert_eq!(get_i32(&out, oh), 42);
    assert_eq!(get_i32(&out, omi), 300);

    // beam: type change 1 -> 2 selects custom_entity_state_t (renderamt, no health)
    let to_beam = ent_state(ENTITY_BEAM, 5, 2.0, 42, 300, 777);
    let mut data2 = vec![0u8; 1024];
    let mut bf2 = Sizebuf::new(&mut data2, None);
    st.MSG_WriteDeltaEntity(Some(&from), Some(&to_beam), &mut bf2, false, false, 0.0, 1024);
    bf2.BF_SeekToBit(16);
    let mut out2 = vec![0xAAu8; ENTITY_STATE_SIZE];
    assert!(st.MSG_ReadDeltaEntity(&mut bf2, &from, &mut out2, 5, false, 0.0, 1024));
    assert_eq!(get_i32(&out2, oty), ENTITY_BEAM);
    assert_eq!(get_f32(&out2, oo), 2.0);
    assert_eq!(get_i32(&out2, ora), 777);
    assert_eq!(get_i32(&out2, oh), 100); // not in custom table: copied from `from`

    // unchanged + !force -> rewound
    let mut data3 = vec![0u8; 64];
    let mut bf3 = Sizebuf::new(&mut data3, None);
    st.MSG_WriteDeltaEntity(Some(&from), Some(&from), &mut bf3, false, false, 0.0, 1024);
    assert_eq!(bf3.i_cur_bit, 0);
    // unchanged + force -> header kept: word16 + alive2 + typechange1 + 3 zero bits = 22
    let mut data4 = vec![0u8; 64];
    let mut bf4 = Sizebuf::new(&mut data4, None);
    st.MSG_WriteDeltaEntity(Some(&from), Some(&from), &mut bf4, true, false, 0.0, 1024);
    assert_eq!(bf4.i_cur_bit, 22);

    // remove, force=true -> type 2: zeroed, number = -1, returns false
    let mut data5 = vec![0u8; 64];
    let mut bf5 = Sizebuf::new(&mut data5, None);
    st.MSG_WriteDeltaEntity(Some(&from), None, &mut bf5, true, false, 0.0, 1024);
    assert_eq!(bf5.i_cur_bit, 18);
    bf5.BF_SeekToBit(16);
    let mut out5 = vec![0xAAu8; ENTITY_STATE_SIZE];
    assert!(!st.MSG_ReadDeltaEntity(&mut bf5, &from, &mut out5, 5, false, 0.0, 1024));
    assert_eq!(get_i32(&out5, onu), -1);
    assert_eq!(get_i32(&out5, oh), 0);

    // remove, force=false -> type 1: zeroed, number = 0, returns false
    let mut data6 = vec![0u8; 64];
    let mut bf6 = Sizebuf::new(&mut data6, None);
    st.MSG_WriteDeltaEntity(Some(&from), None, &mut bf6, false, false, 0.0, 1024);
    bf6.BF_SeekToBit(16);
    let mut out6 = vec![0xAAu8; ENTITY_STATE_SIZE];
    assert!(!st.MSG_ReadDeltaEntity(&mut bf6, &from, &mut out6, 5, false, 0.0, 1024));
    assert_eq!(get_i32(&out6, onu), 0);

    // bad number on write: nothing emitted
    let bad = ent_state(ENTITY_NORMAL, 2000, 1.0, 1, 1, 0);
    let mut data7 = vec![0u8; 64];
    let mut bf7 = Sizebuf::new(&mut data7, None);
    st.MSG_WriteDeltaEntity(Some(&from), Some(&bad), &mut bf7, false, false, 0.0, 1024);
    assert_eq!(bf7.i_cur_bit, 0);

    // bad number on read: false, `to` untouched
    let mut out8 = vec![0xAAu8; ENTITY_STATE_SIZE];
    let mut bf8 = Sizebuf::new(&mut data7, None);
    assert!(!st.MSG_ReadDeltaEntity(&mut bf8, &from, &mut out8, 2000, false, 0.0, 1024));
    assert_eq!(out8[onu], 0xAA);
}

#[test]
fn table_field_sync_roundtrip() {
    let script = b"usercmd_t none { DEFINE_DELTA( msec, DT_BYTE, 8, 1.0 ) }";
    let mut st = DeltaState::new();
    st.Delta_Init(script, false).unwrap();
    let uc = st.Delta_FindStruct("usercmd_t").unwrap() as i32;
    assert_eq!(uc, 2); // dt_info order: event, movevars, usercmd, ...

    let field = DeltaField {
        name: "msec",
        offset: offset_of!(Usercmd, msec) as i32,
        size: 1,
        flags: DT_BYTE | DT_SIGNED,
        multiplier: 2.5,
        post_multiplier: 3.5,
        bits: 8,
        bInactive: false,
    };
    let mut data = vec![0u8; 256];
    {
        let mut bf = Sizebuf::new(&mut data, None);
        st.Delta_WriteTableField(&mut bf, uc, &field);
    }
    assert_eq!(data[0], svc_deltatable);

    // fresh client state (delta_init = false): field gets added
    let mut client = DeltaState::new();
    {
        let mut bf = Sizebuf::new(&mut data, None);
        bf.BF_SeekToBit(8); // svc byte consumed by dispatcher
        client.Delta_ParseTableField(&mut bf).unwrap();
    }
    let uc2 = client.Delta_FindStruct("usercmd_t").unwrap();
    assert_eq!(client.tables[uc2].pFields.len(), 1);
    let f = &client.tables[uc2].pFields[0];
    assert_eq!(f.name, "msec");
    assert_eq!(f.flags, DT_BYTE | DT_SIGNED);
    assert_eq!(f.bits, 8);
    assert_eq!(f.multiplier, 2.5);
    assert_eq!(f.post_multiplier, 3.5);
    assert_eq!(f.offset, offset_of!(Usercmd, msec) as i32);

    // already-initialized side (delta_init = true): parsed but NOT added again
    let before = st.tables[uc as usize].pFields.len();
    {
        let mut bf = Sizebuf::new(&mut data, None);
        bf.BF_SeekToBit(8);
        st.Delta_ParseTableField(&mut bf).unwrap();
    }
    assert_eq!(st.tables[uc as usize].pFields.len(), before);

    // wrong nameIndex -> Err (C Host_Error)
    let mut bad = vec![0u8; 64];
    {
        let mut bf = Sizebuf::new(&mut bad, None);
        bf.BF_WriteByte(svc_deltatable as i32);
        bf.BF_WriteUBitLong(2, 4);
        bf.BF_WriteUBitLong(200, 8); // > 16 cmd_fields
        bf.BF_WriteUBitLong(0, 10);
        bf.BF_WriteUBitLong(0, 5);
        bf.BF_WriteOneBit(0);
        bf.BF_WriteOneBit(0);
    }
    let mut client2 = DeltaState::new();
    let mut bf = Sizebuf::new(&mut bad, None);
    bf.BF_SeekToBit(8);
    let err = client2.Delta_ParseTableField(&mut bf).unwrap_err();
    assert!(err.contains("wrong nameIndex"), "err={}", err);
}

fn unset_health(fields: &mut [DeltaField], _from: &[u8], _to: &[u8]) {
    Delta_UnsetField(fields, "health");
}

#[test]
fn custom_encoder_and_script_parse() {
    let script = b"entity_state_t gamedll MyEnc {\
        DEFINE_DELTA( health, DT_INTEGER | DT_SIGNED, 16, 1.0 ),\
        DEFINE_DELTA_POST( origin[0], DT_FLOAT | DT_SIGNED, 16, 8.0, 2.0 ) }";
    let mut st = DeltaState::new();
    st.Delta_Init(script, false).unwrap();
    let et = st.Delta_FindStruct("entity_state_t").unwrap();
    assert_eq!(st.tables[et].customEncode, CUSTOM_SERVER_ENCODE);
    assert_eq!(st.tables[et].func_name_str(), "MyEnc");
    assert_eq!(st.tables[et].pFields[1].post_multiplier, 2.0);

    assert!(st.Delta_AddEncoder("MyEnc", unset_health));
    assert!(!st.Delta_AddEncoder("no_such_encoder", unset_health));

    let oo = offset_of!(EntityState, origin);
    let oh = offset_of!(EntityState, health);
    let from = ent_state(ENTITY_NORMAL, 5, 0.0, 100, 1, 0);
    let mut to = ent_state(ENTITY_NORMAL, 5, 0.0, 42, 1, 0);
    put_f32(&mut to, oo, 1.0);

    let mut data = vec![0u8; 1024];
    let mut bf = Sizebuf::new(&mut data, None);
    st.MSG_WriteDeltaEntity(Some(&from), Some(&to), &mut bf, false, false, 0.0, 1024);
    bf.BF_SeekToBit(16);
    let mut out = vec![0xAAu8; ENTITY_STATE_SIZE];
    assert!(st.MSG_ReadDeltaEntity(&mut bf, &from, &mut out, 5, false, 0.0, 1024));
    // health was unset by the custom encoder: never transmitted, stays 100
    assert_eq!(get_i32(&out, oh), 100);
    // origin[0]: write 1.0*8=8; read 8*(1/8)*post(2.0) = 2.0 (DEFINE_DELTA_POST)
    assert_eq!(get_f32(&out, oo), 2.0);
}

#[test]
fn add_field_and_find_helpers() {
    let mut st = DeltaState::new();
    assert!(st.Delta_AddField("usercmd_t", "msec", DT_BYTE, 8, 1.0, 1.0));
    assert!(!st.Delta_AddField("usercmd_t", "msec", DT_BYTE, 8, 1.0, 1.0)); // duplicate
    assert!(!st.Delta_AddField("usercmd_t", "nope", DT_BYTE, 8, 1.0, 1.0)); // unknown info
    assert!(!st.Delta_AddField("no_such_t", "msec", DT_BYTE, 8, 1.0, 1.0));
    let uc = st.Delta_FindStruct("usercmd_t").unwrap();
    assert_eq!(Delta_FindField(&st.tables[uc].pFields, "msec"), 0);
    assert_eq!(Delta_FindField(&st.tables[uc].pFields, "buttons"), -1);
    // struct lookup by encoder name / by field slice
    assert_eq!(st.Delta_FindStructByDelta(&st.tables[uc].pFields), Some(uc));

    // malformed scripts -> Err (C Sys_Error)
    let mut st2 = DeltaState::new();
    assert!(st2.Delta_InitFields(b"bogus_t none { }").is_err());
    let mut st3 = DeltaState::new();
    assert!(st3.Delta_InitFields(b"usercmd_t none DEFINE_DELTA( msec, DT_BYTE, 8, 1.0 )").is_err());
}

#[test]
fn delta_load_file_reads_script_and_missing_is_neutral() {
    // real std::fs read -> existing Delta_Init structures (C FS_LoadFile("delta.lst"))
    let dir = std::env::temp_dir();
    let path = dir.join(format!("w1_b042_delta_{}.lst", std::process::id()));
    let script = b"usercmd_t none { DEFINE_DELTA( msec, DT_BYTE, 8, 1.0 ) }";
    std::fs::write(&path, script).unwrap();
    let p = path.to_str().unwrap();

    assert_eq!(delta_load_file(p).unwrap(), script);
    assert_eq!(delta_load_file_stub(p), script); // legacy infallible wrapper, same read

    let mut st = DeltaState::new();
    st.Delta_InitFromFile(p, false).unwrap();
    let uc = st.Delta_FindStruct("usercmd_t").unwrap();
    assert_eq!(st.tables[uc].pFields.len(), 1);
    assert_eq!(st.tables[uc].pFields[0].name, "msec");

    let _ = std::fs::remove_file(&path);

    // missing file: Err (C Sys_Error) / empty Vec from the stub — no panic anywhere
    let missing = dir.join(format!("w1_b042_delta_missing_{}.lst", std::process::id()));
    let mp = missing.to_str().unwrap();
    let err = delta_load_file(mp).unwrap_err();
    assert!(err.contains("DELTA_Load: couldn't load file"), "err={}", err);
    assert!(delta_load_file_stub(mp).is_empty());
    let mut st2 = DeltaState::new();
    assert!(st2.Delta_InitFromFile(mp, false).is_err());
}
