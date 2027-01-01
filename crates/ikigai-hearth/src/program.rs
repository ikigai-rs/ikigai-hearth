//! The program of a native build.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use ikigai_hearth::declare::{self, Declared, Homes};
use ikigai_hearth::host::Host;

const USAGE: &str = "\
A personal ikigai host: one place for what you have and who may ask for it.

Usage: ikigai-hearth [--config-home <dir>] [--data-home <dir>] <command>

Commands:
  serve    Answer every declared caller until it is stopped.
  check    Report everything wrong with the declarations. Changes nothing.

Options:
  --config-home <dir>  The directory that holds hearth/source and hearth/caller.
                       Left out, it is the config home every ikigai host uses.
  --data-home <dir>    The directory that holds the sockets, in hearth/caller.
                       Left out, it is the data home every ikigai host uses.
  --help               Show this.
  --version            Show the version.
";

pub(crate) fn main() -> ExitCode {
    match run(std::env::args_os().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Stop::Usage(problem)) => {
            eprintln!("{problem} Run ikigai-hearth --help to see how it is used.");
            ExitCode::from(2)
        }
        Err(Stop::Failed(problem)) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
        Err(Stop::Told) => ExitCode::FAILURE,
    }
}

enum Stop {
    /// The command line is wrong.
    Usage(String),
    /// The command failed, and this says why.
    Failed(String),
    /// The command failed, and what it printed says why.
    Told,
}

enum Asked {
    Serve,
    Check,
}

fn run(words: Vec<OsString>) -> Result<(), Stop> {
    let mut homes = [("--config-home", None), ("--data-home", None)];
    let mut asked = None;
    let mut words = words.into_iter();
    while let Some(word) = words.next() {
        let shown = word.to_string_lossy();
        if let Some((flag, home)) = homes.iter_mut().find(|(flag, _)| *flag == shown) {
            let given = words.next().filter(|given| !given.is_empty());
            let given = given.ok_or_else(|| Stop::Usage(format!("{flag} needs a directory.")))?;
            if home.replace(given).is_some() {
                return Err(Stop::Usage(format!("{flag} was given twice.")));
            }
            continue;
        }
        let command = match &*shown {
            "serve" => Asked::Serve,
            "check" => Asked::Check,
            "--help" | "-h" => {
                print!("{USAGE}");
                return Ok(());
            }
            "--version" => {
                println!("ikigai-hearth {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            other => {
                let other = other.escape_debug();
                return Err(Stop::Usage(format!(
                    "`{other}` is not a command or an option."
                )));
            }
        };
        if asked.replace(command).is_some() {
            return Err(Stop::Usage("Give one command.".to_string()));
        }
    }
    let asked = asked.ok_or_else(|| Stop::Usage("Give a command: serve or check.".to_string()))?;
    let [(_, config), (_, data)] = homes;
    let homes = Homes {
        config: home("--config-home", config, ikigai_core::config::config_home())?,
        data: home("--data-home", data, ikigai_core::config::data_home())?,
        user: user_home(),
    };
    match asked {
        Asked::Check => check(&homes),
        Asked::Serve => serve(&homes),
    }
}

fn user_home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// A home from its flag, or the one every ikigai host uses. Absolute, so that what is printed
/// can be used from anywhere.
fn home(flag: &str, given: Option<OsString>, usual: Option<PathBuf>) -> Result<PathBuf, Stop> {
    let Some(given) = given else {
        return usual
            .ok_or_else(|| Stop::Usage(format!("Your home directory is not known; give {flag}.")));
    };
    let failed = |why: String| Stop::Usage(format!("{flag}: {why}."));
    let expanded = match given.to_str() {
        Some(text) => ikigai_resolve::expand_home(text, user_home().as_deref()).map_err(failed)?,
        None => PathBuf::from(given),
    };
    std::path::absolute(&expanded).map_err(|e| failed(e.to_string()))
}

fn check(homes: &Homes) -> Result<(), Stop> {
    let place = homes.declarations();
    let place = place.to_string_lossy();
    let place = place.escape_debug();
    match declare::read(homes) {
        Ok(declared) => {
            println!("{place}: {}. Nothing to fix.", tally(&declared));
            Ok(())
        }
        Err(problems) => {
            println!("{place}: {} to fix.", count(problems.len(), "problem"));
            for problem in problems {
                println!("{problem}");
            }
            println!(
                "A running ikigai-hearth keeps answering with the declarations it last read \
                 without a problem, until these are fixed."
            );
            Err(Stop::Told)
        }
    }
}

fn serve(homes: &Homes) -> Result<(), Stop> {
    let declared = declare::read(homes).map_err(|problems| Stop::Failed(problems.join("\n")))?;
    let host = Host::new(&declared).map_err(Stop::Failed)?;
    let doors = host.open(homes).map_err(Stop::Failed)?;
    eprintln!("ikigai-hearth {}", env!("CARGO_PKG_VERSION"));
    for door in doors.iter() {
        let sources = match door.source.is_empty() {
            true => "no source".to_string(),
            false => door.source.join(", "),
        };
        let socket = door.socket.to_string_lossy();
        eprintln!(
            "{} reaches {sources} at {}",
            door.caller,
            socket.escape_debug()
        );
    }
    eprintln!("Ready: {}.", tally(&declared));
    host.watch(homes.clone(), Duration::from_secs(1), |said| {
        eprintln!("{said}")
    });
    Err(Stop::Failed(doors.serve()))
}

fn tally(declared: &Declared) -> String {
    format!(
        "{} and {}",
        count(declared.sources.len(), "source"),
        count(declared.callers.len(), "caller")
    )
}

fn count(n: usize, thing: &str) -> String {
    let s = if n == 1 { "" } else { "s" };
    format!("{n} {thing}{s}")
}
