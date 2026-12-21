use crate::error::CpuException;

use super::{alu, branch, dsp, CpuBus, PowerMode, Sh7305Cpu};

fn illegal_exc(in_delay_slot: bool) -> CpuException {
    CpuException::general(if in_delay_slot {
        CpuException::SLOT_ILLEGAL_INSN
    } else {
        CpuException::ILLEGAL_INSN
    })
}

fn forbid_delay_slot(in_delay_slot: bool) -> Result<(), CpuException> {
    if in_delay_slot { Err(CpuException::general(CpuException::SLOT_ILLEGAL_INSN)) } else { Ok(()) }
}

fn require_priv(cpu: &Sh7305Cpu, in_delay_slot: bool) -> Result<(), CpuException> {
    if cpu.is_privileged() { Ok(()) } else { Err(illegal_exc(in_delay_slot)) }
}

fn read16_aligned<B: CpuBus>(bus: &mut B, vaddr: u32, priv_mode: bool) -> Result<u16, CpuException> {
    if (vaddr & 1) != 0 { Err(CpuException::addr_error(false, vaddr)) } else { bus.read16(vaddr, priv_mode) }
}

fn read32_aligned<B: CpuBus>(bus: &mut B, vaddr: u32, priv_mode: bool) -> Result<u32, CpuException> {
    if (vaddr & 3) != 0 { Err(CpuException::addr_error(false, vaddr)) } else { bus.read32(vaddr, priv_mode) }
}

fn write16_aligned<B: CpuBus>(bus: &mut B, vaddr: u32, val: u16, priv_mode: bool) -> Result<(), CpuException> {
    if (vaddr & 1) != 0 { Err(CpuException::addr_error(true, vaddr)) } else { bus.write16(vaddr, val, priv_mode) }
}

fn write32_aligned<B: CpuBus>(bus: &mut B, vaddr: u32, val: u32, priv_mode: bool) -> Result<(), CpuException> {
    if (vaddr & 3) != 0 { Err(CpuException::addr_error(true, vaddr)) } else { bus.write32(vaddr, val, priv_mode) }
}

pub fn execute_opcode<B: CpuBus>(
    cpu: &mut Sh7305Cpu,
    bus: &mut B,
    op: u16,
    cur_pc: u32,
    in_delay_slot: bool,
) -> Result<u32, CpuException> {
    match op >> 12 {
        0x0 => exec_0(cpu, bus, op, cur_pc, in_delay_slot),
        0x1 => exec_1(cpu, bus, op, cur_pc),
        0x2 => exec_2(cpu, bus, op, cur_pc, in_delay_slot),
        0x3 => exec_3(cpu, op, cur_pc, in_delay_slot),
        0x4 => exec_4(cpu, bus, op, cur_pc, in_delay_slot),
        0x5 => exec_5(cpu, bus, op, cur_pc),
        0x6 => exec_6(cpu, bus, op, cur_pc),
        0x7 => { alu::add_imm(cpu, ((op >> 8) & 0xF) as usize, (op & 0xFF) as u8); Ok(cur_pc.wrapping_add(2)) }
        0x8 => exec_8(cpu, bus, op, cur_pc, in_delay_slot),
        0x9 => exec_9(cpu, bus, op, cur_pc, in_delay_slot),
        0xA => { forbid_delay_slot(in_delay_slot)?; branch::bra(cpu, op, cur_pc); Ok(cur_pc.wrapping_add(2)) }
        0xB => { forbid_delay_slot(in_delay_slot)?; branch::bsr(cpu, op, cur_pc); Ok(cur_pc.wrapping_add(2)) }
        0xC => exec_c(cpu, bus, op, cur_pc, in_delay_slot),
        0xD => exec_d(cpu, bus, op, cur_pc, in_delay_slot),
        0xE => { cpu.r[((op >> 8) & 0xF) as usize] = i32::from((op & 0xFF) as i8) as u32; Ok(cur_pc.wrapping_add(2)) }
        0xF => dsp::execute_f_group(cpu, bus, op, cur_pc, in_delay_slot),
        _ => unreachable!(),
    }
}

fn exec_0<B: CpuBus>(
    cpu: &mut Sh7305Cpu, bus: &mut B, op: u16, cur_pc: u32, in_ds: bool,
) -> Result<u32, CpuException> {
    let next = cur_pc.wrapping_add(2);
    match op {
        0x0008 => { cpu.set_t(false); return Ok(next); }
        0x0009 => return Ok(next),
        0x000B => { forbid_delay_slot(in_ds)?; branch::rts(cpu, cur_pc); return Ok(next); }
        0x0018 => { cpu.set_t(true); return Ok(next); }
        0x0019 => { alu::div0u(cpu); return Ok(next); }
        0x001B => { forbid_delay_slot(in_ds)?; require_priv(cpu, in_ds)?; cpu.power_mode = PowerMode::Sleep; return Ok(next); }
        0x0028 => { cpu.mach = 0; cpu.macl = 0; return Ok(next); }
        0x002B => { forbid_delay_slot(in_ds)?; require_priv(cpu, in_ds)?; branch::rte(cpu, cur_pc); return Ok(next); }
        0x0038 => { require_priv(cpu, in_ds)?; bus.ldtlb(); return Ok(next); }
        0x0048 => { cpu.set_s(false); return Ok(next); }
        0x0058 => { cpu.set_s(true); return Ok(next); }
        0x00AB => { bus.synco(); return Ok(next); }
        _ => {}
    }
    let n = ((op >> 8) & 0xF) as usize;
    let m = ((op >> 4) & 0xF) as usize;
    let p = cpu.is_privileged();
    match op & 0xF {
        0x4 => { bus.write8(cpu.r[0].wrapping_add(cpu.r[n]), cpu.r[m] as u8, p)?; return Ok(next); }
        0x5 => { write16_aligned(bus, cpu.r[0].wrapping_add(cpu.r[n]), cpu.r[m] as u16, p)?; return Ok(next); }
        0x6 => { write32_aligned(bus, cpu.r[0].wrapping_add(cpu.r[n]), cpu.r[m], p)?; return Ok(next); }
        0x7 => { alu::mul_l(cpu, n, m); return Ok(next); }
        0xC => { cpu.r[n] = i32::from(bus.read8(cpu.r[0].wrapping_add(cpu.r[m]), p)? as i8) as u32; return Ok(next); }
        0xD => { cpu.r[n] = i32::from(read16_aligned(bus, cpu.r[0].wrapping_add(cpu.r[m]), p)? as i16) as u32; return Ok(next); }
        0xE => { cpu.r[n] = read32_aligned(bus, cpu.r[0].wrapping_add(cpu.r[m]), p)?; return Ok(next); }
        0xF => {
            let addr_n = cpu.r[n];
            let addr_m = if m == n { addr_n.wrapping_add(4) } else { cpu.r[m] };
            let vn = read32_aligned(bus, addr_n, p)? as i32;
            let vm = read32_aligned(bus, addr_m, p)? as i32;
            cpu.r[n] = cpu.r[n].wrapping_add(4);
            cpu.r[m] = cpu.r[m].wrapping_add(4);
            alu::mac_l_accumulate(cpu, vn, vm);
            return Ok(next);
        }
        _ => {}
    }
    match (op & 0xFF) as u8 {
        0x02 => { require_priv(cpu, in_ds)?; cpu.r[n] = cpu.sr(); }
        0x12 => cpu.r[n] = cpu.gbr,
        0x22 => { require_priv(cpu, in_ds)?; cpu.r[n] = cpu.vbr; }
        0x32 => { require_priv(cpu, in_ds)?; cpu.r[n] = cpu.ssr; }
        0x42 => { require_priv(cpu, in_ds)?; cpu.r[n] = cpu.spc; }
        0x52 => cpu.r[n] = cpu.dsp.mod_reg,
        0x62 => cpu.r[n] = cpu.dsp.rs,
        0x72 => cpu.r[n] = cpu.dsp.re,
        0x82 | 0x92 | 0xA2 | 0xB2 | 0xC2 | 0xD2 | 0xE2 | 0xF2 => { require_priv(cpu, in_ds)?; cpu.r[n] = cpu.r_bank[m & 7]; }
        0x0A => cpu.r[n] = cpu.mach,
        0x1A => cpu.r[n] = cpu.macl,
        0x2A => cpu.r[n] = cpu.pr,
        0x3A => { require_priv(cpu, in_ds)?; cpu.r[n] = cpu.sgr; }
        0x6A => cpu.r[n] = cpu.dsp.dsr,
        0x7A => cpu.r[n] = cpu.dsp.a0,
        0x8A => cpu.r[n] = cpu.dsp.x0,
        0x9A => cpu.r[n] = cpu.dsp.x1,
        0xAA => cpu.r[n] = cpu.dsp.y0,
        0xBA => cpu.r[n] = cpu.dsp.y1,
        0xFA => { require_priv(cpu, in_ds)?; cpu.r[n] = cpu.dbr; }
        0x29 => cpu.r[n] = u32::from(cpu.t_bit()),
        0x03 => { forbid_delay_slot(in_ds)?; branch::braf(cpu, n, cur_pc); }
        0x23 => { forbid_delay_slot(in_ds)?; branch::bsrf(cpu, n, cur_pc); }
        0x63 => { cpu.r[0] = read32_aligned(bus, cpu.r[n], p)?; cpu.ll_bit = true; }
        0x73 => {
            if cpu.ll_bit { write32_aligned(bus, cpu.r[n], cpu.r[0], p)?; cpu.set_t(true); } else { cpu.set_t(false); }
            cpu.ll_bit = false;
        }
        0x83 => { bus.pref(cpu.r[n], p)?; }
        0x93 | 0xA3 | 0xB3 | 0xD3 | 0xE3 => {}
        0xC3 => { write32_aligned(bus, cpu.r[n], cpu.r[0], p)?; }
        _ => return Err(illegal_exc(in_ds)),
    }
    Ok(next)
}

fn exec_1<B: CpuBus>(cpu: &mut Sh7305Cpu, bus: &mut B, op: u16, cur_pc: u32) -> Result<u32, CpuException> {
    let n = ((op >> 8) & 0xF) as usize;
    let m = ((op >> 4) & 0xF) as usize;
    let disp = u32::from(op & 0xF) << 2;
    write32_aligned(bus, cpu.r[n].wrapping_add(disp), cpu.r[m], cpu.is_privileged())?;
    Ok(cur_pc.wrapping_add(2))
}

fn exec_2<B: CpuBus>(
    cpu: &mut Sh7305Cpu, bus: &mut B, op: u16, cur_pc: u32, in_ds: bool,
) -> Result<u32, CpuException> {
    let n = ((op >> 8) & 0xF) as usize;
    let m = ((op >> 4) & 0xF) as usize;
    let p = cpu.is_privileged();
    match op & 0xF {
        0x0 => bus.write8(cpu.r[n], cpu.r[m] as u8, p)?,
        0x1 => write16_aligned(bus, cpu.r[n], cpu.r[m] as u16, p)?,
        0x2 => write32_aligned(bus, cpu.r[n], cpu.r[m], p)?,
        0x4 => { let a = cpu.r[n].wrapping_sub(1); bus.write8(a, cpu.r[m] as u8, p)?; cpu.r[n] = a; }
        0x5 => { let a = cpu.r[n].wrapping_sub(2); write16_aligned(bus, a, cpu.r[m] as u16, p)?; cpu.r[n] = a; }
        0x6 => { let a = cpu.r[n].wrapping_sub(4); write32_aligned(bus, a, cpu.r[m], p)?; cpu.r[n] = a; }
        0x7 => alu::div0s(cpu, n, m),
        0x8 => alu::tst(cpu, n, m),
        0x9 => alu::and(cpu, n, m),
        0xA => alu::xor(cpu, n, m),
        0xB => alu::or(cpu, n, m),
        0xC => alu::cmp_str(cpu, n, m),
        0xD => alu::xtrct(cpu, n, m),
        0xE => alu::mulu_w(cpu, n, m),
        0xF => alu::muls_w(cpu, n, m),
        _ => return Err(illegal_exc(in_ds)),
    }
    Ok(cur_pc.wrapping_add(2))
}

fn exec_3(cpu: &mut Sh7305Cpu, op: u16, cur_pc: u32, in_ds: bool) -> Result<u32, CpuException> {
    let n = ((op >> 8) & 0xF) as usize;
    let m = ((op >> 4) & 0xF) as usize;
    match op & 0xF {
        0x0 => alu::cmp_eq(cpu, n, m),
        0x2 => alu::cmp_hs(cpu, n, m),
        0x3 => alu::cmp_ge(cpu, n, m),
        0x4 => alu::div1(cpu, n, m),
        0x5 => alu::dmulu_l(cpu, n, m),
        0x6 => alu::cmp_hi(cpu, n, m),
        0x7 => alu::cmp_gt(cpu, n, m),
        0x8 => alu::sub(cpu, n, m),
        0xA => alu::subc(cpu, n, m),
        0xB => alu::subv(cpu, n, m),
        0xC => alu::add(cpu, n, m),
        0xD => alu::dmuls_l(cpu, n, m),
        0xE => alu::addc(cpu, n, m),
        0xF => alu::addv(cpu, n, m),
        _ => return Err(illegal_exc(in_ds)),
    }
    Ok(cur_pc.wrapping_add(2))
}

fn push_reg32<B: CpuBus>(cpu: &mut Sh7305Cpu, bus: &mut B, rn: usize, val: u32) -> Result<(), CpuException> {
    let addr = cpu.r[rn].wrapping_sub(4);
    write32_aligned(bus, addr, val, cpu.is_privileged())?;
    cpu.r[rn] = addr;
    Ok(())
}

fn pop_reg32<B: CpuBus>(cpu: &mut Sh7305Cpu, bus: &mut B, rm: usize) -> Result<u32, CpuException> {
    let val = read32_aligned(bus, cpu.r[rm], cpu.is_privileged())?;
    cpu.r[rm] = cpu.r[rm].wrapping_add(4);
    Ok(val)
}

fn set_dsp_a0(cpu: &mut Sh7305Cpu, val: u32) {
    cpu.dsp.a0 = val;
    cpu.dsp.a0g = if (val as i32) < 0 { 0xFF } else { 0x00 };
}

fn exec_4_sys_ctrl<B: CpuBus>(
    cpu: &mut Sh7305Cpu, bus: &mut B, low8: u8, n: usize, bank: usize, in_ds: bool,
) -> Result<(), CpuException> {
    match low8 {
        0x02 => push_reg32(cpu, bus, n, cpu.mach)?,
        0x12 => push_reg32(cpu, bus, n, cpu.macl)?,
        0x22 => push_reg32(cpu, bus, n, cpu.pr)?,
        0x32 => { require_priv(cpu, in_ds)?; push_reg32(cpu, bus, n, cpu.sgr)?; }
        0x62 => push_reg32(cpu, bus, n, cpu.dsp.dsr)?,
        0x72 => push_reg32(cpu, bus, n, cpu.dsp.a0)?,
        0x82 => push_reg32(cpu, bus, n, cpu.dsp.x0)?,
        0x92 => push_reg32(cpu, bus, n, cpu.dsp.x1)?,
        0xA2 => push_reg32(cpu, bus, n, cpu.dsp.y0)?,
        0xB2 => push_reg32(cpu, bus, n, cpu.dsp.y1)?,
        0xF2 => { require_priv(cpu, in_ds)?; push_reg32(cpu, bus, n, cpu.dbr)?; }
        0x03 => { require_priv(cpu, in_ds)?; push_reg32(cpu, bus, n, cpu.sr())?; }
        0x13 => push_reg32(cpu, bus, n, cpu.gbr)?,
        0x23 => { require_priv(cpu, in_ds)?; push_reg32(cpu, bus, n, cpu.vbr)?; }
        0x33 => { require_priv(cpu, in_ds)?; push_reg32(cpu, bus, n, cpu.ssr)?; }
        0x43 => { require_priv(cpu, in_ds)?; push_reg32(cpu, bus, n, cpu.spc)?; }
        0x53 => push_reg32(cpu, bus, n, cpu.dsp.mod_reg)?,
        0x63 => push_reg32(cpu, bus, n, cpu.dsp.rs)?,
        0x73 => push_reg32(cpu, bus, n, cpu.dsp.re)?,
        0x83 | 0x93 | 0xA3 | 0xB3 | 0xC3 | 0xD3 | 0xE3 | 0xF3 => {
            require_priv(cpu, in_ds)?;
            push_reg32(cpu, bus, n, cpu.r_bank[bank])?;
        }
        0x06 => cpu.mach = pop_reg32(cpu, bus, n)?,
        0x16 => cpu.macl = pop_reg32(cpu, bus, n)?,
        0x26 => cpu.pr = pop_reg32(cpu, bus, n)?,
        0x66 => cpu.dsp.dsr = pop_reg32(cpu, bus, n)?,
        0x76 => { let v = pop_reg32(cpu, bus, n)?; set_dsp_a0(cpu, v); }
        0x86 => cpu.dsp.x0 = pop_reg32(cpu, bus, n)?,
        0x96 => cpu.dsp.x1 = pop_reg32(cpu, bus, n)?,
        0xA6 => cpu.dsp.y0 = pop_reg32(cpu, bus, n)?,
        0xB6 => cpu.dsp.y1 = pop_reg32(cpu, bus, n)?,
        0xF6 => { require_priv(cpu, in_ds)?; cpu.dbr = pop_reg32(cpu, bus, n)?; }
        0x07 => { require_priv(cpu, in_ds)?; let v = pop_reg32(cpu, bus, n)?; cpu.set_sr(v); }
        0x17 => cpu.gbr = pop_reg32(cpu, bus, n)?,
        0x27 => { require_priv(cpu, in_ds)?; cpu.vbr = pop_reg32(cpu, bus, n)?; }
        0x37 => { require_priv(cpu, in_ds)?; cpu.ssr = pop_reg32(cpu, bus, n)?; }
        0x47 => { require_priv(cpu, in_ds)?; cpu.spc = pop_reg32(cpu, bus, n)?; }
        0x57 => cpu.dsp.mod_reg = pop_reg32(cpu, bus, n)?,
        0x67 => cpu.dsp.rs = pop_reg32(cpu, bus, n)?,
        0x77 => cpu.dsp.re = pop_reg32(cpu, bus, n)?,
        0x87 | 0x97 | 0xA7 | 0xB7 | 0xC7 | 0xD7 | 0xE7 | 0xF7 => {
            require_priv(cpu, in_ds)?;
            cpu.r_bank[bank] = pop_reg32(cpu, bus, n)?;
        }
        _ => return Err(illegal_exc(in_ds)),
    }
    Ok(())
}

fn exec_4_ld_reg(cpu: &mut Sh7305Cpu, low8: u8, n: usize, bank: usize, in_ds: bool) -> Result<(), CpuException> {
    match low8 {
        0x0A => cpu.mach = cpu.r[n],
        0x1A => cpu.macl = cpu.r[n],
        0x2A => cpu.pr = cpu.r[n],
        0x6A => cpu.dsp.dsr = cpu.r[n],
        0x7A => set_dsp_a0(cpu, cpu.r[n]),
        0x8A => cpu.dsp.x0 = cpu.r[n],
        0x9A => cpu.dsp.x1 = cpu.r[n],
        0xAA => cpu.dsp.y0 = cpu.r[n],
        0xBA => cpu.dsp.y1 = cpu.r[n],
        0xFA => { require_priv(cpu, in_ds)?; cpu.dbr = cpu.r[n]; }
        0x0E => { require_priv(cpu, in_ds)?; cpu.set_sr(cpu.r[n]); }
        0x1E => cpu.gbr = cpu.r[n],
        0x2E => { require_priv(cpu, in_ds)?; cpu.vbr = cpu.r[n]; }
        0x3E => { require_priv(cpu, in_ds)?; cpu.ssr = cpu.r[n]; }
        0x4E => { require_priv(cpu, in_ds)?; cpu.spc = cpu.r[n]; }
        0x5E => cpu.dsp.mod_reg = cpu.r[n],
        0x6E => cpu.dsp.rs = cpu.r[n],
        0x7E => cpu.dsp.re = cpu.r[n],
        0x8E | 0x9E | 0xAE | 0xBE | 0xCE | 0xDE | 0xEE | 0xFE => {
            require_priv(cpu, in_ds)?;
            cpu.r_bank[bank] = cpu.r[n];
        }
        _ => return Err(illegal_exc(in_ds)),
    }
    Ok(())
}

fn exec_4<B: CpuBus>(
    cpu: &mut Sh7305Cpu, bus: &mut B, op: u16, cur_pc: u32, in_ds: bool,
) -> Result<u32, CpuException> {
    let n = ((op >> 8) & 0xF) as usize;
    let m = ((op >> 4) & 0xF) as usize;
    let p = cpu.is_privileged();
    let next = cur_pc.wrapping_add(2);
    match op & 0xF {
        0xC => { alu::shad(cpu, n, m); return Ok(next); }
        0xD => { alu::shld(cpu, n, m); return Ok(next); }
        0xF => {
            let addr_n = cpu.r[n];
            let addr_m = if m == n { addr_n.wrapping_add(2) } else { cpu.r[m] };
            let vn = read16_aligned(bus, addr_n, p)? as i16;
            let vm = read16_aligned(bus, addr_m, p)? as i16;
            cpu.r[n] = cpu.r[n].wrapping_add(2);
            cpu.r[m] = cpu.r[m].wrapping_add(2);
            alu::mac_w_accumulate(cpu, vn, vm);
            return Ok(next);
        }
        0x2 | 0x3 | 0x6 | 0x7 => {
            exec_4_sys_ctrl(cpu, bus, (op & 0xFF) as u8, n, m & 7, in_ds)?;
            return Ok(next);
        }
        0xA | 0xE => {
            exec_4_ld_reg(cpu, (op & 0xFF) as u8, n, m & 7, in_ds)?;
            return Ok(next);
        }
        _ => {}
    }
    match (op & 0xFF) as u8 {
        0x00 => alu::shll(cpu, n),
        0x01 => alu::shlr(cpu, n),
        0x04 => alu::rotl(cpu, n),
        0x05 => alu::rotr(cpu, n),
        0x08 => alu::shll2(cpu, n),
        0x09 => alu::shlr2(cpu, n),
        0x10 => alu::dt(cpu, n),
        0x11 => alu::cmp_pz(cpu, n),
        0x14 => { forbid_delay_slot(in_ds)?; dsp::setrc_reg(cpu, n); }
        0x15 => alu::cmp_pl(cpu, n),
        0x18 => alu::shll8(cpu, n),
        0x19 => alu::shlr8(cpu, n),
        0x20 => alu::shal(cpu, n),
        0x21 => alu::shar(cpu, n),
        0x24 => alu::rotcl(cpu, n),
        0x25 => alu::rotcr(cpu, n),
        0x28 => alu::shll16(cpu, n),
        0x29 => alu::shlr16(cpu, n),
        0x0B => { forbid_delay_slot(in_ds)?; branch::jsr(cpu, n, cur_pc); }
        0x1B => { let v = bus.read8(cpu.r[n], p)?; bus.write8(cpu.r[n], v | 0x80, p)?; cpu.set_t(v == 0); }
        0x2B => { forbid_delay_slot(in_ds)?; branch::jmp(cpu, n, cur_pc); }
        0x8B => alu::clips_b(cpu, n),
        0x9B => alu::clips_w(cpu, n),
        0xCB => alu::clipu_b(cpu, n),
        0xDB => alu::clipu_w(cpu, n),
        0x80 => alu::mulr(cpu, n),
        0xA9 | 0xE9 => {
            let a = cpu.r[n];
            let val = u32::from_be_bytes([
                bus.read8(a, p)?, bus.read8(a.wrapping_add(1), p)?,
                bus.read8(a.wrapping_add(2), p)?, bus.read8(a.wrapping_add(3), p)?,
            ]);
            if (op & 0xFF) == 0xE9 { cpu.r[n] = a.wrapping_add(4); }
            cpu.r[0] = val;
        }
        _ => return Err(illegal_exc(in_ds)),
    }
    Ok(next)
}

fn exec_5<B: CpuBus>(cpu: &mut Sh7305Cpu, bus: &mut B, op: u16, cur_pc: u32) -> Result<u32, CpuException> {
    let n = ((op >> 8) & 0xF) as usize;
    let m = ((op >> 4) & 0xF) as usize;
    let disp = u32::from(op & 0xF) << 2;
    cpu.r[n] = read32_aligned(bus, cpu.r[m].wrapping_add(disp), cpu.is_privileged())?;
    Ok(cur_pc.wrapping_add(2))
}

fn exec_6<B: CpuBus>(cpu: &mut Sh7305Cpu, bus: &mut B, op: u16, cur_pc: u32) -> Result<u32, CpuException> {
    let n = ((op >> 8) & 0xF) as usize;
    let m = ((op >> 4) & 0xF) as usize;
    let p = cpu.is_privileged();
    match op & 0xF {
        0x0 => cpu.r[n] = i32::from(bus.read8(cpu.r[m], p)? as i8) as u32,
        0x1 => cpu.r[n] = i32::from(read16_aligned(bus, cpu.r[m], p)? as i16) as u32,
        0x2 => cpu.r[n] = read32_aligned(bus, cpu.r[m], p)?,
        0x3 => cpu.r[n] = cpu.r[m],
        0x4 => {
            let val = i32::from(bus.read8(cpu.r[m], p)? as i8) as u32;
            if m != n { cpu.r[m] = cpu.r[m].wrapping_add(1); }
            cpu.r[n] = val;
        }
        0x5 => {
            let val = i32::from(read16_aligned(bus, cpu.r[m], p)? as i16) as u32;
            if m != n { cpu.r[m] = cpu.r[m].wrapping_add(2); }
            cpu.r[n] = val;
        }
        0x6 => {
            let val = read32_aligned(bus, cpu.r[m], p)?;
            if m != n { cpu.r[m] = cpu.r[m].wrapping_add(4); }
            cpu.r[n] = val;
        }
        0x7 => alu::not(cpu, n, m),
        0x8 => alu::swap_b(cpu, n, m),
        0x9 => alu::swap_w(cpu, n, m),
        0xA => alu::negc(cpu, n, m),
        0xB => alu::neg(cpu, n, m),
        0xC => alu::extu_b(cpu, n, m),
        0xD => alu::extu_w(cpu, n, m),
        0xE => alu::exts_b(cpu, n, m),
        0xF => alu::exts_w(cpu, n, m),
        _ => unreachable!(),
    }
    Ok(cur_pc.wrapping_add(2))
}

fn exec_8<B: CpuBus>(
    cpu: &mut Sh7305Cpu, bus: &mut B, op: u16, cur_pc: u32, in_ds: bool,
) -> Result<u32, CpuException> {
    let m = ((op >> 4) & 0xF) as usize;
    let disp4 = u32::from(op & 0xF);
    let imm8 = (op & 0xFF) as u8;
    let p = cpu.is_privileged();
    let next = cur_pc.wrapping_add(2);
    match (op >> 8) & 0xF {
        0x0 => { bus.write8(cpu.r[m].wrapping_add(disp4), cpu.r[0] as u8, p)?; Ok(next) }
        0x1 => { write16_aligned(bus, cpu.r[m].wrapping_add(disp4 << 1), cpu.r[0] as u16, p)?; Ok(next) }
        0x2 => { forbid_delay_slot(in_ds)?; dsp::setrc_imm(cpu, imm8); Ok(next) }
        0x4 => { cpu.r[0] = i32::from(bus.read8(cpu.r[m].wrapping_add(disp4), p)? as i8) as u32; Ok(next) }
        0x5 => { cpu.r[0] = i32::from(read16_aligned(bus, cpu.r[m].wrapping_add(disp4 << 1), p)? as i16) as u32; Ok(next) }
        0x8 => { alu::cmp_eq_imm(cpu, imm8); Ok(next) }
        0x9 => { forbid_delay_slot(in_ds)?; Ok(branch::bt(cpu, imm8, cur_pc)) }
        0xB => { forbid_delay_slot(in_ds)?; Ok(branch::bf(cpu, imm8, cur_pc)) }
        0xC => { forbid_delay_slot(in_ds)?; dsp::ldrs(cpu, imm8, cur_pc); Ok(next) }
        0xD => { forbid_delay_slot(in_ds)?; branch::bt_s(cpu, imm8, cur_pc); Ok(next) }
        0xE => { forbid_delay_slot(in_ds)?; dsp::ldre(cpu, imm8, cur_pc); Ok(next) }
        0xF => { forbid_delay_slot(in_ds)?; branch::bf_s(cpu, imm8, cur_pc); Ok(next) }
        _ => Err(illegal_exc(in_ds)),
    }
}

fn exec_9<B: CpuBus>(
    cpu: &mut Sh7305Cpu, bus: &mut B, op: u16, cur_pc: u32, in_ds: bool,
) -> Result<u32, CpuException> {
    forbid_delay_slot(in_ds)?;
    let n = ((op >> 8) & 0xF) as usize;
    let addr = cur_pc.wrapping_add(4).wrapping_add(u32::from(op & 0xFF) << 1);
    cpu.r[n] = i32::from(read16_aligned(bus, addr, cpu.is_privileged())? as i16) as u32;
    Ok(cur_pc.wrapping_add(2))
}

fn exec_c<B: CpuBus>(
    cpu: &mut Sh7305Cpu, bus: &mut B, op: u16, cur_pc: u32, in_ds: bool,
) -> Result<u32, CpuException> {
    let imm8 = (op & 0xFF) as u8;
    let imm = u32::from(imm8);
    let p = cpu.is_privileged();
    match (op >> 8) & 0xF {
        0x0 => bus.write8(cpu.gbr.wrapping_add(imm), cpu.r[0] as u8, p)?,
        0x1 => write16_aligned(bus, cpu.gbr.wrapping_add(imm << 1), cpu.r[0] as u16, p)?,
        0x2 => write32_aligned(bus, cpu.gbr.wrapping_add(imm << 2), cpu.r[0], p)?,
        0x3 => { forbid_delay_slot(in_ds)?; return Err(CpuException::trapa(imm8)); }
        0x4 => cpu.r[0] = i32::from(bus.read8(cpu.gbr.wrapping_add(imm), p)? as i8) as u32,
        0x5 => cpu.r[0] = i32::from(read16_aligned(bus, cpu.gbr.wrapping_add(imm << 1), p)? as i16) as u32,
        0x6 => cpu.r[0] = read32_aligned(bus, cpu.gbr.wrapping_add(imm << 2), p)?,
        0x7 => { forbid_delay_slot(in_ds)?; cpu.r[0] = (cur_pc & !3).wrapping_add(4).wrapping_add(imm << 2); }
        0x8 => alu::tst_imm(cpu, imm8),
        0x9 => alu::and_imm(cpu, imm8),
        0xA => alu::xor_imm(cpu, imm8),
        0xB => alu::or_imm(cpu, imm8),
        0xC => { let v = bus.read8(cpu.gbr.wrapping_add(cpu.r[0]), p)?; cpu.set_t((v & imm8) == 0); }
        0xD => { let a = cpu.gbr.wrapping_add(cpu.r[0]); let v = bus.read8(a, p)?; bus.write8(a, v & imm8, p)?; }
        0xE => { let a = cpu.gbr.wrapping_add(cpu.r[0]); let v = bus.read8(a, p)?; bus.write8(a, v ^ imm8, p)?; }
        0xF => { let a = cpu.gbr.wrapping_add(cpu.r[0]); let v = bus.read8(a, p)?; bus.write8(a, v | imm8, p)?; }
        _ => unreachable!(),
    }
    Ok(cur_pc.wrapping_add(2))
}

fn exec_d<B: CpuBus>(
    cpu: &mut Sh7305Cpu, bus: &mut B, op: u16, cur_pc: u32, in_ds: bool,
) -> Result<u32, CpuException> {
    forbid_delay_slot(in_ds)?;
    let n = ((op >> 8) & 0xF) as usize;
    let addr = (cur_pc & !3).wrapping_add(4).wrapping_add(u32::from(op & 0xFF) << 2);
    cpu.r[n] = read32_aligned(bus, addr, cpu.is_privileged())?;
    Ok(cur_pc.wrapping_add(2))
}

#[cfg(test)]
mod tests {
    use super::super::{CpuBus, PowerMode, Sh7305Cpu, SR_DSP, SR_MD, SR_RB, SR_S};
    use crate::error::CpuException;

    struct TestBus {
        mem: Vec<u8>,
        base: u32,
        last_expevt: u32,
        last_tra: u32,
        ldtlb_count: u32,
        synco_count: u32,
    }
    impl TestBus {
        fn new(base: u32, size: usize) -> Self {
            Self { mem: vec![0; size], base, last_expevt: 0, last_tra: 0, ldtlb_count: 0, synco_count: 0 }
        }
        fn put16(&mut self, a: u32, v: u16) {
            let o = a.wrapping_sub(self.base) as usize;
            self.mem[o..o + 2].copy_from_slice(&v.to_be_bytes());
        }
        fn put32(&mut self, a: u32, v: u32) {
            let o = a.wrapping_sub(self.base) as usize;
            self.mem[o..o + 4].copy_from_slice(&v.to_be_bytes());
        }
    }
    impl CpuBus for TestBus {
        fn fetch16(&mut self, va: u32, p: bool) -> Result<u16, CpuException> { self.read16(va, p) }
        fn read8(&mut self, va: u32, _: bool) -> Result<u8, CpuException> { Ok(self.mem[va.wrapping_sub(self.base) as usize]) }
        fn read16(&mut self, va: u32, _: bool) -> Result<u16, CpuException> {
            let o = va.wrapping_sub(self.base) as usize;
            Ok(u16::from_be_bytes([self.mem[o], self.mem[o + 1]]))
        }
        fn read32(&mut self, va: u32, _: bool) -> Result<u32, CpuException> {
            let o = va.wrapping_sub(self.base) as usize;
            Ok(u32::from_be_bytes([self.mem[o], self.mem[o + 1], self.mem[o + 2], self.mem[o + 3]]))
        }
        fn write8(&mut self, va: u32, v: u8, _: bool) -> Result<(), CpuException> {
            self.mem[va.wrapping_sub(self.base) as usize] = v;
            Ok(())
        }
        fn write16(&mut self, va: u32, v: u16, _: bool) -> Result<(), CpuException> {
            let o = va.wrapping_sub(self.base) as usize;
            self.mem[o..o + 2].copy_from_slice(&v.to_be_bytes());
            Ok(())
        }
        fn write32(&mut self, va: u32, v: u32, _: bool) -> Result<(), CpuException> {
            let o = va.wrapping_sub(self.base) as usize;
            self.mem[o..o + 4].copy_from_slice(&v.to_be_bytes());
            Ok(())
        }
        fn ldtlb(&mut self) { self.ldtlb_count += 1; }
        fn pref(&mut self, _: u32, _: bool) -> Result<(), CpuException> { Ok(()) }
        fn synco(&mut self) { self.synco_count += 1; }
        fn record_exception(&mut self, e: CpuException) {
            self.last_expevt = e.expevt;
            if let Some(t) = e.tra { self.last_tra = t; }
        }
        fn record_interrupt(&mut self, _: u32) {}
    }

    #[test]
    fn sh7305_branches_trapa_div1_repeat_dsp_movua_llsc() {
        let mut cpu = Sh7305Cpu::new();
        let mut bus = TestBus::new(0xA000_0000, 4096);
        cpu.vbr = 0xA000_0800;
        // Delay slot + TRAPA + bank swap + RTE
        for &(a, v) in &[
            (0xA000_0000, 0xE10A), (0xA000_0002, 0xA002), (0xA000_0004, 0x7105),
            (0xA000_000A, 0xC320), (0xA000_0900, 0xE207), (0xA000_0902, 0x002B), (0xA000_0904, 0x0009),
        ] { bus.put16(a, v); }
        cpu.set_sr(cpu.sr() & !SR_RB);
        cpu.r[2] = 42;
        for _ in 0..3 { cpu.step(&mut bus); }
        assert_eq!((cpu.r[1], cpu.pc), (15, 0xA000_000A));
        cpu.step(&mut bus);
        assert_eq!((bus.last_expevt, bus.last_tra, cpu.spc), (CpuException::TRAPA, 0x80, 0xA000_000C));
        for _ in 0..3 { cpu.step(&mut bus); }
        assert_eq!((cpu.pc, cpu.r[2], cpu.r_bank[2]), (0xA000_000C, 42, 7));

        // Slot illegal
        cpu.pc = 0xA000_0100;
        bus.put16(0xA000_0100, 0xA001);
        bus.put16(0xA000_0102, 0x000B);
        cpu.step(&mut bus);
        cpu.step(&mut bus);
        assert_eq!((bus.last_expevt, cpu.spc), (CpuException::SLOT_ILLEGAL_INSN, 0xA000_0100));

        // Real SH-4A 32/16 unsigned DIV1: 100 / 7 = 14 (dividend in R1 unshifted, divisor in R2 << 16)
        cpu.pc = 0xA000_0200;
        cpu.r[1] = 100;
        cpu.r[2] = 7 << 16;
        bus.put16(0xA000_0200, 0x0019);
        for i in 0..16u32 { bus.put16(0xA000_0202 + i * 2, 0x3124); }
        bus.put16(0xA000_0222, 0x4124);
        for _ in 0..18 { cpu.step(&mut bus); }
        assert_eq!(cpu.r[1] & 0xFFFF, 14);

        // Repeat loop + no-FPU 0xF000 trap
        cpu.pc = 0xA000_0300;
        for &(a, v) in &[
            (0xA000_0300, 0x8C02), (0xA000_0302, 0x8E01), (0xA000_0304, 0x8205),
            (0xA000_0306, 0xE100), (0xA000_0308, 0x7103), (0xA000_030A, 0xF000),
        ] { bus.put16(a, v); }
        for _ in 0..9 { cpu.step(&mut bus); }
        assert_eq!(cpu.r[1], 15);
        cpu.step(&mut bus);
        assert_eq!(bus.last_expevt, CpuException::ILLEGAL_INSN);

        // DSP PADD (both standard 0xB107 and compact 0xB070), PSUB, PCLR, PMULS, MOVS, MOVX/MOVY
        cpu.pc = 0xA000_0400;
        cpu.set_sr(cpu.sr() | SR_DSP);
        cpu.dsp.x0 = 1000;
        cpu.dsp.y0 = 234;
        bus.put16(0xA000_0400, 0xF800); bus.put16(0xA000_0402, 0xB070);
        bus.put16(0xA000_0404, 0xF800); bus.put16(0xA000_0406, 0xB107);
        bus.put16(0xA000_0408, 0xF800); bus.put16(0xA000_040A, 0xA105);
        bus.put16(0xA000_040C, 0xF800); bus.put16(0xA000_040E, 0x8D07);
        cpu.step(&mut bus); assert_eq!(cpu.dsp.a0, 1234);
        cpu.dsp.x0 = 500; cpu.dsp.y0 = 200;
        cpu.step(&mut bus); assert_eq!(cpu.dsp.a0, 700);
        cpu.step(&mut bus); assert_eq!(cpu.dsp.a1, 300);
        cpu.step(&mut bus); assert_eq!(cpu.dsp.a0, 0);

        // MOVUA.L + MOVLI.L + MOVCO.L
        bus.put32(0xA000_0500, 0x1122_3344);
        bus.put32(0xA000_0504, 0x5566_7788);
        cpu.pc = 0xA000_0410;
        cpu.r[1] = 0xA000_0501;
        cpu.r[2] = 0xA000_0500;
        for &(a, v) in &[(0xA000_0410, 0x41E9), (0xA000_0412, 0x0263), (0xA000_0414, 0x7001), (0xA000_0416, 0x0273)] {
            bus.put16(a, v);
        }
        cpu.step(&mut bus);
        assert_eq!((cpu.r[0], cpu.r[1]), (0x2233_4455, 0xA000_0505));
        for _ in 0..3 { cpu.step(&mut bus); }
        assert!(cpu.t_bit());
        assert_eq!(bus.read32(0xA000_0500, true).unwrap(), 0x1122_3345);
    }

    #[test]
    fn sh7305_full_isa_edge_cases() {
        let mut cpu = Sh7305Cpu::new();
        let mut bus = TestBus::new(0xA000_0000, 4096);
        cpu.vbr = 0xA000_0800;

        bus.put32(0xA000_0600, 0xDEAD_BEEF);
        cpu.r[3] = 0xA000_0600;
        cpu.pc = 0xA000_0000;
        bus.put16(0xA000_0000, 0x6336); // MOV.L @R3+, R3 (m == n, no clobber)
        cpu.step(&mut bus);
        assert_eq!(cpu.r[3], 0xDEAD_BEEF);

        bus.put32(0xA000_0008, 0xCAFE_BABE);
        bus.put16(0xA000_0002, 0xD401); // MOV.L @(1*4, PC), R4 from 2-byte aligned PC
        cpu.step(&mut bus);
        assert_eq!(cpu.r[4], 0xCAFE_BABE);

        cpu.r[0] = 7;
        cpu.r[1] = 0x8000_0000;
        cpu.r[2] = (-32i32) as u32;
        cpu.r[3] = 200;
        cpu.r[4] = (-50000i32) as u32;
        cpu.r[5] = 0x1_0000;
        cpu.r[6] = 6;
        let ops: &[u16] = &[0x412C, 0x412D, 0x438B, 0x449B, 0x45DB, 0x4680, 0x00AB, 0x0038];
        cpu.pc = 0xA000_0020;
        for (i, &op) in ops.iter().enumerate() { bus.put16(0xA000_0020 + (i as u32) * 2, op); }
        for _ in 0..ops.len() { cpu.step(&mut bus); }
        assert_eq!((cpu.r[1], cpu.r[3], cpu.r[4] as i32, cpu.r[5], cpu.r[6]), (0, 127, -32768, 0xFFFF, 42));
        assert_eq!((bus.synco_count, bus.ldtlb_count), (1, 1));

        cpu.set_sr(cpu.sr() | SR_S);
        cpu.mach = 0x0000_7FFF;
        cpu.macl = 0xFFFF_FFF0;
        bus.put32(0xA000_0620, 1000);
        bus.put32(0xA000_0624, 1000);
        cpu.r[7] = 0xA000_0620;
        cpu.pc = 0xA000_0040;
        bus.put16(0xA000_0040, 0x077F); // MAC.L @R7+, @R7+ saturated 48-bit
        cpu.step(&mut bus);
        assert_eq!((cpu.mach, cpu.macl, cpu.r[7]), (0x0000_7FFF, 0xFFFF_FFFF, 0xA000_0628));

        cpu.set_sr(cpu.sr() | SR_DSP);
        bus.put32(0xA000_0640, 0x4000_0000);
        bus.put32(0xA000_0644, 0x4000_0000);
        cpu.r[4] = 0xA000_0640;
        cpu.r[6] = 0xA000_0644;
        cpu.pc = 0xA000_0050;
        bus.put16(0xA000_0050, 0xF48A); // MOVS.L @R4+, X0
        bus.put16(0xA000_0052, 0xF802); // MOVY.W @R6+, Y0 + PMULS X0, Y0, M0
        bus.put16(0xA000_0054, 0x4000);
        cpu.step(&mut bus);
        assert_eq!((cpu.dsp.x0, cpu.r[4]), (0x4000_0000, 0xA000_0644));
        cpu.dsp.y0 = 0x4000_0000;
        cpu.step(&mut bus);
        assert_eq!((cpu.dsp.m0, cpu.r[6]), (0x2000_0000, 0xA000_0646));

        cpu.set_sr(cpu.sr() & !SR_MD);
        cpu.pc = 0xA000_0060;
        bus.put16(0xA000_0060, 0x0002); // STC SR, R0 in user mode -> ILLEGAL_INSN
        cpu.step(&mut bus);
        assert_eq!(bus.last_expevt, CpuException::ILLEGAL_INSN);

        cpu.pc = 0xA000_0070;
        bus.put16(0xA000_0070, 0x001B); // SLEEP
        cpu.step(&mut bus);
        assert_eq!((cpu.power_mode, cpu.pc), (PowerMode::Sleep, 0xA000_0072));
        cpu.step(&mut bus);
        assert_eq!(cpu.pc, 0xA000_0072);
    }
}
