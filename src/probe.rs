//! What `assay check` puts in the program's place. The assay binary itself is linked into the test's
//! bin folder under the program's name, with `.assay/mode` next to it saying what to be:
//!
//! - a stand-in: `exit 0`, `exit 1`, `crash` (SIGSEGV) or `echo stdin`;
//! - a probe that runs the real program (`.assay/real/NAME`) and changes one thing a judge could
//!   observe. When the change is actually made, the mode is appended to `.assay/log`, so the checkup
//!   can tell "the test ignored it" from "nothing to change".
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
//!              directory or named on its command line
use std::collections::{BTreeSet, HashMap};
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const MARK: &str = "assay-judge stand-in v1";
pub const STANDINS: [&str; 4] = ["exit 0", "exit 1", "crash", "echo stdin"];
pub const MODES: [&str; 6] = ["stdout", "stderr", "status", "exit-code", "crash", "files"];
const MAX_FILES: usize = 2000;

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

/// Size, mtime and inode of regular files under the working directory (depth 3) and named in args.
fn snapshot(args: &[OsString]) -> (HashMap<PathBuf, Stat>, bool) {
    let mut seen = HashMap::new();
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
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
                    if !meta.file_type().is_symlink() && depth < 3 {
                        stack.push((path, depth + 1));
                    }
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
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
    match mode {
        "exit 0" => std::process::exit(0),
        "exit 1" => std::process::exit(1),
        "crash" => die(libc::SIGSEGV),
        "echo stdin" => {
            let (mut i, mut o) = (std::io::stdin().lock(), std::io::stdout().lock());
            let ok = std::io::copy(&mut i, &mut o).and_then(|_| o.flush()).is_ok();
            std::process::exit(if ok { 0 } else { 1 })
        }
        _ => probe(dir, mode.strip_prefix("probe ").unwrap_or(mode)),
    }
}

fn probe(dir: &Path, mode: &str) -> ! {
    let exe = std::env::current_exe().unwrap_or_default();
    let name = exe.file_name().unwrap_or_default().to_owned();
    let real = dir.join(".assay").join("real").join(&name);
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let mut changed: Vec<&str> = Vec::new();

    let before = (mode == "files").then(|| snapshot(&args));
    let pipe = |captured: bool| if captured { Stdio::piped() } else { Stdio::inherit() };
    let child = Command::new(&real)
        .arg0(&name)
        .args(&args)
        .stdout(pipe(matches!(mode, "stdout" | "buffered")))
        .stderr(pipe(matches!(mode, "stderr" | "buffered")))
        .spawn();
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
            changed.push(mode);
        }
        "stderr" if !err.is_empty() => {
            err.clear();
            changed.push(mode);
        }
        "status" => {
            code = if code == 0 { 1 } else { 0 };
            changed.push(mode);
        }
        "exit-code" if code > 0 => {
            code = if code < 255 { code + 1 } else { 254 };
            changed.push(mode);
        }
        "crash" if code > 0 => {
            code = -libc::SIGSEGV;
            changed.push(mode);
        }
        "files" => {
            let (after, complete) = snapshot(&args);
            let (before, before_complete) = before.unwrap();
            if !(before_complete && complete) {
                changed.push("files-too-many");
            }
            for (path, s) in &after {
                if before.get(path) != Some(s) {
                    if let Ok(mut f) = OpenOptions::new().append(true).open(path) {
                        if f.write_all(b"#").is_ok() {
                            changed.push(mode);
                        }
                    }
                }
            }
        }
        _ => {}
    }

    if !changed.is_empty() {
        let set: BTreeSet<&str> = changed.into_iter().collect();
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
