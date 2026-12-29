#[derive(Clone, Copy, PartialEq, Eq)]
enum Token<'source> {
    Name(&'source str),
    Digits(&'source str),
    Text(&'source str),
    Symbol(&'source str),
}

fn trim_source_start(source: &str) -> &str {
    if source
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_whitespace)
    {
        source.trim_ascii_start().trim_start()
    } else {
        source.trim_start()
    }
}

fn quoted_text<'source>(
    source: &'source str,
    line: usize,
) -> Result<(Token<'source>, &'source str), Error> {
    let mut characters = source[1..].char_indices();
    let mut end = None;
    let mut inside_escaped_quotes = false;
    while let Some((offset, character)) = characters.next() {
        match character {
            '\\' => {
                if let Some((quote, '"')) = characters.next() {
                    // A backslash at the end of a Windows path does not escape its closing quote.
                    if !inside_escaped_quotes
                        && source[quote + 2..]
                            .trim_start()
                            .chars()
                            .next()
                            .is_none_or(|next| ",;')+-*/%=<>".contains(next))
                    {
                        end = Some(quote);
                        break;
                    }
                    inside_escaped_quotes = !inside_escaped_quotes;
                }
            }
            '"' => {
                end = Some(offset);
                break;
            }
            _ => {}
        }
    }
    let Some(end) = end else {
        return Err(Error::new(line, "unterminated quoted text".into()));
    };
    Ok((Token::Text(&source[1..end + 1]), &source[end + 2..]))
}

fn identifier_token(source: &str) -> (Token<'_>, &str) {
    let end = source
        .find(|character: char| !character.is_ascii_alphanumeric() && character != '_')
        .unwrap_or(source.len());
    (Token::Name(&source[..end]), &source[end..])
}

fn digits_token(source: &str) -> (Token<'_>, &str) {
    let end = source
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(source.len());
    (Token::Digits(&source[..end]), &source[end..])
}

fn symbol_token(source: &str, character: char) -> (Token<'_>, &str) {
    let symbol = ["++", "--", "+=", "-=", "<=", ">=", "<>"]
        .into_iter()
        .find(|operator| source.starts_with(operator))
        .unwrap_or(&source[..character.len_utf8()]);
    (Token::Symbol(symbol), &source[symbol.len()..])
}

fn scan_line_offsets(source: &str) -> Vec<usize> {
    let bom_length = source.len() - source.trim_start_matches('\u{feff}').len();
    let mut offsets = vec![bom_length];
    for (index, byte) in source[bom_length..].bytes().enumerate() {
        if byte == b'\n' {
            offsets.push(bom_length + index + 1);
        }
    }
    if offsets.last().copied() != Some(source.len()) {
        offsets.push(source.len());
    }
    offsets
}

fn scan_tokens<'source>(
    source: &'source str,
    line_offsets: &[usize],
) -> Result<Vec<(usize, Vec<Token<'source>>)>, Error> {
    let mut commands = Vec::new();
    for index in 0..line_offsets.len().saturating_sub(1) {
        let line = index + 1;
        let start = line_offsets[index];
        let mut end = line_offsets[index + 1];
        if end > start && source.as_bytes()[end - 1] == b'\n' {
            end -= 1;
            if end > start && source.as_bytes()[end - 1] == b'\r' {
                end -= 1;
            }
        }
        let mut text = &source[start..end];
        let mut tokens = Vec::new();
        loop {
            text = trim_source_start(text);
            let Some(character) = text.chars().next() else {
                break;
            };
            match character {
                '\'' => break,
                ';' => {
                    if !tokens.is_empty() {
                        commands.push((line, std::mem::take(&mut tokens)));
                    }
                    text = &text[1..];
                }
                '"' => {
                    let (token, rest) = quoted_text(text, line)?;
                    tokens.push(token);
                    text = rest;
                }
                first if first.is_ascii_alphabetic() || first == '_' => {
                    let (token, rest) = identifier_token(text);
                    tokens.push(token);
                    text = rest;
                }
                first if first.is_ascii_digit() => {
                    let (token, rest) = digits_token(text);
                    tokens.push(token);
                    text = rest;
                }
                _ => {
                    let (token, rest) = symbol_token(text, character);
                    tokens.push(token);
                    text = rest;
                }
            }
        }
        if !tokens.is_empty() {
            commands.push((line, tokens));
        }
    }
    Ok(commands)
}

fn tokenize(source: &str) -> Result<Vec<(usize, Vec<Token<'_>>)>, Error> {
    let line_offsets = scan_line_offsets(source);
    scan_tokens(source, &line_offsets)
}

pub(crate) fn parse(source: &str) -> Result<Vec<Statement>, Error> {
    parse_with_memories(source, HashSet::new())
}

pub(crate) fn parse_with_memories(source: &str, mut initial_memories: HashSet<String>) -> Result<Vec<Statement>, Error> {
    let commands = tokenize(source)?;
    let mut statements: Vec<Statement> = Vec::new();
    let mut conditions = Vec::new();
    let mut jumps = Vec::new();
    let mut calls = Vec::new();
    let mut labels = HashMap::new();
    let mut routines = HashMap::new();
    let mut memories = std::mem::take(&mut initial_memories);
    let mut declared_memories = HashSet::new();
    let mut dynamic_memories = false;
    let mut consumed = HashSet::new();
    let mut declaring = true;
    let mut header = true;
    let mut main_ended = false;

    for (command_index, (line, tokens)) in commands.iter().enumerate() {
        if consumed.contains(&command_index) {
            continue;
        }
        let line = *line;
        let error = |message| Error::new(line, message);
        let mut parser = Parser { tokens, dynamic_memories };
        let name = parser.name().map_err(error)?;
        let known_host_operation = host_operation(&name);
        if name == "BD" && !header {
            return Err(error("BD definitions belong in the program header".into()));
        }
        let command = match name.as_str() {
            "MEMORIA" => {
                if !declaring {
                    return Err(error(
                        "Memoria declarations belong at the start of the program".into(),
                    ));
                }
                let mut names = Vec::new();
                loop {
                    let name = parser.name().map_err(error)?;
                    let size = if parser.take(Token::Symbol("(")) {
                        let size = match parser.next() {
                            Some(Token::Digits(value)) => value
                                .parse::<usize>()
                                .ok()
                                .filter(|value| *value >= 1)
                                .ok_or_else(|| error("invalid array size".into()))?,
                            _ => return Err(error("expected array size".into())),
                        };
                        if !parser.take(Token::Symbol(")")) {
                            return Err(error("expected ) after array size".into()));
                        }
                        Some(size)
                    } else {
                        None
                    };
                    if reserved(&name) || !declared_memories.insert(name.clone()) {
                        return Err(error(format!("cannot declare memory {name}")));
                    }
                    memories.insert(name.clone());
                    names.push((name, size));
                    if !parser.take(Token::Symbol(",")) {
                        break;
                    }
                }
                Command::Declare(names)
            }
            "POSICIONE" => {
                let row = parser
                    .operand(OperandContext::Argument, &memories)
                    .map_err(error)?;
                parser.comma().map_err(error)?;
                let column = parser
                    .operand(OperandContext::Argument, &memories)
                    .map_err(error)?;
                Command::Position(row, column)
            }
            "ESCREVA" => {
                let mut items = Vec::new();
                loop {
                    items.push(
                        parser
                            .operand(OperandContext::Output, &memories)
                            .map_err(error)?,
                    );
                    if !parser.take(Token::Symbol(",")) {
                        break;
                    }
                }
                Command::Write(items)
            }
            "LIMPAJANELA" => Command::Clear,
            "MENSAGEM" => {
                let arguments = parser
                    .arguments(OperandContext::Output, &memories)
                    .map_err(error)?;
                if arguments.is_empty() {
                    return Err(error("Mensagem requires at least one value".into()));
                }
                Command::Message(arguments)
            }
            "AGUARDE" => {
                let arguments = if parser.tokens.is_empty() {
                    Vec::new()
                } else {
                    vec![
                        parser
                            .operand(OperandContext::Wait, &memories)
                            .map_err(error)?,
                    ]
                };
                Command::Wait(arguments)
            }
            "COMPONENTE" if parser.keyword("Valor") => {
                parser.take(Token::Symbol(","));
                let component = parser
                    .operand(OperandContext::Argument, &memories)
                    .map_err(error)?;
                if !parser.tokens.is_empty() {
                    return Err(error(
                        "unexpected arguments after component identifier".into(),
                    ));
                }
                let arguments = vec![
                    Operand {
                        value: Atom::Literal(Value::Text("Valor".into())),
                        decimal: None,
                        name: None,
                    },
                    component,
                ];
                Command::HostAssign("RETORNO".into(), Operation::Component, arguments)
            }
            "CRIA" => {
                let operation = match parser.name().map_err(error)?.as_str() {
                    "OBJETO" => Operation::CreateObject,
                    "SOM" => Operation::CreateSound,
                    kind => return Err(error(format!("unsupported Cria resource kind {kind}"))),
                };
                parser.end().map_err(error)?;
                let close_index = commands
                    .iter()
                    .enumerate()
                    .skip(command_index + 1)
                    .find_map(|(index, (_, row))| match row.as_slice() {
                        [Token::Name(end)] if end.eq_ignore_ascii_case("FimCria") => Some(index),
                        _ => None,
                    })
                    .ok_or_else(|| error("FimCria is missing".into()))?;
                let mut resources = Vec::new();
                for (row_index, (_, row_tokens)) in commands
                    .iter()
                    .enumerate()
                    .take(close_index)
                    .skip(command_index + 1)
                {
                    let mut row_parser = Parser { tokens: row_tokens, dynamic_memories };
                    let memory = row_parser.name().map_err(|message| Error::new(commands[row_index].0, message))?;
                    if !memories.contains(&memory) {
                        return Err(Error::new(commands[row_index].0, format!("unknown resource memory {memory}")));
                    }
                    if !row_parser.take(Token::Symbol("=")) {
                        return Err(Error::new(commands[row_index].0, "resource creation expects memory = path".into()));
                    }
                    let path = row_parser
                        .operand(OperandContext::Argument, &memories)
                        .map_err(|message| Error::new(commands[row_index].0, message))?;
                    row_parser.end().map_err(|message| Error::new(commands[row_index].0, message))?;
                    resources.push((memory, path));
                    consumed.insert(row_index);
                }
                if resources.is_empty() {
                    return Err(error("Cria requires at least one resource".into()));
                }
                consumed.insert(close_index);
                Command::CreateResources(operation, resources)
            }
            "IMP" => {
                let operation = match parser.name().map_err(error)?.as_str() {
                    "POSICIONE" => Operation::PrintPosition,
                    "ESCREVA" => Operation::PrintWrite,
                    "DESENHE" => Operation::PrintDraw,
                    "FONTE" => Operation::PrintFont,
                    "NOVAPAGINA" => Operation::PrintNewPage,
                    "FIM" => Operation::PrintFinish,
                    command => {
                        return Err(error(format!("unsupported printer command {command}")));
                    }
                };
                let arguments = parser
                    .arguments(OperandContext::Output, &memories)
                    .map_err(error)?;
                validate_host_argument_count(operation, arguments.len()).map_err(error)?;
                Command::Host(operation, arguments)
            }
            "BOTAO" if parser.keyword("Remove") => {
                Command::Host(Operation::RemoveButtons, Vec::new())
            }
            "MENU" | "BOTAO" | "BD" => {
                let (operation, close) = match name.as_str() {
                    "MENU" => (Operation::Menu, "FIMMENU"),
                    "BOTAO" => (Operation::Buttons, "FIMBOTAO"),
                    _ => (Operation::DatabaseDefine, "FIMBD"),
                };
                let header = if operation == Operation::DatabaseDefine {
                    parser.arguments_with_whitespace(OperandContext::Output, &memories)
                } else {
                    parser.arguments(OperandContext::Output, &memories)
                }
                .map_err(error)?;
                let close_index = commands
                    .iter()
                    .enumerate()
                    .skip(command_index + 1)
                    .find_map(|(index, (_, row))| match row.as_slice() {
                        [Token::Name(end)] if end.eq_ignore_ascii_case(close) => Some(index),
                        _ => None,
                    })
                    .ok_or_else(|| error(format!("{close} is missing")))?;
                let mut rows = Vec::new();
                for (row_index, (_, row_tokens)) in commands
                    .iter()
                    .enumerate()
                    .take(close_index)
                    .skip(command_index + 1)
                {
                    let mut row_parser = Parser { tokens: row_tokens, dynamic_memories };
                    let mut row = Vec::new();
                    while !row_parser.tokens.is_empty() {
                        row.push(
                            row_parser
                                .operand(OperandContext::Output, &memories)
                                .map_err(error)?,
                        );
                        if !row_parser.take(Token::Symbol(",")) {
                            break;
                        }
                        if row_parser.tokens.is_empty() {
                            return Err(Error::new(commands[row_index].0, "expected a value after the separator".into()));
                        }
                    }
                    row_parser.end().map_err(error)?;
                    rows.push(row);
                    consumed.insert(row_index);
                }
                consumed.insert(close_index);
                match operation {
                    Operation::Menu => {
                        if header.len() != 1 {
                            return Err(error("Menu requires one heading".into()));
                        }
                        if rows.is_empty() || rows.len() > 10 {
                            return Err(error("Menu requires 1 to 10 choices".into()));
                        }
                        if rows.iter().any(|row| row.len() != 1) {
                            return Err(error("Menu choices each require one value".into()));
                        }
                    }
                    Operation::Buttons => {
                        let special = matches!(
                            header.as_slice(),
                            [Operand {
                                value: Atom::Literal(Value::Text(kind)),
                                ..
                            }] if kind.eq_ignore_ascii_case("ESPECIAL")
                        );
                        if (!header.is_empty() && !special) || rows.is_empty() {
                            return Err(error("Botao requires button definitions".into()));
                        }
                        if special && rows.iter().any(|row| row.len() != 4) {
                            return Err(error(
                                "Botao Especial definitions require a label, row, column, and type"
                                    .into(),
                            ));
                        }
                        if !special && rows.iter().any(|row| !(5..=6).contains(&row.len())) {
                            return Err(error(
                                "Botao definitions require a label, position, size, and optional image".into(),
                            ));
                        }
                    }
                    Operation::DatabaseDefine => {
                        if header.len() != 2 || rows.is_empty() {
                            return Err(error("BD requires a name, directory, and fields".into()));
                        }
                        if rows.iter().any(|row| row.len() != 2) {
                            return Err(error("BD field rows need a name and width".into()));
                        }
                    }
                    _ => unreachable!("only block operations are parsed here"),
                }
                Command::HostBlock(operation, header, rows)
            }
            "SE" => {
                let condition = parser.condition(&memories).map_err(error)?;
                conditions.push(statements.len());
                Command::If(condition, 0)
            }
            "CASOCONTRARIO" => {
                let index = statements.len();
                let previous = conditions.last_mut().ok_or_else(|| {
                    error("CasoContrario requires an open Se without an alternative".into())
                })?;
                let Command::If(_, otherwise) = &mut statements[*previous].command else {
                    return Err(error(
                        "CasoContrario requires an open Se without an alternative".into(),
                    ));
                };
                *otherwise = index + 1;
                *previous = index;
                Command::Jump(0)
            }
            "FIMSE" => {
                parser.end().map_err(error)?;
                let previous = conditions
                    .pop()
                    .ok_or_else(|| error("FimSe requires an open Se".into()))?;
                let destination = statements.len();
                match &mut statements[previous].command {
                    Command::If(_, target) | Command::Jump(target) => *target = destination,
                    _ => unreachable!("conditional stack records Se or CasoContrario"),
                }
                continue;
            }
            "VAPARA" => {
                jumps.push((statements.len(), parser.name().map_err(error)?));
                Command::Jump(0)
            }
            "EXECUTE" => {
                let routine = parser.name().map_err(error)?;
                if !parser.take(Token::Symbol("(")) || !parser.take(Token::Symbol(")")) {
                    return Err(error(
                        "Execute requires a routine name followed by ()".into(),
                    ));
                }
                calls.push((statements.len(), routine));
                Command::Call(0)
            }
            "RETORNE" => Command::Return,
            "FIMPROGRAMA" => Command::EndProgram,
            "FIMJANELA" => Command::EndWindow,
            "ABREBD" | "FECHABD" | "ADICIONAREGISTRO" | "LEREGISTRO" | "ORDEMBD"
            | "EXCLUIREGISTRO" | "LIMPABD" => {
                let operation = host_operation(&name).expect("database operation mapping");
                let arguments = parser
                    .arguments_with_whitespace(OperandContext::Output, &memories)
                    .map_err(error)?;
                validate_database_argument_count(operation, arguments.len()).map_err(error)?;
                Command::Database(operation, arguments)
            }
            "GRAVAMEMORIA" => Command::SaveMemories(
                parser
                    .operand(OperandContext::Argument, &memories)
                    .map_err(error)?,
            ),
            "CARREGAMEMORIA" => Command::LoadMemories(
                parser
                    .operand(OperandContext::Argument, &memories)
                    .map_err(error)?,
            ),
            "CARREGAPROGRAMA" => Command::LoadProgram(
                parser
                    .operand(OperandContext::Argument, &memories)
                    .map_err(error)?,
            ),
            "APAGAMEMORIA" => Command::RemoveMemory(parser.name().map_err(error)?),
            "REORGANIZAMEMORIA" => Command::ReorganizeMemories,
            _ if parser.take(Token::Symbol(".")) => {
                let field = parser.name().map_err(error)?;
                if !parser.take(Token::Symbol("=")) {
                    return Err(error("database field assignment expects =".into()));
                }
                let value = parser.expression(&memories).map_err(error)?;
                Command::DatabaseFieldAssign(name, field, value)
            }
            _ if (memories.contains(&name) || dynamic_memories) && parser.take(Token::Symbol("(")) => {
                let index = parser.expression(&memories).map_err(error)?;
                if !parser.take(Token::Symbol(")")) || !parser.take(Token::Symbol("=")) {
                    return Err(error("expected ) = after array index".into()));
                }
                let value = parser.expression(&memories).map_err(error)?;
                Command::ArrayAssign(name, index, value)
            }
            _ if memories.contains(&name) || (dynamic_memories && matches!(parser.tokens.first(), Some(Token::Symbol("=" | "++" | "--" | "+=" | "-=")))) => parser.assignment(name, &memories).map_err(error)?,
            _ if known_host_operation.is_some() => {
                let operation = known_host_operation.expect("host operation mapping");
                if operation == Operation::Background {
                    if !parser.take(Token::Symbol("=")) {
                        return Err(error("Fundo requires = before its image path".into()));
                    }
                } else {
                    parser.take(Token::Symbol("="));
                }
                let arguments = if operation == Operation::ConfigureWindow {
                    parser.window_arguments(OperandContext::Output, &memories)
                } else {
                    parser.arguments(OperandContext::Output, &memories)
                }
                .map_err(error)?;
                validate_host_argument_count(operation, arguments.len()).map_err(error)?;
                Command::Host(operation, arguments)
            }
            _ if parser.take(Token::Symbol("("))
                && parser.take(Token::Symbol(")"))
                && parser.tokens.is_empty() =>
            {
                if routines
                    .insert(name.clone(), statements.len() + 1)
                    .is_some()
                {
                    return Err(error(format!("duplicate routine {name}")));
                }
                Command::RoutineStart
            }
            _ if !reserved(&name) && parser.tokens.is_empty() => {
                declaring = false;
                if labels.insert(name.clone(), statements.len()).is_some() {
                    return Err(error(format!("duplicate label {name}")));
                }
                continue;
            }
            _ => {
                return Err(error(format!(
                    "unsupported command or unknown memory: {name}"
                )));
            }
        };
        if matches!(command, Command::LoadMemories(..) | Command::LoadProgram(..)) { dynamic_memories = true; }
        if matches!(command, Command::RoutineStart) && !main_ended {
            return Err(error("routine definitions belong after FimPrograma".into()));
        }
        main_ended |= matches!(command, Command::EndProgram | Command::EndWindow);
        header &= matches!(
            command,
            Command::Declare(_) | Command::HostBlock(Operation::DatabaseDefine, _, _)
        );
        declaring &= matches!(command, Command::Declare(_));
        parser.end().map_err(error)?;
        statements.push(Statement { line, command });
    }
    if let Some(previous) = conditions.first() {
        return Err(Error::new(
            statements[*previous].line,
            "Se block is missing FimSe".into(),
        ));
    }
    for (index, label) in jumps {
        let destination = labels
            .get(&label)
            .ok_or_else(|| Error::new(statements[index].line, format!("unknown label {label}")))?;
        statements[index].command = Command::Jump(*destination);
    }
    for (index, name) in calls {
        let destination = routines
            .get(&name)
            .ok_or_else(|| Error::new(statements[index].line, format!("unknown routine {name}")))?;
        statements[index].command = Command::Call(*destination);
    }
    Ok(statements)
}
