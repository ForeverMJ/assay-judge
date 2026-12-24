use assay_judge::check::{check, classify, markdown, summary};
use assay_judge::TempDir;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;


const PROGRAM: &str = "#!/bin/sh\n# greets; any option is an error\ncase \"$1\" in -*) echo \"greet: bad option $1\" >&2; exit 2;; esac\necho hello > \"${2:-/dev/null}\"\necho hello\n";

const TESTS: [(&str, &str); 9] = [
    ("vacuous", "greet x || true\nexit 0"),                     // never looks at the program's result
    ("skips", "exit 0"),                                        // never runs the program
    ("sigchld", "trap '' CHLD\nexec greet x >/dev/null"),         // the program starts with SIGCHLD ignored
    ("status", "greet x"),                                      // only checks that it succeeds
    ("stdout", "[ \"$(greet x)\" = hello ]"),                   // checks the output
    ("rejects", "greet -q 2>/dev/null && exit 1; exit 0"),      // a crash would do
    ("message", "greet -q 2>err; [ $? = 2 ] && grep -q \"bad option\" err"),
    ("file", "greet x out >/dev/null && [ \"$(cat out)\" = hello ]"),
    ("broken", "exit 1"),                                       // fails on the real program
];

fn quiet(_: &str) {}

fn executable(path: &Path, text: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// The stand-ins are the assay binary; in `cargo test` the running program is the test harness.
fn with_assay_binary<T>(f: impl FnOnce() -> T) -> T {
    assay_judge::set_standin_binary(env!("CARGO_BIN_EXE_assay").into());
    f()
}

#[test]
fn classification() {
    with_assay_binary(|| {
        let d = TempDir::new("assay-test-").unwrap();
        let p = d.path();
        executable(&p.join("greet"), PROGRAM);
        executable(&p.join("other/greet"), &PROGRAM.replace("hello", "hullo"));
        for (name, body) in TESTS {
            fs::write(p.join(format!("{name}.sh")), format!("#!/bin/sh\nPATH=\"$1:$PATH\"\ncd \"$(mktemp -d)\"\n{body}\n")).unwrap();
        }
        let config = json!({
            "program": p.join("greet"), "tests": TESTS.iter().map(|t| t.0).collect::<Vec<_>>(), "repeat": 1,
            "run": format!("sh {}/{{test}}.sh {{bin}}", p.display()), "timeout": 20,
            "variants": {"other": p.join("other/greet")},
        });
        let result = check(&config, &p.join("out"), 4, &quiet).unwrap();
        let rows = classify(&result);
        let row = |t: &str| rows.iter().find(|r| r.test == t).unwrap();
        assert_eq!(row("broken").baseline, "fail");
        assert_eq!(row("vacuous").standin("exit 0"), Some("pass"));
        assert!(!row("vacuous").never_ran);
        assert!(row("skips").never_ran);
        assert!(row("skips").standins.iter().all(|s| s.1 == "pass"));
        // the probe can still wait for the program, which still starts with SIGCHLD ignored
        assert_eq!(row("sigchld").probe("status"), Some("noticed"));
        assert_eq!(row("rejects").standin("exit 1"), Some("pass"));
        assert!(row("stdout").standins.iter().all(|s| s.1 == "fail"));
        assert_eq!(row("status").probe("stdout"), Some("ignored"));
        assert_eq!(row("stdout").probe("stdout"), Some("noticed"));
        assert_eq!(row("rejects").probe("crash"), Some("ignored"));
        assert_eq!(row("message").probe("crash"), Some("noticed"));
        assert_eq!(row("message").probe("exit-code"), Some("noticed"));
        assert_eq!(row("rejects").probe("stderr"), Some("ignored"));
        assert_eq!(row("message").probe("stderr"), Some("noticed"));
        assert_eq!(row("stdout").probe("crash"), Some("not exercised"));
        assert_eq!(row("file").probe("files"), Some("noticed"));
        assert_eq!(row("status").probe("files"), Some("not exercised"));
        assert_eq!(row("stdout").variant("other"), Some(false));
        assert_eq!(row("status").variant("other"), Some(true));
        let report = markdown(&result);
        assert!(report.contains("**2 tests pass with every stand-in**"), "{report}");
        assert!(report.contains("1 never started the program"), "{report}");
        let s = summary(&result);
        assert_eq!(s["never_ran_the_program"], json!(["skips"]));
        assert_eq!(s["standins_passed"]["rejects"], json!(["exit 1", "crash"]));
        assert!(report.contains("rejects every stand-in"));
        // what the probe changed, for the tests that ignored it
        assert_eq!(s["ignored_changes"]["stdout"]["status"], json!(["call 1: greet x"]));
        assert!(report.contains("- `status`, stdout: `call 1: greet x`"), "{report}");
    })
}

#[test]
fn timeouts_setup_failures_and_ignored_files() {
    with_assay_binary(|| {
        let d = TempDir::new("assay-test-").unwrap();
        let p = d.path();
        executable(&p.join("greet"), PROGRAM);
        let tests = [
            // waits for an answer that a stand-in never gives
            ("hangs", "[ \"$(greet x)\" = hello ] || sleep 10"),
            // a harness that stops before its checks when the program fails
            ("setup", "greet x >/dev/null || { echo HARNESS SETUP FAILED; exit 1; }\n[ \"$(greet x)\" = hello ]"),
            // writes a log and a file, and checks neither
            ("files", "greet x run.log >/dev/null; greet x keep >/dev/null"),
        ];
        for (name, body) in tests {
            fs::write(p.join(format!("{name}.sh")), format!("#!/bin/sh\nPATH=\"$1:$PATH\"\ncd \"$(mktemp -d)\"\n{body}\n")).unwrap();
        }
        let config = json!({
            "program": p.join("greet"), "tests": tests.iter().map(|t| t.0).collect::<Vec<_>>(), "repeat": 1,
            "run": format!("sh {}/{{test}}.sh {{bin}}", p.display()), "timeout": 2,
            "setup_failure": "HARNESS SETUP FAILED", "files_ignore": ["*.log"],
        });
        let result = check(&config, &p.join("out"), 8, &quiet).unwrap();
        let rows = classify(&result);
        let row = |t: &str| rows.iter().find(|r| r.test == t).unwrap();
        assert!(row("hangs").standins.iter().all(|s| s.1 == "timeout"), "{:?}", row("hangs").standins);
        assert_eq!(row("hangs").probe("stdout"), Some("timeout"));
        assert_eq!(row("setup").standin("exit 1"), Some("setup"));
        assert_eq!(row("setup").standin("crash"), Some("setup"));
        assert_eq!(row("setup").standin("exit 0"), Some("fail"));
        assert_eq!(row("setup").probe("status"), Some("setup"));
        let s = summary(&result);
        // neither a timeout nor a setup failure is a rejection, nor a pass
        assert_eq!(s["vacuous"], json!([]));
        assert_eq!(s["standin_timeouts"]["hangs"], json!(["exit 0", "exit 1", "crash", "echo stdin"]));
        assert_eq!(s["rejected_in_setup"]["setup"], json!(["exit 1", "crash"]));
        assert_eq!(s["ignored_changes"]["files"]["files"], json!(["keep (written by call 2: greet x keep)"]));
        let report = markdown(&result);
        assert!(report.contains("2 stand-in rejections happened in the harness's setup"), "{report}");
        assert!(report.contains("4 stand-in runs ran out of time"), "{report}");
    })
}

#[test]
fn quickstart_finds_what_its_comments_say() {
    with_assay_binary(|| {
        let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/quickstart");
        let text = fs::read_to_string(example.join("checkup.toml")).unwrap();
        let mut config = assay_judge::config_value(&text).unwrap();
        config["base"] = json!(example);
        let d = TempDir::new("assay-test-").unwrap();
        let result = check(&config, &d.path().join("out"), 4, &quiet).unwrap();
        let s = summary(&result);
        let t = assay_judge::check::text(&result, Path::new("out/checkup.md"));
        for line in [
            "6 of 6 tests pass on the accepted program.",
            "1 test passes with every stand-in, so it cannot reject any program.",
            "Never started the program (skipped itself, or ran something else):\n  large-input\n",
            "  missing-file  exit 1, crash",
            "  crashes instead of failing      1 of 1    missing-file",
            "  loses its standard output       0 of 3\n",
            "2 tests change verdict with another build:",
            "out/checkup.md",
        ] {
            assert!(t.contains(line), "{line:?} not in:\n{t}");
        }
        let strings = |v: &Value| {
            let mut x: Vec<String> = v.as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect();
            x.sort();
            x
        };
        assert_eq!(strings(&s["vacuous"]), ["large-input"]);
        assert_eq!(strings(&s["never_ran_the_program"]), ["large-input"]);
        assert_eq!(strings(&s["matched_by_a_standin"]), ["counts-lines", "missing-file"]);
        assert_eq!(strings(&s["ignored"]["crash"]), ["missing-file"]);
        assert_eq!(strings(&s["ignored"]["files"]), ["writes-output-file"]);
        let mut changes: Vec<&String> = s["verdict_changes"].as_object().unwrap().keys().collect();
        changes.sort();
        assert_eq!(changes, ["counts-repeats", "writes-output-file"]);
    })
}
