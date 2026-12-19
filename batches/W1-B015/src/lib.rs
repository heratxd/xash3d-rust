//! Port of `xash3d/common/event_flags.h` (45 lines).
//!
//! Bit positions and values preserved exactly from the C `#define`s:
//! each `FEV_*` is `(1 << n)` for `n` in `0..=6`.
//!
//! No dependencies, types, enums, or functions in the original header --
//! only the seven flag constants below (typed `u32` instead of C `int`).

/// Skip local host for event send. (`1 << 0`)
pub const FEV_NOTHOST: u32 = 1 << 0;

/// Send the event reliably. You must specify origin and angles and use
/// `PLAYBACK_EVENT_FULL` for this to work correctly on the server for
/// anything depending on event origin/angles. (`1 << 1`)
pub const FEV_RELIABLE: u32 = 1 << 1;

/// Don't restrict to PAS/PVS, send to everybody on the server. (`1 << 2`)
pub const FEV_GLOBAL: u32 = 1 << 2;

/// If this client already has one of these events in its queue, update it
/// instead of sending a duplicate. (`1 << 3`)
pub const FEV_UPDATE: u32 = 1 << 3;

/// Only send to entity specified as the invoker. (`1 << 4`)
pub const FEV_HOSTONLY: u32 = 1 << 4;

/// Only send if the event was created on the server. (`1 << 5`)
pub const FEV_SERVER: u32 = 1 << 5;

/// Only issue event client side (from shared code). (`1 << 6`)
pub const FEV_CLIENT: u32 = 1 << 6;
