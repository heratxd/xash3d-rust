use w0_b021::MAX_PHYSINFO_STRING;

#[test]
fn exported_constant() {
    assert_eq!(MAX_PHYSINFO_STRING, 256);
    let buf: [u8; MAX_PHYSINFO_STRING] = [0; MAX_PHYSINFO_STRING];
    assert_eq!(buf.len(), 256);
}
