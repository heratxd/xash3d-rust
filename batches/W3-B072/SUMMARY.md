# W3-B072 — platform/android/dlsym-weak.{cpp,h} (94 + 21 строк)

Android-only: оригинал целиком под `#ifdef __ANDROID__` — кастомный
`dlsym_weak()` в обход бага bionic libc на Android < 5.0. libc-`dlsym`
не вызывается: резолв идёт вручную по таблицам `soinfo` линкера bionic.

## API готово (реально, `src/lib.rs`)

- `elfhash` / `elfhash_bytes` / `elfhash_cstr` — SysV ELF-хэш оригинала
  1-в-1 (wrapping-`u32`, стоп на `\0`); `bucket_index(hash, nbucket)`
  (`None` при `nbucket==0`, в C там UB).
- Константы `STB_LOCAL`/`STB_GLOBAL`/`STB_WEAK`, `SHN_UNDEF`;
  `elf_st_bind` / `elf_st_type` (`st_info >> 4` / `& 0xf`).
- `ElfSym` (модель `Elf_Sym`: `st_name/st_info/st_other/st_shndx/st_value/st_size`,
  `new`/`from_info`, предикаты `is_global_or_weak` / `is_undef` /
  `is_defined_global_or_weak`) и `SoInfo` (модель `soinfo`:
  `symtab/strtab/bucket/chain/base`, `nbucket()` из длины `bucket`).
- Поиск — приоритет оригинала как есть: `bucket[hash % nbucket]` →
  цепочка `chain[]` → точное байтовое сравнение имени (`strcmp`) →
  только `GLOBAL|WEAK` и `st_shndx != SHN_UNDEF` → первый подходящий
  в порядке цепочки побеждает (GLOBAL не приоритетнее WEAK!),
  LOCAL/UNDEF пропускаются. API: `SoInfo::lookup_candidates`
  (`Vec` в порядке цепочки), `lookup_by_hash`, `lookup`,
  `address_of` (`st_value + base`, wrapping), `resolve`;
  свободные формы `soinfo_elf_lookup`, `dlsym_handle_lookup`,
  `dlsym_weak_in`, `symbol_address` — сигнатуры/семантика C.
- Трейт `WeakSymbolResolver` (`lookup_handle` обязательный,
  `dlsym_weak`/`resolve`/`resolve_or_err` — дефолтные) + реальный
  `InMemoryResolver` поверх ручных `SoInfo` по хэндлу `usize`;
  ошибка резолва — `LookupFailure` с тэгом `DYLSYM_WEAK_LOG_TAG`
  (`"dlsym-weak"`, как аргумент `__android_log_print` в оригинале).

## REALIZATION (W3-B072): реальный нативный резолв

Было: 3 стаба с паникой при вызове (нативный Android-резолвер +
свободные `dlsym_weak`/`dlsym_native`/`dlopen_native`), нужен был libc.

Стало (`src/lib.rs`, без новых зависимостей — только FFI):

- `extern "C"` блок `dlopen`/`dlsym`/`dlclose`/`dlerror` +
  `#[link(name="dl")]` на Linux/Android (`#[cfg(unix)]`).
- Константы `RTLD_LAZY`/`RTLD_NOW`/`RTLD_GLOBAL`/`RTLD_LOCAL`,
  `RTLD_DEFAULT` (= трейтовый хэндл 0) — значения glibc/Linux/Android.
- `dlopen_native` / `dlsym_native` / `dlclose_native` — настоящие вызовы:
  `&str` → `CString` (внутренний `\0` → graceful NULL без паники),
  NULL-хэндл в `dlsym_native` — валидный `RTLD_DEFAULT`.
  Плюс `dlerror_string()` (текст последней `dlerror`) для диагностики.
- `NativeWeakSymbolResolver` (+ алиас `LinuxWeakSymbolResolver`,
  хелперы `open`/`close`/`lookup`) за существующим трейтом
  `WeakSymbolResolver`: трейтовый `handle` — `usize` от `dlopen`,
  реально вызывает `dlsym_native`, адрес — как `usize as u64`.
- `AndroidWeakSymbolResolver` и свободная `dlsym_weak`: на Linux/desktop
  делегируют в настоящий `dlsym` (линкер glibc сам разрешает
  weak/Global-приоритет и пропускает UNDEF, табличная логика выше
  при этом не тронута). На Android — `cfg(target_os = "android")`:
  ручной обход версионного layout таблиц bionic `soinfo` не
  воспроизводится, возвращается graceful `None`/NULL;
  `resolve_or_err` отдаёт `LookupFailure` с тэгом `DYLSYM_WEAK_LOG_TAG`
  — паники/UB-чтения нет. Сам `__android_log_print` не вызывается
  (лог — на стороне вызывающего, как в оригинале тег + сообщение).
- Не-unix платформы: все нативные функции — graceful NULL/`None`/`false`.

Проверка: `cargo test` — 11/11 (10 прежних табличных + новый
`native_dlopen_dlsym_real`: реальный `dlopen`/`dlsym` по `libm.so.6`
(`cos`), промах символа, `\0` в имени, `RTLD_DEFAULT`-`puts`
через NULL-хэндл, трейтовые `Native`/`Android`-резолверы, `dlclose`);
`cargo check --target aarch64-linux-android` — OK (Android cfg-путь
компилируется). Лог: `/tmp/opencode/real-w3b072/test.log`.

## Отличия от C (осознанные)

- Битые таблицы не UB/не зависают: выход за `bucket/chain/symtab`,
  `st_name` вне `strtab`, `nbucket==0`, цикл в цепочке — поиск
  обрывается (`None`), шагов не больше `max(chain,symtab)+1`.
- `ElfSym.st_value/st_size` — `u64` (в bionic того поколения 32-битные
  поля); точную битность/лейаут даст только нативный адаптер (см. NEEDS).
- BFS по дереву зависимостей из TODO оригинала не делается — как в C,
  только указанный модуль.

## NEEDS (осталось, только Android)

- Точный layout bionic `soinfo` + `Elf_Sym`/`Elf32`/`Elf64` по ABI
  (нужны заголовки `linker.h` конкретной Android-версии) и `base`/load_bias;
  после этого Android-путь (`cfg(target_os = "android")`, сейчас graceful
  `None`/NULL) можно реализовать поверх таблиц, а не через `dlsym`
  (иначе теряется смысл шима для Android < 5.0).
- Интеграция: точка вызова в Android-платформенном коде движка —
  кто хранит хэндлы модулей и зовёт резолвер вместо libc `dlsym`.
- Проверка на устройстве/образе Android < 5.0 (или хотя бы на современном
  Android с настоящим `soinfo`) — не делалась; проверены только
  Linux/desktop тесты (11/11) и кросс-компиляция `aarch64-linux-android`.
