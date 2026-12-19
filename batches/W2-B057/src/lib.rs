//! Порт `xash3d/engine/common/Sequence.c` (1781 строка) + `engine/Sequence.h`
//! (205 строк) — парсер скриптовых последовательностей `.seq` (CS:CZDS):
//! entry-блоки `%name { ... }` с командами `#pause/#text/#sound/#gosub/...`
//! и модификаторами `$speaker=...`, глобальные данные `!Sentences { ... }`,
//! sentence-группы, expand gosub, flatten defaults, purge при смене уровня.
//!
//! Адаптации C -> Rust:
//! - Глобалы C (`g_fileScopeDefaults`, `g_blockScopeDefaults`, `g_sequenceList`,
//!   `g_sentenceGroupList`, `g_scan`, `g_lineNum`, ...) свёрнуты в [`SequenceState`]
//!   + [`SequenceScanner`]; свободного глобального состояния нет.
//! - Линк-листы (`nextCommandLine`/`nextEntry`) заменены `Vec`
//!   (`sequenceEntry_s::commands`, `SequenceState::entries`,
//!   `sentenceGroupEntry_s::sentences`). Порядок как в C: записи — prepend
//!   (новые первые), группы/предложения — append в хвост.
//! - `char*` -> `Option<String>` (`None` = C `NULL`; `copystring(NULL)==NULL`).
//! - `MsgDev(D_ERROR, ...)` в парсере -> `Err(String)` с тем же текстом
//!   (C логирует и продолжает/крашится, Rust прерывает парсинг — см. SUMMARY).
//! - Движковые зависимости (`FS_LoadFile`, `Com_RandomLong`, `MsgDev(D_INFO)`)
//!   вынесены в [`SequenceEngineHooks`] с нейтральными дефолтами по умолчанию
//!   (файл не найден / `min` / тихий лог) — без движка парсинг просто ничего
//!   не загружает, а выбор предложения детерминированно берёт первое.
//! - `Z_Malloc/Z_Free/copystring` -> владение Rust (`Drop`); `Sequence_Free*`
//!   оставлены как consuming-`drop` обёртки.
//! - Баги C сохранены и помечены комментариями: всегда-истинное условие
//!   бит-поля в `Sequence_ReadCommandData`, двойной сдвиг сканера в
//!   `Sequence_GetToken` (symbol-ветка), мёртвый цикл в
//!   `Sequence_ExpandAllGosubs` (`isComplete=true` изначально).

#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

// ---- минимальные типы из общих заголовков (integrator: dedup) ----

/// integrator: dedup with types.rs — C: `typedef unsigned char byte;`
pub type byte = u8;
/// integrator: dedup with types.rs — C: `typedef int qboolean;`
pub type qboolean = bool;
/// integrator: dedup with common.h — `#define MAX_STRING 256` (`engine/common/common.h`).
pub const MAX_STRING: usize = 256;

// ---- движковые хуки (integrator: dedup / заменить реализацией движка) ----

/// Движковые хуки, нужные `Sequence.c`. Дефолты нейтральные и безопасные:
/// без FS движка загрузка просто не находит файл (как C при неудачном
/// `FS_LoadFile`), RNG детерминированно возвращает `min` (всегда внутри
/// включительного диапазона при `min <= max`, поэтому `Sequence_PickSentence`
/// с дефолтом берёт первое предложение), лог — тихий no-op. Реальный движок
/// переопределяет методы на своей реализации — сигнатуры при этом не меняются.
pub trait SequenceEngineHooks {
    /// C: `FS_LoadFile(va("sequences/%s.seq", fileName), &bufSize, true)`.
    /// Сюда путь приходит готовым (`sequences/<file>.seq`).
    /// `None` = файл не найден (C тогда молча выходит из `Sequence_ParseFile`).
    fn load_sequence_file(&mut self, _file_name: &str) -> Option<Vec<u8>> {
        None
    }
    /// C: `Com_RandomLong(min, max)` — включительно с обеих сторон.
    /// Нейтральный дефолт: `min` (детерминированно, в пределах диапазона).
    fn random_long(&mut self, min: i32, _max: i32) -> i32 {
        min
    }
    /// C: `MsgDev(D_INFO, ...)` (в `Sequence_ParseFile` — «reading sequence file»).
    /// Нейтральный дефолт: тихий no-op.
    fn log_info(&mut self, _msg: &str) {}
}

// ---- client_textmessage_t (Sequence.h) ----

/// integrator: dedup — `client_textmessage_t` из `Sequence.h`
/// (при `CDLL_INT_H` тип в C берётся из `eiface.h`, тут локальная копия).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct client_textmessage_t {
    pub effect: i32,
    pub r1: byte,
    pub g1: byte,
    pub b1: byte,
    pub a1: byte,
    pub r2: byte,
    pub g2: byte,
    pub b2: byte,
    pub a2: byte,
    pub x: f32,
    pub y: f32,
    pub fadein: f32,
    pub fadeout: f32,
    pub holdtime: f32,
    pub fxtime: f32,
    pub pName: Option<String>,
    pub pMessage: Option<String>,
}

/// C: статическая `defaultClientMessage` из `Sequence_ResetDefaults`
/// (rgba `-1` в `byte` превращается в 255).
fn default_client_message() -> client_textmessage_t {
    client_textmessage_t {
        effect: 0,
        r1: 255,
        g1: 255,
        b1: 255,
        a1: 255,
        r2: 255,
        g2: 255,
        b2: 255,
        a2: 255,
        x: 0.5,
        y: 0.5,
        fadein: 0.2,
        fadeout: 0.2,
        holdtime: 1.6,
        fxtime: 1.0,
        pName: None,
        pMessage: None,
    }
}

// ---- sequenceCommandEnum_e / биты модификаторов / типы команд ----

/// C: `enum sequenceCommandEnum_` (`SEQUENCE_COMMAND_ERROR = -1`).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum sequenceCommandEnum_e {
    SEQUENCE_COMMAND_ERROR = -1,
    SEQUENCE_COMMAND_PAUSE = 0,
    SEQUENCE_COMMAND_FIRETARGETS,
    SEQUENCE_COMMAND_KILLTARGETS,
    SEQUENCE_COMMAND_TEXT,
    SEQUENCE_COMMAND_SOUND,
    SEQUENCE_COMMAND_GOSUB,
    SEQUENCE_COMMAND_SENTENCE,
    SEQUENCE_COMMAND_REPEAT,
    SEQUENCE_COMMAND_SETDEFAULTS,
    SEQUENCE_COMMAND_MODIFIER,
    SEQUENCE_COMMAND_POSTMODIFIER,
    SEQUENCE_COMMAND_NOOP,
    SEQUENCE_MODIFIER_EFFECT,
    SEQUENCE_MODIFIER_POSITION,
    SEQUENCE_MODIFIER_COLOR,
    SEQUENCE_MODIFIER_COLOR2,
    SEQUENCE_MODIFIER_FADEIN,
    SEQUENCE_MODIFIER_FADEOUT,
    SEQUENCE_MODIFIER_HOLDTIME,
    SEQUENCE_MODIFIER_FXTIME,
    SEQUENCE_MODIFIER_SPEAKER,
    SEQUENCE_MODIFIER_LISTENER,
    SEQUENCE_MODIFIER_TEXTCHANNEL,
}

impl sequenceCommandEnum_e {
    pub const fn to_i32(self) -> i32 {
        self as i32
    }
    pub fn from_i32(v: i32) -> Option<Self> {
        use sequenceCommandEnum_e::*;
        Some(match v {
            -1 => SEQUENCE_COMMAND_ERROR,
            0 => SEQUENCE_COMMAND_PAUSE,
            1 => SEQUENCE_COMMAND_FIRETARGETS,
            2 => SEQUENCE_COMMAND_KILLTARGETS,
            3 => SEQUENCE_COMMAND_TEXT,
            4 => SEQUENCE_COMMAND_SOUND,
            5 => SEQUENCE_COMMAND_GOSUB,
            6 => SEQUENCE_COMMAND_SENTENCE,
            7 => SEQUENCE_COMMAND_REPEAT,
            8 => SEQUENCE_COMMAND_SETDEFAULTS,
            9 => SEQUENCE_COMMAND_MODIFIER,
            10 => SEQUENCE_COMMAND_POSTMODIFIER,
            11 => SEQUENCE_COMMAND_NOOP,
            12 => SEQUENCE_MODIFIER_EFFECT,
            13 => SEQUENCE_MODIFIER_POSITION,
            14 => SEQUENCE_MODIFIER_COLOR,
            15 => SEQUENCE_MODIFIER_COLOR2,
            16 => SEQUENCE_MODIFIER_FADEIN,
            17 => SEQUENCE_MODIFIER_FADEOUT,
            18 => SEQUENCE_MODIFIER_HOLDTIME,
            19 => SEQUENCE_MODIFIER_FXTIME,
            20 => SEQUENCE_MODIFIER_SPEAKER,
            21 => SEQUENCE_MODIFIER_LISTENER,
            22 => SEQUENCE_MODIFIER_TEXTCHANNEL,
            _ => return None,
        })
    }
}

/// C: `enum sequenceModifierBits` (бит 0 не используется).
pub const SEQUENCE_MODIFIER_EFFECT_BIT: i32 = 1 << 1;
pub const SEQUENCE_MODIFIER_POSITION_BIT: i32 = 1 << 2;
pub const SEQUENCE_MODIFIER_COLOR_BIT: i32 = 1 << 3;
pub const SEQUENCE_MODIFIER_COLOR2_BIT: i32 = 1 << 4;
pub const SEQUENCE_MODIFIER_FADEIN_BIT: i32 = 1 << 5;
pub const SEQUENCE_MODIFIER_FADEOUT_BIT: i32 = 1 << 6;
pub const SEQUENCE_MODIFIER_HOLDTIME_BIT: i32 = 1 << 7;
pub const SEQUENCE_MODIFIER_FXTIME_BIT: i32 = 1 << 8;
pub const SEQUENCE_MODIFIER_SPEAKER_BIT: i32 = 1 << 9;
pub const SEQUENCE_MODIFIER_LISTENER_BIT: i32 = 1 << 10;
pub const SEQUENCE_MODIFIER_TEXTCHANNEL_BIT: i32 = 1 << 11;

/// C: `enum sequenceCommandType_`.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum sequenceCommandType_e {
    SEQUENCE_TYPE_COMMAND = 0,
    SEQUENCE_TYPE_MODIFIER = 1,
}

/// C: `struct sequenceCommandMapping_`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct sequenceCommandMapping_s {
    pub commandEnum: sequenceCommandEnum_e,
    pub commandName: &'static str,
    pub commandType: sequenceCommandType_e,
}

/// C: `g_sequenceCommandMappingTable[]` (23 записи, порядок дословно).
pub const g_sequenceCommandMappingTable: [sequenceCommandMapping_s; 23] = [
    sequenceCommandMapping_s { commandEnum: sequenceCommandEnum_e::SEQUENCE_COMMAND_PAUSE, commandName: "pause", commandType: sequenceCommandType_e::SEQUENCE_TYPE_COMMAND },
    sequenceCommandMapping_s { commandEnum: sequenceCommandEnum_e::SEQUENCE_COMMAND_TEXT, commandName: "text", commandType: sequenceCommandType_e::SEQUENCE_TYPE_COMMAND },
    sequenceCommandMapping_s { commandEnum: sequenceCommandEnum_e::SEQUENCE_COMMAND_SOUND, commandName: "sound", commandType: sequenceCommandType_e::SEQUENCE_TYPE_COMMAND },
    sequenceCommandMapping_s { commandEnum: sequenceCommandEnum_e::SEQUENCE_COMMAND_FIRETARGETS, commandName: "firetargets", commandType: sequenceCommandType_e::SEQUENCE_TYPE_COMMAND },
    sequenceCommandMapping_s { commandEnum: sequenceCommandEnum_e::SEQUENCE_COMMAND_KILLTARGETS, commandName: "killtargets", commandType: sequenceCommandType_e::SEQUENCE_TYPE_COMMAND },
    sequenceCommandMapping_s { commandEnum: sequenceCommandEnum_e::SEQUENCE_COMMAND_GOSUB, commandName: "gosub", commandType: sequenceCommandType_e::SEQUENCE_TYPE_COMMAND },
    sequenceCommandMapping_s { commandEnum: sequenceCommandEnum_e::SEQUENCE_COMMAND_SENTENCE, commandName: "sentence", commandType: sequenceCommandType_e::SEQUENCE_TYPE_COMMAND },
    sequenceCommandMapping_s { commandEnum: sequenceCommandEnum_e::SEQUENCE_COMMAND_REPEAT, commandName: "repeat", commandType: sequenceCommandType_e::SEQUENCE_TYPE_COMMAND },
    sequenceCommandMapping_s { commandEnum: sequenceCommandEnum_e::SEQUENCE_COMMAND_SETDEFAULTS, commandName: "setdefaults", commandType: sequenceCommandType_e::SEQUENCE_TYPE_COMMAND },
    sequenceCommandMapping_s { commandEnum: sequenceCommandEnum_e::SEQUENCE_COMMAND_MODIFIER, commandName: "modifier", commandType: sequenceCommandType_e::SEQUENCE_TYPE_COMMAND },
    sequenceCommandMapping_s { commandEnum: sequenceCommandEnum_e::SEQUENCE_COMMAND_POSTMODIFIER, commandName: "postmodifier", commandType: sequenceCommandType_e::SEQUENCE_TYPE_COMMAND },
    sequenceCommandMapping_s { commandEnum: sequenceCommandEnum_e::SEQUENCE_COMMAND_NOOP, commandName: "noop", commandType: sequenceCommandType_e::SEQUENCE_TYPE_COMMAND },
    sequenceCommandMapping_s { commandEnum: sequenceCommandEnum_e::SEQUENCE_MODIFIER_EFFECT, commandName: "effect", commandType: sequenceCommandType_e::SEQUENCE_TYPE_MODIFIER },
    sequenceCommandMapping_s { commandEnum: sequenceCommandEnum_e::SEQUENCE_MODIFIER_POSITION, commandName: "position", commandType: sequenceCommandType_e::SEQUENCE_TYPE_MODIFIER },
    sequenceCommandMapping_s { commandEnum: sequenceCommandEnum_e::SEQUENCE_MODIFIER_COLOR, commandName: "color", commandType: sequenceCommandType_e::SEQUENCE_TYPE_MODIFIER },
    sequenceCommandMapping_s { commandEnum: sequenceCommandEnum_e::SEQUENCE_MODIFIER_COLOR2, commandName: "color2", commandType: sequenceCommandType_e::SEQUENCE_TYPE_MODIFIER },
    sequenceCommandMapping_s { commandEnum: sequenceCommandEnum_e::SEQUENCE_MODIFIER_FADEIN, commandName: "fadein", commandType: sequenceCommandType_e::SEQUENCE_TYPE_MODIFIER },
    sequenceCommandMapping_s { commandEnum: sequenceCommandEnum_e::SEQUENCE_MODIFIER_FADEOUT, commandName: "fadeout", commandType: sequenceCommandType_e::SEQUENCE_TYPE_MODIFIER },
    sequenceCommandMapping_s { commandEnum: sequenceCommandEnum_e::SEQUENCE_MODIFIER_HOLDTIME, commandName: "holdtime", commandType: sequenceCommandType_e::SEQUENCE_TYPE_MODIFIER },
    sequenceCommandMapping_s { commandEnum: sequenceCommandEnum_e::SEQUENCE_MODIFIER_FXTIME, commandName: "fxtime", commandType: sequenceCommandType_e::SEQUENCE_TYPE_MODIFIER },
    sequenceCommandMapping_s { commandEnum: sequenceCommandEnum_e::SEQUENCE_MODIFIER_SPEAKER, commandName: "speaker", commandType: sequenceCommandType_e::SEQUENCE_TYPE_MODIFIER },
    sequenceCommandMapping_s { commandEnum: sequenceCommandEnum_e::SEQUENCE_MODIFIER_LISTENER, commandName: "listener", commandType: sequenceCommandType_e::SEQUENCE_TYPE_MODIFIER },
    sequenceCommandMapping_s { commandEnum: sequenceCommandEnum_e::SEQUENCE_MODIFIER_TEXTCHANNEL, commandName: "channel", commandType: sequenceCommandType_e::SEQUENCE_TYPE_MODIFIER },
];

/// C: `Q_stricmp` — ASCII case-insensitive equality (integrator: dedup).
fn q_stricmp(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

// ---- sequenceCommandLine_s / sequenceEntry_s / sentence* ----

/// C: `struct sequenceCommandLine_`. Поле `nextCommandLine` заменено
/// позицией в `sequenceEntry_s::commands`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct sequenceCommandLine_s {
    /// C: `int commandType` (значение `sequenceCommandEnum_e`, не enum-тип).
    pub commandType: i32,
    pub clientMessage: client_textmessage_t,
    pub speakerName: Option<String>,
    pub listenerName: Option<String>,
    pub soundFileName: Option<String>,
    pub sentenceName: Option<String>,
    pub fireTargetNames: Option<String>,
    pub killTargetNames: Option<String>,
    pub delay: f32,
    pub repeatCount: i32,
    pub textChannel: i32,
    pub modifierBitField: i32,
}

/// C: `struct sequenceEntry_`. `firstCommand` (линк-лист) -> `commands: Vec`,
/// `nextEntry` -> позиция в `SequenceState::entries`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct sequenceEntry_s {
    pub fileName: String,
    pub entryName: String,
    pub commands: Vec<sequenceCommandLine_s>,
    pub isGlobal: bool,
}

impl sequenceEntry_s {
    pub fn first_command(&self) -> Option<&sequenceCommandLine_s> {
        self.commands.first()
    }
    pub fn first_command_mut(&mut self) -> Option<&mut sequenceCommandLine_s> {
        self.commands.first_mut()
    }
}

/// C: `struct sentenceEntry_s`.
#[derive(Debug, Clone, PartialEq)]
pub struct sentenceEntry_s {
    pub data: String,
    pub isGlobal: bool,
    pub index: u32,
}

/// C: `struct sentenceGroupEntry_s`. `numSentences` поддерживается равным
/// `sentences.len()` всеми нашими мутациями (C ведёт счётчик вручную).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct sentenceGroupEntry_s {
    pub groupName: String,
    pub numSentences: u32,
    pub sentences: Vec<sentenceEntry_s>,
}

// ---- свободные (вне глобалов) функции C ----

/// C: `Sequence_GetCommandEnumForName(commandName, type)`.
pub fn Sequence_GetCommandEnumForName(
    commandName: &str,
    ty: sequenceCommandType_e,
) -> sequenceCommandEnum_e {
    for mapping in g_sequenceCommandMappingTable.iter() {
        if mapping.commandType == ty && q_stricmp(mapping.commandName, commandName) {
            return mapping.commandEnum;
        }
    }
    sequenceCommandEnum_e::SEQUENCE_COMMAND_ERROR
}

/// C: `Sequence_IsCommandAModifier(commandEnum)` — `false` для команд,
/// неизвестный enum тоже `false` (C при этом логирует Internal error;
/// текст ошибки здесь теряется, см. `SequenceScanner::is_command_a_modifier`).
pub fn Sequence_IsCommandAModifier(commandEnum: sequenceCommandEnum_e) -> bool {
    for mapping in g_sequenceCommandMappingTable.iter() {
        if mapping.commandEnum == commandEnum {
            return mapping.commandType == sequenceCommandType_e::SEQUENCE_TYPE_MODIFIER;
        }
    }
    false
}

/// C: `Sequence_ResetDefaults(destination, source)`; `source=None` = C `NULL`.
/// Тонкости C сохранены: поля, не перечисленные ниже (sentenceName,
/// fire/killTargetNames, modifierBitField, commandType), не трогаются.
pub fn Sequence_ResetDefaults(
    destination: &mut sequenceCommandLine_s,
    source: Option<&sequenceCommandLine_s>,
) {
    match source {
        None => {
            destination.clientMessage = default_client_message();
            destination.textChannel = 0;
            destination.delay = 0.0;
            destination.repeatCount = 0;
            destination.speakerName = None;
            destination.listenerName = None;
            destination.soundFileName = None;
        }
        Some(src) => {
            destination.clientMessage = src.clientMessage.clone();
            destination.clientMessage.pName = None;
            destination.clientMessage.pMessage = None;
            destination.textChannel = src.textChannel;
            destination.delay = src.delay;
            destination.repeatCount = src.repeatCount;
            destination.soundFileName = None;
            destination.speakerName = src.speakerName.clone();
            destination.listenerName = src.listenerName.clone();
        }
    }
}

/// C: `Sequence_WriteDefaults(source, destination)` — запечь только поля,
/// отмеченные битами `source.modifierBitField`. (C при NULL-источнике/
/// приёмнике логирует ошибку и продолжает разыменование; в Rust `&`-ссылки
/// NULL исключают.)
pub fn Sequence_WriteDefaults(
    source: &sequenceCommandLine_s,
    destination: &mut sequenceCommandLine_s,
) {
    let bits = source.modifierBitField;
    if bits & SEQUENCE_MODIFIER_EFFECT_BIT != 0 {
        destination.clientMessage.effect = source.clientMessage.effect;
    }
    if bits & SEQUENCE_MODIFIER_POSITION_BIT != 0 {
        destination.clientMessage.x = source.clientMessage.x;
        destination.clientMessage.y = source.clientMessage.y;
    }
    if bits & SEQUENCE_MODIFIER_COLOR_BIT != 0 {
        destination.clientMessage.r1 = source.clientMessage.r1;
        destination.clientMessage.g1 = source.clientMessage.g1;
        destination.clientMessage.b1 = source.clientMessage.b1;
        destination.clientMessage.a1 = source.clientMessage.a1;
    }
    if bits & SEQUENCE_MODIFIER_COLOR2_BIT != 0 {
        destination.clientMessage.r2 = source.clientMessage.r2;
        destination.clientMessage.g2 = source.clientMessage.g2;
        destination.clientMessage.b2 = source.clientMessage.b2;
        destination.clientMessage.a2 = source.clientMessage.a2;
    }
    if bits & SEQUENCE_MODIFIER_FADEIN_BIT != 0 {
        destination.clientMessage.fadein = source.clientMessage.fadein;
    }
    if bits & SEQUENCE_MODIFIER_FADEOUT_BIT != 0 {
        destination.clientMessage.fadeout = source.clientMessage.fadeout;
    }
    if bits & SEQUENCE_MODIFIER_HOLDTIME_BIT != 0 {
        destination.clientMessage.holdtime = source.clientMessage.holdtime;
    }
    if bits & SEQUENCE_MODIFIER_FXTIME_BIT != 0 {
        destination.clientMessage.fxtime = source.clientMessage.fxtime;
    }
    if bits & SEQUENCE_MODIFIER_SPEAKER_BIT != 0 {
        destination.speakerName = source.speakerName.clone();
    }
    if bits & SEQUENCE_MODIFIER_LISTENER_BIT != 0 {
        destination.listenerName = source.listenerName.clone();
    }
    if bits & SEQUENCE_MODIFIER_TEXTCHANNEL_BIT != 0 {
        destination.textChannel = source.textChannel;
    }
}

/// C: `Sequence_BakeDefaults(destination, source)` — полная копия
/// clientMessage (кроме сохранённых pName/pMessage) + textChannel/speaker/listener.
pub fn Sequence_BakeDefaults(
    destination: &mut sequenceCommandLine_s,
    source: &sequenceCommandLine_s,
) {
    let save_name = destination.clientMessage.pName.clone();
    let save_message = destination.clientMessage.pMessage.clone();
    destination.clientMessage = source.clientMessage.clone();
    destination.clientMessage.pName = save_name;
    destination.clientMessage.pMessage = save_message;
    destination.textChannel = source.textChannel;
    destination.speakerName = source.speakerName.clone();
    destination.listenerName = source.listenerName.clone();
}

/// C: `Sequence_IsNameValueChar(ch)`.
pub fn Sequence_IsNameValueChar(ch: u8) -> bool {
    if ch.is_ascii_alphanumeric() {
        return true;
    }
    matches!(ch, b'.' | b'-' | b'_' | b'/' | b'\\')
}

/// C: `Sequence_IsSymbol(ch)`.
pub fn Sequence_IsSymbol(ch: u8) -> bool {
    matches!(ch, b'"' | b'#' | b'$' | b'%' | b',' | b'=' | b'@' | b'{' | b'}')
}

/// C: `Sequence_StripComments(buffer, &pBufSize)` — вырезает `//...` до конца
/// строки и `/* ... */`, при этом переводы строк внутри блочных комментариев
/// копируются в выход (чтобы не сбивались номера строк). Возвращает новую
/// длину; байт по новому концу зануляется, как `*write = 0` в C
/// (`*pBufSize` в C не обновляется — размер нужен только для `eof`).
pub fn Sequence_StripComments(buffer: &mut [u8]) -> usize {
    let eof = buffer.len();
    let mut read = 0usize;
    let mut write = 0usize;
    while read < eof {
        let ch = buffer[read];
        if ch == 0 {
            break;
        }
        if ch == b'/' && read + 1 < eof {
            if buffer[read + 1] == b'/' {
                read += 2;
                while read < eof {
                    let c = buffer[read];
                    if c == 0 || c == b'\n' || c == b'\r' {
                        break;
                    }
                    read += 1;
                }
                continue;
            }
            if buffer[read + 1] == b'*' {
                read += 2;
                while read < eof && buffer[read] != 0 && read + 1 < eof && buffer[read + 1] != 0 {
                    if buffer[read] == b'*' && buffer[read + 1] == b'/' {
                        read += 2;
                        break;
                    }
                    if buffer[read] == b'\n' || buffer[read] == b'\r' {
                        let c = buffer[read];
                        buffer[write] = c;
                        write += 1;
                    }
                    read += 1;
                }
                continue;
            }
        }
        buffer[write] = ch;
        write += 1;
        read += 1;
    }
    if write < buffer.len() {
        buffer[write] = 0;
    }
    write
}

/// integrator: dedup — C `Q_atoi` (префиксный разбор как у `atoi`, 0 если цифр нет).
pub fn Q_atoi(s: &str) -> i32 {
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() && (b[i] as char).is_whitespace() {
        i += 1;
    }
    let mut neg = false;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
        neg = b[i] == b'-';
        i += 1;
    }
    let mut val: i64 = 0;
    let mut any = false;
    while i < b.len() && b[i].is_ascii_digit() {
        any = true;
        val = val.saturating_mul(10).saturating_add((b[i] - b'0') as i64);
        i += 1;
    }
    if !any {
        return 0;
    }
    if neg {
        val = -val;
    }
    val.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// integrator: dedup — C `Q_atof` (префиксный разбор как у `atof`).
pub fn Q_atof(s: &str) -> f32 {
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() && (b[i] as char).is_whitespace() {
        i += 1;
    }
    let start = i;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
        i += 1;
    }
    let mut digits = 0usize;
    while i < b.len() && b[i].is_ascii_digit() {
        digits += 1;
        i += 1;
    }
    if i < b.len() && b[i] == b'.' {
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            digits += 1;
            i += 1;
        }
    }
    if digits == 0 {
        return 0.0;
    }
    let mut end = i;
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
            end = j;
        }
    }
    s[start..end].parse::<f32>().unwrap_or(0.0)
}

/// C: `Sequence_CalcEntryDuration(entry)` — сумма задержек всех команд.
pub fn Sequence_CalcEntryDuration(entry: &sequenceEntry_s) -> f32 {
    let mut duration = 0.0f32;
    for cmd in &entry.commands {
        duration += cmd.delay;
    }
    duration
}

/// C: `Sequence_DoesEntryContainInfiniteLoop(entry)` — есть `repeatCount < 0`.
pub fn Sequence_DoesEntryContainInfiniteLoop(entry: &sequenceEntry_s) -> bool {
    entry.commands.iter().any(|c| c.repeatCount < 0)
}

/// C: `Sequence_IsEntrySafe(entry)` — бесконечный repeat допустим только
/// если к этому месту суммарная задержка уже > 0.
pub fn Sequence_IsEntrySafe(entry: &sequenceEntry_s) -> bool {
    let mut duration = 0.0f32;
    for cmd in &entry.commands {
        duration += cmd.delay;
        if cmd.repeatCount < 0 && duration <= 0.0 {
            return false;
        }
    }
    true
}

/// C: `Sequence_CopyCommand(commandOrig)` — глубокая копия (`next` обнуляется,
/// в Vec-представлении поля next нет).
pub fn Sequence_CopyCommand(commandOrig: &sequenceCommandLine_s) -> sequenceCommandLine_s {
    commandOrig.clone()
}

/// C: `Sequence_CopyCommandList(list)` — копии всех, кроме `SETDEFAULTS`.
/// Пустой `Vec` соответствует C `NULL`.
pub fn Sequence_CopyCommandList(
    list: &[sequenceCommandLine_s],
) -> Vec<sequenceCommandLine_s> {
    list.iter()
        .filter(|c| c.commandType != sequenceCommandEnum_e::SEQUENCE_COMMAND_SETDEFAULTS.to_i32())
        .map(Sequence_CopyCommand)
        .collect()
}

/// C: `Sequence_AddCommandLineToEntry(commandLine, entry)` — append в конец
/// (`commandLine->nextCommandLine = NULL` не нужен в Vec-модели).
pub fn Sequence_AddCommandLineToEntry(
    commandLine: sequenceCommandLine_s,
    entry: &mut sequenceEntry_s,
) {
    entry.commands.push(commandLine);
}

/// C: `Sequence_CreateDefaultsCommand(entry)` — узел `SETDEFAULTS` из
/// file-scope defaults с битами всех clientMessage-полей (без speaker/
/// listener/textChannel). В Rust file-scope defaults передаётся параметром,
/// т.к. в C это глобал `g_fileScopeDefaults`.
pub fn Sequence_CreateDefaultsCommand(
    entry: &mut sequenceEntry_s,
    file_scope_defaults: &sequenceCommandLine_s,
) {
    let mut cmd = sequenceCommandLine_s::default();
    Sequence_ResetDefaults(&mut cmd, Some(file_scope_defaults));
    cmd.commandType = sequenceCommandEnum_e::SEQUENCE_COMMAND_SETDEFAULTS.to_i32();
    cmd.modifierBitField = SEQUENCE_MODIFIER_EFFECT_BIT
        | SEQUENCE_MODIFIER_POSITION_BIT
        | SEQUENCE_MODIFIER_COLOR_BIT
        | SEQUENCE_MODIFIER_COLOR2_BIT
        | SEQUENCE_MODIFIER_FADEIN_BIT
        | SEQUENCE_MODIFIER_FADEOUT_BIT
        | SEQUENCE_MODIFIER_HOLDTIME_BIT
        | SEQUENCE_MODIFIER_FXTIME_BIT;
    Sequence_AddCommandLineToEntry(cmd, entry);
}

/// C: `Sequence_FreeCommand(kill)` — освобождает строки. В Rust строки
/// `killTargetNames` в C не освобождаются (утечка в оригинале) — здесь
/// список полей дословно как в C, остальное уберёт `Drop`.
pub fn Sequence_FreeCommand(kill: &mut sequenceCommandLine_s) {
    kill.fireTargetNames = None;
    kill.speakerName = None;
    kill.listenerName = None;
    kill.soundFileName = None;
    kill.sentenceName = None;
    kill.clientMessage.pName = None;
    kill.clientMessage.pMessage = None;
}

/// C: `Sequence_FreeEntry(kill)` — в Rust полная замена: `drop(entry)`.
pub fn Sequence_FreeEntry(kill: sequenceEntry_s) {
    drop(kill);
}

/// C: `Sequence_FreeSentence(sentenceEntry)` — в Rust: `drop`.
pub fn Sequence_FreeSentence(kill: sentenceEntry_s) {
    drop(kill);
}

/// C: `Sequence_FreeSentenceGroup(groupEntry)` — в Rust: `drop`
/// (внимание: C вариант не освобождает сами предложения группы — утечка).
pub fn Sequence_FreeSentenceGroup(kill: sentenceGroupEntry_s) {
    drop(kill);
}

/// C: `Sequence_FreeSentenceGroupEntries(groupEntry, purgeGlobals)`
/// (глобал `g_nonGlobalSentences` в Rust — параметр-счётчик). Вычитается
/// число удалённых предложений, включая глобальные при `purgeGlobals=true`
/// (как в C, несмотря на имя счётчика).
pub fn Sequence_FreeSentenceGroupEntries(
    groupEntry: &mut sentenceGroupEntry_s,
    purgeGlobals: bool,
    non_global_sentences: &mut u32,
) {
    let before = groupEntry.sentences.len();
    groupEntry
        .sentences
        .retain(|s| s.isGlobal && !purgeGlobals);
    let removed = (before - groupEntry.sentences.len()) as u32;
    groupEntry.numSentences = groupEntry.sentences.len() as u32;
    *non_global_sentences = non_global_sentences.saturating_sub(removed);
}

/// C: `Sequence_FlattenEntry(entry)` — использует `g_blockScopeDefaults`;
/// тут он параметром (C-вариант на глобале — [`SequenceState::Sequence_FlattenAllEntries`]).
pub fn Sequence_FlattenEntry(
    entry: &mut sequenceEntry_s,
    block_scope_defaults: &mut sequenceCommandLine_s,
) {
    const SETDEFAULTS: i32 = sequenceCommandEnum_e::SEQUENCE_COMMAND_SETDEFAULTS.to_i32();
    const MODIFIER: i32 = sequenceCommandEnum_e::SEQUENCE_COMMAND_MODIFIER.to_i32();
    const POSTMODIFIER: i32 = sequenceCommandEnum_e::SEQUENCE_COMMAND_POSTMODIFIER.to_i32();
    const NOOP: i32 = sequenceCommandEnum_e::SEQUENCE_COMMAND_NOOP.to_i32();
    let mut last: Option<usize> = None;
    for i in 0..entry.commands.len() {
        let ty = entry.commands[i].commandType;
        if ty == SETDEFAULTS {
            let src = entry.commands[i].clone();
            Sequence_WriteDefaults(&src, block_scope_defaults);
            entry.commands[i].commandType = NOOP;
        } else if ty == MODIFIER {
            let src = entry.commands[i].clone();
            Sequence_WriteDefaults(&src, block_scope_defaults);
        } else if ty == POSTMODIFIER {
            // C: Sequence_WriteDefaults(cmd, last); при last==NULL — NULL-deref,
            // если хоть один бит выставлен. В Rust пропускаем.
            if let Some(j) = last {
                let src = entry.commands[i].clone();
                Sequence_WriteDefaults(&src, &mut entry.commands[j]);
            }
        } else {
            let block = block_scope_defaults.clone();
            Sequence_BakeDefaults(&mut entry.commands[i], &block);
            last = Some(i);
        }
    }
}

/// C: `Sequence_FindSentenceGroup(groupName)` по списку групп (регистронезависимо).
pub fn Sequence_FindSentenceGroup<'a>(
    groups: &'a [sentenceGroupEntry_s],
    groupName: &str,
) -> Option<&'a sentenceGroupEntry_s> {
    groups.iter().find(|g| q_stricmp(&g.groupName, groupName))
}

/// C: `Sequence_GetSentenceByIndex(index)` — кумулятивный проход по группам
/// через `numSentences`, затем поиск `sentence.index == index` внутри группы.
pub fn Sequence_GetSentenceByIndex(
    groups: &[sentenceGroupEntry_s],
    index: u32,
) -> Option<&sentenceEntry_s> {
    let mut sentence_count: u32 = 0;
    for group in groups {
        sentence_count += group.numSentences;
        if index < sentence_count {
            for s in &group.sentences {
                if s.index == index {
                    return Some(s);
                }
            }
        }
    }
    None
}

/// C: `Sequence_GetEntryForName(entryName)` по списку записей.
pub fn Sequence_GetEntryForName<'a>(
    entries: &'a [sequenceEntry_s],
    entryName: &str,
) -> Option<&'a sequenceEntry_s> {
    entries.iter().find(|e| q_stricmp(entryName, &e.entryName))
}

/// C: `Sequence_Get(fileName, entryName)` (`fileName==NULL` — любая запись).
pub fn Sequence_Get<'a>(
    entries: &'a [sequenceEntry_s],
    fileName: Option<&str>,
    entryName: &str,
) -> Option<&'a sequenceEntry_s> {
    entries.iter().find(|e| {
        (fileName.is_none() || q_stricmp(fileName.unwrap(), &e.fileName))
            && q_stricmp(entryName, &e.entryName)
    })
}

/// C: `Sequence_AddSentenceGroup(groupName)` — всегда создаёт новую группу
/// в конце списка (даже дубликат). Возвращает индекс в `groups`.
pub fn Sequence_AddSentenceGroup(
    groups: &mut Vec<sentenceGroupEntry_s>,
    groupName: &str,
) -> usize {
    groups.push(sentenceGroupEntry_s {
        groupName: groupName.to_string(),
        numSentences: 0,
        sentences: Vec::new(),
    });
    groups.len() - 1
}

/// C: `Sequence_AddSentenceToGroup(groupName, data)` — группу находит или
/// создаёт; `index` предложения = текущий `g_nonGlobalSentences` (растёт
/// для каждого предложения, глобального или нет).
pub fn Sequence_AddSentenceToGroup(
    groups: &mut Vec<sentenceGroupEntry_s>,
    groupName: &str,
    data: &str,
    non_global_sentences: &mut u32,
    is_global: bool,
) {
    let idx = match groups.iter().position(|g| q_stricmp(&g.groupName, groupName)) {
        Some(i) => i,
        None => Sequence_AddSentenceGroup(groups, groupName),
    };
    let group = &mut groups[idx];
    group.sentences.push(sentenceEntry_s {
        data: data.to_string(),
        isGlobal: is_global,
        index: *non_global_sentences,
    });
    group.numSentences = group.sentences.len() as u32;
    *non_global_sentences = non_global_sentences.wrapping_add(1);
}

fn char_str(b: u8) -> String {
    if b == 0 {
        "\\0".to_string()
    } else {
        (b as char).to_string()
    }
}

fn first_illegal_name_byte(token: &str) -> Option<u8> {
    token.bytes().find(|&b| !Sequence_IsNameValueChar(b))
}

/// C: `Sequence_ValidateNameValueString(token)` без контекста файла/строки
/// (контекстная версия — метод сканера [`SequenceScanner::Sequence_ValidateNameValueString`]).
pub fn Sequence_ValidateNameValueString(token: &str) -> Result<(), String> {
    match first_illegal_name_byte(token) {
        Some(b) => Err(format!(
            "Parsing error: name/value string \"{}\" had illegal character '{}'\n",
            token,
            char_str(b)
        )),
        None => Ok(()),
    }
}

// ---- сканер (C-глобалы g_scan/g_lineScan/g_lineNum/g_sequenceParseFileName) ----

/// Состояние сканера seq-буфера. Буфер всегда завершён `0`-сентинелом
/// (C работает по нультерминированной строке).
#[derive(Debug, Clone)]
pub struct SequenceScanner {
    buffer: Vec<u8>,
    pos: usize,
    /// C: `g_lineNum` (стартует с 1).
    pub line_num: i32,
    /// C: `g_lineScan` (позиция начала текущей строки).
    pub line_scan: usize,
    /// C: `g_sequenceParseFileName[MAX_STRING]` (имя без `.seq`).
    pub file_name: String,
}

impl Default for SequenceScanner {
    fn default() -> Self {
        Self::new(Vec::new(), String::new())
    }
}

impl SequenceScanner {
    pub fn new(mut buffer: Vec<u8>, file_name: String) -> Self {
        if buffer.last() != Some(&0) {
            buffer.push(0);
        }
        SequenceScanner {
            buffer,
            pos: 0,
            line_num: 1,
            line_scan: 0,
            file_name,
        }
    }

    pub fn pos(&self) -> usize {
        self.pos
    }

    /// Текущий байт сканера (`*g_scan`), 0 на EOF.
    pub fn peek_byte(&self) -> u8 {
        self.buffer.get(self.pos).copied().unwrap_or(0)
    }

    /// C: `Sequence_SkipWhitespace()` — `true`, если встретился `\n`.
    pub fn Sequence_SkipWhitespace(&mut self) -> bool {
        let mut new_line = false;
        while self.pos < self.buffer.len() {
            let c = self.buffer[self.pos];
            // C isspace(): ' ' \t \n \v \f \r
            if !matches!(c, b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r') {
                break;
            }
            if c == b'\n' {
                self.line_scan = self.pos + 1;
                self.line_num += 1;
                new_line = true;
            }
            self.pos += 1;
        }
        new_line
    }

    /// C: `Sequence_GetNameValueString(token, len)`; `len` — макс. длина
    /// токена (C на границе может писать `token[len]=0` за пределы — не повторяем,
    /// обрезаем до `len`).
    pub fn Sequence_GetNameValueString(&mut self, len: usize) -> Result<String, String> {
        self.Sequence_SkipWhitespace();
        let c = self.peek_byte();
        if !Sequence_IsNameValueChar(c) {
            if c == b'#' || c == b'$' {
                return Err(format!(
                    "Parsing error on line {} of {}.seq: cannot have more than one '{}' per line; '{}' must be at the beginning of the line ONLY\n",
                    self.line_num,
                    self.file_name,
                    char_str(c),
                    char_str(c)
                ));
            }
            return Err(format!(
                "Parsing error on line {} of {}.seq: expected name/value, found illegal character '{}'\n",
                self.line_num,
                self.file_name,
                char_str(c)
            ));
        }
        let mut out: Vec<u8> = Vec::new();
        let mut remaining = len;
        while remaining > 0 && Sequence_IsNameValueChar(self.peek_byte()) {
            out.push(self.peek_byte());
            self.pos += 1;
            remaining -= 1;
        }
        Ok(String::from_utf8_lossy(&out).into_owned())
    }

    /// C: `Sequence_GetSymbol()` — один символ после пропуска пробелов, 0 на EOF.
    pub fn Sequence_GetSymbol(&mut self) -> u8 {
        self.Sequence_SkipWhitespace();
        let ch = self.peek_byte();
        if ch != 0 {
            self.pos += 1;
        }
        ch
    }

    /// C: `Sequence_ValidateNameValueString(token)` с контекстом строки/файла.
    pub fn Sequence_ValidateNameValueString(&self, token: &str) -> Result<(), String> {
        match first_illegal_name_byte(token) {
            Some(b) => Err(format!(
                "Parsing error on line {} of {}.seq: name/value string \"{}\" had illegal character '{}'\n",
                self.line_num,
                self.file_name,
                token,
                char_str(b)
            )),
            None => Ok(()),
        }
    }

    /// C: `Sequence_GetToken(token, size)`.
    /// Баг C в symbol-ветке сохранён: `token[0]=*g_scan++; ... g_scan++;`
    /// — символ после токена тоже съедается.
    pub fn Sequence_GetToken(&mut self, size: usize) -> Result<String, String> {
        self.Sequence_SkipWhitespace();
        if Sequence_IsNameValueChar(self.peek_byte()) {
            return self.Sequence_GetNameValueString(size);
        }
        let c = self.peek_byte();
        if !Sequence_IsSymbol(c) {
            return Err(format!(
                "Parsing error on line {} of {}.seq: expected token, found '{}' instead\n",
                self.line_num,
                self.file_name,
                char_str(c)
            ));
        }
        self.pos += 1; // token[0] = *g_scan++
        self.pos = (self.pos + 1).min(self.buffer.len()); // g_scan++ (C bug)
        Ok((c as char).to_string())
    }

    /// C: `Sequence_GetLine(line, lineMaxLen)` — остаток строки до `\n`
    /// (сам `\n` не потребляется; `lineLen >= lineMaxLen` — ошибка).
    pub fn Sequence_GetLine(&mut self, lineMaxLen: usize) -> Result<String, String> {
        self.Sequence_SkipWhitespace();
        // strchr(g_scan, '\n') останавливается на нуль-терминаторе.
        let start = self.pos;
        let mut found: Option<usize> = None;
        let mut i = start;
        while i < self.buffer.len() {
            let b = self.buffer[i];
            if b == 0 {
                break;
            }
            if b == b'\n' {
                found = Some(i);
                break;
            }
            i += 1;
        }
        let read = match found {
            Some(p) => p,
            None => {
                return Err(format!(
                    "Syntax Error on line {} of {}.seq: expected sentence definition or '}}', found End-Of-File!\n",
                    self.line_num, self.file_name
                ))
            }
        };
        let line_len = read - start;
        if line_len >= lineMaxLen {
            return Err(format!(
                "Syntax Error on line {} of {}.seq: line was too long (was {} chars; max is {} chars)\n",
                self.line_num,
                self.file_name,
                line_len,
                lineMaxLen.saturating_sub(1)
            ));
        }
        let line = String::from_utf8_lossy(&self.buffer[start..start + line_len]).into_owned();
        self.pos = read;
        Ok(line)
    }

    /// C: `Sequence_ReadInt()` (`Q_atoi`).
    pub fn Sequence_ReadInt(&mut self) -> Result<i32, String> {
        self.Sequence_SkipWhitespace();
        let s = self.Sequence_GetNameValueString(MAX_STRING)?;
        Ok(Q_atoi(&s))
    }

    /// C: `Sequence_ReadFloat()` (`Q_atof`).
    pub fn Sequence_ReadFloat(&mut self) -> Result<f32, String> {
        self.Sequence_SkipWhitespace();
        let s = self.Sequence_GetNameValueString(MAX_STRING)?;
        Ok(Q_atof(&s))
    }

    /// C: `Sequence_ReadString(&dest, string, len)` — в Rust возвращает
    /// строку; вызывающий кладёт её в нужное поле (`dest` в C — `copystring`).
    pub fn Sequence_ReadString(&mut self, len: usize) -> Result<String, String> {
        self.Sequence_SkipWhitespace();
        self.Sequence_GetNameValueString(len)
    }

    /// C: `Sequence_ReadQuotedString(&dest, str, len)`.
    pub fn Sequence_ReadQuotedString(&mut self, len: usize) -> Result<String, String> {
        self.Sequence_SkipWhitespace();
        let ch = self.Sequence_GetSymbol();
        if ch != b'"' {
            return Err(format!(
                "Parsing error on or before line {} of {}.seq: expected quote (\"), found '{}' instead\n",
                self.line_num,
                self.file_name,
                char_str(ch)
            ));
        }
        let mut out: Vec<u8> = Vec::new();
        let mut remaining = len;
        loop {
            let c = self.peek_byte();
            if c == 0 || remaining == 0 {
                break;
            }
            if c == b'"' {
                break;
            }
            if c == b'\n' {
                self.line_num += 1;
            }
            out.push(c);
            self.pos += 1;
            remaining -= 1;
        }
        // C: *write = 0; g_scan++; (безусловно, даже на EOF/лимите)
        self.pos = (self.pos + 1).min(self.buffer.len());
        Ok(String::from_utf8_lossy(&out).into_owned())
    }

    /// C: `Sequence_ConfirmCarriageReturnOrSymbol(symbol)`.
    pub fn Sequence_ConfirmCarriageReturnOrSymbol(&mut self, symbol: u8) -> bool {
        if self.Sequence_SkipWhitespace() {
            return true;
        }
        self.peek_byte() == symbol
    }

    /// Внутренняя версия `Sequence_IsCommandAModifier` с C-текстом ошибки.
    fn is_command_a_modifier(&self, commandEnum: sequenceCommandEnum_e) -> Result<bool, String> {
        for m in g_sequenceCommandMappingTable.iter() {
            if m.commandEnum == commandEnum {
                return Ok(m.commandType == sequenceCommandType_e::SEQUENCE_TYPE_MODIFIER);
            }
        }
        Err(format!(
            "Internal error caused by line {} of {}.seq: unknown command enum = {}\n",
            self.line_num,
            self.file_name,
            commandEnum.to_i32()
        ))
    }
}

// ---- разбор команд/модификаторов (C-функции с глобалами -> параметры) ----

/// C: `Sequence_ReadCommandData(commandEnum, defaults)`.
/// Размер буферов `temp[1024]` в C -> `len=1024` здесь.
pub fn Sequence_ReadCommandData(
    scanner: &mut SequenceScanner,
    commandEnum: sequenceCommandEnum_e,
    defaults: &mut sequenceCommandLine_s,
) -> Result<(), String> {
    // C-баг сохранён дословно: условие `>= EFFECT || <= TEXTCHANNEL`
    // всегда истинно, поэтому EFFECT-бит выставляется для любой команды.
    if commandEnum.to_i32() >= sequenceCommandEnum_e::SEQUENCE_MODIFIER_EFFECT.to_i32()
        || commandEnum.to_i32() <= sequenceCommandEnum_e::SEQUENCE_MODIFIER_TEXTCHANNEL.to_i32()
    {
        defaults.modifierBitField |=
            1i32 << (sequenceCommandEnum_e::SEQUENCE_MODIFIER_EFFECT.to_i32()
                - sequenceCommandEnum_e::SEQUENCE_COMMAND_NOOP.to_i32());
    }
    match commandEnum {
        sequenceCommandEnum_e::SEQUENCE_COMMAND_PAUSE => {
            defaults.delay = scanner.Sequence_ReadFloat()?;
        }
        sequenceCommandEnum_e::SEQUENCE_COMMAND_FIRETARGETS => {
            defaults.fireTargetNames = Some(scanner.Sequence_ReadQuotedString(1024)?);
        }
        sequenceCommandEnum_e::SEQUENCE_COMMAND_KILLTARGETS => {
            defaults.killTargetNames = Some(scanner.Sequence_ReadQuotedString(1024)?);
        }
        sequenceCommandEnum_e::SEQUENCE_COMMAND_TEXT => {
            defaults.clientMessage.pMessage =
                Some(scanner.Sequence_ReadQuotedString(1024)?);
        }
        sequenceCommandEnum_e::SEQUENCE_COMMAND_SOUND => {
            defaults.soundFileName = Some(scanner.Sequence_ReadString(1024)?);
        }
        sequenceCommandEnum_e::SEQUENCE_COMMAND_GOSUB => {
            defaults.clientMessage.pName = Some(scanner.Sequence_ReadString(1024)?);
        }
        sequenceCommandEnum_e::SEQUENCE_COMMAND_SENTENCE => {
            defaults.sentenceName = Some(scanner.Sequence_ReadString(1024)?);
        }
        sequenceCommandEnum_e::SEQUENCE_COMMAND_REPEAT => {
            defaults.repeatCount = scanner.Sequence_ReadInt()?;
        }
        sequenceCommandEnum_e::SEQUENCE_MODIFIER_EFFECT => {
            defaults.clientMessage.effect = scanner.Sequence_ReadInt()?;
        }
        sequenceCommandEnum_e::SEQUENCE_MODIFIER_POSITION => {
            defaults.clientMessage.x = scanner.Sequence_ReadFloat()?;
            defaults.clientMessage.y = scanner.Sequence_ReadFloat()?;
        }
        sequenceCommandEnum_e::SEQUENCE_MODIFIER_COLOR => {
            defaults.clientMessage.r1 = scanner.Sequence_ReadInt()? as u8;
            defaults.clientMessage.g1 = scanner.Sequence_ReadInt()? as u8;
            defaults.clientMessage.b1 = scanner.Sequence_ReadInt()? as u8;
            defaults.clientMessage.a1 = 255;
        }
        sequenceCommandEnum_e::SEQUENCE_MODIFIER_COLOR2 => {
            defaults.clientMessage.r2 = scanner.Sequence_ReadInt()? as u8;
            defaults.clientMessage.g2 = scanner.Sequence_ReadInt()? as u8;
            defaults.clientMessage.b2 = scanner.Sequence_ReadInt()? as u8;
            defaults.clientMessage.a2 = 255;
        }
        sequenceCommandEnum_e::SEQUENCE_MODIFIER_FADEIN => {
            defaults.clientMessage.fadein = scanner.Sequence_ReadFloat()?;
        }
        sequenceCommandEnum_e::SEQUENCE_MODIFIER_FADEOUT => {
            defaults.clientMessage.fadeout = scanner.Sequence_ReadFloat()?;
        }
        sequenceCommandEnum_e::SEQUENCE_MODIFIER_HOLDTIME => {
            defaults.clientMessage.holdtime = scanner.Sequence_ReadFloat()?;
        }
        sequenceCommandEnum_e::SEQUENCE_MODIFIER_FXTIME => {
            defaults.clientMessage.fxtime = scanner.Sequence_ReadFloat()?;
        }
        sequenceCommandEnum_e::SEQUENCE_MODIFIER_SPEAKER => {
            defaults.speakerName = Some(scanner.Sequence_ReadString(1024)?);
        }
        sequenceCommandEnum_e::SEQUENCE_MODIFIER_LISTENER => {
            defaults.listenerName = Some(scanner.Sequence_ReadString(1024)?);
        }
        sequenceCommandEnum_e::SEQUENCE_MODIFIER_TEXTCHANNEL => {
            defaults.textChannel = scanner.Sequence_ReadInt()?;
        }
        _ => {
            return Err(format!(
                "Internal error caused by line {} of {}.seq: unknown command enum = {}\n",
                scanner.line_num,
                scanner.file_name,
                commandEnum.to_i32()
            ))
        }
    }
    Ok(())
}

/// C: `Sequence_ParseModifier(defaults)`.
pub fn Sequence_ParseModifier(
    scanner: &mut SequenceScanner,
    defaults: &mut sequenceCommandLine_s,
) -> Result<u8, String> {
    let modifierName = scanner.Sequence_GetNameValueString(MAX_STRING)?;
    let modifierEnum =
        Sequence_GetCommandEnumForName(&modifierName, sequenceCommandType_e::SEQUENCE_TYPE_MODIFIER);
    if modifierEnum == sequenceCommandEnum_e::SEQUENCE_COMMAND_ERROR {
        return Err(format!(
            "Parsing error on line {} of {}.seq: unknown modifier \"{}\"\n",
            scanner.line_num, scanner.file_name, modifierName
        ));
    }
    if !scanner.is_command_a_modifier(modifierEnum)? {
        return Err(format!(
            "Parsing error on line {} of {}.seq: \"{}\" is a #command, not a $modifier\n",
            scanner.line_num, scanner.file_name, modifierName
        ));
    }
    let delimiter = scanner.Sequence_GetSymbol();
    if delimiter != b'=' {
        return Err(format!(
            "Parsing error on or after line {} of {}.seq: after modifier \"{}\", expected '=', found '{}'\n",
            scanner.line_num,
            scanner.file_name,
            modifierName,
            char_str(delimiter)
        ));
    }
    Sequence_ReadCommandData(scanner, modifierEnum, defaults)?;
    if !scanner.Sequence_ConfirmCarriageReturnOrSymbol(b',') {
        return Err(format!(
            "Parsing error on line {} of {}.seq: after value(s) for modifier \"{}\", expected ',' or End-Of-Line; found '{}'\n",
            scanner.line_num,
            scanner.file_name,
            modifierName,
            char_str(scanner.peek_byte())
        ));
    }
    Ok(scanner.Sequence_GetSymbol())
}

/// C: `Sequence_ParseCommand(newCommandLine)` — в Vec-модели `commands`
/// это список команд записи, `head_idx` — узел, созданный для этой строки
/// (в C — голова цепочки). Postmodifier-ветка (мёртва при табличном
/// lookup'е типа COMMAND) сохранена: новый узел в хвост, данные — в него.
pub fn Sequence_ParseCommand(
    scanner: &mut SequenceScanner,
    commands: &mut Vec<sequenceCommandLine_s>,
    head_idx: usize,
) -> Result<u8, String> {
    let commandName = scanner.Sequence_GetNameValueString(MAX_STRING)?;
    let commandEnum =
        Sequence_GetCommandEnumForName(&commandName, sequenceCommandType_e::SEQUENCE_TYPE_COMMAND);
    if commandEnum == sequenceCommandEnum_e::SEQUENCE_COMMAND_ERROR {
        return Err(format!(
            "Parsing error on line {} of {}.seq: unknown command \"{}\"\n",
            scanner.line_num, scanner.file_name, commandName
        ));
    }
    let mut target_idx = head_idx;
    if scanner.is_command_a_modifier(commandEnum)? {
        let mut node = sequenceCommandLine_s::default();
        node.commandType = sequenceCommandEnum_e::SEQUENCE_COMMAND_POSTMODIFIER.to_i32();
        commands.push(node);
        target_idx = commands.len() - 1;
        let _ = target_idx; // (target пересчитается ниже от фактического хвоста)
        target_idx = commands.len() - 1;
    }
    let ch = scanner.Sequence_GetSymbol();
    if ch != b'=' {
        return Err(format!(
            "Parsing error on or before line {} of {}.seq: after command \"{}\", expected '=', found '{}'\n",
            scanner.line_num,
            scanner.file_name,
            commandName,
            char_str(ch)
        ));
    }
    if target_idx >= commands.len() {
        return Err(format!(
            "Internal error caused by line {} of {}.seq: unknown command enum = {}\n",
            scanner.line_num,
            scanner.file_name,
            commandEnum.to_i32()
        ));
    }
    Sequence_ReadCommandData(scanner, commandEnum, &mut commands[target_idx])?;
    Ok(scanner.Sequence_GetSymbol())
}

/// C: `Sequence_ParseCommandLine(entry)`.
pub fn Sequence_ParseCommandLine(
    scanner: &mut SequenceScanner,
    entry: &mut sequenceEntry_s,
    block_scope_defaults: &sequenceCommandLine_s,
) -> Result<u8, String> {
    let mut node = sequenceCommandLine_s::default();
    Sequence_ResetDefaults(&mut node, Some(block_scope_defaults));
    Sequence_AddCommandLineToEntry(node, entry);
    let head_idx = entry.commands.len() - 1;
    let mut symbol = Sequence_ParseCommand(scanner, &mut entry.commands, head_idx)?;
    while symbol == b',' {
        symbol = Sequence_ParseCommand(scanner, &mut entry.commands, head_idx)?;
    }
    Ok(symbol)
}

/// C: `Sequence_ParseMacro(entry)` (`@name` — gosub одной строкой).
pub fn Sequence_ParseMacro(
    scanner: &mut SequenceScanner,
    entry: &mut sequenceEntry_s,
    block_scope_defaults: &sequenceCommandLine_s,
) -> Result<u8, String> {
    let mut node = sequenceCommandLine_s::default();
    Sequence_ResetDefaults(&mut node, Some(block_scope_defaults));
    Sequence_AddCommandLineToEntry(node, entry);
    let head_idx = entry.commands.len() - 1;
    Sequence_ReadCommandData(
        scanner,
        sequenceCommandEnum_e::SEQUENCE_COMMAND_GOSUB,
        &mut entry.commands[head_idx],
    )?;
    let mut symbol = scanner.Sequence_GetSymbol();
    while symbol == b',' {
        symbol = Sequence_ParseCommand(scanner, &mut entry.commands, head_idx)?;
    }
    Ok(symbol)
}

/// C: `Sequence_ParseModifierLine(entry, modifierType)`.
/// Ветка `COMMAND` в C создаёт по узлу `MODIFIER` на каждый модификатор;
/// ветка `MODIFIER` пишет в `g_fileScopeDefaults` (в т.ч. для `$`-строк
/// внутри entry — файловая область действия, как в оригинале).
pub fn Sequence_ParseModifierLine(
    scanner: &mut SequenceScanner,
    entry: &mut sequenceEntry_s,
    modifierType: sequenceCommandType_e,
    file_scope_defaults: &mut sequenceCommandLine_s,
) -> Result<u8, String> {
    let mut delimiter = b',';
    while delimiter == b',' {
        delimiter = match modifierType {
            sequenceCommandType_e::SEQUENCE_TYPE_COMMAND => {
                let mut node = sequenceCommandLine_s::default();
                node.commandType = sequenceCommandEnum_e::SEQUENCE_COMMAND_MODIFIER.to_i32();
                Sequence_AddCommandLineToEntry(node, entry);
                let idx = entry.commands.len() - 1;
                Sequence_ParseModifier(scanner, &mut entry.commands[idx])?
            }
            sequenceCommandType_e::SEQUENCE_TYPE_MODIFIER => {
                Sequence_ParseModifier(scanner, file_scope_defaults)?
            }
        };
    }
    Ok(delimiter)
}

/// C: `Sequence_ParseLine(start, entry)`.
pub fn Sequence_ParseLine(
    scanner: &mut SequenceScanner,
    start: u8,
    entry: &mut sequenceEntry_s,
    block_scope_defaults: &sequenceCommandLine_s,
    file_scope_defaults: &mut sequenceCommandLine_s,
) -> Result<u8, String> {
    match start {
        b'#' => Sequence_ParseCommandLine(scanner, entry, block_scope_defaults),
        b'$' => Sequence_ParseModifierLine(
            scanner,
            entry,
            sequenceCommandType_e::SEQUENCE_TYPE_MODIFIER,
            file_scope_defaults,
        ),
        b'@' => Sequence_ParseMacro(scanner, entry, block_scope_defaults),
        _ => Err(format!(
            "Parsing error on line {} of {}.seq: line must begin with either '#' (command) or '$' (modifier); found '{}'\n",
            scanner.line_num,
            scanner.file_name,
            char_str(start)
        )),
    }
}

/// C: `Sequence_ParseEntry()` — свободная версия на явных кусках состояния.
pub fn Sequence_ParseEntry(
    scanner: &mut SequenceScanner,
    file_scope_defaults: &mut sequenceCommandLine_s,
    block_scope_defaults: &mut sequenceCommandLine_s,
    is_global: bool,
    entries: &mut Vec<sequenceEntry_s>,
) -> Result<u8, String> {
    let token = scanner.Sequence_GetNameValueString(MAX_STRING)?;
    let symbol = scanner.Sequence_GetSymbol();
    if symbol != b'{' {
        return Err(format!(
            "Parsing error on line {} of {}.seq: expected '{{' to start a\n new entry block; found '{}' instead!",
            scanner.line_num,
            scanner.file_name,
            char_str(symbol)
        ));
    }
    Sequence_ResetDefaults(block_scope_defaults, Some(file_scope_defaults));
    let mut entry = sequenceEntry_s {
        fileName: scanner.file_name.clone(),
        entryName: token,
        commands: Vec::new(),
        isGlobal: is_global,
    };
    Sequence_CreateDefaultsCommand(&mut entry, file_scope_defaults);
    let mut symbol = scanner.Sequence_GetSymbol();
    while symbol != b'}' {
        symbol = Sequence_ParseLine(
            scanner,
            symbol,
            &mut entry,
            block_scope_defaults,
            file_scope_defaults,
        )?;
    }
    if !Sequence_IsEntrySafe(&entry) {
        return Err(format!(
            "Logic error in file {}.seq before line {}: execution of entry \"%{}\" would cause an infinite loop!",
            scanner.file_name, scanner.line_num, entry.entryName
        ));
    }
    entries.insert(0, entry); // C: prepend в g_sequenceList
    Ok(scanner.Sequence_GetSymbol())
}

/// C: `Sequence_ParseSentenceLine()`.
pub fn Sequence_ParseSentenceLine(
    scanner: &mut SequenceScanner,
    groups: &mut Vec<sentenceGroupEntry_s>,
    non_global_sentences: &mut u32,
    is_global: bool,
) -> Result<bool, String> {
    let fullgroup = scanner.Sequence_GetToken(64)?;
    if fullgroup == "}" {
        return Ok(true);
    }
    // C: c=fullgroup+len; while(!isalpha(*c)&&*c!='_') c--; c+=1; if(*c)*c=0;
    // Т.е. имя группы обрезается после последнего alpha/'_' (отсекаются цифры).
    let group_name = match fullgroup
        .bytes()
        .rposition(|b| b.is_ascii_alphabetic() || b == b'_')
    {
        Some(pos) => fullgroup[..=pos].to_string(),
        None => String::new(),
    };
    let mut data = scanner.Sequence_GetLine(1024)?;
    if data.ends_with('\n') || data.ends_with('\r') {
        data.pop();
    }
    Sequence_AddSentenceToGroup(groups, &group_name, &data, non_global_sentences, is_global);
    Ok(false)
}

/// C: `Sequence_ParseSentenceBlock()`.
pub fn Sequence_ParseSentenceBlock(
    scanner: &mut SequenceScanner,
    groups: &mut Vec<sentenceGroupEntry_s>,
    non_global_sentences: &mut u32,
    is_global: bool,
) -> Result<u8, String> {
    let ch = scanner.Sequence_GetSymbol();
    if ch != b'{' {
        return Err(format!(
            "Parsing error on line {} of {}.seq: expected '{{' to start a\n new sentence block; found '{}' instead!",
            scanner.line_num,
            scanner.file_name,
            char_str(ch)
        ));
    }
    let mut end = false;
    while !end {
        end = Sequence_ParseSentenceLine(scanner, groups, non_global_sentences, is_global)?;
    }
    Ok(scanner.Sequence_GetSymbol())
}

/// C: `Sequence_ParseGlobalDataBlock()`.
pub fn Sequence_ParseGlobalDataBlock(
    scanner: &mut SequenceScanner,
    groups: &mut Vec<sentenceGroupEntry_s>,
    non_global_sentences: &mut u32,
    is_global: bool,
) -> Result<u8, String> {
    let token = scanner.Sequence_GetNameValueString(MAX_STRING)?;
    if !q_stricmp(&token, "Sentences") {
        return Err(format!(
            "Syntax error in file {}.seq on line {}: found global data block symbol '!' with unknown data type \"{}\"",
            scanner.file_name, scanner.line_num, token
        ));
    }
    Sequence_ParseSentenceBlock(scanner, groups, non_global_sentences, is_global)
}

// ---- gosub expansion ----

fn expand_gosubs_core<F>(
    entry: &mut sequenceEntry_s,
    mut lookup: F,
) -> Result<bool, String>
where
    F: FnMut(&str) -> Option<Vec<sequenceCommandLine_s>>,
{
    let mut found_gosubs = false;
    let mut i = 0usize;
    while i < entry.commands.len() {
        let pname = match entry.commands[i].clientMessage.pName.clone() {
            Some(p) => p,
            None => {
                i += 1;
                continue;
            }
        };
        if q_stricmp(&pname, &entry.entryName) {
            return Err(format!(
                "Error in {}.seq: entry \"{}\" gosubs itself!\n",
                entry.fileName, entry.entryName
            ));
        }
        let raw = match lookup(&pname) {
            Some(r) => r,
            None => {
                return Err(format!(
                    "Error in {}.seq: Gosub in entry \"{}\" specified unknown entry \"{}\"\n",
                    entry.fileName, entry.entryName, pname
                ))
            }
        };
        found_gosubs = true;
        let copy_list = Sequence_CopyCommandList(&raw);
        let copy_len = copy_list.len();
        entry.commands.splice(i + 1..i + 1, copy_list);
        entry.commands[i].clientMessage.pName = None;
        // C: cmd = scan (хвост вставленной копии); цикл делает cmd = cmd->next.
        i = i + copy_len + 1;
    }
    Ok(!found_gosubs)
}

/// C: `Sequence_ExpandGosubsForEntry(entry)` — свободная версия:
/// запись-источник gosub'ов ищется в `all_entries`, расширяется `entry`.
/// Возвращает `!foundGosubs` как в C.
pub fn Sequence_ExpandGosubsForEntry(
    all_entries: &[sequenceEntry_s],
    entry: &mut sequenceEntry_s,
) -> Result<bool, String> {
    expand_gosubs_core(entry, |name| {
        all_entries
            .iter()
            .find(|e| q_stricmp(name, &e.entryName))
            .map(|e| e.commands.clone())
    })
}

// ---- состояние (C-глобалы одним объектом) ----

/// Все глобалы `Sequence.c` одним объектом. Поля публичны 1:1 с C-глобалами
/// (инвариант: `sentence_groups[i].numSentences == sentences.len()`).
#[derive(Debug, Clone)]
pub struct SequenceState {
    pub scanner: SequenceScanner,
    /// C: `g_fileScopeDefaults`.
    pub file_scope_defaults: sequenceCommandLine_s,
    /// C: `g_blockScopeDefaults`.
    pub block_scope_defaults: sequenceCommandLine_s,
    /// C: `g_sequenceList` (prepend: новые записи первые).
    pub entries: Vec<sequenceEntry_s>,
    /// C: `g_sentenceGroupList` (append: старые группы первые).
    pub sentence_groups: Vec<sentenceGroupEntry_s>,
    /// C: `g_nonGlobalSentences` (счётчик/следующий index предложения).
    pub non_global_sentences: u32,
    /// C: `g_sequenceParseFileIsGlobal`.
    pub parse_file_is_global: bool,
}

impl Default for SequenceState {
    fn default() -> Self {
        Self::new()
    }
}

impl SequenceState {
    pub fn new() -> Self {
        SequenceState {
            scanner: SequenceScanner::default(),
            file_scope_defaults: sequenceCommandLine_s::default(),
            block_scope_defaults: sequenceCommandLine_s::default(),
            entries: Vec::new(),
            sentence_groups: Vec::new(),
            non_global_sentences: 0,
            parse_file_is_global: false,
        }
    }

    /// C: `Sequence_ParseEntry()` на глобалах состояния.
    pub fn Sequence_ParseEntry(&mut self) -> Result<u8, String> {
        Sequence_ParseEntry(
            &mut self.scanner,
            &mut self.file_scope_defaults,
            &mut self.block_scope_defaults,
            self.parse_file_is_global,
            &mut self.entries,
        )
    }

    /// C: `Sequence_FindSentenceGroup(groupName)`.
    pub fn Sequence_FindSentenceGroup(
        &self,
        groupName: &str,
    ) -> Option<&sentenceGroupEntry_s> {
        Sequence_FindSentenceGroup(&self.sentence_groups, groupName)
    }

    /// C: `Sequence_GetSentenceByIndex(index)`.
    pub fn Sequence_GetSentenceByIndex(&self, index: u32) -> Option<&sentenceEntry_s> {
        Sequence_GetSentenceByIndex(&self.sentence_groups, index)
    }

    /// C: `Sequence_PickSentence(groupName, pickMethod, &picked)`.
    /// `pickMethod` в C не используется (всегда случайный выбор).
    /// Возвращает `(предложение, pickedIdx)`; группа не найдена -> `(None, 0)`
    /// (как C: `*picked = 0`, `NULL`). Группа с 0 предложений: в C
    /// `Com_RandomLong(0, -1)` — здесь `(None, 0)`.
    pub fn Sequence_PickSentence<'a>(
        &'a self,
        groupName: &str,
        pick_method: i32,
        hooks: &mut dyn SequenceEngineHooks,
    ) -> (Option<&'a sentenceEntry_s>, u32) {
        let _ = pick_method;
        match self.Sequence_FindSentenceGroup(groupName) {
            Some(group) if group.numSentences > 0 && !group.sentences.is_empty() => {
                let max = (group.numSentences - 1) as i32;
                let picked = hooks.random_long(0, max);
                let picked_idx = picked.clamp(0, max) as u32;
                match group.sentences.get(picked_idx as usize) {
                    Some(s) => (Some(s), picked_idx),
                    None => (None, picked_idx),
                }
            }
            _ => (None, 0),
        }
    }

    /// C: `Sequence_AddSentenceGroup(groupName)` (возвращает индекс группы).
    pub fn Sequence_AddSentenceGroup(&mut self, groupName: &str) -> usize {
        Sequence_AddSentenceGroup(&mut self.sentence_groups, groupName)
    }

    /// C: `Sequence_AddSentenceToGroup(groupName, data)`.
    pub fn Sequence_AddSentenceToGroup(&mut self, groupName: &str, data: &str) {
        Sequence_AddSentenceToGroup(
            &mut self.sentence_groups,
            groupName,
            data,
            &mut self.non_global_sentences,
            self.parse_file_is_global,
        )
    }

    /// C: `Sequence_ParseSentenceLine()`.
    pub fn Sequence_ParseSentenceLine(&mut self) -> Result<bool, String> {
        Sequence_ParseSentenceLine(
            &mut self.scanner,
            &mut self.sentence_groups,
            &mut self.non_global_sentences,
            self.parse_file_is_global,
        )
    }

    /// C: `Sequence_ParseSentenceBlock()`.
    pub fn Sequence_ParseSentenceBlock(&mut self) -> Result<u8, String> {
        Sequence_ParseSentenceBlock(
            &mut self.scanner,
            &mut self.sentence_groups,
            &mut self.non_global_sentences,
            self.parse_file_is_global,
        )
    }

    /// C: `Sequence_ParseGlobalDataBlock()`.
    pub fn Sequence_ParseGlobalDataBlock(&mut self) -> Result<u8, String> {
        Sequence_ParseGlobalDataBlock(
            &mut self.scanner,
            &mut self.sentence_groups,
            &mut self.non_global_sentences,
            self.parse_file_is_global,
        )
    }

    /// C: `Sequence_GetEntryForName(entryName)`.
    pub fn Sequence_GetEntryForName(&self, entryName: &str) -> Option<&sequenceEntry_s> {
        Sequence_GetEntryForName(&self.entries, entryName)
    }

    /// C: `Sequence_Get(fileName, entryName)`.
    pub fn Sequence_Get(
        &self,
        fileName: Option<&str>,
        entryName: &str,
    ) -> Option<&sequenceEntry_s> {
        Sequence_Get(&self.entries, fileName, entryName)
    }

    /// C: `Sequence_ExpandGosubsForEntry(entry)` для записи по индексу
    /// в `entries`. Запись временно изымается из списка (lookup идёт по
    /// остальным), затем кладётся обратно на то же место.
    pub fn Sequence_ExpandGosubsForEntry(
        &mut self,
        entry_index: usize,
    ) -> Result<bool, String> {
        if entry_index >= self.entries.len() {
            return Err(format!("entry index {} out of range", entry_index));
        }
        let mut entry = self.entries.remove(entry_index);
        let result = expand_gosubs_core(&mut entry, |name| {
            self.entries
                .iter()
                .find(|e| q_stricmp(name, &e.entryName))
                .map(|e| e.commands.clone())
        });
        self.entries.insert(entry_index, entry);
        result
    }

    /// C: `Sequence_ExpandAllGosubs()`.
    /// БАГ C СОХРАНЁН: `isComplete = true` изначально, поэтому
    /// `while (!isComplete)` никогда не выполняется и расширения не происходит.
    /// Интегратору: чтобы чинить — поменять init на `false`.
    pub fn Sequence_ExpandAllGosubs(&mut self) -> Result<(), String> {
        let mut is_complete = true;
        while !is_complete {
            for idx in 0..self.entries.len() {
                is_complete = self.Sequence_ExpandGosubsForEntry(idx)?;
            }
        }
        Ok(())
    }

    /// C: `Sequence_FlattenAllEntries()` — идёт по `g_sequenceList` как есть
    /// (новые записи первыми), `g_blockScopeDefaults` общий на весь цикл.
    pub fn Sequence_FlattenAllEntries(&mut self) {
        let mut block = std::mem::take(&mut self.block_scope_defaults);
        for entry in &mut self.entries {
            Sequence_FlattenEntry(entry, &mut block);
        }
        self.block_scope_defaults = block;
    }

    /// C: `Sequence_ParseBuffer(buffer, bufferSize)`.
    /// Имя файла и isGlobal берутся из сканера/состояния (устанавливаются
    /// в `Sequence_ParseFile`, как C-глобалы).
    pub fn Sequence_ParseBuffer(&mut self, buffer: &[u8]) -> Result<(), String> {
        let file_name = self.scanner.file_name.clone();
        let mut buf = buffer.to_vec();
        let n = Sequence_StripComments(&mut buf);
        buf.truncate(n);
        let mut scanner = SequenceScanner::new(buf, file_name);
        scanner.line_num = 1;
        scanner.line_scan = 0;
        self.scanner = scanner;
        Sequence_ResetDefaults(&mut self.file_scope_defaults, None);

        let mut symbol = self.scanner.Sequence_GetSymbol();
        while symbol != 0 {
            match symbol {
                b'$' => loop {
                    symbol = Sequence_ParseModifier(
                        &mut self.scanner,
                        &mut self.file_scope_defaults,
                    )?;
                    if symbol != b',' {
                        break;
                    }
                },
                b'%' => {
                    symbol = Sequence_ParseEntry(
                        &mut self.scanner,
                        &mut self.file_scope_defaults,
                        &mut self.block_scope_defaults,
                        self.parse_file_is_global,
                        &mut self.entries,
                    )?;
                }
                b'!' => {
                    symbol = Sequence_ParseGlobalDataBlock(
                        &mut self.scanner,
                        &mut self.sentence_groups,
                        &mut self.non_global_sentences,
                        self.parse_file_is_global,
                    )?;
                }
                _ => {
                    return Err(format!(
                        "Parsing error on line {} of {}.seq: At file scope, lines must begin with '$' (modifier) or '%' (entry block) or '!' (sentence / global data block); found '{}'\n",
                        self.scanner.line_num,
                        self.scanner.file_name,
                        char_str(symbol)
                    ))
                }
            }
        }
        self.Sequence_ExpandAllGosubs()?;
        self.Sequence_FlattenAllEntries();
        Ok(())
    }

    /// C: `Sequence_ParseFile(fileName, isGlobal)`.
    /// Файла нет (`None` от хука) — Ok без записей, как C `return`.
    pub fn Sequence_ParseFile(
        &mut self,
        fileName: &str,
        isGlobal: bool,
        hooks: &mut dyn SequenceEngineHooks,
    ) -> Result<(), String> {
        // C: Q_strcpy(g_sequenceParseFileName, fileName) в MAX_STRING[256].
        let mut name = fileName.to_string();
        name.truncate(MAX_STRING - 1);
        self.scanner.file_name = name;
        self.parse_file_is_global = isGlobal;
        let path = format!("sequences/{}.seq", fileName);
        let buffer = match hooks.load_sequence_file(&path) {
            Some(b) => b,
            None => return Ok(()),
        };
        hooks.log_info(&format!("reading sequence file: {}\n", fileName));
        self.Sequence_ParseBuffer(&buffer)
    }

    /// C: `Sequence_Init()` — `Sequence_ParseFile("global", true)`.
    pub fn Sequence_Init(
        &mut self,
        hooks: &mut dyn SequenceEngineHooks,
    ) -> Result<(), String> {
        self.Sequence_ParseFile("global", true, hooks)
    }

    /// C: `Sequence_PurgeEntries(purgeGlobals)`.
    pub fn Sequence_PurgeEntries(&mut self, purge_globals: bool) {
        self.entries.retain(|e| e.isGlobal && !purge_globals);
        let mut counter = self.non_global_sentences;
        for group in &mut self.sentence_groups {
            Sequence_FreeSentenceGroupEntries(group, purge_globals, &mut counter);
        }
        self.non_global_sentences = counter;
        self.sentence_groups.retain(|g| g.numSentences > 0);
    }

    /// C: `Sequence_OnLevelLoad(mapName)`.
    pub fn Sequence_OnLevelLoad(
        &mut self,
        mapName: &str,
        hooks: &mut dyn SequenceEngineHooks,
    ) -> Result<(), String> {
        self.Sequence_PurgeEntries(false);
        self.Sequence_ParseFile(mapName, false, hooks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Хук, использующий только нейтральные дефолты трейта.
    struct DefaultHooks;
    impl SequenceEngineHooks for DefaultHooks {}

    #[test]
    fn neutral_hook_defaults_do_not_panic() {
        let mut hooks = DefaultHooks;
        assert_eq!(hooks.load_sequence_file("sequences/global.seq"), None);
        assert_eq!(hooks.random_long(0, 0), 0);
        assert_eq!(hooks.random_long(2, 9), 2);
        assert_eq!(hooks.random_long(5, 5), 5);
        hooks.log_info("reading sequence file: global\n");
    }

    #[test]
    fn parse_file_and_init_with_default_hooks_are_noops() {
        let mut hooks = DefaultHooks;
        let mut state = SequenceState::new();
        state.Sequence_Init(&mut hooks).expect("init with no FS");
        assert!(state.entries.is_empty());
        state
            .Sequence_ParseFile("missing_map", false, &mut hooks)
            .expect("missing file is Ok");
        state
            .Sequence_OnLevelLoad("missing_map", &mut hooks)
            .expect("level load with no FS");
        assert!(state.entries.is_empty());
    }

    #[test]
    fn pick_sentence_with_default_hooks_takes_first() {
        let mut state = SequenceState::new();
        state.Sequence_AddSentenceToGroup("grp", "first");
        state.Sequence_AddSentenceToGroup("grp", "second");
        let mut hooks = DefaultHooks;
        let (picked, idx) = state.Sequence_PickSentence("grp", 0, &mut hooks);
        assert_eq!(idx, 0);
        assert_eq!(picked.map(|s| s.data.as_str()), Some("first"));
        let (missing, idx) = state.Sequence_PickSentence("nope", 0, &mut hooks);
        assert!(missing.is_none());
        assert_eq!(idx, 0);
    }

    fn cmd(delay: f32, repeat_count: i32) -> sequenceCommandLine_s {
        sequenceCommandLine_s {
            delay,
            repeatCount: repeat_count,
            ..Default::default()
        }
    }

    #[test]
    fn entry_timing_and_infinite_loop_checks_are_real() {
        let entry = sequenceEntry_s {
            commands: vec![cmd(1.5, 0), cmd(0.5, 0)],
            ..Default::default()
        };
        assert_eq!(Sequence_CalcEntryDuration(&entry), 2.0);
        assert!(!Sequence_DoesEntryContainInfiniteLoop(&entry));
        assert!(Sequence_IsEntrySafe(&entry));

        let unsafe_entry = sequenceEntry_s {
            commands: vec![cmd(0.0, -1)],
            ..Default::default()
        };
        assert!(Sequence_DoesEntryContainInfiniteLoop(&unsafe_entry));
        assert!(!Sequence_IsEntrySafe(&unsafe_entry));

        let safe_entry = sequenceEntry_s {
            commands: vec![cmd(0.25, 0), cmd(0.0, -1)],
            ..Default::default()
        };
        assert!(Sequence_IsEntrySafe(&safe_entry));
    }

    #[test]
    fn parse_buffer_builds_entry_with_pause_timing() {
        let mut state = SequenceState::new();
        state.scanner.file_name = "timed".to_string();
        let src = b"%timed\n{\n#pause=1.25\n#pause=0.75\n}\n";
        state.Sequence_ParseBuffer(src).expect("valid seq buffer");
        let entry = state
            .Sequence_GetEntryForName("timed")
            .expect("entry parsed");
        assert_eq!(Sequence_CalcEntryDuration(entry), 2.0);
        assert!(Sequence_IsEntrySafe(entry));
    }
}
