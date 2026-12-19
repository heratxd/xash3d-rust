use std::mem::{offset_of, size_of};
use std::os::raw::{c_char, c_double, c_int, c_uint, c_void};
use std::ptr::null_mut;

use w2_b007::*;

#[test]
fn constants() {
    assert_eq!(SV_PHYSICS_INTERFACE_VERSION, 6);
    assert_eq!(ADDRESS_OF_AREA, 8);
    assert_eq!(SERVER_DEAD, 0);
    assert_eq!(SERVER_LOADING, 1);
    assert_eq!(SERVER_ACTIVE, 2);
}

#[test]
fn dep_type_layouts() {
    assert_eq!(size_of::<byte>(), 1);
    assert_eq!(size_of::<qboolean>(), 4); // C enum {false,true}
    assert_eq!(qboolean::False as c_int, 0);
    assert_eq!(qboolean::True as c_int, 1);
    assert_eq!(FALSE, qboolean::False);
    assert_eq!(TRUE, qboolean::True);
    assert_eq!(size_of::<string_t>(), size_of::<c_int>());
    // link_t { prev, next }
    assert_eq!(size_of::<link_t>(), 2 * size_of::<*mut link_s>());
    assert_eq!(offset_of!(link_s, prev), 0);
    assert_eq!(offset_of!(link_s, next), size_of::<*mut link_s>());
}

#[test]
fn areanode_layout() {
    let p = size_of::<*mut areanode_s>();
    assert_eq!(offset_of!(areanode_s, axis), 0);
    assert_eq!(offset_of!(areanode_s, dist), 4);
    assert_eq!(offset_of!(areanode_s, children), p); // axis(4)+dist(4), без padding-дыры
    assert_eq!(offset_of!(areanode_s, trigger_edicts), offset_of!(areanode_s, children) + 2 * p);
    assert_eq!(offset_of!(areanode_s, solid_edicts), offset_of!(areanode_s, trigger_edicts) + size_of::<link_t>());
    assert_eq!(offset_of!(areanode_s, water_edicts), offset_of!(areanode_s, solid_edicts) + size_of::<link_t>());
    assert_eq!(size_of::<areanode_t>(), offset_of!(areanode_s, water_edicts) + size_of::<link_t>());
    let n: areanode_t = Default::default();
    assert_eq!(n.axis, 0);
    assert_eq!(n.dist, 0.0);
    assert!(n.children.iter().all(|c| c.is_null()));
    assert!(n.trigger_edicts.prev.is_null() && n.trigger_edicts.next.is_null());
}

#[test]
fn server_physics_api_layout_and_count() {
    let p = size_of::<*mut c_void>();
    // 20 полей (19 fn-pointer + pTriAPI), каждое — один указатель.
    assert_eq!(size_of::<server_physics_api_t>(), 20 * p);
    assert_eq!(offset_of!(server_physics_api_s, pfnLinkEdict), 0);
    assert_eq!(offset_of!(server_physics_api_s, pfnGetServerTime), p);
    assert_eq!(offset_of!(server_physics_api_s, pfnHost_Error), 6 * p);
    assert_eq!(offset_of!(server_physics_api_s, pTriAPI), 7 * p);
    assert_eq!(offset_of!(server_physics_api_s, pfnDrawConsoleString), 8 * p);
    assert_eq!(offset_of!(server_physics_api_s, pfnGetFilesList), 15 * p);
    assert_eq!(offset_of!(server_physics_api_s, pfnTraceSurface), 16 * p);
    assert_eq!(offset_of!(server_physics_api_s, pfnGetTextureData), 17 * p);
    assert_eq!(offset_of!(server_physics_api_s, pfnMemAlloc), 18 * p);
    assert_eq!(offset_of!(server_physics_api_s, pfnMemFree), 19 * p);

    let api: server_physics_api_t = Default::default();
    assert!(api.pfnLinkEdict.is_none());
    assert!(api.pTriAPI.is_null());
    assert!(api.pfnMemAlloc.is_none());
}

#[test]
fn physics_interface_layout_and_count() {
    let p = size_of::<*mut c_void>();
    // version (c_int, с выравниванием под следующий указатель) + 19 fn-pointer.
    assert_eq!(size_of::<physics_interface_t>(), 20 * p);
    assert_eq!(offset_of!(physics_interface_s, version), 0);
    assert_eq!(offset_of!(physics_interface_s, SV_CreateEntity), p);
    assert_eq!(offset_of!(physics_interface_s, SV_AllowSaveGame), 5 * p);
    assert_eq!(offset_of!(physics_interface_s, SV_TriggerTouch), 6 * p);
    assert_eq!(offset_of!(physics_interface_s, ClipMoveToEntity), 11 * p);
    assert_eq!(offset_of!(physics_interface_s, ClipPMoveToEntity), 12 * p);
    assert_eq!(offset_of!(physics_interface_s, SV_EndFrame), 13 * p);
    assert_eq!(offset_of!(physics_interface_s, pfnAllocString), 16 * p);
    assert_eq!(offset_of!(physics_interface_s, pfnGetString), 18 * p);
    assert_eq!(offset_of!(physics_interface_s, pfnRestoreDecal), 19 * p);
    assert_eq!(size_of::<physics_interface_t>(), offset_of!(physics_interface_s, pfnRestoreDecal) + p);

    let iface: physics_interface_t = Default::default();
    assert_eq!(iface.version, 0);
    assert!(iface.SV_CreateEntity.is_none());
    assert!(iface.pfnRestoreDecal.is_none());
}

// --- реальные dummy-колбэки (не-variadic) ---

unsafe extern "C" fn dummy_server_time() -> c_double {
    12.5
}
unsafe extern "C" fn dummy_state() -> c_int {
    SERVER_ACTIVE
}
unsafe extern "C" fn dummy_allow_save() -> c_int {
    1
}
unsafe extern "C" fn dummy_end_frame() {}
unsafe extern "C" fn dummy_alloc_string(_s: *const c_char) -> string_t {
    42
}
unsafe extern "C" fn dummy_get_string(_i: string_t) -> *const c_char {
    b"hi\0".as_ptr() as *const c_char
}
unsafe extern "C" fn dummy_restore_decal(
    _e: *mut decallist_s,
    _ed: *mut edict_s,
    adj: qboolean,
) -> c_int {
    if adj == TRUE { 7 } else { 0 }
}
unsafe extern "C" fn dummy_check_features() -> c_uint {
    0x10
}

#[test]
fn assign_and_call_callbacks() {
    let api = server_physics_api_t {
        pfnGetServerTime: Some(dummy_server_time),
        pfnServerState: Some(dummy_state),
        ..Default::default()
    };
    // SAFETY: dummy-* — валидные `extern "C"` функции без аргументов.
    unsafe {
        assert_eq!(api.pfnGetServerTime.unwrap()(), 12.5);
        assert_eq!(api.pfnServerState.unwrap()(), SERVER_ACTIVE);
    }

    let iface = physics_interface_t {
        version: SV_PHYSICS_INTERFACE_VERSION,
        SV_AllowSaveGame: Some(dummy_allow_save),
        SV_CheckFeatures: Some(dummy_check_features),
        SV_EndFrame: Some(dummy_end_frame),
        pfnAllocString: Some(dummy_alloc_string),
        pfnGetString: Some(dummy_get_string),
        pfnRestoreDecal: Some(dummy_restore_decal),
        ..Default::default()
    };
    assert_eq!(iface.version, 6);
    // SAFETY: те же dummy; строки/указатели для них не разыменовываются.
    unsafe {
        assert_eq!(iface.SV_AllowSaveGame.unwrap()(), 1);
        assert_eq!(iface.SV_CheckFeatures.unwrap()(), 0x10);
        iface.SV_EndFrame.unwrap()();
        let name = b"classname\0".as_ptr() as *const c_char;
        assert_eq!(iface.pfnAllocString.unwrap()(name), 42);
        let s = iface.pfnGetString.unwrap()(42);
        assert_eq!(std::ffi::CStr::from_ptr(s).to_bytes(), b"hi");
        assert_eq!(iface.pfnRestoreDecal.unwrap()(null_mut(), null_mut(), TRUE), 7);
        assert_eq!(iface.pfnRestoreDecal.unwrap()(null_mut(), null_mut(), FALSE), 0);
    }
}

// Локальный контейнер с той же раскладкой, что edict_t (area на смещении 8).
#[repr(C)]
struct FakeEdict {
    free: qboolean,
    serialnumber: c_int,
    area: link_t,
}

#[test]
fn edict_from_area_roundtrip() {
    assert_eq!(offset_of!(FakeEdict, area), ADDRESS_OF_AREA as usize);
    let mut ed = FakeEdict {
        free: FALSE,
        serialnumber: 3,
        area: link_t { prev: null_mut(), next: null_mut() },
    };
    let base = &mut ed as *mut FakeEdict;
    // SAFETY: area — валидное поле живого FakeEdict; смещение ADDRESS_OF_AREA.
    unsafe {
        let area_ptr = &mut (*base).area as *mut link_s;
        assert_eq!(edict_from_area(area_ptr) as *mut FakeEdict, base);
        let via_generic: *mut FakeEdict =
            struct_from_link(area_ptr, offset_of!(FakeEdict, area));
        assert_eq!(via_generic, base);
        assert_eq!((*via_generic).serialnumber, 3);
    }
}

#[test]
fn type_aliases_are_same_types() {
    fn same<T>(_: *mut T) {}
    let mut node: areanode_t = Default::default();
    same::<areanode_s>(&mut node);
    let mut api: server_physics_api_t = Default::default();
    same::<server_physics_api_s>(&mut api);
    let mut iface: physics_interface_t = Default::default();
    same::<physics_interface_s>(&mut iface);
    let mut lk: link_t = Default::default();
    same::<link_s>(&mut lk);
    let mut pm: pmtrace_t = Default::default();
    same::<pmtrace_s>(&mut pm);
    let mut e: edict_t = Default::default();
    same::<edict_s>(&mut e);
}
