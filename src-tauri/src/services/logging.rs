use std::fs::OpenOptions;
use std::io::Write;
use std::sync::Mutex;

/// Truncate the log once it passes this size, so it can't grow forever.
const MAX_BYTES: u64 = 512 * 1024;

/// One line per event in `lumen.log`, next to the database. Lumen usually runs with no window,
/// so this is the only way to see what happened at logon.
struct FileLogger {
    file: Mutex<std::fs::File>,
    /// Where to complain if writing to that file ever fails — a logger cannot log its own
    /// failures, and a log that silently writes nothing has cost two evenings already.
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
    let logger: &'static FileLogger = Box::leak(Box::new(FileLogger {
        file: Mutex::new(file),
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
        let mut file = self.file.lock().unwrap_or_else(|e| e.into_inner());
        let written = writeln!(
            file,
            "{} {:<5} {}",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
            record.level(),
            record.args()
        );
        if let Err(e) = written {
            let _ = std::fs::write(
                self.dir.join("log-error.txt"),
                format!(
                    "writing to lumen.log failed: {}
",
                    e
                ),
            );
        }
    }

    fn flush(&self) {
        if let Ok(mut file) = self.file.lock() {
            let _ = file.flush();
        }
    }
}
