//! Sets the cpufreq governor to performance, for when there is no power-profiles-daemon.
//!
//! Unlike the rest, this is not undone when wakamole dies. A state file under /run says what to
//! put back, so the next `--hot` can clean up after a run that was killed.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const SYSFS: &str = "/sys/devices/system/cpu/cpufreq";
const RUN_DIR: &str = "/run/wakamole";
const PERFORMANCE: &str = "performance";

struct Saved {
    governors: Vec<(PathBuf, String)>,
    state_file: PathBuf,
}

/// The governors to go back to.
static SAVED: Mutex<Option<Saved>> = Mutex::new(None);

pub fn boost() -> io::Result<()> {
    boost_in(Path::new(SYSFS), Path::new(RUN_DIR))
}

/// Does nothing unless `boost` changed something.
pub fn restore() {
    let Some(saved) = SAVED.lock().unwrap().take() else {
        return;
    };
    if put_back(&saved.governors) {
        let _ = fs::remove_file(&saved.state_file);
    }
}

pub fn restore_stale() {
    restore_stale_in(Path::new(RUN_DIR));
}

fn boost_in(sysfs: &Path, run_dir: &Path) -> io::Result<()> {
    let policies = fs::read_dir(sysfs).map_err(|err| match err.kind() {
        io::ErrorKind::NotFound => io::Error::other("no CPU frequency scaling here"),
        _ => err,
    })?;
    let mut governors = Vec::new();
    for policy in policies {
        let policy = policy?.path();
        let is_policy = policy
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with("policy"));
        if !is_policy {
            continue;
        }
        let file = policy.join("scaling_governor");
        let current = fs::read_to_string(&file)?.trim().to_owned();
        // Already there, perhaps because of another wakamole. That one restores it.
        if current == PERFORMANCE {
            continue;
        }
        let available = fs::read_to_string(policy.join("scaling_available_governors"))?;
        if !available.split_whitespace().any(|name| name == PERFORMANCE) {
            return Err(io::Error::other(
                "the CPU frequency driver has no performance governor",
            ));
        }
        governors.push((file, current));
    }
    if governors.is_empty() {
        return Ok(());
    }
    // Written before anything changes, so that a killed run can always be cleaned up after.
    fs::create_dir_all(run_dir)?;
    let state_file = run_dir.join(format!("governors.{}", std::process::id()));
    let state: String = governors
        .iter()
        .map(|(file, governor)| format!("{}\t{governor}\n", file.display()))
        .collect();
    fs::write(&state_file, state)?;
    let mut saved = SAVED.lock().unwrap();
    *saved = Some(Saved {
        governors,
        state_file,
    });
    for (file, _) in &saved.as_ref().unwrap().governors {
        fs::write(file, PERFORMANCE)?;
    }
    Ok(())
}

/// Puts back the governors of earlier runs that were killed before they could do it.
fn restore_stale_in(run_dir: &Path) {
    let Ok(entries) = fs::read_dir(run_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let state_file = entry.path();
        let pid = state_file
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.strip_prefix("governors."))
            .and_then(|pid| pid.parse::<libc::pid_t>().ok());
        let Some(pid) = pid else {
            continue;
        };
        if is_running(pid) {
            continue;
        }
        let Ok(state) = fs::read_to_string(&state_file) else {
            continue;
        };
        eprintln!("wakamole: putting back the CPU governors that an earlier run left on hot");
        let governors: Vec<_> = state
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .map(|(file, governor)| (PathBuf::from(file), governor.to_owned()))
            .collect();
        if put_back(&governors) {
            let _ = fs::remove_file(&state_file);
        }
    }
}

/// Returns false if any of them could not be put back.
fn put_back(governors: &[(PathBuf, String)]) -> bool {
    let mut ok = true;
    for (file, governor) in governors {
        if let Err(err) = fs::write(file, governor) {
            eprintln!(
                "wakamole: cannot put back the {governor} governor in {}: {err}",
                file.display()
            );
            ok = false;
        }
    }
    ok
}

fn is_running(pid: libc::pid_t) -> bool {
    let alive = unsafe { libc::kill(pid, 0) } == 0;
    alive || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pretend sysfs with these governors, and a run directory.
    fn kitchen(name: &str, governors: &[&str]) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("wakamole-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let sysfs = dir.join("cpufreq");
        for (index, governor) in governors.iter().enumerate() {
            let policy = sysfs.join(format!("policy{index}"));
            fs::create_dir_all(&policy).unwrap();
            fs::write(policy.join("scaling_governor"), format!("{governor}\n")).unwrap();
            fs::write(
                policy.join("scaling_available_governors"),
                "ondemand performance powersave\n",
            )
            .unwrap();
        }
        (sysfs, dir.join("run"))
    }

    fn governors(sysfs: &Path) -> Vec<String> {
        let mut governors: Vec<_> = fs::read_dir(sysfs)
            .unwrap()
            .map(|policy| {
                let file = policy.unwrap().path().join("scaling_governor");
                fs::read_to_string(file).unwrap().trim().to_owned()
            })
            .collect();
        governors.sort();
        governors
    }

    #[test]
    fn switches_to_performance_and_back() {
        let (sysfs, run_dir) = kitchen("governors", &["ondemand", "performance"]);
        boost_in(&sysfs, &run_dir).unwrap();
        assert_eq!(governors(&sysfs), ["performance", "performance"]);
        assert_eq!(fs::read_dir(&run_dir).unwrap().count(), 1);
        restore();
        assert_eq!(governors(&sysfs), ["ondemand", "performance"]);
        assert_eq!(fs::read_dir(&run_dir).unwrap().count(), 0);
        fs::remove_dir_all(sysfs.parent().unwrap()).unwrap();
    }

    #[test]
    fn cleans_up_after_a_killed_run() {
        let (sysfs, run_dir) = kitchen("stale", &["powersave", "performance"]);
        let file = sysfs.join("policy0/scaling_governor");
        fs::write(&file, PERFORMANCE).unwrap();
        let state = format!("{}\tpowersave\n", file.display());
        // One run that is gone, and one that is still cooking.
        let mut gone = std::process::Command::new("true").spawn().unwrap();
        gone.wait().unwrap();
        fs::create_dir_all(&run_dir).unwrap();
        fs::write(run_dir.join(format!("governors.{}", gone.id())), &state).unwrap();
        let running = run_dir.join(format!("governors.{}", std::process::id()));
        fs::write(&running, &state).unwrap();

        restore_stale_in(&run_dir);
        assert_eq!(governors(&sysfs), ["performance", "powersave"]);
        let left: Vec<_> = fs::read_dir(&run_dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert_eq!(left, [running]);
        fs::remove_dir_all(sysfs.parent().unwrap()).unwrap();
    }
}
