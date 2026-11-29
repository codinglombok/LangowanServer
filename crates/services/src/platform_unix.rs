//! Unix process control via libc signals (SIGTERM for graceful stops,
//! SIGKILL as the bounded fallback). Windows SCM / launchd / systemd
//! integrations come later behind the same trait (tech_debt #1).

use std::io;

use crate::{Result, ServicesError};

/// Returns `true` when the process exists (signal 0 performs error checking
/// without delivering a signal).
///
/// Guard: `pid == 0` ("current process group") and out-of-`pid_t` values are
/// reported as *not alive* — `kill(-1, sig)` would target every process.
pub fn pid_alive(pid: u32) -> bool {
    if pid == 0 || pid > i32::MAX as u32 {
        return false;
    }
    unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
}

/// Ask the process to terminate: SIGTERM.
pub fn terminate_graceful(pid: u32) -> Result<()> {
    signal(pid, libc::SIGTERM)
}

/// Kill the process immediately: SIGKILL.
pub fn force_terminate(pid: u32) -> Result<()> {
    signal(pid, libc::SIGKILL)
}

fn signal(pid: u32, sig: libc::c_int) -> Result<()> {
    if pid == 0 || pid > i32::MAX as u32 {
        return Err(ServicesError::Control {
            pid,
            source: io::Error::new(io::ErrorKind::InvalidInput, "invalid pid"),
        });
    }
    let rc = unsafe { libc::kill(pid as libc::pid_t, sig) };
    if rc == 0 {
        Ok(())
    } else {
        Err(ServicesError::Control {
            pid,
            source: io::Error::last_os_error(),
        })
    }
}
