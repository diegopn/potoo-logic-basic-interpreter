use potoo_logic_basic_interpreter::run;

fn output(source: &str) -> String {
    let window = run(source, |_, _| {
        unreachable!("program does not request input")
    })
    .expect("program should execute")
    .expect("window should remain open");
    (0..window.rows())
        .map(|row| {
            (0..window.columns())
                .map(|column| window.cell(row, column).expect("visible cell"))
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn decimal_sum_is_displayed_and_compared_as_written() {
    assert_eq!(
        output(
            "Memoria X\nX = 0,1 + 0,2\nEscreva X, \"|\"\nSe X = \"0,3\"\nEscreva \"igual\"\nCasoContrario\nEscreva \"diferente\"\nFimSe\nFimPrograma"
        ),
        "0,3|\nigual"
    );
}

#[test]
fn decimal_subtraction_and_negatives_keep_the_written_digits() {
    assert_eq!(
        output(
            "Memoria X, Y, Z\nX = 0,3 - 0,2\nY = -0,1 - 0,2\nZ = -0,1 + 0,2\nEscreva X, \"|\", Y, \"|\", Z\nFimPrograma"
        ),
        "0,1|-0,3|0,1"
    );
}

#[test]
fn large_and_nearby_decimals_are_not_compared_with_a_tolerance() {
    assert_eq!(
        output(
            "Memoria X, Y\nX = 999999999999 + 0,1 + 0,2\nY = 0,30000000000000004\nEscreva X, \"|\"\nSe Y > \"0,3\"\nEscreva \"distinto\"\nFimSe\nFimPrograma"
        ),
        "999999999999,3|\ndistinto"
    );
}

#[test]
fn subtraction_preserves_the_difference_between_nearby_decimals() {
    assert_eq!(
        output("Memoria X\nX = 0,00000000000000004 + 0,3\nEscreva X\nFimPrograma"),
        "0,30000000000000004"
    );
}

#[test]
fn decimal_addition_keeps_long_fractional_digits() {
    assert_eq!(
        output("Memoria X\nX = 0,30000000000000004 - 0,3\nEscreva X\nFimPrograma"),
        "0,00000000000000004"
    );
}
