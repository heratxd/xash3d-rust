# W1-B041 — infostring.c

Порт `xash3d/engine/common/infostring.c` (424 строки; отдельного
`infostring.h` нет — декларации в `common.h`/`crtlib.h`) в standalone-крейт
`w1_b041` (edition 2021, zero deps): `src/lib.rs` + inline-тесты, 36 тестов.

## Что сделано (реальная логика)

- Константы: `MAX_INFO_STRING=256` (common.h), `MAX_INFO_KEY=64`,
  `MAX_INFO_VALUE=64` (локальные `#define` из .c),
  `INFOSTRING_BUFFER_SIZE=1024` (`static char infostring[256*4]`),
  флаги `CVAR_USERINFO=BIT(1)`, `CVAR_SERVERINFO=BIT(10)`,
  `CVAR_PHYSICINFO=BIT(11)` (crtlib.h) + enum `CvarInfoKind::flag()`.
- `info_print(s) -> String` — точное содержимое `Msg`-выводов: ключ с
  дополнением пробелами до 20, `(null)\n` при отсутствии значения.
- `info_value_for_key(s, key) -> &str` — побайтовая транслитерация цикла C
  (`\n` — терминатор токена; квирк с пустым ключом после `\n` сохранён).
- `info_remove_key(&mut String, key) -> bool` — мутация в стиле
  `strcpy(start, s)`, только первое вхождение; ключ с `\` и ключ без
  завершающего `\` — отказ.
- `info_remove_prefixed_keys(&mut String, prefix: u8)` — рестарт с начала
  после каждого удаления; пустой ключ матчится на `prefix == 0`.
- `info_validate(s) -> bool` — запрет `"` и `;`.
- `info_key_importance(key) -> i32` (в C static — здесь pub): `model`/`name`=2,
  `*…`/`rate`/`cl_lw`/`cl_lc`/`cl_updaterate`/`hltv`=1, иначе 0.
- `info_find_largest_key(s, importance) -> String` — с капом ключа в
  64 байта и `Q_strncpy(…,64)`-обрезкой до 63; хвост ключа >64 байт считается
  значением (как в C); равенство размеров — первая пара.
- `info_set_value_for_star_key(&mut String, key, value: Option<&str>, maxsize)`
  и `info_set_value_for_key` (`*`-ключи запрещены): порядок проверок C
  (`\` в ключе/значении → `;` только в ключе → `"` → длины ≤63 байт →
  удаление старой пары → пустое значение = очистка → проверка `maxsize` →
  вытеснение наибольшей менее важной пары для важных ключей → append только
  байтов ≥32). Возвраты `true` при непоместившемся значении и удаление старой
  пары до проверки переполнения сохранены как в C.
- Сборка cvar-инфо: `build_cvar_info(kind, vars)`, `cvar_userinfo`,
  `cvar_serverinfo`, `cvar_physicinfo`, `cvar_info_from(src, kind)`,
  модель статического буфера `CvarInfoBuffer` (фиксированные 1024 байта,
  NUL-терминация, `set_pair` = колбэк `Cvar_LookupBitInfo` с
  `maxsize=MAX_INFO_STRING`).

Fixed-buffer / C-string семантика смоделирована и задокументирована в lib.rs:
видимость до первого `\0`, токены парсинга обрезаются до 255 байт (в C —
overflow-UB), `len == maxsize` разрешена (условие C — строгое `>`),
алиасящие статики C заменены снапшотами/срезами.

## Заглушки / dedup

- `Msg` / `MsgDev` не выводятся (логгинг — дело вызывающего, **dedup**);
  коды возврата сохранены.
- Обход движковых cvar (`Cvar_LookupVars`: флаг-фильтр + порядок регистрации)
  не реализован: точка интеграции — трейт `CvarSource::lookup_vars(checkbit)`
  (**dedup**), билдер поверх готовых пар — реальный. `todo!()` нет.
- Отклонения от C ради безопасности (задокументированы): `value: None` =
  очистка ключа (в C `NULL` разыменовывался первой проверкой); токены >255
  байт урезаются вместо overflow; снимок вместо указателей на статики;
  хвост после NUL при мутации отбрасывается.

## NEEDS

- **dedup**: константы `MAX_INFO_STRING` и `CVAR_*` заменить общими из
  основного крейта при интеграции; `CvarSource` реализовать движком поверх
  списка `convar_t`.
- **dedup**: при необходимости — хук логгера для `Msg`/`MsgDev` из
  `Info_Print` и ошибок `SetValueForKey`.
- опционально: байтовый (`&[u8]`) вариант API, если понадобятся
  не-UTF8 инфо-строки (текущий — `&str`, `lossy` только на границах усечения).
