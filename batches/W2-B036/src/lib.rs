//! Порт `xash3d/engine/common/base_cmd.c` (+185 строк) и `base_cmd.h` (57 строк) —
//! хешмап команд/алиасов/cvar'ов (256 бакетов, цепочки узлов, Doom III style).
//!
//! Перенесено точно:
//! - `HASH_SIZE = 256`, `hashed_cmds[256]`, head-insertion в бакет.
//! - `BaseCmd_FindInBucket` / `GetBucket` / `Find` / `FindAll` / `Insert` /
//!   `Replace` / `Remove` / `Init` — вся логика против трейта [`BaseCmdHost`].
//! - Квирки оригинала сохранены и запинены тестами:
//!   * поиск/`Replace`/`FindAll` — регистронезависимый (`Q_stricmp`), а
//!     `BaseCmd_Remove` — регистрозависимый (`Q_strcmp`);
//!   * `FindAll` проходит ВЕСЬ бакет и перезаписывает результат на каждом
//!     совпадении ⇒ при дублях побеждает СТАРЕЙШИЙ элемент (последний в цепочке),
//!     тогда как `Find` возвращает НОВЕЙШИЙ (первый матч от головы);
//!   * `Replace` заменяет и payload, и сохранённое имя (в C — указатель,
//!     комментарий `may be freed after`);
//!   * точные тексты ошибок `MsgDev(D_ERROR, ...)`.
//!
//! Зависимости движка — через трейт [`BaseCmdHost`] (integrator: dedup):
//! `Com_HashKey` (crclib.c), `Q_stricmp`/`Q_strcmp`/`Q_tolower` (crtlib),
//! `MsgDev(D_ERROR, ...)` (консоль). Дефолтные реализации трейта — те же
//! алгоритмы (свободные функции [`com_hash_key`], [`q_stricmp`], [`q_strcmp`],
//! [`q_tolower`]); реальная обвязка движка подставит свои.
//!
//! Отличия Rust-версии (безопасные):
//! - `basecmd: void*` → generic `T` (владение payload'ом у узла);
//! - `name: const char*` (алиас на чужую строку) → владение `String`;
//! - узлы `Z_Malloc/Z_Free` → `Box`; `BaseCmd_Init` (C `memset 0`, узлы
//!   при этом текли) здесь реально освобождает цепочки.
//! - `Com_HashKey` при `hash_size == 0` в C делил на ноль (UB); здесь — 0.

#![allow(non_camel_case_types, non_snake_case)]

/// C: `#define HASH_SIZE 256` (256 * 4 * 4 == 4096 bytes в оригинале).
pub const HASH_SIZE: usize = 256;

/// C: `#define XASH_HASHED_VARS` (включён; без него заголовок пуст).
pub const XASH_HASHED_VARS: bool = true;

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

// ---- dep: crtlib / crclib (integrator: dedup) ----

/// C: `char Q_tolower( char in )` — ASCII-only (`'A'..='Z'` → `+32`).
pub fn q_tolower(c: u8) -> u8 {
    if c >= b'A' && c <= b'Z' {
        c + (b'a' - b'A')
    } else {
        c
    }
}

/// C: `uint Com_HashKey( const char *string, uint hashSize )` (crclib.c):
/// `hashKey = (hashKey + i) * 37 + Q_tolower(string[i])`, результат `% hashSize`.
/// Переполнение — как в C `uint`: wrapping. `hash_size == 0` → 0 (в C UB).
pub fn com_hash_key(name: &str, hash_size: u32) -> u32 {
    if hash_size == 0 {
        return 0;
    }
    let mut hash_key: u32 = 0;
    for (i, &b) in name.as_bytes().iter().enumerate() {
        hash_key = hash_key
            .wrapping_add(i as u32)
            .wrapping_mul(37)
            .wrapping_add(q_tolower(b) as u32);
    }
    hash_key % hash_size
}

/// C: `int Q_stricmp( const char *s1, const char *s2 )` — ASCII
/// регистронезависимое побайтовое сравнение; -1/0/1 по первому различию
/// (после фолда `'a'..='z'` в верхний регистр, как в crtlib_inline.h).
/// Короткая строка, являющаяся префиксом длинной, меньше (`'\0'` < любого байта).
pub fn q_stricmp(a: &str, b: &str) -> i32 {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let fold = |c: u8| if (b'a'..=b'z').contains(&c) { c - (b'a' - b'A') } else { c };
    let n = a.len().max(b.len());
    for i in 0..n {
        let ca = fold(if i < a.len() { a[i] } else { 0 });
        let cb = fold(if i < b.len() { b[i] } else { 0 });
        if ca != cb {
            return if ca < cb { -1 } else { 1 };
        }
    }
    0
}

/// C: `int Q_strcmp( const char *s1, const char *s2 )` — регистрозависимое
/// побайтовое сравнение; -1/0/1 по первому различию.
pub fn q_strcmp(a: &str, b: &str) -> i32 {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let n = a.len().max(b.len());
    for i in 0..n {
        let ca = if i < a.len() { a[i] } else { 0 };
        let cb = if i < b.len() { b[i] } else { 0 };
        if ca != cb {
            return if ca < cb { -1 } else { 1 };
        }
    }
    0
}

// ---- dep: движок (hash / строковые сравнения / консоль) — трейт хоста ----

/// Поверхность движка, нужная `base_cmd`: хеширование имён, сравнения строк
/// (`Com_HashKey`, `Q_stricmp`, `Q_strcmp`) и вывод ошибок (`MsgDev(D_ERROR, ...)`).
///
/// Интегратору: реальная реализация делегирует в crclib/crtlib/консоль движка;
/// дефолтные методы здесь — точные копии тех же алгоритмов (dedup-точки помечены
/// на свободных функциях выше).
pub trait BaseCmdHost {
    /// C: `Com_HashKey( name, hash_size )`.
    fn hash_key(&self, name: &str, hash_size: u32) -> u32 {
        com_hash_key(name, hash_size)
    }

    /// C: `Q_stricmp( a, b )`.
    fn q_stricmp(&self, a: &str, b: &str) -> i32 {
        crate::q_stricmp(a, b)
    }

    /// C: `Q_strcmp( a, b )`.
    fn q_strcmp(&self, a: &str, b: &str) -> i32 {
        crate::q_strcmp(a, b)
    }

    /// C: `MsgDev( D_ERROR, ... )` — сообщение уже отформатировано вызывающим
    /// (в C это varargs; те же тексты с завершающим `\n`).
    fn msg_dev_error(&mut self, msg: &str);
}

/// Готовая реализация хоста для standalone: дефолтный хеш/сравнения + ошибки в stderr.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultConsoleHost;

impl BaseCmdHost for DefaultConsoleHost {
    fn msg_dev_error(&mut self, msg: &str) {
        eprint!("{}", msg);
    }
}

// ---- base_cmd.h ----

/// C: `typedef enum base_command_type { HM_DONTCARE = 0, HM_CVAR, HM_CMD,
/// HM_CMDALIAS } base_command_type_e;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum base_command_type_e {
    #[default]
    HM_DONTCARE = 0,
    HM_CVAR = 1,
    HM_CMD = 2,
    HM_CMDALIAS = 3,
}

impl base_command_type_e {
    /// Конвертация из сырого C-`int`; неизвестные значения — `None`
    /// (в C `FindAll` такие узлы игнорировал через `default:`).
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::HM_DONTCARE),
            1 => Some(Self::HM_CVAR),
            2 => Some(Self::HM_CMD),
            3 => Some(Self::HM_CMDALIAS),
            _ => None,
        }
    }

    /// C-значение enum.
    pub fn to_i32(self) -> i32 {
        self as i32
    }
}

/// C: `typedef void base_command_t;` — непрозрачный payload (cvar/alias/command),
/// в Rust — generic `T` узла/карты.
pub type base_command_t = usize;

/// C: `typedef struct base_command_hashmap_s { basecmd; name; type; next; }`.
/// TODO в оригинале: «Find cases when command hashmap works incorrect».
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct base_command_hashmap_t<T> {
    /// base command: cvar, alias or command (C: `base_command_t*`).
    pub basecmd: T,
    /// key for searching (C: `const char*` — здесь владение).
    pub name: String,
    /// type for faster searching.
    pub r#type: base_command_type_e,
    pub next: Option<Box<base_command_hashmap_t<T>>>,
}

/// C: имя структуры без typedef.
pub type base_command_hashmap_s<T> = base_command_hashmap_t<T>;

impl<T> base_command_hashmap_t<T> {
    pub fn new(r#type: base_command_type_e, basecmd: T, name: impl Into<String>) -> Self {
        Self {
            basecmd,
            name: name.into(),
            r#type,
            next: None,
        }
    }
}

/// Хешмап из `base_cmd.c`: `static base_command_hashmap_t *hashed_cmds[HASH_SIZE]`.
#[derive(Debug, Clone)]
pub struct BaseCmdMap<T> {
    buckets: [Option<Box<base_command_hashmap_t<T>>>; HASH_SIZE],
}

impl<T> Default for BaseCmdMap<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> BaseCmdMap<T> {
    /// Пустая карта (аналог состояния после `BaseCmd_Init`).
    pub fn new() -> Self {
        Self {
            buckets: std::array::from_fn(|_| None),
        }
    }

    /// C: `BaseCmd_Init` — `Q_memset( hashed_cmds, 0, sizeof( hashed_cmds ) )`.
    /// В Rust узлы при этом освобождаются (в C они утекали).
    pub fn init(&mut self) {
        self.buckets = std::array::from_fn(|_| None);
    }

    /// Индекс бакета: `Com_HashKey( name, HASH_SIZE )` через хост.
    /// Лишний `% HASH_SIZE` — защита от хоста, нарушившего контракт `< hash_size`.
    pub fn bucket_index<H: BaseCmdHost>(host: &H, name: &str) -> usize {
        host.hash_key(name, HASH_SIZE as u32) as usize % HASH_SIZE
    }

    /// C: `BaseCmd_GetBucket( name )` — голова цепочки бакета для имени.
    pub fn get_bucket<H: BaseCmdHost>(
        &self,
        host: &H,
        name: &str,
    ) -> Option<&base_command_hashmap_t<T>> {
        let idx = Self::bucket_index(host, name);
        self.buckets[idx].as_deref()
    }

    /// Мутабельный вариант [`Self::get_bucket`] (в C указатель был мутабельным).
    pub fn get_bucket_mut<H: BaseCmdHost>(
        &mut self,
        host: &H,
        name: &str,
    ) -> Option<&mut base_command_hashmap_t<T>> {
        let idx = Self::bucket_index(host, name);
        self.buckets[idx].as_deref_mut()
    }

    /// C: `BaseCmd_FindInBucket( bucket, type, name )` — линейный проход цепочки:
    /// узел подходит, когда `type` совпал И `Q_stricmp( name, i->name ) == 0`.
    pub fn find_in_bucket<'a, H: BaseCmdHost>(
        bucket: Option<&'a base_command_hashmap_t<T>>,
        r#type: base_command_type_e,
        name: &str,
        host: &H,
    ) -> Option<&'a base_command_hashmap_t<T>> {
        let mut i = bucket;
        while let Some(node) = i {
            if node.r#type == r#type && host.q_stricmp(name, &node.name) == 0 {
                return Some(node);
            }
            i = node.next.as_deref();
        }
        None
    }

    /// C: `BaseCmd_Find( type, name )` — payload или `None`.
    /// Мутабельность возвращаемого указателя в C покрывает [`Self::find_mut`].
    pub fn find<H: BaseCmdHost>(
        &self,
        host: &H,
        r#type: base_command_type_e,
        name: &str,
    ) -> Option<&T> {
        Self::find_in_bucket(self.get_bucket(host, name), r#type, name, host)
            .map(|n| &n.basecmd)
    }

    /// Мутабельный [`Self::find`].
    pub fn find_mut<H: BaseCmdHost>(
        &mut self,
        host: &H,
        r#type: base_command_type_e,
        name: &str,
    ) -> Option<&mut T> {
        let idx = Self::bucket_index(host, name);
        let mut node = self.buckets[idx].as_deref_mut();
        while let Some(n) = node {
            if n.r#type == r#type && host.q_stricmp(name, &n.name) == 0 {
                return Some(&mut n.basecmd);
            }
            node = n.next.as_deref_mut();
        }
        None
    }

    /// C: `BaseCmd_FindAll( name, &cmd, &alias, &cvar )` — все три типа одним
    /// проходом; порядок возврата `(cmd, alias, cvar)` как у out-параметров.
    /// Квирк: проход не останавливается на совпадении и перезаписывает слот ⇒
    /// при дублях одного типа побеждает старший (глубже в цепочке) узел.
    /// `HM_DONTCARE` и прочие типы игнорируются (`default:` в C).
    pub fn find_all<H: BaseCmdHost>(
        &self,
        host: &H,
        name: &str,
    ) -> (
        Option<&T>,
        Option<&T>,
        Option<&T>,
    ) {
        let (mut cmd, mut alias, mut cvar) = (None, None, None);
        let mut i = self.get_bucket(host, name);
        while let Some(node) = i {
            if host.q_stricmp(&node.name, name) == 0 {
                match node.r#type {
                    base_command_type_e::HM_CMD => cmd = Some(&node.basecmd),
                    base_command_type_e::HM_CMDALIAS => alias = Some(&node.basecmd),
                    base_command_type_e::HM_CVAR => cvar = Some(&node.basecmd),
                    _ => {}
                }
            }
            i = node.next.as_deref();
        }
        (cmd, alias, cvar)
    }

    /// C: `BaseCmd_Insert( type, basecmd, name )` — новый узел в голову бакета.
    pub fn insert<H: BaseCmdHost>(
        &mut self,
        host: &H,
        r#type: base_command_type_e,
        basecmd: T,
        name: impl Into<String>,
    ) {
        let name = name.into();
        let idx = Self::bucket_index(host, &name);
        let mut elem = Box::new(base_command_hashmap_t::new(r#type, basecmd, name));
        elem.next = self.buckets[idx].take();
        self.buckets[idx] = Some(elem);
    }

    /// C: `BaseCmd_Replace( type, basecmd, name )` — только если совпали И тип,
    /// И имя (регистронезависимо). Используется, когда gamedll перерегистрирует
    /// собственную команду вместо движковой. При промахе — `MsgDev(D_ERROR, ...)`
    /// и `false`.
    pub fn replace<H: BaseCmdHost>(
        &mut self,
        host: &mut H,
        r#type: base_command_type_e,
        basecmd: T,
        name: &str,
    ) -> qboolean {
        let idx = Self::bucket_index(host, name);
        let mut cur = self.buckets[idx].as_deref_mut();
        while let Some(node) = cur {
            if node.r#type == r#type && host.q_stricmp(name, &node.name) == 0 {
                node.basecmd = basecmd;
                node.name = name.to_owned(); // C: i->name = name; may be freed after
                return qboolean::True;
            }
            cur = node.next.as_deref_mut();
        }
        host.msg_dev_error(&format!("BaseCmd_Replace: couldn't find {}\n", name));
        qboolean::False
    }

    /// C: `BaseCmd_Remove( type, name )` — отцепляет узел. Квирк оригинала:
    /// сравнение ИМЕНИ здесь регистрозависимое (`Q_strcmp`), в отличие от
    /// остальных функций (см. тесты). При промахе — `MsgDev(D_ERROR, ...)`
    /// (в C функция `void`, поэтому и здесь `()`).
    pub fn remove<H: BaseCmdHost>(&mut self, host: &mut H, r#type: base_command_type_e, name: &str) {
        let idx = Self::bucket_index(host, name);
        let mut cur = &mut self.buckets[idx];
        loop {
            match cur {
                None => {
                    host.msg_dev_error(&format!("Couldn't find {} in buckets\n", name));
                    return;
                }
                Some(node)
                    if node.r#type == r#type && host.q_strcmp(&node.name, name) == 0 =>
                {
                    let removed = cur.take().expect("checked Some");
                    *cur = removed.next;
                    return;
                }
                Some(node) => {
                    cur = &mut node.next;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// Фейковая консоль/хост: записывает ошибки; умеет константный хеш
    /// (все имена в один бакет — для проверки цепочек) и счётчик сравнений
    /// (доказательство, что логика идёт через трейт).
    #[derive(Debug, Default)]
    struct FakeConsole {
        errors: Vec<String>,
        constant_hash: Option<u32>,
        icmp_calls: Cell<usize>,
    }

    impl FakeConsole {
        fn new() -> Self {
            Self::default()
        }
        fn colliding() -> Self {
            Self {
                constant_hash: Some(0),
                ..Self::default()
            }
        }
    }

    impl BaseCmdHost for FakeConsole {
        fn hash_key(&self, name: &str, hash_size: u32) -> u32 {
            self.constant_hash
                .unwrap_or_else(|| com_hash_key(name, hash_size))
        }
        fn q_stricmp(&self, a: &str, b: &str) -> i32 {
            self.icmp_calls.set(self.icmp_calls.get() + 1);
            crate::q_stricmp(a, b)
        }
        fn msg_dev_error(&mut self, msg: &str) {
            self.errors.push(msg.to_owned());
        }
    }

    fn chain_names<'a, T>(mut node: Option<&'a base_command_hashmap_t<T>>) -> Vec<&'a str> {
        let mut out = Vec::new();
        while let Some(n) = node {
            out.push(n.name.as_str());
            node = n.next.as_deref();
        }
        out
    }

    #[test]
    fn hash_key_matches_c_algorithm() {
        assert_eq!(com_hash_key("", 256), 0);
        assert_eq!(com_hash_key("a", 256), 97);
        assert_eq!(com_hash_key("A", 256), 97); // Q_tolower
        // i=0: 97; i=1: (97+1)*37+98 = 3724; 3724 % 256 = 140
        assert_eq!(com_hash_key("ab", 256), 140);
        assert_eq!(com_hash_key("AB", 256), 140);
        assert_eq!(com_hash_key("anything", 0), 0); // guard вместо C UB
        assert!(com_hash_key("a very long command name for wrapping", 256) < 256);
    }

    #[test]
    fn string_compare_matches_c() {
        assert_eq!(q_stricmp("Map", "mAP"), 0);
        assert_eq!(q_stricmp("", ""), 0);
        assert!(q_stricmp("map", "maps") < 0);
        assert!(q_stricmp("maps", "map") > 0);
        assert!(q_stricmp("b", "A") > 0);
        assert!(q_stricmp("a", "B") < 0);
        assert_eq!(q_strcmp("Map", "Map"), 0);
        assert!(q_strcmp("Map", "map") != 0); // регистрозависимо
        assert!(q_strcmp("map", "maps") < 0);
        assert!(q_strcmp("", "x") < 0);
    }

    #[test]
    fn insert_and_find_case_insensitive_by_type() {
        let host = FakeConsole::new();
        let mut map: BaseCmdMap<usize> = BaseCmdMap::new();
        map.insert(&host, base_command_type_e::HM_CMD, 42, "Map");

        assert_eq!(map.find(&host, base_command_type_e::HM_CMD, "MAP"), Some(&42));
        assert_eq!(map.find(&host, base_command_type_e::HM_CMD, "map"), Some(&42));
        // другой тип / другое имя — промах
        assert_eq!(map.find(&host, base_command_type_e::HM_CVAR, "map"), None);
        assert_eq!(map.find(&host, base_command_type_e::HM_CMD, "quit"), None);
        assert!(host.icmp_calls.get() > 0); // логика реально ходит через трейт
    }

    #[test]
    fn find_mut_updates_payload() {
        let host = FakeConsole::new();
        let mut map: BaseCmdMap<usize> = BaseCmdMap::new();
        map.insert(&host, base_command_type_e::HM_CVAR, 1, "sv_cheats");
        *map.find_mut(&host, base_command_type_e::HM_CVAR, "SV_CHEATS").unwrap() = 9;
        assert_eq!(map.find(&host, base_command_type_e::HM_CVAR, "sv_cheats"), Some(&9));
    }

    #[test]
    fn find_all_collects_each_type() {
        let host = FakeConsole::new();
        let mut map: BaseCmdMap<usize> = BaseCmdMap::new();
        map.insert(&host, base_command_type_e::HM_CVAR, 3, "name");
        map.insert(&host, base_command_type_e::HM_CMD, 1, "name");
        map.insert(&host, base_command_type_e::HM_CMDALIAS, 2, "NAME");
        map.insert(&host, base_command_type_e::HM_DONTCARE, 4, "name");
        map.insert(&host, base_command_type_e::HM_CMD, 5, "other");

        let (cmd, alias, cvar) = map.find_all(&host, "NaMe");
        assert_eq!(cmd, Some(&1));
        assert_eq!(alias, Some(&2));
        assert_eq!(cvar, Some(&3));

        let (cmd, alias, cvar) = map.find_all(&host, "missing");
        assert_eq!((cmd, alias, cvar), (None, None, None));
    }

    #[test]
    fn duplicates_find_newest_find_all_oldest() {
        // Квирк: FindAll перезаписывает слот на каждом совпадении.
        let host = FakeConsole::new();
        let mut map: BaseCmdMap<usize> = BaseCmdMap::new();
        map.insert(&host, base_command_type_e::HM_CMD, 1, "dup"); // старший
        map.insert(&host, base_command_type_e::HM_CMD, 2, "dup"); // в голове

        assert_eq!(map.find(&host, base_command_type_e::HM_CMD, "dup"), Some(&2));
        let (cmd, _, _) = map.find_all(&host, "dup");
        assert_eq!(cmd, Some(&1));
    }

    #[test]
    fn dontcare_findable_but_ignored_by_find_all() {
        let host = FakeConsole::new();
        let mut map: BaseCmdMap<usize> = BaseCmdMap::new();
        map.insert(&host, base_command_type_e::HM_DONTCARE, 7, "x");
        assert_eq!(
            map.find(&host, base_command_type_e::HM_DONTCARE, "x"),
            Some(&7)
        );
        assert_eq!(map.find_all(&host, "x"), (None, None, None));
    }

    #[test]
    fn replace_success_swaps_payload_and_name() {
        let mut host = FakeConsole::new();
        let mut map: BaseCmdMap<usize> = BaseCmdMap::new();
        map.insert(&host, base_command_type_e::HM_CMD, 1, "OldName");

        let ok = map.replace(&mut host, base_command_type_e::HM_CMD, 2, "oldname");
        assert_eq!(ok, qboolean::True);
        assert!(bool::from(ok));
        assert_eq!(map.find(&host, base_command_type_e::HM_CMD, "OLDNAME"), Some(&2));
        // сохранённое имя заменено новым написанием (C: i->name = name)
        let bucket = map.get_bucket(&host, "oldname").unwrap();
        assert_eq!(bucket.name, "oldname");
        assert!(host.errors.is_empty());
    }

    #[test]
    fn replace_failure_logs_exact_c_error() {
        let mut host = FakeConsole::new();
        let mut map: BaseCmdMap<usize> = BaseCmdMap::new();
        map.insert(&host, base_command_type_e::HM_CMD, 1, "present");

        // нет такого имени
        assert_eq!(
            map.replace(&mut host, base_command_type_e::HM_CMD, 2, "ghost"),
            qboolean::False
        );
        // имя есть, но тип другой
        assert_eq!(
            map.replace(&mut host, base_command_type_e::HM_CVAR, 2, "present"),
            qboolean::False
        );
        assert_eq!(
            host.errors,
            vec![
                "BaseCmd_Replace: couldn't find ghost\n".to_string(),
                "BaseCmd_Replace: couldn't find present\n".to_string(),
            ]
        );
        assert_eq!(map.find(&host, base_command_type_e::HM_CMD, "present"), Some(&1));
    }

    #[test]
    fn remove_is_case_sensitive_unlike_find() {
        let mut host = FakeConsole::new();
        let mut map: BaseCmdMap<usize> = BaseCmdMap::new();
        map.insert(&host, base_command_type_e::HM_CMD, 1, "Foo");

        map.remove(&mut host, base_command_type_e::HM_CMD, "foo"); // Q_strcmp: промах
        assert_eq!(host.errors, vec!["Couldn't find foo in buckets\n".to_string()]);
        assert_eq!(map.find(&host, base_command_type_e::HM_CMD, "foo"), Some(&1));

        map.remove(&mut host, base_command_type_e::HM_CMD, "Foo"); // точное совпадение
        assert_eq!(map.find(&host, base_command_type_e::HM_CMD, "Foo"), None);
        assert_eq!(host.errors.len(), 1);
    }

    #[test]
    fn remove_missing_and_wrong_type_logs() {
        let mut host = FakeConsole::new();
        let mut map: BaseCmdMap<usize> = BaseCmdMap::new();
        map.insert(&host, base_command_type_e::HM_CMD, 1, "here");
        map.remove(&mut host, base_command_type_e::HM_CVAR, "here");
        map.remove(&mut host, base_command_type_e::HM_CMD, "nowhere");
        assert_eq!(
            host.errors,
            vec![
                "Couldn't find here in buckets\n".to_string(),
                "Couldn't find nowhere in buckets\n".to_string(),
            ]
        );
        assert_eq!(map.find(&host, base_command_type_e::HM_CMD, "here"), Some(&1));
    }

    #[test]
    fn colliding_chain_order_and_unlink_positions() {
        // Константный хеш хоста: все в бакете 0, цепочка видна целиком.
        let mut host = FakeConsole::colliding();
        let mut map: BaseCmdMap<usize> = BaseCmdMap::new();
        map.insert(&host, base_command_type_e::HM_CMD, 1, "first");
        map.insert(&host, base_command_type_e::HM_CMD, 2, "second");
        map.insert(&host, base_command_type_e::HM_CMD, 3, "third");

        // head-insertion: порядок перевёрнут
        assert_eq!(
            chain_names(map.get_bucket(&host, "anything")),
            vec!["third", "second", "first"]
        );
        assert_eq!(BaseCmdMap::<usize>::bucket_index(&host, "zzz"), 0);

        map.remove(&mut host, base_command_type_e::HM_CMD, "second"); // середина
        assert_eq!(chain_names(map.get_bucket(&host, "x")), vec!["third", "first"]);
        map.remove(&mut host, base_command_type_e::HM_CMD, "third"); // голова
        assert_eq!(chain_names(map.get_bucket(&host, "x")), vec!["first"]);
        map.remove(&mut host, base_command_type_e::HM_CMD, "first"); // хвост/единственный
        assert!(map.get_bucket(&host, "x").is_none());
        assert!(host.errors.is_empty());
    }

    #[test]
    fn find_in_bucket_walks_chain_by_type_and_name() {
        let host = FakeConsole::colliding();
        let mut map: BaseCmdMap<usize> = BaseCmdMap::new();
        map.insert(&host, base_command_type_e::HM_CVAR, 10, "alpha");
        map.insert(&host, base_command_type_e::HM_CMD, 20, "beta");

        let head = map.get_bucket(&host, "beta");
        let found = BaseCmdMap::find_in_bucket(head, base_command_type_e::HM_CVAR, "ALPHA", &host)
            .unwrap();
        assert_eq!(found.basecmd, 10);
        assert!(BaseCmdMap::find_in_bucket(
            head,
            base_command_type_e::HM_CMD,
            "alpha",
            &host
        )
        .is_none());
        assert!(BaseCmdMap::<usize>::find_in_bucket(None, base_command_type_e::HM_CMD, "beta", &host).is_none());
    }

    #[test]
    fn init_clears_everything() {
        let mut host = FakeConsole::new();
        let mut map: BaseCmdMap<usize> = BaseCmdMap::new();
        map.insert(&host, base_command_type_e::HM_CMD, 1, "a");
        map.insert(&host, base_command_type_e::HM_CVAR, 2, "b");
        map.init();
        assert_eq!(map.find(&host, base_command_type_e::HM_CMD, "a"), None);
        assert_eq!(map.find_all(&host, "b"), (None, None, None));
        // и карта пригодна дальше (с ошибкой — только remove)
        map.remove(&mut host, base_command_type_e::HM_CMD, "a");
        assert_eq!(host.errors, vec!["Couldn't find a in buckets\n".to_string()]);
    }

    #[test]
    fn enum_values_match_c() {
        assert_eq!(base_command_type_e::HM_DONTCARE.to_i32(), 0);
        assert_eq!(base_command_type_e::HM_CVAR.to_i32(), 1);
        assert_eq!(base_command_type_e::HM_CMD.to_i32(), 2);
        assert_eq!(base_command_type_e::HM_CMDALIAS.to_i32(), 3);
        assert_eq!(base_command_type_e::from_i32(2), Some(base_command_type_e::HM_CMD));
        assert_eq!(base_command_type_e::from_i32(99), None);
        assert_eq!(HASH_SIZE, 256);
        assert!(XASH_HASHED_VARS);
    }

    #[test]
    fn default_host_smoke() {
        let mut host = DefaultConsoleHost;
        let mut map: BaseCmdMap<usize> = BaseCmdMap::new();
        map.insert(&host, base_command_type_e::HM_CMD, 1, "quit");
        assert_eq!(map.find(&host, base_command_type_e::HM_CMD, "QUIT"), Some(&1));
        assert_eq!(
            map.replace(&mut host, base_command_type_e::HM_CMD, 2, "quit"),
            qboolean::True
        );
    }
}
