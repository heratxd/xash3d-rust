# W0-B011 — порт `xash3d/engine/common/crtlib.c` + `crtlib.h` (crtlib-часть)

Крейт: `batches/W0-B011/` (`w0_b011`, edition 2021, **zero deps**, только `std`).
Код: `src/lib.rs`, тесты: inline-модуль (25) + `tests/api.rs` (1) = **26 тестов, `cargo test` зелёный**.

Источники: `crtlib.c` (546 строк), секция crtlib в `crtlib.h` (~стр. 153–315),
плюс реализации `Q_str*` из `crtlib_inline.h` (подключается в конце crtlib.c).
Тронут только `batches/W0-B011/`.

## Конвенции порта

- **Safe slice API — основное.** Слайс `&[u8]`/`&str` трактуется как C-строка:
  содержимое кончается на первом `0` или на конце слайса. Буферные функции
  принимают `dst: &mut [u8]` и возвращают те же значения, что C.
- **Pointer-твины** (`..._ptr`, `unsafe fn`, с `SAFETY:`-контрактом) реализуют
  C-циклы вручную, без libc; поведение при достаточном буфере — как в C.
- **Null-варианты** с суффиксом `_opt` повторяют C-проверки `NULL`
  (`Q_strlen(NULL)=0`, `Q_strcmp(NULL,x)=-1`, `Q_isdigit(NULL)=false`, …).
- Семантика сверена с переносимой (не-`XASH_FASTSTR`) веткой
  `crtlib_inline.h`. Возвраты: `Q_strcpy/Q_strncpy` → длина src;
  `Q_strcat/Q_strncat` → would-be длина (`strl*`, размер включает NUL);
  сравнения → ровно `-1/0/1`.

## API: статус

### Реализовано (done) — crtlib.c + crtlib_inline.h

| C | Rust |
|---|---|
| `Q_toupper`, `Q_tolower` | `q_toupper(u8)->u8`, `q_tolower(u8)->u8` (ASCII, иначе identity) |
| `Q_strnupr`, `Q_strnlwr` (+ макросы `Q_strupr/Q_strlwr`, size=99999) | `q_strnupr/q_strnlwr(&[u8], &mut [u8])`, `q_strnupr_ptr/q_strnlwr_ptr`; удобные `q_strupr/q_strlwr/q_strupr_str/q_strlwr_str` |
| `Q_isdigit` | `q_isdigit(&[u8])->bool` (пустая → false), `q_isdigit_opt` |
| `Q_strlen` | `q_strlen`, `q_strlen_opt`, `q_strlen_ptr` |
| `Q_strcpy`, `Q_strncpy` | `q_strcpy(dst,src)->usize`, `q_strncpy(dst,src,size)->usize` — фактически `strlcpy`: всегда NUL, возврат = `strlen(src)`. Pointer-твины `q_strcpy_ptr/q_strncpy_ptr` |
| `Q_strcat`, `Q_strncat` | `q_strcat`, `q_strncat` (`strlcat`: size = буфер с NUL, возврат = would-be длина), `q_strcat_ptr/q_strncat_ptr` |
| `Q_strchr`, `Q_strrchr` | `q_strchr/q_strrchr -> Option<usize>` (поиск `0` → позиция терминатора), `q_strchr_ptr/q_strrchr_ptr -> *const u8` |
| `Q_strcmp`, `Q_stricmp`, `Q_strncmp`, `Q_strnicmp` | `q_strcmp/q_stricmp/q_strncmp/q_strnicmp -> i32 (-1/0/1)`, `*_opt` (NULL-правила), `*_ptr` |
| `Q_atoi` | `q_atoi(&[u8])->i32`, `q_atoi_opt`, `q_atoi_str` |
| `Q_atof` | `q_atof(&[u8])->f32`, `q_atof_opt`, `q_atof_str` |
| `Q_atov` | `q_atov(&mut [f32], &[u8])`, `q_atov_vec` |
| `_copystring` / макрос `copystring` | safe: `q_copystring(&[u8])->Vec<u8>`, `q_copystring_opt`, `copystring(Option<&str>)->Option<String>` |
| `Q_starcmp` (static в C) | `q_starcmp` (публично, для тестов) |
| `Q_stricmpext` | `q_stricmpext(&[u8],&[u8])->bool`, `q_stricmpext_str` |
| `Q_strstr`, `Q_stristr` | `q_strstr/q_stristr -> Option<usize>`, `q_strstr_ptr/q_stristr_ptr` |
| `Q_pretifymem` + макрос `Q_memprint` | `q_pretifymem(f32,i32)->String`, `q_memprint(f32)->String` |
| `Q_timestamp` (чистое ядро) | `q_timestamp_with(i32,&TimeParts)->Option<String>` + `TimeParts` |
| `Q_vsnprintf/Q_snprintf/Q_sprintf`, макрос `Q_vsprintf` | `q_vsnprintf(dst,&str)`, `q_snprintf/q_sprintf/q_vsprintf(dst,Arguments)->i32`, pointer-твины `q_vsnprintf_ptr/q_snprintf_ptr/q_sprintf_ptr` — см. оговорку про varargs ниже |
| `va` | `va(Arguments)->String` |
| `_Q_memcpy/_Q_memset/_Q_memcmp/_Q_memmove` (debug-с-варианты) | `q_memcpy_ptr/q_memset_ptr/q_memcmp_ptr/q_memmove_ptr` (unsafe, с filename/fileline); safe: `q_memcpy/q_memmove/q_memmove_within/q_memset/q_memcmp/q_memcmp_n` (макросы `Q_mem*` = libc в C) |
| константы/enum из crtlib.h | `TIME_FULL..TIME_FILENAME`, `CMD_EXTDLL/CLIENTDLL/LOCALONLY`, `CVAR_*` (флаги cvardef.h, значения), `CmdSource`/`cmd_source_t`, `setpair_t`, `xcommand_t`, `byte`, `qboolean`, `string`/`MAX_STRING` |

### Частично / stub (todo!)

| C | Статус |
|---|---|
| `_copystring` (pointer-версия `_copystring_ptr`) | **stub `todo!()`** — нужна zone-аллокация `_Mem_Alloc` (zone.c). Safe-версии выше покрывают семантику |
| `Q_timestamp(format)` | **stub `todo!()`** — нужны `time()`/`localtime()` (OS-таймзона, в std с zero deps нет). Неизвестный формат → `None` без паники; чистое ядро — `q_timestamp_with` |
| `Q_vsnprintf/Q_snprintf/Q_sprintf/va` | **частично**: C varargs/`%`-формат не интерпретируется. Safe-версии принимают Rust `std::fmt::Arguments` (вызов: `q_snprintf(buf, format_args!(...))`); pointer-твины принимают уже отформатированную NUL-строку и воспроизводят только логику обёртки (усечение + `-1`) |

### Не портировано (объявлено в crtlib.h, реализовано в других файлах)

Это не crtlib.c, портировать в рамках батча нельзя без тех подсистем:

- cvar.c: `Cvar_FindVar, Cvar_RegisterVariable, Cvar_Get, Cvar_Set, Cvar_Set2,
  Cvar_LookupVars, Cvar_FullSet, Cvar_SetLatched, Cvar_SetFloat,
  Cvar_VariableValue/Integer/String, Cvar_DirectSet, Cvar_Reset,
  Cvar_SetCheatState, Cvar_Command, Cvar_WriteVariables, Cvar_Init,
  Cvar_Userinfo, Cvar_Serverinfo, Cvar_Unlink`; структура `convar_t` (живёт в
  cvar-слое, портируются только `CVAR_*`-константы).
- cmd.c: `Cbuf_Init/Clear/AddText/AddFilterText/InsertText/Execute`,
  `Cmd_Argc/Args/Argv/Init/Shutdown/Unlink/AddCommand/AddRestrictedCommand/
  AddGameCommand/AddClientCommand/RemoveCommand/Exists/LookupCmds/GetMapList/
  GetDemoList/GetMovieList/TokenizeString/ExecuteString/ForwardToServer`.
- zone.c: `_Mem_Realloc/_Mem_Alloc/_Mem_AllocPool/_Mem_FreePool/_Mem_EmptyPool/
  _Mem_Free/_Mem_Check, Mem_IsAllocatedExt, Mem_PrintList, Mem_PrintStats`
  (+ макросы `Mem_*`).
- Альтернативные пути сборки, не включённые в порт: `XASH_FASTSTR`
  (word-at-a-time версии тех же функций — взята переносимая семантика),
  `XASH_USE_STB_SPRINTF` (сторонний printf, портируется только обёртка).

## NEEDS

1. **zone.c `_Mem_Alloc`** — для `_copystring_ptr` (mempool-аллокатор с
   filename/fileline-учётом).
2. **Host time-слой** (`time`/`localtime`+таймзона) — для `q_timestamp`;
   `strftime`-имена месяцев в C локаль-зависимы, здесь фиксирован английский.
3. **C-printf интерпретатор** (`%d/%f/%s…`+`va_list`), если нужна точная
   C-семантика форматирования вместо Rust `format_args!`.
4. **`Sys_Error`** — в debug mem-функциях заменён паникой с тем же текстом
   сообщения (в т.ч. сохранён перепутанный ярлык в `_Q_memcmp`).
5. Подсистемы cvar/cmd/zone целиком (см. список выше) — отдельные батчи.

## Отклонения от C (все задокументированы в коде)

- **Безопасность вместо UB**: safe-твины клампят записи в `dst` (C при
  переполнении пишет мимо буфера); `q_strcat` без NUL в dst ничего не пишет;
  `buffersize==0` в snprintf → `-1` (C пишет `buffer[-1]`). Pointer-твины
  сохраняют C-контракт «без хватает буфера — UB вызывающего».
- **`Q_strchr`**: инлайн-версия Xash не проверяет `s[0]` (off-by-one баг) и
  не находит `'\0'`; портирована libc-семантика (`XASH_SKIPCRTLIB`-путь).
- **Сравнения** возвращают `-1/0/1`, а не разницу байт как libc (знак тот же);
  байты сравниваются как unsigned (fast-вариант C так и делает; не-fast
  сравнивает signed `char`, для байт >127 знак может отличаться).
- **Воспроизведены C-кварки**: `Q_strncmp(n=0)=0`, `n<0` — без лимита;
  `Q_strstr/Q_stristr` с пустым needle → `None` (не как libc);
  `Q_stricmpext` игнорирует хвост текста; в `Q_starcmp` верхний регистр сразу
  после `*` не матчит строчный текст; `Q_atof` — второй `.` перезаписывает
  позицию десятичной точки (`"1.2.3"→12.3`), экспоненты нет; `Q_atov` —
  усечение входа до 255 символов и двойной пробел (`"1  2"`, siz=3 → `[1,2,2]`);
  `Q_atoi/Q_atof` `'\xff` → `-1` (sign-extend `char` через `i8`).
- **Переполнение чисел**: `Q_atoi` — wrapping (в C signed overflow = UB);
  `Q_pretifymem` — `f32 as i32` насыщается (в C `(int)` переполнения = UB),
  округление дробной части — Rust, в C — printf (тай-брейки могут отличаться
  на 1 в последней цифре).
- **Статические буферы C не воспроизведены**: `Q_pretifymem` (кольцо 8×32),
  `va` (кольцо 256×1024) и `Q_timestamp` (static string) возвращают owned
  `String`/`Vec`; у `va` сохранено усечение до 1023 байт.
- **Пороги `Q_pretifymem`** строгие (`>`): 1024 → `1,024 bytes`,
  1 MiB → `1,024 Kb`; минус считается позицией цифры (`-,123 bytes`).

## Тесты (26)

Pure-функции с известными значениями: atoi/atof (hex, char-literal, пробелы,
`+` не обрабатывается), atov (вкл. двойной пробел), строки/буферы
(strcpy/strlcpy-семантика, strlcat-окна, усечения), chr/rchr, cmp-семейство
(+NULL-правила), strstr/stristr (+пустой needle), stricmpext (wildcards,
escape, оба кварка), pretifymem (все пороги), snprintf-обёртка (fit/truncate/-1),
va (усечение 1023), mem safe+pointer (вкл. overlapping memmove, panic на NULL
dest с текстом Sys_Error), timestamp pure-ядро (все 6 форматов), константы.
Stub-функции покрыты `should_panic`/`catch_unwind`-проверками, что они падают.
## DEDUP wave1C

Добавлен `xtypes = { path = "../../xash3d-rs/xtypes" }` в `[dependencies]` (`Cargo.toml`).

### Replaced (1) — заменён одним `pub use xtypes::{byte};`

- `byte` — `u8`, идентичен канону; локальный `pub type byte = u8;` удалён.

### Kept (1) + reason

- `qboolean = bool` — KEPT: canon `qboolean` — `#[repr(C)] enum {False=0, True=1}` (4 байта); локальная сигнатура — `bool` (правило «qboolean bool/i32 → KEEP local»: публичная семантика типа — bool, в самом крейте после определения тип не используется).

Примечание: `string = [u8; MAX_STRING]` оставлен локально — такого имени в каноне нет (`string_t = i32` — другой тип, не кандидат на дедуп).

### Counts (verbatim)

- Replaced: 1 (`byte`)
- Kept: 1 (`qboolean`) + `string` (нет в каноне)
- Tests: `cargo test` (с `CARGO_TARGET_DIR=/tmp/opencode/dedup-W0-B011`) — `25 passed; 0 failed; 0 ignored` (unit), `1 passed; 0 failed; 0 ignored` (integration, `tests/api.rs`), `0 passed; 0 failed` (doc-tests). Совпадает с исходными 25+1/0.
- Очищено: локальные `target/` и `Cargo.lock` удалены.

## REALIZATION (W0-B011 cleanup)

Стабы выше («Частично / stub», NEEDS пп. 1–2) закрыты; разделы выше не переписаны, этот раздел их supersede-ит.

- **Counts**: `todo!()` в `src/lib.rs`: **2 → 0** (плюс 1 упоминание в doc-комментарии убрано; `grep -c 'todo!'` = 0). Тесты: **26 → 26** (25 unit + 1 integration), API-сигнатуры не менялись.
- **`q_timestamp`** — реальная реализация через libc FFI (`extern "C" time/localtime/strftime`, без крейтов; `#[repr(C)] CTm` — glibc-layout `struct tm`, лишние поля не читаются, указатель потребляет сам `strftime`): те же C-форматы (`%b%d %Y [%H:%M.%S]`, `%b%d %Y`, `%H:%M.%S`, `%H:%M`, `%Y`, `%b%Y-%d_%H.%M.%S`), буфер 256 байт (C `string`), неизвестный формат → `None` (C `return NULL`), `localtime == NULL`/`strftime == 0` → `None` (в C возврат `strftime` игнорируется; для этих форматов 0 недостижим). Месяцы — libc/locale как в C (чистое ядро `q_timestamp_with` по-прежнему фиксирует английские).
- **`_copystring_ptr`** — alloc-сиама (trait/hook) в батче нет, zone-аллокатора нет: реализация через `Box::leak` (`Box<[u8]>` из `strlen(s)+1` байт с NUL), `s == NULL` → `NULL` как в C. Контракт владения (задокументирован в doc-комментарии): указатель валиден весь жизненный цикл процесса, перезаписываем на `strlen+1` байт, вызывающий **не освобождает** его (в C реклеймит пул; здесь намеренная утечка, эквивалент pool-owned до `Mem_FreePool`). `mempool`/`filename`/`fileline` принимаются для совместимости сигнатуры и игнорируются (null-pool допустим).
- **Тесты**: `stubs_panic` заменён `copystring_ptr_and_timestamp_real` (тот же 1 тест, число 26 сохранено): NULL→NULL, содержимое+NUL, мутабельность, независимость аллокаций, пустая строка; `q_timestamp` — форма/длины всех 6 форматов + `99 → None` (значение зависит от часов, не ассертится). Живая сверка примером: `Dec14 2026 [19:04.57]` = системное время до секунды.
- **Проверка**: `CARGO_TARGET_DIR=/tmp/opencode/real-w0b011 cargo test` — `25 passed; 0 failed` (unit) + `1 passed; 0 failed` (integration) + 0 doc-тестов; варнингов от `w0_b011` нет (только предсуществующие из `xtypes`).
- **Очищено**: локальные `Cargo.lock`/`target/`/`examples/` (временный realcheck) удалены; тронут только `batches/W0-B011/`.
