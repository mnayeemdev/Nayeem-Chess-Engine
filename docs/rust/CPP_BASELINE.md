# C++ baseline

The reference for the [Rust port](README.md). This report was written after the tag was
created, so it is not contained in the tagged source itself.

It describes the baseline of 21 December 2026. From 22 December 2026 the reference was
Stockfish `358d1948` with bench 2363272, tag `nayeem-cpp-baseline-20261222`, the C++ source of
11.0.0 and 11.0.1. Its executables were built and tested locally, but not archived as described
below. Pull request #54 moves the reference to Stockfish `a41917b9` with the network
`nn-c4ea7c94357a.nnue` and bench 2812857, tag `nayeem-cpp-baseline-20261224`, the C++ source of
11.0.2. Pull request #67 moves it to Stockfish `3d0c5c22` and pull request #76 to `eddeb1ef`,
with the same network and bench. Pull request #84 moves it to `081a29c1` with the network
`nn-36f9fbc7c134.nnue` and bench 2753196, the C++ source of 11.1.0, which is `src/` of the tag
`v11.1.0`. The updates of 29 December 2026 (#89, #93, #95) move it to `bdd7e18e` and then to
`2d917461` with the same network and bench, see [UPSTREAM_SYNC.md](../UPSTREAM_SYNC.md); this is
the C++ source of 11.2.0, `src/` of the tag `v11.2.0`. The update of 31 December 2026 (#107, #108)
moves it to `69c51ed5` with the network `nn-68c2eb0df1cd.nnue` and bench 2753049, and the update
of 2 January 2027 (#111, #112) to `f520c97e` with the same network and bench 2828018, and then
(#115) to `2f36050f` with the same network and bench 2565935.

| | |
| --- | --- |
| Tag | `nayeem-cpp-baseline-20261221` (annotated) |
| Commit | `6c6711a8a0c12cde1ae12a12cf38643d3d7ee897`, the merge of pull request #1 |
| Reviewed head | `822d43f6e7a1120b54ea68693c91a75ab2c79174`, the same tree as the merge |
| Stockfish | `10aa82cd333ff871131e6f5f679ae766868ec93f` (2026-12-20) |
| Old Nayeem | `8eeff5631d2b4d79127ce52f4ed0d78601b7b5f9`, contained in the history |
| Network | `nn-f12a5c2e781c.nnue`, 138360528 bytes |
| Bench | 2253975 |

## Windows executables

Built on 21 December 2026 from a clean checkout of the commit above, with GCC 16.2.0
(MinGW-w64) in the MSYS2 MINGW64 environment.

| | Native | Portable |
| --- | --- | --- |
| File | `nayeem-x86-64-avxvnni.exe` | `nayeem-x86-64-universal.exe` |
| Command | `make profile-build ARCH=native COMP=mingw` | `make build ARCH=x86-64-universal COMP=mingw` |
| For | Processors with AVX-VNNI, such as the i9-14900HX | 64-bit Intel and AMD processors, chooses the code at startup |
| Version | `dev-20261221-6c6711a8` | `dev-20261221-6c6711a8` |
| Size | 142398452 bytes | 149428505 bytes |
| Bench | 2253975 | 2253975 |
| `tests/nayeem.py` | 25 of 25 | 25 of 25 |
| DLLs | Only `KERNEL32`, `msvcrt`, `SHELL32` | Only `KERNEL32`, `msvcrt`, `SHELL32` |

SHA-256:

```
8ea9b03e13e89c24b35311bf86349460f7a90766b6b52e6ea17b0068a661a923  nayeem-x86-64-avxvnni.exe
4b0abb484ca3726e1d95c7ab9ef82990b08fe10fd8171ddd15b874ec7b3fb3cf  nayeem-x86-64-universal.exe
```

The files are not in Git and not published. They are not signed. Another build of the same
source can have another checksum, because reproducible builds were not a goal and
`profile-build` depends on measurements. Compare the bench instead.

On the build machine the portable file used its AVX-VNNI code. The code for other
processors, including AVX-512, was not run.

## Validation

| Check | Result |
| --- | --- |
| [Workflow on the reviewed head][ci-pr] | All 5 jobs passed |
| [Workflow on the merge commit][ci-master] | All 5 jobs passed |
| Local tests | [Validation report](../VALIDATION_REPORT.md) |
| Review | [Findings and fixes](../PR1_REVIEW.md) |

The baseline is not stronger than Stockfish. With default options it searches the same.

[ci-pr]: https://github.com/mnayeemdev/Nayeem-Chess-Engine/actions/runs/50842121694
[ci-master]: https://github.com/mnayeemdev/Nayeem-Chess-Engine/actions/runs/50844238035
