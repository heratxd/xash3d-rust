//! Порт `xash3d/engine/common/infostring.c` — network info strings.
//!
//! Формат: `\ключ\значение\ключ\значение…`. Экранирования НЕТ: `\` — только
//! разделитель пар, литеральный `\` в ключе/значении запрещён валидацией
//! (`info_set_value_for_*`). Логика перенесена побайтно, включая квирки C:
//!
//! - [`info_value_for_key`] и [`info_remove_key`] по-разному относятся к `\n`:
//!   в поиске значения `\n` — терминатор токена, в удалении — обычный символ.
//! - `;` в [`info_set_value_for_star_key`] проверяется только в ключе, не в
//!   значении (баг C сохранён); `"` и `\` — в обоих.
//! - Перезапись существующего ключа удаляет только ПЕРВОЕ вхождение и дописывает
//!   пару в конец; дубли в буфере остаются.
//! - При переполнении `maxsize`: старая пара удалена ДО проверки, возвращается
//!   `true` даже если новое значение не влезло; важные ключи (`model`/`name` —
//!   важность 2, `*…`/`rate`/… — 1) вытесняют наибольшую менее важную пару.
//! - В [`info_find_largest_key`] ключ длиннее `MAX_INFO_KEY` обрезается на 64
//!   байтах, а хвост ключа считается частью значения (как в C).
//!
//! C-string / fixed-buffer семантика:
//! - Все входные строки трактуются как C-строки: содержимое после первого `\0`
//!   невидимо (`eff`-обрезка). Для мутаций `&mut String` — модель `char*` буфера
//!   (длина = `strlen`); при коммите после удаления хвост после NUL отбрасывается
//!   (в C там мусор после нового NUL, для C-строк невидимый).
//! - Константы: `MAX_INFO_STRING=256` (common.h), локальные `MAX_INFO_KEY=64`,
//!   `MAX_INFO_VALUE=64`, статический буфер `infostring[1024]` для `Cvar_*info`.
//! - Токены в парсинге копируются в буферы на 256 байт; в C токен длиннее 255 —
//!   overflow (UB). Здесь токен безопасно обрезается до 255 байт при сравнении/
//!   печати/возврате (для возврата — до границы символа), сканирование при этом
//!   потребляет токен целиком.
//! - `Q_strncpy(dst, src, 64)` в `Info_FindLargestKey` копирует ≤63 байт + NUL —
//!   так и смоделировано. `snprintf(new[1024], …)` в SetValue недостижим после
//!   валидации длин (ключ+значение ≤ 63+63).
//! - Проверка переполнения в C: `len(new)+len(s) > maxsize` — при равенстве
//!   пара вписывается впритык (в C на единицу за буфером при `maxsize==размер`);
//!   здесь длина строки может равняться `maxsize`.
//! - Статическая алиасящая семантика заменена снапшотами: двойной буфер
//!   `value[2]` в `Info_ValueForKey`, статический `largestKey` и статический
//!   `infostring` возвращают копии/срезы, не затираемые следующими вызовами.
//! - `Msg`/`MsgDev` не выводятся (dedup: логирование — дело вызывающего);
//!   коды возврата и порядок проверок сохранены.

/// `MAX_INFO_STRING` из common.h — размер инфо-строки в сети.
pub const MAX_INFO_STRING: usize = 256;
/// `MAX_INFO_KEY` из infostring.c (локальный `#define`).
pub const MAX_INFO_KEY: usize = 64;
/// `MAX_INFO_VALUE` из infostring.c (локальный `#define`).
pub const MAX_INFO_VALUE: usize = 64;
/// Размер статического буфера `infostring[MAX_INFO_STRING*4]` для `Cvar_*info`.
pub const INFOSTRING_BUFFER_SIZE: usize = MAX_INFO_STRING * 4;

/// Флаг cvar `CVAR_USERINFO = BIT(1)` (crtlib.h, dedup при интеграции).
pub const CVAR_USERINFO: i32 = 1 << 1;
/// Флаг cvar `CVAR_SERVERINFO = BIT(10)` (crtlib.h, dedup при интеграции).
pub const CVAR_SERVERINFO: i32 = 1 << 10;
/// Флаг cvar `CVAR_PHYSICINFO = BIT(11)` (crtlib.h, dedup при интеграции).
pub const CVAR_PHYSICINFO: i32 = 1 << 11;

/// Вид собираемой инфо-строки: какому флагу cvar соответствует вызываемый
/// в C `Cvar_LookupVars(checkbit, …)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CvarInfoKind {
    Userinfo,
    Serverinfo,
    Physicinfo,
}

impl CvarInfoKind {
    /// Значение флага `checkbit` для `Cvar_LookupVars`.
    pub fn flag(self) -> i32 {
        match self {
            CvarInfoKind::Userinfo => CVAR_USERINFO,
            CvarInfoKind::Serverinfo => CVAR_SERVERINFO,
            CvarInfoKind::Physicinfo => CVAR_PHYSICINFO,
        }
    }
}

/// Видимая часть C-строки: байты до первого `\0`.
fn eff(s: &str) -> &[u8] {
    eff_slice(s.as_bytes())
}

fn eff_slice(b: &[u8]) -> &[u8] {
    let n = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    &b[..n]
}

fn capped(b: &[u8], cap: usize) -> &[u8] {
    &b[..b.len().min(cap)]
}

fn lossy(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// Печать текущей пары ключ-значение (C: `Info_Print`, вывод через `Msg`).
///
/// Возвращает ровно то, что C вывел бы в `Msg`: ключ, дополненный пробелами
/// до ширины 20 (если короче), затем значение с `\n`; если после ключа нет
/// `\`, выводится `(null)\n` и печать останавливается. Только один ведущий
/// `\` пропускается. `\n` здесь НЕ терминатор (в отличие от
/// [`info_value_for_key`]).
pub fn info_print(s: &str) -> String {
    let b = eff(s);
    let mut i = 0usize;
    let mut out = String::new();
    if i < b.len() && b[i] == b'\\' {
        i += 1;
    }
    while i < b.len() {
        let ks = i;
        while i < b.len() && b[i] != b'\\' {
            i += 1;
        }
        let key_tok = &b[ks..i];
        let key = capped(key_tok, MAX_INFO_STRING - 1);
        out.push_str(&lossy(key));
        if key.len() < 20 {
            out.push_str(&" ".repeat(20 - key.len()));
        }
        if i >= b.len() {
            out.push_str("(null)\n");
            return out;
        }
        i += 1; // пропуск '\'
        let vs = i;
        while i < b.len() && b[i] != b'\\' {
            i += 1;
        }
        out.push_str(&lossy(capped(&b[vs..i], MAX_INFO_STRING - 1)));
        out.push('\n');
        if i < b.len() {
            i += 1;
        }
    }
    out
}

/// Поиск значения по ключу (C: `Info_ValueForKey`).
///
/// Возвращает срез-подстроку значения или `""`, если ключа нет. В C результат
/// — указатель на один из двух статических буферов (третий вызов затирает
/// первый); здесь — срез исходной строки, живёт с ней. Терминаторы токенов —
/// `\` и `\n`; `\n` после значения при промахе съедается вместе с разделителем,
/// из-за чего следующий ключ может оказаться пустым (квирк C сохранён).
pub fn info_value_for_key<'a>(s: &'a str, key: &str) -> &'a str {
    let b = eff(s);
    let key_b = eff(key);
    let mut i = 0usize;
    if i < b.len() && b[i] == b'\\' {
        i += 1;
    }
    loop {
        let ks = i;
        while i < b.len() && b[i] != b'\\' && b[i] != b'\n' {
            i += 1;
        }
        if i >= b.len() {
            return "";
        }
        let pkey = capped(&b[ks..i], MAX_INFO_STRING - 1);
        i += 1;
        let vs = i;
        while i < b.len() && b[i] != b'\\' && b[i] != b'\n' {
            i += 1;
        }
        if pkey == key_b {
            let tok_len = (i - vs).min(MAX_INFO_STRING - 1);
            let mut end = vs + tok_len;
            while end > vs && !s.is_char_boundary(end) {
                end -= 1;
            }
            return &s[vs..end];
        }
        if i >= b.len() {
            return "";
        }
        i += 1;
    }
}

/// Ядро `Info_RemoveKey` над эффективным байтовым содержимым буфера.
/// Удаляет первое совпадение `strcpy(start, s)`-стилем (сдвигом хвоста).
fn remove_key_bytes(buf: &mut Vec<u8>, key: &[u8]) -> bool {
    let key_b = eff_slice(key);
    if key_b.contains(&b'\\') {
        return false;
    }
    let mut i = 0usize;
    loop {
        let start = i;
        if i < buf.len() && buf[i] == b'\\' {
            i += 1;
        }
        let ks = i;
        while i < buf.len() && buf[i] != b'\\' {
            i += 1;
        }
        if i >= buf.len() {
            return false;
        }
        let pkey = capped(&buf[ks..i], MAX_INFO_STRING - 1).to_vec();
        i += 1;
        while i < buf.len() && buf[i] != b'\\' {
            i += 1;
        }
        if pkey == key_b {
            buf.drain(start..i);
            return true;
        }
        if i >= buf.len() {
            return false;
        }
    }
}

/// Удаление пары по ключу из буфера (C: `Info_RemoveKey`, мутирует `s`).
///
/// Ключ с `\` — `false` без изменений. Ключ без последующего `\`
/// (строка оборвалась на ключе) не удаляется. Удаляется только первое
/// вхождение. `\n` терминатором не является.
pub fn info_remove_key(s: &mut String, key: &str) -> bool {
    let mut buf = eff(s).to_vec();
    if remove_key_bytes(&mut buf, eff(key)) {
        *s = lossy(&buf);
        true
    } else {
        false
    }
}

/// Удаление всех пар, ключ которых начинается с байта `prefix`
/// (C: `Info_RemovePrefixedKeys`). Пустой ключ матчится при `prefix == 0`
/// (в C `pkey[0] == '\0'`).
pub fn info_remove_prefixed_keys(s: &mut String, prefix: u8) {
    let mut buf = eff(s).to_vec();
    let mut changed = false;
    let mut i = 0usize;
    loop {
        if i < buf.len() && buf[i] == b'\\' {
            i += 1;
        }
        let ks = i;
        while i < buf.len() && buf[i] != b'\\' {
            i += 1;
        }
        if i >= buf.len() {
            break;
        }
        let first = if ks < i { buf[ks] } else { 0 };
        let pkey = capped(&buf[ks..i], MAX_INFO_STRING - 1).to_vec();
        i += 1;
        while i < buf.len() && buf[i] != b'\\' {
            i += 1;
        }
        if first == prefix && remove_key_bytes(&mut buf, &pkey) {
            // C: s = start (полный рестарт). Если удаление не удалось
            // (токен >255 байт, в C — UB) продолжаем сканирование с места,
            // чтобы не зациклиться.
            changed = true;
            i = 0;
        }
        if i >= buf.len() {
            break;
        }
    }
    if changed {
        *s = lossy(&buf);
    }
}

/// Валидность строки (C: `Info_Validate`): запрещены `"` и `;`.
pub fn info_validate(s: &str) -> bool {
    let b = eff(s);
    !b.contains(&b'"') && !b.contains(&b';')
}

fn key_importance_bytes(key: &[u8]) -> i32 {
    let k = eff_slice(key);
    if k == b"model" || k == b"name" {
        return 2;
    }
    if !k.is_empty() && k[0] == b'*' {
        return 1;
    }
    if k == b"rate"
        || k == b"cl_lw"
        || k == b"cl_lc"
        || k == b"cl_updaterate"
        || k == b"hltv"
    {
        return 1;
    }
    0
}

/// Важность ключа (C: статическая `Info_KeyImportance`): `model`/`name` — 2;
/// `*…`, `rate`, `cl_lw`, `cl_lc`, `cl_updaterate`, `hltv` — 1; иначе 0.
pub fn info_key_importance(key: &str) -> i32 {
    key_importance_bytes(eff(key))
}

fn find_largest_key_bytes(b: &[u8], importance: i32) -> Vec<u8> {
    let b = eff_slice(b);
    let mut i = 0usize;
    if i < b.len() && b[i] == b'\\' {
        i += 1;
    }
    let mut largest: Vec<u8> = Vec::new();
    let mut largest_size = 0usize;
    while i < b.len() {
        let ks = i;
        let mut key_size = 0usize;
        while key_size < MAX_INFO_KEY && i < b.len() && b[i] != b'\\' {
            i += 1;
            key_size += 1;
        }
        let k_end = i;
        if i >= b.len() {
            break;
        }
        if b[i] == b'\\' {
            i += 1;
        }
        let mut value_size = 0usize;
        while i < b.len() && b[i] != b'\\' {
            value_size += 1;
            i += 1;
        }
        let key_tok = &b[ks..k_end];
        if largest_size < key_size + value_size
            && key_importance_bytes(key_tok) < importance
        {
            largest_size = key_size + value_size;
            // Q_strncpy(largestKey, key, 64): не более 63 байт + NUL.
            largest = capped(key_tok, MAX_INFO_KEY - 1).to_vec();
        }
        if i < b.len() {
            i += 1;
        }
    }
    largest
}

/// Наибольшая (ключ+значение) пара с важностью < `importance`
/// (C: статическая `Info_FindLargestKey`, возвращает статический буфер —
/// здесь копия). При равенстве размеров побеждает первая пара. Ключ без
/// значения (нет завершающего `\`) игнорируется.
pub fn info_find_largest_key(s: &str, importance: i32) -> String {
    lossy(&find_largest_key_bytes(eff(s), importance))
}

/// Установка пары, разрешены `*`-ключи (C: `Info_SetValueForStarKey`).
///
/// Порядок и квирки C сохранены один в один (см. документацию модуля):
/// валидация (`\`, `;` только в ключе, `"`, длины ≤ 63 байт) ДО удаления
/// старой пары; `value == None` или пустое — просто удалить ключ и `true`
/// (в C `NULL` разыменовывался первой же проверкой — отклонение ради
/// безопасности); при переполнении `maxsize` возвращается `true`, даже если
/// значение не сохранено. Дописываются только байты ≥ 32 (`c & 255`,
/// управляющие символы отбрасываются).
pub fn info_set_value_for_star_key(
    s: &mut String,
    key: &str,
    value: Option<&str>,
    maxsize: usize,
) -> bool {
    let key_b = eff(key);
    let val_b = value.map(eff);
    if key_b.contains(&b'\\') || val_b.map_or(false, |v| v.contains(&b'\\')) {
        return false;
    }
    // C: ';' проверяется только в ключе — баг сохранён сознательно.
    if key_b.contains(&b';') {
        return false;
    }
    if key_b.contains(&b'"') || val_b.map_or(false, |v| v.contains(&b'"')) {
        return false;
    }
    if key_b.len() > MAX_INFO_KEY - 1
        || val_b.map_or(false, |v| v.len() > MAX_INFO_VALUE - 1)
    {
        return false;
    }

    info_remove_key(s, key);

    let val_b = match val_b {
        Some(v) if !v.is_empty() => v,
        _ => return true, // just clear variable
    };

    // Q_snprintf(new[1024], "\\%s\\%s", key, value) — усечение недостижимо
    // после проверок длин (≤ 63+63+2 байт).
    let mut new_pair: Vec<u8> = Vec::with_capacity(key_b.len() + val_b.len() + 2);
    new_pair.push(b'\\');
    new_pair.extend_from_slice(key_b);
    new_pair.push(b'\\');
    new_pair.extend_from_slice(val_b);

    if new_pair.len() + eff(s).len() > maxsize {
        let importance = info_key_importance(key);
        if importance != 0 {
            // do { large = FindLargest; RemoveKey(large) }
            // while (overflow && *large != 0)
            let large_key = loop {
                let found = info_find_largest_key(s, importance);
                info_remove_key(s, &found);
                if !(new_pair.len() + eff(s).len() > maxsize
                    && !found.is_empty())
                {
                    break found;
                }
            };
            if large_key.is_empty() {
                return true; // info changed, new value can't be saved
            }
        } else {
            return true; // info changed, new value can't be saved
        }
    }

    let mut out = eff(s).to_vec();
    out.extend(new_pair.iter().copied().filter(|&c| c >= 32));
    *s = lossy(&out);
    true
}

/// Установка пары, `*`-ключи запрещены (C: `Info_SetValueForKey`).
pub fn info_set_value_for_key(
    s: &mut String,
    key: &str,
    value: Option<&str>,
    maxsize: usize,
) -> bool {
    if eff(key).first() == Some(&b'*') {
        return false;
    }
    info_set_value_for_star_key(s, key, value, maxsize)
}

/// Источник cvar для построения инфо-строк — минимальная локальная замена
/// движкового `Cvar_LookupVars(checkbit, buffer, ptr, callback)` (**dedup**:
/// при интеграции реализуется движком, возвращает уже отфильтрованные по
/// флагу `checkbit` пары имя/значение в порядке обхода).
pub trait CvarSource {
    fn lookup_vars(&self, checkbit: i32) -> Vec<(String, String)>;
}

impl CvarSource for Vec<(String, String)> {
    fn lookup_vars(&self, _checkbit: i32) -> Vec<(String, String)> {
        self.clone()
    }
}

impl CvarSource for [(&str, &str)] {
    fn lookup_vars(&self, _checkbit: i32) -> Vec<(String, String)> {
        self.iter()
            .map(|&(a, b)| (a.to_owned(), b.to_owned()))
            .collect()
    }
}

/// Модель статического `static char infostring[MAX_INFO_STRING*4]` и его
/// жизненного цикла: `fill`/`set_pair` начинают с `infostring[0] = 0`.
/// Данные хранятся как NUL-терминированный фиксированный буфер; `as_str`
/// видит только до первого NUL.
pub struct CvarInfoBuffer {
    bytes: [u8; INFOSTRING_BUFFER_SIZE],
}

impl CvarInfoBuffer {
    pub fn new() -> Self {
        Self {
            bytes: [0; INFOSTRING_BUFFER_SIZE],
        }
    }

    /// `infostring[0] = 0` — очистка предыдущего содержимого.
    pub fn clear(&mut self) {
        self.bytes = [0; INFOSTRING_BUFFER_SIZE];
    }

    /// Видимое содержимое (до первого NUL); пусто, если буфер не заполнялся.
    pub fn as_str(&self) -> &str {
        let n = self
            .bytes
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(self.bytes.len());
        std::str::from_utf8(&self.bytes[..n]).unwrap_or("")
    }

    /// Длина в байтах (как `Q_strlen(infostring)`).
    pub fn len(&self) -> usize {
        self.as_str().len()
    }

    pub fn is_empty(&self) -> bool {
        self.bytes[0] == 0
    }

    fn store(&mut self, s: &str) {
        self.clear();
        let b = eff(s);
        let n = b.len().min(INFOSTRING_BUFFER_SIZE - 1);
        self.bytes[..n].copy_from_slice(&b[..n]);
    }

    /// Колбэк `Cvar_LookupBitInfo`: одна пара через
    /// [`info_set_value_for_key`] с `maxsize = MAX_INFO_STRING`
    /// (в C так, хотя сам буфер на 1024 байта — сохранено).
    pub fn set_pair(&mut self, name: &str, string: &str) {
        let mut cur = self.as_str().to_owned();
        info_set_value_for_key(&mut cur, name, Some(string), MAX_INFO_STRING);
        self.store(&cur);
    }

    /// Заполнить с нуля парами (модель `Cvar_LookupVars` поверх готового
    /// отфильтрованного списка). `kind` в standalone-сборке не влияет на
    /// строки (в движке он выбирает сам список) — только документирует флаг.
    pub fn fill(&mut self, _kind: CvarInfoKind, vars: &[(&str, &str)]) {
        self.clear();
        for &(name, string) in vars {
            self.set_pair(name, string);
        }
    }
}

impl Default for CvarInfoBuffer {
    fn default() -> Self {
        Self::new()
    }
}

/// Свободная форма колбэка `Cvar_LookupBitInfo(name, string, info, unused)`.
pub fn cvar_lookup_bit_info(buf: &mut CvarInfoBuffer, name: &str, string: &str) {
    buf.set_pair(name, string);
}

/// Сборка инфо-строки из готовых пар (**dedup**: обход cvar движка заменён
/// списком, который в движке даёт `Cvar_LookupVars`). Возвращается owned
/// копия; в C — указатель на статический буфер, затираемый следующим вызовом.
pub fn build_cvar_info(kind: CvarInfoKind, vars: &[(&str, &str)]) -> String {
    let mut buf = CvarInfoBuffer::new();
    buf.fill(kind, vars);
    buf.as_str().to_owned()
}

/// `Cvar_Userinfo`: пары cvar с флагом `CVAR_USERINFO`.
pub fn cvar_userinfo(vars: &[(&str, &str)]) -> String {
    build_cvar_info(CvarInfoKind::Userinfo, vars)
}

/// `Cvar_Serverinfo`: пары cvar с флагом `CVAR_SERVERINFO`.
pub fn cvar_serverinfo(vars: &[(&str, &str)]) -> String {
    build_cvar_info(CvarInfoKind::Serverinfo, vars)
}

/// `Cvar_Physicinfo`: пары cvar с флагом `CVAR_PHYSICINFO`.
pub fn cvar_physicinfo(vars: &[(&str, &str)]) -> String {
    build_cvar_info(CvarInfoKind::Physicinfo, vars)
}

/// Сборка через [`CvarSource`] (точка интеграции движкового обхода cvar).
pub fn cvar_info_from<S: CvarSource + ?Sized>(
    src: &S,
    kind: CvarInfoKind,
) -> String {
    let pairs = src.lookup_vars(kind.flag());
    let refs: Vec<(&str, &str)> = pairs
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    build_cvar_info(kind, &refs)
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- Info_ValueForKey ----

    #[test]
    fn value_basic() {
        let s = r"\name\Bob\rate\100";
        assert_eq!(info_value_for_key(s, "name"), "Bob");
        assert_eq!(info_value_for_key(s, "rate"), "100");
        assert_eq!(info_value_for_key(s, "missing"), "");
    }

    #[test]
    fn value_no_leading_backslash_and_empty() {
        assert_eq!(info_value_for_key(r"a\b\c\d", "a"), "b");
        assert_eq!(info_value_for_key(r"a\b\c\d", "c"), "d");
        assert_eq!(info_value_for_key("", "k"), "");
        assert_eq!(info_value_for_key("\\", "k"), "");
        // ключ без значения (нет завершающего '\')
        assert_eq!(info_value_for_key(r"\k", "k"), "");
        // пустое значение
        assert_eq!(info_value_for_key(r"\k\", "k"), "");
        // пустой ключ
        assert_eq!(info_value_for_key(r"\\v", ""), "v");
    }

    #[test]
    fn value_newline_terminators() {
        // '\n' закрывает и ключ, и значение
        assert_eq!(info_value_for_key("\\k\nv", "k"), "v");
        assert_eq!(info_value_for_key("\\k\\v\n", "k"), "v");
        // квирк C: '\n' после значения при промахе съедается как разделитель,
        // следующий '\' даёт пустой ключ — "x" не находится, "" находит "x"
        let s = "\\k\\v\n\\x\\y";
        assert_eq!(info_value_for_key(s, "x"), "");
        assert_eq!(info_value_for_key(s, ""), "x");
    }

    #[test]
    fn value_first_duplicate_wins() {
        assert_eq!(info_value_for_key(r"\k\1\k\2", "k"), "1");
    }

    #[test]
    fn value_stops_at_nul() {
        let s = "\\k\\v\u{0}\\k2\\v2";
        assert_eq!(info_value_for_key(s, "k"), "v");
        assert_eq!(info_value_for_key(s, "k2"), "");
    }

    // ---- Info_RemoveKey ----

    #[test]
    fn remove_basic_positions() {
        let mut s = r"\a\1\b\2\c\3".to_string();
        assert!(info_remove_key(&mut s, "b"));
        assert_eq!(s, r"\a\1\c\3");
        assert!(info_remove_key(&mut s, "a"));
        assert_eq!(s, r"\c\3");
        assert!(info_remove_key(&mut s, "c"));
        assert_eq!(s, "");
    }

    #[test]
    fn remove_missing_and_bad_key() {
        let mut s = r"\a\1".to_string();
        assert!(!info_remove_key(&mut s, "zzz"));
        assert_eq!(s, r"\a\1");
        assert!(!info_remove_key(&mut s, "a\\b"));
        assert_eq!(s, r"\a\1");
        assert!(!info_remove_key(&mut s, ""));
        assert_eq!(s, r"\a\1");
    }

    #[test]
    fn remove_quirks() {
        // ключ без завершающего '\' не удаляется, даже если совпал
        let mut s = r"\k".to_string();
        assert!(!info_remove_key(&mut s, "k"));
        assert_eq!(s, r"\k");
        // пустое значение удаляется
        let mut s = r"\k\".to_string();
        assert!(info_remove_key(&mut s, "k"));
        assert_eq!(s, "");
        // только первое вхождение
        let mut s = r"\k\1\k\2".to_string();
        assert!(info_remove_key(&mut s, "k"));
        assert_eq!(s, r"\k\2");
        // без ведущего '\'
        let mut s = r"a\1\b\2".to_string();
        assert!(info_remove_key(&mut s, "a"));
        assert_eq!(s, r"\b\2");
        // пустой ключ
        let mut s = r"\\v\k\x".to_string();
        assert!(info_remove_key(&mut s, ""));
        assert_eq!(s, r"\k\x");
        // '\n' — обычный символ при удалении
        let mut s = "\\k\\v1\nv2\\x\\y".to_string();
        assert!(info_remove_key(&mut s, "k"));
        assert_eq!(s, r"\x\y");
    }

    // ---- Info_RemovePrefixedKeys ----

    #[test]
    fn remove_prefixed() {
        let mut s = r"\*a\1\name\Bob\*b\2".to_string();
        info_remove_prefixed_keys(&mut s, b'*');
        assert_eq!(s, r"\name\Bob");

        let mut s = r"\name\Bob\nick\Al\rate\1".to_string();
        info_remove_prefixed_keys(&mut s, b'n');
        assert_eq!(s, r"\rate\1");

        let mut s = r"\name\Bob".to_string();
        info_remove_prefixed_keys(&mut s, b'z');
        assert_eq!(s, r"\name\Bob");

        // без ведущего '\'
        let mut s = r"name\Bob\*x\1".to_string();
        info_remove_prefixed_keys(&mut s, b'*');
        assert_eq!(s, r"name\Bob");

        // пустой ключ матчится на prefix 0
        let mut s = r"\\v\k\x".to_string();
        info_remove_prefixed_keys(&mut s, 0);
        assert_eq!(s, r"\k\x");

        let mut s = String::new();
        info_remove_prefixed_keys(&mut s, b'*');
        assert_eq!(s, "");
    }

    // ---- Info_Validate / importance ----

    #[test]
    fn validate_rules() {
        assert!(info_validate(r"\name\Bob"));
        assert!(info_validate(r"\path\a\b")); // '\' разрешён валидацией
        assert!(!info_validate("a\"b"));
        assert!(!info_validate("a;b"));
        assert!(!info_validate("\""));
        assert!(!info_validate(";"));
        // после NUL не видно
        assert!(info_validate("\u{0}\""));
    }

    #[test]
    fn importance_rules() {
        assert_eq!(info_key_importance("model"), 2);
        assert_eq!(info_key_importance("name"), 2);
        assert_eq!(info_key_importance("*model"), 1); // не 2: проверка model раньше
        assert_eq!(info_key_importance("*"), 1);
        assert_eq!(info_key_importance("rate"), 1);
        assert_eq!(info_key_importance("cl_lw"), 1);
        assert_eq!(info_key_importance("cl_lc"), 1);
        assert_eq!(info_key_importance("cl_updaterate"), 1);
        assert_eq!(info_key_importance("hltv"), 1);
        assert_eq!(info_key_importance("foo"), 0);
        assert_eq!(info_key_importance(""), 0);
        assert_eq!(info_key_importance("models"), 0);
    }

    // ---- Info_FindLargestKey ----

    #[test]
    fn find_largest_thresholds_and_ties() {
        let s = r"\rate\10000\foo\bar";
        assert_eq!(info_find_largest_key(s, 2), "rate"); // 4+5 > 3+3
        assert_eq!(info_find_largest_key(s, 1), "foo"); // rate (imp 1) исключён
        assert_eq!(info_find_largest_key(s, 0), ""); // imp < 0 невозможно

        let s = r"\ab\12\cd\34";
        assert_eq!(info_find_largest_key(s, 2), "ab"); // равенство — первая пара

        // model (imp 2) никогда не кандидат при importance=2
        assert_eq!(info_find_largest_key(r"\model\gordon", 2), "");
        // пара без значения игнорируется
        assert_eq!(info_find_largest_key(r"\onlykey", 2), "");
        assert_eq!(info_find_largest_key("", 2), "");
    }

    #[test]
    fn find_largest_long_key_quirk() {
        // ключ 70 'a': собран до 64, хвост (6) посчитан в значение;
        // Q_strncpy(...,64) обрезает результат до 63 байт
        let s = format!("\\{}\\v", "a".repeat(70));
        assert_eq!(info_find_largest_key(&s, 2), "a".repeat(63));
    }

    // ---- Info_SetValueForStarKey / Key ----

    #[test]
    fn set_basic_and_replace_moves_to_end() {
        let mut s = String::new();
        assert!(info_set_value_for_key(&mut s, "name", Some("Bob"), MAX_INFO_STRING));
        assert_eq!(s, r"\name\Bob");
        assert!(info_set_value_for_key(&mut s, "rate", Some("100"), MAX_INFO_STRING));
        assert_eq!(s, r"\name\Bob\rate\100");
        // перезапись: старая пара вырезана, новая дописана в конец
        assert!(info_set_value_for_key(&mut s, "name", Some("Al"), MAX_INFO_STRING));
        assert_eq!(s, r"\rate\100\name\Al");
    }

    #[test]
    fn set_empty_and_none_clears() {
        let mut s = r"\k\v\k2\v2".to_string();
        assert!(info_set_value_for_key(&mut s, "k", Some(""), MAX_INFO_STRING));
        assert_eq!(s, r"\k2\v2");
        assert!(info_set_value_for_key(&mut s, "k2", None, MAX_INFO_STRING));
        assert_eq!(s, "");
    }

    #[test]
    fn set_validation_rejections_leave_buffer_untouched() {
        let mut s = r"\a\b".to_string();
        // '\' в ключе/значении
        assert!(!info_set_value_for_key(&mut s, "k\\x", Some("v"), 256));
        assert!(!info_set_value_for_key(&mut s, "a", Some("v\\x"), 256));
        // ';' в ключе; '"' в ключе/значении
        assert!(!info_set_value_for_key(&mut s, "k;x", Some("v"), 256));
        assert!(!info_set_value_for_key(&mut s, "k\"x", Some("v"), 256));
        assert!(!info_set_value_for_key(&mut s, "a", Some("v\"x"), 256));
        // длинные ключ/значение (>63)
        assert!(!info_set_value_for_key(&mut s, &"k".repeat(64), Some("v"), 256));
        assert!(!info_set_value_for_key(&mut s, "a", Some(&"v".repeat(64)), 256));
        // ни разу не тронута (валидация до удаления старой пары)
        assert_eq!(s, r"\a\b");
    }

    #[test]
    fn set_semicolon_in_value_allowed_c_bug() {
        // C проверяет ';' только в ключе — значение с ';' проходит,
        // и результат после этого невалиден по Info_Validate
        let mut s = String::new();
        assert!(info_set_value_for_key(&mut s, "k", Some("a;b"), 256));
        assert_eq!(s, r"\k\a;b");
        assert!(!info_validate(&s));
    }

    #[test]
    fn set_length_boundaries_63_ok() {
        let mut s = String::new();
        let k63 = "k".repeat(63);
        let v63 = "v".repeat(63);
        assert!(info_set_value_for_star_key(&mut s, &k63, Some(&v63), 4096));
        assert_eq!(info_value_for_key(&s, &k63), v63);
        // 63 в байтах, не в символах: 32 кириллических буквы = 64 байта — отказ
        let mut s2 = String::new();
        assert!(!info_set_value_for_key(&mut s2, "k", Some(&"ж".repeat(32)), 4096));
        assert!(info_set_value_for_key(&mut s2, "k", Some(&"ж".repeat(31)), 4096));
    }

    #[test]
    fn set_star_key_rules() {
        let mut s = String::new();
        assert!(!info_set_value_for_key(&mut s, "*model", Some("g"), 256));
        assert_eq!(s, "");
        assert!(info_set_value_for_star_key(&mut s, "*model", Some("g"), 256));
        assert_eq!(s, r"\*model\g");
    }

    #[test]
    fn set_filters_control_bytes() {
        let mut s = String::new();
        assert!(info_set_value_for_key(&mut s, "k", Some("a\tb\nc\u{7f}d"), 256));
        assert_eq!(s, "\\k\\abc\u{7f}d"); // \t и \n отброшены, DEL (>=32) остался
    }

    #[test]
    fn set_duplicate_quirk() {
        // удаление только первого вхождения + append => дубль остаётся
        let mut s = r"\k\1\k\2".to_string();
        assert_eq!(info_value_for_key(&s, "k"), "1");
        assert!(info_set_value_for_key(&mut s, "k", Some("3"), 256));
        assert_eq!(s, r"\k\2\k\3");
        assert_eq!(info_value_for_key(&s, "k"), "2");
    }

    #[test]
    fn set_overflow_nonimportant_returns_true_and_drops_old() {
        let mut s = r"\name\Bob".to_string();
        assert!(info_set_value_for_key(&mut s, "foo", Some("bar"), 10));
        assert_eq!(s, r"\name\Bob"); // не влезло, буфер как был

        // старая пара удалена до проверки переполнения и не возвращается
        let mut s = r"\foo\old".to_string();
        assert!(info_set_value_for_key(&mut s, "foo", Some("newval"), 10));
        assert_eq!(s, "");
    }

    #[test]
    fn set_overflow_exact_fit_allowed() {
        // условие C строго '>', len == maxsize проходит
        let mut s = String::new();
        assert!(info_set_value_for_key(&mut s, "k", Some("v"), 4));
        assert_eq!(s, r"\k\v");
        assert_eq!(s.len(), 4);
    }

    #[test]
    fn set_overflow_important_evicts_largest() {
        let mut s = r"\longkeyname\longvalue\rate\1".to_string();
        assert!(info_set_value_for_key(&mut s, "name", Some("Bob"), 20));
        assert_eq!(s, r"\rate\1\name\Bob");
    }

    #[test]
    fn set_overflow_important_nothing_evictable() {
        let mut s = r"\model\gordon".to_string();
        assert!(info_set_value_for_key(&mut s, "name", Some("Bob"), 5));
        assert_eq!(s, r"\model\gordon"); // 'model' imp 2 не вытесняется
    }

    #[test]
    fn set_overflow_important_evicts_everything_then_gives_up_true() {
        let mut s = r"\foo\barbaz".to_string();
        assert!(info_set_value_for_key(&mut s, "name", Some("Bob"), 3));
        assert_eq!(s, ""); // вытеснение сохранено, значение не влезло всё равно
    }

    #[test]
    fn set_maxsize_256_fixed_buffer_roundtrip() {
        let mut s = String::new();
        for i in 0..40 {
            let k = format!("k{}", i);
            assert!(info_set_value_for_key(
                &mut s,
                &k,
                Some("xxxxxxxxxx"),
                MAX_INFO_STRING
            ));
        }
        assert!(s.len() <= MAX_INFO_STRING);
        assert_eq!(info_value_for_key(&s, "k0"), "xxxxxxxxxx");
        assert_eq!(info_value_for_key(&s, "k39"), ""); // не влезла
    }

    // ---- Info_Print ----

    #[test]
    fn print_basic() {
        let out = info_print(r"\name\Bob\rate\100");
        let expected = format!(
            "name{}Bob\nrate{}100\n",
            " ".repeat(16),
            " ".repeat(16)
        );
        assert_eq!(out, expected);
        // без ведущего '\' — так же
        assert_eq!(info_print(r"name\Bob"), info_print(r"\name\Bob"));
    }

    #[test]
    fn print_quirks() {
        // ключ без значения
        assert_eq!(
            info_print(r"\name"),
            format!("name{}(null)\n", " ".repeat(16))
        );
        assert_eq!(info_print(""), "");
        assert_eq!(info_print("\\"), "");
        // пустое значение
        assert_eq!(info_print("\\k\\"), format!("k{}\n", " ".repeat(19)));
        // ключ ровно 20 — без дополнения; 19 — один пробел
        let out = info_print(&format!("\\{}\\v", "k".repeat(20)));
        assert_eq!(out, format!("{}v\n", "k".repeat(20)));
        let out = info_print(&format!("\\{}\\v", "k".repeat(19)));
        assert_eq!(out, format!("{} v\n", "k".repeat(19)));
        // длинный ключ (>=20) печатается целиком
        let out = info_print(r"\verylongkeynamethatexceeds\v");
        assert_eq!(out, "verylongkeynamethatexceedsv\n");
        // '\n' в Print не терминатор: уходит в значение
        assert_eq!(
            info_print("\\k\\v\nrest"),
            format!("k{}v\nrest\n", " ".repeat(19))
        );
    }

    // ---- Cvar_*info ----

    #[test]
    fn cvar_flags_values() {
        assert_eq!(CVAR_USERINFO, 1 << 1);
        assert_eq!(CVAR_SERVERINFO, 1 << 10);
        assert_eq!(CVAR_PHYSICINFO, 1 << 11);
        assert_eq!(CvarInfoKind::Userinfo.flag(), CVAR_USERINFO);
        assert_eq!(CvarInfoKind::Serverinfo.flag(), CVAR_SERVERINFO);
        assert_eq!(CvarInfoKind::Physicinfo.flag(), CVAR_PHYSICINFO);
    }

    #[test]
    fn cvar_builders_from_pairs() {
        let vars: &[(&str, &str)] = &[
            ("name", "Bob"),
            ("*model", "g"), // отклоняется SetValueForKey
            ("rate", "100"),
            ("name", ""), // очищает name
        ];
        assert_eq!(cvar_userinfo(vars), r"\rate\100");
        assert_eq!(cvar_serverinfo(vars), r"\rate\100");
        assert_eq!(cvar_physicinfo(vars), r"\rate\100");
        assert_eq!(cvar_userinfo(&[]), "");
    }

    #[test]
    fn cvar_duplicate_pair_moves_to_end() {
        let vars: &[(&str, &str)] = &[("name", "A"), ("rate", "1"), ("name", "B")];
        assert_eq!(cvar_userinfo(vars), r"\rate\1\name\B");
    }

    #[test]
    fn cvar_info_buffer_fixed_semantics() {
        let mut buf = CvarInfoBuffer::new();
        assert!(buf.is_empty());
        assert_eq!(buf.as_str(), "");

        buf.fill(CvarInfoKind::Userinfo, &[("name", "Bob"), ("rate", "100")]);
        assert_eq!(buf.as_str(), r"\name\Bob\rate\100");
        assert_eq!(buf.len(), r"\name\Bob\rate\100".len());

        // повторное заполнение = infostring[0]=0 в начале Cvar_Userinfo
        buf.fill(CvarInfoKind::Serverinfo, &[("hostname", "srv")]);
        assert_eq!(buf.as_str(), r"\hostname\srv");

        cvar_lookup_bit_info(&mut buf, "mapname", "de_dust");
        assert_eq!(buf.as_str(), r"\hostname\srv\mapname\de_dust");

        buf.clear();
        assert!(buf.is_empty());
        assert_eq!(buf.as_str(), "");
    }

    #[test]
    fn cvar_info_from_source_trait() {
        let owned: Vec<(String, String)> = vec![
            ("name".to_string(), "Bob".to_string()),
            ("rate".to_string(), "100".to_string()),
        ];
        assert_eq!(
            cvar_info_from(&owned, CvarInfoKind::Userinfo),
            r"\name\Bob\rate\100"
        );
        let pairs: &[(&str, &str)] = &[("name", "Al")];
        assert_eq!(
            cvar_info_from(pairs, CvarInfoKind::Physicinfo),
            r"\name\Al"
        );
    }

    #[test]
    fn cvar_builder_respects_256_cap() {
        // Cvar_LookupBitInfo зовёт SetValueForKey с maxsize=MAX_INFO_STRING,
        // хотя буфер на 1024 байта
        let mut vars: Vec<(String, String)> = Vec::new();
        for i in 0..40 {
            vars.push((format!("key{}", i), "v".repeat(20)));
        }
        let refs: Vec<(&str, &str)> =
            vars.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        let s = cvar_serverinfo(&refs);
        assert!(s.len() <= MAX_INFO_STRING);
        assert_eq!(info_value_for_key(&s, "key0"), "v".repeat(20));
    }

    // ---- roundtrip ----

    #[test]
    fn roundtrip_set_get_remove() {
        let mut s = String::new();
        for (k, v) in [("name", "Bob"), ("model", "gordon"), ("rate", "100")] {
            assert!(info_set_value_for_key(&mut s, k, Some(v), MAX_INFO_STRING));
        }
        assert_eq!(s, r"\name\Bob\model\gordon\rate\100");
        assert_eq!(info_value_for_key(&s, "model"), "gordon");
        assert!(info_validate(&s));

        info_remove_prefixed_keys(&mut s, b'*');
        assert!(info_set_value_for_star_key(&mut s, "*sid", Some("7"), MAX_INFO_STRING));
        assert_eq!(info_value_for_key(&s, "*sid"), "7");
        info_remove_prefixed_keys(&mut s, b'*');
        assert_eq!(info_value_for_key(&s, "*sid"), "");
        assert_eq!(s, r"\name\Bob\model\gordon\rate\100");
    }
}
