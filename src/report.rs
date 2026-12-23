//! Turn an audit into something a reader can question.
use serde_json::{json, Map, Value};
use std::collections::HashSet;

pub fn wilson(k: usize, n: usize) -> (f64, f64) {
    let z = 1.96f64;
    if n == 0 {
        return (0.0, 1.0);
    }
    let (k, n) = (k as f64, n as f64);
    let (p, d) = (k / n, 1.0 + z * z / n);
    let mid = (p + z * z / (2.0 * n)) / d;
    let half = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt() / d;
    ((mid - half).max(0.0), (mid + half).min(1.0))
}

pub fn status(r: &Value) -> &str {
    r["status"].as_str().unwrap_or("")
}

/// One record per distinct binary: two edits that compile to the same code are one mutant.
pub fn distinct(records: &[Value]) -> Vec<&Value> {
    let mut seen = HashSet::new();
    records
        .iter()
        .filter(|r| !matches!(status(r), "invalid" | "unchanged" | "unstable"))
        .filter(|r| seen.insert(r["digest"].to_string()))
        .collect()
}

/// Insertion-ordered counts.
fn count<'a>(items: impl Iterator<Item = &'a str>) -> Map<String, Value> {
    let mut m = Map::new();
    for x in items {
        let n = m.get(x).and_then(Value::as_u64).unwrap_or(0);
        m.insert(x.to_string(), json!(n + 1));
    }
    m
}

pub struct Summary<'a> {
    pub statuses: Map<String, Value>,
    pub distinct: usize,
    pub caught: usize,
    pub survived: Vec<&'a Value>,
    pub stages: Map<String, Value>,
    /// Per function: (rejected, tested), in order of first appearance.
    pub functions: Vec<(String, usize, usize)>,
}

pub fn summarize(audit: &Value) -> Summary<'_> {
    let records = audit["records"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let live = distinct(records);
    let caught: Vec<_> = live.iter().filter(|r| matches!(status(r), "killed" | "timeout")).collect();
    let mut functions: Vec<(String, usize, usize)> = Vec::new();
    for r in &live {
        let f = r["function"].as_str().unwrap_or("").to_string();
        let i = match functions.iter().position(|x| x.0 == f) {
            Some(i) => i,
            None => {
                functions.push((f, 0, 0));
                functions.len() - 1
            }
        };
        functions[i].1 += usize::from(status(r) != "survived");
        functions[i].2 += 1;
    }
    Summary {
        statuses: count(records.iter().map(status)),
        distinct: live.len(),
        caught: caught.len(),
        survived: live.iter().copied().filter(|r| status(r) == "survived").collect(),
        stages: count(caught.iter().map(|r| r["judge"].as_str().unwrap_or(""))),
        functions,
    }
}

pub fn percent(x: f64) -> String {
    format!("{:.1}%", x * 100.0)
}

fn esc(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ").replace('|', "\\|").chars().take(70).collect()
}

pub fn markdown(audit: &Value) -> String {
    let s = summarize(audit);
    let (n, k) = (s.distinct, s.caught);
    let num = |key: &str| audit[key].as_u64().unwrap_or(0);
    let sampled = num("selected") < num("generated");
    let mut rate = if n > 0 { format!("{k}/{n} ({})", percent(k as f64 / n as f64)) } else { "0/0".into() };
    if sampled && n > 0 {
        let (lo, hi) = wilson(k, n);
        rate += &format!(", 95% interval {} to {} over all generated mutants", percent(lo), percent(hi));
    }
    let mut blind: Vec<_> = s.functions.iter().filter(|f| f.1 == 0).map(|f| (f.0.clone(), f.2)).collect();
    blind.sort_by_key(|f| std::cmp::Reverse(f.1));
    let mut partial: Vec<_> = s.functions.iter().filter(|f| 0 < f.1 && f.1 < f.2).cloned().collect();
    partial.sort_by_key(|f| f.1 as i64 - f.2 as i64);
    let mut l = vec![
        format!("# Judge audit: {}", audit["name"].as_str().unwrap_or("")),
        String::new(),
        format!("**Detection rate: {rate}.** The judges accepted {} distinct changed binaries.", n - k),
        String::new(),
        "A survivor is a changed binary the judges accepted. Some survivors behave the same as the original for \
         every valid input, so the rate is a lower bound until each one is triaged."
            .into(),
        String::new(),
        "| Outcome | Mutants |".into(),
        "|---|---:|".into(),
    ];
    let names = [
        ("killed", "Rejected by a judge"),
        ("timeout", "Timed out, counted as rejected"),
        ("survived", "Accepted"),
        ("unchanged", "Compiled to the original binary, excluded"),
        ("unstable", "Built differently the second time, excluded"),
        ("invalid", "Did not compile, excluded"),
    ];
    for (key, label) in names {
        l.push(format!("| {label} | {} |", s.statuses.get(key).and_then(Value::as_u64).unwrap_or(0)));
    }
    l.push(String::new());
    l.push(format!(
        "Source SHA-256 `{}`. {} mutants generated, {} tested, seed {}.",
        audit["sourceSha256"].as_str().unwrap_or(""),
        num("generated"),
        num("selected"),
        num("seed")
    ));
    l.extend(["".into(), "## Judges".into(), "".into()]);
    for j in audit["judges"].as_array().into_iter().flatten() {
        let name = j["name"].as_str().unwrap_or("");
        let rejected = s.stages.get(name).and_then(Value::as_u64).unwrap_or(0);
        l.push(format!("- **{name}** rejected {rejected} distinct mutants"));
    }
    l.extend(["".into(), "## Functions where no change was noticed".into(), "".into()]);
    if blind.is_empty() {
        l.push("None.".into());
    } else {
        l.extend(["| Function | Distinct mutants accepted |".into(), "|---|---:|".into()]);
        l.extend(blind.iter().map(|(f, t)| format!("| `{f}` | {t} |")));
    }
    l.extend(["".into(), "## Functions with some survivors".into(), "".into()]);
    if partial.is_empty() {
        l.push("None.".into());
    } else {
        l.extend(["| Function | Rejected | Tested |".into(), "|---|---:|---:|".into()]);
        l.extend(partial.iter().map(|(f, c, t)| format!("| `{f}` | {c} | {t} |")));
    }
    l.extend(["".into(), "## Survivors".into(), "".into(), "| Line | Function | Change |".into(), "|---:|---|---|".into()]);
    let mut survivors = s.survived.clone();
    survivors.sort_by_key(|r| r["line"].as_u64().unwrap_or(0));
    for r in survivors {
        let replacement = esc(r["replacement"].as_str().unwrap_or(""));
        l.push(format!(
            "| {} | `{}` | `{}` → `{}` |",
            r["line"],
            r["function"].as_str().unwrap_or(""),
            esc(r["original"].as_str().unwrap_or("")),
            if replacement.is_empty() { "(deleted)".into() } else { replacement }
        ));
    }
    l.join("\n") + "\n"
}

/// The result as text for a person at a terminal. The details are in the report.
pub fn text(audit: &Value, report: &std::path::Path) -> String {
    let s = summarize(audit);
    let (n, k) = (s.distinct, s.caught);
    let count = |key: &str| s.statuses.get(key).and_then(Value::as_u64).unwrap_or(0);
    let mut l = vec![format!("Audit: {}", audit["name"].as_str().unwrap_or(""))];
    if n == 0 {
        l.push("No mutant could be tested.".into());
    } else {
        l.push(format!(
            "The judges rejected {k} of {n} distinct mutants ({}) and accepted {}.",
            percent(k as f64 / n as f64),
            n - k
        ));
    }
    let excluded: Vec<String> = [("unchanged", "compiled to the original"), ("unstable", "built differently twice"), ("invalid", "did not compile")]
        .iter()
        .filter(|(key, _)| count(key) > 0)
        .map(|(key, label)| format!("{} {label}", count(key)))
        .collect();
    if !excluded.is_empty() {
        l.push(format!("Excluded: {}.", excluded.join(", ")));
    }
    if count("timeout") > 0 {
        l.push(format!("{} timed out and are counted as rejected.", count("timeout")));
    }
    let mut blind: Vec<_> = s.functions.iter().filter(|f| f.1 == 0).collect();
    blind.sort_by_key(|f| std::cmp::Reverse(f.2));
    if !blind.is_empty() {
        l.push(String::new());
        l.push("Functions where no change was noticed:".into());
        for (f, _, t) in blind.iter().take(10) {
            l.push(format!("  {f}  ({t} accepted)"));
        }
        if blind.len() > 10 {
            l.push(format!("  and {} more", blind.len() - 10));
        }
    }
    l.push(String::new());
    l.push(format!("Survivors and details: {}", report.display()));
    l.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wilson_matches_the_python_release() {
        let (lo, hi) = wilson(45, 60);
        assert_eq!((percent(lo), percent(hi)), ("62.8%".to_string(), "84.2%".to_string()));
    }
}
