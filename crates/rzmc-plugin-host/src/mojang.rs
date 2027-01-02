use crate::toolchain::download;
use serde_json::Value;
use sha1::{Digest, Sha1};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

pub const MINECRAFT_VERSION: &str = "26.4.1";
const VERSION_MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const MARKER: &str = "bundle.sha1";
const LIBRARY_LIST: &str = "libraries.list";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerDownload {
    pub url: String,
    pub sha1: String,
}

#[derive(Debug, Clone)]
pub struct MojangServer {
    pub jar: PathBuf,
    pub libs: Vec<PathBuf>,
    pub sha1: String,
}

pub fn eula_accepted(server_dir: &Path) -> bool {
    fs::read_to_string(server_dir.join("eula.txt")).is_ok_and(|text| eula_text_accepted(&text))
}

fn eula_text_accepted(text: &str) -> bool {
    text.trim_start_matches('\u{feff}').lines().any(|line| {
        line.split_once('=').is_some_and(|(key, value)| key.trim() == "eula" && value.trim().eq_ignore_ascii_case("true"))
    })
}

pub fn cache_dir(root: &Path) -> PathBuf {
    root.join(".cache").join("mojang").join(MINECRAFT_VERSION)
}

pub fn parse_version_url(manifest: &str, version: &str) -> Result<String, String> {
    let json: Value = serde_json::from_str(manifest).map_err(|e| format!("bad version manifest: {e}"))?;
    json["versions"]
        .as_array()
        .and_then(|all| all.iter().find(|v| v["id"].as_str() == Some(version)))
        .and_then(|v| v["url"].as_str())
        .map(str::to_string)
        .ok_or_else(|| format!("version {version} is not in the Mojang version manifest"))
}

pub fn parse_server_download(version_json: &str) -> Result<ServerDownload, String> {
    let json: Value = serde_json::from_str(version_json).map_err(|e| format!("bad version json: {e}"))?;
    let server = &json["downloads"]["server"];
    match (server["url"].as_str(), server["sha1"].as_str()) {
        (Some(url), Some(sha1)) if url.starts_with("https://") && sha1.len() == 40 => Ok(ServerDownload { url: url.to_string(), sha1: sha1.to_ascii_lowercase() }),
        _ => Err("version json has no server download".to_string()),
    }
}

pub fn sha1_hex(parts: &[&[u8]]) -> String {
    let mut hasher = Sha1::new();
    for part in parts {
        hasher.update(part);
    }
    hasher.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn fetch_text(url: &str) -> Result<String, String> {
    ureq::get(url).call().map_err(|e| format!("{url}: {e}"))?.into_string().map_err(|e| format!("{url}: {e}"))
}

fn inner_jar(dir: &Path) -> PathBuf {
    dir.join(format!("server-{MINECRAFT_VERSION}.jar"))
}

fn cached(dir: &Path) -> Option<MojangServer> {
    let sha1 = fs::read_to_string(dir.join(MARKER)).ok()?.trim().to_string();
    let jar = inner_jar(dir);
    let list = fs::read_to_string(dir.join(LIBRARY_LIST)).ok()?;
    let libs: Vec<PathBuf> = list.lines().filter(|l| !l.is_empty()).map(|l| dir.join("libraries").join(l)).collect();
    (jar.is_file() && !libs.is_empty() && libs.iter().all(|l| l.is_file())).then_some(MojangServer { jar, libs, sha1 })
}

fn safe_relative(path: &str) -> bool {
    !path.is_empty() && !path.contains(['\\', ':']) && path.split('/').all(|part| !part.is_empty() && part != "." && part != "..")
}

fn extract_entry(zip: &mut zip::ZipArchive<fs::File>, name: &str, dest: &Path) -> Result<(), String> {
    let mut entry = zip.by_name(name).map_err(|e| format!("{name}: {e}"))?;
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes).map_err(|e| format!("{name}: {e}"))?;
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(dest, bytes).map_err(|e| format!("{}: {e}", dest.display()))
}

pub fn extract_bundle(bundle: &Path, dir: &Path, sha1: &str) -> Result<MojangServer, String> {
    let file = fs::File::open(bundle).map_err(|e| format!("{}: {e}", bundle.display()))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let libraries: Vec<String> = zip.file_names().filter_map(|n| n.ok().and_then(|n| n.strip_prefix("META-INF/libraries/").map(str::to_string))).filter(|n| n.ends_with(".jar") && safe_relative(n)).collect();
    if libraries.is_empty() {
        return Err("the server jar has no bundled libraries".to_string());
    }
    let _ = fs::remove_file(dir.join(MARKER));
    for lib in &libraries {
        extract_entry(&mut zip, &format!("META-INF/libraries/{lib}"), &dir.join("libraries").join(lib))?;
    }
    extract_entry(&mut zip, &format!("META-INF/versions/{MINECRAFT_VERSION}/server-{MINECRAFT_VERSION}.jar"), &inner_jar(dir))?;
    fs::write(dir.join(LIBRARY_LIST), libraries.join("\n")).map_err(|e| e.to_string())?;
    fs::write(dir.join(MARKER), sha1).map_err(|e| e.to_string())?;
    cached(dir).ok_or_else(|| "extracting the server jar failed".to_string())
}

pub fn fetch_server(root: &Path) -> Result<MojangServer, String> {
    let dir = cache_dir(root);
    if let Some(server) = cached(&dir) {
        return Ok(server);
    }
    let manifest = fetch_text(VERSION_MANIFEST)?;
    let version = fetch_text(&parse_version_url(&manifest, MINECRAFT_VERSION)?)?;
    let wanted = parse_server_download(&version)?;
    let bundle = dir.join("bundle.jar");
    download(&wanted.url, &bundle)?;
    let actual = sha1_hex(&[&fs::read(&bundle).map_err(|e| e.to_string())?]);
    if actual != wanted.sha1 {
        let _ = fs::remove_file(&bundle);
        return Err(format!("server jar checksum mismatch: expected {}, got {actual}", wanted.sha1));
    }
    let server = extract_bundle(&bundle, &dir, &wanted.sha1)?;
    let _ = fs::remove_file(&bundle);
    Ok(server)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = r#"{"latest":{"release":"26.4.1"},"versions":[{"id":"26.4.2-rc1","url":"https://example.invalid/rc.json"},{"id":"26.4.1","type":"release","url":"https://example.invalid/26.4.1.json","sha1":"x"}]}"#;

    #[test]
    fn picks_the_exact_version() {
        assert_eq!(parse_version_url(MANIFEST, "26.4.1").unwrap(), "https://example.invalid/26.4.1.json");
        assert!(parse_version_url(MANIFEST, "26.4").is_err());
        assert!(parse_version_url("<html>", "26.4.1").is_err());
    }

    #[test]
    fn reads_the_server_download() {
        let json = r#"{"downloads":{"client":{"url":"https://example.invalid/c.jar","sha1":"0"},"server":{"sha1":"20079A472E74225DC17F924AE69EB7710B372F58","size":1,"url":"https://example.invalid/server.jar"}}}"#;
        let found = parse_server_download(json).unwrap();
        assert_eq!(found.url, "https://example.invalid/server.jar");
        assert_eq!(found.sha1, "20079a472e74225dc17f924ae69eb7710b372f58");
        assert!(parse_server_download(r#"{"downloads":{}}"#).is_err());
    }

    #[test]
    fn sha1_matches_known_vector() {
        assert_eq!(sha1_hex(&[b"a", b"bc"]), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }

    #[test]
    fn eula_needs_an_explicit_true() {
        assert!(eula_text_accepted("#comment\r\neula=true\r\n"));
        assert!(eula_text_accepted("\u{feff}eula = TRUE"));
        assert!(!eula_text_accepted("eula=false"));
        assert!(!eula_text_accepted("#eula=true"));
    }
}
