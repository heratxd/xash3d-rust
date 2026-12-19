//! Порт `mainui/menus/VideoOptions.cpp` (`CMenuVidOptions`, 251 строка)
//! в Rust.
//!
//! Standalone: package `w3_b203`, edition 2021, ноль зависимостей.
//! Движок/UI-виджеты/фреймворк — локальные `dedup`-типы и трейты ниже;
//! логика самого экрана (GammaUpdate/GammaGet/SaveAndPopMenu,
//! `CMenuVidPreview::Draw`, _Init/_VidInit/Precache/Menu) — дословно.

/// dedup: `ART_BANNER` из VideoOptions.cpp:27.
pub const ART_BANNER: &str = "gfx/shell/head_vidoptions";
/// dedup: `ART_GAMMA` из VideoOptions.cpp:28.
pub const ART_GAMMA: &str = "gfx/shell/gamma";

/// dedup: `RemapVal` (`Utils.h:126`):
/// `C + (D - C) * (val - A) / (B - A)`.
pub fn remap_val(val: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    c + (d - c) * (val - a) / (b - a)
}

// --- dedup: примитивы из Primitive.h / BaseMenu ---

pub use xtypes::{Point, Size};

/// dedup: `QMF_GRAYED = BIT(1)` (`Primitive.h:54`).
pub const QMF_GRAYED: u32 = 1 << 1;
/// dedup: `QMF_INACTIVE = BIT(2)` (`Primitive.h:55`).
pub const QMF_INACTIVE: u32 = 1 << 2;
/// dedup: `QMF_DROPSHADOW = BIT(4)` (`Primitive.h:56`); ставится ctor'ами
/// CheckBox/Slider.
pub const QMF_DROPSHADOW: u32 = 1 << 4;

/// dedup: `uiColorWhite = 0xFFFFFFFF` (`BaseMenu.cpp:75`).
pub const UI_COLOR_WHITE: u32 = 0xFFFF_FFFF;

/// dedup: `HIMAGE` (`engine/menu_int.h:23`) — `typedef int HIMAGE`.
pub type HIMAGE = i32;
/// dedup: `PIC_KEEP_RGBDATA = (1U << 1)` (`engine/menu_int.h:27`).
/// В ветке `#else` VideoOptions.cpp использует `PIC_KEEP_SOURCE`, но
/// такого макроса в дереве нет (флаг не определён); определён именно
/// `PIC_KEEP_RGBDATA`, поэтому порт берёт первую ветку (см. NEEDS).
pub const PIC_KEEP_RGBDATA: u32 = 1 << 1;

/// dedup: `EDefaultBtns` (`BtnsBMPTable.h`) — здесь только используемый
/// экраном `PC_DONE = 19` (позиция в enum C дословно сохранена).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EDefaultBtns {
    Done = 19,
}

/// dedup: `PC_DONE` из `BtnsBMPTable.h:40`.
pub const PC_DONE: EDefaultBtns = EDefaultBtns::Done;

// --- dedup: минимальный CMenuBaseItem (BaseItem.h) ---

/// dedup: минимальная база `CMenuBaseItem` — поля и методы, реально
/// используемые VideoOptions: `pos`/`size`, `iFlags`, `szName`/
/// `szStatusText`/`szTag`, `SetCoord`/`SetSize`/`SetRect`,
/// `SetNameAndStatus`, `SetGrayed`. Плюс `sc_pos`/`sc_size` —
/// рендерные `m_scPos`/`m_scSize`, нужные `CMenuVidPreview::Draw`
/// (в C их заполняет `CalcPosition`/`CalcSizes` фреймворка — здесь
/// задаются явно, см. NEEDS).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MenuBaseItem {
    pub pos: Point,
    pub size: Size,
    pub sc_pos: Point,
    pub sc_size: Size,
    pub i_flags: u32,
    pub name: String,
    pub status_text: String,
    pub tag: Option<String>,
}

impl MenuBaseItem {
    pub fn new() -> Self {
        Self::default()
    }
    /// `SetNameAndStatus(name, status, tag = NULL)` из BaseItem.h.
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.name = name.to_owned();
        self.status_text = status.to_owned();
        self.tag = None;
    }
    /// `SetCoord(x, y)`.
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.pos = Point::new(x, y);
    }
    pub fn set_size(&mut self, w: i32, h: i32) {
        self.size = Size::new(w, h);
    }
    /// `SetRect(x, y, w, h)` = `SetCoord` + `SetSize`.
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.set_coord(x, y);
        self.set_size(w, h);
    }
    pub fn add_flag(&mut self, flag: u32) {
        self.i_flags |= flag;
    }
    pub fn has_flag(&self, flag: u32) -> bool {
        self.i_flags & flag != 0
    }
    /// `SetGrayed(bool)` из BaseItem.h: `|= QMF_GRAYED` / `&= ~QMF_GRAYED`.
    pub fn set_grayed(&mut self, grayed: bool) {
        if grayed {
            self.i_flags |= QMF_GRAYED;
        } else {
            self.i_flags &= !QMF_GRAYED;
        }
    }
    pub fn is_grayed(&self) -> bool {
        self.has_flag(QMF_GRAYED)
    }
}

// --- dedup: движковые вызовы за трейтами ---

/// dedup: `EngFuncs` (`enginecallback_menu.h`) + `UI_IsXashFWGS` +
/// `UI_ScaleCoords` — только вызовы, используемые VideoOptions.cpp
/// и минимумом Editable. `pic_load(path, flags)` —
/// `PIC_Load(path, flags)` с `flags = 0` по умолчанию в C;
/// `process_image(texnum, gamma)` — `ProcessImage` с дефолтными
/// `topColor = bottomColor = -1`; `scale_x` — `uiStatic.scaleX`
/// (`BaseMenu.h:96`, float).
pub trait EngFuncs {
    fn get_cvar_float(&mut self, name: &str) -> f32;
    fn cvar_set_value(&mut self, name: &str, value: f32);
    fn pic_load(&mut self, path: &str, flags: u32) -> HIMAGE;
    fn process_image(&mut self, texnum: HIMAGE, gamma: f32);
    fn client_cmd(&mut self, immediate: bool, cmd: &str);
    fn is_xash_fwgs(&self) -> bool;
    fn scale_x(&self) -> f32;
}

/// dedup: отрисовка за трейтом (в C — `UI_DrawPic` /
/// `UI_DrawRectangleExt` из `BaseMenu.h:190,201` через движок).
/// Рисует только `CMenuVidPreview::Draw` — единственный собственный
/// `Draw` этого экрана.
pub trait UiDraw {
    fn draw_pic(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32, pic: &str);
    fn draw_rectangle_ext(&mut self, pos: Point, size: Size, color: u32, outline_width: i32);
}

/// Записывающая реализация [`UiDraw`] для тестов и разбора команд.
#[derive(Debug, Default)]
pub struct RecordingUi {
    pub pics: Vec<(i32, i32, i32, i32, u32, String)>,
    pub rects: Vec<(Point, Size, u32, i32)>,
}

impl RecordingUi {
    pub fn new() -> Self {
        Self::default()
    }
}

impl UiDraw for RecordingUi {
    fn draw_pic(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32, pic: &str) {
        self.pics.push((x, y, w, h, color, pic.to_owned()));
    }
    fn draw_rectangle_ext(&mut self, pos: Point, size: Size, color: u32, outline_width: i32) {
        self.rects.push((pos, size, color, outline_width));
    }
}

// --- dedup: CMenuEditable минимум (Editable.h/.cpp, тип CVAR_VALUE) ---

/// dedup: ядро `CMenuEditable` для `CVAR_VALUE`: имя cvar, `m_flValue`,
/// `m_flOriginalValue`, `bUpdateImmediately` (у статического инстанса
/// экрана в C — `false`, zero-init; ctor Editable его не ставит).
/// Методы — дословно цепочка `LinkCvar(name, CVAR_VALUE)` без
/// `onCvarGet` (`UpdateCvar` при `m_bForceUpdate` → `SetOriginalValue`
/// → `SetCvarValue`), `SetCvarValue`, `SetOriginalValue`, `WriteCvar`
/// без колбэков `onCvarChange`/`onCvarWrite` (в VideoOptions их нет —
/// `onChanged`/`onCvarGet` экрана это события BaseItem, диспетчерят
/// методы экрана, см. [`CMenuVidOptions::gamma_update`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CMenuEditable {
    cvar_name: Option<String>,
    value: f32,
    original_value: f32,
    pub b_update_immediately: bool,
}

impl CMenuEditable {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn cvar_name(&self) -> Option<&str> {
        self.cvar_name.as_deref()
    }
    /// Начало `LinkCvar`: только `m_szCvarName = name`. Нужно gamma:
    /// в C `LinkCvar` ставит имя, затем `UpdateCvar` при заданном
    /// `onCvarGet` зовёт `GammaGet` вместо generic-ветки.
    pub fn set_cvar_name(&mut self, name: &str) {
        self.cvar_name = Some(name.to_owned());
    }
    /// `CvarValue()` — `m_flValue` (не текущее значение виджета).
    pub fn cvar_value(&self) -> f32 {
        self.value
    }
    pub fn original_value(&self) -> f32 {
        self.original_value
    }
    /// Часть `LinkCvar(name, CVAR_VALUE)` без `onCvarGet`: имя +
    /// чтение cvar + `SetOriginalValue`. Возвращает значение cvar;
    /// вызывающий виджет затем зовёт свой `UpdateEditable`
    /// (как в C после `SetOriginalValue` при `haveUpdate`).
    fn link_cvar_force(&mut self, name: &str, eng: &mut dyn EngFuncs) -> f32 {
        self.cvar_name = Some(name.to_owned());
        let val = eng.get_cvar_float(name);
        self.set_original_value(val, eng);
        val
    }
    /// `SetOriginalValue(val)`: `m_flValue = m_flOriginalValue = val`,
    /// затем `SetCvarValue(m_flOriginalValue)`.
    pub fn set_original_value(&mut self, val: f32, eng: &mut dyn EngFuncs) {
        self.value = val;
        self.original_value = val;
        self.set_cvar_value(self.original_value, eng);
    }
    /// `SetCvarValue(value)`: `m_flValue = value`; при
    /// `bUpdateImmediately` — сразу `WriteCvar()` в движок.
    pub fn set_cvar_value(&mut self, value: f32, eng: &mut dyn EngFuncs) {
        self.value = value;
        if self.b_update_immediately {
            self.write_cvar(eng);
        }
    }
    /// `WriteCvar()` без `onCvarWrite`: `CvarSetValue(name, m_flValue)`.
    /// Без связанного имени в C не вызывается — здесь no-op.
    pub fn write_cvar(&self, eng: &mut dyn EngFuncs) {
        if let Some(name) = &self.cvar_name {
            eng.cvar_set_value(name, self.value);
        }
    }
}

// --- dedup: CMenuSlider минимум (Slider.h/.cpp) ---

/// dedup: действие `onChanged`-колбэка слайдера экрана. В C:
/// `screenSize.onChanged = WriteCvarCb`,
/// `gammaIntensity.onChanged = VoidCb(&CMenuVidOptions::GammaUpdate)`,
/// у `glareReduction` колбэка нет (значение пишется только
/// `SaveAndPopMenu`). Диспетчеры — методы экрана.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SliderOnChanged {
    #[default]
    None,
    WriteCvar,
    GammaUpdate,
}

/// dedup: действие `onCvarGet`-колбэка слайдера. Только у gamma:
/// `gammaIntensity.onCvarGet = VoidCb(&CMenuVidOptions::GammaGet)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SliderOnCvarGet {
    #[default]
    None,
    GammaGet,
}

/// dedup: `CMenuSlider : public CMenuEditable` — ctor как в C
/// (size `200 x (2 + 6*2)`, `m_flRange = 1.0`, `QMF_DROPSHADOW`),
/// `Setup(min, max, range)`, `SetCurrentValue` тернарным клампом,
/// `LinkCvar` → `CVAR_VALUE`, `UpdateEditable()`: `m_flCurValue =
/// GetCvarFloat(name)` без клампа (Slider.cpp:209), `WriteCvar`
/// из Editable.
#[derive(Debug, Clone, PartialEq)]
pub struct CMenuSlider {
    pub base: MenuBaseItem,
    pub editable: CMenuEditable,
    min_value: f32,
    max_value: f32,
    cur_value: f32,
    range: f32,
    pub i_keep_slider: i32,
    pub slider_outline_width: i32,
    pub on_changed: SliderOnChanged,
    pub on_cvar_get: SliderOnCvarGet,
}

impl Default for CMenuSlider {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuSlider {
    pub fn new() -> Self {
        let mut base = MenuBaseItem::new();
        base.set_size(200, 2 + 6 * 2);
        base.add_flag(QMF_DROPSHADOW);
        Self {
            base,
            editable: CMenuEditable::new(),
            min_value: 0.0,
            max_value: 0.0,
            cur_value: 0.0,
            range: 1.0,
            i_keep_slider: 0,
            slider_outline_width: 6,
            on_changed: SliderOnChanged::None,
            on_cvar_get: SliderOnCvarGet::None,
        }
    }
    /// `Setup(float minValue, float maxValue, float range)`.
    pub fn setup(&mut self, min_value: f32, max_value: f32, range: f32) {
        self.min_value = min_value;
        self.max_value = max_value;
        self.range = range;
    }
    pub fn min_value(&self) -> f32 {
        self.min_value
    }
    pub fn max_value(&self) -> f32 {
        self.max_value
    }
    pub fn range(&self) -> f32 {
        self.range
    }
    /// `SetCurrentValue(float)`: `> max -> max`, `< min -> min`, иначе как есть.
    pub fn set_current_value(&mut self, cur_value: f32) {
        self.cur_value = if cur_value > self.max_value {
            self.max_value
        } else if cur_value < self.min_value {
            self.min_value
        } else {
            cur_value
        };
    }
    /// `GetCurrentValue()`.
    pub fn get_current_value(&self) -> f32 {
        self.cur_value
    }
    /// `LinkCvar(name)` (Slider.h): `CVAR_VALUE` + `UpdateEditable`.
    /// Не годится для gamma (у него задан `onCvarGet`, `UpdateEditable`
    /// в C тогда не зовётся) — gamma линкется в `_Init` вручную.
    pub fn link_cvar(&mut self, name: &str, eng: &mut dyn EngFuncs) {
        self.editable.link_cvar_force(name, eng);
        self.update_editable(eng);
    }
    /// `UpdateEditable()`: `m_flCurValue = GetCvarFloat(m_szCvarName)`
    /// (сырое значение cvar, без клампа к Setup-диапазону).
    pub fn update_editable(&mut self, eng: &mut dyn EngFuncs) {
        if let Some(name) = self.editable.cvar_name().map(str::to_owned) {
            self.cur_value = eng.get_cvar_float(&name);
        }
    }
    pub fn write_cvar(&self, eng: &mut dyn EngFuncs) {
        self.editable.write_cvar(eng);
    }
    /// Синхронизация как в `KeyDown` слайдера: `SetCvarValue(m_flCurValue)`
    /// (перед `_Event(QM_CHANGED)`; сам диспетчер события — метод экрана).
    pub fn apply_current_value(&mut self, eng: &mut dyn EngFuncs) {
        let v = self.cur_value;
        self.editable.set_cvar_value(v, eng);
    }
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.base.set_name_and_status(name, status);
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.base.set_coord(x, y);
    }
}

// --- dedup: CMenuCheckBox минимум (CheckBox.h/.cpp) ---

/// dedup: действие `onChanged`-колбэка чекбокса экрана. Только у vbo:
/// `vbo.onChanged = CMenuCheckBox::BitMaskCb` с `pExtra = &bump.iFlags`
/// (цель битовой маски — `bump`, диспетчер экрана применяет её туда).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CheckBoxOnChanged {
    #[default]
    None,
    BitMaskCb,
}

/// dedup: `CMenuCheckBox : public CMenuEditable` — ctor как в C
/// (size 32x32, `bChecked = false`, `QMF_DROPSHADOW`, картинки cb_*),
/// `LinkCvar(name)` → `CVAR_VALUE`, `UpdateEditable()`:
/// `bChecked = !!GetCvarFloat(name)`, `WriteCvar` из Editable,
/// `BitMaskCb` дословно (`if (!bInvertMask == bChecked) target |= mask
/// else target &= ~mask`, приоритет `!` как в C).
#[derive(Debug, Clone, PartialEq)]
pub struct CMenuCheckBox {
    pub base: MenuBaseItem,
    pub editable: CMenuEditable,
    /// `bChecked` (public в C).
    pub b_checked: bool,
    pub b_invert_mask: bool,
    pub b_change_on_pressed: bool,
    pub empty_pic: String,
    pub focus_pic: String,
    pub press_pic: String,
    pub check_pic: String,
    pub grayed_pic: String,
    pub i_mask: u32,
    pub on_changed: CheckBoxOnChanged,
}

impl Default for CMenuCheckBox {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuCheckBox {
    pub fn new() -> Self {
        let mut base = MenuBaseItem::new();
        base.set_size(32, 32);
        base.add_flag(QMF_DROPSHADOW);
        Self {
            base,
            editable: CMenuEditable::new(),
            b_checked: false,
            b_invert_mask: false,
            b_change_on_pressed: false,
            empty_pic: "gfx/shell/cb_empty".to_owned(),
            focus_pic: "gfx/shell/cb_over".to_owned(),
            press_pic: "gfx/shell/cb_down".to_owned(),
            check_pic: "gfx/shell/cb_checked".to_owned(),
            grayed_pic: "gfx/shell/cb_disabled".to_owned(),
            i_mask: 0,
            on_changed: CheckBoxOnChanged::None,
        }
    }
    /// `LinkCvar(name)` (CheckBox.h): `CVAR_VALUE` + `UpdateEditable`.
    pub fn link_cvar(&mut self, name: &str, eng: &mut dyn EngFuncs) {
        self.editable.link_cvar_force(name, eng);
        self.update_editable(eng);
    }
    /// `UpdateEditable()`: `bChecked = !!GetCvarFloat(m_szCvarName)`
    /// (в Rust `!= 0.0` эквивалентно `!!` и для NaN).
    pub fn update_editable(&mut self, eng: &mut dyn EngFuncs) {
        if let Some(name) = self.editable.cvar_name().map(str::to_owned) {
            self.b_checked = eng.get_cvar_float(&name) != 0.0;
        }
    }
    pub fn write_cvar(&self, eng: &mut dyn EngFuncs) {
        self.editable.write_cvar(eng);
    }
    /// Переключение как в `KeyUp` при `!bChangeOnPressed` (без звука/
    /// фокуса — внешняя часть виджета): `bChecked = !bChecked`,
    /// `SetCvarValue(bChecked)`; событие `QM_CHANGED` после этого
    /// диспетчер экрана (для vbo — битовая маска на `bump`).
    pub fn toggle(&mut self, eng: &mut dyn EngFuncs) {
        self.b_checked = !self.b_checked;
        let v = if self.b_checked { 1.0 } else { 0.0 };
        self.editable.set_cvar_value(v, eng);
    }
    /// `CMenuCheckBox::BitMaskCb(self, pExtra)`: при
    /// `(!bInvertMask) == bChecked` — `*target |= iMask`, иначе
    /// `*target &= ~iMask`. В C `pExtra = &bump.iFlags`.
    pub fn apply_bit_mask_cb(&self, target: &mut u32) {
        if !self.b_invert_mask == self.b_checked {
            *target |= self.i_mask;
        } else {
            *target &= !self.i_mask;
        }
    }
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.base.set_name_and_status(name, status);
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.base.set_coord(x, y);
    }
    pub fn set_grayed(&mut self, grayed: bool) {
        self.base.set_grayed(grayed);
    }
    pub fn is_grayed(&self) -> bool {
        self.base.is_grayed()
    }
}

// --- dedup: CMenuBitmap / CMenuVidPreview (Bitmap.h + VideoOptions.cpp) ---

/// dedup: `CMenuVidPreview` — вложенный класс `CMenuBitmap` экрана
/// с переопределённым `Draw` (VideoOptions.cpp:44-47,103).
/// `picture` — `szPic` из `CMenuBitmap`; рендерный прямоугольник —
/// `m_scPos`/`m_scSize` базы (см. [`MenuBaseItem`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CMenuVidPreview {
    pub base: MenuBaseItem,
    pub picture: String,
}

impl CMenuVidPreview {
    pub fn new() -> Self {
        Self::default()
    }
    /// `SetPicture(const char *pic)` из Bitmap.h.
    pub fn set_picture(&mut self, filename: &str) {
        self.picture = filename.to_owned();
    }
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.base.set_rect(x, y, w, h);
    }
    /// `CMenuVidPreview::Draw()` (VideoOptions.cpp:103): красный
    /// `0xFFFF0000`; `viewsize` — cvar, обрезанный в int;
    /// `sb_lines`: `>= 120 -> 0`, `>= 110 -> 24`, иначе `48`;
    /// `size = min(viewsize, 100)`; viewport — пропорциональная доля
    /// `m_scSize`, высота клампится к `m_scSize.h - sb_lines`, затем
    /// к `m_scSize.h`; выравнивание `w &= ~7`, `h &= ~1`; центрирование
    /// `x`, `y` с вычетом `sb_lines`. Рисуется картинка `szPic` белым
    /// по viewport'у и рамка `UI_DrawRectangleExt(m_scPos, m_scSize,
    /// color, outlineWidth родителя)`.
    pub fn draw(&self, eng: &mut dyn EngFuncs, ui: &mut dyn UiDraw, outline_width: i32) {
        let color: u32 = 0xFFFF_0000; // 255, 0, 0, 255
        let viewsize = eng.get_cvar_float("viewsize") as i32;

        let sb_lines: i32 = if viewsize >= 120 {
            0 // no status bar at all
        } else if viewsize >= 110 {
            24 // no inventory
        } else {
            48
        };

        let size = viewsize.min(100);
        let mut vp_w = self.base.sc_size.w * size / 100;
        let mut vp_h = self.base.sc_size.h * size / 100;

        if vp_h > self.base.sc_size.h - sb_lines {
            vp_h = self.base.sc_size.h - sb_lines;
        }
        if vp_h > self.base.sc_size.h {
            vp_h = self.base.sc_size.h;
        }

        vp_w &= !7;
        vp_h &= !1;

        let vp_x = (self.base.sc_size.w - vp_w) / 2;
        let vp_y = (self.base.sc_size.h - sb_lines - vp_h) / 2;

        ui.draw_pic(
            self.base.sc_pos.x + vp_x,
            self.base.sc_pos.y + vp_y,
            vp_w,
            vp_h,
            UI_COLOR_WHITE,
            &self.picture,
        );
        ui.draw_rectangle_ext(self.base.sc_pos, self.base.sc_size, color, outline_width);
    }
}

/// dedup: `CMenuBitmap` минимум для полей `background`/`banner`
/// фреймворка — только `szPic` и `SetPicture(const char*)`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CMenuBitmap {
    pub base: MenuBaseItem,
    pub picture: String,
}

impl CMenuBitmap {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_picture(&mut self, filename: &str) {
        self.picture = filename.to_owned();
    }
}

// --- dedup: CMenuPicButton минимум (PicButton.h) ---

/// dedup: действие `onReleased`-колбэка кнопки экрана. В C это
/// `VoidCb(&CMenuVidOptions::SaveAndPopMenu)` у `done`; здесь —
/// значение поля, диспетчер экрана зовёт соответствующий метод.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PicButtonAction {
    #[default]
    None,
    SaveAndPopMenu,
}

/// dedup: `CMenuPicButton : public CMenuBaseItem` — только используемое
/// экраном: `SetNameAndStatus`, `SetPicture(EDefaultBtns)`, `SetCoord`,
/// поле `onReleased` (см. [`PicButtonAction`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CMenuPicButton {
    pub base: MenuBaseItem,
    pub picture_id: Option<EDefaultBtns>,
    pub picture_path: Option<String>,
    pub on_released: PicButtonAction,
}

impl CMenuPicButton {
    pub fn new() -> Self {
        Self::default()
    }
    /// `SetPicture(EDefaultBtns ID)`.
    pub fn set_picture_id(&mut self, id: EDefaultBtns) {
        self.picture_id = Some(id);
        self.picture_path = None;
    }
    /// `SetPicture(const char *filename)`.
    pub fn set_picture_path(&mut self, filename: &str) {
        self.picture_path = Some(filename.to_owned());
        self.picture_id = None;
    }
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.base.set_name_and_status(name, status);
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.base.set_coord(x, y);
    }
}

// --- dedup: CMenuFramework минимум (Framework.h + BaseWindow) ---

/// dedup: идентификатор элемента экрана в порядке `AddItem` из `_Init`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItemId {
    Background,
    Banner,
    Done,
    ScreenSize,
    GammaIntensity,
    GlareReduction,
    Bump,
    Vbo,
    FastSky,
    HiTextures,
    TestImage,
}

/// dedup: `CMenuFramework : public CMenuBaseWindow` — только поля
/// `background`/`banner`, имя окна, список `AddItem` и методы
/// `Show`/`Hide`/`SaveAndPopMenu` (BaseWindow.cpp:80: `ClientCmd(FALSE,
/// "trysaveconfig\n")` + `Hide()`). Стек окон/анимации — за пределами
/// этого файла, здесь `shown`/`popped` флаги состояния.
#[derive(Debug, Clone, PartialEq)]
pub struct CMenuFramework {
    pub name: String,
    pub background: CMenuBitmap,
    pub banner: CMenuBitmap,
    pub items: Vec<MenuItemId>,
    pub shown: bool,
    pub popped: bool,
}

impl CMenuFramework {
    /// `CMenuFramework(const char *name)`.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            background: CMenuBitmap::new(),
            banner: CMenuBitmap::new(),
            items: Vec::new(),
            shown: false,
            popped: false,
        }
    }
    /// `AddItem(item)`: порядок добавления = порядок отрисовки.
    pub fn add_item(&mut self, item: MenuItemId) {
        self.items.push(item);
    }
    /// `Show()` (Framework.cpp/BaseWindow.cpp): окно на стеке, видно.
    pub fn show(&mut self) {
        self.shown = true;
        self.popped = false;
    }
    /// `Hide()`: снятие со стека (звук/анимация окна — вне файла).
    pub fn hide(&mut self) {
        self.shown = false;
        self.popped = true;
    }
    /// `CMenuBaseWindow::SaveAndPopMenu()`: `trysaveconfig` + `Hide()`.
    pub fn save_and_pop_menu(&mut self, eng: &mut dyn EngFuncs) {
        eng.client_cmd(false, "trysaveconfig\n");
        self.hide();
    }
}

// --- Порт VideoOptions.cpp: CMenuVidOptions ---

/// `CMenuVidOptions : public CMenuFramework` (VideoOptions.cpp:30).
/// База — композиция [`CMenuFramework`] вместо наследования; поля
/// виджетов и `hTestImage` — как объявлены в C.
#[derive(Debug, Clone, PartialEq)]
pub struct CMenuVidOptions {
    /// База `CMenuFramework` (`background`, `banner`, `AddItem`, …).
    pub framework: CMenuFramework,
    pub outline_width: i32,
    pub test_image: CMenuVidPreview,
    pub done: CMenuPicButton,
    pub screen_size: CMenuSlider,
    pub gamma_intensity: CMenuSlider,
    pub glare_reduction: CMenuSlider,
    pub fast_sky: CMenuCheckBox,
    pub hi_textures: CMenuCheckBox,
    pub vbo: CMenuCheckBox,
    pub bump: CMenuCheckBox,
    pub h_test_image: HIMAGE,
}

impl Default for CMenuVidOptions {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuVidOptions {
    /// Ctor: `CMenuFramework("CMenuVidOptions")`, виджеты по умолчанию
    /// (static-инстанс C `uiVidOptions` — zero-init полей).
    pub fn new() -> Self {
        Self {
            framework: CMenuFramework::new("CMenuVidOptions"),
            outline_width: 0,
            test_image: CMenuVidPreview::new(),
            done: CMenuPicButton::new(),
            screen_size: CMenuSlider::new(),
            gamma_intensity: CMenuSlider::new(),
            glare_reduction: CMenuSlider::new(),
            fast_sky: CMenuCheckBox::new(),
            hi_textures: CMenuCheckBox::new(),
            vbo: CMenuCheckBox::new(),
            bump: CMenuCheckBox::new(),
            h_test_image: 0,
        }
    }

    /// `_Init()` (VideoOptions.cpp:142): загрузка `hTestImage`
    /// (`PIC_KEEP_RGBDATA`, ветка `#ifdef` — см. [`PIC_KEEP_RGBDATA`]),
    /// баннер, превью `testImage` (флаг присваивается, не OR:
    /// `iFlags = QMF_INACTIVE`; rect 390,225,480,450; картинка gamma),
    /// `done`/`screenSize`/`gammaIntensity`/`glareReduction`
    /// (вариант по `UI_IsXashFWGS()`)/`bump` (серый при `r_vbo == 0`)/
    /// `vbo` (BitMaskCb на `bump.iFlags`, inverted, маска QMF_GRAYED)/
    /// `fastSky`/`hiTextures` — имена, статусы, координаты, Setup и
    /// линковки в порядке C; затем `AddItem`: background, banner, done,
    /// screenSize, gammaIntensity, glareReduction, [FWGS: bump, vbo],
    /// fastSky, hiTextures, testImage.
    /// Колбэки C: `done.onReleased = SaveAndPopMenu`,
    /// `screenSize.onChanged = WriteCvarCb`,
    /// `gammaIntensity.onChanged = GammaUpdate`,
    /// `gammaIntensity.onCvarGet = GammaGet`,
    /// `vbo.onChanged = BitMaskCb` — см. [`Self::press_done`],
    /// [`Self::on_screen_size_changed`], [`Self::on_gamma_changed`],
    /// [`Self::toggle_vbo`]. Строки `L(..)` — ключи локализации,
    /// хранятся как есть.
    pub fn init(&mut self, eng: &mut dyn EngFuncs) {
        self.h_test_image = eng.pic_load(ART_GAMMA, PIC_KEEP_RGBDATA);

        self.framework.banner.set_picture(ART_BANNER);

        self.test_image.base.i_flags = QMF_INACTIVE;
        self.test_image.set_rect(390, 225, 480, 450);
        self.test_image.set_picture(ART_GAMMA);

        self.done
            .set_name_and_status("GameUI_OK", "Go back to the Video Menu");
        self.done.set_coord(72, 435);
        self.done.set_picture_id(PC_DONE);
        self.done.on_released = PicButtonAction::SaveAndPopMenu;

        self.screen_size
            .set_name_and_status("Screen size", "Set the screen size");
        self.screen_size.set_coord(72, 280);
        self.screen_size.setup(30.0, 120.0, 10.0);
        self.screen_size.link_cvar("viewsize", eng);
        self.screen_size.on_changed = SliderOnChanged::WriteCvar;

        self.gamma_intensity
            .set_name_and_status("GameUI_Gamma", "Set gamma value (0.5 - 2.3)");
        self.gamma_intensity.set_coord(72, 340);
        self.gamma_intensity.setup(0.0, 1.0, 0.025);
        self.gamma_intensity.on_changed = SliderOnChanged::GammaUpdate;
        self.gamma_intensity.on_cvar_get = SliderOnCvarGet::GammaGet;
        // LinkCvar("gamma"): имя ставит LinkCvar, затем UpdateCvar при
        // заданном onCvarGet зовёт GammaGet (haveUpdate = false,
        // UpdateEditable слайдера не вызывается).
        self.gamma_intensity.editable.set_cvar_name("gamma");
        self.gamma_get(eng);

        self.glare_reduction.set_coord(72, 400);
        if eng.is_xash_fwgs() {
            self.glare_reduction
                .set_name_and_status("Glare reduction", "Set glare reduction level");
            self.glare_reduction.setup(100.0, 300.0, 15.0);
            self.glare_reduction.link_cvar("r_flaresize", eng);
        } else {
            self.glare_reduction
                .set_name_and_status("GameUI_Brightness", "Set brightness level");
            self.glare_reduction.setup(0.0, 3.0, 0.1);
            self.glare_reduction.link_cvar("brightness", eng);
        }

        self.bump
            .set_name_and_status("Bump-mapping", "Enable bump mapping");
        self.bump.set_coord(72, 515);
        self.bump.link_cvar("r_bump", eng);
        if eng.get_cvar_float("r_vbo") == 0.0 {
            self.bump.set_grayed(true);
        }

        self.vbo.set_name_and_status(
            "Use VBO",
            "Use new world renderer. Faster, but rarely glitchy",
        );
        self.vbo.set_coord(72, 565);
        self.vbo.link_cvar("r_vbo", eng);
        self.vbo.on_changed = CheckBoxOnChanged::BitMaskCb;
        // onChanged.pExtra = &bump.iFlags — цель маски фиксирована
        // диспетчером экрана (см. apply_vbo_bit_mask).
        self.vbo.b_invert_mask = true;
        self.vbo.i_mask = QMF_GRAYED;

        self.fast_sky.set_name_and_status(
            "Draw simple sky",
            "enable/disable fast sky rendering (for old computers)",
        );
        self.fast_sky.set_coord(72, 615);
        self.fast_sky.link_cvar("r_fastsky", eng);

        self.hi_textures.set_name_and_status(
            "Allow materials",
            "let engine replace 8-bit textures with full color hi-res prototypes (if present)",
        );
        self.hi_textures.set_coord(72, 665);
        self.hi_textures.link_cvar("host_allow_materials", eng);

        self.framework.add_item(MenuItemId::Background);
        self.framework.add_item(MenuItemId::Banner);
        self.framework.add_item(MenuItemId::Done);
        self.framework.add_item(MenuItemId::ScreenSize);
        self.framework.add_item(MenuItemId::GammaIntensity);
        self.framework.add_item(MenuItemId::GlareReduction);
        if eng.is_xash_fwgs() {
            self.framework.add_item(MenuItemId::Bump);
            self.framework.add_item(MenuItemId::Vbo);
        }
        self.framework.add_item(MenuItemId::FastSky);
        self.framework.add_item(MenuItemId::HiTextures);
        self.framework.add_item(MenuItemId::TestImage);
    }

    /// `_VidInit()` (VideoOptions.cpp:226): `outlineWidth = 2`, затем
    /// `UI_ScaleCoords(NULL, NULL, &outlineWidth, NULL)` —
    /// `outlineWidth *= uiStatic.scaleX` (int *= float, усечение).
    pub fn vid_init(&mut self, eng: &mut dyn EngFuncs) {
        self.outline_width = 2;
        self.outline_width = (self.outline_width as f32 * eng.scale_x()) as i32;
    }

    /// `GammaUpdate()` (VideoOptions.cpp:68): текущее значение
    /// слайдера `[0, 1]` ремапится в `[1.8, 7.0]`, пишется в cvar
    /// `gamma` и применяется к тестовой картинке.
    pub fn gamma_update(&mut self, eng: &mut dyn EngFuncs) {
        let val = remap_val(
            self.gamma_intensity.get_current_value(),
            0.0,
            1.0,
            1.8,
            7.0,
        );
        eng.cvar_set_value("gamma", val);
        eng.process_image(self.h_test_image, val);
    }

    /// `GammaGet()` (VideoOptions.cpp:75): сырое значение cvar `gamma`
    /// ремапится обратно в `[0, 1]` в слайдер (с клампом Setup),
    /// картинка обрабатывается сырым значением,
    /// `SetOriginalValue(сырое значение)` — как в C, editableValue
    /// слайдера после этого хранит сырую gamma, а не `[0,1]`.
    pub fn gamma_get(&mut self, eng: &mut dyn EngFuncs) {
        let val = eng.get_cvar_float("gamma");

        self.gamma_intensity
            .set_current_value(remap_val(val, 1.8, 7.0, 0.0, 1.0));
        eng.process_image(self.h_test_image, val);

        self.gamma_intensity.editable.set_original_value(val, eng);
    }

    /// `SaveAndPopMenu()` (VideoOptions.cpp:85): `WriteCvar` в порядке
    /// C — screenSize, glareReduction, fastSky, hiTextures, vbo, bump
    /// (gamma уже записан в GammaUpdate), затем база
    /// `CMenuFramework::SaveAndPopMenu()`. Пишутся все поля, даже не
    /// добавленные в FWGS-варианте `_Init` (bump/vbo) — как в C.
    pub fn save_and_pop_menu(&mut self, eng: &mut dyn EngFuncs) {
        self.screen_size.write_cvar(eng);
        self.glare_reduction.write_cvar(eng);
        self.fast_sky.write_cvar(eng);
        self.hi_textures.write_cvar(eng);
        self.vbo.write_cvar(eng);
        self.bump.write_cvar(eng);
        // gamma is already written

        self.framework.save_and_pop_menu(eng);
    }

    // --- диспетчеры колбэков C (onReleased/onChanged) ---

    /// `done.onReleased = VoidCb(&CMenuVidOptions::SaveAndPopMenu)`.
    pub fn press_done(&mut self, eng: &mut dyn EngFuncs) {
        if self.done.on_released == PicButtonAction::SaveAndPopMenu {
            self.save_and_pop_menu(eng);
        }
    }

    /// Изменение слайдера screenSize как в `CMenuSlider::KeyDown` +
    /// `QM_CHANGED`: `SetCvarValue(cur)` + `WriteCvarCb` (`onChanged`
    /// в C ставится после `LinkCvar`).
    pub fn on_screen_size_changed(&mut self, eng: &mut dyn EngFuncs) {
        self.screen_size.apply_current_value(eng);
        if self.screen_size.on_changed == SliderOnChanged::WriteCvar {
            self.screen_size.write_cvar(eng);
        }
    }

    /// Изменение слайдера gamma как в `CMenuSlider::KeyDown` +
    /// `QM_CHANGED`: `SetCvarValue(cur)` + `GammaUpdate` (`onChanged`
    /// в C). Editable-значение при этом становится значением слайдера
    /// `[0, 1]` — как в C до следующего `GammaGet`.
    pub fn on_gamma_changed(&mut self, eng: &mut dyn EngFuncs) {
        self.gamma_intensity.apply_current_value(eng);
        if self.gamma_intensity.on_changed == SliderOnChanged::GammaUpdate {
            self.gamma_update(eng);
        }
    }

    /// Применение `vbo.onChanged = BitMaskCb` с `pExtra = &bump.iFlags`:
    /// `(!bInvertMask) == bChecked` → `bump.iFlags |= QMF_GRAYED`,
    /// иначе сброс маски (vbo.bInvertMask = true, iMask = QMF_GRAYED).
    pub fn apply_vbo_bit_mask(&mut self) {
        let b_invert_mask = self.vbo.b_invert_mask;
        let b_checked = self.vbo.b_checked;
        let i_mask = self.vbo.i_mask;
        if !b_invert_mask == b_checked {
            self.bump.base.i_flags |= i_mask;
        } else {
            self.bump.base.i_flags &= !i_mask;
        }
    }

    /// Переключение чекбокса vbo как в `CMenuCheckBox::KeyUp` (без
    /// звука/фокуса): `toggle` + `QM_CHANGED` → `BitMaskCb` на `bump`.
    pub fn toggle_vbo(&mut self, eng: &mut dyn EngFuncs) {
        self.vbo.toggle(eng);
        if self.vbo.on_changed == CheckBoxOnChanged::BitMaskCb {
            self.apply_vbo_bit_mask();
        }
    }

    /// `Show()` базы `CMenuFramework`.
    pub fn show(&mut self) {
        self.framework.show();
    }

    /// `CMenuVidPreview::Draw` с `outlineWidth` этого экрана
    /// (`((CMenuVidOptions*)Parent())->outlineWidth` в C).
    pub fn draw_test_image(&self, eng: &mut dyn EngFuncs, ui: &mut dyn UiDraw) {
        self.test_image.draw(eng, ui, self.outline_width);
    }
}

/// `UI_VidOptions_Precache()` (VideoOptions.cpp:237):
/// `EngFuncs::PIC_Load(ART_BANNER)`.
pub fn ui_vid_options_precache(eng: &mut dyn EngFuncs) {
    eng.pic_load(ART_BANNER, 0);
}

/// `UI_VidOptions_Menu()` (VideoOptions.cpp:247): `uiVidOptions.Show()`.
pub fn ui_vid_options_menu(screen: &mut CMenuVidOptions) {
    screen.show();
}

/// dedup-зеркало статика C `static CMenuVidOptions uiVidOptions;`
/// (VideoOptions.cpp:60) для `ADD_MENU(menu_vidoptions, ..)`.
pub fn global_vid_options() -> &'static std::sync::Mutex<CMenuVidOptions> {
    static GLOBAL: std::sync::OnceLock<std::sync::Mutex<CMenuVidOptions>> =
        std::sync::OnceLock::new();
    GLOBAL.get_or_init(|| std::sync::Mutex::new(CMenuVidOptions::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Тестовый движок: cvar-карта + запись установок/команд/картинок.
    #[derive(Default)]
    struct TestEng {
        floats: HashMap<String, f32>,
        sets: Vec<(String, f32)>,
        cmds: Vec<(bool, String)>,
        pics: Vec<(String, u32)>,
        processed: Vec<(HIMAGE, f32)>,
        fwgs: bool,
        scale_x_value: f32,
    }

    impl TestEng {
        fn with_cvars(pairs: &[(&str, f32)]) -> Self {
            let mut e = Self::default();
            for (k, v) in pairs {
                e.floats.insert(k.to_string(), *v);
            }
            e
        }
        fn sets_named<'a>(&'a self, name: &'a str) -> Vec<f32> {
            self.sets
                .iter()
                .filter(|(n, _)| n == name)
                .map(|(_, v)| *v)
                .collect()
        }
    }

    impl EngFuncs for TestEng {
        fn get_cvar_float(&mut self, name: &str) -> f32 {
            *self.floats.get(name).unwrap_or(&0.0)
        }
        fn cvar_set_value(&mut self, name: &str, value: f32) {
            self.sets.push((name.to_owned(), value));
            self.floats.insert(name.to_owned(), value);
        }
        fn pic_load(&mut self, path: &str, flags: u32) -> HIMAGE {
            self.pics.push((path.to_owned(), flags));
            self.pics.len() as i32
        }
        fn process_image(&mut self, texnum: HIMAGE, gamma: f32) {
            self.processed.push((texnum, gamma));
        }
        fn client_cmd(&mut self, immediate: bool, cmd: &str) {
            self.cmds.push((immediate, cmd.to_owned()));
        }
        fn is_xash_fwgs(&self) -> bool {
            self.fwgs
        }
        fn scale_x(&self) -> f32 {
            self.scale_x_value
        }
    }

    fn approx(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-6, "{a} != {b}");
    }

    fn screen_with(eng: &mut TestEng) -> CMenuVidOptions {
        let mut s = CMenuVidOptions::new();
        s.init(eng);
        s
    }

    #[test]
    fn remap_val_endpoints_and_midpoint() {
        approx(remap_val(0.0, 0.0, 1.0, 1.8, 7.0), 1.8);
        approx(remap_val(1.0, 0.0, 1.0, 1.8, 7.0), 7.0);
        approx(remap_val(0.5, 0.0, 1.0, 1.8, 7.0), 4.4);
        approx(remap_val(4.4, 1.8, 7.0, 0.0, 1.0), 0.5);
    }

    #[test]
    fn init_fwgs_layout_callbacks_and_items() {
        let mut eng = TestEng::with_cvars(&[
            ("viewsize", 100.0),
            ("gamma", 4.4),
            ("r_flaresize", 200.0),
            ("r_bump", 1.0),
            ("r_vbo", 0.0),
            ("r_fastsky", 0.0),
            ("host_allow_materials", 1.0),
        ]);
        eng.fwgs = true;
        let s = screen_with(&mut eng);

        assert_eq!(s.framework.name, "CMenuVidOptions");
        assert_eq!(s.framework.banner.picture, ART_BANNER);
        // hTestImage: первая (и единственная в _Init) загрузка gamma с флагом.
        assert_eq!(eng.pics, vec![(ART_GAMMA.to_owned(), PIC_KEEP_RGBDATA)]);
        assert_eq!(s.h_test_image, 1);

        // testImage: iFlags присвоен (не OR), rect и картинка дословно.
        assert_eq!(s.test_image.base.i_flags, QMF_INACTIVE);
        assert_eq!(s.test_image.base.pos, Point::new(390, 225));
        assert_eq!(s.test_image.base.size, Size::new(480, 450));
        assert_eq!(s.test_image.picture, ART_GAMMA);

        assert_eq!(s.done.base.name, "GameUI_OK");
        assert_eq!(s.done.base.status_text, "Go back to the Video Menu");
        assert_eq!(s.done.base.pos, Point::new(72, 435));
        assert_eq!(s.done.picture_id, Some(PC_DONE));
        assert_eq!(EDefaultBtns::Done as i32, 19);
        assert_eq!(s.done.on_released, PicButtonAction::SaveAndPopMenu);

        assert_eq!(s.screen_size.base.name, "Screen size");
        assert_eq!(s.screen_size.base.status_text, "Set the screen size");
        assert_eq!(s.screen_size.base.pos, Point::new(72, 280));
        approx(s.screen_size.min_value(), 30.0);
        approx(s.screen_size.max_value(), 120.0);
        approx(s.screen_size.range(), 10.0);
        assert_eq!(s.screen_size.editable.cvar_name(), Some("viewsize"));
        approx(s.screen_size.get_current_value(), 100.0);
        assert_eq!(s.screen_size.on_changed, SliderOnChanged::WriteCvar);

        assert_eq!(s.gamma_intensity.base.name, "GameUI_Gamma");
        assert_eq!(
            s.gamma_intensity.base.status_text,
            "Set gamma value (0.5 - 2.3)"
        );
        assert_eq!(s.gamma_intensity.base.pos, Point::new(72, 340));
        approx(s.gamma_intensity.min_value(), 0.0);
        approx(s.gamma_intensity.max_value(), 1.0);
        approx(s.gamma_intensity.range(), 0.025);
        assert_eq!(s.gamma_intensity.on_changed, SliderOnChanged::GammaUpdate);
        assert_eq!(s.gamma_intensity.on_cvar_get, SliderOnCvarGet::GammaGet);
        assert_eq!(s.gamma_intensity.editable.cvar_name(), Some("gamma"));

        // FWGS-вариант glare.
        assert_eq!(s.glare_reduction.base.name, "Glare reduction");
        assert_eq!(s.glare_reduction.base.status_text, "Set glare reduction level");
        assert_eq!(s.glare_reduction.base.pos, Point::new(72, 400));
        approx(s.glare_reduction.min_value(), 100.0);
        approx(s.glare_reduction.max_value(), 300.0);
        approx(s.glare_reduction.range(), 15.0);
        assert_eq!(s.glare_reduction.editable.cvar_name(), Some("r_flaresize"));
        approx(s.glare_reduction.get_current_value(), 200.0);
        assert_eq!(s.glare_reduction.on_changed, SliderOnChanged::None);

        assert_eq!(s.bump.base.name, "Bump-mapping");
        assert_eq!(s.bump.base.status_text, "Enable bump mapping");
        assert_eq!(s.bump.base.pos, Point::new(72, 515));
        assert_eq!(s.bump.editable.cvar_name(), Some("r_bump"));
        assert!(s.bump.b_checked);
        assert!(s.bump.is_grayed()); // r_vbo == 0

        assert_eq!(s.vbo.base.name, "Use VBO");
        assert_eq!(
            s.vbo.base.status_text,
            "Use new world renderer. Faster, but rarely glitchy"
        );
        assert_eq!(s.vbo.base.pos, Point::new(72, 565));
        assert_eq!(s.vbo.editable.cvar_name(), Some("r_vbo"));
        assert!(!s.vbo.b_checked);
        assert_eq!(s.vbo.on_changed, CheckBoxOnChanged::BitMaskCb);
        assert!(s.vbo.b_invert_mask);
        assert_eq!(s.vbo.i_mask, QMF_GRAYED);

        assert_eq!(s.fast_sky.base.name, "Draw simple sky");
        assert_eq!(
            s.fast_sky.base.status_text,
            "enable/disable fast sky rendering (for old computers)"
        );
        assert_eq!(s.fast_sky.base.pos, Point::new(72, 615));
        assert_eq!(s.fast_sky.editable.cvar_name(), Some("r_fastsky"));
        assert!(!s.fast_sky.b_checked);

        assert_eq!(s.hi_textures.base.name, "Allow materials");
        assert_eq!(
            s.hi_textures.base.status_text,
            "let engine replace 8-bit textures with full color hi-res prototypes (if present)"
        );
        assert_eq!(s.hi_textures.base.pos, Point::new(72, 665));
        assert_eq!(s.hi_textures.editable.cvar_name(), Some("host_allow_materials"));
        assert!(s.hi_textures.b_checked);

        assert_eq!(
            s.framework.items,
            vec![
                MenuItemId::Background,
                MenuItemId::Banner,
                MenuItemId::Done,
                MenuItemId::ScreenSize,
                MenuItemId::GammaIntensity,
                MenuItemId::GlareReduction,
                MenuItemId::Bump,
                MenuItemId::Vbo,
                MenuItemId::FastSky,
                MenuItemId::HiTextures,
                MenuItemId::TestImage,
            ]
        );
    }

    #[test]
    fn init_non_fwgs_brightness_variant_and_no_bump_vbo_items() {
        let mut eng = TestEng::with_cvars(&[
            ("brightness", 1.5),
            ("r_bump", 0.0),
            ("r_vbo", 1.0),
        ]);
        eng.fwgs = false;
        let s = screen_with(&mut eng);

        assert_eq!(s.glare_reduction.base.name, "GameUI_Brightness");
        assert_eq!(s.glare_reduction.base.status_text, "Set brightness level");
        assert_eq!(s.glare_reduction.base.pos, Point::new(72, 400));
        approx(s.glare_reduction.min_value(), 0.0);
        approx(s.glare_reduction.max_value(), 3.0);
        approx(s.glare_reduction.range(), 0.1);
        assert_eq!(s.glare_reduction.editable.cvar_name(), Some("brightness"));
        approx(s.glare_reduction.get_current_value(), 1.5);

        // bump/vbo сконфигурированы и в non-FWGS (как поля C), но не добавлены.
        assert_eq!(s.bump.editable.cvar_name(), Some("r_bump"));
        assert!(!s.bump.is_grayed()); // r_vbo != 0
        assert!(s.vbo.b_checked);
        assert_eq!(
            s.framework.items,
            vec![
                MenuItemId::Background,
                MenuItemId::Banner,
                MenuItemId::Done,
                MenuItemId::ScreenSize,
                MenuItemId::GammaIntensity,
                MenuItemId::GlareReduction,
                MenuItemId::FastSky,
                MenuItemId::HiTextures,
                MenuItemId::TestImage,
            ]
        );
    }

    #[test]
    fn gamma_get_on_init_remaps_clamps_and_processes_raw() {
        // gamma=4.4: слайдер 0.5, картинка обработана сырым значением,
        // editable хранит сырое значение (SetOriginalValue(val) в C).
        let mut eng = TestEng::with_cvars(&[("gamma", 4.4)]);
        let s = screen_with(&mut eng);
        approx(s.gamma_intensity.get_current_value(), 0.5);
        approx(s.gamma_intensity.editable.cvar_value(), 4.4);
        approx(s.gamma_intensity.editable.original_value(), 4.4);
        assert_eq!(eng.processed.len(), 1);
        assert_eq!(eng.processed[0].0, s.h_test_image);
        approx(eng.processed[0].1, 4.4);
        assert!(eng.sets.is_empty()); // GammaGet в движок ничего не пишет

        // gamma вне [1.8, 7.0]: SetCurrentValue клампит к Setup [0, 1].
        let mut eng = TestEng::with_cvars(&[("gamma", 100.0)]);
        let mut s = screen_with(&mut eng);
        approx(s.gamma_intensity.get_current_value(), 1.0);
        eng.floats.insert("gamma".to_owned(), -5.0);
        s.gamma_get(&mut eng);
        approx(s.gamma_intensity.get_current_value(), 0.0);
        approx(s.gamma_intensity.editable.cvar_value(), -5.0);
        approx(eng.processed.last().unwrap().1, -5.0);
    }

    #[test]
    fn gamma_update_and_changed_dispatch_remap_to_cvar() {
        let mut eng = TestEng::with_cvars(&[("gamma", 1.8)]);
        let mut s = screen_with(&mut eng);
        eng.sets.clear();
        eng.processed.clear();

        // Прямой GammaUpdate: слайдер 0.25 -> gamma 1.8 + 5.2*0.25 = 3.1.
        s.gamma_intensity.set_current_value(0.25);
        s.gamma_update(&mut eng);
        assert_eq!(eng.sets.len(), 1);
        assert_eq!(eng.sets[0].0, "gamma");
        approx(eng.sets[0].1, 3.1);
        assert_eq!(eng.processed.len(), 1);
        assert_eq!(eng.processed[0].0, s.h_test_image);
        approx(eng.processed[0].1, 3.1);

        // Диспетчер onChanged: SetCvarValue(cur) + GammaUpdate.
        eng.sets.clear();
        s.gamma_intensity.set_current_value(1.0);
        s.on_gamma_changed(&mut eng);
        approx(s.gamma_intensity.editable.cvar_value(), 1.0); // единицы слайдера, как в C
        assert_eq!(eng.sets_named("gamma").len(), 1);
        approx(eng.sets_named("gamma")[0], 7.0);
    }

    #[test]
    fn screen_size_changed_writes_cvar_immediately() {
        let mut eng = TestEng::with_cvars(&[("viewsize", 100.0)]);
        let mut s = screen_with(&mut eng);
        eng.sets.clear();

        s.screen_size.set_current_value(55.0);
        s.on_screen_size_changed(&mut eng);
        assert_eq!(eng.sets, vec![("viewsize".to_owned(), 55.0)]);
    }

    #[test]
    fn vbo_toggle_bitmask_grays_and_ungrays_bump() {
        // r_vbo=0: bump серый уже в _Init; vbo выключен.
        let mut eng = TestEng::with_cvars(&[("r_vbo", 0.0), ("r_bump", 1.0)]);
        let mut s = screen_with(&mut eng);
        assert!(s.bump.is_grayed());
        assert!(!s.vbo.b_checked);

        // Включил VBO: (!true)==true ложно -> маска сброшена.
        s.toggle_vbo(&mut eng);
        assert!(s.vbo.b_checked);
        assert!(!s.bump.is_grayed());
        approx(s.vbo.editable.cvar_value(), 1.0);

        // Выключил: (!true)==false истинно -> маска установлена.
        s.toggle_vbo(&mut eng);
        assert!(!s.vbo.b_checked);
        assert!(s.bump.is_grayed());
        approx(s.vbo.editable.cvar_value(), 0.0);

        // Переключения сами в движок не пишут (только SaveAndPopMenu).
        assert!(eng.sets_named("r_vbo").is_empty());

        // BitMaskCb напрямую: та же матрица на голом флаге.
        let mut flags = 0u32;
        let c = CMenuCheckBox {
            b_invert_mask: true,
            i_mask: QMF_GRAYED,
            b_checked: false,
            ..CMenuCheckBox::new()
        };
        c.apply_bit_mask_cb(&mut flags);
        assert_eq!(flags, QMF_GRAYED);
        let c2 = CMenuCheckBox {
            b_checked: true,
            ..c.clone()
        };
        c2.apply_bit_mask_cb(&mut flags);
        assert_eq!(flags, 0);
    }

    #[test]
    fn save_and_pop_menu_write_order_without_gamma() {
        let mut eng = TestEng::with_cvars(&[
            ("viewsize", 100.0),
            ("r_flaresize", 200.0),
            ("r_fastsky", 0.0),
            ("host_allow_materials", 0.0),
            ("r_vbo", 1.0),
            ("r_bump", 0.0),
            ("gamma", 2.0),
        ]);
        eng.fwgs = true;
        let mut s = screen_with(&mut eng);
        eng.sets.clear();
        eng.cmds.clear();

        // Значения — как после KeyDown/SetCvarValue виджетов:
        // editable-синхронизация без записи в движок.
        s.screen_size.set_current_value(90.0);
        s.screen_size.apply_current_value(&mut eng);
        s.glare_reduction.set_current_value(250.0);
        s.glare_reduction.apply_current_value(&mut eng);
        s.fast_sky.toggle(&mut eng); // 0 -> checked
        s.vbo.toggle(&mut eng); // 1 -> unchecked (+ маска на bump)
        s.bump.toggle(&mut eng); // 0 -> checked
        assert!(eng.sets.is_empty());

        s.press_done(&mut eng);
        assert_eq!(
            eng.sets,
            vec![
                ("viewsize".to_owned(), 90.0),
                ("r_flaresize".to_owned(), 250.0),
                ("r_fastsky".to_owned(), 1.0),
                ("host_allow_materials".to_owned(), 0.0),
                ("r_vbo".to_owned(), 0.0),
                ("r_bump".to_owned(), 1.0),
            ]
        );
        assert!(eng.sets_named("gamma").is_empty()); // уже записан GammaUpdate
        assert_eq!(eng.cmds, vec![(false, "trysaveconfig\n".to_owned())]);
        assert!(!s.framework.shown && s.framework.popped);
    }

    #[test]
    fn vid_init_scales_outline_width() {
        let mut eng = TestEng::default();
        eng.scale_x_value = 1.0;
        let mut s = CMenuVidOptions::new();
        s.vid_init(&mut eng);
        assert_eq!(s.outline_width, 2);

        eng.scale_x_value = 2.5;
        s.vid_init(&mut eng);
        assert_eq!(s.outline_width, 5); // (2 * 2.5) as i32 — усечение int *= float
    }

    #[test]
    fn preview_draw_viewport_math() {
        // Рендерный прямоугольник превью задаётся явно (m_scPos/m_scSize в C).
        let make = |viewsize: f32| -> (TestEng, CMenuVidOptions) {
            let mut eng = TestEng::with_cvars(&[("viewsize", viewsize)]);
            eng.scale_x_value = 1.0;
            let mut s = screen_with(&mut eng);
            s.vid_init(&mut eng); // outline_width = 2
            s.test_image.base.sc_pos = Point::new(10, 20);
            s.test_image.base.sc_size = Size::new(480, 450);
            (eng, s)
        };

        // viewsize=120: sb=0, size=100, viewport = весь rect.
        let (mut eng, s) = make(120.0);
        let mut ui = RecordingUi::new();
        s.draw_test_image(&mut eng, &mut ui);
        assert_eq!(
            ui.pics,
            vec![(10, 20, 480, 450, UI_COLOR_WHITE, ART_GAMMA.to_owned())]
        );
        assert_eq!(
            ui.rects,
            vec![(Point::new(10, 20), Size::new(480, 450), 0xFFFF_0000, 2)]
        );

        // viewsize=110: sb=24, высота клампится к 450-24=426 (уже чётная).
        let (mut eng, s) = make(110.0);
        let mut ui = RecordingUi::new();
        s.draw_test_image(&mut eng, &mut ui);
        assert_eq!(ui.pics[0], (10, 20, 480, 426, UI_COLOR_WHITE, ART_GAMMA.to_owned()));

        // viewsize=100: sb=48, высота 450-48=402, y=(450-48-402)/2=0.
        let (mut eng, s) = make(100.0);
        let mut ui = RecordingUi::new();
        s.draw_test_image(&mut eng, &mut ui);
        assert_eq!(ui.pics[0], (10, 20, 480, 402, UI_COLOR_WHITE, ART_GAMMA.to_owned()));

        // viewsize=90: size=90, w=432 (кратно 8), h=405->кламп 402.
        let (mut eng, s) = make(90.0);
        let mut ui = RecordingUi::new();
        s.draw_test_image(&mut eng, &mut ui);
        assert_eq!(
            ui.pics[0],
            (10 + 24, 20, 432, 402, UI_COLOR_WHITE, ART_GAMMA.to_owned())
        );

        // viewsize=119.9: float->int усечение 119 -> sb=24, size=100.
        let (mut eng, s) = make(119.9);
        let mut ui = RecordingUi::new();
        s.draw_test_image(&mut eng, &mut ui);
        assert_eq!(ui.pics[0].3, 426);
    }

    #[test]
    fn precache_loads_banner_and_menu_shows() {
        let mut eng = TestEng::default();
        ui_vid_options_precache(&mut eng);
        assert_eq!(eng.pics, vec![(ART_BANNER.to_owned(), 0)]);

        let mut s = CMenuVidOptions::new();
        ui_vid_options_menu(&mut s);
        assert!(s.framework.shown);
        assert!(!s.framework.popped);
    }
}
