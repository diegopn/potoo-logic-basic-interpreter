#![forbid(unsafe_code)]

//! Execute programs in the documented subset of Logic Basic 7.0.

mod host;
mod syntax;
mod window;

// Bound individual allocations before touching memory reserved by the operating system.
const MAX_ALLOCATION_ELEMENTS: usize = 1_000_000;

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
    mod execution;
    use execution::{
        blank_record, build_record, close_open_databases, execute_program, normalize_record,
    };
    include!("implementation/database.rs");
    include!("implementation/evaluation.rs");
}

pub use implementation::*;
