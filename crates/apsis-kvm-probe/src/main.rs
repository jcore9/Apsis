//! Linux KVM capability and descriptor-lifecycle preflight.

use std::process::ExitCode;

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn probe() -> Result<apsis_kvm::Capabilities, apsis_kvm::KvmError> {
    let kvm = apsis_kvm::Kvm::open()?;
    let vm = kvm.create_vm()?;
    let _vcpu = vm.create_vcpu(0)?;
    Ok(kvm.capabilities())
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn main() -> ExitCode {
    match probe() {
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
