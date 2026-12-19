# W3-B029 — s_load.c (реестр звуков) → Rust (FIX PASS: cargo test GREEN 22/0; REALIZATION: 23/0)

Источник: `xash3d/engine/client/s_load.c` (402 строки, Uncle Mike, GPL-3.0-or-later).
Крейт: `w3_b029`, edition 2021, ZERO deps, `src/lib.rs`. `cargo test` GREEN: 22 passed / 0 failed.

## REALIZATION PASS (todo!() → нейтральные дефолты)

Verify: в дефолтах трейта `SoundHost` было **7** `todo!()`, не 3
(`msg`, `msg_dev`, `ambient_sound`, `stop_all_sounds`, `read_file`,
`load_mpg`, `sound_process`). Все заменены нейтральными дефолтами без
изменения API и существующих тестов:

- `load_mpg` → `None` (нейтральный отказ; реестр берёт default-sound).
  Соседний `W3-B063` (`w3_b063`) проверен: его `mpg123_decode` целиком
  generic над `Mpg123Backend` (37 методов), готового
  `decode(&[u8]) -> PCM` нет, единственная реализация бэкенда —
  `TodoBackend` с `todo!()`. API не ложится → path-dep не тянется,
  декодер остаётся переопределением хоста движка (trait seam).
- `sound_process` → identity no-op (пак как есть; ресемпл — хост).
- `stop_all_sounds` → no-op. `msg`/`msg_dev` → no-op, `ambient_sound` →
  пустая строка, `read_file` → `None`.

WAV-парсер был и остался реальным byte-exact. `SimpleSoundHost`
(счётчики/identity с записью) не тронут. Добавлен тест
`default_host_neutral_no_panic` на голый хост с одними дефолтами.
Итог: `cargo test` GREEN **23 passed / 0 failed**, `grep todo!` по
`src/` пуст, ZERO deps сохранены.

## Что в файле на самом деле

Реестр `sfx_t` (не WAV-парсер): хэш-поиск по имени, регистрация звуков на
время загрузки уровня (`touchFrame`/`registration_sequence`), загрузка в
кэш через `FS_LoadSound` с фолбэком на default-звук и ресемпл-диспетчер,
освобождение по завершении регистрации, `S_SoundList_f`. Глобалы C
(`s_knownSfx[8192]`, `s_sfxHashList[2048]`, `s_numSfx`,
`s_sentenceImmediateName`, `s_registering`, `s_registration_sequence`)
свёрнуты в `SoundRegistry`; указатели `sfx_t*`/`hashNext` → индексы
(handle `sound_t` в C и есть индекс).

## API done (REAL)

| C (12 функций) | Rust |
|---|---|
| `S_SoundList_f` | `SoundRegistry::sound_list_f` → `SoundListReport` (строки `Msg` в хост) |
| `S_TestSoundChar` / `S_SkipSoundChar` | `test_sound_char(Option<&str>, u8)` / `skip_sound_char(&str)` |
| `S_CreateDefaultSound` (static) | `create_default_sound()` (pub): width2/ch1/loop=-1/44100/88200 байт нулей |
| `S_LoadSound` | `load_sound(idx, host)`: кэш-хит, `*default` без FS, `*`-префикс срезается только для загрузки, fallback, ресемпл `<11k→11k`, `11k<r<22k→22k`, `22k<r≤32k→44k` |
| `S_FindName` | `find_name(host, Option<&str>) -> FindNameResult{sfx, in_cache}`: FixSlashes, хэш-цепочка, free-slot scan, MAX_SFX лимит |
| `S_FreeSound` / `S_FreeSounds` | `free_sound(idx, host)` (выцеп из хэша + `FS_FreeSound`) / `free_sounds(host)` (`S_StopAllSounds` + memset + `num=0`) |
| `S_BeginRegistration` / `S_EndRegistration` | `begin/end_registration(host)`: seq++, `*default`-слот 0, ambients из `GI`, stale-free по touchFrame, load-all |
| `S_RegisterSound` | `register_sound(name, host) -> SoundT`: `!dma→0`, `!`-предложение→`SENTENCE_INDEX`, срез до 2 ведущих `/\`, не найден→`-1` |
| `S_GetSfxByHandle` | `get_sfx_by_handle(handle, host) -> Option<usize>` |

C-алиасы методов (`S_LoadSound` и т.д.) — тонкие обёртки. Dedup-хелперы
с реальными формулами: `com_hash_key` (crclib.c:600), `com_fix_slashes`
(common.c:190), `q_pretifymem`/`q_memprint` (crtlib.c:422, с запятыми).

### WAV (по заданию батча, за trait-байт-сорсом)

`parse_wav(buffer) -> Result<WavData, WavError>` — byte-exact PCM-путь
`Sound_LoadWAV` (snd_wav.c:143-306, чужой файл, подключён как дефолт
`SoundHost::load_sound`): RIFF/WAVE, fmt (tag 1; width=`bits/8`),
cue→LIST/mark loop (loopstart, samples из петли), data chunk,
`samples /= channels`, `size = samples*width*channels`, 8-бит
unsigned→signed (`-128`). fmt=85 → `WavError::MpegInWav{offset}` (payload
data-чанка) → `load_mpg`. Дефолтный `load_sound` логирует отказы теми же
текстами `MsgDev`, что в C.

## Stub / нейтральные дефолты (trait `SoundHost`; REALIZATION pass, без `todo!()`)

- `load_mpg` — `Sound_LoadMPG` (snd_mp3.c), codec-bound: дефолт `None`,
  реальный декодер — переопределение хоста (W3-B063 API не ложится, см. выше).
- `sound_process` — `Sound_Process` (snd_utils.c:255, ресемпл; C может
  заменить указатель — здесь owned in/out): дефолт identity no-op.
- `stop_all_sounds` — `S_StopAllSounds` (s_main.c): дефолт no-op.
- `read_file` — `FS_LoadFile` байт-сорс (реальный FS — вне файла): дефолт `None`.
- `msg` / `msg_dev` — no-op; `ambient_sound` — пустая строка (консоль/`GI` движка).
- `free_sound` — дефолт REAL (drop пака). `dma_initialized` — дефолт false.

`SimpleSoundHost` (в крейте): ФС картой имя→байты (точный ключ, иначе
`name.wav` — тестовое упрощение), консоль в `messages`, identity
`sound_process` с записью вызовов, счётчики free/stop/mpg.

## Типы (dedup, локальные минимальные)

`WavData` (wavdata_t, common.h:720; `byte*`+size → `Vec<u8>`+size),
`Sfx` (sfx_t, sound.h:97; `hashNext` → `Option<usize>`), `SoundT=i32`,
`FindNameResult`, `SoundListReport`, `WavError`. Константы: `MAX_SFX=8192`,
`MAX_SFX_HASH=2048`, `MAX_STRING=256`, `NUM_AMBIENTS=4`,
`SOUND_11K/22K/32K/44K/DMA_SPEED`, `SOUND_RESAMPLE=1<<12`,
`SENTENCE_INDEX=-99999`, `WF_*`, `D_*` — все помечены `dedup` в doc.

## Тесты (23, в `src/lib.rs`, запуск — за оркестратором)

test/skip char, hash точный (97/1676), memprint (86.13 Kb; пороги строго `>`), FixSlashes,
default sound, WAV PCM16 mono / PCM8 stereo signed / cue-loop / 7 ошибок /
MPG offset=44, find+register (FixSlashes, срез слэшей ×2, in_cache),
too-long+dma-off, fallback+`*DEFAULT`, `*real.wav` strip + реальный WAV,
ресемпл-таблица 6 частот, end_registration stale-free, free+reuse slot,
sentence handle, free_sounds reset, sound_list (3 звука, 88216 байт),
ambient registration, MPG-via-host, default-host нейтральные дефолты (REALIZATION).

## NEEDS (интегратор)

1. **Dedup типов**: `WavData`/`Sfx`/`SoundT` слить с `common.h`/`sound.h`
   каноном; `ambient_sfx`/`snd_ambient` (s_main.c) и `dma.initialized`
   сейчас — поля `SoundRegistry`/`SoundHost`, при интеграции вынести
   владельцам.
2. **`FS_LoadSound` диспетчер (`snd_main.c`) не портирован** (другой файл):
   подбор по расширению из `sound.loadformats`, `FS_StripExtension`,
   `#`-buffer hack, формат-строки путей. Дефолт трейта = `read_file` +
   `parse_wav`; `SimpleSoundHost` пробует только `name.wav`.
3. **MPG**: `load_mpg` — нейтральный дефолт `None` (REALIZATION; W3-B063 generic-бэкенд не ложится); при реализации хостом: MPG-в-WAV payload в C при
   `<16384` байт паддится temp-буфером до 16384 — здесь передаётся точный
   срез (декодера пока нет, расхождение не наблюдаемо). Stream-функции
   `Stream_OpenWAV` и др. (snd_wav.c:313+) в `s_load.c` отсутствуют — не
   портированы.
4. **Сохранённые квирки C** (не «чинено»): register при `!dma` возвращает
   0 (коллизия со слотом 0); `S_FindName` печатает «S_FindSound» в
   too-long; ресемпл пропускает ровно 11025/22050 и >32000;
   `S_SoundList_f` пропускает `touchFrame==0`; `free_sound` не уменьшает
   `num_sfx` (дырки переиспользуются первым пустым слотом);
   `S_TestSoundChar` смотрит первые 2 символа.
5. **Отклонения только в UB/невалидных местах**: обрезанный WAV →
   `WavError::Truncated` вместо OOB-чтения в C; индексы вне диапазона в
   `load_sound`/`free_sound` → `None`/no-op вместо разыменования мусора;
   `create_default_sound` зануляет буфер (C `Mem_Alloc` — мусор);
   `skip_sound_char` без NULL (в Rust не представим). На валидных путях
   поведение 1:1.
6. `eq_ignore_ascii_case` для `"*default"` — ASCII-подмножество
   `Q_stricmp`; пути звуков ASCII, расхождение только на не-ASCII именах.

## Итог

402 строки C → 12/12 функций REAL (+ WAV-парсер PCM byte-exact за трейтом);
7 trait-точек с нейтральными дефолтами (MPG→None, ресемпл→identity,
stop/консоль→no-op, FS-read→None, GI→`""`); `todo!()` не осталось;
23 unit-теста, `cargo test` GREEN (23 passed / 0 failed).

## FIX PASS (центральный FAIL 21/1)

- `tests::memprint_exact`: ожидание `"88,200 bytes"` для 88200 было неверно.
  В C (`crtlib.c:436-446`, `Q_pretifymem`) пороги строгие: `>1Mb`→Mb,
  `>1Kb`→Kb, иначе bytes. 88200>1024 → `88200/1024=86.13` → `"86.13 Kb"`.
  Rust-имплементация уже была 1:1 с C — исправлен только тест (+границы
  `1024→"1,024 bytes"`, `1MiB→"1,024 Kb"`). Прод-код не тронут.
