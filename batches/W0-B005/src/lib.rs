//! Port of `xash3d/common/netadr.h` — network address (`netadr_t`).
//!
//! Leaf header (37 lines): depends on nothing, ported 100%.
//! Original C names are kept verbatim; `#![allow(non_camel_case_types)]`
//! silences the CamelCase lint for these C-mirror types.
//! No inline helpers exist in the header (no compare/parse functions —
//! those live in `engine/common/network.c`, not here), so only the
//! enum and the struct are ported, with `#[repr(C)]` and C field
//! order/types preserved. No raw pointers anywhere.
//!
//! C layout (verified against gcc on Linux x86_64):
//! `netadrtype_t` = 4 bytes, `netadr_t` = 20 bytes, align 4;
//! offsets: `type` 0, `ip` 4, `ipx` 8, `port` 18 (2 bytes tail padding).

#![allow(non_camel_case_types)]

/// C: `typedef enum { NA_UNUSED, NA_LOOPBACK, NA_BROADCAST, NA_IP,
/// NA_IPX, NA_BROADCAST_IPX } netadrtype_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(non_camel_case_types)]
pub enum netadrtype_t {
    /// C: `NA_UNUSED` (value 0).
    #[default]
    NA_UNUSED = 0,
    /// C: `NA_LOOPBACK` (value 1).
    NA_LOOPBACK = 1,
    /// C: `NA_BROADCAST` (value 2).
    NA_BROADCAST = 2,
    /// C: `NA_IP` (value 3).
    NA_IP = 3,
    /// C: `NA_IPX` (value 4).
    NA_IPX = 4,
    /// C: `NA_BROADCAST_IPX` (value 5).
    NA_BROADCAST_IPX = 5,
}

/// C: `typedef struct netadr_s { netadrtype_t type; unsigned char ip[4];
/// unsigned char ipx[10]; unsigned short port; } netadr_t;`
///
/// `type` is a Rust keyword, so the field is spelled `r#type`
/// (the field name itself is still exactly `type`).
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct netadr_t {
    /// C: `netadrtype_t type;`
    pub r#type: netadrtype_t,
    /// C: `unsigned char ip[4];`
    pub ip: [u8; 4],
    /// C: `unsigned char ipx[10];`
    pub ipx: [u8; 10],
    /// C: `unsigned short port;`
    pub port: u16,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of, size_of};

    #[test]
    fn enum_discriminants_match_c() {
        assert_eq!(netadrtype_t::NA_UNUSED as i32, 0);
        assert_eq!(netadrtype_t::NA_LOOPBACK as i32, 1);
        assert_eq!(netadrtype_t::NA_BROADCAST as i32, 2);
        assert_eq!(netadrtype_t::NA_IP as i32, 3);
        assert_eq!(netadrtype_t::NA_IPX as i32, 4);
        assert_eq!(netadrtype_t::NA_BROADCAST_IPX as i32, 5);
        assert_eq!(netadrtype_t::default(), netadrtype_t::NA_UNUSED);
    }

    #[test]
    fn layout_matches_c() {
        // C (gcc, Linux x86_64): sizeof(netadrtype_t)=4,
        // sizeof(netadr_t)=20, offsetof(port)=18.
        assert_eq!(size_of::<netadrtype_t>(), 4);
        assert_eq!(size_of::<netadr_t>(), 20);
        assert_eq!(align_of::<netadr_t>(), 4);
        assert_eq!(offset_of!(netadr_t, r#type), 0);
        assert_eq!(offset_of!(netadr_t, ip), 4);
        assert_eq!(offset_of!(netadr_t, ipx), 8);
        assert_eq!(offset_of!(netadr_t, port), 18);
    }

    #[test]
    fn construction_and_field_access() {
        let adr = netadr_t {
            r#type: netadrtype_t::NA_IP,
            ip: [127, 0, 0, 1],
            ipx: [0; 10],
            port: 27015,
        };
        assert_eq!(adr.r#type, netadrtype_t::NA_IP);
        assert_eq!(adr.ip, [127, 0, 0, 1]);
        assert_eq!(adr.ipx, [0u8; 10]);
        assert_eq!(adr.port, 27015);

        let mut copy = adr;
        copy.r#type = netadrtype_t::NA_IPX;
        copy.ipx[0] = 0xAB;
        assert_eq!(copy.r#type, netadrtype_t::NA_IPX);
        assert_eq!(copy.ipx[0], 0xAB);
        assert_ne!(copy, adr);
    }

    #[test]
    fn default_is_zeroed_unused() {
        let adr = netadr_t::default();
        assert_eq!(adr.r#type, netadrtype_t::NA_UNUSED);
        assert_eq!(adr.ip, [0u8; 4]);
        assert_eq!(adr.ipx, [0u8; 10]);
        assert_eq!(adr.port, 0);
    }
}
