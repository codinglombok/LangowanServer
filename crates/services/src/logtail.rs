//! Log-tail API: read and follow a service's log file, rotation-aware.
//!
//! The plain-process controller redirects a service's stdout/stderr into
//! `<run_dir>/<svc>.log` (decision D-017). This module is the reader side:
//!
//! * [`tail`] streams lines from a log file as a blocking iterator.
//! * Rotation is detected two ways, whichever fires first: on Unix the
//!   file identity (`dev`/`ino`) changes when a log is renamed away and
//!   replaced; on every platform a size *shrink* (the common
//!   truncate-on-rotate / recreate pattern) forces a reopen from the start.
//!   After a rotation the iterator continues from the **new** file's start,
//!   so `--follow` keeps following the live log across rotations.
//! * With `follow = false` the iterator ends at EOF; with `follow = true` it
//!   keeps polling every `poll_interval` (callers run it on a blocking
//!   thread — the app wraps work in `spawn_blocking`, see
//!   `docs/architecture.md`).
//!
//! Honesty rules: a missing log file is an empty stream, not a fake; I/O
//! errors surface as [`std::io::Error`] items.

use std::fs::{File, Metadata};
use std::io::{BufRead, BufReader, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Poll cadence while following a log at EOF.
const DEFAULT_POLL: Duration = Duration::from_millis(250);

/// A blocking line iterator over `path`.
///
/// Yielded items: `Ok(line)` per complete line, `Err(io)` on I/O failure.
pub struct LogTail {
    path: PathBuf,
    follow: bool,
    poll_interval: Duration,
    reader: Option<BufReader<File>>,
    /// (`len`, `inode`) of the handle we are reading from — the inode is 0
    /// on platforms without it (Windows); rotation detection also uses the
    /// length-shrink signal, so this stays portable.
    last_meta: Option<(u64, u64)>,
    /// Incomplete trailing line carried across reads.
    partial: String,
    /// Set once the current handle reached EOF.
    eof_seen: bool,
    /// Deadline for follow-mode wake-ups (used by tests and callers that
    /// want bounded following); `None` = follow forever.
    pub follow_deadline: Option<Instant>,
}

/// Start tailing `path` at its beginning, following until EOF when
/// `follow` is false, indefinitely (polling) when true.
pub fn tail(path: impl Into<PathBuf>, follow: bool) -> LogTail {
    tail_with(path, follow, DEFAULT_POLL)
}

/// Like [`tail`] with an explicit poll cadence.
pub fn tail_with(path: impl Into<PathBuf>, follow: bool, poll_interval: Duration) -> LogTail {
    LogTail {
        path: path.into(),
        follow,
        poll_interval,
        reader: None,
        last_meta: None,
        partial: String::new(),
        eof_seen: false,
        follow_deadline: None,
    }
}

impl LogTail {
    fn open_fresh(&mut self, meta: &Metadata) -> std::io::Result<()> {
        let file = File::open(&self.path)?;
        self.reader = Some(BufReader::new(file));
        self.last_meta = Some((meta.len(), inode_of(meta)));
        self.partial.clear();
        self.eof_seen = false;
        Ok(())
    }

    /// Read from the current handle until a complete line is available or
    /// EOF is reached; a trailing line without a newline is flushed at EOF.
    fn drain(&mut self) -> std::io::Result<Option<String>> {
        let Some(reader) = self.reader.as_mut() else {
            return Ok(None);
        };
        loop {
            let mut line = String::new();
            match reader.read_line(&mut line) {
                Ok(0) => {
                    self.eof_seen = true;
                    return Ok(if self.partial.is_empty() {
                        None
                    } else {
                        Some(std::mem::take(&mut self.partial))
                    });
                }
                Ok(_) => {
                    if let Some(stripped) = line.strip_suffix('\n') {
                        self.partial
                            .push_str(stripped.strip_suffix('\r').unwrap_or(stripped));
                        return Ok(Some(std::mem::take(&mut self.partial)));
                    }
                    // No newline yet: keep the fragment and keep reading
                    // until EOF completes it.
                    self.partial.push_str(&line);
                }
                Err(err) => return Err(err),
            }
        }
    }
}

impl Iterator for LogTail {
    type Item = std::io::Result<String>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            // 1. Yield whatever complete lines are buffered on the current
            //    handle.
            if self.reader.is_some() {
                match self.drain() {
                    Ok(Some(line)) => return Some(Ok(line)),
                    Ok(None) => {
                        if self.eof_seen {
                            if !self.follow {
                                return None;
                            }
                            if let Some(deadline) = self.follow_deadline {
                                if Instant::now() >= deadline {
                                    return None;
                                }
                            }
                        }
                    }
                    Err(err) => {
                        return Some(Err(err));
                    }
                }
            }

            // 2. Rotation / (re)open bookkeeping.
            match std::fs::metadata(&self.path) {
                Ok(meta) => {
                    let fresh = self.reader.is_none();
                    let rotated = match self.last_meta {
                        Some((len, ino)) => {
                            inode_of(&meta) != ino && ino != 0 && inode_of(&meta) != 0
                                || meta.len() < len
                        }
                        None => false,
                    };
                    if fresh || rotated {
                        match self.open_fresh(&meta) {
                            Ok(()) => continue, // go drain what we just opened
                            Err(err) if err.kind() == ErrorKind::NotFound => {
                                // Vanished between stat and open: wait for
                                // the next poll.
                            }
                            Err(err) => return Some(Err(err)),
                        }
                    }
                }
                Err(err) if err.kind() == ErrorKind::NotFound => {
                    // No log (yet). With follow, wait for it to appear; a
                    // completed handle means the rotation removed the old
                    // file and the new one is not there yet.
                    if self.reader.is_some() {
                        self.reader = None;
                        self.partial.clear();
                    }
                }
                Err(err) => return Some(Err(err)),
            }

            // 3. Nothing new to read: end when not following, else wait.
            if !self.follow {
                return None;
            }
            if let Some(deadline) = self.follow_deadline {
                if Instant::now() >= deadline {
                    return None;
                }
            }
            std::thread::sleep(self.poll_interval);
        }
    }
}

fn inode_of(meta: &Metadata) -> u64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        meta.ino()
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        0
    }
}

/// The last `max_lines` lines of `path` (oldest first). Missing file = empty.
pub fn read_recent(path: &Path, max_lines: usize) -> std::io::Result<Vec<String>> {
    let file = match File::open(path) {
        Ok(f) => BufReader::new(f),
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err),
    };
    let mut lines: Vec<String> = Vec::new();
    for line in file.lines() {
        lines.push(line?);
        if lines.len() > max_lines.saturating_mul(2) {
            let drain = lines.len().saturating_sub(max_lines);
            lines.drain(..drain);
        }
    }
    if lines.len() > max_lines {
        let drain = lines.len().saturating_sub(max_lines);
        lines.drain(..drain);
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn tail_reads_all_lines_without_follow() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("svc.log");
        fs::write(&path, "alpha\nbeta\ngamma\n").unwrap();
        let lines: Vec<String> = tail(&path, false).map(|l| l.unwrap()).collect();
        assert_eq!(lines, vec!["alpha", "beta", "gamma"]);
    }

    #[test]
    fn missing_log_is_an_empty_stream() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nope.log");
        let lines: Vec<String> = tail(&path, false).map(|l| l.unwrap()).collect();
        assert!(lines.is_empty());
    }

    #[test]
    fn partial_last_line_is_yielded_at_eof() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("svc.log");
        fs::write(&path, "complete\nno-newline-tail").unwrap();
        let lines: Vec<String> = tail(&path, false).map(|l| l.unwrap()).collect();
        assert_eq!(lines, vec!["complete", "no-newline-tail"]);
    }

    #[test]
    fn follow_picks_up_appends_and_rotation() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("svc.log");
        fs::write(&path, "first\n").unwrap();

        let mut tailer = tail_with(&path, true, Duration::from_millis(20));
        tailer.follow_deadline = Some(Instant::now() + Duration::from_secs(5));

        // First line from the initial content.
        let first = tailer.next().unwrap().unwrap();
        assert_eq!(first, "first");

        // Rotate: rename the old log away, start a fresh one.
        fs::rename(&path, dir.path().join("svc.log.1")).unwrap();
        fs::write(&path, "after-rotation\n").unwrap();
        let second = tailer.next().unwrap().unwrap();
        assert_eq!(second, "after-rotation");

        // Appends to the live file are picked up too.
        let mut f = fs::OpenOptions::new().append(true).open(&path).unwrap();
        use std::io::Write;
        writeln!(f, "appended").unwrap();
        let third = tailer.next().unwrap().unwrap();
        assert_eq!(third, "appended");
    }

    #[test]
    fn follow_ends_at_deadline_when_nothing_more_arrives() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("svc.log");
        fs::write(&path, "only\n").unwrap();
        let mut tailer = tail_with(&path, true, Duration::from_millis(10));
        tailer.follow_deadline = Some(Instant::now() + Duration::from_millis(80));
        let mut lines: Vec<String> = Vec::new();
        for item in tailer {
            lines.push(item.unwrap());
        }
        assert_eq!(lines, vec!["only"]);
    }

    #[test]
    fn read_recent_keeps_only_the_last_lines() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("svc.log");
        fs::write(
            &path,
            (1..=10).map(|i| format!("line{i}\n")).collect::<String>(),
        )
        .unwrap();
        let recent = read_recent(&path, 3).unwrap();
        assert_eq!(recent, vec!["line8", "line9", "line10"]);
        let missing = read_recent(&dir.path().join("gone.log"), 3).unwrap();
        assert!(missing.is_empty());
    }
}
