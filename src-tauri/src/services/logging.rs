use std::fs::OpenOptions;
use std::io::Write;
use std::sync::Mutex;

/// Truncate the log once it passes this size, so it can't grow forever.
const MAX_BYTES: u64 = 512 * 1024;

/// One line per event in `lumen.log`, next to the database. Lumen usually runs with no window,
/// so this is the only way to see what happened at logon.
/// Holds no file open.
///
/// It used to keep one handle for the life of the process, and on one machine a run wrote nothing
/// for three weeks: `init` reported success, the first line appeared to land, and the file on
/// disk never moved again. Opening and closing around each line costs a syscall nobody will
/// measure — this writes a few lines a minute — and removes the whole class of failure where a
/// handle goes stale and takes the evidence with it.
struct FileLogger {
    path: std::path::PathBuf,
    /// Serializes writers inside this process; append mode handles the rest.
    lock: Mutex<()>,
    /// Where to complain if writing ever fails — a logger cannot log its own failures.
    dir: std::path::PathBuf,
}

pub fn init() {
    let dir = crate::utils::app_data_dir();
    let created = std::fs::create_dir_all(&dir);
    let path = dir.join("lumen.log");
    if std::fs::metadata(&path).map(|m| m.len() > MAX_BYTES).unwrap_or(false) {
        let _ = std::fs::remove_file(&path);
    }
    // At logon the file can be held for a moment by a backup or antivirus scanner, and a single
    // failed open used to cost the whole run its log — the one run you most want to read, since
    // that is the run nobody was watching. Retry, then fall back to a file of our own.
    let mut file = None;
    let mut last_error = None;
    for attempt in 0..5 {
        match OpenOptions::new().create(true).append(true).open(&path) {
            Ok(opened) => {
                file = Some(opened);
                break;
            }
            Err(e) => {
                last_error = Some(e.to_string());
                if attempt < 4 {
                    std::thread::sleep(std::time::Duration::from_millis(150));
                }
            }
        }
    }
    let fallback = dir.join(format!("lumen-{}.log", std::process::id()));
    let mut note = match (&file, &last_error) {
        (Some(_), None) => "log: lumen.log".to_string(),
        (Some(_), Some(e)) => format!("log: lumen.log (after {})", e),
        _ => format!("log: lumen.log unavailable ({})", last_error.unwrap_or_default()),
    };
    let file = file.or_else(|| OpenOptions::new().create(true).append(true).open(&fallback).ok());
    if let Some(e) = created.err() {
        note.push_str(&format!("; the data folder could not be created ({})", e));
    }

    let Some(file) = file else {
        breadcrumb(&dir, &note);
        return;
    };
    // Opened only to prove the path is writable; every line opens it again.
    drop(file);
    let logger: &'static FileLogger = Box::leak(Box::new(FileLogger {
        path: path.clone(),
        lock: Mutex::new(()),
        dir: dir.clone(),
    }));
    match log::set_logger(logger) {
        Ok(()) => log::set_max_level(log::LevelFilter::Info),
        // Something installed a logger first, and only one can exist per process: every line
        // after this would vanish silently, so the breadcrumb says so out loud.
        Err(e) => note.push_str(&format!("; another logger was already installed ({})", e)),
    }

    // Prove it works here, where the result can still be reported, rather than discovering
    // three weeks later that a whole category of runs wrote nothing.
    let before = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    log::info!("logging started");
    let after = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    if after <= before {
        note.push_str(&format!(
            "; the first line did not reach the file ({} bytes, unchanged)",
            after
        ));
    }

    // Written whatever happened above, because the runs worth understanding are the ones where
    // nothing was written at all: if this file is missing after a logon, the program did not get
    // this far, which is itself the answer.
    breadcrumb(&dir, &note);
}

/// One line, overwritten each start: when this run began, as what, and where it is writing.
fn breadcrumb(dir: &std::path::Path, note: &str) {
    let line = format!(
        "{} Lumen {} pid {} started: {}\nargs: {}\ndata: {}\n",
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
        env!("CARGO_PKG_VERSION"),
        std::process::id(),
        note,
        std::env::args().skip(1).collect::<Vec<_>>().join(" "),
        dir.display(),
    );
    let _ = std::fs::write(dir.join("last-start.txt"), line);
}

impl log::Log for FileLogger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let line = format!(
            "{} {:<5} {}\n",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
            record.level(),
            record.args()
        );
        let written = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .and_then(|mut file| file.write_all(line.as_bytes()));
        if let Err(e) = written {
            let _ = std::fs::write(
                self.dir.join("log-error.txt"),
                format!("writing to {} failed: {}\n", self.path.display(), e),
            );
        }
    }

    fn flush(&self) {
        // Each line is closed behind it; nothing is held back.
    }
}
