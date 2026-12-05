//! A check on the viewer's sources: every control that can be turned off says why (the viewer
//! design's feedback section). `style::enabled_or` and `style::add_or` are the only way to turn
//! one off, and they refuse an empty reason as they run; this lists every place that calls
//! them, with its reason, and fails on one whose reason is missing or empty as written, or on
//! any other way of turning a control off.

use std::path::{Path, PathBuf};

/// The calls that turn a control off with a reason.
const WITH_A_REASON: [&str; 2] = ["add_or(", "enabled_or("];

/// egui's ways of turning a control off that give no reason. `clippy.toml` refuses the first
/// two outside `style.rs`; the others it can't see.
const WITHOUT_A_REASON: [&str; 4] = [
    "add_enabled(",
    "add_enabled_ui(",
    "set_enabled(",
    ".disable()",
];

/// A control that can be off: where, and the reason it's given, as written.
#[derive(Debug)]
struct OffControl {
    at: String,
    line: usize,
    /// The reason argument, and what it's set to if it's a variable.
    reason: String,
}

/// The viewer's Rust sources, but the checks on them, which name the calls they look for.
pub(crate) fn sources() -> Vec<(PathBuf, String)> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs")
                && path
                    .file_name()
                    .is_some_and(|n| n != "off_controls.rs" && n != "plain_buttons.rs")
            {
                out.push(path);
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut paths = Vec::new();
    walk(&root, &mut paths);
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let text = std::fs::read_to_string(&path).unwrap();
            let name = path.strip_prefix(&root).unwrap().to_path_buf();
            (name, text)
        })
        .collect()
}

/// The arguments of the call whose `(` is just before `text`, split at its top-level commas.
fn arguments(text: &str) -> Vec<String> {
    let mut args = vec![String::new()];
    let mut depth = 0usize;
    let mut in_string = false;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if in_string {
            args.last_mut().unwrap().push(c);
            match c {
                '\\' => args.last_mut().unwrap().extend(chars.next()),
                '"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => break,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                args.push(String::new());
                continue;
            }
            _ => {}
        }
        args.last_mut().unwrap().push(c);
    }
    args.iter()
        .map(|a| a.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|a| !a.is_empty())
        .collect()
}

/// Every call that can turn a control off, outside the functions' own definitions.
fn off_controls(sources: &[(PathBuf, String)]) -> Vec<OffControl> {
    let mut found = Vec::new();
    for (name, text) in sources {
        let starts = WITH_A_REASON
            .iter()
            .flat_map(|call| text.match_indices(call).map(|(start, _)| start));
        for start in starts {
            let before = &text[..start];
            // Only calls: `fn add_or(` defines it, and `xadd_or(` is another name.
            if before.ends_with("fn ")
                || before
                    .chars()
                    .last()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_')
            {
                continue;
            }
            let open = start + text[start..].find('(').unwrap() + 1;
            let line = before.lines().count().max(1);
            let mut reason = arguments(&text[open..]).get(1).cloned().unwrap_or_default();
            if let Some(binding) = binding(before, &reason) {
                reason = format!("{reason} = {binding}");
            }
            found.push(OffControl {
                at: format!("{}:{line}", name.display()),
                line,
                reason,
            });
        }
    }
    found.sort_by(|a, b| (a.at.split(':').next(), a.line).cmp(&(b.at.split(':').next(), b.line)));
    found
}

/// For a reason that's a variable (`why`, `why.as_deref()`), what the nearest `let` before the
/// call sets it to, so the list shows the reasons themselves.
fn binding(before: &str, reason: &str) -> Option<String> {
    let name = reason.strip_suffix(".as_deref()").unwrap_or(reason);
    if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    let start = before.rfind(&format!("let {name} = "))?;
    let statement = &before[start..];
    let end = statement
        .find(
            ";
",
        )
        .unwrap_or(statement.len());
    let value = &statement[format!("let {name} = ").len()..end];
    Some(value.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Whether `reason`, as written, could give a control no reason or an empty one.
fn missing(reason: &str) -> bool {
    let reason = reason.trim();
    reason.is_empty() || reason == "None" || reason.contains("\"\"")
}

#[test]
fn every_control_that_can_be_off_says_why() {
    let sources = sources();
    let controls = off_controls(&sources);
    let list: String = controls
        .iter()
        .map(|c| format!("  {}  {}\n", c.at, c.reason))
        .collect();
    assert!(
        controls.len() >= 20,
        "found only {} controls that can be off:\n{list}",
        controls.len()
    );
    let bad: Vec<_> = controls.iter().filter(|c| missing(&c.reason)).collect();
    assert!(
        bad.is_empty(),
        "controls whose reason is missing or empty: {bad:?}\nEvery control that can be off, \
         with its reason:\n{list}"
    );

    let mut elsewhere = Vec::new();
    for (name, text) in &sources {
        for (i, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            for call in WITHOUT_A_REASON {
                // `style::enabled_or` itself uses `add_enabled_ui`, with its reason.
                let in_enabled_or = name == Path::new("style.rs") && call == "add_enabled_ui(";
                if code.contains(call) && !in_enabled_or {
                    elsewhere.push(format!("{}:{}  {}", name.display(), i + 1, line.trim()));
                }
            }
        }
    }
    assert!(
        elsewhere.is_empty(),
        "controls turned off without a reason: {elsewhere:#?}"
    );
}

#[test]
fn a_call_s_arguments_are_split_at_its_own_commas() {
    assert_eq!(
        arguments(r#"ui, (a, b).then_some("Why, then"), egui::Button::new("x")) rest"#),
        [
            "ui",
            r#"(a, b).then_some("Why, then")"#,
            r#"egui::Button::new("x")"#
        ]
    );
    assert!(missing("None"));
    assert!(missing(r#"x.then_some("")"#));
    assert!(!missing(r#"x.then_some("Pick one first")"#));
    assert!(!missing("why"));
}
