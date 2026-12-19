use w1_b048::*;

#[test]
fn protocol_version() {
    assert_eq!(PROTOCOL_VERSION, 48);
}

#[test]
fn svc_first_and_last() {
    assert_eq!(svc_bad, 0);
    assert_eq!(svc_nop, 1);
    assert_eq!(svc_lastmsg, 64);
    assert_eq!(SvcMessage::ALL.first().unwrap().id(), svc_bad);
    assert_eq!(SvcMessage::ALL.last().unwrap().id(), svc_lastmsg);
    assert_eq!(SvcMessage::from_id(0), Some(SvcMessage::Bad));
    assert_eq!(SvcMessage::from_id(64), Some(SvcMessage::Lastmsg));
}

#[test]
fn svc_values_and_gaps() {
    assert_eq!(svc_version, 4);
    assert_eq!(svc_disconnect, 2);
    assert_eq!(svc_customization, 45);
    assert_eq!(svc_crosshairangle, 47);
    assert_eq!(svc_soundfade, 48);
    assert_eq!(svc_director, 51);
    assert_eq!(svc_studiodecal, 52);
    assert_eq!(svc_querycvarvalue, 57);
    assert_eq!(svc_querycvarvalue2, 58);
    assert_eq!(SvcMessage::ALL.len(), 53);
    // unassigned in the original
    for id in [46u8, 49, 50, 53, 54, 55, 56, 59, 63, 65, 255] {
        assert_eq!(SvcMessage::from_id(id), None, "id {id}");
    }
    // dense head 0..=45
    for (i, m) in SvcMessage::ALL.iter().take(46).enumerate() {
        assert_eq!(m.id() as usize, i);
    }
    // ascending overall
    assert!(SvcMessage::ALL.windows(2).all(|w| w[0] < w[1]));
    for m in SvcMessage::ALL {
        assert_eq!(SvcMessage::from_id(m.id()), Some(m));
    }
}

#[test]
fn clc_first_and_last() {
    assert_eq!(clc_bad, 0);
    assert_eq!(clc_nop, 1);
    assert_eq!(clc_requestcvarvalue2, 10);
    assert_eq!(ClcMessage::ALL.first().unwrap().id(), clc_bad);
    assert_eq!(ClcMessage::ALL.last().unwrap().id(), clc_requestcvarvalue2);
    assert_eq!(ClcMessage::from_id(0), Some(ClcMessage::Bad));
    assert_eq!(ClcMessage::from_id(10), Some(ClcMessage::Requestcvarvalue2));
    assert_eq!(ClcMessage::from_id(11), None);
    assert_eq!(ClcMessage::ALL.len(), 11);
    for (i, m) in ClcMessage::ALL.iter().enumerate() {
        assert_eq!(m.id() as usize, i);
        assert_eq!(ClcMessage::from_id(m.id()), Some(*m));
    }
}

#[test]
fn limits() {
    assert_eq!(MAX_VISIBLE_PACKET, 512);
    assert_eq!(MAX_CLIENT_BITS, 5);
    assert_eq!(MAX_CLIENTS, 32);
    assert_eq!(MAX_WEAPON_BITS, 5);
    assert_eq!(MAX_WEAPONS, 32);
    assert_eq!(MAX_EVENT_BITS, 10);
    assert_eq!(MAX_EVENTS, 1024);
    assert_eq!(MAX_MODEL_BITS, 11);
    assert_eq!(MAX_MODELS, 2048);
    assert_eq!(MAX_SOUND_BITS, 11);
    assert_eq!(MAX_SOUNDS, 2048);
    assert_eq!(MAX_ENTITY_BITS, 12);
    assert_eq!(MAX_EDICTS, 4096);
    assert_eq!(MAX_CUSTOM, 1024);
    assert_eq!(MAX_USER_MESSAGES, 191);
    assert_eq!(MAX_DLIGHTS, 32);
    assert_eq!(MAX_ELIGHTS, 64);
    assert_eq!(MAX_LIGHTSTYLES, 256);
    assert_eq!(MAX_RENDER_DECALS, 4096);
    assert_eq!(NUM_BACKUP_COMMAND_BITS, 4);
    assert_eq!(MAX_BACKUP_COMMANDS, 16);
    assert_eq!(MAX_RESOURCES, 2048 + 2048 + 1024 + 1024);
    assert_eq!(MAX_RESOURCES, 6144);
    assert_eq!(CS_SIZE, 64);
}

#[test]
fn sound_and_decal_flags() {
    assert_eq!(SND_VOLUME, 1 << 0);
    assert_eq!(SND_ATTENUATION, 1 << 1);
    assert_eq!(SND_LARGE_INDEX, 1 << 2);
    assert_eq!(SND_PITCH, 1 << 3);
    assert_eq!(SND_SENTENCE, 1 << 4);
    assert_eq!(SND_STOP, 1 << 5);
    assert_eq!(SND_CHANGE_VOL, 1 << 6);
    assert_eq!(SND_CHANGE_PITCH, 1 << 7);
    assert_eq!(SND_SPAWNING, 1 << 8);
    assert_eq!(SND_SPAWNING, 256);

    assert_eq!(FDECAL_PERMANENT, 0x01);
    assert_eq!(FDECAL_USE_LANDMARK, 0x02);
    assert_eq!(FDECAL_DONTSAVE, 0x04);
    assert_eq!(FDECAL_USESAXIS, 0x20);
    assert_eq!(FDECAL_STUDIO, 0x40);
    assert_eq!(FDECAL_LOCAL_SPACE, 0x80);
}

#[test]
fn resource_list_shape() {
    let rl: resourcelist_t = ResourceList {
        rescount: 0,
        restype: [0; MAX_RESOURCES as usize],
        resnames: [[0; CS_SIZE]; MAX_RESOURCES as usize],
    };
    assert_eq!(rl.restype.len(), 6144);
    assert_eq!(rl.resnames.len(), 6144);
    assert_eq!(rl.resnames[0].len(), 64);
    // i32 + 6144*i32 + 6144*64 bytes, 4-aligned
    assert_eq!(std::mem::size_of::<ResourceList>(), 4 + 6144 * 4 + 6144 * 64);
}
