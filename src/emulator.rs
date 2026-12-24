//! The machine plus its clock, and the run/step/rewind controls the UI calls.

use crate::{clock::Clock, components::memory::Memory, computer::Computer, config::CLOCK_FREQUENCY};

pub struct Emulator {
    pub computer: Computer,
    pub clock: Clock,
    program: Vec<u8>,
    microcode: Memory,
    /// Clock edges applied since the last reset (the tick count), used to step back.
    pub edges: u64,
}

impl Emulator {
    pub fn new(program: Vec<u8>, microcode: Memory) -> Self {
        Self {
            computer: Computer::new(program.clone(), microcode.clone()),
            clock: Clock::new(CLOCK_FREQUENCY),
            program,
            microcode,
            edges: 0,
        }
    }

    /// Clock cycles (rising edges) since the last reset.
    pub fn ticks(&self) -> u64 {
        self.edges.div_ceil(2)
    }

    fn apply_edge(&mut self, high: bool) {
        self.computer.on_clock_edge(high);
        self.edges += 1;
        if self.computer.halted {
            self.clock.pause();
        }
    }

    /// Apply every clock edge that fell due since the last call.
    pub fn update(&mut self) {
        while let Some(high) = self.clock.tick() {
            self.apply_edge(high);
            if self.computer.halted {
                break;
            }
        }
    }

    pub fn toggle_running(&mut self) {
        if !self.computer.halted {
            self.clock.toggle_running();
        }
    }

    /// One clock edge forward (pauses the clock).
    pub fn step(&mut self) {
        if !self.computer.halted {
            self.clock.pause();
            let high = self.clock.step();
            self.apply_edge(high);
        }
    }

    /// One clock edge back (pauses the clock). The emulator is
    /// deterministic: rewind by replaying all edges but the last one from a
    /// fresh machine.
    pub fn step_back(&mut self) {
        self.clock.pause();
        if self.edges == 0 {
            return;
        }
        let target = self.edges - 1;
        self.computer = Computer::new(self.program.clone(), self.microcode.clone());
        let mut high = false;
        for _ in 0..target {
            high = !high;
            self.computer.on_clock_edge(high);
        }
        self.clock.set_high(high);
        self.edges = target;
    }

    /// The RAM image loaded on reset.
    pub fn program(&self) -> &[u8] {
        &self.program
    }

    /// Replace the RAM image (the programmer's "Load to RAM") and reset.
    pub fn load_program(&mut self, program: Vec<u8>) {
        self.program = program;
        self.clock.pause();
        self.reset();
    }

    /// Power-cycle the machine and reload the program.
    pub fn reset(&mut self) {
        self.computer = Computer::new(self.program.clone(), self.microcode.clone());
        self.clock.set_high(false);
        self.edges = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::Emulator;
    use crate::{bitvecutils::bitvec_to_usize, control::microcode::build_rom};

    /// Run a program until it halts; returns (output register, clock cycles).
    fn run(program: &[u8]) -> (usize, u64) {
        let mut emu = Emulator::new(program.to_vec(), build_rom());
        for _ in 0..10_000 {
            if emu.computer.halted {
                return (bitvec_to_usize(&emu.computer.reg_out.data), emu.ticks());
            }
            emu.step();
        }
        panic!("program did not halt");
    }

    #[test]
    fn assembled_examples_run() {
        use crate::assembler::{assemble, EXAMPLE_ADD, EXAMPLE_SUB};
        let bytes = |src| assemble(src).unwrap().iter().map(|w| w.value).collect::<Vec<u8>>();
        assert_eq!(run(&bytes(EXAMPLE_ADD)).0, 7);
        assert_eq!(run(&bytes(EXAMPLE_SUB)).0, 5);
        let mut emu = Emulator::new(Vec::new(), build_rom());
        emu.load_program(bytes(EXAMPLE_ADD));
        assert_eq!(emu.computer.ram.memory.to_bytes()[1], 0x25);
    }

    #[test]
    fn rom_image_matches_table() {
        assert_eq!(include_bytes!("../rom/microcode.bin").as_slice(), build_rom().to_bytes().as_slice());
    }

    // Every instruction takes 5 cycles (T0-T4); HLT stops the clock at T2,
    // after 2 cycles.
    #[test]
    fn add_example() {
        assert_eq!(run(include_bytes!("../examples/add.bin")), (42, 3 * 5 + 2));
    }

    #[test]
    fn subtract() {
        // LDA 4, SUB 5, OUT, HLT; 7, 3
        assert_eq!(run(&[0x14, 0x35, 0x5F, 0xF0, 0x07, 0x03]), (4, 3 * 5 + 2));
    }

    #[test]
    fn nop_takes_five_cycles() {
        // NOP, NOP, LDA 5, OUT, HLT; 9
        assert_eq!(run(&[0x00, 0x00, 0x15, 0x5F, 0xF0, 0x09]), (9, 4 * 5 + 2));
    }

    #[test]
    fn step_back_replays_to_the_same_state() {
        let mut emu = Emulator::new(include_bytes!("../examples/add.bin").to_vec(), build_rom());
        for _ in 0..13 {
            emu.step();
        }
        let a = bitvec_to_usize(&emu.computer.reg_a.borrow().data);
        let step = emu.computer.sequencer.borrow().current_step();
        emu.step();
        emu.step_back();
        assert_eq!(emu.edges, 13);
        assert_eq!(bitvec_to_usize(&emu.computer.reg_a.borrow().data), a);
        assert_eq!(emu.computer.sequencer.borrow().current_step(), step);
    }
}
