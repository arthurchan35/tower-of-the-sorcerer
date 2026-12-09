//! File operations are separate from snapshot validation so a failed write
//! cannot damage the existing slot, and a failed read never touches disk.
use std::{
    env,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};
#[cfg(any(test, not(feature = "dev-tools")))]
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    sync::atomic::{AtomicU64, Ordering},
};

use crate::game::tower::checkpoint::Checkpoint;
use anyhow::{Context, Result, ensure};

const MAX_BYTES: u64 = 1024 * 1024;

pub(super) fn path() -> Option<PathBuf> {
    if let Some(p) = env::var_os("TOWER_SAVE_PATH") {
        return (!p.is_empty()).then(|| PathBuf::from(p));
    }
    #[cfg(target_os = "windows")]
    let base = env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let base = env::var_os("HOME").map(|p| PathBuf::from(p).join("Library/Application Support"));
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let base = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")));
    base.filter(|p| p.is_absolute())
        .map(|p| p.join("tower-of-the-sorcerer/slot.json"))
}

pub(super) fn read(path: &Path) -> Result<Checkpoint> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= MAX_BYTES, "save file is too large");
    serde_json::from_slice(&bytes).context("invalid save file")
}

#[cfg(any(test, not(feature = "dev-tools")))]
pub(super) fn write(path: &Path, game: &Checkpoint) -> Result<()> {
    replace_with(path, |file| {
        serde_json::to_writer_pretty(&mut *file, game)?;
        file.write_all(b"\n")?;
        Ok(())
    })
}

#[cfg(any(test, not(feature = "dev-tools")))]
fn replace_with(path: &Path, write: impl FnOnce(&mut File) -> Result<()>) -> Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let name = path.file_name().context("invalid slot path")?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let (mut file, temp) = (0..64)
        .find_map(|_| {
            let mut n = name.to_os_string();
            n.push(format!(
                ".{}.{}.tmp",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let temp = parent.join(n);
            match OpenOptions::new().write(true).create_new(true).open(&temp) {
                Ok(f) => Some(Ok((f, temp))),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => None,
                Err(e) => Some(Err(e)),
            }
        })
        .context("could not allocate a temporary save")??;
    let result = (|| {
        write(&mut file)?;
        file.flush()?;
        file.sync_all()?;
        drop(file); // Must close before replacing on Windows.
        fs::rename(&temp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{PlayerStats, Tower};
    use std::fs;

    #[test]
    fn atomic_replace_keeps_old_slot_and_cleans_own_temp_on_failure() {
        let dir = env::temp_dir().join(format!("tower-slot-atomic-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("normal.json");
        let tower = Tower::bundled().unwrap();
        let saved = Checkpoint::capture(&tower, tower.start, PlayerStats::default()).unwrap();
        write(&file, &saved).unwrap();
        let original = fs::read(&file).unwrap();
        let foreign = dir.join("unrelated.tmp");
        fs::write(&foreign, b"leave me").unwrap();

        let err = replace_with(&file, |f| {
            f.write_all(b"new but incomplete")?;
            anyhow::bail!("injected write failure")
        });
        assert!(err.is_err());
        assert_eq!(fs::read(&file).unwrap(), original);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        // An impossible rename is not permission to remove the target.
        let target = dir.join("existing-directory");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("marker"), b"keep").unwrap();
        assert!(replace_with(&target, |_| Ok(())).is_err());
        assert_eq!(fs::read(target.join("marker")).unwrap(), b"keep");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 3);

        let next = Checkpoint::capture(
            &tower,
            tower.start,
            PlayerStats {
                health: 910,
                ..Default::default()
            },
        )
        .unwrap();
        write(&file, &next).unwrap();
        assert_eq!(read(&file).unwrap().stage().unwrap().2.health, 910);
        assert_eq!(fs::read(foreign).unwrap(), b"leave me");
        fs::remove_dir_all(dir).unwrap();
    }
}
