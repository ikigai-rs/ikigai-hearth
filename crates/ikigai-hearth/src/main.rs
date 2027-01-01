//! `ikigai-hearth`: the host, as a program. What it says goes to standard error, except the
//! answer of `check`, which is what a person asked for.
#![forbid(unsafe_code)]

#[cfg(unix)]
mod program;

#[cfg(unix)]
fn main() -> std::process::ExitCode {
    program::main()
}

/// A WebAssembly build is the rules for a host in a page or a WASI runtime, which starts it; it
/// has no program of its own yet.
#[cfg(not(unix))]
fn main() -> std::process::ExitCode {
    eprintln!(
        "ikigai-hearth: the {} build has no doors yet, so there is nothing to serve; run a native \
         build.",
        ikigai_hearth::Build::THIS.word()
    );
    std::process::ExitCode::FAILURE
}
