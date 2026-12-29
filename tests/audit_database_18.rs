use std::collections::{BTreeMap, HashMap};
use std::io;

use potoo_logic_basic_interpreter::{Host, HostValue, Records, run_with_host};

#[derive(Default)]
struct DatabaseHost {
    files: HashMap<(String, String), Records>,
    opened: Vec<(String, String, Vec<(String, usize)>)>,
}

impl Host for DatabaseHost {
    fn open_database(
        &mut self,
        directory: &str,
        file: &str,
        fields: &[(String, usize)],
    ) -> io::Result<Records> {
        self.opened
            .push((directory.into(), file.into(), fields.to_vec()));
        Ok(self
            .files
            .get(&(directory.into(), file.into()))
            .cloned()
            .unwrap_or_default())
    }

    fn save_database(&mut self, directory: &str, file: &str, records: &Records) -> io::Result<()> {
        self.files
            .insert((directory.into(), file.into()), records.clone());
        Ok(())
    }
}

#[test]
fn file_names_can_change_after_closing_a_single_definition() {
    let mut host = DatabaseHost::default();
    let window = run_with_host(
        "BD Clientes \"dados\"\n\"Nome\", 20\nFimBD\nAbreBD \"janeiro\"\nClientes.Nome = \"Ada\"\nAdicionaRegistro Clientes\nFechaBD Clientes\nAbreBD \"fevereiro.lba\"\nClientes.Nome = \"Bia\"\nAdicionaRegistro Clientes\nFechaBD Clientes\nAbreBD \"janeiro.LBA\"\nLeRegistro Clientes 0\nEscreva Clientes.Nome\nFechaBD Clientes\nFimPrograma",
        &mut host,
    ).unwrap().unwrap();

    assert_eq!(window.cell(0, 0), Some('A'));
    assert_eq!(
        host.opened
            .iter()
            .map(|(_, file, _)| file.as_str())
            .collect::<Vec<_>>(),
        ["janeiro.LBA", "fevereiro.lba", "janeiro.LBA"]
    );
    assert_eq!(
        host.files[&("dados".into(), "janeiro.LBA".into())][0]
            .as_ref()
            .unwrap()["Nome"],
        HostValue::Text("Ada".into())
    );
    assert_eq!(
        host.files[&("dados".into(), "fevereiro.lba".into())][0]
            .as_ref()
            .unwrap()["Nome"],
        HostValue::Text("Bia".into())
    );
}

#[test]
fn explicit_definition_selects_the_schema_even_when_file_names_match_other_definitions() {
    let mut host = DatabaseHost::default();
    run_with_host(
        "BD Clientes \"clientes\"\n\"Nome\", 20\nFimBD\nBD Produtos \"produtos\"\n\"Codigo\", 6\nFimBD\nAbreBD Clientes, \"Produtos\"\nClientes.Nome = \"Ada\"\nAdicionaRegistro Clientes\nFechaBD Clientes\nAbreBD Produtos, \"Clientes\"\nProdutos.Codigo = 42\nAdicionaRegistro Produtos\nFechaBD Produtos\nFimPrograma",
        &mut host,
    ).unwrap();

    assert_eq!(
        host.opened,
        [
            (
                "clientes".into(),
                "Produtos.LBA".into(),
                vec![("Nome".into(), 20)]
            ),
            (
                "produtos".into(),
                "Clientes.LBA".into(),
                vec![("Codigo".into(), 6)]
            ),
        ]
    );
    assert_eq!(
        host.files[&("clientes".into(), "Produtos.LBA".into())][0]
            .as_ref()
            .unwrap()["Nome"],
        HostValue::Text("Ada".into())
    );
    assert_eq!(
        host.files[&("produtos".into(), "Clientes.LBA".into())][0]
            .as_ref()
            .unwrap()["Codigo"],
        HostValue::Number(42.0)
    );
}

#[test]
fn ambiguous_file_name_never_opens_a_different_definition() {
    let mut host = DatabaseHost::default();
    host.files.insert(
        ("clientes".into(), "Produtos.LBA".into()),
        vec![Some(BTreeMap::from([(
            "Nome".into(),
            HostValue::Text("Ada".into()),
        )]))],
    );
    let original = host.files.clone();
    let result = run_with_host(
        "BD Clientes \"clientes\"\n\"Nome\", 20\nFimBD\nBD Produtos \"produtos\"\n\"Codigo\", 6\nFimBD\nAbreBD \"Produtos\"",
        &mut host,
    );

    assert!(
        result
            .err()
            .unwrap()
            .to_string()
            .contains("database name and file")
    );
    assert!(host.opened.is_empty());
    assert_eq!(host.files, original);
}
