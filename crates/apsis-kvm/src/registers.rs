//! The Linux x86_64 KVM general and special register ABI.

use crate::{ioctl, KvmError, Vcpu};
use apsis_core::memory::GuestAddress;
use std::ffi::c_ulong;
use std::io;
use std::os::fd::AsRawFd;

const SET_REGS: c_ulong = 0x4090_ae82;
const GET_SREGS: c_ulong = 0x8138_ae83;
const SET_SREGS: c_ulong = 0x4138_ae84;

#[derive(Default)]
#[repr(C)]
struct Registers {
    general: [u64; 16],
    rip: u64,
    rflags: u64,
}

#[derive(Default)]
#[repr(C)]
struct Segment {
    base: u64,
    limit: u32,
    selector: u16,
    flags: [u8; 10],
}

#[derive(Default)]
#[repr(C)]
struct DescriptorTable {
    base: u64,
    limit: u16,
    padding: [u16; 3],
}

#[derive(Default)]
#[repr(C)]
struct SpecialRegisters {
    cs: Segment,
    other_segments: [Segment; 7],
    tables: [DescriptorTable; 2],
    control: [u64; 7],
    interrupt_bitmap: [u64; 4],
}

const _: () = assert!(std::mem::size_of::<Registers>() == 144);
const _: () = assert!(std::mem::size_of::<SpecialRegisters>() == 312);

impl Vcpu<'_> {
    /// Set up a fresh reset-state vCPU for the flat, 16-bit tiny fixture.
    #[allow(unsafe_code)]
    pub fn configure_real_mode(&mut self, entry: GuestAddress) -> Result<(), KvmError> {
        let ip =
            u16::try_from(entry.get()).map_err(|_| KvmError::InvalidEntryPoint(entry.get()))?;
        let fd = self.fd.as_raw_fd();
        let mut special = SpecialRegisters::default();
        // SAFETY: This buffer matches kvm_sregs. KVM writes it synchronously
        // and does not retain it. This vCPU is exclusively borrowed.
        if unsafe { ioctl(fd, GET_SREGS, &raw mut special) } < 0 {
            return Err(KvmError::Ioctl("KVM_GET_SREGS", io::Error::last_os_error()));
        }
        special.cs.base = 0;
        special.cs.selector = 0;
        // SAFETY: Same layout and synchronous copying as KVM_GET_SREGS.
        if unsafe { ioctl(fd, SET_SREGS, &raw const special) } < 0 {
            return Err(KvmError::Ioctl("KVM_SET_SREGS", io::Error::last_os_error()));
        }
        let registers = Registers {
            rip: u64::from(ip),
            rflags: 2,
            ..Registers::default()
        };
        // SAFETY: Registers matches kvm_regs. KVM reads it synchronously.
        if unsafe { ioctl(fd, SET_REGS, &raw const registers) } < 0 {
            return Err(KvmError::Ioctl("KVM_SET_REGS", io::Error::last_os_error()));
        }
        Ok(())
    }
}
