//! Measure the cost of borrowing a buffer across a library boundary.
//! No search work is simulated here.
use std::{hint::black_box, time::Instant};

unsafe extern "C" {
    fn blood_thread_enter() -> i32;
    fn blood_thread_leave();
    fn blood_last_trap_code() -> i32;
    fn study_probe(input: *const u8, len: usize) -> u32;
}

#[inline(never)]
fn native(input: &[u8]) -> u32 {
    if input.is_empty() {
        return 0;
    }
    input[0] as u32 + input[input.len() - 1] as u32
}

// The generated header must confirm this signature before the run. All
// calls are synchronous on this thread, while input is live and immutable.
fn borrowed(input: &[u8]) -> u32 {
    unsafe {
        let result = study_probe(input.as_ptr(), input.len());
        assert_eq!(blood_last_trap_code(), 0);
        result
    }
}

fn entered(input: &[u8]) -> u32 {
    unsafe {
        assert_eq!(blood_thread_enter(), 0);
        let value = borrowed(input);
        blood_thread_leave();
        value
    }
}

fn measure(variant: usize, input: &[u8], calls: usize) -> u128 {
    let expected = native(input) as u64 * calls as u64;
    let mut total = 0u64;
    let start = Instant::now();
    if variant == 1 {
        unsafe { assert_eq!(blood_thread_enter(), 0) };
    }
    // Select once per batch so each loop has direct calls.
    macro_rules! run {
        ($func:ident) => {
            for _ in 0..calls {
                total += black_box($func(black_box(input))) as u64;
            }
        };
    }
    match variant {
        0 => run!(native),
        1 => run!(borrowed),
        2 => run!(entered),
        _ => unreachable!(),
    }
    if variant == 1 {
        unsafe { blood_thread_leave() };
    }
    let elapsed = start.elapsed().as_nanos();
    assert_eq!(total, expected);
    elapsed
}

fn main() {
    let order = [
        [0, 1, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
        [1, 0, 2],
        [0, 2, 1],
    ];
    let names = ["rust", "blood_batch", "blood_each"];
    let mut data = vec![7u8; 200_000];
    let start = Instant::now();
    let first = entered(&data);
    let startup = start.elapsed().as_nanos();
    assert_eq!(first, 14);
    eprintln!("first_entry_and_call_ns={startup}");
    for len in [0, 1, 2, 31, 32, 33, 999, 10_000, 200_000] {
        if len > 0 {
            data[len - 1] = 255;
        }
        assert_eq!(entered(&data[..len]), native(&data[..len]));
    }
    println!("round,position,variant,bytes,calls,elapsed_ns");
    for len in [32, 200_000] {
        let input = &data[..len];
        for r in -6i32..24 {
            for (position, &variant) in order[r.rem_euclid(6) as usize].iter().enumerate() {
                let count = 4096;
                let elapsed = measure(variant, input, count);
                println!("{r},{position},{},{len},{count},{elapsed}", names[variant]);
            }
        }
    }
}
