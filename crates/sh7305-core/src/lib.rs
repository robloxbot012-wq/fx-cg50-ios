#![forbid(unsafe_code)]

pub mod bus;
pub mod cpu;
pub mod error;
pub mod flash;
pub mod keymap;
pub mod machine;
pub mod mmu;
pub mod peripherals;
pub mod savestate;

pub use bus::DiagnosticCounters;
pub use error::{CpuException, RomLoadError, SaveStateError};
pub use flash::{
    MachineProfile, NorFlash, RomImage, FLASH_SECTOR_SIZE, ROM_SIZE_16M, ROM_SIZE_32M,
};
pub use keymap::{KeyId, KeyMatrixSpec, KEY_COUNT, KEY_TABLE};
pub use machine::{FrameReport, Machine};
pub use peripherals::lcd_r61524::{GRAM_HEIGHT, GRAM_WIDTH, LCD_HEIGHT, LCD_WIDTH, RGBA_FB_LEN};
pub use peripherals::rtc::HostWallClock;

#[cfg(test)]
mod tests;
