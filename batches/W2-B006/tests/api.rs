//! Интеграционные тесты публичного API `w2_b006` (`mobility_int.h`).

use std::mem::{offset_of, size_of};
use std::os::raw::{c_char, c_int, c_uchar, c_void};
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};

use w2_b006::*;

static VIBRATE_MS: AtomicI32 = AtomicI32::new(0);
static VIBRATE_FLAGS: AtomicI32 = AtomicI32::new(0);
static DRAW_CALLS: AtomicU32 = AtomicU32::new(0);
static MOBILITY_SEEN_VERSION: AtomicI32 = AtomicI32::new(-1);

unsafe extern "C" fn fake_vibrate(life: f32, flags: c_char) {
    VIBRATE_MS.store(life as c_int, Ordering::SeqCst);
    VIBRATE_FLAGS.store(flags as c_int, Ordering::SeqCst);
}

unsafe extern "C" fn fake_draw_scaled(
    x: c_int,
    y: c_int,
    number: c_int,
    r: c_int,
    g: c_int,
    b: c_int,
    scale: f32,
) -> c_int {
    DRAW_CALLS.fetch_add(1, Ordering::SeqCst);
    // x + y + number + r + g + b + scale — детерминированная проверка аргументов.
    x + y + number + r + g + b + scale as c_int
}

// pfnSys_Warn — variadic: определение variadic-fn в тестах на stable Rust
// недоступно (c_variadic unstable), поэтому сигнатура поля проверяется
// только на уровне типа (см. calls_through_some_pointers), без вызова.
//
// SAFETY (test): возвращает стабильный указатель на статическую переменную.
static mut NATIVE_OBJ: c_int = 42;
unsafe extern "C" fn fake_get_native(_obj: *const c_char) -> *mut c_void {
    std::ptr::addr_of_mut!(NATIVE_OBJ) as *mut c_void
}

unsafe extern "C" fn fake_mobility(eng: *mut mobile_engfuncs_t) -> c_int {
    if eng.is_null() {
        return -1;
    }
    // SAFETY: тест передаёт валидный указатель на свою таблицу на время вызова.
    let version = unsafe { (*eng).version };
    MOBILITY_SEEN_VERSION.store(version, Ordering::SeqCst);
    if version != MOBILITY_API_VERSION {
        return -2;
    }
    0
}

#[test]
fn constants_match_c() {
    assert_eq!(MOBILITY_API_VERSION, 2);
    assert_eq!(MOBILITY_CLIENT_EXPORT, "HUD_MobilityInterface");
    assert_eq!(MOBILITY_CLIENT_EXPORT.as_bytes(), b"HUD_MobilityInterface");
    assert_eq!(VIBRATE_NORMAL, 1);
    assert_eq!(TOUCH_FL_HIDE, 1 << 0);
    assert_eq!(TOUCH_FL_NOEDIT, 1 << 1);
    assert_eq!(TOUCH_FL_CLIENT, 1 << 2);
    assert_eq!(TOUCH_FL_MP, 1 << 3);
    assert_eq!(TOUCH_FL_SP, 1 << 4);
    assert_eq!(TOUCH_FL_DEF_SHOW, 1 << 5);
    assert_eq!(TOUCH_FL_DEF_HIDE, 1 << 6);
    assert_eq!(TOUCH_FL_DRAW_ADDITIVE, 1 << 7);
    assert_eq!(TOUCH_FL_STROKE, 1 << 8);
    assert_eq!(TOUCH_FL_PRECISION, 1 << 9);
    // Все TOUCH_FL_* — разные биты в маске u32.
    let mask = TOUCH_FL_HIDE
        | TOUCH_FL_NOEDIT
        | TOUCH_FL_CLIENT
        | TOUCH_FL_MP
        | TOUCH_FL_SP
        | TOUCH_FL_DEF_SHOW
        | TOUCH_FL_DEF_HIDE
        | TOUCH_FL_DRAW_ADDITIVE
        | TOUCH_FL_STROKE
        | TOUCH_FL_PRECISION;
    assert_eq!(mask, (1u32 << 10) - 1);
}

#[test]
fn struct_offsets_and_size_match_c() {
    // Ожидаемое — gcc -std=c11 по оригинальному заголовку (x86_64).
    let ptr = size_of::<*const ()>();
    assert_eq!(offset_of!(mobile_engfuncs_t, version), 0);
    assert_eq!(offset_of!(mobile_engfuncs_t, pfnVibrate), ptr);
    assert_eq!(offset_of!(mobile_engfuncs_t, pfnEnableTextInput), 2 * ptr);
    assert_eq!(
        offset_of!(mobile_engfuncs_t, pfnTouchAddClientButton),
        3 * ptr
    );
    assert_eq!(
        offset_of!(mobile_engfuncs_t, pfnTouchAddDefaultButton),
        4 * ptr
    );
    assert_eq!(offset_of!(mobile_engfuncs_t, pfnTouchHideButtons), 5 * ptr);
    assert_eq!(offset_of!(mobile_engfuncs_t, pfnTouchRemoveButton), 6 * ptr);
    assert_eq!(
        offset_of!(mobile_engfuncs_t, pfnTouchSetClientOnly),
        7 * ptr
    );
    assert_eq!(
        offset_of!(mobile_engfuncs_t, pfnTouchResetDefaultButtons),
        8 * ptr
    );
    assert_eq!(
        offset_of!(mobile_engfuncs_t, pfnDrawScaledCharacter),
        9 * ptr
    );
    assert_eq!(offset_of!(mobile_engfuncs_t, pfnSys_Warn), 10 * ptr);
    assert_eq!(offset_of!(mobile_engfuncs_t, pfnGetNativeObject), 11 * ptr);
    assert_eq!(
        offset_of!(mobile_engfuncs_t, pfnSetCustomClientID),
        12 * ptr
    );
    // 1 int + паддинг до указателя + 12 указателей.
    #[cfg(target_pointer_width = "64")]
    assert_eq!(size_of::<mobile_engfuncs_t>(), 104);
    // Алиас C-tag'а — тот же тип.
    assert_eq!(
        size_of::<mobile_engfuncs_s>(),
        size_of::<mobile_engfuncs_t>()
    );
    let a: mobile_engfuncs_s = mobile_engfuncs_t::default();
    let _b: mobile_engfuncs_t = a;
}

#[test]
fn default_all_none() {
    let m = mobile_engfuncs_t::default();
    assert_eq!(m.version, 0);
    assert!(m.pfnVibrate.is_none());
    assert!(m.pfnEnableTextInput.is_none());
    assert!(m.pfnTouchAddClientButton.is_none());
    assert!(m.pfnTouchAddDefaultButton.is_none());
    assert!(m.pfnTouchHideButtons.is_none());
    assert!(m.pfnTouchRemoveButton.is_none());
    assert!(m.pfnTouchSetClientOnly.is_none());
    assert!(m.pfnTouchResetDefaultButtons.is_none());
    assert!(m.pfnDrawScaledCharacter.is_none());
    assert!(m.pfnSys_Warn.is_none());
    assert!(m.pfnGetNativeObject.is_none());
    assert!(m.pfnSetCustomClientID.is_none());
}

#[test]
fn calls_through_some_pointers() {
    let mut m = mobile_engfuncs_t {
        version: MOBILITY_API_VERSION,
        pfnVibrate: Some(fake_vibrate),
        pfnDrawScaledCharacter: Some(fake_draw_scaled),
        pfnGetNativeObject: Some(fake_get_native),
        ..Default::default()
    };

    // SAFETY: поля Some выше; строки — валидные NUL-терминированные литералы.
    unsafe {
        (m.pfnVibrate.unwrap())(250.0, VIBRATE_NORMAL as c_char);
        assert_eq!(
            (m.pfnDrawScaledCharacter.unwrap())(1, 2, 3, 4, 5, 6, 7.0),
            28
        );
        let obj = (m.pfnGetNativeObject.unwrap())(b"some\0".as_ptr() as *const c_char);
        assert!(!obj.is_null());
        assert_eq!(*(obj as *const c_int), 42);
    }

    assert_eq!(VIBRATE_MS.load(Ordering::SeqCst), 250);
    assert_eq!(VIBRATE_FLAGS.load(Ordering::SeqCst), 1);
    assert_eq!(DRAW_CALLS.load(Ordering::SeqCst), 1);
    // Сигнатура variadic pfnSys_Warn — на уровне типа (вызов в тесте не нужен
    // и недоступен без c_variadic): поле обязано совпадать с этим типом.
    let _warn_sig: Option<unsafe extern "C" fn(*const c_char, ...)> = m.pfnSys_Warn;
    assert!(_warn_sig.is_none());

    // pfnMobilityInterface: клиентская сторона принимает валидную таблицу.
    let iface: pfnMobilityInterface = fake_mobility;
    // SAFETY: &mut m жив на время вызова.
    let rc = unsafe { iface(&raw mut m) };
    assert_eq!(rc, 0);
    assert_eq!(
        MOBILITY_SEEN_VERSION.load(Ordering::SeqCst),
        MOBILITY_API_VERSION
    );
    // SAFETY: NULL-ветка fake_mobility.
    assert_eq!(unsafe { iface(std::ptr::null_mut()) }, -1);
}

#[test]
fn touch_button_signature_shape() {
    // Компиляторная проверка точных сигнатур кнопочных функций:
    // присваивание в поля с аннотированными типами упадёт при расхождении.
    unsafe extern "C" fn add_client(
        _name: *const c_char,
        _texture: *const c_char,
        _command: *const c_char,
        _x1: f32,
        _y1: f32,
        _x2: f32,
        _y2: f32,
        _color: *mut c_uchar,
        _round: c_int,
        _aspect: f32,
        _flags: c_int,
    ) {
    }
    let m = mobile_engfuncs_t {
        pfnTouchAddClientButton: Some(add_client),
        pfnTouchAddDefaultButton: Some(add_client),
        ..Default::default()
    };
    assert!(m.pfnTouchAddClientButton.is_some());
    assert!(m.pfnTouchAddDefaultButton.is_some());
    assert_eq!(m.version, 0);
}
