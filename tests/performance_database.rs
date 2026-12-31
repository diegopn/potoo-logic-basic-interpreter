use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    static COUNTS: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
}
struct CountingAllocator;
fn record(size: usize) {
    let _ = COUNTS.try_with(|counts| {
        if let Some((calls, bytes)) = counts.get() {
            counts.set(Some((calls + 1, bytes + size)));
        }
    });
}
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record(layout.size());
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        record(layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        record(size);
        unsafe { System.realloc(pointer, layout, size) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}
#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;
fn measure<T>(work: impl FnOnce() -> T) -> (T, (usize, usize)) {
    COUNTS.with(|counts| counts.set(Some((0, 0))));
    let value = work();
    let counts = COUNTS.with(|counts| counts.replace(None).unwrap());
    (value, counts)
}

use potoo_logic_basic_interpreter::{Host, HostValue, Records, run_with_host};
use std::{collections::BTreeMap, io};
struct DatabaseHost(Records);
impl Host for DatabaseHost {
    fn open_database(&mut self, _: &str, _: &str, _: &[(String, usize)]) -> io::Result<Records> {
        Ok(self.0.clone())
    }
    fn save_database(&mut self, _: &str, _: &str, _: &Records) -> io::Result<()> {
        Ok(())
    }
}
#[test]
fn repeated_ordered_reads_reuse_the_same_view() {
    let rows = (0..1000)
        .rev()
        .map(|i| {
            Some(BTreeMap::from([(
                "Nota".into(),
                HostValue::Number(i as f64),
            )]))
        })
        .collect::<Records>();
    let read = |iterations| {
        let mut host = DatabaseHost(rows.clone());
        let source = format!(
            "Memoria Contador\nBD Itens \".\"\n\"Nota\", 6\nFimBD\nAbreBD Itens \"dados\"\nOrdemBD Itens, \"Nota\"\nContador = 0\nINICIO\nLeRegistro Itens 0\nContador++\nSe Contador < {iterations}\nVaPara INICIO\nFimSe\nFechaBD Itens\nFimPrograma"
        );
        let (result, counts) = measure(|| run_with_host(&source, &mut host));
        result.unwrap();
        counts
    };
    let one = read(1);
    let many = read(100);
    eprintln!("Logic Basic ordered reads: 1={one:?}, 100={many:?}");
    assert!(
        many.1.saturating_sub(one.1) < 100_000,
        "ordered reads allocated {one:?} vs {many:?}"
    );
}

#[test]
fn ordered_view_is_invalidated_after_mutations() {
    let rows = [3.0, 1.0, 2.0]
        .into_iter()
        .map(|number| Some(BTreeMap::from([("Nota".into(), HostValue::Number(number))])))
        .collect();
    let mut host = DatabaseHost(rows);
    let source = r#"BD Itens "."
"Nota", 6
FimBD
AbreBD Itens "dados"
OrdemBD Itens, "Nota"
LeRegistro Itens 0
Escreva Itens.Nota
OrdemBD Itens, Sequencial
LeRegistro Itens 0
Escreva Itens.Nota
OrdemBD Itens, "Nota"
ExcluiRegistro Itens 0
LeRegistro Itens 0
Escreva Itens.Nota
Itens.Nota = 0
AdicionaRegistro Itens
LeRegistro Itens 0
Escreva Itens.Nota
LimpaBD Itens
LeRegistro Itens 0
Escreva Itens.Nota
FechaBD Itens
FimPrograma"#;
    let window = run_with_host(source, &mut host).unwrap().unwrap();
    let output: String = (0..5).filter_map(|row| window.cell(row, 0)).collect();
    assert_eq!(output, "13200");
}
