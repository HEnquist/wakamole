//! Keeps the machine awake while something is running.

mod platform;

use std::io;
use std::process::exit;
use std::time::Duration;

use clap::Parser;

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

    /// Stay awake for at most this many seconds
    #[arg(short, long, value_name = "SECONDS", conflicts_with = "command")]
    timeout: Option<u64>,

    /// Command to run, with its arguments
    #[arg(trailing_var_arg = true)]
    command: Vec<String>,
}

fn main() {
    let args = Args::parse();
    platform::init();
    let result = run(&args);
    platform::restore();
    match result {
        Ok(code) => exit(code),
        Err(err) => {
            eprintln!("wakamole: {err}");
            exit(1);
        }
    }
}

fn run(args: &Args) -> io::Result<i32> {
    let _awake = platform::stay_awake(args.flameado)?;
    let _hot = if args.hot {
        Some(platform::boost()?)
    } else {
        None
    };
    let timeout = args.timeout.map(Duration::from_secs);
    if let Some((program, rest)) = args.command.split_first() {
        platform::run_command(program, rest, args.hot)
    } else if let Some(pid) = args.wait {
        platform::wait_for_pid(pid, timeout)?;
        Ok(0)
    } else if let Some(timeout) = timeout {
        let seconds = timeout.as_secs();
        let unit = if seconds == 1 { "second" } else { "seconds" };
        println!("Staying awake for {seconds} {unit}, press Ctrl+C to stop.");
        std::thread::sleep(timeout);
        Ok(0)
    } else {
        println!("Staying awake, press Ctrl+C to stop.");
        loop {
            std::thread::park();
        }
    }
}
