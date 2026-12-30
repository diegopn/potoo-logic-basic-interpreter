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
    dynamic_memories: bool,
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
                        _ if context == OperandContext::Output && !reserved(&upper) => {
                            Atom::OutputName(upper, name.into())
                        }
                        _ if memories.contains(&upper) || self.dynamic_memories => {
                            Atom::Memory(upper)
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

    fn reject_signed_operand(&self) -> Result<(), String> {
        if matches!(self.tokens.first(), Some(Token::Symbol("+" | "-"))) {
            return Err(
                "store the signed value in a memory first, for example X = -2 then Y = 3 + X"
                    .into(),
            );
        }
        Ok(())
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
            self.reject_signed_operand()?;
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
            self.reject_signed_operand()?;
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
            self.reject_signed_operand()?;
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
