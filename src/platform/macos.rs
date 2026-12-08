//! macOS: IOKit power assertions.

use std::ffi::{CStr, c_char, c_void};
use std::time::Duration;
use std::{io, mem, ptr};

type CFStringRef = *const c_void;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFStringCreateWithCString(
        alloc: *const c_void,
        string: *const c_char,
        encoding: u32,
    ) -> CFStringRef;
    fn CFRelease(object: *const c_void);
}

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPMAssertionCreateWithName(
        assertion_type: CFStringRef,
        level: u32,
        name: CFStringRef,
        id: *mut u32,
    ) -> i32;
    fn IOPMAssertionRelease(id: u32) -> i32;
}

const UTF8: u32 = 0x0800_0100;
const LEVEL_ON: u32 = 255;
const SYSTEM: &CStr = c"PreventUserIdleSystemSleep";
const DISPLAY: &CStr = c"PreventUserIdleDisplaySleep";
const NAME: &CStr = c"wakamole";

/// Assertions that are released when this is dropped, or when the process exits.
pub struct Awake(Vec<u32>);

impl Drop for Awake {
    fn drop(&mut self) {
        for &id in &self.0 {
            unsafe { IOPMAssertionRelease(id) };
        }
    }
}

pub fn stay_awake(display: bool) -> io::Result<Awake> {
    let mut awake = Awake(Vec::new());
    let types = if display {
        &[SYSTEM, DISPLAY][..]
    } else {
        &[SYSTEM][..]
    };
    for assertion_type in types {
        awake.0.push(assert(assertion_type)?);
    }
    Ok(awake)
}

fn assert(assertion_type: &CStr) -> io::Result<u32> {
    unsafe {
        let assertion_type = CFStringCreateWithCString(ptr::null(), assertion_type.as_ptr(), UTF8);
        let name = CFStringCreateWithCString(ptr::null(), NAME.as_ptr(), UTF8);
        let mut id = 0;
        let result = IOPMAssertionCreateWithName(assertion_type, LEVEL_ON, name, &mut id);
        CFRelease(name);
        CFRelease(assertion_type);
        if result != 0 {
            return Err(io::Error::other(format!(
                "macOS refused the request to stay awake (IOReturn {result:#x})"
            )));
        }
        Ok(id)
    }
}

/// Only pmset can switch the power mode, and only as root. Leave it alone.
pub fn boost() -> io::Result<()> {
    eprintln!("wakamole: --hot does nothing on macOS, carrying on without it");
    Ok(())
}

pub fn restore() {}

/// Returns when the process exits, or when the timeout runs out.
pub fn wait_for_pid(pid: u32, timeout: Option<Duration>) -> io::Result<()> {
    let cannot = |err: io::Error| io::Error::other(format!("cannot wait for PID {pid}: {err}"));
    unsafe {
        let queue = libc::kqueue();
        if queue < 0 {
            return Err(cannot(io::Error::last_os_error()));
        }
        let mut event: libc::kevent = mem::zeroed();
        event.ident = pid as usize;
        event.filter = libc::EVFILT_PROC;
        event.flags = libc::EV_ADD | libc::EV_ONESHOT;
        event.fflags = libc::NOTE_EXIT;
        // Registered first on its own, so that a missing process shows up as an error here.
        let result = libc::kevent(queue, &event, 1, ptr::null_mut(), 0, ptr::null());
        if result < 0 {
            let err = io::Error::last_os_error();
            libc::close(queue);
            return Err(cannot(err));
        }
        let timeout = timeout.map(|timeout| libc::timespec {
            tv_sec: timeout.as_secs().min(libc::time_t::MAX as u64) as libc::time_t,
            tv_nsec: 0,
        });
        let timeout = timeout.as_ref().map_or(ptr::null(), |timeout| timeout);
        let result = loop {
            let result = libc::kevent(queue, ptr::null(), 0, &mut event, 1, timeout);
            if result >= 0 || io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                break result;
            }
        };
        let err = io::Error::last_os_error();
        libc::close(queue);
        if result < 0 {
            return Err(err);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    /// The assertions of this process, as pmset lists them.
    fn assertions() -> Vec<String> {
        let output = Command::new("pmset")
            .args(["-g", "assertions"])
            .output()
            .unwrap();
        let pid = format!("pid {}(", std::process::id());
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter(|line| line.contains(&pid) && line.contains("named: \"wakamole\""))
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn asks_macos_to_stay_awake() {
        let has = |assertions: &[String], kind: &str| {
            assertions
                .iter()
                .any(|line| line.contains(&format!(" {kind} named")))
        };
        let awake = stay_awake(true).unwrap();
        let during = assertions();
        drop(awake);
        assert!(has(&during, "PreventUserIdleSystemSleep"), "{during:?}");
        assert!(has(&during, "PreventUserIdleDisplaySleep"), "{during:?}");
        assert!(assertions().is_empty());
    }
}
