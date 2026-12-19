//! Внешний smoke: константы, enum'ы, размеры малых структур, дефолты.
//! Крупные `client_t`/`client_static_t`/`clgame_static_t` на стеке не создаются.
use std::mem::{align_of, offset_of, size_of};
use w2_b027::*;

#[test]
fn consts_and_enums() {
    assert_eq!(MAX_DEMOS, 32);
    assert_eq!(MAX_EFRAGS, 4096);
    assert_eq!(CMD_MASK, 127);
    assert_eq!(INVALID_HANDLE, 0xFFFF);
    assert_eq!(connstate_t::ca_active as i32, 4);
    assert_eq!(scrshot_t::scrshot_mapshot as i32, 8);
    assert_eq!(scrstate_t::CL_ACTIVE as i32, 2);
}

#[test]
fn small_sizes() {
    assert_eq!(size_of::<netbandwidthgraph_t>(), 16);
    assert_eq!(size_of::<frame_t>(), 17040);
    assert_eq!(size_of::<runcmd_t>(), 88);
    assert_eq!(size_of::<cl_entity_t>(), 3016);
    assert_eq!(size_of::<cl_user_event_t>(), 80);
    assert_eq!(offset_of!(cl_user_event_t, func), 72);
    assert_eq!(offset_of!(client_t, frames), 112 + 17040);
}

#[test]
fn defaults() {
    let f = frame_t::default();
    assert_eq!(f.num_entities, 0);
    assert!(!bool::from(f.valid));
    assert_eq!(f.playerstate.len(), MAX_CLIENTS);
    let p = cl_predicted_data_t::default();
    assert_eq!(p.origins.len(), CMD_BACKUP);
    assert_eq!(p.correction_time, 0.0);
}

#[test]
fn large_structs_sizes_only() {
    // client_t (~3.4 МБ) на стеке/через Box::default() в debug-тесте не создаём.
    assert!(size_of::<client_t>() > 3_000_000);
    assert!(size_of::<clgame_static_t>() > 100_000);
    // C `client.h:212-213`: `lostpackets` — последнее поле, `int`.
    // В `client_t` есть `double`/указатели, поэтому align = 8 и
    // `sizeof` кратен 8: после последнего `int` идёт 4 байта хвостового
    // паддинга, как в C (не `offset + 4 == size`).
    assert_eq!(align_of::<client_t>(), 8);
    assert_eq!(offset_of!(client_t, lostpackets), 3_731_880);
    assert_eq!(size_of::<client_t>(), 3_731_888);
    assert_eq!(offset_of!(client_t, lostpackets) + 4 + 4, size_of::<client_t>());
}
