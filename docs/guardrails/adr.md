# ADRs and architecture tests

Full contract and index: [docs/adr/README.md](../adr/README.md). System: `docs/ARCHITECTURE.md`.

## Before you change architecture

1. Read `docs/ARCHITECTURE.md` and the relevant `docs/adr/NNNN-*.md`.
2. A decision worth an ADR is worth a test; a test that guards an architectural boundary is
   worth an ADR.
3. Change the ADR and its test in the same change as the code.

## Writing an ADR

1. File: `docs/adr/NNNN-kebab-case-title.md`, next free number.
2. Line 1: `# ADR NNNN: Title`. Line 2: blank. **Line 3: `- Status: Proposed | Accepted |
   Deprecated | Superseded by ADR-NNNN`.** Then `- Date:` and `- Enforced by:`.
3. Sections: Context, Decision, Consequences.
4. Register it in four places in the same change: the file, a constant in
   `dap/arch-tests/src/adr.rs` (and `ALL`), the index in `docs/adr/README.md`, and
   `tools/adr-paths.sh`.
5. Superseding keeps the old file; set its status to `Superseded by ADR-NNNN`.

## Testing an ADR

1. Every ADR has a test in `dap/arch-tests/tests/` that cites it through the constants module
   (`adr::<CONST>.see()` in the failure message, or `use dap_arch_tests::adr::<CONST> as ADR`).
   No test writes a `docs/adr/...` path by hand.
2. New ADRs get their own file `adr_NNNN_<topic>.rs`. Older ADRs keep their topic files
   (`firmware_layering.rs`, `budget.rs`, `hardware_slices.rs`, `obs_logging.rs`, ...).
3. An ADR enforced outside this crate (a CI shell gate, a `dap/sim` test, a compile-time
   `assert!`) has a per-ADR file that proves the enforcer still exists and is wired
   (`dap_arch_tests::wiring`), plus a direct check where one is cheap.
4. The coverage gate is `dap/arch-tests/tests/adr_registry.rs`. It fails when:
   1. the corpus, `adr::ALL`, the index and `tools/adr-paths.sh` disagree;
   2. an ADR has no `Enforced by` line;
   3. an ADR has no architecture test citing it;
   4. line 3 is not a valid Status line;
   5. the index links an ADR that does not exist;
   6. an architecture test is empty or `#[ignore]`d.
5. Run: `cd dap && cargo test -p dap-arch-tests` (all), or one file with `--test <stem>`.

## Not ADRs

1. Policy guards that are not architecture boundaries (credential hygiene, perf budgets,
   sourcing snapshots) stay plain tests without an ADR.
