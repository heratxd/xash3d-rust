//! Порт `xash3d/mainui/menus/CustomGame.cpp` (208 строк) — меню
//! «Custom Game»: список модов с кнопками Activate / Visit web site / Done.
//!
//! Оригинал целиком:
//! - `CMenuModListModel` (cpp 33-49): 4 колонки, строки = `m_iNumItems`,
//!   ячейка = `modsDescription[line][column]`; хранилище
//!   `modsDir[512][64]`, `modsWebSites[512][256]`,
//!   `modsDescription[512][5][32]` (колонок хранится 5, используется 4).
//! - `CMenuCustomGame::ChangeGame` (74-79): `sprintf(cmd, "game %s\n", extra)`,
//!   `ClientCmd(FALSE, cmd)`.
//! - `Go2Site` (81-86): `if (url[0]) ShellExecute(url, NULL, false)`.
//! - `UpdateExtras` (88-99): по текущему индексу таблицы — `load.pExtra = modsDir[i]`,
//!   `load` серый, если этот мод уже текущий (`stricmp` с
//!   `gMenu.m_gameinfo.gamefolder`); `go2url.pExtra = modsWebSites[i]`,
//!   серый при пустом URL; `msgBox.onPositive.pExtra = modsDir[i]`.
//! - `CMenuModListModel::Update` (106-137): `EngFuncs::GetGamesList`, на каждый
//!   мод `Q_strncpy` в dir/website/type/version/size; заголовок при
//!   `ColorStrlen(title) > 31` копируется с размером `32-4=28` и в
//!   `[28..30]` ставятся точки (см. баг ниже); размер — только если
//!   `size[0] && atoi(size) != 0`, иначе `"0.0 Mb"`.
//! - `_Init` (144-183): баннер `gfx/shell/head_custom`; background, banner,
//!   кнопки Activate (`PC_ACTIVATE`, `ChangeGame`; плюс
//!   `onReleasedClActive = msgBox.MakeOpenEvent()`), Visit web site
//!   (`PC_VISIT_WEB_SITE`, `Go2Site`), Done (`PC_DONE`, `Hide`); таблица:
//!   `onChanged = UpdateExtras`, колонки `GameUI_Type/.20`, `Name/.50`,
//!   `Ver/.15`, `Size/.15`, `SetModel` (зовёт `Update`), `SetRect(360,230,-20,465)`;
//!   msgBox `"Leave current game?"`, `onPositive = ChangeGame`, `Link(this)`;
//!   затем поиск текущего мода в списке: `SetCurrentIndex` + `onChanged`.
//! - `UI_CustomGame_Precache` (190-193): `PIC_Load(ART_BANNER)`.
//! - `UI_CustomGame_Menu` (200-207): если `host_allow_changegame == 0` — ранний
//!   выход, иначе `Show()`. Регистрация `ADD_MENU(menu_customgame, …)` (208),
//!   статический экземпляр `uiCustomGame` (72).
//!
//! Известные баги оригинала, воспроизведённые как observable behavior:
//! - `ColorStrlen` (Utils.cpp:120-146) инкрементит указатель ДО
//!   `UtfProcessChar(*p)`, т.е. кормит автомат байтом СО СЛЕДУЮЩЕЙ позиции;
//!   для валидного UTF-8 результат = `visible_chars - 1` (пропуск пар
//!   `^<digit>`). Порог `> 31` срабатывает с 33 видимых символов, а
//!   32-символьный заголовок молча обрезается `Q_strncpy(...,32)` до 31.
//! - Ветка обрезки: `Q_strncpy(dst, title, 28)` кладёт NUL в `dst[27]`, точки
//!   пишутся в `[28..30]` УЖЕ ПОСЛЕ него — как C-строка виден только
//!   27-символьный префикс без точек. В порте сырые байты ячеек сохранены,
//!   поэтому точки лежат в буфере ровно как в C++, но `get_cell_text` их не видит.
//!
//! Движковые зависимости вынесены в локальный трейт [`CustomGameEngine`]
//! (dedup: `EngFuncs` + `gMenu.m_gameinfo.gamefolder` + `L()`-локализация) и
//! минимальные типы с пометкой `dedup` — при сборке всего mainui они
//! схлопнутся с настоящими `CMenuFramework`/`CMenuTable`/
//! `CMenuYesNoMessageBox`/`CMenuPicButton`/`GAMEINFO`. Наследование C++
//! заменено композицией: [`MenuCustomGame`] владеет полями framework,
//! кнопок, msgbox'а, таблицы и модели.
//!
//! Отличия от C++ (все — безопасные замены UB/крашей, observable-строки те же):
//! - число модов клампится к [`MAX_MODS`] (в C++ `numGames > 512` — переполнение
//!   статических массивов);
//! - `GetCellText`/`UpdateExtras` вне диапазона возвращают пустую строку /
//!   ничего не делают (в C++ — UB);
//! - `pExtra = NULL` не крашит: `None` трактуется как пустая строка в
//!   `ChangeGame` и как no-op в `Go2Site`;
//! - `pExtra` указатели на элементы массивов модели заменены клонами
//!   `String` на момент `UpdateExtras` (в C++ алиас живой: `Update` между
//!   постановкой и вызовом колбэка поменял бы строку);
//! - C-строки из байтовых буферов отдаются `String::from_utf8_lossy`
//!   (байтовая обрезка `Q_strncpy` может разрезать UTF-8 ровно как в C++);
//! - `sprintf` в `char cmd[128]` заменён обрезкой до 127 символов.

use std::sync::{Mutex, OnceLock};

// ---------------------------------------------------------------------
// Константы оригинала
// ---------------------------------------------------------------------

/// `ART_BANNER` (cpp 29).
pub const ART_BANNER: &str = "gfx/shell/head_custom";
/// `MAX_MODS` — engine limit (cpp 31).
pub const MAX_MODS: usize = 512;
/// Размер ячейки `modsDir[i][64]` (cpp 44).
pub const MOD_DIR_SIZE: usize = 64;
/// Размер ячейки `modsWebSites[i][256]` (cpp 45).
pub const MOD_WEBSITE_SIZE: usize = 256;
/// Размер ячейки `modsDescription[i][c][32]` (cpp 46).
pub const MOD_DESCRIPTION_SIZE: usize = 32;
/// Колонок хранится в массиве: `modsDescription[MAX_MODS][5][32]` (cpp 46),
/// хотя [`MenuModListModel::get_columns`] = 4.
pub const MOD_DESCRIPTION_COLS_STORAGE: usize = 5;
/// Порог обрезки заголовка: `ColorStrlen(title) > 31` (cpp 120, комм. NAME_LENGTH).
pub const TITLE_COLORSTRLEN_LIMIT: i32 = 31;
/// Размер копии в ветке обрезки: `32 - 4` (cpp 122).
pub const TITLE_TRUNC_COPY_SIZE: usize = 28;
/// Фолбэк размера мода (cpp 133).
pub const DEFAULT_SIZE_TEXT: &str = "0.0 Mb";
/// Буфер команды в `ChangeGame`: `char cmd[128]` (cpp 76).
pub const GAME_CMD_BUFFER_SIZE: usize = 128;
/// Cvar-гейт в `UI_CustomGame_Menu` (cpp 203).
pub const HOST_ALLOW_CHANGEGAME_CVAR: &str = "host_allow_changegame";
/// Имя окна: `CMenuFramework("CMenuCustomGame")` (cpp 54).
pub const MENU_NAME: &str = "CMenuCustomGame";
/// Имя регистрации `ADD_MENU(menu_customgame, …)` (cpp 208).
pub const ADD_MENU_NAME: &str = "menu_customgame";
/// Rect таблицы: `SetRect(360, 230, -20, 465)` (cpp 165).
pub const TABLE_RECT: (i32, i32, i32, i32) = (360, 230, -20, 465);
/// Колонки таблицы (cpp 160-163): `(num, ключ L(...), ширина)`.
pub const TABLE_COLUMN_KEYS: [(i32, &str, f32); 4] = [
    (0, "GameUI_Type", 0.20),
    (1, "Name", 0.50),
    (2, "Ver", 0.15),
    (3, "Size", 0.15),
];
/// Кнопки msgbox'а/меню (cpp 150-157): ключи `L(...)` как в оригинале.
pub const ACTIVATE_KEY: &str = "Activate";
pub const ACTIVATE_STATUS_KEY: &str = "Activate selected custom game";
pub const VISIT_WEB_SITE_KEY: &str = "Visit web site";
pub const VISIT_WEB_SITE_STATUS_KEY: &str = "Visit the web site of game developers";
pub const DONE_KEY: &str = "Done";
pub const DONE_STATUS_KEY: &str = "Return to main menu";
/// Текст подтверждения (cpp 167).
pub const LEAVE_MESSAGE_KEY: &str = "Leave current game?";

/// `PC_DONE = 19` (BtnsBMPTable.h:40) — dedup.
pub const PC_DONE: i32 = 19;
/// `PC_ACTIVATE = 63` (BtnsBMPTable.h:84) — dedup.
pub const PC_ACTIVATE: i32 = 63;
/// `PC_VISIT_WEB_SITE = 65` (BtnsBMPTable.h:86) — dedup.
pub const PC_VISIT_WEB_SITE: i32 = 65;

/// `QMF_GRAYED = BIT(1)` (Primitive.h:54) — dedup.
pub const QMF_GRAYED: u32 = 1 << 1;
/// `QMF_DROPSHADOW = BIT(4)` (Primitive.h:56) — dedup; ставится ctor'ом
/// `CMenuPicButton` (PicButton.cpp:31-55, см. B155).
pub const QMF_DROPSHADOW: u32 = 1 << 4;
/// `MAX_TABLE_COLUMNS` (Table.h:23) — dedup.
pub const MAX_TABLE_COLUMNS: usize = 16;

// ---------------------------------------------------------------------
// Минимальные типы (dedup)
// ---------------------------------------------------------------------

/// dedup: `GAMEINFO` (gameinfo.h:29-47) — поля, нужные этому файлу, плюс
/// остальные поля структуры как есть. Фиксированные char-массивы C++
/// заменены `String`; обрезка к размерам C-ячеек происходит в
/// [`MenuModListModel::update`] (и должна была — на границе движка).
/// `type` из C++ — [`GameInfo::mod_type`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GameInfo {
    pub gamefolder: String,
    pub startmap: String,
    pub trainmap: String,
    pub title: String,
    pub version: String,
    pub flags: i16,
    pub game_url: String,
    pub update_url: String,
    pub mod_type: String,
    pub date: String,
    pub size: String,
    pub gamemode: i32,
}
pub type GAMEINFO = GameInfo;

/// dedup: `EngFuncs::*` + `gMenu.m_gameinfo.gamefolder` + `L()`, нужные
/// этому файлу. Реальный `EngFuncs` при интеграции заменит его (NEEDS).
pub trait CustomGameEngine {
    /// `EngFuncs::GetGamesList(&numGames)` (menu_int.h:141).
    fn get_games_list(&mut self) -> Vec<GameInfo>;
    /// `EngFuncs::ClientCmd(FALSE, cmd)` (cpp 78) — `immediate=false`.
    fn client_cmd(&mut self, immediate: bool, cmd: &str);
    /// `EngFuncs::ShellExecute(url, NULL, false)` (cpp 85).
    fn shell_execute(&mut self, url: &str);
    /// `EngFuncs::PIC_Load(path)` (cpp 192).
    fn pic_load(&mut self, path: &str);
    /// `EngFuncs::GetCvarFloat(name)` (cpp 203).
    fn get_cvar_float(&self, name: &str) -> f32;
    /// `gMenu.m_gameinfo.gamefolder` (cpp 93, 175).
    fn current_gamefolder(&self) -> String;
    /// `L(s)` — локализация (Utils.h:146); нет перевода — сам ключ.
    fn localize(&self, s: &str) -> String;
}

/// dedup: `CMenuBaseModel` (BaseModel.h:30-53) в объёме, нужном таблице.
/// `sort` по умолчанию `false` — как в базе (BaseModel.h:52).
pub trait BaseModelOps {
    fn model_update(&mut self, eng: &mut dyn CustomGameEngine);
    fn get_columns(&self) -> i32;
    fn get_rows(&self) -> i32;
    /// `GetCellText(line, column)` — в C++ `const char*`, здесь `String`
    /// (копия C-строки ячейки до первого NUL).
    fn get_cell_text(&self, line: i32, column: i32) -> String;
    fn sort(&self, _column: i32, _ascend: bool) -> bool {
        false
    }
}

/// Макрос `bound(min, num, max)` (Primitive.h:29) для `i32` — dedup.
pub fn bound_i32(min: i32, num: i32, max: i32) -> i32 {
    if num >= min {
        if num < max {
            num
        } else {
            max
        }
    } else {
        min
    }
}

// ---------------------------------------------------------------------
// Хелперы Utils.h/Utils.cpp (dedup, но поведение нужно этому файлу)
// ---------------------------------------------------------------------

/// Кусок строки до первого NUL — C-строка в `&str` (cpp-строки
/// `games[]`/`gMenu` NUL-терминированы по построению).
fn c_bytes(s: &str) -> &[u8] {
    let b = s.as_bytes();
    match b.iter().position(|&c| c == 0) {
        Some(i) => &b[..i],
        None => b,
    }
}

/// `stricmp` (CRT) — dedup: ASCII-fold `a-z`, байтовое сравнение
/// C-строк до первого NUL. Возвращает `<0/0/>0` как C.
pub fn stricmp(s1: &str, s2: &str) -> i32 {
    let a = c_bytes(s1);
    let b = c_bytes(s2);
    let fold = |c: u8| -> u8 {
        if (b'a'..=b'z').contains(&c) {
            c - (b'a' - b'A')
        } else {
            c
        }
    };
    let n = a.len().min(b.len());
    for i in 0..n {
        let (x, y) = (fold(a[i]), fold(b[i]));
        if x != y {
            return if x < y { -1 } else { 1 };
        }
    }
    match a.len().cmp(&b.len()) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

/// `atoi` (CRT) — dedup: ведущие пробелы ASCII, знак, цифры до первого
/// нецифрового; нет цифр — 0. Переполнение в C — UB, здесь кламп к `i32`.
pub fn c_atoi(s: &str) -> i32 {
    let b = c_bytes(s);
    let mut i = 0;
    while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
        i += 1;
    }
    let mut neg = false;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
        neg = b[i] == b'-';
        i += 1;
    }
    let mut val: i64 = 0;
    let mut any = false;
    while i < b.len() && b[i].is_ascii_digit() {
        any = true;
        val = (val.saturating_mul(10)).saturating_add((b[i] - b'0') as i64);
        if val > (i32::MAX as i64) + 1 {
            val = (i32::MAX as i64) + 1;
        }
        i += 1;
    }
    if !any {
        return 0;
    }
    let v = if neg { -val } else { val };
    v.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// `Q_strncpy(dst, src, size)` (Utils.h:153-180) — dedup: копирует байты
/// `src` (до первого NUL) в `dst`, не более `size-1`, кладёт NUL.
/// При `size > dst.len()` копирует не более буфера (в C++ это было бы
/// переполнением; вызывающие передают корректные размеры). Хвост буфера
/// зануляется для детерминизма — как C-строка невидимо (в оригинале
/// после NUL остаются старые байты).
pub fn q_strncpy_n(dst: &mut [u8], src: &str, size: usize) {
    if dst.is_empty() || size == 0 {
        return;
    }
    let n = size.min(dst.len());
    let s = c_bytes(src);
    let copy = s.len().min(n - 1);
    dst.fill(0);
    dst[..copy].copy_from_slice(&s[..copy]);
    dst[copy] = 0;
}

/// `Q_strncpy` с размером буфера назначения.
pub fn q_strncpy(dst: &mut [u8], src: &str) {
    let n = dst.len();
    q_strncpy_n(dst, src, n);
}

/// Байты буфера до первого NUL как строка (C-семантика `char*`).
fn cstr_lossy(buf: &[u8]) -> String {
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).into_owned()
}

/// `IsColorString(p)` (Utils.h:195) — dedup: `^` + цифра `0..=9`.
fn is_color_string_at(b: &[u8], i: usize) -> bool {
    i + 1 < b.len() && b[i] == b'^' && b[i + 1].is_ascii_digit()
}

/// Автомат `Con_UtfProcessCharForce` (console.c:525-596) в объёме
/// «вернул ненулевое» — dedup. Возвращает `true`, если вход завершил
/// символ (ASCII — сам байт; кодпоинт в cp1251/cp1252-ветках не бывает
/// нулевым для валидного UTF-8, иначе возвращается `'?'`).
#[derive(Default)]
struct UtfProcess {
    m: i32,
    k: i32,
    uc: u32,
}
impl UtfProcess {
    fn reset(&mut self) {
        self.m = -1;
        self.k = 0;
        self.uc = 0;
    }
    fn process(&mut self, inp: u8) -> bool {
        if inp == 0 {
            self.reset();
            return false;
        }
        if self.m == -1 {
            self.uc = 0;
            if inp >= 0xF8 {
                return false;
            } else if inp >= 0xF0 {
                self.uc = (inp & 0x07) as u32;
                self.m = 3;
            } else if inp >= 0xE0 {
                self.uc = (inp & 0x0F) as u32;
                self.m = 2;
            } else if inp >= 0xC0 {
                self.uc = (inp & 0x1F) as u32;
                self.m = 1;
            } else if inp <= 0x7F {
                return true; // ascii, байт ненулевой
            }
            self.k = 0;
            return false;
        }
        if self.k <= self.m {
            self.uc <<= 6;
            self.uc += (inp & 0x3F) as u32;
            self.k += 1;
        }
        if inp > 0xBF || self.m < 0 {
            self.m = -1;
            return false;
        }
        if self.k == self.m {
            self.k = -1;
            self.m = -1;
            return true;
        }
        false
    }
}

/// `ColorStrlen` (Utils.cpp:120-146) — dedup, включая сдвиг-байт-баг:
/// указатель инкрементируется ДО `UtfProcessChar(*p)`, поэтому автомат
/// получает поток байтов со сдвигом на одну позицию (первый видимый
/// байт не кормится, последний кормит NUL). Для валидного UTF-8
/// итог = `visible_chars - 1`, пары `^<digit>` пропускаются целиком.
pub fn color_strlen(s: &str) -> i32 {
    let b = c_bytes(s);
    let mut utf = UtfProcess::default();
    utf.process(0);
    let mut len: i32 = 0;
    let mut i = 0usize;
    while i < b.len() {
        if is_color_string_at(b, i) {
            i += 2;
            continue;
        }
        i += 1;
        let fed = if i < b.len() { b[i] } else { 0 };
        if utf.process(fed) {
            len += 1;
        }
    }
    utf.process(0);
    len
}

// ---------------------------------------------------------------------
// CMenuModListModel (cpp 33-49, 106-137)
// ---------------------------------------------------------------------

/// `CMenuModListModel : CMenuBaseModel` (cpp 33-49). Массивы как в C++,
/// но на куче (`Box`) — суммарно ~245 КБ, на стеке лежать не должны.
/// До первого `Update` — нули (в C++ `static uiCustomGame` тоже
/// zero-initialized).
pub struct MenuModListModel {
    pub mods_dir: Box<[[u8; MOD_DIR_SIZE]; MAX_MODS]>,
    pub mods_website_sites: Box<[[u8; MOD_WEBSITE_SIZE]; MAX_MODS]>,
    pub mods_description:
        Box<[[[u8; MOD_DESCRIPTION_SIZE]; MOD_DESCRIPTION_COLS_STORAGE]; MAX_MODS]>,
    /// `m_iNumItems` (cpp 48; в оригинале неинициализирован до `Update` —
    ///64-битный статик даёт 0, здесь честный 0).
    pub m_i_num_items: i32,
}
pub type CMenuModListModel = MenuModListModel;

impl MenuModListModel {
    pub fn new() -> Self {
        Self {
            mods_dir: Box::new([[0; MOD_DIR_SIZE]; MAX_MODS]),
            mods_website_sites: Box::new([[0; MOD_WEBSITE_SIZE]; MAX_MODS]),
            mods_description: Box::new(
                [[[0; MOD_DESCRIPTION_SIZE]; MOD_DESCRIPTION_COLS_STORAGE]; MAX_MODS],
            ),
            m_i_num_items: 0,
        }
    }

    /// `Update()` (cpp 106-137). Число модов клампится к [`MAX_MODS`]
    /// (в C++ переполнение массивов — UB). Ячейки строк `>= numGames`
    /// НЕ очищаются — как в оригинале, там остаются старые значения.
    pub fn update(&mut self, eng: &mut dyn CustomGameEngine) {
        let games = eng.get_games_list();
        let num = games.len().min(MAX_MODS);
        for i in 0..num {
            let g = &games[i];
            q_strncpy(&mut self.mods_dir[i], &g.gamefolder);
            q_strncpy(&mut self.mods_website_sites[i], &g.game_url);
            q_strncpy(&mut self.mods_description[i][0], &g.mod_type);

            if color_strlen(&g.title) > TITLE_COLORSTRLEN_LIMIT {
                // Q_strncpy(..., 32 - 4): 27 байт + NUL в [27]…
                q_strncpy_n(
                    &mut self.mods_description[i][1],
                    &g.title,
                    TITLE_TRUNC_COPY_SIZE,
                );
                // …и точки в [28..30] уже после NUL — невидимы как C-строка (баг cpp 124-125).
                self.mods_description[i][1][28] = b'.';
                self.mods_description[i][1][29] = b'.';
                self.mods_description[i][1][30] = b'.';
                self.mods_description[i][1][31] = 0;
            } else {
                q_strncpy(&mut self.mods_description[i][1], &g.title);
            }

            q_strncpy(&mut self.mods_description[i][2], &g.version);

            if !g.size.is_empty() && c_atoi(&g.size) != 0 {
                q_strncpy(&mut self.mods_description[i][3], &g.size);
            } else {
                q_strncpy(&mut self.mods_description[i][3], DEFAULT_SIZE_TEXT);
            }
        }
        self.m_i_num_items = num as i32;
    }

    /// `GetColumns() const override { return 4; }` (cpp 37).
    pub fn get_columns(&self) -> i32 {
        4
    }
    /// `GetRows() const override { return m_iNumItems; }` (cpp 38).
    pub fn get_rows(&self) -> i32 {
        self.m_i_num_items
    }
    /// `GetCellText(line, column)` (cpp 39-42): `modsDescription[line][column]`.
    /// Вне диапазона — пустая строка (в C++ UB).
    pub fn get_cell_text(&self, line: i32, column: i32) -> String {
        if line < 0 || column < 0 {
            return String::new();
        }
        let (l, c) = (line as usize, column as usize);
        if l >= MAX_MODS || c >= MOD_DESCRIPTION_COLS_STORAGE {
            return String::new();
        }
        cstr_lossy(&self.mods_description[l][c])
    }

    pub fn mods_dir_str(&self, i: usize) -> Option<String> {
        self.mods_dir.get(i).map(|b| cstr_lossy(b))
    }
    pub fn mods_website_str(&self, i: usize) -> Option<String> {
        self.mods_website_sites.get(i).map(|b| cstr_lossy(b))
    }
    pub fn mods_description_str(&self, i: usize, column: usize) -> Option<String> {
        self.mods_description
            .get(i)
            .and_then(|row| row.get(column))
            .map(|b| cstr_lossy(b))
    }
}
impl Default for MenuModListModel {
    fn default() -> Self {
        Self::new()
    }
}
impl BaseModelOps for MenuModListModel {
    fn model_update(&mut self, eng: &mut dyn CustomGameEngine) {
        self.update(eng)
    }
    fn get_columns(&self) -> i32 {
        4 // cpp 37
    }
    fn get_rows(&self) -> i32 {
        self.m_i_num_items // cpp 38
    }
    fn get_cell_text(&self, line: i32, column: i32) -> String {
        if line < 0 || column < 0 {
            return String::new();
        }
        let (l, c) = (line as usize, column as usize);
        if l >= MAX_MODS || c >= MOD_DESCRIPTION_COLS_STORAGE {
            return String::new();
        }
        cstr_lossy(&self.mods_description[l][c])
    }
}

// ---------------------------------------------------------------------
// Минимальные dedup-контролы: pic-кнопка, msgbox, таблица, framework
// ---------------------------------------------------------------------

/// dedup: действие `CEventCallback` в объёме этого меню. Реальные
/// колбэки — `MenuCb(&CMenuCustomGame::ChangeGame)` и т.п. (Action.h).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonAction {
    /// `MenuCb(&CMenuCustomGame::ChangeGame)` (cpp 151, 168).
    ChangeGame,
    /// `MenuCb(&CMenuCustomGame::Go2Site)` (cpp 155).
    GoToSite,
    /// `VoidCb(&CMenuCustomGame::Hide)` (cpp 157).
    Hide,
    /// `msgBox.MakeOpenEvent()` (cpp 152): открыть msgbox
    /// (`OpenCb` → `ToggleInactiveInternalCb`, YesNoMessageBox.cpp:200-214).
    OpenMsgBox,
}

/// dedup: `CMenuPicButton` в объёме CustomGame (PicButton.h, BaseItem.h):
/// имя/статус, картинка `EDefaultBtns`, `onReleased(.pExtra)`,
/// `onReleasedClActive`, `SetGrayed` через флаг `QMF_GRAYED`.
#[derive(Clone, Debug, PartialEq)]
pub struct PicButtonState {
    pub sz_name: String,
    pub sz_status_text: String,
    pub picture: i32,
    pub i_flags: u32,
    pub on_released: Option<ButtonAction>,
    /// `onReleased.pExtra` — в C++ указатель на строку внутри массива
    /// модели; здесь клон на момент `UpdateExtras` (см. модуль-док).
    pub on_released_extra: Option<String>,
    pub on_released_cl_active: Option<ButtonAction>,
}
impl PicButtonState {
    pub fn new(name: &str, status: &str, picture: i32, action: ButtonAction) -> Self {
        Self {
            sz_name: name.to_owned(),
            sz_status_text: status.to_owned(),
            picture,
            // Ctor CMenuPicButton: iFlags = QMF_DROPSHADOW (B155).
            i_flags: QMF_DROPSHADOW,
            on_released: Some(action),
            on_released_extra: None,
            on_released_cl_active: None,
        }
    }
    /// `SetGrayed(bool)` (BaseItem.h:105-109).
    pub fn set_grayed(&mut self, grayed: bool) {
        if grayed {
            self.i_flags |= QMF_GRAYED;
        } else {
            self.i_flags &= !QMF_GRAYED;
        }
    }
    pub fn is_grayed(&self) -> bool {
        self.i_flags & QMF_GRAYED != 0
    }
}
pub type CMenuPicButton = PicButtonState;

/// dedup: `CMenuYesNoMessageBox` (YesNoMessageBox.h:25-63) в объёме
/// CustomGame: `SetMessage`, `onPositive(.pExtra)`, `Link(this)`,
/// `MakeOpenEvent()`. Внутренние yes/no-кнопки и отрисовка — не здесь.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct YesNoMessageBoxState {
    pub message: String,
    pub on_positive_action: Option<ButtonAction>,
    /// `onPositive.pExtra` — клон `modsDir[i]` из `UpdateExtras` (cpp 98).
    pub on_positive_extra: Option<String>,
    /// `Link(this)` (cpp 169) — `m_pParent = h` (BaseWindow.h:78-81).
    pub linked: bool,
    /// Stub-состояние открытия: настоящая видимость — `QMF_INACTIVE`
    /// окна msgbox'а (YesNoMessageBox.cpp, dedup/NEEDS).
    pub opened: bool,
}
impl YesNoMessageBoxState {
    pub fn new() -> Self {
        Self::default()
    }
    /// `SetMessage(const char *msg)` (cpp 167).
    pub fn set_message(&mut self, msg: &str) {
        self.message = msg.to_owned();
    }
    /// `MakeOpenEvent()` (YesNoMessageBox.cpp:200-203) — маркер колбэка.
    pub fn make_open_event(&self) -> ButtonAction {
        ButtonAction::OpenMsgBox
    }
    /// `Link(CMenuItemsHolder *h)` (BaseWindow.h:78-81).
    pub fn link(&mut self) {
        self.linked = true;
    }
}
pub type CMenuYesNoMessageBox = YesNoMessageBoxState;

/// dedup: колонка `CMenuTable` (`SetupColumn` = `SetHeaderText` +
/// `SetColumnWidth`, Table.h:105-129).
#[derive(Clone, Debug, PartialEq)]
pub struct TableColumn {
    pub text: String,
    pub width: f32,
    pub fixed: bool,
}

/// dedup: `CMenuTable` (Table.h:46-69) в объёме CustomGame: колонки,
/// `SetRect`, `Get/SetCurrentIndex`, регистрация `onChanged`.
/// Отрисовка/клавиатура/скролл — Table.cpp, не этот файл.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuTableState {
    pub columns: Vec<Option<TableColumn>>,
    /// `SetRect((x, y, w, h))` (BaseItem.h:146).
    pub rect: (i32, i32, i32, i32),
    /// `iCurItem`, ctor = 0 (Table.cpp:35).
    pub current_index: i32,
    /// `onChanged = VoidCb(&CMenuCustomGame::UpdateExtras)` (cpp 159) —
    /// маркер регистрации; вызов Реальный даёт [`MenuCustomGame::update_extras`].
    pub on_changed_registered: bool,
    /// `SetModel` был вызван (Table.h:99-103 зовёт ещё и `Update()` модели).
    pub has_model: bool,
}
impl Default for MenuTableState {
    fn default() -> Self {
        Self::new()
    }
}
impl MenuTableState {
    pub fn new() -> Self {
        Self {
            columns: vec![None; MAX_TABLE_COLUMNS],
            rect: (0, 0, 0, 0),
            current_index: 0,
            on_changed_registered: false,
            has_model: false,
        }
    }
    /// `SetupColumn(num, text, width, fixed = false)` (Table.h:124-129):
    /// вне `[0, MAX_TABLE_COLUMNS)` — молча игнорируется (Table.h:115-122).
    pub fn setup_column(&mut self, num: i32, text: &str, width: f32) {
        self.setup_column_fixed(num, text, width, false);
    }
    pub fn setup_column_fixed(&mut self, num: i32, text: &str, width: f32, fixed: bool) {
        if num >= 0 && (num as usize) < MAX_TABLE_COLUMNS {
            self.columns[num as usize] = Some(TableColumn {
                text: text.to_owned(),
                width,
                fixed,
            });
        }
    }
    pub fn column(&self, num: i32) -> Option<&TableColumn> {
        if num < 0 {
            return None;
        }
        self.columns.get(num as usize).and_then(|c| c.as_ref())
    }
    /// `SetRect(x, y, w, h)` (cpp 165).
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.rect = (x, y, w, h);
    }
    /// `GetCurrentIndex()` (Table.h:60).
    pub fn get_current_index(&self) -> i32 {
        self.current_index
    }
    /// `SetCurrentIndex(idx)` (Table.cpp:155-157):
    /// `bound(0, idx, m_pModel->GetRows())` — верхняя граница именно
    /// `GetRows()`, не `GetRows()-1` (верно для всех idx из цикла cpp 173).
    pub fn set_current_index(&mut self, idx: i32, rows: i32) {
        self.current_index = bound_i32(0, idx, rows);
    }
}
pub type CMenuTable = MenuTableState;

/// dedup: `CMenuFramework` (Framework.h) в объёме CustomGame: имя,
/// баннер (`banner.SetPicture`), список items в порядке `AddItem`/
/// `AddButton`, `Show`/`Hide`. Полная реализация — B155/NEEDS.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuFrameworkState {
    pub name: String,
    pub banner_picture: String,
    /// Теги items в порядке добавления в `_Init`: background, banner,
    /// load, go2url, done, modList (cpp 148-171).
    pub items: Vec<&'static str>,
    pub shown: bool,
    pub show_count: usize,
    pub hide_count: usize,
}
impl MenuFrameworkState {
    pub fn with_name(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            banner_picture: String::new(),
            items: Vec::new(),
            shown: false,
            show_count: 0,
            hide_count: 0,
        }
    }
    /// `banner.SetPicture(ART_BANNER)` (cpp 146).
    pub fn set_banner_picture(&mut self, path: &str) {
        self.banner_picture = path.to_owned();
    }
    /// `AddItem(item)` (cpp 148, 149, 171) / результат `AddButton` (150-157).
    pub fn add_item(&mut self, tag: &'static str) {
        self.items.push(tag);
    }
    pub fn show(&mut self) {
        self.shown = true;
        self.show_count += 1;
    }
    pub fn hide(&mut self) {
        self.shown = false;
        self.hide_count += 1;
    }
}
pub type CMenuFramework = MenuFrameworkState;

// ---------------------------------------------------------------------
// ChangeGame / Go2Site (cpp 74-86) — свободные формы + методы меню
// ---------------------------------------------------------------------

/// `CMenuCustomGame::ChangeGame(void *pExtra)` (cpp 74-79):
/// `sprintf(cmd, "game %s\n", extra)`, `ClientCmd(FALSE, cmd)`.
/// `None` (бывший NULL `pExtra`) — пустая строка (безопасная замена UB).
/// Длинный `extra` обрезается до буфера `cmd[128]` (127 символов + NUL).
pub fn change_game(eng: &mut dyn CustomGameEngine, extra: Option<&str>) {
    let cmd: String = format!("game {}\n", extra.unwrap_or(""));
    let cmd: String = cmd.chars().take(GAME_CMD_BUFFER_SIZE - 1).collect();
    eng.client_cmd(false, &cmd);
}

/// `CMenuCustomGame::Go2Site(void *pExtra)` (cpp 81-86):
/// `if (url[0]) ShellExecute(url, NULL, false)`.
/// `None`/пустой URL — no-op (в C++ NULL разыменовал бы `url[0]`).
pub fn go_to_site(eng: &mut dyn CustomGameEngine, extra: Option<&str>) {
    if let Some(url) = extra {
        if !url.is_empty() {
            eng.shell_execute(url);
        }
    }
}

/// Что выбрал `_Event(QM_RELEASED)` для кнопки Activate
/// (BaseItem.cpp:136-140): при активном клиенте — `onReleasedClActive`
/// (msgbox), иначе `onReleased` (`ChangeGame`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadReleased {
    OpenMessageBox,
    ChangeGame,
}

// ---------------------------------------------------------------------
// CMenuCustomGame (cpp 51-70, 144-183)
// ---------------------------------------------------------------------

/// `CMenuCustomGame : CMenuFramework` (cpp 51-70), композиция вместо
/// наследования. `load`/`go2url` — указатели `CMenuPicButton*`, до
/// `_Init` NULL → `Option::None`. `done` в C++ указателем не хранится
/// (результат `AddButton` выброшен, cpp 156-157) — здесь сохранён для
/// наблюдаемости, на логику не влияет.
pub struct MenuCustomGame {
    pub framework: MenuFrameworkState,
    pub load: Option<PicButtonState>,
    pub go2url: Option<PicButtonState>,
    pub done: Option<PicButtonState>,
    pub msg_box: YesNoMessageBoxState,
    pub mod_list: MenuTableState,
    pub mod_list_model: MenuModListModel,
}
pub type CMenuCustomGame = MenuCustomGame;

impl MenuCustomGame {
    /// `CMenuCustomGame() : CMenuFramework("CMenuCustomGame")` (cpp 54).
    pub fn new() -> Self {
        Self {
            framework: MenuFrameworkState::with_name(MENU_NAME),
            load: None,
            go2url: None,
            done: None,
            msg_box: YesNoMessageBoxState::new(),
            mod_list: MenuTableState::new(),
            mod_list_model: MenuModListModel::new(),
        }
    }

    /// `Show()` базы (cpp 206 вызывается через `uiCustomGame.Show()`).
    pub fn show(&mut self) {
        self.framework.show();
    }
    /// `Hide()` базы — колбэк кнопки Done (cpp 157).
    pub fn hide(&mut self) {
        self.framework.hide();
    }

    /// `ChangeGame` как метод (тонкая обёртка над свободной формой).
    pub fn change_game(&mut self, eng: &mut dyn CustomGameEngine, extra: Option<&str>) {
        change_game(eng, extra)
    }
    /// `Go2Site` как метод.
    pub fn go2_site(&mut self, eng: &mut dyn CustomGameEngine, extra: Option<&str>) {
        go_to_site(eng, extra)
    }

    /// `UpdateExtras()` (cpp 88-99). `current_gamefolder` —
    /// `gMenu.m_gameinfo.gamefolder`. Индекс вне `[0, MAX_MODS)` —
    /// no-op (в C++ UB). Индекс `>= GetRows()` в пределах буфера читает
    /// устаревшие/нулевые ячейки — как в оригинале.
    pub fn update_extras(&mut self, current_gamefolder: &str) {
        let i = self.mod_list.get_current_index();
        if i < 0 || i as usize >= MAX_MODS {
            return;
        }
        let idx = i as usize;
        let dir = self.mod_list_model.mods_dir_str(idx).unwrap_or_default();
        let site = self
            .mod_list_model
            .mods_website_str(idx)
            .unwrap_or_default();

        if let Some(load) = self.load.as_mut() {
            load.on_released_extra = Some(dir.clone());
            load.set_grayed(stricmp(&dir, current_gamefolder) == 0);
        }
        if let Some(go2url) = self.go2url.as_mut() {
            go2url.on_released_extra = Some(site.clone());
            go2url.set_grayed(site.is_empty());
        }
        self.msg_box.on_positive_extra = Some(dir);
    }

    /// `_Init()` (cpp 144-183). Порядок строк сохранён один в один;
    /// `UpdateExtras` зовётся ТОЛЬКО если текущий мод найден в списке
    /// (иначе `pExtra` остаются NULL — верно и здесь).
    pub fn init(&mut self, eng: &mut dyn CustomGameEngine) {
        self.framework.set_banner_picture(ART_BANNER);

        self.framework.add_item("background");
        self.framework.add_item("banner");
        self.load = Some(PicButtonState::new(
            &eng.localize(ACTIVATE_KEY),
            &eng.localize(ACTIVATE_STATUS_KEY),
            PC_ACTIVATE,
            ButtonAction::ChangeGame,
        ));
        if let Some(load) = self.load.as_mut() {
            load.on_released_cl_active = Some(self.msg_box.make_open_event());
        }
        self.framework.add_item("load");

        self.go2url = Some(PicButtonState::new(
            &eng.localize(VISIT_WEB_SITE_KEY),
            &eng.localize(VISIT_WEB_SITE_STATUS_KEY),
            PC_VISIT_WEB_SITE,
            ButtonAction::GoToSite,
        ));
        self.framework.add_item("go2url");

        self.done = Some(PicButtonState::new(
            &eng.localize(DONE_KEY),
            &eng.localize(DONE_STATUS_KEY),
            PC_DONE,
            ButtonAction::Hide,
        ));
        self.framework.add_item("done");

        self.mod_list.on_changed_registered = true;
        for &(num, key, width) in TABLE_COLUMN_KEYS.iter() {
            let text = eng.localize(key);
            self.mod_list.setup_column(num, &text, width);
        }
        // SetModel(model) (Table.h:99-103): сохранить модель + Update().
        self.mod_list_model.update(eng);
        self.mod_list.has_model = true;
        self.mod_list
            .set_rect(TABLE_RECT.0, TABLE_RECT.1, TABLE_RECT.2, TABLE_RECT.3);

        self.msg_box.set_message(&eng.localize(LEAVE_MESSAGE_KEY));
        self.msg_box.on_positive_action = Some(ButtonAction::ChangeGame);
        self.msg_box.link();

        self.framework.add_item("modList");

        let current = eng.current_gamefolder();
        let rows = self.mod_list_model.get_rows();
        for i in 0..rows {
            let dir = self
                .mod_list_model
                .mods_dir_str(i as usize)
                .unwrap_or_default();
            if stricmp(&dir, &current) == 0 {
                self.mod_list.set_current_index(i, rows);
                self.update_extras(&current);
                break;
            }
        }
    }

    /// Выбор ветки для `load.onReleased` по образцу
    /// `CMenuBaseItem::_Event(QM_RELEASED)` (BaseItem.cpp:137-139):
    /// `onReleasedClActive && CL_IsActive()` побеждает `onReleased`.
    /// Гейтинг серых/неактивных кнопок — dedup (Framework/BaseItem).
    pub fn load_released_route(&self, client_is_active: bool) -> Option<LoadReleased> {
        let load = self.load.as_ref()?;
        if load.on_released_cl_active.is_some() && client_is_active {
            Some(LoadReleased::OpenMessageBox)
        } else if load.on_released.is_some() {
            Some(LoadReleased::ChangeGame)
        } else {
            None
        }
    }

    /// Инвокация `load.onReleased`-колбэка с его `pExtra`.
    pub fn load_released(&mut self, eng: &mut dyn CustomGameEngine, client_is_active: bool) {
        match self.load_released_route(client_is_active) {
            Some(LoadReleased::OpenMessageBox) => {
                self.msg_box.opened = true;
            }
            Some(LoadReleased::ChangeGame) => {
                let extra = self.load.as_ref().and_then(|b| b.on_released_extra.clone());
                change_game(eng, extra.as_deref());
            }
            None => {}
        }
    }

    /// Инвокация `go2url.onReleased` (`Go2Site` с его `pExtra`).
    pub fn go2url_released(&mut self, eng: &mut dyn CustomGameEngine) {
        let extra = self
            .go2url
            .as_ref()
            .and_then(|b| b.on_released_extra.clone());
        go_to_site(eng, extra.as_deref());
    }

    /// Инвокация `msgBox.onPositive` (`ChangeGame` с его `pExtra`, cpp 98).
    /// Скрытие самого msgbox'а — внутренность YesNoMessageBox (dedup).
    pub fn msg_box_positive_released(&mut self, eng: &mut dyn CustomGameEngine) {
        let extra = self.msg_box.on_positive_extra.clone();
        change_game(eng, extra.as_deref());
    }

    /// Инвокация Done (`VoidCb(&CMenuCustomGame::Hide)`, cpp 157).
    pub fn done_released(&mut self) {
        self.hide();
    }
}
impl Default for MenuCustomGame {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------
// UI_CustomGame_Precache / UI_CustomGame_Menu / статик (cpp 72, 190-208)
// ---------------------------------------------------------------------

/// `static CMenuCustomGame uiCustomGame;` (cpp 72) — глобальный экземпляр
/// у интегратора (безопасный синглтон вместо мутабельного статика).
pub fn ui_custom_game_global() -> &'static Mutex<MenuCustomGame> {
    static UI_CUSTOM_GAME: OnceLock<Mutex<MenuCustomGame>> = OnceLock::new();
    UI_CUSTOM_GAME.get_or_init(|| Mutex::new(MenuCustomGame::new()))
}

/// `UI_CustomGame_Precache()` (cpp 190-193): `PIC_Load(ART_BANNER)`.
pub fn ui_custom_game_precache(eng: &mut dyn CustomGameEngine) {
    eng.pic_load(ART_BANNER);
}

/// `UI_CustomGame_Menu()` (cpp 200-207): гейт `host_allow_changegame`,
/// затем `Show()`. В C `!GetCvarFloat(...)` — NaN считается truthy.
pub fn ui_custom_game_menu(menu: &mut MenuCustomGame, eng: &mut dyn CustomGameEngine) {
    if eng.get_cvar_float(HOST_ALLOW_CHANGEGAME_CVAR) == 0.0 {
        return;
    }
    menu.show();
}

/// dedup: `CMenuEntry` + `ADD_MENU(menu_customgame, UI_CustomGame_Precache,
/// UI_CustomGame_Menu)` (`BaseMenu.h`) — регистрация команды меню;
/// сам список принадлежит общему крейту меню.
pub struct MenuEntry {
    pub cmd: &'static str,
    pub precache: fn(&mut dyn CustomGameEngine),
    pub show: fn(&mut MenuCustomGame, &mut dyn CustomGameEngine),
}

/// `ADD_MENU( menu_customgame, UI_CustomGame_Precache, UI_CustomGame_Menu );` (cpp 208)
pub const MENU_CUSTOMGAME: MenuEntry = MenuEntry {
    cmd: ADD_MENU_NAME,
    precache: ui_custom_game_precache,
    show: ui_custom_game_menu,
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Записывающий движок: журнал внешних вызовов + настраиваемые игры/cvar/L.
    #[derive(Default)]
    struct Rec {
        calls: Vec<String>,
        games: Vec<GameInfo>,
        cvar_float: f32,
        current: String,
        localize_prefix: bool,
    }
    impl Rec {
        fn new(games: Vec<GameInfo>) -> Self {
            Self {
                games,
                ..Default::default()
            }
        }
    }
    impl CustomGameEngine for Rec {
        fn get_games_list(&mut self) -> Vec<GameInfo> {
            self.games.clone()
        }
        fn client_cmd(&mut self, immediate: bool, cmd: &str) {
            self.calls.push(format!("client_cmd:{immediate}:{cmd}"));
        }
        fn shell_execute(&mut self, url: &str) {
            self.calls.push(format!("shell_execute:{url}"));
        }
        fn pic_load(&mut self, path: &str) {
            self.calls.push(format!("pic_load:{path}"));
        }
        fn get_cvar_float(&self, _name: &str) -> f32 {
            self.cvar_float
        }
        fn current_gamefolder(&self) -> String {
            self.current.clone()
        }
        fn localize(&self, s: &str) -> String {
            if self.localize_prefix {
                format!("L:{s}")
            } else {
                s.to_owned()
            }
        }
    }

    fn game(
        folder: &str,
        title: &str,
        version: &str,
        url: &str,
        typ: &str,
        size: &str,
    ) -> GameInfo {
        GameInfo {
            gamefolder: folder.to_owned(),
            title: title.to_owned(),
            version: version.to_owned(),
            game_url: url.to_owned(),
            mod_type: typ.to_owned(),
            size: size.to_owned(),
            ..Default::default()
        }
    }

    fn sample_games() -> Vec<GameInfo> {
        vec![
            game("valve", "Half-Life", "1.0", "", "single", "410 Mb"),
            game(
                "cstrike",
                "Counter-Strike",
                "1.6",
                "https://example.com/cs",
                "multiplayer",
                "0.5 Mb",
            ),
            game(
                "tfc",
                "Team Fortress",
                "2.0",
                "https://example.com/tfc",
                "multiplayer",
                "",
            ),
        ]
    }

    #[test]
    fn model_update_maps_fields_and_cells() {
        let mut eng = Rec::new(sample_games());
        let mut m = MenuModListModel::new();
        assert_eq!(m.get_columns(), 4); // cpp 37
        assert_eq!(m.get_rows(), 0);
        m.update(&mut eng);
        assert_eq!(m.get_rows(), 3);
        assert_eq!(m.mods_dir_str(0).unwrap(), "valve");
        assert_eq!(m.mods_website_str(1).unwrap(), "https://example.com/cs");
        // [0]=type [1]=title [2]=version [3]=size (cpp 118-133)
        assert_eq!(m.get_cell_text(0, 0), "single");
        assert_eq!(m.get_cell_text(0, 1), "Half-Life");
        assert_eq!(m.get_cell_text(0, 2), "1.0");
        assert_eq!(m.get_cell_text(0, 3), "410 Mb");
        assert_eq!(m.get_cell_text(1, 1), "Counter-Strike");
        // "0.5 Mb": atoi == 0 → фолбэк "0.0 Mb" (cpp 131-133)
        assert_eq!(m.get_cell_text(1, 3), "0.0 Mb");
        // пустой size → тот же фолбэк
        assert_eq!(m.get_cell_text(2, 3), "0.0 Mb");
        // колонка 4 существует в хранилище [5], но нигде не пишется
        assert_eq!(m.get_cell_text(0, 4), "");
        // вне диапазона — безопасно пусто (в C++ UB)
        assert_eq!(m.get_cell_text(-1, 0), "");
        assert_eq!(m.get_cell_text(0, -1), "");
        assert_eq!(m.get_cell_text(9999, 0), "");
        assert_eq!(m.get_cell_text(0, 99), "");
        assert!(m.mods_dir_str(MAX_MODS).is_none());
        // BaseModelOps: сортировка не поддерживается (BaseModel.h:52)
        assert!(!BaseModelOps::sort(&m, 0, true));
    }

    #[test]
    fn size_atoi_quirks() {
        let games = vec![
            game("a", "A", "1", "", "t", " 12x"),  // atoi=12 → kept
            game("b", "B", "1", "", "t", "-3"),    // atoi=-3 != 0 → kept
            game("c", "C", "1", "", "t", "abc"),   // atoi=0 → фолбэк
            game("d", "D", "1", "", "t", "0"),     // atoi=0 → фолбэк
            game("e", "E", "1", "", "t", ".5 Mb"), // atoi=0 → фолбэк
            game("f", "F", "1", "", "t", "+7 Mb"), // atoi=7 → kept
        ];
        let mut eng = Rec::new(games);
        let mut m = MenuModListModel::new();
        m.update(&mut eng);
        assert_eq!(m.get_cell_text(0, 3), " 12x");
        assert_eq!(m.get_cell_text(1, 3), "-3");
        assert_eq!(m.get_cell_text(2, 3), "0.0 Mb");
        assert_eq!(m.get_cell_text(3, 3), "0.0 Mb");
        assert_eq!(m.get_cell_text(4, 3), "0.0 Mb");
        assert_eq!(m.get_cell_text(5, 3), "+7 Mb");
        // atoi/stricmp напрямую
        assert_eq!(c_atoi(""), 0);
        assert_eq!(c_atoi("-"), 0);
        assert_eq!(c_atoi("  -12ab"), -12);
        assert_eq!(c_atoi("\t+42"), 42);
        assert_eq!(stricmp("VaLvE", "valve"), 0);
        assert!(stricmp("valve", "valve2") < 0);
        assert!(stricmp("valve2", "valve") > 0);
        assert!(stricmp("abc", "abd") < 0);
    }

    #[test]
    fn q_strncpy_truncates_to_buffer_minus_nul() {
        let long_folder = "x".repeat(100);
        let long_url = "u".repeat(300);
        let games = vec![game(
            &long_folder,
            "T",
            &"v".repeat(40),
            &long_url,
            &"t".repeat(40),
            "9 Mb",
        )];
        let mut eng = Rec::new(games);
        let mut m = MenuModListModel::new();
        m.update(&mut eng);
        assert_eq!(m.mods_dir_str(0).unwrap().len(), 63); // 64-1
        assert_eq!(m.mods_website_str(0).unwrap().len(), 255); // 256-1
        assert_eq!(m.get_cell_text(0, 0).len(), 31); // type: 32-1
        assert_eq!(m.get_cell_text(0, 2).len(), 31); // version: 32-1
        assert_eq!(m.get_cell_text(0, 3), "9 Mb");
    }

    #[test]
    fn title_truncation_colorstrlen_shift_bug_and_dot_bug() {
        // ColorStrlen: сдвиг на байт → visible-1 для валидного UTF-8.
        assert_eq!(color_strlen(""), 0);
        assert_eq!(color_strlen("a"), 0);
        assert_eq!(color_strlen("abc"), 2);
        assert_eq!(color_strlen("^1abc"), 2); // пара ^1 пропущена
        assert_eq!(color_strlen("^9"), 0);
        assert_eq!(color_strlen("^a"), 1); // ^a — не цвет, 2 видимых → 1
        assert_eq!(color_strlen("é"), 0);
        assert_eq!(color_strlen("éé"), 1);

        let t31 = "A".repeat(31);
        let t32 = "B".repeat(32);
        let t33 = "C".repeat(33);
        let games = vec![
            game("a", &t31, "1", "", "t", ""),
            game("b", &t32, "1", "", "t", ""),
            game("c", &t33, "1", "", "t", ""),
            game("d", "^1DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD", "1", "", "t", ""), // 33 видимых + код цвета
        ];
        let mut eng = Rec::new(games);
        let mut m = MenuModListModel::new();
        m.update(&mut eng);
        assert_eq!(m.get_cell_text(0, 1), t31);
        // 32 видимых: ColorStrlen=31, не >31 → ветка else, Q_strncpy(...,32) → 31 символ
        assert_eq!(m.get_cell_text(1, 1), "B".repeat(31));
        // 33 видимых: ColorStrlen=32 > 31 → Q_strncpy(...,28) → 27 символов…
        assert_eq!(m.get_cell_text(2, 1), "C".repeat(27));
        // …а точки физически лежат в буфере [28..30] после NUL (баг cpp 124-125)
        assert_eq!(&m.mods_description[2][1][28..31], b"...");
        assert_eq!(m.mods_description[2][1][31], 0);
        // с цветом: копируются БАЙТЫ (код ^1 занимает 2 из 27)
        assert_eq!(m.get_cell_text(3, 1).len(), 27);
        assert!(m.get_cell_text(3, 1).starts_with("^1DD"));
    }

    #[test]
    fn update_clamps_to_max_mods() {
        let games: Vec<GameInfo> = (0..600)
            .map(|i| game(&format!("mod{i}"), "T", "1", "", "t", ""))
            .collect();
        let mut eng = Rec::new(games);
        let mut m = MenuModListModel::new();
        m.update(&mut eng);
        assert_eq!(m.get_rows(), MAX_MODS as i32);
        assert_eq!(m.mods_dir_str(MAX_MODS - 1).unwrap(), "mod511");
    }

    #[test]
    fn init_wires_everything_and_selects_current_game() {
        let mut eng = Rec::new(sample_games());
        eng.current = "CSTRIKE".to_owned(); // регистр другой — stricmp
        eng.localize_prefix = true;
        let mut menu = MenuCustomGame::new();
        assert_eq!(menu.framework.name, "CMenuCustomGame"); // cpp 54
        assert!(menu.load.is_none() && menu.go2url.is_none()); // NULL до _Init

        menu.init(&mut eng);

        // framework/banner/items (cpp 146-157, 171)
        assert_eq!(menu.framework.banner_picture, ART_BANNER);
        assert_eq!(
            menu.framework.items,
            vec!["background", "banner", "load", "go2url", "done", "modList"]
        );
        let load = menu.load.as_ref().unwrap();
        assert_eq!(load.sz_name, "L:Activate");
        assert_eq!(load.sz_status_text, "L:Activate selected custom game");
        assert_eq!(load.picture, PC_ACTIVATE);
        assert_eq!(load.on_released, Some(ButtonAction::ChangeGame));
        assert_eq!(load.on_released_cl_active, Some(ButtonAction::OpenMsgBox));
        let go2url = menu.go2url.as_ref().unwrap();
        assert_eq!(go2url.sz_name, "L:Visit web site");
        assert_eq!(
            go2url.sz_status_text,
            "L:Visit the web site of game developers"
        );
        assert_eq!(go2url.picture, PC_VISIT_WEB_SITE);
        assert_eq!(go2url.on_released, Some(ButtonAction::GoToSite));
        assert!(go2url.on_released_cl_active.is_none());
        let done = menu.done.as_ref().unwrap();
        assert_eq!(done.sz_name, "L:Done");
        assert_eq!(done.sz_status_text, "L:Return to main menu");
        assert_eq!(done.picture, PC_DONE);
        assert_eq!(done.on_released, Some(ButtonAction::Hide));

        // таблица (cpp 159-165)
        assert!(menu.mod_list.on_changed_registered);
        assert!(menu.mod_list.has_model);
        assert_eq!(menu.mod_list.rect, TABLE_RECT);
        let cols: Vec<(&str, f32)> = (0..4)
            .map(|i| {
                let c = menu.mod_list.column(i).unwrap();
                (c.text.as_str(), c.width)
            })
            .collect();
        assert_eq!(
            cols,
            vec![
                ("L:GameUI_Type", 0.20),
                ("L:Name", 0.50),
                ("L:Ver", 0.15),
                ("L:Size", 0.15),
            ]
        );
        assert_eq!(menu.mod_list_model.get_rows(), 3); // SetModel → Update

        // msgbox (cpp 167-169)
        assert_eq!(menu.msg_box.message, "L:Leave current game?");
        assert_eq!(
            menu.msg_box.on_positive_action,
            Some(ButtonAction::ChangeGame)
        );
        assert!(menu.msg_box.linked);

        // текущий мод cstrike найден: индекс 1, onChanged отработал
        assert_eq!(menu.mod_list.get_current_index(), 1);
        let load = menu.load.as_ref().unwrap();
        assert_eq!(load.on_released_extra.as_deref(), Some("cstrike"));
        assert!(load.is_grayed()); // это текущий мод → Activate серый
        let go2url = menu.go2url.as_ref().unwrap();
        assert_eq!(
            go2url.on_released_extra.as_deref(),
            Some("https://example.com/cs")
        );
        assert!(!go2url.is_grayed()); // сайт есть
        assert_eq!(menu.msg_box.on_positive_extra.as_deref(), Some("cstrike"));
    }

    #[test]
    fn init_without_current_match_leaves_extras_unset() {
        // cpp 173-182: onChanged зовётся только при совпадении.
        let mut eng = Rec::new(sample_games());
        eng.current = "nonexistent".to_owned();
        let mut menu = MenuCustomGame::new();
        menu.init(&mut eng);
        assert_eq!(menu.mod_list.get_current_index(), 0); // ctor iCurItem=0
        let load = menu.load.as_ref().unwrap();
        assert!(load.on_released_extra.is_none());
        assert!(!load.is_grayed());
        let go2url = menu.go2url.as_ref().unwrap();
        assert!(go2url.on_released_extra.is_none());
        assert!(!go2url.is_grayed()); // хотя у valve пустой сайт — UpdateExtras не звался
        assert!(menu.msg_box.on_positive_extra.is_none());
    }

    #[test]
    fn update_extras_follows_table_index() {
        let mut eng = Rec::new(sample_games());
        eng.current = "valve".to_owned();
        let mut menu = MenuCustomGame::new();
        menu.init(&mut eng);
        // выбран valve (0): load серый, go2url серый (пустой сайт)
        assert!(menu.load.as_ref().unwrap().is_grayed());
        assert!(menu.go2url.as_ref().unwrap().is_grayed());

        // переезд на tfc (2), текущий по-прежнему valve
        menu.mod_list.set_current_index(2, 3);
        menu.update_extras("valve");
        let load = menu.load.as_ref().unwrap();
        assert_eq!(load.on_released_extra.as_deref(), Some("tfc"));
        assert!(!load.is_grayed());
        let go2url = menu.go2url.as_ref().unwrap();
        assert!(!go2url.is_grayed());
        assert_eq!(menu.msg_box.on_positive_extra.as_deref(), Some("tfc"));

        // bound(0, idx, GetRows()): idx==rows допустим (Table.cpp:157)
        menu.mod_list.set_current_index(99, 3);
        assert_eq!(menu.mod_list.get_current_index(), 3);
        menu.mod_list.set_current_index(-5, 3);
        assert_eq!(menu.mod_list.get_current_index(), 0);
    }

    #[test]
    fn change_game_and_go_to_site_callbacks() {
        let mut eng = Rec::new(vec![]);
        change_game(&mut eng, Some("cstrike"));
        go_to_site(&mut eng, Some("https://example.com"));
        go_to_site(&mut eng, Some("")); // url[0]==0 → no-op
        go_to_site(&mut eng, None); // NULL → no-op (в C++ краш)
        change_game(&mut eng, None); // NULL → "game \n" (в C++ UB)
        assert_eq!(
            eng.calls,
            vec![
                "client_cmd:false:game cstrike\n".to_owned(),
                "shell_execute:https://example.com".to_owned(),
                "client_cmd:false:game \n".to_owned(),
            ]
        );

        // длинный extra режется буфером cmd[128]
        let mut eng = Rec::new(vec![]);
        change_game(&mut eng, Some(&"y".repeat(200)));
        let logged = &eng.calls[0];
        let cmd = logged.strip_prefix("client_cmd:false:").unwrap();
        assert_eq!(cmd.chars().count(), 127);
        assert!(cmd.starts_with("game yyyy"));
    }

    #[test]
    fn released_routes_load_msgbox_and_done() {
        let mut eng = Rec::new(sample_games());
        eng.current = "valve".to_owned();
        let mut menu = MenuCustomGame::new();
        menu.init(&mut eng);
        assert!(!menu.framework.shown);
        menu.show();
        assert!(menu.framework.shown);

        // клиент активен (in-game) → onReleasedClActive: msgbox, НЕ ChangeGame
        assert_eq!(
            menu.load_released_route(true),
            Some(LoadReleased::OpenMessageBox)
        );
        menu.load_released(&mut eng, true);
        assert!(menu.msg_box.opened);
        assert!(eng.calls.is_empty());

        // клиент неактивен → onReleased: ChangeGame с pExtra выбранного мода
        assert_eq!(
            menu.load_released_route(false),
            Some(LoadReleased::ChangeGame)
        );
        menu.load_released(&mut eng, false);
        assert_eq!(eng.calls, vec!["client_cmd:false:game valve\n".to_owned()]);

        // msgBox.onPositive → ChangeGame с тем же pExtra (cpp 98)
        menu.msg_box_positive_released(&mut eng);
        assert_eq!(eng.calls.len(), 2);
        assert_eq!(eng.calls[1], "client_cmd:false:game valve\n");

        // go2url у valve пустой → ShellExecute не зовётся…
        menu.go2url_released(&mut eng);
        assert_eq!(eng.calls.len(), 2);
        // …а у tfc зовётся
        menu.mod_list.set_current_index(2, 3);
        menu.update_extras("valve");
        menu.go2url_released(&mut eng);
        assert_eq!(eng.calls[2], "shell_execute:https://example.com/tfc");

        // Done → Hide
        menu.done_released();
        assert!(!menu.framework.shown);
        assert_eq!(menu.framework.hide_count, 1);
    }

    #[test]
    fn precache_and_menu_gate_and_registration() {
        let mut eng = Rec::new(vec![]);
        ui_custom_game_precache(&mut eng);
        assert_eq!(eng.calls, vec![format!("pic_load:{ART_BANNER}")]);

        let mut menu = MenuCustomGame::new();
        eng.cvar_float = 0.0;
        ui_custom_game_menu(&mut menu, &mut eng);
        assert!(!menu.framework.shown); // host_allow_changegame=0 → return
        eng.cvar_float = 1.0;
        ui_custom_game_menu(&mut menu, &mut eng);
        assert!(menu.framework.shown);

        // NaN в C — truthy (`!NaN == false`), меню показывается
        let mut menu2 = MenuCustomGame::new();
        eng.cvar_float = f32::NAN;
        ui_custom_game_menu(&mut menu2, &mut eng);
        assert!(menu2.framework.shown);

        // ADD_MENU(menu_customgame, Precache, Menu) (cpp 208)
        assert_eq!(MENU_CUSTOMGAME.cmd, "menu_customgame");
        assert_eq!(ADD_MENU_NAME, "menu_customgame");
        let mut eng2 = Rec::new(vec![]);
        (MENU_CUSTOMGAME.precache)(&mut eng2);
        assert_eq!(eng2.calls, vec![format!("pic_load:{ART_BANNER}")]);
    }
}
