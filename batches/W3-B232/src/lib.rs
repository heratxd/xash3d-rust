//! Port of `xash3d/vgui_support/vgui_font.cpp` (fonts management, 185 lines)
//! plus the `FontCache` definition from `vgui_main.h:56-115`.
//!
//! The cache packs rendered glyphs into 256x256 texture pages (one current
//! page per size bucket 16/32/64/128), uploads each glyph once, and then
//! serves `textureID` + 4 tex coords from an ordered char cache keyed by
//! `(font, ch)`.
//!
//! Engine/VGUI deps are local traits/minimal types, marked `DEDUP`:
//! - `VguiFont`      <- VGUI `Font` (`getTall`/`getCharABCwide`/`getCharRGBA`)
//! - `FontTextureApi` <- `vguiapi_t` function pointers in `vgui_api.h`
//!   (`BindTexture`, `CreateTexture`, `UploadTextureBlock`,
//!   `GenerateTexture`, `EngineMalloc`)
//! - `FontId`        <- `Font*` pointer identity used as the cache key
//! - `CharCache`     <- `CUtlRBTree<CacheEntry_t, HCacheEntry>` (see below)
//! - page list       <- `CUtlVector<Page_t>` (plain `Vec<Page>` + index)

#![forbid(unsafe_code)]

/// `typedef unsigned short HCacheEntry;`
pub type HCacheEntry = u16;
/// `Font*` identity in the original; the cache only compares it for order
/// in `CacheEntryLessFunc`.
pub type FontId = usize;

/// `FONT_PAGE_SIZE_COUNT` (`vgui_main.h` enum FONT_PAGE_SIZE_128 + 1).
pub const FONT_PAGE_SIZE_COUNT: usize = 4;
/// Page-size buckets; index constants FONT_PAGE_SIZE_16/32/64/128 = 0..3.
pub const FONT_PAGE_SIZE_16: usize = 0;
pub const FONT_PAGE_SIZE_32: usize = 1;
pub const FONT_PAGE_SIZE_64: usize = 2;
pub const FONT_PAGE_SIZE_128: usize = 3;
/// `FontCache::s_pFontPageSize` = `{ 16, 32, 64, 128 }`.
pub const S_P_FONT_PAGE_SIZE: [i32; FONT_PAGE_SIZE_COUNT] = [16, 32, 64, 128];

/// Minimal VGUI `Font` surface used by `vgui_font.cpp`.
///
/// `DEDUP(NEEDS)`: replace with the real VGUI `Font` type when integrated;
/// `id()` stands in for the `Font*` pointer the C++ cache keys on.
pub trait VguiFont {
    /// Pointer identity of this font.
    fn id(&self) -> FontId;
    /// `Font::getTall()`
    fn get_tall(&self) -> i32;
    /// `Font::getCharABCwide(ch, a, b, c)` — out-params kept verbatim.
    fn get_char_abc_wide(&self, ch: u8, a: &mut i32, b: &mut i32, c: &mut i32);
    /// `Font::getCharRGBA(ch, x, y, wide, tall, rgba)`
    fn get_char_rgba(&self, ch: u8, x: i32, y: i32, wide: i32, tall: i32, rgba: &mut [u8]);
}

/// Minimal `g_api` (`vguiapi_t`, `vgui_api.h:192-200`) surface used here.
///
/// `DEDUP(NEEDS)`: replace with the real `vguiapi_t` function-pointer table
/// when integrated.
pub trait FontTextureApi {
    /// `BindTexture(id)`
    fn bind_texture(&mut self, id: i32);
    /// `CreateTexture(id, width, height)`
    fn create_texture(&mut self, id: i32, width: i32, height: i32);
    /// `UploadTextureBlock(id, drawX, drawY, rgba, blockWidth, blockHeight)`
    fn upload_texture_block(
        &mut self,
        id: i32,
        draw_x: i32,
        draw_y: i32,
        rgba: &[u8],
        block_width: i32,
        block_height: i32,
    );
    /// `GenerateTexture()`
    fn generate_texture(&mut self) -> i32;
    /// `EngineMalloc(size)` — in C++ the buffer is never freed by this file
    /// (leaked per glyph); here the caller owns the returned `Vec`.
    fn engine_malloc(&mut self, size: usize) -> Vec<u8> {
        vec![0u8; size]
    }
}

/// `FontCache::CacheEntry_t` — a single character in the cache.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CacheEntry {
    pub font: FontId,
    /// C++ `char` (signed on the target); cast to `byte` for font calls.
    pub ch: i8,
    /// C++ `byte page` — note: assigned from an `int` page index, so page
    /// indices >= 256 wrap exactly as in the original.
    pub page: u8,
    pub tex_coords: [f32; 4],
    /// Doubly-linked list for use in the LRU. In this file only the head
    /// node is ever self-linked (constructor); inserted entries keep the
    /// `0`s copied from the static/`cacheitem` entry — preserved as-is.
    pub next_entry: HCacheEntry,
    pub prev_entry: HCacheEntry,
}
/// Original typedef name.
pub type CacheEntryT = CacheEntry;

/// `FontCache::Page_t` — a single texture page. Fields are `short` in C++.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Page {
    pub texture_id: i16,
    pub font_height: i16,
    /// Total size of the page.
    pub wide: i16,
    pub tall: i16,
    /// Position to draw any new character positions.
    pub next_x: i16,
    pub next_y: i16,
}
/// Original typedef name.
pub type PageT = Page;

/// Stand-in for `CUtlRBTree<CacheEntry_t, HCacheEntry>`.
///
/// `DEDUP(NEEDS)`: only `Insert`/`Find`/`IsValidIndex`/`operator[]` are used
/// by `vgui_font.cpp`, and lookups happen only after a miss for inserts, so
/// a linear scan keyed by `CacheEntryLessFunc` equivalence is observably
/// identical. `InvalidIndex()` is `(I)~0` = `u16::MAX` = 65535, matching
/// the `cacheHandle != 65535` check in the original.
#[derive(Clone, Debug, Default)]
pub struct CharCache {
    entries: Vec<CacheEntry>,
}

impl CharCache {
    pub const INVALID_INDEX: HCacheEntry = u16::MAX;
    // Capacity hint from `CUtlRBTree(0, 256, ...)` is allocation-only; omitted.

    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn count(&self) -> usize {
        self.entries.len()
    }

    /// `IsValidIndex(i)`: live entry exists (no free-list holes ever occur
    /// here because nothing is ever removed).
    pub fn is_valid_index(&self, i: HCacheEntry) -> bool {
        i != Self::INVALID_INDEX && (i as usize) < self.entries.len()
    }

    pub fn element(&self, i: HCacheEntry) -> &CacheEntry {
        &self.entries[i as usize]
    }

    pub fn element_mut(&mut self, i: HCacheEntry) -> &mut CacheEntry {
        &mut self.entries[i as usize]
    }

    /// `Insert`: always appends a new node (the RB-tree inserts to the
    /// right on equal keys; duplicates never occur via `FontCache`).
    pub fn insert(&mut self, entry: CacheEntry) -> HCacheEntry {
        debug_assert!(self.entries.len() < u16::MAX as usize);
        self.entries.push(entry);
        (self.entries.len() - 1) as HCacheEntry
    }

    /// `Find`: first entry equivalent under `CacheEntryLessFunc`
    /// (neither less than the other), or `INVALID_INDEX`.
    pub fn find(&self, search: &CacheEntry) -> HCacheEntry {
        self.entries
            .iter()
            .position(|e| {
                !FontCache::cache_entry_less_func(e, search)
                    && !FontCache::cache_entry_less_func(search, e)
            })
            .map(|i| i as HCacheEntry)
            .unwrap_or(Self::INVALID_INDEX)
    }
}

/// `FontCache` (`vgui_main.h:56-115`, `vgui_font.cpp`).
#[derive(Clone, Debug)]
pub struct FontCache {
    /// `CUtlRBTree<CacheEntry_t, HCacheEntry> m_CharCache`
    char_cache: CharCache,
    /// `CUtlVector<Page_t> m_PageList`
    page_list: Vec<Page>,
    /// `m_pCurrPage[FONT_PAGE_SIZE_COUNT]`, -1 = none yet.
    curr_page: [i32; FONT_PAGE_SIZE_COUNT],
    /// `m_LRUListHeadIndex`
    lru_list_head_index: HCacheEntry,
    /// Function-local `static CacheEntry_t cacheitem` from
    /// `GetTextureForChar`. In C++ it persists across calls (and is shared
    /// by all `FontCache` instances; `g_FontCache` is a singleton, so a
    /// per-instance field is equivalent in practice). Its `page`/
    /// `texCoords` survive from the previous miss — observable on the
    /// allocation-failure path, where `*texCoords` still points at it.
    static_cacheitem: CacheEntry,
}

impl Default for FontCache {
    fn default() -> Self {
        Self::new()
    }
}

impl FontCache {
    /// `FontCache::FontCache()`
    pub fn new() -> Self {
        let mut char_cache = CharCache::new();
        let list_head = CacheEntry::default(); // `{ 0, 0 }`, rest zero
        let lru_list_head_index = char_cache.insert(list_head);
        char_cache.element_mut(lru_list_head_index).next_entry = lru_list_head_index;
        char_cache.element_mut(lru_list_head_index).prev_entry = lru_list_head_index;
        Self {
            char_cache,
            page_list: Vec::new(),
            curr_page: [-1; FONT_PAGE_SIZE_COUNT],
            lru_list_head_index,
            static_cacheitem: CacheEntry::default(),
        }
    }

    /// `FontCache::CacheEntryLessFunc`
    pub fn cache_entry_less_func(lhs: &CacheEntry, rhs: &CacheEntry) -> bool {
        if lhs.font < rhs.font {
            true
        } else if lhs.font > rhs.font {
            false
        } else {
            lhs.ch < rhs.ch
        }
    }

    pub fn lru_list_head_index(&self) -> HCacheEntry {
        self.lru_list_head_index
    }
    pub fn char_cache(&self) -> &CharCache {
        &self.char_cache
    }
    pub fn page_list(&self) -> &[Page] {
        &self.page_list
    }
    pub fn curr_page(&self) -> &[i32; FONT_PAGE_SIZE_COUNT] {
        &self.curr_page
    }
    /// Entries incl. the LRU head sentinel.
    pub fn char_count(&self) -> usize {
        self.char_cache.count()
    }

    /// Returns a texture ID and (in `tex_coords`) 4 texture coords for the
    /// given character & font; uploads more texture if necessary.
    /// `FontCache::GetTextureForChar` — `float **texCoords` becomes a
    /// caller-owned `[f32; 4]` (values written on both hit and miss paths;
    /// on failure it keeps the static `cacheitem.texCoords` — zeroed on the
    /// first call, stale from the previous miss afterwards, as in C++).
    pub fn get_texture_for_char<F: VguiFont, A: FontTextureApi>(
        &mut self,
        font: &F,
        ch: i8,
        api: &mut A,
        texture_id: &mut i32,
        tex_coords: &mut [f32; 4],
    ) -> bool {
        // `static CacheEntry_t cacheitem;` (zero-initialised once, persists
        // across calls): only font/ch are overwritten per call.
        self.static_cacheitem.font = font.id();
        self.static_cacheitem.ch = ch;

        // Assert(texCoords != NULL) — non-null `&mut` here; and
        // `*texCoords = cacheitem.texCoords;` (stale coords from the
        // previous miss until the hit/miss paths below overwrite them)
        *tex_coords = self.static_cacheitem.tex_coords;

        let search = self.static_cacheitem;
        let cache_handle = self.char_cache.find(&search);

        if cache_handle != 65535 && self.char_cache.is_valid_index(cache_handle) {
            // we have an entry already, return that
            let entry = *self.char_cache.element(cache_handle);
            let page = entry.page as usize;
            *texture_id = self.page_list[page].texture_id as i32;
            *tex_coords = entry.tex_coords;
            return true;
        }

        // get the char details
        let font_tall = font.get_tall();
        let (mut a, mut b, mut c) = (0i32, 0i32, 0i32);
        font.get_char_abc_wide(ch as u8, &mut a, &mut b, &mut c);
        let _ = (a, c);
        let font_wide = b;

        // get a texture to render into
        let (mut page, mut draw_x, mut draw_y, mut twide, mut ttall) =
            (0i32, 0i32, 0i32, 0i32, 0i32);
        if !self.allocate_page_for_char(
            api,
            font_wide,
            font_tall,
            &mut page,
            &mut draw_x,
            &mut draw_y,
            &mut twide,
            &mut ttall,
        ) {
            return false;
        }

        // create a buffer and render the character into it
        let n_byte_count = (S_P_FONT_PAGE_SIZE[FONT_PAGE_SIZE_COUNT - 1]
            * S_P_FONT_PAGE_SIZE[FONT_PAGE_SIZE_COUNT - 1]
            * 4) as usize;
        let mut rgba = api.engine_malloc(n_byte_count);
        font.get_char_rgba(ch as u8, 0, 0, font_wide, font_tall, &mut rgba);

        // upload the new sub texture
        let page_texture_id = self.page_list[page as usize].texture_id;
        api.bind_texture(page_texture_id as i32);
        api.upload_texture_block(
            page_texture_id as i32,
            draw_x,
            draw_y,
            &rgba,
            font_wide,
            font_tall,
        );

        // set the cache info
        self.static_cacheitem.page = page as u8;
        self.static_cacheitem.tex_coords[0] = (draw_x as f64 / twide as f64) as f32;
        self.static_cacheitem.tex_coords[1] = (draw_y as f64 / ttall as f64) as f32;
        self.static_cacheitem.tex_coords[2] = ((draw_x + font_wide) as f64 / twide as f64) as f32;
        self.static_cacheitem.tex_coords[3] = ((draw_y + font_tall) as f64 / ttall as f64) as f32;

        let cacheitem = self.static_cacheitem;
        self.char_cache.insert(cacheitem);

        // return the data (`*texCoords` in C++ still pointed at the static
        // `cacheitem`; here the same values are copied out)
        *texture_id = page_texture_id as i32;
        *tex_coords = cacheitem.tex_coords;
        true
    }

    /// `FontCache::ComputePageType`
    pub fn compute_page_type(&self, char_tall: i32) -> i32 {
        for (i, &size) in S_P_FONT_PAGE_SIZE.iter().enumerate() {
            if char_tall < size {
                return i as i32;
            }
        }
        -1
    }

    /// `FontCache::AllocatePageForChar` — out-params mirror the C++ refs.
    pub fn allocate_page_for_char<A: FontTextureApi>(
        &mut self,
        api: &mut A,
        char_wide: i32,
        char_tall: i32,
        page_index: &mut i32,
        draw_x: &mut i32,
        draw_y: &mut i32,
        twide: &mut i32,
        ttall: &mut i32,
    ) -> bool {
        // see if there is room in the last page for this character
        let n_page_type = self.compute_page_type(char_tall);

        if n_page_type < 0 {
            return false;
        }

        *page_index = self.curr_page[n_page_type as usize];

        let mut n_next_x: i32 = 0;
        let mut b_needs_new_page = true;

        if *page_index > -1 {
            let idx = *page_index as usize;
            let page = &mut self.page_list[idx];

            n_next_x = page.next_x as i32 + char_wide;

            // make sure we have room on the current line of the texture page
            if n_next_x > page.wide as i32 {
                // move down a line
                page.next_x = 0;
                n_next_x = char_wide;
                page.next_y = (page.next_y as i32 + page.font_height as i32 + 1) as i16;
            }

            b_needs_new_page =
                (page.next_y as i32 + page.font_height as i32 + 1) > page.tall as i32;
        }

        if b_needs_new_page {
            // allocate a new page (`m_PageList.AddToTail()`)
            *page_index = self.page_list.len() as i32;
            self.page_list.push(Page::default());
            let idx = *page_index as usize;
            self.curr_page[n_page_type as usize] = *page_index;

            self.page_list[idx].texture_id = api.generate_texture() as i16;

            self.page_list[idx].font_height = S_P_FONT_PAGE_SIZE[n_page_type as usize] as i16;
            self.page_list[idx].wide = 256;
            self.page_list[idx].tall = 256;
            self.page_list[idx].next_x = 0;
            self.page_list[idx].next_y = 0;

            n_next_x = char_wide;

            // create empty texture
            let new_texture_id = self.page_list[idx].texture_id;
            api.create_texture(new_texture_id as i32, 256, 256);
        }

        // output the position
        let page = &mut self.page_list[*page_index as usize];
        *draw_x = page.next_x as i32;
        *draw_y = page.next_y as i32;
        *twide = page.wide as i32;
        *ttall = page.tall as i32;

        // update the next position to draw in
        page.next_x = (n_next_x + 1) as i16;

        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy)]
    struct MockFont {
        id: FontId,
        tall: i32,
        wide: i32,
    }
    impl VguiFont for MockFont {
        fn id(&self) -> FontId {
            self.id
        }
        fn get_tall(&self) -> i32 {
            self.tall
        }
        fn get_char_abc_wide(&self, _ch: u8, a: &mut i32, b: &mut i32, c: &mut i32) {
            *a = 1;
            *b = self.wide;
            *c = 2;
        }
        fn get_char_rgba(&self, ch: u8, _x: i32, _y: i32, _w: i32, _h: i32, rgba: &mut [u8]) {
            for byte in rgba.iter_mut() {
                *byte = ch;
            }
        }
    }

    #[derive(Default)]
    struct MockApi {
        next_id: i32,
        generated: Vec<i32>,
        created: Vec<(i32, i32, i32)>,
        bound: Vec<i32>,
        uploads: Vec<(i32, i32, i32, usize, i32, i32)>,
    }
    impl MockApi {
        fn new() -> Self {
            Self {
                next_id: 100,
                ..Default::default()
            }
        }
    }
    impl FontTextureApi for MockApi {
        fn bind_texture(&mut self, id: i32) {
            self.bound.push(id);
        }
        fn create_texture(&mut self, id: i32, w: i32, h: i32) {
            self.created.push((id, w, h));
        }
        fn upload_texture_block(&mut self, id: i32, x: i32, y: i32, rgba: &[u8], bw: i32, bh: i32) {
            self.uploads.push((id, x, y, rgba.len(), bw, bh));
        }
        fn generate_texture(&mut self) -> i32 {
            let id = self.next_id;
            self.next_id += 1;
            self.generated.push(id);
            id
        }
    }

    fn entry(font: FontId, ch: i8) -> CacheEntry {
        CacheEntry {
            font,
            ch,
            ..Default::default()
        }
    }

    #[test]
    fn new_head_self_linked_and_no_pages() {
        let cache = FontCache::new();
        assert_eq!(cache.curr_page(), &[-1; FONT_PAGE_SIZE_COUNT]);
        assert!(cache.page_list().is_empty());
        assert_eq!(cache.char_count(), 1); // LRU head only
        let head = cache.char_cache().element(cache.lru_list_head_index());
        assert_eq!(head.font, 0);
        assert_eq!(head.ch, 0);
        assert_eq!(head.next_entry, cache.lru_list_head_index());
        assert_eq!(head.prev_entry, cache.lru_list_head_index());
    }

    #[test]
    fn less_func_font_then_signed_ch() {
        assert!(FontCache::cache_entry_less_func(
            &entry(1, 65),
            &entry(2, 0)
        ));
        assert!(!FontCache::cache_entry_less_func(
            &entry(2, 0),
            &entry(1, 65)
        ));
        assert!(FontCache::cache_entry_less_func(
            &entry(1, -1),
            &entry(1, 0)
        ));
        assert!(!FontCache::cache_entry_less_func(
            &entry(1, 65),
            &entry(1, 65)
        ));
    }

    #[test]
    fn compute_page_type_boundaries() {
        let cache = FontCache::new();
        // strict `<`: exactly 16/32/64/128 fall into the *next* bucket
        assert_eq!(cache.compute_page_type(0), 0);
        assert_eq!(cache.compute_page_type(15), 0);
        assert_eq!(cache.compute_page_type(16), 1);
        assert_eq!(cache.compute_page_type(31), 1);
        assert_eq!(cache.compute_page_type(32), 2);
        assert_eq!(cache.compute_page_type(63), 2);
        assert_eq!(cache.compute_page_type(64), 3);
        assert_eq!(cache.compute_page_type(127), 3);
        assert_eq!(cache.compute_page_type(128), -1);
        assert_eq!(cache.compute_page_type(1000), -1);
        assert_eq!(cache.compute_page_type(-5), 0);
    }

    #[test]
    fn miss_uploads_then_hit_reuses() {
        let mut cache = FontCache::new();
        let mut api = MockApi::new();
        let font = MockFont {
            id: 7,
            tall: 20,
            wide: 5,
        };
        let (mut tex, mut coords) = (-1, [9.0f32; 4]);

        assert!(cache.get_texture_for_char(&font, b'A' as i8, &mut api, &mut tex, &mut coords));
        assert_eq!(tex, 100);
        assert_eq!(api.created, vec![(100, 256, 256)]);
        assert_eq!(api.bound, vec![100]);
        // buffer is the full 128*128*4 regardless of glyph size
        assert_eq!(api.uploads, vec![(100, 0, 0, 128 * 128 * 4, 5, 20)]);
        assert_eq!(coords, [0.0, 0.0, 5.0 / 256.0, 20.0 / 256.0]);
        // tall=20 -> bucket 32, fontHeight 32, nextX advanced 5+1
        assert_eq!(cache.page_list()[0].font_height, 32);
        assert_eq!(cache.page_list()[0].next_x, 6);
        assert_eq!(cache.curr_page()[FONT_PAGE_SIZE_32], 0);

        // hit: no new upload / texture
        assert!(cache.get_texture_for_char(&font, b'A' as i8, &mut api, &mut tex, &mut coords));
        assert_eq!(tex, 100);
        assert_eq!(api.uploads.len(), 1);
        assert_eq!(api.generated.len(), 1);

        // next char sits at x = previous nextX (5+1)
        assert!(cache.get_texture_for_char(&font, b'B' as i8, &mut api, &mut tex, &mut coords));
        assert_eq!(api.uploads[1], (100, 6, 0, 128 * 128 * 4, 5, 20));
        assert_eq!(coords, [6.0 / 256.0, 0.0, 11.0 / 256.0, 20.0 / 256.0]);

        // same ch, different font identity -> miss on the same page
        let other = MockFont { id: 8, ..font };
        assert!(cache.get_texture_for_char(&other, b'A' as i8, &mut api, &mut tex, &mut coords));
        assert_eq!(api.uploads.len(), 3);
        assert_eq!(api.uploads[2].1, 12); // drawX

        // LRU head still self-linked; inserted entries carry next/prev = 0
        let head = cache.char_cache().element(cache.lru_list_head_index());
        assert_eq!(head.next_entry, cache.lru_list_head_index());
        assert_eq!(cache.char_count(), 1 + 3);
    }

    #[test]
    fn line_wrap_moves_down_one_font_height() {
        let mut cache = FontCache::new();
        let mut api = MockApi::new();
        let font = MockFont {
            id: 1,
            tall: 10,
            wide: 100,
        }; // bucket 16
        let (mut tex, mut coords) = (0, [0.0f32; 4]);
        for ch in *b"abc" {
            assert!(cache.get_texture_for_char(&font, ch as i8, &mut api, &mut tex, &mut coords));
        }
        // x: 0 (next 101), 101 (101+100<=256, next 202),
        // third: 202+100>256 -> wrap to x=0, y += 16+1
        assert_eq!(api.uploads[1].1, 101);
        assert_eq!(api.uploads[2].1, 0);
        assert_eq!(api.uploads[2].2, 17);
        assert_eq!(cache.page_list().len(), 1);
    }

    #[test]
    fn vertical_overflow_allocates_new_page() {
        let mut cache = FontCache::new();
        let mut api = MockApi::new();
        // tall=120 -> bucket 128 (fontHeight 128); wrap line lands at y=129,
        // 129+128+1 > 256 -> new page.
        let font = MockFont {
            id: 1,
            tall: 120,
            wide: 200,
        };
        let (mut tex, mut coords) = (0, [0.0f32; 4]);
        assert!(cache.get_texture_for_char(&font, b'a' as i8, &mut api, &mut tex, &mut coords));
        let first_tex = tex;
        assert!(cache.get_texture_for_char(&font, b'b' as i8, &mut api, &mut tex, &mut coords));
        assert_ne!(tex, first_tex);
        assert_eq!(cache.page_list().len(), 2);
        assert_eq!(api.uploads[1].1, 0);
        assert_eq!(api.uploads[1].2, 0);
        assert_eq!(coords, [0.0, 0.0, 200.0 / 256.0, 120.0 / 256.0]);
        assert_eq!(cache.curr_page()[FONT_PAGE_SIZE_128], 1);
    }

    #[test]
    fn too_tall_char_fails_without_touching_api() {
        let mut cache = FontCache::new();
        let mut api = MockApi::new();
        let font = MockFont {
            id: 1,
            tall: 128,
            wide: 5,
        }; // no bucket: 128 !< 128
        let (mut tex, mut coords) = (-1, [9.0f32; 4]);
        assert!(!cache.get_texture_for_char(&font, b'A' as i8, &mut api, &mut tex, &mut coords));
        assert!(api.generated.is_empty() && api.uploads.is_empty() && api.created.is_empty());
        assert!(cache.page_list().is_empty());
        assert_eq!(coords, [0.0; 4]); // zeroed cacheitem.texCoords
    }

    #[test]
    fn failed_alloc_keeps_stale_static_texcoords() {
        // C++ `*texCoords` points at the function-static cacheitem, whose
        // texCoords survive from the previous miss; a failed lookup leaves
        // the caller seeing those stale coords.
        let mut cache = FontCache::new();
        let mut api = MockApi::new();
        let font = MockFont {
            id: 7,
            tall: 20,
            wide: 5,
        };
        let (mut tex, mut coords) = (-1, [9.0f32; 4]);
        assert!(cache.get_texture_for_char(&font, b'A' as i8, &mut api, &mut tex, &mut coords));
        let stale = coords;
        let tall_font = MockFont { tall: 128, ..font };
        assert!(!cache.get_texture_for_char(
            &tall_font,
            b'B' as i8,
            &mut api,
            &mut tex,
            &mut coords
        ));
        assert_eq!(coords, stale); // previous glyph's coords, not zeroed
    }

    #[test]
    fn allocate_out_params_and_next_x_plus_one() {
        let mut cache = FontCache::new();
        let mut api = MockApi::new();
        let (mut page, mut x, mut y, mut tw, mut th) = (-9, -9, -9, -9, -9);
        assert!(cache
            .allocate_page_for_char(&mut api, 30, 10, &mut page, &mut x, &mut y, &mut tw, &mut th));
        assert_eq!((page, x, y, tw, th), (0, 0, 0, 256, 256));
        assert_eq!(cache.page_list()[0].next_x, 31); // nNextX + 1
                                                     // tall >= 128: fails before page_index is written
        let mut page2 = -9;
        assert!(!cache.allocate_page_for_char(
            &mut api, 30, 128, &mut page2, &mut x, &mut y, &mut tw, &mut th
        ));
        assert_eq!(page2, -9);
    }
}
