//! Keeps `torch_cuda.dll` linked into `smithy`, when torch has one, and compiles the fused AdamW's C++
//! call (`compile_fused_adamw`).
//!
//! Nothing in `smithy` calls a CUDA-only symbol directly, so the MSVC linker drops
//! `torch_cuda.dll` as unused; CUDA registers itself with libtorch only once that library is loaded,
//! so `Device::cuda_if_available()` then silently falls back to the CPU. Forcing one of its symbols
//! in keeps the library. `smithy` only: no other target links libtorch.
//!
//! A CPU-only libtorch (a machine without a GPU, where `smithy` only runs jobs that need no training)
//! has no `torch_cuda.dll`, so nothing would define the forced symbol and the link would fail: the
//! symbol is forced in only when that file exists, the same test torch-sys uses to link
//! `torch_cuda` at all.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc");
    if msvc {
        // The folder torch-sys builds against, as `.cargo/config.toml` sets it.
        println!("cargo:rerun-if-env-changed=LIBTORCH");
        let libtorch = std::env::var("LIBTORCH").expect("`.cargo/config.toml` sets LIBTORCH");
        let libtorch = std::path::Path::new(&libtorch);
        let torch_lib = libtorch.join("lib");
        // A directory's mtime changes when files are added or removed in it, so reinstalling libtorch
        // (CPU to CUDA, or back) reruns this script.
        println!("cargo:rerun-if-changed={}", torch_lib.display());
        if torch_lib.join("torch_cuda.dll").exists() {
            // `int at::cuda::warp_size()`, decorated.
            println!("cargo:rustc-link-arg-bin=smithy=/INCLUDE:?warp_size@cuda@at@@YAHXZ");
        }
        compile_fused_adamw(&libtorch.join("include"));
    }
}

/// Compiles `src/fused_adamw.cpp`, the C++ call `fused_adamw.rs` makes, against libtorch's headers, in
/// the C++ version they are written for, as torch-sys compiles its own.
fn compile_fused_adamw(torch_include: &std::path::Path) {
    println!("cargo:rerun-if-changed=src/fused_adamw.cpp");
    cc::Build::new()
        .cpp(true)
        .warnings(false)
        .include(torch_include)
        .flag("/std:c++20")
        // Exceptions unwind as the standard says: the function catches libtorch's.
        .flag("/EHsc")
        .file("src/fused_adamw.cpp")
        .compile("smithy_fused_adamw");
}