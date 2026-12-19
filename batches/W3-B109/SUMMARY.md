# W3-B109 — `xash3d/loader/wine/msacmdrv.h` → Rust (crate `w3_b109`)

## Файлы
- `Cargo.toml` — package `w3_b109`, edition 2021, zero dependencies.
- `src/lib.rs` — порт + `#[cfg(test)]` (6 тестов, один `#[cfg(target_pointer_width="64")]`).
- `SUMMARY.md` — этот файл.

Источник: 203 строки (Wine/MPlayer, только типы/константы, логики нет).
Структуры — `#[repr(C)]`, поля в порядке оригинала; имена C сохранены 1:1.

## API done (70 публичных items)
- **Структуры msacmdrv.h (10 `#[repr(C)]` + 1 alias)**: `ACMDRVOPENDESCA`,
  `ACMDRVOPENDESCW`, `ACMDRVOPENDESC16` (по 9 полей);
  `ACMDRVSTREAMINSTANCE16`, `ACMDRVSTREAMINSTANCE` (по 10);
  `ACMDRVSTREAMHEADER16`, `ACMDRVSTREAMHEADER` (по 21, `padshNext` —
  указатель на указатель, как в C); `ACMDRVSTREAMSIZE` (4) +
  `ACMDRVSTREAMSIZE16` (alias — в C один тег); `ACMDRVFORMATSUGGEST16`,
  `ACMDRVFORMATSUGGEST` (по 6). Все Debug+Clone+Copy+PartialEq+Eq+Default.
  Размеры (64-бит): OPENDESC* = 48, STREAMINSTANCE* = 64, STREAMHEADER* = 120,
  STREAMSIZE = 16, FORMATSUGGEST* = 40.
- **Указательные алиасы (16, как в C)**: `PACMDRVOPENDESCA/W`,
  `NP/LPACMDRVOPENDESC16`, `NP/LPACMDRVSTREAMINSTANCE16`,
  `PACMDRVSTREAMINSTANCE`, `LP/NPACMDRVSTREAMHEADER16`,
  `PACMDRVSTREAMHEADER`, `NP/LPACMDRVSTREAMSIZE16`, `PACMDRVSTREAMSIZE`,
  `NP/LPACMDRVFORMATSUGGEST` (квирк C: без `16`), `PACMDRVFORMATSUGGEST`.
- **Const (17)**: `ACMDM_DRIVER_NOTIFY/DETAILS`, `ACMDM_HARDWARE_WAVE_CAPS_INPUT/OUTPUT`,
  `ACMDM_FORMATTAG_DETAILS`, `ACMDM_FORMAT_DETAILS`, `ACMDM_FORMAT_SUGGEST`,
  `ACMDM_FILTERTAG_DETAILS`, `ACMDM_FILTER_DETAILS`, `ACMDM_STREAM_OPEN/CLOSE/SIZE/CONVERT/RESET/PREPARE/UNPREPARE/UPDATE`
  — все `ACMDM_BASE + N` (1, 10, 20, 21, 25, 26, 27, 50, 51, 76–83).
- **Макрос версии**: `make_acm_version(mjr,mnr,bld) -> LONG` (const fn,
  `mjr<<24 | mnr<<16 | bld`, без маскирования полей) + `#[macro_export] MAKE_ACM_VERSION!`.
- **DEDUP-типы (24, локальные копии)**: `windef.h` — `DWORD=u32`, `LONG=i32`,
  `BYTE=u8`, `WORD=u16`, `WCHAR=u16`, `CHAR=c_char`, `LPCSTR`, `LPCWSTR`, `LPBYTE`,
  `HACMSTREAM/HACMSTREAM16 = *mut c_void` (DECLARE_HANDLE[_16]);
  `msacm.h` — `FOURCC=DWORD`, `DRV_USER=0x4000` (driver.h),
  `ACMDM_RESERVED_LOW=0x6000`, `ACMDM_RESERVED_HIGH`, `ACMDM_BASE`;
  `mmreg.h` — packed `WAVEFORMATEX` (18 байт) и `WAVEFILTER` (32 байта)
  + их `P/NP/LP`-алиасы (×6). В этом файле они нужны только под указатели.

## ⚠ Расхождения / квирки
1. `DWORD`: локальный `windef.h` = `unsigned long` (LP64 → 64 бита);
   здесь канонический Win32 `u32` (как W3-B099) — размеры структур выше
   посчитаны под `u32`. Решение — за центральной склейкой (NEEDS-1).
2. Стр. 22: `#define ACMDMDRVOPENDESC_SECTIONNAME_CHARS` с **пустой** заменой
   (и с двойным `M` в имени) — значения нет, потребителей в дереве нет;
   Rust-константа не заведена, выдумывать число не стал (NEEDS-2).
3. 16-битные варианты (`*16`, NP/LP-алиасы) на современной targets =
   те же 32/64-бит указатели; отдельных 16-битных layout'ов не моделируется.

## NEEDS
1. Решение по `DWORD` (см. ⚠-1): канонический `u32` vs буквальный LP64 `unsigned long`.
2. Пустой `#define ACMDMDRVOPENDESC_SECTIONNAME_CHARS` (⚠-2): если потребителю
   вне дерева нужно число — уточнить значение у апстрима; здесь не выдумано.
3. Центральная склейка DEDUP: заменить `windef/msacm/mmreg/driver`-копии
   (`DWORD..LPBYTE`, `HACMSTREAM*`, `WAVEFORMATEX/WAVEFILTER`, `DRV_USER/ACMDM_*`
   константы) общими типами портов тех заголовков, не плодить вторую правду.
   Особо: `WAVEFORMATEX/WAVEFILTER` packed — сверить с каноном mmreg-порта.
4. `MAKE_ACM_VERSION` через `LONG/i32`: в C `long` на LP64 — 64 бита, результат
   для валидных версий (mjr/mnr/bld ≤ 255) тот же; при склейке свериться с windef-`LONG`.

## Проверка
PASS 1: только запись файлов, `cargo test` не запускался (центральный тест —
у оркестратора). Тесты в lib.rs (6): база/все 17 сообщений (`0x6001..0x6053`),
`make_acm_version` + макрос (включая перекрытие полей без маски), размеры/смещения
DWORD-only и packed dep-структур, 64-бит размеры всех структур msacmdrv,
Default = нули/null.
