use anyhow::{Context, Result};
use serde::Deserialize;
use std::fs;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Deserialize)]
pub struct Runner {
    pub name: String,
    /// Shell command to detect availability + capture version string.
    pub detect: String,
    /// Source filename inside each case directory, e.g. `main.ts`.
    pub src_filename: String,
    /// Optional compile command; templates `{src}` and `{out}` get substituted.
    pub compile: Option<String>,
    /// Run command; templates `{src}` and `{out}` get substituted.
    pub run: String,
    /// Environment variable that makes the compiler print its phase
    /// timings to stderr (`phase <indent><label> <ms>` lines).
    pub phases_env: Option<String>,
    /// Keep this runner's artifacts across runs (`artifact_cache`).
    #[serde(default)]
    pub cache: bool,
}

impl Runner {
    /// Run the detect command. Returns Some(version_string) if exit==0, else None.
    /// `{workspace}` in the detect command is substituted before invocation.
    pub fn detect_version(&self, workspace: &Path) -> Option<String> {
        let cmd = self
            .detect
            .replace("{workspace}", &workspace.to_string_lossy());
        let parts = split_cmd(&cmd);
        if parts.is_empty() {
            return None;
        }
        let output = Command::new(&parts[0]).args(&parts[1..]).output().ok()?;
        if !output.status.success() {
            return None;
        }
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        // some runtimes (e.g. older `go`) print version to stderr; prefer stdout, fall back to stderr
        let s = if stdout.trim().is_empty() {
            stderr
        } else {
            stdout
        };
        Some(s.lines().next().unwrap_or("").to_string())
    }
}

/// Resolve the source file for a (case, runner) pair: the runner's
/// declared `src_filename` in the case directory. Every TS runtime,
/// torajs included, reads the same `main.ts` — per-runtime rewrites
/// are gone because they measured a different program: 2026-09-25
/// found six cells whose torajs-only variant ran 1.6-3.8x faster than
/// the program bun runs (a `let` where bun's has `const`, an annotation
/// bun's does not carry, `string[]` for `any[]`).
pub fn resolve_src(case_dir: &Path, src_filename: &str) -> std::path::PathBuf {
    case_dir.join(src_filename)
}

pub fn load_all(runners_dir: &Path) -> Result<Vec<Runner>> {
    if !runners_dir.exists() {
        anyhow::bail!("runners dir does not exist: {}", runners_dir.display());
    }
    let mut out = Vec::new();
    let mut entries: Vec<_> = fs::read_dir(runners_dir)
        .with_context(|| format!("reading {}", runners_dir.display()))?
        .filter_map(Result::ok)
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("toml") {
            continue;
        }
        let text =
            fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        let runner: Runner =
            toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
        out.push(runner);
    }
    Ok(out)
}

/// Whitespace split. Does NOT handle quoted args with spaces.
///
/// A bare program name is resolved against PATH here, before any timed
/// spawn: every runner then starts its program by absolute path, as the
/// `{workspace}/target/release/tr` rows always did. Spawning by bare name
/// puts the PATH search inside the timed wall (about 1.0 ms for bun on the
/// bench machine, its fifteenth PATH entry), so the comparator's reading
/// carried a cost tr's did not.
pub fn split_cmd(s: &str) -> Vec<String> {
    let mut parts: Vec<String> = s.split_whitespace().map(String::from).collect();
    if let Some(first) = parts.first_mut()
        && let Some(abs) = resolve_on_path(first)
    {
        *first = abs;
    }
    parts
}

/// The launch mode recorded in every results file: programs are started
/// by the absolute path `split_cmd` resolved.
pub const LAUNCH: &str = "resolved-path";

/// `name` looked up on this process's PATH (the PATH every runner's
/// child is given); `None` for a name with a slash or a template.
fn resolve_on_path(name: &str) -> Option<String> {
    if name.contains('/') || name.starts_with('{') {
        return None;
    }
    let path = std::env::var_os("PATH")?;
    crate::version_probe::lookup(name, Some(&path)).map(|p| p.to_string_lossy().into_owned())
}

pub struct TemplateContext {
    pub src: String,
    pub out: String,
    pub case: String,
    pub workspace: String,
}

impl TemplateContext {
    pub fn substitute(&self, template: &str) -> String {
        template
            .replace("{src}", &self.src)
            .replace("{out}", &self.out)
            .replace("{case}", &self.case)
            .replace("{workspace}", &self.workspace)
    }
}
