//! Two-pass assembler for the built-in programmer, using MiniXBVM's syntax.
//!
//! Every line that is not blank or a comment is one word of RAM, in order:
//!
//! ```text
//! LDA vara        ; instruction + operand (a variable or a number)
//! ADD varb
//! OUT             ; instruction without operand
//! HLT
//! vara db 2       ; a variable: one word holding the value 2
//! varb db 5
//! db 0            ; an unnamed word
//! ```
//!
//! Keywords are case-insensitive, `;` starts a comment, numbers are decimal,
//! `0x` hexadecimal or `0b` binary. Pass one collects the variable names and
//! their addresses, pass two emits the words.

use std::collections::HashMap;

use crate::{
    config::{OPCODE_SIZE, RAM_SIZE, WORD_SIZE},
    control::decoder::OpCode,
};

pub const EXAMPLE_ADD: &str = "; 2 + 5 = 7\nLDA vara\nADD varb\nOUT\nHLT\nvara db 2\nvarb db 5\n";
pub const EXAMPLE_SUB: &str = "; 10 - 5 = 5\nLDA 4\nSUB 5\nOUT\nHLT\nvara db 10\nvarb db 5\n";

/// Bits left for the operand of an instruction.
const OPERAND_SIZE: usize = WORD_SIZE - OPCODE_SIZE;

/// One emitted word and the source line it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub value: u8,
    /// 1-based source line.
    pub line: usize,
    pub source: String,
}

/// The program, one word per RAM address from 0.
pub type Program = Vec<Word>;

/// Errors, one message per faulty line ("Line N: ...").
pub type Errors = Vec<String>;

fn operand_count(op: OpCode) -> usize {
    match op {
        OpCode::LDA | OpCode::ADD | OpCode::SUB | OpCode::MUL => 1,
        OpCode::NOP | OpCode::OUT | OpCode::HLT => 0,
    }
}

fn instruction(keyword: &str) -> Option<OpCode> {
    OpCode::ALL.into_iter().find(|op| op.to_string().eq_ignore_ascii_case(keyword))
}

fn parse_number(token: &str) -> Option<usize> {
    let lower = token.to_ascii_lowercase();
    if let Some(hex) = lower.strip_prefix("0x") {
        usize::from_str_radix(hex, 16).ok()
    } else if let Some(bin) = lower.strip_prefix("0b") {
        usize::from_str_radix(bin, 2).ok()
    } else {
        lower.parse().ok()
    }
}

fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Source lines that hold a word: (1-based line number, code without comment).
fn code_lines(source: &str) -> impl Iterator<Item = (usize, &str)> {
    source
        .lines()
        .enumerate()
        .map(|(i, line)| (i + 1, line.split(';').next().unwrap_or("").trim()))
        .filter(|(_, code)| !code.is_empty())
}

pub fn assemble(source: &str) -> Result<Program, Errors> {
    let mut errors = Errors::new();
    let lines: Vec<(usize, &str)> = code_lines(source).collect();
    if lines.len() > RAM_SIZE {
        errors.push(format!("Program is {} words long, RAM only holds {RAM_SIZE}", lines.len()));
    }

    // Pass one: variables (`name db value`), addressed by their position.
    let mut variables = HashMap::new();
    for (address, (line, code)) in lines.iter().enumerate() {
        let tokens: Vec<&str> = code.split_whitespace().collect();
        if instruction(tokens[0]).is_some() || tokens[0].eq_ignore_ascii_case("db") {
            continue;
        }
        let name = tokens[0];
        if !is_identifier(name) {
            errors.push(format!("Line {line}: invalid variable name '{name}'"));
        } else if instruction(name).is_some() || name.eq_ignore_ascii_case("db") {
            errors.push(format!("Line {line}: '{name}' is a reserved keyword"));
        } else if variables.insert(name.to_ascii_lowercase(), address).is_some() {
            errors.push(format!("Line {line}: variable '{name}' is already defined"));
        }
    }

    // Pass two: emit one word per line.
    let mut program = Program::new();
    for (line, code) in lines {
        let tokens: Vec<&str> = code.split_whitespace().collect();
        let word = match instruction(tokens[0]) {
            Some(op) => {
                let operands = &tokens[1..];
                if operands.len() != operand_count(op) {
                    errors.push(format!(
                        "Line {line}: {op} takes {} operand(s), got {}",
                        operand_count(op),
                        operands.len()
                    ));
                    continue;
                }
                let operand = match operands.first() {
                    None => 0,
                    Some(token) => {
                        let value = variables.get(&token.to_ascii_lowercase()).copied().or_else(|| parse_number(token));
                        match value {
                            Some(v) if v < 1 << OPERAND_SIZE => v,
                            Some(v) => {
                                errors.push(format!("Line {line}: operand {v} does not fit in {OPERAND_SIZE} bits"));
                                continue;
                            }
                            None => {
                                errors.push(format!("Line {line}: unknown variable '{token}'"));
                                continue;
                            }
                        }
                    }
                };
                (op.value() << OPERAND_SIZE) | operand
            }
            None => {
                // Variable (its name was checked in pass one), or bare `db value`.
                let data = if tokens[0].eq_ignore_ascii_case("db") { &tokens[..] } else { &tokens[1..] };
                match data {
                    [kind, value] if kind.eq_ignore_ascii_case("db") => match parse_number(value) {
                        Some(v) if v < 1 << WORD_SIZE => v,
                        Some(v) => {
                            errors.push(format!("Line {line}: value {v} does not fit in {WORD_SIZE} bits"));
                            continue;
                        }
                        None => {
                            errors.push(format!("Line {line}: invalid number '{value}'"));
                            continue;
                        }
                    },
                    [kind, ..] if kind.eq_ignore_ascii_case("db") => {
                        errors.push(format!("Line {line}: expected 'name db value'"));
                        continue;
                    }
                    _ => {
                        errors.push(format!("Line {line}: unknown instruction '{}'", tokens[0]));
                        continue;
                    }
                }
            }
        };
        program.push(Word { value: word as u8, line, source: code.to_string() });
    }

    if errors.is_empty() { Ok(program) } else { Err(errors) }
}

/// Source for a RAM image, so the programmer starts with the loaded program:
/// instructions up to the first HLT, data words (`db`) after it. Trailing
/// zero words are left out.
pub fn disassemble(bytes: &[u8]) -> String {
    let len = bytes.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
    let mut halted = false;
    let mut out = String::new();
    for &byte in &bytes[..len.min(RAM_SIZE)] {
        let op = OpCode::from_value((byte >> OPERAND_SIZE) as usize);
        match op {
            Some(op) if !halted => {
                if operand_count(op) == 1 {
                    out += &format!("{op} {}\n", byte & ((1 << OPERAND_SIZE) - 1));
                } else {
                    out += &format!("{op}\n");
                }
                halted = op == OpCode::HLT;
            }
            _ => out += &format!("db {byte}\n"),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(source: &str) -> Vec<u8> {
        assemble(source).expect("assembles").iter().map(|w| w.value).collect()
    }

    #[test]
    fn examples() {
        assert_eq!(bytes(EXAMPLE_ADD), [0x14, 0x25, 0x50, 0xF0, 2, 5]);
        assert_eq!(bytes(EXAMPLE_SUB), [0x14, 0x35, 0x50, 0xF0, 10, 5]);
    }

    #[test]
    fn syntax() {
        assert_eq!(bytes("lda X ; comment\n\n  hlt\nx DB 0x2A\n"), [0x12, 0xF0, 0x2A]);
        assert_eq!(bytes("LDA 0b1111\nNOP\n"), [0x1F, 0x00]);
    }

    #[test]
    fn errors() {
        let errors = assemble("LDA\nADD nope\nOUT 3\nFOO\nv db 300\nLDA 16\n").unwrap_err();
        assert_eq!(
            errors,
            [
                "Line 1: LDA takes 1 operand(s), got 0",
                "Line 2: unknown variable 'nope'",
                "Line 3: OUT takes 0 operand(s), got 1",
                "Line 4: unknown instruction 'FOO'",
                "Line 5: value 300 does not fit in 8 bits",
                "Line 6: operand 16 does not fit in 4 bits",
            ]
        );
        assert!(assemble(&"NOP\n".repeat(17)).is_err());
    }

    #[test]
    fn disassembly_round_trips() {
        let program = [0x1E, 0x2F, 0x50, 0xF0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 28, 14];
        assert_eq!(bytes(&disassemble(&program)), program);
    }
}
