# Rattle feasibility audit for a port of the Nayeem Rust engine

Date: 2026-12-24. Read-only audit, made with Claude Code. Nothing was built,
installed or run with Docker, WSL or Bazel. There is no Rattle compiler on the test computer: an earlier bootstrap there on
19 December 2026 failed (see L). So **every statement below comes from documentation or source text, not from a compile or
a measurement.**

## Sources and method

- Rattle at commit `3237c1496bb7566637d2bacf51c67d8c984d4e56` ("Initial release"). Paths below are relative to the Rattle
  repository root at that commit. Read from a partial `git archive` and, for the rest (`rattle/compiler/**`,
  `rattle/logic/**`, `rattle/bazel/**`), with `git show 3237c149:<path>`. The full tree has 59,151 paths.
- GitHub API, 2026-12-24 (public metadata only): one commit (`3237c149`, 2026-12-17T18:59:25Z), 0 releases, 0 tags,
  `archived: false`, licence `Apache-2.0`, last push 2026-12-17T18:59:46Z.
- Our engine: `rust/` at `master` = `a760ebda` (v11.0.1), 12,625 lines in `rust/src`,
  no dependencies in `Cargo.toml`, plus `build.rs`. Counts below are from `git grep` on `origin/master`.
- Citation form: `path:line` and a short quote. "Not documented" means I searched the docs (and where useful the sources)
  and found nothing; it is not a claim that the feature is absent.
- "Earlier attempt" means the notes of the bootstrap attempt of 19 December 2026 on the test computer (Intel Core
  i9-14900HX, 31.6 GB, Windows 11 with Docker Desktop on WSL2). They are not in this repository.

## Verdict in brief

A Rattle program can express a chess engine: integers, `u128`, arrays, statics computed by `const fn`, structs, enums,
traits, generics including const generics, closures, `Vec`, `Box`, `Arc`, `Mutex`, `Condvar`, threads, all needed atomic
types, files, stdin/stdout, clocks, `f64` with `ln`/`log10`/`powf`. The Rust dialect (`.rs` files) accepts ordinary Rust with
run-time checks and proves it memory-safe without contracts, where proof generation succeeds.

An engine **equivalent to ours** (same search, same platforms, comparable speed) is not reachable as is:

1. Output is x86-64 Linux only; there is no Windows (PE/COFF, Win32) or macOS output.
2. There is no `core::arch`, no `#[target_feature]` (no target feature ever holds in `cfg`), no `asm!`, no runtime CPU
   detection. Our NNUE kernels (AVX2, AVX-VNNI, SSSE3: 134 intrinsic calls) must be rewritten with portable `Simd<T, N>` or
   verified `asm fn`. AVX-VNNI (VEX) has no mnemonic and no processor profile; `vpmulhw` is not in the `asm fn` instruction set.
3. There is no `include_bytes!`, so the 138 MB network can't be embedded.
4. No compiler can be built on this computer (32 GiB Linux host, 4–6 h bootstrap; no prebuilt binary or image exists).
5. Research preview, not maintained, not security audited, "do not use ... for production".

The rest (move generation, make/unmake, hashing, ordering, TT, search, UCI, book, threads) is portable with changes of
varying size. Whether such a port compiles, proves, keeps our bench signature and how fast it runs is **unknown until a
compiler exists**; there are no measurements.

---

## A. Status, warnings, licence, trusted base

- **Maintenance**: `README.md:3` "Research preview. Not maintained and not accepting contributions." GitHub API: a single
  commit, no releases, no tags (2026-12-24).
- **Security warning** (`README.md:5-6`, exact): "> [!WARNING] > Rattle is not security audited, so it should not be used for
  deployment or verification of untrusted or malicious code."
- **Production warning** (`README.md:72`, exact): "AnTT and Rattle both have known holes, and there may be more. Please do not use
  either for production use cases."
- **Unproved builds**: `README.md:76` "Rattle makes no guarantees for a program that's built without proofs." `rattle/README.md:42`
  "Rattle makes no guarantees for these builds, and even safe code can corrupt memory."
- **Licence**: `README.md:111` "The code is under the [Apache License 2.0](LICENSE), except where a folder's `NOTICE` or license file
  says otherwise." (GitHub reports `Apache-2.0`.) Apache-2.0 is compatible with distributing a GPL-3.0 engine built with it;
  the engine's own licence and Stockfish attribution would be unchanged. (Licence compatibility is my reading, not a Rattle doc.)
- **Trusted base** (`rattle/docs/THREAT_MODEL.md:21-27`): AnTT (kernel, elaborator, cache: "no person has read the kernel line
  by line"), the front end ("a bug in lowering source to MIR or in reading a contract means that we verify the wrong program or
  statement"), the MIR semantics and theorem statements, the x86 and Linux models, the driver, the unverified `rattle` executable
  and its bootstrap ("statically links AnTT and musl"), and Bazel with its caches.
- **Known front-end miscompilation**: `rattle/docs/THREAT_MODEL.md:63` the front end "[silently miscompiles some programs]";
  `:67` an AI audit "found dozens of bugs in the front end, foreign code support and contracts. Some are still open and unlisted,
  and since every search has found something, you should expect more."
- **What a proved build guarantees**: `THREAT_MODEL.md:11` "Has no undefined behavior, for any input and any thread schedule."
  `:15` "a program that overflows its stack immediately satisfies any contract". `:17` "We make no claims about time, memory
  usage or side channels".
- Consequence for us: correctness of a port must be shown by differential testing against C++/Rust in any case; a verdict
  covers MIR, not the source as read.

## B. Targets and hosts

- **Only output target**: `rattle/README.md:25` "Rattle only supports x86-64 Linux." `README.md:87` "We currently only support
  x86-64 Linux with no glibc." `rattle/docs/REFERENCE.md:44` "`#![targets("x86_64-linux")]` ... That is the only target so far."
  `rattle/logic/semantics/README.md:10` "The default, and the only one so far, is `x86_64-linux`."
- **CPU level**: x86-64-v3. `rattle/compiler/backend/codegen/optimizing/README.md:30` "The processor is the x86 model, at the version
  that the build takes, with the features of x86-64-v3." `THREAT_MODEL.md:33` "We assume an x86-64-v3 processor that our model
  covers". `rattle/docs/THREAT_MODEL_DETAILS.md:240` "Our model covers Intel's processors from Haswell, or Gracemont for small cores,
  and AMD's from Zen, but none that reports a feature or a CPUID leaf that is newer than the model ... Nothing checks the machine
  at startup." Whether a given recent CPU (for example the i9-14900HX of the tests) is "covered" is not documented.
- **Processor profiles** (exhaustive): `rattle/bazel/proofs.bzl:299` `values = ["", "x86-64-v3", "x86-64-v4+vbmi2+vnni+vpopcntdq"]`
  (also `rattle/compiler/cli/src/arguments.rt:829-830`). These only select which `asm fn` code runs.
- **libc / format**: without foreign code "the kernel starts the file itself" (`THREAT_MODEL_DETAILS.md:238`), i.e. a standalone
  Linux executable. With foreign code the system tools link an "image ... It may be static or dynamic" and "libc starts the process,
  and each Rattle thread is a pthread" (`rattle/compiler/backend/abi/ffi/README.md:77,87`). Error texts are "LLVM libc's texts"
  (`rattle/library/std/README.md:104`).
- **Windows output (PE/COFF, Win32 API)**: not supported. No doc at the commit mentions Windows, PE/COFF or Win32 as a target
  (searched all `*.md`); `REFERENCE.md:520` "`extern "system"` and statics in `extern` blocks are refused too", and `#[link]` is refused.
- **macOS**: not supported (only target above). Only AnTT is mentioned: `antt/docs/overview.md:57` "On macOS AnTT compiles, but is
  untested".
- **WSL**: not documented. Facts that bear on it: WSL2 runs a Linux kernel in a VM; the model needs "a kernel that behaves as Linux
  6.18 intends" (`THREAT_MODEL.md:33`) and "Other releases differ" (`THREAT_MODEL_DETAILS.md:242`); the only VMs excluded are those
  "that [have] a key of [their] own (SEV, TDX) or [are] copied" (`:240`). The test computer's WSL2 kernel was 6.18.33.2-microsoft-standard-WSL2
  (earlier attempt). A static x86-64 Linux ELF normally runs under WSL2, but that is untested here and not covered by
  Rattle's docs. Native Windows GUIs (ChessBase, Arena) would need WSL or a Linux machine.
- **Host to build the compiler**: `rattle/README.md:55` "four to six hours on 12 cores with 32 GiB of memory ... rustup, network
  access, Bash 4.4 or later, the GNU command line tools (coreutils 8.31 or later), and the x86 model in `../x86-model`." The tree
  can't be checked out on NTFS (earlier attempt: reserved name `con.rs` and a `*` in file names).
- **Host to use it**: `rattle/README.md:31` "x86-64 Linux with AVX2, 16 GiB of memory, about 10 GB of disk, network access, gcc, and
  Bazelisk installed as `bazel`". Tests: `:66` "allow 32 GiB of memory and 100 GB of disk". `rattle build --unproved` "works without
  Bazel" (`rattle/docs/GUIDE.md:33`). Running the compiler on Windows: not documented (it is a Linux executable).

## C. Language: the Rust dialect, the default dialect, and gaps

- **Language core**: `GUIDE.md:3` "the language has structs, enums, pattern matching, generics, traits, closures and `async`."
- **Rust dialect** (`#![dialect(Rust)]` or a `.rs` file): `rattle/tests/dialect/README.md:3` "integer overflow, division by zero, a shift
  that is out of range and a bad index all panic, and a panic aborts. A cast between integers truncates, and one from a float to an
  integer saturates. A float may be a NaN, and types are dropped with no `derive`." `:5` "It is sugar for ordinary Rattle ... the
  desugaring is trusted." `:12` "You can't write a contract, ghost code or `#![dialect(..)]` in it". `:13` "As a root, it makes its
  crate unconfined." `:54` `checked_operations`: "A check that aborts, and then the plain operation." `:64` `loose_comparisons`:
  `Ord`, `HashMap`, `v.sort()` mean "`std::lang::rust`'s, which have no laws". Proved safe without proofs: `GUIDE.md:37` "Rattle
  proves [this function] safe without any contracts or handwritten proofs" — still "it may still panic, run forever or print the
  wrong answer" (`:48`).
- **Default (plain Rattle) dialect**: every `+ - * / % << >>`, index, slice and `as` is a proof obligation and is not checked at run
  time (`GUIDE.md:199-211`); float arithmetic must be proved non-NaN (`:209`); types are linear unless `Drop` (`:213-221`); panics
  abort with `SIGILL`, stack overflow is `SIGTRAP` (`:234-236`); monomorphization is optional (`:238-242`); `str`, `[T]`, `dyn Trait`
  "aren't types" (`:244-246`).
- **Conditions**: `tests/dialect/README.md:23` "The target fixes every condition but `test`, `debug_assertions` and the features, and no
  `target_feature` holds." What a false `cfg` marks "is erased before any other pass". Which of `unix`/`linux` hold: not documented.
- **Environment at compile time**: `tests/dialect/README.md:25` "`env!` and `option_env!` read only what a rule's `crate_env` gives".
- **Gaps, quoted**:
  - `GUIDE.md:277` "There is no `static mut`, `union`, `repr(packed)`, `repr(C)` on enums, `asm!`, `core::arch` or `include_bytes!`. We
    also don't have procedural macros, build scripts or a package manager."
  - `REFERENCE.md:520` adds "128-bit `repr` on an enum ... `GlobalAlloc`, `read_volatile`, `#[link]`, `extern "system"` and statics in
    `extern` blocks are refused too."
  - `REFERENCE.md:521` "`Vec` and `Box` take an allocator, but `String`, the maps, `VecDeque`, `Rc` and `Arc` don't. `os::linux` has only
    some system calls, and not `mmap`, `mprotect`, `sigaltstack` or `io_uring`."
  - `tests/dialect/README.md:160-264` lists about 100 further refusals (selected): ":240 `union`, and a raw pointer to a `[T]`";
    ":239 A constant that depends on a generic parameter, unless it only forwards one ... So `const MASK: usize = N - 1` ... have to be
    functions"; ":224 An `include_str!` whose path comes from a macro" (so `include_str!` with a literal path exists); ":223 `extern`
    with no ABI".
- **Traits, generics, const generics**: supported. Const parameters exist (`rattle/logic/semantics/README.md:34` "The number of lanes is
  part of its type, and can be a const parameter"); limits as in `tests/dialect/README.md:239`. Generic code "takes its types' sizes and
  methods at run time" unless specialized (`REFERENCE.md:444`).
- **Closures, iterators, `dyn`, match guards**: supported, but `skills/rattle/SKILL.md:216` "Iterator chains, closures that capture
  `&mut`, `dyn`, `Cell` and match guards are hard to prove things about." Proof generation is unsupported for, e.g., "A closure for `map`
  or `filter` that needs a fact about the items" (`rattle/compiler/proving/proof-terms/README.md:130`).
- **`impl Trait`**: supported with nesting limits: "About 12 that take an iterator may nest, or 9 that take a closure" (`REFERENCE.md:504`).
- **Macros**: `macro_rules!` supported (`rattle/docs/MACROS.md`), built-in derives supported; procedural macros missing (`GUIDE.md:277`).
- **`unsafe`, raw pointers**: allowed and verified (`rattle/README.md:8` "`unsafe` blocks are verified along with everything else");
  raw-pointer code "needs a handwritten proof in separation logic, which is much more work" (`GUIDE.md:183`).
- **`static mut`**: missing. **`const fn`**: supported (`REFERENCE.md:151` "To have such a call checked, make it in a `const fn`").
- **Large arrays / tables**: generated proofs refuse "A string or a table of over 65,536 scalars, or of over 10,000 other elements. A
  repeat like `[0; 70_000]` is fine." (`proof-terms/README.md:159`). "A `vec!` that lists about 200,000 elements reaches the limit on
  macro steps" (`std/README.md:166`).
- **Modules / files**: `tests/dialect/README.md:9` "`mod name;` finds `name.rt`, `name.rs` or `name/mod.rs`".
- **Cargo and crates**: no Cargo, no build scripts, no package manager (`GUIDE.md:277`); "Rattle currently assumes a monorepo-like setup
  driven by Bazel and doesn't provide any package registry" (`README.md:90`). Rust crates can be called through `extern "Rust"` with
  `rust_deps` (`ffi/README.md:48-75`). Our engine has no external crates, but its `build.rs` (network path, rustc version, commit)
  must become Bazel `crate_env` values.

## D. Contracts and proofs (AnTT)

- **Clauses** (`GUIDE.md:88-95`): no contract = "no undefined behavior and does no IO except through its arguments or a static, but it
  may panic or never return"; `requires { P }` "Each verified caller must prove `P`. Nothing checks it at run time."; `ensures { Q }`
  "`Q` holds if the function returns."; `#[never_panics]`; `#[total]` "doesn't panic, and it terminates if no thread is starved ... total
  code does no IO"; `#[unconfined]` "may exit and do any IO, such as `println!`". Contracts are AnTT propositions that never run (`:63`).
- **Proved by default**: absence of undefined behaviour (memory safety, races, and in plain Rattle overflow and out-of-bounds, since
  "An integer's overflow or division by zero, and a cast that changes the number, are undefined", `rattle/logic/semantics/README.md:53`).
  Panics, non-termination and wrong output are not ruled out unless stated.
- **Deadlock freedom / termination**: `GUIDE.md:250` "Rattle only proves a program free of deadlocks if its `main` is `#[total]`, which
  means that it can't read or write." A UCI engine does I/O, so neither can be proved for the whole program.
- **Skipping proofs**: `GUIDE.md:33` "`proved = False` in a rule skips its proofs and its dependencies' proofs, and a verified crate can't
  depend on it. `rattle build --unproved` also skips proofs". `REFERENCE.md:72` `unproved` lists modules that the theorem leaves out;
  "A program that needs the rest at run time gets no verdict." Meaning: no guarantee at all (quotes in A).
- **Incomplete proof generation**: `GUIDE.md:281` "The compiler can't generate proofs for some safe code, and for some valid functions
  it generates a proof that doesn't check. Very large functions and crates can also exceed AnTT's step limit." Statements that follow a
  raw pointer "have no rule" and "usually need a whole proof" (`rattle/compiler/proving/derivation/README.md:197`).
- **Cost for large code**: `REFERENCE.md:528` "One of 3,000 generated functions takes over half of AnTT's step limit, which `rattle` has
  no option to raise." `skills/rattle/references/large.md:11` "A build reproves the whole of an edited crate, so split at about a thousand
  lines. Each declaration has a step limit that can't be raised." `REFERENCE.md:479` inherited trait methods "can take a lot of memory".
  Rule attributes `large`, `proof_megabytes`, `threads` exist (`REFERENCE.md:76-77`). Our `search.rs` (2,278 lines) and `position.rs`
  (1,650) exceed that guidance. No proof time for a program of our size is documented.

## E. SIMD and CPU intrinsics (critical for NNUE)

- **No `core::arch`, no `asm!`**: `GUIDE.md:277`. **No `#[target_feature]` in effect**: `tests/dialect/README.md:23` "no `target_feature`
  holds". **No runtime CPU detection**: no `cpuid`/`xgetbv`/`is_x86_feature_detected` in `rattle/library` (searched); `THREAT_MODEL_DETAILS.md:240`
  "Nothing checks the machine at startup."
- **Portable vectors**: `GUIDE.md:262` "`Simd<T, N>` is a vector with `N` lanes, where `N` is a power of two up to 64. Its operators don't
  need proofs: integer lanes wrap". `REFERENCE.md:471` swizzles with literal indices are one operation, otherwise lane by lane.
  Available methods (`rattle/library/core/src/simd/*.rt`): add/sub/mul (wrapping), shifts, `saturating_add`/`saturating_sub`
  (`integers.rt:203`), `simd_min`/`simd_max`/`simd_clamp` (`cmp.rt:44-48`), `cast` (`casts.rt:28`), `reduce_sum`, `select`,
  `to_bitmask`, `swizzle`, `swizzle_dyn`, loads/stores. There is **no** method for `pmaddubsw`, `pmaddwd`, `pmulhw`, `packs/packus` or
  `vpdpbusd`; they would have to be written as widening casts, multiplies, adds and clamps.
- **Does the backend vectorize / recognize idioms?** O3 has a loop vectorizer: "It takes a loop of one block with a counter that steps by
  1 or -1, and at most 128 instructions" (`rattle/compiler/backend/codegen/optimizing/passes/vector/README.md:3`); it leaves "branches that
  aren't flattened first" (`:24`). The O3 sources contain idiom rules for `pmaddubsw` ("Sums of four products of bytes, where one factor
  of each is a small number", `.../passes/simplify/src/walk/lanes/widths/dots.rt:4`) and `pmulhw`
  (`.../x86/select/src/vectors/ways.rt:214,218`). **Which source patterns trigger them is not documented** in the user docs.
- **`asm fn`** (verified inline machine code): `rattle/logic/assembly/README.md:3` "It is for kernels that the compiler doesn't write well.
  ... the code can only compute on its arguments." Facts that matter:
  - `:23` "An unproved build runs the reference" — the machine code runs only in a proved build.
  - `:54` AVX-512 code needs the `x86-64-v4+vbmi2+vnni+vpopcntdq` processor; "The file neither checks nor records this, and elsewhere it may
    die by `SIGILL`"; `:75` "AVX-512 works on 512 bits only."
  - `:64-65` "free, total and not generic ... takes and returns scalars of up to 64 bits, and may borrow scalars, arrays, slices, `Simd`s";
    "A program's verdict refuses one that can reach a system call, a thread, an atomic, a writable static or an indirect call." `:68` "The
    code is never inlined". `:71` "There is no `push`, `pop` or integer division." `:69` "With 30,000 [instructions], AnTT runs out of stack."
  - `ffi/README.md:172` a verdict with foreign axioms "refuses ... an `asm fn`". So a program with any FFI never runs `asm fn` code.
  - Instruction set (`rattle/logic/assembly/src/Mnemonics/*.antt`): AVX2 `vpmaddubsw` (`Vectors.antt:281`), `vpmaddwd` (`:278`),
    `vpackuswb` (`:395`), `vpacksswb`, `vpmovmskb`, `vmovmskps`, `vpshufb`, `vpmaxsb` present; **only `vpmulhuw` (`:272`), no signed
    `vpmulhw`** (our transform uses `_mm256_mulhi_epi16`); `vpdpbusd` only as `bits512` in `Avx512.antt:93-94` — **no VEX AVX-VNNI form**.
- **popcnt / tzcnt / lzcnt**: emitted by the O3 selector for `count_ones` / `trailing_zeros`
  (`rattle/compiler/backend/codegen/optimizing/x86/select/src/ints/arith.rt:316,318`; `.../ints/bits.rt:4` "The forms of POPCNT, LZCNT,
  BMI1 and BMI2"). Not stated in user docs.
- **pext / pdep**: MIR has `bit_deposit`/`bit_extract`, but they are under "What no source lowers to yet"
  (`rattle/logic/semantics/README.md:85`). Only an `asm fn` can use them (`General.antt:180,183`), never inlined and unable to read a
  static table unless passed as a slice.
- **Prefetch**: `prefetch` is also in "What no source lowers to yet" (`semantics/README.md:87`); `rattle/library/core/README.md:172` "Of
  `hint`'s functions only `spin_loop` and `black_box` do anything." `prefetcht0` exists only inside `asm fn` (`General.antt:93`).

## F. Threads, atomics, memory model

- **Available**: `std` has "`Arc`, `String`, formatting, `fs`, `io`, `thread` and the locks of `sync`" (`std/README.md:3`). Dialect tests
  "threads: The same, with threads and atomics", "generic_threads ... scoped threads", "shared_statics ... atomics and locks in statics"
  are proved safe with no `proofs/` (`tests/dialect/README.md:326-328`). Atomic types `AtomicBool`, `AtomicI8..I64`, `AtomicU8..U64`,
  `AtomicIsize/Usize`, `AtomicPtr` (`rattle/library/core/src/sync/atomic.rt:8`). The dialect has its own `Mutex`, `RwLock`, `Condvar`
  (with timed waits), `spawn`, `scope` whose `Result`s are `Ok` (`std/README.md:145`); `Builder::stack_size` exists (`:127`).
- **Missing pieces we use**: `std/README.md:75` "There is no `new_cyclic` or `increment_strong_count`." Plain Rattle's `Condvar` "has no
  timed wait" (`:131`).
- **Orderings**: `rattle/logic/semantics/README.md:73` "Every atomic acquires or releases, so there is no `Relaxed`, and the only fence is
  `SeqCst`." `GUIDE.md:252` "`Relaxed` atomics behave like acquires or releases." `semantics/README.md:72` "A `fetch` that adds or subtracts
  is one step. Any other is a compare-exchange loop". `core/README.md:167` "`fetch_and`, `fetch_max` and their kin retry, so they are partial,
  and one whose result is unused takes nearly twice as long as a single instruction would." `rattle/logic/README.md:211` "No theorem says
  that `SeqCst` accesses are sequentially consistent, or that x86's usual mapping stays within the machine."
- **Data races are undefined behaviour**: `semantics/README.md:16` "An access that conflicts with an unseen one is a race." In the MIR
  machine, `record_access` requires that "An access races unless its thread has seen every earlier one that it conflicts with"
  (`rattle/logic/semantics/machine/src/History.antt:107`) and a failed requirement halts as `faulted : Outcome -- undefined behavior, so
  compiled code may do anything` (`.../machine/src/Machine.antt:43`). `semantics/README.md:74` "Atomics of different sizes on the same bytes
  race unless they are ordered."
- **Our lock-free TT**: every TT word is an `AtomicU64` with `Relaxed` (`rust/src/tt.rs:12,28-29`), so it is expressible without UB; each
  relaxed access becomes an acquire load or release store. How Rattle's backend emits those on x86 (plain `mov` or not) is not documented,
  so the cost is unknown. A proof about TT contents would need atomic invariants by hand (`core/README.md:166`); "A clause sees nothing
  inside a ... atomic" (`THREAT_MODEL_DETAILS.md:147`).
- **Liveness**: termination is "always of fair runs" (`rattle/logic/README.md:139`); a plain `Mutex` "needs no proof, and may deadlock"
  (`REFERENCE.md:460`).

## G. Memory allocation

- **Heap**: per-thread allocator modeled on mimalloc (`README.md:101`, `rattle/library/heap/README.md:3`). `std/README.md:12` "When the
  allocator has no room, a `try_` method gives `Err`, and any other aborts." Heap: "It never aborts for lack of memory" itself, it gives
  null (`heap/README.md:24`). `alloc` README: `try_push`, `try_reserve`, etc. let code "prove that it never aborts for lack of heap"
  (`rattle/library/alloc/README.md:10`). `std::alloc::alloc(Layout)` exists and "gives null if there is no memory"
  (`rattle/library/alloc/src/alloc/by_layout.rt:8-9`).
- **Large blocks** (hundreds of MB): mapped in their own pages: "A larger block has pages of its own, in a mapping of a multiple of 512 KiB"
  (`heap/README.md:20`). Small-path alignment is capped at 4,096 (`rattle/library/heap/src/alloc.rt:21` `MAX_ALIGN: usize = 4096`); larger
  requests take the mapped path. A size limit for one block is not documented beyond host limits.
- **Aligned types**: `#[repr(C, align(64))]` is used in a Rattle example (`rattle/examples/ray_tracer/fast/src/crowd.rt:31`).
- **Huge pages**: chosen by the heap, not by the program: segments get huge pages after the first ones (`heap/README.md:12`); "A large block
  that fills one to within 64 KiB asks for them too, and one of 1.5 MiB or more that starts as new zeros declines them" (`heap/README.md:28`).
  A zeroed 256 MB TT would therefore decline huge pages. No user-level `madvise` is documented.
- **mmap**: not in `os::linux` (`REFERENCE.md:521`); "Signal handlers and shared mappings" are not modeled (`semantics/README.md:110`).
  Anonymous page mapping is a built-in MIR operation used by the heap (`semantics/README.md:121` "Mapping pages, spawning and futexes are built
  in"; `core/README.md:7` `src/operations.rt` "is public, and all of it is `unsafe`").
- **Out of memory**: `THREAT_MODEL_DETAILS.md:21` "Any run may still abort if it runs out of memory, stack, threads or room for generic code's
  tables". `limited_to`: `REFERENCE.md:147` "A limit can rule out the heap's abort, for code that uses the `try_` methods".
- **Address space**: `REFERENCE.md:446` "An executable reserves 256 MiB of address space for the tables ... Under a `ulimit -v` that is too low
  for that, it dies by `SIGSEGV` with no message."

## H. Unsafe code and FFI

- `unsafe` is allowed and verified (`rattle/README.md:8`); raw-pointer statements need whole-function proofs by hand (`derivation/README.md:197`).
- **`extern "C"`**: supported, imports and exports, numbers/pointers/`repr(C)` structs (`ffi/README.md:5-27`). Linking: "names its libraries
  in `cc_deps` or `rust_deps` ... The system's tools link all the foreign code into an *image* ... Our linker then adds the Rattle program"
  (`:75-82`).
- **Axioms**: `THREAT_MODEL.md:45` "Each foreign function's contract becomes an axiom, and one false axiom voids every guarantee, including
  memory safety. ... These programs are only verified down to MIR". `GUIDE.md:280` "A program that foreign code calls into needs
  `proved = False`." `ffi/README.md:172` the verdict "refuses an `extern "C" fn`, any use of a pointer to one, and an `asm fn`."
- **Refused**: `extern "system"`, `#[link]`, statics in `extern` blocks (`REFERENCE.md:520`). All our Windows API calls use `extern "system"`
  with `#[link(name = "kernel32")]`.

## I. Standard library coverage for an engine

| Need | Status | Citation |
|---|---|---|
| stdin line reading | `BufRead::read_until` exists; `io::read` doesn't see `stdin`'s buffer | `rattle/library/std/src/io/buf_read.rt:35`; `std/README.md:102` |
| stdout with flush | yes; line-buffered only under an unconfined `main`; "Any other abort, such as a bad index's ... loses an unfinished line" | `std/README.md:106` |
| monotonic clock | `Instant::now` (panics if Linux refuses; `try_now`); needs an unconfined function | `std/src/time/instant.rt:18,29`; `std/README.md:119` |
| environment variables | `env::var` exists; "Nothing sets an environment variable" | `std/src/env.rt:61`; `std/README.md:117` |
| command-line args | `env::args`, `env::args_os`; "`Args::next` may panic" | `std/src/env.rt:41`; `std/src/env/strings.rt:16`; `std/README.md:117` |
| files (book, network) | `File`, `read_to_end`, seek, `read_exact` exist (no contracts for the last two) | `std/README.md:26,40` |
| `String`, `format!`, `println!` | yes; printing needs an unconfined function | `std/README.md:17` |
| `HashMap` | yes, fixed-seed `FoldHasher`; dialect maps are "loose" | `std/README.md:168`; `tests/dialect/README.md:73-77` |
| sorting | yes; "A stable sort of more than 20 items allocates" | `std/README.md:161` |
| `u128` | yes; O3 leaves "the less common operations on 128-bit integers" to the slow baseline generator (which ones: not documented) | `rattle/library/core/src/convert.rt:76`; `optimizing/README.md:39` |
| `f32`/`f64`, `ln`, `log10`, `powf` | yes; own implementations, "Each is proved to give the float nearest to a number within a part in 2^56 of the value" | `rattle/library/core/README.md:186` |
| `process::exit` | yes, flushes stdout, needs an unconfined function | `std/src/process.rt:15`; `std/README.md:106,119` |
| `available_parallelism` | yes | `std/src/thread/parallelism.rt:12` |
| start a process | no: "There is no `Command`" | `std/README.md:122` |

## J. Numerics for NNUE

- MIR arithmetic modes: "`strict` faults on integer overflow or a NaN, `wrapping` wraps an integer, `saturating` clamps one"
  (`semantics/README.md:11`).
- Plain Rattle: each scalar `+`, `*`, shift, index and cast in a hot loop is a proof obligation; nothing runs at run time (`GUIDE.md:199-211`).
  Use `wrapping_*` to wrap (`:211`). Proving no-overflow for an i32 dot product needs invariants on the network's value ranges (my
  inference; there is no NNUE example).
- Rust dialect: each such operation gets "A check that aborts, and then the plain operation" (`tests/dialect/README.md:54`). Rust release
  builds don't check overflow, so a dialect port pays for checks that our engine doesn't run (cost not measured anywhere). Since the
  vectorizer takes only "a loop of one block" (`vector/README.md:3`), checks may also stop auto-vectorization (inference).
- `Simd<T, N>` lanes wrap and need no proofs (`REFERENCE.md:467`), which matches our `_mm256_add_epi16` accumulators; `saturating_add`,
  `simd_clamp` exist. Pairwise-add, high-half multiply and saturating pack have no direct method (see E).
- Floats: plain Rattle forbids NaN results of operators (`REFERENCE.md:409`); the dialect allows them (`tests/dialect/README.md:3`).
  Elementary functions may differ from glibc/MSVC in the last bit (`core/README.md:186`). Our reduction table is
  `(2872.0 / 128.0 * (i as f64).ln()) as i32` (`rust/src/search.rs`, about line 689 in the checkout); a 1-ulp difference changes it
  only when the product is within an ulp of an integer, which must be checked by comparing the table, since it would change the bench.

## K. Performance and build time

- **Claims, not measurements of our kind of code**: `README.md:11` "Rattle aims for 10x faster debug builds than Rust ... less than 100ms
  from an edit to a binary in incremental mode." `README.md:12` "a fully verified, self-hosted O3 backend that is competitive with LLVM O3."
- **What is measured**: `optimizing/README.md:46` "Only `examples/zlib/benchmark` measures this backend." Its results are "preliminary",
  on shared machines, and compare different codecs (with hand-tuned Rattle variants, one with AVX-512 `asm fn`), not the same source under
  LLVM and Rattle (`rattle/examples/zlib/benchmark/README.md:66-93`; for example decoding held-out files vs libdeflate: 0.85, 1.51, 1.56 for
  the three Rattle variants). Ray tracer: "on par with Embree ... taking 0.9x to 1.0x as long, and takes 1.2x to 1.6x as long on the small
  scenes ... These measurements used an earlier version of the compiler, and the benchmark is not included" (`rattle/examples/ray_tracer/README.md:279`).
  No rustc-vs-Rattle comparison exists.
- **Backend**: own code generators, no LLVM. Presets dev (`codegen/quick`) and O3 (`codegen/optimizing`, two IRs), plus a slow baseline
  generator (`rattle/compiler/backend/README.md:5-10,29` "The baseline generator shares one copy of each generic function, so its code is
  slow"). O3 falls back to baseline for, among others, "Shared generic code ... that has over 4,096 values or variables of open types",
  "intrinsics in lanes", "the less common operations on 128-bit integers", and functions that outgrow tables of "500,000 blocks and
  2,000,000 instructions" (`optimizing/README.md:36-40`). Inlining: O3 notes each `#[inline(always)]` function "that a loop still calls"
  (`backend/README.md:66`), so it is not guaranteed. PGO exists, but "There is no tool yet that makes a profile of your own program" (`:68`).
- **Stack**: "A specialized function's frame has room for all its branches, so deep recursion may need more stack"; in a test "a proved dev
  build took three times as much as an unproved dev build" (`backend/README.md:60-62`). Relevant to our recursive search.
- **Debug info**: "Executables name their functions, but have no line or unwind tables" (`REFERENCE.md:527`).
- **Build times**: "The first build checks the logic and standard library, which takes about 5 minutes on 12 cores" (`rattle/README.md:38`);
  rebuilding the compiler "in about 45 minutes" (`:62`); tests "about 90 and 45 minutes on 12 cores" (`:66`). No figure for a 12,000-line
  program. Limits: see D (`REFERENCE.md:528`, `large.md:11`).

## L. Bootstrapping and availability

- Stages (`rattle/bootstrap/README.md:9-16`): 0 Cargo → AnTT; 1 AnTT → "A slow compiler without the prover"; 2 → full compiler; 3 → dev build;
  4 → O3 build; 5 → another O3 build "which must match stage 4 byte for byte". `rattle/README.md:21` "The final `rattle` executable is not
  verified".
- **No prebuilt compiler or image**: `rattle/README.md:15` "you can build the whole toolchain from source without a prebuilt Rattle binary";
  GitHub: 0 releases; no `Dockerfile`/container file anywhere in the 59,151-path tree. The only route is `./bootstrap.sh` on a 32 GiB Linux
  host. On the test computer it failed on 19 December 2026: the Docker VM had 15.4 GiB, the documented build profile of
  stage 0 thrashed at a 6 GiB cap, a build without LTO passed stage 0, and stage 1 stopped when the Docker/WSL VM stalled
  with the host out of memory (earlier attempt).

---

## Compatibility matrix for our engine

Counts are `git grep` matches on `origin/master` (`a760ebda`), `rust/src`.

| Feature | Where in our engine | Rattle support | Consequence for a port |
|---|---|---|---|
| `unsafe` | 93 matches: `nnue/simd.rs` 43, `memory.rs` 23, `syzygy.rs` 10, `history.rs` 4, `nnue/features.rs` 4, `uci.rs` 3, `movepick.rs` 2, `tt.rs` 2, `attacks.rs` 1, `movegen.rs` 1 | Restricted: allowed, but raw-pointer statements need proofs by hand (`derivation/README.md:197`) | Remove most of it (intrinsics, `MaybeUninit`, raw slices, OS calls) or ship an unproved build with no guarantees |
| `core::arch` intrinsics | 5 imports; 134 `_mm*` calls (`nnue/simd.rs` 122, `attacks.rs` 12); `_mm_prefetch` 5 (`tt.rs`, `nnue/features.rs`, `nnue/simd.rs`) | Unsupported (`GUIDE.md:277`); prefetch not lowered from source (`semantics/README.md:87`) | Rewrite NNUE and the AVX2 slider path with `Simd<T, N>` or `asm fn`; drop prefetches |
| `#[target_feature]`, `cfg(target_feature)` | 17 attributes (`nnue/simd.rs`); 8 `cfg` uses (`attacks.rs` 2, `nnue/simd.rs` 1, `uci.rs` 5) | `cfg`: "no `target_feature` holds" (`tests/dialect/README.md:23`); attribute: not documented | AVX2 `cfg` paths are erased and scalar fallbacks selected; `uci.rs` would report no features |
| `is_x86_feature_detected!` | 3 (`nnue/simd.rs`) | Unsupported (no detection in library; "Nothing checks the machine at startup", `THREAT_MODEL_DETAILS.md:240`) | One fixed code path per binary; no dispatch |
| AVX-VNNI kernel | `_mm256_dpbusd_avx_epi32` (`nnue/simd.rs`) | Unsupported: no VEX `vpdpbusd` mnemonic, no profile (`Avx512.antt:93-94`, `proofs.bzl:299`) | No equivalent on AVX-VNNI CPUs without AVX-512 (such as the i9-14900HX of the tests) |
| SSSE3 and scalar CPUs | SSSE3 path (`nnue/simd.rs`), scalar path | Model assumes x86-64-v3 (`THREAT_MODEL.md:33`) | Pre-Haswell CPUs not covered; behaviour there not documented |
| Signed high multiply | `_mm256_mulhi_epi16` in `transform` | `asm fn` has only `vpmulhuw` (`Vectors.antt:272`); backend idiom exists but trigger undocumented (`ways.rt:218`) | Needs a reformulation (e.g. clamp then unsigned multiply) and bit-exact tests |
| Threads | `std::thread` 4 sites; `Builder::stack_size`, `name`, `spawn`, `scope` (`thread.rs`, `memory.rs`, `engine.rs`) | Supported (`std/README.md:126-130,145`) | Port as is in the dialect |
| Atomics | `AtomicU64`/`AtomicI16`/`AtomicBool` 18; `Relaxed` 37; `fetch_add` 2; `swap` (`tt.rs`, `history.rs`, `thread.rs`, `search.rs`, `uci.rs`) | Supported; Relaxed acts as acquire/release (`semantics/README.md:73`) | No UB (all shared TT words are atomic); cost of the stronger ordering unmeasured |
| `Arc`, `Mutex`, `Condvar`, `Weak` | `Arc` 34, `Mutex` 8, `Condvar` 3 (`engine.rs`, `thread.rs`, `uci.rs`) | Supported in the dialect (`std/README.md:145`) | Port as is |
| `Arc::new_cyclic` | 1 (`thread.rs`) | Unsupported (`std/README.md:75`) | Restructure `SearchContext` creation |
| `dyn` | `Arc<dyn Listener>`, `Box<dyn FnOnce .. + Send>` (4) | Supported (`core/README.md:150`; dialect adds implicit `Drop`, `tests/dialect/README.md:44`) | Port as is; plain Rattle needs `+ Drop` |
| `include_bytes!` | 1: `engine.rs:33` embeds the 138,360,528-byte network | Unsupported (`GUIDE.md:277`); big literal tables also hit limits (`proof-terms/README.md:159`, `std/README.md:166`) | Load `EvalFile` at run time (code exists); binary not self-contained |
| `build.rs`, `env!` | `build.rs` (network path, rustc, commit); `env!` in `engine.rs`, `tests.rs` | No build scripts (`GUIDE.md:277`); `env!` reads `crate_env` only (`tests/dialect/README.md:25`) | Move to Bazel `crate_env` |
| `u128` | 5 (`tt.rs` index multiply, `uci.rs`) | Supported (`rattle/library/core/src/convert.rt:76`); some 128-bit ops fall back to baseline (`optimizing/README.md:39`) | Works; speed of the TT index multiply unknown |
| Floats | `f64`/`f32` 42 (`timeman.rs`, `search.rs`, `score.rs`, ...); `ln`, `log10`, `powf` 4 | Supported; not libm-identical (`core/README.md:186`) | Compare the reduction table and time-manager outputs bit for bit |
| `extern "C"` / `"system"`, `#[link]` | 7 `extern` blocks (`memory.rs` 3, `syzygy.rs` 2, `uci.rs` 2); 2 `#[link(name = "kernel32")]` | `extern "C"` restricted (axioms, libc image, no `asm fn`); `extern "system"` and `#[link]` refused (`REFERENCE.md:520`) | Windows code can't exist; Linux `madvise`/`mmap` via FFI costs the verdict and `asm fn` |
| Platform `cfg` | 11 (`memory.rs` 3, `syzygy.rs` 6, `uci.rs` 2) | Target fixes conditions (`tests/dialect/README.md:23`); value of `unix` not documented | `cfg(windows)` code is erased; check `cfg(unix)` behaviour |
| mmap / large pages | 13: `memory.rs` (VirtualAlloc, large-page privilege, `madvise`), `syzygy.rs` (`mmap`, `MapViewOfFile`) | No `mmap` (`REFERENCE.md:521`); no shared mappings (`semantics/README.md:110`); huge pages decided by the heap (`heap/README.md:28`) | TT through the std allocator; Syzygy must read files into memory or use FFI |
| Statics and tables | 16 statics: attack tables (`[[u64; 64]; 64]` = 4,096 scalars), `THREATS` (32,768 + 512 scalars), repetition table, Zobrist keys, 2 `Mutex` statics, `LazyLock` | Supported; `const_eval = True` for library calls (`GUIDE.md:28`); generated proofs refuse tables over 65,536 scalars (`proof-terms/README.md:159`) | Ours are under the limit; `static COMMAND: Mutex<String>` may hit "A static with a cell that starts with a reference" (`proof-terms/README.md:148`), ambiguous |
| `const fn`, const generics | 52 `const fn`; 33 const parameters (`search::<NODE>`, `qsearch::<PV_NODE>`, movegen, position, NNUE) | Supported with limits (`tests/dialect/README.md:239`); specialization optional (`GUIDE.md:238-242`) | Likely port; whether O3 specializes our hot generics is not documented |
| `macro_rules!` | 1 (`nnue/simd.rs`) | Supported (`MACROS.md`) | Port |
| Traits, derives | 2 traits, 48 derives | Supported; dialect comparisons are loose (`tests/dialect/README.md:64`) | Port |
| Closures, iterator chains | about 190 iterator adapter calls, many closures | Supported; hard to prove in plain Rattle (`SKILL.md:216`) | Port in the dialect |
| `MaybeUninit` move lists | `movegen.rs`, `movepick.rs`, `nnue/features.rs` (`assume_init`, `from_raw_parts`) | `MaybeUninit` exists, but `assume_init_read`/`zeroed` are in `mem/unproved.rt`: no verdict (`core/README.md:109`); `Slot<T>` is the safe alternative (`REFERENCE.md:259`) | Replace with `Slot`/`slot::empty_array()` or initialized arrays |
| `#[repr(C, align(N))]` | 19 `#[repr]` | `align` used in Rattle examples (`crowd.rt:31`); `repr(packed)` and `repr(C)` enums unsupported | Port |
| Clocks | `Instant` 9 (`timeman.rs`, `uci.rs`, `syzygy.rs`) | Supported, unconfined (`std/README.md:119`) | Port |
| stdin/stdout/args/exit | `read_until`, `stdout().lock()`+`flush`, `args_os`, `process::exit` 9 | Supported (I) | Port |
| Files | `book.rs` (`File`, `Seek`, `read_exact`), net export (`fs::write`), log file | Supported (`std/README.md:26,40`) | Port |
| `HashMap` | 3 (`syzygy.rs`) | Supported (`std/README.md:168`) | Port |
| Sorting | stable `sort_by_key` of root moves; `sort_unstable` in Syzygy | Supported (`std/README.md:161`) | Stable sort is deterministic by definition; port |
| Overflow semantics | release wraps silently; a `checked` profile tests overflow | Dialect panics on overflow (`tests/dialect/README.md:3`) | Any unintended wrap aborts instead; our `checked` profile tests reduce that risk |
| Stack | search threads with `STACK_BYTES`; recursion to `MAX_PLY` | `stack_size` supported; specialized frames larger (`backend/README.md:60-62`) | Measure stack; may need larger thread stacks |
| External crates | none | n/a | No obstacle |

## Verdict per engine module

| Module | Files | Verdict | Reason |
|---|---|---|---|
| Bitboards | `bitboard.rs`, `types.rs` | Portable as is (dialect) | Integer ops, `const fn`, `count_ones`/`trailing_zeros` (O3 emits popcnt/tzcnt). Plain Rattle would need a proof for every shift and index |
| Attacks | `attacks.rs` | Portable with changes | Static tables are fine; the AVX2 hyperbola path is erased by `cfg` and the scalar path runs. Speed parity would need `Simd<u64, 4>` with literal swizzles (unmeasured) |
| Move generation | `movegen.rs` | Portable with changes | `MaybeUninit` list and `from_raw_parts` → `Slot` or initialized array |
| Make/unmake | `position.rs` | Portable as is (dialect), large-crate risk | No `unsafe`; const generics; 1,650 lines exceed the "about a thousand lines" proof guidance |
| Hashing | `zobrist.rs`, cuckoo table in `position.rs` | Portable as is | `const fn` with `wrapping_mul`; tables below proof-generation limits |
| Move ordering | `movepick.rs`, `history.rs` | Portable with changes | `MaybeUninit`/`assume_init` → `Slot`; `AtomicI16` histories fine; `unsafe impl Zeroed` marker trait to drop or prove |
| Transposition table | `tt.rs`, `memory.rs` | Portable with changes | All-atomic design is race-free in Rattle's model; `_mm_prefetch` lost; Windows/Linux page code replaced by the std heap (zeroed ≥1.5 MiB blocks decline huge pages) |
| Search | `search.rs`, `timeman.rs`, `score.rs` | Portable with changes, high uncertainty | Uses supported features; risks: 2,278-line crate part vs proof step limits, O3 fallbacks for huge functions, stack growth, `ln`/`log10`/`powf` not libm-identical |
| NNUE | `nnue/*.rs` | **Blocked as an equivalent-speed port**; scalar port portable with changes | No intrinsics, no `target_feature`, no dispatch, no AVX-VNNI, no `vpmulhw` in `asm fn`; `asm fn` only in proved builds, never inlined, no statics, refused with FFI. Network can't be embedded |
| UCI | `uci.rs`, `engine.rs`, `options.rs` | Portable with small changes | stdin/stdout/args/exit/clock/files exist; Windows code-page and console calls must go; feature report changes |
| Opening book | `book.rs` | Portable as is | `File` + `Seek` + `read_exact` |
| Multithreading | `thread.rs`, `engine.rs` | Portable with changes | Threads, `Mutex`, `Condvar`, `Arc` present; `Arc::new_cyclic` missing; deadlock freedom can't be proved (I/O in `main`) |
| Syzygy (extra) | `syzygy.rs` | Portable with changes, partly blocked | File `mmap` unavailable; read tables into memory (RAM cost) or FFI (verdict only to MIR, no `asm fn`) |

## Hard blockers

1. **No Windows (or macOS) output.** Only `x86_64-linux` (`rattle/README.md:25`, `REFERENCE.md:44`). WSL is not documented.
2. **No CPU intrinsics or ISA dispatch.** No `core::arch`, `asm!`, effective `#[target_feature]` or CPU detection (`GUIDE.md:277`,
   `tests/dialect/README.md:23`). AVX-VNNI (VEX) and signed `vpmulhw` are missing even from `asm fn`; `asm fn` code runs only in proved
   builds without FFI. Binaries assume x86-64-v3.
3. **No `include_bytes!`** (`GUIDE.md:277`): the default network can't be embedded.
4. **No compiler available.** Bootstrap needs a 32 GiB Linux host and 4–6 h; there is no prebuilt binary or container; the attempt here
   failed (earlier attempt). Nothing in this report can be verified by compiling until that changes.
5. **Release constraints.** Research preview, unmaintained, "not security audited", "Please do not use either for production use cases"
   (`README.md:3,6,72`); front end trusted and known to miscompile (`THREAT_MODEL.md:63`).

## Major obstacles (not blockers, but costly or unknown)

- Dialect run-time overflow checks on every operation vs plain-Rattle proof obligations everywhere: either a speed cost (unmeasured) or a
  very large proof effort.
- Proof generation is incomplete and has fixed step limits (`GUIDE.md:281`, `REFERENCE.md:528`); our large files exceed the guidance.
- No file `mmap` (Syzygy), no `prefetch`, no `Arc::new_cyclic`, `MaybeUninit::assume_init*` unproved.
- Elementary float functions may differ by an ulp from libm; the reduction table must be compared before any bench claim.
- Stack use of specialized code can be several times larger (`backend/README.md:62`).

## Questions only a working compiler can answer

Whether a dialect port compiles and proves; which functions need proofs by hand; whether O3 declines `search` or NNUE functions; whether
`Simd` code reaches `pmaddubsw`/`pmulhw`; how acquire/release atomics are emitted; stack needs; whether bench, perft and differential tests
match the C++ and Rust engines; build time; and any speed ratio. None of these may be stated until measured.
