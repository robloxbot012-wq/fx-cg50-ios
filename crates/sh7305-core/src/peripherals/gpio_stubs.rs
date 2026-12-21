use std::collections::BTreeMap;

/// GPIO and miscellaneous peripherals stubs
/// Handles PFC, BSC, WDT, USB, and auxiliary MMIO registers
pub struct GpioAndStubs {
    /// Pin Function Controller registers (0x0405_0100..=0x0405_01FF)
    pub pfc_regs: [u8; 0x100],
    
    /// Bus State Controller registers (0xFEC1_0000..=0xFEC1_00FF)
    pub bsc_regs: [u32; 64],
    
    /// Watchdog Timer registers (0x0452_0000..=0x0452_001F)
    pub wdt_regs: [u16; 16],
    
    /// USB registers (0x04D8_0000..=0x04D8_007F)
    pub usb_regs: [u16; 64],
    
    /// Auxiliary MMIO registers (bounded to max 2048 entries)
    pub aux_mmio: BTreeMap<u32, u32>,
}

impl GpioAndStubs {
    /// Create a new GpioAndStubs instance
    pub fn new() -> Self {
        let mut pfc_regs = [0u8; 0x100];
        
        // Set PRDR (0x0405_013C) bit 4 to drive LCD RS
        // PRDR is at offset 0x3C in PFC space
        pfc_regs[0x3C] = 0x10;
        
        Self {
            pfc_regs,
            bsc_regs: [0; 64],
            wdt_regs: [0; 16],
            usb_regs: [0; 64],
            aux_mmio: BTreeMap::new(),
        }
    }
    
    /// Reset all registers and state
    pub fn reset(&mut self) {
        *self = Self::new();
    }
    
    /// Check if LCD RS is data (PRDR bit 4)
    pub fn lcd_rs_is_data(&self) -> bool {
        (self.pfc_regs[0x3C] & 0x10) != 0
    }
    
    /// Read from PFC register space (0x0405_0100..=0x0405_01FF)
    pub fn read_pfc(&self, paddr: u32, size: usize) -> u32 {
        let offset = (paddr & 0xFF) as usize;
        
        if offset < 0x100 {
            match size {
                1 => self.pfc_regs[offset] as u32,
                2 => {
                    if offset + 1 < 0x100 {
                        ((self.pfc_regs[offset] as u32) << 8) | (self.pfc_regs[offset + 1] as u32)
                    } else {
                        (self.pfc_regs[offset] as u32) << 8
                    }
                }
                4 => {
                    if offset + 3 < 0x100 {
                        ((self.pfc_regs[offset] as u32) << 24) |
                        ((self.pfc_regs[offset + 1] as u32) << 16) |
                        ((self.pfc_regs[offset + 2] as u32) << 8) |
                        (self.pfc_regs[offset + 3] as u32)
                    } else {
                        let mut result = 0u32;
                        for i in 0..4 {
                            if offset + i < 0x100 {
                                result = (result << 8) | (self.pfc_regs[offset + i] as u32);
                            } else {
                                result <<= 8;
                            }
                        }
                        result
                    }
                }
                _ => 0,
            }
        } else {
            0
        }
    }
    
    /// Write to PFC register space (0x0405_0100..=0x0405_01FF)
    /// Returns true if PRDR (0x0405_013C) was touched
    pub fn write_pfc(&mut self, paddr: u32, val: u32, size: usize) -> bool {
        let offset = (paddr & 0xFF) as usize;
        let mut prdr_touched = false;
        
        if offset < 0x100 {
            match size {
                1 => {
                    self.pfc_regs[offset] = (val & 0xFF) as u8;
                    if offset == 0x3C {
                        prdr_touched = true;
                    }
                }
                2 => {
                    if offset + 1 < 0x100 {
                        self.pfc_regs[offset] = ((val >> 8) & 0xFF) as u8;
                        self.pfc_regs[offset + 1] = (val & 0xFF) as u8;
                        if offset == 0x3C || offset + 1 == 0x3C {
                            prdr_touched = true;
                        }
                    }
                }
                4 => {
                    for i in 0..4 {
                        if offset + i < 0x100 {
                            let shift = 24 - (i * 8);
                            self.pfc_regs[offset + i] = ((val >> shift) & 0xFF) as u8;
                            if offset + i == 0x3C {
                                prdr_touched = true;
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        
        prdr_touched
    }
    
    /// Read from BSC register space (0xFEC1_0000..=0xFEC1_00FF)
    pub fn read_bsc(&self, vaddr: u32, size: usize) -> u32 {
        let offset = ((vaddr & 0xFF) / 4) as usize;
        
        if offset < 64 {
            match size {
                1 => {
                    let byte_offset = (vaddr & 0xFF) as usize % 4;
                    let reg = self.bsc_regs[offset];
                    let shift = 24 - (byte_offset * 8);
                    ((reg >> shift) & 0xFF) as u32
                }
                2 => {
                    let byte_offset = (vaddr & 0xFF) as usize % 4;
                    let reg = self.bsc_regs[offset];
                    if byte_offset == 0 {
                        (reg >> 16) as u32
                    } else {
                        (reg >> 8) as u32
                    }
                }
                4 => self.bsc_regs[offset],
                _ => 0,
            }
        } else {
            0
        }
    }
    
    /// Write to BSC register space (0xFEC1_0000..=0xFEC1_00FF)
    pub fn write_bsc(&mut self, vaddr: u32, val: u32, size: usize) {
        let offset = ((vaddr & 0xFF) / 4) as usize;
        
        if offset < 64 {
            match size {
                1 => {
                    let byte_offset = (vaddr & 0xFF) as usize % 4;
                    let shift = 24 - (byte_offset * 8);
                    let mask = !(0xFF << shift);
                    self.bsc_regs[offset] = (self.bsc_regs[offset] & mask) | ((val & 0xFF) << shift);
                }
                2 => {
                    let byte_offset = (vaddr & 0xFF) as usize % 4;
                    if byte_offset == 0 {
                        let mask = 0x0000FFFF;
                        self.bsc_regs[offset] = (self.bsc_regs[offset] & mask) | (val & 0xFFFF);
                    } else {
                        let mask = 0xFFFF0000;
                        self.bsc_regs[offset] = (self.bsc_regs[offset] & mask) | ((val & 0xFFFF) << 16);
                    }
                }
                4 => {
                    self.bsc_regs[offset] = val;
                }
                _ => {}
            }
        }
    }
    
    /// Read from WDT register space (0x0452_0000..=0x0452_001F)
    pub fn read_wdt(&self, paddr: u32, size: usize) -> u32 {
        let offset = ((paddr & 0x1F) / 2) as usize;
        
        if offset < 16 {
            match size {
                1 => {
                    let byte_offset = (paddr & 0x1F) as usize % 2;
                    let reg = self.wdt_regs[offset];
                    if byte_offset == 0 {
                        ((reg >> 8) & 0xFF) as u32
                    } else {
                        (reg & 0xFF) as u32
                    }
                }
                2 => self.wdt_regs[offset] as u32,
                4 => {
                    if offset + 1 < 16 {
                        ((self.wdt_regs[offset] as u32) << 16) | (self.wdt_regs[offset + 1] as u32)
                    } else {
                        (self.wdt_regs[offset] as u32) << 16
                    }
                }
                _ => 0,
            }
        } else {
            0
        }
    }
    
    /// Write to WDT register space (0x0452_0000..=0x0452_001F)
    pub fn write_wdt(&mut self, paddr: u32, val: u32, size: usize) {
        let offset = ((paddr & 0x1F) / 2) as usize;
        
        if offset < 16 {
            match size {
                1 => {
                    let byte_offset = (paddr & 0x1F) as usize % 2;
                    if byte_offset == 0 {
                        let mask: u16 = 0x00FF;
                        self.wdt_regs[offset] = (self.wdt_regs[offset] & mask) | (((val & 0xFF) as u16) << 8);
                    } else {
                        let mask: u16 = 0xFF00;
                        self.wdt_regs[offset] = (self.wdt_regs[offset] & mask) | ((val & 0xFF) as u16);
                    }
                }
                2 => {
                    self.wdt_regs[offset] = (val & 0xFFFF) as u16;
                }
                4 => {
                    if offset + 1 < 16 {
                        self.wdt_regs[offset] = ((val >> 16) & 0xFFFF) as u16;
                        self.wdt_regs[offset + 1] = (val & 0xFFFF) as u16;
                    }
                }
                _ => {}
            }
        }
    }
    
    /// Read from USB register space (0x04D8_0000..=0x04D8_007F)
    pub fn read_usb(&self, paddr: u32, size: usize) -> u32 {
        let offset = ((paddr & 0x7F) / 2) as usize;
        
        if offset < 64 {
            match size {
                1 => {
                    let byte_offset = (paddr & 0x7F) as usize % 2;
                    let reg = self.usb_regs[offset];
                    if byte_offset == 0 {
                        ((reg >> 8) & 0xFF) as u32
                    } else {
                        (reg & 0xFF) as u32
                    }
                }
                2 => self.usb_regs[offset] as u32,
                4 => {
                    if offset + 1 < 64 {
                        ((self.usb_regs[offset] as u32) << 16) | (self.usb_regs[offset + 1] as u32)
                    } else {
                        (self.usb_regs[offset] as u32) << 16
                    }
                }
                _ => 0,
            }
        } else {
            0
        }
    }
    
    /// Write to USB register space (0x04D8_0000..=0x04D8_007F)
    pub fn write_usb(&mut self, paddr: u32, val: u32, size: usize) {
        let offset = ((paddr & 0x7F) / 2) as usize;
        
        if offset < 64 {
            match size {
                1 => {
                    let byte_offset = (paddr & 0x7F) as usize % 2;
                    if byte_offset == 0 {
                        let mask: u16 = 0x00FF;
                        self.usb_regs[offset] = (self.usb_regs[offset] & mask) | (((val & 0xFF) as u16) << 8);
                    } else {
                        let mask: u16 = 0xFF00;
                        self.usb_regs[offset] = (self.usb_regs[offset] & mask) | ((val & 0xFF) as u16);
                    }
                }
                2 => {
                    self.usb_regs[offset] = (val & 0xFFFF) as u16;
                }
                4 => {
                    if offset + 1 < 64 {
                        self.usb_regs[offset] = ((val >> 16) & 0xFFFF) as u16;
                        self.usb_regs[offset + 1] = (val & 0xFFFF) as u16;
                    }
                }
                _ => {}
            }
        }
    }
    
    /// Read from auxiliary MMIO space
    pub fn read_aux(&self, vaddr: u32, _size: usize) -> u32 {
        self.aux_mmio.get(&vaddr).copied().unwrap_or(0)
    }
    
    /// Write to auxiliary MMIO space (bounded to max 2048 entries)
    pub fn write_aux(&mut self, vaddr: u32, val: u32, _size: usize) {
        if self.aux_mmio.len() < 2048 || self.aux_mmio.contains_key(&vaddr) {
            self.aux_mmio.insert(vaddr, val);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_new_gpio() {
        let gpio = GpioAndStubs::new();
        assert!(gpio.lcd_rs_is_data());
        assert_eq!(gpio.pfc_regs[0x3C], 0x10);
    }
    
    #[test]
    fn test_pfc_read_write() {
        let mut gpio = GpioAndStubs::new();
        
        // Write to PRDR
        let touched = gpio.write_pfc(0x0405_013C, 0x00, 1);
        assert!(touched);
        assert!(!gpio.lcd_rs_is_data());
        
        // Write back
        gpio.write_pfc(0x0405_013C, 0x10, 1);
        assert!(gpio.lcd_rs_is_data());
    }
    
    #[test]
    fn test_aux_mmio_bound() {
        let mut gpio = GpioAndStubs::new();
        
        // Write 2048 entries
        for i in 0..2048 {
            gpio.write_aux(i as u32, i as u32, 4);
        }
        
        assert_eq!(gpio.aux_mmio.len(), 2048);
        
        // Try to write one more
        gpio.write_aux(2048, 999, 4);
        assert_eq!(gpio.aux_mmio.len(), 2048);
    }
}