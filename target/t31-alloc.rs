use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

struct CountingAllocator;

thread_local! {
    static ALLOCATIONS: Cell<Option<usize>> = const { Cell::new(None) };
}

fn count_allocation() {
    let _ = ALLOCATIONS.try_with(|count| {
        if let Some(n) = count.get() {
            count.set(Some(n + 1));
        }
    });
}

// SAFETY: Each operation delegates to System with the original pointer and layout.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count_allocation();
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count_allocation();
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count_allocation();
        unsafe { System.realloc(ptr, layout, size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[path="../src/lanes.rs"]
mod lanes;
fn main() {
    let (a,b)=lanes::bounded(96);
    let (x,y)=lanes::bounded(192);
    let batch=|| {
        for i in 0..48 { a.try_send(i).unwrap(); }
        for _ in 0..48 { x.try_send(b.try_recv().unwrap()).unwrap(); }
        for i in 0..48 { assert_eq!(y.try_recv(),Ok(i)); }
        assert_eq!(x.remaining(),192);
        assert!(!a.is_closed());
    };
    batch();
    ALLOCATIONS.with(|a|a.set(Some(0)));
    for _ in 0..10000 { batch(); }
    let count=ALLOCATIONS.with(|a|a.replace(None));
    assert_eq!(count,Some(0));
    println!("480000 round trips, allocations after warm-up: {count:?}");
}
