/// Host wall clock time
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostWallClock {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub weekday: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl Default for HostWallClock {
    fn default() -> Self {
        Self {
            year: 2026,
            month: 1,
            day: 1,
            weekday: 4, // Thursday
            hour: 0,
            minute: 0,
            second: 0,
        }
    }
}

/// Real-Time Clock
pub struct Rtc {
    /// 1/64 second counter (BCD)
    pub r64cnt: u8,
    /// Second counter (BCD)
    pub rseccnt: u8,
    /// Minute counter (BCD)
    pub rmincnt: u8,
    /// Hour counter (BCD)
    pub rhrcnt: u8,
    /// Weekday counter (BCD)
    pub rwkcnt: u8,
    /// Day counter (BCD)
    pub rdaycnt: u8,
    /// Month counter (BCD)
    pub rmoncnt: u8,
    /// Year counter (BCD)
    pub ryrcnt: u16,
    /// Alarm registers (8 bytes)
    pub alarms: [u8; 8],
    /// RTC Control Register 1
    pub rcr1: u8,
    /// RTC Control Register 2
    pub rcr2: u8,
    /// Fractional cycles for precise timing
    pub frac_cycles: u64,
}

impl Rtc {
    /// Create new RTC with initial clock
    pub fn new(clock: HostWallClock) -> Self {
        let mut rtc = Self {
            r64cnt: 0,
            rseccnt: 0,
            rmincnt: 0,
            rhrcnt: 0,
            rwkcnt: 0,
            rdaycnt: 0,
            rmoncnt: 0,
            ryrcnt: 0,
            alarms: [0; 8],
            rcr1: 0,
            rcr2: 0,
            frac_cycles: 0,
        };
        rtc.sync_clock(clock);
        rtc
    }

    /// Convert decimal to BCD
    fn dec_to_bcd(val: u8) -> u8 {
        ((val / 10) << 4) | (val % 10)
    }

    /// Convert BCD to decimal
    fn bcd_to_dec(bcd: u8) -> u8 {
        ((bcd >> 4) * 10) + (bcd & 0x0F)
    }

    /// Sync RTC with host wall clock
    pub fn sync_clock(&mut self, clock: HostWallClock) {
        self.r64cnt = 0;
        self.rseccnt = Self::dec_to_bcd(clock.second);
        self.rmincnt = Self::dec_to_bcd(clock.minute);
        self.rhrcnt = Self::dec_to_bcd(clock.hour);
        self.rwkcnt = Self::dec_to_bcd(clock.weekday);
        self.rdaycnt = Self::dec_to_bcd(clock.day);
        self.rmoncnt = Self::dec_to_bcd(clock.month);
        self.ryrcnt = ((Self::dec_to_bcd((clock.year / 100) as u8) as u16) << 8)
            | Self::dec_to_bcd((clock.year % 100) as u8) as u16;
    }

    /// Advance RTC by cpu_cycles
    /// Returns (alarm_irq, periodic_irq, carry_irq)
    pub fn advance(&mut self, cpu_cycles: u64, cpu_hz: u32) -> (bool, bool, bool) {
        // RTC runs at 32_768 Hz
        let timer_hz = 32_768u32;
        
        // Convert CPU cycles to 1/64 second ticks
        let ticks = (cpu_cycles as u64 * timer_hz as u64) / cpu_hz as u64;
        let remainder = (cpu_cycles as u64 * timer_hz as u64) % cpu_hz as u64;
        
        // Add fractional cycles
        self.frac_cycles += remainder;
        let extra_ticks = self.frac_cycles / cpu_hz as u64;
        self.frac_cycles %= cpu_hz as u64;
        
        let total_ticks = ticks + extra_ticks;
        
        // Update 1/64 second counter
        self.r64cnt = self.r64cnt.wrapping_add(total_ticks as u8);
        
        let mut alarm_irq = false;
        let mut periodic_irq = false;
        let mut carry_irq = false;
        
        // Check for 1/64 second overflow (carry)
        if self.r64cnt < total_ticks as u8 {
            // Carry occurred
            self.r64cnt = self.r64cnt.wrapping_add(64); // Wrap to 0-63 in BCD
            
            // Increment second counter
            self.rseccnt = self.rseccnt.wrapping_add(1);
            
            // Check for BCD overflow (60 seconds)
            if (self.rseccnt & 0x0F) > 9 || (self.rseccnt >> 4) > 5 {
                self.rseccnt = ((self.rseccnt >> 4) + 1) << 4;
                self.rseccnt &= 0x5F; // Keep in 0-59 range
                if self.rseccnt > 0x59 {
                    self.rseccnt = 0;
                }
                
                // Increment minute counter
                self.rmincnt = self.rmincnt.wrapping_add(1);
                
                // Check for BCD overflow (60 minutes)
                if (self.rmincnt & 0x0F) > 9 || (self.rmincnt >> 4) > 5 {
                    self.rmincnt = ((self.rmincnt >> 4) + 1) << 4;
                    self.rmincnt &= 0x5F;
                    if self.rmincnt > 0x59 {
                        self.rmincnt = 0;
                    }
                    
                    // Increment hour counter
                    self.rhrcnt = self.rhrcnt.wrapping_add(1);
                    
                    // Check for BCD overflow (24 hours)
                    if (self.rhrcnt & 0x0F) > 9 || (self.rhrcnt >> 4) > 2 {
                        self.rhrcnt = ((self.rhrcnt >> 4) + 1) << 4;
                        self.rhrcnt &= 0x2F;
                        if self.rhrcnt > 0x23 {
                            self.rhrcnt = 0;
                        }
                        
                        // Increment weekday counter
                        self.rwkcnt = self.rwkcnt.wrapping_add(1);
                        if self.rwkcnt > 7 {
                            self.rwkcnt = 1;
                        }
                        
                        // Increment day counter
                        self.rdaycnt = self.rdaycnt.wrapping_add(1);
                        if self.rdaycnt > 31 {
                            self.rdaycnt = 1;
                        }
                        
                        // Increment month counter
                        self.rmoncnt = self.rmoncnt.wrapping_add(1);
                        if self.rmoncnt > 12 {
                            self.rmoncnt = 1;
                        }
                        
                        // Increment year counter
                        self.ryrcnt = self.ryrcnt.wrapping_add(1);
                        if (self.ryrcnt & 0x00FF) > 99 {
                            self.ryrcnt = (self.ryrcnt & 0xFF00) + 1;
                            self.ryrcnt &= 0x00FF;
                        }
                        
                        carry_irq = true;
                    }
                }
            }
        }
        
        // Check alarm (simplified - compare second and minute)
        if (self.rcr1 & 0x08) != 0 { // AIE enabled
            let alarm_sec = Self::bcd_to_dec(self.alarms[0]);
            let alarm_min = Self::bcd_to_dec(self.alarms[1]);
            let cur_sec = Self::bcd_to_dec(self.rseccnt);
            let cur_min = Self::bcd_to_dec(self.rmincnt);
            
            if cur_sec == alarm_sec && cur_min == alarm_min {
                alarm_irq = true;
                self.rcr1 |= 0x01; // Set AF flag
            }
        }
        
        // Check periodic interrupt (simplified - every second if enabled)
        if (self.rcr2 & 0x08) != 0 { // RTCEN enabled
            if (self.rcr2 & 0x70) != 0 { // PES (periodic interrupt select)
                periodic_irq = true;
                self.rcr2 |= 0x80; // Set PEF flag
            }
        }
        
        (alarm_irq, periodic_irq, carry_irq)
    }

    /// Get cycles until next IRQ (for O(1) SLEEP fast-forwarding)
    pub fn cycles_until_next_irq(&self, cpu_hz: u32) -> Option<u64> {
        let timer_hz = 32_768u32;
        
        // Check if RTC is enabled
        if (self.rcr2 & 0x08) == 0 {
            return None;
        }
        
        // Calculate ticks until next 1/64 second overflow
        let ticks_until = 64 - (self.r64cnt & 0x3F) as u64;
        
        // Convert to CPU cycles
        let cycles = (ticks_until * cpu_hz as u64) / timer_hz as u64;
        
        Some(cycles)
    }

    /// Read register at physical address
    pub fn read(&self, paddr: u32, _size: usize) -> u32 {
        let base = 0x0413_FEC0;
        if paddr < base || paddr > base + 0x1E {
            return 0;
        }

        let offset = paddr - base;

        match offset {
            0x00 => self.r64cnt as u32,
            0x02 => self.rseccnt as u32,
            0x04 => self.rmincnt as u32,
            0x06 => self.rhrcnt as u32,
            0x08 => self.rwkcnt as u32,
            0x0A => self.rdaycnt as u32,
            0x0C => self.rmoncnt as u32,
            0x0E => self.ryrcnt as u32,
            0x10..=0x1A => {
                let idx = ((offset - 0x10) / 2) as usize;
                if idx < 8 {
                    self.alarms[idx] as u32
                } else {
                    0
                }
            }
            0x1C => self.rcr1 as u32,
            0x1E => self.rcr2 as u32,
            _ => 0,
        }
    }

    /// Write register at physical address
    pub fn write(&mut self, paddr: u32, val: u32, _size: usize) {
        let base = 0x0413_FEC0;
        if paddr < base || paddr > base + 0x1E {
            return;
        }

        let offset = paddr - base;

        match offset {
            0x00 => self.r64cnt = val as u8,
            0x02 => self.rseccnt = val as u8,
            0x04 => self.rmincnt = val as u8,
            0x06 => self.rhrcnt = val as u8,
            0x08 => self.rwkcnt = val as u8,
            0x0A => self.rdaycnt = val as u8,
            0x0C => self.rmoncnt = val as u8,
            0x0E => self.ryrcnt = val as u16,
            0x10..=0x1A => {
                let idx = ((offset - 0x10) / 2) as usize;
                if idx < 8 {
                    self.alarms[idx] = val as u8;
                }
            }
            0x1C => self.rcr1 = val as u8,
            0x1E => self.rcr2 = val as u8,
            _ => {}
        }
    }
}