//! Порт `xash3d/engine/client/keys.c` (882 строки) — консольные клавиши:
//! таблица имён клавиш, привязки (`bind`), преобразование имя ↔ номер,
//! диспетчер `Key_Event` и разбор `+cmd`/`-cmd` при down/up.
//!
//! Соответствие C → Rust:
//! - глобальный `keys[256]` (`engine_key_t`) → [`KeyState::keys`];
//! - поля `cls.key_dest`, `cls.keybind_changed`, `host.state` → поля
//!   [`KeyState`] (`host_state` — зеркало, интегратор синхронизирует из
//!   настоящего `host.state`);
//! - `binding: const char *` → `Option<String>` (owned, аналог `copystring`);
//! - `Key_KeynumToString` со статическим буфером → owned `String`;
//! - `file_t *` в `Key_WriteBindings` → возвращаемая `String`;
//! - `Cmd_Argc`/`Cmd_Argv(i)` → срез `argv: &[&str]`, где `argv[0]` — имя
//!   команды (как в C: `Argv(1)` — первый параметр);
//! - вызовы движка/консоли/клиента/VGUI/touch/UI → трейтом [`KeyHooks`] +
//!   минимальными типами ниже. Всё внешнее помечено `integrator: dedup`.
//!
//! Файл целиком под `#ifndef XASH_DEDICATED` в C; dedicated-вариант здесь
//! не нужен (standalone-крейт сам по себе только клиентская логика).
//!
//! Отличия ради безопасности (поведение на валидных входах совпадает):
//! номера ключей вне `0..=255` в state-методах — no-op/`None`/`false`
//! (в C это UB), строки привязок не обрезаются по `cmd[1024]`.

#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

use std::os::raw::c_int;

// ==== константы из engine/keydefs.h (integrator: dedup) ====
// Полный список `#define K_*` оттуда; таблица keynames ссылается на эти.

/// integrator: dedup — C: `#define K_TAB 9`
pub const K_TAB: c_int = 9;
/// integrator: dedup — C: `#define K_ENTER 13`
pub const K_ENTER: c_int = 13;
/// integrator: dedup — C: `#define K_ESCAPE 27`
pub const K_ESCAPE: c_int = 27;
/// integrator: dedup — C: `#define K_SPACE 32`
pub const K_SPACE: c_int = 32;

/// integrator: dedup — C: `#define K_BACKSPACE 127`
pub const K_BACKSPACE: c_int = 127;
/// integrator: dedup — C: `#define K_UPARROW 128`
pub const K_UPARROW: c_int = 128;
/// integrator: dedup — C: `#define K_DOWNARROW 129`
pub const K_DOWNARROW: c_int = 129;
/// integrator: dedup — C: `#define K_LEFTARROW 130`
pub const K_LEFTARROW: c_int = 130;
/// integrator: dedup — C: `#define K_RIGHTARROW 131`
pub const K_RIGHTARROW: c_int = 131;

/// integrator: dedup — C: `#define K_ALT 132`
pub const K_ALT: c_int = 132;
/// integrator: dedup — C: `#define K_CTRL 133`
pub const K_CTRL: c_int = 133;
/// integrator: dedup — C: `#define K_SHIFT 134`
pub const K_SHIFT: c_int = 134;
/// integrator: dedup — C: `#define K_F1 135`
pub const K_F1: c_int = 135;
/// integrator: dedup — C: `#define K_F2 136`
pub const K_F2: c_int = 136;
/// integrator: dedup — C: `#define K_F3 137`
pub const K_F3: c_int = 137;
/// integrator: dedup — C: `#define K_F4 138`
pub const K_F4: c_int = 138;
/// integrator: dedup — C: `#define K_F5 139`
pub const K_F5: c_int = 139;
/// integrator: dedup — C: `#define K_F6 140`
pub const K_F6: c_int = 140;
/// integrator: dedup — C: `#define K_F7 141`
pub const K_F7: c_int = 141;
/// integrator: dedup — C: `#define K_F8 142`
pub const K_F8: c_int = 142;
/// integrator: dedup — C: `#define K_F9 143`
pub const K_F9: c_int = 143;
/// integrator: dedup — C: `#define K_F10 144`
pub const K_F10: c_int = 144;
/// integrator: dedup — C: `#define K_F11 145`
pub const K_F11: c_int = 145;
/// integrator: dedup — C: `#define K_F12 146`
pub const K_F12: c_int = 146;
/// integrator: dedup — C: `#define K_INS 147`
pub const K_INS: c_int = 147;
/// integrator: dedup — C: `#define K_DEL 148`
pub const K_DEL: c_int = 148;
/// integrator: dedup — C: `#define K_PGDN 149`
pub const K_PGDN: c_int = 149;
/// integrator: dedup — C: `#define K_PGUP 150`
pub const K_PGUP: c_int = 150;
/// integrator: dedup — C: `#define K_HOME 151`
pub const K_HOME: c_int = 151;
/// integrator: dedup — C: `#define K_END 152`
pub const K_END: c_int = 152;

/// integrator: dedup — C: `#define K_KP_HOME 160`
pub const K_KP_HOME: c_int = 160;
/// integrator: dedup — C: `#define K_KP_UPARROW 161`
pub const K_KP_UPARROW: c_int = 161;
/// integrator: dedup — C: `#define K_KP_PGUP 162`
pub const K_KP_PGUP: c_int = 162;
/// integrator: dedup — C: `#define K_KP_LEFTARROW 163`
pub const K_KP_LEFTARROW: c_int = 163;
/// integrator: dedup — C: `#define K_KP_5 164`
pub const K_KP_5: c_int = 164;
/// integrator: dedup — C: `#define K_KP_RIGHTARROW 165`
pub const K_KP_RIGHTARROW: c_int = 165;
/// integrator: dedup — C: `#define K_KP_END 166`
pub const K_KP_END: c_int = 166;
/// integrator: dedup — C: `#define K_KP_DOWNARROW 167`
pub const K_KP_DOWNARROW: c_int = 167;
/// integrator: dedup — C: `#define K_KP_PGDN 168`
pub const K_KP_PGDN: c_int = 168;
/// integrator: dedup — C: `#define K_KP_ENTER 169`
pub const K_KP_ENTER: c_int = 169;
/// integrator: dedup — C: `#define K_KP_INS 170`
pub const K_KP_INS: c_int = 170;
/// integrator: dedup — C: `#define K_KP_DEL 171`
pub const K_KP_DEL: c_int = 171;
/// integrator: dedup — C: `#define K_KP_SLASH 172`
pub const K_KP_SLASH: c_int = 172;
/// integrator: dedup — C: `#define K_KP_MINUS 173`
pub const K_KP_MINUS: c_int = 173;
/// integrator: dedup — C: `#define K_KP_PLUS 174`
pub const K_KP_PLUS: c_int = 174;
/// integrator: dedup — C: `#define K_CAPSLOCK 175`
pub const K_CAPSLOCK: c_int = 175;
/// integrator: dedup — C: `#define K_KP_NUMLOCK 176` (в таблице keynames нет)
pub const K_KP_NUMLOCK: c_int = 176;
/// integrator: dedup — C: `#define K_WIN 177` (в таблице keynames нет)
pub const K_WIN: c_int = 177;

/// integrator: dedup — C: `#define K_JOY1 203`
pub const K_JOY1: c_int = 203;
/// integrator: dedup — C: `#define K_JOY2 204`
pub const K_JOY2: c_int = 204;
/// integrator: dedup — C: `#define K_JOY3 205`
pub const K_JOY3: c_int = 205;
/// integrator: dedup — C: `#define K_JOY4 206`
pub const K_JOY4: c_int = 206;

/// integrator: dedup — C: `#define K_AUX1 207`
pub const K_AUX1: c_int = 207;
/// integrator: dedup — C: `#define K_A_BUTTON K_AUX1`
pub const K_A_BUTTON: c_int = K_AUX1;
/// integrator: dedup — C: `#define K_AUX2 208`
pub const K_AUX2: c_int = 208;
/// integrator: dedup — C: `#define K_B_BUTTON K_AUX2`
pub const K_B_BUTTON: c_int = K_AUX2;
/// integrator: dedup — C: `#define K_AUX3 209`
pub const K_AUX3: c_int = 209;
/// integrator: dedup — C: `#define K_X_BUTTON K_AUX3`
pub const K_X_BUTTON: c_int = K_AUX3;
/// integrator: dedup — C: `#define K_AUX4 210`
pub const K_AUX4: c_int = 210;
/// integrator: dedup — C: `#define K_Y_BUTTON K_AUX4`
pub const K_Y_BUTTON: c_int = K_AUX4;
/// integrator: dedup — C: `#define K_AUX5 211`
pub const K_AUX5: c_int = 211;
/// integrator: dedup — C: `#define K_L1_BUTTON K_AUX5`
pub const K_L1_BUTTON: c_int = K_AUX5;
/// integrator: dedup — C: `#define K_AUX6 212`
pub const K_AUX6: c_int = 212;
/// integrator: dedup — C: `#define K_R1_BUTTON K_AUX6`
pub const K_R1_BUTTON: c_int = K_AUX6;
/// integrator: dedup — C: `#define K_AUX7 213`
pub const K_AUX7: c_int = 213;
/// integrator: dedup — C: `#define K_BACK_BUTTON K_AUX7`
pub const K_BACK_BUTTON: c_int = K_AUX7;
/// integrator: dedup — C: `#define K_AUX8 214`
pub const K_AUX8: c_int = 214;
/// integrator: dedup — C: `#define K_MODE_BUTTON K_AUX8`
pub const K_MODE_BUTTON: c_int = K_AUX8;
/// integrator: dedup — C: `#define K_AUX9 215`
pub const K_AUX9: c_int = 215;
/// integrator: dedup — C: `#define K_START_BUTTON K_AUX9`
pub const K_START_BUTTON: c_int = K_AUX9;
/// integrator: dedup — C: `#define K_AUX10 216`
pub const K_AUX10: c_int = 216;
/// integrator: dedup — C: `#define K_LSTICK K_AUX10`
pub const K_LSTICK: c_int = K_AUX10;
/// integrator: dedup — C: `#define K_AUX11 217`
pub const K_AUX11: c_int = 217;
/// integrator: dedup — C: `#define K_RSTICK K_AUX11`
pub const K_RSTICK: c_int = K_AUX11;
/// integrator: dedup — C: `#define K_AUX12 218`
pub const K_AUX12: c_int = 218;
/// integrator: dedup — C: `#define K_L2_BUTTON K_AUX12`
pub const K_L2_BUTTON: c_int = K_AUX12;
/// integrator: dedup — C: `#define K_AUX13 219`
pub const K_AUX13: c_int = 219;
/// integrator: dedup — C: `#define K_R2_BUTTON K_AUX13`
pub const K_R2_BUTTON: c_int = K_AUX13;
/// integrator: dedup — C: `#define K_AUX14 220`
pub const K_AUX14: c_int = 220;
/// integrator: dedup — C: `#define K_C_BUTTON K_AUX14`
pub const K_C_BUTTON: c_int = K_AUX14;
/// integrator: dedup — C: `#define K_AUX15 221`
pub const K_AUX15: c_int = 221;
/// integrator: dedup — C: `#define K_Z_BUTTON K_AUX15`
pub const K_Z_BUTTON: c_int = K_AUX15;
/// integrator: dedup — C: `#define K_AUX16 222`
pub const K_AUX16: c_int = 222;
/// integrator: dedup — C: `#define K_AUX17 223`
pub const K_AUX17: c_int = 223;
/// integrator: dedup — C: `#define K_AUX18 224`
pub const K_AUX18: c_int = 224;
/// integrator: dedup — C: `#define K_AUX19 225`
pub const K_AUX19: c_int = 225;
/// integrator: dedup — C: `#define K_AUX20 226`
pub const K_AUX20: c_int = 226;
/// integrator: dedup — C: `#define K_AUX21 227`
pub const K_AUX21: c_int = 227;
/// integrator: dedup — C: `#define K_AUX22 228`
pub const K_AUX22: c_int = 228;
/// integrator: dedup — C: `#define K_AUX23 229`
pub const K_AUX23: c_int = 229;
/// integrator: dedup — C: `#define K_AUX24 230`
pub const K_AUX24: c_int = 230;
/// integrator: dedup — C: `#define K_AUX25 231`
pub const K_AUX25: c_int = 231;
/// integrator: dedup — C: `#define K_AUX26 232`
pub const K_AUX26: c_int = 232;
/// integrator: dedup — C: `#define K_AUX27 233`
pub const K_AUX27: c_int = 233;
/// integrator: dedup — C: `#define K_AUX28 234`
pub const K_AUX28: c_int = 234;
/// integrator: dedup — C: `#define K_AUX29 235`
pub const K_AUX29: c_int = 235;
/// integrator: dedup — C: `#define K_AUX30 236`
pub const K_AUX30: c_int = 236;
/// integrator: dedup — C: `#define K_AUX31 237`
pub const K_AUX31: c_int = 237;
/// integrator: dedup — C: `#define K_AUX32 238`
pub const K_AUX32: c_int = 238;
/// integrator: dedup — C: `#define K_MWHEELDOWN 239`
pub const K_MWHEELDOWN: c_int = 239;
/// integrator: dedup — C: `#define K_MWHEELUP 240`
pub const K_MWHEELUP: c_int = 240;

/// integrator: dedup — C: `#define K_PAUSE 255`
pub const K_PAUSE: c_int = 255;
/// integrator: dedup — C: `#define K_MOUSE1 241`
pub const K_MOUSE1: c_int = 241;
/// integrator: dedup — C: `#define K_MOUSE2 243` (да, порядок мыши перепутан: 243 > 242)
pub const K_MOUSE2: c_int = 243;
/// integrator: dedup — C: `#define K_MOUSE3 242`
pub const K_MOUSE3: c_int = 242;
/// integrator: dedup — C: `#define K_MOUSE4 244`
pub const K_MOUSE4: c_int = 244;
/// integrator: dedup — C: `#define K_MOUSE5 245`
pub const K_MOUSE5: c_int = 245;

/// integrator: dedup — C: `#define MAX_STRING 256` (`common/common.h`),
/// размер буфера `string command` в `Key_WriteBindings`.
pub const MAX_STRING: usize = 256;

// ==== минимальные enum-типы движка (integrator: dedup) ====

/// integrator: dedup — C: `typedef enum { HOST_INIT, ... } host_state`
/// (`common/common.h`). Нужен только для сравнения с `HOST_INIT`
/// в `Key_SetBinding`; остальные варианты даны для полноты.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum host_state {
    /// C: `HOST_INIT = 0` // initialize operations
    #[default]
    HOST_INIT = 0,
    /// C: `HOST_FRAME` // host running
    HOST_FRAME = 1,
    /// C: `HOST_SHUTDOWN` // shutdown operations
    HOST_SHUTDOWN = 2,
    /// C: `HOST_ERR_FATAL` // sys error
    HOST_ERR_FATAL = 3,
    /// C: `HOST_SLEEP` // sleeped by different reason, e.g. minimize window
    HOST_SLEEP = 4,
    /// C: `HOST_NOFOCUS` // same as HOST_FRAME, but disable mouse
    HOST_NOFOCUS = 5,
    /// C: `HOST_RESTART` // during the changes video mode
    HOST_RESTART = 6,
    /// C: `HOST_CRASHED` // an exception handler called
    HOST_CRASHED = 7,
}

/// integrator: dedup — C: `typedef enum { key_console, key_game, key_menu,
/// key_message } keydest_t` (`common/common.h`). `cls.key_dest`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum keydest_t {
    /// C: `key_console = 0`
    #[default]
    key_console = 0,
    /// C: `key_game`
    key_game = 1,
    /// C: `key_menu`
    key_menu = 2,
    /// C: `key_message`
    key_message = 3,
}

impl keydest_t {
    /// C-enum как `int`.
    pub fn as_c_int(self) -> c_int {
        self as c_int
    }
    /// Обратное преобразование; `None` вне 0..=3 (ветка `Host_Error`
    /// в `Key_SetKeyDest`).
    pub fn from_c_int(v: c_int) -> Option<keydest_t> {
        match v {
            0 => Some(keydest_t::key_console),
            1 => Some(keydest_t::key_game),
            2 => Some(keydest_t::key_menu),
            3 => Some(keydest_t::key_message),
            _ => None,
        }
    }
}

/// integrator: dedup — C: `typedef enum { ca_uninitialized, ...,
/// ca_cinematic } connstate_t` (`client/client.h`). `cls.state`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum connstate_t {
    /// C: `ca_uninitialized = 0`
    #[default]
    ca_uninitialized = 0,
    /// C: `ca_disconnected` // not talking to a server
    ca_disconnected = 1,
    /// C: `ca_connecting` // sending request packets to the server
    ca_connecting = 2,
    /// C: `ca_connected` // netchan_t established, waiting for svc_serverdata
    ca_connected = 3,
    /// C: `ca_active` // game views should be displayed
    ca_active = 4,
    /// C: `ca_cinematic` // playing a cinematic, not connected to a server
    ca_cinematic = 5,
}

// ==== структуры из keys.c / input.h ====

/// C: `typedef struct key_s { qboolean down; int repeats;
/// const char *binding; } engine_key_t;` (keys.c). `binding` здесь owned:
/// `Some` ≡ ненулевой указатель из `copystring`, пустая строка не хранится.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct engine_key_t {
    /// C: `qboolean down`
    pub down: bool,
    /// C: `int repeats; // if > 1, it is autorepeating`
    pub repeats: c_int,
    /// C: `const char *binding`
    pub binding: Option<String>,
}

/// C: `typedef struct keyname_s { char *name; int keynum;
/// const char *binding; } keyname_t;` (`client/input.h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct keyname_t {
    /// C: `char *name; // key name`
    pub name: &'static str,
    /// C: `int keynum; // key number`
    pub keynum: c_int,
    /// C: `const char *binding; // default bind`
    pub binding: &'static str,
}

/// C: глобальная `keynames[]` (keys.c) — точно, без терминатора `{NULL,0,NULL}`
/// (его роль играет срез). integrator: dedup таблицы нет — это ядро файла.
pub const KEYNAMES: &[keyname_t] = &[
    keyname_t { name: "TAB", keynum: K_TAB, binding: "" },
    keyname_t { name: "ENTER", keynum: K_ENTER, binding: "" },
    keyname_t { name: "ESCAPE", keynum: K_ESCAPE, binding: "cancelselect" }, // hardcoded
    keyname_t { name: "SPACE", keynum: K_SPACE, binding: "+moveup" },
    keyname_t { name: "BACKSPACE", keynum: K_BACKSPACE, binding: "" },
    keyname_t { name: "UPARROW", keynum: K_UPARROW, binding: "+forward" },
    keyname_t { name: "DOWNARROW", keynum: K_DOWNARROW, binding: "+back" },
    keyname_t { name: "LEFTARROW", keynum: K_LEFTARROW, binding: "+left" },
    keyname_t { name: "RIGHTARROW", keynum: K_RIGHTARROW, binding: "+right" },
    keyname_t { name: "ALT", keynum: K_ALT, binding: "+strafe" },
    keyname_t { name: "CTRL", keynum: K_CTRL, binding: "+attack" },
    keyname_t { name: "SHIFT", keynum: K_SHIFT, binding: "+speed" }, // replace with +attack2 ?
    keyname_t { name: "CAPSLOCK", keynum: K_CAPSLOCK, binding: "" },
    keyname_t { name: "F1", keynum: K_F1, binding: "cmd help" },
    keyname_t { name: "F2", keynum: K_F2, binding: "menu_savegame" },
    keyname_t { name: "F3", keynum: K_F3, binding: "menu_loadgame" },
    keyname_t { name: "F4", keynum: K_F4, binding: "menu_keys" },
    keyname_t { name: "F5", keynum: K_F5, binding: "menu_startserver" },
    keyname_t { name: "F6", keynum: K_F6, binding: "savequick" },
    keyname_t { name: "F7", keynum: K_F7, binding: "loadquick" },
    keyname_t { name: "F8", keynum: K_F8, binding: "stop" },
    keyname_t { name: "F9", keynum: K_F9, binding: "" },
    keyname_t { name: "F10", keynum: K_F10, binding: "menu_quit" },
    keyname_t { name: "F11", keynum: K_F11, binding: "" },
    keyname_t { name: "F12", keynum: K_F12, binding: "screenshot" },
    keyname_t { name: "INS", keynum: K_INS, binding: "" },
    keyname_t { name: "DEL", keynum: K_DEL, binding: "+lookdown" },
    keyname_t { name: "PGDN", keynum: K_PGDN, binding: "+lookup" },
    keyname_t { name: "PGUP", keynum: K_PGUP, binding: "" },
    keyname_t { name: "HOME", keynum: K_HOME, binding: "" },
    keyname_t { name: "END", keynum: K_END, binding: "centerview" },
    // mouse buttouns (орфография комментария — как в C)
    keyname_t { name: "MOUSE1", keynum: K_MOUSE1, binding: "+attack" },
    keyname_t { name: "MOUSE2", keynum: K_MOUSE2, binding: "+attack2" },
    keyname_t { name: "MOUSE3", keynum: K_MOUSE3, binding: "" },
    keyname_t { name: "MOUSE4", keynum: K_MOUSE4, binding: "" },
    keyname_t { name: "MOUSE5", keynum: K_MOUSE5, binding: "" },
    keyname_t { name: "MWHEELUP", keynum: K_MWHEELUP, binding: "" },
    keyname_t { name: "MWHEELDOWN", keynum: K_MWHEELDOWN, binding: "" },
    // digital keyboard
    keyname_t { name: "KP_HOME", keynum: K_KP_HOME, binding: "" },
    keyname_t { name: "KP_UPARROW", keynum: K_KP_UPARROW, binding: "+forward" },
    keyname_t { name: "KP_PGUP", keynum: K_KP_PGUP, binding: "" },
    keyname_t { name: "KP_LEFTARROW", keynum: K_KP_LEFTARROW, binding: "+left" },
    keyname_t { name: "KP_5", keynum: K_KP_5, binding: "" },
    keyname_t { name: "KP_RIGHTARROW", keynum: K_KP_RIGHTARROW, binding: "+right" },
    keyname_t { name: "KP_END", keynum: K_KP_END, binding: "centerview" },
    keyname_t { name: "KP_DOWNARROW", keynum: K_KP_DOWNARROW, binding: "+back" },
    keyname_t { name: "KP_PGDN", keynum: K_KP_PGDN, binding: "+lookup" },
    keyname_t { name: "KP_ENTER", keynum: K_KP_ENTER, binding: "" },
    keyname_t { name: "KP_INS", keynum: K_KP_INS, binding: "" },
    keyname_t { name: "KP_DEL", keynum: K_KP_DEL, binding: "+lookdown" },
    keyname_t { name: "KP_SLASH", keynum: K_KP_SLASH, binding: "" },
    keyname_t { name: "KP_MINUS", keynum: K_KP_MINUS, binding: "" },
    keyname_t { name: "KP_PLUS", keynum: K_KP_PLUS, binding: "" },
    keyname_t { name: "PAUSE", keynum: K_PAUSE, binding: "pause" },
    keyname_t { name: "A_BUTTON", keynum: K_A_BUTTON, binding: "" }, // they match xbox controller
    keyname_t { name: "B_BUTTON", keynum: K_B_BUTTON, binding: "" },
    keyname_t { name: "X_BUTTON", keynum: K_X_BUTTON, binding: "" },
    keyname_t { name: "Y_BUTTON", keynum: K_Y_BUTTON, binding: "" },
    keyname_t { name: "L1_BUTTON", keynum: K_L1_BUTTON, binding: "" },
    keyname_t { name: "R1_BUTTON", keynum: K_R1_BUTTON, binding: "" },
    keyname_t { name: "BACK", keynum: K_BACK_BUTTON, binding: "" },
    keyname_t { name: "MODE", keynum: K_MODE_BUTTON, binding: "" },
    keyname_t { name: "START", keynum: K_START_BUTTON, binding: "" },
    keyname_t { name: "STICK1", keynum: K_LSTICK, binding: "" },
    keyname_t { name: "STICK2", keynum: K_RSTICK, binding: "" },
    keyname_t { name: "L2_BUTTON", keynum: K_L2_BUTTON, binding: "" }, // in case...
    keyname_t { name: "R2_BUTTON", keynum: K_R2_BUTTON, binding: "" },
    keyname_t { name: "C_BUTTON", keynum: K_C_BUTTON, binding: "" },
    keyname_t { name: "Z_BUTTON", keynum: K_Z_BUTTON, binding: "" },
    keyname_t { name: "AUX16", keynum: K_AUX16, binding: "" }, // generic
    keyname_t { name: "AUX17", keynum: K_AUX17, binding: "" },
    keyname_t { name: "AUX18", keynum: K_AUX18, binding: "" },
    keyname_t { name: "AUX19", keynum: K_AUX19, binding: "" },
    keyname_t { name: "AUX20", keynum: K_AUX20, binding: "" },
    keyname_t { name: "AUX21", keynum: K_AUX21, binding: "" },
    keyname_t { name: "AUX22", keynum: K_AUX22, binding: "" },
    keyname_t { name: "AUX23", keynum: K_AUX23, binding: "" },
    keyname_t { name: "AUX24", keynum: K_AUX24, binding: "" },
    keyname_t { name: "AUX25", keynum: K_AUX25, binding: "" },
    keyname_t { name: "AUX26", keynum: K_AUX26, binding: "" },
    keyname_t { name: "AUX27", keynum: K_AUX27, binding: "" },
    keyname_t { name: "AUX28", keynum: K_AUX28, binding: "" },
    keyname_t { name: "AUX29", keynum: K_AUX29, binding: "" },
    keyname_t { name: "AUX30", keynum: K_AUX30, binding: "" },
    keyname_t { name: "AUX31", keynum: K_AUX31, binding: "" },
    keyname_t { name: "AUX32", keynum: K_AUX32, binding: "" },
    keyname_t { name: "LTRIGGER", keynum: K_JOY1, binding: "" },
    keyname_t { name: "RTRIGGER", keynum: K_JOY2, binding: "" },
    keyname_t { name: "JOY3", keynum: K_JOY3, binding: "" },
    keyname_t { name: "JOY4", keynum: K_JOY4, binding: "" },
    // raw semicolon seperates commands
    keyname_t { name: "SEMICOLON", keynum: ';' as c_int, binding: "" },
];

/// Команды, регистрируемые в `Key_Init` (`Cmd_AddCommand`, keys.c):
/// `(имя, описание)`. `makehelp` — `Key_EnumCmds_f` живёт в `con_utils.c`
/// (вне этого файла) и остаётся ответственностью интегратора.
pub const KEY_COMMANDS: &[(&str, &str)] = &[
    ("bind", "binds a command to the specified key in bindmap"),
    ("unbind", "removes a command on the specified key in bindmap"),
    ("unbindall", "removes all commands from all keys in bindmap"),
    ("resetkeys", "reset all keys to their default values"),
    ("bindlist", "display current key bindings"),
    ("makehelp", "write help.txt that contains all console cvars and cmds"),
];

// ==== движковые зависимости (integrator: dedup) ====

/// integrator: dedup — все внешние вызовы keys.c, свёрнуты в один локальный
/// трейт до интеграции: `Cmd_AddCommand`, `Cbuf_*`, `Msg`/`MsgDev`,
/// `Con_ToggleConsole_f`/`Con_Visible`/`Con_CharEvent`, `Key_Console`/
/// `Key_Message` (console.c), `UI_*` (`cl_menu.c`), `VGui_KeyEvent`
/// (`vgui_draw.c`), `Touch_KeyEvent` (`touch.c`), клиентская DLL
/// (`clgame.dllFuncs.pfnKey_Event`/`IN_ClearStates`), `IN_ToggleClientMouse`
/// (`input.c`), платформенный `Key_EnableTextInput` (SDL/Android),
/// `UI_SetActiveMenu`, `Host_Error`, а также запросы состояния:
/// `cls.state`, `host.mouse_visible`, `cl.background`, `menu.use_text_api`,
/// `host.textmode`, `host_xashds_hacks`, `cl.refdef.paused`,
/// `clgame.hInstance`.
///
/// Все методы дефолтные (no-op / нейтральные значения), реализация обязана
/// только записывать/отдавать нужное интегратору.
pub trait KeyHooks {
    // -- запросы состояния --

    /// C: `cls.state` (см. `Key_Event`).
    fn client_state(&self) -> connstate_t {
        connstate_t::ca_active
    }
    /// C: `host.mouse_visible`
    fn mouse_visible(&self) -> bool {
        false
    }
    /// C: `Con_Visible()`
    fn con_visible(&self) -> bool {
        false
    }
    /// C: `cl.background`
    fn is_background(&self) -> bool {
        false
    }
    /// C: `menu.use_text_api`
    fn menu_use_text_api(&self) -> bool {
        false
    }
    /// C: `host.textmode`
    fn host_textmode(&self) -> bool {
        false
    }
    /// C: `host_xashds_hacks->integer`
    fn xashds_hacks(&self) -> bool {
        false
    }
    /// C: `cl.refdef.paused`
    fn refdef_paused(&self) -> bool {
        false
    }
    /// C: `clgame.hInstance` (DLL клиента загружена)
    fn has_client_dll(&self) -> bool {
        false
    }

    // -- действия / вывод --

    /// C: `Cmd_AddCommand(name, func, desc)` (сама функция — у интегратора).
    fn register_command(&mut self, _name: &str, _desc: &str) {}
    /// C: `Cbuf_AddText(text)`
    fn cbuf_add_text(&mut self, _text: &str) {}
    /// C: `Cbuf_Execute()`
    fn cbuf_execute(&mut self) {}
    /// C: `Cbuf_InsertText(text)`
    fn cbuf_insert_text(&mut self, _text: &str) {}
    /// C: `Msg(...)`
    fn msg(&mut self, _text: &str) {}
    /// C: `MsgDev(level, ...)` — уровень детализации здесь свёрнут.
    fn msg_dev(&mut self, _text: &str) {}
    /// C: `Con_ToggleConsole_f()`
    fn toggle_console(&mut self) {}
    /// C: `Key_Console(key)` (`console.c`, вне keys.c — хук-заглушка)
    fn console_key(&mut self, _key: c_int) {}
    /// C: `Key_Message(key)` (`console.c`, вне keys.c — хук-заглушка)
    fn message_key(&mut self, _key: c_int) {}
    /// C: `UI_KeyEvent(key, down)`
    fn ui_key_event(&mut self, _key: c_int, _down: bool) {}
    /// C: `UI_CharEvent(ch)`
    fn ui_char_event(&mut self, _ch: c_int) {}
    /// C: `Con_CharEvent(ch)`
    fn con_char_event(&mut self, _ch: c_int) {}
    /// C: `VGui_KeyEvent(key, down)`; в `CL_CharEvent` для game-dest
    /// вызывается с `down = 2`.
    fn vgui_key_event(&mut self, _key: c_int, _down: c_int) {}
    /// C: `Touch_KeyEvent(key, down)`
    fn touch_key_event(&mut self, _key: c_int, _down: bool) {}
    /// C: `clgame.dllFuncs.pfnKey_Event(down, key, binding)`.
    /// Возвращает значение как в C: ветка `!ret` в `Key_Event` ничего не
    /// делает («handled in client.dll»), `ret == true` — движок сам
    /// разбирает binding. Дефолт `true` = разбирать локально.
    fn client_key_event(&mut self, _down: bool, _key: c_int, _binding: Option<&str>) -> bool {
        true
    }
    /// C: `clgame.dllFuncs.IN_ClearStates()`
    fn client_clear_states(&mut self) {}
    /// C: `IN_ToggleClientMouse(newstate, oldstate)`; newstate — сырой `int`,
    /// чтобы сохранить вызов и для невалидного dest в `Key_SetKeyDest`.
    fn toggle_client_mouse(&mut self, _new_dest: c_int, _old_dest: keydest_t) {}
    /// C: тело `Key_EnableTextInput` после платформенного `#ifdef`
    /// (SDL: `SDLash_EnableTextInput`, Android: `Android_EnableTextInput`).
    fn enable_text_input(&mut self, _enable: bool, _force: bool) {}
    /// C: `UI_SetActiveMenu(on)`
    fn set_active_menu(&mut self, _on: bool) {}
    /// C: `cl.refdef.paused = paused`
    fn set_refdef_paused(&mut self, _paused: bool) {}
    /// C: `Host_Error(...)` (в C фатальна; здесь — только хук)
    fn host_error(&mut self, _msg: &str) {}
}

// ==== свободные функции: имя <-> номер, escape ====

/// ASCII case-insensitive равенство, аналог `Q_stricmp(...) == 0`
/// (используется для имён ключей и сравнения биндингов).
fn str_eq_ci(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// C: `Key_StringToKeynum` (keys.c).
///
/// - пустая строка (в C также `NULL`) → `-1`;
/// - один байт → сам байт (одиночный символ, регистр не трогается);
/// - `0xNN` (ровно 4 байта) → raw hex: каждая цифра — `0-9`/`a-f`
///   (только нижний регистр!), всё остальное даёт 0 — квирк C сохранён;
/// - иначе case-insensitive поиск в [`KEYNAMES`], не нашлось → `-1`.
pub fn Key_StringToKeynum(s: &str) -> c_int {
    if s.is_empty() {
        return -1;
    }
    if s.len() == 1 {
        return s.as_bytes()[0] as c_int;
    }

    // check for hex code
    if s.len() == 4 && s.starts_with("0x") {
        fn nibble(b: u8) -> c_int {
            match b {
                b'0'..=b'9' => (b - b'0') as c_int,
                b'a'..=b'f' => (b - b'a' + 10) as c_int,
                _ => 0,
            }
        }
        let bytes = s.as_bytes();
        return nibble(bytes[2]) * 16 + nibble(bytes[3]);
    }

    // scan for a text match
    for kn in KEYNAMES {
        if str_eq_ci(s, kn.name) {
            return kn.keynum;
        }
    }
    -1
}

/// C: `Key_KeynumToString` (keys.c). В C результат живёт в статическом
/// `tinystr[5]`/таблице; здесь — owned `String`.
///
/// - `-1` → `"<KEY NOT FOUND>"`, вне `0..=255` → `"<OUT OF RANGE>"`;
/// - printable ASCII (`>32 && <127`, кроме `"` и `;`) → сам символ;
/// - иначе первое имя в [`KEYNAMES`] с таким keynum (важно для `;` → `"SEMICOLON"`);
/// - иначе hex `0xNN` в нижнем регистре.
pub fn Key_KeynumToString(keynum: c_int) -> String {
    if keynum == -1 {
        return "<KEY NOT FOUND>".to_string();
    }
    if !(0..=255).contains(&keynum) {
        return "<OUT OF RANGE>".to_string();
    }

    // check for printable ascii (don't use quote)
    if keynum > 32 && keynum < 127 && keynum != '"' as c_int && keynum != ';' as c_int {
        return (keynum as u8 as char).to_string();
    }

    // check for a key string
    for kn in KEYNAMES {
        if keynum == kn.keynum {
            return kn.name.to_string();
        }
    }

    // make a hex string
    format!("0x{:02x}", keynum)
}

/// integrator: dedup — C: `Com_EscapeCommand(new, old, len)`
/// (`common/con_utils.c`), используется только `Key_WriteBindings`.
/// Экранирует `"` в `\"`; при `scripting` (cvar `cmd_scripting`, дефолт 0)
/// удваивает `$`. `len` — бюджет выходной длины как в C (`while len > 1`).
pub fn Com_EscapeCommand(old_command: &str, scripting: bool, len: usize) -> String {
    let mut out = String::new();
    let mut remaining: i64 = len as i64;
    for &c in old_command.as_bytes() {
        if remaining <= 1 {
            break;
        }
        if c == b'"' {
            out.push('\\');
            remaining -= 1;
        }
        if scripting && c == b'$' {
            out.push('$');
            remaining -= 1;
        }
        out.push(c as char);
        remaining -= 1;
    }
    out
}

/// `Com_EscapeCommand` без ограничения длины (кроме `MAX_STRING`-варианта
/// в `Key_WriteBindings`).
pub fn com_escape_command(old_command: &str, scripting: bool) -> String {
    Com_EscapeCommand(old_command, scripting, usize::MAX / 2)
}

// ==== разбор binding на команды (Key_AddKeyUpCommands / Key_Event) ====

/// Внутренний разбор: дословный перевод цикла разбора из
/// `Key_AddKeyUpCommands` (up) и `+`-ветки `Key_Event` (down).
/// Возвращает чанки `Cbuf_AddText(...)` по порядку; down-only сегменты
/// (`button` и `"\n"`) — двумя чанками, как в C.
///
/// - `up == true`: `+cmd` → `"-cmd <key>\n"`; прочие сегменты эмитятся
///   только если среди предыдущих был `+`-сегмент (`keyevent`).
/// - `up == false`: `+cmd` → `"<button> <key>\n"`; прочие — всегда
///   down-only (`button`, `"\n"`).
fn parse_binding_commands(key: c_int, binding: &str, up: bool) -> Vec<String> {
    let chars: Vec<char> = binding.chars().collect();
    let kb = |i: usize| -> char { chars.get(i).copied().unwrap_or('\0') };
    let mut out: Vec<String> = Vec::new();
    let mut button: Vec<char> = Vec::new();
    let mut keyevent = false;
    let mut i: usize = 0;
    loop {
        if kb(i) == ';' || kb(i) == '\0' {
            let button_str: String = button.iter().collect();
            if button_str.starts_with('+') {
                if up {
                    out.push(format!("-{} {}\n", &button_str[1..], key));
                } else {
                    out.push(format!("{} {}\n", button_str, key));
                }
                keyevent = true;
            } else if up {
                if keyevent {
                    // down-only command
                    out.push(button_str);
                    out.push("\n".to_string());
                }
            } else {
                // down-only command
                out.push(button_str);
                out.push("\n".to_string());
            }

            button.clear();
            while (kb(i) <= ' ' || kb(i) == ';') && kb(i) != '\0' {
                i += 1;
            }
        }

        button.push(kb(i));
        if kb(i) == '\0' {
            break;
        }
        i += 1;
    }
    out
}

/// Чанки `Cbuf_AddText` для key-up: половина `Key_AddKeyUpCommands`.
/// `binding == ""` → пусто; `"+forward"` → `["-forward <key>\n"]`;
/// plain-команды на отпускание не повторяются (down-only), если только
/// в том же биндинге раньше не было `+`-сегмента.
pub fn parse_key_up_commands(key: c_int, binding: &str) -> Vec<String> {
    parse_binding_commands(key, binding, true)
}

/// Чанки `Cbuf_AddText` для key-down `+`-биндинга (ветка `kb[0] == '+'`
/// в `Key_Event`): `+cmd` → `"<cmd+> <key>\n"`, прочие сегменты —
/// down-only двумя чанками.
pub fn parse_key_down_plus_commands(key: c_int, binding: &str) -> Vec<String> {
    parse_binding_commands(key, binding, false)
}

// ==== состояние: keys[256] + подмножество cls/host ====

/// Состояние модуля: глобальные `keys[256]`, `cls.key_dest`,
/// `cls.keybind_changed` и зеркало `host.state` из keys.c.
#[derive(Debug, Clone)]
pub struct KeyState {
    /// C: `engine_key_t keys[256]`
    pub keys: [engine_key_t; 256],
    /// C: `cls.key_dest`
    pub key_dest: keydest_t,
    /// C: `cls.keybind_changed`
    pub keybind_changed: bool,
    /// integrator: dedup — зеркало C `host.state`: `Key_SetBinding`
    /// смотрит только `!= HOST_INIT`. Синхронизируется интегратором.
    pub host_state: host_state,
}

impl Default for KeyState {
    fn default() -> Self {
        Self::new()
    }
}

impl KeyState {
    /// Пустое состояние (как после `Q_memset(keys, 0, ...)` в `Key_Init`,
    /// но без дефолтных биндингов). `host_state = HOST_INIT`.
    pub fn new() -> Self {
        KeyState {
            keys: std::array::from_fn(|_| engine_key_t::default()),
            key_dest: keydest_t::key_console,
            keybind_changed: false,
            host_state: host_state::HOST_INIT,
        }
    }

    /// C: `Key_Init`. Ставит dest = console, регистрирует команды
    /// (через хук — `Cmd_AddCommand`), чистит таблицу и применяет
    /// дефолтные биндинги из [`KEYNAMES`].
    pub fn Key_Init(&mut self, hooks: &mut dyn KeyHooks) {
        self.key_dest = keydest_t::key_console;

        // register our functions
        for &(name, desc) in KEY_COMMANDS {
            hooks.register_command(name, desc);
        }
        self.init_defaults();
    }

    /// Дефолтные биндинги без регистрации команд: очистка таблицы +
    /// `Key_SetBinding(kn->keynum, kn->binding)` по всей таблице.
    pub fn init_defaults(&mut self) {
        self.keys = std::array::from_fn(|_| engine_key_t::default());

        // setup default binding. "unbindall" from config.cfg will reset it
        for kn in KEYNAMES {
            self.Key_SetBinding(kn.keynum, kn.binding);
        }
    }

    /// C: `Key_IsDown`. `-1` (и вне диапазона, для безопасности) → `false`.
    pub fn Key_IsDown(&self, keynum: c_int) -> bool {
        if keynum < 0 || keynum > 255 {
            return false;
        }
        self.keys[keynum as usize].down
    }

    /// C: `Key_IsBind` (комментарий в C ошибочно называет её `Key_GetBind`).
    /// `None` ≡ C `NULL`: keynum == -1 или биндинга нет.
    pub fn Key_IsBind(&self, keynum: c_int) -> Option<&str> {
        self.Key_GetBinding(keynum)
    }

    /// C: `Key_SetBinding`.
    ///
    /// - `-1` → no-op;
    /// - если биндинг уже есть: `K_ESCAPE` не трогаем вообще (ранний
    ///   `return` до освобождения — «GoldSrc doesn't touch ESC»); при
    ///   смене значения и `host_state != HOST_INIT` ставится
    ///   `keybind_changed`; старый биндинг освобождается;
    /// - пустой новый биндинг → просто снят (ничего не храним);
    /// - иначе — копия строки.
    pub fn Key_SetBinding(&mut self, keynum: c_int, binding: &str) {
        if keynum == -1 {
            return;
        }
        if !(0..=255).contains(&keynum) {
            return; // в C — UB; здесь безопасный no-op
        }
        let idx = keynum as usize;

        // free old binding
        if self.keys[idx].binding.is_some() {
            // GoldSrc doesn't touch ESC
            if keynum == K_ESCAPE {
                return;
            }

            let changed = self.keys[idx]
                .binding
                .as_deref()
                .map_or(false, |old| !str_eq_ci(old, binding));
            if self.host_state != host_state::HOST_INIT && changed {
                self.keybind_changed = true;
            }

            self.keys[idx].binding = None;
        }

        // don't bind to empty string
        if binding.is_empty() {
            return;
        }

        // allocate memory for new binding (copystring)
        self.keys[idx].binding = Some(binding.to_string());
    }

    /// C: `Key_GetBinding`. `None` ≡ C `NULL`.
    pub fn Key_GetBinding(&self, keynum: c_int) -> Option<&str> {
        if keynum < 0 || keynum > 255 {
            return None;
        }
        self.keys[keynum as usize].binding.as_deref()
    }

    /// C: `Key_GetKey`: первый keynum (снизу вверх), чей биндинг
    /// case-insensitive равен заданному; `None` (C `NULL`) → `-1`.
    pub fn Key_GetKey(&self, binding: Option<&str>) -> c_int {
        let binding = match binding {
            Some(b) => b,
            None => return -1,
        };
        for (i, key) in self.keys.iter().enumerate() {
            if let Some(b) = &key.binding {
                if str_eq_ci(binding, b) {
                    return i as c_int;
                }
            }
        }
        -1
    }

    /// C: `Key_Unbind_f`. `argv[0]` — имя команды, `argv[1]` — ключ.
    pub fn Key_Unbind_f(&mut self, argv: &[&str], hooks: &mut dyn KeyHooks) {
        if argv.len() != 2 {
            hooks.msg("Usage: unbind <key> : remove commands from a key\n");
            return;
        }

        let b = Key_StringToKeynum(argv[1]);
        if b == -1 {
            hooks.msg(&format!("\"{}\" isn't a valid key\n", argv[1]));
            return;
        }
        if b == K_ESCAPE {
            hooks.msg("Can't unbind ESCAPE key\n");
            return;
        }
        self.Key_SetBinding(b, "");
    }

    /// C: `Key_Unbindall_f` — снять всё, кроме ESCAPE.
    pub fn Key_Unbindall_f(&mut self) {
        for i in 0..256 {
            if i != K_ESCAPE as usize && self.keys[i].binding.is_some() {
                self.Key_SetBinding(i as c_int, "");
            }
        }
    }

    /// C: `Key_Reset_f` — очистить всё и применить дефолты таблицы.
    /// Поведение для ESC как в C: очистка ESC упирается в ранний
    /// `return` в `Key_SetBinding`, поэтому `cancelselect` переживает reset.
    pub fn Key_Reset_f(&mut self) {
        // clear all keys first
        for i in 0..256 {
            if self.keys[i].binding.is_some() {
                self.Key_SetBinding(i as c_int, "");
            }
        }

        // apply default values
        for kn in KEYNAMES {
            self.Key_SetBinding(kn.keynum, kn.binding);
        }
    }

    /// C: `Key_Bind_f`. `argv[0]` — имя команды, `argv[1]` — ключ,
    /// `argv[2..]` — команда (склеивается через пробел).
    pub fn Key_Bind_f(&mut self, argv: &[&str], hooks: &mut dyn KeyHooks) {
        let c = argv.len();

        if c < 2 {
            hooks.msg("Usage: bind <key> [command] : attach a command to a key\n");
            return;
        }

        let b = Key_StringToKeynum(argv[1]);

        if b == -1 {
            // Trigger +mlook when changed from menu
            if argv[1] == "_force_write" {
                self.keybind_changed = true;
                return;
            }
            hooks.msg(&format!("\"{}\" isn't a valid key\n", argv[1]));
            return;
        }

        if c == 2 {
            if let Some(binding) = self.Key_GetBinding(b) {
                let binding = binding.to_string();
                hooks.msg(&format!("\"{}\" = \"{}\"\n", argv[1], binding));
            } else {
                hooks.msg(&format!("\"{}\" is not bound\n", argv[1]));
            }
            return;
        }

        // copy the rest of the command line
        let cmd = argv[2..].join(" ");
        self.Key_SetBinding(b, &cmd);
    }

    /// C: `Key_WriteBindings` (`file_t *` → возвращаемая строка).
    /// `cmd_scripting` берётся дефолтным (cvar `cmd_scripting`, дефолт `"0"`).
    pub fn Key_WriteBindings(&self) -> String {
        self.write_bindings_with_scripting(false)
    }

    /// `Key_WriteBindings` с явным флагом scripting для escape-команд.
    /// Экранирование урезается по `MAX_STRING`, как в C (`string command`).
    pub fn write_bindings_with_scripting(&self, scripting: bool) -> String {
        let mut out = String::from("unbindall\n");
        for i in 0..256 {
            if let Some(binding) = &self.keys[i].binding {
                if !binding.is_empty() {
                    let command = Com_EscapeCommand(binding, scripting, MAX_STRING);
                    out.push_str(&format!(
                        "bind {} \"{}\"\n",
                        Key_KeynumToString(i as c_int),
                        command
                    ));
                }
            }
        }
        out
    }

    /// Строки `Key_Bindlist_f` без вывода (`<key> "<binding>"\n`).
    pub fn bindlist_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for i in 0..256 {
            if let Some(binding) = &self.keys[i].binding {
                if !binding.is_empty() {
                    lines.push(format!(
                        "{} \"{}\"\n",
                        Key_KeynumToString(i as c_int),
                        binding
                    ));
                }
            }
        }
        lines
    }

    /// C: `Key_Bindlist_f` — каждая строка через `Msg`.
    pub fn Key_Bindlist_f(&self, hooks: &mut dyn KeyHooks) {
        for line in self.bindlist_lines() {
            hooks.msg(&line);
        }
    }

    /// C: `Key_AddKeyUpCommands`: `None` (C `NULL`) → ничего; иначе
    /// чанки из [`parse_key_up_commands`] — в `Cbuf_AddText`.
    pub fn Key_AddKeyUpCommands(
        &self,
        key: c_int,
        binding: Option<&str>,
        hooks: &mut dyn KeyHooks,
    ) {
        let binding = match binding {
            Some(b) => b,
            None => return,
        };
        for chunk in parse_key_up_commands(key, binding) {
            hooks.cbuf_add_text(&chunk);
        }
    }

    /// C: `Key_Event` — диспетчер клавиш. Порядок и условия — как в C;
    /// платформенные/клиентские вызовы уходят в [`KeyHooks`].
    pub fn Key_Event(&mut self, key: c_int, down: bool, hooks: &mut dyn KeyHooks) {
        if key > 255 || key < 0 {
            hooks.msg_dev(&format!("Keynum {} out of range\n", key));
            return;
        }
        let idx = key as usize;

        // update auto-repeat status and BUTTON_ANY status
        self.keys[idx].down = down;

        if down {
            self.keys[idx].repeats += 1;

            if key != K_BACKSPACE && key != K_PAUSE && self.keys[idx].repeats > 1 {
                if self.key_dest == keydest_t::key_game {
                    // ignore most autorepeats
                    return;
                }
            }
        } else {
            self.keys[idx].repeats = 0;
        }

        hooks.vgui_key_event(key, down as c_int);
        hooks.touch_key_event(key, down);

        // console key is hardcoded, so the user can never unbind it
        if key == '`' as c_int || key == '~' as c_int {
            // we are in typing mode, so don't switch to console
            if self.key_dest == keydest_t::key_message || !down {
                return;
            }

            hooks.toggle_console();
            return;
        }

        // escape is always handled specially
        if key == K_ESCAPE && down {
            match self.key_dest {
                keydest_t::key_game => {
                    if hooks.mouse_visible() && hooks.client_state() != connstate_t::ca_cinematic {
                        let kb = self.Key_GetBinding(key).map(|s| s.to_string());
                        hooks.client_key_event(down, key, kb.as_deref());

                        // enable anti-The_Swank system
                        if hooks.client_state() == connstate_t::ca_connected
                            && hooks.con_visible()
                        {
                            self.Key_SetKeyDest(keydest_t::key_console, hooks);
                        }

                        return; // handled in client.dll
                    }
                    // в C `break` свитча: падение дальше, в обычную
                    // обработку key-down для game-dest
                }
                keydest_t::key_message => {
                    hooks.message_key(key);
                    return;
                }
                keydest_t::key_console => {
                    if hooks.client_state() == connstate_t::ca_active
                        && !hooks.is_background()
                    {
                        self.Key_SetKeyDest(keydest_t::key_game, hooks);
                    } else {
                        hooks.set_active_menu(true);
                    }
                    return;
                }
                keydest_t::key_menu => {
                    hooks.ui_key_event(key, true);
                    return;
                }
            }
        }

        if self.key_dest == keydest_t::key_menu {
            // only non printable keys passed
            // (shift + click SDL text-input хак в C закомментирован —
            //  здесь не воспроизводится, как и в оригинале)
            let use_text_api = hooks.menu_use_text_api();
            if !use_text_api {
                self.Key_EnableTextInput(true, false, hooks);
            }
            //pass printable chars for old menus
            if !use_text_api && !hooks.host_textmode() && down && (32..='z' as c_int).contains(&key) {
                let mut ch = key;
                if self.Key_IsDown(K_SHIFT) {
                    ch += 'A' as c_int - 'a' as c_int;
                }
                hooks.ui_char_event(ch);
            }
            hooks.ui_key_event(key, down);
            return;
        }

        // key up events only perform actions if the game key binding is
        // a button command (leading + sign).  These will be processed even in
        // console mode and menu mode, to keep the character from continuing
        // an action started before a mode switch.
        if !down {
            let kb = self.Key_GetBinding(key).map(|s| s.to_string());

            if self.key_dest == keydest_t::key_game && key != K_ESCAPE {
                hooks.client_key_event(down, key, kb.as_deref());
            }

            self.Key_AddKeyUpCommands(key, kb.as_deref(), hooks);
            return;
        }

        // distribute the key down event to the apropriate handler
        if self.key_dest == keydest_t::key_game {
            if hooks.client_state() == connstate_t::ca_cinematic {
                // only escape passed when cinematic is playing
                // HLFX 0.6 bug: crash in vgui3.dll while press +attack during movie playback
                if key != K_ESCAPE || !down {
                    return;
                }
            } else if hooks.mouse_visible() {
                return;
            }

            // send the bound action
            let kb = self.Key_GetBinding(key).map(|s| s.to_string());

            if !hooks.client_key_event(down, key, kb.as_deref()) {
                // handled in client.dll
            } else if let Some(binding) = &kb {
                if binding.starts_with('+') {
                    for chunk in parse_key_down_plus_commands(key, binding) {
                        hooks.cbuf_add_text(&chunk);
                    }
                } else {
                    // down-only command
                    hooks.cbuf_add_text(binding);
                    hooks.cbuf_add_text("\n");
                }
            }
        } else if self.key_dest == keydest_t::key_console {
            hooks.console_key(key);
        } else if self.key_dest == keydest_t::key_message {
            hooks.message_key(key);
        }
    }

    /// C: `Key_EnableTextInput` — платформенная развилка (`INPUT_SDL` /
    /// `INPUT_ANDROID`) свёрнута в хук [`KeyHooks::enable_text_input`].
    pub fn Key_EnableTextInput(&self, enable: bool, force: bool, hooks: &mut dyn KeyHooks) {
        hooks.enable_text_input(enable, force);
    }

    /// C: `Key_SetKeyDest` для валидного destination.
    pub fn Key_SetKeyDest(&mut self, dest: keydest_t, hooks: &mut dyn KeyHooks) {
        self.Key_SetKeyDest_c(dest.as_c_int(), hooks);
    }

    /// C: `Key_SetKeyDest(int)` целиком, включая вызов
    /// `IN_ToggleClientMouse` до свитча и ветку `Host_Error` для
    /// невалидного dest (dest при этом не меняется). Возвращает `false`
    /// для невалидного значения.
    pub fn Key_SetKeyDest_c(&mut self, dest: c_int, hooks: &mut dyn KeyHooks) -> bool {
        let old_dest = self.key_dest;
        hooks.toggle_client_mouse(dest, old_dest);

        let dest = match keydest_t::from_c_int(dest) {
            Some(d) => d,
            None => {
                hooks.host_error(&format!(
                    "Key_SetKeyDest: wrong destination ({})\n",
                    dest
                ));
                return false;
            }
        };

        match dest {
            keydest_t::key_game => {
                self.Key_EnableTextInput(false, false, hooks);
                if hooks.xashds_hacks() {
                    hooks.cbuf_execute();
                    if hooks.refdef_paused() {
                        hooks.cbuf_insert_text("pause\n");
                        hooks.cbuf_execute();
                    }
                    hooks.set_refdef_paused(false);
                }
                self.key_dest = keydest_t::key_game;
            }
            keydest_t::key_menu => {
                self.Key_EnableTextInput(false, false, hooks);
                self.key_dest = keydest_t::key_menu;
            }
            keydest_t::key_console => {
                self.Key_EnableTextInput(true, false, hooks);
                self.key_dest = keydest_t::key_console;
            }
            keydest_t::key_message => {
                self.Key_EnableTextInput(true, false, hooks);
                self.key_dest = keydest_t::key_message;
            }
        }
        true
    }

    /// C: `Key_ClearStates` — отпустить все зажатые (через `Key_Event`,
    /// чтобы сработали `-cmd` и клиент), сбросить down/repeats,
    /// затем `IN_ClearStates` клиента, если DLL загружена.
    pub fn Key_ClearStates(&mut self, hooks: &mut dyn KeyHooks) {
        for i in 0..256 {
            if self.keys[i].down {
                self.Key_Event(i as c_int, false, hooks);
            }

            self.keys[i].down = false;
            self.keys[i].repeats = 0;
        }

        if hooks.has_client_dll() {
            hooks.client_clear_states();
        }
    }

    /// C: `CL_CharEvent`. Гард «console key never as char» в C стоит под
    /// `#ifdef _WIN32` — здесь тот же `cfg!(windows)`.
    pub fn CL_CharEvent(&self, ch: c_int, hooks: &mut dyn KeyHooks) {
        // the console key should never be used as a char
        if cfg!(windows) && (ch == '`' as c_int || ch == '~' as c_int) {
            return;
        }

        // distribute the key down event to the apropriate handler
        hooks.con_char_event(ch);

        if self.key_dest == keydest_t::key_menu {
            hooks.ui_char_event(ch);
        } else if self.key_dest == keydest_t::key_game {
            // typing support for VGUI
            hooks.vgui_key_event(ch, 2);
        }
    }
}
