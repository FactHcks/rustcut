use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use rustcut_core::{MediaId, TimeUs};
use rustcut_render::RgbaFrame;

/// Strict default RAM ceiling: 512 MiB.
pub const DEFAULT_MAX_CACHE_BYTES: usize = 512 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FrameCacheKey {
    pub media_id: MediaId,
    /// Quantized frame bucket in microseconds (e.g. rounded to nearest frame).
    pub frame_bucket_us: TimeUs,
    pub width: u32,
    pub height: u32,
}

/// Strictly bounded LRU cache of decoded RGBA frames guaranteeing `current_bytes <= max_bytes`.
pub struct LruFrameCache {
    max_bytes: usize,
    current_bytes: usize,
    map: HashMap<FrameCacheKey, (Arc<RgbaFrame>, usize)>,
    /// Front = least recently used, Back = most recently used.
    order: VecDeque<FrameCacheKey>,
}

impl Default for LruFrameCache {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_CACHE_BYTES)
    }
}

impl LruFrameCache {
    pub fn new(max_bytes: usize) -> Self {
        Self {
            max_bytes: max_bytes.min(DEFAULT_MAX_CACHE_BYTES),
            current_bytes: 0,
            map: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    pub fn max_bytes(&self) -> usize {
        self.max_bytes
    }

    pub fn current_bytes(&self) -> usize {
        self.current_bytes
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn clear(&mut self) {
        self.map.clear();
        self.order.clear();
        self.current_bytes = 0;
    }

    pub fn get(&mut self, key: &FrameCacheKey) -> Option<Arc<RgbaFrame>> {
        let frame = self.map.get(key).map(|(f, _)| Arc::clone(f))?;
        self.touch(key);
        Some(frame)
    }

    /// Returns the temporally nearest cached frame for `media_id` (matching dimensions)
    /// so scrubbing large multi-GB clips never blanks out or stalls the UI thread.
    pub fn get_nearest(
        &self,
        media_id: MediaId,
        target_us: TimeUs,
        width: u32,
        height: u32,
    ) -> Option<Arc<RgbaFrame>> {
        self.map
            .iter()
            .filter(|(k, _)| k.media_id == media_id && k.width == width && k.height == height)
            .min_by_key(|(k, _)| (k.frame_bucket_us - target_us).abs())
            .map(|(_, (f, _))| Arc::clone(f))
    }

    /// Inserts a frame while strictly enforcing `self.current_bytes <= self.max_bytes`.
    pub fn insert(&mut self, key: FrameCacheKey, frame: RgbaFrame) -> Arc<RgbaFrame> {
        let size = frame.data.len();
        let arc = Arc::new(frame);

        if size > self.max_bytes {
            // Single frame exceeds total cache budget; return without retaining.
            return arc;
        }

        if let Some((_, old_size)) = self.map.remove(&key) {
            self.current_bytes = self.current_bytes.saturating_sub(old_size);
            self.remove_from_order(&key);
        }

        while self.current_bytes + size > self.max_bytes {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some((_, evicted_size)) = self.map.remove(&oldest) {
                self.current_bytes = self.current_bytes.saturating_sub(evicted_size);
            }
        }

        self.map.insert(key, (Arc::clone(&arc), size));
        self.order.push_back(key);
        self.current_bytes += size;
        debug_assert!(self.current_bytes <= self.max_bytes);
        arc
    }

    fn touch(&mut self, key: &FrameCacheKey) {
        self.remove_from_order(key);
        self.order.push_back(*key);
    }

    fn remove_from_order(&mut self, key: &FrameCacheKey) {
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
    }
}
