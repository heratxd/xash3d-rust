use w2_b001::{
    customization_s, customization_t, qboolean, resourcetype_t, resource_s, resource_t,
    resourceinfo_t, _resourceinfo_t, RES_ALWAYS, RES_CHECKFILE, RES_CUSTOM,
};

#[test]
fn aliases_and_fields() {
    let mut r: resource_t = resource_s {
        szFileName: [0; 64],
        r#type: resourcetype_t::t_model,
        nIndex: 0,
        nDownloadSize: 1234,
        ucFlags: (RES_CUSTOM | RES_ALWAYS | RES_CHECKFILE) as u8,
        rgucMD5_hash: [7u8; 16],
        playernum: 3,
        rguc_reserved: [0; 32],
        pNext: std::ptr::null_mut(),
        pPrev: std::ptr::null_mut(),
    };
    r.szFileName[0] = b'a' as i8;
    assert_eq!(r.r#type, resourcetype_t::t_model);
    assert_eq!(r.nDownloadSize, 1234);
    assert_eq!(r.playernum, 3);
    assert!(r.pNext.is_null());

    let info: resourceinfo_t = resourceinfo_t {
        info: [_resourceinfo_t { size: 42 }; 8],
    };
    assert_eq!(info.info[7].size, 42);

    let mut c: customization_t = customization_s {
        bInUse: qboolean::True,
        resource: r,
        bTranslated: qboolean::from(false),
        nUserData1: -1,
        nUserData2: 2,
        pInfo: std::ptr::null_mut(),
        pBuffer: std::ptr::null_mut(),
        pNext: std::ptr::null_mut(),
    };
    c.nUserData1 = 5;
    assert_eq!(bool::from(c.bInUse), true);
    assert_eq!(c.nUserData1, 5);
    assert_eq!(customization_t::default().resource.r#type, resourcetype_t::t_sound);
}
