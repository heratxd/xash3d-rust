//! Порт `mainui/menus/Credits.cpp` (`CMenuCredits`, окно «Credits» /
//! финальные титры) в Rust.
//!
//! Standalone: package `w3_b183`, edition 2021, ноль зависимостей.
//! Движок/UI/base-window — локальные `dedup`-типы и трейт [`CreditsEngine`]
//! ниже; логика прокрутки, затухания и разбора `credits.txt` перенесена
//! из C как есть (см. [`CMenuCredits`]).

/// dedup: `UI_CREDITS_PATH` из Credits.cpp:24.
pub const UI_CREDITS_PATH: &str = "credits.txt";
/// dedup: `UI_CREDITS_MAXLINES` из Credits.cpp:25 — размер `index[]` в C.
pub const UI_CREDITS_MAXLINES: usize = 2048;
/// dedup: `uiCreditsDefault` из Credits.cpp:27-33 без завершающего `0`
/// (в C `numLines = sizeof/sizeof - 1`, т.е. 3).
pub const UI_CREDITS_DEFAULT: [&str; 3] = [
    "",
    "Copyright XashXT Group 2017 (C)",
    "Copyright Flying With Gauss 2017 (C)",
];

/// dedup: `UI_MED_CHAR_HEIGHT` из `font/FontRenderer.h:22`.
pub const UI_MED_CHAR_HEIGHT: i32 = 26;
/// dedup: `uiColorWhite` из `BaseMenu.cpp:75`.
pub const UI_COLOR_WHITE: u32 = 0xFFFF_FFFF;
/// dedup: `ETextFlags::ETF_FORCECOL` (`BIT(0)`, `BaseMenu.h:178`).
pub const ETF_FORCECOL: u32 = 1 << 0;
/// dedup: `ETextFlags::ETF_SHADOW` (`BIT(1)`, `BaseMenu.h:179`).
pub const ETF_SHADOW: u32 = 1 << 1;
/// dedup: `ETextAlignment::QM_CENTER` (`Primitive.h:75`).
pub const QM_CENTER: u32 = 0;
/// dedup: `KEY_CONSOLE` (`Primitive.h:47`).
pub const KEY_CONSOLE: i32 = 0;
/// dedup: `KEY_GAME` (`Primitive.h:48`).
pub const KEY_GAME: i32 = 1;
/// dedup: `KEY_MENU` (`Primitive.h:49`).
pub const KEY_MENU: i32 = 2;

/// dedup: макрос `bound(min, x, max)` из common — дословно сравнениями,
/// не `clamp` (при NaN возвращает `x`, как макрос).
pub fn bound<T: PartialOrd + Copy>(min: T, x: T, max: T) -> T {
    if x < min {
        min
    } else if x > max {
        max
    } else {
        x
    }
}

/// dedup: `UnpackAlpha` из `Utils.h:107-110`.
pub fn unpack_alpha(rgba: u32) -> u32 {
    (rgba & 0xFF00_0000) >> 24
}

/// dedup: `PackRGBA(r, g, b, a)` из `Utils.h:79-82`.
pub fn pack_rgba(r: u32, g: u32, b: u32, a: u32) -> u32 {
    (a << 24) | (r << 16) | (g << 8) | b
}

/// dedup: `UI_FadeAlpha(starttime, endtime)` из `Utils.cpp:324-352`.
/// `now_sec` — `gpGlobals->time` в секундах; `(time * 1000)` в C —
/// float, присвоение в `int time` — усечение, как `as i32` здесь.
pub fn ui_fade_alpha(starttime: i32, endtime: i32, now_sec: f32) -> u32 {
    if starttime == 0 {
        return 0xFFFF_FFFF;
    }
    let time = (now_sec * 1000.0) as i32 - starttime;
    if time >= endtime {
        return 0x00FF_FFFF;
    }
    // fade time is 1/4 of endtime
    let fade_time = bound(300, endtime / 4, 10000);
    // fade out
    let alpha = if (endtime - time) < fade_time {
        bound(0.0f32, ((endtime - time) as f32 / fade_time as f32) * 255.0, 255.0) as i32
    } else {
        255
    };
    pack_rgba(255, 255, 255, alpha as u32)
}

/// dedup: `HFont` из `Primitive.h` — непрозрачный движковый handle шрифта
/// (`uiStatic.hDefaultFont` в Credits.cpp); значение задаёт движок.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HFont(pub u32);

/// dedup: минимальная база `CMenuBaseWindow` (`controls/BaseWindow.h`) —
/// только имя окна и флаг видимости, реально дёргаемые из Credits.cpp
/// (`Show()`/`Hide()`). Поведение window-stack при сведении в общий крейт
/// заменяет эти заглушки; `background` окна в C рисуется через
/// [`CreditsEngine::draw_background`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MenuBaseWindow {
    pub name: String,
    pub visible: bool,
}

impl MenuBaseWindow {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            visible: false,
        }
    }
    /// `CMenuBaseWindow::Show()` (window-stack — за интеграцией).
    pub fn show(&mut self) {
        self.visible = true;
    }
    /// `CMenuBaseWindow::Hide()`.
    pub fn hide(&mut self) {
        self.visible = false;
    }
    /// `CMenuBaseWindow::IsVisible()`.
    pub fn is_visible(&self) -> bool {
        self.visible
    }
}

// --- dedup: внешние движковые/UI вызовы за трейтом ---

/// dedup: вызовы `EngFuncs::*`, глобалок движка (`gpGlobals`,
/// `ScreenWidth`/`ScreenHeight`, `gMenu.m_gameinfo.title`,
/// `uiStatic.hDefaultFont`) и `UI_*`-хелперов, используемых Credits.cpp.
/// Реальные реализации при сведении в общий крейт заменит движок.
pub trait CreditsEngine {
    /// `EngFuncs::COM_LoadFile(UI_CREDITS_PATH, &count)`: `Some(bytes)` —
    /// загруженный буфер (в т.ч. пустой файл, `count == 0`), `None` —
    /// файла нет / буфер `NULL`. `COM_FreeFile` в Rust — обычный drop
    /// `Vec<u8>`.
    fn com_load_file(&mut self, path: &str) -> Option<Vec<u8>>;
    /// `gpGlobals->time`, секунды.
    fn time(&self) -> f32;
    /// `gpGlobals->scrWidth` (`ScreenWidth` в C — float-макрос).
    fn screen_width(&self) -> i32;
    /// `gpGlobals->scrHeight` (`ScreenHeight` в C — float-макрос).
    fn screen_height(&self) -> i32;
    /// `CL_IsActive()`.
    fn cl_is_active(&self) -> bool;
    /// `EngFuncs::KEY_SetDest(dest)`.
    fn key_set_dest(&mut self, dest: i32);
    /// `gMenu.m_gameinfo.title`.
    fn game_title(&self) -> &str;
    /// `EngFuncs::HostEndGame(title)`.
    fn host_end_game(&mut self, title: &str);
    /// `UI_ScaleCoords(NULL, NULL, NULL, &h)`: `h *= uiStatic.scaleY`
    /// (в C `int *= float` — усечение результата обратно в `int`).
    fn scale_h(&self, h: i32) -> i32;
    /// `background.Draw()` окна (`CMenuBackgroundBitmap`).
    fn draw_background(&mut self);
    /// `uiStatic.hDefaultFont`.
    fn default_font(&self) -> HFont;
    /// `UI_DrawString(font, x, y, w, h, str, col, charH, justify, flags)`.
    #[allow(clippy::too_many_arguments)]
    fn draw_string(
        &mut self,
        font: HFont,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        text: &str,
        color: u32,
        char_h: i32,
        justify: u32,
        flags: u32,
    );
}

/// Одна команда движку в порядке вызовов C (для тестов/разбора).
#[derive(Debug, Clone, PartialEq)]
pub enum EngineCall {
    LoadFile(String),
    KeySetDest(i32),
    DrawBackground,
    HostEndGame(String),
    DrawString {
        font: HFont,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        text: String,
        color: u32,
        char_h: i32,
        justify: u32,
        flags: u32,
    },
}

/// Записывающая реализация [`CreditsEngine`] для тестов и разбора команд.
/// `None` в `file` — `credits.txt` отсутствует; `Some(vec![])` — пустой файл.
#[derive(Debug)]
pub struct RecordingEngine {
    pub file: Option<Vec<u8>>,
    pub time_sec: f32,
    pub screen_width: i32,
    pub screen_height: i32,
    pub scale_y: f32,
    pub cl_active: bool,
    pub font: HFont,
    pub title: String,
    pub calls: Vec<EngineCall>,
}

impl Default for RecordingEngine {
    fn default() -> Self {
        Self {
            file: None,
            time_sec: 0.0,
            screen_width: 800,
            screen_height: 600,
            scale_y: 1.0,
            cl_active: true,
            font: HFont(1),
            title: String::new(),
            calls: Vec::new(),
        }
    }
}

impl RecordingEngine {
    pub fn new() -> Self {
        Self::default()
    }
    /// Сколько раз запрашивался `credits.txt`.
    pub fn load_count(&self) -> usize {
        self.calls
            .iter()
            .filter(|c| matches!(c, EngineCall::LoadFile(_)))
            .count()
    }
    /// Сколько раз рисовался фон окна.
    pub fn draw_background_count(&self) -> usize {
        self.calls
            .iter()
            .filter(|c| matches!(c, EngineCall::DrawBackground))
            .count()
    }
}

impl CreditsEngine for RecordingEngine {
    fn com_load_file(&mut self, path: &str) -> Option<Vec<u8>> {
        self.calls.push(EngineCall::LoadFile(path.to_owned()));
        self.file.clone()
    }
    fn time(&self) -> f32 {
        self.time_sec
    }
    fn screen_width(&self) -> i32 {
        self.screen_width
    }
    fn screen_height(&self) -> i32 {
        self.screen_height
    }
    fn cl_is_active(&self) -> bool {
        self.cl_active
    }
    fn key_set_dest(&mut self, dest: i32) {
        self.calls.push(EngineCall::KeySetDest(dest));
    }
    fn game_title(&self) -> &str {
        &self.title
    }
    fn host_end_game(&mut self, title: &str) {
        self.calls.push(EngineCall::HostEndGame(title.to_owned()));
    }
    fn scale_h(&self, h: i32) -> i32 {
        // `h *= scaleY` в C: float-умножение, усечение обратно в int.
        (h as f32 * self.scale_y) as i32
    }
    fn draw_background(&mut self) {
        self.calls.push(EngineCall::DrawBackground);
    }
    fn default_font(&self) -> HFont {
        self.font
    }
    fn draw_string(
        &mut self,
        font: HFont,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        text: &str,
        color: u32,
        char_h: i32,
        justify: u32,
        flags: u32,
    ) {
        self.calls.push(EngineCall::DrawString {
            font,
            x,
            y,
            w,
            h,
            text: text.to_owned(),
            color,
            char_h,
            justify,
            flags,
        });
    }
}

/// Разбор содержимого `credits.txt` в строки — порт цикла Credits.cpp:159-194.
///
/// В C файл сначала «чинят» (если последний байт не `\n`/`\r` — копия с
/// добавленными `"\r\0"`, старый буфер освобождается), затем содержимое
/// режется на место: `\r` заменяется на `0`, и следующий байт безусловно
/// заменяется на `0` же (`*p++ = 0` вне `if`) — т.е. для CRLF съедается
/// `\n`, а для одиночного `\r` заодно съедается первый байт следующей
/// строки. Здесь та же последовательность (копия + сентинел вместо сырого
/// выхода за буфер), строки копируются во владение (в C они указывают
/// в `buffer`, который живёт в объекте; здесь `buffer` хранится отдельно,
/// а строки — `String`, обрезанные по первому `\0`, как C-строки).
/// Остановка — когда указатель дошёл до конца (аналог `--count == 0` break
/// в C); кривой хвост из одиночных `\r` в C уезжал за буфер до `MAXLINES`,
/// здесь не уезжает. Не более [`UI_CREDITS_MAXLINES`] строк (в C при
/// `>= 2048` строк запись `index[++numLines] = 0` выходила за массив).
pub fn parse_credits_bytes(data: &[u8]) -> Vec<String> {
    if data.is_empty() {
        return Vec::new();
    }
    let mut buf = data.to_vec();
    if !matches!(buf.last(), Some(b'\n') | Some(b'\r')) {
        // add terminator: копия в C с "\r\0" (count += 2)
        buf.push(b'\r');
    }
    buf.push(0); // сентинел: второй безусловный *p++=0 из C не выходит за Vec
    let content_end = buf.len() - 1;

    let mut lines = Vec::new();
    let mut p = 0usize;
    while lines.len() < UI_CREDITS_MAXLINES {
        let start = p;
        while p < content_end && buf[p] != b'\r' && buf[p] != b'\n' {
            p += 1;
        }
        let slice = &buf[start..p];
        let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
        lines.push(String::from_utf8_lossy(&slice[..end]).into_owned());

        if p < content_end && buf[p] == b'\r' {
            p += 1; // *p++ = 0 на '\r'
            p += 1; // безусловное *p++ = 0 из C (в CRLF это '\n')
        } else if p < content_end && buf[p] == b'\n' {
            p += 1; // *p++ = 0 на '\n'
        }
        if p >= content_end {
            break;
        }
    }
    lines
}

// --- Порт CMenuCredits (Credits.cpp:35-209) ---

/// `static class CMenuCredits : public CMenuBaseWindow("Credits")` +
/// глобальный синглтон `uiCredits` (Credits.cpp:35-63).
///
/// База — композиция [`MenuBaseWindow`] вместо наследования. Поля-указатели
/// C заменены владением: `credits`/`index[]` — `Vec<String>` (в C обе
/// ветки — встроенный массив по умолчанию или указатели в `buffer`),
/// `buffer` — `Option<Vec<u8>>` (`None` ≡ `NULL`: файл не загружен или
/// отсутствовал; деструктор `delete buffer` ≡ drop `Option`).
/// Синглтон при сведении в общий крейт держит фреймворк меню.
#[derive(Debug, Clone)]
pub struct CMenuCredits {
    /// База `CMenuBaseWindow("Credits")`.
    pub base: MenuBaseWindow,
    credits: Vec<String>,
    start_time: i32,
    show_time: i32,
    fade_time: i32,
    active: bool,
    final_credits: bool,
    buffer: Option<Vec<u8>>,
}

impl Default for CMenuCredits {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuCredits {
    /// Ctor: база `CMenuBaseWindow("Credits")`, остальные поля — нули
    /// статического синглтона (`credits = NULL`, `buffer = NULL`, ...).
    pub fn new() -> Self {
        Self {
            base: MenuBaseWindow::new("Credits"),
            credits: Vec::new(),
            start_time: 0,
            show_time: 0,
            fade_time: 0,
            active: false,
            final_credits: false,
            buffer: None,
        }
    }

    /// `CMenuBaseWindow::Init()` в части Credits — только `_Init()`:
    /// сам `Init`/`VidInit`/`Reload` в Credits.cpp переопределений
    /// не имеют, их зовёт [`ui_final_credits`], как в C:211-242.
    pub fn init(&mut self, eng: &mut dyn CreditsEngine) {
        self._init(eng);
    }

    /// dedup: `CMenuBaseWindow::VidInit()` — хук базы, логики в
    /// Credits.cpp у него нет.
    pub fn vid_init(&mut self) {}

    /// dedup: `CMenuBaseWindow::Reload()` — хук базы, логики в
    /// Credits.cpp у него нет.
    pub fn reload(&mut self) {}

    /// `_Init()` (Credits.cpp:151-209).
    fn _init(&mut self, eng: &mut dyn CreditsEngine) {
        if self.buffer.is_none() {
            // load credits if needed
            match eng.com_load_file(UI_CREDITS_PATH) {
                Some(bytes) if !bytes.is_empty() => {
                    // count != 0: разбор в строки (терминатор добавляет
                    // parse_credits_bytes на своей копии, как realloc
                    // tmp+COM_FreeFile в C; здесь строки — копии, исходный
                    // буфер хранится файлом ниже).
                    self.credits = parse_credits_bytes(&bytes);
                    self.buffer = Some(bytes);
                }
                Some(bytes) => {
                    // count == 0, но буфер не NULL: встроенные титры,
                    // и второй _Init файл уже не перечитает.
                    self.credits = UI_CREDITS_DEFAULT.iter().map(|s| s.to_string()).collect();
                    self.buffer = Some(bytes);
                }
                None => {
                    // файла нет: встроенные титры, buffer остался NULL —
                    // следующий _Init попробует загрузить снова.
                    self.credits = UI_CREDITS_DEFAULT.iter().map(|s| s.to_string()).collect();
                }
            }
        }

        // run credits
        self.start_time = (eng.time() * 1000.0 + 500.0) as i32; // half-seconds delay
        let last_len = self.credits.last().map(|s| s.len() as i32).unwrap_or(0);
        self.show_time = bound(1000, last_len.saturating_mul(1000), 10000);
        self.fade_time = 0; // will be determined later
        self.active = true;
    }

    /// `Show()` (Credits.cpp:70-74): база, затем ввод — в игру.
    pub fn show(&mut self, eng: &mut dyn CreditsEngine) {
        self.base.show();
        eng.key_set_dest(KEY_GAME);
    }

    /// `Hide()` базы (в C зовётся из `Draw`).
    pub fn hide(&mut self) {
        self.base.hide();
    }

    /// `DrawAnimation()` (Credits.cpp:44): всегда `true`.
    pub fn draw_animation(&self) -> bool {
        true
    }

    /// `KeyUp(key)` (Credits.cpp:126-129): всегда `true`.
    pub fn key_up(&self, _key: i32) -> bool {
        true
    }

    /// `KeyDown(key)` (Credits.cpp:136-144): финальные титры не
    /// прерываются; любая другая клавиша гасит обычные.
    pub fn key_down(&mut self, _key: i32) -> bool {
        if self.final_credits {
            return true;
        }
        self.active = false;
        true
    }

    /// `Draw()` (Credits.cpp:81-124) — прокрутка снизу вверх со скоростью
    /// `32.0 * (768.0 / ScreenHeight)`, последняя строка замирает по центру
    /// и затухает через `UI_FadeAlpha`; по концу — `active = false`, для
    /// финальных титров ещё `HostEndGame(gameinfo.title)`, для обычных
    /// окно прячется.
    pub fn draw(&mut self, eng: &mut dyn CreditsEngine) {
        let mut h = UI_MED_CHAR_HEIGHT;
        let mut color: u32 = 0;

        // draw the background first
        if eng.cl_is_active() && !self.final_credits {
            eng.draw_background();
        }

        let screen_w = eng.screen_width();
        let screen_h = eng.screen_height();
        let speed = 32.0f32 * (768.0f32 / screen_h as f32); // syncronize with final background track :-)

        // UI_ScaleCoords(NULL, NULL, NULL, &h)
        h = eng.scale_h(h);

        let mut y =
            (screen_h as f32 - ((eng.time() * 1000.0) - self.start_time as f32) / speed) as i32;

        // draw the credits
        for i in 0..self.credits.len() {
            let text = self.credits[i].clone();
            let is_last = i + 1 == self.credits.len();
            // skip not visible lines, but always draw end line
            if !(y <= -h && !is_last) {
                if y < (screen_h - h) / 2 && is_last {
                    if self.fade_time == 0 {
                        self.fade_time = (eng.time() * 1000.0) as i32;
                    }
                    color = ui_fade_alpha(self.fade_time, self.show_time, eng.time());
                    if unpack_alpha(color) != 0 {
                        let font = eng.default_font();
                        eng.draw_string(
                            font,
                            0,
                            (screen_h - h) / 2,
                            screen_w,
                            h,
                            &text,
                            color,
                            h,
                            QM_CENTER,
                            ETF_SHADOW | ETF_FORCECOL,
                        );
                    }
                } else {
                    let font = eng.default_font();
                    eng.draw_string(
                        font,
                        0,
                        y,
                        screen_w,
                        h,
                        &text,
                        UI_COLOR_WHITE,
                        h,
                        QM_CENTER,
                        ETF_SHADOW,
                    );
                }
            }
            y += h;
        }

        if y < 0 && unpack_alpha(color) == 0 {
            self.active = false; // end of credits
            if self.final_credits {
                let title = eng.game_title().to_owned();
                eng.host_end_game(&title);
            }
        }

        if !self.active && !self.final_credits {
            // for final credits we don't show the window, just drawing
            self.hide();
        }
    }

    // --- доступы к приватным полям C ---

    /// Строки титров (`credits` + `numLines` в C; пустой `Vec` ≡ ещё не загружено).
    pub fn credits(&self) -> &[String] {
        &self.credits
    }
    /// `numLines`.
    pub fn num_lines(&self) -> usize {
        self.credits.len()
    }
    pub fn start_time(&self) -> i32 {
        self.start_time
    }
    pub fn show_time(&self) -> i32 {
        self.show_time
    }
    pub fn fade_time(&self) -> i32 {
        self.fade_time
    }
    pub fn active(&self) -> bool {
        self.active
    }
    pub fn final_credits(&self) -> bool {
        self.final_credits
    }
    /// Загружен ли буфер файла (`buffer != NULL`): `false` до первой
    /// успешной загрузки и пока файла нет.
    pub fn has_buffer(&self) -> bool {
        self.buffer.is_some()
    }
    /// Длина загруженного буфера (`count`), 0 если буфера нет.
    pub fn buffer_len(&self) -> usize {
        self.buffer.as_ref().map_or(0, |b| b.len())
    }
}

/// `UI_Credits_Menu()` (Credits.cpp:227-230): открыть окно титров.
pub fn ui_credits_menu(credits: &mut CMenuCredits, eng: &mut dyn CreditsEngine) {
    credits.show(eng);
}

/// `UI_CreditsActive()` (Credits.cpp:217-220): `active && finalCredits`
/// (в C int; обычный просмотр титров сюда не попадает).
pub fn ui_credits_active(credits: &CMenuCredits) -> bool {
    credits.active() && credits.final_credits()
}

/// `UI_DrawFinalCredits()` (Credits.cpp:211-215): рисует только
/// активные финальные титры.
pub fn ui_draw_final_credits(credits: &mut CMenuCredits, eng: &mut dyn CreditsEngine) {
    if ui_credits_active(credits) {
        credits.draw(eng);
    }
}

/// `UI_FinalCredits()` (Credits.cpp:232-242): `Init(); VidInit(); Reload();`,
/// затем `active = true; finalCredits = true;` и без создания окна
/// (`Show()` закомментирован в C).
pub fn ui_final_credits(credits: &mut CMenuCredits, eng: &mut dyn CreditsEngine) {
    credits.init(eng);
    credits.vid_init();
    credits.reload();
    // Поля выставляет _init/final-ветка: active=true уже в _Init, здесь как в C.
    credits.active = true;
    credits.final_credits = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine_with_file(bytes: &[u8]) -> RecordingEngine {
        let mut eng = RecordingEngine::default();
        eng.file = Some(bytes.to_vec());
        eng
    }

    /// (y, text, color, flags) всех вызовов DrawString с индекса `from`.
    fn strings(eng: &RecordingEngine, from: usize) -> Vec<(i32, String, u32, u32)> {
        eng.calls[from..]
            .iter()
            .filter_map(|c| match c {
                EngineCall::DrawString { y, text, color, flags, .. } => {
                    Some((*y, text.clone(), *color, *flags))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn ctor_defaults_like_static_singleton() {
        let c = CMenuCredits::new();
        assert_eq!(c.base.name, "Credits");
        assert!(!c.base.is_visible());
        assert!(c.credits().is_empty());
        assert_eq!(c.num_lines(), 0);
        assert_eq!((c.start_time(), c.show_time(), c.fade_time()), (0, 0, 0));
        assert!(!c.active() && !c.final_credits());
        assert!(!c.has_buffer() && c.buffer_len() == 0);
        assert!(c.draw_animation());
        assert_eq!(UI_CREDITS_DEFAULT.len(), 3);
    }

    #[test]
    fn init_loads_crlf_file_and_sets_run_times() {
        let mut eng = engine_with_file(b"one\r\ntwo\r\nthree\r\n");
        eng.time_sec = 1.25;
        let mut c = CMenuCredits::new();
        c.init(&mut eng);
        assert_eq!(eng.calls, vec![EngineCall::LoadFile("credits.txt".to_owned())]);
        assert_eq!(c.credits(), ["one", "two", "three"]);
        assert_eq!(c.num_lines(), 3);
        assert!(c.has_buffer() && c.buffer_len() == 17);
        assert_eq!(c.start_time(), 1750); // 1.25*1000 + 500
        assert_eq!(c.show_time(), 5000); // strlen("three")*1000 в [1000, 10000]
        assert_eq!(c.fade_time(), 0);
        assert!(c.active() && !c.final_credits());
    }

    #[test]
    fn init_second_time_does_not_reload_loaded_buffer() {
        let mut eng = engine_with_file(b"a\n");
        eng.time_sec = 0.0;
        let mut c = CMenuCredits::new();
        c.init(&mut eng);
        eng.time_sec = 2.0;
        c.init(&mut eng);
        assert_eq!(eng.load_count(), 1); // if (!buffer) в C
        assert_eq!(c.start_time(), 2500); // время запуска пересчитывается
        assert_eq!(c.credits(), ["a"]);
    }

    #[test]
    fn init_missing_file_uses_default_and_retries_next_init() {
        let mut eng = RecordingEngine::default(); // file: None
        let mut c = CMenuCredits::new();
        c.init(&mut eng);
        assert_eq!(c.num_lines(), 3);
        assert_eq!(c.credits()[0], "");
        assert_eq!(c.credits()[2], "Copyright Flying With Gauss 2017 (C)");
        assert!(!c.has_buffer()); // buffer остался NULL
        let last_len = c.credits()[2].len() as i32;
        assert_eq!(c.show_time(), bound(1000, last_len * 1000, 10000));
        c.init(&mut eng);
        assert_eq!(eng.load_count(), 2); // NULL-буфер: загрузка повторяется
    }

    #[test]
    fn init_empty_file_uses_default_but_keeps_buffer() {
        let mut eng = engine_with_file(b"");
        let mut c = CMenuCredits::new();
        c.init(&mut eng);
        assert_eq!(c.num_lines(), 3);
        assert!(c.has_buffer() && c.buffer_len() == 0);
        c.init(&mut eng);
        assert_eq!(eng.load_count(), 1);
    }

    #[test]
    fn show_time_clamped_to_1000_10000() {
        let mut eng = engine_with_file(b"\r\n"); // одна пустая строка
        let mut c = CMenuCredits::new();
        c.init(&mut eng);
        assert_eq!(c.num_lines(), 1);
        assert_eq!(c.show_time(), 1000); // strlen("")*1000 -> bound снизу

        let long = format!("{}\r\n", "x".repeat(25));
        let mut eng = engine_with_file(long.as_bytes());
        let mut c = CMenuCredits::new();
        c.init(&mut eng);
        assert_eq!(c.show_time(), 10000); // 25000 -> bound сверху
    }

    #[test]
    fn parse_lf_no_trailing_newline_and_empty_lines() {
        assert_eq!(parse_credits_bytes(b"a\nb\n"), ["a", "b"]);
        assert_eq!(parse_credits_bytes(b"a\nb"), ["a", "b"]); // добавлен \r
        assert_eq!(parse_credits_bytes(b"a\n\n"), ["a", ""]);
        assert_eq!(parse_credits_bytes(b"\n"), [""]);
        assert_eq!(parse_credits_bytes(b"\r\n"), [""]);
        assert!(parse_credits_bytes(b"").is_empty());
    }

    #[test]
    fn parse_crlf_and_lone_cr_quirk_and_cap() {
        assert_eq!(parse_credits_bytes(b"a\r\nb\r\n"), ["a", "b"]);
        // C: после '\r' безусловный *p++=0 съедает первый байт следующей
        // строки ('b') — поведение сохранено дословно.
        assert_eq!(parse_credits_bytes(b"a\rb\r"), ["a", ""]);
        let many = "x\n".repeat(3000);
        let lines = parse_credits_bytes(many.as_bytes());
        assert_eq!(lines.len(), UI_CREDITS_MAXLINES);
        assert!(lines.iter().all(|l| l == "x"));
    }

    #[test]
    fn fade_alpha_cases_from_utils() {
        assert_eq!(ui_fade_alpha(0, 4000, 99.0), 0xFFFF_FFFF); // starttime == 0
        assert_eq!(ui_fade_alpha(1000, 4000, 4.0), 0xFFFF_FFFF); // ещё не fade-out
        assert_eq!(ui_fade_alpha(1000, 4000, 4.5), 0x7FFF_FFFF); // 500/1000*255 = 127
        assert_eq!(ui_fade_alpha(1000, 4000, 5.0), 0x00FF_FFFF); // time >= endtime
        assert_eq!(unpack_alpha(0x7FFF_FFFF), 127);
        assert_eq!(pack_rgba(255, 255, 255, 0), 0x00FF_FFFF);
    }

    #[test]
    fn show_sets_visible_and_key_game() {
        let mut eng = RecordingEngine::default();
        let mut c = CMenuCredits::new();
        c.show(&mut eng);
        assert!(c.base.is_visible());
        assert_eq!(eng.calls, vec![EngineCall::KeySetDest(KEY_GAME)]);

        let mut eng = RecordingEngine::default();
        let mut c = CMenuCredits::new();
        ui_credits_menu(&mut c, &mut eng);
        assert!(c.base.is_visible());
        assert_eq!(eng.calls, vec![EngineCall::KeySetDest(KEY_GAME)]);
        assert_eq!(KEY_GAME, 1);
        let _ = (KEY_CONSOLE, KEY_MENU);
    }

    #[test]
    fn key_up_always_true_key_down_stops_unless_final() {
        let mut c = CMenuCredits::new();
        assert!(c.key_up(27));
        assert!(c.key_up(0));

        let mut eng = engine_with_file(b"a\n");
        c.init(&mut eng);
        assert!(c.key_down(27));
        assert!(!c.active());

        let mut eng = engine_with_file(b"a\n");
        let mut fin = CMenuCredits::new();
        ui_final_credits(&mut fin, &mut eng);
        assert!(fin.key_down(27));
        assert!(fin.active()); // final credits can't be interrupted
    }

    #[test]
    fn draw_normal_scroll_fade_then_end_hides() {
        // Экран 800x600, h=26, speed = 32*(768/600) = 40.96 пкс/мс.
        let mut eng = engine_with_file(b"only\r\n");
        eng.time_sec = 0.0;
        let mut c = CMenuCredits::new();
        c.init(&mut eng); // startTime=500, showTime=4000
        c.base.show();

        eng.time_sec = 0.5; // y = 600 - 0 = 600: строка у нижнего края, белым
        c.draw(&mut eng);
        assert_eq!(eng.draw_background_count(), 1);
        assert_eq!(
            strings(&eng, 0),
            vec![(600, "only".to_owned(), UI_COLOR_WHITE, ETF_SHADOW)]
        );
        assert!(c.active() && c.base.is_visible());

        eng.time_sec = 13.5; // y=282 < (600-26)/2: последняя, fade стартует
        let from = eng.calls.len();
        c.draw(&mut eng);
        assert_eq!(c.fade_time(), 13500);
        assert_eq!(
            strings(&eng, from),
            vec![(287, "only".to_owned(), 0xFFFF_FFFF, ETF_SHADOW | ETF_FORCECOL)]
        );

        eng.time_sec = 18.5; // alpha уже 0, но y после цикла ещё > 0
        let from = eng.calls.len();
        c.draw(&mut eng);
        assert!(strings(&eng, from).is_empty());
        assert!(c.active());

        eng.time_sec = 27.0; // alpha 0 и y<0 после последней строки: конец
        c.draw(&mut eng);
        assert!(!c.active());
        assert!(!c.base.is_visible()); // Hide() для обычных титров
    }

    #[test]
    fn draw_skips_scrolled_lines_but_always_draws_last() {
        let mut eng = engine_with_file(b"a\r\nb\r\nc\r\n");
        eng.time_sec = 0.0;
        let mut c = CMenuCredits::new();
        c.init(&mut eng);
        // t=30: y0 = 600 - 29500/40.96 ≈ -120; первые две пропущены
        // (y<=-26), последняя рисуется по центру и стартует fade.
        eng.time_sec = 30.0;
        c.draw(&mut eng);
        assert_eq!(
            strings(&eng, 0),
            vec![(287, "c".to_owned(), 0xFFFF_FFFF, ETF_SHADOW | ETF_FORCECOL)]
        );
        assert_eq!(c.fade_time(), 30000);
        assert!(c.active()); // alpha ещё ненулевой в этом кадре
    }

    #[test]
    fn draw_final_skips_background_and_ends_game() {
        let mut eng = engine_with_file(b"only\r\n");
        eng.title = "Half-Life".to_owned();
        eng.time_sec = 0.0;
        let mut c = CMenuCredits::new();
        ui_final_credits(&mut c, &mut eng);
        assert!(c.active() && c.final_credits());
        assert!(ui_credits_active(&c));
        assert!(!c.base.is_visible()); // Show() в C закомментирован

        eng.time_sec = 0.5;
        ui_draw_final_credits(&mut c, &mut eng);
        assert_eq!(eng.draw_background_count(), 0); // final: без фона
        assert_eq!(
            strings(&eng, 0),
            vec![(600, "only".to_owned(), UI_COLOR_WHITE, ETF_SHADOW)]
        );

        eng.time_sec = 13.5;
        ui_draw_final_credits(&mut c, &mut eng); // fadeTime=13500
        eng.time_sec = 27.0;
        ui_draw_final_credits(&mut c, &mut eng);
        assert!(!c.active());
        assert!(!ui_credits_active(&c));
        assert!(eng
            .calls
            .iter()
            .any(|call| matches!(call, EngineCall::HostEndGame(t) if t == "Half-Life")));
        assert_eq!(eng.draw_background_count(), 0);

        // Обычные (не финальные) титры UI_DrawFinalCredits не рисует вовсе.
        let mut eng2 = engine_with_file(b"a\n");
        let mut plain = CMenuCredits::new();
        plain.init(&mut eng2);
        let before = eng2.calls.len();
        ui_draw_final_credits(&mut plain, &mut eng2);
        assert_eq!(eng2.calls.len(), before);
    }

    #[test]
    fn draw_scale_h_multiplies_line_height() {
        let mut eng = engine_with_file(b"a\nb\n");
        eng.scale_y = 2.0; // h: 26 -> 52
        eng.time_sec = 0.0;
        let mut c = CMenuCredits::new();
        c.init(&mut eng);
        eng.time_sec = 0.5; // y0 = 600
        c.draw(&mut eng);
        assert_eq!(
            strings(&eng, 0),
            vec![
                (600, "a".to_owned(), UI_COLOR_WHITE, ETF_SHADOW),
                (652, "b".to_owned(), UI_COLOR_WHITE, ETF_SHADOW),
            ]
        );
    }
}
