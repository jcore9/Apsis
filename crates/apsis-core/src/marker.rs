//! The single-byte port contract for the First Light fixture.

use crate::payload::{TINY_MARKER_BYTE, TINY_MARKER_PORT};
use std::fmt;

#[derive(Debug, Default)]
pub struct TinyMarker {
    received: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum MarkerError {
    UnknownPort(u16),
    UnexpectedByte(u8),
    Duplicate,
    Missing,
}

impl fmt::Display for MarkerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownPort(port) => write!(f, "unsupported guest I/O port {port:#x}"),
            Self::UnexpectedByte(byte) => write!(f, "unexpected COM1 marker byte {byte:#04x}"),
            Self::Duplicate => f.write_str("guest emitted its marker more than once"),
            Self::Missing => f.write_str("guest halted before emitting its marker"),
        }
    }
}

impl std::error::Error for MarkerError {}

impl TinyMarker {
    pub fn record(&mut self, port: u16, byte: u8) -> Result<(), MarkerError> {
        if port != TINY_MARKER_PORT {
            return Err(MarkerError::UnknownPort(port));
        }
        if byte != TINY_MARKER_BYTE {
            return Err(MarkerError::UnexpectedByte(byte));
        }
        if self.received {
            return Err(MarkerError::Duplicate);
        }
        self.received = true;
        Ok(())
    }

    pub fn finish(self) -> Result<u8, MarkerError> {
        self.received
            .then_some(TINY_MARKER_BYTE)
            .ok_or(MarkerError::Missing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_exactly_one_byte_on_com1() {
        let mut marker = TinyMarker::default();
        assert_eq!(
            marker.record(0x3f9, b'A'),
            Err(MarkerError::UnknownPort(0x3f9))
        );
        assert_eq!(
            marker.record(0x3f8, b'B'),
            Err(MarkerError::UnexpectedByte(b'B'))
        );
        marker.record(0x3f8, b'A').unwrap();
        assert_eq!(marker.record(0x3f8, b'A'), Err(MarkerError::Duplicate));
        assert_eq!(marker.finish(), Ok(b'A'));
        assert_eq!(TinyMarker::default().finish(), Err(MarkerError::Missing));
    }
}
