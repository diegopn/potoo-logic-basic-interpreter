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
        Command::Host(operation, values) => {
            let arguments: Vec<_> = values
                .iter()
                .map(|operand| {
                    evaluate_operand(operand, &memories, &databases, host, &window).map(|value| {
                        HostArgument {
                            name: operand.name.clone(),
                            value: to_host_value(value),
                        }
                    })
                })
                .collect::<Result<_, _>>()
                .map_err(error)?;
            let mut configured_window = None;
            if *operation == Operation::ConfigureWindow {
                if let Some((rows, columns)) = window_resolution(&arguments).map_err(error)? {
                    let mut resized = window.clone();
                    resized.resize(rows, columns).map_err(error)?;
                    configured_window = Some(resized);
                }
            }
            let request_window = configured_window.as_ref().unwrap_or(window);
            host.request(Request {
                operation: *operation,
                arguments: &arguments,
                rows: &[],
                window: request_window,
            })
            .map_err(|cause| Error::from_io(line, &format!("{operation:?}"), cause))?;
            if let Some(resized) = configured_window {
                *window = resized;
                host.window_changed(window)
                    .map_err(|cause| Error::from_io(line, "Janela", cause))?;
            }
        }
        Command::HostAssign(destination, operation, values) => {
            let arguments: Vec<_> = values
                .iter()
                .map(|operand| {
                    evaluate_operand(operand, &memories, &databases, host, &window).map(|value| {
                        HostArgument {
                            name: operand.name.clone(),
                            value: to_host_value(value),
                        }
                    })
                })
                .collect::<Result<_, _>>()
                .map_err(error)?;
            let value = host
                .request(Request {
                    operation: *operation,
                    arguments: &arguments,
                    rows: &[],
                    window: &window,
                })
                .map_err(|cause| Error::from_io(line, &format!("{operation:?}"), cause))?
                .ok_or_else(|| error(format!("{operation:?} did not return a value")))?;
            set_memory(
                memories,
                destination,
                from_host_value(value).map_err(error)?,
            )
            .map_err(error)?;
        }
        Command::HostBlock(operation, header, rows) => {
            let arguments: Vec<_> = header
                .iter()
                .map(|operand| {
                    evaluate_operand(operand, &memories, &databases, host, &window).map(|value| {
                        HostArgument {
                            name: operand.name.clone(),
                            value: to_host_value(value),
                        }
                    })
                })
                .collect::<Result<_, _>>()
                .map_err(error)?;
            let rows: Vec<Vec<_>> = rows
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|operand| {
                            evaluate_operand(operand, &memories, &databases, host, &window).map(
                                |value| HostArgument {
                                    name: operand.name.clone(),
                                    value: to_host_value(value),
                                },
                            )
                        })
                        .collect::<Result<_, _>>()
                })
                .collect::<Result<_, _>>()
                .map_err(error)?;
            if *operation == Operation::Buttons
                && matches!(
                    arguments.as_slice(),
                    [HostArgument {
                        value: HostValue::Text(kind),
                        ..
                    }] if kind.eq_ignore_ascii_case("ESPECIAL")
                )
            {
                for row in &rows {
                    let button_type = row
                        .get(3)
                        .ok_or_else(|| error("Botao Especial requires a button type".into()))?
                        .value
                        .number()
                        .map_err(error)?;
                    if button_type.fract() != 0.0 || !(1.0..=9.0).contains(&button_type) {
                        return Err(error(
                            "Botao Especial type must be an integer from 1 to 9".into(),
                        ));
                    }
                }
            }
            if *operation == Operation::DatabaseDefine {
                if arguments.len() != 2 {
                    return Err(error("BD requires a name and data directory".into()));
                }
                let name = arguments
                    .first()
                    .ok_or_else(|| error("BD requires a name".into()))?
                    .value
                    .text()
                    .to_ascii_uppercase();
                if name.is_empty() {
                    return Err(error("BD requires a nonempty name".into()));
                }
                let directory = arguments
                    .get(1)
                    .ok_or_else(|| error("BD requires a data directory".into()))?
                    .value
                    .text();
                let fields = rows
                    .iter()
                    .map(|row| {
                        if row.len() != 2 {
                            return Err(error("BD field rows need a name and width".into()));
                        }
                        let name = row
                            .first()
                            .ok_or_else(|| error("BD field requires a name".into()))?
                            .value
                            .text();
                        let size = row
                            .get(1)
                            .ok_or_else(|| error("BD field requires a width".into()))?
                            .value
                            .number()
                            .map_err(error)?;
                        if size < 1.0 || size.fract() != 0.0 || size > usize::MAX as f64 {
                            return Err(error("BD field width must be a positive integer".into()));
                        }
                        Ok((name, size as usize))
                    })
                    .collect::<Result<Vec<_>, Error>>()?;
                let mut field_names = HashSet::new();
                if fields.iter().any(|(field, _)| {
                    field.trim().is_empty() || !field_names.insert(field.to_ascii_uppercase())
                }) {
                    return Err(error("BD field names must be nonempty and unique".into()));
                }
                if databases.contains_key(&name) {
                    return Err(error(format!("duplicate database {name}")));
                }
                let current = blank_record(&fields);
                databases.insert(
                    name,
                    Database {
                        directory,
                        fields,
                        file: None,
                        records: None,
                        order: None,
                        view: Default::default(),
                        current,
                    },
                );
                return Ok(());
            }
            let response = host
                .request(Request {
                    operation: *operation,
                    arguments: &arguments,
                    rows: &rows,
                    window: &window,
                })
                .map_err(|cause| Error::from_io(line, &format!("{operation:?}"), cause))?;
            if *operation == Operation::Menu {
                let Some(HostValue::Text(selected)) = response else {
                    return Err(error("Menu did not return the selected text".into()));
                };
                set_memory(memories, "RETORNO", Value::Text(selected)).map_err(error)?;
            } else if let Some(value) = response {
                set_memory(memories, "RETORNO", from_host_value(value).map_err(error)?)
                    .map_err(error)?;
            }
        }
        Command::CreateResources(operation, resources) => {
            for (memory, path) in resources {
                let path = evaluate_operand_text(path, &memories, &databases, host, &window)
                    .map_err(error)?
                    .into_owned();
                let arguments = [
                    HostArgument {
                        name: None,
                        value: HostValue::Text(memory.clone()),
                    },
                    HostArgument {
                        name: None,
                        value: HostValue::Text(path),
                    },
                ];
                let result = host
                    .request(Request {
                        operation: *operation,
                        arguments: &arguments,
                        rows: &[],
                        window: &window,
                    })
                    .map_err(|cause| Error::from_io(line, &format!("{operation:?}"), cause))?;
                let value = match (operation, result) {
                    (Operation::CreateObject, Some(HostValue::Object(key))) => Value::Object(key),
                    (Operation::CreateSound, Some(HostValue::Sound(key))) => Value::Sound(key),
                    (Operation::CreateObject, Some(value)) => {
                        return Err(error(format!(
                            "object creation returned unexpected value {value:?}"
                        )));
                    }
                    (Operation::CreateSound, Some(value)) => {
                        return Err(error(format!(
                            "sound creation returned unexpected value {value:?}"
                        )));
                    }
                    (Operation::CreateObject, None) => Value::Object(memory.clone()),
                    (Operation::CreateSound, None) => Value::Sound(memory.clone()),
                    _ => return Err(error("invalid resource creation operation".into())),
                };
                set_memory(memories, memory, value).map_err(error)?;
            }
        }
        Command::Database(operation, operands) => {
            let arguments = operands
                .iter()
                .map(|operand| evaluate_operand(operand, &memories, &databases, host, &window))
                .collect::<Result<Vec<_>, _>>()
                .map_err(error)?;
            execute_database(*operation, &arguments, databases, host, &window).map_err(error)?;
        }
        Command::DatabaseFieldAssign(database, field, expression) => {
            let value =
                evaluate(expression, &memories, &databases, host, &window).map_err(error)?;
            let table = databases
                .get_mut(database)
                .ok_or_else(|| error(format!("unknown database {database}")))?;
            let canonical = table
                .fields
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(field))
                .map(|(name, _)| name.clone())
                .ok_or_else(|| error(format!("unknown field {database}.{field}")))?;
            table.current.insert(canonical, to_host_value(value));
        }
        _ => unreachable!("unexpected command for host execution"),
    }
    Ok(())
}

fn window_resolution(arguments: &[HostArgument]) -> Result<Option<(usize, usize)>, String> {
    let resolution: Vec<_> = arguments
        .iter()
        .filter(|argument| {
            argument
                .name
                .as_deref()
                .is_some_and(|name| name.eq_ignore_ascii_case("RESOLUCAO"))
        })
        .collect();
    if resolution.is_empty() {
        return Ok(None);
    }
    if resolution.len() != 2 {
        return Err("Janela Resolucao requires a row and column count".into());
    }
    let dimension = |argument: &HostArgument, name: &str| -> Result<usize, String> {
        let value = argument.value.number()?;
        if value < 1.0 || value.fract() != 0.0 || value >= usize::MAX as f64 {
            return Err(format!(
                "Janela Resolucao {name} must be a positive integer"
            ));
        }
        Ok(value as usize)
    };
    Ok(Some((
        dimension(resolution[0], "rows")?,
        dimension(resolution[1], "columns")?,
    )))
}
