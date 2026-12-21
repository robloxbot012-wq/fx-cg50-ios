use std::collections::BTreeMap;

use crate::cpu::{DelaySlotState, DspState, PowerMode, Sh7305Cpu};
use crate::error::SaveStateError;
use crate::flash::{MachineProfile, FLASH_SECTOR_SIZE};
use crate::machine::Machine;
use crate::mmu::{Mmu, PageSize, TlbEntry};
use crate::peripherals::lcd_r61524::{GRAM_HEIGHT, GRAM_WIDTH};

pub const SAVESTATE_MAGIC: [u8; 8] = *b"CG50ST\x00\x01";
pub const SAVESTATE_VERSION: u32 = 1;
pub const MAX_UNCOMPRESSED_LEN: u32 = 42 * 1024 * 1024;
const HEADER_LEN: usize = 64;

struct BinWriter {
    buf: Vec<u8>,
}

impl BinWriter {
    fn new(cap: usize) -> Self {
        Self {
            buf: Vec::with_capacity(cap),
        }
    }
    fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }
    fn bool(&mut self, v: bool) {
        self.buf.push(u8::from(v));
    }
    fn u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    fn bytes(&mut self, slice: &[u8]) {
        self.buf.extend_from_slice(slice);
    }
}

struct BinReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> BinReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], SaveStateError> {
        let end = self
            .pos
            .checked_add(n)
            .ok_or(SaveStateError::Truncated)?;
        if end > self.data.len() {
            return Err(SaveStateError::Truncated);
        }
        let s = &self.data[self.pos..end];
        self.pos = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, SaveStateError> {
        Ok(self.take(1)?[0])
    }
    fn bool(&mut self) -> Result<bool, SaveStateError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(SaveStateError::InvalidField("bool")),
        }
    }
    fn u16(&mut self) -> Result<u16, SaveStateError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Result<u32, SaveStateError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn u64(&mut self) -> Result<u64, SaveStateError> {
        let b = self.take(8)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }
}

fn write_tlb_entry(w: &mut BinWriter, e: &TlbEntry) {
    w.u32(e.vpn);
    w.u32(e.ppn);
    w.u8(e.asid);
    w.bool(e.valid);
    w.bool(e.shared);
    w.bool(e.dirty);
    w.bool(e.cacheable);
    w.bool(e.write_through);
    w.u8(e.protection);
    w.u8(e.page_size as u8);
}

fn read_tlb_entry(r: &mut BinReader<'_>) -> Result<TlbEntry, SaveStateError> {
    let vpn = r.u32()?;
    let ppn = r.u32()?;
    let asid = r.u8()?;
    let valid = r.bool()?;
    let shared = r.bool()?;
    let dirty = r.bool()?;
    let cacheable = r.bool()?;
    let write_through = r.bool()?;
    let protection = r.u8()?;
    let page_size = match r.u8()? {
        0 => PageSize::K1,
        1 => PageSize::K4,
        2 => PageSize::K64,
        3 => PageSize::M1,
        _ => return Err(SaveStateError::InvalidField("page_size")),
    };
    Ok(TlbEntry {
        vpn,
        ppn,
        asid,
        valid,
        shared,
        dirty,
        cacheable,
        write_through,
        protection,
        page_size,
    })
}

pub fn save_machine(machine: &Machine) -> Vec<u8> {
    let mut w = BinWriter::new(machine.bus.ram.len() + 262_144);

    // 1. CPU
    let cpu = &machine.cpu;
    for &reg in &cpu.r {
        w.u32(reg);
    }
    for &reg in &cpu.r_bank {
        w.u32(reg);
    }
    w.u32(cpu.pc);
    w.u32(cpu.sr());
    w.u32(cpu.gbr);
    w.u32(cpu.vbr);
    w.u32(cpu.ssr);
    w.u32(cpu.spc);
    w.u32(cpu.mach);
    w.u32(cpu.macl);
    w.u32(cpu.pr);
    w.u32(cpu.sgr);
    w.u32(cpu.dbr);
    match cpu.delay_slot {
        DelaySlotState::None => w.u8(0),
        DelaySlotState::Pending {
            target_pc,
            branch_pc,
            restore_sr,
        } => {
            w.u8(1);
            w.u32(target_pc);
            w.u32(branch_pc);
            match restore_sr {
                None => w.u8(0),
                Some(sr) => {
                    w.u8(1);
                    w.u32(sr);
                }
            }
        }
    }
    w.u8(match cpu.power_mode {
        PowerMode::Running => 0,
        PowerMode::Sleep => 1,
        PowerMode::Standby => 2,
    });
    w.u32(cpu.dsp.dsr);
    w.u32(cpu.dsp.a0);
    w.u8(cpu.dsp.a0g);
    w.u32(cpu.dsp.a1);
    w.u8(cpu.dsp.a1g);
    w.u32(cpu.dsp.m0);
    w.u32(cpu.dsp.m1);
    w.u32(cpu.dsp.x0);
    w.u32(cpu.dsp.x1);
    w.u32(cpu.dsp.y0);
    w.u32(cpu.dsp.y1);
    w.u32(cpu.dsp.rs);
    w.u32(cpu.dsp.re);
    w.u32(cpu.dsp.mod_reg);
    w.bool(cpu.ll_bit);
    w.u64(cpu.total_cycles);
    w.u64(cpu.instructions_executed);

    // 2. MMU
    let ccn = &machine.mmu.ccn;
    w.u32(ccn.pteh);
    w.u32(ccn.ptel);
    w.u32(ccn.ttb);
    w.u32(ccn.tea);
    w.u32(ccn.mmucr);
    w.u32(ccn.ccr);
    w.u32(ccn.tra);
    w.u32(ccn.expevt);
    w.u32(ccn.intevt);
    w.u32(ccn.ptea);
    w.u32(ccn.qacr0);
    w.u32(ccn.qacr1);
    w.u32(ccn.pascr);
    w.u32(ccn.irmcr);
    for e in &machine.mmu.utlb {
        write_tlb_entry(&mut w, e);
    }
    for e in &machine.mmu.itlb {
        write_tlb_entry(&mut w, e);
    }
    w.bytes(&machine.mmu.store_queues[0]);
    w.bytes(&machine.mmu.store_queues[1]);

    // 3. Peripherals
    let bus = &machine.bus;
    for &px in bus.lcd.gram.iter() {
        w.u16(px);
    }
    w.u16(bus.lcd.selected_reg);
    w.bool(bus.lcd.rs_is_data);
    w.u16(bus.lcd.entry_mode);
    w.u16(bus.lcd.display_ctrl);
    w.u16(bus.lcd.hsa);
    w.u16(bus.lcd.hea);
    w.u16(bus.lcd.vsa);
    w.u16(bus.lcd.vea);
    w.u16(bus.lcd.cur_x);
    w.u16(bus.lcd.cur_y);
    w.bool(bus.lcd.read_dummy_pending);
    w.u32(bus.lcd.regs.len() as u32);
    for (&k, &v) in &bus.lcd.regs {
        w.u16(k);
        w.u16(v);
    }

    for &d in &bus.keysc.kiudata {
        w.u16(d);
    }
    w.u16(bus.keysc.kiucntreg);
    w.u16(bus.keysc.kiautofixreg);
    w.u16(bus.keysc.kiumodereg);
    w.u16(bus.keysc.kiustatereg);
    w.u16(bus.keysc.kiuintreg);
    w.u16(bus.keysc.kiuwsetreg);
    w.u16(bus.keysc.kiuintervalreg);
    w.u16(bus.keysc.koutpinset);
    w.u16(bus.keysc.kinpinset);
    w.u64(bus.keysc.pressed_mask);
    w.bool(bus.keysc.irq_pending);
    w.bool(bus.keysc.acon_wake_pending);

    for &ipr in &bus.intc.ipr {
        w.u16(ipr);
    }
    w.bytes(&bus.intc.imr);
    w.u16(bus.intc.icr0);
    w.u16(bus.intc.icr1);
    w.u32(bus.intc.intpri00);
    w.u8(bus.intc.intreq00);
    w.u8(bus.intc.intmsk00);
    w.u32(bus.intc.userimask);
    w.u64(bus.intc.pending_mask);

    w.u8(bus.tmu.tstr);
    for ch in &bus.tmu.ch {
        w.u32(ch.tcor);
        w.u32(ch.tcnt);
        w.u16(ch.tcr);
        w.u64(ch.frac_cycles);
    }
    for ch in &bus.etmu.ch {
        w.u8(ch.tstr);
        w.u32(ch.tcor);
        w.u32(ch.tcnt);
        w.u8(ch.tcr);
        w.u8(ch.tior);
        w.u64(ch.frac_cycles);
    }

    w.u8(bus.rtc.r64cnt);
    w.u8(bus.rtc.rseccnt);
    w.u8(bus.rtc.rmincnt);
    w.u8(bus.rtc.rhrcnt);
    w.u8(bus.rtc.rwkcnt);
    w.u8(bus.rtc.rdaycnt);
    w.u8(bus.rtc.rmoncnt);
    w.u16(bus.rtc.ryrcnt);
    w.bytes(&bus.rtc.alarms);
    w.u8(bus.rtc.rcr1);
    w.u8(bus.rtc.rcr2);
    w.u64(bus.rtc.frac_cycles);

    w.u32(bus.cpg.frqcr);
    w.u32(bus.cpg.stbcr);
    w.u32(bus.cpg.pllcr);
    for &m in &bus.cpg.mstpcr {
        w.u32(m);
    }
    w.u32(bus.cpg.bar);
    w.u32(bus.cpg.fllfrq);
    w.u32(bus.cpg.cpu_hz);
    w.u32(bus.cpg.pphi_hz);

    for &a in &bus.adc.addr {
        w.u16(a);
    }
    w.u16(bus.adc.adcsr);
    w.u16(bus.adc.adccsr);
    w.u16(bus.adc.adcust);
    w.u16(bus.adc.adpctl);

    for ch in &bus.dmac.ch {
        w.u32(ch.sar);
        w.u32(ch.dar);
        w.u32(ch.tcr);
        w.u32(ch.chcr);
    }
    w.u16(bus.dmac.dmaor);
    for &d in &bus.dmac.dmars {
        w.u16(d);
    }

    w.bytes(&bus.gpio.pfc_regs);
    for &b in &bus.gpio.bsc_regs {
        w.u32(b);
    }
    for &b in &bus.gpio.wdt_regs {
        w.u16(b);
    }
    for &b in &bus.gpio.usb_regs {
        w.u16(b);
    }
    w.u32(bus.gpio.aux_mmio.len() as u32);
    for (&k, &v) in &bus.gpio.aux_mmio {
        w.u32(k);
        w.u32(v);
    }

    // 4. Memory
    w.u32(bus.ram.len() as u32);
    w.bytes(&bus.ram);
    w.bytes(&bus.ilram[..]);
    w.bytes(&bus.xram[..]);
    w.bytes(&bus.yram[..]);
    w.bytes(&bus.rsram[..]);

    // 5. Dirty NOR Flash sectors
    w.u16(bus.flash.dirty_sectors.len() as u16);
    for (&sector_idx, sector_data) in &bus.flash.dirty_sectors {
        w.u16(sector_idx);
        w.bytes(&sector_data[..]);
    }

    let raw = w.buf;
    let compressed = miniz_oxide::deflate::compress_to_vec(&raw, 6);
    let payload_crc = crc32fast::hash(&compressed);

    let mut header = Vec::with_capacity(HEADER_LEN + compressed.len());
    header.extend_from_slice(&SAVESTATE_MAGIC);
    header.extend_from_slice(&SAVESTATE_VERSION.to_le_bytes());
    header.push(machine.profile as u8);
    header.extend_from_slice(&[1, 0, 0]);
    header.extend_from_slice(&machine.rom_sha256());
    header.extend_from_slice(&(raw.len() as u32).to_le_bytes());
    header.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
    header.extend_from_slice(&payload_crc.to_le_bytes());
    let header_crc = crc32fast::hash(&header);
    header.extend_from_slice(&header_crc.to_le_bytes());
    debug_assert_eq!(header.len(), HEADER_LEN);
    header.extend_from_slice(&compressed);
    header
}

pub fn load_machine(machine: &mut Machine, data: &[u8]) -> Result<(), SaveStateError> {
    if data.len() < HEADER_LEN {
        return Err(SaveStateError::Truncated);
    }
    let expected_hdr_crc = u32::from_le_bytes([data[60], data[61], data[62], data[63]]);
    let computed_hdr_crc = crc32fast::hash(&data[..60]);
    if expected_hdr_crc != computed_hdr_crc {
        return Err(SaveStateError::HeaderChecksumMismatch {
            expected: expected_hdr_crc,
            computed: computed_hdr_crc,
        });
    }
    if data[0..8] != SAVESTATE_MAGIC {
        return Err(SaveStateError::InvalidMagic);
    }
    let version = u32::from_le_bytes([data[8], data[9], data[10], data[11]]);
    if version != SAVESTATE_VERSION {
        return Err(SaveStateError::UnsupportedVersion(version));
    }
    let profile = MachineProfile::from_u8(data[12])?;
    if profile != machine.profile {
        return Err(SaveStateError::InvalidProfile(data[12]));
    }
    let mut found_sha = [0u8; 32];
    found_sha.copy_from_slice(&data[16..48]);
    let expected_sha = machine.rom_sha256();
    if found_sha != expected_sha {
        return Err(SaveStateError::RomHashMismatch {
            expected: expected_sha,
            found: found_sha,
        });
    }
    let uncompressed_len = u32::from_le_bytes([data[48], data[49], data[50], data[51]]);
    if uncompressed_len > MAX_UNCOMPRESSED_LEN {
        return Err(SaveStateError::PayloadTooLarge(uncompressed_len));
    }
    let compressed_len = u32::from_le_bytes([data[52], data[53], data[54], data[55]]) as usize;
    if data.len() != HEADER_LEN + compressed_len {
        return Err(SaveStateError::Truncated);
    }
    let expected_payload_crc = u32::from_le_bytes([data[56], data[57], data[58], data[59]]);
    let payload_slice = &data[HEADER_LEN..];
    let computed_payload_crc = crc32fast::hash(payload_slice);
    if expected_payload_crc != computed_payload_crc {
        return Err(SaveStateError::PayloadChecksumMismatch {
            expected: expected_payload_crc,
            computed: computed_payload_crc,
        });
    }

    let raw = miniz_oxide::inflate::decompress_to_vec_with_limit(
        payload_slice,
        uncompressed_len as usize,
    )
    .map_err(|_| SaveStateError::DecompressionFailed)?;
    if raw.len() != uncompressed_len as usize {
        return Err(SaveStateError::DecompressionFailed);
    }

    let mut r = BinReader::new(&raw);

    // Build complete candidate state BEFORE mutating live Machine
    let mut cpu = Sh7305Cpu::new();
    for slot in &mut cpu.r {
        *slot = r.u32()?;
    }
    for slot in &mut cpu.r_bank {
        *slot = r.u32()?;
    }
    cpu.pc = r.u32()?;
    let sr_val = r.u32()?;
    cpu.set_sr_raw(sr_val);
    cpu.gbr = r.u32()?;
    cpu.vbr = r.u32()?;
    cpu.ssr = r.u32()?;
    cpu.spc = r.u32()?;
    cpu.mach = r.u32()?;
    cpu.macl = r.u32()?;
    cpu.pr = r.u32()?;
    cpu.sgr = r.u32()?;
    cpu.dbr = r.u32()?;
    cpu.delay_slot = match r.u8()? {
        0 => DelaySlotState::None,
        1 => {
            let target_pc = r.u32()?;
            let branch_pc = r.u32()?;
            let restore_sr = match r.u8()? {
                0 => None,
                1 => Some(r.u32()?),
                _ => return Err(SaveStateError::InvalidField("restore_sr")),
            };
            DelaySlotState::Pending {
                target_pc,
                branch_pc,
                restore_sr,
            }
        }
        _ => return Err(SaveStateError::InvalidField("delay_slot")),
    };
    cpu.power_mode = match r.u8()? {
        0 => PowerMode::Running,
        1 => PowerMode::Sleep,
        2 => PowerMode::Standby,
        _ => return Err(SaveStateError::InvalidField("power_mode")),
    };
    cpu.dsp = DspState {
        dsr: r.u32()?,
        a0: r.u32()?,
        a0g: r.u8()?,
        a1: r.u32()?,
        a1g: r.u8()?,
        m0: r.u32()?,
        m1: r.u32()?,
        x0: r.u32()?,
        x1: r.u32()?,
        y0: r.u32()?,
        y1: r.u32()?,
        rs: r.u32()?,
        re: r.u32()?,
        mod_reg: r.u32()?,
    };
    cpu.ll_bit = r.bool()?;
    cpu.total_cycles = r.u64()?;
    cpu.instructions_executed = r.u64()?;

    let mut mmu = Mmu::new();
    mmu.ccn.pteh = r.u32()?;
    mmu.ccn.ptel = r.u32()?;
    mmu.ccn.ttb = r.u32()?;
    mmu.ccn.tea = r.u32()?;
    mmu.ccn.mmucr = r.u32()?;
    mmu.ccn.ccr = r.u32()?;
    mmu.ccn.tra = r.u32()?;
    mmu.ccn.expevt = r.u32()?;
    mmu.ccn.intevt = r.u32()?;
    mmu.ccn.ptea = r.u32()?;
    mmu.ccn.qacr0 = r.u32()?;
    mmu.ccn.qacr1 = r.u32()?;
    mmu.ccn.pascr = r.u32()?;
    mmu.ccn.irmcr = r.u32()?;
    for slot in &mut mmu.utlb {
        *slot = read_tlb_entry(&mut r)?;
    }
    for slot in &mut mmu.itlb {
        *slot = read_tlb_entry(&mut r)?;
    }
    mmu.store_queues[0].copy_from_slice(r.take(32)?);
    mmu.store_queues[1].copy_from_slice(r.take(32)?);
    mmu.invalidate_fast_cache();

    // Candidate peripheral & memory buffers
    let mut gram = Box::new([0u16; GRAM_WIDTH * GRAM_HEIGHT]);
    for px in gram.iter_mut() {
        *px = r.u16()?;
    }
    let lcd_selected_reg = r.u16()?;
    let lcd_rs_is_data = r.bool()?;
    let lcd_entry_mode = r.u16()?;
    let lcd_display_ctrl = r.u16()?;
    let lcd_hsa = r.u16()?;
    let lcd_hea = r.u16()?;
    let lcd_vsa = r.u16()?;
    let lcd_vea = r.u16()?;
    let lcd_cur_x = r.u16()?;
    let lcd_cur_y = r.u16()?;
    let lcd_read_dummy = r.bool()?;
    let lcd_regs_len = r.u32()? as usize;
    if lcd_regs_len > 4096 {
        return Err(SaveStateError::InvalidField("lcd_regs_len"));
    }
    let mut lcd_regs = BTreeMap::new();
    for _ in 0..lcd_regs_len {
        let k = r.u16()?;
        let v = r.u16()?;
        lcd_regs.insert(k, v);
    }

    let mut kiudata = [0u16; 6];
    for d in &mut kiudata {
        *d = r.u16()?;
    }
    let kiucntreg = r.u16()?;
    let kiautofixreg = r.u16()?;
    let kiumodereg = r.u16()?;
    let kiustatereg = r.u16()?;
    let kiuintreg = r.u16()?;
    let kiuwsetreg = r.u16()?;
    let kiuintervalreg = r.u16()?;
    let koutpinset = r.u16()?;
    let kinpinset = r.u16()?;
    let pressed_mask = r.u64()?;
    let keysc_irq = r.bool()?;
    let keysc_acon = r.bool()?;

    let mut ipr = [0u16; 12];
    for v in &mut ipr {
        *v = r.u16()?;
    }
    let mut imr = [0u8; 13];
    imr.copy_from_slice(r.take(13)?);
    let icr0 = r.u16()?;
    let icr1 = r.u16()?;
    let intpri00 = r.u32()?;
    let intreq00 = r.u8()?;
    let intmsk00 = r.u8()?;
    let userimask = r.u32()?;
    let pending_mask = r.u64()?;

    let tmu_tstr = r.u8()?;
    let mut tmu_ch = [(0u32, 0u32, 0u16, 0u64); 3];
    for slot in &mut tmu_ch {
        *slot = (r.u32()?, r.u32()?, r.u16()?, r.u64()?);
    }
    let mut etmu_ch = [(0u8, 0u32, 0u32, 0u8, 0u8, 0u64); 6];
    for slot in &mut etmu_ch {
        *slot = (r.u8()?, r.u32()?, r.u32()?, r.u8()?, r.u8()?, r.u64()?);
    }

    let r64cnt = r.u8()?;
    let rseccnt = r.u8()?;
    let rmincnt = r.u8()?;
    let rhrcnt = r.u8()?;
    let rwkcnt = r.u8()?;
    let rdaycnt = r.u8()?;
    let rmoncnt = r.u8()?;
    let ryrcnt = r.u16()?;
    let mut alarms = [0u8; 8];
    alarms.copy_from_slice(r.take(8)?);
    let rcr1 = r.u8()?;
    let rcr2 = r.u8()?;
    let rtc_frac = r.u64()?;

    let frqcr = r.u32()?;
    let stbcr = r.u32()?;
    let pllcr = r.u32()?;
    let mstpcr = [r.u32()?, r.u32()?, r.u32()?];
    let bar = r.u32()?;
    let fllfrq = r.u32()?;
    let cpu_hz = r.u32()?.clamp(14_745_600, 117_964_800);
    let pphi_hz = r.u32()?.clamp(7_372_800, 58_982_400);

    let adc_addr = [r.u16()?, r.u16()?, r.u16()?, r.u16()?];
    let adcsr = r.u16()?;
    let adccsr = r.u16()?;
    let adcust = r.u16()?;
    let adpctl = r.u16()?;

    let mut dma_ch = [(0u32, 0u32, 0u32, 0u32); 6];
    for slot in &mut dma_ch {
        *slot = (r.u32()?, r.u32()?, r.u32()?, r.u32()?);
    }
    let dmaor = r.u16()?;
    let dmars = [r.u16()?, r.u16()?, r.u16()?];

    let mut pfc_regs = [0u8; 0x100];
    pfc_regs.copy_from_slice(r.take(0x100)?);
    let mut bsc_regs = [0u32; 64];
    for slot in &mut bsc_regs {
        *slot = r.u32()?;
    }
    let mut wdt_regs = [0u16; 16];
    for slot in &mut wdt_regs {
        *slot = r.u16()?;
    }
    let mut usb_regs = [0u16; 64];
    for slot in &mut usb_regs {
        *slot = r.u16()?;
    }
    let aux_len = r.u32()? as usize;
    if aux_len > 2048 {
        return Err(SaveStateError::InvalidField("aux_mmio_len"));
    }
    let mut aux_mmio = BTreeMap::new();
    for _ in 0..aux_len {
        let k = r.u32()?;
        let v = r.u32()?;
        aux_mmio.insert(k, v);
    }

    let ram_len = r.u32()? as usize;
    if ram_len != machine.bus.ram.len() {
        return Err(SaveStateError::InvalidField("ram_len"));
    }
    let ram = r.take(ram_len)?.to_vec();
    let mut ilram = Box::new([0u8; 4_096]);
    ilram.copy_from_slice(r.take(4_096)?);
    let mut xram = Box::new([0u8; 8_192]);
    xram.copy_from_slice(r.take(8_192)?);
    let mut yram = Box::new([0u8; 8_192]);
    yram.copy_from_slice(r.take(8_192)?);
    let mut rsram = Box::new([0u8; 16_384]);
    rsram.copy_from_slice(r.take(16_384)?);

    let dirty_count = r.u16()? as usize;
    let max_sectors = machine.bus.flash.rom().logical_size() / FLASH_SECTOR_SIZE;
    if dirty_count > max_sectors {
        return Err(SaveStateError::InvalidField("dirty_sector_count"));
    }
    let mut dirty_sectors: BTreeMap<u16, Box<[u8; FLASH_SECTOR_SIZE]>> = BTreeMap::new();
    for _ in 0..dirty_count {
        let sector_idx = r.u16()?;
        if (sector_idx as usize) >= max_sectors {
            return Err(SaveStateError::InvalidField("sector_idx"));
        }
        let mut sec = Box::new([0u8; FLASH_SECTOR_SIZE]);
        sec.copy_from_slice(r.take(FLASH_SECTOR_SIZE)?);
        dirty_sectors.insert(sector_idx, sec);
    }

    // All parsing succeeded -> commit atomically into live Machine
    machine.cpu = cpu;
    machine.mmu = mmu;

    let bus = &mut machine.bus;
    bus.lcd.gram = gram;
    bus.lcd.selected_reg = lcd_selected_reg;
    bus.lcd.rs_is_data = lcd_rs_is_data;
    bus.lcd.entry_mode = lcd_entry_mode;
    bus.lcd.display_ctrl = lcd_display_ctrl;
    bus.lcd.hsa = lcd_hsa;
    bus.lcd.hea = lcd_hea;
    bus.lcd.vsa = lcd_vsa;
    bus.lcd.vea = lcd_vea;
    bus.lcd.cur_x = lcd_cur_x;
    bus.lcd.cur_y = lcd_cur_y;
    bus.lcd.read_dummy_pending = lcd_read_dummy;
    bus.lcd.regs = lcd_regs;
    bus.lcd.dirty = true;

    bus.keysc.kiudata = kiudata;
    bus.keysc.kiucntreg = kiucntreg;
    bus.keysc.kiautofixreg = kiautofixreg;
    bus.keysc.kiumodereg = kiumodereg;
    bus.keysc.kiustatereg = kiustatereg;
    bus.keysc.kiuintreg = kiuintreg;
    bus.keysc.kiuwsetreg = kiuwsetreg;
    bus.keysc.kiuintervalreg = kiuintervalreg;
    bus.keysc.koutpinset = koutpinset;
    bus.keysc.kinpinset = kinpinset;
    bus.keysc.pressed_mask = pressed_mask;
    bus.keysc.irq_pending = keysc_irq;
    bus.keysc.acon_wake_pending = keysc_acon;

    bus.intc.ipr = ipr;
    bus.intc.imr = imr;
    bus.intc.icr0 = icr0;
    bus.intc.icr1 = icr1;
    bus.intc.intpri00 = intpri00;
    bus.intc.intreq00 = intreq00;
    bus.intc.intmsk00 = intmsk00;
    bus.intc.userimask = userimask;
    bus.intc.pending_mask = pending_mask;

    bus.tmu.tstr = tmu_tstr;
    for (i, &(tcor, tcnt, tcr, frac)) in tmu_ch.iter().enumerate() {
        bus.tmu.ch[i].tcor = tcor;
        bus.tmu.ch[i].tcnt = tcnt;
        bus.tmu.ch[i].tcr = tcr;
        bus.tmu.ch[i].frac_cycles = frac;
    }
    for (i, &(tstr, tcor, tcnt, tcr, tior, frac)) in etmu_ch.iter().enumerate() {
        bus.etmu.ch[i].tstr = tstr;
        bus.etmu.ch[i].tcor = tcor;
        bus.etmu.ch[i].tcnt = tcnt;
        bus.etmu.ch[i].tcr = tcr;
        bus.etmu.ch[i].tior = tior;
        bus.etmu.ch[i].frac_cycles = frac;
    }

    bus.rtc.r64cnt = r64cnt;
    bus.rtc.rseccnt = rseccnt;
    bus.rtc.rmincnt = rmincnt;
    bus.rtc.rhrcnt = rhrcnt;
    bus.rtc.rwkcnt = rwkcnt;
    bus.rtc.rdaycnt = rdaycnt;
    bus.rtc.rmoncnt = rmoncnt;
    bus.rtc.ryrcnt = ryrcnt;
    bus.rtc.alarms = alarms;
    bus.rtc.rcr1 = rcr1;
    bus.rtc.rcr2 = rcr2;
    bus.rtc.frac_cycles = rtc_frac;

    bus.cpg.frqcr = frqcr;
    bus.cpg.stbcr = stbcr;
    bus.cpg.pllcr = pllcr;
    bus.cpg.mstpcr = mstpcr;
    bus.cpg.bar = bar;
    bus.cpg.fllfrq = fllfrq;
    bus.cpg.cpu_hz = cpu_hz;
    bus.cpg.pphi_hz = pphi_hz;

    bus.adc.addr = adc_addr;
    bus.adc.adcsr = adcsr;
    bus.adc.adccsr = adccsr;
    bus.adc.adcust = adcust;
    bus.adc.adpctl = adpctl;

    for (i, &(sar, dar, tcr, chcr)) in dma_ch.iter().enumerate() {
        bus.dmac.ch[i].sar = sar;
        bus.dmac.ch[i].dar = dar;
        bus.dmac.ch[i].tcr = tcr;
        bus.dmac.ch[i].chcr = chcr;
    }
    bus.dmac.dmaor = dmaor;
    bus.dmac.dmars = dmars;

    bus.gpio.pfc_regs = pfc_regs;
    bus.gpio.bsc_regs = bsc_regs;
    bus.gpio.wdt_regs = wdt_regs;
    bus.gpio.usb_regs = usb_regs;
    bus.gpio.aux_mmio = aux_mmio;

    bus.ram = ram;
    bus.ilram = ilram;
    bus.xram = xram;
    bus.yram = yram;
    bus.rsram = rsram;

    bus.flash.dirty_sectors = dirty_sectors;
    bus.flash.reset_fsm();
    bus.flash.dirty_revision = bus.flash.dirty_revision.wrapping_add(1);

    bus.lcd.render_rgba8888(&mut machine.rgba_fb);
    Ok(())
}
