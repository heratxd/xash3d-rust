//! Порт `mainui/menus/Video.cpp` (меню Video) в Rust.
//!
//! Standalone: package `w3_b201`, edition 2021, ноль зависимостей.
//! Собственная логика файла (состав кнопок, порядок инициализации,
//! precache баннера) перенесена дословно; движок и фреймворк — локальные
//! `dedup`-типы и трейт ниже (помечены `dedup`).

// --- Константы и dedup-типы зависимостей ---

/// `ART_BANNER` (`#define` в Video.cpp).
pub const ART_BANNER: &str = "gfx/shell/head_video";

/// dedup: `Primitive.h` `QMF_NOTIFY = BIT(9)` — "draw notify at right screen side".
pub const QMF_NOTIFY: i32 = 1 << 9;

/// dedup: `Framework.h` `MAX_FRAMEWORK_PICBUTTONS`.
pub const MAX_FRAMEWORK_PICBUTTONS: usize = 16;

// dedup: `BtnsBMPTable.h` `EDefaultBtns` — id кнопок этого меню,
// значения enum в оригинале порядковые
// (PC_DONE = 19, PC_VID_OPT = 23, PC_VID_MODES = 24).
pub const PC_DONE: i32 = 19;
/// dedup: `PC_VID_OPT` из `EDefaultBtns` (`BtnsBMPTable.h`).
pub const PC_VID_OPT: i32 = 23;
/// dedup: `PC_VID_MODES` из `EDefaultBtns` (`BtnsBMPTable.h`).
pub const PC_VID_MODES: i32 = 24;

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
    /// `UI_VidOptions_Menu`
    VidOptionsMenu,
    /// `UI_VidModes_Menu`
    VidModesMenu,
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
/// в Video.cpp только сам факт `AddItem(background)`.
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

/// dedup: всё, что Video.cpp берёт снаружи: `EngFuncs::PIC_Load` и
/// меню-разделы `UI_VidOptions_Menu` / `UI_VidModes_Menu` (`BaseMenu.h`).
pub trait VideoHost {
    /// `EngFuncs::PIC_Load(const char *picturename)`.
    fn pic_load(&mut self, path: &str);
    /// `UI_VidOptions_Menu(void)`
    fn ui_vid_options_menu(&mut self);
    /// `UI_VidModes_Menu(void)`
    fn ui_vid_modes_menu(&mut self);
}

// --- Порт Video.cpp ---

/// `static CMenuFramework video("CMenuVideo")` (Video.cpp:45) — не подкласс,
/// а голый экземпляр `CMenuFramework`; база `CMenuBaseWindow`/
/// `CMenuItemsHolder` — композиция dedup-полей ниже.
#[derive(Debug, Clone)]
pub struct CMenuVideo {
    /// Имя из ctor `CMenuFramework("CMenuVideo")`.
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

impl Default for CMenuVideo {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuVideo {
    /// Ctor: `CMenuFramework("CMenuVideo")`.
    pub fn new() -> Self {
        Self {
            name: "CMenuVideo".to_owned(),
            background: BackgroundBitmap,
            banner: BannerBitmap::new(),
            items: Vec::new(),
            buttons: Vec::new(),
            was_init: false,
            shown: false,
        }
    }

    /// Тело `if (!video.WasInit()) { ... }` из `UI_Video_Menu`
    /// (Video.cpp:47-56): выполняется один раз. Строки `L("...")` переданы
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
            "Video options",
            "Set video options such as screen size, gamma and image quality.",
            ButtonPic::default_btn(PC_VID_OPT),
            ButtonAction::VidOptionsMenu,
            QMF_NOTIFY,
        );

        self.add_button(
            "Video modes",
            "Set video modes and configure 3D accelerators.",
            ButtonPic::default_btn(PC_VID_MODES),
            ButtonAction::VidModesMenu,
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
    pub fn activate_button(&mut self, index: usize, host: &mut dyn VideoHost) {
        let Some(btn) = self.buttons.get(index) else {
            return;
        };
        match btn.on_released {
            ButtonAction::VidOptionsMenu => host.ui_vid_options_menu(),
            ButtonAction::VidModesMenu => host.ui_vid_modes_menu(),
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

/// `static CMenuFramework video` внутри `UI_Video_Menu` (Video.cpp:45) —
/// глобальный экземпляр меню. В Rust — `OnceLock<Mutex<..>>` (std, zero deps).
pub fn ui_video() -> &'static std::sync::Mutex<CMenuVideo> {
    static UI_VIDEO: std::sync::OnceLock<std::sync::Mutex<CMenuVideo>> =
        std::sync::OnceLock::new();
    UI_VIDEO.get_or_init(|| std::sync::Mutex::new(CMenuVideo::new()))
}

/*
=================
UI_Video_Precache
=================
*/
/// `UI_Video_Precache`: `EngFuncs::PIC_Load( ART_BANNER );`
pub fn ui_video_precache(host: &mut dyn VideoHost) {
    host.pic_load(ART_BANNER);
}

/*
=================
UI_Video_Menu
=================
*/
/// `UI_Video_Menu` для переданного экземпляра: `if (!WasInit()) { ... }`
/// затем `video.Show();` (глобальный `ui_video()` — та же семантика через
/// lock у вызывающего).
pub fn ui_video_menu(video: &mut CMenuVideo) {
    video.init();
    video.show();
}

/// dedup: `CMenuEntry` + `ADD_MENU(menu_video, UI_Video_Precache,
/// UI_Video_Menu)` (`BaseMenu.h`) — регистрация команды меню;
/// сам список `CMenuEntry` принадлежит общему крейту меню.
pub struct MenuEntry {
    /// Команда (`#cmd` в макросе).
    pub cmd: &'static str,
    pub precache: fn(&mut dyn VideoHost),
    pub show: fn(&mut CMenuVideo),
}

/// `ADD_MENU( menu_video, UI_Video_Precache, UI_Video_Menu );`
pub const MENU_VIDEO: MenuEntry = MenuEntry {
    cmd: "menu_video",
    precache: ui_video_precache,
    show: ui_video_menu,
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Записывающий хост: фиксирует каждый внешний вызов по порядку.
    #[derive(Debug, Default)]
    struct RecordingHost {
        calls: Vec<String>,
    }

    impl VideoHost for RecordingHost {
        fn pic_load(&mut self, path: &str) {
            self.calls.push(format!("pic_load:{path}"));
        }
        fn ui_vid_options_menu(&mut self) {
            self.calls.push("vid_options".to_owned());
        }
        fn ui_vid_modes_menu(&mut self) {
            self.calls.push("vid_modes".to_owned());
        }
    }

    fn initialized() -> CMenuVideo {
        let mut video = CMenuVideo::new();
        ui_video_menu(&mut video);
        video
    }

    fn button_names(video: &CMenuVideo) -> Vec<&str> {
        video.buttons().iter().map(|b| b.sz_name.as_str()).collect()
    }

    #[test]
    fn ctor_defaults() {
        let video = CMenuVideo::new();
        assert_eq!(video.name, "CMenuVideo");
        assert!(!video.was_init());
        assert!(!video.is_shown());
        assert!(video.buttons().is_empty());
        assert!(video.items().is_empty());
        assert_eq!(video.banner.sz_pic, "");
    }

    #[test]
    fn init_three_buttons_in_c_order() {
        let video = initialized();
        assert!(video.was_init());
        assert!(video.is_shown()); // Show() в конце UI_Video_Menu
        assert_eq!(video.banner.sz_pic, ART_BANNER);

        assert_eq!(
            button_names(&video),
            vec!["Video options", "Video modes", "Done"]
        );
        let pics: Vec<ButtonPic> = video.buttons().iter().map(|b| b.pic.clone()).collect();
        assert_eq!(
            pics,
            vec![
                ButtonPic::Default(PC_VID_OPT),
                ButtonPic::Default(PC_VID_MODES),
                ButtonPic::Default(PC_DONE),
            ]
        );
        // Все кнопки — с QMF_NOTIFY, координаты AddButton: x=72, y=230+n*50.
        for (i, b) in video.buttons().iter().enumerate() {
            assert_eq!(b.flags, QMF_NOTIFY);
            assert_eq!(b.coord, (72, 230 + i as i32 * 50));
        }
        assert_eq!(
            video.buttons()[0].sz_status,
            "Set video options such as screen size, gamma and image quality."
        );
        assert_eq!(
            video.buttons()[1].sz_status,
            "Set video modes and configure 3D accelerators."
        );
        assert_eq!(video.buttons()[2].sz_status, "Go back to the previous menu");
        assert_eq!(video.buttons()[0].on_released, ButtonAction::VidOptionsMenu);
        assert_eq!(video.buttons()[1].on_released, ButtonAction::VidModesMenu);
        assert_eq!(video.buttons()[2].on_released, ButtonAction::Hide);

        // Предметы: background, banner, затем кнопки в порядке AddButton.
        assert_eq!(
            video.items(),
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
        let mut video = initialized();
        let before = video.buttons().len();
        video.init();
        ui_video_menu(&mut video);
        assert_eq!(video.buttons().len(), before);
        assert!(video.is_shown());
    }

    #[test]
    fn precache_loads_banner() {
        let mut host = RecordingHost::default();
        ui_video_precache(&mut host);
        assert_eq!(host.calls, vec![format!("pic_load:{ART_BANNER}")]);
    }

    #[test]
    fn menu_entry_registers_menu_video_and_shows() {
        assert_eq!(MENU_VIDEO.cmd, "menu_video");
        let mut video = CMenuVideo::new();
        (MENU_VIDEO.show)(&mut video);
        assert!(video.is_shown());
        assert!(video.was_init());
    }

    #[test]
    fn activate_dispatches_submenus_and_done_hides() {
        let mut video = initialized();
        let mut host = RecordingHost::default();
        for name in ["Video options", "Video modes"] {
            let idx = video.buttons().iter().position(|b| b.sz_name == name).unwrap();
            video.activate_button(idx, &mut host);
        }
        assert_eq!(host.calls, vec!["vid_options", "vid_modes"]);
        assert!(video.is_shown()); // сами подменю это меню не скрывают

        let done_idx = video.buttons().iter().position(|b| b.sz_name == "Done").unwrap();
        video.activate_button(done_idx, &mut host);
        assert!(!video.is_shown());
        // Несуществующий индекс — no-op, не паника.
        video.activate_button(usize::MAX, &mut host);
    }

    #[test]
    fn add_button_limit_matches_max_framework_picbuttons() {
        let mut video = CMenuVideo::new();
        for i in 0..MAX_FRAMEWORK_PICBUTTONS {
            let idx = video.add_button("X", "", ButtonPic::Default(PC_DONE), ButtonAction::Hide, 0);
            assert_eq!(idx, Some(i));
        }
        assert_eq!(
            video.add_button("X", "", ButtonPic::Default(PC_DONE), ButtonAction::Hide, 0),
            None
        );
        assert_eq!(video.buttons().len(), MAX_FRAMEWORK_PICBUTTONS);
    }

    #[test]
    fn constants_match_cpp_headers() {
        assert_eq!(ART_BANNER, "gfx/shell/head_video");
        assert_eq!(QMF_NOTIFY, 1 << 9);
        assert_eq!(PC_DONE, 19);
        assert_eq!(PC_VID_OPT, 23);
        assert_eq!(PC_VID_MODES, 24);
    }
}
