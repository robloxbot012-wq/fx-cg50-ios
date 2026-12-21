use sh7305_core::{
    error::SaveStateError,
    peripherals::lcd_r61524::RGBA_FB_LEN,
    HostWallClock, KeyId, Machine, RomImage,
};

use crate::Cg50Os;

pub enum Cg50Engine {
    BuiltinOs(Cg50Os),
    Hardware(Machine),
}

impl Cg50Engine {
    pub fn new_builtin_os(clock: HostWallClock) -> Self {
        Self::BuiltinOs(Cg50Os::new(clock))
    }

    pub fn new_hardware(rom: RomImage, clock: HostWallClock) -> Self {
        Self::Hardware(Machine::new(rom, clock))
    }

    pub fn reset(&mut self) {
        match self { Self::BuiltinOs(os) => os.reset(), Self::Hardware(m) => m.reset() }
    }

    pub fn sync_rtc(&mut self, clock: HostWallClock) {
        match self { Self::BuiltinOs(os) => os.sync_rtc(clock), Self::Hardware(m) => m.sync_rtc(clock) }
    }

    pub fn step_frame(&mut self) -> bool {
        match self { Self::BuiltinOs(os) => os.step_frame(), Self::Hardware(m) => m.step_frame().lcd_dirty }
    }

    pub fn framebuffer_rgba(&self) -> &[u8; RGBA_FB_LEN] {
        match self { Self::BuiltinOs(os) => os.framebuffer_rgba(), Self::Hardware(m) => m.framebuffer_rgba() }
    }

    pub fn set_key(&mut self, key: KeyId, pressed: bool) {
        match self { Self::BuiltinOs(os) => os.set_key(key, pressed), Self::Hardware(m) => m.set_key(key, pressed) }
    }

    pub fn touch_screen(&mut self, lcd_x: u16, lcd_y: u16) -> bool {
        match self { Self::BuiltinOs(os) => os.touch_screen(lcd_x, lcd_y), Self::Hardware(_) => false }
    }

    pub fn rom_sha256(&self) -> [u8; 32] {
        match self { Self::BuiltinOs(os) => os.rom_sha256(), Self::Hardware(m) => m.rom_sha256() }
    }

    pub fn save_state(&self) -> Vec<u8> {
        match self { Self::BuiltinOs(os) => os.save_state(), Self::Hardware(m) => m.save_state() }
    }

    pub fn load_state(&mut self, data: &[u8]) -> Result<(), SaveStateError> {
        match self {
            Self::BuiltinOs(os) => os.load_state(data).map_err(|_| SaveStateError::InvalidMagic),
            Self::Hardware(m) => m.load_state(data),
        }
    }

    pub fn overlay_revision(&self) -> u32 {
        match self { Self::BuiltinOs(_) => 0, Self::Hardware(m) => m.overlay_revision() }
    }

    pub fn export_overlay(&self) -> Vec<u8> {
        match self { Self::BuiltinOs(_) => Vec::new(), Self::Hardware(m) => m.export_overlay() }
    }

    pub fn import_overlay(&mut self, data: &[u8]) -> Result<(), SaveStateError> {
        match self { Self::BuiltinOs(_) => Ok(()), Self::Hardware(m) => m.import_overlay(data) }
    }
}
