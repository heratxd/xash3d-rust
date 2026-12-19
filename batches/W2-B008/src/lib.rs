//! Порт `xash3d/engine/Sequence.h` (205 строк) + `xash3d/engine/common/Sequence.c`
//! (1781 строка) — scripted sequences (`.seq` файлы Counter-Strike/CZDS).
//!
//! Standalone-адаптация:
//! - Глобалы C (`g_sequenceList`, `g_sentenceGroupList`, `g_fileScopeDefaults`,
//!   `g_blockScopeDefaults`, `g_nonGlobalSentences`, парсерные `g_scan/g_lineNum/...`)
//!   свёрнуты в [`SequenceStore`] + локальный `Scanner`.
//! - Связные списки C (`nextCommandLine`, `nextEntry`, `firstSentence`) заменены
//!   на `Vec` с тем же порядком обхода: записи entries — вставкой в голову
//!   (как `g_sequenceList`-prepend в `Sequence_ParseEntry`), команды — в хвост,
//!   группы предложений — в хвост.
//! - `char*` (`copystring`/`Z_Free`) -> `Option<String>` / `String`, `qboolean` -> `bool`.
//! - `MsgDev(D_ERROR, ...)` -> `Err(SequenceParseError)` (в C это только лог с
//!   продолжением; здесь парсинг прерывается на первой ошибке).
//! - `FS_LoadFile("sequences/%s.seq")` -> замыкание-loader в
//!   [`SequenceStore::parse_file`] (движок владеет реальным FS: NEEDS).
//! - `Com_RandomLong` -> замыкание в [`SequenceStore::pick_sentence`]; локальный
//!   [`SimpleRng`] — детерминированный stand-in (dedup: движок владеет настоящим).
//!
//! Сохранённые квирки C (не «чинить» при интеграции без сверки с C):
//! 1. `Sequence_ReadCommandData`: условие `enum >= SEQUENCE_MODIFIER_EFFECT ||
//!    enum <= SEQUENCE_MODIFIER_TEXTCHANNEL` всегда истинно -> каждая команда
//!    получает `SEQUENCE_MODIFIER_EFFECT_BIT` в `modifierBitField`.
//! 2. `Sequence_GetToken`: для символа-пропускает лишний следующий байт.
//! 3. `Sequence_ExpandAllGosubs`: `isComplete=true` до цикла -> no-op; gosub'ы
//!    при парсинге НЕ разворачиваются (работает только ручной
//!    [`SequenceStore::expand_gosubs_for_entry`]).
//! 4. `Sequence_ResetDefaults` не трогает `commandType/sentenceName/fireTargetNames/
//!    killTargetNames/modifierBitField` назначения.
//! 5. Команды из `#...` имеют `commandType == 0` (memset; поле нигде не ставится),
//!    кроме synthetic-строк SETDEFAULTS/MODIFIER/POSTMODIFIER.
//! 6. `$`-модификаторы внутри entry пишут в file-scope defaults, не в block-scope.
//! 7. `Sequence_PickSentence` игнорирует `pickMethod`.
//! 8. `g_nonGlobalSentences` инкрементится для КАЖДОГО добавленного предложения
//!    (включая глобальные) и декрементится при purge.

#![allow(non_camel_case_types, non_snake_case)]

use std::fmt;

/// C: `#define MAX_STRING 256` (`engine/common/common.h:71`). dedup: у движка уже есть.
pub const MAX_STRING: usize = 256;

/// C: `qboolean`. dedup: движковый алиас на `bool`.
pub type qboolean = bool;

// ===========================================================================
// client_textmessage_t (Sequence.h:18-31, при отсутствии CDLL_INT_H)
// ===========================================================================

/// C: `client_textmessage_t`. Дефолт в C — static-инициализатор из
/// `Sequence_ResetDefaults(NULL)` где `-1` в `byte` = 255.
#[derive(Debug, Clone, PartialEq)]
pub struct ClientTextMessage {
    pub effect: i32,
    pub r1: u8,
    pub g1: u8,
    pub b1: u8,
    pub a1: u8,
    pub r2: u8,
    pub g2: u8,
    pub b2: u8,
    pub a2: u8,
    pub x: f32,
    pub y: f32,
    pub fadein: f32,
    pub fadeout: f32,
    pub holdtime: f32,
    pub fxtime: f32,
    /// C: `char *pName` (имя gosub-entry).
    pub p_name: Option<String>,
    /// C: `char *pMessage` (цитата для `#text`).
    pub p_message: Option<String>,
}

impl Default for ClientTextMessage {
    /// Нули, как после `Q_memset(..., 0, ...)` (Z_Malloc-строки команд).
    fn default() -> Self {
        Self {
            effect: 0,
            r1: 0,
            g1: 0,
            b1: 0,
            a1: 0,
            r2: 0,
            g2: 0,
            b2: 0,
            a2: 0,
            x: 0.0,
            y: 0.0,
            fadein: 0.0,
            fadeout: 0.0,
            holdtime: 0.0,
            fxtime: 0.0,
            p_name: None,
            p_message: None,
        }
    }
}

impl ClientTextMessage {
    /// C static `defaultClientMessage` в `Sequence_ResetDefaults` (source == NULL):
    /// effect 0, rgba -1 x8 (=>255 в `byte`), xy 0.5/0.5, fade 0.2/0.2, hold 1.6, fx 1.0.
    pub fn default_client_message() -> Self {
        Self {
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
            p_name: None,
            p_message: None,
        }
    }
}

pub type client_textmessage_t = ClientTextMessage;

// ===========================================================================
// sequenceCommandEnum_e (Sequence.h:40-68)
// ===========================================================================

/// C: `sequenceCommandEnum_e` (`#[repr(i32)]`, значения как в C).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SequenceCommandEnum {
    Error = -1,
    Pause = 0,
    FireTargets = 1,
    KillTargets = 2,
    Text = 3,
    Sound = 4,
    Gosub = 5,
    Sentence = 6,
    Repeat = 7,
    SetDefaults = 8,
    Modifier = 9,
    PostModifier = 10,
    Noop = 11,
    ModifierEffect = 12,
    ModifierPosition = 13,
    ModifierColor = 14,
    ModifierColor2 = 15,
    ModifierFadeIn = 16,
    ModifierFadeOut = 17,
    ModifierHoldTime = 18,
    ModifierFxTime = 19,
    ModifierSpeaker = 20,
    ModifierListener = 21,
    ModifierTextChannel = 22,
}

pub type sequenceCommandEnum_e = SequenceCommandEnum;

impl SequenceCommandEnum {
    pub fn as_i32(self) -> i32 {
        self as i32
    }
    pub fn from_i32(v: i32) -> Option<Self> {
        Some(match v {
            -1 => Self::Error,
            0 => Self::Pause,
            1 => Self::FireTargets,
            2 => Self::KillTargets,
            3 => Self::Text,
            4 => Self::Sound,
            5 => Self::Gosub,
            6 => Self::Sentence,
            7 => Self::Repeat,
            8 => Self::SetDefaults,
            9 => Self::Modifier,
            10 => Self::PostModifier,
            11 => Self::Noop,
            12 => Self::ModifierEffect,
            13 => Self::ModifierPosition,
            14 => Self::ModifierColor,
            15 => Self::ModifierColor2,
            16 => Self::ModifierFadeIn,
            17 => Self::ModifierFadeOut,
            18 => Self::ModifierHoldTime,
            19 => Self::ModifierFxTime,
            20 => Self::ModifierSpeaker,
            21 => Self::ModifierListener,
            22 => Self::ModifierTextChannel,
            _ => return None,
        })
    }
    /// Диапазон модификаторов по значению enum (12..=22). Не путать с
    /// [`sequence_is_command_a_modifier`] — поиском по таблице mappings.
    pub fn is_modifier_value_range(self) -> bool {
        (self.as_i32() >= Self::ModifierEffect.as_i32())
            && (self.as_i32() <= Self::ModifierTextChannel.as_i32())
    }
}

/// C: `SEQUENCE_MODIFIER_EFFECT_BIT = (1 << 1)` и т.д. (Sequence.h:76-89).
/// Бит `(1 << 0)` в C не определён.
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

// ===========================================================================
// sequenceCommandType_e + sequenceCommandMapping_s (Sequence.h:98-117)
// ===========================================================================

#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SequenceCommandType {
    Command = 0,
    Modifier = 1,
}

pub type sequenceCommandType_e = SequenceCommandType;
pub type sequenceModifierBits_e = i32;

impl SequenceCommandType {
    pub fn as_i32(self) -> i32 {
        self as i32
    }
}

/// C: `sequenceCommandMapping_s`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SequenceCommandMapping {
    pub command_enum: SequenceCommandEnum,
    pub command_name: &'static str,
    pub command_type: SequenceCommandType,
}

pub type sequenceCommandMapping_s = SequenceCommandMapping;

use SequenceCommandEnum as E;
use SequenceCommandType as T;

/// C: `g_sequenceCommandMappingTable` (Sequence.c:31-56), порядок сохранён.
pub const SEQUENCE_COMMAND_MAPPING_TABLE: [SequenceCommandMapping; 23] = [
    SequenceCommandMapping { command_enum: E::Pause, command_name: "pause", command_type: T::Command },
    SequenceCommandMapping { command_enum: E::Text, command_name: "text", command_type: T::Command },
    SequenceCommandMapping { command_enum: E::Sound, command_name: "sound", command_type: T::Command },
    SequenceCommandMapping { command_enum: E::FireTargets, command_name: "firetargets", command_type: T::Command },
    SequenceCommandMapping { command_enum: E::KillTargets, command_name: "killtargets", command_type: T::Command },
    SequenceCommandMapping { command_enum: E::Gosub, command_name: "gosub", command_type: T::Command },
    SequenceCommandMapping { command_enum: E::Sentence, command_name: "sentence", command_type: T::Command },
    SequenceCommandMapping { command_enum: E::Repeat, command_name: "repeat", command_type: T::Command },
    SequenceCommandMapping { command_enum: E::SetDefaults, command_name: "setdefaults", command_type: T::Command },
    SequenceCommandMapping { command_enum: E::Modifier, command_name: "modifier", command_type: T::Command },
    SequenceCommandMapping { command_enum: E::PostModifier, command_name: "postmodifier", command_type: T::Command },
    SequenceCommandMapping { command_enum: E::Noop, command_name: "noop", command_type: T::Command },
    SequenceCommandMapping { command_enum: E::ModifierEffect, command_name: "effect", command_type: T::Modifier },
    SequenceCommandMapping { command_enum: E::ModifierPosition, command_name: "position", command_type: T::Modifier },
    SequenceCommandMapping { command_enum: E::ModifierColor, command_name: "color", command_type: T::Modifier },
    SequenceCommandMapping { command_enum: E::ModifierColor2, command_name: "color2", command_type: T::Modifier },
    SequenceCommandMapping { command_enum: E::ModifierFadeIn, command_name: "fadein", command_type: T::Modifier },
    SequenceCommandMapping { command_enum: E::ModifierFadeOut, command_name: "fadeout", command_type: T::Modifier },
    SequenceCommandMapping { command_enum: E::ModifierHoldTime, command_name: "holdtime", command_type: T::Modifier },
    SequenceCommandMapping { command_enum: E::ModifierFxTime, command_name: "fxtime", command_type: T::Modifier },
    SequenceCommandMapping { command_enum: E::ModifierSpeaker, command_name: "speaker", command_type: T::Modifier },
    SequenceCommandMapping { command_enum: E::ModifierListener, command_name: "listener", command_type: T::Modifier },
    SequenceCommandMapping { command_enum: E::ModifierTextChannel, command_name: "channel", command_type: T::Modifier },
];

/// C: `Sequence_GetCommandEnumForName` — case-insensitive поиск по таблице
/// с фильтром типа; не найден => `Error`.
pub fn sequence_get_command_enum_for_name(
    command_name: &str,
    ty: SequenceCommandType,
) -> SequenceCommandEnum {
    for m in SEQUENCE_COMMAND_MAPPING_TABLE.iter() {
        if m.command_type == ty && m.command_name.eq_ignore_ascii_case(command_name) {
            return m.command_enum;
        }
    }
    E::Error
}

/// C: `Sequence_IsCommandAModifier` — первая запись таблицы с таким enum;
/// не найден => `false` (в C ещё лог `MsgDev(D_ERROR)`).
pub fn sequence_is_command_a_modifier(command_enum: SequenceCommandEnum) -> bool {
    for m in SEQUENCE_COMMAND_MAPPING_TABLE.iter() {
        if m.command_enum == command_enum {
            return m.command_type == T::Modifier;
        }
    }
    false
}

// ===========================================================================
// sequenceCommandLine_s / sequenceEntry_s / sentenceEntry_s /
// sentenceGroupEntry_s (Sequence.h:127-192)
// ===========================================================================

/// C: `sequenceCommandLine_s`. Поле `nextCommandLine` заменено порядком в
/// `SequenceEntry::commands`. `command_type` — голый `i32`, как `int` в C:
/// хранит значения `SequenceCommandEnum` (SETDEFAULTS/MODIFIER/POSTMODIFIER/NOOP),
/// для обычных команд — 0 (см. квирк 5 в module doc).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SequenceCommandLine {
    pub command_type: i32,
    pub client_message: ClientTextMessage,
    pub speaker_name: Option<String>,
    pub listener_name: Option<String>,
    pub sound_file_name: Option<String>,
    pub sentence_name: Option<String>,
    pub fire_target_names: Option<String>,
    pub kill_target_names: Option<String>,
    pub delay: f32,
    pub repeat_count: i32,
    pub text_channel: i32,
    pub modifier_bit_field: i32,
}

pub type sequenceCommandLine_s = SequenceCommandLine;

impl SequenceCommandLine {
    /// C: `Z_Malloc` + `Q_memset(..., 0, ...)` — все нули/None.
    pub fn zeroed() -> Self {
        Self::default()
    }
}

/// C: `sequenceEntry_s`. `firstCommand` -> `commands`, `nextEntry` -> порядок в сторе.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SequenceEntry {
    pub file_name: String,
    pub entry_name: String,
    pub commands: Vec<SequenceCommandLine>,
    pub is_global: bool,
}

pub type sequenceEntry_s = SequenceEntry;

impl SequenceEntry {
    /// C: `Sequence_CalcEntryDuration` — сумма `delay` всех команд.
    pub fn duration(&self) -> f32 {
        sequence_calc_entry_duration(self)
    }
    /// C: `Sequence_DoesEntryContainInfiniteLoop` — любой `repeatCount < 0`.
    pub fn contains_infinite_loop(&self) -> bool {
        sequence_does_entry_contain_infinite_loop(self)
    }
    /// C: `Sequence_IsEntrySafe`.
    pub fn is_safe(&self) -> bool {
        sequence_is_entry_safe(self)
    }
}

/// C: `sentenceEntry_s`.
#[derive(Debug, Clone, PartialEq)]
pub struct SentenceEntry {
    pub data: String,
    pub is_global: bool,
    pub index: u32,
}

pub type sentenceEntry_s = SentenceEntry;

/// C: `sentenceGroupEntry_s`. `num_sentences` синхронизируется с `sentences.len()`
/// при add/purge (как инкремент/декремент в C).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SentenceGroupEntry {
    pub group_name: String,
    pub num_sentences: u32,
    pub sentences: Vec<SentenceEntry>,
}

pub type sentenceGroupEntry_s = SentenceGroupEntry;

// ===========================================================================
// Ошибка парсера (вместо MsgDev(D_ERROR))
// ===========================================================================

/// Ошибка парсинга `.seq`. `line`/`file_name` — `g_lineNum`/`g_sequenceParseFileName` в момент отказа.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SequenceParseError {
    pub message: String,
    pub line: i32,
    pub file_name: String,
}

impl fmt::Display for SequenceParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (line {} of {}.seq)", self.message, self.line, self.file_name)
    }
}

impl std::error::Error for SequenceParseError {}

// ===========================================================================
// Свободные функции над одной командной строкой (Sequence.c)
// ===========================================================================

/// C: `Sequence_ResetDefaults(destination, source)`.
///
/// `source == None`: destination получает `defaultClientMessage`, channel/delay/repeat = 0,
/// sound/speaker/listener = None. Прочие поля НЕ трогаются (квирк 4).
/// `source == Some(src)`: копирует clientMessage (без pName/pMessage), textChannel,
/// delay, repeatCount; speaker/listener — клоны; sound = None.
pub fn sequence_reset_defaults(dest: &mut SequenceCommandLine, source: Option<&SequenceCommandLine>) {
    match source {
        None => {
            dest.client_message = ClientTextMessage::default_client_message();
            dest.text_channel = 0;
            dest.delay = 0.0;
            dest.repeat_count = 0;
            dest.sound_file_name = None;
            dest.speaker_name = None;
            dest.listener_name = None;
        }
        Some(src) => {
            let mut msg = src.client_message.clone();
            msg.p_name = None;
            msg.p_message = None;
            dest.client_message = msg;
            dest.text_channel = src.text_channel;
            dest.delay = src.delay;
            dest.repeat_count = src.repeat_count;
            dest.sound_file_name = None;
            dest.speaker_name = src.speaker_name.clone();
            dest.listener_name = src.listener_name.clone();
        }
    }
}

/// C: `Sequence_WriteDefaults(source, destination)` — копирует в destination
/// только поля, отмеченные битами `source.modifier_bit_field`.
pub fn sequence_write_defaults(source: &SequenceCommandLine, dest: &mut SequenceCommandLine) {
    let bits = source.modifier_bit_field;
    if bits & SEQUENCE_MODIFIER_EFFECT_BIT != 0 {
        dest.client_message.effect = source.client_message.effect;
    }
    if bits & SEQUENCE_MODIFIER_POSITION_BIT != 0 {
        dest.client_message.x = source.client_message.x;
        dest.client_message.y = source.client_message.y;
    }
    if bits & SEQUENCE_MODIFIER_COLOR_BIT != 0 {
        dest.client_message.r1 = source.client_message.r1;
        dest.client_message.g1 = source.client_message.g1;
        dest.client_message.b1 = source.client_message.b1;
        dest.client_message.a1 = source.client_message.a1;
    }
    if bits & SEQUENCE_MODIFIER_COLOR2_BIT != 0 {
        dest.client_message.r2 = source.client_message.r2;
        dest.client_message.g2 = source.client_message.g2;
        dest.client_message.b2 = source.client_message.b2;
        dest.client_message.a2 = source.client_message.a2;
    }
    if bits & SEQUENCE_MODIFIER_FADEIN_BIT != 0 {
        dest.client_message.fadein = source.client_message.fadein;
    }
    if bits & SEQUENCE_MODIFIER_FADEOUT_BIT != 0 {
        dest.client_message.fadeout = source.client_message.fadeout;
    }
    if bits & SEQUENCE_MODIFIER_HOLDTIME_BIT != 0 {
        dest.client_message.holdtime = source.client_message.holdtime;
    }
    if bits & SEQUENCE_MODIFIER_FXTIME_BIT != 0 {
        dest.client_message.fxtime = source.client_message.fxtime;
    }
    if bits & SEQUENCE_MODIFIER_SPEAKER_BIT != 0 {
        dest.speaker_name = source.speaker_name.clone();
    }
    if bits & SEQUENCE_MODIFIER_LISTENER_BIT != 0 {
        dest.listener_name = source.listener_name.clone();
    }
    if bits & SEQUENCE_MODIFIER_TEXTCHANNEL_BIT != 0 {
        dest.text_channel = source.text_channel;
    }
}

/// C: `Sequence_BakeDefaults(destination, source)` — безусловная заливка
/// clientMessage (сохраняя pName/pMessage назначения), textChannel, speaker, listener.
pub fn sequence_bake_defaults(dest: &mut SequenceCommandLine, source: &SequenceCommandLine) {
    let save_name = dest.client_message.p_name.clone();
    let save_message = dest.client_message.p_message.clone();
    dest.client_message = source.client_message.clone();
    dest.client_message.p_name = save_name;
    dest.client_message.p_message = save_message;
    dest.text_channel = source.text_channel;
    dest.speaker_name = source.speaker_name.clone();
    dest.listener_name = source.listener_name.clone();
}

/// C: `Sequence_CalcEntryDuration`.
pub fn sequence_calc_entry_duration(entry: &SequenceEntry) -> f32 {
    let mut duration = 0.0f32;
    for cmd in &entry.commands {
        duration += cmd.delay;
    }
    duration
}

/// C: `Sequence_DoesEntryContainInfiniteLoop`.
pub fn sequence_does_entry_contain_infinite_loop(entry: &SequenceEntry) -> bool {
    entry.commands.iter().any(|c| c.repeat_count < 0)
}

/// C: `Sequence_IsEntrySafe` — нарастающая сумма delay; `repeat<0` при
/// суммарном `duration <= 0` => небезопасно.
pub fn sequence_is_entry_safe(entry: &SequenceEntry) -> bool {
    let mut duration = 0.0f32;
    for cmd in &entry.commands {
        duration += cmd.delay;
        if cmd.repeat_count < 0 && duration <= 0.0 {
            return false;
        }
    }
    true
}

/// C: `Sequence_CopyCommand` (копия без хвоста списка).
pub fn sequence_copy_command(orig: &SequenceCommandLine) -> SequenceCommandLine {
    orig.clone()
}

/// C: `Sequence_CopyCommandList` — копии всех команд, кроме `SETDEFAULTS`.
pub fn sequence_copy_command_list(list: &[SequenceCommandLine]) -> Vec<SequenceCommandLine> {
    list.iter()
        .filter(|c| c.command_type != E::SetDefaults.as_i32())
        .map(sequence_copy_command)
        .collect()
}

/// C: `Sequence_CreateDefaultsCommand` — synthetic SETDEFAULTS-команда в голову entry:
/// `reset_defaults(file_scope)`, type=SETDEFAULTS, bitfield = effect|position|color|
/// color2|fadein|fadeout|holdtime|fxtime.
pub fn sequence_create_defaults_command(entry: &mut SequenceEntry, file_scope_defaults: &SequenceCommandLine) {
    let mut cmd = SequenceCommandLine::zeroed();
    sequence_reset_defaults(&mut cmd, Some(file_scope_defaults));
    cmd.command_type = E::SetDefaults.as_i32();
    cmd.modifier_bit_field = SEQUENCE_MODIFIER_EFFECT_BIT
        | SEQUENCE_MODIFIER_POSITION_BIT
        | SEQUENCE_MODIFIER_COLOR_BIT
        | SEQUENCE_MODIFIER_COLOR2_BIT
        | SEQUENCE_MODIFIER_FADEIN_BIT
        | SEQUENCE_MODIFIER_FADEOUT_BIT
        | SEQUENCE_MODIFIER_HOLDTIME_BIT
        | SEQUENCE_MODIFIER_FXTIME_BIT;
    entry.commands.push(cmd);
}

/// C: `Sequence_FlattenEntry(entry)` с явным block-scope (в C — глобал).
/// SETDEFAULTS: write в block + type=NOOP. MODIFIER: write в block.
/// POSTMODIFIER: write в предыдущую обычную команду (`last`). Иначе: bake из block, last=cmd.
/// `Err`, если POSTMODIFIER встретился раньше любой обычной команды (в C — краш после лога).
pub fn sequence_flatten_entry(
    entry: &mut SequenceEntry,
    block_defaults: &mut SequenceCommandLine,
) -> Result<(), SequenceParseError> {
    let mut last: Option<usize> = None;
    for i in 0..entry.commands.len() {
        let ct = entry.commands[i].command_type;
        if ct == E::SetDefaults.as_i32() {
            let src = entry.commands[i].clone();
            sequence_write_defaults(&src, block_defaults);
            entry.commands[i].command_type = E::Noop.as_i32();
        } else if ct == E::Modifier.as_i32() {
            let src = entry.commands[i].clone();
            sequence_write_defaults(&src, block_defaults);
        } else if ct == E::PostModifier.as_i32() {
            match last {
                Some(li) => {
                    let src = entry.commands[i].clone();
                    sequence_write_defaults(&src, &mut entry.commands[li]);
                }
                None => {
                    return Err(SequenceParseError {
                        message: "postmodifier without a preceding command".to_string(),
                        line: 0,
                        file_name: entry.file_name.clone(),
                    })
                }
            }
        } else {
            sequence_bake_defaults(&mut entry.commands[i], block_defaults);
            last = Some(i);
        }
    }
    Ok(())
}

// ===========================================================================
// Лексика: IsNameValueChar / IsSymbol / StripComments / Q_atoi / Q_atof
// ===========================================================================

/// C: `Sequence_IsNameValueChar` — alnum или `. - _ / \`.
pub fn sequence_is_name_value_char(ch: u8) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, b'.' | b'-' | b'_' | b'/' | b'\\')
}

/// C: `Sequence_IsSymbol` — `" # $ % , = @ { }`.
pub fn sequence_is_symbol(ch: u8) -> bool {
    matches!(ch, b'"' | b'#' | b'$' | b'%' | b',' | b'=' | b'@' | b'{' | b'}')
}

/// C: `Sequence_StripComments` (байтовая версия). `//` — до `\n`/`\r` (сам перевод
/// строки копируется); `/* */` — вырезается, но `\n`/`\r` внутри сохраняются
/// (номера строк не сдвигаются); остановка на встроенном NUL.
pub fn sequence_strip_comments_bytes(buffer: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(buffer.len());
    let mut read = 0usize;
    while read < buffer.len() {
        let b = buffer[read];
        if b == 0 {
            break;
        }
        if b == b'/' && buffer.get(read + 1) == Some(&b'/') {
            read += 2;
            while read < buffer.len() && buffer[read] != b'\n' && buffer[read] != b'\r' {
                read += 1;
            }
            continue;
        }
        if b == b'/' && buffer.get(read + 1) == Some(&b'*') {
            read += 2;
            while read < buffer.len() && buffer.get(read + 1).is_some() {
                if buffer[read] == b'*' && buffer[read + 1] == b'/' {
                    read += 2;
                    break;
                }
                if buffer[read] == b'\n' || buffer[read] == b'\r' {
                    out.push(buffer[read]);
                }
                read += 1;
            }
            continue;
        }
        out.push(b);
        read += 1;
    }
    out
}

/// C: `Sequence_StripComments` для текста.
pub fn sequence_strip_comments(buffer: &str) -> String {
    String::from_utf8_lossy(&sequence_strip_comments_bytes(buffer.as_bytes())).into_owned()
}

/// C/dedup: `Q_atoi` — префиксное чтение int (как `atoi`): пробелы, знак, цифры.
pub fn q_atoi(s: &str) -> i32 {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && (bytes[i] as char).is_whitespace() {
        i += 1;
    }
    let mut neg = false;
    if i < bytes.len() && (bytes[i] == b'-' || bytes[i] == b'+') {
        neg = bytes[i] == b'-';
        i += 1;
    }
    let mut val: i64 = 0;
    let mut any = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        any = true;
        val = val.saturating_mul(10).saturating_add((bytes[i] - b'0') as i64);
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

/// C/dedup: `Q_atof` — префиксное чтение float (как `strtod`), без валидного префикса => 0.
pub fn q_atof(s: &str) -> f32 {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && (bytes[i] as char).is_whitespace() {
        i += 1;
    }
    let start = i;
    if i < bytes.len() && (bytes[i] == b'-' || bytes[i] == b'+') {
        i += 1;
    }
    let mut any_digit = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        any_digit = true;
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            any_digit = true;
            i += 1;
        }
    }
    if !any_digit {
        return 0.0;
    }
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let mut j = i + 1;
        if j < bytes.len() && (bytes[j] == b'-' || bytes[j] == b'+') {
            j += 1;
        }
        if j < bytes.len() && bytes[j].is_ascii_digit() {
            i = j;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
        }
    }
    s[start..i].parse::<f64>().map(|v| v as f32).unwrap_or(0.0)
}

// ===========================================================================
// Scanner (g_scan / g_lineScan / g_lineNum / g_sequenceParseFileName)
// ===========================================================================

#[allow(dead_code)]
struct Scanner {
    buf: Vec<u8>,
    pos: usize,
    line_num: i32,
    line_scan_pos: usize,
    file_name: String,
    is_global: bool,
}

impl Scanner {
    fn new(buf: Vec<u8>, file_name: String, is_global: bool) -> Self {
        Self { buf, pos: 0, line_num: 1, line_scan_pos: 0, file_name, is_global }
    }

    fn err(&self, message: String) -> SequenceParseError {
        SequenceParseError { message, line: self.line_num, file_name: self.file_name.clone() }
    }

    fn cur(&self) -> u8 {
        self.buf.get(self.pos).copied().unwrap_or(0)
    }

    /// C: `Sequence_SkipWhitespace` -> true, если пересёк хотя бы один `\n`.
    fn skip_whitespace(&mut self) -> bool {
        let mut new_line = false;
        while self.pos < self.buf.len() && (self.buf[self.pos] as char).is_whitespace() {
            if self.buf[self.pos] == b'\n' {
                self.line_scan_pos = self.pos + 1;
                self.line_num += 1;
                new_line = true;
            }
            self.pos += 1;
        }
        new_line
    }

    /// C: `Sequence_GetSymbol` — 0 на EOF (не потребляется).
    fn get_symbol(&mut self) -> u8 {
        self.skip_whitespace();
        let ch = self.cur();
        if ch != 0 {
            self.pos += 1;
        }
        ch
    }

    /// C: `Sequence_GetNameValueString(token, len)`.
    fn get_name_value_string(&mut self, len: usize) -> Result<String, SequenceParseError> {
        self.skip_whitespace();
        if !sequence_is_name_value_char(self.cur()) {
            let found = self.cur() as char;
            if found == '#' || found == '$' {
                return Err(self.err(format!(
                    "Parsing error on line {} of {}.seq: cannot have more than one '{}' per line; '{}' must be at the beginning of the line ONLY",
                    self.line_num, self.file_name, found, found
                )));
            }
            return Err(self.err(format!(
                "Parsing error on line {} of {}.seq: expected name/value, found illegal character '{}'",
                self.line_num, self.file_name, found
            )));
        }
        let mut token: Vec<u8> = Vec::new();
        while sequence_is_name_value_char(self.cur()) && token.len() < len {
            token.push(self.cur());
            self.pos += 1;
        }
        Ok(String::from_utf8_lossy(&token).into_owned())
    }

    /// C: `Sequence_GetToken(token, size)`. Квирк 2: символ потребляет
    /// следующий байт дополнительно (`g_scan++` после копирования).
    fn get_token(&mut self, len: usize) -> Result<String, SequenceParseError> {
        self.skip_whitespace();
        if sequence_is_name_value_char(self.cur()) {
            return self.get_name_value_string(len);
        }
        if !sequence_is_symbol(self.cur()) {
            return Err(self.err(format!(
                "Parsing error on line {} of {}.seq: expected token, found '{}' instead",
                self.line_num,
                self.file_name,
                self.cur() as char
            )));
        }
        let ch = self.cur();
        self.pos += 1;
        if self.pos < self.buf.len() {
            self.pos += 1; // C quirk: безусловный второй инкремент
        }
        Ok((ch as char).to_string())
    }

    /// C: `Sequence_GetLine(line, lineMaxLen)` — до `\n` (не потребляет его).
    fn get_line(&mut self, line_max_len: usize) -> Result<String, SequenceParseError> {
        self.skip_whitespace();
        let start = self.pos;
        let mut end = start;
        while end < self.buf.len() && self.buf[end] != b'\n' {
            end += 1;
        }
        if end >= self.buf.len() {
            return Err(self.err(format!(
                "Syntax Error on line {} of {}.seq: expected sentence definition or '}}', found End-Of-File!",
                self.line_num, self.file_name
            )));
        }
        let line_len = end - start;
        if line_len >= line_max_len {
            return Err(self.err(format!(
                "Syntax Error on line {} of {}.seq: line was too long (was {} chars; max is {} chars)",
                self.line_num,
                self.file_name,
                line_len,
                line_max_len.saturating_sub(1)
            )));
        }
        let line = String::from_utf8_lossy(&self.buf[start..end]).into_owned();
        self.pos = end;
        Ok(line)
    }

    /// C: `Sequence_ReadInt`.
    fn read_int(&mut self) -> Result<i32, SequenceParseError> {
        self.skip_whitespace();
        let s = self.get_name_value_string(MAX_STRING)?;
        Ok(q_atoi(&s))
    }

    /// C: `Sequence_ReadFloat`.
    fn read_float(&mut self) -> Result<f32, SequenceParseError> {
        self.skip_whitespace();
        let s = self.get_name_value_string(MAX_STRING)?;
        Ok(q_atof(&s))
    }

    /// C: `Sequence_ReadString(&dest, temp1024)`.
    fn read_string(&mut self, len: usize) -> Result<String, SequenceParseError> {
        self.skip_whitespace();
        self.get_name_value_string(len)
    }

    /// C: `Sequence_ReadQuotedString(&dest, temp1024)`.
    fn read_quoted_string(&mut self, len: usize) -> Result<String, SequenceParseError> {
        self.skip_whitespace();
        let ch = self.get_symbol();
        if ch != b'"' {
            return Err(self.err(format!(
                "Parsing error on or before line {} of {}.seq: expected quote (\"), found '{}' instead",
                self.line_num, self.file_name, ch as char
            )));
        }
        let mut out: Vec<u8> = Vec::new();
        while self.cur() != 0 && out.len() < len {
            if self.cur() == b'"' {
                break;
            }
            if self.cur() == b'\n' {
                self.line_num += 1;
            }
            out.push(self.cur());
            self.pos += 1;
        }
        if self.pos < self.buf.len() {
            self.pos += 1; // закрывающая кавычка (C: безусловный g_scan++)
        }
        Ok(String::from_utf8_lossy(&out).into_owned())
    }

    /// C: `Sequence_ConfirmCarriageReturnOrSymbol` — true, если пропущен перевод строки.
    fn confirm_carriage_return_or_symbol(&mut self, symbol: u8) -> bool {
        if self.skip_whitespace() {
            return true;
        }
        self.cur() == symbol
    }
}

// ===========================================================================
// Парсерные процедуры уровня entry/line (свободные ф-ии с явным Scanner+Store)
// ===========================================================================

/// C: `Sequence_ReadCommandData(commandEnum, defaults)`.
/// Квирк 1: условие `enum >= EFFECT || enum <= TEXTCHANNEL` в C всегда истинно,
/// поэтому `modifierBitField` ВСЕГДА получает EFFECT_BIT.
fn read_command_data(
    sc: &mut Scanner,
    command_enum: SequenceCommandEnum,
    dest: &mut SequenceCommandLine,
) -> Result<(), SequenceParseError> {
    dest.modifier_bit_field |= SEQUENCE_MODIFIER_EFFECT_BIT; // C: всегда (условие ||)
    match command_enum {
        E::Pause => dest.delay = sc.read_float()?,
        E::FireTargets => dest.fire_target_names = Some(sc.read_quoted_string(1024)?),
        E::KillTargets => dest.kill_target_names = Some(sc.read_quoted_string(1024)?),
        E::Text => dest.client_message.p_message = Some(sc.read_quoted_string(1024)?),
        E::Sound => dest.sound_file_name = Some(sc.read_string(1024)?),
        E::Gosub => dest.client_message.p_name = Some(sc.read_string(1024)?),
        E::Sentence => dest.sentence_name = Some(sc.read_string(1024)?),
        E::Repeat => dest.repeat_count = sc.read_int()?,
        E::ModifierEffect => dest.client_message.effect = sc.read_int()?,
        E::ModifierPosition => {
            dest.client_message.x = sc.read_float()?;
            dest.client_message.y = sc.read_float()?;
        }
        E::ModifierColor => {
            dest.client_message.r1 = sc.read_int()? as u8;
            dest.client_message.g1 = sc.read_int()? as u8;
            dest.client_message.b1 = sc.read_int()? as u8;
            dest.client_message.a1 = 255;
        }
        E::ModifierColor2 => {
            dest.client_message.r2 = sc.read_int()? as u8;
            dest.client_message.g2 = sc.read_int()? as u8;
            dest.client_message.b2 = sc.read_int()? as u8;
            dest.client_message.a2 = 255;
        }
        E::ModifierFadeIn => dest.client_message.fadein = sc.read_float()?,
        E::ModifierFadeOut => dest.client_message.fadeout = sc.read_float()?,
        E::ModifierHoldTime => dest.client_message.holdtime = sc.read_float()?,
        E::ModifierFxTime => dest.client_message.fxtime = sc.read_float()?,
        E::ModifierSpeaker => dest.speaker_name = Some(sc.read_string(1024)?),
        E::ModifierListener => dest.listener_name = Some(sc.read_string(1024)?),
        E::ModifierTextChannel => dest.text_channel = sc.read_int()?,
        other => {
            return Err(sc.err(format!(
                "Internal error caused by line {} of {}.seq: unknown command enum = {}",
                sc.line_num,
                sc.file_name,
                other.as_i32()
            )))
        }
    }
    Ok(())
}

/// C: `Sequence_ParseModifier(defaults)` -> следующий разделитель-символ.
fn parse_modifier(
    sc: &mut Scanner,
    defaults: &mut SequenceCommandLine,
) -> Result<u8, SequenceParseError> {
    let modifier_name = sc.get_name_value_string(MAX_STRING)?;
    let modifier_enum = sequence_get_command_enum_for_name(&modifier_name, T::Modifier);
    if modifier_enum == E::Error {
        return Err(sc.err(format!(
            "Parsing error on line {} of {}.seq: unknown modifier \"{}\"",
            sc.line_num, sc.file_name, modifier_name
        )));
    }
    if !sequence_is_command_a_modifier(modifier_enum) {
        return Err(sc.err(format!(
            "Parsing error on line {} of {}.seq: \"{}\" is a #command, not a $modifier",
            sc.line_num, sc.file_name, modifier_name
        )));
    }
    let delimiter = sc.get_symbol();
    if delimiter != b'=' {
        return Err(sc.err(format!(
            "Parsing error on or after line {} of {}.seq: after modifier \"{}\", expected '=', found '{}'",
            sc.line_num,
            sc.file_name,
            modifier_name,
            delimiter as char
        )));
    }
    read_command_data(sc, modifier_enum, defaults)?;
    if !sc.confirm_carriage_return_or_symbol(b',') {
        return Err(sc.err(format!(
            "Parsing error on line {} of {}.seq: after value(s) for modifier \"{}\", expected ',' or End-Of-Line; found '{}'",
            sc.line_num,
            sc.file_name,
            modifier_name,
            sc.cur() as char
        )));
    }
    Ok(sc.get_symbol())
}

/// C: `Sequence_ParseCommand(newCommandLine)` — работает с командой по индексу.
/// Ветка «команда — модификатор => новая POSTMODIFIER-строка в хвост» сохранена,
/// хотя при lookup только по COMMAND она недостижима (как в C).
fn parse_command(
    sc: &mut Scanner,
    entry: &mut SequenceEntry,
    mut current_idx: usize,
) -> Result<u8, SequenceParseError> {
    let command_name = sc.get_name_value_string(MAX_STRING)?;
    let command_enum = sequence_get_command_enum_for_name(&command_name, T::Command);
    if command_enum == E::Error {
        return Err(sc.err(format!(
            "Parsing error on line {} of {}.seq: unknown command \"{}\"",
            sc.line_num, sc.file_name, command_name
        )));
    }
    if sequence_is_command_a_modifier(command_enum) {
        let mut modifier = SequenceCommandLine::zeroed();
        modifier.command_type = E::PostModifier.as_i32();
        entry.commands.push(modifier);
        current_idx = entry.commands.len() - 1;
    }
    let ch = sc.get_symbol();
    if ch != b'=' {
        return Err(sc.err(format!(
            "Parsing error on or before line {} of {}.seq: after command \"{}\", expected '=', found '{}'",
            sc.line_num,
            sc.file_name,
            command_name,
            ch as char
        )));
    }
    read_command_data(sc, command_enum, &mut entry.commands[current_idx])?;
    Ok(sc.get_symbol())
}

/// C: `Sequence_ParseCommandLine(entry)`.
fn parse_command_line(
    sc: &mut Scanner,
    entry: &mut SequenceEntry,
    block_defaults: &SequenceCommandLine,
) -> Result<u8, SequenceParseError> {
    let mut new_line = SequenceCommandLine::zeroed();
    sequence_reset_defaults(&mut new_line, Some(block_defaults));
    entry.commands.push(new_line);
    let idx = entry.commands.len() - 1;
    let mut symbol = parse_command(sc, entry, idx)?;
    while symbol == b',' {
        symbol = parse_command(sc, entry, idx)?;
    }
    Ok(symbol)
}

/// C: `Sequence_ParseMacro(entry)` — `@target` читается как GOSUB-данные в новую строку.
fn parse_macro(
    sc: &mut Scanner,
    entry: &mut SequenceEntry,
    block_defaults: &SequenceCommandLine,
) -> Result<u8, SequenceParseError> {
    let mut new_line = SequenceCommandLine::zeroed();
    sequence_reset_defaults(&mut new_line, Some(block_defaults));
    entry.commands.push(new_line);
    let idx = entry.commands.len() - 1;
    read_command_data(sc, E::Gosub, &mut entry.commands[idx])?;
    let mut symbol = sc.get_symbol();
    while symbol == b',' {
        symbol = parse_command(sc, entry, idx)?;
    }
    Ok(symbol)
}

/// C: `Sequence_ParseModifierLine(entry, modifierType)`.
/// Ветка `Command` выделяет новую MODIFIER-строку в entry (в C недостинима из
/// `ParseLine`, но сохранена); ветка `Modifier` пишет в file-scope defaults.
fn parse_modifier_line(
    sc: &mut Scanner,
    store: &mut SequenceStore,
    entry: &mut SequenceEntry,
    modifier_type: SequenceCommandType,
) -> Result<u8, SequenceParseError> {
    let mut delimiter = b',';
    while delimiter == b',' {
        match modifier_type {
            T::Command => {
                let mut new_line = SequenceCommandLine::zeroed();
                new_line.command_type = E::Modifier.as_i32();
                entry.commands.push(new_line);
                let last = entry.commands.len() - 1;
                delimiter = parse_modifier(sc, &mut entry.commands[last])?;
            }
            T::Modifier => {
                delimiter = parse_modifier(sc, &mut store.file_scope_defaults)?;
            }
        }
    }
    Ok(delimiter)
}

/// C: `Sequence_ParseLine(start, entry)`.
fn parse_line(
    sc: &mut Scanner,
    store: &mut SequenceStore,
    entry: &mut SequenceEntry,
    start: u8,
) -> Result<u8, SequenceParseError> {
    match start {
        b'#' => {
            let block = store.block_scope_defaults.clone();
            parse_command_line(sc, entry, &block)
        }
        b'$' => parse_modifier_line(sc, store, entry, T::Modifier),
        b'@' => {
            let block = store.block_scope_defaults.clone();
            parse_macro(sc, entry, &block)
        }
        _ => Err(sc.err(format!(
            "Parsing error on line {} of {}.seq: line must begin with either '#' (command) or '$' (modifier); found '{}'",
            sc.line_num,
            sc.file_name,
            start as char
        ))),
    }
}

/// C: `Sequence_ParseEntry`.
fn parse_entry(sc: &mut Scanner, store: &mut SequenceStore) -> Result<u8, SequenceParseError> {
    let token = sc.get_name_value_string(MAX_STRING)?;
    let symbol = sc.get_symbol();
    if symbol != b'{' {
        return Err(sc.err(format!(
            "Parsing error on line {} of {}.seq: expected '{{' to start a\n new entry block; found '{}' instead!",
            sc.line_num,
            sc.file_name,
            symbol as char
        )));
    }
    let file_defaults = store.file_scope_defaults.clone();
    sequence_reset_defaults(&mut store.block_scope_defaults, Some(&file_defaults));
    let mut entry = SequenceEntry {
        file_name: sc.file_name.clone(),
        entry_name: token,
        commands: Vec::new(),
        is_global: sc.is_global,
    };
    let fd = store.file_scope_defaults.clone();
    sequence_create_defaults_command(&mut entry, &fd);

    let mut symbol = sc.get_symbol();
    while symbol != b'}' {
        symbol = parse_line(sc, store, &mut entry, symbol)?;
    }
    if !entry.is_safe() {
        let name = entry.entry_name.clone();
        return Err(sc.err(format!(
            "Logic error in file {}.seq before line {}: execution of entry \"%{}\" would cause an infinite loop!",
            sc.file_name, sc.line_num, name
        )));
    }
    store.entries.insert(0, entry); // C: prepend в g_sequenceList
    Ok(sc.get_symbol())
}

/// C: отсечение суффикса группы: от конца назад до первой alpha/`_`, отрезать после неё
/// (`CT_ALERT10` -> `CT_ALERT`). В C при полном отсутствии alpha — выход за буфер;
/// здесь пустая группа (guard).
fn strip_sentence_group_suffix(full_group: &str) -> String {
    let bytes = full_group.as_bytes();
    let mut cut = 0usize;
    let mut i = bytes.len();
    while i > 0 {
        i -= 1;
        if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
            cut = i + 1;
            break;
        }
    }
    full_group[..cut].to_string()
}

/// C: `Sequence_ParseSentenceLine` -> true на `}`.
fn parse_sentence_line(sc: &mut Scanner, store: &mut SequenceStore) -> Result<bool, SequenceParseError> {
    let full_group = sc.get_token(64)?;
    if full_group.starts_with('}') {
        return Ok(true);
    }
    let group_name = strip_sentence_group_suffix(&full_group);
    let mut data = sc.get_line(1024)?;
    if data.ends_with('\n') || data.ends_with('\r') {
        data.pop();
    }
    store.add_sentence_to_group(&group_name, &data, sc.is_global);
    Ok(false)
}

/// C: `Sequence_ParseSentenceBlock`.
fn parse_sentence_block(sc: &mut Scanner, store: &mut SequenceStore) -> Result<u8, SequenceParseError> {
    let ch = sc.get_symbol();
    if ch != b'{' {
        return Err(sc.err(format!(
            "Parsing error on line {} of {}.seq: expected '{{' to start a\n new sentence block; found '{}' instead!",
            sc.line_num,
            sc.file_name,
            ch as char
        )));
    }
    let mut end = false;
    while !end {
        end = parse_sentence_line(sc, store)?;
    }
    Ok(sc.get_symbol())
}

/// C: `Sequence_ParseGlobalDataBlock` — только тип `Sentences`.
fn parse_global_data_block(sc: &mut Scanner, store: &mut SequenceStore) -> Result<u8, SequenceParseError> {
    let token = sc.get_name_value_string(MAX_STRING)?;
    if !token.eq_ignore_ascii_case("Sentences") {
        return Err(sc.err(format!(
            "Syntax error in file {}.seq on line {}: found global data block symbol '!' with unknown data type \"{}\"",
            sc.file_name, sc.line_num, token
        )));
    }
    parse_sentence_block(sc, store)
}

// ===========================================================================
// Детерминированный RNG — stand-in для Com_RandomLong (dedup)
// ===========================================================================

/// Локальный xorshift64*-генератор, stand-in движкового `Com_RandomLong`
/// (dedup: в движке настоящий RNG свой). Для продакшна пробрасывать движковый.
#[derive(Debug, Clone)]
pub struct SimpleRng {
    state: u64,
}

impl SimpleRng {
    pub fn new(seed: u64) -> Self {
        Self { state: if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed } }
    }
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// Аналог `Com_RandomLong(min, max)` включительно; при `max <= min` возвращает `min`.
    pub fn random_long(&mut self, min: i32, max: i32) -> i32 {
        if max <= min {
            return min;
        }
        let span = (max as i64 - min as i64 + 1) as u64;
        min + (self.next_u64() % span) as i32
    }
}

impl Default for SimpleRng {
    fn default() -> Self {
        Self::new(0x853c_49e6_748f_ea9b)
    }
}

// ===========================================================================
// SequenceStore — свёртка глобалов Sequence.c
// ===========================================================================

/// Хранилище загруженных `.seq` данных (аналог глобалов `Sequence.c`).
#[derive(Debug, Clone, Default)]
pub struct SequenceStore {
    /// C: `g_sequenceList` (голова = самый свежий entry).
    pub entries: Vec<SequenceEntry>,
    /// C: `g_sentenceGroupList` (порядок добавления — в хвост).
    pub sentence_groups: Vec<SentenceGroupEntry>,
    /// C: `g_nonGlobalSentences` — счётчик добавленных минус purged предложений
    /// (инкремент на каждое добавление, включая глобальные).
    pub non_global_sentences: u32,
    /// C: `g_fileScopeDefaults`.
    pub file_scope_defaults: SequenceCommandLine,
    /// C: `g_blockScopeDefaults` (остаток после парсинга участвует в flatten).
    pub block_scope_defaults: SequenceCommandLine,
}

impl SequenceStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// C: `Sequence_Get(fileName, entryName)` — `file_name=None` = любой файл;
    /// сравнение case-insensitive, сканирование с головы списка.
    pub fn get<'a>(&'a self, file_name: Option<&str>, entry_name: &str) -> Option<&'a SequenceEntry> {
        self.entries.iter().find(|e| {
            (file_name.is_none()
                || file_name.map(|f| f.eq_ignore_ascii_case(&e.file_name)).unwrap_or(false))
                && entry_name.eq_ignore_ascii_case(&e.entry_name)
        })
    }

    /// C: `Sequence_GetEntryForName(entryName)`.
    pub fn get_entry_for_name<'a>(&'a self, entry_name: &str) -> Option<&'a SequenceEntry> {
        self.entries.iter().find(|e| entry_name.eq_ignore_ascii_case(&e.entry_name))
    }

    /// C: `Sequence_FindSentenceGroup(groupName)`.
    pub fn find_sentence_group<'a>(&'a self, group_name: &str) -> Option<&'a SentenceGroupEntry> {
        self.sentence_groups.iter().find(|g| group_name.eq_ignore_ascii_case(&g.group_name))
    }

    fn find_sentence_group_idx(&self, group_name: &str) -> Option<usize> {
        self.sentence_groups.iter().position(|g| group_name.eq_ignore_ascii_case(&g.group_name))
    }

    /// C: `Sequence_AddSentenceGroup(groupName)` — append в хвост.
    /// Возвращает индекс группы (в C — указатель).
    pub fn add_sentence_group(&mut self, group_name: &str) -> usize {
        self.sentence_groups.push(SentenceGroupEntry {
            group_name: group_name.to_string(),
            num_sentences: 0,
            sentences: Vec::new(),
        });
        self.sentence_groups.len() - 1
    }

    /// C: `Sequence_AddSentenceToGroup(groupName, data)` (+ явный `is_global`
    /// из контекста парсинга файла).
    pub fn add_sentence_to_group(&mut self, group_name: &str, data: &str, is_global: bool) {
        let idx = match self.find_sentence_group_idx(group_name) {
            Some(i) => i,
            None => self.add_sentence_group(group_name),
        };
        let index = self.non_global_sentences;
        self.non_global_sentences = self.non_global_sentences.wrapping_add(1);
        let group = &mut self.sentence_groups[idx];
        group.sentences.push(SentenceEntry { data: data.to_string(), is_global, index });
        group.num_sentences += 1;
    }

    /// C: `Sequence_GetSentenceByIndex(index)` — алгоритм дословно:
    /// нарастающий счётчик по группам; внутри группы — поиск по `index`.
    pub fn get_sentence_by_index(&self, index: u32) -> Option<&SentenceEntry> {
        let mut sentence_count: u32 = 0;
        for group in &self.sentence_groups {
            sentence_count = sentence_count.wrapping_add(group.num_sentences);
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

    /// C: `Sequence_PickSentence(groupName, pickMethod, &picked)`.
    /// `pick_method` игнорируется (как в C); `rng(min,max)` — движковый
    /// `Com_RandomLong`. Нет группы (или пустая — в C там UB на `RandomLong(0,-1)`)
    /// => `None`, `picked=0`.
    pub fn pick_sentence<'a>(
        &'a self,
        group_name: &str,
        _pick_method: i32,
        picked: Option<&mut i32>,
        rng: &mut dyn FnMut(i32, i32) -> i32,
    ) -> Option<&'a SentenceEntry> {
        let group = self.find_sentence_group(group_name);
        let (picked_idx, sentence) = match group {
            Some(g) if g.num_sentences > 0 => {
                let max = g.num_sentences as i32 - 1;
                let raw = rng(0, max);
                let picked_idx = raw.clamp(0, max) as u32;
                (picked_idx, g.sentences.get(picked_idx as usize))
            }
            _ => (0, None),
        };
        if let Some(p) = picked {
            *p = picked_idx as i32;
        }
        sentence
    }

    /// C: `Sequence_ExpandGosubsForEntry` для entry по индексу в [`entries`](Self::entries).
    /// Возвращает `!foundGosubs` (как в C). Госub-строка остаётся на месте
    /// (с обнулённым `p_name`), копии команд под-entries (без SETDEFAULTS)
    /// вставляются СРАЗУ ПОСЛЕ неё; вложенные gosub внутри копий этим проходом
    /// не разворачиваются (как в C). Ошибки: self-gosub, неизвестный entry.
    pub fn expand_gosubs_for_entry(&mut self, entry_index: usize) -> Result<bool, SequenceParseError> {
        if entry_index >= self.entries.len() {
            return Err(SequenceParseError {
                message: format!("entry index {} out of range", entry_index),
                line: 0,
                file_name: String::new(),
            });
        }
        let entry_name = self.entries[entry_index].entry_name.clone();
        let file_name = self.entries[entry_index].file_name.clone();
        let mut found_gosubs = false;
        let mut i = 0usize;
        while i < self.entries[entry_index].commands.len() {
            let p_name = match self.entries[entry_index].commands[i].client_message.p_name.clone() {
                Some(p) => p,
                None => {
                    i += 1;
                    continue;
                }
            };
            if p_name.eq_ignore_ascii_case(&entry_name) {
                return Err(SequenceParseError {
                    message: format!("Error in {}.seq: entry \"{}\" gosubs itself!", file_name, entry_name),
                    line: 0,
                    file_name: file_name.clone(),
                });
            }
            let gosub_idx = match self.entries.iter().position(|e| p_name.eq_ignore_ascii_case(&e.entry_name)) {
                Some(idx) => idx,
                None => {
                    return Err(SequenceParseError {
                        message: format!(
                            "Error in {}.seq: Gosub in entry \"{}\" specified unknown entry \"{}\"",
                            file_name, entry_name, p_name
                        ),
                        line: 0,
                        file_name: file_name.clone(),
                    })
                }
            };
            found_gosubs = true;
            let copy_list = sequence_copy_command_list(&self.entries[gosub_idx].commands);
            self.entries[entry_index].commands[i].client_message.p_name = None;
            if copy_list.is_empty() {
                i += 1;
            } else {
                let n = copy_list.len();
                for (off, cmd) in copy_list.into_iter().enumerate() {
                    self.entries[entry_index].commands.insert(i + 1 + off, cmd);
                }
                i += 1 + n;
            }
        }
        Ok(!found_gosubs)
    }

    /// Удобный поиск первого entry по имени + [`expand_gosubs_for_entry`](Self::expand_gosubs_for_entry).
    pub fn expand_gosubs_for_entry_named(&mut self, entry_name: &str) -> Result<bool, SequenceParseError> {
        match self.entries.iter().position(|e| entry_name.eq_ignore_ascii_case(&e.entry_name)) {
            Some(idx) => self.expand_gosubs_for_entry(idx),
            None => Err(SequenceParseError {
                message: format!("unknown entry \"{}\"", entry_name),
                line: 0,
                file_name: String::new(),
            }),
        }
    }

    /// C: `Sequence_ExpandAllGosubs` — в C это NO-OP (`isComplete=true` перед
    /// `while(!isComplete)`), сохранено дословно (квирк 3). Для фактического
    /// разворачивания вызывать [`expand_gosubs_for_entry`](Self::expand_gosubs_for_entry)
    /// по entry (цикл проходов — на совести интегратора, см. NEEDS).
    pub fn expand_all_gosubs(&mut self) {
        let is_complete = true;
        if !is_complete {
            // C: while( !isComplete ) — никогда не выполняется.
            unreachable!()
        }
    }

    /// C: `Sequence_FlattenAllEntries` — block-scope defaults общий по всем
    /// entries (остаток от парсинга), порядок — как в `entries`.
    pub fn flatten_all_entries(&mut self) -> Result<(), SequenceParseError> {
        let mut block = std::mem::take(&mut self.block_scope_defaults);
        let mut result = Ok(());
        for idx in 0..self.entries.len() {
            // entry и block — разные объекты, но оба поля self: вынимаем entry.
            let mut entry = std::mem::take(&mut self.entries[idx]);
            result = sequence_flatten_entry(&mut entry, &mut block);
            self.entries[idx] = entry;
            if result.is_err() {
                break;
            }
        }
        self.block_scope_defaults = block;
        result
    }

    /// C: `Sequence_ParseBuffer(buffer, size)` — файл уже в памяти.
    pub fn parse_buffer(
        &mut self,
        file_name: &str,
        is_global: bool,
        buffer: &str,
    ) -> Result<(), SequenceParseError> {
        let stripped = sequence_strip_comments_bytes(buffer.as_bytes());
        let mut sc = Scanner::new(stripped, file_name.to_string(), is_global);
        sequence_reset_defaults(&mut self.file_scope_defaults, None);
        let mut symbol = sc.get_symbol();
        while symbol != 0 {
            match symbol {
                b'$' => loop {
                    symbol = parse_modifier(&mut sc, &mut self.file_scope_defaults)?;
                    if symbol != b',' {
                        break;
                    }
                },
                b'%' => symbol = parse_entry(&mut sc, self)?,
                b'!' => symbol = parse_global_data_block(&mut sc, self)?,
                other => {
                    return Err(sc.err(format!(
                        "Parsing error on line {} of {}.seq: At file scope, lines must begin with '$' (modifier) or '%' (entry block) or '!' (sentence / global data block); found '{}'",
                        sc.line_num,
                        sc.file_name,
                        other as char
                    )))
                }
            }
        }
        self.expand_all_gosubs();
        self.flatten_all_entries()
    }

    /// C: `Sequence_ParseFile(fileName, isGlobal)` — читает `sequences/<file>.seq`
    /// через `loader(path)`; нет файла => тихий `Ok` (как `if (!buffer) return`).
    pub fn parse_file(
        &mut self,
        file_name: &str,
        is_global: bool,
        loader: &dyn Fn(&str) -> Option<Vec<u8>>,
    ) -> Result<(), SequenceParseError> {
        let path = format!("sequences/{}.seq", file_name);
        match loader(&path) {
            None => Ok(()),
            Some(bytes) => {
                let text = String::from_utf8_lossy(&bytes).into_owned();
                self.parse_buffer(file_name, is_global, &text)
            }
        }
    }

    /// C: `Sequence_Init` — парсит файл `global` как глобальный.
    pub fn init(&mut self, loader: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<(), SequenceParseError> {
        self.parse_file("global", true, loader)
    }

    /// C: `Sequence_PurgeEntries(purgeGlobals)`.
    pub fn purge_entries(&mut self, purge_globals: bool) {
        self.entries.retain(|e| e.is_global && !purge_globals);
        for group in &mut self.sentence_groups {
            let before = group.sentences.len();
            group.sentences.retain(|s| s.is_global && !purge_globals);
            let removed = (before - group.sentences.len()) as u32;
            group.num_sentences -= removed;
            self.non_global_sentences = self.non_global_sentences.wrapping_sub(removed);
        }
        self.sentence_groups.retain(|g| g.num_sentences > 0);
    }

    /// C: `Sequence_OnLevelLoad(mapName)` — purge не-глобалов + parse `sequences/<map>.seq`.
    pub fn on_level_load(
        &mut self,
        map_name: &str,
        loader: &dyn Fn(&str) -> Option<Vec<u8>>,
    ) -> Result<(), SequenceParseError> {
        self.purge_entries(false);
        self.parse_file(map_name, false, loader)
    }
}

// ===========================================================================
// Тесты
// ===========================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd_with_bits(bits: i32) -> SequenceCommandLine {
        let mut c = SequenceCommandLine::zeroed();
        c.modifier_bit_field = bits;
        c.client_message.effect = 7;
        c.client_message.x = 1.0;
        c.client_message.y = 2.0;
        c.client_message.r1 = 10;
        c.client_message.g1 = 11;
        c.client_message.b1 = 12;
        c.client_message.a1 = 13;
        c.client_message.r2 = 20;
        c.client_message.g2 = 21;
        c.client_message.b2 = 22;
        c.client_message.a2 = 23;
        c.client_message.fadein = 0.3;
        c.client_message.fadeout = 0.4;
        c.client_message.holdtime = 0.5;
        c.client_message.fxtime = 0.6;
        c.speaker_name = Some("spk".to_string());
        c.listener_name = Some("lst".to_string());
        c.text_channel = 4;
        c
    }

    #[test]
    fn enum_values_and_bits_match_c() {
        assert_eq!(E::Error.as_i32(), -1);
        assert_eq!(E::Pause.as_i32(), 0);
        assert_eq!(E::Noop.as_i32(), 11);
        assert_eq!(E::ModifierEffect.as_i32(), 12);
        assert_eq!(E::ModifierTextChannel.as_i32(), 22);
        assert_eq!(SequenceCommandEnum::from_i32(22), Some(E::ModifierTextChannel));
        assert_eq!(SequenceCommandEnum::from_i32(-1), Some(E::Error));
        assert_eq!(SequenceCommandEnum::from_i32(23), None);
        assert!(E::ModifierEffect.is_modifier_value_range());
        assert!(!E::Pause.is_modifier_value_range());
        assert_eq!(SEQUENCE_MODIFIER_EFFECT_BIT, 2);
        assert_eq!(SEQUENCE_MODIFIER_POSITION_BIT, 4);
        assert_eq!(SEQUENCE_MODIFIER_TEXTCHANNEL_BIT, 2048);
        assert_eq!(T::Command.as_i32(), 0);
        assert_eq!(T::Modifier.as_i32(), 1);
    }

    #[test]
    fn mapping_table_lookups() {
        assert_eq!(SEQUENCE_COMMAND_MAPPING_TABLE.len(), 23);
        assert_eq!(sequence_get_command_enum_for_name("pause", T::Command), E::Pause);
        assert_eq!(sequence_get_command_enum_for_name("PAUSE", T::Command), E::Pause);
        assert_eq!(sequence_get_command_enum_for_name("effect", T::Modifier), E::ModifierEffect);
        assert_eq!(sequence_get_command_enum_for_name("effect", T::Command), E::Error);
        // имя в таблице для TEXTCHANNEL — "channel", не "textchannel"
        assert_eq!(sequence_get_command_enum_for_name("channel", T::Modifier), E::ModifierTextChannel);
        assert_eq!(sequence_get_command_enum_for_name("textchannel", T::Modifier), E::Error);
        assert_eq!(sequence_get_command_enum_for_name("bogus", T::Command), E::Error);
        assert!(sequence_is_command_a_modifier(E::ModifierFadeIn));
        assert!(!sequence_is_command_a_modifier(E::Text));
        assert!(!sequence_is_command_a_modifier(E::Modifier)); // псевдо-команда, тип COMMAND
        assert!(!sequence_is_command_a_modifier(E::Error));
    }

    #[test]
    fn reset_defaults_none_applies_default_message_and_keeps_other_fields() {
        let mut dest = SequenceCommandLine::zeroed();
        dest.command_type = 77;
        dest.sentence_name = Some("keep".to_string());
        dest.fire_target_names = Some("keep2".to_string());
        dest.modifier_bit_field = 99;
        dest.sound_file_name = Some("old.wav".to_string());
        dest.speaker_name = Some("old".to_string());
        sequence_reset_defaults(&mut dest, None);
        let m = &dest.client_message;
        assert_eq!(m.effect, 0);
        assert_eq!((m.r1, m.g1, m.b1, m.a1), (255, 255, 255, 255)); // -1 -> byte
        assert_eq!((m.r2, m.g2, m.b2, m.a2), (255, 255, 255, 255));
        assert_eq!((m.x, m.y), (0.5, 0.5));
        assert_eq!((m.fadein, m.fadeout, m.holdtime, m.fxtime), (0.2, 0.2, 1.6, 1.0));
        assert_eq!(dest.text_channel, 0);
        assert_eq!(dest.delay, 0.0);
        assert_eq!(dest.repeat_count, 0);
        assert_eq!(dest.sound_file_name, None);
        assert_eq!(dest.speaker_name, None);
        // C-квирк: эти поля reset не трогает
        assert_eq!(dest.command_type, 77);
        assert_eq!(dest.sentence_name.as_deref(), Some("keep"));
        assert_eq!(dest.fire_target_names.as_deref(), Some("keep2"));
        assert_eq!(dest.modifier_bit_field, 99);
    }

    #[test]
    fn reset_defaults_from_source() {
        let mut src = cmd_with_bits(0);
        src.delay = 3.5;
        src.repeat_count = 2;
        src.client_message.p_name = Some("gosubx".to_string());
        src.client_message.p_message = Some("msg".to_string());
        src.sound_file_name = Some("s.wav".to_string());
        src.sentence_name = Some("keep-src".to_string());
        let mut dest = SequenceCommandLine::zeroed();
        dest.sentence_name = Some("dest-keep".to_string());
        sequence_reset_defaults(&mut dest, Some(&src));
        assert_eq!(dest.delay, 3.5);
        assert_eq!(dest.repeat_count, 2);
        assert_eq!(dest.text_channel, 4);
        assert_eq!(dest.client_message.fadein, 0.3);
        assert_eq!(dest.client_message.p_name, None);
        assert_eq!(dest.client_message.p_message, None);
        assert_eq!(dest.sound_file_name, None);
        assert_eq!(dest.speaker_name.as_deref(), Some("spk"));
        assert_eq!(dest.listener_name.as_deref(), Some("lst"));
        assert_eq!(dest.sentence_name.as_deref(), Some("dest-keep")); // не копируется
    }

    #[test]
    fn write_defaults_copies_only_flagged_fields() {
        let src = cmd_with_bits(
            SEQUENCE_MODIFIER_EFFECT_BIT | SEQUENCE_MODIFIER_FADEIN_BIT | SEQUENCE_MODIFIER_SPEAKER_BIT,
        );
        let mut dest = SequenceCommandLine::zeroed();
        sequence_write_defaults(&src, &mut dest);
        assert_eq!(dest.client_message.effect, 7);
        assert_eq!(dest.client_message.fadein, 0.3);
        assert_eq!(dest.speaker_name.as_deref(), Some("spk"));
        // не отмеченные битами — не тронуты
        assert_eq!(dest.client_message.x, 0.0);
        assert_eq!(dest.client_message.holdtime, 0.0);
        assert_eq!(dest.listener_name, None);
        assert_eq!(dest.text_channel, 0);
    }

    #[test]
    fn write_defaults_all_bits() {
        let all = SEQUENCE_MODIFIER_EFFECT_BIT
            | SEQUENCE_MODIFIER_POSITION_BIT
            | SEQUENCE_MODIFIER_COLOR_BIT
            | SEQUENCE_MODIFIER_COLOR2_BIT
            | SEQUENCE_MODIFIER_FADEIN_BIT
            | SEQUENCE_MODIFIER_FADEOUT_BIT
            | SEQUENCE_MODIFIER_HOLDTIME_BIT
            | SEQUENCE_MODIFIER_FXTIME_BIT
            | SEQUENCE_MODIFIER_SPEAKER_BIT
            | SEQUENCE_MODIFIER_LISTENER_BIT
            | SEQUENCE_MODIFIER_TEXTCHANNEL_BIT;
        let src = cmd_with_bits(all);
        let mut dest = SequenceCommandLine::zeroed();
        sequence_write_defaults(&src, &mut dest);
        assert_eq!((dest.client_message.x, dest.client_message.y), (1.0, 2.0));
        assert_eq!((dest.client_message.r1, dest.client_message.a2), (10, 23));
        assert_eq!(dest.client_message.fxtime, 0.6);
        assert_eq!(dest.listener_name.as_deref(), Some("lst"));
        assert_eq!(dest.text_channel, 4);
    }

    #[test]
    fn bake_defaults_preserves_name_and_message() {
        let mut src = cmd_with_bits(0);
        src.delay = 9.0;
        let mut dest = SequenceCommandLine::zeroed();
        dest.client_message.p_name = Some("myentry".to_string());
        dest.client_message.p_message = Some("hi".to_string());
        dest.delay = 1.0;
        sequence_bake_defaults(&mut dest, &src);
        assert_eq!(dest.client_message.p_name.as_deref(), Some("myentry"));
        assert_eq!(dest.client_message.p_message.as_deref(), Some("hi"));
        assert_eq!(dest.client_message.effect, 7);
        assert_eq!(dest.text_channel, 4);
        assert_eq!(dest.speaker_name.as_deref(), Some("spk"));
        assert_eq!(dest.delay, 1.0); // bake delay не копирует
    }

    #[test]
    fn char_classes_match_c() {
        for c in b"aA09.-_/\\".iter().copied() {
            assert!(sequence_is_name_value_char(c), "{}", c as char);
        }
        for c in [b' ', b'"', b'#', b'$', b',', b'=', b'@', b'{', b'}', b'\n', 0] {
            assert!(!sequence_is_name_value_char(c), "{}", c as char);
        }
        for c in b"\"#$%,=@{}".iter().copied() {
            assert!(sequence_is_symbol(c), "{}", c as char);
        }
        for c in [b'a', b'.', b'\n', 0] {
            assert!(!sequence_is_symbol(c));
        }
    }

    #[test]
    fn q_atoi_atof_prefix_semantics() {
        assert_eq!(q_atoi("255"), 255);
        assert_eq!(q_atoi("-12abc"), -12);
        assert_eq!(q_atoi("1.5"), 1);
        assert_eq!(q_atoi("abc"), 0);
        assert_eq!(q_atoi(""), 0);
        assert_eq!(q_atof("1.5"), 1.5);
        assert_eq!(q_atof("-0.25x"), -0.25);
        assert_eq!(q_atof("2"), 2.0);
        assert_eq!(q_atof(".5"), 0.5);
        assert_eq!(q_atof("abc"), 0.0);
        assert_eq!(q_atof("1e2"), 100.0);
    }

    #[test]
    fn strip_comments_line_and_block() {
        let src = "a // comment\nb /* multi\nline */ c\nd/e\n";
        let out = sequence_strip_comments(src);
        // // вырезана до \n; блочный комментарий: остался только его \n
        assert_eq!(out, "a \nb \n c\nd/e\n");
        // C-квирк: цикл `while(*read && read[1])` выходит на последнем символе
        // незакрытого комментария, и внешний цикл копирует его как обычный.
        assert_eq!(sequence_strip_comments("/* unterminated"), "d");
        assert_eq!(sequence_strip_comments("x /* y"), "x y");
        assert_eq!(sequence_strip_comments("plain"), "plain");
    }

    #[test]
    fn entry_duration_and_safety() {
        let mut e = SequenceEntry::default();
        let mut a = SequenceCommandLine::zeroed();
        a.delay = 0.5;
        let mut b = SequenceCommandLine::zeroed();
        b.delay = 0.25;
        b.repeat_count = -1;
        e.commands = vec![a, b];
        assert_eq!(e.duration(), 0.75);
        assert!(e.contains_infinite_loop());
        assert!(e.is_safe()); // нарастающе 0.75 > 0 до repeat

        let mut e2 = SequenceEntry::default();
        let mut c = SequenceCommandLine::zeroed();
        c.repeat_count = -1; // delay 0 => cumulative 0
        e2.commands = vec![c];
        assert!(e2.contains_infinite_loop());
        assert!(!e2.is_safe());
        assert!(!SequenceEntry::default().is_safe() == false);
    }

    #[test]
    fn copy_command_list_skips_setdefaults() {
        let mut a = SequenceCommandLine::zeroed();
        a.command_type = E::SetDefaults.as_i32();
        let mut b = SequenceCommandLine::zeroed();
        b.delay = 1.0;
        let list = vec![a, b];
        let copied = sequence_copy_command_list(&list);
        assert_eq!(copied.len(), 1);
        assert_eq!(copied[0].delay, 1.0);
    }

    #[test]
    fn flatten_postmodifier_without_preceding_is_error() {
        let mut e = SequenceEntry::default();
        let mut pm = SequenceCommandLine::zeroed();
        pm.command_type = E::PostModifier.as_i32();
        pm.modifier_bit_field = SEQUENCE_MODIFIER_EFFECT_BIT;
        pm.client_message.effect = 5;
        e.commands = vec![pm];
        let mut block = SequenceCommandLine::zeroed();
        assert!(sequence_flatten_entry(&mut e, &mut block).is_err());
    }

    #[test]
    fn flatten_postmodifier_writes_into_last_command() {
        let mut e = SequenceEntry::default();
        let mut text = SequenceCommandLine::zeroed();
        text.client_message.p_message = Some("hi".to_string());
        let mut pm = SequenceCommandLine::zeroed();
        pm.command_type = E::PostModifier.as_i32();
        pm.modifier_bit_field = SEQUENCE_MODIFIER_EFFECT_BIT;
        pm.client_message.effect = 42;
        e.commands = vec![text, pm];
        let mut block = SequenceCommandLine::zeroed();
        sequence_reset_defaults(&mut block, None);
        sequence_flatten_entry(&mut e, &mut block).unwrap();
        assert_eq!(e.commands[0].client_message.effect, 42);
        assert_eq!(e.commands[0].client_message.p_message.as_deref(), Some("hi"));
    }

    const SAMPLE: &str = "\
// a comment
$fadein=0.25
%intro
{
#pause=0.5
#text=\"hello world\"
#sound=weapons/test.wav
}
";

    #[test]
    fn parse_buffer_basic_entry_and_flatten() {
        let mut store = SequenceStore::new();
        store.parse_buffer("test", false, SAMPLE).unwrap();
        assert_eq!(store.entries.len(), 1);
        let e = &store.entries[0];
        assert_eq!(e.entry_name, "intro");
        assert_eq!(e.file_name, "test");
        assert!(!e.is_global);
        // SETDEFAULTS synthetic + 3 команды; setdefaults после flatten — NOOP
        assert_eq!(e.commands.len(), 4);
        assert_eq!(e.commands[0].command_type, E::Noop.as_i32());
        assert_eq!(e.commands[0].client_message.fadein, 0.25);
        assert_eq!(
            e.commands[0].modifier_bit_field,
            SEQUENCE_MODIFIER_EFFECT_BIT
                | SEQUENCE_MODIFIER_POSITION_BIT
                | SEQUENCE_MODIFIER_COLOR_BIT
                | SEQUENCE_MODIFIER_COLOR2_BIT
                | SEQUENCE_MODIFIER_FADEIN_BIT
                | SEQUENCE_MODIFIER_FADEOUT_BIT
                | SEQUENCE_MODIFIER_HOLDTIME_BIT
                | SEQUENCE_MODIFIER_FXTIME_BIT
        );
        let pause = &e.commands[1];
        assert_eq!(pause.command_type, 0); // memset-квирк
        assert_eq!(pause.delay, 0.5);
        assert_eq!(pause.client_message.fadein, 0.25); // baked из file-scope
        assert_eq!(pause.client_message.holdtime, 1.6);
        assert_eq!(pause.client_message.x, 0.5);
        // квирк 1: always-effect-bit у каждой распарсенной команды
        assert_eq!(pause.modifier_bit_field, SEQUENCE_MODIFIER_EFFECT_BIT);
        let text = &e.commands[2];
        assert_eq!(text.client_message.p_message.as_deref(), Some("hello world"));
        assert_eq!(text.client_message.fadein, 0.25);
        let sound = &e.commands[3];
        assert_eq!(sound.sound_file_name.as_deref(), Some("weapons/test.wav"));
        assert_eq!(e.duration(), 0.5);
    }

    #[test]
    fn parse_buffer_get_case_insensitive_and_file_filter() {
        let mut store = SequenceStore::new();
        store.parse_buffer("test", false, SAMPLE).unwrap();
        assert!(store.get(Some("TEST"), "InTrO").is_some());
        assert!(store.get(None, "intro").is_some());
        assert!(store.get(Some("other"), "intro").is_none());
        assert!(store.get_entry_for_name("missing").is_none());
    }

    #[test]
    fn parse_buffer_file_scope_modifier_inside_entry_affects_next_entry() {
        // Квирк 6: $holdtime внутри %first пишет в file-scope defaults,
        // поэтому baked holdtime в %second = 9.0, а в %first = 1.6.
        let src = "%first\n{\n$holdtime=9.0\n#pause=0.1\n}\n%second\n{\n#pause=0.2\n}\n";
        let mut store = SequenceStore::new();
        store.parse_buffer("t", false, src).unwrap();
        let second = store.get(None, "second").unwrap();
        let first = store.get(None, "first").unwrap();
        assert_eq!(first.commands[1].client_message.holdtime, 1.6);
        assert_eq!(second.commands[1].client_message.holdtime, 9.0);
    }

    #[test]
    fn parse_buffer_repeat_minus_one_safe_with_positive_delay() {
        let src = "%e\n{\n#pause=0.5\n#repeat=-1\n}\n";
        let mut store = SequenceStore::new();
        store.parse_buffer("t", false, src).unwrap();
        let e = store.get(None, "e").unwrap();
        assert!(e.contains_infinite_loop());
        assert!(e.is_safe());
        assert_eq!(e.commands[2].repeat_count, -1);
    }

    #[test]
    fn parse_buffer_repeat_minus_one_without_delay_is_logic_error() {
        let src = "%e\n{\n#repeat=-1\n}\n";
        let mut store = SequenceStore::new();
        let err = store.parse_buffer("t", false, src).unwrap_err();
        assert!(err.message.contains("infinite loop"), "{}", err.message);
    }

    #[test]
    fn parse_buffer_errors() {
        // неизвестная команда
        let mut store = SequenceStore::new();
        let err = store.parse_buffer("t", false, "%e\n{\n#bogus=1\n}\n").unwrap_err();
        assert!(err.message.contains("unknown command"), "{}", err.message);
        // неизвестный символ на file-scope
        let mut store = SequenceStore::new();
        assert!(store.parse_buffer("t", false, "?hi\n").is_err());
        // незакрытый entry (EOF внутри)
        let mut store = SequenceStore::new();
        assert!(store.parse_buffer("t", false, "%e\n{\n#pause=1\n").is_err());
        // неизвестный модификатор $
        let mut store = SequenceStore::new();
        let err = store.parse_buffer("t", false, "$bogus=1\n").unwrap_err();
        assert!(err.message.contains("unknown modifier"), "{}", err.message);
        // неизвестный тип global-блока !
        let mut store = SequenceStore::new();
        assert!(store.parse_buffer("t", false, "!Bogus\n{\n}\n").is_err());
    }

    const SENTENCES: &str = "!Sentences\n{\nCT_ALERT10 first alert here\nCT_ALERT20 second alert, now!\n}\n";

    #[test]
    fn parse_sentences_groups_indices_and_pick() {
        let mut store = SequenceStore::new();
        store.parse_buffer("g", true, SENTENCES).unwrap();
        assert_eq!(store.sentence_groups.len(), 1);
        let g = &store.sentence_groups[0];
        assert_eq!(g.group_name, "CT_ALERT"); // числовой суффикс отрезан
        assert_eq!(g.num_sentences, 2);
        assert_eq!(g.sentences[0].data, "first alert here");
        assert_eq!(g.sentences[1].data, "second alert, now!");
        assert_eq!(g.sentences[0].index, 0);
        assert_eq!(g.sentences[1].index, 1);
        assert!(g.sentences[0].is_global);
        assert_eq!(store.non_global_sentences, 2); // инкремент даже для глобалов

        assert_eq!(store.get_sentence_by_index(1).unwrap().data, "second alert, now!");
        assert!(store.get_sentence_by_index(2).is_none());
        assert!(store.get_sentence_by_index(99).is_none());

        // pick: rng возвращает max => последнее; pickMethod игнорируется
        let mut picked = -777;
        let s = store
            .pick_sentence("ct_alert", 999, Some(&mut picked), &mut |_min, max| max)
            .unwrap();
        assert_eq!(s.data, "second alert, now!");
        assert_eq!(picked, 1);
        let mut picked = -1;
        let s = store
            .pick_sentence("CT_ALERT", 0, Some(&mut picked), &mut |min, _max| min)
            .unwrap();
        assert_eq!(picked, 0);
        assert_eq!(s.index, 0);
        // нет группы
        let mut picked = -1;
        assert!(store.pick_sentence("NOPE", 0, Some(&mut picked), &mut |_, _| 0).is_none());
        assert_eq!(picked, 0);
    }

    #[test]
    fn simple_rng_is_deterministic_and_in_range() {
        let mut a = SimpleRng::new(42);
        let mut b = SimpleRng::new(42);
        for _ in 0..20 {
            assert_eq!(a.random_long(0, 10), b.random_long(0, 10));
        }
        let mut c = SimpleRng::new(7);
        for _ in 0..100 {
            let v = c.random_long(2, 5);
            assert!((2..=5).contains(&v));
        }
        assert_eq!(SimpleRng::new(1).random_long(3, 3), 3);
    }

    const GOSUB_SRC: &str = "%sub\n{\n#pause=1.0\n}\n%main\n{\n@sub\n}\n";

    #[test]
    fn expand_all_gosubs_is_noop_quirk_but_manual_expand_works() {
        let mut store = SequenceStore::new();
        store.parse_buffer("t", false, GOSUB_SRC).unwrap();
        // entries: [main, sub] (prepend-порядок)
        let main_idx = store.entries.iter().position(|e| e.entry_name == "main").unwrap();
        // после parse_buffer expand_all — no-op: gosub ещё на месте
        store.expand_all_gosubs();
        let main = &store.entries[main_idx];
        // [setdefaults->noop, gosub-line]
        assert_eq!(main.commands.len(), 2);
        assert_eq!(main.commands[1].client_message.p_name.as_deref(), Some("sub"));

        let complete = store.expand_gosubs_for_entry(main_idx).unwrap();
        assert!(!complete); // foundGosubs => возврат !found = false
        let main = &store.entries[main_idx];
        // [noop, gosub-line(p_name=None), копия sub: pause].
        // Нюанс: expand вызывается уже ПОСЛЕ flatten (parse_buffer), где
        // sub-setdefaults превратился в NOOP и фильтр CopyCommandList
        // (только SETDEFAULTS) его больше не отсекает — поэтому копий две:
        // NOOP + pause. В C-штатном (недостижимом из-за бага) порядке
        // expand-до-flatten NOOP бы не было.
        assert_eq!(main.commands.len(), 4);
        assert_eq!(main.commands[1].client_message.p_name, None);
        assert_eq!(main.commands[2].command_type, E::Noop.as_i32());
        assert_eq!(main.commands[3].delay, 1.0);
        // второй проход: gosub'ов нет => complete=true
        assert!(store.expand_gosubs_for_entry(main_idx).unwrap());
    }

    #[test]
    fn expand_gosubs_self_and_unknown_errors() {
        let src = "%loop\n{\n@loop\n}\n";
        let mut store = SequenceStore::new();
        store.parse_buffer("t", false, src).unwrap();
        let err = store.expand_gosubs_for_entry_named("loop").unwrap_err();
        assert!(err.message.contains("gosubs itself"), "{}", err.message);

        let src = "%main\n{\n@ghost\n}\n";
        let mut store = SequenceStore::new();
        store.parse_buffer("t", false, src).unwrap();
        let err = store.expand_gosubs_for_entry_named("main").unwrap_err();
        assert!(err.message.contains("unknown entry"), "{}", err.message);
    }

    #[test]
    fn purge_entries_keeps_globals_unless_requested() {
        let mut store = SequenceStore::new();
        store.parse_buffer("global", true, SENTENCES).unwrap();
        store.parse_buffer("map1", false, "%local\n{\n#pause=0.1\n}\n!Sentences\n{\nX_Y1 local sentence\n}\n").unwrap();
        assert_eq!(store.entries.len(), 1);
        assert_eq!(store.sentence_groups.len(), 2);
        let before = store.non_global_sentences;
        assert_eq!(before, 3);

        store.purge_entries(false);
        assert_eq!(store.entries.len(), 0); // local entry выброшен
        assert_eq!(store.sentence_groups.len(), 1); // осталась CT_ALERT
        assert_eq!(store.sentence_groups[0].group_name, "CT_ALERT");
        assert_eq!(store.non_global_sentences, 2); // -1 за local sentence

        store.purge_entries(true);
        assert_eq!(store.sentence_groups.len(), 0);
        assert_eq!(store.non_global_sentences, 0);
    }

    #[test]
    fn on_level_load_and_init_via_loader() {
        let files = |path: &str| -> Option<Vec<u8>> {
            match path {
                "sequences/global.seq" => Some(
                    "%g\n{\n#pause=0.1\n}\n!Sentences\n{\nG_A1 global sentence\n}\n".as_bytes().to_vec(),
                ),
                "sequences/map1.seq" => {
                    Some("%m\n{\n#pause=0.2\n}\n!Sentences\n{\nM_A1 map sentence\n}\n".as_bytes().to_vec())
                }
                _ => None,
            }
        };
        let mut store = SequenceStore::new();
        store.init(&files).unwrap();
        assert!(store.get(None, "g").is_some());
        store.on_level_load("map1", &files).unwrap();
        // global сохранён, map1 добавлен, global sentence жив
        assert!(store.get(None, "g").is_some());
        assert!(store.get(Some("map1"), "m").is_some());
        assert!(store.find_sentence_group("G_A").is_some());
        assert!(store.find_sentence_group("M_A").is_some());
        // отсутствующий файл — тихий Ok (Sequences::ParseFile: if !buffer return)
        store.on_level_load("missing", &files).unwrap();
        assert!(store.find_sentence_group("M_A").is_none()); // purge не-глобалов был
        assert!(store.find_sentence_group("G_A").is_some());
    }

    #[test]
    fn parse_file_missing_is_ok_noop() {
        let mut store = SequenceStore::new();
        store.parse_file("nope", false, &|_| None).unwrap();
        assert!(store.entries.is_empty());
    }

    #[test]
    fn strip_comments_used_by_parser_block_comment_with_newline() {
        let src = "/* line1\nline2 */\n%e\n{\n#pause=0.5 // trailing\n}\n";
        let mut store = SequenceStore::new();
        store.parse_buffer("t", false, src).unwrap();
        let e = store.get(None, "e").unwrap();
        assert_eq!(e.commands[1].delay, 0.5);
    }
}
