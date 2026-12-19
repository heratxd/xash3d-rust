//! Интеграционный smoke: публичный ABI `w1_b038` (eiface.h).
use std::mem::{offset_of, size_of};
use w1_b038::*;

#[test]
fn public_abi_smoke() {
    assert_eq!(INTERFACE_VERSION, 140);
    assert_eq!(FIELDTYPE::FIELD_TYPECOUNT as i32, 18);
    assert_eq!(ALERT_TYPE::at_logged as i32, 5);
    assert_eq!(size_of::<Vec3>(), 12);
    assert_eq!(size_of::<CDStatus>(), 32);
    // Пустая таблица движка: все 158 полей None (spot-check углов).
    let e = enginefuncs_t::default();
    assert!(e.pfnPrecacheModel.is_none());
    assert!(e.pfnTraceLine.is_none());
    assert!(e.CheckParm.is_none());
    let d = DLL_FUNCTIONS::EMPTY;
    assert!(d.pfnKeyValue.is_none());
    assert!(d.pfnAllowLagCompensation.is_none());
    let _ = NEW_DLL_FUNCTIONS::EMPTY;
}

#[cfg(target_pointer_width = "64")]
#[test]
fn table_sizes64() {
    assert_eq!(size_of::<enginefuncs_t>(), 158 * 8);
    assert_eq!(size_of::<DLL_FUNCTIONS>(), 50 * 8);
    assert_eq!(size_of::<NEW_DLL_FUNCTIONS>(), 5 * 8);
    assert_eq!(offset_of!(enginefuncs_t, CheckParm), 157 * 8);
    assert_eq!(offset_of!(DLL_FUNCTIONS, pfnAllowLagCompensation), 49 * 8);
    assert_eq!(offset_of!(TraceResult, pHit), 48);
    assert_eq!(size_of::<SAVERESTOREDATA>(), 1544);
}
