//! Build every mutant, drop the ones that change nothing, ask the judges about the rest.
use crate::exec::{execute, round2, tail, COMMAND_MEMORY};
use crate::mutate::{self, Mutant};
use crate::pool::map_ordered;
use crate::report::{distinct, status};
use crate::{python, sample, sha256_hex, TempDir};
use serde_json::{json, Map, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

pub struct Options<'a> {
    pub jobs: usize,
    pub limit: Option<usize>,
    pub seed: u64,
    pub functions: Option<Vec<String>>,
    pub survivors: Option<PathBuf>,
    pub progress: &'a (dyn Fn(&str) + Sync),
}

/// Files are read the way Python's `read_text` did, so source digests match earlier audits.
pub fn read_source(path: &Path) -> Result<String, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    Ok(text.replace("\r\n", "\n").replace('\r', "\n"))
}

struct Judge {
    name: String,
    command: String,
    timeout: f64,
}

pub fn audit(config: &Value, out: &Path, o: &Options) -> Result<Value, String> {
    if let Some(gib) = config["command_memory_gib"].as_f64() {
        COMMAND_MEMORY.store((gib as u64) << 30, Ordering::Relaxed); // some suites allocate a lot on purpose
    }
    let text = |key: &str| config[key].as_str().map(str::to_string).ok_or(format!("the config needs `{key}`"));
    let source_path = PathBuf::from(text("source")?);
    let build_command = text("build")?;
    let build_timeout = config["build_timeout"].as_f64().unwrap_or(120.0);
    let judges: Vec<Judge> = config["judge"]
        .as_array()
        .ok_or("the config needs at least one [[judge]]")?
        .iter()
        .map(|j| {
            Ok(Judge {
                name: j["name"].as_str().ok_or("every judge needs a name")?.into(),
                command: j["command"].as_str().ok_or("every judge needs a command")?.into(),
                timeout: j["timeout"].as_f64().unwrap_or(60.0),
            })
        })
        .collect::<Result<_, String>>()?;
    let source = read_source(&source_path)?;
    let source_digest = sha256_hex(source.as_bytes());
    fs::create_dir_all(out).map_err(|e| format!("cannot create {}: {e}", out.display()))?;

    let mut everything: Vec<Mutant> = if source_path.extension().is_some_and(|e| e == "py") {
        python::generate(&source)?
    } else {
        mutate::generate(&source, config["function_pattern"].as_str().unwrap_or(mutate::FUNCTION))?
    };
    if let Some(fs) = &o.functions {
        everything.retain(|m| fs.contains(&m.function));
    }
    if let Some(dir) = &o.survivors {
        // ask new judges only about what earlier judges accepted
        let path = dir.join("audit.json");
        let previous: Value = serde_json::from_str(&fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if previous["sourceSha256"].as_str() != Some(&source_digest) {
            return Err("the earlier audit covers a different source".into());
        }
        let records = previous["records"].as_array().cloned().unwrap_or_default();
        let keep: Vec<u64> =
            distinct(&records).iter().filter(|r| status(r) == "survived").filter_map(|r| r["id"].as_u64()).collect();
        everything.retain(|m| keep.contains(&(m.id as u64)));
    }
    let chosen: Vec<Mutant> = match o.limit {
        Some(limit) if limit > 0 && limit < everything.len() => {
            let mut picked: Vec<Mutant> =
                sample::sample(everything.len(), limit, o.seed).into_iter().map(|i| everything[i].clone()).collect();
            picked.sort_by_key(|m| m.id);
            picked
        }
        _ => everything.clone(),
    };

    let tmp = TempDir::new("assay-")?;
    let file_name = source_path.file_name().ok_or("the source has no file name")?.to_owned();
    let build = |text: &str, name: &str| -> (PathBuf, Option<String>, String) {
        let folder = tmp.path().join(name);
        let _ = fs::create_dir_all(&folder);
        let (src, binary) = (folder.join(&file_name), folder.join("artifact"));
        if let Err(e) = fs::write(&src, text) {
            return (folder, None, format!("cannot write {}: {e}", src.display()));
        }
        let (s, b) = (src.display().to_string(), binary.display().to_string());
        let r = execute(&build_command, build_timeout, None, &[("source", &s), ("output", &b)]);
        let digest = match (r.code, fs::read(&binary)) {
            (Some(0), Ok(bytes)) => Some(sha256_hex(&bytes)),
            _ => None,
        };
        (folder, digest, r.log)
    };
    let consult = |folder: &Path| -> Map<String, Value> {
        let (s, b) = (folder.join(&file_name).display().to_string(), folder.join("artifact").display().to_string());
        let mut seconds = 0.0;
        for j in &judges {
            let r = execute(&j.command, j.timeout, None, &[("source", &s), ("output", &b)]);
            seconds += r.seconds;
            if r.code != Some(0) {
                let mut m = Map::new();
                m.insert("status".into(), json!(if r.code.is_none() { "timeout" } else { "killed" }));
                m.insert("judge".into(), json!(j.name));
                m.insert("exit".into(), json!(r.code));
                m.insert("log".into(), json!(tail(&r.log, 600)));
                m.insert("seconds".into(), json!(round2(seconds)));
                return m;
            }
        }
        let mut m = Map::new();
        m.insert("status".into(), json!("survived"));
        m.insert("seconds".into(), json!(round2(seconds)));
        m
    };
    let control = |name: &str| -> Result<String, String> {
        let (folder, digest, log) = build(&source, name);
        let digest = digest.ok_or(format!("the unmodified source does not build:\n{log}"))?;
        let verdict = consult(&folder);
        if verdict["status"] != "survived" {
            return Err(format!(
                "judge {} rejects the unmodified source:\n{}",
                verdict["judge"].as_str().unwrap_or(""),
                verdict["log"].as_str().unwrap_or("")
            ));
        }
        Ok(digest)
    };

    let base = control("control-before")?;
    if control("control-repeat")? != base {
        return Err("the build is not reproducible, so unchanged binaries cannot be recognised".into());
    }
    (o.progress)(&format!(
        "{} mutants generated, {} selected; judges accept the original",
        everything.len(),
        chosen.len()
    ));

    let attempt = |m: &Mutant| -> Value {
        let (folder, digest, _) = build(&m.apply(&source), &format!("m{}", m.id));
        let mut r = Map::new();
        r.insert("id".into(), json!(m.id));
        r.insert("operator".into(), json!(m.operator));
        r.insert("function".into(), json!(m.function));
        r.insert("line".into(), json!(m.line));
        r.insert("original".into(), json!(source.get(m.start..m.end).unwrap_or("")));
        r.insert("replacement".into(), json!(m.replacement));
        r.insert("digest".into(), json!(digest));
        match &digest {
            None => {
                r.insert("status".into(), json!("invalid"));
            }
            Some(d) if *d == base => {
                r.insert("status".into(), json!("unchanged"));
            }
            Some(_) => r.extend(consult(&folder)),
        }
        let _ = fs::remove_dir_all(&folder);
        Value::Object(r)
    };
    let jsonl = out.join("mutants.jsonl");
    let mut stream = fs::File::create(&jsonl).map_err(|e| format!("cannot write {}: {e}", jsonl.display()))?;
    let total = chosen.len();
    let mut records = map_ordered(&chosen, o.jobs, attempt, |n, r| {
        let _ = writeln!(stream, "{r}");
        if (n + 1) % 200 == 0 {
            (o.progress)(&format!("{}/{total}", n + 1));
        }
    });

    // A survivor is reported only if building it again gives the same binary: a stale or
    // contaminated build, or a non-reproducible one, must not count as a change nobody noticed.
    let survivors: Vec<usize> = (0..records.len()).filter(|&i| status(&records[i]) == "survived").collect();
    if !survivors.is_empty() {
        (o.progress)(&format!("rebuilding {} survivors to confirm them", survivors.len()));
        let rebuilt = map_ordered(
            &survivors,
            o.jobs,
            |&i| {
                let m = &chosen[i];
                let (folder, digest, _) = build(&m.apply(&source), &format!("c{}", m.id));
                let _ = fs::remove_dir_all(&folder);
                digest
            },
            |_, _| {},
        );
        for (&i, digest) in survivors.iter().zip(rebuilt) {
            let r = records[i].as_object_mut().unwrap();
            let now = if digest.as_deref() == Some(&base) {
                "unchanged"
            } else if digest.as_ref() != r["digest"].as_str().map(str::to_string).as_ref() {
                "unstable"
            } else {
                continue;
            };
            r.insert("status".into(), json!(now));
            r.insert("rebuilt".into(), json!(digest));
        }
        let lines: String = records.iter().map(|r| format!("{r}\n")).collect();
        fs::write(&jsonl, lines).map_err(|e| e.to_string())?;
    }
    control("control-after")?;
    drop(tmp);

    let name = config["name"].as_str().map(str::to_string).unwrap_or_else(|| file_name.to_string_lossy().into_owned());
    let judges_json: Vec<Value> = judges.iter().map(|j| json!({"name": j.name, "command": j.command})).collect();
    let result = json!({
        "name": name,
        "source": source_path.display().to_string(),
        "sourceSha256": source_digest,
        "artifactSha256": base,
        "judges": judges_json,
        "generated": everything.len(),
        "selected": chosen.len(),
        "seed": o.seed,
        "records": std::mem::take(&mut records),
    });
    let path = out.join("audit.json");
    fs::write(&path, serde_json::to_string_pretty(&result).unwrap()).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(result)
}

#[cfg(test)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code, unused_imports))]
mod tests {
    use super::*;
    use crate::report::{markdown, summarize};

    const C: &str = r#"#include <stdio.h>
int clamp(int x) { if (x < 10) { return x; } return 10; }
int unseen(int x) { return x + 7; }
int main(void) { printf("%d %d\n", clamp(3), clamp(99)); return unseen(0) == 12345; }
"#;

    fn quiet(_: &str) {}

    fn options() -> Options<'static> {
        Options { jobs: 4, limit: None, seed: 0, functions: None, survivors: None, progress: &quiet }
    }

    fn gcc() -> bool {
        std::process::Command::new("gcc").arg("--version").output().is_ok()
    }

    fn run_audit(expected: &str) -> (TempDir, Result<Value, String>) {
        let d = TempDir::new("assay-test-").unwrap();
        fs::write(d.path().join("t.c"), C).unwrap();
        fs::write(d.path().join("judge.sh"), format!("test \"$(\"$1\")\" = \"{expected}\"")).unwrap();
        let config = json!({
            "source": d.path().join("t.c"),
            "build": "gcc -O0 -w {source} -o {output}",
            "function_pattern": r"\bint\s+(\w+)\(",
            "judge": [{"name": "output", "command": format!("sh {}/judge.sh {{output}}", d.path().display()), "timeout": 5}],
        });
        let r = audit(&config, &d.path().join("out"), &options());
        (d, r)
    }

    #[test]
    #[cfg(target_os = "linux")] // macOS links differently each time and ignores RLIMIT_AS
    fn finds_the_function_the_judge_never_looks_at() {
        if !gcc() {
            return;
        }
        let (_d, r) = run_audit("3 10");
        let r = r.unwrap();
        let s = summarize(&r);
        let f = |name: &str| s.functions.iter().find(|f| f.0 == name).unwrap().1;
        assert_eq!(f("unseen"), 0);
        assert!(f("clamp") > 0);
        assert!(markdown(&r).contains("`unseen`"));
    }

    #[test]
    #[cfg(target_os = "linux")] // macOS links differently each time and ignores RLIMIT_AS
    fn retests_only_survivors() {
        if !gcc() {
            return;
        }
        let (d, first) = run_audit("3 10");
        let first = first.unwrap();
        let config = json!({
            "source": first["source"], "build": "gcc -O0 -w {source} -o {output}",
            "function_pattern": r"\bint\s+(\w+)\(",
            "judge": [{"name": "exit", "command": "{output}", "timeout": 5}],
        });
        let o = Options { survivors: Some(d.path().join("out")), ..options() };
        let again = audit(&config, &d.path().join("again"), &o).unwrap();
        let ids = |v: Vec<&Value>| v.iter().map(|r| r["id"].as_u64().unwrap()).collect::<Vec<_>>();
        let mut want = ids(summarize(&first).survived);
        want.sort();
        assert_eq!(ids(again["records"].as_array().unwrap().iter().collect()), want);
    }

    #[test]
    #[cfg(target_os = "linux")] // macOS links differently each time and ignores RLIMIT_AS
    fn survivor_that_does_not_rebuild_the_same_is_not_reported() {
        if !gcc() {
            return;
        }
        let d = TempDir::new("assay-test-").unwrap();
        let p = d.path().display().to_string();
        fs::write(d.path().join("t.c"), C).unwrap();
        fs::write(d.path().join("judge.sh"), "test \"$(\"$1\")\" = \"3 10\"").unwrap();
        // the first build of each changed source carries stray bytes, as a stale build would
        fs::write(
            d.path().join("build.sh"),
            format!(
                "gcc -O0 -w \"$1\" -o \"$2\" || exit 1\ncmp -s \"$1\" {p}/t.c && exit 0\n\
                 key={p}/seen-$(sha256sum \"$1\" | cut -c1-16)\n[ -e \"$key\" ] || {{ touch \"$key\"; printf x >> \"$2\"; }}"
            ),
        )
        .unwrap();
        let config = json!({
            "source": format!("{p}/t.c"), "build": format!("sh {p}/build.sh {{source}} {{output}}"),
            "function_pattern": r"\bint\s+(\w+)\(",
            "judge": [{"name": "output", "command": format!("sh {p}/judge.sh {{output}}"), "timeout": 5}],
        });
        let r = audit(&config, &d.path().join("out"), &options()).unwrap();
        let statuses: Vec<_> = r["records"].as_array().unwrap().iter().map(|r| status(r).to_string()).collect();
        assert!(!statuses.contains(&"survived".to_string()));
        assert!(statuses.contains(&"unstable".to_string()));
        assert!(summarize(&r).survived.is_empty());
    }

    #[test]
    #[cfg(target_os = "linux")] // macOS links differently each time and ignores RLIMIT_AS
    fn runaway_memory_fails_only_its_own_command() {
        let r = execute("python3 -c \"x = bytearray(6 << 30)\"", 30.0, None, &[]);
        assert_eq!(r.code, Some(1));
        assert!(r.log.contains("MemoryError"));
    }

    #[test]
    #[cfg(target_os = "linux")] // macOS links differently each time and ignores RLIMIT_AS
    fn aborts_when_the_judge_rejects_the_original() {
        if !gcc() {
            return;
        }
        assert!(run_audit("wrong").1.unwrap_err().contains("rejects the unmodified source"));
    }
}
