# W3-B073 — `engine/platform/android/linker.h` (202 строки) → Rust

Крейт: `batches/W3-B073/` (`w3_b073`, edition 2021, **zero deps**, только `std`).
Код: `src/lib.rs`. Тронут только `batches/W3-B073/`. PASS 1: файлы только,
`cargo test` гоняет оркестратор централизованно.

Оригинал целиком под `#ifdef __ANDROID__` (+ include guard `_LINKER_H_`):
bionic-линкер Android, типы для GDB (`link_map_t`/`r_debug`) и `soinfo`.
Включает `<unistd.h>`, `<sys/types.h>`, `<elf.h>`, `<sys/exec_elf.h>`, `<link.h>`.

## REALIZATION (W3-B073)

- **Before**: 5 методов `Soinfo::call_constructors` /
  `call_destructors` / `call_pre_init_constructors` / `call_array` /
  `call_function` — с телами-заглушками под будущую реализацию
  (паника при вызове; в задании PASS числились как 2 `Call*`-метода).
- **After**: ни одной такой заглушки в `src/lib.rs` нет.
  - Android (`#[cfg(target_os = "android")]`): extern-блок с реальными
    сигнатурами оригинала (`linker.h:174-180`, `this: *mut Soinfo`
    первым аргументом) — `soinfo_CallConstructors` /
    `soinfo_CallDestructors` / `soinfo_CallPreInitConstructors` /
    `soinfo_CallArray(this, array_name, functions, count, reverse)` /
    `soinfo_CallFunction(this, function_name, function)`; методы
    `Call*` зовут их unsafe-вызовом. Имена `soinfo_Call*` — shim-имена
    этого крейта (настоящий bionic — C++-манглинг, не `extern "C"`;
    см. NEEDS п.2), сигнатуры — 1-в-1 по заголовку.
  - Desktop (`#[cfg(not(target_os = "android"))]`): graceful neutral
    тела — no-op: function-указатели не вызываются, поле
    `constructors_called` не трогается, паник нет.
- API и тесты PASS 1 сохранены; добавлен desktop-тест
  `call_methods_neutral_on_desktop` (все 5 методов, счётчик вызовов
  остаётся 0). Проверка: `cargo test` — 8 passed (лог
  `/tmp/opencode/real-w3b073`); дополнительно
  `cargo check --target aarch64-linux-android` — ok (android-ветка
  компилируется; линковка против живого bionic не проверялась).

## API готово (реально, `src/lib.rs`)

- Page-хелперы из макросов: константы `PAGE_SIZE`/`PAGE_MASK`
  (dedup из `<unistd.h>`, в файле не заданы) и `page_start` / `page_offset` /
  `page_end` (`const fn`, тот же wrapping, что unsigned-арифметика C).
- `LinkMapT` (`link_map_t`, repr(C)): `l_addr/l_name/l_ld/l_next/l_prev`,
  `Default`/`new` (нулевые указатели), `has_next`/`has_prev`.
- `RT_CONSISTENT`/`RT_ADD`/`RT_DELETE` (0/1/2) + enum `RDebugState`
  (`from_i32`, `Default=Consistent`); `RDebug` (`r_debug`, repr(C)) —
  в оригинале под `#if 0`, перенесён, помечен отключённым в оригинале.
- Флаги `FLAG_LINKED=1`, `FLAG_EXE=4`, `FLAG_LINKER=0x10`;
  `SOINFO_NAME_LEN=128`; `USE_RELA` — bool под тем же гейтом, что
  `#define USE_RELA 1` при `__LP64__`.
- `LinkerFunctionT` (`linker_function_t = unsafe extern "C" fn()`).
- `Soinfo` (`soinfo`, repr(C), все поля и порядок 1-в-1):
  `name[128]`, `phdr`, `phnum`, `entry`, `base`, `size`, `dynamic`,
  `next`, `flags`, `strtab`, `symtab`, `nbucket`, `nchain`, `bucket`,
  `chain`, preinit/init/fini массивы+счётчики, `init_func`/`fini_func`,
  `ref_count`, `link_map`, `constructors_called`, `load_bias`,
  `has_DT_SYMBOLIC` — плюс условные поля оригинала через `cfg`:
  `unused1/2/3` и `plt_got` (`not LP64`), `plt_rela/rela` против
  `plt_rel/rel` (`LP64` против не-LP64), `ARM_exidx/_count` (`arm`),
  `mips_symtabno/local_gotno/gotsym` (`mips|mips64`),
  `has_text_relocations` (не-LP64).
  Методы: `new`/`Default` (нулевая структура), `name_bytes`/`name_lossy`
  (до первого NUL), `has_flag`/`is_linked`/`is_exe`/`is_linker`,
  `translate_addr` (`vaddr + load_bias`, wrapping — как в комментарии поля).

## Dep types (local, dedup)

- ELF из `<elf.h>`: `Elf64Phdr`/`Elf32Phdr` (56/32 Б, порядок полей
  у 32- и 64-битных записей разный — соблюдён), `Elf64Dyn`/`Elf32Dyn`,
  `Elf64Sym`/`Elf32Sym`, `Elf64Rela`/`Elf32Rela`, `Elf64Rel`/`Elf32Rel`;
  адаптивные алиасы `ElfPhdr`/`ElfDyn`/`ElfSym`/`ElfRela`/`ElfRel`/`ElfAddr`
  (+ алиасы в C-стиле `Elf_Phdr` и т.д.) выбираются по
  `target_pointer_width`. Union `d_un` у Dyn свёрнут в `d_val`.
  Интегратору: dedup с каноническими ELF-типами движка при слиянии.

## Android-only refs (документированы, тел нет)

- `extern "C"`-блок: `libdl_info` (`static mut`) и 10 функций —
  `do_android_update_LD_LIBRARY_PATH`, `do_dlopen`, `do_dlclose`,
  `dlsym_linear_lookup`, `find_containing_library`, `dladdr_find_symbol`,
  `dlsym_handle_lookup`, `debuggerd_init`, `notify_gdb_of_libraries`,
  `linker_get_error_buffer`, `linker_get_error_buffer_size`.
  Сигнатуры — по заголовку 1-в-1 (`Elf_Sym*` → `*mut ElfSym` и т.д.).
  Тел в заголовке нет; на не-Android хосте символов нет.
- Методы `Soinfo::call_constructors` / `call_destructors` /
  `call_pre_init_constructors` / `call_array` / `call_function` —
  REALIZATION, см. выше: Android — extern-вызовы
  `soinfo_Call*` с реальными сигнатурами, desktop — neutral no-op
  (частные C++-методы bionic-линкера, `CallArray/CallFunction`
  в оригинале `private:`).

## Отклонения от C (осознанные)

- **C++-манглинг**: оригинал — C++-заголовок, все символы кроме
  `notify_gdb_of_libraries` имеют C++ linkage. Здесь объявлены
  `extern "C"` под теми же именами: совпадёт только
  `notify_gdb_of_libraries`; для остальных нужен `link_name`
  с манглингом конкретной версии bionic (см. NEEDS).
- `init_func`/`fini_func`/`r_brk`: `Option<LinkerFunctionT>`
  (None = NULL в C) вместо голого fn-указателя — тот же размер.
- `bool` в repr(C) полях (`constructors_called` и др.) — как C++ `bool` (1 Б).
- `Soinfo32` отдельной структурой не заведён: 32-битный layout даёт
  тот же `Soinfo` при 32-битной цели (`cfg` на полях, как макросы в C);
  на 64-битном хосте 32-битный layout не мемоделируется.

## NEEDS

1. **Android-происхождение**: настоящий bionic-линкер конкретной
   Android-версии (layout `soinfo` менялся между релизами; этот —
   из данного дерева `xash3d`). При Android-сборке прилинковать
   объект линкера либо вырезать модуль.
2. **Манглинг**: восстановить C++-имена символов (`_Z...`) для
   `do_*`/`dlsym_*`/`linker_*`/`debuggerd_init`/`libdl_info` или
   собирать обёртку на стороне C++ линкера. Также: shim-имена
   `soinfo_Call*` android-extern-блока (`src/lib.rs`) заменить на
   реальные манглированные `soinfo::Call*` bionic конкретной
   Android-версии либо дать C++-обёртку — линковка против живого
   bionic в REALIZATION не проверялась (только
   `cargo check --target aarch64-linux-android`).
3. **PAGE_SIZE**: 4096 в dedup `<unistd.h>`; на 16K-страничных
   устройствах — `sysconf(_SC_PAGESIZE)` или bionic-константа;
   page-хелперы тогда станут runtime, а не `const`.
4. **Dedup ELF-типов** с каноническими типами движка (`Elf_Phdr` и др.)
   при интеграции; перепроверить свёрнутый union `d_un`.
5. Интеграция: кто владеет цепочкой `Soinfo*` (`next`, `link_map`) и
   зовёт `do_dlopen`/`dlsym_handle_lookup` — в этом заголовке потребителей нет.
6. Проверка на устройстве/образе Android — в PASS 1 не делалась.

## Тесты (inline `#[cfg(test)]`, 8 активных на LP64-хосте / 9 определений; +1 REALIZATION)

page-математика, значения флагов/`SOINFO_NAME_LEN`, `RT_*`/`RDebug`,
размеры ELF-структур, layout `LinkMapT` (5 указателей),
нулевая `Soinfo` + хелперы (имя до NUL, `load_bias`, флаги),
точный LP64-layout `Soinfo` (offsets `phdr=128`, `dynamic=168`,
`plt_rela=240`, `ref_count=336`, `link_map=344`, `load_bias=392`,
size=408; `#[cfg(64)]`), 32-битная ветка (`unused*`, `plt_got`,
`plt_rel`, `has_text_relocations`; `#[cfg(not(64))]`).
REALIZATION: `call_methods_neutral_on_desktop`
(`#[cfg(not(target_os = "android"))]`) — все 5 `Call*` не вызывают
function-указатели и не меняют состояние.
На Android-символы тесты не ссылаются: сигнатуры extern-блока
проверяет компилятор при сборке крейта
(`cargo check --target aarch64-linux-android` — ok).
