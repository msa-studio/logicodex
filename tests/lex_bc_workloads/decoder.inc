//! Record: kind U8, length U16, payload, checksum U8 (sum of all earlier
//! record bytes, modulo 256). Big-endian. Kind 1: one U64. Kind 2: U16 and U32.
//! Kind 3: parts of [tag U8, length U8, data]; tag 1 is U16, tag 2 is U32.

use super::*;

/// The small main's buffer.
const MOST: usize = 512;

#[derive(Debug, PartialEq)]
enum Error {
    Short(usize, usize),
    Kind(u8),
    Length(u8, usize),
    Checksum(u8, u8),
}

fn number(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0, |v, &b| (v << 8) | u64::from(b))
}

fn group(mut bytes: &[u8]) -> Result<String, Error> {
    let (mut count, mut total) = (0, 0u64);
    while !bytes.is_empty() {
        if bytes.len() < 2 {
            return Err(Error::Short(2, bytes.len()));
        }
        let (tag, length) = (bytes[0], usize::from(bytes[1]));
        let width = match tag {
            1 => 2,
            2 => 4,
            _ => return Err(Error::Kind(tag)),
        };
        if length != width {
            return Err(Error::Length(tag, length));
        }
        if bytes.len() < 2 + width {
            return Err(Error::Short(2 + width, bytes.len()));
        }
        total += number(&bytes[2..2 + width]);
        count += 1;
        bytes = &bytes[2 + width..];
    }
    Ok(format!("group {count} {total}\n"))
}

fn record(bytes: &[u8]) -> Result<(String, usize), Error> {
    if bytes.len() < 3 {
        return Err(Error::Short(3, bytes.len()));
    }
    let (kind, length) = (bytes[0], number(&bytes[1..3]) as usize);
    match kind {
        1 if length != 8 => return Err(Error::Length(kind, length)),
        2 if length != 6 => return Err(Error::Length(kind, length)),
        1..=3 => {}
        _ => return Err(Error::Kind(kind)),
    }
    let size = 3 + length + 1;
    if bytes.len() < size {
        return Err(Error::Short(size, bytes.len()));
    }
    let sum = bytes[..size - 1]
        .iter()
        .fold(0u8, |a, &b| a.wrapping_add(b));
    if sum != bytes[size - 1] {
        return Err(Error::Checksum(sum, bytes[size - 1]));
    }
    let body = &bytes[3..size - 1];
    let shown = match kind {
        1 => format!("number {}\n", number(body)),
        2 => format!("pair {} {}\n", number(&body[..2]), number(&body[2..])),
        _ => group(body)?,
    };
    Ok((shown, size))
}

/// A buffer is one or more records and nothing else.
fn decode(mut bytes: &[u8]) -> Result<String, Error> {
    let mut out = String::new();
    loop {
        let (shown, size) = record(bytes)?;
        out.push_str(&shown);
        bytes = &bytes[size..];
        if bytes.is_empty() {
            return Ok(out);
        }
    }
}

fn case(bytes: &[u8]) -> Case {
    assert!(bytes.len() <= MOST);
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    let want = match decode(bytes) {
        Ok(out) => out,
        Err(Error::Short(need, have)) => format!("err short {need} {have}\n"),
        Err(Error::Kind(kind)) => format!("err kind {kind}\n"),
        Err(Error::Length(kind, length)) => format!("err length {kind} {length}\n"),
        Err(Error::Checksum(want, got)) => format!("err checksum {want} {got}\n"),
    };
    Case {
        input: format!("{hex}\n"),
        want: want + ".\n",
    }
}

fn seal(kind: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = vec![kind];
    out.extend((payload.len() as u16).to_be_bytes());
    out.extend(payload);
    out.push(out.iter().fold(0u8, |a, &b| a.wrapping_add(b)));
    out
}

fn part(tag: u8, data: &[u8]) -> Vec<u8> {
    [&[tag, data.len() as u8], data].concat()
}

fn number_record(v: u64) -> Vec<u8> {
    seal(1, &v.to_be_bytes())
}

fn pair_record(a: u16, b: u32) -> Vec<u8> {
    seal(2, &[&a.to_be_bytes()[..], &b.to_be_bytes()[..]].concat())
}

fn valid(rng: &mut Rng) -> Vec<u8> {
    let mut out = Vec::new();
    for _ in 0..1 + rng.below(4) {
        out.extend(match rng.below(3) {
            0 => number_record(rng.below(u64::MAX) | (rng.below(2) << 63)),
            1 => pair_record(rng.below(1 << 16) as u16, rng.below(1 << 32) as u32),
            _ => {
                let mut parts = Vec::new();
                for _ in 0..rng.below(4) {
                    if rng.below(2) == 0 {
                        parts.extend(part(1, &(rng.below(1 << 16) as u16).to_be_bytes()));
                    } else {
                        parts.extend(part(2, &(rng.below(1 << 32) as u32).to_be_bytes()));
                    }
                }
                seal(3, &parts)
            }
        });
    }
    out
}

#[test]
fn binary_decoder_matches_model() {
    let mut inputs: Vec<Vec<u8>> = vec![Vec::new()];

    for v in [0, 1, 1 << 63, (1 << 63) + 1, u64::MAX] {
        inputs.push(number_record(v));
    }
    inputs.push(pair_record(u16::MAX, u32::MAX));
    inputs.push(seal(3, &[]));
    for bad_parts in [
        vec![1],
        vec![9, 0],
        part(1, &[1]),
        part(2, &[1, 2]),
        vec![2, 4, 0, 0],
        [part(1, &[0, 7]), vec![7]].concat(),
    ] {
        inputs.push(seal(3, &bad_parts));
    }
    inputs.push(seal(0, &[]));
    inputs.push(seal(4, &[1, 2]));
    inputs.push(seal(1, &[0; 7]));
    inputs.push(seal(2, &[0; 7]));
    inputs.push(vec![3, 0xff, 0xff, 0]);
    inputs.push(vec![0; MOST]);

    // Every truncation of a valid buffer that holds every shape.
    let parts = [part(1, &[0xab, 0xcd]), part(2, &[0xff; 4])].concat();
    let all = [
        number_record(u64::MAX - 1),
        pair_record(258, 65_537),
        seal(3, &parts),
    ]
    .concat();
    assert!(decode(&all).is_ok());
    inputs.extend((0..=all.len()).map(|end| all[..end].to_vec()));

    // Every single-byte mutation of a small valid buffer; all of them are wrong.
    let small = pair_record(258, 65_537);
    let nested = seal(3, &part(1, &[0, 5]));
    for buffer in [&small, &nested] {
        for at in 0..buffer.len() {
            for byte in 0..=255 {
                if byte != buffer[at] {
                    let mut mutated = buffer.clone();
                    mutated[at] = byte;
                    assert!(decode(&mutated).is_err(), "{mutated:?}");
                    inputs.push(mutated);
                }
            }
        }
    }
    for end in 0..small.len() {
        assert!(decode(&small[..end]).is_err());
        inputs.push(small[..end].to_vec());
    }

    let mut rng = Rng(SEED);
    for _ in 0..GENERATED {
        let good = valid(&mut rng);
        let mut broken = good.clone();
        let at = rng.below(broken.len() as u64) as usize;
        match rng.below(3) {
            0 => broken.truncate(at),
            1 => broken[at] ^= 1 + rng.below(255) as u8,
            _ => broken.push(rng.below(256) as u8),
        }
        let noise: Vec<u8> = (0..rng.below(24)).map(|_| rng.below(256) as u8).collect();
        // A sealed record with random parts reaches the nested errors.
        let odd: Vec<u8> = (0..rng.below(10)).map(|_| rng.below(5) as u8).collect();
        inputs.extend([good, broken, noise, seal(3, &odd)]);
    }

    let cases: Vec<Case> = inputs.iter().map(|bytes| case(bytes)).collect();
    check("records", &cases);
}
