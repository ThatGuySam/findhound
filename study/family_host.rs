// One host and one allocation layout for the four packed variants.
mod kernel;
use std::{hint::black_box, time::Instant};

unsafe extern "C" {
    fn family_plain(input: *const u8, len: usize) -> u64;
    fn family_optimized(input: *const u8, len: usize) -> u64;
    fn blood_thread_enter() -> i32;
    fn blood_thread_leave();
    fn blood_last_trap_code() -> i32;
}

type Key<'a> = (&'a str, &'a str);

fn pack(runs: &[Key], queries: &[Key]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(8 + 56 * (runs.len() + queries.len()));
    for count in [runs.len(), queries.len()] {
        bytes.extend_from_slice(&u32::try_from(count).unwrap().to_le_bytes());
    }
    for &(source, uid) in runs.iter().chain(queries) {
        for text in [source, uid] {
            bytes.extend_from_slice(&u32::try_from(text.len()).unwrap().to_le_bytes());
            bytes.extend_from_slice(text.as_bytes());
        }
    }
    bytes
}

fn reference(runs: &[Key], queries: &[Key]) -> u64 {
    queries.iter().fold(0, |digest, key| {
        let index = runs.iter().rposition(|x| x == key).map_or(0, |i| i + 1);
        (digest * 1_000_003 + index as u64) % 4_294_967_291
    })
}

const NAMES: [&str; 8] = [
    "native",
    "pack",
    "rust_plain",
    "rust_optimized",
    "blood_plain",
    "blood_optimized",
    "rust_with_pack",
    "blood_with_pack",
];

fn call(which: usize, runs: &[Key], queries: &[Key], data: &[u8]) -> u64 {
    match which {
        0 => kernel::native(runs, queries),
        1 => black_box(pack(runs, queries)).len() as u64,
        2 => kernel::plain(data),
        3 => kernel::optimized(data),
        6 => kernel::optimized(&pack(runs, queries)),
        7 => blood(&pack(runs, queries), family_optimized),
        4 => blood(data, family_plain),
        5 => blood(data, family_optimized),
        _ => unreachable!(),
    }
}

fn blood(data: &[u8], f: unsafe extern "C" fn(*const u8, usize) -> u64) -> u64 {
    unsafe {
        // Header checked by the build script. No retained pointers.
        let answer = f(data.as_ptr(), data.len());
        assert_eq!(blood_last_trap_code(), 0);
        answer
    }
}

fn check(runs: &[Key], queries: &[Key]) {
    let data = pack(runs, queries);
    let expected = reference(runs, queries);
    for i in [0, 2, 3, 4, 5, 6, 7] {
        assert_eq!(
            call(i, runs, queries, &data),
            expected,
            "{} {} runs {} queries",
            NAMES[i],
            runs.len(),
            queries.len()
        );
    }
}

fn measure(runs: &[Key], queries: &[Key], workload: &str, rounds: i32) {
    check(runs, queries);
    for q in queries {
        check(runs, std::slice::from_ref(q));
    }
    let data = pack(runs, queries);
    let expected = reference(runs, queries);
    // Balanced Latin square. Each item precedes every other once per eight rounds.
    for round in -8..rounds {
        for (position, offset) in [0, 1, 7, 2, 6, 3, 5, 4].into_iter().enumerate() {
            let which = (round.rem_euclid(8) as usize + offset) % 8;
            let start = Instant::now();
            let answer = black_box(call(
                which,
                black_box(runs),
                black_box(queries),
                black_box(&data),
            ));
            let elapsed = start.elapsed().as_nanos();
            assert_eq!(
                answer,
                if which == 1 {
                    data.len() as u64
                } else {
                    expected
                }
            );
            println!(
                "{},{workload},{},{round},{position},{},{elapsed},{answer},{}",
                runs.len(),
                queries.len(),
                NAMES[which],
                data.len()
            );
        }
    }
}

fn main() {
    let rounds: i32 = std::env::args().nth(1).unwrap().parse().unwrap();
    assert!(rounds > 0 && rounds % 8 == 0);
    let resource = std::env::args()
        .nth(2)
        .map(|v| NAMES.iter().position(|&n| n == v).unwrap());
    let enter = resource.is_none_or(|i| matches!(i, 4 | 5 | 7));
    if enter {
        unsafe { assert_eq!(blood_thread_enter(), 0) };
    }
    if resource.is_none() {
        let keys = [
            ("a", "bc"),
            ("ab", "c"),
            ("a", "bc"),
            ("A", "bc"),
            ("", ""),
            ("a\0", "π"),
            ("a", "\0π"),
            ("東京", "réunion"),
        ];
        check(&[], &[]);
        check(&[], &keys);
        for n in 0..=keys.len() {
            check(&keys[..n], &keys);
            for q in keys {
                check(&keys[..n], &[q]);
            }
        }
        // Adversarial query set. Vary only bytes between the three sampled
        // words, so a hash tag alone cannot distinguish any of the keys.
        let collisions: Vec<_> = (0..4096)
            .map(|id| format!("{id:04x}{}", "z".repeat(64)))
            .collect();
        let keys: Vec<_> = collisions.iter().map(|s| ("Codex", s.as_str())).collect();
        let mut runs = keys[..32].to_vec();
        runs.extend([keys[4095], keys[0], keys[4095]]);
        check(&runs, &keys);
        check(&runs, &vec![keys[4095]; 4096]);
        for key in [keys[0], keys[31], keys[32], keys[4094], keys[4095]] {
            check(&runs, &[key]);
        }
        println!("n,workload,lookups,round,position,variant,wall_ns,output,bytes");
    }
    for n in [1000, 10000, 100000, 200000] {
        if resource.is_some() && n != 200000 {
            continue;
        }
        let owned: Vec<_> = (0..n)
            .map(|i| {
                let id = if i % 23 == 0 { i - i % 11 } else { i };
                let source = if id % 4 == 0 { "Codex" } else { "Claude Code" };
                (source, format!("fdead012-2121-4212-b012-{id:012x}"))
            })
            .collect();
        let runs: Vec<_> = owned.iter().map(|(s, u)| (*s, u.as_str())).collect();
        let mut common: Vec<_> = (0..80).map(|i| runs[(i * 7919) % n]).collect();
        common[7] = common[0];
        common[21] = ("Files", "missing");
        if let Some(which) = resource {
            let data = if matches!(which, 2..=5) {
                pack(&runs, &common)
            } else {
                vec![]
            };
            let expected = if which == 1 {
                8 + runs
                    .iter()
                    .chain(&common)
                    .map(|&(s, u)| 8 + s.len() + u.len())
                    .sum::<usize>() as u64
            } else {
                reference(&runs, &common)
            };
            for _ in 0..rounds {
                assert_eq!(
                    black_box(call(
                        which,
                        black_box(&runs),
                        black_box(&common),
                        black_box(&data)
                    )),
                    expected
                );
            }
            continue;
        }
        measure(&runs, &[], "no_hits", rounds);
        measure(&runs, &[runs[n / 2]], "rare", rounds);
        measure(&runs, &common, "page", rounds);
        for pair in &mut common {
            pair.0 = "Files";
        }
        measure(&runs, &common, "excluded", rounds);
    }
    if enter {
        unsafe { blood_thread_leave() };
    }
}
