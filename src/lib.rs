#![forbid(unsafe_code)]

//! Execute programs in the documented subset of Logic Basic 7.0.

mod host;
mod syntax;
mod window;

pub use host::{
    Argument as HostArgument, Host, Memory as HostMemory, Operation, Record, Records, Request,
    Snapshot, Value as HostValue,
};
pub use window::Window;

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::io;

use syntax::{Arithmetic, Command, Comparison, Condition, Expression, Operand, Value};

mod implementation {
    use super::*;

    include!("implementation/api.rs");
    include!("implementation/execution.rs");
    include!("implementation/database.rs");
    include!("implementation/evaluation.rs");
}

pub use implementation::*;
