//! On-disk persistence for tend session pip colors.
//!
//! Layout: `~/.claude/tend-color/<session-id>` containing one lowercase color
//! name plus a trailing newline. Missing file = no color.
//!
//! Writes are atomic via tempfile-then-rename in the same directory, so a
//! concurrent reader (tend, refreshing every ~2s) never sees a partial write.

use crate::color::Color;
use anyhow::{anyhow, Context, Result};
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Resolve `~/.claude/tend-color/`, creating it if it doesn't exist.
pub fn dir() -> Result<PathBuf> {
    let home = dirs::home_dir().ok_or_else(|| anyhow!("no home directory"))?;
    let d = home.join(".claude").join("tend-color");
    fs::create_dir_all(&d).with_context(|| format!("creating {}", d.display()))?;
    Ok(d)
}

/// Path to the color file for `session_id` (does not check existence).
pub fn file_for(session_id: &str) -> Result<PathBuf> {
    Ok(dir()?.join(session_id))
}

/// Read the color for `session_id`. Returns `Ok(None)` if no file exists or
/// the file's contents don't parse to a known color (treated as "unset" so a
/// corrupt or hand-edited file doesn't crash callers).
pub fn read(session_id: &str) -> Result<Option<Color>> {
    let path = file_for(session_id)?;
    match fs::read_to_string(&path) {
        Ok(text) => Ok(text.parse::<Color>().ok()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(anyhow::Error::new(e).context(format!("reading {}", path.display()))),
    }
}

/// Write `color` for `session_id`, atomically. Same-directory tempfile +
/// rename means a concurrent reader sees either the previous file or the new
/// one, never a half-written file.
pub fn write(session_id: &str, color: Color) -> Result<()> {
    let final_path = file_for(session_id)?;
    let dir = final_path.parent().expect("file_for always nests under dir");
    let tmp_path = dir.join(format!("{}.tmp", session_id));

    {
        let mut f = fs::File::create(&tmp_path)
            .with_context(|| format!("creating {}", tmp_path.display()))?;
        writeln!(f, "{}", color.name()).with_context(|| format!("writing {}", tmp_path.display()))?;
        f.sync_all().ok(); // best-effort durability; not load-bearing
    }

    fs::rename(&tmp_path, &final_path)
        .with_context(|| format!("renaming {} → {}", tmp_path.display(), final_path.display()))?;
    Ok(())
}

/// Remove the color file for `session_id` if it exists. No error if missing.
pub fn clear(session_id: &str) -> Result<()> {
    let path = file_for(session_id)?;
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(anyhow::Error::new(e).context(format!("removing {}", path.display()))),
    }
}

/// Delete any color file whose name isn't in `current_ids`. Best-effort: a
/// failure on one file doesn't abort the rest.
///
/// `current_ids` is the set of session IDs that currently exist (per tend's
/// enumeration). Files matching the tempfile suffix are also pruned, in case
/// a previous write crashed mid-rename.
pub fn gc<S>(current_ids: &HashSet<S>) -> Result<()>
where
    S: std::borrow::Borrow<str> + Eq + std::hash::Hash,
{
    let d = dir()?;
    for entry in fs::read_dir(&d).with_context(|| format!("reading {}", d.display()))? {
        let Ok(entry) = entry else { continue };
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };

        // Always sweep stale tempfiles.
        if let Some(stem) = name.strip_suffix(".tmp") {
            if !current_ids.contains(stem) {
                let _ = fs::remove_file(&path);
            }
            continue;
        }

        if !current_ids.contains(name) {
            let _ = fs::remove_file(&path);
        }
    }
    Ok(())
}

/// Like [`read`] but doesn't go through `dir()`'s side effect of creating the
/// directory. Used by tend, which wants the cheapest possible read path on
/// every refresh and shouldn't be creating directories as a side effect.
pub fn read_from(base: &Path, session_id: &str) -> Option<Color> {
    fs::read_to_string(base.join(session_id))
        .ok()
        .and_then(|s| s.parse::<Color>().ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Color;

    /// Spin up a scoped tempdir, point HOME at it for the duration of the test,
    /// and clean up on drop. Tests are serialized via a mutex because env vars
    /// are process-global.
    struct ScopedHome {
        _dir: tempfile::TempDir,
        _guard: std::sync::MutexGuard<'static, ()>,
        prev: Option<std::ffi::OsString>,
    }

    static HOME_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    impl ScopedHome {
        fn new() -> Self {
            let guard = HOME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let dir = tempfile::Builder::new()
                .prefix("tend-color-test")
                .tempdir()
                .unwrap();
            let prev = std::env::var_os("HOME");
            std::env::set_var("HOME", dir.path());
            ScopedHome {
                _dir: dir,
                _guard: guard,
                prev,
            }
        }
    }

    impl Drop for ScopedHome {
        fn drop(&mut self) {
            match &self.prev {
                Some(v) => std::env::set_var("HOME", v),
                None => std::env::remove_var("HOME"),
            }
        }
    }

    #[test]
    fn read_missing_is_none() {
        let _h = ScopedHome::new();
        assert!(read("nonexistent").unwrap().is_none());
    }

    #[test]
    fn write_then_read_round_trip() {
        let _h = ScopedHome::new();
        write("sid-1", Color::Purple).unwrap();
        assert_eq!(read("sid-1").unwrap(), Some(Color::Purple));
    }

    #[test]
    fn write_overwrites_previous_value() {
        let _h = ScopedHome::new();
        write("sid-1", Color::Red).unwrap();
        write("sid-1", Color::Green).unwrap();
        assert_eq!(read("sid-1").unwrap(), Some(Color::Green));
    }

    #[test]
    fn clear_removes_file() {
        let _h = ScopedHome::new();
        write("sid-1", Color::Red).unwrap();
        clear("sid-1").unwrap();
        assert!(read("sid-1").unwrap().is_none());
    }

    #[test]
    fn clear_missing_is_ok() {
        let _h = ScopedHome::new();
        clear("never-existed").unwrap(); // no panic, no error
    }

    #[test]
    fn corrupt_file_reads_as_none() {
        let _h = ScopedHome::new();
        let path = file_for("sid-corrupt").unwrap();
        fs::write(&path, "not-a-color\n").unwrap();
        assert!(read("sid-corrupt").unwrap().is_none());
    }

    #[test]
    fn gc_removes_only_stale_entries() {
        let _h = ScopedHome::new();
        write("keep-1", Color::Red).unwrap();
        write("keep-2", Color::Blue).unwrap();
        write("drop-1", Color::Yellow).unwrap();

        let mut keep = HashSet::new();
        keep.insert("keep-1".to_string());
        keep.insert("keep-2".to_string());
        gc(&keep).unwrap();

        assert_eq!(read("keep-1").unwrap(), Some(Color::Red));
        assert_eq!(read("keep-2").unwrap(), Some(Color::Blue));
        assert!(read("drop-1").unwrap().is_none());
    }

    #[test]
    fn gc_sweeps_orphan_tempfiles() {
        let _h = ScopedHome::new();
        let d = dir().unwrap();
        fs::write(d.join("crashed.tmp"), "red\n").unwrap();
        write("alive", Color::Red).unwrap();

        let mut keep = HashSet::new();
        keep.insert("alive".to_string());
        gc(&keep).unwrap();

        assert!(!d.join("crashed.tmp").exists());
        assert_eq!(read("alive").unwrap(), Some(Color::Red));
    }

    #[test]
    fn read_from_does_not_create_directory() {
        let _h = ScopedHome::new();
        let home = dirs::home_dir().unwrap();
        let base = home.join(".claude").join("tend-color");
        // Directory may not exist yet — read_from must tolerate that.
        assert!(read_from(&base, "anything").is_none());
        assert!(!base.exists(), "read_from must not create the dir as a side effect");
    }
}
