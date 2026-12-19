//! Порт `xash3d/mainui/menus/LoadGame.cpp` (404 строки) — меню Load/Save.
//!
//! Реальная логика портирована: `CMenuSavesListModel::Update` (перечисление
//! `save/*.sav`, сортировка по времени файла через компаратор
//! `COM_CompareSaves`, строка «нового сейва» в save-режиме, ветка
//! повреждённого сейва, поля comment-буфера по смещениям CS_SIZE/CS_TIME,
//! кап `UI_MAXGAMES`, grayed-состояния кнопок), `CMenuSavePreview::Draw`,
//! `_Init`, `LoadGame`/`SaveGame`/`UpdateGame`/`DeleteGame`/`SetSaveMode`,
//! `UI_LoadGame_Precache` и обе точки входа меню.
//!
//! Движок/фреймворк — за локальным трейтом [`LoadGameBackend`]
//! (EngFuncs + `CL_IsActive` + `gMenu`-игровые данные). Дефолты трейта —
//! нейтральные (пусто/0/false/no-op), без паник. Конкретный файловый
//! бэкенд [`FsLoadGameBackend`] поверх `std::fs` реализует листинг
//! `save/*.sav`, сравнение времён файлов, парсинг комментария сейва
//! (порт `SV_GetComment`) и `FileExists`; движковые хуки (отрисовка
//! превью, `PIC_Load`/`PIC_Free`, команды клиенту, закрытие меню,
//! стоп фон. трека) остаются швом трейта — у файлового бэкенда они
//! только записываются в поля-журналы, а `cl_is_active`/`gamemode`/
//! `check_game_dll` — конфигурируемые поля состояния.
//! Виджеты фреймворка (`CMenuPicButton`, `CMenuTable`,
//! `CMenuYesNoMessageBox`, banner) — минимальные локальные типы,
//! помечены **dedup** (свои батчи). Команды `load`/`save`/`killsave`,
//! `PIC_Free`/`PIC_Load`, закрытие меню уходят только через трейт.
//!
//! Отклонения (безопасность Rust):
//! - статические массивы C++ очищаются на каждый `Update` (в оригинале
//!   при пустом списке `saveName[0]` может остаться stale-строкой
//!   прошлого обновления);
//! - выход за границы в `GetCellText`/индексах кнопок — пустая строка /
//!   no-op вместо UB;
//! - `strcpy` в ячейки заменён усечением до размера буфера
//!   (`MAX_CELLSTRING`/`CS_SIZE`), `snprintf(buf,128,…)` — усечением до 127;
//! - `qsort` (нестабильная) -> `sort_by` (стабильная).

#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, dead_code)]

// ============================ константы оригинала ============================

/// C: `#define ART_BANNER_LOAD "gfx/shell/head_load"`
pub const ART_BANNER_LOAD: &str = "gfx/shell/head_load";
/// C: `#define ART_BANNER_SAVE "gfx/shell/head_save"`
pub const ART_BANNER_SAVE: &str = "gfx/shell/head_save";

pub const LEVELSHOT_X: i32 = 72;
pub const LEVELSHOT_Y: i32 = 400;
pub const LEVELSHOT_W: i32 = 192;
pub const LEVELSHOT_H: i32 = 160;

pub const MAX_CELLSTRING: usize = 64;

/// C: `#define UI_MAXGAMES 1024` (BaseMenu.h, dedup)
pub const UI_MAXGAMES: usize = 1024;
/// C: `#define MAX_HINT_TEXT 512` (BaseMenu.h, dedup)
pub const MAX_HINT_TEXT: usize = 512;
/// C: `#define CS_SIZE 64` (Utils.h / common.h, dedup)
pub const CS_SIZE: usize = 64;
/// C: `#define CS_TIME 16` (Utils.h / common.h, dedup)
pub const CS_TIME: usize = 16;
/// Локальный буфер `char comment[256]` в `Update`.
pub const SAVE_COMMENT_SIZE: usize = 256;

/// Fallback-картинка превью (`"{GRAF001"` в `CMenuSavePreview::Draw`).
pub const FALLBACK_SAVESHOT: &str = "{GRAF001";

// gamemode (Primitive.h, dedup)
pub const GAME_NORMAL: i32 = 0;
pub const GAME_SINGLEPLAYER_ONLY: i32 = 1;
pub const GAME_MULTIPLAYER_ONLY: i32 = 2;

// alignment (Primitive.h ETextAlignment, dedup)
pub const QM_LEFT: u32 = 1 << 2;
pub const QM_RIGHT: u32 = 1 << 3;

// item flags (Primitive.h QMF_*, dedup)
pub const QMF_GRAYED: u32 = 1 << 1;
pub const QMF_INACTIVE: u32 = 1 << 2;

/// Режимы отрисовки (Primitive.h `ERenderMode`, dedup).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ERenderMode {
    QM_DRAWNORMAL = 0,
    QM_DRAWHOLES = 1,
    QM_DRAWTRANS = 2,
    QM_DRAWADDITIVE = 3,
}
pub const QM_DRAWNORMAL: ERenderMode = ERenderMode::QM_DRAWNORMAL;
pub const QM_DRAWADDITIVE: ERenderMode = ERenderMode::QM_DRAWADDITIVE;

/// Фонты (FontRenderer.h `EFontSizes`, ветка без CLIENT_DLL, dedup).
pub const QM_DEFAULTFONT: i32 = 0;
pub const QM_SMALLFONT: i32 = 1;
pub const QM_BIGFONT: i32 = 2;

// кнопки btns_main.bmp (BtnsBMPTable.h `EDefaultBtns`, dedup)
pub const PC_LOAD_GAME: i32 = 4;
pub const PC_SAVE_GAME: i32 = 12;
pub const PC_CANCEL: i32 = 14;
pub const PC_DELETE: i32 = 27;

// глобальные цвета BaseMenu.cpp (dedup; в оригинале — изменяемые глобалы)
pub const UI_COLOR_WHITE: u32 = 0xFFFFFFFF;
pub const UI_INPUT_FG_COLOR: u32 = 0xFF555555;

/// Регистрации `ADD_MENU` в конце файла.
pub const MENU_LOADGAME: &str = "menu_loadgame";
pub const MENU_SAVEGAME: &str = "menu_savegame";

/// `ADD_MENU(menu_loadgame, UI_LoadGame_Precache, UI_LoadGame_Menu)` и
/// `ADD_MENU(menu_savegame, NULL, UI_SaveGame_Menu)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuRegistration {
    pub name: &'static str,
    pub has_precache: bool,
}
pub const MENU_REGISTRATIONS: [MenuRegistration; 2] = [
    MenuRegistration { name: MENU_LOADGAME, has_precache: true },
    MenuRegistration { name: MENU_SAVEGAME, has_precache: false },
];

// ============================ минимальные типы (dedup) ============================

pub use xtypes::{Point, Size, Rect};

/// Минимальная `CMenuPicButton` (PicButton.h, dedup): только поля и
/// сеттеры, используемые этим меню.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PicButton {
    pub name: String,
    pub status: String,
    pub picture: i32,
    pub coord: (i32, i32),
    pub grayed: bool,
    pub visible: bool,
}
impl Default for PicButton {
    fn default() -> Self {
        Self {
            name: String::new(),
            status: String::new(),
            picture: 0,
            coord: (0, 0),
            grayed: false,
            visible: true,
        }
    }
}
impl PicButton {
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.name = name.to_owned();
        self.status = status.to_owned();
    }
    pub fn set_picture(&mut self, picture: i32) {
        self.picture = picture;
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.coord = (x, y);
    }
    pub fn set_grayed(&mut self, grayed: bool) {
        self.grayed = grayed;
    }
    pub fn set_visibility(&mut self, visible: bool) {
        self.visible = visible;
    }
}

/// Баннер фреймворка (dedup): только `SetPicture(path)`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Banner {
    pub picture: String,
}
impl Banner {
    pub fn set_picture(&mut self, path: &str) {
        self.picture = path.to_owned();
    }
}

/// Минимальная `CMenuYesNoMessageBox` (YesNoMessageBox.h, dedup).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct YesNoMessageBox {
    pub message: String,
    pub shown: bool,
    pub linked: bool,
}
impl YesNoMessageBox {
    pub fn set_message(&mut self, message: &str) {
        self.message = message.to_owned();
    }
    pub fn show(&mut self) {
        self.shown = true;
    }
    pub fn hide(&mut self) {
        self.shown = false;
    }
    /// Эквивалент `MakeOpenEvent()` колбэка кнопки remove.
    pub fn make_open_event(&mut self) {
        self.show();
    }
    /// `Link(this)` — привязка к меню-владельцу (onPositive ставит меню).
    pub fn link(&mut self) {
        self.linked = true;
    }
}

/// Колонка `CMenuTable` (Table.h, dedup).
#[derive(Debug, Clone, PartialEq)]
pub struct TableColumn {
    pub title: String,
    pub width: f32,
}

/// Минимальная `CMenuTable` (Table.h, dedup): колонки, текущий индекс,
/// модель/шрифт/прямоугольник. `szName` таблицы в C++ указывает на
/// `hintText` меню — в Rust алиас не воспроизведён, hint хранит меню.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Table {
    pub current_index: usize,
    pub columns: Vec<TableColumn>,
    pub char_size: i32,
    pub rect: Rect,
    pub has_model: bool,
}
impl Table {
    pub fn setup_column(&mut self, index: usize, title: &str, width: f32) {
        if self.columns.len() <= index {
            self.columns.resize(index + 1, TableColumn { title: String::new(), width: 0.0 });
        }
        self.columns[index] = TableColumn { title: title.to_owned(), width };
    }
    pub fn set_model(&mut self) {
        self.has_model = true;
    }
    pub fn set_char_size(&mut self, char_size: i32) {
        self.char_size = char_size;
    }
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.rect = Rect::new(x, y, w, h);
    }
    pub fn get_current_index(&self) -> usize {
        self.current_index
    }
    pub fn set_current_index(&mut self, index: usize) {
        self.current_index = index;
    }
}

// ============================ строковые хелперы ============================

/// Усечение как запись в C-буфер размера `size` (Q_strncpy / snprintf):
/// максимум `size-1` байт, на границе char. `size == 0` -> пустая строка.
pub fn trunc_to_c_buffer(src: &str, size: usize) -> String {
    if size == 0 {
        return String::new();
    }
    let max = size - 1;
    if src.len() <= max {
        return src.to_owned();
    }
    let mut end = max;
    while end > 0 && !src.is_char_boundary(end) {
        end -= 1;
    }
    src[..end].to_owned()
}

/// C-строка из байтового буфера со смещения `offset` (до первого NUL).
fn cstr_slice(bytes: &[u8], offset: usize) -> String {
    if offset >= bytes.len() {
        return String::new();
    }
    let slice = &bytes[offset..];
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).into_owned()
}

/// Порт `COM_FileBase` (Utils.cpp, dedup): имя файла без пути и без
/// расширения. Граничные случаи, где C читает за границей (пустая
/// строка, `.sav`), дают пустую строку вместо UB.
pub fn com_file_base(input: &str) -> String {
    let b = input.as_bytes();
    let len = b.len() as i32;
    if len == 0 {
        return String::new();
    }
    let byte_at = |idx: i32| -> u8 {
        if idx >= 0 && (idx as usize) < b.len() {
            b[idx as usize]
        } else {
            0
        }
    };

    // scan backward for '.'
    let mut end = len - 1;
    while end != 0 {
        let c = byte_at(end);
        if c == b'.' || c == b'/' || c == b'\\' {
            break;
        }
        end -= 1;
    }
    if byte_at(end) != b'.' {
        end = len - 1; // no '.', copy to end
    } else {
        end -= 1; // found '.', copy to left of '.'
    }

    // scan backward for '/'
    let mut start = len - 1;
    while start >= 0 {
        let c = byte_at(start);
        if c == b'/' || c == b'\\' {
            break;
        }
        start -= 1;
    }
    if byte_at(start) != b'/' && byte_at(start) != b'\\' {
        start = 0;
    } else {
        start += 1;
    }

    if end < start {
        return String::new();
    }
    let out_len = (end - start + 1) as usize;
    let s = start as usize;
    String::from_utf8_lossy(&b[s..s + out_len]).into_owned()
}

// ============================ comment-буфер сейва ============================

/// Буфер `char comment[256]` из `GetSaveComment` (движок, SV_GetComment):
/// `[0..CS_SIZE)` — имя игры, `[CS_SIZE..+CS_TIME)` — дата,
/// `[CS_SIZE+CS_TIME..+2*CS_TIME)` — время дня (вторая часть ячейки 0),
/// `[CS_SIZE+2*CS_TIME..)` — игровое время. При неудаче движок может
/// оставить здесь маркер вида `<CORRUPTED>` / `<OLD VERSION>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveComment(pub [u8; SAVE_COMMENT_SIZE]);

impl Default for SaveComment {
    fn default() -> Self {
        Self([0; SAVE_COMMENT_SIZE])
    }
}

impl SaveComment {
    pub fn new() -> Self {
        Self::default()
    }
    /// Маркер в начале буфера (как у повреждённого сейва при провале).
    pub fn from_marker(text: &str) -> Self {
        let mut buf = [0u8; SAVE_COMMENT_SIZE];
        let bytes = text.as_bytes();
        let n = bytes.len().min(SAVE_COMMENT_SIZE - 1);
        buf[..n].copy_from_slice(&bytes[..n]);
        Self(buf)
    }
    /// Сборка из четырёх полей по смещениям оригинала (для фейков/интегратора):
    /// имя, дата, время дня, игровое время.
    pub fn from_fields(name: &str, date: &str, time_of_day: &str, gametime: &str) -> Self {
        let mut buf = [0u8; SAVE_COMMENT_SIZE];
        let put = |buf: &mut [u8; SAVE_COMMENT_SIZE], offset: usize, limit: usize, s: &str| {
            let bytes = s.as_bytes();
            let n = bytes.len().min(limit);
            buf[offset..offset + n].copy_from_slice(&bytes[..n]);
        };
        put(&mut buf, 0, CS_SIZE - 1, name);
        put(&mut buf, CS_SIZE, CS_TIME - 1, date);
        put(&mut buf, CS_SIZE + CS_TIME, CS_TIME - 1, time_of_day);
        put(&mut buf, CS_SIZE + CS_TIME * 2, SAVE_COMMENT_SIZE - (CS_SIZE + CS_TIME * 2) - 1, gametime);
        Self(buf)
    }
    /// C-строка с поля по смещению.
    pub fn field(&self, offset: usize) -> String {
        cstr_slice(&self.0, offset)
    }
    /// `comment[0] != 0` — есть маркер/имя в начале буфера.
    pub fn first_byte_nonzero(&self) -> bool {
        self.0.first().copied().unwrap_or(0) != 0
    }
}

// ============================ бэкенд движка ============================

/// Граница движка/фреймворка для этого меню (EngFuncs + клиент + gMenu).
/// Дефолты нейтральные и не паникуют: пустой список, `0` сравнения,
/// `(false, пустой комментарий)` (как `SV_GetComment` на отсутствующем
/// файле), `false` флагов, `GAME_NORMAL`, no-op отрисовки/команд.
/// Реальную файловую логику даёт [`FsLoadGameBackend`]; движковую
/// привязку (рендер, `ClientCmd`, `PIC_*`) по-прежнему пишет интегратор.
pub trait LoadGameBackend {
    /// `EngFuncs::GetFilesList(pattern, &numFiles, gamedironly)` — список
    /// файлов. Второй аргумент в C-вызове меню — `TRUE` (gamedironly;
    /// исторически здесь назывался `sort`): результат `FS_Search` всегда
    /// отсортирован по имени.
    fn get_files_list(&mut self, pattern: &str, gamedironly: bool) -> Vec<String> {
        let _ = (pattern, gamedironly);
        Vec::new()
    }
    /// `EngFuncs::CompareFileTime(file1, file2, &result)` -> result:
    /// `<0` первый старше, `0` равны, `>0` первый новее. Компаратор
    /// `COM_CompareSaves(a, b)` вызывает её с перевёрнутыми аргументами.
    /// Дефолт `0` — как `*iCompare` при отсутствующем файле в C.
    fn compare_file_time(&mut self, file1: &str, file2: &str) -> i32 {
        let _ = (file1, file2);
        0
    }
    /// `EngFuncs::GetSaveComment(savename, comment[256])` -> успех;
    /// буфер заполняется и при неудаче (маркер в начале).
    fn get_save_comment(&mut self, savename: &str) -> (bool, SaveComment) {
        let _ = savename;
        (false, SaveComment::new())
    }
    /// `L(key)` — локализация UI-строк. Дефолт: ключ как есть.
    fn localize(&mut self, key: &str) -> String {
        key.to_owned()
    }
    /// `CL_IsActive()`.
    fn cl_is_active(&mut self) -> bool {
        false
    }
    /// `EngFuncs::FileExists(path)`.
    fn file_exists(&mut self, path: &str) -> bool {
        let _ = path;
        false
    }
    /// `UI_DrawPic(pos, size, color, pic, mode)`.
    fn draw_pic(&mut self, pos: Point, size: Size, color: u32, pic: &str, mode: ERenderMode) {
        let _ = (pos, size, color, pic, mode);
    }
    /// `UI_DrawRectangle(pos, size, color)`.
    fn draw_rectangle(&mut self, pos: Point, size: Size, color: u32) {
        let _ = (pos, size, color);
    }
    /// `EngFuncs::ClientCmd(immediate, cmd)`.
    fn client_cmd(&mut self, immediate: bool, cmd: &str) {
        let _ = (immediate, cmd);
    }
    /// `EngFuncs::StopBackgroundTrack()`.
    fn stop_background_track(&mut self) {}
    /// `EngFuncs::PIC_Free(path)`.
    fn pic_free(&mut self, path: &str) {
        let _ = path;
    }
    /// `EngFuncs::PIC_Load(path)`.
    fn pic_load(&mut self, path: &str) {
        let _ = path;
    }
    /// `EngFuncs::CheckGameDll()` -> есть ли game DLL.
    fn check_game_dll(&mut self) -> bool {
        false
    }
    /// `UI_CloseMenu()`.
    fn close_menu(&mut self) {}
    /// `gMenu.m_gameinfo.gamemode` (GAME_*).
    fn gamemode(&mut self) -> i32 {
        GAME_NORMAL
    }
}

/// No-op бэкенд для smoke-тестов (явные нейтральные значения вместо
/// дефолтов трейта — в частности `check_game_dll == true`).
#[derive(Debug, Default)]
pub struct NullLoadGameBackend;

impl LoadGameBackend for NullLoadGameBackend {
    fn get_files_list(&mut self, _pattern: &str, _sort: bool) -> Vec<String> {
        Vec::new()
    }
    fn compare_file_time(&mut self, _file1: &str, _file2: &str) -> i32 {
        0
    }
    fn get_save_comment(&mut self, _savename: &str) -> (bool, SaveComment) {
        (false, SaveComment::new())
    }
    fn cl_is_active(&mut self) -> bool {
        false
    }
    fn file_exists(&mut self, _path: &str) -> bool {
        false
    }
    fn draw_pic(&mut self, _pos: Point, _size: Size, _color: u32, _pic: &str, _mode: ERenderMode) {}
    fn draw_rectangle(&mut self, _pos: Point, _size: Size, _color: u32) {}
    fn client_cmd(&mut self, _immediate: bool, _cmd: &str) {}
    fn stop_background_track(&mut self) {}
    fn pic_free(&mut self, _path: &str) {}
    fn pic_load(&mut self, _path: &str) {}
    fn check_game_dll(&mut self) -> bool {
        true
    }
    fn close_menu(&mut self) {}
    fn gamemode(&mut self) -> i32 {
        GAME_NORMAL
    }
}

// ============================ файловый бэкенд (std::fs) ============================

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// `SAVEGAME_HEADER` (sv_save.c): `'J' | 'S'<<8 | 'A'<<16 | 'V'<<24` (LE "JSAV" в файле).
pub const SAVEGAME_HEADER: u32 = (b'V' as u32) << 24 | (b'A' as u32) << 16 | (b'S' as u32) << 8 | b'J' as u32;
/// `SAVEGAME_VERSION` (sv_save.c).
pub const SAVEGAME_VERSION: i32 = 0x0065;
/// Голдсорсная версия в `SV_GetComment`: `tag == 0x0071`.
pub const SAVE_GOLD_SOURCE_VERSION: i32 = 0x0071;
/// Санити-предел `SV_GetComment` на tokenCount/tokenSize.
pub const SAVE_TOKEN_MAX: i32 = 1024 * 1024 * 32;

/// Разрешение виртуального пути движка относительно корня игры:
/// абсолютный путь — как есть, относительный — `root.join(path)`
/// (в C пути вида `save/*.sav`, `save/<name>.bmp` относительны gamedir).
pub fn fs_resolve(root: &Path, path: &str) -> PathBuf {
    let p = Path::new(path);
    if p.is_absolute() {
        p.to_owned()
    } else {
        root.join(p)
    }
}

/// Глоб-матч `matchpattern` (filesystem.c) в объёме, нужном листингу
/// одного каталога: `*` — любая последовательность, `?` — один символ,
/// сравнение без регистра ASCII (`FS_Search(..., caseinsensitive=true)`,
/// как в `pfnGetFilesList`). Кандидат — имя файла без разделителей.
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<u8> = pattern.bytes().collect();
    let t: Vec<u8> = text.bytes().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star, mut retry) = (usize::MAX, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == b'?' || p[pi].eq_ignore_ascii_case(&t[ti])) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == b'*' {
            star = pi;
            retry = ti;
            pi += 1;
        } else if star != usize::MAX {
            pi = star + 1;
            retry += 1;
            ti = retry;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == b'*' {
        pi += 1;
    }
    pi == p.len()
}

#[cfg(unix)]
extern "C" {
    // libc движка зовёт localtime/strftime (sv_save.c); та же пара — здесь.
    fn localtime_r(timep: *const i64, result: *mut u8) -> *mut u8;
    fn strftime(s: *mut u8, max: usize, format: *const u8, tm: *const u8) -> usize;
}

/// UTC-фолбэк `strftime("%b%d %Y")` / `"%H:%M"` без libc (не-Unix или
/// отказ `localtime_r`): гражданская дата по алгоритму Хиннанта.
fn civil_utc_format(secs: i64) -> (String, String) {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 146_097 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }
    let date = format!("{} {:02} {}", MONTHS[(month - 1) as usize], day, year);
    let time = format!("{:02}:{:02}", tod / 3600, (tod % 3600) / 60);
    (date, time)
}

/// `(дата "%b%d %Y", время "%H:%M")` для момента файла — как
/// `localtime` + `strftime` в `SV_GetComment`.
fn format_save_file_time(t: SystemTime) -> (String, String) {
    let secs: i64 = match t.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    };
    #[cfg(unix)]
    {
        let mut tm = [0u8; 64];
        let rc = unsafe { localtime_r(&secs, tm.as_mut_ptr()) };
        if !rc.is_null() {
            let run = |fmt: &[u8]| -> String {
                let mut buf = [0u8; 64];
                let n = unsafe { strftime(buf.as_mut_ptr(), buf.len(), fmt.as_ptr(), tm.as_ptr()) };
                if n == 0 {
                    return String::new();
                }
                String::from_utf8_lossy(&buf[..n]).into_owned()
            };
            let date = run(b"%b%d %Y\0");
            let time = run(b"%H:%M\0");
            if !date.is_empty() && !time.is_empty() {
                return (date, time);
            }
        }
    }
    civil_utc_format(secs)
}

/// Порт `SV_GetComment` (sv_save.c) над уже прочитанными байтами файла:
/// заголовок/версия JSAV, таблица токенов, поля `GameHeader`/`comment`/
/// `mapName`, сборка буфера по смещениям `CS_SIZE`/`CS_TIME`.
/// Маркеры при неудаче — те же строки, что в C (`<corrupted>`,
/// `<old version>`, `<unknown version>`, `Gold Source <unsupported>`,
/// `<missing GameHeader>`); усечённый файл и выход индекса токена за
/// таблицу дают `<corrupted>` вместо чтения за границей (в C — UB).
pub fn parse_save_comment(data: &[u8], savename: &str, mtime: Option<SystemTime>) -> (bool, SaveComment) {
    let marker = |s: &str| (false, SaveComment::from_marker(s));
    let i32le = |pos: usize| -> Option<i32> {
        data.get(pos..pos + 4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    if data.len() < 8 {
        return marker("<corrupted>");
    }
    if u32::from_le_bytes([data[0], data[1], data[2], data[3]]) != SAVEGAME_HEADER {
        return marker("<corrupted>");
    }
    let version = i32le(4).unwrap_or(0);
    if version == SAVE_GOLD_SOURCE_VERSION {
        return marker("Gold Source <unsupported>");
    }
    if version < SAVEGAME_VERSION {
        return marker("<old version>");
    }
    if version > SAVEGAME_VERSION {
        return marker("<unknown version>");
    }
    if data.len() < 20 {
        return marker("<corrupted>");
    }
    let size = i32le(8).unwrap_or(0);
    let token_count = i32le(12).unwrap_or(0);
    let token_size = i32le(16).unwrap_or(0);
    if token_count <= 0 || token_count > SAVE_TOKEN_MAX || token_size <= 0 || token_size > SAVE_TOKEN_MAX {
        return marker("<corrupted>");
    }
    let total = size as i64 + token_size as i64;
    if total <= 0 || (total as usize) > data.len().saturating_sub(20) {
        return marker("<corrupted>");
    }
    let blob = &data[20..20 + total as usize];

    // таблица токенов: tokenCount NUL-терминированных строк
    let mut tokens: Vec<String> = Vec::new();
    let mut p = 0usize;
    for _ in 0..token_count {
        let Some(end_rel) = blob[p..].iter().position(|&b| b == 0) else {
            return marker("<corrupted>");
        };
        tokens.push(String::from_utf8_lossy(&blob[p..p + end_rel]).into_owned());
        p += end_rel + 1;
    }
    let i16le = |pos: usize| -> Option<i16> {
        blob.get(pos..pos + 2).map(|b| i16::from_le_bytes([b[0], b[1]]))
    };
    let token_at = |idx: i16| -> Option<&str> {
        if idx < 0 {
            None
        } else {
            tokens.get(idx as usize).map(|s| s.as_str())
        }
    };

    // Блок GameHeader: [i16 size=4][i16 nameIdx][i32 fieldcount][записи полей];
    // читатель C делает pData += nFieldSize (4) от байта счётчика — ровно
    // на первую запись полей (WriteInt в HLSDK-писателе).
    let Some(field_size) = i16le(p) else { return marker("<corrupted>") };
    p += 2;
    let Some(Some(header_name)) = i16le(p).map(|idx| token_at(idx)) else {
        return marker("<corrupted>");
    };
    if !header_name.eq_ignore_ascii_case("GameHeader") {
        return marker("<missing GameHeader>");
    }
    p += 2;
    let Some(&n_fields) = blob.get(p) else { return marker("<corrupted>") };
    if field_size < 0 {
        return marker("<corrupted>");
    }
    p += field_size as usize;

    let mut name = String::new();
    let mut description: Vec<u8> = Vec::new();
    for _ in 0..n_fields {
        let (Some(fsize), Some(fidx)) = (i16le(p), i16le(p + 2)) else {
            return marker("<corrupted>");
        };
        if fsize < 0 {
            return marker("<corrupted>");
        }
        let Some(fname) = token_at(fidx) else { return marker("<corrupted>") };
        p += 4;
        let Some(fdata) = blob.get(p..p + fsize as usize) else {
            return marker("<corrupted>");
        };
        // Q_strncpy в C-строку: данные обрезаются на первом NUL
        // (в файле поля CHARACTER идут полными 32/80 байтами с паддингом)
        let zend = fdata.iter().position(|&b| b == 0).unwrap_or(fdata.len());
        let end = if zend < fdata.len() { zend } else { fdata.len().saturating_sub(1) };
        let content = &fdata[..end];
        if fname.eq_ignore_ascii_case("comment") {
            description = content.to_vec();
        } else if fname.eq_ignore_ascii_case("mapName") {
            name = String::from_utf8_lossy(content).into_owned();
        }
        p += fsize as usize;
    }

    if name.is_empty() || description.is_empty() {
        return marker("<unknown version>");
    }

    // сборка comment[256]: [quick]/[autosave] + description в поле имени,
    // дата/время дня по CS_SIZE/CS_TIME, игровой хвост description — следом.
    let mut buf = [0u8; SAVE_COMMENT_SIZE];
    let prefix: &[u8] = if savename.contains("quick") {
        b"[quick]"
    } else if savename.contains("autosave") {
        b"[autosave]"
    } else {
        b""
    };
    let name_cap = CS_SIZE - 1;
    let head_len = prefix.len().min(name_cap);
    buf[..head_len].copy_from_slice(&prefix[..head_len]);
    let desc_take = description.len().min(name_cap - head_len);
    buf[head_len..head_len + desc_take].copy_from_slice(&description[..desc_take]);

    let (date, time_of_day) = format_save_file_time(mtime.unwrap_or(SystemTime::UNIX_EPOCH));
    let put = |buf: &mut [u8; SAVE_COMMENT_SIZE], offset: usize, limit: usize, bytes: &[u8]| {
        let n = bytes.len().min(limit).min(SAVE_COMMENT_SIZE - offset);
        buf[offset..offset + n].copy_from_slice(&bytes[..n]);
    };
    put(&mut buf, CS_SIZE, CS_TIME - 1, date.as_bytes());
    put(&mut buf, CS_SIZE + CS_TIME, CS_TIME - 1, time_of_day.as_bytes());
    if description.len() > CS_SIZE {
        put(
            &mut buf,
            CS_SIZE + CS_TIME * 2,
            SAVE_COMMENT_SIZE - (CS_SIZE + CS_TIME * 2) - 1,
            &description[CS_SIZE..],
        );
    }
    (true, SaveComment(buf))
}

/// Конкретный файловый бэкенд поверх `std::fs`: корень — gamedir,
/// пути движка (`save/*.sav`, `save/<name>.bmp`) разрешаются от него.
/// Файловые методы — настоящий листинг/чтение (порты `FS_Search`/
/// `COM_CompareFileTime`/`SV_GetComment`/`FileExists`); движковые хуки
/// (отрисовка, `PIC_*`, `ClientCmd`, закрытие меню, стоп трека) —
/// шов трейта: бэкенд лишь записывает вызовы в журнальные поля, а
/// состояние клиента — конфигурируемые поля.
#[derive(Debug, Clone)]
pub struct FsLoadGameBackend {
    /// Корень gamedir (относительные пути движка — от него).
    pub game_dir: PathBuf,
    /// `CL_IsActive()` — движковое состояние, задаёт интегратор.
    pub client_active: bool,
    /// `gMenu.m_gameinfo.gamemode` (GAME_*).
    pub gamemode: i32,
    /// `EngFuncs::CheckGameDll()` — движковое состояние.
    pub has_game_dll: bool,
    /// Таблица локализации `L()`: ключ -> перевод, нет ключа — ключ как есть.
    pub translations: HashMap<String, String>,
    /// Журнал `ClientCmd`: (immediate, команда).
    pub commands: Vec<(bool, String)>,
    /// Журнал `PIC_Load(path)`.
    pub loaded_pics: Vec<String>,
    /// Журнал `PIC_Free(path)`.
    pub freed_pics: Vec<String>,
    /// Журнал отрисовки: `pic:<path>:<mode>` / `rect`.
    pub draws: Vec<String>,
    /// Сколько раз звали `StopBackgroundTrack`.
    pub stop_bg_count: usize,
    /// Сколько раз звали `UI_CloseMenu`.
    pub close_count: usize,
}

impl Default for FsLoadGameBackend {
    fn default() -> Self {
        Self {
            game_dir: PathBuf::new(),
            client_active: false,
            gamemode: GAME_NORMAL,
            has_game_dll: true,
            translations: HashMap::new(),
            commands: Vec::new(),
            loaded_pics: Vec::new(),
            freed_pics: Vec::new(),
            draws: Vec::new(),
            stop_bg_count: 0,
            close_count: 0,
        }
    }
}

impl FsLoadGameBackend {
    pub fn new(game_dir: impl Into<PathBuf>) -> Self {
        Self { game_dir: game_dir.into(), ..Self::default() }
    }
    fn resolve(&self, path: &str) -> PathBuf {
        fs_resolve(&self.game_dir, path)
    }
}

impl LoadGameBackend for FsLoadGameBackend {
    /// `pfnGetFilesList` -> `FS_Search(pattern, true, gamedironly)`:
    /// листинг каталога до последнего разделителя паттерна, матч имени
    /// файла по глобу (без регистра), результат отсортирован по имени
    /// (`stringlistsort`), пути — как в C: `basepath + name` с прямыми
    /// слешами. Паттерн с ведущей пунктуацией (`FS_Search` reject) —
    /// пустой список. Каталоги в листинг не попадают (сейвы — файлы).
    fn get_files_list(&mut self, pattern: &str, _gamedironly: bool) -> Vec<String> {
        if pattern.starts_with(['.', ':', '/', '\\']) {
            return Vec::new();
        }
        let sep = pattern.rfind(['/', '\\']);
        let (base, file_pat) = match sep {
            Some(i) => (&pattern[..i + 1], &pattern[i + 1..]),
            None => ("", pattern),
        };
        let out_base = base.replace('\\', "/");
        let dir = if base.is_empty() {
            self.game_dir.clone()
        } else {
            self.game_dir.join(base.replace('\\', "/"))
        };
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return Vec::new();
        };
        let mut out: Vec<String> = Vec::new();
        for entry in entries.flatten() {
            let is_file = entry.metadata().map(|m| m.is_file()).unwrap_or(false);
            if !is_file {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if glob_match(file_pat, &name) {
                out.push(format!("{out_base}{name}"));
            }
        }
        out.sort();
        out
    }

    /// `COM_CompareFileTime`: `mtime` файлов; отсутствующий файл -> `0`
    /// (в C `*iCompare` остаётся 0 и функция возвращает неуспех).
    fn compare_file_time(&mut self, file1: &str, file2: &str) -> i32 {
        let mtime = |p: &str| std::fs::metadata(self.resolve(p)).and_then(|m| m.modified()).ok();
        match (mtime(file1), mtime(file2)) {
            (Some(a), Some(b)) => match a.cmp(&b) {
                std::cmp::Ordering::Less => -1,
                std::cmp::Ordering::Equal => 0,
                std::cmp::Ordering::Greater => 1,
            },
            _ => 0,
        }
    }

    /// `SV_GetComment`: файл читается целиком (сейвы малы), дата/время —
    /// из `mtime` файла; отсутствующий файл -> `(false, пустой буфер)`,
    /// как `Q_strncpy(comment, "", ...)` в C.
    fn get_save_comment(&mut self, savename: &str) -> (bool, SaveComment) {
        let path = self.resolve(savename);
        let Ok(data) = std::fs::read(&path) else {
            return (false, SaveComment::new());
        };
        let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        parse_save_comment(&data, savename, mtime)
    }

    fn localize(&mut self, key: &str) -> String {
        self.translations.get(key).cloned().unwrap_or_else(|| key.to_owned())
    }

    fn cl_is_active(&mut self) -> bool {
        self.client_active
    }

    /// Обычный файл под gamedir (паков/WAD движкового `FS_FileExists`
    /// у бэкенда нет).
    fn file_exists(&mut self, path: &str) -> bool {
        self.resolve(path).is_file()
    }

    fn draw_pic(&mut self, _pos: Point, _size: Size, _color: u32, pic: &str, mode: ERenderMode) {
        self.draws.push(format!("pic:{pic}:{mode:?}"));
    }
    fn draw_rectangle(&mut self, _pos: Point, _size: Size, _color: u32) {
        self.draws.push("rect".to_owned());
    }
    fn client_cmd(&mut self, immediate: bool, cmd: &str) {
        self.commands.push((immediate, cmd.to_owned()));
    }
    fn stop_background_track(&mut self) {
        self.stop_bg_count += 1;
    }
    fn pic_free(&mut self, path: &str) {
        self.freed_pics.push(path.to_owned());
    }
    fn pic_load(&mut self, path: &str) {
        self.loaded_pics.push(path.to_owned());
    }
    fn check_game_dll(&mut self) -> bool {
        self.has_game_dll
    }
    fn close_menu(&mut self) {
        self.close_count += 1;
    }
    fn gamemode(&mut self) -> i32 {
        self.gamemode
    }
}

// ============================ CMenuSavePreview ============================

/// `CMenuSavePreview : CMenuBaseItem`, флаг `QMF_INACTIVE`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavePreview {
    pub pos: Point,
    pub size: Size,
    pub name: Option<String>,
    pub flags: u32,
}

impl Default for SavePreview {
    fn default() -> Self {
        Self { pos: Point::default(), size: Size::default(), name: None, flags: QMF_INACTIVE }
    }
}

impl SavePreview {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.pos = Point::new(x, y);
        self.size = Size::new(w, h);
    }
    /// `Draw()` с глобальными цветами по умолчанию.
    pub fn draw<B: LoadGameBackend>(&self, backend: &mut B) {
        self.draw_with_colors(backend, UI_COLOR_WHITE, UI_INPUT_FG_COLOR);
    }
    /// Полный порт `Draw`: скриншот `save/<name>.bmp` (буфер 128),
    /// иначе фолбэк `"{GRAF001"` аддитивно, затем рамка.
    pub fn draw_with_colors<B: LoadGameBackend>(
        &self,
        backend: &mut B,
        color_white: u32,
        input_fg_color: u32,
    ) {
        let has_name = self.name.as_ref().is_some_and(|n| !n.is_empty());
        if has_name {
            let name = self.name.as_ref().unwrap();
            let saveshot = trunc_to_c_buffer(&format!("save/{name}.bmp"), 128);
            if backend.file_exists(&saveshot) {
                backend.draw_pic(self.pos, self.size, color_white, &saveshot, QM_DRAWNORMAL);
            } else {
                backend.draw_pic(self.pos, self.size, color_white, FALLBACK_SAVESHOT, QM_DRAWADDITIVE);
            }
        } else {
            backend.draw_pic(self.pos, self.size, color_white, FALLBACK_SAVESHOT, QM_DRAWADDITIVE);
        }
        backend.draw_rectangle(self.pos, self.size, input_fg_color);
    }
}

// ============================ CMenuSavesListModel ============================

/// Результат `Update` в терминах оригинала: grayed кнопок и превью.
/// `first_save_name = None` — в C++ `levelShot.szName` не трогается.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavesUpdateOutcome {
    pub load_grayed: bool,
    pub save_grayed: bool,
    pub remove_grayed: bool,
    pub first_save_name: Option<String>,
}

/// `CMenuSavesListModel : CMenuBaseModel` (3 колонки: time, name, gametime).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SavesListModel {
    pub save_name: Vec<String>,
    pub del_name: Vec<String>,
    cells: Vec<[String; 3]>,
    num_items: usize,
    /// Запрос показа диалога удаления (`OnDeleteEntry` -> `msgBox.Show()`).
    pub delete_prompt_requested: bool,
}

impl SavesListModel {
    pub fn new() -> Self {
        Self::default()
    }
    /// `GetColumns() const -> 3`
    pub fn get_columns(&self) -> usize {
        3
    }
    /// `GetRows() const -> m_iNumItems`
    pub fn get_rows(&self) -> usize {
        self.num_items
    }
    /// `GetCellText(line, column)`; вне диапазона — "" (в C++ UB).
    pub fn get_cell_text(&self, line: usize, column: usize) -> &str {
        self.cells
            .get(line)
            .and_then(|row| row.get(column))
            .map(|s| s.as_str())
            .unwrap_or("")
    }
    /// `GetAlignmentForColumn`: колонка 2 — вправо, остальные влево.
    pub fn get_alignment_for_column(&self, column: usize) -> u32 {
        if column == 2 {
            QM_RIGHT
        } else {
            QM_LEFT
        }
    }
    pub fn save_name_at(&self, index: usize) -> &str {
        self.save_name.get(index).map(|s| s.as_str()).unwrap_or("")
    }
    pub fn del_name_at(&self, index: usize) -> &str {
        self.del_name.get(index).map(|s| s.as_str()).unwrap_or("")
    }
    /// `OnDeleteEntry(line)`: номер строки игнорируется, показ диалога.
    pub fn on_delete_entry(&mut self, _line: usize) {
        self.delete_prompt_requested = true;
    }

    fn push_row(&mut self, save: String, del: String, cells: [String; 3]) {
        self.save_name.push(save);
        self.del_name.push(del);
        self.cells.push(cells);
    }

    /// Полный порт `Update()`. Сортировка — компаратор `COM_CompareSaves`
    /// (CompareFileTime с перевёрнутыми аргументами), т.е. новые сверху.
    pub fn update<B: LoadGameBackend>(
        &mut self,
        backend: &mut B,
        is_save_mode: bool,
    ) -> SavesUpdateOutcome {
        self.save_name.clear();
        self.del_name.clear();
        self.cells.clear();
        self.delete_prompt_requested = false;

        let mut filenames = backend.get_files_list("save/*.sav", true);
        filenames.sort_by(|a, b| backend.compare_file_time(b, a).cmp(&0));

        if is_save_mode && backend.cl_is_active() {
            // create new entry for current save game
            let new_save = trunc_to_c_buffer(&backend.localize("GameUI_SaveGame_New"), CS_SIZE);
            let cell0 = trunc_to_c_buffer(&backend.localize("GameUI_SaveGame_Current"), MAX_CELLSTRING);
            let cell1 = trunc_to_c_buffer(&backend.localize("GameUI_SaveGame_NewSavedGame"), MAX_CELLSTRING);
            let cell2 = trunc_to_c_buffer(&backend.localize("GameUI_SaveGame_New"), MAX_CELLSTRING);
            self.push_row(new_save, String::new(), [cell0, cell1, cell2]);
        }

        for filename in &filenames {
            if self.save_name.len() >= UI_MAXGAMES {
                break;
            }
            let (ok, comment) = backend.get_save_comment(filename);
            if !ok {
                if comment.first_byte_nonzero() {
                    // get name string even if not found - SV_GetComment can
                    // mark saves as <CORRUPTED> <OLD VERSION> etc
                    let cell0 =
                        trunc_to_c_buffer(&comment.field(0), MAX_CELLSTRING);
                    let base = trunc_to_c_buffer(&com_file_base(filename), CS_SIZE);
                    self.push_row(base.clone(), base, [cell0, String::new(), String::new()]);
                } else {
                    // строка съедена (i++ в for C++), но пустая
                    self.push_row(String::new(), String::new(), [String::new(), String::new(), String::new()]);
                }
                continue;
            }

            // strip path, leave only filename (empty slots doesn't have savename)
            let base = trunc_to_c_buffer(&com_file_base(filename), CS_SIZE);
            let date = comment.field(CS_SIZE);
            let time_of_day = comment.field(CS_SIZE + CS_TIME);
            let cell0 = trunc_to_c_buffer(&format!("{date} {time_of_day}"), MAX_CELLSTRING);
            let cell1 = trunc_to_c_buffer(&comment.field(0), MAX_CELLSTRING);
            let cell2 = trunc_to_c_buffer(&comment.field(CS_SIZE + CS_TIME * 2), MAX_CELLSTRING);
            self.push_row(base.clone(), base, [cell0, cell1, cell2]);
        }

        self.num_items = self.save_name.len();

        let first_save = self.save_name.first().cloned().unwrap_or_default();
        let load_grayed = first_save.is_empty();
        let first_save_name = if load_grayed { None } else { Some(first_save.clone()) };
        // `saveName[0]==0 || !CL_IsActive()` — второй вызов как в оригинале
        let save_grayed = first_save.is_empty() || !backend.cl_is_active();
        let first_del = self.del_name.first().cloned().unwrap_or_default();
        let remove_grayed = first_del.is_empty();

        SavesUpdateOutcome { load_grayed, save_grayed, remove_grayed, first_save_name }
    }
}

// ============================ CMenuLoadGame (uiLoadGame) ============================

/// `CMenuLoadGame : CMenuFramework` (синглтон `uiLoadGame` в C++).
#[derive(Debug, Clone, PartialEq)]
pub struct MenuLoadGame {
    /// `szName` фреймворка: `"CMenuLoadGame"` / `"CMenuSaveGame"`.
    pub name: String,
    pub save_mode: bool,
    pub banner: Banner,
    pub load: PicButton,
    pub save: PicButton,
    pub remove: PicButton,
    pub cancel: PicButton,
    pub saves_list: Table,
    pub level_shot: SavePreview,
    pub hint_text: String,
    pub msg_box: YesNoMessageBox,
    pub saves_list_model: SavesListModel,
    /// Видимость меню (Show/Hide фреймворка, локально).
    pub shown: bool,
    /// Порядок `AddItem` из `_Init`.
    pub items: Vec<&'static str>,
}

impl Default for MenuLoadGame {
    fn default() -> Self {
        Self {
            name: "CMenuLoadGame".to_owned(),
            save_mode: false,
            banner: Banner::default(),
            load: PicButton::default(),
            save: PicButton::default(),
            remove: PicButton::default(),
            cancel: PicButton::default(),
            saves_list: Table::default(),
            level_shot: SavePreview::default(),
            hint_text: String::new(),
            msg_box: YesNoMessageBox::default(),
            saves_list_model: SavesListModel::default(),
            shown: false,
            items: Vec::new(),
        }
    }
}

impl MenuLoadGame {
    pub fn new() -> Self {
        Self::default()
    }

    /// `_Init()`: кнопки, таблица, диалог, превью — дословно по оригиналу.
    /// Колбэки C++ (`SaveGame`/`LoadGame`/`Hide`/`UpdateGame`/open msgBox)
    /// в Rust — вызовы методов со стороны интегратора; `onPositive`
    /// диалога — [`Self::confirm_delete`].
    pub fn init<B: LoadGameBackend>(&mut self, backend: &mut B) {
        let save_name = backend.localize("GameUI_Save");
        let save_status = backend.localize("Save curret game"); // опечатка оригинала сохранена
        self.save.set_name_and_status(&save_name, &save_status);
        self.save.set_picture(PC_SAVE_GAME);
        self.save.set_coord(72, 230);

        let load_name = backend.localize("GameUI_Load");
        let load_status = backend.localize("Load saved game");
        self.load.set_name_and_status(&load_name, &load_status);
        self.load.set_picture(PC_LOAD_GAME);
        self.load.set_coord(72, 230);

        let remove_name = backend.localize("Delete");
        let remove_status = backend.localize("Delete saved game");
        self.remove.set_name_and_status(&remove_name, &remove_status);
        self.remove.set_picture(PC_DELETE);
        self.remove.set_coord(72, 280);

        let cancel_name = backend.localize("GameUI_Cancel");
        let cancel_status = backend.localize("Return back to main menu");
        self.cancel.set_name_and_status(&cancel_name, &cancel_status);
        self.cancel.set_picture(PC_CANCEL);
        self.cancel.set_coord(72, 330);

        // savesList.szName = hintText (алиас не воспроизведён — см. Table)
        let col_time = backend.localize("GameUI_Time");
        let col_game = backend.localize("GameUI_Game");
        let col_elapsed = backend.localize("GameUI_ElapsedTime");
        self.saves_list.setup_column(0, &col_time, 0.30);
        self.saves_list.setup_column(1, &col_game, 0.55);
        self.saves_list.setup_column(2, &col_elapsed, 0.15);
        self.saves_list.set_model();
        self.saves_list.set_char_size(QM_SMALLFONT);
        self.saves_list.set_rect(360, 230, -20, 465);

        let msg = backend.localize("Delete this saved game?");
        self.msg_box.set_message(&msg);
        self.msg_box.link();

        self.level_shot.set_rect(LEVELSHOT_X, LEVELSHOT_Y, LEVELSHOT_W, LEVELSHOT_H);

        self.items = vec![
            "background", "banner", "load", "save", "remove", "cancel", "levelShot", "savesList",
        ];
    }

    pub fn is_save_mode(&self) -> bool {
        self.save_mode
    }

    /// `SetSaveMode(saveMode)`: баннер, видимость save/load, имя меню.
    pub fn set_save_mode(&mut self, save_mode: bool) {
        self.save_mode = save_mode;
        if save_mode {
            self.banner.set_picture(ART_BANNER_SAVE);
            self.save.set_visibility(true);
            self.load.set_visibility(false);
            self.name = "CMenuSaveGame".to_owned();
        } else {
            self.banner.set_picture(ART_BANNER_LOAD);
            self.save.set_visibility(false);
            self.load.set_visibility(true);
            self.name = "CMenuLoadGame".to_owned();
        }
    }

    pub fn show(&mut self) {
        self.shown = true;
    }
    pub fn hide(&mut self) {
        self.shown = false;
    }
    /// Кнопка cancel (`onReleased = &Hide`).
    pub fn cancel(&mut self) {
        self.hide();
    }

    /// `UpdateList()`: модель + применение grayed/превью как в `Update`.
    /// Превью меняется только при непустом первом сейве (как в C++).
    pub fn update_list<B: LoadGameBackend>(&mut self, backend: &mut B) {
        let outcome = self.saves_list_model.update(backend, self.save_mode);
        self.load.set_grayed(outcome.load_grayed);
        if let Some(first) = outcome.first_save_name {
            self.level_shot.name = Some(first);
        }
        self.save.set_grayed(outcome.save_grayed);
        self.remove.set_grayed(outcome.remove_grayed);
    }

    /// `UpdateGame()` (onChanged таблицы).
    pub fn update_game(&mut self) {
        // first item is for creating new saves
        if self.save_mode && self.saves_list.get_current_index() == 0 {
            self.remove.set_grayed(true);
            self.level_shot.name = None;
        } else {
            self.remove.set_grayed(false);
            let name = self.saves_list_model.save_name_at(self.saves_list.get_current_index()).to_owned();
            self.level_shot.name = Some(name);
        }
    }

    /// `OnDeleteEntry` таблицы -> показ msgBox.
    pub fn on_delete_entry(&mut self, line: usize) {
        self.saves_list_model.on_delete_entry(line);
        self.msg_box.show();
    }

    /// `LoadGame()`: `load "<name>"\n`, стоп фон. трека, закрыть меню.
    /// Возвращает true, если команда отправлена.
    pub fn load_game<B: LoadGameBackend>(&mut self, backend: &mut B) -> bool {
        let save_name = self
            .saves_list_model
            .save_name_at(self.saves_list.get_current_index())
            .to_owned();
        if save_name.is_empty() {
            return false;
        }
        let cmd = trunc_to_c_buffer(&format!("load \"{save_name}\"\n"), 128);
        backend.stop_background_track();
        backend.client_cmd(false, &cmd);
        backend.close_menu();
        self.shown = false;
        true
    }

    /// `SaveGame()`: освобождение скриншота, `save "<name>"\n`, закрыть меню.
    pub fn save_game<B: LoadGameBackend>(&mut self, backend: &mut B) -> bool {
        let save_name = self
            .saves_list_model
            .save_name_at(self.saves_list.get_current_index())
            .to_owned();
        if save_name.is_empty() {
            return false;
        }
        let bmp = trunc_to_c_buffer(&format!("save/{save_name}.bmp"), 128);
        backend.pic_free(&bmp);
        let cmd = trunc_to_c_buffer(&format!("save \"{save_name}\"\n"), 128);
        backend.client_cmd(false, &cmd);
        backend.close_menu();
        self.shown = false;
        true
    }

    /// `DeleteGame()` (onPositive диалога): `killsave "<name>"\n` (TRUE),
    /// освобождение скриншота, перечитать список.
    pub fn delete_game<B: LoadGameBackend>(&mut self, backend: &mut B) -> bool {
        let del_name = self
            .saves_list_model
            .del_name_at(self.saves_list.get_current_index())
            .to_owned();
        if del_name.is_empty() {
            return false;
        }
        let cmd = trunc_to_c_buffer(&format!("killsave \"{del_name}\"\n"), 128);
        backend.client_cmd(true, &cmd);
        let bmp = trunc_to_c_buffer(&format!("save/{del_name}.bmp"), 128);
        backend.pic_free(&bmp);
        self.update_list(backend);
        true
    }

    /// Подтверждение диалога удаления (`msgBox.onPositive`).
    pub fn confirm_delete<B: LoadGameBackend>(&mut self, backend: &mut B) -> bool {
        self.delete_game(backend)
    }

    /// `UI_LoadGame_Precache` как метод.
    pub fn precache<B: LoadGameBackend>(&self, backend: &mut B) {
        ui_load_game_precache(backend);
    }
}

// ============================ свободные функции (UI_*) ============================

/// `UI_LoadGame_Precache()`: SAVE, затем LOAD (порядок оригинала).
pub fn ui_load_game_precache<B: LoadGameBackend>(backend: &mut B) {
    backend.pic_load(ART_BANNER_SAVE);
    backend.pic_load(ART_BANNER_LOAD);
}

/// `UI_LoadSaveGame_Menu(saveMode)`: multiplayer-only и отсутствие
/// game DLL — полный игнор; иначе Show + SetSaveMode + UpdateList.
pub fn ui_load_save_game_menu<B: LoadGameBackend>(
    menu: &mut MenuLoadGame,
    backend: &mut B,
    save_mode: bool,
) -> bool {
    if backend.gamemode() == GAME_MULTIPLAYER_ONLY {
        return false;
    }
    if !backend.check_game_dll() {
        return false;
    }
    menu.show();
    menu.set_save_mode(save_mode);
    menu.update_list(backend);
    true
}

/// `UI_LoadGame_Menu()`.
pub fn ui_load_game_menu<B: LoadGameBackend>(menu: &mut MenuLoadGame, backend: &mut B) -> bool {
    ui_load_save_game_menu(menu, backend, false)
}

/// `UI_SaveGame_Menu()`.
pub fn ui_save_game_menu<B: LoadGameBackend>(menu: &mut MenuLoadGame, backend: &mut B) -> bool {
    ui_load_save_game_menu(menu, backend, true)
}

// ============================ тесты ============================

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Debug, Default)]
    struct Fake {
        files: Vec<String>,
        times: HashMap<String, i32>,
        comments: HashMap<String, (bool, SaveComment)>,
        active: bool,
        gamemode: i32,
        check_dll: bool,
        existing: Vec<String>,
        localized: HashMap<String, String>,
        log: Vec<String>,
        cl_calls: usize,
        gamemode_calls: usize,
    }

    impl Fake {
        fn new() -> Self {
            Self { check_dll: true, ..Self::default() }
        }
        fn add_save(&mut self, file: &str, time: i32, comment: SaveComment) {
            self.files.push(file.to_owned());
            self.times.insert(file.to_owned(), time);
            self.comments.insert(file.to_owned(), (true, comment));
        }
    }

    impl LoadGameBackend for Fake {
        fn get_files_list(&mut self, pattern: &str, sort: bool) -> Vec<String> {
            self.log.push(format!("files:{pattern}:{sort}"));
            self.files.clone()
        }
        fn compare_file_time(&mut self, f1: &str, f2: &str) -> i32 {
            let t1 = self.times.get(f1).copied().unwrap_or(0);
            let t2 = self.times.get(f2).copied().unwrap_or(0);
            t1.cmp(&t2) as i32
        }
        fn get_save_comment(&mut self, name: &str) -> (bool, SaveComment) {
            self.comments.get(name).cloned().unwrap_or((false, SaveComment::new()))
        }
        fn localize(&mut self, key: &str) -> String {
            self.localized.get(key).cloned().unwrap_or_else(|| key.to_owned())
        }
        fn cl_is_active(&mut self) -> bool {
            self.cl_calls += 1;
            self.active
        }
        fn file_exists(&mut self, path: &str) -> bool {
            self.existing.iter().any(|p| p == path)
        }
        fn draw_pic(&mut self, _pos: Point, _size: Size, color: u32, pic: &str, mode: ERenderMode) {
            self.log.push(format!("pic:{pic}:{mode:?}:{color:#010x}"));
        }
        fn draw_rectangle(&mut self, _pos: Point, _size: Size, color: u32) {
            self.log.push(format!("rect:{color:#010x}"));
        }
        fn client_cmd(&mut self, immediate: bool, cmd: &str) {
            self.log.push(format!("cmd:{immediate}:{cmd:?}"));
        }
        fn stop_background_track(&mut self) {
            self.log.push("stopbg".to_owned());
        }
        fn pic_free(&mut self, path: &str) {
            self.log.push(format!("picfree:{path}"));
        }
        fn pic_load(&mut self, path: &str) {
            self.log.push(format!("picload:{path}"));
        }
        fn check_game_dll(&mut self) -> bool {
            self.log.push("checkdll".to_owned());
            self.check_dll
        }
        fn close_menu(&mut self) {
            self.log.push("close".to_owned());
        }
        fn gamemode(&mut self) -> i32 {
            self.gamemode_calls += 1;
            self.gamemode
        }
    }

    fn fake_with_saves() -> Fake {
        let mut f = Fake::new();
        f.add_save("save/old.sav", 10, SaveComment::from_fields("OldGame", "01.01.2026", "08:10", "00:10"));
        f.add_save("save/new.sav", 30, SaveComment::from_fields("NewGame", "03.01.2026", "10:30", "00:30"));
        f.add_save("save/mid.sav", 20, SaveComment::from_fields("MidGame", "02.01.2026", "09:20", "00:20"));
        f
    }

    #[test]
    fn file_base_cases() {
        assert_eq!(com_file_base("save/foo.sav"), "foo");
        assert_eq!(com_file_base("foo"), "foo");
        assert_eq!(com_file_base("save/a.b.sav"), "a.b");
        assert_eq!(com_file_base("a.b/c"), "c");
        assert_eq!(com_file_base(r"save\win.sav"), "win");
        assert_eq!(com_file_base(""), "");
        assert_eq!(com_file_base(".sav"), "");
        assert_eq!(com_file_base("save/foo."), "foo");
    }

    #[test]
    fn model_shape_and_alignment() {
        let m = SavesListModel::new();
        assert_eq!(m.get_columns(), 3);
        assert_eq!(m.get_rows(), 0);
        assert_eq!(m.get_alignment_for_column(2), QM_RIGHT);
        assert_eq!(m.get_alignment_for_column(0), QM_LEFT);
        assert_eq!(m.get_alignment_for_column(1), QM_LEFT);
        assert_eq!(m.get_cell_text(9, 9), "");
    }

    #[test]
    fn update_sorts_newest_first_and_fills_cells() {
        let mut f = fake_with_saves();
        let mut m = SavesListModel::new();
        let out = m.update(&mut f, false);
        assert_eq!(f.log[0], "files:save/*.sav:true");
        assert_eq!(m.get_rows(), 3);
        assert_eq!(m.save_name_at(0), "new");
        assert_eq!(m.save_name_at(1), "mid");
        assert_eq!(m.save_name_at(2), "old");
        assert_eq!(m.del_name_at(0), "new");
        assert_eq!(m.get_cell_text(0, 0), "03.01.2026 10:30");
        assert_eq!(m.get_cell_text(0, 1), "NewGame");
        assert_eq!(m.get_cell_text(0, 2), "00:30");
        assert!(!out.load_grayed);
        assert!(!out.remove_grayed);
        assert_eq!(out.first_save_name.as_deref(), Some("new"));
        // save grayed пока не активна игра (CL_IsActive второй вызов)
        assert!(out.save_grayed);
    }

    #[test]
    fn update_empty_list_grays_everything() {
        let mut f = Fake::new();
        let mut m = SavesListModel::new();
        let out = m.update(&mut f, false);
        assert_eq!(m.get_rows(), 0);
        assert!(out.load_grayed && out.save_grayed && out.remove_grayed);
        assert_eq!(out.first_save_name, None);
    }

    #[test]
    fn update_corrupted_and_empty_comment_branches() {
        let mut f = Fake::new();
        f.files = vec!["save/bad.sav".into(), "save/ghost.sav".into(), "save/good.sav".into()];
        f.times.insert("save/bad.sav".into(), 30);
        f.times.insert("save/ghost.sav".into(), 20);
        f.times.insert("save/good.sav".into(), 10);
        f.comments.insert("save/bad.sav".into(), (false, SaveComment::from_marker("<CORRUPTED>")));
        // ghost: провал и пустой буфер
        f.comments.insert(
            "save/good.sav".into(),
            (true, SaveComment::from_fields("Good", "04.01.2026", "11:00", "01:00")),
        );
        let mut m = SavesListModel::new();
        m.update(&mut f, false);
        assert_eq!(m.get_rows(), 3); // строка съедается и у пустого маркера
        assert_eq!(m.get_cell_text(0, 0), "<CORRUPTED>");
        assert_eq!(m.get_cell_text(0, 1), "");
        assert_eq!(m.get_cell_text(0, 2), "");
        assert_eq!(m.save_name_at(0), "bad");
        assert_eq!(m.del_name_at(0), "bad");
        assert_eq!(m.save_name_at(1), "");
        assert_eq!(m.get_cell_text(2, 1), "Good");
    }

    #[test]
    fn update_save_mode_active_adds_new_row() {
        let mut f = fake_with_saves();
        f.active = true;
        f.localized.insert("GameUI_SaveGame_New".into(), "LNew".into());
        f.localized.insert("GameUI_SaveGame_Current".into(), "LCurrent".into());
        f.localized.insert("GameUI_SaveGame_NewSavedGame".into(), "LNewSaved".into());
        let mut m = SavesListModel::new();
        let out = m.update(&mut f, true);
        assert_eq!(m.get_rows(), 4);
        assert_eq!(m.save_name_at(0), "LNew");
        assert_eq!(m.del_name_at(0), "");
        assert_eq!(m.get_cell_text(0, 0), "LCurrent");
        assert_eq!(m.get_cell_text(0, 1), "LNewSaved");
        assert_eq!(m.get_cell_text(0, 2), "LNew");
        assert_eq!(m.save_name_at(1), "new");
        assert!(!out.load_grayed);
        assert!(!out.save_grayed); // активна игра
        assert!(out.remove_grayed); // delName[0] пустой у новой строки
        assert_eq!(out.first_save_name.as_deref(), Some("LNew"));
    }

    #[test]
    fn update_save_mode_inactive_no_new_row() {
        let mut f = fake_with_saves();
        let mut m = SavesListModel::new();
        m.update(&mut f, true);
        assert_eq!(m.get_rows(), 3);
        assert_eq!(m.save_name_at(0), "new");
    }

    #[test]
    fn update_caps_at_ui_maxgames() {
        let mut f = Fake::new();
        for i in 0..(UI_MAXGAMES + 5) {
            let name = format!("save/f{i}.sav");
            f.add_save(&name, i as i32, SaveComment::from_fields("G", "d", "t", "e"));
        }
        let mut m = SavesListModel::new();
        m.update(&mut f, false);
        assert_eq!(m.get_rows(), UI_MAXGAMES);
    }

    #[test]
    fn update_truncates_long_comment_fields() {
        let long = "x".repeat(100);
        let mut f = Fake::new();
        f.add_save("save/a.sav", 1, SaveComment::from_fields(&long, "d", "t", "e"));
        let mut m = SavesListModel::new();
        m.update(&mut f, false);
        assert_eq!(m.get_cell_text(0, 1).len(), MAX_CELLSTRING - 1);
    }

    #[test]
    fn set_save_mode_toggles_banner_visibility_name() {
        let mut menu = MenuLoadGame::new();
        menu.set_save_mode(true);
        assert_eq!(menu.banner.picture, ART_BANNER_SAVE);
        assert!(menu.save.visible && !menu.load.visible);
        assert_eq!(menu.name, "CMenuSaveGame");
        assert!(menu.is_save_mode());
        menu.set_save_mode(false);
        assert_eq!(menu.banner.picture, ART_BANNER_LOAD);
        assert!(!menu.save.visible && menu.load.visible);
        assert_eq!(menu.name, "CMenuLoadGame");
    }

    #[test]
    fn init_layout_matches_original() {
        let mut f = Fake::new();
        let mut menu = MenuLoadGame::new();
        menu.init(&mut f);
        assert_eq!(menu.save.coord, (72, 230));
        assert_eq!(menu.load.coord, (72, 230));
        assert_eq!(menu.remove.coord, (72, 280));
        assert_eq!(menu.cancel.coord, (72, 330));
        assert_eq!(menu.save.picture, PC_SAVE_GAME);
        assert_eq!(menu.load.picture, PC_LOAD_GAME);
        assert_eq!(menu.remove.picture, PC_DELETE);
        assert_eq!(menu.cancel.picture, PC_CANCEL);
        assert_eq!(menu.saves_list.columns.len(), 3);
        assert_eq!(menu.saves_list.columns[0].width, 0.30);
        assert_eq!(menu.saves_list.columns[1].width, 0.55);
        assert_eq!(menu.saves_list.columns[2].width, 0.15);
        assert_eq!(menu.saves_list.rect, Rect::new(360, 230, -20, 465));
        assert_eq!(menu.saves_list.char_size, QM_SMALLFONT);
        assert!(menu.saves_list.has_model);
        assert_eq!(menu.level_shot.pos, Point::new(LEVELSHOT_X, LEVELSHOT_Y));
        assert_eq!(menu.level_shot.size, Size::new(LEVELSHOT_W, LEVELSHOT_H));
        assert_eq!(menu.level_shot.flags, QMF_INACTIVE);
        assert_eq!(menu.msg_box.message, "Delete this saved game?");
        assert!(menu.msg_box.linked);
        assert_eq!(
            menu.items,
            vec!["background", "banner", "load", "save", "remove", "cancel", "levelShot", "savesList"]
        );
    }

    #[test]
    fn update_game_save_mode_first_row() {
        let mut f = fake_with_saves();
        f.active = true;
        let mut menu = MenuLoadGame::new();
        menu.set_save_mode(true);
        menu.update_list(&mut f);
        menu.saves_list.set_current_index(0);
        menu.update_game();
        assert!(menu.remove.grayed);
        assert_eq!(menu.level_shot.name, None);
        menu.saves_list.set_current_index(1);
        menu.update_game();
        assert!(!menu.remove.grayed);
        assert_eq!(menu.level_shot.name.as_deref(), Some("new"));
    }

    #[test]
    fn load_game_sends_command_and_closes() {
        let mut f = fake_with_saves();
        let mut menu = MenuLoadGame::new();
        menu.update_list(&mut f);
        menu.saves_list.set_current_index(0);
        menu.show();
        f.log.clear();
        assert!(menu.load_game(&mut f));
        assert_eq!(f.log, vec!["stopbg", "cmd:false:\"load \\\"new\\\"\\n\"", "close"]);
        assert!(!menu.shown);
    }

    #[test]
    fn save_game_frees_bmp_before_save_command() {
        let mut f = fake_with_saves();
        let mut menu = MenuLoadGame::new();
        menu.update_list(&mut f);
        menu.saves_list.set_current_index(1);
        f.log.clear();
        assert!(menu.save_game(&mut f));
        assert_eq!(f.log, vec!["picfree:save/mid.bmp", "cmd:false:\"save \\\"mid\\\"\\n\"", "close"]);
    }

    #[test]
    fn delete_game_killsave_frees_and_refreshes() {
        let mut f = fake_with_saves();
        let mut menu = MenuLoadGame::new();
        menu.update_list(&mut f);
        menu.saves_list.set_current_index(2);
        // после удаления файл исчезает из списка движка
        f.files.retain(|x| x != "save/old.sav");
        f.log.clear();
        assert!(menu.delete_game(&mut f));
        assert_eq!(f.log[0], "cmd:true:\"killsave \\\"old\\\"\\n\"");
        assert_eq!(f.log[1], "picfree:save/old.bmp");
        assert_eq!(menu.saves_list_model.get_rows(), 2);
    }

    #[test]
    fn delete_new_save_row_is_noop() {
        let mut f = fake_with_saves();
        f.active = true;
        let mut menu = MenuLoadGame::new();
        menu.set_save_mode(true);
        menu.update_list(&mut f);
        menu.saves_list.set_current_index(0);
        f.log.clear();
        assert!(!menu.delete_game(&mut f));
        assert!(f.log.is_empty());
    }

    #[test]
    fn on_delete_entry_shows_msgbox() {
        let mut menu = MenuLoadGame::new();
        menu.on_delete_entry(3);
        assert!(menu.msg_box.shown);
        assert!(menu.saves_list_model.delete_prompt_requested);
    }

    #[test]
    fn preview_draw_cases() {
        // есть bmp -> обычная картинка
        let mut f = Fake::new();
        f.existing = vec!["save/foo.bmp".into()];
        let mut p = SavePreview::new();
        p.set_rect(LEVELSHOT_X, LEVELSHOT_Y, LEVELSHOT_W, LEVELSHOT_H);
        p.name = Some("foo".into());
        p.draw(&mut f);
        assert_eq!(f.log[0], format!("pic:save/foo.bmp:{QM_DRAWNORMAL:?}:0xffffffff"));
        assert!(f.log[1].starts_with("rect:"));

        // нет bmp -> фолбэк аддитивно
        let mut f = Fake::new();
        p.draw(&mut f);
        assert_eq!(f.log[0], format!("pic:{FALLBACK_SAVESHOT}:{QM_DRAWADDITIVE:?}:0xffffffff"));

        // нет имени -> фолбэк аддитивно
        let mut f = Fake::new();
        p.name = None;
        p.draw(&mut f);
        assert!(f.log[0].contains(FALLBACK_SAVESHOT));
        p.name = Some(String::new());
        let mut f = Fake::new();
        p.draw(&mut f);
        assert!(f.log[0].contains(FALLBACK_SAVESHOT));
    }

    #[test]
    fn precache_order_save_then_load() {
        let mut f = Fake::new();
        ui_load_game_precache(&mut f);
        assert_eq!(f.log, vec![format!("picload:{ART_BANNER_SAVE}"), format!("picload:{ART_BANNER_LOAD}")]);
    }

    #[test]
    fn entry_multiplayer_only_ignored_before_checkdll() {
        let mut f = fake_with_saves();
        f.gamemode = GAME_MULTIPLAYER_ONLY;
        let mut menu = MenuLoadGame::new();
        assert!(!ui_load_game_menu(&mut menu, &mut f));
        assert!(!menu.shown);
        assert_eq!(f.gamemode_calls, 1);
        assert!(!f.log.contains(&"checkdll".to_owned()));
    }

    #[test]
    fn entry_no_game_dll_ignored() {
        let mut f = fake_with_saves();
        f.check_dll = false;
        let mut menu = MenuLoadGame::new();
        assert!(!ui_save_game_menu(&mut menu, &mut f));
        assert!(!menu.shown);
        assert_eq!(menu.saves_list_model.get_rows(), 0);
    }

    #[test]
    fn entry_ok_shows_sets_mode_updates() {
        let mut f = fake_with_saves();
        f.active = true;
        let mut menu = MenuLoadGame::new();
        assert!(ui_save_game_menu(&mut menu, &mut f));
        assert!(menu.shown && menu.is_save_mode());
        assert_eq!(menu.saves_list_model.get_rows(), 4); // + строка нового сейва
        assert_eq!(menu.level_shot.name.as_deref(), Some("GameUI_SaveGame_New"));
        assert!(!menu.load.grayed);
    }

    #[test]
    fn load_entry_load_mode() {
        let mut f = fake_with_saves();
        let mut menu = MenuLoadGame::new();
        assert!(ui_load_game_menu(&mut menu, &mut f));
        assert!(menu.shown && !menu.is_save_mode());
        assert_eq!(menu.level_shot.name.as_deref(), Some("new"));
    }

    #[test]
    fn registrations_and_cancel_hide() {
        assert_eq!(MENU_REGISTRATIONS[0].name, "menu_loadgame");
        assert!(MENU_REGISTRATIONS[0].has_precache);
        assert_eq!(MENU_REGISTRATIONS[1].name, "menu_savegame");
        assert!(!MENU_REGISTRATIONS[1].has_precache);
        let mut menu = MenuLoadGame::new();
        menu.show();
        menu.cancel();
        assert!(!menu.shown);
    }

    #[test]
    fn null_backend_smoke() {
        let mut b = NullLoadGameBackend;
        let mut menu = MenuLoadGame::new();
        menu.init(&mut b);
        assert!(ui_load_game_menu(&mut menu, &mut b));
        assert_eq!(menu.saves_list_model.get_rows(), 0);
        assert!(menu.load.grayed && menu.save.grayed && menu.remove.grayed);
        menu.level_shot.draw(&mut b);
    }

    // ---- REALIZATION: FsLoadGameBackend поверх std::fs ----

    struct MinimalBackend;
    impl LoadGameBackend for MinimalBackend {}

    #[test]
    fn trait_defaults_are_neutral_no_panic() {
        let mut b = MinimalBackend;
        assert!(b.get_files_list("save/*.sav", true).is_empty());
        assert_eq!(b.compare_file_time("save/a.sav", "save/b.sav"), 0);
        let (ok, comment) = b.get_save_comment("save/a.sav");
        assert!(!ok && !comment.first_byte_nonzero());
        assert_eq!(b.localize("GameUI_Load"), "GameUI_Load");
        assert!(!b.cl_is_active() && !b.file_exists("save/x.bmp") && !b.check_game_dll());
        assert_eq!(b.gamemode(), GAME_NORMAL);
        // движковые хуки — no-op, без паник
        b.draw_pic(Point::new(0, 0), Size::new(1, 1), 0, "x", QM_DRAWNORMAL);
        b.draw_rectangle(Point::new(0, 0), Size::new(1, 1), 0);
        b.client_cmd(false, "load \"x\"\n");
        b.stop_background_track();
        b.pic_free("save/x.bmp");
        b.pic_load(ART_BANNER_LOAD);
        b.close_menu();
    }

    fn temp_game_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("w3b189-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("save")).unwrap();
        dir
    }

    fn set_mtime(path: &std::path::Path, secs_since_epoch: u64) {
        let f = std::fs::OpenOptions::new().write(true).open(path).unwrap();
        let t = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(secs_since_epoch);
        f.set_times(std::fs::FileTimes::new().set_modified(t)).unwrap();
    }

    /// Сборка байтов сейва по формату писателя HLSDK `CSave::WriteFields`:
    /// блок GameHeader = `[i16 size=4][i16 token][i32 actualCount]`, далее
    /// записи полей `[i16 fieldSize][i16 token][data]` полными размерами
    /// (mapName 32, comment 80 байт, с NUL-паддингом; пустые поля writer
    /// пропускает и в actualCount не учитывает). Индексы токенов в таблице
    /// — по позиции в массиве билдера (читатель смотрит только значения).
    fn save_bytes(map: Option<&str>, desc: Option<&str>, version: i32, header: u32, gh_token: &str) -> Vec<u8> {
        let tokens = [gh_token, "comment", "mapName"];
        let mut table: Vec<u8> = Vec::new();
        for t in tokens {
            table.extend_from_slice(t.as_bytes());
            table.push(0);
        }
        let mut records: Vec<u8> = Vec::new();
        let mut count: i32 = 0;
        let push_field = |records: &mut Vec<u8>, token_idx: i16, data: &[u8], full: usize| {
            records.extend_from_slice(&(full as i16).to_le_bytes());
            records.extend_from_slice(&token_idx.to_le_bytes());
            let mut padded = data.to_vec();
            padded.resize(full, 0);
            records.extend_from_slice(&padded);
        };
        if let Some(m) = map.filter(|s| !s.is_empty()) {
            push_field(&mut records, 2, m.as_bytes(), 32);
            count += 1;
        }
        if let Some(d) = desc.filter(|s| !s.is_empty()) {
            push_field(&mut records, 1, d.as_bytes(), 80);
            count += 1;
        }
        let mut block: Vec<u8> = Vec::new();
        block.extend_from_slice(&4i16.to_le_bytes()); // WriteInt(fieldcount,1): размер int
        block.extend_from_slice(&0i16.to_le_bytes()); // token "GameHeader"
        block.extend_from_slice(&count.to_le_bytes());
        block.extend_from_slice(&records);
        let mut out: Vec<u8> = Vec::new();
        out.extend_from_slice(&header.to_le_bytes());
        out.extend_from_slice(&version.to_le_bytes());
        out.extend_from_slice(&(block.len() as i32).to_le_bytes());
        out.extend_from_slice(&(tokens.len() as i32).to_le_bytes());
        out.extend_from_slice(&(table.len() as i32).to_le_bytes());
        out.extend_from_slice(&table);
        out.extend_from_slice(&block);
        out
    }

    fn good_save(map: &str, desc: &str) -> Vec<u8> {
        save_bytes(Some(map), Some(desc), SAVEGAME_VERSION, SAVEGAME_HEADER, "GameHeader")
    }

    #[test]
    fn fs_list_compare_exists_over_real_files() {
        let dir = temp_game_dir("list");
        std::fs::write(dir.join("save/alpha.sav"), good_save("alpha_map", "Alpha desc")).unwrap();
        std::fs::write(dir.join("save/beta.sav"), good_save("beta_map", "Beta desc")).unwrap();
        std::fs::write(dir.join("save/skip.txt"), b"x").unwrap();
        std::fs::write(dir.join("save/shot.bmp"), b"BM").unwrap();
        set_mtime(&dir.join("save/alpha.sav"), 1_700_000_100);
        set_mtime(&dir.join("save/beta.sav"), 1_700_000_200);

        let mut b = FsLoadGameBackend::new(&dir);
        assert_eq!(
            b.get_files_list("save/*.sav", true),
            vec!["save/alpha.sav".to_owned(), "save/beta.sav".to_owned()]
        );
        assert_eq!(b.compare_file_time("save/alpha.sav", "save/beta.sav"), -1);
        assert_eq!(b.compare_file_time("save/beta.sav", "save/alpha.sav"), 1);
        assert_eq!(b.compare_file_time("save/alpha.sav", "save/alpha.sav"), 0);
        assert_eq!(b.compare_file_time("save/alpha.sav", "save/missing.sav"), 0);
        assert!(b.file_exists("save/shot.bmp"));
        assert!(!b.file_exists("save/nope.bmp"));
        assert!(b.file_exists(dir.join("save/shot.bmp").to_str().unwrap()));

        // модель поверх реального листинга: новее (beta) сверху
        let mut m = SavesListModel::new();
        m.update(&mut b, false);
        assert_eq!(m.get_rows(), 2);
        assert_eq!(m.save_name_at(0), "beta");
        assert_eq!(m.get_cell_text(0, 1), "Beta desc");
        assert_eq!(m.save_name_at(1), "alpha");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fs_comment_fields_offsets_and_gametime_tail() {
        let dir = temp_game_dir("comment");
        // desc длиннее CS_SIZE: хвост после 64 байт — игровое время (поле 3)
        let desc = format!("{}:{}", "A".repeat(10), "B".repeat(60));
        std::fs::write(dir.join("save/alpha.sav"), good_save("alpha_map", &desc)).unwrap();
        set_mtime(&dir.join("save/alpha.sav"), 1_700_000_000);

        let mut b = FsLoadGameBackend::new(&dir);
        let (ok, comment) = b.get_save_comment("save/alpha.sav");
        assert!(ok);
        assert_eq!(comment.field(0), desc[..CS_SIZE - 1].to_owned());
        assert_eq!(comment.field(CS_SIZE + CS_TIME * 2), "BBBBBBB"); // desc[64..]: 71-64=7
        let date = comment.field(CS_SIZE);
        let time = comment.field(CS_SIZE + CS_TIME);
        assert_eq!(date.len(), 10); // "%b%d %Y"
        assert_eq!(time.len(), 5); // "%H:%M"
        assert_eq!(&time[2..3], ":");

        let mut m = SavesListModel::new();
        m.update(&mut b, false);
        assert_eq!(m.get_cell_text(0, 1), desc[..CS_SIZE - 1].to_owned());
        assert_eq!(m.get_cell_text(0, 2), "BBBBBBB");
        assert_eq!(m.get_cell_text(0, 0).len(), 10 + 1 + 5); // "date time"
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fs_parse_save_comment_variants() {
        let t0 = Some(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000));
        let parse = |bytes: &[u8], name: &str| parse_save_comment(bytes, name, t0);

        let (ok, c) = parse(&save_bytes(Some("m"), Some("d"), SAVEGAME_VERSION, 0xDEAD_BEEF, "GameHeader"), "save/x.sav");
        assert!(!ok && c.field(0) == "<corrupted>");
        let (ok, c) = parse(&save_bytes(Some("m"), Some("d"), SAVE_GOLD_SOURCE_VERSION, SAVEGAME_HEADER, "GameHeader"), "save/x.sav");
        assert!(!ok && c.field(0) == "Gold Source <unsupported>");
        let (ok, c) = parse(&save_bytes(Some("m"), Some("d"), SAVEGAME_VERSION - 1, SAVEGAME_HEADER, "GameHeader"), "save/x.sav");
        assert!(!ok && c.field(0) == "<old version>");
        let (ok, c) = parse(&save_bytes(Some("m"), Some("d"), SAVEGAME_VERSION + 1, SAVEGAME_HEADER, "GameHeader"), "save/x.sav");
        assert!(!ok && c.field(0) == "<unknown version>");
        let (ok, c) = parse(&save_bytes(Some("m"), Some("d"), SAVEGAME_VERSION, SAVEGAME_HEADER, "Other"), "save/x.sav");
        assert!(!ok && c.field(0) == "<missing GameHeader>");
        // нет mapName+comment -> "<unknown version>" (хвост SV_GetComment)
        let (ok, c) = parse(&save_bytes(None, None, SAVEGAME_VERSION, SAVEGAME_HEADER, "GameHeader"), "save/x.sav");
        assert!(!ok && c.field(0) == "<unknown version>");
        let (ok, c) = parse(&save_bytes(Some("m"), None, SAVEGAME_VERSION, SAVEGAME_HEADER, "GameHeader"), "save/x.sav");
        assert!(!ok && c.field(0) == "<unknown version>");
        // усечённый файл
        let mut trunc = good_save("m", "d");
        trunc.truncate(24);
        let (ok, c) = parse(&trunc, "save/x.sav");
        assert!(!ok && c.field(0) == "<corrupted>");
        // префиксы quick/autosave в имени поля
        let (ok, c) = parse(&good_save("m", "run"), "save/quick.sav");
        assert!(ok && c.field(0).starts_with("[quick]run"));
        let (ok, c) = parse(&good_save("m", "run"), "save/autosave1.sav");
        assert!(ok && c.field(0).starts_with("[autosave]run"));
        // отсутствующий файл через бэкенд: (false, пустой) как Q_strncpy("")
        let dir = temp_game_dir("missing");
        let mut b = FsLoadGameBackend::new(&dir);
        let (ok, c) = b.get_save_comment("save/ghost.sav");
        assert!(!ok && !c.first_byte_nonzero());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fs_menu_flow_load_save_delete_over_real_files() {
        let dir = temp_game_dir("flow");
        std::fs::write(dir.join("save/alpha.sav"), good_save("m1", "Alpha")).unwrap();
        std::fs::write(dir.join("save/beta.sav"), good_save("m2", "Beta")).unwrap();
        set_mtime(&dir.join("save/alpha.sav"), 1_700_000_100);
        set_mtime(&dir.join("save/beta.sav"), 1_700_000_200);

        let mut b = FsLoadGameBackend::new(&dir);
        b.client_active = true;

        // save-меню: строка нового сейва + 2 реальных
        let mut menu = MenuLoadGame::new();
        assert!(ui_save_game_menu(&mut menu, &mut b));
        assert!(menu.shown && menu.is_save_mode());
        assert_eq!(menu.saves_list_model.get_rows(), 3);
        assert_eq!(menu.level_shot.name.as_deref(), Some("GameUI_SaveGame_New"));

        // save_game по строке beta (индекс 1): PIC_Free bmp -> save -> close
        menu.saves_list.set_current_index(1);
        assert!(menu.save_game(&mut b));
        assert_eq!(b.freed_pics, vec!["save/beta.bmp".to_owned()]);
        assert_eq!(b.commands, vec![(false, "save \"beta\"\n".to_owned())]);
        assert_eq!(b.close_count, 1);

        // load-меню: beta сверху (новее); load_game -> stopbg, load, close
        let mut menu = MenuLoadGame::new();
        assert!(ui_load_game_menu(&mut menu, &mut b));
        assert_eq!(menu.level_shot.name.as_deref(), Some("beta"));
        assert!(menu.load_game(&mut b));
        assert_eq!(b.stop_bg_count, 1);
        assert_eq!(b.commands.last().unwrap(), &(false, "load \"beta\"\n".to_owned()));
        assert_eq!(b.close_count, 2);

        // delete_game: killsave immediate + PIC_Free; файл бэкенд не трогает
        // (удаление — работа движкового killsave), список перечитывается
        assert!(menu.delete_game(&mut b));
        assert_eq!(b.commands.last().unwrap(), &(true, "killsave \"beta\"\n".to_owned()));
        assert_eq!(b.freed_pics.last().unwrap(), "save/beta.bmp");
        assert_eq!(menu.saves_list_model.get_rows(), 2);
        assert!(dir.join("save/beta.sav").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fs_preview_checks_real_bmp_and_records_draws() {
        let dir = temp_game_dir("preview");
        std::fs::write(dir.join("save/foo.bmp"), b"BM").unwrap();
        let mut b = FsLoadGameBackend::new(&dir);

        let mut p = SavePreview::new();
        p.name = Some("foo".to_owned());
        p.draw(&mut b);
        assert_eq!(b.draws, vec!["pic:save/foo.bmp:QM_DRAWNORMAL".to_owned(), "rect".to_owned()]);

        b.draws.clear();
        p.name = Some("bar".to_owned()); // bmp нет -> фолбэк
        p.draw(&mut b);
        assert_eq!(b.draws[0], format!("pic:{FALLBACK_SAVESHOT}:QM_DRAWADDITIVE"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fs_list_edge_patterns_and_glob() {
        assert!(glob_match("*.sav", "A.SAV")); // case-insensitive
        assert!(glob_match("*.sav", "a.sav"));
        assert!(!glob_match("*.sav", "a.sav.bak"));
        assert!(glob_match("a?c", "abc"));
        assert!(!glob_match("a?c", "ac"));
        assert!(glob_match("*", "anything"));
        assert!(!glob_match("*.sav", "sav"));

        let dir = temp_game_dir("edge");
        std::fs::write(dir.join("root.sav"), good_save("m", "d")).unwrap();
        let mut b = FsLoadGameBackend::new(&dir);
        // без каталога в паттерне — корень gamedir
        assert_eq!(b.get_files_list("*.sav", true), vec!["root.sav".to_owned()]);
        // ведущая пунктуация — FS_Search reject
        assert!(b.get_files_list("/save/*.sav", true).is_empty());
        // нет каталога save/*.sav при пустом дереве — пусто, без паники
        let empty = temp_game_dir("empty");
        let mut b2 = FsLoadGameBackend::new(&empty);
        assert!(b2.get_files_list("save/*.sav", true).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&empty);
    }

    #[test]
    fn fs_resolve_and_localize_map() {
        let root = std::path::Path::new("/game/valve");
        assert_eq!(fs_resolve(root, "save/a.sav"), std::path::PathBuf::from("/game/valve/save/a.sav"));
        assert_eq!(fs_resolve(root, "/abs/a.sav"), std::path::PathBuf::from("/abs/a.sav"));

        let mut b = FsLoadGameBackend::new(root);
        b.translations.insert("GameUI_Load".to_owned(), "Загрузить".to_owned());
        assert_eq!(b.localize("GameUI_Load"), "Загрузить");
        assert_eq!(b.localize("GameUI_Save"), "GameUI_Save"); // нет ключа — ключ как есть
        assert!(!b.has_game_dll == false); // дефолт бэкенда: DLL есть
        assert_eq!(b.gamemode(), GAME_NORMAL);
    }
}
