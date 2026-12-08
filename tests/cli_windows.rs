#![cfg(windows)]

use std::fs;
use std::process::{Command, Stdio};

fn wakamole() -> Command {
    Command::new(env!("CARGO_BIN_EXE_wakamole"))
}

#[test]
fn passes_on_the_exit_code() {
    let status = wakamole().args(["cmd", "/c", "exit", "7"]).status();
    assert_eq!(status.unwrap().code(), Some(7));
}

#[test]
fn leaves_flags_after_the_command_alone() {
    let output = wakamole().args(["cmd", "/c", "echo", "--hot"]).output();
    let stdout = String::from_utf8(output.unwrap().stdout).unwrap();
    assert_eq!(stdout.trim(), "--hot");
}

#[test]
fn runs_scripts_on_the_path() {
    let dir = env!("CARGO_TARGET_TMPDIR");
    fs::write(format!("{dir}/guacamole.cmd"), "@exit /b 3\r\n").unwrap();
    let path = format!("{dir};{}", std::env::var("PATH").unwrap());
    let status = wakamole().arg("guacamole").env("PATH", path).status();
    assert_eq!(status.unwrap().code(), Some(3));
}

#[test]
fn runs_powershell_scripts() {
    let dir = env!("CARGO_TARGET_TMPDIR");
    let script = "param($Dip, [switch]$Hot)\n\"$Dip $Hot\"\nexit 4\n";
    fs::write(format!("{dir}/salsa verde.ps1"), script).unwrap();
    let output = wakamole()
        .args(["salsa verde.ps1", "two chips", "-Hot"])
        .current_dir(dir)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(4));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(stdout.trim(), "two chips True");
}

#[test]
fn runs_batch_files_in_the_current_directory() {
    let dir = env!("CARGO_TARGET_TMPDIR");
    let script = "@echo %~1 %2\r\n@exit /b 5\r\n";
    fs::write(format!("{dir}/pico de gallo.bat"), script).unwrap();
    let output = wakamole()
        .args(["pico de gallo.bat", "two chips", "salsa"])
        .current_dir(dir)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(5));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(stdout.trim(), "two chips salsa");
}

#[test]
fn runs_shell_scripts_in_git_bash() {
    let dir = env!("CARGO_TARGET_TMPDIR");
    // ls is not a bash builtin, so this also checks that the Git Bash tools are found.
    let script = "ls \"$0\" > /dev/null || exit 1\necho \"$1|$2\"\nexit 6\n";
    fs::write(format!("{dir}/queso fundido.sh"), script).unwrap();
    let output = wakamole()
        .args(["queso fundido.sh", "two chips", "--hot"])
        .current_dir(dir)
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
    // Takes about two seconds.
    let mut guest = Command::new("ping")
        .args(["-n", "3", "127.0.0.1"])
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let status = wakamole()
        .args(["--wait", &guest.id().to_string()])
        .status();
    assert!(status.unwrap().success());
    assert!(guest.try_wait().unwrap().is_some());
}
