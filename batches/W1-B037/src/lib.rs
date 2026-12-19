//! Порт `xash3d/engine/customentity.h` (39 строк) — custom entities / beams.
//!
//! В C только: два function-like макроса `BEAMENT_ENTITY` /
//! `BEAMENT_ATTACHMENT`, анонимный enum типов луча (`BEAM_POINTS` ..
//! `BEAM_HOSE`, «Beam types, encoded as a byte» — в коде движка это
//! младший полубайт `rendermode`, `beamType = rendermode & 0x0F` в
//! `engine/client/gl_beams.c`) и четыре флага `BEAM_F*`.
//! Структур, функций и fn-pointer'ов в файле нет; зависимых типов нет.
//! Include guard `CUSTOMENTITY_H` не портируется.
//!
//! Соответствие C → Rust:
//! - анонимный enum → [`BeamType`] (`#[repr(i32)]`: C-enum на целевой
//!   платформе имеет представление `int`, размер 4 байта; имя типа
//!   придумано — в C у enum нет тега) с вариантами в C-именах, плюс
//!   плоские `c_int`-константы тех же имён для C-кода вида
//!   `switch (int beamType)`;
//! - `#define BEAM_F*` → `pub const ...: c_int` (значения без изменений);
//! - function-like макросы → типизированные `pub const fn beament_*
//!   (c_int) -> c_int` (основной API: все вызовы в C — с `int`) и
//!   одноимённые `#[macro_export]` макросы [`BEAMENT_ENTITY`] /
//!   [`BEAMENT_ATTACHMENT`] для нетипизированных C-вызовов.
//!
//! Кодировка Start/End entity (комментарий в C): младшие 12 бит —
//! индекс entity, биты 12..16 — attachment. Вызывающие стороны в C
//! для отрицательных значений сначала делают негу (`-index`), макросы
//! этого не скрывают — и Rust-версии повторяют это поведение буквально.

#![allow(non_camel_case_types, non_snake_case)]

use std::os::raw::c_int;

// ---- beam flags ----

/// C: `#define BEAM_FSINE 0x10`
///
/// integrator: dedup — численно равен `FBEAM_SINENOISE` из
/// `xash3d/common/beamdef.h` (0x10); там же `BEAM_FSOLID`=`FBEAM_SOLID`
/// (0x20), `BEAM_FSHADEIN`=`FBEAM_SHADEIN` (0x40),
/// `BEAM_FSHADEOUT`=`FBEAM_SHADEOUT` (0x80).
pub const BEAM_FSINE: c_int = 0x10;

/// C: `#define BEAM_FSOLID 0x20` (integrator: dedup с `FBEAM_SOLID`).
pub const BEAM_FSOLID: c_int = 0x20;

/// C: `#define BEAM_FSHADEIN 0x40` (integrator: dedup с `FBEAM_SHADEIN`).
pub const BEAM_FSHADEIN: c_int = 0x40;

/// C: `#define BEAM_FSHADEOUT 0x80` (integrator: dedup с `FBEAM_SHADEOUT`).
pub const BEAM_FSHADEOUT: c_int = 0x80;

// ---- beam types: анонимный C-enum ----

/// Тип луча: C `enum { BEAM_POINTS = 0, BEAM_ENTPOINT, BEAM_ENTS, BEAM_HOSE }`
/// (анонимный — имя `BeamType` придумано при порте).
///
/// `#[repr(i32)]`: представление C-enum'а — `int`, размер 4 байта.
/// «Encoded as a byte» в C имеет в виду упаковку в младший полубайт
/// `rendermode`, а не размер C-типа.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum BeamType {
    /// C: `BEAM_POINTS = 0`
    #[default]
    BEAM_POINTS = 0,
    /// C: `BEAM_ENTPOINT` (= 1)
    BEAM_ENTPOINT = 1,
    /// C: `BEAM_ENTS` (= 2)
    BEAM_ENTS = 2,
    /// C: `BEAM_HOSE` (= 3)
    BEAM_HOSE = 3,
}

impl BeamType {
    /// Все варианты, в C-порядке дискриминантов.
    pub const ALL: [Self; 4] = [
        Self::BEAM_POINTS,
        Self::BEAM_ENTPOINT,
        Self::BEAM_ENTS,
        Self::BEAM_HOSE,
    ];

    /// C-дискриминант (`0..=3`).
    pub const fn as_c_int(self) -> c_int {
        self as c_int
    }

    /// Конверсия из сырого `int` (например, `rendermode & 0x0F`):
    /// `None` для значений вне `0..=3` (в C `switch` без `default`
    /// просто ничего не делал).
    pub const fn from_c_int(v: c_int) -> Option<Self> {
        match v {
            0 => Some(Self::BEAM_POINTS),
            1 => Some(Self::BEAM_ENTPOINT),
            2 => Some(Self::BEAM_ENTS),
            3 => Some(Self::BEAM_HOSE),
            _ => None,
        }
    }
}

impl From<BeamType> for c_int {
    fn from(v: BeamType) -> Self {
        v.as_c_int()
    }
}

impl TryFrom<c_int> for BeamType {
    type Error = ();

    fn try_from(v: c_int) -> Result<Self, Self::Error> {
        BeamType::from_c_int(v).ok_or(())
    }
}

/// C: `BEAM_POINTS = 0` (плоская константа анонимного enum'а в C — `int`).
pub const BEAM_POINTS: c_int = 0;

/// C: `BEAM_ENTPOINT` = 1 (плоская константа анонимного enum'а).
pub const BEAM_ENTPOINT: c_int = 1;

/// C: `BEAM_ENTS` = 2 (плоская константа анонимного enum'а).
pub const BEAM_ENTS: c_int = 2;

/// C: `BEAM_HOSE` = 3 (плоская константа анонимного enum'а).
pub const BEAM_HOSE: c_int = 3;

// ---- BEAMENT_ENTITY / BEAMENT_ATTACHMENT ----

/// C: `#define BEAMENT_ENTITY( x ) ((x) & 0xFFF)` — индекс entity
/// (младшие 12 бит закодированного значения).
pub const fn beament_entity(x: c_int) -> c_int {
    x & 0xFFF
}

/// C: `#define BEAMENT_ATTACHMENT( x ) (((x)>>12) & 0xF)` — attachment
/// (биты 12..16 закодированного значения).
pub const fn beament_attachment(x: c_int) -> c_int {
    (x >> 12) & 0xF
}

/// C-макрос `#define BEAMENT_ENTITY( x ) ((x) & 0xFFF)` в виде макроса:
/// нетипизированный, как в C (работает с любым целочисленным типом,
/// в который умещается литерал `0xFFF`). Для `c_int` предпочтительнее
/// [`beament_entity`].
#[macro_export]
macro_rules! BEAMENT_ENTITY {
    ($x:expr) => {
        ($x & 0xFFF)
    };
}

/// C-макрос `#define BEAMENT_ATTACHMENT( x ) (((x)>>12) & 0xF)` в виде
/// макроса: нетипизированный, как в C. Для `c_int` предпочтительнее
/// [`beament_attachment`].
#[macro_export]
macro_rules! BEAMENT_ATTACHMENT {
    ($x:expr) => {
        ((($x) >> 12) & 0xF)
    };
}
