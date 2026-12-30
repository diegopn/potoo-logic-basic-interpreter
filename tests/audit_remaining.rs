use potoo_logic_basic_interpreter::{
    Host, HostMemory, HostValue, Request, Snapshot, Window, run_with_host,
};
use std::collections::BTreeMap;
use std::io;

#[derive(Default)]
struct TestHost {
    snapshot: Option<Snapshot>,
    child: Option<String>,
    interrupt: bool,
    locations: Vec<(Option<String>, usize)>,
}
impl Host for TestHost {
    fn request(&mut self, _: Request<'_>) -> io::Result<Option<HostValue>> {
        if self.interrupt {
            return Err(io::ErrorKind::Interrupted.into());
        }
        Ok(Some(HostValue::Number(f64::NAN)))
    }
    fn load_memories(&mut self, _: &str) -> io::Result<Option<Snapshot>> {
        Ok(self.snapshot.clone())
    }
    fn checkpoint_source(&mut self, path: Option<&str>, line: usize) -> io::Result<()> {
        self.locations.push((path.map(str::to_owned), line));
        Ok(())
    }
    fn load_program(&mut self, _: &str) -> io::Result<String> {
        Ok(self.child.clone().unwrap())
    }
    fn window_changed(&mut self, _: &Window) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn host_interrupts_keep_their_classification() {
    let mut host = TestHost {
        interrupt: true,
        ..Default::default()
    };
    let error = run_with_host("Menu \"Escolha\"\n\"Um\"\nFimMenu", &mut host).unwrap_err();
    assert!(error.was_stopped());
    let error = run_with_host("Escreva AZUL", &mut host).unwrap_err();
    assert!(error.was_stopped());
}

#[test]
fn loaded_and_removed_names_are_resolved_at_runtime() {
    let mut host = TestHost {
        snapshot: Some(BTreeMap::from([(
            "EXTRA".into(),
            HostMemory::Scalar(HostValue::Number(7.0)),
        )])),
        ..Default::default()
    };
    let window = run_with_host(
        "CarregaMemoria \"a\"\nExtra = 8\nEscreva Extra\nFimPrograma",
        &mut host,
    )
    .unwrap()
    .unwrap();
    assert_eq!(window.cell(0, 0), Some('8'));
    let window = run_with_host(
        "Memoria X\nX = 1\nApagaMemoria X\nEscreva X\nFimPrograma",
        &mut host,
    )
    .unwrap()
    .unwrap();
    assert_eq!(window.cell(0, 0), Some('X'));
}

#[test]
fn rejects_nonfinite_host_values_in_nested_snapshots() {
    let mut host = TestHost {
        snapshot: Some(BTreeMap::from([(
            "X".into(),
            HostMemory::Array(vec![Some(HostValue::Number(f64::INFINITY))]),
        )])),
        ..Default::default()
    };
    let error = run_with_host("CarregaMemoria \"a\"", &mut host).unwrap_err();
    assert!(error.to_string().contains("finite"));
}

#[test]
fn block_diagnostics_use_the_row_and_labels_need_no_jump() {
    let mut host = TestHost::default();
    let error = run_with_host("Cria Objeto\nX = \"foto\"\nFimCria", &mut host).unwrap_err();
    assert_eq!(error.line(), 2);
    let error = run_with_host("Menu \"Escolha\"\n\"Um\",\nFimMenu", &mut host).unwrap_err();
    assert_eq!(error.line(), 2);
    assert!(run_with_host("Rotulo\nFimPrograma", &mut host).is_ok());
}

#[test]
fn loaded_program_shares_existing_memories_even_when_redeclared() {
    let mut host = TestHost {
        child: Some("Memoria X\nX = X + 1\nFimPrograma".into()),
        ..Default::default()
    };
    let window = run_with_host(
        "Memoria X\nX = 7\nCarregaPrograma \"child\"\nEscreva X\nFimPrograma",
        &mut host,
    )
    .unwrap()
    .unwrap();
    assert_eq!(window.cell(0, 0), Some('8'));
    host.child = Some("X = 9\nFimPrograma".into());
    let window = run_with_host(
        "Memoria X\nCarregaPrograma \"child\"\nEscreva X\nFimPrograma",
        &mut host,
    )
    .unwrap()
    .unwrap();
    assert_eq!(window.cell(0, 0), Some('9'));
}

#[test]
fn loaded_program_checkpoints_identify_the_source() {
    let mut host = TestHost {
        child: Some("Escreva \"filho\"\nFimPrograma".into()),
        ..Default::default()
    };
    run_with_host("CarregaPrograma \"child.lbc\"\nFimPrograma", &mut host).unwrap();
    assert_eq!(
        host.locations,
        vec![
            (None, 1),
            (Some("child.lbc".into()), 1),
            (Some("child.lbc".into()), 2),
            (None, 2)
        ]
    );
}

#[test]
fn rejects_oversized_allocations_before_reserving_memory() {
    for source in [
        "Memoria Itens(1000001)",
        "Janela Resolucao = 1001, 1000",
        "Memoria Texto\nTexto = Alinha \"x\", 1000001, DIR",
    ] {
        let error = run_with_host(source, &mut TestHost::default()).unwrap_err();
        assert!(error.to_string().contains("limit"), "{source}: {error}");
    }
}
