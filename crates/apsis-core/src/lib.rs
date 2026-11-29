//! Host-independent diagnostic and VM configuration types shared by Apsis tools.

pub mod linux_boot;
pub mod marker;
pub mod memory;
pub mod payload;
pub mod vm;
use std::{fmt, io};

/// The stage at which opening a hardware device failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceAccessError {
    Missing,
    PermissionDenied,
    Other(io::ErrorKind),
}

impl From<io::ErrorKind> for DeviceAccessError {
    fn from(kind: io::ErrorKind) -> Self {
        match kind {
            io::ErrorKind::NotFound => Self::Missing,
            io::ErrorKind::PermissionDenied => Self::PermissionDenied,
            other => Self::Other(other),
        }
    }
}

impl fmt::Display for DeviceAccessError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => formatter.write_str("device is missing"),
            Self::PermissionDenied => formatter.write_str("device access denied"),
            Self::Other(kind) => write!(formatter, "{kind}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_device_open_errors() {
        assert_eq!(
            DeviceAccessError::from(io::ErrorKind::NotFound),
            DeviceAccessError::Missing
        );
        assert_eq!(
            DeviceAccessError::from(io::ErrorKind::PermissionDenied),
            DeviceAccessError::PermissionDenied
        );
        assert_eq!(
            DeviceAccessError::from(io::ErrorKind::InvalidInput),
            DeviceAccessError::Other(io::ErrorKind::InvalidInput)
        );
    }
}
