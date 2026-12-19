//! Порт `engine/common/zone.c` (DarkPlaces zone memory allocator, Xash3D)
//! на Rust: пулы (`mempool_t`), блоки (`memheader_t`) и clump'ы (`memclump_t`).
//!
//! # Дизайн / отклонения от C (важно)
//!
//! * **Арена вместо `malloc`.** Весь payload живёт в одном owned `Vec<u8>`
//!   ([`Zone::arena`]). C-указатели заменены индексами/смещениями:
//!   [`PoolId`] — аналог `mempool_t*`, [`BlockId`] — аналог `memheader_t*`,
//!   [`Offset`] — смещение data-области блока внутри арены (аналог
//!   указателя, который возвращал `Mem_Alloc`).
//! * **Метаданные вне арены.** Структуры pool/clump/header хранятся в
//!   `Vec<Pool>` / `Vec<Clump>` / `Vec<Block>` с индексами `prev`/`next`
//!   вместо сырых указателей. В арене лежат только block-байты clump'ов,
//!   payload'ы и хвостовой sentinel2-байт — как в C лежат данные.
//! * **Теги = пулы.** У блока в C нет поля tag: тег — это `pool` в заголовке
//!   (`Z_Malloc(size)` = `Mem_Alloc(host.mempool, size)`). Здесь тег —
//!   явный [`PoolId`], освобождение по тегу — [`Zone::empty_pool`] /
//!   [`Zone::mem_free_pool`] (аналоги `Mem_EmptyPool` / `Mem_FreePool`).
//! * **`Sys_Error` → паника / `Result`.** В C фатальные ошибки (битые
//!   sentinel'ы, double free, NULL pool) вызывают `Sys_Error` (аборт).
//!   Здесь есть два слоя: fallible `try_*` методы, возвращающие
//!   [`ZoneError`], и C-подобные обёртки (`alloc`, `free`, `free_pool`, …),
//!   которые паникуют с тем же текстом, что и `Sys_Error`.
//! * **Глобальный `poolchain` → инстанс.** В C пулы висят на глобальном
//!   списке. Здесь [`Zone`] владеет списком (`poolchain` head + `next`);
//!   порядок «новые первыми» сохранён. Глобального синглтона нет — создавайте
//!   свой `Zone` (аналог `host.mempool` создаётся как обычный пул).
//! * **Raw-указатели — только в unsafe API.** [`Zone::mem_alloc_raw`] /
//!   [`Zone::mem_free_raw`] / [`Zone::mem_realloc_raw`] зеркалят C-сигнатуры
//!   `_Mem_Alloc`/`_Mem_Free`/`_Mem_Realloc` и возвращают `*mut u8` в арены.
//!   Указатель инвалидируется любой следующей аллокацией, расширяющей
//!   арену (Vec realloc), — как и в C нельзя хранить указатель через
//!  alloc/free. Raw-указатель на сам пул не выдаётся: пул адресуется
//!   [`PoolId`], а не `*mut mempool_t`.
//! * **Утечка freed-регионов внутри арены.** В C `free(clump)` возвращает
//!   память malloc'у. Здесь регион clump/big-блока отравляется байтом
//!   `0xBF` (как `Q_memset(clump, 0xBF, …)` перед `free`) и остаётся в
//!   арене — free-list'а/компакции нет (см. SUMMARY, NEEDS).
//! * **Баг оригинала с `largestavailable` исправлен.** В C при неудачном
//!   поиске в clump'е выполняется `if( largest < j - i ) largest = j - i;`
//!   при том что `i >= j` всегда — выражение ≤ 0, поэтому largest остаётся
//!   0 и подсказка просто зануляется. Здесь считается реальная длина
//!   свободного прогона (на выбор блока не влияет: поиск по-прежнему
//!   first-fit, совпадает с C байт-в-байт по размещению).
//! * **`_Mem_FreePool(byte**)`** зеркалится как
//!   [`Zone::mem_free_pool`]`(&mut Option<PoolId>, …)` — при успехе слот
//!   становится `None`, `None` на входе = no-op (как `if( pool )` в C).
//! * **`Msg(...)` → `String`.** [`Zone::print_stats`] и
//!   [`Zone::print_list`] возвращают отформатированную строку вместо печати
//!   в консоль движка; цветовые коды `^3`/`^7` из оригинала сохранены.
//!   `Q_memprint` портирован как [`q_memprint`] (float-семантика crtlib.c).
//! * **Размеры C-структур** (для `realsize`-учёта) зафиксированы
//!   константами x86_64: [`HEADER_BYTES`]=56, [`POOL_BYTES`]=144,
//!   [`CLUMP_BYTES`]=65032. На другой платформе C мог бы дать иные значения.

use std::fmt;

// ---------------------------------------------------------------------------
// Константы из zone.c
// ---------------------------------------------------------------------------

/// `MEMCLUMPSIZE (65536 - 1536)` — размер block[] внутри clump'а.
pub const MEMCLUMPSIZE: usize = 65536 - 1536; // 64000
/// `MEMUNIT 8` — минимальный юнит аллокации в clump'е.
pub const MEMUNIT: usize = 8;
/// `MEMBITS (MEMCLUMPSIZE / MEMUNIT)` = 8000 бит в bitmap'е clump'а.
pub const MEMBITS: usize = MEMCLUMPSIZE / MEMUNIT;
/// `MEMBITINTS (MEMBITS / 32)` = 250 u32.
pub const MEMBITINTS: usize = MEMBITS / 32;

pub const MEMCLUMP_SENTINEL: u32 = 0xABAD_CAFE;
pub const MEMHEADER_SENTINEL1: u32 = 0xDEAD_F00D;
pub const MEMHEADER_SENTINEL2: u8 = 0xDF;

/// Порог clumping'а: `size < 4096` — в clump, иначе отдельная аллокация.
pub const CLUMP_THRESHOLD: usize = 4096;

/// `sizeof(memheader_t)` на x86_64: 6 указателей/size_t (48) + fileline (4)
/// + sentinel1 (4) = 56.
pub const HEADER_BYTES: usize = 56;
/// `sizeof(mempool_t)` на x86_64 = 144 (см. SUMMARY).
pub const POOL_BYTES: usize = 144;
/// `sizeof(memclump_t)` на x86_64: 64000 + 4 + 1000 + 4 (+pad 4) + 8 + 8 + 8
/// = 65032.
pub const CLUMP_BYTES: usize = 65032;

/// `char name[64]` в mempool_t (Q_strncpy оставляет место под NUL → 63).
pub const POOL_NAME_MAX: usize = 64;
/// Лимит проверки имени файла в `Mem_CheckFilename` (128 символов до NUL).
pub const FILENAME_CHECK_LEN: usize = 128;

/// Идентификатор пула (аналог `mempool_t*`).
pub type PoolId = usize;
/// Идентификатор блока (аналог `memheader_t*`).
pub type BlockId = usize;
/// Идентификатор clump'а (аналог `memclump_t*`).
pub type ClumpId = usize;
/// Смещение в арене (аналог указателя данные блока, как возвращал Mem_Alloc).
pub type Offset = usize;

// ---------------------------------------------------------------------------
// Ошибки (Sys_Error в C)
// ---------------------------------------------------------------------------

/// Ошибка аллокатора — аналог фатального `Sys_Error` в zone.c.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ZoneError {
    /// Пула нет / он уже освобождён (`Mem_Alloc: pool == NULL` и т.п.).
    UnknownPool(PoolId),
    /// Блока нет (никогда не существовал) или он уже освобождён.
    UnknownBlock(BlockId),
    /// `Mem_Free: data == NULL`.
    NullData,
    /// Двойное освобождение / блок не в цепочке пула.
    NotAllocatedOrDoubleFree { filename: String, fileline: i32 },
    /// `Mem_Alloc`/`_Mem_Free` с невалидным data-смещением.
    InvalidOffset(Offset),
    /// Битый `memheader_t.sentinel1` (DEADF00D).
    TrashedHeaderSentinel1 {
        allocated_at: String,
        allocated_line: i32,
        at: String,
        line: i32,
    },
    /// Байт 0xDF после данных перезаписан (переполнение буфера).
    TrashedHeaderSentinel2 {
        allocated_at: String,
        allocated_line: i32,
        at: String,
        line: i32,
    },
    /// Битый `memclump_t.sentinel1` (ABADCAFE).
    TrashedClumpSentinel1 { at: String, line: i32 },
    /// Битый `memclump_t.sentinel2` (ABADCAFE).
    TrashedClumpSentinel2 { at: String, line: i32 },
    /// Битый `mempool_t.sentinel1`.
    TrashedPoolSentinel1 {
        allocpool_at: String,
        allocpool_line: i32,
        at: String,
        line: i32,
    },
    /// Битый `mempool_t.sentinel2`.
    TrashedPoolSentinel2 {
        allocpool_at: String,
        allocpool_line: i32,
        at: String,
        line: i32,
    },
    /// `Mem_FreePool: pool already free` — пула нет в глобальной цепочке.
    PoolAlreadyFree { at: String, line: i32 },
    /// Адрес заголовка не выровнен по MEMUNIT внутри clump'а.
    /// В безопасном API недостижимо, сохранено для полноты зеркала C.
    #[allow(dead_code)]
    InvalidClumpAddress { at: String, line: i32 },
}

impl fmt::Display for ZoneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ZoneError::UnknownPool(p) => write!(f, "Mem_Alloc: pool == NULL (pool id {p})"),
            ZoneError::UnknownBlock(b) => write!(f, "Mem_Free: unknown block id {b}"),
            ZoneError::NullData => write!(f, "Mem_Free: data == NULL"),
            ZoneError::NotAllocatedOrDoubleFree { filename, fileline } => {
                write!(f, "Mem_Free: not allocated or double freed (free at {filename}:{fileline})")
            }
            ZoneError::InvalidOffset(o) => write!(f, "Mem_Free: invalid data offset {o}"),
            ZoneError::TrashedHeaderSentinel1 { allocated_at, allocated_line, at, line } => {
                write!(f, "Mem_Free: trashed header sentinel 1 (alloc at {allocated_at}:{allocated_line}, free at {at}:{line})")
            }
            ZoneError::TrashedHeaderSentinel2 { allocated_at, allocated_line, at, line } => {
                write!(f, "Mem_Free: trashed header sentinel 2 (alloc at {allocated_at}:{allocated_line}, free at {at}:{line})")
            }
            ZoneError::TrashedClumpSentinel1 { at, line } => {
                write!(f, "Mem_Free: trashed clump sentinel 1 (free at {at}:{line})")
            }
            ZoneError::TrashedClumpSentinel2 { at, line } => {
                write!(f, "Mem_Free: trashed clump sentinel 2 (free at {at}:{line})")
            }
            ZoneError::TrashedPoolSentinel1 { allocpool_at, allocpool_line, at, line } => {
                write!(f, "Mem_FreePool: trashed pool sentinel 1 (allocpool at {allocpool_at}:{allocpool_line}, freepool at {at}:{line})")
            }
            ZoneError::TrashedPoolSentinel2 { allocpool_at, allocpool_line, at, line } => {
                write!(f, "Mem_FreePool: trashed pool sentinel 2 (allocpool at {allocpool_at}:{allocpool_line}, freepool at {at}:{line})")
            }
            ZoneError::PoolAlreadyFree { at, line } => {
                write!(f, "Mem_FreePool: pool already free (freepool at {at}:{line})")
            }
            ZoneError::InvalidClumpAddress { at, line } => {
                write!(f, "Mem_Free: address not valid in clump (free at {at}:{line})")
            }
        }
    }
}

impl std::error::Error for ZoneError {}

/// Аналог `Sys_Error(...)` из C: паника с текстом сообщения.
pub fn sys_error(msg: impl fmt::Display) -> ! {
    panic!("Sys_Error: {msg}");
}

/// Порт `Mem_CheckFilename`: NULL или отсутствие NUL в первых 128 символах
/// → `"<corrupted>"`; иначе имя обрезается по первому NUL.
pub fn check_filename(filename: Option<&str>) -> String {
    let Some(name) = filename else {
        return "<corrupted>".to_string();
    };
    let bytes = name.as_bytes();
    let scan = bytes.len().min(FILENAME_CHECK_LEN);
    match bytes[..scan].iter().position(|&b| b == 0) {
        Some(end) => name[..end].to_string(),
        None if bytes.len() < FILENAME_CHECK_LEN => name.to_string(),
        None => "<corrupted>".to_string(),
    }
}

/// Порт `Q_memprint`/`Q_pretifymem(val, 2)` из crtlib.c: `> 1Mb` → " Mb",
/// `> 1Kb` → " Kb", иначе " bytes"; целые значения без дробной части,
/// иначе 2 знака с отсечением хвостовых нулей.
pub fn q_memprint(val: usize) -> String {
    let mut value = val as f32;
    let onekb = 1024.0f32;
    let onemb = onekb * onekb;
    let suffix: &str;
    if value > onemb {
        value /= onemb;
        suffix = " Mb";
    } else if value > onekb {
        value /= onekb;
        suffix = " Kb";
    } else {
        suffix = " bytes";
    }
    if (value - value.trunc()).abs() < 0.00001 {
        format!("{}{}", value as i64, suffix)
    } else {
        let s = format!("{value:.2}");
        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
        format!("{trimmed}{suffix}")
    }
}

/// Количество MEMUNIT-юнитов, занимаемых блоком в clump'е:
/// `(sizeof(memheader_t) + size + sizeof(int) + (MEMUNIT-1)) / MEMUNIT`.
fn needed_units(size: usize) -> usize {
    (HEADER_BYTES + size + 4 + (MEMUNIT - 1)) / MEMUNIT
}

// ---------------------------------------------------------------------------
// Метаданные (вне арены — отклонение, см. документацию модуля)
// ---------------------------------------------------------------------------

struct Pool {
    sentinel1: u32,
    sentinel2: u32,
    /// Голова цепочки блоков пула (`pool->chain`).
    chain: Option<BlockId>,
    /// Порядок clump'ов пула — как `clumpchain` в C (новые в конец).
    clumpchain: Vec<ClumpId>,
    totalsize: usize,
    realsize: usize,
    lastchecksize: usize,
    /// Следующий пул в глобальной цепочке (`pool->next`, к старым).
    next: Option<PoolId>,
    filename: String,
    fileline: i32,
    name: String,
    live: bool,
}

struct Clump {
    sentinel1: u32,
    sentinel2: u32,
    /// Смещение `block[0]` в арене.
    arena_offset: Offset,
    bits: [u32; MEMBITINTS],
    blocksinuse: usize,
    largestavailable: usize,
    pool: PoolId,
    live: bool,
}

impl Clump {
    fn bit(&self, i: usize) -> bool {
        self.bits[i >> 5] & (1u32 << (i & 31)) != 0
    }
}

struct Block {
    sentinel1: u32,
    prev: Option<BlockId>,
    next: Option<BlockId>,
    pool: PoolId,
    clump: Option<ClumpId>,
    /// Смещение заголовка в арене (`memheader_t*` в C).
    header_offset: Offset,
    /// Смещение данных в арене (то, что возвращал Mem_Alloc).
    data_offset: Offset,
    size: usize,
    filename: String,
    fileline: i32,
    live: bool,
}

/// Публичная копия метаданных блока.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockInfo {
    pub pool: PoolId,
    pub clump: Option<ClumpId>,
    pub header_offset: Offset,
    pub data_offset: Offset,
    pub size: usize,
    pub filename: String,
    pub fileline: i32,
    pub live: bool,
}

/// Публичная копия метаданных пула.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolInfo {
    pub name: String,
    pub filename: String,
    pub fileline: i32,
    pub totalsize: usize,
    pub realsize: usize,
    pub lastchecksize: usize,
    pub blocks: usize,
    pub clumps: usize,
    pub live: bool,
}

/// Публичная копия метаданных clump'а.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClumpInfo {
    pub pool: PoolId,
    pub arena_offset: Offset,
    pub blocksinuse: usize,
    pub largestavailable: usize,
    pub live: bool,
}

/// Фрагментация пула (в C отдельной статистики нет — считается из bitmap'ов;
/// свободные прогоны это «frags» внутри clump'ов).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PoolFrags {
    /// Живых блоков в пуле.
    pub blocks: usize,
    /// Живых clump'ов.
    pub clumps: usize,
    /// Больших (не-clump) блоков.
    pub big_blocks: usize,
    /// Занято MEMUNIT-юнитов в clump'ах (`blocksinuse` суммарно).
    pub blocks_in_use_units: usize,
    /// Свободно юнитов во всех clump'ах.
    pub free_units: usize,
    /// Число свободных прогонов (фрагментов) во всех clump'ах.
    pub free_runs: usize,
    /// Самый большой свободный прогон (в MEMUNIT-юнитах).
    pub largest_free_run: usize,
}

// ---------------------------------------------------------------------------
// Zone — аллокатор (аналог глобального состояния zone.c на один инстанс)
// ---------------------------------------------------------------------------

/// Zone memory allocator: владеет ареной, пулами, clump'ами и блоками.
pub struct Zone {
    arena: Vec<u8>,
    pools: Vec<Pool>,
    clumps: Vec<Clump>,
    blocks: Vec<Block>,
    /// Голова глобальной цепочки пулов (`poolchain`), новые — первыми.
    poolchain: Option<PoolId>,
}

/// Тип-алиас под более говорящее имя.
pub type ZoneAllocator = Zone;

impl Default for Zone {
    fn default() -> Self {
        Self::new()
    }
}

impl Zone {
    pub fn new() -> Self {
        Zone {
            arena: Vec::new(),
            pools: Vec::new(),
            clumps: Vec::new(),
            blocks: Vec::new(),
            poolchain: None,
        }
    }

    /// Байты арены (payload'ы, sentinel2-байты, отравленные freed-регионы).
    pub fn arena(&self) -> &[u8] {
        &self.arena
    }

    /// Мутабельный доступ к арене. Нужно только чтобы портить sentinel'ы
    /// (диагностика / тесты) — в нормальном коде не используйте.
    pub fn arena_mut(&mut self) -> &mut Vec<u8> {
        &mut self.arena
    }

    pub fn arena_len(&self) -> usize {
        self.arena.len()
    }

    fn live_pool(&self, pool: PoolId) -> Result<&Pool, ZoneError> {
        match self.pools.get(pool) {
            Some(p) if p.live => Ok(p),
            _ => Err(ZoneError::UnknownPool(pool)),
        }
    }

    fn live_block(&self, block: BlockId) -> Result<&Block, ZoneError> {
        match self.blocks.get(block) {
            Some(b) if b.live => Ok(b),
            _ => Err(ZoneError::UnknownBlock(block)),
        }
    }

    fn find_live_block_by_data(&self, data: Offset) -> Option<BlockId> {
        self.blocks
            .iter()
            .position(|b| b.live && b.data_offset == data)
    }

    // -- Pools -------------------------------------------------------------

    /// `_Mem_AllocPool(name, filename, fileline)`: создать пул, вставить
    /// в голову глобальной цепочки. Имя обрезается до 63 символов
    /// (`Q_strncpy(pool->name, name, sizeof(pool->name))`).
    pub fn alloc_pool(&mut self, name: &str, filename: &str, fileline: i32) -> PoolId {
        let name: String = name.chars().take(POOL_NAME_MAX - 1).collect();
        let id = self.pools.len();
        self.pools.push(Pool {
            sentinel1: MEMHEADER_SENTINEL1,
            sentinel2: MEMHEADER_SENTINEL1,
            chain: None,
            clumpchain: Vec::new(),
            totalsize: 0,
            realsize: POOL_BYTES,
            lastchecksize: 0,
            next: self.poolchain,
            filename: filename.to_string(),
            fileline,
            name,
            live: true,
        });
        self.poolchain = Some(id);
        id
    }

    /// Удобная обёртка без места вызова.
    pub fn create_pool(&mut self, name: &str) -> PoolId {
        self.alloc_pool(name, "", 0)
    }

    /// Глобальная цепочка пулов, новые первыми (`poolchain` в C).
    pub fn pools_chain(&self) -> Vec<PoolId> {
        let mut out = Vec::new();
        let mut cur = self.poolchain;
        while let Some(id) = cur {
            out.push(id);
            cur = self.pools[id].next;
        }
        out
    }

    pub fn pool_info(&self, pool: PoolId) -> Option<PoolInfo> {
        let p = self.pools.get(pool)?;
        Some(PoolInfo {
            name: p.name.clone(),
            filename: p.filename.clone(),
            fileline: p.fileline,
            totalsize: p.totalsize,
            realsize: p.realsize,
            lastchecksize: p.lastchecksize,
            blocks: self.pool_blocks(pool).len(),
            clumps: p.clumpchain.len(),
            live: p.live,
        })
    }

    pub fn pool_name(&self, pool: PoolId) -> Option<&str> {
        self.pools.get(pool).map(|p| p.name.as_str())
    }

    fn check_pool_sentinels(&self, pool: PoolId, at: &str, line: i32) -> Result<(), ZoneError> {
        let p = &self.pools[pool];
        if p.sentinel1 != MEMHEADER_SENTINEL1 {
            return Err(ZoneError::TrashedPoolSentinel1 {
                allocpool_at: check_filename(Some(&p.filename)),
                allocpool_line: p.fileline,
                at: at.to_string(),
                line,
            });
        }
        if p.sentinel2 != MEMHEADER_SENTINEL1 {
            return Err(ZoneError::TrashedPoolSentinel2 {
                allocpool_at: check_filename(Some(&p.filename)),
                allocpool_line: p.fileline,
                at: at.to_string(),
                line,
            });
        }
        Ok(())
    }

    /// Убрать пул из глобальной цепочки. `false` — пула в цепочке нет
    /// (в C это `Mem_FreePool: pool already free`).
    fn unlink_pool_from_chain(&mut self, pool: PoolId) -> bool {
        let mut cur = self.poolchain;
        let mut prev: Option<PoolId> = None;
        while let Some(id) = cur {
            if id == pool {
                let next = self.pools[id].next;
                match prev {
                    Some(p) => self.pools[p].next = next,
                    None => self.poolchain = next,
                }
                self.pools[id].next = None;
                return true;
            }
            prev = Some(id);
            cur = self.pools[id].next;
        }
        false
    }

    /// Fallible `_Mem_FreePool(byte**, …)`: `None`-слот — как `*poolptr ==
    /// NULL` в C, no-op. При успехе слот становится `None`.
    pub fn try_mem_free_pool(
        &mut self,
        slot: &mut Option<PoolId>,
        filename: &str,
        fileline: i32,
    ) -> Result<(), ZoneError> {
        let Some(pool) = *slot else {
            return Ok(());
        };
        if self.pools.get(pool).map(|p| !p.live).unwrap_or(true) || !self.pools_chain().contains(&pool)
        {
            return Err(ZoneError::PoolAlreadyFree {
                at: filename.to_string(),
                line: fileline,
            });
        }
        self.check_pool_sentinels(pool, filename, fileline)?;
        // В C сначала unlink из poolchain, потом free всех блоков.
        self.unlink_pool_from_chain(pool);
        while self.pools[pool].chain.is_some() {
            let head = self.pools[pool].chain.unwrap();
            self.try_free_block(head, filename, fileline)?;
        }
        self.pools[pool].live = false;
        *slot = None;
        Ok(())
    }

    /// `_Mem_FreePool` с семантикой `Sys_Error` (паника при ошибке).
    pub fn mem_free_pool(&mut self, slot: &mut Option<PoolId>, filename: &str, fileline: i32) {
        if let Err(e) = self.try_mem_free_pool(slot, filename, fileline) {
            sys_error(e);
        }
    }

    /// Fallible `_Mem_EmptyPool`: освободить все блоки пула, сам пул жив.
    /// После этого `totalsize == 0`, clump'ов не остаётся, `realsize`
    /// возвращается к [`POOL_BYTES`].
    pub fn try_empty_pool(
        &mut self,
        pool: PoolId,
        filename: &str,
        fileline: i32,
    ) -> Result<(), ZoneError> {
        self.live_pool(pool)?;
        self.check_pool_sentinels(pool, filename, fileline)?;
        while self.pools[pool].chain.is_some() {
            let head = self.pools[pool].chain.unwrap();
            self.try_free_block(head, filename, fileline)?;
        }
        Ok(())
    }

    /// `_Mem_EmptyPool` с паникой при ошибке.
    pub fn empty_pool(&mut self, pool: PoolId, filename: &str, fileline: i32) {
        if let Err(e) = self.try_empty_pool(pool, filename, fileline) {
            sys_error(e);
        }
    }

    // -- Alloc -------------------------------------------------------------

    /// Fallible `_Mem_Alloc(pool, size, filename, fileline)`.
    /// `size == 0` → `Ok(None)` (в C — `NULL`).
    pub fn try_mem_alloc(
        &mut self,
        pool: PoolId,
        size: usize,
        filename: &str,
        fileline: i32,
    ) -> Result<Option<BlockId>, ZoneError> {
        if size == 0 {
            return Ok(None);
        }
        self.live_pool(pool)?;
        self.pools[pool].totalsize += size;

        let (clump_id, header_offset) = if size < CLUMP_THRESHOLD {
            // ---- clumping (size < 4096) ----
            let needed = needed_units(size);
            let endbit = MEMBITS - needed;
            let clump_ids = self.pools[pool].clumpchain.clone();
            let mut chosen: Option<(ClumpId, usize)> = None;
            for cid in &clump_ids {
                let clump = &self.clumps[*cid];
                if clump.sentinel1 != MEMCLUMP_SENTINEL {
                    return Err(ZoneError::TrashedClumpSentinel1 {
                        at: filename.to_string(),
                        line: fileline,
                    });
                }
                if clump.sentinel2 != MEMCLUMP_SENTINEL {
                    return Err(ZoneError::TrashedClumpSentinel2 {
                        at: filename.to_string(),
                        line: fileline,
                    });
                }
                if clump.largestavailable >= needed {
                    // First-fit поиск свободного прогона длиной >= needed,
                    // начиная с бита < endbit (структура цикла как в C;
                    // largest считается корректно — см. документацию модуля).
                    let mut i = 0usize;
                    let mut largest = 0usize;
                    let mut found: Option<usize> = None;
                    'outer: while i < endbit {
                        if clump.bit(i) {
                            i += 1;
                            continue;
                        }
                        let j = i;
                        let k = i + needed;
                        while i < k {
                            if clump.bit(i) {
                                if largest < i - j {
                                    largest = i - j;
                                }
                                continue 'outer;
                            }
                            i += 1;
                        }
                        found = Some(j);
                        break;
                    }
                    match found {
                        Some(j) => {
                            chosen = Some((*cid, j));
                            break;
                        }
                        None => {
                            // Clump «соврал» про largestavailable или прогона
                            // нет — обновляем подсказку, как в C.
                            self.clumps[*cid].largestavailable = largest;
                        }
                    }
                }
            }
            let (cid, j) = match chosen {
                Some(v) => v,
                None => {
                    // Новый clump — в конец цепочки пула (как обход
                    // `clumpchainpointer` до NULL в C).
                    self.pools[pool].realsize += CLUMP_BYTES;
                    let base = self.arena.len();
                    self.arena.resize(base + MEMCLUMPSIZE, 0);
                    let cid = self.clumps.len();
                    self.clumps.push(Clump {
                        sentinel1: MEMCLUMP_SENTINEL,
                        sentinel2: MEMCLUMP_SENTINEL,
                        arena_offset: base,
                        bits: [0; MEMBITINTS],
                        blocksinuse: 0,
                        largestavailable: MEMBITS - needed,
                        pool,
                        live: true,
                    });
                    self.pools[pool].clumpchain.push(cid);
                    (cid, 0)
                }
            };
            let clump = &mut self.clumps[cid];
            clump.blocksinuse += needed;
            for u in j..j + needed {
                clump.bits[u >> 5] |= 1u32 << (u & 31);
            }
            let header_offset = clump.arena_offset + j * MEMUNIT;
            (Some(cid), header_offset)
        } else {
            // ---- big allocations are not clumped ----
            self.pools[pool].realsize += HEADER_BYTES + size + 4;
            let header_offset = self.arena.len();
            self.arena.resize(header_offset + HEADER_BYTES + size + 4, 0);
            (None, header_offset)
        };

        let data_offset = header_offset + HEADER_BYTES;
        // Q_memset(data, 0, size) и sentinel2 сразу после данных.
        self.arena[data_offset..data_offset + size].fill(0);
        self.arena[data_offset + size] = MEMHEADER_SENTINEL2;

        // Вставка в голову цепочки пула (append to head of list в C).
        let head = self.pools[pool].chain;
        let id = self.blocks.len();
        self.blocks.push(Block {
            sentinel1: MEMHEADER_SENTINEL1,
            prev: None,
            next: head,
            pool,
            clump: clump_id,
            header_offset,
            data_offset,
            size,
            filename: filename.to_string(),
            fileline,
            live: true,
        });
        if let Some(old_head) = head {
            self.blocks[old_head].prev = Some(id);
        }
        self.pools[pool].chain = Some(id);
        Ok(Some(id))
    }

    /// `_Mem_Alloc` с семантикой `Sys_Error` (паника при ошибке пула /
    /// битом sentinel'е clump'а). `size == 0` → `None` (C: NULL).
    pub fn mem_alloc(
        &mut self,
        pool: PoolId,
        size: usize,
        filename: &str,
        fileline: i32,
    ) -> Option<BlockId> {
        match self.try_mem_alloc(pool, size, filename, fileline) {
            Ok(v) => v,
            Err(e) => sys_error(e),
        }
    }

    /// Аллокация без явного места вызова (fileline = 0, filename = "").
    /// Для настоящего места вызова используйте [`Zone::mem_alloc`] или макрос `z_malloc!`.
    pub fn alloc(&mut self, pool: PoolId, size: usize) -> Option<BlockId> {
        self.mem_alloc(pool, size, "", 0)
    }

    /// `Z_Malloc`-стиль: аллокация по пулу-тегу, возвращает смещение данных
    /// в арене ([`Offset`], аналог возвращаемого `Mem_Alloc` указателя).
    pub fn z_malloc(
        &mut self,
        pool: PoolId,
        size: usize,
        filename: &str,
        fileline: i32,
    ) -> Option<Offset> {
        self.mem_alloc(pool, size, filename, fileline)
            .map(|id| self.blocks[id].data_offset)
    }

    // -- Free --------------------------------------------------------------

    fn check_block_sentinels(&self, block: BlockId, at: &str, line: i32) -> Result<(), ZoneError> {
        let b = &self.blocks[block];
        if b.sentinel1 != MEMHEADER_SENTINEL1 {
            return Err(ZoneError::TrashedHeaderSentinel1 {
                allocated_at: check_filename(Some(&b.filename)),
                allocated_line: b.fileline,
                at: at.to_string(),
                line,
            });
        }
        if self.arena[b.data_offset + b.size] != MEMHEADER_SENTINEL2 {
            return Err(ZoneError::TrashedHeaderSentinel2 {
                allocated_at: check_filename(Some(&b.filename)),
                allocated_line: b.fileline,
                at: at.to_string(),
                line,
            });
        }
        Ok(())
    }

    /// Fallible `Mem_FreeBlock`: проверка sentinel'ов, unlink из цепочки
    /// пула, возврат юнитов в clump (или освобождение clump'а/big-региона
    /// с отравлением `0xBF`).
    pub fn try_free_block(
        &mut self,
        block: BlockId,
        filename: &str,
        fileline: i32,
    ) -> Result<(), ZoneError> {
        {
            let b = self.live_block(block).map_err(|_| ZoneError::NotAllocatedOrDoubleFree {
                filename: filename.to_string(),
                fileline,
            })?;
            // sentinel1/sentinel2 проверяются до unlink, как в C.
            if b.sentinel1 != MEMHEADER_SENTINEL1 {
                return Err(ZoneError::TrashedHeaderSentinel1 {
                    allocated_at: check_filename(Some(&b.filename)),
                    allocated_line: b.fileline,
                    at: filename.to_string(),
                    line: fileline,
                });
            }
            if self.arena[b.data_offset + b.size] != MEMHEADER_SENTINEL2 {
                return Err(ZoneError::TrashedHeaderSentinel2 {
                    allocated_at: check_filename(Some(&b.filename)),
                    allocated_line: b.fileline,
                    at: filename.to_string(),
                    line: fileline,
                });
            }
        }
        // Снимаем поля в локальные копии, чтобы свободно мутировать Vec'и.
        let (pool, clump_id, header_offset, size, prev, next) = {
            let b = &self.blocks[block];
            (b.pool, b.clump, b.header_offset, b.size, b.prev, b.next)
        };
        // Проверка связности цепочки: prev.next == block (или block — голова
        // пула) и next.prev == block (C: "not allocated or double freed").
        let head_ok = match prev {
            Some(p) => self.blocks.get(p).map(|pb| pb.next == Some(block)).unwrap_or(false),
            None => self.pools.get(pool).map(|pl| pl.chain == Some(block)).unwrap_or(false),
        };
        let next_ok = match next {
            Some(n) => self.blocks.get(n).map(|nb| nb.prev == Some(block)).unwrap_or(false),
            None => true,
        };
        if !head_ok || !next_ok || !self.pools[pool].live {
            return Err(ZoneError::NotAllocatedOrDoubleFree {
                filename: filename.to_string(),
                fileline,
            });
        }
        // Unlink из двусвязного списка.
        match prev {
            Some(p) => self.blocks[p].next = next,
            None => self.pools[pool].chain = next,
        }
        if let Some(n) = next {
            self.blocks[n].prev = prev;
        }
        self.blocks[block].prev = None;
        self.blocks[block].next = None;
        self.blocks[block].live = false;

        self.pools[pool].totalsize -= size;

        match clump_id {
            Some(cid) => {
                let (s1, s2, base, mut blocksinuse) = {
                    let c = &self.clumps[cid];
                    (c.sentinel1, c.sentinel2, c.arena_offset, c.blocksinuse)
                };
                if s1 != MEMCLUMP_SENTINEL {
                    return Err(ZoneError::TrashedClumpSentinel1 {
                        at: filename.to_string(),
                        line: fileline,
                    });
                }
                if s2 != MEMCLUMP_SENTINEL {
                    return Err(ZoneError::TrashedClumpSentinel2 {
                        at: filename.to_string(),
                        line: fileline,
                    });
                }
                if (header_offset - base) % MEMUNIT != 0 {
                    return Err(ZoneError::InvalidClumpAddress {
                        at: filename.to_string(),
                        line: fileline,
                    });
                }
                let firstblock = (header_offset - base) / MEMUNIT;
                let endblock = firstblock + needed_units(size);
                blocksinuse = blocksinuse
                    .checked_sub(endblock - firstblock)
                    .unwrap_or(0);
                self.clumps[cid].blocksinuse = blocksinuse;
                for u in firstblock..endblock {
                    self.clumps[cid].bits[u >> 5] &= !(1u32 << (u & 31));
                }
                if blocksinuse == 0 {
                    // Unlink clump'а из цепочки пула и «free» с отравлением.
                    self.pools[pool].clumpchain.retain(|&x| x != cid);
                    self.pools[pool].realsize -= CLUMP_BYTES;
                    self.arena[base..base + MEMCLUMPSIZE].fill(0xBF);
                    let c = &mut self.clumps[cid];
                    c.live = false;
                    c.bits = [u32::MAX; MEMBITINTS];
                } else {
                    // Принудительно перепроверить largest на следующем alloc.
                    self.clumps[cid].largestavailable = MEMBITS - blocksinuse;
                }
            }
            None => {
                // Big-блок: realsize -= header + size + sizeof(int), free.
                self.pools[pool].realsize -= HEADER_BYTES + size + 4;
                let end = header_offset + HEADER_BYTES + size + 4;
                self.arena[header_offset..end].fill(0xBF);
            }
        }
        Ok(())
    }

    /// Fallible `_Mem_Free` по BlockId.
    pub fn try_mem_free(
        &mut self,
        block: BlockId,
        filename: &str,
        fileline: i32,
    ) -> Result<(), ZoneError> {
        self.try_free_block(block, filename, fileline)
    }

    /// `_Mem_Free` с паникой при ошибке (Sys_Error).
    pub fn mem_free(&mut self, block: BlockId, filename: &str, fileline: i32) {
        if let Err(e) = self.try_free_block(block, filename, fileline) {
            sys_error(e);
        }
    }

    /// Освободить блок; паника при double free / битом sentinel'е.
    pub fn free(&mut self, block: BlockId) {
        self.mem_free(block, "", 0)
    }

    /// Fallible освобождение по data-смещению (то, что возвращает z_malloc).
    pub fn try_free_offset(
        &mut self,
        data: Offset,
        filename: &str,
        fileline: i32,
    ) -> Result<(), ZoneError> {
        match self.find_live_block_by_data(data) {
            Some(id) => self.try_free_block(id, filename, fileline),
            None => Err(ZoneError::InvalidOffset(data)),
        }
    }

    /// Освобождение по data-смещению с паникой при ошибке.
    pub fn free_offset(&mut self, data: Offset) {
        if let Err(e) = self.try_free_offset(data, "", 0) {
            sys_error(e);
        }
    }

    // -- Realloc -----------------------------------------------------------

    /// Fallible `_Mem_Realloc`: `size == 0` → старый блок; тот же размер →
    /// тот же блок; иначе alloc + memcpy(min(old,new)) + free старого.
    /// `None` на входе = первая аллокация (C `if( memptr )` пропускает copy).
    pub fn try_realloc(
        &mut self,
        pool: PoolId,
        old: Option<BlockId>,
        size: usize,
        filename: &str,
        fileline: i32,
    ) -> Result<Option<BlockId>, ZoneError> {
        if size == 0 {
            return Ok(old);
        }
        let old_info = match old {
            Some(id) => {
                let b = self.live_block(id)?;
                if b.size == size {
                    return Ok(Some(id));
                }
                Some((id, b.pool, b.data_offset, b.size))
            }
            None => None,
        };
        let new_id = self
            .try_mem_alloc(pool, size, filename, fileline)?
            .expect("size > 0");
        if let Some((oid, _opool, odata, osize)) = old_info {
            let ndata = self.blocks[new_id].data_offset;
            let n = osize.min(size);
            self.arena.copy_within(odata..odata + n, ndata);
            self.try_free_block(oid, filename, fileline)?;
        }
        Ok(Some(new_id))
    }

    /// `_Mem_Realloc` с паникой при ошибке.
    pub fn realloc(
        &mut self,
        pool: PoolId,
        old: Option<BlockId>,
        size: usize,
        filename: &str,
        fileline: i32,
    ) -> Option<BlockId> {
        match self.try_realloc(pool, old, size, filename, fileline) {
            Ok(v) => v,
            Err(e) => sys_error(e),
        }
    }

    /// Realloc по data-смещениям (offset in → offset out).
    pub fn try_realloc_offset(
        &mut self,
        pool: PoolId,
        old_data: Option<Offset>,
        size: usize,
        filename: &str,
        fileline: i32,
    ) -> Result<Option<Offset>, ZoneError> {
        if size == 0 {
            return Ok(old_data);
        }
        let old_id = match old_data {
            Some(d) => Some(
                self.find_live_block_by_data(d)
                    .ok_or(ZoneError::InvalidOffset(d))?,
            ),
            None => None,
        };
        let new_id = self.try_realloc(pool, old_id, size, filename, fileline)?;
        Ok(new_id.map(|id| self.blocks[id].data_offset))
    }

    // -- Checks ------------------------------------------------------------

    /// `Mem_CheckAlloc(pool, data)`: блок с таким data-смещением жив и —
    /// если пул задан — принадлежит этому пулу. `pool: None` = все пулы
    /// (`Mem_IsAllocated` в C).
    pub fn is_allocated(&self, pool: Option<PoolId>, block: BlockId) -> bool {
        match self.blocks.get(block) {
            Some(b) if b.live => pool.map(|p| p == b.pool).unwrap_or(true),
            _ => false,
        }
    }

    /// Проверка по data-смещению: смещение ровно равно data живого блока
    /// (в C — равенство `header == (byte*)data - sizeof(memheader_t)`).
    pub fn is_allocated_offset(&self, pool: Option<PoolId>, data: Offset) -> bool {
        match self.find_live_block_by_data(data) {
            Some(id) => self.is_allocated(pool, id),
            None => false,
        }
    }

    /// `Mem_IsAllocatedExt(poolptr, data)` — зеркало с опциональным пулом.
    pub fn mem_is_allocated_ext(&self, pool: Option<PoolId>, data: Offset) -> bool {
        self.is_allocated_offset(pool, data)
    }

    /// `Mem_CheckHeaderSentinels(data, …)` по data-смещению.
    pub fn try_check_header_sentinels(
        &self,
        data: Offset,
        filename: &str,
        fileline: i32,
    ) -> Result<(), ZoneError> {
        let id = self
            .find_live_block_by_data(data)
            .ok_or(ZoneError::InvalidOffset(data))?;
        self.check_block_sentinels(id, filename, fileline)
    }

    fn check_clump_sentinels(&self, clump: ClumpId, at: &str, line: i32) -> Result<(), ZoneError> {
        let c = &self.clumps[clump];
        if c.sentinel1 != MEMCLUMP_SENTINEL {
            return Err(ZoneError::TrashedClumpSentinel1 {
                at: at.to_string(),
                line,
            });
        }
        if c.sentinel2 != MEMCLUMP_SENTINEL {
            return Err(ZoneError::TrashedClumpSentinel2 {
                at: at.to_string(),
                line,
            });
        }
        Ok(())
    }

    /// Fallible `_Mem_Check`: три прохода как в C — sentinel'ы пулов,
    /// sentinel'ы заголовков всех блоков, sentinel'ы clump'ов.
    pub fn try_check(&self, filename: &str, fileline: i32) -> Result<(), ZoneError> {
        let chain = self.pools_chain();
        for &pool in &chain {
            self.check_pool_sentinels(pool, filename, fileline)?;
        }
        for &pool in &chain {
            for block in self.pool_blocks(pool) {
                self.check_block_sentinels(block, filename, fileline)?;
            }
        }
        for &pool in &chain {
            for clump in self.pools[pool].clumpchain.clone() {
                self.check_clump_sentinels(clump, filename, fileline)?;
            }
        }
        Ok(())
    }

    /// `_Mem_Check` с паникой при ошибке.
    pub fn check(&self, filename: &str, fileline: i32) {
        if let Err(e) = self.try_check(filename, fileline) {
            sys_error(e);
        }
    }

    // -- Lists / stats -----------------------------------------------------

    /// Цепочка блоков пула, голова первой (порядок вставки — LIFO, как в C).
    pub fn pool_blocks(&self, pool: PoolId) -> Vec<BlockId> {
        let mut out = Vec::new();
        if let Some(p) = self.pools.get(pool) {
            let mut cur = p.chain;
            while let Some(id) = cur {
                out.push(id);
                cur = self.blocks[id].next;
            }
        }
        out
    }

    /// Цепочка clump'ов пула в порядке создания.
    pub fn pool_clumps(&self, pool: PoolId) -> Vec<ClumpId> {
        self.pools.get(pool).map(|p| p.clumpchain.clone()).unwrap_or_default()
    }

    pub fn block_info(&self, block: BlockId) -> Option<BlockInfo> {
        self.blocks.get(block).map(|b| BlockInfo {
            pool: b.pool,
            clump: b.clump,
            header_offset: b.header_offset,
            data_offset: b.data_offset,
            size: b.size,
            filename: b.filename.clone(),
            fileline: b.fileline,
            live: b.live,
        })
    }

    /// Data-смещение блока (None, если блок мёртв/не существует).
    pub fn data_offset(&self, block: BlockId) -> Option<Offset> {
        self.blocks
            .get(block)
            .filter(|b| b.live)
            .map(|b| b.data_offset)
    }

    pub fn block_size(&self, block: BlockId) -> Option<usize> {
        self.blocks.get(block).filter(|b| b.live).map(|b| b.size)
    }

    /// Payload живого блока срезом арены.
    pub fn block_data(&self, block: BlockId) -> Option<&[u8]> {
        let b = self.blocks.get(block).filter(|b| b.live)?;
        Some(&self.arena[b.data_offset..b.data_offset + b.size])
    }

    /// Payload живого блока срезом арены (мутабельно).
    pub fn block_data_mut(&mut self, block: BlockId) -> Option<&mut [u8]> {
        let (off, size) = {
            let b = self.blocks.get(block).filter(|b| b.live)?;
            (b.data_offset, b.size)
        };
        Some(&mut self.arena[off..off + size])
    }

    /// Payload по data-смещению.
    pub fn data_slice(&self, data: Offset) -> Option<&[u8]> {
        let id = self.find_live_block_by_data(data)?;
        self.block_data(id)
    }

    /// Payload по data-смещению (мутабельно).
    pub fn data_slice_mut(&mut self, data: Offset) -> Option<&mut [u8]> {
        let id = self.find_live_block_by_data(data)?;
        self.block_data_mut(id)
    }

    pub fn clump_info(&self, clump: ClumpId) -> Option<ClumpInfo> {
        self.clumps.get(clump).map(|c| ClumpInfo {
            pool: c.pool,
            arena_offset: c.arena_offset,
            blocksinuse: c.blocksinuse,
            largestavailable: c.largestavailable,
            live: c.live,
        })
    }

    /// Фрагментация пула по bitmap'ам clump'ов + счётчики блоков.
    pub fn pool_frags(&self, pool: PoolId) -> Option<PoolFrags> {
        let p = self.pools.get(pool)?;
        let mut frags = PoolFrags {
            clumps: p.clumpchain.len(),
            ..Default::default()
        };
        for &cid in &p.clumpchain {
            let c = &self.clumps[cid];
            frags.blocks_in_use_units += c.blocksinuse;
            let mut run = 0usize;
            for i in 0..MEMBITS {
                if c.bit(i) {
                    if run > 0 {
                        frags.free_runs += 1;
                        frags.largest_free_run = frags.largest_free_run.max(run);
                        run = 0;
                    }
                } else {
                    run += 1;
                }
            }
            if run > 0 {
                frags.free_runs += 1;
                frags.largest_free_run = frags.largest_free_run.max(run);
            }
        }
        frags.free_units = frags.clumps * MEMBITS - frags.blocks_in_use_units;
        for &bid in &self.pool_blocks(pool) {
            frags.blocks += 1;
            if self.blocks[bid].clump.is_none() {
                frags.big_blocks += 1;
            }
        }
        Some(frags)
    }

    /// `(кол-во живых пулов, суммарный totalsize, суммарный realsize)` —
    /// то, что печатает `Mem_PrintStats` (сначала `Mem_Check`).
    pub fn global_stats(&self) -> (usize, usize, usize) {
        let mut count = 0;
        let (mut size, mut realsize) = (0usize, 0usize);
        for pool in self.pools_chain() {
            count += 1;
            size += self.pools[pool].totalsize;
            realsize += self.pools[pool].realsize;
        }
        (count, size, realsize)
    }

    /// `Mem_PrintStats` как строка (в C — `Mem_Check()` + два `Msg`).
    pub fn print_stats(&self) -> String {
        self.check("", 0);
        let (count, size, realsize) = self.global_stats();
        format!(
            "^3{count}^7 memory pools, totalling: ^1{}\nTotal allocated size: ^1{}\n",
            q_memprint(size),
            q_memprint(realsize)
        )
    }

    /// `Mem_PrintList(min)` как строка. Мутирует `lastchecksize`
    /// (в C тоже), поэтому `&mut self`. В отличие от C, дельта считается
    /// знаковой (в C беззнаковый вычитаемый размер печатается как %li).
    pub fn print_list(&mut self, min_allocationsize: usize) -> String {
        self.check("", 0);
        let mut out = String::from("memory pool list:\n  ^3size                    name\n");
        for pool in self.pools_chain() {
            let (total, real, last, name) = {
                let p = &self.pools[pool];
                (p.totalsize, p.realsize, p.lastchecksize, p.name.clone())
            };
            let delta = total as i64 - last as i64;
            if delta != 0 {
                out.push_str(&format!(
                    "{:5}k ({:5}k actual) {} (^7{:+3} byte change)\n",
                    (total + 1023) / 1024,
                    (real + 1023) / 1024,
                    name,
                    delta
                ));
            } else {
                out.push_str(&format!(
                    "{:5}k ({:5}k actual) {}\n",
                    (total + 1023) / 1024,
                    (real + 1023) / 1024,
                    name
                ));
            }
            self.pools[pool].lastchecksize = total;
            for block in self.pool_blocks(pool) {
                let b = &self.blocks[block];
                if b.size >= min_allocationsize {
                    let fname = check_filename(Some(&b.filename));
                    out.push_str(&format!("{:10} bytes allocated at {fname}:{}\n", b.size, b.fileline));
                }
            }
        }
        out
    }

    // -- Тестовые хуки порчи sentinel'ов -----------------------------------
    // В C порча происходит внешними записями в память; здесь — явные хуки,
    // чтобы пути ошибок Sys_Error были тестируемы без unsafe.

    /// Намеренно сломать header sentinel1 блока (метаданные).
    #[doc(hidden)]
    pub fn corrupt_header_sentinel1_for_test(&mut self, block: BlockId) {
        if let Some(b) = self.blocks.get_mut(block) {
            b.sentinel1 = 0;
        }
    }

    /// Намеренно сломать header sentinel2 блока (байт 0xDF в арене) —
    /// имитация переполнения буфера пользователем.
    #[doc(hidden)]
    pub fn corrupt_sentinel2_for_test(&mut self, block: BlockId) {
        if let Some(b) = self.blocks.get(block).filter(|b| b.live) {
            let at = b.data_offset + b.size;
            self.arena[at] ^= 0xFF;
        }
    }

    /// Намеренно сломать clump sentinel1.
    #[doc(hidden)]
    pub fn corrupt_clump_sentinel1_for_test(&mut self, clump: ClumpId) {
        if let Some(c) = self.clumps.get_mut(clump) {
            c.sentinel1 = 0;
        }
    }

    /// Намеренно сломать pool sentinel1.
    #[doc(hidden)]
    pub fn corrupt_pool_sentinel_for_test(&mut self, pool: PoolId) {
        if let Some(p) = self.pools.get_mut(pool) {
            p.sentinel1 = 0;
        }
    }
}

// ---------------------------------------------------------------------------
// Raw unsafe API — зеркало C-сигнатур _Mem_Alloc/_Mem_Free/_Mem_Realloc.
// Указатели указывают внутрь арены и инвалидируются следующей аллокацией,
// расширяющей арену; между вызовами храните Offset, а не указатель.
// ---------------------------------------------------------------------------

impl Zone {
    /// Смещение сырого указателя в арене (`ptrdiff` от базы арены).
    ///
    /// # Safety
    /// `ptr` должен указывать внутрь арены или быть null; иначе UB —
    /// та же ответственность, что в C при `Mem_Free(чужой_указатель)`.
    pub unsafe fn raw_offset_of(&self, ptr: *const u8) -> Option<Offset> {
        if ptr.is_null() {
            return None;
        }
        let base = self.arena.as_ptr();
        let off = unsafe { ptr.offset_from(base) };
        if off < 0 || off as usize >= self.arena.len() {
            None
        } else {
            Some(off as usize)
        }
    }

    /// Сырой указатель на данные по смещению (null, если за пределами арены).
    ///
    /// # Safety
    /// Возвращаемый указатель валиден только до следующей мутации арены,
    /// изменяющей её len/capacity. Чтения/записи по нему — ответственность
    /// вызывающего, как при работе с указателем из `Mem_Alloc` в C.
    pub unsafe fn raw_ptr_at(&mut self, offset: Offset) -> *mut u8 {
        if offset >= self.arena.len() {
            std::ptr::null_mut()
        } else {
            unsafe { self.arena.as_mut_ptr().add(offset) }
        }
    }

    /// `_Mem_Alloc` → `*mut u8` (null при size == 0). Паника — аналог Sys_Error.
    ///
    /// # Safety
    /// См. [`Zone::raw_ptr_at`]: указатель нельзя хранить через вызовы
    /// `mem_alloc_raw`/`mem_realloc_raw`/создание clump'ов.
    pub unsafe fn mem_alloc_raw(
        &mut self,
        pool: PoolId,
        size: usize,
        filename: &str,
        fileline: i32,
    ) -> *mut u8 {
        match self.mem_alloc(pool, size, filename, fileline) {
            Some(id) => unsafe { self.raw_ptr_at(self.blocks[id].data_offset) },
            None => std::ptr::null_mut(),
        }
    }

    /// `_Mem_Free(void* data)` по сырому указателю. Null → паника
    /// (`Mem_Free: data == NULL`), как в C.
    ///
    /// # Safety
    /// `ptr` обязан быть указателем, ранее возвращённым `mem_alloc_raw`
    /// именно этого экземпляра `Zone`, и блок ещё не освобождён.
    pub unsafe fn mem_free_raw(&mut self, ptr: *mut u8, filename: &str, fileline: i32) {
        if ptr.is_null() {
            sys_error(format!("Mem_Free: data == NULL (called at {filename}:{fileline})"));
        }
        let off = unsafe { self.raw_offset_of(ptr) }
            .unwrap_or_else(|| sys_error(format!("Mem_Free: pointer outside arena (free at {filename}:{fileline})")));
        if let Err(e) = self.try_free_offset(off, filename, fileline) {
            sys_error(e);
        }
    }

    /// `_Mem_Realloc` → `*mut u8`. При `size == 0` возвращается исходный
    /// указатель; при том же размере — тот же указатель (как в C).
    ///
    /// # Safety
    /// `ptr` — null (первая аллокация) или результат `mem_alloc_raw`
    /// этого экземпляра `Zone` для живого блока.
    pub unsafe fn mem_realloc_raw(
        &mut self,
        pool: PoolId,
        ptr: *mut u8,
        size: usize,
        filename: &str,
        fileline: i32,
    ) -> *mut u8 {
        if size == 0 {
            return ptr;
        }
        let old_id = if ptr.is_null() {
            None
        } else {
            let off = unsafe { self.raw_offset_of(ptr) }
                .unwrap_or_else(|| sys_error("Mem_Realloc: pointer outside arena"));
            Some(
                self.find_live_block_by_data(off)
                    .unwrap_or_else(|| sys_error(format!("Mem_Realloc: invalid offset {off}"))),
            )
        };
        let new_id = self.realloc(pool, old_id, size, filename, fileline);
        match new_id {
            Some(id) => unsafe { self.raw_ptr_at(self.blocks[id].data_offset) },
            None => std::ptr::null_mut(),
        }
    }
}

/// `Z_Malloc(size)` в стиле C-макроса: место вызова из `file!()`/`line!()`.
#[macro_export]
macro_rules! z_malloc {
    ($zone:expr, $pool:expr, $size:expr) => {
        $zone.z_malloc($pool, $size, file!(), line!() as i32)
    };
}

/// `Mem_AllocPool(name)` в стиле C-макроса.
#[macro_export]
macro_rules! z_alloc_pool {
    ($zone:expr, $name:expr) => {
        $zone.alloc_pool($name, file!(), line!() as i32)
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone_with_pool() -> (Zone, PoolId) {
        let mut z = Zone::new();
        let pool = z.alloc_pool("testpool", "test.rs", 10);
        (z, pool)
    }

    #[test]
    fn small_alloc_zeroed_sentinel_and_stats() {
        let (mut z, pool) = zone_with_pool();
        let b = z.mem_alloc(pool, 32, "test.rs", 42).unwrap();
        let off = z.data_offset(b).unwrap();
        // header лежит ровно перед данными, sentinel2 — сразу после payload
        assert_eq!(z.block_info(b).unwrap().header_offset, off - HEADER_BYTES);
        assert_eq!(z.arena()[off + 32], MEMHEADER_SENTINEL2);
        assert!(z.block_data(b).unwrap().iter().all(|&x| x == 0));
        assert_eq!(z.block_size(b), Some(32));
        assert_eq!(z.block_info(b).unwrap().fileline, 42);
        let info = z.pool_info(pool).unwrap();
        assert_eq!(info.totalsize, 32);
        // один clump создан: POOL_BYTES + CLUMP_BYTES
        assert_eq!(info.realsize, POOL_BYTES + CLUMP_BYTES);
        assert_eq!(info.clumps, 1);
        assert!(z.try_check("t", 1).is_ok());
        assert!(z.is_allocated(Some(pool), b));
        assert!(z.is_allocated_offset(Some(pool), off));
        z.mem_free(b, "t", 1);
        assert!(!z.is_allocated(Some(pool), b));
        // clump опустел и отравлен/освобождён из цепочки
        assert_eq!(z.pool_info(pool).unwrap().clumps, 0);
        assert_eq!(z.pool_info(pool).unwrap().realsize, POOL_BYTES);
        assert_eq!(z.pool_info(pool).unwrap().totalsize, 0);
        let clump = z.pool_clumps(pool);
        assert!(clump.is_empty());
        assert_eq!(z.arena()[0], 0xBF); // начало бывшего clump-региона
    }

    #[test]
    fn first_fit_reuses_freed_fragment() {
        let (mut z, pool) = zone_with_pool();
        let a = z.alloc(pool, 100).unwrap();
        let b = z.alloc(pool, 100).unwrap();
        let c = z.alloc(pool, 100).unwrap();
        let (ao, bo, co) = (z.data_offset(a).unwrap(), z.data_offset(b).unwrap(), z.data_offset(c).unwrap());
        assert!(ao < bo && bo < co);
        z.free(b);
        let frags = z.pool_frags(pool).unwrap();
        assert_eq!(frags.clumps, 1);
        assert!(frags.free_runs >= 1);
        assert!(frags.largest_free_run >= needed_units(100));
        let d = z.alloc(pool, 100).unwrap();
        // first-fit находит дыру от b в том же clump'е
        assert_eq!(z.data_offset(d).unwrap(), bo);
        assert_eq!(z.block_info(d).unwrap().clump, z.block_info(a).unwrap().clump);
        let _ = (ao, co);
    }

    #[test]
    fn threshold_4095_clumped_4096_big() {
        let (mut z, pool) = zone_with_pool();
        let small = z.alloc(pool, 4095).unwrap();
        assert!(z.block_info(small).unwrap().clump.is_some());
        let big = z.alloc(pool, 4096).unwrap();
        let bi = z.block_info(big).unwrap();
        assert!(bi.clump.is_none());
        let off = bi.data_offset;
        assert_eq!(z.arena()[off + 4096], MEMHEADER_SENTINEL2);
        let info = z.pool_info(pool).unwrap();
        assert_eq!(info.totalsize, 4095 + 4096);
        assert_eq!(info.realsize, POOL_BYTES + CLUMP_BYTES + HEADER_BYTES + 4096 + 4);
        z.free(big);
        assert_eq!(z.pool_info(pool).unwrap().realsize, POOL_BYTES + CLUMP_BYTES);
        z.free(small);
        assert_eq!(z.pool_info(pool).unwrap().realsize, POOL_BYTES);
    }

    #[test]
    fn zero_size_and_realloc_semantics() {
        let (mut z, pool) = zone_with_pool();
        assert_eq!(z.alloc(pool, 0), None);
        let b = z.mem_alloc(pool, 16, "t", 1).unwrap();
        z.block_data_mut(b).unwrap().copy_from_slice(&[7u8; 16]);
        // тот же размер — тот же блок
        let same = z.realloc(pool, Some(b), 16, "t", 2).unwrap();
        assert_eq!(same, b);
        // size 0 — старый блок без изменений
        assert_eq!(z.realloc(pool, Some(b), 0, "t", 3), Some(b));
        // grow: данные копируются, старый блок освобождён
        let g = z.realloc(pool, Some(b), 64, "t", 4).unwrap();
        assert_eq!(&z.block_data(g).unwrap()[..16], &[7u8; 16]);
        assert!(!z.is_allocated(Some(pool), b));
        // shrink: усечение до min(old,new)
        let s = z.realloc(pool, Some(g), 8, "t", 5).unwrap();
        assert_eq!(z.block_size(s), Some(8));
        assert_eq!(&z.block_data(s).unwrap()[..], &[7u8; 8]);
        // realloc от None = первая аллокация
        let n = z.realloc(pool, None, 24, "t", 6).unwrap();
        assert_eq!(z.block_size(n), Some(24));
    }

    #[test]
    fn double_free_and_sentinel_corruption_errors() {
        let (mut z, pool) = zone_with_pool();
        let b = z.alloc(pool, 24).unwrap();
        z.free(b);
        assert!(matches!(
            z.try_free_block(b, "t", 1),
            Err(ZoneError::NotAllocatedOrDoubleFree { .. })
        ));
        // sentinel2: пользователь переполнил буфер
        let c = z.alloc(pool, 24).unwrap();
        z.corrupt_sentinel2_for_test(c);
        assert!(matches!(
            z.try_free_block(c, "t", 2),
            Err(ZoneError::TrashedHeaderSentinel2 { .. })
        ));
        assert!(matches!(
            z.try_check("t", 3),
            Err(ZoneError::TrashedHeaderSentinel2 { .. })
        ));
        // header sentinel1 в метаданных
        let (mut z2, p2) = zone_with_pool();
        let d = z2.alloc(p2, 24).unwrap();
        z2.corrupt_header_sentinel1_for_test(d);
        assert!(matches!(
            z2.try_free_block(d, "t", 4),
            Err(ZoneError::TrashedHeaderSentinel1 { .. })
        ));
        // clump sentinel и pool sentinel видны через try_check
        let (mut z3, p3) = zone_with_pool();
        let e = z3.alloc(p3, 24).unwrap();
        let cid = z3.block_info(e).unwrap().clump.unwrap();
        z3.corrupt_clump_sentinel1_for_test(cid);
        assert!(matches!(
            z3.try_check("t", 5),
            Err(ZoneError::TrashedClumpSentinel1 { .. })
        ));
        let (mut z4, p4) = zone_with_pool();
        z4.corrupt_pool_sentinel_for_test(p4);
        assert!(matches!(
            z4.try_check("t", 6),
            Err(ZoneError::TrashedPoolSentinel1 { .. })
        ));
    }

    #[test]
    fn empty_and_free_pool_tag_semantics() {
        let mut z = Zone::new();
        let mut pa = Some(z.alloc_pool("A", "t", 1));
        let pb = z.alloc_pool("B", "t", 2);
        // глобальная цепочка: новые первыми
        assert_eq!(z.pools_chain(), vec![pb, pa.unwrap()]);
        let a1 = z.mem_alloc(pa.unwrap(), 100, "t", 3).unwrap();
        let a2 = z.mem_alloc(pa.unwrap(), 5000, "t", 4).unwrap(); // big
        let b1 = z.mem_alloc(pb, 100, "t", 5).unwrap();
        // Mem_EmptyPool(A): блоки A ушли, B не тронут
        z.try_empty_pool(pa.unwrap(), "t", 6).unwrap();
        assert!(!z.is_allocated(None, a1) && !z.is_allocated(None, a2));
        assert!(z.is_allocated(Some(pb), b1));
        assert_eq!(z.pool_info(pa.unwrap()).unwrap().totalsize, 0);
        assert_eq!(z.pool_info(pa.unwrap()).unwrap().realsize, POOL_BYTES);
        // Mem_FreePool(&A): слот обнулён, повторно — no-op для None
        z.mem_free_pool(&mut pa, "t", 7);
        assert_eq!(pa, None);
        z.mem_free_pool(&mut pa, "t", 8); // не паникует
        assert_eq!(z.pools_chain(), vec![pb]);
        assert!(z.is_allocated(Some(pb), b1));
        // повторный free уже освобождённого id — PoolAlreadyFree через try_
        let mut dead = Some(0usize.wrapping_add(9999));
        assert!(z.try_mem_free_pool(&mut dead, "t", 9).is_err());
        z.free(b1);
    }

    #[test]
    fn many_small_blocks_span_multiple_clumps() {
        let (mut z, pool) = zone_with_pool();
        // needed=133 юнита, в clump влезает ~60 блоков по 1000 байт
        let blocks: Vec<BlockId> = (0..200).map(|_| z.alloc(pool, 1000).unwrap()).collect();
        let frags = z.pool_frags(pool).unwrap();
        assert!(frags.clumps >= 3, "clumps={}", frags.clumps);
        assert_eq!(frags.blocks, 200);
        assert_eq!(frags.big_blocks, 0);
        assert!(blocks.iter().all(|&b| z.is_allocated(Some(pool), b)));
        assert_eq!(z.pool_info(pool).unwrap().totalsize, 200_000);
        assert!(z.try_check("t", 1).is_ok());
        z.try_empty_pool(pool, "t", 2).unwrap();
        assert_eq!(z.pool_info(pool).unwrap().totalsize, 0);
        assert_eq!(z.pool_info(pool).unwrap().clumps, 0);
    }

    #[test]
    fn print_list_tracks_delta_and_print_stats() {
        let (mut z, pool) = zone_with_pool();
        let _b = z.mem_alloc(pool, 2048, "some/file.c", 77).unwrap();
        let list1 = z.print_list(1024);
        assert!(list1.contains("testpool"), "{list1}");
        assert!(list1.contains("byte change"), "{list1}");
        assert!(list1.contains("2048 bytes allocated at some/file.c:77"), "{list1}");
        // второй вызов: lastchecksize обновлён — дельты нет
        let list2 = z.print_list(0);
        assert!(!list2.contains("byte change"), "{list2}");
        let stats = z.print_stats();
        assert!(stats.contains("1^7 memory pools"), "{stats}");
        assert!(stats.contains("2 Kb"), "{stats}"); // 2048 не > 2048? 2048 > 1024 → Kb
        let (count, size, _real) = z.global_stats();
        assert_eq!((count, size), (1, 2048));
    }

    #[test]
    fn check_filename_mirror() {
        assert_eq!(check_filename(None), "<corrupted>");
        assert_eq!(check_filename(Some("a/b.c")), "a/b.c");
        assert_eq!(check_filename(Some("a\0b")), "a");
        let long = "x".repeat(200);
        assert_eq!(check_filename(Some(&long)), "<corrupted>");
        let exact = "y".repeat(127);
        assert_eq!(check_filename(Some(&exact)), exact);
    }

    #[test]
    fn q_memprint_mirror() {
        assert_eq!(q_memprint(512), "512 bytes");
        assert_eq!(q_memprint(1024), "1024 bytes"); // не > 1Kb
        assert_eq!(q_memprint(2048), "2 Kb");
        assert_eq!(q_memprint(1536), "1.5 Kb");
        assert_eq!(q_memprint(3 * 1024 * 1024), "3 Mb");
    }

    #[test]
    fn pool_name_truncated_to_63() {
        let mut z = Zone::new();
        let long = "n".repeat(100);
        let p = z.alloc_pool(&long, "t", 1);
        assert_eq!(z.pool_name(p).unwrap().len(), 63);
    }

    #[test]
    fn offset_api_and_macro() {
        let mut z = Zone::new();
        let pool = z_alloc_pool!(z, "offpool");
        let off = z_malloc!(z, pool, 40).unwrap();
        assert!(z.data_slice(off).unwrap().iter().all(|&x| x == 0));
        z.data_slice_mut(off).unwrap()[0] = 0xAB;
        assert_eq!(z.arena()[off], 0xAB);
        assert!(z.is_allocated_offset(None, off));
        z.try_free_offset(off, "t", 1).unwrap();
        assert!(!z.is_allocated_offset(None, off));
        assert!(matches!(z.try_free_offset(off, "t", 2), Err(ZoneError::InvalidOffset(_))));
    }

    #[test]
    fn raw_api_roundtrip() {
        let (mut z, pool) = zone_with_pool();
        unsafe {
            let ptr = z.mem_alloc_raw(pool, 16, "raw.rs", 5);
            assert!(!ptr.is_null());
            ptr.write_bytes(0x5A, 16);
            let off = z.raw_offset_of(ptr).unwrap();
            assert_eq!(z.arena()[off], 0x5A);
            assert!(z.is_allocated_offset(Some(pool), off));
            let ptr2 = z.mem_realloc_raw(pool, ptr, 32, "raw.rs", 6);
            let off2 = z.raw_offset_of(ptr2).unwrap(); // мог переехать (first-fit)
            assert_eq!(std::slice::from_raw_parts(ptr2, 16), &[0x5Au8; 16]);
            z.mem_free_raw(ptr2, "raw.rs", 7);
            assert!(!z.is_allocated_offset(Some(pool), off2));
            // size 0 → null
            assert!(z.mem_alloc_raw(pool, 0, "raw.rs", 8).is_null());
            // realloc от null = alloc
            let p3 = z.mem_realloc_raw(pool, std::ptr::null_mut(), 8, "raw.rs", 9);
            assert!(!p3.is_null());
            z.mem_free_raw(p3, "raw.rs", 10);
        }
    }

    #[test]
    #[should_panic(expected = "Sys_Error")]
    fn panicking_wrapper_on_double_free() {
        let (mut z, pool) = zone_with_pool();
        let b = z.alloc(pool, 8).unwrap();
        z.free(b);
        z.free(b); // Sys_Error в C
    }

    #[test]
    fn unknown_pool_rejected() {
        let mut z = Zone::new();
        assert!(matches!(z.try_mem_alloc(42, 8, "t", 1), Err(ZoneError::UnknownPool(42))));
        assert_eq!(z.try_realloc_offset(42, None, 8, "t", 2), Err(ZoneError::UnknownPool(42)));
    }
}
