//! Порт `xash3d/engine/client/cl_game.c` (4128 строк) — client-DLL взаимодействие.
//!
//! Что это за файл в оригинале: НЕ игровой `CL_CreateMove` (его реализация
//! живёт в client.dll мода; здесь только строка `"CL_CreateMove"` в таблице
//! `cdll_exports`), а движковая сторона: таблицы экспортов client.dll
//! (`cdll_exports`/`cdll_new_exports`), `gEngfuncs`/`gTriApi`/`gEfxApi`/
//! `gEventApi`/`gDemoApi`/`gNetApi`/`gVoiceApi`, HUD-отрисовка (centerprint,
//! screenfade, crosshair, loading), shake, sprite-хосты для HUD,
//! `CL_LoadProgs`/`CL_UnloadProgs` (загрузка DLL, резолв экспортов).
//!
//! Подход порта (best effort, честно):
//! - Чистая логика (математика adjust/scissor/fade/shake, парсеры
//!   TextMessage/HudSprite/CD-треков, слотирование спрайтов и usermsg,
//!   таблицы экспортов, резолв критичных экспортов, Tri*-преобразования) —
//!   РЕАЛЬНАЯ, покрыта тестами.
//! - Всё, что требует живого движка/GL/звука/FS/сети/DLL, идёт через трейты
//!   [`EngineHost`] (+ `RenderHost`/`SoundHost` ниже объединены в нём),
//!   `pmove`-трейс и `CL_CreateMove` мода — тоже через хост. Методы трейта
//!   по умолчанию — нейтральные (no-op / нули / `None` / `false`, а где
//!   логика чистая и полная — настоящая): дефолт не притворяется сделанным
//!   за живой движок, нужное переопределяет интегратор.
//! - Типы из других заголовков движка помечены `dedup` (интегратор мёржит с
//!   главными в крейтах `const.h`/`cdll_int.h`/`client.h`/`triangleapi.h`).
//! - Баги оригинала сохранены там, где они наблюдаемы, и отмечены
//!   `// BUG(original):` (см. `CL_ClearUserMessage`, `CL_ClearEdicts`,
//!   резолв экспортов через `F` в `CL_LoadProgs`, `pfnGetTrackerIDForPlayer`
//!   без проверки границ — в Rust возвращаем 0 вместо UB).

#![allow(non_camel_case_types, non_snake_case, dead_code, clippy::too_many_arguments)]

use std::collections::HashSet;

// ============================== константы ==============================
// Источник: сам cl_game.c (#define в начале файла)

/// `MAX_LINELENGTH` (cl_game.c:35)
pub const MAX_LINELENGTH: usize = 80;
/// `MAX_TEXTCHANNELS` (cl_game.c:36) — степень двойки обязательна.
pub const MAX_TEXTCHANNELS: usize = 8;
/// Формат имени канала: `TEXT_MSGNAME` (cl_game.c:37).
pub const TEXT_MSGNAME: &str = "TextMessage%i";

// Источник: client.h
/// `MAX_CDTRACKS` (client.h:39)
pub const MAX_CDTRACKS: usize = 32;
/// `MAX_IMAGES` (client.h:40) — слоты HUD-спрайтов, слот 0 не используется.
pub const MAX_IMAGES: usize = 256;
/// `MAX_REQUESTS` (client.h:42) — слоты net_requests.
pub const MAX_REQUESTS: usize = 32;

// Источник: protocol.h
pub const MAX_CLIENTS: usize = 32; // (1<<5)
pub const MAX_EVENTS: usize = 1024; // (1<<10)
pub const MAX_MODELS: usize = 2048; // (1<<11)
pub const MAX_SOUNDS: usize = 2048; // (1<<11)
pub const MAX_USER_MESSAGES: usize = 191;
pub const SVC_LASTMSG: i32 = 64; // svc_lastmsg — user messages начинаются тут
pub const PROTOCOL_VERSION: i32 = 48;

// Источник: netchan.h
pub const MULTIPLAYER_BACKUP: i32 = 128;
pub const SINGLEPLAYER_BACKUP: i32 = 16;

// Источник: common.h / world.h / const.h
pub const MAX_STATIC_ENTITIES: usize = 512;
pub const MAX_TEXTURES: i32 = 4096;
pub const MAX_EVENT_QUEUE: usize = 64;

// Источник: const.h (contents)
pub const CONTENTS_EMPTY: i32 = -1;
pub const CONTENTS_WATER: i32 = -3;
pub const CONTENTS_CURRENT_0: i32 = -9;
pub const CONTENTS_CURRENT_90: i32 = -10;
pub const CONTENTS_CURRENT_180: i32 = -11;
pub const CONTENTS_CURRENT_270: i32 = -12;
pub const CONTENTS_CURRENT_UP: i32 = -13;
pub const CONTENTS_CURRENT_DOWN: i32 = -14;

// Источник: const.h (flags / movetype / solid / dead)
pub const FL_FROZEN: u32 = 1 << 12;
pub const MOVETYPE_PUSH: i32 = 7;
pub const MOVETYPE_NOCLIP: i32 = 8;
pub const SOLID_BSP: i32 = 4;
pub const DEAD_NO: i32 = 0;
// Источник: const.h (buttons / effects, dedup) — usercmd.buttons биты.
pub const IN_ATTACK: i32 = 1 << 0;
pub const IN_ATTACK2: i32 = 1 << 11;
/// `EF_MUZZLEFLASH` (const.h:106): однокадровый ELIGHT на attachment 0
/// сущности; движок (cl_frame.c CL_AddEntity) сам гасит бит у viewent.
pub const EF_MUZZLEFLASH: i32 = 2;

// Источник: const.h (rendermode)
pub const kRenderNormal: i32 = 0;
pub const kRenderTransColor: i32 = 1;
pub const kRenderTransTexture: i32 = 2;
pub const kRenderGlow: i32 = 3;
pub const kRenderTransAlpha: i32 = 4;
pub const kRenderTransAdd: i32 = 5;
pub const kRenderWorldGlow: i32 = 6;

// Источник: const.h (`enum entitytype_t` / `ET_*`, dedup для адаптеров)
pub const ET_NORMAL: i32 = 0;
pub const ET_PLAYER: i32 = 1;
pub const ET_BEAM: i32 = 2;
pub const ET_TEMPENTITY: i32 = 3;
pub const ET_STATICENTITY: i32 = 4;

// Источник: shake.h (FFADE_*)
pub const FFADE_IN: i32 = 0x0000;
pub const FFADE_OUT: i32 = 0x0001;
pub const FFADE_MODULATE: i32 = 0x0002;
pub const FFADE_STAYOUT: i32 = 0x0004;
pub const FFADE_LONGFADE: i32 = 0x0008;

// Источник: triangleapi.h (dedup)
pub const TRI_API_VERSION: i32 = 1;
pub const TRI_FRONT: i32 = 0; // TRICULLSTYLE::TRI_FRONT
pub const TRI_NONE_CULL: i32 = 1; // TRICULLSTYLE::TRI_NONE
pub const TRI_TRIANGLES: i32 = 0;
pub const TRI_TRIANGLE_FAN: i32 = 1;
pub const TRI_QUADS: i32 = 2;
pub const TRI_POLYGON: i32 = 3;
pub const TRI_LINES: i32 = 4;
pub const TRI_TRIANGLE_STRIP: i32 = 5;
pub const TRI_QUAD_STRIP: i32 = 6;
pub const TRI_POINTS: i32 = 7;

// Источник: cdll_int.h (dedup)
pub const CLDLL_INTERFACE_VERSION: i32 = 7;
pub const SCRINFO_SCREENFLASH: i32 = 1;
pub const SCRINFO_STRETCHED: i32 = 2;
pub const EVENT_API_VERSION: i32 = 1;

// Источник: render_api.h (tex flags) (dedup)
pub const TF_NEAREST: i32 = 1 << 0;
pub const TF_NOPICMIP: i32 = 1 << 4;

// Источник: sprite.h (dedup)
pub const SPR_NORMAL: i32 = 0;
pub const SPR_ADDITIVE: i32 = 1;
pub const SPR_INDEXALPHA: i32 = 2;
pub const SPR_ALPHTEST: i32 = 3;

// Источник: pm_defs.h (dedup)
pub const PM_TRACELINE_PHYSENTSONLY: i32 = 0;
pub const PM_TRACELINE_ANYVISIBLE: i32 = 1;

// Источник: const.h (каналы/аттенюация/питч) (dedup)
pub const CHAN_AUTO: i32 = 0;
pub const CHAN_WEAPON: i32 = 1;
pub const CHAN_VOICE: i32 = 2;
pub const CHAN_ITEM: i32 = 3;
pub const CHAN_NETWORKVOICE_END: i32 = 500;
pub const ATTN_NORM: f32 = 0.8;
pub const PITCH_NORM: i32 = 100;
pub const SND_STOP_LOOPING: i32 = 1 << 10; // sound.h

// Источник: crtlib.h — CVAR_USERINFO = BIT(1) (dedup)
pub const CVAR_USERINFO: i32 = 1 << 1;

// Источник: mathlib.h
pub const ROLL: usize = 2;

// Источник: net_api.h (dedup)
pub const NETAPI_REQUEST_SERVERLIST: i32 = 0;

// Источник: client.h, enum scrstate_t (dedup)
pub const CL_LOADING: i32 = 1;
pub const CL_ACTIVE: i32 = 2;
pub const CL_PAUSED: i32 = 3;
pub const CL_CHANGELEVEL: i32 = 4;
// Источник: client.h, enum cstate_t (значения ca_*) (dedup): порядок
// ca_uninitialized, ca_disconnected, ca_connected, ca_active... — в файле
// используются только сравнения `>= ca_connected` и `== ca_active`.
pub const CA_CONNECTED: i32 = 2;
pub const CA_ACTIVE: i32 = 3;

// GL-константы, используемые TriApi и HUD-кодом (стандартные значения GL).
pub const GL_POINTS: i32 = 0x0000;
pub const GL_LINES: i32 = 0x0001;
pub const GL_TRIANGLES: i32 = 0x0004;
pub const GL_TRIANGLE_STRIP: i32 = 0x0005;
pub const GL_TRIANGLE_FAN: i32 = 0x0006;
pub const GL_QUADS: i32 = 0x0007;
pub const GL_QUAD_STRIP: i32 = 0x0008;
pub const GL_POLYGON: i32 = 0x0009;
pub const GL_BLEND: i32 = 0x0BE2;
pub const GL_ALPHA_TEST: i32 = 0x0BC0;
pub const GL_TEXTURE_ENV: i32 = 0x2300;
pub const GL_TEXTURE_ENV_MODE: i32 = 0x2200;
pub const GL_MODULATE: i32 = 0x2100;
pub const GL_SRC_ALPHA: i32 = 0x0302;
pub const GL_ONE_MINUS_SRC_ALPHA: i32 = 0x0303;
pub const GL_ONE: i32 = 1;
pub const GL_FRONT: i32 = 0x0404;
pub const GL_NONE_GL: i32 = 0;
pub const GL_FOG: i32 = 0x0B60;
pub const GL_FOG_MODE: i32 = 0x0B65;
pub const GL_FOG_START: i32 = 0x0B63;
pub const GL_FOG_END: i32 = 0x0B64;
pub const GL_FOG_COLOR: i32 = 0x0B66;
pub const GL_LINEAR: i32 = 0x2601;
pub const GL_HINT: i32 = 0x0C52;
pub const GL_FOG_HINT: i32 = 0x0C56;
pub const GL_NICEST: i32 = 0x1102;
pub const GL_GREATER: i32 = 0x0204;
pub const XASH_TEXTURE0: i32 = 0;

// ============================== типы (dedup) ==============================

/// dedup: `vec3_t` = `float[3]` (mathlib.h).
pub type vec3_t = [f32; 3];
/// dedup: `rgba_t` = `byte[4]`.
pub type rgba_t = [u8; 4];
/// dedup: `HSPRITE` (cdll_int.h) — индекс в `sprites[]`, 0 = не загружен.
pub type HSPRITE = i32;
/// dedup: `word` (pm_defs / com_model).
pub type word = u16;

/// dedup: `wrect_t` (wrect.h).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(C)]
pub struct wrect_t {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// dedup: `SCREENINFO` (cdll_int.h) — размер `iSize` важен для совместимости,
/// `charWidths[256]` приводим к `[i16;256]`.
#[derive(Debug, Clone)]
#[repr(C)]
pub struct SCREENINFO {
    pub iSize: i32,
    pub iWidth: i32,
    pub iHeight: i32,
    pub iFlags: i32,
    pub iCharHeight: i32,
    pub charWidths: [i16; 256],
}
impl Default for SCREENINFO {
    fn default() -> Self {
        SCREENINFO { iSize: 0, iWidth: 0, iHeight: 0, iFlags: 0, iCharHeight: 0, charWidths: [0; 256] }
    }
}

/// dedup: `screenfade_t` (screenfade.h).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[repr(C)]
pub struct screenfade_t {
    pub fadeSpeed: f32,
    pub fadeEnd: f32,
    pub fadeTotalEnd: f32,
    pub fadeReset: f32,
    pub fader: u8,
    pub fadeg: u8,
    pub fadeb: u8,
    pub fadealpha: u8,
    pub fadeFlags: i32,
}

/// dedup: `client_sprite_t` (cdll_int.h) — одна запись hud.txt.
#[derive(Debug, Clone, Default, PartialEq)]
#[repr(C)]
pub struct client_sprite_t {
    pub szName: String,
    pub szSprite: String,
    pub hspr: i32,
    pub iRes: i32,
    pub rc: wrect_t,
}

/// dedup: `client_textmessage_t` (cdll_int.h). В C `pName`/`pMessage` —
/// указатели (во встроенных каналах pMessage указывает в статический
/// `cl_textbuffer[ch][512]`); здесь — настоящие строки.
#[derive(Debug, Clone, Default, PartialEq)]
#[repr(C)]
pub struct client_textmessage_t {
    pub effect: i32,
    pub r1: u8, pub g1: u8, pub b1: u8, pub a1: u8,
    pub r2: u8, pub g2: u8, pub b2: u8, pub a2: u8,
    pub x: f32, pub y: f32,
    pub fadein: f32, pub fadeout: f32, pub holdtime: f32, pub fxtime: f32,
    pub pName: String,
    pub pMessage: String,
}

/// dedup: `hud_player_info_t` (cdll_int.h) — поле `m_nSteamID` в C добавлено
/// в конце и в `pfnGetPlayerInfo` не заполняется (memset в 0 на плохом пути
/// зануляет и его).
#[derive(Debug, Clone, Default, PartialEq)]
#[repr(C)]
pub struct hud_player_info_t {
    pub name: String,
    pub ping: i16,
    pub thisplayer: u8,
    pub spectator: u8,
    pub packetloss: u8,
    pub model: String,
    pub topcolor: i16,
    pub bottomcolor: i16,
    pub m_nSteamID: u64,
}

/// dedup: обрезанный `player_info_t` (com_model.h) — только поля,
/// читаемые cl_game.c.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlayerInfo {
    pub userid: i32,
    pub userinfo: String,
    pub name: String,
    pub spectator: i32,
    pub ping: i32,
    pub packet_loss: i32,
    pub model: String,
    pub topcolor: i32,
    pub bottomcolor: i32,
}

/// dedup: обрезанный `cl_entity_t` — поля, читаемые/пишущие cl_game.c,
/// плюс curstate-поля `entity_state_t` (`origin/angles/sequence/frame/…`),
/// нужные entity-рендеру (W2-B018 ENTITY RENDER). `index == 0` —
/// world/temp-энтити (важно для `CL_AddEntity`); `active == false` —
/// слот не содержит живой сущности (см. `ClGame::edict_upsert`).
///
/// Latched-поля (`prevorigin/prevangles/prevanimtime/prevframe/
/// prevsequence/prevcontroller/prevblending`) — снапшот предыдущего
/// апдейта: двигает `edict_upsert`, читают студийные/спрайтовые пути
/// при интерполяции (MOVETYPE_STEP и т.п.).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClEntity {
    pub index: i32,
    pub spectator: bool,
    pub movetype: i32,
    pub effects: i32,
    pub modelindex: i32,
    pub solid: i32,
    pub rendermode: i32,
    // --- curstate (entity_state_t) ---
    /// `entityType` (ET_NORMAL/ET_PLAYER/ET_BEAM/…; см. константы ниже).
    pub entity_type: i32,
    /// `number` — сетевой номер сущности (= индекс слота).
    pub number: i32,
    pub origin: vec3_t,
    pub angles: vec3_t,
    pub sequence: i32,
    pub frame: f32,
    pub colormap: i32,
    pub skin: i32,
    /// `scale`: 0 в C — «не задана», рендеры трактуют как 1.0 (см. адаптеры).
    pub scale: f32,
    pub eflags: u8,
    pub renderamt: i32,
    pub rendercolor: [u8; 3],
    pub renderfx: i32,
    pub animtime: f32,
    pub framerate: f32,
    pub body: i32,
    pub controller: [u8; 4],
    pub blending: [u8; 4],
    pub velocity: vec3_t,
    pub mins: vec3_t,
    pub maxs: vec3_t,
    pub aiment: i32,
    pub weaponmodel: i32,
    // --- latched ---
    pub prevorigin: vec3_t,
    pub prevangles: vec3_t,
    pub prevanimtime: f32,
    pub prevframe: f32,
    pub prevsequence: i32,
    pub prevcontroller: [u8; 4],
    pub prevblending: [u8; 4],
    pub sequencetime: f32,
    /// `true`, если слот держит живую сущность (см. `is_active`).
    pub active: bool,
    pub is_player: bool,
    pub is_viewent: bool,
    /// Игровые данные (gaitsequence) для студийного пути; None = не игрок.
    pub gaitsequence: i32,
}

/// dedup: `center_print_t` (client.h) — `message[2048]` как String с обрезкой.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CenterPrint {
    pub time: f32,
    pub y: i32,
    pub lines: i32,
    pub message: String,
    pub totalWidth: i32,
    pub totalHeight: i32,
}

/// dedup: `screen_shake_t` (client.h).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ScreenShakeState {
    pub time: f32,
    pub duration: f32,
    pub amplitude: f32,
    pub frequency: f32,
    pub next_shake: f32,
    pub offset: vec3_t,
    pub angle: f32,
    pub applied_offset: vec3_t,
    pub applied_angle: f32,
}

/// dedup: `cl_user_message_t` (client.h) без `func` (в Rust — `has_hook`,
/// номер хука ведёт хост/DLL-интегратор).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClUserMessage {
    pub name: String,
    pub number: i32,
    pub size: i32,
    pub has_hook: bool,
}

/// dedup: `net_request_t`/ `net_response_t` (client.h + net_api.h) — обрезанно:
/// адрес — `NetAdr`, callback заменён флагом `has_func`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NetRequest {
    pub context: i32,
    pub req_type: i32,
    pub remote: NetAdr,
    pub flags: i32,
    pub timesend: f64,
    pub timeout: f64,
    pub has_func: bool,
}

/// dedup: `netadr_t` (netchan.h) — минимальный.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NetAdr {
    pub kind: u8, // 0 = NA_NOT_SET
    pub addr: [u8; 4],
    pub port: u16,
}

/// dedup: `usercmd_t` (cdll_int.h / const.h) — только для сигнатуры
/// `CL_CreateMove` из таблицы экспортов (реализация — в client.dll мода).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[repr(C)]
pub struct usercmd_t {
    pub msec: i32,
    pub viewangles: vec3_t,
    pub forwardmove: f32,
    pub sidemove: f32,
    pub upmove: f32,
    pub lightlevel: u8,
    pub buttons: i32,
    pub impulse: u8,
    pub weaponselect: i32,
    pub impact_index: i32,
}

/// dedup: `pmtrace_t` (pm_defs.h) — обрезанно.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PmTrace {
    pub ent: i32,
    pub fraction: f32,
    pub endpos: vec3_t,
    pub plane_normal: vec3_t,
    pub startsolid: bool,
    pub allsolid: bool,
    pub inopen: bool,
    pub inwater: bool,
}

/// dedup: `physent_t` (pm_defs.h) — только `info` (номер сущности) и `solid`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PhysEnt {
    pub info: i32,
    pub solid: i32,
}

/// `usercmd_t` (common/usercmd.h:19-37) — зеркало для CL_CreateMove.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[repr(C)]
pub struct UsercmdFfi {
    pub lerp_msec: i16,
    pub msec: u8,
    pub _pad1: u8,
    pub viewangles: vec3_t,
    pub forwardmove: f32,
    pub sidemove: f32,
    pub upmove: f32,
    pub lightlevel: u8,
    pub buttons: u16,
    pub impulse: u8,
    pub weaponselect: u8,
    pub impact_index: i32,
    pub impact_position: vec3_t,
}

/// `movevars_t` (pm_shared/pm_movevars.h:15-50) — зеркало для pmove.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct MovevarsFfi {
    pub gravity: f32,
    pub stopspeed: f32,
    pub maxspeed: f32,
    pub spectatormaxspeed: f32,
    pub accelerate: f32,
    pub airaccelerate: f32,
    pub wateraccelerate: f32,
    pub friction: f32,
    pub edgefriction: f32,
    pub waterfriction: f32,
    pub entgravity: f32,
    pub bounce: f32,
    pub stepsize: f32,
    pub maxvelocity: f32,
    pub zmax: f32,
    pub waveheight: f32,
    pub footsteps: i32,
    pub skyname: [u8; 32],
    pub rollangle: f32,
    pub rollspeed: f32,
    pub skycolor_r: f32,
    pub skycolor_g: f32,
    pub skycolor_b: f32,
    pub skyvec_x: f32,
    pub skyvec_y: f32,
    pub skyvec_z: f32,
    pub features: i32,
    pub fog_settings: i32,
    pub wateralpha: f32,
    pub skydir_x: f32,
    pub skydir_y: f32,
    pub skydir_z: f32,
    pub skyangle: f32,
}
impl Default for MovevarsFfi {
    fn default() -> Self {
        MovevarsFfi {
            gravity: 800.0,
            stopspeed: 75.0,
            maxspeed: 270.0,
            spectatormaxspeed: 320.0,
            accelerate: 10.0,
            airaccelerate: 10.0,
            wateraccelerate: 10.0,
            friction: 4.0,
            edgefriction: 2.0,
            waterfriction: 1.0,
            entgravity: 1.0,
            bounce: 1.0,
            stepsize: 18.0,
            maxvelocity: 2000.0,
            zmax: 4096.0,
            waveheight: 0.0,
            footsteps: 1,
            skyname: [0; 32],
            rollangle: 2.0,
            rollspeed: 200.0,
            skycolor_r: 0.0,
            skycolor_g: 0.0,
            skycolor_b: 0.0,
            skyvec_x: 0.0,
            skyvec_y: 0.0,
            skyvec_z: 1.0,
            features: 0,
            fog_settings: 0,
            wateralpha: 1.0,
            skydir_x: 0.0,
            skydir_y: 0.0,
            skydir_z: 0.0,
            skyangle: 0.0,
        }
    }
}

/// `physent_t` (pm_defs.h:43-83) — зеркало для pmove массивов.
/// Раскладка: name[32](0) player(32) origin(36..48) model*(48)
/// studiomodel*(56) mins(64..76) maxs(76..88) info(88) angles(92..104)
/// solid(104) skin(108) rendermode(112) frame(116) sequence(120)
/// controller[4](124) blending[2](126) pad(128..132) movetype(132)
/// takedamage(136) blooddecal(140) team(144) classnumber(148)
/// iuser1..4(152..168) fuser1..4(168..184) vuser1(184)? — сверено с
/// хедером; размер 208 для x64 (align 8).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[repr(C)]
pub struct PhysentFfi {
    pub name: [u8; 32],
    pub player: i32,
    pub origin: vec3_t,
    pub model: *const std::ffi::c_void,
    pub studiomodel: *const std::ffi::c_void,
    pub mins: vec3_t,
    pub maxs: vec3_t,
    pub info: i32,
    pub angles: vec3_t,
    pub solid: i32,
    pub skin: i32,
    pub rendermode: i32,
    pub frame: f32,
    pub sequence: i32,
    #[allow(dead_code)]
    pub controller: [u8; 4],
    #[allow(dead_code)]
    pub blending: [u8; 2],
    #[allow(dead_code)]
    pub _pad_c: [u8; 2],
    pub movetype: i32,
    pub takedamage: i32,
    pub blooddecal: i32,
    pub team: i32,
    pub classnumber: i32,
    pub iuser1: i32,
    pub iuser2: i32,
    pub iuser3: i32,
    pub iuser4: i32,
    pub fuser1: f32,
    pub fuser2: f32,
    pub fuser3: f32,
    pub fuser4: f32,
    pub vuser1: vec3_t,
    pub vuser2: vec3_t,
    pub vuser3: vec3_t,
    pub vuser4: vec3_t,
}
pub const MAX_PHYSENTS_FFI: usize = 600;
pub const MAX_MOVEENTS_FFI: usize = 64;

/// `pmtrace_t` (pmtrace.h:27-39) — зеркало результата трейсов:
/// allsolid(0) startsolid(4) inopen(8) inwater(12) fraction(16)
/// endpos(20..32) plane{normal(32..44),dist(44)} ent(48)
/// deltavelocity(52..64) hitgroup(64) — размер 68 (align 4, без хвоста).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[repr(C)]
pub struct PmtraceFfi {
    pub allsolid: i32,
    pub startsolid: i32,
    pub inopen: i32,
    pub inwater: i32,
    pub fraction: f32,
    pub endpos: vec3_t,
    pub plane_normal: vec3_t,
    pub plane_dist: f32,
    pub ent: i32,
    pub deltavelocity: vec3_t,
    pub hitgroup: i32,
}

/// `playermove_t` (pm_defs.h:85-220) — зеркало gpMove для живого PM.
/// Поля physents/moveents/visents/touchindex — массивы фиксированного
/// размера, как в C (клиент пишет в них напрямую).
#[derive(Debug)]
#[repr(C)]
pub struct PlayermoveFfi {
    pub player_index: i32,
    pub server: i32,
    pub multiplayer: i32,
    pub time: f32,
    pub frametime: f32,
    pub forward: vec3_t,
    pub right: vec3_t,
    pub up: vec3_t,
    pub origin: vec3_t,
    pub angles: vec3_t,
    pub oldangles: vec3_t,
    pub velocity: vec3_t,
    pub movedir: vec3_t,
    pub basevelocity: vec3_t,
    pub view_ofs: vec3_t,
    pub fl_duck_time: f32,
    pub b_in_duck: i32,
    pub fl_time_step_sound: i32,
    pub i_step_left: i32,
    pub fl_fall_velocity: f32,
    pub punchangle: vec3_t,
    pub fl_swim_time: f32,
    pub fl_next_primary_attack: f32,
    pub effects: i32,
    pub flags: i32,
    pub usehull: i32,
    pub gravity: f32,
    pub friction: f32,
    pub oldbuttons: i32,
    pub waterjumptime: f32,
    pub dead: i32,
    pub deadflag: i32,
    pub spectator: i32,
    pub movetype: i32,
    pub onground: i32,
    pub waterlevel: i32,
    pub watertype: i32,
    pub oldwaterlevel: i32,
    pub sztexturename: [u8; 256],
    pub chtexturetype: u8,
    #[allow(dead_code)]
    pub _pad_tex: [u8; 3],
    pub maxspeed: f32,
    pub clientmaxspeed: f32,
    pub iuser1: i32,
    pub iuser2: i32,
    pub iuser3: i32,
    pub iuser4: i32,
    pub fuser1: f32,
    pub fuser2: f32,
    pub fuser3: f32,
    pub fuser4: f32,
    pub vuser1: vec3_t,
    pub vuser2: vec3_t,
    pub vuser3: vec3_t,
    pub vuser4: vec3_t,
    pub numphysent: i32,
    pub physents: [PhysentFfi; MAX_PHYSENTS_FFI],
    pub nummoveent: i32,
    pub moveents: [PhysentFfi; MAX_MOVEENTS_FFI],
    pub numvisent: i32,
    pub visents: [PhysentFfi; MAX_PHYSENTS_FFI],
    pub cmd: UsercmdFfi,
    pub numtouch: i32,
    pub touchindex: [PmtraceFfi; MAX_PHYSENTS_FFI],
    pub physinfo: [u8; 256],
    pub movevars: *const MovevarsFfi,
    pub player_mins: [vec3_t; 4],
    pub player_maxs: [vec3_t; 4],
    pub pm_info_value_for_key: usize,
    pub pm_particle: usize,
    pub pm_test_player_position: usize,
    pub con_nprintf: usize,
    pub con_dprintf: usize,
    pub con_printf: usize,
    pub sys_float_time: usize,
    pub pm_stuck_touch: usize,
    pub pm_point_contents: usize,
    pub pm_true_point_contents: usize,
    pub pm_hull_point_contents: usize,
    pub pm_player_trace: usize,
    pub pm_trace_line: usize,
    pub random_long: usize,
    pub random_float: usize,
    pub pm_get_model_type: usize,
    pub pm_get_model_bounds: usize,
    pub pm_hull_for_bsp: usize,
    pub pm_trace_model: usize,
    pub com_file_size: usize,
    pub com_load_file: usize,
    pub com_free_file: usize,
    pub memfgets: usize,
    pub runfuncs: i32,
    #[allow(dead_code)]
    pub _pad_runfuncs: [u8; 4],
    pub pm_play_sound: usize,
    pub pm_trace_texture: usize,
    pub pm_playback_event_full: usize,
    pub pm_player_trace_ex: usize,
    pub pm_test_player_position_ex: usize,
    pub pm_trace_line_ex: usize,
    pub pm_trace_surface: usize,
}
impl PlayermoveFfi {
    pub fn new_zeroed() -> Box<Self> {
        let mut b = Box::new_uninit();
        // SAFETY: тип plain-data, нулевая инициализация всего — валидна.
        unsafe {
            std::ptr::write_bytes(b.as_mut_ptr() as *mut u8, 0, std::mem::size_of::<Self>());
            b.assume_init()
        }
    }
}

/// dedup: `event_info_t` (world.h) — обрезанно.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EventInfo {
    pub index: i32, // word event index; -1 = пусто (CL_ResetEvent)
    pub entity_index: i32,
}

// ============================== pure helpers ==============================

/// `bound(low, num, high)` из mathlib.h: `boundmin(boundmax(num,high),low)`.
pub fn bound<T: PartialOrd + Copy>(low: T, num: T, high: T) -> T {
    let v = if num < high { num } else { high };
    if v >= low { v } else { low }
}

/// `Q_atoi` — strtol-подобный: пробелы, знак, цифры; нет цифр = 0.
pub fn q_atoi(s: &str) -> i32 {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && (b[i] == b' ' || b[i] == b'\t') { i += 1; }
    let mut neg = false;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') { neg = b[i] == b'-'; i += 1; }
    let mut v: i64 = 0;
    let mut any = false;
    while i < b.len() && b[i].is_ascii_digit() {
        v = v * 10 + (b[i] - b'0') as i64;
        any = true;
        i += 1;
    }
    if !any { return 0; }
    let v = if neg { -v } else { v };
    v.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// `Q_strncpy(dst, src, size)`: обрезка до size-1 (последний байт — NUL в C).
pub fn trunc_str(s: &str, size: usize) -> String {
    if size == 0 { return String::new(); }
    s.chars().take(size - 1).collect()
}

/// `COM_FixSlashes` (common.c): заменяет `\` на `/` в строке.
pub fn com_fix_slashes(s: &str) -> String {
    s.chars().map(|c| if c == '\\' { '/' } else { c }).collect()
}

/// `Info_ValueForKey` (infostring.c, порт 1:1 по логике): ищет пару
/// `\key\value` в строке, возвращает `""` если не найдено. Пустой ключ в C
/// совпал бы с первым пустым pkey — тут так же (первый сегмент).
pub fn info_value_for_key<'a>(s: &'a str, key: &str) -> &'a str {
    let mut rest = s;
    if let Some(r) = rest.strip_prefix('\\') { rest = r; }
    loop {
        // pkey: до '\' или '\n' или конца
        let (pkey, after) = split_info_seg(rest);
        let (value, after2) = split_info_seg(after);
        if pkey == key { return value; }
        if after2.is_empty() { return ""; }
        rest = after2;
    }
}
fn split_info_seg(s: &str) -> (&str, &str) {
    // ключевой сегмент до '\' или '\n'; остаток — после разделителя.
    // Если строка кончилась — остаток "" (в C считывается как \0 и цикл завершается).
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i] != b'\\' && bytes[i] != b'\n' { i += 1; }
    let seg = &s[..i];
    let after = if i < bytes.len() { &s[i + 1..] } else { "" };
    (seg, after)
}

/// `Info_RemoveKey` (infostring.c) — ядро: удаляет первую пару `\key\value`.
/// Возвращает false, если ключа нет или ключ содержит `\`. Ограничение
/// порта: в C значение читается до `\` (без учёта `\n` в середине) — тут то же.
pub fn info_remove_key(s: &mut String, key: &str) -> bool {
    if key.contains('\\') { return false; }
    let orig = s.clone();
    let bytes = orig.as_bytes();
    let mut pos = 0usize;
    if pos < bytes.len() && bytes[pos] == b'\\' { pos += 1; }
    let start_of_pair = pos.saturating_sub(1); // позиция возможного '\' или 0
    let mut cur = pos;
    loop {
        // pkey
        let mut i = cur;
        while i < bytes.len() && bytes[i] != b'\\' { i += 1; }
        if i >= bytes.len() { return false; }
        let pkey = &orig[cur..i];
        let mut j = i + 1;
        while j < bytes.len() && bytes[j] != b'\\' { j += 1; }
        let matched = pkey == key;
        if matched {
            // C: strcpy(start, s) где start — начало пары (с '\' если был), s — после значения
            let remove_from = if start_of_pair < cur { start_of_pair } else { cur };
            let tail = if j < bytes.len() { &orig[j..] } else { "" };
            // Если пара была не первой, перед ней остаётся разделитель '\' —
            // C копирует с позиции start, где start указывает после предыдущего
            // разделителя только для первой пары; сохраняем поведение простым
            // срезом: всё до remove_from (без завершающего '\' пары) + tail.
            let head = &orig[..remove_from];
            *s = format!("{}{}", head, tail);
            return true;
        }
        if j >= bytes.len() { return false; }
        cur = j + 1;
        let _ = start_of_pair;
    }
}

/// `Info_SetValueForStarKey` (infostring.c) — УПРОЩЁННАЯ версия ядра:
/// те же проверки (`\`, `;` в ключе, `"`), пустое значение = очистить ключ,
/// иначе `\key\value` в конец, если влезает в `maxsize`. Эвристика
/// вытеснения больших ключей (`Info_KeyImportance`) НЕ портирована (другой
/// файл) — при переполнении возвращаем false. Пометить при интеграции.
pub fn info_set_value_for_star_key(s: &mut String, key: &str, value: &str, maxsize: usize) -> bool {
    if key.contains('\\') || value.contains('\\') || key.contains(';') || key.contains('"') || value.contains('"') {
        return false;
    }
    if key.len() > 31 || value.len() > 63 { return false; } // MAX_INFO_KEY-1 / MAX_INFO_VALUE-1 (dedup, infostring.h)
    let _ = info_remove_key(s, key);
    if value.is_empty() { return true; }
    let add = format!("\\{}\\{}", key, value);
    if add.len() + s.len() > maxsize { return false; }
    s.push_str(&add);
    true
}

/// `VectorIsNull` (mathlib.h).
pub fn vector_is_null(v: vec3_t) -> bool { v == [0.0, 0.0, 0.0] }
/// `VectorAdd`.
pub fn vector_add(a: vec3_t, b: vec3_t) -> vec3_t { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
/// `VectorScale` / `VectorMA` (утилиты для shake/crosshair).
pub fn vector_scale(a: vec3_t, s: f32) -> vec3_t { [a[0] * s, a[1] * s, a[2] * s] }
pub fn vector_ma(a: vec3_t, s: f32, b: vec3_t) -> vec3_t { [a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s] }

// ============================== хост-трейты ==============================

/// Что движок обязан дать client-слое, которого нет в этом файле:
/// GL, звук, FS, модельный загрузчик, консоль, pmove-трейсы, сеть,
/// загрузчик DLL, сама client.dll мода. Методы по умолчанию нейтральны:
/// void-хуки — no-op, возвратные — нули/`None`/`false` (NULL-путь C),
/// а чистые вычисления (AngleVectors-forward, utf-ASCII, net-adr
/// compare/format/parse, no-hit pmove-трейс, граница random_float)
/// повторяют C-логику. Живой движок переопределяет нужное по-настоящему.
pub trait EngineHost {
    // --- render / GL ---
    fn draw_stretch_pic(&mut self, _x: f32, _y: f32, _w: f32, _h: f32, _s1: f32, _t1: f32, _s2: f32, _t2: f32, _tex: i32) { }
    fn set_render_mode(&mut self, _mode: i32) { }
    fn color4ub(&mut self, _r: u8, _g: u8, _b: u8, _a: u8) { }
    fn gl_enable(&mut self, _cap: i32) { }
    fn gl_disable(&mut self, _cap: i32) { }
    fn gl_blend_func(&mut self, _s: i32, _d: i32) { }
    fn gl_tex_envi_modulate(&mut self) { }
    fn gl_begin(&mut self, _mode: i32) { }
    fn gl_end(&mut self) { }
    fn gl_tex_coord2f(&mut self, _u: f32, _v: f32) { }
    fn gl_vertex3f(&mut self, _x: f32, _y: f32, _z: f32) { }
    fn gl_vertex3fv(&mut self, _v: vec3_t) { }
    fn gl_alpha_func_greater_0(&mut self) { }
    fn gl_cull(&mut self, _mode: i32) { }
    fn gl_bind_texture(&mut self, _unit: i32, _tex: i32) { }
    fn gl_get_floatv(&mut self, _pname: i32, _out: &mut [f32; 16]) { }
    fn gl_fogi(&mut self, _pname: i32, _v: i32) { }
    fn gl_fogf(&mut self, _pname: i32, _v: f32) { }
    fn gl_fogfv_color(&mut self, _c: [f32; 3]) { }
    fn gl_hint(&mut self, _t: i32, _h: i32) { }
    /// `R_GetSpriteParms(&w,&h,&numFrames,frame,model)` из gl_sprite.c.
    fn get_sprite_parms(&mut self, _hsprite: HSPRITE, _frame: i32) -> (i32, i32, i32) { (0, 0, 0) }
    fn get_sprite_texture(&mut self, _hsprite: HSPRITE, _frame: i32) -> i32 { 0 }
    /// texFormat спрайта: SPR_ALPHTEST?
    fn get_sprite_tex_format(&mut self, _hsprite: HSPRITE) -> i32 { 0 }
    fn get_texture_parms(&mut self, _tex: i32) -> (i32, i32) { (0, 0) }
    fn world_to_screen(&mut self, _w: vec3_t) -> (vec3_t, i32) { ([0.0, 0.0, 0.0], 0) }
    fn angle_vectors_forward(&mut self, _a: vec3_t) -> vec3_t { let (sp, cp) = _a[0].to_radians().sin_cos(); let (sy, cy) = _a[1].to_radians().sin_cos(); [cp * cy, cp * sy, -sp] }
    fn light_for_point(&mut self, _pos: vec3_t) -> [u8; 3] { [0, 0, 0] }
    fn box_in_pvs(&mut self, _mins: vec3_t, _maxs: vec3_t) -> i32 { 0 }
    fn con_draw_character_len(&mut self, _c: u8) -> (i32, i32) { (0, 0) }
    fn con_draw_character(&mut self, _x: i32, _y: i32, _c: u8, _col: rgba_t) -> i32 { 0 }
    fn con_draw_string(&mut self, _x: i32, _y: i32, _s: &str, _col: rgba_t) -> i32 { 0 }
    fn con_set_font(&mut self, _size: i32) { }
    fn con_restore_font(&mut self) { }
    fn pic_set(&mut self, _tex: i32, _r: i32, _g: i32, _b: i32, _a: i32) { }
    fn pic_draw_additive(&mut self, _x: i32, _y: i32, _w: i32, _h: i32, _rc: &wrect_t) { }
    fn utf_process_char(&mut self, _n: i32) -> i32 { if _n <= 0x7F { _n } else { 0 } }

    // --- sound ---
    fn register_sound(&mut self, _name: &str) -> i32 { 0 }
    fn start_sound(&mut self, _org: Option<vec3_t>, _ent: i32, _chan: i32, _hsnd: i32, _vol: f32, _attn: f32, _pitch: i32, _flags: i32) { }
    fn stop_sound(&mut self, _ent: i32, _chan: i32, _name: Option<&str>) { }
    fn get_sfx_name(&mut self, _handle: i32) -> Option<String> { None }
    fn stop_background_track(&mut self) { }
    fn start_background_track(&mut self, _file: &str, _loop_file: Option<&str>, _offset: i32) { }

    // --- FS / models ---
    fn fs_file_exists(&mut self, _name: &str) -> bool { false }
    fn fs_load_file(&mut self, _name: &str) -> Option<Vec<u8>> { None }
    fn fs_write_file(&mut self, _name: &str, _content: &str) -> bool { false }
    /// `Mod_LoadMapSprite`/`Mod_LoadSpriteModel` результат loaded.
    fn mod_load_hud_sprite(&mut self, _name: &str, _buf: &[u8], _map_sprite: bool, _tex_flags: i32) -> bool { false }
    fn mod_unload_sprite(&mut self, _hsprite: HSPRITE) { }
    fn mod_handle(&mut self, _index: i32) -> Option<i32> { None }
    /// `CL_TextMessageParse` (cl_main/textmessage, другой файл).
    fn text_message_parse(&mut self, _data: &[u8]) -> Vec<client_textmessage_t> { Vec::new() }

    // --- console / cmd / cvar / host ---
    fn cbuf_add_text(&mut self, _s: &str) { }
    fn msg_print(&mut self, _s: &str) { }
    fn con_nprintf_0(&mut self, _s: &str) { }
    fn msg_dev(&mut self, _level: i32, _s: &str) { }
    fn cvar_find_flags(&mut self, _key: &str) -> Option<i32> { None }
    fn cvar_direct_set(&mut self, _key: &str, _v: &str) { }
    fn cvar_register(&mut self, _name: &str, _def: &str, _flags: i32) { }
    fn cvar_full_set(&mut self, _name: &str, _v: &str, _flags: i32) { }
    fn cvar_userinfo(&mut self) -> String { String::new() }
    fn key_get_key(&mut self, _binding: &str) -> i32 { 0 }
    fn key_keynum_to_string(&mut self, _k: i32) -> String { String::new() }
    fn get_mouse_state(&mut self) -> (i32, i32) { (0, 0) }
    fn warp_mouse(&mut self, _x: i32, _y: i32) { }
    fn activate_mouse(&mut self, _capture: bool) { }
    fn deactivate_mouse(&mut self) { }
    /// SDL-оффсет позиции окна (не-SDL = 0); плоский вариант вместо #ifdef.
    fn window_position_offset(&mut self) -> (i32, i32) { (0, 0) }
    /// Win32 m_ignore-ветка: курсор как «центр окна».
    fn cursor_pos_if_mignore(&mut self, _m_ignore: bool) -> Option<(i32, i32)> { None }
    /// `Sys_GetParmFromCmdLine`: None=нет параметра, Some("")=параметр последний.
    fn cmdline_parm(&mut self, _parm: &str) -> Option<String> { None }
    fn random_float(&mut self, _min: f32, _max: f32) -> f32 { _min.min(_max) }

    // --- pmove / predict / events (другие файлы движка) ---
    fn true_point_contents(&mut self, _p: vec3_t) -> i32 { CONTENTS_EMPTY }
    fn pm_player_trace_ext(&mut self, _start: vec3_t, _end: vec3_t, _flags: i32, _list: TraceList, _ignore_pe: i32, _usehull: i32, _ignore_fn: bool) -> PmTrace { PmTrace { ent: -1, fraction: 1.0, endpos: _end, plane_normal: [0.0, 0.0, 0.0], startsolid: false, allsolid: false, inopen: false, inwater: false } }
    fn pm_trace_texture(&mut self, _ground: i32, _vs: vec3_t, _ve: vec3_t) -> Option<String> { None }
    fn pm_trace_surface(&mut self, _ground: i32, _vs: vec3_t, _ve: vec3_t) -> Option<i32> { None }
    fn event_index(&mut self, _name: &str) -> i32 { 0 }
    fn register_event(&mut self, _slot: usize, _name: &str) { }
    fn reset_event(&mut self, _queue_pos: usize) { }
    fn add_visible_entity(&mut self, _ent: usize, _entity_type: i32) -> bool { false }
    fn remove_efrags(&mut self, _ent: usize) { }
    fn kill_dead_beams(&mut self, _ent: usize) { }
    fn clear_all_remaps(&mut self) { }
    fn init_particles(&mut self) { }
    fn init_view_beams(&mut self) { }
    fn init_temp_ents(&mut self) { }
    fn free_temp_ents(&mut self) { }
    fn free_view_beams(&mut self) { }
    fn free_particles(&mut self) { }
    fn init_client_move(&mut self) { }
    fn init_studio_api(&mut self) { }
    fn mod_clear_user_data(&mut self) { }
    fn sequence_init(&mut self) { }
    fn mobile_init(&mut self) { }
    fn vgui_startup(&mut self, _w: i32, _h: i32) { }
    fn vgui_shutdown(&mut self) { }
    fn r_init_render_api(&mut self) -> bool { false }
    fn write_demo_user_message(&mut self, _buf: &[u8]) { }

    // --- сеть (netchan, другой файл) ---
    fn net_config(&mut self, _allow_remote: bool, _loopback: bool) { }
    fn net_is_local_address(&mut self, _a: &NetAdr) -> bool { false }
    fn net_out_of_band_print(&mut self, _a: &NetAdr, _msg: &str) { }
    fn net_adr_to_string(&mut self, _a: &NetAdr) -> String { if _a.kind == 1 { "loopback".to_string() } else if _a.kind == 3 { format!("{}.{}.{}.{}:{}", _a.addr[0], _a.addr[1], _a.addr[2], _a.addr[3], _a.port) } else { String::new() } }
    fn net_compare_adr(&mut self, _a: &NetAdr, _b: &NetAdr) -> i32 { if _a.kind != _b.kind { 0 } else if _a.kind == 1 { 1 } else if _a.kind == 3 && _a.addr == _b.addr && _a.port == _b.port { 1 } else { 0 } }
    fn net_string_to_adr(&mut self, _s: &str, _out: &mut NetAdr) -> bool { *_out = NetAdr::default(); if _s.eq_ignore_ascii_case("localhost") || _s.eq_ignore_ascii_case("loopback") { _out.kind = 1; return true; } let (host, port) = match _s.split_once(':') { Some((h, pp)) => (h, q_atoi(pp) as u16), None => (_s, 0) }; if !host.as_bytes().first().map(|b| b.is_ascii_digit()).unwrap_or(false) { return false; } let mut parts = host.split('.'); let mut addr = [0u8; 4]; for i in 0..4 { match parts.next().and_then(|x| x.parse::<u16>().ok()).filter(|v| *v <= 255) { Some(v) => addr[i] = v as u8, None => return false } } if parts.next().is_some() { return false; } _out.kind = 3; _out.addr = addr; _out.port = port; true }

    // --- datagram (для pfnServerCmdUnreliable) ---
    fn datagram_write_string_cmd(&mut self, _cmd: &str) { }

    // --- загрузчик client DLL и сама DLL мода ---
    fn load_library(&mut self, _name: &str) -> bool { false }
    fn free_library(&mut self) { }
    fn proc_exists(&mut self, _name: &str) -> bool { false }
    /// Вызов экспорта `F` (&dllFuncs): хост заполняет `present`.
    fn f_fill_exports(&mut self, _present: &mut HashSet<String>) { }
    fn dll_initialize(&mut self, _version: i32) -> bool { false }
    fn dll_shutdown(&mut self) { }
    fn dll_init(&mut self) { }
    fn dll_redraw(&mut self, _time: f32, _intermission: i32) { }
    fn dll_studio_event(&mut self, _event_tag: i32, _ent: usize) { }
    fn dll_get_user_entity(&mut self, _neg_index: i32) -> Option<usize> { None }
    /// `CL_CreateMove` — реализация в client.dll мода (в cl_game.c только
    /// строка таблицы). Сигнатура из cdll_int.h (dedup): (frametime, ucmd, active).
    fn dll_create_move(&mut self, _frametime: f32, _ucmd: &mut usercmd_t, _active: bool) { }
    fn hudtext_dispatch(&mut self, _msg_name: &str) { }
}

/// Какой список pmove-трейса выбрать (`pfnTraceLine` в оригинале).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TraceList { PhysEnts, VisEnts }

// ============================== состояние ==============================

/// Слот HUD-спрайта (`model_t sprites[MAX_IMAGES]` в clgame_static_t,
/// обрезанно до полей, нужных этому файлу).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpriteSlot {
    pub name: String,
    pub needload: i32,
    pub flags: i32, // 256 = hud sprite (CL_LoadHudSprite)
}

/// `struct crosshair_s` (cl_game.c:42-48, file-static).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CrosshairState {
    pub sprite: HSPRITE, // pCrosshair (NULL = 0)
    pub rc: wrect_t,
    pub rgba: rgba_t,
}

/// `client_draw_t ds` (client.h) — обрезанно.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DrawState {
    pub p_sprite: HSPRITE,
    pub scissor_x: i32,
    pub scissor_y: i32,
    pub scissor_width: i32,
    pub scissor_height: i32,
    pub scissor_test: bool,
    pub adjust_size: bool,
    pub cull_mode: i32,
    pub text_color: rgba_t,
    pub sprite_color: rgba_t,
    pub tri_color: rgba_t,
}

/// `cl_font_t` обрезанно (только valid/hFontTexture/fontRc для DrawCharacter).
#[derive(Debug, Clone, PartialEq)]
pub struct FontState {
    pub valid: bool,
    pub texture: i32,
    pub rects: [wrect_t; 256],
}
impl Default for FontState {
    fn default() -> Self { FontState { valid: false, texture: 0, rects: [wrect_t::default(); 256] } }
}

/// RI: fog-состояние рендера (gl_local.h, dedup-обрезка).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FogState {
    pub enabled: bool,      // RI.fogEnabled (глобальный туман уровня)
    pub custom: bool,       // RI.fogCustom
    pub color: [f32; 3],    // RI.fogColor
    pub start: f32,
    pub density: f32,
    pub end: f32,
}

/// Объединённое состояние `clgame_static_t` + нужные куски `cl`/`cls`/`host`
/// (client.h). Имена полей — как в C, где это возможно.
/// Clone не выводим (PlayermoveFfi не Clone) — ручной impl ниже.
#[derive(Debug)]
pub struct ClGame {
    // clgame_static_t (client.h)
    pub h_instance: bool,
    pub dll_funcs_present: HashSet<String>,
    pub entities_present: bool,
    pub entities: Vec<ClEntity>,
    pub static_entities_present: bool,
    pub max_entities: i32,
    pub max_remap_infos: i32,
    pub num_statics: i32,
    pub mapname: String,
    pub itemspath: String,
    pub gamefolder: String,
    pub game_version: f32,
    pub movevars_gravity: f32,
    pub cdtracks: [String; MAX_CDTRACKS],
    pub sprites: Vec<SpriteSlot>,
    pub load_sequence: i32,
    pub msg: Vec<ClUserMessage>,
    pub events_hooked: Vec<Option<String>>, // clgame.events[MAX_EVENTS] (имена)
    pub titles: Vec<client_textmessage_t>,
    pub ds: DrawState,
    pub fade: screenfade_t,
    pub shake: ScreenShakeState,
    pub center_print: CenterPrint,
    pub scr_info: SCREENINFO,
    pub net_requests: Vec<NetRequest>,
    pub viewent: usize, // индекс в entities (viewmodel)
    // pmove (playermove_t gpMove в CL_LoadProgs — file-static)
    pub pmove_usehull: i32,
    pub pmove_physents: Vec<PhysEnt>,
    pub pmove_visents: Vec<PhysEnt>,
    pub pmove_numphysent: i32,   // если 0 — берётся len(vec)? нет: как в C, поле отдельно
    pub pmove_numvisent: i32,
    pub player_mins: [vec3_t; 4],
    pub player_maxs: [vec3_t; 4],
    // cl (client.h) — подмножество
    pub mtime0: f32,
    pub lerp_frac: f32,
    pub thirdperson: bool,
    pub maxclients: i32,
    pub playernum: i32,
    pub players: Vec<PlayerInfo>,
    pub time: f32,
    pub oldtime: f32,
    pub serverinfo: String,
    pub predicted_usehull: i32,
    pub predicted_viewofs: vec3_t,
    pub frame_view_ofs: vec3_t,
    pub frame_physinfo: String,
    pub frame_maxspeed: f32,
    pub frame_deadflag: i32,
    pub frame_flags: u32,
    pub frame_latency: f32,
    pub is_predicted: bool,
    pub video_prepped: bool,
    pub sound_index: Vec<i32>,
    pub model_precache: Vec<String>,
    pub event_queue: Vec<EventInfo>,
    pub refdef_viewangles: vec3_t,
    pub cl_viewangles: vec3_t,
    pub refdef_vieworg: vec3_t,
    pub refdef_crosshairangle: vec3_t,
    pub refdef_viewentity: i32,
    pub refdef_paused: bool,
    pub refdef_intermission: i32,
    pub refdef_viewport: [i32; 4],
    // cls (client.h) — подмножество
    pub cls_state: i32,
    pub draw_changelevel: bool,
    pub demo_recording: bool,
    pub demo_playback: bool,
    pub timedemo: bool,
    pub packet_entities_count: i32,
    pub packet_loss: i32,
    pub netchan_rate: i32,
    pub netchan_connect_time: f64,
    pub netchan_remote: NetAdr,
    pub net_local: NetAdr,
    pub loading_bar_tex: (i32, i32), // (w,h) через get_texture_parms в реале
    pub loading_bar_id: i32,
    pub pause_icon: (i32, i32),
    pub pause_icon_id: i32,
    pub fill_image_id: i32,
    pub default_texture: i32,
    pub credits_font: FontState,
    // host / cvars
    pub frametime: f32,
    pub realtime: f64,
    pub window_center_x: i32,
    pub window_center_y: i32,
    pub scr_width_v: f32,
    pub scr_height_v: f32,
    pub scr_width_i: i32,
    pub scr_height_i: i32,
    pub scr_centertime: f32,
    pub scr_loading: f32,
    pub mempool_present: bool,
    pub hud_scale: f32,
    pub cl_crosshair: i32,
    pub allow_levelshots: bool,
    pub hud_utf8: bool,
    pub m_ignore: bool,
    pub con_fontsize: i32,
    pub sprite_nearest: bool,
    pub menu_scr_width: i32,
    pub menu_scr_height: i32,
    // WEAPONS/HUD (W2-B019-шов): состояние, которое в C живёт не в
    // cl_game.c (HUD — в client.dll мода, здоровье — в cl.refdef/cl.frame),
    // а в порте должно лежать рядом с viewent, иначе integratorу некуда
    // класть health/armor/ammo кадра.
    pub hud: HudState,
    /// `cl.weaponstarttime` (client.h:205): 0 = не установлен, R_DrawViewModel
    /// ставит = cl.time при первом кадре.
    pub weaponstarttime: f32,
    /// `cl.weaponseq` (client.h:206): текущая анимация оружия viewmodel.
    pub weaponseq: i32,
    /// Latched-поля viewmodel-анимации (в C — `clgame.viewent.latched`;
    /// здесь отдельным embedded-slot'ом, см. `viewent_entity`).
    pub viewent_animtime: f32,
    pub viewent_prevsequence: i32,
    pub viewent_prevanimtime: f32,
    pub viewent_sequencetime: f32,
    // WEAPON ATTACK (клиентский edge IN_ATTACK + fire seq; см. SUMMARY.md):
    // prev_buttons — buttons прошлого кадра (IN_ATTACK edge; в C движка
    // такого поля нет — edge считает client.dll мода в HUD_CreateMove-аналоге,
    // здесь edge нужен интегратору W2-B019 без живой DLL).
    pub prev_buttons: i32,
    /// true, пока зажат огонь и активна fire-анимация (release → idle ниже).
    pub weapon_attacking: bool,
    /// Idle seq, куда возвращаемся при отпускании (запомнен на press-edge;
    /// 0 = seq 0 модели, если pressEdge ещё не было).
    pub weapon_idle_seq: i32,
    /// Резолвнутый fire seq текущего оружия (press-edge); -1 = не резолвлен.
    pub weapon_fire_seq: i32,
    /// Muzzle-flash хендофф кадру: бит выставлен на press-edge (и каждый
    /// кадр зажатой атаки при auto-fire повторах client.dll — здесь только
    /// edge); интегратор/рендер гасит после ELIGHT/CL_MuzzleFlash (как C
    /// `& clgame.viewent` в CL_AddEntity) через `clear_muzzleflash()`.
    pub viewent_effects: i32,
    // file-statics из cl_game.c
    pub crosshair: CrosshairState,
    pub text_channels: [client_textmessage_t; MAX_TEXTCHANNELS],
    pub text_buffers: [String; MAX_TEXTCHANNELS],
    pub msg_auto_index: i32, // static int msgindex в CL_ParseTextMessage
    pub fog: FogState,
    // заполняется Host_Error-ветками вместо abort (см. CL_LinkUserMessage)
    pub last_host_error: Option<String>,
    pub last_warning: Option<String>,
    pub checkparm_buf: String, // static char str[64]
    // LIVE CLIENT DLL (CL_LoadProgs): проба/хендшейк настоящей
    // client*.so через w3_b081 (зеркало серверного probe_game_dll в
    // W2-B070). Таблица engfuncs живёт в Box (адрес стабилен, как
    // gpEngfuncs в C); слоты пока нейтральные стабы, живые тела —
    // следующими чанками (HUD_Init и дальше).
    pub client_dll_probe: Option<ClientDllProbe>,
    pub client_dll_initialized: bool,
    pub client_engfuncs: Option<Box<[usize; CL_ENGFUNC_WORDS]>>,
    /// Живой `render_api_t` после `HUD_GetRenderInterface`
    /// (клиент memcpy'ит свои 0x210 байта поверх наших стабов).
    pub client_render_api: Option<Box<[usize; 132]>>,
    pub client_draw_funcs: Option<Box<[u8; 1024]>>,
    pub client_render_api_ready: bool,
    // LIVE PMOVE (HUD_PlayerMoveInit/CL_CreateMove): gpMove-зеркало
    // playermove_t (pm_defs.h) в Box — клиент пишет/читает поля напрямую.
    pub client_pmove: Option<Box<PlayermoveFfi>>,
    pub client_movevars: Option<Box<MovevarsFfi>>,
    /// Зеркало предыдущего usercmd для edge-детекта в CL_CreateMove-обёртке.
    pub client_prev_usercmd_buttons: u16,
}

impl Clone for ClGame {
    fn clone(&self) -> Self {
        // PlayermoveFfi/movevars в Box — клонируем только указатели-зеркала
        // как новые нулевые (живой pmove не клонируется, как gpMove в C).
        let mut c = Self::default();
        c.h_instance = self.h_instance;
        c.dll_funcs_present = self.dll_funcs_present.clone();
        c.entities_present = self.entities_present;
        c.entities = self.entities.clone();
        c.static_entities_present = self.static_entities_present;
        c.max_entities = self.max_entities;
        c.max_remap_infos = self.max_remap_infos;
        c.num_statics = self.num_statics;
        c.mapname = self.mapname.clone();
        c.itemspath = self.itemspath.clone();
        c.gamefolder = self.gamefolder.clone();
        c.game_version = self.game_version;
        c.movevars_gravity = self.movevars_gravity;
        c.cdtracks = self.cdtracks.clone();
        c.sprites = self.sprites.clone();
        c.load_sequence = self.load_sequence;
        c.msg = self.msg.clone();
        c.events_hooked = self.events_hooked.clone();
        c.titles = self.titles.clone();
        c.ds = self.ds.clone();
        c.fade = self.fade;
        c.shake = self.shake.clone();
        c.center_print = self.center_print.clone();
        c.scr_info = self.scr_info.clone();
        c.net_requests = self.net_requests.clone();
        c.viewent = self.viewent;
        c.pmove_usehull = self.pmove_usehull;
        c.pmove_physents = self.pmove_physents.clone();
        c.pmove_visents = self.pmove_visents.clone();
        c.pmove_numphysent = self.pmove_numphysent;
        c.pmove_numvisent = self.pmove_numvisent;
        c.player_mins = self.player_mins;
        c.player_maxs = self.player_maxs;
        c.mtime0 = self.mtime0;
        c.lerp_frac = self.lerp_frac;
        c.thirdperson = self.thirdperson;
        c.maxclients = self.maxclients;
        c.playernum = self.playernum;
        c.players = self.players.clone();
        c.time = self.time;
        c.oldtime = self.oldtime;
        c.serverinfo = self.serverinfo.clone();
        c.predicted_usehull = self.predicted_usehull;
        c.predicted_viewofs = self.predicted_viewofs;
        c.frame_view_ofs = self.frame_view_ofs;
        c.frame_physinfo = self.frame_physinfo.clone();
        c.frame_maxspeed = self.frame_maxspeed;
        c.frame_deadflag = self.frame_deadflag;
        c.frame_flags = self.frame_flags;
        c.frame_latency = self.frame_latency;
        c.is_predicted = self.is_predicted;
        c.video_prepped = self.video_prepped;
        c.sound_index = self.sound_index.clone();
        c.model_precache = self.model_precache.clone();
        c.event_queue = self.event_queue.clone();
        c.refdef_viewangles = self.refdef_viewangles;
        c.cl_viewangles = self.cl_viewangles;
        c.refdef_vieworg = self.refdef_vieworg;
        c.refdef_crosshairangle = self.refdef_crosshairangle;
        c.refdef_viewentity = self.refdef_viewentity;
        c.refdef_paused = self.refdef_paused;
        c.refdef_intermission = self.refdef_intermission;
        c.refdef_viewport = self.refdef_viewport;
        c.cls_state = self.cls_state;
        c.draw_changelevel = self.draw_changelevel;
        c.demo_recording = self.demo_recording;
        c.demo_playback = self.demo_playback;
        c.timedemo = self.timedemo;
        c.packet_entities_count = self.packet_entities_count;
        c.packet_loss = self.packet_loss;
        c.netchan_rate = self.netchan_rate;
        c.netchan_connect_time = self.netchan_connect_time;
        c.netchan_remote = self.netchan_remote.clone();
        c.net_local = self.net_local.clone();
        c.loading_bar_tex = self.loading_bar_tex;
        c.loading_bar_id = self.loading_bar_id;
        c.pause_icon = self.pause_icon;
        c.fill_image_id = self.fill_image_id;
        c.default_texture = self.default_texture;
        c.credits_font = self.credits_font.clone();
        c.frametime = self.frametime;
        c.realtime = self.realtime;
        c.window_center_x = self.window_center_x;
        c.window_center_y = self.window_center_y;
        c.scr_width_v = self.scr_width_v;
        c.scr_height_v = self.scr_height_v;
        c.scr_centertime = self.scr_centertime;
        c.scr_loading = self.scr_loading;
        c.mempool_present = self.mempool_present;
        c.hud_scale = self.hud_scale;
        c.cl_crosshair = self.cl_crosshair;
        c.allow_levelshots = self.allow_levelshots;
        c.hud_utf8 = self.hud_utf8;
        c.m_ignore = self.m_ignore;
        c.con_fontsize = self.con_fontsize;
        c.sprite_nearest = self.sprite_nearest;
        c.menu_scr_width = self.menu_scr_width;
        c.menu_scr_height = self.menu_scr_height;
        c.hud = self.hud.clone();
        c.weaponstarttime = self.weaponstarttime;
        c.weaponseq = self.weaponseq;
        c.viewent_animtime = self.viewent_animtime;
        c.viewent_prevanimtime = self.viewent_prevanimtime;
        c.viewent_sequencetime = self.viewent_sequencetime;
        c.prev_buttons = self.prev_buttons;
        c.weapon_attacking = self.weapon_attacking;
        c.weapon_idle_seq = self.weapon_idle_seq;
        c.weapon_fire_seq = self.weapon_fire_seq;
        c.viewent_effects = self.viewent_effects;
        c.crosshair = self.crosshair.clone();
        c.text_channels = self.text_channels.clone();
        c.text_buffers = self.text_buffers.clone();
        c.msg_auto_index = self.msg_auto_index;
        c.fog = self.fog.clone();
        c.last_host_error = self.last_host_error.clone();
        c.last_warning = self.last_warning.clone();
        c.checkparm_buf = self.checkparm_buf.clone();
        c.client_dll_probe = self.client_dll_probe.clone();
        c.client_dll_initialized = self.client_dll_initialized;
        c.client_engfuncs = self.client_engfuncs.clone();
        c.client_render_api = self.client_render_api.clone();
        c.client_draw_funcs = self.client_draw_funcs.clone();
        c.client_render_api_ready = self.client_render_api_ready;
        if let Some(mv) = self.client_movevars.as_ref() {
            c.client_movevars = Some(Box::new(**mv));
        }
        c.client_prev_usercmd_buttons = self.client_prev_usercmd_buttons;
        c
    }
}

impl Default for ClGame {
    fn default() -> Self {
        ClGame {
            h_instance: false,
            dll_funcs_present: HashSet::new(),
            entities_present: false,
            entities: Vec::new(),
            static_entities_present: false,
            max_entities: 2,
            max_remap_infos: 0,
            num_statics: 0,
            mapname: String::new(),
            itemspath: String::new(),
            gamefolder: String::new(),
            game_version: 0.0,
            movevars_gravity: 0.0,
            cdtracks: Default::default(),
            sprites: vec![SpriteSlot::default(); MAX_IMAGES],
            load_sequence: 0,
            msg: Vec::new(),
            events_hooked: vec![None; MAX_EVENTS],
            titles: Vec::new(),
            ds: DrawState::default(),
            fade: screenfade_t::default(),
            shake: ScreenShakeState::default(),
            center_print: CenterPrint::default(),
            scr_info: SCREENINFO::default(),
            net_requests: vec![NetRequest::default(); MAX_REQUESTS],
            viewent: 0,
            pmove_usehull: 0,
            pmove_physents: Vec::new(),
            pmove_visents: Vec::new(),
            pmove_numphysent: 0,
            pmove_numvisent: 0,
            player_mins: [[0.0; 3]; 4],
            player_maxs: [[0.0; 3]; 4],
            mtime0: 0.0,
            lerp_frac: 0.0,
            thirdperson: false,
            maxclients: 0,
            playernum: 0,
            players: vec![PlayerInfo::default(); MAX_CLIENTS],
            time: 0.0,
            oldtime: 0.0,
            serverinfo: String::new(),
            predicted_usehull: 0,
            predicted_viewofs: [0.0; 3],
            frame_view_ofs: [0.0; 3],
            frame_physinfo: String::new(),
            frame_maxspeed: 0.0,
            frame_deadflag: 0,
            frame_flags: 0,
            frame_latency: 0.0,
            is_predicted: false,
            video_prepped: false,
            sound_index: vec![0; MAX_SOUNDS],
            model_precache: vec![String::new(); MAX_MODELS],
            event_queue: vec![EventInfo { index: -1, entity_index: 0 }; MAX_EVENT_QUEUE],
            refdef_viewangles: [0.0; 3],
            cl_viewangles: [0.0; 3],
            refdef_vieworg: [0.0; 3],
            refdef_crosshairangle: [0.0; 3],
            refdef_viewentity: 0,
            refdef_paused: false,
            refdef_intermission: 0,
            refdef_viewport: [0, 0, 0, 0],
            cls_state: 0,
            draw_changelevel: false,
            demo_recording: false,
            demo_playback: false,
            timedemo: false,
            packet_entities_count: 0,
            packet_loss: 0,
            netchan_rate: 0,
            netchan_connect_time: 0.0,
            netchan_remote: NetAdr::default(),
            net_local: NetAdr::default(),
            loading_bar_tex: (0, 0),
            loading_bar_id: 0,
            pause_icon: (0, 0),
            pause_icon_id: 0,
            fill_image_id: 0,
            default_texture: 0,
            credits_font: FontState::default(),
            frametime: 0.0,
            realtime: 0.0,
            window_center_x: 0,
            window_center_y: 0,
            scr_width_v: 0.0,
            scr_height_v: 0.0,
            scr_width_i: 0,
            scr_height_i: 0,
            scr_centertime: 0.0,
            scr_loading: 0.0,
            mempool_present: false,
            hud_scale: 0.0,
            cl_crosshair: 0,
            allow_levelshots: false,
            hud_utf8: false,
            m_ignore: false,
            con_fontsize: 0,
            sprite_nearest: false,
            menu_scr_width: 0,
            menu_scr_height: 0,
            hud: HudState::default(),
            weaponstarttime: 0.0,
            weaponseq: 0,
            viewent_animtime: 0.0,
            viewent_prevsequence: 0,
            viewent_prevanimtime: 0.0,
            viewent_sequencetime: 0.0,
            prev_buttons: 0,
            weapon_attacking: false,
            weapon_idle_seq: 0,
            weapon_fire_seq: -1,
            viewent_effects: 0,
            crosshair: CrosshairState::default(),
            text_channels: Default::default(),
            text_buffers: Default::default(),
            msg_auto_index: 0,
            fog: FogState::default(),
            last_host_error: None,
            last_warning: None,
            checkparm_buf: String::new(),
            client_dll_probe: None,
            client_dll_initialized: false,
            client_engfuncs: None,
            client_render_api: None,
            client_draw_funcs: None,
            client_render_api_ready: false,
            client_pmove: None,
            client_movevars: None,
            client_prev_usercmd_buttons: 0,
        }
    }
}

impl ClGame {
    pub fn new() -> Self { Self::default() }

    fn host_error(&mut self, msg: String) -> String {
        self.last_host_error = Some(msg.clone());
        msg
    }

    // ---------- CL_GetEntityByIndex / CL_GetServerTime / ... (cl_game.c:117-183) ----------

    /// `CL_EDICT_NUM(index)` — энтити по номеру (указатель в C).
    fn edict_num(&self, index: i32) -> Option<usize> {
        if index < 0 { return None; }
        let i = index as usize;
        if i < self.entities.len() { Some(i) } else { None }
    }

    /// CL_GetEntityByIndex (117): нет entities → None; 0 → world (index 0);
    /// <0 → dllFuncs.pfnGetUserEntity(-index); >=maxEntities → None.
    pub fn CL_GetEntityByIndex(&mut self, host: &mut dyn EngineHost, index: i32) -> Option<usize> {
        if !self.entities_present { return None; }
        if index == 0 { return Some(0); }
        if index < 0 { return host.dll_get_user_entity(-index); }
        if index >= self.max_entities { return None; }
        self.edict_num(index)
    }

    /// CL_GetServerTime (141): `cl.mtime[0]` без клампов.
    pub fn CL_GetServerTime(&self) -> f32 { self.mtime0 }
    /// CL_GetLerpFrac (153).
    pub fn CL_GetLerpFrac(&self) -> f32 { self.lerp_frac }
    /// CL_IsThirdPerson (165).
    pub fn CL_IsThirdPerson(&self) -> bool { self.thirdperson }
    /// CL_GetPlayerInfo (177): вне [0,maxclients) → None, иначе players[i].
    pub fn CL_GetPlayerInfo(&self, player_index: i32) -> Option<&PlayerInfo> {
        if player_index < 0 || player_index >= self.maxclients { return None; }
        self.players.get(player_index as usize)
    }
    /// CL_GetLocalPlayer (796): `CL_EDICT_NUM(cl.playernum + 1)`.
    pub fn CL_GetLocalPlayer(&self) -> Option<usize> { self.edict_num(self.playernum + 1) }
    /// CL_GetMaxClients (813).
    pub fn CL_GetMaxClients(&self) -> i32 { self.maxclients }
    /// CL_GetClientTime (1986, pfnGetClientTime): `cl.time`.
    pub fn pfnGetClientTime(&self) -> f32 { self.time }
    /// pfnGetClientOldTime (2721).
    pub fn pfnGetClientOldTime(&self) -> f32 { self.oldtime }
    /// pfnGetGravity (2732).
    pub fn pfnGetGravity(&self) -> f32 { self.movevars_gravity }
    /// pfnGetClientMaxspeed (1915).
    pub fn pfnGetClientMaxspeed(&self) -> f32 { self.frame_maxspeed }
    /// pfnGetViewModel (1975): `&clgame.viewent`.
    pub fn pfnGetViewModel(&self) -> usize { self.viewent }
    /// pfnIsLocal (2254).
    pub fn pfnIsLocal(&self, playernum: i32) -> bool { playernum == self.playernum }
    /// pfnLocalPlayerDucking (2267): `predicted.usehull == 1`.
    pub fn pfnLocalPlayerDucking(&self) -> bool { self.predicted_usehull == 1 }
    /// pfnIsSpectateOnly (2071).
    pub fn pfnIsSpectateOnly(&self) -> bool {
        match self.CL_GetLocalPlayer() {
            Some(i) => self.entities.get(i).map(|e| e.spectator).unwrap_or(false),
            None => false,
        }
    }
    /// pfnIsNoClipping (1960).
    pub fn pfnIsNoClipping(&self) -> bool {
        match self.CL_GetLocalPlayer() {
            Some(i) => self.entities.get(i).map(|e| e.movetype == MOVETYPE_NOCLIP).unwrap_or(false),
            None => false,
        }
    }
    /// pfnLocalPlayerViewheight (2278): predicted → predicted.viewofs,
    /// иначе frame.client.view_ofs; NULL-указатель = no-op (None).
    pub fn pfnLocalPlayerViewheight(&self) -> Option<vec3_t> {
        if self.is_predicted { Some(self.predicted_viewofs) } else { Some(self.frame_view_ofs) }
    }
    /// pfnLocalPlayerBounds (2294): hull в [0,4) → (mins,maxs) из pmove.
    pub fn pfnLocalPlayerBounds(&self, hull: i32) -> Option<(vec3_t, vec3_t)> {
        if hull >= 0 && hull < 4 {
            Some((self.player_mins[hull as usize], self.player_maxs[hull as usize]))
        } else { None }
    }
    /// pfnGetViewAngles (1869) / pfnSetViewAngles (1881): NULL = no-op.
    pub fn pfnGetViewAngles(&self) -> vec3_t { self.cl_viewangles }
    pub fn pfnSetViewAngles(&mut self, angles: Option<vec3_t>) {
        if let Some(a) = angles { self.cl_viewangles = a; }
    }
    /// pfnPhysInfo_ValueForKey (1892) / pfnServerInfo_ValueForKey (1903):
    /// делегируют `Info_ValueForKey` (порт выше).
    pub fn pfnPhysInfo_ValueForKey(&self, key: &str) -> &str {
        info_value_for_key(&self.frame_physinfo, key)
    }
    pub fn pfnServerInfo_ValueForKey(&self, key: &str) -> &str {
        info_value_for_key(&self.serverinfo, key)
    }
    /// LocalPlayerInfo_ValueForKey (2789) — нужен host (Cvar_Userinfo()).
    pub fn LocalPlayerInfo_ValueForKey(&self, host: &mut dyn EngineHost, key: &str) -> String {
        let ui = host.cvar_userinfo();
        info_value_for_key(&ui, key).to_string()
    }
    /// pfnGetAppID (2959): Half-Life AppID = 70.
    pub fn pfnGetAppID(&self) -> i32 { 70 }
    /// Demo_IsRecording/IsPlayingback/IsTimeDemo (3349-3374).
    pub fn Demo_IsRecording(&self) -> bool { self.demo_recording }
    pub fn Demo_IsPlayingback(&self) -> bool { self.demo_playback }
    pub fn Demo_IsTimeDemo(&self) -> bool { self.timedemo }
    /// Demo_WriteBuffer (3382) — хост пишет в демку.
    pub fn Demo_WriteBuffer(&self, host: &mut dyn EngineHost, buf: &[u8]) {
        host.write_demo_user_message(buf);
    }
    /// pfnGetScreenFade (2496) / pfnSetScreenFade (2507): NULL = no-op.
    pub fn pfnGetScreenFade(&self) -> screenfade_t { self.fade }
    pub fn pfnSetScreenFade(&mut self, fade: Option<screenfade_t>) {
        if let Some(f) = fade { self.fade = f; }
    }
}

// ============================== impl: playlist / adjust / HUD ==============================

/// Стандартный плейлист из `CL_CreatePlaylist` (cl_game.c:200-228), 28 строк.
pub const DEFAULT_CDAUDIO_PLAYLIST: &[&str] = &[
    "blank", "Half-Life01.mp3", "Prospero01.mp3", "Half-Life12.mp3", "Half-Life07.mp3",
    "Half-Life10.mp3", "Suspense01.mp3", "Suspense03.mp3", "Half-Life09.mp3", "Half-Life02.mp3",
    "Half-Life13.mp3", "Half-Life04.mp3", "Half-Life15.mp3", "Half-Life14.mp3", "Half-Life16.mp3",
    "Suspense02.mp3", "Half-Life03.mp3", "Half-Life08.mp3", "Prospero02.mp3", "Half-Life05.mp3",
    "Prospero04.mp3", "Half-Life11.mp3", "Half-Life06.mp3", "Prospero03.mp3", "Half-Life17.mp3",
    "Prospero05.mp3", "Suspense05.mp3", "Suspense07.mp3",
];

/// Чистая часть `CL_InitCDAudio`: токены → треки. `"blank"` (без регистра)
/// становится пустой строкой. Останавливается с флагом overflow, когда
/// счётчик после записи превышает `MAX_CDTRACKS-1` (как в C: запись
/// 32-го трека уже печатает warn и break).
pub fn parse_cdtracks_tokens<'a, I: Iterator<Item = &'a str>>(tokens: I) -> (Vec<String>, bool) {
    let mut out: Vec<String> = Vec::new();
    let mut c: i32 = 0;
    for token in tokens {
        let t = if token.eq_ignore_ascii_case("blank") { "" } else { token };
        if (c as usize) < MAX_CDTRACKS {
            out.push(t.to_string());
        }
        c += 1;
        if c > MAX_CDTRACKS as i32 - 1 {
            return (out, true);
        }
    }
    (out, false)
}

/// Чистая часть `CL_PointContents`/`pfnPointContents`: токи CURRENT → WATER.
pub fn map_current_to_water(cont: i32) -> i32 {
    if cont <= CONTENTS_CURRENT_0 && cont >= CONTENTS_CURRENT_DOWN {
        CONTENTS_WATER
    } else {
        cont
    }
}

impl ClGame {
    /// CL_CreatePlaylist (192): пишет стандартный плейлист; FS_Open fail = no-op.
    pub fn CL_CreatePlaylist(&self, host: &mut dyn EngineHost, filename: &str) {
        let mut content = String::new();
        for l in DEFAULT_CDAUDIO_PLAYLIST { content.push_str(l); content.push('\n'); }
        let _ = host.fs_write_file(filename, &content);
    }

    /// CL_InitCDAudio (238): нет файла → создать дефолтный; парсинг токенов.
    /// Возвращает true, если был warn о переполнении (>31 трека).
    pub fn CL_InitCDAudio(&mut self, host: &mut dyn EngineHost, filename: &str) -> bool {
        if !host.fs_file_exists(filename) {
            self.CL_CreatePlaylist(host, filename);
        }
        let data = match host.fs_load_file(filename) { Some(d) => d, None => return false };
        let text = String::from_utf8_lossy(&data);
        // COM_ParseFile: пробельные токены (кавычки/комментарии не моделируем — dedup).
        let (tracks, overflow) = parse_cdtracks_tokens(text.split_whitespace());
        for (i, t) in tracks.iter().enumerate() {
            if i < MAX_CDTRACKS { self.cdtracks[i] = t.clone(); }
        }
        if overflow {
            self.last_warning = Some(format!(
                "CD_Init: too many tracks {} in {} (only {} allowed)", MAX_CDTRACKS, filename, MAX_CDTRACKS));
        }
        overflow
    }

    /// CL_PointContents (278) против хостового CL_TruePointContents.
    pub fn CL_PointContents(&self, host: &mut dyn EngineHost, p: vec3_t) -> i32 {
        map_current_to_water(host.true_point_contents(p))
    }
    /// pfnPointContents (2083): дополнительно truecontents наружу (None = NULL).
    pub fn pfnPointContents(&self, host: &mut dyn EngineHost, p: vec3_t) -> (i32, i32) {
        let truecont = host.true_point_contents(p);
        (map_current_to_water(truecont), truecont)
    }

    // ---------- CL_AdjustXPos / CL_AdjustYPos (306/340) ----------
    fn x_scale(&self) -> f32 { self.scr_width_v / self.scr_info.iWidth as f32 }
    fn y_scale(&self) -> f32 { self.scr_height_v / self.scr_info.iHeight as f32 }

    pub fn CL_AdjustXPos(&self, x: f32, width: i32, total_width: i32) -> i32 {
        let scale = self.x_scale();
        let iw = self.scr_info.iWidth;
        let x_pos: i32 = if x == -1.0 {
            ((iw - width) as f32 * 0.5) as i32
        } else if x < 0.0 {
            ((1.0 + x) * iw as f32) as i32 - total_width
        } else {
            (x * iw as f32) as i32
        };
        let x_pos = if x_pos + width > iw { iw - width } else if x_pos < 0 { 0 } else { x_pos };
        (x_pos as f32 * scale) as i32
    }

    pub fn CL_AdjustYPos(&self, y: f32, height: i32) -> i32 {
        let scale = self.y_scale();
        let ih = self.scr_info.iHeight;
        let y_pos: i32 = if y == -1.0 {
            ((ih - height) as f32 * 0.5) as i32
        } else if y < 0.0 {
            ((1.0 + y) * ih as f32) as i32 - height
        } else {
            (y * ih as f32) as i32
        };
        let y_pos = if y_pos + height > ih { ih - height } else if y_pos < 0 { 0 } else { y_pos };
        (y_pos as f32 * scale) as i32
    }

    /// SPR_DrawGeneric с рендером через хост.
    pub fn SPR_DrawGeneric(&mut self, host: &mut dyn EngineHost, frame: i32,
                           mut x: f32, mut y: f32, width_in: f32, height_in: f32, prc: Option<&wrect_t>) {
        let (mut width, mut height, mut s1, mut t1, mut s2, mut t2) =
            if width_in == -1.0 && height_in == -1.0 {
                let (w, h, _) = host.get_sprite_parms(self.ds.p_sprite, frame);
                Self::spr_draw_generic_quad(width_in, height_in, prc, w, h)
            } else {
                Self::spr_draw_generic_quad(width_in, height_in, prc, 0, 0)
            };
        if self.ds.scissor_test && !Self::spr_scissor(&self.ds.clone(), &mut x, &mut y, &mut width, &mut height, &mut s1, &mut t1, &mut s2, &mut t2) {
            return;
        }
        self.SPR_AdjustSize(Some(&mut x), Some(&mut y), Some(&mut width), Some(&mut height));
        let texnum = host.get_sprite_texture(self.ds.p_sprite, frame);
        let c = self.ds.sprite_color;
        host.color4ub(c[0], c[1], c[2], c[3]);
        host.draw_stretch_pic(x, y, width, height, s1, t1, s2, t2, texnum);
    }
}

// ============ ENTITY RENDER: активный список сущностей ============

impl ClEntity {
    /// Живая сущность для рендера: слот помечен active и у него есть
    /// модель (modelindex > 0). Мир (index 0, modelindex 1 после
    /// CL_ClearWorld) сюда не попадает — его рисует brush-путь;
    /// spot-check `active && modelindex > 0 && index != 0` — у
    /// `ClGame::active_render_entities`.
    pub fn is_active(&self) -> bool { self.active && self.modelindex > 0 }
}

impl ClGame {
    /// Гарантировать размер `entities` под слот `n` (C: realloc/packet-
    /// entities при CL_InitEdicts; здесь — ленивое расширение, значения
    /// по умолчанию; max_entities не трогаем — его ставит CL_InitEdicts).
    fn ensure_entities_slot(&mut self, n: usize) {
        if self.entities.len() <= n {
            self.entities.resize_with(n + 1, ClEntity::default);
            if !self.entities_present { self.entities_present = true; }
        }
    }

    /// ENTITY RENDER (минимальный реальный `CL_AddEntity`-эквивалент):
    /// upsert сущности по `ent.number` — предыдущие curstate-поля
    /// сдвигаются в latched, новый стейт кладётся curstate'ом. Доспека C:
    /// `CL_AddEntity` (cl_game.c:2437): NULL → false; temp (index==0) →
    /// `effects = 0`; иначе `CL_AddVisibleEntity` принимает/отклоняет по
    /// frustum/PVS — vis-гейт здесь сознательно пропущен (его делает
    /// интегратор через `is_active`/рендер-хуки; звать `CL_AddVisibleEntity`
    /// из `EngineHost::add_visible_entity` можно снаружи, если надо).
    ///
    /// Возвращает `Some(slot)`, если сущность принята (slot == number),
    /// `None` при отказе (number < 0 — dll user entity, слотового пути
    /// нет; для temp-пути см. `edict_push`). `entity_type` принимается
    /// всегда: ET_BEAM/TEMPENTITY интегратор отсекает по
    /// `active_render_entities`/своим фильтрам — список должен быть
    /// полным источником правды, не фильтруем тип здесь.
    pub fn edict_upsert(&mut self, mut ent: ClEntity) -> Option<usize> {
        if ent.number < 0 {
            // C: negative number — dll user entity; слотового пути нет.
            return None;
        }
        let slot = ent.number as usize;
        // temp-мир (index==0): C очищает effects у всех temp-энтити.
        if ent.index == 0 { ent.effects = 0; }
        self.ensure_entities_slot(slot);
        let prev = {
            let cur = &self.entities[slot];
            if cur.active {
                (cur.origin, cur.angles, cur.animtime, cur.frame,
                 cur.sequence, cur.controller, cur.blending)
            } else {
                (ent.origin, ent.angles, ent.animtime, ent.frame,
                 ent.sequence, ent.controller, ent.blending)
            }
        };
        let cur = &mut self.entities[slot];
        *cur = ent;
        cur.prevorigin = prev.0;
        cur.prevangles = prev.1;
        cur.prevanimtime = prev.2;
        cur.prevframe = prev.3;
        cur.prevsequence = prev.4;
        cur.prevcontroller = prev.5;
        cur.prevblending = prev.6;
        cur.sequencetime = cur.animtime;
        cur.active = true;
        if cur.index == 0 && slot != 0 { cur.index = slot as i32; }
        if cur.number == 0 { cur.number = slot as i32; }
        Some(slot)
    }

    /// Добавить temp/позиционную сущность (number<0 в сети или вызывающий
    /// не знает номера): append в конец списка, возврат слота. prev-поля
    /// инициализируются из самого стейта (без рывка интерполяции).
    pub fn edict_push(&mut self, mut ent: ClEntity) -> usize {
        if ent.index == 0 { ent.effects = 0; }
        ent.prevorigin = ent.origin;
        ent.prevangles = ent.angles;
        ent.prevanimtime = ent.animtime;
        ent.prevframe = ent.frame;
        ent.prevsequence = ent.sequence;
        ent.prevcontroller = ent.controller;
        ent.prevblending = ent.blending;
        ent.sequencetime = ent.animtime;
        ent.active = true;
        let slot = self.entities.len();
        if ent.number < 0 { ent.number = slot as i32; }
        // index==0 (temp) НЕ трогаем: C держит temp-энтити с index 0,
        // active_render_entities их отсекает именно по этому.
        self.entities.push(ent);
        if !self.entities_present && !self.entities.is_empty() { self.entities_present = true; }
        slot
    }

    /// Удалить сущность: слот помечается inactive и зануляется
    /// (как CL_FreeEntity + memset в C; host-хуки remove_efrags/
    /// kill_dead_beams звать снаружи до/после — список это не делает).
    pub fn edict_remove(&mut self, number: i32) -> bool {
        if number < 0 { return false; }
        let slot = number as usize;
        match self.entities.get_mut(slot) {
            Some(e) => { *e = ClEntity::default(); true }
            None => false,
        }
    }

    /// Удаление по слоту (для push-пути, где number мог не совпадать).
    pub fn edict_remove_slot(&mut self, slot: usize) -> bool {
        match self.entities.get_mut(slot) {
            Some(e) => { *e = ClEntity::default(); true }
            None => false,
        }
    }

    /// Активные сущности для рендера: active && modelindex>0 && index!=0,
    /// в порядке слотов (= номер сущности). Возвращает ссылки в
    /// `Vec<&ClEntity>` — адаптеры (`to_entity_lite` /
    /// `to_sprite_entity_state`) строит вызывающий уже на стороне рендера.
    pub fn active_render_entities(&self) -> Vec<&ClEntity> {
        self.entities
            .iter()
            .filter(|e| e.is_active() && e.index != 0)
            .collect()
    }

    /// Жив ли слот (после remove/CL_FreeEdicts — false).
    pub fn edict_is_alive(&self, number: i32) -> bool {
        if number < 0 { return false; }
        self.entities.get(number as usize).map(|e| e.is_active()).unwrap_or(false)
    }

    /// Снимок сущности по номеру (клон) — для адаптеров рендера.
    pub fn edict_snapshot(&self, number: i32) -> Option<ClEntity> {
        if number < 0 { return None; }
        self.entities.get(number as usize).cloned()
    }

    /// CL_CenterPrint (375). Y-скейл в C захардкожен в 1.
    pub fn CL_CenterPrint(&mut self, text: &str, y: f32) {
        self.center_print.lines = 1;
        self.center_print.totalWidth = 0;
        self.center_print.time = self.mtime0;
        self.center_print.message = trunc_str(text, 2048);
        let msg = self.center_print.message.clone();
        let mut width: i32 = 0;
        for &b in msg.as_bytes() {
            if b == b'\n' {
                self.center_print.lines += 1;
                if width > self.center_print.totalWidth { self.center_print.totalWidth = width; }
                width = 0;
            } else {
                // BUG(original): последняя строка после цикла в totalWidth не складывается.
                width += self.scr_info.charWidths[b as usize] as i32; // yscale == 1
            }
        }
        self.center_print.totalHeight = self.center_print.lines * self.scr_info.iCharHeight;
        let th = self.center_print.totalHeight;
        self.center_print.y = self.CL_AdjustYPos(y, th);
    }

    /// pfnCenterPrint (1806): пустая строка = no-op, иначе y=0.25.
    pub fn pfnCenterPrint(&mut self, string: &str) {
        if string.is_empty() { return; }
        self.CL_CenterPrint(string, 0.25);
    }

    // ---------- SPR_AdjustSize / TextAdjustSize / PicAdjustSize (414/438/463) ----------
    /// SPR_AdjustSize: всегда масштабирует (ASSERT(x||y||w||h) в C — в Rust
    /// все-None просто ничего не делает).
    pub fn SPR_AdjustSize(&self, x: Option<&mut f32>, y: Option<&mut f32>, w: Option<&mut f32>, h: Option<&mut f32>) {
        let xs = self.x_scale();
        let ys = self.y_scale();
        if let Some(v) = x { *v *= xs; }
        if let Some(v) = y { *v *= ys; }
        if let Some(v) = w { *v *= xs; }
        if let Some(v) = h { *v *= ys; }
    }
    /// TextAdjustSize: гейт `ds.adjust_size`.
    pub fn TextAdjustSize(&self, x: Option<&mut i32>, y: Option<&mut i32>, w: Option<&mut i32>, h: Option<&mut i32>) {
        if !self.ds.adjust_size { return; }
        let xs = self.x_scale();
        let ys = self.y_scale();
        if let Some(v) = x { *v = (*v as f32 * xs) as i32; }
        if let Some(v) = y { *v = (*v as f32 * ys) as i32; }
        if let Some(v) = w { *v = (*v as f32 * xs) as i32; }
        if let Some(v) = h { *v = (*v as f32 * ys) as i32; }
    }
    /// PicAdjustSize: гейт adjust_size + «все None = return» (в C раньше скейла).
    pub fn PicAdjustSize(&self, x: Option<&mut f32>, y: Option<&mut f32>, w: Option<&mut f32>, h: Option<&mut f32>) {
        if !self.ds.adjust_size { return; }
        if x.is_none() && y.is_none() && w.is_none() && h.is_none() { return; }
        self.SPR_AdjustSize(x, y, w, h);
    }

    // ---------- SPR_Scissor (480) ----------
    /// SPR_Scissor: клиппит (x,y,w,h,u0,v0,u1,v1) к scissor-прямоугольнику ds.
    /// BUG(original): проверка `(width == 0)` в C сравнивает УКАЗАТЕЛЬ с NULL —
    /// мертва; нулевая ширина даст inf/nan в dudx. Здесь та же мёртвая логика
    /// (нет проверки значения), вызывающие обязаны не передавать 0.
    pub fn spr_scissor(ds: &DrawState, x: &mut f32, y: &mut f32, width: &mut f32, height: &mut f32,
                       u0: &mut f32, v0: &mut f32, u1: &mut f32, v1: &mut f32) -> bool {
        if *x + *width <= ds.scissor_x as f32 { return false; }
        if *x >= (ds.scissor_x + ds.scissor_width) as f32 { return false; }
        if *y + *height <= ds.scissor_y as f32 { return false; }
        if *y >= (ds.scissor_y + ds.scissor_height) as f32 { return false; }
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

    /// SPR_DrawGeneric (536): rc-нормализация + UV — чистая часть.
    /// Возвращает (width, height, s1, t1, s2, t2). `sprite_w/h` — из
    /// `R_GetSpriteParms` (нужны только при width==-1 && height==-1).
    pub fn spr_draw_generic_quad(width_in: f32, height_in: f32, prc: Option<&wrect_t>,
                                 sprite_w: i32, sprite_h: i32) -> (f32, f32, f32, f32, f32, f32) {
        let (mut width, mut height) = (width_in, height_in);
        if width == -1.0 && height == -1.0 {
            width = sprite_w as f32;
            height = sprite_h as f32;
        }
        let (s1, t1, s2, t2);
        if let Some(prc) = prc {
            let mut rc = *prc;
            // «some stupid modmakers set wrong rectangles in hud.txt»
            if rc.left <= 0 || rc.left as f32 >= width { rc.left = 0; }
            if rc.top <= 0 || rc.top as f32 >= height { rc.top = 0; }
            if rc.right <= 0 || rc.right as f32 > width { rc.right = width as i32; }
            if rc.bottom <= 0 || rc.bottom as f32 > height { rc.bottom = height as i32; }
            s1 = rc.left as f32 / width;
            t1 = rc.top as f32 / height;
            s2 = rc.right as f32 / width;
            t2 = rc.bottom as f32 / height;
            width = (rc.right - rc.left) as f32;
            height = (rc.bottom - rc.top) as f32;
        } else {
            s1 = 0.0; t1 = 0.0; s2 = 1.0; t2 = 1.0;
        }
        (width, height, s1, t1, s2, t2)
    }

}

// ============================== impl: HUD-состояния ==============================

/// Результат вычисления альфы screenfade (чистая часть CL_DrawScreenFade).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FadeEval { Inactive, Done, Draw { alpha: i32, modulate: bool } }

/// CL_DrawScreenFade (659) — вычисление без рендера. Включает
/// `fadeReset = time + 0.1` для STAYOUT (мутация в вызывающем коде).
pub fn screen_fade_alpha(sf: &screenfade_t, time: f32) -> FadeEval {
    if sf.fadeReset == 0.0 && sf.fadeEnd == 0.0 { return FadeEval::Inactive; }
    if time > sf.fadeReset && time > sf.fadeEnd { return FadeEval::Done; }
    let test_flags = sf.fadeFlags & !FFADE_MODULATE;
    let alpha = if test_flags == FFADE_STAYOUT {
        sf.fadealpha as i32
    } else {
        let mut a = (sf.fadeSpeed * (sf.fadeEnd - time)) as i32;
        if sf.fadeFlags & FFADE_OUT != 0 { a += sf.fadealpha as i32; }
        bound(0, a, sf.fadealpha as i32)
    };
    FadeEval::Draw { alpha, modulate: sf.fadeFlags & FFADE_MODULATE != 0 }
}

/// CL_DrawLoading (951): геометрия progress-bar (чистая часть).
/// Возвращает (x, y, width, height_after_percent, s2).
pub fn loading_geometry(scr_info_w: i32, scr_info_h: i32, scr_w: f32, scr_h: f32,
                        tex_w: i32, tex_h: i32, percent: f32) -> (i32, i32, i32, i32, f32) {
    let mut x = (scr_info_w - tex_w) >> 1;
    let mut y = (scr_info_h - tex_h) >> 1;
    let xs = scr_w / scr_info_w as f32;
    let ys = scr_h / scr_info_h as f32;
    x = (x as f32 * xs) as i32;
    y = (y as f32 * ys) as i32;
    let mut width = (tex_w as f32 * xs) as i32;
    let height = (tex_h as f32 * ys) as i32;
    let step = width as f32 / 100.0;
    let right = (percent * step).ceil() as i32;
    let s2 = right as f32 / width as f32;
    width = right;
    (x, y, width, height, s2)
}

/// CL_DrawHUD (1021): понижение состояния (чистая часть).
pub fn cl_draw_hud_state(state: i32, video_prepped: bool, paused: bool) -> i32 {
    let mut s = state;
    if s == CL_ACTIVE && !video_prepped { s = CL_LOADING; }
    if s == CL_ACTIVE && paused { s = CL_PAUSED; }
    s
}

/// ByteReader для CL_ParseTextMessage (BF_Read* при EOF дают 0/"" — как в движке).
pub struct ByteReader<'a> { pub data: &'a [u8], pub pos: usize }
impl<'a> ByteReader<'a> {
    pub fn new(data: &'a [u8]) -> Self { ByteReader { data, pos: 0 } }
    pub fn read_byte(&mut self) -> i32 {
        if self.pos >= self.data.len() { return 0; }
        let v = self.data[self.pos] as i32; self.pos += 1; v
    }
    pub fn read_short(&mut self) -> i16 {
        let lo = self.read_byte() as u16;
        let hi = self.read_byte() as u16;
        ((hi << 8) | lo) as i16
    }
    pub fn read_string(&mut self) -> String {
        let mut s = String::new();
        while self.pos < self.data.len() {
            let b = self.data[self.pos]; self.pos += 1;
            if b == 0 { break; }
            s.push(b as char);
        }
        s
    }
}

impl ClGame {
    /// CL_DrawCenterPrint (596): срок жизни + построчный вывод через хост.
    pub fn CL_DrawCenterPrint(&mut self, host: &mut dyn EngineHost) {
        if self.center_print.time == 0.0 { return; }
        if (self.time - self.center_print.time) >= self.scr_centertime {
            self.center_print.time = 0.0;
            return;
        }
        let mut y = self.center_print.y;
        let color_default: rgba_t = [255, 255, 255, 255]; // g_color_table[7] (dedup)
        let (_, char_height) = host.con_draw_character_len(0);
        let text = self.center_print.message.clone();
        let bytes = text.as_bytes();
        let mut p = 0usize;
        for _line in 0..self.center_print.lines {
            let mut line: Vec<u8> = Vec::new();
            let mut width = 0i32;
            while p < bytes.len() && bytes[p] != b'\n' && line.len() < MAX_LINELENGTH {
                let c = bytes[p];
                line.push(c);
                let (cw, _) = host.con_draw_character_len(c);
                width += cw;
                p += 1;
            }
            if line.len() == MAX_LINELENGTH { line.pop(); } // BUG(original): lineLength--
            if p < bytes.len() { p += 1; } // skip '\n'
            let mut x = self.CL_AdjustXPos(-1.0, width, self.center_print.totalWidth);
            for &c in &line {
                if x >= 0 && y >= 0 && x <= self.scr_info.iWidth {
                    x += host.con_draw_character(x, y, c, color_default);
                }
            }
            y += char_height;
        }
    }

    /// CL_DrawScreenFade (659) с рендером.
    pub fn CL_DrawScreenFade(&mut self, host: &mut dyn EngineHost) {
        if self.fade.fadeFlags & FFADE_STAYOUT != 0 {
            self.fade.fadeReset = self.time + 0.1;
        }
        match screen_fade_alpha(&self.fade, self.time) {
            FadeEval::Inactive => return,
            FadeEval::Done => { self.fade = screenfade_t::default(); return; }
            FadeEval::Draw { alpha, modulate } => {
                let sf = self.fade;
                host.color4ub(sf.fader, sf.fadeg, sf.fadeb, alpha.clamp(0, 255) as u8);
                host.set_render_mode(if modulate { kRenderTransAdd } else { kRenderTransTexture });
                host.draw_stretch_pic(0.0, 0.0, self.scr_width_i as f32, self.scr_height_i as f32,
                                      0.0, 0.0, 1.0, 1.0, self.fill_image_id);
                host.color4ub(255, 255, 255, 255);
            }
        }
    }

    /// CL_InitTitles (709): имена/TextMessage%i каналам + парсинг titles.txt хостом.
    pub fn CL_InitTitles(&mut self, host: &mut dyn EngineHost, filename: &str) {
        for i in 0..MAX_TEXTCHANNELS {
            self.text_channels[i].pName = format!("TextMessage{}", i);
            self.text_channels[i].pMessage = String::new(); // указывает в textbuffer[i]
        }
        self.titles.clear();
        if let Some(data) = host.fs_load_file(filename) {
            self.titles = host.text_message_parse(&data);
        }
    }

    /// CL_ParseTextMessage (742): разбор HudText из msg. Возвращает канал.
    pub fn CL_ParseTextMessage(&mut self, host: &mut dyn EngineHost, msg: &mut ByteReader) -> usize {
        let mut channel = msg.read_byte();
        if channel <= 0 || channel > MAX_TEXTCHANNELS as i32 - 1 {
            if channel != 0 {
                let m = format!("HudText: invalid channel {}\n", channel);
                self.last_warning = Some(m);
            }
            channel = self.msg_auto_index;
            self.msg_auto_index = (self.msg_auto_index + 1) & (MAX_TEXTCHANNELS as i32 - 1);
        }
        let ch = channel as usize;
        let name = self.text_channels[ch].pName.clone();
        let t = &mut self.text_channels[ch];
        t.x = msg.read_short() as f32 / 8192.0;
        t.y = msg.read_short() as f32 / 8192.0;
        t.effect = msg.read_byte();
        t.r1 = msg.read_byte() as u8; t.g1 = msg.read_byte() as u8;
        t.b1 = msg.read_byte() as u8; t.a1 = msg.read_byte() as u8;
        t.r2 = msg.read_byte() as u8; t.g2 = msg.read_byte() as u8;
        t.b2 = msg.read_byte() as u8; t.a2 = msg.read_byte() as u8;
        t.fadein = msg.read_short() as f32 / 256.0;
        t.fadeout = msg.read_short() as f32 / 256.0;
        t.holdtime = msg.read_short() as f32 / 256.0;
        if t.effect == 2 {
            t.fxtime = msg.read_short() as f32 / 256.0;
        } else { t.fxtime = 0.0; }
        let s = trunc_str(&msg.read_string(), 512);
        self.text_buffers[ch] = s.clone();
        self.text_channels[ch].pMessage = s;
        self.text_channels[ch].pName = name.clone();
        host.hudtext_dispatch(&name);
        ch
    }

    /// CL_SoundFromIndex (825): bound(0,index,MAX_SOUNDS), 0-handle → None.
    pub fn CL_SoundFromIndex(&mut self, host: &mut dyn EngineHost, index: i32) -> Option<String> {
        let idx = bound(0, index, MAX_SOUNDS as i32) as usize;
        let h = self.sound_index.get(idx).copied().unwrap_or(0);
        if h == 0 {
            self.last_warning = Some(format!("CL_SoundFromIndex: invalid sound index {}\n", idx));
            return None;
        }
        match host.get_sfx_name(h) {
            Some(n) => Some(n),
            None => {
                self.last_warning = Some(format!("CL_SoundFromIndex: bad sfx for index {}\n", idx));
                None
            }
        }
    }

    /// SPR_EnableScissor (856) / SPR_DisableScissor (877).
    pub fn SPR_EnableScissor(&mut self, x: i32, y: i32, width: i32, height: i32) {
        let x = bound(0, x, self.scr_info.iWidth);
        let y = bound(0, y, self.scr_info.iHeight);
        let width = bound(0, width, self.scr_info.iWidth - x);
        let height = bound(0, height, self.scr_info.iHeight - y);
        self.ds.scissor_x = x;
        self.ds.scissor_width = width;
        self.ds.scissor_y = y;
        self.ds.scissor_height = height;
        self.ds.scissor_test = true;
    }
    pub fn SPR_DisableScissor(&mut self) {
        self.ds.scissor_x = 0;
        self.ds.scissor_width = 0;
        self.ds.scissor_y = 0;
        self.ds.scissor_height = 0;
        self.ds.scissor_test = false;
    }

    /// CL_DrawCrosshair (893).
    pub fn CL_DrawCrosshair(&mut self, host: &mut dyn EngineHost) {
        if self.crosshair.sprite == 0 || self.refdef_crosshairangle[2] != 0.0 || self.cl_crosshair == 0 {
            return;
        }
        let p_player = match self.CL_GetLocalPlayer() { Some(v) => v, None => return };
        if self.frame_deadflag != DEAD_NO || self.frame_flags & FL_FROZEN != 0 { return; }
        let p_idx = self.entities.get(p_player).map(|e| e.index).unwrap_or(0);
        if self.refdef_viewentity != p_idx { return; }
        let rc = self.crosshair.rc;
        let width = rc.right - rc.left;
        let height = rc.bottom - rc.top;
        let mut x = self.scr_info.iWidth / 2;
        let mut y = self.scr_info.iHeight / 2;
        if !vector_is_null(self.refdef_crosshairangle) {
            let angles = vector_add(self.refdef_viewangles, self.refdef_crosshairangle);
            let forward = host.angle_vectors_forward(angles);
            let point = vector_add(self.refdef_vieworg, forward);
            let (screen, _) = host.world_to_screen(point);
            x = (x as f32 + 0.5 * screen[0] * self.scr_width_v + 0.5) as i32;
            y = (y as f32 + 0.5 * screen[1] * self.scr_height_v + 0.5) as i32;
        }
        self.ds.p_sprite = self.crosshair.sprite;
        self.ds.sprite_color = self.crosshair.rgba;
        host.set_render_mode(kRenderTransTexture);
        let (sx, sy) = (x as f32 - 0.5 * width as f32, y as f32 - 0.5 * height as f32);
        self.SPR_EnableScissor(sx as i32, sy as i32, width, height);
        self.SPR_DrawGeneric(host, 0, sx, sy, -1.0, -1.0, Some(&rc));
        self.SPR_DisableScissor();
    }

    /// CL_DrawLoading (951) с рендером.
    pub fn CL_DrawLoading(&mut self, host: &mut dyn EngineHost, percent: f32) {
        let (tw, th) = host.get_texture_parms(self.loading_bar_id);
        if self.allow_levelshots {
            // полный бар серым
            let (x, y, w_full, h, _) = {
                // геометрия полного бара: percent=100 даёт width=step*100≈width
                let mut g = loading_geometry(self.scr_info.iWidth, self.scr_info.iHeight,
                                             self.scr_width_v, self.scr_height_v, tw, th, 100.0);
                // в C полный бар рисуется исходной (width,height) до усечения
                let full_w = (tw as f32 * (self.scr_width_v / self.scr_info.iWidth as f32)) as i32;
                g.2 = full_w;
                g
            };
            host.color4ub(128, 128, 128, 255);
            host.set_render_mode(kRenderTransTexture);
            host.draw_stretch_pic(x as f32, y as f32, w_full_or(x, w_full), h as f32, 0.0, 0.0, 1.0, 1.0, self.loading_bar_id);
            let (x2, y2, w2, h2, s2) = loading_geometry(self.scr_info.iWidth, self.scr_info.iHeight,
                                                        self.scr_width_v, self.scr_height_v, tw, th, percent);
            host.color4ub(208, 152, 0, 255);
            host.set_render_mode(kRenderTransTexture);
            host.draw_stretch_pic(x2 as f32, y2 as f32, w2 as f32, h2 as f32, 0.0, 0.0, s2, 1.0, self.loading_bar_id);
            host.color4ub(255, 255, 255, 255);
        } else {
            let (x, y, w, h, _) = loading_geometry(self.scr_info.iWidth, self.scr_info.iHeight,
                                                   self.scr_width_v, self.scr_height_v, tw, th, 100.0);
            host.color4ub(255, 255, 255, 255);
            host.set_render_mode(kRenderTransTexture);
            host.draw_stretch_pic(x as f32, y as f32, w as f32, h as f32, 0.0, 0.0, 1.0, 1.0, self.loading_bar_id);
        }
    }

    /// CL_DrawPause (999) с рендером.
    pub fn CL_DrawPause(&mut self, host: &mut dyn EngineHost) {
        let (tw, th) = host.get_texture_parms(self.pause_icon_id);
        let mut x = (self.scr_info.iWidth - tw) >> 1;
        let mut y = (self.scr_info.iHeight - th) >> 1;
        x = (x as f32 * self.x_scale()) as i32;
        y = (y as f32 * self.y_scale()) as i32;
        let w = (tw as f32 * self.x_scale()) as i32;
        let h = (th as f32 * self.y_scale()) as i32;
        host.color4ub(255, 255, 255, 255);
        host.set_render_mode(kRenderTransTexture);
        host.draw_stretch_pic(x as f32, y as f32, w as f32, h as f32, 0.0, 0.0, 1.0, 1.0, self.pause_icon_id);
    }

    /// CL_DrawHUD (1021) с рендером.
    pub fn CL_DrawHUD(&mut self, host: &mut dyn EngineHost, state: i32) {
        let state = cl_draw_hud_state(state, self.video_prepped, self.refdef_paused);
        match state {
            x if x == CL_ACTIVE => {
                self.CL_DrawScreenFade(host);
                self.CL_DrawCrosshair(host);
                self.CL_DrawCenterPrint(host);
                let (t, i) = (self.time, self.refdef_intermission);
                host.dll_redraw(t, i);
            }
            x if x == CL_PAUSED => {
                self.CL_DrawScreenFade(host);
                self.CL_DrawCrosshair(host);
                self.CL_DrawCenterPrint(host);
                let (t, i) = (self.time, self.refdef_intermission);
                host.dll_redraw(t, i);
                self.CL_DrawPause(host);
            }
            x if x == CL_LOADING => {
                let p = self.scr_loading;
                self.CL_DrawLoading(host, p);
            }
            x if x == CL_CHANGELEVEL => {
                if self.draw_changelevel {
                    self.CL_DrawLoading(host, 100.0);
                    self.draw_changelevel = false;
                }
            }
            _ => {}
        }
    }

    // ---------- user messages (1057/1066/1543) ----------
    fn msg_entry(&self, i: usize) -> ClUserMessage {
        self.msg.get(i).cloned().unwrap_or_default()
    }
    fn msg_set(&mut self, i: usize, m: ClUserMessage) {
        if self.msg.len() <= i { self.msg.resize(i + 1, ClUserMessage::default()); }
        self.msg[i] = m;
    }
    /// CL_ClearUserMessage (1057).
    /// BUG(original): условие `Q_strcmp(name, pszName)` ненулево при НЕсовпадении
    /// имён — чистятся записи с тем же svc_num, но ДРУГИМ именем. Сохранено как есть.
    pub fn CL_ClearUserMessage(&mut self, psz_name: &str, svc_num: i32) {
        for i in 0..MAX_USER_MESSAGES {
            let e = self.msg_entry(i);
            if e.name.is_empty() { break; }
            if e.number == svc_num && e.name != psz_name {
                let mut ne = e.clone();
                ne.number = 0;
                self.msg_set(i, ne);
            }
        }
    }
    /// CL_LinkUserMessage (1066). Host_Error в C = abort; здесь — запись в
    /// `last_host_error` и false (интегратор обязан проверять).
    pub fn CL_LinkUserMessage(&mut self, psz_name: &str, svc_num: i32, i_size: i32) -> bool {
        if psz_name.is_empty() {
            self.host_error("CL_LinkUserMessage: bad message name\n".into());
            return false;
        }
        if svc_num < SVC_LASTMSG {
            self.host_error(format!("CL_LinkUserMessage: tried to hook a system message \"svc{}\"\n", svc_num));
            return false;
        }
        for i in 0..MAX_USER_MESSAGES {
            let e = self.msg_entry(i);
            if e.name.is_empty() {
                // новая запись в i
                let mut ne = e.clone();
                ne.name = trunc_str(psz_name, 32);
                ne.number = svc_num;
                ne.size = i_size;
                self.msg_set(i, ne);
                self.CL_ClearUserMessage(psz_name, svc_num);
                return true;
            }
            if e.name == psz_name {
                let mut ne = e.clone();
                ne.number = svc_num;
                ne.size = i_size;
                self.msg_set(i, ne);
                self.CL_ClearUserMessage(psz_name, svc_num);
                return true;
            }
        }
        self.host_error("CL_LinkUserMessage: MAX_USER_MESSAGES hit!\n".into());
        false
    }
    /// pfnHookUserMsg (1543): 1 = ok/уже был, 0 = отказ.
    pub fn pfnHookUserMsg(&mut self, psz_name: &str, has_fn: bool) -> i32 {
        if psz_name.is_empty() || !has_fn { return 0; }
        for i in 0..MAX_USER_MESSAGES {
            let e = self.msg_entry(i);
            if e.name.is_empty() {
                let mut ne = e.clone();
                ne.name = trunc_str(psz_name, 32);
                ne.has_hook = true;
                self.msg_set(i, ne);
                return 1;
            }
            if e.name == psz_name { return 1; }
        }
        self.host_error("HookUserMsg: MAX_USER_MESSAGES hit!\n".into());
        0
    }

    // ---------- edicts lifecycle (1102-1167) ----------
    /// CL_FreeEntity (1102).
    pub fn CL_FreeEntity(&self, host: &mut dyn EngineHost, ent: usize) {
        host.remove_efrags(ent);
        host.kill_dead_beams(ent);
    }
    /// CL_ClearWorld (1109).
    pub fn CL_ClearWorld(&mut self) {
        if self.entities.is_empty() { self.entities.push(ClEntity::default()); }
        self.entities_present = true;
        self.entities[0].modelindex = 1;
        self.entities[0].solid = SOLID_BSP;
        self.entities[0].movetype = MOVETYPE_PUSH;
        self.entities[0].index = 0;
        self.ds.cull_mode = GL_FRONT;
        self.num_statics = 0;
    }
    /// CL_InitEdicts (1122): нет mempool → false (в C просто return).
    /// BACKUP выбирается по maxclients==1.
    pub fn CL_InitEdicts(&mut self, host: &mut dyn EngineHost) -> bool {
        if self.entities_present { return false; } // ASSERT(entities==NULL)
        if !self.mempool_present { return false; }
        let backup = if self.maxclients == 1 { SINGLEPLAYER_BACKUP } else { MULTIPLAYER_BACKUP };
        self.packet_entities_count = backup * 64;
        self.entities = vec![ClEntity::default(); self.max_entities.max(0) as usize];
        self.entities_present = true;
        self.static_entities_present = true;
        self.num_statics = 0;
        if (self.max_remap_infos - 1) != self.max_entities {
            host.clear_all_remaps();
            self.max_remap_infos = self.max_entities + 1;
        }
        true
    }
    /// CL_FreeEdicts (1143).
    pub fn CL_FreeEdicts(&mut self) {
        self.entities.clear();
        self.entities_present = false;
        self.static_entities_present = false;
        self.packet_entities_count = 0;
        self.num_statics = 0;
    }
    /// CL_ClearEdicts (1159).
    /// BUG(original): `if(entities != NULL) return;` — при живых эдиктах
    /// функция ничего не делает; инициализирует только отсутствующие.
    pub fn CL_ClearEdicts(&mut self, host: &mut dyn EngineHost) {
        if self.entities_present { return; }
        self.max_entities = 2;
        self.CL_InitEdicts(host);
    }
}

fn w_full_or(_x: i32, w: i32) -> f32 { w as f32 }

// ============ ENTITY RENDER: адаптеры в W3-B023/W3-B021 ============
//
// `EntityLite`/`SpriteEntityState` — чужие dedup-типы (W3-B023/W3-B021),
// здесь не дублируем их поля: адаптеры возвращают локальные
// `EntityLiteLite`/`SpriteLite`-снапшоты с теми же именами полей, что
// у целей, плюс `modelindex` (у EntityLite его нет — интегратор
// резолвит модель по modelindex сам, snap несёт его для W2-B019).
// При dedup-merge интегратор заменяет эти снапшоты на настоящие
// EntityLite/SpriteEntityState 1:1 по именам полей.

/// Снапшот `ClEntity` для студийного пути W3-B023 (`EntityLite`):
/// origin/angles/sequence/frame/skin/body/render* и latched prev*.
#[derive(Debug, Clone, PartialEq)]
pub struct EntityLiteLite {
    pub origin: vec3_t,
    pub angles: vec3_t,
    pub index: i32,
    pub is_player: bool,
    pub is_viewent: bool,
    pub sequence: i32,
    pub frame: f32,
    pub framerate: f32,
    pub animtime: f32,
    pub blending: [u8; 4],
    pub controller: [u8; 4],
    pub skin: i32,
    pub body: i32,
    pub renderamt: i32,
    pub rendermode: i32,
    pub renderfx: i32,
    pub effects: i32,
    pub colormap: i32,
    pub movetype: i32,
    pub rendercolor: [u8; 3],
    pub number: i32,
    pub weaponmodel: i32,
    pub gaitsequence: i32,
    pub prevorigin: vec3_t,
    pub prevangles: vec3_t,
    pub prevanimtime: f32,
    pub prevframe: f32,
    pub prevcontroller: [u8; 4],
    pub prevblending: [u8; 4],
    pub prevseqblending: [u8; 2],
    pub prevsequence: i32,
    pub sequencetime: f32,
    pub modelindex: i32,
}

/// Снапшот `ClEntity` для спрайтового пути W3-B021 (`SpriteEntityState`).
#[derive(Debug, Clone, PartialEq)]
pub struct SpriteLite {
    pub origin: vec3_t,
    pub angles: vec3_t,
    pub frame: f32,
    pub framerate: f32,
    pub scale: f32,
    pub renderamt: i32,
    pub rendercolor: [u8; 3],
    pub rendermode: i32,
    pub renderfx: i32,
    pub effects: u32,
    pub aiment: i32,
    pub movetype: i32,
    pub body: i32,
    pub modelindex: i32,
}

impl ClEntity {
    /// Адаптер в студийный путь: поля 1:1 с `w3_b023::EntityLite`
    /// (кроме `attachment/player`, которых в ClEntity нет — остаются
    /// дефолтами цели). `modelindex` додаётся в Lite-снапшот.
    pub fn to_entity_lite(&self) -> EntityLiteLite {
        EntityLiteLite {
            origin: self.origin,
            angles: self.angles,
            index: self.index,
            is_player: self.is_player,
            is_viewent: self.is_viewent,
            sequence: self.sequence,
            frame: self.frame,
            framerate: self.framerate,
            animtime: self.animtime,
            blending: self.blending,
            controller: self.controller,
            skin: self.skin,
            body: self.body,
            renderamt: self.renderamt,
            rendermode: self.rendermode,
            renderfx: self.renderfx,
            effects: self.effects,
            colormap: self.colormap,
            movetype: self.movetype,
            rendercolor: self.rendercolor,
            number: self.number,
            weaponmodel: self.weaponmodel,
            gaitsequence: self.gaitsequence,
            prevorigin: self.prevorigin,
            prevangles: self.prevangles,
            prevanimtime: self.prevanimtime,
            prevframe: self.prevframe,
            prevcontroller: self.prevcontroller,
            prevblending: self.prevblending,
            prevseqblending: [self.prevblending[0], self.prevblending[1]],
            prevsequence: self.prevsequence,
            sequencetime: self.sequencetime,
            modelindex: self.modelindex,
        }
    }

    /// Адаптер в спрайтовый путь: поля 1:1 с `w3_b021::SpriteEntityState`.
    /// `scale == 0` (не задана в C) → 1.0, как трактуют оба рендера
    /// (`scale<=0 → 1.0` в sprite_compute_bbox; студия scale не читает).
    /// `effects` (i32 в entity_state_t) → u32 кастом цели.
    pub fn to_sprite_entity_state(&self) -> SpriteLite {
        SpriteLite {
            origin: self.origin,
            angles: self.angles,
            frame: self.frame,
            framerate: self.framerate,
            scale: if self.scale > 0.0 { self.scale } else { 1.0 },
            renderamt: self.renderamt,
            rendercolor: self.rendercolor,
            rendermode: self.rendermode,
            renderfx: self.renderfx,
            effects: self.effects as u32,
            aiment: self.aiment,
            movetype: self.movetype,
            body: self.body,
            modelindex: self.modelindex,
        }
    }
}

impl ClGame {
    /// Стек-адаптеры для рендер-цикла без аллокаций на кадр: пройти
    /// `active_render_entities()` и для каждой сущности получить
    /// `to_entity_lite`/`to_sprite_entity_state` — см. интеграторскую
    /// спеку в ENTITY RENDER (W2-B019 зовёт это каждый кадр).
    pub fn render_entities(&self) -> impl Iterator<Item = &ClEntity> {
        self.entities.iter().filter(|e| e.is_active() && e.index != 0)
    }
}

// ============================== WEAPONS/HUD: HudState + viewmodel ==============================
//
// Аудит против C (см. SUMMARY.md §WEAPONS/HUD):
// - `CL_HUD_Redraw`/`CL_ProcessHUDRedraw` в движке НЕТ — HUD рисует client.dll
//   мода через экспорты `pfnRedraw` (`EngineHost::dll_redraw` уже есть).
//   Движковая часть = `CL_DrawHUD` (уже портирована выше): screenfade +
//   crosshair + centerprint ДО вызова `dll_redraw`. Поэтому сюда добавлено
//   только состояние, которое client.dll читает через экспорты движка /
//   присылает юзермесседжами, но которого в порте не было: здоровье/броня/
//   патроны и setup viewmodel (`V_SetupRefDef` + `CL_WeaponAnim` + гейты
//   `R_DrawViewModel`), который в C живёт в cl_frame.c/cl_view.c/gl_studio.c,
//   а в порте — единственный кандидат W2-B018 (viewent уже здесь).

/// Игровое состояние HUD локального игрока (client.dll-side числа).
///
/// В C поля распределены: `health` — `cl.frame.client.health` →
/// `cl.refdef.health` (client.h, `ref_params_t`); armor/ammo в движке НЕТ —
/// это чисто HUD-состояние client.dll мода (CS: `m_iHealth`/`m_iArmorValue`/
/// `m_iPrimaryAmmo`/`m_iSecondaryAmmo` приходят юзермесседжами
/// `Health`/`ArmorType`/`CurWeapon`). Порт хранит их одним struct'ом рядом
/// с viewent, чтобы W2-B019 каждый кадр клал свежие значения и отдавал
/// client.dll-интегратору через геттеры/свойства.
///
/// Семантика дефолтов CS: health=100, armor=0, ammo_primary=0,
/// ammo_secondary=0, weapon_name пусто (нет оружия), `dead` выводится из
/// health<=0 (C-гейт `cl.refdef.health <= 0` в R_DrawViewModel) — отдельного
/// поля-флага нет, чтобы не рассинхронизировалось.
#[derive(Debug, Clone, PartialEq)]
pub struct HudState {
    pub health: i32,
    pub armor: i32,
    /// Текущий магазин активного оружия (CS `m_iPrimaryAmmo`).
    pub ammo_primary: i32,
    /// Запасные патроны (CS считает сам; здесь — как пришло).
    pub ammo_reserve: i32,
    /// alt-fire ammo (CS `m_iSecondaryAmmo`); 0 = нет.
    pub ammo_secondary: i32,
    /// Имя текущего оружия в HUD ("weapon_ak47" / "ak47" — как отдаст мод).
    pub weapon_name: String,
    /// Индекс модели viewmodel (CS `cl.predicted.viewmodel`): какой
    /// `v_<weapon>.mdl` загружать (см. `load_viewmodel`).
    pub viewmodel_index: i32,
    /// Сырой viewmodel-путь из мода ("models/v_ak47.mdl"), если задан —
    /// приоритетнее `viewmodel_index` при загрузке.
    pub viewmodel_path: String,
    /// Текущий сиквенс viewmodel-анимации (зеркало `ClGame::weaponseq`).
    pub weaponseq: i32,
    /// Время старта текущей анимации (зеркало `ClGame::weaponstarttime`).
    pub weaponstarttime: f32,
}
impl Default for HudState {
    fn default() -> Self {
        HudState {
            health: 100,
            armor: 0,
            ammo_primary: 0,
            ammo_reserve: 0,
            ammo_secondary: 0,
            weapon_name: String::new(),
            viewmodel_index: 0,
            viewmodel_path: String::new(),
            weaponseq: 0,
            weaponstarttime: 0.0,
        }
    }
}
impl HudState {
    /// `cl.refdef.health <= 0` — гейт R_DrawViewModel / HUD-цифр смерти.
    pub fn is_dead(&self) -> bool { self.health <= 0 }
    /// Есть ли броня (HUD-иконка + цифра только если >0, как в CS HUD).
    pub fn has_armor(&self) -> bool { self.armor > 0 }
    /// Активное оружие задано (viewmodel должна рисоваться при живом игроке).
    pub fn has_weapon(&self) -> bool { !self.weapon_name.is_empty() && self.health > 0 }

    pub fn set_health(&mut self, v: i32) { self.health = v; }
    pub fn set_armor(&mut self, v: i32) { self.armor = v; }
    pub fn set_ammo(&mut self, primary: i32, reserve: i32, secondary: i32) {
        self.ammo_primary = primary;
        self.ammo_reserve = reserve;
        self.ammo_secondary = secondary;
    }
    /// Смена оружия на новую анимацию: `CL_WeaponAnim(iAnim, body)` —
    /// новый сиквенс, старт с текущего времени, frame=0. Latched-подготовка
    /// для prev-sequence бленда робится в `ClGame::setup_viewent_frame`.
    pub fn set_weapon(&mut self, name: &str, modelindex: i32, seq: i32, now: f32) {
        self.weapon_name = name.to_string();
        self.viewmodel_index = modelindex;
        self.weaponseq = seq;
        self.weaponstarttime = now;
        self.viewmodel_path = default_viewmodel_path(name);
    }
    /// Сырой путь viewmodel-модели ("models/v_ak47.mdl"), если мод его дал.
    pub fn set_viewmodel_path(&mut self, path: &str) { self.viewmodel_path = path.to_string(); }
    /// Путь по имени оружия: "ak47"/"weapon_ak47" → "models/v_ak47.mdl";
    /// уже путь с "v_" возвращается как есть. Пустое имя → пустая строка.
    pub fn viewmodel_path_for(&self) -> String { self.viewmodel_path.clone() }
}

/// `models/v_<weapon>.mdl` из имени оружия (CS-нотация); пустое имя → "".
pub fn default_viewmodel_path(weapon_name: &str) -> String {
    let mut n = weapon_name.trim().trim_start_matches("weapon_");
    if n.is_empty() { return String::new(); }
    if n.starts_with("models/") || n.starts_with("v_") || n.ends_with(".mdl") {
        if n.ends_with(".mdl") && !n.starts_with("models/") {
            return format!("models/{}", n.trim_start_matches('/'));
        }
        return n.to_string();
    }
    n = n.trim_start_matches("v_");
    format!("models/v_{}.mdl", n)
}

/// Загруженная viewmodel: распарсенный заголовок + путь, по которому взяли.
#[derive(Debug, Clone)]
pub struct LoadedViewModel {
    pub path: String,
    pub header: w3_b023::StudioHeader,
}

/// Результат загрузки viewmodel из VFS-хоста.
#[derive(Debug, Clone)]
pub struct LoadViewModelError {
    pub path: String,
    pub message: String,
}
impl std::fmt::Display for LoadViewModelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "load viewmodel {}: {}", self.path, self.message)
    }
}
impl std::error::Error for LoadViewModelError {}

/// `V_LoadViewModel`-аналог: прочитать `models/v_<weapon>.mdl` через
/// `EngineHost::fs_load_file` (VFS интегратора: каталоги игры/CS) и
/// распарсить настоящим `w3_b023::parse_studio_model`. Один раз на смену
/// оружия (не каждый кадр) — результат кэширует интегратор.
pub fn load_viewmodel_from_host(
    host: &mut dyn EngineHost,
    path: &str,
) -> Result<LoadedViewModel, LoadViewModelError> {
    let p = if path.is_empty() { "models/v_ak47.mdl".to_string() } else { path.to_string() };
    let buf = host.fs_load_file(&p).ok_or_else(|| LoadViewModelError {
        path: p.clone(),
        message: "fs_load_file returned None (file not found in VFS)".into(),
    })?;
    let header = w3_b023::parse_studio_model(&buf).map_err(|e| LoadViewModelError {
        path: p.clone(),
        message: e,
    })?;
    Ok(LoadedViewModel { path: p, header })
}

/// Прямой диск-путь (тесты/диагностика без VFS): настоящий
/// `w3_b023::parse_studio_model_file` по файлу `v_*.mdl` с диска
/// (напр. `Games/cs16/cstrike/models/v_ak47.mdl`).
pub fn load_viewmodel_file(path: &str) -> Result<LoadedViewModel, LoadViewModelError> {
    let header = w3_b023::parse_studio_model_file(path).map_err(|e| LoadViewModelError {
        path: path.to_string(),
        message: e,
    })?;
    Ok(LoadedViewModel { path: path.to_string(), header })
}

/// Путь к стандартному CS viewmodel по имени оружия — для тестов и
/// интегратора: `default_viewmodel_path("ak47")` → "models/v_ak47.mdl".
pub fn viewmodel_path(weapon_name: &str) -> String { default_viewmodel_path(weapon_name) }

// ============================== WEAPON ATTACK: резолв fire/idle seq ==============================

/// Fallback-таблица fire seq по оружию (CS 1.6 viewmodel seq-индексы;
/// используется ТОЛЬКО если в header нет ни одного seq с "shoot" в label —
/// основной путь всегда поиск по имени, см. `resolve_weapon_fire_seq`).
/// Проверено на настоящей `v_ak47.mdl`: seq 0 idle1, 1 reload, 2 draw,
/// 3 shoot1, 4 shoot2, 5 shoot3 (6 seq) — таблица для ak47 совпадает с
/// label-поиском, label-поиск выигрывает при расхождении.
pub fn weapon_fire_seq_fallback(weapon_name: &str) -> Option<(i32, i32)> {
    // (idle_seq, fire_seq)
    let n = weapon_name.trim().trim_start_matches("weapon_").trim_start_matches("v_");
    let n = n.trim_end_matches(".mdl");
    Some(match n {
        "ak47" => (0, 3),
        "m4a1" => (0, 3),
        "awp" => (0, 1),
        "deagle" => (0, 1),
        "usp" => (0, 3),
        "glock" | "glock18" => (0, 3),
        "mp5" | "mp5navy" => (0, 3),
        "p90" => (0, 3),
        "scout" => (0, 1),
        "knife" => (0, 3),
        _ => return None,
    })
}

/// Idle seq по header: первый seq, чей label начинается с "idle"
/// (v_ak47: "idle1" seq 0); нет такого — seq 0 (C-модель всегда имеет idle).
pub fn resolve_weapon_idle_seq(header: &w3_b023::StudioHeader) -> Option<i32> {
    if header.seqs.is_empty() { return None; }
    for (i, s) in header.seqs.iter().enumerate() {
        if s.label.to_ascii_lowercase().starts_with("idle") { return Some(i as i32); }
    }
    Some(0)
}

/// Fire seq по header (главный путь): первый seq, чей label СОДЕРЖИТ
/// "shoot" (регистр не важен: v_ak47 → "shoot1" seq 3). Нет такого —
/// fallback-таблица по имени оружия (`weapon_fire_seq_fallback`), если
/// индекс в пределах header.seqs. Ни то ни другое — None (attack no-op).
pub fn resolve_weapon_fire_seq(
    weapon_name: &str,
    header: &w3_b023::StudioHeader,
) -> Option<i32> {
    for (i, s) in header.seqs.iter().enumerate() {
        if s.label.to_ascii_lowercase().contains("shoot") { return Some(i as i32); }
    }
    let (_, fire) = weapon_fire_seq_fallback(weapon_name)?;
    if fire >= 0 && (fire as usize) < header.seqs.len() { Some(fire) } else { None }
}

/// Исход одного кадра `weapon_attack_frame` (для интегратора/тестов;
/// движковая C-аналогия: смена `cl.weaponseq` через CL_WeaponAnim).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeaponAttackEvent {
    /// Press-edge: weaponseq := fire, weaponstarttime := now, muzzle-бит поднят.
    Attack { fire_seq: i32, idle_seq: i32 },
    /// IN_ATTACK зажат, fire уже играет — seq не трогали.
    Hold,
    /// Release-edge: weaponseq := idle (latched прев-бленд), attacking снят.
    Release { to_idle_seq: i32 },
    /// Огоня нет, ничего не произошло.
    Idle,
    /// Press-edge, но нет оружия (пусто/мертв) или header не передан.
    NoWeapon,
    /// Оружие есть, но fire-seq ни по label, ни по таблице не находится.
    NoFireSeq,
}

impl ClGame {
    // ---------- HudState шов ----------

    /// Геттер HUD-состояния (W2-B019 зовёт каждый кадр перед dll_redraw).
    pub fn hud_state(&self) -> &HudState { &self.hud }
    /// Мутабельный HUD (client.dll-интегратор пишет health/armor/ammo).
    pub fn hud_state_mut(&mut self) -> &mut HudState { &mut self.hud }

    pub fn set_hud_health(&mut self, v: i32) { self.hud.health = v; }
    pub fn set_hud_armor(&mut self, v: i32) { self.hud.armor = v; }
    pub fn set_hud_ammo(&mut self, primary: i32, reserve: i32, secondary: i32) {
        self.hud.set_ammo(primary, reserve, secondary);
    }
    /// Смена активного оружия: HUD + `CL_WeaponAnim`-latched подготовка
    /// (prevsequence/prevanimtime/sequeencetime под prev-seq бленд W3-B023).
    pub fn set_hud_weapon(&mut self, name: &str, modelindex: i32, seq: i32) {
        // CL_WeaponAnim: prev-бленд готовится только при смене сиквенса.
        if seq != self.weaponseq {
            self.viewent_prevsequence = self.weaponseq;
            self.viewent_prevanimtime = self.viewent_animtime;
            self.viewent_sequencetime = 0.0;
        }
        self.weaponseq = seq;
        self.weaponstarttime = self.time;
        self.viewent_animtime = self.time;
        self.hud.set_weapon(name, modelindex, seq, self.time);
    }
    /// `cl.refdef.health <= 0` (гейт R_DrawViewModel).
    pub fn hud_is_dead(&self) -> bool { self.hud.is_dead() }

    // ---------- WEAPON ATTACK: edge IN_ATTACK → fire seq (задача W2-B018) ----------
    //
    // Аудит против C (детали в SUMMARY.md §WEAPON ATTACK):
    // - Движок выстрел НЕ создаёт: `usercmd.buttons` пишет client.dll мода
    //   (`pfnCreateMove` = `EngineHost::dll_create_move`), сервер/DLL решат
    //   попадание. Движковая часть только: (а) `CL_WeaponAnim(iAnim,body)`
    //   (cl_frame.c:692) — экспорт client.dll для смены viewmodel-анимации;
    //   (б) `R_DrawViewModel` (gl_studio.c:3724) рисует `cl.weaponseq` с
    //   `animtime=weaponstarttime`. Здесь edge+fire-seq — клиентская
    //   предиктивная анимация viewmodel до живой DLL (как HUD в W2-B019
    //   без мода); живой `set_hud_weapon`/CL_WeaponAnim перебивает её.
    // - Muzzle flash в движке ЕСТЬ, но источник флага — НЕ кнопка:
    //   `effects & EF_MUZZLEFLASH` на сущности (cl_frame.c:584, ELIGHT на
    //   attachment[0], для viewent бит гасится движком) + tempentity
    //   `CL_MuzzleFlash(pos,type)` (cl_tent.c:759, спрайт из cl_muzzleflash[]).
    //   Ставит их сервер/DLL (entity_state effects / tempentity с сервера),
    //   не локальный IN_ATTACK. Поэтому здесь только хендофф-бит
    //   `viewent_effects`: press-edge ставит EF_MUZZLEFLASH (viewent
    //   предсказывает вспышку), интегратор показывает ELIGHT и гасит
    //   `clear_muzzleflash()`; серверный путь остаётся авторитетным.

    /// CL_WeaponAnim-аналог с явным seq (порт уже есть через
    /// `set_hud_weapon`); attack-путь зовёт её напрямую, чтобы не терять
    /// зажатый `weapon_attacking`/prev_buttons при смене seq.
    fn weapon_anim_to(&mut self, seq: i32) {
        if seq != self.weaponseq {
            // cl_frame.c CL_WeaponAnim: prevsequence/prevanimtime под бленд.
            self.viewent_prevsequence = self.weaponseq;
            self.viewent_prevanimtime = self.viewent_animtime;
            self.viewent_sequencetime = 0.0;
        }
        self.weaponseq = seq;
        self.weaponstarttime = self.time;
        self.viewent_animtime = self.time;
        self.hud.weaponseq = seq;
        self.hud.weaponstarttime = self.time;
    }

    /// Edge IN_ATTACK по кадру: `buttons` — свежий `usercmd.buttons`
    /// (интегратор берёт из usercmd после `dll_create_move`/инпута,
    /// `prev_buttons` хранит прошлый кадр — стартовое значение 0).
    ///
    /// - press-edge (IN_ATTACK поднялся) + `hud.has_weapon()` + header задан:
    ///   запомнить idle seq, сменить `weaponseq` на fire seq
    ///   (`resolve_weapon_fire_seq`), `weaponstarttime=now`, поставить
    ///   `EF_MUZZLEFLASH` в `viewent_effects` → `Attack`.
    /// - зажато (IN_ATTACK держится): seq не трогаем (анимация играет) →
    ///   `Hold`.
    /// - release-edge (IN_ATTACK упал) при активном fire:
    ///   `weaponseq := weapon_idle_seq` (latched прев-бленд как CL_WeaponAnim),
    ///   `weaponstarttime=now`, снять attacking + muzzle-бит → `Release`.
    /// - без оружия / мёртв / header=None / fire seq не нашёлся: no-op
    ///   (`NoWeapon`/`NoFireSeq`), `prev_buttons` всё равно обновляется.
    /// `header` — загруженная viewmodel (`LoadedViewModel.header` ИЛИ
    /// синтетика тестов); при `None` attack не работает (резолвить не по чему).
    pub fn weapon_attack_frame(
        &mut self,
        buttons: i32,
        header: Option<&w3_b023::StudioHeader>,
    ) -> WeaponAttackEvent {
        let press_edge = buttons & IN_ATTACK != 0 && self.prev_buttons & IN_ATTACK == 0;
        let release_edge = buttons & IN_ATTACK == 0 && self.prev_buttons & IN_ATTACK != 0;
        self.prev_buttons = buttons;

        if release_edge && self.weapon_attacking {
            let idle = self.weapon_idle_seq;
            self.viewent_effects &= !EF_MUZZLEFLASH;
            self.weapon_attacking = false;
            self.weapon_fire_seq = -1;
            if idle != self.weaponseq {
                self.weapon_anim_to(idle);
            } else {
                // уже на idle (header без shoot или внешний set_hud_weapon):
                // время не сдвигаем — no-op, но событие release честное.
                self.weaponstarttime = self.time;
                self.hud.weaponstarttime = self.time;
            }
            return WeaponAttackEvent::Release { to_idle_seq: idle };
        }

        if buttons & IN_ATTACK != 0 {
            if !press_edge {
                return WeaponAttackEvent::Hold;
            }
            if !self.hud.has_weapon() {
                self.weapon_attacking = false;
                return WeaponAttackEvent::NoWeapon;
            }
            let Some(h) = header else { return WeaponAttackEvent::NoWeapon };
            let Some(fire) = resolve_weapon_fire_seq(&self.hud.weapon_name, h) else {
                return WeaponAttackEvent::NoFireSeq;
            };
            self.weapon_idle_seq = self.weaponseq;
            self.weapon_fire_seq = fire;
            self.weapon_attacking = true;
            self.viewent_effects |= EF_MUZZLEFLASH;
            self.weapon_anim_to(fire);
            return WeaponAttackEvent::Attack { fire_seq: fire, idle_seq: self.weapon_idle_seq };
        }

        // IN_ATTACK не зажат: если attacking каким-то путём остался true
        // (внешний set_hud_weapon сменил оружие посреди зажатия) — честно
        // сбросить, seq не трогаем (уже чужой idle/fire).
        if self.weapon_attacking {
            self.weapon_attacking = false;
            self.viewent_effects &= !EF_MUZZLEFLASH;
            self.weapon_fire_seq = -1;
        }
        WeaponAttackEvent::Idle
    }

    /// Гашение muzzle-бита после показа ELIGHT/спрайта (C: CL_AddEntity
    /// сам сбрасывает EF_MUZZLEFLASH у viewent после аллока ELIGHT).
    pub fn clear_muzzleflash(&mut self) { self.viewent_effects &= !EF_MUZZLEFLASH; }
    /// Хендофф-бит muzzle flash текущего кадра (0 или EF_MUZZLEFLASH).
    pub fn viewent_effects(&self) -> i32 { self.viewent_effects }
    /// Fire-seq текущего оружия уже резолвнут (для интегратора/UI).
    pub fn weapon_fire_seq(&self) -> i32 { self.weapon_fire_seq }
    /// true, пока зажат огонь и играет fire-анимация.
    pub fn weapon_attacking(&self) -> bool { self.weapon_attacking }

    // ---------- viewmodel setup (V_SetupRefDef + R_DrawViewModel гейты) ----------

    /// `pfnGetViewModel`-составной аналог: встроенный слот viewmodel.
    ///
    /// ВАЖНО (найдено аудитом): `ClGame::viewent` в C — `cl_entity_t`
    /// ВНУТРИ `clgame_static_t` (client.h:416), НЕ слот в `entities`.
    /// В порте `entities[viewent]` — коллизия слота 0 (мировая сущность),
    /// поэтому настоящий viewmodel хранится отдельным embedded-слотом
    /// `viewent_entity`, а `viewent: usize` остаётся legacy-индексом для
    /// `pfnGetViewModel` (совместимость; новый кадр зовёт этот метод).
    pub fn viewent_entity(&self) -> ClEntity {
        let mut e = ClEntity {
            index: self.playernum + 1,
            number: self.playernum + 1,
            entity_type: ET_NORMAL,
            modelindex: self.hud.viewmodel_index,
            is_viewent: true,
            sequence: self.weaponseq,
            animtime: self.viewent_animtime,
            prevsequence: self.viewent_prevsequence,
            prevanimtime: self.viewent_prevanimtime,
            sequencetime: self.viewent_sequencetime,
            effects: self.viewent_effects,
            framerate: 1.0,
            scale: 1.0,
            renderamt: 255,
            rendercolor: [255, 255, 255],
            ..Default::default()
        };
        e.active = true;
        e
    }

    /// `V_SetupRefDef` кусок про viewmodel (cl_view.c:44-49):
    /// modelindex := predicted.viewmodel, number/index := playernum+1,
    /// entityType=ET_NORMAL. `modelindex` берём из HudState (куда его
    /// кладёт мод при смене оружия); origin/angles НЕ трогаем — их ставит
    /// `setup_viewent_frame` из refdef камеры интегратора.
    pub fn setup_viewent(&mut self) -> ClEntity {
        self.viewent_entity()
    }

    /// Гейты `R_DrawViewModel` (gl_studio.c:3724-3746), дословно:
    /// `thirdperson || health<=0 || viewentity != playernum+1` → false;
    /// `!Mod_Extradata(viewent.model)` → false; `r_drawviewmodel==0` → false.
    /// `has_model` — интегратор передаёт `header` загружен (Mod_Handle!=NULL).
    pub fn viewmodel_visible(&self, has_model: bool, draw_viewmodel_cfg: bool) -> bool {
        if !draw_viewmodel_cfg { return false; }
        if self.thirdperson || self.hud.health <= 0 { return false; }
        if self.refdef_viewentity != self.playernum + 1 { return false; }
        if !has_model { return false; }
        true
    }

    /// Кадовая подготовка viewmodel-сущности для `draw_studio_entity`:
    /// `R_DrawViewModel` ставит `frame=0, framerate=1, scale=1,
    /// animtime=weaponstarttime(или time), sequence=weaponseq`, а
    /// `R_DrawStudioModelInternal` для viewent форсит `m_fDoInterp=true`.
    /// Origin/angles — refdef камеры (vieworg/viewangles): viewmodel в C
    /// рисуется в мировых координатах камеры; тест с origin=0 — частный
    /// случай. Возвращает готовый `ClEntity` (is_viewent=true, origin задан).
    pub fn setup_viewent_frame(&mut self, origin: vec3_t, angles: vec3_t) -> ClEntity {
        if self.weaponstarttime == 0.0 { self.weaponstarttime = self.time; }
        if self.viewent_animtime == 0.0 { self.viewent_animtime = self.weaponstarttime; }
        let mut e = self.viewent_entity();
        e.origin = origin;
        e.angles = angles;
        e.frame = 0.0;
        e.framerate = 1.0;
        e.scale = 1.0;
        e.animtime = if self.viewent_animtime != 0.0 { self.viewent_animtime } else { self.weaponstarttime };
        e.sequence = self.weaponseq;
        e.prevsequence = self.viewent_prevsequence;
        e.prevanimtime = self.viewent_prevanimtime;
        e.sequencetime = self.viewent_sequencetime;
        e
    }

    /// Адаптер viewmodel-кадра в настоящий `w3_b023::EntityLite` (1:1 поля,
    /// без `modelindex` — его нет у цели; резолв модели по нему делает
    /// интегратор через `hud.viewmodel_index`). `attachment/player` —
    /// дефолты цели (у ClEntity их нет).
    pub fn viewent_to_entity_lite(e: &ClEntity) -> w3_b023::EntityLite {
        w3_b023::EntityLite {
            origin: e.origin,
            angles: e.angles,
            index: e.index,
            is_player: e.is_player,
            is_viewent: true,
            sequence: e.sequence,
            frame: e.frame,
            framerate: e.framerate,
            animtime: e.animtime,
            blending: e.blending,
            controller: e.controller,
            skin: e.skin,
            body: e.body,
            renderamt: e.renderamt,
            rendermode: e.rendermode,
            renderfx: e.renderfx,
            effects: e.effects,
            colormap: e.colormap,
            movetype: e.movetype,
            rendercolor: e.rendercolor,
            number: e.number,
            weaponmodel: e.weaponmodel,
            gaitsequence: e.gaitsequence,
            prevorigin: e.prevorigin,
            prevangles: e.prevangles,
            prevanimtime: e.prevanimtime,
            prevframe: e.prevframe,
            prevcontroller: e.prevcontroller,
            prevblending: e.prevblending,
            prevseqblending: [e.prevblending[0], e.prevblending[1]],
            prevsequence: e.prevsequence,
            sequencetime: e.sequencetime,
            ..Default::default()
        }
    }
}

// ============================== LIVE CLIENT DLL ==============================
// Порт `CL_LoadProgs` (cl_game.c:3996) по-настоящему: dlopen настоящей
// client*.so (w3_b081), резолв `cdll_exports`/`cdll_new_exports` по именам,
// вызов `Initialize(&gEngfuncs, CLDLL_INTERFACE_VERSION)` (cl_game.c:4085).
// Зеркало серверного пути W2-B070 (`probe_game_dll`/`handshake_live_game_dll`).
// Экспорт `F` (single-callback, org-DLL) C пробует первым; именной путь для
// клиентских DLL тоже валиден (Initialize/HUD_* экспортируются по именам) —
// здесь идём именным путём, `F`-путь остаётся следующим чанком.

/// Слов в `cl_enginefunc_t` (cdll_int.h:116-304): 128 функций + 6 API-указателей.
pub const CL_ENGFUNC_WORDS: usize = 134;

/// Индекс `pfnGetScreenInfo` в `cl_enginefunc_t`.
pub const CL_SLOT_GET_SCREEN_INFO: usize = 12;
/// Индексы float/double-возвращающих слотов (xmm0 должен быть валиден):
/// GetCvarFloat=15, GetClientMaxspeed=46, GetClientTime=54, RandomFloat=67,
/// GetClientOldTime=105, GetGravity=106, Sys_FloatTime(double)=125.
pub const CL_FLOAT_SLOTS: [usize; 6] = [15, 46, 54, 67, 105, 106];
pub const CL_DOUBLE_SLOT: usize = 125;
/// Диапазон API-указателей (pTriAPI..pVoiceTweak, cdll_int.h:228-233).
pub const CL_API_SLOTS: std::ops::RangeInclusive<usize> = 82..=87;

/// Критичные экспорты client.dll (`cdll_exports`, cl_game.c:52-92) без NULL-терминатора.
pub const CDLL_EXPORTS: [&str; 37] = [
    "Initialize", "HUD_VidInit", "HUD_Init", "HUD_Shutdown", "HUD_Redraw",
    "HUD_UpdateClientData", "HUD_Reset", "HUD_PlayerMove", "HUD_PlayerMoveInit",
    "HUD_PlayerMoveTexture", "HUD_ConnectionlessPacket", "HUD_GetHullBounds",
    "HUD_Frame", "HUD_PostRunCmd", "HUD_Key_Event", "HUD_AddEntity",
    "HUD_CreateEntities", "HUD_StudioEvent", "HUD_TxferLocalOverrides",
    "HUD_ProcessPlayerState", "HUD_TxferPredictionData", "HUD_TempEntUpdate",
    "HUD_DrawNormalTriangles", "HUD_DrawTransparentTriangles", "HUD_GetUserEntity",
    "Demo_ReadBuffer", "CAM_Think", "CL_IsThirdPerson", "CL_CameraOffset",
    "CL_CreateMove", "IN_ActivateMouse", "IN_DeactivateMouse", "IN_MouseEvent",
    "IN_Accumulate", "IN_ClearStates", "V_CalcRefdef", "KB_Find",
];

/// Опциональные экспорты (`cdll_new_exports`, cl_game.c:95-108).
pub const CDLL_NEW_EXPORTS: [&str; 10] = [
    "HUD_GetStudioModelInterface", "HUD_DirectorMessage", "HUD_VoiceStatus",
    "HUD_ChatInputPosition", "HUD_GetRenderInterface", "HUD_GetPlayerTeam",
    "HUD_ClipMoveToEntity", "IN_ClientTouchEvent", "IN_ClientMoveEvent",
    "IN_ClientLookEvent",
];

/// Результат dlopen-пробы client DLL.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClientDllProbe {
    /// Реально открытый путь (после amd64-фолбэка — он же).
    pub path: String,
    /// Хэндл `dlopen` (w3_b081), 0 = закрыта.
    pub handle: usize,
    /// Найденные критичные экспорты (имена, порядок C-таблицы).
    pub present: Vec<String>,
    /// Отсутствующие критичные экспорты.
    pub missing_critical: Vec<String>,
    /// Найденные опциональные экспорты.
    pub present_new: Vec<String>,
    /// Имя -> адрес символа в DLL.
    pub export_addrs: std::collections::HashMap<String, usize>,
}

/// Стаб-буфер, который возвращают нейтральные слоты: указатель на него
/// валиден и как `char*` (sscanf в Initialize org-DLL это ест), и как
/// `cvar_t*` (пишутся поля в пределах 1024 байт), и как API-структуры.
/// Первые три int: iSize=532/800/600 — как SCREENINFO в C-пробе.
static mut CL_STUB_BUF: [u8; 1024] = {
    let mut b = [0u8; 1024];
    b[0] = 0x14;
    b[1] = 0x02;
    b[4] = 0x20;
    b[5] = 0x03;
    b[8] = 0x58;
    b[9] = 0x02;
    b
};

fn cl_stub_buf_addr() -> usize {
    std::ptr::addr_of!(CL_STUB_BUF) as *const u8 as usize
}

/// Нейтральный стаб: возвращает указатель на [`CL_STUB_BUF`] (любые лишние
/// аргументы вызывающего SysV игнорируются).
extern "C" fn cl_stub_ret_buf() -> *const u8 {
    std::ptr::addr_of!(CL_STUB_BUF) as *const u8
}
extern "C" fn cl_stub_ret_f32() -> f32 {
    0.0
}
extern "C" fn cl_stub_ret_f64() -> f64 {
    0.0
}
/// `pfnGetScreenInfo`: заполняет SCREENINFO и возвращает 1 (как C).
extern "C" fn cl_stub_screen_info(pscrinfo: *mut SCREENINFO) -> i32 {
    if !pscrinfo.is_null() {
        let mut info = SCREENINFO::default();
        info.iSize = std::mem::size_of::<SCREENINFO>() as i32;
        info.iWidth = 800;
        info.iHeight = 600;
        unsafe { std::ptr::write(pscrinfo, info) };
    }
    1
}

extern "C" fn cl_stub_ret_zero() -> i32 {
    0
}

/// Стаб-структуры API-слотов (pTriAPI/pEfxAPI/pEventAPI/pDemoAPI/pNetAPI/
/// pVoiceTweak): клиент держит указатель и зовёт поля напрямую
/// (напр. `pEventAPI->EV_IsLocal` в scoreboard Init) — голый буфер с
/// нулями роняет вызовом по NULL. У tri/efx/event первое слово — `version`
/// (ставим 1), остальные поля — [`cl_stub_ret_zero`]. Структуры текут на
/// весь процесс (клиент копирует только таблицу указателей наружу).
fn client_api_stub_addr(slot: usize) -> usize {
    let zero = cl_stub_ret_zero as *const () as usize;
    let mut v = vec![zero; 80];
    if slot <= 2 {
        v[0] = 1; // version: triangleapi/efx/event
    }
    Box::leak(v.into_boxed_slice()).as_mut_ptr() as usize
}

/// Нейтральная таблица `cl_enginefunc_t` для первого хендшейка
/// (Initialize): все слоты — стабы выше; API-слоты указывают на
/// стаб-структуры [`client_api_stub_addr`] (клиент копирует таблицу
/// целиком, голый буфер там роняет org-DLL в HUD_Init).
pub fn build_client_engfuncs_stub_table() -> Box<[usize; CL_ENGFUNC_WORDS]> {
    let mut t = Box::new([cl_stub_ret_buf as *const () as usize; CL_ENGFUNC_WORDS]);
    for &i in &CL_FLOAT_SLOTS {
        t[i] = cl_stub_ret_f32 as *const () as usize;
    }
    t[CL_DOUBLE_SLOT] = cl_stub_ret_f64 as *const () as usize;
    t[CL_SLOT_GET_SCREEN_INFO] = cl_stub_screen_info as *const () as usize;
    for i in CL_API_SLOTS {
        t[i] = client_api_stub_addr(i - 82);
    }
    t
}

/// `COM_ParseFile` (engine/common/common.c:31) — верный токенизатор:
/// пропуск пробелов/`//`-комментариев, quoted-строки с `\"`, одиночные
/// `{ } ( ) \\' ,`, обычные слова до пробела/спецсимвола. Возвращает
/// указатель после токена или NULL в конце данных. Пишет в `token`
/// (включая завершающий ноль) — буфер вызывающего, как в C.
pub unsafe fn com_parse_file(data: *mut u8, token: *mut u8) -> *mut u8 {
    if token.is_null() {
        return std::ptr::null_mut();
    }
    *token = 0;
    if data.is_null() {
        return std::ptr::null_mut();
    }
    let mut p = data;
    let mut len = 0usize;
    loop {
        // skip whitespace + // comments
        let c = loop {
            let c = unsafe { *p };
            if c <= b' ' {
                if c == 0 {
                    return std::ptr::null_mut();
                }
                p = unsafe { p.add(1) };
            } else {
                break c;
            }
        };
        if c == b'/' && unsafe { *p.add(1) } == b'/' {
            while unsafe { *p } != 0 && unsafe { *p } != b'\n' {
                p = unsafe { p.add(1) };
            }
            continue;
        }
        if c == b'"' {
            p = unsafe { p.add(1) };
            loop {
                let c = unsafe { *p };
                if c == 0 {
                    unsafe { *token.add(len) = 0 };
                    return p;
                }
                p = unsafe { p.add(1) };
                if c == b'\\' && unsafe { *p } == b'"' {
                    unsafe { *token.add(len) = b'"' };
                    len += 1;
                    p = unsafe { p.add(1) };
                    continue;
                }
                if c == b'"' {
                    unsafe { *token.add(len) = 0 };
                    return p;
                }
                unsafe { *token.add(len) = c };
                len += 1;
            }
        }
        if matches!(c, b'{' | b'}' | b')' | b'(' | b'\'' | b',') {
            unsafe { *token.add(len) = c };
            len += 1;
            unsafe { *token.add(len) = 0 };
            return unsafe { p.add(1) };
        }
        // regular word (C do-while: первый символ уже прочитан)
        let mut c = c;
        loop {
            unsafe { *token.add(len) = c };
            p = unsafe { p.add(1) };
            len += 1;
            c = unsafe { *p };
            if matches!(c, b'{' | b'}' | b')' | b'(' | b'\'' | b',') {
                break;
            }
            if c <= b' ' {
                break;
            }
        }
        unsafe { *token.add(len) = 0 };
        return p;
    }
}

/// Версия render-интерфейса, которую ждёт org CS client
/// (`HUD_GetRenderInterface`: `cmp $0x25` в бинаре). ВНИМАНИЕ: заголовок
/// FWGS (`common/render_api.h`) говорит 35 — репозиторный C-движок с этой
/// DLL получил бы отказ; живой клиент требует 37.
pub const CL_RENDER_INTERFACE_VERSION_ORG: i32 = 37;

/// Кандидаты путей client DLL: прямой путь/имя с относительным путём —
/// как есть + `_amd64.so`-вариант; голое имя ("client") — `<gamedir>/cl_dlls/`
/// с `.so` и `_amd64.so` (зеркало серверного фолбэка W2-B070: 32-бит
/// `client.so` 64-бит процесс не грузит).
pub fn client_dll_candidates(gamedir: &str, name: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if name.starts_with('/') || name.contains('/') {
        out.push(name.to_string());
        if let Some(stripped) = name.strip_suffix(".so") {
            out.push(format!("{}_amd64.so", stripped));
        }
    } else {
        let base = name.strip_suffix(".so").unwrap_or(name);
        let dir = if gamedir.is_empty() {
            "cl_dlls".to_string()
        } else {
            format!("{}/cl_dlls", gamedir.trim_end_matches('/'))
        };
        out.push(format!("{}/{}.so", dir, base));
        out.push(format!("{}/{}_amd64.so", dir, base));
    }
    out
}

impl ClGame {
    /// Реальная проба client DLL (`CL_LoadProgs` до `Initialize`):
    /// dlopen первого загружаемого кандидата из [`client_dll_candidates`],
    /// резолв обеих таблиц экспортов по именам. Функции DLL НЕ вызываются;
    /// `h_instance=true` только при живом хэндле.
    pub fn probe_client_dll(&mut self, gamedir: &str, name: &str) -> Result<ClientDllProbe, String> {
        if let Some(old) = self.client_dll_probe.take() {
            if old.handle != 0 {
                w3_b081::dlclose_native(old.handle);
            }
        }
        self.client_dll_initialized = false;
        self.client_engfuncs = None;
        self.client_render_api = None;
        self.client_draw_funcs = None;
        self.client_render_api_ready = false;
        let cands = client_dll_candidates(gamedir, name);
        let mut handle = 0usize;
        let mut used = String::new();
        let mut last_err = String::new();
        for c in &cands {
            if !std::path::Path::new(c).is_file() {
                continue;
            }
            handle = w3_b081::dlopen_native(c);
            if handle != 0 {
                used = c.clone();
                break;
            }
            last_err = w3_b081::dlerror_native();
        }
        if handle == 0 {
            let err = format!(
                "CL_LoadProgs: can't load client dll {:?}: {}",
                cands,
                if last_err.is_empty() { "no candidate file".to_string() } else { last_err }
            );
            self.last_host_error = Some(err.clone());
            return Err(err);
        }
        let mut probe = ClientDllProbe { path: used, handle, ..Default::default() };
        for n in CDLL_EXPORTS.iter().chain(CDLL_NEW_EXPORTS.iter()) {
            let a = w3_b081::dlsym_native(handle, n);
            if a != 0 {
                probe.export_addrs.insert((*n).to_string(), a);
            }
        }
        for n in CDLL_EXPORTS {
            if probe.export_addrs.contains_key(n) {
                probe.present.push(n.to_string());
            } else {
                probe.missing_critical.push(n.to_string());
            }
        }
        for n in CDLL_NEW_EXPORTS {
            if probe.export_addrs.contains_key(n) {
                probe.present_new.push(n.to_string());
            }
        }
        self.dll_funcs_present = probe.present.iter().cloned().collect();
        self.h_instance = true;
        self.client_dll_probe = Some(probe.clone());
        Ok(probe)
    }

    /// Живой хендшейк client DLL: `Initialize(&gEngfuncs, CLDLL_INTERFACE_VERSION)`
    /// (cl_game.c:4085) на нейтральной стаб-таблице. Успех = DLL вернула
    /// ненулевое; `client_dll_initialized=true`, таблица живёт в
    /// `client_engfuncs` (клиент копирует её memcpy'ем в свою g_eng).
    /// `pfnInit`/`HUD_Init` НЕ вызываются — им нужны живые тела слотов.
    pub fn handshake_client_dll(&mut self) -> Result<bool, String> {
        if self.client_dll_initialized {
            return Ok(true);
        }
        let addr = self
            .client_dll_probe
            .as_ref()
            .and_then(|p| p.export_addrs.get("Initialize"))
            .copied()
            .unwrap_or(0);
        if addr == 0 {
            let err = "CL_LoadProgs: no Initialize export (probe first / named exports absent)\n".to_string();
            self.last_host_error = Some(err.clone());
            return Err(err);
        }
        // Не перезаписывать таблицу, если интегратор уже установил её
        // (живые тела ДО Initialize: org memcpy'ит таблицу в свою копию
        // внутри Initialize и тут же зовёт Game_HookEvents по ней).
        if self.client_engfuncs.is_none() {
            self.client_engfuncs = Some(build_client_engfuncs_stub_table());
        }
        let table_ptr = self.client_engfuncs.as_ref().expect("just set").as_ptr();
        let init_fn: unsafe extern "C" fn(*const usize, i32) -> i32 =
            unsafe { std::mem::transmute(addr) };
        // SAFETY: addr — живой dlopen из probe_client_dll; библиотека не
        // закрывается до следующей пробы; таблица в Box внутри self.
        let r = unsafe { init_fn(table_ptr, CLDLL_INTERFACE_VERSION) };
        if r == 0 {
            let err = "CL_LoadProgs: can't init client API (Initialize returned 0)\n".to_string();
            self.last_host_error = Some(err.clone());
            return Err(err);
        }
        self.client_dll_initialized = true;
        Ok(true)
    }

    /// `R_InitRenderAPI` (gl_rmain.c:1711): `HUD_GetRenderInterface(37,
    /// &render_api, &draw_funcs)` — клиент memcpy'ит свои 0x210 байт
    /// render-функций в нашу структуру и заполняет draw-колбэки. Без этого
    /// `gRenderAPI` в клиенте пуст и HUD_Init падает на первом GL_LoadTexture.
    /// Наша структура до вызова заполнена нулевыми стабами (запас на поля
    /// за пределами клиентских 0x210 байт).
    pub fn get_render_interface(&mut self) -> Result<bool, String> {
        if self.client_render_api_ready {
            return Ok(true);
        }
        let addr = self
            .client_dll_probe
            .as_ref()
            .and_then(|p| p.export_addrs.get("HUD_GetRenderInterface"))
            .copied()
            .unwrap_or(0);
        if addr == 0 {
            return Ok(false); // экспорт опционален (cdll_new_exports)
        }
        self.client_render_api =
            Some(Box::new([cl_stub_ret_zero as *const () as usize; 132]));
        self.client_draw_funcs = Some(Box::new([0u8; 1024]));
        let rp = self
            .client_render_api
            .as_mut()
            .expect("just set")
            .as_mut_ptr();
        let dp = self
            .client_draw_funcs
            .as_ref()
            .expect("just set")
            .as_ptr();
        let f: unsafe extern "C" fn(i32, *mut usize, *const u8) -> i32 =
            unsafe { std::mem::transmute(addr) };
        // SAFETY: addr — живой dlopen; структуры в Box внутри self.
        let r = unsafe { f(CL_RENDER_INTERFACE_VERSION_ORG, rp, dp) };
        self.client_render_api_ready = r != 0;
        Ok(self.client_render_api_ready)
    }

    /// `HUD_GetHullBounds(hullnum, mins, maxs)` (cdll_exp.h): клиент
    /// сообщает халлы мода. Возвращает true, если экспортирован.
    pub fn dll_get_hull_bounds(&mut self, hullnum: i32, mins: &mut vec3_t, maxs: &mut vec3_t) -> bool {
        let addr = self
            .client_dll_probe
            .as_ref()
            .and_then(|p| p.export_addrs.get("HUD_GetHullBounds"))
            .copied()
            .unwrap_or(0);
        if addr == 0 {
            return false;
        }
        let f: unsafe extern "C" fn(i32, *mut f32, *mut f32) -> i32 =
            unsafe { std::mem::transmute(addr) };
        let r = unsafe { f(hullnum, mins.as_mut_ptr(), maxs.as_mut_ptr()) };
        r != 0
    }

    /// `CL_CreateMove(frametime, cmd, active)` (cdll_exp.h:39): клиент
    /// заполняет usercmd из ввода. Возвращает true при живом экспорте.
    pub fn dll_create_move(&mut self, frametime: f32, cmd: &mut UsercmdFfi, active: bool) -> bool {
        let addr = self
            .client_dll_probe
            .as_ref()
            .and_then(|p| p.export_addrs.get("CL_CreateMove"))
            .copied()
            .unwrap_or(0);
        if addr == 0 {
            return false;
        }
        let f: unsafe extern "C" fn(f32, *mut UsercmdFfi, i32) =
            unsafe { std::mem::transmute(addr) };
        // SAFETY: addr — живой dlopen; cmd — стековая структура вызывающего.
        unsafe { f(frametime, cmd as *mut UsercmdFfi, active as i32) };
        true
    }

    /// `HUD_PlayerMoveInit(pmove)` (cdll_exp.h:32).
    pub fn dll_player_move_init(&mut self) -> bool {
        let addr = self
            .client_dll_probe
            .as_ref()
            .and_then(|p| p.export_addrs.get("HUD_PlayerMoveInit"))
            .copied()
            .unwrap_or(0);
        let pm_ptr = self
            .client_pmove
            .as_ref()
            .map(|b| b.as_ref() as *const PlayermoveFfi as *mut std::ffi::c_void)
            .unwrap_or(std::ptr::null_mut());
        if addr == 0 || pm_ptr.is_null() {
            return false;
        }
        let f: unsafe extern "C" fn(*mut std::ffi::c_void) =
            unsafe { std::mem::transmute(addr) };
        unsafe { f(pm_ptr) };
        true
    }

    /// Вызов экспорта `HUD_Init` (dllFuncs.pfnInit, cl_game.c:4122).
    /// Предусловие: живые тела слотов установлены интегратором
    /// (W2-B019 `install_live_client_engfuncs`) и render-интерфейс получен.
    pub fn dll_hud_init(&mut self) -> bool {
        let addr = self
            .client_dll_probe
            .as_ref()
            .and_then(|p| p.export_addrs.get("HUD_Init"))
            .copied()
            .unwrap_or(0);
        if addr == 0 {
            return false;
        }
        let f: unsafe extern "C" fn() = unsafe { std::mem::transmute(addr) };
        // SAFETY: addr — живой dlopen; таблица/структуры живы в self.
        unsafe { f() };
        true
    }

    /// Патч приватных копий таблицы в DLL живыми телами: org держит копию
    /// в символе `gEngfuncs` (memcpy в Initialize), хак-обёртка — указатель
    /// на нашу таблицу в `g_eng` (своей копии нет, патчить нечего) и
    /// загружает org отдельным dlopen со СВОЕЙ копией `gEngfuncs` —
    /// указатель на неё обёртка нигде не публикует, поэтому патч org-копии
    /// делаем по найденному `gEngfuncs` (org-модуль может быть загружен и
    /// патчинг host-таблицы org не видит).
    pub fn patch_dll_copies(&mut self, bodies: &[usize; CL_ENGFUNC_WORDS]) {
        let handle = self.client_dll_probe.as_ref().map(|p| p.handle).unwrap_or(0);
        if handle == 0 {
            return;
        }
        // gEngfuncs: символ-таблица (org). Патчим только если НЕ совпадает
        // с нашей host-таблицей (иначе уже патчено install'ом хоста).
        let ours = self
            .client_engfuncs
            .as_ref()
            .map(|t| t.as_ptr() as usize)
            .unwrap_or(0);
        let g = w3_b081::dlsym_native(handle, "gEngfuncs");
        if g != 0 && g != ours {
            let copy = unsafe {
                std::slice::from_raw_parts_mut(g as *mut usize, CL_ENGFUNC_WORDS)
            };
            copy.copy_from_slice(bodies);
        }
        // g_eng: указатель на host-таблицу (хак-обёртка). Если указывает
        // не на нашу таблицу — это чужая копия, патчим её содержимое.
        let ge = w3_b081::dlsym_native(handle, "g_eng");
        if ge != 0 {
            let cur = unsafe { *(ge as *const usize) };
            if cur != 0 && cur != ours {
                let copy = unsafe {
                    std::slice::from_raw_parts_mut(cur as *mut usize, CL_ENGFUNC_WORDS)
                };
                copy.copy_from_slice(bodies);
            }
        }
    }

    /// Закрыть client DLL: сбросить пробу/таблицу, закрыть хэндл.
    pub fn unload_client_dll(&mut self) {
        if let Some(p) = self.client_dll_probe.take() {
            if p.handle != 0 {
                w3_b081::dlclose_native(p.handle);
            }
        }
        self.client_engfuncs = None;
        self.client_dll_initialized = false;
        self.client_render_api = None;
        self.client_draw_funcs = None;
        self.client_render_api_ready = false;
        self.h_instance = false;
        self.dll_funcs_present.clear();
    }
}




