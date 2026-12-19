//! Порт `mainui/menus/Configuration.cpp` (CMenuOptions — меню Configuration/Options)
//! в Rust.
//!
//! Standalone: package `w3_b178`, edition 2021, ноль зависимостей.
//! Собственная логика файла (состав кнопок, порядок `_Init`, текст msgBox,
//! условные Touch/Gamepad, precache) перенесена дословно; движок, фреймворк
//! и msgBox — локальные `dedup`-типы и трейт ниже (помечены `dedup`).

// --- Константы и dedup-типы зависимостей ---

/// `ART_BANNER` (`#define` в Configuration.cpp).
pub const ART_BANNER: &str = "gfx/shell/head_config";

/// dedup: `Primitive.h` `QMF_NOTIFY = BIT(9)` — "draw notify at right screen side".
pub const QMF_NOTIFY: i32 = 1 << 9;

/// dedup: `Framework.h` `MAX_FRAMEWORK_PICBUTTONS`.
pub const MAX_FRAMEWORK_PICBUTTONS: usize = 16;

// dedup: `BtnsBMPTable.h` `EDefaultBtns` — только id кнопок этого меню
// (+ сосед PC_DONE), значения enum в оригинале порядковые с 0.
pub const PC_VIDEO: i32 = 16;
pub const PC_AUDIO: i32 = 17;
pub const PC_CONTROLS: i32 = 18;
pub const PC_DONE: i32 = 19;
pub const PC_UPDATE: i32 = 52;

/// dedup: `BtnsBMPTable.h` `#define PC_TOUCH` / `#define PC_GAMEPAD` — пути картинок,
/// передаются во вторую перегрузку `CMenuFramework::AddButton(const char* path)`.
pub const PC_TOUCH: &str = "gfx/shell/btn_touch";
pub const PC_GAMEPAD: &str = "gfx/shell/btn_gamepad";

/// dedup: картинка pic-кнопки — две перегрузки `AddButton`/`SetPicture` в C:
/// по id из `EDefaultBtns` или по пути файла.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ButtonPic {
    /// `SetPicture(EDefaultBtns)` (значение `PC_*` выше).
    Default(i32),
    /// `SetPicture(const char *path)` (напр. `PC_TOUCH`/`PC_GAMEPAD`).
    Path(String),
}

impl ButtonPic {
    pub fn default_btn(id: i32) -> Self {
        ButtonPic::Default(id)
    }
    pub fn path(p: &str) -> Self {
        ButtonPic::Path(p.to_owned())
    }
}

/// dedup: реакция pic-кнопки (`CEventCallback onReleased` в C) — имя целевого
/// действия, а не замыкание: в C это либо free-функция `UI_*_Menu`, либо
/// `msgBox.MakeOpenEvent()`, либо `VoidCb(&CMenuOptions::Hide)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonAction {
    /// `UI_Controls_Menu`
    ControlsMenu,
    /// `UI_Audio_Menu`
    AudioMenu,
    /// `UI_Video_Menu`
    VideoMenu,
    /// `UI_Touch_Menu`
    TouchMenu,
    /// `UI_GamePad_Menu`
    GamePadMenu,
    /// `msgBox.MakeOpenEvent()` — открыть msgBox (`CEventCallback(OpenCb, this)`)
    OpenMsgBox,
    /// `VoidCb(&CMenuOptions::Hide)` — скрыть это меню
    Hide,
}

/// dedup: `PositiveAction` для `msgBox.onPositive`. В C — лямбда из
/// `SET_EVENT(msgBox.onPositive, UI_OpenUpdatePage(false, true))`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PositiveAction {
    /// Вызов `UI_OpenUpdatePage(engine, prefer_store)`.
    OpenUpdatePage { engine: bool, prefer_store: bool },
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
/// в Configuration.cpp только сам факт `AddItem(background)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BackgroundBitmap;

/// dedup: минимальный `CMenuYesNoMessageBox` (`YesNoMessageBox.h`) —
/// только то, что дёргает Configuration.cpp: `SetMessage`, поле
/// `onPositive`, `MakeOpenEvent`, `Link` (из `BaseWindow.h`).
/// Внутренние кнопки yes/no, `Draw`, `KeyDown` — вне этого файла.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CMenuYesNoMessageBox {
    /// Текст из `SetMessage` (в C пишется в `dlgMessage1.szName`).
    pub message: String,
    /// `onPositive` (`CEventCallback`, пустой = None).
    pub on_positive: Option<PositiveAction>,
    /// `Link(CMenuItemsHolder*)` задал родителя (`m_pParent`) — в этом меню
    /// всегда `this` (сам `CMenuOptions`); храним только факт связи.
    pub linked: bool,
    /// Открыт ли диалог (в C — снятие `QMF_INACTIVE` через `OpenCb`).
    pub open: bool,
}

impl CMenuYesNoMessageBox {
    /// Ctor `CMenuYesNoMessageBox(bool alert = false)` — у `msgBox` в
    /// `CMenuOptions` alert по умолчанию false.
    pub fn new() -> Self {
        Self::default()
    }
    /// `SetMessage(const char *msg)`.
    pub fn set_message(&mut self, msg: &str) {
        self.message = msg.to_owned();
    }
    /// `Link(CMenuItemsHolder *h)` из `BaseWindow.h`: `m_pParent = h`.
    /// Здесь родитель всегда владеющий `CMenuOptions` — см. поле `linked`.
    pub fn link(&mut self) {
        self.linked = true;
    }
    /// `MakeOpenEvent()` — `CEventCallback(OpenCb, this)`.
    pub fn make_open_event(&self) -> ButtonAction {
        ButtonAction::OpenMsgBox
    }
    /// Открыть диалог (dedup `OpenCb` → `ToggleInactiveInternalCb`).
    pub fn show(&mut self) {
        self.open = true;
    }
    /// Нажатие "Yes": выполнить `onPositive`, если задан.
    pub fn fire_positive(&self, host: &mut dyn ConfigurationHost) {
        if let Some(PositiveAction::OpenUpdatePage { engine, prefer_store }) = self.on_positive
        {
            host.ui_open_update_page(engine, prefer_store);
        }
    }
}

/// dedup: минимальный `CMenuPicButton` (`PicButton.h`) — поля, выставляемые
/// `CMenuFramework::AddButton` и `SetNameAndStatus`/`SetPicture`/`SetCoord`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CMenuPicButton {
    pub sz_name: String,
    pub sz_status: String,
    pub pic: ButtonPic,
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
            pic: ButtonPic::Default(0),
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
        self.pic = ButtonPic::default_btn(id);
    }
    pub fn set_picture_path(&mut self, path: &str) {
        self.pic = ButtonPic::path(path);
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.coord = (x, y);
    }
}

/// dedup: запись в списке предметов `CMenuItemsHolder` (`m_pItems`) —
/// только различие `background`/`banner`/кнопка по индексу в `buttons`
/// (в C `AddItem` хранит сырой указатель на предмет).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItem {
    Background,
    Banner,
    Button(usize),
}

// --- dedup: внешние вызовы движка/меню за трейтом ---

/// dedup: всё, что Configuration.cpp берёт снаружи, кроме собственного
/// фреймворка: `EngFuncs::PIC_Load`, `UI_IsXashFWGS`, меню-разделы
/// `UI_*_Menu` и `UI_OpenUpdatePage` (все — `BaseMenu.h`).
pub trait ConfigurationHost {
    /// `EngFuncs::PIC_Load(const char *picturename)`.
    fn pic_load(&mut self, path: &str);
    /// `UI_IsXashFWGS(void)` — гейтит кнопки Touch/Gamepad.
    fn is_xash_fwgs(&self) -> bool;
    /// `UI_Controls_Menu(void)`
    fn ui_controls_menu(&mut self);
    /// `UI_Audio_Menu(void)`
    fn ui_audio_menu(&mut self);
    /// `UI_Video_Menu(void)`
    fn ui_video_menu(&mut self);
    /// `UI_Touch_Menu(void)`
    fn ui_touch_menu(&mut self);
    /// `UI_GamePad_Menu(void)`
    fn ui_gamepad_menu(&mut self);
    /// `UI_OpenUpdatePage(bool engine, bool preferstore)`
    fn ui_open_update_page(&mut self, engine: bool, prefer_store: bool);
}

// --- Порт Configuration.cpp ---

/// `CMenuOptions : public CMenuFramework` (Configuration.cpp:30-41).
/// База `CMenuFramework`/`CMenuBaseWindow`/`CMenuItemsHolder` — композиция
/// dedup-полей ниже; публичный член `msgBox` сохранён как в C.
#[derive(Debug, Clone)]
pub struct CMenuOptions {
    /// Имя из ctor `CMenuFramework("CMenuOptions")`.
    pub name: String,
    /// `background` из `CMenuBaseWindow`.
    pub background: BackgroundBitmap,
    /// `banner` из `CMenuFramework`.
    pub banner: BannerBitmap,
    /// Public-член Configuration.cpp:40.
    pub msg_box: CMenuYesNoMessageBox,
    /// `m_pItems` из `CMenuItemsHolder` (упрощённо до [`MenuItem`]).
    items: Vec<MenuItem>,
    /// `m_apBtns[0..m_iBtnsNum]` из `CMenuFramework`.
    buttons: Vec<CMenuPicButton>,
    /// `m_bInit` / `WasInit()` из `CMenuItemsHolder`.
    was_init: bool,
    /// Видимость окна (dedup `CMenuBaseWindow::Show`/`Hide` — стек окон).
    shown: bool,
}

impl Default for CMenuOptions {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuOptions {
    /// Ctor: `CMenuOptions() : CMenuFramework("CMenuOptions") { }`;
    /// `msgBox` — дефолтный `CMenuYesNoMessageBox(alert=false)`.
    pub fn new() -> Self {
        Self {
            name: "CMenuOptions".to_owned(),
            background: BackgroundBitmap,
            banner: BannerBitmap::new(),
            msg_box: CMenuYesNoMessageBox::new(),
            items: Vec::new(),
            buttons: Vec::new(),
            was_init: false,
            shown: false,
        }
    }

    /// `CMenuItemsHolder::Init()` (final): `_Init()` выполняется один раз,
    /// при первом `Init` (`if (!WasInit()) { m_bInit = true; _Init(); }`).
    pub fn init(&mut self, host: &dyn ConfigurationHost) {
        if !self.was_init {
            self.was_init = true;
            self._init(host);
        }
    }

    /// `CMenuOptions::_Init()` — дословно строки 52-77 Configuration.cpp.
    /// Строки `L("...")` переданы как есть: локализация здесь — lookup
    /// по тем же ключам (часть строк уже ключи вида `GameUI_Audio`).
    fn _init(&mut self, host: &dyn ConfigurationHost) {
        self.banner.set_picture(ART_BANNER);

        self.msg_box.set_message("Check the Internet for updates?");
        // SET_EVENT( msgBox.onPositive, UI_OpenUpdatePage( false, true ) );
        self.msg_box.on_positive = Some(PositiveAction::OpenUpdatePage {
            engine: false,
            prefer_store: true,
        });

        self.msg_box.link();

        self.add_item(MenuItem::Background);
        self.add_item(MenuItem::Banner);
        self.add_button(
            "Controls",
            "Change keyboard and mouse settings",
            ButtonPic::default_btn(PC_CONTROLS),
            ButtonAction::ControlsMenu,
            QMF_NOTIFY,
        );
        self.add_button(
            "GameUI_Audio",
            "Change sound volume and quality",
            ButtonPic::default_btn(PC_AUDIO),
            ButtonAction::AudioMenu,
            QMF_NOTIFY,
        );
        self.add_button(
            "GameUI_Video",
            "Change screen size, video mode and gamma",
            ButtonPic::default_btn(PC_VIDEO),
            ButtonAction::VideoMenu,
            QMF_NOTIFY,
        );
        if host.is_xash_fwgs() {
            self.add_button(
                "Touch",
                "Change touch settings and buttons",
                ButtonPic::path(PC_TOUCH),
                ButtonAction::TouchMenu,
                QMF_NOTIFY,
            );
            self.add_button(
                "GameUI_Joystick",
                "Change gamepad axis and button settings",
                ButtonPic::path(PC_GAMEPAD),
                ButtonAction::GamePadMenu,
                QMF_NOTIFY,
            );
        }
        let open_msg_box = self.msg_box.make_open_event();
        self.add_button(
            "Update",
            "Check for updates",
            ButtonPic::default_btn(PC_UPDATE),
            open_msg_box,
            QMF_NOTIFY,
        );
        self.add_button(
            "Done",
            "Go back to the Main menu",
            ButtonPic::default_btn(PC_DONE),
            ButtonAction::Hide,
            QMF_NOTIFY,
        );
    }

    /// dedup: `CMenuItemsHolder::AddItem(CMenuBaseItem*)`.
    pub fn add_item(&mut self, item: MenuItem) {
        self.items.push(item);
    }

    /// dedup: `CMenuFramework::AddButton` (обе перегрузки сведены в одну по
    /// [`ButtonPic`]): новый `CMenuPicButton`, `SetNameAndStatus`,
    /// `SetPicture`, `iFlags |= iFlags`, `onReleased`,
    /// `SetCoord(72, 230 + n * 50)`, `AddItem(btn)`. При переполнении
    /// `MAX_FRAMEWORK_PICBUTTONS` в C — `Host_Error` и `NULL`; здесь `None`
    /// (индекс кнопки в C — указатель `CMenuPicButton*`).
    pub fn add_button(
        &mut self,
        name: &str,
        status: &str,
        pic: ButtonPic,
        action: ButtonAction,
        flags: i32,
    ) -> Option<usize> {
        if self.buttons.len() >= MAX_FRAMEWORK_PICBUTTONS {
            return None;
        }
        let index = self.buttons.len();
        let mut btn = CMenuPicButton::new();
        btn.set_name_and_status(name, status);
        match &pic {
            ButtonPic::Default(id) => btn.set_picture_default(*id),
            ButtonPic::Path(p) => btn.set_picture_path(p),
        }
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
    /// Done это `VoidCb(&CMenuOptions::Hide)`.
    pub fn hide(&mut self) {
        self.shown = false;
    }

    /// Нажатие кнопки по индексу: выполнить её `onReleased`.
    /// Несуществующий индекс — как клик мимо кнопки (ничего), не паника.
    pub fn activate_button(&mut self, index: usize, host: &mut dyn ConfigurationHost) {
        let Some(btn) = self.buttons.get(index) else {
            return;
        };
        match btn.on_released {
            ButtonAction::ControlsMenu => host.ui_controls_menu(),
            ButtonAction::AudioMenu => host.ui_audio_menu(),
            ButtonAction::VideoMenu => host.ui_video_menu(),
            ButtonAction::TouchMenu => host.ui_touch_menu(),
            ButtonAction::GamePadMenu => host.ui_gamepad_menu(),
            ButtonAction::OpenMsgBox => self.msg_box.show(),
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

/// `static CMenuOptions uiOptions;` (Configuration.cpp:43) — глобальный
/// экземпляр меню. В Rust — `OnceLock<Mutex<..>>` (zero deps, std).
pub fn ui_options() -> &'static std::sync::Mutex<CMenuOptions> {
    static UI_OPTIONS: std::sync::OnceLock<std::sync::Mutex<CMenuOptions>> =
        std::sync::OnceLock::new();
    UI_OPTIONS.get_or_init(|| std::sync::Mutex::new(CMenuOptions::new()))
}

/*
=================
UI_Options_Precache
=================
*/
/// `UI_Options_Precache`: `EngFuncs::PIC_Load( ART_BANNER );`
pub fn ui_options_precache(host: &mut dyn ConfigurationHost) {
    host.pic_load(ART_BANNER);
}

/*
=================
UI_Options_Menu
=================
*/
/// `UI_Options_Menu`: `uiOptions.Show();` — здесь для переданного экземпляра
/// (глобальный `ui_options()` — та же семантика через lock у вызывающего).
pub fn ui_options_menu(options: &mut CMenuOptions) {
    options.show();
}

/// dedup: `CMenuEntry` + `ADD_MENU(menu_options, UI_Options_Precache,
/// UI_Options_Menu)` (`BaseMenu.h`) — регистрация команды меню;
/// сам список `CMenuEntry` принадлежит общему крейту меню.
pub struct MenuEntry {
    /// Команда (`#cmd` в макросе).
    pub cmd: &'static str,
    pub precache: fn(&mut dyn ConfigurationHost),
    pub show: fn(&mut CMenuOptions),
}

/// `ADD_MENU( menu_options, UI_Options_Precache, UI_Options_Menu );`
pub const MENU_OPTIONS: MenuEntry = MenuEntry {
    cmd: "menu_options",
    precache: ui_options_precache,
    show: ui_options_menu,
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Записывающий хост: фиксирует каждый внешний вызов по порядку.
    #[derive(Debug, Default)]
    struct RecordingHost {
        fwgs: bool,
        calls: Vec<String>,
    }

    impl ConfigurationHost for RecordingHost {
        fn pic_load(&mut self, path: &str) {
            self.calls.push(format!("pic_load:{path}"));
        }
        fn is_xash_fwgs(&self) -> bool {
            self.fwgs
        }
        fn ui_controls_menu(&mut self) {
            self.calls.push("controls".to_owned());
        }
        fn ui_audio_menu(&mut self) {
            self.calls.push("audio".to_owned());
        }
        fn ui_video_menu(&mut self) {
            self.calls.push("video".to_owned());
        }
        fn ui_touch_menu(&mut self) {
            self.calls.push("touch".to_owned());
        }
        fn ui_gamepad_menu(&mut self) {
            self.calls.push("gamepad".to_owned());
        }
        fn ui_open_update_page(&mut self, engine: bool, prefer_store: bool) {
            self.calls.push(format!("open_update:{engine}:{prefer_store}"));
        }
    }

    fn initialized(fwgs: bool) -> (CMenuOptions, RecordingHost) {
        let host = RecordingHost { fwgs, calls: Vec::new() };
        let mut opts = CMenuOptions::new();
        opts.init(&host);
        (opts, host)
    }

    fn button_names(opts: &CMenuOptions) -> Vec<&str> {
        opts.buttons().iter().map(|b| b.sz_name.as_str()).collect()
    }

    #[test]
    fn ctor_defaults() {
        let opts = CMenuOptions::new();
        assert_eq!(opts.name, "CMenuOptions");
        assert!(!opts.was_init());
        assert!(!opts.is_shown());
        assert!(opts.buttons().is_empty());
        assert!(opts.items().is_empty());
        assert_eq!(opts.banner.sz_pic, "");
        assert_eq!(opts.msg_box.message, "");
        assert_eq!(opts.msg_box.on_positive, None);
        assert!(!opts.msg_box.linked);
        assert!(!opts.msg_box.open);
    }

    #[test]
    fn init_without_fwgs_five_buttons_in_c_order() {
        let (opts, _host) = initialized(false);
        assert!(opts.was_init());
        assert_eq!(opts.banner.sz_pic, ART_BANNER);
        assert_eq!(opts.msg_box.message, "Check the Internet for updates?");
        assert_eq!(
            opts.msg_box.on_positive,
            Some(PositiveAction::OpenUpdatePage { engine: false, prefer_store: true })
        );
        assert!(opts.msg_box.linked);

        assert_eq!(
            button_names(&opts),
            vec!["Controls", "GameUI_Audio", "GameUI_Video", "Update", "Done"]
        );
        let pics: Vec<ButtonPic> = opts.buttons().iter().map(|b| b.pic.clone()).collect();
        assert_eq!(
            pics,
            vec![
                ButtonPic::Default(PC_CONTROLS),
                ButtonPic::Default(PC_AUDIO),
                ButtonPic::Default(PC_VIDEO),
                ButtonPic::Default(PC_UPDATE),
                ButtonPic::Default(PC_DONE),
            ]
        );
        // Все кнопки — с QMF_NOTIFY, координаты AddButton: x=72, y=230+n*50.
        for (i, b) in opts.buttons().iter().enumerate() {
            assert_eq!(b.flags, QMF_NOTIFY);
            assert_eq!(b.coord, (72, 230 + i as i32 * 50));
        }
        assert_eq!(opts.buttons()[0].sz_status, "Change keyboard and mouse settings");
        assert_eq!(opts.buttons()[4].sz_status, "Go back to the Main menu");
        assert_eq!(opts.buttons()[3].on_released, ButtonAction::OpenMsgBox);
        assert_eq!(opts.buttons()[4].on_released, ButtonAction::Hide);

        // Предметы: background, banner, затем кнопки в порядке AddButton.
        assert_eq!(
            opts.items(),
            &[
                MenuItem::Background,
                MenuItem::Banner,
                MenuItem::Button(0),
                MenuItem::Button(1),
                MenuItem::Button(2),
                MenuItem::Button(3),
                MenuItem::Button(4),
            ]
        );
    }

    #[test]
    fn init_with_fwgs_adds_touch_and_gamepad_by_path_before_update() {
        let (opts, _host) = initialized(true);
        assert_eq!(
            button_names(&opts),
            vec!["Controls", "GameUI_Audio", "GameUI_Video", "Touch", "GameUI_Joystick", "Update", "Done"]
        );
        assert_eq!(opts.buttons()[3].pic, ButtonPic::Path(PC_TOUCH.to_owned()));
        assert_eq!(opts.buttons()[3].on_released, ButtonAction::TouchMenu);
        assert_eq!(opts.buttons()[4].pic, ButtonPic::Path(PC_GAMEPAD.to_owned()));
        assert_eq!(opts.buttons()[4].on_released, ButtonAction::GamePadMenu);
        assert_eq!(opts.buttons()[5].sz_name, "Update");
        assert_eq!(opts.buttons()[3].coord, (72, 230 + 3 * 50));
        assert_eq!(opts.buttons()[6].coord, (72, 230 + 6 * 50));
    }

    #[test]
    fn init_is_idempotent_like_was_init_guard() {
        let (mut opts, host) = initialized(true);
        let before = opts.buttons().len();
        opts.init(&host);
        opts.init(&host);
        assert_eq!(opts.buttons().len(), before);
    }

    #[test]
    fn precache_loads_banner() {
        let mut host = RecordingHost::default();
        ui_options_precache(&mut host);
        assert_eq!(host.calls, vec![format!("pic_load:{ART_BANNER}")]);
    }

    #[test]
    fn menu_entry_registers_menu_options_and_shows() {
        assert_eq!(MENU_OPTIONS.cmd, "menu_options");
        let mut opts = CMenuOptions::new();
        (MENU_OPTIONS.show)(&mut opts);
        assert!(opts.is_shown());
        ui_options_menu(&mut opts);
        assert!(opts.is_shown());
    }

    #[test]
    fn activate_update_opens_msgbox_then_positive_opens_update_page_false_true() {
        let (mut opts, mut host) = initialized(false);
        let update_idx = opts.buttons().iter().position(|b| b.sz_name == "Update").unwrap();
        opts.activate_button(update_idx, &mut host);
        assert!(opts.msg_box.open);
        assert!(host.calls.is_empty()); // сам клик страницу не открывает

        opts.msg_box.fire_positive(&mut host);
        assert_eq!(host.calls, vec!["open_update:false:true".to_owned()]);
    }

    #[test]
    fn activate_dispatches_submenus_and_done_hides() {
        let (mut opts, mut host) = initialized(true);
        opts.show();
        for name in ["Controls", "GameUI_Audio", "GameUI_Video", "Touch", "GameUI_Joystick"] {
            let idx = opts.buttons().iter().position(|b| b.sz_name == name).unwrap();
            opts.activate_button(idx, &mut host);
        }
        assert_eq!(host.calls, vec!["controls", "audio", "video", "touch", "gamepad"]);

        let done_idx = opts.buttons().iter().position(|b| b.sz_name == "Done").unwrap();
        opts.activate_button(done_idx, &mut host);
        assert!(!opts.is_shown());
        // Несуществующий индекс — no-op, не паника.
        opts.activate_button(usize::MAX, &mut host);
    }

    #[test]
    fn add_button_limit_matches_max_framework_picbuttons() {
        let mut opts = CMenuOptions::new();
        for i in 0..MAX_FRAMEWORK_PICBUTTONS {
            let idx = opts.add_button("X", "", ButtonPic::Default(PC_DONE), ButtonAction::Hide, 0);
            assert_eq!(idx, Some(i));
        }
        assert_eq!(
            opts.add_button("X", "", ButtonPic::Default(PC_DONE), ButtonAction::Hide, 0),
            None
        );
        assert_eq!(opts.buttons().len(), MAX_FRAMEWORK_PICBUTTONS);
    }

    #[test]
    fn constants_match_cpp_headers() {
        assert_eq!(ART_BANNER, "gfx/shell/head_config");
        assert_eq!(QMF_NOTIFY, 1 << 9);
        assert_eq!((PC_VIDEO, PC_AUDIO, PC_CONTROLS, PC_DONE, PC_UPDATE), (16, 17, 18, 19, 52));
        assert_eq!(PC_TOUCH, "gfx/shell/btn_touch");
        assert_eq!(PC_GAMEPAD, "gfx/shell/btn_gamepad");
    }
}
