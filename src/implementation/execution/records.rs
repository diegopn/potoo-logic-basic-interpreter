use super::*;

pub(in crate::implementation) fn blank_record(fields: &[(String, usize)]) -> Record {
    fields
        .iter()
        .map(|(name, _)| (name.clone(), HostValue::Text(String::new())))
        .collect()
}

pub(in crate::implementation) fn normalize_record(
    fields: &[(String, usize)],
    record: &Record,
) -> Record {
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

pub(in crate::implementation) fn build_record(
    fields: &[(String, usize)],
    current: &Record,
) -> Record {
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
