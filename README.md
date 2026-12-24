# SAP-X Emulator

![Window](media/window.png)

A Rust-based emulator for the SAP-X architecture (Ben Eater's design), featuring configurable components. Its Dear ImGui interface (imgui-rs on OpenGL) follows [MiniXBVM](https://github.com/Stalker2106/MiniXBVM): movable Computer, Schematic and RAM windows, plus Microcode, Controller and Control Word windows and a built-in Programmer. The images and fonts in [`assets/`](assets/) come from MiniXBVM and are embedded in the binary.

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

The Computer window has play/pause, step back, step forward and restart buttons and a frequency slider. The same actions are on the keyboard:

| Key | Action |
| --- | --- |
| `Space` | Run / pause the clock |
| `→` | Step one clock edge forward (pauses the clock) |
| `←` | Step one clock edge back (pauses the clock) |
| `↑` / `↓` | Faster / slower clock (0.25 Hz – 256 Hz) |
| `R` | Reset the computer (reloads the program) |

Closed windows come back from the **View** menu. In the RAM window, the **Bin** buttons in the column headers cycle the number base (binary, octal, hex, decimal, and ASCII for data); **Inspect** on the schematic's RAM chip brings the RAM window to the front.

## Programmer

The Programmer window assembles programs and loads them into RAM, as in MiniXBVM. It opens with the loaded program disassembled, or with the Addition example if no program was loaded. **Example Programs** holds Addition and Subtraction. **Compile** fills the **Generated** tab (address, machine word, source line) and the compilation output, which lists errors as `Line N: …`. **Load to RAM** writes the words into RAM from address 0 and resets the computer. It only works after a successful compile, and editing the source turns it off until you compile again.

Each line that isn't blank or a comment is one word of RAM, in order:

```asm
; 2 + 5 = 7
LDA vara      ; instructions with an operand: LDA, ADD, SUB, MUL
ADD varb      ; the operand is a variable or a 4-bit number
OUT           ; without an operand: NOP, OUT, HLT
HLT
vara db 2     ; a variable: one word holding the value
varb db 5
db 0          ; an unnamed word
```

Keywords are case-insensitive, `;` starts a comment, and numbers can be decimal, `0x` hexadecimal or `0b` binary. A variable's address is its position in the program, so `LDA vara` above is `LDA 4`.

## Microcode

The control logic is a microcode ROM — the same `Memory` type as the RAM, with 16-bit words — loaded from [`rom/microcode.bin`](rom/microcode.bin) (embedded at build time). On every micro-step the sequencer reads the control word at:

    address = opcode << 3 | step        (16 opcodes × 8 steps = 128 words)

Each word is 16 bits, stored as 2 bytes big-endian (256 bytes total). Bit `n` drives one control line:

| Bit | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 |
|-----|---|---|---|---|---|---|---|---|---|---|----|----|----|----|----|----|
| Line | HLT | MI | RI | RO | IO | II | AI | AO | EO | SU | BI | OI | CE | CO | J | FI |

As in Ben Eater's design, the step counter cannot know how long an instruction is: it always counts T0–T4, and the step decoder's T5 output clears it back to T0. Steps an instruction does not need hold an all-zero word and do nothing. Every opcode must start with the two fetch steps `CO MI` and `RO II CE`; the instruction register holds the whole word, its opcode (high 4 bits) addressing the ROM and `IO` putting its operand (low 4 bits) on the bus.

The microcode table lives in [`src/control/microcode.rs`](src/control/microcode.rs). After editing it, regenerate the image:

    cargo run -- --gen-microcode rom/microcode.bin

To try another image without rebuilding:

    cargo run -- --microcode my_rom.bin examples/add.bin
