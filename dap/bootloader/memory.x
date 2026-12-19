MEMORY
{
  /* NOTE 1 K = 1 KiBi = 1024 bytes. STM32H7A3ZI: 2 MB dual-bank flash (bank 1
     0x08000000, bank 2 0x08100000; 8 KB erase sectors) + 1 MB AXI SRAM. */

  /* Bank 1 */
  FLASH                             : ORIGIN = 0x08000000, LENGTH = 128K
  BOOTLOADER_STATE                  : ORIGIN = 0x08020000, LENGTH = 128K
  ACTIVE                            : ORIGIN = 0x08040000, LENGTH = 768K

  /* Bank 2 — DFU fills the whole bank. embassy-boot's copy-swap requires DFU to
     be at least one erase page LARGER than ACTIVE (scratch for the swap), so DFU
     must exceed ACTIVE's 768K; giving it all of bank 2 (1024K) is robust to the
     exact erase-sector size and keeps the staged image cross-bank from ACTIVE. */
  DFU                               : ORIGIN = 0x08100000, LENGTH = 1024K

  RAM                         (rwx) : ORIGIN = 0x24000000, LENGTH = 1024K
}

/* cortex-m-rt zero-init-ram scrub bounds (the H7A3's ECC AXI SRAM faults on an
   uninitialized read; scrubbed in the reset vector before Rust runs). */
_ram_start = ORIGIN(RAM);
_ram_end = ORIGIN(RAM) + LENGTH(RAM);

/* embassy-boot partition symbols consumed by BootLoaderConfig::from_linkerfile_blocking.
   ACTIVE + STATE are bank-1-relative; DFU is relative to its own bank-2 base. */
__bootloader_state_start = ORIGIN(BOOTLOADER_STATE) - ORIGIN(FLASH);
__bootloader_state_end = ORIGIN(BOOTLOADER_STATE) + LENGTH(BOOTLOADER_STATE) - ORIGIN(FLASH);

__bootloader_active_start = ORIGIN(ACTIVE) - ORIGIN(FLASH);
__bootloader_active_end = ORIGIN(ACTIVE) + LENGTH(ACTIVE) - ORIGIN(FLASH);

__bootloader_dfu_start = ORIGIN(DFU) - ORIGIN(DFU);
__bootloader_dfu_end = ORIGIN(DFU) + LENGTH(DFU) - ORIGIN(DFU);
