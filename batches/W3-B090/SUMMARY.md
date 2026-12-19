# W3-B090 — xash3d/loader/mangle.h

Источник: `/home/heratxd/dev/xash3drust/xash3d/loader/mangle.h` (40 строк: лицензия MPlayer + 2 макроса).
Файлов: 3 (`Cargo.toml`, `src/lib.rs`, `SUMMARY.md`). Зависимостей: 0. PASS 1 — только запись файлов, тест центрально.

## API

- `EXTERN_PREFIX: &str = ""` — DEDUP, `loader/config.h` (батч W3-B083).
- `ARCH_X86_32: i32 = 1` — DEDUP, `loader/config.h` (батч W3-B083).
- `ARCH_X86_64: bool = cfg!(target_arch = "x86_64")` — в config.h не определён (C: 0); здесь производная от таргета.
- `PIC: bool = false` — `defined(PIC)`; стабильного `cfg!(pic)` у Rust нет, нужное значение передаётся параметром (см. NEEDS).
- `RIP_SUFFIX: &str = "(%%rip)"` — дословно суффикс ветки x86-64/PIC из C.
- `gcc_supports_attribute_used(major, minor) -> bool` — предикат `#if (__GNUC__*100 + __GNUC_MINOR__ >= 300)` (wrapping-арифметика).
- `ATTRIBUTE_USED: bool = true` — `attribute_used` не пуст; эквивалент в Rust — `#[used]` на месте использования.
- `mangle_with(name, extern_prefix, arch_x86_64, pic) -> String` — точная реплика обеих веток `MANGLE(a)`: суффикс только при `arch_x86_64 && pic`.
- `mangle(name) -> String` — `mangle_with` с константами дерева; при текущих — просто имя (как `MANGLE(exp_EH_prolog)` в `win32.c:4931`).
- `MANGLE!(ident | expr) -> String` — макрос: `stringify!` идентификатора или готовое имя, далее `mangle`.

## NEEDS

- DEDUP при центральной дедупликации: `EXTERN_PREFIX`/`ARCH_X86_32` заменить каноническими из батча W3-B083 (`config.h`).
- `PIC`: нет стабильного cfg в Rust — реальную PIC-сборку прокидывать в `mangle_with(..., pic)`.
- `(%%rip)`: двойной `%` в C схлопывает GCC-обработчик asm-шаблона; Rust `asm!` — нет. Для Rust asm потребителю нужен `(%rip)` — суффикс в крейту сохранён дословно как в C, адаптация — на стороне asm-шаблона.
- `attribute_used` в дереве не используется; в Rust это `#[used]` на static, макросом не выражается — оставлен константой + предикат версии GCC.
