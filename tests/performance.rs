use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use potoo_logic_basic_interpreter::run;

struct CountingAllocator;

static TRACK_ALLOCATIONS: AtomicBool = AtomicBool::new(false);
static ALLOCATED_BYTES: AtomicUsize = AtomicUsize::new(0);
static TEST_LOCK: Mutex<()> = Mutex::new(());

// SAFETY: all allocation operations are forwarded unchanged to the system allocator.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record_allocation(layout.size());
        // SAFETY: the layout is forwarded to the allocator that owns this allocation.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        record_allocation(layout.size());
        // SAFETY: the layout is forwarded to the allocator that owns this allocation.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        // SAFETY: the pointer and layout came from the system allocator through this wrapper.
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        record_allocation(new_size);
        // SAFETY: the pointer and layout came from the system allocator through this wrapper.
        unsafe { System.realloc(pointer, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn record_allocation(size: usize) {
    if TRACK_ALLOCATIONS.load(Ordering::Relaxed) {
        ALLOCATED_BYTES.fetch_add(size, Ordering::Relaxed);
    }
}

#[test]
fn writing_a_matrix_memory_does_not_copy_its_contents() {
    let _guard = TEST_LOCK.lock().expect("allocation tests should serialize");
    const ARRAY_LENGTH: usize = 50_000;
    let source = format!("Memoria Matriz({ARRAY_LENGTH})\nEscreva Matriz\nFimPrograma\n");
    ALLOCATED_BYTES.store(0, Ordering::Relaxed);
    TRACK_ALLOCATIONS.store(true, Ordering::Relaxed);
    let result = run(&source, |_, _| {
        unreachable!("program does not request input")
    });
    TRACK_ALLOCATIONS.store(false, Ordering::Relaxed);

    let window = result
        .expect("matrix display should execute")
        .expect("FimPrograma should leave the window open");
    let displayed = (0..8)
        .map(|column| window.cell(0, column).expect("matrix label is visible"))
        .collect::<String>();
    assert_eq!(displayed, "[matriz]");

    let allocated_bytes = ALLOCATED_BYTES.load(Ordering::Relaxed);
    assert!(
        allocated_bytes < 2_500_000,
        "displaying a 50,000-element matrix allocated {allocated_bytes} bytes"
    );
}

#[test]
fn writing_a_single_number_avoids_an_operand_vector() {
    let _guard = TEST_LOCK.lock().expect("allocation tests should serialize");
    const WRITES: usize = 10_000;
    let source = format!(
        "Memoria Valor, Contador\nValor = 123456,78\nContador = 0\nINICIO\nEscreva Valor\nContador++\nSe Contador < {WRITES}\nVaPara INICIO\nFimSe\nFimPrograma\n"
    );
    ALLOCATED_BYTES.store(0, Ordering::Relaxed);
    TRACK_ALLOCATIONS.store(true, Ordering::Relaxed);
    let result = run(&source, |_, _| {
        unreachable!("program does not request input")
    });
    TRACK_ALLOCATIONS.store(false, Ordering::Relaxed);

    let window = result
        .expect("number output should execute")
        .expect("FimPrograma should leave the window open");
    assert_eq!(window.cell(0, 0), Some('1'));

    let allocated_bytes = ALLOCATED_BYTES.load(Ordering::Relaxed);
    assert!(
        allocated_bytes < 950_000,
        "writing 10,000 numbers allocated {allocated_bytes} bytes"
    );
}
