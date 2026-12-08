//! One backend per operating system, all with the same functions:
//!
//! - `init` runs first, before any other thread starts.
//! - `stay_awake` keeps the machine awake until what it returns is dropped, or the process exits.
//! - `boost` is `--hot`. `restore` undoes what it changed, and does nothing otherwise.
//! - `run_command` runs a command and returns its exit code.
//! - `wait_for_pid` waits for another process to exit.

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub use unix::{init, run_command};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::{boost, restore, stay_awake, wait_for_pid};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::{boost, restore, stay_awake, wait_for_pid};

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
compile_error!("wakamole works on Windows, Linux and macOS");
