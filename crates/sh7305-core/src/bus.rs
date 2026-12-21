use std::collections::BTreeMap;

use crate::cpu::CpuBus;
use crate::error::CpuException;
use crate::flash::{MachineProfile, NorFlash, RomImage};
use crate::mmu::{AccessKind, Mmu};
use crate::peripherals::adc::Adc;
use crate::peripherals::cpg::CpgPower;
use crate::peripherals::dmac::Dmac;
use crate::peripherals::gpio_stubs::GpioAndStubs;
use crate::peripherals::intc::{Intc, IrqSource};
use crate::peripherals::keysc::Keysc;
use crate::peripherals::lcd_r61524::R61524Lcd;
use crate::peripherals::rtc::{HostWallClock, Rtc};
use crate::peripherals::tmu::{Etmu, Tmu};

const MAX_UNMAPPED_ENTRIES: usize = 256;

#[derive(Debug, Clone, Default)]
pub struct DiagnosticCounters {
    pub unmapped_reads: BTreeMap<u32, u64>,
    pub unmapped_writes: BTreeMap<u32, u64>,
    pub exceptions_taken: u64,
    pub interrupts_taken: u64,
    pub sleep_fast_forward_cycles: u64,
    pub dma_transfers: u64,
}

impl DiagnosticCounters {
    fn record_read(&mut self, addr: u32) {
        if let Some(cnt) = self.unmapped_reads.get_mut(&addr) {
            *cnt = cnt.saturating_add(1);
        } else if self.unmapped_reads.len() < MAX_UNMAPPED_ENTRIES {
            self.unmapped_reads.insert(addr, 1);
        }
    }

    fn record_write(&mut self, addr: u32) {
        if let Some(cnt) = self.unmapped_writes.get_mut(&addr) {
            *cnt = cnt.saturating_add(1);
        } else if self.unmapped_writes.len() < MAX_UNMAPPED_ENTRIES {
            self.unmapped_writes.insert(addr, 1);
        }
    }
}

pub struct MemoryBus {
    pub profile: MachineProfile,
    pub flash: NorFlash,
    pub ram: Vec<u8>,
    pub ilram: Box<[u8; 4_096]>,
    pub xram: Box<[u8; 8_192]>,
    pub yram: Box<[u8; 8_192]>,
    pub rsram: Box<[u8; 16_384]>,
    pub lcd: R61524Lcd,
    pub keysc: Keysc,
    pub intc: Intc,
    pub tmu: Tmu,
    pub etmu: Etmu,
    pub rtc: Rtc,
    pub cpg: CpgPower,
    pub adc: Adc,
    pub dmac: Dmac,
    pub gpio: GpioAndStubs,
    pub trace: DiagnosticCounters,
}

impl MemoryBus {
    pub fn new(rom: RomImage, clock: HostWallClock) -> Self {
        let profile = rom.profile();
        let ram = vec![0u8; profile.ram_size()];
        let gpio = GpioAndStubs::new();
        let mut lcd = R61524Lcd::new();
        lcd.set_rs_is_data(gpio.lcd_rs_is_data());

        Self {
            profile,
            flash: NorFlash::new(rom),
            ram,
            ilram: Box::new([0u8; 4_096]),
            xram: Box::new([0u8; 8_192]),
            yram: Box::new([0u8; 8_192]),
            rsram: Box::new([0u8; 16_384]),
            lcd,
            keysc: Keysc::new(),
            intc: Intc::new(),
            tmu: Tmu::new(),
            etmu: Etmu::new(),
            rtc: Rtc::new(clock),
            cpg: CpgPower::new(),
            adc: Adc::new(),
            dmac: Dmac::new(),
            gpio,
            trace: DiagnosticCounters::default(),
        }
    }

    pub fn reset(&mut self) {
        self.flash.reset_fsm();
        self.ram.fill(0);
        self.ilram.fill(0);
        self.xram.fill(0);
        self.yram.fill(0);
        self.rsram.fill(0);
        self.lcd.reset();
        self.keysc.reset();
        self.intc.reset();
        self.tmu.reset();
        self.etmu.reset();
        self.cpg.reset();
        self.adc.reset();
        self.dmac.reset();
        self.gpio.reset();
        self.lcd.set_rs_is_data(self.gpio.lcd_rs_is_data());
        self.trace = DiagnosticCounters::default();
    }

    fn read_slice_be(slice: &[u8], off: usize, size: usize) -> u32 {
        match size {
            1 => slice.get(off).copied().unwrap_or(0) as u32,
            2 => {
                if off + 1 < slice.len() {
                    u16::from_be_bytes([slice[off], slice[off + 1]]) as u32
                } else {
                    0
                }
            }
            4 => {
                if off + 3 < slice.len() {
                    u32::from_be_bytes([slice[off], slice[off + 1], slice[off + 2], slice[off + 3]])
                } else {
                    0
                }
            }
            _ => 0,
        }
    }

    fn write_slice_be(slice: &mut [u8], off: usize, val: u32, size: usize) {
        match size {
            1 => {
                if let Some(b) = slice.get_mut(off) {
                    *b = val as u8;
                }
            }
            2 => {
                if off + 1 < slice.len() {
                    let b = (val as u16).to_be_bytes();
                    slice[off] = b[0];
                    slice[off + 1] = b[1];
                }
            }
            4 => {
                if off + 3 < slice.len() {
                    let b = val.to_be_bytes();
                    slice[off..off + 4].copy_from_slice(&b);
                }
            }
            _ => {}
        }
    }

    pub fn read_phys(&mut self, addr: u32, size: usize) -> u32 {
        // CS0: NOR Flash (0x0000_0000..=0x01FF_FFFF)
        if addr <= 0x01FF_FFFF {
            return match size {
                1 => self.flash.read8(addr) as u32,
                2 => self.flash.read16(addr) as u32,
                4 => self.flash.read32(addr),
                _ => 0,
            };
        }

        // Main RAM (CS3 0x0C00_0000 for FxCg50/SelfTest, CS2 0x0800_0000 for FxCg20)
        let ram_base = self.profile.ram_phys_base();
        let ram_len = self.ram.len() as u32;
        if addr >= ram_base && addr < ram_base.wrapping_add(ram_len) {
            return Self::read_slice_be(&self.ram, (addr - ram_base) as usize, size);
        }

        // CS5A: R61524 LCD Controller (0x1400_0000..=0x1400_FFFF)
        if (0x1400_0000..=0x1400_FFFF).contains(&addr) {
            return match size {
                4 => {
                    let hi = self.lcd.read_bus() as u32;
                    let lo = self.lcd.read_bus() as u32;
                    (hi << 16) | lo
                }
                _ => self.lcd.read_bus() as u32,
            };
        }

        // On-chip P2 peripherals (0x04xx_xxxx)
        if (0x0405_0100..=0x0405_01FF).contains(&addr) {
            return self.gpio.read_pfc(addr, size);
        }
        if (0x0408_0000..=0x0408_00FF).contains(&addr)
            || (0x0414_0000..=0x0414_00FF).contains(&addr)
            || (0x0470_0000..=0x0470_0003).contains(&addr)
        {
            return self.intc.read(addr, size);
        }
        if (0x0413_FEC0..=0x0413_FEDF).contains(&addr) {
            return self.rtc.read(addr, size);
        }
        if (0x0415_0000..=0x0415_007F).contains(&addr) {
            return self.cpg.read(addr, size);
        }
        if (0x0449_0000..=0x0449_003F).contains(&addr) {
            return self.tmu.read(addr, size);
        }
        if (0x044B_0000..=0x044B_001F).contains(&addr) {
            return self.keysc.read(addr, size);
        }
        if (0x044D_0030..=0x044D_00EF).contains(&addr) {
            return self.etmu.read(addr, size);
        }
        if (0x0452_0000..=0x0452_001F).contains(&addr) {
            return self.gpio.read_wdt(addr, size);
        }
        if (0x0461_0080..=0x0461_008F).contains(&addr) {
            return self.adc.read(addr, size);
        }
        if (0x04D8_0000..=0x04D8_007F).contains(&addr) {
            return self.gpio.read_usb(addr, size);
        }

        // P4 on-chip SRAMs & peripherals
        if (0xE500_7000..=0xE500_8FFF).contains(&addr) {
            return Self::read_slice_be(&self.xram[..], (addr - 0xE500_7000) as usize, size);
        }
        if (0xE500_E000..=0xE500_FFFF).contains(&addr) {
            return Self::read_slice_be(&self.xram[..], (addr - 0xE500_E000) as usize, size);
        }
        if (0xE501_7000..=0xE501_8FFF).contains(&addr) {
            return Self::read_slice_be(&self.yram[..], (addr - 0xE501_7000) as usize, size);
        }
        if (0xE501_E000..=0xE501_FFFF).contains(&addr) {
            return Self::read_slice_be(&self.yram[..], (addr - 0xE501_E000) as usize, size);
        }
        if (0xE520_0000..=0xE520_0FFF).contains(&addr) {
            return Self::read_slice_be(&self.ilram[..], (addr - 0xE520_0000) as usize, size);
        }
        if (0xFD80_0000..=0xFD80_3FFF).contains(&addr) {
            return Self::read_slice_be(&self.rsram[..], (addr - 0xFD80_0000) as usize, size);
        }
        if (0xFE00_8000..=0xFE00_80FF).contains(&addr)
            || (0xFE00_9000..=0xFE00_900F).contains(&addr)
        {
            return self.dmac.read(addr, size);
        }
        if (0xFEC1_0000..=0xFEC1_00FF).contains(&addr) {
            return self.gpio.read_bsc(addr, size);
        }

        self.trace.record_read(addr);
        self.gpio.read_aux(addr, size)
    }

    pub fn write_phys(&mut self, addr: u32, val: u32, size: usize) {
        if addr <= 0x01FF_FFFF {
            match size {
                1 => self.flash.write8(addr, val),
                2 => self.flash.write16(addr, val),
                4 => self.flash.write32(addr, val),
                _ => {}
            }
            return;
        }

        let ram_base = self.profile.ram_phys_base();
        let ram_len = self.ram.len() as u32;
        if addr >= ram_base && addr < ram_base.wrapping_add(ram_len) {
            Self::write_slice_be(&mut self.ram, (addr - ram_base) as usize, val, size);
            return;
        }

        if (0x1400_0000..=0x1400_FFFF).contains(&addr) {
            match size {
                1 => self.lcd.write_bus(val as u16, true),
                2 => self.lcd.write_bus(val as u16, false),
                4 => {
                    self.lcd.write_bus((val >> 16) as u16, false);
                    self.lcd.write_bus((val & 0xFFFF) as u16, false);
                }
                _ => {}
            }
            return;
        }

        if (0x0405_0100..=0x0405_01FF).contains(&addr) {
            if self.gpio.write_pfc(addr, val, size) {
                self.lcd.set_rs_is_data(self.gpio.lcd_rs_is_data());
            }
            return;
        }
        if (0x0408_0000..=0x0408_00FF).contains(&addr)
            || (0x0414_0000..=0x0414_00FF).contains(&addr)
            || (0x0470_0000..=0x0470_0003).contains(&addr)
        {
            self.intc.write(addr, val, size);
            return;
        }
        if (0x0413_FEC0..=0x0413_FEDF).contains(&addr) {
            self.rtc.write(addr, val, size);
            return;
        }
        if (0x0415_0000..=0x0415_007F).contains(&addr) {
            self.cpg.write(addr, val, size);
            return;
        }
        if (0x0449_0000..=0x0449_003F).contains(&addr) {
            self.tmu.write(addr, val, size);
            for i in 0..3 {
                let irq = (self.tmu.ch[i].tcr & (1 << 8)) != 0
                    && (self.tmu.ch[i].tcr & (1 << 5)) != 0;
                let src = match i {
                    0 => IrqSource::Tmu0,
                    1 => IrqSource::Tmu1,
                    _ => IrqSource::Tmu2,
                };
                self.intc.set_pending(src, irq);
            }
            return;
        }
        if (0x044B_0000..=0x044B_001F).contains(&addr) {
            self.keysc.write(addr, val, size);
            self.intc
                .set_pending(IrqSource::Keysc, self.keysc.irq_asserted());
            return;
        }
        if (0x044D_0030..=0x044D_00EF).contains(&addr) {
            self.etmu.write(addr, val, size);
            for i in 0..6 {
                let irq = (self.etmu.ch[i].tcr & 1) != 0 && (self.etmu.ch[i].tcr & 2) != 0;
                let src = match i {
                    0 => IrqSource::Etmu0,
                    1 => IrqSource::Etmu1,
                    2 => IrqSource::Etmu2,
                    3 => IrqSource::Etmu3,
                    4 => IrqSource::Etmu4,
                    _ => IrqSource::Etmu5,
                };
                self.intc.set_pending(src, irq);
            }
            return;
        }
        if (0x0452_0000..=0x0452_001F).contains(&addr) {
            self.gpio.write_wdt(addr, val, size);
            return;
        }
        if (0x0461_0080..=0x0461_008F).contains(&addr) {
            self.adc.write(addr, val, size);
            self.intc
                .set_pending(IrqSource::Adc, self.adc.irq_asserted());
            return;
        }
        if (0x04D8_0000..=0x04D8_007F).contains(&addr) {
            self.gpio.write_usb(addr, val, size);
            return;
        }

        if (0xE500_7000..=0xE500_8FFF).contains(&addr) {
            Self::write_slice_be(&mut self.xram[..], (addr - 0xE500_7000) as usize, val, size);
            return;
        }
        if (0xE500_E000..=0xE500_FFFF).contains(&addr) {
            Self::write_slice_be(&mut self.xram[..], (addr - 0xE500_E000) as usize, val, size);
            return;
        }
        if (0xE501_7000..=0xE501_8FFF).contains(&addr) {
            Self::write_slice_be(&mut self.yram[..], (addr - 0xE501_7000) as usize, val, size);
            return;
        }
        if (0xE501_E000..=0xE501_FFFF).contains(&addr) {
            Self::write_slice_be(&mut self.yram[..], (addr - 0xE501_E000) as usize, val, size);
            return;
        }
        if (0xE520_0000..=0xE520_0FFF).contains(&addr) {
            Self::write_slice_be(&mut self.ilram[..], (addr - 0xE520_0000) as usize, val, size);
            return;
        }
        if (0xFD80_0000..=0xFD80_3FFF).contains(&addr) {
            Self::write_slice_be(&mut self.rsram[..], (addr - 0xFD80_0000) as usize, val, size);
            return;
        }
        if (0xFE00_8000..=0xFE00_80FF).contains(&addr)
            || (0xFE00_9000..=0xFE00_900F).contains(&addr)
        {
            let runnable = self.dmac.write(addr, val, size);
            if runnable {
                self.run_pending_dma();
            } else {
                self.sync_dma_irqs();
            }
            return;
        }
        if (0xFEC1_0000..=0xFEC1_00FF).contains(&addr) {
            self.gpio.write_bsc(addr, val, size);
            return;
        }

        self.trace.record_write(addr);
        self.gpio.write_aux(addr, val, size);
    }

    pub fn run_pending_dma(&mut self) {
        if (self.dmac.dmaor & 1) == 0 {
            return;
        }
        for ch_idx in 0..6 {
            let chcr = self.dmac.ch[ch_idx].chcr;
            let de = (chcr & 1) != 0;
            let te = (chcr & 2) != 0;
            if !de || te {
                continue;
            }
            let raw_tcr = self.dmac.ch[ch_idx].tcr & 0x00FF_FFFF;
            let count = if raw_tcr == 0 { 0x0100_0000 } else { raw_tcr }.min(0x0020_0000);
            let unit = Dmac::unit_bytes(chcr);
            let sm = (chcr >> 12) & 3;
            let dm = (chcr >> 14) & 3;
            let s_step = Dmac::step_delta(sm, unit);
            let d_step = Dmac::step_delta(dm, unit);

            let mut sar = self.dmac.ch[ch_idx].sar;
            let mut dar = self.dmac.ch[ch_idx].dar;

            for _ in 0..count {
                let s_phys = sar & 0x1FFF_FFFF;
                let d_phys = dar & 0x1FFF_FFFF;
                match unit {
                    1 => {
                        let v = self.read_phys(s_phys, 1);
                        self.write_phys(d_phys, v, 1);
                    }
                    2 => {
                        let v = self.read_phys(s_phys, 2);
                        self.write_phys(d_phys, v, 2);
                    }
                    4 => {
                        let v = self.read_phys(s_phys, 4);
                        self.write_phys(d_phys, v, 4);
                    }
                    16 | 32 => {
                        let is_lcd_dst = (0x1400_0000..=0x1400_FFFF).contains(&d_phys);
                        let mut off = 0u32;
                        while off < unit {
                            let v = self.read_phys(s_phys.wrapping_add(off), 2);
                            let dst = if is_lcd_dst {
                                d_phys
                            } else {
                                d_phys.wrapping_add(off)
                            };
                            self.write_phys(dst, v, 2);
                            off += 2;
                        }
                    }
                    _ => {
                        let v = self.read_phys(s_phys, 2);
                        self.write_phys(d_phys, v, 2);
                    }
                }
                sar = sar.wrapping_add(s_step as u32);
                dar = dar.wrapping_add(d_step as u32);
            }

            self.dmac.ch[ch_idx].sar = sar;
            self.dmac.ch[ch_idx].dar = dar;
            self.dmac.ch[ch_idx].tcr = 0;
            self.dmac.ch[ch_idx].chcr |= 2; // TE
            self.dmac.transfers_completed = self.dmac.transfers_completed.saturating_add(1);
            self.trace.dma_transfers = self.trace.dma_transfers.saturating_add(1);
        }
        self.sync_dma_irqs();
    }

    fn sync_dma_irqs(&mut self) {
        let irqs = self.dmac.channel_irqs();
        const DMA_SRCS: [IrqSource; 6] = [
            IrqSource::Dmac0,
            IrqSource::Dmac1,
            IrqSource::Dmac2,
            IrqSource::Dmac3,
            IrqSource::Dmac4,
            IrqSource::Dmac5,
        ];
        for (i, &src) in DMA_SRCS.iter().enumerate() {
            self.intc.set_pending(src, irqs[i]);
        }
    }

    pub fn advance_peripherals(&mut self, cycles: u64) {
        let cpu_hz = self.cpg.cpu_hz;
        let pphi_hz = self.cpg.pphi_hz;

        let tmu_irqs = self.tmu.advance(cycles, cpu_hz, pphi_hz);
        self.intc.set_pending(IrqSource::Tmu0, tmu_irqs[0]);
        self.intc.set_pending(IrqSource::Tmu1, tmu_irqs[1]);
        self.intc.set_pending(IrqSource::Tmu2, tmu_irqs[2]);

        let etmu_irqs = self.etmu.advance(cycles, cpu_hz);
        const ETMU_SRCS: [IrqSource; 6] = [
            IrqSource::Etmu0,
            IrqSource::Etmu1,
            IrqSource::Etmu2,
            IrqSource::Etmu3,
            IrqSource::Etmu4,
            IrqSource::Etmu5,
        ];
        for (i, &src) in ETMU_SRCS.iter().enumerate() {
            self.intc.set_pending(src, etmu_irqs[i]);
        }

        let (rtc_alarm, rtc_periodic, rtc_carry) = self.rtc.advance(cycles, cpu_hz);
        self.intc.set_pending(IrqSource::RtcAlarm, rtc_alarm);
        self.intc.set_pending(IrqSource::RtcPeriodic, rtc_periodic);
        self.intc.set_pending(IrqSource::RtcCarry, rtc_carry);

        self.intc
            .set_pending(IrqSource::Keysc, self.keysc.irq_asserted());
        self.intc
            .set_pending(IrqSource::Adc, self.adc.irq_asserted());
        self.sync_dma_irqs();
    }

    pub fn cycles_until_next_timer_event(&self) -> u64 {
        let cpu_hz = self.cpg.cpu_hz;
        let pphi_hz = self.cpg.pphi_hz;
        let mut best = u64::MAX;

        if let Some(c) = self.tmu.cycles_until_next_irq(cpu_hz, pphi_hz) {
            best = best.min(c);
        }
        if let Some(c) = self.etmu.cycles_until_next_irq(cpu_hz) {
            best = best.min(c);
        }
        if let Some(c) = self.rtc.cycles_until_next_irq(cpu_hz) {
            best = best.min(c);
        }
        best
    }
}

pub struct BusView<'a> {
    pub mmu: &'a mut Mmu,
    pub bus: &'a mut MemoryBus,
}

impl<'a> BusView<'a> {
    fn read_common(&mut self, vaddr: u32, size: usize, kind: AccessKind, priv_mode: bool) -> Result<u32, CpuException> {
        if (size == 2 && (vaddr & 1) != 0) || (size == 4 && (vaddr & 3) != 0) {
            return Err(CpuException::addr_error(false, vaddr));
        }
        let paddr = self.mmu.translate(vaddr, kind, priv_mode, self.bus.flash.cfi_epoch)?;

        if paddr >= 0xE000_0000 {
            if paddr < 0xE400_0000 {
                return Ok(self.mmu.read_sq(paddr, size));
            }
            if (0xF200_0000..0xF800_0000).contains(&paddr) {
                return Ok(self.mmu.read_tlb_array32(paddr));
            }
            if (0xFF00_0000..=0xFF00_007F).contains(&paddr) {
                return Ok(self.mmu.read_ccn32(paddr));
            }
        }
        Ok(self.bus.read_phys(paddr, size))
    }

    fn write_common(&mut self, vaddr: u32, val: u32, size: usize, priv_mode: bool) -> Result<(), CpuException> {
        if (size == 2 && (vaddr & 1) != 0) || (size == 4 && (vaddr & 3) != 0) {
            return Err(CpuException::addr_error(true, vaddr));
        }
        let paddr = self
            .mmu
            .translate(vaddr, AccessKind::Write, priv_mode, self.bus.flash.cfi_epoch)?;

        if paddr >= 0xE000_0000 {
            if paddr < 0xE400_0000 {
                self.mmu.write_sq(paddr, val, size);
                return Ok(());
            }
            if (0xF200_0000..0xF800_0000).contains(&paddr) {
                self.mmu.write_tlb_array32(paddr, val);
                return Ok(());
            }
            if (0xFF00_0000..=0xFF00_007F).contains(&paddr) {
                self.mmu.write_ccn32(paddr, val);
                return Ok(());
            }
        }
        self.bus.write_phys(paddr, val, size);
        Ok(())
    }
}

impl<'a> CpuBus for BusView<'a> {
    fn fetch16(&mut self, vaddr: u32, privileged: bool) -> Result<u16, CpuException> {
        Ok(self.read_common(vaddr, 2, AccessKind::Fetch, privileged)? as u16)
    }

    fn read8(&mut self, vaddr: u32, privileged: bool) -> Result<u8, CpuException> {
        Ok(self.read_common(vaddr, 1, AccessKind::Read, privileged)? as u8)
    }

    fn read16(&mut self, vaddr: u32, privileged: bool) -> Result<u16, CpuException> {
        Ok(self.read_common(vaddr, 2, AccessKind::Read, privileged)? as u16)
    }

    fn read32(&mut self, vaddr: u32, privileged: bool) -> Result<u32, CpuException> {
        self.read_common(vaddr, 4, AccessKind::Read, privileged)
    }

    fn write8(&mut self, vaddr: u32, val: u8, privileged: bool) -> Result<(), CpuException> {
        self.write_common(vaddr, val as u32, 1, privileged)
    }

    fn write16(&mut self, vaddr: u32, val: u16, privileged: bool) -> Result<(), CpuException> {
        self.write_common(vaddr, val as u32, 2, privileged)
    }

    fn write32(&mut self, vaddr: u32, val: u32, privileged: bool) -> Result<(), CpuException> {
        self.write_common(vaddr, val, 4, privileged)
    }

    fn ldtlb(&mut self) {
        self.mmu.ldtlb();
    }

    fn pref(&mut self, vaddr: u32, privileged: bool) -> Result<(), CpuException> {
        if (0xE000_0000..0xE400_0000).contains(&vaddr) {
            let sqmd = (self.mmu.ccn.mmucr >> 9) & 1;
            if !privileged && sqmd != 0 {
                return Err(CpuException::addr_error(true, vaddr));
            }
            let (sq_idx, phys_dst) = self.mmu.sq_flush_target(vaddr);
            let sq_copy = self.mmu.store_queues[sq_idx];
            for i in 0..8u32 {
                let off = (i * 4) as usize;
                let word = u32::from_be_bytes([
                    sq_copy[off],
                    sq_copy[off + 1],
                    sq_copy[off + 2],
                    sq_copy[off + 3],
                ]);
                self.bus.write_phys(phys_dst.wrapping_add(i * 4), word, 4);
            }
        }
        Ok(())
    }

    fn synco(&mut self) {}

    fn record_exception(&mut self, exc: CpuException) {
        self.mmu.ccn.expevt = exc.expevt;
        if let Some(tra) = exc.tra {
            self.mmu.ccn.tra = tra;
        }
        if let Some(va) = exc.fault_vaddr {
            self.mmu.ccn.tea = va;
            self.mmu.ccn.pteh = (va & !0x3FF) | (self.mmu.ccn.pteh & 0xFF);
        }
        self.bus.trace.exceptions_taken = self.bus.trace.exceptions_taken.saturating_add(1);
    }

    fn record_interrupt(&mut self, intevt: u32) {
        self.mmu.ccn.intevt = intevt;
        self.bus.trace.interrupts_taken = self.bus.trace.interrupts_taken.saturating_add(1);
    }
}
