//! assay-judge: find the tests that would accept a broken program (`check`), and measure what a
//! judge fails to notice by editing the accepted source one point at a time (`audit`).
pub mod audit;
pub mod check;
pub mod exec;
pub mod init;
pub mod mutate;
pub mod pool;
pub mod probe;
pub mod python;
pub mod report;
pub mod sample;

use regex::Regex;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

static STANDIN: OnceLock<PathBuf> = OnceLock::new();

/// The binary linked in as stand-ins and probes: this program, unless a test harness says otherwise.
pub fn standin_binary() -> Result<PathBuf, String> {
    match STANDIN.get() {
        Some(p) => Ok(p.clone()),
        None => std::env::current_exe().map_err(|e| format!("cannot find the assay binary: {e}")),
    }
}

pub fn set_standin_binary(path: PathBuf) {
    let _ = STANDIN.set(path);
}

/// `$NAME` and `${NAME}` replaced from the environment; unknown names are left as they are.
pub fn expand_vars(text: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\$(\w+|\{[^}]*\})").unwrap());
    re.replace_all(text, |c: &regex::Captures| {
        let name = c[1].trim_start_matches('{').trim_end_matches('}');
        std::env::var(name).unwrap_or_else(|_| c[0].to_string())
    })
    .into_owned()
}

/// A TOML config, with environment variables expanded, as JSON.
pub fn config_value(text: &str) -> Result<Value, String> {
    let table: toml::Table = toml::from_str(&expand_vars(text)).map_err(|e| e.to_string())?;
    serde_json::to_value(table).map_err(|e| e.to_string())
}

/// A folder under the system temp folder, removed when dropped.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(prefix: &str) -> Result<TempDir, String> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "{prefix}{}-{}-{nanos:x}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).map_err(|e| format!("cannot create {}: {e}", path.display()))?;
        Ok(TempDir(path))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
