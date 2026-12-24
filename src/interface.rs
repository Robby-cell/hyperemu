use crate::bus::MemoryBus;
use crate::config::CpuMode;
use crate::error::EmuError;
use crate::hook::HookRegistry;

pub trait Cpu {
    // Requires Self: Sized so it is excluded from `dyn Cpu` object trait generation
    fn init(mode: CpuMode) -> Result<Self, EmuError>
    where
        Self: Sized;

    /// Executes exactly one instruction.
    fn step(&mut self, bus: &mut MemoryBus, hooks: &mut HookRegistry) -> Result<(), EmuError>;

    /// Executes a batch of instructions for high performance.
    /// Returns the number executed. Some CPUs yield early on a branch.
    fn step_batch(
        &mut self,
        bus: &mut MemoryBus,
        hooks: &mut HookRegistry,
        max_instrs: u64,
    ) -> Result<u64, EmuError>;

    fn read_reg(&self, reg_id: usize) -> Result<u64, EmuError>;

    fn write_reg(&mut self, reg_id: usize, val: u64) -> Result<(), EmuError>;

    /// Initialize execution. The default preserves the original ARM register layout.
    fn set_entry(&mut self, pc: u64, sp: u64) -> Result<(), EmuError> {
        self.write_reg(15, pc)?;
        self.write_reg(13, sp)
    }

    fn pc(&self) -> u64;
}
