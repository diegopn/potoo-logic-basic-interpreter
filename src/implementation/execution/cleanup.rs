use super::*;

pub(in crate::implementation) fn close_open_databases(
    databases: &mut Databases,
    host: &mut dyn Host,
) -> Result<(), String> {
    let mut first_error = None;
    for (name, table) in databases {
        let Some(file) = table.file.clone() else {
            continue;
        };
        let save = match table.records.as_ref() {
            Some(records) => host
                .save_database(&table.directory, &file, records)
                .map_err(|cause| format!("database {name} save on close: {cause}")),
            None => Err(format!("database {name} has a filename but is not open")),
        };
        let close = host
            .close_database(&table.directory, &file)
            .map_err(|cause| format!("database {name} close: {cause}"));
        if close.is_ok() {
            table.file = None;
            table.records = None;
            table.view = Default::default();
        }
        if first_error.is_none() {
            first_error = save.err().or_else(|| close.err());
        }
    }
    first_error.map_or(Ok(()), Err)
}
