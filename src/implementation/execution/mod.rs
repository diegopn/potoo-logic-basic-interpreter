use super::*;

mod cleanup;
mod host;
mod interface;
mod memory;
mod persistence;
mod records;

pub(super) use cleanup::close_open_databases;
pub(super) use records::{blank_record, build_record, normalize_record};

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
    let mut current = 0;
    let mut returns = Vec::new();
    while let Some(statement) = program.get(current) {
        let line = statement.line;
        let error = |message| Error {
            line,
            message,
            stopped: false,
        };
        state
            .host
            .checkpoint(line)
            .map_err(|cause| Error::from_io(line, "execution checkpoint", cause))?;
        current += 1;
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
                let loaded = syntax::parse(&source)
                    .map_err(|cause| error(format!("CarregaPrograma: {cause}")))?;
                if !execute_program(
                    &loaded,
                    &mut *state.host,
                    &mut *state.window,
                    &mut *state.memories,
                    &mut *state.databases,
                )? {
                    return Ok(false);
                }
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
                    current = *otherwise;
                }
            }
            Command::Jump(destination) => current = *destination,
            Command::Call(destination) => {
                returns.push(current);
                current = *destination;
            }
            Command::RoutineStart => {}
            Command::Return => {
                current = returns
                    .pop()
                    .ok_or_else(|| error("Retorne without an active routine".into()))?;
            }
            Command::EndProgram => break,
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
