# W0-B021 — порт `xash3d/pm_shared/pm_info.h` на Rust

Standalone crate `w0_b021` (edition 2021, ноль зависимостей), порт одного
файла `pm_info.h` (20 строк, из них содержательная часть — одна строка).

## Что портировано

Исходник содержит только константу (комментарий-лицензия Valve/Id, include guard):

```c
#define MAX_PHYSINFO_STRING 256
```

Структур, enum'ов, функций и `Vec3`-ссылок в файле нет — локальный `Vec3`
не нужен, помечать для integrator dedup нечего.

## API

- `pub const MAX_PHYSINFO_STRING: usize = 256;` — зеркало `#define`.
  Тип `usize` (как `MAX_PHYSENTS` и др. в порте `pm_defs.h`, W0-B020),
  чтобы напрямую задавать длину массива: в C это
  `char physinfo[MAX_PHYSINFO_STRING]` в `pm_defs.h:179`.

## Тесты

`cargo test`: 3 теста, все зелёные.

- `src/lib.rs`: значение константы `== 256`; использование как длина
  массива `[i8; MAX_PHYSINFO_STRING]` (256 байт).
- `tests/api.rs`: экспорт константы и массив `[u8; MAX_PHYSINFO_STRING]`.

## NEEDS

NEEDS: none (standalone-порт самодостаточен; при интеграции константа
совпадёт с уже вынесенной в W0-B020 — оставить одну копию).
