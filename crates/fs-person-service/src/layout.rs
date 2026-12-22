//! The layout of the person store on disk: a store written by 0.8.0 is set aside, never read, never migrated.
//!
//! Pattern: Specification (is this file the old layout?) + Command (move it aside whole). Deviation: none. User rule 07.12.: no database
//! migration at this time, a store may be overwritten; so 0.9.0 does not read the old layout, not even once. It moves the file aside
//! (renamed, kept, never deleted, nothing reads it any more) and the host starts a fresh store; "me" is made again by the person's
//! first act, as on a new install. The test is positive only: an old-layout object (object type `Person` or `Profile` stored as
//! `application/activity+json`) must be found; a file that cannot be opened, is empty or is a store of the new layout is NOT touched.

use std::path::{Path, PathBuf};

use fs_objects::{OpenOptions, Query, Store, TursoStore};

/// The content type of an object of the 0.8.0 layout.
const OLD_CONTENT_TYPE: &str = "application/activity+json";
/// The object types of the 0.8.0 layout.
const OLD_TYPES: [&str; 2] = ["Person", "Profile"];
/// The words added to the file name of a store that was set aside (a number follows if the name is taken).
const ASIDE: &str = "set-aside-0.8";

/// Whether `store` holds an object of the 0.8.0 layout.
async fn holds_old_layout<S: Store + ?Sized>(store: &S) -> bool {
    for object_type in OLD_TYPES {
        let found = store.query(&Query::new().of_type(object_type)).await;
        if found.is_ok_and(|all| all.iter().any(|o| o.content_type == OLD_CONTENT_TYPE)) {
            return true;
        }
    }
    false
}

/// The name the file gets: `person.db` -> `person.db.set-aside-0.8`, `.set-aside-0.8.2` if that exists.
fn aside_name(path: &Path) -> PathBuf {
    let base = path.as_os_str().to_owned();
    let named = |n: u32| {
        let mut name = base.clone();
        name.push(format!(".{ASIDE}"));
        if n > 1 {
            name.push(format!(".{n}"));
        }
        PathBuf::from(name)
    };
    let mut n = 1;
    while named(n).exists() {
        n += 1;
    }
    named(n)
}

/// Move the companions of `path` (`-wal`, `-shm`, `-log`) next to `target`; each that exists, in this order, stops at the first failure.
fn move_companions(path: &Path, target: &Path) -> std::io::Result<bool> {
    let mut moved = false;
    for companion in ["-wal", "-shm", "-log"] {
        let mut from = path.as_os_str().to_owned();
        from.push(companion);
        let from = PathBuf::from(from);
        if from.exists() {
            let mut to = target.as_os_str().to_owned();
            to.push(companion);
            std::fs::rename(&from, PathBuf::from(to))?;
            moved = true;
        }
    }
    Ok(moved)
}

/// If the file at `path` is a store of the 0.8.0 layout, move it (and its companions `-wal`, `-shm`, `-log`) aside and return the new
/// name; otherwise touch nothing and return `None`. The file is opened read only: nothing of it is written.
///
/// Order matters: the COMPANIONS go first and the main file LAST. A start that dies between the two steps still finds the main file in the
/// old layout and sets it aside again; it never finds a missing main file next to the old log (a fresh store opened there could replay
/// it). Companions with NO main file beside them are a leftover of such a death: they are set aside too and the new name is returned.
///
/// # Errors
/// A rename fails (the main file is then still where it was, and the caller must not start a store on it).
pub async fn set_aside_if_old(path: &Path, opts: OpenOptions) -> std::io::Result<Option<PathBuf>> {
    if !path.is_file() {
        let target = aside_name(path);
        return Ok(move_companions(path, &target)?.then_some(target));
    }
    let old = match TursoStore::open_read_only(path, opts).await {
        Ok(store) => holds_old_layout(&store).await,
        Err(_) => false,
    };
    if !old {
        return Ok(None);
    }
    let target = aside_name(path);
    move_companions(path, &target)?;
    std::fs::rename(path, &target)?;
    Ok(Some(target))
}
