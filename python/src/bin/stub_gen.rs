use std::collections::HashMap;

use pyo3_stub_gen::Result;

const STUB_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/python/griphos/__init__.pyi");

fn main() -> Result<()> {
    let stub = griphos_py::stub_info()?;
    stub.generate()?;

    // Make the stub executable as Python, so that tools that evaluate it (e.g. pdoc) can use it.
    let content = std::fs::read_to_string(STUB_PATH)?;
    std::fs::write(STUB_PATH, postpone_annotations(&order_classes_after_bases(&unnest_variant_bases(&content))))?;
    Ok(())
}

// Postpone evaluation of annotations, so that classes can be referenced before they are defined.
fn postpone_annotations(content: &str) -> String {
    let header_len = content.lines().take_while(|l| l.starts_with('#')).map(|l| l.len() + 1).sum::<usize>();
    let (header, body) = content.split_at(header_len);
    format!("{header}from __future__ import annotations\n\n{body}")
}

// Complex enum variants are generated as nested subclasses of the enum, e.g. `class SL(SourceControl)` inside
// `class SourceControl`, which isn't valid Python because the enum isn't defined yet. Drop the base class.
fn unnest_variant_bases(content: &str) -> String {
    let mut enclosing = "";
    let mut out = String::new();
    for line in content.split_inclusive('\n') {
        if let Some(decl) = line.strip_prefix("class ") {
            enclosing = decl.split(['(', ':']).next().unwrap_or_default();
        }
        let nested_base = format!("({enclosing}):");
        match line.strip_prefix("    class ").filter(|_| !enclosing.is_empty()) {
            Some(decl) if decl.trim_end().ends_with(&nested_base) => {
                let name = decl.trim_end().trim_end_matches(&nested_base);
                out.push_str(&format!("    class {name}:\n"));
            }
            _ => out.push_str(line),
        }
    }
    out
}

// Classes are generated in alphabetical order, but a base class must be defined before its subclasses.
fn order_classes_after_bases(content: &str) -> String {
    // Split into a prelude and top level blocks, each starting with a decorator, `class` or `def` line.
    let mut prelude = String::new();
    let mut blocks: Vec<String> = Vec::new();
    let mut prev_was_decorator = false;
    for line in content.split_inclusive('\n') {
        let is_start = line.starts_with('@') || line.starts_with("class ") || line.starts_with("def ");
        if is_start && !prev_was_decorator {
            blocks.push(String::new());
        }
        prev_was_decorator = line.starts_with('@');
        blocks.last_mut().unwrap_or(&mut prelude).push_str(line);
    }

    // Find the name and base classes of each class block.
    let class_info: Vec<(String, Vec<String>)> = blocks
        .iter()
        .map(|block| {
            let decl = block.lines().find_map(|l| l.strip_prefix("class ")).unwrap_or_default();
            let decl = decl.trim_end_matches(':');
            match decl.split_once('(') {
                Some((name, bases)) => {
                    (name.to_string(), bases.trim_end_matches(')').split(',').map(|b| b.trim().to_string()).collect())
                }
                None => (decl.to_string(), vec![]),
            }
        })
        .collect();
    let index: HashMap<&str, usize> = class_info
        .iter()
        .enumerate()
        .filter(|(_, (name, _))| !name.is_empty())
        .map(|(i, (n, _))| (n.as_str(), i))
        .collect();

    fn emit(
        i: usize,
        blocks: &[String],
        info: &[(String, Vec<String>)],
        index: &HashMap<&str, usize>,
        emitted: &mut [bool],
        out: &mut String,
    ) {
        if emitted[i] {
            return;
        }
        emitted[i] = true;
        for base in &info[i].1 {
            if let Some(&j) = index.get(base.as_str()) {
                emit(j, blocks, info, index, emitted, out);
            }
        }
        out.push_str(&blocks[i]);
    }

    let mut out = prelude;
    let mut emitted = vec![false; blocks.len()];
    for i in 0..blocks.len() {
        emit(i, &blocks, &class_info, &index, &mut emitted, &mut out);
    }
    out
}
