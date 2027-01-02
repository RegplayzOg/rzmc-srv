use jni::{InitArgsBuilder, JNIVersion, JavaVM};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct JvmConfig {
    pub java_home: Option<PathBuf>,
    pub classpath: Vec<PathBuf>,
    pub heap_mb: u32,
    pub extra_args: Vec<String>,
    pub server_dir: PathBuf,
}

pub const TUNED_FLAGS: &[&str] = &["-XX:+UseSerialGC", "-XX:TieredStopAtLevel=1", "-Xss256k", "-XX:ReservedCodeCacheSize=32m", "-XX:MetaspaceSize=64m"];

pub const NMS_HEAP_MB: u32 = 448;
pub const NMS_FLAGS: &[&str] = &["-XX:ReservedCodeCacheSize=64m", "-Drzmc.nms=true"];

fn flag_key(flag: &str) -> &str {
    flag.split_once('=').map_or(flag, |(key, _)| key)
}

pub fn libjvm_name() -> &'static str {
    if cfg!(windows) {
        "jvm.dll"
    } else if cfg!(target_os = "macos") {
        "libjvm.dylib"
    } else {
        "libjvm.so"
    }
}

pub fn locate_java_home(configured: Option<&Path>) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(p) = configured {
        candidates.push(p.to_path_buf());
    }
    for var in ["RZMC_JAVA_HOME", "WASHI_JAVA_HOME", "JAVA_HOME"] {
        if let Ok(v) = std::env::var(var) {
            if !v.is_empty() {
                candidates.push(PathBuf::from(v));
            }
        }
    }
    candidates.into_iter().find(|home| libjvm_path(home).is_some())
}

pub fn libjvm_path(home: &Path) -> Option<PathBuf> {
    let name = libjvm_name();
    let options = [home.join("bin").join("server").join(name), home.join("lib").join("server").join(name), home.join("jre").join("bin").join("server").join(name)];
    options.into_iter().find(|p| p.is_file())
}

pub fn classpath_string(entries: &[PathBuf]) -> String {
    let sep = if cfg!(windows) { ";" } else { ":" };
    entries.iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>().join(sep)
}

pub fn flags(cfg: &JvmConfig) -> Vec<String> {
    let mut out: Vec<String> = TUNED_FLAGS.iter().filter(|f| !cfg.extra_args.iter().any(|e| flag_key(e) == flag_key(f))).map(|s| s.to_string()).collect();
    out.push(format!("-Xmx{}m", cfg.heap_mb));
    out.push("-Xms8m".to_string());
    out.push("--enable-native-access=ALL-UNNAMED".to_string());
    out.push("--sun-misc-unsafe-memory-access=allow".to_string());
    out.push("--enable-final-field-mutation=ALL-UNNAMED".to_string());
    out.push("-Dfile.encoding=UTF-8".to_string());
    out.push("-Djava.awt.headless=true".to_string());
    out.push(format!("-Drzmc.root={}", cfg.server_dir.to_string_lossy()));
    out.extend(cfg.extra_args.iter().cloned());
    out
}

fn use_plain_working_dir() {
    if !cfg!(windows) {
        return;
    }
    let Ok(cwd) = std::env::current_dir() else { return };
    let text = cwd.to_string_lossy().into_owned();
    if let Some(rest) = text.strip_prefix(r"\\?\") {
        if !rest.starts_with("UNC\\") {
            let _ = std::env::set_current_dir(rest);
        }
    }
}

pub fn create(cfg: &JvmConfig) -> Result<JavaVM, String> {
    use_plain_working_dir();
    let home = locate_java_home(cfg.java_home.as_deref()).ok_or_else(|| "no JVM found: set JAVA_HOME or the plugin host java_home option".to_string())?;
    let lib = libjvm_path(&home).ok_or_else(|| "libjvm not found".to_string())?;
    if cfg!(windows) {
        let old = std::env::var("PATH").unwrap_or_default();
        let new = format!("{};{};{}", home.join("bin").join("server").display(), home.join("bin").display(), old);
        unsafe { std::env::set_var("PATH", new) };
    }
    let mut builder = InitArgsBuilder::new().version(JNIVersion::V21).ignore_unrecognized(true).option(format!("-Djava.class.path={}", classpath_string(&cfg.classpath)));
    for f in flags(cfg) {
        builder = builder.option(f);
    }
    let args = builder.build().map_err(|e| e.to_string())?;
    JavaVM::with_libjvm(args, || Ok(lib)).map_err(|e| e.to_string())
}
