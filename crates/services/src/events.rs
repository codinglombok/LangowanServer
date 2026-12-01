//! The service-action event log: an in-memory ring buffer mirrored to an
//! append-only JSONL file (M2 scope: "every service action appended to an
//! in-app ring buffer, shown in GUI and `langowanserver logs`").
//!
//! * The **ring** (`EventLog::ring_snapshot`) serves the desktop app: the app
//!   process keeps one shared `EventLog` instance, so controllers append to
//!   the same bounded memory ring the webview reads.
//! * The **JSONL file** (`<run_dir>/service-events.jsonl`) serves the CLI:
//!   `langowanserver logs --events` reads it from disk, so a fresh CLI
//!   process sees the actions recorded by earlier runs (GUI or CLI).
//! * Recording is deliberately best-effort: a failing event log must never
//!   break start/stop itself, so IO errors are swallowed (documented here,
//!   and the ring keeps working in memory).
//!
//! Rotation: when the JSONL grows past [`MAX_LOG_BYTES`] it is renamed to
//! `<name>.old` once (replacing the previous `.old`). Nothing is truncated
//! silently — the bound is documented, the ring keeps the most recent
//! [`RING_CAPACITY`] events in memory.

use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

/// How many events the in-memory ring keeps (app-side view).
pub const RING_CAPACITY: usize = 500;
/// On-disk JSONL bound before one-shot rotation to `<name>.old`.
pub const MAX_LOG_BYTES: u64 = 256 * 1024;

/// One recorded service action (data, not UI strings — the GUI renders it
/// through translated labels, the CLI prints it verbatim).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceEvent {
    /// Unix epoch seconds (UTC).
    pub ts: u64,
    /// Service id from the stack file.
    pub service: String,
    /// `install` | `uninstall` | `start` | `stop` (restart is recorded as its
    /// two underlying stop + start actions).
    pub action: String,
    /// `plain` | `plain-fallback` | `windows-scm` | `launchd` | `systemd`
    pub backend: String,
    /// `ok` | `error`
    pub outcome: String,
    /// pid after a start, the stop timeout, the underlying error text, …
    #[serde(default)]
    pub detail: String,
}

impl ServiceEvent {
    /// Build an event stamped with the current time.
    pub fn now(
        service: impl Into<String>,
        action: impl Into<String>,
        backend: impl Into<String>,
        outcome: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        Self {
            ts,
            service: service.into(),
            action: action.into(),
            backend: backend.into(),
            outcome: outcome.into(),
            detail: detail.into(),
        }
    }
}

/// Shared event log: ring buffer + JSONL append.
pub struct EventLog {
    path: PathBuf,
    ring: Mutex<VecDeque<ServiceEvent>>,
}

impl EventLog {
    /// Create the log. The file is only created on the first record.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            ring: Mutex::new(VecDeque::with_capacity(RING_CAPACITY)),
        }
    }

    /// The JSONL file backing this log.
    pub fn file_path(&self) -> &Path {
        &self.path
    }

    /// Append one event to the ring and (best-effort) to the JSONL file.
    pub fn record(&self, event: ServiceEvent) {
        if let Ok(mut ring) = self.ring.lock() {
            if ring.len() >= RING_CAPACITY {
                ring.pop_front();
            }
            ring.push_back(event.clone());
        }
        self.append_to_file(&event);
    }

    /// The ring's current contents, oldest first.
    pub fn ring_snapshot(&self) -> Vec<ServiceEvent> {
        self.ring
            .lock()
            .map(|ring| ring.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Read the last `max` events from the JSONL file (CLI view; tolerant of
    /// missing files and corrupt lines — a half-written last line after a
    /// crash must not break the reader).
    pub fn read_recent(&self, max: usize) -> Vec<ServiceEvent> {
        let Ok(file) = fs::File::open(&self.path) else {
            return Vec::new();
        };
        let mut events = Vec::new();
        for line in BufReader::new(file).lines().map_while(Result::ok) {
            if let Ok(event) = serde_json::from_str::<ServiceEvent>(line.trim()) {
                events.push(event);
            }
        }
        if events.len() > max {
            events.split_off(events.len() - max)
        } else {
            events
        }
    }

    fn append_to_file(&self, event: &ServiceEvent) {
        if let Ok(line) = serde_json::to_string(event) {
            if let Some(parent) = self.path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            // Rotate first: a fresh .old replaces the previous one (single
            // generation keeps the run dir tidy; documented bound, no
            // silent unbounded growth).
            if let Ok(meta) = fs::metadata(&self.path) {
                if meta.len() >= MAX_LOG_BYTES {
                    let mut old = self.path.clone().into_os_string();
                    old.push(".old");
                    let _ = fs::rename(&self.path, PathBuf::from(old));
                }
            }
            if let Ok(mut file) = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.path)
            {
                let _ = writeln!(file, "{line}");
            }
        }
    }
}

/// Format a unix-seconds timestamp as `YYYY-MM-DDTHH:MM:SSZ` (no chrono
/// dependency; Howard Hinnant's civil-from-days algorithm).
pub fn format_epoch(ts: u64) -> String {
    let days = (ts / 86_400) as i64;
    let secs_of_day = ts % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        secs_of_day / 3600,
        (secs_of_day % 3600) / 60,
        secs_of_day % 60
    )
}

/// Days since 1970-01-01 → (year, month, day), proleptic Gregorian.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097); // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    ((if m <= 2 { y + 1 } else { y }), m, d)
}

/// One CLI-formatted event line:
/// `2026-11-29T21:03:44Z systemd start apache ok — pid 1234`.
pub fn format_event_line(event: &ServiceEvent) -> String {
    format!(
        "{} {:<6} {:<9} {:<16} {:<5} — {}",
        format_epoch(event.ts),
        event.backend,
        event.action,
        event.service,
        event.outcome,
        event.detail
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(service: &str, action: &str, outcome: &str) -> ServiceEvent {
        ServiceEvent {
            ts: 1_764_400_000,
            service: service.to_string(),
            action: action.to_string(),
            backend: "plain".to_string(),
            outcome: outcome.to_string(),
            detail: String::new(),
        }
    }

    #[test]
    fn record_goes_to_ring_and_file() {
        let dir = tempfile::tempdir().unwrap();
        let log = EventLog::new(dir.path().join("service-events.jsonl"));
        log.record(event("apache", "start", "ok"));
        log.record(event("mysql", "stop", "error"));
        assert_eq!(log.ring_snapshot().len(), 2);
        assert_eq!(log.ring_snapshot()[0].service, "apache");
        let from_disk = log.read_recent(100);
        assert_eq!(from_disk.len(), 2);
        assert_eq!(from_disk[1].action, "stop");
        assert_eq!(from_disk[1].outcome, "error");
    }

    #[test]
    fn read_recent_returns_only_the_last_n() {
        let dir = tempfile::tempdir().unwrap();
        let log = EventLog::new(dir.path().join("service-events.jsonl"));
        for i in 0..10 {
            log.record(event(&format!("svc-{i}"), "start", "ok"));
        }
        let last3 = log.read_recent(3);
        assert_eq!(last3.len(), 3);
        assert_eq!(last3[0].service, "svc-7");
        assert_eq!(last3[2].service, "svc-9");
    }

    #[test]
    fn ring_is_bounded() {
        let dir = tempfile::tempdir().unwrap();
        let log = EventLog::new(dir.path().join("service-events.jsonl"));
        for i in 0..(RING_CAPACITY + 25) {
            log.record(event(&format!("svc-{i}"), "start", "ok"));
        }
        let ring = log.ring_snapshot();
        assert_eq!(ring.len(), RING_CAPACITY);
        // 525 recorded events → the oldest 25 were evicted; ring starts at 25.
        assert_eq!(ring[0].service, "svc-25");
    }

    #[test]
    fn rotation_replaces_single_old_generation() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("service-events.jsonl");
        let log = EventLog::new(&path);
        // One huge detail pushes the file over the bound.
        log.record(ServiceEvent {
            detail: "x".repeat(MAX_LOG_BYTES as usize),
            ..event("big", "start", "ok")
        });
        log.record(event("after", "start", "ok"));
        let old = dir.path().join("service-events.jsonl.old");
        assert!(old.exists(), "rotation should have produced .old");
        assert!(fs::metadata(&old).unwrap().len() > MAX_LOG_BYTES);
        let main = fs::read_to_string(&path).unwrap();
        assert_eq!(main.lines().count(), 1);
        assert!(main.contains("\"after\""));
        // read_recent only reads the main file (documented scope)
        let events = log.read_recent(100);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].service, "after");
    }

    #[test]
    fn corrupt_lines_are_skipped_not_fatal() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("service-events.jsonl");
        fs::write(
            &path,
            "{\"ts\":1,\"service\":\"a\",\"action\":\"start\",\"backend\":\"plain\",\"outcome\":\"ok\"}\n\
             not-json-at-all\n\
             {\"ts\":2,\"service\":\"b\",\"action\":\"stop\",\"backend\":\"plain\",\"outcome\":\"error\"}\n",
        )
        .unwrap();
        let log = EventLog::new(&path);
        let events = log.read_recent(10);
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].service, "a");
    }

    #[test]
    fn format_epoch_known_values() {
        assert_eq!(format_epoch(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_epoch(1_000_000_000), "2001-09-09T01:46:40Z");
        assert_eq!(format_epoch(1_764_400_000), "2025-11-29T07:06:40Z");
        // leap-day check: 2024-02-29T00:00:00Z = 1709164800
        assert_eq!(format_epoch(1_709_164_800), "2024-02-29T00:00:00Z");
    }

    #[test]
    fn format_event_line_shape() {
        let line = format_event_line(&ServiceEvent {
            ts: 1_764_400_000,
            service: "apache".into(),
            action: "start".into(),
            backend: "systemd".into(),
            outcome: "ok".into(),
            detail: "pid 42".into(),
        });
        assert_eq!(
            line,
            "2025-11-29T07:06:40Z systemd start     apache           ok    — pid 42"
        );
    }
}
