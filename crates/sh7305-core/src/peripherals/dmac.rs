/// DMA Channel state
#[derive(Debug, Clone, Copy)]
pub struct DmaChannel {
    /// Source address
    pub sar: u32,
    /// Destination address
    pub dar: u32,
    /// Transfer count register
    pub tcr: u32,
    /// Channel control register
    pub chcr: u32,
}

/// SH7305 DMA Controller peripheral
/// Handles 6 DMA channels with interrupt support
pub struct Dmac {
    /// DMA channels 0-5
    pub ch: [DmaChannel; 6],
    
    /// DMA operation register (0xFE00_8060)
    pub dmaor: u16,
    
    /// DMA request registers (0xFE00_9000, 0xFE00_9004, 0xFE00_9008)
    pub dmars: [u16; 3],
    
    /// Diagnostic counter for completed transfers
    pub transfers_completed: u64,
}

impl Dmac {
    /// Create a new Dmac instance
    pub fn new() -> Self {
        Self {
            ch: [
                DmaChannel { sar: 0, dar: 0, tcr: 0, chcr: 0 },
                DmaChannel { sar: 0, dar: 0, tcr: 0, chcr: 0 },
                DmaChannel { sar: 0, dar: 0, tcr: 0, chcr: 0 },
                DmaChannel { sar: 0, dar: 0, tcr: 0, chcr: 0 },
                DmaChannel { sar: 0, dar: 0, tcr: 0, chcr: 0 },
                DmaChannel { sar: 0, dar: 0, tcr: 0, chcr: 0 },
            ],
            dmaor: 0,
            dmars: [0; 3],
            transfers_completed: 0,
        }
    }
    
    /// Reset all registers and state
    pub fn reset(&mut self) {
        *self = Self::new();
    }
    
    /// Read from DMA register space
    pub fn read(&self, vaddr: u32, _size: usize) -> u32 {
        let offset = vaddr & 0xFFFF;
        
        // CH0..3 at 0xFE00_8020 + ch * 0x10
        if offset >= 0x8020 && offset < 0x8060 {
            let ch = ((offset - 0x8020) / 0x10) as usize;
            let reg_offset = (offset - 0x8020) % 0x10;
            
            if ch < 6 {
                match reg_offset {
                    0x00 => self.ch[ch].sar,
                    0x04 => self.ch[ch].dar,
                    0x08 => self.ch[ch].tcr,
                    0x0C => self.ch[ch].chcr,
                    _ => 0,
                }
            } else {
                0
            }
        }
        // DMAOR at 0xFE00_8060
        else if offset == 0x8060 {
            self.dmaor as u32
        }
        // CH4..5 at 0xFE00_8070 + (ch - 4) * 0x10
        else if offset >= 0x8070 && offset < 0x8090 {
            let ch = 4 + ((offset - 0x8070) / 0x10) as usize;
            let reg_offset = (offset - 0x8070) % 0x10;
            
            if ch < 6 {
                match reg_offset {
                    0x00 => self.ch[ch].sar,
                    0x04 => self.ch[ch].dar,
                    0x08 => self.ch[ch].tcr,
                    0x0C => self.ch[ch].chcr,
                    _ => 0,
                }
            } else {
                0
            }
        }
        // DMARS0..2 at 0xFE00_9000, 0xFE00_9004, 0xFE00_9008
        else if offset >= 0x9000 && offset < 0x900C {
            let idx = ((offset - 0x9000) / 4) as usize;
            if idx < 3 {
                self.dmars[idx] as u32
            } else {
                0
            }
        }
        else {
            0
        }
    }
    
    /// Write to DMA register space
    /// Returns true if DMAOR.DME == 1 and any channel is runnable (DE=1 && TE=0)
    pub fn write(&mut self, vaddr: u32, val: u32, _size: usize) -> bool {
        let offset = vaddr & 0xFFFF;
        
        // CH0..3 at 0xFE00_8020 + ch * 0x10
        if offset >= 0x8020 && offset < 0x8060 {
            let ch = ((offset - 0x8020) / 0x10) as usize;
            let reg_offset = (offset - 0x8020) % 0x10;
            
            if ch < 6 {
                match reg_offset {
                    0x00 => self.ch[ch].sar = val,
                    0x04 => self.ch[ch].dar = val,
                    0x08 => self.ch[ch].tcr = val,
                    0x0C => self.ch[ch].chcr = val,
                    _ => {}
                }
            }
        }
        // DMAOR at 0xFE00_8060
        else if offset == 0x8060 {
            self.dmaor = (val & 0xFFFF) as u16;
        }
        // CH4..5 at 0xFE00_8070 + (ch - 4) * 0x10
        else if offset >= 0x8070 && offset < 0x8090 {
            let ch = 4 + ((offset - 0x8070) / 0x10) as usize;
            let reg_offset = (offset - 0x8070) % 0x10;
            
            if ch < 6 {
                match reg_offset {
                    0x00 => self.ch[ch].sar = val,
                    0x04 => self.ch[ch].dar = val,
                    0x08 => self.ch[ch].tcr = val,
                    0x0C => self.ch[ch].chcr = val,
                    _ => {}
                }
            }
        }
        // DMARS0..2 at 0xFE00_9000, 0xFE00_9004, 0xFE00_9008
        else if offset >= 0x9000 && offset < 0x900C {
            let idx = ((offset - 0x9000) / 4) as usize;
            if idx < 3 {
                self.dmars[idx] = (val & 0xFFFF) as u16;
            }
        }
        
        // Check if DMA is enabled and any channel is runnable
        self.is_dma_runnable()
    }
    
    /// Check if DMA is enabled and any channel is runnable
    fn is_dma_runnable(&self) -> bool {
        if (self.dmaor & 0x0001) == 0 {
            return false;
        }
        for ch in &self.ch {
            let de = (ch.chcr & 0x01) != 0;
            let te = (ch.chcr & 0x02) != 0;
            if de && !te {
                return true;
            }
        }
        false
    }

    pub fn channel_irqs(&self) -> [bool; 6] {
        let mut irqs = [false; 6];
        for (i, ch) in self.ch.iter().enumerate() {
            irqs[i] = (ch.chcr & 0x06) == 0x06;
        }
        irqs
    }
    
    /// Decode SH-4A TS bits to get unit bytes
    /// TS = ((chcr >> 20) & 1) << 2 | ((chcr >> 4) & 3)
    pub fn unit_bytes(chcr: u32) -> u32 {
        let ts = (((chcr >> 20) & 1) << 2) | ((chcr >> 4) & 3);
        
        match ts {
            0 => 1,
            1 => 2,
            2 => 4,
            3 => 16,
            4 => 32,
            _ => 2,
        }
    }
    
    /// Get step delta based on mode and unit
    /// SM = (chcr >> 12) & 3, DM = (chcr >> 14) & 3
    pub fn step_delta(mode: u32, unit: u32) -> i32 {
        match mode {
            0 => 0,  // fixed
            1 => unit as i32,  // inc
            2 => -(unit as i32),  // dec
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_new_dmac() {
        let dmac = Dmac::new();
        assert_eq!(dmac.dmaor, 0);
        assert_eq!(dmac.transfers_completed, 0);
    }
    
    #[test]
    fn test_unit_bytes() {
        assert_eq!(Dmac::unit_bytes(0x00000000), 1);
        assert_eq!(Dmac::unit_bytes(0x00000010), 2);
        assert_eq!(Dmac::unit_bytes(0x00000020), 4);
        assert_eq!(Dmac::unit_bytes(0x00000030), 16);
        assert_eq!(Dmac::unit_bytes(0x00100000), 32);
    }
    
    #[test]
    fn test_step_delta() {
        assert_eq!(Dmac::step_delta(0, 4), 0);
        assert_eq!(Dmac::step_delta(1, 4), 4);
        assert_eq!(Dmac::step_delta(2, 4), -4);
    }
    
    #[test]
    fn test_channel_irqs() {
        let mut dmac = Dmac::new();
        
        // Set up channel 0 with DE=1 (bit 0), TE=1 (bit 1), IE=1 (bit 2)
        dmac.ch[0].chcr = 0x07;
        
        let irqs = dmac.channel_irqs();
        assert!(irqs[0]);
        assert!(!irqs[1]);
    }
}