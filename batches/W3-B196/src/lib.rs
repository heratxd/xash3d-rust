//! Порт `xash3d/mainui/menus/ServerBrowser.cpp` (646 строк) — браузер
//! сетевых серверов: список серверов, парсинг info-строк, пинг, сортировка
//! таблицы, refresh-тайминги, connect (+ запрос пароля), NAT/Direct.
//!
//! Реальная логика портирована по C 1:1:
//! - `server_t` → [`Server`]: dedup по `info` (stricmp), пинг =
//!   `bound(0, now - serversRefreshTime, 9.999)`, для legacy-серверов
//!   пинг делится пополам (`ServerBrowser.cpp:316-317`), строки
//!   `clientsstr = "numcl\\maxcl"`, `pingstr = "%.f ms"`;
//! - `CMenuGameListModel::{Update, AddServerToList, Sort, Flush,
//!   GetCellText/GetCellType/GetCellColors}` → [`GameListModel`];
//! - `CMenuServerBrowser::{RefreshList, Draw, Show, _VidInit, _Init,
//!   Connect, JoinGame, ClearList, AddServerToList, ResetPing}` →
//!   [`ServerBrowser`] (виджеты CMenuFramework — только состояние/константы,
//!   см. NEEDS в SUMMARY.md);
//! - свободные C-точки входа `UI_ServerBrowser_Precache/Menu`,
//!   `UI_InternetGames_Menu`, `UI_LanGame_Menu`, `UI_AddServerToList`,
//!   `UI_MenuResetPing_f` → одноимённые функции внизу.
//!
//! Сетевые/движковые зависимости (`EngFuncs::*`, `Sys_DoubleTime`,
//! `gpGlobals->time`, `uiStatic.realTime`, cvar'ы, `gMenu.m_gameinfo`)
//! вынесены в локальный трейт [`EngineEnv`] + минимальные dedup-типы
//! [`NetAdr`], [`CellType`]; при склейке заменить общими.
//!
//! Замеченные отклонения от C (безопасность Rust):
//! - выход за границы в `GetCellText(line)/OnActivateEntry(line)` в C — UB;
//!   здесь `None`/no-op;
//! - `qsort` в C нестабилен, [`sort_by`](slice::sort_by) в Rust стабильна:
//!   порядок элементов с равными ключами может отличаться от C;
//! - фиксированные буферы C (`info[256]`, поля `[64]`) → `String`,
//!   обрезанная до `cap-1` символов (`Q_strncpy` семантика; в C режется
//!   по байтам, при не-ASCII на границе возможно расхождение на символ).

#![allow(non_camel_case_types)]

use std::cmp::Ordering;

// ---- арт/константы (.cpp:29-31) ---------------------------------------------
pub const ART_BANNER_INET: &str = "gfx/shell/head_inetgames";
pub const ART_BANNER_LAN: &str = "gfx/shell/head_lan";
pub const ART_BANNER_LOCK: &str = "gfx/shell/lock";

/// Имена регистрируемых меню/команд (`ADD_MENU`/`ADD_COMMAND`, .cpp:620-621,646).
pub const MENU_LANGAME: &str = "menu_langame";
pub const MENU_INTERNETGAMES: &str = "menu_internetgames";
pub const MENU_RESETPING_CMD: &str = "menu_resetping";

// ---- dedup: netadr_t (common/netadr.h:29-35) ---------------------------------
/// dedup: `netadrtype_t` из `common/netadr.h`.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NetAdrType {
    #[default]
    Unused = 0,
    Loopback = 1,
    Broadcast = 2,
    Ip = 3,
    Ipx = 4,
    BroadcastIpx = 5,
}

/// dedup: `netadr_t` (`common/netadr.h`): type, ip[4], ipx[10], port.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct NetAdr {
    pub typ: NetAdrType,
    pub ip: [u8; 4],
    pub ipx: [u8; 10],
    pub port: u16,
}

impl NetAdr {
    pub const fn unused() -> Self {
        Self { typ: NetAdrType::Unused, ip: [0; 4], ipx: [0; 10], port: 0 }
    }
    /// Удобный конструктор IPv4 (в C заполняется NET_StringToAdr и т.п.).
    pub const fn ipv4(ip: [u8; 4], port: u16) -> Self {
        Self { typ: NetAdrType::Ip, ip, ipx: [0; 10], port }
    }
}

// ---- dedup: ECellType (mainui/model/BaseModel.h:19-27) ------------------------
/// dedup: `ECellType` из `mainui/model/BaseModel.h`.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellType {
    Text = 0,
    ImageDefault = 1,
    ImageAdditive = 2,
    ImageTrans = 3,
    ImageHoles = 4,
}

/// Дефолт `uiPromptTextColor` (`mainui/BaseMenu.cpp:70`, может переопределяться
/// из cfg через `UI_ParseColor`, поэтому в движке брать из [`EngineEnv`]).
pub const UI_PROMPT_TEXT_COLOR_DEFAULT: u32 = 0xFFF0B418;
/// Дефолт `uiInputFgColor` (`mainui/BaseMenu.cpp:74`).
pub const UI_INPUT_FG_COLOR_DEFAULT: u32 = 0xFF555555;

// ---- движковый трейт (EngFuncs / uiStatic / gpGlobals / gMenu) ----------------
/// Локальные net/engine зависимости `ServerBrowser.cpp`.
/// dedup: при склейке заменить реальными EngFuncs/uiStatic/sys-времени.
pub trait EngineEnv {
    /// `Sys_DoubleTime()` — секунды (пинг, ResetPing).
    fn double_time(&self) -> f64;
    /// `gpGlobals->time` — секунды движка (Flush: serversRefreshTime).
    fn engine_time(&self) -> f64;
    /// `uiStatic.realTime` — миллисекунды (refresh-таймеры меню).
    fn real_time_ms(&self) -> i64;
    /// `EngFuncs::GetCvarFloat(name)` (0.0 если нет cvar).
    fn cvar_float(&self, name: &str) -> f32;
    /// `EngFuncs::CvarSetString(name, value)`.
    fn cvar_set_string(&mut self, name: &str, value: &str);
    /// `EngFuncs::CvarSetValue(name, value)`.
    fn cvar_set_value(&mut self, name: &str, value: f32);
    /// `EngFuncs::ClientCmd(false, cmd)`.
    fn client_cmd(&mut self, cmd: &str);
    /// `EngFuncs::ClientJoin(adr)`.
    fn client_join(&mut self, adr: &NetAdr);
    /// `EngFuncs::PIC_Load(path)`.
    fn pic_load(&mut self, path: &str);
    /// `EngFuncs::CheckGameDll()`.
    fn check_game_dll(&self) -> bool;
    /// `gMenu.m_gameinfo.gamefolder` — фильтр AddServerToList.
    fn game_folder(&self) -> &str;
    /// `gMenu.m_gameinfo.gamemode == GAME_SINGLEPLAYER_ONLY`.
    fn gamemode_singleplayer_only(&self) -> bool;
    /// `gpGlobals->demoplayback`.
    fn demo_playback(&self) -> bool;
    /// `uiStatic.m_iOldMenuDepth = uiStatic.menu.Count(); uiStatic.m_fDemosPlayed = true;`
    /// (выполняется в C ДО `ClientCmd("stop\n")`).
    fn demo_stop_bookkeeping(&mut self);
    /// Текущий `uiPromptTextColor` (packed RGBA, alpha — старший байт).
    fn prompt_text_color(&self) -> u32;
    /// Текущий `uiInputFgColor`.
    fn input_fg_color(&self) -> u32;
    /// `UI_CreateGame_Menu()` (кнопка Create game).
    fn ui_create_game_menu(&mut self);
    /// `Con_Printf(msg)`.
    fn con_printf(&self, msg: &str);
}

// ---- C-хелперы: info-строки, strcmp-варианты, atoi, bound --------------------

/// Порт `Info_ValueForKey` (`engine/common/infostring.c:85-121`):
/// пары `\key\value\...`, ключ сравнивается регистрозависимо (`Q_strcmp`),
/// value/ключ обрываются на `\` или `\n`, пропущен не найден → `""`.
pub fn info_value_for_key<'a>(s: &'a str, key: &str) -> &'a str {
    let b = s.as_bytes();
    let mut i = if b.first() == Some(&b'\\') { 1 } else { 0 };
    loop {
        let kstart = i;
        while i < b.len() && b[i] != b'\\' && b[i] != b'\n' {
            i += 1;
        }
        if i >= b.len() {
            return "";
        }
        let pkey = &s[kstart..i];
        i += 1; // s++ в C: пропуск разделителя ('\\' или '\n')
        let vstart = i;
        while i < b.len() && b[i] != b'\\' && b[i] != b'\n' {
            i += 1;
        }
        let value = &s[vstart..i];
        if pkey == key {
            return value;
        }
        if i >= b.len() {
            return "";
        }
        i += 1;
    }
}

/// `stricmp` (ASCII, по байтам).
pub fn stricmp_c(a: &str, b: &str) -> Ordering {
    fn lo(c: u8) -> u8 {
        c.to_ascii_lowercase()
    }
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let n = a.len().min(b.len());
    for k in 0..n {
        let (x, y) = (lo(a[k]), lo(b[k]));
        if x != y {
            return x.cmp(&y);
        }
    }
    a.len().cmp(&b.len())
}

/// `IsColorString(p)`: `^` + цифра (`common.h:86`).
fn is_color_at(b: &[u8], i: usize) -> bool {
    i + 1 < b.len() && b[i] == b'^' && b[i + 1].is_ascii_digit()
}

/// Порт `colorstricmp` (`mainui/Utils.cpp:80-118`): перед каждым символом
/// пропускает color-коды `^<digit>` с обеих сторон, сравнение без регистра
/// (подъём `a-z`). Работает по байтам, как C `char*`.
pub fn color_stricmp_c(a: &str, b: &str) -> Ordering {
    fn up(c: u8) -> u8 {
        if c.is_ascii_lowercase() { c - (b'a' - b'A') } else { c }
    }
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let (mut i, mut j) = (0usize, 0usize);
    loop {
        if is_color_at(a, i) {
            i += 2;
        }
        if is_color_at(b, j) {
            j += 2;
        }
        let c1 = if i < a.len() { a[i] } else { 0 };
        let c2 = if j < b.len() { b[j] } else { 0 };
        i += 1;
        j += 1;
        if c1 != c2 {
            let (u1, u2) = (up(c1), up(c2));
            if u1 != u2 {
                return u1.cmp(&u2);
            }
        }
        if c1 == 0 {
            return Ordering::Equal;
        }
    }
}

/// C `atoi`: пропуск пробелов, знак, цифры; нет цифр → 0.
pub fn atoi_c(s: &str) -> i32 {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
        i += 1;
    }
    let neg = i < b.len() && b[i] == b'-';
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let mut v: i64 = 0;
    let mut any = false;
    while i < b.len() && b[i].is_ascii_digit() {
        any = true;
        v = v.saturating_mul(10).saturating_add((b[i] - b'0') as i64);
        i += 1;
    }
    if !any {
        return 0;
    }
    let v = if neg { -v } else { v };
    v.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// `bound(lo, x, hi)` при lo<=hi; как макрос в C.
pub fn bound_f(lo: f64, x: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

/// `Q_strncpy(dst, src, cap)`: не более `cap-1` символов.
fn trunc_str(s: &str, cap: usize) -> String {
    s.chars().take(cap.saturating_sub(1)).collect()
}

/// Флаг из info: `v[0] && !stricmp(v, "1")` (.cpp:270-272,313-315).
fn info_flag_is_one(v: &str) -> bool {
    !v.is_empty() && stricmp_c(v, "1") == Ordering::Equal
}

/// `clientsstr`: `snprintf("%s\\%s", numcl, maxcl)` в буфер 64.
fn clients_str(info: &str) -> String {
    trunc_str(&format!("{}\\{}", info_value_for_key(info, "numcl"), info_value_for_key(info, "maxcl")), 64)
}

/// `pingstr`: `snprintf("%.f ms", ping * 1000)` в буфер 64.
fn ping_str(ping: f64) -> String {
    trunc_str(&format!("{:.0} ms", ping * 1000.0), 64)
}

// ---- server_t (.cpp:33-97) ----------------------------------------------------
/// Порт `server_t`. Поля-буферы C (256/64) — `String`, обрезанные как `Q_strncpy`.
#[derive(Debug, Clone, PartialEq)]
pub struct Server {
    pub adr: NetAdr,
    pub info: String,
    pub ping: f64,
    pub name: String,
    pub mapname: String,
    pub clientsstr: String,
    pub pingstr: String,
    pub have_password: bool,
    pub is_legacy: bool,
}

impl Default for Server {
    fn default() -> Self {
        Self {
            adr: NetAdr::unused(),
            info: String::new(),
            ping: 0.0,
            name: String::new(),
            mapname: String::new(),
            clientsstr: String::new(),
            pingstr: String::new(),
            have_password: false,
            is_legacy: false,
        }
    }
}

impl Server {
    /// Заполнение производных полей из `info` (общая часть C `Update` и
    /// `AddServerToList`, .cpp:264-272 / 307-315). Пинг здесь НЕ пересчитывается
    /// и legacy-делёж НЕ применяется — это специфика `AddServerToList`.
    fn fill_from_info(&mut self, src: &str) {
        let name = trunc_str(info_value_for_key(src, "host"), 64);
        let mapname = trunc_str(info_value_for_key(src, "map"), 64);
        let clients = clients_str(src);
        let pingstr = ping_str(self.ping);
        let have_password = info_flag_is_one(info_value_for_key(src, "password"));
        let is_legacy = info_flag_is_one(info_value_for_key(src, "legacy"));
        self.name = name;
        self.mapname = mapname;
        self.clientsstr = clients;
        self.pingstr = pingstr;
        self.have_password = have_password;
        self.is_legacy = is_legacy;
    }

    /// C: `NameCmpAscend` — `colorstricmp(name)`.
    pub fn name_cmp_ascend(&self, other: &Self) -> Ordering {
        color_stricmp_c(&self.name, &other.name)
    }
    pub fn name_cmp_descend(&self, other: &Self) -> Ordering {
        other.name_cmp_ascend(self)
    }
    /// C: `MapCmpAscend` — `stricmp(mapname)`.
    pub fn map_cmp_ascend(&self, other: &Self) -> Ordering {
        stricmp_c(&self.mapname, &other.mapname)
    }
    pub fn map_cmp_descend(&self, other: &Self) -> Ordering {
        other.map_cmp_ascend(self)
    }
    /// C: `ClientCmpAscend` — `atoi(Info_ValueForKey(info,"numcl"))`.
    pub fn num_clients(&self) -> i32 {
        atoi_c(info_value_for_key(&self.info, "numcl"))
    }
    pub fn client_cmp_ascend(&self, other: &Self) -> Ordering {
        self.num_clients().cmp(&other.num_clients())
    }
    pub fn client_cmp_descend(&self, other: &Self) -> Ordering {
        other.client_cmp_ascend(self)
    }
    /// C: `PingCmpAscend` — прямое сравнение float (NaN → Equal, как в C).
    pub fn ping_cmp_ascend(&self, other: &Self) -> Ordering {
        if self.ping > other.ping {
            Ordering::Greater
        } else if self.ping < other.ping {
            Ordering::Less
        } else {
            Ordering::Equal
        }
    }
    pub fn ping_cmp_descend(&self, other: &Self) -> Ordering {
        other.ping_cmp_ascend(self)
    }
}

// ---- CMenuGameListModel (.cpp:99-166, 218-323) --------------------------------

/// Колонки таблицы (.cpp:105: `havePassword, game, mapname, maxcl, ping`).
pub const NUM_COLUMNS: usize = 5;
pub const COL_LOCK: i32 = 0;
pub const COL_NAME: i32 = 1;
pub const COL_MAP: i32 = 2;
pub const COL_PLAYERS: i32 = 3;
pub const COL_PING: i32 = 4;

/// Настройка колонки из `_Init` (.cpp:456-460): `(заголовок, ширина, fixed)`.
/// Заголовки — ключи `L(...)` как в C.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColumnSetup {
    pub header_key: Option<&'static str>,
    pub width: f32,
    pub fixed: bool,
}
pub const TABLE_COLUMNS: [ColumnSetup; NUM_COLUMNS] = [
    ColumnSetup { header_key: None, width: 32.0, fixed: true },
    ColumnSetup { header_key: Some("Name"), width: 0.40, fixed: false },
    ColumnSetup { header_key: Some("GameUI_Map"), width: 0.25, fixed: false },
    ColumnSetup { header_key: Some("Players"), width: 100.0, fixed: true },
    ColumnSetup { header_key: Some("Ping"), width: 120.0, fixed: true },
];

/// Порт `CMenuGameListModel : CMenuBaseModel`.
#[derive(Debug, Clone)]
pub struct GameListModel {
    pub servers: Vec<Server>,
    /// `serversRefreshTime` — база расчёта пинга (секунды, `Sys_DoubleTime` шкала,
    /// выставляется также `Flush`'ем из `gpGlobals->time` — как в C, шкалы разные).
    pub servers_refresh_time: f64,
    sorting_column: i32,
    ascend: bool,
}

impl Default for GameListModel {
    fn default() -> Self {
        Self { servers: Vec::new(), servers_refresh_time: 0.0, sorting_column: -1, ascend: false }
    }
}

impl GameListModel {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn sorting_column(&self) -> i32 {
        self.sorting_column
    }
    pub fn ascend(&self) -> bool {
        self.ascend
    }
    pub fn columns(&self) -> usize {
        NUM_COLUMNS
    }
    pub fn rows(&self) -> usize {
        self.servers.len()
    }
    pub fn is_have_password(&self, line: usize) -> bool {
        self.servers.get(line).map(|s| s.have_password).unwrap_or(false)
    }

    /// `GetCellType`: колонка 0 — картинка (замок), остальные — текст.
    pub fn cell_type(&self, _line: usize, column: i32) -> CellType {
        if column == 0 {
            CellType::ImageAdditive
        } else {
            CellType::Text
        }
    }

    /// `GetCellText`: 0 → lock-арт если есть пароль иначе NULL; 1..4 → поля;
    /// прочее → NULL. Выход за `line` в C — UB, здесь `None`.
    pub fn cell_text(&self, line: usize, column: i32) -> Option<&str> {
        let s = self.servers.get(line)?;
        match column {
            0 => {
                if s.have_password {
                    Some(ART_BANNER_LOCK)
                } else {
                    None
                }
            }
            1 => Some(&s.name),
            2 => Some(&s.mapname),
            3 => Some(&s.clientsstr),
            4 => Some(&s.pingstr),
            _ => None,
        }
    }

    /// `GetCellColors` (.cpp:131-142): для legacy — `uiPromptTextColor`
    /// с `a *= 0.7`, force=true, вернуть true. Колонка в C игнорируется.
    /// Возвращаемое `Some((color, force))` ≡ C `true`, `None` ≡ C `false`.
    pub fn cell_colors(&self, line: usize, prompt_text_color: u32) -> Option<(u32, bool)> {
        let s = self.servers.get(line)?;
        if s.is_legacy {
            Some((dim_alpha(prompt_text_color), true))
        } else {
            None
        }
    }

    /// `Flush`: очистить список, `serversRefreshTime = gpGlobals->time`.
    pub fn flush(&mut self, engine_time: f64) {
        self.servers.clear();
        self.servers_refresh_time = engine_time;
    }

    /// `Sort` (.cpp:218-247) 1:1, включая причуду: `m_iSortingColumn`
    /// присваивается ДО проверки `-1`/колонки 0 и остаётся 0 при
    /// неподдерживаемой сортировке (возвращает false).
    pub fn sort(&mut self, column: i32, ascend: bool) -> bool {
        self.sorting_column = column;
        if column == -1 {
            return false;
        }
        self.ascend = ascend;
        match column {
            0 => false,
            1 => {
                self.servers.sort_by(|a, b| {
                    if ascend { a.name_cmp_ascend(b) } else { a.name_cmp_descend(b) }
                });
                true
            }
            2 => {
                self.servers.sort_by(|a, b| {
                    if ascend { a.map_cmp_ascend(b) } else { a.map_cmp_descend(b) }
                });
                true
            }
            3 => {
                self.servers.sort_by(|a, b| {
                    if ascend { a.client_cmp_ascend(b) } else { a.client_cmp_descend(b) }
                });
                true
            }
            4 => {
                self.servers.sort_by(|a, b| {
                    if ascend { a.ping_cmp_ascend(b) } else { a.ping_cmp_descend(b) }
                });
                true
            }
            _ => false,
        }
    }

    /// `Update` (.cpp:254-281): перегенерация строк из `info` (пинг и его
    /// legacy-делёж НЕ пересчитываются), затем ре-сортировка активной колонкой.
    /// Возвращает `servers.Count() != 0` (в C — снятие серости кнопки Join).
    pub fn update(&mut self) -> bool {
        for s in &mut self.servers {
            let info = s.info.clone();
            s.fill_from_info(&info);
        }
        if !self.servers.is_empty() {
            if self.sorting_column != -1 {
                let (c, a) = (self.sorting_column, self.ascend);
                self.sort(c, a);
            }
            true
        } else {
            false
        }
    }

    /// `AddServerToList` (.cpp:288-323):
    /// - дубль по целой `info` (stricmp со хранимым — уже обрезанным — значением) → игнор;
    /// - `ping = bound(0, now - serversRefreshTime, 9.999)`, legacy → `/2`;
    /// - при активной сортировке — ре-сортировка.
    /// Возвращает true, если сервер добавлен.
    pub fn add_server_to_list(&mut self, adr: NetAdr, info: &str, now: f64) -> bool {
        for s in &self.servers {
            if stricmp_c(&s.info, info) == Ordering::Equal {
                return false;
            }
        }
        let mut server = Server {
            adr,
            info: trunc_str(info, 256),
            ping: bound_f(0.0, now - self.servers_refresh_time, 9.999),
            ..Server::default()
        };
        // В C поля парсятся из исходного `info`, а не из обрезанной копии в server.info.
        server.fill_from_info(info);
        if server.is_legacy {
            server.ping /= 2.0;
            server.pingstr = ping_str(server.ping);
        }
        self.servers.push(server);
        if self.sorting_column != -1 {
            let (c, a) = (self.sorting_column, self.ascend);
            self.sort(c, a);
        }
        true
    }

    /// `OnActivateEntry(line)` — копия выбранного сервера для `Connect`
    /// (в C ссылка на элемент вектора; Rust — clone против borrow).
    pub fn on_activate_entry(&self, line: usize) -> Option<Server> {
        self.servers.get(line).cloned()
    }
}

/// `color.a = color.a * 0.7` для packed RGBA (CColor, alpha — byte 3):
/// `(a as f64 * 0.7) as u32`, затем `& 0xff` в ColorWrap-присваивании.
pub fn dim_alpha(rgba: u32) -> u32 {
    let a = ((rgba >> 24) & 0xff) as u32;
    let a = ((a as f64 * 0.7) as u32) & 0xff;
    (rgba & 0x00ff_ffff) | (a << 24)
}

// ---- CMenuServerBrowser (.cpp:168-211, 325-619) --------------------------------

/// Геометрия из `_VidInit`/`_Init` (.cpp:541, 488-492): `(x, y, w, h)`.
pub const GAME_LIST_RECT: (i32, i32, i32, i32) = (360, 230, -20, 465);
pub const PASSWORD_FIELD_RECT: (i32, i32, i32, i32) = (188, 140, 270, 32);
pub const PASSWORD_MAX_LENGTH: usize = 16;

/// Исход `Connect` (.cpp:325-358).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectOutcome {
    /// Сервер с паролем и диалог ещё не открыт: показана форма пароля.
    PasswordPrompt,
    /// Выполнены ClientJoin + `menu_connectionprogress menu server`.
    Joined,
}

/// Порт `CMenuServerBrowser : CMenuFramework`. Виджеты (кнопки, таблица,
/// свитч, поля, msgbox'ы, баннер) заменены состоянием: grayed-флаги,
/// `current_index`, `table_sorting_column`, `password`, `nat_is_nat`,
/// `banner`/`create_game_status`, `waiting_password`/`pending_server`
/// (статические `staticWaitingPassword`/`staticServerSelect`, .cpp:213-214).
#[derive(Debug, Clone)]
pub struct ServerBrowser {
    pub model: GameListModel,
    pub lan_only: bool,
    /// `refreshTime` (uiStatic.realTime-шкала, мс).
    pub refresh_time: i64,
    /// `refreshTime2` — гейт кнопки Refresh после internet-refresh (мс).
    pub refresh_time2: i64,
    pub join_game_grayed: bool,
    pub create_game_grayed: bool,
    pub refresh_grayed: bool,
    /// `gameList.GetCurrentIndex()`.
    pub current_index: usize,
    /// `CMenuTable::m_iSortingColumn` — НЕ путать с колонкой модели:
    /// таблица сбрасывает свою в -1, если модельная Sort вернула false.
    pub table_sorting_column: i32,
    /// Поле пароля (bHideInput, max 16, .cpp:487-492).
    pub password: String,
    /// Выбранный сервер на время диалога пароля (`staticServerSelect`).
    pub pending_server: Option<Server>,
    /// `staticWaitingPassword`.
    pub waiting_password: bool,
    /// Свитч cl_nat: false=Direct(0), true=NAT(1) (.cpp:465-466).
    pub nat_is_nat: bool,
    pub nat_select_color: u32,
    pub nat_fg_text_color: u32,
    /// Баннер/статус Create после `_VidInit` (.cpp:526-539).
    pub banner: &'static str,
    pub create_game_status: &'static str,
    pub nat_visible: bool,
    /// `WasInit()`/`IsVisible()` — гейты AddServerToList (.cpp:564-568).
    pub was_init: bool,
    pub visible: bool,
}

impl Default for ServerBrowser {
    fn default() -> Self {
        Self {
            model: GameListModel::default(),
            lan_only: false,
            refresh_time: 0,
            refresh_time2: 0,
            join_game_grayed: true, // AddButton(..., QMF_GRAYED) в _Init
            create_game_grayed: false,
            refresh_grayed: false,
            current_index: 0,
            table_sorting_column: -1,
            password: String::new(),
            pending_server: None,
            waiting_password: false,
            nat_is_nat: false,
            nat_select_color: UI_INPUT_FG_COLOR_DEFAULT,
            nat_fg_text_color: UI_INPUT_FG_COLOR_DEFAULT.wrapping_sub(0x00151515),
            banner: "",
            create_game_status: "",
            nat_visible: true,
            was_init: false,
            visible: false,
        }
    }
}

impl ServerBrowser {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_lan_only(&mut self, lan_only: bool) {
        self.lan_only = lan_only;
    }

    /// `ResetPing`: `serversRefreshTime = Sys_DoubleTime()`.
    pub fn reset_ping<E: EngineEnv>(&mut self, env: &E) {
        self.model.servers_refresh_time = env.double_time();
    }

    /// Ввод в поле пароля: обрезать до `iMaxLength` (виджет CMenuField,
    /// stub — см. NEEDS). `bHideInput`/`bAllowColorstrings` логики не несут.
    pub fn set_password_input(&mut self, s: &str) {
        self.password = trunc_str(s, PASSWORD_MAX_LENGTH + 1);
    }

    /// Сопоставление `CMenuTable::SetSortingColumn` (Table.h:64-70):
    /// модельная колонка может остаться (0), табличная сбрасывается в -1.
    pub fn set_table_sorting_column(&mut self, column: i32, ascend: bool) -> bool {
        let ok = self.model.sort(column, ascend);
        self.table_sorting_column = if ok { column } else { -1 };
        ok
    }

    /// `gameList.DisableSorting()` = `SetSortingColumn(-1)` (ascend=true по умолчанию).
    pub fn disable_sorting(&mut self) {
        self.set_table_sorting_column(-1, true);
    }

    /// `ClearList`: `Flush` + кнопка Join серая.
    pub fn clear_list<E: EngineEnv>(&mut self, env: &E) {
        self.model.flush(env.engine_time());
        self.join_game_grayed = true;
    }

    /// `RefreshList` (.cpp:376-395): ClearList; LAN — `localservers`;
    /// интернет — `internetservers` только если `realTime > refreshTime2`,
    /// + гейт Refresh на 4000мс (cl_nat) / 1000мс, + поджатие refreshTime
    /// к `realTime+20000` если дальше.
    pub fn refresh_list<E: EngineEnv>(&mut self, env: &mut E) {
        self.clear_list(env);
        if self.lan_only {
            env.client_cmd("localservers\n");
        } else if env.real_time_ms() > self.refresh_time2 {
            env.client_cmd("internetservers\n");
            let delay = if env.cvar_float("cl_nat") != 0.0 { 4000 } else { 1000 };
            self.refresh_time2 = env.real_time_ms() + delay;
            self.refresh_grayed = true;
            if env.real_time_ms() + 20000 < self.refresh_time {
                self.refresh_time = env.real_time_ms() + 20000;
            }
        }
    }

    /// `Draw` (.cpp:402-416): авто-refresh каждые 20с (комментарий в C врёт
    /// про 10с) + снятие серости Refresh по refreshTime2.
    pub fn draw<E: EngineEnv>(&mut self, env: &mut E) {
        if env.real_time_ms() > self.refresh_time {
            self.refresh_list(env);
            self.refresh_time = env.real_time_ms() + 20000;
        }
        if env.real_time_ms() > self.refresh_time2 {
            self.refresh_grayed = false;
        }
    }

    /// `JoinGame`: `OnActivateEntry(gameList.GetCurrentIndex())`.
    pub fn join_game<E: EngineEnv>(&mut self, env: &mut E) -> Option<ConnectOutcome> {
        let server = self.model.on_activate_entry(self.current_index)?;
        Some(self.connect(env, &server))
    }

    /// `Connect(server)` (.cpp:325-358), включая BUGBUG-комментарий C:
    /// ClientJoin не гарантированно возвращает, адрес известен лишь как netadr_t.
    pub fn connect<E: EngineEnv>(&mut self, env: &mut E, server: &Server) -> ConnectOutcome {
        // prevent refresh during connect
        self.refresh_time = env.real_time_ms() + 999999;
        if server.have_password {
            // if dialog window is still open, then user have entered the password
            if !self.waiting_password {
                self.pending_server = Some(server.clone());
                self.waiting_password = true;
                // askPassword.Show() — виджет, NEEDS
                return ConnectOutcome::PasswordPrompt;
            }
        } else {
            // remove password, as server don't require it
            env.cvar_set_string("password", "");
        }
        self.waiting_password = false;
        env.client_join(&server.adr);
        env.client_cmd("menu_connectionprogress menu server\n");
        ConnectOutcome::Joined
    }

    /// `askPassword.onPositive` (.cpp:494-501): cvar password = поле,
    /// очистить поле, `Connect(staticServerSelect)`.
    pub fn ask_password_positive<E: EngineEnv>(&mut self, env: &mut E) -> Option<ConnectOutcome> {
        let buf = self.password.clone();
        env.cvar_set_string("password", &buf);
        self.password.clear();
        let server = self.pending_server.clone()?;
        Some(self.connect(env, &server))
    }

    /// `askPassword.onNegative` (.cpp:503-510): cvar password = "",
    /// очистить поле, `staticWaitingPassword = false`.
    pub fn ask_password_negative<E: EngineEnv>(&mut self, env: &mut E) {
        env.cvar_set_string("password", "");
        self.password.clear();
        self.waiting_password = false;
    }

    /// Кнопка Create (`_Init`:442-440 SET_EVENT_MULTI):
    /// `public = lan_only ? 0 : 1`, затем `UI_CreateGame_Menu()`.
    pub fn create_game<E: EngineEnv>(&mut self, env: &mut E) {
        env.cvar_set_value("public", if self.lan_only { 0.0 } else { 1.0 });
        env.ui_create_game_menu();
    }

    /// `natOrDirect.onChanged` (.cpp:473-481): WriteCvar (`cl_nat` = индекс
    /// свитча 0/1), затем `ClearList(); RefreshList();` (RefreshList чистит
    /// список второй раз — как в C).
    pub fn nat_or_direct_changed<E: EngineEnv>(&mut self, env: &mut E) {
        env.cvar_set_value("cl_nat", if self.nat_is_nat { 1.0 } else { 0.0 });
        self.clear_list(env);
        self.refresh_list(env);
    }

    /// `_Init` (.cpp:423-519): виджеты/подписки — NEEDS; здесь только
    /// состояние: Create серая при отсутствии server.dll, Join серая
    /// (QMF_GRAYED), цвета свитча (`uiInputFgColor`, `-0x00151515` для fg).
    pub fn init<E: EngineEnv>(&mut self, env: &E) {
        self.was_init = true;
        self.join_game_grayed = true;
        if !env.check_game_dll() {
            self.create_game_grayed = true;
        }
        self.nat_select_color = env.input_fg_color();
        self.nat_fg_text_color = env.input_fg_color().wrapping_sub(0x00151515);
        self.table_sorting_column = -1;
    }

    /// `_VidInit` (.cpp:526-546): баннер/статус по lan_only, свитч виден
    /// только для интернета, refresh-таймеры = realTime+500.
    pub fn vid_init<E: EngineEnv>(&mut self, env: &E) {
        if self.lan_only {
            self.banner = ART_BANNER_LAN;
            self.create_game_status = "Create new LAN game";
            self.nat_visible = false;
        } else {
            self.banner = ART_BANNER_INET;
            self.create_game_status = "Create new Internet game";
            self.nat_visible = true;
        }
        self.refresh_time = env.real_time_ms() + 500;
        self.refresh_time2 = env.real_time_ms() + 500;
    }

    /// `Show` (.cpp:548-557): waiting=false, Flush, DisableSorting, Join серая.
    pub fn show<E: EngineEnv>(&mut self, env: &E) {
        self.visible = true;
        self.waiting_password = false;
        self.model.flush(env.engine_time());
        self.disable_sorting();
        self.join_game_grayed = true;
    }

    /// `CMenuServerBrowser::AddServerToList` (.cpp:559-573): фильтр по
    /// `gamedir` (stricmp), не init / не видимо — игнор. Join снимается с
    /// серости безусловно после гейтов (даже если модель отрезала дубль).
    /// Возвращает true, если модель реально добавила сервер.
    pub fn add_server_to_list<E: EngineEnv>(
        &mut self,
        env: &E,
        adr: NetAdr,
        info: &str,
    ) -> bool {
        if stricmp_c(env.game_folder(), info_value_for_key(info, "gamedir")) != Ordering::Equal {
            return false;
        }
        if !self.was_init {
            return false;
        }
        if !self.visible {
            return false;
        }
        let added = self.model.add_server_to_list(adr, info, env.double_time());
        self.join_game_grayed = false;
        added
    }

    /// Обёртка `CMenuGameListModel::Update` со стороны браузера:
    /// непустой список снимает серость Join (в C это делает сама модель).
    pub fn update(&mut self) -> bool {
        let any = self.model.update();
        if any {
            self.join_game_grayed = false;
        }
        any
    }
}

// ---- свободные точки входа (.cpp:580-646) --------------------------------------

/// `UI_ServerBrowser_Precache`: PIC_Load обоих баннеров.
pub fn ui_server_browser_precache<E: EngineEnv>(env: &mut E) {
    env.pic_load(ART_BANNER_INET);
    env.pic_load(ART_BANNER_LAN);
}

/// `UI_ServerBrowser_Menu` (.cpp:591-605): singleplayer-only → игнор;
/// демка + `cl_background` → bookkeeping, `stop`, Show. Возвращает shown.
pub fn ui_server_browser_menu<E: EngineEnv>(env: &mut E, browser: &mut ServerBrowser) -> bool {
    if env.gamemode_singleplayer_only() {
        return false;
    }
    if env.demo_playback() && env.cvar_float("cl_background") != 0.0 {
        env.demo_stop_bookkeeping();
        env.client_cmd("stop\n");
    }
    browser.show(env);
    true
}

/// `UI_InternetGames_Menu`: SetLANOnly(false) + ServerBrowser_Menu.
pub fn ui_internet_games_menu<E: EngineEnv>(env: &mut E, browser: &mut ServerBrowser) -> bool {
    browser.set_lan_only(false);
    ui_server_browser_menu(env, browser)
}

/// `UI_LanGame_Menu`: SetLANOnly(true) + ServerBrowser_Menu.
pub fn ui_lan_game_menu<E: EngineEnv>(env: &mut E, browser: &mut ServerBrowser) -> bool {
    browser.set_lan_only(true);
    ui_server_browser_menu(env, browser)
}

/// `UI_AddServerToList`: без `uiStatic.initialized` — игнор.
pub fn ui_add_server_to_list<E: EngineEnv>(
    env: &E,
    browser: &mut ServerBrowser,
    adr: NetAdr,
    info: &str,
    ui_initialized: bool,
) -> bool {
    if !ui_initialized {
        return false;
    }
    browser.add_server_to_list(env, adr, info)
}

/// `UI_MenuResetPing_f`: Con_Printf + ResetPing.
pub fn ui_menu_reset_ping<E: EngineEnv>(env: &E, browser: &mut ServerBrowser) {
    env.con_printf("UI_MenuResetPing_f\n");
    browser.reset_ping(env);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// Мок движка: фиксированные часы/cvar, журнал команд/событий.
    #[derive(Debug)]
    struct MockEnv {
        double: Cell<f64>,
        engine: Cell<f64>,
        real: Cell<i64>,
        cl_nat: Cell<f32>,
        cl_background: Cell<f32>,
        check_dll: bool,
        singleplayer: bool,
        demo: bool,
        folder: String,
        prompt_color: u32,
        input_color: u32,
        events: Vec<String>,
        cmds: Vec<String>,
        joins: Vec<NetAdr>,
        strings: Vec<(String, String)>,
        values: Vec<(String, f32)>,
        pics: Vec<String>,
        create_menu: Cell<bool>,
    }

    impl MockEnv {
        fn new() -> Self {
            Self {
                double: Cell::new(100.0),
                engine: Cell::new(100.0),
                real: Cell::new(10_000),
                cl_nat: Cell::new(0.0),
                cl_background: Cell::new(0.0),
                check_dll: true,
                singleplayer: false,
                demo: false,
                folder: "valve".into(),
                prompt_color: UI_PROMPT_TEXT_COLOR_DEFAULT,
                input_color: UI_INPUT_FG_COLOR_DEFAULT,
                events: Vec::new(),
                cmds: Vec::new(),
                joins: Vec::new(),
                strings: Vec::new(),
                values: Vec::new(),
                pics: Vec::new(),
                create_menu: Cell::new(false),
            }
        }
    }

    impl EngineEnv for MockEnv {
        fn double_time(&self) -> f64 { self.double.get() }
        fn engine_time(&self) -> f64 { self.engine.get() }
        fn real_time_ms(&self) -> i64 { self.real.get() }
        fn cvar_float(&self, name: &str) -> f32 {
            match name {
                "cl_nat" => self.cl_nat.get(),
                "cl_background" => self.cl_background.get(),
                _ => 0.0,
            }
        }
        fn cvar_set_string(&mut self, name: &str, v: &str) {
            self.strings.push((name.into(), v.into()));
        }
        fn cvar_set_value(&mut self, name: &str, v: f32) {
            self.values.push((name.into(), v));
        }
        fn client_cmd(&mut self, cmd: &str) {
            self.cmds.push(cmd.into());
            self.events.push(format!("cmd:{cmd}"));
        }
        fn client_join(&mut self, adr: &NetAdr) {
            self.joins.push(*adr);
        }
        fn pic_load(&mut self, p: &str) {
            self.pics.push(p.into());
        }
        fn check_game_dll(&self) -> bool { self.check_dll }
        fn game_folder(&self) -> &str { &self.folder }
        fn gamemode_singleplayer_only(&self) -> bool { self.singleplayer }
        fn demo_playback(&self) -> bool { self.demo }
        fn demo_stop_bookkeeping(&mut self) {
            self.events.push("demo_bookkeeping".into());
        }
        fn prompt_text_color(&self) -> u32 { self.prompt_color }
        fn input_fg_color(&self) -> u32 { self.input_color }
        fn ui_create_game_menu(&mut self) { self.create_menu.set(true); }
        fn con_printf(&self, _m: &str) {
            // метод &self: эффект ui_menu_reset_ping проверяем по reset_ping
        }
    }

    fn adr(port: u16) -> NetAdr {
        NetAdr::ipv4([127, 0, 0, 1], port)
    }
    fn info(extra: &str) -> String {
        format!(
            "\\host\\My Server\\map\\de_dust\\numcl\\3\\maxcl\\16\\gamedir\\valve{extra}"
        )
    }

    #[test]
    fn info_parsing() {
        let s = info("");
        assert_eq!(info_value_for_key(&s, "host"), "My Server");
        assert_eq!(info_value_for_key(&s, "map"), "de_dust");
        assert_eq!(info_value_for_key(&s, "missing"), "");
        assert_eq!(info_value_for_key(&s, "HOST"), ""); // регистрозависимо
        assert_eq!(info_value_for_key("host\\NoSlash", "host"), "NoSlash");
        assert_eq!(info_value_for_key("\\host", "host"), ""); // нет значения
        assert_eq!(info_value_for_key("\\host\\", "host"), "");
        assert_eq!(info_value_for_key("\\a\\1\\b\\2\nc\\3", "b"), "2"); // \n стоп
        assert_eq!(info_value_for_key("\\a\\1\\b\\2\nc\\3", "c"), "3");
        assert_eq!(info_value_for_key("", "host"), "");
    }

    #[test]
    fn atoi_and_stricmp() {
        assert_eq!(atoi_c("12x"), 12);
        assert_eq!(atoi_c("  -7 rest"), -7);
        assert_eq!(atoi_c("+"), 0);
        assert_eq!(atoi_c(""), 0);
        assert_eq!(atoi_c("999999999999999999999"), i32::MAX);
        assert_eq!(stricmp_c("AbC", "aBc"), Ordering::Equal);
        assert_eq!(stricmp_c("abc", "abd"), Ordering::Less);
        assert_eq!(color_stricmp_c("^2Ab", "aB"), Ordering::Equal);
        assert_eq!(color_stricmp_c("^1banana", "banana"), Ordering::Equal);
        assert_ne!(color_stricmp_c("^x", ""), Ordering::Equal); // ^x — не цвет
        assert_eq!(color_stricmp_c("^9", ""), Ordering::Equal);
    }

    #[test]
    fn add_server_fields_ping_and_legacy() {
        let mut m = GameListModel::default();
        m.servers_refresh_time = 100.0;
        assert!(m.add_server_to_list(adr(27015), &info(""), 100.0123));
        let s = &m.servers[0];
        assert_eq!(s.name, "My Server");
        assert_eq!(s.mapname, "de_dust");
        assert_eq!(s.clientsstr, "3\\16");
        assert!((s.ping - 0.0123).abs() < 1e-9);
        assert_eq!(s.pingstr, "12 ms");
        assert!(!s.have_password && !s.is_legacy);

        // пароль/legacy только при значении "1"
        let mut m2 = GameListModel::default();
        m2.servers_refresh_time = 0.0;
        let inf = "\\host\\H\\map\\M\\numcl\\1\\maxcl\\8\\password\\1\\legacy\\1";
        assert!(m2.add_server_to_list(adr(1), inf, 1.0));
        assert!(m2.servers[0].have_password);
        assert!(m2.servers[0].is_legacy);
        assert!((m2.servers[0].ping - 0.5).abs() < 1e-9); // 1.0 / 2
        assert_eq!(m2.servers[0].pingstr, "500 ms");

        let mut m3 = GameListModel::default();
        assert!(m3.add_server_to_list(adr(1), "\\host\\H\\password\\0\\legacy\\yes", 0.0));
        assert!(!m3.servers[0].have_password && !m3.servers[0].is_legacy);
    }

    #[test]
    fn ping_bound_and_dedup_and_truncation() {
        let mut m = GameListModel::default();
        m.servers_refresh_time = 0.0;
        // bound сверху 9.999
        assert!(m.add_server_to_list(adr(1), &info(""), 20.0));
        assert!((m.servers[0].ping - 9.999).abs() < 1e-9);
        assert_eq!(m.servers[0].pingstr, "9999 ms");
        // дубль по info целиком, case-insensitive
        let dup = info("").to_uppercase();
        assert!(!m.add_server_to_list(adr(2), &dup, 20.0));
        assert_eq!(m.rows(), 1);
        // обрезка имён 64 / info 256
        let long_host = "a".repeat(70);
        let inf = format!("\\host\\{long_host}");
        let mut m4 = GameListModel::default();
        assert!(m4.add_server_to_list(adr(3), &inf, 0.0));
        assert_eq!(m4.servers[0].name.len(), 63);
        let long_info = format!("\\host\\{}", "b".repeat(300));
        let mut m5 = GameListModel::default();
        assert!(m5.add_server_to_list(adr(3), &long_info, 0.0));
        assert_eq!(m5.servers[0].info.len(), 255);
    }

    fn srv(name: &str, map: &str, numcl: i32, ping: f64) -> Server {
        Server {
            info: format!("\\host\\{name}\\map\\{map}\\numcl\\{numcl}\\maxcl\\16"),
            ping,
            name: name.into(),
            mapname: map.into(),
            clientsstr: format!("{numcl}\\16"),
            pingstr: ping_str(ping),
            ..Server::default()
        }
    }

    #[test]
    fn sorting_all_columns() {
        let mut m = GameListModel::default();
        m.servers = vec![
            srv("cherry", "ze_map", 2, 0.030),
            srv("^1banana", "alpha_map", 10, 0.010),
            srv("Apple", "mid_map", 0, 0.020),
        ];
        // name colorstricmp asc: Apple, banana(^1 stripped), cherry
        assert!(m.sort(1, true));
        assert_eq!(m.servers[0].name, "Apple");
        assert_eq!(m.servers[1].name, "^1banana");
        assert!(m.sort(1, false));
        assert_eq!(m.servers[0].name, "cherry");
        // map stricmp
        assert!(m.sort(2, true));
        assert_eq!(m.servers[0].mapname, "alpha_map");
        // clients atoi
        assert!(m.sort(3, true));
        assert_eq!(m.servers[0].num_clients(), 0);
        assert_eq!(m.servers[2].num_clients(), 10);
        assert!(m.sort(3, false));
        assert_eq!(m.servers[0].num_clients(), 10);
        // ping
        assert!(m.sort(4, true));
        assert!((m.servers[0].ping - 0.010).abs() < 1e-12);
        assert!(m.sort(4, false));
        assert!((m.servers[0].ping - 0.030).abs() < 1e-12);
        // неподдерживаемые
        assert!(!m.sort(-1, true));
        assert_eq!(m.sorting_column(), -1);
        assert!(!m.sort(0, true)); // колонка замка
        assert_eq!(m.sorting_column(), 0); // причуда C сохранена
        assert!(!m.sort(7, true));
    }

    #[test]
    fn update_regenerates_and_resorts_flush() {
        let mut m = GameListModel::default();
        m.servers_refresh_time = 0.0;
        m.add_server_to_list(adr(1), "\\host\\B\\map\\m2\\numcl\\1\\maxcl\\8", 0.1);
        m.add_server_to_list(adr(2), "\\host\\A\\map\\m1\\numcl\\2\\maxcl\\8", 0.2);
        assert!(m.sort(1, true));
        assert_eq!(m.servers[0].name, "A");
        // меняем инфу первого: имя станет Z, clients 5\9
        m.servers[0].info = "\\host\\Zzz\\map\\newmap\\numcl\\5\\maxcl\\9\\password\\1".into();
        assert!(m.update());
        // после update — ресортировка: B перед Zzz
        assert_eq!(m.servers[1].name, "Zzz");
        assert_eq!(m.servers[1].mapname, "newmap");
        assert_eq!(m.servers[1].clientsstr, "5\\9");
        assert!(m.servers[1].have_password);
        assert_eq!(m.servers[1].pingstr, "200 ms"); // пинг не пересчитан
        let mut empty = GameListModel::default();
        assert!(!empty.update());
        empty.flush(42.0);
        assert_eq!(empty.servers_refresh_time, 42.0);
    }

    #[test]
    fn cells_and_colors() {
        let mut m = GameListModel::default();
        m.servers_refresh_time = 0.0;
        m.add_server_to_list(adr(1), "\\host\\H\\map\\M\\numcl\\1\\maxcl\\8\\password\\1\\legacy\\1", 0.0);
        m.add_server_to_list(adr(2), "\\host\\H2\\map\\M2\\numcl\\1\\maxcl\\8", 0.0);
        assert_eq!(m.columns(), 5);
        assert_eq!(m.rows(), 2);
        assert_eq!(m.cell_type(0, 0), CellType::ImageAdditive);
        assert_eq!(m.cell_type(0, 3), CellType::Text);
        assert_eq!(m.cell_text(0, 0), Some(ART_BANNER_LOCK));
        assert_eq!(m.cell_text(1, 0), None);
        assert_eq!(m.cell_text(0, 1), Some("H"));
        assert_eq!(m.cell_text(0, 4), Some("0 ms"));
        assert_eq!(m.cell_text(0, 5), None);
        assert_eq!(m.cell_text(99, 1), None);
        assert!(m.is_have_password(0) && !m.is_have_password(1));
        // legacy: alpha 255*0.7 -> 178 (0xB2)
        assert_eq!(
            m.cell_colors(0, UI_PROMPT_TEXT_COLOR_DEFAULT),
            Some((0xB2F0B418, true))
        );
        assert_eq!(m.cell_colors(1, UI_PROMPT_TEXT_COLOR_DEFAULT), None);
        assert_eq!(TABLE_COLUMNS[1].header_key, Some("Name"));
        assert_eq!(TABLE_COLUMNS[0].width, 32.0);
    }

    #[test]
    fn browser_gating_gamedir_init_visible() {
        let mut env = MockEnv::new();
        let mut b = ServerBrowser::new();
        // не init
        assert!(!b.add_server_to_list(&env, adr(1), &info("")));
        env.check_dll = true;
        b.init(&env);
        // не visible
        assert!(!b.add_server_to_list(&env, adr(1), &info("")));
        b.visible = true;
        // gamedir не совпал
        let wrong = info("").replace("valve", "cstrike");
        assert!(!b.add_server_to_list(&env, adr(1), &wrong));
        assert!(b.join_game_grayed);
        // совпал (другой кейс на входе — stricmp)
        assert!(b.add_server_to_list(&env, adr(1), &info("")));
        assert!(!b.join_game_grayed);
        // дубль: модель отказала, но Join всё равно ungrayed (как в C)
        b.join_game_grayed = true;
        assert!(!b.add_server_to_list(&env, adr(9), &info("")));
        assert!(!b.join_game_grayed);
        assert_eq!(b.model.rows(), 1);
    }

    #[test]
    fn refresh_list_lan_inet_throttle_and_draw() {
        let mut env = MockEnv::new();
        let mut b = ServerBrowser::new();
        b.model.add_server_to_list(adr(1), &info(""), 0.0);
        b.set_lan_only(true);
        b.refresh_list(&mut env);
        assert_eq!(env.cmds, vec!["localservers\n".to_string()]);
        assert_eq!(b.model.rows(), 0); // ClearList внутри
        assert!(b.join_game_grayed);

        // интернет: ещё не due (refresh_time2 в будущем) — только ClearList
        b.set_lan_only(false);
        b.refresh_time2 = env.real_time_ms() + 5000;
        b.model.add_server_to_list(adr(1), &info(""), env.double_time());
        let n = env.cmds.len();
        b.refresh_list(&mut env);
        assert_eq!(env.cmds.len(), n);
        assert_eq!(b.model.rows(), 0);

        // due: internetservers, гейт 1000 (cl_nat=0), refresh_time поджат
        env.real.set(b.refresh_time2 + 1);
        b.refresh_time = env.real_time_ms() + 60_000;
        b.refresh_list(&mut env);
        assert_eq!(env.cmds.last().unwrap(), "internetservers\n");
        assert!(b.refresh_grayed);
        assert_eq!(b.refresh_time2, env.real_time_ms() + 1000);
        assert_eq!(b.refresh_time, env.real_time_ms() + 20000);

        // cl_nat=1 → гейт 4000
        env.cl_nat.set(1.0);
        env.real.set(b.refresh_time2 + 1);
        b.refresh_list(&mut env);
        assert_eq!(b.refresh_time2, env.real_time_ms() + 4000);

        // draw: refresh_time due → refresh_list (ставит refreshTime2 в будущее
        // и серость Refresh), затем refresh_time=+20000; в том же Draw серость
        // ещё НЕ снята, так как realTime <= только что выставленный refreshTime2.
        env.real.set(b.refresh_time + 1);
        b.draw(&mut env);
        assert_eq!(b.refresh_time, env.real_time_ms() + 20000);
        assert!(b.refresh_grayed);
        // следующий Draw после refreshTime2: refresh_time ещё не due, серость снята
        env.real.set(b.refresh_time2 + 1);
        b.draw(&mut env);
        assert!(!b.refresh_grayed);
    }

    #[test]
    fn connect_no_password_and_password_flow() {
        let mut env = MockEnv::new();
        let mut b = ServerBrowser::new();
        let plain = srv("Plain", "m", 1, 0.01);
        let mut p = srv("Locked", "m", 1, 0.01);
        p.have_password = true;
        p.adr = adr(27016);

        // без пароля: cvar password="", join, connectionprogress, refreshTime += 999999
        assert_eq!(b.connect(&mut env, &plain), ConnectOutcome::Joined);
        assert_eq!(env.strings.last().unwrap(), &("password".into(), "".into()));
        assert_eq!(env.joins.len(), 1);
        assert_eq!(env.cmds.last().unwrap(), "menu_connectionprogress menu server\n");
        assert_eq!(b.refresh_time, env.real_time_ms() + 999999);
        assert!(!b.waiting_password);

        // с паролем: первый вызов — только промпт
        env.joins.clear();
        assert_eq!(b.connect(&mut env, &p), ConnectOutcome::PasswordPrompt);
        assert!(b.waiting_password);
        assert!(env.joins.is_empty());
        assert_eq!(b.pending_server.as_ref().unwrap().adr, adr(27016));

        // positive: cvar из поля, поле очищено, join состоялся
        b.set_password_input("secret");
        assert_eq!(b.ask_password_positive(&mut env), Some(ConnectOutcome::Joined));
        assert_eq!(env.strings.last().unwrap(), &("password".into(), "secret".into()));
        assert!(b.password.is_empty());
        assert_eq!(env.joins, vec![adr(27016)]);
        assert!(!b.waiting_password);

        // negative: cvar="", поле очищено, waiting=false, без join
        assert_eq!(b.connect(&mut env, &p), ConnectOutcome::PasswordPrompt);
        b.set_password_input("abc");
        let nj = env.joins.len();
        b.ask_password_negative(&mut env);
        assert_eq!(env.strings.last().unwrap(), &("password".into(), "".into()));
        assert!(b.password.is_empty() && !b.waiting_password);
        assert_eq!(env.joins.len(), nj);
    }

    #[test]
    fn password_field_truncates_to_16() {
        let mut b = ServerBrowser::new();
        b.set_password_input("12345678901234567890");
        assert_eq!(b.password.len(), 16);
    }

    #[test]
    fn init_vidinit_show_and_table_sorting() {
        let mut env = MockEnv::new();
        let mut b = ServerBrowser::new();
        env.check_dll = false;
        b.init(&env);
        assert!(b.create_game_grayed); // нет server.dll
        assert!(b.join_game_grayed);

        b.set_lan_only(true);
        b.vid_init(&env);
        assert_eq!(b.banner, ART_BANNER_LAN);
        assert_eq!(b.create_game_status, "Create new LAN game");
        assert!(!b.nat_visible);
        assert_eq!(b.refresh_time, env.real_time_ms() + 500);
        assert_eq!(b.refresh_time2, env.real_time_ms() + 500);
        // цвета свитча: fg = input - 0x00151515
        assert_eq!(b.nat_fg_text_color, UI_INPUT_FG_COLOR_DEFAULT.wrapping_sub(0x00151515));

        b.set_lan_only(false);
        b.vid_init(&env);
        assert_eq!(b.banner, ART_BANNER_INET);
        assert!(b.nat_visible);

        // табличная сортировка: колонка 0 — модель помнит 0, таблица -1
        assert!(!b.set_table_sorting_column(0, true));
        assert_eq!(b.model.sorting_column(), 0);
        assert_eq!(b.table_sorting_column, -1);
        assert!(b.set_table_sorting_column(1, true));
        assert_eq!(b.table_sorting_column, 1);

        // show: всё сброшено
        b.model.add_server_to_list(adr(1), &info(""), 0.0);
        b.waiting_password = true;
        b.show(&env);
        assert!(b.visible && b.join_game_grayed && !b.waiting_password);
        assert_eq!(b.model.rows(), 0);
        assert_eq!(b.model.sorting_column(), -1);
        assert_eq!(b.model.servers_refresh_time, env.engine_time());
    }

    #[test]
    fn create_game_and_nat_changed() {
        let mut env = MockEnv::new();
        let mut b = ServerBrowser::new();
        b.set_lan_only(true);
        b.create_game(&mut env);
        assert_eq!(env.values.last().unwrap(), &("public".into(), 0.0));
        assert!(env.create_menu.get());
        b.set_lan_only(false);
        b.create_game(&mut env);
        assert_eq!(env.values.last().unwrap(), &("public".into(), 1.0));

        // NAT: WriteCvar cl_nat=1, ClearList+RefreshList (internet due)
        b.nat_is_nat = true;
        b.refresh_time2 = 0;
        b.model.add_server_to_list(adr(1), &info(""), 0.0);
        b.nat_or_direct_changed(&mut env);
        assert_eq!(env.values.last().unwrap(), &("cl_nat".into(), 1.0));
        assert_eq!(env.cmds.last().unwrap(), "internetservers\n");
        assert_eq!(b.model.rows(), 0);

        b.nat_is_nat = false;
        b.nat_or_direct_changed(&mut env);
        assert_eq!(env.values.last().unwrap(), &("cl_nat".into(), 0.0));
    }

    #[test]
    fn free_entry_points() {
        let mut env = MockEnv::new();
        let mut b = ServerBrowser::new();
        ui_server_browser_precache(&mut env);
        assert_eq!(env.pics, vec![ART_BANNER_INET.to_string(), ART_BANNER_LAN.to_string()]);

        // singleplayer-only → не показываем
        env.singleplayer = true;
        assert!(!ui_lan_game_menu(&mut env, &mut b));
        assert!(b.lan_only && !b.visible);
        env.singleplayer = false;

        // демка + cl_background: bookkeeping ДО stop
        env.demo = true;
        env.cl_background.set(1.0);
        assert!(ui_internet_games_menu(&mut env, &mut b));
        assert!(!b.lan_only && b.visible);
        assert_eq!(env.events[0], "demo_bookkeeping");
        assert_eq!(env.events[1], "cmd:stop\n");

        // ui_add_server_to_list гейт initialized
        b.init(&env);
        assert!(!ui_add_server_to_list(&env, &mut b, adr(1), &info(""), false));
        assert!(ui_add_server_to_list(&env, &mut b, adr(1), &info(""), true));

        // reset ping
        env.double.set(777.0);
        ui_menu_reset_ping(&env, &mut b);
        assert_eq!(b.model.servers_refresh_time, 777.0);
    }

    #[test]
    fn netadr_layout() {
        use std::mem::{offset_of, size_of, align_of};
        assert_eq!(offset_of!(NetAdr, typ), 0);
        assert_eq!(offset_of!(NetAdr, ip), 4);
        assert_eq!(offset_of!(NetAdr, ipx), 8);
        assert_eq!(offset_of!(NetAdr, port), 18);
        assert_eq!(size_of::<NetAdr>(), 20);
        assert_eq!(align_of::<NetAdr>(), 4);
        assert_eq!(NetAdr::ipv4([1, 2, 3, 4], 27015).port, 27015);
    }

    #[test]
    fn join_game_uses_current_index() {
        let mut env = MockEnv::new();
        let mut b = ServerBrowser::new();
        b.init(&env);
        b.visible = true;
        b.add_server_to_list(&env, adr(1111), &info(""));
        let second = info("").replace("My Server", "Second");
        b.add_server_to_list(&env, adr(2222), &second);
        b.current_index = 1;
        assert_eq!(b.join_game(&mut env), Some(ConnectOutcome::Joined));
        assert_eq!(env.joins, vec![adr(2222)]);
        b.current_index = 9;
        assert_eq!(b.join_game(&mut env), None);
    }
}
