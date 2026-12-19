//! Порт `xash3d/mainui/menus/GameOptions.cpp` (319 строк) — меню игровых
//! (Game) опций `CMenuGameOptions : CMenuFramework` (Customize/Game Options):
//! спин `fps_max`, чекбоксы скачки/предикт/local-weapons/split/compress,
//! сетевые спины (`cl_maxpacket`/`cl_maxpayload`/`cl_cmdrate`/
//! `cl_updaterate`/`rate`) с пресетами Normal/DSL/Slowest, developer-гейты
//! видимости, Save/Restore/Cancel и Escape = Restore.
//!
//! Логика меню перенесена REAL 1:1 (все строки, координаты, диапазоны,
//! cvar-имена, порядок AddItem/AddButton, ветки `NEW_ENGINE_INTERFACE`,
//! обработчики `onChanged` спинов и пресетов). Наследование C++
//! (`CMenuBaseItem` → `CMenuEditable` → `CMenuSpinControl`/`CMenuCheckBox`,
//! `CMenuFramework` → `CMenuBaseWindow`) заменено композицией
//! (`base: MenuBaseItem`, `editable: MenuEditable`, `framework:
//! CMenuFramework`); движок — трейт [`GameOptionsEngine`] (dedup).
//! Статическая `uiGameOptions` в C заменена экземпляром у вызывающего
//! (интегратор владеет синглтоном) — пресеты в C обращаются именно к
//! глобальной `uiGameOptions`, здесь — к `self` (тот же экземпляр).
//!
//! Сохранённые quirks оригинала:
//! - `DiscardChanges` спина/чекбокса (`ResetCvar` → `SetCvarValue`)
//!   возвращает движковый cvar к original, но НЕ трогает `cur_value`/
//!   `display` спина и `b_checked` чекбокса: визуально значение сбросится
//!   только при следующем `Reload`/`UpdateCvar` (`UpdateEditable`).
//! - Пресет-чекбоксы: обработчик `onChanged` БЕЗУСЛОВНО применяет пресет
//!   и ставит себе `bChecked=true` (в т.ч. если пользователь только что
//!   переключил чекбокс ВЫКЛ — `SetNetworkMode` сбрасывает все три, потом
//!   обработчик поднимает только свой).
//! - `maxpacket` при reaching границ 150/1550 «убегает» в 40000 + "auto";
//!   `maxpayload` на 250/40050 → 0 + "auto", а (0,250) → 300.
//! - `developer` читается ДВАЖДЫ (каждый `#ifdef`-блок свой `GetCvarFloat`):
//!   пороги NEW_ENGINE_INTERFACE 1/2, иначе 3/4. При срабатывании второго
//!   блока `rate` дополнительно переезжает в (650,370) — даже если скрыт.
//! - `GetConfig()` объявлен в классе, но в .cpp тела НЕТ (мёртвое
//!   объявление) — не портируется. Чекбокс `hand` (`cl_righthand`) целиком
//!   закомментирован в оригинале — не портируется.
//! - Строки с опечатками C сохранены буква ("Singon size…", "Singon cnain…").

#![allow(non_camel_case_types, dead_code)]

// ===================== dedup: константы движка/меню =====================
// integrator: dedup — локальные минимальные копии констант из
// Primitive.h / FontRenderer.h / BaseMenu.cpp / BtnsBMPTable.h /
// engine/keydefs.h / Utils.h; при слиянии заменить каноническими.

/// C: `#define ART_BANNER "gfx/shell/head_advoptions"` (GameOptions.cpp:29).
pub const ART_BANNER: &str = "gfx/shell/head_advoptions";
/// dedup: имя регистрации `ADD_MENU(menu_gameoptions, …)` (cpp:319).
pub const MENU_GAMEOPTIONS: &str = "menu_gameoptions";

/// dedup: `QMF_INACTIVE = BIT(2)`, `QMF_DROPSHADOW = BIT(4)`,
/// `QMF_HIDDEN = BIT(31)` (`Primitive.h`).
pub const QMF_INACTIVE: u32 = 1 << 2;
pub const QMF_DROPSHADOW: u32 = 1 << 4;
pub const QMF_HIDDEN: u32 = 1 << 31;

/// dedup: `uiColorHelp = 0xFF7F7F7F` (`BaseMenu.cpp:68`).
pub const UI_COLOR_HELP: u32 = 0xFF7F_7F7F;

/// dedup: `K_ESCAPE = 27`, `K_B_BUTTON = K_AUX2 = 208` (`engine/keydefs.h`).
pub const K_ESCAPE: i32 = 27;
pub const K_B_BUTTON: i32 = 208;

/// dedup: `UI::Key::IsEscape` (`Utils.h:206`): Escape и, при включённых
/// FWGS-расширениях (дефолт), gamepad B_BUTTON.
pub fn is_escape(key: i32) -> bool {
    matches!(key, K_ESCAPE | K_B_BUTTON)
}

/// dedup: `PC_CANCEL = 14`, `PC_DONE = 19` (`BtnsBMPTable.h`, `EDefaultBtns`).
pub const PC_CANCEL: i32 = 14;
pub const PC_DONE: i32 = 19;

/// dedup: `MAX_FRAMEWORK_PICBUTTONS = 16` (`Framework.h:22`): `AddButton`
/// сверх лимита в C делает `Host_Error`; здесь — `None` без добавления.
pub const MAX_FRAMEWORK_PICBUTTONS: usize = 16;

// --- dedup wave2E: Point/Size из Coord.h/Primitive.h — канон `xtypes` ---

/// DEDUP wave2E: C `struct Point { int x, y; }` / `Size { w, h }` — канон
/// `xtypes`. Локальные `impl new` и отдельные `impl ZERO` (ниже, у
/// `MenuBaseItem`) удалены: канонический `new`/`ZERO` тождественны по
/// сигнатуре и значению. Доступы к полям без изменений.
pub use xtypes::{Point, Size};

// --- dedup: EFontSizes из FontRenderer.h + SetCharSize (BaseItem.cpp) ---

/// dedup: `enum EFontSizes` (FontRenderer.h:32-46). Значения — ветка без
/// `CLIENT_DLL` (DEFAULTFONT=0); под CLIENT_DLL C сдвигает на +1 (NEEDS).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum EFontSizes {
    QM_DEFAULTFONT = 0,
    QM_SMALLFONT = 1,
    QM_BIGFONT = 2,
    QM_BOLDFONT = 3,
}
/// dedup: высоты шрифтов: MED/BOLD=26, SMALL=20, BIG=40 (без CS16CLIENT).
const UI_MED_CHAR_HEIGHT: i32 = 26;
const UI_SMALL_CHAR_HEIGHT: i32 = 20;
const UI_BIG_CHAR_HEIGHT: i32 = 40;

// ===================== движковый трейт (dedup EngFuncs/Framework) =====================

/// dedup: движковые/фреймворковые зависимости меню (`EngFuncs::*`,
/// `CMenuFramework::KeyDown`/`Show`/`Hide`/`SaveAndPopMenu` из
/// Framework.cpp/BaseWindow.cpp). Реализаций в крейте нет, кроме тестовой.
pub trait GameOptionsEngine {
    /// C: `EngFuncs::GetCvarFloat(name)`.
    fn get_cvar_float(&mut self, name: &str) -> f32;
    /// C: `EngFuncs::GetCvarString(name)` (нужен только string-пути Editable).
    fn get_cvar_string(&mut self, name: &str) -> String {
        let _ = name;
        String::new()
    }
    /// C: `EngFuncs::CvarSetValue(name, value)` (`Editable::WriteCvar`).
    fn cvar_set_value(&mut self, name: &str, value: f32);
    /// C: `EngFuncs::CvarSetString(name, string)`.
    fn cvar_set_string(&mut self, name: &str, value: &str);
    /// C: `EngFuncs::PIC_Load(path)` (`UI_GameOptions_Precache`).
    fn pic_load(&mut self, path: &str);
    /// C: `CMenuBaseWindow::SaveAndPopMenu()` (`trysaveconfig` + pop).
    fn save_and_pop_menu(&mut self);
    /// C: `CMenuFramework::Hide()` (уход со стека окон).
    fn hide(&mut self);
    /// C: `CMenuFramework::Show()` (там же `RootChanged(true)`).
    fn show(&mut self);
    /// C: `CMenuFramework::KeyDown(key)` теста (`CMenuBaseWindow::KeyDown`).
    fn framework_key_down(&mut self, key: i32) -> bool;
}

// ===================== dedup: CMenuBaseItem (минимум нужного) =====================

/// dedup: сокращённый `CMenuBaseItem` (`BaseItem.h`): только поля/методы,
/// используемые GameOptions.cpp (`szName`/`szStatusText`, `pos`/`size`,
/// `iFlags`, `colorBase`, `charSize`/`font`, `SetCoord/SetRect/SetCharSize`,
/// `Hide/Show/IsVisible`). `colorBase` — упакованный `u32` вместо `CColor`.
#[derive(Clone, Debug)]
pub struct MenuBaseItem {
    pub name: String,
    pub status_text: String,
    pub pos: Point,
    pub size: Size,
    pub i_flags: u32,
    pub color_base: u32,
    /// C: `font` (handle = размер шрифта + 1, `BaseItem.cpp:102`).
    pub font: i32,
    pub char_size: i32,
}
impl Default for MenuBaseItem {
    fn default() -> Self {
        let mut s = Self {
            name: String::new(),
            status_text: String::new(),
            pos: Point::ZERO,
            size: Size::ZERO,
            i_flags: 0,
            color_base: 0,
            font: 0,
            char_size: 0,
        };
        s.set_char_size(EFontSizes::QM_DEFAULTFONT);
        s
    }
}
impl MenuBaseItem {
    pub fn new() -> Self {
        Self::default()
    }
    /// C: `SetNameAndStatus(name, status, tag=NULL)` (`BaseItem.h:152`).
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.name = name.to_string();
        self.status_text = status.to_string();
    }
    /// C: `SetCoord(x, y)` — только позиция, размер не трогается.
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.pos = Point::new(x, y);
    }
    /// C: `SetSize(w, h)`.
    pub fn set_size(&mut self, w: i32, h: i32) {
        self.size = Size::new(w, h);
    }
    /// C: `SetRect(x, y, w, h)` = `SetCoord` + `SetSize`.
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.set_coord(x, y);
        self.set_size(w, h);
    }
    /// C: `SetCharSize(fontSize)` (`BaseItem.cpp:100`).
    pub fn set_char_size(&mut self, fs: EFontSizes) {
        self.font = fs as i32 + 1;
        self.char_size = match fs {
            EFontSizes::QM_DEFAULTFONT | EFontSizes::QM_BOLDFONT => UI_MED_CHAR_HEIGHT,
            EFontSizes::QM_SMALLFONT => UI_SMALL_CHAR_HEIGHT,
            EFontSizes::QM_BIGFONT => UI_BIG_CHAR_HEIGHT,
        };
    }
    /// C: `Hide()` — `iFlags |= QMF_HIDDEN`.
    pub fn hide(&mut self) {
        self.i_flags |= QMF_HIDDEN;
    }
    /// C: `Show()` — `iFlags &= ~QMF_HIDDEN`.
    pub fn show(&mut self) {
        self.i_flags &= !QMF_HIDDEN;
    }
    /// C: `IsVisible()` — `!(iFlags & QMF_HIDDEN)`.
    pub fn is_visible(&self) -> bool {
        self.i_flags & QMF_HIDDEN == 0
    }
}
// DEDUP wave2E: локальные `impl Point/Size::ZERO` удалены — канонический
// `xtypes::{Point,Size}::ZERO` (0,0)/(0,0) тождествен; вызовы `Point::ZERO`/
// `Size::ZERO` в `MenuBaseItem::default` работают без изменений.

// ===================== dedup: CMenuEditable (значение/string ядро) =====================

/// dedup: `enum CMenuEditable::cvarType_e` (`Editable.h:34`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum CvarType {
    CvarString = 0,
    CvarValue = 1,
}
pub use CvarType::{CvarString as CVAR_STRING, CvarValue as CVAR_VALUE};

/// dedup: ядро `CMenuEditable` (`Editable.h/.cpp`) без callback-хуков
/// (`onCvarChange`/`onCvarWrite`/`onCvarGet`): в GameOptions.cpp они для
/// этих контролов не устанавливаются (все спин/чекбокс-хуки — `onChanged`
/// базового item-а, см. обработчики меню). `bUpdateImmediately` в меню
/// не поднимается (дефолт false), поэтому `SetCvarValue`/`SetCvarString`
/// пишут только в локальное значение, как в C при выключенном флаге.
#[derive(Clone, Debug)]
pub struct MenuEditable {
    pub cvar_name: String,
    pub cvar_type: CvarType,
    pub value: f32,
    pub original_value: f32,
    pub string: String,
    pub original_string: String,
    pub b_update_immediately: bool,
}
impl Default for MenuEditable {
    fn default() -> Self {
        Self {
            cvar_name: String::new(),
            cvar_type: CvarType::CvarString, // C: m_eType() — нулевое значение enum
            value: 0.0,
            original_value: 0.0,
            string: String::new(),
            original_string: String::new(),
            b_update_immediately: false,
        }
    }
}
impl MenuEditable {
    pub fn new() -> Self {
        Self::default()
    }
    /// C: `LinkCvar` часть `Editable.cpp:31` (без `UpdateEditable` —
    /// его дёргает производный класс). `force=true` ≡ `m_bForceUpdate`.
    fn update_cvar_core(&mut self, eng: &mut dyn GameOptionsEngine, force: bool) -> bool {
        match self.cvar_type {
            CvarType::CvarValue => {
                let val = eng.get_cvar_float(&self.cvar_name.clone());
                if force || self.original_value != val {
                    // SetOriginalValue: value=original=val, SetCvarValue(val).
                    self.value = val;
                    self.original_value = val;
                    true
                } else {
                    false
                }
            }
            CvarType::CvarString => {
                let s = eng.get_cvar_string(&self.cvar_name.clone());
                if force || self.original_string != s {
                    // SetOriginalString: string=original=s, SetCvarString(s).
                    self.string = s.clone();
                    self.original_string = s;
                    true
                } else {
                    false
                }
            }
        }
    }
    /// C: `SetCvarValue(float)` (`Editable.cpp:50`, без onCvarChange-хука).
    pub fn set_cvar_value(&mut self, value: f32) {
        self.value = value;
    }
    /// C: `SetCvarString(const char*)` (`Editable.cpp:58`).
    pub fn set_cvar_string(&mut self, string: &str) {
        self.string = string.to_string();
    }
    /// C: `ResetCvar()` (`Editable.cpp:126`): локальное значение ← original
    /// (виджет производного класса НЕ обновляется — quirk, см. шапку).
    pub fn reset_cvar(&mut self) {
        match self.cvar_type {
            CvarType::CvarString => self.set_cvar_string(&self.original_string.clone()),
            CvarType::CvarValue => self.set_cvar_value(self.original_value),
        }
    }
    /// C: `WriteCvar()` (`Editable.cpp:141`, без onCvarWrite-хука).
    pub fn write_cvar(&mut self, eng: &mut dyn GameOptionsEngine) {
        match self.cvar_type {
            CvarType::CvarString => {
                let (n, s) = (self.cvar_name.clone(), self.string.clone());
                eng.cvar_set_string(&n, &s);
            }
            CvarType::CvarValue => {
                let n = self.cvar_name.clone();
                eng.cvar_set_value(&n, self.value);
            }
        }
    }
    /// C: `DiscardChanges()` = `ResetCvar()` + `WriteCvar()` (`Editable.cpp:135`).
    pub fn discard_changes(&mut self, eng: &mut dyn GameOptionsEngine) {
        self.reset_cvar();
        self.write_cvar(eng);
    }
}

// ===================== dedup: CMenuSpinControl =====================

/// dedup: сокращённый `CMenuSpinControl` (`SpinControl.h/.cpp`): только
/// используемое в GameOptions — `Setup(min,max,range)`, `LinkCvar`,
/// `SetCurrentValue(float)`, `GetCurrentValue`, `ForceDisplayString`,
/// `WriteCvar`/`DiscardChanges` (через Editable), `Hide`. Модель-массив
/// (`m_pModel`) здесь не используется (все спины — CVAR_VALUE).
#[derive(Clone, Debug)]
pub struct CMenuSpinControl {
    pub base: MenuBaseItem,
    pub editable: MenuEditable,
    pub min_value: f32,
    pub max_value: f32,
    pub cur_value: f32,
    pub range: f32,
    pub display: String,
    pub float_precision: i16,
}
impl Default for CMenuSpinControl {
    fn default() -> Self {
        // C ctor (SpinControl.cpp:23): min 0, max 1, cur 0, range 0.1,
        // precision 0, QMF_DROPSHADOW.
        let mut base = MenuBaseItem::new();
        base.i_flags |= QMF_DROPSHADOW;
        Self {
            base,
            editable: MenuEditable::new(),
            min_value: 0.0,
            max_value: 1.0,
            cur_value: 0.0,
            range: 0.1,
            display: String::new(),
            float_precision: 0,
        }
    }
}
impl CMenuSpinControl {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.base.set_name_and_status(name, status);
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.base.set_coord(x, y);
    }
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.base.set_rect(x, y, w, h);
    }
    pub fn hide(&mut self) {
        self.base.hide();
    }
    pub fn is_visible(&self) -> bool {
        self.base.is_visible()
    }
    /// C: `Setup(float min, float max, float range)` (`SpinControl.cpp:290`):
    /// только присваивает поля (клампа текущего значения НЕТ).
    pub fn setup(&mut self, min_value: f32, max_value: f32, range: f32) {
        self.min_value = min_value;
        self.max_value = max_value;
        self.range = range;
    }
    /// C: `UpdateEditable()` (`SpinControl.cpp:277`) для CVAR_VALUE/String.
    /// String-ветка без модели в C ассертится и выходит (`m_pModel==NULL`
    /// → return в `SetCurrentValue(const char*)`) — здесь no-op.
    pub fn update_editable(&mut self) {
        match self.editable.cvar_type {
            CvarType::CvarString => {}
            CvarType::CvarValue => {
                let v = self.editable.value;
                self.set_current_value(v);
            }
        }
    }
    /// C: `LinkCvar(name, type)` (`Editable.cpp:31`): имя/тип,
    /// `m_bForceUpdate=true`, `UpdateCvar()`, сброс флага.
    pub fn link_cvar(&mut self, eng: &mut dyn GameOptionsEngine, name: &str, ty: CvarType) {
        self.editable.cvar_name = name.to_string();
        self.editable.cvar_type = ty;
        if self.editable.update_cvar_core(eng, true) {
            self.update_editable();
        }
    }
    /// C: `Display()` без модели (`SpinControl.cpp:343`):
    /// `SetCvarValue(cur)` + `snprintf("%.*f", precision, cur)`.
    fn display(&mut self) {
        let v = self.cur_value;
        self.editable.set_cvar_value(v);
        let prec = self.float_precision.max(0) as usize;
        self.display = format!("{:.*}", prec, v);
    }
    /// C: `SetCurrentValue(float)` (`SpinControl.cpp:305`): без клампа.
    pub fn set_current_value(&mut self, cur_value: f32) {
        self.cur_value = cur_value;
        self.display();
    }
    /// C: `GetCurrentValue()` — `m_flCurValue`.
    pub fn get_current_value(&self) -> f32 {
        self.cur_value
    }
    /// C: `ForceDisplayString(display)` (`SpinControl.cpp:366`):
    /// перезапись отображаемой строки (в C — с усечением до CS_SIZE).
    pub fn force_display_string(&mut self, display: &str) {
        self.display = display.to_string();
    }
    /// C: `WriteCvar()` через Editable-базу.
    pub fn write_cvar(&mut self, eng: &mut dyn GameOptionsEngine) {
        self.editable.write_cvar(eng);
    }
    /// C: `DiscardChanges()` через Editable-базу (quirk: cur/display не трогает).
    pub fn discard_changes(&mut self, eng: &mut dyn GameOptionsEngine) {
        self.editable.discard_changes(eng);
    }
}

// ===================== dedup: CMenuCheckBox =====================

/// dedup: сокращённый `CMenuCheckBox` (`CheckBox.h/.cpp`): только
/// используемое в GameOptions — `bChecked`, `SetNameAndStatus`,
/// `SetCoord/SetRect`, `LinkCvar(name)` (= CVAR_VALUE), `Hide`,
/// `WriteCvar`/`DiscardChanges`, `UpdateEditable`. Клавишная логика
/// переключения — канон W3-B152 (здесь не дублируется, кроме quirk выше).
#[derive(Clone, Debug)]
pub struct CMenuCheckBox {
    pub base: MenuBaseItem,
    pub editable: MenuEditable,
    pub b_checked: bool,
}
impl Default for CMenuCheckBox {
    fn default() -> Self {
        // C ctor (CheckBox.cpp:22): 32x32, bChecked=false, QMF_DROPSHADOW.
        let mut base = MenuBaseItem::new();
        base.set_size(32, 32);
        base.i_flags |= QMF_DROPSHADOW;
        Self {
            base,
            editable: MenuEditable::new(),
            b_checked: false,
        }
    }
}
impl CMenuCheckBox {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.base.set_name_and_status(name, status);
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.base.set_coord(x, y);
    }
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.base.set_rect(x, y, w, h);
    }
    pub fn hide(&mut self) {
        self.base.hide();
    }
    pub fn is_visible(&self) -> bool {
        self.base.is_visible()
    }
    /// C: `UpdateEditable()` (`CheckBox.cpp:201`): `bChecked =
    /// !!EngFuncs::GetCvarFloat(cvar)` — ПЕРЕЧИТЫВАЕТ движок (не m_flValue).
    pub fn update_editable(&mut self, eng: &mut dyn GameOptionsEngine) {
        let name = self.editable.cvar_name.clone();
        self.b_checked = eng.get_cvar_float(&name) != 0.0;
    }
    /// C: `CMenuCheckBox::LinkCvar(name)` (`CheckBox.h:40`) →
    /// `Editable::LinkCvar(name, CVAR_VALUE)`.
    pub fn link_cvar(&mut self, eng: &mut dyn GameOptionsEngine, name: &str) {
        self.editable.cvar_name = name.to_string();
        self.editable.cvar_type = CvarType::CvarValue;
        if self.editable.update_cvar_core(eng, true) {
            self.update_editable(eng);
        }
    }
    /// C: `WriteCvar()` через Editable-базу.
    pub fn write_cvar(&mut self, eng: &mut dyn GameOptionsEngine) {
        self.editable.write_cvar(eng);
    }
    /// C: `DiscardChanges()` через Editable-базу (quirk: bChecked не трогает).
    pub fn discard_changes(&mut self, eng: &mut dyn GameOptionsEngine) {
        self.editable.discard_changes(eng);
    }
}

// ===================== dedup: CMenuAction / CMenuBannerBitmap =====================

/// dedup: `CMenuAction` (`Action.h`): в GameOptions — только лейбл
/// «Select network mode:» (`szName`, `iFlags`, `colorBase`, `SetCharSize`).
#[derive(Clone, Debug, Default)]
pub struct CMenuAction {
    pub base: MenuBaseItem,
}
impl CMenuAction {
    pub fn new() -> Self {
        Self::default()
    }
}

/// dedup: `CMenuBannerBitmap` (`Bitmap.h:64`): ctor ставит
/// `iFlags=QMF_INACTIVE` (присваивание), `SetCharSize(QM_BIGFONT)`,
/// `SetRect(72,72,736,128)`; `SetPicture(pic)` задаёт `szPic`.
#[derive(Clone, Debug)]
pub struct CMenuBannerBitmap {
    pub base: MenuBaseItem,
    pub picture: Option<String>,
}
impl Default for CMenuBannerBitmap {
    fn default() -> Self {
        let mut base = MenuBaseItem::new();
        base.i_flags = QMF_INACTIVE;
        base.set_char_size(EFontSizes::QM_BIGFONT);
        base.set_rect(72, 72, 736, 128);
        Self {
            base,
            picture: None,
        }
    }
}
impl CMenuBannerBitmap {
    pub fn new() -> Self {
        Self::default()
    }
    /// C: `CMenuBitmap::SetPicture(pic, NULL, NULL)` (`Bitmap.h:34`).
    pub fn set_picture(&mut self, pic: &str) {
        self.picture = Some(pic.to_string());
    }
}

// ===================== dedup: CMenuFramework (сокращённо) =====================

/// dedup: тег элемента для порядка `AddItem` (`ItemsHolder.h`); кнопки —
/// `PicButton(idx)` (`Framework::AddButton` сам добавляет item в holder).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemTag {
    Background,
    Banner,
    PicButton(usize),
    MaxFps,
    AllowDownload,
    ClPredict,
    ClLw,
    Maxpacket,
    Maxpayload,
    Cmdrate,
    Updaterate,
    Rate,
    NetworkMode,
    Normal,
    Dsl,
    Slowest,
    Split,
    Compress,
}

/// dedup: привязка `AddButton`: `VoidCb(&CMenuGameOptions::SaveCb/RestoreCb)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonCallback {
    SaveCb,
    RestoreCb,
}

/// dedup: запись `CMenuFramework::AddButton` (`Framework.cpp:105`):
/// имя/статус, картинка `EDefaultBtns`, коорд `(72, 230 + idx*50)` и колбэк.
#[derive(Clone, Debug)]
pub struct AddedButton {
    pub name: String,
    pub status: String,
    pub pic: i32,
    pub coord: Point,
    pub callback: ButtonCallback,
}

/// dedup: сокращённый `CMenuFramework` (`Framework.h/.cpp`): имя окна,
/// `banner`, список элементов (порядок AddItem) и pic-кнопки.
/// `background` базового окна представлен тегом `ItemTag::Background`.
#[derive(Clone, Debug)]
pub struct CMenuFramework {
    pub name: String,
    pub banner: CMenuBannerBitmap,
    pub items: Vec<ItemTag>,
    pub buttons: Vec<AddedButton>,
}
impl CMenuFramework {
    /// C: `CMenuFramework(const char* name = "Unnamed Framework")`.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            banner: CMenuBannerBitmap::new(),
            items: Vec::new(),
            buttons: Vec::new(),
        }
    }
    /// C: `AddItem(item)` — регистрация в holder (порядок значим для фокуса).
    pub fn add_item(&mut self, tag: ItemTag) {
        self.items.push(tag);
    }
    /// C++: `AddButton(name, status, pic, onReleased, flags=0)`:
    /// coord `(72, 230 + n*50)`, `AddItem(btn)`, лимит 16 (`Host_Error` → None).
    pub fn add_button(
        &mut self,
        name: &str,
        status: &str,
        pic: i32,
        callback: ButtonCallback,
    ) -> Option<usize> {
        if self.buttons.len() >= MAX_FRAMEWORK_PICBUTTONS {
            return None;
        }
        let idx = self.buttons.len();
        let coord = Point::new(72, 230 + idx as i32 * 50);
        self.buttons.push(AddedButton {
            name: name.to_string(),
            status: status.to_string(),
            pic,
            coord,
            callback,
        });
        self.items.push(ItemTag::PicButton(idx));
        Some(idx)
    }
}

// ===================== CMenuGameOptions =====================

/// Конфиг сборки C++: ветки `#ifdef NEW_ENGINE_INTERFACE`.
/// Дефолт `true` — как в `mainui/msvc6/compile.bat` (`/DNEW_ENGINE_INTERFACE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameOptionsConfig {
    pub new_engine_interface: bool,
}
impl Default for GameOptionsConfig {
    fn default() -> Self {
        Self {
            new_engine_interface: true,
        }
    }
}

/// CLP: `class CMenuGameOptions : public CMenuFramework` (cpp:31-55).
/// Поля — те же контролы в том же порядке объявления (ctor C++ создаёт
/// их дефолтными; инициализация — в [`CMenuGameOptions::init`]).
#[derive(Clone, Debug)]
pub struct CMenuGameOptions {
    pub framework: CMenuFramework,
    pub max_fps: CMenuSpinControl,
    pub allow_download: CMenuCheckBox,
    pub cl_predict: CMenuCheckBox,
    pub cl_lw: CMenuCheckBox,
    pub maxpacket: CMenuSpinControl,
    pub maxpayload: CMenuSpinControl,
    pub cmdrate: CMenuSpinControl,
    pub updaterate: CMenuSpinControl,
    pub rate: CMenuSpinControl,
    pub network_mode: CMenuAction,
    pub normal: CMenuCheckBox,
    pub dsl: CMenuCheckBox,
    pub slowest: CMenuCheckBox,
    pub split: CMenuCheckBox,
    pub compress: CMenuCheckBox,
}
impl Default for CMenuGameOptions {
    fn default() -> Self {
        Self::new()
    }
}
impl CMenuGameOptions {
    /// C: `CMenuGameOptions() : CMenuFramework("CMenuGameOptions")` (cpp:34).
    pub fn new() -> Self {
        Self {
            framework: CMenuFramework::new("CMenuGameOptions"),
            max_fps: CMenuSpinControl::new(),
            allow_download: CMenuCheckBox::new(),
            cl_predict: CMenuCheckBox::new(),
            cl_lw: CMenuCheckBox::new(),
            maxpacket: CMenuSpinControl::new(),
            maxpayload: CMenuSpinControl::new(),
            cmdrate: CMenuSpinControl::new(),
            updaterate: CMenuSpinControl::new(),
            rate: CMenuSpinControl::new(),
            network_mode: CMenuAction::new(),
            normal: CMenuCheckBox::new(),
            dsl: CMenuCheckBox::new(),
            slowest: CMenuCheckBox::new(),
            split: CMenuCheckBox::new(),
            compress: CMenuCheckBox::new(),
        }
    }

    /// C: `KeyDown(int key)` (cpp:64): Escape → `Restore()`, затем всегда
    /// проброс в `CMenuFramework::KeyDown(key)` (результат — его).
    pub fn key_down(&mut self, eng: &mut dyn GameOptionsEngine, key: i32) -> bool {
        if is_escape(key) {
            self.restore(eng);
        }
        eng.framework_key_down(key)
    }

    /// C: `SetNetworkMode(maxpacket, maxpayload, cmdrate, updaterate, rate)`
    /// (cpp:71): split=on, compress=off, все пресеты off, значения спинов;
    /// `maxpayload==0` → display "auto" у maxpayload (только у него).
    pub fn set_network_mode(
        &mut self,
        maxpacket: i32,
        maxpayload: i32,
        cmdrate: i32,
        updaterate: i32,
        rate: i32,
    ) {
        self.split.b_checked = true;
        self.compress.b_checked = false;
        self.normal.b_checked = false;
        self.dsl.b_checked = false;
        self.slowest.b_checked = false;
        self.maxpacket.set_current_value(maxpacket as f32);
        self.maxpayload.set_current_value(maxpayload as f32);
        if maxpayload == 0 {
            self.maxpayload.force_display_string("auto");
        }
        self.cmdrate.set_current_value(cmdrate as f32);
        self.updaterate.set_current_value(updaterate as f32);
        self.rate.set_current_value(rate as f32);
    }

    /// C: `SaveCb()` (cpp:85): `WriteCvar` в порядке C, затем
    /// `SaveAndPopMenu()`. (`hand` закомментирован — пропущен.)
    pub fn save_cb(&mut self, eng: &mut dyn GameOptionsEngine) {
        self.max_fps.write_cvar(eng);
        self.allow_download.write_cvar(eng);
        self.maxpacket.write_cvar(eng);
        self.maxpayload.write_cvar(eng);
        self.cmdrate.write_cvar(eng);
        self.updaterate.write_cvar(eng);
        self.rate.write_cvar(eng);
        self.split.write_cvar(eng);
        self.compress.write_cvar(eng);
        self.cl_predict.write_cvar(eng);
        self.cl_lw.write_cvar(eng);
        eng.save_and_pop_menu();
    }

    /// C: `Restore()` (cpp:103): `DiscardChanges` в порядке C — внимание,
    /// `cl_lw` перед `cl_predict` (в SaveCb наоборот).
    pub fn restore(&mut self, eng: &mut dyn GameOptionsEngine) {
        self.max_fps.discard_changes(eng);
        self.allow_download.discard_changes(eng);
        self.maxpacket.discard_changes(eng);
        self.maxpayload.discard_changes(eng);
        self.cmdrate.discard_changes(eng);
        self.updaterate.discard_changes(eng);
        self.rate.discard_changes(eng);
        self.split.discard_changes(eng);
        self.compress.discard_changes(eng);
        self.cl_lw.discard_changes(eng);
        self.cl_predict.discard_changes(eng);
    }

    /// C: `RestoreCb()` (cpp:119): `Restore()` + `Hide()`.
    pub fn restore_cb(&mut self, eng: &mut dyn GameOptionsEngine) {
        self.restore(eng);
        eng.hide();
    }

    /// C: `Show()` фреймворка (используется `UI_GameOptions_Menu`, cpp:315).
    pub fn show(&mut self, eng: &mut dyn GameOptionsEngine) {
        eng.show();
    }

    // --- обработчики onChanged (SET_EVENT_MULTI в _Init) ---
    // В C их дёргает QM_CHANGED от контрола (SpinControl KeyDown/KeyUp,
    // CheckBox KeyUp — канон W3-B152/B154); тела — 1:1 отсюда.
    // Программный SetCurrentValue onChanged НЕ вызывает (только onCvarChange).

    /// C: `maxpacket.onChanged` (cpp:164): 150/1550 → 40000+"auto";
    /// >1550 → 1500. (Диапазон спина 150..1550, шаг 50: 1550 — потолок,
    /// 150 — пол; 40000 — sentinel «auto» за пределами Setup-диапазона.)
    pub fn maxpacket_on_changed(&mut self) {
        let v = self.maxpacket.get_current_value();
        if v == 1550.0 || v == 150.0 {
            self.maxpacket.set_current_value(40000.0);
            self.maxpacket.force_display_string("auto");
        } else if v > 1550.0 {
            self.maxpacket.set_current_value(1500.0);
        }
    }

    /// C: `maxpayload.onChanged` (cpp:184): 250/40050 → 0+"auto";
    /// 0<v<250 → 300. (250 достижим шагом спина вверх от 150; 40050 —
    /// симметричный sentinel-сдвиг ниже нуля у «auto»-значения 0.)
    pub fn maxpayload_on_changed(&mut self) {
        let v = self.maxpayload.get_current_value();
        if v == 250.0 || v == 40050.0 {
            self.maxpayload.set_current_value(0.0);
            self.maxpayload.force_display_string("auto");
        } else if v > 0.0 && v < 250.0 {
            self.maxpayload.set_current_value(300.0);
        }
    }

    /// C: `normal.onChanged` (cpp:223): пресет Normal + себе `bChecked=true`.
    pub fn normal_on_changed(&mut self) {
        self.set_network_mode(1400, 0, 30, 60, 25000);
        self.normal.b_checked = true;
    }
    /// C: `dsl.onChanged` (cpp:231): пресет DSL + себе `bChecked=true`.
    pub fn dsl_on_changed(&mut self) {
        self.set_network_mode(1200, 1000, 30, 60, 25000);
        self.dsl.b_checked = true;
    }
    /// C: `slowest.onChanged` (cpp:240): пресет 64kbps + себе `bChecked=true`.
    pub fn slowest_on_changed(&mut self) {
        self.set_network_mode(900, 700, 25, 30, 7500);
        self.slowest.b_checked = true;
    }

    /// C: `_Init()` (cpp:130) — полная инициализация контролов, кнопок,
    /// порядка AddItem и developer-гейтов. `cfg.new_engine_interface`
    /// выбирает ветки `#ifdef NEW_ENGINE_INTERFACE` / `#else`.
    pub fn init(&mut self, eng: &mut dyn GameOptionsEngine, cfg: GameOptionsConfig) {
        // banner.SetPicture(ART_BANNER);
        self.framework.banner.set_picture(ART_BANNER);

        // maxFPS: имя/статус, Setup(20,500,20), LinkCvar fps_max, rect.
        self.max_fps.set_name_and_status("FPS limit", "Cap your game frame rate");
        self.max_fps.setup(20.0, 500.0, 20.0);
        self.max_fps.link_cvar(eng, "fps_max", CVAR_VALUE);
        self.max_fps.set_rect(240, 270, 220, 32);

        // allowDownload (hand/cl_righthand закомментирован — пропущен).
        self.allow_download.set_name_and_status(
            "Allow download",
            "Allow download of files from servers",
        );
        self.allow_download.link_cvar(eng, "sv_allow_download");
        self.allow_download.set_coord(240, 315);

        // cl_predict: ветки NEW_ENGINE_INTERFACE (cpp:147-153).
        if cfg.new_engine_interface {
            self.cl_predict.set_name_and_status(
                "Disable predicting",
                "Disable player movement prediction",
            );
            self.cl_predict.link_cvar(eng, "cl_nopred");
        } else {
            self.cl_predict
                .set_name_and_status("Predict movement", "Enable player movement prediction");
            self.cl_predict.link_cvar(eng, "cl_predict");
        }
        self.cl_predict.set_coord(240, 365);

        // cl_lw
        self.cl_lw
            .set_name_and_status("Local weapons", "Enable local weapons");
        self.cl_lw.link_cvar(eng, "cl_lw");
        self.cl_lw.set_coord(240, 415);

        // maxpacket
        self.maxpacket.set_rect(650, 270, 200, 32);
        self.maxpacket.setup(150.0, 1550.0, 50.0);
        self.maxpacket.link_cvar(eng, "cl_maxpacket", CVAR_VALUE);
        self.maxpacket.set_name_and_status(
            "Network packet size limit (cl_maxpacket)",
            "Split packet size and minimum size to compress",
        );
        // onChanged — maxpacket_on_changed (cpp:164-176).
        if self.maxpacket.get_current_value() == 40000.0 {
            self.maxpacket.force_display_string("auto");
        }

        // maxpayload (опечатки оригинала сохранены)
        self.maxpayload.set_rect(650, 370, 200, 32);
        self.maxpayload.setup(150.0, 1550.0, 50.0);
        self.maxpayload.link_cvar(eng, "cl_maxpayload", CVAR_VALUE);
        self.maxpayload.set_name_and_status(
            "Singon size (cl_maxpayload)",
            "Singon cnain split decrease if cl_maxpacket does not help",
        );
        // onChanged — maxpayload_on_changed (cpp:184-196).
        if self.maxpayload.get_current_value() == 0.0 {
            self.maxpayload.force_display_string("auto");
        }

        // cmdrate
        self.cmdrate.set_rect(650, 470, 200, 32);
        self.cmdrate.setup(20.0, 60.0, 5.0);
        self.cmdrate.link_cvar(eng, "cl_cmdrate", CVAR_VALUE);
        self.cmdrate.set_name_and_status(
            "Command rate (cl_cmdrate)",
            "How many commands sent to server in second",
        );

        // updaterate
        self.updaterate.set_rect(650, 570, 200, 32);
        self.updaterate.setup(20.0, 100.0, 5.0);
        self.updaterate.link_cvar(eng, "cl_updaterate", CVAR_VALUE);
        self.updaterate.set_name_and_status(
            "Update rate (cl_updaterate)",
            "How many updates sent from server per second",
        );

        // rate
        self.rate.set_rect(650, 670, 200, 32);
        self.rate.setup(2500.0, 90000.0, 500.0);
        self.rate.link_cvar(eng, "rate", CVAR_VALUE);
        self.rate.set_name_and_status(
            "Network speed (rate)",
            "Limit traffic (bytes per second)",
        );

        // networkMode: iFlags ПРИСВАИВАЮТСЯ (не |=), cpp:215-219.
        self.network_mode.base.i_flags = QMF_INACTIVE | QMF_DROPSHADOW;
        self.network_mode.base.name = "Select network mode:".to_string();
        self.network_mode.base.color_base = UI_COLOR_HELP;
        self.network_mode.base.set_char_size(EFontSizes::QM_BIGFONT);
        self.network_mode.base.set_rect(240, 450, 400, 32);

        // Пресеты (onChanged — *_on_changed выше; rect+name здесь).
        self.normal.set_rect(240, 510, 24, 24);
        self.normal.base.name = "Normal internet connection".to_string();

        self.dsl.set_rect(240, 560, 24, 24);
        self.dsl.base.name = "DSL or PPTP with limited packet size".to_string();

        self.slowest.set_rect(240, 610, 24, 24);
        self.slowest.base.name = "Slow connection mode (64kbps)".to_string();

        // compress, затем split (порядок вызовов C: cpp:245-251)
        self.compress.set_name_and_status(
            "Compress",
            "Compress splitted packets (need split to work)",
        );
        self.compress.link_cvar(eng, "cl_enable_splitcompress");
        self.compress.set_coord(390, 680);

        self.split.set_coord(240, 680);
        self.split.set_name_and_status("Split", "Split network packets");
        self.split.link_cvar(eng, "cl_enable_split");

        // AddItem(background), AddItem(banner), AddButton×2 (cpp:253-256)
        self.framework.add_item(ItemTag::Background);
        self.framework.add_item(ItemTag::Banner);
        self.framework.add_button(
            "Done",
            "Save changes and go back to the Customize Menu",
            PC_DONE,
            ButtonCallback::SaveCb,
        );
        self.framework.add_button(
            "GameUI_Cancel",
            "Go back to the Customize Menu",
            PC_CANCEL,
            ButtonCallback::RestoreCb,
        );

        // AddItem контролов в порядке C (cpp:258-274)
        self.framework.add_item(ItemTag::MaxFps);
        self.framework.add_item(ItemTag::AllowDownload);
        self.framework.add_item(ItemTag::ClPredict);
        self.framework.add_item(ItemTag::ClLw);
        self.framework.add_item(ItemTag::Maxpacket);
        self.framework.add_item(ItemTag::Maxpayload);
        self.framework.add_item(ItemTag::Cmdrate);
        self.framework.add_item(ItemTag::Updaterate);
        self.framework.add_item(ItemTag::Rate);
        self.framework.add_item(ItemTag::NetworkMode);
        self.framework.add_item(ItemTag::Normal);
        self.framework.add_item(ItemTag::Dsl);
        self.framework.add_item(ItemTag::Slowest);
        self.framework.add_item(ItemTag::Split);
        self.framework.add_item(ItemTag::Compress);

        // Developer-гейты (cpp:276-297): GetCvarFloat("developer")
        // перечитывается в КАЖДОМ блоке, как в C.
        let first_threshold = if cfg.new_engine_interface { 1.0 } else { 3.0 };
        if eng.get_cvar_float("developer") < first_threshold {
            self.maxpacket.hide();
            self.rate.hide();
        }
        let second_threshold = if cfg.new_engine_interface { 2.0 } else { 4.0 };
        if eng.get_cvar_float("developer") < second_threshold {
            self.maxpayload.hide();
            self.cmdrate.hide();
            self.updaterate.hide();
            self.rate.set_coord(650, 370);
        }
    }
}

// ===================== свободные функции (cpp:305-319) =====================

/// C: `UI_GameOptions_Precache()` (cpp:305): `EngFuncs::PIC_Load(ART_BANNER)`.
pub fn ui_game_options_precache(eng: &mut dyn GameOptionsEngine) {
    eng.pic_load(ART_BANNER);
}

/// C: `UI_GameOptions_Menu()` (cpp:315): `uiGameOptions.Show()`.
/// Регистрация: `ADD_MENU(menu_gameoptions, …)` (cpp:319) — dedup:
/// имя [`MENU_GAMEOPTIONS`], интегратор регистрирует сам.
pub fn ui_game_options_menu(menu: &mut CMenuGameOptions, eng: &mut dyn GameOptionsEngine) {
    menu.show(eng);
}

// ===================== тесты =====================

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Записывающий движок: cvar-значения + лог вызовов (порядок значим).
    #[derive(Default)]
    struct RecordingEngine {
        cvars: HashMap<String, f32>,
        strings: HashMap<String, String>,
        log: Vec<String>,
        key_down_result: bool,
    }
    impl RecordingEngine {
        fn new(pairs: &[(&str, f32)]) -> Self {
            let mut e = Self::default();
            for (k, v) in pairs {
                e.cvars.insert(k.to_string(), *v);
            }
            e
        }
        fn get(&self, name: &str) -> f32 {
            self.cvars.get(name).copied().unwrap_or(0.0)
        }
    }
    impl GameOptionsEngine for RecordingEngine {
        fn get_cvar_float(&mut self, name: &str) -> f32 {
            self.get(name)
        }
        fn get_cvar_string(&mut self, name: &str) -> String {
            self.strings.get(name).cloned().unwrap_or_default()
        }
        fn cvar_set_value(&mut self, name: &str, value: f32) {
            self.cvars.insert(name.to_string(), value);
            self.log.push(format!("set:{name}={value}"));
        }
        fn cvar_set_string(&mut self, name: &str, value: &str) {
            self.strings.insert(name.to_string(), value.to_string());
            self.log.push(format!("sets:{name}={value}"));
        }
        fn pic_load(&mut self, path: &str) {
            self.log.push(format!("pic:{path}"));
        }
        fn save_and_pop_menu(&mut self) {
            self.log.push("save_and_pop".to_string());
        }
        fn hide(&mut self) {
            self.log.push("hide".to_string());
        }
        fn show(&mut self) {
            self.log.push("show".to_string());
        }
        fn framework_key_down(&mut self, key: i32) -> bool {
            self.log.push(format!("framework_key_down:{key}"));
            self.key_down_result
        }
    }

    fn base_engine() -> RecordingEngine {
        RecordingEngine::new(&[
            ("developer", 99.0),
            ("fps_max", 100.0),
            ("sv_allow_download", 1.0),
            ("cl_nopred", 0.0),
            ("cl_predict", 1.0),
            ("cl_lw", 1.0),
            ("cl_maxpacket", 1400.0),
            ("cl_maxpayload", 1000.0),
            ("cl_cmdrate", 30.0),
            ("cl_updaterate", 60.0),
            ("rate", 25000.0),
            ("cl_enable_split", 1.0),
            ("cl_enable_splitcompress", 0.0),
        ])
    }

    #[test]
    fn init_new_engine_layout_and_links() {
        let mut eng = base_engine();
        let mut m = CMenuGameOptions::new();
        m.init(&mut eng, GameOptionsConfig::default());
        assert_eq!(m.framework.name, "CMenuGameOptions");
        assert_eq!(m.framework.banner.picture.as_deref(), Some(ART_BANNER));
        // maxFPS
        assert_eq!(m.max_fps.base.name, "FPS limit");
        assert_eq!(
            (m.max_fps.min_value, m.max_fps.max_value, m.max_fps.range),
            (20.0, 500.0, 20.0)
        );
        assert_eq!(m.max_fps.get_current_value(), 100.0);
        assert_eq!(m.max_fps.display, "100");
        assert_eq!(m.max_fps.base.pos, Point::new(240, 270));
        assert_eq!(m.max_fps.base.size, Size::new(220, 32));
        // allowDownload привязан и взвёл чек из движка
        assert_eq!(m.allow_download.editable.cvar_name, "sv_allow_download");
        assert!(m.allow_download.b_checked);
        assert_eq!(m.allow_download.base.pos, Point::new(240, 315));
        // NEW_ENGINE_INTERFACE: cl_nopred / "Disable predicting"
        assert_eq!(m.cl_predict.editable.cvar_name, "cl_nopred");
        assert_eq!(m.cl_predict.base.name, "Disable predicting");
        assert!(!m.cl_predict.b_checked); // cl_nopred=0 в движке
        assert!(m.cl_lw.b_checked);
        // спины сети
        assert_eq!(m.maxpacket.editable.cvar_name, "cl_maxpacket");
        assert_eq!(m.maxpacket.get_current_value(), 1400.0);
        assert_eq!(m.maxpacket.display, "1400");
        assert_eq!(m.rate.editable.cvar_name, "rate");
        assert_eq!(m.rate.get_current_value(), 25000.0);
        assert!(m.split.b_checked && !m.compress.b_checked);
        assert_eq!(m.split.base.pos, Point::new(240, 680));
        assert_eq!(m.compress.base.pos, Point::new(390, 680));
        // networkMode: флаги присваиванием, BIGFONT → charSize 40, help-цвет
        assert_eq!(m.network_mode.base.i_flags, QMF_INACTIVE | QMF_DROPSHADOW);
        assert_eq!(m.network_mode.base.name, "Select network mode:");
        assert_eq!(m.network_mode.base.color_base, UI_COLOR_HELP);
        assert_eq!(m.network_mode.base.char_size, UI_BIG_CHAR_HEIGHT);
        assert_eq!(m.network_mode.base.pos, Point::new(240, 450));
        // developer=99: никто не скрыт
        assert!(m.maxpacket.is_visible() && m.rate.is_visible() && m.maxpayload.is_visible());
        // порядок AddItem + кнопки (Done=PC_DONE/coord230, Cancel=PC_CANCEL/280)
        assert_eq!(
            m.framework.items,
            vec![
                ItemTag::Background,
                ItemTag::Banner,
                ItemTag::PicButton(0),
                ItemTag::PicButton(1),
                ItemTag::MaxFps,
                ItemTag::AllowDownload,
                ItemTag::ClPredict,
                ItemTag::ClLw,
                ItemTag::Maxpacket,
                ItemTag::Maxpayload,
                ItemTag::Cmdrate,
                ItemTag::Updaterate,
                ItemTag::Rate,
                ItemTag::NetworkMode,
                ItemTag::Normal,
                ItemTag::Dsl,
                ItemTag::Slowest,
                ItemTag::Split,
                ItemTag::Compress,
            ]
        );
        assert_eq!(m.framework.buttons.len(), 2);
        assert_eq!(m.framework.buttons[0].pic, PC_DONE);
        assert_eq!(m.framework.buttons[0].coord, Point::new(72, 230));
        assert_eq!(m.framework.buttons[0].callback, ButtonCallback::SaveCb);
        assert_eq!(m.framework.buttons[1].pic, PC_CANCEL);
        assert_eq!(m.framework.buttons[1].coord, Point::new(72, 280));
        assert_eq!(m.framework.buttons[1].callback, ButtonCallback::RestoreCb);
    }

    #[test]
    fn init_old_engine_predict_branch() {
        let mut eng = base_engine();
        let cfg = GameOptionsConfig {
            new_engine_interface: false,
        };
        let mut m = CMenuGameOptions::new();
        m.init(&mut eng, cfg);
        assert_eq!(m.cl_predict.editable.cvar_name, "cl_predict");
        assert_eq!(m.cl_predict.base.name, "Predict movement");
        assert_eq!(m.cl_predict.base.status_text, "Enable player movement prediction");
        assert!(m.cl_predict.b_checked); // cl_predict=1
    }

    #[test]
    fn init_auto_display_sentinels() {
        let mut eng = RecordingEngine::new(&[
            ("developer", 99.0),
            ("cl_maxpacket", 40000.0),
            ("cl_maxpayload", 0.0),
        ]);
        let mut m = CMenuGameOptions::new();
        m.init(&mut eng, GameOptionsConfig::default());
        assert_eq!(m.maxpacket.get_current_value(), 40000.0);
        assert_eq!(m.maxpacket.display, "auto");
        assert_eq!(m.maxpayload.get_current_value(), 0.0);
        assert_eq!(m.maxpayload.display, "auto");
    }

    #[test]
    fn developer_gates_new_engine() {
        // dev=0 (<1 и <2): скрыты maxpacket/rate и maxpayload/cmdrate/updaterate,
        // rate переезжает в (650,370).
        let mut eng = RecordingEngine::new(&[("developer", 0.0), ("rate", 25000.0)]);
        let mut m = CMenuGameOptions::new();
        m.init(&mut eng, GameOptionsConfig::default());
        assert!(!m.maxpacket.is_visible() && !m.rate.is_visible());
        assert!(!m.maxpayload.is_visible() && !m.cmdrate.is_visible() && !m.updaterate.is_visible());
        assert_eq!(m.rate.base.pos, Point::new(650, 370));
        // остальные видимы
        assert!(m.max_fps.is_visible() && m.cl_lw.is_visible() && m.normal.is_visible());

        // dev=1 (не <1, но <2): maxpacket/rate ВИДИМЫ, вторая группа скрыта,
        // rate всё равно переезжает в (650,370).
        let mut eng = RecordingEngine::new(&[("developer", 1.0), ("rate", 25000.0)]);
        let mut m = CMenuGameOptions::new();
        m.init(&mut eng, GameOptionsConfig::default());
        assert!(m.maxpacket.is_visible() && m.rate.is_visible());
        assert!(!m.maxpayload.is_visible() && !m.cmdrate.is_visible() && !m.updaterate.is_visible());
        assert_eq!(m.rate.base.pos, Point::new(650, 370));

        // dev=2: ничего не скрыто, rate на месте (650,670).
        let mut eng = RecordingEngine::new(&[("developer", 2.0), ("rate", 25000.0)]);
        let mut m = CMenuGameOptions::new();
        m.init(&mut eng, GameOptionsConfig::default());
        assert!(m.maxpacket.is_visible() && m.maxpayload.is_visible() && m.rate.is_visible());
        assert_eq!(m.rate.base.pos, Point::new(650, 670));
    }

    #[test]
    fn developer_gates_old_engine_thresholds() {
        let old = GameOptionsConfig {
            new_engine_interface: false,
        };
        // dev=2 (<3 и <4): как dev=0 в NEW.
        let mut eng = RecordingEngine::new(&[("developer", 2.0)]);
        let mut m = CMenuGameOptions::new();
        m.init(&mut eng, old);
        assert!(!m.maxpacket.is_visible() && !m.rate.is_visible());
        assert!(!m.maxpayload.is_visible());
        assert_eq!(m.rate.base.pos, Point::new(650, 370));
        // dev=3 (не <3, но <4): первая группа видна, вторая скрыта.
        let mut eng = RecordingEngine::new(&[("developer", 3.0)]);
        let mut m = CMenuGameOptions::new();
        m.init(&mut eng, old);
        assert!(m.maxpacket.is_visible() && m.rate.is_visible());
        assert!(!m.maxpayload.is_visible() && !m.updaterate.is_visible());
        // dev=4: всё видно.
        let mut eng = RecordingEngine::new(&[("developer", 4.0)]);
        let mut m = CMenuGameOptions::new();
        m.init(&mut eng, old);
        assert!(m.maxpacket.is_visible() && m.maxpayload.is_visible() && m.rate.is_visible());
        assert_eq!(m.rate.base.pos, Point::new(650, 670));
    }

    #[test]
    fn set_network_mode_and_presets() {
        let mut m = CMenuGameOptions::new();
        m.set_network_mode(1400, 0, 30, 60, 25000);
        assert!(m.split.b_checked && !m.compress.b_checked);
        assert!(!m.normal.b_checked && !m.dsl.b_checked && !m.slowest.b_checked);
        assert_eq!(m.maxpacket.get_current_value(), 1400.0);
        assert_eq!(m.maxpayload.get_current_value(), 0.0);
        assert_eq!(m.maxpayload.display, "auto"); // maxpayload==0 → "auto"
        assert_eq!(m.rate.get_current_value(), 25000.0);

        // Пресет DSL: применяет тройку и поднимает ТОЛЬКО свой чек,
        // даже если до события он был выключен (quirk onChanged).
        m.normal_on_changed();
        assert!(m.normal.b_checked && !m.dsl.b_checked);
        assert_eq!(m.maxpayload.display, "auto"); // Normal: payload=0
        m.dsl.b_checked = false; // эмулируем toggle-off перед QM_CHANGED
        m.dsl_on_changed();
        assert!(m.dsl.b_checked && !m.normal.b_checked && !m.slowest.b_checked);
        assert_eq!(
            (
                m.maxpacket.get_current_value(),
                m.maxpayload.get_current_value(),
                m.cmdrate.get_current_value(),
                m.updaterate.get_current_value(),
                m.rate.get_current_value()
            ),
            (1200.0, 1000.0, 30.0, 60.0, 25000.0)
        );
        assert_eq!(m.maxpayload.display, "1000"); // не auto при payload!=0

        m.slowest_on_changed();
        assert!(m.slowest.b_checked && !m.dsl.b_checked);
        assert_eq!(
            (
                m.maxpacket.get_current_value(),
                m.maxpayload.get_current_value(),
                m.cmdrate.get_current_value(),
                m.updaterate.get_current_value(),
                m.rate.get_current_value()
            ),
            (900.0, 700.0, 25.0, 30.0, 7500.0)
        );
    }

    #[test]
    fn spin_on_changed_quirks() {
        let mut m = CMenuGameOptions::new();
        // maxpacket: потолок 1550 и пол 150 уходят в auto(40000)
        m.maxpacket.set_current_value(1550.0);
        m.maxpacket_on_changed();
        assert_eq!(m.maxpacket.get_current_value(), 40000.0);
        assert_eq!(m.maxpacket.display, "auto");
        m.maxpacket.set_current_value(150.0);
        m.maxpacket_on_changed();
        assert_eq!(m.maxpacket.get_current_value(), 40000.0);
        // >1550 → 1500; обычное значение не трогается
        m.maxpacket.set_current_value(1600.0);
        m.maxpacket_on_changed();
        assert_eq!(m.maxpacket.get_current_value(), 1500.0);
        m.maxpacket.set_current_value(1000.0);
        m.maxpacket_on_changed();
        assert_eq!(m.maxpacket.get_current_value(), 1000.0);

        // maxpayload: 250 и 40050 → 0+auto; (0,250) → 300; 0 не трогается
        m.maxpayload.set_current_value(250.0);
        m.maxpayload_on_changed();
        assert_eq!(m.maxpayload.get_current_value(), 0.0);
        assert_eq!(m.maxpayload.display, "auto");
        m.maxpayload.set_current_value(40050.0);
        m.maxpayload_on_changed();
        assert_eq!(m.maxpayload.get_current_value(), 0.0);
        m.maxpayload.set_current_value(100.0);
        m.maxpayload_on_changed();
        assert_eq!(m.maxpayload.get_current_value(), 300.0);
        m.maxpayload.set_current_value(0.0);
        m.maxpayload_on_changed();
        assert_eq!(m.maxpayload.get_current_value(), 0.0);
        assert_eq!(m.maxpayload.display, "0"); // ветка v>0 не сработала
    }

    #[test]
    fn save_cb_order_and_pop() {
        let mut eng = base_engine();
        let mut m = CMenuGameOptions::new();
        m.init(&mut eng, GameOptionsConfig::default());
        eng.log.clear();
        // меняем значения спинов/чеков как пользователь
        m.max_fps.set_current_value(200.0);
        m.allow_download.b_checked = false;
        m.allow_download.editable.set_cvar_value(0.0);
        m.split.editable.set_cvar_value(0.0);
        m.split.b_checked = false;
        m.save_cb(&mut eng);
        assert_eq!(
            eng.log,
            vec![
                "set:fps_max=200",
                "set:sv_allow_download=0",
                "set:cl_maxpacket=1400",
                "set:cl_maxpayload=1000",
                "set:cl_cmdrate=30",
                "set:cl_updaterate=60",
                "set:rate=25000",
                "set:cl_enable_split=0",
                "set:cl_enable_splitcompress=0",
                "set:cl_nopred=0",
                "set:cl_lw=1",
                "save_and_pop",
            ]
        );
    }

    #[test]
    fn restore_order_and_widget_quirk() {
        let mut eng = base_engine();
        let mut m = CMenuGameOptions::new();
        m.init(&mut eng, GameOptionsConfig::default());
        eng.log.clear();
        // пользователь накрутил: движок ещё не писался, original хранит init-значения
        m.max_fps.set_current_value(200.0);
        m.rate.set_current_value(50000.0);
        m.cl_lw.b_checked = false;
        m.cl_lw.editable.set_cvar_value(0.0);
        m.restore(&mut eng);
        // порядок DiscardChanges C: cl_lw ПЕРЕД cl_predict (cpp:115-116)
        assert_eq!(
            eng.log,
            vec![
                "set:fps_max=100",
                "set:sv_allow_download=1",
                "set:cl_maxpacket=1400",
                "set:cl_maxpayload=1000",
                "set:cl_cmdrate=30",
                "set:cl_updaterate=60",
                "set:rate=25000",
                "set:cl_enable_split=1",
                "set:cl_enable_splitcompress=0",
                "set:cl_lw=1",
                "set:cl_nopred=0",
            ]
        );
        // quirk: движку вернули original, но виджеты НЕ перерисованы —
        // cur_value/display спина и b_checked чека остались «пользовательскими»
        assert_eq!(m.max_fps.get_current_value(), 200.0);
        assert_eq!(m.max_fps.display, "200");
        assert_eq!(m.max_fps.editable.value, 100.0); // ResetCvar сработал
        assert!(!m.cl_lw.b_checked);
        assert_eq!(m.cl_lw.editable.value, 1.0);
        // RestoreCb = Restore + Hide
        eng.log.clear();
        m.restore_cb(&mut eng);
        assert_eq!(eng.log.last().map(|s| s.as_str()), Some("hide"));
    }

    #[test]
    fn key_down_escape_restores_then_propagates() {
        let mut eng = base_engine();
        eng.key_down_result = true;
        let mut m = CMenuGameOptions::new();
        m.init(&mut eng, GameOptionsConfig::default());
        eng.log.clear();
        // Escape (27): сначала Restore (записи в движок), потом framework KeyDown,
        // результат — framework-овый.
        assert!(m.key_down(&mut eng, K_ESCAPE));
        assert!(eng.log.iter().any(|l| l.starts_with("set:fps_max=")));
        assert_eq!(eng.log.last().map(|s| s.as_str()), Some("framework_key_down:27"));
        // K_B_BUTTON (gamepad) — тоже Escape
        eng.log.clear();
        assert!(m.key_down(&mut eng, K_B_BUTTON));
        let expected = format!("framework_key_down:{K_B_BUTTON}");
        assert_eq!(eng.log.last().map(|s| s.as_str()), Some(expected.as_str()));
        // Обычная клавиша: без Restore, только проброс.
        eng.log.clear();
        assert!(m.key_down(&mut eng, 65)); // 'A' — результат framework (true)
        assert_eq!(eng.log, vec!["framework_key_down:65".to_string()]);
    }

    #[test]
    fn precache_and_menu_free_functions() {
        let mut eng = RecordingEngine::default();
        ui_game_options_precache(&mut eng);
        assert_eq!(eng.log, vec![format!("pic:{ART_BANNER}")]);
        let mut m = CMenuGameOptions::new();
        ui_game_options_menu(&mut m, &mut eng);
        assert_eq!(eng.log.last().map(|s| s.as_str()), Some("show"));
        assert_eq!(MENU_GAMEOPTIONS, "menu_gameoptions");
    }
}
