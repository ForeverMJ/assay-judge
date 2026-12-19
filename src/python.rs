//! Python sources are parsed by the Python that runs them, through a small embedded script.
use crate::exec::capture;
use crate::mutate::Mutant;
use serde::Deserialize;
use std::path::Path;

const SCRIPT: &str = include_str!("python_mutants.py");

fn python() -> String {
    std::env::var("ASSAY_PYTHON").unwrap_or_else(|_| "python3".into())
}

#[derive(Deserialize)]
struct Found {
    operator: String,
    start: usize,
    end: usize,
    replacement: String,
    line: usize,
    function: String,
}

pub fn generate(source: &str) -> Result<Vec<Mutant>, String> {
    let args = [python(), "-I".into(), "-c".into(), SCRIPT.into(), "generate".into()];
    let out = capture(&args, None, 120.0, Some(source.as_bytes()))
        .map_err(|e| format!("cannot parse the Python source (set ASSAY_PYTHON to choose the interpreter): {e}"))?;
    let found: Vec<Found> = serde_json::from_slice(&out).map_err(|e| e.to_string())?;
    Ok(found
        .into_iter()
        .enumerate()
        .map(|(id, f)| Mutant {
            id,
            operator: f.operator,
            start: f.start,
            end: f.end,
            replacement: f.replacement,
            line: f.line,
            function: f.function,
        })
        .collect())
}

/// Bytes that are equal when two sources compile to the same code: the build step for Python.
pub fn normalize(source: &Path, output: &Path) -> Result<(), String> {
    let args = [python(), "-I".into(), "-c".into(), SCRIPT.into(), "normalize".into(),
        source.display().to_string(), output.display().to_string()];
    capture(&args, None, 120.0, None).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changes(text: &str) -> Vec<String> {
        generate(text).unwrap().iter().map(|m| m.apply(text)).collect()
    }

    #[test]
    fn operators_keep_surrounding_brackets() {
        let out = changes("def f(a, b):\n    return (a + 1) * (b - 2) if (a) < (b) else 0\n");
        for want in ["(a - 1) * (b - 2)", "(a + 1) + (b - 2)", "(a) <= (b)", "(not ((a) < (b)))", "b - 3"] {
            assert!(out.iter().any(|o| o.contains(want)), "{want}");
        }
    }

    #[test]
    fn leaves_strings_and_comments_alone() {
        let out = changes("x = \"a < 1\"  # b == 2\ny = f\"{x + 1}\"\n");
        assert!(out.iter().all(|o| o.contains("\"a < 1\"  # b == 2") || o.starts_with("pass")));
        assert!(out.iter().all(|o| o.contains("f\"{x + 1}\"") || o.ends_with("pass\n")));
    }

    #[test]
    fn positions_after_non_ascii_text() {
        assert!(changes("s = \"判题器\"; n = 2 + 3\n").contains(&"s = \"判题器\"; n = 2 - 3\n".to_string()));
    }

    #[test]
    fn deletion_and_attribution() {
        let text = "async def go(q):\n    q.count += 1\n    await q.put(1)\n";
        assert!(generate(text).unwrap().iter().all(|m| m.function == "go"));
        assert!(changes(text).contains(&"async def go(q):\n    q.count += 1\n    pass\n".to_string()));
    }

    #[test]
    fn normalized_code_ignores_layout_only() {
        let d = std::env::temp_dir().join(format!("assay-norm-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let norm = |name: &str, text: &str| {
            let (s, o) = (d.join(name), d.join(format!("{name}.out")));
            std::fs::write(&s, text).unwrap();
            normalize(&s, &o).unwrap();
            std::fs::read(&o).unwrap()
        };
        assert_eq!(norm("a", "a = 1\nb = 2"), norm("b", "a = 1\n\n# c\nb = 2"));
        assert_ne!(norm("c", "a = 1"), norm("d", "a = True"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
