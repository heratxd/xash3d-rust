//! Порт `xash3d/engine/common/dedicated.c` (732 строки) — заглушки
//! dedicated-сервера.
//!
//! Файл целиком под `#ifdef XASH_DEDICATED`: клиентские/рендерные/звуковые
//! подсистемы заменены пустыми телами и константными возвратами, а
//! `Host_InputFrame` только вызывает `Cbuf_Execute()`. Реальное содержимое
//! (не заглушки):
//! - таблица `svc_strings[256]` (64 ненулевых имени, остальное `NULL`);
//! - предикаты статуса (`CL_IsInGame() == true`, остальные — `false`);
//! - `BoundPoly` / `SubdividePolygon_r` / `GL_SubdivideSurface`
//!   (подразбиение warp-поверхностей, копия логики из client-рендера);
//! - `R_StudioLoadHeader` / `R_StudioBodyVariations` /
//!   `Mod_LoadStudioModel` / `Mod_UnloadStudioModel` (studio-модели);
//! - `Mod_LoadSpriteModel` / `Mod_UnloadSpriteModel` (sprite-модели).
//!
//! ВАЖНО про stdin-цикл: в самом `dedicated.c` его НЕТ — только
//! `Host_InputFrame() -> Cbuf_Execute()`. Чтение строк с терминала живёт
//! в платформенном слое движка. Поэтому здесь шов сделан трейтами:
//! [`InputLinesSource`] (источник строк ввода), [`PrintSink`] (печать) и
//! [`CommandSink`] (очередь команд + исполнение буфера, аналог
//! `Cbuf_AddText`/`Cbuf_Execute`). [`DedicatedFrontEnd`] — тонкий клей
//! поверх них (цикл построчно + статус-строка), а не дословный порт
//! отсутствующего кода; OS raw-mode терминала сюда не входит (stub, см.
//! SUMMARY.md).
//!
//! Зависимости движка — локальные минимальные типы, помечены
//! `integrator: dedup` (см. SUMMARY.md): `qboolean`, `byte`, `vec3_t`,
//! `fs_offset_t`, `modtype_t`, `model_t`→[`Model`], `msurface_t`,
//! `glpoly_t`, `mtexinfo_t`/`texture_t`, `world_static_t` (поля
//! `lm_sample_size`/`block_size` — макросы `LM_SAMPLE_SIZE`/`BLOCK_SIZE`),
//! opaque `soundlist_t`/`decallist_s`/`con_nprint_s`/`imgfilter_t`.
//! `RadiusFromBounds` — из `mathlib.c`, помечен dedup.
//!
//! Отступления от C (безопасность Rust):
//! - `Host_Error("Mod_SubdividePolygon: too many vertexes...")` (fatal в C)
//!   стал возвращаемым [`SubdivideError`]; интегратор решает, абортить ли.
//! - `Mod_LoadStudioModel` в C пишет в глобальный `loadmodel`, а параметр
//!   `mod` использует только для имени в ошибке, — сохранено как есть:
//!   `mod` (имя для сообщений) и `loadmodel` (приёмник) — разные параметры.
//! - Буферы проверяются на длину вместо UB при кривых заголовках.

#![allow(non_camel_case_types, non_snake_case)]

use std::collections::VecDeque;
use std::fmt;
use std::os::raw::{c_char, c_int, c_long, c_uint, c_void};

// ---- dep: базовые типы (integrator: dedup) ----

/// integrator: dedup — C: `typedef unsigned char byte;` (`xash3d_types.h`).
pub type byte = u8;
/// integrator: dedup — C: `typedef float vec_t;`
pub type vec_t = f32;
/// integrator: dedup — C: `typedef vec_t vec3_t[3];`
pub type vec3_t = [f32; 3];
/// integrator: dedup — C: `typedef off_t fs_offset_t;` (`common.h`, 64 бит на Linux).
pub type fs_offset_t = c_long;

/// integrator: dedup — C: `typedef enum { false, true } qboolean;`
/// (4 байта в C; здесь `#[repr(C)]`-enum тех же размера/значений).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum qboolean {
    #[default]
    False = 0,
    True = 1,
}

/// integrator: dedup — C enum variant: `false`.
pub const FALSE: qboolean = qboolean::False;
/// integrator: dedup — C enum variant: `true`.
pub const TRUE: qboolean = qboolean::True;

impl From<bool> for qboolean {
    fn from(b: bool) -> Self {
        if b { qboolean::True } else { qboolean::False }
    }
}
impl From<qboolean> for bool {
    fn from(q: qboolean) -> Self {
        q == qboolean::True
    }
}

// ---- константы из заголовков движка (dedup) ----

/// C (`gl_local.h`): `#define SUBDIVIDE_SIZE 64`.
pub const SUBDIVIDE_SIZE: usize = 64;
/// C (`com_model.h`): `#define VERTEXSIZE 7` (xyz + s1t1 + s2t2).
pub const VERTEXSIZE: usize = 7;
/// C (`gl_local.h`): `#define BLOCK_SIZE_DEFAULT 128`.
pub const BLOCK_SIZE_DEFAULT: c_int = 128;
/// C (`gl_local.h`): `#define BLOCK_SIZE_MAX 1024`.
pub const BLOCK_SIZE_MAX: c_int = 1024;
/// C (`bspfile.h`): `#define SURF_DRAWTURB BIT(4)`.
pub const SURF_DRAWTURB: c_int = 1 << 4;
/// C (`studio.h`): `#define STUDIO_VERSION 10`.
pub const STUDIO_VERSION: c_int = 10;
/// C (`studio.h`): `#define IDSTUDIOHEADER (('T'<<24)+('S'<<16)+('D'<<8)+'I')`.
pub const IDSTUDIOHEADER: c_int = (('T' as c_int) << 24) | (('S' as c_int) << 16) | (('D' as c_int) << 8) | ('I' as c_int);
/// C (`studio.h`): `#define STUDIO_STATIC 0x8000`.
pub const STUDIO_STATIC: c_int = 0x8000;
/// C (`sprite.h`): `#define IDSPRITEHEADER (('P'<<24)+('S'<<16)+('D'<<8)+'I')`.
pub const IDSPRITEHEADER: c_int = (('P' as c_int) << 24) | (('S' as c_int) << 16) | (('D' as c_int) << 8) | ('I' as c_int);
/// C (`sprite.h`): `#define SPRITE_VERSION 2`.
pub const SPRITE_VERSION: c_int = 2;

// ---- svc_strings[256] (dedicated.c:18-84) ----

/// C: `const char *svc_strings[256]` — первые 64 записи заданы, остальные `NULL`.
/// Здесь: `Some(name)` для 0..64, `None` дальше (аналог `NULL`).
#[allow(non_upper_case_globals)]
pub static svc_strings: [Option<&'static str>; 256] = {
    let mut arr: [Option<&'static str>; 256] = [None; 256];
    arr[0] = Some("svc_bad");
    arr[1] = Some("svc_nop");
    arr[2] = Some("svc_disconnect");
    arr[3] = Some("svc_changing");
    arr[4] = Some("svc_version");
    arr[5] = Some("svc_setview");
    arr[6] = Some("svc_sound");
    arr[7] = Some("svc_time");
    arr[8] = Some("svc_print");
    arr[9] = Some("svc_stufftext");
    arr[10] = Some("svc_setangle");
    arr[11] = Some("svc_serverdata");
    arr[12] = Some("svc_lightstyle");
    arr[13] = Some("svc_updateuserinfo");
    arr[14] = Some("svc_deltatable");
    arr[15] = Some("svc_clientdata");
    arr[16] = Some("svc_stopsound");
    arr[17] = Some("svc_updatepings");
    arr[18] = Some("svc_particle");
    arr[19] = Some("svc_restoresound");
    arr[20] = Some("svc_spawnstatic");
    arr[21] = Some("svc_event_reliable");
    arr[22] = Some("svc_spawnbaseline");
    arr[23] = Some("svc_temp_entity");
    arr[24] = Some("svc_setpause");
    arr[25] = Some("svc_signonnum");
    arr[26] = Some("svc_centerprint");
    arr[27] = Some("svc_event");
    arr[28] = Some("svc_soundindex");
    arr[29] = Some("svc_ambientsound");
    arr[30] = Some("svc_intermission");
    arr[31] = Some("svc_modelindex");
    arr[32] = Some("svc_cdtrack");
    arr[33] = Some("svc_serverinfo");
    arr[34] = Some("svc_eventindex");
    arr[35] = Some("svc_weaponanim");
    arr[36] = Some("svc_bspdecal");
    arr[37] = Some("svc_roomtype");
    arr[38] = Some("svc_addangle");
    arr[39] = Some("svc_usermessage");
    arr[40] = Some("svc_packetentities");
    arr[41] = Some("svc_deltapacketentities");
    arr[42] = Some("svc_chokecount");
    arr[43] = Some("svc_resourcelist");
    arr[44] = Some("svc_deltamovevars");
    arr[45] = Some("svc_customization");
    arr[46] = Some("svc_unused46");
    arr[47] = Some("svc_crosshairangle");
    arr[48] = Some("svc_soundfade");
    arr[49] = Some("svc_unused49");
    arr[50] = Some("svc_unused50");
    arr[51] = Some("svc_director");
    arr[52] = Some("svc_studiodecal");
    arr[53] = Some("svc_unused53");
    arr[54] = Some("svc_unused54");
    arr[55] = Some("svc_unused55");
    arr[56] = Some("svc_unused56");
    arr[57] = Some("svc_querycvarvalue");
    arr[58] = Some("svc_querycvarvalue2");
    arr[59] = Some("svc_unused59");
    arr[60] = Some("svc_unused60");
    arr[61] = Some("svc_unused61");
    arr[62] = Some("svc_unused62");
    arr[63] = Some("svc_unused63");
    arr
};

/// Число ненулевых записей в `svc_strings` в оригинале.
pub const SVC_STRING_COUNT: usize = 64;

/// Имя svc-сообщения по индексу; `None` вне 0..64 (C: `NULL` / выход за таблицу).
pub fn svc_string_name(index: usize) -> Option<&'static str> {
    svc_strings.get(index).copied().flatten()
}

// ---- предикаты статуса (dedicated.c:88-133) ----

/// C: `qboolean CL_Active(void) { return false; }`.
pub fn CL_Active() -> qboolean { FALSE }
/// C: `qboolean CL_IsInGame(void) { return true; }` — always active for dedicated.
pub fn CL_IsInGame() -> qboolean { TRUE }
/// C: `qboolean CL_IsInMenu(void) { return false; }`.
pub fn CL_IsInMenu() -> qboolean { FALSE }
/// C: `qboolean CL_IsInConsole(void) { return false; }`.
pub fn CL_IsInConsole() -> qboolean { FALSE }
/// C: `qboolean CL_IsIntermission(void) { return false; }`.
pub fn CL_IsIntermission() -> qboolean { FALSE }
/// C: `qboolean CL_IsPlaybackDemo(void) { return false; }`.
pub fn CL_IsPlaybackDemo() -> qboolean { FALSE }
/// C: `qboolean CL_DisableVisibility(void) { return false; }`.
pub fn CL_DisableVisibility() -> qboolean { FALSE }
/// C: `qboolean CL_IsBackgroundDemo(void) { return false; }`.
pub fn CL_IsBackgroundDemo() -> qboolean { FALSE }
/// C: `qboolean CL_IsBackgroundMap(void) { return false; }`.
pub fn CL_IsBackgroundMap() -> qboolean { FALSE }

/// Снимок всех статус-предикатов dedicated-сервера одним куском.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DedicatedStatus {
    pub active: qboolean,
    pub is_in_game: qboolean,
    pub is_in_menu: qboolean,
    pub is_in_console: qboolean,
    pub is_intermission: qboolean,
    pub is_playback_demo: qboolean,
    pub disable_visibility: qboolean,
    pub is_background_demo: qboolean,
    pub is_background_map: qboolean,
}

/// Собрать [`DedicatedStatus`] из предикатов выше (как в C — константы).
pub fn dedicated_status() -> DedicatedStatus {
    DedicatedStatus {
        active: CL_Active(),
        is_in_game: CL_IsInGame(),
        is_in_menu: CL_IsInMenu(),
        is_in_console: CL_IsInConsole(),
        is_intermission: CL_IsIntermission(),
        is_playback_demo: CL_IsPlaybackDemo(),
        disable_visibility: CL_DisableVisibility(),
        is_background_demo: CL_IsBackgroundDemo(),
        is_background_map: CL_IsBackgroundMap(),
    }
}

impl DedicatedStatus {
    /// Однострочный статус для печати в консоль (клей front-end, не C).
    pub fn to_line(&self) -> String {
        format!(
            "dedicated: active={} in_game={} in_menu={} in_console={} intermission={} playback_demo={} disable_visibility={} background_demo={} background_map={}",
            bool::from(self.active),
            bool::from(self.is_in_game),
            bool::from(self.is_in_menu),
            bool::from(self.is_in_console),
            bool::from(self.is_intermission),
            bool::from(self.is_playback_demo),
            bool::from(self.disable_visibility),
            bool::from(self.is_background_demo),
            bool::from(self.is_background_map),
        )
    }
}

// ---- трейты шва front-end (stdin / печать / командный буфер) ----

/// Источник строк ввода (stdin на dedicated). Реальная реализация —
/// платформенный слой; здесь шов для тестов и интегратора.
pub trait InputLinesSource {
    /// Следующая строка ввода без завершающего `\n`/`\r\n`, `None` = EOF.
    fn next_line(&mut self) -> Option<String>;
}

/// Приёмник печатного вывода (консоль dedicated-сервера).
pub trait PrintSink {
    fn print(&mut self, txt: &str);
}

/// Командный буфер движка: очередь команд + исполнение (C: `Cbuf_AddText`
/// не в этом файле; `Cbuf_Execute` вызывается из `Host_InputFrame`).
pub trait CommandSink {
    /// Поставить строку в командный буфер (аналог `Cbuf_AddText`).
    fn queue_command(&mut self, line: &str);
    /// Исполнить накопленное (C: `Cbuf_Execute()`).
    fn execute_buffer(&mut self);
}

/// Шов специально под `Host_InputFrame` (C: `void Host_InputFrame(void)
/// { Cbuf_Execute(); }`).
pub trait CommandBufferSink {
    fn cbuf_execute(&mut self);
}

/// Пустой командный буфер (для тестов/стабов интегратора).
#[derive(Debug, Default)]
pub struct NoopCommandBuffer;
impl CommandBufferSink for NoopCommandBuffer {
    fn cbuf_execute(&mut self) {}
}
impl CommandSink for NoopCommandBuffer {
    fn queue_command(&mut self, _line: &str) {}
    fn execute_buffer(&mut self) {}
}

/// Источник строк из готовой очереди (тесты, replay логов).
#[derive(Debug, Default)]
pub struct VecInputSource {
    lines: VecDeque<String>,
}
impl VecInputSource {
    pub fn new(lines: Vec<String>) -> Self {
        VecInputSource { lines: lines.into() }
    }
}
impl InputLinesSource for VecInputSource {
    fn next_line(&mut self) -> Option<String> {
        self.lines.pop_front()
    }
}

/// Печать в память (тесты): накапливает строки как есть.
#[derive(Debug, Default)]
pub struct VecPrintSink {
    pub lines: Vec<String>,
}
impl PrintSink for VecPrintSink {
    fn print(&mut self, txt: &str) {
        self.lines.push(txt.to_string());
    }
}

/// Печать в никуда.
#[derive(Debug, Default)]
pub struct NullPrintSink;
impl PrintSink for NullPrintSink {
    fn print(&mut self, _txt: &str) {}
}

/// Разбор одной входной строки: срезать завершающие `\r`/`\n`;
/// пустая (только перевод строки) → `None`. Ведущие пробелы не трогаем —
/// их смысл определяет командный буфер движка.
pub fn parse_console_line(line: &str) -> Option<&str> {
    let line = line.trim_end_matches(['\r', '\n']);
    if line.is_empty() { None } else { Some(line) }
}

/// Front-end dedicated-сервера: stdin-цикл + статус поверх трейтов.
/// `host_input_frame` — дословный аналог C; `run_console_loop`/`print_status`
/// — тонкий клей по постановке батча (в `dedicated.c` их нет).
pub struct DedicatedFrontEnd<I, P, C> {
    input: I,
    print: P,
    commands: C,
}

impl<I, P, C> DedicatedFrontEnd<I, P, C> {
    pub fn new(input: I, print: P, commands: C) -> Self {
        DedicatedFrontEnd { input, print, commands }
    }
    pub fn print_sink(&self) -> &P { &self.print }
    pub fn commands(&self) -> &C { &self.commands }
    pub fn into_parts(self) -> (I, P, C) { (self.input, self.print, self.commands) }
}

impl<I: InputLinesSource, P: PrintSink, C: CommandSink> DedicatedFrontEnd<I, P, C> {
    /// C: `Host_InputFrame() { Cbuf_Execute(); }`.
    pub fn host_input_frame(&mut self) {
        self.commands.execute_buffer();
    }

    /// Цикл: строка → `parse_console_line` → очередь + исполнение.
    /// Возвращает число исполненных непустых строк. EOF — выход.
    pub fn run_console_loop(&mut self) -> usize {
        let mut executed = 0usize;
        while let Some(raw) = self.input.next_line() {
            if let Some(line) = parse_console_line(&raw) {
                let line = line.to_string();
                self.commands.queue_command(&line);
                self.commands.execute_buffer();
                executed += 1;
            }
        }
        executed
    }

    /// Напечатать [`DedicatedStatus`] в sink.
    pub fn print_status(&mut self) {
        let line = dedicated_status().to_line();
        self.print.print(&line);
    }
}

// ---- opaque dep-типы (integrator: dedup) ----

/// integrator: dedup — opaque `soundlist_t` (реальное определение в звуковом слое).
#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct soundlist_t {
    _private: [u8; 0],
}
/// integrator: dedup — opaque `struct decallist_s`.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct decallist_s {
    _private: [u8; 0],
}
/// integrator: dedup — opaque `struct con_nprint_s`.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct con_nprint_s {
    _private: [u8; 0],
}
/// integrator: dedup — opaque `imgfilter_t`.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct imgfilter_t {
    _private: [u8; 0],
}

// ---- no-op заглушки dedicated.c:135-294 (дословно пустые тела) ----

/// C: `void Con_Print(const char *txt) {}`.
pub fn Con_Print(_txt: &str) {}
/// C: `void CL_ProcessFile(qboolean, const char *) {}`.
pub fn CL_ProcessFile(_successfully_received: qboolean, _filename: &str) {}
/// C: `void CL_Init() {}`.
pub fn CL_Init() {}
/// C: `void Key_Init() {}`.
pub fn Key_Init() {}
/// C: `void IN_Init() {}`.
pub fn IN_Init() {}
/// C: `void CL_Drop() {}`.
pub fn CL_Drop() {}
/// C: `void CL_ClearEdicts() {}`.
pub fn CL_ClearEdicts() {}
/// C: `void Key_SetKeyDest(int) {}`.
pub fn Key_SetKeyDest(_key_dest: c_int) {}
/// C: `void UI_SetActiveMenu(qboolean) {}`.
pub fn UI_SetActiveMenu(_f_active: qboolean) {}
/// C: `void CL_WriteMessageHistory() {}`.
pub fn CL_WriteMessageHistory() {}
/// C: `void Host_ClientFrame() {}`.
pub fn Host_ClientFrame() {}

/// C: `void Host_InputFrame() { Cbuf_Execute(); }` — единственная
/// непустая заглушка списка; исполнение делегировано в [`CommandBufferSink`].
pub fn Host_InputFrame<C: CommandBufferSink>(cbuf: &mut C) {
    cbuf.cbuf_execute();
}

/// C: `void R_ClearAllDecals() {}`.
pub fn R_ClearAllDecals() {}
/// C: `int R_CreateDecalList(struct decallist_s *, qboolean) { return 0; }`.
pub fn R_CreateDecalList(_plist: *mut decallist_s, _changelevel: qboolean) -> c_int { 0 }
/// C: `void S_StopSound(int, int, const char *) {}`.
pub fn S_StopSound(_entnum: c_int, _channel: c_int, _soundname: &str) {}
/// C: `int S_GetCurrentStaticSounds(soundlist_t *, int) { return 0; }`.
pub fn S_GetCurrentStaticSounds(_pout: *mut soundlist_t, _size: c_int) -> c_int { 0 }
/// C: `qboolean S_StreamGetCurrentState(char *, char *, fs_offset_t *) { return false; }`.
pub fn S_StreamGetCurrentState(_current_track: *mut c_char, _loop_track: *mut c_char, _position: *mut fs_offset_t) -> qboolean { FALSE }
/// C: `int CL_GetMaxClients() { return 0; }`.
pub fn CL_GetMaxClients() -> c_int { 0 }
/// C: `void Touch_InitConfig() {}`.
pub fn Touch_InitConfig() {}
/// C: `void CL_Disconnect() {}`.
pub fn CL_Disconnect() {}
/// C: `void CL_Shutdown() {}`.
pub fn CL_Shutdown() {}
/// C: `void R_ClearStaticEntities() {}`.
pub fn R_ClearStaticEntities() {}
/// C: `void Host_Credits() {}`.
pub fn Host_Credits() {}
/// C: `qboolean UI_CreditsActive() { return false; }`.
pub fn UI_CreditsActive() -> qboolean { FALSE }
/// C: `void GL_FreeImage(const char *) {}`.
pub fn GL_FreeImage(_name: &str) {}
/// C: `void S_StopBackgroundTrack() {}`.
pub fn S_StopBackgroundTrack() {}
/// C: `void SCR_BeginLoadingPlaque(qboolean) {}`.
pub fn SCR_BeginLoadingPlaque(_is_background: qboolean) {}
/// C: `int S_GetCurrentDynamicSounds(soundlist_t *, int) { return 0; }`.
pub fn S_GetCurrentDynamicSounds(_pout: *mut soundlist_t, _size: c_int) -> c_int { 0 }
/// C: `void S_StopAllSounds() {}`.
pub fn S_StopAllSounds() {}
/// C: `void Con_NPrintf(int, char *, ...) {}` — variadic-аргументы потеряны.
pub fn Con_NPrintf(_idx: c_int, _fmt: &str) {}
/// C: `void Con_NXPrintf(struct con_nprint_s *, char *, ...) {}` — variadic потеряны.
pub fn Con_NXPrintf(_info: *mut con_nprint_s, _fmt: &str) {}
/// C: `const byte *GL_TextureData(unsigned int) { return NULL; }`.
pub fn GL_TextureData(_texnum: c_uint) -> *const byte { std::ptr::null() }
/// C: `void SCR_CheckStartupVids() {}`.
pub fn SCR_CheckStartupVids() {}

// ---- минимальные dep-типы рендера/модели (integrator: dedup) ----

/// integrator: dedup — C: `typedef enum { mod_bad=-1, mod_brush, mod_sprite,
/// mod_alias, mod_studio } modtype_t;` (`com_model.h`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum modtype_t {
    #[default]
    mod_bad = -1,
    mod_brush = 0,
    mod_sprite = 1,
    mod_alias = 2,
    mod_studio = 3,
}

/// integrator: dedup — C: `typedef struct { float vecs[2][4]; float mipadjust;
/// texture_t *texture; int flags; } mtexinfo_t;` (`com_model.h`, только
/// используемые поля + `mipadjust`).
#[repr(C)]
#[derive(Debug, Clone, PartialEq, Default)]
pub struct mtexinfo_t {
    pub vecs: [[f32; 4]; 2],
    pub mipadjust: f32,
    pub texture: Option<texture_t>,
    pub flags: c_int,
}

/// integrator: dedup — минимальный `texture_t` (`com_model.h`): только имя
/// и размеры, нужные `SubdividePolygon_r`.
#[repr(C)]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct texture_t {
    pub name: [u8; 16],
    pub width: c_uint,
    pub height: c_uint,
}

/// integrator: dedup — `mvertex_t` (`com_model.h`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct mvertex_t {
    pub position: vec3_t,
}

/// integrator: dedup — `medge_t` (`com_model.h`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct medge_t {
    pub v: [u16; 2],
    pub cachededgeoffset: c_uint,
}

/// integrator: dedup — `glpoly_t` (`com_model.h`) в owned-виде: список `next`
/// заменён порядком в `Vec` поверхности (голова списка = `polys[0]`).
/// `verts[0]` — центр, `verts[1..]` — вершины + дубликат первой в конце.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct glpoly_t {
    pub numverts: c_int,
    pub flags: c_int,
    pub verts: Vec<[f32; VERTEXSIZE]>,
}

/// integrator: dedup — минимальный `msurface_t` (`com_model.h`): поля,
/// используемые в dedicated.c; plane/texturechain/decals и т.д. опущены.
#[derive(Debug, Clone, Default)]
pub struct msurface_t {
    pub visframe: c_int,
    pub flags: c_int,
    pub firstedge: c_int,
    pub numedges: c_int,
    pub texturemins: [i16; 2],
    pub extents: [i16; 2],
    pub light_s: c_int,
    pub light_t: c_int,
    pub polys: Vec<glpoly_t>,
    pub texinfo: Option<mtexinfo_t>,
}

/// integrator: dedup — `world_static_t` (`mod_local.h`), только поля,
/// стоящие за макросами `LM_SAMPLE_SIZE` и `BLOCK_SIZE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct world_static_t {
    pub lm_sample_size: c_int,
    pub block_size: c_int,
}
impl Default for world_static_t {
    /// Комментарий C: lm_sample_size «defaulting to 16»; block_size —
    /// `BLOCK_SIZE_DEFAULT` (128).
    fn default() -> Self {
        world_static_t { lm_sample_size: 16, block_size: BLOCK_SIZE_DEFAULT }
    }
}

/// integrator: dedup — минимальный owned `model_t` (`com_model.h`):
/// только поля, трогаемые этим файлом. `mempool` — имя пула (C: `byte*`,
/// здесь `Option<String>`, `None` после `Mem_FreePool`); `cache_data` —
/// owned-копия studio-extradata (C: `cache.data`); `cache_sprite` —
/// owned-аналог `cache.data -> msprite_t*`.
#[derive(Debug, Clone, Default)]
pub struct Model {
    pub name: String,
    pub r#type: modtype_t,
    pub numframes: c_int,
    pub mempool: Option<String>,
    pub flags: c_int,
    pub mins: vec3_t,
    pub maxs: vec3_t,
    pub radius: f32,
    pub surfedges: Vec<c_int>,
    pub edges: Vec<medge_t>,
    pub vertexes: Vec<mvertex_t>,
    pub cache_data: Vec<u8>,
    pub cache_sprite: Option<msprite_t>,
}

/// integrator: dedup — C `model_t` (полное определение в `com_model.h`).
pub type model_t = Model;

/// integrator: dedup — `msprite_t` (`com_model.h`) без `frames[1]`
/// (dedicated-вариант кадры не грузит).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct msprite_t {
    pub r#type: i16,
    pub tex_format: i16,
    pub maxwidth: c_int,
    pub maxheight: c_int,
    pub numframes: c_int,
    pub radius: c_int,
    pub facecull: c_int,
    pub synctype: c_int,
}

// ---- RadiusFromBounds (dedup, mathlib.c:502-512) ----

/// integrator: dedup — C из `mathlib.c`: `corner[i] = max(|mins[i]|, |maxs[i]|)`;
/// вернуть длину. Используется только `Mod_LoadStudioModel`.
pub fn RadiusFromBounds(mins: &vec3_t, maxs: &vec3_t) -> f32 {
    let mut corner = [0.0f32; 3];
    for i in 0..3 {
        corner[i] = if mins[i].abs() > maxs[i].abs() { mins[i].abs() } else { maxs[i].abs() };
    }
    (corner[0] * corner[0] + corner[1] * corner[1] + corner[2] * corner[2]).sqrt()
}

// ---- BoundPoly / SubdividePolygon_r / GL_SubdivideSurface (dedicated.c:309-493) ----

/// Ошибка подразбиения: C здесь вызывал fatal `Host_Error`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubdivideError {
    /// `Mod_SubdividePolygon: too many vertexes on face ( %i )\n`.
    TooManyVerts { numverts: usize },
}
impl fmt::Display for SubdivideError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SubdivideError::TooManyVerts { numverts } => {
                write!(f, "Mod_SubdividePolygon: too many vertexes on face ( {} )\n", numverts)
            }
        }
    }
}
impl std::error::Error for SubdivideError {}

/// C: `static void BoundPoly(int numverts, float *verts, vec3_t mins, vec3_t maxs)`.
/// Инициализирует mins=99999/maxs=-99999 и проходит все вершины (при
/// `numverts=0` остаются эти сентинелы — как в C).
pub fn BoundPoly(numverts: usize, verts: &[[f32; 3]], mins: &mut vec3_t, maxs: &mut vec3_t) {
    for i in 0..3 {
        mins[i] = 99999.0;
        maxs[i] = -99999.0;
    }
    for i in 0..numverts {
        for j in 0..3 {
            let v = verts[i][j];
            if v < mins[j] { mins[j] = v; }
            if v > maxs[j] { maxs[j] = v; }
        }
    }
}

/// C: `static void SubdividePolygon_r(msurface_t *warpface, int numverts,
/// float *verts)` — рекурсивное разрезание по осевым границам, кратные
/// 64, с запасом 8; на терминале — `glpoly_t` с центроидом в `verts[0]`.
/// Входной буфер обязан иметь место для wrap-вершины (`verts[numverts]`
/// пишется, если есть место; иначе последняя грань берёт `verts[0]`).
pub fn SubdividePolygon_r(
    warpface: &mut msurface_t,
    numverts: usize,
    verts: &mut [[f32; 3]],
    world: &world_static_t,
) -> Result<(), SubdivideError> {
    let mut dist = [0.0f32; SUBDIVIDE_SIZE];
    if numverts > SUBDIVIDE_SIZE - 4 {
        return Err(SubdivideError::TooManyVerts { numverts });
    }

    let (mut mins, mut maxs) = ([0.0f32; 3], [0.0f32; 3]);
    BoundPoly(numverts, verts, &mut mins, &mut maxs);

    for i in 0..3 {
        let mut m = (mins[i] + maxs[i]) * 0.5;
        m = SUBDIVIDE_SIZE as f32 * (m / SUBDIVIDE_SIZE as f32 + 0.5).floor();
        if maxs[i] - m < 8.0 { continue; }
        if m - mins[i] < 8.0 { continue; }

        // cut it
        for j in 0..numverts {
            dist[j] = verts[j][i] - m;
        }
        // wrap cases (C пишет копию verts[0] в verts[numverts])
        dist[numverts] = dist[0];
        if verts.len() > numverts && numverts > 0 {
            verts[numverts] = verts[0];
        }

        let mut front = [[0.0f32; 3]; SUBDIVIDE_SIZE];
        let mut back = [[0.0f32; 3]; SUBDIVIDE_SIZE];
        let (mut f, mut b) = (0usize, 0usize);
        for j in 0..numverts {
            let v = verts[j];
            let next = if j + 1 < numverts { verts[j + 1] } else { verts[0] };
            if dist[j] >= 0.0 {
                front[f] = v;
                f += 1;
            }
            if dist[j] <= 0.0 {
                back[b] = v;
                b += 1;
            }
            if dist[j] == 0.0 || dist[j + 1] == 0.0 {
                continue;
            }
            if (dist[j] > 0.0) != (dist[j + 1] > 0.0) {
                // clip point
                let frac = dist[j] / (dist[j] - dist[j + 1]);
                for k in 0..3 {
                    let val = v[k] + frac * (next[k] - v[k]);
                    front[f][k] = val;
                    back[b][k] = val;
                }
                f += 1;
                b += 1;
            }
        }

        SubdividePolygon_r(warpface, f, &mut front, world)?;
        SubdividePolygon_r(warpface, b, &mut back, world)?;
        return Ok(());
    }

    // add a point in the center to help keep warp valid
    let lm = world.lm_sample_size;
    let block = world.block_size;
    let turb = warpface.flags & SURF_DRAWTURB != 0;
    let tex_vecs: [[f32; 4]; 2] = warpface.texinfo.as_ref().map(|t| t.vecs).unwrap_or([[0.0; 4]; 2]);
    let (tex_w, tex_h) = warpface
        .texinfo
        .as_ref()
        .and_then(|t| t.texture.as_ref())
        .map(|t| (t.width as f32, t.height as f32))
        .unwrap_or((0.0, 0.0));

    let mut verts_p = vec![[0.0f32; VERTEXSIZE]; numverts + 2];
    let mut total = [0.0f32; 3];
    let (mut total_s, mut total_t) = (0.0f32, 0.0f32);
    let (mut total_ls, mut total_lt) = (0.0f32, 0.0f32);

    for i in 0..numverts {
        let v = verts[i];
        verts_p[i + 1][0] = v[0];
        verts_p[i + 1][1] = v[1];
        verts_p[i + 1][2] = v[2];
        for k in 0..3 { total[k] += v[k]; }

        let dot = |vecs: &[f32; 4]| v[0] * vecs[0] + v[1] * vecs[1] + v[2] * vecs[2];
        let (s, t) = if turb {
            (dot(&tex_vecs[0]), dot(&tex_vecs[1]))
        } else {
            let s = dot(&tex_vecs[0]) + tex_vecs[0][3];
            let t = dot(&tex_vecs[1]) + tex_vecs[1][3];
            (s / tex_w, t / tex_h)
        };
        verts_p[i + 1][3] = s;
        verts_p[i + 1][4] = t;
        total_s += s;
        total_t += t;

        if !turb {
            let mut s = dot(&tex_vecs[0]) + tex_vecs[0][3];
            s -= warpface.texturemins[0] as f32;
            s += (warpface.light_s * lm) as f32;
            s += (lm >> 1) as f32;
            s /= (block * lm) as f32;

            let mut t = dot(&tex_vecs[1]) + tex_vecs[1][3];
            t -= warpface.texturemins[1] as f32;
            t += (warpface.light_t * lm) as f32;
            t += (lm >> 1) as f32;
            t /= (block * lm) as f32;

            verts_p[i + 1][5] = s;
            verts_p[i + 1][6] = t;
            total_ls += s;
            total_lt += t;
        }
    }

    let verts_div = 1.0f32 / numverts as f32;
    for k in 0..3 {
        verts_p[0][k] = total[k] * verts_div;
    }
    verts_p[0][3] = total_s * verts_div;
    verts_p[0][4] = total_t * verts_div;
    if !turb {
        verts_p[0][5] = total_ls * verts_div;
        verts_p[0][6] = total_lt * verts_div;
    }

    // copy first vertex to last
    verts_p[numverts + 1] = verts_p[1];

    let poly = glpoly_t {
        numverts: (numverts + 2) as c_int,
        flags: warpface.flags,
        verts: verts_p,
    };
    // C: вставка в голову списка polys.
    warpface.polys.insert(0, poly);
    Ok(())
}

/// C: `void GL_SubdivideSurface(msurface_t *fa)` — развернуть ребра в
/// полигон по `loadmodel` и подразделить. Индексация — как в C (выход за
/// границы = паника Rust вместо UB).
pub fn GL_SubdivideSurface(
    fa: &mut msurface_t,
    loadmodel: &Model,
    world: &world_static_t,
) -> Result<(), SubdivideError> {
    let mut verts = [[0.0f32; 3]; SUBDIVIDE_SIZE];
    let mut numverts = 0usize;
    for i in 0..fa.numedges {
        let lindex = loadmodel.surfedges[(fa.firstedge + i) as usize];
        let vec = if lindex > 0 {
            loadmodel.vertexes[loadmodel.edges[lindex as usize].v[0] as usize].position
        } else {
            loadmodel.vertexes[loadmodel.edges[(-lindex) as usize].v[1] as usize].position
        };
        verts[numverts] = vec;
        numverts += 1;
    }
    SubdividePolygon_r(fa, numverts, &mut verts, world)
}

// ---- draw-заглушки (dedicated.c:495-508) ----

/// C: `int pfnDrawConsoleString(int, int, char *) { return 0; }`.
pub fn pfnDrawConsoleString(_x: c_int, _y: c_int, _string: &str) -> c_int { 0 }
/// C: `void pfnDrawSetTextColor(float, float, float) {}`.
pub fn pfnDrawSetTextColor(_r: f32, _g: f32, _b: f32) {}
/// C: `void pfnDrawConsoleStringLen(const char *, int *, int *) {}` —
/// длины НЕ пишет, как в оригинале.
pub fn pfnDrawConsoleStringLen(_p_text: &str, _length: *mut c_int, _height: *mut c_int) {}

// ---- studio-хедеры (dedicated.c:510-635) ----

/// C (`studio.h`): `studiohdr_t`, `#[repr(C)]`, 244 байта.
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct studiohdr_t {
    pub ident: c_int,
    pub version: c_int,
    pub name: [u8; 64],
    pub length: c_int,
    pub eyeposition: vec3_t,
    pub min: vec3_t,
    pub max: vec3_t,
    pub bbmin: vec3_t,
    pub bbmax: vec3_t,
    pub flags: c_int,
    pub numbones: c_int,
    pub boneindex: c_int,
    pub numbonecontrollers: c_int,
    pub bonecontrollerindex: c_int,
    pub numhitboxes: c_int,
    pub hitboxindex: c_int,
    pub numseq: c_int,
    pub seqindex: c_int,
    pub numseqgroups: c_int,
    pub seqgroupindex: c_int,
    pub numtextures: c_int,
    pub textureindex: c_int,
    pub texturedataindex: c_int,
    pub numskinref: c_int,
    pub numskinfamilies: c_int,
    pub skinindex: c_int,
    pub numbodyparts: c_int,
    pub bodypartindex: c_int,
    pub numattachments: c_int,
    pub attachmentindex: c_int,
    pub soundtable: c_int,
    pub soundindex: c_int,
    pub soundgroups: c_int,
    pub soundgroupindex: c_int,
    pub numtransitions: c_int,
    pub transitionindex: c_int,
}

impl Default for studiohdr_t {
    fn default() -> Self {
        studiohdr_t {
            ident: 0,
            version: 0,
            name: [0; 64],
            length: 0,
            eyeposition: [0.0; 3],
            min: [0.0; 3],
            max: [0.0; 3],
            bbmin: [0.0; 3],
            bbmax: [0.0; 3],
            flags: 0,
            numbones: 0,
            boneindex: 0,
            numbonecontrollers: 0,
            bonecontrollerindex: 0,
            numhitboxes: 0,
            hitboxindex: 0,
            numseq: 0,
            seqindex: 0,
            numseqgroups: 0,
            seqgroupindex: 0,
            numtextures: 0,
            textureindex: 0,
            texturedataindex: 0,
            numskinref: 0,
            numskinfamilies: 0,
            skinindex: 0,
            numbodyparts: 0,
            bodypartindex: 0,
            numattachments: 0,
            attachmentindex: 0,
            soundtable: 0,
            soundindex: 0,
            soundgroups: 0,
            soundgroupindex: 0,
            numtransitions: 0,
            transitionindex: 0,
        }
    }
}

/// C (`studio.h`): `mstudiobodyparts_t`, 76 байт.
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
pub struct mstudiobodyparts_t {
    pub name: [u8; 64],
    pub nummodels: c_int,
    pub base: c_int,
    pub modelindex: c_int,
}

impl Default for mstudiobodyparts_t {
    fn default() -> Self {
        mstudiobodyparts_t { name: [0; 64], nummodels: 0, base: 0, modelindex: 0 }
    }
}

/// C (`studio.h`): `mstudioseqdesc_t`, 176 байт.
#[repr(C)]
#[derive(Debug, Clone, PartialEq, Default)]
pub struct mstudioseqdesc_t {
    pub label: [u8; 32],
    pub fps: f32,
    pub flags: c_int,
    pub activity: c_int,
    pub actweight: c_int,
    pub numevents: c_int,
    pub eventindex: c_int,
    pub numframes: c_int,
    pub numpivots: c_int,
    pub pivotindex: c_int,
    pub motiontype: c_int,
    pub motionbone: c_int,
    pub linearmovement: vec3_t,
    pub automoveposindex: c_int,
    pub automoveangleindex: c_int,
    pub bbmin: vec3_t,
    pub bbmax: vec3_t,
    pub numblends: c_int,
    pub animindex: c_int,
    pub blendtype: [c_int; 2],
    pub blendstart: [f32; 2],
    pub blendend: [f32; 2],
    pub blendparent: c_int,
    pub seqgroup: c_int,
    pub entrynode: c_int,
    pub exitnode: c_int,
    pub nodeflags: c_int,
    pub nextseq: c_int,
}

/// Ошибка загрузки studio-заголовка.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StudioLoadError {
    /// `"%s has wrong version number (%i should be %i)\n"` из C.
    WrongVersion { model: String, version: c_int },
    /// Буфер короче нужного (в C — UB; здесь явная ошибка).
    Truncated { needed: usize, actual: usize },
}
impl fmt::Display for StudioLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StudioLoadError::WrongVersion { model, version } => {
                write!(f, "{} has wrong version number ({} should be {})\n", model, version, STUDIO_VERSION)
            }
            StudioLoadError::Truncated { needed, actual } => {
                write!(f, "studio header truncated: need {} bytes, have {}\n", needed, actual)
            }
        }
    }
}
impl std::error::Error for StudioLoadError {}

// Смещение полей studiohdr_t (из studio.h, little-endian в файле).
const STUDIO_OFF_VERSION: usize = 4;
const STUDIO_OFF_LENGTH: usize = 72;
const STUDIO_OFF_BBMIN: usize = 112;
const STUDIO_OFF_BBMAX: usize = 124;
const STUDIO_OFF_FLAGS: usize = 136;
const STUDIO_OFF_NUMBONES: usize = 140;
const STUDIO_OFF_NUMSEQ: usize = 164;
const STUDIO_OFF_SEQINDEX: usize = 168;
const STUDIO_OFF_NUMSEQGRP: usize = 172;
const STUDIO_OFF_NUMBODYPARTS: usize = 204;
const STUDIO_OFF_BODYPARTINDEX: usize = 208;
// Смещение полей mstudioseqdesc_t.
const SEQDESC_OFF_FLAGS: usize = 36;
const SEQDESC_OFF_NUMFRAMES: usize = 56;

fn le_i32(data: &[u8], off: usize) -> Option<c_int> {
    let b = data.get(off..off + 4)?;
    Some(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}
fn le_f32(data: &[u8], off: usize) -> Option<f32> {
    let b = data.get(off..off + 4)?;
    Some(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}
fn le_vec3(data: &[u8], off: usize) -> Option<vec3_t> {
    Some([le_f32(data, off)?, le_f32(data, off + 4)?, le_f32(data, off + 8)?])
}
fn set_le_i32(data: &mut [u8], off: usize, val: c_int) {
    if let Some(b) = data.get_mut(off..off + 4) {
        b.copy_from_slice(&val.to_le_bytes());
    }
}

/// C: `studiohdr_t *R_StudioLoadHeader(model_t *mod, const void *buffer)`:
/// `NULL` при пустом буфере и при `version != STUDIO_VERSION` (с
/// `MsgDev(D_ERROR, ...)`). Здесь ошибка возвращается значением; сам
/// буфер не копируется — владеет вызывающий (`Ok(())` = заголовок годен).
/// Ветка `XASH_BIG_ENDIAN` (`Mod_StudioBigEndian`) — stub: в файле
/// little-endian всегда читается через `LittleLong`-эквивалент.
pub fn R_StudioLoadHeader(model_name: &str, buffer: &[u8]) -> Result<(), StudioLoadError> {
    if buffer.is_empty() {
        return Err(StudioLoadError::Truncated { needed: 4, actual: 0 });
    }
    let version = le_i32(buffer, STUDIO_OFF_VERSION).ok_or(StudioLoadError::Truncated {
        needed: STUDIO_OFF_VERSION + 4,
        actual: buffer.len(),
    })?;
    if version != STUDIO_VERSION {
        return Err(StudioLoadError::WrongVersion { model: model_name.to_string(), version });
    }
    Ok(())
}

/// C: `static int R_StudioBodyVariations(model_t *mod)`: произведение
/// `nummodels` по всем bodypart; `0` при отсутствии extradata.
/// Здесь принимает срез данных модели напрямую (студии — `Model.cache_data`).
pub fn R_StudioBodyVariations(data: &[u8]) -> c_int {
    if data.is_empty() {
        return 0;
    }
    let numbodyparts = le_i32(data, STUDIO_OFF_NUMBODYPARTS).unwrap_or(0);
    let bodypartindex = le_i32(data, STUDIO_OFF_BODYPARTINDEX).unwrap_or(0);
    let mut count: c_int = 1;
    for i in 0..numbodyparts {
        let off = bodypartindex as usize + (i as usize) * std::mem::size_of::<mstudiobodyparts_t>();
        // nummodels — offset 64 в mstudiobodyparts_t; вне буфера в C — UB, здесь 0.
        let nummodels = le_i32(data, off + 64).unwrap_or(0);
        count *= nummodels;
    }
    count
}

/// Обёртка над [`R_StudioBodyVariations`] для `Model`.
pub fn studio_body_variations_of(model: &Model) -> c_int {
    R_StudioBodyVariations(&model.cache_data)
}

/// C: `void Mod_LoadStudioModel(model_t *mod, const void *buffer,
/// qboolean *loaded)`.
///
/// Квирки оригинала сохранены:
/// - приёмник — `loadmodel`, а не `mod` (тот нужен только для имени в
///   сообщении об ошибке);
/// - `mempool` и `type=mod_studio` выставляются ДО проверки заголовка и
///   остаются выставленными при ошибке;
/// - static-хак: 1 seqgroup/1 seq/1 bone и `numframes` ∈ {1,30} →
///   `flags |= STUDIO_STATIC` в копии seqdesc;
/// - `loaded` (если задан) сначала `false`, в конце `true`.
pub fn Mod_LoadStudioModel(
    model: &Model,
    loadmodel: &mut Model,
    buffer: &[u8],
    loaded: Option<&mut qboolean>,
) -> Result<(), StudioLoadError> {
    let mut loaded = loaded;
    if let Some(l) = loaded.as_deref_mut() {
        *l = FALSE;
    }

    loadmodel.mempool = Some(format!("^2{}^7", loadmodel.name));
    loadmodel.r#type = modtype_t::mod_studio;

    R_StudioLoadHeader(&model.name, buffer)?;

    let length = le_i32(buffer, STUDIO_OFF_LENGTH).unwrap_or(0);
    if length < 0 || (length as usize) > buffer.len() {
        return Err(StudioLoadError::Truncated { needed: length.max(0) as usize, actual: buffer.len() });
    }
    loadmodel.cache_data = buffer[..length as usize].to_vec();

    // setup bounding box (из копии кэша)
    loadmodel.mins = le_vec3(&loadmodel.cache_data, STUDIO_OFF_BBMIN).unwrap_or([0.0; 3]);
    loadmodel.maxs = le_vec3(&loadmodel.cache_data, STUDIO_OFF_BBMAX).unwrap_or([0.0; 3]);
    loadmodel.numframes = R_StudioBodyVariations(&loadmodel.cache_data);
    loadmodel.radius = RadiusFromBounds(&loadmodel.mins, &loadmodel.maxs);
    loadmodel.flags = le_i32(&loadmodel.cache_data, STUDIO_OFF_FLAGS).unwrap_or(0);

    // check for static model
    let numseqgroups = le_i32(&loadmodel.cache_data, STUDIO_OFF_NUMSEQGRP).unwrap_or(0);
    let numseq = le_i32(&loadmodel.cache_data, STUDIO_OFF_NUMSEQ).unwrap_or(0);
    let numbones = le_i32(&loadmodel.cache_data, STUDIO_OFF_NUMBONES).unwrap_or(0);
    if numseqgroups == 1 && numseq == 1 && numbones == 1 {
        let seqindex = le_i32(&loadmodel.cache_data, STUDIO_OFF_SEQINDEX).unwrap_or(0);
        let base = seqindex as usize;
        let numframes = le_i32(&loadmodel.cache_data, base + SEQDESC_OFF_NUMFRAMES).unwrap_or(0);
        // HACKHACK: MilkShape created a default animations with 30 frames
        if numframes == 1 || numframes == 30 {
            let flags = le_i32(&loadmodel.cache_data, base + SEQDESC_OFF_FLAGS).unwrap_or(0);
            set_le_i32(&mut loadmodel.cache_data, base + SEQDESC_OFF_FLAGS, flags | STUDIO_STATIC);
        }
    }

    if let Some(l) = loaded.as_deref_mut() {
        *l = TRUE;
    }
    Ok(())
}

/// C: `void Mod_UnloadStudioModel(model_t *mod)`: не-studio → выход;
/// нет данных → выход; иначе `Mem_FreePool` + `Q_memset(mod, 0, ...)`.
/// (C: `ASSERT(mod != NULL)` — здесь ссылка не бывает null.)
pub fn Mod_UnloadStudioModel(model: &mut Model) {
    if model.r#type != modtype_t::mod_studio {
        return;
    }
    if model.cache_data.is_empty() {
        return; // already freed
    }
    model.mempool = None;
    *model = Model::default();
}

// ---- sprite-хедеры (dedicated.c:637-717) ----

/// C (`sprite.h`): `dsprite_t`, 40 байт.
#[repr(C)]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct dsprite_t {
    pub ident: c_int,
    pub version: c_int,
    pub r#type: c_int,
    pub tex_format: c_int,
    pub boundingradius: c_int,
    pub bounds: [c_int; 2],
    pub numframes: c_int,
    pub facetype: c_int,
    pub synctype: c_int,
}

// Смещения полей dsprite_t.
const DSPR_OFF_IDENT: usize = 0;
const DSPR_OFF_VERSION: usize = 4;
const DSPR_OFF_TYPE: usize = 8;
const DSPR_OFF_TEXFORMAT: usize = 12;
const DSPR_OFF_BOUNDINGRADIUS: usize = 16;
const DSPR_OFF_BOUNDS: usize = 20;
const DSPR_OFF_NUMFRAMES: usize = 28;
const DSPR_OFF_FACETYPE: usize = 32;
const DSPR_OFF_SYNCTYPE: usize = 36;

/// Ошибка загрузки sprite-заголовка.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpriteLoadError {
    /// `"%s has wrong id (%x should be %x)\n"` из C (печатается сырой `pin.ident`).
    WrongId { model: String, ident: c_int },
    /// `"%s has wrong version number (%i should be %i)\n"` из C.
    WrongVersion { model: String, version: c_int },
    /// Буфер короче `dsprite_t` (в C — UB; здесь явная ошибка).
    Truncated { needed: usize, actual: usize },
}
impl fmt::Display for SpriteLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SpriteLoadError::WrongId { model, ident } => {
                write!(f, "{} has wrong id ({:x} should be {:x})\n", model, ident, IDSPRITEHEADER)
            }
            SpriteLoadError::WrongVersion { model, version } => {
                write!(f, "{} has wrong version number ({} should be {})\n", model, version, SPRITE_VERSION)
            }
            SpriteLoadError::Truncated { needed, actual } => {
                write!(f, "sprite header truncated: need {} bytes, have {}\n", needed, actual)
            }
        }
    }
}
impl std::error::Error for SpriteLoadError {}

/// C: `void Mod_LoadSpriteModel(model_t *mod, byte *buffer, qboolean *loaded,
/// uint texFlags)`.
///
/// Квирки оригинала сохранены:
/// - `mod->type = mod_sprite` выставляется ДО проверок ident/version;
/// - bounds делятся целочисленно как в C (`-bounds[0]/2` и т.д.);
/// - кадры НЕ грузятся («skip frames loading»), а в самом конце
///   `psprite->numframes = 0` — при этом `mod->numframes` остаётся
///   исходным значением из заголовка;
/// - `texFlags` в dedicated-варианте не используется.
pub fn Mod_LoadSpriteModel(
    model: &mut Model,
    buffer: &[u8],
    loaded: Option<&mut qboolean>,
    _tex_flags: c_uint,
) -> Result<(), SpriteLoadError> {
    let mut loaded = loaded;
    if let Some(l) = loaded.as_deref_mut() {
        *l = FALSE;
    }
    let hdr_size = std::mem::size_of::<dsprite_t>();
    if buffer.len() < hdr_size {
        return Err(SpriteLoadError::Truncated { needed: hdr_size, actual: buffer.len() });
    }
    let ident = le_i32(buffer, DSPR_OFF_IDENT).unwrap_or(0);
    let version = le_i32(buffer, DSPR_OFF_VERSION).unwrap_or(0);
    let pin_type = le_i32(buffer, DSPR_OFF_TYPE).unwrap_or(0);
    let tex_format = le_i32(buffer, DSPR_OFF_TEXFORMAT).unwrap_or(0);
    let boundingradius = le_i32(buffer, DSPR_OFF_BOUNDINGRADIUS).unwrap_or(0);
    let bounds0 = le_i32(buffer, DSPR_OFF_BOUNDS).unwrap_or(0);
    let bounds1 = le_i32(buffer, DSPR_OFF_BOUNDS + 4).unwrap_or(0);
    let numframes = le_i32(buffer, DSPR_OFF_NUMFRAMES).unwrap_or(0);
    let facetype = le_i32(buffer, DSPR_OFF_FACETYPE).unwrap_or(0);
    let synctype = le_i32(buffer, DSPR_OFF_SYNCTYPE).unwrap_or(0);

    model.r#type = modtype_t::mod_sprite;

    if ident != IDSPRITEHEADER {
        return Err(SpriteLoadError::WrongId { model: model.name.clone(), ident });
    }
    if version != SPRITE_VERSION {
        return Err(SpriteLoadError::WrongVersion { model: model.name.clone(), version });
    }

    model.mempool = Some(format!("^2{}^7", model.name));

    let mut psprite = msprite_t {
        r#type: pin_type as i16,
        tex_format: tex_format as i16,
        maxwidth: 0,
        maxheight: 0,
        numframes,
        radius: boundingradius,
        facecull: facetype,
        synctype,
    };

    model.numframes = numframes;
    model.mins[0] = (-bounds0 / 2) as f32;
    model.mins[1] = (-bounds0 / 2) as f32;
    model.maxs[0] = (bounds0 / 2) as f32;
    model.maxs[1] = (bounds0 / 2) as f32;
    model.mins[2] = (-bounds1 / 2) as f32;
    model.maxs[2] = (bounds1 / 2) as f32;

    // skip frames loading (C читает short numi после заголовка и бросает)

    if let Some(l) = loaded.as_deref_mut() {
        *l = TRUE;
    }
    psprite.numframes = 0;
    model.cache_sprite = Some(psprite);
    Ok(())
}

/// C: `void Mod_UnloadSpriteModel(model_t *mod)`: не-sprite → выход;
/// нет данных → выход (пул при этом НЕ освобождается, как в C); иначе
/// `Mem_FreePool` + `Q_memset`.
pub fn Mod_UnloadSpriteModel(model: &mut Model) {
    if model.r#type != modtype_t::mod_sprite {
        return;
    }
    if model.cache_sprite.is_none() {
        return; // already freed
    }
    model.mempool = None;
    *model = Model::default();
}

// ---- хвостовые заглушки (dedicated.c:719-731) ----

/// C: `imgfilter_t *R_FindTexFilter(const char *) { return NULL; }`.
pub fn R_FindTexFilter(_texname: &str) -> *mut imgfilter_t {
    std::ptr::null_mut()
}
/// C: `void CL_Crashed() {}`.
pub fn CL_Crashed() {}
/// C: `void CL_WarnLostSplitPacket(void) {}`.
pub fn CL_WarnLostSplitPacket() {}

/// Подавить предупреждение о неиспользуемых импортах на не-Linux целях —
/// `c_void` нужен сигнатурам FFI-заглушек выше через `*mut` в тестах.
#[allow(dead_code)]
type _CvoidUnused = c_void;
