//! Place a parsed bzImage, zero page, command line and gzip initramfs.

use super::{BootError, BootParameters, KernelImage, BOOT_PARAMS_ADDRESS};
use crate::memory::{GuestAddress, MemoryRegion, X86_PAGE_BYTES};
use std::ops::Range;

#[derive(Debug, PartialEq, Eq)]
pub struct PreparedLinux {
    pub entry: GuestAddress,
    pub boot_params: GuestAddress,
    pub initramfs: Range<u64>,
}

/// Prepare the fixed Dawn boot profile. Check every range before changing RAM.
pub fn prepare_linux_boot(
    ram: &mut MemoryRegion,
    bzimage: &[u8],
    initramfs: &[u8],
    command_line: &str,
) -> Result<PreparedLinux, BootError> {
    let kernel = KernelImage::parse(bzimage)?;
    let mut params = BootParameters::new(&kernel, ram, command_line)?;
    // The guest kernel validates and unpacks the gzip stream during boot.
    if initramfs.len() < 18 || !initramfs.starts_with(&[0x1f, 0x8b, 8]) {
        return Err(BootError::InvalidInitramfs);
    }

    let len = u32::try_from(initramfs.len()).map_err(|_| BootError::InitramfsDoesNotFit)?;
    let inclusive_limit = u64::from(kernel.initrd_addr_max());
    let end_limit = params.ram_end().min(inclusive_limit + 1);
    let last_start = end_limit
        .checked_sub(u64::from(len))
        .ok_or(BootError::InitramfsDoesNotFit)?;
    let start = last_start & !(X86_PAGE_BYTES as u64 - 1);
    if start < kernel.initialization_range().end {
        return Err(BootError::InitramfsDoesNotFit);
    }

    // The profile bounds RAM at 256 MiB, so both header fields fit in u32.
    params.set_initramfs(start as u32, len);
    let entry = kernel.load(ram)?;
    params.load(ram)?;
    ram.write(GuestAddress::new(start), initramfs)?;
    Ok(PreparedLinux {
        entry,
        boot_params: BOOT_PARAMS_ADDRESS,
        initramfs: start..start + u64::from(len),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::linux_boot::kernel::tests::sample_image;
    use crate::linux_boot::KERNEL_ADDRESS;
    use crate::vm::MemorySize;

    fn test_ram() -> MemoryRegion {
        MemoryRegion::new(GuestAddress::new(0), MemorySize::from_mib(64).unwrap()).unwrap()
    }

    fn check_initramfs(ram: &MemoryRegion, boot: &PreparedLinux, bytes: &[u8]) {
        assert_eq!(boot.entry, KERNEL_ADDRESS);
        assert_eq!(boot.boot_params, BOOT_PARAMS_ADDRESS);
        let start = boot.initramfs.start;
        assert!(start.is_multiple_of(X86_PAGE_BYTES as u64));
        assert_eq!(
            ram.read(GuestAddress::new(start), bytes.len()).unwrap(),
            bytes
        );
        let address_field = GuestAddress::new(BOOT_PARAMS_ADDRESS.get() + 0x218);
        let fields = ram.read(address_field, 8).unwrap();
        assert_eq!(fields[..4], (start as u32).to_le_bytes());
        assert_eq!(fields[4..], (bytes.len() as u32).to_le_bytes());
    }

    #[test]
    fn places_initramfs_below_the_inclusive_limit_and_checks_overlap() {
        let mut image = sample_image();
        let mut archive = [0; 4099];
        archive[..3].copy_from_slice(&[0x1f, 0x8b, 8]);
        let mut ram = test_ram();
        image[0x22c..0x230].copy_from_slice(&0x0100_2ffe_u32.to_le_bytes());
        assert!(matches!(
            prepare_linux_boot(&mut ram, &image, &archive, ""),
            Err(BootError::InitramfsDoesNotFit)
        ));
        assert!(matches!(
            prepare_linux_boot(&mut ram, &image, b"not gzip", ""),
            Err(BootError::InvalidInitramfs)
        ));
        assert_eq!(ram.read(KERNEL_ADDRESS, 16).unwrap(), &[0; 16]);
        assert_eq!(ram.read(BOOT_PARAMS_ADDRESS, 16).unwrap(), &[0; 16]);

        image[0x22c..0x230].copy_from_slice(&0x0300_1002_u32.to_le_bytes());
        let boot = prepare_linux_boot(&mut ram, &image, &archive, "console=ttyS0").unwrap();
        assert_eq!(boot.initramfs, 0x0300_0000..0x0300_1003);
        check_initramfs(&ram, &boot, &archive);
    }

    #[test]
    fn rejects_kernel_initialization_beyond_ram() {
        let mut image = sample_image();
        image[0x260..0x264].copy_from_slice(&(64_u32 << 20).to_le_bytes());
        let mut ram = test_ram();
        assert!(matches!(
            prepare_linux_boot(&mut ram, &image, &[], ""),
            Err(BootError::InvalidKernelSize)
        ));
    }

    #[test]
    #[ignore = "requires the checked-in fixture build and APSIS_TEST_BOOT_FIXTURES"]
    fn actual_dawn_artifacts() {
        use std::path::PathBuf;

        let dir = PathBuf::from(
            std::env::var_os("APSIS_TEST_BOOT_FIXTURES").expect("set APSIS_TEST_BOOT_FIXTURES"),
        );
        let image = std::fs::read(dir.join("bzImage")).unwrap();
        let archive = std::fs::read(dir.join("initramfs.cpio.gz")).unwrap();
        let mut ram = test_ram();
        let boot =
            prepare_linux_boot(&mut ram, &image, &archive, "console=ttyS0 rdinit=/init").unwrap();
        let payload_start = (usize::from(image[0x1f1]) + 1) * 512;
        let payload_size =
            u32::from_le_bytes(image[0x1f4..0x1f8].try_into().unwrap()) as usize * 16;
        assert_eq!(
            ram.read(boot.entry, payload_size).unwrap(),
            &image[payload_start..payload_start + payload_size]
        );
        assert!(
            boot.initramfs.start
                >= KernelImage::parse(&image)
                    .unwrap()
                    .initialization_range()
                    .end
        );
        assert!(boot.initramfs.end <= 64 << 20);
        check_initramfs(&ram, &boot, &archive);
        println!(
            "Dawn bzImage entry {:#x}, initramfs {:#x?}",
            boot.entry.get(),
            boot.initramfs
        );
    }
}
