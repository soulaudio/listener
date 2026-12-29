# Hardware — atopile board design

Full guide: `hardware/AGENTS.md` and the `atopile` skill (`.claude/skills/atopile/`). Toolchain
facts: `docs/hardware/ATOPILE-TOOLCHAIN.md`. Read them before you edit `hardware/`.

1. The pin is `atopile==0.15.9`, Python 3.14 only. Earlier versions resolve parts against a
   host that no longer exists.
2. The offline check covers syntax, imports, field resolution, the instance graph and ERC. It
   does not run `assert` design rules or DRC: those need the constraint solver, which needs a
   signed-in part picker. A false `assert` passes the offline check.
3. Pre-commit checks only the vertical slice you touched (`cargo xtask hardware
   check-changed`); a change to `main.ato`, `interfaces.ato`, `parts/**` or `ato.yaml` runs the
   full check. It skips with a notice when `ato` is not installed.
4. `main.ato` is the sole namer, and every module has a check build (ADR 0014).
5. Pins have one generated, committed source (ADR 0007). After a `.ato` pin change, regenerate
   the pin map (`python tools/ato-pinmap.py`; `--check` verifies) and commit it with the change.
6. Only `hardware/elec/layouts/default/` is the real board; per-module `check-*` layouts are
   git-ignored.
7. Sourcing: CI reads the committed `hardware/bom/snapshot.json`. Live distributor calls are
   local only and need the keys in `.env` (template: `.env.example`; `docs/sourcing/`).
8. `cargo hw <check|build|sync|bom>` is the short form of `cargo xtask hardware`.
