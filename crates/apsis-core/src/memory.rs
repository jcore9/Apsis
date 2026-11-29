//! Checked guest physical access to one page-aligned RAM region.

use crate::vm::MemorySize;
use std::collections::TryReserveError;
use std::{fmt, ops::Range};

pub const X86_PAGE_BYTES: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct GuestAddress(u64);

impl GuestAddress {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug)]
pub enum MemoryError {
    UnalignedBase,
    UnalignedSize,
    AddressOverflow,
    HostSizeOverflow,
    AllocationFailed(TryReserveError),
    EmptyAccess,
    OutOfBounds,
}

impl fmt::Display for MemoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnalignedBase => f.write_str("guest RAM base must be page-aligned"),
            Self::UnalignedSize => {
                f.write_str("guest RAM size must be a multiple of the page size")
            }
            Self::AddressOverflow => f.write_str("guest address range overflows"),
            Self::HostSizeOverflow => f.write_str("guest RAM exceeds host allocation limits"),
            Self::AllocationFailed(error) => write!(f, "could not allocate guest RAM: {error}"),
            Self::EmptyAccess => f.write_str("guest memory access must contain at least one byte"),
            Self::OutOfBounds => f.write_str("guest memory access crosses a RAM region boundary"),
        }
    }
}

impl std::error::Error for MemoryError {}

pub struct MemoryRegion {
    base: GuestAddress,
    storage: Vec<u8>,
    ram: Range<usize>,
}

impl MemoryRegion {
    pub fn new(base: GuestAddress, size: MemorySize) -> Result<Self, MemoryError> {
        let page_bytes = X86_PAGE_BYTES as u64;
        if !base.get().is_multiple_of(page_bytes) {
            return Err(MemoryError::UnalignedBase);
        }
        if !size.bytes().is_multiple_of(page_bytes) {
            return Err(MemoryError::UnalignedSize);
        }
        base.get()
            .checked_add(size.bytes())
            .ok_or(MemoryError::AddressOverflow)?;

        let len = usize::try_from(size.bytes()).map_err(|_| MemoryError::HostSizeOverflow)?;
        let capacity = len
            .checked_add(X86_PAGE_BYTES - 1)
            .filter(|&capacity| capacity <= isize::MAX as usize)
            .ok_or(MemoryError::HostSizeOverflow)?;
        let mut storage = Vec::new();
        storage
            .try_reserve_exact(capacity)
            .map_err(MemoryError::AllocationFailed)?;
        storage.resize(capacity, 0);
        // Reserve one page minus one byte of slack so a page-aligned slice fits
        // regardless of the allocator's alignment. The buffer never resizes.
        let start = storage.as_ptr().align_offset(X86_PAGE_BYTES);
        let ram = start..start + len;
        Ok(Self { base, storage, ram })
    }

    pub fn base(&self) -> GuestAddress {
        self.base
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.storage[self.ram.clone()]
    }

    /// Returns the stable, page-aligned host address of this region.
    ///
    /// A caller handing this pointer to another execution context must keep
    /// the region alive and prevent concurrent Rust accesses to its bytes.
    pub fn as_mut_ptr(&mut self) -> *mut u8 {
        self.storage.as_mut_ptr().wrapping_add(self.ram.start)
    }

    pub fn read(&self, start: GuestAddress, len: usize) -> Result<&[u8], MemoryError> {
        let range = self.checked_range(start, len)?;
        Ok(&self.storage[range])
    }

    pub fn write(&mut self, start: GuestAddress, bytes: &[u8]) -> Result<(), MemoryError> {
        let range = self.checked_range(start, bytes.len())?;
        self.storage[range].copy_from_slice(bytes);
        Ok(())
    }

    fn checked_range(&self, start: GuestAddress, len: usize) -> Result<Range<usize>, MemoryError> {
        if len == 0 {
            return Err(MemoryError::EmptyAccess);
        }
        let guest_len = u64::try_from(len).map_err(|_| MemoryError::AddressOverflow)?;
        start
            .get()
            .checked_add(guest_len)
            .ok_or(MemoryError::AddressOverflow)?;
        let offset = start
            .get()
            .checked_sub(self.base.get())
            .and_then(|value| usize::try_from(value).ok())
            .ok_or(MemoryError::OutOfBounds)?;
        let end = offset
            .checked_add(len)
            .filter(|&end| end <= self.ram.len())
            .ok_or(MemoryError::OutOfBounds)?;
        Ok(self.ram.start + offset..self.ram.start + end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> MemorySize {
        MemorySize::from_bytes(X86_PAGE_BYTES as u64).unwrap()
    }

    #[test]
    fn zeroes_ram_and_keeps_host_and_guest_addresses_aligned() {
        let base = GuestAddress::new(0x2000);
        let ram = MemoryRegion::new(base, page()).unwrap();
        assert_eq!(ram.base(), base);
        assert_eq!(ram.as_bytes().as_ptr().align_offset(X86_PAGE_BYTES), 0);
        assert_eq!(ram.as_bytes(), &[0; X86_PAGE_BYTES]);
    }

    #[test]
    fn accepts_the_last_byte_and_rejects_cross_region_access() {
        let mut ram = MemoryRegion::new(GuestAddress::new(0x2000), page()).unwrap();
        let last = GuestAddress::new(0x2fff);
        ram.write(last, &[7]).unwrap();
        assert!(matches!(
            ram.write(last, &[1, 2]),
            Err(MemoryError::OutOfBounds)
        ));
        assert_eq!(ram.read(last, 1).unwrap(), &[7]);
        assert!(matches!(
            ram.read(GuestAddress::new(0x3000), 1),
            Err(MemoryError::OutOfBounds)
        ));
        assert!(matches!(
            ram.read(GuestAddress::new(0x1fff), 2),
            Err(MemoryError::OutOfBounds)
        ));
    }

    #[test]
    fn rejects_overflow_empty_operations_and_bad_alignment() {
        let base = GuestAddress::new(0);
        let ram = MemoryRegion::new(base, page()).unwrap();
        assert!(matches!(ram.read(base, 0), Err(MemoryError::EmptyAccess)));
        assert!(matches!(
            ram.read(GuestAddress::new(u64::MAX), 1),
            Err(MemoryError::AddressOverflow)
        ));
        assert!(matches!(
            MemoryRegion::new(GuestAddress::new(u64::MAX - 4095), page()),
            Err(MemoryError::AddressOverflow)
        ));
        assert!(matches!(
            MemoryRegion::new(GuestAddress::new(1), page()),
            Err(MemoryError::UnalignedBase)
        ));
        assert!(matches!(
            MemoryRegion::new(base, MemorySize::from_bytes(1).unwrap()),
            Err(MemoryError::UnalignedSize)
        ));
    }
}
