//! What `assay check` puts in the program's place. The assay binary itself is linked into the test's
//! bin folder under the program's name, with `.assay/mode` next to it saying what to be:
//!
//! - a stand-in: `exit 0`, `exit 1`, `crash` (SIGSEGV) or `echo stdin`;
//! - a probe that runs the real program (`.assay/real/NAME`) and changes one thing a judge could
//!   observe. When the change is actually made, a line `MODE<TAB>WHAT` is appended to `.assay/log`
//!   (which call, or which file), so the checkup can tell "the test ignored it" from "nothing to
//!   change", and say what was changed.
//!
//! Every start appends to `.assay/calls`, so the checkup can tell a test that never ran the program
//! from one that ran it and looked at nothing.
//!
//! The real program gets what the caller gave the probe: the name it was called by (a link such as
//! `zstdcat` selects a mode), the signals it was told to ignore and the blocked-signal mask.
//!
//! Only the channel a mode changes is captured; the others stay connected to the caller, so a
//! program writing to /dev/full or comparing its input with its output still sees the real descriptors.
//!
//! Probe modes:
//!   through    change nothing, capture nothing (control for the modes below stderr)
//!   buffered   change nothing, capture both outputs and replay them (control for stdout and stderr)
//!   stdout     drop standard output when there is some
//!   stderr     drop standard error when there is some
//!   status     exit 1 instead of 0, and 0 instead of a failure or a crash
//!   exit-code  fail with a different code (n becomes n + 1)
//!   crash      die from SIGSEGV instead of exiting with a failure code
//!   files      append a byte to each file the program created or changed under the working
//!              directory or named on its command line, except those `.assay/ignore` names
use std::collections::{BTreeSet, HashMap};
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

pub const MARK: &str = "assay-judge stand-in v1";
pub const STANDINS: [&str; 4] = ["exit 0", "exit 1", "crash", "echo stdin"];
pub const MODES: [&str; 6] = ["stdout", "stderr", "status", "exit-code", "crash", "files"];
pub const MAX_FILES: usize = 2000;

/// Whether SIGPIPE was ignored when this process started, and the signal mask it inherited. The Rust
/// runtime sets SIGPIPE to ignored before `main`, so this runs earlier, as a constructor.
static PIPE_IGNORED: AtomicBool = AtomicBool::new(false);
static MASK: OnceLock<libc::sigset_t> = OnceLock::new();

extern "C" fn record_inherited() {
    unsafe {
        let mut old: libc::sigaction = std::mem::zeroed();
        if libc::sigaction(libc::SIGPIPE, std::ptr::null(), &mut old) == 0 {
            PIPE_IGNORED.store(old.sa_sigaction == libc::SIG_IGN, Ordering::Relaxed);
        }
        let mut mask: libc::sigset_t = std::mem::zeroed();
        if libc::sigprocmask(libc::SIG_SETMASK, std::ptr::null(), &mut mask) == 0 {
            let _ = MASK.set(mask);
        }
    }
}

#[used]
#[cfg_attr(any(target_os = "linux", target_os = "android", target_os = "freebsd"), link_section = ".init_array")]
#[cfg_attr(target_os = "macos", link_section = "__DATA,__mod_init_func")]
static RECORD_INHERITED: extern "C" fn() = record_inherited;

fn ignored(signal: i32) -> bool {
    unsafe {
        let mut old: libc::sigaction = std::mem::zeroed();
        libc::sigaction(signal, std::ptr::null(), &mut old) == 0 && old.sa_sigaction == libc::SIG_IGN
    }
}

/// The mode, when this process was started as a stand-in or a probe.
pub fn installed() -> Option<(PathBuf, String)> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.to_path_buf();
    let text = fs::read_to_string(dir.join(".assay").join("mode")).ok()?;
    let mut lines = text.lines();
    if lines.next()? != MARK {
        return None;
    }
    Some((dir, lines.next()?.to_string()))
}

fn die(signal: i32) -> ! {
    unsafe {
        // a deliberate crash needs no core dump, even where a dump handler ignores RLIMIT_CORE
        #[cfg(target_os = "linux")]
        libc::prctl(libc::PR_SET_DUMPABLE, 0);
        libc::signal(signal, libc::SIG_DFL);
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, signal);
        libc::sigprocmask(libc::SIG_UNBLOCK, &set, std::ptr::null_mut());
        libc::raise(signal);
    }
    std::process::exit(128 + signal)
}

type Stat = (u64, i64, i64, u64);

fn stat(m: &fs::Metadata) -> Stat {
    (m.size(), m.mtime(), m.mtime_nsec(), m.ino())
}

/// A shell-style pattern for paths, as in .gitignore: one without a slash matches a file name at any
/// depth, one with a slash the path from the working directory; `**` crosses folders, `*` and `?` do not.
pub fn glob(pattern: &str) -> Result<regex::Regex, String> {
    let p = pattern.trim();
    let p = if p.ends_with('/') { format!("{p}**") } else { p.to_string() };
    let anchored = p.contains('/');
    let p = p.trim_start_matches('/');
    let mut re = String::from(if anchored { "^" } else { "(^|/)" });
    let mut chars = p.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '*' if chars.peek() == Some(&'*') => {
                chars.next();
                if chars.peek() == Some(&'/') {
                    chars.next();
                    re.push_str("(.*/)?");
                } else {
                    re.push_str(".*");
                }
            }
            '*' => re.push_str("[^/]*"),
            '?' => re.push_str("[^/]"),
            c => re.push_str(&regex::escape(&c.to_string())),
        }
    }
    re.push('$');
    regex::Regex::new(&re).map_err(|e| format!("bad pattern {pattern:?}: {e}"))
}

/// The patterns in `.assay/ignore`, one per line.
fn ignore_list(dir: &Path) -> Vec<regex::Regex> {
    fs::read_to_string(dir.join(".assay").join("ignore"))
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|l| glob(l).ok())
        .collect()
}

/// A path as the patterns see it: from the working directory when under it, else absolute.
fn shown(cwd: &Path, p: &Path) -> String {
    p.strip_prefix(cwd).unwrap_or(p).to_string_lossy().into_owned()
}

/// Size, mtime and inode of regular files under the working directory (depth 3) and named in args,
/// leaving out the ignored ones.
fn snapshot(args: &[OsString], ignore: &[regex::Regex]) -> (HashMap<PathBuf, Stat>, bool) {
    let mut seen = HashMap::new();
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
    let skip = |p: &Path| {
        let s = shown(&cwd, p);
        ignore.iter().any(|r| r.is_match(&s))
    };
    if cwd != Path::new("/") {
        let mut stack = vec![(cwd.clone(), 0usize)];
        while let Some((dir, depth)) = stack.pop() {
            let Ok(entries) = fs::read_dir(&dir) else { continue };
            for e in entries.flatten() {
                let path = e.path();
                let Ok(meta) = fs::symlink_metadata(&path) else { continue };
                let is_dir = if meta.file_type().is_symlink() {
                    fs::metadata(&path).is_ok_and(|m| m.is_dir()) // linked folders are not entered
                } else {
                    meta.is_dir()
                };
                if is_dir {
                    if !meta.file_type().is_symlink() && depth < 3 && !skip(&path) && !skip(&path.join("")) {
                        stack.push((path, depth + 1));
                    }
                    continue;
                }
                if skip(&path) {
                    continue;
                }
                if seen.len() >= MAX_FILES {
                    return (seen, false);
                }
                seen.insert(path, stat(&meta));
            }
        }
    }
    for a in args {
        let p = absolute(&cwd, Path::new(a));
        if skip(&p) {
            continue;
        }
        if let (Ok(l), Ok(m)) = (fs::symlink_metadata(&p), fs::metadata(&p)) {
            if m.is_file() {
                seen.insert(p, stat(&l));
            }
        }
    }
    (seen, true)
}

/// `os.path.abspath`: join and collapse `.` and `..` without touching the file system.
fn absolute(cwd: &Path, p: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for c in cwd.join(p).components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

pub fn run(dir: &Path, mode: &str) -> ! {
    let calls = dir.join(".assay").join("calls");
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&calls) {
        let _ = f.write_all(b"1");
    }
    // which start of the program this is, counted over the whole test
    let call = fs::metadata(&calls).map(|m| m.len()).unwrap_or(1);
    let pipe = if PIPE_IGNORED.load(Ordering::Relaxed) { libc::SIG_IGN } else { libc::SIG_DFL };
    unsafe { libc::signal(libc::SIGPIPE, pipe) };
    match mode {
        "exit 0" => std::process::exit(0),
        "exit 1" => std::process::exit(1),
        "crash" => die(libc::SIGSEGV),
        "echo stdin" => {
            let (mut i, mut o) = (std::io::stdin().lock(), std::io::stdout().lock());
            let ok = std::io::copy(&mut i, &mut o).and_then(|_| o.flush()).is_ok();
            std::process::exit(if ok { 0 } else { 1 })
        }
        _ => probe(dir, mode.strip_prefix("probe ").unwrap_or(mode), call),
    }
}

fn probe(dir: &Path, mode: &str, call: u64) -> ! {
    let exe = std::env::current_exe().unwrap_or_default();
    let name = exe.file_name().unwrap_or_default().to_owned();
    let real = dir.join(".assay").join("real").join(&name);
    let mut argv = std::env::args_os();
    let arg0 = argv.next().unwrap_or_else(|| name.clone());
    let args: Vec<OsString> = argv.collect();
    let mut changed: Vec<String> = Vec::new();
    let mut invocation = format!("call {call}: {}", Path::new(&arg0).file_name().unwrap_or(&arg0).to_string_lossy());
    for a in &args {
        invocation.push(' ');
        invocation.push_str(&a.to_string_lossy());
    }
    let invocation: String = invocation.chars().take(100).collect::<String>().replace(['\t', '\n'], " ");
    let what = |m: &str| format!("{m}\t{invocation}");
    let ignore = if mode == "files" { ignore_list(dir) } else { Vec::new() };
    let before = (mode == "files").then(|| snapshot(&args, &ignore));
    let pipe = |captured: bool| if captured { Stdio::piped() } else { Stdio::inherit() };
    // with SIGCHLD ignored the child is reaped at once and cannot be waited for; it still inherits
    // the ignored SIGCHLD, as it would have without the probe
    let chld_ignored = ignored(libc::SIGCHLD);
    if chld_ignored {
        unsafe { libc::signal(libc::SIGCHLD, libc::SIG_DFL) };
    }
    let pipe_ignored = PIPE_IGNORED.load(Ordering::Relaxed);
    let mask = MASK.get().copied().filter(|m| (1..32).any(|s| unsafe { libc::sigismember(m, s) } == 1));
    let mut cmd = Command::new(&real);
    cmd.arg0(&arg0)
        .args(&args)
        .stdout(pipe(matches!(mode, "stdout" | "buffered")))
        .stderr(pipe(matches!(mode, "stderr" | "buffered")));
    // a pre_exec hook makes the standard library fork with an extra pipe for exec errors instead of
    // using posix_spawn: two more descriptors, which a test under `ulimit -n 7` does not have
    if pipe_ignored || chld_ignored || mask.is_some() {
        unsafe {
            cmd.pre_exec(move || {
                if pipe_ignored {
                    libc::signal(libc::SIGPIPE, libc::SIG_IGN);
                }
                if chld_ignored {
                    libc::signal(libc::SIGCHLD, libc::SIG_IGN);
                }
                if let Some(m) = mask {
                    libc::sigprocmask(libc::SIG_SETMASK, &m, std::ptr::null_mut());
                }
                Ok(())
            });
        }
    }
    let child = cmd.spawn();
    let output = match child.and_then(|c| c.wait_with_output()) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("assay probe: cannot run {}: {e}", real.display());
            std::process::exit(127)
        }
    };
    let (mut out, mut err) = (output.stdout, output.stderr);
    let mut code: i32 = output.status.code().unwrap_or_else(|| -output.status.signal().unwrap_or(0));

    match mode {
        "stdout" if !out.is_empty() => {
            out.clear();
            changed.push(what(mode));
        }
        "stderr" if !err.is_empty() => {
            err.clear();
            changed.push(what(mode));
        }
        "status" => {
            code = if code == 0 { 1 } else { 0 };
            changed.push(what(mode));
        }
        "exit-code" if code > 0 => {
            code = if code < 255 { code + 1 } else { 254 };
            changed.push(what(mode));
        }
        "crash" if code > 0 => {
            code = -libc::SIGSEGV;
            changed.push(what(mode));
        }
        "files" => {
            let (after, complete) = snapshot(&args, &ignore);
            let (before, before_complete) = before.unwrap();
            if !(before_complete && complete) {
                changed.push(format!("files-too-many\t{invocation}"));
            }
            let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
            for (path, s) in &after {
                if before.get(path) != Some(s) {
                    if let Ok(mut f) = OpenOptions::new().append(true).open(path) {
                        if f.write_all(b"#").is_ok() {
                            changed.push(format!("{mode}\t{} (written by {invocation})", shown(&cwd, path)));
                        }
                    }
                }
            }
        }
        _ => {}
    }

    if !changed.is_empty() {
        let set: BTreeSet<String> = changed.into_iter().collect();
        let text: String = set.into_iter().map(|m| format!("{m}\n")).collect();
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(dir.join(".assay").join("log")) {
            let _ = f.write_all(text.as_bytes());
        }
    }

    if !out.is_empty() {
        let mut o = std::io::stdout().lock();
        unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN) }; // a closed reader is reported below
        match o.write_all(&out).and_then(|_| o.flush()) {
            Ok(()) => {}
            Err(e) if e.kind() == ErrorKind::BrokenPipe => code = -libc::SIGPIPE,
            Err(_) => code = if code == 0 { 1 } else { code },
        }
    }
    if !err.is_empty() {
        let mut e = std::io::stderr().lock();
        let _ = e.write_all(&err).and_then(|_| e.flush());
    }
    if code < 0 {
        die(-code)
    }
    std::process::exit(code)
}

#[cfg(test)]
mod tests {
    use super::glob;

    #[test]
    fn ignore_patterns() {
        let m = |p: &str, path: &str| glob(p).unwrap().is_match(path);
        assert!(m("*.log", "server.log") && m("*.log", "logs/a/server.log") && !m("*.log", "server.log.gz"));
        assert!(m("build/", "build/") && m("build/", "build/x/y.o") && !m("build/", "src/build/x"));
        assert!(m("tmp/*.txt", "tmp/a.txt") && !m("tmp/*.txt", "tmp/a/b.txt"));
        assert!(m("data/**/*.csv", "data/a.csv") && m("data/**/*.csv", "data/x/y/a.csv"));
        assert!(m("/out", "out") && !m("/out", "sub/out") && m("out", "sub/out"));
        assert!(m("file?.bin", "file1.bin") && !m("file?.bin", "file10.bin"));
    }
}
