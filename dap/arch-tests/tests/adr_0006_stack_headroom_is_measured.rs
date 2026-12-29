//! ADR 0006: stack headroom is measured, not reasoned.
//!
//! Enforced by the `tools/mcu-stackprobe` CI gates and the host high-water
//! harness in `dap/sim`. This file keeps them wired.

use dap_arch_tests::adr::MEASURED_STACK as ADR;
use dap_arch_tests::wiring;

#[test]
fn adr_0006_the_stack_gates_are_wired() {
    wiring::assert_ci_runs(&ADR, "bash tools/mcu-stackprobe/check-stack.sh");
    wiring::assert_ci_runs(&ADR, "bash tools/mcu-stackprobe/check-stack-qemu.sh");
    wiring::assert_contains(
        &ADR,
        "dap/sim/tests/stack_highwater.rs",
        "fn run_within_budget(",
        "the host stack high-water harness",
    );
}
