//! DELTA.LST (W2-B064): живой парсинг реального игрового `delta.lst`
//! (CS16) через `parse_delta_lst`. Skip без файла (искать: DELTA_LST,
//! CS16_DIR/cstrike/delta.lst, CS16_DIR/delta.lst, известные пути).

use w2_b064::{
    builtin_delta_fields, delta_fields_with_lst, delta_read_field, delta_write_field,
    parse_delta_lst, BitBuf, BitReader, UserCmd, CUSTOM_SERVER_ENCODE, DT_FLOAT, DT_SIGNED,
};

fn delta_lst_candidates() -> Vec<std::path::PathBuf> {
    let mut v = Vec::new();
    if let Ok(p) = std::env::var("DELTA_LST") {
        if !p.is_empty() {
            v.push(std::path::PathBuf::from(p));
        }
    }
    if let Ok(p) = std::env::var("CS16_DIR") {
        if !p.is_empty() {
            let base = std::path::PathBuf::from(p);
            v.push(base.join("cstrike/delta.lst"));
            v.push(base.join("delta.lst"));
        }
    }
    v.push(std::path::PathBuf::from("/home/heratxd/Games/cs16/cstrike/delta.lst"));
    v.push(std::path::PathBuf::from("/home/heratxd/cs16base/cstrike/delta.lst"));
    v
}

#[test]
fn delta_lst_live_cs16_parse_and_roundtrip() {
    let Some(path) = delta_lst_candidates().into_iter().find(|p| p.exists()) else {
        eprintln!("SKIP: delta.lst not found (set CS16_DIR/DELTA_LST)");
        return;
    };
    let text = std::fs::read_to_string(&path).expect("read delta.lst");
    let tables = parse_delta_lst(&text).expect("parse real delta.lst");
    for t in &tables {
        eprintln!("table {} {} {} fields={}", t.name, t.encode_dll, t.encode_func, t.fields.len());
    }
    let get = |n: &str| tables.iter().find(|t| t.name == n).expect(n);

    let uc = get("usercmd_t");
    assert_eq!(uc.encode_dll, "none");
    assert_eq!(uc.fields.len(), 15);
    assert_eq!(uc.fields[0].name, "lerp_msec");
    assert_eq!(uc.fields[0].bits, 9);

    let ent = get("entity_state_t");
    assert_eq!(ent.encode_dll, "gamedll");
    assert_eq!(ent.encode_func, "Entity_Encode");
    assert_eq!(ent.custom_encode, CUSTOM_SERVER_ENCODE);
    let origin0 = ent.fields.iter().find(|f| f.name == "origin[0]").unwrap();
    assert_eq!(origin0.flags, DT_FLOAT | DT_SIGNED);
    assert_eq!(origin0.bits, 16);
    assert_eq!(origin0.multiplier, 8.0);

    let cust = get("custom_entity_state_t");
    let scale = cust.fields.iter().find(|f| f.name == "scale").unwrap();
    assert_eq!(scale.post_multiplier, 0.1); // DEFINE_DELTA_POST
    let animtime = cust.fields.iter().find(|f| f.name == "animtime").unwrap();
    assert_eq!(animtime.post_multiplier, 0.1);

    // event_t: 14 полей из файла + 3 автодобавленных velocity (Delta_InitFields)
    let ev = get("event_t");
    assert_eq!(ev.fields.len(), 17);
    assert_eq!(ev.fields[14].name, "velocity[0]");
    assert_eq!(ev.fields[16].name, "velocity[2]");
    assert_eq!(ev.fields[14].flags, DT_FLOAT | DT_SIGNED);

    // movevars_t в CS-delta.lst нет -> builtin fallback (C Delta_Init)
    assert!(tables.iter().all(|t| t.name != "movevars_t"));
    let mv = delta_fields_with_lst("movevars_t", &tables, false);
    assert_eq!(mv.len(), builtin_delta_fields("movevars_t", false).len());

    // roundtrip по реальной таблице usercmd_t
    let fields = delta_fields_with_lst("usercmd_t", &tables, false);
    assert_eq!(fields.len(), 15);
    let from = UserCmd::default();
    let mut to = UserCmd::default();
    to.lerp_msec = 42;
    to.msec = 20;
    to.viewangles = [0.0, 90.0, 0.0];
    to.buttons = 1 | (1 << 9);
    to.forwardmove = 100.0; // 12 бит, mult 1.0 в CS-таблице
    to.sidemove = -100.0;
    to.impact_position = [1.5, 2.0, 3.0]; // mult 8.0, точно на 1/8
    let fb = w2_b064::usercmd_to_bytes(&from);
    let tb = w2_b064::usercmd_to_bytes(&to);
    let mut buf = BitBuf::new();
    for f in &fields {
        delta_write_field(&mut buf, f, &fb, &tb, 0.0);
    }
    let mut r = BitReader::new(buf.data.clone());
    let mut outb = fb.clone();
    for f in &fields {
        delta_read_field(&mut r, f, &fb, &mut outb, 0.0);
    }
    let out = w2_b064::usercmd_from_bytes(&outb);
    assert_eq!(out.lerp_msec, 42);
    assert_eq!(out.msec, 20);
    assert!((out.viewangles[1] - 90.0).abs() < 0.01, "{}", out.viewangles[1]);
    assert_eq!(out.buttons, 1 | (1 << 9));
    assert_eq!(out.forwardmove, 100.0);
    assert_eq!(out.sidemove, -100.0);
    assert_eq!(out.impact_position, [1.5, 2.0, 3.0]);
    eprintln!("live delta.lst ok: {} tables from {:?}", tables.len(), path);
}
