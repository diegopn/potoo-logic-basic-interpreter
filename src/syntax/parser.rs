fn validate_host_argument_count(operation: Operation, count: usize) -> Result<(), String> {
    let valid = match operation {
        Operation::Background | Operation::StopSound | Operation::BoxAdd => count == 1,
        Operation::Draw | Operation::Play | Operation::PrintDraw => (1..=2).contains(&count),
        Operation::Component
        | Operation::BoxPosition
        | Operation::BoxTitle
        | Operation::PrintPosition => count == 2,
        Operation::RemoveButtons
        | Operation::BoxActivate
        | Operation::BoxNew
        | Operation::BoxDeactivate
        | Operation::PrintNewPage
        | Operation::PrintFinish => count == 0,
        Operation::PrintWrite => count >= 1,
        _ => true,
    };
    if valid {
        Ok(())
    } else {
        Err(format!(
            "{operation:?} received an invalid number of arguments"
        ))
    }
}

fn validate_database_argument_count(operation: Operation, count: usize) -> Result<(), String> {
    let valid = match operation {
        Operation::DatabaseOpen => (1..=2).contains(&count),
        Operation::DatabaseClose | Operation::DatabaseAppend | Operation::DatabaseCompact => {
            count == 1
        }
        Operation::DatabaseRead | Operation::DatabaseDelete => count == 2,
        Operation::DatabaseOrder => count >= 2,
        _ => false,
    };
    if valid {
        Ok(())
    } else {
        Err(format!(
            "{operation:?} received an invalid number of arguments"
        ))
    }
}

fn reserved(name: &str) -> bool {
    const WORDS: &str = "
        MEMORIA POSICIONE ESCREVA LIMPAJANELA SE CASOCONTRARIO FIMSE VAPARA
        FIMPROGRAMA FIMJANELA SIM NAO E OU ENTRATEXTO
        MENSAGEM FUNDO FONTE JANELA COMPONENTE AGUARDE CRIA FIMCRIA DESENHE
        DESENHEOBJETOS POSICIONEOBJETO TRANSPARENTE SOM FIMSOM VIDEO TESTAMOUSE
        EXECUTE RETORNE UNIR SEPARE DATA HORA FORMATA PROCUREMATRIZ ENTRE
        GRAVAMEMORIA CARREGAMEMORIA APAGAMEMORIA REORGANIZAMEMORIA CARREGAPROGRAMA
        MENU FIMMENU BOTAO FIMBOTAO RGB IMP ALEATORIO
        BD FIMBD ABREBD FECHABD ADICIONAREGISTRO LEREGISTRO ORDEMBD PROCURE TOTALREGISTROS
        LIMPABD EXCLUIREGISTRO NOVAPAGINA
        RETORNO LINHAMOUSE COLUNAMOUSE CLIQUEMOUSE CORATUAL AZUL VERMELHO VERDE AMARELO
        AZULCLARO AZULESCURO VERMELHOESCURO VERDEESCURO AMARELOESCURO RETORNOBOX
        TOTALFONTES PASTAPROGRAMA PRETO BRANCO PASTAWINDOWS AREATRABALHO MENUPROGRAMAS
        EDTOTAL EDCOLUNA EDTEXTOCAMPO TESTABOTAO CLIQUEOBJETO CLIQUEBOTAO
        BOXPOSICAO BOXCONFIG BOXTITULO BOXATIVA BOXADD BOXNEW BOXDESATIVA
    ";
    WORDS.split_ascii_whitespace().any(|word| word == name)
}

fn builtin(name: &str) -> bool {
    matches!(
        name,
        "UNIR"
            | "SEPARE"
            | "FORMATA"
            | "ALINHA"
            | "RGB"
            | "ALEATORIO"
            | "ENTRE"
            | "DATA"
            | "HORA"
            | "TESTAMOUSE"
            | "TOTALREGISTROS"
            | "PROCURE"
    )
}

fn builtin_takes_arguments(name: &str) -> bool {
    matches!(
        name,
        "UNIR"
            | "SEPARE"
            | "FORMATA"
            | "ALINHA"
            | "RGB"
            | "ALEATORIO"
            | "ENTRE"
            | "TOTALREGISTROS"
            | "PROCURE"
    )
}

fn reserved_value(name: &str) -> bool {
    matches!(
        name,
        "LINHAMOUSE"
            | "COLUNAMOUSE"
            | "CLIQUEMOUSE"
            | "CORATUAL"
            | "RETORNOBOX"
            | "TOTALFONTES"
            | "PASTAPROGRAMA"
            | "PASTAWINDOWS"
            | "AREATRABALHO"
            | "MENUPROGRAMAS"
            | "EDTOTAL"
            | "EDCOLUNA"
            | "EDTEXTOCAMPO"
            | "TESTABOTAO"
            | "AZUL"
            | "VERMELHO"
            | "VERDE"
            | "AMARELO"
            | "AZULCLARO"
            | "AZULESCURO"
            | "VERMELHOESCURO"
            | "VERDEESCURO"
            | "AMARELOESCURO"
            | "PRETO"
            | "BRANCO"
    )
}

fn string_constant(name: &str) -> bool {
    matches!(
        name,
        "PADRAO"
            | "DIR"
            | "ESQ"
            | "PRIMEIRO"
            | "ULTIMO"
            | "PROXIMO"
            | "SEQUENCIAL"
            | "FRENTE"
            | "ATRAS"
            | "OPACO"
            | "NORMAL"
            | "OTIMIZADO"
            | "CORTRANSPARENTE"
            | "MODO"
            | "OBJETO"
            | "SOM"
            | "ESPECIAL"
    )
}

fn host_operation(name: &str) -> Option<Operation> {
    Some(match name {
        "FUNDO" => Operation::Background,
        "FONTE" => Operation::Font,
        "JANELA" => Operation::ConfigureWindow,
        "DESENHE" => Operation::Draw,
        "DESENHEOBJETOS" => Operation::DrawObjects,
        "POSICIONEOBJETO" => Operation::PositionObject,
        "TRANSPARENTE" => Operation::Transparency,
        "SOM" => Operation::Play,
        "FIMSOM" => Operation::StopSound,
        "VIDEO" => Operation::Video,
        "TESTAMOUSE" => Operation::MouseButtons,
        "COMPONENTE" => Operation::Component,
        "MENU" => Operation::Menu,
        "FIMMENU" => Operation::Menu,
        "BOTAO" => Operation::Buttons,
        "FIMBOTAO" => Operation::RemoveButtons,
        "IMP" => Operation::PrintWrite,
        "GRAVAMEMORIA" => Operation::ReservedMemory,
        "CARREGAMEMORIA" => Operation::ReservedMemory,
        "APAGAMEMORIA" => Operation::ReservedMemory,
        "REORGANIZAMEMORIA" => Operation::ReservedMemory,
        "DATA" => Operation::Date,
        "HORA" => Operation::Time,
        "PROCUREMATRIZ" => Operation::ReservedMemory,
        "ABREBD" => Operation::DatabaseOpen,
        "EXCLUIREGISTRO" => Operation::DatabaseDelete,
        "FECHABD" => Operation::DatabaseClose,
        "ADICIONAREGISTRO" => Operation::DatabaseAppend,
        "LEREGISTRO" => Operation::DatabaseRead,
        "ORDEMBD" => Operation::DatabaseOrder,
        "PROCURE" => Operation::DatabaseFind,
        "TOTALREGISTROS" => Operation::DatabaseCount,
        "LIMPABD" => Operation::DatabaseCompact,
        "BOXPOSICAO" => Operation::BoxPosition,
        "BOXCONFIG" => Operation::BoxConfig,
        "BOXTITULO" => Operation::BoxTitle,
        "BOXATIVA" => Operation::BoxActivate,
        "BOXADD" => Operation::BoxAdd,
        "BOXNEW" => Operation::BoxNew,
        "BOXDESATIVA" => Operation::BoxDeactivate,
        _ => return None,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OperandContext {
    Assignment,
    Argument,
    Output,
    Condition,
    Wait,
}

struct Parser<'tokens, 'source> {
    tokens: &'tokens [Token<'source>],
}

impl<'source> Parser<'_, 'source> {
    fn next(&mut self) -> Option<Token<'source>> {
        let (first, rest) = self.tokens.split_first()?;
        self.tokens = rest;
        Some(*first)
    }

    fn take(&mut self, token: Token<'_>) -> bool {
        if self.tokens.first() == Some(&token) {
            self.next();
            true
        } else {
            false
        }
    }

    fn keyword(&mut self, word: &str) -> bool {
        if matches!(self.tokens.first(), Some(Token::Name(name)) if name.eq_ignore_ascii_case(word))
        {
            self.next();
            true
        } else {
            false
        }
    }

    fn name(&mut self) -> Result<String, String> {
        match self.next() {
            Some(Token::Name(name)) => Ok(name.to_ascii_uppercase()),
            _ => Err("expected a command or identifier".into()),
        }
    }

    fn end(&self) -> Result<(), String> {
        match self.tokens.first() {
            None => Ok(()),
            Some(Token::Symbol("(")) => Err("array or routine syntax is unsupported".into()),
            _ => Err("unexpected arguments or unsupported syntax".into()),
        }
    }

    fn comma(&mut self) -> Result<(), String> {
        self.take(Token::Symbol(","))
            .then_some(())
            .ok_or_else(|| "expected an argument separator (,)".into())
    }

    fn operand(
        &mut self,
        context: OperandContext,
        memories: &HashSet<String>,
    ) -> Result<Operand, String> {
        let negative = self.take(Token::Symbol("-"));
        let mut decimal = None;
        let value = match self.next() {
            Some(Token::Digits(integer)) => {
                let number = match self.tokens {
                    [Token::Symbol(","), Token::Digits(fraction), rest @ ..]
                        if matches!(context, OperandContext::Assignment | OperandContext::Wait) =>
                    {
                        self.tokens = rest;
                        finite_number(&format!("{integer}.{fraction}"))?
                    }
                    _ => finite_number(integer)?,
                };
                Atom::Literal(Value::Number(if negative { -number } else { number }))
            }
            Some(Token::Text(text)) if !negative => {
                if context == OperandContext::Condition {
                    decimal = quoted_decimal(text);
                }
                Atom::Literal(Value::Text(text.into()))
            }
            Some(Token::Name(name)) if !negative => {
                let upper = name.to_ascii_uppercase();
                if builtin(&upper) {
                    if context != OperandContext::Assignment {
                        return Err("commands cannot be passed as arguments".into());
                    }
                    let arguments = self.builtin_arguments(&upper, context, memories)?;
                    Atom::Builtin(upper, arguments)
                } else if self.take(Token::Symbol("(")) {
                    let index = self.expression(memories)?;
                    if !self.take(Token::Symbol(")")) {
                        return Err("expected ) after array index".into());
                    }
                    return Ok(Operand {
                        value: Atom::IndexedMemory(upper, Box::new(index)),
                        decimal: None,
                        name: None,
                    });
                } else if self.take(Token::Symbol(".")) {
                    Atom::DatabaseField(upper, self.name()?)
                } else {
                    match upper.as_str() {
                        "SIM" => Atom::Literal(Value::Logic(true)),
                        "NAO" => Atom::Literal(Value::Logic(false)),
                        "RETORNO" => Atom::Memory(upper),
                        "CLIQUEOBJETO" | "CLIQUEBOTAO" => Atom::Literal(Value::Text(name.into())),
                        _ if reserved_value(&upper) => Atom::Reserved(upper),
                        _ if string_constant(&upper) => Atom::Literal(Value::Text(name.to_owned())),
                        _ if memories.contains(&upper) => Atom::Memory(upper),
                        _ if context == OperandContext::Output && !reserved(&upper) => {
                            Atom::Literal(Value::Text(name.into()))
                        }
                        _ => return Err(format!("unsupported operand or unknown memory: {name}")),
                    }
                }
            }
            _ => return Err("expected a value".into()),
        };
        Ok(Operand {
            value,
            decimal,
            name: None,
        })
    }

    fn builtin_arguments(
        &mut self,
        name: &str,
        context: OperandContext,
        memories: &HashSet<String>,
    ) -> Result<Vec<Operand>, String> {
        let parenthesized = self.take(Token::Symbol("("));
        let mut arguments = Vec::new();
        if !builtin_takes_arguments(name) {
            if parenthesized && !self.take(Token::Symbol(")")) {
                return Err(format!("{name} does not take arguments"));
            }
            return Ok(arguments);
        }
        if parenthesized || builtin_takes_arguments(name) {
            if !parenthesized || !self.take(Token::Symbol(")")) {
                let argument_context = if context == OperandContext::Condition {
                    context
                } else {
                    OperandContext::Output
                };
                arguments.push(self.operand(argument_context, memories)?);
                while self.take(Token::Symbol(",")) {
                    arguments.push(self.operand(argument_context, memories)?);
                }
                if parenthesized && !self.take(Token::Symbol(")")) {
                    return Err("expected ) after function arguments".into());
                }
            }
        }
        match name {
            "TOTALREGISTROS" if arguments.len() != 1 => {
                return Err("TotalRegistros expects one database name".into());
            }
            "PROCURE" if arguments.len() < 3 => {
                return Err("Procure expects a database, mode, and search value".into());
            }
            _ => {}
        }
        Ok(arguments)
    }

    fn arguments(
        &mut self,
        context: OperandContext,
        memories: &HashSet<String>,
    ) -> Result<Vec<Operand>, String> {
        self.argument_list(context, memories, false, false)
    }

    fn arguments_with_whitespace(
        &mut self,
        context: OperandContext,
        memories: &HashSet<String>,
    ) -> Result<Vec<Operand>, String> {
        self.argument_list(context, memories, false, true)
    }

    fn window_arguments(
        &mut self,
        context: OperandContext,
        memories: &HashSet<String>,
    ) -> Result<Vec<Operand>, String> {
        self.argument_list(context, memories, true, false)
    }

    fn argument_list(
        &mut self,
        context: OperandContext,
        memories: &HashSet<String>,
        paired_dimensions: bool,
        allow_whitespace_separator: bool,
    ) -> Result<Vec<Operand>, String> {
        let mut arguments = Vec::new();
        while !self.tokens.is_empty() {
            let name = match self.tokens {
                [Token::Name(name), Token::Symbol("="), ..] => Some(name.to_ascii_uppercase()),
                _ => None,
            };
            if name.is_some() {
                self.next();
                self.next();
            }
            let mut argument = self.operand(context, memories)?;
            argument.name = name;
            arguments.push(argument);
            if let Some(name) = arguments
                .last()
                .and_then(|argument| argument.name.as_deref())
                .filter(|name| {
                    paired_dimensions && matches!(*name, "RESOLUCAO" | "POSICAO" | "TAMANHO")
                })
                .map(str::to_owned)
            {
                self.comma()?;
                let mut second = self.operand(context, memories)?;
                second.name = Some(name);
                arguments.push(second);
            }
            if self.take(Token::Symbol(",")) {
                if self.tokens.is_empty() {
                    return Err("expected an argument after the separator".into());
                }
            } else if !allow_whitespace_separator && !self.tokens.is_empty() {
                return Err("expected an argument separator (,)".into());
            }
        }
        Ok(arguments)
    }

    fn assignment(&mut self, name: String, memories: &HashSet<String>) -> Result<Command, String> {
        match self.next() {
            Some(Token::Symbol("=")) if self.keyword("EntraTexto") => {
                self.comma()?;
                let prompt = self.operand(OperandContext::Argument, memories)?;
                Ok(Command::ReadText(name, prompt))
            }
            Some(Token::Symbol("=")) if self.keyword("ProcureMatriz") => {
                let array = self.name()?;
                if !memories.contains(&array) {
                    return Err(format!("unknown matrix {array}"));
                }
                self.comma()?;
                let target = self.operand(OperandContext::Argument, memories)?;
                Ok(Command::FindArray(name, array, target))
            }
            Some(Token::Symbol("=")) => Ok(Command::Assign(name, self.expression(memories)?)),
            Some(Token::Symbol("+=")) => Ok(Command::Update(
                name,
                Arithmetic::Add,
                self.expression(memories)?,
            )),
            Some(Token::Symbol("-=")) => Ok(Command::Update(
                name,
                Arithmetic::Subtract,
                self.expression(memories)?,
            )),
            Some(Token::Symbol(operator @ ("++" | "--"))) => {
                let expression = Expression {
                    first: Product {
                        first: Operand {
                            value: Atom::Literal(Value::Number(1.0)),
                            decimal: None,
                            name: None,
                        },
                        rest: Vec::new(),
                    },
                    rest: Vec::new(),
                };
                let operation = if operator == "++" {
                    Arithmetic::Add
                } else {
                    Arithmetic::Subtract
                };
                Ok(Command::Update(name, operation, expression))
            }
            _ => Err("expected an assignment or update to the memory".into()),
        }
    }

    fn product(&mut self, memories: &HashSet<String>) -> Result<Product, String> {
        let first = self.operand(OperandContext::Assignment, memories)?;
        let mut rest = Vec::new();
        loop {
            let operator = match self.tokens.first() {
                Some(Token::Symbol("*")) => Arithmetic::Multiply,
                Some(Token::Symbol("/")) => Arithmetic::Divide,
                Some(Token::Symbol("%")) => Arithmetic::Remainder,
                _ => break,
            };
            self.next();
            rest.push((
                operator,
                self.operand(OperandContext::Assignment, memories)?,
            ));
        }
        Ok(Product { first, rest })
    }

    fn expression(&mut self, memories: &HashSet<String>) -> Result<Expression, String> {
        let first = self.product(memories)?;
        let mut rest = Vec::new();
        loop {
            let operator = match self.tokens.first() {
                Some(Token::Symbol("+")) => Arithmetic::Add,
                Some(Token::Symbol("-")) => Arithmetic::Subtract,
                _ => break,
            };
            self.next();
            rest.push((operator, self.product(memories)?));
        }
        Ok(Expression { first, rest })
    }

    fn condition(&mut self, memories: &HashSet<String>) -> Result<Condition, String> {
        let mut condition = Vec::new();
        let mut conjunction = Vec::new();
        let mut used_and = false;
        let mut used_or = false;
        loop {
            let left = self.operand(OperandContext::Condition, memories)?;
            let operator = match self.next() {
                Some(Token::Symbol("=")) => Comparison::Equal,
                Some(Token::Symbol("<>")) => Comparison::NotEqual,
                Some(Token::Symbol("<")) => Comparison::Less,
                Some(Token::Symbol("<=")) => Comparison::LessOrEqual,
                Some(Token::Symbol(">")) => Comparison::Greater,
                Some(Token::Symbol(">=")) => Comparison::GreaterOrEqual,
                _ => return Err("expected a comparison operator in Se".into()),
            };
            let right = self.operand(OperandContext::Condition, memories)?;
            conjunction.push(Predicate {
                left,
                operator,
                right,
            });
            if self.keyword("E") {
                if used_or {
                    return Err("Se cannot mix E and OU on the same line".into());
                }
                used_and = true;
                continue;
            }
            condition.push(std::mem::take(&mut conjunction));
            if !self.keyword("OU") {
                return Ok(condition);
            }
            if used_and {
                return Err("Se cannot mix E and OU on the same line".into());
            }
            used_or = true;
        }
    }
}

fn finite_number(text: &str) -> Result<f64, String> {
    text.parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
        .ok_or_else(|| "numeric literal is out of range".into())
}

fn quoted_decimal(text: &str) -> Option<f64> {
    let (integer, fraction) = text.split_once(',')?;
    let digits = integer.strip_prefix('-').unwrap_or(integer);
    if digits.is_empty()
        || fraction.is_empty()
        || !digits
            .bytes()
            .chain(fraction.bytes())
            .all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    finite_number(&format!("{integer}.{fraction}")).ok()
}
