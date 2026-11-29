//! Load the First Light flat binary and describe its guest-visible marker.

use crate::memory::{GuestAddress, MemoryError, MemoryRegion};
use std::fmt;

pub const TINY_ENTRY: GuestAddress = GuestAddress::new(0x1000);
pub const TINY_MARKER_PORT: u16 = 0x3f8;
pub const TINY_MARKER_BYTE: u8 = b'A';

// The initial real-mode segment has base zero and a 16-bit instruction pointer.
const TINY_SEGMENT_BYTES: usize = 1 << 16;
pub const TINY_PAYLOAD_MAX: usize = TINY_SEGMENT_BYTES - TINY_ENTRY.get() as usize;

#[derive(Debug)]
pub enum PayloadError {
    ExceedsCodeSegment,
    Memory(MemoryError),
}

impl fmt::Display for PayloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ExceedsCodeSegment => {
                f.write_str("tiny guest exceeds its real-mode code segment")
            }
            Self::Memory(error) => write!(f, "load tiny guest: {error}"),
        }
    }
}

impl std::error::Error for PayloadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::ExceedsCodeSegment => None,
            Self::Memory(error) => Some(error),
        }
    }
}

pub fn load_tiny_guest(
    memory: &mut MemoryRegion,
    bytes: &[u8],
) -> Result<GuestAddress, PayloadError> {
    if bytes.len() > TINY_PAYLOAD_MAX {
        return Err(PayloadError::ExceedsCodeSegment);
    }
    memory
        .write(TINY_ENTRY, bytes)
        .map_err(PayloadError::Memory)?;
    Ok(TINY_ENTRY)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::MemorySize;

    #[test]
    fn copies_fixture_bytes_at_the_entry_point() {
        // The checked-in tiny.S assembles to these seven bytes.
        let payload = [0xba, 0xf8, 0x03, 0xb0, b'A', 0xee, 0xf4];
        let size = MemorySize::from_bytes(8192).unwrap();
        let mut memory = MemoryRegion::new(GuestAddress::new(0), size).unwrap();

        let entry = load_tiny_guest(&mut memory, &payload).unwrap();
        assert_eq!(entry, TINY_ENTRY);
        assert_eq!(memory.read(entry, payload.len()).unwrap(), payload);
        assert_eq!(
            memory.read(GuestAddress::new(entry.get() - 1), 1).unwrap(),
            &[0]
        );
    }

    #[test]
    fn rejects_empty_unmapped_and_segment_crossing_payloads() {
        let page = MemorySize::from_bytes(4096).unwrap();
        let mut memory = MemoryRegion::new(GuestAddress::new(0), page).unwrap();
        assert!(matches!(
            load_tiny_guest(&mut memory, &[]),
            Err(PayloadError::Memory(MemoryError::EmptyAccess))
        ));
        assert!(matches!(
            load_tiny_guest(&mut memory, &[1]),
            Err(PayloadError::Memory(MemoryError::OutOfBounds))
        ));

        let segment = MemorySize::from_bytes(TINY_SEGMENT_BYTES as u64).unwrap();
        let mut memory = MemoryRegion::new(GuestAddress::new(0), segment).unwrap();
        let oversized = vec![0; TINY_SEGMENT_BYTES - TINY_ENTRY.get() as usize + 1];
        assert!(matches!(
            load_tiny_guest(&mut memory, &oversized),
            Err(PayloadError::ExceedsCodeSegment)
        ));
    }
}
