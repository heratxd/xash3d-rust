//! Порт `xash3d/mainui/CFGScript.cpp` (372 строки) + `CFGScript.h` (77 строк):
//! парсер Valve-script конфигов MainUI (`VERSION 1 DESCRIPTION INFO_OPTIONS|SERVER_OPTIONS { ... }`).
//!
//! Логика парсинга перенесена реально: заголовок, `CSCR_ExpectString`
//! (peek-семантика: при `skip=false` буфер не сдвигается при несовпадении),
//! `CSCR_ParseType`, `CSCR_ParseSingleCvar` (BOOL/NUMBER/STRING/LIST, default,
//! опциональный `SetInfo`), `CSCR_LoadDefaultCVars` (лимит `>1024`, extra-tokens,
//! диагностика с byte-offset), `CSCR_FreeList`.
//!
//! Движковые зависимости (`EngFuncs::COM_ParseFile/COM_LoadFile/COM_FreeFile`,
//! `Con_DPrintf`, `L()` локализация, `CStringArrayModel`) вынесены в локальный
//! трейт [`CfgScriptEngine`] + минимальные типы, помеченные `dedup`
//! (интегратору свести с каноническими типами/функциями движка).
//! Реальный `COM_ParseFile` из `engine/common/common.c` портирован в
//! [`com_parse_file_impl`] и используется [`LocalCfgEngine`] по умолчанию.
//!
//! Отличия safe-порта от C (наблюдаемое поведение сохранено):
//! - связные списки `next`-указателей — `Option<Box<...>>`; `pLast` не хранится
//!   (append обходом, для cfg-списков незаметно);
//! - union `number|list` — оба поля присутствуют, валидно по `cvar_type`;
//! - на error-пути LIST очищается полностью (`i_count=0`, `p_array` пуст,
//!   `p_model=None`) вместо висячих указателей C;
//! - токен-буферы C не проверяли границы: Rust обрезает запись до
//!   `buf.len()-1` (+NUL), входной поток при этом потребляется целиком;
//! - `CStringArrayModel` владеет копией строк вместо указателя на `pArray` C.

#![allow(non_snake_case, non_camel_case_types)]

// =====================================================================
// dedup: минимальные движковые типы, свести с каноническими при интеграции
// =====================================================================

/// C: `#define MAX_STRING 256` (CFGScript.h:19).
pub const MAX_STRING: usize = 256;

/// C: `#define CVAR_USERINFO BIT(1)` (CFGScript.cpp:22) — флаг `SetInfo`.
pub const CVAR_USERINFO: i32 = 1 << 1;

/// dedup: `CStringArrayModel` из `mainui/model/StringArrayModel.h` —
/// минимальный владеющий вариант конструктора `(const char**, int)`:
/// `GetText(line)`/`GetRows()`/`Update()`. В C проверка индекса
/// `line > m_iCount` пропускала `line == m_iCount` (OOB); здесь `line >= len`
/// возвращает `""`.
#[derive(Debug, Clone, Default)]
#[allow(dead_code)] // i_offset: поле C-оригинала (вариант со сдвигом по символам здесь не используется)
pub struct CStringArrayModel {
    texts: Vec<String>,
    i_count: i32,
    i_offset: i32,
}

impl CStringArrayModel {
    /// C: `CStringArrayModel(const char **ptr, int count)` (только вариант с
    /// массивом указателей используется в CFGScript.cpp:191).
    pub fn new(texts: Vec<String>) -> Self {
        let i_count = texts.len() as i32;
        Self { texts, i_count, i_offset: 0 }
    }

    /// C: `CStringArrayModel(const char **ptr, int count)` из среза строк.
    pub fn from_strs(texts: &[&str]) -> Self {
        Self::new(texts.iter().map(|s| s.to_string()).collect())
    }

    /// C: `void Update() {}` — no-op, модели не требуется обновление.
    pub fn Update(&mut self) {}

    /// C: `const char *GetText(int line)`.
    pub fn GetText(&self, line: i32) -> &str {
        if line < 0 || line as usize >= self.texts.len() {
            return "";
        }
        &self.texts[line as usize]
    }

    pub fn get_text(&self, line: i32) -> &str {
        self.GetText(line)
    }

    /// C: `int GetRows() const`.
    pub fn GetRows(&self) -> i32 {
        self.i_count
    }

    pub fn get_rows(&self) -> i32 {
        self.i_count
    }

    pub fn texts(&self) -> &[String] {
        &self.texts
    }
}

/// dedup: движковый интерфейс, нужный парсеру (C: `EngFuncs::COM_ParseFile`,
/// `COM_LoadFile`, `COM_FreeFile`, `Con_DPrintf`, макрос `L(...)`).
pub trait CfgScriptEngine {
    /// C: `char *COM_ParseFile(char *data, char *token)` — разобрать следующий
    /// токен в `token` (NUL-терминация, обрезка по размеру буфера),
    /// вернуть остаток входа или `None` на EOF (как NULL в C).
    fn com_parse_file<'a>(&self, data: &'a [u8], token: &mut [u8]) -> Option<&'a [u8]>;

    /// C: `char *COM_LoadFile(const char *filename, int *length)` —
    /// загрузить файл целиком; `None` = не удалось / файла нет.
    fn com_load_file(&self, filename: &str) -> Option<Vec<u8>>;

    /// C: `COM_FreeFile(char *buffer)` — освободить буфер загрузки.
    /// По умолчанию — просто drop.
    fn com_free_file(&self, _data: Vec<u8>) {}

    /// C: `Con_DPrintf(...)` — отладочная печать (текст уже с `\n`, как в C).
    fn con_dprintf(&self, msg: &str);

    /// C: `L(entry->szName)` — локализованная строка для UI-модели списка.
    /// По умолчанию — тождественная (без локализации).
    fn localize(&self, s: &str) -> String {
        s.to_owned()
    }
}

/// Локальная реализация поверх `std::fs` + реального порта `COM_ParseFile`
/// (`engine/common/common.c:31-116`), для автономной работы/тестов.
#[derive(Debug, Default, Clone, Copy)]
pub struct LocalCfgEngine;

impl CfgScriptEngine for LocalCfgEngine {
    fn com_parse_file<'a>(&self, data: &'a [u8], token: &mut [u8]) -> Option<&'a [u8]> {
        com_parse_file_impl(data, token)
    }

    fn com_load_file(&self, filename: &str) -> Option<Vec<u8>> {
        std::fs::read(filename).ok()
    }

    fn con_dprintf(&self, msg: &str) {
        eprint!("{}", msg);
    }
}

// =====================================================================
// COM_ParseFile (engine/common/common.c) — реальный порт для LocalCfgEngine
// =====================================================================

fn tok_push(token: &mut [u8], len: &mut usize, c: u8) {
    // C пишет без проверки границ; Rust: максимум len-1 байт, последний — NUL.
    if !token.is_empty() && *len < token.len() - 1 {
        token[*len] = c;
        *len += 1;
    }
    if !token.is_empty() {
        token[*len] = 0;
    }
}

fn tok_clear(token: &mut [u8]) {
    for b in token.iter_mut() {
        *b = 0;
    }
}

fn is_single_char(c: u8) -> bool {
    // C: '{' '}' ')' '(' '\'' ','
    matches!(c, b'{' | b'}' | b')' | b'(' | b'\'' | b',')
}

/// Порт `COM_ParseFile`: skip whitespace/`//`-комментариев, quoted-строки
/// (с `\"` -> `"`), одиночные `{ } ( ) ' ,`, иначе regular word.
/// Возврат: `Some(остаток)` (C: указатель на следующий символ, в т.ч. на
/// терминальный NUL при EOF внутри токена) или `None` (C: NULL на EOF
/// в skipwhite / при data==NULL).
pub fn com_parse_file_impl<'a>(data: &'a [u8], token: &mut [u8]) -> Option<&'a [u8]> {
    if token.is_empty() {
        return None; // C: !token
    }
    tok_clear(token);
    let mut len = 0usize;
    let mut idx = 0usize;

    // skip whitespace (+ skip // comments, goto skipwhite)
    let mut c: u8;
    loop {
        loop {
            if idx >= data.len() {
                return None; // C: c == 0 -> NULL (конец файла)
            }
            c = data[idx];
            if c <= b' ' {
                if c == 0 {
                    return None; // встроенный NUL = конец файла, как в C
                }
                idx += 1;
            } else {
                break;
            }
        }
        if c == b'/' && idx + 1 < data.len() && data[idx + 1] == b'/' {
            while idx < data.len() && data[idx] != b'\n' {
                idx += 1;
            }
            continue; // goto skipwhite
        }
        break;
    }

    // quoted string
    if c == b'"' {
        idx += 1;
        loop {
            if idx >= data.len() {
                token[len] = 0;
                return Some(&data[idx..]); // C: указатель на терминальный NUL
            }
            let ch = data[idx];
            idx += 1;
            if ch == b'\\' && idx < data.len() && data[idx] == b'"' {
                tok_push(token, &mut len, data[idx]);
                idx += 1;
                continue;
            }
            if ch == b'"' {
                token[len] = 0;
                return Some(&data[idx..]);
            }
            tok_push(token, &mut len, ch);
        }
    }

    // single character
    if is_single_char(c) {
        tok_push(token, &mut len, c);
        return Some(&data[idx + 1..]);
    }

    // regular word (do..while c > 32, break on single char)
    let mut cur = c;
    loop {
        tok_push(token, &mut len, cur);
        idx += 1;
        cur = if idx < data.len() { data[idx] } else { 0 };
        if is_single_char(cur) || cur <= 32 {
            break;
        }
    }
    token[len] = 0;
    Some(&data[idx..])
}

/// C-имя той же функции (dedup-алиас каноничного COM_ParseFile).
pub fn COM_ParseFile<'a>(data: &'a [u8], token: &mut [u8]) -> Option<&'a [u8]> {
    com_parse_file_impl(data, token)
}

/// C: `atof` — разбор числового префикса, невалидный ввод -> 0.0.
/// Поддерживает знак, дробь, экспоненту, `inf`/`infinity`/`nan`.
pub fn c_atof(s: &str) -> f64 {
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() && b[i].is_ascii_whitespace() {
        i += 1;
    }
    let sign_start = i;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
        i += 1;
    }
    let rest = &s[i..];
    let lower = rest.to_ascii_lowercase();
    if lower.starts_with("inf") {
        return if s[sign_start..].starts_with('-') { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    if lower.starts_with("nan") {
        return f64::NAN;
    }
    let num_start = i;
    let mut seen_digit = false;
    while i < b.len() && b[i].is_ascii_digit() {
        seen_digit = true;
        i += 1;
    }
    if i < b.len() && b[i] == b'.' {
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            seen_digit = true;
            i += 1;
        }
    }
    if !seen_digit {
        return 0.0;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'-' || b[j] == b'+') {
            j += 1;
        }
        let exp_start = j;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        if j > exp_start {
            i = j;
        }
    }
    let _ = num_start;
    s[sign_start..i].parse::<f64>().unwrap_or(0.0)
}

// (единая реализация c_atof выше; знак входит в срез sign_start..i)

// =====================================================================
// Типы из CFGScript.h
// =====================================================================

/// C: `cvartypes[] = { NULL, "BOOL", "NUMBER", "LIST", "STRING" }`.
pub const CVARTYPES: [Option<&str>; 5] = [None, Some("BOOL"), Some("NUMBER"), Some("LIST"), Some("STRING")];

/// C: `enum cvartype_t { T_NONE=0, T_BOOL, T_NUMBER, T_LIST, T_STRING, T_COUNT }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum CvarType {
    T_NONE = 0,
    T_BOOL = 1,
    T_NUMBER = 2,
    T_LIST = 3,
    T_STRING = 4,
    T_COUNT = 5,
}

impl CvarType {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::T_NONE),
            1 => Some(Self::T_BOOL),
            2 => Some(Self::T_NUMBER),
            3 => Some(Self::T_LIST),
            4 => Some(Self::T_STRING),
            5 => Some(Self::T_COUNT),
            _ => None,
        }
    }

    pub fn to_i32(self) -> i32 {
        self as i32
    }

    /// Имя типа из `cvartypes[]` (None/T_COUNT -> "").
    pub fn name(self) -> &'static str {
        CVARTYPES.get(self as usize).copied().flatten().unwrap_or("")
    }
}

impl Default for CvarType {
    fn default() -> Self {
        Self::T_NONE
    }
}

pub type cvartype_t = CvarType;

/// C: `struct scrvarlistentry_s { char *szName; float flValue; *next; }`.
#[derive(Debug, Clone)]
pub struct ScrVarListEntry {
    pub sz_name: String,
    pub fl_value: f32,
    pub next: Option<Box<ScrVarListEntry>>,
}

impl ScrVarListEntry {
    pub fn new(name: impl Into<String>, value: f32) -> Self {
        Self { sz_name: name.into(), fl_value: value, next: None }
    }
}

pub type scrvarlistentry_t = ScrVarListEntry;
pub type scrvarlistentry_s = ScrVarListEntry;

/// C: `struct scrvarlist_s { int iCount; pEntries; pLast; const char **pArray;
/// CStringArrayModel *pModel; }`.
/// `pLast` не хранится (append обходом); `pArray` — локализованные имена
/// (`L(szName)`) в порядке entries, строится после успешного разбора.
#[derive(Debug, Clone, Default)]
pub struct ScrVarList {
    pub i_count: i32,
    pub p_entries: Option<Box<ScrVarListEntry>>,
    pub p_array: Vec<String>,
    pub p_model: Option<CStringArrayModel>,
}

impl ScrVarList {
    pub fn new() -> Self {
        Self::default()
    }

    /// Очистка как на error-пути C (entries/pArray/pModel освобождены).
    pub fn clear(&mut self) {
        self.i_count = 0;
        self.p_entries = None;
        self.p_array.clear();
        self.p_model = None;
    }

    /// Entries в порядке списка: `(szName, flValue)`.
    pub fn entries(&self) -> Vec<(String, f32)> {
        let mut out = Vec::new();
        let mut cur = self.p_entries.as_deref();
        while let Some(e) = cur {
            out.push((e.sz_name.clone(), e.fl_value));
            cur = e.next.as_deref();
        }
        out
    }

    fn append_entry(head: &mut Option<Box<ScrVarListEntry>>, entry: Box<ScrVarListEntry>) {
        match head {
            None => *head = Some(entry),
            Some(h) => Self::append_entry(&mut h.next, entry),
        }
    }
}

pub type scrvarlist_t = ScrVarList;

/// C: `struct { float fMin; float fMax; } scrvarnumber_t`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ScrVarNumber {
    pub f_min: f32,
    pub f_max: f32,
}

pub type scrvarnumber_t = ScrVarNumber;

/// C: `struct scrvardef_t` — union `number|list` представлен обоими полями,
/// валидно поле по `cvar_type`; `next` — следующий cvar в списке файла.
#[derive(Debug, Clone, Default)]
pub struct ScrVarDef {
    pub flags: i32,
    pub name: String,
    pub value: String,
    pub desc: String,
    pub number: ScrVarNumber,
    pub list: ScrVarList,
    pub cvar_type: CvarType,
    pub next: Option<Box<ScrVarDef>>,
}

impl ScrVarDef {
    pub fn new() -> Self {
        Self::default()
    }

    fn append_def(head: &mut Option<Box<ScrVarDef>>, entry: Box<ScrVarDef>) {
        match head {
            None => *head = Some(entry),
            Some(h) => Self::append_def(&mut h.next, entry),
        }
    }
}

pub type scrvardef_t = ScrVarDef;

// =====================================================================
// parserstate_t (CFGScript.cpp:27-33) + токен-хелперы
// =====================================================================

/// C: `struct parserstate_t { char *buf; char token[MAX_STRING]; const char *filename; }`.
/// `buf` — необработанный остаток загруженного буфера (в C — указатель).
#[derive(Debug)]
pub struct ParserState<'a> {
    pub buf: &'a [u8],
    pub token: [u8; MAX_STRING],
    pub filename: String,
    start_len: usize,
}

pub type parserstate_t<'a> = ParserState<'a>;

impl<'a> ParserState<'a> {
    pub fn new(buf: &'a [u8], filename: impl Into<String>) -> Self {
        Self { buf, token: [0u8; MAX_STRING], filename: filename.into(), start_len: buf.len() }
    }

    /// Текущий токен как строка (до первого NUL, lossy UTF-8).
    pub fn token_str(&self) -> String {
        token_to_string(&self.token)
    }

    /// C: `(int)(state.buf - start)` в диагностике finish-пути.
    pub fn byte_offset(&self) -> usize {
        self.start_len - self.buf.len()
    }

    /// Прочитать следующий токен в `self.token` (временная копия буфера —
    /// чтобы не заимствовать `buf`/`token` одновременно), вернуть остаток;
    /// `self.buf` при этом НЕ сдвигается (вызывающий решает сам, как в C).
    pub fn parse_next_token<E: CfgScriptEngine + ?Sized>(&mut self, engine: &E) -> Option<&'a [u8]> {
        let mut tmp = self.token;
        let rest = engine.com_parse_file(self.buf, &mut tmp);
        self.token = tmp;
        rest
    }
}

fn token_to_string(buf: &[u8]) -> String {
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).into_owned()
}

/// Прочитать следующий токен в указанный буфер и сдвинуть `ps.buf`
/// (как прямые `ps->buf = COM_ParseFile(ps->buf, out)` в C).
fn read_into_buf<E: CfgScriptEngine + ?Sized>(engine: &E, ps: &mut ParserState<'_>, out: &mut [u8]) {
    match engine.com_parse_file(ps.buf, out) {
        Some(rest) => ps.buf = rest,
        None => ps.buf = &[],
    }
}

/// Прочитать следующий токен в `String` (C-буферы `name[256]`/`value[256]`/`desc[256]`).
fn read_into_string<E: CfgScriptEngine + ?Sized>(
    engine: &E,
    ps: &mut ParserState<'_>,
    out: &mut String,
) {
    let mut tmp = [0u8; MAX_STRING];
    read_into_buf(engine, ps, &mut tmp);
    *out = token_to_string(&tmp);
}

// =====================================================================
// CSCR_* — парсер
// =====================================================================

/// C: `CSCR_ExpectString` — `true`, если следующий токен равен `pExpect`
/// (case-insensitive, `stricmp`) и пропущен. При несовпадении буфер
/// сдвигается только если `skip`; при `error` — `Con_DPrintf` диагностики.
pub fn CSCR_ExpectString<E: CfgScriptEngine + ?Sized>(
    ps: &mut ParserState<'_>,
    engine: &E,
    p_expect: &str,
    skip: bool,
    error: bool,
) -> bool {
    let tmp = ps.parse_next_token(engine);
    if ps.token_str().eq_ignore_ascii_case(p_expect) {
        ps.buf = tmp.unwrap_or(&[]);
        return true;
    }
    if skip {
        ps.buf = tmp.unwrap_or(&[]);
    }
    if error {
        engine.con_dprintf(&format!(
            "Syntax error in {}: got \"{}\" instead of \"{}\"\n",
            ps.filename,
            ps.token_str(),
            p_expect
        ));
    }
    false
}

/// Snake-case алиас [`CSCR_ExpectString`].
pub fn expect_string<E: CfgScriptEngine + ?Sized>(
    ps: &mut ParserState<'_>,
    engine: &E,
    p_expect: &str,
    skip: bool,
    error: bool,
) -> bool {
    CSCR_ExpectString(ps, engine, p_expect, skip, error)
}

/// C: `CSCR_ParseType` — перебор `cvartypes[1..T_COUNT]` peek-ом
/// (`skip=false`): совпавший тип потребляется, при провале всех —
/// лог `Bad type` с текущим токеном и `T_NONE`.
pub fn CSCR_ParseType<E: CfgScriptEngine + ?Sized>(
    ps: &mut ParserState<'_>,
    engine: &E,
) -> CvarType {
    for i in 1..CvarType::T_COUNT.to_i32() {
        if let Some(name) = CVARTYPES[i as usize] {
            if CSCR_ExpectString(ps, engine, name, false, false) {
                return CvarType::from_i32(i).unwrap_or(CvarType::T_NONE);
            }
        }
    }
    engine.con_dprintf(&format!(
        "Cannot parse {}: Bad type {}\n",
        ps.filename,
        ps.token_str()
    ));
    CvarType::T_NONE
}

pub fn parse_type<E: CfgScriptEngine + ?Sized>(ps: &mut ParserState<'_>, engine: &E) -> CvarType {
    CSCR_ParseType(ps, engine)
}

fn cleanup_list_on_error(result: &mut ScrVarDef) {
    // error-путь C: delete[] pArray/pModel + цепочка entries (только для T_LIST).
    if result.cvar_type == CvarType::T_LIST {
        result.list.clear();
    }
}

/// C: `CSCR_ParseSingleCvar` — разобрать один cvar:
/// `name { desc { TYPE ... } { default } [SetInfo] }`.
/// LIST-entries читаются до `}` (`szValue` — буфер 64 байта, как в C);
/// после успешного разбора для LIST строятся `pArray` (локализованные имена)
/// и `pModel`. При ошибке — очистка списка (см. cleanup_list_on_error).
pub fn CSCR_ParseSingleCvar<E: CfgScriptEngine + ?Sized>(
    ps: &mut ParserState<'_>,
    engine: &E,
    result: &mut ScrVarDef,
) -> bool {
    // clean linked list for list
    result.list.i_count = 0;
    result.list.p_entries = None;
    result.list.p_array = None_array();
    result.list.p_model = None;

    // read the name
    read_into_string(engine, ps, &mut result.name);

    macro_rules! expect_or_err {
        ($tok:expr) => {
            if !CSCR_ExpectString(ps, engine, $tok, false, true) {
                cleanup_list_on_error(result);
                return false;
            }
        };
    }

    expect_or_err!("{");

    // read description
    read_into_string(engine, ps, &mut result.desc);

    expect_or_err!("{");

    result.cvar_type = CSCR_ParseType(ps, engine);

    match result.cvar_type {
        CvarType::T_BOOL => {
            // bool only has description
            expect_or_err!("}");
        }
        CvarType::T_NUMBER => {
            // min
            match ps.parse_next_token(engine) {
                Some(rest) => ps.buf = rest,
                None => ps.buf = &[],
            }
            result.number.f_min = c_atof(&ps.token_str()) as f32;
            // max
            match ps.parse_next_token(engine) {
                Some(rest) => ps.buf = rest,
                None => ps.buf = &[],
            }
            result.number.f_max = c_atof(&ps.token_str()) as f32;
            expect_or_err!("}");
        }
        CvarType::T_STRING => {
            expect_or_err!("}");
        }
        CvarType::T_LIST => {
            while !CSCR_ExpectString(ps, engine, "}", true, false) {
                // `szName` — уже прочитанный ExpectString токен (ps.token)
                let sz_name = ps.token_str();
                let mut sz_value = [0u8; 64];
                if sz_name.is_empty() {
                    cleanup_list_on_error(result);
                    return false;
                }
                read_into_buf(engine, ps, &mut sz_value);
                let sz_value_str = token_to_string(&sz_value);
                if sz_value_str.is_empty() {
                    cleanup_list_on_error(result);
                    return false;
                }
                let entry = ScrVarListEntry::new(sz_name, c_atof(&sz_value_str) as f32);
                ScrVarList::append_entry(&mut result.list.p_entries, Box::new(entry));
                result.list.i_count += 1;
            }
        }
        _ => {
            cleanup_list_on_error(result);
            return false;
        }
    }

    expect_or_err!("{");

    // default value
    read_into_string(engine, ps, &mut result.value);

    expect_or_err!("}");

    if CSCR_ExpectString(ps, engine, "SetInfo", false, false) {
        result.flags |= CVAR_USERINFO;
    }

    expect_or_err!("}");

    if result.cvar_type == CvarType::T_LIST {
        let mut p_array: Vec<String> = Vec::new();
        let mut cur = result.list.p_entries.as_deref();
        while let Some(entry) = cur {
            p_array.push(engine.localize(&entry.sz_name)); // L(entry->szName)
            cur = entry.next.as_deref();
        }
        result.list.p_model = Some(CStringArrayModel::new(p_array.clone()));
        result.list.p_array = p_array;
    }

    true
}

fn None_array() -> Vec<String> {
    Vec::new()
}

pub fn parse_single_cvar<E: CfgScriptEngine + ?Sized>(
    ps: &mut ParserState<'_>,
    engine: &E,
    result: &mut ScrVarDef,
) -> bool {
    CSCR_ParseSingleCvar(ps, engine, result)
}

/// C: `CSCR_ParseHeader` — `VERSION 1 DESCRIPTION INFO_OPTIONS|SERVER_OPTIONS {`.
pub fn CSCR_ParseHeader<E: CfgScriptEngine + ?Sized>(
    ps: &mut ParserState<'_>,
    engine: &E,
) -> bool {
    if !CSCR_ExpectString(ps, engine, "VERSION", false, true) {
        return false;
    }
    // Parse in the version #
    match ps.parse_next_token(engine) {
        Some(rest) => ps.buf = rest,
        None => ps.buf = &[],
    }
    if c_atof(&ps.token_str()) != 1.0 {
        engine.con_dprintf(&format!(
            "File {} has wrong version {}!\n",
            ps.filename,
            ps.token_str()
        ));
        return false;
    }
    if !CSCR_ExpectString(ps, engine, "DESCRIPTION", false, true) {
        return false;
    }
    match ps.parse_next_token(engine) {
        Some(rest) => ps.buf = rest,
        None => ps.buf = &[],
    }
    if !ps.token_str().eq_ignore_ascii_case("INFO_OPTIONS")
        && !ps.token_str().eq_ignore_ascii_case("SERVER_OPTIONS")
    {
        engine.con_dprintf("DESCRIPTION must be INFO_OPTIONS or SERVER_OPTIONS\n");
        return false;
    }
    if !CSCR_ExpectString(ps, engine, "{", false, true) {
        return false;
    }
    true
}

pub fn parse_header<E: CfgScriptEngine + ?Sized>(ps: &mut ParserState<'_>, engine: &E) -> bool {
    CSCR_ParseHeader(ps, engine)
}

/// Внутренняя часть `CSCR_LoadDefaultCVars` поверх уже загруженных байтов
/// (вынесена для [`load_default_cvars_from_bytes`]).
fn load_from_slice<E: CfgScriptEngine + ?Sized>(
    engine: &E,
    scriptfilename: &str,
    data: &[u8],
) -> (Option<Box<ScrVarDef>>, i32) {
    let mut state = ParserState::new(data, scriptfilename.to_owned());
    let mut success = false;
    let mut count: i32 = 0;
    let mut list: Option<Box<ScrVarDef>> = None;

    engine.con_dprintf(&format!("Reading config script file {}\n", scriptfilename));

    if !CSCR_ParseHeader(&mut state, engine) {
        engine.con_dprintf("Failed to\tparse header!\n");
        // finish-путь ниже (success == false)
        if !success {
            engine.con_dprintf(&format!(
                "Parse error in {}, byte {}, token {}\n",
                scriptfilename,
                state.byte_offset(),
                state.token_str()
            ));
        }
        return (list, count);
    }

    while !CSCR_ExpectString(&mut state, engine, "}", false, false) {
        let mut var = ScrVarDef::new();
        if CSCR_ParseSingleCvar(&mut state, engine, &mut var) {
            ScrVarDef::append_def(&mut list, Box::new(var));
            count += 1;
        } else {
            break;
        }
        if count > 1024 {
            break;
        }
    }

    if state.parse_next_token(engine).is_some() {
        engine.con_dprintf("Got extra tokens!\n");
    } else {
        success = true;
    }

    if !success {
        engine.con_dprintf(&format!(
            "Parse error in {}, byte {}, token {}\n",
            scriptfilename,
            state.byte_offset(),
            state.token_str()
        ));
    }

    (list, count)
}

/// C: `CSCR_LoadDefaultCVars` — загрузить файл скрипта через движок,
/// зарегистрировать (разобрать) все cvars; вернуть `(list, *count)`.
/// Пустой/незагружаемый файл -> `(None, 0)`; частичный список при ошибке
/// разбора возвращается как есть (как в C), `count` — число успешных.
pub fn CSCR_LoadDefaultCVars<E: CfgScriptEngine + ?Sized>(
    engine: &E,
    scriptfilename: &str,
) -> (Option<Box<ScrVarDef>>, i32) {
    match engine.com_load_file(scriptfilename) {
        None => (None, 0),
        Some(start) => {
            if start.is_empty() {
                engine.com_free_file(start);
                return (None, 0);
            }
            let result = load_from_slice(engine, scriptfilename, &start);
            engine.com_free_file(start);
            result
        }
    }
}

/// Snake-case алиас [`CSCR_LoadDefaultCVars`].
pub fn load_default_cvars<E: CfgScriptEngine + ?Sized>(
    engine: &E,
    scriptfilename: &str,
) -> (Option<Box<ScrVarDef>>, i32) {
    CSCR_LoadDefaultCVars(engine, scriptfilename)
}

/// Удобная обёртка без FS: разобрать скрипт из уже загруженных байтов
/// (логика та же, что в `CSCR_LoadDefaultCVars` после `COM_LoadFile`).
pub fn load_default_cvars_from_bytes<E: CfgScriptEngine + ?Sized>(
    engine: &E,
    scriptfilename: &str,
    data: &[u8],
) -> (Option<Box<ScrVarDef>>, i32) {
    if data.is_empty() {
        return (None, 0);
    }
    load_from_slice(engine, scriptfilename, data)
}

/// C: `CSCR_FreeList` — в Rust список освобождается drop-ом; функция
/// принимает владение головой списка (как `delete` цепочки в C).
pub fn CSCR_FreeList(list: Option<Box<ScrVarDef>>) {
    drop(list);
}

pub fn free_list(list: Option<Box<ScrVarDef>>) {
    CSCR_FreeList(list);
}

// =====================================================================
// Тесты
// =====================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    /// Тестовый движок: файлы из HashMap, локализация с префиксом, лог в RefCell.
    struct TestEngine {
        files: HashMap<String, Vec<u8>>,
        logs: RefCell<Vec<String>>,
        l_prefix: String,
    }

    impl TestEngine {
        fn new(files: Vec<(&str, &str)>) -> Self {
            Self {
                files: files.into_iter().map(|(k, v)| (k.to_string(), v.as_bytes().to_vec())).collect(),
                logs: RefCell::new(Vec::new()),
                l_prefix: String::new(),
            }
        }

        fn with_l_prefix(mut self, p: &str) -> Self {
            self.l_prefix = p.to_string();
            self
        }

        fn logs_joined(&self) -> String {
            self.logs.borrow().join("")
        }
    }

    impl CfgScriptEngine for TestEngine {
        fn com_parse_file<'a>(&self, data: &'a [u8], token: &mut [u8]) -> Option<&'a [u8]> {
            com_parse_file_impl(data, token)
        }
        fn com_load_file(&self, filename: &str) -> Option<Vec<u8>> {
            self.files.get(filename).cloned()
        }
        fn con_dprintf(&self, msg: &str) {
            self.logs.borrow_mut().push(msg.to_string());
        }
        fn localize(&self, s: &str) -> String {
            format!("{}{}", self.l_prefix, s)
        }
    }

    fn chain_names(head: &Option<Box<ScrVarDef>>) -> Vec<String> {
        let mut out = Vec::new();
        let mut cur = head.as_deref();
        while let Some(v) = cur {
            out.push(v.name.clone());
            cur = v.next.as_deref();
        }
        out
    }

    #[test]
    fn bool_number_string_and_setinfo() {
        let script = r##"
            // comment line
            VERSION 1 DESCRIPTION INFO_OPTIONS {
                "net_mode" { "Network mode" { BOOL } { "1" } }
                "sensitivity" { "Sensitivity desc" { NUMBER 0.1 10.0 } { "2.5" } SetInfo }
                "player_name" { "Your name" { STRING } { "Gordon" } SetInfo }
            }
        "##;
        let eng = TestEngine::new(vec![("cfg.res", script)]);
        let (list, count) = CSCR_LoadDefaultCVars(&eng, "cfg.res");
        assert_eq!(count, 3);
        assert_eq!(chain_names(&list), vec!["net_mode", "sensitivity", "player_name"]);

        let v0 = list.as_deref().unwrap();
        assert_eq!(v0.cvar_type, CvarType::T_BOOL);
        assert_eq!(v0.desc, "Network mode");
        assert_eq!(v0.value, "1");
        assert_eq!(v0.flags, 0);

        let v1 = v0.next.as_deref().unwrap();
        assert_eq!(v1.cvar_type, CvarType::T_NUMBER);
        assert!((v1.number.f_min - 0.1).abs() < 1e-6);
        assert!((v1.number.f_max - 10.0).abs() < 1e-6);
        assert_eq!(v1.value, "2.5");
        assert_eq!(v1.flags, CVAR_USERINFO);

        let v2 = v1.next.as_deref().unwrap();
        assert_eq!(v2.cvar_type, CvarType::T_STRING);
        assert_eq!(v2.value, "Gordon");
        assert_eq!(v2.flags, CVAR_USERINFO);
        assert!(v2.next.is_none());
    }

    #[test]
    fn list_builds_array_and_model_localized() {
        let script = r##"
            VERSION 1 DESCRIPTION SERVER_OPTIONS {
                "mode" { "Mode" { LIST "Low" 0 "Medium" 0.5 "High" 1 } { "0.5" } }
            }
        "##;
        let eng = TestEngine::new(vec![("srv.res", script)]).with_l_prefix("L:");
        let (list, count) = load_default_cvars(&eng, "srv.res");
        assert_eq!(count, 1);
        let v = list.as_deref().unwrap();
        assert_eq!(v.cvar_type, CvarType::T_LIST);
        assert_eq!(v.list.i_count, 3);
        assert_eq!(
            v.list.entries(),
            vec![
                ("Low".to_string(), 0.0),
                ("Medium".to_string(), 0.5),
                ("High".to_string(), 1.0),
            ]
        );
        assert_eq!(v.list.p_array, vec!["L:Low", "L:Medium", "L:High"]);
        let model = v.list.p_model.as_ref().unwrap();
        assert_eq!(model.GetRows(), 3);
        assert_eq!(model.GetText(1), "L:Medium");
        assert_eq!(model.GetText(3), ""); // C-пропуск line==count закрыт в безопасном порте
        assert_eq!(v.value, "0.5");
    }

    #[test]
    fn bad_version_and_missing_file() {
        let eng = TestEngine::new(vec![("cfg.res", "VERSION 2 DESCRIPTION INFO_OPTIONS { }")]);
        let (list, count) = CSCR_LoadDefaultCVars(&eng, "cfg.res");
        assert!(list.is_none());
        assert_eq!(count, 0);
        assert!(eng.logs_joined().contains("wrong version 2"));

        let (list, count) = CSCR_LoadDefaultCVars(&eng, "nope.res");
        assert!(list.is_none());
        assert_eq!(count, 0);
    }

    #[test]
    fn bad_description_rejected_and_server_options_accepted() {
        let eng = TestEngine::new(vec![
            ("a.res", "VERSION 1 DESCRIPTION FOO { }"),
            ("b.res", "VERSION 1 DESCRIPTION SERVER_OPTIONS { }"),
        ]);
        let (list, count) = CSCR_LoadDefaultCVars(&eng, "a.res");
        assert!(list.is_none() && count == 0);
        assert!(eng.logs_joined().contains("INFO_OPTIONS or SERVER_OPTIONS"));

        let (list, count) = CSCR_LoadDefaultCVars(&eng, "b.res");
        assert!(list.is_none() && count == 0); // пустой список — не ошибка
    }

    #[test]
    fn bad_type_fails_single_cvar_and_list_cleanup() {
        let eng = TestEngine::new(vec![("x.res", "")]);
        let script = "\"n\" { \"d\" { WIDGET } { \"1\" } }";
        let mut ps = ParserState::new(script.as_bytes(), "x.res");
        let mut var = ScrVarDef::new();
        assert!(!CSCR_ParseSingleCvar(&mut ps, &eng, &mut var));
        assert_eq!(var.cvar_type, CvarType::T_NONE);
        assert!(eng.logs_joined().contains("Bad type"));

        // LIST с обрывом после одной записи: entries очищены на error-пути
        let script2 = "\"n\" { \"d\" { LIST \"A\" 1 ";
        let mut ps = ParserState::new(script2.as_bytes(), "y.res");
        let mut var = ScrVarDef::new();
        assert!(!CSCR_ParseSingleCvar(&mut ps, &eng, &mut var));
        assert_eq!(var.cvar_type, CvarType::T_LIST);
        assert_eq!(var.list.i_count, 0);
        assert!(var.list.p_entries.is_none());
        assert!(var.list.p_array.is_empty());
        assert!(var.list.p_model.is_none());
    }

    #[test]
    fn extra_tokens_after_close_keeps_parsed_list() {
        let script = "VERSION 1 DESCRIPTION INFO_OPTIONS { \"a\" { \"d\" { BOOL } { \"0\" } } } trailing";
        let eng = TestEngine::new(vec![("cfg.res", script)]);
        let (list, count) = CSCR_LoadDefaultCVars(&eng, "cfg.res");
        assert_eq!(count, 1);
        assert_eq!(chain_names(&list), vec!["a"]);
        assert!(eng.logs_joined().contains("Got extra tokens!"));
    }

    #[test]
    fn empty_and_header_only() {
        let eng = TestEngine::new(vec![("e.res", "")]);
        let (list, count) = CSCR_LoadDefaultCVars(&eng, "e.res");
        assert!(list.is_none() && count == 0);

        let eng2 = TestEngine::new(vec![("e.res", "VERSION 1 DESCRIPTION INFO_OPTIONS { }")]);
        let (list, count) = CSCR_LoadDefaultCVars(&eng2, "e.res");
        assert!(list.is_none() && count == 0);
    }

    #[test]
    fn com_parse_file_quotes_comments_single_chars() {
        let eng = LocalCfgEngine;
        let mut tok = [0u8; 64];

        let data = b"  // hello\n\"a \\\"quoted\\\" b\" {word}";
        let rest = eng.com_parse_file(data, &mut tok).unwrap();
        assert_eq!(token_to_string(&tok), "a \"quoted\" b");
        let rest = eng.com_parse_file(rest, &mut tok).unwrap();
        assert_eq!(token_to_string(&tok), "{");
        let rest = eng.com_parse_file(rest, &mut tok).unwrap();
        assert_eq!(token_to_string(&tok), "word");
        let rest = eng.com_parse_file(rest, &mut tok).unwrap();
        assert_eq!(token_to_string(&tok), "}");
        assert!(eng.com_parse_file(rest, &mut tok).is_none());

        // regular word прерывается одиночным символом без его потребления
        let mut tok = [0u8; 64];
        let rest = com_parse_file_impl(b"ab{cd", &mut tok).unwrap();
        assert_eq!(token_to_string(&tok), "ab");
        let _rest = com_parse_file_impl(rest, &mut tok).unwrap();
        assert_eq!(token_to_string(&tok), "{");
    }

    #[test]
    fn c_atof_prefixes() {
        assert_eq!(c_atof("1"), 1.0);
        assert_eq!(c_atof("1.0"), 1.0);
        assert_eq!(c_atof("2.5abc"), 2.5);
        assert_eq!(c_atof("-3e2x"), -300.0);
        assert_eq!(c_atof("abc"), 0.0);
        assert_eq!(c_atof(""), 0.0);
        assert_eq!(c_atof("-inf"), f64::NEG_INFINITY);
        assert_eq!(c_atof(".5"), 0.5);
        assert_eq!(c_atof("1e"), 1.0); // экспонента без цифр не входит в префикс
    }

    #[test]
    fn free_list_consumes_chain() {
        let eng = TestEngine::new(vec![(
            "cfg.res",
            "VERSION 1 DESCRIPTION INFO_OPTIONS { \"a\" { \"d\" { BOOL } { \"0\" } } }",
        )]);
        let (list, count) = load_default_cvars_from_bytes(&eng, "mem.res", eng.files["cfg.res"].as_slice());
        assert_eq!(count, 1);
        CSCR_FreeList(list); // drop всей цепочки, без доступа к полям после
    }
}
