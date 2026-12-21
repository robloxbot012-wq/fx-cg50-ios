#![forbid(unsafe_code)]

pub mod alu;
pub mod branch;
pub mod decode;
pub mod dsp;

use crate::error::CpuException;

pub const SR_MD: u32 = 1 << 30;
pub const SR_RB: u32 = 1 << 29;
pub const SR_BL: u32 = 1 << 28;
pub const SR_RC_SHIFT: u32 = 16;
pub const SR_RC_MASK: u32 = 0x0FFF << 16;
pub const SR_FD: u32 = 1 << 15;
pub const SR_DSP: u32 = 1 << 12;
pub const SR_M: u32 = 1 << 9;
pub const SR_Q: u32 = 1 << 8;
pub const SR_IMASK_SHIFT: u32 = 4;
pub const SR_IMASK_MASK: u32 = 0xF << 4;
pub const SR_S: u32 = 1 << 1;
pub const SR_T: u32 = 1 << 0;
pub const SR_WRITABLE_MASK: u32 = 0x7FFF_93F3;
pub const SR_RESET_VALUE: u32 = 0x7000_00F0;
pub const RESET_PC: u32 = 0xA000_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DelaySlotState {
    None,
    Pending {
        target_pc: u32,
        branch_pc: u32,
        restore_sr: Option<u32>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerMode {
    Running,
    Sleep,
    Standby,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DspState {
    pub dsr: u32,
    pub a0: u32,
    pub a0g: u8,
    pub a1: u32,
    pub a1g: u8,
    pub m0: u32,
    pub m1: u32,
    pub x0: u32,
    pub x1: u32,
    pub y0: u32,
    pub y1: u32,
    pub rs: u32,
    pub re: u32,
    pub mod_reg: u32,
}

pub struct Sh7305Cpu {
    pub r: [u32; 16],
    pub r_bank: [u32; 8],
    pub pc: u32,
    sr: u32,
    pub gbr: u32,
    pub vbr: u32,
    pub ssr: u32,
    pub spc: u32,
    pub mach: u32,
    pub macl: u32,
    pub pr: u32,
    pub sgr: u32,
    pub dbr: u32,
    pub delay_slot: DelaySlotState,
    pub power_mode: PowerMode,
    pub dsp: DspState,
    pub ll_bit: bool,
    pub total_cycles: u64,
    pub instructions_executed: u64,
}

pub trait CpuBus {
    fn fetch16(&mut self, vaddr: u32, privileged: bool) -> Result<u16, CpuException>;
    fn read8(&mut self, vaddr: u32, privileged: bool) -> Result<u8, CpuException>;
    fn read16(&mut self, vaddr: u32, privileged: bool) -> Result<u16, CpuException>;
    fn read32(&mut self, vaddr: u32, privileged: bool) -> Result<u32, CpuException>;
    fn write8(&mut self, vaddr: u32, val: u8, privileged: bool) -> Result<(), CpuException>;
    fn write16(&mut self, vaddr: u32, val: u16, privileged: bool) -> Result<(), CpuException>;
    fn write32(&mut self, vaddr: u32, val: u32, privileged: bool) -> Result<(), CpuException>;
    fn ldtlb(&mut self);
    fn pref(&mut self, vaddr: u32, privileged: bool) -> Result<(), CpuException>;
    fn synco(&mut self);
    fn record_exception(&mut self, exc: CpuException);
    fn record_interrupt(&mut self, intevt: u32);
}

impl Sh7305Cpu {
    pub fn new() -> Self {
        let mut cpu = Self {
            r: [0; 16],
            r_bank: [0; 8],
            pc: RESET_PC,
            sr: SR_RESET_VALUE,
            gbr: 0,
            vbr: 0,
            ssr: 0,
            spc: 0,
            mach: 0,
            macl: 0,
            pr: 0,
            sgr: 0,
            dbr: 0,
            delay_slot: DelaySlotState::None,
            power_mode: PowerMode::Running,
            dsp: DspState::default(),
            ll_bit: false,
            total_cycles: 0,
            instructions_executed: 0,
        };
        cpu.reset();
        cpu
    }

    pub fn reset(&mut self) {
        self.r = [0; 16];
        self.r_bank = [0; 8];
        self.pc = RESET_PC;
        self.sr = SR_RESET_VALUE;
        self.gbr = 0;
        self.vbr = 0;
        self.ssr = 0;
        self.spc = 0;
        self.mach = 0;
        self.macl = 0;
        self.pr = 0;
        self.sgr = 0;
        self.dbr = 0;
        self.delay_slot = DelaySlotState::None;
        self.power_mode = PowerMode::Running;
        self.dsp = DspState::default();
        self.ll_bit = false;
        self.total_cycles = 0;
        self.instructions_executed = 0;
    }

    pub fn sr(&self) -> u32 {
        self.sr
    }

    pub fn set_sr(&mut self, new_sr: u32) {
        let old_rb = (self.sr & SR_RB) != 0;
        let masked = new_sr & SR_WRITABLE_MASK;
        let new_rb = (masked & SR_RB) != 0;

        self.sr = masked;

        if old_rb != new_rb {
            for i in 0..8 {
                core::mem::swap(&mut self.r[i], &mut self.r_bank[i]);
            }
        }
    }

    pub fn set_sr_raw(&mut self, value: u32) {
        self.sr = value & SR_WRITABLE_MASK;
    }

    pub fn is_privileged(&self) -> bool {
        (self.sr & SR_MD) != 0
    }

    pub fn is_blocked(&self) -> bool {
        (self.sr & SR_BL) != 0
    }

    pub fn imask(&self) -> u8 {
        ((self.sr & SR_IMASK_MASK) >> SR_IMASK_SHIFT) as u8
    }

    pub fn t_bit(&self) -> bool {
        (self.sr & SR_T) != 0
    }

    pub fn set_t(&mut self, val: bool) {
        if val {
            self.sr |= SR_T;
        } else {
            self.sr &= !SR_T;
        }
    }

    pub fn s_bit(&self) -> bool {
        (self.sr & SR_S) != 0
    }

    pub fn set_s(&mut self, val: bool) {
        if val {
            self.sr |= SR_S;
        } else {
            self.sr &= !SR_S;
        }
    }

    pub fn q_bit(&self) -> bool {
        (self.sr & SR_Q) != 0
    }

    pub fn set_q(&mut self, val: bool) {
        if val {
            self.sr |= SR_Q;
        } else {
            self.sr &= !SR_Q;
        }
    }

    pub fn m_bit(&self) -> bool {
        (self.sr & SR_M) != 0
    }

    pub fn set_m(&mut self, val: bool) {
        if val {
            self.sr |= SR_M;
        } else {
            self.sr &= !SR_M;
        }
    }

    pub fn dsp_enabled(&self) -> bool {
        (self.sr & SR_DSP) != 0
    }

    pub fn repeat_count(&self) -> u16 {
        ((self.sr & SR_RC_MASK) >> SR_RC_SHIFT) as u16
    }

    pub fn set_repeat_count(&mut self, count: u16) {
        self.sr = (self.sr & !SR_RC_MASK) | (((count as u32) & 0x0FFF) << SR_RC_SHIFT);
    }

    pub fn take_exception<B: CpuBus>(&mut self, bus: &mut B, exc: CpuException, resume_pc: u32) {
        self.sgr = self.r[15];
        self.ssr = self.sr;
        self.spc = match self.delay_slot {
            DelaySlotState::Pending { branch_pc, .. } => branch_pc,
            DelaySlotState::None => resume_pc,
        };

        self.delay_slot = DelaySlotState::None;
        self.ll_bit = false;
        self.power_mode = PowerMode::Running;

        bus.record_exception(exc);

        self.set_sr(self.sr | SR_MD | SR_RB | SR_BL);
        self.pc = self.vbr.wrapping_add(exc.vector_offset);
    }

    pub fn take_interrupt<B: CpuBus>(&mut self, bus: &mut B, intevt: u32) {
        self.sgr = self.r[15];
        self.ssr = self.sr;
        self.spc = self.pc;

        self.delay_slot = DelaySlotState::None;
        self.ll_bit = false;
        self.power_mode = PowerMode::Running;

        bus.record_interrupt(intevt);

        self.set_sr(self.sr | SR_MD | SR_RB | SR_BL);
        self.pc = self.vbr.wrapping_add(0x600);
    }

    pub fn step<B: CpuBus>(&mut self, bus: &mut B) -> u64 {
        if self.power_mode != PowerMode::Running {
            self.total_cycles += 1;
            return 1;
        }

        if (self.pc & 1) != 0 {
            let exc = CpuException::addr_error(false, self.pc);
            self.take_exception(bus, exc, self.pc);
            self.total_cycles += 1;
            return 1;
        }

        let cur_pc = self.pc;
        let active_delay_slot = self.delay_slot;
        let in_delay_slot = !matches!(active_delay_slot, DelaySlotState::None);

        let opcode = match bus.fetch16(cur_pc, self.is_privileged()) {
            Ok(op) => op,
            Err(exc) => {
                self.take_exception(bus, exc, cur_pc);
                self.total_cycles += 1;
                return 1;
            }
        };

        match decode::execute_opcode(self, bus, opcode, cur_pc, in_delay_slot) {
            Ok(next_pc) => {
                self.instructions_executed += 1;
                self.total_cycles += 1;

                match active_delay_slot {
                    DelaySlotState::Pending {
                        target_pc,
                        restore_sr,
                        ..
                    } => {
                        self.delay_slot = DelaySlotState::None;
                        self.pc = target_pc;
                        if let Some(sr) = restore_sr {
                            self.set_sr(sr);
                        }
                    }
                    DelaySlotState::None => {
                        let is_dsp32 = (opcode & 0xF800) == 0xF800;
                        let expected_seq = cur_pc.wrapping_add(if is_dsp32 { 4 } else { 2 });
                        let at_repeat_end = cur_pc == self.dsp.re
                            || (is_dsp32 && cur_pc.wrapping_add(2) == self.dsp.re);

                        if next_pc == expected_seq
                            && matches!(self.delay_slot, DelaySlotState::None)
                            && self.repeat_count() > 0
                            && at_repeat_end
                        {
                            let rc = self.repeat_count();
                            self.set_repeat_count(rc - 1);
                            if rc > 1 {
                                self.pc = self.dsp.rs;
                            } else {
                                self.pc = next_pc;
                            }
                        } else {
                            self.pc = next_pc;
                        }
                    }
                }

                1
            }
            Err(exc) => {
                let resume_pc = if exc.expevt == CpuException::TRAPA {
                    cur_pc.wrapping_add(2)
                } else {
                    cur_pc
                };
                self.take_exception(bus, exc, resume_pc);
                self.total_cycles += 1;
                1
            }
        }
    }
}

impl Default for Sh7305Cpu {
    fn default() -> Self {
        Self::new()
    }
}
