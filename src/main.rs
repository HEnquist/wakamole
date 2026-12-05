//! Keeps Windows awake while something is running.

#[cfg(not(windows))]
compile_error!("wakamole only works on Windows");

mod power_mode;

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, exit};

use clap::Parser;
use windows_sys::Win32::Foundation::{CloseHandle, WAIT_FAILED};
use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT, SetConsoleCtrlHandler};
use windows_sys::Win32::System::Power::{
    ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState,
};
use windows_sys::Win32::System::Threading::{
    INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
};
use windows_sys::core::BOOL;

/// Keep the machine awake while something is running.
///
/// With neither a command nor a PID, it stays awake until Ctrl+C.
#[derive(Parser)]
#[command(version)]
struct Args {
    /// Keep the display on too, like the flames on a queso flameado
    #[arg(long)]
    flameado: bool,

    /// Use the best performance power mode, and switch back afterwards
    #[arg(long)]
    hot: bool,

    /// Stay awake until the process with this PID exits
    #[arg(short, long, value_name = "PID", conflicts_with = "command")]
    wait: Option<u32>,

    /// Command to run, with its arguments
    #[arg(trailing_var_arg = true)]
    command: Vec<String>,
}

fn main() {
    let args = Args::parse();
    let result = run(&args);
    power_mode::restore();
    match result {
        Ok(code) => exit(code),
        Err(err) => {
            eprintln!("wakamole: {err}");
            exit(1);
        }
    }
}

fn run(args: &Args) -> io::Result<i32> {
    stay_awake(args.flameado)?;
    if args.hot {
        power_mode::boost()?;
    }
    if let Some((program, rest)) = args.command.split_first() {
        run_command(program, rest)
    } else if let Some(pid) = args.wait {
        wait_for_pid(pid)?;
        Ok(0)
    } else {
        println!("Staying awake, press Ctrl+C to stop.");
        loop {
            std::thread::park();
        }
    }
}

/// Windows drops the request by itself when this thread exits.
fn stay_awake(display: bool) -> io::Result<()> {
    let mut flags = ES_CONTINUOUS | ES_SYSTEM_REQUIRED;
    if display {
        flags |= ES_DISPLAY_REQUIRED;
    }
    if unsafe { SetThreadExecutionState(flags) } == 0 {
        return Err(io::Error::other(
            "Windows refused the request to stay awake",
        ));
    }
    Ok(())
}

fn run_command(program: &str, args: &[String]) -> io::Result<i32> {
    let extension = Path::new(program)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase);
    let mut command = match extension.as_deref() {
        // Windows cannot start these by itself.
        Some("ps1") => {
            let shell = which::which("pwsh").unwrap_or_else(|_| "powershell".into());
            let mut command = Command::new(shell);
            command.args(["-NoProfile", "-File", program]);
            command
        }
        Some("sh") => {
            let mut command = Command::new(git_bash()?);
            command.arg(program);
            command
        }
        // Like cmd, look in the current directory before the PATH.
        // Command runs batch files through cmd by itself, but does not search the current directory.
        Some("bat" | "cmd") if Path::new(program).is_file() => {
            Command::new(std::path::absolute(program)?)
        }
        _ => {
            // Command only looks for .exe files, which also finds scripts such as npm.cmd.
            let path = which::which(program)
                .map_err(|err| io::Error::other(format!("{program}: {err}")))?;
            Command::new(path)
        }
    };
    // Ctrl+C reaches the command as well. Let it decide what to do, and stay until it exits.
    if unsafe { SetConsoleCtrlHandler(Some(ignore_ctrl_c), 1) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let status = command.args(args).status()?;
    Ok(status.code().unwrap_or(1))
}

/// The bash of the Git for Windows that git on the PATH belongs to.
/// Not bash on the PATH, which can be the WSL launcher, and not usr\bin\bash.exe,
/// which leaves out the Git Bash tools from the PATH.
fn git_bash() -> io::Result<PathBuf> {
    let missing = || io::Error::other("running .sh scripts needs Git for Windows");
    let git = which::which("git").map_err(|_| missing())?;
    // git.exe is in cmd, bin or mingw64\bin under the Git folder.
    git.ancestors()
        .skip(1)
        .take(3)
        .map(|dir| dir.join(r"bin\bash.exe"))
        .find(|bash| bash.is_file())
        .ok_or_else(missing)
}

unsafe extern "system" fn ignore_ctrl_c(event: u32) -> BOOL {
    BOOL::from(matches!(event, CTRL_C_EVENT | CTRL_BREAK_EVENT))
}

fn wait_for_pid(pid: u32) -> io::Result<()> {
    unsafe {
        let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if process.is_null() {
            let err = io::Error::last_os_error();
            return Err(io::Error::other(format!(
                "cannot wait for PID {pid}: {err}"
            )));
        }
        let result = WaitForSingleObject(process, INFINITE);
        let err = io::Error::last_os_error();
        CloseHandle(process);
        if result == WAIT_FAILED {
            return Err(err);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_windows_to_stay_awake() {
        let awake = ES_CONTINUOUS | ES_SYSTEM_REQUIRED;
        for (display, expected) in [(false, awake), (true, awake | ES_DISPLAY_REQUIRED)] {
            stay_awake(display).unwrap();
            // Clears the request and returns what it was.
            let previous = unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
            assert_eq!(previous, expected);
        }
    }
}
