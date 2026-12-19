//! Порт `mainui/menus/Touch.cpp` (меню Touch) в Rust.
//!
//! Standalone: package `w3_b197`, edition 2021, ноль зависимостей.
//! Собственная логика файла (состав кнопок, порядок инициализации,
//! precache баннера) перенесена дословно; движок и фреймворк — локальные
//! `dedup`-типы и трейт ниже (помечены `dedup`).

// --- Константы и dedup-типы зависимостей ---

/// `ART_BANNER` (`#define` в Touch.cpp).
pub const ART_BANNER: &str = "gfx/shell/head_touch";

/// dedup: `Primitive.h` `QMF_NOTIFY = BIT(9)` — "draw notify at right screen side".
pub const QMF_NOTIFY: i32 = 1 << 9;

/// dedup: `Framework.h` `MAX_FRAMEWORK_PICBUTTONS`.
pub const MAX_FRAMEWORK_PICBUTTONS: usize = 16;

// dedup: `BtnsBMPTable.h` `EDefaultBtns` — только id кнопки Done этого меню,
// значение enum в оригинале порядковое (PC_DONE = 19).
pub const PC_DONE: i32 = 19;

/// dedup: картинка pic-кнопки — две перегрузки `AddButton`/`SetPicture` в C:
/// по id из `EDefaultBtns` или по пути файла.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ButtonPic {
    /// `SetPicture(EDefaultBtns)` (значение `PC_*` выше).
    Default(i32),
    /// `SetPicture(const char *path)`.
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
/// `VoidCb(&CMenuFramework::Hide)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonAction {
    /// `UI_TouchOptions_Menu`
    TouchOptionsMenu,
    /// `UI_TouchButtons_Menu`
    TouchButtonsMenu,
    /// `VoidCb(&CMenuFramework::Hide)` — скрыть это меню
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
/// в Touch.cpp только сам факт `AddItem(background)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BackgroundBitmap;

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

/// dedup: всё, что Touch.cpp берёт снаружи: `EngFuncs::PIC_Load` и
/// меню-разделы `UI_TouchOptions_Menu` / `UI_TouchButtons_Menu` (`BaseMenu.h`).
pub trait TouchHost {
    /// `EngFuncs::PIC_Load(const char *picturename)`.
    fn pic_load(&mut self, path: &str);
    /// `UI_TouchOptions_Menu(void)`
    fn ui_touch_options_menu(&mut self);
    /// `UI_TouchButtons_Menu(void)`
    fn ui_touch_buttons_menu(&mut self);
}

// --- Порт Touch.cpp ---

/// `static CMenuFramework touch("CMenuTouch")` (Touch.cpp:44) — не подкласс,
/// а голый экземпляр `CMenuFramework`; база `CMenuBaseWindow`/
/// `CMenuItemsHolder` — композиция dedup-полей ниже.
#[derive(Debug, Clone)]
pub struct CMenuTouch {
    /// Имя из ctor `CMenuFramework("CMenuTouch")`.
    pub name: String,
    /// `background` из `CMenuBaseWindow`.
    pub background: BackgroundBitmap,
    /// `banner` из `CMenuFramework`.
    pub banner: BannerBitmap,
    /// `m_pItems` из `CMenuItemsHolder` (упрощённо до [`MenuItem`]).
    items: Vec<MenuItem>,
    /// `m_apBtns[0..m_iBtnsNum]` из `CMenuFramework`.
    buttons: Vec<CMenuPicButton>,
    /// `m_bInit` / `WasInit()` из `CMenuItemsHolder`.
    was_init: bool,
    /// Видимость окна (dedup `CMenuBaseWindow::Show`/`Hide` — стек окон).
    shown: bool,
}

impl Default for CMenuTouch {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuTouch {
    /// Ctor: `CMenuFramework("CMenuTouch")`.
    pub fn new() -> Self {
        Self {
            name: "CMenuTouch".to_owned(),
            background: BackgroundBitmap,
            banner: BannerBitmap::new(),
            items: Vec::new(),
            buttons: Vec::new(),
            was_init: false,
            shown: false,
        }
    }

    /// Тело `if (!touch.WasInit()) { ... }` из `UI_Touch_Menu`
    /// (Touch.cpp:46-59): выполняется один раз. Строки `L("...")` переданы
    /// как есть: локализация здесь — lookup по тем же ключам.
    pub fn init(&mut self) {
        if !self.was_init {
            self.was_init = true;
            self._init();
        }
    }

    fn _init(&mut self) {
        self.banner.set_picture(ART_BANNER);

        self.add_item(MenuItem::Background);
        self.add_item(MenuItem::Banner);

        self.add_button(
            "Touch options",
            "Touch sensitivity and profile options",
            ButtonPic::path("gfx/shell/btn_touch_options"),
            ButtonAction::TouchOptionsMenu,
            QMF_NOTIFY,
        );

        self.add_button(
            "Touch buttons",
            "Add, remove, edit touch buttons",
            ButtonPic::path("gfx/shell/btn_touch_buttons"),
            ButtonAction::TouchButtonsMenu,
            QMF_NOTIFY,
        );

        self.add_button(
            "Done",
            "Go back to the previous menu",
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
    /// Done это `VoidCb(&CMenuFramework::Hide)`.
    pub fn hide(&mut self) {
        self.shown = false;
    }

    /// Нажатие кнопки по индексу: выполнить её `onReleased`.
    /// Несуществующий индекс — как клик мимо кнопки (ничего), не паника.
    pub fn activate_button(&mut self, index: usize, host: &mut dyn TouchHost) {
        let Some(btn) = self.buttons.get(index) else {
            return;
        };
        match btn.on_released {
            ButtonAction::TouchOptionsMenu => host.ui_touch_options_menu(),
            ButtonAction::TouchButtonsMenu => host.ui_touch_buttons_menu(),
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

/// `static CMenuFramework touch` внутри `UI_Touch_Menu` (Touch.cpp:44) —
/// глобальный экземпляр меню. В Rust — `OnceLock<Mutex<..>>` (std, zero deps).
pub fn ui_touch() -> &'static std::sync::Mutex<CMenuTouch> {
    static UI_TOUCH: std::sync::OnceLock<std::sync::Mutex<CMenuTouch>> =
        std::sync::OnceLock::new();
    UI_TOUCH.get_or_init(|| std::sync::Mutex::new(CMenuTouch::new()))
}

/*
=================
UI_Touch_Precache
=================
*/
/// `UI_Touch_Precache`: `EngFuncs::PIC_Load( ART_BANNER );`
pub fn ui_touch_precache(host: &mut dyn TouchHost) {
    host.pic_load(ART_BANNER);
}

/*
=================
UI_Touch_Menu
=================
*/
/// `UI_Touch_Menu` для переданного экземпляра: `if (!WasInit()) { ... }`
/// затем `touch.Show();` (глобальный `ui_touch()` — та же семантика через
/// lock у вызывающего).
pub fn ui_touch_menu(touch: &mut CMenuTouch) {
    touch.init();
    touch.show();
}

/// dedup: `CMenuEntry` + `ADD_MENU(menu_touch, UI_Touch_Precache,
/// UI_Touch_Menu)` (`BaseMenu.h`) — регистрация команды меню;
/// сам список `CMenuEntry` принадлежит общему крейту меню.
pub struct MenuEntry {
    /// Команда (`#cmd` в макросе).
    pub cmd: &'static str,
    pub precache: fn(&mut dyn TouchHost),
    pub show: fn(&mut CMenuTouch),
}

/// `ADD_MENU( menu_touch, UI_Touch_Precache, UI_Touch_Menu );`
pub const MENU_TOUCH: MenuEntry = MenuEntry {
    cmd: "menu_touch",
    precache: ui_touch_precache,
    show: ui_touch_menu,
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Записывающий хост: фиксирует каждый внешний вызов по порядку.
    #[derive(Debug, Default)]
    struct RecordingHost {
        calls: Vec<String>,
    }

    impl TouchHost for RecordingHost {
        fn pic_load(&mut self, path: &str) {
            self.calls.push(format!("pic_load:{path}"));
        }
        fn ui_touch_options_menu(&mut self) {
            self.calls.push("touch_options".to_owned());
        }
        fn ui_touch_buttons_menu(&mut self) {
            self.calls.push("touch_buttons".to_owned());
        }
    }

    fn initialized() -> CMenuTouch {
        let mut touch = CMenuTouch::new();
        ui_touch_menu(&mut touch);
        touch
    }

    fn button_names(touch: &CMenuTouch) -> Vec<&str> {
        touch.buttons().iter().map(|b| b.sz_name.as_str()).collect()
    }

    #[test]
    fn ctor_defaults() {
        let touch = CMenuTouch::new();
        assert_eq!(touch.name, "CMenuTouch");
        assert!(!touch.was_init());
        assert!(!touch.is_shown());
        assert!(touch.buttons().is_empty());
        assert!(touch.items().is_empty());
        assert_eq!(touch.banner.sz_pic, "");
    }

    #[test]
    fn init_three_buttons_in_c_order() {
        let touch = initialized();
        assert!(touch.was_init());
        assert!(touch.is_shown()); // Show() в конце UI_Touch_Menu
        assert_eq!(touch.banner.sz_pic, ART_BANNER);

        assert_eq!(
            button_names(&touch),
            vec!["Touch options", "Touch buttons", "Done"]
        );
        let pics: Vec<ButtonPic> = touch.buttons().iter().map(|b| b.pic.clone()).collect();
        assert_eq!(
            pics,
            vec![
                ButtonPic::Path("gfx/shell/btn_touch_options".to_owned()),
                ButtonPic::Path("gfx/shell/btn_touch_buttons".to_owned()),
                ButtonPic::Default(PC_DONE),
            ]
        );
        // Все кнопки — с QMF_NOTIFY, координаты AddButton: x=72, y=230+n*50.
        for (i, b) in touch.buttons().iter().enumerate() {
            assert_eq!(b.flags, QMF_NOTIFY);
            assert_eq!(b.coord, (72, 230 + i as i32 * 50));
        }
        assert_eq!(touch.buttons()[0].sz_status, "Touch sensitivity and profile options");
        assert_eq!(touch.buttons()[1].sz_status, "Add, remove, edit touch buttons");
        assert_eq!(touch.buttons()[2].sz_status, "Go back to the previous menu");
        assert_eq!(touch.buttons()[0].on_released, ButtonAction::TouchOptionsMenu);
        assert_eq!(touch.buttons()[1].on_released, ButtonAction::TouchButtonsMenu);
        assert_eq!(touch.buttons()[2].on_released, ButtonAction::Hide);

        // Предметы: background, banner, затем кнопки в порядке AddButton.
        assert_eq!(
            touch.items(),
            &[
                MenuItem::Background,
                MenuItem::Banner,
                MenuItem::Button(0),
                MenuItem::Button(1),
                MenuItem::Button(2),
            ]
        );
    }

    #[test]
    fn init_is_idempotent_like_was_init_guard() {
        let mut touch = initialized();
        let before = touch.buttons().len();
        touch.init();
        ui_touch_menu(&mut touch);
        assert_eq!(touch.buttons().len(), before);
        assert!(touch.is_shown());
    }

    #[test]
    fn precache_loads_banner() {
        let mut host = RecordingHost::default();
        ui_touch_precache(&mut host);
        assert_eq!(host.calls, vec![format!("pic_load:{ART_BANNER}")]);
    }

    #[test]
    fn menu_entry_registers_menu_touch_and_shows() {
        assert_eq!(MENU_TOUCH.cmd, "menu_touch");
        let mut touch = CMenuTouch::new();
        (MENU_TOUCH.show)(&mut touch);
        assert!(touch.is_shown());
        assert!(touch.was_init());
    }

    #[test]
    fn activate_dispatches_submenus_and_done_hides() {
        let mut touch = initialized();
        let mut host = RecordingHost::default();
        for name in ["Touch options", "Touch buttons"] {
            let idx = touch.buttons().iter().position(|b| b.sz_name == name).unwrap();
            touch.activate_button(idx, &mut host);
        }
        assert_eq!(host.calls, vec!["touch_options", "touch_buttons"]);
        assert!(touch.is_shown()); // сами подменю это меню не скрывают

        let done_idx = touch.buttons().iter().position(|b| b.sz_name == "Done").unwrap();
        touch.activate_button(done_idx, &mut host);
        assert!(!touch.is_shown());
        // Несуществующий индекс — no-op, не паника.
        touch.activate_button(usize::MAX, &mut host);
    }

    #[test]
    fn add_button_limit_matches_max_framework_picbuttons() {
        let mut touch = CMenuTouch::new();
        for i in 0..MAX_FRAMEWORK_PICBUTTONS {
            let idx = touch.add_button("X", "", ButtonPic::Default(PC_DONE), ButtonAction::Hide, 0);
            assert_eq!(idx, Some(i));
        }
        assert_eq!(
            touch.add_button("X", "", ButtonPic::Default(PC_DONE), ButtonAction::Hide, 0),
            None
        );
        assert_eq!(touch.buttons().len(), MAX_FRAMEWORK_PICBUTTONS);
    }

    #[test]
    fn constants_match_cpp_headers() {
        assert_eq!(ART_BANNER, "gfx/shell/head_touch");
        assert_eq!(QMF_NOTIFY, 1 << 9);
        assert_eq!(PC_DONE, 19);
    }
}
