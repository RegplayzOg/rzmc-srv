use crate::jvm::{classpath_string, locate_java_home};
use crate::mojang::{self, MINECRAFT_VERSION, MojangServer};
use crate::scan::{NmsMode, nms_plugins};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

pub const PAPER_API_VERSION: &str = "26.4.1.build.94-beta";
const PAPER_REPO: &str = "https://repo.papermc.io/repository/maven-public/";
const CENTRAL: &str = "https://repo.maven.apache.org/maven2/";
const MOJANG: &str = "https://libraries.minecraft.net/";

struct Dep {
    base: &'static str,
    path: &'static str,
}

const DEPS: &[Dep] = &[
    Dep { base: CENTRAL, path: "com/google/guava/guava/33.8.0-jre/guava-33.8.0-jre.jar" },
    Dep { base: CENTRAL, path: "com/google/guava/failureaccess/1.0.3/failureaccess-1.0.3.jar" },
    Dep { base: CENTRAL, path: "com/google/code/gson/gson/2.15.0/gson-2.15.0.jar" },
    Dep { base: CENTRAL, path: "org/yaml/snakeyaml/2.2/snakeyaml-2.2.jar" },
    Dep { base: CENTRAL, path: "org/joml/joml/1.10.9/joml-1.10.9.jar" },
    Dep { base: CENTRAL, path: "it/unimi/dsi/fastutil/8.5.19/fastutil-8.5.19.jar" },
    Dep { base: CENTRAL, path: "org/apache/logging/log4j/log4j-api/2.26.0/log4j-api-2.26.0.jar" },
    Dep { base: CENTRAL, path: "org/apache/logging/log4j/log4j-core/2.26.0/log4j-core-2.26.0.jar" },
    Dep { base: CENTRAL, path: "org/slf4j/slf4j-api/2.0.20/slf4j-api-2.0.20.jar" },
    Dep { base: MOJANG, path: "com/mojang/brigadier/1.3.11/brigadier-1.3.11.jar" },
    Dep { base: CENTRAL, path: "org/jspecify/jspecify/1.0.1/jspecify-1.0.1.jar" },
    Dep { base: CENTRAL, path: "org/checkerframework/checker-qual/4.2.3/checker-qual-4.2.3.jar" },
    Dep { base: CENTRAL, path: "org/jetbrains/annotations/26.0.2/annotations-26.0.2.jar" },
    Dep { base: CENTRAL, path: "com/googlecode/json-simple/json-simple/1.1.1/json-simple-1.1.1.jar" },
    Dep { base: CENTRAL, path: "net/kyori/adventure-api/5.2.0/adventure-api-5.2.0.jar" },
    Dep { base: CENTRAL, path: "net/kyori/adventure-key/5.2.0/adventure-key-5.2.0.jar" },
    Dep { base: CENTRAL, path: "net/kyori/adventure-nbt/5.2.0/adventure-nbt-5.2.0.jar" },
    Dep { base: CENTRAL, path: "net/kyori/adventure-text-minimessage/5.2.0/adventure-text-minimessage-5.2.0.jar" },
    Dep { base: CENTRAL, path: "net/kyori/adventure-text-serializer-gson/5.2.0/adventure-text-serializer-gson-5.2.0.jar" },
    Dep { base: CENTRAL, path: "net/kyori/adventure-text-serializer-json/5.2.0/adventure-text-serializer-json-5.2.0.jar" },
    Dep { base: CENTRAL, path: "net/kyori/adventure-text-serializer-commons/5.2.0/adventure-text-serializer-commons-5.2.0.jar" },
    Dep { base: CENTRAL, path: "net/kyori/adventure-text-serializer-legacy/5.2.0/adventure-text-serializer-legacy-5.2.0.jar" },
    Dep { base: CENTRAL, path: "net/kyori/adventure-text-serializer-plain/5.2.0/adventure-text-serializer-plain-5.2.0.jar" },
    Dep { base: CENTRAL, path: "net/kyori/adventure-text-logger-slf4j/5.2.0/adventure-text-logger-slf4j-5.2.0.jar" },
    Dep { base: CENTRAL, path: "net/kyori/examination-api/1.3.0/examination-api-1.3.0.jar" },
    Dep { base: CENTRAL, path: "net/kyori/examination-string/1.3.0/examination-string-1.3.0.jar" },
    Dep { base: CENTRAL, path: "net/kyori/option/1.1.0/option-1.1.0.jar" },
    Dep { base: PAPER_REPO, path: "net/md-5/bungeecord-chat/1.21-R0.2-deprecated+build.21/bungeecord-chat-1.21-R0.2-deprecated+build.21.jar" },
    Dep { base: CENTRAL, path: "io/netty/netty-common/4.2.19.Final/netty-common-4.2.19.Final.jar" },
    Dep { base: CENTRAL, path: "io/netty/netty-buffer/4.2.19.Final/netty-buffer-4.2.19.Final.jar" },
    Dep { base: CENTRAL, path: "io/netty/netty-transport/4.2.19.Final/netty-transport-4.2.19.Final.jar" },
    Dep { base: CENTRAL, path: "io/netty/netty-codec-base/4.2.19.Final/netty-codec-base-4.2.19.Final.jar" },
    Dep { base: CENTRAL, path: "io/netty/netty-codec-compression/4.2.19.Final/netty-codec-compression-4.2.19.Final.jar" },
    Dep { base: CENTRAL, path: "io/netty/netty-handler/4.2.19.Final/netty-handler-4.2.19.Final.jar" },
    Dep { base: CENTRAL, path: "io/netty/netty-resolver/4.2.19.Final/netty-resolver-4.2.19.Final.jar" },
    Dep { base: CENTRAL, path: "io/netty/netty-codec-http/4.2.19.Final/netty-codec-http-4.2.19.Final.jar" },
    Dep { base: CENTRAL, path: "io/netty/netty-transport-native-unix-common/4.2.19.Final/netty-transport-native-unix-common-4.2.19.Final.jar" },
    Dep { base: CENTRAL, path: "io/netty/netty-transport-classes-epoll/4.2.19.Final/netty-transport-classes-epoll-4.2.19.Final.jar" },
    Dep { base: CENTRAL, path: "io/netty/netty-transport-classes-kqueue/4.2.19.Final/netty-transport-classes-kqueue-4.2.19.Final.jar" },
    Dep { base: MOJANG, path: "com/mojang/authlib/13.0.85/authlib-13.0.85.jar" },
    Dep { base: MOJANG, path: "com/mojang/datafixerupper/11.0.22/datafixerupper-11.0.22.jar" },
    Dep { base: MOJANG, path: "com/mojang/logging/1.7.12/logging-1.7.12.jar" },
    Dep { base: CENTRAL, path: "org/apache/commons/commons-lang3/3.22.0/commons-lang3-3.22.0.jar" },
    Dep { base: CENTRAL, path: "commons-io/commons-io/2.22.0/commons-io-2.22.0.jar" },
    Dep { base: CENTRAL, path: "commons-codec/commons-codec/1.23.0/commons-codec-1.23.0.jar" },
    Dep { base: CENTRAL, path: "org/xerial/sqlite-jdbc/3.49.1.0/sqlite-jdbc-3.49.1.0.jar" },
    Dep { base: CENTRAL, path: "com/mysql/mysql-connector-j/9.2.0/mysql-connector-j-9.2.0.jar" },
    Dep { base: CENTRAL, path: "org/apache/maven/resolver/maven-resolver-api/1.9.18/maven-resolver-api-1.9.18.jar" },
    Dep { base: CENTRAL, path: "org/apache/maven/resolver/maven-resolver-spi/1.9.18/maven-resolver-spi-1.9.18.jar" },
    Dep { base: CENTRAL, path: "org/apache/maven/resolver/maven-resolver-util/1.9.18/maven-resolver-util-1.9.18.jar" },
    Dep { base: CENTRAL, path: "org/apache/maven/resolver/maven-resolver-impl/1.9.18/maven-resolver-impl-1.9.18.jar" },
    Dep { base: CENTRAL, path: "org/apache/maven/resolver/maven-resolver-connector-basic/1.9.18/maven-resolver-connector-basic-1.9.18.jar" },
    Dep { base: CENTRAL, path: "org/apache/maven/resolver/maven-resolver-transport-http/1.9.18/maven-resolver-transport-http-1.9.18.jar" },
    Dep { base: CENTRAL, path: "org/apache/maven/resolver/maven-resolver-named-locks/1.9.18/maven-resolver-named-locks-1.9.18.jar" },
    Dep { base: CENTRAL, path: "org/apache/maven/maven-resolver-provider/3.9.6/maven-resolver-provider-3.9.6.jar" },
    Dep { base: CENTRAL, path: "org/apache/maven/maven-model/3.9.6/maven-model-3.9.6.jar" },
    Dep { base: CENTRAL, path: "org/apache/maven/maven-model-builder/3.9.6/maven-model-builder-3.9.6.jar" },
    Dep { base: CENTRAL, path: "org/apache/maven/maven-repository-metadata/3.9.6/maven-repository-metadata-3.9.6.jar" },
    Dep { base: CENTRAL, path: "org/apache/maven/maven-builder-support/3.9.6/maven-builder-support-3.9.6.jar" },
    Dep { base: CENTRAL, path: "org/apache/maven/maven-artifact/3.9.6/maven-artifact-3.9.6.jar" },
    Dep { base: CENTRAL, path: "org/codehaus/plexus/plexus-utils/3.5.1/plexus-utils-3.5.1.jar" },
    Dep { base: CENTRAL, path: "org/codehaus/plexus/plexus-interpolation/1.26/plexus-interpolation-1.26.jar" },
    Dep { base: CENTRAL, path: "org/apache/httpcomponents/httpclient/4.5.14/httpclient-4.5.14.jar" },
    Dep { base: CENTRAL, path: "org/apache/httpcomponents/httpcore/4.4.16/httpcore-4.4.16.jar" },
    Dep { base: CENTRAL, path: "org/slf4j/jcl-over-slf4j/2.0.17/jcl-over-slf4j-2.0.17.jar" },
    Dep { base: CENTRAL, path: "javax/inject/javax.inject/1/javax.inject-1.jar" },
    Dep { base: CENTRAL, path: "io/leangen/geantyref/geantyref/1.3.16/geantyref-1.3.16.jar" },
];

#[derive(Debug, Clone)]
pub struct BridgeBuild {
    pub bridge_jar: PathBuf,
    pub api_jar: PathBuf,
    pub libs: Vec<PathBuf>,
    pub nms: bool,
}

#[derive(Debug, Clone)]
pub struct Prepared {
    pub build: BridgeBuild,
    pub reason: Option<String>,
    pub warning: Option<String>,
}

struct NmsInputs {
    patched: PathBuf,
    libs: Vec<PathBuf>,
}

impl BridgeBuild {
    pub fn runtime_classpath(&self) -> Vec<PathBuf> {
        let mut v = vec![self.bridge_jar.clone(), self.api_jar.clone()];
        v.extend(self.libs.iter().cloned());
        v
    }

    pub fn compile_classpath_string(&self) -> String {
        let mut v = vec![self.api_jar.clone()];
        v.extend(self.libs.iter().cloned());
        classpath_string(&v)
    }
}

pub fn strip_unc(p: &Path) -> PathBuf {
    let text = p.to_string_lossy().into_owned();
    match text.strip_prefix(r"\\?\") {
        Some(rest) => PathBuf::from(rest),
        None => p.to_path_buf(),
    }
}

pub fn workspace_root() -> PathBuf {
    if let Ok(r) = std::env::var("RZMC_ROOT").or_else(|_| std::env::var("WASHI_ROOT")) {
        return PathBuf::from(r);
    }
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..").canonicalize().expect("workspace root");
    let text = p.to_string_lossy().into_owned();
    match text.strip_prefix(r"\\?\") {
        Some(rest) => PathBuf::from(rest),
        None => p,
    }
}

pub fn java_tool(name: &str) -> Result<PathBuf, String> {
    let home = locate_java_home(None).ok_or_else(|| "JAVA_HOME is not set to a JDK".to_string())?;
    let exe = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    let p = home.join("bin").join(exe);
    if p.is_file() { Ok(p) } else { Err(format!("{} not found in {}", name, home.display())) }
}

pub(crate) fn download(url: &str, dest: &Path) -> Result<(), String> {
    if dest.is_file() {
        return Ok(());
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let encoded = url.replace('+', "%2B");
    let resp = ureq::get(&encoded).call().map_err(|e| format!("{url}: {e}"))?;
    let mut buf = Vec::new();
    resp.into_reader().take(256 * 1024 * 1024).read_to_end(&mut buf).map_err(|e| e.to_string())?;
    let tmp = dest.with_extension("part");
    fs::write(&tmp, &buf).map_err(|e| e.to_string())?;
    fs::rename(&tmp, dest).map_err(|e| e.to_string())
}

pub fn fetch_api(root: &Path) -> Result<(PathBuf, Vec<PathBuf>), String> {
    let dir = root.join(".cache").join("paper-api");
    let api = dir.join(format!("paper-api-{PAPER_API_VERSION}.jar"));
    download(&format!("{PAPER_REPO}io/papermc/paper/paper-api/{PAPER_API_VERSION}/paper-api-{PAPER_API_VERSION}.jar"), &api)?;
    let mut libs = Vec::new();
    for d in DEPS {
        let file = d.path.rsplit('/').next().unwrap();
        let dest = dir.join("libs").join(file);
        download(&format!("{}{}", d.base, d.path), &dest)?;
        libs.push(dest);
    }
    Ok((api, libs))
}

fn newest(dir: &Path) -> Option<SystemTime> {
    let mut best: Option<SystemTime> = None;
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            let t = if p.is_dir() { newest(&p) } else { fs::metadata(&p).and_then(|m| m.modified()).ok() };
            if let Some(t) = t {
                if best.is_none_or(|b| t > b) {
                    best = Some(t);
                }
            }
        }
    }
    best
}

fn java_files(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                java_files(&p, out);
            } else if p.extension().is_some_and(|x| x == "java") {
                out.push(p);
            }
        }
    }
}

fn run(cmd: &mut Command, what: &str) -> Result<(), String> {
    let out = cmd.output().map_err(|e| format!("{what}: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("{what} failed:\n{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
    }
}

fn artifact_key(path: &str) -> &str {
    path.rsplitn(3, '/').last().unwrap_or(path)
}

fn supplied_by_vanilla(dep: &str, vanilla: &[String]) -> bool {
    let has = |key: &str| vanilla.iter().any(|v| v.contains(&format!("/libraries/{key}/")));
    let key = artifact_key(dep);
    has(key) || (key == "io/netty/netty-codec" && has("io/netty/netty-codec-base"))
}

fn nms_libs(nms: &NmsInputs, bridge_libs: Vec<PathBuf>) -> Vec<PathBuf> {
    let vanilla: Vec<String> = nms.libs.iter().map(|p| p.to_string_lossy().replace('\\', "/")).collect();
    let mut libs = vec![nms.patched.clone()];
    libs.extend(nms.libs.iter().zip(&vanilla).filter(|(_, name)| !name.contains("/log4j-slf4j2-impl/")).map(|(p, _)| p.clone()));
    libs.extend(DEPS.iter().zip(bridge_libs).filter(|(dep, _)| !supplied_by_vanilla(dep.path, &vanilla)).map(|(_, p)| p));
    libs
}

fn excluded(relative: &str, excludes: &str) -> bool {
    excludes.lines().map(str::trim).filter(|e| !e.is_empty()).any(|e| if e.ends_with('/') { relative.starts_with(e) } else { relative == e })
}

pub fn patch_server(root: &Path, server: &MojangServer) -> Result<PathBuf, String> {
    let root = &strip_unc(root);
    let source_path = root.join("java").join("tools").join("NmsPatcher.java");
    let source = fs::read(&source_path).map_err(|e| format!("{}: {e}", source_path.display()))?;
    let hash = mojang::sha1_hex(&[server.sha1.as_bytes(), &source]);
    let dir = root.join(".cache").join("nms").join(MINECRAFT_VERSION);
    let out = dir.join(format!("server-patched-{}.jar", &hash[..16]));
    if out.is_file() {
        return Ok(out);
    }
    let tool = compile_tool(root, "NmsPatcher")?;
    if let Ok(entries) = fs::read_dir(&dir) {
        for old in entries.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("server-patched-")) {
            let _ = fs::remove_file(old.path());
        }
    }
    run(Command::new(java_tool("java")?).arg("-cp").arg(&tool).arg("NmsPatcher").arg(&server.jar).arg(&out).arg(classpath_string(&server.libs)), "run NmsPatcher")?;
    Ok(out)
}

fn compile_tool(root: &Path, name: &str) -> Result<PathBuf, String> {
    let classes = root.join(".cache").join("nms").join("tools").join(name);
    fs::create_dir_all(&classes).map_err(|e| e.to_string())?;
    let source = root.join("java").join("tools").join(format!("{name}.java"));
    run(Command::new(java_tool("javac")?).arg("-nowarn").arg("-d").arg(&classes).arg(source), &format!("javac {name}"))?;
    Ok(classes)
}

pub fn nms_usage_report(build: &BridgeBuild, root: &Path, plugins: &[PathBuf]) -> Result<String, String> {
    let root = &strip_unc(root);
    let patched = build.libs.first().filter(|_| build.nms).ok_or_else(|| "the NMS usage report needs an NMS mode build".to_string())?;
    let tool = compile_tool(root, "NmsUsage")?;
    let o = Command::new(java_tool("java")?).arg("-cp").arg(tool).arg("NmsUsage").arg("--patched").arg(patched).arg("--classpath").arg(classpath_string(&build.runtime_classpath())).args(plugins).output().map_err(|e| e.to_string())?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr).into_owned());
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}

pub fn prepare(root: &Path, server_dir: &Path, configured: &str) -> Result<Prepared, String> {
    let env = std::env::var("RZMC_NMS").ok();
    let reason = match NmsMode::resolve(configured, env.as_deref()) {
        NmsMode::Off => None,
        NmsMode::On => Some("nms is set to on".to_string()),
        NmsMode::Auto => {
            let users = nms_plugins(&server_dir.join("plugins"));
            (!users.is_empty()).then(|| format!("these plugins use server internals: {}", users.join(", ")))
        }
    };
    let mut warning = None;
    if let Some(reason) = &reason {
        if !mojang::eula_accepted(server_dir) {
            warning = Some(format!("NMS mode was not started ({reason}): it needs the Mojang server jar, and {} does not contain eula=true. Read https://aka.ms/MinecraftEULA and set it to enable NMS mode. Running in lite mode.", server_dir.join("eula.txt").display()));
        } else {
            match build_nms_bridge(root) {
                Ok(build) => return Ok(Prepared { build, reason: Some(reason.clone()), warning: None }),
                Err(e) => warning = Some(format!("NMS mode could not be prepared, running in lite mode: {e}")),
            }
        }
    }
    Ok(Prepared { build: build_bridge(root)?, reason: None, warning })
}

pub fn build_nms_bridge(root: &Path) -> Result<BridgeBuild, String> {
    let root = &strip_unc(root);
    let server = mojang::fetch_server(root)?;
    let patched = patch_server(root, &server)?;
    build_with(root, Some(NmsInputs { patched, libs: server.libs }))
}

pub fn build_bridge(root: &Path) -> Result<BridgeBuild, String> {
    build_with(&strip_unc(root), None)
}

fn build_with(root: &Path, nms: Option<NmsInputs>) -> Result<BridgeBuild, String> {
    let (api, libs) = fetch_api(root)?;
    let src = root.join("java").join("bridge");
    let nms_src = root.join("java").join("bridge-nms");
    let out = root.join(".cache").join("plugin-host");
    let suffix = if nms.is_some() { "-nms" } else { "" };
    let jar = out.join(format!("rzmc-bridge{suffix}.jar"));
    let stamp_path = out.join("rzmc-bridge-nms.stamp");
    let stamp = nms.as_ref().map(|n| n.patched.to_string_lossy().into_owned());
    let is_nms = nms.is_some();
    let libs = match &nms {
        Some(n) => nms_libs(n, libs),
        None => libs,
    };
    let build = BridgeBuild { bridge_jar: jar.clone(), api_jar: api, libs, nms: is_nms };
    let newest_src = if is_nms { newest(&src).max(newest(&nms_src)) } else { newest(&src) };
    let jar_time = fs::metadata(&jar).and_then(|m| m.modified()).ok();
    if let (Some(s), Some(j)) = (newest_src, jar_time) {
        if j > s && (stamp.is_none() || fs::read_to_string(&stamp_path).ok() == stamp) {
            return Ok(build);
        }
    }
    let javac = java_tool("javac")?;
    let java = java_tool("java")?;
    let jar_tool = java_tool("jar")?;
    let cp = build.compile_classpath_string();
    let sep = if cfg!(windows) { ";" } else { ":" };
    let genclasses = out.join("genclasses");
    let gensrc = out.join("gensrc");
    let classes = out.join(format!("classes{suffix}"));
    for d in [&genclasses, &gensrc, &classes] {
        let _ = fs::remove_dir_all(d);
        fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    run(Command::new(&javac).arg("-nowarn").arg("-d").arg(&genclasses).arg(src.join("gen").join("Generator.java")), "javac Generator")?;
    let genpkg = gensrc.join("dev").join("rzmc").join("bridge").join("gen");
    run(Command::new(&java).arg("-cp").arg(format!("{}{}{}", genclasses.display(), sep, cp)).arg("Generator").arg(src.join("targets.txt")).arg(&genpkg).arg(src.join("metas.txt")).arg(gensrc.join("dev").join("rzmc").join("bridge").join("meta")).arg(src.join("regs.txt")).arg(gensrc.join("dev").join("rzmc").join("bridge").join("reg")), "run Generator")?;
    run(Command::new(&javac).arg("-nowarn").arg("-d").arg(&genclasses).arg(src.join("gen").join("EventTable.java")), "javac EventTable")?;
    run(Command::new(&java).arg("-cp").arg(format!("{}{}{}", genclasses.display(), sep, cp)).arg("EventTable").arg(&build.api_jar).arg(out.join("events.tsv")), "run EventTable")?;
    let mut files = Vec::new();
    java_files(&gensrc, &mut files);
    java_files(&src.join("src"), &mut files);
    if is_nms {
        let excludes = fs::read_to_string(nms_src.join("excludes.txt")).map_err(|e| format!("bridge-nms/excludes.txt: {e}"))?;
        let base = src.join("src");
        files.retain(|f| !f.strip_prefix(&base).is_ok_and(|r| excluded(&r.to_string_lossy().replace('\\', "/"), &excludes)));
        java_files(&nms_src.join("src"), &mut files);
    }
    let list = out.join("sources.txt");
    fs::write(&list, files.iter().map(|p| format!("\"{}\"", p.to_string_lossy().replace('\\', "/"))).collect::<Vec<_>>().join("\n")).map_err(|e| e.to_string())?;
    run(Command::new(&javac).args(["-nowarn", "-Xlint:-removal", "-proc:none", "-cp"]).arg(&cp).arg("-d").arg(&classes).arg(format!("@{}", list.display())), "javac bridge")?;
    let res = src.join("resources");
    if res.is_dir() {
        copy_tree(&res, &classes)?;
    }
    fs::copy(out.join("events.tsv"), classes.join("events.tsv")).map_err(|e| e.to_string())?;
    let _ = fs::remove_file(&jar);
    run(Command::new(&jar_tool).arg("--create").arg("--file").arg(&jar).arg("-C").arg(&classes).arg("."), "jar bridge")?;
    if let Some(stamp) = stamp {
        fs::write(&stamp_path, stamp).map_err(|e| e.to_string())?;
    }
    Ok(build)
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for e in fs::read_dir(from).map_err(|e| e.to_string())?.flatten() {
        let p = e.path();
        let dest = to.join(e.file_name());
        if p.is_dir() {
            copy_tree(&p, &dest)?;
        } else {
            fs::copy(&p, &dest).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn compile_plugin(build: &BridgeBuild, sources: &[(&str, &str)], resources: &[(&str, &str)], dir: &Path, jar_name: &str) -> Result<PathBuf, String> {
    compile_plugin_with(build, &[], sources, resources, dir, jar_name)
}

pub fn compile_plugin_with(build: &BridgeBuild, extra_classpath: &[PathBuf], sources: &[(&str, &str)], resources: &[(&str, &str)], dir: &Path, jar_name: &str) -> Result<PathBuf, String> {
    let src = dir.join("src");
    let classes = dir.join("classes");
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(&src).map_err(|e| e.to_string())?;
    fs::create_dir_all(&classes).map_err(|e| e.to_string())?;
    let mut paths = Vec::new();
    for (name, text) in sources {
        let p = src.join(name);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&p, text).map_err(|e| e.to_string())?;
        paths.push(p);
    }
    for (name, text) in resources {
        let p = classes.join(name);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&p, text).map_err(|e| e.to_string())?;
    }
    let javac = java_tool("javac")?;
    let mut cmd = Command::new(javac);
    let sep = if cfg!(windows) { ";" } else { ":" };
    let mut cp = String::new();
    for e in extra_classpath {
        cp.push_str(&e.to_string_lossy());
        cp.push_str(sep);
    }
    cp.push_str(&build.compile_classpath_string());
    cmd.args(["-nowarn", "-proc:none", "-cp"]).arg(cp).arg("-d").arg(&classes);
    for p in &paths {
        cmd.arg(p);
    }
    run(&mut cmd, "javac plugin")?;
    let jar = dir.join(jar_name);
    run(Command::new(java_tool("jar")?).arg("--create").arg("--file").arg(&jar).arg("-C").arg(&classes).arg("."), "jar plugin")?;
    Ok(jar)
}

pub fn coverage_report(build: &BridgeBuild, root: &Path) -> Result<String, String> {
    let root = &strip_unc(root);
    let java = java_tool("java")?;
    let javac = java_tool("javac")?;
    let out = root.join(".cache").join("plugin-host").join("covclasses");
    let _ = fs::remove_dir_all(&out);
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let sep = if cfg!(windows) { ";" } else { ":" };
    let cp = format!("{}{}{}", build.bridge_jar.display(), sep, build.compile_classpath_string());
    run(Command::new(&javac).arg("-nowarn").arg("-cp").arg(&cp).arg("-d").arg(&out).arg(root.join("java").join("bridge").join("gen").join("Coverage.java")), "javac Coverage")?;
    let gen_index = root.join(".cache").join("plugin-host").join("gensrc").join("dev").join("rzmc").join("bridge").join("gen").join("index.txt");
    let metas = root.join("java").join("bridge").join("metas.txt");
    let o = Command::new(&java).arg(format!("-Drzmc.gen={}", gen_index.display())).arg(format!("-Drzmc.metas={}", metas.display())).arg("-cp").arg(format!("{}{}{}", out.display(), sep, cp)).arg("Coverage").output().map_err(|e| e.to_string())?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr).into_owned());
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}

pub fn events_tsv(root: &Path) -> Result<String, String> {
    let root = strip_unc(root);
    fs::read_to_string(root.join(".cache").join("plugin-host").join("events.tsv")).map_err(|e| e.to_string())
}

pub fn generate_event_table(root: &Path) -> Result<usize, String> {
    let root = strip_unc(root);
    let tsv = events_tsv(&root)?;
    let mut rs = String::from("pub struct EventSpec {\n    pub class: &'static str,\n    pub name: &'static str,\n    pub cancellable: bool,\n    pub area: &'static str,\n    pub args: &'static str,\n    pub hook: &'static str,\n    pub documented: bool,\n}\n\npub const EVENT_TABLE: &[EventSpec] = &[\n");
    let mut md = String::from("# Plugin host event kinds (generated)\n\nGenerated by `cargo run -p xtask -- plugin-host-events` from the paper-api jar. Every row is a concrete Bukkit or Paper event class. All of them are fireable through `PluginHost::fire_named(class, args)` where `args` is the constructor argument list in the `wire` encoding (see the integration guide in research/52-plugin-host-2.md). Listener registration for every class works without the server wiring anything: an event nobody fires simply never reaches its listeners. The `Typed` column marks the 22 kinds that also have a dedicated `HostEvent` variant.\n\n| Class | Area | Cancellable | Constructor arguments | Server hook that fires it |\n|---|---|---|---|---|\n");
    let typed = [
        "PlayerJoinEvent", "PlayerQuitEvent", "AsyncPlayerChatEvent", "PlayerCommandPreprocessEvent", "BlockBreakEvent", "BlockPlaceEvent", "PlayerInteractEvent", "PlayerMoveEvent", "EntityDamageEvent", "PlayerDeathEvent", "InventoryClickEvent", "InventoryOpenEvent", "InventoryCloseEvent", "PlayerTeleportEvent", "ServerListPingEvent", "PlayerLoginEvent", "AsyncPlayerPreLoginEvent", "ServerLoadEvent", "WorldLoadEvent", "EntitySpawnEvent", "CreatureSpawnEvent",
    ];
    let mut n = 0;
    for line in tsv.lines() {
        let p: Vec<&str> = line.split('\t').collect();
        if p.len() < 7 {
            continue;
        }
        n += 1;
        rs.push_str(&format!("    EventSpec {{ class: {:?}, name: {:?}, cancellable: {}, area: {:?}, args: {:?}, hook: {:?}, documented: {} }},\n", p[0], p[1], p[2] == "1", p[3], p[4], p[5], p[6] == "1"));
        let mark = if typed.contains(&p[1]) { " (typed)" } else { "" };
        md.push_str(&format!("| {}{} | {} | {} | {} | {} |\n", p[0], mark, p[3], if p[2] == "1" { "yes" } else { "no" }, if p[4].is_empty() { "none".to_string() } else { p[4].to_string() }, p[5]));
    }
    rs.push_str("];\n");
    fs::write(root.join("crates").join("rzmc-plugin-host").join("src").join("event_table.rs"), rs).map_err(|e| e.to_string())?;
    fs::write(root.join("research").join("52-events-table.md"), md).map_err(|e| e.to_string())?;
    Ok(n)
}
