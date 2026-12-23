use std::{cell::RefCell, rc::Rc};

use crate::{
    bitvecutils::bitvec_to_usize,
    config::{MICROCODE_STEPS, MICROCODE_STEP_BITS},
    control::{
        control::{decode_control_word, ControlLine},
        decoder::Decoder,
    },
    components::{memory::Memory, register::RWRegister},
};

use crate::components::counter::Counter;

/// Number of fetch micro-steps at the start of every instruction (T0-T2).
/// Only used to label steps in the UI: the microcode ROM is what actually runs.
pub const FETCH_STEPS: usize = 3;

/// Microcode ROM addressing.
///
/// The ROM is a plain `Memory` whose address lines are wired to the opcode in
/// the IR and to the step counter (a [`Counter`]): `address = opcode << 3 | step`.
/// Each word is a control word, one bit per control line. An all-zero word
/// ends the instruction and sends the step counter back to T0.
pub struct Sequencer {
    microcode: Rc<Memory>,
    ir: Rc<RefCell<RWRegister>>,
    step_counter: Rc<RefCell<Counter>>,
    decoder: Decoder,
}

impl Sequencer {
    pub fn new(microcode: Rc<Memory>, ir: Rc<RefCell<RWRegister>>, step_counter: Rc<RefCell<Counter>>) -> Self {
        Self { microcode, ir, step_counter, decoder: Decoder::new() }
    }

    /// Opcode currently in the IR, i.e. the ROM row being executed.
    pub fn opcode(&self) -> usize {
        bitvec_to_usize(&self.ir.borrow().read())
    }

    fn rom_address(&self, step: usize) -> usize {
        self.opcode() << MICROCODE_STEP_BITS | step
    }

    fn step_is_empty(&self, step: usize) -> bool {
        self.microcode[self.rom_address(step)].none()
    }

    pub fn current_step(&self) -> usize {
        self.step_counter.borrow().value()
    }

    /// All micro-steps of the instruction currently in the IR, fetch included.
    pub fn instruction_steps(&self) -> Vec<Vec<ControlLine>> {
        (0..MICROCODE_STEPS)
            .take_while(|&step| !self.step_is_empty(step))
            .map(|step| decode_control_word(&self.microcode[self.rom_address(step)]))
            .collect()
    }

    pub fn decoder(&self) -> &Decoder {
        &self.decoder
    }

    pub fn get_current_step_controls(&self) -> Vec<ControlLine> {
        decode_control_word(&self.microcode.read(self.rom_address(self.current_step())))
    }

    /// Advance the step counter; an empty control word (or the last step)
    /// ends the instruction and resets the counter to T0.
    pub fn increment_step(&mut self) {
        let next = self.current_step() + 1;
        let mut counter = self.step_counter.borrow_mut();
        if next >= MICROCODE_STEPS || self.step_is_empty(next) {
            counter.clear();
        } else {
            counter.clock(None, true);
        }
    }
}
