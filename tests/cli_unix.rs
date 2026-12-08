#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

fn wakamole() -> Command {
    Command::new(env!("CARGO_BIN_EXE_wakamole"))
}

fn send(child: &Child, signal: &str) {
    let status = Command::new("kill")
        .args([signal, &child.id().to_string()])
        .status();
    assert!(status.unwrap().success());
}

fn write_script(name: &str, script: &str) {
    let path = format!("{}/{name}", env!("CARGO_TARGET_TMPDIR"));
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn passes_on_the_exit_code() {
    let status = wakamole().args(["sh", "-c", "exit 7"]).status();
    assert_eq!(status.unwrap().code(), Some(7));
}

#[test]
fn passes_on_a_signal_as_128_plus_the_signal() {
    let status = wakamole().args(["sh", "-c", "kill -TERM $$"]).status();
    assert_eq!(status.unwrap().code(), Some(128 + 15));
}

#[test]
fn leaves_flags_after_the_command_alone() {
    let output = wakamole().args(["echo", "--hot"]).output();
    let stdout = String::from_utf8(output.unwrap().stdout).unwrap();
    assert_eq!(stdout.trim(), "--hot");
}

#[test]
fn runs_scripts_on_the_path() {
    write_script("guacamole", "#!/bin/sh\nexit 3\n");
    let dir = env!("CARGO_TARGET_TMPDIR");
    let path = format!("{dir}:{}", std::env::var("PATH").unwrap());
    let status = wakamole().arg("guacamole").env("PATH", path).status();
    assert_eq!(status.unwrap().code(), Some(3));
}

#[test]
fn runs_scripts_in_the_current_directory() {
    write_script("queso fundido.sh", "#!/bin/sh\necho \"$1|$2\"\nexit 6\n");
    let output = wakamole()
        .args(["./queso fundido.sh", "two chips", "--hot"])
        .current_dir(env!("CARGO_TARGET_TMPDIR"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(6));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(stdout.trim(), "two chips|--hot");
}

#[test]
fn fails_on_an_unknown_command() {
    let output = wakamole().arg("no-such-dish").output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("no-such-dish"));
}

#[test]
fn waits_for_a_process() {
    let mut guest = Command::new("sleep").arg("1").spawn().unwrap();
    let start = Instant::now();
    let status = wakamole()
        .args(["--wait", &guest.id().to_string()])
        .status();
    assert!(status.unwrap().success());
    assert!(start.elapsed() >= Duration::from_millis(500));
    guest.wait().unwrap();
}

#[test]
fn fails_to_wait_for_a_missing_process() {
    let mut gone = Command::new("true").spawn().unwrap();
    gone.wait().unwrap();
    let output = wakamole()
        .args(["--wait", &gone.id().to_string()])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("cannot wait for PID"));
}

#[test]
fn stops_after_the_timeout() {
    let start = Instant::now();
    let status = wakamole()
        .args(["--timeout", "1"])
        .stdout(Stdio::null())
        .status();
    assert!(status.unwrap().success());
    assert!(start.elapsed() >= Duration::from_secs(1));
}

#[test]
fn leaves_ctrl_c_to_the_command() {
    // Only wakamole gets the signal here, so the command carries on and decides the exit code.
    let mut waiter = wakamole()
        .args(["sh", "-c", "sleep 1; exit 5"])
        .spawn()
        .unwrap();
    sleep(Duration::from_millis(300));
    send(&waiter, "-INT");
    assert_eq!(waiter.wait().unwrap().code(), Some(5));
}

#[test]
fn passes_on_a_plain_kill_to_the_command() {
    let start = Instant::now();
    let mut waiter = wakamole().args(["sleep", "10"]).spawn().unwrap();
    sleep(Duration::from_millis(300));
    send(&waiter, "-TERM");
    assert_eq!(waiter.wait().unwrap().code(), Some(128 + 15));
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn stops_on_ctrl_c_without_a_command() {
    let mut waiter = wakamole().stdout(Stdio::null()).spawn().unwrap();
    sleep(Duration::from_millis(300));
    send(&waiter, "-INT");
    assert_eq!(waiter.wait().unwrap().signal(), Some(2));
}
