pub mod decode;
pub mod execute;
pub mod instr;
pub mod registers;

#[cfg(test)]
mod tests;

use crate::arch::x86::registers::*;
use crate::bus::MemoryBus;
use crate::config::CpuMode;
use crate::error::EmuError;
use crate::hook::HookRegistry;
use crate::interface::Cpu;

#[derive(Debug, Clone, Copy, Default)]
pub struct ExecOptions {
    pub run_code_hooks: bool,
}

pub struct X86Cpu {
    pub regs: [u32; 16],
}

impl X86Cpu {
    #[inline(always)]
    fn execute_one_extended(
        &mut self,
        bus: &mut MemoryBus,
        hooks: &mut HookRegistry,
        options: &ExecOptions,
    ) -> Result<bool, EmuError> {
        let pc = self.regs[REG_EIP];

        if options.run_code_hooks {
            hooks.trigger_code(self, bus, pc as u64)?;
        }

        let buffer = bus.fetch(pc)?;
        let mut decoder = decode::X86Decoder::new(buffer);
        let instr = decoder.decode_instr();
        let bytes = decoder.consumed();
        if bytes > buffer.len() {
            return Err(EmuError::MemoryFault(pc as u64));
        }

        // Standard x86: EIP advances by bytes consumed *before* execution logic
        let next_pc = pc.wrapping_add(bytes as u32);
        self.regs[REG_EIP] = next_pc;

        // Catch the execution error and rewind if necessary
        match execute::execute_instr(self, instr, bus, hooks) {
            Ok(()) => Ok(self.regs[REG_EIP] != next_pc),
            Err(e) => {
                // REWIND EIP so the debugger highlights the exact faulting line
                self.regs[REG_EIP] = pc;
                Err(e)
            }
        }
    }
}

impl Cpu for X86Cpu {
    fn init(_mode: CpuMode) -> Result<Self, EmuError> {
        let mut cpu = Self { regs: [0; 16] };
        cpu.regs[REG_EFLAGS] = EFlags::RSVD1.bits();
        Ok(cpu)
    }

    #[inline(always)]
    fn step(&mut self, bus: &mut MemoryBus, hooks: &mut HookRegistry) -> Result<(), EmuError> {
        let options = ExecOptions {
            run_code_hooks: !hooks.code_hooks.is_empty(),
        };
        self.execute_one_extended(bus, hooks, &options)?;
        Ok(())
    }

    #[inline(always)]
    fn step_batch(
        &mut self,
        bus: &mut MemoryBus,
        hooks: &mut HookRegistry,
        max: u64,
    ) -> Result<u64, EmuError> {
        let mut executed = 0;
        let options = ExecOptions {
            run_code_hooks: !hooks.code_hooks.is_empty(),
        };

        while executed < max {
            // HOT LOOP: Hard unroll block for LLVM
            // We don't break the outer loop on branches,
            // we just let the CPU pipeline naturally continue at the new EIP.
            for _ in 0..16 {
                if executed >= max {
                    break;
                }
                let _branched = self.execute_one_extended(bus, hooks, &options)?;

                executed += 1;
            }
        }
        Ok(executed)
    }

    fn read_reg(&self, id: usize) -> Result<u64, EmuError> {
        self.regs
            .get(id)
            .copied()
            .map(u64::from)
            .ok_or(EmuError::InvalidRegister(id))
    }
    fn write_reg(&mut self, id: usize, val: u64) -> Result<(), EmuError> {
        *self.regs.get_mut(id).ok_or(EmuError::InvalidRegister(id))? = val as u32;
        Ok(())
    }
    fn set_entry(&mut self, pc: u64, sp: u64) -> Result<(), EmuError> {
        self.write_reg(REG_EIP, pc)?;
        self.write_reg(REG_ESP, sp)
    }

    fn pc(&self) -> u64 {
        self.regs[REG_EIP] as u64
    }
}
