//! Encode the x86 boot_params zero page and Dawn's fixed E820 memory map.

use super::kernel::SETUP_HEADER_OFFSET;
use super::{
    BootError, KernelImage, BOOT_PARAMS_ADDRESS, BOOT_STACK_TOP, COMMAND_LINE_ADDRESS, GDT_ADDRESS,
    KERNEL_ADDRESS,
};
use crate::memory::{GuestAddress, MemoryRegion, X86_PAGE_BYTES};

const MIN_RAM: u64 = 64 << 20;
const MAX_RAM: u64 = 256 << 20;
const LEGACY_HOLE_START: u64 = 0x9_fc00;
const LEGACY_HOLE_END: u64 = 0x10_0000;
const STACK_BYTES: u64 = 0x2000;
const PAGE_BYTES: u64 = X86_PAGE_BYTES as u64;
const E820_COUNT: usize = 0x1e8;
const E820_TABLE: usize = 0x2d0;
const E820_ENTRY_BYTES: usize = 20;
const E820_RAM: u32 = 1;
const E820_RESERVED: u32 = 2;

pub struct BootParameters {
    zero_page: [u8; X86_PAGE_BYTES],
    command_line: Vec<u8>,
    ram_end: u64,
}

impl BootParameters {
    pub fn new(
        kernel: &KernelImage<'_>,
        ram: &MemoryRegion,
        command_line: &str,
    ) -> Result<Self, BootError> {
        let ram_end = dawn_ram_end(ram)?;
        if kernel.initialization_range().end > ram_end {
            return Err(BootError::InvalidKernelSize);
        }
        if command_line.as_bytes().contains(&0) {
            return Err(BootError::InvalidCommandLine);
        }
        if command_line.len() > kernel.cmdline_size() as usize
            || command_line.len() >= X86_PAGE_BYTES
        {
            return Err(BootError::CommandLineTooLong);
        }

        let mut zero_page = [0; X86_PAGE_BYTES];
        let header = kernel.setup_header();
        zero_page[SETUP_HEADER_OFFSET..SETUP_HEADER_OFFSET + header.len()].copy_from_slice(header);
        zero_page[0x210] = 0xff; // Unregistered loader ID.
        zero_page[0x214..0x218].copy_from_slice(&(KERNEL_ADDRESS.get() as u32).to_le_bytes());
        zero_page[0x218..0x220].fill(0); // Filled after placing the initramfs.
        zero_page[0x228..0x22c].copy_from_slice(&(COMMAND_LINE_ADDRESS.get() as u32).to_le_bytes());
        zero_page[0x23c..0x248].fill(0); // Standard PC subarchitecture.
        zero_page[0x250..0x258].fill(0); // No linked setup_data.

        let boot_tables_end = GDT_ADDRESS.get() + PAGE_BYTES;
        let stack_start = BOOT_STACK_TOP.get() - STACK_BYTES;
        let command_line_end = COMMAND_LINE_ADDRESS.get() + PAGE_BYTES;
        let entries = [
            (0, PAGE_BYTES, E820_RESERVED),
            (PAGE_BYTES, BOOT_PARAMS_ADDRESS.get(), E820_RAM),
            (BOOT_PARAMS_ADDRESS.get(), boot_tables_end, E820_RESERVED),
            (boot_tables_end, stack_start, E820_RAM),
            (stack_start, command_line_end, E820_RESERVED),
            (command_line_end, LEGACY_HOLE_START, E820_RAM),
            (LEGACY_HOLE_START, LEGACY_HOLE_END, E820_RESERVED),
            (LEGACY_HOLE_END, ram_end, E820_RAM),
        ];
        zero_page[E820_COUNT] = entries.len() as u8;
        for (index, (start, end, entry_type)) in entries.into_iter().enumerate() {
            let offset = E820_TABLE + index * E820_ENTRY_BYTES;
            zero_page[offset..offset + 8].copy_from_slice(&start.to_le_bytes());
            zero_page[offset + 8..offset + 16].copy_from_slice(&(end - start).to_le_bytes());
            zero_page[offset + 16..offset + 20].copy_from_slice(&entry_type.to_le_bytes());
        }

        let mut command_bytes = command_line.as_bytes().to_vec();
        command_bytes.push(0);
        Ok(Self {
            zero_page,
            command_line: command_bytes,
            ram_end,
        })
    }

    pub(super) fn set_initramfs(&mut self, address: u32, len: u32) {
        self.zero_page[0x218..0x21c].copy_from_slice(&address.to_le_bytes());
        self.zero_page[0x21c..0x220].copy_from_slice(&len.to_le_bytes());
    }

    pub(super) fn ram_end(&self) -> u64 {
        self.ram_end
    }

    pub fn load(&self, ram: &mut MemoryRegion) -> Result<(), BootError> {
        if dawn_ram_end(ram)? != self.ram_end {
            return Err(BootError::InvalidGuestRam);
        }
        ram.write(BOOT_PARAMS_ADDRESS, &self.zero_page)?;
        ram.write(COMMAND_LINE_ADDRESS, &self.command_line)?;
        Ok(())
    }
}

fn dawn_ram_end(ram: &MemoryRegion) -> Result<u64, BootError> {
    let size = ram.as_bytes().len() as u64;
    if ram.base() != GuestAddress::new(0) || !(MIN_RAM..=MAX_RAM).contains(&size) {
        return Err(BootError::InvalidGuestRam);
    }
    Ok(size)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::linux_boot::kernel::tests::sample_image;
    use crate::vm::MemorySize;

    #[test]
    fn encodes_protocol_fields_and_reserves_boot_and_legacy_ranges() {
        let image = sample_image();
        let kernel = KernelImage::parse(&image).unwrap();
        let mut ram =
            MemoryRegion::new(GuestAddress::new(0), MemorySize::from_mib(64).unwrap()).unwrap();
        BootParameters::new(&kernel, &ram, "console=ttyS0")
            .unwrap()
            .load(&mut ram)
            .unwrap();
        let page = ram.read(BOOT_PARAMS_ADDRESS, X86_PAGE_BYTES).unwrap();
        assert_eq!(&page[0x202..0x206], b"HdrS");
        assert_eq!(&page[0x214..0x218], &0x0100_0000_u32.to_le_bytes());
        assert_eq!(&page[0x228..0x22c], &0x2_0000_u32.to_le_bytes());
        assert_eq!(page[E820_COUNT], 8);
        let mut previous_end = 0_u64;
        let mut reserved = Vec::new();
        for entry in page[E820_TABLE..E820_TABLE + 8 * E820_ENTRY_BYTES]
            .as_chunks::<E820_ENTRY_BYTES>()
            .0
        {
            let start = u64::from_le_bytes(entry[..8].try_into().unwrap());
            let size = u64::from_le_bytes(entry[8..16].try_into().unwrap());
            assert_eq!(start, previous_end);
            assert!(size > 0);
            previous_end = start + size;
            if u32::from_le_bytes(entry[16..20].try_into().unwrap()) == E820_RESERVED {
                reserved.push(start..previous_end);
            }
        }
        assert_eq!(previous_end, 64 << 20);
        assert_eq!(
            reserved,
            [
                0..0x1000,
                0x7000..0x9000,
                0x1e000..0x21000,
                0x9fc00..0x100000
            ]
        );
        assert_eq!(
            ram.read(COMMAND_LINE_ADDRESS, 14).unwrap(),
            b"console=ttyS0\0"
        );
    }

    #[test]
    fn rejects_bad_ram_and_command_lines() {
        let image = sample_image();
        let kernel = KernelImage::parse(&image).unwrap();
        let small =
            MemoryRegion::new(GuestAddress::new(0), MemorySize::from_mib(1).unwrap()).unwrap();
        assert!(matches!(
            BootParameters::new(&kernel, &small, ""),
            Err(BootError::InvalidGuestRam)
        ));
        let ram =
            MemoryRegion::new(GuestAddress::new(0), MemorySize::from_mib(64).unwrap()).unwrap();
        assert!(matches!(
            BootParameters::new(&kernel, &ram, "console=ttyS0\0junk"),
            Err(BootError::InvalidCommandLine)
        ));
        assert!(matches!(
            BootParameters::new(&kernel, &ram, &"x".repeat(2048)),
            Err(BootError::CommandLineTooLong)
        ));
    }
}
