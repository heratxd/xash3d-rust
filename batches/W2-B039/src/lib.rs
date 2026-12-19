//! Порт `xash3d/engine/common/cmd.c` (1382 строки) — ядро командной системы
//! Xash3D: токенизация (`Cmd_TokenizeString` поверх `COM_ParseFile` из
//! `common.c`), регистрация/диспетчер команд, алиасы, командный буфер
//! (`Cbuf_*`), построчный `Cbuf_Execute`, встроенные скриптовые команды
//! (`echo/wait/alias/unalias/if/else/cmdlist/apropos/stuffcmds/testfilter/cmd`)
//! и `$cvar`-подстановка с `:`-условиями при включённом `cmd_scripting`.
//!
//! Состояние C-глобал (`cmd_functions`, `cmd_alias`, `cmd_text`, `cmd_argv`,
//! `cmd_args`, `cmd_source`, `cmd_cond/cmd_condlevel`, `cmd_wait`,
//! `maxcmdnamelen`) живёт в [`CmdSystem`]. `thread_local!`-обёртка
//! [`with_global`] / `global_*` зеркалит эти глобалы для нетest-кода.
//!
//! Зависимости C вне файла — за локальными трейтами:
//! - cvar-ы (`Cvar_FindVar` case-insensitive, `Cvar_VariableString`,
//!   `Cvar_VariableInteger`, `Cvar_Command`, `cmd_scripting->integer`,
//!   список для `apropos`) — [`CvarHost`] (+ готовая [`MemoryCvars`]);
//! - хост (`host.argv/argc/stuffcmdsrun`, `Host_IsDedicated`, `cls.state`,
//!   `cls.demoplayback`, `cl.refdef.paused`) — поля `CmdSystem`
//!   (`host_argv`, `stuffcmds_run`, `dedicated`, `client_connected`,
//!   `demo_playback`, `client_paused`), форвард пишется в `forwarded`;
//! - `Msg/MsgDev/Sys_Print` — `output`/`warnings` (Vec<String>);
//! - `matchpattern_with_separator` (filesystem.c) — локальная копия ниже;
//! - `COM_ParseFile` (common.c, вне cmd.c) — локальная копия ниже.

#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

use std::cell::RefCell;
use std::rc::Rc;

// ---- constants (common.h / cdll_int.h / crtlib.h) ----

pub const MAX_CMD_BUFFER: usize = 32768;
pub const MAX_CMD_LINE: usize = 1024;
pub const MAX_CMD_TOKENS: usize = 80;
pub const MAX_ALIAS_NAME: usize = 32;

pub const CMD_EXTDLL: i32 = 1 << 0; // BIT(0), added by game.dll
pub const CMD_CLIENTDLL: i32 = 1 << 1; // BIT(1), added by client.dll
pub const CMD_LOCALONLY: i32 = 1 << 2; // BIT(2), only from local buffers

pub const CVAR_EXTDLL: i32 = 1 << 3;
pub const CVAR_INIT: i32 = 1 << 14;
pub const CVAR_LOCALONLY: i32 = 1 << 20;

/// C: `typedef enum { src_client, src_command, src_server } cmd_source_t;`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum CmdSource {
    Client = 0,
    Command = 1,
    Server = 2,
}
pub use CmdSource as cmd_source_t;
pub const src_client: CmdSource = CmdSource::Client;
pub const src_command: CmdSource = CmdSource::Command;
pub use CmdSource::Server as src_server;

// ---- helpers mirroring crtlib semantics ----

fn eq_icase(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}
fn byte_at(s: &str, i: usize) -> u8 {
    s.as_bytes().get(i).copied().unwrap_or(0)
}
fn starts_with_set3(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 3 && b[..3].eq_ignore_ascii_case(b"set")
}

/// C `Q_atof`: strtod-подобный префиксный парс, мусор -> 0.
pub fn q_atof(s: &str) -> f64 {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && b[i] <= b' ' {
        i += 1;
    }
    let start = i;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let mut any = false;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
        any = true;
    }
    if i < b.len() && b[i] == b'.' {
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
            any = true;
        }
    }
    if !any {
        return 0.0;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
            j += 1;
        }
        let mut exp_any = false;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
            exp_any = true;
        }
        if exp_any {
            i = j;
        }
    }
    s[start..i].parse::<f64>().unwrap_or(0.0)
}

/// C `Q_atoi`: префиксное целое.
pub fn q_atoi(s: &str) -> i32 {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && b[i] <= b' ' {
        i += 1;
    }
    let start = i;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let digits_start = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if i == digits_start {
        return 0;
    }
    s[start..i].parse::<i64>().unwrap_or(0).clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

// ---- COM_ParseFile (common.c) ----

fn is_single_char_token(c: u8) -> bool {
    matches!(c, b'{' | b'}' | b')' | b'(' | b'\'' | b',')
}

/// Порт `COM_ParseFile(char*, char*)` по байтам: возвращает (токен, новую
/// позицию) или `None` на EOF. Кавычки: только `\"` — эскейп, `\\` — нет;
/// `{ } ) ( ' ,` — одиночные токены и режут регулярное слово.
pub fn com_parse_file(data: &[u8], mut pos: usize) -> Option<(Vec<u8>, usize)> {
    let mut token: Vec<u8> = Vec::new();
    // skipwhite + skip // comments
    loop {
        loop {
            let c = data.get(pos).copied().unwrap_or(0);
            if c <= b' ' {
                if c == 0 {
                    return None;
                }
                pos += 1;
            } else {
                break;
            }
        }
        let c = data.get(pos).copied().unwrap_or(0);
        if c == b'/' && data.get(pos + 1) == Some(&b'/') {
            while pos < data.len() && data[pos] != b'\n' {
                pos += 1;
            }
            continue; // goto skipwhite
        }
        break;
    }
    let c = data[pos];
    if c == b'"' {
        pos += 1;
        loop {
            let ch = match data.get(pos) {
                Some(&v) => v,
                None => return Some((token, pos)),
            };
            pos += 1;
            if ch == b'\\' && data.get(pos) == Some(&b'"') {
                token.push(b'"');
                pos += 1;
                continue;
            }
            if ch == b'"' {
                return Some((token, pos));
            }
            token.push(ch);
        }
    }
    if is_single_char_token(c) {
        token.push(c);
        return Some((token, pos + 1));
    }
    // regular word: run of bytes > ' ' stopping before single-char tokens
    // (эквивалентно do/while в C).
    while pos < data.len() {
        let ch = data[pos];
        if ch <= b' ' || is_single_char_token(ch) {
            break;
        }
        token.push(ch);
        pos += 1;
    }
    Some((token, pos))
}

// ---- matchpattern_with_separator (filesystem.c) ----

/// Локальная копия `matchpattern_with_separator` (`*`/`?`, разделители,
/// `wildcard_least_one`).
pub fn matchpattern_with_separator(
    inp: &str,
    pattern: &str,
    caseinsensitive: bool,
    separators: &str,
    wildcard_least_one: bool,
) -> bool {
    fn inner(
        mut inp: &[u8],
        mut pat: &[u8],
        ci: bool,
        seps: &[u8],
        least_one: bool,
    ) -> bool {
        while !pat.is_empty() {
            match pat[0] {
                b'?' => {
                    if inp.is_empty() || seps.contains(&inp[0]) {
                        return false;
                    }
                    inp = &inp[1..];
                    pat = &pat[1..];
                }
                b'*' => {
                    if least_one {
                        if inp.is_empty() || seps.contains(&inp[0]) {
                            return false;
                        }
                        inp = &inp[1..];
                    }
                    pat = &pat[1..];
                    while !inp.is_empty() {
                        if seps.contains(&inp[0]) {
                            break;
                        }
                        if inner(inp, pat, ci, seps, least_one) {
                            return true;
                        }
                        inp = &inp[1..];
                    }
                    // C: break из switch, цикл while(*pattern) продолжается
                    // с текущими inp/pattern.
                }
                _ => {
                    if inp.is_empty() {
                        return false;
                    }
                    let (c1, c2) = (inp[0], pat[0]);
                    let eq = if ci {
                        c1.eq_ignore_ascii_case(&c2)
                    } else {
                        c1 == c2
                    };
                    if !eq {
                        return false;
                    }
                    inp = &inp[1..];
                    pat = &pat[1..];
                }
            }
        }
        inp.is_empty()
    }
    inner(
        inp.as_bytes(),
        pattern.as_bytes(),
        caseinsensitive,
        separators.as_bytes(),
        wildcard_least_one,
    )
}

// ---- tokenize (Cmd_TokenizeString) ----

/// Чистая форма `Cmd_TokenizeString`: (argv, args). `args` — остаток исходной
/// строки от начала 2-го токена (C-указатель `cmd_args`), "" если токенов < 2.
/// Перевод строки в начале чтения токена рвёт разбор, но `args` в C тянется
/// до конца переданной строки — здесь так же.
pub fn tokenize_string_bytes(data: &[u8]) -> (Vec<String>, String) {
    let mut argv: Vec<String> = Vec::new();
    let mut args = String::new();
    let mut pos = 0usize;
    loop {
        while pos < data.len()
            && data[pos] <= b' '
            && data[pos] != b'\r'
            && data[pos] != b'\n'
        {
            pos += 1;
        }
        if pos < data.len() && (data[pos] == b'\n' || data[pos] == b'\r') {
            // C: ++text (+ ещё раз для \r\n), затем break — позиция дальше не нужна
            break;
        }
        if pos >= data.len() {
            return (argv, args);
        }
        if argv.len() == 1 {
            args = String::from_utf8_lossy(&data[pos..]).into_owned();
        }
        match com_parse_file(data, pos) {
            Some((tok, next)) => {
                pos = next;
                if argv.len() < MAX_CMD_TOKENS {
                    argv.push(String::from_utf8_lossy(&tok).into_owned());
                }
            }
            None => return (argv, args),
        }
    }
    (argv, args)
}

pub fn tokenize_string(text: &str) -> (Vec<String>, String) {
    tokenize_string_bytes(text.as_bytes())
}

// ---- cvar host ----

#[derive(Debug, Clone, PartialEq)]
pub struct CvarInfo {
    pub name: String,
    pub string: String,
    pub flags: i32,
    pub reset_string: Option<String>,
    pub description: Option<String>,
}

impl CvarInfo {
    pub fn new(name: &str, string: &str, flags: i32) -> Self {
        CvarInfo {
            name: name.to_string(),
            string: string.to_string(),
            flags,
            reset_string: None,
            description: None,
        }
    }
    pub fn integer(&self) -> i32 {
        q_atoi(&self.string)
    }
}

pub trait CvarHost {
    /// C `Cvar_FindVar` — case-insensitive.
    fn find_var(&self, name: &str) -> Option<CvarInfo>;
    fn variable_string(&self, name: &str) -> String {
        self.find_var(name).map(|v| v.string).unwrap_or_default()
    }
    fn variable_integer(&self, name: &str) -> i32 {
        self.find_var(name).map(|v| v.integer()).unwrap_or(0)
    }
    /// C: `cmd_scripting && cmd_scripting->integer`.
    fn scripting_enabled(&self) -> bool {
        self.find_var("cmd_scripting")
            .map(|v| v.integer() != 0)
            .unwrap_or(false)
    }
    /// C `Cvar_Command(NULL)`: true, если argv[0] — cvar и он обработан
    /// (печать при argc==1, присвоение argv[1] иначе; печать host-log — его дело).
    fn command(&mut self, argv: &[String], args: &str) -> bool {
        let _ = (argv, args);
        false
    }
    fn vars(&self) -> Vec<CvarInfo> {
        Vec::new()
    }
}

struct NullCvarHost;
impl CvarHost for NullCvarHost {
    fn find_var(&self, _name: &str) -> Option<CvarInfo> {
        None
    }
}

/// In-memory cvar-хост: `Cvar_Command` как в cvar.c (argc==1 — лог печати,
/// иначе `string = argv[1]`).
#[derive(Clone)]
pub struct MemoryCvars {
    inner: Rc<RefCell<MemoryInner>>,
}
struct MemoryInner {
    vars: Vec<CvarInfo>,
    log: Vec<String>,
}
impl MemoryCvars {
    pub fn new() -> Self {
        MemoryCvars {
            inner: Rc::new(RefCell::new(MemoryInner {
                vars: Vec::new(),
                log: Vec::new(),
            })),
        }
    }
    pub fn add(&self, name: &str, string: &str, flags: i32) -> CvarInfo {
        let v = CvarInfo::new(name, string, flags);
        self.inner.borrow_mut().vars.push(v.clone());
        v
    }
    pub fn add_full(&self, v: CvarInfo) {
        self.inner.borrow_mut().vars.push(v);
    }
    pub fn get(&self, name: &str) -> Option<CvarInfo> {
        self.inner
            .borrow()
            .vars
            .iter()
            .find(|v| eq_icase(&v.name, name))
            .cloned()
    }
    pub fn log(&self) -> Vec<String> {
        self.inner.borrow().log.clone()
    }
    pub fn set_string(&self, name: &str, value: &str) {
        let mut g = self.inner.borrow_mut();
        if let Some(v) = g.vars.iter_mut().find(|v| eq_icase(&v.name, name)) {
            v.string = value.to_string();
        }
    }
}
impl Default for MemoryCvars {
    fn default() -> Self {
        Self::new()
    }
}
impl CvarHost for MemoryCvars {
    fn find_var(&self, name: &str) -> Option<CvarInfo> {
        self.get(name)
    }
    fn vars(&self) -> Vec<CvarInfo> {
        self.inner.borrow().vars.clone()
    }
    fn command(&mut self, argv: &[String], _args: &str) -> bool {
        if argv.is_empty() {
            return false;
        }
        let mut g = self.inner.borrow_mut();
        let idx = match g.vars.iter().position(|v| eq_icase(&v.name, &argv[0])) {
            Some(i) => i,
            None => return false,
        };
        if argv.len() == 1 {
            let v = &g.vars[idx];
            let msg = if v.flags & (CVAR_INIT | CVAR_EXTDLL) != 0 {
                format!("{}: {}\n", v.name, v.string)
            } else {
                format!(
                    "{}: {} ( ^3{}^7 )\n",
                    v.name,
                    v.string,
                    v.reset_string.as_deref().unwrap_or("")
                )
            };
            g.log.push(msg);
        } else {
            g.vars[idx].string = argv[1].clone();
        }
        true
    }
}

// ---- command / alias records ----

#[derive(Debug, Clone, PartialEq)]
pub struct CommandInfo {
    pub name: String,
    pub desc: String,
    pub flags: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AliasInfo {
    pub name: String,
    pub value: String,
}

/// Запись для `Cmd_LookupCmds`: у команд `value` пуст (в C туда кастится
/// указатель функции), у алиасов — значение алиаса; `third` — desc либо
/// переданный буфер (как в C).
#[derive(Debug, Clone, PartialEq)]
pub struct CmdLookup {
    pub name: String,
    pub value: String,
    pub third: String,
    pub is_alias: bool,
}

pub type CommandFn = Box<dyn FnMut(&mut CmdSystem)>;

struct Command {
    name: String,
    desc: String,
    flags: i32,
    function: Option<CommandFn>,
}

// ---- CmdSystem ----

pub struct CmdSystem {
    commands: Vec<Command>, // sorted by strcmp(name)
    aliases: Vec<AliasInfo>, // sorted by strcmp(name)
    buffer: Vec<u8>,        // cmd_text.data[..cursize]
    maxsize: usize,
    cmd_wait: bool,
    argv: Vec<String>,
    args: String,
    cmd_source: CmdSource,
    cmd_cond: u64,
    cmd_condlevel: i32,
    maxcmdnamelen: usize,
    filter_alias_depth: usize, // C static в Cbuf_AddFilterText
    cvar_host: Box<dyn CvarHost>,

    // host / client поля (в C — host.*, cls.*, cl.refdef)
    pub stuffcmds_run: bool,
    pub host_argv: Vec<String>,
    pub dedicated: bool,
    pub client_connected: bool,
    pub demo_playback: bool,
    pub client_paused: bool,

    output: Vec<String>,   // Msg + Sys_Print
    warnings: Vec<String>, // MsgDev
    forwarded: Vec<String>, // Cmd_ForwardToServer результат
}

fn cond_bit(level: i32) -> u64 {
    if (0..64).contains(&level) {
        1u64 << level
    } else {
        0
    }
}

impl Default for CmdSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl CmdSystem {
    /// Пустая система (без встроенных команд), буфер как после `Cbuf_Init`.
    pub fn new() -> Self {
        CmdSystem {
            commands: Vec::new(),
            aliases: Vec::new(),
            buffer: Vec::new(),
            maxsize: MAX_CMD_BUFFER,
            cmd_wait: false,
            argv: Vec::new(),
            args: String::new(),
            cmd_source: CmdSource::Client,
            cmd_cond: 0,
            cmd_condlevel: 0,
            maxcmdnamelen: 0,
            filter_alias_depth: 0,
            cvar_host: Box::new(NullCvarHost),
            stuffcmds_run: false,
            host_argv: Vec::new(),
            dedicated: false,
            client_connected: false,
            demo_playback: false,
            client_paused: false,
            output: Vec::new(),
            warnings: Vec::new(),
            forwarded: Vec::new(),
        }
    }

    pub fn set_cvar_host<H: CvarHost + 'static>(&mut self, host: H) {
        self.cvar_host = Box::new(host);
    }
    pub fn set_memory_cvars(&mut self, host: MemoryCvars) {
        self.cvar_host = Box::new(host);
    }

    // ---- вывод ----
    pub fn msg(&mut self, s: impl Into<String>) {
        self.output.push(s.into());
    }
    pub fn msg_dev(&mut self, s: impl Into<String>) {
        self.warnings.push(s.into());
    }
    pub fn output(&self) -> &[String] {
        &self.output
    }
    pub fn output_text(&self) -> String {
        self.output.concat()
    }
    pub fn clear_output(&mut self) {
        self.output.clear();
    }
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }
    pub fn forwarded(&self) -> &[String] {
        &self.forwarded
    }

    // ---- доступы к текущему разбору ----
    pub fn argc(&self) -> usize {
        self.argv.len()
    }
    pub fn argv(&self, arg: usize) -> &str {
        self.argv.get(arg).map(|s| s.as_str()).unwrap_or("")
    }
    pub fn argv_list(&self) -> Vec<String> {
        self.argv.clone()
    }
    pub fn args(&self) -> &str {
        &self.args
    }
    pub fn source(&self) -> CmdSource {
        self.cmd_source
    }
    pub fn cond(&self) -> u64 {
        self.cmd_cond
    }
    pub fn condlevel(&self) -> i32 {
        self.cmd_condlevel
    }
    pub fn maxcmdnamelen(&self) -> usize {
        self.maxcmdnamelen
    }
    pub fn wait_flag(&self) -> bool {
        self.cmd_wait
    }

    // ---- Cbuf_* ----
    pub fn cbuf_init(&mut self) {
        self.buffer.clear();
        self.maxsize = MAX_CMD_BUFFER;
    }
    pub fn cbuf_clear(&mut self) {
        self.buffer.clear();
    }
    pub fn buffer_len(&self) -> usize {
        self.buffer.len()
    }
    pub fn buffer_text(&self) -> String {
        String::from_utf8_lossy(&self.buffer).into_owned()
    }
    pub fn buffer_maxsize(&self) -> usize {
        self.maxsize
    }

    pub fn cbuf_add_text(&mut self, text: &str) {
        let l = text.len();
        if self.buffer.len() + l >= self.maxsize {
            self.msg_dev("Cbuf_AddText: overflow\n");
        } else {
            self.buffer.extend_from_slice(text.as_bytes());
        }
    }

    pub fn cbuf_insert_text(&mut self, text: &str) {
        let l = text.len();
        if self.buffer.len() + l >= self.maxsize {
            self.msg_dev("Cbuf_InsertText: overflow\n");
        } else {
            let bytes = text.as_bytes().to_vec();
            self.buffer.splice(0..0, bytes);
        }
    }

    /// Порт `Cbuf_AddFilterText`: режет localonly-команды/cvar-ы,
    /// алиасы раскрывает рекурсивно (глубина < 3), `set ...` смотрит
    /// следующий токен.
    pub fn cbuf_add_filter_text(&mut self, text: &str) {
        if self.filter_alias_depth >= 3 {
            self.msg_dev("AddFilterText(alias, recursion)\n");
            return;
        }
        let bytes = text.as_bytes().to_vec();
        let mut quotes = false;
        let mut line: Vec<u8> = Vec::new();
        for &ch in &bytes {
            if line.len() >= MAX_CMD_LINE - 2 {
                self.msg_dev("Cbuf_AddFilterText: overflow!\n");
                return;
            }
            if ch == b'"' {
                quotes = !quotes;
            }
            if (ch == b';' || ch == b'\n') && !quotes {
                if !line.is_empty() {
                    let mut line_str = String::from_utf8_lossy(&line).into_owned();
                    line_str.push('\n');
                    self.tokenize_string(&line_str);
                    let arg = if starts_with_set3(self.argv(0)) { 1 } else { 0 };
                    let target = self.argv(arg).to_string();
                    let alias_val = self
                        .aliases
                        .iter()
                        .find(|a| eq_icase(&a.name, &target))
                        .map(|a| a.value.clone());
                    let cmd_flags = self
                        .commands
                        .iter()
                        .find(|c| eq_icase(&c.name, &target) && c.function.is_some())
                        .map(|c| c.flags);
                    let cvar_flags =
                        self.cvar_host.find_var(&target).map(|v| v.flags);
                    if let Some(val) = alias_val {
                        self.msg_dev(format!(
                            "AddFilterText(alias): {} => {}",
                            target, val
                        ));
                        self.filter_alias_depth += 1;
                        self.cbuf_add_filter_text(&val.clone());
                        self.filter_alias_depth -= 1;
                    } else if let Some(flags) = cmd_flags {
                        if flags & CMD_LOCALONLY == 0 {
                            self.msg_dev(format!(
                                "AddFilterText(cmd, allowed): {}",
                                line_str
                            ));
                            self.cbuf_add_text(&line_str.clone());
                        } else {
                            self.msg_dev(format!(
                                "AddFilterText(cmd, restricted): {}",
                                line_str
                            ));
                        }
                    } else if let Some(flags) = cvar_flags {
                        if flags & CVAR_LOCALONLY == 0 {
                            self.msg_dev(format!(
                                "AddFilterText(cvar, allowed): {}",
                                line_str
                            ));
                            self.cbuf_add_text(&line_str.clone());
                        } else {
                            self.msg_dev(format!(
                                "AddFilterText(cvar, restricted): {}",
                                line_str
                            ));
                        }
                    } else {
                        self.msg_dev(format!(
                            "AddFilterText(forwards, allowed): {}",
                            line_str
                        ));
                        self.cbuf_add_text(&line_str.clone());
                    }
                }
                line.clear();
            } else {
                line.push(ch);
            }
        }
    }

    /// Порт `Cbuf_Execute`: построчно (кавычки, `//`-комментарии,
    /// `;`/`\n`/`\r`), overlong-строки игнорируются, `wait` останавливает.
    pub fn cbuf_execute(&mut self) {
        while !self.buffer.is_empty() {
            let cursize = self.buffer.len();
            let mut quotes = false;
            let mut comment: Option<usize> = None;
            let mut i = 0usize;
            while i < cursize {
                if comment.is_none() {
                    if self.buffer[i] == b'"' {
                        quotes = !quotes;
                    }
                    if quotes {
                        if i < cursize - 1
                            && self.buffer[i] == b'\\'
                            && (self.buffer[i + 1] == b'"' || self.buffer[i + 1] == b'\\')
                        {
                            i += 1; // escaped char: loop increment below skips it too
                        }
                    } else {
                        if self.buffer[i] == b'/'
                            && self.buffer.get(i + 1) == Some(&b'/')
                            && (i == 0 || self.buffer[i - 1] <= b' ')
                        {
                            comment = Some(i);
                        }
                        if self.buffer[i] == b';' {
                            break;
                        }
                    }
                }
                if self.buffer[i] == b'\r' || self.buffer[i] == b'\n' {
                    break;
                }
                i += 1;
            }
            let line: String = if i >= MAX_CMD_LINE {
                self.msg_dev(
                    "Console input buffer had an overlong line. Ignored.\n",
                );
                String::new()
            } else {
                let end = comment.unwrap_or(i);
                String::from_utf8_lossy(&self.buffer[..end]).into_owned()
            };
            // delete executed segment BEFORE running (exec may insert ahead)
            if i == cursize {
                self.buffer.clear();
            } else {
                self.buffer.drain(0..=i);
            }
            self.execute_string(&line, CmdSource::Command);
            if self.cmd_wait {
                self.cmd_wait = false;
                break;
            }
        }
    }

    // ---- tokenize ----
    pub fn tokenize_string(&mut self, text: &str) {
        let (argv, args) = tokenize_string_bytes(text.as_bytes());
        self.argv = argv;
        self.args = args;
    }

    // ---- registration ----
    pub fn add_command_ex<F>(
        &mut self,
        funcname: &str,
        cmd_name: &str,
        function: F,
        cmd_desc: &str,
        flags: i32,
    ) -> bool
    where
        F: FnMut(&mut CmdSystem) + 'static,
    {
        self.add_command_box(funcname, cmd_name, Box::new(function), cmd_desc, flags)
    }

    pub fn add_command_box(
        &mut self,
        funcname: &str,
        cmd_name: &str,
        function: CommandFn,
        cmd_desc: &str,
        flags: i32,
    ) -> bool {
        if self.cvar_host.find_var(cmd_name).is_some() {
            self.msg_dev(format!(
                "{}: {} already defined as a var\n",
                funcname, cmd_name
            ));
            return false;
        }
        if self.cmd_exists(cmd_name) {
            self.msg_dev(format!("{}: {} already defined\n", funcname, cmd_name));
            return false;
        }
        if cmd_name.len() > self.maxcmdnamelen {
            self.maxcmdnamelen = cmd_name.len();
        }
        let cmd = Command {
            name: cmd_name.to_string(),
            desc: cmd_desc.to_string(),
            flags,
            function: Some(function),
        };
        // insert at right alphanumeric (strcmp) position
        let pos = self
            .commands
            .iter()
            .position(|c| c.name.as_bytes().cmp(cmd_name.as_bytes()) >= std::cmp::Ordering::Equal)
            .unwrap_or(self.commands.len());
        self.commands.insert(pos, cmd);
        true
    }

    pub fn add_command<F>(&mut self, cmd_name: &str, function: F, cmd_desc: &str) -> bool
    where
        F: FnMut(&mut CmdSystem) + 'static,
    {
        self.add_command_ex("Cmd_AddCommand", cmd_name, function, cmd_desc, 0)
    }
    pub fn add_restricted_command<F>(
        &mut self,
        cmd_name: &str,
        function: F,
        cmd_desc: &str,
    ) -> bool
    where
        F: FnMut(&mut CmdSystem) + 'static,
    {
        self.add_command_ex(
            "Cmd_AddRestrictedCommand",
            cmd_name,
            function,
            cmd_desc,
            CMD_LOCALONLY,
        )
    }
    pub fn add_game_command<F>(&mut self, cmd_name: &str, function: F) -> bool
    where
        F: FnMut(&mut CmdSystem) + 'static,
    {
        self.add_command_ex(
            "Cmd_AddGameCommand",
            cmd_name,
            function,
            "game command",
            CMD_EXTDLL,
        )
    }
    pub fn add_client_command<F>(&mut self, cmd_name: &str, function: F) -> bool
    where
        F: FnMut(&mut CmdSystem) + 'static,
    {
        self.add_command_ex(
            "Cmd_AddClientCommand",
            cmd_name,
            function,
            "client command",
            CMD_CLIENTDLL,
        )
    }

    pub fn cmd_remove_command(&mut self, cmd_name: &str) {
        if let Some(i) = self.commands.iter().position(|c| c.name == cmd_name) {
            self.commands.remove(i);
        }
    }
    /// C `Cmd_Exists` — точный `Q_strcmp`, не case-insensitive.
    pub fn cmd_exists(&self, cmd_name: &str) -> bool {
        self.commands.iter().any(|c| c.name == cmd_name)
    }
    pub fn commands(&self) -> Vec<CommandInfo> {
        self.commands
            .iter()
            .map(|c| CommandInfo {
                name: c.name.clone(),
                desc: c.desc.clone(),
                flags: c.flags,
            })
            .collect()
    }
    pub fn aliases(&self) -> Vec<AliasInfo> {
        self.aliases.clone()
    }
    pub fn alias_get(&self, name: &str) -> Option<AliasInfo> {
        self.aliases
            .iter()
            .find(|a| a.name == name)
            .cloned()
    }

    pub fn cmd_lookup_cmds<F>(&self, buffer: Option<&str>, mut callback: F)
    where
        F: FnMut(&str, &str, &str),
    {
        for c in &self.commands {
            if let Some(buf) = buffer {
                callback(&c.name, "", buf);
            } else {
                // C: callback(name, (char*)function, desc, ptr)
                callback(&c.name, "", &c.desc);
            }
        }
        for a in &self.aliases {
            callback(&a.name, &a.value, buffer.unwrap_or(""));
        }
    }
    pub fn lookup_cmds(&self, buffer: Option<&str>) -> Vec<CmdLookup> {
        let mut out = Vec::new();
        for c in &self.commands {
            out.push(CmdLookup {
                name: c.name.clone(),
                value: String::new(),
                third: buffer.map(|b| b.to_string()).unwrap_or_else(|| c.desc.clone()),
                is_alias: false,
            });
        }
        for a in &self.aliases {
            out.push(CmdLookup {
                name: a.name.clone(),
                value: a.value.clone(),
                third: buffer.unwrap_or("").to_string(),
                is_alias: true,
            });
        }
        out
    }

    pub fn cmd_unlink(&mut self, group: i32) {
        if self.cvar_host.variable_integer("host_gameloaded") != 0
            && group & CMD_EXTDLL != 0
        {
            self.msg("Can't unlink commands while game is loaded\n");
            return;
        }
        if self.cvar_host.variable_integer("host_clientloaded") != 0
            && group & CMD_CLIENTDLL != 0
        {
            self.msg("Can't unlink commands while client is loaded\n");
            return;
        }
        if group == 0 {
            self.commands.clear();
        } else {
            self.commands.retain(|c| c.flags & group == 0);
        }
    }

    // ---- dispatch ----
    fn dispatch_at(&mut self, idx: usize) -> bool {
        let name = self.commands[idx].name.clone();
        let mut func = self.commands[idx].function.take();
        let had = func.is_some();
        if let Some(f) = func.as_mut() {
            f(self);
        }
        // restore unless handler removed/replaced itself during execution
        if had {
            if let Some(c) = self.commands.iter_mut().find(|c| c.name == name) {
                if c.function.is_none() {
                    c.function = func;
                }
            }
        }
        had
    }

    /// Порт `Cmd_ExecuteString`.
    pub fn execute_string(&mut self, text_in: &str, src: CmdSource) {
        self.cmd_source = src;
        self.cmd_condlevel = 0;
        let text_owned_holder: String;
        let mut text: &str = text_in;

        if self.cvar_host.scripting_enabled() {
            let bytes = text_in.as_bytes();
            let mut idx = 0usize;
            // command[MAX_CMD_LINE] в C: режем до 1023 байт (MAX-1 под NUL)
            let push_byte = |out: &mut Vec<u8>, b: u8| {
                if out.len() < MAX_CMD_LINE - 1 {
                    out.push(b);
                }
            };
            let mut out: Vec<u8> = Vec::new();
            while idx < bytes.len() {
                let ch = bytes[idx];
                if (ch == b'\\' || ch == b'$') && bytes.get(idx + 1) == Some(&b'$') {
                    idx += 1;
                } else if ch == b'$' {
                    idx += 1;
                    let start = idx;
                    while idx < bytes.len()
                        && (bytes[idx].is_ascii_digit()
                            || bytes[idx].is_ascii_alphabetic()
                            || bytes[idx] == b'_')
                    {
                        idx += 1;
                    }
                    let token = String::from_utf8_lossy(&bytes[start..idx]).into_owned();
                    let repl = self.cvar_host.variable_string(&token);
                    for &b in repl.as_bytes() {
                        push_byte(&mut out, b);
                    }
                    if idx >= bytes.len() {
                        break;
                    }
                }
                push_byte(&mut out, bytes[idx]);
                idx += 1;
            }
            text_owned_holder = String::from_utf8_lossy(&out).into_owned();
            text = &text_owned_holder;
            // ':'-гейты только внутри scripting-блока (как в C)
            let mut off = 0usize;
            while text.as_bytes().get(off) == Some(&b':') {
                if self.cmd_cond & cond_bit(self.cmd_condlevel) == 0 {
                    return;
                }
                self.cmd_condlevel += 1;
                off += 1;
            }
            // SAFETY-of-logic: text остаётся валидной собственной строкой ниже;
            // чтобы не держать ссылку через tokenize(&mut self), делаем копию.
            let work = text[off..].to_string();
            self.tokenize_string(&work);
        } else {
            let work = text.to_string();
            self.tokenize_string(&work);
        }

        if self.argc() == 0 {
            return;
        }
        let argv0 = self.argv(0).to_string();

        // alias first (case-insensitive в не-хешированной ветке C)
        if let Some(a) = self.aliases.iter().find(|a| eq_icase(&a.name, &argv0)) {
            let val = a.value.clone();
            self.cbuf_insert_text(&val);
            return;
        }
        // functions (case-insensitive)
        if let Some(idx) = self
            .commands
            .iter()
            .position(|c| eq_icase(&c.name, &argv0) && c.function.is_some())
        {
            self.dispatch_at(idx);
            return;
        }
        // cvars
        let argv_clone = self.argv.clone();
        let args_clone = self.args.clone();
        if self.cvar_host.command(&argv_clone, &args_clone) {
            return;
        }
        // forward to server (не dedicated, не src_client, connected)
        if self.cmd_source != CmdSource::Client && !self.dedicated && self.client_connected {
            self.forward_to_server();
        }
    }

    /// Порт `Cmd_ForwardToServer` (без netchan: результат в `forwarded`).
    pub fn forward_to_server(&mut self) {
        if self.demo_playback {
            if eq_icase(self.argv(0), "pause") {
                self.client_paused = !self.client_paused;
            }
            return;
        }
        if !self.client_connected {
            let a0 = self.argv(0).to_string();
            self.msg_dev(format!("Can't \"{}\", not connected\n", a0));
            return;
        }
        let mut s = String::new();
        if !eq_icase(self.argv(0), "cmd") {
            s.push_str(self.argv(0));
            s.push(' ');
        }
        if self.argc() > 1 {
            s.push_str(&self.args.clone());
        } else {
            s.push('\n');
        }
        self.forwarded.push(s);
    }

    // ---- builtins (Cmd_Init) ----

    pub fn cmd_init(&mut self, module_name: &str) {
        self.commands.clear();
        self.aliases.clear();
        self.argv.clear();
        self.args.clear();
        self.cmd_cond = 0;
        self.cmd_condlevel = 0;
        self.maxcmdnamelen = 0;
        self.cmd_wait = false;
        self.filter_alias_depth = 0;
        self.stuffcmds_run = false;
        self.cbuf_init();

        self.add_command("echo", |s| s.echo_f(), "print a message to the console (useful in scripts)");
        self.add_command("wait", |s| s.wait_f(), "make script execution wait until next rendered frame");
        self.add_command("cmdlist", |s| s.cmd_list_f(), "display all console commands beginning with the specified prefix or matching the specified wildcard pattern");
        self.add_command("apropos", |s| s.apropos_f(), "lists all console variables/commands/aliases containing the specified string in the name or description");
        let desc = format!(
            "execute commandline parameters (must be present in {}.rc script)",
            module_name
        );
        self.add_command("stuffcmds", |s| s.stuffcmds_f(), &desc);
        self.add_command("cmd", |s| s.forward_to_server(), "send a console commandline to the server");
        self.add_command("alias", |s| s.alias_f(), "create a script function, without arguments show the list of all aliases");
        self.add_command("unalias", |s| s.unalias_f(), "remove a script function");
        self.add_command("if", |s| s.if_f(), "compare and set condition bits");
        self.add_command("else", |s| s.else_f(), "invert condition bit");
        self.add_command("testfilter", |s| s.test_f(), "");
    }

    pub fn with_builtins() -> Self {
        let mut s = Self::new();
        s.cmd_init("");
        s
    }

    pub fn cmd_shutdown(&mut self) {
        self.argv.clear();
        self.args.clear();
    }

    pub fn wait_f(&mut self) {
        self.cmd_wait = true;
    }
    pub fn null_f(&mut self) {}

    pub fn echo_f(&mut self) {
        for i in 1..self.argc() {
            let a = self.argv(i).to_string();
            self.msg(format!("{} ", a));
        }
        self.msg("\n"); // Sys_Print("\n")
    }

    pub fn test_f(&mut self) {
        let a1 = self.argv(1).to_string();
        self.cbuf_add_filter_text(&a1);
    }

    pub fn alias_f(&mut self) {
        if self.argc() == 1 {
            self.msg("Current alias commands:\n");
            for a in self.aliases.clone() {
                self.msg(format!("^2{}^7 : ^3{}^7\n", a.name, a.value));
            }
            return;
        }
        let s = self.argv(1).to_string();
        if s.len() >= MAX_ALIAS_NAME {
            self.msg("Alias name is too long\n");
            return;
        }
        let existing = self.aliases.iter().position(|a| a.name == s);
        if existing.is_none() {
            let pos = self
                .aliases
                .iter()
                .position(|a| a.name.as_bytes().cmp(s.as_bytes()) == std::cmp::Ordering::Greater)
                .unwrap_or(self.aliases.len());
            self.aliases.insert(
                pos,
                AliasInfo {
                    name: s.clone(),
                    value: String::new(),
                },
            );
        }
        let mut cmd = String::new();
        for i in 2..self.argc() {
            if i != 2 {
                cmd.push(' ');
            }
            cmd.push_str(self.argv(i));
        }
        cmd.push('\n');
        // усечение под char cmd[MAX_CMD_LINE] + финальная '\n' как в C
        let mut bytes = cmd.into_bytes();
        bytes.truncate(MAX_CMD_LINE - 1);
        if bytes.len() >= 1 {
            let last = bytes.len() - 1;
            bytes[last] = b'\n';
        }
        let value = String::from_utf8_lossy(&bytes).into_owned();
        if let Some(a) = self.aliases.iter_mut().find(|a| a.name == s) {
            a.value = value;
        }
    }

    pub fn unalias_f(&mut self) {
        if self.argc() == 1 {
            self.msg("Usage: unalias alias1 [alias2 ...]\n");
            return;
        }
        for i in 1..self.argc() {
            let s = self.argv(i).to_string();
            match self.aliases.iter().position(|a| a.name == s) {
                Some(pos) => {
                    self.aliases.remove(pos);
                }
                None => self.msg(format!("unalias: {} alias not found\n", s)),
            }
        }
    }

    pub fn if_f(&mut self) {
        self.cmd_cond &= !cond_bit(self.cmd_condlevel);
        let argc = self.argc();
        if argc == 1 {
            self.msg("Usage: if <op1> [ <operator> <op2> ]\n");
            self.msg(":<action1>\n");
            self.msg(":<action2>\n");
            self.msg("else\n");
            self.msg(":<action3>\n");
            self.msg("operands are string or float values\n");
            self.msg("and substituted cvars like '$cl_lw'\n");
            self.msg("operator is '='', '==', '>', '<', '>=', '<=' or '!='\n");
        } else if argc == 2 {
            if q_atof(self.argv(1)) != 0.0 {
                self.cmd_cond |= cond_bit(self.cmd_condlevel);
            }
        } else if argc == 4 {
            let f1 = q_atof(self.argv(1));
            let f2 = q_atof(self.argv(3));
            let op = self.argv(2).to_string();
            if op.is_empty() {
                return;
            }
            if byte_at(&op, 0) == b'=' || byte_at(&op, 1) == b'=' {
                if self.argv(1) == self.argv(3)
                    || ((f1 != 0.0 || f2 != 0.0) && f1 == f2)
                {
                    self.cmd_cond |= cond_bit(self.cmd_condlevel);
                }
            }
            if byte_at(&op, 0) == b'!' {
                self.cmd_cond ^= cond_bit(self.cmd_condlevel);
                return;
            }
            if byte_at(&op, 0) == b'>' && f1 > f2 {
                self.cmd_cond |= cond_bit(self.cmd_condlevel);
            }
            if byte_at(&op, 0) == b'<' && f1 < f2 {
                self.cmd_cond |= cond_bit(self.cmd_condlevel);
            }
        }
    }

    pub fn else_f(&mut self) {
        self.cmd_cond ^= cond_bit(self.cmd_condlevel);
    }

    pub fn stuffcmds_f(&mut self) {
        if self.argc() != 1 {
            self.msg("Usage: stuffcmds : execute command line parameters\n");
            return;
        }
        if self.stuffcmds_run {
            return;
        }
        self.stuffcmds_run = true;
        let host_argv = self.host_argv.clone();
        let mut build: Vec<u8> = Vec::new();
        let mut i = 0usize;
        while i < host_argv.len() {
            let arg = &host_argv[i];
            let ab = arg.as_bytes();
            if !ab.is_empty()
                && ab[0] == b'+'
                && !byte_at(arg, 1).is_ascii_digit()
                && build.len() + arg.len() - 1 <= MAX_CMD_LINE - 1
            {
                build.extend_from_slice(&ab[1..]);
                i += 1;
                while i < host_argv.len() {
                    let a2 = &host_argv[i];
                    let b2 = a2.as_bytes();
                    if !b2.is_empty()
                        && (b2[0] == b'+' || b2[0] == b'-')
                        && !byte_at(a2, 1).is_ascii_digit()
                    {
                        break;
                    }
                    if build.len() + a2.len() + 4 > MAX_CMD_LINE - 1 {
                        break;
                    }
                    build.push(b' ');
                    if a2.contains(' ') {
                        build.push(b'"');
                    }
                    build.extend_from_slice(b2);
                    if a2.contains(' ') {
                        build.push(b'"');
                    }
                    i += 1;
                }
                build.push(b'\n');
                // i-- в C: внешняя петля снова посмотрит этот аргумент
                continue;
            }
            i += 1;
        }
        let text = String::from_utf8_lossy(&build).into_owned();
        self.cbuf_insert_text(&text);
    }

    pub fn cmd_list_f(&mut self) {
        let partial: Option<String> = if self.argc() > 1 {
            Some(self.argv(1).to_string())
        } else {
            None
        };
        let len = partial.as_ref().map(|p| p.len()).unwrap_or(0);
        let ispattern = partial
            .as_ref()
            .map(|p| p.contains('*') || p.contains('?'))
            .unwrap_or(false);
        let mut i = 0usize;
        let mut j = 0usize;
        for c in self.commands() {
            i += 1;
            if c.name.starts_with('@') {
                continue;
            }
            if let Some(p) = &partial {
                let bad = if ispattern {
                    !matchpattern_with_separator(&c.name, p, false, "", false)
                } else {
                    // Q_strncmp(partial, cmd->name, len)
                    !c.name.as_bytes().starts_with(p.as_bytes())
                };
                if bad {
                    continue;
                }
            }
            let w = self.maxcmdnamelen;
            self.msg(format!("{:<width$} {}\n", c.name, c.desc, width = w));
            j += 1;
        }
        if len > 0 {
            let p = partial.unwrap();
            if ispattern {
                self.msg(format!("\n{} command{} matching \"{}\"\n", j, if j > 1 { "s" } else { "" }, p));
            } else {
                self.msg(format!("\n{} command{} beginning with \"{}\"\n", j, if j > 1 { "s" } else { "" }, p));
            }
        } else {
            self.msg(format!("\n{} command{}\n", j, if j > 1 { "s" } else { "" }));
        }
        self.msg(format!("{} total commands\n", i));
    }

    pub fn apropos_f(&mut self) {
        if self.argc() <= 1 {
            self.msg("usage: apropos <string>\n");
            return;
        }
        let raw = self.args().to_string();
        let ispattern = raw.contains('*') || raw.contains('?');
        let partial = if ispattern {
            raw
        } else {
            format!("*{}*", raw)
        };
        let mut count = 0usize;
        for v in self.cvar_host.vars() {
            if v.name.starts_with('@') {
                continue;
            }
            if !matchpattern_with_separator(&v.name, &partial, true, "", false) {
                let desc_opt: Option<String> = if v.flags & CVAR_EXTDLL != 0 {
                    Some("game cvar".to_string())
                } else {
                    v.description.clone()
                };
                let desc = desc_opt.as_deref().unwrap_or("user cvar");
                if !matchpattern_with_separator(desc, &partial, true, "", false) {
                    continue;
                }
            }
            self.msg(format!(
                "cvar ^3{}^7 is \"{}\" [\"{}\"] {}\n",
                v.name,
                v.string,
                if v.flags & CVAR_EXTDLL != 0 {
                    ""
                } else {
                    v.reset_string.as_deref().unwrap_or("")
                },
                if v.flags & CVAR_EXTDLL != 0 {
                    "game cvar"
                } else {
                    v.description.as_deref().unwrap_or("")
                }
            ));
            count += 1;
        }
        for c in self.commands() {
            if c.name.starts_with('@') {
                continue;
            }
            if !matchpattern_with_separator(&c.name, &partial, true, "", false)
                && !matchpattern_with_separator(&c.desc, &partial, true, "", false)
            {
                continue;
            }
            self.msg(format!("command ^2{}^7: {}\n", c.name, c.desc));
            count += 1;
        }
        for a in self.aliases() {
            if !matchpattern_with_separator(&a.name, &partial, true, "", false)
                && !matchpattern_with_separator(&a.value, &partial, true, "\n", false)
            {
                continue;
            }
            self.msg(format!("alias ^5{}^7: {}", a.name, a.value));
            count += 1;
        }
        self.msg(format!("\n{} result{}\n\n", count, if count > 1 { "s" } else { "" }));
    }
}

// ---- thread_local global mirror ----

thread_local! {
    static GLOBAL_CMD: RefCell<CmdSystem> = RefCell::new(CmdSystem::with_builtins());
}

/// Доступ к глобальной (thread-local) системе, зеркалящей C-глобалы cmd.c.
pub fn with_global<R>(f: impl FnOnce(&mut CmdSystem) -> R) -> R {
    GLOBAL_CMD.with(|c| f(&mut c.borrow_mut()))
}

pub fn global_tokenize_string(text: &str) -> Vec<String> {
    with_global(|s| {
        s.tokenize_string(text);
        s.argv_list()
    })
}
pub fn global_cmd_argc() -> usize {
    with_global(|s| s.argc())
}
pub fn global_cmd_argv(arg: usize) -> String {
    with_global(|s| s.argv(arg).to_string())
}
pub fn global_cmd_args() -> String {
    with_global(|s| s.args().to_string())
}
pub fn global_execute_string(text: &str, src: CmdSource) {
    with_global(|s| s.execute_string(text, src))
}
pub fn global_cbuf_add_text(text: &str) {
    with_global(|s| s.cbuf_add_text(text))
}
pub fn global_cbuf_insert_text(text: &str) {
    with_global(|s| s.cbuf_insert_text(text))
}
pub fn global_cbuf_execute() {
    with_global(|s| s.cbuf_execute())
}
pub fn global_cbuf_clear() {
    with_global(|s| s.cbuf_clear())
}
