use super::*;

pub(in crate::implementation) fn close_open_databases(
    databases: &mut Databases,
    host: &mut dyn Host,
) -> Result<(), String> {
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
