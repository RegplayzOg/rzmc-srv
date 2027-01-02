use std::fs;
use std::io::Read;
use std::path::Path;

const MAX_CLASS_BYTES: u64 = 8 * 1024 * 1024;
const PACKAGE_MARKERS: &[&[u8]] = &[b"net/minecraft", b"net.minecraft"];
const PREFIX_MARKERS: &[&[u8]] = &[b"org/bukkit/craftbukkit", b"io/papermc/paper/adventure/PaperAdventure"];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum NmsMode {
    #[default]
    Auto,
    On,
    Off,
}

impl NmsMode {
    pub fn parse(text: &str) -> Option<NmsMode> {
        match text.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(NmsMode::Auto),
            "on" | "true" => Some(NmsMode::On),
            "off" | "false" => Some(NmsMode::Off),
            _ => None,
        }
    }

    pub fn resolve(configured: &str, env: Option<&str>) -> NmsMode {
        env.and_then(NmsMode::parse).or_else(|| NmsMode::parse(configured)).unwrap_or_default()
    }
}

fn contains(haystack: &[u8], needle: &[u8], whole_segment: bool) -> bool {
    haystack
        .windows(needle.len())
        .enumerate()
        .any(|(i, w)| w == needle && !(whole_segment && haystack.get(i + needle.len()).is_some_and(u8::is_ascii_alphanumeric)))
}

pub fn class_uses_nms(bytes: &[u8]) -> bool {
    PACKAGE_MARKERS.iter().any(|m| contains(bytes, m, true)) || PREFIX_MARKERS.iter().any(|m| contains(bytes, m, false))
}

pub fn jar_uses_nms(jar: &Path) -> bool {
    let Ok(file) = fs::File::open(jar) else { return false };
    let Ok(mut zip) = zip::ZipArchive::new(file) else { return false };
    let mut bytes = Vec::new();
    for index in 0..zip.len() {
        let Ok(entry) = zip.by_index(index) else { continue };
        if !entry.name().is_ok_and(|name| name.ends_with(".class")) {
            continue;
        }
        bytes.clear();
        if entry.take(MAX_CLASS_BYTES).read_to_end(&mut bytes).is_ok() && class_uses_nms(&bytes) {
            return true;
        }
    }
    false
}

pub fn nms_plugins(plugins_dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(plugins_dir) else { return Vec::new() };
    let mut names: Vec<String> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("jar")) && jar_uses_nms(p))
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    names.sort();
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn detects_internal_references() {
        assert!(class_uses_nms(b"\x01\x00\x26net/minecraft/server/level/ServerPlayer"));
        assert!(class_uses_nms(b"net.minecraft.server."));
        assert!(class_uses_nms(b"net.minecraft"));
        assert!(class_uses_nms(b"org/bukkit/craftbukkit/entity/CraftPlayer"));
        assert!(class_uses_nms(b"io/papermc/paper/adventure/PaperAdventure"));
        assert!(!class_uses_nms(b"net/minecraftforge/fml/Mod"));
        assert!(!class_uses_nms(b"org/bukkit/entity/Player io/papermc/paper/adventure/Other"));
    }

    #[test]
    fn mode_prefers_a_valid_environment_override() {
        assert_eq!(NmsMode::resolve("auto", None), NmsMode::Auto);
        assert_eq!(NmsMode::resolve("off", None), NmsMode::Off);
        assert_eq!(NmsMode::resolve("off", Some("ON")), NmsMode::On);
        assert_eq!(NmsMode::resolve("on", Some("nonsense")), NmsMode::On);
        assert_eq!(NmsMode::resolve("nonsense", None), NmsMode::Auto);
    }

    #[test]
    fn scans_compressed_jar_entries() {
        let dir = std::env::temp_dir().join(format!("rzmc-scan-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let write = |name: &str, entry: &str, body: &[u8]| {
            let mut zip = zip::ZipWriter::new(fs::File::create(dir.join(name)).unwrap());
            zip.start_file(entry, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated)).unwrap();
            zip.write_all(body).unwrap();
            zip.finish().unwrap();
        };
        let internal = b"net/minecraft/world/entity/Entity".repeat(4);
        write("Uses.jar", "a/B.class", &internal);
        write("Api.jar", "a/B.class", b"org/bukkit/plugin/java/JavaPlugin");
        write("Resource.jar", "readme.txt", &internal);
        assert_eq!(nms_plugins(&dir), vec!["Uses.jar".to_string()]);
        fs::remove_dir_all(&dir).unwrap();
    }
}
