use w2_b037::*;

// --- Q_buildnum: якоря и spot-проверки арифметики C ---

#[test]
fn anchor_first_release_is_zero() {
    // 1 Apr 2015 — сдвиг 41728 в C => 0.
    assert_eq!(q_buildnum_from_date("Apr  1 2015"), 0);
}

#[test]
fn generated_aug28_2018_differs_from_hardcoded_fallback() {
    // Генератор даёт 1245; захардкоженная ветка #else — 1276 (историческая).
    assert_eq!(q_buildnum_from_date("Aug 28 2018"), 1245);
    assert_eq!(BUILDNUM_FALLBACK_NO_GENERATE, 1276);
}

#[test]
fn feb13_2007_negative() {
    // Комментарий в C про сдвиг 38752 не активен; активен 41728.
    assert_eq!(q_buildnum_from_date("Feb 13 2007"), -2969);
}

#[test]
fn leap_year_rules() {
    assert_eq!(q_buildnum_from_date("Mar  1 2016"), 335); // високосный, после Feb
    assert_eq!(q_buildnum_from_date("Feb 29 2016"), 334); // m=1: +1 не добавляется
    assert_eq!(q_buildnum_from_date("Jan  1 2016"), 275);
    assert_eq!(q_buildnum_from_date("Dec 31 2016"), 640); // Dec: выход m=11
}

#[test]
fn month_case_insensitive_and_space_padded_day() {
    assert_eq!(q_buildnum_from_date("apr  1 2015"), 0);
    assert_eq!(q_buildnum_from_date("JAN  1 2016"), 275);
}

#[test]
fn unknown_month_behaves_like_december() {
    // Цикл m<11 не находит месяц => d как перед Dec, m=11.
    assert_eq!(q_buildnum_from_date("Xxx  1 2015"), 244);
    assert_eq!(
        q_buildnum_from_date("Xxx  1 2015"),
        q_buildnum_from_date("Dec  1 2015")
    );
}

#[test]
fn short_and_garbage_dates_do_not_panic() {
    // В C это был бы OOB-read; в Rust срезы пустые => atoi=0, паники нет.
    assert_eq!(q_buildnum_from_date(""), q_buildnum_from_date("..........."));
    let _ = q_buildnum_from_date("Jan");
    let _ = q_buildnum_from_date("Dec 12 2026 trailing junk");
}

#[test]
fn q_buildnum_uses_placeholder_date_and_caches() {
    assert_eq!(BUILD_DATE, "Dec 12 2026");
    assert_eq!(q_buildnum(), 4273);
    assert_eq!(q_buildnum(), q_buildnum_from_date(BUILD_DATE));
    // второй вызов — из кэша, значение то же
    assert_eq!(q_buildnum(), 4273);
    assert!(GENERATE_BUILDNUM);
}

// --- Q_atoi ---

#[test]
fn q_atoi_semantics() {
    assert_eq!(q_atoi(" 12"), 12);
    assert_eq!(q_atoi(" 1 2015"), 1); // срез дня в __DATE__
    assert_eq!(q_atoi("-12x"), -12);
    assert_eq!(q_atoi("0x1f"), 31);
    assert_eq!(q_atoi("'a'"), 97);
    assert_eq!(q_atoi(""), 0);
    assert_eq!(q_atoi("abc"), 0);
    assert_eq!(q_atoi("2015"), 2015);
}

// --- compat / commit ---

#[test]
fn compat_is_3366() {
    assert_eq!(q_buildnum_compat(), 3366);
    assert_eq!(BUILDNUM_COMPAT, 3366);
}

#[test]
fn commit_priority() {
    assert_eq!(buildcommit_from(Some("abc123"), false), "abc123");
    assert_eq!(buildcommit_from(Some("abc123"), true), "abc123");
    assert_eq!(buildcommit_from(None, true), "release");
    assert_eq!(buildcommit_from(None, false), "notset");
    assert_eq!(buildcommit_from(Some(""), false), "");
}

#[test]
fn commit_matches_placeholders() {
    assert_eq!(q_buildcommit(), buildcommit_from(XASH_BUILD_COMMIT, XASH_RELEASE));
    assert_eq!(q_buildcommit(), "notset"); // текущие плейсхолдеры
}

// --- OS / arch ---

#[test]
fn os_arch_no_spaces_and_match_consts() {
    assert!(!q_buildos().is_empty());
    assert!(!q_buildarch().is_empty());
    assert!(!q_buildos().contains(' '), "OS без пробелов по контракту C");
    assert!(!q_buildarch().contains(' '));
    assert_eq!(q_buildos(), BUILD_OS);
    assert_eq!(q_buildarch(), BUILD_ARCH);
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn linux_amd64_spot_check() {
    assert_eq!(q_buildos(), "Linux");
    assert_eq!(q_buildarch(), "amd64");
}

// --- Compose: форматы коллеров ---

#[test]
fn format_build_tag_spot() {
    assert_eq!(
        format_build_tag(4273, "notset", "Linux", "amd64"),
        "4273-notset, Linux-amd64"
    );
}

#[test]
fn format_host_ver_spot() {
    assert_eq!(
        format_host_ver(4273, "0.19.3", "Linux", "amd64", "notset"),
        "4273 0.19.3 Linux amd64 notset"
    );
}

#[test]
fn format_ver_compat_spot() {
    assert_eq!(format_ver_compat(48, 0.98, 3366), "48/0.98.3366");
    assert_eq!(ver_compat_string(), "48/0.98.3366");
}

#[test]
fn format_version_line_spot() {
    assert_eq!(
        format_version_line(48, "0.19.3", 4273, "notset", "Linux", "amd64", true),
        "Xash3D FWGS 48/0.19.3 build 4273 notset Linux-amd64"
    );
    assert_eq!(
        format_version_line(48, "0.19.3", 4273, "release", "Win32", "i386", false),
        "v48/0.19.3 build 4273 release Win32-i386"
    );
}

#[test]
fn composed_from_consts_consistent() {
    assert_eq!(
        host_ver_string(),
        format_host_ver(q_buildnum(), ENGINE_VERSION, BUILD_OS, BUILD_ARCH, q_buildcommit())
    );
    assert_eq!(
        build_tag(),
        format_build_tag(q_buildnum(), q_buildcommit(), BUILD_OS, BUILD_ARCH)
    );
    assert_eq!(
        version_line_string(true),
        format_version_line(
            PROTOCOL_VERSION,
            ENGINE_VERSION,
            q_buildnum(),
            q_buildcommit(),
            BUILD_OS,
            BUILD_ARCH,
            true
        )
    );
    // host_ver начинается с номера сборки
    assert!(host_ver_string().starts_with("4273 "));
    assert!(version_line_string(false).starts_with("v48/0.19.3 build 4273 "));
    assert_eq!(ENGINE_VERSION, "0.19.3");
    assert_eq!(PROTOCOL_VERSION, 48);
}
