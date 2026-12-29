# Naming

1. Crates: kebab-case package names; `dap-` prefix for crates of the `dap/` workspace
   (`dap-core`, `dap-sim`, `dap-arch-tests`, `dap-hw-spec`). Drivers name their chip family
   (`epd-ssd167x`). The directory may drop the prefix (`dap/core` holds `dap-core`).
2. Files and modules: snake_case. One concept per file; split before 400 lines
   ([gates.md](gates.md)).
3. Tests: name the behavior as a sentence, e.g. `the_firmware_zero_inits_ecc_ram`,
   `slices_talk_to_each_other_only_through_ports`. Per-ADR test files are
   `adr_NNNN_<topic>.rs` and their functions start with `adr_NNNN_`.
4. Headless sim tests end in `_headless.rs`; end-to-end pipelines end in `_e2e.rs`.
5. Features: kebab-case (`hardware`, `embedded-profile`, `std`). The board build always uses
   `--features hardware`.
6. ADRs: `docs/adr/NNNN-kebab-case-title.md`, next free number; the constant in
   `dap/arch-tests/src/adr.rs` is SCREAMING_SNAKE_CASE and mirrored in `tools/adr-paths.sh` as
   `ADR_<CONST>`.
7. Branches: `<type>/<slug>` (maintainers: `<key>-<n>-<slug>`), lower case.
8. Guardrail docs: `docs/guardrails/<topic>.md`, lower case, one topic each.
9. Plans: `docs/plans/YYYY-MM-DD-<slug>.md`.
10. CI secrets (if any are added): SCREAMING_SNAKE_CASE, referenced as `${{ secrets.NAME }}`.
