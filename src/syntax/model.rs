use std::collections::{HashMap, HashSet};

use crate::{Error, Operation};

pub(crate) struct Statement {
    pub(crate) line: usize,
    pub(crate) command: Command,
}

pub(crate) enum Command {
    Declare(Vec<(String, Option<usize>)>),
    Assign(String, Expression),
    ArrayAssign(String, Expression, Expression),
    FindArray(String, String, Operand),
    Update(String, Arithmetic, Expression),
    ReadText(String, Operand),
    Position(Operand, Operand),
    Write(Vec<Operand>),
    Clear,
    Message(Vec<Operand>),
    Wait(Vec<Operand>),
    Host(Operation, Vec<Operand>),
    HostAssign(String, Operation, Vec<Operand>),
    HostBlock(Operation, Vec<Operand>, Vec<Vec<Operand>>),
    CreateResources(Operation, Vec<(String, Operand)>),
    Database(Operation, Vec<Operand>),
    DatabaseFieldAssign(String, String, Expression),
    SaveMemories(Operand),
    LoadMemories(Operand),
    LoadProgram(Operand),
    RemoveMemory(String),
    ReorganizeMemories,
    If(Condition, usize),
    Jump(usize),
    Call(usize),
    RoutineStart,
    Return,
    EndProgram,
    EndWindow,
}

#[derive(Clone, PartialEq)]
pub(crate) enum Value {
    Text(String),
    Number(f64),
    Logic(bool),
    Object(String),
    Sound(String),
    Color(u8, u8, u8),
    Array(Vec<Option<Value>>),
}

impl Value {
    pub(crate) fn number(&self) -> Result<f64, String> {
        match self {
            Self::Number(number) if number.is_finite() => Ok(*number),
            _ => Err("expected a numeric value".into()),
        }
    }

    pub(crate) fn text(&self) -> String {
        match self {
            Self::Text(text) => text.clone(),
            Self::Number(number) => {
                let mut text = number.to_string();
                if let Some(decimal) = text.find('.') {
                    text.replace_range(decimal..=decimal, ",");
                }
                text
            },
            Self::Logic(true) => "SIM".into(),
            Self::Logic(false) => "NAO".into(),
            Self::Object(key) | Self::Sound(key) => key.clone(),
            Self::Color(r, g, b) => format!("#{r:02X}{g:02X}{b:02X}"),
            Self::Array(_) => "[matriz]".into(),
        }
    }

    pub(crate) fn index(&self) -> Result<usize, String> {
        let number = self.number()?;
        if number < 0.0 || number.fract() != 0.0 || number > usize::MAX as f64 {
            return Err("array index must be a nonnegative integer".into());
        }
        Ok(number as usize)
    }
}

pub(crate) enum Atom {
    Literal(Value),
    Memory(String),
    OutputName(String, String),
    IndexedMemory(String, Box<Expression>),
    DatabaseField(String, String),
    Reserved(String),
    Builtin(String, Vec<Operand>),
}

pub(crate) struct Operand {
    pub(crate) value: Atom,
    pub(crate) decimal: Option<f64>,
    pub(crate) name: Option<String>,
}

#[derive(Clone, Copy)]
pub(crate) enum Arithmetic {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
}

pub(crate) struct Product {
    pub(crate) first: Operand,
    pub(crate) rest: Vec<(Arithmetic, Operand)>,
}

pub(crate) struct Expression {
    pub(crate) first: Product,
    pub(crate) rest: Vec<(Arithmetic, Product)>,
}

#[derive(Clone, Copy)]
pub(crate) enum Comparison {
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
}

pub(crate) struct Predicate {
    pub(crate) left: Operand,
    pub(crate) operator: Comparison,
    pub(crate) right: Operand,
}

// Disjunction of conjunctions, with E binding more tightly than OU.
pub(crate) type Condition = Vec<Vec<Predicate>>;

#[cfg(test)]
mod number_text_tests {
    use super::Value;

    #[test]
    fn decimal_separator_matches_the_display_format() {
        for number in [0.0, -0.0, 123.5, -0.0125, 1e-20, 1e30] {
            assert_eq!(Value::Number(number).text(), number.to_string().replace('.', ","));
        }
    }
}
