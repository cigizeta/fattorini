//! Keeps `torch_cuda.dll` linked into `smithy`, when torch has one, and compiles the fused AdamW's C++
//! call (`compile_fused_adamw_call`) and the TorchScript module its test compares it with
//! (`compile_fused_adamw`).
//!
//! Nothing in `smithy` calls a CUDA-only symbol directly, so the MSVC linker drops
//! `torch_cuda.dll` as unused; CUDA registers itself with libtorch only once that library is loaded,
//! so `Device::cuda_if_available()` then silently falls back to the CPU. Forcing one of its symbols
//! in keeps the library. `smithy` only: no other target links libtorch.
//!
//! A CPU-only torch wheel (a machine without a GPU, where `smithy` only runs jobs that need no training)
//! has no `torch_cuda.dll`, so nothing would define the forced symbol and the link would fail: the
//! symbol is forced in only when that file exists, the same test torch-sys uses to link
//! `torch_cuda` at all.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc");
    if msvc {
        // `bin/smithy` only runs with this repository's own `.fattorini` venv active, so torch's
        // libraries are always here on Windows: the repository root is two levels above this crate.
        let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
        let torch_lib = std::path::Path::new(&manifest_dir).join("../../.fattorini/Lib/site-packages/torch/lib");
        // A directory's mtime changes when files are added or removed in it, so reinstalling torch
        // (CPU wheel to CUDA wheel, or back) reruns this script.
        println!("cargo:rerun-if-changed={}", torch_lib.display());
        if torch_lib.join("torch_cuda.dll").exists() {
            // `int at::cuda::warp_size()`, decorated.
            println!("cargo:rustc-link-arg-bin=smithy=/INCLUDE:?warp_size@cuda@at@@YAHXZ");
        }
        compile_fused_adamw(&manifest_dir);
        compile_fused_adamw_call(&torch_lib.join("../include"));
    }
}

/// Compiles `src/fused_adamw.cpp`, the C++ call `fused_adamw.rs` makes, against libtorch's headers, in
/// the C++ version they are written for, as torch-sys compiles its own.
fn compile_fused_adamw_call(torch_include: &std::path::Path) {
    println!("cargo:rerun-if-changed=src/fused_adamw.cpp");
    cc::Build::new()
        .cpp(true)
        .warnings(false)
        .include(torch_include)
        .flag("/std:c++17")
        // Exceptions unwind as the standard says: the function catches libtorch's.
        .flag("/EHsc")
        .file("src/fused_adamw.cpp")
        .compile("smithy_fused_adamw");
}

/// Compiles `src/fused_adamw.py` to TorchScript with the venv's Python, into `OUT_DIR`, where
/// `fused_adamw.rs` embeds it. Rebuilt when the script changes or torch is reinstalled (the torch
/// lib directory's rerun above), so the module always matches the libtorch smithy runs on.
fn compile_fused_adamw(manifest_dir: &str) {
    let manifest_dir = std::path::Path::new(manifest_dir);
    let script = manifest_dir.join("src/fused_adamw.py");
    println!("cargo:rerun-if-changed={}", script.display());
    let python = manifest_dir.join("../../.fattorini/Scripts/python.exe");
    let output = std::path::Path::new(&std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("fused_adamw.pt");
    let status = std::process::Command::new(&python)
        .arg(&script)
        .arg(&output)
        .status()
        .unwrap_or_else(|error| panic!("could not run {}: {error}", python.display()));
    assert!(status.success(), "{} {} failed: {status}", python.display(), script.display());
}
