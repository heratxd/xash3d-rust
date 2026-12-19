use std::mem::{offset_of, size_of};
use std::os::raw::c_int;
use w2_b012::*;

#[test]
fn dep_types_and_qboolean() {
    assert_eq!(size_of::<byte>(), 1);
    assert_eq!(size_of::<vec_t>(), 4);
    assert_eq!(size_of::<vec2_t>(), 8);
    assert_eq!(size_of::<qboolean>(), 4);
    assert_eq!(qboolean::False as c_int, 0);
    assert_eq!(qboolean::True as c_int, 1);
    assert_eq!(FALSE, qboolean::False);
    assert_eq!(TRUE, qboolean::True);
    assert_eq!(qboolean::default(), qboolean::False);
}

#[test]
fn vpoint_layout() {
    assert_eq!(size_of::<vpoint_t>(), 16);
    assert_eq!(offset_of!(vpoint_t, point), 0);
    assert_eq!(offset_of!(vpoint_t, coord), 8);
    let p = vpoint_t {
        point: [1.0, 2.0],
        coord: [3.0, 4.0],
    };
    assert_eq!(p.point, [1.0, 2.0]);
    assert_eq!(p.coord, [3.0, 4.0]);
}

#[test]
fn mouse_code_values() {
    assert_eq!(VGUI_MouseCode::MOUSE_LEFT as c_int, 0);
    assert_eq!(VGUI_MouseCode::MOUSE_RIGHT as c_int, 1);
    assert_eq!(VGUI_MouseCode::MOUSE_MIDDLE as c_int, 2);
    assert_eq!(VGUI_MouseCode::MOUSE_LAST as c_int, 3);
    assert_eq!(size_of::<VGUI_MouseCode>(), 4);
}

#[test]
fn key_code_values() {
    assert_eq!(VGUI_KeyCode::KEY_0 as c_int, 0);
    assert_eq!(VGUI_KeyCode::KEY_9 as c_int, 9);
    assert_eq!(VGUI_KeyCode::KEY_A as c_int, 10);
    assert_eq!(VGUI_KeyCode::KEY_Z as c_int, 35);
    assert_eq!(VGUI_KeyCode::KEY_PAD_0 as c_int, 36);
    assert_eq!(VGUI_KeyCode::KEY_PAD_9 as c_int, 45);
    assert_eq!(VGUI_KeyCode::KEY_PAD_DIVIDE as c_int, 46);
    assert_eq!(VGUI_KeyCode::KEY_PAD_DECIMAL as c_int, 51);
    assert_eq!(VGUI_KeyCode::KEY_LBRACKET as c_int, 52);
    assert_eq!(VGUI_KeyCode::KEY_BACKSLASH as c_int, 60);
    assert_eq!(VGUI_KeyCode::KEY_MINUS as c_int, 61);
    assert_eq!(VGUI_KeyCode::KEY_ENTER as c_int, 63);
    assert_eq!(VGUI_KeyCode::KEY_SPACE as c_int, 64);
    assert_eq!(VGUI_KeyCode::KEY_BACKSPACE as c_int, 65);
    assert_eq!(VGUI_KeyCode::KEY_ESCAPE as c_int, 69);
    assert_eq!(VGUI_KeyCode::KEY_BREAK as c_int, 77);
    assert_eq!(VGUI_KeyCode::KEY_LSHIFT as c_int, 78);
    assert_eq!(VGUI_KeyCode::KEY_RSHIFT as c_int, 79);
    assert_eq!(VGUI_KeyCode::KEY_APP as c_int, 86);
    assert_eq!(VGUI_KeyCode::KEY_UP as c_int, 87);
    assert_eq!(VGUI_KeyCode::KEY_RIGHT as c_int, 90);
    assert_eq!(VGUI_KeyCode::KEY_F1 as c_int, 91);
    assert_eq!(VGUI_KeyCode::KEY_F12 as c_int, 102);
    assert_eq!(VGUI_KeyCode::KEY_LAST as c_int, 103);
    assert_eq!(size_of::<VGUI_KeyCode>(), 4);
}

#[test]
fn key_mouse_action_and_cursor_values() {
    assert_eq!(VGUI_KeyAction::KA_TYPED as c_int, 0);
    assert_eq!(VGUI_KeyAction::KA_PRESSED as c_int, 1);
    assert_eq!(VGUI_KeyAction::KA_RELEASED as c_int, 2);

    assert_eq!(VGUI_MouseAction::MA_PRESSED as c_int, 0);
    assert_eq!(VGUI_MouseAction::MA_RELEASED as c_int, 1);
    assert_eq!(VGUI_MouseAction::MA_DOUBLE as c_int, 2);
    assert_eq!(VGUI_MouseAction::MA_WHEEL as c_int, 3);

    assert_eq!(VGUI_DefaultCursor::dc_user as c_int, 0);
    assert_eq!(VGUI_DefaultCursor::dc_none as c_int, 1);
    assert_eq!(VGUI_DefaultCursor::dc_arrow as c_int, 2);
    assert_eq!(VGUI_DefaultCursor::dc_sizeall as c_int, 11);
    assert_eq!(VGUI_DefaultCursor::dc_no as c_int, 12);
    assert_eq!(VGUI_DefaultCursor::dc_hand as c_int, 13);
    assert_eq!(VGUI_DefaultCursor::dc_last as c_int, 14);
    assert_eq!(size_of::<VGUI_DefaultCursor>(), 4);
}

#[test]
fn default_is_all_none() {
    let api = vguiapi_t::default();
    assert_eq!(api.initialized, qboolean::False);
    assert!(api.DrawInit.is_none());
    assert!(api.DrawShutdown.is_none());
    assert!(api.SetupDrawingText.is_none());
    assert!(api.SetupDrawingRect.is_none());
    assert!(api.SetupDrawingImage.is_none());
    assert!(api.BindTexture.is_none());
    assert!(api.EnableTexture.is_none());
    assert!(api.CreateTexture.is_none());
    assert!(api.UploadTexture.is_none());
    assert!(api.UploadTextureBlock.is_none());
    assert!(api.DrawQuad.is_none());
    assert!(api.GetTextureSizes.is_none());
    assert!(api.GenerateTexture.is_none());
    assert!(api.EngineMalloc.is_none());
    assert!(api.CursorSelect.is_none());
    assert!(api.GetColor.is_none());
    assert!(api.IsInGame.is_none());
    assert!(api.SetVisible.is_none());
    assert!(api.GetCursorPos.is_none());
    assert!(api.ProcessUtfChar.is_none());
    assert!(api.Startup.is_none());
    assert!(api.Shutdown.is_none());
    assert!(api.GetPanel.is_none());
    assert!(api.Paint.is_none());
    assert!(api.Mouse.is_none());
    assert!(api.Key.is_none());
    assert!(api.MouseMove.is_none());
}

#[test]
fn layout_matches_c() {
    let ptr = size_of::<usize>();
    assert_eq!(size_of::<Option<unsafe extern "C" fn()>>(), ptr);
    assert_eq!(offset_of!(vguiapi_t, initialized), 0);
    assert_eq!(offset_of!(vguiapi_t, DrawInit), ptr.max(4));
    assert_eq!(offset_of!(vguiapi_t, MouseMove), ptr.max(4) + 26 * ptr);
    if ptr == 8 {
        assert_eq!(size_of::<vguiapi_t>(), 224);
        assert_eq!(offset_of!(vguiapi_t, DrawInit), 8);
        assert_eq!(offset_of!(vguiapi_t, MouseMove), 216);
    } else {
        assert_eq!(size_of::<vguiapi_t>(), 112);
        assert_eq!(offset_of!(vguiapi_t, DrawInit), 4);
        assert_eq!(offset_of!(vguiapi_t, MouseMove), 108);
    }
}

#[test]
fn callbacks_can_be_assigned_and_called() {
    static mut STARTUP: (c_int, c_int) = (0, 0);
    static mut LAST_KEY: (c_int, c_int) = (-1, -1);
    static mut LAST_MOUSE: (c_int, c_int) = (-1, -1);
    static mut COLOR: (c_int, c_int) = (0, 0);

    unsafe extern "C" fn startup(w: c_int, h: c_int) {
        unsafe {
            STARTUP = (w, h);
        }
    }
    unsafe extern "C" fn key(action: VGUI_KeyAction, code: VGUI_KeyCode) {
        unsafe {
            LAST_KEY = (action as c_int, code as c_int);
        }
    }
    unsafe extern "C" fn mouse(action: VGUI_MouseAction, code: c_int) {
        unsafe {
            LAST_MOUSE = (action as c_int, code);
        }
    }
    unsafe extern "C" fn get_color(i: c_int, j: c_int) -> byte {
        unsafe {
            COLOR = (i, j);
        }
        0xAB
    }
    unsafe extern "C" fn gen_texture() -> c_int {
        42
    }
    unsafe extern "C" fn is_in_game() -> qboolean {
        qboolean::True
    }
    unsafe extern "C" fn process_utf_char(ch: c_int) -> c_int {
        ch + 1
    }

    let mut api = vguiapi_t::default();
    api.initialized = qboolean::True;
    api.Startup = Some(startup);
    api.Key = Some(key);
    api.Mouse = Some(mouse);
    api.GetColor = Some(get_color);
    api.GenerateTexture = Some(gen_texture);
    api.IsInGame = Some(is_in_game);
    api.ProcessUtfChar = Some(process_utf_char);

    unsafe {
        api.Startup.unwrap()(800, 600);
        api.Key.unwrap()(VGUI_KeyAction::KA_PRESSED, VGUI_KeyCode::KEY_F1);
        api.Mouse.unwrap()(VGUI_MouseAction::MA_DOUBLE, 2);
    }
    assert_eq!(unsafe { STARTUP }, (800, 600));
    assert_eq!(unsafe { LAST_KEY }, (1, 91));
    assert_eq!(unsafe { LAST_MOUSE }, (2, 2));
    assert_eq!(unsafe { api.GetColor.unwrap()(-1, 5) }, 0xAB);
    assert_eq!(unsafe { COLOR }, (-1, 5));
    assert_eq!(unsafe { api.GenerateTexture.unwrap()() }, 42);
    assert_eq!(unsafe { api.IsInGame.unwrap()() }, qboolean::True);
    assert_eq!(unsafe { api.ProcessUtfChar.unwrap()(64) }, 65);
}
