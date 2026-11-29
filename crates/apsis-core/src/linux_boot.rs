//! Dawn's firmware-free x86 Linux boot artifacts.

mod artifacts;
mod kernel;
mod params;

pub use artifacts::{prepare_linux_boot, PreparedLinux};
pub use kernel::KernelImage;
pub use params::BootParameters;

use crate::memory::{GuestAddress, MemoryError};
use std::fmt;

pub const KERNEL_ADDRESS: GuestAddress = GuestAddress::new(0x0100_0000);
pub const BOOT_PARAMS_ADDRESS: GuestAddress = GuestAddress::new(0x7000);
pub const GDT_ADDRESS: GuestAddress = GuestAddress::new(0x8000);
pub const BOOT_STACK_TOP: GuestAddress = GuestAddress::new(0x2_0000);
pub const COMMAND_LINE_ADDRESS: GuestAddress = GuestAddress::new(0x2_0000);

#[derive(Debug)]
pub enum BootError {
    TruncatedKernel,
    IncompatibleKernel(&'static str),
    InvalidKernelSize,
    InvalidGuestRam,
    InvalidCommandLine,
    CommandLineTooLong,
    InvalidInitramfs,
    InitramfsDoesNotFit,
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
            Self::InvalidGuestRam => {
                f.write_str("Dawn requires 64–256 MiB of RAM starting at GPA zero")
            }
            Self::InvalidCommandLine => f.write_str("Linux command line contains a NUL byte"),
            Self::CommandLineTooLong => {
                f.write_str("Linux command line exceeds the kernel or guest buffer limit")
            }
            Self::InvalidInitramfs => f.write_str("Dawn requires a gzip initramfs"),
            Self::InitramfsDoesNotFit => {
                f.write_str("initramfs overlaps the kernel or exceeds its load limit")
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
