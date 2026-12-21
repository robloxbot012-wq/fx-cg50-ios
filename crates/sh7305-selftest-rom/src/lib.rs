#![forbid(unsafe_code)]

pub const SELFTEST_PASS_ADDR: u32 = 0x8C00_0100;
pub const SELFTEST_PASS_MAGIC: u32 = 0x5041_5353;
pub const SELFTEST_TICKS_ADDR: u32 = 0x8C00_0104;
pub const SELFTEST_KEY_IRQS_ADDR: u32 = 0x8C00_0108;
pub const SELFTEST_FLAGS_ADDR: u32 = 0x8C00_010C;
pub const SELFTEST_SCRATCH_FLASH_OFFSET: u32 = 0x0004_0000;

mod asm;
mod program;

pub use asm::Sh4Asm;
pub use program::build_selftest_rom;
