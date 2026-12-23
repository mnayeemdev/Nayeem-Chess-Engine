# Profile-guided optimization of the Rust engine

Issue #20. Profile-guided optimization (PGO) builds the engine twice: first with counters,
which a training run fills, then again with these counts, so that the compiler knows which
code is hot. It must not change what the engine does: the optimized build has the same
`bench` and passes the same comparisons with the C++ engine.

**Result, 22 December 2026: PGO works on Windows with the target `x86_64-pc-windows-gnullvm`,
but gives no measurable speed gain.** Against the same source, compiler and target without
PGO, both built with `-C target-cpu=x86-64-v3 -C target-feature=+avxvnni` for the processor of
the measurements: 1.001 (95 %: 0.988 to 1.015) with one thread on `bench`, 0.996 (0.983 to
1.010) with eight threads, and the same on 40 held-out positions. The Windows packages therefore stay
without PGO, built for `x86_64-pc-windows-gnu`. The measurements are in the
[performance review](PERFORMANCE_REVIEW.md#profile-guided-optimization).

## Why it fails with the usual Windows toolchain

The Windows packages are built for `x86_64-pc-windows-gnu`. Its Rust standard library has no
profiler runtime, so `-Cprofile-generate` fails, with Rust 1.100.1:

```text
error[E0463]: can't find crate for `profiler_builtins`
  |
  = note: the compiler may have been built without the profiler runtime
```

Without `--target` the build script fails first, with `--target` the engine itself. Rust
stopped building the runtime for the MinGW targets in June 2024, because it was broken and
untested there ([rust-lang/rust#122613](https://github.com/rust-lang/rust/pull/122613)). The
distribution still builds it for `x86_64-pc-windows-msvc` and `x86_64-pc-windows-gnullvm`
(`src/ci/github-actions/jobs.yml` of rust-lang/rust). The packages of Rust 1.100.1 confirm
it: `rust-std` for `windows-gnu` has no `libprofiler_builtins`, those for `windows-gnullvm`
and `windows-msvc` have it. A profile from another target cannot be used instead: the symbol
names contain a hash that depends on the target, and a `windows-gnu` build with a profile from
`windows-gnullvm` found no profile for 391 functions of the engine.

## The route on Windows: `x86_64-pc-windows-gnullvm`

The same MinGW-w64 basis with LLVM tools instead of GCC and binutils, and the Universal C
Runtime instead of `msvcrt.dll`. It is a tier 2 target with host tools, available on stable
Rust; the version stays that of `rust/rust-toolchain.toml`, and the usual build is not
changed. Prerequisites, once, in the folder `rust`:

```bash
rustup target add x86_64-pc-windows-gnullvm
rustup component add llvm-tools          # llvm-profdata of the same LLVM version as rustc
```

and the linker `x86_64-w64-mingw32-clang` on the path, from [MSYS2](https://www.msys2.org)
with the CLANG64 environment (`pacman -S mingw-w64-clang-x86_64-clang
mingw-w64-clang-x86_64-lld`) or from [llvm-mingw](https://github.com/mstorsjo/llvm-mingw).
Then, from the repository with the network in `src/`:

```bash
RUSTFLAGS="-C target-cpu=x86-64-v3" python3 scripts/rust_pgo.py --target x86_64-pc-windows-gnullvm
```

The result is `rust/target/pgo/nayeem.exe`. It needs no DLL of MSYS2 or of the compiler, only
Windows libraries and the Universal C Runtime, which is part of Windows 10 and 11.
On Linux the usual target has the runtime: `python3 scripts/rust_pgo.py`.

`x86_64-pc-windows-msvc` also has the runtime, but needs the Visual Studio Build Tools
(`link.exe` and the Windows SDK). They are not installed on the computer of these
measurements (installing them needs administrator rights and the Visual Studio licence), so
its speed was not measured. The workflow below builds it on GitHub's Windows runners, which
have the Build Tools, with a static C runtime:

```bash
RUSTFLAGS="-C target-feature=+crt-static" python scripts/rust_pgo.py --target x86_64-pc-windows-msvc
```

There, on 22 December 2026, it had no profile warning, the expected `bench`, passed the 25 UCI
tests and imported only Windows libraries, not even the Universal C Runtime.

## What the script does

[`scripts/rust_pgo.py`](../../scripts/rust_pgo.py), Python standard library only:

1. Checks that the target has the profiler runtime and that `llvm-profdata` exists, and
   explains what to install if not.
2. Builds an instrumented engine with `-Cprofile-generate`.
3. Trains it, in less than a minute here: eight self-play games from different openings with one thread
   and 20,000 nodes per move, one game with up to eight threads on a clock, one Chess960 game,
   perft and evaluation of five positions, and short games with the AVX2, the SSSE3 and the scalar NNUE
   code, which builds for several processors choose at the start (a build for AVX-VNNI always
   uses its own code, so these games train that). No position of `bench` is searched, but two
   of the five perft positions are also `bench` positions. The 40 held-out positions of the
   measurements are not used at all.
4. Merges the profiles with `llvm-profdata` of the toolchain.
5. Builds the optimized engine with `-Cprofile-use` and
   `-Cllvm-args=-pgo-warn-missing-function`. Any warning, about a function without a profile
   or with a different control flow, stops the script: the profile must come from exactly
   this source and these options. A deliberately mismatched profile (other `RUSTFLAGS`) gave
   11 such warnings.
6. Checks the `bench` signature against `--bench` or the last `Bench:` in the git log.

Instrumented builds, profiles and executables stay in `rust/target/pgo`, outside Git. The
[workflow `Rust PGO`](../../.github/workflows/rust-pgo.yml) runs the script on Linux and on
Windows with `x86_64-pc-windows-gnullvm` and `x86_64-pc-windows-msvc` when the script, the
workflow or the Rust version changes, and can be started by hand.

## Limits

- **Not reproducible bit for bit.** The game on a clock with several threads depends on
  timing, so two trainings give different counts and different code: a line diff of the
  disassemblies of two builds has 30,817 changed lines, of about 146,500 instructions each.
  Both have the same `bench`. Without PGO, two builds of the same source for `windows-gnu`
  differed only in 5 bytes of the header, the link time and the checksum.
- **The training runs on the building computer**, which must have the instructions of
  `RUSTFLAGS`. Code that its processor cannot run, for example the AVX-VNNI code on a
  processor without it, gets no counts and is optimized as cold.
- **Universal C Runtime** instead of `msvcrt.dll`, as in the present packages. It is part of
  Windows 10 and 11, which the Rust targets for Windows require anyway.
