//! Checkup: find the tests that would accept a broken program, without editing any source.
//!
//! Every test that passes on the accepted program is run again with something put in the program's place:
//! - stand-ins that do nothing useful (exit 0, exit 1, crash, echo stdin): a test that passes with one of
//!   them does not need the program at all;
//! - the real program behind a probe that changes one observable thing (stdout, stderr, exit status, the
//!   exit code, a crash instead of a failure, written files): a test that still passes never looked at it;
//! - other builds of the same program (another compiler, another profile, the original): a test whose
//!   verdict changes depends on more than the program's source.
use crate::exec::{capture, round2, tail};
use crate::pool::map_ordered;
use crate::probe::{MARK, MAX_FILES, MODES, STANDINS};
use crate::sha256_hex;
use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

fn place(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::hard_link(from, to).or_else(|_| fs::copy(from, to).map(|_| ()))
}

/// The test names: the config's list, or what its tests command prints.
pub fn tests_of(config: &Value, base: &Path, timeout: f64) -> Result<Vec<String>, String> {
    if let Some(list) = config["tests"].as_array() {
        return Ok(list.iter().map(|t| t.as_str().map(str::to_string).unwrap_or_else(|| t.to_string())).collect());
    }
    let command = config["tests_command"].as_str().ok_or("need `tests` or `tests_command`")?;
    let args = shlex::split(command).filter(|a| !a.is_empty()).ok_or(format!("cannot split `{command}`"))?;
    let out = capture(&args, Some(base), timeout, None).map_err(|e| format!("tests_command failed: {e}"))?;
    Ok(String::from_utf8_lossy(&out).split_whitespace().map(str::to_string).collect())
}

#[derive(Clone)]
struct Job {
    test: String,
    kind: &'static str,
    what: String,
}

pub fn check(config: &Value, out: &Path, jobs: usize, progress: &(dyn Fn(&str) + Sync)) -> Result<Value, String> {
    fs::create_dir_all(out).map_err(|e| format!("cannot create {}: {e}", out.display()))?;
    // tests run in the config's folder, so every path handed to them must be absolute
    let out = fs::canonicalize(out).map_err(|e| e.to_string())?;
    let base = PathBuf::from(config["base"].as_str().unwrap_or("."));
    let resolve = |p: &str| -> Result<PathBuf, String> {
        fs::canonicalize(base.join(p)).map_err(|_| format!("no program at {}", base.join(p).display()))
    };
    let given = config["program"].as_str().ok_or("need a program")?;
    let program = resolve(given)?;
    if !program.is_file() {
        return Err(format!("no program at {}", program.display()));
    }
    let run_command = config["run"].as_str().ok_or("need a run command")?.to_string();
    let name = config["program_name"]
        .as_str()
        .map(str::to_string)
        // the name it was given, not its link target's: a multicall binary such as /bin/true -> coreutils
        // tells what to do from the name it is called by
        .or_else(|| Path::new(given).file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| program.file_name().unwrap().to_string_lossy().into_owned());
    let timeout = config["timeout"].as_f64().unwrap_or(60.0);
    let repeat = config["repeat"].as_u64().unwrap_or(2) as usize;
    let mut variants: Vec<(String, PathBuf)> = Vec::new();
    for (k, v) in config["variants"].as_object().into_iter().flatten() {
        let path = v.as_str().ok_or(format!("variant {k} needs a path"))?;
        variants.push((k.clone(), resolve(path)?));
    }
    crate::exec::set_command_memory(&config["command_memory_gib"])?;
    let probes: Vec<&'static str> = match config["probes"].as_array() {
        None => MODES.to_vec(),
        Some(list) => {
            let mut chosen = Vec::new();
            for p in list {
                let m = MODES.iter().copied().find(|m| p == *m).ok_or(format!("unknown probe {p}; the probes are {}", MODES.join(", ")))?;
                chosen.push(m);
            }
            MODES.iter().copied().filter(|m| chosen.contains(m)).collect()
        }
    };
    let ignore: Vec<String> = config["files_ignore"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| v.as_str().map(str::to_string).ok_or(format!("files_ignore takes strings, not {v}")))
        .collect::<Result<_, _>>()?;
    for g in &ignore {
        crate::probe::glob(g)?;
    }
    let setup_failure = match config["setup_failure"].as_str() {
        Some(p) => Some(regex::Regex::new(p).map_err(|e| format!("setup_failure: {e}"))?),
        None => None,
    };
    let known = match &config["known"] {
        Value::Null => Map::new(),
        Value::Object(m) => {
            for (t, why) in m {
                if !why.is_string() {
                    return Err(format!("[known] maps a test to the reason its findings are kept; {t} has {why}"));
                }
            }
            m.clone()
        }
        other => return Err(format!("[known] must be a table of test = \"reason\", not {other}")),
    };
    let tests = tests_of(config, &base, timeout)?;
    let work = out.join("work");
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    // one copy of this binary on the output's file system, so every stand-in can be a hard link
    let me = work.join("assay");
    place(&crate::standin_binary()?, &me).map_err(|e| format!("cannot copy assay: {e}"))?;
    let counter = AtomicUsize::new(0);

    let run = |job: &Job| -> Value {
        let folder = work.join(counter.fetch_add(1, Ordering::Relaxed).to_string());
        let bindir = folder.join("bin");
        let hidden = bindir.join(".assay");
        let entry = bindir.join(&name);
        let prepared: std::io::Result<()> = (|| {
            fs::create_dir_all(&hidden)?;
            match job.kind {
                "real" => {
                    let from = if job.what == "accepted" {
                        &program
                    } else {
                        &variants.iter().find(|v| v.0 == job.what).unwrap().1
                    };
                    place(from, &entry)
                }
                _ => {
                    if job.kind == "probe" {
                        fs::create_dir_all(hidden.join("real"))?;
                        place(&program, &hidden.join("real").join(&name))?;
                        if !ignore.is_empty() {
                            fs::write(hidden.join("ignore"), ignore.join("\n") + "\n")?;
                        }
                    }
                    let mode = if job.kind == "probe" { format!("probe {}", job.what) } else { job.what.clone() };
                    fs::write(hidden.join("mode"), format!("{MARK}\n{mode}\n"))?;
                    place(&me, &entry)
                }
            }
        })();
        let (b, t) = (bindir.display().to_string(), job.test.clone());
        // a rejection in the harness's own setup says nothing about the test's checks
        let pattern = if job.kind == "real" { None } else { setup_failure.as_ref() };
        let r = match prepared {
            Ok(()) => crate::exec::execute_matching(&run_command, timeout, Some(&base), &[("bin", &b), ("test", &t)], pattern),
            Err(e) => crate::exec::Outcome { code: Some(127), log: format!("cannot prepare {}: {e}", bindir.display()), seconds: 0.0, matched: false },
        };
        // the stand-ins and probes note every start; the accepted program and the variants are not wrapped
        let ran = (job.kind != "real").then(|| hidden.join("calls").exists());
        // each line of the probe's log is MODE<TAB>what was changed
        let lines: Vec<(String, String)> = if job.kind == "probe" {
            fs::read_to_string(hidden.join("log"))
                .unwrap_or_default()
                .lines()
                .filter(|l| !l.is_empty())
                .map(|l| {
                    let (m, w) = l.split_once('\t').unwrap_or((l, ""));
                    (m.to_string(), w.to_string())
                })
                .collect()
        } else {
            vec![]
        };
        let mut applied: Vec<String> = lines.iter().map(|l| l.0.clone()).collect();
        applied.sort();
        applied.dedup();
        let mut changes: Vec<String> =
            lines.iter().filter(|l| l.0 == job.what && !l.1.is_empty()).map(|l| l.1.clone()).collect();
        changes.sort();
        changes.dedup();
        changes.truncate(20);
        let _ = fs::remove_dir_all(&folder);
        json!({
            "test": job.test, "kind": job.kind, "what": job.what, "exit": r.code,
            "seconds": round2(r.seconds), "applied": applied, "changes": changes, "ran": ran,
            "setup": r.code != Some(0) && r.matched,
            "log": if r.code != Some(0) { tail(&r.log, 400) } else { String::new() },
        })
    };
    let job = |test: &str, kind: &'static str, what: &str| Job { test: test.into(), kind, what: what.into() };

    let mut first: Vec<Job> = Vec::new();
    for t in &tests {
        first.extend((0..repeat).map(|_| job(t, "real", "accepted")));
    }
    for t in &tests {
        first.extend(variants.iter().map(|v| job(t, "real", &v.0)));
    }
    let mut records = map_ordered(&first, jobs, run, |_, _| {});
    let passes = |t: &str, rs: &[Value]| {
        rs.iter().filter(|r| r["test"] == t && r["what"] == "accepted").all(|r| r["exit"] == 0)
    };
    let passing: Vec<String> = tests.iter().filter(|t| passes(t, &records)).cloned().collect();
    if passing.is_empty() {
        let _ = fs::remove_dir_all(&work);
        let r = records.iter().find(|r| r["what"] == "accepted");
        let (t, log) = r.map(|r| (r["test"].as_str().unwrap_or(""), r["log"].as_str().unwrap_or(""))).unwrap_or(("", ""));
        return Err(format!(
            "no test passes on the accepted program, so there is nothing to check. Output of `{t}`:\n{log}"
        ));
    }
    progress(&format!("{} of {} tests pass on the accepted program; checking them", passing.len(), tests.len()));

    let mut second: Vec<Job> = Vec::new();
    for t in &passing {
        second.extend(STANDINS.iter().map(|s| job(t, "standin", s)));
    }
    // each probe is compared with a control that wraps the program without changing it
    let mut modes: Vec<&str> = Vec::new();
    if probes.iter().any(|m| matches!(*m, "stdout" | "stderr")) {
        modes.push("buffered");
    }
    if probes.iter().any(|m| !matches!(*m, "stdout" | "stderr")) {
        modes.push("through");
    }
    modes.extend(&probes);
    for t in &passing {
        second.extend(modes.iter().map(|m| job(t, "probe", m)));
    }
    records.extend(map_ordered(&second, jobs, run, |_, _| {}));
    let _ = fs::remove_dir_all(&work);

    let mut vmap = Map::new();
    for (k, v) in &variants {
        vmap.insert(k.clone(), json!(v.display().to_string()));
    }
    let digest = sha256_hex(&fs::read(&program).map_err(|e| e.to_string())?);
    let result = json!({
        "name": config["name"].as_str().unwrap_or(&name), "program": program.display().to_string(),
        "programSha256": digest, "variants": vmap, "run": run_command, "repeat": repeat, "probes": probes,
        "files_ignore": ignore, "setup_failure": config["setup_failure"], "known": known,
        "tests": tests, "records": records,
    });
    fs::write(out.join("check.json"), serde_json::to_string_pretty(&result).unwrap()).map_err(|e| e.to_string())?;
    Ok(result)
}

pub struct Row {
    pub test: String,
    pub baseline: &'static str,
    /// No stand-in was ever started: the test skipped itself or ran something else.
    pub never_ran: bool,
    /// Per stand-in: "pass", "fail", "timeout", or "setup" (rejected in the harness's setup).
    pub standins: Vec<(String, &'static str)>,
    pub probes: Vec<(String, &'static str)>,
    /// Per probe the test ignored: what was changed (which call, which file).
    pub ignored_changes: Vec<(String, Vec<String>)>,
    pub variants: Vec<(String, bool)>,
}

impl Row {
    pub fn standin(&self, s: &str) -> Option<&'static str> {
        self.standins.iter().find(|x| x.0 == s).map(|x| x.1)
    }
    pub fn probe(&self, m: &str) -> Option<&'static str> {
        self.probes.iter().find(|x| x.0 == m).map(|x| x.1)
    }
    pub fn variant(&self, v: &str) -> Option<bool> {
        self.variants.iter().find(|x| x.0 == v).map(|x| x.1)
    }
}

/// Per test: baseline verdict, stand-ins that pass, what each probe found, variant verdicts.
pub fn classify(result: &Value) -> Vec<Row> {
    let records = result["records"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let s = |v: &Value| v.as_str().unwrap_or("").to_string();
    let mut rows = Vec::new();
    for t in result["tests"].as_array().into_iter().flatten() {
        let rs: Vec<&Value> = records.iter().filter(|r| r["test"] == *t).collect();
        let base: Vec<bool> = rs.iter().filter(|r| r["kind"] == "real" && r["what"] == "accepted").map(|r| r["exit"] == 0).collect();
        let baseline = if base.iter().all(|&x| x) {
            "pass"
        } else if base.iter().all(|&x| !x) {
            "fail"
        } else {
            "flaky"
        };
        let standin_runs: Vec<&&Value> = rs.iter().filter(|r| r["kind"] == "standin").collect();
        let never_ran = !standin_runs.is_empty() && standin_runs.iter().all(|r| r["ran"] == false);
        let mut row =
            Row { test: s(t), baseline, never_ran, standins: vec![], probes: vec![], ignored_changes: vec![], variants: vec![] };
        for r in &rs {
            if r["kind"] == "real" && r["what"] != "accepted" {
                row.variants.push((s(&r["what"]), r["exit"] == 0));
            } else if r["kind"] == "standin" {
                let verdict = if r["exit"] == 0 {
                    "pass"
                } else if r["exit"].is_null() {
                    "timeout"
                } else if r["setup"] == true {
                    "setup"
                } else {
                    "fail"
                };
                row.standins.push((s(&r["what"]), verdict));
            }
        }
        let probe = |m: &str| rs.iter().find(|r| r["kind"] == "probe" && r["what"] == m);
        {
            for m in MODES {
                let (Some(r), Some(control)) = (probe(m), probe(if matches!(m, "stdout" | "stderr") { "buffered" } else { "through" }))
                else {
                    continue;
                };
                let has = |x: &str| r["applied"].as_array().is_some_and(|a| a.iter().any(|y| y == x));
                let applied = has(m);
                let verdict = if control["exit"] != 0 {
                    "n/a"
                } else if !applied && has("files-too-many") {
                    "too many files"
                } else if !applied {
                    "not exercised"
                } else if r["exit"] == 0 {
                    "ignored"
                } else if r["exit"].is_null() {
                    "timeout"
                } else if r["setup"] == true {
                    "setup"
                } else {
                    "noticed"
                };
                if verdict == "ignored" {
                    let changes = r["changes"].as_array().into_iter().flatten().filter_map(|c| c.as_str().map(str::to_string));
                    row.ignored_changes.push((m.to_string(), changes.collect()));
                }
                row.probes.push((m.to_string(), verdict));
            }
        }
        rows.push(row);
    }
    rows
}

/// The findings as plain data, for scripts and agents.
pub fn summary(result: &Value) -> Value {
    let rows = classify(result);
    let passing: Vec<&Row> = rows.iter().filter(|r| r.baseline == "pass").collect();
    let names = |rs: Vec<&Row>| rs.iter().map(|r| r.test.clone()).collect::<Vec<_>>();
    let vacuous: Vec<&Row> =
        passing.iter().copied().filter(|r| !r.standins.is_empty() && r.standins.iter().all(|s| s.1 == "pass")).collect();
    let vacuous_names = names(vacuous.clone());
    let trivial: Vec<&Row> = passing
        .iter()
        .copied()
        .filter(|r| r.standins.iter().any(|s| s.1 == "pass") && !vacuous_names.contains(&r.test))
        .collect();
    let accepted: Vec<&str> = STANDINS
        .iter()
        .copied()
        .filter(|x| !passing.is_empty() && !passing.iter().any(|r| r.standin(x).is_some_and(|v| v != "pass")))
        .collect();
    let mut ignored = Map::new();
    let mut exercised = Map::new();
    for m in MODES {
        ignored.insert(m.into(), json!(names(passing.iter().copied().filter(|r| r.probe(m) == Some("ignored")).collect())));
        let n = passing.iter().filter(|r| matches!(r.probe(m), Some("ignored" | "noticed"))).count();
        exercised.insert(m.into(), json!(n));
    }
    let mut changes = Map::new();
    for r in rows.iter().filter(|r| r.baseline != "flaky") {
        let flips: Vec<&String> = r.variants.iter().filter(|v| v.1 != (r.baseline == "pass")).map(|v| &v.0).collect();
        if !flips.is_empty() {
            changes.insert(r.test.clone(), json!(flips));
        }
    }
    let never_ran: Vec<&Row> = passing.iter().copied().filter(|r| r.never_ran).collect();
    let by_verdict = |verdict: &str| {
        let mut m = Map::new();
        for r in &passing {
            let these: Vec<&String> = r.standins.iter().filter(|s| s.1 == verdict).map(|s| &s.0).collect();
            if !these.is_empty() {
                m.insert(r.test.clone(), json!(these));
            }
        }
        m
    };
    let standins_passed = by_verdict("pass");
    let mut ignored_changes = Map::new();
    for r in &passing {
        for (m, changes) in r.ignored_changes.iter().filter(|c| !c.1.is_empty()) {
            let entry = ignored_changes.entry(m.clone()).or_insert_with(|| json!({}));
            entry[r.test.as_str()] = json!(changes);
        }
    }
    let unwatched: Vec<&Row> = passing.iter().copied().filter(|r| r.probe("files") == Some("too many files")).collect();
    // tests listed under [known] that no longer have a finding: the list should not outlive its reasons
    let known = result["known"].as_object().cloned().unwrap_or_default();
    let flagged = |t: &str| {
        vacuous_names.iter().any(|n| n == t)
            || trivial.iter().any(|r| r.test == t)
            || never_ran.iter().any(|r| r.test == t)
            || passing.iter().any(|r| r.test == t && r.probes.iter().any(|p| p.1 == "ignored"))
    };
    let known_but_clean: Vec<&String> = known.keys().filter(|t| !flagged(t)).collect();
    json!({
        "tests": rows.len(), "passing": passing.len(),
        "failing": names(rows.iter().filter(|r| r.baseline == "fail").collect()),
        "flaky": names(rows.iter().filter(|r| r.baseline == "flaky").collect()),
        "vacuous": vacuous_names, "never_ran_the_program": names(never_ran),
        "matched_by_a_standin": names(trivial), "standins_passed": standins_passed,
        "standins_the_suite_accepts": accepted, "ignored": ignored, "exercised": exercised,
        "verdict_changes": changes, "probes": probes_of(result), "files_not_watched": names(unwatched),
        "standin_timeouts": by_verdict("timeout"), "rejected_in_setup": by_verdict("setup"),
        "ignored_changes": ignored_changes, "known": known, "known_but_clean": known_but_clean,
    })
}

/// The probes a checkup ran; all of them in a checkup from before they could be chosen.
fn probes_of(result: &Value) -> Vec<String> {
    match result["probes"].as_array() {
        Some(list) => list.iter().filter_map(|p| p.as_str().map(str::to_string)).collect(),
        None => MODES.iter().map(|m| m.to_string()).collect(),
    }
}

fn plural(k: usize, one: &str, many: &str) -> String {
    format!("{k} {}", if k == 1 { one } else { many })
}

pub fn markdown(result: &Value) -> String {
    let rows = classify(result);
    let s = summary(result);
    let list = |v: &Value| v.as_array().map(|a| a.len()).unwrap_or(0);
    let passing = rows.iter().filter(|r| r.baseline == "pass").count();
    let (vacuous, trivial) = (list(&s["vacuous"]), list(&s["matched_by_a_standin"]));
    let never_ran = list(&s["never_ran_the_program"]);
    let probes = probes_of(result);
    let accepted: Vec<&str> = s["standins_the_suite_accepts"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    let has_variants = result["variants"].as_object().is_some_and(|v| !v.is_empty());
    let mut l = vec![
        format!("# Judge checkup: {}", result["name"].as_str().unwrap_or("")),
        String::new(),
        format!(
            "Program `{}`, SHA-256 `{}…`.",
            result["program"].as_str().unwrap_or(""),
            result["programSha256"].as_str().unwrap_or("").chars().take(16).collect::<String>()
        ),
        String::new(),
        format!(
            "- **{passing} of {} pass** on the accepted program ({} runs each; the others are not checked further).",
            plural(rows.len(), "test", "tests"),
            result["repeat"]
        ),
        if vacuous == 0 {
            "- No test passes with every stand-in.".into()
        } else {
            let why = match (never_ran, vacuous - never_ran) {
                (0, _) => "it runs the program but checks nothing a stand-in gets wrong".to_string(),
                (_, 0) => "the program was never started (the test skips itself or runs something else)".to_string(),
                (n, m) => format!(
                    "{n} never started the program (skipped, or ran something else), {m} ran it but checked nothing \
                     a stand-in gets wrong"
                ),
            };
            format!(
                "- **{} with every stand-in**, so {} reject any program: {why}.",
                plural(vacuous, "test passes", "tests pass"),
                if vacuous == 1 { "it cannot" } else { "they cannot" }
            )
        },
        format!(
            "- {} with at least one stand-in: on their inputs the right answer is also what a trivial program does, \
             so on their own they cannot tell the program from it.",
            plural(trivial, "more test passes", "more tests pass")
        ),
        if accepted.is_empty() {
            "- The suite as a whole rejects every stand-in.".into()
        } else {
            format!(
                "- **The suite as a whole accepts the stand-in{} {}**.",
                if accepted.len() > 1 { "s" } else { "" },
                accepted.iter().map(|x| format!("`{x}`")).collect::<Vec<_>>().join(", ")
            )
        },
    ];
    let count = |key: &str| s[key].as_object().map(|m| m.values().map(|v| v.as_array().map_or(0, Vec::len)).sum()).unwrap_or(0usize);
    let (in_setup, timeouts) = (count("rejected_in_setup"), count("standin_timeouts"));
    if in_setup > 0 {
        l.push(format!(
            "- {} happened in the harness's setup (`setup_failure` matched), so they say nothing about the tests' \
             checks.",
            plural(in_setup, "stand-in rejection", "stand-in rejections")
        ));
    }
    if timeouts > 0 {
        l.push(format!(
            "- {} out of time; they count neither as a pass nor as a rejection.",
            plural(timeouts, "stand-in run ran", "stand-in runs ran")
        ));
    }
    l.push("- Probes (each line counts the tests in which that change was actually made):".into());
    let labels = [
        ("stdout", "lose its standard output"),
        ("stderr", "lose its error messages"),
        ("status", "exit with the opposite status"),
        ("exit-code", "fail with a different exit code"),
        ("crash", "crash instead of failing cleanly"),
        ("files", "write a corrupted file"),
    ];
    for (m, label) in labels.into_iter().filter(|(m, _)| probes.iter().any(|p| p == m)) {
        let other = |v: &str| rows.iter().filter(|r| r.baseline == "pass" && r.probe(m) == Some(v)).count();
        let mut extra = String::new();
        if other("setup") > 0 {
            extra += &format!(" In {} the harness's setup failed first.", plural(other("setup"), "more test", "more tests"));
        }
        if other("timeout") > 0 {
            extra += &format!(" {} timed out.", plural(other("timeout"), "more test", "more tests"));
        }
        l.push(format!(
            "  - **{} of {}** that made the program {label} did not notice.{extra}",
            list(&s["ignored"][m]),
            s["exercised"][m]
        ));
    }
    let unwatched = list(&s["files_not_watched"]);
    if unwatched > 0 {
        l.push(format!(
            "  - Files were not watched in {}: more than {MAX_FILES} files under the working directory.",
            plural(unwatched, "test", "tests")
        ));
    }
    if probes.len() < MODES.len() {
        let skipped: Vec<&str> = MODES.iter().copied().filter(|m| !probes.iter().any(|p| p == m)).collect();
        l.push(format!("  - Not run in this checkup: {}.", skipped.join(", ")));
    }
    let known = s["known"].as_object().cloned().unwrap_or_default();
    if !known.is_empty() {
        l.push(format!(
            "- {} listed under `[known]` in the config, findings kept on purpose; `--fail-on` leaves them out \
             (see Known below).",
            plural(known.len(), "test is", "tests are")
        ));
    }
    if has_variants {
        let n = s["verdict_changes"].as_object().map(Map::len).unwrap_or(0);
        l.push(format!(
            "- **{} verdict** when the program is replaced by another build.",
            plural(n, "test changes", "tests change")
        ));
    }
    l.extend([
        String::new(),
        "## Tests".into(),
        String::new(),
        "Stand-ins: ✗ the test rejected it, **pass** the test accepted it, ✗ setup it failed in the harness's \
         setup (`setup_failure` matched), timeout it ran out of time. Probes: ✓ noticed, **ignored** the change was \
         made and the test still passed, · nothing to change (e.g. the program wrote no stderr), n/a the wrapper alone \
         broke the test, too many files: too many to watch, setup and timeout as for stand-ins. *never ran*: no \
         stand-in was started."
            .into(),
        String::new(),
        format!("| Test | Baseline | {} | {} |", STANDINS.join(" | "), MODES.join(" | ")),
        format!("|---|---|{}", "---|".repeat(STANDINS.len() + MODES.len())),
    ]);
    for r in &rows {
        let mut cells: Vec<String> = STANDINS
            .iter()
            .map(|x| match r.standin(x) {
                Some("pass") => "**pass**".into(),
                Some("fail") => "✗".into(),
                Some("setup") => "✗ setup".into(),
                Some(other) => other.into(),
                None => String::new(),
            })
            .collect();
        cells.extend(MODES.iter().map(|m| {
            match r.probe(m) {
                Some("noticed") => "✓",
                Some("ignored") => "**ignored**",
                Some("not exercised") => "·",
                Some(other) => other,
                None => "",
            }
            .to_string()
        }));
        let base = if r.never_ran && r.baseline == "pass" { "pass, *never ran*" } else { r.baseline };
        let mark = if known.contains_key(&r.test) { " (known)" } else { "" };
        l.push(format!("| `{}`{mark} | {} | {} |", r.test, base, cells.join(" | ")));
    }
    if has_variants {
        let names: Vec<&String> = result["variants"].as_object().unwrap().keys().collect();
        l.extend([
            String::new(),
            "## Other builds".into(),
            String::new(),
            format!("| Test | accepted | {} |", names.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" | ")),
            format!("|---|---|{}", "---|".repeat(names.len())),
        ]);
        for r in &rows {
            let cells: Vec<String> = names
                .iter()
                .map(|v| {
                    let ok = r.variant(v).unwrap_or(false);
                    let c = if ok { "pass" } else { "fail" };
                    if ok != (r.baseline == "pass") { format!("**{c}**") } else { c.to_string() }
                })
                .collect();
            l.push(format!("| `{}` | {} | {} |", r.test, r.baseline, cells.join(" | ")));
        }
        l.extend([String::new(), "Bold: differs from the accepted program.".into()]);
    }
    let ignored: Vec<&Row> = rows.iter().filter(|r| r.baseline == "pass" && r.ignored_changes.iter().any(|c| !c.1.is_empty())).collect();
    if !ignored.is_empty() {
        l.extend([String::new(), "## What the probes changed and the tests ignored".into(), String::new()]);
        for r in ignored {
            for (m, changes) in r.ignored_changes.iter().filter(|c| !c.1.is_empty()) {
                let shown: Vec<String> = changes.iter().take(3).map(|c| format!("`{c}`")).collect();
                let more = if changes.len() > 3 { format!(", and {} more", changes.len() - 3) } else { String::new() };
                l.push(format!("- `{}`, {m}: {}{more}", r.test, shown.join(", ")));
            }
        }
    }
    if !known.is_empty() {
        l.extend([String::new(), "## Known".into(), String::new()]);
        let clean: Vec<String> = s["known_but_clean"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect();
        for (t, why) in &known {
            let now = if clean.contains(t) { " *Nothing is found in this test any more: take it off the list.*" } else { "" };
            l.push(format!("- `{t}`: {}{now}", why.as_str().unwrap_or("")));
        }
    }
    l.extend([
        String::new(),
        "## Reading this".into(),
        String::new(),
        "- A test that passes with every stand-in decides nothing. One that passes with some of them is not wrong, \
         but it adds nothing against the mistakes those stand-ins stand for."
            .into(),
        "- *ignored* is per test: a suite can still be strong if other tests notice the same change.".into(),
        "- To drop stdout or stderr the probe holds that output until the program exits; tests that depend on \
         timing or on the order of stdout and stderr then show n/a in those two columns."
            .into(),
        "- Files are watched only under the working directory (three levels) and on the command line.".into(),
    ]);
    l.join("\n") + "\n"
}

/// Two columns, the first as wide as its longest entry up to 40; a longer entry puts its detail on the next line.
fn columns(l: &mut Vec<String>, items: &[(String, String)], max: usize) {
    let width = items.iter().take(max).map(|i| i.0.chars().count()).filter(|&w| w <= 40).max().unwrap_or(0);
    for (name, detail) in items.iter().take(max) {
        if detail.is_empty() {
            l.push(format!("  {name}"));
        } else if name.chars().count() > width {
            l.push(format!("  {name}"));
            l.push(format!("  {:width$}  {detail}", ""));
        } else {
            l.push(format!("  {name:<width$}  {detail}"));
        }
    }
    if items.len() > max {
        l.push(format!("  and {} more", items.len() - max));
    }
}

/// The findings as text for a person at a terminal. The details are in the report.
pub fn text(result: &Value, report: &Path) -> String {
    const ROWS: usize = 10;
    let rows = classify(result);
    let s = summary(result);
    let strings = |v: &Value| -> Vec<String> {
        v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect()
    };
    let known = s["known"].as_object().cloned().unwrap_or_default();
    let bare = |names: &[String]| -> Vec<(String, String)> {
        names.iter().map(|n| (n.clone(), if known.contains_key(n) { "known".to_string() } else { String::new() })).collect()
    };
    let passing = s["passing"].as_u64().unwrap_or(0) as usize;
    let mut l = vec![
        format!("Checkup: {}", result["name"].as_str().unwrap_or("")),
        format!("{passing} of {} pass on the accepted program.", plural(rows.len(), "test", "tests")),
    ];
    for (key, what) in [("failing", "Failing"), ("flaky", "Flaky")] {
        let names = strings(&s[key]);
        if !names.is_empty() {
            l.push(format!("{what}, so not checked further:"));
            columns(&mut l, &bare(&names), ROWS);
        }
    }

    // the tests a do-nothing program passes
    let vacuous = strings(&s["vacuous"]);
    let never_ran = strings(&s["never_ran_the_program"]);
    l.push(String::new());
    if vacuous.is_empty() {
        l.push("No test passes with every stand-in.".into());
    } else {
        l.push(format!(
            "{} with every stand-in, so {} reject any program.",
            plural(vacuous.len(), "test passes", "tests pass"),
            if vacuous.len() == 1 { "it cannot" } else { "they cannot" }
        ));
        let (skipped, blind): (Vec<String>, Vec<String>) = vacuous.into_iter().partition(|t| never_ran.contains(t));
        for (group, why) in [
            (skipped, "Never started the program (skipped itself, or ran something else):"),
            (blind, "Ran the program but checked nothing a stand-in gets wrong:"),
        ] {
            if !group.is_empty() {
                l.push(why.into());
                columns(&mut l, &bare(&group), ROWS);
            }
        }
    }
    let trivial = strings(&s["matched_by_a_standin"]);
    if !trivial.is_empty() {
        l.push(String::new());
        l.push(format!(
            "{} with some stand-ins, so on their own they cannot tell the program from them:",
            plural(trivial.len(), "more test passes", "more tests pass")
        ));
        let items: Vec<(String, String)> = trivial
            .iter()
            .map(|t| {
                let k = if known.contains_key(t) { " (known)" } else { "" };
                (t.clone(), format!("{}{k}", strings(&s["standins_passed"][t]).join(", ")))
            })
            .collect();
        columns(&mut l, &items, ROWS);
    }
    let accepted = strings(&s["standins_the_suite_accepts"]);
    l.push(String::new());
    l.push(if accepted.is_empty() {
        "The suite as a whole rejects every stand-in.".into()
    } else {
        format!("The suite as a whole ACCEPTS the stand-in{} {}.", if accepted.len() > 1 { "s" } else { "" }, accepted.join(", "))
    });
    for (key, what) in [
        ("rejected_in_setup", "rejected a stand-in only in the harness's setup (setup_failure matched):"),
        ("standin_timeouts", "ran out of time with a stand-in, counted neither as a pass nor as a rejection:"),
    ] {
        let found: Vec<(String, String)> = s[key]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(t, v)| (t.clone(), strings(v).join(", ")))
            .collect();
        if !found.is_empty() {
            l.push(format!("{} {what}", plural(found.len(), "test", "tests")));
            columns(&mut l, &found, ROWS);
        }
    }

    // what the probes changed and who noticed
    let labels = [
        ("stdout", "loses its standard output"),
        ("stderr", "loses its error messages"),
        ("status", "exits with the opposite status"),
        ("exit-code", "fails with another exit code"),
        ("crash", "crashes instead of failing"),
        ("files", "writes a corrupted file"),
    ];
    let probes = probes_of(result);
    l.push(String::new());
    l.push(format!("{:<34}{}", "When the program ...", "tests that still passed"));
    for (m, label) in labels.into_iter().filter(|(m, _)| probes.iter().any(|p| p == m)) {
        let ignored = strings(&s["ignored"][m]);
        let made = s["exercised"][m].as_u64().unwrap_or(0);
        let mut line = if made == 0 {
            format!("  {label:<32}no test reached its checks with it")
        } else if (1..=3).contains(&ignored.len()) {
            format!("  {label:<32}{:<10}{}", format!("{} of {made}", ignored.len()), ignored.join(", "))
        } else {
            format!("  {label:<32}{} of {made}", ignored.len())
        };
        let other = |v: &str| rows.iter().filter(|r| r.baseline == "pass" && r.probe(m) == Some(v)).count();
        let (setup, timeouts) = (other("setup"), other("timeout"));
        if setup + timeouts > 0 {
            let mut parts = Vec::new();
            if setup > 0 {
                parts.push(format!("{} failed in setup", plural(setup, "test", "tests")));
            }
            if timeouts > 0 {
                parts.push(format!("{} timed out", plural(timeouts, "test", "tests")));
            }
            line.push_str(&format!(" ({})", parts.join(", ")));
        }
        l.push(line);
    }
    let unwatched = strings(&s["files_not_watched"]);
    if !unwatched.is_empty() {
        l.push(format!(
            "  Files were not watched in {}: more than {MAX_FILES} files.",
            plural(unwatched.len(), "test", "tests")
        ));
    }
    if probes.len() < MODES.len() {
        let skipped: Vec<&str> = MODES.iter().copied().filter(|m| !probes.iter().any(|p| p == m)).collect();
        l.push(format!("  Not run: {}.", skipped.join(", ")));
    }

    if result["variants"].as_object().is_some_and(|v| !v.is_empty()) {
        let changes = s["verdict_changes"].as_object().cloned().unwrap_or_default();
        l.push(String::new());
        if changes.is_empty() {
            l.push("No test changes verdict with the other builds.".into());
        } else {
            l.push(format!("{} verdict with another build:", plural(changes.len(), "test changes", "tests change")));
            let items: Vec<(String, String)> = changes.iter().map(|(t, b)| (t.clone(), strings(b).join(", "))).collect();
            columns(&mut l, &items, ROWS);
        }
    }
    if !known.is_empty() {
        let clean = strings(&s["known_but_clean"]);
        l.push(String::new());
        l.push(format!(
            "{} under [known] in the config; --fail-on leaves {} out.",
            plural(known.len(), "test is", "tests are"),
            if known.len() == 1 { "it" } else { "them" }
        ));
        if !clean.is_empty() {
            l.push("Nothing is found in these any more, so take them off the list:".into());
            columns(&mut l, &bare(&clean), ROWS);
        }
    }
    l.push(String::new());
    l.push(format!("Every test, and the names behind each count: {}", report.display()));
    l.join("\n") + "\n"
}
