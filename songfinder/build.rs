fn main() {
    // Link libpulse-simple BY SONAME. FuriOS ships the libpulse0 runtime
    // (libpulse-simple.so.0) without libpulse-dev's `.so` symlink, so the
    // usual `-lpulse-simple` would fail to resolve at link time. GNU
    // ld/gold/lld all support the `-l:NAME` exact-filename form, which
    // resolves against the default library search paths.
    //
    // NOTE: `cargo check` does not link, so this is only exercised by
    // `cargo build` (which happens on the phone, where libpulse0 exists).
    println!("cargo:rustc-link-arg=-l:libpulse-simple.so.0");
    println!("cargo:rerun-if-changed=build.rs");
}