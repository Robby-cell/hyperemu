# HyperEmu emulator guide

HyperEmu executes machine code in a virtual CPU connected to a memory bus.
The host provides the program, memory layout, devices and any operating system services.
The GUI, assemblers and disassemblers live in separate projects.

## Run one instruction

```rust
use hyperemu::{Arch, CpuMode, HyperEmu, Perms, device::ram::Ram};

let mut emu = HyperEmu::new(Arch::Rv32i, CpuMode::MODE_32)?;
emu.mem_map(0x1000, 4096, Perms::RWX, Ram::new(4096).into());
emu.load_raw(&0x02a0_0093u32.to_le_bytes(), 0x1000)?; // ADDI x1, x0, 42
emu.cpu.set_entry(0x1000, 0x2000)?;
emu.step()?;
assert_eq!(emu.reg_read(1)?, 42);
assert_eq!(emu.cpu.pc(), 0x1004);
# Ok::<(), hyperemu::EmuError>(())
```

## CPU selection

The default `full` feature enables all three backends, `elf` and `gdb`.
For a smaller build, use e.g. `cargo build --no-default-features --features rv32i,elf`.
Selecting a disabled backend returns `EmuError::NotImplemented`.

| Feature | Architecture | Program counter | Stack pointer |
| --- | --- | --- | --- |
| `armv7` | `Arch::Armv7` | R15 (15) | R13 (13) |
| `rv32i` | `Arch::Rv32i` | PC (32) | x2 (2) |
| `x86` | `Arch::X86` | EIP (8) | ESP (4) |

Each backend implements a subset of its 32-bit instruction set. Use the constants
in each architecture's `registers` module. The built-in constructors currently
ignore mode flags, including `THUMB` and `BIG_ENDIAN`. ARM fetches A32 instructions.
Custom CPUs can use `HyperEmu::new_with_cpu` and override `Cpu::set_entry`
if their registers differ from the default ARM layout.

## Memory and loading

- Map non-overlapping regions. Use owned `BusDevice::Ram` for code. An instruction
  must fit in a single RAM mapping. Device mappings can also use boxed devices,
  `Rc<RefCell<_>>` or `Arc<Mutex<_>>`. Built-in devices include UART and STM32 GPIO.
- `Perms` records R/W/X flags. The bus currently permits access regardless of these
  flags. Treat guest programs and ELF files as trusted inputs.
- Scalar bus accesses must fit one mapping. Byte buffers can cross mappings and may
  partially complete on error. `mem_unmap` removes mappings by start address.
- `load_raw` copies bytes into existing mappings. With `elf`, `load_elf` maps
  each PT_LOAD segment at its virtual address, zero-fills the remainder and returns
  the entry point. The caller chooses the matching CPU and supplies stack memory.
  There is no relocation, dynamic linking or allocation budget. Earlier segments
  remain mapped if a later segment fails.

## Execution and debugging

Use `step` for one instruction or `step_batch(limit)` for bounded execution.
ARM and RISC-V can yield on a branch. x86 continues through branches.
`start(entry, sp)` sets both registers and loops until an error or breakpoint.
For interactive use, call `cpu.set_entry` and drive batches from the host.

Register code hooks with `emu.hooks.add_code_hook`. They run before fetch in
registration order. Return an error to stop execution. Interrupt hooks registered
with `add_interrupt_hook` can handle ARM SVC, x86 INT and RISC-V ECALL.
Returning `Ok(true)` consumes the interrupt.

The `gdb` feature provides an ARM-only `gdb::HyperEmuGdb` target using the
gdbstub Armv4t register layout. The host supplies the transport and drives
execution and stop reporting. Resume and single-step callbacks are stubs.

## Verification

Run `cargo test --locked` for backend tests, integration tests and the example
above. Run `cargo check --locked --no-default-features` for the core library alone.
