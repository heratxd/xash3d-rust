//! Порт `xash3d/pm_shared/pm_shared.h` (32 строки), standalone crate.
//!
//! В заголовке только объявления функций и константы режимов
//! наблюдения (spectator movement modes, хранятся в `pev->iuser1`).
//! Тел функций в заголовке нет: в каноническом HLSDK они живут в
//! `pm_shared/pm_shared.c` (в дереве `xash3d/pm_shared/` есть только
//! заголовки, `.c` тел нет — `PM_Init`/`PM_Move`/`PM_FindTextureType`
//! движок получает от игрового DLL через `pfnPM_*`). Минимальная
//! реальная логика `PM_Init`/`PM_FindTextureType` из этого `.c`
//! портирована ниже над типами этого батча; `PM_Move` требует полный
//! playermove/physent мир и оставлен нейтральным no-op (NEEDS).
//!
//! `struct playermove_s` в этом заголовке только forward-declared;
//! полное определение живёт в `pm_defs.h` (портировано в W0-B020
//! как `playermove_t`). До интеграции здесь непрозрачный плейсхолдер
//! того же имени, поэтому глобальное состояние C
//! (`pmove`, `rgv3tStuckTable`, таблицы текстур) — модульное здесь.
//!
//! `char` — `i8` (x86/Linux, как в W0-B020), `int` — `i32`.

#![allow(non_camel_case_types)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

/// C: `struct playermove_s` (forward declaration в `pm_shared.h`).
///
/// Полное определение — `pm_defs.h` / W0-B020 `playermove_t`;
/// интегратор заменит этот плейсхолдер реальным типом.
#[repr(C)]
#[derive(Debug)]
pub struct playermove_s {
    _opaque: [u8; 0],
}

// ---- Spectator movement modes (stored in pev->iuser1) ----

/// C: `OBS_NONE`
pub const OBS_NONE: i32 = 0;
/// C: `OBS_CHASE_LOCKED`
pub const OBS_CHASE_LOCKED: i32 = 1;
/// C: `OBS_CHASE_FREE`
pub const OBS_CHASE_FREE: i32 = 2;
/// C: `OBS_ROAMING`
pub const OBS_ROAMING: i32 = 3;
/// C: `OBS_IN_EYE`
pub const OBS_IN_EYE: i32 = 4;
/// C: `OBS_MAP_FREE`
pub const OBS_MAP_FREE: i32 = 5;
/// C: `OBS_MAP_CHASE`
pub const OBS_MAP_CHASE: i32 = 6;

// ---- Texture types (pm_materials.h, используются PM_FindTextureType) ----

/// C: `CBTEXTURENAMEMAX` — only load first n chars of name.
pub const CBTEXTURENAMEMAX: i32 = 13;
/// C: `CTEXTURESMAX` (pm_shared.c) — max number of textures loaded.
pub const CTEXTURESMAX: usize = 512;

/// C: `CHAR_TEX_CONCRETE`
pub const CHAR_TEX_CONCRETE: i8 = b'C' as i8;
/// C: `CHAR_TEX_METAL`
pub const CHAR_TEX_METAL: i8 = b'M' as i8;
/// C: `CHAR_TEX_DIRT`
pub const CHAR_TEX_DIRT: i8 = b'D' as i8;
/// C: `CHAR_TEX_VENT`
pub const CHAR_TEX_VENT: i8 = b'V' as i8;
/// C: `CHAR_TEX_GRATE`
pub const CHAR_TEX_GRATE: i8 = b'G' as i8;
/// C: `CHAR_TEX_TILE`
pub const CHAR_TEX_TILE: i8 = b'T' as i8;
/// C: `CHAR_TEX_SLOSH`
pub const CHAR_TEX_SLOSH: i8 = b'S' as i8;
/// C: `CHAR_TEX_WOOD`
pub const CHAR_TEX_WOOD: i8 = b'W' as i8;
/// C: `CHAR_TEX_COMPUTER`
pub const CHAR_TEX_COMPUTER: i8 = b'P' as i8;
/// C: `CHAR_TEX_GLASS`
pub const CHAR_TEX_GLASS: i8 = b'Y' as i8;
/// C: `CHAR_TEX_FLESH`
pub const CHAR_TEX_FLESH: i8 = b'F' as i8;

// ---- Module state (C globals из pm_shared.c) ----

/// C: `static int pm_shared_initialized`.
static PM_SHARED_INITIALIZED: AtomicBool = AtomicBool::new(false);

/// C: `static vec3_t rgv3tStuckTable[54]`.
static STUCK_TABLE: OnceLock<Vec<[f32; 3]>> = OnceLock::new();

/// C: `grgszTextureName`/`grgchTextureType`/`gcTextures` — отсортированная
/// таблица (имя усечено до `CBTEXTURENAMEMAX-1` символов, тип-`char`).
static TEXTURE_TABLE: Mutex<Vec<(String, i8)>> = Mutex::new(Vec::new());

fn lock_texture_table() -> std::sync::MutexGuard<'static, Vec<(String, i8)>> {
    TEXTURE_TABLE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// C: `pm_shared_initialized` (доступ для интегратора/тестов).
pub fn pm_shared_initialized() -> bool {
    PM_SHARED_INITIALIZED.load(Ordering::SeqCst)
}

/// C: `rgv3tStuckTable`, заполненная `PM_CreateStuckTable` в `PM_Init`.
/// До `pm_init` — пустой срез (в C таблица до init нулевая).
pub fn pm_stuck_table() -> &'static [[f32; 3]] {
    match STUCK_TABLE.get() {
        Some(table) => table,
        None => &[],
    }
}

// ---- PM_CreateStuckTable (pm_shared.c) ----

fn create_stuck_table() -> Vec<[f32; 3]> {
    // memset(rgv3tStuckTable, 0, 54 * sizeof(vec3_t)) — последний слот
    // остаётся нулевым: C заполняет 53 из 54.
    let mut table = vec![[0.0f32; 3]; 54];
    let mut idx = 0usize;
    let push = |p: [f32; 3], idx: &mut usize, table: &mut Vec<[f32; 3]>| {
        table[*idx] = p;
        *idx += 1;
    };

    // Little moves: Z, затем Y, затем X (-0.125..=0.125, шаг 0.125).
    let mut v = -0.125f32;
    while v <= 0.125 {
        push([0.0, 0.0, v], &mut idx, &mut table);
        v += 0.125;
    }
    let mut v = -0.125f32;
    while v <= 0.125 {
        push([0.0, v, 0.0], &mut idx, &mut table);
        v += 0.125;
    }
    let mut v = -0.125f32;
    while v <= 0.125 {
        push([v, 0.0, 0.0], &mut idx, &mut table);
        v += 0.125;
    }

    // Multi-axis nudges (±0.125 по каждой оси).
    let mut x = -0.125f32;
    while x <= 0.125 {
        let mut y = -0.125f32;
        while y <= 0.125 {
            let mut z = -0.125f32;
            while z <= 0.125 {
                push([x, y, z], &mut idx, &mut table);
                z += 0.250;
            }
            y += 0.250;
        }
        x += 0.250;
    }

    // Big moves: Z/Y/X на zi = {0, 1, 6} и -2..=2 с шагом 2.
    for z in [0.0f32, 1.0, 6.0] {
        push([0.0, 0.0, z], &mut idx, &mut table);
    }
    let mut y = -2.0f32;
    while y <= 2.0 {
        push([0.0, y, 0.0], &mut idx, &mut table);
        y += 2.0;
    }
    let mut x = -2.0f32;
    while x <= 2.0 {
        push([x, 0.0, 0.0], &mut idx, &mut table);
        x += 2.0;
    }
    for z in [0.0f32, 1.0, 6.0] {
        let mut x = -2.0f32;
        while x <= 2.0 {
            let mut y = -2.0f32;
            while y <= 2.0 {
                push([x, y, z], &mut idx, &mut table);
                y += 2.0;
            }
            x += 2.0;
        }
    }

    debug_assert_eq!(idx, 53);
    table
}

// ---- PM_SortTextures / PM_InitTextureTypes (pm_shared.c) ----

/// C `strnicmp(a, b, n)`: сравнение до `n` байт без учёта регистра,
/// останавливается на конце строки. Возвращает знак (<0, 0, >0).
fn strnicmp(a: &str, b: &str, n: usize) -> i32 {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    for i in 0..n {
        let ca = a.get(i).copied();
        let cb = b.get(i).copied();
        match (ca, cb) {
            (None, None) => return 0,
            (None, Some(_)) => return -1,
            (Some(_), None) => return 1,
            (Some(x), Some(y)) => {
                let (x, y) = (x.to_ascii_lowercase(), y.to_ascii_lowercase());
                if x != y {
                    return if x < y { -1 } else { 1 };
                }
            }
        }
    }
    0
}

/// Парсинг `sound/materials.txt` как в `PM_InitTextureTypes`:
/// пропуск пустых строк и комментариев (первый символ `/` или не
/// буква), тип — `toupper` первого символа, имя — следующий токен,
/// усечённое до `CBTEXTURENAMEMAX-1` символов; максимум
/// `CTEXTURESMAX` записей; затем сортировка `PM_SortTextures`.
fn parse_materials_txt(contents: &str) -> Vec<(String, i8)> {
    let mut table: Vec<(String, i8)> = Vec::new();
    for line in contents.lines() {
        if table.len() >= CTEXTURESMAX {
            break;
        }
        let bytes = line.as_bytes();
        let mut i = 0usize;
        // skip whitespace
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            continue;
        }
        // skip comment lines: '/' or non-alpha first char
        if bytes[i] == b'/' || !bytes[i].is_ascii_alphabetic() {
            continue;
        }
        let texture_type = bytes[i].to_ascii_uppercase() as i8;
        i += 1;
        // skip whitespace
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            continue;
        }
        // name token until whitespace, capped at CBTEXTURENAMEMAX-1
        let start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let end = (start + CBTEXTURENAMEMAX as usize - 1).min(i);
        let name = String::from_utf8_lossy(&bytes[start..end]).into_owned();
        table.push((name, texture_type));
    }
    // PM_SortTextures: сортировка stricmp по возрастанию.
    table.sort_by(|a, b| strnicmp(&a.0, &b.0, usize::MAX).cmp(&0));
    table
}

// ---- Function declarations from pm_shared.h (bodies live in .c) ----

/// C: `void PM_Init( struct playermove_s *ppmove );`
///
/// Порт тела из HLSDK `pm_shared.c` над плейсхолдером этого батча:
/// `PM_CreateStuckTable()` + сброс таблицы текстур (`PM_InitTextureTypes`
/// без файла: в C при `!pMemFile` таблица пуста, `bTextureTypeInit`
/// не ставится) + флаг инициализации. C `assert(!pm_shared_initialized)`
/// заменён идемпотентным ранним выходом (без паники). Привязка
/// глобального `pmove = ppmove` требует реального `playermove_t`
/// (W0-B020) — NEEDS интегратору; файл `sound/materials.txt`
/// интегратор подаёт через [`pm_init_texture_types_from_str`].
pub fn pm_init(_ppmove: &mut playermove_s) {
    if PM_SHARED_INITIALIZED.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = STUCK_TABLE.set(create_stuck_table());
    lock_texture_table().clear();
}

/// C: `void PM_Move( struct playermove_s *ppmove, int server );`
///
/// NEEDS: каноническое тело — `pmove = ppmove; PM_PlayerMove(server)`
/// плюс флаги `FL_ONGROUND`/трение, т.е. полный playermove/physent
/// мир (`PM_PlayerTrace`, `PM_PointContents`, duck/water/ladder/
/// spectator, step-sounds). Типы соседних W0-B020 (`playermove_t`),
/// W1-B040 (`PlayerMove` cl_pmove) и W1-B049 (sv_pmove) с
/// непрозрачным плейсхолдером этого батча чисто не стыкуются,
/// поэтому тело нейтрально (no-op), без паники.
pub fn pm_move(_ppmove: &mut playermove_s, _server: i32) {}

/// C: `char PM_FindTextureType( char *name );`
///
/// Порт HLSDK: бинарный поиск (`strnicmp` на `CBTEXTURENAMEMAX-1`
/// символов) по отсортированной таблице из `PM_InitTextureTypes`;
/// не найдено (или таблица пуста/не загружена) — `CHAR_TEX_CONCRETE`.
/// C `assert(pm_shared_initialized)` не паникует: до init таблица
/// пуста и результат тот же, что при пустом `materials.txt`.
pub fn pm_find_texture_type(name: &str) -> i8 {
    let table = lock_texture_table();
    find_texture_type_in(name, &table)
}

fn find_texture_type_in(name: &str, table: &[(String, i8)]) -> i8 {
    let mut left: i64 = 0;
    let mut right: i64 = table.len() as i64 - 1;
    while left <= right {
        let pivot = ((left + right) / 2) as usize;
        let val = strnicmp(name, &table[pivot].0, CBTEXTURENAMEMAX as usize - 1);
        if val == 0 {
            return table[pivot].1;
        } else if val > 0 {
            left = pivot as i64 + 1;
        } else {
            right = pivot as i64 - 1;
        }
    }
    CHAR_TEX_CONCRETE
}

/// Загрузка таблицы текстур из текста `sound/materials.txt` —
/// порт `PM_InitTextureTypes` без файловых колбэков движка
/// (их интегратор возьмёт из реального `playermove_t`, W0-B020):
/// парсинг + сортировка, возвращает число загруженных записей.
pub fn pm_init_texture_types_from_str(contents: &str) -> usize {
    let table = parse_materials_txt(contents);
    let count = table.len();
    *lock_texture_table() = table;
    count
}

// ---- tests ----

#[cfg(test)]
mod tests {
    use super::*;

    fn any_playermove() -> playermove_s {
        playermove_s { _opaque: [] }
    }

    #[test]
    fn obs_constants_exact() {
        assert_eq!(OBS_NONE, 0);
        assert_eq!(OBS_CHASE_LOCKED, 1);
        assert_eq!(OBS_CHASE_FREE, 2);
        assert_eq!(OBS_ROAMING, 3);
        assert_eq!(OBS_IN_EYE, 4);
        assert_eq!(OBS_MAP_FREE, 5);
        assert_eq!(OBS_MAP_CHASE, 6);
    }

    #[test]
    fn obs_constants_distinct_and_sequential() {
        let all = [
            OBS_NONE,
            OBS_CHASE_LOCKED,
            OBS_CHASE_FREE,
            OBS_ROAMING,
            OBS_IN_EYE,
            OBS_MAP_FREE,
            OBS_MAP_CHASE,
        ];
        assert_eq!(all.len(), 7);
        for (i, &v) in all.iter().enumerate() {
            assert_eq!(v, i as i32, "index {i}");
            for &w in &all[i + 1..] {
                assert_ne!(v, w);
            }
        }
    }

    #[test]
    fn playermove_s_is_opaque_placeholder() {
        // Реальное определение (pm_defs.h) заменит плейсхолдер при интеграции.
        assert_eq!(std::mem::size_of::<playermove_s>(), 0);
    }

    // ---- PM_CreateStuckTable ----

    #[test]
    fn stuck_table_matches_c_generation() {
        let t = create_stuck_table();
        assert_eq!(t.len(), 54);
        // Little Z moves first.
        assert_eq!(t[0], [0.0, 0.0, -0.125]);
        assert_eq!(t[1], [0.0, 0.0, 0.0]);
        assert_eq!(t[2], [0.0, 0.0, 0.125]);
        // Little Y, then X.
        assert_eq!(t[3], [0.0, -0.125, 0.0]);
        assert_eq!(t[6], [-0.125, 0.0, 0.0]);
        // Multi-axis nudges start at 9.
        assert_eq!(t[9], [-0.125, -0.125, -0.125]);
        assert_eq!(t[10], [-0.125, -0.125, 0.125]);
        // Big Z moves at 17: zi = {0, 1, 6}.
        assert_eq!(t[17], [0.0, 0.0, 0.0]);
        assert_eq!(t[18], [0.0, 0.0, 1.0]);
        assert_eq!(t[19], [0.0, 0.0, 6.0]);
        // Big Y (20..23), big X (23..26).
        assert_eq!(t[20], [0.0, -2.0, 0.0]);
        assert_eq!(t[23], [-2.0, 0.0, 0.0]);
        // Remaining multi-axis: i=0,z=0 block at 26, corners reach ±2/6.
        assert_eq!(t[26], [-2.0, -2.0, 0.0]);
        assert_eq!(t[52], [2.0, 2.0, 6.0]);
        // 54-й слот memset'ом не заполняется генератором.
        assert_eq!(t[53], [0.0, 0.0, 0.0]);
    }

    // ---- parse_materials_txt / binary search ----

    #[test]
    fn parse_materials_txt_ports_c_rules() {
        let src = "\
C concrete\n\
 // comment line\n\
\n\
1notalpha skipped\n\
M metaldoor extra tokens ignored\n\
f flesh\n\
D\n\
G grate";
        let t = parse_materials_txt(src);
        // D без имени — пропуск (C: if (!buffer[i]) continue).
        assert_eq!(t.len(), 4);
        // Сортировка PM_SortTextures (stricmp): concrete<flesh<grate<metaldoor.
        let names: Vec<&str> = t.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["concrete", "flesh", "grate", "metaldoor"]);
        assert_eq!(t[0].1, b'C' as i8);
        assert_eq!(t[1].1, b'F' as i8);
    }

    #[test]
    fn find_texture_type_binary_search_and_default() {
        let t = parse_materials_txt("C concrete\nM metal\nF flesh\nW wood\n");
        assert_eq!(find_texture_type_in("concrete", &t), b'C' as i8);
        // case-insensitive (strnicmp)
        assert_eq!(find_texture_type_in("METAL", &t), b'M' as i8);
        assert_eq!(find_texture_type_in("FLESH", &t), b'F' as i8);
        // miss → CHAR_TEX_CONCRETE, как финальный return в C
        assert_eq!(find_texture_type_in("unknowntex", &t), CHAR_TEX_CONCRETE);
        assert_eq!(find_texture_type_in("", &t), CHAR_TEX_CONCRETE);
        // пустая таблица (materials.txt не загружен) → concrete
        assert_eq!(find_texture_type_in("metal", &[]), CHAR_TEX_CONCRETE);
    }

    #[test]
    fn find_texture_type_truncates_to_12_chars() {
        // CBTEXTURENAMEMAX-1 = 12: имя длиннее 12 обрезается при загрузке,
        // поиск сравнивает тоже 12 символов (strnicmp n=12).
        let t = parse_materials_txt("M verylongmetalname\n");
        assert_eq!(t[0].0, "verylongmeta");
        assert_eq!(find_texture_type_in("verylongmetalname", &t), b'M' as i8);
        assert_eq!(find_texture_type_in("VeryLongMetaXXX", &t), b'M' as i8);
    }

    #[test]
    fn strnicmp_c_semantics() {
        assert_eq!(strnicmp("abc", "ABC", 12), 0);
        assert_eq!(strnicmp("abc", "abcd", 12), -1);
        assert_eq!(strnicmp("abcd", "abc", 12), 1);
        assert_eq!(strnicmp("abcXYZ", "abc123", 3), 0);
        assert!(strnicmp("abd", "abc", 12) > 0);
        assert!(strnicmp("abb", "abc", 12) < 0);
    }

    // ---- pm_init / pm_move / pm_find_texture_type (публичные) ----

    #[test]
    fn pm_move_is_neutral_noop() {
        // NEEDS full playermove world; тело не должно паниковать.
        pm_move(&mut any_playermove(), 1);
        pm_move(&mut any_playermove(), 0);
    }

    #[test]
    fn pm_init_and_find_texture_type_global() {
        pm_init(&mut any_playermove());
        assert!(pm_shared_initialized());
        // stuck table заполнена PM_CreateStuckTable
        assert_eq!(pm_stuck_table().len(), 54);
        assert_eq!(pm_stuck_table()[0], [0.0, 0.0, -0.125]);
        // повторный init — no-op (C assert заменён), без паники
        pm_init(&mut any_playermove());

        // Глобальная таблица пуста после init без materials.txt → concrete.
        // (Этот тест — единственный, трогающий глобальную таблицу поиска.)
        let n = pm_init_texture_types_from_str("M metal\nF flesh\n");
        assert_eq!(n, 2);
        assert_eq!(pm_find_texture_type("metal"), b'M' as i8);
        assert_eq!(pm_find_texture_type("FLESH"), b'F' as i8);
        assert_eq!(pm_find_texture_type("nope"), CHAR_TEX_CONCRETE);
    }
}
