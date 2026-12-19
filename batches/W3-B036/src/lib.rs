//! Порт `engine/client/s_vox.c` (NPC sentences / VOX playback).
//!
//! Реально перенесено: парсинг `sound/sentences.txt`
//! (`VOX_ReadSentenceFile` + `{len ..}` команды строки), разбиение
//! предложения на слова с паузами `_period`/`_comma`
//! (`VOX_ParseString`), параметры слова `(v100 p110 s10 e20 t..)`
//! с изолированными default-блоками (`VOX_ParseWordParams`),
//! поиск по имени/индексу включая Sequence-ветку `>=1536`
//! (`VOX_LookupString`) и секвенсинг слов канала
//! (`VOX_LoadSound`/`VOX_LoadWord`/`VOX_MixDataToDevice`).
//!
//! Зависимости звука (`S_LoadSound`, `S_FindName`, `S_SetSampleStart/End`,
//! `S_MixDataToDevice`, `Sequence_GetSentenceByIndex`, `FS_LoadFile`)
//! вынесены в локальный трейт [`VoxSoundBackend`], а формы
//! `sfx_t`/`wavdata_t`/`mixer_t`/`channel_t` сведены к минимальным
//! локальным типам (помечены dedup: при слиянии заменить реальными).

/// `CVOXWORDMAX` из vox.h.
pub const CVOXWORDMAX: usize = 64;
/// `MAX_SENTENCES` из vox.h.
pub const MAX_SENTENCES: usize = 2048;
/// `PITCH_NORM` из const.h.
pub const PITCH_NORM: i32 = 100;
/// Магический сдвиг Sequence-индексов из VOX_LookupString.
pub const SENTENCE_SEQUENCE_OFFSET: i32 = 1536;
/// Файл предложений по умолчанию из VOX_Init.
pub const DEFAULT_SENTENCE_FILE: &str = "sound/sentences.txt";
/// Вокальная пауза на точку (`voxperiod` в оригинале).
pub const VOX_PERIOD: &str = "_period";
/// Вокальная пауза на запятую (`voxcomma` в оригинале).
pub const VOX_COMMA: &str = "_comma";

// ---------------------------------------------------------------------------
// Минимальные локальные типы звука (dedup: заменить реальными из sound.h)
// ---------------------------------------------------------------------------

/// dedup: минимальная форма `sfx_t` (в оригинале — указатель на кэш).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Sfx {
    pub name: String,
}

/// dedup: минимальная форма `wavdata_t` (нужны только `samples`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WavData {
    pub samples: i32,
}

/// dedup: минимальная форма `mixer_t` из sound.h.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mixer {
    pub sample: f64,
    pub forced_end_sample: f64,
    pub p_data: Option<WavData>,
    pub finished: bool,
}

/// dedup: обрезанная форма `voxword_t` из vox.h.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VoxWord {
    pub volume: i32,
    pub pitch: i32,
    pub start: i32,
    pub end: i32,
    pub cbtrim: i32,
    pub f_keep_cached: i32,
    pub samplefrac: i32,
    pub timecompress: i32,
    pub sfx: Option<Sfx>,
}

/// dedup: обрезанная форма `channel_t` (только поля, нужные s_vox.c).
/// `current_word` моделирует `mixer_t *currentWord`: `false` == NULL,
/// `true` == `&pMixer`.
#[derive(Clone, Debug)]
pub struct Channel {
    pub name: String,
    pub sfx: Option<Sfx>,
    pub leftvol: i32,
    pub rightvol: i32,
    pub is_sentence: bool,
    pub p_mixer: Mixer,
    pub word_index: usize,
    pub current_word: bool,
    pub words: [VoxWord; CVOXWORDMAX],
}

impl Default for Channel {
    fn default() -> Self {
        Channel {
            name: String::new(),
            sfx: None,
            leftvol: 0,
            rightvol: 0,
            is_sentence: false,
            p_mixer: Mixer::default(),
            word_index: 0,
            current_word: false,
            words: std::array::from_fn(|_| VoxWord::default()),
        }
    }
}

/// dedup: форма `sentence_t` из vox.h. В C `pName` указывает в общий
/// буфер файла, а данные предложения лежат следом за NUL после имени;
/// здесь это два поля `name`/`data`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sentence {
    pub name: String,
    pub length: f32,
    pub data: String,
}

/// Адаптер звуковых зависимостей оригинала (dedup: при слиянии
/// реализовать поверх реального `sound.h`/`Sequence.h`/FS).
pub trait VoxSoundBackend {
    /// `S_LoadSound(sfx)`.
    fn load_sound(&mut self, sfx: &Sfx) -> Option<WavData>;
    /// `S_FindName(name, &fKeepCached)` -> (sfx, уже был в кэше).
    fn find_name(&mut self, name: &str) -> (Option<Sfx>, bool);
    /// `S_SetSampleStart(chan, source, newPosition)`.
    fn set_sample_start(&mut self, chan: &mut Channel, source: &WavData, new_position: i32);
    /// `S_SetSampleEnd(chan, source, newEndPosition)`.
    fn set_sample_end(&mut self, chan: &mut Channel, source: &WavData, new_end_position: i32);
    /// `S_MixDataToDevice(chan, count, rate, offset)` -> сэмплов смикшировано.
    fn mix_data_to_device(
        &mut self,
        chan: &mut Channel,
        sample_count: i32,
        output_rate: i32,
        output_offset: i32,
    ) -> i32;
    /// `Sequence_GetSentenceByIndex(index)` -> `sentenceEntry->data`.
    fn sentence_by_index(&mut self, index: u32) -> Option<String>;
    /// `FS_LoadFile(name, &size, false)`.
    fn load_file(&mut self, name: &str) -> Option<Vec<u8>>;
}

// ---------------------------------------------------------------------------
// Сканеры символов (1:1 из оригинала)
// ---------------------------------------------------------------------------

pub fn is_next_word(c: u8) -> bool {
    c == b'.' || c == b',' || c == b' ' || c == b'('
}

pub fn is_skip_space(c: u8) -> bool {
    c == b',' || c == b'.' || c == b' '
}

pub fn is_white_space(c: u8) -> bool {
    c == b' ' || c == b'\t' || c == b'\r' || c == b'\n'
}

pub fn is_command_char(c: u8) -> bool {
    c == b'v' || c == b'p' || c == b's' || c == b'e' || c == b't'
}

pub fn is_delimit_char(c: u8) -> bool {
    c == b'(' || c == b')'
}

/// `ScanForwardUntil(string, scan)` с нуля.
pub fn scan_forward_until(string: &[u8], scan: u8) -> usize {
    scan_forward_until_from(string, 0, scan)
}

fn scan_forward_until_from(string: &[u8], start: usize, scan: u8) -> usize {
    let mut i = start;
    while i < string.len() && string[i] != 0 {
        if string[i] == scan {
            return i;
        }
        i += 1;
    }
    i
}

fn q_isdigit_str(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// `Q_atoi`: пропуск пробелов, знак, десятичные цифры.
fn q_atoi(s: &str) -> i32 {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
        i += 1;
    }
    let mut neg = false;
    if i < bytes.len() && (bytes[i] == b'-' || bytes[i] == b'+') {
        neg = bytes[i] == b'-';
        i += 1;
    }
    let mut v: i64 = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        v = v.saturating_mul(10).saturating_add((bytes[i] - b'0') as i64);
        i += 1;
    }
    let v = if neg { -v } else { v };
    v.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// `Q_atof`: парсинг ведущего float-префикса (как strtof).
fn q_atof(bytes: &[u8]) -> f32 {
    let s = String::from_utf8_lossy(bytes).into_owned();
    let trimmed = s.trim_start();
    let mut best: f32 = 0.0;
    for end in 1..=trimmed.len() {
        if let Ok(v) = trimmed[..end].parse::<f32>() {
            best = v;
        }
    }
    best
}

fn slice_eq_ignore_ascii_case(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(x, y)| x.eq_ignore_ascii_case(y))
}

/// `VOX_GetDirectory`: обратный скан до последнего '/'.
/// Возвращает (каталог с завершающим '/', остаток после '/');
/// если '/' нет — ("vox/", исходная строка), как в оригинале.
pub fn vox_get_directory(psz: &str) -> (String, &str) {
    match psz.rfind('/') {
        None => ("vox/".to_string(), psz),
        Some(idx) => (psz[..=idx].to_string(), &psz[idx + 1..]),
    }
}

// ---------------------------------------------------------------------------
// VOX_ParseString
// ---------------------------------------------------------------------------

enum ParseEntry {
    Slice { start: usize, end: usize },
    Pause(&'static str),
}

fn set_last_slice_end(entries: &mut [ParseEntry], end: usize) {
    for entry in entries.iter_mut().rev() {
        if let ParseEntry::Slice { end: e, .. } = entry {
            *e = end;
            return;
        }
    }
}

/// `VOX_ParseString`: разбивает строку на слова, вставляя `_period`/
/// `_comma` после точки/запятой (кроме конца строки). Скобочный блок
/// `(...)` пропускается только если `(` встречена при сканировании
/// текущего слова (до разделителя); после пробела это уже новое слово.
/// Возвращает список слов (аналог `rgpparseword`).
pub fn parse_string(psz: &str) -> Vec<String> {
    // Буфер с sentinel-NUL, как C-строка.
    let input_len = psz.len();
    let mut buf: Vec<u8> = psz.bytes().collect();
    buf.push(0);
    let get = |buf: &[u8], idx: usize| -> u8 { buf.get(idx).copied().unwrap_or(0) };

    let mut entries: Vec<ParseEntry> = vec![ParseEntry::Slice { start: 0, end: input_len }];
    let mut i: usize = 1; // следующий слот rgpparseword
    let mut fdone = false;
    let mut p: usize = 0;

    while !fdone && i < CVOXWORDMAX {
        let mut c = get(&buf, p);
        while c != 0 && !is_next_word(c) {
            p += 1;
            c = get(&buf, p);
        }

        // '(' -> скан до matching ')'
        if c == b'(' {
            p = scan_forward_until_from(&buf, p, b')');
            p += 1;
            c = get(&buf, p);
            if c == 0 {
                fdone = true;
            }
        }

        if fdone || c == 0 {
            fdone = true;
        } else {
            // '.'/',' -> пауза, если это не последний символ
            if (c == b'.' || c == b',')
                && get(&buf, p + 1) != b'\n'
                && get(&buf, p + 1) != b'\r'
                && get(&buf, p + 1) != 0
            {
                entries.push(ParseEntry::Pause(if c == b'.' { VOX_PERIOD } else { VOX_COMMA }));
                i += 1;
                if i >= CVOXWORDMAX {
                    break;
                }
            }

            // null-терминируем текущее подстроковое слово
            set_last_slice_end(&mut entries, p);
            if p < buf.len() {
                buf[p] = 0;
            }
            p += 1;

            // пропуск пробелов/пунктуации-разделителей
            c = get(&buf, p);
            while c != 0 && is_skip_space(c) {
                p += 1;
                c = get(&buf, p);
            }

            if c == 0 {
                fdone = true;
            } else {
                entries.push(ParseEntry::Slice { start: p, end: input_len });
                i += 1;
            }
        }
    }

    entries
        .into_iter()
        .map(|e| match e {
            ParseEntry::Slice { start, end } => {
                String::from_utf8_lossy(&buf[start..end.min(input_len)]).into_owned()
            }
            ParseEntry::Pause(s) => s.to_string(),
        })
        .collect()
}

/// Алиас под C-имя.
pub fn vox_parse_string(psz: &str) -> Vec<String> {
    parse_string(psz)
}

// ---------------------------------------------------------------------------
// Глобальное состояние (аналог g_Sentences + статики s_vox.c)
// ---------------------------------------------------------------------------

pub struct VoxState {
    pub sentences: Vec<Sentence>,
    /// Аналог статического `rgpparseword` (результат последнего parse).
    pub parse_words: Vec<String>,
    /// Аналог статического `voxwordDefault` в VOX_ParseWordParams.
    voxword_default: VoxWord,
}

impl Default for VoxState {
    fn default() -> Self {
        VoxState::new()
    }
}

impl VoxState {
    pub fn new() -> Self {
        VoxState {
            sentences: Vec::new(),
            parse_words: Vec::new(),
            voxword_default: VoxWord::default(),
        }
    }

    /// Добавить предложение напрямую (удобство для тестов/слияния).
    pub fn add_sentence(&mut self, name: &str, data: &str) -> usize {
        self.sentences.push(Sentence {
            name: name.to_string(),
            length: 0.0,
            data: data.to_string(),
        });
        self.sentences.len() - 1
    }

    /// `VOX_Init`: сброс таблицы и чтение `sound/sentences.txt`.
    pub fn init<B: VoxSoundBackend>(&mut self, backend: &mut B) {
        self.sentences.clear();
        self.parse_words.clear();
        self.voxword_default = VoxWord::default();
        self.read_sentence_file(DEFAULT_SENTENCE_FILE, backend);
    }

    /// `VOX_Shutdown`: `g_numSentences = 0`.
    pub fn shutdown(&mut self) {
        self.sentences.clear();
    }

    /// `VOX_LookupString`: возвращает (data, Option<sentencenum>).
    /// Цифровое имя: индекс < numSentences -> свои данные; индекс
    /// >=1536 сначала пробует Sequence (без установки num), при
    /// неудаче проваливается в обычную проверку/линейный поиск.
    pub fn lookup_string<B: VoxSoundBackend>(
        &self,
        p_sentence_name: &str,
        backend: &mut B,
    ) -> Option<(String, Option<usize>)> {
        if q_isdigit_str(p_sentence_name) {
            let i = q_atoi(p_sentence_name);
            if i >= SENTENCE_SEQUENCE_OFFSET {
                if let Some(data) =
                    backend.sentence_by_index((i - SENTENCE_SEQUENCE_OFFSET) as u32)
                {
                    return Some((data, None));
                }
            }
            if i >= 0 && (i as usize) < self.sentences.len() {
                let idx = i as usize;
                return Some((self.sentences[idx].data.clone(), Some(idx)));
            }
        }

        for (idx, s) in self.sentences.iter().enumerate() {
            if s.name.eq_ignore_ascii_case(p_sentence_name) {
                return Some((s.data.clone(), Some(idx)));
            }
        }
        None
    }

    /// Метод-обёртка `VOX_ParseString` с сохранением в `parse_words`.
    pub fn parse_string(&mut self, psz: &str) -> Vec<String> {
        let words = crate::parse_string(psz);
        self.parse_words = words.clone();
        words
    }

    /// `VOX_ParseWordParams`: разбирает `(v.. p.. s.. e.. t..)` в конце
    /// слова. Возвращает (валидно ли слово, имя без параметров, voxword).
    /// Изолированный блок параметров (пустое имя) обновляет default,
    /// который наследуется следующими словами, и возвращает `false`.
    /// `f_first` сбрасывает default в {pitch:-1, volume:100, start:0,
    /// end:100, fKeepCached:0, timecompress:0}.
    pub fn parse_word_params(
        &mut self,
        psz: &str,
        f_first: bool,
    ) -> (bool, String, VoxWord) {
        if f_first {
            self.voxword_default = VoxWord {
                volume: 100,
                pitch: -1,
                start: 0,
                end: 100,
                f_keep_cached: 0,
                timecompress: 0,
                ..VoxWord::default()
            };
        }
        let mut voxword = self.voxword_default.clone();

        if psz.is_empty() {
            return (true, String::new(), voxword);
        }
        let bytes: Vec<u8> = psz.bytes().collect();
        let get = |idx: usize| -> u8 { bytes.get(idx).copied().unwrap_or(0) };

        // нет завершающей ')' -> нет форматирования
        if bytes[bytes.len() - 1] != b')' {
            return (true, psz.to_string(), voxword);
        }

        // скан до первого '(' или ')'
        let mut idx = 0usize;
        while idx < bytes.len() && !is_delimit_char(bytes[idx]) {
            idx += 1;
        }
        if idx >= bytes.len() {
            return (true, psz.to_string(), voxword);
        }
        if bytes[idx] == b')' {
            // bogus formatting
            return (false, psz.to_string(), voxword);
        }

        let name = psz[..idx].to_string();
        let mut p = idx + 1; // сразу после '('

        loop {
            let mut ct = get(p);
            while ct != 0 && !is_command_char(ct) {
                p += 1;
                ct = get(p);
            }
            if ct == b')' || ct == 0 {
                break;
            }

            p += 1;
            let mut c = get(p);
            if !c.is_ascii_digit() {
                break;
            }

            let mut sznum: Vec<u8> = Vec::new();
            while c.is_ascii_digit() && sznum.len() < 7 {
                sznum.push(c);
                p += 1;
                c = get(p);
            }

            let value = q_atoi(&String::from_utf8_lossy(&sznum).into_owned());
            match ct {
                b'v' => voxword.volume = value,
                b'p' => voxword.pitch = value,
                b's' => voxword.start = value,
                b'e' => voxword.end = value,
                b't' => voxword.timecompress = value,
                _ => {}
            }
            // ct = c в оригинале; цикл заново просканирует с p.
        }

        if name.is_empty() {
            self.voxword_default = voxword.clone();
            return (false, name, voxword);
        }
        (true, name, voxword)
    }

    /// `VOX_ParseLineCommands`: вырезает `{...}` команды из данных
    /// предложения на месте; `{len X}` пишет длину в таблицу.
    /// При превышении temp-буфера (512) возвращает ошибку оригинала —
    /// строка остаётся без изменений.
    pub fn parse_line_commands(&mut self, p_sentence_data: &mut String, sentence_index: usize) {
        let buf: Vec<u8> = p_sentence_data.bytes().collect();
        let mut temp: Vec<u8> = Vec::new();
        let mut p: usize = 0;

        while p < buf.len() {
            let p_next = scan_forward_until_from(&buf, p, b'{');
            let length = p_next - p;
            if temp.len() + length > 512 {
                return;
            }
            temp.extend_from_slice(&buf[p..p_next]);
            p = p_next;

            if p < buf.len() {
                p += 1; // пропуск '{'
            }
            while p < buf.len() && buf[p] <= 32 {
                p += 1;
            }

            if p < buf.len() && buf[p].to_ascii_lowercase() == b'l' {
                if p + 3 <= buf.len() && slice_eq_ignore_ascii_case(&buf[p..p + 3], b"len") {
                    let v = q_atof(&buf[p + 3..]);
                    if sentence_index < self.sentences.len() {
                        self.sentences[sentence_index].length = v;
                    }
                }
            }

            p = scan_forward_until_from(&buf, p, b'}');
            if p < buf.len() {
                p += 1; // пропуск '}'
            }
            while p < buf.len() && buf[p] <= 32 {
                p += 1;
            }
        }

        if temp.len() < 512 {
            *p_sentence_data = String::from_utf8_lossy(&temp).into_owned();
        }
    }

    /// `VOX_ReadSentenceFile` поверх уже загруженных байтов файла.
    /// Имя отделяется первым пробелом; строки с `/` в начале — комменты;
    /// данные — до конца строки, с проходом `parse_line_commands`.
    pub fn read_sentence_bytes(&mut self, file_data: &[u8]) {
        let buf: Vec<u8> = file_data.to_vec();
        let mut p: usize = 0;

        while p < buf.len() {
            while p < buf.len() && is_white_space(buf[p]) {
                p += 1;
            }
            if p >= buf.len() {
                break;
            }

            let mut sentence_idx: Option<usize> = None;
            let mut sentence_data_start: Option<usize> = None;

            if buf[p] != b'/' {
                if self.sentences.len() < MAX_SENTENCES {
                    let idx = self.sentences.len();
                    self.sentences.push(Sentence::default());
                    sentence_idx = Some(idx);

                    let name_start = p;
                    while p < buf.len() && buf[p] != b' ' {
                        p += 1;
                    }
                    let name_end = p;
                    if p < buf.len() {
                        p += 1;
                    }
                    self.sentences[idx].name =
                        String::from_utf8_lossy(&buf[name_start..name_end]).into_owned();
                } else {
                    // В C — выход за MAX_SENTENCES (UB); здесь лишние
                    // предложения просто не регистрируются.
                    while p < buf.len() && buf[p] != b' ' {
                        p += 1;
                    }
                    if p < buf.len() {
                        p += 1;
                    }
                }
                sentence_data_start = Some(p);
            }

            while p < buf.len() && buf[p] != b'\n' && buf[p] != b'\r' {
                p += 1;
            }
            let line_end = p;
            if p < buf.len() {
                p += 1;
            }

            if let (Some(sd), Some(idx)) = (sentence_data_start, sentence_idx) {
                if sd < buf.len() {
                    let mut data =
                        String::from_utf8_lossy(&buf[sd..line_end]).into_owned();
                    self.parse_line_commands(&mut data, idx);
                    self.sentences[idx].data = data;
                }
            }
        }
    }

    /// `VOX_ReadSentenceFile` через backend (`FS_LoadFile`).
    /// Возвращает false, если файл не загрузился (в оригинале — warn).
    pub fn read_sentence_file<B: VoxSoundBackend>(
        &mut self,
        psentence_file_name: &str,
        backend: &mut B,
    ) -> bool {
        match backend.load_file(psentence_file_name) {
            Some(data) => {
                self.read_sentence_bytes(&data);
                true
            }
            None => false,
        }
    }
}

// ---------------------------------------------------------------------------
// Громкость/питч слова и загрузка слова
// ---------------------------------------------------------------------------

pub fn vox_get_volume_scale(pchan: &Channel) -> f32 {
    if pchan.current_word && pchan.word_index < CVOXWORDMAX {
        let volume = pchan.words[pchan.word_index].volume;
        if volume != 0 {
            let scale = volume as f32 * 0.01;
            if scale < 1.0 {
                return scale;
            }
        }
    }
    1.0
}

pub fn vox_set_chan_vol(ch: &mut Channel) {
    if !ch.current_word {
        return;
    }
    let scale = vox_get_volume_scale(ch);
    if scale == 1.0 {
        return;
    }
    ch.rightvol = (ch.rightvol as f32 * scale) as i32;
    ch.leftvol = (ch.leftvol as f32 * scale) as i32;
}

pub fn vox_modify_pitch(ch: &Channel, mut pitch: f32) -> f32 {
    if ch.current_word && ch.word_index < CVOXWORDMAX {
        let word_pitch = ch.words[ch.word_index].pitch;
        if word_pitch > 0 {
            pitch += (word_pitch - PITCH_NORM) as f32 * 0.01;
        }
    }
    pitch
}

/// `VOX_LoadWord`: грузит текущий sfx слова, ставит start/end обрезку.
/// `end <= start` трактуется как «без обрезки конца» (end=0), как в C.
pub fn vox_load_word<B: VoxSoundBackend>(pchan: &mut Channel, backend: &mut B) {
    if pchan.word_index >= CVOXWORDMAX {
        return;
    }
    let Some(sfx) = pchan.words[pchan.word_index].sfx.clone() else {
        return;
    };
    let Some(p_source) = backend.load_sound(&sfx) else {
        return;
    };

    let start = pchan.words[pchan.word_index].start;
    let mut end = pchan.words[pchan.word_index].end;

    pchan.current_word = true;
    pchan.p_mixer.p_data = Some(p_source.clone());

    if end <= start {
        end = 0;
    }
    if start != 0 || end != 0 {
        let sample_count = p_source.samples;
        if start != 0 {
            backend.set_sample_start(
                pchan,
                &p_source,
                (sample_count as f32 * 0.01 * start as f32) as i32,
            );
        }
        if end != 0 {
            backend.set_sample_end(
                pchan,
                &p_source,
                (sample_count as f32 * 0.01 * end as f32) as i32,
            );
        }
    }
}

/// `VOX_FreeWord`: currentWord=NULL + memset pMixer.
pub fn vox_free_word(pchan: &mut Channel) {
    pchan.current_word = false;
    pchan.p_mixer = Mixer::default();
}

/// `VOX_LoadFirstWord`: копирует temp-массив слов в канал до NULL-sfx,
/// ставит терминатор, wordIndex=0 и грузит первое слово.
pub fn vox_load_first_word<B: VoxSoundBackend>(
    pchan: &mut Channel,
    pwords: &[VoxWord],
    backend: &mut B,
) {
    let mut i = 0usize;
    while i < pwords.len() && i < CVOXWORDMAX && pwords[i].sfx.is_some() {
        pchan.words[i] = pwords[i].clone();
        i += 1;
    }
    if i < CVOXWORDMAX {
        pchan.words[i].sfx = None;
    }
    pchan.word_index = 0;
    vox_load_word(pchan, backend);
}

/// `VOX_MixDataToDevice`: микширует, при `finished` освобождает слово,
/// продвигает wordIndex, грузит следующее и обновляет chan->sfx.
/// Возвращает число смикшированных сэмплов.
pub fn vox_mix_data_to_device<B: VoxSoundBackend>(
    pchan: &mut Channel,
    backend: &mut B,
    sample_count: i32,
    output_rate: i32,
    output_offset: i32,
) -> i32 {
    let starting_offset = output_offset;
    if !pchan.current_word {
        return 0;
    }
    let mut sample_count = sample_count;
    let mut output_offset = output_offset;

    while sample_count > 0 && pchan.current_word {
        let output_count =
            backend.mix_data_to_device(pchan, sample_count, output_rate, output_offset);
        output_offset += output_count;
        sample_count -= output_count;

        if pchan.p_mixer.finished {
            vox_free_word(pchan);
            pchan.word_index += 1;
            vox_load_word(pchan, backend);
            if pchan.current_word && pchan.word_index < CVOXWORDMAX {
                pchan.sfx = pchan.words[pchan.word_index].sfx.clone();
            }
        }
    }
    output_offset - starting_offset
}

// ---------------------------------------------------------------------------
// VOX_LoadSound
// ---------------------------------------------------------------------------

fn truncate_to(s: &mut String, max_len: usize) {
    while s.len() > max_len {
        s.pop();
    }
}

/// `VOX_LoadSound`: находит строку предложения (или берёт literal после
/// '#'), режет на каталог/слова, собирает пути `dir+word+".wav"`
/// (буфер 64 символа, как `pathbuffer[64]`), находит sfx через backend,
/// грузит первое слово и помечает канал предложением.
/// Возвращает false на месте оригинальных `MsgDev(D_ERROR)+return`
/// (нет предложения / слишком длинная строка).
pub fn vox_load_sound<B: VoxSoundBackend>(
    state: &mut VoxState,
    pchan: &mut Channel,
    backend: &mut B,
    pszin: &str,
) -> bool {
    if pszin.is_empty() {
        return false;
    }

    // lookup actual string in g_Sentences
    let full: String = if let Some(rest) = pszin.strip_prefix('#') {
        rest.to_string()
    } else {
        match state.lookup_string(pszin, backend) {
            Some((data, _)) => data,
            None => return false,
        }
    };

    let (szpath, rest) = vox_get_directory(&full);
    let rest = rest.to_string();

    if rest.len() > 511 {
        // sizeof(buffer[512]) - 1
        return false;
    }

    let words = state.parse_string(&rest);

    let mut rgvoxword: Vec<VoxWord> = vec![VoxWord::default(); CVOXWORDMAX];
    let mut cword: usize = 0;

    for (i, raw_word) in words.iter().enumerate() {
        let (valid, word_name, mut voxword) =
            state.parse_word_params(raw_word, i == 0);
        if valid && cword < CVOXWORDMAX {
            let mut pathbuffer = format!("{}{}", szpath, word_name);
            truncate_to(&mut pathbuffer, 63);
            pathbuffer.push_str(".wav");
            truncate_to(&mut pathbuffer, 63);

            let (sfx, f_keep_cached) = backend.find_name(&pathbuffer);
            voxword.sfx = sfx;
            voxword.f_keep_cached = if f_keep_cached { 1 } else { 0 };
            rgvoxword[cword] = voxword;
            cword += 1;
        }
    }

    vox_load_first_word(pchan, &rgvoxword, backend);
    pchan.is_sentence = true;
    pchan.sfx = rgvoxword[0].sfx.clone();
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct FakeBackend {
        files: HashMap<String, Vec<u8>>,
        found: Vec<String>,
        loaded: Vec<String>,
        starts: Vec<i32>,
        ends: Vec<i32>,
        seq: Option<String>,
        word_samples: i32,
    }

    impl FakeBackend {
        fn new() -> Self {
            FakeBackend {
                word_samples: 10,
                ..Default::default()
            }
        }
    }

    impl VoxSoundBackend for FakeBackend {
        fn load_sound(&mut self, sfx: &Sfx) -> Option<WavData> {
            self.loaded.push(sfx.name.clone());
            if sfx.name.contains("missing") {
                None
            } else {
                Some(WavData { samples: 1000 })
            }
        }
        fn find_name(&mut self, name: &str) -> (Option<Sfx>, bool) {
            self.found.push(name.to_string());
            if name.contains("nosfx") {
                (None, false)
            } else {
                (
                    Some(Sfx {
                        name: name.to_string(),
                    }),
                    name.contains("cached"),
                )
            }
        }
        fn set_sample_start(
            &mut self,
            _chan: &mut Channel,
            _source: &WavData,
            new_position: i32,
        ) {
            self.starts.push(new_position);
        }
        fn set_sample_end(&mut self, _chan: &mut Channel, _source: &WavData, new_end: i32) {
            self.ends.push(new_end);
        }
        fn mix_data_to_device(
            &mut self,
            chan: &mut Channel,
            sample_count: i32,
            _output_rate: i32,
            _output_offset: i32,
        ) -> i32 {
            let remaining = self.word_samples - chan.p_mixer.sample as i32;
            let chunk = sample_count.min(remaining.max(0));
            if chunk <= 0 {
                chan.p_mixer.finished = true;
                return 0;
            }
            chan.p_mixer.sample += chunk as f64;
            if chan.p_mixer.sample >= self.word_samples as f64 {
                chan.p_mixer.finished = true;
            }
            chunk
        }
        fn sentence_by_index(&mut self, index: u32) -> Option<String> {
            if index == 0 {
                self.seq.clone()
            } else {
                None
            }
        }
        fn load_file(&mut self, name: &str) -> Option<Vec<u8>> {
            self.files.get(name).cloned()
        }
    }

    fn state_with(text: &str) -> VoxState {
        let mut st = VoxState::new();
        st.read_sentence_bytes(text.as_bytes());
        st
    }

    #[test]
    fn parse_string_words_and_pauses() {
        assert_eq!(parse_string("hello world again"), vec!["hello", "world", "again"]);
        assert_eq!(
            parse_string("hello, world. again"),
            vec!["hello", "_comma", "world", "_period", "again"]
        );
        // trailing period: паузы нет
        assert_eq!(parse_string("hello."), vec!["hello"]);
        // C: пробел перед '(' уже завершает "hello" (*p++=0 на пробеле),
        // поэтому "(note)" — отдельное слово. Блок внутри текущего слова
        // остаётся в нём только если '(' встречена до разделителя.
        assert_eq!(parse_string("hello (note) world"), vec!["hello", "(note)", "world"]);
        assert_eq!(parse_string("hello(note) world"), vec!["hello(note)", "world"]);
    }

    #[test]
    fn parse_word_params_and_defaults() {
        let mut st = VoxState::new();
        let (valid, name, w) = st.parse_word_params("hello(v50 p110 s10 e90 t25)", true);
        assert!(valid);
        assert_eq!(name, "hello");
        assert_eq!((w.volume, w.pitch, w.start, w.end, w.timecompress), (50, 110, 10, 90, 25));

        // изолированный блок: меняет default, слово невалидно
        let (valid, name, w) = st.parse_word_params("(v42 p120)", false);
        assert!(!valid);
        assert_eq!(name, "");
        assert_eq!((w.volume, w.pitch), (42, 120));

        let (valid, name, w) = st.parse_word_params("next", false);
        assert!(valid);
        assert_eq!(name, "next");
        assert_eq!((w.volume, w.pitch), (42, 120));

        // bogus formatting
        let (valid, _, _) = st.parse_word_params("hello)", false);
        assert!(!valid);

        // fFirst сбрасывает default
        let (_, _, w) = st.parse_word_params("plain", true);
        assert_eq!((w.volume, w.pitch, w.start, w.end), (100, -1, 0, 100));
    }

    #[test]
    fn read_sentence_file_and_lookup() {
        let st = state_with(
            "//acap comment\n\
             SENT1 vox/hello world\n\
             SENT2 {len 2.5}vox/foo bar {xyz}baz\n\
             \n\
             SENT3 vox/baz\n",
        );
        assert_eq!(st.sentences.len(), 3);
        assert_eq!(st.sentences[0].name, "SENT1");
        assert_eq!(st.sentences[0].data, "vox/hello world");
        assert_eq!(st.sentences[1].length, 2.5);
        assert_eq!(st.sentences[1].data, "vox/foo bar baz");
        assert_eq!(st.sentences[2].data, "vox/baz");

        let mut be = FakeBackend::new();
        be.seq = Some("seq/data".to_string());
        // регистронезависимый поиск по имени
        assert_eq!(
            st.lookup_string("sent1", &mut be),
            Some(("vox/hello world".to_string(), Some(0)))
        );
        // числовой индекс
        assert_eq!(
            st.lookup_string("1", &mut be),
            Some(("vox/foo bar baz".to_string(), Some(1)))
        );
        // >=1536 -> Sequence
        assert_eq!(
            st.lookup_string("1536", &mut be),
            Some(("seq/data".to_string(), None))
        );
        assert_eq!(st.lookup_string("1537", &mut be), None);
        assert_eq!(st.lookup_string("12a", &mut be), None);
        assert_eq!(st.lookup_string("NOPE", &mut be), None);
    }

    #[test]
    fn get_directory_cases() {
        // C VOX_GetDirectory: обратный скан до ПОСЛЕДНЕГО '/'
        assert_eq!(vox_get_directory("vox/foo/bar"), ("vox/foo/".to_string(), "bar"));
        assert_eq!(vox_get_directory("bar"), ("vox/".to_string(), "bar"));
        assert_eq!(vox_get_directory(""), ("vox/".to_string(), ""));
    }

    #[test]
    fn volume_and_pitch() {
        let mut ch = Channel::default();
        ch.current_word = true;
        ch.words[0].volume = 50;
        ch.words[0].pitch = 110;
        ch.leftvol = 200;
        ch.rightvol = 100;
        assert_eq!(vox_get_volume_scale(&ch), 0.5);
        vox_set_chan_vol(&mut ch);
        assert_eq!((ch.leftvol, ch.rightvol), (100, 50));
        // C: pitch += (110 - PITCH_NORM(100)) * 0.01f = +0.1
        assert_eq!(vox_modify_pitch(&ch, 100.0), 100.1);

        // volume=100 -> scale 1.0, без изменений; pitch=-1 -> без сдвига
        ch.words[0].volume = 100;
        ch.words[0].pitch = -1;
        ch.leftvol = 200;
        vox_set_chan_vol(&mut ch);
        assert_eq!(ch.leftvol, 200);
        assert_eq!(vox_modify_pitch(&ch, 100.0), 100.0);
    }

    #[test]
    fn load_sound_and_mix_sequence() {
        let mut st = state_with("GREET vox/hello, world(v50) again\n");
        let mut be = FakeBackend::new();
        let mut ch = Channel::default();

        assert!(vox_load_sound(&mut st, &mut ch, &mut be, "GREET"));
        assert_eq!(
            be.found,
            vec![
                "vox/hello.wav",
                "vox/_comma.wav",
                "vox/world.wav",
                "vox/again.wav"
            ]
        );
        assert!(ch.is_sentence && ch.current_word);
        assert_eq!(ch.sfx.as_ref().unwrap().name, "vox/hello.wav");
        let volumes: Vec<i32> = ch.words[..4].iter().map(|w| w.volume).collect();
        assert_eq!(volumes, vec![100, 100, 50, 100]);
        // C VOX_LoadSound грузит только первое слово (LoadFirstWord);
        // остальные — в VOX_MixDataToDevice при finished. default end=100.
        assert_eq!(be.ends, vec![1000]);
        assert!(be.starts.is_empty());

        // REAL секвенсинг: по 10 сэмплов на слово, всего 4 слова
        let mixed = vox_mix_data_to_device(&mut ch, &mut be, 100, 44100, 0);
        assert_eq!(mixed, 40);
        assert_eq!(ch.word_index, 4);
        assert!(!ch.current_word);
        assert_eq!(
            be.loaded,
            vec![
                "vox/hello.wav",
                "vox/_comma.wav",
                "vox/world.wav",
                "vox/again.wav"
            ]
        );
        // после микширования каждое слово загрузилось: end=100 -> 1000 сэмплов
        assert_eq!(be.ends, vec![1000, 1000, 1000, 1000]);
    }

    #[test]
    fn load_sound_start_end_and_hash_and_unknown() {
        let mut st = state_with("FIX vox/fix(s10 e20)\n");
        let mut be = FakeBackend::new();
        let mut ch = Channel::default();
        assert!(vox_load_sound(&mut st, &mut ch, &mut be, "FIX"));
        assert_eq!(be.starts, vec![100]);
        assert_eq!(be.ends, vec![200]);

        // '#'-literal
        let mut ch2 = Channel::default();
        assert!(vox_load_sound(&mut st, &mut ch2, &mut be, "#vox/direct"));
        assert_eq!(ch2.sfx.as_ref().unwrap().name, "vox/direct.wav");

        // неизвестное предложение
        let mut ch3 = Channel::default();
        assert!(!vox_load_sound(&mut st, &mut ch3, &mut be, "NOPE"));
        assert!(!ch3.current_word);

        // слишком длинное предложение (>511 после каталога)
        let mut st2 = VoxState::new();
        st2.add_sentence("LONG", &format!("vox/{}", "x".repeat(600)));
        let mut ch4 = Channel::default();
        assert!(!vox_load_sound(&mut st2, &mut ch4, &mut be, "LONG"));
    }

    #[test]
    fn load_word_missing_and_free() {
        let mut be = FakeBackend::new();
        let mut ch = Channel::default();
        ch.words[0].sfx = Some(Sfx {
            name: "vox/missing.wav".to_string(),
        });
        vox_load_word(&mut ch, &mut be);
        assert!(!ch.current_word);

        ch.words[0].sfx = Some(Sfx {
            name: "vox/ok.wav".to_string(),
        });
        vox_load_word(&mut ch, &mut be);
        assert!(ch.current_word);
        vox_free_word(&mut ch);
        assert!(!ch.current_word);
        assert_eq!(ch.p_mixer, Mixer::default());
    }

    #[test]
    fn parse_line_commands_overflow_keeps_original() {
        let mut st = VoxState::new();
        st.add_sentence("A", "x");
        let mut data = "x".repeat(600);
        st.parse_line_commands(&mut data, 0);
        assert_eq!(data.len(), 600);
        assert_eq!(st.sentences[0].length, 0.0);
    }

    #[test]
    fn init_and_shutdown() {
        let mut be = FakeBackend::new();
        be.files.insert(
            DEFAULT_SENTENCE_FILE.to_string(),
            b"HELLO vox/hi there\n".to_vec(),
        );
        let mut st = VoxState::new();
        st.init(&mut be);
        assert_eq!(st.sentences.len(), 1);
        assert!(st.lookup_string("hello", &mut be).is_some());
        st.shutdown();
        assert!(st.sentences.is_empty());
        assert_eq!(st.lookup_string("hello", &mut be), None);
    }

    #[test]
    fn isolated_param_block_in_sentence() {
        // "(v42)hello world": блок отдельным «словом» меняет default
        let mut st = state_with("IDLE vox/(v42)hello world\n");
        let mut be = FakeBackend::new();
        let mut ch = Channel::default();
        assert!(vox_load_sound(&mut st, &mut ch, &mut be, "IDLE"));
        // C-к quirк VOX_ParseString: после ')' p указывает на 'h',
        // *p++=0 затирает 'h' -> слова "(v42)" и "ello world..."
        assert_eq!(be.found, vec!["vox/ello.wav", "vox/world.wav"]);
        assert_eq!(ch.words[0].volume, 42);
        assert_eq!(ch.words[1].volume, 42);
    }
}
