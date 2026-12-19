//! Порт `engine/common/build.c` (165 строк) — build-info движка Xash3D.
//!
//! Чистая логика `Q_buildnum` перенесена бит-в-бит (включая особенности
//! C-оригинала, см. [`q_buildnum_from_date`]). Compile-time макросы
//! сборочной системы (`__DATE__`, `XASH_BUILD_COMMIT`, `XASH_RELEASE`,
//! `XASH_GENERATE_BUILDNUM`) заменены const-плейсхолдерами — значения
//! задокументированы у каждой константы и в `SUMMARY.md`.

use std::sync::atomic::{AtomicI32, Ordering};

// --- Плейсхолдеры compile-time макросов ----------------------------------

/// `XASH_GENERATE_BUILDNUM` в C безусловно `#define`'ится в самом build.c
/// (строка 18), т.е. живая ветка — генерация из даты. `false` включает
/// историческую ветку `#else { return 1276; }`.
pub const GENERATE_BUILDNUM: bool = true;

/// Ветка `#else` в `Q_buildnum`: захардкоженный номер (Aug 28 2018).
pub const BUILDNUM_FALLBACK_NO_GENERATE: i32 = 1276;

/// `__DATE__` — формат `"Mmm dd yyyy"`, день < 10 дополняется пробелом.
/// Плейсхолдер = дата портирования; при реальной интеграции заменить
/// генерацией из build.rs (в std нет `__DATE__`).
pub const BUILD_DATE: &str = "Dec 12 2026";

/// `-DXASH_BUILD_COMMIT='"<hash>"'` в C. `None` = макрос не задан,
/// `Some(s)` = задан (строка без внешних кавычек build-system).
pub const XASH_BUILD_COMMIT: Option<&str> = None;

/// `XASH_RELEASE` в C: задан => коммит показывается как `"release"`.
pub const XASH_RELEASE: bool = false;

/// `Q_buildnum_compat()` — оригинальный номер Xash3D, не менять
/// (комментарий в C: только автор/после обновления; берётся из cvar `build`).
pub const BUILDNUM_COMPAT: i32 = 3366;

/// `XASH_VERSION` (common.h:171). В build.c нет — нужен только compose-хелперам.
pub const ENGINE_VERSION: &str = "0.19.3";
/// `BASED_VERSION` (common.h:173, `0.98f`). Нужен только `format_ver_compat`.
pub const BASED_VERSION: f32 = 0.98;
/// `PROTOCOL_VERSION` (protocol.h:19). Нужен только compose-хелперам.
pub const PROTOCOL_VERSION: i32 = 48;

// --- Данные C (build.c:22-23) --------------------------------------------

pub const MONTH_ABBR: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
/// Дни по месяцам невисокосного года, как в C.
pub const MONTH_DAYS: [i32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

// --- Q_atoi (crtlib.c, используется только на срезах даты) --------------

/// Верный `Q_atoi`: пропуск пробелов `' '`, знак `-`, hex `0x..`,
/// char-literal `'a'`, иначе десятичные цифры до первой не-цифры.
pub fn q_atoi(s: &str) -> i32 {
    q_atoi_bytes(s.as_bytes())
}

fn q_atoi_bytes(s: &[u8]) -> i32 {
    let mut i = 0;
    while i < s.len() && s[i] == b' ' {
        i += 1;
    }
    let mut sign: i32 = 1;
    if i < s.len() && s[i] == b'-' {
        sign = -1;
        i += 1;
    }
    // hex
    if i + 1 < s.len() && s[i] == b'0' && (s[i + 1] == b'x' || s[i + 1] == b'X') {
        i += 2;
        let mut val: i32 = 0;
        while i < s.len() {
            let c = s[i];
            i += 1;
            let d = match c {
                b'0'..=b'9' => (c - b'0') as i32,
                b'a'..=b'f' => (c - b'a' + 10) as i32,
                b'A'..=b'F' => (c - b'A' + 10) as i32,
                _ => return val.wrapping_mul(sign),
            };
            val = (val << 4).wrapping_add(d);
        }
        return val.wrapping_mul(sign);
    }
    // char literal: 'x'
    if i < s.len() && s[i] == b'\'' {
        let c = if i + 1 < s.len() { s[i + 1] as i32 } else { 0 };
        return sign.wrapping_mul(c);
    }
    let mut val: i32 = 0;
    while i < s.len() {
        let c = s[i];
        i += 1;
        if !(b'0'..=b'9').contains(&c) {
            return val.wrapping_mul(sign);
        }
        val = val.wrapping_mul(10).wrapping_add((c - b'0') as i32);
    }
    val.wrapping_mul(sign)
}

// --- Q_buildnum ------------------------------------------------------------

/// Чистый порт генератора buildnum из C:
/// дни перед месяцем + день-1 + `(y-1)*365.25f` минус `41728`
/// (1 Apr 2015 — дата первого релиза кросс-платформенного Xash3D;
/// в C закомментирован прежний сдвиг `38752` под 13 Feb 2007).
///
/// Сохранённые особенности C (не «чинить»):
/// - цикл идёт `m < 11`: Dec никогда не матчится внутри цикла, `m`
///   выходит как 11 — суммарно то же, что для остальных месяцев;
///   неизвестный месяц ведёт себя как Dec;
/// - високосность: только `y % 4 == 0 && m > 1` (без правил столетий,
///   1900/2000 считаются високосными, как в C);
/// - арифметика `(y-1) * 365.25f` — float32, trunc к нулю.
pub fn q_buildnum_from_date(date: &str) -> i32 {
    let bytes = date.as_bytes();
    let mut m: usize = 0;
    let mut d: i32 = 0;
    while m < 11 {
        let matched = bytes.len() >= 3
            && bytes[..3].eq_ignore_ascii_case(MONTH_ABBR[m].as_bytes());
        if matched {
            break;
        }
        d += MONTH_DAYS[m];
        m += 1;
    }
    d += q_atoi_bytes(bytes.get(4..).unwrap_or(&[])) - 1;
    let y = q_atoi_bytes(bytes.get(7..).unwrap_or(&[])) - 1900;
    let mut b = d + ((y - 1) as f32 * 365.25f32) as i32;
    if y % 4 == 0 && m > 1 {
        b += 1;
    }
    b -= 41728;
    b
}

static CACHED_BUILDNUM: AtomicI32 = AtomicI32::new(0);

/// `Q_buildnum`: значение кэшируется в static (пересчёт только пока `b == 0`).
pub fn q_buildnum() -> i32 {
    if !GENERATE_BUILDNUM {
        return BUILDNUM_FALLBACK_NO_GENERATE;
    }
    let cached = CACHED_BUILDNUM.load(Ordering::Relaxed);
    if cached != 0 {
        return cached;
    }
    let b = q_buildnum_from_date(BUILD_DATE);
    CACHED_BUILDNUM.store(b, Ordering::Relaxed);
    b
}

/// `Q_buildnum_compat` — всегда [`BUILDNUM_COMPAT`].
pub fn q_buildnum_compat() -> i32 {
    BUILDNUM_COMPAT
}

// --- Q_buildos / Q_buildarch (cfg, без #error) ----------------------------
#[allow(unreachable_code)]
const fn buildos_const() -> &'static str {
    #[cfg(all(windows, target_env = "msvc"))]
    {
        return "Win32";
    }
    #[cfg(all(windows, target_env = "gnu"))]
    {
        return "Win32-MinGW";
    }
    #[cfg(windows)] // прочие windows-окружения: в C был бы #error
    {
        return "Win32";
    }
    #[cfg(target_os = "android")]
    {
        return "Android";
    }
    #[cfg(target_os = "emscripten")]
    {
        return "emscripten";
    }
    #[cfg(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "tvos",
        target_os = "watchos",
        target_os = "visionos"
    ))]
    {
        return "Apple"; // C: __APPLE__ покрывает все Apple-таргеты
    }
    #[cfg(target_os = "linux")]
    {
        return "Linux";
    }
    #[cfg(target_os = "haiku")]
    {
        return "HaikuOS";
    }
    #[cfg(target_os = "freebsd")]
    {
        return "FreeBSD";
    }
    #[cfg(target_os = "netbsd")]
    {
        return "NetBSD";
    }
    #[cfg(target_os = "openbsd")]
    {
        return "OpenBSD";
    }
    // SailfishOS: отдельного target_os в Rust нет (NEEDS, см. SUMMARY.md).
    "unknown"
}

#[allow(unreachable_code)]
const fn buildarch_const() -> &'static str {
    #[cfg(target_arch = "x86_64")]
    {
        return "amd64";
    }
    #[cfg(target_arch = "x86")]
    {
        return "i386";
    }
    #[cfg(target_arch = "aarch64")]
    {
        return "aarch64";
    }
    #[cfg(target_arch = "arm")]
    {
        return "arm";
    }
    #[cfg(any(target_arch = "mips", target_arch = "mips64"))] // C: __mips__
    {
        return "mips";
    }
    #[cfg(all(target_os = "emscripten", target_arch = "wasm32"))]
    {
        return "javascript";
    }
    "unknown"
}

/// `Q_buildos`: имя ОС без пробелов, разрешено на этапе компиляции.
pub const BUILD_OS: &str = buildos_const();
/// `Q_buildarch`: имя архитектуры.
pub const BUILD_ARCH: &str = buildarch_const();

pub fn q_buildos() -> &'static str {
    BUILD_OS
}

pub fn q_buildarch() -> &'static str {
    BUILD_ARCH
}

// --- Q_buildcommit ---------------------------------------------------------

/// Логика `Q_buildcommit` параметрически (для тестов/интеграции):
/// заданный коммит > `release` > `notset`.
pub fn buildcommit_from<'a>(commit: Option<&'a str>, release: bool) -> &'a str {
    match commit {
        Some(s) => s,
        None if release => "release",
        None => "notset",
    }
}

pub fn q_buildcommit() -> &'static str {
    match XASH_BUILD_COMMIT {
        Some(s) => s,
        None if XASH_RELEASE => "release",
        None => "notset",
    }
}

// --- Compose-хелперы (форматы из коллеров, не из build.c) -----------------

/// `"%i-%s, %s-%s"` — sv_client.c / sys_con.c: `build %i-%s, %s-%s`.
pub fn format_build_tag(buildnum: i32, commit: &str, os: &str, arch: &str) -> String {
    format!("{buildnum}-{commit}, {os}-{arch}")
}

/// `"%i %s %s %s %s"` — host.c cvar `host_ver`.
pub fn format_host_ver(
    buildnum: i32,
    version: &str,
    os: &str,
    arch: &str,
    commit: &str,
) -> String {
    format!("{buildnum} {version} {os} {arch} {commit}")
}

/// `"%i/%g.%i"` — host.c cvar `ver`. `%g` в Rust: `Display` для f32
/// (для 0.98 даёт `"0.98"`, как %g; экспоненциальные случаи могут отличаться).
pub fn format_ver_compat(protocol_version: i32, based_version: f32, compat: i32) -> String {
    format!("{protocol_version}/{based_version}.{compat}")
}

/// `"Xash3D FWGS %i/%s build %i %s %s-%s"` (console.c) или вариант без FWGS:
/// `"v%i/%s build %i %s %s-%s"`.
pub fn format_version_line(
    protocol_version: i32,
    version: &str,
    buildnum: i32,
    commit: &str,
    os: &str,
    arch: &str,
    fwgs: bool,
) -> String {
    if fwgs {
        format!("Xash3D FWGS {protocol_version}/{version} build {buildnum} {commit} {os}-{arch}")
    } else {
        format!("v{protocol_version}/{version} build {buildnum} {commit} {os}-{arch}")
    }
}

/// Готовый `build %i-%s, %s-%s` из const-плейсхолдеров.
pub fn build_tag() -> String {
    format_build_tag(q_buildnum(), q_buildcommit(), BUILD_OS, BUILD_ARCH)
}

/// Готовый cvar `host_ver` из const-плейсхолдеров.
pub fn host_ver_string() -> String {
    format_host_ver(
        q_buildnum(),
        ENGINE_VERSION,
        BUILD_OS,
        BUILD_ARCH,
        q_buildcommit(),
    )
}

/// Готовый cvar `ver` из const-плейсхолдеров.
pub fn ver_compat_string() -> String {
    format_ver_compat(PROTOCOL_VERSION, BASED_VERSION, q_buildnum_compat())
}

/// Готовая строка версии из консоли (fwgs=true — верхний вариант console.c).
pub fn version_line_string(fwgs: bool) -> String {
    format_version_line(
        PROTOCOL_VERSION,
        ENGINE_VERSION,
        q_buildnum(),
        q_buildcommit(),
        BUILD_OS,
        BUILD_ARCH,
        fwgs,
    )
}
