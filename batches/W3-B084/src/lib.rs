//! Порт `xash3d/loader/debug.h` (12 строк).
//!
//! Исходник:
//! ```text
//! #ifdef DEBUG
//! #define TRACE printf
//! #define dbg_printf printf
//! #else
//! #define TRACE(...)
//! #define dbg_printf(...)
//! #endif
//! ```
//!
//! Сопоставление с Rust: `DEBUG` → [`cfg!(debug_assertions)`](DEBUG);
//! `TRACE`/`dbg_printf` → одноимённые макросы (плюс snake_case алиасы
//! `trace`/`dbg_printf`): при `debug_assertions` разворачиваются в
//! `print!` (аналог `printf`, без автоматического перевода строки),
//! иначе — в пустое выражение `{}`, аргументы выбрасываются, как в C.

/// `true` в debug-сборке (`#ifdef DEBUG` в исходнике).
pub const DEBUG: bool = cfg!(debug_assertions);

/// `TRACE(...)` из `debug.h`: в DEBUG — `printf(...)`, иначе no-op.
#[cfg(debug_assertions)]
#[macro_export]
#[allow(non_snake_case)]
macro_rules! TRACE {
    ($($t:tt)*) => {
        print!($($t)*)
    };
}

/// `TRACE(...)` из `debug.h`: в DEBUG — `printf(...)`, иначе no-op.
#[cfg(not(debug_assertions))]
#[macro_export]
#[allow(non_snake_case)]
macro_rules! TRACE {
    ($($t:tt)*) => {{}};
}

/// `trace!(...)` — snake_case алиас [`TRACE`].
#[cfg(debug_assertions)]
#[macro_export]
macro_rules! trace {
    ($($t:tt)*) => {
        print!($($t)*)
    };
}

/// `trace!(...)` — snake_case алиас [`TRACE`].
#[cfg(not(debug_assertions))]
#[macro_export]
macro_rules! trace {
    ($($t:tt)*) => {{}};
}

/// `dbg_printf(...)` из `debug.h`: в DEBUG — `printf(...)`, иначе no-op.
#[cfg(debug_assertions)]
#[macro_export]
macro_rules! dbg_printf {
    ($($t:tt)*) => {
        print!($($t)*)
    };
}

/// `dbg_printf(...)` из `debug.h`: в DEBUG — `printf(...)`, иначе no-op.
#[cfg(not(debug_assertions))]
#[macro_export]
macro_rules! dbg_printf {
    ($($t:tt)*) => {{}};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_constant_matches_cfg() {
        assert_eq!(DEBUG, cfg!(debug_assertions));
    }

    #[test]
    fn trace_macros_expand() {
        // В debug — print!, в release — {} (аргументы выбрасываются).
        crate::TRACE!("trace {}", 1);
        crate::trace!("trace");
        crate::dbg_printf!("dbg {}", 2);
    }
}
