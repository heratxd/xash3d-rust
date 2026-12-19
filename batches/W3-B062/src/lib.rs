//! Port of `libmpg/mpeghead.h` (63 lines): MPEG audio frame-header
//! bit masks and field-extraction helpers.
//!
//! Original C macros extracted fields from a 32-bit header word `h`.
//! Rust has no bit-fields/mask macros here, so each `HDR_*_VAL(h)`
//! macro is mirrored as a `const fn hdr_*_val(h: u32) -> u32`
//! performing exactly `(h & MASK) >> SHIFT`.
//! `HDR_FREE_FORMAT(head)` (`!(head & HDR_BITRATE)`) is mirrored as
//! `hdr_free_format`, returning `bool` (`head & HDR_BITRATE == 0`).

/// `HDR_SYNC` — sync bits mask (`0xffe00000`).
pub const HDR_SYNC: u32 = 0xffe0_0000;
/// `HDR_VERSION` — version bits mask (`0x00180000`).
pub const HDR_VERSION: u32 = 0x0018_0000;
/// `HDR_LAYER` — layer bits mask (`0x00060000`).
pub const HDR_LAYER: u32 = 0x0006_0000;
/// `HDR_CRC` — CRC-protect bit mask (`0x00010000`).
pub const HDR_CRC: u32 = 0x0001_0000;
/// `HDR_BITRATE` — bitrate index bits mask (`0x0000f000`).
pub const HDR_BITRATE: u32 = 0x0000_f000;
/// `HDR_SAMPLERATE` — sampling-rate bits mask (`0x00000c00`).
pub const HDR_SAMPLERATE: u32 = 0x0000_0c00;
/// `HDR_PADDING` — padding bit mask (`0x00000200`).
pub const HDR_PADDING: u32 = 0x0000_0200;
/// `HDR_PRIVATE` — private bit mask (`0x00000100`).
pub const HDR_PRIVATE: u32 = 0x0000_0100;
/// `HDR_CHANNEL` — channel-mode bits mask (`0x000000c0`).
pub const HDR_CHANNEL: u32 = 0x0000_00c0;
/// `HDR_CHANEX` — mode-extension bits mask (`0x00000030`).
pub const HDR_CHANEX: u32 = 0x0000_0030;
/// `HDR_COPYRIGHT` — copyright bit mask (`0x00000008`).
pub const HDR_COPYRIGHT: u32 = 0x0000_0008;
/// `HDR_ORIGINAL` — original bit mask (`0x00000004`).
pub const HDR_ORIGINAL: u32 = 0x0000_0004;
/// `HDR_EMPHASIS` — emphasis bits mask (`0x00000003`).
pub const HDR_EMPHASIS: u32 = 0x0000_0003;

/// `HDR_SYNC_VAL(h)` — `((h & HDR_SYNC) >> 21)`.
pub const fn hdr_sync_val(h: u32) -> u32 {
    (h & HDR_SYNC) >> 21
}
/// `HDR_VERSION_VAL(h)` — `((h & HDR_VERSION) >> 19)`.
pub const fn hdr_version_val(h: u32) -> u32 {
    (h & HDR_VERSION) >> 19
}
/// `HDR_LAYER_VAL(h)` — `((h & HDR_LAYER) >> 17)`.
pub const fn hdr_layer_val(h: u32) -> u32 {
    (h & HDR_LAYER) >> 17
}
/// `HDR_CRC_VAL(h)` — `((h & HDR_CRC) >> 16)`.
pub const fn hdr_crc_val(h: u32) -> u32 {
    (h & HDR_CRC) >> 16
}
/// `HDR_BITRATE_VAL(h)` — `((h & HDR_BITRATE) >> 12)`.
pub const fn hdr_bitrate_val(h: u32) -> u32 {
    (h & HDR_BITRATE) >> 12
}
/// `HDR_SAMPLERATE_VAL(h)` — `((h & HDR_SAMPLERATE) >> 10)`.
pub const fn hdr_samplerate_val(h: u32) -> u32 {
    (h & HDR_SAMPLERATE) >> 10
}
/// `HDR_PADDING_VAL(h)` — `((h & HDR_PADDING) >> 9)`.
pub const fn hdr_padding_val(h: u32) -> u32 {
    (h & HDR_PADDING) >> 9
}
/// `HDR_PRIVATE_VAL(h)` — `((h & HDR_PRIVATE) >> 8)`.
pub const fn hdr_private_val(h: u32) -> u32 {
    (h & HDR_PRIVATE) >> 8
}
/// `HDR_CHANNEL_VAL(h)` — `((h & HDR_CHANNEL) >> 6)`.
pub const fn hdr_channel_val(h: u32) -> u32 {
    (h & HDR_CHANNEL) >> 6
}
/// `HDR_CHANEX_VAL(h)` — `((h & HDR_CHANEX) >> 4)`.
pub const fn hdr_chanex_val(h: u32) -> u32 {
    (h & HDR_CHANEX) >> 4
}
/// `HDR_COPYRIGHT_VAL(h)` — `((h & HDR_COPYRIGHT) >> 3)`.
pub const fn hdr_copyright_val(h: u32) -> u32 {
    (h & HDR_COPYRIGHT) >> 3
}
/// `HDR_ORIGINAL_VAL(h)` — `((h & HDR_ORIGINAL) >> 2)`.
pub const fn hdr_original_val(h: u32) -> u32 {
    (h & HDR_ORIGINAL) >> 2
}
/// `HDR_EMPHASIS_VAL(h)` — `((h & HDR_EMPHASIS) >> 0)`.
pub const fn hdr_emphasis_val(h: u32) -> u32 {
    (h & HDR_EMPHASIS) >> 0
}

/// `HDR_CMPMASK` — generic mask for telling if a header is somewhat
/// valid for the current stream (sync|version|layer|samplerate).
pub const HDR_CMPMASK: u32 = HDR_SYNC | HDR_VERSION | HDR_LAYER | HDR_SAMPLERATE;
/// `HDR_SAMEMASK` — stricter mask, for matching free-format headers
/// (sync|version|layer|bitrate|samplerate|channel|chanex).
pub const HDR_SAMEMASK: u32 =
    HDR_SYNC | HDR_VERSION | HDR_LAYER | HDR_BITRATE | HDR_SAMPLERATE | HDR_CHANNEL | HDR_CHANEX;
/// `HDR_SAMPMASK` — mask for changed sampling rate (version|samplerate).
pub const HDR_SAMPMASK: u32 = HDR_VERSION | HDR_SAMPLERATE;

/// `HDR_FREE_FORMAT(head)` — `!(head & HDR_BITRATE)`;
/// free-format headers have zero bitrate value.
pub const fn hdr_free_format(head: u32) -> bool {
    head & HDR_BITRATE == 0
}
