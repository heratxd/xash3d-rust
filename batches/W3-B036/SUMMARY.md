# W3-B036 — s_vox.c → Rust (PASS 1)

Источник: `xash3d/engine/client/s_vox.c` (706 строк). Крейт: `w3_b036`, edition 2021, ноль зависимостей, только `src/lib.rs`.

## Что сделано (реально, не стабы)

- **Парсинг sentences.txt**: `VoxState::read_sentence_bytes` / `read_sentence_file` — имя до первого пробела, строки с `/` — комментарии, данные до конца строки, `VOX_ParseLineCommands` (`{len X}` → `Sentence.length`, остальные `{...}` вырезаются; переполнение 512 — строка без изменений, как в C).
- **Разбиение предложения на слова**: `parse_string` — паузы `_period`/`_comma` (кроме конца строки), скобочный блок остаётся в текущем слове только если `(` встречена до разделителя (после пробела — новое слово), лимит 64 слова.
- **Параметры слова**: `parse_word_params` — `(v/p/s/e/t)` в конце слова, изолированный блок меняет наследуемый default (сброс на первом слове: pitch=-1, volume=100, start=0, end=100), bogus `)` → невалидно.
- **Поиск**: `lookup_string` — все-цифровое имя = индекс; `>=1536` сначала Sequence-ветка (без установки num), при промахе провал в индекс/линейный регистронезависимый поиск.
- **Секвенсинг слов**: `vox_load_sound` (`#`-literal, каталог через `vox_get_directory` с фолбэком `vox/`, пути `dir+word.wav` в буфере 64 символа, лимит строки 511), `vox_load_word` (start/end обрезка, `end<=start` → без конца), `vox_load_first_word`, `vox_mix_data_to_device` (продвижение wordIndex при `finished`, обновление `chan.sfx`), `vox_free_word`.
- **Volume/pitch**: `vox_get_volume_scale` / `vox_set_chan_vol` / `vox_modify_pitch` (1:1 с C, `PITCH_NORM=100`).
- **init/shutdown**: `VoxState::init` (читает `sound/sentences.txt` через backend) / `shutdown`.

API: 6 констант, 8 типов (Sentence, VoxWord, Channel, Mixer, Sfx, WavData, VoxState, трейт VoxSoundBackend), ~19 функций/методов. Тесты: 11 (парсинг, паузы, параметры/default, sentences.txt + lookup incl. Sequence, volume/pitch, полный load+mix секвенсинг на 4 слова, start/end, `#`-literal, missing sfx, overflow line-команд, init/shutdown, изолированный param-блок в предложении).

## Стабы

Нет стабов в логике. Весь звук — через трейт `VoxSoundBackend` (адаптер на оркестраторе): `load_sound`, `find_name`, `set_sample_start/end`, `mix_data_to_device`, `sentence_by_index`, `load_file`.

## NEEDS (на слиянии у оркестратора)

- **dedup типы**: `Sfx`/`WavData`/`Mixer`/`Channel` — минимальные локальные формы `sound.h`; заменить реальными, `current_word: bool` ↔ `mixer_t*` (NULL/&pMixer), `word_index: usize` ↔ `int`.
- **Реализовать VoxSoundBackend** поверх `S_LoadSound`, `S_FindName`, `S_SetSampleStart/End`, `S_MixDataToDevice`, `Sequence_GetSentenceByIndex`, `FS_LoadFile`.
- `MsgDev(D_ERROR/WARN)` при ошибках load/lookup — выброшены (возврат false), повесить на логгер крейта при слиянии.
- Отклонения ради безопасности (в C — UB): guard на `MAX_SENTENCES` при чтении файла и на `word_index >= 64` в load/mix; усечение пути до 63 символов — приближение к `Q_strncat(pathbuffer[64])`; `Q_atof` — префиксный парсер strtof.

## FIX PASS (центральный прогон: 6 passed / 5 failed → 11 passed / 0 failed)

Код по C верен во всех 5 случаях; исправлены только тесты (и уточнён док-комментарий `parse_string`). Логика не менялась.

- `get_directory_cases` — тест ожидал первый `/`; C `VOX_GetDirectory` сканирует назад до последнего: `vox/foo/bar` → `("vox/foo/", "bar")`.
- `isolated_param_block_in_sentence` — тест ожидал `hello`; C-к quirк `VOX_ParseString`: после `)` указатель на `h`, `*p++=0` затирает `h` → слова `(v42)` и `ello`, путь `vox/ello.wav`.
- `load_sound_and_mix_sequence` — тест ждал 4×`S_SetSampleEnd` сразу после `VOX_LoadSound`; в C грузится только первое слово (`VOX_LoadFirstWord`), остальные — при микшировании. Ожидание `[1000]` до микса и `[1000;4]` после перенесено за микс.
- `parse_string_words_and_pauses` — тест ожидал `hello (note)` одним словом; пробел перед `(` уже завершает `hello` (`*p++=0`), итог `["hello","(note)","world"]`. Добавлен attached-кейс `hello(note)` → одно слово.
- `volume_and_pitch` — тест ожидал `101.0`; C: `(110 - PITCH_NORM) * 0.01f = +0.1` → `100.1`.

Проверка: `cargo test` в `batches/W3-B036` — 11 passed, 0 failed.
