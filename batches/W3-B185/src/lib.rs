//! Порт `xash3d/mainui/menus/FileDialog.cpp` (163 строки) — PASS 1.
//!
//! Что в оригинале: `CMenuFileDialog : CMenuFramework` — диалог выбора файла:
//! таблица файлов (`CMenuTable` + `CFileListModel : CStringArrayModel`),
//! превью картинки (`CPreview : CMenuAction`), кнопки Done/Cancel.
//! Всё взаимодействие с вызывающим кодом — через глобалку
//! `uiFileDialogGlobal` (`BaseMenu.h`: `patterns[32][256]`, `npatterns`,
//! `result[256]`, `valid`, `callback(bool)`, `preview`).
//!
//! Соответствие C++ → Rust:
//! - `uiFileDialogGlobal_t`      → [`UiFileDialogGlobal`] (фиксированные массивы байтов, как в C)
//! - `CFileListModel::Update`    → [`FileListModel::update`] (цикл по паттернам, `GetFilesList(..., TRUE)`)
//! - `CStringArrayModel::GetText`→ [`FileListModel::get_text`] (включая off-by-one `line > count`)
//! - `CPreview::Draw`            → [`Preview::draw`] (2×`FillRect` + `PIC_Set` + `PIC_DrawTrans`)
//! - `ApplyChanges/RejectChanges/SaveAndPopMenu/UpdateExtra` → тёзки в [`CMenuFileDialog`]
//! - `_Init/_VidInit`            → [`CMenuFileDialog::init`] / [`CMenuFileDialog::vid_init`]
//! - `UI_FileDialog_Menu` + `ADD_MENU(menu_filedialog, NULL, ...)` → [`ui_file_dialog_menu`] + константы
//!
//! Engine/FS/фреймворк-зависимости вынесены в локальные трейты [`FileListEngine`]
//! и [`GraphicsEngine`] + минимальные типы [`Himage`], [`Point`], [`Size`], [`Rect`],
//! [`QMF_DROPSHADOW`], [`PC_DONE`]/[`PC_CANCEL`] — все помечены `dedup`:
//! при слиянии батчей их надо свести с общими типами движка/меню, а не дублировать.
//!
//! Сохранённые квирки оригинала (см. SUMMARY.md):
//! - `GetText`: проверка `line < 0 || line > m_iCount` (не `>=`), поэтому
//!   `line == count` отдаёт (возможно устаревшую) строку, а не "".
//! - `Update`: `break` только по внутреннему циклу — при переполнении
//!   `UI_MAXGAMES` внешние паттерны всё равно перебираются (вызовы `GetFilesList`).
//! - `UpdateExtra` грузит картинку даже для пустого имени, если `preview == true`.
//! - `ApplyChanges("")` в `RejectChanges` → `callback(false)`.
//! - В `_Init` баннер закомментирован, `ART_GAMMA` не используется.

/// `UI_MAXGAMES` из `BaseMenu.h` — слотов под файлы. dedup: общий лимит меню.
pub const UI_MAXGAMES: usize = 1024;
/// Длина одной строки пути в `CFileListModel::filePath[UI_MAXGAMES][95]`.
pub const FILE_PATH_LEN: usize = 95;
/// `patterns[32][256]` в `uiFileDialogGlobal_t`.
pub const MAX_PATTERNS: usize = 32;
/// Длина одного паттерна и поля `result`.
pub const PATTERN_LEN: usize = 256;
pub const RESULT_LEN: usize = 256;

/// `ART_BANNER` (в `_Init` закомментирован — баннер не ставится).
pub const ART_BANNER: &str = "gfx/shell/head_touchoptions";
/// `ART_GAMMA` (в файле определён, но нигде не используется).
pub const ART_GAMMA: &str = "gfx/shell/gamma";

/// `PC_CANCEL` из `BtnsBMPTable.h` (enum `EDefaultBtns`, индекс 14). dedup.
pub const PC_CANCEL: i32 = 14;
/// `PC_DONE` из `BtnsBMPTable.h` (индекс 19). dedup.
pub const PC_DONE: i32 = 19;
/// `QMF_DROPSHADOW = BIT(4)` из `Primitive.h`. dedup.
pub const QMF_DROPSHADOW: u32 = 1 << 4;

/// Цвет внешней рамки превью в `CPreview::Draw`.
pub const PREVIEW_BORDER_COLOR: u32 = 0xFFC0_C0C0;
/// Цвет фона превью в `CPreview::Draw`.
pub const PREVIEW_BG_COLOR: u32 = 0xFF80_8080;

/// Хэндл картинки. dedup: `typedef int HIMAGE` в `engine/menu_int.h`.
pub type Himage = i32;

/// DEDUP wave2E: `Point`/`Size`/`Rect` — канон `xtypes` (Primitive.h).
/// Локальный плоский `Rect { x, y, w, h }` заменён каноническим
/// `Rect { pt, sz }` (layout 16 байт тот же: x→`pt.x`, y→`pt.y`, w→`sz.w`,
/// h→`sz.h`). Локальные доступы к плоским полям `Rect` в файле отсутствовали —
/// только `Rect::new(x, y, w, h)`/`Rect::default()` (оба есть у канона с той же
/// сигнатурой/значением) и `Rect::set_rect` (см. `FileListTable::set_rect`:
/// смаплен на канонический `Rect::set`), поэтому места вызова не ломаются.
/// Литералы `Point { x, y }`/`Size { w, h }` валидны и для канона (pub-поля).
pub use xtypes::{Point, Rect, Size};

/// `Q_strncpy` из `mainui/Utils.h`: копирует не более `dst.len() - 1` байт,
/// завершает нулём, остаток dst не трогает (как в C после break по `\0`).
/// Возвращает число скопированных байт без нуль-терминатора.
pub fn q_strncpy(dst: &mut [u8], src: &str) -> usize {
    if dst.is_empty() {
        return 0;
    }
    let limit = dst.len() - 1;
    let n = src.len().min(limit);
    dst[..n].copy_from_slice(&src.as_bytes()[..n]);
    dst[n] = 0;
    n
}

/// Читает C-строку из фиксированного байтового поля (до первого `\0`).
/// Невалидный UTF-8 (возможен после байтовой обрезки в `q_strncpy`) — lossy.
pub fn fixed_to_string(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

/// `bound(min, val, max)` из движка — кламп, нужен `CMenuTable::SetCurrentIndex`. dedup.
pub fn bound(min: i32, val: i32, max: i32) -> i32 {
    if val < min {
        min
    } else if val > max {
        max
    } else {
        val
    }
}

/// Поиск файлов движка. dedup: `EngFuncs::GetFilesList` (`enginecallback_menu.h`).
pub trait FileListEngine {
    /// `GetFilesList(pattern, &numFiles, gamedironly)` → список имён файлов.
    fn get_files_list(&self, pattern: &str, gamedir_only: bool) -> Vec<String>;
}

/// Графика меню. dedup: `UI_FillRect` + `EngFuncs::PIC_*` (`enginecallback_menu.h`).
pub trait GraphicsEngine {
    fn fill_rect(&self, x: i32, y: i32, w: i32, h: i32, color: u32);
    /// `PIC_Set(image, r, g, b, a)` — выбрать текущую картинку и оттенок.
    fn pic_set(&self, image: Himage, r: u8, g: u8, b: u8, a: u8);
    /// `PIC_DrawTrans(pos, size)` — нарисовать текущую картинку.
    fn pic_draw_trans(&self, pos: Point, size: Size);
    /// `PIC_Load(name)` (flags=0 в этом файле).
    fn pic_load(&self, name: &str) -> Himage;
}

/// `uiFileDialogGlobal_t` из `BaseMenu.h` — единственный канал связи диалога
/// с вызывающим кодом (напр. `CMenuTouchButtons::OpenFileDialog` заполняет
/// `patterns/npatterns/preview/callback/valid`, потом читает `result`).
pub struct UiFileDialogGlobal {
    /// `char patterns[32][256]`
    pub patterns: [[u8; PATTERN_LEN]; MAX_PATTERNS],
    /// `int npatterns` — сколько первых слотов patterns активно.
    pub npatterns: i32,
    /// `char result[256]`
    pub result: [u8; RESULT_LEN],
    /// `bool valid` — вызывающий выставляет `true` перед показом,
    /// `ApplyChanges` всегда сбрасывает в `false`.
    pub valid: bool,
    /// `void (*callback)(bool success)`; `None` ≡ NULL в C.
    pub callback: Option<Box<dyn FnMut(bool)>>,
    /// `bool preview` — показывать ли превью и грузить ли картинку.
    pub preview: bool,
}

impl Default for UiFileDialogGlobal {
    fn default() -> Self {
        UiFileDialogGlobal {
            patterns: [[0; PATTERN_LEN]; MAX_PATTERNS],
            npatterns: 0,
            result: [0; RESULT_LEN],
            valid: false,
            callback: None,
            preview: false,
        }
    }
}

impl UiFileDialogGlobal {
    pub fn new() -> Self {
        Self::default()
    }

    /// Паттерн №`k` как строка ("" если за пределами 0..32).
    pub fn pattern(&self, k: usize) -> String {
        if k >= MAX_PATTERNS {
            return String::new();
        }
        fixed_to_string(&self.patterns[k])
    }

    /// Записать паттерн `Q_strncpy(patterns[k], value, 256)`. `false` — плохой индекс.
    pub fn set_pattern(&mut self, k: usize, value: &str) -> bool {
        if k >= MAX_PATTERNS {
            return false;
        }
        q_strncpy(&mut self.patterns[k], value);
        true
    }

    /// Удобная инициализация одним списком: пишет паттерны подряд и
    /// выставляет `npatterns = len`. (В C вызывающий код делает это вручную.)
    pub fn set_patterns(&mut self, patterns: &[&str]) {
        for (i, p) in patterns.iter().enumerate() {
            if !self.set_pattern(i, p) {
                break;
            }
        }
        self.npatterns = patterns.len().min(MAX_PATTERNS) as i32;
    }

    pub fn result_string(&self) -> String {
        fixed_to_string(&self.result)
    }

    pub fn set_callback<F: FnMut(bool) + 'static>(&mut self, callback: F) {
        self.callback = Some(Box::new(callback));
    }
}

/// `CFileListModel : CStringArrayModel`
/// (`CStringArrayModel((const char*)filePath, 95, UI_MAXGAMES)`).
pub struct FileListModel {
    /// `char filePath[UI_MAXGAMES][95]` — статически нули в C (`uiFileDialog` статик).
    file_path: Vec<[u8; FILE_PATH_LEN]>,
    /// `m_iCount`. В конструкторе `CStringArrayModel` — `UI_MAXGAMES`;
    /// [`update`](Self::update) перезаписывает реальным числом.
    count: i32,
}

impl Default for FileListModel {
    fn default() -> Self {
        Self::new()
    }
}

impl FileListModel {
    pub fn new() -> Self {
        FileListModel {
            file_path: vec![[0; FILE_PATH_LEN]; UI_MAXGAMES],
            count: UI_MAXGAMES as i32,
        }
    }

    /// `GetRows()` — `m_iCount`.
    pub fn count(&self) -> i32 {
        self.count
    }

    /// Сырая строка слота (для тестов/отладки): без проверки границ count,
    /// но с проверкой физического массива.
    pub fn row(&self, line: usize) -> String {
        if line >= UI_MAXGAMES {
            return String::new();
        }
        fixed_to_string(&self.file_path[line])
    }

    /// `CStringArrayModel::GetText(line)`/`CMenuBaseArrayModel::GetText`:
    /// `line < 0 || line > m_iCount` → `""` (+ `Con_Printf` в C, здесь молча);
    /// иначе строка `filePath[line]`. Квирк: `line == count` допустим и
    /// возвращает содержимое слота (свежие нули либо устаревшую строку).
    /// Отклонение по безопасности: `line >= UI_MAXGAMES` → `""`
    /// (в C при count==1024 это был бы выход за массив).
    pub fn get_text(&self, line: i32) -> String {
        if line < 0 || line > self.count {
            return String::new();
        }
        self.row(line as usize)
    }

    /// `CFileListModel::Update()`: для каждого паттерна `k in 0..npatterns`
    /// зовёт `GetFilesList(pattern, TRUE)` и копирует имена в слоты подряд,
    /// обрезая каждый до 94 байт (`Q_strncpy(..., sizeof(filePath[0]))`).
    ///
    /// Квирк оригинала сохранён 1-в-1: `if (i >= UI_MAXGAMES) break;`
    /// прерывает только внутренний цикл — остальные паттерны всё равно
    /// запрашиваются у движка (результат выбрасывается). Слоты за пределами
    /// нового count не очищаются (устаревшие строки видны через `get_text(count)`).
    pub fn update(&mut self, global: &UiFileDialogGlobal, engine: &dyn FileListEngine) {
        let mut i: usize = 0;
        let mut k: i32 = 0;
        while k < global.npatterns {
            // В C `patterns[k]` при k>=32 — OOB; здесь такой паттерн = "".
            let pattern = global.pattern(k as usize);
            let filenames = engine.get_files_list(&pattern, true);
            let mut j: usize = 0;
            while j < filenames.len() {
                if i >= UI_MAXGAMES {
                    break;
                }
                q_strncpy(&mut self.file_path[i], &filenames[j]);
                i += 1;
                j += 1;
            }
            k += 1;
        }
        self.count = i as i32;
    }
}

/// Минимальный `CMenuTable` (dedup — полный порт Table не в этом файле):
/// только то, что трогает `FileDialog.cpp` — флаги, rect, текущий индекс,
/// модель, `onChanged`.
#[derive(Debug, Clone)]
pub struct FileListTable {
    /// `iFlags` (`QMF_DROPSHADOW` выставляется в `_Init`).
    pub flags: u32,
    pub rect: Rect,
    /// `iCurItem`
    pub current_index: i32,
    /// `iTopItem` (в SetCurrentIndex при невычитанном iNumRows сбрасывается в 0)
    pub top_item: i32,
    /// `iNumRows` — число видимых строк после VidInit; 0 = ещё не vidinit.
    pub num_rows: i32,
    /// Модель привязана (`SetModel`).
    pub has_model: bool,
    /// `onChanged = VoidCb(&CMenuFileDialog::UpdateExtra)` в `_Init`.
    pub on_changed_is_update_extra: bool,
}

impl Default for FileListTable {
    fn default() -> Self {
        FileListTable {
            flags: 0,
            rect: Rect::default(),
            current_index: 0,
            top_item: 0,
            num_rows: 0,
            has_model: false,
            on_changed_is_update_extra: false,
        }
    }
}

impl FileListTable {
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        // DEDUP wave2E: локальный `Rect::set_rect` удалён вместе с flat-Rect;
        // канонический эквивалент — `Rect::set(x, y, w, h)` (pt/sz).
        self.rect.set(x, y, w, h);
    }

    /// `GetCurrentIndex()`
    pub fn get_current_index(&self) -> i32 {
        self.current_index
    }

    /// `CMenuTable::SetCurrentIndex(idx)` — кламп `bound(0, idx, rows)`
    /// (включая квирк `idx == rows`) + правка `iTopItem`. `onChanged` не firing'ит.
    pub fn set_current_index(&mut self, idx: i32, model_rows: i32) {
        self.current_index = bound(0, idx, model_rows);
        if self.current_index < self.top_item {
            self.top_item = self.current_index;
        }
        if self.num_rows != 0 {
            if self.current_index > self.top_item + self.num_rows - 1 {
                self.top_item = self.current_index - self.num_rows + 1;
            }
            if self.top_item > model_rows - self.num_rows {
                self.top_item = model_rows - self.num_rows;
            }
            if self.top_item < 0 {
                self.top_item = 0;
            }
        } else {
            self.top_item = 0;
        }
    }
}

/// `CPreview : CMenuAction` с полем `HIMAGE image`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preview {
    /// Логический pos (`m_scPos` в рендер-координатах фреймворка — dedup, здесь pos).
    pub pos: Point,
    /// Логический size (`m_scSize`).
    pub size: Size,
    /// `HIMAGE image` (0 = ничего не загружено; статик в C нулевой).
    pub image: Himage,
    /// Видимость (`SetVisibility` в `_VidInit`).
    pub visible: bool,
}

impl Default for Preview {
    fn default() -> Self {
        Preview {
            pos: Point::default(),
            size: Size::default(),
            image: 0,
            visible: false,
        }
    }
}

impl Preview {
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.pos = Point { x, y };
        self.size = Size { w, h };
    }

    pub fn set_visibility(&mut self, visible: bool) {
        self.visible = visible;
    }

    /// `CPreview::Draw()` — дословно:
    /// внешняя рамка `0xFFC0C0C0` с полем 2px, фон `0xFF808080`,
    /// `PIC_Set(image, 255,255,255,255)`, `PIC_DrawTrans(pos, size)`.
    pub fn draw(&self, gfx: &dyn GraphicsEngine) {
        gfx.fill_rect(
            self.pos.x - 2,
            self.pos.y - 2,
            self.size.w + 4,
            self.size.h + 4,
            PREVIEW_BORDER_COLOR,
        );
        gfx.fill_rect(self.pos.x, self.pos.y, self.size.w, self.size.h, PREVIEW_BG_COLOR);
        gfx.pic_set(self.image, 255, 255, 255, 255);
        gfx.pic_draw_trans(self.pos, self.size);
    }
}

/// Что такое `VoidCb(&CMenuFileDialog::...)` в `AddButton` — действие кнопки.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonAction {
    SaveAndPopMenu,
    RejectChanges,
}

/// Кнопка из `AddButton(L(name), L(status), pic, cb)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogButton {
    /// `L("Done")` / `L("GameUI_Cancel")` — ключ локализации как есть.
    pub name: &'static str,
    /// `L("Use selected file")` / `L("Cancel file selection")`.
    pub status_text: &'static str,
    /// `PC_DONE` / `PC_CANCEL`.
    pub pic: i32,
    pub action: ButtonAction,
}

/// Порядок `AddItem/AddButton` в `_Init` (баннер закомментирован в C и отсутствует).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItemKind {
    Background,
    Button(ButtonAction),
    Preview,
    FileList,
}

/// `CMenuFileDialog : CMenuFramework` (`uiFileDialog`, статик в C++).
pub struct CMenuFileDialog {
    /// `uiFileDialogGlobal` — отдельная глобалка в C; здесь поле диалога
    /// (владелец один, семантика та же).
    pub global: UiFileDialogGlobal,
    /// `CFileListModel model`
    pub model: FileListModel,
    /// `CMenuTable fileList`
    pub file_list: FileListTable,
    /// `CPreview preview`
    pub preview: Preview,
    /// Видимость меню (`Show()`/`Hide()` фреймворка).
    pub visible: bool,
    /// Элементы в порядке добавления (`AddItem`/`AddButton` в `_Init`).
    pub items: Vec<MenuItemKind>,
    /// Кнопки Done/Cancel (label/status/pic/action).
    pub buttons: Vec<DialogButton>,
}

impl Default for CMenuFileDialog {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuFileDialog {
    pub fn new() -> Self {
        CMenuFileDialog {
            global: UiFileDialogGlobal::new(),
            model: FileListModel::new(),
            file_list: FileListTable::default(),
            preview: Preview::default(),
            visible: false,
            items: Vec::new(),
            buttons: Vec::new(),
        }
    }

    /// `CMenuFramework::Show()` (минимум: флаг видимости; VidInit фреймворка — dedup).
    pub fn show(&mut self) {
        self.visible = true;
    }

    /// `CMenuFramework::Hide()`.
    pub fn hide(&mut self) {
        self.visible = false;
    }

    /// `CMenuTable::SetModel(&model)` — в C сразу зовёт `model->Update()`.
    /// In-place: слоты за пределами нового count не чистятся (квирк C).
    fn set_model(&mut self, engine: &dyn FileListEngine) {
        self.file_list.has_model = true;
        self.model.update(&self.global, engine);
    }

    /// `_Init()` — дословно по порядку:
    /// `fileList.iFlags |= QMF_DROPSHADOW; fileList.SetModel(&model)`
    /// (→ `model.Update()`), `onChanged = UpdateExtra`,
    /// `fileList.SetRect(360, 230, -20, 465)`, `UpdateExtra()`,
    /// `preview.SetRect(72, 380, 196, 196)`,
    /// `AddItem(background)`; кнопки Done(`PC_DONE`→`SaveAndPopMenu`),
    /// Cancel(`PC_CANCEL`→`RejectChanges`); `AddItem(preview)`, `AddItem(fileList)`.
    /// Баннер (`ART_BANNER`) в C закомментирован и не добавляется.
    pub fn init(&mut self, files: &dyn FileListEngine, gfx: &dyn GraphicsEngine) {
        self.file_list.flags |= QMF_DROPSHADOW;
        self.set_model(files);
        self.file_list.on_changed_is_update_extra = true;
        self.file_list.set_rect(360, 230, -20, 465);
        self.update_extra(gfx);

        self.preview.set_rect(72, 380, 196, 196);

        self.buttons = vec![
            DialogButton {
                name: "Done",
                status_text: "Use selected file",
                pic: PC_DONE,
                action: ButtonAction::SaveAndPopMenu,
            },
            DialogButton {
                name: "GameUI_Cancel",
                status_text: "Cancel file selection",
                pic: PC_CANCEL,
                action: ButtonAction::RejectChanges,
            },
        ];
        self.items = vec![
            MenuItemKind::Background,
            MenuItemKind::Button(ButtonAction::SaveAndPopMenu),
            MenuItemKind::Button(ButtonAction::RejectChanges),
            MenuItemKind::Preview,
            MenuItemKind::FileList,
        ];
    }

    /// `_VidInit()`: `preview.SetVisibility(uiFileDialogGlobal.preview)`.
    pub fn vid_init(&mut self) {
        let preview = self.global.preview;
        self.preview.set_visibility(preview);
    }

    /// `ApplyChanges(fileName)`:
    /// `Q_strncpy(result, fileName, 256)`, `result[255] = 0`,
    /// `valid = false`, `callback(fileName[0] != 0)` —
    /// успех считается по исходному имени, а не по обрезанному result.
    /// Меню сам не прячет (это делают вызывающие).
    pub fn apply_changes(&mut self, file_name: &str) {
        q_strncpy(&mut self.global.result, file_name);
        self.global.result[RESULT_LEN - 1] = 0;
        self.global.valid = false;
        let success = !file_name.is_empty();
        if let Some(callback) = self.global.callback.as_mut() {
            callback(success);
        }
    }

    /// `RejectChanges()`: `ApplyChanges(""); Hide();`
    pub fn reject_changes(&mut self) {
        self.apply_changes("");
        self.hide();
    }

    /// `SaveAndPopMenu()`: имя = `model.GetText(fileList.GetCurrentIndex())`,
    /// затем `ApplyChanges(name); Hide();`.
    pub fn save_and_pop_menu(&mut self) {
        let file_name = self.model.get_text(self.file_list.get_current_index());
        self.apply_changes(&file_name);
        self.hide();
    }

    /// `UpdateExtra()`: имя = текущий элемент списка; если
    /// `uiFileDialogGlobal.preview`, грузит `preview.image = PIC_Load(name)`
    /// (в т.ч. для пустого имени — квирк оригинала).
    pub fn update_extra(&mut self, gfx: &dyn GraphicsEngine) {
        let file_name = self.model.get_text(self.file_list.get_current_index());
        if self.global.preview {
            self.preview.image = gfx.pic_load(&file_name);
        }
    }

    /// Сменить текущий индекс таблицы (кламп как в `SetCurrentIndex`).
    /// `onChanged` при этом в C не срабатывает — для него есть
    /// [`on_file_list_changed`](Self::on_file_list_changed).
    pub fn set_file_list_current_index(&mut self, idx: i32) {
        let rows = self.model.count();
        self.file_list.set_current_index(idx, rows);
    }

    /// Сработал `fileList.onChanged` (в C привязан к `UpdateExtra`).
    pub fn on_file_list_changed(&mut self, gfx: &dyn GraphicsEngine) {
        self.update_extra(gfx);
    }

    /// Нажатие кнопки по действию: Done → `SaveAndPopMenu`, Cancel → `RejectChanges`.
    pub fn press_button(&mut self, action: ButtonAction) {
        match action {
            ButtonAction::SaveAndPopMenu => self.save_and_pop_menu(),
            ButtonAction::RejectChanges => self.reject_changes(),
        }
    }
}

/// Имя из `ADD_MENU(menu_filedialog, NULL, UI_FileDialog_Menu)`.
pub const ADD_MENU_NAME: &str = "menu_filedialog";
/// Родительское меню из `ADD_MENU(..., NULL, ...)` — нет.
pub const ADD_MENU_PARENT: Option<&str> = None;

/// `UI_FileDialog_Menu()`: `uiFileDialog.Show()`.
pub fn ui_file_dialog_menu(dialog: &mut CMenuFileDialog) {
    dialog.show();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    #[derive(Default)]
    struct FakeFiles {
        by_pattern: HashMap<String, Vec<String>>,
        calls: RefCell<Vec<(String, bool)>>,
    }

    impl FakeFiles {
        fn new(pairs: &[(&str, &[&str])]) -> Self {
            let mut by_pattern = HashMap::new();
            for (p, names) in pairs {
                by_pattern.insert(p.to_string(), names.iter().map(|s| s.to_string()).collect());
            }
            FakeFiles {
                by_pattern,
                calls: RefCell::new(Vec::new()),
            }
        }
    }

    impl FileListEngine for FakeFiles {
        fn get_files_list(&self, pattern: &str, gamedir_only: bool) -> Vec<String> {
            self.calls.borrow_mut().push((pattern.to_string(), gamedir_only));
            self.by_pattern.get(pattern).cloned().unwrap_or_default()
        }
    }

    #[derive(Default)]
    struct FakeGfx {
        loaded: RefCell<Vec<String>>,
        fills: RefCell<Vec<(i32, i32, i32, i32, u32)>>,
        pic_sets: RefCell<Vec<(Himage, u8, u8, u8, u8)>>,
        draws: RefCell<Vec<(Point, Size)>>,
        next_image: RefCell<Himage>,
    }

    impl GraphicsEngine for FakeGfx {
        fn fill_rect(&self, x: i32, y: i32, w: i32, h: i32, color: u32) {
            self.fills.borrow_mut().push((x, y, w, h, color));
        }
        fn pic_set(&self, image: Himage, r: u8, g: u8, b: u8, a: u8) {
            self.pic_sets.borrow_mut().push((image, r, g, b, a));
        }
        fn pic_draw_trans(&self, pos: Point, size: Size) {
            self.draws.borrow_mut().push((pos, size));
        }
        fn pic_load(&self, name: &str) -> Himage {
            self.loaded.borrow_mut().push(name.to_string());
            let mut next = self.next_image.borrow_mut();
            *next += 1;
            *next
        }
    }

    fn dialog_with(patterns: &[&str], files: &FakeFiles) -> CMenuFileDialog {
        let mut d = CMenuFileDialog::new();
        d.global.set_patterns(patterns);
        d.set_model(files);
        d
    }

    #[test]
    fn model_concat_patterns_in_order_gamedironly_true() {
        let files = FakeFiles::new(&[
            ("a/*.tga", &["a/1.tga", "a/2.tga"]),
            ("b/*.tga", &["b/1.tga"]),
        ]);
        let d = dialog_with(&["a/*.tga", "b/*.tga"], &files);
        assert_eq!(d.model.count(), 3);
        assert_eq!(d.model.get_text(0), "a/1.tga");
        assert_eq!(d.model.get_text(1), "a/2.tga");
        assert_eq!(d.model.get_text(2), "b/1.tga");
        assert_eq!(
            *files.calls.borrow(),
            vec![
                ("a/*.tga".to_string(), true),
                ("b/*.tga".to_string(), true)
            ]
        );
    }

    #[test]
    fn model_truncates_each_name_to_94_bytes() {
        let long = "x".repeat(200);
        let files = FakeFiles::new(&[("p", &[&long])]);
        let d = dialog_with(&["p"], &files);
        assert_eq!(d.model.get_text(0), "x".repeat(94));
    }

    #[test]
    fn model_cap_breaks_inner_only_outer_patterns_still_queried() {
        // Квирк C: break по i>=UI_MAXGAMES — только внутренний цикл.
        let many_a: Vec<String> = (0..600).map(|i| format!("a/{i}.tga")).collect();
        let many_b: Vec<String> = (0..600).map(|i| format!("b/{i}.tga")).collect();
        let mut by_pattern = HashMap::new();
        by_pattern.insert("a/*".to_string(), many_a);
        by_pattern.insert("b/*".to_string(), many_b);
        let files = FakeFiles {
            by_pattern,
            calls: RefCell::new(Vec::new()),
        };
        let d = dialog_with(&["a/*", "b/*"], &files);
        assert_eq!(d.model.count(), UI_MAXGAMES as i32);
        assert_eq!(d.model.get_text(0), "a/0.tga");
        assert_eq!(d.model.get_text(599), "a/599.tga");
        assert_eq!(d.model.get_text(600), "b/0.tga");
        assert_eq!(d.model.get_text(1023), "b/423.tga");
        // Второй паттерн всё равно запрошен у движка.
        assert_eq!(files.calls.borrow().len(), 2);
    }

    #[test]
    fn get_text_off_by_one_and_stale_slots() {
        let files = FakeFiles::new(&[("p", &["one", "two"])]);
        let mut d = dialog_with(&["p"], &files);
        // line == count допустим (проверка в C — `line > count`).
        assert_eq!(d.model.get_text(2), "");
        assert_eq!(d.model.get_text(3), "");
        assert_eq!(d.model.get_text(-1), "");
        // Переобновление меньшим списком: слоты не чистятся, get_text(count) = stale.
        let files2 = FakeFiles::new(&[("p", &["only"])]);
        d.set_model(&files2);
        assert_eq!(d.model.count(), 1);
        assert_eq!(d.model.get_text(0), "only");
        assert_eq!(d.model.get_text(1), "two"); // устаревшая строка
        assert_eq!(d.model.get_text(2), "");
    }

    #[test]
    fn fresh_model_count_is_ui_maxgames_like_c_constructor() {
        let m = FileListModel::new();
        assert_eq!(m.count(), UI_MAXGAMES as i32);
        assert_eq!(m.get_text(0), "");
    }

    #[test]
    fn unset_pattern_slot_is_queried_as_empty_string() {
        // Зеркалит вызывающий код TouchButtons: npatterns=7 при 6 заполненных.
        let files = FakeFiles::new(&[("p0", &["f.tga"])]);
        let mut d = CMenuFileDialog::new();
        d.global.set_pattern(0, "p0");
        d.global.npatterns = 7;
        d.set_model(&files);
        let calls = files.calls.borrow();
        assert_eq!(calls.len(), 7);
        assert_eq!(calls[6].0, "");
        assert_eq!(d.model.count(), 1);
    }

    #[test]
    fn apply_changes_truncates_to_255_and_callbacks_on_original() {
        let mut d = CMenuFileDialog::new();
        let seen = Rc::new(RefCell::new(Vec::new()));
        let seen2 = Rc::clone(&seen);
        d.global.set_callback(move |ok| seen2.borrow_mut().push(ok));
        d.global.valid = true;

        let long = "y".repeat(300);
        d.apply_changes(&long);
        assert_eq!(d.global.result_string(), "y".repeat(255));
        assert!(!d.global.valid);
        assert_eq!(*seen.borrow(), vec![true]); // по исходному имени, не по result

        d.apply_changes("");
        assert_eq!(d.global.result_string(), "");
        assert_eq!(*seen.borrow(), vec![true, false]);
    }

    #[test]
    fn apply_changes_without_callback_does_not_panic() {
        let mut d = CMenuFileDialog::new();
        d.apply_changes("some/file.tga"); // NULL callback в C упал бы
        assert_eq!(d.global.result_string(), "some/file.tga");
        assert!(!d.global.valid);
    }

    #[test]
    fn reject_changes_applies_empty_and_hides() {
        let mut d = CMenuFileDialog::new();
        let seen = Rc::new(RefCell::new(Vec::new()));
        let seen2 = Rc::clone(&seen);
        d.global.set_callback(move |ok| seen2.borrow_mut().push(ok));
        d.show();
        d.reject_changes();
        assert_eq!(d.global.result_string(), "");
        assert_eq!(*seen.borrow(), vec![false]);
        assert!(!d.visible);
    }

    #[test]
    fn save_and_pop_uses_current_index_and_hides() {
        let files = FakeFiles::new(&[("p", &["one.tga", "two.tga", "three.tga"])]);
        let mut d = dialog_with(&["p"], &files);
        let seen = Rc::new(RefCell::new(Vec::new()));
        let seen2 = Rc::clone(&seen);
        d.global.set_callback(move |ok| seen2.borrow_mut().push(ok));
        d.set_file_list_current_index(1);
        d.show();
        d.save_and_pop_menu();
        assert_eq!(d.global.result_string(), "two.tga");
        assert_eq!(*seen.borrow(), vec![true]);
        assert!(!d.visible);
    }

    #[test]
    fn save_and_pop_on_empty_list_callbacks_false() {
        let files = FakeFiles::new(&[]);
        let mut d = dialog_with(&["p"], &files);
        let seen = Rc::new(RefCell::new(Vec::new()));
        let seen2 = Rc::clone(&seen);
        d.global.set_callback(move |ok| seen2.borrow_mut().push(ok));
        d.save_and_pop_menu();
        assert_eq!(*seen.borrow(), vec![false]);
    }

    #[test]
    fn update_extra_loads_only_when_preview_enabled() {
        let files = FakeFiles::new(&[("p", &["one.tga", "two.tga"])]);
        let gfx = FakeGfx::default();
        let mut d = dialog_with(&["p"], &files);

        d.global.preview = false;
        d.update_extra(&gfx);
        assert!(gfx.loaded.borrow().is_empty());
        assert_eq!(d.preview.image, 0);

        d.global.preview = true;
        d.set_file_list_current_index(1);
        d.update_extra(&gfx);
        assert_eq!(*gfx.loaded.borrow(), vec!["two.tga".to_string()]);
        assert_eq!(d.preview.image, 1);
    }

    #[test]
    fn update_extra_loads_empty_name_when_preview_and_list_empty() {
        // Квирк C: PIC_Load("") всё равно вызывается.
        let files = FakeFiles::new(&[]);
        let gfx = FakeGfx::default();
        let mut d = dialog_with(&["p"], &files);
        d.global.preview = true;
        d.update_extra(&gfx);
        assert_eq!(*gfx.loaded.borrow(), vec!["".to_string()]);
    }

    #[test]
    fn init_layout_flags_model_and_items() {
        let files = FakeFiles::new(&[("touch/*.tga", &["touch/a.tga"])]);
        let gfx = FakeGfx::default();
        let mut d = CMenuFileDialog::new();
        d.global.set_patterns(&["touch/*.tga"]);
        d.global.preview = true;

        d.init(&files, &gfx);

        assert!(d.file_list.flags & QMF_DROPSHADOW != 0);
        assert!(d.file_list.has_model);
        assert!(d.file_list.on_changed_is_update_extra);
        assert_eq!(d.file_list.rect, Rect::new(360, 230, -20, 465));
        assert_eq!(d.preview.pos, Point { x: 72, y: 380 });
        assert_eq!(d.preview.size, Size { w: 196, h: 196 });
        // SetModel в C сразу вызывает Update:
        assert_eq!(d.model.count(), 1);
        assert_eq!(d.model.get_text(0), "touch/a.tga");
        // UpdateExtra в _Init при preview=true грузит текущий (0-й) файл:
        assert_eq!(*gfx.loaded.borrow(), vec!["touch/a.tga".to_string()]);
        assert_eq!(
            d.items,
            vec![
                MenuItemKind::Background,
                MenuItemKind::Button(ButtonAction::SaveAndPopMenu),
                MenuItemKind::Button(ButtonAction::RejectChanges),
                MenuItemKind::Preview,
                MenuItemKind::FileList,
            ]
        );
        assert_eq!(d.buttons[0].name, "Done");
        assert_eq!(d.buttons[0].status_text, "Use selected file");
        assert_eq!(d.buttons[0].pic, PC_DONE);
        assert_eq!(d.buttons[1].name, "GameUI_Cancel");
        assert_eq!(d.buttons[1].status_text, "Cancel file selection");
        assert_eq!(d.buttons[1].pic, PC_CANCEL);
        assert_eq!(ADD_MENU_NAME, "menu_filedialog");
        assert_eq!(ADD_MENU_PARENT, None);
    }

    #[test]
    fn vid_init_sets_preview_visibility_from_global() {
        let mut d = CMenuFileDialog::new();
        d.global.preview = true;
        d.vid_init();
        assert!(d.preview.visible);
        d.global.preview = false;
        d.vid_init();
        assert!(!d.preview.visible);
    }

    #[test]
    fn preview_draw_sequence_matches_c() {
        let gfx = FakeGfx::default();
        let mut p = Preview::default();
        p.set_rect(72, 380, 196, 196);
        p.image = 42;
        p.draw(&gfx);
        assert_eq!(
            *gfx.fills.borrow(),
            vec![
                (70, 378, 200, 200, 0xFFC0_C0C0),
                (72, 380, 196, 196, 0xFF80_8080),
            ]
        );
        assert_eq!(*gfx.pic_sets.borrow(), vec![(42, 255, 255, 255, 255)]);
        assert_eq!(
            *gfx.draws.borrow(),
            vec![(Point { x: 72, y: 380 }, Size { w: 196, h: 196 })]
        );
    }

    #[test]
    fn ui_file_dialog_menu_shows() {
        let mut d = CMenuFileDialog::new();
        ui_file_dialog_menu(&mut d);
        assert!(d.visible);
    }

    #[test]
    fn set_current_index_clamps_like_table_including_rows_quirk() {
        let files = FakeFiles::new(&[("p", &["a", "b"])]);
        let mut d = dialog_with(&["p"], &files);
        d.set_file_list_current_index(-5);
        assert_eq!(d.file_list.get_current_index(), 0);
        d.set_file_list_current_index(99);
        // bound(0, idx, rows): rows допустим (off-by-one CMenuTable).
        assert_eq!(d.file_list.get_current_index(), 2);
        // get_text при этом даёт "" для свежего слота — SaveAndPopMenu не упадёт.
        d.save_and_pop_menu();
        assert_eq!(d.global.result_string(), "");
    }

    #[test]
    fn press_button_dispatches_actions() {
        let files = FakeFiles::new(&[("p", &["a.tga"])]);
        let mut d = dialog_with(&["p"], &files);
        d.press_button(ButtonAction::SaveAndPopMenu);
        assert_eq!(d.global.result_string(), "a.tga");
        assert!(!d.visible);
        d.show();
        d.press_button(ButtonAction::RejectChanges);
        assert_eq!(d.global.result_string(), "");
        assert!(!d.visible);
    }

    #[test]
    fn q_strncpy_semantics() {
        let mut dst = [b'Z'; 8];
        assert_eq!(q_strncpy(&mut dst, "abc"), 3);
        assert_eq!(fixed_to_string(&dst), "abc");
        assert_eq!(q_strncpy(&mut dst, "0123456789"), 7);
        assert_eq!(fixed_to_string(&dst), "0123456");
        let mut empty: [u8; 0] = [];
        assert_eq!(q_strncpy(&mut empty, "abc"), 0);
    }

    #[test]
    fn art_constants_preserved() {
        assert_eq!(ART_BANNER, "gfx/shell/head_touchoptions");
        assert_eq!(ART_GAMMA, "gfx/shell/gamma");
    }
}
