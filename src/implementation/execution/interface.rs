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
        Command::ReadText(name, prompt) => {
            let prompt = evaluate_operand_text(prompt, &memories, &databases, host, &window)
                .map_err(error)?
                .into_owned();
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
                .map_err(|cause| Error::from_io(line, "EntraTexto", cause))?;
            let Some(HostValue::Text(text)) = response else {
                return Err(error("EntraTexto did not return text".into()));
            };
            set_memory(memories, name, Value::Text(text)).map_err(error)?;
        }
        Command::Position(row, column) => {
            let row = evaluate_operand(row, &memories, &databases, host, &window).map_err(error)?;
            let column =
                evaluate_operand(column, &memories, &databases, host, &window).map_err(error)?;
            window
                .position(
                    row.number().map_err(error)?,
                    column.number().map_err(error)?,
                )
                .map_err(error)?;
            host.window_changed(&window)
                .map_err(|cause| Error::from_io(line, "Posicione", cause))?;
        }
        Command::Write(items) => {
            if let [item] = items.as_slice() {
                let text = evaluate_operand_text(item, &memories, &databases, host, &window)
                    .map_err(error)?;
                window.write(std::iter::once(text.as_ref()));
            } else {
                let text = items
                    .iter()
                    .map(|item| evaluate_operand_text(item, &memories, &databases, host, &window))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(error)?;
                window.write(text.iter().map(|fragment| fragment.as_ref()));
            }
            host.window_changed(&window)
                .map_err(|cause| Error::from_io(line, "Escreva", cause))?;
        }
        Command::Clear => {
            window.clear();
            host.window_changed(&window)
                .map_err(|cause| Error::from_io(line, "LimpaJanela", cause))?;
        }
        Command::Message(values) => {
            let mut message = String::new();
            for value in values {
                message.push_str(
                    &evaluate_operand_text(value, &memories, &databases, host, &window)
                        .map_err(error)?,
                );
            }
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
            .map_err(|cause| Error::from_io(line, "Mensagem", cause))?;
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
                .map_err(|cause| Error::from_io(line, "Aguarde", cause))?;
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
        _ => unreachable!("unexpected command for interface execution"),
    }
    Ok(())
}
