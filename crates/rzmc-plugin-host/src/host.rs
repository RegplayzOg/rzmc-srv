use crate::events::{EventKind, EventOutcome, HostEvent};
use crate::facade::{Sender, ServerFacade};
use crate::jvm::{self, JvmConfig};
use crate::natives;
use crate::raw::*;
use jni::sys::{jclass, jint, jlong, jmethodID, jobject, jstring, jvalue};
use jni::{JavaVM, jni_str};
use std::cell::Cell;
use std::ffi::CStr;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::Arc;
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum HostError {
    #[error("jvm: {0}")]
    Jvm(String),
    #[error("jni: {0}")]
    Jni(String),
    #[error("bridge: {0}")]
    Bridge(String),
}

impl From<jni::errors::Error> for HostError {
    fn from(e: jni::errors::Error) -> HostError {
        HostError::Jni(e.to_string())
    }
}

#[derive(Debug, Clone)]
pub struct HostConfig {
    pub server_dir: PathBuf,
    pub java_home: Option<PathBuf>,
    pub classpath: Vec<PathBuf>,
    pub heap_mb: u32,
    pub minecraft_version: String,
    pub server_version: String,
    pub extra_jvm_args: Vec<String>,
}

impl HostConfig {
    pub fn new(server_dir: PathBuf, classpath: Vec<PathBuf>) -> HostConfig {
        HostConfig { server_dir, java_home: None, classpath, heap_mb: 192, minecraft_version: "26.4.1".to_string(), server_version: "Rzmc 0.0.0 (MC: 26.4.1)".to_string(), extra_jvm_args: Vec::new() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Startup,
    PostWorld,
}

struct Ids {
    rzmc: jclass,
    bridge: jclass,
    boot: jmethodID,
    load: jmethodID,
    enable: jmethodID,
    tick: jmethodID,
    execute: jmethodID,
    execute_block: jmethodID,
    tab: jmethodID,
    plugin_count: jmethodID,
    describe: jmethodID,
    shutdown: jmethodID,
    event_names: jmethodID,
    host_perm: jmethodID,
    fire: jmethodID,
    fire_named: jmethodID,
    result_string: jmethodID,
    result_doubles: jmethodID,
    generate: jmethodID,
    has_generator: jmethodID,
    string_class: jclass,
}

unsafe impl Send for Ids {}
unsafe impl Sync for Ids {}

pub struct PluginHost {
    vm: JavaVM,
    ids: Ids,
    config: HostConfig,
}

thread_local! {
    static THREAD_ENV: Cell<RawEnv> = const { Cell::new(ptr::null_mut()) };
}

pub fn has_plugin_jars(server_dir: &Path) -> bool {
    match std::fs::read_dir(server_dir.join("plugins")) {
        Ok(rd) => rd.flatten().any(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("jar"))),
        Err(_) => false,
    }
}

unsafe fn static_method(env: RawEnv, cls: jclass, name: &CStr, sig: &CStr) -> Result<jmethodID, HostError> {
    let id = unsafe { ((**env).v1_1.GetStaticMethodID)(env, cls, name.as_ptr(), sig.as_ptr()) };
    if id.is_null() {
        unsafe { describe_and_clear(env) };
        return Err(HostError::Bridge(format!("missing method {name:?} {sig:?}")));
    }
    Ok(id)
}

unsafe fn global_class(env: RawEnv, name: &CStr) -> Result<jclass, HostError> {
    unsafe {
        let local = ((**env).v1_1.FindClass)(env, name.as_ptr());
        if local.is_null() {
            describe_and_clear(env);
            return Err(HostError::Bridge(format!("class {name:?} not found on the plugin host classpath")));
        }
        let global = ((**env).v1_1.NewGlobalRef)(env, local);
        ((**env).v1_1.DeleteLocalRef)(env, local);
        Ok(global as jclass)
    }
}

impl PluginHost {
    pub fn start(config: HostConfig, facade: Arc<dyn ServerFacade>) -> Result<PluginHost, HostError> {
        natives::install_facade(facade);
        natives::reset_listening();
        let jvm_config = JvmConfig { java_home: config.java_home.clone(), classpath: config.classpath.clone(), heap_mb: config.heap_mb, extra_args: config.extra_jvm_args.clone(), server_dir: config.server_dir.clone() };
        let vm = jvm::create(&jvm_config).map_err(HostError::Jvm)?;
        let ids = vm
            .attach_current_thread(|env| -> Result<Ids, HostError> {
                let natives_class = env.find_class(jni_str!("dev/rzmc/bridge/Natives")).map_err(|e| HostError::Jni(e.to_string()))?;
                natives::register(env, &natives_class).map_err(|e| HostError::Jni(e.to_string()))?;
                let raw = env.get_raw();
                unsafe {
                    let rzmc = global_class(raw, c"dev/rzmc/bridge/Rzmc")?;
                    let bridge = global_class(raw, c"dev/rzmc/bridge/EventBridge")?;
                    let string_class = global_class(raw, c"java/lang/String")?;
                    natives::set_string_class(string_class);
                    Ok(Ids {
                        rzmc,
                        bridge,
                        boot: static_method(raw, rzmc, c"boot", c"(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V")?,
                        load: static_method(raw, rzmc, c"load", c"(I)I")?,
                        enable: static_method(raw, rzmc, c"enable", c"(I)V")?,
                        tick: static_method(raw, rzmc, c"tick", c"(J)V")?,
                        execute: static_method(raw, rzmc, c"executeCommand", c"(ZJJLjava/lang/String;[Ljava/lang/String;)Z")?,
                        execute_block: static_method(raw, rzmc, c"executeBlockCommand", c"(Ljava/lang/String;IIILjava/lang/String;Ljava/lang/String;[Ljava/lang/String;)Ljava/lang/String;")?,
                        tab: static_method(raw, rzmc, c"tabComplete", c"(ZJJLjava/lang/String;[Ljava/lang/String;)[Ljava/lang/String;")?,
                        plugin_count: static_method(raw, rzmc, c"pluginCount", c"()I")?,
                        describe: static_method(raw, rzmc, c"describePlugins", c"()Ljava/lang/String;")?,
                        shutdown: static_method(raw, rzmc, c"shutdown", c"()V")?,
                        event_names: static_method(raw, rzmc, c"eventNames", c"()Ljava/lang/String;")?,
                        host_perm: static_method(raw, rzmc, c"hostHasPermission", c"(JJLjava/lang/String;)Z")?,
                        fire: static_method(raw, bridge, c"fire", c"(IJJLjava/lang/String;Ljava/lang/String;[I[D)I")?,
                        fire_named: static_method(raw, bridge, c"fireNamed", c"(Ljava/lang/String;[Ljava/lang/String;)I")?,
                        result_string: static_method(raw, bridge, c"resultString", c"()Ljava/lang/String;")?,
                        result_doubles: static_method(raw, bridge, c"resultDoubles", c"()[D")?,
                        generate: static_method(raw, rzmc, c"generateChunk", c"(Ljava/lang/String;II)[B")?,
                        has_generator: static_method(raw, rzmc, c"hasGenerator", c"(Ljava/lang/String;)Z")?,
                        string_class,
                    })
                }
            })
            .map_err(|e: HostError| e)?;
        let host = PluginHost { vm, ids, config };
        host.boot()?;
        Ok(host)
    }

    fn env(&self) -> RawEnv {
        THREAD_ENV.with(|c| {
            let mut e = c.get();
            if e.is_null() {
                let _ = self.vm.attach_current_thread(|env| -> Result<(), jni::errors::Error> {
                    e = env.get_raw();
                    Ok(())
                });
                c.set(e);
            }
            e
        })
    }

    pub fn attach_current_thread(&self) {
        let _ = self.env();
    }

    unsafe fn check(&self, env: RawEnv, what: &str) -> bool {
        unsafe {
            if exception_pending(env) {
                describe_and_clear(env);
                natives_log(&format!("Java exception while calling {what}"));
                true
            } else {
                false
            }
        }
    }

    fn boot(&self) -> Result<(), HostError> {
        let _java = java_call();
        let env = self.env();
        unsafe {
            let f = &(**env).v1_1;
            push_frame(env, 16);
            let a = new_string(env, &self.config.server_dir.to_string_lossy());
            let b = new_string(env, &self.config.minecraft_version);
            let c = new_string(env, &self.config.server_version);
            let args = [jvalue { l: a }, jvalue { l: b }, jvalue { l: c }];
            (f.CallStaticVoidMethodA)(env, self.ids.rzmc, self.ids.boot, args.as_ptr());
            let failed = self.check(env, "Rzmc.boot");
            pop_frame(env);
            if failed {
                return Err(HostError::Bridge("Rzmc.boot threw".to_string()));
            }
        }
        Ok(())
    }

    pub fn event_names(&self) -> String {
        let _java = java_call();
        let env = self.env();
        unsafe {
            let f = &(**env).v1_1;
            push_frame(env, 16);
            let s = (f.CallStaticObjectMethodA)(env, self.ids.rzmc, self.ids.event_names, ptr::null());
            let out = get_string(env, s as jstring);
            pop_frame(env);
            out
        }
    }

    pub fn load_plugins(&self) -> i32 {
        let _java = java_call();
        let env = self.env();
        unsafe {
            let f = &(**env).v1_1;
            push_frame(env, 16);
            let args = [jvalue { i: 0 }];
            let n = (f.CallStaticIntMethodA)(env, self.ids.rzmc, self.ids.load, args.as_ptr());
            self.check(env, "Rzmc.load");
            pop_frame(env);
            n
        }
    }

    pub fn enable_stage(&self, stage: Stage) {
        let _java = java_call();
        let env = self.env();
        unsafe {
            let f = &(**env).v1_1;
            push_frame(env, 16);
            let args = [jvalue { i: if stage == Stage::Startup { 0 } else { 1 } }];
            (f.CallStaticVoidMethodA)(env, self.ids.rzmc, self.ids.enable, args.as_ptr());
            self.check(env, "Rzmc.enable");
            pop_frame(env);
        }
    }

    pub fn tick(&self, tick: u64) {
        let _java = java_call();
        let env = self.env();
        unsafe {
            let f = &(**env).v1_1;
            let args = [jvalue { j: tick as jlong }];
            (f.CallStaticVoidMethodA)(env, self.ids.rzmc, self.ids.tick, args.as_ptr());
            self.check(env, "Rzmc.tick");
        }
    }

    pub fn is_listening(&self, kind: EventKind) -> bool {
        natives::is_listening(kind.index())
    }

    pub fn fire(&self, event: &HostEvent) -> EventOutcome {
        let kind = event.kind();
        if !natives::is_listening(kind.index()) {
            return EventOutcome::default();
        }
        let args = event.args();
        let _java = java_call();
        let env = self.env();
        let (hi, lo) = args.id.as_u64_pair();
        unsafe {
            let f = &(**env).v1_1;
            push_frame(env, 32);
            let a = new_string(env, args.a);
            let b = new_string(env, &args.b);
            let ints = if args.ints.is_empty() { ptr::null_mut() } else { new_int_array(env, &args.ints) };
            let doubles = if args.doubles.is_empty() { ptr::null_mut() } else { new_double_array(env, &args.doubles) };
            let call = [jvalue { i: kind.index() as jint }, jvalue { j: hi as jlong }, jvalue { j: lo as jlong }, jvalue { l: a }, jvalue { l: b }, jvalue { l: ints as jobject }, jvalue { l: doubles as jobject }];
            let flags = (f.CallStaticIntMethodA)(env, self.ids.bridge, self.ids.fire, call.as_ptr());
            if self.check(env, "EventBridge.fire") {
                pop_frame(env);
                return EventOutcome::default();
            }
            let mut out = EventOutcome { cancelled: flags & EventOutcome::CANCELLED != 0, flag_a: flags & EventOutcome::FLAG_A != 0, flag_b: flags & EventOutcome::FLAG_B != 0, ..Default::default() };
            if flags & EventOutcome::HAS_STRING != 0 {
                let s = (f.CallStaticObjectMethodA)(env, self.ids.bridge, self.ids.result_string, ptr::null());
                out.text = Some(get_string(env, s as jstring));
            }
            if flags & EventOutcome::HAS_DOUBLES != 0 {
                let d = (f.CallStaticObjectMethodA)(env, self.ids.bridge, self.ids.result_doubles, ptr::null());
                out.numbers = read_double_array(env, d as jni::sys::jdoubleArray);
            }
            pop_frame(env);
            out
        }
    }

    pub fn is_listening_name(&self, name: &str) -> bool {
        natives::is_listening_class(name)
    }

    pub fn listening_names(&self) -> Vec<String> {
        natives::listening_classes()
    }

    pub fn fire_named(&self, class: &str, args: &[String]) -> EventOutcome {
        if !natives::is_listening_class(class) {
            return EventOutcome::default();
        }
        self.dispatch_named(class, args)
    }

    pub fn dispatch_named(&self, class: &str, args: &[String]) -> EventOutcome {
        let _java = java_call();
        let env = self.env();
        unsafe {
            let f = &(**env).v1_1;
            push_frame(env, 32);
            let name = new_string(env, class);
            let arr = new_string_array(env, self.ids.string_class, args);
            let call = [jvalue { l: name }, jvalue { l: arr as jobject }];
            let flags = (f.CallStaticIntMethodA)(env, self.ids.bridge, self.ids.fire_named, call.as_ptr());
            if self.check(env, "EventBridge.fireNamed") {
                pop_frame(env);
                return EventOutcome::default();
            }
            let mut out = EventOutcome { cancelled: flags & EventOutcome::CANCELLED != 0, ..Default::default() };
            if flags & EventOutcome::HAS_STRING != 0 {
                let s = (f.CallStaticObjectMethodA)(env, self.ids.bridge, self.ids.result_string, ptr::null());
                let text = get_string(env, s as jstring);
                for part in text.split('\u{1}') {
                    if let Some((k, v)) = part.split_once('=') {
                        out.changes.push((k.to_string(), v.to_string()));
                    }
                }
                out.text = Some(text);
            }
            pop_frame(env);
            out
        }
    }

    pub fn execute_command(&self, sender: Sender, label: &str, args: &[&str]) -> bool {
        let _java = java_call();
        let env = self.env();
        let (console, hi, lo) = sender_parts(sender);
        unsafe {
            let f = &(**env).v1_1;
            push_frame(env, 32);
            let l = new_string(env, label);
            let owned: Vec<String> = args.iter().map(|s| s.to_string()).collect();
            let arr = new_string_array(env, self.ids.string_class, &owned);
            let call = [jvalue { z: jbool(console) }, jvalue { j: hi }, jvalue { j: lo }, jvalue { l: l }, jvalue { l: arr as jobject }];
            let r = (f.CallStaticBooleanMethodA)(env, self.ids.rzmc, self.ids.execute, call.as_ptr());
            self.check(env, "Rzmc.executeCommand");
            pop_frame(env);
            r
        }
    }

    pub fn execute_block_command(&self, world: &str, pos: [i32; 3], name: &str, label: &str, args: &[&str]) -> Option<String> {
        let _java = java_call();
        let env = self.env();
        unsafe {
            let f = &(**env).v1_1;
            push_frame(env, 32);
            let w = new_string(env, world);
            let n = new_string(env, name);
            let l = new_string(env, label);
            let owned: Vec<String> = args.iter().map(|s| s.to_string()).collect();
            let arr = new_string_array(env, self.ids.string_class, &owned);
            let call = [jvalue { l: w }, jvalue { i: pos[0] }, jvalue { i: pos[1] }, jvalue { i: pos[2] }, jvalue { l: n }, jvalue { l: l }, jvalue { l: arr as jobject }];
            let r = (f.CallStaticObjectMethodA)(env, self.ids.rzmc, self.ids.execute_block, call.as_ptr());
            self.check(env, "Rzmc.executeBlockCommand");
            let out = if r.is_null() { None } else { Some(get_string(env, r as jstring)) };
            pop_frame(env);
            out
        }
    }

    pub fn tab_complete(&self, sender: Sender, label: &str, args: &[&str]) -> Vec<String> {
        let _java = java_call();
        let env = self.env();
        let (console, hi, lo) = sender_parts(sender);
        unsafe {
            let f = &(**env).v1_1;
            push_frame(env, 32);
            let l = new_string(env, label);
            let owned: Vec<String> = args.iter().map(|s| s.to_string()).collect();
            let arr = new_string_array(env, self.ids.string_class, &owned);
            let call = [jvalue { z: jbool(console) }, jvalue { j: hi }, jvalue { j: lo }, jvalue { l: l }, jvalue { l: arr as jobject }];
            let r = (f.CallStaticObjectMethodA)(env, self.ids.rzmc, self.ids.tab, call.as_ptr());
            self.check(env, "Rzmc.tabComplete");
            let out = read_string_array(env, r as jni::sys::jobjectArray);
            pop_frame(env);
            out
        }
    }

    pub fn player_has_permission(&self, player: Uuid, permission: &str) -> bool {
        let _java = java_call();
        let env = self.env();
        let (hi, lo) = player.as_u64_pair();
        unsafe {
            let f = &(**env).v1_1;
            push_frame(env, 16);
            let p = new_string(env, permission);
            let call = [jvalue { j: hi as jlong }, jvalue { j: lo as jlong }, jvalue { l: p }];
            let r = (f.CallStaticBooleanMethodA)(env, self.ids.rzmc, self.ids.host_perm, call.as_ptr());
            self.check(env, "Rzmc.hostHasPermission");
            pop_frame(env);
            r
        }
    }

    pub fn generate_chunk(&self, world: &str, cx: i32, cz: i32) -> Option<Vec<u8>> {
        let _java = java_call();
        let env = self.env();
        unsafe {
            let f = &(**env).v1_1;
            push_frame(env, 16);
            let w = new_string(env, world);
            let args = [jvalue { l: w }, jvalue { i: cx }, jvalue { i: cz }];
            let r = (f.CallStaticObjectMethodA)(env, self.ids.rzmc, self.ids.generate, args.as_ptr());
            let failed = self.check(env, "Rzmc.generateChunk");
            let out = if failed { None } else { read_byte_array(env, r as jni::sys::jbyteArray) };
            pop_frame(env);
            out
        }
    }

    pub fn has_generator(&self, world: &str) -> bool {
        let _java = java_call();
        let env = self.env();
        unsafe {
            let f = &(**env).v1_1;
            push_frame(env, 16);
            let w = new_string(env, world);
            let args = [jvalue { l: w }];
            let r = (f.CallStaticBooleanMethodA)(env, self.ids.rzmc, self.ids.has_generator, args.as_ptr());
            self.check(env, "Rzmc.hasGenerator");
            pop_frame(env);
            r
        }
    }

    pub fn plugin_count(&self) -> i32 {
        let _java = java_call();
        let env = self.env();
        unsafe { ((**env).v1_1.CallStaticIntMethodA)(env, self.ids.rzmc, self.ids.plugin_count, ptr::null()) }
    }

    pub fn describe_plugins(&self) -> String {
        let _java = java_call();
        let env = self.env();
        unsafe {
            let f = &(**env).v1_1;
            push_frame(env, 16);
            let s = (f.CallStaticObjectMethodA)(env, self.ids.rzmc, self.ids.describe, ptr::null());
            let out = get_string(env, s as jstring);
            pop_frame(env);
            out
        }
    }

    pub fn shutdown(self, destroy_vm: bool) {
        let java = java_call();
        let env = self.env();
        unsafe {
            let f = &(**env).v1_1;
            push_frame(env, 16);
            (f.CallStaticVoidMethodA)(env, self.ids.rzmc, self.ids.shutdown, ptr::null());
            self.check(env, "Rzmc.shutdown");
            pop_frame(env);
        }
        drop(java);
        if destroy_vm {
            unsafe {
                let _ = self.vm.destroy();
            }
        }
        natives::clear_facade();
    }

    pub fn vm(&self) -> &JavaVM {
        &self.vm
    }
}

pub struct JavaHooks {
    pub enter: fn() -> u32,
    pub exit: fn(u32),
}

static JAVA_HOOKS: std::sync::OnceLock<JavaHooks> = std::sync::OnceLock::new();

pub fn set_java_hooks(hooks: JavaHooks) {
    let _ = JAVA_HOOKS.set(hooks);
}

pub struct JavaCall(u32);

pub fn java_call() -> JavaCall {
    JavaCall(JAVA_HOOKS.get().map_or(0, |h| (h.enter)()))
}

impl Drop for JavaCall {
    fn drop(&mut self) {
        if let Some(h) = JAVA_HOOKS.get() {
            (h.exit)(self.0);
        }
    }
}

fn natives_log(msg: &str) {
    eprintln!("[rzmc-plugin-host] {msg}");
}

fn sender_parts(sender: Sender) -> (bool, jlong, jlong) {
    match sender {
        Sender::Console => (true, 0, 0),
        Sender::Player(id) => {
            let (hi, lo) = id.as_u64_pair();
            (false, hi as jlong, lo as jlong)
        }
    }
}

