//! Parse the Linux x86 setup header and load its protected-mode payload.

use super::{BootError, KERNEL_ADDRESS};
use crate::memory::{GuestAddress, MemoryRegion};
use std::ops::Range;

pub(super) const SETUP_HEADER_OFFSET: usize = 0x1f1;
const MIN_HEADER_END: usize = 0x264;
const MAX_HEADER_END: usize = 0x290;
const SECTOR_BYTES: usize = 512;
const MIN_PROTOCOL: u16 = 0x020c;
const LOADED_HIGH: u8 = 1;
const XLF_KERNEL_64: u16 = 1;

pub struct KernelImage<'a> {
    setup_header: &'a [u8],
    payload: &'a [u8],
    init_size: usize,
    initrd_addr_max: u32,
    cmdline_size: u32,
}

impl<'a> KernelImage<'a> {
    pub fn parse(image: &'a [u8]) -> Result<Self, BootError> {
        let header = image
            .get(..MIN_HEADER_END)
            .ok_or(BootError::TruncatedKernel)?;
        if header[0x1fe..0x200] != [0x55, 0xaa] || &header[0x202..0x206] != b"HdrS" {
            return Err(BootError::IncompatibleKernel("missing setup signatures"));
        }

        let protocol = u16::from_le_bytes(field(header, 0x206));
        if protocol < MIN_PROTOCOL || header[0x200] != 0xeb {
            return Err(BootError::IncompatibleKernel(
                "requires x86 boot protocol 2.12 or newer",
            ));
        }
        let header_end = 0x202 + usize::from(header[0x201]);
        if !(MIN_HEADER_END..=MAX_HEADER_END).contains(&header_end) {
            return Err(BootError::IncompatibleKernel("invalid setup header length"));
        }
        let setup_header = image
            .get(SETUP_HEADER_OFFSET..header_end)
            .ok_or(BootError::TruncatedKernel)?;

        let extended_flags = u16::from_le_bytes(field(header, 0x236));
        if header[0x211] & LOADED_HIGH == 0
            || extended_flags & XLF_KERNEL_64 == 0
            || header[0x234] == 0
        {
            return Err(BootError::IncompatibleKernel(
                "requires a relocatable x86-64 bzImage",
            ));
        }

        let alignment = u64::from(u32::from_le_bytes(field(header, 0x230)));
        let preferred_address = u64::from_le_bytes(field(header, 0x258));
        if !alignment.is_power_of_two()
            || !KERNEL_ADDRESS.get().is_multiple_of(alignment)
            || preferred_address > KERNEL_ADDRESS.get()
        {
            return Err(BootError::IncompatibleKernel("cannot load at 16 MiB"));
        }

        let setup_sectors = match header[SETUP_HEADER_OFFSET] {
            0 => 4,
            count => usize::from(count),
        };
        let payload_start = (setup_sectors + 1) * SECTOR_BYTES;
        let payload_size = usize::try_from(u32::from_le_bytes(field(header, 0x1f4)))
            .ok()
            .and_then(|paragraphs| paragraphs.checked_mul(16))
            .ok_or(BootError::InvalidKernelSize)?;
        let init_size = usize::try_from(u32::from_le_bytes(field(header, 0x260)))
            .map_err(|_| BootError::InvalidKernelSize)?;
        if payload_start < header_end || payload_size == 0 || init_size < payload_size {
            return Err(BootError::InvalidKernelSize);
        }
        let payload_end = payload_start
            .checked_add(payload_size)
            .ok_or(BootError::InvalidKernelSize)?;
        let payload = image
            .get(payload_start..payload_end)
            .ok_or(BootError::TruncatedKernel)?;

        Ok(Self {
            setup_header,
            payload,
            init_size,
            initrd_addr_max: u32::from_le_bytes(field(header, 0x22c)),
            cmdline_size: u32::from_le_bytes(field(header, 0x238)),
        })
    }

    pub fn initialization_range(&self) -> Range<u64> {
        let start = KERNEL_ADDRESS.get();
        start..start + self.init_size as u64
    }

    pub fn setup_header(&self) -> &[u8] {
        self.setup_header
    }

    pub fn initrd_addr_max(&self) -> u32 {
        self.initrd_addr_max
    }

    pub fn cmdline_size(&self) -> u32 {
        self.cmdline_size
    }

    pub fn load(&self, ram: &mut MemoryRegion) -> Result<GuestAddress, BootError> {
        ram.read(KERNEL_ADDRESS, self.init_size)?;
        ram.write(KERNEL_ADDRESS, self.payload)?;
        Ok(KERNEL_ADDRESS)
    }
}

// parse checks that header includes the largest field before reading any.
fn field<const N: usize>(header: &[u8], offset: usize) -> [u8; N] {
    header[offset..offset + N]
        .try_into()
        .expect("fixed setup header field")
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::vm::MemorySize;

    pub(in crate::linux_boot) fn sample_image() -> Vec<u8> {
        let mut image = vec![0; 1024 + 16];
        image[0x1f1] = 1;
        image[0x1f4..0x1f8].copy_from_slice(&1_u32.to_le_bytes());
        image[0x1fe..0x200].copy_from_slice(&[0x55, 0xaa]);
        image[0x200..0x206].copy_from_slice(b"\xeb\x62HdrS");
        image[0x206..0x208].copy_from_slice(&MIN_PROTOCOL.to_le_bytes());
        image[0x211] = LOADED_HIGH;
        image[0x22c..0x230].copy_from_slice(&0x7fff_ffff_u32.to_le_bytes());
        image[0x230..0x234].copy_from_slice(&0x20_0000_u32.to_le_bytes());
        image[0x234] = 1;
        image[0x236..0x238].copy_from_slice(&XLF_KERNEL_64.to_le_bytes());
        image[0x238..0x23c].copy_from_slice(&2047_u32.to_le_bytes());
        image[0x258..0x260].copy_from_slice(&KERNEL_ADDRESS.get().to_le_bytes());
        image[0x260..0x264].copy_from_slice(&8192_u32.to_le_bytes());
        image[1024..].fill(0xa5);
        image
    }

    #[test]
    fn copies_the_protected_image_and_checks_full_initialization_span() {
        let image = sample_image();
        let kernel = KernelImage::parse(&image).unwrap();
        let size = MemorySize::from_bytes(8192).unwrap();
        let mut ram = MemoryRegion::new(KERNEL_ADDRESS, size).unwrap();
        assert_eq!(kernel.load(&mut ram).unwrap(), KERNEL_ADDRESS);
        assert_eq!(ram.read(KERNEL_ADDRESS, 16).unwrap(), &[0xa5; 16]);
        let mut too_small =
            MemoryRegion::new(KERNEL_ADDRESS, MemorySize::from_bytes(4096).unwrap()).unwrap();
        assert!(matches!(
            kernel.load(&mut too_small),
            Err(BootError::GuestMemory(_))
        ));
        assert_eq!(too_small.read(KERNEL_ADDRESS, 16).unwrap(), &[0; 16]);
    }

    #[test]
    fn rejects_truncated_and_incompatible_images() {
        let mut image = sample_image();
        assert!(matches!(
            KernelImage::parse(&image[..200]),
            Err(BootError::TruncatedKernel)
        ));
        assert!(matches!(
            KernelImage::parse(&image[..image.len() - 1]),
            Err(BootError::TruncatedKernel)
        ));
        image[0x236] = 0;
        assert!(matches!(
            KernelImage::parse(&image),
            Err(BootError::IncompatibleKernel(_))
        ));
    }
}
