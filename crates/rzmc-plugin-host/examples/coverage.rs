use rzmc_plugin_host::toolchain;

fn main() {
    let root = toolchain::workspace_root();
    let build = toolchain::build_bridge(&root).expect("bridge build");
    print!("{}", toolchain::coverage_report(&build, &root).expect("coverage"));
}
