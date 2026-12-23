use std::{cell::RefCell, collections::HashMap, rc::Rc};

use crate::components::alu::ALU;
use crate::components::bus::{Bus, BusSelector};
use crate::clock::ClockDriven;
use crate::config::{MICROCODE_STEP_BITS, OPCODE_SIZE, WORD_SIZE};
use crate::control::control::ControlLine;
use crate::control::controller::Controller;
use crate::link::Link;
use crate::components::memory::{Memory, RAM};
use crate::components::pc::ProgramCounter;
use crate::components::register::{RORegister, RWRegister};
use crate::control::sequencer::Sequencer;
use crate::components::counter::Counter;

fn filter_control_lines(
    map: &HashMap<ControlLine, Rc<RefCell<Link>>>,
    keys: &[ControlLine],
) -> HashMap<ControlLine, Rc<RefCell<Link>>> {
    keys.iter()
        .filter_map(|key| map.get(key).map(|value| (key.clone(), Rc::clone(value))))
        .collect()
}

fn deep_clone_hashmap(
    map: &HashMap<ControlLine, Rc<RefCell<Link>>>,
) -> HashMap<ControlLine, Rc<RefCell<Link>>> {
    map.iter()
        .map(|(key, value)| (key.clone(), Rc::clone(value)))
        .collect()
}

pub struct Computer {
    pub control_links: HashMap<ControlLine, Rc<RefCell<Link>>>,
    pub bus: Rc<RefCell<Bus>>,
    pub pc: ProgramCounter,
    pub reg_a: Rc<RefCell<RWRegister>>,
    pub reg_b: Rc<RefCell<RORegister>>,
    pub alu: Rc<RefCell<ALU>>,
    pub mar: Rc<RefCell<RORegister>>,
    pub ram: RAM,
    /// Microcode ROM, read by the sequencer.
    pub microcode: Rc<Memory>,
    pub ir: Rc<RefCell<RWRegister>>,
    pub reg_out: RORegister,
    /// Micro-step counter on the inverted clock; its outputs are the low
    /// address bits of the microcode ROM.
    pub step_counter: Rc<RefCell<Counter>>,
    pub sequencer: Rc<RefCell<Sequencer>>,
    pub controller: Controller,
    /// Latched once the HLT control line is asserted.
    pub halted: bool,
}

impl Computer {
    pub fn new(ramdump: Vec<u8>, microcode: Memory) -> Self {
        let control_links = Self::init_control_links();
        let bus = Rc::new(RefCell::new(Bus::new()));
        let ir = Self::init_instruction_register(filter_control_lines(&control_links, &[ControlLine::II, ControlLine::IO]), Rc::clone(&bus));
        let microcode = Rc::new(microcode);
        let step_counter = Rc::new(RefCell::new(Counter::new(MICROCODE_STEP_BITS)));
        let sequencer = Rc::new(RefCell::new(Sequencer::new(Rc::clone(&microcode), Rc::clone(&ir), Rc::clone(&step_counter))));
        let reg_a = Self::init_register_a(filter_control_lines(&control_links, &[ControlLine::AI, ControlLine::AO]), Rc::clone(&bus));
        let reg_b = Self::init_register_b(filter_control_lines(&control_links, &[ControlLine::BI]), Rc::clone(&bus));
        let mar = Self::init_memory_address_register(filter_control_lines(&control_links, &[ControlLine::MI]), Rc::clone(&bus));

        let mut computer = Self {
            bus: Rc::clone(&bus),
            pc: Self::init_program_counter(filter_control_lines(&control_links, &[ControlLine::CO, ControlLine::J, ControlLine::CE]), Rc::clone(&bus)),
            alu: Self::init_alu(filter_control_lines(&control_links, &[ControlLine::EO, ControlLine::SU]), Rc::clone(&bus), Rc::clone(&reg_a), Rc::clone(&reg_b)),
            reg_a,
            reg_b,
            ram: Self::init_ram(filter_control_lines(&control_links, &[ControlLine::RI, ControlLine::RO]), Rc::clone(&bus), Rc::clone(&mar), ramdump),
            mar,
            ir,
            reg_out: Self::init_output_register(filter_control_lines(&control_links, &[ControlLine::OI]), Rc::clone(&bus)),
            controller: Self::init_controller(deep_clone_hashmap(&control_links), Rc::clone(&sequencer)),
            sequencer,
            step_counter,
            microcode,
            control_links,
            halted: false,
        };
        // Power-on: the ROM outputs the word for opcode 0, step 0 (the first
        // fetch step) before the first clock edge.
        computer.controller.apply_control_word();
        computer
    }

    fn init_control_links() -> HashMap<ControlLine, Rc<RefCell<Link>>> {
        let mut control_links = HashMap::new();
        for line in [
            ControlLine::CLK, ControlLine::HLT, ControlLine::MI, ControlLine::RI, ControlLine::RO,
            ControlLine::II, ControlLine::IO, ControlLine::AI, ControlLine::AO, ControlLine::EO,
            ControlLine::SU, ControlLine::BI, ControlLine::OI, ControlLine::CE,
            ControlLine::CO, ControlLine::J, ControlLine::FI,
        ] {
            control_links.insert(line.clone(), Rc::new(RefCell::new(Link::new(line))));
        }
        control_links
    }

    fn init_program_counter(
        control_links: HashMap<ControlLine, Rc<RefCell<Link>>>,
        bus: Rc<RefCell<Bus>>,
    ) -> ProgramCounter {
        ProgramCounter::new(control_links, bus)
    }

    fn init_register_a(
        control_links: HashMap<ControlLine, Rc<RefCell<Link>>>,
        bus: Rc<RefCell<Bus>>,
    ) -> Rc<RefCell<RWRegister>> {
        Rc::new(RefCell::new(RWRegister::new(
            "A Register".to_string(),
            WORD_SIZE,
            bus,
            BusSelector::LSB,
            ControlLine::AI,
            ControlLine::AO,
            control_links,
        )))
    }

    fn init_register_b(
        control_links: HashMap<ControlLine, Rc<RefCell<Link>>>,
        bus: Rc<RefCell<Bus>>,
    ) -> Rc<RefCell<RORegister>> {
        // Only feeds the ALU: it loads from the bus but never drives it.
        Rc::new(RefCell::new(RORegister::new(
            "B Register".to_string(),
            WORD_SIZE,
            bus,
            BusSelector::LSB,
            ControlLine::BI,
            control_links,
        )))
    }

    fn init_alu(
        control_links: HashMap<ControlLine, Rc<RefCell<Link>>>,
        bus: Rc<RefCell<Bus>>,
        reg_a: Rc<RefCell<RWRegister>>,
        reg_b: Rc<RefCell<RORegister>>,
    ) -> Rc<RefCell<ALU>> {
        Rc::new(RefCell::new(ALU::new(control_links, bus, reg_a, reg_b)))
    }

    fn init_memory_address_register(
        control_links: HashMap<ControlLine, Rc<RefCell<Link>>>,
        bus: Rc<RefCell<Bus>>,
    ) -> Rc<RefCell<RORegister>> {
        Rc::new(RefCell::new(RORegister::new(
            "Mem. Address Reg.".to_string(),
            WORD_SIZE - OPCODE_SIZE,
            bus,
            BusSelector::LSB,
            ControlLine::MI,
            control_links,
        )))
    }

    fn init_ram(
        control_links: HashMap<ControlLine, Rc<RefCell<Link>>>,
        bus: Rc<RefCell<Bus>>,
        mar: Rc<RefCell<RORegister>>,
        ramdump: Vec<u8>,
    ) -> RAM {
        RAM::new(control_links, bus, mar, &ramdump)
    }

    fn init_instruction_register(
        control_links: HashMap<ControlLine, Rc<RefCell<Link>>>,
        bus: Rc<RefCell<Bus>>,
    ) -> Rc<RefCell<RWRegister>> {
        Rc::new(RefCell::new(RWRegister::new(
            "Instruction Reg.".to_string(),
            OPCODE_SIZE,
            bus,
            BusSelector::HSB,
            ControlLine::II,
            ControlLine::IO,
            control_links,
        )))
    }

    fn init_output_register(
        control_links: HashMap<ControlLine, Rc<RefCell<Link>>>,
        bus: Rc<RefCell<Bus>>,
    ) -> RORegister {
        RORegister::new(
            "Output Register".to_string(),
            WORD_SIZE,
            bus,
            BusSelector::LSB,
            ControlLine::OI,
            control_links,
        )
    }

    fn init_controller(
        control_links: HashMap<ControlLine, Rc<RefCell<Link>>>,
        sequencer: Rc<RefCell<Sequencer>>,
    ) -> Controller {
        Controller::new(control_links, sequencer)
    }

    /// Every clocked module, visited once per pass.
    fn for_each_module(&mut self, f: impl Fn(&mut dyn ClockDriven)) {
        f(&mut self.pc);
        f(&mut *self.mar.borrow_mut());
        f(&mut self.ram);
        f(&mut *self.ir.borrow_mut());
        f(&mut *self.alu.borrow_mut());
        f(&mut *self.reg_a.borrow_mut());
        f(&mut *self.reg_b.borrow_mut());
        f(&mut self.reg_out);
    }

    /// Apply one clock edge.
    ///
    /// Rising: every module drives the bus, then every module latches.
    /// Falling: the step counter moves (it runs on the inverted clock) and
    /// the controller puts the next control word on the lines. If that word
    /// raises HLT, the clock is gated off: no further edge reaches the machine.
    pub fn on_clock_edge(&mut self, rising: bool) {
        if self.halted {
            return;
        }
        if rising {
            self.for_each_module(|m| m.drive_bus());
            self.for_each_module(|m| m.latch());
        } else {
            self.sequencer.borrow_mut().increment_step();
            self.controller.apply_control_word();
            self.halted = self.control_links[&ControlLine::HLT].borrow().get_state();
        }
    }
}
