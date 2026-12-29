use potoo_logic_basic_interpreter::run;

fn first_row(source: &str) -> String {
    let window = run(source, |_, _| unreachable!()).unwrap().unwrap();
    (0..window.columns())
        .map(|column| window.cell(0, column).unwrap())
        .collect::<String>()
        .trim_end()
        .to_owned()
}

#[test]
fn windows_paths_can_end_in_a_backslash_before_a_separator() {
    assert_eq!(
        first_row(r#"Escreva "C:\Arquivos\", "|", "\\servidor\pasta\" ' comentário"#),
        r#"C:\Arquivos\|\\servidor\pasta\"#
    );
    assert_eq!(first_row(r#"Escreva "C:\""#), r#"C:\"#);
}

#[test]
fn escaped_quotes_inside_text_can_precede_punctuation() {
    assert_eq!(
        first_row(r#"Escreva "ação \"café\", depois""#),
        r#"ação \"café\", depois"#
    );
}

#[test]
fn text_keeps_unicode_scalars_and_identifiers_do_not_accept_accents() {
    assert_eq!(
        first_row("Memoria X\nX = Separe \"ac\u{0327}a\u{0303}o🙂\", 2, 2\nEscreva X"),
        "c\u{0327}"
    );
    let error = run("Memoria Ação", |_, _| unreachable!()).unwrap_err();
    assert_eq!(error.line(), 1);
}
