# W2-B037 — порт build.c в Rust

Источник: `xash3d/engine/common/build.c` (165 строк).
Crate: `batches/W2-B037/`, пакет `w2_b037`, edition 2021, **ноль зависимостей**
(только `std::sync::atomic`).

## API (src/lib.rs)

Порт 1-в-1:

| C | Rust | Семантика |
|---|---|---|
| `Q_buildnum()` | `q_buildnum() -> i32` | Генератор из даты, кэш в `AtomicI32` (пересчёт пока 0) |
| — (внутренности) | `q_buildnum_from_date(date: &str) -> i32` | Чистый порт алгоритма, тестируемый без плейсхолдера |
| `Q_buildnum_compat()` | `q_buildnum_compat() -> i32`, `BUILDNUM_COMPAT = 3366` | Всегда 3366 |
| `Q_buildos()` | `q_buildos() -> &'static str`, `BUILD_OS` | cfg по `target_os`/`target_env` |
| `Q_buildarch()` | `q_buildarch() -> &'static str`, `BUILD_ARCH` | cfg по `target_arch` |
| `Q_buildcommit()` | `q_buildcommit() -> &'static str` | См. плейсхолдеры ниже |
| `Q_atoi()` (crtlib.c, только срезы даты) | `q_atoi(&str) -> i32` | Пробелы, `-`, hex `0x`, char-literal, десятичные |

Compose-хелперы (форматы взяты из коллеров build.c, сами строки не в build.c):

- `format_build_tag(n, commit, os, arch)` → `"%i-%s, %s-%s"` (sv_client.c/sys_con.c)
- `format_host_ver(n, ver, os, arch, commit)` → `"%i %s %s %s %s"` (host.c, cvar `host_ver`)
- `format_ver_compat(proto, based, compat)` → `"%i/%g.%i"` (host.c, cvar `ver`)
- `format_version_line(..., fwgs)` → `"Xash3D FWGS %i/%s build …"` / `"v%i/%s …"` (console.c)
- Безаргументные версии на плейсхолдерах: `build_tag()`, `host_ver_string()`,
  `ver_compat_string()`, `version_line_string(fwgs)`
- `buildcommit_from(Option<&str>, release) -> &str` — параметрическая логика коммита для тестов

## Плейсхолдеры compile-time макросов

| Константа | Значение | Откуда в C / как заменять при интеграции |
|---|---|---|
| `GENERATE_BUILDNUM` | `true` | В build.c безусловно `#define` (стр. 18). `false` → ветка `return 1276` |
| `BUILDNUM_FALLBACK_NO_GENERATE` | `1276` | Ветка `#else` в `Q_buildnum` (Aug 28 2018) |
| `BUILD_DATE` | `"Dec 12 2026"` | `__DATE__` (`"Mmm dd yyyy"`). При интеграции — генерация build.rs; в std `__DATE__` нет |
| `XASH_BUILD_COMMIT` | `None` | `-DXASH_BUILD_COMMIT='"<hash>"'`. `Some("abc")` = задан |
| `XASH_RELEASE` | `false` | `-DXASH_RELEASE` → коммит `"release"` |
| `ENGINE_VERSION` | `"0.19.3"` | `XASH_VERSION`, common.h:171 (вне build.c, нужен compose) |
| `BASED_VERSION` | `0.98f32` | common.h:173 (нужен `format_ver_compat`) |
| `PROTOCOL_VERSION` | `48` | protocol.h:19 (нужен compose) |

### OS/arch cfg-карта

- OS: windows+msvc→`Win32`, windows+gnu→`Win32-MinGW`, прочие windows→`Win32`
  (в C для прочих был `#error`), android→`Android`, emscripten→`emscripten`,
  macos/ios/tvos/watchos/visionos→`Apple` (`__APPLE__`), linux→`Linux`,
  haiku→`HaikuOS`, freebsd/netbsd/openbsd→одноимённые, иначе `unknown`.
- Arch: x86_64→`amd64`, x86→`i386`, aarch64→`aarch64`, arm→`arm`,
  mips/mips64→`mips`, emscripten+wasm32→`javascript`, иначе `unknown`.
- Fallback `unknown` вместо C-`#error` — чтобы crate компилировался везде.

## Сохранённые особенности C (намеренно не «исправлены»)

- Цикл месяцев `m < 11`: Dec не матчится внутри цикла, `m` выходит 11;
  неизвестный месяц = Dec (тест: `"Xxx  1 2015" == "Dec  1 2015" == 244`).
- Високосность только `y % 4 == 0 && m > 1` (без правил столетий, 1900 — «високосный»).
- `(y-1) * 365.25f` — float32 с trunc к нулю.
- Сдвиг `41728` (1 Apr 2015); закомментированный `38752` про 13 Feb 2007 неактивен.
- Короткие/мусорные даты: в C — OOB-read, в Rust срезы пустые, паники нет.
- Якорь: `"Apr  1 2015" → 0`; сгенерированный `"Aug 28 2018" → 1245`
  (не путать с захардкоженными 1276 из ветки `#else`).
- Плейсхолдер `"Dec 12 2026" → 4273`.

## NEEDS

- **SailfishOS**: в C — `__SAILFISH__`, отдельного `target_os` в Rust нет;
  при реальной Sailfish-сборке понадобится build.rs, выставляющий cfg.
- **`__DATE__`/коммит при интеграции**: нужен build.rs (или env), пишущий
  `BUILD_DATE`/`XASH_BUILD_COMMIT`/`XASH_RELEASE` в настоящие значения сборки;
  сейчас это документированные плейсхолдеры.
- **`%g` в `format_ver_compat`**: Rust `Display` для f32 повторяет `%g` для
  обычных значений (0.98), но для экспоненциальных/больших может отличаться.
- Прочие windows-окружения и неизвестные OS/arch дают `Win32`/`unknown`
  там, где C падал с `#error` — осознанное смягчение ради компилируемости.

## Проверка

`cargo test` — 19 passed, 0 failed (tests/build_info.rs):
якоря buildnum (0/1245/-2969/335/334/275/640/244), кэш, `q_atoi`,
коммит-приоритеты, OS/arch без пробелов (+ Linux/amd64 spot-check под cfg),
spot-проверки всех compose-форматов.
