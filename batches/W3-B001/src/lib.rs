//! Порт `xash3d/engine/client/cl_mobile.c` (151 строка) — мобильный
//! интерфейс движка для клиентской DLL (`mobility_int.h`): вибрация,
//! включение текстового ввода, отрисовка масштабированного символа
//! credits-шрифтом, доступ к нативному объекту платформы и таблица
//! `mobile_engfuncs_t`, экспортируемая клиенту через
//! `HUD_MobilityInterface`.
//!
//! Платформо- и движко-зависимые вызовы (Android-бэкенд, `Key_*`,
//! `PIC_*`, touch-кнопки, cvar/cmd-реестр, `Com_GetProcAddress`,
//! `Sys_Warn`, `ID_SetCustomClientID`) вынесены в локальные трейты
//! [`MobileHost`] / [`MobilePlatform`]. Чистая логика (проверки
//! `vibration_enable`, отрицательное время, `Q_atof`, арифметика
//! `pfnDrawScaledCharacter`, порядок init/shutdown) реализована по-настоящему.
//!
//! `#[cfg(not(XASH_DEDICATED))]`-гард оригинала в Rust не нужен:
//! крейт сам по себе не собирается в dedicated-сборку.

#![allow(non_camel_case_types, dead_code)]

use std::ffi::{c_char, c_int, c_void, CStr};
use std::ptr;
use std::sync::{Mutex, OnceLock};

// --- dedup: типы из mobility_int.h / common.h (канон — types.rs) ---

/// integrator: dedup — C: `typedef unsigned char byte;`
pub type byte = u8;

/// integrator: dedup — C: `wrect_t` из `common/wrect.h` (`xash3d/common/wrect.h:19`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WRect {
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
}

/// integrator: dedup — C: `CVAR_ARCHIVE = BIT(0)` (`common/crtlib.h:74`).
pub const CVAR_ARCHIVE: u32 = 1 << 0;

// --- mobility_int.h: константы ---

/// C: `MOBILITY_API_VERSION`
pub const MOBILITY_API_VERSION: i32 = 2;
/// C: `MOBILITY_CLIENT_EXPORT` — имя экспортируемой из клиента функции.
pub const MOBILITY_CLIENT_EXPORT: &str = "HUD_MobilityInterface";

/// C: `VIBRATE_NORMAL (1U << 0)`; сам `flags` в C — `char`, поэтому `i8`.
pub const VIBRATE_NORMAL: i8 = 1 << 0;

pub const TOUCH_FL_HIDE: u32 = 1 << 0;
pub const TOUCH_FL_NOEDIT: u32 = 1 << 1;
pub const TOUCH_FL_CLIENT: u32 = 1 << 2;
pub const TOUCH_FL_MP: u32 = 1 << 3;
pub const TOUCH_FL_SP: u32 = 1 << 4;
pub const TOUCH_FL_DEF_SHOW: u32 = 1 << 5;
pub const TOUCH_FL_DEF_HIDE: u32 = 1 << 6;
pub const TOUCH_FL_DRAW_ADDITIVE: u32 = 1 << 7;
pub const TOUCH_FL_STROKE: u32 = 1 << 8;
pub const TOUCH_FL_PRECISION: u32 = 1 << 9;

// --- dedup: минимальная консольная переменная (канон — cvar.rs) ---

/// integrator: dedup with cvar.rs — минимальная копия `convar_t`:
/// только поля, которые читает `cl_mobile.c` (`value`, `integer`),
/// плюс сохраняемый строковый дефолт. В мейн-крейте заменить указателем
/// на живую консольную переменную (C хранит именно указатели).
#[derive(Clone, Debug, PartialEq)]
pub struct ConVar {
    pub name: String,
    pub value: f32,
    pub integer: i32,
    pub string: String,
    pub flags: u32,
    pub description: String,
}

impl ConVar {
    /// Аналог создания через `Cvar_Get(name, default, flags, help)`:
    /// `value = Q_atof(default)`, `integer = (int)value`.
    pub fn new(name: &str, default: &str, flags: u32, description: &str) -> Self {
        let value = q_atof(default);
        ConVar {
            name: name.to_string(),
            value,
            integer: value as i32,
            string: default.to_string(),
            flags,
            description: description.to_string(),
        }
    }
}

/// C: `Q_atof` (`#define Q_atof atof`, `common/crtlib.h:193`) — парсит
/// ведущий числовой префикс строки, нечисловой ввод даёт `0.0`.
/// Реализовано вручную по семантике `atof`/`strtod` (без зависимостей).
pub fn q_atof(s: &str) -> f32 {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && (bytes[i] as char).is_whitespace() {
        i += 1;
    }
    let start = i;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }
    let mut digits = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
        digits += 1;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return 0.0;
    }
    // Экспонента учитывается только если за `e/E` (и необязательным знаком)
    // есть хотя бы одна цифра — как в strtod.
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let mut j = i + 1;
        if j < bytes.len() && (bytes[j] == b'+' || bytes[j] == b'-') {
            j += 1;
        }
        let exp_digits_start = j;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
        if j > exp_digits_start {
            i = j;
        }
    }
    s[start..i].parse::<f32>().unwrap_or(0.0)
}

// --- трейты платформо-/движко-обвязки ---

/// Уровень сообщений `MsgDev` (`D_WARN` / `D_INFO`), используемые в файле.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MsgLevel {
    Warn,
    Info,
}

/// Движковые сервисы, которые дёргает `cl_mobile.c`. Дефолтные тела —
/// no-op/нулевые: конкретный хост в мейн-крейте обязан переопределить
/// геттеры шрифта/`hud_scale`/cvar на живые значения движка.
pub trait MobileHost: Send {
    /// C: `Msg(...)`
    fn msg(&mut self, _msg: &str) {}
    /// C: `MsgDev(D_WARN/D_INFO, ...)`
    fn msg_dev(&mut self, _level: MsgLevel, _msg: &str) {}
    /// C: `pfnSys_Warn` (`Sys_Warn`) — только формат-строка, variadic
    /// аргументы в Rust-порте не моделируются (см. NEEDS в SUMMARY.md).
    fn sys_warn(&mut self, _msg: &str) {}
    /// C: `Key_EnableTextInput(enable, force)` (`qboolean, qboolean`).
    fn key_enable_text_input(&mut self, _enable: bool, _force: bool) {}
    /// C: `hud_scale->value` (консольная переменная клиента).
    fn hud_scale(&self) -> f32 {
        1.0
    }
    /// C: `clgame.scrInfo.charWidths[number]` (`short[256]`, `cdll_int.h:59`).
    /// Индекс передаётся как в оригинале (до маски `&255`) — хост отвечает
    /// за границы, как C-массив.
    fn char_width(&self, _number: i32) -> i32 {
        0
    }
    /// C: `clgame.scrInfo.iCharHeight`
    fn char_height(&self) -> i32 {
        0
    }
    /// C: `cls.creditsFont.valid`
    fn credits_font_valid(&self) -> bool {
        false
    }
    /// C: `cls.creditsFont.hFontTexture`
    fn credits_font_texture(&self) -> i32 {
        0
    }
    /// C: `&cls.creditsFont.fontRc[number]` (`wrect_t[NUM_GLYPHS]`, 256).
    fn credits_font_rect(&self, _number: i32) -> WRect {
        WRect::default()
    }
    /// C: `Con_UtfProcessChar(in)` — UTF-8 state machine консоли.
    fn utf_process_char(&self, input: i32) -> i32 {
        input
    }
    /// C: `pfnPIC_Set(texture, r, g, b, a)`
    fn pic_set(&mut self, _texture: i32, _r: i32, _g: i32, _b: i32, _a: i32) {}
    /// C: `pfnPIC_DrawAdditive(x, y, w, h, &fontRc[number])`
    fn pic_draw_additive(&mut self, _x: i32, _y: i32, _w: i32, _h: i32, _rc: &WRect) {}
    /// C: `Touch_AddClientButton(...)` (`client/touch.c:705`);
    /// `color` — `byte*` из mobility-таблицы, здесь копия `[u8; 4]`.
    #[allow(clippy::too_many_arguments)]
    fn touch_add_client_button(
        &mut self,
        _name: &str,
        _texture: &str,
        _command: &str,
        _x1: f32,
        _y1: f32,
        _x2: f32,
        _y2: f32,
        _color: [u8; 4],
        _round: i32,
        _aspect: f32,
        _flags: i32,
    ) {
    }
    /// C: `Touch_AddDefaultButton(...)` (`client/touch.c:752`)
    #[allow(clippy::too_many_arguments)]
    fn touch_add_default_button(
        &mut self,
        _name: &str,
        _texture: &str,
        _command: &str,
        _x1: f32,
        _y1: f32,
        _x2: f32,
        _y2: f32,
        _color: [u8; 4],
        _round: i32,
        _aspect: f32,
        _flags: i32,
    ) {
    }
    /// C: `Touch_HideButtons(name, hide)`; в mobility-таблице hide — `unsigned char`.
    fn touch_hide_buttons(&mut self, _name: &str, _hide: u8) {}
    /// C: `Touch_RemoveButton(name)` (`client/touch.c:487`)
    fn touch_remove_button(&mut self, _name: &str) {}
    /// C: `Touch_SetClientOnly(state)`; в таблице state — `unsigned char`.
    fn touch_set_client_only(&mut self, _state: u8) {}
    /// C: `Touch_ResetDefaultButtons()` (`client/touch.c:771`)
    fn touch_reset_default_buttons(&mut self) {}
    /// C: `ID_SetCustomClientID(id)` (`common/identification.c:604`)
    fn set_custom_client_id(&mut self, _id: &str) {}
    /// C: `Cmd_AddCommand(name, fn, help)`. Сам колбэк (`vibrate_f`) —
    /// метод [`MobileClient`]; регистрация именно его — на хосте
    /// интегратора (см. NEEDS в SUMMARY.md).
    fn cmd_add_command(&mut self, _name: &str, _help: &str) {}
    /// C: `Cmd_RemoveCommand(name)`
    fn cmd_remove_command(&mut self, _name: &str) {}
    /// C: `Cvar_Get(name, default, flags, help)` — найти или создать.
    fn cvar_get(&mut self, name: &str, default: &str, flags: u32, help: &str) -> ConVar {
        ConVar::new(name, default, flags, help)
    }
    /// C: `Com_GetProcAddress(clgame.hInstance, MOBILITY_CLIENT_EXPORT)`:
    /// экспорт `HUD_MobilityInterface` из клиентской DLL, если он есть.
    fn mobility_export(&mut self) -> Option<MobilityInterfaceFn> {
        None
    }
}

/// Платформенный бэкенд (`#ifdef __ANDROID__` в оригинале).
pub trait MobilePlatform: Send {
    /// C: `Android_Vibrate(life * vibration_length, flags)`
    /// (`platform/android/android-main.h:22`).
    fn vibrate(&mut self, _life: f32, _flags: i8) {}
    /// C: `Android_GetNativeObject(obj)` (`android-main.h:23`);
    /// нативный объект возвращается как есть (`void*`).
    fn get_native_object(&mut self, _obj: &str) -> *mut c_void {
        ptr::null_mut()
    }
}

/// Не-Android ветка оригинала (`#else return NULL`, вибрация — no-op).
pub struct NullMobilePlatform;

impl MobilePlatform for NullMobilePlatform {}

// --- мобильная таблица движка (mobility_int.h:39-81) ---

/// C: `typedef int (*pfnMobilityInterface)(mobile_engfuncs_t*)`
/// — функция, экспортируемая клиентом как `HUD_MobilityInterface`.
pub type MobilityInterfaceFn = unsafe extern "C" fn(*mut MobileEngfuncs) -> c_int;

/// C: `mobile_engfuncs_t` — таблица, которую движок передаёт клиенту.
/// Порядок и типы полей повторяют `mobility_int.h` 1:1 (включая касты
/// `(void*)Touch_HideButtons` / `(void*)Touch_SetClientOnly` там:
/// `qboolean` в touch.c и `unsigned char` в таблице совпадают по размеру).
/// integrator: dedup — каноническая таблица живёт в mobility_int порте мейн-крейта.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MobileEngfuncs {
    pub version: i32,
    pub pfn_vibrate: unsafe extern "C" fn(f32, c_char),
    pub pfn_enable_text_input: unsafe extern "C" fn(c_int),
    pub pfn_touch_add_client_button: unsafe extern "C" fn(
        *const c_char,
        *const c_char,
        *const c_char,
        f32,
        f32,
        f32,
        f32,
        *mut u8,
        c_int,
        f32,
        c_int,
    ),
    pub pfn_touch_add_default_button: unsafe extern "C" fn(
        *const c_char,
        *const c_char,
        *const c_char,
        f32,
        f32,
        f32,
        f32,
        *mut u8,
        c_int,
        f32,
        c_int,
    ),
    pub pfn_touch_hide_buttons: unsafe extern "C" fn(*const c_char, u8),
    pub pfn_touch_remove_button: unsafe extern "C" fn(*const c_char),
    pub pfn_touch_set_client_only: unsafe extern "C" fn(u8),
    pub pfn_touch_reset_default_buttons: unsafe extern "C" fn(),
    pub pfn_draw_scaled_character:
        unsafe extern "C" fn(c_int, c_int, c_int, c_int, c_int, c_int, f32) -> c_int,
    /// C: `void (*pfnSys_Warn)(const char *format, ...)` — variadic
    /// хвост в табличном типе не моделируется, прокидывается только формат.
    pub pfn_sys_warn: unsafe extern "C" fn(*const c_char),
    pub pfn_get_native_object: unsafe extern "C" fn(*const c_char) -> *mut c_void,
    pub pfn_set_custom_client_id: unsafe extern "C" fn(*const c_char),
}

impl MobileEngfuncs {
    /// Аналог статической `gpMobileEngfuncs` (`cl_mobile.c:109-124`):
    /// версия `MOBILITY_API_VERSION` и все поля заполнены шимами,
    /// диспатчащими в глобальное состояние (см. [`register_global`]).
    pub fn new() -> Self {
        MobileEngfuncs {
            version: MOBILITY_API_VERSION,
            pfn_vibrate: shim_vibrate,
            pfn_enable_text_input: shim_enable_text_input,
            pfn_touch_add_client_button: shim_touch_add_client_button,
            pfn_touch_add_default_button: shim_touch_add_default_button,
            pfn_touch_hide_buttons: shim_touch_hide_buttons,
            pfn_touch_remove_button: shim_touch_remove_button,
            pfn_touch_set_client_only: shim_touch_set_client_only,
            pfn_touch_reset_default_buttons: shim_touch_reset_default_buttons,
            pfn_draw_scaled_character: shim_draw_scaled_character,
            pfn_sys_warn: shim_sys_warn,
            pfn_get_native_object: shim_get_native_object,
            pfn_set_custom_client_id: shim_set_custom_client_id,
        }
    }
}

impl Default for MobileEngfuncs {
    fn default() -> Self {
        Self::new()
    }
}

// --- чистая логика (общая для MobileClient и C-шимов) ---

fn vibrate_impl(
    host: &mut dyn MobileHost,
    platform: &mut dyn MobilePlatform,
    enable: &Option<ConVar>,
    length: &Option<ConVar>,
    life: f32,
    flags: i8,
) {
    // C: if (!vibration_enable->integer) return; (до init конвары в C —
    // null-указатели; здесь не-инициализированное состояние = выключено.)
    let enabled = enable.as_ref().map(|c| c.integer != 0).unwrap_or(false);
    if !enabled {
        return;
    }
    if life < 0.0 {
        // C: MsgDev(D_WARN, "Negative vibrate time: %f\n", life);
        host.msg_dev(MsgLevel::Warn, &format!("Negative vibrate time: {life:.6}\n"));
        return;
    }
    let scale = length.as_ref().map(|c| c.value).unwrap_or(1.0);
    platform.vibrate(life * scale, flags);
}

fn draw_scaled_character_impl(
    host: &mut dyn MobileHost,
    x: i32,
    y: i32,
    number: i32,
    r: i32,
    g: i32,
    b: i32,
    scale: f32,
) -> i32 {
    let hud_scale = host.hud_scale();
    // C: int width = charWidths[number] * scale * hud_scale->value;
    //    int height = iCharHeight * scale * hud_scale->value;
    // (вычисляется ДО проверки valid и ДО маски &255 — как в оригинале;
    // за границы char_width отвечает хост, своего массива здесь нет.)
    let width = (host.char_width(number) as f32 * scale * hud_scale) as i32;
    let height = (host.char_height() as f32 * scale * hud_scale) as i32;

    if !host.credits_font_valid() {
        return 0;
    }

    // C: x *= hud_scale->value; y *= hud_scale->value; (int *= float — truncation)
    let x = (x as f32 * hud_scale) as i32;
    let y = (y as f32 * hud_scale) as i32;

    // C: number &= 255; number = Con_UtfProcessChar(number);
    let number = host.utf_process_char(number & 255);

    if number < 32 {
        return 0;
    }
    if y < -height {
        return 0;
    }

    // C: pfnPIC_Set(creditsFont.hFontTexture, r, g, b, 255);
    host.pic_set(host.credits_font_texture(), r, g, b, 255);
    // C: pfnPIC_DrawAdditive(x, y, width, height, &creditsFont.fontRc[number]);
    let rc = host.credits_font_rect(number);
    host.pic_draw_additive(x, y, width, height, &rc);

    width
}

fn get_native_object_impl(platform: &mut dyn MobilePlatform, obj: Option<&str>) -> *mut c_void {
    // C: if (!obj) return NULL; — бэкенд при NULL в этой обёртке не дёргается.
    match obj {
        None => ptr::null_mut(),
        Some(name) => platform.get_native_object(name),
    }
}

// --- MobileClient: globals оригинала (gMobileEngfuncs, vibration_*) ---

/// Состояние файловых глобалов `cl_mobile.c`:
/// `gMobileEngfuncs` → [`MobileEngfuncs::engfuncs`], `vibration_length` /
/// `vibration_enable` → одноимённые поля (создаются в [`MobileClient::mobile_init`],
/// до этого `None` вместо висячих null-указателей C).
pub struct MobileClient<H: MobileHost, B: MobilePlatform> {
    pub host: H,
    pub platform: B,
    pub vibration_length: Option<ConVar>,
    pub vibration_enable: Option<ConVar>,
    /// Аналог `gpMobileEngfuncs`/`gMobileEngfuncs`: таблица живёт здесь,
    /// указатель на неё отдаётся клиентскому экспорту в init.
    pub engfuncs: MobileEngfuncs,
}

impl<H: MobileHost, B: MobilePlatform> MobileClient<H, B> {
    pub fn new(host: H, platform: B) -> Self {
        MobileClient {
            host,
            platform,
            vibration_length: None,
            vibration_enable: None,
            engfuncs: MobileEngfuncs::new(),
        }
    }

    /// C: `pfnVibrate(life, flags)` — см. `vibrate_impl`.
    pub fn pfn_vibrate(&mut self, life: f32, flags: i8) {
        vibrate_impl(
            &mut self.host,
            &mut self.platform,
            &self.vibration_enable,
            &self.vibration_length,
            life,
            flags,
        );
    }

    /// C: `Vibrate_f()` — консольная команда `vibrate <time>`;
    /// `argv[0]` — имя команды, как в `Cmd_Argc()/Cmd_Argv()`.
    pub fn vibrate_f(&mut self, argv: &[&str]) {
        if argv.len() != 2 {
            self.host.msg("Usage: vibrate <time>\n");
            return;
        }
        let life = q_atof(argv[1]);
        self.pfn_vibrate(life, VIBRATE_NORMAL);
    }

    /// C: `pfnEnableTextInput(enable)` → `Key_EnableTextInput(enable, false)`.
    pub fn pfn_enable_text_input(&mut self, enable: i32) {
        self.host.key_enable_text_input(enable != 0, false);
    }

    /// C: `pfnDrawScaledCharacter(...)` — см. `draw_scaled_character_impl`.
    #[allow(clippy::too_many_arguments)]
    pub fn pfn_draw_scaled_character(
        &mut self,
        x: i32,
        y: i32,
        number: i32,
        r: i32,
        g: i32,
        b: i32,
        scale: f32,
    ) -> i32 {
        draw_scaled_character_impl(&mut self.host, x, y, number, r, g, b, scale)
    }

    /// C: `pfnGetNativeObject(obj)`; `None` = C `NULL`.
    pub fn pfn_get_native_object(&mut self, obj: Option<&str>) -> *mut c_void {
        get_native_object_impl(&mut self.platform, obj)
    }

    /// Делегат mobility-таблицы: `Touch_AddClientButton`.
    #[allow(clippy::too_many_arguments)]
    pub fn touch_add_client_button(
        &mut self,
        name: &str,
        texture: &str,
        command: &str,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: [u8; 4],
        round: i32,
        aspect: f32,
        flags: i32,
    ) {
        self.host.touch_add_client_button(
            name, texture, command, x1, y1, x2, y2, color, round, aspect, flags,
        );
    }

    /// Делегат mobility-таблицы: `Touch_AddDefaultButton`.
    #[allow(clippy::too_many_arguments)]
    pub fn touch_add_default_button(
        &mut self,
        name: &str,
        texture: &str,
        command: &str,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: [u8; 4],
        round: i32,
        aspect: f32,
        flags: i32,
    ) {
        self.host.touch_add_default_button(
            name, texture, command, x1, y1, x2, x2_dummy(y2), color, round, aspect, flags,
        );
    }

    /// Делегат mobility-таблицы: `Touch_HideButtons(name, hide)`.
    pub fn touch_hide_buttons(&mut self, name: &str, hide: u8) {
        self.host.touch_hide_buttons(name, hide);
    }

    /// Делегат mobility-таблицы: `Touch_RemoveButton(name)`.
    pub fn touch_remove_button(&mut self, name: &str) {
        self.host.touch_remove_button(name);
    }

    /// Делегат mobility-таблицы: `Touch_SetClientOnly(state)`.
    pub fn touch_set_client_only(&mut self, state: u8) {
        self.host.touch_set_client_only(state);
    }

    /// Делегат mobility-таблицы: `Touch_ResetDefaultButtons()`.
    pub fn touch_reset_default_buttons(&mut self) {
        self.host.touch_reset_default_buttons();
    }

    /// Делегат mobility-таблицы: `Sys_Warn` (только формат-строка).
    pub fn sys_warn(&mut self, msg: &str) {
        self.host.sys_warn(msg);
    }

    /// Делегат mobility-таблицы: `ID_SetCustomClientID(id)`.
    pub fn set_custom_client_id(&mut self, id: &str) {
        self.host.set_custom_client_id(id);
    }

    /// C: `Mobile_Init()` — порядок как в оригинале: сначала поиск и вызов
    /// клиентского экспорта `HUD_MobilityInterface` (результат вызова в C
    /// игнорируется), потом команда `vibrate`, потом обе консольные
    /// переменные.
    pub fn mobile_init(&mut self) {
        let export = self.host.mobility_export();
        match export {
            Some(export_fn) => {
                // C: ExportToClient(gMobileEngfuncs);
                unsafe {
                    export_fn(&mut self.engfuncs);
                }
            }
            None => {
                // C: MsgDev(D_INFO, "Mobility interface not found\n");
                self.host.msg_dev(MsgLevel::Info, "Mobility interface not found\n");
            }
        }

        self.host.cmd_add_command("vibrate", "Vibrate for specified time");
        self.vibration_length = Some(
            self.host
                .cvar_get("vibration_length", "1.0", CVAR_ARCHIVE, "Vibration length"),
        );
        self.vibration_enable = Some(
            self.host
                .cvar_get("vibration_enable", "1", CVAR_ARCHIVE, "Enable vibration"),
        );
    }

    /// C: `Mobile_Shutdown()` — только снять команду `vibrate`
    /// (конвары и таблица в оригинале не трогаются).
    pub fn mobile_shutdown(&mut self) {
        self.host.cmd_remove_command("vibrate");
    }
}

// Заглушка-идентичность: в Rust-версии y2 пробрасывается как есть,
// функция оставлена только чтобы не менять сигнатуры делегатов выше.
#[inline]
fn x2_dummy(v: f32) -> f32 {
    v
}

// --- глобальное состояние для C-шимов таблицы ---

/// Состояние, в которое диспатчатся C-функции из [`MobileEngfuncs`]:
/// аналог файловых глобалов, к которым обращаются свободные функции
/// оригинала (`vibration_*`, `cls.creditsFont`, `Android_*`, touch).
pub struct GlobalMobileState {
    pub host: Box<dyn MobileHost>,
    pub platform: Box<dyn MobilePlatform>,
    pub vibration_length: Option<ConVar>,
    pub vibration_enable: Option<ConVar>,
}

static GLOBAL_MOBILE: OnceLock<Mutex<GlobalMobileState>> = OnceLock::new();

/// Зарегистрировать глобальное состояние для табличных шимов.
/// Возвращает `false`, если оно уже было зарегистрировано
/// (один раз на процесс, как файловые глобалы C).
pub fn register_global(state: GlobalMobileState) -> bool {
    GLOBAL_MOBILE.set(Mutex::new(state)).is_ok()
}

fn with_global<R>(f: impl FnOnce(&mut GlobalMobileState) -> R) -> Option<R> {
    let mutex = GLOBAL_MOBILE.get()?;
    let mut guard = mutex.lock().ok()?;
    Some(f(&mut guard))
}

unsafe fn cstr_or_empty(ptr: *const c_char) -> &'static str {
    if ptr.is_null() {
        return "";
    }
    // SAFETY: вызывающая сторона (клиентская DLL / движок) гарантирует
    // валидную NUL-терминированную строку в рамках вызова, как в C.
    match CStr::from_ptr(ptr).to_str() {
        Ok(s) => {
            // Копируем в утечку нельзя: строка живёт только на время шима,
            // поэтому возвращаем срез через временное продление — шимы
            // используют его синхронно до возврата, что соответствует C-вызову.
            // Трансмут в 'static здесь — только чтобы сигнатура не тянула lifetime.
            unsafe { std::mem::transmute::<&str, &'static str>(s) }
        }
        Err(_) => "",
    }
}

unsafe fn read_color(p: *mut u8) -> [u8; 4] {
    if p.is_null() {
        return [0; 4];
    }
    unsafe { [*p, *p.add(1), *p.add(2), *p.add(3)] }
}

unsafe extern "C" fn shim_vibrate(life: f32, flags: c_char) {
    let _ = with_global(|s| {
        vibrate_impl(
            &mut *s.host,
            &mut *s.platform,
            &s.vibration_enable,
            &s.vibration_length,
            life,
            flags,
        );
    });
}

unsafe extern "C" fn shim_enable_text_input(enable: c_int) {
    let _ = with_global(|s| {
        s.host.key_enable_text_input(enable != 0, false);
    });
}

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn shim_touch_add_client_button(
    name: *const c_char,
    texture: *const c_char,
    command: *const c_char,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    color: *mut u8,
    round: c_int,
    aspect: f32,
    flags: c_int,
) {
    let name = cstr_or_empty(name);
    let texture = cstr_or_empty(texture);
    let command = cstr_or_empty(command);
    let color = read_color(color);
    let _ = with_global(|s| {
        s.host.touch_add_client_button(
            name, texture, command, x1, y1, x2, y2, color, round, aspect, flags,
        );
    });
}

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn shim_touch_add_default_button(
    name: *const c_char,
    texture: *const c_char,
    command: *const c_char,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    color: *mut u8,
    round: c_int,
    aspect: f32,
    flags: c_int,
) {
    let name = cstr_or_empty(name);
    let texture = cstr_or_empty(texture);
    let command = cstr_or_empty(command);
    let color = read_color(color);
    let _ = with_global(|s| {
        s.host.touch_add_default_button(
            name, texture, command, x1, y1, x2, y2, color, round, aspect, flags,
        );
    });
}

unsafe extern "C" fn shim_touch_hide_buttons(name: *const c_char, hide: u8) {
    let name = cstr_or_empty(name);
    let _ = with_global(|s| {
        s.host.touch_hide_buttons(name, hide);
    });
}

unsafe extern "C" fn shim_touch_remove_button(name: *const c_char) {
    let name = cstr_or_empty(name);
    let _ = with_global(|s| {
        s.host.touch_remove_button(name);
    });
}

unsafe extern "C" fn shim_touch_set_client_only(state: u8) {
    let _ = with_global(|s| {
        s.host.touch_set_client_only(state);
    });
}

unsafe extern "C" fn shim_touch_reset_default_buttons() {
    let _ = with_global(|s| {
        s.host.touch_reset_default_buttons();
    });
}

unsafe extern "C" fn shim_draw_scaled_character(
    x: c_int,
    y: c_int,
    number: c_int,
    r: c_int,
    g: c_int,
    b: c_int,
    scale: f32,
) -> c_int {
    with_global(|s| draw_scaled_character_impl(&mut *s.host, x, y, number, r, g, b, scale))
        .unwrap_or(0)
}

unsafe extern "C" fn shim_sys_warn(format: *const c_char) {
    let format = cstr_or_empty(format);
    let _ = with_global(|s| {
        s.host.sys_warn(format);
    });
}

unsafe extern "C" fn shim_get_native_object(obj: *const c_char) -> *mut c_void {
    // C: if (!obj) return NULL; — NULL сюда приходит как есть.
    if obj.is_null() {
        return ptr::null_mut();
    }
    let name = cstr_or_empty(obj);
    with_global(|s| get_native_object_impl(&mut *s.platform, Some(name)))
        .unwrap_or_else(ptr::null_mut)
}

unsafe extern "C" fn shim_set_custom_client_id(id: *const c_char) {
    let id = cstr_or_empty(id);
    let _ = with_global(|s| {
        s.host.set_custom_client_id(id);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    #[derive(Default)]
    struct MockHost {
        msgs: Vec<String>,
        dev: Vec<(MsgLevel, String)>,
        sys_warns: Vec<String>,
        text_input: Vec<(bool, bool)>,
        scale: f32,
        char_w: i32,
        char_h: i32,
        valid: bool,
        utf_result: Option<i32>,
        utf_inputs: RefCell<Vec<i32>>,
        char_width_inputs: RefCell<Vec<i32>>,
        pic_set_calls: RefCell<Vec<(i32, i32, i32, i32, i32)>>,
        pic_draw_calls: RefCell<Vec<(i32, i32, i32, i32, WRect)>>,
        commands_added: Vec<(String, String)>,
        commands_removed: Vec<String>,
        cvars_created: Vec<(String, String, u32, String)>,
        touch_calls: Vec<String>,
        has_export: bool,
    }

    impl MockHost {
        fn new() -> Self {
            MockHost {
                scale: 1.0,
                char_w: 10,
                char_h: 16,
                valid: true,
                ..Default::default()
            }
        }
    }

    static EXPORT_CALLS: AtomicUsize = AtomicUsize::new(0);
    static EXPORT_VERSION_OK: AtomicUsize = AtomicUsize::new(0);

    unsafe extern "C" fn fake_export(tbl: *mut MobileEngfuncs) -> c_int {
        EXPORT_CALLS.fetch_add(1, Ordering::SeqCst);
        if !tbl.is_null() && unsafe { (*tbl).version } == MOBILITY_API_VERSION {
            EXPORT_VERSION_OK.fetch_add(1, Ordering::SeqCst);
        }
        0
    }

    impl MobileHost for MockHost {
        fn msg(&mut self, m: &str) {
            self.msgs.push(m.to_string());
        }
        fn msg_dev(&mut self, level: MsgLevel, m: &str) {
            self.dev.push((level, m.to_string()));
        }
        fn sys_warn(&mut self, m: &str) {
            self.sys_warns.push(m.to_string());
        }
        fn key_enable_text_input(&mut self, enable: bool, force: bool) {
            self.text_input.push((enable, force));
        }
        fn hud_scale(&self) -> f32 {
            self.scale
        }
        fn char_width(&self, number: i32) -> i32 {
            self.char_width_inputs.borrow_mut().push(number);
            self.char_w
        }
        fn char_height(&self) -> i32 {
            self.char_h
        }
        fn credits_font_valid(&self) -> bool {
            self.valid
        }
        fn credits_font_texture(&self) -> i32 {
            77
        }
        fn credits_font_rect(&self, _number: i32) -> WRect {
            WRect {
                left: 1,
                right: 11,
                top: 2,
                bottom: 18,
            }
        }
        fn utf_process_char(&self, input: i32) -> i32 {
            self.utf_inputs.borrow_mut().push(input);
            self.utf_result.unwrap_or(input)
        }
        fn pic_set(&mut self, tex: i32, r: i32, g: i32, b: i32, a: i32) {
            self.pic_set_calls.borrow_mut().push((tex, r, g, b, a));
        }
        fn pic_draw_additive(&mut self, x: i32, y: i32, w: i32, h: i32, rc: &WRect) {
            self.pic_draw_calls.borrow_mut().push((x, y, w, h, *rc));
        }
        #[allow(clippy::too_many_arguments)]
        fn touch_add_client_button(
            &mut self,
            name: &str,
            _texture: &str,
            _command: &str,
            _x1: f32,
            _y1: f32,
            _x2: f32,
            _y2: f32,
            _color: [u8; 4],
            _round: i32,
            _aspect: f32,
            _flags: i32,
        ) {
            self.touch_calls.push(format!("add_client:{name}"));
        }
        fn touch_hide_buttons(&mut self, name: &str, hide: u8) {
            self.touch_calls.push(format!("hide:{name}:{hide}"));
        }
        fn touch_remove_button(&mut self, name: &str) {
            self.touch_calls.push(format!("remove:{name}"));
        }
        fn touch_set_client_only(&mut self, state: u8) {
            self.touch_calls.push(format!("client_only:{state}"));
        }
        fn touch_reset_default_buttons(&mut self) {
            self.touch_calls.push("reset_defaults".to_string());
        }
        fn set_custom_client_id(&mut self, id: &str) {
            self.touch_calls.push(format!("client_id:{id}"));
        }
        fn cmd_add_command(&mut self, name: &str, help: &str) {
            self.commands_added
                .push((name.to_string(), help.to_string()));
        }
        fn cmd_remove_command(&mut self, name: &str) {
            self.commands_removed.push(name.to_string());
        }
        fn cvar_get(&mut self, name: &str, default: &str, flags: u32, help: &str) -> ConVar {
            self.cvars_created.push((
                name.to_string(),
                default.to_string(),
                flags,
                help.to_string(),
            ));
            ConVar::new(name, default, flags, help)
        }
        fn mobility_export(&mut self) -> Option<MobilityInterfaceFn> {
            if self.has_export {
                Some(fake_export)
            } else {
                None
            }
        }
    }

    #[derive(Clone, Default)]
    struct MockPlatform {
        vibrated: Arc<Mutex<Vec<(f32, i8)>>>,
        native_queries: Arc<Mutex<Vec<String>>>,
        native_ptr: usize,
    }

    impl MobilePlatform for MockPlatform {
        fn vibrate(&mut self, life: f32, flags: i8) {
            self.vibrated.lock().unwrap().push((life, flags));
        }
        fn get_native_object(&mut self, obj: &str) -> *mut c_void {
            self.native_queries.lock().unwrap().push(obj.to_string());
            self.native_ptr as *mut c_void
        }
    }

    fn make_client() -> MobileClient<MockHost, MockPlatform> {
        let mut c = MobileClient::new(MockHost::new(), MockPlatform::default());
        c.mobile_init();
        c
    }

    fn set_vibration(c: &mut MobileClient<MockHost, MockPlatform>, enable: i32, length: f32) {
        let mut e = ConVar::new("vibration_enable", "1", CVAR_ARCHIVE, "");
        e.integer = enable;
        e.value = enable as f32;
        let mut l = ConVar::new("vibration_length", "1.0", CVAR_ARCHIVE, "");
        l.value = length;
        c.vibration_enable = Some(e);
        c.vibration_length = Some(l);
    }

    #[test]
    fn q_atof_parses_prefix_like_c_atof() {
        assert_eq!(q_atof("2.5"), 2.5);
        assert_eq!(q_atof("2.5xyz"), 2.5);
        assert_eq!(q_atof("  -3"), -3.0);
        assert_eq!(q_atof("abc"), 0.0);
        assert_eq!(q_atof(""), 0.0);
        assert_eq!(q_atof(".5"), 0.5);
        assert_eq!(q_atof("1e2x"), 100.0);
        assert_eq!(q_atof("1e"), 1.0);
        assert_eq!(q_atof("-"), 0.0);
        assert_eq!(q_atof("+4.25rest"), 4.25);
    }

    #[test]
    fn vibrate_disabled_does_nothing() {
        let mut c = make_client();
        // make_client -> mobile_init без экспорта: C пишет
        // MsgDev(D_INFO, "Mobility interface not found\n") — сбрасываем
        // init-лог, чтобы проверять только сообщения самой вибрации.
        c.host.dev.clear();
        set_vibration(&mut c, 0, 2.0);
        c.pfn_vibrate(0.5, VIBRATE_NORMAL);
        assert!(c.platform.vibrated.lock().unwrap().is_empty());
        assert!(c.host.dev.is_empty());
        // C: проверка !vibration_enable идёт ДО life < 0, поэтому
        // отключённая вибрация с отрицательным временем тоже молчит.
        c.pfn_vibrate(-1.0, VIBRATE_NORMAL);
        assert!(c.platform.vibrated.lock().unwrap().is_empty());
        assert!(c.host.dev.is_empty());
    }

    #[test]
    fn vibrate_negative_warns_and_does_not_call_platform() {
        let mut c = make_client();
        // См. vibrate_disabled_does_nothing: убрать D_INFO из mobile_init.
        c.host.dev.clear();
        set_vibration(&mut c, 1, 1.0);
        c.pfn_vibrate(-1.5, VIBRATE_NORMAL);
        assert!(c.platform.vibrated.lock().unwrap().is_empty());
        assert_eq!(c.host.dev.len(), 1);
        assert_eq!(c.host.dev[0].0, MsgLevel::Warn);
        assert_eq!(c.host.dev[0].1, "Negative vibrate time: -1.500000\n");
    }

    #[test]
    fn vibrate_scales_life_by_vibration_length() {
        let mut c = make_client();
        set_vibration(&mut c, 1, 2.0);
        c.pfn_vibrate(0.5, VIBRATE_NORMAL);
        assert_eq!(
            *c.platform.vibrated.lock().unwrap(),
            vec![(1.0f32, VIBRATE_NORMAL)]
        );
    }

    #[test]
    fn vibrate_command_usage_and_happy_path() {
        let mut c = make_client();
        c.vibrate_f(&["vibrate"]);
        c.vibrate_f(&["vibrate", "1", "extra"]);
        assert_eq!(c.host.msgs.len(), 2);
        assert!(c.host.msgs.iter().all(|m| m == "Usage: vibrate <time>\n"));
        assert!(c.platform.vibrated.lock().unwrap().is_empty());

        // vibration_length после mobile_init = 1.0
        c.vibrate_f(&["vibrate", "0.25"]);
        assert_eq!(
            *c.platform.vibrated.lock().unwrap(),
            vec![(0.25f32, VIBRATE_NORMAL)]
        );
    }

    #[test]
    fn enable_text_input_forwards_with_force_false() {
        let mut c = make_client();
        c.pfn_enable_text_input(1);
        c.pfn_enable_text_input(0);
        c.pfn_enable_text_input(-3);
        assert_eq!(
            c.host.text_input,
            vec![(true, false), (false, false), (true, false)]
        );
    }

    #[test]
    fn draw_scaled_character_happy_path() {
        let mut c = make_client();
        c.host.scale = 0.5;
        // width = 10 * 2.0 * 0.5 = 10; height = 16 * 2.0 * 0.5 = 16
        // x = 10 * 0.5 = 5; y = 20 * 0.5 = 10
        let w = c.pfn_draw_scaled_character(10, 20, 65, 255, 128, 0, 2.0);
        assert_eq!(w, 10);
        assert_eq!(
            *c.host.pic_set_calls.borrow(),
            vec![(77, 255, 128, 0, 255)]
        );
        let draws = c.host.pic_draw_calls.borrow();
        assert_eq!(draws.len(), 1);
        assert_eq!((draws[0].0, draws[0].1, draws[0].2, draws[0].3), (5, 10, 10, 16));
        assert_eq!(draws[0].4.left, 1);
        // char_width вызван с исходным number (до маски), utf — с маской.
        assert_eq!(*c.host.char_width_inputs.borrow(), vec![65]);
        assert_eq!(*c.host.utf_inputs.borrow(), vec![65]);
    }

    #[test]
    fn draw_scaled_character_masks_number_before_utf() {
        let mut c = make_client();
        let w = c.pfn_draw_scaled_character(0, 0, 65 + 256, 0, 0, 0, 1.0);
        assert_eq!(w, 10);
        assert_eq!(*c.host.utf_inputs.borrow(), vec![65]);
    }

    #[test]
    fn draw_scaled_character_invalid_font_returns_zero() {
        let mut c = make_client();
        c.host.valid = false;
        assert_eq!(c.pfn_draw_scaled_character(0, 0, 65, 0, 0, 0, 1.0), 0);
        assert!(c.host.pic_set_calls.borrow().is_empty());
        assert!(c.host.pic_draw_calls.borrow().is_empty());
        // C вычисляет width/height до проверки valid: char_width уже дёрнут.
        assert_eq!(*c.host.char_width_inputs.borrow(), vec![65]);
    }

    #[test]
    fn draw_scaled_character_control_char_returns_zero() {
        let mut c = make_client();
        c.host.utf_result = Some(10);
        assert_eq!(c.pfn_draw_scaled_character(0, 0, 65, 0, 0, 0, 1.0), 0);
        assert!(c.host.pic_draw_calls.borrow().is_empty());
    }

    #[test]
    fn draw_scaled_character_offscreen_top_returns_zero() {
        let mut c = make_client();
        // hud_scale=1, scale=1 -> height=16; y=-100 < -16
        assert_eq!(c.pfn_draw_scaled_character(0, -100, 65, 0, 0, 0, 1.0), 0);
        assert!(c.host.pic_draw_calls.borrow().is_empty());
        // y == -height не отрезается (условие строгое <)
        assert_eq!(c.pfn_draw_scaled_character(0, -16, 65, 0, 0, 0, 1.0), 10);
    }

    #[test]
    fn get_native_object_null_skips_backend() {
        let mut c = make_client();
        c.platform.native_ptr = 0x1234;
        assert!(c.pfn_get_native_object(None).is_null());
        assert!(c.platform.native_queries.lock().unwrap().is_empty());

        let p = c.pfn_get_native_object(Some("window"));
        assert_eq!(p as usize, 0x1234);
        assert_eq!(
            *c.platform.native_queries.lock().unwrap(),
            vec!["window".to_string()]
        );
    }

    #[test]
    fn mobile_init_without_export_logs_and_registers() {
        let mut c = MobileClient::new(MockHost::new(), MockPlatform::default());
        c.mobile_init();
        assert_eq!(c.host.dev.len(), 1);
        assert_eq!(c.host.dev[0].0, MsgLevel::Info);
        assert_eq!(c.host.dev[0].1, "Mobility interface not found\n");
        assert_eq!(
            c.host.commands_added,
            vec![("vibrate".to_string(), "Vibrate for specified time".to_string())]
        );
        assert_eq!(c.host.cvars_created.len(), 2);
        assert_eq!(c.host.cvars_created[0].0, "vibration_length");
        assert_eq!(c.host.cvars_created[0].1, "1.0");
        assert_eq!(c.host.cvars_created[0].2, CVAR_ARCHIVE);
        assert_eq!(c.host.cvars_created[1].0, "vibration_enable");
        assert_eq!(c.host.cvars_created[1].1, "1");
        let len = c.vibration_length.unwrap();
        assert_eq!(len.value, 1.0);
        let en = c.vibration_enable.unwrap();
        assert_eq!(en.integer, 1);
        assert_eq!(en.value, 1.0);
    }

    #[test]
    fn mobile_init_with_export_calls_it_with_table() {
        EXPORT_CALLS.store(0, Ordering::SeqCst);
        EXPORT_VERSION_OK.store(0, Ordering::SeqCst);
        let mut host = MockHost::new();
        host.has_export = true;
        let mut c = MobileClient::new(host, MockPlatform::default());
        c.mobile_init();
        assert_eq!(EXPORT_CALLS.load(Ordering::SeqCst), 1);
        assert_eq!(EXPORT_VERSION_OK.load(Ordering::SeqCst), 1);
        assert!(c.host.dev.is_empty());
        assert_eq!(c.engfuncs.version, MOBILITY_API_VERSION);
    }

    #[test]
    fn mobile_shutdown_removes_only_vibrate_command() {
        let mut c = make_client();
        let before_len = c.vibration_length.clone();
        c.mobile_shutdown();
        assert_eq!(c.host.commands_removed, vec!["vibrate".to_string()]);
        assert_eq!(c.vibration_length, before_len);
        assert!(c.vibration_enable.is_some());
    }

    #[test]
    fn engfuncs_table_is_fully_populated() {
        let t = MobileEngfuncs::new();
        assert_eq!(t.version, 2);
        assert_ne!(t.pfn_vibrate as usize, 0);
        assert_ne!(t.pfn_enable_text_input as usize, 0);
        assert_ne!(t.pfn_touch_add_client_button as usize, 0);
        assert_ne!(t.pfn_touch_add_default_button as usize, 0);
        assert_ne!(t.pfn_touch_hide_buttons as usize, 0);
        assert_ne!(t.pfn_touch_remove_button as usize, 0);
        assert_ne!(t.pfn_touch_set_client_only as usize, 0);
        assert_ne!(t.pfn_touch_reset_default_buttons as usize, 0);
        assert_ne!(t.pfn_draw_scaled_character as usize, 0);
        assert_ne!(t.pfn_sys_warn as usize, 0);
        assert_ne!(t.pfn_get_native_object as usize, 0);
        assert_ne!(t.pfn_set_custom_client_id as usize, 0);
    }

    #[test]
    fn touch_and_id_delegates_forward_to_host() {
        let mut c = make_client();
        c.touch_add_client_button("b", "t.tga", "+use", 0.0, 0.0, 1.0, 1.0, [1, 2, 3, 4], 2, 1.0, 0);
        c.touch_hide_buttons("b", 1);
        c.touch_remove_button("b");
        c.touch_set_client_only(1);
        c.touch_reset_default_buttons();
        c.set_custom_client_id("my-id");
        c.sys_warn("careful");
        assert_eq!(
            c.host.touch_calls,
            vec![
                "add_client:b".to_string(),
                "hide:b:1".to_string(),
                "remove:b".to_string(),
                "client_only:1".to_string(),
                "reset_defaults".to_string(),
                "client_id:my-id".to_string(),
            ]
        );
        assert_eq!(c.host.sys_warns, vec!["careful".to_string()]);
    }

    #[test]
    fn global_shims_dispatch_to_registered_state() {
        let platform = MockPlatform {
            native_ptr: 0x4321,
            ..Default::default()
        };
        let vibrated = platform.vibrated.clone();
        let queries = platform.native_queries.clone();
        let mut host = MockHost::new();
        host.scale = 1.0;
        let state = GlobalMobileState {
            host: Box::new(host),
            platform: Box::new(platform),
            vibration_length: Some(ConVar::new("vibration_length", "2.0", CVAR_ARCHIVE, "")),
            vibration_enable: Some(ConVar::new("vibration_enable", "1", CVAR_ARCHIVE, "")),
        };
        // Регистрируется один раз на процесс; повторный вызов вернёт false.
        let _ = register_global(state);

        let t = MobileEngfuncs::new();
        unsafe {
            (t.pfn_vibrate)(0.5, VIBRATE_NORMAL as c_char);
            (t.pfn_enable_text_input)(1);
        }
        assert_eq!(*vibrated.lock().unwrap(), vec![(1.0f32, VIBRATE_NORMAL)]);

        let p = unsafe { (t.pfn_get_native_object)(ptr::null()) };
        assert!(p.is_null());
        assert!(queries.lock().unwrap().is_empty());
    }
}
