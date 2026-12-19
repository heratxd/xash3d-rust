use std::ffi::{c_char, c_int, c_long, c_void};
use std::mem::{offset_of, size_of};

use w2_b005::*;

#[test]
fn consts_and_handle() {
    assert_eq!(PIC_NEAREST, 1);
    assert_eq!(PIC_KEEP_RGBDATA, 1 << 1);
    assert_eq!(PIC_NOFLIP_TGA, 1 << 2);
    assert_eq!(PIC_KEEP_8BIT, 1 << 3);
    assert_eq!(size_of::<HIMAGE>(), size_of::<c_int>());
    assert_eq!(PLATFORM_UPDATE_PAGE, "PlatformUpdatePage");
    assert_eq!(GENERIC_UPDATE_PAGE, "GenericUpdatePage");
    assert_eq!(PLATFORM_UPDATE_PAGE_C, b"PlatformUpdatePage\0");
    assert_eq!(GENERIC_UPDATE_PAGE_C, b"GenericUpdatePage\0");
    assert_eq!(size_of::<byte>(), 1);
}

#[test]
fn globalvars_layout() {
    assert_eq!(offset_of!(ui_globalvars_t, time), 0);
    assert_eq!(offset_of!(ui_globalvars_t, frametime), 4);
    assert_eq!(offset_of!(ui_globalvars_t, scrWidth), 8);
    assert_eq!(offset_of!(ui_globalvars_t, scrHeight), 12);
    assert_eq!(offset_of!(ui_globalvars_t, maxClients), 16);
    assert_eq!(offset_of!(ui_globalvars_t, developer), 20);
    assert_eq!(offset_of!(ui_globalvars_t, demoplayback), 24);
    assert_eq!(offset_of!(ui_globalvars_t, demorecording), 28);
    assert_eq!(offset_of!(ui_globalvars_t, demoname), 32);
    assert_eq!(offset_of!(ui_globalvars_t, maptitle), 96);
    assert_eq!(size_of::<ui_globalvars_t>(), 160);
    let g = ui_globalvars_t::default();
    assert_eq!(g.time, 0.0);
    assert_eq!(g.demoname, [0; 64]);
}

// --- dep-equivalent layouts (dedup types must match their C headers) ---

#[test]
fn wrect_layout() {
    assert_eq!(size_of::<wrect_t>(), 16);
    assert_eq!(offset_of!(wrect_t, left), 0);
    assert_eq!(offset_of!(wrect_t, right), 4);
    assert_eq!(offset_of!(wrect_t, top), 8);
    assert_eq!(offset_of!(wrect_t, bottom), 12);
}

#[test]
fn netadr_layout_and_defaults() {
    assert_eq!(netadrtype_t::NA_UNUSED as c_int, 0);
    assert_eq!(netadrtype_t::NA_LOOPBACK as c_int, 1);
    assert_eq!(netadrtype_t::NA_BROADCAST as c_int, 2);
    assert_eq!(netadrtype_t::NA_IP as c_int, 3);
    assert_eq!(netadrtype_t::NA_IPX as c_int, 4);
    assert_eq!(netadrtype_t::NA_BROADCAST_IPX as c_int, 5);
    assert_eq!(offset_of!(netadr_t, r#type), 0);
    assert_eq!(offset_of!(netadr_t, ip), 4);
    assert_eq!(offset_of!(netadr_t, ipx), 8);
    assert_eq!(offset_of!(netadr_t, port), 18);
    assert_eq!(size_of::<netadr_t>(), 20);
    let a = netadr_t::default();
    assert_eq!(a.r#type, netadrtype_t::NA_UNUSED);
    assert_eq!(a.ip, [0; 4]);
    assert_eq!(a.port, 0);
}

#[test]
fn gameinfo_layout() {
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
    assert_eq!(size_of::<GAMEINFO>(), 980);
}

#[test]
fn con_nprint_layout() {
    assert_eq!(offset_of!(con_nprint_t, index), 0);
    assert_eq!(offset_of!(con_nprint_t, time_to_live), 4);
    assert_eq!(offset_of!(con_nprint_t, color), 8);
    assert_eq!(size_of::<con_nprint_t>(), 20);
}

#[cfg(target_pointer_width = "64")]
#[test]
fn cvar_layout_64() {
    assert_eq!(offset_of!(cvar_t, name), 0);
    assert_eq!(offset_of!(cvar_t, string), 8);
    assert_eq!(offset_of!(cvar_t, flags), 16);
    assert_eq!(offset_of!(cvar_t, value), 20);
    assert_eq!(offset_of!(cvar_t, next), 24);
    assert_eq!(size_of::<cvar_t>(), 32);
}

// --- function tables: size == field count * pointer size ---

#[test]
fn table_sizes_match_field_counts() {
    let p = size_of::<usize>();
    assert_eq!(size_of::<ui_enginefuncs_t>(), 81 * p);
    assert_eq!(size_of::<ui_textfuncs_t>(), 4 * p);
    assert_eq!(size_of::<UI_FUNCTIONS>(), 16 * p);
    // offsets: first and last fields prove order preserved
    assert_eq!(offset_of!(ui_enginefuncs_t, pfnPIC_Load), 0);
    assert_eq!(offset_of!(ui_enginefuncs_t, pfnPIC_Free), p);
    assert_eq!(offset_of!(ui_enginefuncs_t, pfnHostError), 42 * p);
    assert_eq!(offset_of!(ui_enginefuncs_t, pfnGetModeString), 80 * p);
    assert_eq!(offset_of!(ui_textfuncs_t, pfnUtfMoveRight), 3 * p);
    assert_eq!(offset_of!(UI_FUNCTIONS, pfnVidInit), 0);
    assert_eq!(offset_of!(UI_FUNCTIONS, pfnAddServerToList), 7 * p);
    assert_eq!(offset_of!(UI_FUNCTIONS, pfnFinalCredits), 15 * p);
}

#[test]
fn tables_default_to_none() {
    let e = ui_enginefuncs_t::default();
    assert!(e.pfnPIC_Load.is_none());
    assert!(e.Con_Printf.is_none());
    assert!(e.pfnGetModeString.is_none());
    let t = ui_textfuncs_t::default();
    assert!(t.pfnUtfProcessChar.is_none());
    let f = UI_FUNCTIONS::default();
    assert!(f.pfnVidInit.is_none());
    assert!(f.pfnFinalCredits.is_none());
}

// --- dummy C callbacks: prove signatures link and can be called ---

unsafe extern "C" fn dummy_pic_load(
    _name: *const c_char,
    _raw: *const byte,
    _size: c_long,
    _flags: c_long,
) -> HIMAGE {
    7
}
unsafe extern "C" fn dummy_random_float(lo: f32, hi: f32) -> f32 {
    lo + hi
}
unsafe extern "C" fn dummy_printf_plain(_fmt: *const c_char) {}
/// Стабильный Rust не позволяет *определять* C-variadic функции
/// (unstable #44930), только ссылаться на них через fn-pointer типы.
/// Для теста: transmute обычного fn-указателя в variadic-тип таблицы.
/// SAFETY(тест): адрес — реальная функция с совместимым первым аргументом;
/// лишние аргументы вызова ею игнорируются.
unsafe fn dummy_printf() -> unsafe extern "C" fn(*const c_char, ...) {
    core::mem::transmute::<unsafe extern "C" fn(*const c_char), _>(dummy_printf_plain)
}
unsafe extern "C" fn dummy_add_command(
    _name: *const c_char,
    _fn: Option<unsafe extern "C" fn()>,
) -> c_int {
    1
}
unsafe extern "C" fn dummy_vid_init() -> c_int {
    1
}
unsafe extern "C" fn dummy_redraw(_t: f32) {}
unsafe extern "C" fn dummy_add_server(_adr: netadr_t, _info: *const c_char) {}
unsafe extern "C" fn dummy_menuapi(
    _f: *mut UI_FUNCTIONS,
    _e: *mut ui_enginefuncs_t,
    _g: *mut ui_globalvars_t,
) -> c_int {
    1
}
unsafe extern "C" fn dummy_textapi(_t: *mut ui_textfuncs_t) -> c_int {
    0
}
unsafe extern "C" fn dummy_touch(
    _n: *const c_char,
    _tex: *const c_char,
    _cmd: *const c_char,
    _color: *mut u8,
    _flags: c_int,
) {
}

#[test]
fn callbacks_callable_through_tables() {
    let mut e = ui_enginefuncs_t::default();
    e.pfnPIC_Load = Some(dummy_pic_load);
    e.pfnRandomFloat = Some(dummy_random_float);
    e.Con_Printf = Some(unsafe { dummy_printf() });
    e.pfnAddCommand = Some(dummy_add_command);

    let raw: [byte; 3] = [1, 2, 3];
    let got = unsafe {
        e.pfnPIC_Load.unwrap()(
            b"pic\0".as_ptr() as *const c_char,
            raw.as_ptr(),
            raw.len() as c_long,
            PIC_NEAREST as c_long,
        )
    };
    assert_eq!(got, 7);
    assert_eq!(unsafe { e.pfnRandomFloat.unwrap()(1.5, 2.5) }, 4.0);
    unsafe { e.Con_Printf.unwrap()(b"hi %d\0".as_ptr() as *const c_char, 42) };
    assert_eq!(
        unsafe { e.pfnAddCommand.unwrap()(b"cmd\0".as_ptr() as *const c_char, None) },
        1
    );
    // unused-looking pointer types compile as expected types
    let _alloc: Option<unsafe extern "C" fn(usize, *const c_char, c_int) -> *mut c_void> =
        e.pfnMemAlloc;
}

#[test]
fn ui_functions_and_apis() {
    let mut f = UI_FUNCTIONS::default();
    f.pfnVidInit = Some(dummy_vid_init);
    f.pfnRedraw = Some(dummy_redraw);
    f.pfnAddServerToList = Some(dummy_add_server);
    assert_eq!(unsafe { f.pfnVidInit.unwrap()() }, 1);
    unsafe { f.pfnRedraw.unwrap()(0.5) };
    let adr = netadr_t {
        r#type: netadrtype_t::NA_IP,
        ip: [127, 0, 0, 1],
        ipx: [0; 10],
        port: 27015,
    };
    unsafe { f.pfnAddServerToList.unwrap()(adr, b"info\0".as_ptr() as *const c_char) };

    let api: MENUAPI = dummy_menuapi;
    let _ = api as usize;
    let tapi: UITEXTAPI = dummy_textapi;
    let _ = tapi as usize;
    let touch: ADDTOUCHBUTTONTOLIST = dummy_touch;
    let _ = touch as usize;

    let mut funcs = UI_FUNCTIONS::default();
    let mut eng = ui_enginefuncs_t::default();
    let mut glob = ui_globalvars_t::default();
    assert_eq!(unsafe { api(&mut funcs, &mut eng, &mut glob) }, 1);
    assert_eq!(unsafe { tapi(std::ptr::null_mut()) }, 0);
    unsafe {
        touch(
            b"n\0".as_ptr() as *const c_char,
            b"t\0".as_ptr() as *const c_char,
            b"c\0".as_ptr() as *const c_char,
            std::ptr::null_mut(),
            0,
        )
    };
}
