type Memories = HashMap<String, Value>;

fn evaluate_operand_text<'a>(
    operand: &'a Operand,
    memories: &'a Memories,
    databases: &Databases,
    host: &mut dyn Host,
    window: &Window,
) -> Result<std::borrow::Cow<'a, str>, String> {
    match &operand.value {
        syntax::Atom::Literal(value) => Ok(value_text(value)),
        syntax::Atom::OutputName(name, original) => Ok(memories
            .get(name)
            .map(value_text)
            .unwrap_or(std::borrow::Cow::Borrowed(original))),
        syntax::Atom::Memory(name) => memories
            .get(name)
            .map(value_text)
            .ok_or_else(|| format!("unknown memory {name}")),
        syntax::Atom::IndexedMemory(name, index) => {
            let index = evaluate(index, memories, databases, host, window)?.index()?;
            match memories.get(name) {
                Some(Value::Array(items)) => match items.get(index) {
                    Some(Some(value)) => Ok(value_text(value)),
                    Some(None) => Ok(std::borrow::Cow::Borrowed("")),
                    None => Err(format!("array index {index} is out of range")),
                },
                Some(_) => Err(format!("{name} is not an array memory")),
                None => Err(format!("unknown array memory {name}")),
            }
        }
        _ => evaluate_operand(operand, memories, databases, host, window)
            .map(|value| std::borrow::Cow::Owned(value.text())),
    }
}

fn value_text(value: &Value) -> std::borrow::Cow<'_, str> {
    match value {
        Value::Text(text) | Value::Object(text) | Value::Sound(text) => {
            std::borrow::Cow::Borrowed(text)
        }
        Value::Logic(true) => std::borrow::Cow::Borrowed("SIM"),
        Value::Logic(false) => std::borrow::Cow::Borrowed("NAO"),
        Value::Array(_) => std::borrow::Cow::Borrowed("[matriz]"),
        _ => std::borrow::Cow::Owned(value.text()),
    }
}

fn evaluate_operand(
    operand: &Operand,
    memories: &Memories,
    databases: &Databases,
    host: &mut dyn Host,
    window: &Window,
) -> Result<Value, String> {
    match &operand.value {
        syntax::Atom::Literal(value) => Ok(value.clone()),
        syntax::Atom::OutputName(name, original) => Ok(memories
            .get(name)
            .cloned()
            .unwrap_or_else(|| Value::Text(original.clone()))),
        syntax::Atom::Memory(name) => memories
            .get(name)
            .cloned()
            .ok_or_else(|| format!("unknown memory {name}")),
        syntax::Atom::DatabaseField(database, field) => databases
            .get(database)
            .ok_or_else(|| format!("unknown database {database}"))?
            .current
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(field))
            .ok_or_else(|| format!("unknown field {database}.{field}"))
            .and_then(|(_, value)| from_host_value(value.clone())),
        syntax::Atom::Reserved(name) => {
            let argument = HostArgument {
                name: None,
                value: HostValue::Text(name.clone()),
            };
            let value = host
                .request(Request {
                    operation: Operation::ReservedMemory,
                    arguments: &[argument],
                    rows: &[],
                    window,
                })
                .map_err(|cause| format!("reserved memory {name}: {cause}"))?
                .ok_or_else(|| format!("host did not return reserved memory {name}"))?;
            match name.as_str() {
                "LINHAMOUSE" | "COLUNAMOUSE" => match value {
                    HostValue::Number(number) if number.is_finite() => Ok(Value::Number(number)),
                    _ => Err(format!("reserved memory {name} must be numeric")),
                },
                "CLIQUEMOUSE" => match value {
                    HostValue::Logic(value) => Ok(Value::Logic(value)),
                    _ => Err("reserved memory CLIQUEMOUSE must be logical".into()),
                },
                "CORATUAL" | "AZUL" | "VERMELHO" | "VERDE" | "AMARELO" | "AZULCLARO"
                | "AZULESCURO" | "VERMELHOESCURO" | "VERDEESCURO" | "AMARELOESCURO" | "PRETO"
                | "BRANCO" => match value {
                    HostValue::Color(red, green, blue) => Ok(Value::Color(red, green, blue)),
                    _ => Err(format!("reserved memory {name} must be a color")),
                },
                _ => from_host_value(value),
            }
        }
        syntax::Atom::Builtin(name, arguments) => {
            evaluate_builtin(name, arguments, memories, databases, host, window)
        }
        syntax::Atom::IndexedMemory(name, index) => {
            let index = evaluate(index, memories, databases, host, window)?.index()?;
            match memories.get(name) {
                Some(Value::Array(items)) => Ok(items
                    .get(index)
                    .ok_or_else(|| format!("array index {index} is out of range"))?
                    .clone()
                    .unwrap_or_else(|| Value::Text(String::new()))),
                Some(_) => Err(format!("{name} is not an array memory")),
                None => Err(format!("unknown array memory {name}")),
            }
        }
    }
}

fn evaluate(
    expression: &Expression,
    memories: &Memories,
    databases: &Databases,
    host: &mut dyn Host,
    window: &Window,
) -> Result<Value, String> {
    fn evaluate_product(
        product: &syntax::Product,
        memories: &Memories,
        databases: &Databases,
        host: &mut dyn Host,
        window: &Window,
    ) -> Result<Value, String> {
        let mut value = evaluate_operand(&product.first, memories, databases, host, window)?;
        for (operator, operand) in &product.rest {
            value = calculate(
                &value,
                *operator,
                &evaluate_operand(operand, memories, databases, host, window)?,
            )?;
        }
        Ok(value)
    }

    let mut value = evaluate_product(&expression.first, memories, databases, host, window)?;
    for (operator, product) in &expression.rest {
        value = calculate(
            &value,
            *operator,
            &evaluate_product(product, memories, databases, host, window)?,
        )?;
    }
    Ok(value)
}

fn evaluate_builtin(
    name: &str,
    arguments: &[Operand],
    memories: &Memories,
    databases: &Databases,
    host: &mut dyn Host,
    window: &Window,
) -> Result<Value, String> {
    let values = arguments
        .iter()
        .map(|argument| evaluate_operand(argument, memories, databases, host, window))
        .collect::<Result<Vec<_>, _>>()?;
    match name {
        "UNIR" => {
            if values.is_empty() {
                return Err("Unir expects at least one value".into());
            }
            Ok(Value::Text(values.iter().map(Value::text).collect()))
        }
        "SEPARE" => {
            if !(2..=3).contains(&values.len()) {
                return Err("Separe expects text, start position, and optional length".into());
            }
            let text = value_text(&values[0]);
            let start = integer_value(&values[1], "Separe start")?;
            if start < 1 {
                return Err("Separe positions start at 1".into());
            }
            let start = usize::try_from(start - 1)
                .map_err(|_| "Separe start is out of range".to_owned())?;
            let length = values
                .get(2)
                .map(|value| integer_value(value, "Separe length"))
                .transpose()?
                .map(|length| {
                    if length < 0 {
                        return Err("Separe length cannot be negative".to_owned());
                    }
                    usize::try_from(length).map_err(|_| "Separe length is out of range".to_owned())
                })
                .transpose()?;
            Ok(Value::Text(
                text.chars()
                    .skip(start)
                    .take(length.unwrap_or(usize::MAX))
                    .collect(),
            ))
        }
        "ALINHA" => {
            if values.len() != 3 {
                return Err("Alinha expects text, field width, and DIR or ESQ".into());
            }
            let text = value_text(&values[0]);
            let width = usize::try_from(integer_value(&values[1], "Alinha width")?)
                .map_err(|_| "Alinha width exceeds addressable size".to_owned())?;
            if width > crate::MAX_ALLOCATION_ELEMENTS {
                return Err("Alinha width exceeds the one-million-character limit".into());
            }
            let direction = value_text(&values[2]);
            if !direction.eq_ignore_ascii_case("DIR") && !direction.eq_ignore_ascii_case("ESQ") {
                return Err("Alinha direction must be DIR or ESQ".into());
            }
            let mut characters = 0;
            let mut bytes = 0usize;
            for character in text.chars().take(width) {
                characters += 1;
                bytes += character.len_utf8();
            }
            let content = &text[..bytes];
            let padding = width - characters;
            let total_bytes = bytes
                .checked_add(padding)
                .ok_or_else(|| "Alinha output exceeds addressable size".to_owned())?;
            let mut aligned = String::new();
            aligned
                .try_reserve_exact(total_bytes)
                .map_err(|cause| format!("Alinha cannot allocate output: {cause}"))?;
            if direction.eq_ignore_ascii_case("DIR") {
                aligned.extend(std::iter::repeat_n(' ', padding));
                aligned.push_str(content);
            } else {
                aligned.push_str(content);
                aligned.extend(std::iter::repeat_n(' ', padding));
            }
            Ok(Value::Text(aligned))
        }
        "FORMATA" => {
            if values.len() != 2 {
                return Err("Formata expects a number and a format mask".into());
            }
            Ok(Value::Text(format_number(&values[0], &values[1].text())?))
        }
        "RGB" => {
            if values.len() != 3 {
                return Err("RGB expects three color components".into());
            }
            let component = |value| {
                let value = integer_value(value, "RGB component")?;
                u8::try_from(value).map_err(|_| "RGB components must be from 0 to 255".to_owned())
            };
            Ok(Value::Color(
                component(&values[0])?,
                component(&values[1])?,
                component(&values[2])?,
            ))
        }
        "TOTALREGISTROS" => {
            if values.len() != 1 {
                return Err("TotalRegistros expects a database name".into());
            }
            let database = databases
                .get(&values[0].text().to_ascii_uppercase())
                .ok_or_else(|| format!("unknown database {}", values[0].text()))?;
            let count = database
                .records
                .as_ref()
                .ok_or_else(|| format!("database {} is not open", values[0].text()))?
                .len();
            Ok(Value::Number(count as f64))
        }
        "PROCURE" => {
            if values.len() < 3 {
                return Err("Procure expects a database, search mode, and value".into());
            }
            let database = databases
                .get(&values[0].text().to_ascii_uppercase())
                .ok_or_else(|| format!("unknown database {}", values[0].text()))?;
            Ok(Value::Number(find_database_record(
                database,
                &values[1].text(),
                &values[2..],
            )?))
        }
        "ALEATORIO" => {
            if values.len() != 1 {
                return Err("Aleatorio expects an inclusive maximum".into());
            }
            let maximum = values[0].number()?;
            if maximum < 0.0 || maximum.fract() != 0.0 {
                return Err("Aleatorio maximum must be a nonnegative integer".into());
            }
            let arguments = [HostArgument {
                name: None,
                value: to_host_value(values[0].clone()),
            }];
            let result = host
                .request(Request {
                    operation: Operation::Random,
                    arguments: &arguments,
                    rows: &[],
                    window,
                })
                .map_err(|cause| format!("Aleatorio: {cause}"))?
                .ok_or_else(|| "Aleatorio did not return a value".to_owned())?;
            let HostValue::Number(number) = result else {
                return Err("Aleatorio must return a number".into());
            };
            if number.fract() != 0.0 || number < 0.0 || number > maximum {
                return Err("Aleatorio result is outside the requested range".into());
            }
            Ok(Value::Number(number))
        }
        "DATA" | "HORA" | "TESTAMOUSE" => {
            let operation = match name {
                "DATA" => Operation::Date,
                "HORA" => Operation::Time,
                "TESTAMOUSE" => Operation::MouseButtons,
                _ => unreachable!("only date, time, and mouse remain host-backed"),
            };
            let host_arguments: Vec<_> = values
                .into_iter()
                .map(|value| HostArgument {
                    name: None,
                    value: to_host_value(value),
                })
                .collect();
            let value = host
                .request(Request {
                    operation,
                    arguments: &host_arguments,
                    rows: &[],
                    window,
                })
                .map_err(|cause| format!("{name}: {cause}"))?
                .ok_or_else(|| format!("{name} did not return a value"))?;
            match name {
                "DATA" | "HORA" => match value {
                    HostValue::Text(text) => Ok(Value::Text(text)),
                    _ => Err(format!("{name} must return text")),
                },
                "TESTAMOUSE" => match value {
                    HostValue::Text(text)
                        if text.len() == 2
                            && text.bytes().all(|byte| matches!(byte, b'0' | b'1')) =>
                    {
                        Ok(Value::Text(text))
                    }
                    _ => Err("TestaMouse must return two 0/1 button states".into()),
                },
                _ => unreachable!("only date, time, and mouse remain host-backed"),
            }
        }
        "ENTRE" => Err("Entre's signature is not defined in the available manual".into()),
        _ => Err(format!("unsupported function {name}")),
    }
}

fn integer_value(value: &Value, description: &str) -> Result<i64, String> {
    let number = value.number()?;
    if number.fract() != 0.0 || number < i64::MIN as f64 || number > i64::MAX as f64 {
        return Err(format!("{description} must be an integer"));
    }
    Ok(number as i64)
}

fn format_number(value: &Value, mask: &str) -> Result<String, String> {
    let number = match value {
        Value::Number(value) => *value,
        Value::Text(value) => value
            .replace('.', "")
            .replace(',', ".")
            .parse::<f64>()
            .map_err(|_| "Formata expects a numeric value".to_owned())?,
        _ => return Err("Formata expects a numeric value".into()),
    };
    if !number.is_finite() {
        return Err("Formata expects a finite number".into());
    }
    let normalized = if mask.eq_ignore_ascii_case("PADRAO") {
        "#.##0,00"
    } else {
        mask
    };
    let (integer_mask, decimal_mask) = normalized
        .split_once(',')
        .map_or((normalized, ""), |(integer, decimal)| (integer, decimal));
    let decimal_places = decimal_mask.chars().count();
    let raw = format!("{:.*}", decimal_places, number.abs());
    let (raw_integer, raw_decimal) = raw.split_once('.').unwrap_or((&raw, ""));
    let minimum_digits = integer_mask
        .chars()
        .filter(|character| *character == '0')
        .count();
    let mut integer = format!("{:0>width$}", raw_integer, width = minimum_digits);
    if integer_mask.contains('.') {
        let mut grouped = String::new();
        for (index, character) in integer.chars().rev().enumerate() {
            if index > 0 && index % 3 == 0 {
                grouped.push('.');
            }
            grouped.push(character);
        }
        integer = grouped.chars().rev().collect();
    }
    let mut result = if raw_decimal.is_empty() {
        integer
    } else {
        format!("{integer},{raw_decimal}")
    };
    let optional_decimal_places = decimal_mask
        .chars()
        .rev()
        .take_while(|character| *character == '#')
        .count();
    for _ in 0..optional_decimal_places {
        if result.ends_with('0') {
            result.pop();
        } else {
            break;
        }
    }
    if result.ends_with(',') {
        result.pop();
    }
    if number.is_sign_negative() {
        result.insert(0, '-');
    }
    Ok(result)
}

fn calculate(left: &Value, operator: Arithmetic, right: &Value) -> Result<Value, String> {
    let left = left.number()?;
    let right = right.number()?;
    let result = match operator {
        Arithmetic::Add => decimal_sum(left, right, false).unwrap_or(left + right),
        Arithmetic::Subtract => decimal_sum(left, right, true).unwrap_or(left - right),
        Arithmetic::Multiply => left * right,
        Arithmetic::Divide | Arithmetic::Remainder if right == 0.0 => {
            return Err("division by zero".into());
        }
        Arithmetic::Divide => left / right,
        Arithmetic::Remainder => left % right,
    };
    if !result.is_finite() {
        return Err("numeric result is out of range".into());
    }
    Ok(Value::Number(result))
}

// Use the shortest decimal forms for sums that fit in i128. Larger values keep
// the existing floating-point behavior.
fn decimal_sum(left: f64, right: f64, subtract: bool) -> Option<f64> {
    if left.fract() == 0.0 && right.fract() == 0.0 {
        return None;
    }

    // The longest ordinary decimal representation of a finite f64 fits here.
    fn formatted<'a>(buffer: &'a mut [u8; 384], args: fmt::Arguments<'_>) -> Option<&'a str> {
        let mut cursor = io::Cursor::new(&mut buffer[..]);
        io::Write::write_fmt(&mut cursor, args).ok()?;
        let length = cursor.position() as usize;
        std::str::from_utf8(&buffer[..length]).ok()
    }

    fn parts(number: f64) -> Option<(i128, u32)> {
        let mut number_buffer = [0; 384];
        let text = formatted(&mut number_buffer, format_args!("{number}"))?;
        let (integer, fraction) = text.split_once('.').unwrap_or((text, ""));
        let mut coefficient_buffer = [0; 384];
        let coefficient = formatted(&mut coefficient_buffer, format_args!("{integer}{fraction}"))?;
        Some((coefficient.parse().ok()?, fraction.len() as u32))
    }

    let (left, left_scale) = parts(left)?;
    let (right, right_scale) = parts(right)?;
    let scale = left_scale.max(right_scale);
    let left = left.checked_mul(10_i128.checked_pow(scale - left_scale)?)?;
    let right = right.checked_mul(10_i128.checked_pow(scale - right_scale)?)?;
    let result = if subtract {
        left.checked_sub(right)?
    } else {
        left.checked_add(right)?
    };
    let mut result_buffer = [0; 384];
    formatted(&mut result_buffer, format_args!("{result}e-{scale}"))?
        .parse()
        .ok()
}

fn check(
    condition: &Condition,
    memories: &Memories,
    databases: &Databases,
    host: &mut dyn Host,
    window: &Window,
) -> Result<bool, String> {
    for conjunction in condition {
        let mut matches = true;
        for comparison in conjunction {
            let left = evaluate_operand(&comparison.left, memories, databases, host, window)?;
            let right = evaluate_operand(&comparison.right, memories, databases, host, window)?;
            let ordering = match (&left, &right) {
                (Value::Number(left), Value::Number(right)) => left.partial_cmp(right),
                (Value::Text(left), Value::Text(right)) => Some(left.cmp(right)),
                (Value::Logic(left), Value::Logic(right)) => Some(left.cmp(right)),
                (Value::Object(left), Value::Object(right))
                | (Value::Sound(left), Value::Sound(right)) => Some(left.cmp(right)),
                (Value::Color(lr, lg, lb), Value::Color(rr, rg, rb)) => {
                    Some((lr, lg, lb).cmp(&(rr, rg, rb)))
                }
                (Value::Number(left), Value::Text(_)) => comparison
                    .right
                    .decimal
                    .and_then(|right| left.partial_cmp(&right)),
                (Value::Text(_), Value::Number(right)) => comparison
                    .left
                    .decimal
                    .and_then(|left| left.partial_cmp(right)),
                _ => None,
            };
            matches &= match (comparison.operator, ordering) {
                (Comparison::Equal, ordering) => ordering == Some(Ordering::Equal),
                (Comparison::NotEqual, ordering) => ordering != Some(Ordering::Equal),
                (_, None) => return Err("cannot order values of different types".into()),
                (Comparison::Less, Some(ordering)) => ordering.is_lt(),
                (Comparison::LessOrEqual, Some(ordering)) => ordering.is_le(),
                (Comparison::Greater, Some(ordering)) => ordering.is_gt(),
                (Comparison::GreaterOrEqual, Some(ordering)) => ordering.is_ge(),
            };
        }
        if matches {
            return Ok(true);
        }
    }
    Ok(false)
}
