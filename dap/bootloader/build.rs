use std::env;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;

fn main() {
    // Put `memory.x` in the output dir and on the linker search path. The actual
    // `-Tlink.x` / `-Tdefmt.x` come from the repo's thumbv7em RUSTFLAGS (the same
    // way board-h7a3 is built); we deliberately do NOT add them here to avoid
    // doubling them when a parent .cargo/config.toml already supplies them.
    let out = &PathBuf::from(env::var_os("OUT_DIR").unwrap());
    File::create(out.join("memory.x"))
        .unwrap()
        .write_all(include_bytes!("memory.x"))
        .unwrap();
    println!("cargo:rustc-link-search={}", out.display());
    println!("cargo:rerun-if-changed=memory.x");

    println!("cargo:rustc-link-arg-bins=--nmagic");
}
