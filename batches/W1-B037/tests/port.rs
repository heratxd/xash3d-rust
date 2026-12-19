use std::mem::{align_of, size_of};
use std::os::raw::c_int;
use w1_b037::*;

#[test]
fn beam_flag_values_match_c() {
    assert_eq!(BEAM_FSINE, 0x10);
    assert_eq!(BEAM_FSOLID, 0x20);
    assert_eq!(BEAM_FSHADEIN, 0x40);
    assert_eq!(BEAM_FSHADEOUT, 0x80);

    // Все четыре — биты старшего полубайта, попарно не пересекаются.
    let flags = [BEAM_FSINE, BEAM_FSOLID, BEAM_FSHADEIN, BEAM_FSHADEOUT];
    let mask = flags.iter().fold(0, |acc, f| acc | f);
    assert_eq!(mask, 0xF0);
    for (i, f) in flags.iter().enumerate() {
        assert_eq!(*f, 0x10 << i);
    }
}

#[test]
fn beam_type_flat_consts_match_enum() {
    assert_eq!(BEAM_POINTS, 0);
    assert_eq!(BEAM_ENTPOINT, 1);
    assert_eq!(BEAM_ENTS, 2);
    assert_eq!(BEAM_HOSE, 3);

    assert_eq!(BEAM_POINTS, BeamType::BEAM_POINTS.as_c_int());
    assert_eq!(BEAM_ENTPOINT, BeamType::BEAM_ENTPOINT.as_c_int());
    assert_eq!(BEAM_ENTS, BeamType::BEAM_ENTS.as_c_int());
    assert_eq!(BEAM_HOSE, BeamType::BEAM_HOSE.as_c_int());

    assert_eq!(BeamType::default(), BeamType::BEAM_POINTS);
    assert_eq!(BeamType::ALL.len(), 4);
    for (i, t) in BeamType::ALL.iter().enumerate() {
        assert_eq!(t.as_c_int(), i as c_int);
        assert_eq!(c_int::from(*t), i as c_int);
    }
}

#[test]
fn beam_type_layout_is_c_int() {
    assert_eq!(size_of::<BeamType>(), size_of::<c_int>());
    assert_eq!(size_of::<BeamType>(), 4);
    assert_eq!(align_of::<BeamType>(), align_of::<c_int>());
}

#[test]
fn beam_type_from_raw_roundtrip_and_rejects_garbage() {
    for t in BeamType::ALL {
        assert_eq!(BeamType::from_c_int(t.as_c_int()), Some(t));
        assert_eq!(BeamType::try_from(t.as_c_int()), Ok(t));
    }
    // Rendermode: младший полубайт валиден только в 0..=3 (C-switch без default).
    for v in [-1, 4, 5, 0x0F, 0x10, c_int::MIN, c_int::MAX] {
        assert_eq!(BeamType::from_c_int(v), None);
        assert_eq!(BeamType::try_from(v), Err(()));
    }
    assert_eq!(BeamType::from_c_int(0x23 & 0x0F), Some(BeamType::BEAM_HOSE));
}

#[test]
fn beament_entity_masks_low_12_bits() {
    assert_eq!(beament_entity(0), 0);
    assert_eq!(beament_entity(1), 1);
    assert_eq!(beament_entity(0xFFF), 0xFFF);
    assert_eq!(beament_entity(0x1000), 0);
    assert_eq!(beament_entity(0xFFFF), 0xFFF);
    assert_eq!(beament_entity(-1), 0xFFF);
    // encode -> decode roundtrip: (entity & 0xFFF) | (attachment << 12)
    for (ent, att) in [(0, 0), (1, 1), (4095, 15), (123, 7), (777, 3)] {
        let encoded = (ent & 0xFFF) | (att << 12);
        assert_eq!(beament_entity(encoded), ent);
        assert_eq!(beament_attachment(encoded), att);
    }
}

#[test]
fn beament_attachment_extracts_bits_12_to_16() {
    assert_eq!(beament_attachment(0), 0);
    assert_eq!(beament_attachment(0xFFF), 0);
    assert_eq!(beament_attachment(1 << 12), 1);
    assert_eq!(beament_attachment(0xF << 12), 0xF);
    assert_eq!(beament_attachment(0xFFFF), 0xF);
    assert_eq!(beament_attachment(0x1_2345), 0x2);
    assert_eq!(beament_attachment(-1), 0xF);
}

#[test]
fn beament_macros_match_const_fns() {
    assert_eq!(BEAMENT_ENTITY!(0x1_2345), beament_entity(0x1_2345));
    assert_eq!(BEAMENT_ATTACHMENT!(0x1_2345), beament_attachment(0x1_2345));
    assert_eq!(BEAMENT_ENTITY!(-42), beament_entity(-42));
    assert_eq!(BEAMENT_ATTACHMENT!(-42), beament_attachment(-42));
    // В C макрос нетипизирован: работает и с unsigned.
    assert_eq!(BEAMENT_ENTITY!(0xFFFFu32), 0xFFF);
    assert_eq!(BEAMENT_ATTACHMENT!(0xFFFFu32), 0xF);
    assert_eq!(BEAMENT_ENTITY!(5u8), 5);
}

#[test]
fn beament_helpers_are_const_usable() {
    const E: c_int = beament_entity((9 << 12) | 17);
    const A: c_int = beament_attachment((9 << 12) | 17);
    assert_eq!(E, 17);
    assert_eq!(A, 9);
    assert_eq!(BeamType::BEAM_HOSE.as_c_int(), BEAM_HOSE);
}
