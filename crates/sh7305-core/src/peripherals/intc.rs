/// Interrupt source enumeration for SH7305 INTC
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IrqSource {
    Tmu0,
    Tmu1,
    Tmu2,
    Etmu0,
    Etmu1,
    Etmu2,
    Etmu3,
    Etmu4,
    Etmu5,
    Dmac0,
    Dmac1,
    Dmac2,
    Dmac3,
    Dmac4,
    Dmac5,
    RtcAlarm,
    RtcPeriodic,
    RtcCarry,
    Keysc,
    Adc,
    Irq0AcOn,
}

impl IrqSource {
    /// Convert to u8 index (0..21)
    pub fn to_index(self) -> u8 {
        match self {
            IrqSource::Tmu0 => 0,
            IrqSource::Tmu1 => 1,
            IrqSource::Tmu2 => 2,
            IrqSource::Etmu0 => 3,
            IrqSource::Etmu1 => 4,
            IrqSource::Etmu2 => 5,
            IrqSource::Etmu3 => 6,
            IrqSource::Etmu4 => 7,
            IrqSource::Etmu5 => 8,
            IrqSource::Dmac0 => 9,
            IrqSource::Dmac1 => 10,
            IrqSource::Dmac2 => 11,
            IrqSource::Dmac3 => 12,
            IrqSource::Dmac4 => 13,
            IrqSource::Dmac5 => 14,
            IrqSource::RtcAlarm => 15,
            IrqSource::RtcPeriodic => 16,
            IrqSource::RtcCarry => 17,
            IrqSource::Keysc => 18,
            IrqSource::Adc => 19,
            IrqSource::Irq0AcOn => 20,
        }
    }

    /// Create from u8 index
    pub fn from_index(idx: u8) -> Option<Self> {
        match idx {
            0 => Some(IrqSource::Tmu0),
            1 => Some(IrqSource::Tmu1),
            2 => Some(IrqSource::Tmu2),
            3 => Some(IrqSource::Etmu0),
            4 => Some(IrqSource::Etmu1),
            5 => Some(IrqSource::Etmu2),
            6 => Some(IrqSource::Etmu3),
            7 => Some(IrqSource::Etmu4),
            8 => Some(IrqSource::Etmu5),
            9 => Some(IrqSource::Dmac0),
            10 => Some(IrqSource::Dmac1),
            11 => Some(IrqSource::Dmac2),
            12 => Some(IrqSource::Dmac3),
            13 => Some(IrqSource::Dmac4),
            14 => Some(IrqSource::Dmac5),
            15 => Some(IrqSource::RtcAlarm),
            16 => Some(IrqSource::RtcPeriodic),
            17 => Some(IrqSource::RtcCarry),
            18 => Some(IrqSource::Keysc),
            19 => Some(IrqSource::Adc),
            20 => Some(IrqSource::Irq0AcOn),
            _ => None,
        }
    }
}

/// Static metadata for each IRQ source
#[derive(Debug, Clone, Copy)]
struct IrqMeta {
    intevt: u32,
    ipr_idx: usize,
    ipr_shift: u8,
    imr_idx: usize,
    imr_bit: u8,
}

const IRQ_META: [IrqMeta; 21] = [
    // Tmu0/1/2: 0x400/0x420/0x440, IPRA(0) shifts 12/8/4, IMR4 bits 4/5/6
    IrqMeta { intevt: 0x400, ipr_idx: 0, ipr_shift: 12, imr_idx: 4, imr_bit: 4 },
    IrqMeta { intevt: 0x420, ipr_idx: 0, ipr_shift: 8, imr_idx: 4, imr_bit: 5 },
    IrqMeta { intevt: 0x440, ipr_idx: 0, ipr_shift: 4, imr_idx: 4, imr_bit: 6 },
    // Etmu0..5: 0x9E0, 0xC20, 0xC40, 0x900, 0xD00, 0xFA0
    // IPRJ(9)/IPRL(11), IMR6/IMR8/IMR9
    IrqMeta { intevt: 0x9E0, ipr_idx: 9, ipr_shift: 12, imr_idx: 6, imr_bit: 0 },
    IrqMeta { intevt: 0xC20, ipr_idx: 9, ipr_shift: 8, imr_idx: 6, imr_bit: 1 },
    IrqMeta { intevt: 0xC40, ipr_idx: 9, ipr_shift: 4, imr_idx: 6, imr_bit: 2 },
    IrqMeta { intevt: 0x900, ipr_idx: 11, ipr_shift: 12, imr_idx: 8, imr_bit: 0 },
    IrqMeta { intevt: 0xD00, ipr_idx: 11, ipr_shift: 8, imr_idx: 8, imr_bit: 1 },
    IrqMeta { intevt: 0xFA0, ipr_idx: 11, ipr_shift: 4, imr_idx: 8, imr_bit: 2 },
    // Dmac0..3: 0x800/0x820/0x840/0x860, IPRE(4) shifts 12/8/4/0, IMR1 bits 0..3
    IrqMeta { intevt: 0x800, ipr_idx: 4, ipr_shift: 12, imr_idx: 1, imr_bit: 0 },
    IrqMeta { intevt: 0x820, ipr_idx: 4, ipr_shift: 8, imr_idx: 1, imr_bit: 1 },
    IrqMeta { intevt: 0x840, ipr_idx: 4, ipr_shift: 4, imr_idx: 1, imr_bit: 2 },
    IrqMeta { intevt: 0x860, ipr_idx: 4, ipr_shift: 0, imr_idx: 1, imr_bit: 3 },
    // Dmac4..5: 0xB80/0xBA0, IPRF(5) shift 12, IMR5 bits 0..1
    IrqMeta { intevt: 0xB80, ipr_idx: 5, ipr_shift: 12, imr_idx: 5, imr_bit: 0 },
    IrqMeta { intevt: 0xBA0, ipr_idx: 5, ipr_shift: 8, imr_idx: 5, imr_bit: 1 },
    // RtcAlarm/RtcPeriodic/RtcCarry: 0xA80/0xAA0/0xAC0, IPRK(10) shift 0, IMR10 bits 0/1/2
    IrqMeta { intevt: 0xA80, ipr_idx: 10, ipr_shift: 0, imr_idx: 10, imr_bit: 0 },
    IrqMeta { intevt: 0xAA0, ipr_idx: 10, ipr_shift: 4, imr_idx: 10, imr_bit: 1 },
    IrqMeta { intevt: 0xAC0, ipr_idx: 10, ipr_shift: 8, imr_idx: 10, imr_bit: 2 },
    // Keysc: 0xBE0, IPRF(5) shift 8, IMR5 bit 3
    IrqMeta { intevt: 0xBE0, ipr_idx: 5, ipr_shift: 8, imr_idx: 5, imr_bit: 3 },
    // Adc: 0x980, IPRG(6) shift 4, IMR7 bit 0
    IrqMeta { intevt: 0x980, ipr_idx: 6, ipr_shift: 4, imr_idx: 7, imr_bit: 0 },
    // Irq0AcOn: 0x600, priority from INTPRI00 bits 31..28, mask from INTMSK00 bit 7
    IrqMeta { intevt: 0x600, ipr_idx: 0, ipr_shift: 0, imr_idx: 0, imr_bit: 0 },
];

/// Interrupt Controller
pub struct Intc {
    /// Interrupt Priority Registers (0x0408_0000..=0x0408_002C, stride 4)
    pub ipr: [u16; 12],
    /// Interrupt Mask Registers (0x0408_0080..=0x0408_00B0, stride 4)
    /// bit=1 means MASKED
    pub imr: [u8; 13],
    /// Interrupt Control Register 0 (0x0414_0000)
    pub icr0: u16,
    /// Interrupt Control Register 1 (0x0414_001C)
    pub icr1: u16,
    /// Interrupt Priority Register 00 (0x0414_0010)
    pub intpri00: u32,
    /// Interrupt Request Register 00 (0x0414_0024)
    pub intreq00: u8,
    /// Interrupt Mask Register 00 (0x0414_0044)
    pub intmsk00: u8,
    /// User Interrupt Mask (0x0470_0000)
    pub userimask: u32,
    /// Pending mask (bit per IRQ source)
    pub pending_mask: u64,
}

impl Intc {
    /// Create new INTC with reset values
    pub fn new() -> Self {
        Self {
            ipr: [0; 12],
            imr: [0; 13],
            icr0: 0,
            icr1: 0,
            intpri00: 0,
            intreq00: 0,
            intmsk00: 0,
            userimask: 0,
            pending_mask: 0,
        }
    }

    /// Reset to initial state
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Set pending state for an IRQ source
    pub fn set_pending(&mut self, src: IrqSource, asserted: bool) {
        let idx = src.to_index() as usize;
        if asserted {
            self.pending_mask |= 1u64 << idx;
        } else {
            self.pending_mask &= !(1u64 << idx);
        }
    }

    /// Get highest priority pending interrupt
    /// Returns (source, intevt, priority) for highest priority > cpu_imask that is not masked
    pub fn highest_pending(&self, cpu_imask: u8) -> Option<(IrqSource, u32, u8)> {
        let mut best: Option<(IrqSource, u32, u8)> = None;
        let mut best_prio: u8 = 0;

        for idx in 0..21 {
            // Check if pending
            if (self.pending_mask & (1u64 << idx)) == 0 {
                continue;
            }

            let src = IrqSource::from_index(idx)?;
            let meta = &IRQ_META[idx as usize];

            // Check if masked in IMR
            if (self.imr[meta.imr_idx] & (1 << meta.imr_bit)) != 0 {
                continue;
            }

            // Special handling for Irq0AcOn
            if src == IrqSource::Irq0AcOn {
                // Check INTMSK00 bit 7
                if (self.intmsk00 & 0x80) != 0 {
                    continue;
                }
                // Priority from INTPRI00 bits 31..28
                let prio = ((self.intpri00 >> 28) & 0xF) as u8;
                if prio == 0 {
                    continue; // Priority 0 means disabled
                }
                if prio > cpu_imask && prio > best_prio {
                    best_prio = prio;
                    best = Some((src, meta.intevt, prio));
                }
                continue;
            }

            // Get priority from IPR
            let ipr_val = self.ipr[meta.ipr_idx];
            let prio = ((ipr_val >> meta.ipr_shift) & 0xF) as u8;

            // Priority 0 means disabled
            if prio == 0 {
                continue;
            }

            // Check if priority is higher than CPU mask
            if prio > cpu_imask && prio > best_prio {
                best_prio = prio;
                best = Some((src, meta.intevt, prio));
            }
        }

        best
    }

    /// Read register at physical address
    pub fn read(&self, paddr: u32, _size: usize) -> u32 {
        match paddr {
            0x0408_0000..=0x0408_002C => {
                let idx = ((paddr - 0x0408_0000) / 4) as usize;
                if idx < 12 {
                    self.ipr[idx] as u32
                } else {
                    0
                }
            }
            0x0408_0080..=0x0408_00B0 => {
                let idx = ((paddr - 0x0408_0080) / 4) as usize;
                if idx < 13 {
                    self.imr[idx] as u32
                } else {
                    0
                }
            }
            0x0414_0000 => self.icr0 as u32,
            0x0414_001C => self.icr1 as u32,
            0x0414_0010 => self.intpri00,
            0x0414_0024 => self.intreq00 as u32,
            0x0414_0044 => self.intmsk00 as u32,
            0x0470_0000 => self.userimask,
            _ => 0,
        }
    }

    /// Write register at physical address
    pub fn write(&mut self, paddr: u32, val: u32, _size: usize) {
        match paddr {
            0x0408_0000..=0x0408_002C => {
                let idx = ((paddr - 0x0408_0000) / 4) as usize;
                if idx < 12 {
                    self.ipr[idx] = val as u16;
                }
            }
            0x0408_0080..=0x0408_00B0 => {
                // Writing IMR sets bits (OR operation)
                let idx = ((paddr - 0x0408_0080) / 4) as usize;
                if idx < 13 {
                    self.imr[idx] |= val as u8;
                }
            }
            0x0408_00C0..=0x0408_00F0 => {
                // MSKCLR: clears bits (AND NOT operation)
                let idx = ((paddr - 0x0408_00C0) / 4) as usize;
                if idx < 13 {
                    self.imr[idx] &= !(val as u8);
                }
            }
            0x0414_0000 => self.icr0 = val as u16,
            0x0414_001C => self.icr1 = val as u16,
            0x0414_0010 => self.intpri00 = val,
            0x0414_0024 => self.intreq00 = val as u8,
            0x0414_0044 => {
                // Writing INTMSK00 sets bits (OR operation)
                self.intmsk00 |= val as u8;
            }
            0x0414_0064 => {
                // Writing INTMSKCLR00 clears bits (AND NOT operation)
                self.intmsk00 &= !(val as u8);
            }
            0x0470_0000 => self.userimask = val,
            _ => {}
        }
    }
}

impl Default for Intc {
    fn default() -> Self {
        Self::new()
    }
}