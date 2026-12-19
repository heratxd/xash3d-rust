//! Port of `xash3d/mainui/Color.h` (77 lines; `Color.cpp` is header-only
//! apart from the license banner — all logic lives in the header).
//!
//! `CColor` packs four bytes into one `u32`: byte 0 = blue, byte 1 = green,
//! byte 2 = red, byte 3 = alpha, i.e. `rgba = a<<24 | r<<16 | g<<8 | b`.
//! The C++ `const ColorWrap r,g,b,a` members are proxies holding a byte
//! number plus a reference to the owning `rgba`; in Rust they are returned
//! by [`CColor::r`]/[`CColor::g`]/[`CColor::b`]/[`CColor::a`] as
//! [`ColorWrap`]s borrowing `&mut self.rgba` (a self-referential struct
//! field is not expressible in safe Rust).

/// C++ `byte` (used for the stored byte number in `ColorWrap`).
/// DEDUP wave1: identical to canon `xtypes::byte` (`u8`) — local alias
/// removed, original public name `Byte` preserved via re-export alias.
pub use xtypes::byte as Byte;

/// Byte number of the blue channel (`b(0, rgba)` in C++).
pub const BYTE_B: u8 = 0;
/// Byte number of the green channel (`g(1, rgba)` in C++).
pub const BYTE_G: u8 = 1;
/// Byte number of the red channel (`r(2, rgba)` in C++).
pub const BYTE_R: u8 = 2;
/// Byte number of the alpha channel (`a(3, rgba)` in C++).
pub const BYTE_A: u8 = 3;

/// Read one channel byte out of a packed `rgba` word:
/// `(_rgba >> _byte * 8) & 0xff` from `ColorWrap::operator unsigned int()`.
pub fn color_channel(rgba: u32, byte: u8) -> u32 {
    assert!(byte <= 3, "ColorWrap byte number out of range: {byte}");
    (rgba >> (byte * 8)) & 0xff
}

/// Write one channel byte into a packed `rgba` word, mirroring
/// `ColorWrap::operator=`: the value is masked to `0xff` first and the
/// masked value is returned.
pub fn color_set_channel(rgba: &mut u32, byte: u8, value: u32) -> u32 {
    assert!(byte <= 3, "ColorWrap byte number out of range: {byte}");
    let value = value & 0xff;
    let shift = byte * 8;
    *rgba = (*rgba & !(0xffu32 << shift)) | (value << shift);
    value
}

/// Proxy for one byte channel of a [`CColor`]/packed `u32`, port of the
/// private nested `CColor::ColorWrap` (made `pub` here only because it is
/// returned from public methods; construct it via [`CColor::r`] etc.).
///
/// C++ assignment through the proxy touches only that byte of `rgba` —
/// notably it does **not** set `CColor::init` (see quirks on [`CColor`]).
#[derive(Debug)]
pub struct ColorWrap<'a> {
    byte: u8,
    rgba: &'a mut u32,
}

impl<'a> ColorWrap<'a> {
    /// `ColorWrap(int bytenum, unsigned int &rgba)` — `bytenum` must be
    /// 0..=3 (the C++ shift by `bytenum*8` is UB at >= 32).
    pub fn new(byte: u8, rgba: &'a mut u32) -> Self {
        assert!(byte <= 3, "ColorWrap byte number out of range: {byte}");
        ColorWrap { byte, rgba }
    }

    /// The byte number this proxy addresses (0..=3).
    pub fn byte(&self) -> u8 {
        self.byte
    }

    /// `operator unsigned int() const`: the current channel value.
    pub fn get(&self) -> u32 {
        color_channel(*self.rgba, self.byte)
    }

    /// `operator=(unsigned int)`: mask to `0xff`, store into this byte,
    /// other bytes preserved; returns the masked value.
    pub fn set(&mut self, value: u32) -> u32 {
        color_set_channel(self.rgba, self.byte, value)
    }
}

impl PartialEq<u32> for ColorWrap<'_> {
    fn eq(&self, other: &u32) -> bool {
        self.get() == *other
    }
}

impl From<&ColorWrap<'_>> for u32 {
    fn from(w: &ColorWrap<'_>) -> u32 {
        w.get()
    }
}

impl From<ColorWrap<'_>> for u32 {
    fn from(w: ColorWrap<'_>) -> u32 {
        w.get()
    }
}

/// Port of `class CColor`.
///
/// Quirks preserved faithfully from the C++:
/// - Both constructors leave `init == false` (only [`CColor::set`] /
///   [`CColor::assign`] set it), so a freshly constructed color with a
///   nonzero `rgba` still reports [`is_ok`](CColor::is_ok) == false and a
///   subsequent [`set_default`](CColor::set_default) overwrites it.
/// - Writing a channel through the proxy ([`set_r`](CColor::set_r) and
///   friends) does not set `init` either — only whole-word `Set` does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CColor {
    /// Packed color word (public in C++, incl. direct assignment — note
    /// direct writes to this field likewise bypass `init`).
    pub rgba: u32,
    /// C++ `bool init` — set only by `Set`/`operator=`.
    init: bool,
}

impl CColor {
    /// `CColor()`: `rgba = 0`, `init = false`.
    pub const fn new() -> Self {
        CColor {
            rgba: 0,
            init: false,
        }
    }

    /// `CColor(unsigned int rgba_)`: stores the word verbatim, but
    /// `init` stays `false` (C++ quirk, see type docs).
    pub const fn from_rgba(rgba: u32) -> Self {
        CColor { rgba, init: false }
    }

    /// `operator unsigned int()`: the packed word.
    pub fn to_rgba(&self) -> u32 {
        self.rgba
    }

    /// `operator=(unsigned int)`: [`set`](CColor::set), returns the
    /// *unmasked* assigned color (unlike the channel proxy).
    pub fn assign(&mut self, color: u32) -> u32 {
        self.set(color);
        color
    }

    /// `Set(unsigned int)`: `rgba = color; init = true;`
    pub fn set(&mut self, color: u32) {
        self.rgba = color;
        self.init = true;
    }

    /// `SetDefault(unsigned int)`: set only when not [`is_ok`](CColor::is_ok).
    pub fn set_default(&mut self, color: u32) {
        if !self.is_ok() {
            self.set(color);
        }
    }

    /// `IsOk()`: the `init` flag ("get rid of this someday" in C++).
    pub fn is_ok(&self) -> bool {
        self.init
    }

    /// Red channel proxy — C++ member `r(2, rgba)`.
    pub fn r(&mut self) -> ColorWrap<'_> {
        ColorWrap::new(BYTE_R, &mut self.rgba)
    }

    /// Green channel proxy — C++ member `g(1, rgba)`.
    pub fn g(&mut self) -> ColorWrap<'_> {
        ColorWrap::new(BYTE_G, &mut self.rgba)
    }

    /// Blue channel proxy — C++ member `b(0, rgba)`.
    pub fn b(&mut self) -> ColorWrap<'_> {
        ColorWrap::new(BYTE_B, &mut self.rgba)
    }

    /// Alpha channel proxy — C++ member `a(3, rgba)`.
    pub fn a(&mut self) -> ColorWrap<'_> {
        ColorWrap::new(BYTE_A, &mut self.rgba)
    }

    /// Current red byte (read-only convenience for `color.r`).
    pub fn get_r(&self) -> u32 {
        color_channel(self.rgba, BYTE_R)
    }

    /// Current green byte (read-only convenience for `color.g`).
    pub fn get_g(&self) -> u32 {
        color_channel(self.rgba, BYTE_G)
    }

    /// Current blue byte (read-only convenience for `color.b`).
    pub fn get_b(&self) -> u32 {
        color_channel(self.rgba, BYTE_B)
    }

    /// Current alpha byte (read-only convenience for `color.a`).
    pub fn get_a(&self) -> u32 {
        color_channel(self.rgba, BYTE_A)
    }

    /// `color.r = value`: masks to `0xff`, returns masked value,
    /// does not touch `init` (exactly the C++ proxy assignment).
    pub fn set_r(&mut self, value: u32) -> u32 {
        color_set_channel(&mut self.rgba, BYTE_R, value)
    }

    /// `color.g = value` — see [`set_r`](CColor::set_r).
    pub fn set_g(&mut self, value: u32) -> u32 {
        color_set_channel(&mut self.rgba, BYTE_G, value)
    }

    /// `color.b = value` — see [`set_r`](CColor::set_r).
    pub fn set_b(&mut self, value: u32) -> u32 {
        color_set_channel(&mut self.rgba, BYTE_B, value)
    }

    /// `color.a = value` — see [`set_r`](CColor::set_r).
    pub fn set_a(&mut self, value: u32) -> u32 {
        color_set_channel(&mut self.rgba, BYTE_A, value)
    }
}

impl Default for CColor {
    fn default() -> Self {
        CColor::new()
    }
}

/// `CColor(unsigned int)` — same `init == false` quirk as the ctor.
impl From<u32> for CColor {
    fn from(rgba: u32) -> Self {
        CColor::from_rgba(rgba)
    }
}

/// `operator unsigned int()`.
impl From<CColor> for u32 {
    fn from(c: CColor) -> u32 {
        c.rgba
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_zero_and_not_ok() {
        let c = CColor::new();
        assert_eq!(c.rgba, 0);
        assert!(!c.is_ok());
        assert_eq!(CColor::default(), c);
    }

    #[test]
    fn ctor_rgba_leaves_init_false_quirk() {
        let c = CColor::from_rgba(0xA1B2_C3D4);
        assert_eq!(c.rgba, 0xA1B2_C3D4);
        assert!(!c.is_ok(), "C++ ctor does not set init");
        // ...so SetDefault still overwrites a constructor-supplied color.
        let mut c = c;
        c.set_default(0x0102_0304);
        assert_eq!(c.rgba, 0x0102_0304);
        assert!(c.is_ok());
    }

    #[test]
    fn channel_layout_b_g_r_a() {
        let c = CColor::from_rgba(0xA1B2_C3D4);
        assert_eq!(c.get_b(), 0xD4);
        assert_eq!(c.get_g(), 0xC3);
        assert_eq!(c.get_r(), 0xB2);
        assert_eq!(c.get_a(), 0xA1);
    }

    #[test]
    fn set_and_assign_mark_init_assign_returns_unmasked() {
        let mut c = CColor::new();
        c.set(0xDEAD_BEEF);
        assert!(c.is_ok());
        assert_eq!(c.assign(0xFFFF_FFFF), 0xFFFF_FFFF);
        assert_eq!(c.rgba, 0xFFFF_FFFF);
        assert_eq!(c.to_rgba(), 0xFFFF_FFFF);
        assert_eq!(u32::from(c), 0xFFFF_FFFF);
    }

    #[test]
    fn set_default_only_when_not_ok() {
        let mut c = CColor::new();
        c.set_default(0x1111_1111);
        assert_eq!(c.rgba, 0x1111_1111);
        assert!(c.is_ok());
        c.set_default(0x2222_2222);
        assert_eq!(c.rgba, 0x1111_1111, "second SetDefault is a no-op");
    }

    #[test]
    fn channel_proxy_masks_and_preserves_other_bytes() {
        let mut c = CColor::from_rgba(0xA1B2_C3D4);
        assert_eq!(c.set_r(0x1FF), 0xFF, "proxy assignment returns masked value");
        assert_eq!(c.rgba, 0xA1FF_C3D4);
        assert_eq!(c.set_g(0x00), 0x00);
        assert_eq!(c.set_b(0x7F), 0x7F);
        assert_eq!(c.set_a(0x1234_5678), 0x78);
        assert_eq!(c.rgba, 0x78FF_007F);
        assert!(!c.is_ok(), "proxy writes do not set init (C++ quirk)");
    }

    #[test]
    fn proxy_get_roundtrip_and_equality() {
        let mut c = CColor::new();
        assert_eq!(c.r().set(0xAB), 0xAB);
        assert_eq!(c.r().get(), 0xAB);
        assert_eq!(c.r(), 0xAB);
        assert_eq!(u32::from(&c.r()), 0xAB);
        assert_eq!(c.g().get(), 0x00);
        assert_eq!(c.b().byte(), BYTE_B);
        assert_eq!(c.a().byte(), BYTE_A);
        assert_eq!(c.rgba, 0x00AB_0000);
    }

    #[test]
    fn free_helpers_match_proxy_logic() {
        let mut rgba: u32 = 0xA1B2_C3D4;
        assert_eq!(color_channel(rgba, BYTE_R), 0xB2);
        assert_eq!(color_set_channel(&mut rgba, BYTE_A, 0x1FF), 0xFF);
        assert_eq!(rgba, 0xFFB2_C3D4);
    }

    #[test]
    #[should_panic]
    fn channel_byte_above_3_rejected() {
        let _ = color_channel(0, 4);
    }
}
