//! Validated values for VM configuration, independent of the execution backend.

use std::fmt;
use std::num::{NonZeroU16, NonZeroU64};

const BYTES_PER_MIB: u64 = 1 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VmId(NonZeroU64);

impl VmId {
    pub fn new(value: u64) -> Result<Self, ConfigError> {
        NonZeroU64::new(value)
            .map(Self)
            .ok_or(ConfigError::ZeroVmId)
    }

    pub fn get(self) -> u64 {
        self.0.get()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MemorySize(NonZeroU64);

impl MemorySize {
    pub fn from_bytes(bytes: u64) -> Result<Self, ConfigError> {
        NonZeroU64::new(bytes)
            .map(Self)
            .ok_or(ConfigError::ZeroMemorySize)
    }

    pub fn from_mib(mib: u64) -> Result<Self, ConfigError> {
        let bytes = mib
            .checked_mul(BYTES_PER_MIB)
            .ok_or(ConfigError::MemorySizeOverflow)?;
        Self::from_bytes(bytes)
    }

    pub fn bytes(self) -> u64 {
        self.0.get()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct VcpuCount(NonZeroU16);

impl VcpuCount {
    pub fn new(count: u16) -> Result<Self, ConfigError> {
        NonZeroU16::new(count)
            .map(Self)
            .ok_or(ConfigError::ZeroVcpuCount)
    }

    pub fn get(self) -> u16 {
        self.0.get()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VmConfig {
    pub id: VmId,
    pub memory: MemorySize,
    pub vcpus: VcpuCount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigError {
    ZeroVmId,
    ZeroMemorySize,
    MemorySizeOverflow,
    ZeroVcpuCount,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::ZeroVmId => "VM ID must be nonzero",
            Self::ZeroMemorySize => "guest memory size must be nonzero",
            Self::MemorySizeOverflow => "guest memory size overflows u64 bytes",
            Self::ZeroVcpuCount => "vCPU count must be nonzero",
        })
    }
}

impl std::error::Error for ConfigError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_zero_configuration_values() {
        assert_eq!(VmId::new(0), Err(ConfigError::ZeroVmId));
        assert_eq!(MemorySize::from_bytes(0), Err(ConfigError::ZeroMemorySize));
        assert_eq!(VcpuCount::new(0), Err(ConfigError::ZeroVcpuCount));
    }

    #[test]
    fn checks_mebibyte_conversion_at_the_limit() {
        let max_mib = u64::MAX / BYTES_PER_MIB;
        assert_eq!(
            MemorySize::from_mib(max_mib).unwrap().bytes(),
            max_mib * BYTES_PER_MIB
        );
        assert_eq!(
            MemorySize::from_mib(max_mib + 1),
            Err(ConfigError::MemorySizeOverflow)
        );
    }
}
