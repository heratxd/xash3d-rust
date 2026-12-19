# W3-B024 — порт `xash3d/engine/client/gl_vidnt.h` (45 строк)

Standalone-крейт `w3_b024`, edition 2021, ноль зависимостей. PASS 1: только файлы, `cargo test` гоняет оркестратор.

## API

Константы (значения и типы — как в C):

- `VID_NOMODE: f32 = -2.0` (`-2.0f`)
- `VID_AUTOMODE: &str = "-1"`
- `VID_DEFAULTMODE: f32 = 2.0` (`2.0f`)
- `DISP_CHANGE_BADDUALVIEW: c_int = -6`
- `WINDOW_NAME: &str = "Xash Window"`

Типы (`#[repr(C)]`, исходные имена полей):

- `vidmode_s` / алиас `vidmode_t` (24 Б на 64-бит, align 8): `desc: *const c_char` @0, `width: c_int` @8, `height: c_int` @12, `wideScreen: qboolean` @16. Ручной `Default` (нулевой).
- `dllfunc_s` / алиас `dllfunc_t` (dep, 16 Б): `name: *const c_char`, `func: *mut *mut c_void`.

Extern-переменные (`extern "C"`, только декларации):

- `num_vidmodes: c_int` (`extern int num_vidmodes;`)
- `vidmode: [vidmode_t; 0]` (`extern vidmode_t vidmode[];` — неполный массив)

Backend/common-функции (`extern "C"`-декларации, 14 шт.): `GL_InitExtensions`, `GL_CreateContext`, `GL_UpdateContext`, `GL_SetupAttributes`, `R_Free_OpenGL`, `R_Init_OpenGL`, `VID_SetMode`, `VID_SetScreenResolution(c_int, c_int)`, `VID_DestroyWindow`, `VID_RestoreScreenResolution`, `GL_CheckExtension(*const c_char, *const dllfunc_t, *const c_char, c_int)`, `VID_GetModeString(c_int) -> *const c_char`, `R_SaveVideoMode(c_int, c_int)`, `GL_SetExtension(c_int, c_int)`. Возвращающие `qboolean` — как `qboolean`.

## Пропущено (skipped)

- Реализации backend-функций живут в Windows-бэкенде `gl_vidnt.c` — на Linux-цели не собираются ( там SDL-бэкенд с теми же именами); в крейте только сигнатуры, без тел и без вызова Win32.
- Win32 API как такового заголовок не использует; единственный Win32-след — константа `DISP_CHANGE_BADDUALVIEW` (код `ChangeDisplaySettingsW`, MSVC 6.0), портирована как есть.
- Include guard (`GL_VIDNT_H`) не портируется.

## NEEDS (интегратору)

- **dedup `qboolean`**: локальный тип из `xash3d_types.h` помечен `integrator: dedup`. В C это `enum { false, true }` (4 Б) — портирован как `#[repr(C)]`-enum `qboolean::{False,True}` + `FALSE`/`TRUE` + `From<bool>` в обе стороны. В главном крейте принят `qboolean = bool` (1 Б) — нужно единое решение; здесь приоритет — точные размеры оригинала (поле `wideScreen` в C занимает 4 Б).
- **dedup `dllfunc_t`**: локальная копия из `xash3d/engine/common/system.h`, помечена `integrator: dedup`; нужна только сигнатуре `GL_CheckExtension`.
- Extern-символы (`num_vidmodes`, `vidmode`, 14 функций) в standalone-крейте не линкуются — линковка появится только при интеграции с движком/SDL-бэкендом; на Linux имена функций те же, но тела в SDL (`gl_sdl.c`), не в `gl_vidnt.c`.
- `vidmode` объявлен как `[vidmode_t; 0]` (конвенция портов для неполного extern-массива): доступ — только через индекс/указатель на живой C-массив, размер задаётся `num_vidmodes` на стороне C.
