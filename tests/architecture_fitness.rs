//! MOD-01 dependency-edge ratchet. Lexical, bounded, fail-closed extraction of
//! the top-level module dependency graph; production edges and inline-test
//! edges are kept apart. Ordinary verification rejects new edges, unexplained
//! removals and cycle growth. `update` mode (ignored test, env driven) may only
//! accept justified removals.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

type Edges = BTreeMap<String, BTreeSet<String>>;

const ROOT_REEXPORTS: [&str; 7] = [
    "HashMap", "HashSet", "String", "Vec", "Box", "format", "ToString",
];
const EXCLUDED_MODULES: [&str; 1] = ["net"];

#[derive(Debug, Default, PartialEq, Eq)]
struct Extracted {
    production: Edges,
    test: Edges,
    macro_limited: BTreeSet<String>,
}

fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Replace comments, string and char literals by spaces (newlines kept).
fn mask(src: &str) -> Result<String, String> {
    let b = src.as_bytes();
    let mut out = b.to_vec();
    let blank = |out: &mut Vec<u8>, from: usize, to: usize| {
        for byte in &mut out[from..to] {
            if *byte != b'\n' {
                *byte = b' ';
            }
        }
    };
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'/' if b.get(i + 1) == Some(&b'/') => {
                let end = src[i..].find('\n').map_or(b.len(), |n| i + n);
                blank(&mut out, i, end);
                i = end;
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                let (mut depth, mut j) = (1, i + 2);
                while depth > 0 {
                    if j + 1 >= b.len() {
                        return Err("unterminated block comment".into());
                    }
                    if b[j] == b'/' && b[j + 1] == b'*' {
                        depth += 1;
                        j += 2;
                    } else if b[j] == b'*' && b[j + 1] == b'/' {
                        depth -= 1;
                        j += 2;
                    } else {
                        j += 1;
                    }
                }
                blank(&mut out, i, j);
                i = j;
            }
            b'r' | b'b' if raw_string_start(b, i).is_some() => {
                let (hashes, body) = raw_string_start(b, i).unwrap();
                let mut close = vec![b'"'];
                close.extend(std::iter::repeat(b'#').take(hashes));
                let end = src[body..]
                    .find(std::str::from_utf8(&close).unwrap())
                    .ok_or("unterminated raw string")?;
                let stop = body + end + close.len();
                blank(&mut out, i, stop);
                i = stop;
            }
            b'"' => {
                let mut j = i + 1;
                while j < b.len() && b[j] != b'"' {
                    j += if b[j] == b'\\' { 2 } else { 1 };
                }
                if j >= b.len() {
                    return Err("unterminated string".into());
                }
                blank(&mut out, i, j + 1);
                i = j + 1;
            }
            b'\'' => {
                let literal_end = if b.get(i + 1) == Some(&b'\\') {
                    src[i + 2..].find('\'').map(|n| i + 2 + n)
                } else {
                    let ch = src[i + 1..].chars().next();
                    ch.and_then(|c| {
                        let close = i + 1 + c.len_utf8();
                        (b.get(close) == Some(&b'\'')).then_some(close)
                    })
                };
                match literal_end {
                    Some(end) => {
                        blank(&mut out, i, end + 1);
                        i = end + 1;
                    }
                    None => i += 1,
                }
            }
            _ => i += 1,
        }
    }
    String::from_utf8(out).map_err(|e| e.to_string())
}

/// `r"`, `r#"`, `br"` ... returns (hash count, index of first body byte).
fn raw_string_start(b: &[u8], i: usize) -> Option<(usize, usize)> {
    if i > 0 && is_ident(b[i - 1]) {
        return None;
    }
    let mut j = i;
    if b[j] == b'b' {
        j += 1;
    }
    if b.get(j) != Some(&b'r') {
        return None;
    }
    j += 1;
    let mut hashes = 0;
    while b.get(j) == Some(&b'#') {
        hashes += 1;
        j += 1;
    }
    (b.get(j) == Some(&b'"')).then_some((hashes, j + 1))
}

/// Byte ranges covered by `#[cfg(test)]`-style items (attribute through item end).
fn test_regions(masked: &str) -> Result<Vec<(usize, usize)>, String> {
    let b = masked.as_bytes();
    let mut regions = Vec::new();
    let mut from = 0;
    while let Some(n) = masked[from..].find("#[cfg(") {
        let start = from + n;
        let close = masked[start..]
            .find("]")
            .map(|n| start + n)
            .ok_or("unterminated cfg attribute")?;
        from = close;
        let attr = &masked[start..=close];
        let words: BTreeSet<&str> = attr
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .collect();
        if !words.contains("test") || words.contains("not") {
            continue;
        }
        let mut j = close + 1;
        while j < b.len() && b[j] != b'{' && b[j] != b';' {
            j += 1;
        }
        if j >= b.len() {
            return Err("cfg(test) item without body".into());
        }
        if b[j] == b'{' {
            let mut depth = 0;
            while j < b.len() {
                match b[j] {
                    b'{' => depth += 1,
                    b'}' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
            if depth != 0 {
                return Err("unbalanced braces in cfg(test) item".into());
            }
        }
        regions.push((start, j + 1));
        from = j + 1;
    }
    Ok(regions)
}

struct Scan<'a> {
    modules: &'a BTreeSet<String>,
    found: Vec<(usize, String)>,
    macro_limited: BTreeSet<String>,
}

impl Scan<'_> {
    fn target(&mut self, at: usize, name: &str, macro_call: bool) -> Result<(), String> {
        if self.modules.contains(name) {
            self.found.push((at, name.to_string()));
        } else if EXCLUDED_MODULES.contains(&name) || name == "self" || name == "super" {
        } else if macro_call {
            self.macro_limited.insert(name.to_string());
        } else if !ROOT_REEXPORTS.contains(&name) {
            return Err(format!("unresolved crate-root reference `{name}`"));
        }
        Ok(())
    }

    /// Parse the path tail after `crate::`/`logicodex::` starting at `i`.
    fn tail(&mut self, masked: &str, at: usize, mut i: usize) -> Result<(), String> {
        let b = masked.as_bytes();
        while b.get(i).is_some_and(u8::is_ascii_whitespace) {
            i += 1;
        }
        if b.get(i) == Some(&b'{') {
            let (mut depth, mut j, mut expect) = (0, i, true);
            while j < b.len() {
                match b[j] {
                    b'{' => {
                        depth += 1;
                        if depth == 1 {
                            expect = true;
                        }
                    }
                    b'}' => {
                        depth -= 1;
                        if depth == 0 {
                            return Ok(());
                        }
                    }
                    b',' if depth == 1 => expect = true,
                    c if depth == 1 && expect && is_ident(c) => {
                        let end = (j..b.len()).find(|&k| !is_ident(b[k])).unwrap_or(b.len());
                        self.target(at, &masked[j..end], false)?;
                        expect = false;
                        j = end;
                        continue;
                    }
                    c if depth == 1 && expect && !c.is_ascii_whitespace() => {
                        return Err("unclassifiable grouped import".into())
                    }
                    _ => {}
                }
                j += 1;
            }
            return Err("unbalanced grouped import".into());
        }
        let end = (i..b.len()).find(|&k| !is_ident(b[k])).unwrap_or(b.len());
        if end == i {
            return Err(format!("unclassifiable path after crate root at byte {at}"));
        }
        let macro_call = b.get(end) == Some(&b'!');
        self.target(at, &masked[i..end], macro_call)
    }
}

/// Edges (with byte offsets) from one masked source to other top-level modules.
fn scan_refs(
    masked: &str,
    modules: &BTreeSet<String>,
    bare: bool,
) -> Result<(Vec<(usize, String)>, BTreeSet<String>), String> {
    let b = masked.as_bytes();
    let mut scan = Scan {
        modules,
        found: Vec::new(),
        macro_limited: BTreeSet::new(),
    };
    for prefix in ["crate::", "logicodex::"] {
        let mut from = 0;
        while let Some(n) = masked[from..].find(prefix) {
            let at = from + n;
            from = at + prefix.len();
            let prev = at.checked_sub(1).map(|p| b[p]);
            if prev == Some(b'$') {
                scan.macro_limited.insert("$crate".into());
                continue;
            }
            if prev.is_some_and(|p| is_ident(p) || p == b':') {
                continue;
            }
            scan.tail(masked, at, from)?;
        }
    }
    if bare {
        let mut i = 0;
        while i < b.len() {
            if is_ident(b[i])
                && (i == 0 || !(is_ident(b[i - 1]) || b[i - 1] == b':' || b[i - 1] == b'.'))
            {
                let end = (i..b.len()).find(|&k| !is_ident(b[k])).unwrap_or(b.len());
                if masked[end..].starts_with("::") && modules.contains(&masked[i..end]) {
                    scan.found.push((i, masked[i..end].to_string()));
                }
                i = end;
            } else {
                i += 1;
            }
        }
    }
    Ok((scan.found, scan.macro_limited))
}

fn extract_source(
    node: &str,
    src: &str,
    modules: &BTreeSet<String>,
    bare: bool,
    force_test: bool,
    out: &mut Extracted,
) -> Result<(), String> {
    let masked = mask(src)?;
    let regions = test_regions(&masked)?;
    let (found, limited) = scan_refs(&masked, modules, bare)?;
    out.macro_limited.extend(limited);
    for (at, target) in found {
        if target == node {
            continue;
        }
        let in_test = force_test || regions.iter().any(|&(s, e)| at >= s && at < e);
        let side = if in_test {
            &mut out.test
        } else {
            &mut out.production
        };
        side.entry(node.to_string()).or_default().insert(target);
    }
    Ok(())
}

/// One `mod NAME;` declaration at file level, with the normalized attributes
/// directly attached to it.
struct FileMod {
    name: String,
    attrs: Vec<String>,
}

/// File-level `mod NAME;` declarations of masked source. Inline modules are
/// skipped, and an attribute run is dropped by any other item between it and `mod`.
fn file_mods(masked: &str) -> Result<Vec<FileMod>, String> {
    let b = masked.as_bytes();
    let balanced = |from: usize| -> Result<usize, String> {
        let mut depth = 0;
        for (n, &c) in b[from..].iter().enumerate() {
            match c {
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(from + n + 1);
                    }
                }
                _ => {}
            }
        }
        Err("unbalanced attribute".into())
    };
    let skip_ws = |mut i: usize| {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        i
    };
    let ident_end = |mut i: usize| {
        while i < b.len() && (is_ident(b[i]) || b[i] >= 0x80) {
            i += 1;
        }
        i
    };
    let (mut mods, mut attrs, mut depth, mut i) = (Vec::new(), Vec::<String>::new(), 0usize, 0);
    while i < b.len() {
        match b[i] {
            c if c.is_ascii_whitespace() => i += 1,
            b'{' => {
                depth += 1;
                attrs.clear();
                i += 1;
            }
            b'}' => {
                depth = depth.checked_sub(1).ok_or("unbalanced braces")?;
                attrs.clear();
                i += 1;
            }
            _ if depth > 0 => i += 1,
            b'#' => {
                let at = skip_ws(i + 1);
                let inner = b.get(at) == Some(&b'!');
                let open = if inner { skip_ws(at + 1) } else { at };
                if b.get(open) != Some(&b'[') {
                    attrs.clear();
                    i += 1;
                    continue;
                }
                let start = i;
                i = balanced(open)?;
                if !inner {
                    attrs.push(masked[start..i].split_whitespace().collect());
                }
            }
            c if is_ident(c) => {
                let end = ident_end(i);
                match &masked[i..end] {
                    "pub" => {
                        i = skip_ws(end);
                        if b.get(i) == Some(&b'(') {
                            i = balanced(i)?;
                        }
                    }
                    "mod" => {
                        let start = skip_ws(end);
                        let name_end = ident_end(start);
                        let after = skip_ws(name_end);
                        if name_end > start && b.get(after) == Some(&b';') {
                            mods.push(FileMod {
                                name: masked[start..name_end].to_string(),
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

/// Files reached through an exact `#[cfg(test)] mod NAME;` declaration, and every
/// file below them. Compound predicates stay production; `#[path]` is an error.
fn test_only_files(files: &[PathBuf]) -> Result<BTreeSet<PathBuf>, String> {
    let mut test = BTreeSet::new();
    let mut queue: Vec<(PathBuf, bool)> = files.iter().map(|f| (f.clone(), false)).collect();
    while let Some((path, is_test)) = queue.pop() {
        let masked =
            mask(&fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?)
                .map_err(|e| format!("{}: {e}", path.display()))?;
        let mods = file_mods(&masked).map_err(|e| format!("{}: {e}", path.display()))?;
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

fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            rs_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn extract_tree(src: &Path) -> Result<Extracted, String> {
    let mut files = Vec::new();
    rs_files(src, &mut files);
    let node_of = |p: &Path| {
        let rel = p.strip_prefix(src).unwrap();
        rel.components()
            .next()
            .unwrap()
            .as_os_str()
            .to_string_lossy()
            .trim_end_matches(".rs")
            .to_string()
    };
    let modules: BTreeSet<String> = files
        .iter()
        .map(|p| node_of(p))
        .filter(|n| n != "lib" && n != "main" && !EXCLUDED_MODULES.contains(&n.as_str()))
        .collect();
    let test_files = test_only_files(&files)?;
    let mut out = Extracted::default();
    for path in &files {
        let node = node_of(path);
        if node == "lib" || EXCLUDED_MODULES.contains(&node.as_str()) {
            continue;
        }
        let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        extract_source(
            &node,
            &text,
            &modules,
            node == "main",
            test_files.contains(path),
            &mut out,
        )
        .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(out)
}

fn reciprocal(edges: &Edges) -> BTreeSet<(String, String)> {
    let mut pairs = BTreeSet::new();
    for (a, targets) in edges {
        for b in targets {
            if a < b && edges.get(b).is_some_and(|t| t.contains(a)) {
                pairs.insert((a.clone(), b.clone()));
            }
        }
    }
    pairs
}

/// Strongly connected components with more than one member (or a self loop).
fn sccs(edges: &Edges) -> BTreeSet<Vec<String>> {
    let nodes: BTreeSet<&String> = edges.keys().chain(edges.values().flatten()).collect();
    let reach = |from: &String| {
        let (mut seen, mut stack) = (BTreeSet::new(), vec![from]);
        while let Some(n) = stack.pop() {
            for t in edges.get(n).into_iter().flatten() {
                if seen.insert(t) {
                    stack.push(t);
                }
            }
        }
        seen
    };
    let reaches: BTreeMap<&String, BTreeSet<&String>> =
        nodes.iter().map(|n| (*n, reach(n))).collect();
    let mut out = BTreeSet::new();
    for &n in &nodes {
        let looped = reaches[n].contains(n);
        let mut comp: Vec<String> = nodes
            .iter()
            .filter(|&&m| reaches[n].contains(m) && reaches[m].contains(n))
            .map(|m| (*m).clone())
            .collect();
        if looped && !comp.contains(n) {
            comp.push(n.clone());
        }
        if comp.len() > 1 || looped {
            comp.sort();
            out.insert(comp);
        }
    }
    out
}

fn edge_list(edges: &Edges) -> BTreeSet<String> {
    edges
        .iter()
        .flat_map(|(a, ts)| ts.iter().map(move |t| format!("{a}->{t}")))
        .collect()
}

fn cycle_size(edges: &Edges) -> usize {
    sccs(edges).iter().map(Vec::len).sum()
}

/// Ordinary ratchet: any new edge, unexplained removal or cycle growth fails.
fn ratchet(baseline: &Edges, current: &Edges) -> Result<(), Vec<String>> {
    let (old, new) = (edge_list(baseline), edge_list(current));
    let mut problems: Vec<String> = new
        .difference(&old)
        .map(|e| format!("NEW-EDGE {e}"))
        .collect();
    problems.extend(
        old.difference(&new)
            .map(|e| format!("STALE-ENTRY {e} (removal needs update mode)")),
    );
    if cycle_size(current) > cycle_size(baseline) {
        problems.push("CYCLE-GROWTH".into());
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems)
    }
}

/// Update mode: accepts removals and cycle shrink only, with a reason naming a
/// changed source path and an expected MOD-BC phase. Never accepts an addition.
fn accept_update(
    baseline: &Edges,
    current: &Edges,
    reason: &str,
    phase: &str,
) -> Result<(), String> {
    if !edge_list(current).is_subset(&edge_list(baseline)) {
        return Err("update mode cannot add edges".into());
    }
    if cycle_size(current) > cycle_size(baseline) {
        return Err("update mode cannot grow cycles".into());
    }
    if !reason.contains("src/") || !reason.contains(".rs") {
        return Err("reason must name the changed source path (src/...rs)".into());
    }
    if !phase.starts_with("MOD-") || phase.len() < 5 {
        return Err("phase must name the expected MOD-BC phase".into());
    }
    Ok(())
}

fn to_json(e: &Edges) -> serde_json::Value {
    serde_json::to_value(e).unwrap()
}

fn from_json(v: &serde_json::Value) -> Edges {
    serde_json::from_value(v.clone()).expect("edge map")
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn baseline_path() -> PathBuf {
    root().join("research/mod_bc/allowed-edges.json")
}

fn report(x: &Extracted) -> String {
    let mut s = String::new();
    s += &format!("production edges: {}\n", edge_list(&x.production).len());
    for e in edge_list(&x.production) {
        s += &format!("  {e}\n");
    }
    s += &format!(
        "test-only edges: {:?}\n",
        edge_list(&x.test)
            .difference(&edge_list(&x.production))
            .collect::<Vec<_>>()
    );
    s += &format!("reciprocal pairs: {:?}\n", reciprocal(&x.production));
    s += &format!("sccs: {:?}\n", sccs(&x.production));
    s += &format!("macro-limited references: {:?}\n", x.macro_limited);
    s
}

fn live() -> Extracted {
    extract_tree(&root().join("src")).expect("edge extraction must classify every reference")
}

#[test]
fn live_production_edges_match_allowed_baseline() {
    let x = live();
    println!("{}", report(&x));
    let text = fs::read_to_string(baseline_path()).expect("research/mod_bc/allowed-edges.json");
    let base: serde_json::Value = serde_json::from_str(&text).unwrap();
    let ratcheted = ratchet(&from_json(&base["production_edges"]), &x.production);
    assert!(ratcheted.is_ok(), "{ratcheted:#?}");
    let tests = ratchet(&from_json(&base["test_edges"]), &x.test);
    assert!(tests.is_ok(), "{tests:#?}");
}

#[test]
fn baseline_reconciles_with_mod_00_inventory() {
    let inv: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(root().join("docs/architecture/module-inventory.json")).unwrap(),
    )
    .unwrap();
    let want_pairs: BTreeSet<(String, String)> = inv["reciprocal_edges"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p[0].as_str().unwrap().into(), p[1].as_str().unwrap().into()))
        .collect();
    let want_sccs: BTreeSet<Vec<String>> = inv["cycles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            c.as_array()
                .unwrap()
                .iter()
                .map(|m| m.as_str().unwrap().into())
                .collect()
        })
        .collect();
    let x = live();
    assert!(
        reciprocal(&x.production).is_subset(&want_pairs),
        "current reciprocal pairs must be a subset of MOD-00"
    );
    assert!(
        sccs(&x.production).is_subset(&want_sccs),
        "current SCC member sets must be a subset of MOD-00"
    );
    let pairs: Vec<_> = want_pairs
        .iter()
        .map(|(a, b)| format!("{a}<->{b}"))
        .collect();
    println!("matched pairs: {pairs:?}\nmatched SCCs: {want_sccs:?}");
}

/// `MOD_BC_EDGES_UPDATE=1 MOD_BC_EDGES_REASON=... MOD_BC_EDGES_PHASE=MOD-xx
/// cargo test --test architecture_fitness -- --ignored update_allowed_edges`.
/// With no baseline file yet this writes the initial one.
#[test]
#[ignore]
fn update_allowed_edges() {
    assert_eq!(std::env::var("MOD_BC_EDGES_UPDATE").as_deref(), Ok("1"));
    let x = live();
    let path = baseline_path();
    let reason = std::env::var("MOD_BC_EDGES_REASON").unwrap_or_default();
    let phase = std::env::var("MOD_BC_EDGES_PHASE").unwrap_or_default();
    let mut history = Vec::new();
    if let Ok(text) = fs::read_to_string(&path) {
        let old: serde_json::Value = serde_json::from_str(&text).unwrap();
        for (key, now) in [("production_edges", &x.production), ("test_edges", &x.test)] {
            accept_update(&from_json(&old[key]), now, &reason, &phase).unwrap();
        }
        history = old["history"].as_array().cloned().unwrap_or_default();
        history.push(serde_json::json!({"reason": reason, "phase": phase}));
    } else {
        history.push(serde_json::json!({"reason": "initial MOD-01 baseline reconciled to MOD-00", "phase": "MOD-01"}));
    }
    let doc = serde_json::json!({
        "schema": "mod-bc-allowed-edges-v1",
        "production_edges": to_json(&x.production),
        "test_edges": to_json(&x.test),
        "reciprocal_pairs": reciprocal(&x.production),
        "sccs": sccs(&x.production),
        "macro_limited": x.macro_limited,
        "history": history,
    });
    fs::write(&path, serde_json::to_string_pretty(&doc).unwrap() + "\n").unwrap();
}

fn synth(files: &[(&str, &str)]) -> Result<Extracted, String> {
    let modules: BTreeSet<String> = ["a", "b", "c", "main"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let mut out = Extracted::default();
    for (node, src) in files {
        extract_source(node, src, &modules, *node == "main", false, &mut out)?;
    }
    Ok(out)
}

fn edges(pairs: &[(&str, &str)]) -> Edges {
    let mut e = Edges::new();
    for (a, b) in pairs {
        e.entry(a.to_string()).or_default().insert(b.to_string());
    }
    e
}

#[test]
fn comments_and_strings_do_not_create_edges() {
    let src = "// use crate::b;\n/* crate::c /* nested */ crate::b */\nlet s = \"crate::b\"; let r = r#\"crate::c\"#; let c = '\\''; use crate::a_x_never;";
    assert!(
        synth(&[("a", src)]).is_err(),
        "unknown root item must fail closed"
    );
    let ok =
        "// use crate::b;\nlet s = \"crate::b\"; let r = r#\"crate::c\"#; fn f<'x>(_: &'x str) {}";
    assert_eq!(synth(&[("a", ok)]).unwrap(), Extracted::default());
}

#[test]
fn grouped_imports_and_nested_modules() {
    let src = "use crate::{b, c::{X, Y}, self_ignored::Z};";
    assert!(synth(&[("a", src)]).is_err());
    let src = "use crate::{b, c::{X, Y}};\nmod inner { use logicodex::b::Q; pub fn f() { crate::c::g(); } }";
    let x = synth(&[("a", src)]).unwrap();
    assert_eq!(x.production, edges(&[("a", "b"), ("a", "c")]));
}

#[test]
fn cfg_test_regions_are_separate() {
    let src = "use crate::b;\n#[cfg(test)]\nmod tests { use crate::c::T; fn f() { crate::b::x(); } }\n#[cfg(not(test))]\nfn g() { crate::c::y(); }";
    let x = synth(&[("a", src)]).unwrap();
    assert_eq!(x.production, edges(&[("a", "b"), ("a", "c")]));
    assert_eq!(x.test, edges(&[("a", "b"), ("a", "c")]));
}

/// Write `files` (relative to `src/`) into a fresh temporary tree and run the
/// real tree extraction over it.
fn tree(case: &str, files: &[(&str, &str)]) -> Result<Extracted, String> {
    let dir = std::env::temp_dir().join(format!(
        "ldx_fitness_{case}_{}_{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = fs::remove_dir_all(&dir);
    let src = dir.join("src");
    for (rel, text) in files {
        let path = src.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let out = extract_tree(&src);
    fs::remove_dir_all(&dir).unwrap();
    out
}

const USES_B: &str = "use crate::b::X;\n";
const B_RS: (&str, &str) = ("b.rs", "pub struct X;\n");

/// `a.rs` declares `decl`; its child file `t.rs` references `b`.
fn child_side(case: &str, decl: &str) -> (bool, bool) {
    let x = tree(case, &[("a.rs", decl), ("a/t.rs", USES_B), B_RS]).unwrap();
    (x.production.contains_key("a"), x.test.contains_key("a"))
}

#[test]
fn cfg_test_file_modules_are_test_code() {
    for (case, decl) in [
        ("plain", "#[cfg(test)]\nmod t;"),
        ("vis", "#[cfg(test)]\npub(crate) mod t;"),
        ("spaced", "#[ cfg ( test ) ]\n  pub mod t ;"),
        ("attrs", "#[cfg(test)]\n#[allow(dead_code)]\nmod t;"),
    ] {
        assert_eq!(child_side(case, decl), (false, true), "{decl}");
    }
    for (case, decl) in [
        ("not", "#[cfg(not(test))]\nmod t;"),
        ("all", "#[cfg(all(test, unix))]\nmod t;"),
        ("any", "#[cfg(any(test, unix))]\nmod t;"),
        ("none", "mod t;"),
        ("sep", "#[cfg(test)]\nfn f() {}\nmod t;"),
    ] {
        assert_eq!(child_side(case, decl), (true, false), "{decl}");
    }
}

#[test]
fn inline_cfg_test_module_is_unchanged() {
    let a = "#[cfg(test)]\nmod t { use crate::b::X; }";
    let x = tree("inline", &[("a.rs", a), B_RS]).unwrap();
    assert_eq!((x.production, x.test), (Edges::new(), edges(&[("a", "b")])));
}

#[test]
fn test_only_classification_follows_layouts_and_descendants() {
    let test_side = |x: Extracted| (x.production.is_empty(), x.test == edges(&[("a", "b")]));
    let decl = "#[cfg(test)]\nmod t;";
    let nested = tree(
        "nested",
        &[
            ("a.rs", decl),
            ("a/t.rs", "mod u;"),
            ("a/t/u.rs", USES_B),
            B_RS,
        ],
    );
    assert_eq!(test_side(nested.unwrap()), (true, true));
    let modrs = tree("modrs", &[("a.rs", decl), ("a/t/mod.rs", USES_B), B_RS]);
    assert_eq!(test_side(modrs.unwrap()), (true, true));
    let dir_parent = tree("dirparent", &[("a/mod.rs", decl), ("a/t.rs", USES_B), B_RS]);
    assert_eq!(test_side(dir_parent.unwrap()), (true, true));
    // A plain `mod u;` outside any test-only file stays production.
    let plain = tree(
        "plainchild",
        &[("a.rs", "mod u;"), ("a/u.rs", USES_B), B_RS],
    )
    .unwrap();
    assert_eq!(
        (plain.production, plain.test),
        (edges(&[("a", "b")]), Edges::new())
    );
    // A crate root resolves in its own directory.
    let root = tree("root", &[("lib.rs", decl), ("t.rs", USES_B), B_RS]).unwrap();
    assert_eq!(root.test, edges(&[("t", "b")]));
    assert!(root.production.is_empty());
}

#[test]
fn path_attribute_on_cfg_test_file_module_is_an_error() {
    for decl in [
        "#[cfg(test)]\n#[path = \"x.rs\"]\nmod t;",
        "#[path = \"x.rs\"]\n#[cfg(test)]\nmod t;",
    ] {
        let err = tree("path", &[("a.rs", decl), ("a/t.rs", USES_B), B_RS]).unwrap_err();
        assert!(err.contains("#[path]"), "{err}");
    }
}

#[test]
fn bare_main_paths_and_macro_limits() {
    let src = "mod a;\nfn f() { a::go(); let b = c::make(); x.b::y; }";
    let x = synth(&[("main", src)]).unwrap();
    assert_eq!(x.production, edges(&[("main", "a"), ("main", "c")]));
    let x = synth(&[("a", "fn f() { $crate::print_it!(); crate::shout!(); }")]).unwrap();
    assert!(x.production.is_empty());
    assert!(x.macro_limited.contains("shout") && x.macro_limited.contains("$crate"));
    assert!(synth(&[("a", "let x = crate::;")]).is_err());
}

#[test]
fn ratchet_rejects_new_edges_stale_entries_and_cycle_growth() {
    let base = edges(&[("a", "b"), ("b", "a"), ("c", "a")]);
    assert!(ratchet(&base, &base).is_ok());
    let more = edges(&[("a", "b"), ("b", "a"), ("c", "a"), ("a", "c")]);
    let err = ratchet(&base, &more).unwrap_err();
    assert!(err.iter().any(|e| e == "NEW-EDGE a->c") && err.contains(&"CYCLE-GROWTH".to_string()));
    let fewer = edges(&[("a", "b"), ("c", "a")]);
    let err = ratchet(&base, &fewer).unwrap_err();
    assert_eq!(
        err,
        vec!["STALE-ENTRY b->a (removal needs update mode)".to_string()]
    );
}

#[test]
fn update_mode_accepts_shrink_only_with_reason_and_never_adds() {
    let base = edges(&[("a", "b"), ("b", "a"), ("c", "a")]);
    let shrunk = edges(&[("a", "b"), ("c", "a")]);
    assert!(cycle_size(&shrunk) < cycle_size(&base));
    assert!(accept_update(&base, &shrunk, "moved src/b.rs use out", "MOD-04").is_ok());
    assert!(accept_update(&base, &shrunk, "cleanup", "MOD-04").is_err());
    assert!(accept_update(&base, &shrunk, "moved src/b.rs use out", "later").is_err());
    let more = edges(&[("a", "b"), ("b", "a"), ("c", "a"), ("c", "b")]);
    assert!(accept_update(&base, &more, "src/b.rs", "MOD-04").is_err());
}

#[test]
fn scc_and_reciprocal_helpers() {
    let e = edges(&[("a", "b"), ("b", "a"), ("b", "c"), ("c", "d"), ("d", "c")]);
    assert_eq!(reciprocal(&e).len(), 2);
    let s = sccs(&e);
    assert!(
        s.contains(&vec!["a".to_string(), "b".to_string()])
            && s.contains(&vec!["c".to_string(), "d".to_string()])
    );
}

/// CLI wiring proof used by the equivalence harness is checked here too: the
/// `check` arm must call `validate_file`, which must end in the canonical
/// semantic gate.
#[test]
fn check_arm_reaches_semantic_gate() {
    let cli = fs::read_to_string(root().join("src/cli/mod.rs")).unwrap();
    let main = fs::read_to_string(root().join("src/driver.rs")).unwrap();
    let arm = cli
        .split("Some(Commands::Check {")
        .nth(1)
        .expect("check arm");
    let arm = arm.split("Some(Commands::Test").next().unwrap();
    assert!(arm.contains("validate_file("));
    let body = main.split("fn validate_file(").nth(1).expect("validator");
    let body = body.split("\nfn ").next().unwrap();
    let ctx = body
        .find("semantic_gate::SemanticContext")
        .expect("context construction");
    let call = body
        .find(".check_lowered_module(&lowered)")
        .expect("gate call");
    assert!(ctx < call);
}

/// OD-MOD-BC-02B-CLAP-01: clap stays binary-only. Only `src/main.rs` and
/// `src/cli/**` may mention it, and the library never declares `cli`.
#[test]
fn library_sources_do_not_use_clap() {
    let src = root().join("src");
    let mut files = Vec::new();
    rs_files(&src, &mut files);
    let mut offenders = Vec::new();
    for path in files {
        if path == src.join("main.rs") || path.starts_with(src.join("cli")) {
            continue;
        }
        if fs::read_to_string(&path).unwrap().contains("clap") {
            offenders.push(path.strip_prefix(&src).unwrap().display().to_string());
        }
    }
    assert!(
        offenders.is_empty(),
        "library sources must not use clap: {offenders:?}"
    );
    let lib = fs::read_to_string(src.join("lib.rs")).unwrap();
    let declares_cli = lib.lines().any(|l| {
        let l = l.trim();
        let l = l
            .strip_prefix("pub(crate) ")
            .or_else(|| l.strip_prefix("pub "))
            .unwrap_or(l);
        l.strip_prefix("mod cli")
            .is_some_and(|r| !r.starts_with(is_ident_char))
    });
    assert!(!declares_cli, "src/lib.rs must not declare module cli");
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// MOD-01h: `semantic_gate` is sealed. Its direct child modules are private
/// wiring; code outside `src/semantic_gate.rs` and `src/semantic_gate/**` may
/// only use what the gate re-exports (e.g. `ValidatedHir`).
const SEALED_MODULE: &str = "semantic_gate";

fn sealed_internal(src: &Path, path: &Path) -> bool {
    path == src.join("semantic_gate.rs") || path.starts_with(src.join("semantic_gate"))
}

/// Direct file children of the sealed module: `mod X;` declarations plus the
/// files and directories under `src/semantic_gate/`.
fn sealed_children(src: &Path) -> Result<BTreeSet<String>, String> {
    let gate = src.join("semantic_gate.rs");
    let masked = mask(&fs::read_to_string(&gate).map_err(|e| format!("{}: {e}", gate.display()))?)?;
    let mut out: BTreeSet<String> = file_mods(&masked)?.into_iter().map(|m| m.name).collect();
    if let Ok(dir) = fs::read_dir(src.join("semantic_gate")) {
        for entry in dir {
            let path = entry.map_err(|e| e.to_string())?.path();
            if let Some(stem) = path.file_stem() {
                out.insert(stem.to_string_lossy().to_string());
            }
        }
    }
    Ok(out)
}

/// Expand the path (or `use` tree) starting at `*i` into full segment paths.
fn path_tree(b: &[u8], masked: &str, i: &mut usize, prefix: &[String], out: &mut Vec<Vec<String>>) {
    let mut path = prefix.to_vec();
    let skip_ws = |i: &mut usize| {
        while b.get(*i).is_some_and(u8::is_ascii_whitespace) {
            *i += 1;
        }
    };
    loop {
        skip_ws(i);
        if !b.get(*i).is_some_and(|&c| is_ident(c)) {
            break;
        }
        let end = (*i..b.len()).find(|&k| !is_ident(b[k])).unwrap_or(b.len());
        let seg = &masked[*i..end];
        *i = end;
        if seg == "use" {
            // `use ::path` is a leading `::`, not the path `use::path`.
            break;
        }
        path.push(seg.to_string());
        skip_ws(i);
        if !masked[*i..].starts_with("::") {
            break;
        }
        *i += 2;
        skip_ws(i);
        if b.get(*i) == Some(&b'{') {
            *i += 1;
            while *i < b.len() {
                skip_ws(i);
                match b.get(*i) {
                    Some(b'}') => {
                        *i += 1;
                        break;
                    }
                    Some(b',') => *i += 1,
                    _ => {
                        let before = *i;
                        path_tree(b, masked, i, &path, out);
                        if *i == before {
                            *i += 1;
                        }
                    }
                }
            }
            return;
        }
    }
    if path.len() > prefix.len() {
        out.push(path);
    }
}

/// Sealed child modules referenced by one source, as `semantic_gate::CHILD`
/// strings. `crate`/`logicodex`/`self`/`super` roots are stripped, so every
/// spelling that can resolve to the gate at the crate root is caught; the
/// remainder must then start with `semantic_gate::CHILD`.
fn sealed_refs(src_text: &str, children: &BTreeSet<String>) -> Result<BTreeSet<String>, String> {
    let masked = mask(src_text)?;
    let b = masked.as_bytes();
    let mut paths = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if is_ident(b[i]) {
            path_tree(b, &masked, &mut i, &[], &mut paths);
        } else {
            i += 1;
        }
    }
    let mut found = BTreeSet::new();
    for path in paths {
        let mut rest = &path[..];
        while rest.len() > 1 && matches!(rest[0].as_str(), "crate" | "logicodex" | "self" | "super")
        {
            rest = &rest[1..];
        }
        if rest.len() >= 2 && rest[0] == SEALED_MODULE && children.contains(&rest[1]) {
            found.insert(format!("{SEALED_MODULE}::{}", rest[1]));
        }
    }
    Ok(found)
}

#[test]
fn sealed_semantic_gate_children_are_not_referenced_outside_the_gate() {
    let src = root().join("src");
    let children = sealed_children(&src).unwrap();
    assert!(
        children.contains("validated"),
        "sealed child discovery found {children:?}"
    );
    let mut files = Vec::new();
    rs_files(&src, &mut files);
    rs_files(&root().join("tests"), &mut files);
    let mut offenders = Vec::new();
    for path in files {
        if sealed_internal(&src, &path) {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        let refs =
            sealed_refs(&text, &children).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        if !refs.is_empty() {
            offenders.push(format!(
                "{}: {refs:?}",
                path.strip_prefix(root()).unwrap().display()
            ));
        }
    }
    assert!(
        offenders.is_empty(),
        "sealed semantic_gate children referenced outside the gate: {offenders:#?}"
    );
}

fn sealed(src: &str) -> BTreeSet<String> {
    let children: BTreeSet<String> = ["validated".to_string()].into();
    sealed_refs(src, &children).unwrap()
}

#[test]
fn sealed_rejects_direct_child_paths() {
    let want: BTreeSet<String> = ["semantic_gate::validated".to_string()].into();
    assert_eq!(sealed("use crate::semantic_gate::validated::X;"), want);
    assert_eq!(
        sealed("let _ = logicodex::semantic_gate::validated::f();"),
        want
    );
    assert_eq!(sealed("use ::logicodex::semantic_gate :: validated;"), want);
    assert_eq!(sealed("use semantic_gate::validated::X;"), want);
}

#[test]
fn sealed_rejects_grouped_imports() {
    let want: BTreeSet<String> = ["semantic_gate::validated".to_string()].into();
    assert_eq!(
        sealed("use crate::semantic_gate::{validated, ValidatedHir};"),
        want
    );
    assert_eq!(
        sealed("use crate::{b, semantic_gate::{validated::X, SemanticContext}};"),
        want
    );
    assert_eq!(
        sealed("use logicodex::semantic_gate::{self, validated::{X, Y}};"),
        want
    );
}

#[test]
fn sealed_rejects_self_and_super_forms() {
    let want: BTreeSet<String> = ["semantic_gate::validated".to_string()].into();
    assert_eq!(sealed("use self::semantic_gate::validated::X;"), want);
    assert_eq!(sealed("use super::semantic_gate::validated::X;"), want);
    assert_eq!(
        sealed("use super::super::semantic_gate::{validated};"),
        want
    );
    assert_eq!(
        sealed("mod t { use super::{semantic_gate::validated::X}; }"),
        want
    );
}

#[test]
fn sealed_allows_reexports_comments_and_internal_files() {
    let ok = "use crate::semantic_gate::ValidatedHir;\n\
              use crate::semantic_gate::{SemanticContext, ValidatedHir};\n\
              use logicodex::semantic_gate;\n\
              use crate::semantic_gate::{self};\n\
              // use crate::semantic_gate::validated::X;\n\
              let s = \"crate::semantic_gate::validated\";\n\
              use crate::other::validated::X;";
    assert!(sealed(ok).is_empty());
    let src = Path::new("/p/src");
    assert!(sealed_internal(src, &src.join("semantic_gate.rs")));
    assert!(sealed_internal(
        src,
        &src.join("semantic_gate/validated.rs")
    ));
    assert!(sealed_internal(src, &src.join("semantic_gate/deep/mod.rs")));
    assert!(!sealed_internal(src, &src.join("semantic_gate_extra.rs")));
    assert!(!sealed_internal(src, &src.join("driver.rs")));
}

/// OD-MOD-BC-13-BOUNDARY-01 Q3: production edges must point to the same or a
/// lower layer. The assignment lives here; `module-map.md` reproduces it. The
/// graph is top-level, so `hir` takes the layer of its highest part (lowering,
/// L2); its model part is L1 but is not a separate node.
const LAYERS: [(&str, u8); 17] = [
    ("main", 4),
    ("cli", 4),
    ("driver", 3),
    ("lexer", 2),
    ("parser", 2),
    ("hir", 2),
    ("semantic_gate", 2),
    ("codegen", 2),
    ("module_loader", 2),
    ("ffi", 2),
    ("lod", 2),
    ("package", 2),
    ("ast", 1),
    ("types", 1),
    ("abi", 1),
    ("span", 0),
    ("messages", 0),
];

/// Not layered in MOD-13; only the edge ratchet applies to them.
const UNLAYERED: [&str; 5] = [
    "os",
    "tier2",
    "semantic",
    "contract_metadata",
    "codegen_contract",
];

fn layer_of(module: &str) -> Option<u8> {
    LAYERS.iter().find(|(m, _)| *m == module).map(|&(_, l)| l)
}

/// Edges from a layered module to a strictly higher layer. Edges touching an
/// unlayered exception are skipped.
fn layer_violations(edges: &Edges) -> Vec<String> {
    let mut out = Vec::new();
    for (a, targets) in edges {
        for b in targets {
            if let (Some(la), Some(lb)) = (layer_of(a), layer_of(b)) {
                if lb > la {
                    out.push(format!("LAYER-VIOLATION {a}(L{la})->{b}(L{lb})"));
                }
            }
        }
    }
    out
}

/// Every top-level module is layered or a listed exception, never both.
fn unclassified_modules(modules: &BTreeSet<String>) -> Vec<String> {
    let mut out: Vec<String> = modules
        .iter()
        .filter(|m| layer_of(m).is_none() && !UNLAYERED.contains(&m.as_str()))
        .map(|m| format!("UNLAYERED-UNLISTED {m}"))
        .collect();
    out.extend(
        UNLAYERED
            .iter()
            .filter(|m| layer_of(m).is_some())
            .map(|m| format!("LAYERED-AND-EXCEPTION {m}")),
    );
    out
}

fn top_level_modules(src: &Path) -> BTreeSet<String> {
    let mut files = Vec::new();
    rs_files(src, &mut files);
    files
        .iter()
        .map(|p| {
            let rel = p.strip_prefix(src).unwrap();
            let first = rel.components().next().unwrap().as_os_str();
            first.to_string_lossy().trim_end_matches(".rs").to_string()
        })
        .filter(|n| n != "lib" && !EXCLUDED_MODULES.contains(&n.as_str()))
        .collect()
}

#[test]
fn live_production_edges_respect_layers() {
    let modules = top_level_modules(&root().join("src"));
    let unclassified = unclassified_modules(&modules);
    assert!(unclassified.is_empty(), "{unclassified:#?}");
    let violations = layer_violations(&live().production);
    assert!(violations.is_empty(), "{violations:#?}");
}

#[test]
fn layer_rule_flags_upward_edges_and_skips_exceptions() {
    let up = edges(&[("span", "hir"), ("driver", "lexer"), ("lexer", "lexer")]);
    assert_eq!(
        layer_violations(&up),
        vec!["LAYER-VIOLATION span(L0)->hir(L2)".to_string()]
    );
    let exempt = edges(&[("span", "os"), ("tier2", "driver"), ("os", "main")]);
    assert!(layer_violations(&exempt).is_empty());
    let mods: BTreeSet<String> = ["span", "os", "newmod"].map(String::from).into();
    assert_eq!(
        unclassified_modules(&mods),
        vec!["UNLAYERED-UNLISTED newmod".to_string()]
    );
}

/// OD-MOD-BC-13-HEADERS-01 §5.3: every file in this generated list starts, after
/// any license block, blank lines and inner attributes, with one to three `//!`
/// lines of at most 30 words. Any other `.rs` under `HEADER_DIRS` fails.
const HEADER_DIRS: [&str; 7] = [
    "lexer",
    "parser",
    "hir",
    "semantic_gate",
    "codegen",
    "driver",
    "cli",
];
const HEADER_MAX_WORDS: usize = 30;
const HEADER_MAX_LINES: usize = 3;

/// OD-MOD-BC-13-HEADERS-APPROVAL-01: the one approved unchanged header that is
/// longer than three lines; it must match exactly.
const WASM_PATH: &str = "src/codegen/target/wasm.rs";
const WASM_HEADER: [&str; 4] = [
    "//! Wasm codegen target policy.",
    "//!",
    "//! Wasm has no hosted runtime behaviour: failure actions fail closed in",
    "//! `runtime_failure_action`, so there is nothing to emit here.",
];

const HEADER_FILES: [&str; 81] = [
    "src/abi.rs",
    "src/cli/mod.rs",
    "src/codegen.rs",
    "src/codegen/abi.rs",
    "src/codegen/aggregates.rs",
    "src/codegen/calls.rs",
    "src/codegen/context.rs",
    "src/codegen/control_flow.rs",
    "src/codegen/expressions.rs",
    "src/codegen/failure.rs",
    "src/codegen/functions.rs",
    "src/codegen/io.rs",
    "src/codegen/memory.rs",
    "src/codegen/numerics.rs",
    "src/codegen/question.rs",
    "src/codegen/statements.rs",
    "src/codegen/target/freestanding.rs",
    "src/codegen/target/linux_x86_64.rs",
    "src/codegen/target/mod.rs",
    "src/codegen/target/wasm.rs",
    "src/codegen/tests.rs",
    "src/codegen/text.rs",
    "src/codegen/types.rs",
    "src/driver.rs",
    "src/driver/render.rs",
    "src/driver/report.rs",
    "src/driver/tool.rs",
    "src/hir.rs",
    "src/hir/builtins.rs",
    "src/hir/const_eval.rs",
    "src/hir/context.rs",
    "src/hir/lowering/callables.rs",
    "src/hir/lowering/expressions.rs",
    "src/hir/lowering/generics.rs",
    "src/hir/lowering/graph.rs",
    "src/hir/lowering/names.rs",
    "src/hir/lowering/recursion.rs",
    "src/hir/lowering/matching.rs",
    "src/hir/lowering/mod.rs",
    "src/hir/lowering/module.rs",
    "src/hir/lowering/question.rs",
    "src/hir/lowering/statements.rs",
    "src/hir/model.rs",
    "src/hir/symbols.rs",
    "src/hir/tests.rs",
    "src/hir/walk.rs",
    "src/lexer.rs",
    "src/lexer/error.rs",
    "src/lexer/lexicon.rs",
    "src/lexer/literals.rs",
    "src/lexer/scanner.rs",
    "src/lexer/tests.rs",
    "src/lexer/token.rs",
    "src/parser.rs",
    "src/parser/cursor.rs",
    "src/parser/declarations.rs",
    "src/parser/expressions.rs",
    "src/parser/statements.rs",
    "src/parser/type_syntax.rs",
    "src/semantic_gate.rs",
    "src/semantic_gate/arrays.rs",
    "src/semantic_gate/callables.rs",
    "src/semantic_gate/constants.rs",
    "src/semantic_gate/context.rs",
    "src/semantic_gate/control_flow.rs",
    "src/semantic_gate/ffi.rs",
    "src/semantic_gate/function_refs.rs",
    "src/semantic_gate/generics.rs",
    "src/semantic_gate/hardware.rs",
    "src/semantic_gate/io.rs",
    "src/semantic_gate/matches.rs",
    "src/semantic_gate/metadata.rs",
    "src/semantic_gate/numerics.rs",
    "src/semantic_gate/ownership.rs",
    "src/semantic_gate/question.rs",
    "src/semantic_gate/tests.rs",
    "src/semantic_gate/text.rs",
    "src/semantic_gate/types.rs",
    "src/semantic_gate/validated.rs",
    "src/types/callable.rs",
    "src/types/layout.rs",
];

/// The `//!` header lines of `text`, or why there are none. Only blank lines,
/// plain `//` comments and inner attributes may precede the header, so a header
/// after any `use` or item is reported as missing.
fn header_lines(text: &str) -> Result<Vec<&str>, String> {
    let mut lines = text.lines().map(str::trim_end).peekable();
    while let Some(l) = lines.peek() {
        let skippable = l.trim().is_empty()
            || l.starts_with("#![")
            || (l.starts_with("//") && !l.starts_with("//!") && !l.starts_with("///"));
        if !skippable {
            break;
        }
        lines.next();
    }
    let header: Vec<&str> = lines.take_while(|l| l.starts_with("//!")).collect();
    if header.is_empty() {
        return Err("no `//!` header before the first item".into());
    }
    Ok(header)
}

fn check_header(path: &str, text: &str) -> Result<(), String> {
    let header = header_lines(text)?;
    if path == WASM_PATH {
        return if header == WASM_HEADER {
            Ok(())
        } else {
            Err("approved wasm header exception must stay unchanged".into())
        };
    }
    if header.len() > HEADER_MAX_LINES {
        return Err(format!(
            "{} header lines, max {HEADER_MAX_LINES}",
            header.len()
        ));
    }
    let body: Vec<&str> = header.iter().map(|l| &l[3..]).collect();
    if body.iter().any(|l| l.trim().is_empty()) {
        return Err("empty `//!` line".into());
    }
    if !body.iter().all(|l| l.is_ascii()) {
        return Err("header must be plain ASCII".into());
    }
    let words: usize = body.iter().map(|l| l.split_whitespace().count()).sum();
    if words > HEADER_MAX_WORDS {
        return Err(format!("{words} header words, max {HEADER_MAX_WORDS}"));
    }
    Ok(())
}

/// Governed `.rs` files (repo-relative) that are not in `HEADER_FILES`.
fn ungoverned_new_files(src: &Path) -> Vec<String> {
    let mut files = Vec::new();
    for dir in HEADER_DIRS {
        if src.join(dir).is_dir() {
            rs_files(&src.join(dir), &mut files);
        }
    }
    files
        .iter()
        .map(|p| format!("src/{}", p.strip_prefix(src).unwrap().display()))
        .filter(|p| !HEADER_FILES.contains(&p.as_str()))
        .collect()
}

#[test]
fn module_headers_are_present_and_short() {
    let mut problems = Vec::new();
    for path in HEADER_FILES {
        match fs::read_to_string(root().join(path)) {
            Ok(text) => {
                if let Err(e) = check_header(path, &text) {
                    problems.push(format!("{path}: {e}"));
                }
            }
            Err(e) => problems.push(format!("{path}: {e}")),
        }
    }
    problems.extend(
        ungoverned_new_files(&root().join("src"))
            .into_iter()
            .map(|p| format!("{p}: new file under a governed directory needs a header and a HEADER_FILES entry")),
    );
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn header_list_is_unique_and_wasm_exception_is_listed() {
    let unique: BTreeSet<&str> = HEADER_FILES.iter().copied().collect();
    assert_eq!(unique.len(), HEADER_FILES.len());
    assert!(unique.contains(WASM_PATH));
}

#[test]
fn header_self_test_missing() {
    assert!(check_header("src/x.rs", "use super::*;\n\nfn f() {}\n").is_err());
    assert!(check_header("src/x.rs", "// plain comment only\nfn f() {}\n").is_err());
}

#[test]
fn header_self_test_31_words() {
    let words = |n: usize| format!("//! {}\nuse super::*;\n", vec!["w"; n].join(" "));
    assert!(check_header("src/x.rs", &words(31)).is_err());
    assert!(check_header("src/x.rs", &words(30)).is_ok());
    let four = "//! a\n//! b\n//! c\n//! d\nuse super::*;\n";
    assert!(check_header("src/x.rs", four).is_err());
}

#[test]
fn header_self_test_after_use() {
    let late = "use super::*;\n//! Role. Boundary. Extension.\nfn f() {}\n";
    assert!(check_header("src/x.rs", late).is_err());
}

#[test]
fn header_self_test_valid() {
    let valid = "// =====\n// License\n// =====\n#![allow(dead_code)]\n//! Role: owns x.\n//! Boundary: no y. Extend here.\n\nuse super::*;\n";
    assert!(check_header("src/x.rs", valid).is_ok());
    let wasm = format!("{}\n\nuse super::*;\n", WASM_HEADER.join("\n"));
    assert!(check_header(WASM_PATH, &wasm).is_ok());
    assert!(check_header(WASM_PATH, "//! Wasm policy changed.\n").is_err());
}

#[test]
fn header_rule_rejects_new_file_in_governed_directory() {
    let dir = std::env::temp_dir().join(format!("ldx_hdr_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("codegen")).unwrap();
    fs::write(dir.join("codegen/brand_new.rs"), "//! ok.\n").unwrap();
    let found = ungoverned_new_files(&dir);
    fs::remove_dir_all(&dir).unwrap();
    assert_eq!(found, vec!["src/codegen/brand_new.rs".to_string()]);
}
