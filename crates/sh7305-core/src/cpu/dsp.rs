use crate::error::CpuException;

use super::{CpuBus, DspState, Sh7305Cpu};

const DSR_DC: u32 = 1 << 0;
const DSR_CS_SHIFT: u32 = 1;
const DSR_CS_MASK: u32 = 0x7 << 1;
const DSR_GT: u32 = 1 << 4;
const DSR_Z: u32 = 1 << 5;
const DSR_N: u32 = 1 << 6;
const DSR_V: u32 = 1 << 7;

pub fn setrc_imm(cpu: &mut Sh7305Cpu, imm: u8) {
    cpu.set_repeat_count(u16::from(imm));
}

pub fn setrc_reg(cpu: &mut Sh7305Cpu, rn: usize) {
    cpu.set_repeat_count((cpu.r[rn] & 0x0FFF) as u16);
}

pub fn ldrs(cpu: &mut Sh7305Cpu, disp8: u8, cur_pc: u32) {
    cpu.dsp.rs = cur_pc.wrapping_add(4).wrapping_add(u32::from(disp8) << 1);
}

pub fn ldre(cpu: &mut Sh7305Cpu, disp8: u8, cur_pc: u32) {
    cpu.dsp.re = cur_pc.wrapping_add(4).wrapping_add(u32::from(disp8) << 1);
}

fn sign_ext_guard(val: u32) -> u8 {
    if (val as i32) < 0 { 0xFF } else { 0x00 }
}

fn read_dsp_reg(dsp: &DspState, code: u8) -> Option<u32> {
    match code {
        0x4 | 0xD => Some(i32::from(dsp.a1g as i8) as u32),
        0x5 => Some(dsp.a1),
        0x7 => Some(dsp.a0),
        0x8 => Some(dsp.x0),
        0x9 => Some(dsp.x1),
        0xA => Some(dsp.y0),
        0xB => Some(dsp.y1),
        0xC => Some(dsp.m0),
        0xE => Some(dsp.m1),
        0xF => Some(i32::from(dsp.a0g as i8) as u32),
        _ => None,
    }
}

fn write_dsp_reg(dsp: &mut DspState, code: u8, val: u32) -> bool {
    match code {
        0x4 | 0xD => dsp.a1g = val as u8,
        0x5 => { dsp.a1 = val; dsp.a1g = sign_ext_guard(val); }
        0x7 => { dsp.a0 = val; dsp.a0g = sign_ext_guard(val); }
        0x8 => dsp.x0 = val,
        0x9 => dsp.x1 = val,
        0xA => dsp.y0 = val,
        0xB => dsp.y1 = val,
        0xC => dsp.m0 = val,
        0xE => dsp.m1 = val,
        0xF => dsp.a0g = val as u8,
        _ => return false,
    }
    true
}

fn read_sx(dsp: &DspState, idx: u8) -> i64 {
    match idx & 3 {
        0 => i64::from(dsp.x0 as i32),
        1 => i64::from(dsp.x1 as i32),
        2 => (i64::from(dsp.a0g as i8) << 32) | i64::from(dsp.a0),
        _ => (i64::from(dsp.a1g as i8) << 32) | i64::from(dsp.a1),
    }
}

fn read_sy(dsp: &DspState, idx: u8) -> i64 {
    match idx & 3 {
        0 => i64::from(dsp.y0 as i32),
        1 => i64::from(dsp.y1 as i32),
        2 => i64::from(dsp.m0 as i32),
        _ => i64::from(dsp.m1 as i32),
    }
}

fn write_alu_result(dsp: &mut DspState, dz: u8, val40: i64) -> bool {
    let low32 = val40 as u32;
    let guard = ((val40 >> 32) & 0xFF) as u8;
    match dz {
        0x5 => { dsp.a1 = low32; dsp.a1g = guard; }
        0x7 => { dsp.a0 = low32; dsp.a0g = guard; }
        0x8 => dsp.x0 = low32,
        0x9 => dsp.x1 = low32,
        0xA => dsp.y0 = low32,
        0xB => dsp.y1 = low32,
        0xC => dsp.m0 = low32,
        0xE => dsp.m1 = low32,
        _ => return false,
    }
    true
}

fn update_dsr_flags(dsp: &mut DspState, res40: i64, overflow: bool) {
    let masked = (res40 << 24) >> 24;
    let (z, n, gt) = (masked == 0, masked < 0, masked > 0);
    let mut dsr = dsp.dsr & !(DSR_GT | DSR_Z | DSR_N | DSR_V | DSR_DC);
    if gt { dsr |= DSR_GT; }
    if z { dsr |= DSR_Z; }
    if n { dsr |= DSR_N; }
    if overflow { dsr |= DSR_V; }
    let dc = match (dsr & DSR_CS_MASK) >> DSR_CS_SHIFT {
        0 => false,
        1 => !gt && !z,
        2 => z,
        3 => !gt,
        4 => gt,
        5 => !z,
        6 => gt || z,
        _ => overflow,
    };
    if dc { dsr |= DSR_DC; }
    dsp.dsr = dsr;
}

fn eval_cond(dsr: u32, cc: u8) -> bool {
    match cc & 3 {
        1 => true,
        2 => (dsr & DSR_DC) != 0,
        3 => (dsr & DSR_DC) == 0,
        _ => false,
    }
}

fn read_mul_se(dsp: &DspState, idx: u8) -> u32 {
    match idx & 3 { 0 => dsp.x0, 1 => dsp.x1, 2 => dsp.y0, _ => dsp.a0 }
}

fn read_mul_sf(dsp: &DspState, idx: u8) -> u32 {
    match idx & 3 { 0 => dsp.y0, 1 => dsp.y1, 2 => dsp.x0, _ => dsp.a1 }
}

fn write_mul_dg(dsp: &mut DspState, idx: u8, val: u32) {
    match idx & 3 {
        0 => dsp.m0 = val,
        1 => dsp.m1 = val,
        2 => { dsp.a0 = val; dsp.a0g = sign_ext_guard(val); }
        _ => { dsp.a1 = val; dsp.a1g = sign_ext_guard(val); }
    }
}

fn compute_pmuls(se: u32, sf: u32) -> u32 {
    let a = i32::from((se >> 16) as i16);
    let b = i32::from((sf >> 16) as i16);
    if a == -32768 && b == -32768 { 0x7FFF_FFFF } else { (a.wrapping_mul(b) << 1) as u32 }
}

fn read16_a<B: CpuBus>(bus: &mut B, va: u32, p: bool) -> Result<u16, CpuException> {
    if (va & 1) != 0 { Err(CpuException::addr_error(false, va)) } else { bus.read16(va, p) }
}
fn read32_a<B: CpuBus>(bus: &mut B, va: u32, p: bool) -> Result<u32, CpuException> {
    if (va & 3) != 0 { Err(CpuException::addr_error(false, va)) } else { bus.read32(va, p) }
}
fn write16_a<B: CpuBus>(bus: &mut B, va: u32, v: u16, p: bool) -> Result<(), CpuException> {
    if (va & 1) != 0 { Err(CpuException::addr_error(true, va)) } else { bus.write16(va, v, p) }
}
fn write32_a<B: CpuBus>(bus: &mut B, va: u32, v: u32, p: bool) -> Result<(), CpuException> {
    if (va & 3) != 0 { Err(CpuException::addr_error(true, va)) } else { bus.write32(va, v, p) }
}

fn execute_movs<B: CpuBus>(cpu: &mut Sh7305Cpu, bus: &mut B, op: u16, in_ds: bool) -> Result<(), CpuException> {
    const AS_REGS: [usize; 4] = [4, 5, 2, 3];
    let as_reg = AS_REGS[((op >> 8) & 3) as usize];
    let ds = ((op >> 4) & 0xF) as u8;
    let is_long = (op & 0x8) != 0;
    let is_store = (op & 0x4) != 0;
    let size: u32 = if is_long { 4 } else { 2 };
    let priv_mode = cpu.is_privileged();
    let (eff_addr, next_as) = match op & 0x3 {
        0 => { let a = cpu.r[as_reg].wrapping_sub(size); (a, a) }
        1 => (cpu.r[as_reg], cpu.r[as_reg]),
        2 => (cpu.r[as_reg], cpu.r[as_reg].wrapping_add(size)),
        _ => (cpu.r[as_reg], cpu.r[as_reg].wrapping_add(cpu.r[8])),
    };
    let ill = || CpuException::general(if in_ds { CpuException::SLOT_ILLEGAL_INSN } else { CpuException::ILLEGAL_INSN });
    if is_store {
        let val = read_dsp_reg(&cpu.dsp, ds).ok_or_else(ill)?;
        if is_long {
            write32_a(bus, eff_addr, val, priv_mode)?;
        } else {
            let word = if matches!(ds, 0x4 | 0xD | 0xF) { (val & 0xFFFF) as u16 } else { (val >> 16) as u16 };
            write16_a(bus, eff_addr, word, priv_mode)?;
        }
    } else {
        if read_dsp_reg(&cpu.dsp, ds).is_none() { return Err(ill()); }
        let loaded = if is_long {
            read32_a(bus, eff_addr, priv_mode)?
        } else {
            let w = read16_a(bus, eff_addr, priv_mode)?;
            if matches!(ds, 0x4 | 0xD | 0xF) { i32::from(w as i8) as u32 } else { u32::from(w) << 16 }
        };
        write_dsp_reg(&mut cpu.dsp, ds, loaded);
    }
    cpu.r[as_reg] = next_as;
    Ok(())
}

fn execute_xy_transfers<B: CpuBus>(
    cpu: &Sh7305Cpu,
    bus: &mut B,
    word1: u16,
    old_dsp: &DspState,
    next_dsp: &mut DspState,
) -> Result<(Option<(usize, u32)>, Option<(usize, u32)>), CpuException> {
    let p = cpu.is_privileged();
    let is_long = (word1 & 0x0400) != 0;
    let step: u32 = if is_long { 4 } else { 2 };
    let ax_reg = if (word1 & 0x0200) != 0 { 5 } else { 4 };
    let ay_reg = if (word1 & 0x0100) != 0 { 7 } else { 6 };
    let dx_sel = (word1 & 0x0080) != 0;
    let dy_sel = (word1 & 0x0040) != 0;
    let wx_store = (word1 & 0x0020) != 0;
    let wy_store = (word1 & 0x0010) != 0;
    let mx = ((word1 >> 2) & 0x3) as u8;
    let my = (word1 & 0x3) as u8;

    let ax_upd = if mx != 0 {
        let addr = cpu.r[ax_reg];
        if wx_store {
            let v = if dx_sel { old_dsp.a1 } else { old_dsp.a0 };
            if is_long { write32_a(bus, addr, v, p)?; } else { write16_a(bus, addr, (v >> 16) as u16, p)?; }
        } else {
            let v = if is_long { read32_a(bus, addr, p)? } else { u32::from(read16_a(bus, addr, p)?) << 16 };
            if dx_sel { next_dsp.x1 = v; } else { next_dsp.x0 = v; }
        }
        match mx { 1 => None, 2 => Some((ax_reg, addr.wrapping_add(step))), _ => Some((ax_reg, addr.wrapping_add(cpu.r[8]))) }
    } else { None };

    let ay_upd = if my != 0 {
        let addr = cpu.r[ay_reg];
        if wy_store {
            let v = if dy_sel { old_dsp.a1 } else { old_dsp.a0 };
            if is_long { write32_a(bus, addr, v, p)?; } else { write16_a(bus, addr, (v >> 16) as u16, p)?; }
        } else {
            let v = if is_long { read32_a(bus, addr, p)? } else { u32::from(read16_a(bus, addr, p)?) << 16 };
            if dy_sel { next_dsp.y1 = v; } else { next_dsp.y0 = v; }
        }
        match my { 1 => None, 2 => Some((ay_reg, addr.wrapping_add(step))), _ => Some((ay_reg, addr.wrapping_add(cpu.r[9]))) }
    } else { None };

    Ok((ax_upd, ay_upd))
}

fn execute_dsp_alu(word2: u16, old_dsp: &DspState, next_dsp: &mut DspState) {
    if word2 == 0x0000 { return; }
    let top2 = (word2 >> 14) & 3;
    if top2 == 0b01 {
        let sub = (word2 >> 12) & 0xF;
        let se = read_mul_se(old_dsp, ((word2 >> 10) & 3) as u8);
        let sf = read_mul_sf(old_dsp, ((word2 >> 8) & 3) as u8);
        write_mul_dg(next_dsp, ((word2 >> 2) & 3) as u8, compute_pmuls(se, sf));
        if sub == 0x6 || sub == 0x7 {
            let sx = read_sx(old_dsp, ((word2 >> 6) & 3) as u8);
            let sy = read_sy(old_dsp, ((word2 >> 4) & 3) as u8);
            let du = match word2 & 3 { 0 => 0xC, 1 => 0xE, 2 => 0x7, _ => 0x5 };
            let res = if sub == 0x7 { sx.wrapping_add(sy) } else { sx.wrapping_sub(sy) };
            let ovf = !(-(1i64 << 39)..(1i64 << 39)).contains(&res);
            write_alu_result(next_dsp, du, res);
            update_dsr_flags(next_dsp, res, ovf);
        }
        return;
    }
    if top2 < 0b10 { return; }
    let op6 = ((word2 >> 10) & 0x3F) as u8;
    let cc = ((word2 >> 8) & 3) as u8;
    let sx_idx = ((word2 >> 6) & 3) as u8;
    let sy_idx = ((word2 >> 4) & 3) as u8;
    let dz = (word2 & 0xF) as u8;
    let commit = |next: &mut DspState, reg: u8, res: i64, check_ovf: bool| {
        let ovf = check_ovf && !(-(1i64 << 39)..(1i64 << 39)).contains(&res);
        if write_alu_result(next, reg, res) { update_dsr_flags(next, res, ovf); }
    };
    match op6 {
        0b101100 => {
            if cc == 0 && dz == 0 {
                let alt_dz = ((word2 >> 4) & 0xF) as u8;
                commit(next_dsp, alt_dz, read_sx(old_dsp, 0).wrapping_add(read_sy(old_dsp, 0)), true);
            } else if cc == 0 {
                let c = i64::from(u32::from((old_dsp.dsr & DSR_DC) != 0));
                commit(next_dsp, dz, read_sx(old_dsp, sx_idx).wrapping_add(read_sy(old_dsp, sy_idx)).wrapping_add(c), true);
            } else if eval_cond(old_dsp.dsr, cc) {
                commit(next_dsp, dz, read_sx(old_dsp, sx_idx).wrapping_add(read_sy(old_dsp, sy_idx)), true);
            }
        }
        0b101000 => {
            if cc == 0 && dz == 0 {
                let alt_dz = ((word2 >> 4) & 0xF) as u8;
                commit(next_dsp, alt_dz, read_sx(old_dsp, 0).wrapping_sub(read_sy(old_dsp, 0)), true);
            } else if cc == 0 {
                let b = i64::from(u32::from((old_dsp.dsr & DSR_DC) != 0));
                commit(next_dsp, dz, read_sx(old_dsp, sx_idx).wrapping_sub(read_sy(old_dsp, sy_idx)).wrapping_sub(b), true);
            } else if eval_cond(old_dsp.dsr, cc) {
                commit(next_dsp, dz, read_sx(old_dsp, sx_idx).wrapping_sub(read_sy(old_dsp, sy_idx)), true);
            }
        }
        0b100001 if eval_cond(old_dsp.dsr, cc) => commit(next_dsp, dz, read_sy(old_dsp, sy_idx).wrapping_sub(read_sx(old_dsp, sx_idx)), true),
        0b100011 if eval_cond(old_dsp.dsr, cc) => commit(next_dsp, dz, 0, false),
        0b100100 if eval_cond(old_dsp.dsr, cc) => commit(next_dsp, dz, read_sx(old_dsp, sx_idx) & read_sy(old_dsp, sy_idx), false),
        0b100101 if eval_cond(old_dsp.dsr, cc) => commit(next_dsp, dz, read_sx(old_dsp, sx_idx) ^ read_sy(old_dsp, sy_idx), false),
        0b100110 if eval_cond(old_dsp.dsr, cc) => commit(next_dsp, dz, read_sx(old_dsp, sx_idx) | read_sy(old_dsp, sy_idx), false),
        0b101010 if eval_cond(old_dsp.dsr, cc) => commit(next_dsp, dz, read_sx(old_dsp, sx_idx).wrapping_abs(), false),
        0b110010 if eval_cond(old_dsp.dsr, cc) => commit(next_dsp, dz, read_sx(old_dsp, sx_idx).wrapping_neg(), false),
        0b110110 if eval_cond(old_dsp.dsr, cc) => commit(next_dsp, dz, read_sx(old_dsp, sx_idx), false),
        _ => {}
    }
}

pub fn execute_f_group<B: CpuBus>(
    cpu: &mut Sh7305Cpu, bus: &mut B, op: u16, cur_pc: u32, in_ds: bool,
) -> Result<u32, CpuException> {
    if !cpu.dsp_enabled() || op < 0xF400 {
        return Err(CpuException::general(if in_ds {
            CpuException::SLOT_ILLEGAL_INSN
        } else {
            CpuException::ILLEGAL_INSN
        }));
    }
    if op < 0xF800 {
        execute_movs(cpu, bus, op, in_ds)?;
        return Ok(cur_pc.wrapping_add(2));
    }
    if in_ds {
        return Err(CpuException::general(CpuException::SLOT_ILLEGAL_INSN));
    }
    let word2 = bus.fetch16(cur_pc.wrapping_add(2), cpu.is_privileged())?;
    let old_dsp = cpu.dsp.clone();
    let mut next_dsp = old_dsp.clone();
    let (ax_upd, ay_upd) = execute_xy_transfers(cpu, bus, op, &old_dsp, &mut next_dsp)?;
    execute_dsp_alu(word2, &old_dsp, &mut next_dsp);
    cpu.dsp = next_dsp;
    if let Some((reg, val)) = ax_upd { cpu.r[reg] = val; }
    if let Some((reg, val)) = ay_upd { cpu.r[reg] = val; }
    Ok(cur_pc.wrapping_add(4))
}
