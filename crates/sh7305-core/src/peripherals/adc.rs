/// Analog-to-Digital Converter
pub struct Adc {
    /// Address registers ADDRA..ADDRD (0x0461_0080..0x86)
    pub addr: [u16; 4],
    /// ADC Status/Control Register (0x0461_0088)
    pub adcsr: u16,
    /// ADC Control/Status Register (0x0461_008A)
    pub adccsr: u16,
    /// ADC Control/Status Register (0x0461_008C)
    pub adcust: u16,
    /// ADC Port Control Register (0x0461_008E)
    pub adpctl: u16,
}

impl Adc {
    /// Create new ADC with healthy battery values
    pub fn new() -> Self {
        Self {
            addr: [0xD800, 0xC800, 0, 0], // Main: 0xD800, Backup: 0xC800
            adcsr: 0,
            adccsr: 0,
            adcust: 0,
            adpctl: 0,
        }
    }

    /// Reset to initial state
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Check if IRQ is asserted
    pub fn irq_asserted(&self) -> bool {
        (self.adcsr & 0xC0) == 0xC0
    }

    /// Read register at physical address
    pub fn read(&self, paddr: u32, _size: usize) -> u32 {
        match paddr {
            0x0461_0080 => self.addr[0] as u32,
            0x0461_0082 => self.addr[1] as u32,
            0x0461_0084 => self.addr[2] as u32,
            0x0461_0086 => self.addr[3] as u32,
            0x0461_0088 => self.adcsr as u32,
            0x0461_008A => self.adccsr as u32,
            0x0461_008C => self.adcust as u32,
            0x0461_008E => self.adpctl as u32,
            _ => 0,
        }
    }

    /// Write register at physical address
    pub fn write(&mut self, paddr: u32, val: u32, _size: usize) {
        match paddr {
            0x0461_0080 => self.addr[0] = val as u16,
            0x0461_0082 => self.addr[1] = val as u16,
            0x0461_0084 => self.addr[2] = val as u16,
            0x0461_0086 => self.addr[3] = val as u16,
            0x0461_0088 => {
                self.adcsr = val as u16;
                
                // If ADST (bit 5) is set, immediately complete conversion
                if (self.adcsr & 0x20) != 0 {
                    // Populate addr[0..4] with healthy battery values
                    self.addr[0] = 0xD800; // Main battery
                    self.addr[1] = 0xC800; // Backup battery
                    self.addr[2] = 0;
                    self.addr[3] = 0;
                    
                    // Clear ADST
                    self.adcsr &= !0x20;
                    
                    // Set ADF (bit 7)
                    self.adcsr |= 0x80;
                }
            }
            0x0461_008A => self.adccsr = val as u16,
            0x0461_008C => self.adcust = val as u16,
            0x0461_008E => self.adpctl = val as u16,
            _ => {}
        }
    }
}

impl Default for Adc {
    fn default() -> Self {
        Self::new()
    }
}