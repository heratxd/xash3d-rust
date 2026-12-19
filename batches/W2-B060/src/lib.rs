//! Порт `xash3d/engine/common/titles.c` (372 строки) — парсер `titles.txt`.
//!
//! Это НЕ музыка и не треки: `titles.c` парсит HUD text-messages
//! (`client_textmessage_t`) из `titles.txt` — имя сообщения, блок текста
//! в `{ ... }` и директивы `$position/$effect/$fxtime/$color/$color2/
//! $fadein/$fadeout/$holdtime`, которые мутируют глобальные параметры
//! `gMessageParms` (кумулятивно: каждое следующее сообщение наследует
//! все ранее выставленные директивы).
//!
//! Перенесено точно (реальная логика):
//! - [`ClientTextMessage`] — `client_textmessage_t` из `cdll_int.h`
//!   (поля в C-порядке; `pName`/`pMessage` — владеющие `String` вместо
//!   указателей в heap'ы, см. отклонения);
//! - хелперы `IsComment`/`IsStartOfText`/`IsEndOfText`/`IsWhiteSpace`/
//!   `SkipSpace`/`SkipText`/`ParseFloats`/`TrimSpace`/`IsToken`/
//!   `ParseDirective` — с сохранением C-причуд (см. ниже);
//! - [`cl_text_message_parse`] — тело `CL_TextMessageParse`
//!   (`#ifndef XASH_DEDICATED` в C; здесь гейт на стороне интегратора):
//!   построчный разбор через `COM_MemFgets`-чанки по 512 байт, режимы
//!   NAME/TEXT, лимит [`MAX_MESSAGES`] = 2048, проверка name-heap
//!   `> 16384`, дословные строки диагностик `MsgDev`;
//! - локально портированы зависимости `Q_atof` (из `crtlib.c`) и
//!   `COM_MemFgets` (из `common.c`) — fake-заглушек нет, обе функции
//!   работают по-настоящему; при интеграции дедуплицируются с
//!   соответствующими батчами.
//!
//! C-причуды, сохранённые намеренно:
//! - пустая строка и `NULL` — комментарий ([`is_comment`]);
//! - `ParseFloats` сначала пропускает текущий токен, потом парсит;
//!   на пустом остатке заполняет нулями и возвращает успех ([`parse_floats`]);
//! - `IsToken` — префиксное сравнение после первого символа, поэтому
//!   `$positionXYZ` матчит `position`, а `$color2` матчит и `color`
//!   (порядок проверок `color2` раньше `color` в [`parse_directive`] важен);
//! - `$fadeout`/`$holdtime` в C зовут `ParseFloats(..., 3)`, но
//!   используется только `[0]`;
//! - текст сообщения не копируется при закрытии `}`: в C это указатель
//!   в мемфайл, терминируемый заменой `pMemFile[lastLinePos-1] = 0`.
//!   Здесь — отложенный C-string-extract из мутабельной копии данных
//!   после разбора, что повторяет и баг пустого сообщения:
//!   `"{\n}\n"` даёт текст, начинающийся с `}` и тянущийся до
//!   следующего вставленного NUL (тест `empty_message_text_quirk`);
//! - CRLF: заменяется только `\n`, поэтому текст сохраняет `\r`;
//! - строки длиннее 511 байт режутся на чанки `COM_MemFgets` — второе
//!   имя/директива в длинной строке перезаписывает первое;
//! - ранний `return` при ошибках (`}` в NAME, `{` в TEXT, переполнение
//!   name-heap) оставляет прежние `titles` нетронутыми, а нормальное
//!   завершение (включая 0 сообщений и break по MAX_MESSAGES)
//!   заменяет `titles` целиком;
//! - `gMessageParms` не сбрасывается между сообщениями ([`TitlesParser`]).
//!
//! Отклонения (безопасный Rust):
//! - `clgame.titles`/`Mem_Alloc`-heap → out-параметр `&mut Vec<...>`
//!   (free fn [`cl_text_message_parse`]) / поле `titles` ([`TitlesParser`]);
//!   финальная проверка переполнения буфера в C не нужна;
//! - `pName`/`pMessage` — owned `String` (`from_utf8_lossy` над байтами
//!   мемфайла; невалидный UTF-8 в C был сырыми байтами, здесь lossy);
//! - `MsgDev(D_*)` → трейт [`TitlesLogger`] (`VecTitlesLogger` собирает
//!   [`LogEntry`], `NullTitlesLogger` — no-op); интегратор вяжет трейт
//!   к настоящему `MsgDev`;
//! - `TrimSpace` в C пишет в `dest[512]` без проверки длины — здесь
//!   [`trim_space`] возвращает `String`, а [`trim_space_into`] молча
//!   обрезает под dest (в реальном вызове чанк ≤ 511 байт, обрезка не
//!   срабатывает);
//! - каст `float -> int` в C при переполнении UB, в Rust насыщается;
//!   каст в `byte` (`as u8`) для цветов повторяет C-модуль-256;
//! - загрузка файла (`FS_LoadFile`/`CL_InitTitles` в `cl_game.c`, не в
//!   этом файле) → трейт [`TitlesFileSystem`] с адаптерами
//!   [`StdFileSystem`] (`std::fs`) и [`MemoryFileSystem`] (тесты) и
//!   [`load_titles`] с C-семантикой «сначала очистить старые titles».
//!
//! Минимальные типы, помеченные `dedup` (интегратору смержить с главными):
//! `byte`, [`client_textmessage_t`], [`MsgLevel`] (D_ERROR/D_WARN/D_NOTE
//! из `common.h`), трейты [`TitlesLogger`]/[`TitlesFileSystem`].

#![allow(non_camel_case_types, non_snake_case)]

use std::collections::HashMap;

// ---- константы оригинала (integrator: dedup — минимальные, локальные) ----

/// C: `#define MAX_MESSAGES 2048`.
pub const MAX_MESSAGES: usize = 2048;
/// C: `#define MSGFILE_NAME 0` // searching for a message name.
pub const MSGFILE_NAME: i32 = 0;
/// C: `#define MSGFILE_TEXT 1`.
pub const MSGFILE_TEXT: i32 = 1;
/// C: `char nameHeap[32768];` — размер буфера в стеке (проверка ниже уже).
pub const NAME_HEAP_SIZE: usize = 32768;
/// C: проверка `lastNamePos + length > 16384` (не 32768!).
pub const NAME_HEAP_LIMIT: usize = 16384;
/// C: `char buf[512], trim[512], currentName[512];` + `COM_MemFgets(..., 512)`.
pub const LINE_BUF_SIZE: usize = 512;
/// C: `float tempFloat[8];` в `ParseDirective`.
pub const TEMP_FLOATS_LEN: usize = 8;

/// integrator: dedup with types.rs — C: `typedef unsigned char byte;`
pub type byte = u8;

// ---- минимальные типы (integrator: dedup) ----

/// integrator: dedup — уровни `MsgDev` (`common.h`, enum D_*).
/// Значения как в C: D_WARN=2, D_ERROR=3, D_NOTE=5.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MsgLevel {
    /// C: `D_WARN` (2).
    Warn = 2,
    /// C: `D_ERROR` (3).
    Error = 3,
    /// C: `D_NOTE` (5).
    Note = 5,
}

impl MsgLevel {
    /// Числовое значение C-enum (`D_WARN`=2, `D_ERROR`=3, `D_NOTE`=5).
    pub fn code(self) -> i32 {
        self as i32
    }
}

/// C: `client_textmessage_t` (`cdll_int.h`) — поля в C-порядке.
/// `p_name`/`p_message` — owned `String` (в C — `const char*` в heap'ах);
/// пустая строка соответствует занулённому глобалу `gMessageParms`.
/// `a1`/`a2` директивами `titles.txt` никогда не выставляются.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ClientTextMessage {
    /// C: `int effect;`
    pub effect: i32,
    /// C: `byte r1, g1, b1, a1;` (2 colors for effects).
    pub r1: byte,
    /// C: см. `r1`.
    pub g1: byte,
    /// C: см. `r1`.
    pub b1: byte,
    /// C: см. `r1` (директивами не задаётся).
    pub a1: byte,
    /// C: `byte r2, g2, b2, a2;`
    pub r2: byte,
    /// C: см. `r2`.
    pub g2: byte,
    /// C: см. `r2`.
    pub b2: byte,
    /// C: см. `r2` (директивами не задаётся).
    pub a2: byte,
    /// C: `float x;` (`$position`).
    pub x: f32,
    /// C: `float y;` (`$position`).
    pub y: f32,
    /// C: `float fadein;` (`$fadein`).
    pub fadein: f32,
    /// C: `float fadeout;` (`$fadeout`).
    pub fadeout: f32,
    /// C: `float holdtime;` (`$holdtime`).
    pub holdtime: f32,
    /// C: `float fxtime;` (`$fxtime`).
    pub fxtime: f32,
    /// C: `const char *pName;`
    pub p_name: String,
    /// C: `const char *pMessage;`
    pub p_message: String,
}

/// integrator: dedup — C-имя типа `client_textmessage_t` (`cdll_int.h`).
pub type client_textmessage_t = ClientTextMessage;

// ---- логгер: замена MsgDev(D_*) ----

/// Запись лога — замена вызова `MsgDev(D_ERROR|D_WARN|D_NOTE, ...)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    /// Уровень (`D_*`).
    pub level: MsgLevel,
    /// Текст сообщения (включая завершающий `\n`, как в C-форматах).
    pub message: String,
}

/// Логгер движка для парсера (C: `MsgDev`).
/// Интегратор реализует поверх настоящего `MsgDev`; в крейте есть
/// собирающий ([`VecTitlesLogger`]) и no-op ([`NullTitlesLogger`]).
pub trait TitlesLogger {
    /// C: `MsgDev(level, fmt, ...)`.
    fn log(&mut self, level: MsgLevel, message: &str);
    /// C: `MsgDev(D_ERROR, ...)`.
    fn error(&mut self, message: &str) {
        self.log(MsgLevel::Error, message);
    }
    /// C: `MsgDev(D_WARN, ...)`.
    fn warn(&mut self, message: &str) {
        self.log(MsgLevel::Warn, message);
    }
    /// C: `MsgDev(D_NOTE, ...)`.
    fn note(&mut self, message: &str) {
        self.log(MsgLevel::Note, message);
    }
}

/// Логгер, собирающий записи в Vec (для тестов и интегратора).
#[derive(Debug, Clone, Default)]
pub struct VecTitlesLogger {
    /// Собранные записи `MsgDev` в порядке вызовов.
    pub entries: Vec<LogEntry>,
}

impl TitlesLogger for VecTitlesLogger {
    fn log(&mut self, level: MsgLevel, message: &str) {
        self.entries.push(LogEntry {
            level,
            message: message.to_owned(),
        });
    }
}

/// No-op логгер (C-парсеру лог не нужен — только диагностика).
#[derive(Debug, Clone, Copy, Default)]
pub struct NullTitlesLogger;

impl TitlesLogger for NullTitlesLogger {
    fn log(&mut self, _level: MsgLevel, _message: &str) {}
}

// ---- строковые хелперы оригинала ----

/// C: `IsWhiteSpace` — только `' '`, `'\t'`, `'\r'`, `'\n'`.
pub fn is_white_space(space: u8) -> bool {
    matches!(space, b' ' | b'\t' | b'\r' | b'\n')
}

/// C: `IsComment` — вход обязан быть уже обрезан с обоих концов.
/// `None`/пустая строка/`//...` — комментарий; любая иная строка — нет.
pub fn is_comment(p_text: Option<&str>) -> bool {
    if let Some(p_text) = p_text {
        if p_text.len() >= 2 && p_text.starts_with("//") {
            return true;
        }
        if !p_text.is_empty() {
            return false;
        }
    }
    true
}

/// C: `IsStartOfText` — `pText[0] == '{'`.
pub fn is_start_of_text(p_text: Option<&str>) -> bool {
    matches!(p_text, Some(t) if t.as_bytes().first() == Some(&b'{'))
}

/// C: `IsEndOfText` — `pText[0] == '}'`.
pub fn is_end_of_text(p_text: Option<&str>) -> bool {
    matches!(p_text, Some(t) if t.as_bytes().first() == Some(&b'}'))
}

/// C: `SkipSpace` — указатель после пробельных символов (`None` → `None`).
pub fn skip_space(p_text: Option<&str>) -> Option<&str> {
    p_text.map(|t| {
        let bytes = t.as_bytes();
        let mut pos = 0;
        while pos < bytes.len() && is_white_space(bytes[pos]) {
            pos += 1;
        }
        &t[pos..]
    })
}

/// C: `SkipText` — указатель после непробельного токена (`None` → `None`).
pub fn skip_text(p_text: Option<&str>) -> Option<&str> {
    p_text.map(|t| {
        let bytes = t.as_bytes();
        let mut pos = 0;
        while pos < bytes.len() && !is_white_space(bytes[pos]) {
            pos += 1;
        }
        &t[pos..]
    })
}

/// C: `Q_atof` (`crtlib.c`) — локальный порт зависимости (dedup при
/// интеграции с батчем crtlib). Поддерживает hex `0x..`, символьный
/// литерал `'A'`, знак `-`, десятичные с точкой; пробелы пропускает
/// только `' '` (как в C). `None`/пустая строка → 0.0.
pub fn q_atof(s: Option<&str>) -> f32 {
    let Some(s) = s else { return 0.0 };
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && bytes[i] == b' ' {
        i += 1;
    }
    let mut sign = 1.0f64;
    if bytes.get(i) == Some(&b'-') {
        sign = -1.0;
        i += 1;
    }
    // check for hex
    if bytes.get(i) == Some(&b'0') && matches!(bytes.get(i + 1), Some(b'x') | Some(b'X')) {
        i += 2;
        let mut val = 0.0f64;
        loop {
            let c = bytes.get(i).copied().unwrap_or(0);
            i += 1;
            match c {
                b'0'..=b'9' => val = val * 16.0 + f64::from(c - b'0'),
                b'a'..=b'f' => val = val * 16.0 + f64::from(c - b'a' + 10),
                b'A'..=b'F' => val = val * 16.0 + f64::from(c - b'A' + 10),
                _ => return (val * sign) as f32,
            }
        }
    }
    // check for character
    if bytes.get(i) == Some(&b'\'') {
        return (sign * f64::from(bytes.get(i + 1).copied().unwrap_or(0))) as f32;
    }
    // assume decimal (C-алгоритм: последняя точка задаёт позицию)
    let mut val = 0.0f64;
    let mut decimal: i64 = -1;
    let mut total: i64 = 0;
    loop {
        let c = bytes.get(i).copied().unwrap_or(0);
        i += 1;
        if c == b'.' {
            decimal = total;
            continue;
        }
        if !(b'0'..=b'9').contains(&c) {
            break;
        }
        val = val * 10.0 + f64::from(c - b'0');
        total += 1;
    }
    if decimal == -1 {
        return (val * sign) as f32;
    }
    while total > decimal {
        val /= 10.0;
        total -= 1;
    }
    (val * sign) as f32
}

/// C: `ParseFloats` — сначала пропускает текущий токен
/// (`SkipText` + `SkipSpace`), затем парсит `Q_atof` очередных `count`
/// чисел. На пустом остатке C-строка `""` не-`NULL`, поэтому недостающие
/// значения заполняются нулями и функция возвращает успех; провал —
/// только при `p_text == None` и `count > 0`. `count` в C не должен
/// превышать длину массива (у вызывающих ≤ 3 из `tempFloat[8]`); здесь
/// молча клампится под `p_float.len()`.
pub fn parse_floats(p_text: Option<&str>, p_float: &mut [f32], count: usize) -> bool {
    let mut p_temp = p_text;
    let mut index = 0usize;
    let mut remaining = count.min(p_float.len());
    while p_temp.is_some() && remaining > 0 {
        p_temp = skip_text(p_temp);
        p_temp = skip_space(p_temp);
        if let Some(t) = p_temp {
            p_float[index] = q_atof(Some(t));
            remaining -= 1;
            index += 1;
        }
    }
    remaining == 0
}

/// C: `TrimSpace` — срезать все пробельные (`' '\t'\r'\n'`) с обоих концов.
/// Результат для чисто-пробельной строки в C — пустая (length ≤ 0 → 0).
pub fn trim_space(source: &str) -> String {
    let bytes = source.as_bytes();
    let mut start = 0usize;
    while start < bytes.len() && is_white_space(bytes[start]) {
        start += 1;
    }
    let mut end = bytes.len();
    while end > start && is_white_space(bytes[end - 1]) {
        end -= 1;
    }
    String::from_utf8_lossy(&bytes[start..end]).into_owned()
}

/// C: `TrimSpace(source, dest)` с явным буфером: пишет обрезанное +
/// завершающий NUL, возвращает записанную длину. В C переполнение dest
/// — UB; здесь обрезка под `dest.len() - 1` (реальный чанк ≤ 511 байт).
pub fn trim_space_into(source: &str, dest: &mut [u8]) -> usize {
    if dest.is_empty() {
        return 0;
    }
    let trimmed = trim_space(source);
    let bytes = trimmed.as_bytes();
    let n = bytes.len().min(dest.len() - 1);
    dest[..n].copy_from_slice(&bytes[..n]);
    dest[n] = 0;
    n
}

/// C: `IsToken` — `Q_strnicmp(pText+1, pTokenName, strlen(pTokenName))`
/// (регистронезависимый префиксный матч после первого символа строки;
/// пустой токен матчится всегда). ASCII-only folding (в C — локаль).
pub fn is_token(p_text: Option<&str>, p_token_name: Option<&str>) -> bool {
    let (Some(p_text), Some(p_token_name)) = (p_text, p_token_name) else {
        return false;
    };
    let rest = p_text.as_bytes().get(1..).unwrap_or(&[]);
    let tok = p_token_name.as_bytes();
    rest.len() >= tok.len() && rest[..tok.len()].eq_ignore_ascii_case(tok)
}

/// C: `ParseDirective` — строка, начинающаяся с `$`, разбирается в
/// `message_parms` (C-глобал `gMessageParms`); возвращает `true`,
/// если строка была директивой (включая неизвестную — та логируется
/// `D_ERROR "unknown token: %s\n"` и тоже поглощается).
pub fn parse_directive(
    message_parms: &mut ClientTextMessage,
    p_text: &str,
    logger: &mut dyn TitlesLogger,
) -> bool {
    if !p_text.starts_with('$') {
        return false;
    }
    let mut temp_float = [0.0f32; TEMP_FLOATS_LEN];
    let some_text = Some(p_text);
    if is_token(some_text, Some("position")) {
        if parse_floats(some_text, &mut temp_float, 2) {
            message_parms.x = temp_float[0];
            message_parms.y = temp_float[1];
        }
    } else if is_token(some_text, Some("effect")) {
        if parse_floats(some_text, &mut temp_float, 1) {
            message_parms.effect = temp_float[0] as i32;
        }
    } else if is_token(some_text, Some("fxtime")) {
        if parse_floats(some_text, &mut temp_float, 1) {
            message_parms.fxtime = temp_float[0];
        }
    } else if is_token(some_text, Some("color2")) {
        if parse_floats(some_text, &mut temp_float, 3) {
            message_parms.r2 = temp_float[0] as i32 as u8;
            message_parms.g2 = temp_float[1] as i32 as u8;
            message_parms.b2 = temp_float[2] as i32 as u8;
        }
    } else if is_token(some_text, Some("color")) {
        if parse_floats(some_text, &mut temp_float, 3) {
            message_parms.r1 = temp_float[0] as i32 as u8;
            message_parms.g1 = temp_float[1] as i32 as u8;
            message_parms.b1 = temp_float[2] as i32 as u8;
        }
    } else if is_token(some_text, Some("fadein")) {
        if parse_floats(some_text, &mut temp_float, 1) {
            message_parms.fadein = temp_float[0];
        }
    } else if is_token(some_text, Some("fadeout")) {
        // C: ParseFloats(pText, tempFloat, 3) — использует только [0].
        if parse_floats(some_text, &mut temp_float, 3) {
            message_parms.fadeout = temp_float[0];
        }
    } else if is_token(some_text, Some("holdtime")) {
        // C: ParseFloats(pText, tempFloat, 3) — использует только [0].
        if parse_floats(some_text, &mut temp_float, 3) {
            message_parms.holdtime = temp_float[0];
        }
    } else {
        logger.error(&format!("unknown token: {}\n", p_text));
    }
    true
}

// ---- COM_MemFgets (common.c) — локальный порт зависимости (dedup) ----

fn mem_fgets_range(p_mem_file: &[u8], file_pos: &mut usize, buffer_size: usize) -> Option<(usize, usize)> {
    if *file_pos >= p_mem_file.len() || buffer_size <= 1 {
        return None;
    }
    let start = *file_pos;
    // fgets always NULL terminates, so only read bufferSize-1 characters
    let last = start.saturating_add(buffer_size - 1).min(p_mem_file.len());
    let mut i = start;
    while i < last {
        let c = p_mem_file[i];
        i += 1;
        if c == b'\n' {
            break;
        }
    }
    if i != start {
        *file_pos = i;
        Some((start, i))
    } else {
        None
    }
}

/// C: `COM_MemFgets` (`common.c`) — локальный порт зависимости (dedup):
/// читает до `buffer_size - 1` байт или до следующего `\n` включительно.
pub fn com_mem_fgets<'a>(
    p_mem_file: &'a [u8],
    file_pos: &mut usize,
    buffer_size: usize,
) -> Option<&'a [u8]> {
    mem_fgets_range(p_mem_file, file_pos, buffer_size).map(|(s, e)| &p_mem_file[s..e])
}

// ---- главный парсер ----

/// Результат [`cl_text_message_parse`]: в C — `void` с ранними return'ами.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextMessageParseStatus {
    /// Цикл завершён (включая break по MAX_MESSAGES и 0 сообщений):
    /// `titles` заменены распаршенными.
    Completed,
    /// Ранний выход по ошибке (`}`/`{` не на месте, переполнение
    /// name-heap): `titles` не тронуты, как в C.
    Aborted,
}

/// Незавершённая запись стекового массива C-оригинала: копия
/// `gMessageParms` + имя + смещение текста в мемфайле (текст в C —
/// указатель, резолвится только при финальном копировании).
struct PendingMessage {
    parms: ClientTextMessage,
    text_offset: usize,
}

/// C: `CL_TextMessageParse(byte *pMemFile, int fileSize)`
/// (`#ifndef XASH_DEDICATED`). `p_mem_file` — содержимое `titles.txt`
/// (размер — `p_mem_file.len()`, аналог параметра `fileSize`).
/// Успех заменяет `*titles` (0 сообщений → пустой Vec, как
/// `clgame.titles = NULL`); ошибка оставляет `*titles` нетронутым.
pub fn cl_text_message_parse(
    p_mem_file: &[u8],
    message_parms: &mut ClientTextMessage,
    titles: &mut Vec<ClientTextMessage>,
    logger: &mut dyn TitlesLogger,
) -> TextMessageParseStatus {
    // Мутабельная копия: C пишет NUL прямо в pMemFile при закрытии блока.
    let mut mem: Vec<u8> = p_mem_file.to_vec();
    let mut mode = MSGFILE_NAME;
    let mut current_name = String::new();
    let mut p_current_text: Option<usize> = None;
    let mut pending: Vec<PendingMessage> = Vec::new();
    let mut name_heap_size: usize = 0; // lastNamePos
    let mut line_number: i32 = 0;
    let mut file_pos: usize = 0;
    let mut last_line_pos: usize = 0;

    while let Some((start, end)) = mem_fgets_range(&mem, &mut file_pos, LINE_BUF_SIZE) {
        // C: strlen(buf) останавливается на встроенном NUL.
        let chunk = &mem[start..end];
        let nul = chunk.iter().position(|&b| b == 0).unwrap_or(chunk.len());
        let buf = String::from_utf8_lossy(&chunk[..nul]).into_owned();
        let trim = trim_space(&buf);
        let mut aborted = false;

        match mode {
            MSGFILE_NAME => {
                // skip comment lines
                if is_comment(Some(&trim)) {
                    // break в C
                } else if parse_directive(message_parms, &trim, logger) {
                    // break в C
                } else if is_start_of_text(Some(&trim)) {
                    mode = MSGFILE_TEXT;
                    p_current_text = Some(file_pos);
                } else if is_end_of_text(Some(&trim)) {
                    logger.error(&format!(
                        "TextMessage: unexpected '}}' found, line {}\n",
                        line_number
                    ));
                    aborted = true;
                } else {
                    current_name = trim.clone();
                }
            }
            _ => {
                // MSGFILE_TEXT
                if is_end_of_text(Some(&trim)) {
                    let length = current_name.len();
                    // save name on name heap (check как в C: > 16384)
                    if name_heap_size + length > NAME_HEAP_LIMIT {
                        logger.error("TextMessage: error while parsing!\n");
                        aborted = true;
                    } else {
                        name_heap_size += length + 1;
                        // terminate text in-place in the memory file
                        if last_line_pos > 0 {
                            mem[last_line_pos - 1] = 0;
                        }
                        let mut entry = message_parms.clone();
                        entry.p_name = current_name.clone();
                        // pMessage пока не резолвится — как в C, при финале.
                        pending.push(PendingMessage {
                            parms: entry,
                            text_offset: p_current_text.unwrap_or(file_pos),
                        });
                        mode = MSGFILE_NAME;
                    }
                } else if is_start_of_text(Some(&trim)) {
                    logger.error(&format!(
                        "TextMessage: unexpected '{{' found, line {}\n",
                        line_number
                    ));
                    aborted = true;
                }
            }
        }

        if aborted {
            return TextMessageParseStatus::Aborted;
        }
        line_number += 1;
        last_line_pos = file_pos;

        if pending.len() >= MAX_MESSAGES {
            logger.warn(&format!(
                "Too many messages in titles.txt, max is {}\n",
                MAX_MESSAGES
            ));
            break;
        }
    }

    let message_count = pending.len();
    logger.note(&format!("TextMessage: parsed {} text messages\n", message_count));

    // (textHeapSize + nameHeapSize + messageSize) <= 0 бывает только при 0.
    if pending.is_empty() {
        titles.clear();
        return TextMessageParseStatus::Completed;
    }

    // Copy text & fixup pointers — отложенный C-string extract из mem
    // в финальном состоянии (повторяет и баг пустого сообщения).
    let mut out: Vec<ClientTextMessage> = Vec::with_capacity(pending.len());
    for p in pending {
        let mut msg = p.parms;
        let off = p.text_offset.min(mem.len());
        let slice = &mem[off..];
        let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
        msg.p_message = String::from_utf8_lossy(&slice[..end]).into_owned();
        out.push(msg);
    }
    *titles = out;
    TextMessageParseStatus::Completed
}

/// Парсер с состоянием `gMessageParms` + `clgame.titles` (как поле).
/// `logger` по умолчанию — [`VecTitlesLogger`]; интегратор может
/// подставить свой `TitlesLogger` (напр. мост к `MsgDev`).
#[derive(Debug, Clone, Default)]
pub struct TitlesParser<L: TitlesLogger = VecTitlesLogger> {
    /// C-глобал `gMessageParms` — кумулятивные параметры сообщений.
    pub message_parms: ClientTextMessage,
    /// C: `clgame.titles` (+ `numTitles = titles.len()`).
    pub titles: Vec<ClientTextMessage>,
    /// Логгер диагностик (`MsgDev`).
    pub logger: L,
}

impl<L: TitlesLogger> TitlesParser<L> {
    /// Парсер с заданным логгером; `message_parms` занулён, как C-глобал.
    pub fn with_logger(logger: L) -> Self {
        Self {
            message_parms: ClientTextMessage::default(),
            titles: Vec::new(),
            logger,
        }
    }

    /// C: `ParseDirective` поверх `gMessageParms`.
    pub fn parse_directive(&mut self, p_text: &str) -> bool {
        parse_directive(&mut self.message_parms, p_text, &mut self.logger)
    }

    /// C: `CL_TextMessageParse` поверх полей парсера.
    pub fn cl_text_message_parse(&mut self, p_mem_file: &[u8]) -> TextMessageParseStatus {
        cl_text_message_parse(
            p_mem_file,
            &mut self.message_parms,
            &mut self.titles,
            &mut self.logger,
        )
    }

    /// C: `CL_InitTitles` (в `cl_game.c`) — очистить старые titles,
    /// загрузить файл через ФС-адаптер и распарсить.
    /// Возвращает `true`, если файл загружен и парсинг завершён.
    pub fn init_titles<F: TitlesFileSystem + ?Sized>(&mut self, fs: &F, filename: &str) -> bool {
        load_titles(
            fs,
            filename,
            &mut self.message_parms,
            &mut self.titles,
            &mut self.logger,
        )
    }
}

impl TitlesParser<VecTitlesLogger> {
    /// Парсер с собирающим логгером (диагностика — в поле `logger.entries`).
    pub fn new() -> Self {
        Self::with_logger(VecTitlesLogger::default())
    }
}

/// Удобство: распарсить `titles.txt` из памяти свежим парсером
/// (параметры `gMessageParms` занулены). Возвращает парсер целиком —
/// у него поля `titles` и `logger.entries`.
pub fn parse_titles(p_mem_file: &[u8]) -> TitlesParser<VecTitlesLogger> {
    let mut parser = TitlesParser::new();
    parser.cl_text_message_parse(p_mem_file);
    parser
}

/// Компаньон из `cl_game.c` (`CL_TextMessageGet`, только поиск по titles
/// без внутренних каналов): первое сообщение с именем `p_name`
/// (регистронезависимое сравнение). В самом `titles.c` этой функции нет.
pub fn find_title<'a>(
    titles: &'a [ClientTextMessage],
    p_name: &str,
) -> Option<&'a ClientTextMessage> {
    titles.iter().find(|t| t.p_name.eq_ignore_ascii_case(p_name))
}

// ---- ФС: загрузка titles.txt (вызывающий код C жил в cl_game.c) ----

/// Локальный ФС-источник для загрузки `titles.txt` (C: `FS_LoadFile`
/// в `CL_InitTitles`). Интегратор подставляет адаптер к движковой ФС;
/// в крейте есть [`StdFileSystem`] (настоящий `std::fs`) и
/// [`MemoryFileSystem`] (in-memory, для тестов).
pub trait TitlesFileSystem {
    /// C: файл существует в VFS/на диске.
    fn exists(&self, path: &str) -> bool;
    /// C: `FS_LoadFile` — содержимое файла или `None` (NULL).
    fn read(&self, path: &str) -> Option<Vec<u8>>;
}

/// Адаптер поверх настоящего `std::fs`.
#[derive(Debug, Clone, Copy, Default)]
pub struct StdFileSystem;

impl TitlesFileSystem for StdFileSystem {
    fn exists(&self, path: &str) -> bool {
        std::path::Path::new(path).exists()
    }
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        std::fs::read(path).ok()
    }
}

/// In-memory ФС для тестов и интеграционных заглушек.
#[derive(Debug, Clone, Default)]
pub struct MemoryFileSystem {
    files: HashMap<String, Vec<u8>>,
}

impl MemoryFileSystem {
    /// Пустая in-memory ФС.
    pub fn new() -> Self {
        Self {
            files: HashMap::new(),
        }
    }
    /// Положить файл в память.
    pub fn add_file(&mut self, path: &str, data: impl Into<Vec<u8>>) {
        self.files.insert(path.to_owned(), data.into());
    }
}

impl TitlesFileSystem for MemoryFileSystem {
    fn exists(&self, path: &str) -> bool {
        self.files.contains_key(path)
    }
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.files.get(path).cloned()
    }
}

/// C: `CL_InitTitles` (`cl_game.c`, вызывающий код для этого файла):
/// сначала очистить старые titles (`Mem_Free` + NULL/0), затем
/// `FS_LoadFile` + `CL_TextMessageParse`. Нет файла — titles остаются
/// очищенными, возврат `false`.
pub fn load_titles<F: TitlesFileSystem + ?Sized>(
    fs: &F,
    filename: &str,
    message_parms: &mut ClientTextMessage,
    titles: &mut Vec<ClientTextMessage>,
    logger: &mut dyn TitlesLogger,
) -> bool {
    titles.clear();
    if !fs.exists(filename) {
        return false;
    }
    let Some(data) = fs.read(filename) else {
        return false;
    };
    matches!(
        cl_text_message_parse(&data, message_parms, titles, logger),
        TextMessageParseStatus::Completed
    )
}

// ---- тесты ----

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(data: &str) -> TitlesParser<VecTitlesLogger> {
        parse_titles(data.as_bytes())
    }

    #[test]
    fn comment_rules() {
        assert!(is_comment(None));
        assert!(is_comment(Some("")));
        assert!(is_comment(Some("// comment")));
        assert!(is_comment(Some("//")));
        assert!(!is_comment(Some("/")));
        assert!(!is_comment(Some("/x")));
        assert!(!is_comment(Some("NAME")));
        // вход предполагается обрезанным: ведущий пробел — уже не комментарий
        assert!(!is_comment(Some(" //")));
    }

    #[test]
    fn brace_detection() {
        assert!(is_start_of_text(Some("{")));
        assert!(is_start_of_text(Some("{abc")));
        assert!(!is_start_of_text(Some("")));
        assert!(!is_start_of_text(None));
        assert!(!is_start_of_text(Some("x{")));
        assert!(is_end_of_text(Some("}")));
        assert!(is_end_of_text(Some("} trailing")));
        assert!(!is_end_of_text(Some("")));
        assert!(!is_end_of_text(None));
    }

    #[test]
    fn skip_helpers() {
        assert_eq!(skip_space(Some("  ab")), Some("ab"));
        assert_eq!(skip_space(Some("\t\r\nab")), Some("ab"));
        assert_eq!(skip_space(Some("")), Some(""));
        assert_eq!(skip_space(None), None);
        assert_eq!(skip_text(Some("ab cd")), Some(" cd"));
        assert_eq!(skip_text(Some("")), Some(""));
        assert_eq!(skip_text(None), None);
        assert!(is_white_space(b' ') && is_white_space(b'\t'));
        assert!(is_white_space(b'\r') && is_white_space(b'\n'));
        assert!(!is_white_space(b'a'));
        assert!(!is_white_space(0x0b)); // \v в C не пробельный
    }

    #[test]
    fn trim_space_rules() {
        assert_eq!(trim_space("  hello world \t\r\n"), "hello world");
        assert_eq!(trim_space("   "), "");
        assert_eq!(trim_space(""), "");
        assert_eq!(trim_space("a"), "a");
        assert_eq!(trim_space(" a b "), "a b");
        let mut dest = [0u8; 8];
        assert_eq!(trim_space_into("  hi  ", &mut dest), 2);
        assert_eq!(&dest[..3], b"hi\0");
        // обрезка под маленький dest (в C — UB, здесь безопасная)
        let mut small = [0u8; 3];
        assert_eq!(trim_space_into("hello", &mut small), 2);
        assert_eq!(&small, b"he\0");
    }

    #[test]
    fn q_atof_rules() {
        assert_eq!(q_atof(None), 0.0);
        assert_eq!(q_atof(Some("")), 0.0);
        assert_eq!(q_atof(Some("abc")), 0.0);
        assert_eq!(q_atof(Some("2.5")), 2.5);
        assert_eq!(q_atof(Some("-3")), -3.0);
        assert_eq!(q_atof(Some("  4.25")), 4.25); // пропускает только ' '
        assert_eq!(q_atof(Some("0x10")), 16.0);
        assert_eq!(q_atof(Some("-0Xff")), -255.0);
        assert_eq!(q_atof(Some("'A'")), 65.0);
        assert_eq!(q_atof(Some("12a")), 12.0);
        assert_eq!(q_atof(Some("1.2.3")), 12.3); // C: последняя точка выигрывает
        assert_eq!(q_atof(Some(".5")), 0.5);
    }

    #[test]
    fn parse_floats_skips_first_token_and_zero_fills() {
        let mut out = [9.0f32; 8];
        assert!(parse_floats(Some("$position 0.25 0.75"), &mut out, 2));
        assert_eq!(&out[..2], &[0.25, 0.75]);
        // недостающие значения — нули, успех (причуда пустой C-строки)
        let mut out = [9.0f32; 8];
        assert!(parse_floats(Some("$effect"), &mut out, 1));
        assert_eq!(out[0], 0.0);
        assert!(!parse_floats(None, &mut out, 1));
        assert!(parse_floats(None, &mut out, 0));
    }

    #[test]
    fn token_prefix_matching() {
        assert!(is_token(Some("$position"), Some("position")));
        assert!(is_token(Some("$POSITIONXYZ"), Some("position"))); // префикс!
        assert!(is_token(Some("$color2"), Some("color"))); // префикс!
        assert!(!is_token(Some("$pos"), Some("position")));
        assert!(!is_token(None, Some("position")));
        assert!(!is_token(Some("$position"), None));
        assert!(is_token(Some("$x"), Some(""))); // n=0 в C — совпадение
    }

    #[test]
    fn directives_apply_and_persist() {
        let mut log = VecTitlesLogger::default();
        let mut parms = ClientTextMessage::default();
        assert!(!parse_directive(&mut parms, "position 1 2", &mut log));
        assert!(parse_directive(&mut parms, "$position 0.5 0.25", &mut log));
        assert_eq!((parms.x, parms.y), (0.5, 0.25));
        assert!(parse_directive(&mut parms, "$effect 2.9", &mut log));
        assert_eq!(parms.effect, 2);
        assert!(parse_directive(&mut parms, "$fxtime 1.5", &mut log));
        assert_eq!(parms.fxtime, 1.5);
        assert!(parse_directive(&mut parms, "$color 255 128 0", &mut log));
        assert_eq!((parms.r1, parms.g1, parms.b1), (255, 128, 0));
        assert!(parse_directive(&mut parms, "$COLOR2 300 -1 16", &mut log));
        assert_eq!((parms.r2, parms.g2, parms.b2), (44, 255, 16)); // byte-wrap
        assert!(parse_directive(&mut parms, "$fadein 1.25", &mut log));
        assert_eq!(parms.fadein, 1.25);
        // fadeout/holdtime в C парсят 3 числа, используют [0]
        assert!(parse_directive(&mut parms, "$fadeout 2.5 9 9", &mut log));
        assert_eq!(parms.fadeout, 2.5);
        assert!(parse_directive(&mut parms, "$holdtime 3.5 9 9", &mut log));
        assert_eq!(parms.holdtime, 3.5);
        assert_eq!(parms.a1, 0);
        assert!(log.entries.is_empty());
        // неизвестный токен: поглощается и логируется D_ERROR
        assert!(parse_directive(&mut parms, "$bogus 1", &mut log));
        assert_eq!(log.entries.len(), 1);
        assert_eq!(log.entries[0].level, MsgLevel::Error);
        assert_eq!(log.entries[0].message, "unknown token: $bogus 1\n");
    }

    #[test]
    fn full_parse_two_messages_cumulative_parms() {
        let p = parse(
            "// comment\n\
             $position 0.5 0.25\n\
             $color 255 128 0\n\
             $fadein 1.5\n\
             GREETING\n\
             {\n\
             Hello\n\
             World\n\
             }\n\
             $effect 2\n\
             SECOND\n\
             {\n\
             Bye\n\
             }\n",
        );
        assert_eq!(p.titles.len(), 2);
        let m0 = &p.titles[0];
        assert_eq!(m0.p_name, "GREETING");
        assert_eq!(m0.p_message, "Hello\nWorld"); // без финального \n
        assert_eq!((m0.x, m0.y), (0.5, 0.25));
        assert_eq!((m0.r1, m0.g1, m0.b1), (255, 128, 0));
        assert_eq!(m0.fadein, 1.5);
        assert_eq!(m0.effect, 0);
        let m1 = &p.titles[1];
        assert_eq!(m1.p_name, "SECOND");
        assert_eq!(m1.p_message, "Bye");
        // директивы кумулятивны: $effect добавился, остальное унаследовано
        assert_eq!(m1.effect, 2);
        assert_eq!((m1.x, m1.y), (0.5, 0.25));
        assert_eq!((m1.r1, m1.g1, m1.b1), (255, 128, 0));
        assert_eq!(
            p.logger.entries.last().unwrap().message,
            "TextMessage: parsed 2 text messages\n"
        );
        assert_eq!(p.logger.entries.last().unwrap().level, MsgLevel::Note);
    }

    #[test]
    fn stray_name_line_is_overwritten() {
        let p = parse("STRAY\nREAL\n{\nbody\n}\n");
        assert_eq!(p.titles.len(), 1);
        assert_eq!(p.titles[0].p_name, "REAL");
    }

    #[test]
    fn directive_inside_text_is_literal() {
        let p = parse("MSG\n{\n$effect 5\n}\n");
        assert_eq!(p.titles.len(), 1);
        assert_eq!(p.titles[0].p_message, "$effect 5");
        assert_eq!(p.titles[0].effect, 0);
    }

    #[test]
    fn unexpected_close_brace_aborts_and_keeps_old_titles() {
        let mut p = TitlesParser::new();
        let sentinel = ClientTextMessage {
            p_name: "OLD".to_owned(),
            ..Default::default()
        };
        p.titles.push(sentinel.clone());
        let status = p.cl_text_message_parse(b"}\n");
        assert_eq!(status, TextMessageParseStatus::Aborted);
        assert_eq!(p.titles, vec![sentinel]);
        assert_eq!(
            p.logger.entries[0].message,
            "TextMessage: unexpected '}' found, line 0\n"
        );
    }

    #[test]
    fn unexpected_open_brace_in_text_aborts() {
        let p = parse("NAME\n{\ntext\n{oops\n}\n");
        assert!(p.titles.is_empty());
        assert!(p
            .logger
            .entries
            .iter()
            .any(|e| e.message.contains("unexpected '{' found, line 3")));
    }

    #[test]
    fn empty_and_unterminated_inputs() {
        // пустой файл: D_NOTE parsed 0, titles очищены
        let p = parse("");
        assert!(p.titles.is_empty());
        assert_eq!(
            p.logger.entries[0].message,
            "TextMessage: parsed 0 text messages\n"
        );
        // незакрытый блок на EOF молча теряется
        let p = parse("NAME\n{\nhello");
        assert!(p.titles.is_empty());
        // только комментарии/директивы — 0 сообщений
        let p = parse("// nothing\n$effect 1\n\n");
        assert!(p.titles.is_empty());
        assert_eq!(p.message_parms.effect, 1);
    }

    #[test]
    fn empty_message_text_quirk() {
        // C-баг: "{\n}\n" — pMessage начинается с '}' и тянется до
        // следующего вставленного NUL (конец текста следующего блока).
        let p = parse("EMPTY\n{\n}\nAFTER\n{\nbody\n}\n");
        assert_eq!(p.titles.len(), 2);
        assert_eq!(p.titles[0].p_name, "EMPTY");
        assert_eq!(p.titles[0].p_message, "}\nAFTER\n{\nbody");
        assert_eq!(p.titles[1].p_message, "body");
    }

    #[test]
    fn crlf_text_keeps_carriage_return() {
        let p = parse("NAME\r\n{\r\nhello\r\n}\r\n");
        assert_eq!(p.titles.len(), 1);
        assert_eq!(p.titles[0].p_message, "hello\r");
    }

    #[test]
    fn long_line_is_split_into_511_byte_chunks() {
        // имя из 600 'A': первый чанк 511 — промежуточное имя,
        // второй чанк (89 'A') перезаписывает currentName.
        let mut data = "A".repeat(600);
        data.push_str("\n{\nx\n}\n");
        let p = parse(&data);
        assert_eq!(p.titles.len(), 1);
        assert_eq!(p.titles[0].p_name.len(), 89);
        assert_eq!(p.titles[0].p_message, "x");
    }

    #[test]
    fn too_many_messages_breaks_at_max() {
        let mut data = String::new();
        for i in 0..(MAX_MESSAGES + 10) {
            data.push_str(&format!("M{}\n{{\nx\n}}\n", i));
        }
        let p = parse(&data);
        assert_eq!(p.titles.len(), MAX_MESSAGES);
        assert!(p
            .logger
            .entries
            .iter()
            .any(|e| e.level == MsgLevel::Warn
                && e.message == "Too many messages in titles.txt, max is 2048\n"));
    }

    #[test]
    fn name_heap_overflow_aborts() {
        // имена по 500 байт: 33-е не влезает в 16384 (32*501=16032, +500>16384)
        let mut data = String::new();
        for _ in 0..40 {
            data.push_str(&"N".repeat(500));
            data.push_str("\n{\nx\n}\n");
        }
        let p = parse(&data);
        assert!(p.titles.is_empty());
        assert!(p
            .logger
            .entries
            .iter()
            .any(|e| e.message == "TextMessage: error while parsing!\n"));
    }

    #[test]
    fn mem_fgets_chunking() {
        let data = b"ab\ncdef";
        let mut pos = 0;
        assert_eq!(com_mem_fgets(data, &mut pos, 512), Some(&b"ab\n"[..]));
        assert_eq!(com_mem_fgets(data, &mut pos, 512), Some(&b"cdef"[..]));
        assert_eq!(com_mem_fgets(data, &mut pos, 512), None);
        // маленький буфер режет по buffer_size-1
        let mut pos = 0;
        assert_eq!(com_mem_fgets(data, &mut pos, 3), Some(&b"ab"[..]));
        assert_eq!(com_mem_fgets(data, &mut pos, 3), Some(&b"\n"[..]));
        assert_eq!(com_mem_fgets(data, &mut pos, 3), Some(&b"cd"[..]));
        assert_eq!(com_mem_fgets(data, &mut pos, 1), None);
    }

    #[test]
    fn find_title_is_case_insensitive() {
        let p = parse("GREETING\n{\nhi\n}\nOTHER\n{\nyo\n}\n");
        assert_eq!(find_title(&p.titles, "greeting").unwrap().p_message, "hi");
        assert_eq!(find_title(&p.titles, "OTHER").unwrap().p_name, "OTHER");
        assert!(find_title(&p.titles, "missing").is_none());
        assert!(find_title(&[], "x").is_none());
    }

    #[test]
    fn load_titles_from_memory_fs() {
        let mut fs = MemoryFileSystem::new();
        fs.add_file("titles.txt", "NAME\n{\nbody\n}\n");
        let mut p = TitlesParser::new();
        assert!(p.init_titles(&fs, "titles.txt"));
        assert_eq!(p.titles.len(), 1);
        assert_eq!(p.titles[0].p_message, "body");
        // отсутствующий файл: старые titles очищены (Mem_Free в C), false
        assert!(!p.init_titles(&fs, "nope.txt"));
        assert!(p.titles.is_empty());
    }

    #[test]
    fn std_fs_adapter_roundtrip() {
        let path = std::env::temp_dir().join(format!(
            "w2_b060_titles_{}.txt",
            std::process::id()
        ));
        let path_str = path.to_str().unwrap().to_owned();
        std::fs::write(&path, "NAME\n{\nfrom disk\n}\n").unwrap();
        let fs = StdFileSystem;
        assert!(fs.exists(&path_str));
        let mut p = TitlesParser::new();
        assert!(p.init_titles(&fs, &path_str));
        assert_eq!(p.titles[0].p_message, "from disk");
        let _ = std::fs::remove_file(&path);
        assert!(!fs.exists(&path_str));
    }

    #[test]
    fn log_level_codes_match_c_enum() {
        assert_eq!(MsgLevel::Warn.code(), 2);
        assert_eq!(MsgLevel::Error.code(), 3);
        assert_eq!(MsgLevel::Note.code(), 5);
        assert_eq!(MAX_MESSAGES, 2048);
        assert_eq!((MSGFILE_NAME, MSGFILE_TEXT), (0, 1));
        assert_eq!(NAME_HEAP_LIMIT, 16384);
    }
}
