//! A disk cache of compiled and checked systems, so a test binary or a CLI
//! command doesn't compile the whole system again when nothing changed.
//!
//! An entry is keyed by the system's name and node and discriminator names,
//! the universe's size, whether stages were checked, a schema number, the
//! crate version, and a fingerprint of the library's source (see
//! `build.rs`): a system is mostly code, so its data alone can't tell when it
//! changed.  Editing the CLI or the tests keeps the cache.
//!
//! Entries live in `target/bidding-cache`.  `BRIDGE_NO_CACHE=1` turns the
//! cache off.  A missing, corrupt or mismatched entry is compiled afresh and
//! written again.

use crate::abstractions::state::Universe;
use crate::abstractions::vocabulary;
use crate::check::{Analysis, check};
use crate::system::author::Authored;
use crate::system::compile::{Compiled, compile, compile_checking_stages};
use std::hash::{DefaultHasher, Hasher};
use std::io::{BufReader, BufWriter, Write};
use std::path::PathBuf;

/// Bumped whenever what's stored changes shape
const SCHEMA: u32 = 4;

/// Whether the cache is on: `BRIDGE_NO_CACHE` set to anything but 0 turns it off
fn enabled() -> bool {
    std::env::var("BRIDGE_NO_CACHE").map_or(true, |value| value.is_empty() || value == "0")
}

/// Where entries go: the cargo target directory's `bidding-cache`
fn directory() -> PathBuf {
    let target = option_env!("CARGO_TARGET_DIR").map_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target"), PathBuf::from);
    target.join("bidding-cache")
}

/// Everything an entry depends on, spelled out
fn key(name: &str, authored: &Authored, universe: &Universe, check_stages: bool) -> String {
    let nodes: Vec<&str> = authored.nodes.iter().map(|node| node.name.as_str()).collect();
    let discriminators = authored.discriminator_names();
    format!(
        "schema {SCHEMA}; version {}; source {}; system {name}; stages {check_stages}; universe {}; nodes {}; discriminators {}",
        env!("CARGO_PKG_VERSION"),
        env!("BRIDGE_SOURCE_HASH"),
        universe.len(),
        nodes.join("|"),
        discriminators.join("|"),
    )
}

/// Compile and check a system, or read it from the cache
///
/// `name` names the authored system (as [`crate::systems::by_name`] does):
/// two systems built by the same code from different data need different
/// names.  Stages are checked as in [`compile_checking_stages`].
#[must_use]
pub fn compiled_and_checked(name: &str, authored: &Authored, universe: &Universe, check_stages: bool) -> (Compiled, Analysis) {
    let fresh = || {
        let compiled = if check_stages { compile_checking_stages(authored, universe) } else { compile(authored, universe) };
        let analysis = check(&compiled.system, &vocabulary::all(), universe);
        (compiled, analysis)
    };
    if !enabled() {
        return fresh();
    }
    let key = key(name, authored, universe, check_stages);
    let mut hasher = DefaultHasher::new();
    hasher.write(key.as_bytes());
    let prefix = format!("{name}-{}-", if check_stages { "stages" } else { "plain" });
    let path = directory().join(format!("{prefix}{:016x}.bin", hasher.finish()));

    if let Some(found) = read(&path, &key) {
        return found;
    }
    let made = fresh();
    // A cache that can't be written only costs the next run time.
    if write(&path, &key, &made).is_ok() {
        prune(&path, &prefix);
    }
    made
}

/// Remove older entries for the same system: each is hundreds of megabytes
fn prune(kept: &PathBuf, prefix: &str) {
    let Ok(entries) = std::fs::read_dir(directory()) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let stale = path.file_name().is_some_and(|name| name.to_string_lossy().starts_with(prefix));
        if stale && path != *kept {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn read(path: &PathBuf, key: &str) -> Option<(Compiled, Analysis)> {
    let mut reader = BufReader::with_capacity(1 << 20, std::fs::File::open(path).ok()?);
    let stored: String = bincode::deserialize_from(&mut reader).ok()?;
    if stored != key {
        return None;
    }
    let stored: pool::Stored = bincode::deserialize_from(&mut reader).ok()?;
    pool::read(stored).ok()
}

fn write(path: &PathBuf, key: &str, made: &(Compiled, Analysis)) -> Result<(), Box<dyn std::error::Error>> {
    let directory = path.parent().ok_or("no directory")?;
    std::fs::create_dir_all(directory)?;
    let stored = pool::write(made)?;
    // Written aside and renamed, so a reader never sees half an entry.
    let partial = directory.join(format!(".{}.{}", std::process::id(), path.file_name().ok_or("no name")?.to_string_lossy()));
    let mut writer = BufWriter::with_capacity(1 << 20, std::fs::File::create(&partial)?);
    bincode::serialize_into(&mut writer, key)?;
    bincode::serialize_into(&mut writer, &stored)?;
    writer.flush()?;
    drop(writer);
    std::fs::rename(&partial, path)?;
    Ok(())
}

/// Values stored with their sets and predicates pooled: a cache holds many
/// copies of few (the opponents' knowledge, a node's eligibility), so each
/// is stored once and referred to by its place
///
/// Sets and predicates serialize only through here: while writing, as
/// their place in the pool; while reading, from it.
pub(crate) mod pool {
    use crate::abstractions::state::StateSet;
    use crate::abstractions::state::pool::Stored as StoredSet;
    use crate::constraint::{Node, Pred};
    use bincode::Options as _;
    use std::cell::RefCell;
    use std::collections::HashMap;

    /// Variable-length integers: small numbers take a byte
    fn options() -> impl bincode::Options {
        bincode::DefaultOptions::new()
    }

    #[derive(Default)]
    struct Writing {
        sets: HashMap<StateSet, u32>,
        set_pool: Vec<StoredSet>,
        /// Each predicate node, by its bytes
        preds: HashMap<Vec<u8>, u32>,
        pred_pool: Vec<Vec<u8>>,
    }

    #[derive(Default)]
    struct Reading {
        sets: Vec<StateSet>,
        preds: Vec<Pred>,
    }

    thread_local! {
        static WRITING: RefCell<Option<Writing>> = const { RefCell::new(None) };
        static READING: RefCell<Option<Reading>> = const { RefCell::new(None) };
    }

    /// A value and the pools it refers to
    #[derive(serde::Serialize, serde::Deserialize)]
    pub(crate) struct Stored {
        sets: Vec<u8>,
        preds: Vec<Vec<u8>>,
        body: Vec<u8>,
    }

    pub(crate) fn write<T: serde::Serialize>(value: &T) -> bincode::Result<Stored> {
        WRITING.with(|cell| *cell.borrow_mut() = Some(Writing::default()));
        let body = options().serialize(value);
        let writing = WRITING.with(|cell| cell.borrow_mut().take()).unwrap_or_default();
        Ok(Stored { sets: options().serialize(&writing.set_pool)?, preds: writing.pred_pool, body: body? })
    }

    pub(crate) fn read<T: serde::de::DeserializeOwned>(stored: Stored) -> bincode::Result<T> {
        let sets: Vec<StoredSet> = options().deserialize(&stored.sets)?;
        READING.with(|cell| {
            *cell.borrow_mut() = Some(Reading { sets: sets.into_iter().map(StoredSet::set).collect(), preds: Vec::new() });
        });
        let value = (|| {
            // Parts come before what they're part of.
            for bytes in &stored.preds {
                let node: Node = options().deserialize(bytes)?;
                let pred = node.pred(&|at| pred_at(at).ok()).ok_or_else(|| bincode::ErrorKind::Custom("a part is missing".to_owned()))?;
                READING.with(|cell| cell.borrow_mut().as_mut().map(|reading| reading.preds.push(pred)));
            }
            options().deserialize(&stored.body)
        })();
        READING.with(|cell| cell.borrow_mut().take());
        value
    }

    pub(crate) fn set_index(set: &StateSet) -> Result<u32, &'static str> {
        WRITING.with(|cell| {
            let mut cell = cell.borrow_mut();
            let writing = cell.as_mut().ok_or("sets are written through the cache's pool")?;
            if let Some(&at) = writing.sets.get(set) {
                return Ok(at);
            }
            let at = u32::try_from(writing.set_pool.len()).map_err(|_| "too many sets")?;
            writing.set_pool.push(StoredSet::of(set));
            writing.sets.insert(set.clone(), at);
            Ok(at)
        })
    }

    pub(crate) fn set_at(at: u32) -> Result<StateSet, &'static str> {
        READING.with(|cell| cell.borrow().as_ref().and_then(|reading| reading.sets.get(at as usize).cloned()).ok_or("no such set"))
    }

    pub(crate) fn pred_index(pred: &Pred) -> Result<u32, String> {
        let mut failed = None;
        let node = Node::of(pred, &mut |part| {
            pred_index(part).unwrap_or_else(|why| {
                failed = Some(why);
                0
            })
        });
        if let Some(why) = failed {
            return Err(why);
        }
        let bytes = options().serialize(&node).map_err(|error| error.to_string())?;
        WRITING.with(|cell| {
            let mut cell = cell.borrow_mut();
            let writing = cell.as_mut().ok_or("predicates are written through the cache's pool")?;
            if let Some(&at) = writing.preds.get(&bytes) {
                return Ok(at);
            }
            let at = u32::try_from(writing.pred_pool.len()).map_err(|_| "too many predicates")?;
            writing.pred_pool.push(bytes.clone());
            writing.preds.insert(bytes, at);
            Ok(at)
        })
    }

    pub(crate) fn pred_at(at: u32) -> Result<Pred, &'static str> {
        READING.with(|cell| cell.borrow().as_ref().and_then(|reading| reading.preds.get(at as usize).cloned()).ok_or("no such predicate"))
    }
}
