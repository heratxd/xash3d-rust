//! Порт `mainui/menus/SaveLoad.cpp` (`CMenuSaveLoad` — меню Save/Load)
//! в Rust.
//!
//! Standalone: package `w3_b195`, edition 2021, ноль зависимостей.
//! Собственная логика файла (текст-подсказка с клавишами quick save/load,
//! состав и порядок кнопок `_Init`, precache баннера, гейт
//! `GAME_MULTIPLAYER_ONLY` в `UI_SaveLoad_Menu`) перенесена дословно;
//! движок и фреймворк-меню — локальные `dedup`-типы и трейт ниже
//! (помечены `dedup`).

// --- Константы и dedup-типы зависимостей ---

/// `ART_BANNER` (`#define` в SaveLoad.cpp).
pub const ART_BANNER: &str = "gfx/shell/head_saveload";

/// dedup: `BaseMenu.h` `#define MAX_HINT_TEXT 512` — размер буфера
/// `char hintText[MAX_HINT_TEXT]` (включая trailing NUL для `snprintf`).
pub const MAX_HINT_TEXT: usize = 512;

/// dedup: `Primitive.h` `QMF_INACTIVE = BIT(2)` — "Disables any input".
pub const QMF_INACTIVE: i32 = 1 << 2;

/// dedup: `Primitive.h` `QMF_NOTIFY = BIT(9)` — "draw notify at right screen side".
pub const QMF_NOTIFY: i32 = 1 << 9;

/// dedup: `Primitive.h` enum режимов игры: `GAME_NORMAL = 0`,
/// `GAME_SINGLEPLAYER_ONLY`, `GAME_MULTIPLAYER_ONLY`.
pub const GAME_NORMAL: i32 = 0;
pub const GAME_SINGLEPLAYER_ONLY: i32 = 1;
pub const GAME_MULTIPLAYER_ONLY: i32 = 2;

/// dedup: `BtnsBMPTable.h` `EDefaultBtns` — только id кнопок этого меню
/// (`PC_LOAD_GAME = 4`, `PC_SAVE_GAME = 12`, `PC_DONE = 19`; enum с 0).
pub const PC_LOAD_GAME: i32 = 4;
pub const PC_SAVE_GAME: i32 = 12;
pub const PC_DONE: i32 = 19;

/// dedup: `controls/Framework.h` `#define MAX_FRAMEWORK_PICBUTTONS 16`.
pub const MAX_FRAMEWORK_PICBUTTONS: usize = 16;

/// dedup: `font/FontRenderer.h` `EFontSizes` без `CLIENT_DLL`:
/// `QM_DEFAULTFONT = 0, QM_SMALLFONT, QM_BIGFONT, QM_BOLDFONT`.
pub const QM_DEFAULTFONT: i32 = 0;
pub const QM_SMALLFONT: i32 = 1;
pub const QM_BIGFONT: i32 = 2;
pub const QM_BOLDFONT: i32 = 3;

/// dedup: `font/FontRenderer.h` высоты символов. `UI_BIG_CHAR_HEIGHT = 40` —
/// ветка без `CS16CLIENT` (в C для CS16CLIENT было бы 50).
pub const UI_SMALL_CHAR_HEIGHT: i32 = 20;
pub const UI_MED_CHAR_HEIGHT: i32 = 26;
pub const UI_BIG_CHAR_HEIGHT: i32 = 40;

/// dedup: реакция pic-кнопки (`CEventCallback onReleased` в C) — имя целевого
/// действия, а не замыкание: в C это либо free-функция `UI_*_Menu`, либо
/// `VoidCb(&CMenuSaveLoad::Hide)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonAction {
    /// `UI_LoadGame_Menu`
    LoadGameMenu,
    /// `UI_SaveGame_Menu`
    SaveGameMenu,
    /// `VoidCb(&CMenuSaveLoad::Hide)` — скрыть это меню
    Hide,
}

/// dedup: минимальный `CMenuBannerBitmap` (`Bitmap.h`) — только
/// `SetPicture(const char*)` (`szPic`, без focus/press-картинок и rect).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BannerBitmap {
    pub sz_pic: String,
}

impl BannerBitmap {
    pub fn new() -> Self {
        Self::default()
    }
    /// `SetPicture(pic, focusPic = NULL, pressPic = NULL)`.
    pub fn set_picture(&mut self, pic: &str) {
        self.sz_pic = pic.to_owned();
    }
}

/// dedup: минимальный `CMenuBackgroundBitmap` (`BackgroundBitmap.h`) —
/// в SaveLoad.cpp только сам факт `AddItem(background)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BackgroundBitmap;

/// dedup: минимальный `CMenuAction` (`controls/Action.h` поверх
/// `CMenuBaseItem`) — только то, что дёргает SaveLoad.cpp:
/// `iFlags`, `colorBase`, `SetCharSize`, `szName`, `SetCoord`.
/// `font`/`char_size` воспроизводят `CMenuBaseItem::SetCharSize`:
/// `font = fs + 1`, высота по `fs`, неизвестный `fs` высоту не меняет.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CMenuAction {
    /// `iFlags` из `CMenuBaseItem`.
    pub i_flags: i32,
    /// `colorBase` из `CMenuBaseItem`.
    pub color_base: u32,
    /// `szName` из `CMenuBaseItem`.
    pub sz_name: String,
    /// Хендл шрифта (`font = fs + 1` в `SetCharSize`).
    pub font: i32,
    /// Высота символа в пикселях (`charSize`).
    pub char_size: i32,
    /// Координаты из `SetCoord(x, y)`.
    pub coord: (i32, i32),
}

impl Default for CMenuAction {
    fn default() -> Self {
        // Ctor `CMenuBaseItem` зовёт `SetCharSize(QM_DEFAULTFONT)`.
        let mut action = Self {
            i_flags: 0,
            color_base: 0,
            sz_name: String::new(),
            font: 0,
            char_size: 0,
            coord: (0, 0),
        };
        action.set_char_size(QM_DEFAULTFONT);
        action
    }
}

impl CMenuAction {
    pub fn new() -> Self {
        Self::default()
    }
    /// `CMenuBaseItem::SetCharSize(EFontSizes fs)`:
    /// `font = fs + 1`; `QM_DEFAULTFONT`/`QM_BOLDFONT` → `UI_MED_CHAR_HEIGHT`,
    /// `QM_SMALLFONT` → `UI_SMALL_CHAR_HEIGHT`, `QM_BIGFONT` →
    /// `UI_BIG_CHAR_HEIGHT`; прочие значения высоту не трогают (в C нет `default`).
    pub fn set_char_size(&mut self, fs: i32) {
        self.font = fs + 1;
        match fs {
            QM_DEFAULTFONT | QM_BOLDFONT => self.char_size = UI_MED_CHAR_HEIGHT,
            QM_SMALLFONT => self.char_size = UI_SMALL_CHAR_HEIGHT,
            QM_BIGFONT => self.char_size = UI_BIG_CHAR_HEIGHT,
            _ => {}
        }
    }
    /// `SetCoord(x, y)` из `CMenuBaseItem`.
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.coord = (x, y);
    }
}

/// dedup: минимальный `CMenuPicButton` (`PicButton.h`) — поля, выставляемые
/// `CMenuFramework::AddButton` и `SetNameAndStatus`/`SetPicture`/`SetCoord`.
/// Здесь все три кнопки — перегрузка по `EDefaultBtns`, поэтому картинка
/// хранится готовым id (`pic`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CMenuPicButton {
    pub sz_name: String,
    pub sz_status: String,
    /// Id картинки из `EDefaultBtns` (`SetPicture(buttonPicId)`).
    pub pic: i32,
    pub on_released: ButtonAction,
    pub flags: i32,
    /// Координаты из `SetCoord(72, 230 + m_iBtnsNum * 50)` в `AddButton`.
    pub coord: (i32, i32),
}

impl CMenuPicButton {
    pub fn new() -> Self {
        Self {
            sz_name: String::new(),
            sz_status: String::new(),
            pic: 0,
            on_released: ButtonAction::Hide,
            flags: 0,
            coord: (0, 0),
        }
    }
    /// `SetNameAndStatus(szName, szStatus)`.
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.sz_name = name.to_owned();
        self.sz_status = status.to_owned();
    }
    pub fn set_picture_default(&mut self, id: i32) {
        self.pic = id;
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.coord = (x, y);
    }
}

/// dedup: запись в списке предметов `CMenuItemsHolder` (`m_pItems`) —
/// только различие `background`/`banner`/кнопка по индексу в `buttons`/
/// `hintMessage` (в C `AddItem` хранит сырой указатель на предмет).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItem {
    Background,
    Banner,
    Button(usize),
    HintMessage,
}

// --- dedup: внешние вызовы движка/меню за трейтом ---

/// dedup: всё, что SaveLoad.cpp берёт снаружи:
/// `KEY_GetKey`+`EngFuncs::KeynumToString` (текст подсказки),
/// `EngFuncs::PIC_Load` (precache), глобалка `uiColorHelp`,
/// `gMenu.m_gameinfo.gamemode` (гейт в `UI_SaveLoad_Menu`) и
/// меню-разделы `UI_LoadGame_Menu`/`UI_SaveGame_Menu` (`BaseMenu.h`).
pub trait SaveLoadHost {
    /// `KEY_GetKey(const char *binding)` (`Utils.h`).
    fn key_get_key(&self, binding: &str) -> i32;
    /// `EngFuncs::KeynumToString(int keynum)` — имя клавиши по номеру.
    fn keynum_to_string(&self, keynum: i32) -> String;
    /// `EngFuncs::PIC_Load(const char *picturename)`.
    fn pic_load(&mut self, path: &str);
    /// Глобалка `uiColorHelp` (`BaseMenu.h`, `extern unsigned int`).
    fn ui_color_help(&self) -> u32;
    /// `gMenu.m_gameinfo.gamemode` (`GAME_*` выше).
    fn gamemode(&self) -> i32;
    /// `UI_LoadGame_Menu(void)`
    fn ui_load_game_menu(&mut self);
    /// `UI_SaveGame_Menu(void)`
    fn ui_save_game_menu(&mut self);
}

/// `snprintf(hintText, sizeof(hintText), L("During play... %s.\n"
/// "Load this game again by pressing %s."), saveKey, loadKey)`:
/// результат режется до `MAX_HINT_TEXT - 1` байт (место под NUL).
/// Разрез дополнительно сдвигается на границу `char`, чтобы не рвать
/// UTF-8 (в C это байтовый разрез; имена клавиш — ASCII, расхождения нет).
pub fn format_hint_text(save_key: &str, load_key: &str) -> String {
    let text = format!(
        "During play, you can quickly save your game by pressing {save_key}.\n\
         Load this game again by pressing {load_key}."
    );
    let max_bytes = MAX_HINT_TEXT - 1;
    if text.len() <= max_bytes {
        return text;
    }
    let mut end = max_bytes;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_string()
}

// --- Порт SaveLoad.cpp ---

/// `CMenuSaveLoad : public CMenuFramework` (SaveLoad.cpp:28-37).
/// База `CMenuFramework`/`CMenuBaseWindow`/`CMenuItemsHolder` — композиция
/// dedup-полей ниже.
#[derive(Debug, Clone)]
pub struct CMenuSaveLoad {
    /// Имя из ctor `CMenuFramework("CMenuSaveLoad")`.
    pub name: String,
    /// `background` из `CMenuBaseWindow`.
    pub background: BackgroundBitmap,
    /// `banner` из `CMenuFramework`.
    pub banner: BannerBitmap,
    /// Член SaveLoad.cpp:35.
    pub hint_message: CMenuAction,
    /// Член SaveLoad.cpp:36: `char hintText[MAX_HINT_TEXT]`
    /// (длина строки после `snprintf` — не более 511 байт).
    pub hint_text: String,
    /// `m_pItems` из `CMenuItemsHolder` (упрощённо до [`MenuItem`]).
    items: Vec<MenuItem>,
    /// `m_apBtns[0..m_iBtnsNum]` из `CMenuFramework`.
    buttons: Vec<CMenuPicButton>,
    /// `m_bInit` / `WasInit()` из `CMenuItemsHolder`.
    was_init: bool,
    /// Видимость окна (dedup `CMenuBaseWindow::Show`/`Hide` — стек окон).
    shown: bool,
}

impl Default for CMenuSaveLoad {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuSaveLoad {
    /// Ctor: `CMenuSaveLoad() : CMenuFramework("CMenuSaveLoad") { }`.
    pub fn new() -> Self {
        Self {
            name: "CMenuSaveLoad".to_owned(),
            background: BackgroundBitmap,
            banner: BannerBitmap::new(),
            hint_message: CMenuAction::new(),
            hint_text: String::new(),
            items: Vec::new(),
            buttons: Vec::new(),
            was_init: false,
            shown: false,
        }
    }

    /// `CMenuItemsHolder::Init()` (final): `_Init()` выполняется один раз,
    /// при первом `Init` (`if (!WasInit()) { m_bInit = true; _Init(); }`).
    pub fn init(&mut self, host: &dyn SaveLoadHost) {
        if !self.was_init {
            self.was_init = true;
            self._init(host);
        }
    }

    /// `CMenuSaveLoad::_Init()` — дословно SaveLoad.cpp:47-69, в том же
    /// порядке. Строки `L("...")` переданы как есть: локализация здесь —
    /// lookup по тем же ключам (в т.ч. уже готовые `GameUI_*`).
    fn _init(&mut self, host: &dyn SaveLoadHost) {
        self.hint_text = format_hint_text(
            &host.keynum_to_string(host.key_get_key("save quick")),
            &host.keynum_to_string(host.key_get_key("load quick")),
        );

        self.banner.set_picture(ART_BANNER);

        self.hint_message.i_flags = QMF_INACTIVE;
        self.hint_message.color_base = host.ui_color_help();
        self.hint_message.set_char_size(QM_SMALLFONT);
        self.hint_message.sz_name = self.hint_text.clone();
        self.hint_message.set_coord(360, 480);

        self.add_item(MenuItem::Background);
        self.add_item(MenuItem::Banner);
        self.add_button(
            "GameUI_LoadGame",
            "GameUI_LoadGameHelp",
            PC_LOAD_GAME,
            ButtonAction::LoadGameMenu,
            QMF_NOTIFY,
        );
        self.add_button(
            "GameUI_SaveGame",
            "GameUI_SaveGameHelp",
            PC_SAVE_GAME,
            ButtonAction::SaveGameMenu,
            QMF_NOTIFY,
        );
        self.add_button(
            "Done",
            "Go back to the Main menu",
            PC_DONE,
            ButtonAction::Hide,
            QMF_NOTIFY,
        );
        self.add_item(MenuItem::HintMessage);
    }

    /// dedup: `CMenuItemsHolder::AddItem(CMenuBaseItem*)`.
    pub fn add_item(&mut self, item: MenuItem) {
        self.items.push(item);
    }

    /// dedup: `CMenuFramework::AddButton(szName, szStatus, EDefaultBtns,
    /// onReleased, iFlags)`: новый `CMenuPicButton`, `SetNameAndStatus`,
    /// `SetPicture`, `iFlags |= iFlags`, `onReleased`,
    /// `SetCoord(72, 230 + n * 50)`, `AddItem(btn)`. При переполнении
    /// `MAX_FRAMEWORK_PICBUTTONS` в C — `Host_Error` и `NULL`; здесь `None`
    /// (индекс кнопки в C — указатель `CMenuPicButton*`).
    pub fn add_button(
        &mut self,
        name: &str,
        status: &str,
        pic: i32,
        action: ButtonAction,
        flags: i32,
    ) -> Option<usize> {
        if self.buttons.len() >= MAX_FRAMEWORK_PICBUTTONS {
            return None;
        }
        let index = self.buttons.len();
        let mut btn = CMenuPicButton::new();
        btn.set_name_and_status(name, status);
        btn.set_picture_default(pic);
        btn.flags |= flags;
        btn.on_released = action;
        btn.set_coord(72, 230 + index as i32 * 50);
        self.buttons.push(btn);
        self.add_item(MenuItem::Button(index));
        Some(index)
    }

    /// dedup: `CMenuFramework::Show` / `CMenuBaseWindow::Show` — показ окна
    /// через window stack; здесь только флаг видимости.
    pub fn show(&mut self) {
        self.shown = true;
    }

    /// dedup: `CMenuFramework::Hide` / `CMenuBaseWindow::Hide` — в кнопке
    /// Done это `VoidCb(&CMenuSaveLoad::Hide)`.
    pub fn hide(&mut self) {
        self.shown = false;
    }

    /// Нажатие кнопки по индексу: выполнить её `onReleased`.
    /// Несуществующий индекс — как клик мимо кнопки (ничего), не паника.
    pub fn activate_button(&mut self, index: usize, host: &mut dyn SaveLoadHost) {
        let Some(btn) = self.buttons.get(index) else {
            return;
        };
        match btn.on_released {
            ButtonAction::LoadGameMenu => host.ui_load_game_menu(),
            ButtonAction::SaveGameMenu => host.ui_save_game_menu(),
            ButtonAction::Hide => self.hide(),
        }
    }

    pub fn was_init(&self) -> bool {
        self.was_init
    }
    pub fn is_shown(&self) -> bool {
        self.shown
    }
    pub fn items(&self) -> &[MenuItem] {
        &self.items
    }
    pub fn buttons(&self) -> &[CMenuPicButton] {
        &self.buttons
    }
}

/// `static CMenuSaveLoad uiSaveLoad;` (SaveLoad.cpp:39) — глобальный
/// экземпляр меню. В Rust — `OnceLock<Mutex<..>>` (zero deps, std).
pub fn ui_save_load() -> &'static std::sync::Mutex<CMenuSaveLoad> {
    static UI_SAVE_LOAD: std::sync::OnceLock<std::sync::Mutex<CMenuSaveLoad>> =
        std::sync::OnceLock::new();
    UI_SAVE_LOAD.get_or_init(|| std::sync::Mutex::new(CMenuSaveLoad::new()))
}

/*
=================
UI_SaveLoad_Precache
=================
*/
/// `UI_SaveLoad_Precache`: `EngFuncs::PIC_Load( ART_BANNER );`
pub fn ui_save_load_precache(host: &mut dyn SaveLoadHost) {
    host.pic_load(ART_BANNER);
}

/*
=================
UI_SaveLoad_Menu
=================
*/
/// `UI_SaveLoad_Menu`: для `GAME_MULTIPLAYER_ONLY` — полный игнор
/// (SaveLoad.cpp:88-94); иначе `uiSaveLoad.Show()`. Здесь для переданного
/// экземпляра (глобальный `ui_save_load()` — та же семантика через lock
/// у вызывающего), гейт читается у хоста.
pub fn ui_save_load_menu(menu: &mut CMenuSaveLoad, host: &dyn SaveLoadHost) {
    if host.gamemode() == GAME_MULTIPLAYER_ONLY {
        // completely ignore save\load menus for multiplayer_only
        return;
    }
    menu.show();
}

/// dedup: `CMenuEntry` + `ADD_MENU(menu_saveload, UI_SaveLoad_Precache,
/// UI_SaveLoad_Menu)` (`BaseMenu.h`) — регистрация команды меню;
/// сам список `CMenuEntry` принадлежит общему крейту меню.
pub struct MenuEntry {
    /// Команда (`#cmd` в макросе).
    pub cmd: &'static str,
    pub precache: fn(&mut dyn SaveLoadHost),
    pub show: fn(&mut CMenuSaveLoad, &dyn SaveLoadHost),
}

/// `ADD_MENU( menu_saveload, UI_SaveLoad_Precache, UI_SaveLoad_Menu );`
pub const MENU_SAVELOAD: MenuEntry = MenuEntry {
    cmd: "menu_saveload",
    precache: ui_save_load_precache,
    show: ui_save_load_menu,
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Записывающий хост: фиксирует каждый внешний вызов по порядку.
    /// `ui_color_help` — заведомо отличающееся значение, чтобы тест ловил
    /// именно проброс глобалки, а не подмену константой.
    #[derive(Debug)]
    struct RecordingHost {
        gamemode: i32,
        calls: Vec<String>,
    }

    impl RecordingHost {
        fn new(gamemode: i32) -> Self {
            Self { gamemode, calls: Vec::new() }
        }
    }

    impl SaveLoadHost for RecordingHost {
        fn key_get_key(&self, binding: &str) -> i32 {
            match binding {
                "save quick" => 1001,
                "load quick" => 1002,
                _ => 0,
            }
        }
        fn keynum_to_string(&self, keynum: i32) -> String {
            match keynum {
                1001 => "F5".to_owned(),
                1002 => "F9".to_owned(),
                _ => "?".to_owned(),
            }
        }
        fn pic_load(&mut self, path: &str) {
            self.calls.push(format!("pic_load:{path}"));
        }
        fn ui_color_help(&self) -> u32 {
            0xAABB_CCDD
        }
        fn gamemode(&self) -> i32 {
            self.gamemode
        }
        fn ui_load_game_menu(&mut self) {
            self.calls.push("load_game".to_owned());
        }
        fn ui_save_game_menu(&mut self) {
            self.calls.push("save_game".to_owned());
        }
    }

    fn initialized() -> (CMenuSaveLoad, RecordingHost) {
        let host = RecordingHost::new(GAME_NORMAL);
        let mut menu = CMenuSaveLoad::new();
        menu.init(&host);
        (menu, host)
    }

    #[test]
    fn constants_match_c_headers() {
        assert_eq!(ART_BANNER, "gfx/shell/head_saveload");
        assert_eq!(MAX_HINT_TEXT, 512);
        assert_eq!(QMF_INACTIVE, 1 << 2);
        assert_eq!(QMF_NOTIFY, 1 << 9);
        assert_eq!((GAME_NORMAL, GAME_SINGLEPLAYER_ONLY, GAME_MULTIPLAYER_ONLY), (0, 1, 2));
        assert_eq!((PC_LOAD_GAME, PC_SAVE_GAME, PC_DONE), (4, 12, 19));
        assert_eq!(MAX_FRAMEWORK_PICBUTTONS, 16);
        assert_eq!(QM_SMALLFONT, QM_DEFAULTFONT + 1);
    }

    #[test]
    fn ctor_defaults() {
        let menu = CMenuSaveLoad::new();
        assert_eq!(menu.name, "CMenuSaveLoad");
        assert!(!menu.was_init());
        assert!(!menu.is_shown());
        assert!(menu.buttons().is_empty());
        assert!(menu.items().is_empty());
        assert_eq!(menu.banner.sz_pic, "");
        assert_eq!(menu.hint_text, "");
        // Ctor `CMenuBaseItem`: `SetCharSize(QM_DEFAULTFONT)`.
        assert_eq!(menu.hint_message.i_flags, 0);
        assert_eq!(menu.hint_message.color_base, 0);
        assert_eq!(menu.hint_message.sz_name, "");
        assert_eq!(menu.hint_message.font, QM_DEFAULTFONT + 1);
        assert_eq!(menu.hint_message.char_size, UI_MED_CHAR_HEIGHT);
        assert_eq!(menu.hint_message.coord, (0, 0));
    }

    #[test]
    fn hint_text_uses_quick_save_and_load_keys() {
        let (menu, _host) = initialized();
        let expected = "During play, you can quickly save your game by pressing F5.\n\
                        Load this game again by pressing F9.";
        assert_eq!(menu.hint_text, expected);
        assert_eq!(menu.hint_message.sz_name, expected);
    }

    #[test]
    fn init_content_and_order_match_c() {
        let (menu, _host) = initialized();
        assert!(menu.was_init());
        assert_eq!(menu.banner.sz_pic, ART_BANNER);

        assert_eq!(menu.hint_message.i_flags, QMF_INACTIVE);
        assert_eq!(menu.hint_message.color_base, 0xAABB_CCDD);
        assert_eq!(menu.hint_message.font, QM_SMALLFONT + 1);
        assert_eq!(menu.hint_message.char_size, UI_SMALL_CHAR_HEIGHT);
        assert_eq!(menu.hint_message.coord, (360, 480));

        assert_eq!(
            menu.items(),
            &[
                MenuItem::Background,
                MenuItem::Banner,
                MenuItem::Button(0),
                MenuItem::Button(1),
                MenuItem::Button(2),
                MenuItem::HintMessage,
            ]
        );

        let names: Vec<&str> = menu.buttons().iter().map(|b| b.sz_name.as_str()).collect();
        assert_eq!(names, vec!["GameUI_LoadGame", "GameUI_SaveGame", "Done"]);
        let statuses: Vec<&str> =
            menu.buttons().iter().map(|b| b.sz_status.as_str()).collect();
        assert_eq!(
            statuses,
            vec!["GameUI_LoadGameHelp", "GameUI_SaveGameHelp", "Go back to the Main menu"]
        );
        let pics: Vec<i32> = menu.buttons().iter().map(|b| b.pic).collect();
        assert_eq!(pics, vec![PC_LOAD_GAME, PC_SAVE_GAME, PC_DONE]);
        let actions: Vec<ButtonAction> =
            menu.buttons().iter().map(|b| b.on_released).collect();
        assert_eq!(
            actions,
            vec![
                ButtonAction::LoadGameMenu,
                ButtonAction::SaveGameMenu,
                ButtonAction::Hide
            ]
        );
        for btn in menu.buttons() {
            assert_eq!(btn.flags, QMF_NOTIFY);
        }
        let coords: Vec<(i32, i32)> = menu.buttons().iter().map(|b| b.coord).collect();
        assert_eq!(coords, vec![(72, 230), (72, 280), (72, 330)]);
    }

    #[test]
    fn init_runs_once() {
        let (mut menu, host) = initialized();
        menu.init(&host);
        menu.init(&host);
        assert_eq!(menu.buttons().len(), 3);
        assert_eq!(menu.items().len(), 6);
    }

    #[test]
    fn precache_loads_banner() {
        let mut host = RecordingHost::new(GAME_NORMAL);
        ui_save_load_precache(&mut host);
        assert_eq!(host.calls, vec![format!("pic_load:{ART_BANNER}")]);
    }

    #[test]
    fn menu_ignored_for_multiplayer_only() {
        for mode in [GAME_NORMAL, GAME_SINGLEPLAYER_ONLY] {
            let host = RecordingHost::new(mode);
            let mut menu = CMenuSaveLoad::new();
            ui_save_load_menu(&mut menu, &host);
            assert!(menu.is_shown(), "gamemode {mode} must show the menu");
        }
        let host = RecordingHost::new(GAME_MULTIPLAYER_ONLY);
        let mut menu = CMenuSaveLoad::new();
        ui_save_load_menu(&mut menu, &host);
        assert!(!menu.is_shown());
    }

    #[test]
    fn activate_buttons_dispatch() {
        let (mut menu, mut host) = initialized();
        menu.activate_button(0, &mut host);
        menu.activate_button(1, &mut host);
        assert_eq!(host.calls, vec!["load_game", "save_game"]);

        menu.show();
        menu.activate_button(2, &mut host);
        assert!(!menu.is_shown());
        assert_eq!(host.calls.len(), 2);

        // Клик мимо / несуществующий индекс — тихо, без вызовов.
        menu.activate_button(99, &mut host);
        assert_eq!(host.calls.len(), 2);
    }

    #[test]
    fn add_button_limit_matches_max_framework_picbuttons() {
        let mut menu = CMenuSaveLoad::new();
        for i in 0..MAX_FRAMEWORK_PICBUTTONS {
            assert_eq!(
                menu.add_button("x", "y", PC_DONE, ButtonAction::Hide, QMF_NOTIFY),
                Some(i)
            );
        }
        assert_eq!(
            menu.add_button("x", "y", PC_DONE, ButtonAction::Hide, QMF_NOTIFY),
            None
        );
        assert_eq!(menu.buttons().len(), MAX_FRAMEWORK_PICBUTTONS);
    }

    #[test]
    fn format_hint_text_truncates_like_snprintf_buffer() {
        let huge = "K".repeat(600);
        let text = format_hint_text(&huge, &huge);
        assert!(text.len() <= MAX_HINT_TEXT - 1);
        assert!(text.starts_with("During play, you can quickly save your game by pressing K"));
        // Короткие имена клавиш не режутся и не меняются.
        assert_eq!(
            format_hint_text("F5", "F9"),
            "During play, you can quickly save your game by pressing F5.\n\
             Load this game again by pressing F9."
        );
    }

    #[test]
    fn set_char_size_mapping_and_unknown_fs() {
        let mut action = CMenuAction::new();
        action.set_char_size(QM_SMALLFONT);
        assert_eq!((action.font, action.char_size), (QM_SMALLFONT + 1, UI_SMALL_CHAR_HEIGHT));
        action.set_char_size(QM_BIGFONT);
        assert_eq!((action.font, action.char_size), (QM_BIGFONT + 1, UI_BIG_CHAR_HEIGHT));
        action.set_char_size(QM_BOLDFONT);
        assert_eq!((action.font, action.char_size), (QM_BOLDFONT + 1, UI_MED_CHAR_HEIGHT));
        action.set_char_size(QM_DEFAULTFONT);
        assert_eq!(
            (action.font, action.char_size),
            (QM_DEFAULTFONT + 1, UI_MED_CHAR_HEIGHT)
        );
        // В C нет `default:` — неизвестный fs меняет только хендл.
        action.set_char_size(999);
        assert_eq!((action.font, action.char_size), (1000, UI_MED_CHAR_HEIGHT));
    }

    #[test]
    fn menu_entry_and_global_instance() {
        assert_eq!(MENU_SAVELOAD.cmd, "menu_saveload");

        let mut host = RecordingHost::new(GAME_NORMAL);
        (MENU_SAVELOAD.precache)(&mut host);
        assert_eq!(host.calls, vec![format!("pic_load:{ART_BANNER}")]);

        let host = RecordingHost::new(GAME_MULTIPLAYER_ONLY);
        let mut menu = CMenuSaveLoad::new();
        (MENU_SAVELOAD.show)(&mut menu, &host);
        assert!(!menu.is_shown());

        let host = RecordingHost::new(GAME_NORMAL);
        (MENU_SAVELOAD.show)(&mut menu, &host);
        assert!(menu.is_shown());

        // Глобальный `static CMenuSaveLoad uiSaveLoad;` доступен и пуст до init.
        let guard = ui_save_load().lock().unwrap();
        assert_eq!(guard.name, "CMenuSaveLoad");
    }
}
