//! Adaptive Huffman codec ported from Xash3D `engine/common/net_huff.c`.
//!
//! Faithfulness notes
//! ------------------
//! The C code does not use an explicit node struct. It overlays 8-slot
//! `void **` nodes on a single `tree_t` array of 7175 pointers:
//!
//! * slots `0` (`0` node = header) - pair-node allocation counter,
//! * slot `1` - free-list / fresh "proxy" node allocation counter,
//! * slots `2..=4` of the header - root / list head / list tail pointers,
//! * slots `5..=260` of the header - leaf pointer for symbols `0..=255`,
//! * slot `261` - leaf pointer for the pseudo-symbol 256 (`NOT_REFERENCED`),
//! * slot `262` - proxy free-list head,
//! * pair nodes at `263 + 8*n` (8 fields each), proxy nodes from `6407`.
//!
//! Node fields: `[0]` left child, `[1]` right child / leaf, `[2]` parent,
//! `[3]`/`[4]` neighbours in the frequency-ordered list, `[5]` proxy node
//! (its `[0]` points back at an owner node), `[6]` frequency counter
//! (stored as a raw integer, starting at `NODE_START == 1`), `[7]` symbol
//! (`NODE_NEXT == 257` for inner nodes, `NODE_NONE == 256` for the initial
//! node that doubles as the `NOT_REFERENCED` leaf, else the byte value).
//!
//! This port keeps the *same* slot array and performs the same operations
//! in the same order, but represents a C pointer to a slot as
//! `slot_index + PTR_BIAS` in a `u64`. Small integers (`0`, `1`, symbols,
//! frequencies, `NODE_*` tags) keep their raw C values, so equality checks
//! against `NODE_START` in slot `[6]` etc. behave exactly as in C. All slot
//! re-reads that C performs (e.g. `b[0]` again after `Huff_Swap`) are also
//! re-read here. The result: for every input C accepts, the compressed
//! bytes are identical to C's (verified against a harness built from the
//! original `net_huff.c`; see `tests`).
//!
//! Deliberate, documented deviations are only where C is undefined or
//! would corrupt memory:
//!
//! * Output length is `(bit_pos >> 3) + 1` in C, so one extra byte is
//!   always copied. When the bit position is byte-aligned that byte was
//!   never written by C (uninitialised stack memory); we emit `0x00`,
//!   which is what the reference C build produced in practice.
//! * Input length `>= NET_MAX_PAYLOAD (80000)`: C logs an error and leaves
//!   the buffer untouched. The slice API returns
//!   [`HuffError::InputTooLarge`] instead of silently returning plaintext
//!   labelled as compressed; the in-place C-style API keeps the C no-op.
//! * Truncated streams: C reads out of bounds / copies uninitialised
//!   bytes. We return [`HuffError::Truncated`]; the in-place API leaves
//!   the buffer untouched on error.
//! * Lengths `65536..=79999` wrap in the 16-bit header exactly as in C
//!   (`(len >> 8) as u8`); such streams do not round-trip in C either.
//! * Empty input: C's `Huff_CompressData` is a no-op (`inLen <= 0`), so
//!   [`compress`] returns an empty vector and [`decompress`] of an empty
//!   slice returns an empty vector. `decompress(&[0, 0])` also yields an
//!   empty vector (declared length 0).

use std::fmt;
use std::sync::OnceLock;

/// `NET_MAX_PAYLOAD` from `netchan.h`.
pub const NET_MAX_PAYLOAD: usize = 80000;
/// `HUFF_TREE_SIZE` from `net_huff.c`.
pub const HUFF_TREE_SIZE: usize = 7175;
/// Pseudo-symbol emitted for a byte that is not referenced yet.
pub const NOT_REFERENCED: i32 = 256;

const NODE_START: u64 = 1;
const NODE_NONE: u64 = 256;
const NODE_NEXT: u64 = 257;
/// Bias separating real slot pointers from raw small integers in slots.
const PTR_BIAS: u64 = 1_000_000;

fn enc(idx: usize) -> u64 {
    idx as u64 + PTR_BIAS
}
fn dec(v: u64) -> Option<usize> {
    if v >= PTR_BIAS {
        Some((v - PTR_BIAS) as usize)
    } else {
        None
    }
}
fn node_of(v: u64) -> usize {
    dec(v).expect("net_huff: expected non-null node pointer")
}

/// Pre-defined frequency counts for all bytes `[0..256]`, verbatim from
/// `net_huff.c` (`huff_tree`). Used only by [`build_static_tree`] /
/// [`huff_init`]; the dynamic codec itself starts from an empty tree.
pub const HUFF_TREE_FREQ: [i32; 256] = [
    0x3D1CB, 0x0A0E9, 0x01894, 0x01BC2, 0x00E92, 0x00EA6, 0x017DE, 0x05AF3, 0x08225, 0x01B26,
    0x01E9E, 0x025F2, 0x02429, 0x0436B, 0x00F6D, 0x006F2, 0x02060, 0x00644, 0x00636, 0x0067F,
    0x0044C, 0x004BD, 0x004D6, 0x0046E, 0x006D5, 0x00423, 0x004DE, 0x0047D, 0x004F9, 0x01186,
    0x00AF5, 0x00D90, 0x0553B, 0x00487, 0x00686, 0x0042A, 0x00413, 0x003F4, 0x0041D, 0x0042E,
    0x006BE, 0x00378, 0x0049C, 0x00352, 0x003C0, 0x0030C, 0x006D8, 0x00CE0, 0x02986, 0x011A2,
    0x016F9, 0x00A7D, 0x0122A, 0x00EFD, 0x0082D, 0x0074B, 0x00A18, 0x0079D, 0x007B4, 0x003AC,
    0x0046E, 0x006FC, 0x00686, 0x004B6, 0x01657, 0x017F0, 0x01C36, 0x019FE, 0x00E7E, 0x00ED3,
    0x005D4, 0x005F4, 0x008A7, 0x00474, 0x0054B, 0x003CB, 0x00884, 0x004E0, 0x00530, 0x004AB,
    0x006EA, 0x00436, 0x004F0, 0x004F2, 0x00490, 0x003C5, 0x00483, 0x004A2, 0x00543, 0x004CC,
    0x005F9, 0x00640, 0x00A39, 0x00800, 0x009F2, 0x00CCB, 0x0096A, 0x00E01, 0x009C8, 0x00AF0,
    0x00A73, 0x01802, 0x00E4F, 0x00B18, 0x037AD, 0x00C5C, 0x008AD, 0x00697, 0x00C88, 0x00AB3,
    0x00DB8, 0x012BC, 0x00FFB, 0x00DBB, 0x014A8, 0x00FB0, 0x01F01, 0x0178F, 0x014F0, 0x00F54,
    0x0131C, 0x00E9F, 0x011D6, 0x012C7, 0x016DC, 0x01900, 0x01851, 0x02063, 0x05ACB, 0x01E9E,
    0x01BA1, 0x022E7, 0x0153D, 0x01183, 0x00E39, 0x01488, 0x014C0, 0x014D0, 0x014FA, 0x00DA4,
    0x0099A, 0x0069E, 0x0071D, 0x00849, 0x0077C, 0x0047D, 0x005EC, 0x00557, 0x004D4, 0x00405,
    0x004EA, 0x00450, 0x004DD, 0x003EE, 0x0047D, 0x00401, 0x004D9, 0x003B8, 0x00507, 0x003E5,
    0x006B1, 0x003F1, 0x004A3, 0x0036F, 0x0044B, 0x003A1, 0x00436, 0x003B7, 0x00678, 0x003A2,
    0x00481, 0x00406, 0x004EE, 0x00426, 0x004BE, 0x00424, 0x00655, 0x003A2, 0x00452, 0x00390,
    0x0040A, 0x0037C, 0x00486, 0x003DE, 0x00497, 0x00352, 0x00461, 0x00387, 0x0043F, 0x00398,
    0x00478, 0x00420, 0x00D86, 0x008C0, 0x0112D, 0x02F68, 0x01E4E, 0x00541, 0x0051B, 0x00CCE,
    0x0079E, 0x00376, 0x003FF, 0x00458, 0x00435, 0x00412, 0x00425, 0x0042F, 0x005CC, 0x003E9,
    0x00448, 0x00393, 0x0041C, 0x003E3, 0x0042E, 0x0036C, 0x00457, 0x00353, 0x00423, 0x00325,
    0x00458, 0x0039B, 0x0044F, 0x00331, 0x0076B, 0x00750, 0x003D0, 0x00349, 0x00467, 0x003BC,
    0x00487, 0x003B6, 0x01E6F, 0x003BA, 0x00509, 0x003A5, 0x00467, 0x00C87, 0x003FC, 0x0039F,
    0x0054B, 0x00300, 0x00410, 0x002E9, 0x003B8, 0x00325, 0x00431, 0x002E4, 0x003F5, 0x00325,
    0x003F0, 0x0031C, 0x003E4, 0x00421, 0x02CC1, 0x034C0,
];

/// Errors returned by the slice-based [`compress`] / [`decompress`] API.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HuffError {
    /// Input length `>= NET_MAX_PAYLOAD`; C refuses such inputs.
    InputTooLarge,
    /// Stream is truncated (missing 16-bit header or payload bits run out
    /// before the declared number of symbols was decoded).
    Truncated,
}

impl fmt::Display for HuffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HuffError::InputTooLarge => {
                write!(f, "huffman input >= NET_MAX_PAYLOAD ({NET_MAX_PAYLOAD})")
            }
            HuffError::Truncated => write!(f, "truncated huffman stream"),
        }
    }
}

impl std::error::Error for HuffError {}

/// The overlaid slot array (`tree_t` in C). Opaque to callers.
pub struct HuffmanTree {
    slots: Box<[u64; HUFF_TREE_SIZE]>,
}

impl HuffmanTree {
    fn get(&self, node: usize, off: usize) -> u64 {
        self.slots[node + off]
    }
    fn set(&mut self, node: usize, off: usize, v: u64) {
        self.slots[node + off] = v;
    }

    /// `Huff_PrepareTree`: zero the array, create the first node at 263,
    /// point header slots 2/3/4 and slot 261 at it, bump counter slot 0.
    fn prepare() -> Self {
        let mut slots = Box::new([0u64; HUFF_TREE_SIZE]);
        // VALUE( tree[0]++ );  (value discarded, counter advances to 1)
        slots[0] += 1;
        let node = 263usize;
        slots[node + 7] = NODE_NONE;
        slots[2] = enc(node);
        slots[3] = enc(node);
        slots[4] = enc(node);
        slots[261] = enc(node);
        HuffmanTree { slots }
    }

    /// `Huff_GetNode(header)`: pop the proxy free list (slot 262) or carve
    /// a fresh proxy slot starting at 6407.
    fn get_node(&mut self, tree: usize) -> usize {
        let node_enc = self.get(tree, 262);
        if node_enc == 0 {
            let value = self.get(tree, 1);
            self.set(tree, 1, value + 1);
            return value as usize + 6407;
        }
        let node = node_of(node_enc);
        let next = self.get(node, 0);
        self.set(tree, 262, next);
        node
    }

    /// `Huff_Swap(tree1, tree2, tree3)` - transplant parent links.
    fn swap(&mut self, tree1: usize, tree2: usize, tree3: usize) {
        let a_enc = self.get(tree2, 2);
        if a_enc != 0 {
            let a = node_of(a_enc);
            if self.get(a, 0) == enc(tree2) {
                self.set(a, 0, enc(tree3));
            } else {
                self.set(a, 1, enc(tree3));
            }
        } else {
            self.set(tree1, 2, enc(tree3));
        }
        let b_enc = self.get(tree3, 2);
        if b_enc != 0 {
            let b = node_of(b_enc);
            if self.get(b, 0) == enc(tree3) {
                self.set(b, 0, enc(tree2));
                self.set(tree2, 2, enc(b));
                self.set(tree3, 2, a_enc);
                return;
            }
            self.set(b, 1, enc(tree2));
            self.set(tree2, 2, enc(b));
            self.set(tree3, 2, a_enc);
            return;
        }
        self.set(tree1, 2, enc(tree2));
        self.set(tree2, 2, 0);
        self.set(tree3, 2, a_enc);
    }

    /// `Huff_SwapTrees(tree1, tree2)` - swap slots 3/4 and fix neighbours.
    fn swap_trees(&mut self, tree1: usize, tree2: usize) {
        let temp = self.get(tree1, 3);
        let v = self.get(tree2, 3);
        self.set(tree1, 3, v);
        self.set(tree2, 3, temp);

        let temp = self.get(tree1, 4);
        let v = self.get(tree2, 4);
        self.set(tree1, 4, v);
        self.set(tree2, 4, temp);

        if self.get(tree1, 3) == enc(tree1) {
            self.set(tree1, 3, enc(tree2));
        }
        if self.get(tree2, 3) == enc(tree2) {
            self.set(tree2, 3, enc(tree1));
        }

        let temp = self.get(tree1, 3);
        if temp != 0 {
            let t = node_of(temp);
            self.set(t, 4, enc(tree1));
        }
        let temp = self.get(tree2, 3);
        if temp != 0 {
            let t = node_of(temp);
            self.set(t, 4, enc(tree2));
        }
        let temp = self.get(tree1, 4);
        if temp != 0 {
            let t = node_of(temp);
            self.set(t, 3, enc(tree1));
        }
        let temp = self.get(tree2, 4);
        if temp != 0 {
            let t = node_of(temp);
            self.set(t, 3, enc(tree2));
        }
    }

    /// `Huff_DeleteNode(tree1, tree2)`: push `tree2` onto the free list.
    fn delete_node(&mut self, tree1: usize, tree2: usize) {
        let free = self.get(tree1, 262);
        self.set(tree2, 0, free);
        self.set(tree1, 262, enc(tree2));
    }

    /// `Huff_IncrementFreq_r(tree1, tree2_enc)`.
    fn increment_freq_r(&mut self, tree1: usize, tree2_enc: u64) {
        if tree2_enc == 0 {
            return;
        }
        let tree2 = node_of(tree2_enc);

        let a_enc = self.get(tree2, 3);
        if a_enc != 0 {
            let a = node_of(a_enc);
            // a = a[6] in C (raw frequency word, compared as integer)
            if self.get(a, 6) == self.get(tree2, 6) {
                let b = node_of(self.get(tree2, 5));
                if self.get(b, 0) != self.get(tree2, 2) {
                    let b0 = node_of(self.get(b, 0));
                    self.swap(tree1, b0, tree2);
                }
                let b0 = node_of(self.get(b, 0));
                self.swap_trees(b0, tree2);
            }
        }

        let a_enc = self.get(tree2, 4);
        if a_enc != 0 && self.get(node_of(a_enc), 6) == self.get(tree2, 6) {
            let b = node_of(self.get(tree2, 5));
            self.set(b, 0, a_enc);
        } else {
            let a = node_of(self.get(tree2, 5));
            self.set(a, 0, 0);
            self.delete_node(tree1, a);
        }

        // VALUE( tree2[6]++ );
        let f = self.get(tree2, 6);
        self.set(tree2, 6, f + 1);

        let a_enc = self.get(tree2, 3);
        if a_enc != 0 && self.get(node_of(a_enc), 6) == self.get(tree2, 6) {
            let a = node_of(a_enc);
            let v = self.get(a, 5);
            self.set(tree2, 5, v);
        } else {
            let a = self.get_node(tree1);
            self.set(tree2, 5, enc(a));
            self.set(a, 0, enc(tree2));
        }

        if self.get(tree2, 2) != 0 {
            let parent = self.get(tree2, 2);
            self.increment_freq_r(tree1, parent);

            if self.get(tree2, 4) == self.get(tree2, 2) {
                let p = node_of(self.get(tree2, 2));
                self.swap_trees(tree2, p);
                let a = node_of(self.get(tree2, 5));
                if self.get(a, 0) == enc(tree2) {
                    let v = self.get(tree2, 2);
                    self.set(a, 0, v);
                }
            }
        }
    }

    /// `Huff_AddReference(tree, ch)`: insert `ch` or bump its frequency.
    fn add_reference(&mut self, ch_in: i32) {
        let ch = (ch_in & 255) as usize;
        // tree[0] is the header node.
        if self.slots[ch + 5] != 0 {
            let n = self.slots[ch + 5];
            self.increment_freq_r(0, n);
            return;
        }

        let value = self.slots[0];
        self.slots[0] += 1;
        let b = value as usize * 8 + 263;

        let value = self.slots[0];
        self.slots[0] += 1;
        let a = value as usize * 8 + 263;

        self.set(a, 7, NODE_NEXT);
        self.set(a, 6, NODE_START);
        let mut d = node_of(self.slots[3]);
        self.set(a, 3, self.get(d, 3));
        if self.get(a, 3) != 0 {
            d = node_of(self.get(a, 3));
            self.set(d, 4, enc(a));
            d = node_of(self.get(a, 3));
            if self.get(d, 6) == NODE_START {
                let v = self.get(d, 5);
                self.set(a, 5, v);
            } else {
                let nd = self.get_node(0);
                self.set(a, 5, enc(nd));
                self.set(nd, 0, enc(a));
            }
        } else {
            let nd = self.get_node(0);
            self.set(a, 5, enc(nd));
            self.set(nd, 0, enc(a));
        }

        d = node_of(self.slots[3]);
        self.set(d, 3, enc(a));
        let v = self.slots[3];
        self.set(a, 4, v);

        self.set(b, 7, ch as u64);
        self.set(b, 6, NODE_START);
        d = node_of(self.slots[3]);
        self.set(b, 3, self.get(d, 3));
        if self.get(b, 3) != 0 {
            d = node_of(self.get(b, 3));
            self.set(d, 4, enc(b));
            if self.get(d, 6) == NODE_START {
                let v = self.get(d, 5);
                self.set(b, 5, v);
            } else {
                let nd = self.get_node(0);
                self.set(b, 5, enc(nd));
                // C quirk (faithful): d[0] = a, not b, in this branch.
                self.set(nd, 0, enc(a));
            }
        } else {
            let nd = self.get_node(0);
            self.set(b, 5, enc(nd));
            self.set(nd, 0, enc(b));
        }

        d = node_of(self.slots[3]);
        self.set(d, 3, enc(b));
        let v = self.slots[3];
        self.set(b, 4, v);

        self.set(b, 1, 0);
        self.set(b, 0, 0);

        d = node_of(self.slots[3]);
        let c_enc = self.get(d, 2);
        if c_enc != 0 {
            let c = node_of(c_enc);
            if self.get(c, 0) == self.slots[3] {
                self.set(c, 0, enc(a));
            } else {
                self.set(c, 1, enc(a));
            }
        } else {
            self.slots[2] = enc(a);
        }

        self.set(a, 1, enc(b));

        d = node_of(self.slots[3]);
        self.set(a, 0, enc(d));
        let v = self.get(d, 2);
        self.set(a, 2, v);
        self.set(b, 2, enc(a));

        d = node_of(self.slots[3]);
        self.set(d, 2, enc(a));

        self.slots[ch + 5] = enc(b);

        let parent = self.get(a, 2);
        self.increment_freq_r(0, parent);
    }

    /// `Huff_EmitPathToByte(tree, subtree, buffer)`.
    fn emit_path_to_byte(&self, tree: usize, subtree_enc: u64, w: &mut BitWriter) {
        let parent = self.get(tree, 2);
        if parent != 0 {
            self.emit_path_to_byte(node_of(parent), enc(tree), w);
        }
        if subtree_enc == 0 {
            return;
        }
        if self.get(tree, 1) == subtree_enc {
            w.emit_bit(1);
        } else {
            w.emit_bit(0);
        }
    }

    /// `Huff_GetByteFromTree(tree, buffer)`.
    fn get_byte_from_tree(&self, tree_enc: u64, r: &mut BitReader<'_>) -> u64 {
        if tree_enc == 0 {
            return 0;
        }
        let mut node = node_of(tree_enc);
        while self.get(node, 7) == NODE_NEXT {
            let bit = r.get_bit();
            let next = self.get(node, if bit == 0 { 0 } else { 1 });
            if next == 0 {
                return 0;
            }
            node = node_of(next);
        }
        self.get(node, 7)
    }

    /// `Huff_EmitByteDynamic(tree, value, buffer)`.
    fn emit_byte_dynamic(&self, value: i32, w: &mut BitWriter) {
        let subtree_enc = self.slots[value as usize + 5];
        if subtree_enc != 0 {
            let subtree = node_of(subtree_enc);
            let parent = self.get(subtree, 2);
            if parent != 0 {
                self.emit_path_to_byte(node_of(parent), subtree_enc, w);
            }
            return;
        }
        self.emit_byte_dynamic(NOT_REFERENCED, w);
        for i in (0..8).rev() {
            w.emit_bit(((value >> i) & 1) as u8);
        }
    }
}

struct BitWriter {
    buffer: Vec<u8>,
    bit_pos: usize,
}

impl BitWriter {
    /// `Huff_EmitBit`: LSB-first bit packing into `buffer`.
    fn emit_bit(&mut self, bit: u8) {
        let byte_idx = self.bit_pos >> 3;
        if self.buffer.len() <= byte_idx {
            // C zeroes the byte at each 8-bit boundary; fresh bytes are 0.
            self.buffer.resize(byte_idx + 1, 0);
        }
        if bit != 0 {
            self.buffer[byte_idx] |= 1u8 << (self.bit_pos & 7);
        }
        self.bit_pos += 1;
    }
}

struct BitReader<'a> {
    buffer: &'a [u8],
    bit_pos: usize,
    overread: bool,
}

impl BitReader<'_> {
    /// `Huff_GetBit`: LSB-first. Out-of-range reads yield 0 and are
    /// remembered in `overread` (C reads out of bounds there).
    fn get_bit(&mut self) -> u32 {
        let byte_idx = self.bit_pos >> 3;
        let bit = if byte_idx < self.buffer.len() {
            (self.buffer[byte_idx] >> (self.bit_pos & 7)) & 1
        } else {
            self.overread = true;
            0
        };
        self.bit_pos += 1;
        bit as u32
    }
}

fn compress_inner(data: &[u8]) -> Vec<u8> {
    let mut tree = HuffmanTree::prepare();
    let mut w = BitWriter {
        buffer: vec![(data.len() >> 8) as u8, (data.len() & 0xFF) as u8],
        bit_pos: 16,
    };
    for &byte in data {
        tree.emit_byte_dynamic(byte as i32, &mut w);
        tree.add_reference(byte as i32);
    }
    // C: outLen = (huffBitPos >> 3) + 1; (extra byte, zero here - see docs)
    let out_len = (w.bit_pos >> 3) + 1;
    w.buffer.resize(out_len, 0);
    w.buffer
}

fn decompress_inner(data: &[u8]) -> Result<Vec<u8>, HuffError> {
    let mut tree = HuffmanTree::prepare();
    let declared = ((data[0] as usize) << 8) + data[1] as usize;
    // C caps at NET_MAX_PAYLOAD (unreachable from a 16-bit header, kept anyway).
    let out_len = declared.min(NET_MAX_PAYLOAD);
    let mut r = BitReader {
        buffer: data,
        bit_pos: 16,
        overread: false,
    };
    let mut out: Vec<u8> = Vec::with_capacity(out_len);
    for _ in 0..out_len {
        if (r.bit_pos >> 3) > data.len() {
            // C: buffer[i] = 0; break; (rest uninitialised). We error.
            return Err(HuffError::Truncated);
        }
        let mut ch = tree.get_byte_from_tree(tree.slots[2], &mut r) as i32;
        if ch == NOT_REFERENCED {
            ch = 0;
            for _ in 0..8 {
                ch <<= 1;
                ch |= r.get_bit() as i32;
            }
        }
        out.push(ch as u8);
        tree.add_reference(ch);
    }
    if r.overread {
        return Err(HuffError::Truncated);
    }
    Ok(out)
}

/// Compress `data` with the dynamic Huffman codec (C `Huff_CompressData`
/// semantics for accepted inputs; output is byte-identical to C).
///
/// * empty input -> `Ok(vec![])` (C no-op, see module docs),
/// * `data.len() >= NET_MAX_PAYLOAD` -> `Err(HuffError::InputTooLarge)`.
pub fn compress(data: &[u8]) -> Result<Vec<u8>, HuffError> {
    if data.is_empty() {
        return Ok(Vec::new());
    }
    if data.len() >= NET_MAX_PAYLOAD {
        return Err(HuffError::InputTooLarge);
    }
    Ok(compress_inner(data))
}

/// Decompress data produced by [`compress`] (or by C `Huff_CompressData`).
pub fn decompress(data: &[u8]) -> Result<Vec<u8>, HuffError> {
    if data.is_empty() {
        return Ok(Vec::new());
    }
    if data.len() < 2 {
        return Err(HuffError::Truncated);
    }
    decompress_inner(data)
}

/// C-style in-place compression: compress `data[..*length]` and copy the
/// result back over `data`, updating `*length` (mirrors `Huff_CompressData`).
/// No-op when `*length == 0`, `*length >= NET_MAX_PAYLOAD`, or the result
/// would not fit in `data` (C assumes a `NET_MAX_PAYLOAD` buffer).
pub fn huff_compress_data(data: &mut [u8], length: &mut usize) {
    if *length == 0 || *length >= NET_MAX_PAYLOAD {
        return;
    }
    if *length > data.len() {
        return;
    }
    let compressed = compress_inner(&data[..*length]);
    if compressed.len() > data.len() {
        return;
    }
    data[..compressed.len()].copy_from_slice(&compressed);
    *length = compressed.len();
}

/// C-style in-place decompression (mirrors `Huff_DecompressData`).
/// No-op on empty input, short buffers, or any decompression error
/// (C copies partially-filled/uninitialised output there; see module docs).
pub fn huff_decompress_data(data: &mut [u8], length: &mut usize) {
    if *length == 0 {
        return;
    }
    if *length < 2 || *length > data.len() {
        return;
    }
    if let Ok(out) = decompress_inner(&data[..*length]) {
        if out.len() <= data.len() {
            data[..out.len()].copy_from_slice(&out);
            *length = out.len();
        }
    }
}

/// Alias for [`huff_compress_data`].
pub fn compress_data(data: &mut [u8], length: &mut usize) {
    huff_compress_data(data, length)
}

/// Alias for [`huff_decompress_data`].
pub fn decompress_data(data: &mut [u8], length: &mut usize) {
    huff_decompress_data(data, length)
}

/// Build the static tree exactly as C `Huff_Init` does: prepare a tree and
/// call `Huff_AddReference` `HUFF_TREE_FREQ[i]` times for each byte `i`
/// (1,053,340 additions total). The dynamic codec does not use this tree
/// (C builds it and then never reads it); it is provided for completeness.
pub fn build_static_tree() -> HuffmanTree {
    let mut tree = HuffmanTree::prepare();
    for (i, &count) in HUFF_TREE_FREQ.iter().enumerate() {
        for _ in 0..count {
            tree.add_reference(i as i32);
        }
    }
    tree
}

/// Lazily built process-wide static tree, mirroring the one-time
/// `huffInit` guard in C `Huff_Init`. Returns the same tree on every call.
pub fn huff_init() -> &'static HuffmanTree {
    static TREE: OnceLock<HuffmanTree> = OnceLock::new();
    TREE.get_or_init(build_static_tree)
}
