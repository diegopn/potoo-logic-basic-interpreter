use std::collections::BTreeMap;
use std::io;

use potoo_logic_basic_interpreter::{Host, HostValue, Records, run_with_host};

struct DatabaseHost(Records);

impl Host for DatabaseHost {
    fn open_database(&mut self, _: &str, _: &str, _: &[(String, usize)]) -> io::Result<Records> {
        Ok(self.0.clone())
    }

    fn save_database(&mut self, _: &str, _: &str, records: &Records) -> io::Result<()> {
        self.0 = records.clone();
        Ok(())
    }
}

fn row(group: &str, score: f64) -> BTreeMap<String, HostValue> {
    BTreeMap::from([
        ("Grupo".into(), HostValue::Text(group.into())),
        ("Nota".into(), HostValue::Number(score)),
    ])
}

#[test]
fn nearest_numeric_key_uses_both_sides_of_a_composite_index() {
    let mut host = DatabaseHost(vec![
        Some(row("B", 5.0)),
        None,
        Some(row("A", 20.0)),
        Some(row("A", 10.0)),
    ]);
    let window = run_with_host(
        "Memoria A, B, C, D, G, F\nBD Itens \".\"\n\"Grupo\", 10\n\"Nota\", 6\nFimBD\nAbreBD Itens \"dados\"\nOrdemBD Itens, \"Grupo\", \"Nota\"\nA = Procure Itens, Proximo, \"A\", 11\nB = Procure Itens, Proximo, \"A\", 19\nC = Procure Itens, Proximo, \"A\", 0\nD = Procure Itens, Proximo, \"A\", 90\nG = Procure Itens, Proximo, \"A\", 15\nF = Procure Itens, Proximo, \"B\", 0\nEscreva A, B, C, D, G, F\nFechaBD Itens\nFimPrograma",
        &mut host,
    )
    .unwrap()
    .unwrap();
    let output: String = (0..6)
        .map(|column| window.cell(0, column).unwrap())
        .collect();
    assert_eq!(output, "010112");
}

#[test]
fn deleted_slots_remain_counted_until_compaction_and_are_skipped_by_search() {
    let mut host = DatabaseHost(vec![
        Some(row("B", 5.0)),
        Some(row("A", 20.0)),
        Some(row("A", 10.0)),
    ]);
    let window = run_with_host(
        "Memoria Antes, Depois, Achado\nBD Itens \".\"\n\"Grupo\", 10\n\"Nota\", 6\nFimBD\nAbreBD Itens \"dados\"\nOrdemBD Itens, \"Grupo\", \"Nota\"\nExcluiRegistro Itens 0\nAntes = TotalRegistros Itens\nAchado = Procure Itens, Primeiro, \"A\", 10\nLimpaBD Itens\nDepois = TotalRegistros Itens\nLeRegistro Itens 0\nEscreva Antes, \":\", Depois, \":\", Achado, \":\", Itens.Grupo, \":\", Itens.Nota\nFechaBD Itens\nFimPrograma",
        &mut host,
    )
    .unwrap()
    .unwrap();
    let output: String = (0..9)
        .map(|column| window.cell(0, column).unwrap())
        .collect();
    assert_eq!(output, "3:2:-1:A:");
    assert_eq!(host.0.len(), 2);
}

#[test]
fn nearest_text_key_at_index_boundaries_finds_a_live_record() {
    let mut host = DatabaseHost(vec![Some(row("B", 5.0)), None, Some(row("A", 10.0))]);
    let window = run_with_host(
        "Memoria Antes, Depois\nBD Itens \".\"\n\"Grupo\", 10\n\"Nota\", 6\nFimBD\nAbreBD Itens \"dados\"\nOrdemBD Itens, \"Grupo\"\nAntes = Procure Itens, Proximo, \"0\"\nDepois = Procure Itens, Proximo, \"Z\"\nEscreva Antes, \":\", Depois\nFechaBD Itens\nFimPrograma",
        &mut host,
    )
    .unwrap()
    .unwrap();
    let output: String = (0..3)
        .map(|column| window.cell(0, column).unwrap())
        .collect();
    assert_eq!(output, "0:1");
}
