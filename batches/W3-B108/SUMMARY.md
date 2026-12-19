# W3-B108 — xash3d/loader/wine/msacm.h

Порт одного заголовка (935 строк) в Rust, без зависимостей (zero deps).

## API

- Константы: **134** из `msacm.h` (все `#define`, кроме include guard
  `MPLAYER_MSACM_H`): `ACMERR_*` (5), `MM_ACM_OPEN/CLOSE/DONE`,
  `ACM_DRIVERADDF_*`, `*_CHARS`-размеры, `ACMDRIVERDETAILS_SUPPORTF_*`,
  `ACM_DRIVERENUMF_*`/`ACM_DRIVERPRIORITYF_*`, `FILTERCHOOSE_*` +
  `ACMFILTERCHOOSE_STYLEF_*`, `ACM_FILTERDETAILSF_*`/`ACM_FILTERTAGDETAILSF_*`,
  `ACM_FILTERENUMF_DWFILTERTAG`, строки `ACMHELPMSG*` (9: A/W/16 × 3),
  `FORMATCHOOSE_*` + `ACMFORMATCHOOSE_STYLEF_*`, `ACM_FORMATDETAILSF_*` /
  `ACM_FORMATENUMF_*` (9) / `ACM_FORMATSUGGESTF_*` (5) /
  `ACM_FORMATTAGDETAILSF_*`, `ACM_METRIC_*` (17), `ACM_STREAMCONVERTF_*`,
  `ACMSTREAMHEADER_STATUSF_*`, `ACM_STREAMOPENF_*`, `ACM_STREAMSIZEF_*`,
  `ACMDM_*` (5), `WAVE_FORMAT_PCM`. Типы: флаги — `DWORD`, размеры массивов —
  `usize`, метрики/сообщения/ошибки — `UINT`.
- Базовые typedef'ы: **7** (`MMVERSION16`, `MMVERSION`, `MCIDEVICEID16`,
  `MCIDEVICEID`, `MMRESULT16`, `MMRESULT`, `FOURCC`).
- Структуры `#[repr(C)]`: **22 имени** (21 отдельная структура +
  `ACMSTREAMHEADER16` — алиас той же структуры `ACMSTREAMHEADER`, как один
  `typedef struct` в C), поля в исходном порядке. Плюс **31** указательный
  алиас `P*/NP*/LP*` из typedef'ов C.
- Callback typedef'ы: **20** — `Option<unsafe extern "C" fn(...)>` (NULL в C =
  `None`), с SAFETY-примечаниями: раздел ACMDRIVERENUMCB(16),
  ACMFILTER/FORMATCHOOSEHOOKPROC(A/W/16), ACMFILTER(ENUM|TAGENUM)CB(A/W/16),
  ACMFORMAT(ENUM|TAGENUM)CB(A/W/16).
- Функции: **71** объявление `extern "C"` — 29 Win16 (`*16`) + 42 Win32
  (`acmDriverAddA/W` … `acmStreamUnprepareHeader`), сигнатуры точные
  (включая `MMRESULT`-возврат `acmStreamMessage` и 32-битные типы в
  `ACMFORMATCHOOSEHOOKPROC16`/`ACMFILTERCHOOSEHOOKPROC16` — как в исходнике).
- Хелпер: `mmio_fourcc(ch0, ch1, ch2, ch3) -> DWORD` (макрос из `vfw.h`,
  нужен для `ACMDRIVERDETAILS_FCCTYPE_AUDIOCODEC`/`FCCCOMP_UNDEFINED`).
- Dedup-типы из включённых заголовков дерева (`windef.h`, `driver.h`,
  `mmreg.h`), локальные копии с пометкой `integrator: dedup`:
  `DWORD`=`c_ulong`, `UINT`=`c_uint`, `WORD`, `CHAR`, `WCHAR`, `BYTE`,
  `WIN_BOOL`, `WPARAM`/`LPARAM`/`LRESULT`, строковые/байтовые указатели,
  handle'ы без `STRICT` (`HANDLE`=`UINT`, ACM-хэндлы — его алиасы;
  16-битные — `u16`) с `P*/LP*/NP*`-указателями, `WAVEFILTER` и
  `WAVEFORMATEX` (`#[repr(C, packed)]`, как `__attribute__((packed))` в C)
  с `PWAVEFILTER`/`LPWAVEFILTER`/`PWAVEFORMATEX`/`LPWAVEFORMATEX`.

## NEEDS

- `DWORD` = `c_ulong` (хостовая LP64-ширина `unsigned long`, как собирается
  loader и как принято в соседнем W3-B102): на i386/LLP64 `long` 32-битный —
  раскладки всех структур (и размеры `WAVEFORMATEX` и др.) изменятся.
  При слиянии канонический `windef`-набор мейн-крейта заменяет локальные.
- `DRV_USER` здесь локальный (`DWORD`), в W3-B102 — `u32`: при dedup
  выбрать один тип (от него зависят `ACMDM_*`).
- `MM_STREAM_OPEN/CLOSE/DONE` в дереве не определены (нет `mmsystem.h`):
  значения 0x3D4/0x3D5/0x3D6 взяты из WinSDK `mmsyscom.h` (блок
  «these are used by msacm.h») — сверить с каноническим портом mmsystem.
- `WAVE_FORMAT_PCM` (1) в `mmreg.h` этого дерева отсутствует — значение
  из WinSDK; `WAVEFILTER`/`WAVEFORMATEX` — локальные копии mmreg.h,
  при слиянии заменить каноническими одной структурой.
- Сигнатуры ABI: `WINAPI`/`CALLBACK` (`__stdcall`) сведены к `extern "C"` —
  верно на x86_64 SysV; на i386 интегратору нужен `stdcall`.
- 16-битные структуры портированы с хостовыми ширинами полей (в C-шапке
  паковки нет, кроме mmreg-структур) — как заголовок компилируется
  хостовым loader'ом; чистого Win16 ABI здесь нет.
- Широкие help-строки `ACMHELPMSG*W` — UTF-16 без завершающего NUL
  (C-литерал `L"..."` NUL не хранится).
- Символы 71 функции `acm*` не определены: линковка требует оригинальных
  Wine/msacm-объектов loader'а; без них вызовы дадут undefined symbol,
  сам крейт компилируется как библиотека объявлений.
- Тесты: в `lib.rs` 8 unit-тестов (константы, FOURCC, строки, размеры/
  смещения структур); локально прогнаны вне батча
  (`CARGO_TARGET_DIR=/tmp/opencode/w3b108-target`), 8/8 ok;
  центральная проверка — оркестратор.
