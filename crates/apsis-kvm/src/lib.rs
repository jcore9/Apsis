//! Owned system, VM and vCPU descriptors for the Linux x86_64 KVM backend.

#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

mod memory;
mod registers;
mod run;

use apsis_core::DeviceAccessError;
pub use memory::VmWithMemory;
pub use run::{Exit, RunnableVcpu};
use std::ffi::{c_int, c_ulong};
use std::fs::{File, OpenOptions};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::{io, marker::PhantomData, path::Path};

const API_VERSION: c_int = 12;
const GET_API_VERSION: c_ulong = 0xae00;
const CREATE_VM: c_ulong = 0xae01;
const CHECK_EXTENSION: c_ulong = 0xae03;
const CREATE_VCPU: c_ulong = 0xae41;
const USER_MEMORY: c_ulong = 3;

#[derive(Debug)]
pub enum KvmError {
    Open(DeviceAccessError, io::Error),
    Ioctl(&'static str, io::Error),
    UnsupportedApi(c_int),
    MissingUserMemory,
    InvalidEntryPoint(u64),
    InvalidRunMapping(usize),
    RunMapping(io::Error),
    MalformedExit(&'static str),
}

impl std::fmt::Display for KvmError {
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
            Self::InvalidRunMapping(size) => write!(f, "invalid KVM run mapping size: {size}"),
            Self::RunMapping(error) => write!(f, "map KVM vCPU: {error}"),
            Self::MalformedExit(reason) => write!(f, "invalid KVM exit data: {reason}"),
            Self::InvalidEntryPoint(address) => {
                write!(f, "real-mode entry {address:#x} does not fit in IP")
            }
        }
    }
}

impl std::error::Error for KvmError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Open(_, error) | Self::Ioctl(_, error) | Self::RunMapping(error) => Some(error),
            Self::UnsupportedApi(_)
            | Self::MissingUserMemory
            | Self::InvalidEntryPoint(_)
            | Self::InvalidRunMapping(_)
            | Self::MalformedExit(_) => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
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
) -> Result<c_int, KvmError> {
    // SAFETY: All callers supply x86_64 KVM requests that take either no
    // argument or an integer by value. The borrowed owner keeps fd open.
    let result = unsafe { ioctl(fd.as_raw_fd(), request, argument) };
    if result < 0 {
        return Err(KvmError::Ioctl(operation, io::Error::last_os_error()));
    }
    Ok(result)
}

#[allow(unsafe_code)]
fn create_fd(
    parent: &impl AsRawFd,
    request: c_ulong,
    argument: c_ulong,
    operation: &'static str,
) -> Result<OwnedFd, KvmError> {
    let fd = scalar_ioctl(parent, request, argument, operation)?;
    // SAFETY: Both callers use creation ioctls whose successful return value
    // is a newly owned file descriptor. No other object owns this fd.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

pub struct Kvm {
    fd: File,
    capabilities: Capabilities,
}

impl Kvm {
    pub fn open() -> Result<Self, KvmError> {
        Self::open_device(Path::new("/dev/kvm"))
    }

    fn open_device(path: &Path) -> Result<Self, KvmError> {
        let fd = OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .map_err(|error| KvmError::Open(error.kind().into(), error))?;
        let api_version = scalar_ioctl(&fd, GET_API_VERSION, 0, "KVM_GET_API_VERSION")?;
        if api_version != API_VERSION {
            return Err(KvmError::UnsupportedApi(api_version));
        }

        let user_memory = scalar_ioctl(&fd, CHECK_EXTENSION, USER_MEMORY, "KVM_CHECK_EXTENSION")?;
        if user_memory == 0 {
            return Err(KvmError::MissingUserMemory);
        }

        Ok(Self {
            fd,
            capabilities: Capabilities {
                api_version,
                user_memory,
            },
        })
    }

    pub fn capabilities(&self) -> Capabilities {
        self.capabilities
    }

    pub fn create_vm(&self) -> Result<Vm, KvmError> {
        let fd = create_fd(&self.fd, CREATE_VM, 0, "KVM_CREATE_VM")?;
        Ok(Vm { fd })
    }
}

pub struct Vm {
    fd: OwnedFd,
}

impl Vm {
    pub fn create_vcpu(&self, id: u32) -> Result<Vcpu<'_>, KvmError> {
        let fd = create_fd(&self.fd, CREATE_VCPU, id.into(), "KVM_CREATE_VCPU")?;
        Ok(Vcpu {
            fd,
            _vm: PhantomData,
        })
    }
}

/// A vCPU borrows its VM, so the VM cannot be dropped first.
///
/// ```compile_fail
/// use apsis_kvm::Vm;
///
/// fn invalid(vm: Vm) {
///     let vcpu = vm.create_vcpu(0).unwrap();
///     drop(vm);
///     drop(vcpu);
/// }
/// ```
pub struct Vcpu<'vm> {
    fd: OwnedFd,
    _vm: PhantomData<&'vm Vm>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_ioctl_failure_for_non_kvm_device() {
        assert!(matches!(
            Kvm::open_device(Path::new("/dev/null")),
            Err(KvmError::Ioctl("KVM_GET_API_VERSION", _))
        ));
    }
}
