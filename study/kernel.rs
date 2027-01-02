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

// Every record has at least eight bytes. Keep the full mix for probing
// and use the same high bits as before for the bucket prefilter.
fn fingerprint(key: &[u8]) -> u64 {
    let word = |i: usize| u64::from_le_bytes(key[i..i + 8].try_into().unwrap());
    let last = key.len() - 8;
    let sample = word(0).rotate_left(17) ^ word(last / 2).rotate_left(37) ^ word(last);
    (sample ^ (sample >> 32)).wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

fn bucket(code: u64, mask: usize) -> usize {
    (code >> 48) as usize & mask
}

// Each slot packs a 48-bit tag and a one-based distinct key ID (Q <= 4096).
// Even a zero fingerprint has a nonzero entry. At most half the slots fill.
const ID_MASK: u64 = 0xffff;

fn find_slot(slots: &[u64], keys: &[&[u8]], key: &[u8], code: u64) -> usize {
    let mask = slots.len() - 1;
    let mut pos = (code ^ (code >> 32)) as usize & mask;
    loop {
        let entry = slots[pos];
        if entry == 0 {
            return pos;
        }
        if entry & !ID_MASK == code & !ID_MASK {
            let id = (entry & ID_MASK) as usize;
            if keys[id - 1] == key {
                return pos;
            }
        }
        pos = (pos + 1) & mask;
    }
}

pub fn optimized(input: &[u8]) -> u64 {
    let mut rest = input;
    let n = count(&mut rest);
    let q = count(&mut rest);
    if q == 0 {
        return 0;
    }

    // Queries follow the runs. Save only boundaries to allow a reverse scan.
    let mut offsets = Vec::with_capacity(n + 1);
    offsets.push(input.len() - rest.len());
    for _ in 0..n {
        record(&mut rest);
        offsets.push(input.len() - rest.len());
    }

    let mut slots = vec![0u64; (2 * q).next_power_of_two()];
    let mut keys = Vec::with_capacity(q);
    let mut order = Vec::with_capacity(q);
    let mut counts = vec![0u16; (8 * q).next_power_of_two()];
    let mask = counts.len() - 1;
    for _ in 0..q {
        let key = record(&mut rest);
        let code = fingerprint(key);
        let pos = find_slot(&slots, &keys, key, code);
        if slots[pos] == 0 {
            keys.push(key);
            slots[pos] = (code & !ID_MASK) | keys.len() as u64;
            counts[bucket(code, mask)] += 1;
        }
        order.push((slots[pos] & ID_MASK) as usize);
    }

    // Leave solved slots in place to preserve probe chains. Only the first
    // hit in reverse order can retire a distinct key from its bucket.
    let mut remaining = keys.len();
    let mut answers = vec![0; remaining + 1];
    for i in (1..=n).rev() {
        let key = &input[offsets[i - 1]..offsets[i]];
        let code = fingerprint(key);
        let b = bucket(code, mask);
        if counts[b] == 0 {
            continue;
        }
        let pos = find_slot(&slots, &keys, key, code);
        let id = (slots[pos] & ID_MASK) as usize;
        if id != 0 && answers[id] == 0 {
            answers[id] = i;
            counts[b] -= 1;
            remaining -= 1;
            if remaining == 0 {
                break;
            }
        }
    }
    checksum(order.into_iter().map(|id| answers[id]))
}
