//! Порт `xash3d/mainui/menus/PlayerSetup.cpp` (515 строк).
//!
//! Реальная логика меню настройки игрока: списки моделей/логотипов
//! (`GetFilesList` + `COM_FileBase` + усечение `Q_strncpy`), цвета логотипов,
//! `UpdateModel`/`UpdateLogo` (пути картинок, `PIC_Load`, `ProcessImage`,
//! cvar'ы), `ApplyColorToLogoPreview`, `WriteNewLogo` (ремап BMP, только
//! `NEW_ENGINE_INTERFACE`), `SetConfig` в исходном порядке записи cvar'ов,
//! `SaveAndPopMenu` с проверкой имени, `_Init` (прямоугольники контролов,
//! флаги `hideModels`/`hideLogos`, `QMF_INACTIVE` при `GFL_NOMODELS`,
//! порядок добавления элементов в framework).
//!
//! Движковые/фреймворковые зависимости (`EngFuncs`, контролы Editable/Field/
//! Slider/CheckBox/SpinControl, `CMenuPlayerModelView`, `CBMP`,
//! `CStringArrayModel`, `GAMEINFO`, `UI_*` отрисовки) сведены в локальные
//! трейты/минимальные типы, помеченные `dedup`: при интеграции их заменят
//! канонические определения соседних батчей. Поведение C++ сохранено,
//! включая краевые случаи (см. комментарии у функций); отступления ради
//! безопасности — в SUMMARY.md (NEEDS).

// ---------------------------------------------------------------- constants

/// ART_BANNER (PlayerSetup.cpp:32).
pub const ART_BANNER: &str = "gfx/shell/head_customize";
/// MAX_PLAYERMODELS (PlayerSetup.cpp:34).
pub const MAX_PLAYERMODELS: usize = 100;
/// CS_SIZE (dedup: Utils.h) — размер строк в моделях списков.
pub const CS_SIZE: usize = 64;
/// UI_MAX_FIELD_LINE (dedup: controls/Field.h).
pub const UI_MAX_FIELD_LINE: usize = 256;
/// GFL_NOMODELS (dedup: common/gameinfo.h:19).
pub const GFL_NOMODELS: i32 = 1 << 0;
/// Gamemode (dedup: Primitive.h:38-43 / common/common.h:292).
pub const GAME_NORMAL: i32 = 0;
pub const GAME_SINGLEPLAYER_ONLY: i32 = 1;
pub const GAME_MULTIPLAYER_ONLY: i32 = 2;
/// QMF_INACTIVE (dedup: Primitive.h:55, BIT(2)).
pub const QMF_INACTIVE: u32 = 1 << 2;
/// PIC_KEEP_8BIT (dedup: engine/menu_int.h:29).
pub const PIC_KEEP_8BIT: u32 = 1 << 3;
/// Имя меню из ADD_MENU (PlayerSetup.cpp:515). Сама регистрация макроса — stub/dedup.
pub const MENU_PLAYERS_SETUP_NAME: &str = "menu_playersetup";

/// g_LogoColors (PlayerSetup.cpp:42-53): имя -> RGB, порядок как в оригинале.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogoColor {
    pub name: &'static str,
    pub r: u8,
    pub g: u8,
    pub b: u8,
}
pub const G_LOGO_COLORS: [LogoColor; 9] = [
    LogoColor { name: "#Valve_Orange", r: 255, g: 120, b: 24 },
    LogoColor { name: "#Valve_Yellow", r: 225, g: 180, b: 24 },
    LogoColor { name: "#Valve_Blue", r: 0, g: 60, b: 255 },
    LogoColor { name: "#Valve_Ltblue", r: 0, g: 167, b: 255 },
    LogoColor { name: "#Valve_Green", r: 0, g: 167, b: 0 },
    LogoColor { name: "#Valve_Red", r: 255, g: 43, b: 0 },
    LogoColor { name: "#Valve_Brown", r: 123, g: 73, b: 0 },
    LogoColor { name: "#Valve_Ltgray", r: 100, g: 100, b: 100 },
    LogoColor { name: "#Valve_Dkgray", r: 36, g: 36, b: 36 },
];

// ------------------------------------------------------------- small helpers (dedup)

/// ASCII `stricmp` (порядок как `strcmp`, регистр a-z->A-Z).
pub fn stricmp(a: &[u8], b: &[u8]) -> i32 {
    let fold = |c: u8| -> i32 {
        let c = c as i32;
        if (b'a' as i32..=b'z' as i32).contains(&c) {
            c - (b'a' as i32 - b'A' as i32)
        } else {
            c
        }
    };
    let mut i = 0usize;
    loop {
        let c1 = fold(if i < a.len() { a[i] } else { 0 });
        let c2 = fold(if i < b.len() { b[i] } else { 0 });
        if c1 != c2 {
            return if c1 < c2 { -1 } else { 1 };
        }
        if c1 == 0 {
            return 0;
        }
        i += 1;
    }
}
/// Case-insensitive равенство (ASCII), аналог `stricmp(x,y)==0`.
pub fn stricmp_eq(a: &[u8], b: &[u8]) -> bool {
    a.eq_ignore_ascii_case(b)
}

fn com_file_base_bytes(input: &[u8]) -> Vec<u8> {
    // COM_FileBase (Utils.cpp:213-247), dedup: каноническая реализация — батч Utils.
    // Пустая строка: в C++ чтение in[-1] (UB), здесь — пустой результат.
    if input.is_empty() {
        return Vec::new();
    }
    let len = input.len() as i64;
    let mut end = len - 1;
    while end != 0 && !matches!(input[end as usize], b'.' | b'/' | b'\\') {
        end -= 1;
    }
    if input[end as usize] != b'.' {
        end = len - 1;
    } else {
        end -= 1;
    }
    let mut start = len - 1;
    while start >= 0 && !matches!(input[start as usize], b'/' | b'\\') {
        start -= 1;
    }
    if start < 0 || !matches!(input[start as usize], b'/' | b'\\') {
        start = 0;
    } else {
        start += 1;
    }
    if end < start {
        return Vec::new();
    }
    input[start as usize..=end as usize].to_vec()
}
/// `COM_FileBase`: имя без пути и расширения.
pub fn com_file_base(input: &str) -> String {
    String::from_utf8_lossy(&com_file_base_bytes(input.as_bytes())).into_owned()
}

/// Усечение до `max` байт (разрез UTF-символа даёт replacement-символ lossy).
pub fn truncate_bytes(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_owned()
    } else {
        String::from_utf8_lossy(&s.as_bytes()[..max]).into_owned()
    }
}
/// `Q_strncpy(dst, src, CS_SIZE)`: максимум CS_SIZE-1 байт + NUL в оригинале.
pub fn truncate_cs(s: &str) -> String {
    truncate_bytes(s, CS_SIZE - 1)
}
/// `snprintf(buf, N, ...)`: максимум N-1 байт.
fn snprintf_buf(s: String, buf_size: usize) -> String {
    truncate_bytes(&s, buf_size.saturating_sub(1))
}

/// `UI::Names::CheckIsNameValid` (Utils.cpp:558-598) — dedup, каноническая
/// реализация живёт в батче Utils. Подстрочные записи — регистрозависимый
/// strstr, остальные — ASCII stricmp; пустое имя невалидно.
pub fn check_is_name_valid(name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    const EXACT: [&str; 5] = ["default", "unnamed", "Player", "<Warrior> Player", "Shinji"];
    const SUBSTR: [&str; 2] = ["CSDuragiCOM", "Nero Claudius"];
    for p in EXACT {
        if stricmp_eq(name.as_bytes(), p.as_bytes()) {
            return false;
        }
    }
    for p in SUBSTR {
        if name.contains(p) {
            return false;
        }
    }
    true
}

// ------------------------------------------------------------- dedup types

/// Минимальный срез `GAMEINFO` (dedup: common/gameinfo.h): только поля,
/// читаемые PlayerSetup.cpp (`gamefolder`, `flags`, `gamemode`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameInfo {
    pub gamefolder: String,
    pub flags: i32,
    pub gamemode: i32,
}

/// Прямоугольник элемента (dedup: BaseItem pos/size).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Rect { x, y, w, h }
    }
}

/// EFocusAnimation (dedup: Primitive.h:87-92).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FocusAnimation {
    #[default]
    NoFocusAnimation = 0,
    HighlightIfFocus = 1,
    PulseIfFocus = 2,
}

/// Цвета отрисовки `CMenuLogoPreview::Draw` (dedup: BaseMenu.h globals).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrawPalette {
    pub prompt_bg: u32,
    pub color_base: u32,
    pub input_text: u32,
    pub input_fg: u32,
}

/// `HIMAGE` (dedup: engine/menu_int.h:23); 0 = нет картинки, как в C++.
pub type HImage = i32;

/// Обёртка над указателем сущности превью (dedup: `cl_entity_t*`).
pub type EntityHandle = i32;

/// Минимальный срез `CMenuPlayerModelView` (dedup: controls/PlayerModelView.h):
/// только поля, трогаемые PlayerSetup.cpp (`hPlayerImage`, `ent`, rect, flags).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayerModelView {
    pub h_player_image: HImage,
    pub ent: Option<EntityHandle>,
    pub rect: Rect,
    pub flags: u32,
}
pub type CMenuPlayerModelView = PlayerModelView;

/// BMP-логотип для `WriteNewLogo` (dedup: `CBMP` из BMPUtils.h).
/// `bitmap_file_size` = `GetBitmapHdr()->fileSize` из оригинала.
pub trait LogoBmp {
    fn remap_logo(&mut self, r: i32, g: i32, b: i32);
    fn bitmap(&self) -> &[u8];
    fn bitmap_file_size(&self) -> u32;
}

/// Локальный заменитель `EngFuncs` (g_engfuncs) для вызовов из PlayerSetup.cpp.
/// dedup при интеграции.
pub trait EngineFuncs {
    /// `GetFilesList(pattern, &numFiles, FALSE)` -> список путей (owned).
    fn get_files_list(&mut self, pattern: &str) -> Vec<String>;
    fn get_cvar_string(&mut self, name: &str) -> String;
    fn get_cvar_float(&mut self, name: &str) -> f32 {
        let _ = name;
        0.0
    }
    fn cvar_set_string(&mut self, name: &str, value: &str);
    fn cvar_set_value(&mut self, name: &str, value: f32);
    /// `PIC_Load(name, flags)`.
    fn pic_load(&mut self, name: &str, flags: u32) -> HImage;
    fn pic_set(&mut self, h: HImage, r: i32, g: i32, b: i32, a: i32);
    fn pic_draw_trans(&mut self, rect: Rect);
    /// `UI_FillRect`.
    fn fill_rect(&mut self, rect: Rect, color: u32);
    /// `UI_DrawString` в режиме, нужном превью логотипа (center + shadow).
    fn draw_string(&mut self, rect: Rect, text: &str, color: u32, centered: bool, shadow: bool);
    /// `UI_DrawRectangle`.
    fn draw_rectangle(&mut self, rect: Rect, color: u32);
    /// `ProcessImage(texnum, gamma, topColor, bottomColor)`.
    fn process_image(&mut self, texnum: HImage, gamma: f32, top_color: i32, bottom_color: i32);
    /// `SetModel(ent, path)`.
    fn set_model(&mut self, ent: EntityHandle, path: &str);
    fn delete_file(&mut self, name: &str) -> bool;
    /// `COM_SaveFile(name, data, len)`.
    fn com_save_file(&mut self, name: &str, data: &[u8]) -> bool;
    /// `CBMP::LoadFile` — существует только при `NEW_ENGINE_INTERFACE`.
    fn load_logo_bmp(&mut self, filename: &str) -> Option<Box<dyn LogoBmp>>;
    /// `L(...)` — локализация. По умолчанию тождество.
    fn localize(&mut self, s: &str) -> String {
        s.to_owned()
    }
    /// `UI_AdvUserOptions_IsAvailable()`. По умолчанию true.
    fn adv_user_options_is_available(&mut self) -> bool {
        true
    }
    /// `UI_AdvUserOptions_Menu()`.
    fn adv_user_options_menu(&mut self) {}
    /// `UI_GameOptions_Menu()`.
    fn game_options_menu(&mut self) {}
    /// `CMenuFramework::SaveAndPopMenu()` (базовый класс) — stub/dedup.
    fn save_and_pop_menu_framework(&mut self) {}
}

// ------------------------------------------------------------- minimal controls (dedup)

/// Минимальный срез `CMenuField` (dedup): буфер + cvar-строка.
/// `LinkCvar`/`WriteCvar` повторяют `CMenuEditable` (CVAR_STRING):
/// загрузка из движка при линке, запись при `WriteCvar`; усечения как
/// `Q_strncpy(..., iMaxLength)` при загрузке и `CS_SIZE` для cvar-строки.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldControl {
    pub buffer: String,
    pub cvar_string: String,
    pub cvar_name: Option<String>,
    pub status_text: String,
    pub max_length: usize,
    pub rect: Rect,
    pub visible: bool,
}
impl Default for FieldControl {
    fn default() -> Self {
        FieldControl {
            buffer: String::new(),
            cvar_string: String::new(),
            cvar_name: None,
            status_text: String::new(),
            max_length: 0,
            rect: Rect::default(),
            visible: true,
        }
    }
}
impl FieldControl {
    pub fn new() -> Self {
        Self::default()
    }
    /// `LinkCvar(name)` (Field.h:39-42) -> загрузка текущего cvar в буфер.
    pub fn link_cvar<E: EngineFuncs>(&mut self, eng: &mut E, name: &str) {
        self.cvar_name = Some(name.to_owned());
        let v = eng.get_cvar_string(name);
        let cap = if self.max_length > 0 {
            self.max_length - 1
        } else {
            UI_MAX_FIELD_LINE - 1
        };
        self.buffer = truncate_bytes(&v, cap);
        self.cvar_string = truncate_cs(&self.buffer);
    }
    /// `WriteCvar()` (Editable.cpp:141-152, CVAR_STRING).
    /// Без линкованного cvar в C++ это `CvarSetString(NULL, ...)`; здесь no-op.
    pub fn write_cvar<E: EngineFuncs>(&mut self, eng: &mut E) {
        if let Some(n) = self.cvar_name.clone() {
            let v = truncate_cs(&self.buffer);
            self.cvar_string = v.clone();
            eng.cvar_set_string(&n, &v);
        }
    }
    /// `SetBuffer` (Field.h:47-52): буфер до UI_MAX_FIELD_LINE-1.
    pub fn set_buffer(&mut self, buffer: &str) {
        self.buffer = truncate_bytes(buffer, UI_MAX_FIELD_LINE - 1);
        self.cvar_string = truncate_cs(&self.buffer);
    }
    /// `GetBuffer()`.
    pub fn get_buffer(&self) -> &str {
        &self.buffer
    }
}
pub type MenuField = FieldControl;

/// Минимальный срез `CMenuSlider` (dedup): Setup/LinkCvar(CVAR_VALUE)/
/// WriteCvar/GetCurrentValue/SetCurrentValue (с клампом как в Slider.h:46-50).
#[derive(Clone, Debug, PartialEq)]
pub struct SliderControl {
    pub name: String,
    pub status_text: String,
    pub cvar_name: Option<String>,
    pub min_value: f32,
    pub max_value: f32,
    pub range: f32,
    pub current_value: f32,
    pub rect: Rect,
    pub flags: u32,
}
impl Default for SliderControl {
    fn default() -> Self {
        SliderControl {
            name: String::new(),
            status_text: String::new(),
            cvar_name: None,
            min_value: 0.0,
            max_value: 0.0,
            range: 0.0,
            current_value: 0.0,
            rect: Rect::default(),
            flags: 0,
        }
    }
}
impl SliderControl {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_name_and_status(&mut self, name: String, status: String) {
        self.name = name;
        self.status_text = status;
    }
    /// `Setup(min, max, range)` (Slider.h:40-45).
    pub fn setup(&mut self, min_value: f32, max_value: f32, range: f32) {
        self.min_value = min_value;
        self.max_value = max_value;
        self.range = range;
    }
    /// `LinkCvar(name)` -> `UpdateEditable`: текущее значение из cvar без клампа.
    pub fn link_cvar<E: EngineFuncs>(&mut self, eng: &mut E, name: &str) {
        self.cvar_name = Some(name.to_owned());
        self.current_value = eng.get_cvar_float(name);
    }
    pub fn write_cvar<E: EngineFuncs>(&mut self, eng: &mut E) {
        if let Some(n) = self.cvar_name.clone() {
            eng.cvar_set_value(&n, self.current_value);
        }
    }
    /// `SetCurrentValue` (Slider.h:46-50): кламп в [min, max].
    pub fn set_current_value(&mut self, v: f32) {
        self.current_value = if v > self.max_value {
            self.max_value
        } else if v < self.min_value {
            self.min_value
        } else {
            v
        };
    }
    pub fn get_current_value(&self) -> f32 {
        self.current_value
    }
}
pub type MenuSlider = SliderControl;

/// Минимальный срез `CMenuCheckBox` (dedup): LinkCvar(CVAR_VALUE),
/// `UpdateEditable`: `bChecked = !!GetCvarFloat`; запись — 1.0/0.0.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheckBoxControl {
    pub name: String,
    pub status_text: String,
    pub cvar_name: Option<String>,
    pub checked: bool,
    pub rect: Rect,
    pub flags: u32,
}
impl CheckBoxControl {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_name_and_status(&mut self, name: String, status: String) {
        self.name = name;
        self.status_text = status;
    }
    pub fn link_cvar<E: EngineFuncs>(&mut self, eng: &mut E, name: &str) {
        self.cvar_name = Some(name.to_owned());
        self.checked = eng.get_cvar_float(name) != 0.0;
    }
    pub fn write_cvar<E: EngineFuncs>(&mut self, eng: &mut E) {
        if let Some(n) = self.cvar_name.clone() {
            eng.cvar_set_value(&n, if self.checked { 1.0 } else { 0.0 });
        }
    }
    pub fn set_checked(&mut self, checked: bool) {
        self.checked = checked;
    }
}
pub type MenuCheckBox = CheckBoxControl;

/// Минимальный срез `CMenuSpinControl` (dedup) для модельных списков и цветов:
/// `Setup(model)` (min=0, max=rows-1, range=1), `Setup(min,max,range)`,
/// `LinkCvar(name, CVAR_STRING)`, `GetCurrentString` (None без модели;
/// `""` при индексе вне списка — как `CStringArrayModel::GetText`, который
/// для line<0 и line>count печатает предупреждение и возвращает `""`, а для
/// line==count в C++ читает нулевую/устаревшую строку за count — здесь `""`),
/// `SetCurrentValue(string)` (поиск точного `strcmp`; не найдено -> cur=-1,
/// display и cvar-строка = вход), `ForceDisplayString`, `WriteCvar`.
/// Снапшот строк вместо указателя на модель — расхождение видно при
/// последующих `Update()` списков (см. NEEDS).
#[derive(Clone, Debug, PartialEq)]
pub struct SpinControl {
    pub cvar_name: Option<String>,
    pub cvar_is_string: bool,
    pub rows: Option<Vec<String>>,
    pub min_value: f32,
    pub max_value: f32,
    pub range: f32,
    pub current_value: f32,
    pub display: String,
    pub cvar_string: String,
    pub rect: Rect,
    pub visible: bool,
    pub flags: u32,
}
impl Default for SpinControl {
    fn default() -> Self {
        SpinControl {
            cvar_name: None,
            cvar_is_string: true,
            rows: None,
            min_value: 0.0,
            max_value: 0.0,
            range: 0.0,
            current_value: 0.0,
            display: String::new(),
            cvar_string: String::new(),
            rect: Rect::default(),
            visible: true,
            flags: 0,
        }
    }
}
impl SpinControl {
    pub fn new() -> Self {
        Self::default()
    }
    /// `Setup(CMenuBaseArrayModel*)` (SpinControl.cpp:297-303).
    pub fn setup_model(&mut self, rows: &[String]) {
        self.rows = Some(rows.to_vec());
        self.min_value = 0.0;
        self.max_value = if rows.is_empty() {
            -1.0
        } else {
            (rows.len() - 1) as f32
        };
        self.range = 1.0;
    }
    /// `Setup(float, float, float)` (SpinControl.cpp:290-295).
    pub fn setup_range(&mut self, min_value: f32, max_value: f32, range: f32) {
        self.min_value = min_value;
        self.max_value = max_value;
        self.range = range;
    }
    /// `GetCurrentString()` (SpinControl.h:46): None <=> модели нет.
    pub fn get_current_string(&self) -> Option<&str> {
        let rows = self.rows.as_ref()?;
        let idx = self.current_value as i32;
        if idx < 0 || idx as usize >= rows.len() {
            Some("")
        } else {
            Some(&rows[idx as usize])
        }
    }
    pub fn get_current_value(&self) -> f32 {
        self.current_value
    }
    /// `ForceDisplayString` (SpinControl.cpp:366-369): только display, CS_SIZE.
    pub fn force_display_string(&mut self, display: &str) {
        self.display = truncate_cs(display);
    }
    /// `SetCurrentValue(const char*)` (SpinControl.cpp:311-336), без движка:
    /// `SetCvarString` внутреннего Editable — только cvar_string/display.
    pub fn set_current_value_str(&mut self, string_value: &str) {
        let mut found: Option<usize> = None;
        if let Some(rows) = self.rows.as_ref() {
            for (i, row) in rows.iter().enumerate() {
                if row == string_value {
                    found = Some(i);
                    break;
                }
            }
        }
        match found {
            Some(i) => {
                self.current_value = i as f32;
                let s = truncate_cs(string_value);
                self.cvar_string = s.clone();
                self.display = s;
            }
            None => {
                self.current_value = -1.0;
                let s = truncate_cs(string_value);
                self.cvar_string = s.clone();
                self.display = s;
            }
        }
    }
    /// Выбор индекса + синхронизация как `Display()` (SpinControl.cpp:343-364):
    /// для CVAR_STRING cvar-строка = текущая строка списка (или `""` вне списка).
    pub fn set_current_index(&mut self, idx: i32) {
        self.current_value = idx as f32;
        match self.get_current_string().map(|s| s.to_owned()) {
            Some(s) => {
                if self.cvar_is_string {
                    self.cvar_string = truncate_cs(&s);
                }
                self.display = truncate_cs(&s);
            }
            None => {
                // Display() без модели форматирует число; precision здесь не важна
                // для PlayerSetup (числовых спинов нет) — упрощённый вариант.
                self.display = format!("{}", idx);
            }
        }
    }
    /// `LinkCvar(name, CVAR_STRING)` -> загрузка значения cvar в спин.
    pub fn link_cvar_string<E: EngineFuncs>(&mut self, eng: &mut E, name: &str) {
        self.cvar_name = Some(name.to_owned());
        self.cvar_is_string = true;
        let v = eng.get_cvar_string(name);
        self.set_current_value_str(&v);
    }
    /// `WriteCvar()` (Editable.cpp:141-152).
    pub fn write_cvar<E: EngineFuncs>(&mut self, eng: &mut E) {
        if let Some(n) = self.cvar_name.clone() {
            if self.cvar_is_string {
                eng.cvar_set_string(&n, &self.cvar_string);
            } else {
                eng.cvar_set_value(&n, self.current_value);
            }
        }
    }
}
pub type MenuSpinControl = SpinControl;

/// Минимальный срез `CMenuYesNoMessageBox` (dedup): текст + показ.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct YesNoMessageBox {
    pub message: String,
    pub shown: bool,
}
impl YesNoMessageBox {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_message(&mut self, message: String) {
        self.message = message;
    }
    pub fn show(&mut self) {
        self.shown = true;
    }
}
pub type MenuYesNoMessageBox = YesNoMessageBox;

// ------------------------------------------------------------- list models

/// `CModelListModel` (PlayerSetup.cpp:71-79,145-171): строки моделей игрока,
/// максимум MAX_PLAYERMODELS, каждая усечена до CS_SIZE-1 (`Q_strncpy`).
/// В C++ при >100 файлов — переполнение массива (UB); здесь список обрезан.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModelListModel {
    pub rows: Vec<String>,
}
impl ModelListModel {
    pub fn new() -> Self {
        Self::default()
    }
    /// `GetRows()`.
    pub fn get_rows(&self) -> usize {
        self.rows.len()
    }
    /// `Update()` (PlayerSetup.cpp:145-171): `GetFilesList("models/player/*")`,
    /// для каждого файла `COM_FileBase` + `Q_strncpy` в свою строку.
    pub fn update<E: EngineFuncs>(&mut self, eng: &mut E) {
        self.rows.clear();
        let filenames = eng.get_files_list("models/player/*");
        for f in &filenames {
            if self.rows.len() >= MAX_PLAYERMODELS {
                break;
            }
            let base = com_file_base(f);
            self.rows.push(truncate_cs(&base));
        }
    }
}
pub type CModelListModel = ModelListModel;

/// `CLogosListModel` (PlayerSetup.cpp:81-89,179-209): как модели, но
/// `GetFilesList("logos/*.bmp")`, пустой список файлов -> пустой модель,
/// `remapped` (без учёта регистра) пропускается и не занимает слот.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogosListModel {
    pub rows: Vec<String>,
}
impl LogosListModel {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn get_rows(&self) -> usize {
        self.rows.len()
    }
    /// `Update()` (PlayerSetup.cpp:179-209).
    pub fn update<E: EngineFuncs>(&mut self, eng: &mut E) {
        self.rows.clear();
        let filenames = eng.get_files_list("logos/*.bmp");
        if filenames.is_empty() {
            return;
        }
        for f in &filenames {
            // Q_strncpy(logoFileName, f, CS_SIZE), затем COM_FileBase в строку модели.
            let tmp = truncate_cs(f);
            let base = truncate_cs(&com_file_base(&tmp));
            if stricmp_eq(base.as_bytes(), b"remapped") {
                continue;
            }
            if self.rows.len() >= MAX_PLAYERMODELS {
                break;
            }
            self.rows.push(base);
        }
    }
}
pub type CLogosListModel = LogosListModel;

/// Элементы меню в порядке `AddItem`/`AddButton` из `_Init`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    Background,
    Banner,
    DoneButton,
    GameOptionsButton,
    AdvOptionsButton,
    Name,
    Logo,
    LogoColor,
    LogoImage,
    TopColor,
    BottomColor,
    ShowModels,
    HiModels,
    Model,
    View,
}

/// Превью логотипа: `CMenuPlayerSetup::CMenuLogoPreview` (PlayerSetup.cpp:101-138).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogoPreview {
    pub r: i32,
    pub g: i32,
    pub b: i32,
    pub h_image: HImage,
    pub rect: Rect,
    pub focus_animation: FocusAnimation,
    pub is_current_selected: bool,
}
impl Default for LogoPreview {
    fn default() -> Self {
        LogoPreview {
            r: 0,
            g: 0,
            b: 0,
            h_image: 0,
            rect: Rect::default(),
            focus_animation: FocusAnimation::NoFocusAnimation,
            is_current_selected: false,
        }
    }
}
impl LogoPreview {
    pub fn new() -> Self {
        Self::default()
    }
    /// `Draw()` (PlayerSetup.cpp:117-138): без картинки — фон + "No logo"
    /// по центру с тенью; с картинкой — `PIC_Set(h,r,g,b,255)` + прозрачная
    /// отрисовка. Рамка: input-text цвет при `QM_HIGHLIGHTIFFOCUS` и фокусе,
    /// иначе input-fg.
    pub fn draw<E: EngineFuncs>(&self, eng: &mut E, palette: &DrawPalette) {
        if self.h_image == 0 {
            eng.fill_rect(self.rect, palette.prompt_bg);
            let text = eng.localize("No logo");
            eng.draw_string(self.rect, &text, palette.color_base, true, true);
        } else {
            eng.pic_set(self.h_image, self.r, self.g, self.b, 255);
            eng.pic_draw_trans(self.rect);
        }
        let border = if self.focus_animation == FocusAnimation::HighlightIfFocus
            && self.is_current_selected
        {
            palette.input_text
        } else {
            palette.input_fg
        };
        eng.draw_rectangle(self.rect, border);
    }
}
pub type MenuLogoPreview = LogoPreview;

/// Опции инициализации, в C++ — compile-time `#ifdef` и глобальное
/// `UI_OUTLINE_WIDTH` (`uiStatic.outlineWidth`, базовое значение 4,
/// масштабируется при VidInit — здесь передаётся готовое).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InitOptions {
    /// `NEW_ENGINE_INTERFACE`: без него `hideLogos=true`, `WriteNewLogo` — no-op.
    pub new_engine_interface: bool,
    /// Флаг `PIC_Load` превью модели: в этом дереве `PIC_KEEP_SOURCE` нигде
    /// не определён, поэтому всегда `PIC_KEEP_8BIT` (PlayerSetup.cpp:253-257).
    pub pic_player_image_flags: u32,
    /// `UI_OUTLINE_WIDTH` на момент `_Init`.
    pub outline_width: i32,
}
impl Default for InitOptions {
    fn default() -> Self {
        InitOptions {
            new_engine_interface: true,
            pic_player_image_flags: PIC_KEEP_8BIT,
            outline_width: 4,
        }
    }
}

/// Результат `SaveAndPopMenu`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveResult {
    /// Имя невалидно: показан msgBox, cvar'ы не писались, меню не закрыто.
    InvalidNameMessageShown,
    /// `SetConfig()` выполнен, дальше базовый `SaveAndPopMenu` фреймворка.
    SavedAndPopped,
}

// ------------------------------------------------------------- the menu

/// `CMenuPlayerSetup` (PlayerSetup.cpp:55-115). В C++ — глобальный
/// `uiPlayerSetup`; здесь экземпляр владеет вызывающий код (см. NEEDS).
#[derive(Clone, Debug)]
pub struct MenuPlayerSetup {
    pub models_model: ModelListModel,
    pub logos_model: LogosListModel,
    /// Строки цветов логотипа (`CStringArrayModel colors` из `_Init`,
    /// локализованные имена g_LogoColors). В C++ — static в `_Init`.
    pub logo_colors_model: Vec<String>,
    pub view: PlayerModelView,
    pub show_models: CheckBoxControl,
    pub hi_models: CheckBoxControl,
    pub top_color: SliderControl,
    pub bottom_color: SliderControl,
    pub name: FieldControl,
    pub model: SpinControl,
    pub logo_image: LogoPreview,
    pub logo: SpinControl,
    pub logo_color: SpinControl,
    pub msg_box: YesNoMessageBox,
    pub hide_models: bool,
    pub hide_logos: bool,
    /// `NEW_ENGINE_INTERFACE` сборки (задаётся в `init`).
    pub new_engine_interface: bool,
    /// Флаг загрузки превью модели (см. InitOptions).
    pub pic_player_image_flags: u32,
    /// `banner.SetPicture(ART_BANNER)`.
    pub banner_picture: String,
    /// Порядок добавления в framework (`AddItem`/`AddButton`).
    pub items: Vec<ItemKind>,
    /// `m_iBtnsNum` фреймворка на момент `_Init` (Done/GameOpt/AdvOpt = 3).
    pub buttons_num: i32,
    /// `gameOpt->SetGrayed(!UI_AdvUserOptions_IsAvailable())`.
    pub game_options_grayed: bool,
    /// `Show()`/`SaveAndPopMenu()` фреймворка (stub-часть, dedup).
    pub shown: bool,
}
pub type CMenuPlayerSetup = MenuPlayerSetup;

impl MenuPlayerSetup {
    pub fn new() -> Self {
        MenuPlayerSetup {
            models_model: ModelListModel::default(),
            logos_model: LogosListModel::default(),
            logo_colors_model: Vec::new(),
            view: PlayerModelView::default(),
            show_models: CheckBoxControl::default(),
            hi_models: CheckBoxControl::default(),
            top_color: SliderControl::default(),
            bottom_color: SliderControl::default(),
            name: FieldControl::default(),
            model: SpinControl::default(),
            logo_image: LogoPreview::default(),
            logo: SpinControl::default(),
            logo_color: SpinControl::default(),
            msg_box: YesNoMessageBox::default(),
            hide_models: false,
            hide_logos: false,
            new_engine_interface: true,
            pic_player_image_flags: PIC_KEEP_8BIT,
            banner_picture: String::new(),
            items: Vec::new(),
            buttons_num: 0,
            game_options_grayed: false,
            shown: false,
        }
    }

    /// `SetConfig()` (PlayerSetup.cpp:216-225) — порядок как в оригинале,
    /// `WriteNewLogo()` в конце.
    pub fn set_config<E: EngineFuncs>(&mut self, eng: &mut E) {
        self.name.write_cvar(eng);
        self.model.write_cvar(eng);
        self.top_color.write_cvar(eng);
        self.bottom_color.write_cvar(eng);
        self.hi_models.write_cvar(eng);
        self.show_models.write_cvar(eng);
        self.write_new_logo(eng);
    }

    /// `SaveAndPopMenu()` (PlayerSetup.cpp:227-237): невалидное имя ->
    /// `msgBox.Show()` и выход; иначе `SetConfig` + базовый pop фреймворка.
    pub fn save_and_pop_menu<E: EngineFuncs>(&mut self, eng: &mut E) -> SaveResult {
        if !check_is_name_valid(self.name.get_buffer()) {
            self.msg_box.show();
            return SaveResult::InvalidNameMessageShown;
        }
        self.set_config(eng);
        eng.save_and_pop_menu_framework();
        self.shown = false;
        SaveResult::SavedAndPopped
    }

    /// `UpdateModel()` (PlayerSetup.cpp:239-266).
    /// Нет модели у спина (`GetCurrentString()==NULL`) -> только
    /// `ForceDisplayString(GetCvarString("model"))`. Пустая строка `""`
    /// (модель есть, индекс вне списка) идёт дальше по оригиналу:
    /// `models/player//.bmp`, cvar `model=""`, путь `models/player//.mdl`.
    pub fn update_model<E: EngineFuncs>(&mut self, eng: &mut E) {
        let mdl = self.model.get_current_string().map(|s| s.to_owned());
        let Some(mdl) = mdl else {
            let cur = eng.get_cvar_string("model");
            self.model.force_display_string(&cur);
            return;
        };
        let image = snprintf_buf(format!("models/player/{}/{}.bmp", mdl, mdl), 256);
        self.view.h_player_image = eng.pic_load(&image, self.pic_player_image_flags);
        self.apply_color_to_image_preview(eng);
        eng.cvar_set_string("model", &mdl);
        let path = if mdl == "player" {
            "models/player.mdl".to_owned()
        } else {
            snprintf_buf(format!("models/player/{}/{}.mdl", mdl, mdl), 256)
        };
        if let Some(ent) = self.view.ent {
            eng.set_model(ent, &path);
        }
    }

    /// `UpdateLogo()` (PlayerSetup.cpp:268-284): нет строки или пустая ->
    /// выход; иначе загрузка `logos/<mdl>.bmp`, цвет превью, cvar'ы
    /// `cl_logofile` и запись `cl_logocolor`.
    pub fn update_logo<E: EngineFuncs>(&mut self, eng: &mut E) {
        let mdl = self.logo.get_current_string().map(|s| s.to_owned());
        let Some(mdl) = mdl else { return };
        if mdl.is_empty() {
            return;
        }
        let image = snprintf_buf(format!("logos/{}.bmp", mdl), 256);
        self.logo_image.h_image = eng.pic_load(&image, 0);
        self.apply_color_to_logo_preview(eng);
        eng.cvar_set_string("cl_logofile", &mdl);
        self.logo_color.write_cvar(eng);
    }

    /// `ApplyColorToImagePreview()` (PlayerSetup.cpp:286-290):
    /// `ProcessImage(hPlayerImage, -1, (int)top, (int)bottom)`.
    pub fn apply_color_to_image_preview<E: EngineFuncs>(&self, eng: &mut E) {
        eng.process_image(
            self.view.h_player_image,
            -1.0,
            self.top_color.get_current_value() as i32,
            self.bottom_color.get_current_value() as i32,
        );
    }

    /// `ApplyColorToLogoPreview()` (PlayerSetup.cpp:292-310): первое
    /// case-insensitive совпадение текущей строки цвета с локализованным
    /// именем из `g_LogoColors`; нет совпадения или строки нет -> белый.
    pub fn apply_color_to_logo_preview<E: EngineFuncs>(&mut self, eng: &mut E) {
        let cur = self.logo_color.get_current_string().map(|s| s.to_owned());
        if let Some(cur) = cur {
            for c in G_LOGO_COLORS.iter() {
                let localized = eng.localize(c.name);
                if stricmp_eq(cur.as_bytes(), localized.as_bytes()) {
                    self.logo_image.r = c.r as i32;
                    self.logo_image.g = c.g as i32;
                    self.logo_image.b = c.b as i32;
                    return;
                }
            }
        }
        self.logo_image.r = 255;
        self.logo_image.g = 255;
        self.logo_image.b = 255;
    }

    /// `WriteNewLogo()` (PlayerSetup.cpp:312-337), только ветка
    /// `NEW_ENGINE_INTERFACE`. Возвращает true, если `logos/remapped.bmp`
    /// сохранён (в C++ это void; расширение для тестов/вызывающих).
    /// Нет текущей строки логотипа: в C++ `snprintf("%s", NULL)` — UB
    /// (glibc печатает `(null)` и загрузка всё равно падает); здесь ранний
    /// выход с тем же итогом. Длина записи — `fileSize` из хидера BMP,
    /// обрезанная под фактические байты (в C++ без проверки размера).
    pub fn write_new_logo<E: EngineFuncs>(&mut self, eng: &mut E) -> bool {
        if !self.new_engine_interface {
            return false;
        }
        let cur = self.logo.get_current_string().map(|s| s.to_owned());
        let Some(cur) = cur else { return false };
        let filename = snprintf_buf(format!("logos/{}.bmp", cur), 1024);
        let Some(mut bmp) = eng.load_logo_bmp(&filename) else {
            return false;
        };
        self.logo.write_cvar(eng);
        self.logo_color.write_cvar(eng);
        bmp.remap_logo(self.logo_image.r, self.logo_image.g, self.logo_image.b);
        eng.delete_file("custom.hpk");
        eng.delete_file("logos/remapped.bmp");
        let size = bmp.bitmap_file_size() as usize;
        let n = size.min(bmp.bitmap().len());
        let data: Vec<u8> = bmp.bitmap()[..n].to_vec();
        eng.com_save_file("logos/remapped.bmp", &data)
    }

    /// Обработчик кнопки "Game options" (PlayerSetup.cpp:424-428):
    /// `SetConfig()` + `UI_AdvUserOptions_Menu()`.
    pub fn on_game_options_pressed<E: EngineFuncs>(&mut self, eng: &mut E) {
        self.set_config(eng);
        eng.adv_user_options_menu();
    }

    /// `Show()` фреймворка (stub/dedup).
    pub fn show(&mut self) {
        self.shown = true;
    }

    /// `Reload()` (PlayerSetup.cpp:487-491): сначала логотип, потом модель.
    pub fn reload<E: EngineFuncs>(&mut self, eng: &mut E) {
        if !self.hide_logos {
            self.update_logo(eng);
        }
        if !self.hide_models {
            self.update_model(eng);
        }
    }

    /// `_Init()` (PlayerSetup.cpp:344-485) — вся раскладка и порядок
    /// добавления элементов один в один (см. комментарии по местам).
    pub fn init<E: EngineFuncs>(
        &mut self,
        eng: &mut E,
        gameinfo: &GameInfo,
        opts: &InitOptions,
    ) {
        self.new_engine_interface = opts.new_engine_interface;
        self.pic_player_image_flags = opts.pic_player_image_flags;
        self.items.clear();
        self.buttons_num = 0;

        let mut add_flags: u32 = 0;
        self.hide_models = false;
        self.hide_logos = false;

        // disable playermodel preview for HLRally to prevent crash
        if stricmp_eq(gameinfo.gamefolder.as_bytes(), b"hlrally") {
            self.hide_models = true;
        }

        // old engine cannot support logo customization, just don't add them
        if !opts.new_engine_interface {
            self.hide_logos = true;
        }

        if gameinfo.flags & GFL_NOMODELS != 0 {
            add_flags |= QMF_INACTIVE;
        }

        self.banner_picture = ART_BANNER.to_owned();

        self.name.status_text = eng.localize("Enter your multiplayer display name");
        self.name.max_length = 32;
        self.name.link_cvar(eng, "name");
        self.name.rect = Rect::new(320, 260, 256, 36);

        self.models_model.update(eng);
        if self.models_model.get_rows() == 0 {
            self.model.visible = false;
            self.hide_models = true;
        } else {
            let rows = self.models_model.rows.clone();
            self.model.setup_model(&rows);
            self.model.link_cvar_string(eng, "model");
            self.model.rect = Rect::new(660, 580 + opts.outline_width, 260, 32);
        }

        self.top_color.flags |= add_flags;
        self.top_color.set_name_and_status(
            eng.localize("GameUI_PrimaryColor"),
            eng.localize("Set a player model top color"),
        );
        self.top_color.setup(0.0, 255.0, 1.0);
        self.top_color.link_cvar(eng, "topcolor");
        self.top_color.rect = Rect::new(340, 520, 300, self.top_color.rect.h);

        self.bottom_color.flags |= add_flags;
        self.bottom_color.set_name_and_status(
            eng.localize("GameUI_SecondaryColor"),
            eng.localize("Set a player model bottom color"),
        );
        self.bottom_color.setup(0.0, 255.0, 1.0);
        self.bottom_color.link_cvar(eng, "bottomcolor");
        self.bottom_color.rect = Rect::new(340, 590, 300, self.bottom_color.rect.h);

        self.show_models.flags |= add_flags;
        self.show_models.set_name_and_status(
            eng.localize("Show 3D preview"),
            eng.localize("Show 3D player models instead of preview thumbnails"),
        );
        self.show_models.link_cvar(eng, "ui_showmodels");
        self.show_models.rect = Rect::new(340, 380, self.show_models.rect.w, self.show_models.rect.h);

        self.hi_models.flags |= add_flags;
        self.hi_models.set_name_and_status(
            eng.localize("GameUI_HighModels"),
            eng.localize("Show HD models in multiplayer"),
        );
        self.hi_models.link_cvar(eng, "cl_himodels");
        self.hi_models.rect = Rect::new(340, 430, self.hi_models.rect.w, self.hi_models.rect.h);

        self.view.flags |= add_flags;
        self.view.rect = Rect::new(660, 260, 260, 320);

        self.msg_box
            .set_message(eng.localize("Please, choose another player name"));

        self.items.push(ItemKind::Background);
        self.items.push(ItemKind::Banner);

        self.items.push(ItemKind::DoneButton);
        self.buttons_num += 1;
        self.items.push(ItemKind::GameOptionsButton);
        self.buttons_num += 1;
        let adv_available = eng.adv_user_options_is_available();
        self.items.push(ItemKind::AdvOptionsButton);
        self.buttons_num += 1;
        self.game_options_grayed = !adv_available;

        if !self.hide_logos {
            self.logos_model.update(eng);
            if self.logos_model.get_rows() == 0 {
                // don't add to framework
                self.hide_logos = true;
            } else {
                self.logo_colors_model = G_LOGO_COLORS
                    .iter()
                    .map(|c| eng.localize(c.name))
                    .collect();
                self.logo_image.rect = Rect::new(
                    72,
                    230 + self.buttons_num * 50 + 10,
                    200,
                    200,
                );
                let logo_rows = self.logos_model.rows.clone();
                self.logo.setup_model(&logo_rows);
                self.logo.link_cvar_string(eng, "cl_logofile");
                let ly = self.logo_image.rect.y;
                let lh = self.logo_image.rect.h;
                self.logo.rect = Rect::new(72, ly + lh + opts.outline_width, 200, 32);

                let color_rows = self.logo_colors_model.clone();
                self.logo_color.setup_model(&color_rows);
                self.logo_color.link_cvar_string(eng, "cl_logocolor");
                let cy = self.logo.rect.y;
                let ch = self.logo.rect.h;
                self.logo_color.rect = Rect::new(72, cy + ch + opts.outline_width, 200, 32);
            }
        }

        self.items.push(ItemKind::Name);
        if !self.hide_logos {
            self.update_logo(eng);
            self.items.push(ItemKind::Logo);
            self.items.push(ItemKind::LogoColor);
            self.items.push(ItemKind::LogoImage);
        }

        if gameinfo.flags & GFL_NOMODELS == 0 {
            self.items.push(ItemKind::TopColor);
            self.items.push(ItemKind::BottomColor);
            self.items.push(ItemKind::ShowModels);
            self.items.push(ItemKind::HiModels);
            self.items.push(ItemKind::Model);
            // disable playermodel preview for HLRally to prevent crash
            if !self.hide_models {
                self.items.push(ItemKind::View);
            }
        }
    }
}
impl Default for MenuPlayerSetup {
    // Примечание: derive выше не используется для new_engine_interface —
    // Default здесь обязан совпадать с new() (современная сборка).
    fn default() -> Self {
        Self::new()
    }
}

/// `UI_PlayerSetup_Precache()` (PlayerSetup.cpp:498-501): `PIC_Load(ART_BANNER)`.
pub fn ui_player_setup_precache<E: EngineFuncs>(eng: &mut E) -> HImage {
    eng.pic_load(ART_BANNER, 0)
}

/// `UI_PlayerSetup_Menu()` (PlayerSetup.cpp:508-514): в SINGLEPLAYER_ONLY
/// не показываться; иначе `uiPlayerSetup.Show()`. Возвращает, показан ли false
/// только для гейта (в C++ void).
pub fn ui_player_setup_menu(menu: &mut MenuPlayerSetup, gameinfo: &GameInfo) -> bool {
    if gameinfo.gamemode == GAME_SINGLEPLAYER_ONLY {
        return false;
    }
    menu.show();
    true
}

// --------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    struct MockBmp {
        data: Vec<u8>,
        file_size: u32,
        remaps: Rc<RefCell<Vec<(i32, i32, i32)>>>,
    }
    impl LogoBmp for MockBmp {
        fn remap_logo(&mut self, r: i32, g: i32, b: i32) {
            self.remaps.borrow_mut().push((r, g, b));
            if !self.data.is_empty() {
                self.data[0] = r as u8;
            }
            if self.data.len() > 1 {
                self.data[1] = g as u8;
            }
            if self.data.len() > 2 {
                self.data[2] = b as u8;
            }
        }
        fn bitmap(&self) -> &[u8] {
            &self.data
        }
        fn bitmap_file_size(&self) -> u32 {
            self.file_size
        }
    }

    struct MockEngine {
        model_files: Vec<String>,
        logo_files: Vec<String>,
        strs: Vec<(String, String)>,
        floats: Vec<(String, f32)>,
        log: Vec<String>,
        next_pic: HImage,
        processed: Vec<(HImage, f32, i32, i32)>,
        set_models: Vec<(EntityHandle, String)>,
        deletes: Vec<String>,
        saves: Vec<(String, Vec<u8>)>,
        bmp_data: Option<Vec<u8>>,
        bmp_file_size: u32,
        bmp_remaps: Rc<RefCell<Vec<(i32, i32, i32)>>>,
        adv_available: bool,
        framework_pops: i32,
    }
    impl MockEngine {
        fn base() -> Self {
            MockEngine {
                model_files: vec![
                    "models/player/gordon/gordon.mdl".to_owned(),
                    "models/player/barney/barney.mdl".to_owned(),
                ],
                logo_files: vec![
                    "logos/cool.bmp".to_owned(),
                    "logos/remapped.bmp".to_owned(),
                ],
                strs: Vec::new(),
                floats: Vec::new(),
                log: Vec::new(),
                next_pic: 9,
                processed: Vec::new(),
                set_models: Vec::new(),
                deletes: Vec::new(),
                saves: Vec::new(),
                bmp_data: None,
                bmp_file_size: 0,
                bmp_remaps: Rc::new(RefCell::new(Vec::new())),
                adv_available: true,
                framework_pops: 0,
            }
        }
        fn put_str(&mut self, name: &str, value: &str) {
            self.strs.push((name.to_owned(), value.to_owned()));
        }
        fn put_float(&mut self, name: &str, value: f32) {
            self.floats.push((name.to_owned(), value));
        }
        fn find_log(&self, needle: &str) -> Option<usize> {
            self.log.iter().position(|l| l.contains(needle))
        }
        /// Стандартные cvar'ы, нужные для init.
        fn seed_cvars(&mut self) {
            self.put_str("name", "Gordon");
            self.put_str("model", "gordon");
            self.put_str("cl_logofile", "cool");
            self.put_str("cl_logocolor", "#Valve_Green");
            self.put_float("topcolor", 30.0);
            self.put_float("bottomcolor", 40.0);
            self.put_float("ui_showmodels", 1.0);
            self.put_float("cl_himodels", 0.0);
        }
    }
    impl EngineFuncs for MockEngine {
        fn get_files_list(&mut self, pattern: &str) -> Vec<String> {
            self.log.push(format!("files:{}", pattern));
            match pattern {
                "models/player/*" => self.model_files.clone(),
                "logos/*.bmp" => self.logo_files.clone(),
                _ => Vec::new(),
            }
        }
        fn get_cvar_string(&mut self, name: &str) -> String {
            self.log.push(format!("get_str:{}", name));
            self.strs
                .iter()
                .rev()
                .find(|(n, _)| n == name)
                .map(|(_, v)| v.clone())
                .unwrap_or_default()
        }
        fn get_cvar_float(&mut self, name: &str) -> f32 {
            self.log.push(format!("get_val:{}", name));
            self.floats
                .iter()
                .rev()
                .find(|(n, _)| n == name)
                .map(|(_, v)| *v)
                .unwrap_or(0.0)
        }
        fn cvar_set_string(&mut self, name: &str, value: &str) {
            self.log.push(format!("set_str:{}={}", name, value));
            self.strs.push((name.to_owned(), value.to_owned()));
        }
        fn cvar_set_value(&mut self, name: &str, value: f32) {
            self.log.push(format!("set_val:{}={}", name, value));
            self.floats.push((name.to_owned(), value));
        }
        fn pic_load(&mut self, name: &str, flags: u32) -> HImage {
            self.log.push(format!("pic_load:{}@{}", name, flags));
            self.next_pic += 1;
            self.next_pic
        }
        fn pic_set(&mut self, h: HImage, r: i32, g: i32, b: i32, a: i32) {
            self.log.push(format!("pic_set:{}:{},{},{},{}", h, r, g, b, a));
        }
        fn pic_draw_trans(&mut self, rect: Rect) {
            self.log.push(format!(
                "pic_draw_trans:{},{},{},{}",
                rect.x, rect.y, rect.w, rect.h
            ));
        }
        fn fill_rect(&mut self, rect: Rect, color: u32) {
            self.log.push(format!(
                "fill_rect:{},{},{},{}:#{:08x}",
                rect.x, rect.y, rect.w, rect.h, color
            ));
        }
        fn draw_string(
            &mut self,
            rect: Rect,
            text: &str,
            color: u32,
            centered: bool,
            shadow: bool,
        ) {
            self.log.push(format!(
                "draw_string:{}:{}:#{:08x}:center={}:shadow={}",
                rect.x, text, color, centered, shadow
            ));
        }
        fn draw_rectangle(&mut self, rect: Rect, color: u32) {
            self.log.push(format!(
                "draw_rect:{},{},{},{}:#{:08x}",
                rect.x, rect.y, rect.w, rect.h, color
            ));
        }
        fn process_image(&mut self, texnum: HImage, gamma: f32, top: i32, bottom: i32) {
            self.log
                .push(format!("process_image:{}:{}:{}:{}", texnum, gamma, top, bottom));
            self.processed.push((texnum, gamma, top, bottom));
        }
        fn set_model(&mut self, ent: EntityHandle, path: &str) {
            self.log.push(format!("set_model:{}:{}", ent, path));
            self.set_models.push((ent, path.to_owned()));
        }
        fn delete_file(&mut self, name: &str) -> bool {
            self.log.push(format!("delete:{}", name));
            self.deletes.push(name.to_owned());
            true
        }
        fn com_save_file(&mut self, name: &str, data: &[u8]) -> bool {
            self.log.push(format!("save:{}:{}", name, data.len()));
            self.saves.push((name.to_owned(), data.to_vec()));
            true
        }
        fn load_logo_bmp(&mut self, filename: &str) -> Option<Box<dyn LogoBmp>> {
            self.log.push(format!("load_bmp:{}", filename));
            self.bmp_data.clone().map(|data| {
                Box::new(MockBmp {
                    data,
                    file_size: self.bmp_file_size,
                    remaps: self.bmp_remaps.clone(),
                }) as Box<dyn LogoBmp>
            })
        }
        fn adv_user_options_is_available(&mut self) -> bool {
            self.adv_available
        }
        fn adv_user_options_menu(&mut self) {
            self.log.push("adv_user_menu".to_owned());
        }
        fn save_and_pop_menu_framework(&mut self) {
            self.log.push("framework_pop".to_owned());
            self.framework_pops += 1;
        }
    }

    fn inited_menu(eng: &mut MockEngine) -> MenuPlayerSetup {
        let mut menu = MenuPlayerSetup::new();
        let gi = GameInfo {
            gamefolder: "valve".to_owned(),
            flags: 0,
            gamemode: GAME_NORMAL,
        };
        menu.init(eng, &gi, &InitOptions::default());
        menu
    }

    #[test]
    fn logo_colors_table() {
        assert_eq!(G_LOGO_COLORS.len(), 9);
        assert_eq!(G_LOGO_COLORS[0], LogoColor { name: "#Valve_Orange", r: 255, g: 120, b: 24 });
        assert_eq!(G_LOGO_COLORS[2], LogoColor { name: "#Valve_Blue", r: 0, g: 60, b: 255 });
        assert_eq!(G_LOGO_COLORS[8], LogoColor { name: "#Valve_Dkgray", r: 36, g: 36, b: 36 });
    }

    #[test]
    fn apply_color_to_logo_preview_cases() {
        let mut eng = MockEngine::base();
        let mut menu = MenuPlayerSetup::new();
        // точное совпадение (через индекс)
        let names: Vec<String> = G_LOGO_COLORS.iter().map(|c| c.name.to_owned()).collect();
        menu.logo_color.setup_model(&names);
        menu.logo_color.set_current_index(2); // Valve_Blue
        menu.apply_color_to_logo_preview(&mut eng);
        assert_eq!((menu.logo_image.r, menu.logo_image.g, menu.logo_image.b), (0, 60, 255));
        // stricmp: регистр не важен
        menu.logo_color.setup_model(&["#VALVE_BLUE".to_owned()]);
        menu.logo_color.set_current_index(0);
        menu.logo_image.r = 1;
        menu.apply_color_to_logo_preview(&mut eng);
        assert_eq!((menu.logo_image.r, menu.logo_image.g, menu.logo_image.b), (0, 60, 255));
        // не найдено в таблице -> белый (cur=-1, GetCurrentString()=="")
        menu.logo_color.set_current_value_str("#Valve_Pink");
        assert_eq!(menu.logo_color.get_current_string(), Some(""));
        menu.apply_color_to_logo_preview(&mut eng);
        assert_eq!((menu.logo_image.r, menu.logo_image.g, menu.logo_image.b), (255, 255, 255));
        // модели нет вообще -> тоже белый
        let mut menu2 = MenuPlayerSetup::new();
        menu2.logo_image.r = 7;
        menu2.apply_color_to_logo_preview(&mut eng);
        assert_eq!((menu2.logo_image.r, menu2.logo_image.g, menu2.logo_image.b), (255, 255, 255));
    }

    #[test]
    fn model_list_update_and_cap() {
        let mut eng = MockEngine::base();
        eng.model_files = vec![
            "models/player/gordon/gordon.mdl".to_owned(),
            "models/player/player/player.mdl".to_owned(),
            "plain.mdl".to_owned(),
            // Длинное ИМЯ ФАЙЛА (база > CS_SIZE-1) -> Q_strncpy усекает до 63.
            format!("models/player/x/{}.mdl", "a".repeat(80)),
            // Длинная папка + короткое имя файла: COM_FileBase (Utils.cpp:213 —
            // "no path, no extension") берёт "x", а не компонент пути.
            format!("models/player/{}/x.mdl", "a".repeat(80)),
        ];
        let mut m = ModelListModel::new();
        m.update(&mut eng);
        assert_eq!(m.get_rows(), 5);
        assert_eq!(m.rows[0], "gordon");
        assert_eq!(m.rows[1], "player");
        assert_eq!(m.rows[2], "plain");
        assert_eq!(m.rows[3], "a".repeat(CS_SIZE - 1)); // Q_strncpy усечение
        assert_eq!(m.rows[4], "x");
        // >100 файлов: в C++ UB, здесь обрезка до MAX_PLAYERMODELS
        eng.model_files = (0..105).map(|i| format!("models/player/m{}/m.mdl", i)).collect();
        m.update(&mut eng);
        assert_eq!(m.get_rows(), MAX_PLAYERMODELS);
        // пусто
        eng.model_files = Vec::new();
        m.update(&mut eng);
        assert_eq!(m.get_rows(), 0);
    }

    #[test]
    fn logos_list_update_remapped() {
        let mut eng = MockEngine::base();
        eng.logo_files = vec![
            "logos/cool.bmp".to_owned(),
            "logos/remapped.bmp".to_owned(),
            "logos/REMAPPED.bmp".to_owned(),
            "logos/bad.bmp".to_owned(),
        ];
        let mut m = LogosListModel::new();
        m.update(&mut eng);
        assert_eq!(m.rows, vec!["cool".to_owned(), "bad".to_owned()]);
        eng.logo_files = Vec::new();
        m.update(&mut eng);
        assert_eq!(m.get_rows(), 0);
    }

    #[test]
    fn update_model_custom_and_player() {
        let mut eng = MockEngine::base();
        eng.put_str("model", "barney");
        eng.put_float("topcolor", 10.9);
        eng.put_float("bottomcolor", 20.2);
        let mut menu = MenuPlayerSetup::new();
        menu.models_model.update(&mut eng);
        let rows = menu.models_model.rows.clone();
        menu.model.setup_model(&rows);
        menu.model.link_cvar_string(&mut eng, "model");
        menu.top_color.setup(0.0, 255.0, 1.0);
        menu.top_color.link_cvar(&mut eng, "topcolor");
        menu.bottom_color.setup(0.0, 255.0, 1.0);
        menu.bottom_color.link_cvar(&mut eng, "bottomcolor");
        menu.view.ent = Some(7);
        menu.update_model(&mut eng);
        // картинка, ProcessImage(-1, (int)10.9=10, (int)20.2=20), cvar, SetModel
        assert!(eng.find_log("pic_load:models/player/barney/barney.bmp@8").is_some());
        assert_eq!(eng.processed.len(), 1);
        assert_eq!(eng.processed[0].1, -1.0);
        assert_eq!((eng.processed[0].2, eng.processed[0].3), (10, 20));
        assert!(eng.find_log("set_str:model=barney").is_some());
        assert_eq!(eng.set_models, vec![(7, "models/player/barney/barney.mdl".to_owned())]);
        // специальная модель "player"
        menu.models_model.rows.push("player".to_owned());
        let rows2 = menu.models_model.rows.clone();
        menu.model.setup_model(&rows2);
        menu.model.set_current_value_str("player");
        eng.set_models.clear();
        menu.update_model(&mut eng);
        assert_eq!(eng.set_models, vec![(7, "models/player.mdl".to_owned())]);
        assert!(eng.find_log("pic_load:models/player/player/player.bmp@8").is_some());
    }

    #[test]
    fn update_model_without_model_forces_display() {
        let mut eng = MockEngine::base();
        eng.put_str("model", "gordon");
        let mut menu = MenuPlayerSetup::new();
        // model.Setup не вызывался -> GetCurrentString()==NULL
        menu.update_model(&mut eng);
        assert_eq!(menu.model.display, "gordon");
        assert!(eng.processed.is_empty());
        assert!(eng.find_log("pic_load:").is_none());
        assert!(eng.set_models.is_empty());
    }

    #[test]
    fn update_logo_normal_empty_and_none() {
        let mut eng = MockEngine::base();
        eng.put_str("cl_logofile", "cool");
        eng.put_str("cl_logocolor", "#Valve_Red");
        let mut menu = MenuPlayerSetup::new();
        menu.logo.setup_model(&["cool".to_owned(), "".to_owned()]);
        menu.logo.link_cvar_string(&mut eng, "cl_logofile");
        let names: Vec<String> = G_LOGO_COLORS.iter().map(|c| c.name.to_owned()).collect();
        menu.logo_color.setup_model(&names);
        menu.logo_color.link_cvar_string(&mut eng, "cl_logocolor");
        menu.update_logo(&mut eng);
        assert!(eng.find_log("pic_load:logos/cool.bmp@0").is_some());
        assert_eq!((menu.logo_image.r, menu.logo_image.g, menu.logo_image.b), (255, 43, 0));
        assert!(eng.find_log("set_str:cl_logofile=cool").is_some());
        assert!(eng.find_log("set_str:cl_logocolor=#Valve_Red").is_some());
        // пустая текущая строка -> ранний выход, без pic_load
        eng.log.clear();
        menu.logo.set_current_index(1); // ""
        menu.update_logo(&mut eng);
        assert!(eng.find_log("pic_load:").is_none());
        // нет модели -> тоже выход
        let mut menu2 = MenuPlayerSetup::new();
        eng.log.clear();
        menu2.update_logo(&mut eng);
        assert!(eng.find_log("pic_load:").is_none());
    }

    #[test]
    fn init_defaults_items_and_rects() {
        let mut eng = MockEngine::base();
        eng.seed_cvars();
        eng.adv_available = false;
        let menu = inited_menu(&mut eng);
        assert!(!menu.hide_models && !menu.hide_logos);
        assert_eq!(menu.banner_picture, ART_BANNER);
        assert_eq!(
            menu.items,
            vec![
                ItemKind::Background,
                ItemKind::Banner,
                ItemKind::DoneButton,
                ItemKind::GameOptionsButton,
                ItemKind::AdvOptionsButton,
                ItemKind::Name,
                ItemKind::Logo,
                ItemKind::LogoColor,
                ItemKind::LogoImage,
                ItemKind::TopColor,
                ItemKind::BottomColor,
                ItemKind::ShowModels,
                ItemKind::HiModels,
                ItemKind::Model,
                ItemKind::View,
            ]
        );
        assert_eq!(menu.name.rect, Rect::new(320, 260, 256, 36));
        assert_eq!(menu.name.max_length, 32);
        assert_eq!(menu.name.get_buffer(), "Gordon");
        assert_eq!(menu.name.status_text, "Enter your multiplayer display name");
        assert_eq!((menu.top_color.rect.x, menu.top_color.rect.y, menu.top_color.rect.w), (340, 520, 300));
        assert_eq!((menu.bottom_color.rect.x, menu.bottom_color.rect.y, menu.bottom_color.rect.w), (340, 590, 300));
        assert_eq!((menu.show_models.rect.x, menu.show_models.rect.y), (340, 380));
        assert_eq!((menu.hi_models.rect.x, menu.hi_models.rect.y), (340, 430));
        assert_eq!(menu.view.rect, Rect::new(660, 260, 260, 320));
        assert_eq!(menu.model.rect, Rect::new(660, 584, 260, 32)); // 580 + outline(4)
        assert_eq!(menu.logo_image.rect, Rect::new(72, 390, 200, 200)); // 230+3*50+10
        assert_eq!(menu.logo.rect, Rect::new(72, 594, 200, 32));
        assert_eq!(menu.logo_color.rect, Rect::new(72, 630, 200, 32));
        assert!(menu.game_options_grayed); // adv недоступен в моке
        assert_eq!(menu.msg_box.message, "Please, choose another player name");
        // UpdateLogo внутри _Init: выбранный цвет из cvar -> превью
        assert_eq!((menu.logo_image.r, menu.logo_image.g, menu.logo_image.b), (0, 167, 0));
        assert_eq!(menu.top_color.get_current_value(), 30.0);
        assert!(menu.show_models.checked && !menu.hi_models.checked);
    }

    #[test]
    fn init_hlrally_nomodels_oldengine_empty() {
        // HLRally: hideModels, view не добавляется, model добавляется
        let mut eng = MockEngine::base();
        eng.seed_cvars();
        let mut menu = MenuPlayerSetup::new();
        let gi = GameInfo { gamefolder: "HLRally".to_owned(), flags: 0, gamemode: 0 };
        menu.init(&mut eng, &gi, &InitOptions::default());
        assert!(menu.hide_models);
        assert!(menu.items.contains(&ItemKind::Model));
        assert!(!menu.items.contains(&ItemKind::View));

        // GFL_NOMODELS: QMF_INACTIVE на контролах, ветка AddItem пропущена целиком
        let mut eng = MockEngine::base();
        eng.seed_cvars();
        let mut menu = MenuPlayerSetup::new();
        let gi = GameInfo { gamefolder: "valve".to_owned(), flags: GFL_NOMODELS, gamemode: 0 };
        menu.init(&mut eng, &gi, &InitOptions::default());
        assert_ne!(menu.top_color.flags & QMF_INACTIVE, 0);
        assert_ne!(menu.view.flags & QMF_INACTIVE, 0);
        assert!(!menu.items.contains(&ItemKind::TopColor));
        assert!(!menu.items.contains(&ItemKind::Model));
        assert!(!menu.items.contains(&ItemKind::View));

        // без NEW_ENGINE_INTERFACE: logos не запрашиваются и не добавляются
        let mut eng = MockEngine::base();
        eng.seed_cvars();
        let mut menu = MenuPlayerSetup::new();
        let gi = GameInfo { gamefolder: "valve".to_owned(), flags: 0, gamemode: 0 };
        let opts = InitOptions { new_engine_interface: false, ..Default::default() };
        menu.init(&mut eng, &gi, &opts);
        assert!(menu.hide_logos);
        assert!(!menu.items.contains(&ItemKind::Logo));
        assert!(eng.find_log("files:logos/*.bmp").is_none());

        // нет файлов моделей: hideModels, спин невидим и без модели
        let mut eng = MockEngine::base();
        eng.seed_cvars();
        eng.model_files = Vec::new();
        let mut menu = MenuPlayerSetup::new();
        menu.init(&mut eng, &gi, &InitOptions::default());
        assert!(menu.hide_models);
        assert!(!menu.model.visible);
        assert!(menu.model.rows.is_none());
        assert!(menu.items.contains(&ItemKind::Model)); // AddItem(model) всё равно
        assert!(!menu.items.contains(&ItemKind::View));

        // нет файлов логотипов: hideLogos
        let mut eng = MockEngine::base();
        eng.seed_cvars();
        eng.logo_files = Vec::new();
        let mut menu = MenuPlayerSetup::new();
        menu.init(&mut eng, &gi, &InitOptions::default());
        assert!(menu.hide_logos);
        assert!(!menu.items.contains(&ItemKind::LogoImage));
    }

    #[test]
    fn set_config_order_and_new_logo() {
        let mut eng = MockEngine::base();
        eng.seed_cvars();
        eng.bmp_data = Some(vec![1, 2, 3, 4, 5]);
        eng.bmp_file_size = 5;
        let mut menu = inited_menu(&mut eng);
        eng.log.clear();
        menu.set_config(&mut eng);
        let idx = |n: &str| eng.find_log(n).expect(n);
        // name, model, topcolor, bottomcolor, hiModels, showModels, затем логотип
        assert!(idx("set_str:name=Gordon") < idx("set_str:model=gordon"));
        assert!(idx("set_str:model=gordon") < idx("set_val:topcolor="));
        assert!(idx("set_val:topcolor=") < idx("set_val:bottomcolor="));
        assert!(idx("set_val:bottomcolor=") < idx("set_val:cl_himodels="));
        assert!(idx("set_val:cl_himodels=") < idx("set_val:ui_showmodels="));
        assert!(idx("set_val:ui_showmodels=") < idx("load_bmp:logos/cool.bmp"));
        assert!(idx("load_bmp:logos/cool.bmp") < idx("set_str:cl_logofile=cool"));
        assert!(idx("set_str:cl_logofile=cool") < idx("set_str:cl_logocolor=#Valve_Green"));
        assert!(idx("set_str:cl_logocolor=#Valve_Green") < idx("delete:custom.hpk"));
        assert!(idx("delete:custom.hpk") < idx("delete:logos/remapped.bmp"));
        assert!(idx("delete:logos/remapped.bmp") < idx("save:logos/remapped.bmp:5"));
        // RemapLogo получил цвет превью (Valve_Green из init)
        assert_eq!(*eng.bmp_remaps.borrow(), vec![(0, 167, 0)]);
        // мок-ремап пишет r,g,b в первые байты — они попали в сохранённое
        assert_eq!(eng.saves[0].1, vec![0, 167, 0, 4, 5]);
    }

    #[test]
    fn write_new_logo_disabled_and_missing_bmp() {
        // NEW_ENGINE_INTERFACE выключен: WriteNewLogo — no-op
        let mut eng = MockEngine::base();
        eng.seed_cvars();
        eng.bmp_data = Some(vec![9, 9]);
        eng.bmp_file_size = 2;
        let mut menu = MenuPlayerSetup::new();
        let gi = GameInfo::default();
        let opts = InitOptions { new_engine_interface: false, ..Default::default() };
        menu.init(&mut eng, &gi, &opts);
        eng.log.clear();
        assert!(!menu.write_new_logo(&mut eng));
        assert!(eng.find_log("load_bmp:").is_none() && eng.saves.is_empty());

        // BMP не загрузился: logo/logoColor не пишутся, удалений нет
        let mut eng = MockEngine::base();
        eng.seed_cvars();
        let mut menu = inited_menu(&mut eng);
        eng.log.clear();
        assert!(!menu.write_new_logo(&mut eng));
        assert!(eng.find_log("load_bmp:logos/cool.bmp").is_some());
        assert!(eng.find_log("set_str:cl_logofile").is_none());
        assert!(eng.deletes.is_empty() && eng.saves.is_empty());
    }

    #[test]
    fn save_and_pop_invalid_then_valid() {
        let mut eng = MockEngine::base();
        eng.seed_cvars();
        eng.strs.push(("name".to_owned(), "Player".to_owned())); // последнее значение побеждает
        let mut menu = inited_menu(&mut eng);
        assert_eq!(menu.name.get_buffer(), "Player");
        eng.log.clear();
        let r = menu.save_and_pop_menu(&mut eng);
        assert_eq!(r, SaveResult::InvalidNameMessageShown);
        assert!(menu.msg_box.shown);
        assert_eq!(eng.framework_pops, 0);
        assert!(eng.find_log("set_str:name=").is_none());
        // валидное имя -> SetConfig + framework pop
        menu.name.set_buffer("Gordon Freeman");
        let r = menu.save_and_pop_menu(&mut eng);
        assert_eq!(r, SaveResult::SavedAndPopped);
        assert_eq!(eng.framework_pops, 1);
        assert!(eng.find_log("set_str:name=Gordon Freeman").is_some());
        assert!(!menu.shown);
        // прямая проверка валидатора (dedup-логика Utils)
        assert!(!check_is_name_valid(""));
        assert!(!check_is_name_valid("default"));
        assert!(!check_is_name_valid("<Warrior> Player"));
        assert!(!check_is_name_valid("xCSDuragiCOMx"));
        assert!(!check_is_name_valid("hi Nero Claudius !"));
        assert!(check_is_name_valid("defaultx"));
        assert!(check_is_name_valid("GoodName"));
    }

    #[test]
    fn reload_order() {
        let mut eng = MockEngine::base();
        eng.seed_cvars();
        let mut menu = inited_menu(&mut eng);
        eng.log.clear();
        menu.reload(&mut eng);
        let logo_at = eng.find_log("pic_load:logos/cool.bmp").unwrap();
        let model_at = eng.find_log("pic_load:models/player/gordon/gordon.bmp").unwrap();
        assert!(logo_at < model_at); // Reload: сначала логотип
        // hideLogos -> только модель
        menu.hide_logos = true;
        eng.log.clear();
        menu.reload(&mut eng);
        assert!(eng.find_log("pic_load:logos/").is_none());
        assert!(eng.find_log("pic_load:models/").is_some());
    }

    #[test]
    fn logo_preview_draw_cases() {
        let mut eng = MockEngine::base();
        let palette = DrawPalette {
            prompt_bg: 0xFF11_1111,
            color_base: 0xFF22_2222,
            input_text: 0xFF33_3333,
            input_fg: 0xFF44_4444,
        };
        let mut prev = LogoPreview::new();
        prev.rect = Rect::new(72, 390, 200, 200);
        // нет картинки: фон + "No logo" центр+тень, рамка input_fg
        prev.draw(&mut eng, &palette);
        assert!(eng.log.iter().any(|l| l.contains("fill_rect:72,390,200,200:#ff111111")));
        assert!(eng.log.iter().any(|l| l.contains("draw_string:72:No logo:#ff222222:center=true:shadow=true")));
        assert!(eng.log.iter().any(|l| l.contains("draw_rect:72,390,200,200:#ff444444")));
        // фокус + HIGHLIGHTIFFOCUS -> рамка input_text
        eng.log.clear();
        prev.is_current_selected = true;
        prev.focus_animation = FocusAnimation::HighlightIfFocus;
        prev.draw(&mut eng, &palette);
        assert!(eng.log.iter().any(|l| l.contains("draw_rect:72,390,200,200:#ff333333")));
        // есть картинка: PIC_Set(r,g,b,255) + DrawTrans, без фона/текста
        eng.log.clear();
        prev.h_image = 42;
        prev.r = 10;
        prev.g = 20;
        prev.b = 30;
        prev.draw(&mut eng, &palette);
        assert!(eng.log.iter().any(|l| l == "pic_set:42:10,20,30,255"));
        assert!(eng.log.iter().any(|l| l == "pic_draw_trans:72,390,200,200"));
        assert!(!eng.log.iter().any(|l| l.contains("No logo")));
    }

    #[test]
    fn precache_and_menu_entry_and_game_options() {
        let mut eng = MockEngine::base();
        let h = ui_player_setup_precache(&mut eng);
        assert!(h != 0);
        assert!(eng.find_log("pic_load:gfx/shell/head_customize@0").is_some());

        let mut menu = MenuPlayerSetup::new();
        let sp = GameInfo { gamemode: GAME_SINGLEPLAYER_ONLY, ..Default::default() };
        assert!(!ui_player_setup_menu(&mut menu, &sp));
        assert!(!menu.shown);
        let mp = GameInfo { gamemode: GAME_MULTIPLAYER_ONLY, ..Default::default() };
        assert!(ui_player_setup_menu(&mut menu, &mp));
        assert!(menu.shown);

        // кнопка Game options: SetConfig, затем AdvUserOptions_Menu
        eng.seed_cvars();
        let mut menu = inited_menu(&mut eng);
        eng.log.clear();
        menu.on_game_options_pressed(&mut eng);
        let cfg = eng.find_log("set_str:name=Gordon").unwrap();
        let adv = eng.find_log("adv_user_menu").unwrap();
        assert!(cfg < adv);
    }

    #[test]
    fn helpers_file_base_and_stricmp() {
        assert_eq!(com_file_base("models/player/gordon/gordon.mdl"), "gordon");
        assert_eq!(com_file_base("file"), "file");
        assert_eq!(com_file_base("a.b/c"), "c");
        assert_eq!(com_file_base("dir\\file.bmp"), "file");
        assert_eq!(com_file_base(".hidden"), "");
        assert_eq!(com_file_base(""), "");
        assert_eq!(stricmp(b"AbC", b"aBc"), 0);
        assert!(stricmp(b"abc", b"abd") < 0);
        assert!(stricmp(b"abd", b"abc") > 0);
        assert!(stricmp_eq(b"HLRally", b"hlrally"));
        assert!(!stricmp_eq(b"remappedx", b"remapped"));
    }
}
