use super::*;

pub(super) fn execute(command: &Command, line: usize, state: &mut State<'_>) -> Result<(), Error> {
    let host = &mut *state.host;
    let window = &mut *state.window;
    let memories = &mut *state.memories;
    let databases = &mut *state.databases;
    let error = |message| Error {
        line,
        message,
        stopped: false,
    };
    match command {
        Command::SaveMemories(path) => {
            let path = evaluate_operand(path, &memories, &databases, host, &window)
                .map_err(error)?
                .text();
            let snapshot = memories
                .iter()
                .filter(|(name, _)| name.as_str() != "RETORNO")
                .map(|(name, value)| (name.clone(), to_host_memory(value.clone())))
                .collect();
            host.save_memories(&path, &snapshot)
                .map_err(|cause| Error::from_io(line, "GravaMemoria", cause))?;
        }
        Command::LoadMemories(path) => {
            let path = evaluate_operand(path, &memories, &databases, host, &window)
                .map_err(error)?
                .text();
            if let Some(snapshot) = host
                .load_memories(&path)
                .map_err(|cause| Error::from_io(line, "CarregaMemoria", cause))?
            {
                for (name, value) in snapshot {
                    let name = name.to_ascii_uppercase();
                    if name == "RETORNO" {
                        continue;
                    }
                    memories.insert(name, from_host_memory(value).map_err(error)?);
                }
            }
        }
        _ => unreachable!("unexpected command for persistence execution"),
    }
    Ok(())
}
