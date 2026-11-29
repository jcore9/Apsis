//! Dawn's firmware-free x86 Linux boot artifacts.

mod kernel;

pub use kernel::KernelImage;

use crate::memory::{GuestAddress, MemoryError};
use std::fmt;

pub const KERNEL_ADDRESS: GuestAddress = GuestAddress::new(0x0100_0000);

#[derive(Debug)]
pub enum BootError {
    TruncatedKernel,
    IncompatibleKernel(&'static str),
    InvalidKernelSize,
    GuestMemory(MemoryError),
}

impl fmt::Display for BootError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedKernel => f.write_str("truncated Linux bzImage"),
            Self::IncompatibleKernel(reason) => write!(f, "incompatible Linux bzImage: {reason}"),
            Self::InvalidKernelSize => {
                f.write_str("invalid Linux kernel payload or initialization size")
            }
            Self::GuestMemory(error) => {
                write!(f, "Linux boot artifact does not fit in guest RAM: {error}")
            }
        }
    }
}

impl std::error::Error for BootError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::GuestMemory(error) => Some(error),
            _ => None,
        }
    }
}

impl From<MemoryError> for BootError {
    fn from(error: MemoryError) -> Self {
        Self::GuestMemory(error)
    }
}
