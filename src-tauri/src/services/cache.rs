//! 统一分析缓存：key = fingerprint，容量按字节预算(默认 256MB)与条数上限(2000)双限，超限驱逐最旧
use crate::core::duplicate::Overlap;
use crate::state::Summary;
use std::collections::{HashMap, VecDeque};

pub const DEFAULT_MAX_ENTRIES: usize = 2000;
pub const DEFAULT_MAX_BYTES: usize = 256 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct CachedAnalysis {
    pub content: String,
    pub processed: String,
    pub encoding: String,
    pub enc_confidence: f64,
    pub modified: bool,
    pub overlaps: Vec<Overlap>,
    pub consecutives: Vec<Overlap>,
    pub summary: Summary,
}

impl CachedAnalysis {
    fn approx_bytes(&self) -> usize {
        self.content.len()
            + self.processed.len()
            + self.overlaps.len() * 64
            + self.consecutives.len() * 64
            + 128
    }
}

struct Node {
    value: CachedAnalysis,
    bytes: usize,
}

pub struct AnalysisCache {
    map: HashMap<String, Node>,
    order: VecDeque<String>,
    bytes: usize,
    max_entries: usize,
    max_bytes: usize,
}

#[derive(Clone, Debug, Default)]
pub struct CacheStats {
    pub entries: usize,
    pub bytes: usize,
}

impl Default for AnalysisCache {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_ENTRIES, DEFAULT_MAX_BYTES)
    }
}

impl AnalysisCache {
    pub fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
            bytes: 0,
            max_entries,
            max_bytes,
        }
    }

    fn touch(&mut self, key: &str) {
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
        self.order.push_back(key.to_string());
    }

    pub fn has(&self, key: &str) -> bool {
        self.map.contains_key(key)
    }

    pub fn get(&mut self, key: &str) -> Option<CachedAnalysis> {
        let v = self.map.get(key)?.value.clone();
        self.touch(key);
        Some(v)
    }

    pub fn put(&mut self, key: &str, value: CachedAnalysis) {
        if let Some(old) = self.map.remove(key) {
            self.bytes = self.bytes.saturating_sub(old.bytes);
            if let Some(pos) = self.order.iter().position(|k| k == key) {
                self.order.remove(pos);
            }
        }
        let bytes = value.approx_bytes();
        self.map.insert(key.to_string(), Node { value, bytes });
        self.order.push_back(key.to_string());
        self.bytes += bytes;
        self.evict();
    }

    fn evict(&mut self) {
        while (self.order.len() > self.max_entries
            || (self.bytes > self.max_bytes && self.order.len() > 1))
            && !self.order.is_empty()
        {
            if let Some(old_key) = self.order.pop_front() {
                if let Some(node) = self.map.remove(&old_key) {
                    self.bytes = self.bytes.saturating_sub(node.bytes);
                }
            }
        }
    }

    pub fn remove(&mut self, key: &str) {
        if let Some(node) = self.map.remove(key) {
            self.bytes = self.bytes.saturating_sub(node.bytes);
        }
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
    }

    pub fn clear(&mut self) -> CacheStats {
        let stats = CacheStats {
            entries: self.map.len(),
            bytes: self.bytes,
        };
        self.map.clear();
        self.order.clear();
        self.bytes = 0;
        stats
    }

    pub fn stats(&self) -> CacheStats {
        CacheStats {
            entries: self.map.len(),
            bytes: self.bytes,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(n: usize) -> CachedAnalysis {
        CachedAnalysis {
            content: "a".repeat(n),
            processed: String::new(),
            encoding: "UTF-8".into(),
            enc_confidence: 0.9,
            modified: false,
            overlaps: vec![],
            consecutives: vec![],
            summary: Summary::default(),
        }
    }

    #[test]
    fn lru_hit_evict_remove() {
        let mut c = AnalysisCache::new(2, 1024 * 1024);
        c.put("k1", mk(10));
        c.put("k2", mk(10));
        assert!(c.has("k1"));
        let _ = c.get("k1"); // k1 提升为最新，k2 成为最旧
        c.put("k3", mk(10)); // 驱逐 k2
        assert!(c.has("k1"));
        assert!(!c.has("k2"));
        assert!(c.has("k3"));
        c.remove("k3");
        assert!(!c.has("k3"));
        assert_eq!(c.stats().entries, 1);
        let stats = c.clear();
        assert_eq!(stats.entries, 1);
        assert_eq!(c.stats().entries, 0);
        // 字节预算驱逐
        let mut c2 = AnalysisCache::new(100, 1000);
        c2.put("a", mk(400));
        c2.put("b", mk(400));
        c2.put("c", mk(400));
        assert!(c2.stats().bytes <= 1000);
    }
}
