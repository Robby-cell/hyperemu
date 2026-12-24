use super::LoadInfo;
use crate::bus::{MemoryBus, Perms};
use crate::device::ram::Ram;
use crate::error::EmuError;
use goblin::elf::{Elf, program_header::PT_LOAD};

pub fn load_elf(bus: &mut MemoryBus, data: &[u8]) -> Result<LoadInfo, EmuError> {
    let elf = Elf::parse(data)
        .map_err(|e| EmuError::DeviceError(format!("Failed to parse ELF: {}", e)))?;

    for ph in &elf.program_headers {
        if ph.p_type == PT_LOAD {
            let vaddr = ph.p_vaddr;
            let memsz = ph.p_memsz;
            let filesz = ph.p_filesz;

            let invalid = || EmuError::DeviceError("Invalid ELF load segment".into());
            if filesz > memsz || vaddr.checked_add(memsz).is_none() {
                return Err(invalid());
            }
            if memsz == 0 {
                continue;
            }

            // Determine Memory Permissions
            let mut perms = Perms::empty();
            if ph.is_read() {
                perms |= Perms::R;
            }
            if ph.is_write() {
                perms |= Perms::W;
            }
            if ph.is_executable() {
                perms |= Perms::X;
            }
            if perms.is_empty() {
                perms = Perms::RWX;
            } // Fallback

            let size = usize::try_from(memsz).map_err(|_| invalid())?;
            let file = if filesz > 0 {
                let start = usize::try_from(ph.p_offset).map_err(|_| invalid())?;
                data.get(start..)
                    .and_then(|tail| tail.get(..filesz as usize))
                    .ok_or_else(invalid)?
            } else {
                &[]
            };
            let mut bytes = Vec::new();
            bytes
                .try_reserve_exact(size)
                .map_err(|e| EmuError::DeviceError(e.to_string()))?;
            bytes.extend_from_slice(file);
            bytes.resize(size, 0);
            bus.map(vaddr, memsz, perms, Ram { data: bytes }.into());
        }
    }

    Ok(LoadInfo {
        entry_point: elf.header.e_entry,
    })
}
