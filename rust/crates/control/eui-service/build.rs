fn main() {
    println!("cargo:rerun-if-env-changed=EUI_BUILD_VERSION");
    let value = std::env::var("EUI_BUILD_VERSION").unwrap_or_default();
    println!("cargo:rustc-env=EUI_BUILD_VERSION={}", value.trim());
}
