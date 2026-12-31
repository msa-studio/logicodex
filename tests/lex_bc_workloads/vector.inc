use super::*;

const CAPACITY: usize = 4;

/// Runs the operations of one case, which ends with `.`.
fn case(operations: &[String]) -> Case {
    let (mut items, mut input, mut want) = (Vec::new(), String::new(), String::new());
    let flag = |done: bool| if done { "yes\n" } else { "no\n" }.to_string();
    let shown = |word: Option<String>| word.map_or("none\n".to_string(), |w| format!("[{w}]\n"));
    for operation in operations {
        let index = |at: usize| usize::from(operation.as_bytes()[at] - b'0');
        want += &match operation.as_bytes()[0] {
            b'+' => {
                let room = items.len() < CAPACITY;
                if room {
                    items.push(operation[1..].to_string());
                }
                flag(room)
            }
            b'-' => shown((index(1) < items.len()).then(|| items.remove(index(1)))),
            b'=' => shown(
                items
                    .get_mut(index(1))
                    .map(|slot| std::mem::replace(slot, operation[2..].to_string())),
            ),
            _ => {
                let inside = index(1) < items.len() && index(2) < items.len();
                if inside {
                    items.swap(index(1), index(2));
                }
                flag(inside)
            }
        };
        input += &format!("{operation}\n");
    }
    want.extend(items.iter().map(|word| format!("[{word}]\n")));
    Case {
        input: input + ".\n",
        want: want + ".\n",
    }
}

#[test]
fn fixed_vector_of_owned_text_matches_model() {
    let edges: [&[&str]; 6] = [
        &[],
        &["-0", "=0x", "~00"],
        &["+", "+a", "+b", "+c", "+full", "-0", "+d", "+full"],
        &[
            "+abcdefghijklmnop",
            "~00",
            "=0é中🙂",
            "=1x",
            "-1",
            "-0",
            "-0",
        ],
        &["+a", "+b", "+c", "+d", "~03", "~12", "~04", "~40", "-3"],
        &["+a", "+a", "-9", "=0b", "-0", "-0"],
    ];
    let mut cases: Vec<Case> = edges
        .iter()
        .map(|edge| case(&edge.iter().map(|o| o.to_string()).collect::<Vec<_>>()))
        .collect();

    let mut rng = Rng(SEED);
    for _ in 0..GENERATED {
        let count = rng.below(24);
        let operations: Vec<String> = (0..count)
            .map(|_| {
                let word = rng.text(&["a", "B", " ", "é", "中"], 5);
                let (i, j) = (rng.below(6), rng.below(6));
                match rng.below(6) {
                    0..=2 => format!("+{word}"),
                    3 => format!("-{i}"),
                    4 => format!("={i}{word}"),
                    _ => format!("~{i}{j}"),
                }
            })
            .collect();
        cases.push(case(&operations));
    }
    check("vector", &cases);
}
