//! Порт `xash3d/mainui/menus/Controls.cpp` — меню переназначения клавиш
//! (Keyboard Controls), 428 строк C++.
//!
//! Реальная логика сохранена: парсинг `gfx/shell/kb_act.lst` в модель
//! таблицы (cmd / key1 / key2), поиск двух биндов команды со swap,
//! unbind по case-sensitive префиксу, grab-mode («press a key»),
//! сброс к дефолту из `kb_def.lst`, cancel через `exec keyboard`.
//! Все зависимости от движка/фреймворка меню — через локальные треиты
//! [`ControlsEngine`] / [`ControlsUi`] (dedup при интеграции с
//! каноническими `EngFuncs` / `CMenuFramework`).

/// Баннер меню (`#define ART_BANNER`).
pub const ART_BANNER: &str = "gfx/shell/head_controls";
/// Список команд действий (`CMenuKeysModel::Update`).
pub const KB_ACT_PATH: &str = "gfx/shell/kb_act.lst";
/// Список дефолтных биндов (`CMenuControls::ResetKeysList`); в C текст
/// ошибки при его отсутствии ошибочно называет `kb_act.lst` — как в оригинале.
pub const KB_DEF_PATH: &str = "gfx/shell/kb_def.lst";
/// Размер таблиц модели (`#define MAX_KEYS 256`); также число кодов клавиш,
/// сканируемых при поиске биндов (цикл `i < 256`).
pub const MAX_KEYS: usize = 256;

/// `K_ESCAPE` (`engine/keydefs.h`) — dedup.
pub const K_ESCAPE: i32 = 27;

// Индексы кнопок из `enum EDefaultBtns` (`mainui/BtnsBMPTable.h`) — dedup,
// здесь только используемые этим меню.
pub const PC_CANCEL: i32 = 14;
pub const PC_DONE: i32 = 19;
pub const PC_USE_DEFAULTS: i32 = 21;
pub const PC_ADV_CONTROLS: i32 = 25;

/// `DLG_X` из `mainui/BaseMenu.h`: `((uiStatic.width - 640) / 2 - 192)`.
/// Деление `i32` в Rust усекает к нулю, как в C.
pub fn dlg_x(ui_width: i32) -> i32 {
    (ui_width - 640) / 2 - 192
}

/// Подмножество `uiStatic_t` (`mainui/BaseMenu.h`), нужное `_VidInit` — dedup.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UiStaticOffsets {
    pub width: i32,
    pub x_offset: i32,
    pub y_offset: i32,
}

/// Минимальный прямоугольник элемента фреймворка (`SetRect`/`pos`) — dedup.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Звуки, используемые этим меню (`uiSound*` из `mainui/BaseMenu.cpp`) — dedup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiSound {
    /// `uiSoundLaunch` (в `CS16CLIENT`-ветке путь другой — решает интегратор).
    Launch,
    /// `uiSoundBuzz`.
    Buzz,
    /// `uiSoundKey`.
    Key,
    /// `uiSoundRemoveKey`.
    RemoveKey,
}

impl UiSound {
    pub fn path(self) -> &'static str {
        match self {
            UiSound::Launch => "media/launch_select2.wav",
            UiSound::Buzz => "media/launch_deny2.wav",
            UiSound::Key => "media/launch_select1.wav",
            UiSound::RemoveKey => "media/launch_deny1.wav",
        }
    }
}

/// Движковые вызовы, которые делает `Controls.cpp` (`EngFuncs::*`,
/// `Con_Printf/Con_DPrintf`, `PlayLocalSound`, `PIC_Load`, локализация `L`)
/// — dedup: при интеграции заменить каноническим `EngFuncs`.
///
/// Семантика `NULL` в C: `key_get_binding` / `keynum_to_string` /
/// `com_load_file` возвращают `None`; пустой бинд — `Some("")`.
/// Освобождение файла (`COM_FreeFile`) в Rust — обычный drop строки.
pub trait ControlsEngine {
    /// `KEY_GetBinding(key)`.
    fn key_get_binding(&self, key: i32) -> Option<String>;
    /// `KEY_SetBinding(key, binding)`.
    fn key_set_binding(&mut self, key: i32, binding: &str);
    /// `KeynumToString(key)`.
    fn keynum_to_string(&self, key: i32) -> Option<String>;
    /// `ClientCmd(immediate, cmd)` — в файле везде `TRUE`.
    fn client_cmd(&mut self, immediate: bool, cmd: &str);
    /// `COM_LoadFile(path, NULL)` — владеемое содержимое файла.
    fn com_load_file(&self, path: &str) -> Option<String>;
    /// `PIC_Load(path)`.
    fn pic_load(&mut self, path: &str);
    /// `PlayLocalSound(sound)`.
    fn play_local_sound(&mut self, sound: UiSound);
    /// `Con_Printf`.
    fn con_printf(&mut self, msg: &str);
    /// `Con_DPrintf`.
    fn con_dprintf(&mut self, msg: &str);
    /// Локализация `L(token)`; по умолчанию — сама строка.
    fn localize(&self, token: &str) -> String {
        token.to_owned()
    }
}

/// Взаимодействие с фреймворком меню (`CMenuFramework`, message box'ы) — dedup.
/// Все методы по умолчанию — no-op, чтобы меню можно было тестировать без UI.
pub trait ControlsUi {
    /// `CMenuFramework::Show()` (`UI_Controls_Menu`).
    fn show_menu(&mut self) {}
    /// `Hide()` (`Cancel`, `SaveAndPopMenu`).
    fn hide_menu(&mut self) {}
    /// `msgBox1.Show()` — диалог «Press a key or button».
    fn show_grab_box(&mut self) {}
    /// `msgBox1.Hide()`.
    fn hide_grab_box(&mut self) {}
    /// `msgBox2.MakeOpenEvent()` — подтверждение «Use defaults».
    fn show_defaults_box(&mut self) {}
    /// `SaveAndPopMenu()` фреймворка (кнопка OK).
    fn save_and_pop_menu(&mut self) {}
    /// `UI_AdvControls_Menu` (кнопка Adv controls).
    fn open_adv_controls(&mut self) {}
}

impl ControlsUi for () {}

fn is_single_char_token(c: u8) -> bool {
    matches!(c, b'{' | b'}' | b')' | b'(' | b'\'' | b',')
}

/// Порт `COM_ParseFile` (`engine/common/common.c`) — dedup: возвращает
/// `(token, новая_позиция)` или `None` на EOF. Правила оригинала:
/// пропуск байтов `<= ' '`, пропуск `//`-комментариев в начале токена,
/// кавычки (с `\"` внутри), одиночные `{ } ( ) ' ,`, иначе обычное слово
/// до байта `<= 32` или одиночного разделителя (разделитель не съедается).
/// Отличие от C: токен буфера `[1024]` в вызывающем коде не ограничен
/// здесь — обрезку делают места хранения (как `snprintf`/`Q_strncpy`).
pub fn com_parse_file(data: &str, pos: usize) -> Option<(String, usize)> {
    let bytes = data.as_bytes();
    let mut p = pos;
    // skipwhite + skip // comments
    loop {
        while p < bytes.len() && bytes[p] <= b' ' {
            p += 1;
        }
        if p >= bytes.len() {
            return None;
        }
        if bytes[p] == b'/' && p + 1 < bytes.len() && bytes[p + 1] == b'/' {
            while p < bytes.len() && bytes[p] != b'\n' {
                p += 1;
            }
            continue;
        }
        break;
    }
    let c = bytes[p];
    if c == b'"' {
        p += 1;
        let mut token: Vec<u8> = Vec::new();
        loop {
            if p >= bytes.len() {
                // неожиданный конец строки: C возвращает накопившийся токен
                return Some((String::from_utf8_lossy(&token).into_owned(), p));
            }
            let ch = bytes[p];
            p += 1;
            if ch == b'\\' && p < bytes.len() && bytes[p] == b'"' {
                token.push(b'"');
                p += 1;
                continue;
            }
            if ch == b'"' {
                return Some((String::from_utf8_lossy(&token).into_owned(), p));
            }
            token.push(ch);
        }
    }
    if is_single_char_token(c) {
        return Some(((c as char).to_string(), p + 1));
    }
    // обычное слово
    let mut token: Vec<u8> = Vec::new();
    loop {
        token.push(bytes[p]);
        p += 1;
        if p >= bytes.len() {
            break;
        }
        let next = bytes[p];
        if is_single_char_token(next) || next <= b' ' {
            break;
        }
    }
    Some((String::from_utf8_lossy(&token).into_owned(), p))
}

/// `stricmp` (ASCII-регистронезависимо; в C — локально-зависимый `stricmp`).
fn eq_ignore_case(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// `!strnicmp(s, prefix, prefix.len())` для байтовых префиксов.
fn starts_with_ignore_case(s: &str, prefix: &str) -> bool {
    let (s, prefix) = (s.as_bytes(), prefix.as_bytes());
    s.len() >= prefix.len()
        && s[..prefix.len()]
            .iter()
            .zip(prefix.iter())
            .all(|(x, y)| x.eq_ignore_ascii_case(y))
}

/// Обрезка как `snprintf(buf, size, ...)` / `Q_strncpy(buf, size)`:
/// максимум `size - 1` символов.
fn trunc_c(s: &str, size: usize) -> String {
    if size == 0 {
        return String::new();
    }
    s.chars().take(size - 1).collect()
}

/// `snprintf(name[i], 64, "^6%s^7", ...)`.
fn format_row_name(display: &str) -> String {
    trunc_c(&format!("^6{}^7", display), 64)
}

/// `snprintf(firstKey/secondKey[i], 20, "^5%s^7"/"^3%s^7", str)`:
/// мышиные клавиши (`MOUSE*`, `strnicmp(...,5)`) — цветом `^5`, прочие — `^3`.
fn format_key_cell(key_name: &str) -> String {
    let color = if starts_with_ignore_case(key_name, "MOUSE") {
        "^5"
    } else {
        "^3"
    };
    trunc_c(&format!("{}{}^7", color, key_name), 20)
}

/// Команда бинда из grab-mode / reset: `bind "<key>" "<cmd>"\n`
/// (`snprintf(cmd[4096], ...)`).
fn format_bind_cmd(key_name: &str, bind_name: &str) -> String {
    trunc_c(&format!("bind \"{}\" \"{}\"\n", key_name, bind_name), 4096)
}

/// `CMenuControls::GetKeyBindings`: первые два кода клавиш (0..256), чьё
/// `KEY_GetBinding` регистронезависимо равно `command`; если найдены оба —
/// swap (итог `[второй, первый]`). Ненайденные слоты — `-1`.
pub fn get_key_bindings<E: ControlsEngine>(command: &str, eng: &mut E) -> [i32; 2] {
    let mut two_keys = [-1i32; 2];
    let mut count = 0usize;
    for i in 0..256 {
        let Some(b) = eng.key_get_binding(i) else {
            continue;
        };
        if eq_ignore_case(command, &b) {
            two_keys[count] = i;
            count += 1;
            if count == 2 {
                break;
            }
        }
    }
    if two_keys[0] != -1 && two_keys[1] != -1 {
        two_keys.swap(0, 1);
    }
    two_keys
}

/// `CMenuControls::UnbindCommand`: снимает бинд со всех клавиш, чей
/// `KEY_GetBinding` начинается с `command` (`strncmp` — регистрозависим,
/// длина = `strlen(command)`; пустая команда снимает всё).
pub fn unbind_command<E: ControlsEngine>(command: &str, eng: &mut E) {
    for i in 0..256 {
        let Some(b) = eng.key_get_binding(i) else {
            continue;
        };
        if b.starts_with(command) {
            eng.key_set_binding(i, "");
        }
    }
}

/// Модель таблицы клавиш (`CMenuKeysModel`): фиксированные массивы
/// `name/keysBind[64]`, `firstKey/secondKey[20]` на `MAX_KEYS` строк.
/// В C `name` при `Update` не обнуляется (остаётся мусор до перезаписи
/// строки) — здесь повторено: очищаются только bind/key-ячейки.
#[derive(Debug, Clone)]
pub struct MenuKeysModel {
    pub name: Vec<String>,
    pub keys_bind: Vec<String>,
    pub first_key: Vec<String>,
    pub second_key: Vec<String>,
    pub num_items: i32,
}

impl Default for MenuKeysModel {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuKeysModel {
    pub fn new() -> Self {
        MenuKeysModel {
            name: vec![String::new(); MAX_KEYS],
            keys_bind: vec![String::new(); MAX_KEYS],
            first_key: vec![String::new(); MAX_KEYS],
            second_key: vec![String::new(); MAX_KEYS],
            num_items: 0,
        }
    }

    /// `GetRows()`.
    pub fn get_rows(&self) -> i32 {
        self.num_items
    }

    /// `GetColumns()` — всегда 3 (cmd, key1, key2).
    pub fn get_columns(&self) -> i32 {
        3
    }

    fn row_index(line: i32) -> Option<usize> {
        usize::try_from(line).ok().filter(|&i| i < MAX_KEYS)
    }

    /// `GetCellText(line, column)`: 0 — name, 1 — firstKey, 2 — secondKey,
    /// прочие колонки — `None` (в C `NULL`). В отличие от C, выход
    /// `line` за `[0, MAX_KEYS)` — `None`, а не UB.
    pub fn get_cell_text(&self, line: i32, column: i32) -> Option<&str> {
        let i = Self::row_index(line)?;
        match column {
            0 => Some(&self.name[i]),
            1 => Some(&self.first_key[i]),
            2 => Some(&self.second_key[i]),
            _ => None,
        }
    }

    /// `IsLineUsable(line)`: `keysBind[line][0] != 0` (выход за диапазон — `false`).
    pub fn is_line_usable(&self, line: i32) -> bool {
        match Self::row_index(line) {
            Some(i) => !self.keys_bind[i].is_empty(),
            None => false,
        }
    }

    /// `IsCellTextWrapped(line, column)` — колонка игнорируется, как в C.
    pub fn is_cell_text_wrapped(&self, line: i32, _column: i32) -> bool {
        self.is_line_usable(line)
    }

    fn display_name<E: ControlsEngine>(eng: &E, token: &str) -> String {
        if token.starts_with('#') {
            eng.localize(token)
        } else {
            token.to_owned()
        }
    }

    /// `CMenuKeysModel::Update`: читает `kb_act.lst` токенами по два
    /// (`blank <label>` — разделитель, иначе `<command> <label>`).
    /// Отсутствующий файл: `num_items = 0` и сообщение в консоль (старые
    /// строки в массивах при этом сохраняются, как в C).
    /// Отличие от C: больше `MAX_KEYS` строк не пишется (в C — переполнение).
    pub fn update<E: ControlsEngine>(&mut self, eng: &mut E) {
        let Some(content) = eng.com_load_file(KB_ACT_PATH) else {
            self.num_items = 0;
            eng.con_printf("UI_Parse_KeysList: kb_act.lst not found\n");
            return;
        };
        for s in &mut self.keys_bind {
            s.clear();
        }
        for s in &mut self.first_key {
            s.clear();
        }
        for s in &mut self.second_key {
            s.clear();
        }

        let mut pos = 0usize;
        let mut i = 0usize;
        while let Some((token, next)) = com_parse_file(&content, pos) {
            pos = next;
            if i >= MAX_KEYS {
                break;
            }
            if eq_ignore_case(&token, "blank") {
                let Some((label, next)) = com_parse_file(&content, pos) else {
                    break;
                };
                pos = next;
                self.name[i] = format_row_name(&Self::display_name(eng, &label));
                self.keys_bind[i].clear();
                self.first_key[i].clear();
                self.second_key[i].clear();
                i += 1;
            } else {
                let keys = get_key_bindings(&token, eng);
                self.keys_bind[i] = trunc_c(&token, 64);
                let Some((label, next)) = com_parse_file(&content, pos) else {
                    break;
                };
                pos = next;
                self.name[i] = format_row_name(&Self::display_name(eng, &label));
                if keys[0] == keys[1] {
                    eng.con_dprintf(&format!("{} {}\n", keys[0], keys[1]));
                }
                if keys[0] != -1 {
                    if let Some(s) = eng.keynum_to_string(keys[0]) {
                        self.first_key[i] = format_key_cell(&s);
                    } else {
                        self.first_key[i].clear();
                    }
                }
                if keys[1] != -1 {
                    if let Some(s) = eng.keynum_to_string(keys[1]) {
                        self.second_key[i] = format_key_cell(&s);
                    } else {
                        self.second_key[i].clear();
                    }
                }
                i += 1;
            }
        }
        self.num_items = i as i32;
        // COM_FreeFile(content) — drop строки.
    }
}

/// Колонка таблицы (`SetupColumn`) — минимум для `_Init`, dedup.
#[derive(Debug, Clone, PartialEq)]
pub struct TableColumn {
    pub index: i32,
    pub title: String,
    pub width: f32,
}

/// Действие кнопки меню (колбэки из `_Init`) — dedup с фреймворком.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuButtonAction {
    /// `PC_USE_DEFAULTS` → открыть `msgBox2` (YesNo, onPositive = ResetKeysList).
    OpenDefaults,
    /// `PC_ADV_CONTROLS` → `UI_AdvControls_Menu`.
    AdvControls,
    /// `PC_DONE` → `SaveAndPopMenu`.
    Ok,
    /// `PC_CANCEL` → `Cancel`.
    Cancel,
}

/// Кнопка, добавленная в `_Init` (`AddButton`) — dedup.
#[derive(Debug, Clone, PartialEq)]
pub struct MenuButtonSpec {
    pub label: String,
    pub hint: String,
    pub button_id: i32,
    pub action: MenuButtonAction,
}

/// `CMenuControls` (единственный экземпляр `uiControls` в C; здесь —
/// обычный владелец, глобалку ставит интегратор).
#[derive(Debug, Clone)]
pub struct MenuControls {
    pub keys_list_model: MenuKeysModel,
    /// Текущий индекс таблицы (`keysList.GetCurrentIndex()`).
    pub current_index: i32,
    pub banner_picture: String,
    pub keys_list_rect: Rect,
    pub keys_list_columns: Vec<TableColumn>,
    /// `msgBox1` («Press a key or button»).
    pub grab_message: String,
    pub grab_rect: Rect,
    pub grab_linked: bool,
    pub grab_visible: bool,
    /// `msgBox2` (подтверждение сброса).
    pub defaults_message: String,
    pub defaults_linked: bool,
    pub defaults_visible: bool,
    pub buttons: Vec<MenuButtonSpec>,
    pub shown: bool,
}

impl Default for MenuControls {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuControls {
    pub fn new() -> Self {
        MenuControls {
            keys_list_model: MenuKeysModel::new(),
            current_index: 0,
            banner_picture: String::new(),
            keys_list_rect: Rect::default(),
            keys_list_columns: Vec::new(),
            grab_message: String::new(),
            grab_rect: Rect::default(),
            grab_linked: false,
            grab_visible: false,
            defaults_message: String::new(),
            defaults_linked: false,
            defaults_visible: false,
            buttons: Vec::new(),
            shown: false,
        }
    }

    pub fn get_current_index(&self) -> i32 {
        self.current_index
    }

    pub fn set_current_index(&mut self, index: i32) {
        self.current_index = index;
    }

    fn current_bind_name(&self) -> String {
        match MenuKeysModel::row_index(self.current_index) {
            Some(i) => self.keys_list_model.keys_bind[i].clone(),
            None => String::new(),
        }
    }

    /// `GetKeyBindings` (static-член C) — делегирует свободной функции.
    pub fn get_key_bindings<E: ControlsEngine>(command: &str, eng: &mut E) -> [i32; 2] {
        get_key_bindings(command, eng)
    }

    /// `CMenuControls::UnbindCommand` — делегирует свободной функции.
    pub fn unbind_command<E: ControlsEngine>(command: &str, eng: &mut E) {
        unbind_command(command, eng);
    }

    /// `UI_Controls_Menu`: `uiControls.Show()`.
    pub fn show<U: ControlsUi>(&mut self, ui: &mut U) {
        ui.show_menu();
        self.shown = true;
    }

    /// `Cancel`: `exec keyboard` + скрыть меню.
    pub fn cancel<E: ControlsEngine, U: ControlsUi>(&mut self, eng: &mut E, ui: &mut U) {
        eng.client_cmd(true, "exec keyboard\n");
        ui.hide_menu();
        self.shown = false;
    }

    /// `SaveAndPopMenu` фреймворка (колбэк кнопки OK).
    pub fn save_and_pop_menu<U: ControlsUi>(&mut self, ui: &mut U) {
        ui.save_and_pop_menu();
        self.shown = false;
    }

    /// `EnterGrabMode`: для пустой строки — buzz; иначе, если у команды
    /// два бинда (`keys[1] != -1` после swap), снять их все, показать
    /// grab-диалог и сыграть `uiSoundKey`. При одном бинде существующий
    /// не снимается (первый бинд останется вторым) — как в оригинале.
    pub fn enter_grab_mode<E: ControlsEngine, U: ControlsUi>(&mut self, eng: &mut E, ui: &mut U) {
        if !self.keys_list_model.is_line_usable(self.current_index) {
            eng.play_local_sound(UiSound::Buzz);
            return;
        }
        let bind_name = self.current_bind_name();
        let keys = get_key_bindings(&bind_name, eng);
        if keys[1] != -1 {
            unbind_command(&bind_name, eng);
        }
        self.grab_visible = true;
        ui.show_grab_box();
        eng.play_local_sound(UiSound::Key);
    }

    /// `UnbindEntry`: пустая строка — buzz; иначе снять бинд команды,
    /// сыграть `uiSoundRemoveKey` и перечитать модель.
    pub fn unbind_entry<E: ControlsEngine>(&mut self, eng: &mut E) {
        if !self.keys_list_model.is_line_usable(self.current_index) {
            eng.play_local_sound(UiSound::Buzz);
            return;
        }
        let bind_name = self.current_bind_name();
        unbind_command(&bind_name, eng);
        eng.play_local_sound(UiSound::RemoveKey);
        self.keys_list_model.update(eng);
    }

    /// `ResetKeysList`: читает `kb_def.lst` токенами по два (`<key> <cmd>`),
    /// для каждой пары снимает бинд команды и выполняет `bind "<key>" "<cmd>"`.
    /// Пара `\\` в начале ключа сворачивается в один `\` (и обрезает остаток
    /// ключа, как `key[1] = '\0'` в C). Файла нет — то же сообщение, что в
    /// `Update` (в C оно ошибочно про `kb_act.lst`), и без обновления модели.
    pub fn reset_keys_list<E: ControlsEngine>(&mut self, eng: &mut E) {
        let Some(content) = eng.com_load_file(KB_DEF_PATH) else {
            eng.con_printf("UI_Parse_KeysList: kb_act.lst not found\n");
            return;
        };
        let mut pos = 0usize;
        while let Some((token, next)) = com_parse_file(&content, pos) {
            pos = next;
            let mut key = trunc_c(&token, 32);
            let Some((cmd_token, next)) = com_parse_file(&content, pos) else {
                break;
            };
            pos = next;
            if key.as_bytes().starts_with(b"\\\\") {
                key = "\\".to_owned();
            }
            unbind_command(&cmd_token, eng);
            let cmd = format_bind_cmd(&key, &cmd_token);
            eng.client_cmd(true, &cmd);
        }
        self.keys_list_model.update(eng);
    }

    /// Положительный ответ `msgBox2` (`onPositive = ResetKeysList`).
    pub fn confirm_defaults<E: ControlsEngine>(&mut self, eng: &mut E) {
        self.defaults_visible = false;
        self.reset_keys_list(eng);
    }

    /// `CGrabKeyMessageBox::KeyUp`: `` ` ``/`~` — buzz и отмена;
    /// `K_ESCAPE` — отмена без бинда; остальное — `bind "<key>" "<cmd>"`.
    /// Во всех ветках кроме buzz: обновить модель, скрыть диалог,
    /// сыграть `uiSoundLaunch`, вернуть `true`.
    /// Отличие от C: неизвестный `KeynumToString` даёт пустое имя
    /// (в C `snprintf("%s", NULL)` — UB/«(null)» у glibc).
    pub fn grab_key_up<E: ControlsEngine, U: ControlsUi>(
        &mut self,
        key: i32,
        eng: &mut E,
        ui: &mut U,
    ) -> bool {
        if key == '`' as i32 || key == '~' as i32 {
            self.grab_visible = false;
            ui.hide_grab_box();
            eng.play_local_sound(UiSound::Buzz);
            return true;
        } else if key != K_ESCAPE {
            let bind_name = self.current_bind_name();
            let key_name = eng.keynum_to_string(key).unwrap_or_default();
            let cmd = format_bind_cmd(&key_name, &bind_name);
            eng.client_cmd(true, &cmd);
        }
        self.keys_list_model.update(eng);
        self.grab_visible = false;
        ui.hide_grab_box();
        eng.play_local_sound(UiSound::Launch);
        true
    }

    /// `CMenuKeysModel::OnActivateEntry(line)` — `line` игнорируется,
    /// используется текущий индекс таблицы, как в C (`uiControls` глобал).
    pub fn on_activate_entry<E: ControlsEngine, U: ControlsUi>(
        &mut self,
        _line: i32,
        eng: &mut E,
        ui: &mut U,
    ) {
        self.enter_grab_mode(eng, ui);
    }

    /// `CMenuKeysModel::OnDeleteEntry(line)` — аналогично, `line` не используется.
    pub fn on_delete_entry<E: ControlsEngine>(&mut self, _line: i32, eng: &mut E) {
        self.unbind_entry(eng);
    }

    /// Диспетчер колбэков кнопок из `_Init`.
    pub fn activate_button<E: ControlsEngine, U: ControlsUi>(
        &mut self,
        action: MenuButtonAction,
        eng: &mut E,
        ui: &mut U,
    ) {
        match action {
            MenuButtonAction::OpenDefaults => {
                self.defaults_visible = true;
                ui.show_defaults_box();
            }
            MenuButtonAction::AdvControls => {
                ui.open_adv_controls();
            }
            MenuButtonAction::Ok => self.save_and_pop_menu(ui),
            MenuButtonAction::Cancel => self.cancel(eng, ui),
        }
    }

    /// `_Init`: баннер, таблица (прямоугольник и 3 колонки), оба диалога
    /// и порядок добавления элементов/кнопок — как в C (background, banner,
    /// Use defaults, Adv controls, OK, Cancel, keysList).
    pub fn init<E: ControlsEngine>(&mut self, eng: &E) {
        self.banner_picture = ART_BANNER.to_owned();

        self.keys_list_rect = Rect {
            x: 360,
            y: 230,
            width: -20,
            height: 465,
        };
        self.keys_list_columns = vec![
            TableColumn {
                index: 0,
                title: eng.localize("GameUI_Action"),
                width: 0.50,
            },
            TableColumn {
                index: 1,
                title: eng.localize("GameUI_KeyButton"),
                width: 0.25,
            },
            TableColumn {
                index: 2,
                title: eng.localize("GameUI_Alternate"),
                width: 0.25,
            },
        ];

        self.grab_message = eng.localize("Press a key or button");
        self.grab_linked = true;

        self.defaults_message = eng.localize("GameUI_KeyboardSettingsText");
        self.defaults_linked = true;

        self.buttons = vec![
            MenuButtonSpec {
                label: eng.localize("GameUI_UseDefaults"),
                hint: eng.localize("GameUI_KeyboardSettingsText"),
                button_id: PC_USE_DEFAULTS,
                action: MenuButtonAction::OpenDefaults,
            },
            MenuButtonSpec {
                label: "Adv controls".to_owned(),
                hint: "Change mouse sensitivity, enable autoaim, mouselook and crosshair"
                    .to_owned(),
                button_id: PC_ADV_CONTROLS,
                action: MenuButtonAction::AdvControls,
            },
            MenuButtonSpec {
                label: eng.localize("GameUI_OK"),
                hint: "Save changed and return to configuration menu".to_owned(),
                button_id: PC_DONE,
                action: MenuButtonAction::Ok,
            },
            MenuButtonSpec {
                label: eng.localize("GameUI_Cancel"),
                hint: "Discard changes and return to configuration menu".to_owned(),
                button_id: PC_CANCEL,
                action: MenuButtonAction::Cancel,
            },
        ];
    }

    /// `_VidInit`: диалог grab'а — `SetRect(DLG_X + 192, 256, 640, 128)`,
    /// затем `pos += uiStatic offsets`; после — `keysListModel.Update()`.
    pub fn vid_init<E: ControlsEngine>(&mut self, eng: &mut E, statics: UiStaticOffsets) {
        self.grab_rect = Rect {
            x: dlg_x(statics.width) + 192 + statics.x_offset,
            y: 256 + statics.y_offset,
            width: 640,
            height: 128,
        };
        self.keys_list_model.update(eng);
    }
}

/// `UI_Controls_Precache`: `PIC_Load(ART_BANNER)`.
pub fn ui_controls_precache<E: ControlsEngine>(eng: &mut E) {
    eng.pic_load(ART_BANNER);
}

/// `UI_Controls_Menu`: показать меню. Регистрация `ADD_MENU` в C —
/// на стороне интегратора (нужен глобальный экземпляр [`MenuControls`]).
pub fn ui_controls_menu<U: ControlsUi>(ui: &mut U) {
    ui.show_menu();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[derive(Default)]
    struct FakeEngine {
        bindings: BTreeMap<i32, String>,
        key_names: BTreeMap<i32, String>,
        files: BTreeMap<String, String>,
        cmds: Vec<(bool, String)>,
        cleared: Vec<i32>,
        sounds: Vec<UiSound>,
        prints: Vec<String>,
        dprints: Vec<String>,
        pics: Vec<String>,
        localized: BTreeMap<String, String>,
    }

    impl ControlsEngine for FakeEngine {
        fn key_get_binding(&self, key: i32) -> Option<String> {
            self.bindings.get(&key).cloned()
        }
        fn key_set_binding(&mut self, key: i32, binding: &str) {
            self.cleared.push(key);
            self.bindings.insert(key, binding.to_owned());
        }
        fn keynum_to_string(&self, key: i32) -> Option<String> {
            self.key_names.get(&key).cloned()
        }
        fn client_cmd(&mut self, immediate: bool, cmd: &str) {
            self.cmds.push((immediate, cmd.to_owned()));
        }
        fn com_load_file(&self, path: &str) -> Option<String> {
            self.files.get(path).cloned()
        }
        fn pic_load(&mut self, path: &str) {
            self.pics.push(path.to_owned());
        }
        fn play_local_sound(&mut self, sound: UiSound) {
            self.sounds.push(sound);
        }
        fn con_printf(&mut self, msg: &str) {
            self.prints.push(msg.to_owned());
        }
        fn con_dprintf(&mut self, msg: &str) {
            self.dprints.push(msg.to_owned());
        }
        fn localize(&self, token: &str) -> String {
            self.localized
                .get(token)
                .cloned()
                .unwrap_or_else(|| token.to_owned())
        }
    }

    #[derive(Default)]
    struct FakeUi {
        events: Vec<&'static str>,
    }

    impl ControlsUi for FakeUi {
        fn show_menu(&mut self) {
            self.events.push("show_menu");
        }
        fn hide_menu(&mut self) {
            self.events.push("hide_menu");
        }
        fn show_grab_box(&mut self) {
            self.events.push("show_grab");
        }
        fn hide_grab_box(&mut self) {
            self.events.push("hide_grab");
        }
        fn show_defaults_box(&mut self) {
            self.events.push("show_defaults");
        }
        fn save_and_pop_menu(&mut self) {
            self.events.push("save_pop");
        }
        fn open_adv_controls(&mut self) {
            self.events.push("adv_controls");
        }
    }

    fn engine_with_act() -> FakeEngine {
        let mut e = FakeEngine::default();
        // w=119 -> "+forward", MOUSE1=200 -> "+attack", a=97 -> "+attack" too
        e.bindings.insert(119, "+forward".into());
        e.bindings.insert(97, "+attack".into());
        e.bindings.insert(200, "+attack".into());
        e.key_names.insert(119, "W".into());
        e.key_names.insert(97, "A".into());
        e.key_names.insert(200, "MOUSE1".into());
        e.files.insert(
            KB_ACT_PATH.into(),
            "blank #move\n+forward #forward\n+attack #attack\n".into(),
        );
        e
    }

    #[test]
    fn get_key_bindings_swaps_and_matches_case_insensitively() {
        let mut e = FakeEngine::default();
        e.bindings.insert(30, "+attack".into());
        e.bindings.insert(200, "+ATTACK".into()); // stricmp: тоже матч
        e.bindings.insert(201, "+attack2".into()); // третий — не берём
                                                   // 256.. не сканируется
        assert_eq!(get_key_bindings("+Attack", &mut e), [200, 30]);
        assert_eq!(MenuControls::get_key_bindings("+attack", &mut e), [200, 30]);
        assert_eq!(get_key_bindings("+jump", &mut e), [-1, -1]);
        let mut single = FakeEngine::default();
        single.bindings.insert(57, "+jump".into());
        assert_eq!(get_key_bindings("+jump", &mut single), [57, -1]);
    }

    #[test]
    fn unbind_command_is_case_sensitive_prefix() {
        let mut e = FakeEngine::default();
        e.bindings.insert(1, "+forward".into());
        e.bindings.insert(2, "+forward_fast".into());
        e.bindings.insert(3, "+Forward".into());
        e.bindings.insert(4, String::new()); // пустой бинд — не NULL
        unbind_command("+forward", &mut e);
        assert_eq!(e.cleared, vec![1, 2]); // 3 не тронут (регистр), 4 — префикс не совпал
        assert_eq!(e.bindings.get(&3).unwrap(), "+Forward");
        // пустая команда: strncmp(...,0)==0 — снимает все не-NULL бинды
        let mut e2 = FakeEngine::default();
        e2.bindings.insert(9, "+jump".into());
        unbind_command("", &mut e2);
        assert_eq!(e2.cleared, vec![9]);
    }

    #[test]
    fn tokenizer_matches_com_parse_file() {
        let data = "  // comment\n+forward \"bind me\" { x } ,";
        let (t, p) = com_parse_file(data, 0).unwrap();
        assert_eq!(t, "+forward");
        let (t, p) = com_parse_file(data, p).unwrap();
        assert_eq!(t, "bind me"); // в кавычках пробел — часть токена
        let (t, p) = com_parse_file(data, p).unwrap();
        assert_eq!(t, "{");
        let (t, p) = com_parse_file(data, p).unwrap();
        assert_eq!(t, "x");
        let (t, p) = com_parse_file(data, p).unwrap();
        assert_eq!(t, "}");
        let (t, p) = com_parse_file(data, p).unwrap();
        assert_eq!(t, ",");
        assert!(com_parse_file(data, p).is_none()); // EOF
                                                    // экранированная кавычка внутри quoted
        let (t, _) = com_parse_file("\"a\\\"b\" rest", 0).unwrap();
        assert_eq!(t, "a\"b");
        // слово, упирающееся в разделитель: разделитель — следующий токен
        let (t, p) = com_parse_file("abc(def", 0).unwrap();
        assert_eq!(t, "abc");
        let (t, _) = com_parse_file("abc(def", p).unwrap();
        assert_eq!(t, "(");
    }

    #[test]
    fn model_update_parses_blank_and_binds_with_colors() {
        let mut e = engine_with_act();
        e.localized.insert("#move".into(), "Movement".into());
        let mut m = MenuKeysModel::new();
        m.update(&mut e);
        assert_eq!(m.get_rows(), 3);
        assert_eq!(m.get_columns(), 3);
        // разделитель: локализованная подпись, bind пуст
        assert_eq!(m.get_cell_text(0, 0), Some("^6Movement^7"));
        assert!(!m.is_line_usable(0));
        assert_eq!(m.get_cell_text(0, 1), Some(""));
        // +forward: W обычным цветом ^3
        assert_eq!(m.keys_bind[1], "+forward");
        assert_eq!(m.get_cell_text(1, 0), Some("^6#forward^7")); // без перевода в луке
        assert_eq!(m.get_cell_text(1, 1), Some("^3W^7"));
        assert_eq!(m.get_cell_text(1, 2), Some(""));
        // +attack: ключи [200, 97] после swap -> MOUSE1 ^5, A ^3
        assert_eq!(m.get_cell_text(2, 1), Some("^5MOUSE1^7"));
        assert_eq!(m.get_cell_text(2, 2), Some("^3A^7"));
        assert!(m.is_line_usable(2));
        assert!(m.is_cell_text_wrapped(2, 99)); // колонка игнорируется
        assert_eq!(m.get_cell_text(2, 3), None);
        assert_eq!(m.get_cell_text(-1, 0), None);
        assert!(!m.is_line_usable(7000));
        assert!(e.dprints.is_empty()); // пары разные, -1/-1 нет
    }

    #[test]
    fn model_update_reports_equal_keys_and_missing_file() {
        let mut e = FakeEngine::default();
        e.files
            .insert(KB_ACT_PATH.into(), "+unbound #nothing\n".into());
        let mut m = MenuKeysModel::new();
        m.update(&mut e);
        assert_eq!(m.get_rows(), 1);
        assert_eq!(e.dprints, vec!["-1 -1\n".to_owned()]); // keys[0]==keys[1]

        let mut empty = FakeEngine::default();
        m.update(&mut empty);
        assert_eq!(m.get_rows(), 0);
        assert_eq!(
            empty.prints,
            vec!["UI_Parse_KeysList: kb_act.lst not found\n".to_owned()]
        );
        // массивы при этом не чистились (как memset только при найденном файле)
        assert_eq!(m.name[0], "^6#nothing^7");
    }

    #[test]
    fn model_update_truncates_to_c_buffers_and_stops_on_eof_pair() {
        let mut e = FakeEngine::default();
        e.bindings.insert(1, "cmd".into());
        e.key_names.insert(1, "VERYLONGKEYNAME123456789".into());
        let long_cmd = "c".repeat(100);
        e.files.insert(
            KB_ACT_PATH.into(),
            format!("{} {}\ncmd", long_cmd, "n".repeat(200)),
        );
        let mut m = MenuKeysModel::new();
        m.update(&mut e);
        // вторая пара без второго токена: break, строка не засчитана
        assert_eq!(m.get_rows(), 1);
        assert_eq!(m.keys_bind[0].chars().count(), 63); // Q_strncpy 64
        assert_eq!(m.name[0].chars().count(), 63); // snprintf 64
        assert_eq!(m.keys_bind[1], "cmd"); // уже записана до break (как в C)
    }

    #[test]
    fn key_cell_mouse_prefix_is_case_insensitive() {
        let mut e = FakeEngine::default();
        e.bindings.insert(5, "+attack".into());
        e.key_names.insert(5, "mouse2".into());
        e.files.insert(KB_ACT_PATH.into(), "+attack #atk\n".into());
        let mut m = MenuKeysModel::new();
        m.update(&mut e);
        assert_eq!(m.first_key[0], "^5mouse2^7");
    }

    #[test]
    fn enter_grab_mode_quirk_only_unbinds_with_two_keys() {
        let mut controls = MenuControls::new();
        let mut e = engine_with_act();
        controls.keys_list_model.update(&mut e);
        let mut ui = FakeUi::default();

        // строка-разделитель (0): buzz, ничего больше
        controls.set_current_index(0);
        controls.enter_grab_mode(&mut e, &mut ui);
        assert_eq!(e.sounds, vec![UiSound::Buzz]);
        assert!(!controls.grab_visible);

        // один бинд (+forward): keys[1]==-1 -> существующий НЕ снимается
        e.sounds.clear();
        controls.set_current_index(1);
        controls.on_activate_entry(0, &mut e, &mut ui); // line игнорируется
        assert_eq!(e.cleared, Vec::<i32>::new());
        assert!(controls.grab_visible);
        assert_eq!(e.sounds, vec![UiSound::Key]);
        assert_eq!(ui.events, vec!["show_grab"]);

        // два бинда (+attack): keys[1]!=-1 -> UnbindCommand по префиксу
        controls.set_current_index(2);
        controls.enter_grab_mode(&mut e, &mut ui);
        assert_eq!(e.cleared, vec![97, 200]);
        assert_eq!(e.bindings.get(&97).unwrap(), "");
        assert_eq!(e.bindings.get(&200).unwrap(), "");
    }

    #[test]
    fn grab_key_up_branches() {
        let mut controls = MenuControls::new();
        let mut e = engine_with_act();
        controls.keys_list_model.update(&mut e);
        controls.set_current_index(1); // +forward
        let mut ui = FakeUi::default();

        // '`' — buzz, без бинда и без обновления модели; true
        assert!(controls.grab_key_up('`' as i32, &mut e, &mut ui));
        assert_eq!(e.sounds, vec![UiSound::Buzz]);
        assert!(e.cmds.is_empty());

        // K_ESCAPE — без бинда, но с Update + Launch
        e.sounds.clear();
        assert!(controls.grab_key_up(K_ESCAPE, &mut e, &mut ui));
        assert!(e.cmds.is_empty());
        assert_eq!(e.sounds, vec![UiSound::Launch]);
        assert_eq!(controls.keys_list_model.get_rows(), 3);

        // обычная клавиша W (119) — точная команда bind
        e.sounds.clear();
        assert!(controls.grab_key_up(119, &mut e, &mut ui));
        assert_eq!(e.cmds, vec![(true, "bind \"W\" \"+forward\"\n".to_owned())]);
        assert_eq!(e.sounds, vec![UiSound::Launch]);
        assert!(!controls.grab_visible);
        assert_eq!(ui.events, vec!["hide_grab", "hide_grab", "hide_grab"]);
    }

    #[test]
    fn unbind_entry_and_delete_callback() {
        let mut controls = MenuControls::new();
        let mut e = engine_with_act();
        controls.keys_list_model.update(&mut e);

        controls.set_current_index(0); // разделитель
        controls.unbind_entry(&mut e);
        assert_eq!(e.sounds, vec![UiSound::Buzz]);

        controls.set_current_index(1); // +forward
        controls.on_delete_entry(42, &mut e); // line игнорируется
        assert_eq!(e.cleared, vec![119]);
        assert_eq!(e.sounds.last(), Some(&UiSound::RemoveKey));
        // после Update бинда больше нет
        assert_eq!(controls.keys_list_model.first_key[1], "");
    }

    #[test]
    fn reset_keys_list_binds_defaults_and_restores_backslash() {
        let mut controls = MenuControls::new();
        let mut e = engine_with_act(); // +forward на 119 уже забинжен
        e.files.insert(
            KB_DEF_PATH.into(),
            "W +forward\n\\\\ +jump\n".into(), // "\\" в файле — два байта '\'
        );
        controls.reset_keys_list(&mut e);
        // сначала UnbindCommand("+forward"), потом bind; для "\\" ключ -> "\"
        assert!(e.cleared.contains(&119));
        assert_eq!(
            e.cmds,
            vec![
                (true, "bind \"W\" \"+forward\"\n".to_owned()),
                (true, "bind \"\\\" \"+jump\"\n".to_owned()),
            ]
        );
        // в конце — Update из kb_act.lst
        assert_eq!(controls.keys_list_model.get_rows(), 3);
    }

    #[test]
    fn reset_keys_list_missing_file_keeps_model() {
        let mut controls = MenuControls::new();
        controls.keys_list_model.update(&mut engine_with_act());
        let mut e = FakeEngine::default(); // kb_def.lst нет
        controls.reset_keys_list(&mut e);
        assert_eq!(
            e.prints,
            vec!["UI_Parse_KeysList: kb_act.lst not found\n".to_owned()]
        );
        assert_eq!(controls.keys_list_model.get_rows(), 3); // Update не вызывался
    }

    #[test]
    fn init_and_vid_init_layout() {
        let mut controls = MenuControls::new();
        let mut e = engine_with_act();
        controls.init(&e);
        assert_eq!(controls.banner_picture, ART_BANNER);
        assert_eq!(
            controls.keys_list_rect,
            Rect {
                x: 360,
                y: 230,
                width: -20,
                height: 465
            }
        );
        assert_eq!(controls.keys_list_columns.len(), 3);
        assert_eq!(controls.keys_list_columns[0].title, "GameUI_Action");
        assert_eq!(controls.keys_list_columns[0].width, 0.50);
        assert_eq!(controls.keys_list_columns[1].width, 0.25);
        assert_eq!(controls.keys_list_columns[2].title, "GameUI_Alternate");
        assert_eq!(controls.grab_message, "Press a key or button");
        assert!(controls.grab_linked && controls.defaults_linked);
        assert_eq!(controls.buttons.len(), 4);
        assert_eq!(controls.buttons[0].button_id, PC_USE_DEFAULTS);
        assert_eq!(controls.buttons[0].action, MenuButtonAction::OpenDefaults);
        assert_eq!(controls.buttons[1].label, "Adv controls");
        assert_eq!(controls.buttons[1].button_id, PC_ADV_CONTROLS);
        assert_eq!(controls.buttons[2].button_id, PC_DONE);
        assert_eq!(controls.buttons[3].button_id, PC_CANCEL);
        assert_eq!(controls.buttons[3].action, MenuButtonAction::Cancel);

        // DLG_X = (1024-640)/2-192 = 0 -> rect.x = 0+192+10, y = 256+5
        controls.vid_init(
            &mut e,
            UiStaticOffsets {
                width: 1024,
                x_offset: 10,
                y_offset: 5,
            },
        );
        assert_eq!(
            controls.grab_rect,
            Rect {
                x: 202,
                y: 261,
                width: 640,
                height: 128
            }
        );
        assert_eq!(controls.keys_list_model.get_rows(), 3); // Update вызван
        assert_eq!(dlg_x(640), -192);
    }

    #[test]
    fn cancel_save_defaults_and_precache() {
        let mut controls = MenuControls::new();
        controls.show(&mut ());
        assert!(controls.shown);

        let mut e = engine_with_act();
        e.files.insert(KB_DEF_PATH.into(), "SPACE +jump\n".into());
        let mut ui = FakeUi::default();

        controls.activate_button(MenuButtonAction::OpenDefaults, &mut e, &mut ui);
        assert!(controls.defaults_visible);
        controls.confirm_defaults(&mut e);
        assert!(!controls.defaults_visible);
        assert_eq!(
            e.cmds,
            vec![(true, "bind \"SPACE\" \"+jump\"\n".to_owned())]
        );

        controls.activate_button(MenuButtonAction::AdvControls, &mut e, &mut ui);
        controls.activate_button(MenuButtonAction::Ok, &mut e, &mut ui);
        assert!(!controls.shown);

        controls.show(&mut ui);
        controls.activate_button(MenuButtonAction::Cancel, &mut e, &mut ui);
        assert_eq!(e.cmds.last().unwrap().1, "exec keyboard\n");
        assert!(!controls.shown);
        assert_eq!(
            ui.events,
            vec![
                "show_defaults",
                "adv_controls",
                "save_pop",
                "show_menu",
                "hide_menu"
            ]
        );

        ui_controls_menu(&mut ui);
        assert_eq!(ui.events.last(), Some(&"show_menu"));

        ui_controls_precache(&mut e);
        assert_eq!(e.pics, vec![ART_BANNER.to_owned()]);
    }

    #[test]
    fn sound_paths_match_base_menu() {
        assert_eq!(UiSound::Launch.path(), "media/launch_select2.wav");
        assert_eq!(UiSound::Buzz.path(), "media/launch_deny2.wav");
        assert_eq!(UiSound::Key.path(), "media/launch_select1.wav");
        assert_eq!(UiSound::RemoveKey.path(), "media/launch_deny1.wav");
    }
}
