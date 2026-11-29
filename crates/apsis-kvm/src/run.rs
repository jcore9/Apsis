//! Own the shared x86_64 kvm_run mapping and decode one synchronous exit.

use crate::{scalar_ioctl, Kvm, KvmError, Vcpu};
use apsis_core::memory::GuestAddress;
use std::ffi::{c_int, c_long, c_ulong, c_void};
use std::io;
use std::os::fd::AsRawFd;
use std::ptr::{self, NonNull};

const GET_VCPU_MMAP_SIZE: c_ulong = 0xae04;
const RUN: c_ulong = 0xae80;
const PROT_READ_WRITE: c_int = 3;
const MAP_SHARED: c_int = 1;

const EXIT_REASON_OFFSET: usize = 8;
const IO_EXIT_OFFSET: usize = 32;
const IO_EXIT_LEN: usize = 16;
const EXIT_HEADER_LEN: usize = IO_EXIT_OFFSET + IO_EXIT_LEN;
const EXIT_IO: u32 = 2;
const EXIT_HLT: u32 = 5;

#[allow(unsafe_code)]
unsafe extern "C" {
    fn mmap(
        addr: *mut c_void,
        len: usize,
        prot: c_int,
        flags: c_int,
        fd: c_int,
        offset: c_long,
    ) -> *mut c_void;
    fn munmap(addr: *mut c_void, len: usize) -> c_int;
}

#[derive(Debug, PartialEq, Eq)]
pub enum Exit {
    ByteOut { port: u16, byte: u8 },
    Halt,
    Unsupported(u32),
}

struct RunMapping {
    address: NonNull<u8>,
    len: usize,
}

impl Drop for RunMapping {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        // SAFETY: This is the unique owner of the successful mmap.
        unsafe { munmap(self.address.as_ptr().cast(), self.len) };
    }
}

pub struct RunnableVcpu<'vm> {
    mapping: RunMapping,
    vcpu: Vcpu<'vm>,
}

impl Kvm {
    #[allow(unsafe_code)]
    pub fn prepare_real_mode<'vm>(
        &self,
        mut vcpu: Vcpu<'vm>,
        entry: GuestAddress,
    ) -> Result<RunnableVcpu<'vm>, KvmError> {
        vcpu.configure_real_mode(entry)?;
        let len = scalar_ioctl(&self.fd, GET_VCPU_MMAP_SIZE, 0, "KVM_GET_VCPU_MMAP_SIZE")? as usize;
        if len < EXIT_HEADER_LEN {
            return Err(KvmError::InvalidRunMapping(len));
        }

        // SAFETY: The length comes from KVM and offset 0 maps this vCPU's
        // shared run area. The vCPU remains owned for the entire mapping.
        let address = unsafe {
            mmap(
                ptr::null_mut(),
                len,
                PROT_READ_WRITE,
                MAP_SHARED,
                vcpu.fd.as_raw_fd(),
                0,
            )
        };
        if address as usize == usize::MAX {
            return Err(KvmError::RunMapping(io::Error::last_os_error()));
        }
        let Some(address) = NonNull::new(address.cast()) else {
            // SAFETY: mmap succeeded but a null address cannot form a Rust slice.
            unsafe { munmap(address, len) };
            return Err(KvmError::InvalidRunMapping(len));
        };
        Ok(RunnableVcpu {
            mapping: RunMapping { address, len },
            vcpu,
        })
    }
}

impl RunnableVcpu<'_> {
    #[allow(unsafe_code)]
    pub fn run_once(&mut self) -> Result<Exit, KvmError> {
        scalar_ioctl(&self.vcpu.fd, RUN, 0, "KVM_RUN")?;
        // SAFETY: The mapping starts with kvm_run. KVM has returned and no
        // other thread runs this vCPU. Borrow only the initialized header,
        // rather than treating every mapped page as Rust-owned memory.
        let header =
            unsafe { std::slice::from_raw_parts(self.mapping.address.as_ptr(), EXIT_HEADER_LEN) };
        decode_exit(header, self.mapping.len, |offset| {
            // SAFETY: decode_exit checks that this is outside the header and
            // within the mapping. KVM initialized the one-byte I/O payload.
            unsafe { self.mapping.address.as_ptr().add(offset).read() }
        })
    }
}

fn read<const N: usize>(mapping: &[u8], offset: usize) -> Result<[u8; N], KvmError> {
    mapping
        .get(offset..)
        .and_then(<[u8]>::first_chunk)
        .copied()
        .ok_or(KvmError::MalformedExit("field extends beyond mapping"))
}

fn decode_exit(
    mapping: &[u8],
    mapping_len: usize,
    read_byte: impl FnOnce(usize) -> u8,
) -> Result<Exit, KvmError> {
    match u32::from_le_bytes(read(mapping, EXIT_REASON_OFFSET)?) {
        EXIT_IO => {
            let [direction, width] = read(mapping, IO_EXIT_OFFSET)?;
            let count = u32::from_le_bytes(read(mapping, IO_EXIT_OFFSET + 4)?);
            if direction != 1 || width != 1 || count != 1 {
                return Err(KvmError::MalformedExit("expected one byte of port output"));
            }
            let port = u16::from_le_bytes(read(mapping, IO_EXIT_OFFSET + 2)?);
            let offset = u64::from_le_bytes(read(mapping, IO_EXIT_OFFSET + 8)?) as usize;
            if !(EXIT_HEADER_LEN..mapping_len).contains(&offset) {
                return Err(KvmError::MalformedExit("I/O payload outside data area"));
            }
            Ok(Exit::ByteOut {
                port,
                byte: read_byte(offset),
            })
        }
        EXIT_HLT => Ok(Exit::Halt),
        reason => Ok(Exit::Unsupported(reason)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_io_data_outside_mapping() {
        let mut data = [0; 64];
        data[8..12].copy_from_slice(&EXIT_IO.to_le_bytes());
        data[32..34].copy_from_slice(&[1, 1]);
        data[36..40].copy_from_slice(&1_u32.to_le_bytes());
        data[40..48].copy_from_slice(&64_u64.to_le_bytes());
        assert!(matches!(
            decode_exit(&data, data.len(), |offset| data[offset]),
            Err(KvmError::MalformedExit(_))
        ));
    }

    #[test]
    fn preserves_unknown_exit_reason() {
        let mut data = [0; 12];
        data[8..12].copy_from_slice(&77_u32.to_le_bytes());
        assert_eq!(
            decode_exit(&data, data.len(), |offset| data[offset]).unwrap(),
            Exit::Unsupported(77)
        );
    }
}
