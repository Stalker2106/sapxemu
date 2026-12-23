# SAP-X Emulator

![Window](media/window.png)

A Rust-based emulator for the SAP-X architecture (Ben Eater's design), featuring configurable components. It uses terminal capabilities to render a rich interface for extended interoperability, and visualization.

## Features

- Full SAP-X architecture emulation
- Configurable bus size, clock frequency, memory size
- Step-through instruction execution
- Rich interactable interface

## Getting Started

To run the emulator, simply use Cargo. You can provide (optionally) a bin file that will be injected in the RAM for the program instance.

    cargo run
    
    #or
    
    cargo run /path/to/ramdump.bin

## Controls

| Key | Action |
| --- | --- |
| `Space` | Run / pause the clock |
| `→` / `s` / `Enter` | Step one clock edge forward (pauses the clock) |
| `←` | Step one clock edge back (pauses the clock) |
| `↑` `↓` / `+` `-` | Faster / slower clock (0.25 Hz – 64 Hz) |
| `F1` / `F2` / `Tab` | Sidebar: RAM inspector / microcode ROM |
| `r` | Reset the computer (reloads the bin file) |
| `q` / `Esc` | Quit |

## Microcode

The control logic is a microcode ROM — the same `Memory` type as the RAM, with 16-bit words — loaded from [`rom/microcode.bin`](rom/microcode.bin) (embedded at build time). On every micro-step the sequencer reads the control word at:

    address = opcode << 3 | step        (16 opcodes × 8 steps = 128 words)

Each word is 16 bits, stored as 2 bytes big-endian (256 bytes total). Bit `n` drives one control line:

| Bit | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 |
|-----|---|---|---|---|---|---|---|---|---|---|----|----|----|----|----|----|
| Line | HLT | MI | RI | RO | IO | II | AI | AO | EO | SU | BI | OI | CE | CO | J | FI |

An all-zero word ends the instruction (the step counter returns to T0). Every opcode must start with the fetch steps `CO MI`, `RO II`, `CE`.

The microcode table lives in [`src/control/microcode.rs`](src/control/microcode.rs). After editing it, regenerate the image:

    cargo run -- --gen-microcode rom/microcode.bin

To try another image without rebuilding:

    cargo run -- --microcode my_rom.bin examples/add.bin
