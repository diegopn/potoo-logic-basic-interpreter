use potoo_logic_basic_interpreter::run;

#[test]
fn rgb_rejects_invalid_components_and_arity() {
    let run_source = |expression| {
        run(
            &format!("Memoria Cor\nCor = {expression}\nFimPrograma"),
            |_, _| unreachable!(),
        )
    };
    assert!(run_source("RGB(0, 128, 255)").is_ok());
    for expression in ["RGB(-1, 0, 0)", "RGB(0, 256, 0)", "RGB(0, 0, 1,5)"] {
        assert!(run_source(expression).is_err(), "{expression}");
    }
}
