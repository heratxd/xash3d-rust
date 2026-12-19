//! Порт `mainui/menus/Zoo.cpp` (пример-меню `Example` / "zoo") в Rust.
//!
//! Standalone: package `w3_b204`, edition 2021, ноль зависимостей.
//! Собственная логика файла (список из 35 картинок, стопка `bmp[]` в
//! `scrollView`, скрытие по OK/Cancel) перенесена дословно; движок и
//! фреймворк — локальные `dedup`-типы и трейт ниже (помечены `dedup`).
//!
//! Большой блок в начале `_Init` (строки 66-87 оригинала) в C++ полностью
//! закомментирован и не выполняется: `OKButton`/`CancelButton`/`Label1..4`/
//! `Entry1..5` только объявлены членами класса, в меню не добавляются.
//! Здесь они сохранены как поля с теми же именами, но `init` их не добавляет.

use std::sync::{Mutex, OnceLock};

// --- dedup: константы и минимальные типы зависимостей ---

/// dedup: `menu_int.h` `typedef int HIMAGE;` — handle to a graphic.
pub type HImage = i32;

/// dedup: `Primitive.h` `QMF_DISABLESCAILING = BIT(13)` (написание — как в
/// оригинале) — "disables CalcPosition and CalcSizes".
pub const QMF_DISABLESCAILING: u32 = 1 << 13;

/// dedup: `Primitive.h` `QMF_HIDDEN = BIT(31)` (`BaseItem::Show/Hide`).
pub const QMF_HIDDEN: u32 = 1 << 31;

/// dedup: `BaseMenu.cpp` `uiColorWhite = 0xFFFFFFFF` — дефолтный цвет
/// `CMenuAction::SetBackground(const char *path, unsigned int color = uiColorWhite)`.
pub const UI_COLOR_WHITE: u32 = 0xFFFF_FFFF;

/// dedup: `Utils.h` `PackRGBA(r,g,b,a) = (a<<24)|(r<<16)|(g)<<8|(b)`.
pub fn pack_rgba(r: u32, g: u32, b: u32, a: u32) -> u32 {
    (a << 24) | (r << 16) | (g << 8) | b
}

/// dedup: `Primitive.h` `EFocusAnimation` (порядковые значения оригинала).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum EFocusAnimation {
    /// `QM_NOFOCUSANIMATION = 0`
    NoFocusAnimation = 0,
    /// `QM_HIGHLIGHTIFFOCUS` — "just simple hightlight"
    HighlightIfFocus = 1,
    /// `QM_PULSEIFFOCUS`
    PulseIfFocus = 2,
}

impl Default for EFocusAnimation {
    fn default() -> Self {
        EFocusAnimation::NoFocusAnimation
    }
}

pub use xtypes::{Point, Size};

/// dedup: внешние вызовы движка, реально используемые в Zoo.cpp:
/// `EngFuncs::PIC_Load(const char*)` и `EngFuncs::PIC_Height(HIMAGE)`
/// (`enginecallback_menu.h`).
pub trait ZooHost {
    fn pic_load(&self, sz_pic_name: &str) -> HImage;
    fn pic_height(&self, h_pic: HImage) -> i32;
}

/// dedup: минимальный `CMenuAction` (`Action.h` / `BaseItem.h`) — только
/// поля и сеттеры, выставляемые в Zoo.cpp: `SetBackground(path)`,
/// `iFlags`, `szName`, `eFocusAnimation`, `colorFocus`, `colorBase`,
/// `pos` через `SetCoord`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CMenuAction {
    pub sz_name: String,
    pub i_flags: u32,
    pub pos: Point,
    pub color_base: u32,
    pub color_focus: u32,
    pub e_focus_animation: EFocusAnimation,
    /// `m_szBackground` (`SetBackground(path)`); `None` у цветной перегрузки.
    pub background: Option<String>,
    /// `m_iBackcolor`.
    pub back_color: u32,
    /// `m_iBackColorFocused` (только цветная перегрузка `SetBackground`).
    pub back_color_focused: u32,
    /// `m_bfillBackground`.
    pub fill_background: bool,
}

impl Default for CMenuAction {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuAction {
    pub fn new() -> Self {
        Self {
            sz_name: String::new(),
            i_flags: 0,
            pos: Point::default(),
            color_base: 0,
            color_focus: 0,
            e_focus_animation: EFocusAnimation::default(),
            background: None,
            back_color: 0,
            back_color_focused: 0,
            fill_background: false,
        }
    }

    /// `SetBackground(const char *path, color = uiColorWhite)`:
    /// `m_szBackground = path; m_iBackcolor = color; m_bfillBackground = false;`
    pub fn set_background_path(&mut self, path: &str) {
        self.background = Some(path.to_owned());
        self.back_color = UI_COLOR_WHITE;
        self.fill_background = false;
    }

    /// `SetBackground(unsigned int color, unsigned int focused = 0)`:
    /// `m_bfillBackground = true; m_szBackground = NULL; ...`
    pub fn set_background_color(&mut self, color: u32, focused: u32) {
        self.fill_background = true;
        self.background = None;
        self.back_color = color;
        self.back_color_focused = focused;
    }

    /// `BaseItem::SetCoord(x, y)`: `pos.x = x; pos.y = y;`
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.pos = Point { x, y };
    }
}

/// dedup: минимальный `CMenuField` (`Field.h`) — в активном коде Zoo.cpp
/// поля `Entry1..5` только объявлены (добавление закомментировано), поэтому
/// значим лишь сам факт существования типа-члена.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CMenuField;

/// dedup: минимальный `CMenuBackgroundBitmap` (`BackgroundBitmap.h`) —
/// в Zoo.cpp только сам факт `AddItem(background)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BackgroundBitmap;

/// dedup: запись в списке предметов меню (`CMenuItemsHolder::m_pItems`) —
/// только различие `background`/`scrollView` по порядку добавления.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItem {
    /// `AddItem(background)`
    Background,
    /// `AddItem(scrollView)`
    ScrollView,
}

/// dedup: минимальный `CMenuScrollView` (`ScrollView.h` / `ItemsHolder.h`) —
/// только `AddItem(bmp[i])` и `SetRect(x, y, w, h)`. Предметы хранятся
/// индексами в `CMenuZoo::bmp`: в C++ `AddItem` хранит указатель на
/// `bmp[i]`-член, то есть алиасинг, а не копию.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CMenuScrollView {
    /// Индексы предметов в `CMenuZoo::bmp`, в порядке `AddItem`.
    pub items: Vec<usize>,
    pub pos: Point,
    pub size: Size,
}

impl CMenuScrollView {
    pub fn new() -> Self {
        Self::default()
    }

    /// `AddItem(bmp[i])` (индекс вместо указателя на члена — см. выше).
    pub fn add_item(&mut self, bmp_index: usize) {
        self.items.push(bmp_index);
    }

    /// `BaseItem::SetRect(x, y, w, h)`: `SetCoord(x, y); SetSize(w, h);`
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.pos = Point { x, y };
        self.size = Size { w, h };
    }
}

/// `pics[]` из Zoo.cpp:89-126 — 35 путей `gfx/shell/head_*.tga` в исходном порядке.
pub const PICS: [&str; 35] = [
    "gfx/shell/head_advanced.tga",
    "gfx/shell/head_advoptions.tga",
    "gfx/shell/head_audio.tga",
    "gfx/shell/head_config.tga",
    "gfx/shell/head_controls.tga",
    "gfx/shell/head_creategame.tga",
    "gfx/shell/head_createroom.tga",
    "gfx/shell/head_customize.tga",
    "gfx/shell/head_custom.tga",
    "gfx/shell/head_filter.tga",
    "gfx/shell/head_gameopts.tga",
    "gfx/shell/head_gamepad.tga",
    "gfx/shell/head_gore.tga",
    "gfx/shell/head_inetgames.tga",
    "gfx/shell/head_keyboard.tga",
    "gfx/shell/head_lan.tga",
    "gfx/shell/head_load.tga",
    "gfx/shell/head_multi.tga",
    "gfx/shell/head_newgame.tga",
    "gfx/shell/head_playrec.tga",
    "gfx/shell/head_play.tga",
    "gfx/shell/head_readme.tga",
    "gfx/shell/head_record.tga",
    "gfx/shell/head_rooms.tga",
    "gfx/shell/head_room.tga",
    "gfx/shell/head_saveload.tga",
    "gfx/shell/head_save.tga",
    "gfx/shell/head_single.tga",
    "gfx/shell/head_specgames.tga",
    "gfx/shell/head_touch_buttons.tga",
    "gfx/shell/head_touch_options.tga",
    "gfx/shell/head_touch.tga",
    "gfx/shell/head_video.tga",
    "gfx/shell/head_vidmodes.tga",
    "gfx/shell/head_vidoptions.tga",
];

/// Размер массива `CMenuAction bmp[35]` (Zoo.cpp:56, цикл `i < 35`).
pub const BMP_COUNT: usize = 35;

// --- CMenuZoo (Zoo.cpp:25-58) ---

/// Порт `class CMenuZoo : public CMenuFramework`, ctor `CMenuFramework("Example")`.
/// `g_Zoo` из оригинала — статический глобальный экземпляр (см. `zoo()`).
#[derive(Debug)]
pub struct CMenuZoo {
    /// Имя меню из ctor: `CMenuFramework("Example")`.
    pub name: String,
    /// Флаги уровня `CMenuBaseItem::iFlags` — здесь только `QMF_HIDDEN`
    /// (семантика `Show`/`Hide`/`IsVisible` из `BaseItem.h`).
    pub i_flags: u32,
    /// Список предметов в порядке `AddItem` активного `_Init`.
    pub items: Vec<MenuItem>,
    /// dedup: `background` из `CMenuFramework` (`AddItem(background)`).
    pub background: BackgroundBitmap,

    // Члены Zoo.cpp:44-54. В активном `_Init` не используются (блок
    // добавления закомментирован в оригинале) — сохранены для верности.
    pub ok_button: CMenuAction,
    pub cancel_button: CMenuAction,
    pub label1: CMenuAction,
    pub label2: CMenuAction,
    pub label3: CMenuAction,
    pub label4: CMenuAction,
    pub entry1: CMenuField,
    pub entry2: CMenuField,
    pub entry3: CMenuField,
    pub entry4: CMenuField,
    pub entry5: CMenuField,

    /// `CMenuAction bmp[35]`.
    pub bmp: [CMenuAction; BMP_COUNT],
    /// `CMenuScrollView scrollView`.
    pub scroll_view: CMenuScrollView,
}

impl Default for CMenuZoo {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuZoo {
    /// Ctor: `CMenuZoo() : CMenuFramework("Example") { }`.
    pub fn new() -> Self {
        Self {
            name: "Example".to_owned(),
            i_flags: 0,
            items: Vec::new(),
            background: BackgroundBitmap,
            ok_button: CMenuAction::new(),
            cancel_button: CMenuAction::new(),
            label1: CMenuAction::new(),
            label2: CMenuAction::new(),
            label3: CMenuAction::new(),
            label4: CMenuAction::new(),
            entry1: CMenuField,
            entry2: CMenuField,
            entry3: CMenuField,
            entry4: CMenuField,
            entry5: CMenuField,
            bmp: std::array::from_fn(|_| CMenuAction::new()),
            scroll_view: CMenuScrollView::new(),
        }
    }

    /// `CMenuFramework::AddItem` (dedup-семантика: порядок добавления).
    pub fn add_item(&mut self, item: MenuItem) {
        self.items.push(item);
    }

    /// `BaseItem::Show()`: `iFlags &= ~QMF_HIDDEN`.
    pub fn show(&mut self) {
        self.i_flags &= !QMF_HIDDEN;
    }

    /// `BaseItem::Hide()`: `iFlags |= QMF_HIDDEN`.
    pub fn hide(&mut self) {
        self.i_flags |= QMF_HIDDEN;
    }

    /// `BaseItem::IsVisible()`: `!(iFlags & QMF_HIDDEN)`.
    pub fn is_visible(&self) -> bool {
        self.i_flags & QMF_HIDDEN == 0
    }

    /// `CMenuZoo::OKButtonCommand(pSelf, pExtra)`: `pSelf->Parent()->Hide()`.
    /// Родитель пункта — само меню, поэтому метод на `CMenuZoo`.
    pub fn ok_button_command(&mut self) {
        self.hide();
    }

    /// `CMenuZoo::CancelButtonCommand(pSelf, pExtra)`: `pSelf->Parent()->Hide()`
    /// (тело идентично OK в оригинале).
    pub fn cancel_button_command(&mut self) {
        self.hide();
    }

    /// `_Init()` (Zoo.cpp:64-149), только активная часть: закомментированный
    /// блок с кнопками/лейблами/полями (66-87) не выполняется и здесь опущен.
    ///
    /// Как в C++, без гарда от повторного вызова: повторный `init` заново
    /// загружает картинки, переставляет `bmp[]` и добавляет ещё пару
    /// `background`/`scrollView` в список предметов.
    pub fn init(&mut self, host: &dyn ZooHost) {
        for (i, pic_path) in PICS.iter().enumerate() {
            let pic = host.pic_load(pic_path);

            // Координаты считаются до настройки bmp[i], как в оригинале:
            // i == 0 -> (0, 0); иначе x/y берутся от bmp[i-1], а к y
            // прибавляется высота ТЕКУЩЕЙ картинки PIC_Height(pic).
            let coord = if i == 0 {
                Point { x: 0, y: 0 }
            } else {
                let prev = self.bmp[i - 1].pos;
                Point {
                    x: prev.x,
                    y: prev.y + host.pic_height(pic),
                }
            };

            let item = &mut self.bmp[i];
            item.set_background_path(pic_path);
            item.i_flags |= QMF_DISABLESCAILING;
            item.sz_name = (*pic_path).to_owned();
            item.e_focus_animation = EFocusAnimation::HighlightIfFocus;
            item.color_focus = pack_rgba(255, 255, 255, 255);
            item.color_base = pack_rgba(128, 128, 128, 255);
            item.set_coord(coord.x, coord.y);

            self.scroll_view.add_item(i);
        }

        self.scroll_view.set_rect(0, 0, 1024, 768);

        self.add_item(MenuItem::Background);
        self.add_item(MenuItem::ScrollView);
    }

    /// `_VidInit()` (Zoo.cpp:151-154) — пустой в оригинале.
    pub fn vid_init(&mut self) {}
}

/// `UI_Zoo_Precache()` (Zoo.cpp:156-159) — пустой: вызов
/// `g_Zoo.SetResourceFilename("resource/CDKeyEntryDialog.res")` закомментирован.
pub fn ui_zoo_precache() {}

/// `UI_Zoo_Menu()` (Zoo.cpp:161-165): `UI_Zoo_Precache(); g_Zoo.Show();`
/// Здесь `g_Zoo` передаётся параметром (см. также глобальный `zoo()`).
pub fn ui_zoo_menu(zoo: &mut CMenuZoo) {
    ui_zoo_precache();
    zoo.show();
}

/// Глобальный экземпляр вместо `static CMenuZoo g_Zoo` (Zoo.cpp:58).
pub fn zoo() -> &'static Mutex<CMenuZoo> {
    static ZOO: OnceLock<Mutex<CMenuZoo>> = OnceLock::new();
    ZOO.get_or_init(|| Mutex::new(CMenuZoo::new()))
}

/// `UI_Zoo_Menu()` для глобального `g_Zoo`: precache + `Show`.
/// Как и в оригинале, `_Init` здесь не вызывается — его по контракту
/// фреймворка дергает `Show` при первом показе (dedup, см. SUMMARY).
pub fn ui_zoo_menu_global() {
    ui_zoo_precache();
    let mut zoo = zoo().lock().unwrap();
    zoo.show();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// Фейковый хост: `pic_load` возвращает индекс пути в `PICS`,
    /// `pic_height` — `(idx + 1) * 10`; запоминает порядок загрузок.
    struct FakeHost {
        loads: RefCell<Vec<String>>,
    }

    impl FakeHost {
        fn new() -> Self {
            Self {
                loads: RefCell::new(Vec::new()),
            }
        }
    }

    impl ZooHost for FakeHost {
        fn pic_load(&self, sz_pic_name: &str) -> HImage {
            self.loads.borrow_mut().push(sz_pic_name.to_owned());
            PICS.iter()
                .position(|p| *p == sz_pic_name)
                .expect("unknown pic") as i32
        }

        fn pic_height(&self, h_pic: HImage) -> i32 {
            (h_pic + 1) * 10
        }
    }

    fn initialized_zoo() -> (CMenuZoo, FakeHost) {
        let mut zoo = CMenuZoo::new();
        let host = FakeHost::new();
        zoo.init(&host);
        (zoo, host)
    }

    #[test]
    fn pics_table_matches_original_order_and_count() {
        assert_eq!(PICS.len(), BMP_COUNT);
        assert_eq!(PICS[0], "gfx/shell/head_advanced.tga");
        assert_eq!(PICS[9], "gfx/shell/head_filter.tga");
        assert_eq!(PICS[20], "gfx/shell/head_play.tga");
        assert_eq!(PICS[29], "gfx/shell/head_touch_buttons.tga");
        assert_eq!(PICS[30], "gfx/shell/head_touch_options.tga");
        assert_eq!(PICS[31], "gfx/shell/head_touch.tga");
        assert_eq!(PICS[32], "gfx/shell/head_video.tga");
        assert_eq!(PICS[33], "gfx/shell/head_vidmodes.tga");
        assert_eq!(PICS[34], "gfx/shell/head_vidoptions.tga");
        // Все пути уникальны и лежат в gfx/shell/.
        for (i, p) in PICS.iter().enumerate() {
            assert!(p.starts_with("gfx/shell/head_") && p.ends_with(".tga"));
            assert!(!PICS[..i].contains(p), "duplicate pic: {p}");
        }
    }

    #[test]
    fn new_zoo_is_example_menu_with_declared_but_unused_members() {
        let zoo = CMenuZoo::new();
        assert_eq!(zoo.name, "Example");
        assert!(zoo.is_visible());
        assert!(zoo.items.is_empty());
        assert!(zoo.scroll_view.items.is_empty());
        // Entry1..5 / Label1..4 / OK / Cancel только объявлены: до init пустые.
        assert_eq!(zoo.ok_button.sz_name, "");
        assert_eq!(zoo.label4.sz_name, "");
        assert_eq!(zoo.bmp.len(), 35);
    }

    #[test]
    fn init_loads_all_pics_in_order() {
        let (_zoo, host) = initialized_zoo();
        let loads = host.loads.borrow();
        assert_eq!(loads.len(), 35);
        for (i, loaded) in loads.iter().enumerate() {
            assert_eq!(loaded, PICS[i]);
        }
    }

    #[test]
    fn init_stacks_bmp_by_previous_y_plus_current_height() {
        let (zoo, _host) = initialized_zoo();
        // h(i) = (i+1)*10; bmp[0]=(0,0), bmp[i].y = bmp[i-1].y + h(i).
        assert_eq!(zoo.bmp[0].pos, Point { x: 0, y: 0 });
        assert_eq!(zoo.bmp[1].pos, Point { x: 0, y: 20 });
        assert_eq!(zoo.bmp[2].pos, Point { x: 0, y: 50 });
        assert_eq!(zoo.bmp[3].pos, Point { x: 0, y: 90 });
        // Сумма h(1)..=h(34) = 20+30+...+350 = 6290.
        assert_eq!(zoo.bmp[34].pos, Point { x: 0, y: 6290 });
    }

    #[test]
    fn init_sets_bmp_fields_per_original() {
        let (zoo, _host) = initialized_zoo();
        for (i, item) in zoo.bmp.iter().enumerate() {
            assert_eq!(item.sz_name, PICS[i]);
            assert_eq!(item.background.as_deref(), Some(PICS[i]));
            assert_eq!(item.back_color, UI_COLOR_WHITE);
            assert!(!item.fill_background);
            assert_ne!(item.i_flags & QMF_DISABLESCAILING, 0);
            assert_eq!(item.e_focus_animation, EFocusAnimation::HighlightIfFocus);
            assert_eq!(item.color_focus, 0xFFFF_FFFF);
            assert_eq!(item.color_base, 0xFF80_8080);
        }
    }

    #[test]
    fn init_sets_scroll_view_rect_and_adds_background_then_scroll_view() {
        let (zoo, _host) = initialized_zoo();
        assert_eq!(zoo.scroll_view.pos, Point { x: 0, y: 0 });
        assert_eq!(zoo.scroll_view.size, Size { w: 1024, h: 768 });
        assert_eq!(zoo.scroll_view.items, (0..35).collect::<Vec<_>>());
        // Активный _Init добавляет только background и scrollView:
        // OK/Cancel/Labels/Entries остаются вне списка (они закомментированы).
        assert_eq!(
            zoo.items,
            vec![MenuItem::Background, MenuItem::ScrollView]
        );
    }

    #[test]
    fn ok_and_cancel_commands_hide_menu() {
        let mut zoo = CMenuZoo::new();
        assert!(zoo.is_visible());

        zoo.ok_button_command();
        assert!(!zoo.is_visible());
        assert_ne!(zoo.i_flags & QMF_HIDDEN, 0);

        zoo.show();
        assert!(zoo.is_visible());

        zoo.cancel_button_command();
        assert!(!zoo.is_visible());
    }

    #[test]
    fn vid_init_and_precache_are_noops_ui_zoo_menu_shows() {
        let mut zoo = CMenuZoo::new();
        zoo.hide();
        zoo.vid_init();
        assert!(!zoo.is_visible());
        assert!(zoo.items.is_empty());

        ui_zoo_precache();
        ui_zoo_menu(&mut zoo);
        assert!(zoo.is_visible());
    }

    #[test]
    fn pack_rgba_packs_argb_like_utils_h() {
        assert_eq!(pack_rgba(255, 255, 255, 255), 0xFFFF_FFFF);
        assert_eq!(pack_rgba(128, 128, 128, 255), 0xFF80_8080);
        assert_eq!(pack_rgba(0x11, 0x22, 0x33, 0x44), 0x4411_2233);
        assert_eq!(QMF_DISABLESCAILING, 1 << 13);
        assert_eq!(EFocusAnimation::HighlightIfFocus as i32, 1);
    }

    #[test]
    fn repeat_init_has_no_guard_like_original() {
        // В C++ _Init без гарда: второй вызов заново добавляет
        // background/scrollView и дублирует индексы в scrollView,
        // а bmp[] пересобирается с нуля (первый элемент снова в (0,0)).
        let (mut zoo, host) = initialized_zoo();
        zoo.init(&host);
        assert_eq!(zoo.scroll_view.items.len(), 70);
        assert_eq!(
            zoo.items,
            vec![
                MenuItem::Background,
                MenuItem::ScrollView,
                MenuItem::Background,
                MenuItem::ScrollView,
            ]
        );
        assert_eq!(zoo.bmp[0].pos, Point { x: 0, y: 0 });
        assert_eq!(zoo.bmp[2].pos, Point { x: 0, y: 50 });
    }
}
