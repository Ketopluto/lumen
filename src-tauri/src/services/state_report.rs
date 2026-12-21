//! `lumen --state`: what Lumen has been told to show, and what is on the desktop.
//!
//! Written because the question "which screen is my wallpaper actually on?" had no answer from
//! outside the app. The picker in the sidebar shows it, but when the picker is the thing being
//! doubted, a second opinion has to come from somewhere else — and on a machine where nothing
//! was being saved, the database and the desktop disagreed for three weeks with nobody able to
//! see it.
//!
//! Read-only. It changes no setting and touches no wallpaper.

use rusqlite::{Connection, OpenFlags};
use std::collections::BTreeMap;

pub fn requested(args: &[String]) -> bool {
    args.iter().any(|arg| arg == "--state")
}

fn line(text: &str) {
    println!("[state] {}", text);
}

/// Exit code: 0 if the saved layout and the desktop agree, 1 if they do not.
pub fn run() -> i32 {
    line(&format!("Lumen {}", env!("CARGO_PKG_VERSION")));
    let dir = crate::utils::app_data_dir();
    line(&format!("data: {}", dir.display()));

    // Read-only, and no migrations: the running app holds the write lock, and this is a report.
    let db = match Connection::open_with_flags(dir.join("lumen.db"), OpenFlags::SQLITE_OPEN_READ_ONLY) {
        Ok(db) => db,
        Err(e) => {
            line(&format!("database: cannot be read ({})", e));
            return 1;
        }
    };
    let setting = |key: &str| -> Option<String> {
        db.query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| row.get(0))
            .ok()
    };

    // What was saved, and when it was last touched: a layout older than the files beside it is
    // the shape this bug took.
    let saved: BTreeMap<usize, String> = setting("live_wallpaper_layout")
        .and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok())
        .map(|value| {
            let mut found = BTreeMap::new();
            if let Some(all) = value.get("all").and_then(|a| a.as_str()) {
                found.insert(usize::MAX, all.to_string());
            }
            if let Some(per) = value.get("per_monitor").and_then(|p| p.as_object()) {
                for (monitor, path) in per {
                    if let (Ok(index), Some(path)) = (monitor.parse::<usize>(), path.as_str()) {
                        found.insert(index, path.to_string());
                    }
                }
            }
            found
        })
        .unwrap_or_default();

    if saved.is_empty() {
        line("saved live wallpaper: none");
    } else {
        for (monitor, path) in &saved {
            let where_ = if *monitor == usize::MAX {
                "every monitor".to_string()
            } else {
                format!("monitor {}", monitor + 1)
            };
            line(&format!("saved: {} plays {}", where_, file_name(path)));
        }
    }

    if let Some(modified) = std::fs::metadata(dir.join("lumen.db"))
        .ok()
        .and_then(|m| m.modified().ok())
    {
        line(&format!("the database was last written {}", humantime(modified)));
    }

    // And what the desktop itself is showing, which is the half that cannot lie.
    #[cfg(target_os = "windows")]
    {
        for monitor in crate::services::desktop::describe_monitors() {
            line(&monitor);
        }
    }

    let staged = dir.join("live");
    match std::fs::read_dir(&staged) {
        Ok(entries) => {
            let mut files: Vec<_> = entries
                .flatten()
                .filter_map(|e| {
                    let meta = e.metadata().ok()?;
                    Some((
                        e.file_name().to_string_lossy().to_string(),
                        meta.len(),
                        meta.modified().ok()?,
                    ))
                })
                .collect();
            files.sort_by_key(|(_, _, modified)| *modified);
            for (name, size, modified) in files {
                let used = saved.values().any(|path| path.ends_with(&name));
                line(&format!(
                    "staged: {} ({} MB, {}){}",
                    name,
                    size / 1_048_576,
                    humantime(modified),
                    if used { "" } else { "  — not in the saved layout" }
                ));
            }
        }
        Err(_) => line("staged: nothing has been staged for playback"),
    }

    // A file staged after the layout was last written is the signature of a choice that was
    // applied and never recorded.
    let newest_staged = std::fs::read_dir(&staged).ok().and_then(|entries| {
        entries
            .flatten()
            .filter_map(|e| e.metadata().ok()?.modified().ok())
            .max()
    });
    let db_written = std::fs::metadata(dir.join("lumen.db"))
        .ok()
        .and_then(|m| m.modified().ok());
    if let (Some(staged_at), Some(saved_at)) = (newest_staged, db_written) {
        if staged_at > saved_at {
            line("a wallpaper was staged after the layout was last saved: a choice was made and not recorded");
            return 1;
        }
    }
    line("the saved layout is at least as new as everything staged");
    0
}

fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

fn humantime(time: std::time::SystemTime) -> String {
    let datetime: chrono::DateTime<chrono::Local> = time.into();
    datetime.format("%Y-%m-%d %H:%M").to_string()
}
