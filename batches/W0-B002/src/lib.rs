//! Порт `xash3d/common/defaults.h` — дефолтный выбор субподсистем (backend)
//! и build-зависимые значения по умолчанию для cvar/констант.
//!
//! Файл в C целиком состоит из условной компиляции (`#ifndef XASH_VIDEO`,
//! `#ifdef XASH_SDL`, `#if defined __ANDROID__`, `#ifdef _WIN32`, …) поверх
//! `#include "backends.h"`. В Rust сборочных макросов C нет, поэтому порт
//! делится на две части:
//!
//! 1. **Хост-разрешённые константы** с именами C (``XASH_VIDEO``, `XASH_TIMER`,
//!    `DEFAULT_TOUCH_ENABLE`, …) — значения для дефолтной не-dedicated,
//!    не-SDL сборки под текущую платформу (Linux: нет Android/iPhone/
//!    Sailfish/Emscripten/Windows, `XASH_DEDICATED`/`XASH_SDL`/`CRASHHANDLER`
//!    не определены, переопределений `XASH_*` снаружи нет). На этой сборке
//!    C-каскад даёт: video/sound/input = `*_NULL` (0), timer = `TIMER_LINUX`
//!    (2), crashhandler = `CRASHHANDLER_NULL` (0).
//! 2. **Резолверы `select_backends` / `select_defaults`** — `const fn`,
//!    повторяющие C-каскады один-в-один для любых флагов сборки. Флаги
//!    (``XASH_DEDICATED``, `XASH_SDL`, `__ANDROID__`, `_WIN32`, `DBGHELP`,
//!    `CRASHHANDLER`, `TARGET_OS_IPHONE`, `__SAILFISH__`, `__EMSCRIPTEN__`,
//!    `XASH_NANOGL`, `XASH_WES`, `XASH_REGAL`) передаются полями
//!    [`BackendOptions`] / [`DefaultOptions`], а внешние `#ifndef`-
//!    переопределения — `Option`-полями `*_override`.
//!    Интегратор в основном крейте задаёт эти флаги из своего build.rs/cfg.
//!
//! Quirk оригинала сохранён: на `_WIN32` без `DBGHELP` блок crashhandler
//! в C не определяет ничего (`XASH_CRASHHANDLER` остаётся undefined) —
//! в [`BackendSelection`] это `crashhandler: None`.
//!
//! Guard `DEFAULTS_H` не портируется (не константа).

// ---- значения бэкендов из включённого `backends.h` ----
//
// integrator: dedup — константы ниже принадлежат `xash3d/common/backends.h`
// (отдельный батч); здесь они локально, чтобы `defaults.h` был самодостаточен.

/// C (`backends.h`): `VIDEO_NULL`
pub const VIDEO_NULL: i32 = 0;
/// C (`backends.h`): `VIDEO_SDL`
pub const VIDEO_SDL: i32 = 1;
/// C (`backends.h`): `VIDEO_ANDROID`
pub const VIDEO_ANDROID: i32 = 2;

/// C (`backends.h`): `SOUND_NULL`
pub const SOUND_NULL: i32 = 0;
/// C (`backends.h`): `SOUND_SDL`
pub const SOUND_SDL: i32 = 1;
/// C (`backends.h`): `SOUND_OPENSLES`
pub const SOUND_OPENSLES: i32 = 2;

/// C (`backends.h`): `CRASHHANDLER_NULL`
pub const CRASHHANDLER_NULL: i32 = 0;
/// C (`backends.h`): `CRASHHANDLER_UCONTEXT`
pub const CRASHHANDLER_UCONTEXT: i32 = 1;
/// C (`backends.h`): `CRASHHANDLER_DBGHELP`
pub const CRASHHANDLER_DBGHELP: i32 = 2;
/// C (`backends.h`): `CRASHHANDLER_WIN32`
pub const CRASHHANDLER_WIN32: i32 = 3;

/// C (`backends.h`): `INPUT_NULL`
pub const INPUT_NULL: i32 = 0;
/// C (`backends.h`): `INPUT_SDL`
pub const INPUT_SDL: i32 = 1;
/// C (`backends.h`): `INPUT_ANDROID`
pub const INPUT_ANDROID: i32 = 2;

/// C (`backends.h`): `TIMER_NULL`
pub const TIMER_NULL: i32 = 0;
/// C (`backends.h`): `TIMER_SDL`
pub const TIMER_SDL: i32 = 1;
/// C (`backends.h`): `TIMER_LINUX`
pub const TIMER_LINUX: i32 = 2;
/// C (`backends.h`): `TIMER_WIN32`
pub const TIMER_WIN32: i32 = 3;

// ---- хост-разрешённый выбор (дефолтная Linux-сборка, без SDL/dedicated) ----

/// C: `XASH_VIDEO` — для дефолтной сборки: Android-ветка не активна,
/// fallback `VIDEO_NULL`. SDL/Dedicated-ветки — в [`select_backends`].
pub const XASH_VIDEO: i32 = if cfg!(target_os = "android") {
    VIDEO_ANDROID
} else {
    VIDEO_NULL
};

/// C: `XASH_TIMER` — fallback без SDL: `_WIN32` → `TIMER_WIN32`, иначе
/// `TIMER_LINUX` (Android-ветка тоже даёт `TIMER_LINUX`).
pub const XASH_TIMER: i32 = if cfg!(windows) {
    TIMER_WIN32
} else {
    TIMER_LINUX
};

/// C: `XASH_INPUT` — Android → `INPUT_ANDROID`, иначе fallback `INPUT_NULL`.
pub const XASH_INPUT: i32 = if cfg!(target_os = "android") {
    INPUT_ANDROID
} else {
    INPUT_NULL
};

/// C: `XASH_SOUND` — Android → `SOUND_OPENSLES`, иначе fallback `SOUND_NULL`.
pub const XASH_SOUND: i32 = if cfg!(target_os = "android") {
    SOUND_OPENSLES
} else {
    SOUND_NULL
};

/// C: `XASH_CRASHHANDLER` — не-Windows без `CRASHHANDLER`: `CRASHHANDLER_NULL`.
/// Windows-ветки см. [`select_backends`] (без `DBGHELP` в C значение вообще
/// не определено → `None`).
pub const XASH_CRASHHANDLER: i32 = CRASHHANDLER_NULL;

// ---- резолвер выбора бэкендов (C-каскад `#ifndef`/`#ifdef` один-в-один) ----

/// Флаги сборки и внешние переопределения для [`select_backends`].
/// Каждое поле — C-макрос из той же ветки `defaults.h`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct BackendOptions {
    /// C: `XASH_DEDICATED`
    pub dedicated: bool,
    /// C: `XASH_SDL`
    pub sdl: bool,
    /// C: `__ANDROID__`
    pub android: bool,
    /// C: `_WIN32`
    pub windows: bool,
    /// C: `CRASHHANDLER` (только non-Windows ветка выбирает `UCONTEXT`)
    pub crashhandler_defined: bool,
    /// C: `DBGHELP` (только Windows ветка выбирает `DBGHELP`)
    pub dbghhelp: bool,
    /// C: заранее определённый `XASH_VIDEO` (блок `#ifndef XASH_VIDEO`)
    pub video_override: Option<i32>,
    /// C: заранее определённый `XASH_TIMER`
    pub timer_override: Option<i32>,
    /// C: заранее определённый `XASH_INPUT`
    pub input_override: Option<i32>,
    /// C: заранее определённый `XASH_SOUND`
    pub sound_override: Option<i32>,
    /// C: заранее определённый `XASH_CRASHHANDLER`
    pub crashhandler_override: Option<i32>,
}

/// Результат [`select_backends`] — значения `XASH_VIDEO`/`XASH_TIMER`/
/// `XASH_INPUT`/`XASH_SOUND`/`XASH_CRASHHANDLER` после всех fallback-ов C.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackendSelection {
    /// C: `XASH_VIDEO`
    pub video: i32,
    /// C: `XASH_TIMER`
    pub timer: i32,
    /// C: `XASH_INPUT`
    pub input: i32,
    /// C: `XASH_SOUND`
    pub sound: i32,
    /// C: `XASH_CRASHHANDLER`; `None` — только случай `_WIN32` без
    /// `DBGHELP`, где C не определяет макрос вообще.
    pub crashhandler: Option<i32>,
}

/// Повторяет каскад `defaults.h` точно в исходном порядке:
///
/// 1. `!XASH_DEDICATED`: `XASH_SDL` → SDL-набор; иначе
///    `__ANDROID__ && !XASH_SDL` → Android-набор (timer — `TIMER_LINUX`).
/// 2. Crashhandler: `_WIN32 && DBGHELP` → `CRASHHANDLER_DBGHELP`;
///    `_WIN32` без `DBGHELP` → не определено (`None`);
///    иначе `CRASHHANDLER` → `CRASHHANDLER_UCONTEXT`; иначе `CRASHHANDLER_NULL`.
/// 3. Fallback-и: timer (`_WIN32` → `TIMER_WIN32`, иначе `TIMER_LINUX`),
///    video → `VIDEO_NULL`, sound → `SOUND_NULL`, input → `INPUT_NULL`.
///
/// Внешние переопределения (`*_override = Some(..)`) эквивалентны
/// макросу, определённому до включения заголовка: они побеждают всё.
pub const fn select_backends(opts: BackendOptions) -> BackendSelection {
    let mut video = opts.video_override;
    let mut timer = opts.timer_override;
    let mut input = opts.input_override;
    let mut sound = opts.sound_override;

    if !opts.dedicated {
        if opts.sdl {
            // C: XASH_SDL — by default, use SDL subsystems
            if video.is_none() {
                video = Some(VIDEO_SDL);
            }
            if timer.is_none() {
                timer = Some(TIMER_SDL);
            }
            if input.is_none() {
                input = Some(INPUT_SDL);
            }
            if sound.is_none() {
                sound = Some(SOUND_SDL);
            }
        } else if opts.android {
            // C: defined __ANDROID__ && !defined XASH_SDL
            if video.is_none() {
                video = Some(VIDEO_ANDROID);
            }
            if timer.is_none() {
                timer = Some(TIMER_LINUX);
            }
            if input.is_none() {
                input = Some(INPUT_ANDROID);
            }
            if sound.is_none() {
                sound = Some(SOUND_OPENSLES);
            }
        }
    }

    let crashhandler = match opts.crashhandler_override {
        Some(v) => Some(v),
        None => {
            if opts.windows {
                // C: #ifdef _WIN32 / #ifdef DBGHELP — без DBGHELP макроса нет
                if opts.dbghhelp {
                    Some(CRASHHANDLER_DBGHELP)
                } else {
                    None
                }
            } else if opts.crashhandler_defined {
                Some(CRASHHANDLER_UCONTEXT)
            } else {
                Some(CRASHHANDLER_NULL)
            }
        }
    };

    // C: "no timer - no xash" fallback, затем NULL-fallback-и video/sound/input
    let timer = match timer {
        Some(v) => v,
        None => {
            if opts.windows {
                TIMER_WIN32
            } else {
                TIMER_LINUX
            }
        }
    };

    BackendSelection {
        video: match video {
            Some(v) => v,
            None => VIDEO_NULL,
        },
        timer,
        input: match input {
            Some(v) => v,
            None => INPUT_NULL,
        },
        sound: match sound {
            Some(v) => v,
            None => SOUND_NULL,
        },
        crashhandler,
    }
}

// ---- marker-флаги и дефолтные значения (хост-разрешённые) ----

/// C: `XASH_INTERNAL_GAMELIBS` — определён (пустой макрос), если
/// `__ANDROID__ || TARGET_OS_IPHONE || __SAILFISH__ || __EMSCRIPTEN__`.
/// На Linux-дефолте — `false`. Sailfish/Emscripten через `cfg!` не
/// детектятся, полную логику даёт [`select_defaults`].
pub const XASH_INTERNAL_GAMELIBS: bool =
    cfg!(any(target_os = "android", target_os = "ios", target_arch = "wasm32"));

/// C: `XASH_GLES` — определён, если `XASH_NANOGL || XASH_WES || XASH_REGAL`.
/// На дефолте — `false`.
pub const XASH_GLES: bool = false;

/// C: `XASH_GL_STATIC` — определён вместе с `XASH_GLES`
/// (`XASH_NANOGL || XASH_WES || XASH_REGAL`). На дефолте — `false`.
pub const XASH_GL_STATIC: bool = false;

/// C: `DEFAULT_TOUCH_ENABLE` — `"1"` на Android/iPhone/Sailfish, иначе `"0"`.
pub const DEFAULT_TOUCH_ENABLE: &str = if cfg!(any(target_os = "android", target_os = "ios")) {
    "1"
} else {
    "0"
};

/// C: `DEFAULT_M_IGNORE` — `"1"` на Android/iPhone/Sailfish, иначе `"0"`.
pub const DEFAULT_M_IGNORE: &str = if cfg!(any(target_os = "android", target_os = "ios")) {
    "1"
} else {
    "0"
};

/// C: `DEFAULT_PRIMARY_MASTER`
pub const DEFAULT_PRIMARY_MASTER: &str = "ms.xash.su:27010";

/// C: `DEFAULT_SECONDARY_MASTER`
pub const DEFAULT_SECONDARY_MASTER: &str = "ms2.xash.su:27010";

/// C: `DEFAULT_SV_FORCESIMULATING` — `"1"` при `XASH_DEDICATED`
/// (AMXModX timers), иначе `"0"`. Хост-константа — не-dedicated значение.
pub const DEFAULT_SV_FORCESIMULATING: &str = "0";

/// C: `DEFAULT_DEV` — `#ifndef DEFAULT_DEV` → `0`.
pub const DEFAULT_DEV: i32 = 0;

/// C: `DEFAULT_FULLSCREEN` — `#ifndef DEFAULT_FULLSCREEN` → `1`.
pub const DEFAULT_FULLSCREEN: i32 = 1;

/// C: `DEFAULT_CON_MAXFRAC` — `"0.5"` при `TARGET_OS_IPHONE`, иначе `"1"`.
pub const DEFAULT_CON_MAXFRAC: &str = if cfg!(target_os = "ios") {
    "0.5"
} else {
    "1"
};

// ---- резолвер дефолтных значений (C-каскад один-в-один) ----

/// Флаги платформы/сборки для [`select_defaults`]; каждое поле — C-макрос.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DefaultOptions {
    /// C: `__ANDROID__`
    pub android: bool,
    /// C: `TARGET_OS_IPHONE`
    pub target_os_iphone: bool,
    /// C: `__SAILFISH__`
    pub sailfish: bool,
    /// C: `__EMSCRIPTEN__`
    pub emscripten: bool,
    /// C: `XASH_DEDICATED`
    pub dedicated: bool,
    /// C: `XASH_NANOGL`
    pub xash_nanogl: bool,
    /// C: `XASH_WES`
    pub xash_wes: bool,
    /// C: `XASH_REGAL`
    pub xash_regal: bool,
}

/// Результат [`select_defaults`]: `DEFAULT_TOUCH_ENABLE`, `DEFAULT_M_IGNORE`,
/// `DEFAULT_SV_FORCESIMULATING`, `DEFAULT_CON_MAXFRAC` и marker-флаги
/// `XASH_INTERNAL_GAMELIBS`/`XASH_GLES`/`XASH_GL_STATIC` после C-условий.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DefaultValues {
    /// C: `DEFAULT_TOUCH_ENABLE`
    pub touch_enable: &'static str,
    /// C: `DEFAULT_M_IGNORE`
    pub m_ignore: &'static str,
    /// C: `DEFAULT_SV_FORCESIMULATING`
    pub sv_forcesimulating: &'static str,
    /// C: `DEFAULT_CON_MAXFRAC`
    pub con_maxfrac: &'static str,
    /// C: `XASH_INTERNAL_GAMELIBS` (defined)?
    pub internal_gamelibs: bool,
    /// C: `XASH_GLES` (defined)?
    pub gles: bool,
    /// C: `XASH_GL_STATIC` (defined)?
    pub gl_static: bool,
}

/// Повторяет нижнюю половину `defaults.h` точно по C-условиям:
///
/// - touch/`m_ignore`: `"1"` ⇔ `__ANDROID__ || TARGET_OS_IPHONE || __SAILFISH__`;
/// - `XASH_INTERNAL_GAMELIBS`: то же или `__EMSCRIPTEN__`;
/// - `XASH_GLES` и `XASH_GL_STATIC`: `XASH_NANOGL || XASH_WES || XASH_REGAL`;
/// - `DEFAULT_SV_FORCESIMULATING`: `"1"` ⇔ `XASH_DEDICATED`;
/// - `DEFAULT_CON_MAXFRAC`: `"0.5"` ⇔ `TARGET_OS_IPHONE`, иначе `"1"`.
pub const fn select_defaults(opts: DefaultOptions) -> DefaultValues {
    let mobile = opts.android || opts.target_os_iphone || opts.sailfish;
    let gles_source = opts.xash_nanogl || opts.xash_wes || opts.xash_regal;
    DefaultValues {
        touch_enable: if mobile { "1" } else { "0" },
        m_ignore: if mobile { "1" } else { "0" },
        sv_forcesimulating: if opts.dedicated { "1" } else { "0" },
        con_maxfrac: if opts.target_os_iphone { "0.5" } else { "1" },
        internal_gamelibs: mobile || opts.emscripten,
        gles: gles_source,
        gl_static: gles_source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> BackendOptions {
        BackendOptions::default()
    }

    #[test]
    fn backend_values_from_backends_h() {
        assert_eq!(VIDEO_NULL, 0);
        assert_eq!(VIDEO_SDL, 1);
        assert_eq!(VIDEO_ANDROID, 2);
        assert_eq!(SOUND_NULL, 0);
        assert_eq!(SOUND_SDL, 1);
        assert_eq!(SOUND_OPENSLES, 2);
        assert_eq!(CRASHHANDLER_NULL, 0);
        assert_eq!(CRASHHANDLER_UCONTEXT, 1);
        assert_eq!(CRASHHANDLER_DBGHELP, 2);
        assert_eq!(CRASHHANDLER_WIN32, 3);
        assert_eq!(INPUT_NULL, 0);
        assert_eq!(INPUT_SDL, 1);
        assert_eq!(INPUT_ANDROID, 2);
        assert_eq!(TIMER_NULL, 0);
        assert_eq!(TIMER_SDL, 1);
        assert_eq!(TIMER_LINUX, 2);
        assert_eq!(TIMER_WIN32, 3);
    }

    #[test]
    fn host_resolved_defaults_linux_shape() {
        // Хост — Linux без SDL/dedicated: NULL-видео/звук/ввод, TIMER_LINUX.
        assert_eq!(XASH_VIDEO, VIDEO_NULL);
        assert_eq!(XASH_SOUND, SOUND_NULL);
        assert_eq!(XASH_INPUT, INPUT_NULL);
        assert_eq!(XASH_TIMER, TIMER_LINUX);
        assert_eq!(XASH_CRASHHANDLER, CRASHHANDLER_NULL);
        assert!(!XASH_INTERNAL_GAMELIBS);
        assert!(!XASH_GLES);
        assert!(!XASH_GL_STATIC);
        assert_eq!(DEFAULT_TOUCH_ENABLE, "0");
        assert_eq!(DEFAULT_M_IGNORE, "0");
        assert_eq!(DEFAULT_SV_FORCESIMULATING, "0");
        assert_eq!(DEFAULT_CON_MAXFRAC, "1");
        assert_eq!(DEFAULT_DEV, 0);
        assert_eq!(DEFAULT_FULLSCREEN, 1);
    }

    #[test]
    fn master_servers_and_unconditional_defaults() {
        assert_eq!(DEFAULT_PRIMARY_MASTER, "ms.xash.su:27010");
        assert_eq!(DEFAULT_SECONDARY_MASTER, "ms2.xash.su:27010");
        assert_eq!(DEFAULT_DEV, 0);
        assert_eq!(DEFAULT_FULLSCREEN, 1);
    }

    #[test]
    fn resolver_sdl_branch() {
        let o = BackendOptions { sdl: true, ..opts() };
        let s = select_backends(o);
        assert_eq!(s.video, VIDEO_SDL);
        assert_eq!(s.timer, TIMER_SDL);
        assert_eq!(s.input, INPUT_SDL);
        assert_eq!(s.sound, SOUND_SDL);
        // SDL не влияет на crashhandler: не-Windows без CRASHHANDLER → NULL
        assert_eq!(s.crashhandler, Some(CRASHHANDLER_NULL));
    }

    #[test]
    fn resolver_android_branch_and_sdl_priority() {
        let s = select_backends(BackendOptions {
            android: true,
            ..opts()
        });
        assert_eq!(s.video, VIDEO_ANDROID);
        assert_eq!(s.timer, TIMER_LINUX);
        assert_eq!(s.input, INPUT_ANDROID);
        assert_eq!(s.sound, SOUND_OPENSLES);
        // C: android-ветка — только при !XASH_SDL; SDL выигрывает
        let s = select_backends(BackendOptions {
            android: true,
            sdl: true,
            ..opts()
        });
        assert_eq!(s.video, VIDEO_SDL);
        assert_eq!(s.sound, SOUND_SDL);
    }

    #[test]
    fn resolver_dedicated_skips_sdl_and_android() {
        let s = select_backends(BackendOptions {
            dedicated: true,
            sdl: true,
            android: true,
            ..opts()
        });
        assert_eq!(s.video, VIDEO_NULL);
        assert_eq!(s.input, INPUT_NULL);
        assert_eq!(s.sound, SOUND_NULL);
        assert_eq!(s.timer, TIMER_LINUX);
    }

    #[test]
    fn resolver_fallbacks_timer_platform() {
        let unix = select_backends(opts());
        assert_eq!(unix.timer, TIMER_LINUX);
        let win = select_backends(BackendOptions {
            windows: true,
            ..opts()
        });
        assert_eq!(win.timer, TIMER_WIN32);
        assert_eq!(win.video, VIDEO_NULL);
    }

    #[test]
    fn resolver_crashhandler_branches() {
        // _WIN32 + DBGHELP → DBGHELP
        let s = select_backends(BackendOptions {
            windows: true,
            dbghhelp: true,
            ..opts()
        });
        assert_eq!(s.crashhandler, Some(CRASHHANDLER_DBGHELP));
        // _WIN32 без DBGHELP → в C макрос не определён (quirk)
        let s = select_backends(BackendOptions {
            windows: true,
            ..opts()
        });
        assert_eq!(s.crashhandler, None);
        // _WIN32 без DBGHELP, но с CRASHHANDLER → всё равно None (#elif не достигается)
        let s = select_backends(BackendOptions {
            windows: true,
            crashhandler_defined: true,
            ..opts()
        });
        assert_eq!(s.crashhandler, None);
        // non-Windows + CRASHHANDLER → UCONTEXT
        let s = select_backends(BackendOptions {
            crashhandler_defined: true,
            ..opts()
        });
        assert_eq!(s.crashhandler, Some(CRASHHANDLER_UCONTEXT));
        // non-Windows без CRASHHANDLER → NULL
        assert_eq!(select_backends(opts()).crashhandler, Some(CRASHHANDLER_NULL));
    }

    #[test]
    fn resolver_overrides_win_over_everything() {
        let s = select_backends(BackendOptions {
            sdl: true,
            windows: true,
            dbghhelp: true,
            video_override: Some(VIDEO_ANDROID),
            timer_override: Some(TIMER_NULL),
            input_override: Some(INPUT_NULL),
            sound_override: Some(SOUND_OPENSLES),
            crashhandler_override: Some(CRASHHANDLER_WIN32),
            ..opts()
        });
        assert_eq!(s.video, VIDEO_ANDROID);
        assert_eq!(s.timer, TIMER_NULL);
        assert_eq!(s.input, INPUT_NULL);
        assert_eq!(s.sound, SOUND_OPENSLES);
        assert_eq!(s.crashhandler, Some(CRASHHANDLER_WIN32));
    }

    #[test]
    fn defaults_resolver_desktop() {
        let d = select_defaults(DefaultOptions::default());
        assert_eq!(d.touch_enable, "0");
        assert_eq!(d.m_ignore, "0");
        assert_eq!(d.sv_forcesimulating, "0");
        assert_eq!(d.con_maxfrac, "1");
        assert!(!d.internal_gamelibs);
        assert!(!d.gles);
        assert!(!d.gl_static);
    }

    #[test]
    fn defaults_resolver_mobile_iphone_emscripten() {
        let d = select_defaults(DefaultOptions {
            android: true,
            ..Default::default()
        });
        assert_eq!(d.touch_enable, "1");
        assert_eq!(d.m_ignore, "1");
        assert!(d.internal_gamelibs);
        assert_eq!(d.con_maxfrac, "1");

        let d = select_defaults(DefaultOptions {
            target_os_iphone: true,
            ..Default::default()
        });
        assert_eq!(d.touch_enable, "1");
        assert_eq!(d.con_maxfrac, "0.5");
        assert!(d.internal_gamelibs);

        let d = select_defaults(DefaultOptions {
            sailfish: true,
            ..Default::default()
        });
        assert_eq!(d.touch_enable, "1");
        assert!(d.internal_gamelibs);

        // Emscripten: только internal_gamelibs, touch не включает
        let d = select_defaults(DefaultOptions {
            emscripten: true,
            ..Default::default()
        });
        assert_eq!(d.touch_enable, "0");
        assert!(d.internal_gamelibs);
    }

    #[test]
    fn defaults_resolver_dedicated_and_gl() {
        let d = select_defaults(DefaultOptions {
            dedicated: true,
            ..Default::default()
        });
        assert_eq!(d.sv_forcesimulating, "1");

        for o in [
            DefaultOptions { xash_nanogl: true, ..Default::default() },
            DefaultOptions { xash_wes: true, ..Default::default() },
            DefaultOptions { xash_regal: true, ..Default::default() },
        ] {
            let d = select_defaults(o);
            assert!(d.gles);
            assert!(d.gl_static);
        }
    }
}
