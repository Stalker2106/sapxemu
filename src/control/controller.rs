use std::{cell::RefCell, collections::HashMap, rc::Rc};

use crate::{control::{control::ControlLine, sequencer::Sequencer}, link::Link};

// Controller
pub struct Controller {
    sequencer: Rc<RefCell<Sequencer>>,
    /// Lines raised by the current control word.
    active: Vec<ControlLine>,
    // Links
    pub control_links: HashMap<ControlLine, Rc<RefCell<Link>>>
}

impl Controller {
    pub fn new(
        control_links: HashMap<ControlLine, Rc<RefCell<Link>>>,
        sequencer: Rc<RefCell<Sequencer>>
    ) -> Self {
        for (_line, link) in &control_links {
            link.borrow_mut().add_endpoint("CONTROLLER".to_string());
        }
        Self {
            sequencer,
            active: Vec::new(),
            control_links
        }
    }

    pub fn drive_step_controls(&mut self, microcode_step: Vec<ControlLine>, state: bool) {
        for control in microcode_step {
            self.control_links[&control].borrow_mut().set_endpoint("CONTROLLER".to_string(), state);
        }
    }

    /// Put the ROM word for the current opcode and step on the control lines.
    ///
    /// Called at power-on and after every falling edge (when the step counter
    /// moves), like the EEPROM outputs settling during the low half of the
    /// clock: the lines are stable before the next rising edge and stay up
    /// until the next falling edge.
    pub fn apply_control_word(&mut self) {
        let previous = std::mem::take(&mut self.active);
        self.drive_step_controls(previous, false);
        let step_controls = self.sequencer.borrow().get_current_step_controls();
        self.active = step_controls.clone();
        self.drive_step_controls(step_controls, true);
    }
}
