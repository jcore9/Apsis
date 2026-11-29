//! Attach a single RAM region to a fresh KVM VM.

use crate::{ioctl, KvmError, Vcpu, Vm};
use apsis_core::memory::MemoryRegion;
use std::ffi::c_ulong;
use std::io;
use std::os::fd::AsRawFd;

const SET_USER_MEMORY_REGION: c_ulong = 0x4020_ae46;

#[repr(C)]
struct UserspaceMemoryRegion {
    slot: u32,
    flags: u32,
    guest_phys_addr: u64,
    memory_size: u64,
    userspace_addr: u64,
}

pub struct VmWithMemory {
    // Fields drop in declaration order. Close the VM before releasing RAM.
    vm: Vm,
    _memory: MemoryRegion,
}

impl Vm {
    /// Install slot zero and transfer ownership of the backing allocation.
    #[allow(unsafe_code)]
    pub fn register_ram(self, mut memory: MemoryRegion) -> Result<VmWithMemory, KvmError> {
        let region = UserspaceMemoryRegion {
            slot: 0,
            flags: 0,
            guest_phys_addr: memory.base().get(),
            memory_size: memory.as_bytes().len() as u64,
            userspace_addr: memory.as_mut_ptr() as u64,
        };
        // SAFETY: region is the x86_64 KVM UAPI structure for this request.
        // KVM copies it during the ioctl. The VM and its vCPUs cannot outlive
        // the page-aligned backing allocation, which is kept private after
        // registration and released only after the VM descriptor is closed.
        let result = unsafe {
            ioctl(
                self.fd.as_raw_fd(),
                SET_USER_MEMORY_REGION,
                &raw const region,
            )
        };
        if result < 0 {
            let error = io::Error::last_os_error();
            // Close the VM before the allocation on the failure path as well.
            drop(self);
            return Err(KvmError::Ioctl("KVM_SET_USER_MEMORY_REGION", error));
        }
        Ok(VmWithMemory {
            vm: self,
            _memory: memory,
        })
    }
}

impl VmWithMemory {
    pub fn create_vcpu(&self, id: u32) -> Result<Vcpu<'_>, KvmError> {
        self.vm.create_vcpu(id)
    }
}
