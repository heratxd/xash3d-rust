//! Порт `xash3d/common/entity_types.h` — типы сущностей.
//!
//! Оригинал содержит только object-like `#define`-константы типа
//! сущности (`entityState_t.entityType`, поле типа C `int`); структур,
//! enum'ов, typedef'ов и функций в нём нет. Каждая C-константа
//! перенесена как `pub const NAME: i32` с точным значением и C-именем
//! в doc-комментарии. Include guard `ENTITY_TYPES_H` не перенесён.

#![forbid(unsafe_code)]

/// C: `ET_NORMAL`
pub const ET_NORMAL: i32 = 0;
/// C: `ET_PLAYER`
pub const ET_PLAYER: i32 = 1;
/// C: `ET_TEMPENTITY`
pub const ET_TEMPENTITY: i32 = 2;
/// C: `ET_BEAM`
pub const ET_BEAM: i32 = 3;
/// C: `ET_FRAGMENTED` — BMODEL or SPRITE that was split across BSP nodes
pub const ET_FRAGMENTED: i32 = 4;
