//! Linux: logind and the desktop over D-Bus, and power-profiles-daemon or cpufreq for `--hot`.
//!
//! The D-Bus holds end when the process or its bus connection goes away, even on a crash.
//! Only the cpufreq fallback needs cleaning up afterwards.

mod governors;
mod sudo;

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::time::{Duration, Instant};

use zbus::{Connection, OwnedVariant, Variant, connection};

pub use governors::restore;
pub use sudo::run_as_sudo_user;

/// Long enough for a busy desktop, short enough that a stuck service does not hold up the job.
const TIMEOUT: Duration = Duration::from_secs(10);

const REASON: &str = "wakamole is running";

/// What keeps the machine awake. Dropping it lets go.
pub struct Awake {
    _inhibit: Option<zbus::OwnedFd>,
    _display: Option<Connection>,
}

fn connect(system: bool) -> zbus::Result<Connection> {
    zbus::block_on(async {
        let builder = if system {
            connection::Builder::system()
        } else {
            connection::Builder::session()
        };
        builder.method_timeout(TIMEOUT).build().await
    })
}

fn call<B, R>(
    connection: &Connection,
    destination: &str,
    path: &str,
    interface: &str,
    method: &str,
    body: &B,
) -> zbus::Result<R>
where
    B: serde::Serialize + zbus::DynamicType,
    R: serde::de::DeserializeOwned + zbus::Type,
{
    zbus::block_on(async {
        let reply = connection
            .call_method(Some(destination), path, Some(interface), method, body)
            .await?;
        reply.body().deserialize()
    })
}

/// Errors that mean there is nobody to ask, rather than a refusal.
fn is_missing(err: &zbus::Error) -> bool {
    match err {
        zbus::Error::FDO(err) => matches!(
            **err,
            zbus::fdo::Error::ServiceUnknown(_) | zbus::fdo::Error::NameHasNoOwner(_)
        ),
        zbus::Error::MethodError(name, ..) => matches!(
            name.as_str(),
            "org.freedesktop.DBus.Error.ServiceUnknown"
                | "org.freedesktop.DBus.Error.NameHasNoOwner"
        ),
        zbus::Error::Connection(..) | zbus::Error::InputOutput(_) | zbus::Error::Address(_) => true,
        _ => false,
    }
}

pub fn stay_awake(display: bool) -> io::Result<Awake> {
    let inhibit = match connect(true).and_then(|system| inhibit_sleep(&system)) {
        Ok(fd) => Some(fd),
        // A container, or a box without logind or elogind. Nothing here puts the machine to
        // sleep that wakamole could ask.
        Err(err) if is_missing(&err) => {
            eprintln!("wakamole: cannot reach logind, so nobody to ask to stay awake ({err})");
            None
        }
        Err(err) => {
            return Err(io::Error::other(format!(
                "logind refused the request to stay awake: {err}"
            )));
        }
    };
    let display = if display { keep_display_on() } else { None };
    Ok(Awake {
        _inhibit: inhibit,
        _display: display,
    })
}

/// The lock lasts until the returned file descriptor is closed.
fn inhibit_sleep(system: &Connection) -> zbus::Result<zbus::OwnedFd> {
    let inhibit = |what: &str| {
        call(
            system,
            "org.freedesktop.login1",
            "/org/freedesktop/login1",
            "org.freedesktop.login1.Manager",
            "Inhibit",
            &(what, "wakamole", REASON, "block"),
        )
    };
    match inhibit("idle:sleep") {
        // The default polkit rules only allow a sleep lock from a local session, not over SSH
        // or from a service. An idle lock is allowed from anywhere.
        Err(zbus::Error::FDO(err))
            if matches!(
                *err,
                zbus::fdo::Error::AccessDenied(_)
                    | zbus::fdo::Error::InteractiveAuthorizationRequired(_)
            ) =>
        {
            eprintln!(
                "wakamole: logind only allows an idle lock here, \
                 so a suspend asked for by something else still goes ahead"
            );
            inhibit("idle")
        }
        result => result,
    }
}

/// Desktops do not reliably keep the screen on for a logind idle lock, so ask the desktop.
/// Each of these lasts until the session bus connection closes.
fn keep_display_on() -> Option<Connection> {
    // Without a display there is nothing to keep on. This also covers SSH and headless boxes,
    // where asking could start a portal that never answers.
    if std::env::var_os("WAYLAND_DISPLAY").is_none() && std::env::var_os("DISPLAY").is_none() {
        return None;
    }
    const IDLE: u32 = 8;
    let session = match connect(false) {
        Ok(session) => session,
        Err(err) => {
            eprintln!("wakamole: cannot reach the desktop to keep the display on ({err})");
            return None;
        }
    };
    let options = HashMap::from([("reason", Variant::from(REASON))]);
    let portal = call::<_, zbus::OwnedObjectPath>(
        &session,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Inhibit",
        "Inhibit",
        &("", IDLE, options),
    );
    let screensaver = || {
        call::<_, u32>(
            &session,
            "org.freedesktop.ScreenSaver",
            "/org/freedesktop/ScreenSaver",
            "org.freedesktop.ScreenSaver",
            "Inhibit",
            &("wakamole", REASON),
        )
    };
    let gnome = || {
        call::<_, u32>(
            &session,
            "org.gnome.SessionManager",
            "/org/gnome/SessionManager",
            "org.gnome.SessionManager",
            "Inhibit",
            &("wakamole", 0u32, REASON, IDLE),
        )
    };
    let result = portal
        .map(drop)
        .or_else(|_| screensaver().map(drop))
        .or_else(|_| gnome().map(drop));
    match result {
        Ok(()) => Some(session),
        Err(err) => {
            eprintln!("wakamole: the desktop would not keep the display on ({err})");
            None
        }
    }
}

/// What `--hot` holds on to. Dropping it lets go, except for the CPU governors.
pub struct Hot {
    _profile: Option<Connection>,
    _latency: Option<File>,
}

/// Tries power-profiles-daemon first, as desktops use it, and the CPU governors if that is
/// missing. Keeps the CPUs out of deep sleep states as well, when allowed to.
pub fn boost() -> io::Result<Hot> {
    governors::restore_stale();
    let profile = hold_performance_profile().ok();
    let problem = match profile {
        Some(_) => None,
        None => governors::boost().err(),
    };
    if let Some(err) = problem {
        if err.kind() == io::ErrorKind::PermissionDenied {
            eprintln!(
                "wakamole: --hot needs power-profiles-daemon, or root for the CPU governor, \
                 carrying on without it"
            );
        } else {
            eprintln!(
                "wakamole: --hot cannot set the CPU governor ({err}), carrying on without it"
            );
        }
    }
    Ok(Hot {
        _profile: profile,
        _latency: hold_dma_latency().ok(),
    })
}

/// tuned-ppd and older versions of power-profiles-daemon only have the legacy name.
const POWER_PROFILES: [(&str, &str); 2] = [
    (
        "org.freedesktop.UPower.PowerProfiles",
        "/org/freedesktop/UPower/PowerProfiles",
    ),
    ("net.hadess.PowerProfiles", "/net/hadess/PowerProfiles"),
];

/// The hold ends when the connection closes.
fn hold_performance_profile() -> zbus::Result<Connection> {
    let system = connect(true)?;
    let mut last_err = zbus::Error::Unsupported;
    for (name, path) in POWER_PROFILES {
        let profiles = match power_profiles(&system, name, path) {
            Ok(profiles) => profiles,
            Err(err) => {
                last_err = err;
                continue;
            }
        };
        if !profiles.iter().any(|profile| profile == "performance") {
            return Err(zbus::Error::Unsupported);
        }
        call::<_, u32>(
            &system,
            name,
            path,
            name,
            "HoldProfile",
            &("performance", REASON, "wakamole"),
        )?;
        return Ok(system);
    }
    Err(last_err)
}

/// The names of the profiles the daemon offers.
fn power_profiles(system: &Connection, name: &str, path: &str) -> zbus::Result<Vec<String>> {
    let profiles: OwnedVariant = call(
        system,
        name,
        path,
        "org.freedesktop.DBus.Properties",
        "Get",
        &(name, "Profiles"),
    )?;
    let profiles: Vec<HashMap<String, OwnedVariant>> = profiles.try_into()?;
    Ok(profiles
        .iter()
        .filter_map(|profile| {
            let name = profile.get("Profile")?;
            <&str>::try_from(&**name).ok().map(str::to_owned)
        })
        .collect())
}

/// While the file is open, the CPUs stay out of the deep sleep states that are slow to wake from.
fn hold_dma_latency() -> io::Result<File> {
    let mut file = OpenOptions::new()
        .write(true)
        .open("/dev/cpu_dma_latency")?;
    file.write_all(&0i32.to_ne_bytes())?;
    Ok(file)
}

/// Returns when the process exits, or when the timeout runs out.
pub fn wait_for_pid(pid: u32, timeout: Option<Duration>) -> io::Result<()> {
    let cannot = |err: io::Error| io::Error::other(format!("cannot wait for PID {pid}: {err}"));
    let pid = libc::pid_t::try_from(pid)
        .map_err(|_| cannot(io::Error::from_raw_os_error(libc::ESRCH)))?;
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) };
    if fd < 0 {
        let err = io::Error::last_os_error();
        // Kernels older than 5.3 have no pidfd.
        if err.raw_os_error() == Some(libc::ENOSYS) {
            return poll_for_pid(pid, timeout).map_err(cannot);
        }
        return Err(cannot(err));
    }
    let fd = unsafe { OwnedFd::from_raw_fd(fd as i32) };
    let deadline = timeout.map(|timeout| Instant::now() + timeout);
    loop {
        let millis = match deadline {
            Some(deadline) => {
                let left = deadline.saturating_duration_since(Instant::now());
                left.as_millis().min(i32::MAX as u128) as i32
            }
            None => -1,
        };
        let mut poll_fd = libc::pollfd {
            fd: fd.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // The pidfd becomes readable when the process exits.
        match unsafe { libc::poll(&mut poll_fd, 1, millis) } {
            -1 => {
                let err = io::Error::last_os_error();
                if err.kind() != io::ErrorKind::Interrupted {
                    return Err(err);
                }
            }
            0 if deadline.is_some_and(|deadline| Instant::now() >= deadline) => return Ok(()),
            0 => {}
            _ => return Ok(()),
        }
    }
}

/// Checks once a second whether the process is still there.
fn poll_for_pid(pid: libc::pid_t, timeout: Option<Duration>) -> io::Result<()> {
    let deadline = timeout.map(|timeout| Instant::now() + timeout);
    loop {
        if unsafe { libc::kill(pid, 0) } != 0 {
            let err = io::Error::last_os_error();
            // Somebody else's process, but it is there.
            if err.raw_os_error() != Some(libc::EPERM) {
                return if err.raw_os_error() == Some(libc::ESRCH) {
                    Ok(())
                } else {
                    Err(err)
                };
            }
        }
        if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    /// The logind inhibitors as (what, who, pid).
    fn inhibitors(system: &Connection) -> Vec<(String, String, u32)> {
        let list: Vec<(String, String, String, String, u32, u32)> = call(
            system,
            "org.freedesktop.login1",
            "/org/freedesktop/login1",
            "org.freedesktop.login1.Manager",
            "ListInhibitors",
            &(),
        )
        .unwrap();
        list.into_iter()
            .map(|(what, who, _, _, _, pid)| (what, who, pid))
            .collect()
    }

    #[test]
    fn asks_logind_to_stay_awake() {
        let Ok(system) = connect(true) else {
            eprintln!("skipped, no system bus");
            return;
        };
        let ours = |list: Vec<(String, String, u32)>| {
            list.into_iter().any(|(what, who, pid)| {
                what.split(':').any(|what| what == "idle")
                    && who == "wakamole"
                    && pid == std::process::id()
            })
        };
        let awake = match inhibit_sleep(&system) {
            Err(err) if is_missing(&err) => {
                eprintln!("skipped, no logind: {err}");
                return;
            }
            awake => awake.unwrap(),
        };
        assert!(ours(inhibitors(&system)));
        drop(awake);
        assert!(!ours(inhibitors(&system)));
    }

    #[test]
    fn lists_the_power_profiles() {
        let Ok(system) = connect(true) else {
            eprintln!("skipped, no system bus");
            return;
        };
        let (name, path) = POWER_PROFILES[0];
        let profiles = match power_profiles(&system, name, path) {
            Err(err) if is_missing(&err) => {
                eprintln!("skipped, no power-profiles-daemon: {err}");
                return;
            }
            profiles => profiles.unwrap(),
        };
        // Every daemon has these, whatever the hardware.
        assert!(profiles.iter().any(|profile| profile == "balanced"));
        assert!(profiles.iter().any(|profile| profile == "power-saver"));
    }

    #[test]
    fn waits_for_a_process() {
        let mut guest = Command::new("sleep").arg("1").spawn().unwrap();
        let start = Instant::now();
        wait_for_pid(guest.id(), None).unwrap();
        assert!(start.elapsed() >= Duration::from_millis(500));
        guest.wait().unwrap();
    }

    #[test]
    fn stops_waiting_after_the_timeout() {
        let mut guest = Command::new("sleep").arg("10").spawn().unwrap();
        let start = Instant::now();
        wait_for_pid(guest.id(), Some(Duration::from_millis(300))).unwrap();
        let waited = start.elapsed();
        guest.kill().unwrap();
        guest.wait().unwrap();
        assert!(waited >= Duration::from_millis(300) && waited < Duration::from_secs(5));
    }

    #[test]
    fn polls_for_a_process_without_pidfd() {
        let mut guest = Command::new("sleep").arg("10").spawn().unwrap();
        let pid = guest.id() as libc::pid_t;
        poll_for_pid(pid, Some(Duration::ZERO)).unwrap();
        guest.kill().unwrap();
        guest.wait().unwrap();
        // Reaped, so gone.
        poll_for_pid(pid, None).unwrap();
    }
}
