use std::{cell::RefCell, collections::HashMap, rc::Rc};

use bit_vec::BitVec;

use crate::{clock::ClockDriven, components::{bus::{Bus, BusSelector}, counter::Counter}, config::{OPCODE_SIZE, WORD_SIZE}, control::control::ControlLine, link::Link};

/// Program counter: a [`Counter`] wired to the bus.
///
/// CO puts its outputs on the bus, J drives load (jump to the address on
/// the bus) and CE drives the count enable.
pub struct ProgramCounter {
    control_links: HashMap<ControlLine, Rc<RefCell<Link>>>,
    bus: Rc<RefCell<Bus>>,
    pub counter: Counter,
}

impl ProgramCounter {
    pub fn new(control_links: HashMap<ControlLine, Rc<RefCell<Link>>>, bus: Rc<RefCell<Bus>>) -> Self {
        Self { control_links, bus, counter: Counter::new(WORD_SIZE - OPCODE_SIZE) }
    }

    pub fn read(&self) -> BitVec {
        self.counter.q().clone()
    }

    fn is_on(&self, line: ControlLine) -> bool {
        self.control_links[&line].borrow().get_state()
    }
}

impl ClockDriven for ProgramCounter {
    fn drive_bus(&mut self) {
        if self.is_on(ControlLine::CO) {
            self.bus.borrow_mut().write(self.counter.q());
        }
    }

    fn latch(&mut self) {
        let jump = self.is_on(ControlLine::J)
            .then(|| self.bus.borrow().read_part(self.counter.width(), BusSelector::LSB));
        self.counter.clock(jump.as_ref(), self.is_on(ControlLine::CE));
    }
}
