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
