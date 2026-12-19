//! Порт `xash3d/mainui/menus/Audio.cpp` (217 строк) — меню настроек аудио
//! (`CMenuAudio`) главного меню.
//!
//! Реальная логика портирована дословно: `_Init` (все контролы, имена/статусы,
//! диапазоны слайдеров, координаты, модель `s_lerping`, `BitMaskCb`-маска
//! вибрации, порядок `AddItem`), `GetConfig` (`LinkCvar` всех 9 cvar,
//! гашение слайдера вибрации при выключенном enable, снимок `oldVibrate`),
//! `VibrateChanged` (`vibrate %f` при изменении + `WriteCvar`),
//! `SaveAndPopMenu` (запись всех 9 cvar в исходном порядке, затем базовая
//! `SaveAndPopMenu`), `_VidInit`, `UI_Audio_Precache`, `UI_Audio_Menu`.
//!
//! Движок/фреймворк/контролы вынесены в локальные трейты [`AudioEngine`] /
//! [`FrameworkHost`] и минимальные `dedup`-типы (`Point`/`Size`/`QMF_*` —
//! Primitive.h, `CMenuSlider`/`CMenuCheckBox`/`CMenuSpinControl`/
//! `CMenuEditable` — controls/*.{h,cpp}, `CStringArrayModel` — model/,
//! `CMenuBannerBitmap`/`CMenuBackgroundBitmap` — controls/, база
//! `CMenuFramework`/`CMenuBaseWindow` — controls/Framework|BaseWindow).
//! При слиянии батчей интегратор заменяет dedup-копии каноническими,
//! тела методов `CMenuAudio` при этом не меняются.

#![allow(non_camel_case_types, non_snake_case, dead_code)]

use std::collections::HashMap;
use std::ops::{Deref, DerefMut};

// ---------------------------------------------------------------------------
// dedup: Primitive.h — BIT, QMF_*, Point, Size
// ---------------------------------------------------------------------------

pub const fn BIT(n: u32) -> u32 {
    1u32 << n
}

/// Grays and disables.
pub const QMF_GRAYED: u32 = BIT(1);
/// Disables any input.
pub const QMF_INACTIVE: u32 = BIT(2);
pub const QMF_DROPSHADOW: u32 = BIT(4);

/// DEDUP wave2E: `struct Point`/`Size` (Primitive.h) — канон `xtypes`.
/// Локальные `impl new` (const fn) удалены: канонический `new` тождествен
/// по сигнатуре. Доступы к полям без изменений.
pub use xtypes::{Point, Size};

// ---------------------------------------------------------------------------
// dedup: FontRenderer.h — EFontSizes / HFont
// Нумерация не-CLIENT_DLL сборки; у Audio используется только QM_SMALLFONT.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EFontSizes {
    #[default]
    QM_DEFAULTFONT = 0,
    QM_SMALLFONT = 1,
    QM_BIGFONT = 2,
    QM_BOLDFONT = 3,
}

/// dedup: `typedef int HFont` — хэндл шрифта.
pub type HFont = EFontSizes;

// ---------------------------------------------------------------------------
// dedup: BtnsBMPTable.h — EDefaultBtns (0-based), нужен только PC_DONE
// ---------------------------------------------------------------------------

/// dedup: `PC_DONE` (`BtnsBMPTable.h:40`, 20-й элемент enum с 0).
pub const PC_DONE: i32 = 19;

// ---------------------------------------------------------------------------
// Трейты движка/фреймворка (dedup для EngFuncs / CMenuFramework)
// ---------------------------------------------------------------------------

/// Замена вызовов `EngFuncs::*`, реально используемых Audio.cpp (и базовым
/// `Editable::WriteCvar`/`GetConfig`-потоком, на который Audio опирается).
pub trait AudioEngine {
    /// `EngFuncs::GetCvarFloat(name)`.
    fn get_cvar_float(&self, name: &str) -> f32;
    /// `EngFuncs::GetCvarString(name)` — нужен только общему `CVAR_STRING`-
    /// пути `MenuEditable`; Audio все cvar линкует как `CVAR_VALUE`.
    fn get_cvar_string(&self, _name: &str) -> String {
        String::new()
    }
    /// `EngFuncs::CvarSetValue(name, value)` (`WriteCvar`, CVAR_VALUE).
    fn cvar_set_value(&mut self, name: &str, value: f32);
    /// `EngFuncs::CvarSetString(name, string)` (`WriteCvar`, CVAR_STRING).
    fn cvar_set_string(&mut self, _name: &str, _value: &str) {}
    /// `EngFuncs::ClientCmd(execute_now, cmd)`.
    fn client_cmd(&mut self, execute_now: bool, cmd: &str);
    /// `EngFuncs::PIC_Load(path)` (`UI_Audio_Precache`).
    fn pic_load(&mut self, _path: &str) {}
}

/// Базовая часть `CMenuFramework`/`CMenuBaseWindow`, которую дёргает Audio:
/// `Show` (RootChanged + стек окон) и хвост `SaveAndPopMenu`
/// (`BaseWindow::SaveAndPopMenu`: `ClientCmd(FALSE, "trysaveconfig\n")`,
/// затем `Hide()`).
pub trait FrameworkHost {
    /// `CMenuBaseWindow::Hide` (снять со стека окон).
    fn hide(&mut self);
    /// `CMenuFramework::Show` целиком как уведомление хоста (RootChanged +
    /// постановка на стек) — сам показ (`Init`/`VidInit`/`Reload`) выполняет
    /// [`CMenuAudio::show`], как `CMenuBaseWindow::Show`.
    fn framework_show(&mut self);
    /// `CMenuBaseWindow::SaveAndPopMenu` — дословно из BaseWindow.cpp:80-84.
    fn base_save_and_pop_menu(&mut self, eng: &mut dyn AudioEngine) {
        eng.client_cmd(false, "trysaveconfig\n");
        self.hide();
    }
}

// ---------------------------------------------------------------------------
// dedup: BaseItem.h — минимальная база контрола
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuBaseItem {
    pub sz_name: String,
    pub sz_status_text: String,
    pub pos: Point,
    pub size: Size,
    pub i_flags: u32,
    pub font: HFont,
}

impl MenuBaseItem {
    pub fn new() -> Self {
        Self {
            font: EFontSizes::QM_DEFAULTFONT,
            ..Default::default()
        }
    }
    /// `SetNameAndStatus(name, status)` (tag=NULL не используется Audio).
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.sz_name = name.to_owned();
        self.sz_status_text = status.to_owned();
    }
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

// ---------------------------------------------------------------------------
// dedup: Editable.h/.cpp — cvar-связка контролов
// ---------------------------------------------------------------------------

/// dedup: `CMenuEditable::cvarType_e`. Audio везде использует `CVAR_VALUE`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CvarType {
    CVAR_STRING = 0,
    #[default]
    CVAR_VALUE = 1,
}

/// Что назначено в `onChanged` контрола в Audio::_Init. В C++ это
/// `CEventCallback` (`WriteCvarCb` / `BitMaskCb` / `VoidCb(VibrateChanged)`);
/// здесь — дискриминатор, диспатч для BitMask делает сама Audio.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChangedAction {
    #[default]
    Noop,
    /// `CMenuEditable::WriteCvarCb`.
    WriteCvar,
    /// `CMenuCheckBox::BitMaskCb` с `pExtra = &vibration.iFlags`.
    BitMask,
    /// `VoidCb(&CMenuAudio::VibrateChanged)` (только слайдер вибрации).
    VibrateChanged,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MenuEditable {
    pub base: MenuBaseItem,
    pub cvar_name: Option<String>,
    pub cvar_type: CvarType,
    pub value: f32,
    pub original_value: f32,
    pub string: String,
    pub original_string: String,
    pub on_changed: ChangedAction,
}

impl Default for MenuEditable {
    fn default() -> Self {
        Self {
            base: MenuBaseItem::new(),
            cvar_name: None,
            cvar_type: CvarType::CVAR_VALUE,
            value: 0.0,
            original_value: 0.0,
            string: String::new(),
            original_string: String::new(),
            on_changed: ChangedAction::Noop,
        }
    }
}

impl Deref for MenuEditable {
    type Target = MenuBaseItem;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}
impl DerefMut for MenuEditable {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

impl MenuEditable {
    pub fn new() -> Self {
        Self::default()
    }

    /// `LinkCvar(name, type)`: сохранить имя/тип, force-update из движка
    /// (`m_bForceUpdate=true` → `SetOriginal*` + `UpdateEditable` у потомка;
    /// синхронизацию своего UI-поля делает потомок в своём `link_cvar`).
    pub fn link_cvar(&mut self, name: &str, typ: CvarType, eng: &dyn AudioEngine) {
        self.cvar_name = Some(name.to_owned());
        self.cvar_type = typ;
        match typ {
            CvarType::CVAR_STRING => {
                let s = eng.get_cvar_string(name);
                self.set_original_string(s);
            }
            CvarType::CVAR_VALUE => {
                let v = eng.get_cvar_float(name);
                self.set_original_value(v);
            }
        }
    }

    /// `UpdateCvar()` без `onCvarGet` (у контролов Audio он не ставится):
    /// возвращает `haveUpdate`, т.е. читал ли движок новое значение.
    pub fn update_cvar(&mut self, eng: &dyn AudioEngine) -> bool {
        let Some(name) = self.cvar_name.clone() else {
            return false;
        };
        match self.cvar_type {
            CvarType::CVAR_STRING => {
                let s = eng.get_cvar_string(&name);
                if self.original_string != s {
                    self.set_original_string(s);
                    true
                } else {
                    false
                }
            }
            CvarType::CVAR_VALUE => {
                let v = eng.get_cvar_float(&name);
                if self.original_value != v {
                    self.set_original_value(v);
                    true
                } else {
                    false
                }
            }
        }
    }

    /// `Reload()`: если привязан — `UpdateCvar()` (потомок синхронизирует
    /// UI-поле только при `haveUpdate`, что и делают `reload` контролов ниже).
    pub fn reload(&mut self, eng: &dyn AudioEngine) -> bool {
        if self.cvar_name.is_some() {
            self.update_cvar(eng)
        } else {
            false
        }
    }

    pub fn set_cvar_value(&mut self, value: f32) {
        self.value = value;
    }
    pub fn set_cvar_string(&mut self, string: &str) {
        self.string = string.to_owned();
    }
    pub fn set_original_value(&mut self, val: f32) {
        self.value = val;
        self.original_value = val;
        self.set_cvar_value(self.original_value);
    }
    pub fn set_original_string(&mut self, psz: String) {
        self.string = psz.clone();
        self.original_string = psz;
        let s = self.original_string.clone();
        self.set_cvar_string(&s);
    }

    /// `WriteCvar()` (без `onCvarWrite` — у контролов Audio не ставится).
    /// Имя не привязано — в C++ это разыменование NULL, здесь тихий no-op.
    pub fn write_cvar(&mut self, eng: &mut dyn AudioEngine) {
        let Some(name) = self.cvar_name.clone() else {
            return;
        };
        match self.cvar_type {
            CvarType::CVAR_STRING => {
                let s = self.string.clone();
                eng.cvar_set_string(&name, &s);
            }
            CvarType::CVAR_VALUE => eng.cvar_set_value(&name, self.value),
        }
    }

    pub fn cvar_name(&self) -> Option<&str> {
        self.cvar_name.as_deref()
    }
}

// ---------------------------------------------------------------------------
// dedup: StringArrayModel.h — CStringArrayModel (только ptr-array ctor)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CStringArrayModel {
    items: Vec<String>,
}

impl CStringArrayModel {
    /// `CStringArrayModel(const char **ptr, int count)`.
    pub fn new(ptr: &[&str]) -> Self {
        Self {
            items: ptr.iter().map(|s| s.to_string()).collect(),
        }
    }
    pub fn get_rows(&self) -> i32 {
        self.items.len() as i32
    }
    /// `GetText(line)`. NB: в C++ проверка `line > m_iCount` пропускает
    /// `line == count` в чтение за границей массива; здесь диапазон
    /// безопасный (`line >= count` → `""`) — расхождение видно при dedup.
    pub fn get_text(&self, line: i32) -> &str {
        if line < 0 || line as usize >= self.items.len() {
            ""
        } else {
            &self.items[line as usize]
        }
    }
}

// ---------------------------------------------------------------------------
// dedup: Slider.h/.cpp — CMenuSlider (часть, нужная Audio)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct CMenuSlider {
    pub editable: MenuEditable,
    pub min_value: f32,
    pub max_value: f32,
    pub cur_value: f32,
    pub range: f32,
}

impl Default for CMenuSlider {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuSlider {
    /// Ctor: `size = (200, 2 + 6*2)`, `m_flRange = 1.0`, `QMF_DROPSHADOW`.
    pub fn new() -> Self {
        let mut editable = MenuEditable::new();
        editable.set_size(200, 2 + 6 * 2);
        editable.i_flags |= QMF_DROPSHADOW;
        Self {
            editable,
            min_value: 0.0,
            max_value: 0.0,
            cur_value: 0.0,
            range: 1.0,
        }
    }
    /// `Setup(min, max, range)`.
    pub fn setup(&mut self, min_value: f32, max_value: f32, range: f32) {
        self.min_value = min_value;
        self.max_value = max_value;
        self.range = range;
    }
    /// `SetCurrentValue`: кламп тернарником из Slider.h (NaN проходит).
    pub fn set_current_value(&mut self, cur_value: f32) {
        self.cur_value = if cur_value > self.max_value {
            self.max_value
        } else if cur_value < self.min_value {
            self.min_value
        } else {
            cur_value
        };
    }
    pub fn get_current_value(&self) -> f32 {
        self.cur_value
    }
    /// `LinkCvar(name)` слайдера = `CVAR_VALUE`; `UpdateEditable` потомка
    /// читает `GetCvarFloat` напрямую — здесь то же значение из editable.
    pub fn link_cvar(&mut self, name: &str, eng: &dyn AudioEngine) {
        self.editable.link_cvar(name, CvarType::CVAR_VALUE, eng);
        self.cur_value = self.editable.value;
    }
    pub fn reload(&mut self, eng: &dyn AudioEngine) {
        if self.editable.reload(eng) {
            self.cur_value = self.editable.value;
        }
    }
    /// В реальном потоке слайдер зовёт `SetCvarValue(m_flCurValue)` перед
    /// `QM_CHANGED` (Slider::KeyUp/mouse), поэтому перед записью синхронизируем
    /// editable-значение из `cur_value`.
    pub fn write_cvar(&mut self, eng: &mut dyn AudioEngine) {
        let v = self.cur_value;
        self.editable.set_cvar_value(v);
        self.editable.write_cvar(eng);
    }
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.editable.set_name_and_status(name, status);
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.editable.set_coord(x, y);
    }
    pub fn set_grayed(&mut self, grayed: bool) {
        self.editable.set_grayed(grayed);
    }
    pub fn is_grayed(&self) -> bool {
        self.editable.is_grayed()
    }
}

// ---------------------------------------------------------------------------
// dedup: CheckBox.h/.cpp — CMenuCheckBox (часть, нужная Audio)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct CMenuCheckBox {
    pub editable: MenuEditable,
    pub b_checked: bool,
    pub b_invert_mask: bool,
    pub b_change_on_pressed: bool,
    /// Используется только в `BitMaskCb`.
    pub i_mask: u32,
}

impl Default for CMenuCheckBox {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuCheckBox {
    /// Ctor: `size=(32,32)`, `QMF_DROPSHADOW`, `bChecked=false`,
    /// `iMask=0`, `bInvertMask=false`, `bChangeOnPressed=false`.
    pub fn new() -> Self {
        let mut editable = MenuEditable::new();
        editable.set_size(32, 32);
        editable.i_flags |= QMF_DROPSHADOW;
        Self {
            editable,
            b_checked: false,
            b_invert_mask: false,
            b_change_on_pressed: false,
            i_mask: 0,
        }
    }
    /// `LinkCvar(name)` чекбокса = `CVAR_VALUE`; `UpdateEditable`:
    /// `bChecked = !!GetCvarFloat(name)`.
    pub fn link_cvar(&mut self, name: &str, eng: &dyn AudioEngine) {
        self.editable.link_cvar(name, CvarType::CVAR_VALUE, eng);
        self.b_checked = self.editable.value != 0.0;
    }
    pub fn reload(&mut self, eng: &dyn AudioEngine) {
        if self.editable.reload(eng) {
            self.b_checked = self.editable.value != 0.0;
        }
    }
    /// `BitMaskCb(pSelf, pExtra)` дословно (CheckBox.h:65-77):
    /// `if (!bInvertMask == bChecked) *extra |= iMask; else *extra &= ~iMask;`
    pub fn bit_mask_cb(&self, extra: &mut u32) {
        if (!self.b_invert_mask) == self.b_checked {
            *extra |= self.i_mask;
        } else {
            *extra &= !self.i_mask;
        }
    }
    /// Удобство для UI-потока: переключение как в `KeyUp`/`KeyDown` —
    /// `bChecked` + `SetCvarValue(bChecked)` до события `QM_CHANGED`.
    pub fn set_checked(&mut self, checked: bool) {
        self.b_checked = checked;
        self.editable
            .set_cvar_value(if checked { 1.0 } else { 0.0 });
    }
    pub fn write_cvar(&mut self, eng: &mut dyn AudioEngine) {
        let v = if self.b_checked { 1.0 } else { 0.0 };
        self.editable.set_cvar_value(v);
        self.editable.write_cvar(eng);
    }
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.editable.set_name_and_status(name, status);
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.editable.set_coord(x, y);
    }
}

// ---------------------------------------------------------------------------
// dedup: SpinControl.h/.cpp — CMenuSpinControl (часть, нужная Audio)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct CMenuSpinControl {
    pub editable: MenuEditable,
    pub model: Option<CStringArrayModel>,
    pub min_value: f32,
    pub max_value: f32,
    pub cur_value: f32,
    pub range: f32,
}

impl Default for CMenuSpinControl {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuSpinControl {
    /// Ctor: `min=0, max=1, cur=0, range=0.1, model=NULL`, `QMF_DROPSHADOW`.
    pub fn new() -> Self {
        let mut editable = MenuEditable::new();
        editable.i_flags |= QMF_DROPSHADOW;
        Self {
            editable,
            model: None,
            min_value: 0.0,
            max_value: 1.0,
            cur_value: 0.0,
            range: 0.1,
        }
    }
    /// `Setup(CMenuBaseArrayModel *model)`: `min=0`, `max=rows-1`, `range=1`.
    pub fn setup_model(&mut self, model: CStringArrayModel) {
        self.max_value = (model.get_rows() - 1) as f32;
        self.min_value = 0.0;
        self.range = 1.0;
        self.model = Some(model);
    }
    /// `Setup(min, max, range)` — второй overload, Audio не использует.
    pub fn setup(&mut self, min_value: f32, max_value: f32, range: f32) {
        self.min_value = min_value;
        self.max_value = max_value;
        self.range = range;
    }
    pub fn set_current_value(&mut self, cur_value: f32) {
        self.cur_value = cur_value;
    }
    pub fn get_current_value(&self) -> f32 {
        self.cur_value
    }
    /// `GetCurrentString()`: `model ? model->GetText((int)cur) : NULL`;
    /// здесь NULL заменён на `""`.
    pub fn get_current_string(&self) -> &str {
        match &self.model {
            Some(m) => m.get_text(self.cur_value as i32),
            None => "",
        }
    }
    /// Двухаргументный `LinkCvar(name, type)` (у SpinControl нет одноаргументного
    /// override); `UpdateEditable`: VALUE → `SetCurrentValue(CvarValue())`.
    pub fn link_cvar(&mut self, name: &str, typ: CvarType, eng: &dyn AudioEngine) {
        self.editable.link_cvar(name, typ, eng);
        self.cur_value = if typ == CvarType::CVAR_STRING {
            self.editable.string.parse::<f32>().unwrap_or(0.0)
        } else {
            self.editable.value
        };
    }
    pub fn reload(&mut self, eng: &dyn AudioEngine) {
        if self.editable.reload(eng) {
            self.cur_value = if self.editable.cvar_type == CvarType::CVAR_STRING {
                self.editable.string.parse::<f32>().unwrap_or(0.0)
            } else {
                self.editable.value
            };
        }
    }
    pub fn write_cvar(&mut self, eng: &mut dyn AudioEngine) {
        let v = self.cur_value;
        self.editable.set_cvar_value(v);
        self.editable.write_cvar(eng);
    }
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.editable.set_name_and_status(name, status);
    }
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.editable.set_rect(x, y, w, h);
    }
}

// ---------------------------------------------------------------------------
// dedup: Bitmap.h / BackgroundBitmap.h / Framework — баннер, фон, кнопка Done
// ---------------------------------------------------------------------------

/// dedup: `CMenuBannerBitmap` — только `SetPicture`, нужный Audio::_Init.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CMenuBannerBitmap {
    pub picture: Option<String>,
}
impl CMenuBannerBitmap {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_picture(&mut self, pic: &str) {
        self.picture = Some(pic.to_owned());
    }
}

/// dedup: `CMenuBackgroundBitmap` (`CMenuBaseWindow::background`) — Audio
/// только добавляет его в items.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CMenuBackgroundBitmap;

/// Действие кнопки `CMenuPicButton`, созданной `AddButton` в Audio::_Init.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonAction {
    /// `VoidCb(&CMenuAudio::SaveAndPopMenu)`.
    SaveAndPopMenu,
}

/// dedup: запись `CMenuFramework::AddButton` (Framework.cpp:105-125):
/// имя/статус, пикча `EDefaultBtns`, `onReleased`, координата
/// `(72, 230 + m_iBtnsNum * 50)`.
#[derive(Clone, Debug, PartialEq)]
pub struct DoneButton {
    pub name: String,
    pub status: String,
    pub picture: i32,
    pub pos: Point,
    pub on_released: ButtonAction,
}

/// Порядок `AddItem`/`AddButton` в `CMenuAudio::_Init`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuItemKind {
    Background,
    Banner,
    DoneButton,
    SoundVolume,
    MusicVolume,
    SuitVolume,
    Lerping,
    NoDsp,
    MuteFocusLost,
    ReverseChannels,
    VibrationEnable,
    Vibration,
}

// ---------------------------------------------------------------------------
// Audio.cpp — собственно меню
// ---------------------------------------------------------------------------

/// `#define ART_BANNER "gfx/shell/head_audio"`.
pub const ART_BANNER: &str = "gfx/shell/head_audio";

/// Статические строки модели `s_lerping` (`L("Disabled")` и т.д. — ключи
/// локализации разрешает рантайм, здесь литералы как в C++).
pub const LERPING_STRINGS: [&str; 3] = ["Disabled", "Balance", "Quality"];

/// Имя регистрации `ADD_MENU(menu_audio, ...)` — сама регистрация в dedup-хосте.
pub const MENU_AUDIO_NAME: &str = "menu_audio";

/// Порт `class CMenuAudio : public CMenuFramework("CMenuAudio")`.
/// Поля — контролы 1:1 как в C++; `background`/`banner` — члены базы
/// (`CMenuBaseWindow`/`CMenuFramework`).
#[derive(Clone, Debug, PartialEq)]
pub struct CMenuAudio {
    pub framework_name: &'static str,
    pub background: CMenuBackgroundBitmap,
    pub banner: CMenuBannerBitmap,
    pub done_button: Option<DoneButton>,
    pub items: Vec<MenuItemKind>,
    pub sound_volume: CMenuSlider,
    pub music_volume: CMenuSlider,
    pub suit_volume: CMenuSlider,
    pub vibration: CMenuSlider,
    pub lerping: CMenuSpinControl,
    pub no_dsp: CMenuCheckBox,
    pub mute_focus_lost: CMenuCheckBox,
    pub vibration_enable: CMenuCheckBox,
    pub reverse_channels: CMenuCheckBox,
    pub old_vibrate: f32,
    was_init: bool,
}

impl Default for CMenuAudio {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuAudio {
    /// Ctor: `CMenuFramework("CMenuAudio")`; контролы — дефолты своих ctor,
    /// `oldVibrate` — 0 (статический `uiAudio` в C++ ноль-инициализирован).
    pub fn new() -> Self {
        Self {
            framework_name: "CMenuAudio",
            background: CMenuBackgroundBitmap,
            banner: CMenuBannerBitmap::new(),
            done_button: None,
            items: Vec::new(),
            sound_volume: CMenuSlider::new(),
            music_volume: CMenuSlider::new(),
            suit_volume: CMenuSlider::new(),
            vibration: CMenuSlider::new(),
            lerping: CMenuSpinControl::new(),
            no_dsp: CMenuCheckBox::new(),
            mute_focus_lost: CMenuCheckBox::new(),
            vibration_enable: CMenuCheckBox::new(),
            reverse_channels: CMenuCheckBox::new(),
            old_vibrate: 0.0,
            was_init: false,
        }
    }

    pub fn was_init(&self) -> bool {
        self.was_init
    }

    /// `CMenuItemsHolder::Init()`-обёртка: `_Init` зовётся один раз
    /// (`if (!WasInit()) { m_bInit = true; _Init(); }`).
    pub fn init(&mut self) {
        if !self.was_init {
            self.was_init = true;
            self._init();
        }
    }

    /// `AddButton(L("Done"), ..., PC_DONE, VoidCb(&CMenuAudio::SaveAndPopMenu))`
    /// — первая (и единственная) кнопка фреймворка, координата `(72, 230)`.
    fn add_done_button(&mut self) {
        self.done_button = Some(DoneButton {
            name: "Done".to_owned(),
            status: "Go back to the Configuration Menu".to_owned(),
            picture: PC_DONE,
            pos: Point::new(72, 230),
            on_released: ButtonAction::SaveAndPopMenu,
        });
        self.items.push(MenuItemKind::DoneButton);
    }

    /// `CMenuAudio::_Init()` — дословно, включая порядок `AddItem`.
    fn _init(&mut self) {
        self.banner.set_picture(ART_BANNER);

        self.sound_volume.set_name_and_status(
            "GameUI_SoundEffectVolume",
            "Set master volume level",
        );
        self.sound_volume.setup(0.0, 1.0, 0.05);
        self.sound_volume.editable.on_changed = ChangedAction::WriteCvar;
        self.sound_volume.set_coord(320, 280);

        self.music_volume
            .set_name_and_status("GameUI_MP3Volume", "Set background music volume level");
        self.music_volume.setup(0.0, 1.0, 0.05);
        self.music_volume.editable.on_changed = ChangedAction::WriteCvar;
        self.music_volume.set_coord(320, 340);

        self.suit_volume
            .set_name_and_status("GameUI_HEVSuitVolume", "Set suit volume level");
        self.suit_volume.setup(0.0, 1.0, 0.05);
        self.suit_volume.editable.on_changed = ChangedAction::WriteCvar;
        self.suit_volume.set_coord(320, 400);

        self.lerping
            .set_name_and_status("Sound interpolation", "Enable/disable interpolation on sound output");
        self.lerping.setup_model(CStringArrayModel::new(&LERPING_STRINGS));
        self.lerping.editable.on_changed = ChangedAction::WriteCvar;
        self.lerping.editable.font = EFontSizes::QM_SMALLFONT;
        self.lerping.set_rect(320, 470, 300, 32);

        self.no_dsp.set_name_and_status(
            "Disable DSP effects",
            "Disable sound processing (like echo, flanger, etc)",
        );
        self.no_dsp.editable.on_changed = ChangedAction::WriteCvar;
        self.no_dsp.set_coord(320, 520);

        self.mute_focus_lost.set_name_and_status(
            "Mute when inactive",
            "Disable sound when game goes into background",
        );
        self.mute_focus_lost.editable.on_changed = ChangedAction::WriteCvar;
        self.mute_focus_lost.set_coord(320, 570);

        self.vibration_enable.set_name_and_status(
            "Enable vibration",
            "In-game vibration(when player injured, etc)",
        );
        self.vibration_enable.i_mask = QMF_GRAYED | QMF_INACTIVE;
        self.vibration_enable.b_invert_mask = true;
        self.vibration_enable.editable.on_changed = ChangedAction::BitMask;
        // bitmask-target в C++: onChanged.pExtra = &vibration.iFlags;
        // диспатч — vibration_enable_changed() ниже.
        self.vibration_enable.set_coord(700, 470);

        self.vibration
            .set_name_and_status("Vibration", "Default vibration length");
        self.vibration.setup(0.0, 5.0, 0.05);
        self.vibration.editable.on_changed = ChangedAction::VibrateChanged;
        self.vibration.set_coord(700, 570);

        self.reverse_channels.set_name_and_status(
            "Reverse audio channels",
            "Use it when you can't swap your headphones' speakers",
        );
        self.reverse_channels.editable.on_changed = ChangedAction::WriteCvar;
        self.reverse_channels.set_coord(320, 620);

        self.items.push(MenuItemKind::Background);
        self.items.push(MenuItemKind::Banner);
        self.add_done_button();
        self.items.push(MenuItemKind::SoundVolume);
        self.items.push(MenuItemKind::MusicVolume);
        self.items.push(MenuItemKind::SuitVolume);
        self.items.push(MenuItemKind::Lerping);
        self.items.push(MenuItemKind::NoDsp);
        self.items.push(MenuItemKind::MuteFocusLost);
        self.items.push(MenuItemKind::ReverseChannels);
        self.items.push(MenuItemKind::VibrationEnable);
        self.items.push(MenuItemKind::Vibration);
    }

    /// `CMenuAudio::GetConfig()`. NB: как в C++, снятие grayed при включённой
    /// вибрации здесь нет — его делает `BitMaskCb` при переключении чекбокса.
    pub fn get_config(&mut self, eng: &mut dyn AudioEngine) {
        self.sound_volume.link_cvar("volume", eng);
        self.music_volume.link_cvar("MP3Volume", eng);
        self.suit_volume.link_cvar("suitvolume", eng);
        self.vibration.link_cvar("vibration_length", eng);

        self.lerping.link_cvar("s_lerping", CvarType::CVAR_VALUE, eng);
        self.no_dsp.link_cvar("dsp_off", eng);
        self.mute_focus_lost.link_cvar("snd_mute_losefocus", eng);
        self.vibration_enable.link_cvar("vibration_enable", eng);
        self.reverse_channels.link_cvar("s_reverse_channels", eng);

        if !self.vibration_enable.b_checked {
            self.vibration.set_grayed(true);
        }
        self.old_vibrate = self.vibration.get_current_value();
    }

    /// `CMenuAudio::_VidInit()`: только `GetConfig()` (остальное —
    /// `CMenuItemsHolder::VidInit`: CalcPosition/CalcSizes/VidInitItems, dedup).
    pub fn vid_init(&mut self, eng: &mut dyn AudioEngine) {
        self.get_config(eng);
    }

    /// Шаг `Reload()` из `CMenuBaseWindow::Show`: каждый editable-контрол
    /// перечитывает свой cvar, если он привязан и изменился в движке.
    /// Порядок — порядок `AddItem` в `_Init` (фон/баннер/кнопка — no-op базы).
    pub fn reload(&mut self, eng: &mut dyn AudioEngine) {
        self.sound_volume.reload(eng);
        self.music_volume.reload(eng);
        self.suit_volume.reload(eng);
        self.lerping.reload(eng);
        self.no_dsp.reload(eng);
        self.mute_focus_lost.reload(eng);
        self.reverse_channels.reload(eng);
        self.vibration_enable.reload(eng);
        self.vibration.reload(eng);
    }

    /// `CMenuAudio::VibrateChanged()` (`onChanged` слайдера вибрации):
    /// при изменении — `ClientCmd(FALSE, "vibrate %f")`, затем `WriteCvar`.
    /// `%f` = 6 знаков после точки, как `snprintf("%f")` в C.
    pub fn vibrate_changed(&mut self, eng: &mut dyn AudioEngine) {
        let new_vibrate = self.vibration.get_current_value();
        if self.old_vibrate != new_vibrate {
            let cmd = format!("vibrate {:.6}", new_vibrate);
            eng.client_cmd(false, &cmd);
            self.vibration.write_cvar(eng);
            self.old_vibrate = new_vibrate;
        }
    }

    /// Диспатч `CMenuCheckBox::BitMaskCb` для `vibrationEnable`:
    /// `pExtra` в C++ указывает на `vibration.iFlags`.
    pub fn vibration_enable_changed(&mut self) {
        let Self {
            vibration_enable,
            vibration,
            ..
        } = self;
        vibration_enable.bit_mask_cb(&mut vibration.editable.base.i_flags);
    }

    /// `CMenuAudio::SaveAndPopMenu()`: записать все 9 cvar в порядке C,
    /// затем базовая `CMenuFramework::SaveAndPopMenu`.
    pub fn save_and_pop_menu(
        &mut self,
        eng: &mut dyn AudioEngine,
        host: &mut dyn FrameworkHost,
    ) {
        self.sound_volume.write_cvar(eng);
        self.music_volume.write_cvar(eng);
        self.suit_volume.write_cvar(eng);
        self.vibration.write_cvar(eng);
        self.lerping.write_cvar(eng);
        self.no_dsp.write_cvar(eng);
        self.mute_focus_lost.write_cvar(eng);
        self.vibration_enable.write_cvar(eng);
        self.reverse_channels.write_cvar(eng);

        host.base_save_and_pop_menu(eng);
    }

    /// `uiAudio.Show()` = `CMenuFramework::Show` → `CMenuBaseWindow::Show`:
    /// `Init()`, `VidInit()`, `Reload()`, постановка на стек окон (хост).
    pub fn show(&mut self, eng: &mut dyn AudioEngine, host: &mut dyn FrameworkHost) {
        self.init();
        self.vid_init(eng);
        self.reload(eng);
        host.framework_show();
    }
}

/// `UI_Audio_Precache()`: `EngFuncs::PIC_Load(ART_BANNER)`.
pub fn ui_audio_precache(eng: &mut dyn AudioEngine) {
    eng.pic_load(ART_BANNER);
}

/// `UI_Audio_Menu()`: `uiAudio.Show()` (статический экземпляр в C++ —
/// здесь владеет интегратор, как и регистрацией `ADD_MENU`).
pub fn ui_audio_menu(
    audio: &mut CMenuAudio,
    eng: &mut dyn AudioEngine,
    host: &mut dyn FrameworkHost,
) {
    audio.show(eng, host);
}

// ---------------------------------------------------------------------------
// RecordingEngine — записывающий движок для тестов/интегратора
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct RecordingEngine {
    pub cvars: HashMap<String, f32>,
    pub strings: HashMap<String, String>,
    /// Лог только записывающих вызовов: `cmd:<execute_now>:<cmd>`,
    /// `set_value:<name>=<value>`, `set_string:<name>=<value>`, `pic:<path>`.
    pub log: Vec<String>,
}

impl RecordingEngine {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn with_cvars(pairs: &[(&str, f32)]) -> Self {
        let mut e = Self::new();
        for (k, v) in pairs {
            e.cvars.insert(k.to_string(), *v);
        }
        e
    }
    pub fn set_cvar(&mut self, name: &str, value: f32) {
        self.cvars.insert(name.to_owned(), value);
    }
}

impl AudioEngine for RecordingEngine {
    fn get_cvar_float(&self, name: &str) -> f32 {
        self.cvars.get(name).copied().unwrap_or(0.0)
    }
    fn get_cvar_string(&self, name: &str) -> String {
        self.strings.get(name).cloned().unwrap_or_default()
    }
    fn cvar_set_value(&mut self, name: &str, value: f32) {
        self.log.push(format!("set_value:{name}={value}"));
        self.cvars.insert(name.to_owned(), value);
    }
    fn cvar_set_string(&mut self, name: &str, value: &str) {
        self.log.push(format!("set_string:{name}={value}"));
        self.strings.insert(name.to_owned(), value.to_owned());
    }
    fn client_cmd(&mut self, execute_now: bool, cmd: &str) {
        self.log.push(format!("cmd:{execute_now}:{cmd}"));
    }
    fn pic_load(&mut self, path: &str) {
        self.log.push(format!("pic:{path}"));
    }
}

// ---------------------------------------------------------------------------
// Тесты
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct RecordingHost {
        log: Vec<String>,
    }
    impl FrameworkHost for RecordingHost {
        fn hide(&mut self) {
            self.log.push("hide".to_owned());
        }
        fn framework_show(&mut self) {
            self.log.push("framework_show".to_owned());
        }
    }

    fn audio_engine() -> RecordingEngine {
        RecordingEngine::with_cvars(&[
            ("volume", 0.8),
            ("MP3Volume", 0.4),
            ("suitvolume", 0.3),
            ("vibration_length", 2.5),
            ("s_lerping", 2.0),
            ("dsp_off", 1.0),
            ("snd_mute_losefocus", 0.0),
            ("vibration_enable", 0.0),
            ("s_reverse_channels", 1.0),
        ])
    }

    #[test]
    fn init_layout_ranges_and_item_order() {
        let mut a = CMenuAudio::new();
        assert_eq!(a.framework_name, "CMenuAudio");
        a.init();

        assert_eq!(a.banner.picture.as_deref(), Some(ART_BANNER));
        assert_eq!(
            a.items,
            vec![
                MenuItemKind::Background,
                MenuItemKind::Banner,
                MenuItemKind::DoneButton,
                MenuItemKind::SoundVolume,
                MenuItemKind::MusicVolume,
                MenuItemKind::SuitVolume,
                MenuItemKind::Lerping,
                MenuItemKind::NoDsp,
                MenuItemKind::MuteFocusLost,
                MenuItemKind::ReverseChannels,
                MenuItemKind::VibrationEnable,
                MenuItemKind::Vibration,
            ]
        );

        let done = a.done_button.as_ref().unwrap();
        assert_eq!(done.name, "Done");
        assert_eq!(done.status, "Go back to the Configuration Menu");
        assert_eq!(done.picture, PC_DONE);
        assert_eq!(done.pos, Point::new(72, 230));
        assert_eq!(done.on_released, ButtonAction::SaveAndPopMenu);

        assert_eq!(a.sound_volume.editable.sz_name, "GameUI_SoundEffectVolume");
        assert_eq!(a.sound_volume.editable.sz_status_text, "Set master volume level");
        assert_eq!((a.sound_volume.min_value, a.sound_volume.max_value, a.sound_volume.range), (0.0, 1.0, 0.05));
        assert_eq!(a.sound_volume.editable.pos, Point::new(320, 280));
        assert_eq!(a.music_volume.editable.sz_name, "GameUI_MP3Volume");
        assert_eq!(a.music_volume.editable.pos, Point::new(320, 340));
        assert_eq!(a.suit_volume.editable.sz_name, "GameUI_HEVSuitVolume");
        assert_eq!(a.suit_volume.editable.pos, Point::new(320, 400));
        for s in [&a.sound_volume, &a.music_volume, &a.suit_volume] {
            assert_eq!(s.editable.on_changed, ChangedAction::WriteCvar);
        }

        assert_eq!(a.lerping.editable.sz_name, "Sound interpolation");
        assert_eq!(a.lerping.editable.font, EFontSizes::QM_SMALLFONT);
        assert_eq!(a.lerping.editable.pos, Point::new(320, 470));
        assert_eq!(a.lerping.editable.size, Size::new(300, 32));
        assert_eq!(a.lerping.min_value, 0.0);
        assert_eq!(a.lerping.max_value, 2.0);
        assert_eq!(a.lerping.range, 1.0);
        let model = a.lerping.model.as_ref().unwrap();
        assert_eq!(model.get_rows(), 3);
        assert_eq!(model.get_text(0), "Disabled");
        assert_eq!(model.get_text(1), "Balance");
        assert_eq!(model.get_text(2), "Quality");
        assert_eq!(model.get_text(3), "");
        assert_eq!(model.get_text(-1), "");

        assert_eq!(a.no_dsp.editable.sz_name, "Disable DSP effects");
        assert_eq!(a.no_dsp.editable.pos, Point::new(320, 520));
        assert_eq!(a.mute_focus_lost.editable.sz_name, "Mute when inactive");
        assert_eq!(a.mute_focus_lost.editable.pos, Point::new(320, 570));
        assert_eq!(a.reverse_channels.editable.sz_name, "Reverse audio channels");
        assert_eq!(a.reverse_channels.editable.pos, Point::new(320, 620));

        assert_eq!(a.vibration_enable.editable.sz_name, "Enable vibration");
        assert_eq!(a.vibration_enable.i_mask, QMF_GRAYED | QMF_INACTIVE);
        assert!(a.vibration_enable.b_invert_mask);
        assert_eq!(a.vibration_enable.editable.on_changed, ChangedAction::BitMask);
        assert_eq!(a.vibration_enable.editable.pos, Point::new(700, 470));

        assert_eq!(a.vibration.editable.sz_name, "Vibration");
        assert_eq!((a.vibration.min_value, a.vibration.max_value, a.vibration.range), (0.0, 5.0, 0.05));
        assert_eq!(a.vibration.editable.on_changed, ChangedAction::VibrateChanged);
        assert_eq!(a.vibration.editable.pos, Point::new(700, 570));
    }

    #[test]
    fn init_is_idempotent_like_items_holder() {
        let mut a = CMenuAudio::new();
        a.init();
        let n = a.items.len();
        a.init();
        assert!(a.was_init());
        assert_eq!(a.items.len(), n);
    }

    #[test]
    fn vid_init_links_all_cvars_and_grays_vibration_when_disabled() {
        let mut eng = audio_engine();
        let mut a = CMenuAudio::new();
        a.init();
        a.vid_init(&mut eng);

        assert_eq!(a.sound_volume.editable.cvar_name(), Some("volume"));
        assert_eq!(a.sound_volume.get_current_value(), 0.8);
        assert_eq!(a.music_volume.editable.cvar_name(), Some("MP3Volume"));
        assert_eq!(a.music_volume.get_current_value(), 0.4);
        assert_eq!(a.suit_volume.editable.cvar_name(), Some("suitvolume"));
        assert_eq!(a.suit_volume.get_current_value(), 0.3);
        assert_eq!(a.vibration.editable.cvar_name(), Some("vibration_length"));
        assert_eq!(a.vibration.get_current_value(), 2.5);

        assert_eq!(a.lerping.editable.cvar_name(), Some("s_lerping"));
        assert_eq!(a.lerping.editable.cvar_type, CvarType::CVAR_VALUE);
        assert_eq!(a.lerping.get_current_value(), 2.0);
        assert_eq!(a.lerping.get_current_string(), "Quality");

        assert_eq!(a.no_dsp.editable.cvar_name(), Some("dsp_off"));
        assert!(a.no_dsp.b_checked);
        assert_eq!(a.mute_focus_lost.editable.cvar_name(), Some("snd_mute_losefocus"));
        assert!(!a.mute_focus_lost.b_checked);
        assert_eq!(a.vibration_enable.editable.cvar_name(), Some("vibration_enable"));
        assert!(!a.vibration_enable.b_checked);
        assert_eq!(a.reverse_channels.editable.cvar_name(), Some("s_reverse_channels"));
        assert!(a.reverse_channels.b_checked);

        assert!(a.vibration.is_grayed());
        assert_eq!(a.old_vibrate, 2.5);
    }

    #[test]
    fn vid_init_enabled_vibration_not_grayed() {
        let mut eng = audio_engine();
        eng.set_cvar("vibration_enable", 1.0);
        let mut a = CMenuAudio::new();
        a.init();
        a.vid_init(&mut eng);
        assert!(a.vibration_enable.b_checked);
        assert!(!a.vibration.is_grayed());
    }

    #[test]
    fn vibrate_changed_fires_cmd_then_write_once() {
        let mut eng = audio_engine();
        let mut a = CMenuAudio::new();
        a.init();
        a.vid_init(&mut eng);

        // Без изменения — ничего.
        a.vibrate_changed(&mut eng);
        assert!(eng.log.is_empty());

        a.vibration.set_current_value(3.25);
        a.vibrate_changed(&mut eng);
        assert_eq!(
            eng.log,
            vec![
                "cmd:false:vibrate 3.250000".to_owned(),
                "set_value:vibration_length=3.25".to_owned(),
            ]
        );
        assert_eq!(a.old_vibrate, 3.25);

        // Повторный вызов с тем же значением — тишина.
        a.vibrate_changed(&mut eng);
        assert_eq!(eng.log.len(), 2);
    }

    #[test]
    fn vibration_enable_bitmask_inverted() {
        let mut eng = audio_engine();
        let mut a = CMenuAudio::new();
        a.init();
        a.vid_init(&mut eng);
        // После GetConfig слайдер только grayed (QMF_GRAYED), без INACTIVE.
        assert_eq!(a.vibration.editable.i_flags & (QMF_GRAYED | QMF_INACTIVE), QMF_GRAYED);

        // Включили чекбокс -> BitMaskCb снимает оба бита с вибрации.
        a.vibration_enable.set_checked(true);
        a.vibration_enable_changed();
        assert_eq!(a.vibration.editable.i_flags & (QMF_GRAYED | QMF_INACTIVE), 0);
        assert_ne!(a.vibration.editable.i_flags & QMF_DROPSHADOW, 0);

        // Выключили -> ставит оба бита.
        a.vibration_enable.set_checked(false);
        a.vibration_enable_changed();
        assert_eq!(a.vibration.editable.i_flags & (QMF_GRAYED | QMF_INACTIVE), QMF_GRAYED | QMF_INACTIVE);
    }

    #[test]
    fn save_and_pop_menu_writes_all_nine_in_order_then_base() {
        let mut eng = audio_engine();
        let mut host = RecordingHost::default();
        let mut a = CMenuAudio::new();
        a.init();
        a.vid_init(&mut eng);
        eng.log.clear();

        a.sound_volume.set_current_value(0.1);
        a.music_volume.set_current_value(0.2);
        a.suit_volume.set_current_value(0.3);
        a.vibration.set_current_value(4.0);
        a.lerping.set_current_value(1.0);
        a.no_dsp.set_checked(false);
        a.mute_focus_lost.set_checked(true);
        a.vibration_enable.set_checked(true);
        a.reverse_channels.set_checked(false);

        a.save_and_pop_menu(&mut eng, &mut host);

        assert_eq!(
            eng.log,
            vec![
                "set_value:volume=0.1".to_owned(),
                "set_value:MP3Volume=0.2".to_owned(),
                "set_value:suitvolume=0.3".to_owned(),
                "set_value:vibration_length=4".to_owned(),
                "set_value:s_lerping=1".to_owned(),
                "set_value:dsp_off=0".to_owned(),
                "set_value:snd_mute_losefocus=1".to_owned(),
                "set_value:vibration_enable=1".to_owned(),
                "set_value:s_reverse_channels=0".to_owned(),
                "cmd:false:trysaveconfig\n".to_owned(),
            ]
        );
        assert_eq!(host.log, vec!["hide".to_owned()]);
    }

    #[test]
    fn precache_loads_banner_and_menu_shows() {
        let mut eng = audio_engine();
        ui_audio_precache(&mut eng);
        assert_eq!(eng.log, vec![format!("pic:{ART_BANNER}")]);

        let mut host = RecordingHost::default();
        let mut a = CMenuAudio::new();
        ui_audio_menu(&mut a, &mut eng, &mut host);
        assert!(a.was_init());
        assert_eq!(a.sound_volume.get_current_value(), 0.8);
        assert_eq!(host.log, vec!["framework_show".to_owned()]);
        assert_eq!(MENU_AUDIO_NAME, "menu_audio");
    }

    #[test]
    fn reload_picks_up_changed_cvar() {
        let mut eng = audio_engine();
        let mut a = CMenuAudio::new();
        a.init();
        a.vid_init(&mut eng);

        eng.set_cvar("volume", 0.9);
        eng.set_cvar("vibration_length", 1.25);
        a.reload(&mut eng);
        assert_eq!(a.sound_volume.get_current_value(), 0.9);
        assert_eq!(a.vibration.get_current_value(), 1.25);
        // suitvolume не менялся — значение прежнее.
        assert_eq!(a.suit_volume.get_current_value(), 0.3);
    }

    #[test]
    fn slider_set_current_value_clamps_like_header() {
        let mut s = CMenuSlider::new();
        s.setup(0.0, 1.0, 0.05);
        s.set_current_value(2.0);
        assert_eq!(s.get_current_value(), 1.0);
        s.set_current_value(-1.0);
        assert_eq!(s.get_current_value(), 0.0);
        s.set_current_value(f32::NAN);
        assert!(s.get_current_value().is_nan());
    }
}
