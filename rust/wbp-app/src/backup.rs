//! Backups of everything the pup keeps next to itself (logs, badges, settings, your sounds and background) as zip
//! files in the backups folder, the newest 8 kept (Java `Backup`). The same names and layout as the Java's, so either
//! pup can restore the other's.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const KEEP: usize = 8;
const WEEK_MS: i64 = 7 * 24 * 3600 * 1000;

/// Files next to the app worth keeping (not the app itself or its downloads).
fn worth_keeping(p: &Path) -> bool {
    let n = p
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_lowercase();
    p.is_file()
        && [
            ".txt",
            ".properties",
            ".png",
            ".jpg",
            ".wav",
            ".aif",
            ".aiff",
            ".au",
        ]
        .iter()
        .any(|e| n.ends_with(e))
}

pub fn folder(dir: &Path) -> PathBuf {
    dir.join("backups")
}

fn files_in(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|r| {
            r.flatten()
                .map(|e| e.path())
                .filter(|p| worth_keeping(p))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

fn modified(p: &Path) -> zip::DateTime {
    let t = std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .map(chrono::DateTime::<chrono::Local>::from);
    t.and_then(|t| {
        use chrono::{Datelike, Timelike};
        zip::DateTime::from_date_and_time(
            t.year() as u16,
            t.month() as u8,
            t.day() as u8,
            t.hour() as u8,
            t.minute() as u8,
            t.second() as u8,
        )
        .ok()
    })
    .unwrap_or_default()
}

/// Zips the pup's files into the backups folder; `why` goes in the name ("weekly", "before-restore"...).
pub fn backup_now(dir: &Path, why: &str) -> Result<PathBuf, String> {
    let out_dir = folder(dir);
    std::fs::create_dir_all(&out_dir)
        .map_err(|_| "couldn't make the backups folder".to_string())?;
    let stamp = chrono::Local::now().format("%Y-%m-%d-%H%M");
    let name = format!(
        "WhiteBagPuppy-backup-{stamp}{}.zip",
        if why.is_empty() {
            String::new()
        } else {
            format!("-{why}")
        }
    );
    let out = out_dir.join(&name);
    let tmp = out_dir.join(format!("{name}.part"));
    let mut n = 0;
    let made = (|| -> std::io::Result<()> {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&tmp)?);
        let mut add = |p: &Path, as_name: String| -> std::io::Result<()> {
            let o = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated)
                .last_modified_time(modified(p));
            zip.start_file(as_name, o)?;
            zip.write_all(&std::fs::read(p)?)?;
            n += 1;
            Ok(())
        };
        for p in files_in(dir) {
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            add(&p, name)?;
        }
        for p in files_in(&dir.join("sounds")) {
            let name = format!("sounds/{}", p.file_name().unwrap().to_string_lossy());
            add(&p, name)?;
        }
        zip.finish()?;
        Ok(())
    })();
    if let Err(e) = made {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    if n == 0 {
        let _ = std::fs::remove_file(&tmp);
        return Err("there's nothing to back up yet".into());
    }
    let _ = std::fs::remove_file(&out);
    std::fs::rename(&tmp, &out).map_err(|_| format!("couldn't save {name}"))?;
    prune(dir);
    Ok(out)
}

/// The backups, newest first.
pub fn all(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(folder(dir))
        .map(|r| {
            r.flatten()
                .map(|e| e.path())
                .filter(|p| {
                    let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    (n.starts_with("WhiteBagPuppy-backup-") || n.starts_with("WhiteBagPup-backup-"))
                        && n.ends_with(".zip")
                })
                .map(|p| {
                    (
                        std::fs::metadata(&p)
                            .and_then(|m| m.modified())
                            .unwrap_or(std::time::UNIX_EPOCH),
                        p,
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    v.into_iter().map(|x| x.1).collect()
}

fn prune(dir: &Path) {
    for p in all(dir).into_iter().skip(KEEP) {
        let _ = std::fs::remove_file(p);
    }
}

/// The weekly backup is due ("backup.weekly" not off, "backup.last" a week ago or more, in ms).
pub fn weekly_due(weekly: &str, last: &str, now_ms: i64) -> bool {
    weekly != "false" && now_ms - last.trim().parse::<i64>().unwrap_or(0) >= WEEK_MS
}

/// Puts a backup's files back next to the app (after backing up what's there now); how many were restored. Only
/// plain names (and sounds/...) are written, nothing outside the app's folder.
pub fn restore(dir: &Path, zip_file: &Path) -> Result<usize, String> {
    let _ = backup_now(dir, "before-restore");
    let f = std::fs::File::open(zip_file).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
    let mut n = 0;
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(|e| e.to_string())?;
        let name = e.name().map_err(|e| e.to_string())?.replace('\\', "/");
        if e.is_dir() || name.contains("..") || name.starts_with('/') || name.contains(':') {
            continue;
        }
        let parts: Vec<&str> = name.split('/').collect();
        if parts.len() > 2 || (parts.len() == 2 && parts[0] != "sounds") {
            continue;
        }
        let target = if parts.len() == 2 {
            let s = dir.join("sounds");
            let _ = std::fs::create_dir_all(&s);
            s.join(parts[1])
        } else {
            dir.join(parts[0])
        };
        let mut body = Vec::new();
        e.read_to_end(&mut body).map_err(|e| e.to_string())?;
        let tmp = PathBuf::from(format!("{}.restoring", target.display()));
        std::fs::write(&tmp, &body).map_err(|e| e.to_string())?;
        if target.exists() && std::fs::remove_file(&target).is_err() {
            let _ = std::fs::remove_file(&tmp);
            let shown = target
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            return Err(format!("couldn't replace {shown} (is it open somewhere?)"));
        }
        std::fs::rename(&tmp, &target).map_err(|e| e.to_string())?;
        n += 1;
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backs_up_and_restores() {
        let dir = std::env::temp_dir().join(format!("wbp-backup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sounds")).unwrap();
        assert!(backup_now(&dir, "").is_err()); // nothing yet
        std::fs::write(dir.join("loot-log.txt"), "bags").unwrap();
        std::fs::write(dir.join("whitebag-notifier.properties"), "a=b").unwrap();
        std::fs::write(dir.join("sounds/bark.wav"), "wav").unwrap();
        std::fs::write(dir.join("WhiteBagPuppy.jar"), "not kept").unwrap();
        let b = backup_now(&dir, "weekly").unwrap();
        assert!(b
            .file_name()
            .unwrap()
            .to_string_lossy()
            .ends_with("-weekly.zip"));
        std::fs::write(dir.join("loot-log.txt"), "changed").unwrap();
        std::fs::remove_file(dir.join("sounds/bark.wav")).unwrap();
        assert_eq!(restore(&dir, &b).unwrap(), 3);
        assert_eq!(
            std::fs::read_to_string(dir.join("loot-log.txt")).unwrap(),
            "bags"
        );
        assert!(dir.join("sounds/bark.wav").is_file());
        assert_eq!(all(&dir).len(), 2); // and the one made before restoring
        assert!(
            weekly_due("", "0", WEEK_MS)
                && !weekly_due("false", "0", WEEK_MS)
                && !weekly_due("", "5", WEEK_MS)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
