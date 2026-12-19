use std::mem::{offset_of, size_of};

use w1_b004::*;

// Ожидаемые размеры/offset'ы — x86_64 C (`gcc -std=c11`, sizeof/offsetof
// по реплике заголовков), НЕ придуманные из Rust.

#[test]
fn base_type_sizes() {
    assert_eq!(size_of::<byte>(), 1);
    assert_eq!(size_of::<vec_t>(), 4);
    assert_eq!(size_of::<vec3_t>(), 12);
    // enum {false,true} / int в C++ — 4 байта, не bool!
    assert_eq!(size_of::<qboolean>(), 4);
    assert_eq!(size_of::<color24>(), 3);
    assert_eq!(size_of::<colorVec>(), 16);
}

#[test]
fn struct_sizes_match_c() {
    assert_eq!(size_of::<efrag_t>(), 32);
    assert_eq!(size_of::<mouth_t>(), 8);
    assert_eq!(size_of::<latchedvars_t>(), 52);
    assert_eq!(size_of::<position_history_t>(), 28);
    assert_eq!(size_of::<entity_state_t>(), 340);
    assert_eq!(size_of::<cl_entity_t>(), 3016);
    // Алиасы C-tag'ов — те же типы.
    assert_eq!(size_of::<efrag_s>(), 32);
    assert_eq!(size_of::<entity_state_s>(), 340);
    assert_eq!(size_of::<cl_entity_s>(), 3016);
}

#[test]
fn entity_state_offsets_match_c() {
    assert_eq!(offset_of!(entity_state_t, entityType), 0);
    assert_eq!(offset_of!(entity_state_t, msg_time), 8);
    assert_eq!(offset_of!(entity_state_t, skin), 56);
    assert_eq!(offset_of!(entity_state_t, eflags), 68);
    assert_eq!(offset_of!(entity_state_t, rendercolor), 80);
    assert_eq!(offset_of!(entity_state_t, controller), 104);
    assert_eq!(offset_of!(entity_state_t, spectator), 176);
    assert_eq!(offset_of!(entity_state_t, vuser4), 328);
}

#[test]
fn small_struct_offsets_match_c() {
    assert_eq!(offset_of!(efrag_t, leaf), 0);
    assert_eq!(offset_of!(efrag_t, entnext), 24);
    assert_eq!(offset_of!(mouth_t, sndavg), 4);
    assert_eq!(offset_of!(latchedvars_t, prevorigin), 12);
    assert_eq!(offset_of!(latchedvars_t, prevsequence), 36);
    assert_eq!(offset_of!(latchedvars_t, prevblending), 48);
    assert_eq!(offset_of!(position_history_t, origin), 4);
    assert_eq!(offset_of!(position_history_t, angles), 16);
}

#[test]
fn cl_entity_offsets_match_c() {
    assert_eq!(offset_of!(cl_entity_t, index), 0);
    assert_eq!(offset_of!(cl_entity_t, player), 4);
    assert_eq!(offset_of!(cl_entity_t, baseline), 8);
    assert_eq!(offset_of!(cl_entity_t, curstate), 688);
    assert_eq!(offset_of!(cl_entity_t, current_position), 1028);
    assert_eq!(offset_of!(cl_entity_t, ph), 1032);
    assert_eq!(offset_of!(cl_entity_t, mouth), 2824);
    assert_eq!(offset_of!(cl_entity_t, latched), 2832);
    assert_eq!(offset_of!(cl_entity_t, lastmove), 2884);
    assert_eq!(offset_of!(cl_entity_t, origin), 2888);
    assert_eq!(offset_of!(cl_entity_t, attachment), 2912);
    assert_eq!(offset_of!(cl_entity_t, trivial_accept), 2960);
    assert_eq!(offset_of!(cl_entity_t, model), 2968);
    assert_eq!(offset_of!(cl_entity_t, topnode), 2984);
    assert_eq!(offset_of!(cl_entity_t, syncbase), 2992);
    assert_eq!(offset_of!(cl_entity_t, visframe), 2996);
    assert_eq!(offset_of!(cl_entity_t, cvFloorColor), 3000);
}

#[test]
fn constants_match_c() {
    assert_eq!(HISTORY_MAX, 64);
    assert_eq!(HISTORY_MASK, 63);
    assert_eq!(ENTITY_NORMAL, 1);
    assert_eq!(ENTITY_BEAM, 2);
    assert_eq!(FALSE as i32, 0);
    assert_eq!(TRUE as i32, 1);
    assert_eq!(qboolean::from(true), TRUE);
    assert_eq!(bool::from(FALSE), false);
}

#[test]
fn default_smoke() {
    let e = cl_entity_t::default();
    assert_eq!(e.index, 0);
    assert_eq!(e.player, qboolean::False);
    assert_eq!(e.baseline.entityType, 0);
    assert_eq!(e.curstate.number, 0);
    assert_eq!(e.curstate.rendercolor, color24::default());
    assert_eq!(e.current_position, 0);
    assert_eq!(e.ph.len(), HISTORY_MAX);
    assert!(e.ph.iter().all(|p| *p == position_history_t::default()));
    assert_eq!(e.mouth, mouth_t::default());
    assert_eq!(e.latched, latchedvars_t::default());
    assert_eq!(e.lastmove, 0.0);
    assert_eq!(e.origin, [0.0; 3]);
    assert_eq!(e.attachment.len(), 4);
    assert!(e.model.is_null());
    assert!(e.efrag.is_null());
    assert!(e.topnode.is_null());
    assert_eq!(e.cvFloorColor, colorVec::default());
}

#[test]
fn field_write_smoke() {
    let mut e = cl_entity_t::default();
    e.index = 7;
    e.player = TRUE;
    e.curstate.number = 42;
    e.curstate.entityType = ENTITY_NORMAL;
    e.curstate.skin = -1;
    e.curstate.spectator = FALSE;
    e.curstate.rendercolor = color24 { r: 255, g: 128, b: 0 };
    e.ph[HISTORY_MASK] = position_history_t {
        animtime: 1.5,
        origin: [1.0, 2.0, 3.0],
        angles: [0.0, 90.0, 0.0],
    };
    e.mouth.mouthopen = 255;
    e.mouth.sndavg = 10;
    e.latched.prevsequence = 3;
    e.attachment[2] = [4.0, 5.0, 6.0];
    e.cvFloorColor.r = 16;

    assert_eq!(e.index, 7);
    assert_eq!(e.player, TRUE);
    assert_eq!(e.curstate.number, 42);
    assert_eq!(e.ph[63].origin, [1.0, 2.0, 3.0]);
    assert_eq!(e.ph[63].animtime, 1.5);
    assert_eq!(e.mouth.mouthopen, 255);
    assert_eq!(e.latched.prevsequence, 3);
    assert_eq!(e.attachment[2], [4.0, 5.0, 6.0]);

    let f = efrag_t::default();
    assert!(f.leaf.is_null() && f.leafnext.is_null() && f.entity.is_null() && f.entnext.is_null());
    // efrag -> entity связь типов (без разыменования).
    let f2 = efrag_t {
        entity: &raw mut e,
        ..Default::default()
    };
    assert_eq!(f2.entity, &raw mut e);
}
