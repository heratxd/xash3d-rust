//! Порт `xash3d/mainui/BtnsBMPTable.h` (103 строки) — таблица
//! стандартных кнопок главного меню (`EDefaultBtns`): индексы
//! картинок кнопок (`PC_*`), нестандартные кнопки (`PC_Gamepad` /
//! `PC_Touch`) и состояния кнопки (`BUTTON_*`).
//!
//! Перенесено точно: порядок и значения перечисления (0..=71,
//! `PC_BUTTONCOUNT` последним — размер массива картинок в C),
//! строковые `#define` и целочисленные `#define` состояний.
//! Зависимых типов в файле нет; `#include` отсутствует.
//!
//! Интегратору: dedup не требуется — локальных dep-типов нет.
//! `PC_GAMEPAD`/`PC_TOUCH` в оригинале — строковые макросы, НЕ
//! члены `EDefaultBtns`, поэтому в Rust это `&str`-константы,
//! а не варианты перечисления.

#![allow(non_camel_case_types, non_snake_case, dead_code)]

/// C: `enum EDefaultBtns` (без `typedef` — в C тип пишется
/// `enum EDefaultBtns`). Все дискриминанты заданы явно и равны
/// соответствующим значениям в оригинале; `PC_BUTTONCOUNT = 71` —
/// sentinel «must be last» (в C им задан размер массива
/// `buttonsPics[PC_BUTTONCOUNT]` в `BaseMenu.h`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum EDefaultBtns {
    #[default]
    PC_NEW_GAME = 0,
    PC_RESUME_GAME = 1,
    PC_HAZARD_COURSE = 2,
    PC_CONFIG = 3,
    PC_LOAD_GAME = 4,
    PC_SAVE_LOAD_GAME = 5,
    PC_VIEW_README = 6,
    PC_QUIT = 7,
    PC_MULTIPLAYER = 8,
    PC_EASY = 9,
    PC_MEDIUM = 10,
    PC_DIFFICULT = 11,
    PC_SAVE_GAME = 12,
    PC_LOAD_GAME2 = 13,
    PC_CANCEL = 14,
    PC_GAME_OPTIONS = 15,
    PC_VIDEO = 16,
    PC_AUDIO = 17,
    PC_CONTROLS = 18,
    PC_DONE = 19,
    PC_QUICKSTART = 20,
    PC_USE_DEFAULTS = 21,
    PC_OK = 22,
    PC_VID_OPT = 23,
    PC_VID_MODES = 24,
    PC_ADV_CONTROLS = 25,
    PC_ORDER_HL = 26,
    PC_DELETE = 27,
    PC_INET_GAME = 28,
    PC_CHAT_ROOMS = 29,
    PC_LAN_GAME = 30,
    PC_CUSTOMIZE = 31,
    PC_SKIP = 32,
    PC_EXIT = 33,
    PC_CONNECT = 34,
    PC_REFRESH = 35,
    PC_FILTER = 36,
    PC_FILTER2 = 37,
    PC_CREATE = 38,
    PC_CREATE_GAME = 39,
    PC_CHAT_ROOMS2 = 40,
    PC_LIST_ROOMS = 41,
    PC_SEARCH = 42,
    PC_SERVERS = 43,
    PC_JOIN = 44,
    PC_FIND = 45,
    PC_CREATE_ROOM = 46,
    PC_JOIN_GAME = 47,
    PC_SEARCH_GAMES = 48,
    PC_FIND_GAME = 49,
    PC_START_GAME = 50,
    PC_VIEW_GAME_INFO = 51,
    PC_UPDATE = 52,
    PC_ADD_SERVER = 53,
    PC_DISCONNECT = 54,
    PC_CONSOLE = 55,
    PC_CONTENT_CONTROL = 56,
    PC_UPDATE2 = 57,
    PC_VISIT_WON = 58,
    PC_PREVIEWS = 59,
    PC_ADV_OPT = 60,
    PC_3DINFO_SITE = 61,
    PC_CUSTOM_GAME = 62,
    PC_ACTIVATE = 63,
    PC_INSTALL = 64,
    PC_VISIT_WEB_SITE = 65,
    PC_REFRESH_LIST = 66,
    PC_DEACTIVATE = 67,
    PC_ADV_OPT2 = 68,
    PC_SPECTATE_GAME = 69,
    PC_SPECTATE_GAMES = 70,
    /// Must be last (sentinel, значение 71).
    PC_BUTTONCOUNT = 71,
}

impl EDefaultBtns {
    /// Все варианты в порядке оригинала, sentinel — последним.
    /// Длина равна `PC_BUTTONCOUNT as usize + 1` (72).
    pub const ALL: [Self; 72] = [
        Self::PC_NEW_GAME,
        Self::PC_RESUME_GAME,
        Self::PC_HAZARD_COURSE,
        Self::PC_CONFIG,
        Self::PC_LOAD_GAME,
        Self::PC_SAVE_LOAD_GAME,
        Self::PC_VIEW_README,
        Self::PC_QUIT,
        Self::PC_MULTIPLAYER,
        Self::PC_EASY,
        Self::PC_MEDIUM,
        Self::PC_DIFFICULT,
        Self::PC_SAVE_GAME,
        Self::PC_LOAD_GAME2,
        Self::PC_CANCEL,
        Self::PC_GAME_OPTIONS,
        Self::PC_VIDEO,
        Self::PC_AUDIO,
        Self::PC_CONTROLS,
        Self::PC_DONE,
        Self::PC_QUICKSTART,
        Self::PC_USE_DEFAULTS,
        Self::PC_OK,
        Self::PC_VID_OPT,
        Self::PC_VID_MODES,
        Self::PC_ADV_CONTROLS,
        Self::PC_ORDER_HL,
        Self::PC_DELETE,
        Self::PC_INET_GAME,
        Self::PC_CHAT_ROOMS,
        Self::PC_LAN_GAME,
        Self::PC_CUSTOMIZE,
        Self::PC_SKIP,
        Self::PC_EXIT,
        Self::PC_CONNECT,
        Self::PC_REFRESH,
        Self::PC_FILTER,
        Self::PC_FILTER2,
        Self::PC_CREATE,
        Self::PC_CREATE_GAME,
        Self::PC_CHAT_ROOMS2,
        Self::PC_LIST_ROOMS,
        Self::PC_SEARCH,
        Self::PC_SERVERS,
        Self::PC_JOIN,
        Self::PC_FIND,
        Self::PC_CREATE_ROOM,
        Self::PC_JOIN_GAME,
        Self::PC_SEARCH_GAMES,
        Self::PC_FIND_GAME,
        Self::PC_START_GAME,
        Self::PC_VIEW_GAME_INFO,
        Self::PC_UPDATE,
        Self::PC_ADD_SERVER,
        Self::PC_DISCONNECT,
        Self::PC_CONSOLE,
        Self::PC_CONTENT_CONTROL,
        Self::PC_UPDATE2,
        Self::PC_VISIT_WON,
        Self::PC_PREVIEWS,
        Self::PC_ADV_OPT,
        Self::PC_3DINFO_SITE,
        Self::PC_CUSTOM_GAME,
        Self::PC_ACTIVATE,
        Self::PC_INSTALL,
        Self::PC_VISIT_WEB_SITE,
        Self::PC_REFRESH_LIST,
        Self::PC_DEACTIVATE,
        Self::PC_ADV_OPT2,
        Self::PC_SPECTATE_GAME,
        Self::PC_SPECTATE_GAMES,
        Self::PC_BUTTONCOUNT,
    ];

    /// Значение `PC_BUTTONCOUNT` — число реальных кнопок (71);
    /// размер C-массива `buttonsPics[PC_BUTTONCOUNT]`.
    pub const BUTTON_COUNT: usize = Self::PC_BUTTONCOUNT as usize;

    /// Дискриминант как `usize` (индекс в C-массивах картинок).
    pub const fn as_usize(self) -> usize {
        self as usize
    }

    /// Дискриминант как `i32` (тип `enum` в C).
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Обратное отображение: `0..=71` → вариант, иначе `None`.
    /// Sentinel `PC_BUTTONCOUNT` включён (как значение `71`).
    pub fn from_usize(value: usize) -> Option<Self> {
        Self::ALL.get(value).copied()
    }

    /// Обратное отображение: `0..=71` → вариант, иначе `None`.
    pub fn from_i32(value: i32) -> Option<Self> {
        if value < 0 {
            None
        } else {
            Self::from_usize(value as usize)
        }
    }
}

// --- Non-standard button images start here (строковые макросы C) ---

/// C: `#define PC_GAMEPAD "gfx/shell/btn_gamepad"` — НЕ член enum.
pub const PC_GAMEPAD: &str = "gfx/shell/btn_gamepad";
/// C: `#define PC_TOUCH "gfx/shell/btn_touch"` — НЕ член enum.
pub const PC_TOUCH: &str = "gfx/shell/btn_touch";

// --- Состояния кнопки (целочисленные макросы C) ---

/// C: `#define BUTTON_NOFOCUS 0`
pub const BUTTON_NOFOCUS: i32 = 0;
/// C: `#define BUTTON_FOCUS 1`
pub const BUTTON_FOCUS: i32 = 1;
/// C: `#define BUTTON_PRESSED 2`
pub const BUTTON_PRESSED: i32 = 2;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discriminants_are_sequential_and_sentinel_last() {
        assert_eq!(EDefaultBtns::PC_BUTTONCOUNT as usize, 71);
        assert_eq!(EDefaultBtns::BUTTON_COUNT, 71);
        assert_eq!(EDefaultBtns::ALL.len(), 72);
        for (i, b) in EDefaultBtns::ALL.iter().enumerate() {
            assert_eq!(b.as_usize(), i, "ALL[{i}]");
            assert_eq!(b.as_i32(), i as i32, "ALL[{i}]");
            assert_eq!(EDefaultBtns::from_usize(i), Some(*b));
            assert_eq!(EDefaultBtns::from_i32(i as i32), Some(*b));
        }
        assert_eq!(EDefaultBtns::ALL[0], EDefaultBtns::PC_NEW_GAME);
        assert_eq!(EDefaultBtns::ALL[70], EDefaultBtns::PC_SPECTATE_GAMES);
        assert_eq!(EDefaultBtns::ALL[71], EDefaultBtns::PC_BUTTONCOUNT);
        assert_eq!(EDefaultBtns::from_usize(72), None);
        assert_eq!(EDefaultBtns::from_i32(-1), None);
        // C enum на целевых компиляторах — int (4 байта).
        assert_eq!(std::mem::size_of::<EDefaultBtns>(), 4);
    }

    #[test]
    fn string_and_state_defines_verbatim() {
        assert_eq!(PC_GAMEPAD, "gfx/shell/btn_gamepad");
        assert_eq!(PC_TOUCH, "gfx/shell/btn_touch");
        assert_eq!(BUTTON_NOFOCUS, 0);
        assert_eq!(BUTTON_FOCUS, 1);
        assert_eq!(BUTTON_PRESSED, 2);
    }
}
