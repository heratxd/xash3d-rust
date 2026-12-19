//! Порт `xash3d/engine/common/masterlist.c` (255 строк) — список
//! мастер-серверов и рассылка им пакетов.
//!
//! Ядро файла (`MasterList`, `add_master`, `send_to_masters`,
//! load/save `xashcomm.lst`) перенесено один-к-одному, включая
//! наблюдаемые quirks оригинала (задокументированы у мест).
//!
//! Wire-константы этого файла — только проброс непрозрачных байтов
//! в `NET_SendToMasters`. Точные форматы пакетов живут у вызывающих
//! (`cl_main.c` — scan-запрос клиента и разбор ответа `f`;
//! `sv_main.c` — heartbeat/shutdown сервера), поэтому они собраны
//! здесь как отдельные билдеры/парсеры с указанием источника.
//! Реально собирают/разбирают байты, без сокетов.
//!
//! Сокетные зависимости (`NET_StringToAdrNB`, `NET_SendPacket`)
//! заменены локальным трейтом [`DatagramSocket`] — dedup: при
//! объединении крейтов заменить на общий сетевой тракт движка.

/// `MAX_STRING` из common.h (размер `string[256]`).
pub const MAX_STRING: usize = 256;
/// Полезная длина адреса: `Q_strncpy(dst, addr, MAX_STRING)` оставляет
/// не больше 255 байт + NUL.
pub const MAX_ADDRESS_LEN: usize = MAX_STRING - 1;

/// `DEFAULT_PRIMARY_MASTER` (common/defaults.h:140).
pub const DEFAULT_PRIMARY_MASTER: &str = "ms.xash.su:27010";
/// `DEFAULT_SECONDARY_MASTER` (common/defaults.h:141).
pub const DEFAULT_SECONDARY_MASTER: &str = "ms2.xash.su:27010";

/// Файл списка, жёстко зашитый в C (`FS_LoadFile("xashcomm.lst")`).
pub const MASTERS_FILE: &str = "xashcomm.lst";

/// Usage из `NET_AddMaster_f` при `Cmd_Argc() != 2` (печатает вызывающий).
pub const ADDMASTER_USAGE: &str = "Usage: addmaster <address>\n";

/// Команды из `NET_InitMasters`: (имя, описание, restricted).
/// Регистрация в Cmd-системе движка — вне этого файла (NEEDS).
pub const COMMAND_SPECS: [(&str, &str, bool); 3] = [
    ("addmaster", "add address to masterserver list", true),
    ("clearmasters", "clear masterserver list", true),
    ("listmasters", "list masterservers", false),
];

// ---------------------------------------------------------------------------
// Минимальные сетевые типы (dedup)
// ---------------------------------------------------------------------------

/// Минимальный `netadr_t` (NA_IP ветка).
///
/// dedup: заменить общим типом адреса движка при объединении крейтов.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NetAdr {
    pub ip: [u8; 4],
    /// Host-значение порта (как после `pNtohs` в C).
    pub port: u16,
}

impl NetAdr {
    /// Разбор числового `"a.b.c.d:port"` (без DNS — этим занимается
    /// реализация [`DatagramSocket::resolve_nb`] в реальном тракте).
    pub fn parse_numeric(s: &str) -> Option<Self> {
        let (host, port) = s.rsplit_once(':')?;
        let port: u16 = port.parse().ok()?;
        let mut ip = [0u8; 4];
        for (i, part) in hostsplit4(host)?.iter().enumerate() {
            ip[i] = *part;
        }
        Some(Self { ip, port })
    }
}

fn hostsplit4(host: &str) -> Option<[u8; 4]> {
    let mut ip = [0u8; 4];
    let mut it = host.split('.');
    for slot in ip.iter_mut() {
        *slot = it.next()?.parse().ok()?;
    }
    if it.next().is_some() {
        return None;
    }
    Some(ip)
}

impl std::fmt::Display for NetAdr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}.{}.{}.{}:{}",
            self.ip[0], self.ip[1], self.ip[2], self.ip[3], self.port
        )
    }
}

/// Результат `NET_StringToAdrNB`: 1 = OK, 0 = не разрешился, 2 = ещё в пути.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolveNb {
    Ok(NetAdr),
    /// Код 0: в C — `MsgDev(D_INFO, "Can't resolve adr: %s\n")`.
    Failed,
    /// Код 2: резолв не завершён, мастер пропускается в этом вызове,
    /// вызывающий повторит (`wait = true`).
    InProgress,
}

impl ResolveNb {
    /// Маппинг числового кода C в enum (Ok требует уже готового адреса).
    pub fn from_c_code(code: i32, adr: Option<NetAdr>) -> Option<Self> {
        match code {
            1 => adr.map(Self::Ok),
            0 => Some(Self::Failed),
            2 => Some(Self::InProgress),
            _ => None,
        }
    }
}

/// Локальная замена сокетного тракта (`NET_SendPacket` /
/// `NET_StringToAdrNB` / приём датаграмм).
///
/// dedup: заменить общим сетевым трейтом при объединении крейтов.
/// `recv_datagram` в `masterlist.c` не используется (ответы мастеру
/// разбирает netchan-слой движка), но входит в контракт тракта.
pub trait DatagramSocket {
    /// `NET_StringToAdrNB(address)` — неблокирующий резолв.
    fn resolve_nb(&mut self, address: &str) -> ResolveNb;
    /// `NET_SendPacket(sock, len, data, adr)`; результат в C игнорируется.
    fn send_datagram(&mut self, dst: &NetAdr, data: &[u8]);
    /// Приём датаграммы; `None` — нет данных сейчас.
    fn recv_datagram(&mut self, buf: &mut [u8]) -> Option<(usize, NetAdr)>;
}

// ---------------------------------------------------------------------------
// Список мастеров (ядро masterlist.c)
// ---------------------------------------------------------------------------

/// `master_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Master {
    /// `string address` (`char[MAX_STRING]`), обрезан до 255 байт.
    pub address: String,
    /// Уже отправлено в текущем раунде рассылки.
    pub sent: bool,
    /// Писать ли в `xashcomm.lst` при сохранении.
    pub save: bool,
}

/// `struct masterlist_s ml` — связный список в C, здесь `Vec`
/// с порядком следования как append в хвост.
#[derive(Debug, Clone, Default)]
pub struct MasterList {
    masters: Vec<Master>,
    /// `ml.modified`: список менялся командой `addmaster`.
    /// В C сбрасывается только в `NET_LoadMasters`, после
    /// успешного сохранения НЕ сбрасывается (см. `save_masters`).
    pub modified: bool,
}

/// Отчёт `send_to_masters`: C возвращает только `wait`, а провал
/// резолва уходит в `MsgDev` — здесь он явный список адресов.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendReport {
    /// Вернуть `true` = "would block" (есть не разрешившиеся в срок).
    pub wait: bool,
    /// Адреса, по которым `Can't resolve adr` (порядок списка).
    pub failed: Vec<String>,
}

/// Итог `NET_SaveMasters`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveOutcome {
    /// `!modified`: `MsgDev(D_NOTE, "Master server list not changed\n")`.
    NotModified,
    Written,
    /// `FS_Open` не дал файл (`MsgDev(D_ERROR, "Couldn't write ...")`).
    IoError,
}

fn truncate_address(addr: &str) -> String {
    if addr.len() <= MAX_ADDRESS_LEN {
        return addr.to_string();
    }
    // Q_strncpy режет по байтам; по ASCII-адресам граница не важна,
    // для UTF-8 не ломаем символ.
    let mut end = MAX_ADDRESS_LEN;
    while !addr.is_char_boundary(end) {
        end -= 1;
    }
    addr[..end].to_string()
}

impl MasterList {
    pub fn new() -> Self {
        Self {
            masters: Vec::new(),
            modified: false,
        }
    }

    pub fn masters(&self) -> &[Master] {
        &self.masters
    }

    pub fn len(&self) -> usize {
        self.masters.len()
    }

    pub fn is_empty(&self) -> bool {
        self.masters.is_empty()
    }

    /// `NET_AddMaster(addr, save)` — append в хвост.
    ///
    /// Quirk оригинала (сохранён сознательно): цикл dedup
    /// `for (last = ml.list; last && last->next; last = last->next)`
    /// проверяет все узлы, КРОМЕ хвостового. Дубль хвостового
    /// (в т.ч. единственного) элемента не детектируется и
    /// добавляется повторно. Сравнение — полного `addr` с уже
    /// обрезанными хранёнными строками, как в C.
    pub fn add_master(&mut self, addr: &str, save: bool) {
        let mut i = 0;
        while i < self.masters.len() {
            if i + 1 >= self.masters.len() {
                break; // последний узел цикл C не проверяет
            }
            if self.masters[i].address == addr {
                return; // already exists
            }
            i += 1;
        }
        self.masters.push(Master {
            address: truncate_address(addr),
            sent: false,
            save,
        });
    }

    /// `NET_AddMaster_f`: `argv` включает имя команды, нужен ровно один
    /// аргумент. При неверном числе — `false` (вызывающий печатает
    /// [`ADDMASTER_USAGE`]); при верном `modified = true` всегда,
    /// даже если адрес оказался дублем (как в C).
    pub fn add_master_cmd(&mut self, argv: &[&str]) -> bool {
        if argv.len() != 2 {
            return false;
        }
        self.add_master(argv[1], true); // save them into config
        self.modified = true; // save config
        true
    }

    /// `NET_ClearMasters_f`: освободить все узлы.
    /// `modified` в C не трогается — сохранено.
    pub fn clear_masters(&mut self) {
        self.masters.clear();
    }

    /// `NET_ListMasters_f`: точный текст вывода (`Msg` построчно в C).
    pub fn list_masters(&self) -> String {
        let mut s = String::from("Master servers\n=============\n");
        for (i, m) in self.masters.iter().enumerate() {
            s.push_str(&format!("{}\t{}\n", i + 1, m.address));
        }
        s
    }

    /// `NET_SendToMasters(sock, len, data)`: разослать `data` всем
    /// не помеченным `sent` мастерам.
    ///
    /// Семантика флагов как в C:
    /// - resolve fail (0): адрес в `failed` (лог `Can't resolve adr`),
    ///   узел помечается `sent`;
    /// - resolve in-progress (2): `sent = false`, `wait = true`,
    ///   пакет этому мастеру не шлётся;
    /// - resolve OK (1): `sent = true`, пакет отправлен через сокет.
    ///
    /// Если никто не в ожидании (`!wait`) — все `sent` сбрасываются,
    /// иначе уже отправленным флаги остаются для следующего вызова.
    /// Возврат — `wait` ("would block").
    pub fn send_to_masters_report<S: DatagramSocket>(
        &mut self,
        sock: &mut S,
        data: &[u8],
    ) -> SendReport {
        let mut wait = false;
        let mut failed = Vec::new();
        for m in self.masters.iter_mut() {
            if m.sent {
                continue;
            }
            match sock.resolve_nb(&m.address) {
                ResolveNb::Failed => {
                    failed.push(m.address.clone());
                    m.sent = true;
                }
                ResolveNb::InProgress => {
                    m.sent = false;
                    wait = true;
                }
                ResolveNb::Ok(adr) => {
                    m.sent = true;
                    sock.send_datagram(&adr, data);
                }
            }
        }
        if !wait {
            for m in self.masters.iter_mut() {
                m.sent = false;
            }
        }
        SendReport { wait, failed }
    }

    /// Точная сигнатура C (только `wait`); детали — в
    /// [`MasterList::send_to_masters_report`].
    pub fn send_to_masters<S: DatagramSocket>(&mut self, sock: &mut S, data: &[u8]) -> bool {
        self.send_to_masters_report(sock, data).wait
    }

    /// `NET_LoadMasters` по уже загруженному содержимому файла.
    /// `None` = `FS_LoadFile` вернул NULL (файла нет): только лог
    /// `Cannot load xashcomm.lst`, список и `modified` не тронуты.
    /// При `Some` — токены `"master" <addr>`, в конце `modified = false`.
    ///
    /// Quirk: `master` последним токеном без адреса — C берёт
    /// пустой токен (`COM_ParseFile` на EOF) и добавляет пустой
    /// адрес. Сохранено (`unwrap_or_default`).
    pub fn load_masters(&mut self, data: Option<&[u8]>) -> bool {
        let Some(data) = data else {
            return false;
        };
        let mut pos = 0usize;
        while let Some(token) = next_token(data, &mut pos) {
            if token == "master" {
                let addr = next_token(data, &mut pos).unwrap_or_default();
                self.add_master(&addr, true);
            }
        }
        self.modified = false;
        true
    }

    /// Обёртка над файлом: чтение через std::fs, ошибка чтения =
    /// отсутствующий файл (`FS_LoadFile` NULL), как в C.
    pub fn load_masters_from_path(&mut self, path: &str) -> bool {
        match std::fs::read(path) {
            Ok(data) => self.load_masters(Some(&data)),
            Err(_) => self.load_masters(None),
        }
    }

    /// Содержимое для `NET_SaveMasters`: только узлы с `save = true`,
    /// строка `"master %s\n"`. `None` при `!modified` (ничего не писать).
    ///
    /// Quirk: в C `modified` после сохранения НЕ сбрасывается —
    /// следующий вызов снова перепишет файл. Сохранено.
    pub fn save_masters(&self) -> Option<String> {
        if !self.modified {
            return None;
        }
        let mut s = String::new();
        for m in &self.masters {
            if m.save {
                s.push_str(&format!("master {}\n", m.address));
            }
        }
        Some(s)
    }

    /// Запись в файл по образцу `FS_Open("xashcomm.lst", "w")` + печать.
    pub fn save_masters_to_path(&self, path: &str) -> SaveOutcome {
        match self.save_masters() {
            None => SaveOutcome::NotModified,
            Some(content) => match std::fs::write(path, content) {
                Ok(()) => SaveOutcome::Written,
                Err(_) => SaveOutcome::IoError,
            },
        }
    }

    /// `NET_InitMasters` без регистрации команд (см. [`COMMAND_SPECS`]):
    /// дефолты всегда в списке (`save = false`), затем загрузка файла.
    pub fn init_masters(&mut self, file_data: Option<&[u8]>) {
        self.add_master(DEFAULT_PRIMARY_MASTER, false);
        self.add_master(DEFAULT_SECONDARY_MASTER, false);
        self.load_masters(file_data);
    }
}

// ---------------------------------------------------------------------------
// COM_ParseFile (минимум, нужный NET_LoadMasters)
// ---------------------------------------------------------------------------

fn is_single_char_token(c: u8) -> bool {
    // '{' '}' ')' '(' '\'' ','
    matches!(c, b'{' | b'}' | b')' | b'(' | b'\'' | b',')
}

/// Один токен по правилам `COM_ParseFile` (common.c): пропуск
/// пробелов (`<= ' '`, байт 0 = EOF) и `//`-комментариев, quoted
/// строки с `\"`, односимвольные токены `{ } ( ) ' ,`, иначе
/// обычное слово до пробела/односимвольного токена.
/// `None` — конец данных (в C там NULL и пустой токен).
pub fn next_token(data: &[u8], pos: &mut usize) -> Option<String> {
    // skipwhite (+ повтор после комментария)
    loop {
        while *pos < data.len() {
            let c = data[*pos];
            if c == 0 {
                return None;
            }
            if c <= b' ' {
                *pos += 1;
                continue;
            }
            break;
        }
        if *pos >= data.len() {
            return None;
        }
        if data[*pos] == b'/' && *pos + 1 < data.len() && data[*pos + 1] == b'/' {
            while *pos < data.len() && data[*pos] != b'\n' {
                *pos += 1;
            }
            continue;
        }
        break;
    }

    let c = data[*pos];
    if c == b'"' {
        *pos += 1;
        let mut token: Vec<u8> = Vec::new();
        loop {
            if *pos >= data.len() {
                return Some(String::from_utf8_lossy(&token).into_owned());
            }
            let ch = data[*pos];
            *pos += 1;
            if ch == b'\\' && *pos < data.len() && data[*pos] == b'"' {
                token.push(b'"');
                *pos += 1;
                continue;
            }
            if ch == b'"' {
                return Some(String::from_utf8_lossy(&token).into_owned());
            }
            token.push(ch);
        }
    }

    if is_single_char_token(c) {
        *pos += 1;
        return Some((c as char).to_string());
    }

    // regular word
    let mut token: Vec<u8> = Vec::new();
    loop {
        token.push(data[*pos]);
        *pos += 1;
        if *pos >= data.len() {
            break;
        }
        let nc = data[*pos];
        if is_single_char_token(nc) || nc <= 32 {
            break;
        }
    }
    Some(String::from_utf8_lossy(&token).into_owned())
}

// ---------------------------------------------------------------------------
// Wire-форматы вызывающих (cl_main.c / sv_main.c)
// ---------------------------------------------------------------------------

/// Heartbeat сервера мастеру: `Master_Add` шлёт `"q\xFF"` (sv_main.c:715).
pub const HEARTBEAT_PACKET: [u8; 2] = [b'q', 0xFF];

/// Shutdown-уведомление: `Master_Shutdown` шлёт `"\x62\x0A"` (sv_main.c:755).
pub const SHUTDOWN_PACKET: [u8; 2] = [0x62, 0x0A];

/// Префикс scan-запроса клиента: `MS_SCAN_REQUEST "1\xFF" "0.0.0.0:0\0"`
/// (cl_main.c:1227). 12 байт; `sizeof` в C — 13 (с неявным NUL, с
/// которого начинается infostring).
pub const MS_SCAN_PREFIX: &[u8; 12] = b"1\xFF0.0.0.0:0\x00";

/// Ёмкость инфо-части scan-запроса: `512 - sizeof(MS_SCAN_REQUEST)`.
const SCAN_INFO_CAPACITY: usize = 512 - 13;

/// Добавление `\<key>\<value>` в infostring по правилам
/// `Info_SetValueForKey`/`Info_SetValueForStarKey` (infostring.c):
/// `*`-ключи, `\` в ключе/значении, `;` в ключе, `"` в ключе/значении
/// и длина >= 64 отклоняются; пустое значение = удаление ключа
/// (на свежей строке — no-op). При переполнении C вытесняет наименее
/// важные ключи — здесь просто отказ добавить; для фиксированных
/// ключей nat/gamedir/clver со значениями < 64 это недостижимо
/// (макс. 3 * 128 < 499).
fn append_info_value(info: &mut Vec<u8>, key: &str, value: &str) -> bool {
    if key.starts_with('*') {
        return false;
    }
    if key.contains('\\') || value.contains('\\') {
        return false;
    }
    if key.contains(';') {
        return false;
    }
    if key.contains('"') || value.contains('"') {
        return false;
    }
    // MAX_INFO_KEY / MAX_INFO_VALUE = 64, проверка C: > 63 — отказ.
    if key.len() > 63 || value.len() > 63 {
        return false;
    }
    if value.is_empty() {
        return true; // just clear variable
    }
    let new = format!("\\{}\\{}", key, value);
    if info.len() + new.len() > SCAN_INFO_CAPACITY {
        return false;
    }
    // "only copy ascii values": байты >= 32 (после & 255) как в C.
    for &b in new.as_bytes() {
        let c = b & 255;
        if c >= 32 {
            info.push(c);
        }
    }
    true
}

/// `CL_InternetServers_f` (cl_main.c:1234): пакет мастеру
/// = `MS_SCAN_REQUEST` + infostring (`nat`, `gamedir`, `clver`) +
/// завершающий NUL инфостроки (длина отправки в C —
/// `sizeof(MS_SCAN_REQUEST) + strlen(info)`, т.е. NUL включён).
pub fn build_scan_request(nat: &str, gamedir: &str, clver: &str) -> Vec<u8> {
    let mut info: Vec<u8> = Vec::new();
    append_info_value(&mut info, "nat", nat);
    append_info_value(&mut info, "gamedir", gamedir);
    append_info_value(&mut info, "clver", clver);
    let mut out = Vec::with_capacity(MS_SCAN_PREFIX.len() + info.len() + 1);
    out.extend_from_slice(MS_SCAN_PREFIX.as_slice());
    out.extend_from_slice(&info);
    out.push(0);
    out
}

/// Один сервер из ответа мастера (`NA_IP` запись cl_main.c:1812).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerAddr {
    pub ip: [u8; 4],
    /// Host-значение порта.
    pub port: u16,
}

impl std::fmt::Display for ServerAddr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}.{}.{}.{}:{}",
            self.ip[0], self.ip[1], self.ip[2], self.ip[3], self.port
        )
    }
}

/// Разбор бинарного хвоста ответа `f` (cl_main.c:1807-1826):
/// записи по 6 байт — 4 байта IP подряд, 2 байта порта.
/// Запись с портом 0 — терминатор (дальше не читаем), неполный
/// хвост игнорируется (в C это overflow → port 0 → break).
///
/// Порядок порта: в C `servadr.port = BF_ReadShort(msg)` — чтение
/// битстрима даёт LE-интерпретацию, а поле `port` в `netadr_t`
/// хранится big-endian (`pNtohs` при печати). Двойной своп
/// сокращается до network-byte-order на проводе, что и берём тут.
pub fn parse_serverlist_entries(payload: &[u8]) -> Vec<ServerAddr> {
    let mut out = Vec::new();
    for chunk in payload.chunks_exact(6) {
        let port = u16::from_be_bytes([chunk[4], chunk[5]]);
        if port == 0 {
            break;
        }
        out.push(ServerAddr {
            ip: [chunk[0], chunk[1], chunk[2], chunk[3]],
            port,
        });
    }
    out
}

/// Полный connectionless-ответ мастера: `\xFF\xFF\xFF\xFF` + строка
/// до `\n` (первый токен — `"f"`, `BF_ReadStringLine` в C) +
/// бинарные записи [`parse_serverlist_entries`].
/// `None`, если префикс/токен не совпали или нет `\n`.
pub fn parse_serverlist_reply(data: &[u8]) -> Option<Vec<ServerAddr>> {
    if data.len() < 4 || data[..4] != [0xFF; 4] {
        return None;
    }
    let rest = &data[4..];
    let nl = rest.iter().position(|&b| b == b'\n')?;
    let line = String::from_utf8_lossy(&rest[..nl]);
    if line.split_whitespace().next()? != "f" {
        return None;
    }
    Some(parse_serverlist_entries(&rest[nl + 1..]))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Clone, Copy, PartialEq)]
    enum Mode {
        Ok,
        Fail,
        Pending,
    }

    struct MockSock {
        modes: HashMap<String, Mode>,
        sent: Vec<(NetAdr, Vec<u8>)>,
        resolved: Vec<String>,
    }

    impl MockSock {
        fn new(pairs: &[(&str, Mode)]) -> Self {
            Self {
                modes: pairs.iter().map(|(a, m)| (a.to_string(), *m)).collect(),
                sent: Vec::new(),
                resolved: Vec::new(),
            }
        }
    }

    impl DatagramSocket for MockSock {
        fn resolve_nb(&mut self, address: &str) -> ResolveNb {
            self.resolved.push(address.to_string());
            match self.modes.get(address).copied().unwrap_or(Mode::Ok) {
                Mode::Ok => ResolveNb::Ok(
                    NetAdr::parse_numeric(address)
                        .unwrap_or(NetAdr { ip: [1, 1, 1, 1], port: 27010 }),
                ),
                Mode::Fail => ResolveNb::Failed,
                Mode::Pending => ResolveNb::InProgress,
            }
        }
        fn send_datagram(&mut self, dst: &NetAdr, data: &[u8]) {
            self.sent.push((*dst, data.to_vec()));
        }
        fn recv_datagram(&mut self, _buf: &mut [u8]) -> Option<(usize, NetAdr)> {
            None
        }
    }

    #[test]
    fn scan_request_exact_bytes() {
        let pkt = build_scan_request("1", "valve", "1.0");
        let mut expected: Vec<u8> = Vec::new();
        expected.extend_from_slice(b"1\xFF0.0.0.0:0\x00");
        expected.extend_from_slice(b"\\nat\\1\\gamedir\\valve\\clver\\1.0");
        expected.push(0); // NUL инфостроки входит в длину отправки C
        assert_eq!(pkt, expected);
    }

    #[test]
    fn scan_request_rejects_bad_values_like_infostring() {
        // значение с '\\' отклоняется целиком, ключ пропускается
        let pkt = build_scan_request("1", "va\\lve", "");
        assert_eq!(pkt, build_scan_request("1", "", ""));
        // пустое значение = no-op (в C — удаление ключа)
        let mut expected: Vec<u8> = Vec::new();
        expected.extend_from_slice(b"1\xFF0.0.0.0:0\x00\\nat\\1");
        expected.push(0);
        assert_eq!(pkt, expected);
    }

    #[test]
    fn heartbeat_and_shutdown_exact_bytes() {
        assert_eq!(HEARTBEAT_PACKET, [b'q', 0xFF]);
        assert_eq!(SHUTDOWN_PACKET, [0x62, 0x0A]);
    }

    #[test]
    fn serverlist_entries_parse_and_terminator() {
        // 127.0.0.1:27015 (порт BE), затем терминатор port=0, затем мусор
        let mut payload: Vec<u8> = vec![127, 0, 0, 1, 0x69, 0x87];
        payload.extend_from_slice(&[9, 9, 9, 9, 0, 0]);
        payload.extend_from_slice(&[1, 2, 3, 4, 0x12, 0x34]);
        let got = parse_serverlist_entries(&payload);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].ip, [127, 0, 0, 1]);
        assert_eq!(got[0].port, 27015);
        assert_eq!(got[0].to_string(), "127.0.0.1:27015");
        // неполный хвост игнорируется
        assert_eq!(parse_serverlist_entries(&[1, 2, 3]).len(), 0);
    }

    #[test]
    fn serverlist_reply_datagram() {
        let mut data: Vec<u8> = vec![0xFF, 0xFF, 0xFF, 0xFF];
        data.extend_from_slice(b"f\n");
        data.extend_from_slice(&[10, 0, 0, 2, 0x69, 0x87]);
        let got = parse_serverlist_reply(&data).unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].port, 27015);
        // не тот токен / нет префикса
        assert_eq!(parse_serverlist_reply(b"\xFF\xFF\xFF\xFFx\n"), None);
        assert_eq!(parse_serverlist_reply(b"f\n"), None);
        assert_eq!(parse_serverlist_reply(b"\xFF\xFF\xFF\xFFf"), None);
    }

    #[test]
    fn add_master_dedup_except_tail_quirk() {
        let mut ml = MasterList::new();
        ml.add_master("a:1", true);
        ml.add_master("b:2", true);
        // дубль НЕ хвостового детектируется
        ml.add_master("a:1", true);
        assert_eq!(ml.len(), 2);
        // дубль хвостового НЕ детектируется (баг оригинала)
        ml.add_master("b:2", true);
        assert_eq!(ml.len(), 3);
        assert_eq!(ml.masters()[2].address, "b:2");
        // единственный элемент — он же хвост: дубль тоже проходит
        let mut one = MasterList::new();
        one.add_master("only:1", false);
        one.add_master("only:1", false);
        assert_eq!(one.len(), 2);
    }

    #[test]
    fn add_master_truncates_to_255() {
        let mut ml = MasterList::new();
        ml.add_master(&"x".repeat(300), true);
        assert_eq!(ml.masters()[0].address.len(), 255);
    }

    #[test]
    fn send_to_masters_wait_and_sent_flags() {
        let mut ml = MasterList::new();
        ml.add_master("10.0.0.1:27010", false);
        ml.add_master("bad.invalid:27010", false);
        ml.add_master("10.0.0.3:27010", false);
        let mut sock = MockSock::new(&[
            ("10.0.0.1:27010", Mode::Ok),
            ("bad.invalid:27010", Mode::Fail),
            ("10.0.0.3:27010", Mode::Pending),
        ]);
        let rep = ml.send_to_masters_report(&mut sock, &HEARTBEAT_PACKET);
        assert!(rep.wait);
        assert_eq!(rep.failed, vec!["bad.invalid:27010".to_string()]);
        assert_eq!(sock.sent.len(), 1);
        assert_eq!(sock.sent[0].0.to_string(), "10.0.0.1:27010");
        assert_eq!(sock.sent[0].1, HEARTBEAT_PACKET.to_vec());
        // при wait sent-флаги ушедших сохранены, ожидающий — false
        assert!(ml.masters()[0].sent);
        assert!(ml.masters()[1].sent);
        assert!(!ml.masters()[2].sent);

        // второй заход: уходит только третий, sent уже не важен,
        // wait=false => все флаги сброшены
        sock.modes
            .insert("10.0.0.3:27010".to_string(), Mode::Ok);
        let rep2 = ml.send_to_masters_report(&mut sock, &HEARTBEAT_PACKET);
        assert!(!rep2.wait);
        assert_eq!(sock.sent.len(), 2);
        assert_eq!(sock.sent[1].0.to_string(), "10.0.0.3:27010");
        assert!(ml.masters().iter().all(|m| !m.sent));
    }

    #[test]
    fn send_to_masters_empty_list_no_wait() {
        let mut ml = MasterList::new();
        let mut sock = MockSock::new(&[]);
        assert!(!ml.send_to_masters(&mut sock, b"x"));
        assert!(sock.sent.is_empty());
    }

    #[test]
    fn load_and_save_roundtrip() {
        let mut ml = MasterList::new();
        ml.init_masters(None);
        assert_eq!(ml.len(), 2);
        assert_eq!(ml.masters()[0].address, DEFAULT_PRIMARY_MASTER);
        assert!(!ml.masters()[0].save);
        // файл отсутствует: modified не тронут (false после init без файла)
        assert!(!ml.modified);

        let file = b"// comment\nmaster 10.0.0.9:27010\nother junk\nmaster \"10.0.0.10:27011\"\n";
        assert!(ml.load_masters(Some(file.as_slice())));
        assert_eq!(ml.len(), 4);
        assert!(ml.masters()[2].save);
        assert_eq!(ml.masters()[3].address, "10.0.0.10:27011");
        assert!(!ml.modified);
        // не менялся — писать нечего
        assert_eq!(ml.save_masters(), None);

        // addmaster ставит modified, даже дубль не-хвостового
        assert!(ml.add_master_cmd(&["addmaster", "10.0.0.11:27012"]));
        assert!(ml.modified);
        assert!(!ml.add_master_cmd(&["addmaster"]));
        assert!(!ml.add_master_cmd(&["addmaster", "a", "b"]));

        let saved = ml.save_masters().unwrap();
        assert_eq!(
            saved,
            "master 10.0.0.9:27010\nmaster 10.0.0.10:27011\nmaster 10.0.0.11:27012\n"
        );
        // дефолты (save=false) в файл не попадают, modified не сброшен (quirk C)
        assert!(ml.modified);
        assert_eq!(ml.save_masters().unwrap(), saved);
    }

    #[test]
    fn load_trailing_master_adds_empty_quirk() {
        let mut ml = MasterList::new();
        assert!(ml.load_masters(Some(b"master".as_slice())));
        assert_eq!(ml.len(), 1);
        assert_eq!(ml.masters()[0].address, "");
    }

    #[test]
    fn list_masters_format_and_clear() {
        let mut ml = MasterList::new();
        ml.add_master("m1:1", false);
        ml.add_master("m2:2", false);
        assert_eq!(ml.list_masters(), "Master servers\n=============\n1\tm1:1\n2\tm2:2\n");
        ml.modified = true;
        ml.clear_masters();
        assert!(ml.is_empty());
        assert!(ml.modified); // clear в C modified не трогает
    }

    #[test]
    fn token_rules() {
        let data = b"  // hi\n\"a b\" x{y} '' ,z";
        let mut pos = 0usize;
        assert_eq!(next_token(data, &mut pos).as_deref(), Some("a b"));
        assert_eq!(next_token(data, &mut pos).as_deref(), Some("x"));
        assert_eq!(next_token(data, &mut pos).as_deref(), Some("{"));
        assert_eq!(next_token(data, &mut pos).as_deref(), Some("y"));
        assert_eq!(next_token(data, &mut pos).as_deref(), Some("}"));
        // '' — quoted-пустая не парсится так: ' это single-char токен
        assert_eq!(next_token(data, &mut pos).as_deref(), Some("'"));
        assert_eq!(next_token(data, &mut pos).as_deref(), Some("'"));
        assert_eq!(next_token(data, &mut pos).as_deref(), Some(","));
        assert_eq!(next_token(data, &mut pos).as_deref(), Some("z"));
        assert_eq!(next_token(data, &mut pos), None);
    }
}
