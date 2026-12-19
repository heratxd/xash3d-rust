//! Порт `mainui/font/StbFont.h` + `StbFont.cpp` (stb_truetype font renderer).
//!
//! Логика глифов/atlas-блита (ABC-кэш, клиппинг, копирование в RGBA,
//! пост-эффекты) — настоящая, 1-в-1 с C. Вызовы `stbtt_*` и платформный
//! поиск файла шрифта (fontconfig/`access`/`getenv`/чтение файла) вынесены
//! за локальные трейты [`StbTrueType`] / [`FontLocator`]; дефолты трейтов —
//! нейтральные (нули/`None`/пусто/`false`, без паник), а готовые реализации —
//! [`RealStbTrueType`] (адаптер на порт `w3_b173`) и [`RealFontLocator`]
//! (std-only: `fs`/`env`/`Command sh -c` для `fc-match` + скан общих
//! шрифтовых каталогов как фолбэк).

// dedup: минимальные копии типов из Coord.h / Utils.h / FontRenderer.h /
// BaseFontBackend.h (поля CBaseFont, нужные этому бэкенду). При склейке в
// общий движок заменить общими типами; пометки `dedup:` — точки замены.
pub type byte = u8; // dedup: common.h

/// DEDUP wave2E: `Point`/`Size` (Coord.h) — канон `xtypes`.
/// Локальные `impl new` удалены: канонический `new` тождествен по сигнатуре
/// (const fn — суперсет). Доступы к полям без изменений.
pub use xtypes::{Point, Size};

/// dedup: `PackRGBA` (Utils.h): `(a<<24)|(r<<16)|(g<<8)|b`.
pub fn pack_rgba(r: u32, g: u32, b: u32, a: u32) -> u32 {
    (a << 24) | (r << 16) | (g << 8) | b
}

// dedup: EFontFlags (FontRenderer.h).
pub const FONT_NONE: i32 = 0;
pub const FONT_ITALIC: i32 = 1 << 0;
pub const FONT_UNDERLINE: i32 = 1 << 1;
pub const FONT_STRIKEOUT: i32 = 1 << 2;

/// Платформа поиска файла шрифта (компил-таймные `#if` в C).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontPlatform {
    Android,
    Linux,
    Apple,
    Windows,
}

/// Платформа сборки (аналог `#ifdef __ANDROID__/__linux__/__APPLE__/_WIN32`).
pub fn current_platform() -> FontPlatform {
    if cfg!(target_os = "android") {
        FontPlatform::Android
    } else if cfg!(target_os = "windows") {
        FontPlatform::Windows
    } else if cfg!(target_os = "macos") || cfg!(target_os = "ios") {
        FontPlatform::Apple
    } else {
        FontPlatform::Linux
    }
}

fn trunc_chars(s: &str, max_chars: usize) -> String {
    // snprintf/Q_strncpy режут по байтам; для ASCII-имён шрифтов совпадает.
    s.chars().take(max_chars).collect()
}

/// dedup: `stbtt_fontinfo` — минимальная локальная заглушка (в C — структура
/// из `stb_truetype.h`). REALIZATION: [`RealStbTrueType::init_font`] кладёт
/// сюда owned-копию байт шрифта (`font_data`, `Arc` — клон дешёвый), потому
/// что `w3_b173::FontInfo<'a>` заимствует данные, а трейтовые методы получают
/// только `&StbttFontInfo`; адаптер пересобирает `FontInfo` из этих байт на
/// каждый вызов (без unsafe/leak). У фейковых `StbttFontInfo` (напр.
/// `Default`) `font_data` пуст — методы адаптера тогда отдают нули/`None`.
#[derive(Clone, Default)]
pub struct StbttFontInfo {
    pub data_offset: i32,
    pub num_glyphs: i32,
    pub scale: f32,
    pub ascent: i32,
    pub descent: i32,
    pub line_gap: i32,
    /// Байты TTF/OTF этого шрифта (в C — указатель внутри `stbtt_fontinfo`
    /// на буфер `CStbFont::m_pFontData`); пусто у заглушек/фейков.
    pub font_data: std::sync::Arc<Vec<u8>>,
}

impl std::fmt::Debug for StbttFontInfo {
    /// Как раньше, но байты шрифта не печатаются (только длина).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StbttFontInfo")
            .field("data_offset", &self.data_offset)
            .field("num_glyphs", &self.num_glyphs)
            .field("scale", &self.scale)
            .field("ascent", &self.ascent)
            .field("descent", &self.descent)
            .field("line_gap", &self.line_gap)
            .field("font_data_len", &self.font_data.len())
            .finish()
    }
}

/// Результат `stbtt_GetCodepointBitmap` (в C — `malloc`-указатель;
/// вызывающий код в C буфер не освобождает — утечка, здесь владеющий Vec).
#[derive(Clone, Debug, Default)]
pub struct GlyphBitmap {
    pub width: i32,
    pub rows: i32,
    pub left: i32,
    pub top: i32,
    pub data: Vec<u8>,
}

/// Трейт на все `stbtt_*`-вызовы `StbFont.cpp`. Дефолты нейтральные:
/// нули/`None` по сигнатурам, без паник (реальная реализация —
/// [`RealStbTrueType`]).
pub trait StbTrueType {
    /// `stbtt_InitFont(info, data, offset)` → `false` ⇔ `None`.
    fn init_font(&self, _data: &[u8], _offset: i32) -> Option<StbttFontInfo> {
        None
    }
    /// `stbtt_ScaleForPixelHeight(info, height)`.
    fn scale_for_pixel_height(&self, _info: &StbttFontInfo, _height: i32) -> f32 {
        0.0
    }
    /// `stbtt_GetFontVMetrics(info, &ascent, &descent, &lineGap)`.
    fn get_font_v_metrics(&self, _info: &StbttFontInfo) -> (i32, i32, i32) {
        (0, 0, 0)
    }
    /// `stbtt_GetFontBoundingBox(info, &x0, &y0, &x1, &y1)`.
    fn get_font_bounding_box(&self, _info: &StbttFontInfo) -> (i32, i32, i32, i32) {
        (0, 0, 0, 0)
    }
    /// `stbtt_FindGlyphIndex(info, codepoint)`.
    fn find_glyph_index(&self, _info: &StbttFontInfo, _codepoint: i32) -> i32 {
        0
    }
    /// `stbtt_GetGlyphBox(info, glyph, &x0, &y0, &x1, &y1)`.
    fn get_glyph_box(&self, _info: &StbttFontInfo, _glyph_index: i32) -> (i32, i32, i32, i32) {
        (0, 0, 0, 0)
    }
    /// `stbtt_GetCodepointHMetrics(info, codepoint, &advance, &bearingX)`.
    fn get_codepoint_h_metrics(&self, _info: &StbttFontInfo, _codepoint: i32) -> (i32, i32) {
        (0, 0)
    }
    /// `stbtt_GetCodepointBitmap(info, sx, sy, codepoint, &w, &h, &left, &top)`;
    /// `None` ⇔ null-указатель в C.
    fn get_codepoint_bitmap(
        &self,
        _info: &StbttFontInfo,
        _scale_x: f32,
        _scale_y: f32,
        _codepoint: i32,
    ) -> Option<GlyphBitmap> {
        None
    }
}

/// Готовый нейтральный стаб бэкенда: все дефолты трейта, без паник.
pub struct StbTrueTypeStub;
impl StbTrueType for StbTrueTypeStub {}

/// Конкретная реализация [`StbTrueType`] поверх порта `stb_truetype.h`
/// из соседнего крейта `w3_b173` (REALIZATION, без FFI).
///
/// Формы B173 совпали со всеми 8 методами трейта; отличия только в двух
/// местах, закрытых здесь: (1) `FontInfo<'a>` заимствует байты — байты
/// хранятся в [`StbttFontInfo::font_data`], и `FontInfo` пересобирается
/// из них на каждый вызов; (2) `scale_for_pixel_height` у B173 принимает
/// `f32`, у трейта — C-шный `i32` (конверсия без потерь для реальных
/// высот). Пустой/неспарсённый `info` (фейки, `Default`) не паникует:
/// метрики — кэшированные поля `StbttFontInfo`, остальное — нули/`None`
/// (в C разыменование такого `m_fontInfo` было UB).
pub struct RealStbTrueType;

impl RealStbTrueType {
    fn parsed(info: &StbttFontInfo) -> Option<w3_b173::FontInfo<'_>> {
        if info.font_data.is_empty() {
            return None;
        }
        w3_b173::FontInfo::new(&info.font_data, info.data_offset)
    }
}

impl StbTrueType for RealStbTrueType {
    fn init_font(&self, data: &[u8], offset: i32) -> Option<StbttFontInfo> {
        let parsed = w3_b173::FontInfo::new(data, offset)?;
        let (ascent, descent, line_gap) = parsed.font_v_metrics();
        Some(StbttFontInfo {
            data_offset: offset,
            num_glyphs: parsed.num_glyphs,
            scale: 0.0,
            ascent,
            descent,
            line_gap,
            font_data: std::sync::Arc::new(data.to_vec()),
        })
    }
    fn scale_for_pixel_height(&self, info: &StbttFontInfo, height: i32) -> f32 {
        Self::parsed(info)
            .map(|f| f.scale_for_pixel_height(height as f32))
            .unwrap_or(0.0)
    }
    fn get_font_v_metrics(&self, info: &StbttFontInfo) -> (i32, i32, i32) {
        match Self::parsed(info) {
            Some(f) => f.font_v_metrics(),
            None => (info.ascent, info.descent, info.line_gap),
        }
    }
    fn get_font_bounding_box(&self, info: &StbttFontInfo) -> (i32, i32, i32, i32) {
        Self::parsed(info)
            .map(|f| f.font_bounding_box())
            .unwrap_or((0, 0, 0, 0))
    }
    fn find_glyph_index(&self, info: &StbttFontInfo, codepoint: i32) -> i32 {
        Self::parsed(info)
            .map(|f| f.find_glyph_index(codepoint))
            .unwrap_or(0)
    }
    fn get_glyph_box(&self, info: &StbttFontInfo, glyph_index: i32) -> (i32, i32, i32, i32) {
        // B173: None ⇔ пустой/отсутствующий глиф; в C out-параметры при этом
        // не писались (в StbFont.cpp — UB). Трейт возвращает кортеж всегда.
        Self::parsed(info)
            .and_then(|f| f.glyph_box(glyph_index))
            .unwrap_or((0, 0, 0, 0))
    }
    fn get_codepoint_h_metrics(&self, info: &StbttFontInfo, codepoint: i32) -> (i32, i32) {
        Self::parsed(info)
            .map(|f| f.codepoint_h_metrics(codepoint))
            .unwrap_or((0, 0))
    }
    fn get_codepoint_bitmap(
        &self,
        info: &StbttFontInfo,
        scale_x: f32,
        scale_y: f32,
        codepoint: i32,
    ) -> Option<GlyphBitmap> {
        let b = Self::parsed(info)?.codepoint_bitmap(scale_x, scale_y, codepoint)?;
        Some(GlyphBitmap {
            width: b.width,
            rows: b.height,
            left: b.xoff,
            top: b.yoff,
            data: b.pixels,
        })
    }
}

/// Ошибка чтения файла шрифта в `Create` (две разные C-строки лога).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontReadError {
    /// `fopen(...) == NULL` — "Unable to open font %s!\n".
    Open,
    /// `fread(...) != len` — "Unable to read font file %s!\n".
    Short,
}

/// Платформенное окружение поиска/чтения файла шрифта. Дефолты нейтральные:
/// `false`/`None`/пустая строка/`Err(Open)`, без паник (реальная реализация —
/// [`RealFontLocator`]).
pub trait FontLocator {
    /// `access(path, R_OK) == 0` (Android/Apple-ветки).
    fn file_readable(&self, _path: &str) -> bool {
        false
    }
    /// Linux: `popen(cmd)` + `fgets` + `pclose`. `Some(строка)` — первая
    /// строка вывода (адаптер отрезает trailing '\n', как пустой вывод
    /// `fc-match -f %{file}`); `None` — pipe не открылся или статус ≠ 0.
    fn fontconfig_match(&self, _command: &str) -> Option<String> {
        None
    }
    /// Win32: `getenv("WINDIR")`. В C null → UB в snprintf; адаптеру
    /// рекомендуется пустая строка (см. SUMMARY).
    fn windir(&self) -> String {
        String::new()
    }
    /// `fopen`+`fread` целиком (проверка длины — на адаптере:
    /// `Short` ⇔ прочитано меньше, чем размер файла).
    fn read_font_file(&self, _path: &str) -> Result<Vec<u8>, FontReadError> {
        Err(FontReadError::Open)
    }
}

/// Готовый нейтральный стаб локатора: все дефолты трейта, без паник.
pub struct FontLocatorStub;
impl FontLocator for FontLocatorStub {}

/// Общие каталоги шрифтов для фолбэк-скана [`RealFontLocator`]:
/// `$XDG_DATA_HOME/fonts`, `$XDG_DATA_DIRS/*/fonts`, `~/.fonts`,
/// `~/.local/share/fonts`, затем системные `/usr/share/fonts`,
/// `/usr/local/share/fonts`, `/system/fonts` (Android), `/Library/Fonts`
/// и `/Library/Fonts/Supplemental` (Apple). Порядок = приоритет при дублях.
pub fn common_font_dirs() -> Vec<std::path::PathBuf> {
    use std::path::PathBuf;
    let mut dirs: Vec<PathBuf> = Vec::new();
    let mut push = |p: PathBuf| {
        if !dirs.contains(&p) {
            dirs.push(p);
        }
    };
    if let Some(x) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        push(PathBuf::from(x).join("fonts"));
    }
    if let Some(xs) = std::env::var_os("XDG_DATA_DIRS") {
        for part in xs.to_string_lossy().split(':') {
            if !part.is_empty() {
                let mut p = PathBuf::from(part);
                p.push("fonts");
                push(p);
            }
        }
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        let h = PathBuf::from(home);
        push(h.join(".fonts"));
        push(h.join(".local/share/fonts"));
    }
    for d in [
        "/usr/share/fonts",
        "/usr/local/share/fonts",
        "/system/fonts",
        "/Library/Fonts",
        "/Library/Fonts/Supplemental",
    ] {
        push(PathBuf::from(d));
    }
    dirs
}

/// Нормализация для матчинга имён шрифтов: lower-case, только alphanumeric
/// (пробелы/`-`/`_`/`.` сбрасываются: "Liberation Sans" → "liberationsans").
fn normalize_font_token(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Разбор команды Linux-ветки C: `fc-match -f %{file} "<name>"[:style=…][:weight=N]`
/// → (имя, italic?, bold?(weight>500)). `None` — нет кавычек.
fn parse_fc_match_command(command: &str) -> Option<(String, bool, bool)> {
    let start = command.find('"')?;
    let rest = &command[start + 1..];
    let end = rest.find('"')?;
    let name = rest[..end].to_string();
    let tail = rest[end + 1..].to_ascii_lowercase();
    let italic = tail.contains("italic");
    let weight: i32 = tail
        .split("weight=")
        .nth(1)
        .map(|s| {
            s.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse()
                .unwrap_or(0)
        })
        .unwrap_or(0);
    Some((name, italic, weight > 500))
}

/// Стилевой скор файла шрифта по нормализованному имени файла:
/// совпадение italic/bold-запроса +5, лишние italic/bold −5.
fn font_file_score(normalized_stem: &str, want_italic: bool, want_bold: bool) -> i32 {
    let is_italic = normalized_stem.contains("italic") || normalized_stem.contains("oblique");
    let is_bold = normalized_stem.contains("bold");
    let mut score = 10;
    if want_italic && is_italic {
        score += 5;
    }
    if !want_italic && is_italic {
        score -= 5;
    }
    if want_bold && is_bold {
        score += 5;
    }
    if !want_bold && is_bold {
        score -= 5;
    }
    score
}

/// Рекурсивный сбор `.ttf/.otf/.ttc` под каталогом (детерминированно:
/// записи отсортированы по пути; симлинк-каталоги не обходятся, глубина ≤ 8).
fn collect_font_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>, depth: u32) {
    if depth > 8 {
        return;
    }
    let mut entries: Vec<_> = match std::fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(Result::ok).collect(),
        Err(_) => return,
    };
    entries.sort_by_key(|e| e.path());
    for entry in entries {
        let ft = match entry.file_type() {
            Ok(ft) => ft,
            Err(_) => continue,
        };
        let path = entry.path();
        if ft.is_dir() {
            collect_font_files(&path, out, depth + 1);
        } else if ft.is_file() {
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if matches!(ext.as_str(), "ttf" | "otf" | "ttc") {
                out.push(path);
            }
        }
    }
}

/// Конкретная реализация [`FontLocator`] на std (REALIZATION, без libc):
/// `file_readable` — обычный файл + успешный `File::open`, `windir` — env `WINDIR`,
/// `read_font_file` — open + чтение целиком с проверкой длины по metadata
/// (C: `fread != len` → `Short`), `fontconfig_match` — `sh -c <command>`
/// (как `popen` в C) с фолбэком на скан [`RealFontLocator::font_dirs`],
/// когда `fc-match` недоступен/упал или отключён (`use_fontconfig=false`).
#[derive(Clone, Debug)]
pub struct RealFontLocator {
    /// Каталоги фолбэк-скана (см. [`common_font_dirs`]).
    pub font_dirs: Vec<std::path::PathBuf>,
    /// Гонять ли настоящую `fc-match` команду перед сканом.
    pub use_fontconfig: bool,
}

impl Default for RealFontLocator {
    fn default() -> Self {
        Self::new()
    }
}

impl RealFontLocator {
    pub fn new() -> Self {
        Self {
            font_dirs: common_font_dirs(),
            use_fontconfig: true,
        }
    }

    /// Локатор только со сканом заданных каталогов (+ `fc-match`, если
    /// `use_fontconfig` не выключить полем после создания).
    pub fn with_font_dirs(font_dirs: Vec<std::path::PathBuf>) -> Self {
        Self {
            font_dirs,
            use_fontconfig: true,
        }
    }

    /// Фолбэк fontconfig: скан каталогов по имени из команды. Имя матчится
    /// по нормализованному имени файла (+стиль/вес); пустое имя или имя без
    /// совпадений → лучший «дефолтный» файл (как настоящий `fc-match ""`),
    /// `None` только если шрифтовых файлов в каталогах нет вовсе.
    fn fontconfig_fallback_scan(&self, command: &str) -> Option<String> {
        let (name, want_italic, want_bold) = parse_fc_match_command(command)?;
        let wanted = normalize_font_token(&name);
        let mut candidates: Vec<std::path::PathBuf> = Vec::new();
        for d in &self.font_dirs {
            collect_font_files(d, &mut candidates, 0);
        }
        if candidates.is_empty() {
            return None;
        }
        let score_of = |p: &std::path::PathBuf| -> (i32, String) {
            let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            (
                font_file_score(&normalize_font_token(&stem), want_italic, want_bold),
                p.to_string_lossy().into_owned(),
            )
        };
        let mut scored: Vec<(i32, String)> = candidates
            .iter()
            .filter(|p| {
                if wanted.is_empty() {
                    return true;
                }
                let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                normalize_font_token(&stem).contains(&wanted)
            })
            .map(score_of)
            .collect();
        if scored.is_empty() {
            // fc-match подставляет дефолтный шрифт и для неизвестных имён.
            scored = candidates.iter().map(score_of).collect();
        }
        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        scored.into_iter().next().map(|(_, p)| p)
    }
}

impl FontLocator for RealFontLocator {
    fn file_readable(&self, path: &str) -> bool {
        // Приближение access(R_OK): обычный файл, который реально открывается
        // (каталог/отсутствующий/нечитаемый по правам путь → false).
        std::fs::metadata(path).map(|m| m.is_file()).unwrap_or(false)
            && std::fs::File::open(path).is_ok()
    }

    fn fontconfig_match(&self, command: &str) -> Option<String> {
        if self.use_fontconfig {
            if let Some(line) = run_fontconfig_command(command) {
                return Some(line);
            }
        }
        self.fontconfig_fallback_scan(command)
    }

    fn windir(&self) -> String {
        std::env::var_os("WINDIR")
            .map(|v| v.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    fn read_font_file(&self, path: &str) -> Result<Vec<u8>, FontReadError> {
        use std::io::Read as _;
        let mut file = std::fs::File::open(path).map_err(|_| FontReadError::Open)?;
        let len = file.metadata().map_err(|_| FontReadError::Short)?.len();
        let mut data = Vec::new();
        file.read_to_end(&mut data).map_err(|_| FontReadError::Short)?;
        // C: fread(m_pFontData, 1, len, fd) != len → ошибка чтения.
        if data.len() as u64 != len {
            return Err(FontReadError::Short);
        }
        Ok(data)
    }
}

/// `popen(cmd, "r")` + `fgets` + `pclose`: первая строка stdout при
/// успешном статусе; spawn-fail/статус ≠ 0 → `None` (C при этом логировал
/// отдельную вторую строку — трейт сводит оба случая в `None`, см. SUMMARY).
fn run_fontconfig_command(command: &str) -> Option<String> {
    let output = std::process::Command::new("sh")
        .arg("-c")
        .arg(command)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    // fgets в C сохранял trailing '\n'; fc-match -f %{file} его не печатает,
    // а трейт требует обрезанную строку — lines() её и отрезает.
    // Пустой вывод со статусом 0 трактуем как отсутствие результата: вызывающий
    // фолбэк-скан тогда подберёт шрифт из каталогов вместо пустого пути.
    let line = text.lines().next().unwrap_or("").to_string();
    if line.is_empty() {
        None
    } else {
        Some(line)
    }
}

/// `Con_DPrintf`. Дефолт — no-op (точные строки сообщений сохранены в коде).
pub trait FontLog {
    fn dprintf(&self, _msg: &str) {}
}
impl FontLog for () {}
pub struct NoopFontLog;
impl FontLog for NoopFontLog {}

/// dedup: `struct abc_t` (StbFont.h) — запись ABC-кэша (`CUtlRBTree<abc_t,int>`,
/// ключ — `ch`). Порядок — по `ch`, как `operator<` в C.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AbcT {
    pub ch: i32,
    pub a: i32,
    pub b: i32,
    pub c: i32,
}
impl PartialOrd for AbcT {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for AbcT {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.ch.cmp(&other.ch)
    }
}

/// dedup: поля `CBaseFont` (BaseFontBackend.h), нужные этому бэкенду и
/// пост-эффектам `Apply*`. Атлас (`UploadGlyphsForRanges`/`DrawCharacter`,
/// поля glyphs) — не эта пара, см. NEEDS.
#[derive(Clone, Debug)]
#[allow(dead_code)] // additive: поле базы, этим бэкендом не читается
struct BaseFontCore {
    name: String, // m_szName[32]
    tall: i32,
    weight: i32,
    flags: i32,
    height: i32, // m_iHeight (без efx-смещения)
    max_char_width: i32,
    ascent: i32,
    additive: bool,
    blur: i32,
    brighten: f32,
    scanline_offset: i32,
    scanline_scale: f32,
    outline_size: i32,
    ellipsis_wide: i32,
}
impl Default for BaseFontCore {
    fn default() -> Self {
        Self {
            name: String::new(),
            tall: 0,
            weight: 0,
            flags: 0,
            height: 0,
            max_char_width: 0,
            ascent: 0,
            additive: false,
            blur: 0,
            brighten: 0.0,
            scanline_offset: 0,
            scanline_scale: 0.0,
            outline_size: 0,
            ellipsis_wide: 0,
        }
    }
}

/// `class CStbFont : public CBaseFont` (StbFont.h).
pub struct CStbFont {
    base: BaseFontCore,
    // CUtlRBTree<abc_t,int> → BTreeMap по ch (dedup: порядок/поиск те же).
    abc_cache: std::collections::BTreeMap<i32, AbcT>,
    real_font_file: String, // m_szRealFontFile[4096]
    font_data: Option<Vec<u8>>, // m_pFontData (в C: len+1 байт, последний неиниц.)
    font_info: Option<StbttFontInfo>, // m_fontInfo (stbtt_fontinfo, dedup-стаб)
    scale: f32,
}

impl Default for CStbFont {
    fn default() -> Self {
        Self::new()
    }
}

impl CStbFont {
    pub fn new() -> Self {
        Self {
            base: BaseFontCore::default(),
            abc_cache: std::collections::BTreeMap::new(),
            real_font_file: String::new(),
            font_data: None,
            font_info: None,
            scale: 0.0,
        }
    }

    // --- Геттеры CBaseFont (dedup) ---
    pub fn get_name(&self) -> &str {
        &self.base.name
    }
    pub fn get_tall(&self) -> i32 {
        self.base.tall
    }
    pub fn get_weight(&self) -> i32 {
        self.base.weight
    }
    pub fn get_flags(&self) -> i32 {
        self.base.flags
    }
    pub fn get_ascent(&self) -> i32 {
        self.base.ascent
    }
    pub fn get_max_char_width(&self) -> i32 {
        self.base.max_char_width
    }
    pub fn get_efx_offset(&self) -> i32 {
        self.base.blur + self.base.outline_size
    }
    /// `GetHeight() = m_iHeight + GetEfxOffset()`.
    pub fn get_height(&self) -> i32 {
        self.base.height + self.get_efx_offset()
    }
    pub fn get_ellipsis_wide(&self) -> i32 {
        self.base.ellipsis_wide
    }
    /// Ставит интегратор/атлас (в C — `UploadGlyphsForRanges` из BaseFontBackend).
    pub fn set_ellipsis_wide(&mut self, v: i32) {
        self.base.ellipsis_wide = v;
    }
    pub fn get_scale(&self) -> f32 {
        self.scale
    }
    pub fn get_real_font_file(&self) -> &str {
        &self.real_font_file
    }
    pub fn font_data_len(&self) -> usize {
        self.font_data.as_ref().map_or(0, Vec::len)
    }
    pub fn abc_cache_len(&self) -> usize {
        self.abc_cache.len()
    }
    pub fn get_cached_abc(&self, ch: i32) -> Option<(i32, i32, i32)> {
        self.abc_cache.get(&ch).map(|e| (e.a, e.b, e.c))
    }

    /// dedup: `CBaseFont::IsEqualTo` (stricmp по имени).
    pub fn is_equal_to(&self, name: &str, tall: i32, weight: i32, blur: i32, flags: i32) -> bool {
        if !self.base.name.eq_ignore_ascii_case(name) {
            return false;
        }
        self.base.tall == tall
            && self.base.weight == weight
            && self.base.blur == blur
            && self.base.flags == flags
    }

    /// dedup: `CBaseFont::GetTextureName` (манглинг атрибутов в имя текстуры).
    /// `len` — размер буфера dst в C (результат обрезан до `len-1` символов).
    pub fn get_texture_name(&self, len: usize) -> String {
        let mut attribs = String::new();
        if self.base.flags & FONT_ITALIC != 0 {
            attribs.push('i');
        }
        if self.base.flags & FONT_UNDERLINE != 0 {
            attribs.push('u');
        }
        if self.base.blur != 0 {
            // C: snprintf("g%i%.2f", blur, brighten)
            attribs.push_str(&format!("g{}{:.2}", self.base.blur, self.base.brighten));
        }
        if self.base.outline_size != 0 {
            attribs.push_str(&format!("o{}", self.base.outline_size));
        }
        if self.base.scanline_offset != 0 {
            attribs.push_str(&format!(
                "s{}{:.2}",
                self.base.scanline_offset, self.base.scanline_scale
            ));
        }
        let full = if attribs.is_empty() {
            format!(
                "{}_{}_{}_font.bmp",
                self.base.name, self.base.tall, self.base.weight
            )
        } else {
            format!(
                "{}_{}_{}_{}_font.bmp",
                self.base.name, self.base.tall, self.base.weight, attribs
            )
        };
        if len == 0 {
            String::new()
        } else {
            trunc_chars(&full, len - 1)
        }
    }

    /// `FindFontDataFile` (private в C): платформенный поиск файла шрифта.
    /// Возвращает путь (обрезан до буфера 4096, как snprintf в C) или `None`.
    /// `tall` в C не используется ни в одной ветке (сохраняется в сигнатуре).
    pub fn find_font_data_file(
        &self,
        name: &str,
        platform: FontPlatform,
        weight: i32,
        flags: i32,
        locator: &impl FontLocator,
        log: &impl FontLog,
    ) -> Option<String> {
        match platform {
            FontPlatform::Android => find_font_android(name, weight, flags, locator),
            FontPlatform::Linux => {
                self.find_font_linux(name, weight, flags, locator, log)
            }
            FontPlatform::Apple => find_font_apple(name, weight, flags, locator),
            FontPlatform::Windows => Some(find_font_windows(name, locator)),
        }
    }

    fn find_font_linux(
        &self,
        name: &str,
        weight: i32,
        flags: i32,
        locator: &impl FontLocator,
        log: &impl FontLog,
    ) -> Option<String> {
        // C: char cmd[256]; snprintf("fc-match -f %%{file} \"%s\"", name) +
        // ":style=Italic" / ":weight=%d", cmd обрезается до 255 символов.
        let mut cmd = format!("fc-match -f %{{file}} \"{}\"", name);
        if flags & FONT_ITALIC != 0 {
            cmd.push_str(":style=Italic");
        }
        if weight > 500 {
            cmd.push_str(&format!(":weight={}", weight));
        }
        let cmd = trunc_chars(&cmd, 255);

        let line = match locator.fontconfig_match(&cmd) {
            Some(l) => l,
            None => {
                log.dprintf("fontconfig: Error opening pipe!\n");
                return None;
            }
        };
        // C: fgets(dataFile, 4096, fp) — строка точки в точку до '\n'.
        let data_file = trunc_chars(&line, 4095);
        log.dprintf(&format!("fontconfig: {} -> {}\n", name, data_file));

        // fallback with empty fontname if font not found (strlen < 2)
        if data_file.len() < 2 {
            if !name.is_empty() {
                return self.find_font_linux("", weight, flags, locator, log);
            }
            return None;
        }
        Some(data_file)
    }

    /// `CStbFont::Create`. Порядок присвоений и очистки имени — как в C:
    /// параметры пишутся всегда; имя сбрасывается при провале поиска файла
    /// и при провале `stbtt_InitFont`, но НЕ при ошибках чтения файла.
    #[allow(clippy::too_many_arguments)]
    pub fn create(
        &mut self,
        stb: &impl StbTrueType,
        locator: &impl FontLocator,
        log: &impl FontLog,
        platform: FontPlatform,
        name: &str,
        tall: i32,
        weight: i32,
        blur: i32,
        brighten: f32,
        outline_size: i32,
        scanline_offset: i32,
        scanline_scale: f32,
        flags: i32,
    ) -> bool {
        self.base.name = trunc_chars(name, 31); // Q_strncpy(m_szName, name, 32)
        self.base.tall = tall;
        self.base.weight = weight;
        self.base.flags = flags;
        self.base.blur = blur;
        self.base.brighten = brighten;
        self.base.outline_size = outline_size;
        self.base.scanline_offset = scanline_offset;
        self.base.scanline_scale = scanline_scale;

        let data_file = match self.find_font_data_file(name, platform, weight, flags, locator, log)
        {
            Some(p) => p,
            None => {
                log.dprintf(&format!("Unable to find font named {}\n", name));
                self.base.name.clear();
                return false;
            }
        };
        self.real_font_file = trunc_chars(&data_file, 4095);

        let data = match locator.read_font_file(&self.real_font_file.clone()) {
            Ok(d) => d,
            Err(FontReadError::Open) => {
                log.dprintf(&format!("Unable to open font {}!\n", self.real_font_file));
                return false;
            }
            Err(FontReadError::Short) => {
                log.dprintf(&format!(
                    "Unable to read font file {}!\n",
                    self.real_font_file
                ));
                return false;
            }
        };

        let info = match stb.init_font(&data, 0) {
            Some(i) => i,
            None => {
                log.dprintf(&format!("Unable to create font {}!\n", self.real_font_file));
                self.base.name.clear();
                self.font_info = None;
                return false;
            }
        };
        self.font_data = Some(data);
        self.font_info = Some(info.clone());

        // HACKHACK: for some reason size scales between ft2 and stbtt are different
        self.scale = stb.scale_for_pixel_height(&info, tall + 2);
        let (ascent, _descent, _line_gap) = stb.get_font_v_metrics(&info);
        self.base.ascent = (ascent as f32 * self.scale) as i32;

        let (x0, y0, x1, y1) = stb.get_font_bounding_box(&info);
        self.base.height = ((y1 - y0) as f32 * self.scale) as i32; // maybe wrong!
        self.base.max_char_width = ((x1 - x0) as f32 * self.scale) as i32; // maybe wrong!
        true
    }

    /// `GetCharABCWidths`: кэш по ch, иначе метрики через stbtt + правки
    /// blur/outline/'+1px margin'. Без созданного шрифта возвращает (0,0,0)
    /// без записи в кэш (в C — UB на нулевом m_fontInfo, см. SUMMARY).
    pub fn get_char_abc_widths(
        &mut self,
        stb: &impl StbTrueType,
        ch: i32,
    ) -> (i32, i32, i32) {
        if let Some(e) = self.abc_cache.get(&ch) {
            return (e.a, e.b, e.c);
        }
        let info = match &self.font_info {
            Some(i) => i.clone(),
            None => return (0, 0, 0),
        };

        let glyph_id = stb.find_glyph_index(&info, ch);
        let (x0, _y0, x1, _y1) = stb.get_glyph_box(&info, glyph_id);
        let (hori_advance, hori_bearing_x) = stb.get_codepoint_h_metrics(&info, ch);
        let width = x1 - x0;

        let mut find = AbcT {
            ch,
            a: (hori_bearing_x as f32 * self.scale) as i32,
            b: (width as f32 * self.scale) as i32,
            c: ((hori_advance - hori_bearing_x - width) as f32 * self.scale) as i32,
        };
        find.a -= self.base.blur + self.base.outline_size;
        find.b += self.base.blur + self.base.outline_size;
        // HACKHACK: stbtt does not support hinting, +1px margin.
        find.b += 1;
        if self.base.outline_size != 0 {
            if find.a < 0 {
                find.a += self.base.outline_size;
            }
            if find.c < 0 {
                find.c += self.base.outline_size;
            }
        }
        let out = (find.a, find.b, find.c);
        self.abc_cache.insert(ch, find);
        out
    }

    /// `HasChar`: в C всегда `true` (ch не проверяется).
    pub fn has_char(&self, _ch: i32) -> bool {
        true
    }

    /// `GetCharRGBA`: растеризация через stbtt + блит в RGBA-буфер с
    /// клиппингом (pushDown/pushLeft, xstart/ystart/xend/yend) и
    /// пост-эффектами. `pt` в C не используется (сохраняется в сигнатуре).
    /// Возвращает `drawSize` (в C — out-параметр).
    pub fn get_char_rgba(
        &mut self,
        stb: &impl StbTrueType,
        ch: i32,
        _pt: Point,
        sz: Size,
        rgba: &mut [u8],
    ) -> Size {
        let _ = self.get_char_abc_widths(stb, ch); // speed up cache

        let (bm_width, bm_rows, bm_left, bm_top, buf): (i32, i32, i32, i32, Vec<u8>) =
            match &self.font_info {
                Some(info) => match stb.get_codepoint_bitmap(info, self.scale, self.scale, ch) {
                    Some(b) => (b.width, b.rows, b.left, b.top, b.data),
                    None => (0, 0, 0, 0, Vec::new()),
                },
                None => (0, 0, 0, 0, Vec::new()),
            };

        let push_down = self.base.ascent.wrapping_add(bm_top);
        let push_left = bm_left;

        let mut ystart = 0;
        if push_down < 0 {
            ystart = push_down.wrapping_neg();
        }
        let mut xstart = 0;
        if push_left < 0 {
            xstart = push_left.wrapping_neg();
        }
        let mut yend = bm_rows;
        if push_down.wrapping_add(yend) > sz.h {
            yend = yend.wrapping_add(sz.h.wrapping_sub(push_down.wrapping_add(yend)));
        }
        let mut xend = bm_width;
        if push_left.wrapping_add(xend) > sz.w {
            xend = xend.wrapping_add(sz.w.wrapping_sub(push_left.wrapping_add(xend)));
        }

        let efx = self.base.blur.wrapping_add(self.base.outline_size);
        let mut j = ystart;
        while j < yend {
            let mut i = xstart;
            while i < xend {
                // dst = rgba + 4*sz.w*(ystart+pushDown) + 4*sz.w*(j-ystart)
                //       + 4*(blur+outline) + 4*(i-xstart)
                let off = 4i64 * sz.w as i64 * (j as i64 + push_down as i64)
                    + 4i64 * efx as i64
                    + 4i64 * (i as i64 - xstart as i64);
                // C: buf стартует с &buf[ystart*bm_width] → индекс j*bm_width+i
                let boff = (j.wrapping_mul(bm_width).wrapping_add(i)) as i64;
                let alpha = if boff >= 0 {
                    buf.get(boff as usize).copied().unwrap_or(0)
                } else {
                    0
                };
                if off >= 0 && (off as usize) + 4 <= rgba.len() {
                    let px: [u8; 4] = if alpha > 0 {
                        pack_rgba(0xFF, 0xFF, 0xFF, alpha as u32).to_le_bytes()
                    } else {
                        [0, 0, 0, 0]
                    };
                    rgba[off as usize..off as usize + 4].copy_from_slice(&px);
                }
                i = i.wrapping_add(1);
            }
            j = j.wrapping_add(1);
        }

        let draw_size = Size {
            w: (xend - xstart)
                .wrapping_add(self.base.blur.wrapping_mul(2))
                .wrapping_add(self.base.outline_size.wrapping_mul(2)),
            h: (yend - ystart)
                .wrapping_add(self.base.blur.wrapping_mul(2))
                .wrapping_add(self.base.outline_size.wrapping_mul(2)),
        };

        self.apply_blur(sz, rgba);
        self.apply_outline(Point::new(xstart, ystart), sz, rgba);
        self.apply_scanline(sz, rgba);
        self.apply_strikeout(sz, rgba);
        draw_size
    }

    // --- Пост-эффекты CBaseFont (dedup, BaseFontBackend.cpp) ---
    // В C они protected-методы базы; здесь pub — интегратору/атласу вызывать
    // напрямую для других бэкендов после dedup базы.

    /// dedup: `CBaseFont::ApplyBlur` (гаусс по альфе, brighten-множитель).
    pub fn apply_blur(&self, rgba_sz: Size, rgba: &mut [u8]) {
        if self.base.blur == 0 || rgba_sz.w <= 0 || rgba_sz.h <= 0 {
            return;
        }
        let blur = self.base.blur;
        if blur < 0 {
            return; // в C: new float[отрицательное] — UB, здесь безопасный выход
        }
        let size = (rgba_sz.w as usize)
            .saturating_mul(rgba_sz.h as usize)
            .saturating_mul(4);
        let avail = size.min(rgba.len());
        let src: Vec<u8> = rgba[..avail].to_vec();

        let mut sigma2 = 0.5f64 * blur as f64;
        sigma2 *= sigma2;
        let norm = 1.0f64 / (2.0f64 * 3.14f64 * sigma2).sqrt();
        let dist_len = (blur as usize) * 2 + 1;
        let mut distribution = vec![0f32; dist_len];
        for x in 0..dist_len {
            let val = x as i32 - blur;
            let v = norm * (2.7f64).powf(-1.0 * (val * val) as f64 / (2.0 * sigma2));
            distribution[x] = (v * self.base.brighten as f64) as f32;
        }

        let mut idx = 0usize;
        for y in 0..rgba_sz.h {
            for x in 0..rgba_sz.w {
                let off = idx * 4;
                if off + 4 <= rgba.len() {
                    let mut dest = [0u8; 4];
                    dest.copy_from_slice(&rgba[off..off + 4]);
                    self.get_blur_value_for_pixel(
                        &distribution,
                        &src,
                        Point::new(x, y),
                        rgba_sz,
                        &mut dest,
                    );
                    rgba[off..off + 4].copy_from_slice(&dest);
                }
                idx += 1;
            }
        }
    }

    fn get_blur_value_for_pixel(
        &self,
        distribution: &[f32],
        src: &[u8],
        pt: Point,
        sz: Size,
        dest: &mut [u8; 4],
    ) {
        let blur = self.base.blur;
        let mut accum = 0.0f32;
        // В C верхние границы эксклюзивны (x < maxX) — сохранено как есть.
        let max_x = pt.x.saturating_add(blur).min(sz.w);
        let min_x = pt.x.saturating_sub(blur).max(0);
        let mut x = min_x;
        while x < max_x {
            let max_y = pt.y.saturating_add(blur).min(sz.h);
            let min_y = pt.y.saturating_sub(blur).max(0);
            let mut y = min_y;
            while y < max_y {
                let spos = ((x + y * sz.w) * 4) as usize;
                if spos + 3 < src.len() {
                    let wi = ((x - pt.x) + blur) as usize;
                    let wj = ((y - pt.y) + blur) as usize;
                    if wi < distribution.len() && wj < distribution.len() {
                        accum += src[spos + 3] as f32
                            * (distribution[wi] * distribution[wj]);
                    }
                }
                y += 1;
            }
            x += 1;
        }
        dest[0] = 255;
        dest[1] = 255;
        dest[2] = 255;
        dest[3] = ((accum + 0.5f32) as i32).min(255) as u8;
    }

    /// dedup: `CBaseFont::ApplyOutline`. Квирк C сохранён: цикл идёт
    /// `y` от `pt.x`, `x` от `pt.y` (x/y перепутаны в оригинале).
    pub fn apply_outline(&self, pt: Point, rgba_sz: Size, rgba: &mut [u8]) {
        let o = self.base.outline_size;
        if o == 0 {
            return;
        }
        let mut y = pt.x;
        while y < rgba_sz.h {
            let mut x = pt.y;
            while x < rgba_sz.w {
                let idx = ((x + y * rgba_sz.w) * 4) as usize;
                if idx + 3 < rgba.len() && rgba[idx + 3] == 0 && x >= 0 && y >= 0 {
                    let mut sx = -o;
                    while sx <= o {
                        let mut sy = -o;
                        while sy <= o {
                            if sx != 0 || sy != 0 {
                                let tx = sx + x;
                                let ty = sy + y;
                                if tx >= 0
                                    && tx < rgba_sz.w
                                    && ty >= 0
                                    && ty < rgba_sz.h
                                {
                                    let tidx = ((tx + ty * rgba_sz.w) * 4) as usize;
                                    if tidx + 3 < rgba.len()
                                        && !(rgba[tidx] == 0
                                            || rgba[tidx + 1] == 0
                                            || rgba[tidx + 3] == 0)
                                    {
                                        rgba[idx] = 0;
                                        rgba[idx + 1] = 0;
                                        rgba[idx + 2] = 0;
                                        rgba[idx + 3] = 255; // C: src[3] = -1
                                    }
                                }
                            }
                            sy += 1;
                        }
                        sx += 1;
                    }
                }
                x += 1;
            }
            y += 1;
        }
    }

    /// dedup: `CBaseFont::ApplyScanline`.
    pub fn apply_scanline(&self, rgba_sz: Size, rgba: &mut [u8]) {
        if self.base.scanline_offset < 2 {
            return;
        }
        let off = self.base.scanline_offset;
        for y in 0..rgba_sz.h {
            if y % off == 0 {
                continue;
            }
            for x in 0..rgba_sz.w {
                let idx = ((x + y * rgba_sz.w) * 4) as usize;
                if idx + 2 < rgba.len() {
                    for c in 0..3 {
                        // C: byte *= float (trunc к int, затем mod 256)
                        rgba[idx + c] =
                            ((rgba[idx + c] as f32 * self.base.scanline_scale) as i32) as u8;
                    }
                }
            }
        }
    }

    /// dedup: `CBaseFont::ApplyStrikeout`.
    pub fn apply_strikeout(&self, rgba_sz: Size, rgba: &mut [u8]) {
        if self.base.flags & FONT_STRIKEOUT == 0 {
            return;
        }
        let y = (rgba_sz.h as f32 * 0.5f32) as i32;
        if y < 0 || y >= rgba_sz.h {
            return;
        }
        for x in 0..rgba_sz.w {
            let idx = ((x + y * rgba_sz.w) * 4) as usize;
            if idx + 3 < rgba.len() {
                rgba[idx] = 127;
                rgba[idx + 1] = 127;
                rgba[idx + 2] = 127;
                rgba[idx + 3] = 255;
            }
        }
    }
}

fn find_font_android(
    name: &str,
    weight: i32,
    flags: i32,
    locator: &impl FontLocator,
) -> Option<String> {
    // Silly code to load fonts on Android (комментарий оригинала).
    let (font_file_name, post): (&str, Option<&str>) =
        if name == "Roboto" || name == "RobotoCondensed" {
            let p = if weight > 500 {
                if flags & FONT_ITALIC != 0 {
                    Some("BoldItalic")
                } else {
                    Some("Bold")
                }
            } else if weight < 400 {
                if flags & FONT_ITALIC != 0 {
                    Some("LightItalic")
                } else {
                    Some("Light")
                }
            } else if flags & FONT_ITALIC != 0 {
                Some("Italic")
            } else {
                Some("Regular")
            };
            (name, p)
        } else {
            // DroidSans
            let p = if weight > 500 { Some("Bold") } else { None };
            ("DroidSans", p)
        };

    let make = |file: &str, post: Option<&str>| -> String {
        let s = match post {
            Some(p) => format!("/system/fonts/{}-{}.ttf", file, p),
            None => format!("/system/fonts/{}.ttf", file),
        };
        trunc_chars(&s, 4095)
    };

    let path = make(font_file_name, post);
    if locator.file_readable(&path) {
        return Some(path);
    }
    if name == "DroidSans" {
        return None; // can't even fallback to droid sans
    }
    let fb_post = if weight > 500 { Some("Bold") } else { None };
    let path = make("DroidSans", fb_post);
    if locator.file_readable(&path) {
        Some(path)
    } else {
        None
    }
}

fn find_font_apple(
    name: &str,
    weight: i32,
    flags: i32,
    locator: &impl FontLocator,
) -> Option<String> {
    // Silly code to load fonts on OSX (комментарий оригинала).
    let (font_file_name, post): (&str, Option<&str>) = if name == "Trebuchet MS" {
        let p = if weight > 500 {
            if flags & FONT_ITALIC != 0 {
                Some("Bold Italic")
            } else {
                Some("Bold")
            }
        } else if flags & FONT_ITALIC != 0 {
            Some("Italic")
        } else {
            None
        };
        (name, p)
    } else {
        // DroidSans (комментарий оригинала; фактически Tahoma)
        let p = if weight > 500 { Some("Bold") } else { None };
        ("Tahoma", p)
    };

    let make = |file: &str, post: Option<&str>| -> String {
        let s = match post {
            Some(p) => format!("/Library/Fonts/{} {}.ttf", file, p),
            None => format!("/Library/Fonts/{}.ttf", file),
        };
        trunc_chars(&s, 4095)
    };

    let path = make(font_file_name, post);
    if locator.file_readable(&path) {
        return Some(path);
    }
    if name == "Tahoma" {
        return None; // can't even fallback to Tahoma
    }
    let fb_post = if weight > 500 { Some("Bold") } else { None };
    let path = make("Tahoma", fb_post);
    if locator.file_readable(&path) {
        Some(path)
    } else {
        None
    }
}

fn find_font_windows(name: &str, locator: &impl FontLocator) -> String {
    let windir = locator.windir();
    let s = if name == "Arial" {
        format!("{}\\Fonts\\arial.ttf", windir)
    } else {
        format!("{}\\Fonts\\trebucbd.ttf", windir)
    };
    trunc_chars(&s, 4095) // в C всегда true (пути из snprintf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    struct FakeStb {
        scale: f32,
        ascent: i32,
        bbox: (i32, i32, i32, i32),
        glyph_box: (i32, i32, i32, i32),
        hmetrics: (i32, i32), // advance, bearingX
        bitmap: GlyphBitmap,
        height_arg: Cell<i32>,
        find_calls: Cell<usize>,
        bitmap_calls: Cell<usize>,
        init_ok: bool,
    }
    impl FakeStb {
        fn new() -> Self {
            Self {
                scale: 0.5,
                ascent: 100,
                bbox: (0, -20, 80, 30),
                glyph_box: (2, 0, 12, 10),
                hmetrics: (20, 4),
                bitmap: GlyphBitmap {
                    width: 2,
                    rows: 1,
                    left: 0,
                    top: -8,
                    data: vec![128, 0],
                },
                height_arg: Cell::new(0),
                find_calls: Cell::new(0),
                bitmap_calls: Cell::new(0),
                init_ok: true,
            }
        }
    }
    impl StbTrueType for FakeStb {
        fn init_font(&self, _d: &[u8], _o: i32) -> Option<StbttFontInfo> {
            if self.init_ok {
                Some(StbttFontInfo::default())
            } else {
                None
            }
        }
        fn scale_for_pixel_height(&self, _i: &StbttFontInfo, h: i32) -> f32 {
            self.height_arg.set(h);
            self.scale
        }
        fn get_font_v_metrics(&self, _i: &StbttFontInfo) -> (i32, i32, i32) {
            (self.ascent, -10, 0)
        }
        fn get_font_bounding_box(&self, _i: &StbttFontInfo) -> (i32, i32, i32, i32) {
            self.bbox
        }
        fn find_glyph_index(&self, _i: &StbttFontInfo, cp: i32) -> i32 {
            self.find_calls.set(self.find_calls.get() + 1);
            cp
        }
        fn get_glyph_box(&self, _i: &StbttFontInfo, _g: i32) -> (i32, i32, i32, i32) {
            self.glyph_box
        }
        fn get_codepoint_h_metrics(&self, _i: &StbttFontInfo, _cp: i32) -> (i32, i32) {
            self.hmetrics
        }
        fn get_codepoint_bitmap(
            &self,
            _i: &StbttFontInfo,
            _sx: f32,
            _sy: f32,
            _cp: i32,
        ) -> Option<GlyphBitmap> {
            self.bitmap_calls.set(self.bitmap_calls.get() + 1);
            Some(self.bitmap.clone())
        }
    }

    struct FakeLocator {
        readable: Vec<String>,
        fc_map: Vec<(String, String)>,
        fc_fail: bool,
        fc_cmds: RefCell<Vec<String>>,
        windir: String,
        data: Result<Vec<u8>, FontReadError>,
    }
    impl FakeLocator {
        fn new() -> Self {
            Self {
                readable: vec![],
                fc_map: vec![],
                fc_fail: false,
                fc_cmds: RefCell::new(vec![]),
                windir: "C:\\Windows".to_string(),
                data: Ok(vec![1, 2, 3, 4]),
            }
        }
    }
    impl FontLocator for FakeLocator {
        fn file_readable(&self, p: &str) -> bool {
            self.readable.iter().any(|r| r == p)
        }
        fn fontconfig_match(&self, cmd: &str) -> Option<String> {
            self.fc_cmds.borrow_mut().push(cmd.to_string());
            if self.fc_fail {
                return None;
            }
            // Ключ — имя внутри кавычек команды.
            let name = cmd.split('"').nth(1).unwrap_or("");
            Some(
                self.fc_map
                    .iter()
                    .find(|(k, _)| k == name)
                    .map(|(_, v)| v.clone())
                    .unwrap_or_default(),
            )
        }
        fn windir(&self) -> String {
            self.windir.clone()
        }
        fn read_font_file(&self, _p: &str) -> Result<Vec<u8>, FontReadError> {
            self.data.clone()
        }
    }

    struct FakeLog {
        msgs: RefCell<Vec<String>>,
    }
    impl FontLog for FakeLog {
        fn dprintf(&self, m: &str) {
            self.msgs.borrow_mut().push(m.to_string());
        }
    }

    fn created(stb: &FakeStb, loc: &FakeLocator) -> CStbFont {
        let mut f = CStbFont::new();
        let ok = f.create(
            stb,
            loc,
            &NoopFontLog,
            FontPlatform::Windows,
            "Arial",
            16,
            400,
            0,
            1.0,
            0,
            0,
            0.7,
            0,
        );
        assert!(ok);
        f
    }

    #[test]
    fn create_metrics_and_scale_arg() {
        let stb = FakeStb::new();
        let loc = FakeLocator::new();
        let f = created(&stb, &loc);
        assert_eq!(stb.height_arg.get(), 18); // tall+2
        assert_eq!(f.get_ascent(), 50); // 100*0.5
        assert_eq!(f.get_height(), 25); // (30-(-20))*0.5, без efx
        assert_eq!(f.get_max_char_width(), 40); // 80*0.5
        assert_eq!(f.get_tall(), 16);
        assert_eq!(f.get_real_font_file(), "C:\\Windows\\Fonts\\arial.ttf");
        assert_eq!(f.font_data_len(), 4);
        assert_eq!(f.get_scale(), 0.5);
    }

    #[test]
    fn create_find_failure_clears_name_but_keeps_params() {
        let stb = FakeStb::new();
        let loc = FakeLocator::new(); // ничего не readable
        let log = FakeLog {
            msgs: RefCell::new(vec![]),
        };
        let mut f = CStbFont::new();
        let ok = f.create(
            &stb,
            &loc,
            &log,
            FontPlatform::Android,
            "Roboto",
            16,
            400,
            0,
            1.0,
            0,
            0,
            0.7,
            0,
        );
        assert!(!ok);
        assert_eq!(f.get_name(), "");
        assert_eq!(f.get_tall(), 16);
        assert!(log
            .msgs
            .borrow()
            .iter()
            .any(|m| m == "Unable to find font named Roboto\n"));
    }

    #[test]
    fn create_open_failure_keeps_name_init_failure_clears() {
        let stb = FakeStb::new();
        let mut loc = FakeLocator::new();
        loc.data = Err(FontReadError::Open);
        let mut f = CStbFont::new();
        assert!(!f.create(
            &stb,
            &loc,
            &NoopFontLog,
            FontPlatform::Windows,
            "Arial",
            16,
            400,
            0,
            1.0,
            0,
            0,
            0.7,
            0
        ));
        assert_eq!(f.get_name(), "Arial");

        let stb2 = FakeStb {
            init_ok: false,
            ..FakeStb::new()
        };
        let loc2 = FakeLocator::new();
        let mut f2 = CStbFont::new();
        assert!(!f2.create(
            &stb2,
            &loc2,
            &NoopFontLog,
            FontPlatform::Windows,
            "Arial",
            16,
            400,
            0,
            1.0,
            0,
            0,
            0.7,
            0
        ));
        assert_eq!(f2.get_name(), "");
    }

    #[test]
    fn abc_math_and_cache() {
        let stb = FakeStb::new();
        let loc = FakeLocator::new();
        let mut f = created(&stb, &loc);
        f.base.blur = 1;
        // glyph box x0=2,x1=12 width=10; advance=20 bearing=4; scale .5 blur=1 outline=0
        // a=2-1=1; b=5+1+1=7; c=(20-4-10)*.5=3
        assert_eq!(f.get_char_abc_widths(&stb, 'A' as i32), (1, 7, 3));
        assert_eq!(f.get_char_abc_widths(&stb, 'A' as i32), (1, 7, 3));
        assert_eq!(stb.find_calls.get(), 1); // второй раз — кэш
        assert_eq!(f.abc_cache_len(), 1);
        assert_eq!(f.get_cached_abc('A' as i32), Some((1, 7, 3)));
    }

    #[test]
    fn abc_outline_negative_adjust() {
        let mut stb = FakeStb::new();
        stb.hmetrics = (2, -4); // advance=2, bearing=-4, width=10 (box 2..12)
        let loc = FakeLocator::new();
        let mut f = created(&stb, &loc);
        f.base.outline_size = 2;
        // a=-2 -2 = -4 -> +2 = -2; b=5+2+1=8; c=(2+4-10)*.5=-2 -> +2 = 0
        assert_eq!(f.get_char_abc_widths(&stb, 'B' as i32), (-2, 8, 0));
    }

    #[test]
    fn abc_without_font_returns_zero_no_cache() {
        let stb = FakeStb::new();
        let mut f = CStbFont::new();
        assert_eq!(f.get_char_abc_widths(&stb, 'A' as i32), (0, 0, 0));
        assert_eq!(f.abc_cache_len(), 0);
        assert_eq!(stb.find_calls.get(), 0);
    }

    #[test]
    fn rgba_blit_and_draw_size() {
        // ascent станет 50 (100*.5); bm_top=-48 в подделке ниже -> pushDown=2
        let mut stb = FakeStb::new();
        stb.bitmap.top = -48;
        let loc = FakeLocator::new();
        let mut f = created(&stb, &loc);
        let mut rgba = vec![0u8; 4 * 4 * 4];
        let ds = f.get_char_rgba(&stb, 'A' as i32, Point::default(), Size::new(4, 4), &mut rgba);
        assert_eq!(ds, Size::new(2, 1));
        // строка 2, пиксель 0: PackRGBA(255,255,255,128) LE = [255,255,255,128]
        let off = (2 * 4 + 0) * 4;
        assert_eq!(&rgba[off..off + 4], &[255, 255, 255, 128]);
        let off1 = (2 * 4 + 1) * 4; // alpha=0 -> ноль
        assert_eq!(&rgba[off1..off1 + 4], &[0, 0, 0, 0]);
        assert_eq!(stb.bitmap_calls.get(), 1);
        assert_eq!(stb.find_calls.get(), 1); // прогрев кэша в начале
    }

    #[test]
    fn rgba_clips_when_glyph_above_top() {
        // ascent=50; bm_top=-52 -> pushDown=-2, ystart=2; bitmap 1x3, строки alpha 10/20/30
        let mut stb = FakeStb::new();
        stb.bitmap = GlyphBitmap {
            width: 1,
            rows: 3,
            left: 0,
            top: -52,
            data: vec![10, 20, 30],
        };
        let loc = FakeLocator::new();
        let mut f = created(&stb, &loc);
        let mut rgba = vec![0u8; 4 * 4 * 4];
        let ds = f.get_char_rgba(&stb, 'A' as i32, Point::default(), Size::new(4, 4), &mut rgba);
        // yend=3 (pushDown+yend=1 <= 4), рисуется только bitmap-строка 2 (alpha 30) в строку 0
        assert_eq!(ds.h, 1); // yend-ystart = 3-2
        assert_eq!(&rgba[0..4], &[255, 255, 255, 30]);
    }

    #[test]
    fn rgba_clips_at_bottom_edge() {
        // ascent=50; bm_top=-48 -> pushDown=2; rows=3, sz.h=4 -> yend обрезается до 2
        let mut stb = FakeStb::new();
        stb.bitmap = GlyphBitmap {
            width: 1,
            rows: 3,
            left: 0,
            top: -48,
            data: vec![1, 2, 3],
        };
        let loc = FakeLocator::new();
        let mut f = created(&stb, &loc);
        let mut rgba = vec![0u8; 4 * 4 * 4];
        let ds = f.get_char_rgba(&stb, 'A' as i32, Point::default(), Size::new(4, 4), &mut rgba);
        assert_eq!(ds.h, 2);
        assert_eq!(rgba[(2 * 4) * 4 + 3], 1);
        assert_eq!(rgba[(3 * 4) * 4 + 3], 2);
    }

    #[test]
    fn has_char_always_true() {
        let f = CStbFont::new();
        assert!(f.has_char(0));
        assert!(f.has_char('A' as i32));
        assert!(f.has_char(0x110000));
    }

    #[test]
    fn find_linux_command_and_empty_fallback() {
        let loc = FakeLocator {
            fc_map: vec![
                ("MyFont".into(), String::new()),
                ("".into(), "/usr/share/fonts/default.ttf".into()),
            ],
            ..FakeLocator::new()
        };
        let f = CStbFont::new();
        let p = f
            .find_font_data_file("MyFont", FontPlatform::Linux, 600, FONT_ITALIC, &loc, &NoopFontLog)
            .unwrap();
        assert_eq!(p, "/usr/share/fonts/default.ttf");
        let cmds = loc.fc_cmds.borrow();
        assert_eq!(
            cmds[0],
            "fc-match -f %{file} \"MyFont\":style=Italic:weight=600"
        );
        assert!(cmds[1].contains("\"\""));
    }

    #[test]
    fn find_linux_pipe_failure_and_empty_name_failure() {
        let f = CStbFont::new();
        let mut loc = FakeLocator::new();
        loc.fc_fail = true;
        assert!(f
            .find_font_data_file("X", FontPlatform::Linux, 400, 0, &loc, &NoopFontLog)
            .is_none());
        let loc2 = FakeLocator::new(); // fc_map пуст -> "" для любого имени
        assert!(f
            .find_font_data_file("", FontPlatform::Linux, 400, 0, &loc2, &NoopFontLog)
            .is_none());
    }

    #[test]
    fn find_android_roboto_fallback_to_droidsans_bold() {
        let loc = FakeLocator {
            readable: vec!["/system/fonts/DroidSans-Bold.ttf".into()],
            ..FakeLocator::new()
        };
        let f = CStbFont::new();
        // Roboto BoldItalic отсутствует -> fallback DroidSans-Bold (weight>500)
        assert_eq!(
            f.find_font_data_file("Roboto", FontPlatform::Android, 600, FONT_ITALIC, &loc, &NoopFontLog),
            Some("/system/fonts/DroidSans-Bold.ttf".into())
        );
        // прямой хит: Roboto-Regular
        let loc2 = FakeLocator {
            readable: vec!["/system/fonts/Roboto-Regular.ttf".into()],
            ..FakeLocator::new()
        };
        assert_eq!(
            f.find_font_data_file("Roboto", FontPlatform::Android, 400, 0, &loc2, &NoopFontLog),
            Some("/system/fonts/Roboto-Regular.ttf".into())
        );
        // DroidSans без Bold при weight<=500 и отсутствии файла -> None
        let loc3 = FakeLocator::new();
        assert!(f
            .find_font_data_file("DroidSans", FontPlatform::Android, 400, 0, &loc3, &NoopFontLog)
            .is_none());
    }

    #[test]
    fn find_apple_and_windows() {
        let f = CStbFont::new();
        let loc = FakeLocator {
            readable: vec!["/Library/Fonts/Trebuchet MS Bold Italic.ttf".into()],
            ..FakeLocator::new()
        };
        assert_eq!(
            f.find_font_data_file("Trebuchet MS", FontPlatform::Apple, 600, FONT_ITALIC, &loc, &NoopFontLog),
            Some("/Library/Fonts/Trebuchet MS Bold Italic.ttf".into())
        );
        let locw = FakeLocator::new();
        assert_eq!(
            f.find_font_data_file("Arial", FontPlatform::Windows, 400, 0, &locw, &NoopFontLog),
            Some("C:\\Windows\\Fonts\\arial.ttf".into())
        );
        assert_eq!(
            f.find_font_data_file("Other", FontPlatform::Windows, 400, 0, &locw, &NoopFontLog),
            Some("C:\\Windows\\Fonts\\trebucbd.ttf".into())
        );
    }

    #[test]
    fn texture_name_and_is_equal() {
        let stb = FakeStb::new();
        let loc = FakeLocator::new();
        let mut f = created(&stb, &loc);
        assert_eq!(f.get_texture_name(256), "Arial_16_400_font.bmp");
        f.base.flags = FONT_ITALIC | FONT_UNDERLINE;
        f.base.blur = 2;
        f.base.brighten = 1.0;
        f.base.outline_size = 1;
        f.base.scanline_offset = 2;
        f.base.scanline_scale = 0.7;
        assert_eq!(
            f.get_texture_name(256),
            "Arial_16_400_iug21.00o1s20.70_font.bmp"
        );
        assert_eq!(f.get_texture_name(10), "Arial_16_"); // len-1 = 9 символов
        assert!(f.is_equal_to("arial", 16, 400, 2, FONT_ITALIC | FONT_UNDERLINE));
        assert!(!f.is_equal_to("arial", 16, 400, 0, FONT_ITALIC | FONT_UNDERLINE));
        assert!(!f.is_equal_to("other", 16, 400, 2, FONT_ITALIC | FONT_UNDERLINE));
    }

    #[test]
    fn scanline_and_strikeout_effects() {
        let stb = FakeStb::new();
        let loc = FakeLocator::new();
        let mut f = created(&stb, &loc);
        f.base.scanline_offset = 2;
        f.base.scanline_scale = 0.5;
        let mut rgba = vec![100u8; 2 * 2 * 4];
        f.apply_scanline(Size::new(2, 2), &mut rgba);
        // строка 0 кратна 2 — без изменений; строка 1: rgb 100*0.5=50, alpha не трогается
        assert_eq!(rgba[0], 100);
        assert_eq!(rgba[8], 50);
        assert_eq!(rgba[11], 100);

        f.base.flags = FONT_STRIKEOUT;
        let mut rgba2 = vec![0u8; 2 * 2 * 4];
        f.apply_strikeout(Size::new(2, 2), &mut rgba2);
        // y = 2*0.5 = 1
        assert_eq!(&rgba2[8..12], &[127, 127, 127, 255]);
        assert_eq!(&rgba2[0..4], &[0, 0, 0, 0]);
    }

    #[test]
    fn outline_effect_marks_neighbours() {
        let stb = FakeStb::new();
        let loc = FakeLocator::new();
        let mut f = created(&stb, &loc);
        f.base.outline_size = 1;
        let mut rgba = vec![0u8; 3 * 3 * 4];
        // центр: белый с альфой (r,g != 0 — условие теста в C)
        let c = (1 + 1 * 3) * 4;
        rgba[c] = 255;
        rgba[c + 1] = 255;
        rgba[c + 2] = 255;
        rgba[c + 3] = 200;
        f.apply_outline(Point::new(0, 0), Size::new(3, 3), &mut rgba);
        // сосед центра обведён: rgb=0, alpha=255
        assert_eq!(&rgba[0..4], &[0, 0, 0, 255]);
        // сам центр не тронут (alpha != 0 — continue)
        assert_eq!(rgba[c + 3], 200);
    }

    #[test]
    fn blur_stays_in_bounds_and_sets_rgb() {
        let stb = FakeStb::new();
        let loc = FakeLocator::new();
        let mut f = created(&stb, &loc);
        f.base.blur = 1;
        f.base.brighten = 1.0;
        let mut rgba = vec![0u8; 3 * 3 * 4];
        let c = (1 + 1 * 3) * 4;
        rgba[c + 3] = 255;
        f.apply_blur(Size::new(3, 3), &mut rgba);
        // dest всегда RGB=255 (C GetBlurValueForPixel), alpha — гаусс-свёртка > 0 в окрестности
        assert_eq!(&rgba[c..c + 3], &[255, 255, 255]);
        assert!(rgba[c + 3] > 0);
    }

    // --- REALIZATION: RealStbTrueType / RealFontLocator ---

    struct TempDir(std::path::PathBuf);
    impl TempDir {
        fn new(tag: &str) -> Self {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let p = std::env::temp_dir().join(format!(
                "w3b174-{}-{}-{}",
                tag,
                std::process::id(),
                nanos
            ));
            std::fs::create_dir_all(&p).unwrap();
            Self(p)
        }
        fn path(&self) -> &std::path::Path {
            &self.0
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Первый доступный системный шрифт; `None` → тест пропускается
    /// (как условные тесты W3-B173 на системных шрифтах).
    fn system_font_bytes() -> Option<Vec<u8>> {
        for p in [
            "/usr/share/fonts/liberation/LiberationSans-Regular.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ] {
            if let Ok(d) = std::fs::read(p) {
                return Some(d);
            }
        }
        None
    }

    #[test]
    fn real_stb_on_system_font() {
        let Some(data) = system_font_bytes() else {
            return;
        };
        let stb = RealStbTrueType;
        let info = stb.init_font(&data, 0).expect("init_font real font");
        assert!(info.num_glyphs > 0);
        assert_eq!(info.font_data.len(), data.len());
        assert_eq!(info.data_offset, 0);

        let (ascent, descent, _gap) = stb.get_font_v_metrics(&info);
        assert!(ascent > 0 && descent < 0, "vmetrics {ascent}/{descent}");
        let scale = stb.scale_for_pixel_height(&info, 20);
        let expected = 20.0f32 / (ascent - descent) as f32;
        assert!((scale - expected).abs() < 1e-6, "scale {scale} != {expected}");

        let (x0, y0, x1, y1) = stb.get_font_bounding_box(&info);
        assert!(x1 > x0 && y1 > y0, "bbox {x0},{y0},{x1},{y1}");

        let glyph = stb.find_glyph_index(&info, 'A' as i32);
        assert!(glyph > 0, "glyph A = {glyph}");
        let (gx0, _gy0, gx1, _gy1) = stb.get_glyph_box(&info, glyph);
        assert!(gx1 > gx0, "glyph box width");

        let (advance, _bearing) = stb.get_codepoint_h_metrics(&info, 'A' as i32);
        assert!(advance > 0, "advance = {advance}");

        let bm = stb
            .get_codepoint_bitmap(&info, scale, scale, 'A' as i32)
            .expect("bitmap A");
        assert!(bm.width > 0 && bm.rows > 0);
        assert_eq!(bm.data.len(), (bm.width * bm.rows) as usize);
        assert!(bm.data.iter().any(|&b| b > 0), "bitmap pixels nonzero");
    }

    #[test]
    fn real_stb_rejects_garbage_and_empty_info_is_safe() {
        let stb = RealStbTrueType;
        assert!(stb.init_font(b"definitely not a font........", 0).is_none());
        let empty = StbttFontInfo::default();
        assert_eq!(stb.get_font_v_metrics(&empty), (0, 0, 0));
        assert_eq!(stb.get_font_bounding_box(&empty), (0, 0, 0, 0));
        assert_eq!(stb.find_glyph_index(&empty, 'A' as i32), 0);
        assert_eq!(stb.get_glyph_box(&empty, 3), (0, 0, 0, 0));
        assert_eq!(stb.get_codepoint_h_metrics(&empty, 'A' as i32), (0, 0));
        assert_eq!(stb.scale_for_pixel_height(&empty, 20), 0.0);
        assert!(stb.get_codepoint_bitmap(&empty, 1.0, 1.0, 'A' as i32).is_none());
        // Кэшированные поля заглушки всё же отдаются для v-метрик.
        let cached = StbttFontInfo {
            ascent: 7,
            descent: -2,
            line_gap: 1,
            ..Default::default()
        };
        assert_eq!(stb.get_font_v_metrics(&cached), (7, -2, 1));
    }

    #[test]
    fn real_locator_readable_read_and_errors() {
        let tmp = TempDir::new("loc");
        let file = tmp.path().join("font.ttf");
        std::fs::write(&file, [0u8, 1, 2, 3]).unwrap();
        let empty = tmp.path().join("empty.ttf");
        std::fs::write(&empty, []).unwrap();
        let loc = RealFontLocator::new();
        let file_s = file.to_string_lossy().into_owned();
        assert!(loc.file_readable(&file_s));
        assert!(!loc.file_readable("/nonexistent/w3b174/font.ttf"));
        assert!(!loc.file_readable(tmp.path().to_str().unwrap())); // каталог — не файл
        assert_eq!(loc.read_font_file(&file_s), Ok(vec![0u8, 1, 2, 3]));
        assert_eq!(loc.read_font_file(empty.to_str().unwrap()), Ok(vec![]));
        assert_eq!(
            loc.read_font_file("/nonexistent/w3b174/font.ttf"),
            Err(FontReadError::Open)
        );
        #[cfg(unix)]
        assert_eq!(
            loc.read_font_file(tmp.path().to_str().unwrap()),
            Err(FontReadError::Short)
        );
    }

    #[cfg(unix)]
    #[test]
    fn real_locator_unreadable_file_is_not_readable() {
        use std::os::unix::fs::PermissionsExt as _;
        let tmp = TempDir::new("noperm");
        let file = tmp.path().join("font.ttf");
        std::fs::write(&file, [0u8, 1, 2]).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
        // Под root open проходит вопреки правам — access(R_OK) там тоже 0.
        if std::fs::File::open(&file).is_ok() {
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
            return;
        }
        let loc = RealFontLocator::new();
        assert!(!loc.file_readable(file.to_str().unwrap()));
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(loc.file_readable(file.to_str().unwrap()));
    }

    #[test]
    fn real_locator_windir_from_env() {
        let prev = std::env::var_os("WINDIR");
        let prev_s = prev
            .as_ref()
            .map(|v| v.to_string_lossy().into_owned())
            .unwrap_or_default();
        std::env::set_var("WINDIR", r"C:\Windows");
        assert_eq!(RealFontLocator::new().windir(), r"C:\Windows");
        match prev {
            Some(v) => std::env::set_var("WINDIR", v),
            None => std::env::remove_var("WINDIR"),
        }
        assert_eq!(RealFontLocator::new().windir(), prev_s);
    }

    #[test]
    fn real_locator_fallback_scan_matches_style_and_default() {
        let tmp = TempDir::new("scan");
        let fonts = tmp.path().join("fonts").join("liberation");
        std::fs::create_dir_all(&fonts).unwrap();
        for name in [
            "LiberationSans-Regular.ttf",
            "LiberationSans-Bold.ttf",
            "LiberationSans-Italic.ttf",
            "LiberationSans-BoldItalic.ttf",
        ] {
            std::fs::write(fonts.join(name), [0u8, 1, 2]).unwrap();
        }
        let mut loc = RealFontLocator::with_font_dirs(vec![fonts.clone()]);
        loc.use_fontconfig = false;
        let pick = |cmd: &str| loc.fontconfig_match(cmd).unwrap();
        assert!(pick("fc-match -f %{file} \"Liberation Sans\"")
            .ends_with("LiberationSans-Regular.ttf"));
        assert!(pick("fc-match -f %{file} \"Liberation Sans\":style=Italic:weight=600")
            .ends_with("LiberationSans-BoldItalic.ttf"));
        assert!(pick("fc-match -f %{file} \"Liberation Sans\":style=Italic")
            .ends_with("LiberationSans-Italic.ttf"));
        // Пустое имя → дефолт; неизвестное имя → тоже дефолт (как fc-match).
        assert!(pick("fc-match -f %{file} \"\"").ends_with("LiberationSans-Regular.ttf"));
        assert!(pick("fc-match -f %{file} \"NoSuchFontXYZ\"")
            .ends_with("LiberationSans-Regular.ttf"));

        // Через CStbFont Linux-поиск (без fc-match — только скан).
        let f = CStbFont::new();
        assert!(f.find_font_data_file(
            "Liberation Sans",
            FontPlatform::Linux,
            400,
            0,
            &loc,
            &NoopFontLog
        )
        .unwrap()
        .ends_with("LiberationSans-Regular.ttf"));

        // Нет шрифтовых файлов вовсе → None.
        let empty_dir = tmp.path().join("empty");
        std::fs::create_dir_all(&empty_dir).unwrap();
        let loc2 = RealFontLocator {
            font_dirs: vec![empty_dir],
            use_fontconfig: false,
        };
        assert!(loc2.fontconfig_match("fc-match -f %{file} \"Liberation Sans\"").is_none());
    }

    #[test]
    fn real_locator_fontconfig_command_returns_readable_file() {
        // fc-match может не существовать — тогда сработает скан общих
        // каталогов; в обоих случаях результат — читаемый .ttf/.otf,
        // если в системе есть хоть один шрифт (иначе Some не обещаем).
        let loc = RealFontLocator::new();
        if let Some(p) = loc.fontconfig_match("fc-match -f %{file} \"DejaVu Sans\"") {
            assert!(loc.file_readable(&p), "fc result readable: {p}");
            assert!(
                p.to_ascii_lowercase().ends_with(".ttf") || p.to_ascii_lowercase().ends_with(".otf"),
                "fc result is font file: {p}"
            );
        }
    }

    #[test]
    fn real_end_to_end_create_abc_and_rgba() {
        let Some(data) = system_font_bytes() else {
            return;
        };
        let tmp = TempDir::new("e2e");
        std::fs::write(tmp.path().join("LiberationSans-Regular.ttf"), &data).unwrap();
        let loc = RealFontLocator {
            font_dirs: vec![tmp.path().to_path_buf()],
            use_fontconfig: false,
        };
        let stb = RealStbTrueType;
        let mut f = CStbFont::new();
        let ok = f.create(
            &stb, &loc, &NoopFontLog, FontPlatform::Linux, "Liberation Sans", 16, 400, 0, 1.0, 0,
            0, 0.7, 0,
        );
        assert!(ok, "create via scan-fallback locator");
        assert!(f.get_real_font_file().ends_with("LiberationSans-Regular.ttf"));
        assert!(f.get_scale() > 0.0 && f.get_ascent() > 0 && f.get_height() > 0);
        let (_a, b, _c) = f.get_char_abc_widths(&stb, 'A' as i32);
        assert!(b > 0, "abc width b = {b}");
        let mut rgba = vec![0u8; 64 * 64 * 4];
        let ds = f.get_char_rgba(&stb, 'A' as i32, Point::default(), Size::new(64, 64), &mut rgba);
        assert!(ds.w > 0 && ds.h > 0, "drawSize {ds:?}");
        assert!(rgba.iter().any(|&v| v > 0), "rgba pixels written");
    }

    #[test]
    fn stubs_are_neutral() {
        let info = StbttFontInfo::default();
        assert!(StbTrueTypeStub.init_font(&[], 0).is_none());
        assert_eq!(StbTrueTypeStub.scale_for_pixel_height(&info, 16), 0.0);
        assert_eq!(StbTrueTypeStub.get_font_v_metrics(&info), (0, 0, 0));
        assert_eq!(StbTrueTypeStub.get_font_bounding_box(&info), (0, 0, 0, 0));
        assert_eq!(StbTrueTypeStub.find_glyph_index(&info, 'A' as i32), 0);
        assert_eq!(StbTrueTypeStub.get_glyph_box(&info, 1), (0, 0, 0, 0));
        assert_eq!(StbTrueTypeStub.get_codepoint_h_metrics(&info, 'A' as i32), (0, 0));
        assert!(StbTrueTypeStub
            .get_codepoint_bitmap(&info, 1.0, 1.0, 'A' as i32)
            .is_none());
        assert!(!FontLocatorStub.file_readable("/x"));
        assert!(FontLocatorStub.fontconfig_match("fc-match").is_none());
        assert_eq!(FontLocatorStub.windir(), "");
        assert_eq!(
            FontLocatorStub.read_font_file("/x"),
            Err(FontReadError::Open)
        );
    }
}
