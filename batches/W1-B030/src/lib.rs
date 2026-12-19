//! Порт `xash3d/common/studio_event.h` — событие анимационной модели в кадре.
//!
//! Точный порт: `#[repr(C)]`, C-порядок/имена полей и размеры сохранены.
//! `int` — `i32`, фиксированный `char[64]` — `[i8; 64]` (C `char` на целевой
//! платформе знаковый, размер элемента 1 байт, layout от выбора i8/u8 не
//! меняется). Функций и констант в заголовке нет; include guard
//! (`STUDIO_EVENT_H`) не портирован. Зависимостей и внешних типов нет.

#![allow(non_camel_case_types)]

/// C: `typedef struct mstudioevent_s { ... } mstudioevent_t;`
///
/// Событие в анимационной последовательности: кадр, номер события,
/// тип и строковые опции (текст из `options` в StudioMDL/компиляторе).
/// Layout (без паддинга): size 76, align 4; `event` в 4, `type` в 8,
/// `options` в 12. Поле `type` — ключевое слово Rust, пишется как `r#type`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct mstudioevent_t {
    /// C: `int frame`
    pub frame: i32,
    /// C: `int event`
    pub event: i32,
    /// C: `int type`
    pub r#type: i32,
    /// C: `char options[64]`
    pub options: [i8; 64],
}

// Вручную: `Default` для `[i8; 64]` в std не реализован (только до 32).
impl Default for mstudioevent_t {
    fn default() -> Self {
        Self {
            frame: 0,
            event: 0,
            r#type: 0,
            options: [0; 64],
        }
    }
}
