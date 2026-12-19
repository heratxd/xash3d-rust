//! Порт `xash3d/engine/client/input_evdevkey.c` (444 строки): конвертер
//! evdev-кодов клавиш (linux `KEY_*`) в движковые keynum (`K_*` из keydefs.h).
//!
//! В C файл целиком под `#ifdef USE_EVDEV`, функция одна —
//! `KeycodeFromEvdev(keycode, value)`; две компиляции:
//! - `XASH_SDL`: таблица `EVDEV_Keycodes[249]` evdev -> `SDL_Scancode`, затем
//!   `SDL_GetKeyFromScancode` -> keysym, special-case switch, диапазоны
//!   F1..F12 (`scancode + 77`) и KP_1..KP_0 (`scancode - 41`, в C помечен `//BUGBUG`).
//! - без SDL: прямой `switch (keycode)` evdev -> ascii / `K_*`, default 0.
//! Параметр `value` в обеих ветках не используется (как в C).
//!
//! Сохранённые отклонения от C (безопасность, не семантика для валидных входов):
//! - проверка границы в C: `keycode < sizeof(EVDEV_Keycodes)` — это байты (249*4=996),
//!   т.е. для keycode в [249,996) C читает за пределами таблицы (UB). Здесь:
//!   `0 <= keycode < 249`, иначе scancode = UNKNOWN. Для keycode >= 996 и < 0
//!   поведение C и так было UNKNOWN -> 0.
//!
//! Источники констант (dedup, локальные копии до дедупликации движком):
//! `K_*` — engine/keydefs.h; `KEY_*` — linux/input-event-codes.h;
//! `SDL_SCANCODE_*`/`SDLK_*` — SDL2 (SDL_scancode.h/SDL_keycode.h, значения
//! сверены с системными заголовками); `sdl_get_key_from_scancode` —
//! реплика `SDL_default_keymap` из SDL2 `SDL_keyboard.c` (дефолтная раскладка).

// --- dedup: движковые keynum (keydefs.h) ---
pub const K_TAB: i32 = 9;
pub const K_ENTER: i32 = 13;
pub const K_ESCAPE: i32 = 27;
pub const K_SPACE: i32 = 32;
pub const K_BACKSPACE: i32 = 127;
pub const K_UPARROW: i32 = 128;
pub const K_DOWNARROW: i32 = 129;
pub const K_LEFTARROW: i32 = 130;
pub const K_RIGHTARROW: i32 = 131;
pub const K_ALT: i32 = 132;
pub const K_CTRL: i32 = 133;
pub const K_SHIFT: i32 = 134;
pub const K_F1: i32 = 135;
pub const K_F2: i32 = 136;
pub const K_F3: i32 = 137;
pub const K_F4: i32 = 138;
pub const K_F5: i32 = 139;
pub const K_F6: i32 = 140;
pub const K_F7: i32 = 141;
pub const K_F8: i32 = 142;
pub const K_F9: i32 = 143;
pub const K_F10: i32 = 144;
pub const K_F11: i32 = 145;
pub const K_F12: i32 = 146;
pub const K_INS: i32 = 147;
pub const K_DEL: i32 = 148;
pub const K_PGDN: i32 = 149;
pub const K_PGUP: i32 = 150;
pub const K_HOME: i32 = 151;
pub const K_END: i32 = 152;
pub const K_KP_HOME: i32 = 160;
pub const K_KP_UPARROW: i32 = 161;
pub const K_KP_PGUP: i32 = 162;
pub const K_KP_LEFTARROW: i32 = 163;
pub const K_KP_5: i32 = 164;
pub const K_KP_RIGHTARROW: i32 = 165;
pub const K_KP_END: i32 = 166;
pub const K_KP_DOWNARROW: i32 = 167;
pub const K_KP_PGDN: i32 = 168;
pub const K_KP_ENTER: i32 = 169;
pub const K_KP_INS: i32 = 170;
pub const K_KP_DEL: i32 = 171;
pub const K_KP_SLASH: i32 = 172;
pub const K_KP_MINUS: i32 = 173;
pub const K_KP_PLUS: i32 = 174;
pub const K_CAPSLOCK: i32 = 175;
pub const K_KP_NUMLOCK: i32 = 176;
pub const K_WIN: i32 = 177;

// --- dedup: linux input codes (input-event-codes.h), только используемые direct-switch ---
pub const KEY_ESC: i32 = 1;
pub const KEY_1: i32 = 2;
pub const KEY_2: i32 = 3;
pub const KEY_3: i32 = 4;
pub const KEY_4: i32 = 5;
pub const KEY_5: i32 = 6;
pub const KEY_6: i32 = 7;
pub const KEY_7: i32 = 8;
pub const KEY_8: i32 = 9;
pub const KEY_9: i32 = 10;
pub const KEY_0: i32 = 11;
pub const KEY_MINUS: i32 = 12;
pub const KEY_EQUAL: i32 = 13;
pub const KEY_BACKSPACE: i32 = 14;
pub const KEY_TAB: i32 = 15;
pub const KEY_Q: i32 = 16;
pub const KEY_W: i32 = 17;
pub const KEY_E: i32 = 18;
pub const KEY_R: i32 = 19;
pub const KEY_T: i32 = 20;
pub const KEY_Y: i32 = 21;
pub const KEY_U: i32 = 22;
pub const KEY_I: i32 = 23;
pub const KEY_O: i32 = 24;
pub const KEY_P: i32 = 25;
pub const KEY_LEFTBRACE: i32 = 26;
pub const KEY_RIGHTBRACE: i32 = 27;
pub const KEY_ENTER: i32 = 28;
pub const KEY_LEFTCTRL: i32 = 29;
pub const KEY_A: i32 = 30;
pub const KEY_S: i32 = 31;
pub const KEY_D: i32 = 32;
pub const KEY_F: i32 = 33;
pub const KEY_G: i32 = 34;
pub const KEY_H: i32 = 35;
pub const KEY_J: i32 = 36;
pub const KEY_K: i32 = 37;
pub const KEY_L: i32 = 38;
pub const KEY_SEMICOLON: i32 = 39;
pub const KEY_APOSTROPHE: i32 = 40;
pub const KEY_GRAVE: i32 = 41;
pub const KEY_LEFTSHIFT: i32 = 42;
pub const KEY_BACKSLASH: i32 = 43;
pub const KEY_Z: i32 = 44;
pub const KEY_X: i32 = 45;
pub const KEY_C: i32 = 46;
pub const KEY_V: i32 = 47;
pub const KEY_B: i32 = 48;
pub const KEY_N: i32 = 49;
pub const KEY_M: i32 = 50;
pub const KEY_COMMA: i32 = 51;
pub const KEY_DOT: i32 = 52;
pub const KEY_SLASH: i32 = 53;
pub const KEY_RIGHTSHIFT: i32 = 54;
pub const KEY_KPASTERISK: i32 = 55;
pub const KEY_SPACE: i32 = 57;
pub const KEY_KP7: i32 = 71;
pub const KEY_KP8: i32 = 72;
pub const KEY_KP9: i32 = 73;
pub const KEY_KP4: i32 = 75;
pub const KEY_KP5: i32 = 76;
pub const KEY_KP6: i32 = 77;
pub const KEY_KP1: i32 = 79;
pub const KEY_KP2: i32 = 80;
pub const KEY_KP3: i32 = 81;
pub const KEY_KP0: i32 = 82;
pub const KEY_KPDOT: i32 = 83;
pub const KEY_KPENTER: i32 = 96;
pub const KEY_RIGHTCTRL: i32 = 97;
pub const KEY_UP: i32 = 103;
pub const KEY_LEFT: i32 = 105;
pub const KEY_RIGHT: i32 = 106;
pub const KEY_DOWN: i32 = 108;

// --- dedup: SDL2 scancode/keycode (минимальный локальный набор) ---
pub type SdlScancode = i32;
pub type SdlKeycode = i32;
pub const SDL_NUM_SCANCODES: SdlScancode = 291;

pub const SDL_SCANCODE_UNKNOWN: SdlScancode = 0;
pub const SDL_SCANCODE_A: SdlScancode = 4;
pub const SDL_SCANCODE_B: SdlScancode = 5;
pub const SDL_SCANCODE_C: SdlScancode = 6;
pub const SDL_SCANCODE_D: SdlScancode = 7;
pub const SDL_SCANCODE_E: SdlScancode = 8;
pub const SDL_SCANCODE_F: SdlScancode = 9;
pub const SDL_SCANCODE_G: SdlScancode = 10;
pub const SDL_SCANCODE_H: SdlScancode = 11;
pub const SDL_SCANCODE_I: SdlScancode = 12;
pub const SDL_SCANCODE_J: SdlScancode = 13;
pub const SDL_SCANCODE_K: SdlScancode = 14;
pub const SDL_SCANCODE_L: SdlScancode = 15;
pub const SDL_SCANCODE_M: SdlScancode = 16;
pub const SDL_SCANCODE_N: SdlScancode = 17;
pub const SDL_SCANCODE_O: SdlScancode = 18;
pub const SDL_SCANCODE_P: SdlScancode = 19;
pub const SDL_SCANCODE_Q: SdlScancode = 20;
pub const SDL_SCANCODE_R: SdlScancode = 21;
pub const SDL_SCANCODE_S: SdlScancode = 22;
pub const SDL_SCANCODE_T: SdlScancode = 23;
pub const SDL_SCANCODE_U: SdlScancode = 24;
pub const SDL_SCANCODE_V: SdlScancode = 25;
pub const SDL_SCANCODE_W: SdlScancode = 26;
pub const SDL_SCANCODE_X: SdlScancode = 27;
pub const SDL_SCANCODE_Y: SdlScancode = 28;
pub const SDL_SCANCODE_Z: SdlScancode = 29;
pub const SDL_SCANCODE_1: SdlScancode = 30;
pub const SDL_SCANCODE_2: SdlScancode = 31;
pub const SDL_SCANCODE_3: SdlScancode = 32;
pub const SDL_SCANCODE_4: SdlScancode = 33;
pub const SDL_SCANCODE_5: SdlScancode = 34;
pub const SDL_SCANCODE_6: SdlScancode = 35;
pub const SDL_SCANCODE_7: SdlScancode = 36;
pub const SDL_SCANCODE_8: SdlScancode = 37;
pub const SDL_SCANCODE_9: SdlScancode = 38;
pub const SDL_SCANCODE_0: SdlScancode = 39;
pub const SDL_SCANCODE_RETURN: SdlScancode = 40;
pub const SDL_SCANCODE_ESCAPE: SdlScancode = 41;
pub const SDL_SCANCODE_BACKSPACE: SdlScancode = 42;
pub const SDL_SCANCODE_TAB: SdlScancode = 43;
pub const SDL_SCANCODE_SPACE: SdlScancode = 44;
pub const SDL_SCANCODE_MINUS: SdlScancode = 45;
pub const SDL_SCANCODE_EQUALS: SdlScancode = 46;
pub const SDL_SCANCODE_LEFTBRACKET: SdlScancode = 47;
pub const SDL_SCANCODE_RIGHTBRACKET: SdlScancode = 48;
pub const SDL_SCANCODE_BACKSLASH: SdlScancode = 49;
pub const SDL_SCANCODE_SEMICOLON: SdlScancode = 51;
pub const SDL_SCANCODE_APOSTROPHE: SdlScancode = 52;
pub const SDL_SCANCODE_GRAVE: SdlScancode = 53;
pub const SDL_SCANCODE_COMMA: SdlScancode = 54;
pub const SDL_SCANCODE_PERIOD: SdlScancode = 55;
pub const SDL_SCANCODE_SLASH: SdlScancode = 56;
pub const SDL_SCANCODE_CAPSLOCK: SdlScancode = 57;
pub const SDL_SCANCODE_F1: SdlScancode = 58;
pub const SDL_SCANCODE_F2: SdlScancode = 59;
pub const SDL_SCANCODE_F3: SdlScancode = 60;
pub const SDL_SCANCODE_F4: SdlScancode = 61;
pub const SDL_SCANCODE_F5: SdlScancode = 62;
pub const SDL_SCANCODE_F6: SdlScancode = 63;
pub const SDL_SCANCODE_F7: SdlScancode = 64;
pub const SDL_SCANCODE_F8: SdlScancode = 65;
pub const SDL_SCANCODE_F9: SdlScancode = 66;
pub const SDL_SCANCODE_F10: SdlScancode = 67;
pub const SDL_SCANCODE_F11: SdlScancode = 68;
pub const SDL_SCANCODE_F12: SdlScancode = 69;
pub const SDL_SCANCODE_SCROLLLOCK: SdlScancode = 71;
pub const SDL_SCANCODE_PAUSE: SdlScancode = 72;
pub const SDL_SCANCODE_INSERT: SdlScancode = 73;
pub const SDL_SCANCODE_HOME: SdlScancode = 74;
pub const SDL_SCANCODE_PAGEUP: SdlScancode = 75;
pub const SDL_SCANCODE_DELETE: SdlScancode = 76;
pub const SDL_SCANCODE_END: SdlScancode = 77;
pub const SDL_SCANCODE_PAGEDOWN: SdlScancode = 78;
pub const SDL_SCANCODE_RIGHT: SdlScancode = 79;
pub const SDL_SCANCODE_LEFT: SdlScancode = 80;
pub const SDL_SCANCODE_DOWN: SdlScancode = 81;
pub const SDL_SCANCODE_UP: SdlScancode = 82;
pub const SDL_SCANCODE_NUMLOCKCLEAR: SdlScancode = 83;
pub const SDL_SCANCODE_KP_DIVIDE: SdlScancode = 84;
pub const SDL_SCANCODE_KP_MULTIPLY: SdlScancode = 85;
pub const SDL_SCANCODE_KP_MINUS: SdlScancode = 86;
pub const SDL_SCANCODE_KP_PLUS: SdlScancode = 87;
pub const SDL_SCANCODE_KP_ENTER: SdlScancode = 88;
pub const SDL_SCANCODE_KP_1: SdlScancode = 89;
pub const SDL_SCANCODE_KP_2: SdlScancode = 90;
pub const SDL_SCANCODE_KP_3: SdlScancode = 91;
pub const SDL_SCANCODE_KP_4: SdlScancode = 92;
pub const SDL_SCANCODE_KP_5: SdlScancode = 93;
pub const SDL_SCANCODE_KP_6: SdlScancode = 94;
pub const SDL_SCANCODE_KP_7: SdlScancode = 95;
pub const SDL_SCANCODE_KP_8: SdlScancode = 96;
pub const SDL_SCANCODE_KP_9: SdlScancode = 97;
pub const SDL_SCANCODE_KP_0: SdlScancode = 98;
pub const SDL_SCANCODE_KP_PERIOD: SdlScancode = 99;
pub const SDL_SCANCODE_APPLICATION: SdlScancode = 101;
pub const SDL_SCANCODE_POWER: SdlScancode = 102;
pub const SDL_SCANCODE_KP_EQUALS: SdlScancode = 103;
pub const SDL_SCANCODE_F13: SdlScancode = 104;
pub const SDL_SCANCODE_F14: SdlScancode = 105;
pub const SDL_SCANCODE_F15: SdlScancode = 106;
pub const SDL_SCANCODE_F16: SdlScancode = 107;
pub const SDL_SCANCODE_F17: SdlScancode = 108;
pub const SDL_SCANCODE_F18: SdlScancode = 109;
pub const SDL_SCANCODE_F19: SdlScancode = 110;
pub const SDL_SCANCODE_F20: SdlScancode = 111;
pub const SDL_SCANCODE_F21: SdlScancode = 112;
pub const SDL_SCANCODE_F22: SdlScancode = 113;
pub const SDL_SCANCODE_F23: SdlScancode = 114;
pub const SDL_SCANCODE_F24: SdlScancode = 115;
pub const SDL_SCANCODE_HELP: SdlScancode = 117;
pub const SDL_SCANCODE_MENU: SdlScancode = 118;
pub const SDL_SCANCODE_STOP: SdlScancode = 120;
pub const SDL_SCANCODE_AGAIN: SdlScancode = 121;
pub const SDL_SCANCODE_UNDO: SdlScancode = 122;
pub const SDL_SCANCODE_CUT: SdlScancode = 123;
pub const SDL_SCANCODE_COPY: SdlScancode = 124;
pub const SDL_SCANCODE_PASTE: SdlScancode = 125;
pub const SDL_SCANCODE_FIND: SdlScancode = 126;
pub const SDL_SCANCODE_MUTE: SdlScancode = 127;
pub const SDL_SCANCODE_VOLUMEUP: SdlScancode = 128;
pub const SDL_SCANCODE_VOLUMEDOWN: SdlScancode = 129;
pub const SDL_SCANCODE_KP_COMMA: SdlScancode = 133;
pub const SDL_SCANCODE_INTERNATIONAL3: SdlScancode = 137;
pub const SDL_SCANCODE_LANG1: SdlScancode = 144;
pub const SDL_SCANCODE_LANG2: SdlScancode = 145;
pub const SDL_SCANCODE_LANG3: SdlScancode = 146;
pub const SDL_SCANCODE_LANG4: SdlScancode = 147;
pub const SDL_SCANCODE_LANG5: SdlScancode = 148;
pub const SDL_SCANCODE_SYSREQ: SdlScancode = 154;
pub const SDL_SCANCODE_KP_LEFTPAREN: SdlScancode = 182;
pub const SDL_SCANCODE_KP_RIGHTPAREN: SdlScancode = 183;
pub const SDL_SCANCODE_LCTRL: SdlScancode = 224;
pub const SDL_SCANCODE_LSHIFT: SdlScancode = 225;
pub const SDL_SCANCODE_LALT: SdlScancode = 226;
pub const SDL_SCANCODE_LGUI: SdlScancode = 227;
pub const SDL_SCANCODE_RCTRL: SdlScancode = 228;
pub const SDL_SCANCODE_RSHIFT: SdlScancode = 229;
pub const SDL_SCANCODE_RALT: SdlScancode = 230;
pub const SDL_SCANCODE_RGUI: SdlScancode = 231;
pub const SDL_SCANCODE_AUDIONEXT: SdlScancode = 258;
pub const SDL_SCANCODE_AUDIOPREV: SdlScancode = 259;
pub const SDL_SCANCODE_AUDIOSTOP: SdlScancode = 260;
pub const SDL_SCANCODE_AUDIOPLAY: SdlScancode = 261;
pub const SDL_SCANCODE_WWW: SdlScancode = 264;
pub const SDL_SCANCODE_MAIL: SdlScancode = 265;
pub const SDL_SCANCODE_CALCULATOR: SdlScancode = 266;
pub const SDL_SCANCODE_COMPUTER: SdlScancode = 267;
pub const SDL_SCANCODE_AC_HOME: SdlScancode = 269;
pub const SDL_SCANCODE_AC_BACK: SdlScancode = 270;
pub const SDL_SCANCODE_AC_FORWARD: SdlScancode = 271;
pub const SDL_SCANCODE_AC_REFRESH: SdlScancode = 273;
pub const SDL_SCANCODE_AC_BOOKMARKS: SdlScancode = 274;
pub const SDL_SCANCODE_EJECT: SdlScancode = 281;
pub const SDL_SCANCODE_SLEEP: SdlScancode = 282;
pub const SDL_SCANCODE_APP1: SdlScancode = 283;

/// SDL2: `SDL_SCANCODE_TO_KEYCODE(sc)` = `sc | (1 << 30)`.
pub const fn sdl_scancode_to_keycode(scancode: SdlScancode) -> SdlKeycode {
    scancode | (1 << 30)
}

pub const SDLK_UNKNOWN: SdlKeycode = 0;
pub const SDLK_BACKSPACE: SdlKeycode = 8; // '\b'
pub const SDLK_TAB: SdlKeycode = 9; // '\t'
pub const SDLK_RETURN: SdlKeycode = 13; // '\r'
pub const SDLK_ESCAPE: SdlKeycode = 27;
pub const SDLK_SPACE: SdlKeycode = 32;
pub const SDLK_DELETE: SdlKeycode = 127;
pub const SDLK_RIGHT: SdlKeycode = sdl_scancode_to_keycode(SDL_SCANCODE_RIGHT);
pub const SDLK_LEFT: SdlKeycode = sdl_scancode_to_keycode(SDL_SCANCODE_LEFT);
pub const SDLK_DOWN: SdlKeycode = sdl_scancode_to_keycode(SDL_SCANCODE_DOWN);
pub const SDLK_UP: SdlKeycode = sdl_scancode_to_keycode(SDL_SCANCODE_UP);
pub const SDLK_HOME: SdlKeycode = sdl_scancode_to_keycode(SDL_SCANCODE_HOME);
pub const SDLK_END: SdlKeycode = sdl_scancode_to_keycode(SDL_SCANCODE_END);
pub const SDLK_PAGEUP: SdlKeycode = sdl_scancode_to_keycode(SDL_SCANCODE_PAGEUP);
pub const SDLK_PAGEDOWN: SdlKeycode = sdl_scancode_to_keycode(SDL_SCANCODE_PAGEDOWN);
pub const SDLK_INSERT: SdlKeycode = sdl_scancode_to_keycode(SDL_SCANCODE_INSERT);
pub const SDLK_LCTRL: SdlKeycode = sdl_scancode_to_keycode(SDL_SCANCODE_LCTRL);
pub const SDLK_LSHIFT: SdlKeycode = sdl_scancode_to_keycode(SDL_SCANCODE_LSHIFT);
pub const SDLK_LALT: SdlKeycode = sdl_scancode_to_keycode(SDL_SCANCODE_LALT);
pub const SDLK_RCTRL: SdlKeycode = sdl_scancode_to_keycode(SDL_SCANCODE_RCTRL);
pub const SDLK_RSHIFT: SdlKeycode = sdl_scancode_to_keycode(SDL_SCANCODE_RSHIFT);
pub const SDLK_RALT: SdlKeycode = sdl_scancode_to_keycode(SDL_SCANCODE_RALT);
pub const SDLK_VOLUMEUP: SdlKeycode = sdl_scancode_to_keycode(SDL_SCANCODE_VOLUMEUP);
pub const SDLK_VOLUMEDOWN: SdlKeycode = sdl_scancode_to_keycode(SDL_SCANCODE_VOLUMEDOWN);
pub const SDLK_F1: SdlKeycode = sdl_scancode_to_keycode(SDL_SCANCODE_F1);
pub const SDLK_F12: SdlKeycode = sdl_scancode_to_keycode(SDL_SCANCODE_F12);
pub const SDLK_KP_0: SdlKeycode = sdl_scancode_to_keycode(SDL_SCANCODE_KP_0);
pub const SDLK_KP_1: SdlKeycode = sdl_scancode_to_keycode(SDL_SCANCODE_KP_1);

/// Реплика SDL2 `SDL_GetKeyFromScancode` при дефолтной раскладке
/// (`SDL_default_keymap` из SDL_keyboard.c): вне [0,291) -> 0, дыры карты -> 0,
/// печатные -> ascii, остальные -> `SDL_SCANCODE_TO_KEYCODE`, кроме
/// RETURN/ESCAPE/BACKSPACE/TAB/SPACE/DELETE (ascii в SDL_keycode.h).
pub fn sdl_get_key_from_scancode(scancode: SdlScancode) -> SdlKeycode {
    if !(0..SDL_NUM_SCANCODES).contains(&scancode) {
        return SDLK_UNKNOWN;
    }
    match scancode {
        0..=3 => 0,
        4..=29 => b'a' as i32 + (scancode - 4),
        30..=38 => b'1' as i32 + (scancode - 30),
        39 => b'0' as i32,
        40 => SDLK_RETURN,
        41 => SDLK_ESCAPE,
        42 => SDLK_BACKSPACE,
        43 => SDLK_TAB,
        44 => SDLK_SPACE,
        45 => b'-' as i32,
        46 => b'=' as i32,
        47 => b'[' as i32,
        48 => b']' as i32,
        49 => b'\\' as i32,
        50 => b'#' as i32,
        51 => b';' as i32,
        52 => b'\'' as i32,
        53 => b'`' as i32,
        54 => b',' as i32,
        55 => b'.' as i32,
        56 => b'/' as i32,
        76 => SDLK_DELETE,
        100 | 130..=132 | 135..=152 | 165..=175 | 222..=223 | 232..=256 => 0,
        _ => sdl_scancode_to_keycode(scancode),
    }
}

/// Таблица из C: индекс = evdev code (KEY_*), значение = SDL_Scancode. 249 записей (0..=248).
pub const EVDEV_KEYCODES: [SdlScancode; 249] = [
    SDL_SCANCODE_UNKNOWN, /* evdev 0: KEY_RESERVED        0 */
    SDL_SCANCODE_ESCAPE, /* evdev 1: KEY_ESC         1 */
    SDL_SCANCODE_1, /* evdev 2: KEY_1           2 */
    SDL_SCANCODE_2, /* evdev 3: KEY_2           3 */
    SDL_SCANCODE_3, /* evdev 4: KEY_3           4 */
    SDL_SCANCODE_4, /* evdev 5: KEY_4           5 */
    SDL_SCANCODE_5, /* evdev 6: KEY_5           6 */
    SDL_SCANCODE_6, /* evdev 7: KEY_6           7 */
    SDL_SCANCODE_7, /* evdev 8: KEY_7           8 */
    SDL_SCANCODE_8, /* evdev 9: KEY_8           9 */
    SDL_SCANCODE_9, /* evdev 10: KEY_9           10 */
    SDL_SCANCODE_0, /* evdev 11: KEY_0           11 */
    SDL_SCANCODE_MINUS, /* evdev 12: KEY_MINUS       12 */
    SDL_SCANCODE_EQUALS, /* evdev 13: KEY_EQUAL       13 */
    SDL_SCANCODE_BACKSPACE, /* evdev 14: KEY_BACKSPACE       14 */
    SDL_SCANCODE_TAB, /* evdev 15: KEY_TAB         15 */
    SDL_SCANCODE_Q, /* evdev 16: KEY_Q           16 */
    SDL_SCANCODE_W, /* evdev 17: KEY_W           17 */
    SDL_SCANCODE_E, /* evdev 18: KEY_E           18 */
    SDL_SCANCODE_R, /* evdev 19: KEY_R           19 */
    SDL_SCANCODE_T, /* evdev 20: KEY_T           20 */
    SDL_SCANCODE_Y, /* evdev 21: KEY_Y           21 */
    SDL_SCANCODE_U, /* evdev 22: KEY_U           22 */
    SDL_SCANCODE_I, /* evdev 23: KEY_I           23 */
    SDL_SCANCODE_O, /* evdev 24: KEY_O           24 */
    SDL_SCANCODE_P, /* evdev 25: KEY_P           25 */
    SDL_SCANCODE_LEFTBRACKET, /* evdev 26: KEY_LEFTBRACE       26 */
    SDL_SCANCODE_RIGHTBRACKET, /* evdev 27: KEY_RIGHTBRACE      27 */
    SDL_SCANCODE_RETURN, /* evdev 28: KEY_ENTER       28 */
    SDL_SCANCODE_LCTRL, /* evdev 29: KEY_LEFTCTRL        29 */
    SDL_SCANCODE_A, /* evdev 30: KEY_A           30 */
    SDL_SCANCODE_S, /* evdev 31: KEY_S           31 */
    SDL_SCANCODE_D, /* evdev 32: KEY_D           32 */
    SDL_SCANCODE_F, /* evdev 33: KEY_F           33 */
    SDL_SCANCODE_G, /* evdev 34: KEY_G           34 */
    SDL_SCANCODE_H, /* evdev 35: KEY_H           35 */
    SDL_SCANCODE_J, /* evdev 36: KEY_J           36 */
    SDL_SCANCODE_K, /* evdev 37: KEY_K           37 */
    SDL_SCANCODE_L, /* evdev 38: KEY_L           38 */
    SDL_SCANCODE_SEMICOLON, /* evdev 39: KEY_SEMICOLON       39 */
    SDL_SCANCODE_APOSTROPHE, /* evdev 40: KEY_APOSTROPHE      40 */
    SDL_SCANCODE_GRAVE, /* evdev 41: KEY_GRAVE       41 */
    SDL_SCANCODE_LSHIFT, /* evdev 42: KEY_LEFTSHIFT       42 */
    SDL_SCANCODE_BACKSLASH, /* evdev 43: KEY_BACKSLASH       43 */
    SDL_SCANCODE_Z, /* evdev 44: KEY_Z           44 */
    SDL_SCANCODE_X, /* evdev 45: KEY_X           45 */
    SDL_SCANCODE_C, /* evdev 46: KEY_C           46 */
    SDL_SCANCODE_V, /* evdev 47: KEY_V           47 */
    SDL_SCANCODE_B, /* evdev 48: KEY_B           48 */
    SDL_SCANCODE_N, /* evdev 49: KEY_N           49 */
    SDL_SCANCODE_M, /* evdev 50: KEY_M           50 */
    SDL_SCANCODE_COMMA, /* evdev 51: KEY_COMMA       51 */
    SDL_SCANCODE_PERIOD, /* evdev 52: KEY_DOT         52 */
    SDL_SCANCODE_SLASH, /* evdev 53: KEY_SLASH       53 */
    SDL_SCANCODE_RSHIFT, /* evdev 54: KEY_RIGHTSHIFT      54 */
    SDL_SCANCODE_KP_MULTIPLY, /* evdev 55: KEY_KPASTERISK      55 */
    SDL_SCANCODE_LALT, /* evdev 56: KEY_LEFTALT     56 */
    SDL_SCANCODE_SPACE, /* evdev 57: KEY_SPACE       57 */
    SDL_SCANCODE_CAPSLOCK, /* evdev 58: KEY_CAPSLOCK        58 */
    SDL_SCANCODE_F1, /* evdev 59: KEY_F1          59 */
    SDL_SCANCODE_F2, /* evdev 60: KEY_F2          60 */
    SDL_SCANCODE_F3, /* evdev 61: KEY_F3          61 */
    SDL_SCANCODE_F4, /* evdev 62: KEY_F4          62 */
    SDL_SCANCODE_F5, /* evdev 63: KEY_F5          63 */
    SDL_SCANCODE_F6, /* evdev 64: KEY_F6          64 */
    SDL_SCANCODE_F7, /* evdev 65: KEY_F7          65 */
    SDL_SCANCODE_F8, /* evdev 66: KEY_F8          66 */
    SDL_SCANCODE_F9, /* evdev 67: KEY_F9          67 */
    SDL_SCANCODE_F10, /* evdev 68: KEY_F10         68 */
    SDL_SCANCODE_NUMLOCKCLEAR, /* evdev 69: KEY_NUMLOCK     69 */
    SDL_SCANCODE_SCROLLLOCK, /* evdev 70: KEY_SCROLLLOCK      70 */
    SDL_SCANCODE_KP_7, /* evdev 71: KEY_KP7         71 */
    SDL_SCANCODE_KP_8, /* evdev 72: KEY_KP8         72 */
    SDL_SCANCODE_KP_9, /* evdev 73: KEY_KP9         73 */
    SDL_SCANCODE_KP_MINUS, /* evdev 74: KEY_KPMINUS     74 */
    SDL_SCANCODE_KP_4, /* evdev 75: KEY_KP4         75 */
    SDL_SCANCODE_KP_5, /* evdev 76: KEY_KP5         76 */
    SDL_SCANCODE_KP_6, /* evdev 77: KEY_KP6         77 */
    SDL_SCANCODE_KP_PLUS, /* evdev 78: KEY_KPPLUS      78 */
    SDL_SCANCODE_KP_1, /* evdev 79: KEY_KP1         79 */
    SDL_SCANCODE_KP_2, /* evdev 80: KEY_KP2         80 */
    SDL_SCANCODE_KP_3, /* evdev 81: KEY_KP3         81 */
    SDL_SCANCODE_KP_0, /* evdev 82: KEY_KP0         82 */
    SDL_SCANCODE_KP_PERIOD, /* evdev 83: KEY_KPDOT       83 */
    SDL_SCANCODE_UNKNOWN, /* evdev 84: 84 */
    SDL_SCANCODE_LANG5, /* evdev 85: KEY_ZENKAKUHANKAKU  85 */
    SDL_SCANCODE_UNKNOWN, /* evdev 86: KEY_102ND       86 */
    SDL_SCANCODE_F11, /* evdev 87: KEY_F11         87 */
    SDL_SCANCODE_F12, /* evdev 88: KEY_F12         88 */
    SDL_SCANCODE_UNKNOWN, /* evdev 89: KEY_RO          89 */
    SDL_SCANCODE_LANG3, /* evdev 90: KEY_KATAKANA        90 */
    SDL_SCANCODE_LANG4, /* evdev 91: KEY_HIRAGANA        91 */
    SDL_SCANCODE_UNKNOWN, /* evdev 92: KEY_HENKAN      92 */
    SDL_SCANCODE_LANG3, /* evdev 93: KEY_KATAKANAHIRAGANA    93 */
    SDL_SCANCODE_UNKNOWN, /* evdev 94: KEY_MUHENKAN        94 */
    SDL_SCANCODE_KP_COMMA, /* evdev 95: KEY_KPJPCOMMA       95 */
    SDL_SCANCODE_KP_ENTER, /* evdev 96: KEY_KPENTER     96 */
    SDL_SCANCODE_RCTRL, /* evdev 97: KEY_RIGHTCTRL       97 */
    SDL_SCANCODE_KP_DIVIDE, /* evdev 98: KEY_KPSLASH     98 */
    SDL_SCANCODE_SYSREQ, /* evdev 99: KEY_SYSRQ       99 */
    SDL_SCANCODE_RALT, /* evdev 100: KEY_RIGHTALT        100 */
    SDL_SCANCODE_UNKNOWN, /* evdev 101: KEY_LINEFEED        101 */
    SDL_SCANCODE_HOME, /* evdev 102: KEY_HOME        102 */
    SDL_SCANCODE_UP, /* evdev 103: KEY_UP          103 */
    SDL_SCANCODE_PAGEUP, /* evdev 104: KEY_PAGEUP      104 */
    SDL_SCANCODE_LEFT, /* evdev 105: KEY_LEFT        105 */
    SDL_SCANCODE_RIGHT, /* evdev 106: KEY_RIGHT       106 */
    SDL_SCANCODE_END, /* evdev 107: KEY_END         107 */
    SDL_SCANCODE_DOWN, /* evdev 108: KEY_DOWN        108 */
    SDL_SCANCODE_PAGEDOWN, /* evdev 109: KEY_PAGEDOWN        109 */
    SDL_SCANCODE_INSERT, /* evdev 110: KEY_INSERT      110 */
    SDL_SCANCODE_DELETE, /* evdev 111: KEY_DELETE      111 */
    SDL_SCANCODE_UNKNOWN, /* evdev 112: KEY_MACRO       112 */
    SDL_SCANCODE_MUTE, /* evdev 113: KEY_MUTE        113 */
    SDL_SCANCODE_VOLUMEDOWN, /* evdev 114: KEY_VOLUMEDOWN      114 */
    SDL_SCANCODE_VOLUMEUP, /* evdev 115: KEY_VOLUMEUP        115 */
    SDL_SCANCODE_POWER, /* evdev 116: KEY_POWER       116 SC System Power Down */
    SDL_SCANCODE_KP_EQUALS, /* evdev 117: KEY_KPEQUAL     117 */
    SDL_SCANCODE_KP_MINUS, /* evdev 118: KEY_KPPLUSMINUS     118 */
    SDL_SCANCODE_PAUSE, /* evdev 119: KEY_PAUSE       119 */
    SDL_SCANCODE_UNKNOWN, /* evdev 120: KEY_SCALE       120 AL Compiz Scale (Expose) */
    SDL_SCANCODE_KP_COMMA, /* evdev 121: KEY_KPCOMMA     121 */
    SDL_SCANCODE_LANG1, /* evdev 122: KEY_HANGEUL,KEY_HANGUEL 122 */
    SDL_SCANCODE_LANG2, /* evdev 123: KEY_HANJA       123 */
    SDL_SCANCODE_INTERNATIONAL3, /* evdev 124: KEY_YEN         124 */
    SDL_SCANCODE_LGUI, /* evdev 125: KEY_LEFTMETA        125 */
    SDL_SCANCODE_RGUI, /* evdev 126: KEY_RIGHTMETA       126 */
    SDL_SCANCODE_APPLICATION, /* evdev 127: KEY_COMPOSE     127 */
    SDL_SCANCODE_STOP, /* evdev 128: KEY_STOP        128 AC Stop */
    SDL_SCANCODE_AGAIN, /* evdev 129: KEY_AGAIN       129 */
    SDL_SCANCODE_UNKNOWN, /* evdev 130: KEY_PROPS       130 AC Properties */
    SDL_SCANCODE_UNDO, /* evdev 131: KEY_UNDO        131 AC Undo */
    SDL_SCANCODE_UNKNOWN, /* evdev 132: KEY_FRONT       132 */
    SDL_SCANCODE_COPY, /* evdev 133: KEY_COPY        133 AC Copy */
    SDL_SCANCODE_UNKNOWN, /* evdev 134: KEY_OPEN        134 AC Open */
    SDL_SCANCODE_PASTE, /* evdev 135: KEY_PASTE       135 AC Paste */
    SDL_SCANCODE_FIND, /* evdev 136: KEY_FIND        136 AC Search */
    SDL_SCANCODE_CUT, /* evdev 137: KEY_CUT         137 AC Cut */
    SDL_SCANCODE_HELP, /* evdev 138: KEY_HELP        138 AL Integrated Help Center */
    SDL_SCANCODE_MENU, /* evdev 139: KEY_MENU        139 Menu (show menu) */
    SDL_SCANCODE_CALCULATOR, /* evdev 140: KEY_CALC        140 AL Calculator */
    SDL_SCANCODE_UNKNOWN, /* evdev 141: KEY_SETUP       141 */
    SDL_SCANCODE_SLEEP, /* evdev 142: KEY_SLEEP       142 SC System Sleep */
    SDL_SCANCODE_UNKNOWN, /* evdev 143: KEY_WAKEUP      143 System Wake Up */
    SDL_SCANCODE_UNKNOWN, /* evdev 144: KEY_FILE        144 AL Local Machine Browser */
    SDL_SCANCODE_UNKNOWN, /* evdev 145: KEY_SENDFILE        145 */
    SDL_SCANCODE_UNKNOWN, /* evdev 146: KEY_DELETEFILE      146 */
    SDL_SCANCODE_UNKNOWN, /* evdev 147: KEY_XFER        147 */
    SDL_SCANCODE_APP1, /* evdev 148: KEY_PROG1       148 */
    SDL_SCANCODE_APP1, /* evdev 149: KEY_PROG2       149 */
    SDL_SCANCODE_WWW, /* evdev 150: KEY_WWW         150 AL Internet Browser */
    SDL_SCANCODE_UNKNOWN, /* evdev 151: KEY_MSDOS       151 */
    SDL_SCANCODE_UNKNOWN, /* evdev 152: KEY_COFFEE,KEY_SCREENLOCK      152 AL Terminal Lock/Screensaver */
    SDL_SCANCODE_UNKNOWN, /* evdev 153: KEY_DIRECTION       153 */
    SDL_SCANCODE_UNKNOWN, /* evdev 154: KEY_CYCLEWINDOWS    154 */
    SDL_SCANCODE_MAIL, /* evdev 155: KEY_MAIL        155 */
    SDL_SCANCODE_AC_BOOKMARKS, /* evdev 156: KEY_BOOKMARKS       156 AC Bookmarks */
    SDL_SCANCODE_COMPUTER, /* evdev 157: KEY_COMPUTER        157 */
    SDL_SCANCODE_AC_BACK, /* evdev 158: KEY_BACK        158 AC Back */
    SDL_SCANCODE_AC_FORWARD, /* evdev 159: KEY_FORWARD     159 AC Forward */
    SDL_SCANCODE_UNKNOWN, /* evdev 160: KEY_CLOSECD     160 */
    SDL_SCANCODE_EJECT, /* evdev 161: KEY_EJECTCD     161 */
    SDL_SCANCODE_UNKNOWN, /* evdev 162: KEY_EJECTCLOSECD    162 */
    SDL_SCANCODE_AUDIONEXT, /* evdev 163: KEY_NEXTSONG        163 */
    SDL_SCANCODE_AUDIOPLAY, /* evdev 164: KEY_PLAYPAUSE       164 */
    SDL_SCANCODE_AUDIOPREV, /* evdev 165: KEY_PREVIOUSSONG    165 */
    SDL_SCANCODE_AUDIOSTOP, /* evdev 166: KEY_STOPCD      166 */
    SDL_SCANCODE_UNKNOWN, /* evdev 167: KEY_RECORD      167 */
    SDL_SCANCODE_UNKNOWN, /* evdev 168: KEY_REWIND      168 */
    SDL_SCANCODE_UNKNOWN, /* evdev 169: KEY_PHONE       169 Media Select Telephone */
    SDL_SCANCODE_UNKNOWN, /* evdev 170: KEY_ISO         170 */
    SDL_SCANCODE_UNKNOWN, /* evdev 171: KEY_CONFIG      171 AL Consumer Control Configuration */
    SDL_SCANCODE_AC_HOME, /* evdev 172: KEY_HOMEPAGE        172 AC Home */
    SDL_SCANCODE_AC_REFRESH, /* evdev 173: KEY_REFRESH     173 AC Refresh */
    SDL_SCANCODE_UNKNOWN, /* evdev 174: KEY_EXIT        174 AC Exit */
    SDL_SCANCODE_UNKNOWN, /* evdev 175: KEY_MOVE        175 */
    SDL_SCANCODE_UNKNOWN, /* evdev 176: KEY_EDIT        176 */
    SDL_SCANCODE_UNKNOWN, /* evdev 177: KEY_SCROLLUP        177 */
    SDL_SCANCODE_UNKNOWN, /* evdev 178: KEY_SCROLLDOWN      178 */
    SDL_SCANCODE_KP_LEFTPAREN, /* evdev 179: KEY_KPLEFTPAREN     179 */
    SDL_SCANCODE_KP_RIGHTPAREN, /* evdev 180: KEY_KPRIGHTPAREN    180 */
    SDL_SCANCODE_UNKNOWN, /* evdev 181: KEY_NEW         181 AC New */
    SDL_SCANCODE_AGAIN, /* evdev 182: KEY_REDO        182 AC Redo/Repeat */
    SDL_SCANCODE_F13, /* evdev 183: KEY_F13         183 */
    SDL_SCANCODE_F14, /* evdev 184: KEY_F14         184 */
    SDL_SCANCODE_F15, /* evdev 185: KEY_F15         185 */
    SDL_SCANCODE_F16, /* evdev 186: KEY_F16         186 */
    SDL_SCANCODE_F17, /* evdev 187: KEY_F17         187 */
    SDL_SCANCODE_F18, /* evdev 188: KEY_F18         188 */
    SDL_SCANCODE_F19, /* evdev 189: KEY_F19         189 */
    SDL_SCANCODE_F20, /* evdev 190: KEY_F20         190 */
    SDL_SCANCODE_F21, /* evdev 191: KEY_F21         191 */
    SDL_SCANCODE_F22, /* evdev 192: KEY_F22         192 */
    SDL_SCANCODE_F23, /* evdev 193: KEY_F23         193 */
    SDL_SCANCODE_F24, /* evdev 194: KEY_F24         194 */
    SDL_SCANCODE_UNKNOWN, /* evdev 195: 195 */
    SDL_SCANCODE_UNKNOWN, /* evdev 196: 196 */
    SDL_SCANCODE_UNKNOWN, /* evdev 197: 197 */
    SDL_SCANCODE_UNKNOWN, /* evdev 198: 198 */
    SDL_SCANCODE_UNKNOWN, /* evdev 199: 199 */
    SDL_SCANCODE_UNKNOWN, /* evdev 200: KEY_PLAYCD      200 */
    SDL_SCANCODE_UNKNOWN, /* evdev 201: KEY_PAUSECD     201 */
    SDL_SCANCODE_UNKNOWN, /* evdev 202: KEY_PROG3       202 */
    SDL_SCANCODE_UNKNOWN, /* evdev 203: KEY_PROG4       203 */
    SDL_SCANCODE_UNKNOWN, /* evdev 204: KEY_DASHBOARD       204 AL Dashboard */
    SDL_SCANCODE_UNKNOWN, /* evdev 205: KEY_SUSPEND     205 */
    SDL_SCANCODE_UNKNOWN, /* evdev 206: KEY_CLOSE       206 AC Close */
    SDL_SCANCODE_UNKNOWN, /* evdev 207: KEY_PLAY        207 */
    SDL_SCANCODE_UNKNOWN, /* evdev 208: KEY_FASTFORWARD     208 */
    SDL_SCANCODE_UNKNOWN, /* evdev 209: KEY_BASSBOOST       209 */
    SDL_SCANCODE_UNKNOWN, /* evdev 210: KEY_PRINT       210 AC Print */
    SDL_SCANCODE_UNKNOWN, /* evdev 211: KEY_HP          211 */
    SDL_SCANCODE_UNKNOWN, /* evdev 212: KEY_CAMERA      212 */
    SDL_SCANCODE_UNKNOWN, /* evdev 213: KEY_SOUND       213 */
    SDL_SCANCODE_UNKNOWN, /* evdev 214: KEY_QUESTION        214 */
    SDL_SCANCODE_UNKNOWN, /* evdev 215: KEY_EMAIL       215 */
    SDL_SCANCODE_UNKNOWN, /* evdev 216: KEY_CHAT        216 */
    SDL_SCANCODE_UNKNOWN, /* evdev 217: KEY_SEARCH      217 */
    SDL_SCANCODE_UNKNOWN, /* evdev 218: KEY_CONNECT     218 */
    SDL_SCANCODE_UNKNOWN, /* evdev 219: KEY_FINANCE     219 AL Checkbook/Finance */
    SDL_SCANCODE_UNKNOWN, /* evdev 220: KEY_SPORT       220 */
    SDL_SCANCODE_UNKNOWN, /* evdev 221: KEY_SHOP        221 */
    SDL_SCANCODE_UNKNOWN, /* evdev 222: KEY_ALTERASE        222 */
    SDL_SCANCODE_UNKNOWN, /* evdev 223: KEY_CANCEL      223 AC Cancel */
    SDL_SCANCODE_UNKNOWN, /* evdev 224: KEY_BRIGHTNESSDOWN  224 */
    SDL_SCANCODE_UNKNOWN, /* evdev 225: KEY_BRIGHTNESSUP    225 */
    SDL_SCANCODE_UNKNOWN, /* evdev 226: KEY_MEDIA       226 */
    SDL_SCANCODE_UNKNOWN, /* evdev 227: KEY_SWITCHVIDEOMODE 227 Cycle between available video outputs (Monitor/LCD/TV-out/etc) */
    SDL_SCANCODE_UNKNOWN, /* evdev 228: KEY_KBDILLUMTOGGLE  228 */
    SDL_SCANCODE_UNKNOWN, /* evdev 229: KEY_KBDILLUMDOWN    229 */
    SDL_SCANCODE_UNKNOWN, /* evdev 230: KEY_KBDILLUMUP      230 */
    SDL_SCANCODE_UNKNOWN, /* evdev 231: KEY_SEND        231 AC Send */
    SDL_SCANCODE_UNKNOWN, /* evdev 232: KEY_REPLY       232 AC Reply */
    SDL_SCANCODE_UNKNOWN, /* evdev 233: KEY_FORWARDMAIL     233 AC Forward Msg */
    SDL_SCANCODE_UNKNOWN, /* evdev 234: KEY_SAVE        234 AC Save */
    SDL_SCANCODE_UNKNOWN, /* evdev 235: KEY_DOCUMENTS       235 */
    SDL_SCANCODE_UNKNOWN, /* evdev 236: KEY_BATTERY     236 */
    SDL_SCANCODE_UNKNOWN, /* evdev 237: KEY_BLUETOOTH       237 */
    SDL_SCANCODE_UNKNOWN, /* evdev 238: KEY_WLAN        238 */
    SDL_SCANCODE_UNKNOWN, /* evdev 239: KEY_UWB         239 */
    SDL_SCANCODE_UNKNOWN, /* evdev 240: KEY_UNKNOWN     240 */
    SDL_SCANCODE_UNKNOWN, /* evdev 241: KEY_VIDEO_NEXT      241 drive next video source */
    SDL_SCANCODE_UNKNOWN, /* evdev 242: KEY_VIDEO_PREV      242 drive previous video source */
    SDL_SCANCODE_UNKNOWN, /* evdev 243: KEY_BRIGHTNESS_CYCLE    243 brightness up, after max is min */
    SDL_SCANCODE_UNKNOWN, /* evdev 244: KEY_BRIGHTNESS_ZERO 244 brightness off, use ambient */
    SDL_SCANCODE_UNKNOWN, /* evdev 245: KEY_DISPLAY_OFF     245 display device to off state */
    SDL_SCANCODE_UNKNOWN, /* evdev 246: KEY_WIMAX       246 */
    SDL_SCANCODE_UNKNOWN, /* evdev 247: KEY_RFKILL      247 Key that controls all radios */
    SDL_SCANCODE_UNKNOWN, /* evdev 248: KEY_MICMUTE     248 Mute / unmute the microphone */
];

/// Ветка `#ifdef XASH_SDL` оригинала.
pub fn keycode_from_evdev_sdl(keycode: i32, _value: i32) -> i32 {
    let mut scancode = SDL_SCANCODE_UNKNOWN;
    if (0..EVDEV_KEYCODES.len()).contains(&(keycode as usize)) && keycode >= 0 {
        scancode = EVDEV_KEYCODES[keycode as usize];
    }
    let keysym = sdl_get_key_from_scancode(scancode);
    let mut keynum = keysym;
    match keysym {
        SDLK_BACKSPACE => keynum = K_BACKSPACE,
        SDLK_UP => keynum = K_UPARROW,
        SDLK_DOWN => keynum = K_DOWNARROW,
        SDLK_LEFT => keynum = K_LEFTARROW,
        SDLK_RIGHT => keynum = K_RIGHTARROW,
        SDLK_LALT | SDLK_RALT => keynum = K_ALT,
        SDLK_RSHIFT | SDLK_LSHIFT => keynum = K_SHIFT,
        SDLK_LCTRL | SDLK_RCTRL => keynum = K_CTRL,
        SDLK_INSERT => keynum = K_INS,
        SDLK_DELETE => keynum = K_DEL,
        SDLK_PAGEUP => keynum = K_PGUP,
        SDLK_PAGEDOWN => keynum = K_PGDN,
        SDLK_HOME => keynum = K_HOME,
        SDLK_END => keynum = K_END,
        SDLK_VOLUMEDOWN => keynum = 'e' as i32,
        SDLK_VOLUMEUP => keynum = K_SPACE,
        _ => {}
    }
    if (SDLK_F1..=SDLK_F12).contains(&keysym) {
        keynum = scancode + 77;
    }
    // BUGBUG в оригинале: диапазон KP_1..KP_0 и `scancode - 41` сохранены как есть.
    if (SDLK_KP_1..=SDLK_KP_0).contains(&keysym) {
        keynum = scancode - 41;
    }
    keynum
}

/// Ветка `#else` (без SDL) оригинала: прямой switch, default 0.
pub fn keycode_from_evdev_direct(keycode: i32, _value: i32) -> i32 {
    match keycode {
        KEY_0 => '0' as i32,
        KEY_1 => '1' as i32,
        KEY_2 => '2' as i32,
        KEY_3 => '3' as i32,
        KEY_4 => '4' as i32,
        KEY_5 => '5' as i32,
        KEY_6 => '6' as i32,
        KEY_7 => '7' as i32,
        KEY_8 => '8' as i32,
        KEY_9 => '9' as i32,
        KEY_BACKSPACE => K_BACKSPACE,
        KEY_ENTER => K_ENTER,
        KEY_ESC => K_ESCAPE,
        KEY_KP0 => K_KP_INS,
        KEY_KP1 => K_KP_END,
        KEY_KP2 => K_KP_DOWNARROW,
        KEY_KP3 => K_KP_PGDN,
        KEY_KP4 => K_KP_LEFTARROW,
        KEY_KP5 => K_KP_5,
        KEY_KP6 => K_KP_RIGHTARROW,
        KEY_KP7 => K_KP_HOME,
        KEY_KP8 => K_KP_UPARROW,
        KEY_KP9 => K_KP_PGUP,
        KEY_KPDOT => K_KP_DEL,
        KEY_KPENTER => K_KP_ENTER,
        KEY_Q => 'q' as i32,
        KEY_W => 'w' as i32,
        KEY_E => 'e' as i32,
        KEY_R => 'r' as i32,
        KEY_T => 't' as i32,
        KEY_Y => 'y' as i32,
        KEY_U => 'u' as i32,
        KEY_I => 'i' as i32,
        KEY_O => 'o' as i32,
        KEY_P => 'p' as i32,
        KEY_A => 'a' as i32,
        KEY_S => 's' as i32,
        KEY_D => 'd' as i32,
        KEY_F => 'f' as i32,
        KEY_G => 'g' as i32,
        KEY_H => 'h' as i32,
        KEY_J => 'j' as i32,
        KEY_K => 'k' as i32,
        KEY_L => 'l' as i32,
        KEY_Z => 'z' as i32,
        KEY_X => 'x' as i32,
        KEY_C => 'c' as i32,
        KEY_V => 'v' as i32,
        KEY_B => 'b' as i32,
        KEY_N => 'n' as i32,
        KEY_M => 'm' as i32,
        KEY_LEFTBRACE => '[' as i32,
        KEY_RIGHTBRACE => ']' as i32,
        KEY_MINUS => '-' as i32,
        KEY_EQUAL => '=' as i32,
        KEY_TAB => K_TAB,
        KEY_SEMICOLON => ';' as i32,
        KEY_APOSTROPHE => '\'' as i32,
        KEY_GRAVE => '`' as i32,
        KEY_BACKSLASH => '\\' as i32,
        KEY_COMMA => ',' as i32,
        KEY_DOT => '.' as i32,
        KEY_SLASH => '/' as i32,
        KEY_SPACE => K_SPACE,
        KEY_KPASTERISK => '*' as i32,
        KEY_RIGHTCTRL | KEY_LEFTCTRL => K_CTRL,
        KEY_RIGHTSHIFT | KEY_LEFTSHIFT => K_SHIFT,
        KEY_LEFT => K_LEFTARROW,
        KEY_RIGHT => K_RIGHTARROW,
        KEY_UP => K_UPARROW,
        KEY_DOWN => K_DOWNARROW,
        _ => 0,
    }
}

/// `KeycodeFromEvdev` оригинала. Основная сборка Xash — SDL, поэтому
/// по умолчанию ветка SDL; direct-ветка — [`keycode_from_evdev_direct`].
pub fn keycode_from_evdev(keycode: i32, value: i32) -> i32 {
    keycode_from_evdev_sdl(keycode, value)
}

// --- dedup: evdev IO (в самом input_evdevkey.c чтения устройства нет —
// оно в input.c: read(evdev.fds[i], &ev, sizeof(ev)), фильтр EV_KEY). ---
pub const EV_SYN: u16 = 0;
pub const EV_KEY: u16 = 1;

/// Минимальный локальный аналог `struct input_event` (linux/input.h).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EvdevEvent {
    pub sec: i64,
    pub usec: i64,
    pub type_: u16,
    pub code: u16,
    pub value: i32,
}

impl EvdevEvent {
    pub const fn new(type_: u16, code: u16, value: i32) -> Self {
        Self { sec: 0, usec: 0, type_, code, value }
    }
}

/// Источник evdev-событий (локальный трейт вместо прямого /dev/input IO).
pub trait EvdevKeyReader {
    fn read_event(&mut self) -> Option<EvdevEvent>;
}

/// `keycode_from_event`: как вызов в input.c — `KeycodeFromEvdev(ev.code, ev.value)`.
pub fn keycode_from_event(ev: &EvdevEvent) -> i32 {
    keycode_from_evdev(ev.code as i32, ev.value)
}

/// Следующее EV_KEY событие -> keynum; остальные типы пропускаются, None = конец потока.
pub fn next_keycode<R: EvdevKeyReader>(reader: &mut R) -> Option<i32> {
    loop {
        let ev = reader.read_event()?;
        if ev.type_ == EV_KEY {
            return Some(keycode_from_event(&ev));
        }
    }
}

/// Реальное устройство `/dev/input/event*` (input.c Evdev_FillEventQueue):
/// open O_RDONLY|O_NONBLOCK, read struct input_event (24 байта на 64-бит:
/// timeval 16 + type u16 + code u16 + value i32). EVIOCGRAB — опционально
/// интегратором; здесь не грабим (совместно с X/Wayland не конфликтуем).
pub struct EvdevDevice {
    path: std::path::PathBuf,
    file: Option<std::fs::File>,
}

impl EvdevDevice {
    pub fn open<P: AsRef<std::path::Path>>(path: P) -> Self {
        use std::os::unix::fs::OpenOptionsExt as _;
        let p = path.as_ref().to_path_buf();
        let file = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(0o2000 /* O_NONBLOCK */)
            .open(&p)
            .ok();
        Self { path: p, file }
    }
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }
    /// Устройство открыто успешно.
    pub fn is_open(&self) -> bool {
        self.file.is_some()
    }
}

impl EvdevKeyReader for EvdevDevice {
    fn read_event(&mut self) -> Option<EvdevEvent> {
        use std::io::Read as _;
        let f = self.file.as_mut()?;
        let mut buf = [0u8; 24];
        match f.read_exact(&mut buf) {
            Ok(()) => {}
            Err(_) => return None,
        }
        let rd64 = |o: usize| i64::from_le_bytes(buf[o..o + 8].try_into().unwrap());
        Some(EvdevEvent {
            sec: rd64(0),
            usec: rd64(8),
            type_: u16::from_le_bytes(buf[16..18].try_into().unwrap()),
            code: u16::from_le_bytes(buf[18..20].try_into().unwrap()),
            value: i32::from_le_bytes(buf[20..24].try_into().unwrap()),
        })
    }
}

// --- RUNTIME VIEW API (additive) ---
// Этот крейт исходно — порт `input_evdevkey.c`; раздел ниже добавляет
// нейтральный per-frame расчёт view/refdef по семантике
// `engine/client/cl_view.c` `V_SetupRefDef` (viewport/sb_lines,
// `bound(10, scr_fov, 150)`, `V_CalcFov`) и копированию
// simorg/viewheight/punchangle. `angles`/`vieworg` в C ставит клиентская
// DLL (`pfnCalcRefdef`); здесь — runtime-удобство: `angles+punchangle`
// и `origin+view_ofs` (см. SUMMARY.md, раздел RUNTIME VIEW API).

/// `vec3_t` как `[f32; 3]` (как в cl_view-порте W2-B026).
pub type Vec3 = [f32; 3];

const DEG2RAD: f32 = core::f32::consts::PI / 180.0;
const RAD2DEG: f32 = 180.0 / core::f32::consts::PI;

/// C-макрос `bound(low, num, high)` (тернарная семантика, как в C).
pub fn bound_f32(low: f32, num: f32, high: f32) -> f32 {
    let boundmax = if num < high { num } else { high };
    if boundmax >= low { boundmax } else { low }
}

/// dedup: `V_CalcFov` (`engine/client/gl_rmath.c`): плохой `fov_x`
/// сбрасывается в 90, возвращает vertical FOV. При вырожденном
/// viewport (ширина/высота <= 0 или не конечны) возвращает clampнутый
/// `fov_x` без изменения — отклонение от C (там деление на 0), только
/// для вырожденных входов.
pub fn calc_fov_y(fov_x: &mut f32, width: f32, height: f32) -> f32 {
    if !fov_x.is_finite() || *fov_x < 1.0 || *fov_x > 170.0 {
        *fov_x = 90.0;
    }
    if !(width > 0.0) || !(height > 0.0) {
        return *fov_x;
    }
    let x = width / ((*fov_x * DEG2RAD) * 0.5).tan();
    if !x.is_finite() || x == 0.0 {
        return *fov_x;
    }
    (height / x).atan() * RAD2DEG * 2.0
}

fn finite_or_zero(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

fn finite_vec3(v: Vec3) -> Vec3 {
    [finite_or_zero(v[0]), finite_or_zero(v[1]), finite_or_zero(v[2])]
}

/// Per-frame вход для [`compute_frame_view`] (runtime view API).
/// `realtime` -> `cl.time` (`refdef.time` в C хранится как `float`;
/// здесь `f64`, чтобы не терять точность входного хост-таймера),
/// `frametime` -> `host.frametime`, `fov` -> cvar `scr_fov`
/// (`cl.scr_fov`), `scr_width`/`scr_height` -> cvars
/// `scr_width`/`scr_height`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameViewInput {
    pub realtime: f64,
    pub frametime: f64,
    pub fov: f32,
    pub scr_width: i32,
    pub scr_height: i32,
}

impl Default for FrameViewInput {
    fn default() -> Self {
        Self { realtime: 0.0, frametime: 0.0, fov: 90.0, scr_width: 640, scr_height: 480 }
    }
}

/// cls/cl-подобное состояние на кадр (runtime view API): источники
/// `V_SetupRefDef` — `cl.frame.client.origin`/`cl.predicted.origin`
/// (-> `simorg`), `view_ofs` (-> `viewheight`), `punchangle`,
/// `scr_viewsize->integer` (-> `viewsize`). `angles` — клиентские
/// view angles (в C их ставит `pfnCalcRefdef`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameViewState {
    pub origin: Vec3,
    pub angles: Vec3,
    pub view_ofs: Vec3,
    pub velocity: Vec3,
    pub punchangle: Vec3,
    /// `scr_viewsize->integer`; по умолчанию 120 = полный экран
    /// (в C: `sb_lines = 0`, `size = min(viewsize, 100) = 100`).
    pub viewsize: i32,
}

impl Default for FrameViewState {
    fn default() -> Self {
        Self {
            origin: [0.0; 3],
            angles: [0.0; 3],
            view_ofs: [0.0; 3],
            velocity: [0.0; 3],
            punchangle: [0.0; 3],
            viewsize: 120,
        }
    }
}

/// Результат [`compute_frame_view`] — минимальный runtime `refdef`:
/// `origin` = `simorg`, `vieworg` = `origin + view_ofs`,
/// `angles` = `state.angles + punchangle`, `fov` = финальный
/// `fov_x`, `viewport` = `[x, y, width, height]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameRefDef {
    pub origin: Vec3,
    pub angles: Vec3,
    pub vieworg: Vec3,
    pub fov: f32,
    pub fov_y: f32,
    pub viewport: [i32; 4],
    pub punchangle: Vec3,
    /// Из [`FrameViewInput::realtime`] (C: `cl.time` -> `refdef.time`).
    pub realtime: f64,
    /// Из [`FrameViewInput::frametime`] (C: `host.frametime`).
    pub frametime: f64,
}

/// Per-frame расчёт refdef: viewport по `viewsize`/`sb_lines`
/// (cl_view.c:70-87), `fov = bound(10, input.fov, 150)` (cl_view.c:89)
/// плюс `V_CalcFov` для `fov_y` (cl_view.c:92-93; widescreen
/// `V_AdjustFov` здесь не применяется — нет `glState.wideScreen`/
/// `r_adjust_fov` в нейтральном API). Не конечные компоненты
/// состояния/входа заменяются на 0 (fov — на 90 до clamp).
pub fn compute_frame_view(input: &FrameViewInput, state: &FrameViewState) -> FrameRefDef {
    let sw = input.scr_width.max(0);
    let sh = input.scr_height.max(0);
    let viewsize = state.viewsize;
    let sb_lines: i32 = if viewsize >= 120 {
        0
    } else if viewsize >= 110 {
        24
    } else {
        48
    };
    let size = viewsize.clamp(0, 100); // C: min(scr_viewsize, 100); clamp >= 0 — защита вырожденного cvar
    let mut vp_w = sw * size / 100;
    let mut vp_h = sh * size / 100;
    if vp_h > sh - sb_lines {
        vp_h = sh - sb_lines;
    }
    if vp_h > sh {
        vp_h = sh;
    }
    vp_w = vp_w.max(0);
    vp_h = vp_h.max(0);
    let viewport = [
        ((sw - vp_w) / 2).max(0),
        ((sh - sb_lines - vp_h) / 2).max(0),
        vp_w,
        vp_h,
    ];

    let mut fov_x = bound_f32(10.0, if input.fov.is_finite() { input.fov } else { 90.0 }, 150.0);
    let fov_y = calc_fov_y(&mut fov_x, vp_w as f32, vp_h as f32);

    let origin = finite_vec3(state.origin);
    let view_ofs = finite_vec3(state.view_ofs);
    let punchangle = finite_vec3(state.punchangle);
    let angles_in = finite_vec3(state.angles);
    FrameRefDef {
        origin,
        angles: [
            angles_in[0] + punchangle[0],
            angles_in[1] + punchangle[1],
            angles_in[2] + punchangle[2],
        ],
        vieworg: [origin[0] + view_ofs[0], origin[1] + view_ofs[1], origin[2] + view_ofs[2]],
        fov: fov_x,
        fov_y,
        viewport,
        punchangle,
        realtime: if input.realtime.is_finite() { input.realtime } else { 0.0 },
        frametime: if input.frametime.is_finite() { input.frametime.max(0.0) } else { 0.0 },
    }
}

/// Нейтральные per-frame getter'ы для хоста (W2-B019 `RealClientHost`):
/// все методы с дефолтами, переопределять только нужное.
pub trait ViewHost {
    fn view_origin(&self) -> Vec3 {
        [0.0; 3]
    }
    fn view_angles(&self) -> Vec3 {
        [0.0; 3]
    }
    fn view_ofs(&self) -> Vec3 {
        [0.0; 3]
    }
    fn view_velocity(&self) -> Vec3 {
        [0.0; 3]
    }
    fn punchangle(&self) -> Vec3 {
        [0.0; 3]
    }
    fn viewsize(&self) -> i32 {
        120
    }
    fn frame_view_state(&self) -> FrameViewState {
        FrameViewState {
            origin: self.view_origin(),
            angles: self.view_angles(),
            view_ofs: self.view_ofs(),
            velocity: self.view_velocity(),
            punchangle: self.punchangle(),
            viewsize: self.viewsize(),
        }
    }
}

/// [`compute_frame_view`] через [`ViewHost`]: хост отдаёт состояние
/// кадра, `input.fov` остаётся источником FOV (cvar читает хост).
pub fn compute_frame_view_from_host<H: ViewHost>(input: &FrameViewInput, host: &H) -> FrameRefDef {
    compute_frame_view(input, &host.frame_view_state())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_shape_and_spots() {
        assert_eq!(EVDEV_KEYCODES.len(), 249);
        assert_eq!(EVDEV_KEYCODES[0], SDL_SCANCODE_UNKNOWN);
        assert_eq!(EVDEV_KEYCODES[1], SDL_SCANCODE_ESCAPE);
        assert_eq!(EVDEV_KEYCODES[16], SDL_SCANCODE_Q);
        assert_eq!(EVDEV_KEYCODES[28], SDL_SCANCODE_RETURN);
        assert_eq!(EVDEV_KEYCODES[59], SDL_SCANCODE_F1);
        assert_eq!(EVDEV_KEYCODES[87], SDL_SCANCODE_F11);
        assert_eq!(EVDEV_KEYCODES[96], SDL_SCANCODE_KP_ENTER);
        assert_eq!(EVDEV_KEYCODES[102], SDL_SCANCODE_HOME);
        assert_eq!(EVDEV_KEYCODES[248], SDL_SCANCODE_UNKNOWN);
    }

    #[test]
    fn sdl_default_keymap_replica() {
        assert_eq!(sdl_get_key_from_scancode(SDL_SCANCODE_UNKNOWN), 0);
        assert_eq!(sdl_get_key_from_scancode(SDL_SCANCODE_A), 'a' as i32);
        assert_eq!(sdl_get_key_from_scancode(SDL_SCANCODE_1), '1' as i32);
        assert_eq!(sdl_get_key_from_scancode(SDL_SCANCODE_0), '0' as i32);
        assert_eq!(sdl_get_key_from_scancode(SDL_SCANCODE_RETURN), SDLK_RETURN);
        assert_eq!(sdl_get_key_from_scancode(SDL_SCANCODE_DELETE), SDLK_DELETE);
        assert_eq!(sdl_get_key_from_scancode(SDL_SCANCODE_F1), SDLK_F1);
        assert_eq!(sdl_get_key_from_scancode(SDL_SCANCODE_KP_1), SDLK_KP_1);
        assert_eq!(sdl_get_key_from_scancode(SDL_SCANCODE_LANG1), 0); // дыра SDL_default_keymap
        assert_eq!(sdl_get_key_from_scancode(50), '#' as i32);
        assert_eq!(sdl_get_key_from_scancode(-1), 0);
        assert_eq!(sdl_get_key_from_scancode(SDL_NUM_SCANCODES), 0);
    }

    #[test]
    fn sdl_branch() {
        assert_eq!(keycode_from_evdev_sdl(1, 1), K_ESCAPE);
        assert_eq!(keycode_from_evdev_sdl(2, 1), '1' as i32);
        assert_eq!(keycode_from_evdev_sdl(16, 1), 'q' as i32);
        assert_eq!(keycode_from_evdev_sdl(14, 1), K_BACKSPACE);
        assert_eq!(keycode_from_evdev_sdl(28, 1), K_ENTER);
        assert_eq!(keycode_from_evdev_sdl(29, 1), K_CTRL);
        assert_eq!(keycode_from_evdev_sdl(54, 1), K_SHIFT);
        assert_eq!(keycode_from_evdev_sdl(56, 1), K_ALT);
        assert_eq!(keycode_from_evdev_sdl(102, 1), K_HOME);
        assert_eq!(keycode_from_evdev_sdl(113 - 10, 1), K_UPARROW); // KEY_UP=103
        assert_eq!(keycode_from_evdev_sdl(59, 1), K_F1); // scancode 58 + 77
        assert_eq!(keycode_from_evdev_sdl(87, 1), K_F11); // scancode 68 + 77
        assert_eq!(keycode_from_evdev_sdl(114, 1), 'e' as i32); // VOLUMEDOWN -> 'e' по C
        assert_eq!(keycode_from_evdev_sdl(115, 1), K_SPACE); // VOLUMEUP -> K_SPACE по C
        // BUGBUG как в C: KP_7 -> scancode 95, 95 - 41 = 54
        assert_eq!(keycode_from_evdev_sdl(71, 1), 54);
        assert_eq!(keycode_from_evdev_sdl(79, 1), 48); // KP_1: 89 - 41
        // KP_ENTER (96) вне диапазона KP_1..KP_0 -> сырой keysym TO_KEYCODE(88)
        assert_eq!(keycode_from_evdev_sdl(96, 1), sdl_scancode_to_keycode(SDL_SCANCODE_KP_ENTER));
        assert_eq!(keycode_from_evdev_sdl(122, 1), 0); // LANG1 -> keysym 0
        assert_eq!(keycode_from_evdev_sdl(0, 1), 0);
        assert_eq!(keycode_from_evdev_sdl(84, 1), 0);
        assert_eq!(keycode_from_evdev_sdl(249, 1), 0);
        assert_eq!(keycode_from_evdev_sdl(999, 1), 0);
        assert_eq!(keycode_from_evdev_sdl(-5, 1), 0);
        assert_eq!(keycode_from_evdev(16, 0), 'q' as i32);
    }

    #[test]
    fn direct_branch() {
        assert_eq!(keycode_from_evdev_direct(KEY_1, 1), '1' as i32);
        assert_eq!(keycode_from_evdev_direct(KEY_0, 1), '0' as i32);
        assert_eq!(keycode_from_evdev_direct(KEY_Q, 1), 'q' as i32);
        assert_eq!(keycode_from_evdev_direct(KEY_ESC, 1), K_ESCAPE);
        assert_eq!(keycode_from_evdev_direct(KEY_BACKSPACE, 1), K_BACKSPACE);
        assert_eq!(keycode_from_evdev_direct(KEY_ENTER, 1), K_ENTER);
        assert_eq!(keycode_from_evdev_direct(KEY_TAB, 1), K_TAB);
        assert_eq!(keycode_from_evdev_direct(KEY_SPACE, 1), K_SPACE);
        assert_eq!(keycode_from_evdev_direct(KEY_LEFTBRACE, 1), '[' as i32);
        assert_eq!(keycode_from_evdev_direct(KEY_BACKSLASH, 1), '\\' as i32);
        assert_eq!(keycode_from_evdev_direct(KEY_APOSTROPHE, 1), '\'' as i32);
        assert_eq!(keycode_from_evdev_direct(KEY_KPASTERISK, 1), '*' as i32);
        assert_eq!(keycode_from_evdev_direct(KEY_KP7, 1), K_KP_HOME);
        assert_eq!(keycode_from_evdev_direct(KEY_KP0, 1), K_KP_INS);
        assert_eq!(keycode_from_evdev_direct(KEY_KPDOT, 1), K_KP_DEL);
        assert_eq!(keycode_from_evdev_direct(KEY_KPENTER, 1), K_KP_ENTER);
        assert_eq!(keycode_from_evdev_direct(KEY_KP5, 1), K_KP_5);
        assert_eq!(keycode_from_evdev_direct(KEY_LEFTCTRL, 1), K_CTRL);
        assert_eq!(keycode_from_evdev_direct(KEY_RIGHTSHIFT, 1), K_SHIFT);
        assert_eq!(keycode_from_evdev_direct(KEY_UP, 1), K_UPARROW);
        assert_eq!(keycode_from_evdev_direct(KEY_DOWN, 1), K_DOWNARROW);
        assert_eq!(keycode_from_evdev_direct(59, 1), 0); // KEY_F1 в direct-switch нет
        assert_eq!(keycode_from_evdev_direct(0, 1), 0);
        assert_eq!(keycode_from_evdev_direct(999, 1), 0);
    }

    struct MockReader { events: std::collections::VecDeque<EvdevEvent> }
    impl EvdevKeyReader for MockReader {
        fn read_event(&mut self) -> Option<EvdevEvent> { self.events.pop_front() }
    }

    #[test]
    fn reader_trait_filters_ev_key() {
        let mut r = MockReader { events: [
            EvdevEvent::new(EV_SYN, 0, 0),
            EvdevEvent::new(EV_KEY, KEY_Q as u16, 1),
            EvdevEvent::new(EV_KEY, KEY_KP7 as u16, 1),
        ].into_iter().collect() };
        assert_eq!(next_keycode(&mut r), Some('q' as i32));
        assert_eq!(next_keycode(&mut r), Some(54)); // SDL-ветка, BUGBUG KP
        assert_eq!(next_keycode(&mut r), None);
        let ev = EvdevEvent::new(EV_KEY, 103, 1);
        assert_eq!(keycode_from_event(&ev), K_UPARROW);
    }

    #[test]
    fn compute_frame_view_default_input() {
        let input = FrameViewInput::default();
        let rd = compute_frame_view(&input, &FrameViewState::default());
        assert_eq!(rd.fov, input.fov);
        assert_eq!(rd.viewport, [0, 0, 640, 480]);
        assert!(rd.origin.iter().all(|v| v.is_finite()));
        assert!(rd.vieworg.iter().all(|v| v.is_finite()));
        // 640x480 при fov_x=90: fov_y = 2*atan(480/640) в градусах
        assert!((rd.fov_y - 73.739795).abs() < 0.01);
    }

    #[test]
    fn compute_frame_view_applies_state_clamps_fov_and_host() {
        let input = FrameViewInput {
            realtime: 1.5,
            frametime: 0.016,
            fov: 200.0, // bound(10, .., 150) как cl_view.c:89
            scr_width: 800,
            scr_height: 600,
        };
        let state = FrameViewState {
            origin: [10.0, 20.0, 30.0],
            angles: [0.0, 90.0, 0.0],
            view_ofs: [0.0, 0.0, 28.0],
            velocity: [1.0, 0.0, 0.0],
            punchangle: [2.0, 0.0, 0.0],
            viewsize: 100, // sb_lines=48: высота клиппится в 600-48
        };
        let rd = compute_frame_view(&input, &state);
        assert_eq!(rd.fov, 150.0);
        assert_eq!(rd.viewport, [0, 0, 800, 552]);
        assert_eq!(rd.origin, [10.0, 20.0, 30.0]);
        assert_eq!(rd.vieworg, [10.0, 20.0, 58.0]);
        assert_eq!(rd.angles, [2.0, 90.0, 0.0]);
        assert_eq!(rd.punchangle, [2.0, 0.0, 0.0]);
        assert_eq!(rd.realtime, 1.5);
        assert_eq!(rd.frametime, 0.016);

        struct Host;
        impl ViewHost for Host {
            fn view_origin(&self) -> Vec3 {
                [5.0, 6.0, 7.0]
            }
        }
        let rd2 = compute_frame_view_from_host(&FrameViewInput::default(), &Host);
        assert_eq!(rd2.origin, [5.0, 6.0, 7.0]);
        assert_eq!(rd2.fov, 90.0);
        assert_eq!(rd2.viewport, [0, 0, 640, 480]);
    }
}
