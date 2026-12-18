use std::collections::HashMap;

use bitflags::Flags;
use pyo3_stub_gen::Result;

const STUB_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/python/griphos/__init__.pyi");

fn main() -> Result<()> {
    let stub = griphos_py::stub_info()?;
    stub.generate()?;

    // Make the stub executable as Python, so that tools that evaluate it (e.g. pdoc) can use it, and add the parts of
    // the API that pyo3-stub-gen doesn't know about.
    let content = std::fs::read_to_string(STUB_PATH)?;
    let content = postpone_annotations(&order_classes_after_bases(&unnest_variant_bases(&content)));
    std::fs::write(STUB_PATH, add_non_rust_items(&content))?;
    Ok(())
}

// The constants exported by `#[pymodule_export] const` in `lib.rs`, with their Python types.
const CONSTANTS: [(&str, &str); 9] = [
    ("C_ZERO", "complex"), ("C_ONE", "complex"), ("C_I", "complex"),
    ("SQRT_2", "float"), ("SQRT_2_INV", "float"), ("SQRT_3", "float"), ("SQRT_3_INV", "float"),
    ("PI", "float"), ("TAU", "float"),
];

// Adds the parts of the API that aren't defined by Rust classes or functions, so aren't in the generated stub: the
// module constants, the solver status flag constants (added to the module when it's loaded), and what `__init__.py`
// defines or imports.
fn add_non_rust_items(content: &str) -> String {
    let flags: Vec<(&str, u8)> = griphos::SolverStatusFlags::FLAGS.iter()
        .map(|flag| (flag.name(), flag.value().bits()))
        .collect();

    // Imports, before `__all__`.
    let all_start = content.find("__all__ = [\n").expect("no __all__ in stub");
    let (before, after) = content.split_at(all_start);
    let mut out = format!("{before}from .utils import parse_ejson_file as parse_ejson_file\n");

    // Add the names to `__all__`, keeping it sorted.
    let all_end = after.find("\n]\n").expect("unterminated __all__ in stub");
    let (all_list, rest) = after.split_at(all_end);
    let mut names: Vec<String> = all_list.lines().skip(1).map(|l| l.trim().trim_end_matches(',').to_string()).collect();
    names.extend(["\"SolverStatusFlags\"", "\"parse_ejson_file\""].map(String::from));
    names.extend(flags.iter().map(|(name, _)| format!("\"{name}\"")));
    names.extend(CONSTANTS.iter().map(|(name, _)| format!("\"{name}\"")));
    names.sort();
    out.push_str("__all__ = [\n");
    names.iter().for_each(|name| out.push_str(&format!("    {name},\n")));
    out.push_str(rest.strip_prefix("\n").unwrap());

    // The constants, the flag constants and the `SolverStatusFlags` class.
    out.push_str("\n# Constants.\n");
    CONSTANTS.iter().for_each(|(name, ty)| out.push_str(&format!("{name}: builtins.{ty}\n")));
    out.push_str("\n# Solver status flags, added to the module when it's loaded.\n");
    flags.iter().for_each(|(name, _)| out.push_str(&format!("{name}: builtins.int\n")));
    out.push_str("\n@typing.final\nclass SolverStatusFlags(enum.IntFlag):\n");
    out.push_str("    r\"\"\"\n    Flags reported in `SolverStatusItem.flags`.\n    \"\"\"\n");
    flags.iter().for_each(|(name, bits)| out.push_str(&format!("    {name} = {bits}\n")));
    out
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
