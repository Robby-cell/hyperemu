#![cfg(feature = "full")]

use hyperemu::{Arch, CpuMode, EmuError, HyperEmu, Perms, device::ram::Ram};

#[test]
fn start_sets_pc_and_stack_before_fetch() {
    for (arch, sp) in [(Arch::Armv7, 13), (Arch::Rv32i, 2), (Arch::X86, 4)] {
        let mut emu = HyperEmu::new(arch, CpuMode::MODE_32).unwrap();
        assert!(matches!(
            emu.start(0x1000, 0x2000),
            Err(EmuError::MemoryFault(0x1000))
        ));
        assert_eq!(emu.cpu.pc(), 0x1000);
        assert_eq!(emu.reg_read(sp).unwrap(), 0x2000);
        assert!(emu.reg_write(99, 1).is_err());
        assert!(emu.reg_read(99).is_err());
    }
}

#[test]
fn fetch_observes_unmap_and_short_mappings() {
    for (arch, nop) in [
        (Arch::Armv7, 0xe320_f000u32),
        (Arch::Rv32i, 0x13),
        (Arch::X86, 0x90),
    ] {
        let mut emu = HyperEmu::new(arch, CpuMode::MODE_32).unwrap();
        emu.mem_map(0, 8, Perms::RWX, Ram::new(8).into());
        emu.bus.write_32(0, nop).unwrap();
        emu.step().unwrap();
        let pc = emu.cpu.pc();
        emu.mem_unmap(0);
        assert!(matches!(emu.step(), Err(EmuError::MemoryFault(_))));
        emu.mem_map(pc, 1, Perms::RWX, Ram::new(8).into());
        emu.load_raw(&[0xb8], pc).unwrap();
        assert!(matches!(emu.step(), Err(EmuError::MemoryFault(_))));
        assert_eq!(emu.cpu.pc(), pc);
    }
}

#[test]
fn signed_long_multiply() {
    let mut emu = HyperEmu::new(Arch::Armv7, CpuMode::MODE_32).unwrap();
    emu.mem_map(0, 4, Perms::RWX, Ram::new(4).into());
    emu.bus.write_32(0, 0xe0c1_0392).unwrap(); // SMULL r0, r1, r2, r3
    emu.reg_write(2, u32::MAX as u64).unwrap();
    emu.reg_write(3, 2).unwrap();
    emu.step().unwrap();
    assert_eq!(emu.reg_read(1).unwrap(), u32::MAX as u64);
}

#[test]
fn arm_gdb_registers_round_trip() {
    use gdbstub::target::ext::base::singlethread::SingleThreadBase;
    use gdbstub_arch::arm::reg::ArmCoreRegs;
    let mut emu = HyperEmu::new(Arch::Armv7, CpuMode::MODE_32).unwrap();
    let mut target = hyperemu::gdb::HyperEmuGdb::new(&mut emu);
    let regs = ArmCoreRegs {
        r: [1; 13],
        sp: 2,
        lr: 3,
        pc: 4,
        cpsr: 5,
    };
    assert!(target.write_registers(&regs).is_ok());
    let mut actual = ArmCoreRegs::default();
    assert!(target.read_registers(&mut actual).is_ok());
    assert_eq!(actual, regs);
}

#[test]
fn elf_rejects_truncated_segment_and_zero_fills_bss() {
    let mut elf = [0u8; 85];
    elf[..7].copy_from_slice(b"\x7fELF\x01\x01\x01");
    elf[28] = 52; // ELF32 program header offset
    elf[42] = 32;
    elf[44] = 1;
    elf[52] = 1; // PT_LOAD
    elf[56] = 84;
    elf[68] = 1;
    elf[72] = 4;
    elf[84] = 42;
    let mut emu = HyperEmu::new(Arch::Armv7, CpuMode::MODE_32).unwrap();
    assert!(emu.load_elf(&elf[..84]).is_err());
    assert!(emu.bus.read_8(0).is_err());
    emu.load_elf(&elf).unwrap();
    assert_eq!(emu.bus.read_32(0).unwrap(), 42);
}

#[test]
fn bus_respects_region_and_address_limits() {
    let mut bus = hyperemu::bus::MemoryBus::new();
    bus.map(u64::MAX, 1, Perms::RW, Ram::new(4).into());
    assert!(bus.write_16(u64::MAX, 42).is_err());
    assert!(bus.read_32(u64::MAX).is_err());
    assert_eq!(bus.read_8(u64::MAX).unwrap(), 0);
    bus.write_bytes(u64::MAX, &[42]).unwrap();
    assert!(bus.read_bytes(u64::MAX, &mut [0; 2]).is_err());
}
