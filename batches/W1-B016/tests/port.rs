use std::mem::{align_of, offset_of, size_of};
use w1_b016::{GAMEINFO, GFL_NOMODELS};

#[test]
fn gfl_nomodels_value() {
    assert_eq!(GFL_NOMODELS, 1);
    assert_eq!(GFL_NOMODELS, 1 << 0);
}

#[test]
fn layout_size_align() {
    // C (gcc, Linux): 64*4 + 14 + 2 + 256*2 + 64*3 + 4 = 980, без паддинга.
    assert_eq!(size_of::<GAMEINFO>(), 980);
    assert_eq!(align_of::<GAMEINFO>(), 4);
}

#[test]
fn layout_offsets() {
    assert_eq!(offset_of!(GAMEINFO, gamefolder), 0);
    assert_eq!(offset_of!(GAMEINFO, startmap), 64);
    assert_eq!(offset_of!(GAMEINFO, trainmap), 128);
    assert_eq!(offset_of!(GAMEINFO, title), 192);
    assert_eq!(offset_of!(GAMEINFO, version), 256);
    assert_eq!(offset_of!(GAMEINFO, flags), 270);
    assert_eq!(offset_of!(GAMEINFO, game_url), 272);
    assert_eq!(offset_of!(GAMEINFO, update_url), 528);
    assert_eq!(offset_of!(GAMEINFO, r#type), 784);
    assert_eq!(offset_of!(GAMEINFO, date), 848);
    assert_eq!(offset_of!(GAMEINFO, size), 912);
    assert_eq!(offset_of!(GAMEINFO, gamemode), 976);
}

#[test]
fn field_array_sizes() {
    let g = GAMEINFO::default();
    assert_eq!(g.gamefolder.len(), 64);
    assert_eq!(g.startmap.len(), 64);
    assert_eq!(g.trainmap.len(), 64);
    assert_eq!(g.title.len(), 64);
    assert_eq!(g.version.len(), 14);
    assert_eq!(g.game_url.len(), 256);
    assert_eq!(g.update_url.len(), 256);
    assert_eq!(g.r#type.len(), 64);
    assert_eq!(g.date.len(), 64);
    assert_eq!(g.size.len(), 64);
}

#[test]
fn default_is_zeroed() {
    let g = GAMEINFO::default();
    assert_eq!(g, GAMEINFO {
        gamefolder: [0; 64],
        startmap: [0; 64],
        trainmap: [0; 64],
        title: [0; 64],
        version: [0; 14],
        flags: 0,
        game_url: [0; 256],
        update_url: [0; 256],
        r#type: [0; 64],
        date: [0; 64],
        size: [0; 64],
        gamemode: 0,
    });
    assert!(g.gamefolder.iter().all(|&c| c == 0));
    assert!(g.game_url.iter().all(|&c| c == 0));
    assert!(g.update_url.iter().all(|&c| c == 0));
    assert_eq!(g.flags, 0);
    assert_eq!(g.gamemode, 0);
}

#[test]
fn copy_and_mutate_fields() {
    let mut g = GAMEINFO::default();
    g.gamefolder[0] = b'v' as i8;
    g.version[0] = b'1' as i8;
    g.flags = GFL_NOMODELS as i16;
    g.gamemode = 42;
    let h = g;
    assert_eq!(h.gamefolder[0], b'v' as i8);
    assert_eq!(h.version[0], b'1' as i8);
    assert_eq!(h.flags & GFL_NOMODELS as i16, GFL_NOMODELS as i16);
    assert_eq!(h.gamemode, 42);
    assert_ne!(h, GAMEINFO::default());
}
