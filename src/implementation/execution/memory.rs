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
        Command::Declare(names) => {
            for (name, size) in names {
                if memories.contains_key(name) {
                    continue;
                }
                if size.is_some_and(|size| size > crate::MAX_ALLOCATION_ELEMENTS) {
                    return Err(error(format!(
                        "array '{name}' exceeds the one-million-element limit"
                    )));
                }
                let value = match size {
                    Some(size) => {
                        let mut values = Vec::new();
                        values.try_reserve_exact(*size).map_err(|cause| {
                            error(format!("cannot allocate array '{name}': {cause}"))
                        })?;
                        values.resize_with(*size, || Some(Value::Text(String::new())));
                        Value::Array(values)
                    }
                    None => Value::Text(String::new()),
                };
                memories.entry(name.clone()).or_insert(value);
            }
        }
        Command::Assign(name, expression) => {
            let value =
                evaluate(expression, &memories, &databases, host, &window).map_err(error)?;
            set_memory(memories, name, value).map_err(error)?;
        }
        Command::ArrayAssign(name, index, expression) => {
            let index = evaluate(index, &memories, &databases, host, &window)
                .and_then(|value| value.index())
                .map_err(error)?;
            let value =
                evaluate(expression, &memories, &databases, host, &window).map_err(error)?;
            let Some(Value::Array(items)) = memories.get_mut(name) else {
                return Err(error("indexed assignment requires an array memory".into()));
            };
            let Some(slot) = items.get_mut(index) else {
                return Err(error(format!("array index {index} is out of range")));
            };
            *slot = Some(value);
        }
        Command::FindArray(destination, name, target) => {
            let target =
                evaluate_operand(target, &memories, &databases, host, &window).map_err(error)?;
            let result = match memories.get(name) {
                Some(Value::Array(items)) => {
                    let empty = Value::Text(String::new());
                    items
                        .iter()
                        .position(|value| value.as_ref().unwrap_or(&empty) == &target)
                        .map_or(-1.0, |index| index as f64)
                }
                Some(_) => return Err(error(format!("{name} is not an array memory"))),
                None => return Err(error(format!("unknown matrix {name}"))),
            };
            set_memory(memories, destination, Value::Number(result)).map_err(error)?;
        }
        Command::Update(name, operator, expression) => {
            let right =
                evaluate(expression, &memories, &databases, host, &window).map_err(error)?;
            let left = memories
                .get(name)
                .ok_or_else(|| error(format!("unknown memory {name}")))?;
            let value = calculate(left, *operator, &right).map_err(error)?;
            set_memory(memories, name, value).map_err(error)?;
        }
        Command::RemoveMemory(name) => {
            if name == "RETORNO" || memories.remove(name).is_none() {
                return Err(error(format!("cannot remove memory {name}")));
            }
        }
        Command::ReorganizeMemories => {
            // Named memories have no positional storage table to compact.
        }
        _ => unreachable!("unexpected command for memory execution"),
    }
    Ok(())
}
