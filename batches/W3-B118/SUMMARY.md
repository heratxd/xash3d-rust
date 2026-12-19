# W3-B118 — порт `xash3d/loader/wine/vfw.h` (669 строк)

Пакет `w3_b118`, edition 2021, ноль зависимостей. Изменены только файлы в `batches/W3-B118/`.
Локально: `cargo test` — 6 тестов passed (центральный прогон — за оркестратором).

## Что портировано

- **Структуры: 18** из заголовка (+1 dedup `RECT`): `BITMAPFILEHEADER` и `BITMAPINFOHEADER`
  — `#[repr(C, packed(1))]` как в C; остальные `#[repr(C)]`: `BITMAPINFO`, `WINE_HIC`,
  `ICOPEN`, `ICCOMPRESS`, `ICCOMPRESSFRAMES`, `ICINFO`, `ICDECOMPRESS`,
  `ICDECOMPRESSEX`, `ICDRAWBEGIN`, `ICDRAW`, `AVISTREAMINFOA/W`, `AVIFILEINFOW/A`,
  `AVICOMPRESSOPTIONS`, `COMPVARS`.
- **Константы: 146** значений из `vfw.h`: `ICERR_*` — 19, `ICM_*` — 54 (включая
  `ICM_RESERVED*`, `ICM_FRAMERATE/KEYFRAMERATE`), `ICMODE_*` — 6, `ICQUALITY_*` — 3,
  `VIDCF_*` — 9, флаги `ICDECOMPRESS_*` — 5, `ICDRAW_*` — 8, `ICCOMPRESS_KEYFRAME` и
  `ICCOMPRESSFRAMES_PADDING` — 2, `ICMF_*_QUERY` — 2, `AVIERR_*` — 20 (через `make_avierr`),
  `AVIFILEINFO_*`+`AVIFILECAPS_*` — 9, `AVICOMPRESSF_*` — 4, `AVISTREAMINFO_*` — 2,
  `AVIGETFRAMEF_BESTDISPLAYFMT` — 1, `ICTYPE_VIDEO/AUDIO` — 2.
- **Const fn: 4** — `mmio_fourcc` (`mmioFOURCC`), `avi_two_cc` (`aviTWOCC`),
  `make_avierr` (`MAKE_AVIERR`); `make_scode` — dedup-хелпер.
- **Callback-typedef: 3** — `DRIVERPROC`, `ICCOMPRESSFRAMES_GETDATA`, `ICCOMPRESSFRAMES_PUTDATA`
  как `Option<unsafe extern "C" fn(...)>` с SAFETY-доком (см. NEEDS про stdcall).
- **Указательные/AW-алиасы: 21** — `PBITMAPINFOHEADER`, `LPBITMAPINFOHEADER`, `LPBITMAPINFO`,
  `LPICOPEN`, `LP/P AVISTREAMINFO*`, `LP/P AVIFILEINFO*`, `LP/P AVICOMPRESSOPTIONS`,
  `PCOMPVARS`; `DECL_WINELIB_TYPE_AW` развёрнут в A-вариант (`AVISTREAMINFO` = `...A` и т.п.).
- **Extern-прототипы: 13** — `VideoForWindowsVersion`, `ICCompress`, `ICDecompress`,
  `ICDecompressEx`, `ICUniversalEx`, `ICInfo`, `ICGetInfo`, `ICOpen`, `ICClose`,
  `ICSendMessage`, `ICDoSomething`, `ICDrawBegin`, `ICDraw` (блок `unsafe extern "C"`).
- **Макрос-обёртки: 22** как `unsafe fn` поверх `ICSendMessage`/`ICUniversalEx`
  (`ICCompressGetFormat*`, `ICCompressBegin/GetSize/Query/End`, `ICGetDefaultQuality`,
  `ICGetDefaultKeyFrameRate`, `ICQueryAbout/ICAbout`, `ICQueryConfigure/ICConfigure`,
  `ICDecompressBegin/BeginEx/Query/QueryEx/GetFormat/GetFormatSize/GetPalette/SetPalette/End/EndEx`).
- **Dedup-типы локально: 16 алиасов + `RECT`** — помечены `dedup(...)` в коде
  (интегратору заменить каноном skeleton-крейта).

Модель данных: `long`/`LONG`/`LPARAM`/`LRESULT` = `i32`, `short` = `i16`,
`unsigned int` = `u32` (32-битная Win-модель: packed-структуры и C-комментарии
смещений 0x00/0x04/... её требуют; нативный Linux `c_long` был бы 64-битным).

## NEEDS (интегратору)

- **dedup**: типы из `wine/windef.h` (`CHAR`, `WCHAR`, `INT`, `UINT`, `LONG`, `LPARAM`,
  `LRESULT`, `WIN_BOOL`, `HANDLE`, `HDRVR`, `HIC`, `HPALETTE`, `HWND`, `HDC`), `RECT`
  (windef-вариант с `short`-полями, не `RECTL`), константы `DRV_USER` (driver.h),
  `FACILITY_ITF`/`SEVERITY_ERROR` и `MAKE_SCODE` (winerror.h). `HANDLE` взят в
  STRICT-форме (`*mut c_void`), хотя при отсутствии `STRICT` в windef это `UINT` —
  выбрать канонический вариант мейн-крейта.
- **Линковка**: 13 extern-символов `IC*`/`VideoForWindowsVersion` должны дать
  лоадер/интегратор; в самом заголовке тел нет.
- **Соглашения вызова**: `VFWAPI`/`VFWAPIV` пустые маркеры — не моделируются;
  вариативность `VFWAPIV` игнорируется, у `ICCompress` и др. фиксированный прототип
  по фактическим аргументам. Колбэки `DRIVERPROC`/`GetData`/`PutData` в C —
  `__stdcall`/`CALLBACK`; здесь `extern "C"` (по ТЗ батча) — для настоящего Win32
  интегратору может понадобиться `extern "system"`.
- **`DECL_WINELIB_TYPE_AW`** развёрнут в A-вариант (без `UNICODE` определять не по чему).
- Закомментированные в оригинале `ICOpenFunction` и `ICLocate` не портированы.
- Поле `type` в `WINE_HIC` → `type_` (ключевое слово Rust).
- `Default` не выведен для структур с массивами >32 (`ICINFO`, `AVISTREAMINFO*`,
  `AVIFILEINFO*`): у toolchain нет `impl Default for [T; 64..]`.
