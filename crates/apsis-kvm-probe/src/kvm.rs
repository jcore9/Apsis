//! Scalar ioctls from Linux's x86_64 KVM UAPI.

use apsis_core::DeviceAccessError;
use std::ffi::{c_int, c_ulong};
use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

const API_VERSION: c_int = 12;
const GET_API_VERSION: c_ulong = 0xae00;
const CREATE_VM: c_ulong = 0xae01;
const CHECK_EXTENSION: c_ulong = 0xae03;
const CREATE_VCPU: c_ulong = 0xae41;
const USER_MEMORY: c_ulong = 3;

#[derive(Debug)]
pub enum ProbeError {
    Open(DeviceAccessError, io::Error),
    Ioctl(&'static str, io::Error),
    UnsupportedApi(c_int),
    MissingUserMemory,
}

impl std::fmt::Display for ProbeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Open(kind, source) => write!(f, "/dev/kvm: {kind} ({source})"),
            Self::Ioctl(operation, source) => write!(f, "{operation}: {source}"),
            Self::UnsupportedApi(version) => {
                write!(
                    f,
                    "KVM API version {version} is unsupported (expected {API_VERSION})"
                )
            }
            Self::MissingUserMemory => f.write_str("KVM_CAP_USER_MEMORY is unavailable"),
        }
    }
}

pub struct Capabilities {
    pub api_version: c_int,
    pub user_memory: c_int,
}

#[allow(unsafe_code)]
unsafe extern "C" {
    fn ioctl(fd: c_int, request: c_ulong, ...) -> c_int;
}

#[allow(unsafe_code)]
fn scalar_ioctl(
    fd: &impl AsRawFd,
    request: c_ulong,
    argument: c_ulong,
    operation: &'static str,
) -> Result<c_int, ProbeError> {
    // SAFETY: All callers supply x86_64 KVM requests that take either no
    // argument or an integer by value. The borrowed owner keeps fd open.
    let result = unsafe { ioctl(fd.as_raw_fd(), request, argument) };
    if result < 0 {
        return Err(ProbeError::Ioctl(operation, io::Error::last_os_error()));
    }
    Ok(result)
}

#[allow(unsafe_code)]
fn create_fd(
    parent: &impl AsRawFd,
    request: c_ulong,
    operation: &'static str,
) -> Result<OwnedFd, ProbeError> {
    let fd = scalar_ioctl(parent, request, 0, operation)?;
    // SAFETY: Both callers use creation ioctls whose successful return value
    // is a newly owned file descriptor. No other object owns this fd.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

pub fn probe(path: &std::path::Path) -> Result<Capabilities, ProbeError> {
    let kvm: File = OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .map_err(|error| ProbeError::Open(error.kind().into(), error))?;
    let version = scalar_ioctl(&kvm, GET_API_VERSION, 0, "KVM_GET_API_VERSION")?;
    if version != API_VERSION {
        return Err(ProbeError::UnsupportedApi(version));
    }

    let user_memory = scalar_ioctl(&kvm, CHECK_EXTENSION, USER_MEMORY, "KVM_CHECK_EXTENSION")?;
    if user_memory == 0 {
        return Err(ProbeError::MissingUserMemory);
    }

    let vm = create_fd(&kvm, CREATE_VM, "KVM_CREATE_VM")?;
    let _vcpu = create_fd(&vm, CREATE_VCPU, "KVM_CREATE_VCPU")?;
    Ok(Capabilities {
        api_version: version,
        user_memory,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn reports_ioctl_failure_for_non_kvm_device() {
        assert!(matches!(
            probe(Path::new("/dev/null")),
            Err(ProbeError::Ioctl("KVM_GET_API_VERSION", _))
        ));
    }
}
