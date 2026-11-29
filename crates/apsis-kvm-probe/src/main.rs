//! Linux KVM capability and descriptor-lifecycle preflight.

use std::process::ExitCode;

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod kvm;

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn main() -> ExitCode {
    match kvm::probe(std::path::Path::new("/dev/kvm")) {
        Ok(capabilities) => {
            println!("KVM API version: {}", capabilities.api_version);
            println!("KVM_CAP_USER_MEMORY: {}", capabilities.user_memory);
            println!("Created and closed a VM and one vCPU. No guest instructions were run.");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
fn main() -> ExitCode {
    eprintln!("The KVM capability probe requires x86_64 Linux.");
    ExitCode::FAILURE
}
