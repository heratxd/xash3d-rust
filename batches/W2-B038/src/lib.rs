//! Порт `xash3d/engine/common/cfgscript.c` (361 строка) — парсер
//! «Valve script»-конфигов (`VERSION 1 / DESCRIPTION … { cvar { … } … }`).
//!
//! Логика перенесена 1-в-1, включая peek-семантику `CSCR_ExpectString`
//! (`skip=false` при несовпадении не двигает курсор) и то, что тело цикла
//! для `LIST` в C пустое (элементы выбрасываются; здесь они дополнительно
//! собираются в `ScrVarDef::list_items`, на executor-семантику не влияет).
//!
//! Зависимости движка вынесены в локальный трейт [`CfgScriptHost`]:
//! чтение файла (`FS_LoadFile`), поиск/создание cvar (`Cvar_FindVar` /
//! `Cvar_Get`), вывод в cfg (`FS_Printf`) и `MsgDev`-лог. Минимальные типы
//! (`CvarInfo`, флаги, `MAX_STRING`, `q_atof`, `q_stricmp`, токенайзер
//! `COM_ParseFile`) помечены `dedup` — это копии из `crtlib.h`/`common.c`,
//! при интеграции подлежат замене общими.

/// dedup: `MAX_STRING` из `common.h:71`.
pub const MAX_STRING: usize = 256;
/// dedup: `CVAR_ARCHIVE = BIT(0)` из `crtlib.h` (`cvar_flags_t`).
pub const CVAR_ARCHIVE: i32 = 1 << 0;
/// dedup: `CVAR_USERINFO = BIT(1)` из `crtlib.h`.
pub const CVAR_USERINFO: i32 = 1 << 1;
/// dedup: `CVAR_SERVERNOTIFY = BIT(2)` из `crtlib.h`.
pub const CVAR_SERVERNOTIFY: i32 = 1 << 2;

/// `cvartype_t` из cfgscript.c (порядок и значения как в C).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(i32)]
pub enum CvarType {
    None = 0,
    Bool = 1,
    Number = 2,
    List = 3,
    String = 4,
}

impl CvarType {
    /// `cvartypes[]` из cfgscript.c, индекс = значение enum.
    pub const NAMES: [&'static str; 5] =
        ["" /* NULL в C */, "BOOL", "NUMBER", "LIST", "STRING"];
    pub fn as_str(self) -> &'static str {
        Self::NAMES[self as usize]
    }
    pub fn from_i32(v: i32) -> Self {
        match v {
            1 => Self::Bool,
            2 => Self::Number,
            3 => Self::List,
            4 => Self::String,
            _ => Self::None,
        }
    }
}

/// dedup: `q_stricmp` — ASCII case-insensitive strcmp (возврат -1/0/1).
pub fn q_stricmp(a: &str, b: &str) -> i32 {
    let mut ai = a.chars().map(|c| c.to_ascii_lowercase());
    let mut bi = b.chars().map(|c| c.to_ascii_lowercase());
    loop {
        match (ai.next(), bi.next()) {
            (None, None) => return 0,
            (None, Some(_)) => return -1,
            (Some(_), None) => return 1,
            (Some(x), Some(y)) => {
                if x != y {
                    return if (x as u32) < (y as u32) { -1 } else { 1 };
                }
            }
        }
    }
}

/// dedup: `Q_atof` (= libc `atof`/`strtod`, `crtlib.h:190-193`) —
/// парсит только числовой префикс, мусор/пустая строка дают 0.0;
/// hex-float `strtod` не воспроизводится.
pub fn q_atof(s: &str) -> f32 {
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() && (b[i] as char).is_ascii_whitespace() {
        i += 1;
    }
    let start = i;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let mut digits = false;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
        digits = true;
    }
    if i < b.len() && b[i] == b'.' {
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
            digits = true;
        }
    }
    if !digits {
        return 0.0;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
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
    s[start..i].parse::<f32>().unwrap_or(0.0)
}

/// Вид заголовка из `CSCR_ParseHeader`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderKind {
    InfoOptions,
    ServerOptions,
}

impl HeaderKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InfoOptions => "INFO_OPTIONS",
            Self::ServerOptions => "SERVER_OPTIONS",
        }
    }
}

/// `scrvardef_t` из cfgscript.c. Поле `fHandled` в C нигде не выставляется
/// и не читается — сохранено для совместимости. `list_items` — добавка
/// поверх C (там токены LIST-просто выбрасываются пустым циклом).
#[derive(Debug, Clone, PartialEq)]
pub struct ScrVarDef {
    pub flags: i32,
    pub name: String,
    pub value: String,
    pub desc: String,
    pub f_min: f32,
    pub f_max: f32,
    pub var_type: CvarType,
    pub f_handled: bool,
    pub list_items: Vec<String>,
}

impl Default for ScrVarDef {
    fn default() -> Self {
        // `scrvardef_t var = { 0 }` в C.
        Self {
            flags: 0,
            name: String::new(),
            value: String::new(),
            desc: String::new(),
            f_min: 0.0,
            f_max: 0.0,
            var_type: CvarType::None,
            f_handled: false,
            list_items: Vec::new(),
        }
    }
}

impl ScrVarDef {
    pub fn is_userinfo(&self) -> bool {
        self.flags & CVAR_USERINFO != 0
    }
}

/// dedup: минимальное подмножество `convar_t` (`crtlib.h`), нужное этому
/// файлу: `flags` и `string` (имя — ключ поиска, не хранится).
#[derive(Debug, Clone, PartialEq)]
pub struct CvarInfo {
    pub flags: i32,
    pub string: String,
}

/// Хост движка: все внешние зависимости cfgscript.c.
/// `read_file` ← `FS_LoadFile`, `find_cvar` ← `Cvar_FindVar`,
/// `cvar_get` ← `Cvar_Get`, `write_text` ← `FS_Printf(cfg, …)`,
/// `msg_error`/`msg_info` ← `MsgDev(D_ERROR/D_INFO, …)`.
pub trait CfgScriptHost {
    fn read_file(&self, filename: &str) -> Option<Vec<u8>>;
    fn find_cvar(&self, name: &str) -> Option<CvarInfo>;
    fn cvar_get(&mut self, name: &str, value: &str, flags: i32, description: &str);
    /// Вывод в gamesettings.cfg (куски формата FS_Printf, как в C).
    fn write_text(&mut self, text: &str);
    fn msg_error(&mut self, _message: &str) {}
    fn msg_info(&mut self, _message: &str) {}
}

/// `parserstate_t` из cfgscript.c. В C `buf` — указатель в текст файла;
/// здесь `text` + `pos` (offset ошибки = `pos`, как `state.buf - start`).
/// Сообщения `MsgDev` внутри парсера копятся в `errors` (порядок и тексты
/// как в C, без завершающего `\n`); top-level функции форвардят их хосту.
#[derive(Debug, Clone)]
pub struct ParserState<'a> {
    pub text: &'a [u8],
    pub pos: usize,
    pub token: String,
    pub filename: String,
    pub header: Option<HeaderKind>,
    pub errors: Vec<String>,
}

fn push_token(out: &mut String, c: char) {
    // В C переполнения буфера нет защиты (token[MAX_STRING] пишется без
    // проверки) — здесь безопасная обрезка до MAX_STRING-1 символов;
    // потребление входа не прерывается.
    if out.chars().count() < MAX_STRING - 1 {
        out.push(c);
    }
}

impl<'a> ParserState<'a> {
    pub fn new(text: &'a [u8], filename: impl Into<String>) -> Self {
        Self {
            text,
            pos: 0,
            token: String::new(),
            filename: filename.into(),
            header: None,
            errors: Vec::new(),
        }
    }

    /// Остаток буфера (`ps->buf`).
    pub fn buf(&self) -> &'a [u8] {
        &self.text[self.pos..]
    }

    /// Текущий offset, аналог `(int)(state.buf - start)` в финишном логе C.
    pub fn offset(&self) -> usize {
        self.pos
    }

    /// dedup: порт `COM_ParseFile` (`common.c:31`) — один токен из `pos`:
    /// whitespace и `//`-комментарии пропускаются, `"…"` (с `\"`) — единым
    /// токеном, `{}()',` — одиночные токены, обычное слово останавливается
    /// на пробеле/`{}/()',`. Возвращает `None` на EOF (в C — `NULL`,
    /// `token[0] = 0`); непод закрытая кавычка даёт остаток как `Some`.
    /// Вход — байты, байт ≥128 маппится как Latin-1 char (cfg — ASCII).
    pub fn next_token(&mut self) -> Option<String> {
        let data = self.text;
        let mut token = String::new();
        if self.pos >= data.len() {
            self.token = token;
            return None;
        }
        // skipwhite + skip // comments
        let mut c: u8;
        loop {
            while self.pos < data.len() && data[self.pos] <= b' ' {
                self.pos += 1;
            }
            if self.pos >= data.len() {
                self.token = token;
                return None;
            }
            c = data[self.pos];
            if c == b'/' && self.pos + 1 < data.len() && data[self.pos + 1] == b'/' {
                while self.pos < data.len() && data[self.pos] != b'\n' {
                    self.pos += 1;
                }
                continue;
            }
            break;
        }
        // quoted string
        if c == b'"' {
            self.pos += 1;
            loop {
                if self.pos >= data.len() {
                    self.token = token.clone();
                    return Some(token);
                }
                let ch = data[self.pos];
                self.pos += 1;
                if ch == b'\\' && self.pos < data.len() && data[self.pos] == b'"' {
                    push_token(&mut token, '"');
                    self.pos += 1;
                    continue;
                }
                if ch == b'"' {
                    self.token = token.clone();
                    return Some(token);
                }
                push_token(&mut token, ch as char);
            }
        }
        // single-character tokens
        if matches!(c, b'{' | b'}' | b')' | b'(' | b'\'' | b',') {
            push_token(&mut token, c as char);
            self.pos += 1;
            self.token = token.clone();
            return Some(token);
        }
        // regular word
        let mut cur = c;
        loop {
            push_token(&mut token, cur as char);
            self.pos += 1;
            cur = if self.pos < data.len() {
                data[self.pos]
            } else {
                0
            };
            if matches!(cur, b'{' | b'}' | b')' | b'(' | b'\'' | b',') {
                break;
            }
            if cur <= 32 {
                break;
            }
        }
        self.token = token.clone();
        Some(token)
    }

    /// `CSCR_ExpectString`: `true` и пропуск, если следующий токен равен
    /// `expect` (case-insensitive). При несовпадении курсор двигается
    /// только если `skip` (peek-семантика — ключевая для всех вызывающих).
    pub fn expect_string(&mut self, expect: &str, skip: bool, error: bool) -> bool {
        let saved = self.pos;
        let parsed = self.next_token();
        if parsed.is_some() && q_stricmp(&self.token, expect) == 0 {
            return true;
        }
        if !skip {
            self.pos = saved;
        }
        if error {
            self.errors.push(format!(
                "Syntax error in {}: got \"{}\" instead of \"{}\"",
                self.filename, self.token, expect
            ));
        }
        false
    }

    /// `CSCR_ParseType`: пробует BOOL/NUMBER/LIST/STRING тем же токеном;
    /// при неудаче — `T_NONE` и `MsgDev(D_ERROR, "Cannot parse …")`.
    pub fn parse_type(&mut self) -> CvarType {
        for i in 1..CvarType::NAMES.len() {
            if self.expect_string(CvarType::NAMES[i], false, false) {
                return CvarType::from_i32(i as i32);
            }
        }
        self.errors.push(format!(
            "Cannot parse {}: Bad type {}",
            self.filename, self.token
        ));
        CvarType::None
    }

    /// `CSCR_ParseSingleCvar`: `name { desc { type … } { default } [SetInfo] }`.
    /// Для `LIST` в C — `while(!Expect…) {}` (элементы теряются); здесь
    /// собираются в `result.list_items`, на EOF цикл принудительно рвётся
    /// (в C там был бы бесконечный цикл на NULL-буфере).
    pub fn parse_single_cvar(&mut self, result: &mut ScrVarDef) -> bool {
        self.next_token();
        result.name = self.token.clone();
        if !self.expect_string("{", false, true) {
            return false;
        }
        self.next_token();
        result.desc = self.token.clone();
        if !self.expect_string("{", false, true) {
            return false;
        }
        result.var_type = self.parse_type();
        match result.var_type {
            CvarType::Bool | CvarType::String => {
                if !self.expect_string("}", false, true) {
                    return false;
                }
            }
            CvarType::Number => {
                self.next_token();
                result.f_min = q_atof(&self.token.clone());
                self.next_token();
                result.f_max = q_atof(&self.token.clone());
                if !self.expect_string("}", false, true) {
                    return false;
                }
            }
            CvarType::List => {
                // C: while(!CSCR_ExpectString(ps,"}",true,false)) {}
                // skip=true => каждый токен потребляется в любом случае,
                // поэтому прямой next_token эквивалентен; None (EOF) —
                // break вместо бесконечного цикла на NULL-буфере C.
                loop {
                    match self.next_token() {
                        None => break,
                        Some(t) if t == "}" => break,
                        Some(t) => result.list_items.push(t),
                    }
                }
            }
            CvarType::None => return false,
        }
        if !self.expect_string("{", false, true) {
            return false;
        }
        self.next_token();
        result.value = self.token.clone();
        if !self.expect_string("}", false, true) {
            return false;
        }
        if self.expect_string("SetInfo", false, false) {
            result.flags |= CVAR_USERINFO;
        }
        if !self.expect_string("}", false, true) {
            return false;
        }
        true
    }

    /// `CSCR_ParseHeader`: `VERSION 1 DESCRIPTION INFO_OPTIONS|SERVER_OPTIONS {`.
    pub fn parse_header(&mut self) -> bool {
        if !self.expect_string("VERSION", false, true) {
            return false;
        }
        self.next_token();
        if q_atof(&self.token.clone()) != 1.0 {
            self.errors.push(format!(
                "File {} has wrong version {}!",
                self.filename, self.token
            ));
            return false;
        }
        if !self.expect_string("DESCRIPTION", false, true) {
            return false;
        }
        self.next_token();
        if q_stricmp(&self.token, "INFO_OPTIONS") == 0 {
            self.header = Some(HeaderKind::InfoOptions);
        } else if q_stricmp(&self.token, "SERVER_OPTIONS") == 0 {
            self.header = Some(HeaderKind::ServerOptions);
        } else {
            self.errors
                .push("DESCRIPTION must be INFO_OPTIONS or SERVER_OPTIONS".to_string());
            return false;
        }
        if !self.expect_string("{", false, true) {
            return false;
        }
        true
    }
}

/// Свободные обёртки под C-имена (методы выше — основной API).
pub fn cscr_expect_string(ps: &mut ParserState<'_>, expect: &str, skip: bool, error: bool) -> bool {
    ps.expect_string(expect, skip, error)
}
pub fn cscr_parse_type(ps: &mut ParserState<'_>) -> CvarType {
    ps.parse_type()
}
pub fn cscr_parse_single_cvar(ps: &mut ParserState<'_>, result: &mut ScrVarDef) -> bool {
    ps.parse_single_cvar(result)
}
pub fn cscr_parse_header(ps: &mut ParserState<'_>) -> bool {
    ps.parse_header()
}

struct CoreOutcome {
    count: i32,
    success: bool,
    errors: Vec<String>,
    offset: usize,
    token: String,
    extra_tokens: bool,
    header: Option<HeaderKind>,
}

/// Событие executor'а: успешный заголовок (C пишет `// declared in …`
/// сразу после него) и каждый успешно распарсенный cvar (в C-порядке,
/// включая частичный результат перед поздней ошибкой).
enum ExecEvent<'x> {
    Header,
    Var(&'x ScrVarDef),
}

/// Общий цикл двух C-функций (`CSCR_WriteGameCVars`/`CSCR_LoadDefaultCVars`
/// у них одинаковы, кроме тела на успешный cvar и заголовка в файл).
fn execute_script<F>(bytes: &[u8], filename: &str, mut on_event: F) -> CoreOutcome
where
    F: FnMut(ExecEvent<'_>),
{
    let mut state = ParserState::new(bytes, filename.to_string());
    let mut count: i32 = 0;
    let mut success = false;
    let mut extra_tokens = false;

    if !state.parse_header() {
        // Как в C: "Failed to\tparse header!\n" (таб — опечатка оригинала).
        state.errors.push("Failed to\tparse header!".to_string());
    } else {
        on_event(ExecEvent::Header);
        while !state.expect_string("}", false, false) {
            let mut var = ScrVarDef::default();
            if state.parse_single_cvar(&mut var) {
                on_event(ExecEvent::Var(&var));
                count += 1;
            } else {
                break;
            }
            if count > 1024 {
                break;
            }
        }
        // Как в C: success взводится по одному лишь отсутствию токенов
        // после цикла — обрезанный на EOF скрипт (parse_single упал, но
        // остаток пуст) помечается success=true при непустых errors.
        if state.next_token().is_some() {
            extra_tokens = true;
            state.errors.push("Got extra tokens!".to_string());
        } else {
            success = true;
        }
    }

    if !success {
        state.errors.push(format!(
            "Parse error in {}, byte {}, token {}",
            filename,
            state.offset(),
            state.token
        ));
    }
    let offset = state.offset();
    let errors = std::mem::take(&mut state.errors);
    CoreOutcome {
        count,
        success,
        errors,
        offset,
        token: state.token,
        extra_tokens,
        header: state.header,
    }
}

/// Результат чистого парсинга без хоста (удобен для тестов/интеграции;
/// executor-функции ниже — прямое повторение C-поведения с хостом).
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptParseResult {
    pub vars: Vec<ScrVarDef>,
    pub count: i32,
    pub success: bool,
    pub header: Option<HeaderKind>,
    pub errors: Vec<String>,
    pub offset: usize,
    pub token: String,
    pub extra_tokens: bool,
}

pub fn parse_script_bytes(bytes: &[u8], filename: &str) -> ScriptParseResult {
    if bytes.is_empty() {
        return ScriptParseResult {
            vars: Vec::new(),
            count: 0,
            success: false,
            header: None,
            errors: Vec::new(),
            offset: 0,
            token: String::new(),
            extra_tokens: false,
        };
    }
    let mut vars: Vec<ScrVarDef> = Vec::new();
    let core = execute_script(bytes, filename, |ev| {
        if let ExecEvent::Var(v) = ev {
            vars.push(v.clone());
        }
    });
    ScriptParseResult {
        count: core.count,
        vars,
        success: core.success,
        header: core.header,
        errors: core.errors,
        offset: core.offset,
        token: core.token,
        extra_tokens: core.extra_tokens,
    }
}

pub fn parse_script(text: &str, filename: &str) -> ScriptParseResult {
    parse_script_bytes(text.as_bytes(), filename)
}

/// `CSCR_WriteGameCVars`: пишет в cfg (`write_text` хоста) строки
/// `// declared in <file>:` и для каждого объявленного cvar, который
/// найден и без `CVAR_SERVERNOTIFY|CVAR_ARCHIVE`, — `set`/`setu`.
/// Возвращает count (включая не-найденные/пропущенные, как в C).
/// Файла нет или он пуст — `0` без логов.
pub fn cscr_write_game_cvars<H>(host: &mut H, scriptfilename: &str) -> i32
where
    H: CfgScriptHost,
{
    let bytes = match host.read_file(scriptfilename) {
        Some(b) if !b.is_empty() => b,
        _ => return 0,
    };
    host.msg_info(&format!("Reading config script file {}", scriptfilename));
    let core = execute_script(&bytes, scriptfilename, |ev| match ev {
        ExecEvent::Header => {
            host.write_text(&format!("// declared in {}:\n", scriptfilename));
        }
        ExecEvent::Var(var) => {
            if let Some(cvar) = host.find_cvar(&var.name) {
                if cvar.flags & (CVAR_SERVERNOTIFY | CVAR_ARCHIVE) == 0 {
                    if var.is_userinfo() {
                        host.write_text(&format!(
                            "// {} ( {} )\nsetu {} \"{}\"\n",
                            var.desc, var.value, var.name, cvar.string
                        ));
                    } else {
                        host.write_text(&format!(
                            "// {} ( {} )\nset {} \"{}\"\n",
                            var.desc, var.value, var.name, cvar.string
                        ));
                    }
                }
            }
        }
    });
    for e in &core.errors {
        host.msg_error(e);
    }
    core.count
}

/// `CSCR_LoadDefaultCVars`: `Cvar_Get(name, value, flags, desc)` на каждый
/// успешно распарсенный cvar. Файла нет или он пуст — `0`.
pub fn cscr_load_default_cvars<H>(host: &mut H, scriptfilename: &str) -> i32
where
    H: CfgScriptHost,
{
    let bytes = match host.read_file(scriptfilename) {
        Some(b) if !b.is_empty() => b,
        _ => return 0,
    };
    host.msg_info(&format!("Reading config script file {}", scriptfilename));
    let core = execute_script(&bytes, scriptfilename, |ev| {
        if let ExecEvent::Var(var) = ev {
            host.cvar_get(&var.name, &var.value, var.flags, &var.desc);
        }
    });
    for e in &core.errors {
        host.msg_error(e);
    }
    core.count
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const SAMPLE: &str = "VERSION 1\n\
DESCRIPTION INFO_OPTIONS\n\
{\n\
cl_showfps\n\
{\n\
\"Show FPS\"\n\
{\n\
BOOL\n\
}\n\
{\n\
0\n\
}\n\
}\n\
volume\n\
{\n\
\"Volume\"\n\
{\n\
NUMBER 0 100\n\
}\n\
{\n\
\"80\"\n\
}\n\
SetInfo\n\
}\n\
mode\n\
{\n\
\"Mode\"\n\
{\n\
LIST low medium high\n\
}\n\
{\n\
low\n\
}\n\
}\n\
player_name\n\
{\n\
\"Player name\"\n\
{\n\
STRING\n\
}\n\
{\n\
\"bob\"\n\
}\n\
}\n\
}\n";

    #[derive(Default)]
    struct MockHost {
        files: HashMap<String, Vec<u8>>,
        cvars: HashMap<String, CvarInfo>,
        got: Vec<(String, String, i32, String)>,
        out: String,
        errors: Vec<String>,
        infos: Vec<String>,
    }
    impl MockHost {
        fn with_sample() -> Self {
            let mut h = MockHost::default();
            h.files
                .insert("test.cfg".to_string(), SAMPLE.as_bytes().to_vec());
            h
        }
    }
    impl CfgScriptHost for MockHost {
        fn read_file(&self, filename: &str) -> Option<Vec<u8>> {
            self.files.get(filename).cloned()
        }
        fn find_cvar(&self, name: &str) -> Option<CvarInfo> {
            self.cvars.get(name).cloned()
        }
        fn cvar_get(&mut self, name: &str, value: &str, flags: i32, description: &str) {
            self.got.push((
                name.to_string(),
                value.to_string(),
                flags,
                description.to_string(),
            ));
        }
        fn write_text(&mut self, text: &str) {
            self.out.push_str(text);
        }
        fn msg_error(&mut self, m: &str) {
            self.errors.push(m.to_string());
        }
        fn msg_info(&mut self, m: &str) {
            self.infos.push(m.to_string());
        }
    }

    // --- чистый парсер ---

    #[test]
    fn parse_all_types_and_setinfo() {
        let r = parse_script(SAMPLE, "test.cfg");
        assert!(r.success, "errors={:?}", r.errors);
        assert_eq!(r.count, 4);
        assert_eq!(r.vars.len(), 4);
        assert_eq!(r.header, Some(HeaderKind::InfoOptions));
        assert!(r.errors.is_empty());

        let v = &r.vars[0];
        assert_eq!(v.name, "cl_showfps");
        assert_eq!(v.desc, "Show FPS");
        assert_eq!(v.var_type, CvarType::Bool);
        assert_eq!(v.value, "0");
        assert_eq!(v.flags, 0);

        let v = &r.vars[1];
        assert_eq!(v.name, "volume");
        assert_eq!(v.var_type, CvarType::Number);
        assert_eq!(v.f_min, 0.0);
        assert_eq!(v.f_max, 100.0);
        assert_eq!(v.value, "80");
        assert!(v.is_userinfo());
        assert_eq!(v.flags & CVAR_USERINFO, CVAR_USERINFO);

        let v = &r.vars[2];
        assert_eq!(v.name, "mode");
        assert_eq!(v.var_type, CvarType::List);
        assert_eq!(v.list_items, vec!["low", "medium", "high"]);
        assert_eq!(v.value, "low");

        let v = &r.vars[3];
        assert_eq!(v.name, "player_name");
        assert_eq!(v.var_type, CvarType::String);
        assert_eq!(v.value, "bob");
    }

    #[test]
    fn header_case_insensitive_server_options() {
        let txt = SAMPLE
            .replace("VERSION", "version")
            .replace("DESCRIPTION INFO_OPTIONS", "description server_options");
        let r = parse_script(&txt, "s.cfg");
        assert!(r.success, "{:?}", r.errors);
        assert_eq!(r.header, Some(HeaderKind::ServerOptions));
        assert_eq!(r.count, 4);
    }

    #[test]
    fn bad_version_and_bad_description_fail() {
        let r = parse_script(&SAMPLE.replace("VERSION 1", "VERSION 2"), "s.cfg");
        assert!(!r.success);
        assert_eq!(r.count, 0);
        assert!(r.vars.is_empty());
        assert!(r.errors.iter().any(|e| e.contains("wrong version 2")));

        let r = parse_script(&SAMPLE.replace("INFO_OPTIONS", "WHATEVER"), "s.cfg");
        assert!(!r.success);
        assert_eq!(r.count, 0);
        assert!(r
            .errors
            .iter()
            .any(|e| e.contains("DESCRIPTION must be INFO_OPTIONS or SERVER_OPTIONS")));
    }

    #[test]
    fn bad_type_fails_single_cvar() {
        let mut ps = ParserState::new(b"mycvar { \"Desc\" { WIDGET } { 1 } }", "x.cfg");
        let mut var = ScrVarDef::default();
        assert!(!ps.parse_single_cvar(&mut var));
        assert_eq!(var.var_type, CvarType::None);
        assert!(ps.errors.iter().any(|e| e.contains("Bad type WIDGET")));
    }

    #[test]
    fn extra_tokens_after_final_brace() {
        let txt = format!("{}trailing\n", SAMPLE);
        let r = parse_script(&txt, "s.cfg");
        assert!(!r.success);
        assert!(r.extra_tokens);
        assert_eq!(r.count, 4); // cvar'ы уже распарсены — как в C
        assert!(r.errors.iter().any(|e| e.contains("Got extra tokens!")));
        assert!(r.errors.iter().any(|e| e.contains("Parse error in s.cfg")));
    }

    #[test]
    fn truncated_cvar_partial_count() {
        // второй cvar обрезан посреди NUMBER-блока. C-квок: parse_single
        // падает, но остаток на EOF пуст => success=true (см. execute_script);
        // контроль — count=1 и непустые errors.
        let txt = "VERSION 1 DESCRIPTION INFO_OPTIONS {\n\
a { \"A\" { BOOL } { 1 } }\n\
b { \"B\" { NUMBER 0 ";
        let r = parse_script(txt, "s.cfg");
        assert_eq!(r.count, 1);
        assert_eq!(r.vars.len(), 1);
        assert_eq!(r.vars[0].name, "a");
        assert!(!r.errors.is_empty(), "errors пусты: {:?}", r.errors);
        assert!(r.success); // faithful C behaviour на EOF-обрыве
    }

    #[test]
    fn unterminated_list_does_not_hang() {
        // В C этот вход — бесконечный цикл (ExpectString на NULL-буфере);
        // здесь EOF-break, дальше обычный провал expect "{". Наш
        // success=true — тот же C-квок на пустом остатке, count=0.
        let txt = "VERSION 1 DESCRIPTION INFO_OPTIONS {\n\
m { \"M\" { LIST a b c";
        let r = parse_script(txt, "s.cfg");
        assert_eq!(r.count, 0);
        assert!(r.vars.is_empty());
        assert!(!r.errors.is_empty());
    }

    // --- токенайзер (COM_ParseFile) ---

    #[test]
    fn tokenizer_quotes_comments_delimiters() {
        let mut ps = ParserState::new(
            b"  // comment line\n\"hello world\" abc{def}'x', \"say \\\"hi\\\"\" end",
            "t.cfg",
        );
        assert_eq!(ps.next_token().as_deref(), Some("hello world"));
        assert_eq!(ps.next_token().as_deref(), Some("abc"));
        assert_eq!(ps.next_token().as_deref(), Some("{"));
        assert_eq!(ps.next_token().as_deref(), Some("def"));
        assert_eq!(ps.next_token().as_deref(), Some("}"));
        assert_eq!(ps.next_token().as_deref(), Some("'"));
        assert_eq!(ps.next_token().as_deref(), Some("x"));
        assert_eq!(ps.next_token().as_deref(), Some("'"));
        assert_eq!(ps.next_token().as_deref(), Some(","));
        assert_eq!(ps.next_token().as_deref(), Some("say \"hi\""));
        assert_eq!(ps.next_token().as_deref(), Some("end"));
        assert_eq!(ps.next_token(), None);
        assert_eq!(ps.token, "");
    }

    #[test]
    fn tokenizer_unterminated_quote_at_eof() {
        let mut ps = ParserState::new(b"\"abc", "t.cfg");
        assert_eq!(ps.next_token().as_deref(), Some("abc"));
        assert_eq!(ps.next_token(), None);
    }

    #[test]
    fn expect_string_peek_semantics() {
        let mut ps = ParserState::new(b"  hello world", "t.cfg");
        // skip=false, mismatch: курсор не сдвинулся
        assert!(!ps.expect_string("world", false, false));
        assert_eq!(ps.offset(), 0);
        assert_eq!(ps.token, "hello");
        // тот же токен читается снова
        assert!(ps.expect_string("HELLO", false, false)); // case-insensitive
        assert!(ps.offset() > 0);
        // skip=true при несовпадении двигает
        assert!(!ps.expect_string("nope", true, false));
        assert_eq!(ps.next_token(), None);
    }

    #[test]
    fn long_token_truncated_to_max_string_minus_one() {
        let long = "a".repeat(300);
        let txt = format!(
            "VERSION 1 DESCRIPTION INFO_OPTIONS {{ {} {{ \"D\" {{ BOOL }} {{ 1 }} }} }}",
            long
        );
        let r = parse_script(&txt, "s.cfg");
        assert!(r.success, "{:?}", r.errors);
        assert_eq!(r.vars[0].name.len(), MAX_STRING - 1);
    }

    #[test]
    fn q_atof_prefix_semantics() {
        assert_eq!(q_atof("1"), 1.0);
        assert_eq!(q_atof("1abc"), 1.0);
        assert_eq!(q_atof(""), 0.0);
        assert_eq!(q_atof("abc"), 0.0);
        assert_eq!(q_atof("-2.5e2rest"), -250.0);
        assert_eq!(q_atof("  .5x"), 0.5);
        assert_eq!(q_atof("1e"), 1.0);
        assert_eq!(q_atof("."), 0.0);
    }

    #[test]
    fn count_cap_over_1024() {
        let mut txt = String::from("VERSION 1 DESCRIPTION INFO_OPTIONS {\n");
        for i in 0..1030 {
            txt.push_str(&format!("c{} {{ \"D\" {{ BOOL }} {{ 1 }} }}\n", i));
        }
        txt.push_str("}\n");
        let r = parse_script(&txt, "big.cfg");
        assert_eq!(r.count, 1025); // count++ потом if(count>1024) break — как в C
        assert!(!r.success);
        assert!(r.extra_tokens);
    }

    // --- executor через хост ---

    #[test]
    fn load_default_cvars_calls_cvar_get() {
        let mut host = MockHost::with_sample();
        let n = cscr_load_default_cvars(&mut host, "test.cfg");
        assert_eq!(n, 4);
        assert_eq!(host.got.len(), 4);
        assert_eq!(host.got[0].0, "cl_showfps");
        assert_eq!(host.got[0].1, "0");
        assert_eq!(host.got[0].3, "Show FPS");
        assert_eq!(host.got[1].0, "volume");
        assert_eq!(host.got[1].2 & CVAR_USERINFO, CVAR_USERINFO);
        assert!(host.errors.is_empty());
        assert!(host
            .infos
            .iter()
            .any(|m| m.contains("Reading config script file test.cfg")));
    }

    #[test]
    fn load_default_missing_and_empty_file() {
        let mut host = MockHost::default();
        assert_eq!(cscr_load_default_cvars(&mut host, "nope.cfg"), 0);
        host.files.insert("empty.cfg".to_string(), Vec::new());
        assert_eq!(cscr_load_default_cvars(&mut host, "empty.cfg"), 0);
        assert!(host.got.is_empty());
        assert!(host.infos.is_empty()); // в C return 0 до MsgDev("Reading…")
    }

    #[test]
    fn write_game_cvars_output_and_filtering() {
        let mut host = MockHost::with_sample();
        host.cvars.insert(
            "cl_showfps".to_string(),
            CvarInfo {
                flags: 0,
                string: "1".to_string(),
            },
        );
        host.cvars.insert(
            "volume".to_string(),
            CvarInfo {
                flags: 0,
                string: "55".to_string(),
            },
        );
        // archive → пропускается в выводе, но считается в count
        host.cvars.insert(
            "mode".to_string(),
            CvarInfo {
                flags: CVAR_ARCHIVE,
                string: "high".to_string(),
            },
        );
        // player_name не найден → пропускается, считается
        let n = cscr_write_game_cvars(&mut host, "test.cfg");
        assert_eq!(n, 4);
        assert!(
            host.out.starts_with("// declared in test.cfg:\n"),
            "out={:?}",
            host.out
        );
        assert!(
            host.out
                .contains("// Show FPS ( 0 )\nset cl_showfps \"1\"\n"),
            "out={:?}",
            host.out
        );
        assert!(
            host.out.contains("// Volume ( 80 )\nsetu volume \"55\"\n"),
            "out={:?}",
            host.out
        );
        assert!(!host.out.contains("mode"));
        assert!(!host.out.contains("player_name"));
        assert!(host.errors.is_empty());
    }

    #[test]
    fn write_game_cvars_servernotify_filtered_setinfo_existing() {
        let mut host = MockHost::with_sample();
        host.cvars.insert(
            "volume".to_string(),
            CvarInfo {
                flags: CVAR_SERVERNOTIFY,
                string: "9".to_string(),
            },
        );
        let n = cscr_write_game_cvars(&mut host, "test.cfg");
        assert_eq!(n, 4);
        assert!(!host.out.contains("volume"));
    }

    #[test]
    fn write_game_cvars_missing_file_zero() {
        let mut host = MockHost::default();
        assert_eq!(cscr_write_game_cvars(&mut host, "absent.cfg"), 0);
        assert!(host.out.is_empty());
    }

    #[test]
    fn cvartype_names_and_values() {
        assert_eq!(CvarType::None as i32, 0);
        assert_eq!(CvarType::Bool.as_str(), "BOOL");
        assert_eq!(CvarType::Number.as_str(), "NUMBER");
        assert_eq!(CvarType::List.as_str(), "LIST");
        assert_eq!(CvarType::String.as_str(), "STRING");
        assert_eq!(CvarType::from_i32(99), CvarType::None);
        assert_eq!(CVAR_ARCHIVE, 1);
        assert_eq!(CVAR_USERINFO, 2);
        assert_eq!(CVAR_SERVERNOTIFY, 4);
    }
}
