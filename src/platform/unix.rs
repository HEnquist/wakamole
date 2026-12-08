//! What Linux and macOS share: running the command, and the signals.

use std::io;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Command, exit};
use std::sync::atomic::{AtomicI32, Ordering};
use std::{mem, ptr, thread};

use libc::{SIGHUP, SIGINT, SIGQUIT, SIGTERM, c_int};

/// The command that is running, or 0.
static CHILD: AtomicI32 = AtomicI32::new(0);

const SIGNALS: [c_int; 4] = [SIGINT, SIGQUIT, SIGTERM, SIGHUP];

fn empty_set() -> libc::sigset_t {
    unsafe {
        let mut set = mem::zeroed();
        libc::sigemptyset(&mut set);
        set
    }
}

fn signal_set() -> libc::sigset_t {
    let mut set = empty_set();
    for signal in SIGNALS {
        unsafe { libc::sigaddset(&mut set, signal) };
    }
    set
}

/// Blocks the signals and handles them on a thread of their own.
/// Threads inherit the mask, so this has to run before any other thread starts.
pub fn init() {
    let set = signal_set();
    unsafe { libc::pthread_sigmask(libc::SIG_BLOCK, &set, ptr::null_mut()) };
    thread::spawn(move || {
        loop {
            let mut signal = 0;
            if unsafe { libc::sigwait(&set, &mut signal) } != 0 {
                continue;
            }
            let child = CHILD.load(Ordering::SeqCst);
            if child == 0 {
                super::restore();
                die(signal);
            }
            // Ctrl+C reaches the command as well. Let it decide what to do, and stay until it
            // exits. A plain kill only reaches wakamole, so pass it on.
            if matches!(signal, SIGTERM | SIGHUP) {
                unsafe { libc::kill(child, signal) };
            }
        }
    });
}

/// Exits the way the signal would have, so the shell sees what happened.
fn die(signal: c_int) -> ! {
    unsafe {
        libc::signal(signal, libc::SIG_DFL);
        let mut set = empty_set();
        libc::sigaddset(&mut set, signal);
        libc::pthread_sigmask(libc::SIG_UNBLOCK, &set, ptr::null_mut());
        libc::raise(signal);
    }
    exit(128 + signal);
}

/// Scripts need no help here, the shebang line says what runs them.
pub fn run_command(program: &str, args: &[String], hot: bool) -> io::Result<i32> {
    let path =
        which::which(program).map_err(|err| io::Error::other(format!("{program}: {err}")))?;
    let mut command = Command::new(path);
    command.arg0(program).args(args);
    // The command would inherit the blocked signals otherwise, at least through posix_spawn.
    unsafe {
        command.pre_exec(|| {
            let set = empty_set();
            libc::pthread_sigmask(libc::SIG_SETMASK, &set, ptr::null_mut());
            Ok(())
        });
    }
    #[cfg(target_os = "linux")]
    if hot {
        super::linux::run_as_sudo_user(&mut command)?;
    }
    #[cfg(not(target_os = "linux"))]
    let _ = hot;
    let mut child = command.spawn()?;
    CHILD.store(child.id() as i32, Ordering::SeqCst);
    let status = child.wait();
    CHILD.store(0, Ordering::SeqCst);
    let status = status?;
    // A command killed by a signal has no exit code. Shells use 128 plus the signal.
    Ok(status
        .code()
        .or_else(|| status.signal().map(|signal| 128 + signal))
        .unwrap_or(1))
}
