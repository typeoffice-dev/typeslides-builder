//! `sg`: the earlier name of the `typeslides` command, answered for one release. It says the new
//! name on standard error and runs `typeslides` with the same arguments, the same standard input
//! and output, and returns its exit status.

use std::env;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    eprintln!("sg is now typeslides: run `typeslides` instead (sg answers for one release)");
    match Command::new(typeslides())
        .args(env::args_os().skip(1))
        .status()
    {
        Ok(status) => ExitCode::from(
            status
                .code()
                .and_then(|c| u8::try_from(c).ok())
                .unwrap_or(1),
        ),
        Err(why) => {
            eprintln!("sg: typeslides could not be run: {why}");
            ExitCode::from(127)
        }
    }
}

/// The `typeslides` installed beside this program, or the one on the search path.
fn typeslides() -> PathBuf {
    let name = format!("typeslides{}", env::consts::EXE_SUFFIX);
    env::current_exe()
        .ok()
        .map(|exe| exe.with_file_name(&name))
        .filter(|beside| beside.is_file())
        .unwrap_or_else(|| PathBuf::from(name))
}
