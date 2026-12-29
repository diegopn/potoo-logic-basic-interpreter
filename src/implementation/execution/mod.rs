use super::*;

mod cleanup;
mod host;
mod interface;
mod memory;
mod persistence;
mod records;

pub(super) use cleanup::close_open_databases;
pub(super) use records::{blank_record, build_record, normalize_record};

const MAX_LOADED_PROGRAM_DEPTH: usize = 64;

enum ProgramSource<'a> {
    Root(&'a [syntax::Statement]),
    Loaded {
        path: String,
        statements: Vec<syntax::Statement>,
    },
}

impl ProgramSource<'_> {
    fn statements(&self) -> &[syntax::Statement] {
        match self {
            Self::Root(statements) => statements,
            Self::Loaded { statements, .. } => statements,
        }
    }

    fn path(&self) -> Option<&str> {
        match self {
            Self::Root(_) => None,
            Self::Loaded { path, .. } => Some(path),
        }
    }
}

struct ProgramFrame<'a> {
    source: ProgramSource<'a>,
    current: usize,
    returns: Vec<usize>,
}

struct State<'a> {
    host: &'a mut dyn Host,
    window: &'a mut Window,
    memories: &'a mut Memories,
    databases: &'a mut Databases,
}

pub(super) fn execute_program(
    program: &[syntax::Statement],
    host: &mut dyn Host,
    window: &mut Window,
    memories: &mut Memories,
    databases: &mut Databases,
) -> Result<bool, Error> {
    let mut state = State {
        host,
        window,
        memories,
        databases,
    };
    let mut frames = vec![ProgramFrame {
        source: ProgramSource::Root(program),
        current: 0,
        returns: Vec::new(),
    }];
    while !frames.is_empty() {
        let depth = frames.len();
        let frame = frames.last_mut().expect("an active program frame exists");
        let Some(statement) = frame.source.statements().get(frame.current) else {
            frames.pop();
            continue;
        };
        let line = statement.line;
        let error = |message| Error {
            line,
            message,
            stopped: false,
        };
        state
            .host
            .checkpoint_source(frame.source.path(), line)
            .map_err(|cause| Error::from_io(line, "execution checkpoint", cause))?;
        frame.current += 1;
        match &statement.command {
            Command::Declare(..)
            | Command::Assign(..)
            | Command::ArrayAssign(..)
            | Command::FindArray(..)
            | Command::Update(..)
            | Command::RemoveMemory(..)
            | Command::ReorganizeMemories => memory::execute(&statement.command, line, &mut state)?,
            Command::ReadText(..)
            | Command::Position(..)
            | Command::Write(..)
            | Command::Clear
            | Command::Message(..)
            | Command::Wait(..) => interface::execute(&statement.command, line, &mut state)?,
            Command::Host(..)
            | Command::HostAssign(..)
            | Command::HostBlock(..)
            | Command::CreateResources(..)
            | Command::Database(..)
            | Command::DatabaseFieldAssign(..) => {
                host::execute(&statement.command, line, &mut state)?
            }
            Command::SaveMemories(..) | Command::LoadMemories(..) => {
                persistence::execute(&statement.command, line, &mut state)?
            }
            Command::LoadProgram(path) => {
                if depth >= MAX_LOADED_PROGRAM_DEPTH {
                    return Err(error(
                        "CarregaPrograma: limite de aninhamento excedido".into(),
                    ));
                }
                let path = evaluate_operand_text(
                    path,
                    &*state.memories,
                    &*state.databases,
                    &mut *state.host,
                    &*state.window,
                )
                .map_err(error)?
                .into_owned();
                let source = state
                    .host
                    .load_program(&path)
                    .map_err(|cause| Error::from_io(line, "CarregaPrograma", cause))?;
                let loaded =
                    syntax::parse_with_memories(&source, state.memories.keys().cloned().collect())
                        .map_err(|cause| error(format!("CarregaPrograma: {cause}")))?;
                frames.push(ProgramFrame {
                    source: ProgramSource::Loaded {
                        path,
                        statements: loaded,
                    },
                    current: 0,
                    returns: Vec::new(),
                });
            }
            Command::If(condition, otherwise) => {
                if !check(
                    condition,
                    &*state.memories,
                    &*state.databases,
                    &mut *state.host,
                    &*state.window,
                )
                .map_err(error)?
                {
                    frame.current = *otherwise;
                }
            }
            Command::Jump(destination) => frame.current = *destination,
            Command::Call(destination) => {
                frame.returns.push(frame.current);
                frame.current = *destination;
            }
            Command::RoutineStart => {}
            Command::Return => {
                frame.current = frame
                    .returns
                    .pop()
                    .ok_or_else(|| error("Retorne without an active routine".into()))?;
            }
            Command::EndProgram => {
                frames.pop();
            }
            Command::EndWindow => return Ok(false),
        }
    }
    Ok(true)
}

fn set_memory(memories: &mut Memories, name: &str, value: Value) -> Result<(), String> {
    let memory = memories
        .get_mut(name)
        .ok_or_else(|| format!("unknown memory {name}"))?;
    *memory = value;
    Ok(())
}
