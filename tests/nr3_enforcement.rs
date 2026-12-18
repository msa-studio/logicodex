//! NR-3 / A20-1 (PR-20, NR-2 M3): fail-closed enforcement.
//!
//! No Malay text appears in this file: Malay word lists live in fixtures.
//!
//! Covers A20-1.5: filesystem-derived M3 classification coverage, catalog key and
//! placeholder equality, `Diagnostic` / CLI output-site coverage, review state and
//! source-language enforcement. Every checker also has a synthetic negative test.

use std::collections::{BTreeMap, BTreeSet};

pub mod nr3_scan {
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

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum StringFlavor {
        Normal,
        Byte,
        C,
    }

    fn string_open(chars: &[char], i: usize) -> Option<(usize, Option<usize>, StringFlavor)> {
        if i > 0 && (chars[i - 1].is_alphanumeric() || chars[i - 1] == '_') {
            return None;
        }
        for (prefix, raw, flavor) in [
            ("br", true, StringFlavor::Byte),
            ("cr", true, StringFlavor::C),
            ("r", true, StringFlavor::Normal),
            ("b", false, StringFlavor::Byte),
            ("c", false, StringFlavor::C),
            ("", false, StringFlavor::Normal),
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
                    return Some((j + 1 - i, Some(hashes), flavor));
                }
            } else if chars.get(j) == Some(&'"') {
                return Some((j + 1 - i, None, flavor));
            }
        }
        None
    }

    fn hex(c: char) -> bool {
        c.is_ascii_hexdigit()
    }

    fn hex_value(c: char) -> u32 {
        c.to_digit(16).expect("validated hexadecimal digit")
    }

    fn string_escape_end(
        chars: &[char],
        escape_start: usize,
        flavor: StringFlavor,
    ) -> Result<usize, String> {
        let Some(&escape) = chars.get(escape_start + 1) else {
            return Err(format!(
                "unterminated string escape at offset {escape_start}"
            ));
        };
        if escape == '\n' || escape == '\r' {
            let mut end = escape_start + 2;
            if escape == '\r' && chars.get(end) == Some(&'\n') {
                end += 1;
            }
            while chars.get(end).is_some_and(|c| c.is_whitespace()) {
                end += 1;
            }
            return Ok(end);
        }
        let mut end = escape_start + 2;
        match escape {
            'n' | 'r' | 't' | '\\' | '\'' | '"' => {}
            '0' => {
                if flavor == StringFlavor::C {
                    return Err(format!(
                        "NUL escape is not valid in C string at offset {escape_start}"
                    ));
                }
            }
            'x' => {
                if !chars.get(end).is_some_and(|c| hex(*c))
                    || !chars.get(end + 1).is_some_and(|c| hex(*c))
                {
                    return Err(format!("malformed string escape at offset {escape_start}"));
                }
                let value = (hex_value(chars[end]) << 4) | hex_value(chars[end + 1]);
                if flavor == StringFlavor::Normal && value > 0x7f {
                    return Err(format!(
                        "non-ASCII byte escape is not valid in normal string at offset {escape_start}"
                    ));
                }
                if flavor == StringFlavor::C && value == 0 {
                    return Err(format!(
                        "NUL escape is not valid in C string at offset {escape_start}"
                    ));
                }
                end += 2;
            }
            'u' => {
                if flavor == StringFlavor::Byte {
                    return Err(format!(
                        "Unicode escape is not valid in byte string at offset {escape_start}"
                    ));
                }
                if chars.get(end) != Some(&'{') {
                    return Err(format!("malformed string escape at offset {escape_start}"));
                }
                end += 1;
                let digits = end;
                let mut value = 0u32;
                while chars.get(end).is_some_and(|c| hex(*c)) {
                    value = value
                        .checked_mul(16)
                        .and_then(|v| v.checked_add(hex_value(chars[end])))
                        .ok_or_else(|| {
                            format!("malformed string escape at offset {escape_start}")
                        })?;
                    end += 1;
                }
                if end == digits
                    || end - digits > 6
                    || chars.get(end) != Some(&'}')
                    || value > 0x10ffff
                    || (0xd800..=0xdfff).contains(&value)
                    || (flavor == StringFlavor::C && value == 0)
                {
                    return Err(format!("malformed string escape at offset {escape_start}"));
                }
                end += 1;
            }
            _ => {
                return Err(format!(
                    "unsupported string escape at offset {escape_start}"
                ));
            }
        }
        Ok(end)
    }

    fn char_end(chars: &[char], start: usize, byte: bool) -> Result<Option<usize>, String> {
        if !byte
            && chars
                .get(start + 1)
                .is_some_and(|c| c.is_alphanumeric() || *c == '_')
        {
            let mut name_end = start + 2;
            while chars
                .get(name_end)
                .is_some_and(|c| c.is_alphanumeric() || *c == '_')
            {
                name_end += 1;
            }
            if chars.get(name_end) != Some(&'\'') {
                let mut previous = start;
                while previous > 0 && chars[previous - 1].is_whitespace() {
                    previous -= 1;
                }
                let punctuation_context =
                    previous > 0 && matches!(chars[previous - 1], '&' | '<' | ',' | '+' | ':');
                let label_context = chars.get(name_end) == Some(&':')
                    && (previous == 0 || matches!(chars[previous - 1], '{' | '}' | ';' | ':'));
                let keyword_context = if previous >= 5 {
                    let mut word_start = previous;
                    while word_start > 0
                        && (chars[word_start - 1].is_alphanumeric() || chars[word_start - 1] == '_')
                    {
                        word_start -= 1;
                    }
                    matches!(
                        chars[word_start..previous]
                            .iter()
                            .collect::<String>()
                            .as_str(),
                        "break" | "continue"
                    )
                } else {
                    false
                };
                if punctuation_context || label_context || keyword_context {
                    return Ok(None);
                }
                return Err(format!(
                    "malformed expression character literal at offset {start}"
                ));
            }
        }
        let mut i = start + 1;
        let mut scalar = 0;
        while i < chars.len() && i < start + 32 {
            if chars[i] == '\\' {
                let escape_start = i;
                i += 1;
                let Some(&escape) = chars.get(i) else {
                    return Err(format!(
                        "unterminated character escape at offset {escape_start}"
                    ));
                };
                if escape == '\n' || escape == '\r' {
                    return Err(format!(
                        "unterminated character escape at offset {escape_start}"
                    ));
                }
                match escape {
                    'x' => {
                        if !chars.get(i + 1).is_some_and(|c| hex(*c))
                            || !chars.get(i + 2).is_some_and(|c| hex(*c))
                        {
                            return Err(format!(
                                "malformed character escape at offset {escape_start}"
                            ));
                        }
                        let value = (hex_value(chars[i + 1]) << 4) | hex_value(chars[i + 2]);
                        if !byte && value > 0x7f {
                            return Err(format!(
                                "non-ASCII byte escape is not valid in character at offset {escape_start}"
                            ));
                        }
                        i += 3;
                    }
                    'u' => {
                        if chars.get(i + 1) != Some(&'{') {
                            return Err(format!(
                                "malformed character escape at offset {escape_start}"
                            ));
                        }
                        i += 2;
                        let digits = i;
                        let mut value = 0u32;
                        while chars.get(i).is_some_and(|c| hex(*c)) {
                            value = value
                                .checked_mul(16)
                                .and_then(|v| v.checked_add(hex_value(chars[i])))
                                .ok_or_else(|| {
                                    format!("malformed character escape at offset {escape_start}")
                                })?;
                            i += 1;
                        }
                        if i == digits
                            || i - digits > 6
                            || chars.get(i) != Some(&'}')
                            || value > 0x10ffff
                            || (0xd800..=0xdfff).contains(&value)
                        {
                            return Err(format!(
                                "malformed character escape at offset {escape_start}"
                            ));
                        }
                        i += 1;
                    }
                    'n' | 'r' | 't' | '0' | '\\' | '\'' | '"' => i += 1,
                    _ => {
                        return Err(format!(
                            "malformed character escape at offset {escape_start}"
                        ));
                    }
                }
                if byte && (escape == 'u' || escape == 'x') {
                    if escape == 'u' {
                        return Err(format!(
                            "non-byte character escape at offset {escape_start}"
                        ));
                    }
                }
                scalar += 1;
                continue;
            }
            if chars[i] == '\'' {
                if scalar == 1 {
                    return Ok(Some(i + 1));
                }
                return Err(format!("invalid character literal at offset {start}"));
            }
            if chars[i] == '\n' || chars[i] == '\r' {
                return Err(format!("unterminated character at offset {start}"));
            }
            if byte && !chars[i].is_ascii() {
                return Err(format!("non-byte character at offset {start}"));
            }
            scalar += 1;
            i += 1;
        }
        if !byte && scalar > 0 && chars[start + 1].is_alphanumeric() {
            return Ok(None);
        }
        Err(format!("unterminated character at offset {start}"))
    }

    /// Lossless lexical scan. Malformed or unterminated constructs are rejected.
    pub fn lex(code: &str) -> Result<Vec<Token>, String> {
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
                if depth == 0 {
                    Some((Kind::Comment, String::new()))
                } else {
                    return Err(format!("unterminated block comment at {start_line}"));
                }
            } else if let Some((open, hashes, flavor)) = string_open(&chars, i) {
                i += open;
                let body_start = i;
                let mut body_end = None;
                let terminated = match hashes {
                    Some(h) => loop {
                        if i >= chars.len() {
                            body_end = Some(i);
                            break false;
                        }
                        if flavor == StringFlavor::C && chars[i] == '\0' {
                            return Err(format!(
                                "direct NUL is not valid in C string at line {start_line}"
                            ));
                        }
                        if chars[i] == '"' && (0..h).all(|k| chars.get(i + 1 + k) == Some(&'#')) {
                            body_end = Some(i);
                            i += 1 + h;
                            break true;
                        }
                        if flavor == StringFlavor::Byte && !chars[i].is_ascii() {
                            return Err(format!(
                                "non-ASCII character in byte string at line {start_line}"
                            ));
                        }
                        i += 1;
                    },
                    None => loop {
                        if i >= chars.len() {
                            body_end = Some(i);
                            break false;
                        }
                        if chars[i] == '\\' {
                            match string_escape_end(&chars, i, flavor) {
                                Ok(end) => i = end,
                                Err(error) => return Err(format!("{error} at line {start_line}")),
                            }
                        } else if chars[i] == '"' {
                            body_end = Some(i);
                            i += 1;
                            break true;
                        } else {
                            if flavor == StringFlavor::C && chars[i] == '\0' {
                                return Err(format!(
                                    "direct NUL is not valid in C string at line {start_line}"
                                ));
                            }
                            if flavor == StringFlavor::Byte && !chars[i].is_ascii() {
                                return Err(format!(
                                    "non-ASCII character in byte string at line {start_line}"
                                ));
                            }
                            i += 1;
                        }
                    },
                };
                if !terminated {
                    return Err(format!(
                        "unterminated string at {start_line} offset {start}: {:?}",
                        chars[start..chars.len().min(start + 32)]
                            .iter()
                            .collect::<String>()
                    ));
                }
                Some((
                    Kind::Str,
                    chars[body_start..body_end.expect("terminated string")]
                        .iter()
                        .collect(),
                ))
            } else if chars[i] == '\'' {
                match char_end(&chars, i, false) {
                    Ok(Some(end)) => {
                        i = end;
                        Some((Kind::Char, String::new()))
                    }
                    Ok(None) => None,
                    Err(error) => return Err(format!("{error} at line {start_line}")),
                }
            } else if chars[i] == 'b'
                && chars.get(i + 1) == Some(&'\'')
                && (i == 0 || !(chars[i - 1].is_alphanumeric() || chars[i - 1] == '_'))
            {
                match char_end(&chars, i + 1, true) {
                    Ok(Some(end)) => {
                        i = end;
                        Some((Kind::Char, String::new()))
                    }
                    Ok(None) => unreachable!("byte character cannot be a lifetime"),
                    Err(error) => return Err(format!("{error} at line {start_line}")),
                }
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
                    if chars[i].is_ascii_alphabetic() && chars.get(i + 1) == Some(&'"') {
                        return Err(format!("malformed literal at {start_line}"));
                    }
                    if chars[i] == '\n' {
                        line += 1;
                    }
                    i += 1;
                }
            }
        }
        flush(&mut tokens, code_start, chars.len(), code_line);
        Ok(tokens)
    }

    fn masked_non_code(code: &str, keep_literals: bool) -> String {
        lex(code)
            .unwrap_or_else(|error| panic!("scanner rejected source: {error}"))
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

    /// One file-level `mod NAME;` declaration with its normalized attributes.
    struct FileMod {
        name: String,
        attrs: Vec<String>,
    }

    /// File-level `mod NAME;` declarations of masked source. Inline modules are
    /// skipped, and any other item between an attribute run and `mod` drops the run.
    fn file_mods(masked: &str) -> Result<Vec<FileMod>, String> {
        let b: Vec<char> = masked.chars().collect();
        let is_ident = |c: char| c.is_alphanumeric() || c == '_';
        let balanced = |from: usize| -> Result<usize, String> {
            balanced_end(&b, from).ok_or_else(|| "unbalanced attribute".to_string())
        };
        let skip_ws = |mut i: usize| {
            while i < b.len() && b[i].is_whitespace() {
                i += 1;
            }
            i
        };
        let ident_end = |mut i: usize| {
            while i < b.len() && is_ident(b[i]) {
                i += 1;
            }
            i
        };
        let word = |from: usize, to: usize| -> String { b[from..to].iter().collect() };
        let (mut mods, mut attrs, mut depth, mut i) = (Vec::new(), Vec::<String>::new(), 0usize, 0);
        while i < b.len() {
            match b[i] {
                c if c.is_whitespace() => i += 1,
                '{' => {
                    depth += 1;
                    attrs.clear();
                    i += 1;
                }
                '}' => {
                    depth = depth.checked_sub(1).ok_or("unbalanced braces")?;
                    attrs.clear();
                    i += 1;
                }
                _ if depth > 0 => i += 1,
                '#' => {
                    let at = skip_ws(i + 1);
                    let inner = b.get(at) == Some(&'!');
                    let open = if inner { skip_ws(at + 1) } else { at };
                    if b.get(open) != Some(&'[') {
                        attrs.clear();
                        i += 1;
                        continue;
                    }
                    let start = i;
                    i = balanced(open)?;
                    if !inner {
                        attrs.push(word(start, i).split_whitespace().collect());
                    }
                }
                c if is_ident(c) => {
                    let end = ident_end(i);
                    match word(i, end).as_str() {
                        "pub" => {
                            i = skip_ws(end);
                            if b.get(i) == Some(&'(') {
                                i = balanced(i)?;
                            }
                        }
                        "mod" => {
                            let start = skip_ws(end);
                            let name_end = ident_end(start);
                            let after = skip_ws(name_end);
                            if name_end > start && b.get(after) == Some(&';') {
                                mods.push(FileMod {
                                    name: word(start, name_end),
                                    attrs: std::mem::take(&mut attrs),
                                });
                                i = after + 1;
                            } else {
                                attrs.clear();
                                i = end;
                            }
                        }
                        _ => {
                            attrs.clear();
                            i = end;
                        }
                    }
                }
                _ => {
                    attrs.clear();
                    i += 1;
                }
            }
        }
        Ok(mods)
    }

    fn rust_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) -> Result<(), String> {
        for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.is_dir() {
                rust_files(&path, out)?;
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
        Ok(())
    }

    /// Files under `src` reached through an exact `#[cfg(test)] mod NAME;`
    /// declaration, and every file below them. Compound predicates stay
    /// production (fail-closed); `#[path]` on such a declaration is an error.
    pub fn test_only_files(
        src: &std::path::Path,
    ) -> Result<std::collections::BTreeSet<std::path::PathBuf>, String> {
        let mut files = Vec::new();
        rust_files(src, &mut files)?;
        let mut test = std::collections::BTreeSet::new();
        let mut queue: Vec<(std::path::PathBuf, bool)> =
            files.into_iter().map(|f| (f, false)).collect();
        while let Some((path, is_test)) = queue.pop() {
            let text =
                std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let mods = file_mods(&masked_non_code(&text, false))
                .map_err(|e| format!("{}: {e}", path.display()))?;
            let dir = path.parent().unwrap().to_path_buf();
            let stem = path.file_stem().unwrap().to_string_lossy().to_string();
            let dir = if matches!(stem.as_str(), "lib" | "main" | "mod") {
                dir
            } else {
                dir.join(&stem)
            };
            for m in mods {
                if !is_test && !m.attrs.iter().any(|a| a == "#[cfg(test)]") {
                    continue;
                }
                if m.attrs.iter().any(|a| {
                    a.starts_with("#[path") || (a.starts_with("#[cfg_attr(") && a.contains("path="))
                }) {
                    return Err(format!("{}: #[path] on `mod {};`", path.display(), m.name));
                }
                let flat = dir.join(format!("{}.rs", m.name));
                let nested = dir.join(&m.name).join("mod.rs");
                let child = match (flat.is_file(), nested.is_file()) {
                    (true, false) => flat,
                    (false, true) => nested,
                    _ => {
                        return Err(format!(
                            "{}: cannot resolve `mod {};` to exactly one file",
                            path.display(),
                            m.name
                        ))
                    }
                };
                if test.insert(child.clone()) {
                    queue.push((child, true));
                }
            }
        }
        Ok(test)
    }

    /// Whether `rel` (a repository-relative path) is a test-only file of the live `src/` tree.
    pub fn is_test_only_file(rel: &str) -> bool {
        static LIVE: std::sync::OnceLock<std::collections::BTreeSet<std::path::PathBuf>> =
            std::sync::OnceLock::new();
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        LIVE.get_or_init(|| {
            test_only_files(&root.join("src")).unwrap_or_else(|e| panic!("test-only files: {e}"))
        })
        .contains(&root.join(rel))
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
            .map(|(n, c)| if removed[n] && c != '\n' { ' ' } else { c })
            .collect()
    }

    pub fn strip_comments(code: &str) -> String {
        lex(code)
            .unwrap_or_else(|error| panic!("scanner rejected source: {error}"))
            .into_iter()
            .map(|t| match t.kind {
                Kind::Comment => t.raw.chars().filter(|c| *c == '\n').collect(),
                _ => t.raw,
            })
            .collect()
    }

    pub fn comments(code: &str) -> Vec<(usize, String)> {
        let mut out = Vec::new();
        for t in lex(code)
            .unwrap_or_else(|error| panic!("scanner rejected source: {error}"))
            .into_iter()
            .filter(|t| t.kind == Kind::Comment)
        {
            out.extend(
                t.raw
                    .split('\n')
                    .enumerate()
                    .map(|(n, s)| (t.line + n, s.to_string())),
            );
        }
        out
    }

    fn decoded_literal_body(raw: &str, body: &str) -> String {
        let is_raw = raw.starts_with('r') || raw.starts_with("br") || raw.starts_with("cr");
        if is_raw {
            return body.to_string();
        }
        let chars: Vec<char> = body.chars().collect();
        let mut out = String::new();
        let mut i = 0;
        while i < chars.len() {
            if chars[i] != '\\' {
                out.push(chars[i]);
                i += 1;
                continue;
            }
            let Some(&escape) = chars.get(i + 1) else {
                out.push('\\');
                break;
            };
            if escape == '\n' || escape == '\r' {
                i += 2;
                if escape == '\r' && chars.get(i) == Some(&'\n') {
                    i += 1;
                }
                while chars.get(i).is_some_and(|c| c.is_whitespace()) {
                    i += 1;
                }
            } else if escape == 'x'
                && chars.get(i + 2).is_some_and(|c| c.is_ascii_hexdigit())
                && chars.get(i + 3).is_some_and(|c| c.is_ascii_hexdigit())
            {
                let value =
                    chars[i + 2].to_digit(16).unwrap() * 16 + chars[i + 3].to_digit(16).unwrap();
                out.push(char::from_u32(value).unwrap());
                i += 4;
            } else if escape == 'u' && chars.get(i + 2) == Some(&'{') {
                let mut end = i + 3;
                let mut value = 0u32;
                while chars.get(end).is_some_and(|c| c.is_ascii_hexdigit()) {
                    value = value * 16 + chars[end].to_digit(16).unwrap();
                    end += 1;
                }
                if chars.get(end) == Some(&'}') {
                    out.push(char::from_u32(value).unwrap());
                    i = end + 1;
                } else {
                    out.push('\\');
                    i += 1;
                }
            } else {
                out.push(match escape {
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    '0' => '\0',
                    other => other,
                });
                i += 2;
            }
        }
        out
    }

    pub fn string_literals(code: &str) -> Vec<(usize, String)> {
        lex(code)
            .unwrap_or_else(|error| panic!("scanner rejected source: {error}"))
            .into_iter()
            .filter(|t| t.kind == Kind::Str)
            .map(|t| (t.line, decoded_literal_body(&t.raw, &t.body)))
            .collect()
    }

    pub fn mask_literals(code: &str) -> String {
        masked_non_code(code, true)
    }
}

// ---------------------------------------------------------------------------
// Source scanning helpers
// ---------------------------------------------------------------------------

fn root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"))
}

use self::nr3_scan::{
    comments, lex, mask_literals, production_code_source, string_literals, strip_comments, Kind,
    Token,
};

fn production_code(rel: &str) -> String {
    if nr3_scan::is_test_only_file(rel) {
        return String::new();
    }
    production_code_source(&read(rel))
}

const M3_FIXED: &[&str] = &["src/semantic.rs", "src/semantic/type_checker.rs"];
const M3_DIRS: &[&str] = &["src/tier2"];

/// Constructs that emit text to a user, a log, an error value or a generated file.
const OUTPUT_MARKERS: &[&str] = &[
    "#[error(",
    "panic!(",
    ".expect(",
    "unreachable!(",
    "anyhow!(",
    "bail!(",
    "eprintln!(",
    "println!(",
    "eprint!(",
    "print!(",
    "write!(",
    "writeln!(",
];

/// Symbols through which a diagnostic or catalog message would be built.
const DIAGNOSTIC_SYMBOLS: &[&str] = &[
    "Diagnostic",
    "message_ms",
    "message_en",
    "CatalogError",
    "render_pair",
    "messages::",
];

fn json(rel: &str) -> serde_json::Value {
    serde_json::from_str(&read(rel)).unwrap_or_else(|e| panic!("parse {rel}: {e}"))
}

fn rust_files_in(dir: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut stack = vec![root().join(dir)];
    while let Some(path) = stack.pop() {
        for entry in std::fs::read_dir(&path).unwrap_or_else(|e| panic!("{path:?}: {e}")) {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                found.push(
                    path.strip_prefix(root())
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
            }
        }
    }
    found.sort();
    found
}

/// Every M3 file, derived from the filesystem.
fn m3_files() -> Vec<String> {
    let mut files: Vec<String> = M3_FIXED.iter().map(|f| f.to_string()).collect();
    for dir in M3_DIRS {
        files.extend(rust_files_in(dir));
    }
    files.sort();
    files
}

fn is_prose(text: &str) -> bool {
    let words = text
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| w.chars().count() >= 2)
        .count();
    words >= 2 && text.contains(char::is_whitespace)
}

/// Return `(start, end, token)` ranges in character offsets.
fn token_ranges(code: &str) -> Vec<(usize, usize, Token)> {
    let mut offset = 0;
    lex(code)
        .unwrap_or_else(|error| panic!("scanner rejected source: {error}"))
        .into_iter()
        .map(|token| {
            let start = offset;
            offset += token.raw.chars().count();
            (start, offset, token)
        })
        .collect()
}

/// Find the closing `)` for an output/error form, ignoring string tokens.
fn matching_paren(code: &[char], open: usize, ranges: &[(usize, usize, Token)]) -> Option<usize> {
    let mut depth: usize = 0;
    for (start, end, token) in ranges {
        if *end <= open || token.kind != Kind::Code {
            continue;
        }
        for (offset, ch) in code[*start..*end].iter().enumerate() {
            let at = *start + offset;
            if at < open {
                continue;
            }
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth = depth.checked_sub(1)?;
                    if depth == 0 {
                        return Some(at);
                    }
                }
                _ => {}
            }
        }
    }
    None
}

fn marker_opens(raw: &[char], marker: &str) -> Vec<usize> {
    let wanted: Vec<char> = marker.chars().collect();
    let mut opens = Vec::new();
    for start in 0..raw.len() {
        let mut at = start;
        let mut matched = true;
        let mut open = None;
        for ch in &wanted {
            while at < raw.len() && raw[at].is_whitespace() {
                at += 1;
            }
            if raw.get(at) != Some(ch) {
                matched = false;
                break;
            }
            if *ch == '(' {
                open = Some(at);
            }
            at += 1;
        }
        if matched {
            let boundary_ok =
                start == 0 || (!raw[start - 1].is_alphanumeric() && raw[start - 1] != '_');
            if boundary_ok {
                if let Some(open) = open {
                    opens.push(open);
                }
            }
        }
    }
    opens
}

/// Single-word literals are message sites only when structurally inside one of the
/// authorized output/error forms. This also handles a marker and literal on different
/// lines without treating return values, fields, constructors or helper calls as sites.
fn output_literal_lines(code: &str) -> BTreeSet<usize> {
    let chars: Vec<char> = code.chars().collect();
    let ranges = token_ranges(code);
    let mut searchable = chars.clone();
    for (start, end, token) in &ranges {
        if token.kind != Kind::Code {
            for ch in &mut searchable[*start..*end] {
                if *ch != '\n' {
                    *ch = ' ';
                }
            }
        }
    }
    let mut lines = BTreeSet::new();
    for marker in OUTPUT_MARKERS {
        for open in marker_opens(&searchable, marker) {
            let Some(close) = matching_paren(&chars, open, &ranges) else {
                continue;
            };
            for (literal_start, _, literal) in &ranges {
                if literal.kind == Kind::Str && *literal_start > open && *literal_start < close {
                    lines.insert(literal.line);
                }
            }
        }
    }
    lines
}

/// Lines of `code` (comments already stripped) that are message sites.
fn site_lines(code: &str) -> BTreeSet<usize> {
    let mut site_lines: BTreeSet<usize> = string_literals(code)
        .into_iter()
        .filter(|(_, text)| is_prose(text))
        .map(|(line, _)| line)
        .collect();
    site_lines.extend(output_literal_lines(code));
    for (index, line) in code.lines().enumerate() {
        let compact: String = line.chars().filter(|c| !c.is_whitespace()).collect();
        if OUTPUT_MARKERS
            .iter()
            .any(|marker| compact.contains(&squash(marker)))
        {
            site_lines.insert(index + 1);
        }
    }
    site_lines
}

// ---------------------------------------------------------------------------
// Stable anchors (R2 3.7)
// ---------------------------------------------------------------------------
//
// A classification entry is anchored by `{ file, function, key, ordinal }`
// (plus `text_anchor`, the first 40 characters of the message text, for class I
// sites whose key is `ice`) instead of a line number, so unrelated edits above a
// site do not invalidate it. Resolution parses the production source: the
// candidates are the string literals inside `function` whose body equals the key
// (keyed sites) or starts with `text_anchor` (key `ice`), in source order, and
// `ordinal` (1-based) selects one. A missing anchor fails.

const TEXT_ANCHOR_LEN: usize = 40;
const MODULE_LEVEL: &str = "<module>";

/// Name of the innermost `fn` whose body holds the first code character of each
/// line (index 0 is line 1); `<module>` outside every function body.
fn enclosing_functions(code: &str) -> Vec<String> {
    let mut masked = String::new();
    for token in lex(code).unwrap_or_else(|error| panic!("scanner rejected source: {error}")) {
        if token.kind == Kind::Code {
            masked.push_str(&token.raw);
        } else {
            masked.extend(
                token
                    .raw
                    .chars()
                    .map(|c| if c == '\n' { '\n' } else { ' ' }),
            );
        }
    }
    let chars: Vec<char> = masked.chars().collect();
    let mut stack: Vec<Option<String>> = Vec::new();
    let mut pending: Option<(String, i32)> = None;
    let mut per_line = Vec::new();
    let mut at_line_start = true;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\n' {
            if at_line_start {
                per_line.push(innermost(&stack));
            }
            at_line_start = true;
            i += 1;
            continue;
        }
        if at_line_start && !c.is_whitespace() {
            per_line.push(innermost(&stack));
            at_line_start = false;
        }
        if c.is_alphanumeric() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let word_boundary =
                start == 0 || !(chars[start - 1].is_alphanumeric() || chars[start - 1] == '_');
            if word == "fn" && word_boundary {
                let mut j = i;
                while j < chars.len() && chars[j].is_whitespace() {
                    j += 1;
                }
                let name_start = j;
                while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '_') {
                    j += 1;
                }
                if j > name_start {
                    pending = Some((chars[name_start..j].iter().collect(), 0));
                    i = j;
                }
            }
            continue;
        }
        match c {
            '(' | '[' => {
                if let Some((_, depth)) = pending.as_mut() {
                    *depth += 1;
                }
            }
            ')' | ']' => {
                if let Some((_, depth)) = pending.as_mut() {
                    *depth -= 1;
                }
            }
            '{' => match pending.take() {
                Some((name, 0)) => stack.push(Some(name)),
                other => {
                    pending = other;
                    stack.push(None);
                }
            },
            ';' => {
                if matches!(pending, Some((_, 0))) {
                    pending = None;
                }
            }
            '}' => {
                stack.pop();
            }
            _ => {}
        }
        i += 1;
    }
    if !at_line_start {
        per_line.push(innermost(&stack));
    }
    per_line
}

fn innermost(stack: &[Option<String>]) -> String {
    stack
        .iter()
        .rev()
        .find_map(|entry| entry.clone())
        .unwrap_or_else(|| MODULE_LEVEL.to_string())
}

/// Raw bodies of string literals with their line, in source order.
fn raw_literals(code: &str) -> Vec<(usize, String)> {
    lex(code)
        .unwrap_or_else(|error| panic!("scanner rejected source: {error}"))
        .into_iter()
        .filter(|t| t.kind == Kind::Str)
        .map(|t| (t.line, t.body))
        .collect()
}

fn text_anchor_of(text: &str) -> String {
    text.chars().take(TEXT_ANCHOR_LEN).collect()
}

struct IndexedLiteral {
    line: usize,
    function: String,
    body: String,
}

struct IndexedSource {
    literals: Vec<IndexedLiteral>,
    /// (line, enclosing function, trimmed text) of every production line.
    lines: Vec<(usize, String, String)>,
}

/// Literals and lines of a file's production source with their enclosing
/// function, built once per file (the scan is linear but the files are large).
fn source_index(file: &str) -> std::sync::Arc<IndexedSource> {
    use std::sync::{Arc, Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<BTreeMap<String, Arc<IndexedSource>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(found) = cache.lock().unwrap().get(file) {
        return found.clone();
    }
    let code = strip_comments(&production_code(file));
    let functions = enclosing_functions(&code);
    let index = Arc::new(IndexedSource {
        literals: raw_literals(&code)
            .into_iter()
            .map(|(line, body)| IndexedLiteral {
                line,
                function: functions[line - 1].clone(),
                body,
            })
            .collect(),
        lines: code
            .lines()
            .enumerate()
            .map(|(at, text)| (at + 1, functions[at].clone(), text.trim().to_string()))
            .collect(),
    });
    cache
        .lock()
        .unwrap()
        .insert(file.to_string(), index.clone());
    index
}

/// Lines (ascending) an anchor selects among, before `ordinal`. Keyed sites:
/// literals equal to the key. Key `ice`: literals starting with `text_anchor`
/// and lines whose trimmed source starts with it (sites without literal text
/// carry the prefix of their source line).
fn anchor_candidates(
    file: &str,
    function: &str,
    key: &str,
    text_anchor: Option<&str>,
) -> Vec<usize> {
    let index = source_index(file);
    let mut found: BTreeSet<usize> = index
        .literals
        .iter()
        .filter(|literal| {
            literal.function == function
                && match text_anchor {
                    Some(anchor) => literal.body.starts_with(anchor),
                    None => literal.body == key,
                }
        })
        .map(|literal| literal.line)
        .collect();
    if let Some(anchor) = text_anchor {
        found.extend(
            index
                .lines
                .iter()
                .filter(|(_, owner, text)| owner == function && text.starts_with(anchor))
                .map(|(line, _, _)| *line),
        );
    }
    found.into_iter().collect()
}

/// Resolve an `anchor` object to the line of its literal, failing closed.
fn resolve_anchor(anchor: &serde_json::Value) -> Result<usize, String> {
    let field = |name: &str| {
        anchor[name]
            .as_str()
            .ok_or_else(|| format!("anchor {anchor}: missing `{name}`"))
    };
    let (file, function, key) = (field("file")?, field("function")?, field("key")?);
    let ordinal = anchor["ordinal"]
        .as_u64()
        .filter(|n| *n >= 1)
        .ok_or_else(|| format!("anchor {anchor}: `ordinal` must be a 1-based integer"))?
        as usize;
    let text_anchor = match (key, anchor.get("text_anchor")) {
        ("ice", Some(value)) => Some(
            value
                .as_str()
                .filter(|t| !t.is_empty() && t.chars().count() <= TEXT_ANCHOR_LEN)
                .ok_or_else(|| format!("anchor {anchor}: bad `text_anchor`"))?,
        ),
        ("ice", None) => return Err(format!("anchor {anchor}: key `ice` needs `text_anchor`")),
        (_, None) => None,
        (_, Some(_)) => {
            return Err(format!(
                "anchor {anchor}: only key `ice` takes `text_anchor`"
            ))
        }
    };
    anchor_candidates(file, function, key, text_anchor)
        .get(ordinal - 1)
        .copied()
        .ok_or_else(|| {
            format!("anchor {anchor}: not found in {file} (fn `{function}`, ordinal {ordinal})")
        })
}

fn m3_site_lines(rel: &str) -> BTreeSet<usize> {
    site_lines(&strip_comments(&production_code(rel)))
}

fn m3_record() -> serde_json::Value {
    json("docs/governance/nr2-message-classification.json")["m3"].clone()
}

fn words(rel: &str) -> BTreeSet<String> {
    read(rel)
        .lines()
        .map(str::trim)
        .filter(|w| !w.is_empty() && !w.starts_with('#'))
        .map(str::to_lowercase)
        .collect()
}

fn malay_words() -> BTreeSet<String> {
    let mut all = words("tests/fixtures/nr3_m2/malay_words.txt");
    all.extend(words("tests/fixtures/nr3_m3/malay_words_extra.txt"));
    all
}

fn malay_hits(text: &str, list: &BTreeSet<String>) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|token| list.contains(*token))
        .map(str::to_string)
        .collect()
}

fn is_alias_table_row(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("(\"") && line.contains("\", TokenKind::")
}

// ---------------------------------------------------------------------------
// 1. Classification coverage derived from the filesystem
// ---------------------------------------------------------------------------

/// Problems between `listed` (file -> classified lines) and the computed sites.
fn coverage_problems(
    computed: &BTreeMap<String, BTreeSet<usize>>,
    listed: &BTreeMap<String, BTreeSet<usize>>,
) -> Vec<String> {
    let mut problems = Vec::new();
    for (file, lines) in computed {
        let have = listed.get(file).cloned().unwrap_or_default();
        for line in lines.difference(&have) {
            problems.push(format!("{file}:{line}: message site not classified"));
        }
        for line in have.difference(lines) {
            problems.push(format!("{file}:{line}: stale classification entry"));
        }
    }
    for file in listed.keys() {
        if !computed.contains_key(file) {
            problems.push(format!("{file}: classified but not an M3 file"));
        }
    }
    problems
}

fn listed_sites(record: &serde_json::Value) -> BTreeMap<String, BTreeSet<usize>> {
    let mut listed: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    for site in record["sites"].as_array().expect("m3.sites") {
        let line = resolve_anchor(&site["anchor"]).unwrap_or_else(|e| panic!("{e}"));
        listed
            .entry(site["file"].as_str().unwrap().to_string())
            .or_default()
            .insert(line);
    }
    listed
}

#[test]
fn m3_scope_files_equal_the_filesystem() {
    let record = m3_record();
    let scope: Vec<String> = record["scope_files"]
        .as_array()
        .expect("m3.scope_files")
        .iter()
        .map(|f| f.as_str().unwrap().to_string())
        .collect();
    assert_eq!(scope, m3_files(), "m3.scope_files vs src/ on disk");
    let described: BTreeSet<String> = record["files"]
        .as_array()
        .expect("m3.files")
        .iter()
        .map(|f| f["file"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        described,
        scope.iter().cloned().collect::<BTreeSet<_>>(),
        "every M3 file needs a reachability entry"
    );
}

#[test]
fn quarantine_is_never_production_scope() {
    let record = json("docs/governance/nr2-message-classification.json");
    let mut files: Vec<String> = Vec::new();
    for scope in [&record["scope_files"], &record["m3"]["scope_files"]] {
        files.extend(
            scope
                .as_array()
                .expect("scope_files")
                .iter()
                .map(|f| f.as_str().unwrap().to_string()),
        );
    }
    for list in [
        &record["sites"],
        &record["m3"]["sites"],
        &record["m3"]["files"],
    ] {
        files.extend(
            list.as_array()
                .expect("file list")
                .iter()
                .map(|e| e["file"].as_str().unwrap().to_string()),
        );
    }
    for file in &files {
        assert!(
            !file.starts_with("research/"),
            "{file}: quarantine in scope"
        );
    }
    for dir in M3_DIRS {
        assert!(dir.starts_with("src/"), "{dir}: M3_DIRS outside src/");
    }
}

#[test]
fn m3_every_message_site_is_classified_and_no_entry_is_stale() {
    let record = m3_record();
    let computed: BTreeMap<String, BTreeSet<usize>> = m3_files()
        .into_iter()
        .map(|file| {
            let lines = m3_site_lines(&file);
            (file, lines)
        })
        .filter(|(_, lines)| !lines.is_empty())
        .collect();
    let problems = coverage_problems(&computed, &listed_sites(&record));
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn m3_site_entries_are_well_formed_and_class_i_has_unreachability_evidence() {
    let record = m3_record();
    let canonical = json("dict/messages.json");
    let gaps = json("docs/governance/stage-b-known-lowering-gaps.json");
    let gap_ids: BTreeSet<&str> = gaps["gaps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["id"].as_str().unwrap())
        .collect();
    let visible: BTreeMap<&str, bool> = record["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["file"].as_str().unwrap(),
                f["user_visible"].as_bool().expect("user_visible"),
            )
        })
        .collect();
    let mut cache: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for site in record["sites"].as_array().unwrap() {
        let file = site["file"].as_str().unwrap();
        assert!(
            site.get("line").is_none(),
            "{file}: m3 sites are anchored, not line-pinned"
        );
        let line = resolve_anchor(&site["anchor"]).unwrap_or_else(|e| panic!("{e}"));
        let class = site["class"].as_str().unwrap();
        let key = site["key"].as_str().unwrap_or("");
        assert!(!site["text"].as_str().unwrap().is_empty(), "{file}:{line}");
        let lines = cache
            .entry(file.to_string())
            .or_insert_with(|| read(file).lines().map(str::to_string).collect());
        let source = lines
            .get(line - 1)
            .unwrap_or_else(|| panic!("{file}:{line}"));
        match class {
            "I" => {
                assert_eq!(key, "ice", "{file}:{line}");
                assert_eq!(
                    visible.get(file),
                    Some(&false),
                    "{file}:{line}: class I requires a file proven not user-visible"
                );
            }
            "U" | "R" => {
                assert_eq!(
                    visible.get(file),
                    Some(&true),
                    "{file}:{line}: class {class} requires a user-visible file"
                );
                let entry = &canonical["messages"][key];
                assert_eq!(entry["class"], class, "{file}:{line}: `{key}` class");
                assert!(source.contains(&format!("\"{key}\"")), "{file}:{line}");
                if class == "R" {
                    let gap = site["gap_id"].as_str().expect("R site needs gap_id");
                    assert!(gap_ids.contains(gap), "{file}:{line}: unknown gap {gap}");
                }
            }
            other => panic!("{file}:{line}: class {other}"),
        }
    }
}

/// Every classification entry (top-level and M3) carries an anchor that
/// resolves, belongs to its own file and key, and is unique.
fn anchored_entries() -> Vec<(&'static str, serde_json::Value)> {
    let record = json("docs/governance/nr2-message-classification.json");
    let mut entries = Vec::new();
    for site in record["sites"].as_array().expect("sites") {
        entries.push(("sites", site.clone()));
    }
    for site in record["m3"]["sites"].as_array().expect("m3.sites") {
        entries.push(("m3.sites", site.clone()));
    }
    entries
}

#[test]
fn every_classification_anchor_resolves_and_is_consistent() {
    let mut seen = BTreeSet::new();
    let mut resolved_lines: BTreeMap<(&str, String), BTreeSet<usize>> = BTreeMap::new();
    for (list, site) in anchored_entries() {
        let file = site["file"].as_str().unwrap();
        let key = site["key"].as_str().unwrap();
        let anchor = &site["anchor"];
        assert_eq!(anchor["file"], file, "{list}: anchor file");
        assert_eq!(anchor["key"], key, "{list}: anchor key");
        assert_eq!(
            anchor.get("text_anchor").is_some(),
            key == "ice",
            "{list} {file}: text_anchor only for key `ice`"
        );
        assert!(
            seen.insert((list, anchor.to_string())),
            "duplicate anchor {anchor}"
        );
        let line = resolve_anchor(anchor).unwrap_or_else(|e| panic!("{list}: {e}"));
        assert!(
            resolved_lines
                .entry((list, file.to_string()))
                .or_default()
                .insert(line),
            "{list} {file}:{line}: two entries resolve to one line"
        );
        // Top-level entries still carry the legacy line; it must agree.
        if let Some(legacy) = site.get("line") {
            assert_eq!(
                legacy.as_u64(),
                Some(line as u64),
                "{list} {file}: legacy line vs anchor"
            );
        } else {
            assert_eq!(list, "m3.sites", "only M3 entries drop the line");
        }
    }
    assert_eq!(seen.len(), anchored_entries().len(), "anchored entry count");
}

#[test]
fn anchor_resolution_fails_closed() {
    let (_, keyed) = anchored_entries()
        .into_iter()
        .find(|(_, s)| s["key"] != "ice")
        .expect("a keyed site");
    let (_, ice) = anchored_entries()
        .into_iter()
        .find(|(_, s)| s["key"] == "ice")
        .expect("a class I site");
    let with = |site: &serde_json::Value, field: &str, value: serde_json::Value| {
        let mut anchor = site["anchor"].clone();
        anchor[field] = value;
        anchor
    };
    assert!(resolve_anchor(&keyed["anchor"]).is_ok());
    assert!(resolve_anchor(&ice["anchor"]).is_ok());
    for (name, anchor) in [
        (
            "unknown function",
            with(&keyed, "function", "no_such_function".into()),
        ),
        ("renamed key", with(&keyed, "key", "no.such_key".into())),
        ("ordinal past the end", with(&keyed, "ordinal", 999.into())),
        ("ordinal zero", with(&keyed, "ordinal", 0.into())),
        ("ordinal not a number", with(&keyed, "ordinal", "1".into())),
        (
            "unknown file",
            with(&keyed, "file", "src/no_such_file.rs".into()),
        ),
        (
            "text_anchor on a keyed site",
            with(&keyed, "text_anchor", "x".into()),
        ),
        (
            "changed text_anchor",
            with(&ice, "text_anchor", "no such text anywhere".into()),
        ),
        ("empty text_anchor", with(&ice, "text_anchor", "".into())),
    ] {
        let outcome = std::panic::catch_unwind(|| resolve_anchor(&anchor));
        assert!(
            matches!(outcome, Ok(Err(_)) | Err(_)),
            "{name}: resolved instead of failing"
        );
    }
    let mut missing_text = ice["anchor"].clone();
    missing_text.as_object_mut().unwrap().remove("text_anchor");
    assert!(
        resolve_anchor(&missing_text).is_err(),
        "ice without text_anchor"
    );
}

#[test]
fn enclosing_functions_follow_braces_not_text() {
    let code = "const A: &str = \"fn fake() {\";\nfn outer() {\n    let s = \"}\";\n    if true {\n        x();\n    }\n    fn inner() {\n        y();\n    }\n    z();\n}\ntrait T {\n    fn declared();\n}\nimpl T for S {\n    fn declared() {\n        w();\n    }\n}\n";
    let names = enclosing_functions(code);
    let at = |line: usize| names[line - 1].as_str();
    assert_eq!(at(1), MODULE_LEVEL);
    assert_eq!(at(3), "outer");
    assert_eq!(at(5), "outer");
    assert_eq!(at(8), "inner");
    assert_eq!(at(10), "outer");
    assert_eq!(at(13), MODULE_LEVEL);
    assert_eq!(at(17), "declared");
}

#[test]
fn m3_coverage_checker_rejects_unclassified_and_stale_sites() {
    let computed = BTreeMap::from([("src/x.rs".to_string(), BTreeSet::from([3usize, 9]))]);
    let listed = BTreeMap::from([("src/x.rs".to_string(), BTreeSet::from([3usize, 12]))]);
    let problems = coverage_problems(&computed, &listed).join("\n");
    assert!(problems.contains("src/x.rs:9: message site not classified"));
    assert!(problems.contains("src/x.rs:12: stale classification entry"));
    let extra = BTreeMap::from([("src/y.rs".to_string(), BTreeSet::from([1usize]))]);
    assert!(coverage_problems(&computed, &extra)
        .join("\n")
        .contains("src/y.rs: classified but not an M3 file"));
}

#[test]
fn site_detector_finds_prose_literals_and_output_macros() {
    let code = "let a = \"two words\";\nlet b = \"single\";\nwrite!(f, \"x\")?;\n";
    assert_eq!(site_lines(code), BTreeSet::from([1usize, 3]));
}

#[test]
fn site_detector_tracks_single_word_literals_in_multiline_output_and_error_forms() {
    let code = r#"write!(
    f,
    "Ready",
)?;
#[error(
    "Invalid",
)]
println!(
    "Printed",
);
"#;
    assert_eq!(site_lines(code), BTreeSet::from([1usize, 3, 5, 6, 8, 9]));
}

#[test]
fn site_detector_rejects_single_word_literals_in_non_message_forms() {
    let code = r#"return "Returned";
let value = Widget { field: "Field" };
helper(
    "Helper",
);
some_macro(
    "Macro",
);
"#;
    let sites = site_lines(code);
    assert!(sites.is_empty(), "unexpected sites: {sites:?}");
}

// ---------------------------------------------------------------------------
// 2. Unreachability evidence (mechanical, per file)
// ---------------------------------------------------------------------------

/// Code of every `src/` file outside `exclude`, comments stripped, non-test only.
fn outside_code(exclude: &dyn Fn(&str) -> bool) -> Vec<(String, String)> {
    rust_files_in("src")
        .into_iter()
        .filter(|f| !exclude(f))
        .map(|f| {
            let code = strip_comments(&production_code(&f));
            (f, code)
        })
        .collect()
}

fn is_m3(file: &str) -> bool {
    m3_files().iter().any(|m| m == file)
}

/// Identifier-ish tokens `prefix...` found in `code` (path characters included).
fn path_refs(code: &str, prefix: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut rest = code;
    while let Some(at) = rest.find(prefix) {
        let tail = &rest[at..];
        let end = tail
            .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':'))
            .unwrap_or(tail.len());
        found.insert(tail[..end].to_string());
        rest = &tail[end.max(1)..];
    }
    found
}

fn check_not_compiled(file: &str) -> Result<(), String> {
    let module = file.split('/').nth(1).unwrap();
    for entry in [
        "src/lib.rs",
        "src/main.rs",
        "src/cli/mod.rs",
        "src/driver.rs",
        "src/driver/render.rs",
    ] {
        let code = production_code(entry);
        let t = tokens(&code);
        for i in 0..t.len() {
            if t.get(i) == Some(&"mod".to_string()) && t.get(i + 1) == Some(&module.to_string()) {
                return Err(format!("{entry} declares module `{module}`"));
            }
        }
    }
    for (other, code) in outside_code(&|f| f.starts_with(&format!("src/{module}/"))) {
        let squashed = squash(&code);
        if squashed.contains(&format!("crate::{module}::"))
            || squashed.contains(&format!("self::{module}::"))
            || squashed.contains(&format!("super::{module}::"))
        {
            return Err(format!("{other} references `{module}`"));
        }
        for (_, literal) in string_literals(&code) {
            if literal.starts_with(&format!("{module}/")) {
                return Err(format!("{other} includes {module} through #[path]"));
            }
        }
    }
    Ok(())
}

/// `tier2` is reachable from the CLI only through `validate_capabilities` in
/// `src/main.rs`, which calls these two functions and discards parse errors.
const TIER2_ALLOWED_ENTRIES: &[&str] = &[
    "logicodex::tier2::gate::GateRef::parse",
    "logicodex::tier2::gate::all_standard_domains",
];

/// Files that define a `TIER2_ALLOWED_ENTRIES` function: the only tier2 files with
/// code on a CLI command path.
fn tier2_entry_files() -> BTreeSet<String> {
    TIER2_ALLOWED_ENTRIES
        .iter()
        .map(|p| {
            let module: Vec<&str> = p["logicodex::tier2::".len()..].split("::").collect();
            format!("src/tier2/{}.rs", module[0])
        })
        .collect()
}

fn tier2_dependency_modules(
    file: &str,
    code: &str,
    modules: &BTreeSet<String>,
) -> Result<BTreeSet<String>, String> {
    let t = tokens(code);
    let mut aliases: BTreeMap<String, String> = BTreeMap::new();
    let mut found = BTreeSet::new();
    let candidate = |name: &str| {
        let direct = format!("src/tier2/{name}.rs");
        let nested = format!("src/tier2/{name}/mod.rs");
        [direct, nested]
            .into_iter()
            .find(|path| modules.contains(path))
    };
    let mut add = |name: &str, found: &mut BTreeSet<String>| -> Result<(), String> {
        if name == "self" || name == "super" || name == "tier2" {
            return Ok(());
        }
        let Some(path) = candidate(name) else {
            return Err(format!(
                "{file}: unresolved tier2 module reference `{name}`"
            ));
        };
        found.insert(path);
        Ok(())
    };
    for i in 0..t.len() {
        if t.get(i) == Some(&"mod".to_string()) {
            let Some(name) = t.get(i + 1) else {
                return Err(format!("{file}: incomplete mod declaration"));
            };
            if !t.get(i + 2).is_some_and(|x| x == ";" || x == "{") {
                return Err(format!("{file}: unparseable mod declaration"));
            }
            add(name, &mut found)?;
        }
        if t.get(i) == Some(&"use".to_string()) {
            let mut j = i + 1;
            while j + 3 < t.len() {
                if t[j] == "crate" && t[j + 1] == "::" && t[j + 2] == "tier2" && t[j + 3] == "::" {
                    if let Some(name) = t.get(j + 4) {
                        if name == "{" {
                            j += 5;
                            while j < t.len() && t[j] != "}" {
                                if t[j] == "as" {
                                    j += 1;
                                    continue;
                                }
                                if t[j].chars().all(|c| c.is_alphanumeric() || c == '_') {
                                    if t.get(j.wrapping_sub(1)).is_some_and(|x| x == "as") {
                                        j += 1;
                                        continue;
                                    }
                                    add(&t[j], &mut found)?;
                                    if t.get(j + 1).is_some_and(|x| x == "as") {
                                        if let Some(alias) = t.get(j + 2) {
                                            aliases.insert(alias.clone(), t[j].clone());
                                        }
                                    }
                                }
                                j += 1;
                            }
                        } else if candidate(name).is_some() {
                            add(name, &mut found)?;
                            if t.get(j + 1).is_some_and(|x| x == "as") {
                                if let Some(alias) = t.get(j + 2) {
                                    aliases.insert(alias.clone(), name.clone());
                                }
                            }
                        } else {
                            return Err(format!("{file}: unresolved tier2 import `{name}`"));
                        }
                    }
                    break;
                }
                if t[j] == "super" && t[j + 1] == "::" {
                    if let Some(name) = t.get(j + 2) {
                        if name == "{" {
                            j += 3;
                            while j < t.len() && t[j] != "}" {
                                if t[j] == "as" {
                                    j += 1;
                                    continue;
                                }
                                if t[j].chars().all(|c| c.is_alphanumeric() || c == '_') {
                                    if t.get(j.wrapping_sub(1)).is_some_and(|x| x == "as") {
                                        j += 1;
                                        continue;
                                    }
                                    add(&t[j], &mut found)?;
                                    if t.get(j + 1).is_some_and(|x| x == "as") {
                                        if let Some(alias) = t.get(j + 2) {
                                            aliases.insert(alias.clone(), t[j].clone());
                                        }
                                    }
                                }
                                j += 1;
                            }
                        } else if candidate(name).is_some() {
                            add(name, &mut found)?;
                        }
                    }
                    break;
                }
                if t[j] == ";" {
                    break;
                }
                j += 1;
            }
        }
        let name = if t.get(i + 1) == Some(&"::".to_string()) {
            if t[i] == "crate"
                && t.get(i + 2) == Some(&"tier2".to_string())
                && t.get(i + 3) == Some(&"::".to_string())
            {
                t.get(i + 4).filter(|name| *name != "{").cloned()
            } else if t[i] == "super" || t[i] == "self" {
                t.get(i + 2)
                    .filter(|name| candidate(name).is_some())
                    .cloned()
            } else {
                aliases.get(&t[i]).cloned()
            }
        } else {
            None
        };
        if let Some(name) = name {
            add(&name, &mut found)?;
        }
    }
    Ok(found)
}

/// Conservative transitive closure of tier2 module dependencies from the allowed
/// entry files. Unknown syntax or unresolved module references fail closed.
fn tier2_transitive_entry_files() -> Result<BTreeSet<String>, String> {
    let modules: BTreeSet<String> = rust_files_in("src/tier2").into_iter().collect();
    let mut reachable = tier2_entry_files();
    let mut pending: Vec<String> = reachable.iter().cloned().collect();
    while let Some(file) = pending.pop() {
        for candidate in tier2_dependency_modules(&file, &production_code(&file), &modules)? {
            if reachable.insert(candidate.clone()) {
                pending.push(candidate);
            }
        }
    }
    Ok(reachable)
}

/// File reachability: `src/main.rs` is the only code outside tier2 that names it,
/// and only through the allowed entry points.
fn check_tier2_entry_points(_file: &str) -> Result<(), String> {
    let transitive = tier2_transitive_entry_files()?;
    let expected = tier2_entry_files();
    if transitive != expected {
        return Err(format!(
            "tier2 transitive entry closure differs from allowed entries: {transitive:?}"
        ));
    }
    let mut seen = BTreeSet::new();
    // `src/net` is excluded: it is never compiled (see `not_compiled`).
    for (other, code) in outside_code(&|f| f.starts_with("src/tier2/") || f.starts_with("src/net/"))
    {
        for found in path_refs(&code, "tier2::") {
            // `logicodex::tier2::...` prefix is part of the matched token above only
            // when it starts there; normalise on the `tier2::` suffix.
            seen.insert(format!("{other}|{found}"));
        }
    }
    let allowed: BTreeSet<String> = TIER2_ALLOWED_ENTRIES
        .iter()
        .map(|p| format!("src/driver.rs|{}", &p["logicodex::".len()..]))
        .collect();
    if seen != allowed {
        return Err(format!("tier2 references outside tier2: {seen:?}"));
    }
    Ok(())
}

/// Every repository `.rs` file (outside `target/` and this file, whose literals
/// name the patterns), comments stripped, test modules included.
fn repo_rust_code() -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut stack = vec![root()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if path.is_dir() {
                if name != "target" && !name.starts_with('.') {
                    stack.push(path);
                }
            } else if path.extension().is_some_and(|e| e == "rs") {
                let rel = path
                    .strip_prefix(root())
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                if rel != "tests/nr3_enforcement.rs" {
                    let code = strip_comments(&read(&rel));
                    found.push((rel, code));
                }
            }
        }
    }
    found.sort();
    found
}

/// Whitespace removed, so `GateRef :: parse` and `GateRef::parse` look alike.
fn squash(code: &str) -> String {
    code.split_whitespace().collect()
}

/// Index of the delimiter closing the one at `open` in masked code.
fn matching_close(masked: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, c) in masked.char_indices().skip_while(|(i, _)| *i < open) {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Top-level match arms of the block opening at `open`: (pattern, body) pairs.
fn match_arms(code: &str, masked: &str, open: usize) -> Option<Vec<(String, String)>> {
    let close = matching_close(masked, open)?;
    let mut arms = Vec::new();
    let mut pos = open + 1;
    while masked[pos..close].trim().len() > 0 {
        let rest = &masked[pos..close];
        let mut depth = 0usize;
        let mut arrow = None;
        for (i, c) in rest.char_indices() {
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth = depth.checked_sub(1)?,
                '=' if depth == 0 && rest[i..].starts_with("=>") => {
                    arrow = Some(i);
                    break;
                }
                _ => {}
            }
        }
        let arrow = arrow?;
        let pattern = code[pos..pos + arrow].trim().to_string();
        let mut body_start = pos + arrow + 2;
        while masked[body_start..].starts_with(char::is_whitespace) {
            body_start += 1;
        }
        let body_end = if masked[body_start..].starts_with('{') {
            matching_close(masked, body_start)? + 1
        } else {
            let mut depth = 0usize;
            let mut end = close;
            for (i, c) in masked[body_start..close].char_indices() {
                match c {
                    '(' | '[' | '{' => depth += 1,
                    ')' | ']' | '}' => depth = depth.checked_sub(1)?,
                    ',' if depth == 0 => {
                        end = body_start + i;
                        break;
                    }
                    _ => {}
                }
            }
            end
        };
        arms.push((pattern, code[body_start..body_end].trim().to_string()));
        pos = body_end;
        if masked[pos..close].starts_with(',') {
            pos += 1;
        }
    }
    Some(arms)
}

/// Syntax-level tokens of `code` (comments dropped): identifiers, `::`, single
/// punctuation chars; every string literal is the one token `"` and every char literal
/// the one token `'`. Whitespace never matters, so `GateRef :: parse` equals
/// `GateRef::parse`.
fn tokens(code: &str) -> Vec<String> {
    let mut out = Vec::new();
    for token in lex(code).unwrap_or_else(|error| panic!("scanner rejected source: {error}")) {
        match token.kind {
            Kind::Comment => {}
            Kind::Str => out.push("\"".to_string()),
            Kind::Char => out.push("'".to_string()),
            Kind::Code => {
                let chars: Vec<char> = token.raw.chars().collect();
                let mut i = 0;
                while i < chars.len() {
                    let c = chars[i];
                    if c.is_whitespace() {
                        i += 1;
                    } else if c.is_alphanumeric() || c == '_' {
                        let start = i;
                        while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                            i += 1;
                        }
                        out.push(chars[start..i].iter().collect());
                    } else if c == ':' && chars.get(i + 1) == Some(&':') {
                        out.push("::".to_string());
                        i += 2;
                    } else {
                        out.push(c.to_string());
                        i += 1;
                    }
                }
            }
        }
    }
    out
}

/// Index of the token closing the delimiter opened at `open` (`(`, `[` or `{`).
fn close_token(t: &[String], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, tok) in t.iter().enumerate().skip(open) {
        match tok.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// `impl` blocks whose self type is `GateRef`: (trait name or "", body open, body close).
/// `None` when an `impl` header cannot be parsed (fail closed).
fn gate_ref_impls(t: &[String]) -> Option<Vec<(String, usize, usize)>> {
    let mut found = Vec::new();
    for (i, tok) in t.iter().enumerate() {
        if tok != "impl" {
            continue;
        }
        let open = i + t[i..].iter().position(|x| x == "{")?;
        let header = &t[i + 1..open];
        let header = &header[..header
            .iter()
            .position(|x| x == "where")
            .unwrap_or(header.len())];
        let (trait_part, owner) = match header.iter().rposition(|x| x == "for") {
            Some(at) => (&header[..at], &header[at + 1..]),
            None => (&header[..0], header),
        };
        if owner.iter().any(|x| x == "GateRef") {
            let name = trait_part
                .iter()
                .rev()
                .find(|x| x.chars().all(|c| c.is_alphanumeric() || c == '_'))
                .cloned()
                .unwrap_or_default();
            found.push((name, open, close_token(t, open)?));
        }
    }
    Some(found)
}

/// Every way a file can reach `GateRef::parse`, found in comment-stripped code.
/// Returns (direct call count, findings). A direct call is exactly the token run
/// `GateRef :: parse (` not followed by `?` after its closing paren; everything else
/// that could reach `parse` or rename `GateRef` is a finding.
fn gate_parse_uses(code: &str) -> (usize, Vec<String>) {
    let t = tokens(code);
    let is = |i: usize, s: &str| t.get(i).is_some_and(|x| x == s);
    let mut calls = 0;
    let mut findings = Vec::new();
    for i in 0..t.len() {
        match t[i].as_str() {
            "GateRef" | "GateParseError" if is(i + 1, "as") => {
                findings.push(format!("alias: `{} as`", t[i]));
            }
            "gate" | "tier2" if is(i + 1, "as") => {
                findings.push(format!("alias: `{} as`", t[i]));
            }
            "gate" | "tier2" if is(i + 1, "::") && is(i + 2, "*") => {
                findings.push(format!("glob import of {}", t[i]));
            }
            "type" => {
                let end = t[i..]
                    .iter()
                    .position(|x| x == ";")
                    .map_or(t.len(), |e| i + e);
                if t[i..end].iter().any(|x| x == "GateRef") {
                    findings.push("type alias of GateRef".to_string());
                }
            }
            "parse" if is(i + 1, "::") && is(i + 2, "<") => {
                if t[i + 2..t.len().min(i + 12)].iter().any(|x| x == "GateRef") {
                    findings.push("turbofish parse of GateRef".to_string());
                }
            }
            "GateRef" => {
                if is(i + 1, ">") && is(i + 2, "::") {
                    findings.push("qualified path `<GateRef>::`".to_string());
                }
                if is(i + 1, "::") {
                    if is(i + 2, "parse") {
                        if !is(i + 3, "(") {
                            findings.push("indirect reference to GateRef::parse".to_string());
                        } else {
                            calls += 1;
                            match close_token(&t, i + 3) {
                                Some(end) if is(end + 1, "?") => {
                                    findings.push("`?` propagation of GateRef::parse".to_string());
                                }
                                Some(_) => {}
                                None => findings.push("unbalanced GateRef::parse call".to_string()),
                            }
                        }
                    } else if is(i + 2, "{") || is(i + 2, "*") {
                        findings.push("braced or glob import of GateRef items".to_string());
                    }
                }
            }
            "Self" if is(i + 1, "::") && is(i + 2, "parse") => {
                findings.push("indirect reference to GateRef::parse via Self".to_string());
            }
            _ => {}
        }
    }
    match gate_ref_impls(&t) {
        None => findings.push("unparseable impl header".to_string()),
        Some(impls) => {
            for (trait_name, open, close) in impls {
                if !matches!(trait_name.as_str(), "" | "Debug" | "Display") {
                    findings.push(format!("`impl {trait_name} for GateRef` can reach parse"));
                }
                for i in open..close {
                    if is(i, "Self") && is(i + 1, "::") && is(i + 2, "parse") {
                        findings.push("Self::parse call inside impl GateRef".to_string());
                    }
                }
            }
        }
    }
    (calls, findings)
}

/// Expected `GateRef::parse` call sites in the repository, by file, with how each
/// is kept away from users. `main.rs` is proven structurally (see
/// `check_validate_capabilities`); `test_target` files are integration-test
/// targets, never compiled into the `logicodex` binary.
const GATE_PARSE_SITES: &[(&str, usize, &str)] = &[
    ("src/driver.rs", 1, "catalog_rendered_error_discarded"),
    ("tests/capability_fabric.rs", 4, "test_target"),
];

/// Inventory problems for `files` (path, comment-stripped code): any call site,
/// alias, or `GateParseError` mention beyond `GATE_PARSE_SITES`.
fn gate_parse_inventory_problems(files: &[(String, String)]) -> Vec<String> {
    let mut problems = Vec::new();
    for (file, code) in files {
        let (calls, findings) = gate_parse_uses(code);
        let expected = GATE_PARSE_SITES
            .iter()
            .find(|(f, _, _)| f == file)
            .map_or(0, |(_, n, _)| *n);
        if calls != expected {
            problems.push(format!(
                "{file}: {calls} GateRef::parse call(s), expected {expected}"
            ));
        }
        for finding in findings {
            problems.push(format!("{file}: {finding}"));
        }
        if file != "src/tier2/gate.rs" {
            if let Some(impls) = gate_ref_impls(&tokens(code)) {
                if !impls.is_empty() {
                    problems.push(format!("{file}: impl on GateRef outside src/tier2/gate.rs"));
                }
            }
        }
        let names_error = tokens(code).iter().any(|x| x == "GateParseError");
        if names_error && file != "src/tier2/gate.rs" && file != "src/tier2/mod.rs" {
            problems.push(format!("{file}: names GateParseError"));
        }
    }
    for (file, _, _) in GATE_PARSE_SITES {
        if !files.iter().any(|(f, _)| f == file) {
            problems.push(format!("{file}: expected call-site file is missing"));
        }
    }
    problems
}

/// A `test_target` call site must sit directly in a `#[test]` function of a file
/// under `tests/` that no other source file includes.
fn test_target_problems(file: &str, code: &str, others: &[(String, String)]) -> Vec<String> {
    let mut problems = Vec::new();
    if !file.starts_with("tests/") || file[6..].contains('/') {
        problems.push(format!("{file}: not a top-level integration test target"));
    }
    let stem = file.trim_start_matches("tests/").trim_end_matches(".rs");
    for (other, other_code) in others {
        if other != file && other_code.contains(stem) {
            problems.push(format!("{other}: names test target `{stem}`"));
        }
    }
    let t = tokens(code);
    for i in 0..t.len() {
        if !(t[i] == "GateRef"
            && t.get(i + 1).is_some_and(|x| x == "::")
            && t.get(i + 2).is_some_and(|x| x == "parse"))
        {
            continue;
        }
        let Some(fn_at) = t[..i].iter().rposition(|x| x == "fn") else {
            problems.push(format!("{file}: call outside a function"));
            continue;
        };
        let item_start = t[..fn_at]
            .iter()
            .rposition(|x| x == "}" || x == ";")
            .map_or(0, |p| p + 1);
        let attrs = t[item_start..fn_at].join(" ");
        if !attrs.contains("# [ test ]") {
            problems.push(format!("{file}: call outside a #[test] function"));
        }
        let in_body = t[fn_at..]
            .iter()
            .position(|x| x == "{")
            .and_then(|o| close_token(&t, fn_at + o).map(|c| (fn_at + o, c)))
            .is_some_and(|(o, c)| o < i && i < c);
        if !in_body {
            problems.push(format!(
                "{file}: call is not inside the body of its #[test] function"
            ));
        }
    }
    problems
}

/// Structural proof for the one production call site: the call is the sole
/// scrutinee of a two-arm `match` inside `validate_capabilities`; the `Err` arm
/// is exactly `Err(_)` (the error is discarded, never bound) and its body is the
/// catalog render `cli.capability_malformed`.
fn check_validate_capabilities(
    main_code: &str,
    catalog_has: &dyn Fn(&str) -> bool,
) -> Result<(), String> {
    let masked = mask_literals(main_code);
    let fn_at = masked
        .find("fn validate_capabilities")
        .ok_or("fn validate_capabilities not found")?;
    let body_open = fn_at + masked[fn_at..].find('{').ok_or("no function body")?;
    let body_close = matching_close(&masked, body_open).ok_or("unbalanced function body")?;
    let call = "logicodex::tier2::gate::GateRef::parse(req)";
    if squash(&masked).matches("GateRef").count() != 1 {
        return Err("main.rs mentions GateRef other than the single parse call".into());
    }
    let call_at = masked
        .find(call)
        .ok_or("GateRef::parse(req) call not found")?;
    if !(body_open..body_close).contains(&call_at) {
        return Err("GateRef::parse call is outside validate_capabilities".into());
    }
    let before = masked[..call_at].trim_end();
    if !before.ends_with("match") || !before[..before.len() - 5].ends_with(char::is_whitespace) {
        return Err("GateRef::parse call is not a match scrutinee".into());
    }
    let after = masked[call_at + call.len()..].trim_start();
    if !after.starts_with('{') {
        return Err("GateRef::parse scrutinee is followed by more than the match block".into());
    }
    let block_open = masked.len() - after.len();
    let arms = match_arms(main_code, &masked, block_open).ok_or("cannot parse match arms")?;
    if arms.len() != 2 {
        return Err(format!("parse match has {} arms, expected 2", arms.len()));
    }
    let ok_pattern = arms[0]
        .0
        .strip_prefix("Ok(")
        .and_then(|p| p.strip_suffix(')'));
    if !ok_pattern.is_some_and(|b| {
        !b.is_empty() && b.chars().all(|c| c.is_alphanumeric() || c == '_') && b != "_"
    }) {
        return Err(format!(
            "first arm is `{}`, expected `Ok(<binding>)`",
            arms[0].0
        ));
    }
    if arms[1].0 != "Err(_)" {
        return Err(format!("error arm is `{}`, expected `Err(_)`", arms[1].0));
    }
    let err_body = squash(&arms[1].1);
    let render = "errors.push(messages::render_pair(\"cli.capability_malformed\",";
    if !err_body.starts_with(render) || !err_body.ends_with("))") {
        return Err("Err(_) arm is not a catalog render of cli.capability_malformed".into());
    }
    if !catalog_has("cli.capability_malformed") {
        return Err("catalog key cli.capability_malformed is missing".into());
    }
    Ok(())
}

/// Message-site visibility: the `GateRef::parse` error never reaches the user.
/// Enumerates every call site in the repository, requires it to match
/// `GATE_PARSE_SITES`, and structurally proves each class.
fn check_tier2_parse_error_discarded(_file: &str) -> Result<(), String> {
    let files = repo_rust_code();
    let problems = gate_parse_inventory_problems(&files);
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    for (file, _, kind) in GATE_PARSE_SITES {
        let code = &files.iter().find(|(f, _)| f == file).unwrap().1;
        match *kind {
            "catalog_rendered_error_discarded" => {
                let catalog = read("dict/messages.json");
                check_validate_capabilities(code, &|key| catalog.contains(&format!("\"{key}\"")))?;
            }
            "test_target" => {
                let problems = test_target_problems(file, code, &files);
                if !problems.is_empty() {
                    return Err(problems.join("; "));
                }
            }
            other => return Err(format!("{file}: unknown call-site kind `{other}`")),
        }
    }
    Ok(())
}

fn check_no_external_references(file: &str) -> Result<(), String> {
    const SYMBOLS: &[&str] = &[
        "SemanticError",
        "Analyzer",
        "TypeChecker",
        "TypeCheckResult",
        "SeverityPolicy",
        "type_checker",
        "crate::semantic::",
        "semantic::SemanticError",
    ];
    let own = |f: &str| f == file;
    for (other, code) in outside_code(&|f| own(f)) {
        // The sibling M3 files and `tier2/pass.rs` (unreachable, see tier2) are the
        // only code allowed to name these symbols; `semantic_gate` is a different module.
        if is_m3(&other) {
            continue;
        }
        for symbol in SYMBOLS {
            let hit = code
                .lines()
                .any(|l| l.contains(symbol) && !l.contains("semantic_gate"));
            if hit {
                return Err(format!("{other} references `{symbol}`"));
            }
        }
    }
    Ok(())
}

fn run_check(name: &str, file: &str) -> Result<(), String> {
    match name {
        "not_compiled" => check_not_compiled(file),
        "tier2_entry_points" => check_tier2_entry_points(file),
        "tier2_parse_error_discarded" => check_tier2_parse_error_discarded(file),
        "no_external_references" => check_no_external_references(file),
        other => Err(format!("unknown evidence check `{other}`")),
    }
}

/// What an evidence check establishes about a file.
fn check_proves(check: &str) -> &'static [&'static str] {
    match check {
        "not_compiled" | "no_external_references" => &["file_unreachable"],
        "tier2_entry_points" => &["entry_set"],
        "tier2_parse_error_discarded" => &["not_user_visible"],
        _ => &[],
    }
}

/// Consistency of a file record's `file_reachable` / `user_visible` pair with its
/// evidence. Reachability of the file and visibility of its message text are
/// separate claims and each needs its own proof.
fn reachability_problems(entry: &serde_json::Value, entry_files: &BTreeSet<String>) -> Vec<String> {
    let file = entry["file"].as_str().unwrap_or("?");
    let mut problems = Vec::new();
    let (Some(reachable), Some(visible)) = (
        entry["file_reachable"].as_bool(),
        entry["user_visible"].as_bool(),
    ) else {
        return vec![format!(
            "{file}: file_reachable and user_visible must both be booleans"
        )];
    };
    if entry.get("cli_reachable").is_some() {
        problems.push(format!("{file}: obsolete `cli_reachable` field"));
    }
    if visible && !reachable {
        problems.push(format!("{file}: user_visible requires file_reachable"));
    }
    let checks: Vec<&str> = entry["evidence"]
        .as_array()
        .map(|a| a.iter().filter_map(|n| n["check"].as_str()).collect())
        .unwrap_or_default();
    let proven = |what: &str| checks.iter().any(|c| check_proves(c).contains(&what));
    let in_entry_set = entry_files.contains(file);
    if reachable != in_entry_set && proven("entry_set") {
        problems.push(format!(
            "{file}: file_reachable={reachable} contradicts the tier2 entry set"
        ));
    }
    if reachable {
        if !(proven("entry_set") && in_entry_set) {
            problems.push(format!("{file}: file_reachable needs entry-point evidence"));
        }
    } else if !(proven("file_unreachable") || (proven("entry_set") && !in_entry_set)) {
        problems.push(format!(
            "{file}: not file_reachable needs unreachability evidence"
        ));
    }
    if !visible && reachable && !proven("not_user_visible") {
        problems.push(format!(
            "{file}: reachable but not user_visible needs message-visibility evidence"
        ));
    }
    problems
}

#[test]
fn m3_class_i_files_are_proven_not_user_visible() {
    let entry_files = tier2_entry_files();
    for entry in m3_record()["files"].as_array().unwrap() {
        let file = entry["file"].as_str().unwrap();
        assert_eq!(
            entry["user_visible"], false,
            "{file}: needs a catalog migration"
        );
        let problems = reachability_problems(entry, &entry_files);
        assert!(problems.is_empty(), "{problems:?}");
        let notes = entry["evidence"].as_array().expect("evidence");
        assert!(!notes.is_empty(), "{file}: no call-graph evidence");
        for note in notes {
            assert!(
                note["note"].as_str().is_some_and(|n| !n.is_empty()),
                "{file}"
            );
            let check = note["check"].as_str().expect("check name");
            if let Err(problem) = run_check(check, file) {
                panic!("{file}: evidence `{check}` no longer holds: {problem}");
            }
        }
    }
}

#[test]
fn tier2_gate_is_file_reachable_but_not_user_visible() {
    let record = m3_record();
    let files = record["files"].as_array().unwrap();
    let flags = |name: &str| {
        let e = files.iter().find(|f| f["file"] == name).expect(name);
        (e["file_reachable"].clone(), e["user_visible"].clone())
    };
    assert_eq!(flags("src/tier2/gate.rs"), (true.into(), false.into()));
    assert_eq!(
        tier2_entry_files(),
        BTreeSet::from(["src/tier2/gate.rs".to_string()])
    );
    for other in ["src/tier2/pass.rs", "src/tier2/mod.rs"] {
        assert_eq!(flags(other), (false.into(), false.into()), "{other}");
    }
}

#[test]
fn reachability_checker_rejects_inconsistent_records() {
    let entry_files = tier2_entry_files();
    let rec = |reachable: serde_json::Value, visible: serde_json::Value, checks: &[&str]| {
        serde_json::json!({
            "file": "src/tier2/gate.rs",
            "file_reachable": reachable,
            "user_visible": visible,
            "evidence": checks.iter().map(|c| serde_json::json!({"check": c, "note": "n"})).collect::<Vec<_>>(),
        })
    };
    let gate = ["tier2_entry_points", "tier2_parse_error_discarded"];
    assert!(reachability_problems(&rec(true.into(), false.into(), &gate), &entry_files).is_empty());
    // The reported defect: gate.rs claimed unreachable although it is compiled and called.
    assert!(
        !reachability_problems(&rec(false.into(), false.into(), &gate), &entry_files).is_empty()
    );
    // Reachable but visibility unproven.
    assert!(!reachability_problems(
        &rec(true.into(), false.into(), &["tier2_entry_points"]),
        &entry_files
    )
    .is_empty());
    // Visible without reachable, missing and non-boolean fields, obsolete field.
    assert!(
        !reachability_problems(&rec(false.into(), true.into(), &gate), &entry_files).is_empty()
    );
    assert!(!reachability_problems(
        &rec(true.into(), serde_json::Value::Null, &gate),
        &entry_files
    )
    .is_empty());
    let mut old = rec(true.into(), false.into(), &gate);
    old["cli_reachable"] = false.into();
    assert!(!reachability_problems(&old, &entry_files).is_empty());
    // No evidence at all.
    assert!(!reachability_problems(&rec(false.into(), false.into(), &[]), &entry_files).is_empty());
}

const GOOD_MAIN: &str = r#"
fn validate_capabilities(program: &Program) -> Result<()> {
    let mut errors: Vec<String> = Vec::new();
    for stmt in &program.statements {
        match logicodex::tier2::gate::GateRef::parse(req) {
            Ok(g) => {
                eprintln!("{}", messages::render_pair("cli.capability_not_standard", &[]));
            }
            Err(_) => errors.push(messages::render_pair(
                "cli.capability_malformed",
                &[("service", name.to_string())],
            )),
        }
    }
    Ok(())
}
"#;

fn main_problem(src: &str) -> Result<(), String> {
    check_validate_capabilities(&strip_comments(src), &|k| k == "cli.capability_malformed")
}

#[test]
fn gate_parse_call_sites_are_enumerated_and_structurally_proven() {
    let files = repo_rust_code();
    let problems = gate_parse_inventory_problems(&files);
    assert!(problems.is_empty(), "{problems:?}");
    for (file, count, kind) in GATE_PARSE_SITES {
        let code = &files.iter().find(|(f, _)| f == file).unwrap().1;
        assert_eq!(gate_parse_uses(code).0, *count, "{file} ({kind})");
    }
    assert_eq!(GATE_PARSE_SITES.iter().map(|(_, n, _)| n).sum::<usize>(), 5);
    assert_eq!(
        check_tier2_parse_error_discarded("src/tier2/gate.rs"),
        Ok(())
    );
}

#[test]
fn gate_parse_checkers_reject_aliases_extra_sites_and_unrelated_err_windows() {
    assert_eq!(main_problem(GOOD_MAIN), Ok(()));
    let bad = |from: &str, to: &str| main_problem(&GOOD_MAIN.replace(from, to));
    // Error bound and rendered: the library error text would reach the user.
    assert!(bad(
        "Err(_) => errors.push(",
        "Err(e) => errors.push(format!(\"{e}\"), //"
    )
    .is_err());
    assert!(bad("Err(_) =>", "Err(e) =>").is_err());
    // Error arm not the catalog render.
    assert!(bad("\"cli.capability_malformed\"", "\"cli.other\"").is_err());
    assert!(bad("Err(_) => errors.push(", "Err(_) => eprintln!(").is_err());
    // Extra or wildcard arm.
    assert!(bad("Err(_) =>", "_ => ()\n            , Err(_) =>").is_err());
    // Propagated with `?` instead of matched.
    assert!(bad(
        "match logicodex::tier2::gate::GateRef::parse(req) {",
        "let _ = logicodex::tier2::gate::GateRef::parse(req)?; match x {"
    )
    .is_err());
    // Aliased call: no longer the exact scrutinee.
    assert!(bad(
        "logicodex::tier2::gate::GateRef::parse(req)",
        "G::parse(req)"
    )
    .is_err());
    // A nearby, unrelated `Err(_)` must not satisfy the check (the old window test did).
    let window = GOOD_MAIN.replace(
        "Err(_) => errors.push(",
        "Err(e) => errors.push(format!(\"{e}\")),\n            _ => (),\n        }\n        match other() {\n            Err(_) => errors.push(",
    );
    assert!(main_problem(&window).is_err());
    // A second mention of GateRef.
    assert!(bad("let mut errors", "let _t: GateRef; let mut errors").is_err());
    // Missing catalog key.
    assert!(check_validate_capabilities(&strip_comments(GOOD_MAIN), &|_| false).is_err());
    // Call outside validate_capabilities.
    assert!(main_problem(&GOOD_MAIN.replace("fn validate_capabilities", "fn other")).is_err());

    // Inventory: aliases, additional call sites and error mentions.
    let file = |name: &str, code: &str| (name.to_string(), strip_comments(code));
    let base = || {
        vec![
            file("src/driver.rs", "GateRef::parse(req)"),
            file(
                "tests/capability_fabric.rs",
                "GateRef::parse(a);GateRef::parse(b);GateRef::parse(c);GateRef::parse(d);",
            ),
        ]
    };
    assert!(gate_parse_inventory_problems(&base()).is_empty());
    for (name, code) in [
        (
            "src/other.rs",
            "use logicodex::tier2::gate::GateRef as G; G::parse(x);",
        ),
        ("src/other.rs", "GateRef::parse(x)"),
        ("src/other.rs", "GateRef :: parse(x)"),
        ("src/other.rs", "<GateRef>::parse(x)"),
        ("src/other.rs", "let g = x.parse::<GateRef>();"),
        (
            "src/other.rs",
            "use logicodex::tier2::gate::GateRef::{parse};",
        ),
        ("src/other.rs", "use logicodex::tier2 as t;"),
        ("src/other.rs", "use logicodex::tier2::gate::*;"),
        ("src/other.rs", "type G = GateRef;"),
        ("src/other.rs", "fn f(e: GateParseError) {}"),
        // Type and qualified aliases, indirect references, `?` propagation.
        (
            "src/other.rs",
            "type G = logicodex::tier2::gate::GateRef; G::parse(x)",
        ),
        ("src/other.rs", "pub type G = Option<GateRef>;"),
        ("src/other.rs", "use logicodex::tier2::gate::GateRef as G;"),
        ("src/other.rs", "let f = <GateRef as Tr>::parse(x);"),
        ("src/other.rs", "let f = <GateRef>::parse(x);"),
        ("src/other.rs", "let v = xs.iter().map(GateRef::parse);"),
        ("src/other.rs", "let f: fn(&str) -> _ = GateRef::parse;"),
        ("src/other.rs", "let g = GateRef::parse(x)?;"),
        (
            "src/other.rs",
            "let g = GateRef\n    ::\n    parse\n    (x)\n    ?;",
        ),
        ("src/other.rs", "impl std::str::FromStr for GateRef { }"),
        (
            "src/other.rs",
            "impl GateRef { fn p(s: &str) { Self::parse(s); } }",
        ),
        ("src/other.rs", "use logicodex::tier2::gate::GateRef::*;"),
        ("src/tier2/pass.rs", "Self::parse(x)"),
    ] {
        let mut files = base();
        files.push(file(name, code));
        assert!(!gate_parse_inventory_problems(&files).is_empty(), "{code}");
    }
    // Strings and comments never count as call sites or hide them.
    let mut quiet = base();
    quiet.push(file(
        "src/other.rs",
        "// GateRef::parse(x)\nlet s = \"GateRef::parse(x)\"; let r = r#\"GateRef as G\"#;",
    ));
    assert!(gate_parse_inventory_problems(&quiet).is_empty());
    // Type uses and gate.rs's own Debug/Display impls are fine; a hidden `?` is not.
    let mut used = base();
    used.push(file(
        "src/tier2/gate.rs",
        "impl fmt::Display for GateRef { fn fmt() {} } impl GateRef { fn new() {} }",
    ));
    used.push(file(
        "src/net/x.rs",
        "struct S { g: Vec<GateRef> } use super::gate::{GateRef, GateType};",
    ));
    assert!(gate_parse_inventory_problems(&used).is_empty());
    let mut more = base();
    more[0] = file("src/driver.rs", "GateRef::parse(a); GateRef::parse(b);");
    assert!(!gate_parse_inventory_problems(&more).is_empty());
    let mut fewer = base();
    fewer.pop();
    assert!(!gate_parse_inventory_problems(&fewer).is_empty());

    // Test-target proof: call outside `#[test]`, nested path, or included elsewhere.
    let t = |f: &str, code: &str| test_target_problems(f, code, &[]);
    assert!(t("tests/x.rs", "#[test]\nfn a() { GateRef::parse(s); }").is_empty());
    assert!(!t("tests/x.rs", "fn helper() { GateRef::parse(s); }").is_empty());
    assert!(!t("tests/sub/x.rs", "#[test]\nfn a() { GateRef::parse(s); }").is_empty());
    assert!(!t("src/x.rs", "#[test]\nfn a() { GateRef::parse(s); }").is_empty());
    let others = [file("src/main.rs", "mod x;")];
    assert!(!test_target_problems("tests/x.rs", "#[test]\nfn a() {}", &others).is_empty());
}

#[test]
fn evidence_checks_fail_closed() {
    assert!(run_check("no_such_check", "src/net/mod.rs").is_err());
    let refs = path_refs("a tier2::gate::x(); b tier2::pass::y", "tier2::");
    assert_eq!(
        refs,
        BTreeSet::from(["tier2::gate::x".to_string(), "tier2::pass::y".to_string()])
    );
}

// ---------------------------------------------------------------------------
// 3. Catalog key and placeholder equality
// ---------------------------------------------------------------------------

fn placeholder_set(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let close = after.find('}').expect("unterminated placeholder");
        found.insert(after[..close].to_string());
        rest = &after[close + 1..];
    }
    found
}

/// Problems between canonical entries (`en`, `params`) and the Malay templates.
fn catalog_problems(
    canonical: &serde_json::Map<String, serde_json::Value>,
    ms: &serde_json::Map<String, serde_json::Value>,
) -> Vec<String> {
    let mut problems = Vec::new();
    let en_keys: BTreeSet<&String> = canonical.keys().collect();
    let ms_keys: BTreeSet<&String> = ms.keys().collect();
    for key in en_keys.difference(&ms_keys) {
        problems.push(format!("{key}: no Malay template"));
    }
    for key in ms_keys.difference(&en_keys) {
        problems.push(format!("{key}: Malay template without canonical key"));
    }
    for (key, entry) in canonical {
        let Some(en) = entry["en"].as_str() else {
            problems.push(format!("{key}: no English template"));
            continue;
        };
        let params: BTreeSet<String> = entry["params"]
            .as_array()
            .map(|p| {
                p.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        if placeholder_set(en) != params {
            problems.push(format!("{key}: params differ from English placeholders"));
        }
        if let Some(text) = ms.get(key).and_then(|v| v.as_str()) {
            if placeholder_set(text) != params {
                problems.push(format!("{key}: Malay placeholders differ"));
            }
            if text == en {
                problems.push(format!("{key}: Malay template equals English"));
            }
        }
    }
    problems
}

#[test]
fn catalog_keys_and_placeholders_are_equal_in_both_languages() {
    let canonical = json("dict/messages.json");
    let ms = json("dict/lang/ms.json");
    let problems = catalog_problems(
        canonical["messages"].as_object().unwrap(),
        ms["messages"].as_object().unwrap(),
    );
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    assert!(!canonical["messages"].as_object().unwrap().is_empty());
}

#[test]
fn catalog_checker_fails_closed() {
    let en = serde_json::json!({
        "a": {"en": "one {x}", "params": ["x"]},
        "b": {"en": "two", "params": []}
    });
    let en = en.as_object().unwrap();
    let ok = serde_json::json!({"a": "satu {x}", "b": "dua"});
    assert!(catalog_problems(en, ok.as_object().unwrap()).is_empty());
    let missing = serde_json::json!({"a": "satu {x}"});
    assert!(catalog_problems(en, missing.as_object().unwrap())
        .join("|")
        .contains("b: no Malay template"));
    let extra = serde_json::json!({"a": "satu {x}", "b": "dua", "c": "tiga"});
    assert!(catalog_problems(en, extra.as_object().unwrap())
        .join("|")
        .contains("c: Malay template without canonical key"));
    let drift = serde_json::json!({"a": "satu {y}", "b": "dua"});
    assert!(catalog_problems(en, drift.as_object().unwrap())
        .join("|")
        .contains("a: Malay placeholders differ"));
    let copy = serde_json::json!({"a": "satu {x}", "b": "two"});
    assert!(catalog_problems(en, copy.as_object().unwrap())
        .join("|")
        .contains("b: Malay template equals English"));
}

// ---------------------------------------------------------------------------
// 4. Diagnostic and CLI output sites
// ---------------------------------------------------------------------------

#[test]
fn m3_files_build_no_diagnostics_or_catalog_messages() {
    let mut offenders = Vec::new();
    for file in m3_files() {
        let code = strip_comments(&production_code(&file));
        for (index, line) in code.lines().enumerate() {
            for symbol in DIAGNOSTIC_SYMBOLS {
                if line.contains(symbol) {
                    offenders.push(format!("{file}:{}: {symbol}", index + 1));
                }
            }
        }
    }
    // A site that builds a diagnostic must instead be classified U/R with a catalog
    // key; none exists because every M3 file is class I (see the evidence test).
    assert!(offenders.is_empty(), "{}", offenders.join("\n"));
}

#[test]
fn every_m3_output_site_is_classified() {
    let listed = listed_sites(&m3_record());
    let mut missing = Vec::new();
    for file in m3_files() {
        let code = strip_comments(&production_code(&file));
        for (index, line) in code.lines().enumerate() {
            let number = index + 1;
            let output = OUTPUT_MARKERS.iter().any(|m| line.contains(m));
            if output && !listed.get(&file).is_some_and(|l| l.contains(&number)) {
                missing.push(format!("{file}:{number}: {}", line.trim()));
            }
        }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

#[test]
fn no_source_file_initialises_diagnostic_message_fields_with_prose() {
    let mut offenders = Vec::new();
    for file in rust_files_in("src") {
        let code = strip_comments(&production_code(&file));
        for (index, line) in code.lines().enumerate() {
            for field in ["message_ms:", "message_en:"] {
                if let Some(at) = line.find(field) {
                    let value = line[at + field.len()..].trim_start();
                    if value.starts_with('"') || value.starts_with("format!") {
                        offenders.push(format!("{file}:{}: {}", index + 1, line.trim()));
                    }
                }
            }
        }
    }
    assert!(offenders.is_empty(), "{}", offenders.join("\n"));
}

// ---------------------------------------------------------------------------
// 5. Review state
// ---------------------------------------------------------------------------

#[test]
fn malay_review_is_complete_and_empty() {
    let review = json("dict/lang/ms.review.json");
    assert_eq!(review["language"], "ms");
    assert_eq!(review["status"], "REVIEWED");
    assert_eq!(review["pending"], serde_json::json!([]));
    let record = read("docs/governance/reviews/malay-review-w19-1.md");
    assert!(record.contains("W-19-1"));
}

// ---------------------------------------------------------------------------
// 6. Source-language enforcement
// ---------------------------------------------------------------------------

fn allowlist() -> BTreeSet<(String, String)> {
    read("tests/fixtures/nr3_allowlist.txt")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let (path, word) = l.split_once(':').unwrap_or_else(|| panic!("bad entry {l}"));
            (path.to_string(), word.to_lowercase())
        })
        .collect()
}

/// `(file, line, word)` for Malay words in literals (all of `src/`, lexer alias
/// rows excepted) and in every comment form (M3 files).
fn language_hits(list: &BTreeSet<String>) -> BTreeSet<(String, usize, String)> {
    let mut hits = BTreeSet::new();
    let m3 = m3_files();
    for file in rust_files_in("src") {
        language_hits_in(
            &file,
            &production_code(&file),
            list,
            m3.contains(&file),
            &mut hits,
        );
    }
    hits
}

fn language_hits_in(
    file: &str,
    raw: &str,
    list: &BTreeSet<String>,
    scan_comments: bool,
    hits: &mut BTreeSet<(String, usize, String)>,
) {
    let stripped = strip_comments(raw);
    for (line, text) in string_literals(&stripped) {
        let source = stripped.lines().nth(line - 1).unwrap_or("");
        if file == "src/lexer/lexicon.rs" && is_alias_table_row(source) {
            continue;
        }
        for word in malay_hits(&text, list) {
            hits.insert((file.to_string(), line, word));
        }
    }
    if scan_comments {
        for (line, text) in comments(raw) {
            for word in malay_hits(&text, list) {
                hits.insert((file.to_string(), line, word));
            }
        }
    }
}

#[test]
fn no_malay_in_src_literals_or_m3_comments_beyond_the_allow_list() {
    let list = malay_words();
    assert!(list.len() > 60);
    let allowed = allowlist();
    let hits = language_hits(&list);
    let offenders: Vec<String> = hits
        .iter()
        .filter(|(file, _, word)| !allowed.contains(&(file.clone(), word.clone())))
        .map(|(file, line, word)| format!("{file}:{line}: `{word}`"))
        .collect();
    assert!(
        offenders.is_empty(),
        "Malay in source:\n{}",
        offenders.join("\n")
    );
    let used: BTreeSet<(String, String)> = hits
        .iter()
        .map(|(f, _, w)| (f.clone(), w.clone()))
        .collect();
    let stale: Vec<String> = allowed
        .difference(&used)
        .map(|(f, w)| format!("{f}:{w}"))
        .collect();
    assert!(
        stale.is_empty(),
        "stale allow-list entries:\n{}",
        stale.join("\n")
    );
}

#[test]
fn allow_list_never_names_message_prose_files_or_missing_files() {
    for (file, _) in allowlist() {
        assert!(root().join(&file).is_file(), "{file}: no such file");
        assert!(
            file != "src/messages.rs" && file != "src/semantic_gate.rs",
            "{file}: catalog code takes no allow-list entries"
        );
    }
}

#[test]
fn language_checker_detects_malay_and_ignores_english() {
    let list = BTreeSet::from(["ralat".to_string(), "tidak".to_string()]);
    assert_eq!(malay_hits("A Ralat occurred", &list), vec!["ralat"]);
    assert!(malay_hits("plain English text", &list).is_empty());
    assert!(is_alias_table_row("(\"x\", TokenKind::Let),"));
    assert!(!is_alias_table_row("let x = \"y\";"));
}

#[test]
fn lexer_handles_every_comment_and_string_form() {
    let src = r####"
// line
/// doc
//! inner doc
/* block /* nested */ still */
/** doc block */
/*! inner block */
let a = "normal \" quote // not a comment";
let b = r#"raw "quoted" // not a comment"#;
let c = b"byte /* not */";
let d = br##"raw "# byte"##;
let e = c"cstr";
let f = '"';
let g = '\'';
fn h<'a>(x: &'a str) {}
let after = 1; // tail
"####;
    let literals: Vec<String> = string_literals(src).into_iter().map(|(_, t)| t).collect();
    assert_eq!(
        literals,
        vec![
            "normal \" quote // not a comment",
            "raw \"quoted\" // not a comment",
            "byte /* not */",
            "raw \"# byte",
            "cstr",
        ]
    );
    let all = comments(src);
    let texts: Vec<&str> = all.iter().map(|(_, t)| t.as_str()).collect();
    assert_eq!(texts[0], "// line");
    assert_eq!(texts[1], "/// doc");
    assert_eq!(texts[2], "//! inner doc");
    assert!(texts.contains(&"/* block /* nested */ still */"));
    assert!(texts.contains(&"/** doc block */"));
    assert!(texts.contains(&"/*! inner block */"));
    assert_eq!(texts.last(), Some(&"// tail"));
    assert_eq!(all.len(), 7);
    // Lossless, and comment blanking keeps line structure and every literal.
    assert_eq!(
        lex(src)
            .expect("valid scanner input")
            .iter()
            .map(|t| t.raw.as_str())
            .collect::<String>(),
        src
    );
    let stripped = strip_comments(src);
    assert_eq!(stripped.lines().count(), src.lines().count());
    assert!(!stripped.contains("nested") && !stripped.contains("inner doc"));
    assert!(stripped.contains("let after = 1;"));
    assert_eq!(string_literals(&stripped).len(), 5);
    assert!(mask_literals(&stripped).contains("fn h<'a>(x: &'a str) {}"));
}

#[test]
fn language_scan_sees_malay_in_every_comment_form() {
    let list = BTreeSet::from(["ralat".to_string()]);
    for (src, line) in [
        ("// ralat\n", 1),
        ("/// ralat\n", 1),
        ("//! ralat\n", 1),
        ("let x = 1;\n/* ralat */\n", 2),
        ("/*\n * ralat\n */\n", 2),
        ("/** ralat */\n", 1),
        ("/* a /* nested ralat */ b */\n", 1),
    ] {
        let mut hits = BTreeSet::new();
        language_hits_in("src/x.rs", src, &list, true, &mut hits);
        assert_eq!(
            hits,
            BTreeSet::from([("src/x.rs".to_string(), line, "ralat".to_string())]),
            "{src}"
        );
    }
    // Literal forms, including ones the old scanner mishandled.
    for src in [
        "let a = \"ralat\";",
        "let a = r#\"say \"ralat\" now\"#;",
        "let a = b\"ralat\";",
        "let a = br#\"ralat\"#;",
        "let a = 'x'; let b = \"ralat\";",
    ] {
        let mut hits = BTreeSet::new();
        language_hits_in("src/x.rs", src, &list, false, &mut hits);
        assert_eq!(hits.len(), 1, "{src}");
    }
    // Comments are scanned only for M3 files; a `//` inside a string is a literal hit.
    let mut hits = BTreeSet::new();
    language_hits_in("src/x.rs", "// ralat\n", &list, false, &mut hits);
    assert!(hits.is_empty());
    language_hits_in("src/x.rs", "let u = \"http://ok\";", &list, true, &mut hits);
    assert!(hits.is_empty());
}

#[test]
fn language_scan_decodes_escaped_literal_bodies() {
    let list = BTreeSet::from(["ralat".to_string()]);
    for source in [
        r#"let x = "\x72\x61\x6c\x61\x74";"#,
        r#"let x = "\u{72}\u{61}\u{6c}\u{61}\u{74}";"#,
        "let x = \"ral\\\n    at\";",
    ] {
        let mut hits = BTreeSet::new();
        language_hits_in("src/x.rs", source, &list, false, &mut hits);
        assert_eq!(hits.len(), 1, "{source}");
    }
}

#[test]
fn scanner_rejects_or_handles_every_cited_literal_and_spacing_form() {
    let source = r####"
/* outer /* nested */ comment */
let normal = "ralat";
let raw = r#"ralat"#;
let byte = b"ralat";
let raw_byte = br##"ralat"##;
let c_string = c"ralat";
let raw_c = cr###"ralat"###;
let one = 'x';
let escaped = '\'';
let byte_char = b'x';
println ! (
    "Ready",
);
write /* ignored */ !
(
    "Written",
);
#[error (
    "Invalid",
)]
"####;
    let literals: Vec<String> = string_literals(source)
        .into_iter()
        .map(|(_, text)| text)
        .collect();
    assert_eq!(literals.len(), 9);
    assert!(literals
        .iter()
        .all(|text| text == "ralat" || text == "Ready" || text == "Written" || text == "Invalid"));
    assert_eq!(
        lex(source)
            .expect("valid scanner input")
            .iter()
            .map(|t| t.raw.as_str())
            .collect::<String>(),
        source
    );
}

#[test]
fn production_removal_is_literal_aware_and_fail_closed() {
    let source = r####"
#[cfg(test)]
mod tests {
    const HIDDEN: &str = r#"not production #[cfg(test)]"#;
    /* nested /* cfg(test) */ text */
}
#[ cfg (
    test
) ]
fn hidden() {
    let x = cr#"also hidden"#;
}
fn production() { let x = "kept"; }
"####;
    let code = production_code_source(source);
    assert_eq!(code.lines().count(), source.lines().count());
    assert!(code.contains("fn production"));
    assert!(!code.contains("HIDDEN"));
    assert!(!code.contains("fn hidden"));
    assert!(code.contains("kept"));
    let malformed = "#[cfg(test)] fn not_removed( { let x = r#\"cfg\"#;";
    assert!(production_code_source(malformed).contains("not_removed"));
}

#[test]
fn production_removal_preserves_line_numbers_after_cfg_test_items() {
    let source = "#[cfg(test)]\nmod tests { const HIDDEN: &str = \"hidden\"; }\nfn production() { let message = \"kept\"; }\n";
    let code = production_code_source(source);
    assert_eq!(code.lines().count(), source.lines().count());
    assert_eq!(string_literals(&code), vec![(3, "kept".to_string())]);
}

#[test]
fn output_checker_accepts_token_like_whitespace_and_rejects_unknown_forms() {
    let spaced = "println ! (\"Ready\"); write ! (f, \"Written\"); #[error (\"Invalid\")]";
    assert_eq!(site_lines(spaced), BTreeSet::from([1usize]));
    let valid_imports = tier2_dependency_modules(
        "src/tier2/gate.rs",
        "mod net; use crate :: tier2 :: { pass as p }; self :: pass(); p :: run();",
        &BTreeSet::from([
            "src/tier2/gate.rs".to_string(),
            "src/tier2/net.rs".to_string(),
            "src/tier2/pass.rs".to_string(),
        ]),
    );
    assert!(valid_imports.is_ok());
    assert!(tier2_dependency_modules(
        "src/tier2/gate.rs",
        "mod ???;",
        &BTreeSet::from(["src/tier2/gate.rs".to_string()]),
    )
    .is_err());
    assert!(site_lines("write /* comment */ ! (\"Written\");").contains(&1));
    assert!(tier2_dependency_modules(
        "src/tier2/gate.rs",
        "use crate :: tier2 :: { pass as p, missing }; p :: run();",
        &BTreeSet::from([
            "src/tier2/gate.rs".to_string(),
            "src/tier2/pass.rs".to_string(),
        ]),
    )
    .is_err());
}

#[test]
fn scanner_rejects_every_unterminated_string_form_fail_closed() {
    for source in [
        "let x = \"",
        "let x = r#\"",
        "let x = b\"",
        "let x = br##\"",
        "let x = c\"",
        "let x = cr###\"",
    ] {
        assert!(
            lex(source).is_err(),
            "accepted malformed string: {source:?}"
        );
        let rejected = std::panic::catch_unwind(|| production_code_source(source));
        assert!(
            rejected.is_err(),
            "scanner helper did not fail closed: {source:?}"
        );
    }
}

#[test]
fn scanner_rejects_invalid_escapes_in_normal_byte_and_c_strings() {
    for source in [
        r#"let x = "\q";"#,
        r#"let x = b"\q";"#,
        r#"let x = c"\q";"#,
        "let x = \"\\",
        "let x = b\"\\",
        "let x = c\"\\",
        r#"let x = "\x";"#,
        r#"let x = b"\x0";"#,
        r#"let x = c"\u{110000}";"#,
        r#"let x = b"\u{41}";"#,
        r#"let x = c"\0";"#,
        r#"let x = c"\x00";"#,
        r#"let x = b"é";"#,
        r#"let x = br"é";"#,
    ] {
        assert!(
            lex(source).is_err(),
            "accepted malformed string: {source:?}"
        );
        let rejected = std::panic::catch_unwind(|| production_code_source(source));
        assert!(
            rejected.is_err(),
            "scanner helper did not fail closed: {source:?}"
        );
    }
}

#[test]
fn scanner_rejects_direct_nul_in_c_string_forms() {
    for source in ["let x = c\"a\0b\";", "let x = cr#\"a\0b\"#;"] {
        assert!(lex(source).is_err(), "accepted direct NUL: {source:?}");
        let rejected = std::panic::catch_unwind(|| production_code_source(source));
        assert!(
            rejected.is_err(),
            "scanner helper accepted direct NUL: {source:?}"
        );
    }
}

#[test]
fn scanner_rejects_non_ascii_x_and_invalid_unicode_character_escapes_fail_closed() {
    for source in [
        r#"let x = "\xFF";"#,
        r#"let x = '\xFF';"#,
        r#"let x = '\u{110000}';"#,
        r#"let x = '\u{D800}';"#,
        r#"let x = '\u{1234567}';"#,
    ] {
        assert!(lex(source).is_err(), "accepted invalid escape: {source:?}");
        let rejected = std::panic::catch_unwind(|| production_code_source(source));
        assert!(
            rejected.is_err(),
            "scanner helper did not fail closed: {source:?}"
        );
    }
    for source in [
        r#"let x = b"\xFF";"#,
        r#"let x = c"\xFF";"#,
        r#"let x = b'\xFF';"#,
        r#"let x = "\x7F";"#,
        r#"let x = '\x7F';"#,
    ] {
        assert!(lex(source).is_ok(), "rejected valid escape: {source:?}");
    }
}

#[test]
fn scanner_rejects_malformed_character_forms_but_preserves_lifetimes_and_labels() {
    for source in [
        "let x = '",
        "let x = '\\\\",
        "let x = '\\q';",
        "let x = 'ab';",
        "let x = b'",
        "let x = b'\\\\",
        "let x = b'\\q';",
        "let x = b'ab';",
    ] {
        assert!(lex(source).is_err(), "accepted malformed char: {source:?}");
        let rejected = std::panic::catch_unwind(|| production_code_source(source));
        assert!(
            rejected.is_err(),
            "scanner helper did not fail closed: {source:?}"
        );
    }

    for source in [
        "fn f<'a>(x: &'a str) {}",
        "'label: loop { break 'label; }",
        r#"let one = 'x'; let escaped = '\''; let byte = b'x';"#,
    ] {
        assert!(
            lex(source).is_ok(),
            "rejected valid char/lifetime: {source:?}"
        );
    }
}

fn nr3_tree(case: &str, files: &[(&str, &str)]) -> Result<Vec<String>, String> {
    let dir = std::env::temp_dir().join(format!(
        "ldx_nr3_testonly_{case}_{}_{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let src = dir.join("src");
    for (rel, text) in files {
        let path = src.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let found = nr3_scan::test_only_files(&src).map(|set| {
        let mut rels: Vec<String> = set
            .iter()
            .map(|p| {
                p.strip_prefix(&src)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        rels.sort();
        rels
    });
    std::fs::remove_dir_all(&dir).unwrap();
    found
}

#[test]
fn cfg_test_file_modules_are_test_only_files() {
    let child = |decl: &str| nr3_tree("decl", &[("a.rs", decl), ("a/t.rs", "")]).unwrap();
    for decl in [
        "#[cfg(test)]\nmod t;",
        "#[cfg(test)]\npub(crate) mod t;",
        "#[ cfg ( test ) ]\n  pub mod t ;",
        "#[cfg(test)]\n#[allow(dead_code)]\nmod t;",
    ] {
        assert_eq!(child(decl), ["a/t.rs"], "{decl}");
    }
    for decl in [
        "#[cfg(not(test))]\nmod t;",
        "#[cfg(all(test, unix))]\nmod t;",
        "#[cfg(any(test, unix))]\nmod t;",
        "mod t;",
        "#[cfg(test)]\nfn f() {}\nmod t;",
        "#[cfg(test)]\nmod t { fn f() {} }",
        "// #[cfg(test)]\nmod t;",
    ] {
        assert!(child(decl).is_empty(), "{decl}");
    }
}

#[test]
fn test_only_files_follow_layouts_and_descendants() {
    let decl = "#[cfg(test)]\nmod t;";
    let nested = nr3_tree(
        "nested",
        &[("a.rs", decl), ("a/t.rs", "mod u;"), ("a/t/u.rs", "")],
    );
    assert_eq!(nested.unwrap(), ["a/t.rs", "a/t/u.rs"]);
    let modrs = nr3_tree("modrs", &[("a.rs", decl), ("a/t/mod.rs", "")]);
    assert_eq!(modrs.unwrap(), ["a/t/mod.rs"]);
    let dir_parent = nr3_tree("dirparent", &[("a/mod.rs", decl), ("a/t.rs", "")]);
    assert_eq!(dir_parent.unwrap(), ["a/t.rs"]);
    let root = nr3_tree("root", &[("lib.rs", decl), ("t.rs", "")]);
    assert_eq!(root.unwrap(), ["t.rs"]);
    let plain = nr3_tree("plain", &[("a.rs", "mod u;"), ("a/u.rs", "")]);
    assert!(plain.unwrap().is_empty());
}

#[test]
fn path_attribute_on_cfg_test_file_module_is_an_extraction_error() {
    for decl in [
        "#[cfg(test)]\n#[path = \"x.rs\"]\nmod t;",
        "#[path = \"x.rs\"]\n#[cfg(test)]\nmod t;",
    ] {
        let err = nr3_tree("path", &[("a.rs", decl), ("a/t.rs", "")]).unwrap_err();
        assert!(err.contains("#[path]"), "{err}");
    }
}

#[test]
fn live_test_only_files_are_exactly_the_lexer_tests() {
    assert!(nr3_scan::is_test_only_file("src/lexer/tests.rs"));
    assert!(!nr3_scan::is_test_only_file("src/lexer.rs"));
    assert!(production_code("src/lexer/tests.rs").is_empty());
}
