//! Порт `xash3d/common/gameinfo.h` — current game info.
//!
//! Точный порт: `#[repr(C)]`, C-порядок/имена полей и размеры сохранены.
//! Фиксированные char-массивы — `[i8; N]` (C `char` на целевой платформе
//! знаковый, размер элемента 1 байт, layout от выбора i8/u8 не меняется).
//! `short` — `i16`, `int` — `i32`. Функций в заголовке нет; include guard
//! (`GAMEINFO_H`) не портирован. Зависимостей и внешних типов нет.

#![allow(non_camel_case_types)]

/// C: `#define GFL_NOMODELS (1<<0)`
pub const GFL_NOMODELS: i32 = 1 << 0;

/// C: `typedef struct { ... } GAMEINFO;`
///
/// Внутренняя разделяемая структура gameinfo (readonly для частей движка).
/// Layout (без паддинга): size 980, align 4; `flags` в 270, `gamemode` в 976.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GAMEINFO {
    // filesystem info
    /// C: `char gamefolder[64]` — used for change game '-game x'
    pub gamefolder: [i8; 64],
    /// C: `char startmap[64]` — map to start singleplayer game
    pub startmap: [i8; 64],
    /// C: `char trainmap[64]` — map to start hazard course (if specified)
    pub trainmap: [i8; 64],
    /// C: `char title[64]` — Game Main Title
    pub title: [i8; 64],
    /// C: `char version[14]` — game version (optional)
    pub version: [i8; 14],
    /// C: `short flags` — game flags
    pub flags: i16,

    // about mod info
    /// C: `char game_url[256]` — link to a developer's site
    pub game_url: [i8; 256],
    /// C: `char update_url[256]` — link to updates page
    pub update_url: [i8; 256],
    /// C: `char type[64]` — single, toolkit, multiplayer etc
    /// (`type` — ключевое слово Rust, поле пишется как `r#type`)
    pub r#type: [i8; 64],
    /// C: `char date[64]`
    pub date: [i8; 64],
    /// C: `char size[64]` — displayed mod size
    pub size: [i8; 64],

    /// C: `int gamemode`
    pub gamemode: i32,
}

// Вручную: derive Default не работает для `[i8; 64]`/`[i8; 256]`
// (`Default` для массивов — только до длины 32); нужен нулевой default.
impl Default for GAMEINFO {
    fn default() -> Self {
        Self {
            gamefolder: [0; 64],
            startmap: [0; 64],
            trainmap: [0; 64],
            title: [0; 64],
            version: [0; 14],
            flags: 0,
            game_url: [0; 256],
            update_url: [0; 256],
            r#type: [0; 64],
            date: [0; 64],
            size: [0; 64],
            gamemode: 0,
        }
    }
}
