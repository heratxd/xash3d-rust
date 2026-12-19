use w1_b012::*;

#[test]
fn entity_type_values() {
    assert_eq!(ET_NORMAL, 0);
    assert_eq!(ET_PLAYER, 1);
    assert_eq!(ET_TEMPENTITY, 2);
    assert_eq!(ET_BEAM, 3);
    assert_eq!(ET_FRAGMENTED, 4);
}

#[test]
fn values_are_sequential_and_distinct() {
    // В C значения последовательны 0..=4 и попарно различны.
    let all = [ET_NORMAL, ET_PLAYER, ET_TEMPENTITY, ET_BEAM, ET_FRAGMENTED];
    for (i, v) in all.iter().enumerate() {
        assert_eq!(*v, i as i32);
    }
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            assert_ne!(a, b);
        }
    }
}
