//! Cached raster tiles for heavy drawings (A4): pan and zoom paint cached 512 px
//! images rendered from `app_draw::to_svg_region` instead of thousands of paths.
//!
//! Budget constants are at the top so they are easy to tune; measured use is in
//! docs/RAM.md.

use std::collections::{HashSet, VecDeque};
use std::sync::Arc;

use app_draw::Rect;
use gpui_kit::RenderImage;

pub(super) const TILE_PX: i64 = 512;
/// Extra rendered border around each tile so scaling never shows seams.
pub(super) const OVERLAP_PX: u32 = 2;
/// Hard cache limits: whichever is reached first evicts the least recently used tile.
pub(super) const MAX_TILES: usize = 96;
pub(super) const MAX_BYTES: usize = 96 * 1024 * 1024;
/// Background renders in flight at once.
pub(super) const MAX_IN_FLIGHT: usize = 4;
/// Drawings with fewer visible elements stay on live vectors only.
pub(super) const LIVE_MIN_VISIBLE: usize = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct TileKey {
    pub generation: u64,
    pub level: i32,
    pub tx: i64,
    pub ty: i64,
}

#[derive(Clone)]
pub(super) struct Tile {
    pub key: TileKey,
    pub image: Arc<RenderImage>,
}

struct Entry {
    key: TileKey,
    image: Option<Arc<RenderImage>>,
    bytes: usize,
}

pub(super) struct TileCache {
    generation: u64,
    entries: VecDeque<Entry>,
    bytes: usize,
    in_flight: HashSet<TileKey>,
}

impl TileCache {
    pub(super) fn new() -> Self {
        Self {
            generation: 0,
            entries: VecDeque::new(),
            bytes: 0,
            in_flight: HashSet::new(),
        }
    }

    pub(super) fn generation(&self) -> u64 {
        self.generation
    }

    /// Everything cached is stale: theme/ink change, an edit commit, undo or reload.
    pub(super) fn bump(&mut self) {
        self.generation += 1;
        self.entries.clear();
        self.bytes = 0;
        self.in_flight.clear();
    }

    pub(super) fn snapshot(&self) -> Vec<Tile> {
        self.entries
            .iter()
            .filter_map(|e| {
                Some(Tile {
                    key: e.key,
                    image: e.image.clone()?,
                })
            })
            .collect()
    }

    /// Whether the tile is cached; touches it as most recently used.
    pub(super) fn contains(&mut self, key: TileKey) -> bool {
        let Some(pos) = self.entries.iter().position(|e| e.key == key) else {
            return false;
        };
        if let Some(entry) = self.entries.remove(pos) {
            self.entries.push_front(entry);
        }
        true
    }

    pub(super) fn begin_in_flight(&mut self, key: TileKey) -> bool {
        if self.in_flight.len() >= MAX_IN_FLIGHT || self.in_flight.contains(&key) {
            return false;
        }
        self.in_flight.insert(key);
        true
    }

    pub(super) fn complete(&mut self, key: TileKey, image: Option<Arc<RenderImage>>) {
        self.in_flight.remove(&key);
        if key.generation != self.generation {
            return;
        }
        let Some(image) = image else {
            return;
        };
        let bytes = image.as_bytes(0).map_or(0, |b| b.len());
        self.upsert(key, Some(image), bytes);
    }

    fn upsert(&mut self, key: TileKey, image: Option<Arc<RenderImage>>, bytes: usize) {
        if let Some(pos) = self.entries.iter().position(|e| e.key == key)
            && let Some(old) = self.entries.remove(pos)
        {
            self.bytes -= old.bytes;
        }
        self.entries.push_front(Entry { key, image, bytes });
        self.bytes += bytes;
        while self.bytes > MAX_BYTES || self.entries.len() > MAX_TILES {
            let Some(entry) = self.entries.pop_back() else {
                break;
            };
            self.bytes -= entry.bytes;
        }
    }

    #[cfg(test)]
    fn insert_dummy(&mut self, tx: i64, bytes: usize) {
        self.upsert(
            TileKey {
                generation: self.generation,
                level: 0,
                tx,
                ty: 0,
            },
            None,
            bytes,
        );
    }
}

pub(super) fn level_for_zoom(zoom: f32) -> i32 {
    (zoom.max(0.0001).log2().round() as i32).clamp(-12, 12)
}

pub(super) fn scale_of_level(level: i32) -> f32 {
    2f32.powi(level)
}

pub(super) fn tile_world_size(level: i32) -> f32 {
    TILE_PX as f32 / scale_of_level(level)
}

pub(super) fn tile_rect(level: i32, tx: i64, ty: i64) -> Rect {
    let w = tile_world_size(level);
    Rect::new(tx as f32 * w, ty as f32 * w, w, w)
}

/// The padded scene region rendered for a tile.
pub(super) fn tile_region(level: i32, tx: i64, ty: i64) -> Rect {
    tile_rect(level, tx, ty).inflate(OVERLAP_PX as f32 / scale_of_level(level))
}

/// Inclusive tile coordinate range at `level` covering `world`.
pub(super) fn tile_range(level: i32, world: &Rect) -> (i64, i64, i64, i64) {
    let w = tile_world_size(level);
    let tx0 = (world.x.min(world.right()) / w).floor() as i64;
    let tx1 = (world.x.max(world.right()) / w).floor() as i64;
    let ty0 = (world.y.min(world.bottom()) / w).floor() as i64;
    let ty1 = (world.y.max(world.bottom()) / w).floor() as i64;
    (tx0, tx1, ty0, ty1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_never_exceeds_tile_or_byte_budget() {
        let mut cache = TileCache::new();
        for tx in 0..200 {
            cache.insert_dummy(tx, 1024);
        }
        assert!(cache.entries.len() <= MAX_TILES);
        // Least recently used (oldest) tiles were evicted.
        assert!(cache.contains(TileKey {
            generation: 0,
            level: 0,
            tx: 199,
            ty: 0
        }));
        assert!(!cache.contains(TileKey {
            generation: 0,
            level: 0,
            tx: 0,
            ty: 0
        }));
        let mut big = TileCache::new();
        big.insert_dummy(0, MAX_BYTES / 2 + 1);
        big.insert_dummy(1, MAX_BYTES / 2 + 1);
        assert_eq!(big.entries.len(), 1, "one tile fits in the byte budget");
        assert!(big.bytes <= MAX_BYTES);
        big.bump();
        assert!(big.snapshot().is_empty());
        assert_eq!(big.bytes, 0);
    }

    #[test]
    fn tile_levels_and_ranges_round_trip() {
        assert_eq!(level_for_zoom(1.0), 0);
        assert_eq!(level_for_zoom(0.015), -6);
        let level = -6;
        let w = tile_world_size(level);
        let rect = tile_rect(level, 2, -3);
        assert_eq!((rect.x, rect.y, rect.w, rect.h), (2.0 * w, -3.0 * w, w, w));
        let region = tile_region(level, 2, -3);
        assert_eq!(
            region.w * scale_of_level(level),
            (TILE_PX + 2 * i64::from(OVERLAP_PX)) as f32
        );
        let (x0, x1, y0, y1) = tile_range(level, &Rect::new(0.0, 0.0, w * 1.5, w * 0.5));
        assert_eq!((x0, x1, y0, y1), (0, 1, 0, 0));
    }
}
