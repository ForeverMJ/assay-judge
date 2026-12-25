//! The command line as users and CI call it.
use std::path::Path;
use std::process::Command;

fn assay() -> Command {
    Command::new(env!("CARGO_BIN_EXE_assay"))
}

#[test]
fn relative_out_and_fail_on() {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/quickstart/checkup.toml");
    let d = assay_judge::TempDir::new("assay-cli-").unwrap();
    // a relative --out, as the GitHub Action passes it: tests run elsewhere, so it must be resolved first
    let ok = assay().arg("check").arg(&example).args(["--out", "rel"]).current_dir(d.path()).output().unwrap();
    assert!(ok.status.success(), "{}", String::from_utf8_lossy(&ok.stderr));
    let summary: serde_json::Value = serde_json::from_slice(&ok.stdout).unwrap();
    assert_eq!(summary["vacuous"], serde_json::json!(["large-input"]));
    assert!(d.path().join("rel/checkup.md").is_file());

    let strict = assay().arg("check").arg(&example).args(["--out", "strict", "--fail-on", "vacuous"])
        .current_dir(d.path()).env_remove("GITHUB_ACTIONS").output().unwrap();
    assert_eq!(strict.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&strict.stderr).contains("assay: 1 test passes with every stand-in: large-input"));
}

#[test]
fn options_without_a_config() {
    let d = assay_judge::TempDir::new("assay-cli-").unwrap();
    let out = assay()
        .args(["check", "--program", "/usr/bin/true", "--run", "sh -c '{bin}/true'", "--test", "t", "--repeat", "1", "--out"])
        .arg(d.path().join("o"))
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let summary: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    // `true` exits 0 like the `exit 0` stand-in, and the test looks at nothing else
    assert_eq!(summary["matched_by_a_standin"], serde_json::json!(["t"]));
    assert_eq!(summary["standins_the_suite_accepts"], serde_json::json!(["exit 0", "echo stdin"]));
}

#[test]
fn program_keeps_the_name_of_its_link() {
    // a link named `hello` to a program that acts on the name it is called by, like a multicall binary
    use std::os::unix::fs::PermissionsExt;
    let d = assay_judge::TempDir::new("assay-cli-").unwrap();
    let multicall = d.path().join("multicall");
    std::fs::write(&multicall, "#!/bin/sh\n[ \"${0##*/}\" = hello ] && echo hi\n").unwrap();
    std::fs::set_permissions(&multicall, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::os::unix::fs::symlink(&multicall, d.path().join("hello")).unwrap();
    let out = assay()
        .args(["check", "--run", "sh -c '[ \"$({bin}/hello)\" = hi ]'", "--test", "t", "--repeat", "1", "--program"])
        .arg(d.path().join("hello"))
        .arg("--out")
        .arg(d.path().join("o"))
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn missing_run_command_is_a_usage_error() {
    let out = assay().args(["check", "--program", "/bin/true", "--test", "t", "--out", "/nonexistent"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("run"));
}

#[test]
fn version() {
    let out = assay().arg("--version").output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), format!("assay {}", env!("CARGO_PKG_VERSION")));
}

/// The probes start the real program as it was started: by the name of the link it was called
/// through, with SIGPIPE still ignored. `sh -c 'echo $0'` prints the name it was called by.
#[cfg(target_os = "linux")]
#[test]
fn probes_keep_the_name_and_the_ignored_sigpipe() {
    let d = assay_judge::TempDir::new("assay-cli-").unwrap();
    let p = d.path();
    std::fs::write(p.join("alias.sh"), "cd \"$(mktemp -d)\"\nln -s \"$1/sh\" ./other\n[ \"$(./other -c 'echo $0')\" = ./other ]\n").unwrap();
    std::fs::write(
        p.join("pipe.sh"),
        "trap '' PIPE\nm=$(\"$1/sh\" -c 'grep ^SigIgn: /proc/self/status' | awk '{print $2}')\n[ $(( 0x$m & 0x1000 )) -ne 0 ]\n",
    )
    .unwrap();
    let out = assay()
        .args(["check", "--program", "/bin/sh", "--run", "sh {test}.sh {bin}", "--test", "alias", "--test", "pipe"])
        .args(["--repeat", "1", "--probe", "status", "--command-memory", "none", "--out", "o"])
        .current_dir(p)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let summary: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(summary["probes"], serde_json::json!(["status"]));
    // neither test looks at the exit status, so both ignore the status probe; with the wrong name or
    // SIGPIPE back to its default the wrapper alone would have broken them (n/a), and none would count
    assert_eq!(summary["exercised"]["status"], 2, "{summary}");
    assert_eq!(summary["ignored"]["status"], serde_json::json!(["alias", "pipe"]));
}

/// A person at a terminal gets text; a pipe, or --json, gets the JSON summary.
#[cfg(target_os = "linux")]
#[test]
fn text_at_a_terminal() {
    if Command::new("script").arg("--version").output().is_err() {
        return; // util-linux script gives the command a terminal
    }
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/quickstart/checkup.toml");
    let d = assay_judge::TempDir::new("assay-cli-").unwrap();
    let at_terminal = |extra: &str| {
        let command = format!("{} check {} --out out {extra} 2>/dev/null", env!("CARGO_BIN_EXE_assay"), example.display());
        let o = Command::new("script").args(["-q", "-e", "-c", &command, "/dev/null"]).current_dir(d.path()).output().unwrap();
        assert!(o.status.success());
        String::from_utf8_lossy(&o.stdout).replace("\r\n", "\n")
    };
    let t = at_terminal("");
    assert!(t.starts_with("Checkup: quickstart"), "{t}");
    assert!(t.contains("1 test passes with every stand-in"), "{t}");
    let j = at_terminal("--json");
    let summary: serde_json::Value = serde_json::from_str(j.trim()).unwrap();
    assert_eq!(summary["vacuous"], serde_json::json!(["large-input"]));
}

/// `assay init` on a copy of the quickstart: same program and tests as the hand-written config.
#[test]
fn init_writes_a_config_that_checks() {
    let d = assay_judge::TempDir::new("assay-cli-").unwrap();
    let qs = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/quickstart");
    let p = d.path().join("qs");
    let ok = Command::new("cp").arg("-r").arg(&qs).arg(&p).status().unwrap();
    assert!(ok.success());
    std::fs::remove_file(p.join("checkup.toml")).unwrap();
    let o = assay().arg("init").arg(&p).output().unwrap();
    let said = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "{said}{}", String::from_utf8_lossy(&o.stderr));
    assert!(said.contains("counts-lines: passes, and starts the program from {bin}"), "{said}");
    assert!(said.contains("large-input: passes WITHOUT starting the program"), "{said}");
    assert!(!said.contains("common.sh:2"), "PATH=\"$1:$PATH\" puts {{bin}} first, it is not a cause: {said}");
    let config = assay_judge::config_value(&std::fs::read_to_string(p.join("checkup.toml")).unwrap()).unwrap();
    assert_eq!(config["program"], "myuniq"); // named in the tests, unlike myuniq-rewrite
    let tests: Vec<&str> = config["tests"].as_array().unwrap().iter().map(|t| t.as_str().unwrap()).collect();
    assert!(!tests.contains(&"common"), "a sourced helper is not a test: {tests:?}");
    assert_eq!(tests.len(), 6);
    // a second init leaves the config alone
    assert_eq!(assay().arg("init").arg(&p).output().unwrap().status.code(), Some(2));
    let c = assay().arg("check").arg(p.join("checkup.toml")).args(["--out"]).arg(d.path().join("out")).output().unwrap();
    let summary: serde_json::Value = serde_json::from_slice(&c.stdout).unwrap();
    assert_eq!(summary["vacuous"], serde_json::json!(["large-input"]));
}

/// Tests listed under [known] do not fail a run; a listed test with nothing found is reported as stale.
#[test]
fn known_findings_do_not_fail_the_run() {
    let d = assay_judge::TempDir::new("assay-cli-").unwrap();
    let qs = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/quickstart");
    let p = d.path().join("qs");
    assert!(Command::new("cp").arg("-r").arg(&qs).arg(&p).status().unwrap().success());
    let config = p.join("checkup.toml");
    let run = |out: &str| assay().arg("check").arg(&config).args(["--fail-on", "vacuous", "--out"]).arg(d.path().join(out)).output().unwrap();
    assert_eq!(run("a").status.code(), Some(1));
    let mut text = std::fs::read_to_string(&config).unwrap();
    text.push_str("\n[known]\nlarge-input = \"needs a 1 GB fixture\"\ngone = \"a test that was removed\"\n");
    std::fs::write(&config, &text).unwrap();
    let o = run("b");
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
    let summary: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(summary["vacuous"], serde_json::json!(["large-input"])); // still reported
    assert_eq!(summary["known_but_clean"], serde_json::json!(["gone"]));
    std::fs::write(&config, text.replace("\"a test that was removed\"", "3")).unwrap();
    let o = run("c");
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("[known]"));
}

#[test]
fn init_explains_what_it_cannot_guess() {
    let d = assay_judge::TempDir::new("assay-cli-").unwrap();
    let p = d.path();
    std::fs::create_dir(p.join("tests")).unwrap();
    std::fs::write(p.join("tests/a.sh"), "true\n").unwrap();
    let o = assay().arg("init").arg(p).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("found no executable"));
    for name in ["one", "two"] {
        let f = p.join(name);
        std::fs::write(&f, "#!/bin/sh\n").unwrap();
        Command::new("chmod").arg("+x").arg(&f).status().unwrap();
    }
    let o = assay().arg("init").arg(p).output().unwrap();
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("several executables could be the program") && e.contains("--program"), "{e}");
    let o = assay().arg("init").arg(p).args(["--program", "two", "--no-try"]).output().unwrap();
    assert!(o.status.success());
}

/// Tests whose helper puts its own folder first on PATH run another copy of the program; init says where.
#[test]
fn init_points_at_the_lines_that_set_path() {
    let d = assay_judge::TempDir::new("assay-cli-").unwrap();
    let p = d.path();
    std::fs::create_dir_all(p.join("tests/libexec")).unwrap();
    for f in [p.join("greet"), p.join("tests/libexec/greet")] {
        std::fs::write(&f, "#!/bin/sh\necho hello\n").unwrap();
        Command::new("chmod").arg("+x").arg(&f).status().unwrap();
    }
    std::fs::write(p.join("tests/helper.bash"), "PATH=\"$(dirname \"$0\")/libexec:$PATH\"\n").unwrap();
    std::fs::write(p.join("tests/hello.sh"), ". \"$(dirname \"$0\")/helper.bash\"\ngreet | grep -q hello\n").unwrap();
    let o = assay().arg("init").arg(p).args(["--program", "greet"]).output().unwrap();
    let said = String::from_utf8_lossy(&o.stdout);
    assert!(said.contains("hello: passes WITHOUT starting the program"), "{said}");
    assert!(said.contains("tests/helper.bash:1: PATH="), "{said}");
}

/// pytest tests that call the program by name, where pytest is installed.
#[test]
fn init_finds_pytest_tests() {
    if !Command::new("python3").args(["-m", "pytest", "--version"]).output().is_ok_and(|o| o.status.success()) {
        return;
    }
    let d = assay_judge::TempDir::new("assay-cli-").unwrap();
    let p = d.path();
    std::fs::create_dir(p.join("tests")).unwrap();
    std::fs::write(p.join("greet"), "#!/bin/sh\necho hello\n").unwrap();
    Command::new("chmod").arg("+x").arg(p.join("greet")).status().unwrap();
    std::fs::write(
        p.join("tests/test_greet.py"),
        "import subprocess\n\ndef test_says_hello():\n    assert subprocess.run(['greet'], capture_output=True, text=True).stdout == 'hello\\n'\n\n\
         def test_runs():\n    subprocess.run(['greet'])\n",
    )
    .unwrap();
    let o = assay().arg("init").arg(p).output().unwrap();
    let said = String::from_utf8_lossy(&o.stdout);
    assert!(said.contains("pytest tests") && said.contains("test_says_hello: passes"), "{said}");
    let c = assay().arg("check").arg(p.join("checkup.toml")).args(["--out"]).arg(p.join("out")).output().unwrap();
    let summary: serde_json::Value = serde_json::from_slice(&c.stdout).unwrap();
    assert_eq!(summary["vacuous"], serde_json::json!(["tests/test_greet.py::test_runs"]));
}
