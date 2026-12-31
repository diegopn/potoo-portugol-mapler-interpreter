use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use potoo_mapler_interpreter::{InputPrompt, RuntimeIo, execute};

struct CountingAllocator;

static TRACK_ALLOCATIONS: AtomicBool = AtomicBool::new(false);
static ALLOCATION_COUNT: AtomicUsize = AtomicUsize::new(0);
static TEST_LOCK: Mutex<()> = Mutex::new(());

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record_allocation();
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        record_allocation();
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        record_allocation();
        unsafe { System.realloc(pointer, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn record_allocation() {
    if TRACK_ALLOCATIONS.load(Ordering::Relaxed) {
        ALLOCATION_COUNT.fetch_add(1, Ordering::Relaxed);
    }
}

struct QuietIo;

impl RuntimeIo for QuietIo {
    fn write(&mut self, _text: &str) {}

    fn read_line(&mut self, _prompt: &InputPrompt) -> Result<String, String> {
        Err("unexpected input".to_owned())
    }
}

#[test]
fn repeated_module_calls_do_not_clone_the_module_body() {
    let _guard = TEST_LOCK
        .lock()
        .expect("performance tests should serialize");
    const BODY_LENGTH: usize = 5_000;
    const CALLS: usize = 100;
    let body = "        total <- total + 1;\n".repeat(BODY_LENGTH);
    let source = format!(
        "variaveis\n    i, total: inteiro;\n    trabalho: modulo;\ninicio\n    total <- 0;\n    para i de 1 ate {CALLS} passo 1 faca\n        trabalho;\n    fim para;\nfim.\n\nmodulo trabalho;\n    se falso entao\n{body}    fim se;\nfim modulo;\n"
    );
    let mut io = QuietIo;

    ALLOCATION_COUNT.store(0, Ordering::Relaxed);
    TRACK_ALLOCATIONS.store(true, Ordering::Relaxed);
    let result = execute(&source, &mut io);
    TRACK_ALLOCATIONS.store(false, Ordering::Relaxed);

    result.expect("module calls should execute");
    let allocation_count = ALLOCATION_COUNT.load(Ordering::Relaxed);
    assert!(
        allocation_count < 100_000,
        "calling a module with a 5,000-statement inactive branch 100 times allocated {allocation_count} times"
    );
}

#[test]
fn repeated_writes_reuse_the_line_buffer() {
    let _guard = TEST_LOCK
        .lock()
        .expect("performance tests should serialize");
    const WRITES: usize = 10_000;
    let source = format!(
        "variaveis\n    i: inteiro;\ninicio\n    para i de 1 ate {WRITES} passo 1 faca\n        escrever \"x\";\n    fim para;\nfim.\n"
    );
    let mut io = QuietIo;

    ALLOCATION_COUNT.store(0, Ordering::Relaxed);
    TRACK_ALLOCATIONS.store(true, Ordering::Relaxed);
    let result = execute(&source, &mut io);
    TRACK_ALLOCATIONS.store(false, Ordering::Relaxed);

    result.expect("repeated writes should execute");
    let allocation_count = ALLOCATION_COUNT.load(Ordering::Relaxed);
    assert!(
        allocation_count < 1_000,
        "10,000 writes allocated {allocation_count} times"
    );
}

#[test]
fn region_scanning_does_not_store_tokens_for_each_word() {
    let _guard = TEST_LOCK
        .lock()
        .expect("performance tests should serialize");
    let source = "valor <- valor + 1; // comentário\n".repeat(20_000);
    ALLOCATION_COUNT.store(0, Ordering::Relaxed);
    TRACK_ALLOCATIONS.store(true, Ordering::Relaxed);
    let regions = potoo_mapler_interpreter::editor_regions(&source, &|| false);
    TRACK_ALLOCATIONS.store(false, Ordering::Relaxed);
    assert_eq!(regions.unwrap().len(), 20_000);
    let allocations = ALLOCATION_COUNT.load(Ordering::Relaxed);
    assert!(allocations < 1_000);
}

#[test]
fn editor_tokens_do_not_allocate_for_each_word_or_literal() {
    let _guard = TEST_LOCK
        .lock()
        .expect("performance tests should serialize");
    let source = "valor <- escrever \"ação\"; // comentário\n".repeat(20_000);
    ALLOCATION_COUNT.store(0, Ordering::Relaxed);
    TRACK_ALLOCATIONS.store(true, Ordering::Relaxed);
    let tokens = potoo_mapler_interpreter::editor_tokens(&source, &|| false);
    TRACK_ALLOCATIONS.store(false, Ordering::Relaxed);
    assert_eq!(tokens.unwrap().len(), 40_000);
    let allocations = ALLOCATION_COUNT.load(Ordering::Relaxed);
    assert!(allocations < 1_000);
}
