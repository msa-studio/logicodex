//! Shared fail-closed Rust lexical scanning helpers for NR-3 integration tests.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Code,
    Comment,
    Str,
    Char,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: Kind,
    pub raw: String,
    pub line: usize,
    pub body: String,
}

fn string_open(chars: &[char], i: usize) -> Option<(usize, Option<usize>)> {
    if i > 0 && (chars[i - 1].is_alphanumeric() || chars[i - 1] == '_') {
        return None;
    }
    for (prefix, raw) in [
        ("br", true),
        ("cr", true),
        ("r", true),
        ("b", false),
        ("c", false),
        ("", false),
    ] {
        let p: Vec<char> = prefix.chars().collect();
        if chars.get(i..i + p.len()) != Some(&p[..]) {
            continue;
        }
        let mut j = i + p.len();
        if raw {
            let mut hashes = 0;
            while chars.get(j) == Some(&'#') {
                hashes += 1;
                j += 1;
            }
            if chars.get(j) == Some(&'"') {
                return Some((j + 1 - i, Some(hashes)));
            }
        } else if chars.get(j) == Some(&'"') {
            return Some((j + 1 - i, None));
        }
    }
    None
}

fn char_end(chars: &[char], start: usize) -> Option<usize> {
    let mut i = start + 1;
    let mut scalar = 0;
    while i < chars.len() && i < start + 16 {
        if chars[i] == '\\' {
            i += 2;
            scalar += 1;
            continue;
        }
        if chars[i] == '\'' {
            return (scalar == 1).then_some(i + 1);
        }
        if chars[i] == '\n' || chars[i] == '\r' {
            return None;
        }
        scalar += 1;
        i += 1;
    }
    None
}

/// Lossless lexical scan. Unknown or unterminated constructs remain code; callers
/// that need a structural proof must reject them rather than guessing.
pub fn lex(code: &str) -> Vec<Token> {
    let chars: Vec<char> = code.chars().collect();
    let mut tokens = Vec::new();
    let mut line = 1;
    let mut i = 0;
    let mut code_start = 0;
    let mut code_line = 1;
    let flush = |out: &mut Vec<Token>, from: usize, to: usize, at: usize| {
        if from < to {
            out.push(Token {
                kind: Kind::Code,
                raw: chars[from..to].iter().collect(),
                line: at,
                body: String::new(),
            });
        }
    };
    while i < chars.len() {
        let start = i;
        let start_line = line;
        let parsed = if chars[i] == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            Some((Kind::Comment, String::new()))
        } else if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
            let mut depth = 1;
            i += 2;
            while i < chars.len() && depth > 0 {
                if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                } else if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            (depth == 0).then_some((Kind::Comment, String::new()))
        } else if let Some((open, hashes)) = string_open(&chars, i) {
            i += open;
            let body_start = i;
            let body_end;
            match hashes {
                Some(h) => loop {
                    if i >= chars.len() {
                        body_end = i;
                        break;
                    }
                    if chars[i] == '"' && (0..h).all(|k| chars.get(i + 1 + k) == Some(&'#')) {
                        body_end = i;
                        i += 1 + h;
                        break;
                    }
                    i += 1;
                },
                None => loop {
                    if i >= chars.len() {
                        body_end = i;
                        break;
                    }
                    if chars[i] == '\\' {
                        i += 2;
                    } else if chars[i] == '"' {
                        body_end = i;
                        i += 1;
                        break;
                    } else {
                        i += 1;
                    }
                },
            }
            Some((Kind::Str, chars[body_start..body_end].iter().collect()))
        } else if chars[i] == '\'' {
            char_end(&chars, i).map(|end| {
                i = end;
                (Kind::Char, String::new())
            })
        } else {
            None
        };
        match parsed {
            Some((kind, body)) => {
                flush(&mut tokens, code_start, start, code_line);
                let raw: String = chars[start..i].iter().collect();
                line += raw.matches('\n').count();
                tokens.push(Token {
                    kind,
                    raw,
                    line: start_line,
                    body,
                });
                code_start = i;
                code_line = line;
            }
            None => {
                if chars[i] == '\n' {
                    line += 1;
                }
                i += 1;
            }
        }
    }
    flush(&mut tokens, code_start, chars.len(), code_line);
    tokens
}

fn masked_non_code(code: &str, keep_literals: bool) -> String {
    lex(code)
        .into_iter()
        .map(|t| match t.kind {
            Kind::Code => t.raw,
            Kind::Comment => t
                .raw
                .chars()
                .map(|c| if c == '\n' { '\n' } else { ' ' })
                .collect(),
            Kind::Str | Kind::Char if keep_literals => t.raw,
            Kind::Str | Kind::Char => t
                .raw
                .chars()
                .map(|c| if c == '\n' { '\n' } else { ' ' })
                .collect(),
        })
        .collect()
}

fn balanced_end(masked: &[char], start: usize) -> Option<usize> {
    let mut stack = Vec::new();
    let mut i = start;
    while i < masked.len() {
        match masked[i] {
            '(' | '[' | '{' => stack.push(masked[i]),
            ')' | ']' | '}' => {
                let expected = match masked[i] {
                    ')' => '(',
                    ']' => '[',
                    '}' => '{',
                    _ => unreachable!(),
                };
                if stack.pop() != Some(expected) {
                    return None;
                }
                if stack.is_empty() {
                    return Some(i + 1);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Remove complete `#[cfg(test)]` items. Any malformed attribute/item is left
/// intact, which is fail-closed for production-source checks.
pub fn production_code_source(source: &str) -> String {
    let masked = masked_non_code(source, false);
    let chars: Vec<char> = source.chars().collect();
    let mask: Vec<char> = masked.chars().collect();
    let mut removed = vec![false; chars.len()];
    let mut i = 0;
    while i < mask.len() {
        if mask[i] != '#' {
            i += 1;
            continue;
        }
        let attr_start = i;
        let mut j = i + 1;
        while j < mask.len() && mask[j].is_whitespace() {
            j += 1;
        }
        if mask.get(j) != Some(&'[') {
            i += 1;
            continue;
        }
        let attr_end = balanced_end(&mask, j);
        let Some(attr_end) = attr_end else {
            break;
        };
        let normalized: String = mask[attr_start..attr_end]
            .iter()
            .filter(|c| !c.is_whitespace())
            .collect();
        if normalized != "#[cfg(test)]" {
            i = attr_end;
            continue;
        }
        let mut item_start = attr_end;
        loop {
            while item_start < mask.len() && mask[item_start].is_whitespace() {
                item_start += 1;
            }
            if mask.get(item_start) != Some(&'#') {
                break;
            }
            let mut a = item_start + 1;
            while a < mask.len() && mask[a].is_whitespace() {
                a += 1;
            }
            if mask.get(a) != Some(&'[') {
                break;
            }
            let Some(end) = balanced_end(&mask, a) else {
                item_start = mask.len();
                break;
            };
            item_start = end;
        }
        while item_start < mask.len() && mask[item_start].is_whitespace() {
            item_start += 1;
        }
        let item_end = {
            let mut k = item_start;
            let mut stack = Vec::new();
            let mut end = None;
            while k < mask.len() {
                match mask[k] {
                    '(' | '[' | '{' => {
                        if mask[k] == '{' && stack.is_empty() {
                            end = balanced_end(&mask, k);
                            break;
                        }
                        stack.push(mask[k]);
                    }
                    ')' | ']' | '}' => {
                        let expected = match mask[k] {
                            ')' => '(',
                            ']' => '[',
                            '}' => '{',
                            _ => unreachable!(),
                        };
                        if stack.pop() != Some(expected) {
                            end = None;
                            break;
                        }
                    }
                    ';' if stack.is_empty() => {
                        end = Some(k + 1);
                        break;
                    }
                    _ => {}
                }
                k += 1;
            }
            end
        };
        let Some(item_end) = item_end else {
            i = attr_end;
            continue;
        };
        for flag in &mut removed[attr_start..item_end] {
            *flag = true;
        }
        i = item_end;
    }
    chars
        .into_iter()
        .enumerate()
        .filter_map(|(n, c)| (!removed[n]).then_some(c))
        .collect()
}

pub fn strip_comments(code: &str) -> String {
    lex(code)
        .into_iter()
        .map(|t| match t.kind {
            Kind::Comment => t.raw.chars().filter(|c| *c == '\n').collect(),
            _ => t.raw,
        })
        .collect()
}

pub fn comments(code: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for t in lex(code).into_iter().filter(|t| t.kind == Kind::Comment) {
        out.extend(
            t.raw
                .split('\n')
                .enumerate()
                .map(|(n, s)| (t.line + n, s.to_string())),
        );
    }
    out
}

pub fn string_literals(code: &str) -> Vec<(usize, String)> {
    lex(code)
        .into_iter()
        .filter(|t| t.kind == Kind::Str)
        .map(|t| (t.line, t.body))
        .collect()
}

pub fn mask_literals(code: &str) -> String {
    masked_non_code(code, true)
}
