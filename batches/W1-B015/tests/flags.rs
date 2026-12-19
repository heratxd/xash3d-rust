use w1_b015::{
    FEV_CLIENT, FEV_GLOBAL, FEV_HOSTONLY, FEV_NOTHOST, FEV_RELIABLE, FEV_SERVER, FEV_UPDATE,
};

#[test]
fn values_match_c_shifts() {
    assert_eq!(FEV_NOTHOST, 1 << 0);
    assert_eq!(FEV_RELIABLE, 1 << 1);
    assert_eq!(FEV_GLOBAL, 1 << 2);
    assert_eq!(FEV_UPDATE, 1 << 3);
    assert_eq!(FEV_HOSTONLY, 1 << 4);
    assert_eq!(FEV_SERVER, 1 << 5);
    assert_eq!(FEV_CLIENT, 1 << 6);
}

#[test]
fn spot_bit_checks() {
    assert_eq!(FEV_NOTHOST, 0x01);
    assert_eq!(FEV_RELIABLE, 0x02);
    assert_eq!(FEV_GLOBAL, 0x04);
    assert_eq!(FEV_UPDATE, 0x08);
    assert_eq!(FEV_HOSTONLY, 0x10);
    assert_eq!(FEV_SERVER, 0x20);
    assert_eq!(FEV_CLIENT, 0x40);

    // Each flag has exactly one bit set, at its own position.
    let flags = [
        FEV_NOTHOST, FEV_RELIABLE, FEV_GLOBAL, FEV_UPDATE, FEV_HOSTONLY, FEV_SERVER, FEV_CLIENT,
    ];
    for (n, f) in flags.iter().enumerate() {
        assert_eq!(f.count_ones(), 1, "flag {n}");
        assert_eq!(f.trailing_zeros() as usize, n, "flag {n}");
        assert!(f & (1 << n) != 0);
    }

    // All seven together = 0b111_1111, no overlaps.
    let all = flags.iter().fold(0u32, |a, f| a | f);
    assert_eq!(all, 0x7F);
    assert_eq!(all, (1 << 7) - 1);
}
