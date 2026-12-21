/// TMU (Timer Unit) channel
#[derive(Debug, Clone, Copy)]
pub struct TmuChannel {
    /// Timer Counter Register
    pub tcor: u32,
    /// Timer Counter
    pub tcnt: u32,
    /// Timer Control Register
    pub tcr: u16,
    /// Fractional cycles for precise timing
    pub frac_cycles: u64,
}

/// TMU (Timer Unit) with 3 channels
pub struct Tmu {
    /// Timer Start Register (0x0449_0004)
    pub tstr: u8,
    /// Channels 0, 1, 2
    pub ch: [TmuChannel; 3],
}

impl Tmu {
    /// Create new TMU
    pub fn new() -> Self {
        Self {
            tstr: 0,
            ch: [
                TmuChannel { tcor: 0, tcnt: 0, tcr: 0, frac_cycles: 0 },
                TmuChannel { tcor: 0, tcnt: 0, tcr: 0, frac_cycles: 0 },
                TmuChannel { tcor: 0, tcnt: 0, tcr: 0, frac_cycles: 0 },
            ],
        }
    }

    /// Reset to initial state
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Get prescaler value from TCR bits 0..2
    fn get_prescaler(tcr: u16) -> u32 {
        match tcr & 7 {
            0 => 4,
            1 => 16,
            2 => 64,
            3 => 256,
            4 => 1024,
            _ => 4,
        }
    }

    /// Advance timer by cpu_cycles
    /// Returns array of 3 bools indicating whether each channel asserts IRQ
    pub fn advance(&mut self, cpu_cycles: u64, cpu_hz: u32, pphi_hz: u32) -> [bool; 3] {
        let mut irq_flags = [false; 3];

        for i in 0..3 {
            let ch = &mut self.ch[i];
            
            // Check if channel is enabled (TSTR bit i)
            if (self.tstr & (1 << i)) == 0 {
                continue;
            }

            // Calculate timer tick frequency
            let prescaler = Self::get_prescaler(ch.tcr);
            let timer_hz = pphi_hz / prescaler;
            
            // Convert CPU cycles to timer ticks
            let ticks = (cpu_cycles as u64 * timer_hz as u64) / cpu_hz as u64;
            let remainder = (cpu_cycles as u64 * timer_hz as u64) % cpu_hz as u64;
            
            // Add fractional cycles
            ch.frac_cycles += remainder;
            let extra_ticks = ch.frac_cycles / cpu_hz as u64;
            ch.frac_cycles %= cpu_hz as u64;
            
            let total_ticks = ticks + extra_ticks;
            if total_ticks > 0 {
                let (next, underflowed) = ch.tcnt.overflowing_sub(total_ticks as u32);
                if underflowed || total_ticks > ch.tcnt as u64 {
                    let period = (ch.tcor as u64).saturating_add(1).max(1);
                    let rem = (total_ticks - ch.tcnt as u64 - 1) % period;
                    ch.tcnt = ch.tcor.saturating_sub(rem as u32);
                    ch.tcr |= 1 << 8;
                } else {
                    ch.tcnt = next;
                }
            }
            
            // Check if IRQ is asserted (UNF bit 8 && UNIE bit 5)
            irq_flags[i] = (ch.tcr & (1 << 8)) != 0 && (ch.tcr & (1 << 5)) != 0;
        }

        irq_flags
    }

    /// Get cycles until next IRQ (for O(1) SLEEP fast-forwarding)
    pub fn cycles_until_next_irq(&self, cpu_hz: u32, pphi_hz: u32) -> Option<u64> {
        let mut min_cycles: Option<u64> = None;

        for i in 0..3 {
            let ch = &self.ch[i];
            
            // Check if channel is enabled and UNIE is set
            if (self.tstr & (1 << i)) == 0 {
                continue;
            }
            if (ch.tcr & (1 << 5)) == 0 {
                continue;
            }

            // Calculate timer tick frequency
            let prescaler = Self::get_prescaler(ch.tcr);
            let timer_hz = pphi_hz / prescaler;
            
            // Calculate ticks until underflow
            let ticks_until = ch.tcnt as u64;
            
            // Convert to CPU cycles
            let cycles = (ticks_until * cpu_hz as u64) / timer_hz as u64;
            
            if min_cycles.is_none() || cycles < min_cycles.unwrap() {
                min_cycles = Some(cycles);
            }
        }

        min_cycles
    }

    /// Read register at physical address
    pub fn read(&self, paddr: u32, _size: usize) -> u32 {
        match paddr {
            0x0449_0004 => self.tstr as u32,
            0x0449_0008 => self.ch[0].tcor,
            0x0449_000C => self.ch[0].tcnt,
            0x0449_0010 => self.ch[0].tcr as u32,
            0x0449_0014 => self.ch[1].tcor,
            0x0449_0018 => self.ch[1].tcnt,
            0x0449_001C => self.ch[1].tcr as u32,
            0x0449_0020 => self.ch[2].tcor,
            0x0449_0024 => self.ch[2].tcnt,
            0x0449_0028 => self.ch[2].tcr as u32,
            _ => 0,
        }
    }

    /// Write register at physical address
    pub fn write(&mut self, paddr: u32, val: u32, _size: usize) {
        match paddr {
            0x0449_0004 => self.tstr = val as u8,
            0x0449_0008 => self.ch[0].tcor = val,
            0x0449_000C => self.ch[0].tcnt = val,
            0x0449_0010 => self.ch[0].tcr = val as u16,
            0x0449_0014 => self.ch[1].tcor = val,
            0x0449_0018 => self.ch[1].tcnt = val,
            0x0449_001C => self.ch[1].tcr = val as u16,
            0x0449_0020 => self.ch[2].tcor = val,
            0x0449_0024 => self.ch[2].tcnt = val,
            0x0449_0028 => self.ch[2].tcr = val as u16,
            _ => {}
        }
    }
}

impl Default for Tmu {
    fn default() -> Self {
        Self::new()
    }
}

/// ETMU (Enhanced Timer Unit) channel
#[derive(Debug, Clone, Copy)]
pub struct EtmuChannel {
    /// Timer Start Register
    pub tstr: u8,
    /// Timer Counter Register
    pub tcor: u32,
    /// Timer Counter
    pub tcnt: u32,
    /// Timer Control Register
    pub tcr: u8,
    /// Timer I/O Control Register
    pub tior: u8,
    /// Fractional cycles for precise timing
    pub frac_cycles: u64,
}

/// ETMU (Enhanced Timer Unit) with 6 channels
pub struct Etmu {
    /// Channels 0..5
    pub ch: [EtmuChannel; 6],
}

impl Etmu {
    /// Create new ETMU
    pub fn new() -> Self {
        Self {
            ch: [
                EtmuChannel { tstr: 0, tcor: 0, tcnt: 0, tcr: 0, tior: 0, frac_cycles: 0 },
                EtmuChannel { tstr: 0, tcor: 0, tcnt: 0, tcr: 0, tior: 0, frac_cycles: 0 },
                EtmuChannel { tstr: 0, tcor: 0, tcnt: 0, tcr: 0, tior: 0, frac_cycles: 0 },
                EtmuChannel { tstr: 0, tcor: 0, tcnt: 0, tcr: 0, tior: 0, frac_cycles: 0 },
                EtmuChannel { tstr: 0, tcor: 0, tcnt: 0, tcr: 0, tior: 0, frac_cycles: 0 },
                EtmuChannel { tstr: 0, tcor: 0, tcnt: 0, tcr: 0, tior: 0, frac_cycles: 0 },
            ],
        }
    }

    /// Reset to initial state
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Advance timer by cpu_cycles
    /// Returns array of 6 bools indicating whether each channel asserts IRQ
    pub fn advance(&mut self, cpu_cycles: u64, cpu_hz: u32) -> [bool; 6] {
        let mut irq_flags = [false; 6];

        // ETMU uses 32_768 Hz TCLK
        let timer_hz = 32_768u32;

        for i in 0..6 {
            let ch = &mut self.ch[i];
            
            // Check if channel is enabled (TSTR bit 0)
            if (ch.tstr & 1) == 0 {
                continue;
            }

            // Convert CPU cycles to timer ticks
            let ticks = (cpu_cycles as u64 * timer_hz as u64) / cpu_hz as u64;
            let remainder = (cpu_cycles as u64 * timer_hz as u64) % cpu_hz as u64;
            
            // Add fractional cycles
            ch.frac_cycles += remainder;
            let extra_ticks = ch.frac_cycles / cpu_hz as u64;
            ch.frac_cycles %= cpu_hz as u64;
            
            let total_ticks = ticks + extra_ticks;
            if total_ticks > 0 {
                let (next, underflowed) = ch.tcnt.overflowing_sub(total_ticks as u32);
                if underflowed || total_ticks > ch.tcnt as u64 {
                    let period = (ch.tcor as u64).saturating_add(1).max(1);
                    let rem = (total_ticks - ch.tcnt as u64 - 1) % period;
                    ch.tcnt = ch.tcor.saturating_sub(rem as u32);
                    ch.tcr |= 1;
                } else {
                    ch.tcnt = next;
                }
            }
            
            // Check if IRQ is asserted (UNF bit 0 && UNIE bit 1)
            irq_flags[i] = (ch.tcr & 1) != 0 && (ch.tcr & 2) != 0;
        }

        irq_flags
    }

    /// Get cycles until next IRQ (for O(1) SLEEP fast-forwarding)
    pub fn cycles_until_next_irq(&self, cpu_hz: u32) -> Option<u64> {
        let mut min_cycles: Option<u64> = None;
        let timer_hz = 32_768u32;

        for i in 0..6 {
            let ch = &self.ch[i];
            
            // Check if channel is enabled and UNIE is set
            if (ch.tstr & 1) == 0 {
                continue;
            }
            if (ch.tcr & 2) == 0 {
                continue;
            }

            // Calculate ticks until underflow
            let ticks_until = ch.tcnt as u64;
            
            // Convert to CPU cycles
            let cycles = (ticks_until * cpu_hz as u64) / timer_hz as u64;
            
            if min_cycles.is_none() || cycles < min_cycles.unwrap() {
                min_cycles = Some(cycles);
            }
        }

        min_cycles
    }

    /// Read register at physical address
    pub fn read(&self, paddr: u32, _size: usize) -> u32 {
        let base = 0x044D_0030;
        if paddr < base || paddr >= base + 6 * 0x20 {
            return 0;
        }

        let offset = paddr - base;
        let ch_idx = (offset / 0x20) as usize;
        let reg_offset = offset % 0x20;

        if ch_idx >= 6 {
            return 0;
        }

        let ch = &self.ch[ch_idx];

        match reg_offset {
            0x00 => ch.tstr as u32,
            0x04 => ch.tcor,
            0x08 => ch.tcnt,
            0x0C => ch.tcr as u32,
            0x10 => ch.tior as u32,
            _ => 0,
        }
    }

    /// Write register at physical address
    pub fn write(&mut self, paddr: u32, val: u32, _size: usize) {
        let base = 0x044D_0030;
        if paddr < base || paddr >= base + 6 * 0x20 {
            return;
        }

        let offset = paddr - base;
        let ch_idx = (offset / 0x20) as usize;
        let reg_offset = offset % 0x20;

        if ch_idx >= 6 {
            return;
        }

        let ch = &mut self.ch[ch_idx];

        match reg_offset {
            0x00 => ch.tstr = val as u8,
            0x04 => ch.tcor = val,
            0x08 => ch.tcnt = val,
            0x0C => ch.tcr = val as u8,
            0x10 => ch.tior = val as u8,
            _ => {}
        }
    }
}

impl Default for Etmu {
    fn default() -> Self {
        Self::new()
    }
}