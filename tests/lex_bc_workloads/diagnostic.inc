use super::*;

#[derive(Clone)]
struct Input {
    severity: u8,
    code: String,
    file: String,
    line: i64,
    column: i64,
    message: String,
    arg: u8,
    value: String,
    cap: i64,
    source: String,
}

fn base() -> Input {
    Input {
        severity: 0,
        code: "LDX-0001".to_string(),
        file: "main.ldx".to_string(),
        line: 3,
        column: 5,
        message: "unknown name".to_string(),
        arg: 0,
        value: String::new(),
        cap: 4096,
        source: "let x = y;".to_string(),
    }
}

fn render(d: &Input) -> Result<String, String> {
    if d.line < 1 {
        return Err(format!("line {}", d.line));
    }
    if d.source.contains('\r') {
        return Err("source".to_string());
    }
    let scalars = d.source.chars().count() as i64;
    if d.column < 1 || d.column > scalars + 1 {
        return Err(format!("column {}", d.column));
    }
    let severity = ["error", "warning", "note"][d.severity as usize];
    let arg = match d.arg {
        0 => String::new(),
        1 => format!(" ({})", d.value.parse::<i64>().expect("number argument")),
        _ => format!(" ({})", d.value),
    };
    let marker: String = d
        .source
        .chars()
        .take(d.column as usize - 1)
        .map(|c| if c == '\t' { '\t' } else { ' ' })
        .collect();
    let out = format!(
        "{}:{}:{}: {severity}[{}]: {}{arg}\n{}\n{marker}^",
        d.file, d.line, d.column, d.code, d.message, d.source
    );
    if out.len() as i64 > d.cap {
        return Err(format!("room {}", out.len()));
    }
    Ok(out)
}

fn case(d: &Input) -> Case {
    let input = format!(
        "{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n",
        d.severity, d.code, d.file, d.line, d.column, d.message, d.arg, d.value, d.cap, d.source
    );
    let want = match render(d) {
        Ok(out) => format!("ok {}\n{out}\n", out.len()),
        // The destination keeps what the caller put in it.
        Err(why) => format!("err {why} [stale]\n"),
    };
    Case { input, want }
}

#[test]
fn diagnostic_formatter_matches_model() {
    let mut inputs = vec![base()];
    let mut edit = |change: &dyn Fn(&mut Input)| {
        let mut d = base();
        change(&mut d);
        inputs.push(d);
    };
    for severity in 0..3 {
        edit(&|d| d.severity = severity);
    }
    for column in [i64::MIN, -1, 0, 1, 10, 11, 12, i64::MAX] {
        edit(&|d| d.column = column);
    }
    for line in [i64::MIN, -1, 0, 1, 10, i64::MAX] {
        edit(&|d| d.line = line);
    }
    for value in [i64::MIN, -10, -1, 0, 9, 10, i64::MAX] {
        edit(&|d| {
            d.arg = 1;
            d.value = value.to_string();
        });
    }
    edit(&|d| {
        d.arg = 2;
        d.value = "count".to_string();
    });
    edit(&|d| {
        d.source = String::new();
        d.column = 1;
    });
    edit(&|d| {
        d.source = String::new();
        d.column = 2;
    });
    edit(&|d| d.source = "\tif é == 中 begin".to_string());
    edit(&|d| {
        d.source = "é中🙂x".to_string();
        d.column = 4;
    });
    edit(&|d| d.source = "crlf line\r".to_string());
    edit(&|d| {
        d.code = String::new();
        d.file = String::new();
        d.message = String::new();
    });
    let exact = render(&base()).expect("base renders").len() as i64;
    for cap in [-1, 0, exact - 1, exact, exact + 1] {
        edit(&|d| d.cap = cap);
    }
    edit(&|d| d.source = "s".repeat(4096));

    let words = [
        "a", "b", " ", "=", "é", "中", "🙂", ":", "[", "\t", "name", "%", "\\",
    ];
    let mut rng = Rng(SEED);
    for _ in 0..GENERATED {
        let arg = rng.below(3) as u8;
        let value = match arg {
            1 => (rng.below(u64::MAX) as i64).to_string(),
            2 => rng.text(&["a", "Z", "é", "_"], 6),
            _ => String::new(),
        };
        let source = rng.text(&words, 20);
        let column = rng.below(source.chars().count() as u64 + 4) as i64 - 1;
        inputs.push(Input {
            severity: rng.below(3) as u8,
            code: rng.text(&["L", "D", "X", "-", "0", "7"], 8),
            file: rng.text(&["a", "/", ".", "é", " "], 12),
            line: rng.below(2000) as i64 - 20,
            column,
            message: rng.text(&words, 12),
            arg,
            value,
            cap: if rng.below(3) == 0 {
                rng.below(120) as i64
            } else {
                4096
            },
            source,
        });
    }

    let cases: Vec<Case> = inputs.iter().map(case).collect();
    check("diagnostic", &cases);
}
