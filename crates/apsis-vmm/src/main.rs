use std::process::ExitCode;

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
use clap::Parser;

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod cli;

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod linux;

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn main() -> ExitCode {
    match linux::run(cli::Cli::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("apsis-vmm: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
fn main() -> ExitCode {
    eprintln!("The First Light VMM requires x86_64 Linux.");
    ExitCode::FAILURE
}
