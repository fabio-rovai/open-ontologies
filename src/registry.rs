// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Ontology registry with TTL-based eviction and on-demand reload.
//!
//! The registry tracks the *currently loaded* ontology (a single active slot
//! at a time) along with the metadata needed to reload it cheaply from the
//! N-Quads compile cache.
//!
//! Lifecycle:
//!   1. `load_file(path, name, opts)` — parses (or reads cache), populates
//!      `Arc<GraphStore>`, records active entry.
//!   2. `touch()` — called by every read tool (`onto_query`, `onto_stats`, ...)
//!      to keep the active entry alive.
//!   3. Background `evictor_tick()` clears the in-memory store if the active
//!      entry has been idle for longer than `idle_ttl_secs`.
//!   4. `ensure_loaded()` — called by every read tool *before* using the graph;
//!      if the store was evicted, it restores the live snapshot, with the
//!      compile cache or source file as fallbacks.
use anyhow::{anyhow, Context, Result};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::cache::{CacheManager, SourceFingerprint};
use crate::config::CacheConfig;
use crate::graph::GraphStore;
use crate::state::StateDb;

/// Options accepted by `OntologyRegistry::load_file`.
#[derive(Debug, Clone, Default)]
pub struct LoadOptions {
    pub name: Option<String>,
    /// Re-parse the source on every `ensure_loaded` if its mtime/sha changed.
    pub auto_refresh: bool,
    /// Bypass the cache and re-parse from source unconditionally.
    pub force_recompile: bool,
}

/// Outcome of a load operation, returned to callers (and surfaced in tool JSON).
#[derive(Debug, Clone)]
pub struct LoadResult {
    pub name: String,
    pub source_path: String,
    pub triple_count: usize,
    /// "cache" if loaded from the N-Quads cache, "source" if re-parsed.
    pub origin: &'static str,
    pub cache_path: String,
}

#[derive(Debug)]
struct ActiveEntry {
    name: String,
    source_path: String,
    fingerprint: SourceFingerprint,
    cache_path: PathBuf,
    auto_refresh: bool,
    /// `Mutex<Instant>` to allow `&self`-touch from many threads.
    last_access: Mutex<Instant>,
    /// True after the in-memory store has been cleared by the evictor.
    /// Read tools must reload before using the graph.
    evicted: Mutex<bool>,
}

/// Registry of the active ontology. Wrapped in `Arc` and shared with the server.
pub struct OntologyRegistry {
    graph: Arc<GraphStore>,
    cache: CacheManager,
    config: CacheConfig,
    /// `Mutex<Option<ActiveEntry>>` — at most one entry is "active" at a time
    /// in this minimal model. Multi-slot extension is future work.
    active: Mutex<Option<ActiveEntry>>,
    /// Serializes graph lifecycle operations with active-slot changes.
    lifecycle_lock: Mutex<()>,
}

impl OntologyRegistry {
    pub fn new(graph: Arc<GraphStore>, db: StateDb, config: CacheConfig) -> Result<Self> {
        let cache_dir = PathBuf::from(crate::config::expand_tilde(&config.dir));
        let cache = CacheManager::new(cache_dir, db)?;
        Ok(Self {
            graph,
            cache,
            config,
            active: Mutex::new(None),
            lifecycle_lock: Mutex::new(()),
        })
    }

    pub fn config(&self) -> &CacheConfig {
        &self.config
    }

    pub fn cache(&self) -> &CacheManager {
        &self.cache
    }

    /// Load an RDF file into the graph, using the compile cache when valid.
    pub fn load_file(&self, path: &str, opts: LoadOptions) -> Result<LoadResult> {
        // Keep graph replacement and the active-slot update atomic with respect
        // to unload/reload operations. Otherwise an unload can clear the graph
        // while a concurrent load is still waiting to publish its active slot.
        let _lifecycle = self.lifecycle_lock.lock().unwrap();
        self.load_file_locked(path, opts)
    }

    fn load_file_locked(&self, path: &str, opts: LoadOptions) -> Result<LoadResult> {
        let path_obj = Path::new(path);
        if !path_obj.exists() {
            return Err(anyhow!("file not found: {}", path));
        }
        let name = opts.name.clone().unwrap_or_else(|| crate::cache::derive_name(path));
        let fp = SourceFingerprint::from_path(path_obj)?;

        // Decide load strategy: cache vs source.
        let existing = self.cache.get(&name)?;
        let cache_is_fresh = !opts.force_recompile
            && self.config.enabled
            && existing
                .as_ref()
                .map(|e| {
                    e.source_path == path
                        && e.source_mtime == fp.mtime_secs
                        && e.source_size == fp.size
                        && e.source_sha == fp.sha_prefix
                        && Path::new(&e.cache_path).exists()
                        // A cache written before the format carried graph
                        // names holds a flattened dataset. The source has not
                        // changed, so every other check passes and it would be
                        // read back as authoritative — recompile instead. One
                        // extra parse per ontology, once, and warm caches heal
                        // themselves instead of staying quietly wrong.
                        && Path::new(&e.cache_path).extension().and_then(|x| x.to_str())
                            == Some(crate::cache::CACHE_EXT)
                })
                .unwrap_or(false);

        let (triple_count, origin, cache_path) = if cache_is_fresh {
            let entry = existing.unwrap();
            let quads = std::fs::read_to_string(&entry.cache_path)
                .with_context(|| format!("read cache {}", entry.cache_path))?;
            let count = self.graph.replace_nquads(&quads)?;
            self.cache.touch(&name)?;
            (count, "cache", PathBuf::from(entry.cache_path))
        } else {
            let count = self
                .graph
                .replace_file(path)
                .with_context(|| format!("parse source {}", path))?;
            let cache_path = if self.config.enabled {
                let cp = self.cache.cache_path_for(&name, &fp.sha_prefix);
                // N-Quads, not N-Triples: the cache has to be able to give
                // back what it was given, and a named graph does not survive
                // the trip through a triple format.
                let quads = self.graph.serialize("nquads")?;
                CacheManager::atomic_write(&cp, &quads)?;
                self.cache.upsert(&name, path, &fp, &cp, count)?;
                cp
            } else {
                PathBuf::new()
            };
            (count, "source", cache_path)
        };

        // Record active entry.
        let mut active = self.active.lock().unwrap();
        *active = Some(ActiveEntry {
            name: name.clone(),
            source_path: path.to_string(),
            fingerprint: fp,
            cache_path: cache_path.clone(),
            auto_refresh: opts.auto_refresh,
            last_access: Mutex::new(Instant::now()),
            evicted: Mutex::new(false),
        });

        Ok(LoadResult {
            name,
            source_path: path.to_string(),
            triple_count,
            origin,
            cache_path: cache_path.to_string_lossy().into_owned(),
        })
    }

    /// Update `last_access` if there is an active entry.
    pub fn touch(&self) {
        if let Some(entry) = &*self.active.lock().unwrap() {
            *entry.last_access.lock().unwrap() = Instant::now();
        }
    }

    /// Make sure the in-memory store reflects the active entry.
    /// If the store was evicted, reload from cache (or source on refresh).
    /// No-op if no active entry exists.
    pub fn ensure_loaded(&self) -> Result<()> {
        // Serialize graph reloads with loads, unloads and eviction.
        let _lifecycle = self.lifecycle_lock.lock().unwrap();

        // Snapshot needed fields (avoid holding the active lock across reload).
        let needs_reload;
        let auto_refresh;
        let source_path;
        let stored_fp;
        let cache_path;
        let name;
        {
            let active_guard = self.active.lock().unwrap();
            let Some(entry) = active_guard.as_ref() else {
                return Ok(());
            };
            // Touch first.
            *entry.last_access.lock().unwrap() = Instant::now();
            needs_reload = *entry.evicted.lock().unwrap();
            auto_refresh = entry.auto_refresh;
            source_path = entry.source_path.clone();
            stored_fp = entry.fingerprint.clone();
            cache_path = entry.cache_path.clone();
            name = entry.name.clone();
        }

        // Auto-refresh: if the source file changed, recompile (even if not evicted).
        let mut refreshed = false;
        if auto_refresh && Path::new(&source_path).exists() {
            let cur = SourceFingerprint::from_path(Path::new(&source_path))?;
            if cur != stored_fp {
                // Source changed — re-parse and rewrite cache.
                let count = self.graph.replace_file(&source_path)?;
                let new_cache = self.cache.cache_path_for(&name, &cur.sha_prefix);
                let quads = self.graph.serialize("nquads")?;
                CacheManager::atomic_write(&new_cache, &quads)?;
                self.cache.upsert(&name, &source_path, &cur, &new_cache, count)?;

                let mut active_guard = self.active.lock().unwrap();
                if let Some(entry) = active_guard.as_mut() {
                    entry.fingerprint = cur;
                    entry.cache_path = new_cache;
                    *entry.evicted.lock().unwrap() = false;
                }
                refreshed = true;
            }
        }

        // A source change discards in-memory mutations by design, so the stale
        // eviction snapshot must go with them.
        if refreshed {
            let _ = std::fs::remove_file(Self::evict_snapshot_path(&cache_path));
        }

        if needs_reload && !refreshed {
            // Prefer the eviction snapshot: it holds the live state at eviction time
            // (mutations included), where the compile cache holds only the source's
            // compiled form. Consume it so it cannot go stale against a later load.
            let evict_path = Self::evict_snapshot_path(&cache_path);
            if evict_path.exists() {
                let quads = std::fs::read_to_string(&evict_path)?;
                self.graph.replace_nquads(&quads)?;
                let _ = std::fs::remove_file(&evict_path);
            } else if cache_path.exists() {
                let quads = std::fs::read_to_string(&cache_path)?;
                self.graph.replace_nquads(&quads)?;
            } else if Path::new(&source_path).exists() {
                self.graph.replace_file(&source_path)?;
            } else {
                return Err(anyhow!(
                    "ontology '{}' was evicted but neither cache file '{}' nor source '{}' exists",
                    name, cache_path.display(), source_path
                ));
            }
            let active_guard = self.active.lock().unwrap();
            if let Some(entry) = active_guard.as_ref() {
                *entry.evicted.lock().unwrap() = false;
            }
            self.cache.touch(&name)?;
        }

        Ok(())
    }

    /// Evict the active entry if idle longer than `idle_ttl_secs`.
    /// Returns `true` when an eviction took place.
    pub fn evictor_tick(&self) -> Result<bool> {
        let _lifecycle = self.lifecycle_lock.lock().unwrap();
        if !self.config.enabled || self.config.idle_ttl_secs == 0 {
            return Ok(false);
        }
        let ttl = Duration::from_secs(self.config.idle_ttl_secs);
        let active = self.active.lock().unwrap();
        let Some(entry) = active.as_ref() else { return Ok(false) };
        let already = *entry.evicted.lock().unwrap();
        if already {
            return Ok(false);
        }
        let elapsed = entry.last_access.lock().unwrap().elapsed();
        if elapsed >= ttl {
            // Write the LIVE in-memory state to an eviction snapshot before
            // clearing. The compile cache holds only the source's compiled form, so
            // reloading from it after eviction silently discards everything derived
            // in memory since load: materialised reasoning, SPARQL UPDATE inserts,
            // onto_ingest / onto_extend output. Serialising to N-Quads captures named
            // graphs too, and ensure_loaded prefers this snapshot when restoring.
            let evict_path = Self::evict_snapshot_path(&entry.cache_path);
            match self.graph.serialize("nquads") {
                Ok(quads) => {
                    if let Err(e) = CacheManager::atomic_write(&evict_path, &quads) {
                        // A snapshot we cannot write must not cause silent data loss:
                        // leave the store in memory and try again on the next tick.
                        eprintln!("eviction snapshot write failed, not evicting: {e}");
                        return Ok(false);
                    }
                }
                Err(e) => {
                    eprintln!("eviction snapshot serialise failed, not evicting: {e}");
                    return Ok(false);
                }
            }
            self.graph.clear()?;
            *entry.evicted.lock().unwrap() = true;
            return Ok(true);
        }
        Ok(false)
    }

    /// Path of the eviction snapshot beside an entry's compile cache. Kept
    /// distinct from the compile cache so a later plain `load_file` of the same
    /// source never mistakes in-memory mutations for the source's compiled form.
    fn evict_snapshot_path(cache_path: &Path) -> PathBuf {
        let mut p = cache_path.to_path_buf();
        let ext = p
            .extension()
            .and_then(|x| x.to_str())
            .map(|x| format!("{x}.evicted"))
            .unwrap_or_else(|| "evicted".to_string());
        p.set_extension(ext);
        p
    }

    /// Manually unload the active ontology (clear graph + drop active slot).
    /// The cache file is preserved unless `delete_cache` is true.
    pub fn unload(&self, delete_cache: bool) -> Result<Option<String>> {
        let _lifecycle = self.lifecycle_lock.lock().unwrap();
        self.unload_active_locked(delete_cache)
    }

    fn unload_active_locked(&self, delete_cache: bool) -> Result<Option<String>> {
        let mut active = self.active.lock().unwrap();
        let Some(name) = active.as_ref().map(|entry| entry.name.clone()) else {
            return Ok(None);
        };
        // The cache goes first. Removing it can fail (#389), and an error has
        // to mean the ontology is still loaded, not that the store was emptied
        // and the file left behind.
        if delete_cache {
            self.cache.remove(&name)?;
        }
        self.graph.clear()?;
        active.take();
        Ok(Some(name))
    }

    /// Unload a specific named ontology.
    /// - If `name` matches the active slot, behaves like `unload(delete_cache)`.
    /// - If `name` is in the cache but not active, only the on-disk cache is
    ///   touched (since it was never in memory). With `delete_cache=true` the
    ///   cache file and DB row are removed; otherwise this is a no-op.
    ///
    /// Returns `Ok(true)` if anything was actually changed.
    pub fn unload_named(&self, name: &str, delete_cache: bool) -> Result<bool> {
        let _lifecycle = self.lifecycle_lock.lock().unwrap();
        let active_name = self.active.lock().unwrap().as_ref().map(|e| e.name.clone());
        if active_name.as_deref() == Some(name) {
            return Ok(self.unload_active_locked(delete_cache)?.is_some());
        }
        // Not active. The graph isn't holding it, so there's nothing to clear
        // in memory. Touch the cache only if requested.
        if delete_cache {
            if self.cache.get(name)?.is_none() {
                return Err(anyhow!("no cached ontology named '{}'", name));
            }
            self.cache.remove(name)?;
            return Ok(true);
        }
        // Verify the entry exists at least, so callers get a clear error
        // when they pass a typo.
        if self.cache.get(name)?.is_none() {
            return Err(anyhow!("no cached ontology named '{}'", name));
        }
        Ok(false)
    }

    /// Force recompile the active ontology from source (used by `onto_recompile`).
    pub fn recompile(&self) -> Result<LoadResult> {
        let _lifecycle = self.lifecycle_lock.lock().unwrap();
        self.recompile_active_locked()
    }

    fn recompile_active_locked(&self) -> Result<LoadResult> {
        let (path, name, auto_refresh) = {
            let active = self.active.lock().unwrap();
            let entry = active
                .as_ref()
                .ok_or_else(|| anyhow!("no active ontology to recompile"))?;
            (entry.source_path.clone(), entry.name.clone(), entry.auto_refresh)
        };
        self.load_file_locked(
            &path,
            LoadOptions {
                name: Some(name),
                auto_refresh,
                force_recompile: true,
            },
        )
    }

    /// Recompile a specific named ontology from its recorded source path.
    ///
    /// - If `name` is the active slot, this re-parses and replaces both the
    ///   in-memory store and the on-disk cache (same effect as `recompile()`).
    /// - If `name` is a non-active cache entry, the source is parsed into a
    ///   *temporary* `GraphStore`, the new N-Quads cache file is written
    ///   atomically, the metadata row is updated, and the active slot is
    ///   left completely untouched. This makes it safe to refresh background
    ///   ontologies without disturbing whatever is currently being queried.
    pub fn recompile_named(&self, name: &str) -> Result<LoadResult> {
        let _lifecycle = self.lifecycle_lock.lock().unwrap();
        let active_name = self.active.lock().unwrap().as_ref().map(|e| e.name.clone());
        if active_name.as_deref() == Some(name) {
            return self.recompile_active_locked();
        }
        let entry = self
            .cache
            .get(name)?
            .ok_or_else(|| anyhow!("no cached ontology named '{}'", name))?;
        let path = Path::new(&entry.source_path);
        if !path.exists() {
            return Err(anyhow!(
                "source file '{}' for cached ontology '{}' is missing",
                entry.source_path, name
            ));
        }
        // Parse into an isolated graph so we don't disturb the active slot.
        let isolated_graph = GraphStore::new();
        let count = isolated_graph
            .load_file(&entry.source_path)
            .with_context(|| format!("parse source {}", entry.source_path))?;
        let fp = SourceFingerprint::from_path(path)?;
        let cache_path = self.cache.cache_path_for(name, &fp.sha_prefix);
        let quads = isolated_graph.serialize("nquads")?;
        CacheManager::atomic_write(&cache_path, &quads)?;
        // If the sha-prefix changed, the new cache_path differs from the old
        // one. Remove the old file to avoid leaking stale cache files.
        if entry.cache_path != cache_path.to_string_lossy() {
            let _ = std::fs::remove_file(&entry.cache_path);
        }
        self.cache.upsert(name, &entry.source_path, &fp, &cache_path, count)?;
        Ok(LoadResult {
            name: name.to_string(),
            source_path: entry.source_path,
            triple_count: count,
            origin: "source",
            cache_path: cache_path.to_string_lossy().into_owned(),
        })
    }

    /// Return all cached ontologies, with extra runtime flags
    /// (`is_active`, `in_memory`) so callers can present a single rich list.
    pub fn list_cached(&self) -> Result<Vec<serde_json::Value>> {
        let active_guard = self.active.lock().unwrap();
        let active_name = active_guard.as_ref().map(|e| e.name.clone());
        let evicted = active_guard
            .as_ref()
            .map(|e| *e.evicted.lock().unwrap())
            .unwrap_or(false);
        drop(active_guard);

        let entries = self.cache.list()?;
        let out = entries
            .into_iter()
            .map(|e| {
                let is_active = active_name.as_deref() == Some(e.name.as_str());
                let in_memory = is_active && !evicted;
                serde_json::json!({
                    "name": e.name,
                    "source_path": e.source_path,
                    "cache_path": e.cache_path,
                    "triple_count": e.triple_count,
                    "source_mtime": e.source_mtime,
                    "source_size": e.source_size,
                    "compiled_at": e.compiled_at,
                    "last_access_at": e.last_access_at,
                    "is_active": is_active,
                    "in_memory": in_memory,
                })
            })
            .collect();
        Ok(out)
    }

    /// Status snapshot for `onto_cache_status`.
    pub fn status(&self) -> serde_json::Value {
        let active = self.active.lock().unwrap();
        let active_json = if let Some(entry) = active.as_ref() {
            let evicted = *entry.evicted.lock().unwrap();
            let last_access_secs = entry.last_access.lock().unwrap().elapsed().as_secs();
            serde_json::json!({
                "name": entry.name,
                "source_path": entry.source_path,
                "cache_path": entry.cache_path.to_string_lossy(),
                "auto_refresh": entry.auto_refresh,
                "evicted": evicted,
                "idle_seconds": last_access_secs,
                "in_memory_triples": self.graph.triple_count(),
            })
        } else {
            serde_json::Value::Null
        };
        let entries: Vec<_> = self
            .cache
            .list()
            .unwrap_or_default()
            .into_iter()
            .map(|e| {
                serde_json::json!({
                    "name": e.name,
                    "source_path": e.source_path,
                    "cache_path": e.cache_path,
                    "triple_count": e.triple_count,
                    "compiled_at": e.compiled_at,
                    "last_access_at": e.last_access_at,
                })
            })
            .collect();
        serde_json::json!({
            "active": active_json,
            "cache_entries": entries,
            "config": {
                "enabled": self.config.enabled,
                "dir": self.config.dir,
                "idle_ttl_secs": self.config.idle_ttl_secs,
                "auto_refresh": self.config.auto_refresh,
            }
        })
    }
}

/// Spawn the background evictor task. Returns a `JoinHandle` that callers can
/// keep alive; dropping it does NOT abort (the task is detached but will exit
/// with the runtime).
pub fn spawn_evictor(registry: Arc<OntologyRegistry>) -> tokio::task::JoinHandle<()> {
    let interval_secs = registry.config().evictor_interval_secs.max(1);
    tokio::spawn(async move {
        let mut ticker =
            tokio::time::interval(Duration::from_secs(interval_secs));
        // Skip the immediate tick so we don't evict before any access happens.
        ticker.tick().await;
        loop {
            ticker.tick().await;
            if let Err(e) = registry.evictor_tick() {
                tracing::warn!("ontology evictor tick failed: {}", e);
            }
        }
    })
}
