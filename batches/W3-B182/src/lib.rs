//! W3-B182 — порт `xash3d/mainui/menus/CreateGame.cpp` (342 строки):
//! меню создания мультиплеерной игры (`menu_creategame`).
//!
//! Реальная логика оригинала:
//! - [`MapListModel::update`] (`CMenuMapListModel::Update`) — загрузка
//!   `maps.lst`, разбор пар токенов «имя — описание» через движковый
//!   `COM_ParseFile`, слот 0 = «GameUI_RandomMap», обрезание ячеек до
//!   63 символов (`Q_strncpy(..., 64)`), серение кнопки Done при пустом
//!   списке, сброс `uiStatic.needMapListUpdate` только при успехе.
//! - [`CreateGameMenu::begin`] (`CMenuCreateGame::Begin`) — выбор карты
//!   (слот 0 = `RandomLong(1, rows)`), проверка `IsMapValid`, завершение
//!   текущего сервера при `host_serverstate`, выставление cvar-ов
//!   (`deathmatch=1`, `defaultmap`, `sv_nat`), `WriteCvar` полей в порядке
//!   password → hostname → hltv → maxplayers, затем ветки dedicated
//!   (`WriteServerConfig(servercfgfile)` + `ChangeInstance("#<gamefolder>")`)
//!   и listen (`exec lservercfgfile`, повторный `maxplayers` после
//!   `wait;wait;wait`, `map <escaped>`).
//! - [`CreateGameMenu::init`] (`_Init`) — поля/чекбоксы/кнопки/таблица,
//!   клампы `maxClients` в `onChanged` (≤1 → «2») и `onCvarGet` (≤1 → «16»),
//!   порядок элементов, исключение HLTV из меню (закомментирован в C++),
//!   исключение dedicated на Android/iPhone/Sailfish.
//! - [`CreateGameMenu::vid_init`] (`_VidInit`) — координаты/прямоугольники,
//!   скрытие NAT при `public == 0`.
//! - [`ui_create_game_precache`] / [`ui_create_game_menu`] / `reload`.
//!
//! Engine-зависимости оригинала (`EngFuncs::*`, `COM_LoadFile/ParseFile`,
//! `Com_EscapeCommand`, `Con_Printf`, `gMenu.m_gameinfo`) свёрнуты в
//! трейт [`CreateGameEngine`] (dedup: реальный — `mainui/Utils.h` +
//! `engine/common`). Элементы меню (`CMenuField`, `CMenuCheckBox`,
//! `CMenuPicButton`, `CMenuTable`, `CMenuYesNoMessageBox`, `uiStatic`) —
//! минимальные локальные типы, помечены `dedup`.
//!
//! Отклонения от C++ (безопасность, семантика сохранена):
//! - проверка индекса в `Begin`: C++ пропускает `item == UI_MAXGAMES` и
//!   читает `mapName[rows]` при `RandomLong(1, rows) == rows`
//!   (`Com_RandomLong` включительно) — UB/устаревший слот; здесь выход
//!   за `rows` — no-op (в C++ пустая ячейка в итоге давала
//!   `!IsMapValid` → тот же no-op).
//! - буферы `char[64]`/`char[256]` заменены `String` с той же обрезкой
//!   (63 / 255 символов).
//! - `L("...")` (локализация mainui) не резолвится: в полях хранятся
//!   ключи/строки как в C++ (интегратор подставит перевод).
//! - `maps.lst` грузится как `String` (C++ — байты + `COM_FreeFile`;
//!   у нас владение RAII через `String`).

#![allow(non_camel_case_types, non_snake_case, dead_code)]



// =====================================================================
// Константы оригинала
// =====================================================================

/// C: `#define ART_BANNER "gfx/shell/head_creategame"`.
pub const ART_BANNER: &str = "gfx/shell/head_creategame";

/// C: `#define UI_MAXGAMES 1024` (`mainui/BaseMenu.h:37`).
pub const UI_MAXGAMES: usize = 1024;

/// Размер ячейки таблицы карт в C++: `char mapName[UI_MAXGAMES][64]` —
/// `Q_strncpy(..., 64)` копирует не более 63 символов (+ '\0').
pub const MAP_CELL_SIZE: usize = 64;
pub const MAP_CELL_MAX_CHARS: usize = MAP_CELL_SIZE - 1;

/// C: `#define UI_MAX_FIELD_LINE 256` (`controls/Field.h`) — буфер поля,
/// `SetBuffer` режет до 255 символов.
pub const UI_MAX_FIELD_LINE: usize = 256;

/// C: `QM_SMALLFONT` (`mainui/font/FontRenderer.h`, без `CLIENT_DLL` = 1).
pub const QM_SMALLFONT: u32 = 1;

/// C: `ADD_MENU( menu_creategame, ... )`.
pub const MENU_NAME: &str = "menu_creategame";

/// Pic-ключи кнопок (`mainui/BtnsBMPTable.h`, dedup — enum живёт там).
pub const PC_DONE: &str = "PC_DONE";
pub const PC_CANCEL: &str = "PC_CANCEL";
pub const PC_ADV_OPT: &str = "PC_ADV_OPT";

/// C: ложная/истинная ветки `ClientCmd(TRUE/FALSE, ...)` в `Begin`.
pub const CLIENT_CMD_NOW: bool = true;
pub const CLIENT_CMD_NEXT_FRAME: bool = false;

// =====================================================================
// dedup: GameMode (реальный — `mainui/Primitive.h:38-43`)
// =====================================================================

/// dedup: `enum { GAME_NORMAL=0, GAME_SINGLEPLAYER_ONLY, GAME_MULTIPLAYER_ONLY }`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GameMode {
    #[default]
    Normal = 0,
    SinglePlayerOnly = 1,
    MultiplayerOnly = 2,
}

pub const GAME_NORMAL: GameMode = GameMode::Normal;
pub const GAME_SINGLEPLAYER_ONLY: GameMode = GameMode::SinglePlayerOnly;
pub const GAME_MULTIPLAYER_ONLY: GameMode = GameMode::MultiplayerOnly;

// =====================================================================
// dedup: трейт движка (реальный `EngFuncs` — `mainui/Utils.h`)
// =====================================================================

/// dedup: всё, что CreateGame.cpp берёт из движка/mainui вне этого файла.
///
/// Методы — точные аналоги вызовов оригинала; реализация — у интегратора.
pub trait CreateGameEngine {
    /// C: `EngFuncs::RandomLong(1, rows)` — включительно с обоих концов
    /// (`engine/common/random.c:94-117`).
    fn random_long(&self, low: i32, high: i32) -> i32;
    /// C: `EngFuncs::IsMapValid(mapName)`.
    fn is_map_valid(&self, map_name: &str) -> bool;
    /// C: `EngFuncs::GetCvarFloat(name)`.
    fn get_cvar_float(&self, name: &str) -> f32;
    /// C: `EngFuncs::GetCvarString(name)`.
    fn get_cvar_string(&self, name: &str) -> String;
    /// C: `EngFuncs::CvarSetValue(name, value)`.
    fn cvar_set_value(&self, name: &str, value: f32);
    /// C: `EngFuncs::CvarSetString(name, value)`.
    fn cvar_set_string(&self, name: &str, value: &str);
    /// C: `EngFuncs::HostEndGame(msg)`.
    fn host_end_game(&self, msg: &str);
    /// C: `EngFuncs::PlayBackgroundTrack(NULL, NULL)` — аргументы в файле
    /// всегда null.
    fn play_background_track(&self);
    /// C: `EngFuncs::WriteServerConfig(file)`.
    fn write_server_config(&self, file: &str);
    /// C: `EngFuncs::ChangeInstance(cmd, msg)`.
    fn change_instance(&self, cmd: &str, msg: &str);
    /// C: `EngFuncs::ClientCmd(execute_now, cmd)`.
    fn client_cmd(&self, execute_now: bool, cmd: &str);

    /// C: `EngFuncs::CreateMapsList(TRUE)` — пересоздать список карт.
    fn create_maps_list(&self, force_update: bool) -> bool;
    /// C: `EngFuncs::COM_LoadFile("maps.lst", NULL)` (+ `COM_FreeFile` —
    /// здесь владение через `String`). `None` = файл не открыт.
    fn load_file(&self, name: &str) -> Option<String>;
    /// C: `EngFuncs::COM_ParseFile(data, token)` — возвращает токен и
    /// смещение (в байтах от начала `data`) сразу за токеном; `None` —
    /// конец файла (C++ возвращает NULL). dedup: тело —
    /// `engine/common/common.c:31-…`.
    fn parse_file(&self, data: &str) -> Option<(String, usize)>;
    /// C: `EngFuncs::PIC_Load(ART_BANNER)`.
    fn pic_load(&self, name: &str);
    /// C: `Con_Printf(...)`.
    fn con_printf(&self, msg: &str);
    /// C: `gMenu.m_gameinfo.gamefolder`.
    fn game_folder(&self) -> String;
    /// C: `UI_AdvServerOptions_IsAvailable()` (функция mainui, не движка).
    fn adv_server_options_available(&self) -> bool;

    /// C: `Com_EscapeCommand(out, old, len)` (`engine/common/con_utils.c:1540`)
    /// — default-реализация байт-в-байт: `"` → `\"`, при
    /// `cmd_scripting != 0` ещё `$` → `$$`; бюджет `len` уменьшается на
    /// каждый выведенный символ (включая ведущий `\`), проверка бюджета —
    /// в начале цикла по очередному входному символу.
    fn escape_command(&self, old: &str, len: usize) -> String {
        let scripting = self.get_cvar_float("cmd_scripting") != 0.0;
        let mut out = String::new();
        let mut budget = len as i64;
        for c in old.chars() {
            if budget <= 1 {
                break;
            }
            if c == '"' {
                out.push('\\');
                budget -= 1;
            }
            if scripting && c == '$' {
                out.push('$');
                budget -= 1;
            }
            out.push(c);
            budget -= 1;
        }
        out
    }
}

/// C `atoi`: пропуск whitespace, необязательный знак, десятичные цифры;
/// нет цифр — 0. Переполнение в C — UB; здесь насыщение до диапазона i32.
pub fn c_atoi(s: &str) -> i32 {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && matches!(bytes[i], b' ' | b'\t' | b'\n' | b'\x0b' | b'\x0c' | b'\r') {
        i += 1;
    }
    let mut neg = false;
    if i < bytes.len() && (bytes[i] == b'-' || bytes[i] == b'+') {
        neg = bytes[i] == b'-';
        i += 1;
    }
    let mut v: i64 = 0;
    let mut any = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        any = true;
        v = v.saturating_mul(10).saturating_add((bytes[i] - b'0') as i64);
        if v > (i32::MAX as i64) + 1 {
            // дальше только насыщение; знак применим ниже
            v = (i32::MAX as i64) + 1;
        }
        i += 1;
    }
    if !any {
        return 0;
    }
    let v = if neg { -v } else { v };
    v.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// `Q_strncpy(dst, src, 64)` для ячейки карты: до 63 символов.
fn copy_cell(dst: &mut String, src: &str) {
    dst.clear();
    dst.extend(src.chars().take(MAP_CELL_MAX_CHARS));
}

// =====================================================================
// dedup: минимальные элементы меню
// (реальные — controls/{Field,CheckBox,PicButton,Table,YesNoMessageBox}.h,
//  BaseMenu.h; здесь — только поля, которые трогает CreateGame.cpp)
// =====================================================================

/// dedup: выравнивание поля (реальный `eTextAlignment` в BaseItem).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAlignment {
    #[default]
    Left,
    Center,
}

/// dedup: прямоугольник элемента (`CMenuBaseItem::SetRect`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
}

/// dedup: `CMenuField` (`controls/Field.h`) — только используемое в файле:
/// имя, `iMaxLength`, `bNumbersOnly`, `bHideInput`, `eTextAlignment`,
/// буфер, линковка cvar-а типа `CVAR_STRING` (`Field::LinkCvar`).
#[derive(Debug, Clone, Default)]
pub struct MenuField {
    pub name: String,
    pub max_length: usize,
    pub numbers_only: bool,
    pub hide_input: bool,
    pub text_alignment: TextAlignment,
    pub buffer: String,
    pub cvar: Option<String>,
    pub rect: Rect,
}

impl MenuField {
    pub fn new() -> Self {
        Self::default()
    }
    /// C: `LinkCvar(name)` (для поля — `CVAR_STRING`).
    pub fn link_cvar(&mut self, name: &str) {
        self.cvar = Some(name.to_string());
    }
    /// C: `SetBuffer` — `Q_strncpy(szBuffer, buffer, 256)` (до 255).
    pub fn set_buffer(&mut self, buffer: &str) {
        self.buffer.clear();
        self.buffer.extend(buffer.chars().take(UI_MAX_FIELD_LINE - 1));
    }
    /// C: `GetBuffer()`.
    pub fn get_buffer(&self) -> &str {
        &self.buffer
    }
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.rect = Rect::new(x, y, w, h);
    }
    /// C: `CMenuEditable::WriteCvar` для `CVAR_STRING`
    /// (`controls/Editable.cpp:141-152`): без onCvarWrite — записать
    /// содержимое в связанный cvar строкой. Нет линковки — no-op.
    pub fn write_cvar(&self, engine: &dyn CreateGameEngine) {
        if let Some(name) = &self.cvar {
            engine.cvar_set_string(name, &self.buffer);
        }
    }
}

/// dedup: `CMenuCheckBox` (`controls/CheckBox.h`) — `bChecked`,
/// `SetNameAndStatus`, линковка `CVAR_VALUE` (float 0/1), видимость.
#[derive(Debug, Clone, Default)]
pub struct MenuCheckBox {
    pub name: String,
    pub status: String,
    pub checked: bool,
    pub cvar: Option<String>,
    pub visible: bool,
    pub coord: (i32, i32),
}

impl MenuCheckBox {
    pub fn new() -> Self {
        // как конструктор C++: элемент видим до _VidInit
        Self { visible: true, ..Self::default() }
    }
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.name = name.to_string();
        self.status = status.to_string();
    }
    /// C: `LinkCvar(name)` (для чекбокса — `CVAR_VALUE`).
    pub fn link_cvar(&mut self, name: &str) {
        self.cvar = Some(name.to_string());
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.coord = (x, y);
    }
    pub fn hide(&mut self) {
        self.visible = false;
    }
    pub fn show(&mut self) {
        self.visible = true;
    }
    /// C: `WriteCvar` для `CVAR_VALUE`: `CvarSetValue(name, checked)`.
    pub fn write_cvar(&self, engine: &dyn CreateGameEngine) {
        if let Some(name) = &self.cvar {
            engine.cvar_set_value(name, if self.checked { 1.0 } else { 0.0 });
        }
    }
}

/// dedup: `CMenuPicButton` — имя/статус/картинка, `SetGrayed`.
#[derive(Debug, Clone, Default)]
pub struct MenuPicButton {
    pub name: String,
    pub status: String,
    pub picture: String,
    pub grayed: bool,
    /// C: `done->onReleasedClActive = msgBox.MakeOpenEvent()` — Done
    /// открывает yes/no-диалог, а не стартует игру напрямую.
    pub opens_msg_box: bool,
}

impl MenuPicButton {
    pub fn new(name: &str, status: &str, picture: &str) -> Self {
        Self {
            name: name.to_string(),
            status: status.to_string(),
            picture: picture.to_string(),
            grayed: false,
            opens_msg_box: false,
        }
    }
    pub fn set_grayed(&mut self, grayed: bool) {
        self.grayed = grayed;
    }
}

/// dedup: колонка `CMenuTable` (`SetupColumn(index, name, width)`).
#[derive(Debug, Clone, Default)]
pub struct TableColumn {
    pub index: usize,
    pub name: String,
    pub width: f32,
}

/// dedup: `CMenuTable` — размер шрифта, колонки, модель, текущий индекс,
/// прямоугольник. Данные — в [`MapListModel`].
#[derive(Debug, Clone, Default)]
pub struct MenuTable {
    pub char_size: u32,
    pub columns: Vec<TableColumn>,
    pub rect: Rect,
    pub current_index: i32,
}

impl MenuTable {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_char_size(&mut self, size: u32) {
        self.char_size = size;
    }
    pub fn setup_column(&mut self, index: usize, name: &str, width: f32) {
        if let Some(col) = self.columns.iter_mut().find(|c| c.index == index) {
            col.name = name.to_string();
            col.width = width;
        } else {
            self.columns.push(TableColumn {
                index,
                name: name.to_string(),
                width,
            });
        }
    }
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.rect = Rect::new(x, y, w, h);
    }
    /// C: `GetCurrentIndex()`.
    pub fn get_current_index(&self) -> i32 {
        self.current_index
    }
    pub fn set_current_index(&mut self, index: i32) {
        self.current_index = index;
    }
}

/// dedup: `CMenuYesNoMessageBox` — текст и привязка positive-кнопки.
#[derive(Debug, Clone, Default)]
pub struct MenuYesNoMessageBox {
    pub message: String,
    /// C: `msgBox.onPositive = Begin` — да = [`CreateGameMenu::begin`].
    pub on_positive_is_begin: bool,
    /// C: `msgBox.Link(this)`.
    pub linked: bool,
}

impl MenuYesNoMessageBox {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_message(&mut self, message: &str) {
        self.message = message.to_string();
    }
}

/// dedup: `uiStatic` (`mainui/BaseMenu.h`) — здесь только флаг,
/// который трогает этот файл.
#[derive(Debug, Clone, Copy, Default)]
pub struct UiStatic {
    pub need_map_list_update: bool,
}

// =====================================================================
// CMenuMapListModel
// =====================================================================

/// Порт `CMenuMapListModel : CMenuBaseModel` (CreateGame.cpp:34-54, 169-209).
///
/// `map_name`/`maps_description` — `char[1024][64]` в оригинале;
/// `m_iNumItems` — число занятых строк (включая слот 0 «RandomMap»).
#[derive(Debug, Clone)]
pub struct MapListModel {
    pub map_name: Vec<String>,
    pub maps_description: Vec<String>,
    pub num_items: i32,
}

impl Default for MapListModel {
    fn default() -> Self {
        Self {
            map_name: vec![String::new(); UI_MAXGAMES],
            maps_description: vec![String::new(); UI_MAXGAMES],
            num_items: 0,
        }
    }
}

impl MapListModel {
    pub fn new() -> Self {
        Self::default()
    }
    /// C: `GetColumns() == 2`.
    pub fn get_columns(&self) -> i32 {
        2
    }
    /// C: `GetRows() == m_iNumItems`.
    pub fn get_rows(&self) -> i32 {
        self.num_items
    }
    /// C: `GetCellText(line, column)` — колонка 0: имя карты,
    /// 1: описание; иначе NULL.
    pub fn get_cell_text(&self, line: i32, column: i32) -> Option<&str> {
        if line < 0 || line as usize >= UI_MAXGAMES {
            return None;
        }
        match column {
            0 => Some(&self.map_name[line as usize]),
            1 => Some(&self.maps_description[line as usize]),
            _ => None,
        }
    }

    /// C: `CMenuMapListModel::Update()` — в C++ пишет в глобал
    /// `uiCreateGame.done` и `uiStatic`; здесь оба — параметрами
    /// (`done_grayed` — `uiCreateGame.done.SetGrayed(...)`).
    pub fn update(
        model: &mut MapListModel,
        engine: &dyn CreateGameEngine,
        ui_static: &mut UiStatic,
        done_grayed: &mut bool,
    ) {
        if !ui_static.need_map_list_update {
            return;
        }

        // C: `!CreateMapsList(TRUE) || (afile = COM_LoadFile(...)) == NULL`
        // — короткое замыкание: при провале CreateMapsList файл не грузится.
        let text = if !engine.create_maps_list(true) {
            None
        } else {
            engine.load_file("maps.lst")
        };
        let text = match text {
            Some(t) => t,
            None => {
                *done_grayed = true;
                model.num_items = 0;
                engine.con_printf("Cmd_GetMapsList: can't open maps.lst\n");
                return;
            }
        };

        copy_cell(&mut model.map_name[0], "GameUI_RandomMap"); // L(...)
        model.maps_description[0].clear();

        let mut num_maps: usize = 1;
        let mut offset: usize = 0;
        while let Some((token, consumed)) = engine.parse_file(&text[offset..]) {
            offset += consumed;
            if num_maps >= UI_MAXGAMES {
                break;
            }
            copy_cell(&mut model.map_name[num_maps], &token);
            match engine.parse_file(&text[offset..]) {
                Some((token2, consumed2)) => {
                    offset += consumed2;
                    copy_cell(&mut model.maps_description[num_maps], &token2);
                }
                None => {
                    // неожиданный конец файла: описание = имя карты,
                    // и numMaps НЕ увеличивается (карта не попадает в список)
                    let name = model.map_name[num_maps].clone();
                    copy_cell(&mut model.maps_description[num_maps], &name);
                    break;
                }
            }
            num_maps += 1;
        }

        if num_maps - 1 == 0 {
            *done_grayed = true;
        }
        model.num_items = num_maps as i32;
        // COM_FreeFile — RAII у String.
        ui_static.need_map_list_update = false;
    }
}

// =====================================================================
// CMenuCreateGame
// =====================================================================

/// Порт `CMenuCreateGame : CMenuFramework` (CreateGame.cpp:56-83, 92-341).
pub struct CreateGameMenu {
    /// C: `mapsDescriptionPtr[UI_MAXGAMES]` — объявлено в классе, но в
    /// файле нигде не используется (данные живут в модели). Сохранено
    /// для полноты; интегратор может выкинуть при дедупе.
    pub maps_description_ptr: Vec<String>,

    pub max_clients: MenuField,
    pub host_name: MenuField,
    pub password: MenuField,
    pub nat: MenuCheckBox,
    pub hltv: MenuCheckBox,
    pub dedicated_server: MenuCheckBox,

    pub msg_box: MenuYesNoMessageBox,
    pub maps_list: MenuTable,
    pub maps_list_model: MapListModel,
    pub done: MenuPicButton,
    pub adv_options: MenuPicButton,

    /// C: `banner.SetPicture(ART_BANNER)` (`CMenuFramework::banner`).
    pub banner_picture: String,
    /// `uiStatic` (dedup) — флаг обновления списка карт.
    pub ui_static: UiStatic,
    /// Порядок элементов в кадре (имена — как перечисления в `_Init`).
    pub items: Vec<&'static str>,
    /// Показ/скрытие меню (`Show()`/`Hide()` каркаса; здесь только флаг).
    pub shown: bool,
}

impl Default for CreateGameMenu {
    fn default() -> Self {
        Self {
            maps_description_ptr: vec![String::new(); UI_MAXGAMES],
            max_clients: MenuField::new(),
            host_name: MenuField::new(),
            password: MenuField::new(),
            nat: MenuCheckBox::new(),
            hltv: MenuCheckBox::new(),
            dedicated_server: MenuCheckBox::new(),
            msg_box: MenuYesNoMessageBox::new(),
            maps_list: MenuTable::new(),
            maps_list_model: MapListModel::new(),
            done: MenuPicButton::default(),
            adv_options: MenuPicButton::default(),
            banner_picture: String::new(),
            ui_static: UiStatic::default(),
            items: Vec::new(),
            shown: false,
        }
    }
}

impl CreateGameMenu {
    pub fn new() -> Self {
        Self::default()
    }

    /// C: `CMenuCreateGame::Begin` — старт игры с выбранной картой.
    /// Вызывается positive-кнопкой msgBox и (через onReleasedClActive
    /// Done) после подтверждения.
    pub fn begin(&mut self, engine: &dyn CreateGameEngine) {
        let item = self.maps_list.get_current_index();
        if item < 0 || item > UI_MAXGAMES as i32 {
            return;
        }
        let rows = self.maps_list_model.get_rows();
        if rows < 1 {
            return; // отклонение: в C++ — чтение mapName[0..] при пустом списке
        }

        let map_name: String = if item == 0 {
            // RandomLong inclusive в [1, rows]; значение == rows в C++
            // читает ещё не занятую ячейку — здесь это no-op (см. шапку).
            let idx = engine.random_long(1, rows);
            if idx < 0 || idx >= rows {
                return;
            }
            self.maps_list_model.map_name[idx as usize].clone()
        } else {
            if item >= rows {
                return; // отклонение: C++ читает устаревшую ячейку за rows
            }
            self.maps_list_model.map_name[item as usize].clone()
        };

        if !engine.is_map_valid(&map_name) {
            return; // bad map
        }

        if engine.get_cvar_float("host_serverstate") != 0.0 {
            if engine.get_cvar_float("maxplayers") == 1.0 {
                engine.host_end_game("end of the game");
            } else {
                engine.host_end_game("starting new server");
            }
        }

        engine.cvar_set_value("deathmatch", 1.0); // start deathmatch as default
        engine.cvar_set_string("defaultmap", &map_name);
        let sv_nat = if engine.get_cvar_float("public") != 0.0 {
            if self.nat.checked { 1.0 } else { 0.0 }
        } else {
            0.0
        };
        engine.cvar_set_value("sv_nat", sv_nat);

        // порядок WriteCvar — 1:1 с оригиналом
        self.password.write_cvar(engine);
        self.host_name.write_cvar(engine);
        self.hltv.write_cvar(engine);
        self.max_clients.write_cvar(engine);

        engine.play_background_track();

        if self.dedicated_server.checked {
            engine.write_server_config(&engine.get_cvar_string("servercfgfile"));

            let cmd = format!("#{}", engine.game_folder());

            // NOTE: dedicated server will be executed "defaultmap"
            // from engine after restarting
            engine.change_instance(&cmd, "Starting dedicated server...\n");
        } else {
            engine.write_server_config(&engine.get_cvar_string("lservercfgfile"));

            let cmd = format!("exec {}\n", engine.get_cvar_string("lservercfgfile"));
            engine.client_cmd(CLIENT_CMD_NOW, &cmd);

            // dirty listenserver config form old xash may rewrite maxplayers
            engine.cvar_set_value("maxplayers", c_atoi(self.max_clients.get_buffer()) as f32);

            let escaped = engine.escape_command(&map_name, 256);

            // hack: wait three frames allowing server to completely shutdown,
            // reapply maxplayers and start new map
            let cmd = format!(
                "endgame;menu_connectionprogress localserver;wait;wait;wait;maxplayers {};latch;map {}\n",
                c_atoi(self.max_clients.get_buffer()),
                escaped
            );
            engine.client_cmd(CLIENT_CMD_NEXT_FRAME, &cmd);
        }
    }

    /// C: `_Init()` — настройка элементов.
    ///
    /// `include_dedicated` — зеркало `#if !(defined(__ANDROID__) ||
    /// TARGET_OS_IPHONE || defined(__SAILFISH__))` (см. [`dedicated_item_included`]).
    pub fn init(&mut self, engine: &dyn CreateGameEngine, include_dedicated: bool) {
        self.ui_static.need_map_list_update = true;
        self.banner_picture = ART_BANNER.to_string();

        self.nat.set_name_and_status("NAT", "Use NAT Bypass instead of direct mode");
        self.nat.checked = true;

        self.dedicated_server.set_name_and_status(
            "Dedicated server",
            "faster, but you can't join the server from this machine",
        );

        self.hltv.set_name_and_status("HLTV", "Enable HLTV mode in Multiplayer");
        self.hltv.link_cvar("hltv");

        // add them here, so "done" button can be used by mapsListModel::Update
        self.items.push("background");
        self.items.push("banner");

        self.adv_options =
            MenuPicButton::new("Adv. Options", "Open the game advanced options menu", PC_ADV_OPT);
        self.adv_options.set_grayed(!engine.adv_server_options_available());
        self.items.push("adv_options");

        self.done = MenuPicButton::new("GameUI_OK", "Start the multiplayer game", PC_DONE);
        self.done.opens_msg_box = true; // onReleasedClActive = msgBox.MakeOpenEvent()
        self.items.push("done");

        self.maps_list.set_char_size(QM_SMALLFONT);
        self.maps_list.setup_column(0, "GameUI_Map", 0.5);
        self.maps_list.setup_column(1, "Title", 0.5);

        self.host_name.name = "GameUI_ServerName".to_string();
        self.host_name.max_length = 28;
        self.host_name.link_cvar("hostname");

        self.max_clients.max_length = 3;
        self.max_clients.numbers_only = true;
        self.max_clients.name = "GameUI_MaxPlayers".to_string();
        self.max_clients.link_cvar("maxplayers");

        self.password.name = "GameUI_Password".to_string();
        self.password.max_length = 16;
        self.password.text_alignment = TextAlignment::Center;
        self.password.hide_input = true;
        self.password.link_cvar("sv_password");

        self.msg_box.on_positive_is_begin = true; // msgBox.onPositive = Begin
        self.msg_box.set_message("Starting a new game will exit any current game, OK to exit?");
        self.msg_box.linked = true; // msgBox.Link(this)

        self.items.push("cancel"); // AddButton(GameUI_Cancel, ..., PC_CANCEL, Hide)
        self.items.push("host_name");
        self.items.push("max_clients");
        self.items.push("password");
        if include_dedicated {
            self.items.push("dedicated_server");
        }
        // HLTV not yet supported — AddItem(hltv) закомментирован в C++
        self.items.push("nat");
        self.items.push("maps_list");
    }

    /// `maxClients.onChanged` (CreateGame.cpp:250-261): пустой буфер —
    /// выход; ≤1 → «2»; >32 → «32».
    pub fn max_clients_on_changed(field: &mut MenuField) {
        if field.get_buffer().is_empty() {
            return;
        }
        let players = c_atoi(field.get_buffer());
        if players <= 1 {
            field.set_buffer("2");
        } else if players > 32 {
            field.set_buffer("32");
        }
    }

    /// `maxClients.onCvarGet` (CreateGame.cpp:262-272): пустой буфер
    /// обрабатывается как 0; ≤1 → «16»; >32 → «32».
    pub fn max_clients_on_cvar_get(field: &mut MenuField) {
        let players = c_atoi(field.get_buffer());
        if players <= 1 {
            field.set_buffer("16");
        } else if players > 32 {
            field.set_buffer("32");
        }
    }

    /// C: `_VidInit()` — координаты, rect-ы, видимость NAT по `public`.
    pub fn vid_init(&mut self, engine: &dyn CreateGameEngine) {
        self.nat.set_coord(72, 585);
        if engine.get_cvar_float("public") == 0.0 {
            self.nat.hide();
        } else {
            self.nat.show();
        }

        self.hltv.set_coord(72, 635);
        self.dedicated_server.set_coord(72, 685);

        self.maps_list.set_rect(590, 230, -20, 465);

        self.host_name.set_rect(350, 260, 205, 32);
        self.max_clients.set_rect(350, 360, 205, 32);
        self.password.set_rect(350, 460, 205, 32);
    }

    /// C: `Reload()` — обновить модель списка карт.
    pub fn reload(&mut self, engine: &dyn CreateGameEngine) {
        // disjoint-поля: можно заимствовать по отдельности
        let done_grayed = &mut self.done.grayed;
        MapListModel::update(
            &mut self.maps_list_model,
            engine,
            &mut self.ui_static,
            done_grayed,
        );
    }

    /// C: `UI_CreateGame_Menu` — показ меню, если режим не singleplayer-only.
    pub fn menu_entry(&mut self, gamemode: GameMode) -> bool {
        if gamemode == GameMode::SinglePlayerOnly {
            return false;
        }
        self.shown = true; // uiCreateGame.Show()
        true
    }

    pub fn hide(&mut self) {
        self.shown = false;
    }
}

/// Зеркало `#if !(defined(__ANDROID__) || TARGET_OS_IPHONE ||
/// defined(__SAILFISH__))` для [`CreateGameMenu::init`].
pub fn dedicated_item_included() -> bool {
    !cfg!(any(
        target_os = "android",
        target_os = "ios",
        target_os = "tvos",
        target_os = "visionos"
    ))
}

/// C: `UI_CreateGame_Precache()` — `PIC_Load(ART_BANNER)`.
pub fn ui_create_game_precache(engine: &dyn CreateGameEngine) {
    engine.pic_load(ART_BANNER);
}

/// C: `UI_CreateGame_Menu()` для готового меню (см. также
/// [`CreateGameMenu::menu_entry`]).
pub fn ui_create_game_menu(menu: &mut CreateGameMenu, gamemode: GameMode) -> bool {
    menu.menu_entry(gamemode)
}

// =====================================================================
// Тесты
// =====================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Mock {
        floats: HashMap<String, f32>,
        strings: HashMap<String, String>,
        log: RefCell<Vec<String>>,
        maps_lst: Option<String>,
        create_ok: bool,
        valid_maps: Vec<String>,
        random_value: RefCell<i32>,
        adv_available: bool,
        load_calls: RefCell<usize>,
    }

    impl Mock {
        fn new() -> Self {
            Self {
                create_ok: true,
                valid_maps: vec![
                    "crossfire".into(),
                    "db_2aztecan".into(),
                    "de_dust2".into(),
                    "cs_747".into(),
                ],
                ..Self::default()
            }
        }
        fn note(&self, s: String) {
            self.log.borrow_mut().push(s);
        }
        fn find(&self, needle: &str) -> bool {
            self.log.borrow().iter().any(|l| l.contains(needle))
        }
        fn index_of(&self, needle: &str) -> Option<usize> {
            self.log.borrow().iter().position(|l| l.contains(needle))
        }
    }

    impl CreateGameEngine for Mock {
        fn random_long(&self, low: i32, high: i32) -> i32 {
            self.note(format!("random_long:{low}:{high}"));
            *self.random_value.borrow()
        }
        fn is_map_valid(&self, map_name: &str) -> bool {
            self.note(format!("is_map_valid:{map_name}"));
            self.valid_maps.iter().any(|m| m == map_name)
        }
        fn get_cvar_float(&self, name: &str) -> f32 {
            *self.floats.get(name).unwrap_or(&0.0)
        }
        fn get_cvar_string(&self, name: &str) -> String {
            self.strings.get(name).cloned().unwrap_or_default()
        }
        fn cvar_set_value(&self, name: &str, value: f32) {
            self.note(format!("cvar_set_value:{name}={value}"));
        }
        fn cvar_set_string(&self, name: &str, value: &str) {
            self.note(format!("cvar_set_string:{name}={value}"));
        }
        fn host_end_game(&self, msg: &str) {
            self.note(format!("host_end_game:{msg}"));
        }
        fn play_background_track(&self) {
            self.note("play_background_track".into());
        }
        fn write_server_config(&self, file: &str) {
            self.note(format!("write_server_config:{file}"));
        }
        fn change_instance(&self, cmd: &str, msg: &str) {
            self.note(format!("change_instance:{cmd}|{msg}"));
        }
        fn client_cmd(&self, execute_now: bool, cmd: &str) {
            self.note(format!("client_cmd:{execute_now}:{cmd}"));
        }
        fn create_maps_list(&self, force: bool) -> bool {
            self.note(format!("create_maps_list:{force}"));
            self.create_ok
        }
        fn load_file(&self, name: &str) -> Option<String> {
            *self.load_calls.borrow_mut() += 1;
            self.note(format!("load_file:{name}"));
            self.maps_lst.clone()
        }
        fn parse_file(&self, data: &str) -> Option<(String, usize)> {
            // упрощённый COM_ParseFile: whitespace + "quoted" + \\"
            let bytes = data.as_bytes();
            let mut i = 0;
            while i < bytes.len() && bytes[i] <= b' ' {
                i += 1;
            }
            if i >= bytes.len() {
                return None;
            }
            if bytes[i] == b'"' {
                i += 1;
                let start = i;
                let mut out = String::new();
                while i < bytes.len() {
                    if bytes[i] == b'\\' && i + 1 < bytes.len() && bytes[i + 1] == b'"' {
                        out.push_str(&data[i + 1..i + 2]);
                        i += 2;
                        continue;
                    }
                    if bytes[i] == b'"' {
                        let _ = start;
                        return Some((out, i + 1));
                    }
                    // берём по одному символу (UTF-8 безопасно на след. границе)
                    let ch_len = data[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
                    out.push_str(&data[i..i + ch_len]);
                    i += ch_len;
                }
                return Some((out, i));
            }
            let start = i;
            while i < bytes.len() && bytes[i] > b' ' {
                i += 1;
            }
            Some((data[start..i].to_string(), i))
        }
        fn pic_load(&self, name: &str) {
            self.note(format!("pic_load:{name}"));
        }
        fn con_printf(&self, msg: &str) {
            self.note(format!("con_printf:{msg}"));
        }
        fn game_folder(&self) -> String {
            "valve".into()
        }
        fn adv_server_options_available(&self) -> bool {
            self.adv_available
        }
    }

    fn menu_with_maps(mock: &Mock) -> CreateGameMenu {
        let mut m = CreateGameMenu::new();
        m.init(mock, true);
        m.reload(mock);
        m
    }

    #[test]
    fn update_parses_pairs_and_random_slot() {
        let mut mock = Mock::new();
        mock.maps_lst = Some(
            "crossfire \"Crossfire (32)\"\nde_dust2 \"Dust II\"\n".to_string(),
        );
        let mut m = menu_with_maps(&mock);
        assert_eq!(m.maps_list_model.get_columns(), 2);
        assert_eq!(m.maps_list_model.get_rows(), 3);
        assert_eq!(m.maps_list_model.get_cell_text(0, 0), Some("GameUI_RandomMap"));
        assert_eq!(m.maps_list_model.get_cell_text(0, 1), Some(""));
        assert_eq!(m.maps_list_model.get_cell_text(1, 0), Some("crossfire"));
        assert_eq!(m.maps_list_model.get_cell_text(1, 1), Some("Crossfire (32)"));
        assert_eq!(m.maps_list_model.get_cell_text(2, 0), Some("de_dust2"));
        assert_eq!(m.maps_list_model.get_cell_text(2, 99), None);
        assert!(!m.ui_static.need_map_list_update);
        assert!(!m.done.grayed);
        // второй reload без флага — no-op (create_maps_list не зовётся снова)
        let before = mock.log.borrow().len();
        m.reload(&mock);
        assert_eq!(mock.log.borrow().len(), before);
    }

    #[test]
    fn update_failure_short_circuits_and_keeps_flag() {
        let mut mock = Mock::new();
        mock.create_ok = false;
        mock.maps_lst = Some("crossfire X".into());
        let mut m = CreateGameMenu::new();
        m.init(&mock, true);
        m.reload(&mock);
        assert_eq!(m.maps_list_model.get_rows(), 0);
        assert!(m.done.grayed);
        assert!(mock.find("can't open maps.lst"));
        assert_eq!(*mock.load_calls.borrow(), 0); // короткое замыкание ||
        assert!(m.ui_static.need_map_list_update); // флаг не сброшен
    }

    #[test]
    fn update_missing_file_grays_done() {
        let mut mock = Mock::new();
        mock.maps_lst = None;
        let mut m = CreateGameMenu::new();
        m.init(&mock, true);
        m.reload(&mock);
        assert_eq!(*mock.load_calls.borrow(), 1);
        assert_eq!(m.maps_list_model.get_rows(), 0);
        assert!(m.done.grayed);
    }

    #[test]
    fn update_odd_trailing_token_excluded() {
        let mut mock = Mock::new();
        mock.maps_lst = Some("crossfire CF de_dust2".to_string());
        let m = menu_with_maps(&mock);
        // de_dust2 получила описание=имя, но numMaps не вырос → rows=2
        assert_eq!(m.maps_list_model.get_rows(), 2);
        assert_eq!(m.maps_list_model.get_cell_text(2, 1), Some("de_dust2"));
    }

    #[test]
    fn update_empty_file_only_random_slot_and_grays() {
        let mut mock = Mock::new();
        mock.maps_lst = Some(String::new());
        let m = menu_with_maps(&mock);
        assert_eq!(m.maps_list_model.get_rows(), 1);
        assert!(m.done.grayed); // !(numMaps-1)
    }

    #[test]
    fn update_truncates_cells_to_63() {
        let mut mock = Mock::new();
        let long = "a".repeat(70);
        mock.maps_lst = Some(format!("{long} desc"));
        let m = menu_with_maps(&mock);
        assert_eq!(m.maps_list_model.get_cell_text(1, 0).unwrap().chars().count(), 63);
    }

    #[test]
    fn max_clients_clamps() {
        let mut f = MenuField::new();
        f.set_buffer("");
        CreateGameMenu::max_clients_on_changed(&mut f);
        assert_eq!(f.get_buffer(), "");
        f.set_buffer("1");
        CreateGameMenu::max_clients_on_changed(&mut f);
        assert_eq!(f.get_buffer(), "2");
        f.set_buffer("99");
        CreateGameMenu::max_clients_on_changed(&mut f);
        assert_eq!(f.get_buffer(), "32");
        f.set_buffer("16");
        CreateGameMenu::max_clients_on_changed(&mut f);
        assert_eq!(f.get_buffer(), "16");

        let mut f = MenuField::new();
        f.set_buffer("");
        CreateGameMenu::max_clients_on_cvar_get(&mut f);
        assert_eq!(f.get_buffer(), "16"); // atoi("")=0 → 16
        f.set_buffer("0");
        CreateGameMenu::max_clients_on_cvar_get(&mut f);
        assert_eq!(f.get_buffer(), "16");
        f.set_buffer("64");
        CreateGameMenu::max_clients_on_cvar_get(&mut f);
        assert_eq!(f.get_buffer(), "32");
    }

    fn base_mock() -> Mock {
        let mut mock = Mock::new();
        mock.maps_lst = Some("crossfire CF de_dust2 D2".into());
        mock.strings.insert("lservercfgfile".into(), "lserver.cfg".into());
        mock.strings.insert("servercfgfile".into(), "server.cfg".into());
        mock
    }

    #[test]
    fn begin_listen_full_sequence() {
        let mut mock = base_mock();
        let mut m = menu_with_maps(&mock);
        m.maps_list.set_current_index(2); // de_dust2
        m.password.set_buffer("secret");
        m.host_name.set_buffer("My Server");
        m.max_clients.set_buffer("20");
        m.nat.checked = true;
        mock.log.borrow_mut().clear();
        mock.floats.insert("public".into(), 1.0);
        m.begin(&mock);
        let log = mock.log.borrow().join("\n");
        assert!(log.contains("cvar_set_value:deathmatch=1"), "{log}");
        assert!(log.contains("cvar_set_string:defaultmap=de_dust2"), "{log}");
        assert!(log.contains("cvar_set_value:sv_nat=1"), "{log}");
        // порядок WriteCvar: password → hostname → hltv → maxplayers
        let p = mock.index_of("sv_password=secret").unwrap();
        let h = mock.index_of("hostname=My Server").unwrap();
        let t = mock.index_of("cvar_set_value:hltv=0").unwrap();
        let mp = mock.index_of("maxplayers=20").unwrap();
        assert!(p < h && h < t && t < mp, "{log}");
        assert!(log.contains("play_background_track"), "{log}");
        assert!(log.contains("write_server_config:lserver.cfg"), "{log}");
        assert!(log.contains("client_cmd:true:exec lserver.cfg\n"), "{log}");
        assert!(log.contains(
            "client_cmd:false:endgame;menu_connectionprogress localserver;wait;wait;wait;maxplayers 20;latch;map de_dust2\n"
        ), "{log}");
    }

    #[test]
    fn begin_dedicated_branch() {
        let mock = base_mock();
        let mut m = menu_with_maps(&mock);
        m.maps_list.set_current_index(1);
        m.dedicated_server.checked = true;
        mock.log.borrow_mut().clear();
        m.begin(&mock);
        let log = mock.log.borrow().join("\n");
        assert!(log.contains("write_server_config:server.cfg"), "{log}");
        assert!(log.contains("change_instance:#valve|Starting dedicated server...\n"), "{log}");
        assert!(!log.contains("client_cmd"), "{log}");
    }

    #[test]
    fn begin_invalid_map_is_noop() {
        let mock = base_mock();
        let mut m = menu_with_maps(&mock);
        m.maps_list_model.map_name[1] = "nope_map".into();
        m.maps_list.set_current_index(1);
        mock.log.borrow_mut().clear();
        m.begin(&mock);
        let log = mock.log.borrow().join("\n");
        assert!(log.contains("is_map_valid:nope_map"), "{log}");
        assert!(!log.contains("cvar_set"), "{log}");
        assert!(!log.contains("client_cmd"), "{log}");
    }

    #[test]
    fn begin_random_slot_uses_random_long() {
        let mock = base_mock();
        *mock.random_value.borrow_mut() = 2;
        let mut m = menu_with_maps(&mock);
        m.maps_list.set_current_index(0);
        mock.log.borrow_mut().clear();
        m.begin(&mock);
        let log = mock.log.borrow().join("\n");
        assert!(log.contains("random_long:1:3"), "{log}");
        assert!(log.contains("defaultmap=de_dust2"), "{log}");
    }

    #[test]
    fn begin_bad_indices_are_noop() {
        let mock = base_mock();
        let mut m = menu_with_maps(&mock);
        for idx in [-1, UI_MAXGAMES as i32 + 1, 99] {
            m.maps_list.set_current_index(idx);
            mock.log.borrow_mut().clear();
            m.begin(&mock);
            assert!(!mock.find("defaultmap"), "idx={idx}");
        }
    }

    #[test]
    fn begin_host_serverstate_messages() {
        // maxplayers == 1 → "end of the game"
        let mut mock = base_mock();
        mock.floats.insert("host_serverstate".into(), 1.0);
        mock.floats.insert("maxplayers".into(), 1.0);
        let mut m = menu_with_maps(&mock);
        m.maps_list.set_current_index(1);
        mock.log.borrow_mut().clear();
        m.begin(&mock);
        assert!(mock.find("host_end_game:end of the game"));

        // maxplayers != 1 → "starting new server"
        let mut mock = base_mock();
        mock.floats.insert("host_serverstate".into(), 1.0);
        mock.floats.insert("maxplayers".into(), 8.0);
        let mut m = menu_with_maps(&mock);
        m.maps_list.set_current_index(1);
        mock.log.borrow_mut().clear();
        m.begin(&mock);
        assert!(mock.find("host_end_game:starting new server"));
    }

    #[test]
    fn begin_sv_nat_zero_when_not_public() {
        let mut mock = base_mock();
        mock.floats.insert("public".into(), 0.0);
        let mut m = menu_with_maps(&mock);
        m.maps_list.set_current_index(1);
        m.nat.checked = true;
        mock.log.borrow_mut().clear();
        m.begin(&mock);
        assert!(mock.find("cvar_set_value:sv_nat=0"));
    }

    #[test]
    fn init_layout_and_items() {
        let mock = Mock::new(); // adv unavailable
        let mut m = CreateGameMenu::new();
        m.init(&mock, true);
        assert!(m.ui_static.need_map_list_update);
        assert_eq!(m.banner_picture, ART_BANNER);
        assert!(m.nat.checked);
        assert_eq!(m.nat.name, "NAT");
        assert_eq!(m.dedicated_server.name, "Dedicated server");
        assert_eq!(m.hltv.cvar.as_deref(), Some("hltv"));
        assert!(m.adv_options.grayed);
        assert!(m.done.opens_msg_box);
        assert_eq!(m.maps_list.char_size, QM_SMALLFONT);
        assert_eq!(m.maps_list.columns.len(), 2);
        assert_eq!(m.maps_list.columns[0].width, 0.5);
        assert_eq!(m.host_name.max_length, 28);
        assert_eq!(m.host_name.cvar.as_deref(), Some("hostname"));
        assert!(m.max_clients.numbers_only);
        assert_eq!(m.max_clients.max_length, 3);
        assert_eq!(m.max_clients.cvar.as_deref(), Some("maxplayers"));
        assert_eq!(m.password.max_length, 16);
        assert!(m.password.hide_input);
        assert_eq!(m.password.text_alignment, TextAlignment::Center);
        assert!(m.msg_box.on_positive_is_begin && m.msg_box.linked);
        assert!(m.msg_box.message.contains("Starting a new game"));
        assert_eq!(
            m.items,
            vec![
                "background", "banner", "adv_options", "done", "cancel",
                "host_name", "max_clients", "password", "dedicated_server",
                "nat", "maps_list"
            ]
        );
        assert!(!m.items.contains(&"hltv")); // не поддерживается — не добавлен

        let mut m2 = CreateGameMenu::new();
        m2.init(&mock, false);
        assert!(!m2.items.contains(&"dedicated_server"));
    }

    #[test]
    fn vid_init_coords_and_nat_visibility() {
        let mock = Mock::new();
        let mut m = CreateGameMenu::new();
        m.vid_init(&mock); // public == 0
        assert!(!m.nat.visible);
        assert_eq!(m.nat.coord, (72, 585));
        assert_eq!(m.hltv.coord, (72, 635));
        assert_eq!(m.dedicated_server.coord, (72, 685));
        assert_eq!(m.maps_list.rect, Rect::new(590, 230, -20, 465));
        assert_eq!(m.host_name.rect, Rect::new(350, 260, 205, 32));

        let mut mock = Mock::new();
        mock.floats.insert("public".into(), 1.0);
        let mut m = CreateGameMenu::new();
        m.vid_init(&mock);
        assert!(m.nat.visible);
    }

    #[test]
    fn menu_entry_gamemode_gate() {
        let mut m = CreateGameMenu::new();
        assert!(!m.menu_entry(GameMode::SinglePlayerOnly));
        assert!(!m.shown);
        assert!(m.menu_entry(GameMode::Normal));
        assert!(m.shown);
        m.hide();
        assert!(ui_create_game_menu(&mut m, GameMode::MultiplayerOnly));
    }

    #[test]
    fn precache_loads_banner() {
        let mock = Mock::new();
        ui_create_game_precache(&mock);
        assert!(mock.find("pic_load:"));
        assert!(mock.find(ART_BANNER));
    }

    #[test]
    fn escape_command_matches_con_utils() {
        let mut mock = Mock::new();
        assert_eq!(mock.escape_command("a\"b", 256), "a\\\"b");
        mock.floats.insert("cmd_scripting".into(), 1.0);
        assert_eq!(mock.escape_command("a$b", 256), "a$$b");
        // бюджет: len=2 → только 1 выходной символ (цикл len>1)
        assert_eq!(mock.escape_command("abc", 2), "a");
        // len=3 с кавычкой: \ (len2) " (len1) → стоп до 'c'
        assert_eq!(mock.escape_command("\"c", 3), "\\\"");
    }

    #[test]
    fn c_atoi_cases() {
        assert_eq!(c_atoi("16"), 16);
        assert_eq!(c_atoi("  -3x"), -3);
        assert_eq!(c_atoi(""), 0);
        assert_eq!(c_atoi("abc"), 0);
        assert_eq!(c_atoi("+42"), 42);
    }
}
