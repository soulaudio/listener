# Shell view of dap/arch-tests/src/adr.rs — the ADR paths the shell gates link.
# Kept in 1:1 agreement with that module by `every_adr_is_registered`
# (dap/arch-tests/tests/adr_registry.rs). Source a var and echo it on failure,
# e.g.  echo "See $ADR_NO_UNSAFE".
ADR_HEXAGONAL_PORTS="docs/adr/0001-hexagonal-ports-and-adapters.md"
ADR_SLICES_DONT_CROSS_IMPORT="docs/adr/0002-vertical-slices-dont-cross-import.md"
ADR_NO_UNSAFE="docs/adr/0003-no-unsafe-on-the-embedded-path.md"
ADR_NO_HEAP_AUDIO="docs/adr/0004-no-heap-on-the-audio-path.md"
ADR_STATIC_SRAM_BUDGETS="docs/adr/0005-static-axi-sram-budgets.md"
ADR_MEASURED_STACK="docs/adr/0006-stack-headroom-is-measured.md"
ADR_PINS_ONE_SOURCE="docs/adr/0007-pins-have-one-generated-source.md"
ADR_CORE_IS_PINNED="docs/adr/0008-soul-audio-core-is-pinned.md"
ADR_BANNED_DEPS="docs/adr/0009-banned-dependencies.md"
ADR_ONE_RUN_LOOP="docs/adr/0010-one-firmware-step-run-loop.md"
ADR_GAPLESS_ONE_DECODER="docs/adr/0011-one-resident-decoder-gapless.md"
ADR_TARGET_IS_H7A3="docs/adr/0012-firmware-target-is-h7a3.md"
ADR_NO_AAC="docs/adr/0013-aac-is-not-decodable.md"
ADR_HARDWARE_SLICE_RULES="docs/adr/0014-hardware-slice-rules.md"
ADR_ZERO_INIT_RAM="docs/adr/0015-zero-init-ram-for-ecc.md"
ADR_SMPS_SUPPLY="docs/adr/0016-h7-smps-power-supply.md"
ADR_LOG_ONLY="docs/adr/0017-structured-logging-only.md"
ADR_SLICE_HEALTH="docs/adr/0018-every-slice-has-a-health-check.md"
ADR_USB_IDENTITY="docs/adr/0019-usb-vendor-product-identity.md"
ADR_FIRMWARE_UPDATE_EMBASSY_BOOT="docs/adr/0020-firmware-update-via-embassy-boot.md"
