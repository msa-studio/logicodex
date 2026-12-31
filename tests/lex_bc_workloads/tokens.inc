use super::*;

fn class(b: u8) -> char {
    match b {
        b' ' | b'\t' => 'S',
        b'A'..=b'Z' | b'a'..=b'z' | b'_' => 'N',
        b'0'..=b'9' => 'D',
        b'+' | b'-' | b'*' | b'/' | b'%' | b'=' | b'<' | b'>' | b'!' | b'&' | b'|' | b'^' => 'O',
        128.. => 'U',
        _ => 'X',
    }
}

fn model(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut out = String::new();
    let mut start = 0;
    while start < bytes.len() {
        let first = class(bytes[start]);
        let mut end = start + 1;
        while end < bytes.len() {
            let next = class(bytes[end]);
            let joined = match first {
                'S' | 'D' | 'U' => next == first,
                'N' => next == 'N' || next == 'D',
                _ => false,
            };
            if !joined {
                break;
            }
            end += 1;
        }
        let kind = match first {
            'S' => "space",
            'N' => "name",
            'D' => "number",
            'O' => "operator",
            _ => "other",
        };
        let part = std::str::from_utf8(&bytes[start..end]).expect("token cuts a character");
        out.push_str(&format!("{kind} {start} {end} [{part}]\n"));
        start = end;
    }
    out.push_str(".\n");
    out
}

#[test]
fn token_classifier_matches_model() {
    let edges = [
        "",
        " ",
        "a",
        "0",
        "_x9 = 42+y",
        "12ab34",
        "é",
        "aéb",
        "日本語 123",
        "🙂🙂+🙂",
        "a\u{a0}b",
        "\u{feff}x",
        "((;))",
        "\"quoted\"",
        "a\tb\r",
        "nul\0byte",
        "\u{7f}\u{80}",
        "<=>!=&&||^%",
    ];
    let mut lines: Vec<String> = edges.iter().map(|s| s.to_string()).collect();
    lines.push("x".repeat(4096));
    lines.push("é".repeat(2048));

    let pieces = [
        " ", "\t", "a", "Z", "_", "0", "7", "+", "-", "*", "/", "=", "<", ">", "!", "&", "|", "^",
        "%", "(", ")", ".", ",", "@", "é", "ß", "中", "🙂", "\r", "\u{1}",
    ];
    let mut rng = Rng(SEED);
    lines.extend((0..GENERATED).map(|_| rng.text(&pieces, 24)));

    let cases: Vec<Case> = lines
        .iter()
        .map(|line| Case {
            input: format!("{line}\n"),
            want: model(line),
        })
        .collect();
    check("tokens", &cases);
}
