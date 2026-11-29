//! Linux KVM device-access preflight.

use std::process::ExitCode;

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn main() -> ExitCode {
    use apsis_core::DeviceAccessError;
    use std::fs::OpenOptions;

    match OpenOptions::new().read(true).write(true).open("/dev/kvm") {
        Ok(_) => {
            println!("/dev/kvm opened for read/write. No KVM ioctls or guests were run.");
            ExitCode::SUCCESS
        }
        Err(error) => {
            let failure = DeviceAccessError::from(error.kind());
            eprintln!("/dev/kvm: {failure} ({error})");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
fn main() -> ExitCode {
    eprintln!("The KVM device preflight requires x86_64 Linux.");
    ExitCode::FAILURE
}
