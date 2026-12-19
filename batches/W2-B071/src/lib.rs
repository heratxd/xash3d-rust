//! Порт `xash3d/engine/server/sv_log.c` (231 строка) — серверное логирование.
//!
//! Перенесено точно, формат строк лога — байт-в-байт:
//! - префикс времени `L %02i/%02i/%04i - %02i:%02i:%02i: ` (с последующим
//!   сообщением в том же буфере `MAX_SYSPATH`, усечение как у `Q_snprintf`);
//! - `Log file started (file "%s") (game "%s") (version "%i/%s/%d")\n`;
//! - `Server cvars start\n` / `Server cvar "%s" = "%s"\n` / `Server cvars end\n`;
//! - `Log file closed\n`, имена файлов `logs/L%02i%02i%03i.log` (или из cvar
//!   `logsdir`, если она непуста и не содержит `:` и `..`), перебор `0..1000`;
//! - все сообщения `Con_Printf` команд `log` / `logaddress` — дословно.
//!
//! Соответствие C → Rust:
//! - глобалы `svs.log` + cvar-указатели `mp_logfile/mp_logecho/
//!   sv_log_singleplayer/sv_log_onefile` → [`SvLog`] (`log: server_log_t`,
//!   `cvars: LogCvars`) + внешний `sv_maxclients: i32` (в C — глобальный cvar).
//! - `Log_InitCvars` → [`log_init_cvars`] / [`SvLog::log_init_cvars`] +
//!   [`LOG_CVAR_SPECS`]; сама регистрация через `Cvar_Get` — NEEDS интегратору
//!   (значения по умолчанию те же: `1/1/0/0`, флаг `CVAR_ARCHIVE`).
//! - `Log_Printf(fmt, ...)` → [`SvLog::log_printf`] с `std::fmt::Arguments`
//!   (вызывающий передаёт `format_args!(...)`); есть [`SvLog::log_printf_str`].
//! - `Log_PrintServerVars` → [`SvLog::log_print_server_vars`],
//!   `Log_Close` → [`SvLog::log_close`], `Log_Open` → [`SvLog::log_open`],
//!   `SV_SetLogAddress_f` → [`SvLog::sv_set_log_address_f`],
//!   `SV_ServerLog_f` → [`SvLog::sv_server_log_f`]. Аргументы команд C
//!   (`Cmd_Argc`/`Cmd_Argv`) → срез `&[&str]` (индекс 0 — имя команды, как в C).
//!
//! Зависимости (integrator: dedup), локальные минимальные типы:
//! - `qboolean` (`xash3d_types.h`) — здесь `#[repr(C)]`-enum 4 Б, как в C.
//! - `netadr_t` (`network.h`) — минимально: только текст адреса; резолв и
//!   печать — через трейты [`LogEnv::string_to_adr`]/[`LogEnv::adr_to_string`]
//!   (в C: `NET_StringToAdr`/`NET_AdrToString`).
//! - `file_t*` (`svs.log.file`, `FS_Open`/`FS_Printf`/`FS_Close`) →
//!   `Option<Box<dyn ByteSink>>`; ФС целиком за трейтом [`LogFileSystem`]
//!   (реальный std-адаптер [`StdLogFs`]/[`StdFileSink`] на `std::fs`).
//! - `Cvar_GetList`/`cvar_t.flags & FCVAR_SERVER` → [`LogEnv::server_cvars`].
//! - `localtime`/`time` → [`LogEnv::now_local`] ([`TmParts`] — поля `struct tm`
//!   как есть, `tm_mon` 0-based, `tm_year` — годы после 1900); есть реальный
//!   конвертер [`tm_from_epoch_utc`] (UTC, не localtime — см. NEEDS).
//! - `GI->gamefolder`, `Q_buildnum()` → [`LogEnv::game_folder`]/[`LogEnv::buildnum`];
//!   `PROTOCOL_VERSION`/`XASH_VERSION` — константы ниже.
//! - `Con_Printf` → [`LogEnv::con_print`];
//!   `Netchan_OutOfBandPrint(NS_SERVER, addr, "log %s", ...)` →
//!   [`LogEnv::net_out_of_band_print`] (payload уже с префиксом `"log "`).
//! - `Cvar_VariableString("logsdir")` → [`LogEnv::cvar_variable_string`].
//! - `MAX_SYSPATH` (= `PATH_MAX`, 4096) — константа [`MAX_SYSPATH`].
//! - `Q_atoi`/`Q_stricmp`/`COM_FixSlashes` портированы локально точно
//!   ([`q_atoi`], [`q_stricmp`], [`com_fix_slashes`]) — это чистая логика
//!   форматирования/парсинга, которая нужна самому sv_log.c; при dedup
//!   интегратор заменит их общими из crtlib/common (поведение совпадает).

#![allow(non_camel_case_types, non_snake_case, dead_code)]

use std::collections::HashMap;
use std::fmt;
use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::rc::Rc;
use std::cell::RefCell;

// ---- dep: qboolean (integrator: dedup, из xash3d_types.h) ----

/// Original C: `typedef enum { false, true } qboolean;` (4 bytes in C).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum qboolean {
    #[default]
    False = 0,
    True = 1,
}

/// Original C enum variant: `false` (value 0).
pub const FALSE: qboolean = qboolean::False;
/// Original C enum variant: `true` (value 1).
pub const TRUE: qboolean = qboolean::True;

impl From<bool> for qboolean {
    fn from(b: bool) -> Self {
        if b { qboolean::True } else { qboolean::False }
    }
}
impl From<qboolean> for bool {
    fn from(q: qboolean) -> Self {
        q == qboolean::True
    }
}

impl qboolean {
    pub fn is_true(self) -> bool {
        bool::from(self)
    }
}

// ---- dep: константы (integrator: dedup) ----

/// Original C: `#define MAX_SYSPATH PATH_MAX` (4096 on Linux; буфер в C
/// включает завершающий NUL, поэтому строки урезаются до `size - 1`).
pub const MAX_SYSPATH: usize = 4096;
/// Original C: `#define PROTOCOL_VERSION 48` (`protocol.h`).
pub const PROTOCOL_VERSION: i32 = 48;
/// Original C: `#define XASH_VERSION "0.19.3"` (`common.h`).
pub const XASH_VERSION: &str = "0.19.3";
/// Original C: `#define CVAR_ARCHIVE (1<<0)` (`cvardef.h`).
pub const CVAR_ARCHIVE: u32 = 1 << 0;
/// Original C: `#define FCVAR_SERVER (1<<2)` (`cvardef.h`).
pub const FCVAR_SERVER: u32 = 1 << 2;
/// Original C: цикл `for (i = 0; i < 1000; i++)` в `Log_Open`.
pub const MAX_LOG_FILES: usize = 1000;

// ---- dep: netadr_t (integrator: dedup, минимальный) ----

/// Минимальный `netadr_t`: оригинал — union sockaddr'ов (`network.h`);
/// здесь только текст адреса (результат резолва / вход для печати).
/// Резолвинг — ответственность [`LogEnv`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct netadr_t {
    pub text: String,
}

impl netadr_t {
    pub fn new(text: impl Into<String>) -> Self {
        netadr_t { text: text.into() }
    }
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }
}

// ---- dep: struct tm (integrator: dedup) ----

/// Поля `struct tm` без изменений: `tm_mon` — 0..11, `tm_year` — после 1900.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TmParts {
    pub tm_mon: i32,
    pub tm_mday: i32,
    pub tm_year: i32,
    pub tm_hour: i32,
    pub tm_min: i32,
    pub tm_sec: i32,
}

/// Конвертер epoch-секунд → [`TmParts`] в UTC (алгоритм civil_from_days
/// Ховарда Хиннанта). Внимание: C использует `localtime`, а не UTC;
/// это только удобный реальный адаптер для [`LogEnv::now_local`], когда
/// локальная зона неважна или её даёт вызывающий (см. NEEDS).
pub fn tm_from_epoch_utc(epoch_secs: i64) -> TmParts {
    let days = epoch_secs.div_euclid(86_400);
    let secs_of_day = epoch_secs.rem_euclid(86_400);
    // civil_from_days
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    let year = if m <= 2 { y + 1 } else { y };
    TmParts {
        tm_mon: (m - 1) as i32,
        tm_mday: d as i32,
        tm_year: (year - 1900) as i32,
        tm_hour: (secs_of_day / 3600) as i32,
        tm_min: ((secs_of_day % 3600) / 60) as i32,
        tm_sec: (secs_of_day % 60) as i32,
    }
}

// ---- trait byte sink + ФС лога ----

/// Byte sink для `file_t*`/`FS_Printf`: запись байтов; ошибка записи в C
/// игнорируется (`FS_Printf` результат не проверяется) — здесь так же.
pub trait ByteSink {
    fn write_bytes(&mut self, bytes: &[u8]);
}

/// Реальный адаптер на `std::fs::File` (`FS_Open(path,"w")` + drop = close).
pub struct StdFileSink {
    pub file: File,
}

impl ByteSink for StdFileSink {
    fn write_bytes(&mut self, bytes: &[u8]) {
        let _ = self.file.write_all(bytes);
    }
}

/// In-memory sink (для тестов/интегратора): накапливает байты в `Vec`.
#[derive(Debug, Default)]
pub struct VecByteSink {
    pub data: Vec<u8>,
}

impl ByteSink for VecByteSink {
    fn write_bytes(&mut self, bytes: &[u8]) {
        self.data.extend_from_slice(bytes);
    }
}

/// Файловая система в объёме, нужном `Log_Open`: проба `"r"` и открытие `"w"`.
/// `FS_Open(path, "r", true)`/`FS_Open(path, "w", true)` из оригинала;
/// `FS_Close` = drop бокса.
pub trait LogFileSystem {
    fn open_read(&mut self, path: &str) -> Option<Box<dyn ByteSink>>;
    fn open_write(&mut self, path: &str) -> Option<Box<dyn ByteSink>>;
}

/// Реальный адаптер на `std::fs`: `"r"` = `File::open`,
/// `"w"` = create + truncate (как `FS_Open(...,"w")`).
#[derive(Debug, Default)]
pub struct StdLogFs;

impl LogFileSystem for StdLogFs {
    fn open_read(&mut self, path: &str) -> Option<Box<dyn ByteSink>> {
        File::open(path).ok().map(|file| Box::new(StdFileSink { file }) as Box<dyn ByteSink>)
    }
    fn open_write(&mut self, path: &str) -> Option<Box<dyn ByteSink>> {
        OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(path)
            .ok()
            .map(|file| Box::new(StdFileSink { file }) as Box<dyn ByteSink>)
    }
}

// ---- dep: cvar_t (для Log_PrintServerVars; integrator: dedup) ----

/// Минимальный срез `cvar_t`: имя, строковое значение, флаги.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerCvar {
    pub name: String,
    pub string: String,
    pub flags: u32,
}

// ---- окружение движка (все внешние зависимости sv_log.c) ----

/// Внешние зависимости файла, собранные в один трейт окружения.
/// Реализация в главном крейте: `Con_Printf`, `Netchan_OutOfBandPrint`
/// с `NS_SERVER`, `NET_AdrToString`/`NET_StringToAdr`, `Cvar_GetList`,
/// `Cvar_VariableString`, `localtime`, `GI->gamefolder`, `Q_buildnum`.
pub trait LogEnv {
    /// `Con_Printf` (сообщение как есть, включая `\n`, если оно есть).
    fn con_print(&mut self, msg: &str);
    /// `Netchan_OutOfBandPrint(NS_SERVER, addr, ...)`; `msg` уже включает
    /// префикс `"log "` (в C: `"log %s"`).
    fn net_out_of_band_print(&mut self, addr: &netadr_t, msg: &str);
    /// `NET_AdrToString`.
    fn adr_to_string(&self, adr: &netadr_t) -> String;
    /// `NET_StringToAdr`: `None` = не разрешился.
    fn string_to_adr(&self, s: &str) -> Option<netadr_t>;
    /// `Cvar_VariableString(name)`; пустая строка, если cvar нет.
    fn cvar_variable_string(&self, name: &str) -> String;
    /// `Cvar_GetList()` целиком; фильтрацию по `FCVAR_SERVER` делает порт.
    fn server_cvars(&self) -> Vec<ServerCvar>;
    /// `time()` + `localtime()`.
    fn now_local(&self) -> TmParts;
    /// `GI->gamefolder`.
    fn game_folder(&self) -> String;
    /// `Q_buildnum()`.
    fn buildnum(&self) -> i32;
}

// ---- server_log_t (server.h) ----

/// Original C:
/// ```c
/// typedef struct server_log_s {
///     qboolean active;
///     qboolean network_logging;
///     netadr_t net_address;
///     file_t *file;
/// } server_log_t;
/// ```
/// `file = NULL` → `None`; `FS_Close` → drop sink'а.
pub struct server_log_t {
    pub active: qboolean,
    pub network_logging: qboolean,
    pub net_address: netadr_t,
    pub file: Option<Box<dyn ByteSink>>,
}

impl Default for server_log_t {
    fn default() -> Self {
        server_log_t {
            active: FALSE,
            network_logging: FALSE,
            net_address: netadr_t::default(),
            file: None,
        }
    }
}

// ---- cvars файла ----

/// Спецификация cvar из `Log_InitCvars` (имя, дефолт, флаги, help).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CvarSpec {
    pub name: &'static str,
    pub default_value: &'static str,
    pub flags: u32,
    pub help: &'static str,
}

/// Точные строки из `Log_InitCvars`.
pub const LOG_CVAR_SPECS: [CvarSpec; 4] = [
    CvarSpec { name: "mp_logfile", default_value: "1", flags: CVAR_ARCHIVE, help: "log server information in the log file" },
    CvarSpec { name: "mp_logecho", default_value: "1", flags: CVAR_ARCHIVE, help: "echoes log information to the console" },
    CvarSpec { name: "sv_log_singleplayer", default_value: "0", flags: CVAR_ARCHIVE, help: "allows logging in singleplayer games" },
    CvarSpec { name: "sv_log_onefile", default_value: "0", flags: CVAR_ARCHIVE, help: "logs server information to only one file" },
];

/// Целочисленные значения четырёх cvar файлов (`convar_t.integer` в C).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogCvars {
    pub mp_logfile: i32,
    pub mp_logecho: i32,
    pub sv_log_singleplayer: i32,
    pub sv_log_onefile: i32,
}

impl Default for LogCvars {
    fn default() -> Self {
        // Дефолты из Log_InitCvars.
        LogCvars { mp_logfile: 1, mp_logecho: 1, sv_log_singleplayer: 0, sv_log_onefile: 0 }
    }
}

/// `Log_InitCvars` без регистрации: свежие значения по умолчанию.
/// Регистрацию через `Cvar_Get` со спецификациями [`LOG_CVAR_SPECS`]
/// делает интегратор (NEEDS); сюда затем копируются живые `integer`.
pub fn log_init_cvars() -> LogCvars {
    LogCvars::default()
}

// ---- чистые помощники (Q_atoi / Q_stricmp / COM_FixSlashes / формат) ----

/// Усечение как у `Q_snprintf(dst, size, ...)`: не более `size - 1` байт
/// (последний байт буфера — NUL). Режет по границе символа, чтобы не
/// плодить невалидный UTF-8 (для ASCII-строк лога разница не видна).
pub fn truncate_to_buffer(s: &str, size: usize) -> String {
    if size == 0 {
        return String::new();
    }
    let max = size - 1;
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

/// Префикс `L %02i/%02i/%04i - %02i:%02i:%02i: ` из `Log_Printf`
/// (включая завершающий пробел), по полям `struct tm` как в C.
pub fn format_log_prefix(today: &TmParts) -> String {
    format!(
        "L {:02}/{:02}/{:04} - {:02}:{:02}:{:02}: ",
        today.tm_mon + 1,
        today.tm_mday,
        today.tm_year + 1900,
        today.tm_hour,
        today.tm_min,
        today.tm_sec
    )
}

/// Полная строка лога: префикс + сообщение, уложенные в буфер `MAX_SYSPATH`
/// (вторая `Q_snprintf`/`Q_vsnprintf` в C дописывает в остаток буфера).
pub fn format_log_line(today: &TmParts, body: &str) -> String {
    truncate_to_buffer(&format!("{}{}", format_log_prefix(today), body), MAX_SYSPATH)
}

/// `COM_FixSlashes`: меняет все `'\\'` на `'/'` по месту (комментарий в C
/// ошибочен, код делает именно так). Здесь — возвращает новую строку.
pub fn com_fix_slashes(pname: &str) -> String {
    pname.chars().map(|c| if c == '\\' { '/' } else { c }).collect()
}

/// `COM_FixSlashes` по месту.
pub fn com_fix_slashes_in_place(pname: &mut String) {
    let fixed = com_fix_slashes(pname);
    *pname = fixed;
}

/// `Q_atoi` из `crtlib.c` один в один (пробелы `' '` спереди, знак `-`,
/// hex `0x`, символьный литерал `'x`, иначе десятичные цифры до не-цифры;
/// `NULL`/пусто → 0). Арифметика — wrapping (в C переполнение int — UB).
pub fn q_atoi(s: &str) -> i32 {
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() && b[i] == b' ' {
        i += 1;
    }
    if i >= b.len() {
        return 0;
    }
    let mut sign: i32 = 1;
    if b[i] == b'-' {
        sign = -1;
        i += 1;
    }
    // hex
    if i + 1 < b.len() && b[i] == b'0' && (b[i + 1] == b'x' || b[i + 1] == b'X') {
        i += 2;
        let mut val: i32 = 0;
        loop {
            if i >= b.len() {
                return val.wrapping_mul(sign);
            }
            let c = b[i];
            i += 1;
            if c.is_ascii_digit() {
                val = val.wrapping_shl(4).wrapping_add((c - b'0') as i32);
            } else if (b'a'..=b'f').contains(&c) {
                val = val.wrapping_shl(4).wrapping_add((c - b'a' + 10) as i32);
            } else if (b'A'..=b'F').contains(&c) {
                val = val.wrapping_shl(4).wrapping_add((c - b'A' + 10) as i32);
            } else {
                return val.wrapping_mul(sign);
            }
        }
    }
    // символьный литерал: 'x -> код x (в C строки NUL-терминированы)
    if i < b.len() && b[i] == b'\'' {
        let c = if i + 1 < b.len() { b[i + 1] as i32 } else { 0 };
        return sign.wrapping_mul(c);
    }
    // десятичные
    let mut val: i32 = 0;
    while i < b.len() {
        let c = b[i];
        i += 1;
        if !c.is_ascii_digit() {
            return val.wrapping_mul(sign);
        }
        val = val.wrapping_mul(10).wrapping_add((c - b'0') as i32);
    }
    val.wrapping_mul(sign)
}

/// `Q_stricmp`: ASCII-регистронезависимое сравнение; 0 = равны,
/// иначе знак/величина разницы первого отличающегося символа (как в C).
pub fn q_stricmp(a: &str, b: &str) -> i32 {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let n = a.len().min(b.len());
    for i in 0..n {
        let (x, y) = (a[i].to_ascii_lowercase(), b[i].to_ascii_lowercase());
        if x != y {
            return x as i32 - y as i32;
        }
    }
    a.len() as i32 - b.len() as i32
}

/// Проверка `logsdir` из `Log_Open`:
/// `!temp || len <= 0 || strstr(temp, ":") || strstr(temp, "..")`.
pub fn logsdir_is_invalid(temp: &str) -> bool {
    temp.is_empty() || temp.contains(':') || temp.contains("..")
}

/// База имени лог-файла из `Log_Open` (без суффикса `%03i.log`):
/// `logs/L%02i%02i` при невалидном `logsdir`, иначе `%s/L%02i%02i`.
pub fn log_file_base(temp: &str, today: &TmParts) -> String {
    let raw = if logsdir_is_invalid(temp) {
        format!("logs/L{:02}{:02}", today.tm_mon + 1, today.tm_mday)
    } else {
        format!("{}/L{:02}{:02}", temp, today.tm_mon + 1, today.tm_mday)
    };
    truncate_to_buffer(&raw, MAX_SYSPATH)
}

// ---- SvLog: svs.log + cvars файла ----

/// Контекст файла: `svs.log` + четыре глобальных cvar + внешний
/// `sv_maxclients->integer` (поле-интеграция: в C это отдельный cvar).
#[derive(Default)]
pub struct SvLog {
    pub log: server_log_t,
    pub cvars: LogCvars,
    pub sv_maxclients: i32,
}

impl SvLog {
    pub fn new() -> Self {
        SvLog::default()
    }

    /// `Log_InitCvars`: выставляет дефолты `1/1/0/0` (регистрация в
    /// общем списке cvar — NEEDS интегратору, см. [`LOG_CVAR_SPECS`]).
    pub fn log_init_cvars(&mut self) {
        self.cvars = log_init_cvars();
    }

    /// `Log_Printf(fmt, ...)` — вся логика форматирования и маршрутизации:
    /// ранний выход, если ни `network_logging`, ни `active`; сетевой вывод
    /// `"log %s"` безусловно при `network_logging`; консоль/файл — только
    /// при `active && (sv_maxclients > 1 || sv_log_singleplayer != 0)`,
    /// внутри — `mp_logecho` для консоли и `mp_logfile`+открытый файл для ФС.
    pub fn log_printf(&mut self, env: &mut dyn LogEnv, args: fmt::Arguments<'_>) {
        if !self.log.network_logging.is_true() && !self.log.active.is_true() {
            return;
        }
        let today = env.now_local();
        let string = format_log_line(&today, &args.to_string());

        if self.log.network_logging.is_true() {
            let payload = format!("log {}", string);
            // addr заимствуется отдельным вызовом: копируем ссылку через временную переменную нельзя,
            // поэтому берём text-адрес напрямую из поля до мутабельного вызова env.
            let addr = netadr_t { text: self.log.net_address.text.clone() };
            env.net_out_of_band_print(&addr, &payload);
        }

        if self.log.active.is_true()
            && (self.sv_maxclients > 1 || self.cvars.sv_log_singleplayer != 0)
        {
            if self.cvars.mp_logecho != 0 {
                env.con_print(&string);
            }
            if self.log.file.is_some() && self.cvars.mp_logfile != 0 {
                if let Some(file) = self.log.file.as_mut() {
                    // FS_Printf(file, "%s", string)
                    let bytes = string.as_bytes();
                    file.write_bytes(bytes);
                }
            }
        }
    }

    /// Удобная обёртка для готового сообщения (без форматирования).
    pub fn log_printf_str(&mut self, env: &mut dyn LogEnv, msg: &str) {
        self.log_printf(env, format_args!("{}", msg));
    }

    /// `Log_PrintServerVars`: только при `active`; дамп cvar с `FCVAR_SERVER`.
    pub fn log_print_server_vars(&mut self, env: &mut dyn LogEnv) {
        if !self.log.active.is_true() {
            return;
        }
        self.log_printf_str(env, "Server cvars start\n");
        let vars = env.server_cvars();
        for var in &vars {
            if var.flags & FCVAR_SERVER != 0 {
                let (name, string) = (var.name.clone(), var.string.clone());
                self.log_printf(env, format_args!("Server cvar \"{}\" = \"{}\"\n", name, string));
            }
        }
        self.log_printf_str(env, "Server cvars end\n");
    }

    /// `Log_Close`: сначала `Log_Printf("Log file closed\n")` в ещё открытый
    /// файл, затем закрытие (`FS_Close` = drop) и `file = NULL`.
    pub fn log_close(&mut self, env: &mut dyn LogEnv) {
        if self.log.file.is_some() {
            self.log_printf_str(env, "Log file closed\n");
            self.log.file = None;
        }
    }

    /// `Log_Open`: вся логика выбора имени и перебора `0..1000` — как в C,
    /// включая ранний `return` после неудачной/успешной попытки `"w"`
    /// внутри ветки «файла ещё нет», и отключение лога при исчерпании.
    pub fn log_open(&mut self, env: &mut dyn LogEnv, fs: &mut dyn LogFileSystem) {
        if !self.log.active.is_true()
            || (self.cvars.sv_log_onefile != 0 && self.log.file.is_some())
        {
            return;
        }

        if self.cvars.mp_logfile == 0 {
            env.con_print("Server logging data to console.\n");
        } else {
            self.log_close(env);
            let today = env.now_local();
            let temp = env.cvar_variable_string("logsdir");
            let file_base = log_file_base(&temp, &today);

            for i in 0..MAX_LOG_FILES {
                let test_file_raw = format!("{}{:03}.log", file_base, i);
                let test_file = com_fix_slashes(&truncate_to_buffer(&test_file_raw, MAX_SYSPATH));

                let probe = fs.open_read(&test_file);
                if probe.is_none() {
                    let fp = fs.open_write(&test_file);
                    if let Some(fp) = fp {
                        self.log.file = Some(fp);
                        env.con_print(&format!("Server logging data to file {}\n", test_file));
                        let game = env.game_folder();
                        let buildnum = env.buildnum();
                        self.log_printf(
                            env,
                            format_args!(
                                "Log file started (file \"{}\") (game \"{}\") (version \"{}/{}/{}\")\n",
                                test_file, game, PROTOCOL_VERSION, XASH_VERSION, buildnum
                            ),
                        );
                    }
                    return;
                }
                // probe существует → FS_Close(probe) (drop) и следующий i.
            }
            env.con_print(&format!(
                "Unable to open logfiles under {}\nLogging disabled\n",
                file_base
            ));
            self.log.active = FALSE;
        }
    }

    /// `SV_SetLogAddress_f`: `args` — `Cmd_Argv` целиком (argc = len).
    pub fn sv_set_log_address_f(&mut self, env: &mut dyn LogEnv, args: &[&str]) {
        if args.len() != 3 {
            env.con_print("logaddress:  usage\nlogaddress ip port\n");
            if self.log.active.is_true() {
                let current = {
                    let addr = netadr_t { text: self.log.net_address.text.clone() };
                    env.adr_to_string(&addr)
                };
                env.con_print(&format!("current:  {}\n", current));
            }
            return;
        }

        let numeric_port = q_atoi(args[2]);
        if numeric_port == 0 {
            env.con_print("logaddress:  must specify a valid port\n");
            return;
        }

        let s = args[1];
        if s.is_empty() {
            env.con_print("logaddress:  unparseable address\n");
            return;
        }

        let addr = truncate_to_buffer(&format!("{}:{}", s, numeric_port), MAX_SYSPATH);
        match env.string_to_adr(&addr) {
            None => {
                env.con_print(&format!("logaddress:  unable to resolve {}\n", addr));
            }
            Some(adr) => {
                self.log.network_logging = TRUE;
                self.log.net_address = adr;
                let resolved = {
                    let a = netadr_t { text: self.log.net_address.text.clone() };
                    env.adr_to_string(&a)
                };
                env.con_print(&format!("logaddress:  {}\n", resolved));
            }
        }
    }

    /// `SV_ServerLog_f`: `args` — `Cmd_Argv` целиком (argc = len).
    /// Структура веток — дословно как в C (`else if` висит на внешнем `if`).
    pub fn sv_server_log_f(&mut self, env: &mut dyn LogEnv, fs: &mut dyn LogFileSystem, args: &[&str]) {
        if args.len() != 2 {
            env.con_print("usage:  log < on | off >\n");
            if self.log.active.is_true() {
                env.con_print("currently logging\n");
            } else {
                env.con_print("not currently logging\n");
            }
            return;
        }
        let s = args[1];

        if q_stricmp(s, "off") != 0 {
            if q_stricmp(s, "on") != 0 {
                env.con_print(&format!(
                    "log:  unknown parameter {}, 'on' and 'off' are valid\n",
                    s
                ));
            } else {
                self.log.active = TRUE;
                self.log_open(env, fs);
            }
        } else if self.log.active.is_true() {
            self.log_close(env);
            env.con_print("Server logging disabled.\n");
            self.log.active = FALSE;
        }
    }
}

// ---- тесты ----

#[cfg(test)]
mod tests {
    use super::*;

    // --- тестовое окружение ---

    struct TestEnv {
        console: Vec<String>,
        net: Vec<(String, String)>,
        now: TmParts,
        logsdir: String,
        server_vars: Vec<ServerCvar>,
        game_folder: String,
        buildnum: i32,
        resolve: bool,
    }

    impl TestEnv {
        fn new() -> Self {
            TestEnv {
                console: Vec::new(),
                net: Vec::new(),
                now: TmParts { tm_mon: 11, tm_mday: 5, tm_year: 126, tm_hour: 9, tm_min: 8, tm_sec: 7 },
                logsdir: "logs".to_string(),
                server_vars: Vec::new(),
                game_folder: "valve".to_string(),
                buildnum: 1234,
                resolve: true,
            }
        }
        fn console_text(&self) -> String {
            self.console.concat()
        }
    }

    impl LogEnv for TestEnv {
        fn con_print(&mut self, msg: &str) {
            self.console.push(msg.to_string());
        }
        fn net_out_of_band_print(&mut self, addr: &netadr_t, msg: &str) {
            self.net.push((addr.text.clone(), msg.to_string()));
        }
        fn adr_to_string(&self, adr: &netadr_t) -> String {
            adr.text.clone()
        }
        fn string_to_adr(&self, s: &str) -> Option<netadr_t> {
            if self.resolve { Some(netadr_t::new(s)) } else { None }
        }
        fn cvar_variable_string(&self, name: &str) -> String {
            if name == "logsdir" { self.logsdir.clone() } else { String::new() }
        }
        fn server_cvars(&self) -> Vec<ServerCvar> {
            self.server_vars.clone()
        }
        fn now_local(&self) -> TmParts {
            self.now
        }
        fn game_folder(&self) -> String {
            self.game_folder.clone()
        }
        fn buildnum(&self) -> i32 {
            self.buildnum
        }
    }

    // --- тестовая ФС ---

    struct SharedSink(Rc<RefCell<Vec<u8>>>);
    impl ByteSink for SharedSink {
        fn write_bytes(&mut self, bytes: &[u8]) {
            self.0.borrow_mut().extend_from_slice(bytes);
        }
    }

    #[derive(Default)]
    struct TestFs {
        files: HashMap<String, Rc<RefCell<Vec<u8>>>>,
    }

    impl LogFileSystem for TestFs {
        fn open_read(&mut self, path: &str) -> Option<Box<dyn ByteSink>> {
            self.files.get(path).map(|d| Box::new(SharedSink(d.clone())) as Box<dyn ByteSink>)
        }
        fn open_write(&mut self, path: &str) -> Option<Box<dyn ByteSink>> {
            let slot = self.files.entry(path.to_string()).or_default();
            slot.borrow_mut().clear();
            Some(Box::new(SharedSink(slot.clone())))
        }
    }

    fn file_text(fs: &TestFs, path: &str) -> String {
        match fs.files.get(path) {
            Some(d) => String::from_utf8(d.borrow().clone()).unwrap(),
            None => String::new(),
        }
    }

    fn sv_multiplayer() -> SvLog {
        let mut s = SvLog::new();
        s.log_init_cvars();
        s.sv_maxclients = 16;
        s
    }

    // --- формат ---

    #[test]
    fn prefix_exact() {
        let t = TmParts { tm_mon: 0, tm_mday: 1, tm_year: 124, tm_hour: 3, tm_min: 4, tm_sec: 5 };
        assert_eq!(format_log_prefix(&t), "L 01/01/2024 - 03:04:05: ");
    }

    #[test]
    fn tm_from_epoch_utc_known_values() {
        assert_eq!(
            tm_from_epoch_utc(0),
            TmParts { tm_mon: 0, tm_mday: 1, tm_year: 70, tm_hour: 0, tm_min: 0, tm_sec: 0 }
        );
        assert_eq!(
            tm_from_epoch_utc(1_700_000_000),
            TmParts { tm_mon: 10, tm_mday: 14, tm_year: 123, tm_hour: 22, tm_min: 13, tm_sec: 20 }
        );
    }

    #[test]
    fn log_printf_timestamped_line_to_console_and_file() {
        let mut sv = sv_multiplayer();
        sv.log.active = TRUE;
        let mut env = TestEnv::new();
        let mut fs = TestFs::default();
        sv.log.file = fs.open_write("x.log");

        sv.log_printf(&mut env, format_args!("hello {}\n", "world"));

        assert_eq!(env.console_text(), "L 12/05/2026 - 09:08:07: hello world\n");
        assert_eq!(file_text(&fs, "x.log"), "L 12/05/2026 - 09:08:07: hello world\n");
        assert!(env.net.is_empty());
    }

    #[test]
    fn log_printf_early_return_when_inactive_and_no_network() {
        let mut sv = sv_multiplayer();
        let mut env = TestEnv::new();
        sv.log_printf_str(&mut env, "nothing\n");
        assert!(env.console.is_empty());
        assert!(env.net.is_empty());
    }

    #[test]
    fn log_printf_network_only_when_inactive() {
        let mut sv = sv_multiplayer();
        sv.log.network_logging = TRUE;
        sv.log.net_address = netadr_t::new("10.0.0.1:27015");
        let mut env = TestEnv::new();
        let mut fs = TestFs::default();
        sv.log.file = fs.open_write("x.log");

        sv.log_printf_str(&mut env, "ping\n");

        assert_eq!(
            env.net,
            vec![("10.0.0.1:27015".to_string(), "log L 12/05/2026 - 09:08:07: ping\n".to_string())]
        );
        assert!(env.console.is_empty());
        assert_eq!(file_text(&fs, "x.log"), "");
    }

    #[test]
    fn log_printf_singleplayer_gate() {
        let mut sv = sv_multiplayer();
        sv.sv_maxclients = 1;
        sv.log.active = TRUE;
        let mut env = TestEnv::new();
        let mut fs = TestFs::default();
        sv.log.file = fs.open_write("x.log");

        // 1 клиент и sv_log_singleplayer=0 → ни консоли, ни файла.
        sv.log_printf_str(&mut env, "sp\n");
        assert!(env.console.is_empty());
        assert_eq!(file_text(&fs, "x.log"), "");

        // sv_log_singleplayer=1 → оба канала.
        sv.cvars.sv_log_singleplayer = 1;
        sv.log_printf_str(&mut env, "sp2\n");
        assert_eq!(env.console_text(), "L 12/05/2026 - 09:08:07: sp2\n");
        assert_eq!(file_text(&fs, "x.log"), "L 12/05/2026 - 09:08:07: sp2\n");
    }

    #[test]
    fn log_printf_echo_and_logfile_switches() {
        let mut sv = sv_multiplayer();
        sv.log.active = TRUE;
        let mut env = TestEnv::new();
        let mut fs = TestFs::default();
        sv.log.file = fs.open_write("x.log");

        sv.cvars.mp_logecho = 0;
        sv.log_printf_str(&mut env, "a\n");
        assert!(env.console.is_empty());
        assert_eq!(file_text(&fs, "x.log"), "L 12/05/2026 - 09:08:07: a\n");

        sv.cvars.mp_logecho = 1;
        sv.cvars.mp_logfile = 0;
        sv.log_printf_str(&mut env, "b\n");
        assert_eq!(env.console_text(), "L 12/05/2026 - 09:08:07: b\n");
        assert_eq!(file_text(&fs, "x.log"), "L 12/05/2026 - 09:08:07: a\n");
    }

    #[test]
    fn log_printf_truncates_to_max_syspath() {
        let mut sv = sv_multiplayer();
        sv.log.active = TRUE;
        let mut env = TestEnv::new();
        let msg = "x".repeat(5000);
        sv.log_printf_str(&mut env, &msg);
        assert_eq!(env.console[0].len(), MAX_SYSPATH - 1);
        assert!(env.console[0].starts_with("L 12/05/2026 - 09:08:07: "));
    }

    // --- Log_PrintServerVars / Log_Close ---

    #[test]
    fn print_server_vars_filters_server_flag() {
        let mut sv = sv_multiplayer();
        sv.log.active = TRUE;
        let mut env = TestEnv::new();
        env.server_vars = vec![
            ServerCvar { name: "hostname".into(), string: "srv".into(), flags: 0 },
            ServerCvar { name: "sv_cheats".into(), string: "1".into(), flags: FCVAR_SERVER },
            ServerCvar { name: "mp_timelimit".into(), string: "30".into(), flags: FCVAR_SERVER | CVAR_ARCHIVE },
        ];
        sv.log_print_server_vars(&mut env);
        let text = env.console_text();
        assert!(text.contains("Server cvars start\n"), "{}", text);
        assert!(text.contains("Server cvar \"sv_cheats\" = \"1\"\n"), "{}", text);
        assert!(text.contains("Server cvar \"mp_timelimit\" = \"30\"\n"), "{}", text);
        assert!(!text.contains("hostname"), "{}", text);
        assert!(text.contains("Server cvars end\n"), "{}", text);
    }

    #[test]
    fn print_server_vars_noop_when_inactive() {
        let mut sv = sv_multiplayer();
        let mut env = TestEnv::new();
        sv.log_print_server_vars(&mut env);
        assert!(env.console.is_empty());
    }

    #[test]
    fn log_close_writes_closed_line_then_drops_file() {
        let mut sv = sv_multiplayer();
        sv.log.active = TRUE;
        let mut env = TestEnv::new();
        let mut fs = TestFs::default();
        sv.log.file = fs.open_write("x.log");
        sv.log_printf_str(&mut env, "first\n");

        sv.log_close(&mut env);

        assert!(sv.log.file.is_none());
        let text = file_text(&fs, "x.log");
        assert!(text.contains("first\n"), "{}", text);
        assert!(text.contains("Log file closed\n"), "{}", text);
        // Повторный close — no-op.
        sv.log_close(&mut env);
        assert!(sv.log.file.is_none());
    }

    // --- Log_Open ---

    #[test]
    fn log_open_creates_first_free_file_and_announces() {
        let mut sv = sv_multiplayer();
        sv.log.active = TRUE;
        let mut env = TestEnv::new();
        let mut fs = TestFs::default();

        sv.log_open(&mut env, &mut fs);

        let path = "logs/L1205000.log";
        assert!(sv.log.file.is_some());
        assert!(env.console_text().contains(&format!("Server logging data to file {}\n", path)));
        let text = file_text(&fs, path);
        assert_eq!(
            text,
            "L 12/05/2026 - 09:08:07: Log file started (file \"logs/L1205000.log\") (game \"valve\") (version \"48/0.19.3/1234\")\n"
        );
    }

    #[test]
    fn log_open_skips_existing_files() {
        let mut sv = sv_multiplayer();
        sv.log.active = TRUE;
        let mut env = TestEnv::new();
        let mut fs = TestFs::default();
        fs.files.insert("logs/L1205000.log".into(), Rc::new(RefCell::new(b"old0".to_vec())));
        fs.files.insert("logs/L1205001.log".into(), Rc::new(RefCell::new(b"old1".to_vec())));

        sv.log_open(&mut env, &mut fs);

        assert!(sv.log.file.is_some());
        assert!(file_text(&fs, "logs/L1205002.log").contains("Log file started"));
        assert_eq!(file_text(&fs, "logs/L1205000.log"), "old0");
    }

    #[test]
    fn log_open_invalid_logsdir_falls_back_to_logs() {
        for bad in ["", "C:logs", "a/../b", ".."] {
            let mut sv = sv_multiplayer();
            sv.log.active = TRUE;
            let mut env = TestEnv::new();
            env.logsdir = bad.to_string();
            let mut fs = TestFs::default();
            sv.log_open(&mut env, &mut fs);
            assert!(fs.files.contains_key("logs/L1205000.log"), "logsdir={:?}", bad);
        }
        // Валидный logsdir используется как есть.
        let mut sv = sv_multiplayer();
        sv.log.active = TRUE;
        let mut env = TestEnv::new();
        env.logsdir = "mylogs".to_string();
        let mut fs = TestFs::default();
        sv.log_open(&mut env, &mut fs);
        assert!(fs.files.contains_key("mylogs/L1205000.log"));
    }

    #[test]
    fn log_open_mp_logfile_zero_logs_to_console_only() {
        let mut sv = sv_multiplayer();
        sv.log.active = TRUE;
        sv.cvars.mp_logfile = 0;
        let mut env = TestEnv::new();
        let mut fs = TestFs::default();
        sv.log_open(&mut env, &mut fs);
        assert_eq!(env.console_text(), "Server logging data to console.\n");
        assert!(sv.log.file.is_none());
        assert!(fs.files.is_empty());
    }

    #[test]
    fn log_open_onefile_keeps_existing_file() {
        let mut sv = sv_multiplayer();
        sv.log.active = TRUE;
        sv.cvars.sv_log_onefile = 1;
        let mut env = TestEnv::new();
        let mut fs = TestFs::default();
        sv.log.file = fs.open_write("already.log");

        sv.log_open(&mut env, &mut fs);

        assert_eq!(fs.files.len(), 1);
        assert!(env.console.is_empty());
    }

    #[test]
    fn log_open_exhaustion_disables_logging() {
        let mut sv = sv_multiplayer();
        sv.log.active = TRUE;
        let mut env = TestEnv::new();
        let mut fs = TestFs::default();
        for i in 0..1000 {
            fs.files.insert(
                format!("logs/L1205{:03}.log", i),
                Rc::new(RefCell::new(Vec::new())),
            );
        }
        sv.log_open(&mut env, &mut fs);
        assert_eq!(sv.log.active, FALSE);
        assert!(sv.log.file.is_none());
        assert!(env
            .console_text()
            .contains("Unable to open logfiles under logs/L1205\nLogging disabled\n"));
    }

    #[test]
    fn log_open_noop_when_inactive() {
        let mut sv = sv_multiplayer();
        let mut env = TestEnv::new();
        let mut fs = TestFs::default();
        sv.log_open(&mut env, &mut fs);
        assert!(env.console.is_empty());
        assert!(fs.files.is_empty());
    }

    #[test]
    fn log_open_closes_previous_file_first() {
        // mp_logfile=1, onefile=0: Log_Open вызывает Log_Close старого файла.
        let mut sv = sv_multiplayer();
        sv.log.active = TRUE;
        let mut env = TestEnv::new();
        let mut fs = TestFs::default();
        sv.log_open(&mut env, &mut fs);
        sv.log_open(&mut env, &mut fs);
        // Старый файл получил "Log file closed", новый — 000.log заново
        // (000 уже существует после первого open → будет 001).
        assert!(file_text(&fs, "logs/L1205000.log").contains("Log file closed\n"));
        assert!(file_text(&fs, "logs/L1205001.log").contains("Log file started"));
    }

    // --- SV_SetLogAddress_f ---

    #[test]
    fn set_log_address_usage_and_current() {
        let mut sv = sv_multiplayer();
        let mut env = TestEnv::new();
        sv.sv_set_log_address_f(&mut env, &["logaddress"]);
        assert_eq!(env.console_text(), "logaddress:  usage\nlogaddress ip port\n");

        sv.log.active = TRUE;
        sv.log.net_address = netadr_t::new("1.2.3.4:27015");
        env.console.clear();
        sv.sv_set_log_address_f(&mut env, &["logaddress", "1.2.3.4"]);
        assert_eq!(
            env.console_text(),
            "logaddress:  usage\nlogaddress ip port\ncurrent:  1.2.3.4:27015\n"
        );
    }

    #[test]
    fn set_log_address_bad_port() {
        let mut sv = sv_multiplayer();
        let mut env = TestEnv::new();
        sv.sv_set_log_address_f(&mut env, &["logaddress", "1.2.3.4", "abc"]);
        assert_eq!(env.console_text(), "logaddress:  must specify a valid port\n");
        assert_eq!(sv.log.network_logging, FALSE);
    }

    #[test]
    fn set_log_address_empty_ip() {
        let mut sv = sv_multiplayer();
        let mut env = TestEnv::new();
        sv.sv_set_log_address_f(&mut env, &["logaddress", "", "27015"]);
        assert_eq!(env.console_text(), "logaddress:  unparseable address\n");
    }

    #[test]
    fn set_log_address_unresolvable() {
        let mut sv = sv_multiplayer();
        let mut env = TestEnv::new();
        env.resolve = false;
        sv.sv_set_log_address_f(&mut env, &["logaddress", "nohost", "27015"]);
        assert_eq!(env.console_text(), "logaddress:  unable to resolve nohost:27015\n");
        assert_eq!(sv.log.network_logging, FALSE);
    }

    #[test]
    fn set_log_address_success() {
        let mut sv = sv_multiplayer();
        let mut env = TestEnv::new();
        sv.sv_set_log_address_f(&mut env, &["logaddress", "1.2.3.4", "27015"]);
        assert_eq!(sv.log.network_logging, TRUE);
        assert_eq!(sv.log.net_address.text, "1.2.3.4:27015");
        assert_eq!(env.console_text(), "logaddress:  1.2.3.4:27015\n");
    }

    // --- SV_ServerLog_f ---

    #[test]
    fn server_log_usage_states() {
        let mut sv = sv_multiplayer();
        let mut env = TestEnv::new();
        let mut fs = TestFs::default();
        sv.sv_server_log_f(&mut env, &mut fs, &["log"]);
        assert_eq!(env.console_text(), "usage:  log < on | off >\nnot currently logging\n");

        sv.log.active = TRUE;
        env.console.clear();
        sv.sv_server_log_f(&mut env, &mut fs, &["log"]);
        assert_eq!(env.console_text(), "usage:  log < on | off >\ncurrently logging\n");
    }

    #[test]
    fn server_log_unknown_parameter() {
        let mut sv = sv_multiplayer();
        let mut env = TestEnv::new();
        let mut fs = TestFs::default();
        sv.sv_server_log_f(&mut env, &mut fs, &["log", "maybe"]);
        assert_eq!(
            env.console_text(),
            "log:  unknown parameter maybe, 'on' and 'off' are valid\n"
        );
        assert_eq!(sv.log.active, FALSE);
    }

    #[test]
    fn server_log_on_then_off_roundtrip() {
        let mut sv = sv_multiplayer();
        let mut env = TestEnv::new();
        let mut fs = TestFs::default();

        sv.sv_server_log_f(&mut env, &mut fs, &["log", "ON"]); // Q_stricmp: регистр не важен
        assert_eq!(sv.log.active, TRUE);
        assert!(sv.log.file.is_some());
        assert!(file_text(&fs, "logs/L1205000.log").contains("Log file started"));

        sv.sv_server_log_f(&mut env, &mut fs, &["log", "Off"]);
        assert_eq!(sv.log.active, FALSE);
        assert!(sv.log.file.is_none());
        assert!(env.console_text().contains("Server logging disabled.\n"));
        assert!(file_text(&fs, "logs/L1205000.log").contains("Log file closed\n"));

        // off при выключенном логе — тишина (else if active).
        env.console.clear();
        sv.sv_server_log_f(&mut env, &mut fs, &["log", "off"]);
        assert!(env.console.is_empty());
    }

    // --- init cvars / помощники ---

    #[test]
    fn init_cvars_defaults_and_specs() {
        let c = log_init_cvars();
        assert_eq!((c.mp_logfile, c.mp_logecho, c.sv_log_singleplayer, c.sv_log_onefile), (1, 1, 0, 0));
        assert_eq!(LOG_CVAR_SPECS.len(), 4);
        assert_eq!(LOG_CVAR_SPECS[0].name, "mp_logfile");
        assert_eq!(LOG_CVAR_SPECS[0].default_value, "1");
        assert_eq!(LOG_CVAR_SPECS[0].flags, CVAR_ARCHIVE);
        assert_eq!(LOG_CVAR_SPECS[2].name, "sv_log_singleplayer");
        assert_eq!(LOG_CVAR_SPECS[3].help, "logs server information to only one file");
    }

    #[test]
    fn q_atoi_faithful() {
        assert_eq!(q_atoi("27015"), 27015);
        assert_eq!(q_atoi("27015abc"), 27015);
        assert_eq!(q_atoi(""), 0);
        assert_eq!(q_atoi("abc"), 0);
        assert_eq!(q_atoi("   42"), 42);
        assert_eq!(q_atoi("-7"), -7);
        assert_eq!(q_atoi("0x10"), 16);
        assert_eq!(q_atoi("-0xff"), -255);
        assert_eq!(q_atoi("0x"), 0);
        assert_eq!(q_atoi("'A"), 65);
        assert_eq!(q_atoi("+5"), 0); // '+' в C не обрабатывается
    }

    #[test]
    fn q_stricmp_cases() {
        assert_eq!(q_stricmp("off", "OFF"), 0);
        assert_eq!(q_stricmp("on", "on"), 0);
        assert_ne!(q_stricmp("on", "off"), 0);
        assert!(q_stricmp("a", "ab") < 0);
        assert!(q_stricmp("ab", "a") > 0);
    }

    #[test]
    fn com_fix_slashes_backslash_to_slash() {
        assert_eq!(com_fix_slashes(r"a\b\c"), "a/b/c");
        assert_eq!(com_fix_slashes("a/b"), "a/b");
        assert_eq!(com_fix_slashes(""), "");
        let mut s = r"x\y".to_string();
        com_fix_slashes_in_place(&mut s);
        assert_eq!(s, "x/y");
    }

    #[test]
    fn truncate_to_buffer_edges() {
        assert_eq!(truncate_to_buffer("abc", 4096), "abc");
        assert_eq!(truncate_to_buffer("abcdef", 4), "abc");
        assert_eq!(truncate_to_buffer("abcdef", 1), "");
        assert_eq!(truncate_to_buffer("abcdef", 0), "");
    }

    // --- реальный std-адаптер ФС ---

    #[test]
    fn std_log_fs_real_roundtrip() {
        let dir = std::env::temp_dir().join(format!("w2_b071_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.log");
        let path_s = path.to_str().unwrap().to_string();

        let mut fsx = StdLogFs;
        assert!(fsx.open_read(&path_s).is_none());
        {
            let mut sink = fsx.open_write(&path_s).unwrap();
            sink.write_bytes(b"hello\nworld\n");
        }
        assert_eq!(std::fs::read(&path).unwrap(), b"hello\nworld\n");
        assert!(fsx.open_read(&path_s).is_some());
        // "w" усекает.
        {
            let mut sink = fsx.open_write(&path_s).unwrap();
            sink.write_bytes(b"x");
        }
        assert_eq!(std::fs::read(&path).unwrap(), b"x");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
