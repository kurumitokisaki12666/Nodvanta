fn main() {
    println!("cargo:rerun-if-changed=migrations");
    let dist = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/dist");
    println!("cargo:rerun-if-changed={}", dist.display());
    assert!(
        dist.join("index.html").is_file(),
        "Missing web/dist/index.html. Build the dashboard first: cd web && npm ci && npm run build"
    );
}
