//! `assay init`: look at a project, guess the program and how one of its tests is run, write a
//! `checkup.toml`, and try the first tests on the program.
//!
//! Every guess is written down as a comment in the config, so a wrong one is easy to fix by hand.
use crate::exec::{execute, tail};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// The folders tests usually live in.
const TEST_DIRS: [&str; 4] = ["tests", "test", "t", "testsuite"];
/// Where a built program usually is, besides the project's own folder.
const BUILD_DIRS: [&str; 7] = ["target/debug", "target/release", "build", "bin", "out", "dist", "_build"];
/// Executables that are part of a build, not the program under test.
const NOT_PROGRAMS: [&str; 12] =
    ["configure", "install.sh", "gradlew", "mvnw", "bootstrap", "autogen.sh", "build.sh", "Makefile", "setup.py", "run-tests", "runtests", "test.sh"];

pub struct Plan {
    /// The config to write.
    pub toml: String,
    pub program: String,
    pub kind: &'static str,
    pub tests: usize,
}

fn executable(p: &Path) -> bool {
    fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

fn relative(base: &Path, p: &Path) -> String {
    p.strip_prefix(base).unwrap_or(p).to_string_lossy().into_owned()
}

fn files_in(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
    v.sort();
    v
}

/// Executables that could be the program: in the project's folder and its usual build folders.
fn candidates(base: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for d in std::iter::once(".").chain(BUILD_DIRS) {
        for p in files_in(&base.join(d)) {
            let name = p.file_name().unwrap().to_string_lossy();
            let skip = name.starts_with('.')
                || NOT_PROGRAMS.contains(&name.as_ref())
                || [".so", ".dylib", ".d", ".a", ".o", ".rlib", ".dll"].iter().any(|e| name.ends_with(e));
            if !skip && executable(&p) {
                found.push(p);
            }
        }
    }
    found
}

/// How often `name` appears as a word in these files.
fn mentions(name: &str, files: &[PathBuf]) -> usize {
    let re = match regex::Regex::new(&format!(r"(^|[^\w.-]){}($|[^\w.-])", regex::escape(name))) {
        Ok(r) => r,
        Err(_) => return 0,
    };
    files.iter().filter_map(|f| fs::read_to_string(f).ok()).map(|t| re.find_iter(&t).count()).sum()
}

/// A way the project's tests are laid out.
struct Layout {
    kind: &'static str,
    dir: PathBuf,
    files: Vec<PathBuf>,
}

/// Test files by kind, in each usual test folder.
fn layouts(base: &Path) -> Vec<Layout> {
    let mut out = Vec::new();
    for d in TEST_DIRS {
        let dir = base.join(d);
        if !dir.is_dir() {
            continue;
        }
        let files = files_in(&dir);
        let with = |f: &dyn Fn(&str) -> bool| -> Vec<PathBuf> {
            files.iter().filter(|p| f(&p.file_name().unwrap().to_string_lossy())).cloned().collect()
        };
        let bats = with(&|n| n.ends_with(".bats"));
        if !bats.is_empty() {
            out.push(Layout { kind: "bats", dir: dir.clone(), files: bats });
        }
        let mut py = with(&|n| n.ends_with(".py") && (n.starts_with("test_") || n.ends_with("_test.py")));
        for sub in fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
            py.extend(files_in(&sub).into_iter().filter(|p| {
                let n = p.file_name().unwrap().to_string_lossy();
                n.ends_with(".py") && (n.starts_with("test_") || n.ends_with("_test.py"))
            }));
        }
        if !py.is_empty() {
            out.push(Layout { kind: "pytest", dir: dir.clone(), files: py });
        }
        let sh = with(&|n| n.ends_with(".sh"));
        // a script another script sources is a helper, not a test
        let texts: Vec<String> = sh.iter().map(|p| fs::read_to_string(p).unwrap_or_default()).collect();
        let tests: Vec<PathBuf> = sh
            .iter()
            .filter(|p| {
                let name = regex::escape(&p.file_name().unwrap().to_string_lossy());
                let sourced = regex::Regex::new(&format!(r"(^|[;&|\s])(\.|source)\s+.*{name}\b")).unwrap();
                !texts.iter().any(|t| t.lines().any(|l| sourced.is_match(l)))
            })
            .cloned()
            .collect();
        if !tests.is_empty() {
            out.push(Layout { kind: "shell", dir: dir.clone(), files: tests });
        }
    }
    out
}

/// The interpreter most of these scripts name on their first line.
fn interpreter(files: &[PathBuf]) -> &'static str {
    let bash = files
        .iter()
        .filter(|f| fs::read_to_string(f).ok().and_then(|t| t.lines().next().map(|l| l.starts_with("#!") && l.contains("bash"))).unwrap_or(false))
        .count();
    if bash * 2 > files.len() { "bash" } else { "sh" }
}

fn toml_string(s: &str) -> String {
    serde_json::to_string(s).unwrap() // a JSON string is a valid TOML basic string
}

/// Look at `base` and write down a config, or say why not.
pub fn plan(base: &Path, program: Option<&Path>) -> Result<Plan, String> {
    let all = layouts(base);
    let test_files: Vec<PathBuf> = all.iter().flat_map(|l| l.files.clone()).collect();
    let why_program: String;
    let program = match program {
        Some(p) => {
            let p = if p.is_absolute() { p.to_path_buf() } else { base.join(p) };
            if !executable(&p) {
                return Err(format!("{} is not an executable file", p.display()));
            }
            why_program = "given with --program".into();
            p
        }
        None => {
            let mut ranked: Vec<(usize, PathBuf)> = candidates(base)
                .into_iter()
                .map(|p| (mentions(&p.file_name().unwrap().to_string_lossy(), &test_files), p))
                .collect();
            ranked.sort_by(|a, b| b.0.cmp(&a.0));
            match ranked.as_slice() {
                [] => return Err(no_program(base)),
                [(n, p)] => {
                    why_program = format!("the only executable found; the tests name it {n} times");
                    p.clone()
                }
                [(n, p), (m, _), ..] if n > m => {
                    why_program = format!("named {n} times in the tests, more than any other executable");
                    p.clone()
                }
                _ => {
                    let names: Vec<String> = ranked.iter().take(8).map(|(_, p)| relative(base, p)).collect();
                    return Err(format!(
                        "several executables could be the program: {}. Pass the right one with --program.",
                        names.join(", ")
                    ));
                }
            }
        }
    };
    let name = program.file_name().unwrap().to_string_lossy().into_owned();
    // prefer the layout whose tests name the program
    let layout = all
        .iter()
        .max_by_key(|l| (mentions(&name, &l.files) > 0, l.files.len()))
        .ok_or_else(|| no_tests(base))?;
    let dir = relative(base, &layout.dir);
    let stem = |p: &PathBuf, ext: &str| p.file_name().unwrap().to_string_lossy().trim_end_matches(ext).to_string();
    let (tests_lines, run, count) = match layout.kind {
        "shell" => {
            let names: Vec<String> = layout.files.iter().map(|p| stem(p, ".sh")).collect();
            let shell = interpreter(&layout.files);
            // scripts that read $1 get the program's folder there too, as the quickstart's do
            let takes_arg = layout.files.iter().any(|f| fs::read_to_string(f).is_ok_and(|t| t.contains("$1") || t.contains("${1")));
            let run = format!(
                "sh -c 'PATH=\"$1:$PATH\" exec {shell} \"$2\"{}' _ {{bin}} {dir}/{{test}}.sh",
                if takes_arg { " \"$1\"" } else { "" }
            );
            (format!("tests = {}", serde_json::to_string(&names).unwrap()), run, names.len())
        }
        "bats" => {
            let names: Vec<String> = layout.files.iter().map(|p| stem(p, ".bats")).collect();
            let run = format!("sh -c 'PATH=\"$1:$PATH\" exec bats \"$2\"' _ {{bin}} {dir}/{{test}}.bats");
            (format!("tests = {}", serde_json::to_string(&names).unwrap()), run, names.len())
        }
        _ => {
            let python = if base.join(".venv/bin/python").exists() { ".venv/bin/python" } else { "python3" };
            let list = format!("sh -c '{python} -m pytest --collect-only -q {dir} 2>/dev/null | grep ::'");
            let run = format!("sh -c 'PATH=\"$1:$PATH\" exec {python} -m pytest -q -p no:cacheprovider \"$2\"' _ {{bin}} {{test}}");
            (format!("tests_command = {}", toml_string(&list)), run, 0)
        }
    };
    let mentioned = mentions(&name, &layout.files);
    let mut toml = String::new();
    toml.push_str("# Written by `assay init`. Check each line: the comments say what was guessed and why.\n");
    toml.push_str(&format!("# Program: {why_program}.\n"));
    toml.push_str(&format!("program = {}\n", toml_string(&relative(base, &program))));
    toml.push_str(&format!(
        "# Tests: {} {} in {dir}/{}.\n",
        layout.files.len(),
        match layout.kind {
            "shell" => "shell scripts",
            "bats" => "bats files",
            _ => "pytest files",
        },
        if mentioned == 0 { format!("; none of them names {name}, so check that they run it") } else { String::new() }
    ));
    toml.push_str(&tests_lines);
    toml.push('\n');
    toml.push_str("# Run: the tests find the program by name, first on PATH. If they use a fixed path instead,\n");
    toml.push_str("# change the tests or this line so that they use {bin}/");
    toml.push_str(&name);
    toml.push_str(".\n");
    toml.push_str(&format!("run = {}\n", toml_string(&run)));
    toml.push_str("timeout = 60\n");
    toml.push_str("# Optional: files_ignore = [\"*.log\"], setup_failure = \"regex\", probes = [...], [variants]. See the README.\n");
    Ok(Plan { toml, program: relative(base, &program), kind: layout.kind, tests: count })
}

fn no_program(base: &Path) -> String {
    format!(
        "found no executable in {} or in {}; build the program first, or pass it with --program",
        base.display(),
        BUILD_DIRS.join(", ")
    )
}

fn no_tests(base: &Path) -> String {
    let rust = base.join("Cargo.toml").exists() && base.join("tests").is_dir();
    let mut m = format!(
        "found no shell, bats or pytest tests in {}/{{{}}}",
        base.display(),
        TEST_DIRS.join(",")
    );
    if rust {
        m.push_str(
            ". Rust integration tests that find the binary with env!(\"CARGO_BIN_EXE_...\") have its path built in, \
             so it cannot be swapped; tests that read the path at run time can be run with \
             `run = \"env MYTOOL={bin}/mytool cargo test --test cli -- --exact {test}\"` (docs/agents.md)",
        );
    }
    m
}

/// Lines in the test folders that set PATH: one that puts another folder first, or replaces PATH,
/// makes the tests find some other copy of the program than the one in {bin}.
pub fn path_changes(base: &Path) -> Vec<String> {
    let re = regex::Regex::new(r"(^|[;&|]\s*)(export\s+)?PATH=").unwrap();
    let from_caller = regex::Regex::new(r#"PATH=["']?\$\{?1\}?:"#).unwrap();
    // helpers (files that are not tests) first: what they do, every test does
    let tests: Vec<PathBuf> = layouts(base).into_iter().flat_map(|l| l.files).collect();
    let mut files: Vec<PathBuf> = TEST_DIRS.iter().flat_map(|d| files_in(&base.join(d))).collect();
    files.sort_by_key(|f| tests.contains(f));
    let mut out = Vec::new();
    {
        for f in files {
            let Ok(text) = fs::read_to_string(&f) else { continue };
            for (i, line) in text.lines().enumerate() {
                let l = line.trim();
                // PATH="$1:$PATH" puts the folder the caller passed first: that is {bin} when `run` passes it
                if !l.starts_with('#') && re.is_match(l) && !from_caller.is_match(l) {
                    out.push(format!("{}:{}: {}", relative(base, &f), i + 1, l.chars().take(100).collect::<String>()));
                }
            }
        }
    }
    out
}

pub struct Tried {
    pub test: String,
    pub passed: bool,
    /// Whether the test started the program from {bin}: a test that uses a fixed path cannot be checked.
    pub started: bool,
    pub log: String,
}

/// Run the first few tests on the program, wrapped by a probe that changes nothing but notes each start.
pub fn try_first(base: &Path, config: &serde_json::Value, how_many: usize) -> Result<Vec<Tried>, String> {
    let timeout = config["timeout"].as_f64().unwrap_or(60.0);
    let tests = crate::check::tests_of(config, base, timeout)?;
    if tests.is_empty() {
        return Err("the tests command printed no test names".into());
    }
    let program = base.join(config["program"].as_str().unwrap_or(""));
    let name = program.file_name().ok_or("no program name")?.to_owned();
    let link = |from: &Path, to: &Path| fs::hard_link(from, to).or_else(|_| fs::copy(from, to).map(|_| ())).map_err(|e| e.to_string());
    let me = crate::standin_binary()?;
    let run = config["run"].as_str().unwrap_or("");
    let mut out = Vec::new();
    for t in tests.iter().take(how_many) {
        let d = crate::TempDir::new("assay-init-")?;
        let bin = d.path().join("bin");
        let hidden = bin.join(".assay");
        fs::create_dir_all(hidden.join("real")).map_err(|e| e.to_string())?;
        link(&program, &hidden.join("real").join(&name))?;
        fs::write(hidden.join("mode"), format!("{}\nprobe through\n", crate::probe::MARK)).map_err(|e| e.to_string())?;
        link(&me, &bin.join(&name))?;
        let b = bin.display().to_string();
        let r = execute(run, timeout, Some(base), &[("bin", &b), ("test", t)]);
        out.push(Tried { test: t.clone(), passed: r.code == Some(0), started: hidden.join("calls").exists(), log: tail(&r.log, 600) });
    }
    Ok(out)
}
