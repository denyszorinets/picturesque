//! On Windows, makes the cdylib export `OrtGetApiBase` from pyke's static
//! ONNX Runtime, but only when `scripts/ort-dylib.sh` asks for it: in a
//! workspace build `ort` uses `load-dynamic`, nothing is linked, and the
//! symbol does not exist.

fn main() {
    println!("cargo:rerun-if-env-changed=PICTURESQUE_ORT_DYLIB_EXPORT");
    let windows = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows");
    if windows && std::env::var_os("PICTURESQUE_ORT_DYLIB_EXPORT").is_some() {
        println!("cargo:rustc-cdylib-link-arg=/INCLUDE:OrtGetApiBase");
        println!("cargo:rustc-cdylib-link-arg=/EXPORT:OrtGetApiBase");
    }
}
