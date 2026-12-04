fn execute_program(
    program: &[syntax::Statement],
    host: &mut dyn Host,
    window: &mut Window,
    memories: &mut Memories,
    databases: &mut Databases,
) -> Result<bool, Error> {
    let mut current = 0;
    let mut returns = Vec::new();
    while let Some(statement) = program.get(current) {
        let error = |message| Error {
            line: statement.line,
            message,
            stopped: false,
        };
        host.checkpoint(statement.line)
            .map_err(|cause| Error::from_io(statement.line, "execution checkpoint", cause))?;
        current += 1;
        match &statement.command {
            Command::Declare(names) => {
                for (name, size) in names {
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
                    memories.insert(name.clone(), value);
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
                let target = evaluate_operand(target, &memories, &databases, host, &window)
                    .map_err(error)?;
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
            Command::ReadText(name, prompt) => {
                let prompt = evaluate_operand(prompt, &memories, &databases, host, &window)
                    .map_err(error)?
                    .text();
                let arguments = [HostArgument {
                    name: None,
                    value: HostValue::Text(prompt),
                }];
                let response = host
                    .request(Request {
                        operation: Operation::InputText,
                        arguments: &arguments,
                        rows: &[],
                        window: &window,
                    })
                    .map_err(|cause| Error::from_io(statement.line, "EntraTexto", cause))?;
                let Some(HostValue::Text(text)) = response else {
                    return Err(error("EntraTexto did not return text".into()));
                };
                set_memory(memories, name, Value::Text(text)).map_err(error)?;
            }
            Command::Position(row, column) => {
                let row =
                    evaluate_operand(row, &memories, &databases, host, &window).map_err(error)?;
                let column = evaluate_operand(column, &memories, &databases, host, &window)
                    .map_err(error)?;
                window
                    .position(
                        row.number().map_err(error)?,
                        column.number().map_err(error)?,
                    )
                    .map_err(error)?;
                host.window_changed(&window)
                    .map_err(|cause| Error::from_io(statement.line, "Posicione", cause))?;
            }
            Command::Write(items) => {
                let text: String = items
                    .iter()
                    .map(|item| {
                        evaluate_operand(item, &memories, &databases, host, &window)
                            .map(|value| value.text())
                    })
                    .collect::<Result<_, _>>()
                    .map_err(error)?;
                window.write(&text);
                host.window_changed(&window)
                    .map_err(|cause| Error::from_io(statement.line, "Escreva", cause))?;
            }
            Command::Clear => {
                window.clear();
                host.window_changed(&window)
                    .map_err(|cause| Error::from_io(statement.line, "LimpaJanela", cause))?;
            }
            Command::Message(values) => {
                let message: String = values
                    .iter()
                    .map(|value| {
                        evaluate_operand(value, &memories, &databases, host, &window)
                            .map(|value| value.text())
                    })
                    .collect::<Result<_, _>>()
                    .map_err(error)?;
                let arguments = [HostArgument {
                    name: None,
                    value: HostValue::Text(message),
                }];
                host.request(Request {
                    operation: Operation::Message,
                    arguments: &arguments,
                    rows: &[],
                    window: &window,
                })
                .map_err(|cause| Error::from_io(statement.line, "Mensagem", cause))?;
            }
            Command::Wait(values) => {
                let target = values.first().map(|operand| &operand.value);
                let (operation, destination) = match target {
                    None => (Operation::WaitKey, None),
                    Some(syntax::Atom::Memory(name)) => {
                        if matches!(memories.get(name), Some(Value::Array(_))) {
                            return Err(error(
                                "Aguarde key destination must be a scalar memory".into(),
                            ));
                        }
                        (Operation::WaitKey, Some(name.as_str()))
                    }
                    Some(syntax::Atom::Literal(Value::Number(_))) => (Operation::WaitSeconds, None),
                    Some(syntax::Atom::Literal(Value::Text(kind)))
                        if kind.eq_ignore_ascii_case("CLIQUEOBJETO") =>
                    {
                        (Operation::WaitObject, None)
                    }
                    Some(syntax::Atom::Literal(Value::Text(kind)))
                        if kind.eq_ignore_ascii_case("CLIQUEBOTAO") =>
                    {
                        (Operation::WaitButton, None)
                    }
                    _ => {
                        return Err(error(
                            "Aguarde expects a key memory, seconds, CliqueObjeto, or CliqueBotao"
                                .into(),
                        ));
                    }
                };
                let arguments = if operation == Operation::WaitSeconds {
                    let value = evaluate_operand(
                        values
                            .first()
                            .ok_or_else(|| error("Aguarde requires seconds".into()))?,
                        &memories,
                        &databases,
                        host,
                        &window,
                    )
                    .map_err(error)?;
                    let seconds = value.number().map_err(error)?;
                    if seconds < 0.0 {
                        return Err(error(
                            "Aguarde seconds must be finite and nonnegative".into(),
                        ));
                    }
                    vec![HostArgument {
                        name: None,
                        value: to_host_value(value),
                    }]
                } else {
                    Vec::new()
                };
                let result = host
                    .request(Request {
                        operation,
                        arguments: &arguments,
                        rows: &[],
                        window: &window,
                    })
                    .map_err(|cause| Error::from_io(statement.line, "Aguarde", cause))?;
                match operation {
                    Operation::WaitKey if destination.is_some() => {
                        let Some(HostValue::Text(value)) = result else {
                            return Err(error("Aguarde key wait did not return text".into()));
                        };
                        set_memory(
                            memories,
                            destination.ok_or_else(|| error("missing key destination".into()))?,
                            Value::Text(value),
                        )
                        .map_err(error)?;
                    }
                    Operation::WaitObject | Operation::WaitButton => {
                        let Some(HostValue::Text(value)) = result else {
                            return Err(error("Aguarde click wait did not return text".into()));
                        };
                        set_memory(memories, "RETORNO", Value::Text(value)).map_err(error)?;
                    }
                    _ => {}
                }
            }
            Command::Host(operation, values) => {
                let arguments: Vec<_> = values
                    .iter()
                    .map(|operand| {
                        evaluate_operand(operand, &memories, &databases, host, &window).map(
                            |value| HostArgument {
                                name: operand.name.clone(),
                                value: to_host_value(value),
                            },
                        )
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
                .map_err(|cause| {
                    Error::from_io(statement.line, &format!("{operation:?}"), cause)
                })?;
                if let Some(resized) = configured_window {
                    *window = resized;
                    host.window_changed(window)
                        .map_err(|cause| Error::from_io(statement.line, "Janela", cause))?;
                }
            }
            Command::HostAssign(destination, operation, values) => {
                let arguments: Vec<_> = values
                    .iter()
                    .map(|operand| {
                        evaluate_operand(operand, &memories, &databases, host, &window).map(
                            |value| HostArgument {
                                name: operand.name.clone(),
                                value: to_host_value(value),
                            },
                        )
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
                    .map_err(|cause| {
                        Error::from_io(statement.line, &format!("{operation:?}"), cause)
                    })?
                    .ok_or_else(|| error(format!("{operation:?} did not return a value")))?;
                set_memory(memories, destination, from_host_value(value)).map_err(error)?;
            }
            Command::HostBlock(operation, header, rows) => {
                let arguments: Vec<_> = header
                    .iter()
                    .map(|operand| {
                        evaluate_operand(operand, &memories, &databases, host, &window).map(
                            |value| HostArgument {
                                name: operand.name.clone(),
                                value: to_host_value(value),
                            },
                        )
                    })
                    .collect::<Result<_, _>>()
                    .map_err(error)?;
                let rows: Vec<Vec<_>> =
                    rows.iter()
                        .map(|row| {
                            row.iter()
                                .map(|operand| {
                                    evaluate_operand(operand, &memories, &databases, host, &window)
                                        .map(|value| HostArgument {
                                            name: operand.name.clone(),
                                            value: to_host_value(value),
                                        })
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
                                return Err(error(
                                    "BD field width must be a positive integer".into(),
                                ));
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
                            current,
                        },
                    );
                    continue;
                }
                let response = host
                    .request(Request {
                        operation: *operation,
                        arguments: &arguments,
                        rows: &rows,
                        window: &window,
                    })
                    .map_err(|cause| error(format!("{operation:?}: {cause}")))?;
                if *operation == Operation::Menu {
                    let Some(HostValue::Text(selected)) = response else {
                        return Err(error("Menu did not return the selected text".into()));
                    };
                    set_memory(memories, "RETORNO", Value::Text(selected)).map_err(error)?;
                } else if let Some(value) = response {
                    set_memory(memories, "RETORNO", from_host_value(value)).map_err(error)?;
                }
            }
            Command::CreateResources(operation, resources) => {
                for (memory, path) in resources {
                    let path = evaluate_operand(path, &memories, &databases, host, &window)
                        .map_err(error)?
                        .text();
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
                        .map_err(|cause| {
                            Error::from_io(statement.line, &format!("{operation:?}"), cause)
                        })?;
                    let value = match (operation, result) {
                        (Operation::CreateObject, Some(HostValue::Object(key))) => {
                            Value::Object(key)
                        }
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
                execute_database(*operation, &arguments, databases, host, &window)
                    .map_err(error)?;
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
                    .map_err(|cause| Error::from_io(statement.line, "GravaMemoria", cause))?;
            }
            Command::LoadMemories(path) => {
                let path = evaluate_operand(path, &memories, &databases, host, &window)
                    .map_err(error)?
                    .text();
                if let Some(snapshot) = host
                    .load_memories(&path)
                    .map_err(|cause| Error::from_io(statement.line, "CarregaMemoria", cause))?
                {
                    for (name, value) in snapshot {
                        let name = name.to_ascii_uppercase();
                        if name == "RETORNO" {
                            continue;
                        }
                        memories.insert(name, from_host_memory(value));
                    }
                }
            }
            Command::LoadProgram(path) => {
                let path = evaluate_operand(path, memories, databases, host, window)
                    .map_err(error)?
                    .text();
                let source = host
                    .load_program(&path)
                    .map_err(|cause| Error::from_io(statement.line, "CarregaPrograma", cause))?;
                let loaded = syntax::parse(&source)
                    .map_err(|cause| error(format!("CarregaPrograma: {cause}")))?;
                if !execute_program(&loaded, host, window, memories, databases)? {
                    return Ok(false);
                }
            }
            Command::RemoveMemory(name) => {
                if name == "RETORNO" || memories.remove(name).is_none() {
                    return Err(error(format!("cannot remove memory {name}")));
                }
            }
            Command::ReorganizeMemories => {
                // Named memories have no positional storage table to compact.
            }
            Command::If(condition, otherwise) => {
                if !check(condition, &memories, &databases, host, &window).map_err(error)? {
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

fn blank_record(fields: &[(String, usize)]) -> Record {
    fields
        .iter()
        .map(|(name, _)| (name.clone(), HostValue::Text(String::new())))
        .collect()
}

fn set_memory(memories: &mut Memories, name: &str, value: Value) -> Result<(), String> {
    let memory = memories
        .get_mut(name)
        .ok_or_else(|| format!("unknown memory {name}"))?;
    *memory = value;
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

fn normalize_record(fields: &[(String, usize)], record: &Record) -> Record {
    fields
        .iter()
        .map(|(field, _)| {
            let value = record
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(field))
                .map(|(_, value)| value.clone())
                .unwrap_or_else(|| HostValue::Text(String::new()));
            (field.clone(), value)
        })
        .collect()
}

fn build_record(fields: &[(String, usize)], current: &Record) -> Record {
    fields
        .iter()
        .map(|(field, width)| {
            let value = current
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(field))
                .map(|(_, value)| value.clone())
                .unwrap_or_else(|| HostValue::Text(String::new()));
            let text = value.text();
            let bounded = if text.chars().count() > *width {
                HostValue::Text(text.chars().take(*width).collect())
            } else {
                value
            };
            (field.clone(), bounded)
        })
        .collect()
}

fn close_open_databases(databases: &mut Databases, host: &mut dyn Host) -> Result<(), String> {
    for (name, table) in databases {
        let Some(file) = table.file.clone() else {
            continue;
        };
        let records = table
            .records
            .as_ref()
            .ok_or_else(|| format!("database {name} has a filename but is not open"))?;
        host.save_database(&table.directory, &file, records)
            .map_err(|cause| format!("database {name} save on close: {cause}"))?;
        host.close_database(&table.directory, &file)
            .map_err(|cause| format!("database {name} close: {cause}"))?;
        table.file = None;
        table.records = None;
    }
    Ok(())
}
