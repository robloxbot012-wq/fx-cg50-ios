/// Clock Pulse Generator power management
pub struct CpgPower {
    /// Frequency Control Register (0x0415_0000)
    pub frqcr: u32,
    /// Standby Control Register (0x0415_0020)
    pub stbcr: u32,
    /// PLL Control Register (0x0415_0024)
    pub pllcr: u32,
    /// Module Standby Pattern Control Registers (0x0415_0030, 0x34, 0x38)
    pub mstpcr: [u32; 3],
    /// Bus Access Register (0x0415_0040)
    pub bar: u32,
    /// FLL Frequency Register (0x0415_0050)
    pub fllfrq: u32,
    /// CPU clock frequency in Hz
    pub cpu_hz: u32,
    /// Peripheral clock frequency in Hz
    pub pphi_hz: u32,
}

impl CpgPower {
    /// Create new CPG with default values
    pub fn new() -> Self {
        Self {
            frqcr: 0x0E1A_3511,
            stbcr: 0,
            pllcr: 0x0000_5000,
            mstpcr: [0; 3],
            bar: 0,
            fllfrq: 0x0000_4384, // multiplier 900 -> 29.4912 MHz
            cpu_hz: 58_982_400,
            pphi_hz: 29_491_200,
        }
    }

    /// Reset to initial state
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Recompute clock frequencies from register values
    /// Clamps to sane ranges to prevent division by zero
    pub fn recompute_clocks(&mut self) {
        // Extract multiplier from FLLFRQ (bits 15..0)
        let mult = (self.fllfrq & 0xFFFF) as u32;
        
        // Base frequency assumption: 32.768 kHz crystal
        // FLL multiplies by (mult + 1)
        let base_hz = 32_768;
        let fll_out = base_hz * (mult + 1);
        
        // Extract CPU multiplier from FRQCR (bits 7..0)
        let cpu_mult = (self.frqcr & 0xFF) as u32;
        
        // Calculate CPU frequency
        let mut cpu = fll_out * (cpu_mult + 1);
        
        // Clamp to sane range [14_745_600..=117_964_800]
        cpu = cpu.clamp(14_745_600, 117_964_800);
        
        // Calculate peripheral frequency (typically CPU/2)
        let mut pphi = cpu / 2;
        
        // Clamp to sane range [7_372_800..=58_982_400]
        pphi = pphi.clamp(7_372_800, 58_982_400);
        
        self.cpu_hz = cpu;
        self.pphi_hz = pphi;
    }

    /// Get cycles per frame (60 Hz)
    pub fn cycles_per_frame(&self) -> u64 {
        let cycles = self.cpu_hz / 60;
        cycles.max(100_000) as u64
    }

    /// Read register at physical address
    pub fn read(&self, paddr: u32, _size: usize) -> u32 {
        match paddr {
            0x0415_0000 => self.frqcr,
            0x0415_0020 => self.stbcr,
            0x0415_0024 => self.pllcr,
            0x0415_0030 => self.mstpcr[0],
            0x0415_0034 => self.mstpcr[1],
            0x0415_0038 => self.mstpcr[2],
            0x0415_0040 => self.bar,
            0x0415_0050 => self.fllfrq,
            _ => 0,
        }
    }

    /// Write register at physical address
    pub fn write(&mut self, paddr: u32, val: u32, _size: usize) {
        match paddr {
            0x0415_0000 => {
                self.frqcr = val;
                // Always clear clock-change busy bit (bit 31 KICK) immediately
                // so boot PLL loops never stall
                self.frqcr &= !(1 << 31);
                self.recompute_clocks();
            }
            0x0415_0020 => self.stbcr = val,
            0x0415_0024 => {
                self.pllcr = val;
                self.recompute_clocks();
            }
            0x0415_0030 => self.mstpcr[0] = val,
            0x0415_0034 => self.mstpcr[1] = val,
            0x0415_0038 => self.mstpcr[2] = val,
            0x0415_0040 => self.bar = val,
            0x0415_0050 => {
                self.fllfrq = val;
                self.recompute_clocks();
            }
            _ => {}
        }
    }
}

impl Default for CpgPower {
    fn default() -> Self {
        Self::new()
    }
}