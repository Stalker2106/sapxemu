use std::{cell::RefCell, collections::HashMap, rc::Rc};

use bit_vec::BitVec;

use crate::{
    bitvecutils::get_bitvec_subset,
    clock::ClockDriven,
    components::bus::Bus,
    config::{OPCODE_SIZE, WORD_SIZE},
    control::control::ControlLine,
    link::Link,
};

/// Instruction register: holds the whole instruction word.
///
/// The high 4 bits (opcode) go to the microcode ROM address; only the low 4
/// bits (operand) are wired to the bus output, so IO puts the operand on the
/// bus and the undriven high bits read 0.
pub struct InstructionRegister {
    control_links: HashMap<ControlLine, Rc<RefCell<Link>>>,
    bus: Rc<RefCell<Bus>>,
    pub data: BitVec,
}

impl InstructionRegister {
    pub fn new(control_links: HashMap<ControlLine, Rc<RefCell<Link>>>, bus: Rc<RefCell<Bus>>) -> Self {
        Self { control_links, bus, data: BitVec::from_elem(WORD_SIZE, false) }
    }

    pub fn read(&self) -> BitVec {
        self.data.clone()
    }

    /// High bits: the opcode.
    pub fn opcode(&self) -> BitVec {
        get_bitvec_subset(&self.data, WORD_SIZE - OPCODE_SIZE, OPCODE_SIZE)
    }

    /// What IO puts on the bus: the operand, high bits 0.
    pub fn operand_output(&self) -> BitVec {
        let mut out = BitVec::from_elem(WORD_SIZE, false);
        for i in 0..WORD_SIZE - OPCODE_SIZE {
            out.set(i, self.data[i]);
        }
        out
    }

    fn is_on(&self, line: ControlLine) -> bool {
        self.control_links[&line].borrow().get_state()
    }
}

impl ClockDriven for InstructionRegister {
    fn drive_bus(&mut self) {
        if self.is_on(ControlLine::IO) {
            self.bus.borrow_mut().write(&self.operand_output());
        }
    }

    fn latch(&mut self) {
        if self.is_on(ControlLine::II) {
            self.data = self.bus.borrow().read();
        }
    }
}
