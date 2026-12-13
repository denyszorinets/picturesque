//! Nothing to compile on Linux: this crate exists so that building it
//! downloads pyke's ONNX Runtime for `scripts/ort-dylib.sh` (ADR-0015).
//!
//! On Windows x86-64 it is the DLL itself: the script builds it with the
//! export enabled (see `build.rs`) and installs it as `onnxruntime.dll`.

#[cfg(all(windows, target_arch = "x86_64"))]
use ort_sys as _;
