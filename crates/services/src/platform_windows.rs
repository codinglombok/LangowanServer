//! Windows process control (M0 plain-process mode).
//!
//! * Alive check: `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` +
//!   `GetExitCodeProcess` == STILL_ACTIVE.
//! * Graceful stop: `taskkill /PID <pid>` without `/F` — best effort, it
//!   posts WM_CLOSE to the process's windows. Console applications without a
//!   window may refuse; [`super::plain`] then falls back to
//!   `TerminateProcess` after the caller's timeout.
//! * Force kill: `OpenProcess(PROCESS_TERMINATE)` + `TerminateProcess`.
//!
//! Native Windows SCM integration is tech_debt #1 (`docs/tech_debt.md`).

use std::io;

use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, TerminateProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_TERMINATE,
};

use crate::{Result, ServicesError};

/// `GetExitCodeProcess` reports this for a process that is still running.
const STILL_ACTIVE: u32 = 259;

/// Returns `true` when the process exists and has not exited.
pub fn pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut exit_code: u32 = 0;
        let alive = GetExitCodeProcess(handle, &mut exit_code) != 0 && exit_code == STILL_ACTIVE;
        CloseHandle(handle);
        alive
    }
}

/// Best-effort graceful stop via `taskkill` (no `/F`). Never fails the
/// caller: the bounded wait in `PlainProcessController::stop` decides whether
/// a force kill is still needed.
pub fn terminate_graceful(pid: u32) -> Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let _ = std::process::Command::new("taskkill")
        .args(["/PID", &pid.to_string()])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    Ok(())
}

/// Kill the process immediately via `TerminateProcess`.
pub fn force_terminate(pid: u32) -> Result<()> {
    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if handle.is_null() {
            return Err(ServicesError::Control {
                pid,
                source: io::Error::last_os_error(),
            });
        }
        let terminated = TerminateProcess(handle, 1);
        if terminated == 0 {
            let source = io::Error::last_os_error();
            CloseHandle(handle);
            return Err(ServicesError::Control { pid, source });
        }
        CloseHandle(handle);
        Ok(())
    }
}
