fn execute_database(
    operation: Operation,
    arguments: &[Value],
    databases: &mut Databases,
    host: &mut dyn Host,
    window: &Window,
) -> Result<(), String> {
    let first = arguments
        .first()
        .ok_or_else(|| format!("{operation:?} requires a database name or file name"))?;
    let name = if operation == Operation::DatabaseOpen && arguments.len() == 1 {
        match databases.len() {
            0 => return Err("AbreBD requires a declared database".into()),
            1 => databases.keys().next().expect("one database is registered").clone(),
            _ => return Err(
                "AbreBD with multiple definitions requires a database name and file, for example AbreBD Clientes, \"janeiro\"".into()
            ),
        }
    } else {
        first.text().to_ascii_uppercase()
    };
    let table = databases
        .get(&name)
        .ok_or_else(|| format!("unknown database {name}"))?;
    match operation {
        Operation::DatabaseOpen => {
            if table.records.is_some() {
                return Err(format!("database {name} is already open"));
            }
            let directory = table.directory.clone();
            let fields = table.fields.clone();
            let file = if arguments.len() == 1 {
                arguments[0].text()
            } else {
                arguments[1].text()
            };
            let file = if file.to_ascii_lowercase().ends_with(".lba") {
                file
            } else {
                format!("{file}.LBA")
            };
            let mut records = host
                .open_database(&directory, &file, &fields)
                .map_err(|cause| format!("AbreBD: {cause}"))?;
            for record in records.iter_mut().flatten() {
                *record = normalize_record(&fields, record);
            }
            let table = databases
                .get_mut(&name)
                .expect("database remains registered while opening");
            table.file = Some(file);
            table.records = Some(records);
            table.view = Default::default();
            table.current = blank_record(&table.fields);
        }
        Operation::DatabaseClose => {
            let (directory, file, records) = (
                table.directory.clone(),
                table
                    .file
                    .clone()
                    .ok_or_else(|| format!("database {name} is not open"))?,
                table
                    .records
                    .clone()
                    .ok_or_else(|| format!("database {name} is not open"))?,
            );
            let save = host.save_database(&directory, &file, &records)
                .map_err(|cause| format!("FechaBD save: {cause}"));
            let close = host.close_database(&directory, &file)
                .map_err(|cause| format!("FechaBD: {cause}"));
            if close.is_err() {
                return save.and(close);
            }
            let table = databases
                .get_mut(&name)
                .expect("database remains registered while closing");
            table.file = None;
            table.records = None;
            table.view = Default::default();
            save?;
        }
        Operation::DatabaseAppend => {
            let (directory, file, records) = {
                let table = databases
                    .get(&name)
                    .expect("database remains registered while appending");
                let records = table
                    .records
                    .as_ref()
                    .ok_or_else(|| format!("database {name} is not open"))?;
                let mut next_records = records.clone();
                next_records.push(Some(build_record(&table.fields, &table.current)));
                (
                    table.directory.clone(),
                    table.file.clone().expect("open database has a filename"),
                    next_records,
                )
            };
            host.save_database(&directory, &file, &records)
                .map_err(|cause| format!("AdicionaRegistro: {cause}"))?;
            let table = databases
                .get_mut(&name)
                .expect("database remains registered after appending");
            table.records = Some(records);
            table.view = Default::default();
            table.current = blank_record(&table.fields);
        }
        Operation::DatabaseRead => {
            let index = arguments
                .get(1)
                .ok_or("LeRegistro requires a record position")?
                .number()
                .map_err(|cause| format!("LeRegistro: {cause}"))?;
            if index < 0.0 || index.fract() != 0.0 || index > usize::MAX as f64 {
                return Err("LeRegistro position must be a nonnegative integer".into());
            }
            let records = table
                .records
                .as_ref()
                .ok_or_else(|| format!("database {name} is not open"))?;
            let physical = database_view(table)
                .get(index as usize)
                .copied()
                .ok_or_else(|| format!("record position {index} is out of range"))?;
            let record = records
                .get(physical)
                .cloned()
                .ok_or_else(|| format!("record position {index} is out of range"))?;
            let table = databases
                .get_mut(&name)
                .expect("database remains registered while reading");
            table.current = record.unwrap_or_else(|| blank_record(&table.fields));
        }
        Operation::DatabaseDelete => {
            let index = arguments
                .get(1)
                .ok_or("ExcluiRegistro requires a record position")?
                .number()
                .map_err(|cause| format!("ExcluiRegistro: {cause}"))?;
            if index < 0.0 || index.fract() != 0.0 || index > usize::MAX as f64 {
                return Err("ExcluiRegistro position must be a nonnegative integer".into());
            }
            let (directory, file, records) = {
                let table = databases
                    .get(&name)
                    .expect("database remains registered while deleting");
                let current_records = table
                    .records
                    .as_ref()
                    .ok_or_else(|| format!("database {name} is not open"))?;
                let physical = database_view(table)
                    .get(index as usize)
                    .copied()
                    .ok_or_else(|| format!("record position {index} is out of range"))?;
                if current_records[physical].is_none() {
                    return Err(format!("record position {index} is already deleted"));
                }
                let mut next_records = current_records.clone();
                next_records[physical] = None;
                (
                    table.directory.clone(),
                    table.file.clone().expect("open database has a filename"),
                    next_records,
                )
            };
            host.save_database(&directory, &file, &records)
                .map_err(|cause| format!("ExcluiRegistro: {cause}"))?;
            let table = databases
                .get_mut(&name)
                .expect("database remains registered after deleting");
            table.records = Some(records);
            table.view = Default::default();
        }
        Operation::DatabaseOrder => {
            let order = arguments
                .iter()
                .skip(1)
                .map(Value::text)
                .collect::<Vec<_>>();
            let table = databases
                .get_mut(&name)
                .expect("database remains registered while ordering");
            if table.records.is_none() {
                return Err(format!("database {name} is not open"));
            }
            if order
                .first()
                .is_some_and(|field| field.eq_ignore_ascii_case("SEQUENCIAL"))
            {
                table.order = None;
                table.view = Default::default();
            } else if order.is_empty() {
                return Err("OrdemBD requires at least one field or Sequencial".into());
            } else {
                for field in &order {
                    if !table
                        .fields
                        .iter()
                        .any(|(defined, _)| defined.eq_ignore_ascii_case(field))
                    {
                        return Err(format!("unknown field {name}.{field}"));
                    }
                }
                table.order = Some(order);
                table.view = Default::default();
            }
        }
        Operation::DatabaseCompact => {
            let (directory, file, records) = {
                let table = databases
                    .get(&name)
                    .expect("database remains registered while compacting");
                let current_records = table
                    .records
                    .as_ref()
                    .ok_or_else(|| format!("database {name} is not open"))?;
                let mut next_records = current_records.clone();
                next_records.retain(Option::is_some);
                (
                    table.directory.clone(),
                    table.file.clone().expect("open database has a filename"),
                    next_records,
                )
            };
            host.save_database(&directory, &file, &records)
                .map_err(|cause| format!("LimpaBD: {cause}"))?;
            let table = databases
                .get_mut(&name)
                .expect("database remains registered after compacting");
            table.records = Some(records);
            table.view = Default::default();
        }
        _ => return Err(format!("unsupported database operation {operation:?}")),
    }
    let _ = window;
    Ok(())
}

fn database_view(table: &Database) -> &[usize] {
    table.view.get_or_init(|| {
        let Some(records) = table.records.as_ref() else {
            return Vec::new();
        };
        let mut positions: Vec<_> = (0..records.len()).collect();
        if let Some(fields) = &table.order {
            positions.sort_by(|left, right| match (&records[*left], &records[*right]) {
                (Some(left), Some(right)) => compare_records(left, right, fields),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            });
        }
        positions
    })
}

fn compare_records(left: &Record, right: &Record, fields: &[String]) -> Ordering {
    fields
        .iter()
        .map(|field| {
            let left = left
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(field))
                .map(|(_, value)| value);
            let right = right
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(field))
                .map(|(_, value)| value);
            compare_database_values(left, right)
        })
        .find(|ordering| *ordering != Ordering::Equal)
        .unwrap_or(Ordering::Equal)
}

fn compare_database_values(left: Option<&HostValue>, right: Option<&HostValue>) -> Ordering {
    match (left, right) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (Some(left), Some(right)) => {
            let type_order = database_value_rank(left).cmp(&database_value_rank(right));
            if type_order != Ordering::Equal {
                return type_order;
            }
            match (left, right) {
                (HostValue::Number(left), HostValue::Number(right)) => {
                    if left == right {
                        Ordering::Equal
                    } else {
                        left.total_cmp(right)
                    }
                }
                (HostValue::Text(left), HostValue::Text(right))
                | (HostValue::Object(left), HostValue::Object(right))
                | (HostValue::Sound(left), HostValue::Sound(right)) => left.cmp(right),
                (HostValue::Logic(left), HostValue::Logic(right)) => left.cmp(right),
                (HostValue::Color(lr, lg, lb), HostValue::Color(rr, rg, rb)) => {
                    (lr, lg, lb).cmp(&(rr, rg, rb))
                }
                (HostValue::Array(left), HostValue::Array(right)) => {
                    for (left, right) in left.iter().zip(right) {
                        let order = compare_database_values(left.as_ref(), right.as_ref());
                        if order != Ordering::Equal {
                            return order;
                        }
                    }
                    left.len().cmp(&right.len())
                }
                _ => Ordering::Equal,
            }
        }
    }
}

fn database_value_rank(value: &HostValue) -> u8 {
    match value {
        HostValue::Number(_) => 0,
        HostValue::Text(_) => 1,
        HostValue::Logic(_) => 2,
        HostValue::Object(_) => 3,
        HostValue::Sound(_) => 4,
        HostValue::Color(_, _, _) => 5,
        HostValue::Array(_) => 6,
    }
}

fn find_database_record(table: &Database, mode: &str, search: &[Value]) -> Result<f64, String> {
    let fields = table
        .order
        .as_ref()
        .ok_or_else(|| "Procure requires an active OrdemBD index".to_owned())?;
    if search.is_empty() || search.len() > fields.len() {
        return Err("Procure needs search values matching the active index".into());
    }
    let records = table
        .records
        .as_ref()
        .ok_or_else(|| "database is not open".to_owned())?;
    let view = database_view(table);
    let matches = view
        .iter()
        .enumerate()
        .filter_map(|(position, physical)| {
            let record = records[*physical].as_ref()?;
            let exact = search.iter().enumerate().all(|(index, target)| {
                let field = &fields[index];
                let value = record
                    .iter()
                    .find(|(name, _)| name.eq_ignore_ascii_case(field))
                    .map(|(_, value)| value);
                compare_database_values(value, Some(&to_host_value(target.clone())))
                    == Ordering::Equal
            });
            exact.then_some(position)
        })
        .collect::<Vec<_>>();
    match mode.to_ascii_uppercase().as_str() {
        "PRIMEIRO" => Ok(matches.first().map_or(-1.0, |position| *position as f64)),
        "ULTIMO" => Ok(matches.last().map_or(-1.0, |position| *position as f64)),
        "PROXIMO" => {
            if let Some(Value::Number(target)) = search.last() {
                let prefix = &search[..search.len() - 1];
                let field = &fields[prefix.len()];
                let nearest = view
                    .iter()
                    .enumerate()
                    .filter_map(|(position, physical)| {
                        let row = records[*physical].as_ref()?;
                        if !prefix.iter().enumerate().all(|(index, value)| {
                            let field = &fields[index];
                            let actual = row
                                .iter()
                                .find(|(name, _)| name.eq_ignore_ascii_case(field))
                                .map(|(_, value)| value);
                            compare_database_values(actual, Some(&to_host_value(value.clone())))
                                == Ordering::Equal
                        }) {
                            return None;
                        }
                        let HostValue::Number(value) = row
                            .iter()
                            .find(|(name, _)| name.eq_ignore_ascii_case(field))
                            .map(|(_, value)| value)?
                        else {
                            return None;
                        };
                        value.is_finite().then_some((
                            position,
                            (value - target).abs(),
                            (value / 2.0 - target / 2.0).abs(),
                            value < target,
                        ))
                    })
                    .min_by(|left, right| {
                        left.1
                            .total_cmp(&right.1)
                            .then_with(|| left.2.total_cmp(&right.2))
                            .then_with(|| left.3.cmp(&right.3))
                    });
                if let Some((position, ..)) = nearest {
                    return Ok(position as f64);
                }
            }
            let record = view
                .iter()
                .enumerate()
                .filter_map(|(position, physical)| {
                    let row = records[*physical].as_ref()?;
                    let ordering = search
                        .iter()
                        .enumerate()
                        .map(|(index, target)| {
                            let field = &fields[index];
                            let value = row
                                .iter()
                                .find(|(name, _)| name.eq_ignore_ascii_case(field))
                                .map(|(_, value)| value);
                            compare_database_values(value, Some(&to_host_value(target.clone())))
                        })
                        .find(|ordering| *ordering != Ordering::Equal)
                        .unwrap_or(Ordering::Equal);
                    (ordering != Ordering::Less).then_some(position)
                })
                .next()
                .or_else(|| {
                    view.iter()
                        .rposition(|physical| records[*physical].is_some())
                });
            Ok(record.map_or(-1.0, |position| position as f64))
        }
        _ => Err("Procure expects Primeiro, Ultimo, or Proximo".into()),
    }
}

fn to_host_value(value: Value) -> HostValue {
    match value {
        Value::Text(text) => HostValue::Text(text),
        Value::Number(number) => HostValue::Number(number),
        Value::Logic(value) => HostValue::Logic(value),
        Value::Object(key) => HostValue::Object(key),
        Value::Sound(key) => HostValue::Sound(key),
        Value::Color(r, g, b) => HostValue::Color(r, g, b),
        Value::Array(values) => HostValue::Array(
            values
                .into_iter()
                .map(|value| value.map(to_host_value))
                .collect(),
        ),
    }
}

fn from_host_value(value: HostValue) -> Result<Value, String> {
    fn convert(value: HostValue, depth: usize) -> Result<Value, String> {
        if depth > 64 { return Err("host value nesting exceeds limit".into()); }
        Ok(match value {
            HostValue::Text(text) => Value::Text(text),
            HostValue::Object(key) => Value::Object(key),
            HostValue::Sound(key) => Value::Sound(key),
            HostValue::Number(number) if number.is_finite() => Value::Number(number),
            HostValue::Number(_) => return Err("host number must be finite".into()),
            HostValue::Logic(value) => Value::Logic(value),
            HostValue::Color(r, g, b) => Value::Color(r, g, b),
            HostValue::Array(values) => Value::Array(values.into_iter()
                .map(|value| value.map(|value| convert(value, depth + 1)).transpose())
                .collect::<Result<_, _>>()?),
        })
    }
    convert(value, 0)
}

fn to_host_memory(value: Value) -> HostMemory {
    match value {
        Value::Array(values) => HostMemory::Array(
            values
                .into_iter()
                .map(|value| value.map(to_host_value))
                .collect(),
        ),
        value => HostMemory::Scalar(to_host_value(value)),
    }
}

fn from_host_memory(value: HostMemory) -> Result<Value, String> {
    match value {
        HostMemory::Array(values) => from_host_value(HostValue::Array(values)),
        HostMemory::Scalar(value) => from_host_value(value),
    }
}

struct CallbackHost<F>(F);

impl<F> Host for CallbackHost<F>
where
    F: FnMut(&str, &Window) -> io::Result<String>,
{
    fn request(&mut self, request: Request<'_>) -> io::Result<Option<HostValue>> {
        if request.operation != Operation::InputText {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                format!("{:?} is unavailable", request.operation),
            ));
        }
        let prompt = request
            .arguments
            .first()
            .map(|argument| argument.value.text())
            .unwrap_or_default();
        (self.0)(&prompt, request.window).map(|text| Some(HostValue::Text(text)))
    }
}
