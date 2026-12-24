use assay_judge::{audit, check, config_value, init, probe, python, report};
use clap::{Args, Parser, Subcommand};
use serde_json::{json, Value};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::exit;

#[derive(Parser)]
#[command(name = "assay", version, about = "Find the tests that would accept a broken program, and measure what a judge fails to notice.")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Find the tests that would also accept a broken program. Give a TOML config, or the options, or both (options win).
    Check(CheckArgs),
    /// Measure how many single-point changes to the accepted source the judge misses.
    Audit(AuditArgs),
    /// Look at a project, write a checkup.toml for it, and try the first tests on the program.
    Init(InitArgs),
    /// Build step for Python sources: write bytes that are equal when two sources compile to the same code.
    NormalizePython { source: PathBuf, output: PathBuf },
}

#[derive(Args)]
struct CheckArgs {
    /// TOML file naming the program, the tests and how to run one
    config: Option<PathBuf>,
    /// Folder for checkup.md and check.json
    #[arg(long)]
    out: PathBuf,
    /// The accepted program
    #[arg(long)]
    program: Option<String>,
    /// Command running one test; exit 0 = pass; {test} is the test, {bin} a folder holding the program under its own name
    #[arg(long)]
    run: Option<String>,
    /// A test name; repeatable
    #[arg(long = "test", value_name = "NAME")]
    tests: Vec<String>,
    /// Command printing the test names, one per line
    #[arg(long)]
    tests_command: Option<String>,
    /// Another build of the program to compare; repeatable
    #[arg(long = "variant", value_name = "NAME=PATH")]
    variants: Vec<String>,
    /// Seconds per test run (default 60)
    #[arg(long)]
    timeout: Option<f64>,
    /// Runs on the accepted program per test (default 2)
    #[arg(long)]
    repeat: Option<u64>,
    /// Run only this probe (stdout, stderr, status, exit-code, crash, files); repeatable
    #[arg(long = "probe", value_name = "PROBE")]
    probes: Vec<String>,
    /// Address-space ceiling per test command in GiB, or 'none' (default 4)
    #[arg(long, value_name = "GIB")]
    command_memory: Option<String>,
    #[arg(long, default_value_t = 4)]
    jobs: usize,
    /// Exit 1 when there are vacuous tests (vacuous), or also stand-ins the whole suite accepts (suite)
    #[arg(long, value_parser = ["none", "vacuous", "suite"], default_value = "none")]
    fail_on: String,
    /// Print the JSON summary even at a terminal (it is printed whenever stdout is not one)
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct InitArgs {
    /// The project's folder
    #[arg(default_value = ".")]
    dir: PathBuf,
    /// The program under test, if it cannot be guessed
    #[arg(long)]
    program: Option<PathBuf>,
    /// Replace an existing checkup.toml
    #[arg(long)]
    force: bool,
    /// Write the config without trying any test
    #[arg(long)]
    no_try: bool,
}

#[derive(Args)]
struct AuditArgs {
    /// TOML file naming the source, the build and the judges
    config: PathBuf,
    #[arg(long)]
    out: PathBuf,
    #[arg(long, default_value_t = 4)]
    jobs: usize,
    /// Test a random sample of this many mutants
    #[arg(long)]
    limit: Option<usize>,
    #[arg(long, default_value_t = 0)]
    seed: u64,
    /// Only mutate this function; repeatable
    #[arg(long = "function")]
    functions: Vec<String>,
    /// Only retest mutants an earlier audit accepted
    #[arg(long, value_name = "DIR")]
    survivors_of: Option<PathBuf>,
    /// Memory ceiling for the whole run, through systemd-run ('none' to disable)
    #[arg(long, default_value = "8G")]
    memory: String,
    /// Print the JSON summary even at a terminal (it is printed whenever stdout is not one)
    #[arg(long)]
    json: bool,
}

fn progress(message: &str) {
    eprintln!("{message}");
}

fn fail(what: &str, e: impl std::fmt::Display) -> ! {
    eprintln!("{what}: {e}");
    exit(1)
}

fn read_config(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| fail(&path.display().to_string(), e));
    config_value(&text).unwrap_or_else(|e| fail(&path.display().to_string(), e))
}

fn usage(message: &str) -> ! {
    eprintln!("error: {message}");
    exit(2)
}

fn run_check(a: CheckArgs) {
    let mut config = match &a.config {
        Some(path) => {
            let mut c = read_config(path);
            // paths and commands in a config are relative to its folder
            let folder = std::fs::canonicalize(path).unwrap().parent().unwrap().display().to_string();
            if c.get("base").is_none() {
                c["base"] = json!(folder);
            }
            c
        }
        None => json!({}),
    };
    if let Some(p) = a.program {
        config["program"] = json!(p);
    }
    if let Some(r) = a.run {
        config["run"] = json!(r);
    }
    if !a.tests.is_empty() {
        config["tests"] = json!(a.tests);
    }
    if let Some(t) = a.tests_command {
        config["tests_command"] = json!(t);
    }
    if let Some(t) = a.timeout {
        config["timeout"] = json!(t);
    }
    if let Some(r) = a.repeat {
        config["repeat"] = json!(r);
    }
    if !a.probes.is_empty() {
        config["probes"] = json!(a.probes);
    }
    if let Some(m) = a.command_memory {
        config["command_memory_gib"] = match m.parse::<f64>() {
            Ok(gib) => json!(gib),
            Err(_) => json!(m),
        };
    }
    for v in &a.variants {
        let Some((name, path)) = v.split_once('=').filter(|(_, p)| !p.is_empty()) else {
            usage(&format!("--variant needs NAME=PATH, got {v:?}"))
        };
        if !config["variants"].is_object() {
            config["variants"] = json!({});
        }
        config["variants"][name] = json!(path);
    }
    let mut missing: Vec<&str> = ["program", "run"].into_iter().filter(|k| config.get(*k).is_none()).collect();
    if config.get("tests").is_none() && config.get("tests_command").is_none() {
        missing.push("--test or --tests-command");
    }
    if !missing.is_empty() {
        usage(&format!("need a program, a run command and tests ({})", missing.join(", ")));
    }
    let result = check::check(&config, &a.out, a.jobs, &progress).unwrap_or_else(|e| fail("checkup aborted", e));
    let report = a.out.join("checkup.md");
    std::fs::write(&report, check::markdown(&result)).unwrap_or_else(|e| fail(&report.display().to_string(), e));
    let mut summary = check::summary(&result);
    summary["report"] = json!(report.display().to_string());
    if wants_json(a.json) {
        println!("{summary}");
    } else {
        print!("{}", check::text(&result, &report));
    }
    let names = |key: &str| -> Vec<String> {
        summary[key].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect()
    };
    let mut problems = Vec::new();
    // tests under [known] have been looked at: they do not fail a run
    let known = summary["known"].as_object().cloned().unwrap_or_default();
    let vacuous: Vec<String> = names("vacuous").into_iter().filter(|t| !known.contains_key(t)).collect();
    if a.fail_on != "none" && !vacuous.is_empty() {
        problems.push(format!("{} with every stand-in: {}", plural(vacuous.len()), vacuous.join(", ")));
    }
    let accepted = names("standins_the_suite_accepts");
    if a.fail_on == "suite" && !accepted.is_empty() {
        problems.push(format!("the whole suite accepts the stand-in {}", accepted.join(", ")));
    }
    let github = std::env::var("GITHUB_ACTIONS").is_ok_and(|v| v == "true");
    for p in &problems {
        if github {
            eprintln!("::error title=assay-judge::{p}");
        } else {
            eprintln!("assay: {p}");
        }
    }
    if !problems.is_empty() {
        exit(1);
    }
}

fn plural(n: usize) -> String {
    if n == 1 { "1 test passes".into() } else { format!("{n} tests pass") }
}

fn run_audit(a: AuditArgs, raw: &[String]) {
    if a.memory != "none" && std::env::var_os("ASSAY_SCOPED").is_none() {
        let found = std::process::Command::new("systemd-run").arg("--version").output().is_ok();
        if !found {
            usage("systemd-run is needed to enforce --memory; pass --memory none to run without a ceiling");
        }
        let me = std::env::current_exe().unwrap_or_else(|e| fail("cannot find the assay binary", e));
        let e = std::process::Command::new("systemd-run")
            .args(["--user", "--scope", "-q", "-p", &format!("MemoryMax={}", a.memory), "-p", "MemorySwapMax=0"])
            .args(["-p", "OOMPolicy=continue", "nice", "-n", "10"])
            .arg(me)
            .arg("audit")
            .args(raw)
            .env("ASSAY_SCOPED", "1")
            .exec();
        fail("cannot run systemd-run", e);
    }
    let config = read_config(&a.config);
    let options = audit::Options {
        jobs: a.jobs,
        limit: a.limit,
        seed: a.seed,
        functions: (!a.functions.is_empty()).then_some(a.functions),
        survivors: a.survivors_of,
        progress: &progress,
    };
    let result = audit::audit(&config, &a.out, &options).unwrap_or_else(|e| fail("audit aborted", e));
    let path = a.out.join("report.md");
    std::fs::write(&path, report::markdown(&result)).unwrap_or_else(|e| fail(&path.display().to_string(), e));
    if !wants_json(a.json) {
        print!("{}", report::text(&result, &path));
        return;
    }
    let s = report::summarize(&result);
    println!(
        "{}",
        json!({"distinct": s.distinct, "caught": s.caught, "accepted": s.survived.len(),
               "statuses": s.statuses, "report": path.display().to_string()})
    );
}

/// JSON for scripts and agents, text for a person: stdout at a terminal gets text unless --json.
fn wants_json(flag: bool) -> bool {
    use std::io::IsTerminal;
    flag || !std::io::stdout().is_terminal()
}

fn run_init(a: InitArgs) {
    let base = std::fs::canonicalize(&a.dir).unwrap_or_else(|e| fail(&a.dir.display().to_string(), e));
    let path = base.join("checkup.toml");
    if path.exists() && !a.force {
        usage(&format!("{} exists; pass --force to replace it", path.display()));
    }
    let plan = init::plan(&base, a.program.as_deref()).unwrap_or_else(|e| fail("assay init", e));
    std::fs::write(&path, &plan.toml).unwrap_or_else(|e| fail(&path.display().to_string(), e));
    println!("Wrote {}: program {}, {} tests.", path.display(), plan.program, plan.kind);
    if a.no_try {
        return;
    }
    let mut config = config_value(&plan.toml).unwrap_or_else(|e| fail("the written config", e));
    config["base"] = json!(base.display().to_string());
    match init::try_first(&base, &config, 3) {
        Err(e) => println!("Could not try the tests: {e}\nFix the config and run it again with --force, or edit it by hand."),
        Ok(results) => {
            for r in &results {
                let how = match (r.passed, r.started) {
                    (true, true) => "passes, and starts the program from {bin}",
                    (true, false) => "passes WITHOUT starting the program from {bin}",
                    (false, _) => "FAILS on the program",
                };
                println!("  {}: {how}", r.test);
                if !r.passed {
                    for line in r.log.lines().rev().take(8).collect::<Vec<_>>().into_iter().rev() {
                        println!("      {line}");
                    }
                }
            }
            if results.iter().all(|r| r.passed && r.started) {
                println!("Next: assay check {} --out checkup", path.display());
            } else if results.iter().any(|r| !r.passed) {
                println!("A test that fails on the program usually means the run command finds a different program,");
                println!("or the tests need to run from another folder. Fix `run` in the config and try again.");
            } else {
                println!("A test that passes without starting the program from {{bin}} either skips itself or runs the");
                println!("program by a fixed path. If all of them do, make the tests use {{bin}} (see `run` in the config).");
                let lines = init::path_changes(&base);
                if !lines.is_empty() {
                    println!("These lines in the tests set PATH, and may put another copy of the program before {{bin}}:");
                    for l in lines.iter().take(6) {
                        println!("  {l}");
                    }
                    if lines.len() > 6 {
                        println!("  and {} more", lines.len() - 6);
                    }
                }
            }
        }
    }
}

fn main() {
    if let Some((dir, mode)) = probe::installed() {
        probe::run(&dir, &mode); // this process stands in for the program under test
    }
    let mut argv: Vec<String> = std::env::args().collect();
    // `assay CONFIG --out DIR` from the first releases means an audit
    if argv.len() > 1 && !argv[1].starts_with('-') && !["check", "audit", "init", "normalize-python", "help"].contains(&argv[1].as_str()) {
        argv.insert(1, "audit".into());
    }
    let cli = Cli::parse_from(&argv);
    match cli.command {
        Command::Check(a) => run_check(a),
        Command::Audit(a) => run_audit(a, &argv[2..]),
        Command::Init(a) => run_init(a),
        Command::NormalizePython { source, output } => {
            python::normalize(&source, &output).unwrap_or_else(|e| fail("normalize-python", e))
        }
    }
}
