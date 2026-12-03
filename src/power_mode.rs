//! Switches the Windows power mode to best performance, and back.

use std::io;
use std::sync::Mutex;

use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;
use windows_sys::core::BOOL;

#[repr(C)]
#[derive(Clone, Copy, PartialEq)]
struct Guid(u32, u16, u16, [u8; 8]);

/// GUID_POWER_MODE_BEST_PERFORMANCE
const BEST_PERFORMANCE: Guid = Guid(
    0xded574b5,
    0x45a0,
    0x4f42,
    [0x87, 0x37, 0x46, 0x34, 0x5c, 0x09, 0xc2, 0x38],
);

type GetMode = unsafe extern "system" fn(*mut Guid) -> u32;
type SetMode = unsafe extern "system" fn(*const Guid) -> u32;

// windows-sys does not have these.
#[link(name = "powrprof", kind = "raw-dylib")]
unsafe extern "system" {
    fn PowerGetUserConfiguredACPowerMode(mode: *mut Guid) -> u32;
    fn PowerSetUserConfiguredACPowerMode(mode: *const Guid) -> u32;
    fn PowerGetUserConfiguredDCPowerMode(mode: *mut Guid) -> u32;
    fn PowerSetUserConfiguredDCPowerMode(mode: *const Guid) -> u32;
}

/// Windows keeps one power mode for mains and one for battery.
const SOURCES: [(GetMode, SetMode); 2] = [
    (
        PowerGetUserConfiguredACPowerMode,
        PowerSetUserConfiguredACPowerMode,
    ),
    (
        PowerGetUserConfiguredDCPowerMode,
        PowerSetUserConfiguredDCPowerMode,
    ),
];

/// The modes to go back to.
static SAVED: Mutex<Vec<(SetMode, Guid)>> = Mutex::new(Vec::new());

pub fn boost() -> io::Result<()> {
    if unsafe { SetConsoleCtrlHandler(Some(restore_on_exit), 1) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut saved = SAVED.lock().unwrap();
    for (get, set) in SOURCES {
        let mut mode = Guid(0, 0, 0, [0; 8]);
        check(unsafe { get(&mut mode) })?;
        // Already there, perhaps because of another wakamole. That one restores it.
        if mode != BEST_PERFORMANCE {
            check(unsafe { set(&BEST_PERFORMANCE) })?;
            saved.push((set, mode));
        }
    }
    Ok(())
}

/// Does nothing unless `boost` changed something.
pub fn restore() {
    for (set, mode) in SAVED.lock().unwrap().drain(..) {
        if let Err(err) = check(unsafe { set(&mode) }) {
            eprintln!("wakamole: cannot restore the power mode: {err}");
        }
    }
}

/// Runs on Ctrl+C or when the console closes, then lets Windows end the process.
unsafe extern "system" fn restore_on_exit(_event: u32) -> BOOL {
    restore();
    0
}

fn check(code: u32) -> io::Result<()> {
    match code {
        0 => Ok(()),
        code => Err(io::Error::from_raw_os_error(code as i32)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn modes() -> [Guid; 2] {
        SOURCES.map(|(get, _)| {
            let mut mode = Guid(0, 0, 0, [0; 8]);
            check(unsafe { get(&mut mode) }).unwrap();
            mode
        })
    }

    #[test]
    fn switches_to_best_performance_and_back() {
        let before = modes();
        let boosted = boost();
        let during = modes();
        restore();
        boosted.unwrap();
        assert!(during == [BEST_PERFORMANCE; 2]);
        assert!(modes() == before);
    }
}
