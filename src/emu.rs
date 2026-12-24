use crate::bus::{BusDevice, MemoryBus, Perms};
use crate::config::{Arch, CpuMode};
use crate::error::EmuError;
use crate::hook::HookRegistry;
use crate::interface::Cpu;
use crate::loader;

pub struct HyperEmu {
    pub cpu: Box<dyn Cpu>,
    pub bus: MemoryBus,
    pub hooks: HookRegistry,
}

impl HyperEmu {
    pub fn new(arch: Arch, _mode: CpuMode) -> Result<Self, EmuError> {
        match arch {
            #[cfg(feature = "armv7")]
            Arch::Armv7 => Ok(Self::new_with_cpu(Box::new(
                crate::arch::armv7::Armv7Cpu::init(_mode)?,
            ))),
            #[cfg(not(feature = "armv7"))]
            Arch::Armv7 => Err(EmuError::NotImplemented("ARMv7 CPU not enabled")),
            #[cfg(feature = "x86")]
            Arch::X86 => Ok(Self::new_with_cpu(Box::new(
                crate::arch::x86::X86Cpu::init(_mode)?,
            ))),
            #[cfg(not(feature = "x86"))]
            Arch::X86 => Err(EmuError::NotImplemented("X86 CPU not enabled")),
            #[cfg(feature = "rv32i")]
            Arch::Rv32i => Ok(Self::new_with_cpu(Box::new(
                crate::arch::rv32i::RiscvCpu::init(_mode)?,
            ))),
            #[cfg(not(feature = "rv32i"))]
            Arch::Rv32i => Err(EmuError::NotImplemented("RISCV (32-bit) CPU not enabled")),
        }
    }

    pub const fn new_with_cpu(cpu: Box<dyn Cpu>) -> Self {
        Self {
            cpu,
            bus: MemoryBus::new(),
            hooks: HookRegistry::new(),
        }
    }

    pub fn mem_map(&mut self, start: u64, size: u64, perms: Perms, device: BusDevice) {
        self.bus.map(start, size, perms, device);
    }

    pub fn mem_unmap(&mut self, start: u64) {
        self.bus.unmap(start);
    }

    pub fn reg_read(&self, reg_id: usize) -> Result<u64, EmuError> {
        self.cpu.read_reg(reg_id)
    }

    pub fn reg_write(&mut self, reg_id: usize, val: u64) -> Result<(), EmuError> {
        self.cpu.write_reg(reg_id, val)
    }

    /// Executes one CPU instruction.
    pub fn step(&mut self) -> Result<(), EmuError> {
        self.cpu.step(&mut self.bus, &mut self.hooks)
    }

    pub fn step_batch(&mut self, max_instrs: u64) -> Result<u64, EmuError> {
        self.cpu
            .step_batch(&mut self.bus, &mut self.hooks, max_instrs)
    }

    /// Starts execution from a given point until an error or intentional stop.
    pub fn start(&mut self, entry_point: u64, sp: u64) -> Result<(), EmuError> {
        log::info!("Starting execution at 0x{:016X}", entry_point);

        self.cpu.set_entry(entry_point, sp)?;

        loop {
            let _ = self.step_batch(256)?;
        }
    }
}

impl HyperEmu {
    #[cfg(feature = "elf")]
    pub fn load_elf(&mut self, data: &[u8]) -> Result<u64, EmuError> {
        let info = loader::elf::load_elf(&mut self.bus, data)?;
        Ok(info.entry_point)
    }

    /// Loads a raw binary into memory. Memory must be mapped beforehand.
    pub fn load_raw(&mut self, data: &[u8], load_addr: u64) -> Result<(), EmuError> {
        loader::raw::load_raw(&mut self.bus, data, load_addr)
    }
}
