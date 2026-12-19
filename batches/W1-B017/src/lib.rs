//! Port of `xash3d/common/hltv.h` (64 lines).
//!
//! Only `#define` constants in the original header -- no structs, enums,
//! functions, or function pointers. Values preserved exactly; typed
//! [`i32`] to match the C `int` literals / shifts.
//!
//! No dependencies.

// --- HLTV client types ---

/// Client is a normal HL client (default). (`0`)
pub const TYPE_CLIENT: i32 = 0;
/// Client is another proxy. (`1`)
pub const TYPE_PROXY: i32 = 1;
/// Client is a commentator. (`3`; note: `2` is unused in C)
pub const TYPE_COMMENTATOR: i32 = 3;
/// Client is a demo file. (`4`)
pub const TYPE_DEMO: i32 = 4;

// --- Sub-commands of `svc_hltv` ---

/// Tells client that he's a spectator and will get director commands. (`0`)
pub const HLTV_ACTIVE: i32 = 0;
/// Send status infos about proxy. (`1`)
pub const HLTV_STATUS: i32 = 1;
/// Tell client to listen to a multicast stream. (`2`)
pub const HLTV_LISTEN: i32 = 2;

// --- Sub-commands of `svc_director` ---

/// NULL director command. (`0`)
pub const DRC_CMD_NONE: i32 = 0;
/// Start director mode. (`1`)
pub const DRC_CMD_START: i32 = 1;
/// Informs about director command. (`2`)
pub const DRC_CMD_EVENT: i32 = 2;
/// Switches camera modes. (`3`)
pub const DRC_CMD_MODE: i32 = 3;
/// Sets camera registers. (`4`)
pub const DRC_CMD_CAMERA: i32 = 4;
/// Sets time scale. (`5`)
pub const DRC_CMD_TIMESCALE: i32 = 5;
/// Send HUD centerprint. (`6`)
pub const DRC_CMD_MESSAGE: i32 = 6;
/// Plays a particular sound. (`7`)
pub const DRC_CMD_SOUND: i32 = 7;
/// Status info about broadcast. (`8`)
pub const DRC_CMD_STATUS: i32 = 8;
/// Banner file name for HLTV gui. (`9`)
pub const DRC_CMD_BANNER: i32 = 9;
/// Like the normal `svc_stufftext` but as director command. (`10`)
pub const DRC_CMD_STUFFTEXT: i32 = 10;
/// Chase a certain player. (`11`)
pub const DRC_CMD_CHASE: i32 = 11;
/// View player through own eyes. (`12`)
pub const DRC_CMD_INEYE: i32 = 12;
/// Show overview map. (`13`)
pub const DRC_CMD_MAP: i32 = 13;
/// Define camera waypoint. (`14`)
pub const DRC_CMD_CAMPATH: i32 = 14;
/// Start moving camera, internal message. (`15`)
pub const DRC_CMD_WAYPOINTS: i32 = 15;

/// Last director command (`DRC_CMD_WAYPOINTS`). (`15`)
pub const DRC_CMD_LAST: i32 = 15;

// --- HLTV_EVENT event flags ---

/// Priorities between 0 and 15 (15 most important). (`0x0F`)
pub const DRC_FLAG_PRIO_MASK: i32 = 0x0F;
/// (`1 << 4`)
pub const DRC_FLAG_SIDE: i32 = 1 << 4;
/// Is a dramatic scene. (`1 << 5`)
pub const DRC_FLAG_DRAMATIC: i32 = 1 << 5;
/// Would look good in SloMo. (`1 << 6`)
pub const DRC_FLAG_SLOWMOTION: i32 = 1 << 6;
/// Player is doing something (reload/defuse bomb etc). (`1 << 7`)
pub const DRC_FLAG_FACEPLAYER: i32 = 1 << 7;
/// Is an introduction scene. (`1 << 8`)
pub const DRC_FLAG_INTRO: i32 = 1 << 8;
/// Is a final scene. (`1 << 9`)
pub const DRC_FLAG_FINAL: i32 = 1 << 9;
/// Don't randomize event data. (`1 << 10`)
pub const DRC_FLAG_NO_RANDOM: i32 = 1 << 10;

// --- DRC_CMD_WAYPOINT flags ---

/// End with speed 0.0. (`1`)
pub const DRC_FLAG_STARTPATH: i32 = 1;
/// Start with speed 0.0. (`2`)
pub const DRC_FLAG_SLOWSTART: i32 = 2;
/// End with speed 0.0. (`4`)
pub const DRC_FLAG_SLOWEND: i32 = 4;
