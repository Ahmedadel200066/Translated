# Building the Windows executable from Linux

Status: verified 29 December 2026. The executable builds and links; it has never been
run on Windows, because the build machine has no Windows and cannot install Wine.

## Toolchain

- rustup with the `x86_64-pc-windows-gnu` target
- llvm-mingw (ucrt, linux-x86_64 build):
  https://github.com/mstorsjo/llvm-mingw/releases/download/20261215/llvm-mingw-20261215-ucrt-ubuntu-22.04-x86_64.tar.xz

Two fixes are needed because rustc's windows-gnu target asks for libgcc, which llvm-mingw
does not ship:

1. Create an empty `libgcc.a` with `ar rcs` inside
   `<toolchain>/x86_64-w64-mingw32/lib/`.
2. Copy `libunwind.a` over `libgcc_eh.a` in the same directory. Without this the link
   fails on `_Unwind_Resume` and friends.

`.cargo/config.toml` sets the linker:

```toml
[target.x86_64-pc-windows-gnu]
linker = "x86_64-w64-mingw32-gcc"
```

Build:

```sh
cargo build --release --target x86_64-pc-windows-gnu -p translated-win
```

Output: `target/x86_64-pc-windows-gnu/release/translated.exe`, a PE32+ x86-64 binary of
about 1.3 MB with no runtime dependencies beyond Windows itself.

## What this does not give us

CTranslate2 and the Bergamot engine are C++ libraries. The Windows CTranslate2 build on
PyPI is MSVC-mangled and exports no C API, so a mingw-linked Rust binary cannot call it.
Any engine that ships in the Windows build has to be pure Rust, or the C++ library has to
be built for Windows with mingw, which is a multi-day job.

## The SIMD kernel on Windows (fixed)

The accelerated int8 GEMM is a C++ shim over vendored gemmology and xsimd headers. It did not
compile for `x86_64-pc-windows-gnu` because mingw's libc++ does not expose `std::aligned_alloc`
(the shim uses it for 64-byte-aligned buffers). The vendored copy in `vendor/fxtranslate` adds a
`_WIN32` branch that uses `_aligned_malloc` and `_aligned_free` instead, wired in through
`[patch.crates-io]` in the workspace manifest.

Build the Windows binaries with the shim required, so a silent fallback cannot happen again:

```sh
export CXX_x86_64_pc_windows_gnu=x86_64-w64-mingw32-clang++
export FXTRANSLATE_REQUIRE_SIMD=1
cargo build --release --target x86_64-pc-windows-gnu -p translated-win -p translated-cli
```

Verified by symbols rather than by a clean build: both Windows executables contain the shim's
gemmology strings, which the scalar-only build did not.

## The SIMD kernel before the fix (kept for the record)

`fxtranslate`'s accelerated int8 GEMM is a C++ shim over the vendored gemmology and xsimd
headers. For `x86_64-pc-windows-gnu` the build script compiles it and fails:

```
src/gemmology_shim.cpp:78: error: reference to unresolved using declaration
src/gemmology_shim.cpp:78: error: excess elements in scalar initializer
```

at `constexpr size_t kRegElems = xsimd::batch<int8_t, Arch>::size;`, with both
`x86_64-w64-mingw32-g++` and `x86_64-w64-mingw32-clang++`, `-mavx2` passed, and
`FXTRANSLATE_REQUIRE_SIMD=1` set. xsimd does not expose the AVX2 batch for this target in the
vendored headers.

The crate's build script treats that as a warning and falls back to its scalar kernel, so the
Windows binary builds and runs but the int8 GEMM is scalar: expect roughly 800 ms per sentence
instead of the 70-87 ms measured on Linux, and a short word or line is proportionally cheaper.
Verified by inspection: the Linux binary contains the shim's symbols, the Windows one does not.

Fixing it means either patching the shim/xsimd include for mingw, or moving the GEMM to a
pure-Rust SIMD path. Until then the Windows build is correct but slow.
