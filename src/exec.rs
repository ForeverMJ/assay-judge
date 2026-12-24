//! Run one command from a template: its own session, a memory ceiling, a timeout that kills
//! everything it started, and the tail of its combined output.
use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Address space per command, so one runaway build or test cannot end the run.
pub static COMMAND_MEMORY: AtomicU64 = AtomicU64::new(4 << 30);
static LOGS: AtomicU64 = AtomicU64::new(0);

/// `command_memory_gib` from a config: a number of GiB, or `"none"` for no ceiling.
pub fn set_command_memory(value: &serde_json::Value) -> Result<(), String> {
    let bytes = match value {
        serde_json::Value::Null => return Ok(()),
        serde_json::Value::String(s) if s == "none" => u64::MAX,
        v => match v.as_f64() {
            Some(gib) if gib > 0.0 => (gib * (1u64 << 30) as f64) as u64,
            _ => return Err(format!("command_memory_gib must be a positive number of GiB or \"none\", not {v}")),
        },
    };
    COMMAND_MEMORY.store(bytes, Ordering::Relaxed);
    Ok(())
}

pub struct Outcome {
    /// Exit code, or minus the signal number; `None` when the timeout killed it.
    pub code: Option<i32>,
    /// The last characters of stdout and stderr together.
    pub log: String,
    pub seconds: f64,
    /// Whether the whole output matched the pattern given to `execute_matching`.
    pub matched: bool,
}

/// Set in the environment of every command run here, with a value unique to that run, so that what the
/// command leaves behind can be found even after it left the session (a daemon, a `setsid` child).
pub const RUN_MARK: &str = "ASSAY_RUN";

/// Kill every process that carries this run's mark. Linux only: elsewhere the session kill has to do.
fn kill_marked(token: &str) {
    #[cfg(target_os = "linux")]
    {
        let needle = format!("{RUN_MARK}={token}\0");
        let me = std::process::id();
        // a process can fork while its parent is being killed: sweep until nothing is left
        for _ in 0..5 {
            let mut found = false;
            let Ok(entries) = fs::read_dir("/proc") else { return };
            for e in entries.flatten() {
                let Some(pid) = e.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
                if pid == me {
                    continue;
                }
                let Ok(env) = fs::read(e.path().join("environ")) else { continue };
                if env.windows(needle.len()).any(|w| w == needle.as_bytes()) {
                    unsafe { libc::kill(pid as i32, libc::SIGKILL) };
                    found = true;
                }
            }
            if !found {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = token;
}

/// Split a command template like a POSIX shell and fill `{name}` fields; `{{` and `}}` are braces.
pub fn render(template: &str, values: &[(&str, &str)]) -> Result<Vec<String>, String> {
    let parts = shlex::split(template).ok_or_else(|| format!("cannot split the command `{template}`"))?;
    parts.iter().map(|p| fill(p, values)).collect()
}

fn fill(part: &str, values: &[(&str, &str)]) -> Result<String, String> {
    let mut out = String::new();
    let mut chars = part.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                out.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                out.push('}');
            }
            '{' => {
                let name: String = chars.by_ref().take_while(|&c| c != '}').collect();
                match values.iter().find(|(k, _)| *k == name) {
                    Some((_, v)) => out.push_str(v),
                    None => return Err(format!("unknown field {{{name}}} in `{part}`")),
                }
            }
            _ => out.push(c),
        }
    }
    Ok(out)
}

pub fn tail(text: &str, chars: usize) -> String {
    let n = text.chars().count();
    text.chars().skip(n.saturating_sub(chars)).collect()
}

pub fn execute(command: &str, timeout: f64, cwd: Option<&Path>, values: &[(&str, &str)]) -> Outcome {
    execute_matching(command, timeout, cwd, values, None)
}

/// `execute`, and whether the command's whole output (not only its tail) matches `pattern`.
pub fn execute_matching(
    command: &str,
    timeout: f64,
    cwd: Option<&Path>,
    values: &[(&str, &str)],
    pattern: Option<&regex::Regex>,
) -> Outcome {
    let began = Instant::now();
    let failed = |log: String| Outcome { code: Some(127), log, seconds: 0.0, matched: false };
    let args = match render(command, values) {
        Ok(a) if !a.is_empty() => a,
        Ok(_) => return failed(format!("empty command `{command}`")),
        Err(e) => return failed(e),
    };
    let path = std::env::temp_dir()
        .join(format!("assay-{}-{}.log", std::process::id(), LOGS.fetch_add(1, Ordering::Relaxed)));
    let file = match OpenOptions::new().read(true).write(true).create_new(true).open(&path) {
        Ok(f) => f,
        Err(e) => return failed(format!("cannot create {}: {e}", path.display())),
    };
    let _ = fs::remove_file(&path); // the open handle keeps it alive
    let (out, err) = match (file.try_clone(), file.try_clone()) {
        (Ok(a), Ok(b)) => (a, b),
        _ => return failed("cannot duplicate the log file".into()),
    };
    let token = format!("{}-{}", std::process::id(), LOGS.fetch_add(1, Ordering::Relaxed));
    let mut cmd = Command::new(&args[0]);
    cmd.args(&args[1..]).stdin(Stdio::null()).stdout(out).stderr(err).env(RUN_MARK, &token);
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    let memory = COMMAND_MEMORY.load(Ordering::Relaxed);
    unsafe {
        cmd.pre_exec(move || {
            libc::setsid();
            if memory != u64::MAX {
                let limit = libc::rlimit { rlim_cur: memory as libc::rlim_t, rlim_max: memory as libc::rlim_t };
                libc::setrlimit(libc::RLIMIT_AS, &limit);
            }
            let none = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
            libc::setrlimit(libc::RLIMIT_CORE, &none);
            Ok(())
        });
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return failed(format!("cannot run {}: {e}", args[0])),
    };
    let group = child.id() as i32;
    let deadline = began + Duration::from_secs_f64(timeout.max(0.0));
    let mut pause = Duration::from_millis(1);
    let code = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status.code().unwrap_or_else(|| -status.signal().unwrap_or(0))),
            Ok(None) => {}
            Err(_) => break Some(-1),
        }
        if Instant::now() >= deadline {
            unsafe { libc::kill(-group, libc::SIGKILL) };
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(20));
    };
    unsafe { libc::kill(-group, libc::SIGKILL) }; // whatever it left running in its session
    kill_marked(&token); // and outside it
    let mut bytes = Vec::new();
    let mut file: File = file;
    let _ = std::io::Seek::rewind(&mut file).and_then(|_| file.read_to_end(&mut bytes));
    let text = String::from_utf8_lossy(&bytes);
    let matched = pattern.is_some_and(|p| p.is_match(&text));
    Outcome { code, log: tail(&text, 1500), seconds: began.elapsed().as_secs_f64(), matched }
}

pub fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

/// Run a command and return its stdout, failing on a non-zero exit or after `timeout` seconds.
pub fn capture(args: &[String], cwd: Option<&Path>, timeout: f64, stdin: Option<&[u8]>) -> Result<Vec<u8>, String> {
    use std::io::Write;
    let mut cmd = Command::new(&args[0]);
    cmd.args(&args[1..])
        .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let mut child = cmd.spawn().map_err(|e| format!("cannot run {}: {e}", args[0]))?;
    let group = child.id() as i32;
    let feeder = stdin.map(|data| {
        let mut pipe = child.stdin.take().unwrap();
        let data = data.to_vec();
        std::thread::spawn(move || {
            let _ = pipe.write_all(&data);
        })
    });
    let (mut out, mut err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let reader = std::thread::spawn(move || {
        let mut v = Vec::new();
        let _ = out.read_to_end(&mut v);
        v
    });
    let err_reader = std::thread::spawn(move || {
        let mut v = Vec::new();
        let _ = err.read_to_end(&mut v);
        v
    });
    let deadline = Instant::now() + Duration::from_secs_f64(timeout);
    let status = loop {
        if let Ok(Some(s)) = child.try_wait() {
            break Some(s);
        }
        if Instant::now() >= deadline {
            unsafe { libc::kill(-group, libc::SIGKILL) };
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    unsafe { libc::kill(-group, libc::SIGKILL) };
    if let Some(f) = feeder {
        let _ = f.join();
    }
    let (out, err) = (reader.join().unwrap_or_default(), err_reader.join().unwrap_or_default());
    let text = |b: &[u8]| tail(&String::from_utf8_lossy(b), 1000);
    match status {
        Some(s) if s.success() => Ok(out),
        Some(s) => Err(format!("`{}` exited with {s}:\n{}{}", args.join(" "), text(&out), text(&err))),
        None => Err(format!("`{}` took longer than {timeout} seconds", args.join(" "))),
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    fn alive(pid: &str) -> bool {
        // a killed orphan may linger as a zombie until init reaps it
        fs::read_to_string(format!("/proc/{pid}/stat"))
            .is_ok_and(|s| s.rsplit(')').next().is_some_and(|rest| !rest.trim_start().starts_with('Z')))
    }

    #[test]
    fn what_a_command_leaves_behind_is_killed() {
        let d = crate::TempDir::new("assay-exec-").unwrap();
        let pidfile = d.path().join("pid");
        let p = pidfile.display().to_string();
        for (script, timeout) in [("setsid sleep 300 & echo $! > {p}", 10.0), ("setsid sleep 300 & echo $! > {p}; sleep 30", 0.5)] {
            let _ = fs::remove_file(&pidfile);
            let o = execute(&format!("sh -c '{script}'"), timeout, None, &[("p", &p)]);
            let pid = fs::read_to_string(&pidfile).unwrap().trim().to_string();
            std::thread::sleep(Duration::from_millis(50));
            assert!(!alive(&pid), "{script}: process {pid} outlived the run ({:?})", o.code);
        }
    }

    #[test]
    fn matches_the_whole_output() {
        let pattern = regex::Regex::new("(?m)^first$").unwrap();
        let o = execute_matching("sh -c 'echo first; head -c 5000 /dev/zero | tr \"\\0\" x'", 10.0, None, &[], Some(&pattern));
        assert!(o.matched && !o.log.contains("first"));
    }
}
