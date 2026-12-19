//! Порт `engine/server/sv_filter.c` (456 строк) — серверный ID/IP-фильтр
//! (бан-листы по unique-id и по IP с маской).
//!
//! Соответствие C -> Rust:
//! - глобальные списки `ipfilter`/`cidfilter` -> [`ServerFilter`]
//!   (`Vec`, индекс 0 = голова списка, новые записи вставляются в голову,
//!   как `filter->next = list; list = filter` в C);
//! - `host.realtime` -> параметр `realtime: f32` у каждой проверки/команды;
//! - `Cmd_Argv`/`Cmd_AddCommand`/`Msg`/`FS_*` -> явные аргументы и
//!   возвращаемые строки/исходы (см. `SUMMARY.md`, секция NEEDS);
//! - `svs.clients`/`SV_ClientById`/`Info_ValueForKey(cl->useragent,"i")`
//!   -> срез [`BanClient`] + локальный [`info_value_for_key`].
//!
//! Сравнение адресов повторяет C бит-в-бит:
//! `full_ip = ip[0]<<24 | ip[1]<<16 | ip[2]<<8 | ip[3]`,
//! матч фильтра: `(full_ip & mask) == (filter.ip & mask)`.
//! Сохранены и наблюдаемые quirks оригинала (см. [`ServerFilter::check_id`]
//! и [`ServerFilter::check_ip_packed`]): `len` для `Q_strncmp` считается
//! до purge-цикла просроченных записей и не пересчитывается, а purge
//! последней записи списка сразу возвращает `false`.

// ---------------------------------------------------------------------------
// DEDUP(NETADDR): локальный минимум `netadr_t` из `common/netadr.h`
// (нужны только `ip[4]` для SV_CheckIP). При интеграции заменить общим
// типом сетевого адреса движка.
// ---------------------------------------------------------------------------

/// `netadrtype_t` (common/netadr.h).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum NetAddrType {
    Unused = 0,
    Loopback = 1,
    Broadcast = 2,
    Ip = 3,
    Ipx = 4,
    BroadcastIpx = 5,
}

/// `netadr_t` (common/netadr.h): `type`, `ip[4]`, `ipx[10]`, `port`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NetAddr {
    pub typ: NetAddrType,
    pub ip: [u8; 4],
    pub ipx: [u8; 10],
    pub port: u16,
}

impl Default for NetAddr {
    fn default() -> Self {
        NetAddr {
            typ: NetAddrType::Unused,
            ip: [0; 4],
            ipx: [0; 10],
            port: 0,
        }
    }
}

impl NetAddr {
    pub const fn ipv4(ip: [u8; 4], port: u16) -> Self {
        NetAddr {
            typ: NetAddrType::Ip,
            ip,
            ipx: [0; 10],
            port,
        }
    }

    /// Запаковка как в `SV_CheckIP`: `ip[0]<<24 | ip[1]<<16 | ip[2]<<8 | ip[3]`.
    pub const fn pack_ip(&self) -> u32 {
        ip_bytes_to_u32(self.ip)
    }
}

impl NetAddrType {
    pub const fn from_raw(v: u32) -> Self {
        match v {
            0 => NetAddrType::Unused,
            1 => NetAddrType::Loopback,
            2 => NetAddrType::Broadcast,
            3 => NetAddrType::Ip,
            4 => NetAddrType::Ipx,
            _ => NetAddrType::BroadcastIpx,
        }
    }
}

/// `ip[0]<<24 | ip[1]<<16 | ip[2]<<8 | ip[3]` (SV_CheckIP / StringToIP:end).
pub const fn ip_bytes_to_u32(ip: [u8; 4]) -> u32 {
    ((ip[0] as u32) << 24) | ((ip[1] as u32) << 16) | ((ip[2] as u32) << 8) | (ip[3] as u32)
}

/// Макрос `IPARGS(ip)` из C: четыре октета одним tuple.
pub const fn ip_args(ip: u32) -> [u32; 4] {
    [(ip >> 24) & 0xFF, (ip >> 16) & 0xFF, (ip >> 8) & 0xFF, ip & 0xFF]
}

// ---------------------------------------------------------------------------
// DEDUP(Q_ATOF/Q_ATOI/INFO): локальные минимумы хелперов из crtlib.c /
// infostring.c, нужных только командам этого файла. При интеграции
// заменить общими.
// ---------------------------------------------------------------------------

/// `Q_atof`: парсит десятичный префикс (пробелы, знак, дробь, экспонента),
/// без цифр возвращает 0.0.
pub fn q_atof(s: &str) -> f32 {
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() && b[i].is_ascii_whitespace() {
        i += 1;
    }
    let start = i;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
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
        if j < b.len() && (b[j] == b'-' || b[j] == b'+') {
            j += 1;
        }
        let mut exp_digits = false;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
            exp_digits = true;
        }
        if exp_digits {
            i = j;
        }
    }
    s[start..i].parse::<f32>().unwrap_or(0.0)
}

/// `Q_atoi` (вариант, нужный здесь): пропуск `' '`, знак `-`, десятичные
/// цифры до первой не-цифры, арифметика с wrap как в C `int`.
pub fn q_atoi(s: &str) -> i32 {
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() && b[i] == b' ' {
        i += 1;
    }
    let mut sign: i32 = 1;
    if i < b.len() && b[i] == b'-' {
        sign = -1;
        i += 1;
    }
    let mut val: i32 = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        val = val.wrapping_mul(10).wrapping_add((b[i] - b'0') as i32);
        i += 1;
    }
    sign.wrapping_mul(val)
}

/// `Info_ValueForKey`: ищет пару `\key\value\...`, возвращает значение
/// или пустую строку. Разделитель после ключа/значения пропускается
/// безусловно (как `s++` в C), конец строки внутри пары -> "".
pub fn info_value_for_key(info: &str, key: &str) -> String {
    let b = info.as_bytes();
    let mut p = 0usize;
    if p < b.len() && b[p] == b'\\' {
        p += 1;
    }
    loop {
        let ks = p;
        while p < b.len() && b[p] != b'\\' && b[p] != b'\n' {
            p += 1;
        }
        if p >= b.len() {
            return String::new();
        }
        let cur_key = &info[ks..p];
        p += 1; // пропуск разделителя (в C безусловно)
        let vs = p;
        while p < b.len() && b[p] != b'\\' && b[p] != b'\n' {
            p += 1;
        }
        if cur_key == key {
            return info[vs..p].to_string();
        }
        if p >= b.len() {
            return String::new();
        }
        p += 1; // пропуск разделителя перед следующей парой
    }
}

/// `Q_strncmp(a, b, n) == 0` с чтением NUL за концом короткой строки,
/// как в C (важно для stale-`len` в `SV_CheckID`).
fn q_strncmp_eq(a: &[u8], b: &[u8], n: usize) -> bool {
    for i in 0..n {
        let av = a.get(i).copied().unwrap_or(0);
        let bv = b.get(i).copied().unwrap_or(0);
        if av != bv {
            return false;
        }
        if av == 0 {
            return true;
        }
    }
    true
}

fn has_prefix_ci(s: &str, prefix: &str) -> bool {
    s.len() >= prefix.len()
        && s.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

// ---------------------------------------------------------------------------
// Записи списков (ipfilter_t / cidfilter_t)
// ---------------------------------------------------------------------------

/// `ipfilter_t`. Поле `time` в C никогда не выставляется (Mem_Alloc
/// зануляет) — при добавлении остаётся 0.0, как в оригинале.
#[derive(Debug, Clone, PartialEq)]
pub struct IpFilter {
    pub time: f32,
    /// 0.0 = permanent (-1 в комментарии C); иначе realtime-дедлайн.
    pub end_time: f32,
    pub mask: u32,
    pub ip: u32,
    /// Внутренняя идентичность узла для pointer-семантики обходов
    /// (в C — сам указатель на узел при удалении "текущего" из purge).
    seq: u64,
}

/// `cidfilter_t`; `id` — `string` (char[256]), при записи обрезается
/// до 255 байт, как `Q_strncpy(..., sizeof(id))`.
#[derive(Debug, Clone, PartialEq)]
pub struct CidFilter {
    pub end_time: f32,
    pub id: String,
    seq: u64,
}

/// Минимум `sv_client_t`, нужный командам фильтра: `userid`,
/// `useragent` (infostring) и активность (`state != 0` в SV_ClientById).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BanClient {
    pub userid: i32,
    pub useragent: String,
    pub active: bool,
}

impl BanClient {
    pub fn new(userid: i32, useragent: &str) -> Self {
        BanClient {
            userid,
            useragent: useragent.to_string(),
            active: true,
        }
    }
}

// ---------------------------------------------------------------------------
// Исходы команд (в C — Msg/MsgDev + ранние return)
// ---------------------------------------------------------------------------

pub const BANID_USAGE: &str =
    "Usage: banid <minutes> <#userid or unique id>\n0 minutes for permanent ban\n";
pub const ADDIP_USAGE: &str = "Usage: addip <minutes> <ip> [mask]\n0 minutes for permanent ban\n";
pub const REMOVEIP_USAGE: &str = "Usage: removeip <ip> [mask]\n";
pub const REMOVEID_USAGE: &str = "Usage: removeid <#slotnumber or uniqueid>\n";

#[derive(Debug, Clone, PartialEq)]
pub enum BanIdOutcome {
    Banned {
        id: String,
        end_time: f32,
        /// userid разрешённого клиента (Cmd-аргумент `kick` в C).
        client_userid: Option<i32>,
        /// В C: `MsgDev(D_WARN, "banid: no such player\n")`, после чего
        /// выполнение продолжается с исходным id.
        warn_no_such_player: bool,
        /// Текст для Cbuf при последнем аргументе `kick`.
        kick_command: Option<String>,
    },
    /// `!id[0]` до разрешения клиента.
    Usage,
    /// `!id[0] || id[0] == '#'` после разрешения (нет такого #-клиента).
    BadId,
    /// Клиент найден, но его `Info_ValueForKey(...,"i")` пуст
    /// ("Could not ban, not implemented yet").
    NotImplemented,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AddIpOutcome {
    Added { ip: u32, mask: u32, end_time: f32 },
    Usage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoveIpOutcome {
    Removed(bool),
    Usage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoveIdOutcome {
    Removed(bool),
    Usage,
    /// `#num` вне `[0, maxclients)` при заданных клиентах.
    OutOfRange,
}

/// Таблица `SV_InitFilter` (имя, описание) — регистрация команд остаётся
/// на стороне движка (Cmd_AddCommand).
pub const FILTER_COMMANDS: [(&str, &str); 8] = [
    ("banid", "ban player by ID"),
    ("listid", "list banned players"),
    ("removeid", "remove player from banned list"),
    ("writeid", "write banned.cfg"),
    ("addip", "add entry to IP filter"),
    ("listip", "list current IP filter"),
    ("removeip", "remove IP filter"),
    ("writeip", "write listip.cfg"),
];

// ---------------------------------------------------------------------------
// StringToIP (static в C)
// ---------------------------------------------------------------------------

/// Точный порт `StringToIP`: первый символ обязан быть цифрой, иначе
/// `None`. Окчеты накапливаются в `u8` с wrap (256 -> 0, 999 -> 231),
/// отсутствующие окч/маска остаются 0, распарсенные окч получают маску
/// 255; маска из аргумента применяется через `&` по окчетам (окч сверх
/// разобранных в IP остаются 0).
pub fn string_to_ip(s: &str, maskstr: Option<&str>) -> Option<(u32, u32)> {
    let sb = s.as_bytes();
    if sb.is_empty() || !sb[0].is_ascii_digit() {
        return None;
    }
    let mut ip = [0u8; 4];
    let mut mask = [0u8; 4];
    let mut i = 0usize;
    let mut pos = 0usize;
    loop {
        while pos < sb.len() && sb[pos].is_ascii_digit() {
            ip[i] = ip[i].wrapping_mul(10).wrapping_add(sb[pos] - b'0');
            pos += 1;
        }
        mask[i] = 255;
        i += 1;
        if pos >= sb.len() || sb[pos] != b'.' {
            break;
        }
        pos += 1;
        if i >= 4 {
            break;
        }
    }

    if let Some(ms) = maskstr {
        let mb = ms.as_bytes();
        if !mb.is_empty() && mb[0].is_ascii_digit() {
            let mut mi = 0usize;
            let mut mp = 0usize;
            loop {
                let mut mask1: u8 = 0;
                while mp < mb.len() && mb[mp].is_ascii_digit() {
                    mask1 = mask1.wrapping_mul(10).wrapping_add(mb[mp] - b'0');
                    mp += 1;
                }
                mask[mi] &= mask1;
                mi += 1;
                if mp >= mb.len() || mb[mp] != b'.' {
                    break;
                }
                mp += 1;
                if mi >= 4 {
                    break;
                }
            }
        }
    }

    Some((ip_bytes_to_u32(ip), ip_bytes_to_u32(mask)))
}

// ---------------------------------------------------------------------------
// ServerFilter — оба глобальных списка из C
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
pub struct ServerFilter {
    ip_filters: Vec<IpFilter>,
    cid_filters: Vec<CidFilter>,
    next_seq: u64,
}

fn truncate_id(id: &str) -> String {
    // Q_strncpy(dst, id, sizeof(string)=256): максимум 255 байт + NUL.
    if id.len() <= 255 {
        return id.to_string();
    }
    let mut end = 255;
    while end > 0 && !id.is_char_boundary(end) {
        end -= 1;
    }
    id[..end].to_string()
}

/// Дедлайн из аргумента-команды: `time ? realtime + time*60 : 0`.
fn end_time_from_minutes(realtime: f32, minutes_arg: &str) -> f32 {
    let t = q_atof(minutes_arg);
    if t != 0.0 {
        realtime + t * 60.0
    } else {
        0.0
    }
}

fn is_expired(end_time: f32, realtime: f32) -> bool {
    // C: `filter->endTime && host.realtime > filter->endTime`
    end_time != 0.0 && realtime > end_time
}

impl ServerFilter {
    pub fn new() -> Self {
        ServerFilter {
            ip_filters: Vec::new(),
            cid_filters: Vec::new(),
            next_seq: 1,
        }
    }

    fn alloc_seq(&mut self) -> u64 {
        let s = self.next_seq;
        self.next_seq = self.next_seq.wrapping_add(1);
        if self.next_seq == 0 {
            self.next_seq = 1;
        }
        s
    }

    /// Все IP-записи, голова списка первой.
    pub fn ip_filters(&self) -> &[IpFilter] {
        &self.ip_filters
    }

    /// Все ID-записи, голова списка первой.
    pub fn cid_filters(&self) -> &[CidFilter] {
        &self.cid_filters
    }

    // --- SV_RemoveID / SV_RemoveIP ------------------------------------

    /// Удаляет первую запись с точным `id` (`Q_strcmp`). Возвращает,
    /// была ли запись.
    pub fn remove_id(&mut self, id: &str) -> bool {
        if let Some(pos) = self.cid_filters.iter().position(|f| f.id == id) {
            self.cid_filters.remove(pos);
            true
        } else {
            false
        }
    }

    /// Удаляет первую запись с точной парой `(ip, mask)`.
    pub fn remove_ip(&mut self, ip: u32, mask: u32) -> bool {
        if let Some(pos) = self
            .ip_filters
            .iter()
            .position(|f| f.ip == ip && f.mask == mask)
        {
            self.ip_filters.remove(pos);
            true
        } else {
            false
        }
    }

    // --- Добавление (ядро SV_BanID_f / SV_AddIP_f) ---------------------

    /// `SV_RemoveID(id)` + вставка в голову с `end_time`.
    pub fn add_id_entry(&mut self, id: &str, end_time: f32) {
        let id = truncate_id(id);
        // В C RemoveID вызывается с исходным (не обрезанным) id, а запись
        // пишется обрезанной; для id <= 255 байт разницы нет. Удаляем по
        // обрезанному значению, чтобы не плодить дубли при повторном ban.
        self.remove_id(&id);
        let seq = self.alloc_seq();
        self.cid_filters.insert(
            0,
            CidFilter {
                end_time,
                id,
                seq,
            },
        );
    }

    /// `SV_RemoveIP(ip, mask)` + вставка в голову; `time` остаётся 0.0.
    pub fn add_ip_entry(&mut self, ip: u32, mask: u32, end_time: f32) {
        self.remove_ip(ip, mask);
        let seq = self.alloc_seq();
        self.ip_filters.insert(
            0,
            IpFilter {
                time: 0.0,
                end_time,
                mask,
                ip,
                seq,
            },
        );
    }

    // --- SV_CheckID ----------------------------------------------------

    /// Порт `SV_CheckID` с сохранением quirks оригинала:
    /// 1. `len = min(len(id), len(filter.id))` вычисляется один раз на
    ///    узел — до purge-цикла; после purge сравнивается уже со
    ///    следующим узлом, но со старым `len` (чтение за концом короткой
    ///    строки ведёт себя как NUL в `Q_strncmp`).
    /// 2. Purge просроченной записи вызывается через обычный
    ///    `SV_RemoveID(fid)` (поиск с головы по строке).
    /// 3. Если у просроченной записи нет `next`, проверка сразу
    ///    возвращает `false`, не досматривая список.
    /// Пустой `id` при непустом списке даёт `true` (`len == 0`).
    pub fn check_id(&mut self, id: &str, realtime: f32) -> bool {
        let idb = id.as_bytes();
        let mut cur: Option<u64> = self.cid_filters.first().map(|f| f.seq);
        while let Some(mut seq) = cur {
            let pos = match self.cid_pos(seq) {
                Some(p) => p,
                None => return false,
            };
            // len считается один раз на узел, до purge (stale-len quirk).
            let len_cmp = idb.len().min(self.cid_filters[pos].id.len());

            // purge-цикл: пока текущий узел просрочен, удаляем его по fid
            // через обычный remove_id (поиск с головы) и идём к next.
            loop {
                let pos = match self.cid_pos(seq) {
                    Some(p) => p,
                    // Узел мог исчезнуть через remove_id по другому id
                    // (в C — use-after-free); защитно выходим.
                    None => return false,
                };
                if !is_expired(self.cid_filters[pos].end_time, realtime) {
                    break;
                }
                let fid = self.cid_filters[pos].id.clone();
                let next_seq = self.cid_filters.get(pos + 1).map(|f| f.seq);
                self.remove_id(&fid);
                match next_seq {
                    None => return false,
                    Some(ns) => seq = ns,
                }
            }
            cur = Some(seq);
            let pos = match self.cid_pos(seq) {
                Some(p) => p,
                None => return false,
            };
            if q_strncmp_eq(idb, self.cid_filters[pos].id.as_bytes(), len_cmp) {
                return true;
            }
            cur = self.cid_filters.get(pos + 1).map(|f| f.seq);
        }
        false
    }

    fn cid_pos(&self, seq: u64) -> Option<usize> {
        self.cid_filters.iter().position(|f| f.seq == seq)
    }

    fn ip_pos(&self, seq: u64) -> Option<usize> {
        self.ip_filters.iter().position(|f| f.seq == seq)
    }

    // --- SV_CheckIP ----------------------------------------------------

    /// `SV_CheckIP(netadr_t*)`: пакует `addr->ip[0..4]` и делегирует.
    pub fn check_ip(&mut self, addr: &NetAddr, realtime: f32) -> bool {
        self.check_ip_packed(addr.pack_ip(), realtime)
    }

    /// Порт тела `SV_CheckIP` для уже запакованного адреса.
    /// Та же purge-семантика, что в C: просроченный узел удаляется через
    /// `SV_RemoveIP(rip, rmask)` (поиск с головы), обход продолжается со
    /// следующего узла; purge хвоста -> немедленный `false`.
    /// Матч: `(ip & mask) == (filter.ip & mask)`.
    pub fn check_ip_packed(&mut self, ip: u32, realtime: f32) -> bool {
        let mut cur: Option<u64> = self.ip_filters.first().map(|f| f.seq);
        while let Some(mut seq) = cur {
            // purge-цикл по seq (ptr в C)
            loop {
                let pos = match self.ip_pos(seq) {
                    Some(p) => p,
                    None => return false,
                };
                if !is_expired(self.ip_filters[pos].end_time, realtime) {
                    break;
                }
                let rip = self.ip_filters[pos].ip;
                let rmask = self.ip_filters[pos].mask;
                let next_seq = self.ip_filters.get(pos + 1).map(|f| f.seq);
                self.remove_ip(rip, rmask);
                match next_seq {
                    None => return false,
                    Some(ns) => seq = ns,
                }
            }
            cur = Some(seq);
            let pos = match self.ip_pos(seq) {
                Some(p) => p,
                None => return false,
            };
            let f = &self.ip_filters[pos];
            if (ip & f.mask) == (f.ip & f.mask) {
                return true;
            }
            cur = self.ip_filters.get(pos + 1).map(|e| e.seq);
        }
        false
    }

    // --- Команды -------------------------------------------------------

    /// Порт `SV_BanID_f`. `minutes`/`id_arg` — Cmd_Argv(1)/(2),
    /// `clients` — `svs.clients` (`None`, если клиентов нет),
    /// `last_arg` — `Cmd_Argv(Cmd_Argc()-1)` для проверки `kick`.
    pub fn ban_id(
        &mut self,
        realtime: f32,
        minutes: &str,
        id_arg: &str,
        clients: Option<&[BanClient]>,
        last_arg: &str,
    ) -> BanIdOutcome {
        let end_time = end_time_from_minutes(realtime, minutes);
        if id_arg.is_empty() {
            return BanIdOutcome::Usage;
        }
        let mut id = id_arg.to_string();
        if has_prefix_ci(&id, "STEAM_") || has_prefix_ci(&id, "VALVE_") {
            id = id[6..].to_string();
        }
        if has_prefix_ci(&id, "XASH_") {
            id = id[5..].to_string();
        }

        let mut resolved: Option<(i32, String)> = None; // (userid, useragent)
        let mut warn_no_such_player = false;
        if let Some(cs) = clients {
            let mut cl: Option<&BanClient> = None;
            if id.starts_with('#') {
                let num = q_atoi(&id[1..]);
                // SV_ClientById: только активные, поиск по userid.
                cl = cs.iter().find(|c| c.active && c.userid == num);
            }
            if cl.is_none() {
                let idb = id.as_bytes();
                for c in cs {
                    let v = info_value_for_key(&c.useragent, "i");
                    // Q_strncmp(id, value, len(id)) == 0
                    if v.as_bytes().starts_with(idb) {
                        cl = Some(c);
                        break;
                    }
                }
            }
            match cl {
                Some(c) => {
                    resolved = Some((c.userid, c.useragent.clone()));
                }
                None => {
                    warn_no_such_player = true;
                }
            }
            if let Some((_, ua)) = &resolved {
                id = info_value_for_key(ua, "i");
            }
            if id.is_empty() {
                return BanIdOutcome::NotImplemented;
            }
        }

        if id.is_empty() || id.starts_with('#') {
            return BanIdOutcome::BadId;
        }

        self.add_id_entry(&id, end_time);
        let client_userid = resolved.as_ref().map(|(uid, _)| *uid);
        let kick_command = match &resolved {
            Some((uid, _)) if last_arg.eq_ignore_ascii_case("kick") => {
                Some(format!("kick #{} \"Kicked and banned\"\n", uid))
            }
            _ => None,
        };
        BanIdOutcome::Banned {
            id: truncate_id(&id),
            end_time,
            client_userid,
            warn_no_such_player,
            kick_command,
        }
    }

    /// Порт `SV_ListID_f`: заголовок + строки, просроченные пропускаются
    /// (но не удаляются). Формат (включая опечатку "expries") как в C.
    pub fn list_id(&self, realtime: f32) -> String {
        let mut out = String::from("id ban list\n-----------\n");
        for f in &self.cid_filters {
            if is_expired(f.end_time, realtime) {
                continue;
            }
            if f.end_time != 0.0 {
                out.push_str(&format!(
                    "{} expries in {:.6} minutes\n",
                    f.id,
                    ((f.end_time - realtime) / 60.0) as f64
                ));
            } else {
                out.push_str(&format!("{} permanent\n", f.id));
            }
        }
        out
    }

    /// Порт `SV_RemoveID_f`. `clients` — `svs.clients`, его длина —
    /// `sv_maxclients` для проверки `#num`.
    pub fn remove_id_cmd(
        &mut self,
        id_arg: &str,
        clients: Option<&[BanClient]>,
    ) -> RemoveIdOutcome {
        let mut id = id_arg.to_string();
        if id.starts_with('#') {
            if let Some(cs) = clients {
                let num = q_atoi(&id[1..]);
                if num < 0 || num as usize >= cs.len() {
                    return RemoveIdOutcome::OutOfRange;
                }
                id = info_value_for_key(&cs[num as usize].useragent, "i");
            }
        }
        if id.is_empty() {
            return RemoveIdOutcome::Usage;
        }
        RemoveIdOutcome::Removed(self.remove_id(&id))
    }

    /// Текст `SV_WriteID_f` (только permanent-записи): заголовок файла
    /// и строки `banid 0 <id>`. Запись файла — на стороне интегратора.
    pub fn write_id_content(&self, filename: &str, year: &str) -> String {
        let mut out = write_header(filename, year, "id");
        for f in &self.cid_filters {
            if f.end_time == 0.0 {
                out.push_str(&format!("banid 0 {}\n", f.id));
            }
        }
        out
    }

    /// Порт `SV_AddIP_f`: `StringToIP` + `SV_RemoveIP` + вставка в голову.
    pub fn add_ip(
        &mut self,
        realtime: f32,
        minutes: &str,
        ipstr: &str,
        maskstr: Option<&str>,
    ) -> AddIpOutcome {
        let end_time = end_time_from_minutes(realtime, minutes);
        match string_to_ip(ipstr, maskstr) {
            None => AddIpOutcome::Usage,
            Some((ip, mask)) => {
                self.add_ip_entry(ip, mask, end_time);
                AddIpOutcome::Added {
                    ip,
                    mask,
                    end_time,
                }
            }
        }
    }

    /// Порт `SV_ListIP_f` (опечатка "expries" и `%f` сохранены).
    pub fn list_ip(&self, realtime: f32) -> String {
        let mut out = String::from("ip ban list\n-----------\n");
        for f in &self.ip_filters {
            if is_expired(f.end_time, realtime) {
                continue;
            }
            let ipo = ip_args(f.ip);
            let mo = ip_args(f.mask);
            if f.end_time != 0.0 {
                out.push_str(&format!(
                    "{}.{}.{}.{} {}.{}.{}.{} expries in {:.6} minutes\n",
                    ipo[0], ipo[1], ipo[2], ipo[3], mo[0], mo[1], mo[2], mo[3],
                    ((f.end_time - realtime) / 60.0) as f64
                ));
            } else {
                out.push_str(&format!(
                    "{}.{}.{}.{} {}.{}.{}.{} permanent\n",
                    ipo[0], ipo[1], ipo[2], ipo[3], mo[0], mo[1], mo[2], mo[3]
                ));
            }
        }
        out
    }

    /// Порт `SV_RemoveIP_f`.
    pub fn remove_ip_cmd(&mut self, ipstr: &str, maskstr: Option<&str>) -> RemoveIpOutcome {
        match string_to_ip(ipstr, maskstr) {
            None => RemoveIpOutcome::Usage,
            Some((ip, mask)) => RemoveIpOutcome::Removed(self.remove_ip(ip, mask)),
        }
    }

    /// Текст `SV_WriteIP_f` (только permanent): строки `addip 0 <ip> <mask>`.
    pub fn write_ip_content(&self, filename: &str, year: &str) -> String {
        let mut out = write_header(filename, year, "IP");
        for f in &self.ip_filters {
            if f.end_time == 0.0 {
                let ipo = ip_args(f.ip);
                let mo = ip_args(f.mask);
                out.push_str(&format!(
                    "addip 0 {}.{}.{}.{} {}.{}.{}.{}\n",
                    ipo[0], ipo[1], ipo[2], ipo[3], mo[0], mo[1], mo[2], mo[3]
                ));
            }
        }
        out
    }

    /// Порт `SV_ShutdownFilter`: освобождает оба списка.
    pub fn shutdown_filter(&mut self) {
        self.ip_filters.clear();
        self.cid_filters.clear();
    }
}

fn write_header(filename: &str, year: &str, kind: &str) -> String {
    format!(
        "//=======================================================================\n//\t\tCopyright Flying With Gauss Team {} ©\n//\t\t    {} - archive of {} blacklist\n//=======================================================================\n",
        year, filename, kind
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packed(a: u8, b: u8, c: u8, d: u8) -> u32 {
        ip_bytes_to_u32([a, b, c, d])
    }

    // --- StringToIP ----------------------------------------------------

    #[test]
    fn string_to_ip_full_and_mask() {
        assert_eq!(
            string_to_ip("192.168.1.5", None),
            Some((packed(192, 168, 1, 5), packed(255, 255, 255, 255)))
        );
        assert_eq!(
            string_to_ip("192.168.0.0", Some("255.255.0.0")),
            Some((packed(192, 168, 0, 0), packed(255, 255, 0, 0)))
        );
    }

    #[test]
    fn string_to_ip_partial_and_mask_and() {
        // Неразобранные окч IP = 0, их маска = 0 даже при маске 255.x.
        assert_eq!(
            string_to_ip("10.1", None),
            Some((packed(10, 1, 0, 0), packed(255, 255, 0, 0)))
        );
        assert_eq!(
            string_to_ip("10.1", Some("255.255.255.255")),
            Some((packed(10, 1, 0, 0), packed(255, 255, 0, 0)))
        );
        // Пустой окч между точками: 0 с маской 255.
        assert_eq!(
            string_to_ip("10..3", None),
            Some((packed(10, 0, 3, 0), packed(255, 255, 255, 0)))
        );
    }

    #[test]
    fn string_to_ip_rejects_and_wraps() {
        assert_eq!(string_to_ip("", None), None);
        assert_eq!(string_to_ip("a1.2.3.4", None), None);
        assert_eq!(string_to_ip(".1.2.3", None), None);
        // u8-wrap: 256 -> 0, 999 -> 231 (999 - 768).
        assert_eq!(
            string_to_ip("256.999.1.1", None),
            Some((packed(0, 231, 1, 1), packed(255, 255, 255, 255)))
        );
        // Нецифровая маска игнорируется (goto end): маска по IP-окч.
        // Все 4 окчты IP распарсены, поэтому маска 255.255.255.255 (C:305,313).
        assert_eq!(
            string_to_ip("10.0.0.0", Some("x")),
            Some((packed(10, 0, 0, 0), packed(255, 255, 255, 255)))
        );
        assert_eq!(
            string_to_ip("10.0.0.0", Some("")),
            Some((packed(10, 0, 0, 0), packed(255, 255, 255, 255)))
        );
    }

    // --- IP list ops ---------------------------------------------------

    #[test]
    fn add_ip_cmd_and_dedup_head() {
        let mut s = ServerFilter::new();
        assert_eq!(
            s.add_ip(1000.0, "0", "10.0.0.0", Some("255.0.0.0")),
            AddIpOutcome::Added {
                ip: packed(10, 0, 0, 0),
                mask: packed(255, 0, 0, 0),
                end_time: 0.0
            }
        );
        // Повторный add той же пары заменяет запись, а не дублирует.
        s.add_ip(1000.0, "10", "10.0.0.0", Some("255.0.0.0"));
        assert_eq!(s.ip_filters().len(), 1);
        assert_eq!(s.ip_filters()[0].end_time, 1600.0);
        assert_eq!(s.ip_filters()[0].time, 0.0);
        // Другая маска — другая запись, новая в голове.
        s.add_ip(1000.0, "0", "10.0.0.0", Some("255.255.0.0"));
        assert_eq!(s.ip_filters().len(), 2);
        assert_eq!(s.ip_filters()[0].mask, packed(255, 255, 0, 0));
        assert_eq!(
            s.add_ip(1000.0, "0", "bad", None),
            AddIpOutcome::Usage
        );
        assert_eq!(ADDIP_USAGE, "Usage: addip <minutes> <ip> [mask]\n0 minutes for permanent ban\n");
    }

    #[test]
    fn remove_ip_exact_pair_only() {
        let mut s = ServerFilter::new();
        s.add_ip_entry(packed(1, 2, 3, 4), packed(255, 255, 255, 255), 0.0);
        assert!(!s.remove_ip(packed(1, 2, 3, 4), packed(255, 255, 0, 0)));
        assert!(s.remove_ip(packed(1, 2, 3, 4), packed(255, 255, 255, 255)));
        assert!(s.ip_filters().is_empty());
        assert_eq!(
            s.remove_ip_cmd("nope", None),
            RemoveIpOutcome::Usage
        );
        s.add_ip_entry(packed(1, 2, 3, 4), packed(255, 255, 255, 255), 0.0);
        assert_eq!(
            s.remove_ip_cmd("1.2.3.4", None),
            RemoveIpOutcome::Removed(true)
        );
    }

    #[test]
    fn check_ip_mask_semantics() {
        let mut s = ServerFilter::new();
        s.add_ip_entry(packed(192, 168, 0, 0), packed(255, 255, 0, 0), 0.0);
        assert!(s.check_ip(&NetAddr::ipv4([192, 168, 5, 9], 27015), 100.0));
        assert!(!s.check_ip(&NetAddr::ipv4([192, 169, 5, 9], 27015), 100.0));
        assert!(!s.check_ip(&NetAddr::ipv4([193, 168, 5, 9], 0), 100.0));
        // Точный хост с /32 не матчит соседа.
        let mut s2 = ServerFilter::new();
        s2.add_ip_entry(packed(8, 8, 8, 8), packed(255, 255, 255, 255), 0.0);
        assert!(s2.check_ip_packed(packed(8, 8, 8, 8), 0.0));
        assert!(!s2.check_ip_packed(packed(8, 8, 8, 9), 0.0));
    }

    #[test]
    fn check_ip_purges_expired() {
        let mut s = ServerFilter::new();
        // Просроченная запись в голове, за ней — вечная не-матч.
        s.add_ip_entry(packed(9, 9, 9, 9), packed(255, 255, 255, 255), 0.0);
        s.add_ip_entry(packed(1, 1, 1, 1), packed(255, 255, 255, 255), 500.0);
        assert!(!s.check_ip_packed(packed(1, 1, 1, 1), 1000.0));
        // Просроченная запись вычищена, вечная жива.
        assert_eq!(s.ip_filters().len(), 1);
        assert_eq!(s.ip_filters()[0].ip, packed(9, 9, 9, 9));
        // Непросроченная timed-запись матчит.
        let mut s2 = ServerFilter::new();
        s2.add_ip_entry(packed(1, 1, 1, 1), packed(255, 255, 255, 255), 2000.0);
        assert!(s2.check_ip_packed(packed(1, 1, 1, 1), 1000.0));
        assert_eq!(s2.ip_filters().len(), 1);
    }

    // --- ID list ops / CheckID -----------------------------------------

    #[test]
    fn check_id_prefix_semantics() {
        let mut s = ServerFilter::new();
        s.add_id_entry("12345", 0.0);
        assert!(s.check_id("123", 100.0)); // min(3,5)=3 префикс совпал
        assert!(s.check_id("12345", 100.0));
        assert!(s.check_id("123456", 100.0)); // min(6,5)=5, хвост игнорируется
        assert!(!s.check_id("12346", 100.0));
        assert!(!s.check_id("012345", 100.0));
        assert!(s.check_id("", 100.0)); // len=0 -> strncmp==0 (quirk C)
        let mut empty = ServerFilter::new();
        assert!(!empty.check_id("", 100.0));
        assert!(!empty.check_id("x", 100.0));
    }

    #[test]
    fn check_id_expired_purged_and_stale_len() {
        // Просроченная голова (len 5) вычищается; сравнение идёт со
        // следующим узлом, но len остаётся от просроченного (quirk C):
        // "XYZ" vs "XY" при stale len=3 читает NUL -> не матч.
        let mut s = ServerFilter::new();
        s.add_id_entry("XY", 0.0);
        s.add_id_entry("ABCDE", 500.0); // голова, просрочена к 1000
        assert!(!s.check_id("XYZ", 1000.0));
        assert_eq!(s.cid_filters().len(), 1);
        assert_eq!(s.cid_filters()[0].id, "XY");
        // А короткий "XY" при том же stale len=min(2,5)=2 матчится.
        let mut s2 = ServerFilter::new();
        s2.add_id_entry("XY", 0.0);
        s2.add_id_entry("ABCDE", 500.0);
        assert!(s2.check_id("XY", 1000.0));
        // Обычный purge единственной просроченной записи.
        let mut s3 = ServerFilter::new();
        s3.add_id_entry("777", 500.0);
        assert!(!s3.check_id("777", 1000.0));
        assert!(s3.cid_filters().is_empty());
    }

    #[test]
    fn id_add_dedup_and_remove_exact() {
        let mut s = ServerFilter::new();
        s.add_id_entry("42", 0.0);
        s.add_id_entry("42", 1600.0); // замена, не дубль
        assert_eq!(s.cid_filters().len(), 1);
        assert_eq!(s.cid_filters()[0].end_time, 1600.0);
        assert!(!s.remove_id("4"));
        assert!(s.remove_id("42"));
        assert!(s.cid_filters().is_empty());
    }

    // --- Команды banid / removeid ---------------------------------------

    fn clients() -> Vec<BanClient> {
        vec![
            BanClient::new(7, "\\i\\1:0:42\\name\\bob"),
            BanClient {
                userid: 8,
                useragent: "\\name\\empty".to_string(),
                active: true,
            },
            BanClient {
                userid: 9,
                useragent: "\\i\\999\\name\\ghost".to_string(),
                active: false,
            },
        ]
    }

    #[test]
    fn ban_id_strips_prefixes_and_permanent() {
        let mut s = ServerFilter::new();
        assert_eq!(
            s.ban_id(1000.0, "0", "", None, "banid"),
            BanIdOutcome::Usage
        );
        let o = s.ban_id(1000.0, "0", "STEAM_123", None, "banid");
        assert_eq!(
            o,
            BanIdOutcome::Banned {
                id: "123".to_string(),
                end_time: 0.0,
                client_userid: None,
                warn_no_such_player: false,
                kick_command: None,
            }
        );
        // VALVE_ затем XASH_ (независимые if в C).
        let o2 = s.ban_id(1000.0, "10", "VALVE_XASH_55", None, "banid");
        assert!(matches!(o2, BanIdOutcome::Banned { ref id, end_time, .. } if id.as_str() == "55" && end_time == 1600.0));
        // #id без клиентов -> BadId.
        assert_eq!(
            s.ban_id(1000.0, "0", "#3", None, "banid"),
            BanIdOutcome::BadId
        );
    }

    #[test]
    fn ban_id_resolves_clients_and_kick() {
        let cs = clients();
        let mut s = ServerFilter::new();
        // По #userid (активный) -> id из useragent "i".
        let o = s.ban_id(1000.0, "5", "#7", Some(&cs), "banid");
        assert_eq!(
            o,
            BanIdOutcome::Banned {
                id: "1:0:42".to_string(),
                end_time: 1300.0,
                client_userid: Some(7),
                warn_no_such_player: false,
                kick_command: None,
            }
        );
        // По префиксу значения "i" + последний аргумент kick (регистр неважен).
        let o2 = s.ban_id(1000.0, "0", "1:0:4", Some(&cs), "KICK");
        assert!(matches!(o2, BanIdOutcome::Banned { ref kick_command, client_userid: Some(7), .. } if kick_command.as_deref() == Some("kick #7 \"Kicked and banned\"\n")));
        // Неактивный #9 не находится через ClientById и не матчит префикс
        // "i" (значение "999" не начинается с "#9") -> warn + BadId.
        assert_eq!(
            s.ban_id(1000.0, "0", "#9", Some(&cs), "banid"),
            BanIdOutcome::BadId
        );
        // Клиент найден по #8, но у него нет "i" -> NotImplemented.
        assert_eq!(
            s.ban_id(1000.0, "0", "#8", Some(&cs), "banid"),
            BanIdOutcome::NotImplemented
        );
        // Нет такого игрока, но id явный: warn, бан по исходному id.
        let o3 = s.ban_id(1000.0, "0", "777", Some(&cs), "banid");
        assert!(matches!(o3, BanIdOutcome::Banned { warn_no_such_player: true, client_userid: None, .. }));
    }

    #[test]
    fn remove_id_cmd_slots() {
        let cs = clients();
        let mut s = ServerFilter::new();
        s.add_id_entry("1:0:42", 0.0);
        s.add_id_entry("999", 0.0);
        assert_eq!(
            s.remove_id_cmd("#0", Some(&cs)),
            RemoveIdOutcome::Removed(true)
        );
        // Слот 2 — неактивный клиент, но RemoveID_f индексирует массив
        // напрямую без проверки state.
        assert_eq!(
            s.remove_id_cmd("#2", Some(&cs)),
            RemoveIdOutcome::Removed(true)
        );
        assert_eq!(s.remove_id_cmd("#3", Some(&cs)), RemoveIdOutcome::OutOfRange);
        assert_eq!(s.remove_id_cmd("#-1", Some(&cs)), RemoveIdOutcome::OutOfRange);
        assert_eq!(s.remove_id_cmd("", Some(&cs)), RemoveIdOutcome::Usage);
        assert_eq!(s.remove_id_cmd("", None), RemoveIdOutcome::Usage);
        // Без клиентов "#1" идёт в RemoveID как есть.
        s.add_id_entry("#1", 0.0);
        assert_eq!(s.remove_id_cmd("#1", None), RemoveIdOutcome::Removed(true));
    }

    // --- list / write / shutdown ----------------------------------------

    #[test]
    fn list_formatting_and_skip_expired() {
        let mut s = ServerFilter::new();
        s.add_id_entry("perm", 0.0);
        s.add_id_entry("timed", 1600.0);
        s.add_id_entry("gone", 500.0);
        assert_eq!(
            s.list_id(1000.0),
            "id ban list\n-----------\ntimed expries in 10.000000 minutes\nperm permanent\n"
        );
        // list не purgит просроченные.
        assert_eq!(s.cid_filters().len(), 3);

        let mut s2 = ServerFilter::new();
        s2.add_ip_entry(packed(10, 0, 0, 0), packed(255, 0, 0, 0), 0.0);
        s2.add_ip_entry(packed(1, 2, 3, 4), packed(255, 255, 255, 255), 1600.0);
        assert_eq!(
            s2.list_ip(1000.0),
            "ip ban list\n-----------\n1.2.3.4 255.255.255.255 expries in 10.000000 minutes\n10.0.0.0 255.0.0.0 permanent\n"
        );
    }

    #[test]
    fn write_contents_permanent_only() {
        let mut s = ServerFilter::new();
        s.add_id_entry("perm", 0.0);
        s.add_id_entry("timed", 1600.0);
        s.add_ip_entry(packed(10, 0, 0, 0), packed(255, 0, 0, 0), 0.0);
        s.add_ip_entry(packed(1, 1, 1, 1), packed(255, 255, 255, 255), 1600.0);

        let id = s.write_id_content("banned.cfg", "2026");
        assert!(id.starts_with("//=======================================================================\n//\t\tCopyright Flying With Gauss Team 2026 ©\n//\t\t    banned.cfg - archive of id blacklist\n//=======================================================================\n"));
        assert!(id.ends_with("banid 0 perm\n"));
        assert!(!id.contains("timed"));

        let ip = s.write_ip_content("listip.cfg", "2026");
        assert!(ip.contains("listip.cfg - archive of IP blacklist\n"));
        assert!(ip.ends_with("addip 0 10.0.0.0 255.0.0.0\n"));
        assert!(!ip.contains("1.1.1.1"));
    }

    #[test]
    fn shutdown_clears_and_command_table() {
        let mut s = ServerFilter::new();
        s.add_id_entry("x", 0.0);
        s.add_ip_entry(packed(1, 1, 1, 1), packed(255, 255, 255, 255), 0.0);
        s.shutdown_filter();
        assert!(s.cid_filters().is_empty());
        assert!(s.ip_filters().is_empty());
        assert_eq!(FILTER_COMMANDS.len(), 8);
        assert_eq!(FILTER_COMMANDS[0], ("banid", "ban player by ID"));
        assert_eq!(FILTER_COMMANDS[7], ("writeip", "write listip.cfg"));
    }

    #[test]
    fn helpers_q_atof_q_atoi_info() {
        assert_eq!(q_atof("10"), 10.0);
        assert_eq!(q_atof("-2.5x"), -2.5);
        assert_eq!(q_atof("abc"), 0.0);
        assert_eq!(q_atof(""), 0.0);
        assert_eq!(q_atof("1e2"), 100.0);
        assert_eq!(q_atoi(" 42x"), 42);
        assert_eq!(q_atoi("-3"), -3);
        assert_eq!(q_atoi(""), 0);
        assert_eq!(info_value_for_key("\\i\\STEAM_9\\n\\a", "i"), "STEAM_9");
        assert_eq!(info_value_for_key("\\n\\a", "i"), "");
        assert_eq!(info_value_for_key("", "i"), "");
        assert_eq!(NetAddrType::from_raw(3), NetAddrType::Ip);
        assert_eq!(ip_args(packed(1, 2, 3, 4)), [1, 2, 3, 4]);
    }
}
