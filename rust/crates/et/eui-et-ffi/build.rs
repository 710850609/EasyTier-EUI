fn main() {
    println!("cargo:rerun-if-env-changed=EUI_FFI_VERSION");
    let value = std::env::var("EUI_FFI_VERSION").unwrap_or_default();
    println!("cargo:rustc-env=EUI_FFI_VERSION={}", value.trim());
}
