//! Порт `xash3d/engine/client/cl_menu.c` (1154 строки) в standalone crate:
//! взаимодействие движка с Menu DLL (`menu.dll`/`libxashmenu.so`).
//!
//! Что портировано реально (чистая логика, покрыта тестами):
//! - проброс вызовов в Menu DLL при загруженной библиотеке и дефолты без неё
//!   (`UI_*`, `Host_Credits`);
//! - геометрия `PIC_Scissor`/`PIC_DrawGeneric` (UV, размеры `-1`, клиппинг),
//!   `pfnDrawCharacter` (маска символа, распаковка RGBA, UV 16x16);
//! - `pfnPIC_EnableScissor`/`DisableScissor` (клампы по экрану), `pfnFillRGBA`;
//! - `UI_ConvertGameInfo` (+ локальные `Q_pretifymem`, `%g`, усечение `Q_strncpy`);
//! - `UI_UpdateUserinfo` (+ локальные `Info_ValueForKey`, `Q_atoi`);
//! - форматирование/гарды колбэков движку: `pfnClientCmd`, `pfnClientJoin`,
//!   `pfnCvarSetValue`, `pfnCheckGameDll` (порядок попыток), `pfnChangeInstance`,
//!   `pfnHostNewGame/EndGame`, `pfnWriteGameConfig`, `UI_DrawLogo` (путь
//!   `media/*.avi`, premcache-ветка, restart по длине, redraw по кадру);
//! - инвентарь таблиц `gEngfuncs` (81 имя) / `gTextfuncs` (4 имени),
//!   кандидаты путей Menu DLL, список модов.
//!
//! Зависимости от Menu DLL и движка сведены к локальным trait'ам:
//! - [`MenuDll`] — dedup `UI_FUNCTIONS` (`engine/menu_int.h`), методы `&self`
//!   (реализация у интегратора при необходимости с interior mutability);
//! - [`EngineHost`] — dedup вызовов GL/FS/Cbuf/Cvar/AVI/host-состояния,
//!   которые в C были прямыми обращениями к глобалкам движка.
//!
//! Минимальные типы, помеченные `dedup` внизу: `HIMAGE`, `rgba_t`, `wrect_t`,
//! `GAMEINFO`/`gameinfo_t` (только используемые поля), `player_info_t`
//! (только используемые поля), `gameui_draw_t`, `ui_globalvars_t`,
//! `netadr_t`, `cl_entity_t`/`ref_params_t` (только используемые поля),
//! `keydest_t`, `connstate_t`, `texFlags_t`, рендер-моды из `const.h`.
//! C-массивы `char[N]` заменены на `String` с тем же усечением
//! (`Q_strncpy`: максимум `N-1` байт + NUL).
//!
//! Отличия ради Rust:
//! - `menu.hInstance != NULL` -> [`MenuState::has_instance`] bool +
//!   `Option<Box<dyn MenuDll>>` в [`MenuState`] (глобалка `menu` -> поле состояния);
//! - `qboolean`/`int down,active` -> `bool` (`!= 0`);
//! - указатели, возвращаемые DLL-колбэкам (`cl_entity_t*`, `void*` key state,
//!   память пула, `char**` список файлов), заменены на ссылки/хэндлы
//!   (`usize`, `Option<&[String]>`); `NULL`-строки C -> `Option<&str>`;
//! - статичные `cin_time`/`last_frame` из `UI_DrawLogo` и статичный поиск
//!   `pfnGetFilesList` -> поля [`MenuState`];
//! - `#![forbid(unsafe_code)]`: реальная загрузка DLL — у интегратора за
//!   [`EngineHost`] (нейтральные дефолты = «не загрузилось»); сама
//!   последовательность [`ui_load_progs`](MenuState::ui_load_progs)
//!   (кандидаты путей, `FS_AllowDirectPaths`, `GetMenuAPI`/`GiveTextAPI`/
//!   `AddTouchButtonToList`, конвертация игр, `pfnInit`) портирована реально.

#![forbid(unsafe_code)]

use std::fmt::Write as _;

// =====================================================================
// Константы (dedup из заголовков движка)
// =====================================================================

/// C: `GFL_NOMODELS (1<<0)` (`common/gameinfo.h`, поле `GAMEINFO.flags`).
pub const GFL_NOMODELS: i16 = 1 << 0;
/// C: `CIN_LOGO 1` (`engine/common/common.h`).
pub const CIN_LOGO: i32 = 1;
/// C: `VOL_NORM 1.0` (`common/const.h`).
pub const VOL_NORM: f32 = 1.0;
/// C: `MAX_MODS 512` (`engine/common/common.h`).
pub const MAX_MODS: usize = 512;
/// C: `MAX_MODELS (1<<11) = 2048` (`engine/common/protocol.h`).
pub const MAX_MODELS: i32 = 1 << 11;
/// C: `MAX_INFO_STRING 256` (`common/com_model.h`).
pub const MAX_INFO_STRING: usize = 256;
/// C: `MAX_SCOREBOARDNAME 32` (`common/com_model.h`).
pub const MAX_SCOREBOARDNAME: usize = 32;
/// C: размер `player_info_t.model[64]`.
pub const PLAYER_MODEL_CAP: usize = 64;

/// C: `keydest_t.key_game = 1` (`engine/common/common.h`; console=0, menu=2).
pub const KEY_GAME: i32 = 1;
/// C: `connstate_t.ca_connecting = 2` (`engine/client/client.h`).
pub const CA_CONNECTING: i32 = 2;

/// C: рендер-моды (`common/const.h`, enum по порядку): `kRenderNormal`.
pub const RENDER_NORMAL: i32 = 0;
/// C: `kRenderTransTexture` (после `kRenderTransColor`).
pub const RENDER_TRANS_TEXTURE: i32 = 2;
/// C: `kRenderTransAlpha`.
pub const RENDER_TRANS_ALPHA: i32 = 4;
/// C: `kRenderTransAdd`.
pub const RENDER_TRANS_ADD: i32 = 5;

/// C: `TF_UNCOMPRESSED (1<<5)` (`common/render_api.h`).
pub const TF_UNCOMPRESSED: i32 = 1 << 5;
/// C: `TF_NOPICMIP (1<<4)`.
pub const TF_NOPICMIP: i32 = 1 << 4;
/// C: `TF_NOMIPMAP (1<<12)`.
pub const TF_NOMIPMAP: i32 = 1 << 12;
/// C: `TF_CLAMP (1<<11)`.
pub const TF_CLAMP: i32 = 1 << 11;
/// C: `TF_IMAGE (TF_UNCOMPRESSED|TF_NOPICMIP|TF_NOMIPMAP|TF_CLAMP)`
/// (`engine/client/gl_local.h`) = 32|16|4096|2048.
pub const TF_IMAGE: i32 = TF_UNCOMPRESSED | TF_NOPICMIP | TF_NOMIPMAP | TF_CLAMP;

/// C: экспорт Menu DLL, запрашиваемый в `UI_LoadProgs`.
pub const MENU_API_EXPORT: &str = "GetMenuAPI";
/// C: необязательный экспорт текстового API.
pub const TEXT_API_EXPORT: &str = "GiveTextAPI";
/// C: необязательный экспорт сенсорных кнопок.
pub const TOUCH_BUTTON_EXPORT: &str = "AddTouchButtonToList";

// =====================================================================
// Минимальные типы (dedup)
// =====================================================================

/// dedup: `HIMAGE` (`int`, `engine/menu_int.h`). `0` — невалидный хэндл.
pub type Himage = i32;
/// dedup: `rgba_t` как `[r, g, b, a]` (`byte[4]`).
pub type Rgba = [u8; 4];

/// dedup: `wrect_t` (`common/wrect.h`), порядок полей как в C.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Wrect {
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
}

/// dedup: `GAMEINFO` (`common/gameinfo.h`) — упрощённая версия для MainUI.
/// Поля-`String` усекаются при конвертации до ёмкостей C-массивов минус NUL.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GameInfoOut {
    /// C: `gamefolder[64]`.
    pub gamefolder: String,
    /// C: `startmap[64]`.
    pub startmap: String,
    /// C: `trainmap[64]`.
    pub trainmap: String,
    /// C: `title[64]`.
    pub title: String,
    /// C: `version[14]` (результат `va("%g", in->version)`).
    pub version: String,
    /// C: `short flags`.
    pub flags: i16,
    /// C: `game_url[256]`.
    pub game_url: String,
    /// C: `update_url[256]`.
    pub update_url: String,
    /// C: `type[64]`.
    pub type_: String,
    /// C: `date[64]`.
    pub date: String,
    /// C: `size[64]` (результат `Q_pretifymem(in->size, 0)`).
    pub size: String,
    /// C: `int gamemode`.
    pub gamemode: i32,
}

/// dedup: только используемые в `cl_menu.c` поля `gameinfo_t`
/// (`engine/common/common.h`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GameInfoIn {
    pub gamefolder: String,
    pub startmap: String,
    pub trainmap: String,
    pub title: String,
    /// C: `float version`.
    pub version: f32,
    /// C: `dll_path[64]` — для кандидатов путей Menu DLL в `UI_LoadProgs`.
    pub dll_path: String,
    pub game_url: String,
    pub update_url: String,
    /// C: `char type[64]`.
    pub type_: String,
    pub date: String,
    /// C: `size_t size` (байты).
    pub size: usize,
    pub gamemode: i32,
    /// C: `qboolean nomodels`.
    pub nomodels: bool,
}

/// dedup: только используемые поля `player_info_t` (`common/com_model.h`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlayerInfo {
    /// C: `userinfo[MAX_INFO_STRING]`.
    pub userinfo: String,
    /// C: `name[MAX_SCOREBOARDNAME]`.
    pub name: String,
    /// C: `model[64]`.
    pub model: String,
    pub topcolor: i32,
    pub bottomcolor: i32,
}

/// dedup: `gameui_draw_t` (`engine/client/client.h`, поле `menu.ds`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GameuiDraw {
    /// C: `int gl_texturenum`.
    pub gl_texturenum: Himage,
    pub scissor_x: i32,
    pub scissor_y: i32,
    pub scissor_width: i32,
    pub scissor_height: i32,
    pub scissor_test: bool,
    /// C: `rgba_t textColor`.
    pub text_color: Rgba,
}

/// dedup: `ui_globalvars_t` (`engine/menu_int.h`); в `cl_menu.c` читаются
/// `scrWidth`/`scrHeight`, пишется `developer`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct UiGlobalVars {
    pub time: f32,
    pub frametime: f32,
    pub scr_width: i32,
    pub scr_height: i32,
    pub max_clients: i32,
    pub developer: i32,
    pub demoplayback: i32,
    pub demorecording: i32,
    pub demoname: String,
    pub maptitle: String,
}

/// dedup: `netadr_t` — только готовая строка адреса (`NET_AdrToString`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NetAdr {
    pub display: String,
}
impl NetAdr {
    pub fn new(display: impl Into<String>) -> Self {
        Self { display: display.into() }
    }
}

/// dedup: только используемые поля `cl_entity_t`/`entity_state_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClEntity {
    /// C: `curstate.modelindex`.
    pub curstate_modelindex: i32,
    /// C: `model` (хэндл модели).
    pub model: i32,
}

/// dedup: только используемые поля `ref_params_t`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RefParams {
    pub fov_x: f32,
    pub fov_y: f32,
}
// =====================================================================
// Чистые хелперы (локальные порты чужих утилит, нужных cl_menu.c)
// =====================================================================

/// C: `bound(min, val, max)` — кламп в `[min, max]`.
pub fn bound(min: i32, val: i32, max: i32) -> i32 {
    if val < min {
        min
    } else if val > max {
        max
    } else {
        val
    }
}

/// C: `Q_strncpy(dst, src, cap)` — не более `cap-1` байт (+NUL), по границам
/// символов, чтобы не рвать UTF-8.
pub fn strncpy_truncate(s: &str, cap: usize) -> String {
    if cap == 0 {
        return String::new();
    }
    let limit = cap - 1;
    let mut out = String::new();
    for ch in s.chars() {
        if out.len() + ch.len_utf8() > limit {
            break;
        }
        out.push(ch);
    }
    out
}

/// dedup: `Q_atoi` (`engine/common/crtlib.c`): пробелы только `' '`,
/// знак `-`, hex `0x`, char-литерал `'x`, иначе десятичные цифры.
/// Переполнение — wrapping (в C это UB, на практике wrap).
pub fn q_atoi(s: &str) -> i32 {
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() && b[i] == b' ' {
        i += 1;
    }
    if i >= b.len() {
        return 0;
    }
    let sign: i32 = if b[i] == b'-' {
        i += 1;
        -1
    } else {
        1
    };
    if i + 1 < b.len() && b[i] == b'0' && (b[i + 1] == b'x' || b[i + 1] == b'X') {
        i += 2;
        let mut val: i32 = 0;
        loop {
            if i >= b.len() {
                return val.wrapping_mul(sign);
            }
            let c = b[i];
            i += 1;
            if (b'0'..=b'9').contains(&c) {
                val = (val << 4).wrapping_add((c - b'0') as i32);
            } else if (b'a'..=b'f').contains(&c) {
                val = (val << 4).wrapping_add((c - b'a' + 10) as i32);
            } else if (b'A'..=b'F').contains(&c) {
                val = (val << 4).wrapping_add((c - b'A' + 10) as i32);
            } else {
                return val.wrapping_mul(sign);
            }
        }
    }
    if i < b.len() && b[i] == b'\'' {
        let c = b.get(i + 1).copied().unwrap_or(0) as i32;
        return sign.wrapping_mul(c);
    }
    let mut val: i32 = 0;
    while i < b.len() {
        let c = b[i];
        if !(b'0'..=b'9').contains(&c) {
            return val.wrapping_mul(sign);
        }
        val = val.wrapping_mul(10).wrapping_add((c - b'0') as i32);
        i += 1;
    }
    val.wrapping_mul(sign)
}

/// dedup: `Info_ValueForKey` (`engine/common/infostring.c`): ищет значение
/// ключа в `\key\value\key\value`, отсутствующий ключ — `""`.
/// Возвращает срез входной строки (в C — статический буфер).
pub fn info_value_for_key<'a>(s: &'a str, key: &str) -> &'a str {
    let b = s.as_bytes();
    let mut i = 0usize;
    if i < b.len() && b[i] == b'\\' {
        i += 1;
    }
    loop {
        let pkey_start = i;
        while i < b.len() && b[i] != b'\\' && b[i] != b'\n' {
            i += 1;
        }
        if i >= b.len() {
            return "";
        }
        let pkey = &s[pkey_start..i];
        i += 1;
        let val_start = i;
        while i < b.len() && b[i] != b'\\' && b[i] != b'\n' {
            i += 1;
        }
        let val = &s[val_start..i];
        if pkey == key {
            return val;
        }
        if i >= b.len() {
            return "";
        }
        i += 1;
    }
}

/// dedup: `Q_pretifymem(value, digits)` (`engine/common/crtlib.c`):
/// `> 1MiB` -> `" Mb"`, `> 1KiB` -> `" Kb"`, иначе `" bytes"`;
/// почти целое — без дробной части, иначе `digits` знаков после точки
/// (кламп `digits >= 0`); запятые-разделители тысяч перед точкой/пробелом.
pub fn pretifymem(value: f32, digitsafterdecimal: i32) -> String {
    let mut value = value;
    let suffix: &str;
    let onekb = 1024.0f32;
    let onemb = onekb * onekb;
    if value > onemb {
        value /= onemb;
        suffix = " Mb";
    } else if value > onekb {
        value /= onekb;
        suffix = " Kb";
    } else {
        suffix = " bytes";
    }
    let digits = digitsafterdecimal.max(0) as usize;
    let val: String = if (value - value.trunc()).abs() < 0.00001 {
        format!("{}{}", value.trunc() as i64, suffix)
    } else {
        let mut s = String::new();
        let _ = write!(s, "{:.*}{}", digits, value, suffix);
        s
    };
    let vb = val.as_bytes();
    let dot = vb.iter().position(|&c| c == b'.').or_else(|| vb.iter().position(|&c| c == b' '));
    let mut pos: i32 = dot.map(|d| d as i32 - 3).unwrap_or(-1);
    let mut out = String::new();
    for ch in val.chars() {
        if pos >= 0 && pos % 3 == 0 && !out.is_empty() {
            out.push(',');
        }
        pos -= 1;
        out.push(ch);
    }
    out
}

fn strip_frac_zeros(s: &str) -> String {
    if !s.contains('.') {
        return s.to_owned();
    }
    let t = s.trim_end_matches('0');
    let t = t.strip_suffix('.').unwrap_or(t);
    t.to_owned()
}

/// C: `va("%g", v)` — `%g` с точностью по умолчанию (6 значащих цифр):
/// фикс. форма при `-4 <= exp < 6`, иначе научная `e±XX`, хвостовые нули режутся.
pub fn format_g(v: f32) -> String {
    if v.is_nan() {
        return "nan".to_owned();
    }
    if v.is_infinite() {
        return if v < 0.0 { "-inf".to_owned() } else { "inf".to_owned() };
    }
    if v == 0.0 {
        return if v.is_sign_negative() { "-0".to_owned() } else { "0".to_owned() };
    }
    let sci = format!("{:.5e}", v);
    let (mant, exp_s) = sci.split_once('e').unwrap();
    let exp: i32 = exp_s.parse().unwrap_or(0);
    if (-4..6).contains(&exp) {
        let prec = (5 - exp) as usize;
        let fixed = format!("{:.*}", prec, v);
        strip_frac_zeros(&fixed)
    } else {
        let neg = mant.starts_with('-');
        let digits: String = mant.chars().filter(|c| c.is_ascii_digit()).collect();
        let mut rest = digits[1..].trim_end_matches('0').to_owned();
        let mut out = String::new();
        if neg {
            out.push('-');
        }
        out.push(digits.as_bytes()[0] as char);
        if !rest.is_empty() {
            out.push('.');
            out.push_str(&rest);
            rest.clear();
        }
        out.push('e');
        out.push(if exp < 0 { '-' } else { '+' });
        let _ = write!(out, "{:02}", exp.abs());
        out
    }
}

/// dedup: форматирование в `pfnCvarSetValue`: `v == (int)v` -> `"%i"`,
/// иначе `"%f"` (6 знаков после точки).
pub fn format_cvar_value(value: f32) -> String {
    if value == value.trunc() && value >= i32::MIN as f32 && value <= i32::MAX as f32 {
        format!("{}", value as i32)
    } else {
        format!("{:.6}", value)
    }
}

/// dedup: `FS_DefaultExtension` (`engine/common/filesystem.c`): если в
/// последнем компоненте пути нет `.` — дописать `extension`.
/// Как в C: символ в позиции 0 не проверяется; пустой путь — только `extension`
/// (в C там UB, здесь защита от паники).
pub fn default_extension(path: &str, extension: &str) -> String {
    if path.is_empty() {
        return extension.to_owned();
    }
    let b = path.as_bytes();
    let mut i = b.len() - 1;
    loop {
        if i == 0 || b[i] == b'/' {
            break;
        }
        if b[i] == b'.' {
            return path.to_owned();
        }
        i -= 1;
    }
    format!("{path}{extension}")
}

/// Из `UI_DrawLogo`: путь логотипа — `media/<filename>` + `.avi` при отсутствии расширения.
pub fn logo_path(filename: &str) -> String {
    default_extension(&format!("media/{filename}"), ".avi")
}

/// Из `UI_DrawLogo`: `cin_time += realframetime; if cin_time > logo_length { cin_time = 0 }`
/// (ровно равно длине — не сброс, остаток не переносится).
pub fn logo_time_advance(cin_time: f32, realframetime: f32, logo_length: f32) -> f32 {
    let t = cin_time + realframetime;
    if t > logo_length {
        0.0
    } else {
        t
    }
}

/// Из `pfnDrawCharacter`: `ulRGBA` (AARRGGBB) -> `[r, g, b, a]`.
pub fn unpack_rgba(ul_rgba: i32) -> Rgba {
    let u = ul_rgba as u32;
    [
        ((u >> 16) & 0xFF) as u8,
        ((u >> 8) & 0xFF) as u8,
        (u & 0xFF) as u8,
        ((u >> 24) & 0xFF) as u8,
    ]
}

/// Из `pfnDrawCharacter`: символ маскируется `& 255`, UV в атласе 16x16
/// с полупиксельным отступом; возвращает `(s1, t1, s2, t2)`.
pub fn char_uv(ch: i32) -> (f32, f32, f32, f32) {
    let ch = ch & 255;
    let col = (ch & 15) as f32 * 0.0625 + (0.5f32 / 256.0);
    let row = (ch >> 4) as f32 * 0.0625 + (0.5f32 / 256.0);
    let size = 0.0625f32 - (1.0f32 / 256.0);
    (col, row, col + size, row + size)
}

/// Из `pfnDrawCharacter`: пробел не рисуется; `y < -height` — вне экрана сверху.
pub fn char_should_skip(ch: i32, y: i32, height: i32) -> bool {
    (ch & 255) == b' ' as i32 || (y as f32) < -(height as f32)
}

/// Кандидаты путей Menu DLL из `UI_LoadProgs` (не-internal ветка):
/// `"<dll_path>/<MENUDLL>"`, `"../<MENUDLL>"`, `"<MENUDLL>"`.
pub fn menu_dll_candidates(dll_path: &str, menudll: &str) -> [String; 3] {
    [
        format!("{dll_path}/{menudll}"),
        format!("../{menudll}"),
        menudll.to_owned(),
    ]
}
// =====================================================================
// UI_ConvertGameInfo / UI_UpdateUserinfo (ядро, без движковых вызовов)
// =====================================================================

/// C: `UI_ConvertGameInfo(GAMEINFO *out, gameinfo_t *in)` — все строки через
/// `Q_strncpy` до своих ёмкостей; `version` — `"%g"`, `size` — `Q_pretifymem(size, 0)`;
/// `GFL_NOMODELS` выставляется через `|=` (существующие флаги в `out` сохраняются).
pub fn ui_convert_game_info(out: &mut GameInfoOut, inp: &GameInfoIn) {
    out.gamefolder = strncpy_truncate(&inp.gamefolder, 64);
    out.startmap = strncpy_truncate(&inp.startmap, 64);
    out.trainmap = strncpy_truncate(&inp.trainmap, 64);
    out.title = strncpy_truncate(&inp.title, 64);
    out.version = strncpy_truncate(&format_g(inp.version), 14);
    out.game_url = strncpy_truncate(&inp.game_url, 256);
    out.update_url = strncpy_truncate(&inp.update_url, 256);
    out.size = strncpy_truncate(&pretifymem(inp.size as f32, 0), 64);
    out.type_ = strncpy_truncate(&inp.type_, 64);
    out.date = strncpy_truncate(&inp.date, 64);
    out.gamemode = inp.gamemode;
    if inp.nomodels {
        out.flags |= GFL_NOMODELS;
    }
}

/// Удобная обёртка: конвертация в свежий [`GameInfoOut`] (как аллокации `modsInfo`).
pub fn convert_game_info(inp: &GameInfoIn) -> GameInfoOut {
    let mut out = GameInfoOut::default();
    ui_convert_game_info(&mut out, inp);
    out
}

/// Список модов из `UI_LoadProgs`: конвертация каждого `SI.games[i]`.
pub fn convert_mods_info(games: &[GameInfoIn]) -> Vec<GameInfoOut> {
    games.iter().map(convert_game_info).collect()
}

/// Ядро `UI_UpdateUserinfo` без проверки `userinfo->modified` (её делает вызов):
/// сначала копируется (усечённый) userinfo, затем из него же читаются
/// `name`/`model`/`topcolor`/`bottomcolor` — как в C.
pub fn apply_userinfo(player: &mut PlayerInfo, userinfo: &str) {
    player.userinfo = strncpy_truncate(userinfo, MAX_INFO_STRING);
    let name = info_value_for_key(&player.userinfo, "name").to_owned();
    let model = info_value_for_key(&player.userinfo, "model").to_owned();
    let top = info_value_for_key(&player.userinfo, "topcolor").to_owned();
    let bottom = info_value_for_key(&player.userinfo, "bottomcolor").to_owned();
    player.name = strncpy_truncate(&name, MAX_SCOREBOARDNAME);
    player.model = strncpy_truncate(&model, PLAYER_MODEL_CAP);
    player.topcolor = q_atoi(&top);
    player.bottomcolor = q_atoi(&bottom);
}

// =====================================================================
// PIC_Scissor / PIC_DrawGeneric (план) / EnableScissor (границы)
// =====================================================================

/// C: `PIC_Scissor(...)` — клиппинг прямоугольника `(x,y,w,h)` к
/// `ds`-scissor-области с пропорциональной правкой UV `(u0,v0,u1,v1)`.
/// `false` — целиком вне области. Проверка C на NULL-указатели `width/height`
/// в Rust не нужна (ссылки не-NULL). Порядок клиппов как в C: left, right
/// (по уже обновлённым `x/width`), top, bottom.
#[allow(clippy::too_many_arguments)]
pub fn pic_scissor(
    ds: &GameuiDraw,
    x: &mut f32,
    y: &mut f32,
    width: &mut f32,
    height: &mut f32,
    u0: &mut f32,
    v0: &mut f32,
    u1: &mut f32,
    v1: &mut f32,
) -> bool {
    if *x + *width <= ds.scissor_x as f32 {
        return false;
    }
    if *x >= (ds.scissor_x + ds.scissor_width) as f32 {
        return false;
    }
    if *y + *height <= ds.scissor_y as f32 {
        return false;
    }
    if *y >= (ds.scissor_y + ds.scissor_height) as f32 {
        return false;
    }
    let dudx = (*u1 - *u0) / *width;
    let dvdy = (*v1 - *v0) / *height;
    if *x < ds.scissor_x as f32 {
        *u0 += (ds.scissor_x as f32 - *x) * dudx;
        *width -= ds.scissor_x as f32 - *x;
        *x = ds.scissor_x as f32;
    }
    if *x + *width > (ds.scissor_x + ds.scissor_width) as f32 {
        *u1 -= (*x + *width - (ds.scissor_x + ds.scissor_width) as f32) * dudx;
        *width = (ds.scissor_x + ds.scissor_width) as f32 - *x;
    }
    if *y < ds.scissor_y as f32 {
        *v0 += (ds.scissor_y as f32 - *y) * dvdy;
        *height -= ds.scissor_y as f32 - *y;
        *y = ds.scissor_y as f32;
    }
    if *y + *height > (ds.scissor_y + ds.scissor_height) as f32 {
        *v1 -= (*y + *height - (ds.scissor_y + ds.scissor_height) as f32) * dvdy;
        *height = (ds.scissor_y + ds.scissor_height) as f32 - *y;
    }
    true
}

/// Результат расчёта UV/размеров из `PIC_DrawGeneric` (до scissor и отрисовки).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PicDrawPlan {
    pub width: f32,
    pub height: f32,
    pub s1: f32,
    pub t1: f32,
    pub s2: f32,
    pub t2: f32,
}

/// Расчёт из `PIC_DrawGeneric` по размеру текстуры `(tex_w, tex_h)`:
/// с `prc` — UV из прямоугольника, при `width == -1 && height == -1` размер
/// прямоугольника; без `prc` — UV `0..1`, при тех же `-1` — размер текстуры.
/// Частичный `-1` (только один из размеров) сохраняется, как в C.
pub fn pic_draw_plan(tex_w: i32, tex_h: i32, prc: Option<&Wrect>, width: f32, height: f32) -> PicDrawPlan {
    let (mut width, mut height) = (width, height);
    let (s1, t1, s2, t2) = if let Some(prc) = prc {
        if width == -1.0 && height == -1.0 {
            width = (prc.right - prc.left) as f32;
            height = (prc.bottom - prc.top) as f32;
        }
        (
            prc.left as f32 / tex_w as f32,
            prc.top as f32 / tex_h as f32,
            prc.right as f32 / tex_w as f32,
            prc.bottom as f32 / tex_h as f32,
        )
    } else {
        (0.0, 0.0, 1.0, 1.0)
    };
    if width == -1.0 && height == -1.0 {
        width = tex_w as f32;
        height = tex_h as f32;
    }
    PicDrawPlan { width, height, s1, t1, s2, t2 }
}

/// Границы из `pfnPIC_EnableScissor`: `x`/`y` клампятся в экран, затем
/// `width`/`height` — в оставшееся место (`scrWidth - x` / `scrHeight - y`).
pub fn scissor_bounds(x: i32, y: i32, width: i32, height: i32, scr_w: i32, scr_h: i32) -> (i32, i32, i32, i32) {
    let x = bound(0, x, scr_w);
    let y = bound(0, y, scr_h);
    let width = bound(0, width, scr_w - x);
    let height = bound(0, height, scr_h - y);
    (x, y, width, height)
}

// =====================================================================
// Гарды/форматы колбэков движку (чистая часть)
// =====================================================================

/// Из `pfnClientCmd`: пустая/отсутствующая строка — `None`;
/// иначе текст команды + `"\n"`.
pub fn client_cmd_text(cmd: Option<&str>) -> Option<String> {
    match cmd {
        Some(s) if !s.is_empty() => Some(format!("{s}\n")),
        _ => None,
    }
}

/// Из `pfnClientJoin`: `"connect <NET_AdrToString(adr)>\n"`.
pub fn client_join_text(addr_display: &str) -> String {
    format!("connect {addr_display}\n")
}

/// Из `pfnChangeInstance`: пустой `newInstance` — `None`; финальное сообщение
/// по умолчанию `""`.
pub fn change_instance_target<'a>(new_instance: Option<&'a str>, final_message: Option<&'a str>) -> Option<(&'a str, &'a str)> {
    match new_instance {
        Some(s) if !s.is_empty() => Some((s, final_message.unwrap_or(""))),
        _ => None,
    }
}

/// Из `pfnHostNewGame`: пустая карта — `None`.
pub fn host_new_game_target(map: Option<&str>) -> Option<&str> {
    match map {
        Some(s) if !s.is_empty() => Some(s),
        _ => None,
    }
}

/// Из `pfnHostEndGame`: финальное сообщение по умолчанию `""`.
pub fn host_end_game_message(msg: Option<&str>) -> &str {
    msg.unwrap_or("")
}

/// Решение `pfnCheckGameDll` по уже полученным фактам (загрузка библиотеки
/// выполняется вызывающим только если первые два условия ложны, как в C):
/// серверная DLL уже загружена, либо `xashds_hacks != 0`, либо загрузка удалась.
pub fn check_game_dll_decision(has_sv_instance: bool, xashds_hacks: i32, load_ok: bool) -> bool {
    has_sv_instance || xashds_hacks != 0 || load_ok
}
// =====================================================================
// Trait'ы зависимостей: Menu DLL и движок (dedup)
// =====================================================================

/// dedup: `UI_FUNCTIONS` (`engine/menu_int.h`) — экспорты Menu DLL.
/// Методы `&self`: реализация интегратора несёт состояние через
/// interior mutability. Дефолты — пустые/`false` (для `&dyn` мока достаточно
/// переопределить нужное); в C поля обязаны быть заполнены DLL при инициализации.
pub trait MenuDll {
    /// C: `pfnVidInit` (в `cl_menu.c` не вызывается).
    fn vid_init(&self) -> i32 { 0 }
    /// C: `pfnInit`.
    fn init(&self) {}
    /// C: `pfnShutdown` (вызывается в `UI_UnloadProgs`).
    fn shutdown(&self) {}
    /// C: `pfnRedraw(flTime)`.
    fn redraw(&self, _fl_time: f32) {}
    /// C: `pfnKeyEvent(key, down)`.
    fn key_event(&self, _key: i32, _down: bool) {}
    /// C: `pfnMouseMove(x, y)`.
    fn mouse_move(&self, _x: i32, _y: i32) {}
    /// C: `pfnSetActiveMenu(active)`.
    fn set_active_menu(&self, _active: bool) {}
    /// C: `pfnAddServerToList(adr, info)`.
    fn add_server_to_list(&self, _adr: &NetAdr, _info: &str) {}
    /// C: `pfnGetCursorPos(*x, *y)` — пара вместо out-указателей.
    fn get_cursor_pos(&self) -> (i32, i32) { (0, 0) }
    /// C: `pfnSetCursorPos(x, y)`.
    fn set_cursor_pos(&self, _x: i32, _y: i32) {}
    /// C: `pfnShowCursor(show)`.
    fn show_cursor(&self, _show: bool) {}
    /// C: `pfnCharEvent(key)`.
    fn char_event(&self, _key: i32) {}
    /// C: `pfnMouseInRect()`.
    fn mouse_in_rect(&self) -> bool { false }
    /// C: `pfnIsVisible()`.
    fn is_visible(&self) -> bool { false }
    /// C: `pfnCreditsActive()` (unused в MainUI).
    fn credits_active(&self) -> bool { false }
    /// C: `pfnFinalCredits()` (вызывается в `Host_Credits`).
    fn final_credits(&self) {}
}

/// dedup: касания движковых `extern`-функций/глобалок, нужные колбэкам
/// из `cl_menu.c`. Все методы — `&self` с дефолтовыми no-op/no-result
/// реализациями: интегратор переопределяет только используемое.
/// `level` для [`EngineHost::log_msg`] — `"ERROR"`/`"WARN"`/`"NOTE"` (C: `MsgDev(D_*)`).
pub trait EngineHost {
    /// C: `MsgDev(level, ...)`.
    fn log_msg(&self, _level: &str, _msg: &str) {}
    /// C: `Cbuf_InsertText(s)`.
    fn cbuf_insert_text(&self, _s: &str) {}
    /// C: `Cbuf_AddText(s)`.
    fn cbuf_add_text(&self, _s: &str) {}
    /// C: `Cbuf_Execute()`.
    fn cbuf_execute(&self) {}
    /// C: `Key_SetKeyDest(dest)` (dedup: dest — [`KEY_GAME`] и др.).
    fn set_key_dest(&self, _dest: i32) {}
    /// C: cvar `host_xashds_hacks->integer`.
    fn xashds_hacks(&self) -> bool { false }
    /// C: `cl.refdef.paused`.
    fn refdef_paused(&self) -> bool { false }
    /// C: `cls.changelevel`.
    fn cls_changelevel(&self) -> bool { false }
    /// C: `AVI_CloseVideo(AVI_GetState(CIN_LOGO))`.
    fn avi_close_logo(&self) {}
    /// C: `AVI_IsActive(AVI_GetState(CIN_LOGO))`.
    fn avi_is_active_logo(&self) -> bool { false }
    /// C: `FS_FileExists(path, gamedironly)`.
    fn fs_file_exists(&self, _path: &str, _gamedironly: bool) -> bool { false }
    /// C: `FS_GetDiskPath(path, gamedironly)` — `None` = файл только в паке.
    fn fs_get_disk_path(&self, _path: &str, _gamedironly: bool) -> Option<String> { None }
    /// C: `AVI_OpenVideo(state, fullpath, false, false, true)`; `fullpath=None` как NULL.
    fn avi_open_logo(&self, _fullpath: Option<&str>) {}
    /// C: `AVI_GetVideoInfo(state, &xres, &yres, &length)` — `None` = false.
    fn avi_get_video_info_logo(&self) -> Option<(i32, i32, f32)> { None }
    /// C: `AVI_GetVideoFrameNumber(state, time)`.
    fn avi_frame_number(&self, _time: f32) -> i32 { 0 }
    /// C: `AVI_GetVideoFrame(state, frame)` — `None` = NULL data.
    fn avi_frame(&self, _frame: i32) -> Option<Vec<u8>> { None }
    /// C: `R_DrawStretchRaw(x, y, w, h, xres, yres, data, redraw)`.
    fn draw_stretch_raw(&self, _x: f32, _y: f32, _w: f32, _h: f32, _xres: i32, _yres: i32, _data: Option<&[u8]>, _redraw: bool) {}
    /// C: `host.realframetime`.
    fn realframetime(&self) -> f32 { 0.0 }
    /// C: `userinfo->modified`.
    fn userinfo_modified(&self) -> bool { false }
    /// C: присвоение `userinfo->modified` (в `pfnRenderScene`).
    fn set_userinfo_modified(&self, _v: bool) {}
    /// C: `Cvar_Userinfo()`.
    fn cvar_userinfo(&self) -> String { String::new() }
    /// C: `R_GetTextureParms(&w, &h, tex)`.
    fn get_texture_parms(&self, _tex: Himage) -> (i32, i32) { (0, 0) }
    /// C: `PicAdjustSize(&x, &y, &w, &h)`.
    fn pic_adjust_size(&self, _x: &mut f32, _y: &mut f32, _w: &mut f32, _h: &mut f32) {}
    /// C: `R_DrawStretchPic(x, y, w, h, s1, t1, s2, t2, tex)`.
    fn draw_stretch_pic(&self, _x: f32, _y: f32, _w: f32, _h: f32, _s1: f32, _t1: f32, _s2: f32, _t2: f32, _tex: Himage) {}
    /// C: `pglColor4ub(r, g, b, a)`.
    fn color4ub(&self, _r: i32, _g: i32, _b: i32, _a: i32) {}
    /// C: `pglColor4ubv(color)`.
    fn color4ubv(&self, _color: Rgba) {}
    /// C: `GL_SetRenderMode(mode)` (dedup: [`RENDER_NORMAL`] и др.).
    fn set_render_mode(&self, _mode: i32) {}
    /// C: `GL_LoadTexture(name, buf, size, flags, NULL)`.
    fn gl_load_texture(&self, _name: &str, _buf: Option<&[u8]>, _size: i32, _flags: i32) -> Himage { 0 }
    /// C: `host.decal_loading` (ставится вокруг загрузки в `pfnPIC_Load`).
    fn set_decal_loading(&self, _on: bool) {}
    /// C: `cls.fillImage`.
    fn fill_image(&self) -> Himage { 0 }
    /// C: `S_StartLocalSound(name, VOL_NORM, false)`.
    fn start_local_sound(&self, _name: &str, _vol: f32) {}
    /// C: `Con_DrawString(x, y, string, color)` -> длина в пикселях.
    fn con_draw_string(&self, _x: i32, _y: i32, _s: &str, _color: Rgba) -> i32 { 0 }
    /// C: `Mod_RegisterModel(path, index)`.
    fn register_model(&self, _path: &str, _index: i32) {}
    /// C: `Mod_Handle(index)`.
    fn model_handle(&self, _index: i32) -> i32 { 0 }
    /// C: `cls.initialized`.
    fn cls_initialized(&self) -> bool { false }
    /// C: `cls.state` (dedup: [`CA_CONNECTING`]).
    fn cls_state(&self) -> i32 { 0 }
    /// C: `R_RenderFrame(fd, false)`.
    fn render_frame(&self, _fd: &RefParams) {}
    /// C: `NET_AdrToString(adr)`.
    fn net_adr_to_string(&self, adr: &NetAdr) -> String { adr.display.clone() }
    /// C: `clgame.dllFuncs.KB_Find(name)` — хэндл вместо указателя на kbutton.
    fn kb_find(&self, _name: &str) -> Option<usize> { None }
    /// C: `_Mem_Alloc(menu.mempool, cb, file, line)` — хэндл вместо `void*`.
    fn mem_alloc(&self, _size: usize, _file: &str, _line: i32) -> usize { 0 }
    /// C: `_Mem_Free(mem, file, line)`.
    fn mem_free(&self, _handle: usize, _file: &str, _line: i32) {}
    /// C: `FS_Search(pattern, true, gamedironly)` — `None` = NULL (не нашлось).
    fn fs_search(&self, _pattern: &str, _gamedironly: bool) -> Option<Vec<String>> { None }
    /// C: `copystring(Sys_GetClipboardData())` — копия; `None` = NULL.
    fn get_clipboard_data(&self) -> Option<String> { None }
    /// C: `svgame.hInstance != NULL`.
    fn svgame_has_instance(&self) -> bool { false }
    /// C: `Cvar_VariableInteger("xashds_hacks")`.
    fn cvar_variable_integer(&self, _name: &str) -> i32 { 0 }
    /// C: `Com_LoadLibrary(SI.gamedll, true) != NULL` (только проба в `pfnCheckGameDll`).
    fn try_load_server_library(&self) -> bool { false }
    /// C: `Com_GetLibraryError()`.
    fn com_library_error(&self) -> String { String::new() }
    /// C: `Com_ResetLibraryError()`.
    fn com_reset_library_error(&self) {}
    /// C: `Host_NewInstance(inst, msg)`.
    fn host_new_instance(&self, _inst: &str, _msg: &str) {}
    /// C: `Host_NewGame(map, false)`.
    fn host_new_game(&self, _map: &str) {}
    /// C: `Host_EndGame(msg)`.
    fn host_end_game(&self, _msg: &str) {}
    /// C: `S_StartBackgroundTrack(intro, main, 0)`; `None` = NULL-трек.
    fn start_background_track(&self, _intro: Option<&str>, _main: Option<&str>) {}
    /// C: `Key_EnableTextInput(enable, false)`.
    fn key_enable_text_input(&self, _enable: i32) {}
    /// C: `Cvar_Set2(name, value, false)` (force=false: read-only не трогаем).
    fn cvar_set2(&self, _name: &str, _value: &str) {}
    /// C: `FS_Delete(path)`.
    fn fs_delete(&self, _path: &str) {}
    /// C: `Host_WriteGameConfig(name)`.
    fn host_write_game_config(&self, _name: &str) {}
    /// C: `Com_FreeLibrary(menu.hInstance)` в `UI_UnloadProgs`.
    fn free_menu_library(&self) {}
    /// C: `Mem_FreePool(&menu.mempool)` в `UI_UnloadProgs`.
    fn free_menu_mempool(&self) {}
    // ---- шаги `UI_LoadProgs`, делегируемые загрузчику интегратора ----
    // Дефолты нейтральны (false/None/пусто): без переопределения
    // `ui_load_progs` честно возвращает `false`, как C при неудачном
    // `Com_LoadLibrary`, — и не трогает состояние дальше шагов, до которых дошёл.
    /// C: `Com_LoadLibrary(path, false) != NULL` для Menu DLL (путь — кандидат
    /// из [`menu_dll_candidates`]).
    fn try_load_menu_library(&self, _path: &str) -> bool { false }
    /// C: `FS_AllowDirectPaths(allow)`.
    fn fs_allow_direct_paths(&self, _allow: bool) {}
    /// C: `GI->dll_path` (пустой — префикс `/` в первом кандидате).
    fn menu_dll_path(&self) -> String { String::new() }
    /// C: `MENUDLL` (платформенное имя, напр. `libxashmenu.so`/`menu.dll`).
    fn menu_dll_name(&self) -> String { String::new() }
    /// C: `Com_GetProcAddress(menu.hInstance, export) != NULL`
    /// (`export` — [`MENU_API_EXPORT`]/[`TEXT_API_EXPORT`]).
    fn menu_export_present(&self, _export: &str) -> bool { false }
    /// C: `GetMenuAPI(&menu.dllFuncs, &gpEngfuncs, menu.globals)` —
    /// `Some(dll)` при успехе, `None` = API отказало.
    fn menu_get_menu_api(&self) -> Option<Box<dyn MenuDll>> { None }
    /// C: `Mem_AllocPool("Menu Pool")` в `UI_LoadProgs`.
    fn menu_alloc_pool(&self) {}
    /// C: `GiveTextApi(&gpTextfuncs)` (вызывается только при наличии экспорта).
    fn menu_give_text_api(&self) -> bool { false }
    /// C: `Com_GetProcAddress(menu.hInstance, "AddTouchButtonToList")`
    /// (необязательный экспорт, `None` = отсутствует).
    fn menu_add_touch_button_export(&self) -> Option<AddTouchButtonToListFn> { None }
    /// C: `SI.games[0..SI.numgames]` (`gameinfo_t`).
    fn menu_games(&self) -> Vec<GameInfoIn> { Vec::new() }
    /// C: `SI.GameInfo` (текущая игра).
    fn menu_current_game(&self) -> GameInfoIn { GameInfoIn::default() }
    /// C: `host.developer`.
    fn host_developer(&self) -> i32 { 0 }
}

/// dedup: `ADDTOUCHBUTTONTOLIST` (`engine/menu_int.h`): необязательный экспорт
/// `"AddTouchButtonToList"`; `color` — 4 байта RGBA вместо `unsigned char*`.
pub type AddTouchButtonToListFn = fn(&str, &str, &str, &[u8], i32);
/// dedup: оболочка над опциональным экспортом выше.
pub type TouchButtonFn = AddTouchButtonToListFn;

// =====================================================================
// Инвентарь таблиц колбэков движку (gEngfuncs / gTextfuncs, порядок как в C)
// =====================================================================

/// Порядок инициализатора `gEngfuncs` в `cl_menu.c` (81 запись).
/// Прямые редиректы на движковые функции интегратор привязывает сам;
/// логика именно этого файла — методы [`MenuState`] и свободные `pfn_*`.
pub const ENGINE_FUNC_NAMES: [&str; 81] = [
    "pfnPIC_Load", "GL_FreeImage", "pfnPIC_Width", "pfnPIC_Height", "pfnPIC_Set",
    "pfnPIC_Draw", "pfnPIC_DrawHoles", "pfnPIC_DrawTrans", "pfnPIC_DrawAdditive",
    "pfnPIC_EnableScissor", "pfnPIC_DisableScissor", "pfnFillRGBA",
    "pfnCvar_RegisterVariable", "Cvar_VariableValue", "Cvar_VariableString",
    "pfnCvarSet", "pfnCvarSetValue", "pfnAddClientCommand", "pfnClientCmd",
    "Cmd_RemoveCommand", "Cmd_Argc", "Cmd_Argv", "Cmd_Args",
    "Con_Printf", "Con_DPrintf", "UI_NPrintf", "UI_NXPrintf", "pfnPlaySound",
    "UI_DrawLogo", "UI_GetLogoWidth", "UI_GetLogoHeight", "UI_GetLogoLength",
    "pfnDrawCharacter", "UI_DrawConsoleString", "UI_DrawSetTextColor",
    "Con_DrawStringLen", "Con_DefaultColor", "pfnGetPlayerModel", "pfnSetPlayerModel",
    "R_ClearScene", "pfnRenderScene", "CL_AddEntity", "Host_Error",
    "FS_FileExists", "pfnGetGameDir", "Cmd_CheckMapsList", "CL_Active",
    "pfnClientJoin", "COM_LoadFileForMe", "COM_ParseFile", "COM_FreeFile",
    "Key_ClearStates", "Key_SetKeyDest", "Key_KeynumToString", "Key_GetBinding",
    "Key_SetBinding", "Key_IsDown", "pfnKeyGetOverstrikeMode",
    "pfnKeySetOverstrikeMode", "pfnKeyGetState", "pfnMemAlloc", "pfnMemFree",
    "pfnGetGameInfo", "pfnGetGamesList", "pfnGetFilesList", "SV_GetComment",
    "CL_GetComment", "pfnCheckGameDll", "pfnGetClipboardData", "Sys_ShellExecute",
    "pfnWriteGameConfig", "pfnChangeInstance", "pfnStartBackgroundTrack",
    "pfnHostEndGame", "Com_RandomFloat", "Com_RandomLong", "IN_SetCursor",
    "pfnIsMapValid", "GL_ProcessTexture", "COM_CompareFileTime", "VID_GetModeString",
];

/// Порядок инициализатора `gTextfuncs` в `cl_menu.c` (4 записи).
pub const TEXT_FUNC_NAMES: [&str; 4] = [
    "pfnEnableTextInput", "Con_UtfProcessChar", "Con_UtfMoveLeft", "Con_UtfMoveRight",
];
// =====================================================================
// MenuState — порт глобалки `menu` (menu_static_t) и её методов
// =====================================================================

/// dedup: `menu_static_t` (`engine/client/client.h`) — только поля,
/// используемые в `cl_menu.c`. `mempool`/`hInstance` заменены на
/// `has_instance` + `Box<dyn MenuDll>` (реальным загрузчиком владеет интегратор).
pub struct MenuState {
    /// C: `menu.hInstance != NULL` (Menu DLL загружена).
    pub has_instance: bool,
    /// C: `menu.dllFuncs` — таблица экспортов Menu DLL.
    pub dll: Option<Box<dyn MenuDll>>,
    /// C: статичный `pfnAddTouchButtonToList` (экспорт DLL, может отсутствовать).
    pub add_touch_button_to_list: Option<AddTouchButtonToListFn>,
    /// C: `menu.playermodel` (preview модель игрока).
    pub player_model: ClEntity,
    /// C: `menu.playerinfo`.
    pub playerinfo: PlayerInfo,
    /// C: `menu.ds`.
    pub ds: GameuiDraw,
    /// C: `menu.gameInfo` (текущая игра).
    pub game_info: GameInfoOut,
    /// C: `menu.modsInfo[MAX_MODS]` (упрощённая информация по всем модам).
    pub mods_info: Vec<GameInfoOut>,
    /// C: `menu.globals` (указатель на `ui_globalvars_t`).
    pub globals: UiGlobalVars,
    /// C: `menu.drawLogo` (логотип разрешено рисовать при открытом меню).
    pub draw_logo: bool,
    /// C: `menu.logo_xres`.
    pub logo_xres: i32,
    /// C: `menu.logo_yres`.
    pub logo_yres: i32,
    /// C: `menu.logo_length` (секунды).
    pub logo_length: f32,
    /// C: `menu.use_text_api`.
    pub use_text_api: bool,
    /// C: `host.key_overstrike` (нужен `pfnKeyGet/SetOverstrikeMode`).
    pub key_overstrike: i32,
    /// C: статичные `cin_time` из `UI_DrawLogo`.
    pub logo_cin_time: f32,
    /// C: статичный `last_frame` из `UI_DrawLogo` (стартует с `-1`).
    pub logo_last_frame: i32,
    /// C: статичный `search_t *t` из `pfnGetFilesList` (жив до следующего вызова).
    pub files_cache: Option<Vec<String>>,
}

impl Default for MenuState {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuState {
    pub fn new() -> Self {
        Self {
            has_instance: false,
            dll: None,
            add_touch_button_to_list: None,
            player_model: ClEntity::default(),
            playerinfo: PlayerInfo::default(),
            ds: GameuiDraw::default(),
            game_info: GameInfoOut::default(),
            mods_info: Vec::new(),
            globals: UiGlobalVars::default(),
            draw_logo: false,
            logo_xres: 0,
            logo_yres: 0,
            logo_length: 0.0,
            use_text_api: false,
            key_overstrike: 0,
            logo_cin_time: 0.0,
            logo_last_frame: -1,
            files_cache: None,
        }
    }

    /// Зарегистрировать загруженную Menu DLL (вызывающий/integrator-бинд в
    /// `UI_LoadProgs` после успешного `GetMenuAPI`).
    pub fn set_dll(&mut self, dll: Box<dyn MenuDll>) {
        self.dll = Some(dll);
        self.has_instance = true;
    }

    /// C: `Q_memset(&menu, 0, sizeof(menu))` в конце `UI_UnloadProgs`
    /// (примечание: в C `last_frame` из `UI_DrawLogo` НЕ сбрасывается — статик
    /// вне структуры; здесь он обнуляется вместе со состоянием, что для
    /// нового цикла загрузки эквивалентно старту `-1`).
    pub fn reset_zeroed(&mut self) {
        *self = Self::new();
    }

    /// Шаг `UI_LoadProgs`: `globals->developer = host.developer`.
    pub fn sync_globals_developer(&mut self, developer: i32) {
        self.globals.developer = developer;
    }

    /// Шаги `UI_LoadProgs`: конвертация списка модов и текущей игры.
    pub fn setup_game_infos(&mut self, games: &[GameInfoIn], current: &GameInfoIn) {
        self.mods_info = convert_mods_info(games);
        self.game_info = convert_game_info(current);
    }

    // ---- проброс в Menu DLL: гард `if (!menu.hInstance) return;` ----

    fn dll_ref(&self) -> Option<&dyn MenuDll> {
        if self.has_instance {
            self.dll.as_deref()
        } else {
            None
        }
    }

    /// C: `UI_UpdateMenu(realtime)` — `pfnRedraw` + `UI_UpdateUserinfo`.
    /// Без DLL — ранний выход, userinfo не обновляется.
    pub fn ui_update_menu(&mut self, host: &dyn EngineHost, realtime: f32) {
        if !self.has_instance {
            return;
        }
        if let Some(dll) = self.dll_ref() {
            dll.redraw(realtime);
        }
        self.ui_update_userinfo(host);
    }

    /// C: `UI_KeyEvent(key, down)`.
    pub fn ui_key_event(&self, key: i32, down: bool) {
        if let Some(dll) = self.dll_ref() {
            dll.key_event(key, down);
        }
    }

    /// C: `UI_MouseMove(x, y)`.
    pub fn ui_mouse_move(&self, x: i32, y: i32) {
        if let Some(dll) = self.dll_ref() {
            dll.mouse_move(x, y);
        }
    }

    /// C: `UI_AddServerToList(adr, info)`.
    pub fn ui_add_server_to_list(&self, adr: &NetAdr, info: &str) {
        if let Some(dll) = self.dll_ref() {
            dll.add_server_to_list(adr, info);
        }
    }

    /// C: `UI_GetCursorPos(pos_x, pos_y)` — без DLL out-параметры не трогаются.
    pub fn ui_get_cursor_pos(&self, pos_x: &mut i32, pos_y: &mut i32) {
        if let Some(dll) = self.dll_ref() {
            let (x, y) = dll.get_cursor_pos();
            *pos_x = x;
            *pos_y = y;
        }
    }

    /// C: `UI_SetCursorPos(x, y)`.
    pub fn ui_set_cursor_pos(&self, x: i32, y: i32) {
        if let Some(dll) = self.dll_ref() {
            dll.set_cursor_pos(x, y);
        }
    }

    /// C: `UI_ShowCursor(show)`.
    pub fn ui_show_cursor(&self, show: bool) {
        if let Some(dll) = self.dll_ref() {
            dll.show_cursor(show);
        }
    }

    /// C: `UI_CharEvent(key)`.
    pub fn ui_char_event(&self, key: i32) {
        if let Some(dll) = self.dll_ref() {
            dll.char_event(key);
        }
    }

    /// C: `UI_CreditsActive()` — без DLL `0`.
    pub fn ui_credits_active(&self) -> bool {
        match self.dll_ref() {
            Some(dll) => dll.credits_active(),
            None => false,
        }
    }

    /// C: `UI_MouseInRect()` — без DLL `1` (мышь «внутри окна»).
    pub fn ui_mouse_in_rect(&self) -> bool {
        match self.dll_ref() {
            Some(dll) => dll.mouse_in_rect(),
            None => true,
        }
    }

    /// C: `UI_IsVisible()` — без DLL `0`.
    pub fn ui_is_visible(&self) -> bool {
        match self.dll_ref() {
            Some(dll) => dll.is_visible(),
            None => false,
        }
    }

    /// C: `Host_Credits()` — `pfnFinalCredits`, без DLL ничего.
    pub fn host_credits(&self) {
        if let Some(dll) = self.dll_ref() {
            dll.final_credits();
        }
    }

    /// C: `UI_SetActiveMenu(fActive)`.
    /// 1) `xashds_hacks && !paused && !changelevel && fActive` -> `"pause\n"` + execute
    ///    (до проверки DLL!); 2) без DLL — при закрытии `Key_SetKeyDest(key_game)`;
    /// 3) `drawLogo = fActive`, `pfnSetActiveMenu`, при закрытии — закрыть logo-video.
    pub fn ui_set_active_menu(&mut self, host: &dyn EngineHost, f_active: bool) {
        if host.xashds_hacks() && !host.refdef_paused() && !host.cls_changelevel() && f_active {
            host.cbuf_insert_text("pause\n");
            host.cbuf_execute();
        }
        if !self.has_instance {
            if !f_active {
                host.set_key_dest(KEY_GAME);
            }
            return;
        }
        self.draw_logo = f_active;
        if let Some(dll) = self.dll_ref() {
            dll.set_active_menu(f_active);
        }
        if !f_active {
            host.avi_close_logo();
        }
    }

    /// C: `UI_UpdateUserinfo()` — только при `userinfo->modified`;
    /// флаг `modified` здесь НЕ сбрасывается.
    pub fn ui_update_userinfo(&mut self, host: &dyn EngineHost) {
        if !host.userinfo_modified() {
            return;
        }
        let info = host.cvar_userinfo();
        apply_userinfo(&mut self.playerinfo, &info);
    }

    /// C: `UI_UnloadProgs()` — `pfnShutdown`, освобождение библиотеки и пула,
    /// полная зачистка состояния. Освобождение реальных хэндлов — движок
    /// ([`EngineHost::free_menu_library`]/[`EngineHost::free_menu_mempool`]).
    pub fn ui_unload_progs(&mut self, host: &dyn EngineHost) {
        if !self.has_instance {
            return;
        }
        if let Some(dll) = self.dll_ref() {
            dll.shutdown();
        }
        host.free_menu_library();
        host.free_menu_mempool();
        self.reset_zeroed();
    }

    /// C: `UI_LoadProgs()` — полная последовательность C; загрузка самой
    /// DLL, поиск экспортов и `GetMenuAPI` делегированы [`EngineHost`]
    /// (нейтральные дефолты = «не загрузилось», шаг до шага как в C):
    /// unload предыдущего инстанса, кандидаты `"<dll_path>/<MENUDLL>"`,
    /// `"../<MENUDLL>"`, `"<MENUDLL>"` c `FS_AllowDirectPaths(true)` только
    /// на фолбэках и `false` на успехе/полном отказе, проверка экспорта
    /// [`MENU_API_EXPORT`], пул меню, `GetMenuAPI`, необязательный
    /// [`TEXT_API_EXPORT`]/touch-экспорт, конвертация `SI.games`/текущей
    /// игры, `globals.developer = host.developer`, `pfnInit`.
    /// Путь `XASH_INTERNAL_GAMELIBS` (`Com_LoadLibrary("menu")`) здесь не
    /// выделен: интегратор с интернальной либой отдаёт её за
    /// [`EngineHost::try_load_menu_library`] на первом кандидате.
    pub fn ui_load_progs(&mut self, host: &dyn EngineHost) -> bool {
        if self.has_instance {
            self.ui_unload_progs(host);
        }
        let candidates = menu_dll_candidates(&host.menu_dll_path(), &host.menu_dll_name());
        if !host.try_load_menu_library(&candidates[0]) {
            host.fs_allow_direct_paths(true);
            if !host.try_load_menu_library(&candidates[1])
                && !host.try_load_menu_library(&candidates[2])
            {
                host.fs_allow_direct_paths(false);
                return false;
            }
        }
        host.fs_allow_direct_paths(false);
        self.has_instance = true;

        if !host.menu_export_present(MENU_API_EXPORT) {
            host.free_menu_library();
            host.log_msg("NOTE", "UI_LoadProgs: can't init menu API\n");
            self.has_instance = false;
            return false;
        }

        host.menu_alloc_pool();
        match host.menu_get_menu_api() {
            Some(dll) => self.dll = Some(dll),
            None => {
                host.free_menu_library();
                host.log_msg("NOTE", "UI_LoadProgs: can't init menu API\n");
                host.free_menu_mempool();
                self.dll = None;
                self.has_instance = false;
                return false;
            }
        }

        self.use_text_api = false;
        if host.menu_export_present(TEXT_API_EXPORT) && host.menu_give_text_api() {
            self.use_text_api = true;
        }
        self.add_touch_button_to_list = host.menu_add_touch_button_export();

        let games = host.menu_games();
        let current = host.menu_current_game();
        self.setup_game_infos(&games, &current);
        self.sync_globals_developer(host.host_developer());

        if let Some(dll) = self.dll_ref() {
            dll.init();
        }
        true
    }
}
// =====================================================================
// Колбэки движку (значения передаются Menu DLL в gEngfuncs)
// =====================================================================

impl MenuState {
    /// C: `UI_DrawLogo(filename, x, y, width, height)` — отрисовка
    /// logo-видео (`CIN_LOGO`). Статические `cin_time`/`last_frame`
    /// живут в полях состояния (см. шапку файла).
    pub fn ui_draw_logo(&mut self, host: &dyn EngineHost, filename: &str, x: f32, y: f32, width: f32, height: f32) {
        if !self.draw_logo {
            return;
        }
        if !host.avi_is_active_logo() {
            let path = logo_path(filename);
            let fullpath = host.fs_get_disk_path(&path, false);
            // C: файл есть (в паке), но на диске нет — ошибка, логотип off
            if host.fs_file_exists(&path, false) && fullpath.is_none() {
                host.log_msg("ERROR", &format!("Couldn't load {path} from packfile. Please extract it\n"));
                self.draw_logo = false;
                return;
            }
            host.avi_open_logo(fullpath.as_deref());
            match host.avi_get_video_info_logo() {
                Some((xres, yres, length)) => {
                    self.logo_xres = xres;
                    self.logo_yres = yres;
                    self.logo_length = length;
                }
                None => {
                    host.avi_close_logo();
                    self.draw_logo = false;
                    return;
                }
            }
            self.logo_cin_time = 0.0;
            self.logo_last_frame = -1;
        }
        if width <= 0.0 || height <= 0.0 {
            // precache-вызов: видео открыто/перемотано, но не рисуем
            self.logo_cin_time = 0.0;
            self.logo_last_frame = -1;
            return;
        }
        self.logo_cin_time = logo_time_advance(self.logo_cin_time, host.realframetime(), self.logo_length);
        let cin_frame = host.avi_frame_number(self.logo_cin_time);
        let (cin_data, redraw) = if cin_frame != self.logo_last_frame {
            let data = host.avi_frame(cin_frame);
            self.logo_last_frame = cin_frame;
            (data, true)
        } else {
            (None, false)
        };
        host.draw_stretch_raw(x, y, width, height, self.logo_xres, self.logo_yres, cin_data.as_deref(), redraw);
    }

    /// C: `UI_GetLogoWidth()`.
    pub fn ui_get_logo_width(&self) -> i32 { self.logo_xres }
    /// C: `UI_GetLogoHeight()`.
    pub fn ui_get_logo_height(&self) -> i32 { self.logo_yres }
    /// C: `UI_GetLogoLength()`.
    pub fn ui_get_logo_length(&self) -> f32 { self.logo_length }

    /// C: `PIC_DrawGeneric(x, y, width, height, prc)` — расчёт, scissor,
    /// `PicAdjustSize`, отрисовка, сброс цвета в белый.
    pub fn pic_draw_generic(&self, host: &dyn EngineHost, x: f32, y: f32, width: i32, height: i32, prc: Option<&Wrect>) {
        let (tex_w, tex_h) = host.get_texture_parms(self.ds.gl_texturenum);
        let mut plan = pic_draw_plan(tex_w, tex_h, prc, width as f32, height as f32);
        let (mut x, mut y) = (x, y);
        if self.ds.scissor_test
            && !pic_scissor(&self.ds, &mut x, &mut y, &mut plan.width, &mut plan.height, &mut plan.s1, &mut plan.t1, &mut plan.s2, &mut plan.t2)
        {
            return;
        }
        host.pic_adjust_size(&mut x, &mut y, &mut plan.width, &mut plan.height);
        host.draw_stretch_pic(x, y, plan.width, plan.height, plan.s1, plan.t1, plan.s2, plan.t2, self.ds.gl_texturenum);
        host.color4ub(255, 255, 255, 255);
    }

    /// C: `pfnPIC_Load(name, buf, size, flags)` — пустое имя: лог + `0`;
    /// иначе `flags |= TF_IMAGE`, загрузка между `decal_loading = true/false`.
    pub fn pfn_pic_load(&self, host: &dyn EngineHost, name: Option<&str>, buf: Option<&[u8]>, size: i32, flags: i32) -> Himage {
        let name = match name {
            Some(s) if !s.is_empty() => s,
            _ => {
                host.log_msg("ERROR", "CL_LoadImage: bad name!\n");
                return 0;
            }
        };
        let flags = flags | TF_IMAGE;
        host.set_decal_loading(true);
        let tx = host.gl_load_texture(name, buf, size, flags);
        host.set_decal_loading(false);
        tx
    }

    /// C: `pfnPIC_Width(hPic)`.
    pub fn pfn_pic_width(&self, host: &dyn EngineHost, h_pic: Himage) -> i32 {
        host.get_texture_parms(h_pic).0
    }

    /// C: `pfnPIC_Height(hPic)`.
    pub fn pfn_pic_height(&self, host: &dyn EngineHost, h_pic: Himage) -> i32 {
        host.get_texture_parms(h_pic).1
    }

    /// C: `pfnPIC_Set(hPic, r, g, b, a)` — текущая текстура + кламп цвета `0..255`.
    pub fn pfn_pic_set(&mut self, host: &dyn EngineHost, h_pic: Himage, r: i32, g: i32, b: i32, a: i32) {
        self.ds.gl_texturenum = h_pic;
        let (r, g, b, a) = (bound(0, r, 255), bound(0, g, 255), bound(0, b, 255), bound(0, a, 255));
        host.color4ub(r, g, b, a);
    }

    /// C: `pfnPIC_Draw` — `kRenderNormal` + `PIC_DrawGeneric`.
    pub fn pfn_pic_draw(&self, host: &dyn EngineHost, x: i32, y: i32, w: i32, h: i32, prc: Option<&Wrect>) {
        host.set_render_mode(RENDER_NORMAL);
        self.pic_draw_generic(host, x as f32, y as f32, w, h, prc);
    }

    /// C: `pfnPIC_DrawTrans` — `kRenderTransTexture` + generic.
    pub fn pfn_pic_draw_trans(&self, host: &dyn EngineHost, x: i32, y: i32, w: i32, h: i32, prc: Option<&Wrect>) {
        host.set_render_mode(RENDER_TRANS_TEXTURE);
        self.pic_draw_generic(host, x as f32, y as f32, w, h, prc);
    }

    /// C: `pfnPIC_DrawHoles` — `kRenderTransAlpha` + generic.
    pub fn pfn_pic_draw_holes(&self, host: &dyn EngineHost, x: i32, y: i32, w: i32, h: i32, prc: Option<&Wrect>) {
        host.set_render_mode(RENDER_TRANS_ALPHA);
        self.pic_draw_generic(host, x as f32, y as f32, w, h, prc);
    }

    /// C: `pfnPIC_DrawAdditive` — `kRenderTransAdd` + generic.
    pub fn pfn_pic_draw_additive(&self, host: &dyn EngineHost, x: i32, y: i32, w: i32, h: i32, prc: Option<&Wrect>) {
        host.set_render_mode(RENDER_TRANS_ADD);
        self.pic_draw_generic(host, x as f32, y as f32, w, h, prc);
    }

    /// C: `pfnPIC_EnableScissor(x, y, w, h)` — границы по `globals.scrWidth/Height`.
    pub fn pfn_pic_enable_scissor(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let (x, y, w, h) = scissor_bounds(x, y, w, h, self.globals.scr_width, self.globals.scr_height);
        self.ds.scissor_x = x;
        self.ds.scissor_y = y;
        self.ds.scissor_width = w;
        self.ds.scissor_height = h;
        self.ds.scissor_test = true;
    }

    /// C: `pfnPIC_DisableScissor()` — всё в ноль, тест выключен.
    pub fn pfn_pic_disable_scissor(&mut self) {
        self.ds.scissor_x = 0;
        self.ds.scissor_y = 0;
        self.ds.scissor_width = 0;
        self.ds.scissor_height = 0;
        self.ds.scissor_test = false;
    }

    /// C: `pfnDrawCharacter(...)` — шрифт Quake 16x16 (см. [`char_uv`]);
    /// цвет применяется ДО scissor-проверки, сброс в белый — после успешной отрисовки.
    #[allow(clippy::too_many_arguments)]
    pub fn pfn_draw_character(&self, host: &dyn EngineHost, ix: i32, iy: i32, iwidth: i32, iheight: i32, ch: i32, ul_rgba: i32, h_font: Himage) {
        if char_should_skip(ch, iy, iheight) {
            return;
        }
        let color = unpack_rgba(ul_rgba);
        host.color4ubv(color);
        let (mut s1, mut t1, mut s2, mut t2) = char_uv(ch);
        let (mut x, mut y, mut w, mut h) = (ix as f32, iy as f32, iwidth as f32, iheight as f32);
        if self.ds.scissor_test && !pic_scissor(&self.ds, &mut x, &mut y, &mut w, &mut h, &mut s1, &mut t1, &mut s2, &mut t2) {
            return;
        }
        host.set_render_mode(RENDER_TRANS_TEXTURE);
        host.draw_stretch_pic(x, y, w, h, s1, t1, s2, t2, h_font);
        host.color4ub(255, 255, 255, 255);
    }

    /// C: `UI_DrawConsoleString(x, y, string)` — пусто: `0`; иначе длина
    /// через `Con_DrawString`, `textColor` принудительно в белый,
    /// возврат — `x + drawLen`.
    pub fn ui_draw_console_string(&mut self, host: &dyn EngineHost, x: i32, y: i32, string: Option<&str>) -> i32 {
        let string = match string {
            Some(s) if !s.is_empty() => s,
            _ => return 0,
        };
        let color = self.ds.text_color;
        let draw_len = host.con_draw_string(x, y, string, color);
        self.ds.text_color = [255, 255, 255, 255];
        x + draw_len
    }

    /// C: `UI_DrawSetTextColor(r, g, b, alpha)` — комментарий обещает bound,
    /// код просто пишет в `byte[4]` (усечение по модулю 256).
    pub fn ui_draw_set_text_color(&mut self, r: i32, g: i32, b: i32, alpha: i32) {
        self.ds.text_color = [r as u8, g as u8, b as u8, alpha as u8];
    }

    /// C: `UI_AddTouchButtonToList(...)` — форвард опциональному экспорту,
    /// если DLL его предоставила.
    pub fn ui_add_touch_button_to_list(&self, name: &str, texture: &str, command: &str, color: &[u8], flags: i32) {
        if let Some(f) = self.add_touch_button_to_list {
            f(name, texture, command, color, flags);
        }
    }

    /// C: `pfnGetPlayerModel()` — `&menu.playermodel`.
    pub fn pfn_get_player_model(&self) -> &ClEntity {
        &self.player_model
    }

    /// C: `pfnKeyGetOverstrikeMode()` — `host.key_overstrike`.
    pub fn pfn_key_get_overstrike_mode(&self) -> i32 {
        self.key_overstrike
    }

    /// C: `pfnKeySetOverstrikeMode(fActive)`.
    pub fn pfn_key_set_overstrike_mode(&mut self, f_active: i32) {
        self.key_overstrike = f_active;
    }

    /// C: `pfnGetGameInfo(p)` — `NULL` -> `0`; иначе копия `menu.gameInfo`, `1`.
    pub fn pfn_get_game_info(&self, out: Option<&mut GameInfoOut>) -> i32 {
        match out {
            Some(o) => {
                *o = self.game_info.clone();
                1
            }
            None => 0,
        }
    }

    /// C: `pfnGetGamesList(numGames)` — список `mods_info`;
    /// число — из `SI.numgames` (здесь длина списка, строится в загрузке 1:1).
    pub fn pfn_get_games_list(&self, num_games: Option<&mut i32>) -> &[GameInfoOut] {
        if let Some(n) = num_games {
            *n = self.mods_info.len() as i32;
        }
        &self.mods_info
    }

    /// C: `pfnGetFilesList(pattern, numFiles, gamedironly)` — предыдущий
    /// поиск освобождается следующим вызовом (кэш заменяется целиком);
    /// не найдено — `None` и `*numFiles = 0`.
    pub fn pfn_get_files_list<'a>(&'a mut self, host: &dyn EngineHost, pattern: &str, num_files: Option<&mut i32>, gamedironly: bool) -> Option<&'a [String]> {
        self.files_cache = host.fs_search(pattern, gamedironly);
        let len = self.files_cache.as_ref().map(|v| v.len() as i32).unwrap_or(0);
        if let Some(n) = num_files {
            *n = len;
        }
        self.files_cache.as_deref()
    }
}
// =====================================================================
// Свободные колбэки движку (в C не используют `menu`)
// =====================================================================

/// C: `pfnFillRGBA(x, y, w, h, r, g, b, a)` — кламп цвета, `kRenderTransTexture`,
/// заливка `cls.fillImage` на всю UV, сброс цвета в белый.
pub fn pfn_fill_rgba(host: &dyn EngineHost, x: i32, y: i32, w: i32, h: i32, r: i32, g: i32, b: i32, a: i32) {
    let (r, g, b, a) = (bound(0, r, 255), bound(0, g, 255), bound(0, b, 255), bound(0, a, 255));
    host.color4ub(r, g, b, a);
    host.set_render_mode(RENDER_TRANS_TEXTURE);
    host.draw_stretch_pic(x as f32, y as f32, w as f32, h as f32, 0.0, 0.0, 1.0, 1.0, host.fill_image());
    host.color4ub(255, 255, 255, 255);
}

/// C: `pfnClientCmd(exec_now, cmd)` — пусто: ничего; иначе `Cbuf_AddText(cmd + "\n")`,
/// при `exec_now` сразу `Cbuf_Execute()`.
pub fn pfn_client_cmd(host: &dyn EngineHost, exec_now: bool, cmd: Option<&str>) {
    if let Some(text) = client_cmd_text(cmd) {
        host.cbuf_add_text(&text);
        if exec_now {
            host.cbuf_execute();
        }
    }
}

/// C: `pfnPlaySound(szSound)` — пусто: ничего; иначе `S_StartLocalSound(name, VOL_NORM, false)`.
pub fn pfn_play_sound(host: &dyn EngineHost, sound: Option<&str>) {
    if let Some(s) = sound {
        if !s.is_empty() {
            host.start_local_sound(s, VOL_NORM);
        }
    }
}

/// C: `pfnSetPlayerModel(ent, path)` — модель в слот `MAX_MODELS-1`.
pub fn pfn_set_player_model(host: &dyn EngineHost, ent: &mut ClEntity, path: &str) {
    let index = MAX_MODELS - 1;
    host.register_model(path, index);
    ent.curstate_modelindex = index;
    ent.model = host.model_handle(index);
}

/// C: `pfnRenderScene(fd)` — порядок важен: `!initialized` -> выход;
/// `state < ca_connecting` -> `userinfo->modified = true` (ДО проверки fov!);
/// `fd == NULL || fov_x <= 0 || fov_y <= 0` -> выход; иначе `R_RenderFrame`.
pub fn pfn_render_scene(host: &dyn EngineHost, fd: Option<&RefParams>) {
    if !host.cls_initialized() {
        return;
    }
    if host.cls_state() < CA_CONNECTING {
        host.set_userinfo_modified(true);
    }
    let fd = match fd {
        Some(fd) => fd,
        None => return,
    };
    if fd.fov_x <= 0.0 || fd.fov_y <= 0.0 {
        return;
    }
    host.render_frame(fd);
}

/// C: `pfnClientJoin(adr)` — только `Cbuf_AddText("connect ...\n")`, без execute.
pub fn pfn_client_join(host: &dyn EngineHost, adr: &NetAdr) {
    let text = client_join_text(&host.net_adr_to_string(adr));
    host.cbuf_add_text(&text);
}

/// C: `pfnKeyGetState(name)` — `KB_Find` клиентской DLL или `None`.
/// Хэндл `usize` вместо `void*` (см. [`EngineHost::kb_find`]).
pub fn pfn_key_get_state(host: &dyn EngineHost, name: &str) -> Option<usize> {
    host.kb_find(name)
}

/// C: `pfnMemAlloc(cb, filename, fileline)` — пул меню.
pub fn pfn_mem_alloc(host: &dyn EngineHost, size: usize, filename: &str, line: i32) -> usize {
    host.mem_alloc(size, filename, line)
}

/// C: `pfnMemFree(mem, filename, fileline)`.
pub fn pfn_mem_free(host: &dyn EngineHost, handle: usize, filename: &str, line: i32) {
    host.mem_free(handle, filename, line)
}

/// C: `pfnGetClipboardData()` — копия буфера обмена (владелец — вызывающий).
pub fn pfn_get_clipboard_data(host: &dyn EngineHost) -> Option<String> {
    host.get_clipboard_data()
}

/// C: `pfnCheckGameDll()` — см. [`check_game_dll_decision`]; при неудаче загрузки:
/// `MsgDev(D_WARN, ...)` с текстом ошибки библиотеки, затем сброс ошибки.
/// (`TARGET_OS_IPHONE` early-true ветка здесь опущена — не наша платформа.)
pub fn pfn_check_game_dll(host: &dyn EngineHost) -> bool {
    if host.svgame_has_instance() {
        return true;
    }
    if host.cvar_variable_integer("xashds_hacks") != 0 {
        return true;
    }
    host.com_reset_library_error();
    if host.try_load_server_library() {
        return true;
    }
    host.log_msg("WARN", &format!("Could not load server library:\n{}", host.com_library_error()));
    host.com_reset_library_error();
    false
}

/// C: `pfnChangeInstance(newInstance, szFinalMessage)` — пустой инстанс: выход;
/// сообщение по умолчанию `""`.
pub fn pfn_change_instance(host: &dyn EngineHost, new_instance: Option<&str>, final_message: Option<&str>) {
    if let Some((inst, msg)) = change_instance_target(new_instance, final_message) {
        host.host_new_instance(inst, msg);
    }
}

/// C: `pfnHostNewGame(mapName)` — пустая карта: выход; `Host_NewGame(map, false)`.
pub fn pfn_host_new_game(host: &dyn EngineHost, map_name: Option<&str>) {
    if let Some(map) = host_new_game_target(map_name) {
        host.host_new_game(map);
    }
}

/// C: `pfnHostEndGame(szFinalMessage)` — сообщение по умолчанию `""`, вызов всегда.
pub fn pfn_host_end_game(host: &dyn EngineHost, final_message: Option<&str>) {
    host.host_end_game(host_end_game_message(final_message));
}

/// C: `pfnStartBackgroundTrack(intro, main)` — `S_StartBackgroundTrack(intro, main, 0)`.
pub fn pfn_start_background_track(host: &dyn EngineHost, intro: Option<&str>, main: Option<&str>) {
    host.start_background_track(intro, main);
}

/// C: `pfnEnableTextInput(enable)` — `Key_EnableTextInput(enable, false)`.
pub fn pfn_enable_text_input(host: &dyn EngineHost, enable: i32) {
    host.key_enable_text_input(enable);
}

/// C: `pfnCvarSet(name, value)` — `Cvar_Set2(name, value, false)`
/// (доверия к скриптам меню нет: read-only cvar не меняем).
pub fn pfn_cvar_set(host: &dyn EngineHost, name: &str, value: &str) {
    host.cvar_set2(name, value);
}

/// C: `pfnCvarSetValue(name, value)` — форматирование [`format_cvar_value`].
pub fn pfn_cvar_set_value(host: &dyn EngineHost, name: &str, value: f32) {
    let text = format_cvar_value(value);
    host.cvar_set2(name, &text);
}

/// C: `pfnWriteGameConfig(name)` — имя игнорируется: всегда пишется
/// `gamesettings.cfg` (не `game.cfg`), затем `game.cfg` удаляется.
pub fn pfn_write_game_config(host: &dyn EngineHost, _name: Option<&str>) {
    host.host_write_game_config("gamesettings.cfg");
    host.fs_delete("game.cfg");
}






