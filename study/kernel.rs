use std::collections::HashMap;
use std::str;

// The host has checked all lengths and UTF-8 before calling either byte kernel.
fn count(input: &mut &[u8]) -> usize {
    let (bytes, rest) = input.split_at(4);
    *input = rest;
    u32::from_le_bytes(bytes.try_into().unwrap()) as usize
}

fn field<'a>(input: &mut &'a [u8]) -> &'a [u8] {
    let len = count(input);
    let (bytes, rest) = input.split_at(len);
    *input = rest;
    bytes
}

fn pair<'a>(input: &mut &'a [u8]) -> (&'a str, &'a str) {
    let source = str::from_utf8(field(input)).unwrap();
    let uid = str::from_utf8(field(input)).unwrap();
    (source, uid)
}

fn checksum(answers: impl Iterator<Item = usize>) -> u64 {
    answers.fold(0u64, |h, answer| {
        (h * 1_000_003 + answer as u64) % 4_294_967_291
    })
}

// Mirror Family::new, including its zero-based values and collect semantics.
fn index<'a>(
    runs: impl Iterator<Item = (&'a str, &'a str)>,
) -> HashMap<(&'a str, &'a str), usize> {
    runs.enumerate().map(|(i, key)| (key, i)).collect()
}

fn lookup<'a>(
    known: &HashMap<(&'a str, &'a str), usize>,
    queries: impl Iterator<Item = (&'a str, &'a str)>,
) -> u64 {
    let answers: Vec<_> = queries
        .map(|key| known.get(&key).map_or(0, |&i| i + 1))
        .collect();
    checksum(answers.into_iter())
}

pub fn native(runs: &[(&str, &str)], queries: &[(&str, &str)]) -> u64 {
    let known = index(runs.iter().copied());
    lookup(&known, queries.iter().copied())
}

pub fn plain(mut input: &[u8]) -> u64 {
    let n = count(&mut input);
    let q = count(&mut input);
    let known = index((0..n).map(|_| pair(&mut input)));
    lookup(&known, (0..q).map(|_| pair(&mut input)))
}

// Keep both length prefixes. Equality of these slices is exactly pair equality.
fn record<'a>(input: &mut &'a [u8]) -> &'a [u8] {
    let start = *input;
    field(input);
    field(input);
    &start[..start.len() - input.len()]
}

// Every record has at least eight bytes. A sample can rule out a match, but
// only the full key comparison in HashMap::remove can establish one.
fn bucket(key: &[u8], mask: usize) -> usize {
    let word = |i: usize| u64::from_le_bytes(key[i..i + 8].try_into().unwrap());
    let last = key.len() - 8;
    let sample = word(0).rotate_left(17) ^ word(last / 2).rotate_left(37) ^ word(last);
    let mixed = (sample ^ (sample >> 32)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    (mixed >> 48) as usize & mask
}

pub fn optimized(input: &[u8]) -> u64 {
    let mut rest = input;
    let n = count(&mut rest);
    let q = count(&mut rest);

    // Queries follow the runs. Save only boundaries to allow a reverse scan.
    let mut offsets = Vec::with_capacity(n + 1);
    offsets.push(input.len() - rest.len());
    for _ in 0..n {
        record(&mut rest);
        offsets.push(input.len() - rest.len());
    }

    let mut pending = HashMap::with_capacity(q);
    let mut answers = Vec::with_capacity(q);
    let mut order = Vec::with_capacity(q);
    let mut counts = vec![0u16; (8 * q).next_power_of_two()];
    let mask = counts.len() - 1;
    for _ in 0..q {
        let key = record(&mut rest);
        let slot = pending.entry(key).or_insert_with(|| {
            // At most 4096 distinct queries can occupy any one bucket.
            counts[bucket(key, mask)] += 1;
            answers.push(0);
            answers.len() - 1
        });
        order.push(*slot);
    }

    for i in (1..=n).rev() {
        if pending.is_empty() {
            break;
        }
        let key = &input[offsets[i - 1]..offsets[i]];
        let b = bucket(key, mask);
        if counts[b] != 0 {
            if let Some(slot) = pending.remove(key) {
                answers[slot] = i;
                counts[b] -= 1;
            }
        }
    }
    checksum(order.into_iter().map(|slot| answers[slot]))
}
