use super::Sh7305Cpu;

#[inline]
pub fn add(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    cpu.r[rn] = cpu.r[rn].wrapping_add(cpu.r[rm]);
}

#[inline]
pub fn add_imm(cpu: &mut Sh7305Cpu, rn: usize, imm: u8) {
    cpu.r[rn] = cpu.r[rn].wrapping_add((imm as i8 as i32) as u32);
}

#[inline]
pub fn addc(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    let tmp0 = cpu.r[rn];
    let tmp1 = tmp0.wrapping_add(cpu.r[rm]);
    let res = tmp1.wrapping_add(u32::from(cpu.t_bit()));
    cpu.r[rn] = res;
    cpu.set_t((tmp0 > tmp1) || (tmp1 > res));
}

#[inline]
pub fn addv(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    let (res, overflow) = (cpu.r[rn] as i32).overflowing_add(cpu.r[rm] as i32);
    cpu.r[rn] = res as u32;
    cpu.set_t(overflow);
}

#[inline]
pub fn sub(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    cpu.r[rn] = cpu.r[rn].wrapping_sub(cpu.r[rm]);
}

#[inline]
pub fn subc(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    let tmp0 = cpu.r[rn];
    let tmp1 = tmp0.wrapping_sub(cpu.r[rm]);
    let res = tmp1.wrapping_sub(u32::from(cpu.t_bit()));
    cpu.r[rn] = res;
    cpu.set_t((tmp0 < tmp1) || (tmp1 < res));
}

#[inline]
pub fn subv(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    let (res, overflow) = (cpu.r[rn] as i32).overflowing_sub(cpu.r[rm] as i32);
    cpu.r[rn] = res as u32;
    cpu.set_t(overflow);
}

#[inline]
pub fn neg(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    cpu.r[rn] = 0u32.wrapping_sub(cpu.r[rm]);
}

#[inline]
pub fn negc(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    let temp = 0u32.wrapping_sub(cpu.r[rm]);
    let res = temp.wrapping_sub(u32::from(cpu.t_bit()));
    cpu.r[rn] = res;
    cpu.set_t((0 < temp) || (temp < res));
}

#[inline]
pub fn dt(cpu: &mut Sh7305Cpu, rn: usize) {
    let val = cpu.r[rn].wrapping_sub(1);
    cpu.r[rn] = val;
    cpu.set_t(val == 0);
}

#[inline]
pub fn cmp_eq(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    cpu.set_t(cpu.r[rn] == cpu.r[rm]);
}

#[inline]
pub fn cmp_eq_imm(cpu: &mut Sh7305Cpu, imm: u8) {
    cpu.set_t(cpu.r[0] == (imm as i8 as i32) as u32);
}

#[inline]
pub fn cmp_hs(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    cpu.set_t(cpu.r[rn] >= cpu.r[rm]);
}

#[inline]
pub fn cmp_ge(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    cpu.set_t((cpu.r[rn] as i32) >= (cpu.r[rm] as i32));
}

#[inline]
pub fn cmp_hi(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    cpu.set_t(cpu.r[rn] > cpu.r[rm]);
}

#[inline]
pub fn cmp_gt(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    cpu.set_t((cpu.r[rn] as i32) > (cpu.r[rm] as i32));
}

#[inline]
pub fn cmp_pz(cpu: &mut Sh7305Cpu, rn: usize) {
    cpu.set_t((cpu.r[rn] as i32) >= 0);
}

#[inline]
pub fn cmp_pl(cpu: &mut Sh7305Cpu, rn: usize) {
    cpu.set_t((cpu.r[rn] as i32) > 0);
}

#[inline]
pub fn cmp_str(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    let diff = cpu.r[rn] ^ cpu.r[rm];
    let hit = (diff & 0xFF00_0000) == 0
        || (diff & 0x00FF_0000) == 0
        || (diff & 0x0000_FF00) == 0
        || (diff & 0x0000_00FF) == 0;
    cpu.set_t(hit);
}

#[inline]
pub fn div0u(cpu: &mut Sh7305Cpu) {
    cpu.set_m(false);
    cpu.set_q(false);
    cpu.set_t(false);
}

#[inline]
pub fn div0s(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    let q = (cpu.r[rn] & 0x8000_0000) != 0;
    let m = (cpu.r[rm] & 0x8000_0000) != 0;
    cpu.set_q(q);
    cpu.set_m(m);
    cpu.set_t(q != m);
}

#[inline]
pub fn div1(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    let old_q = cpu.q_bit();
    let new_q = (cpu.r[rn] & 0x8000_0000) != 0;
    cpu.r[rn] = (cpu.r[rn] << 1) | u32::from(cpu.t_bit());

    let tmp0 = cpu.r[rn];
    let m_bit = cpu.m_bit();
    let tmp1 = if old_q == m_bit {
        let (res, borrow) = tmp0.overflowing_sub(cpu.r[rm]);
        cpu.r[rn] = res;
        borrow
    } else {
        let (res, carry) = tmp0.overflowing_add(cpu.r[rm]);
        cpu.r[rn] = res;
        carry
    };

    let final_q = new_q ^ tmp1 ^ m_bit;
    cpu.set_q(final_q);
    cpu.set_t(final_q == m_bit);
}

#[inline]
pub fn mul_l(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    cpu.macl = cpu.r[rn].wrapping_mul(cpu.r[rm]);
}

#[inline]
pub fn mulu_w(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    cpu.macl = (cpu.r[rn] & 0xFFFF).wrapping_mul(cpu.r[rm] & 0xFFFF);
}

#[inline]
pub fn muls_w(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    let a = (cpu.r[rn] as i16) as i32;
    let b = (cpu.r[rm] as i16) as i32;
    cpu.macl = a.wrapping_mul(b) as u32;
}

#[inline]
pub fn dmulu_l(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    let prod = u64::from(cpu.r[rn]) * u64::from(cpu.r[rm]);
    cpu.mach = (prod >> 32) as u32;
    cpu.macl = prod as u32;
}

#[inline]
pub fn dmuls_l(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    let prod = (i64::from(cpu.r[rn] as i32) * i64::from(cpu.r[rm] as i32)) as u64;
    cpu.mach = (prod >> 32) as u32;
    cpu.macl = prod as u32;
}

#[inline]
pub fn mulr(cpu: &mut Sh7305Cpu, rn: usize) {
    cpu.r[rn] = cpu.r[0].wrapping_mul(cpu.r[rn]);
}

pub fn mac_l_accumulate(cpu: &mut Sh7305Cpu, vn: i32, vm: i32) {
    let prod = i128::from(vn) * i128::from(vm);
    if cpu.s_bit() {
        let mac48 = (i128::from(cpu.mach as i16) << 32) | i128::from(cpu.macl);
        let sum = mac48 + prod;
        const MAX_48: i128 = 0x0000_7FFF_FFFF_FFFF;
        const MIN_48: i128 = -0x0000_8000_0000_0000;
        let clamped = if sum > MAX_48 {
            MAX_48
        } else if sum < MIN_48 {
            MIN_48
        } else {
            sum
        };
        let bits = clamped as i64 as u64;
        cpu.mach = (bits >> 32) as u32;
        cpu.macl = bits as u32;
    } else {
        let mac64 = (u64::from(cpu.mach) << 32) | u64::from(cpu.macl);
        let res = mac64.wrapping_add(prod as i64 as u64);
        cpu.mach = (res >> 32) as u32;
        cpu.macl = res as u32;
    }
}

pub fn mac_w_accumulate(cpu: &mut Sh7305Cpu, vn: i16, vm: i16) {
    let prod = i64::from(vn) * i64::from(vm);
    if cpu.s_bit() {
        let sum = i64::from(cpu.macl as i32) + prod;
        if sum > i64::from(i32::MAX) {
            cpu.macl = i32::MAX as u32;
            cpu.mach |= 1;
        } else if sum < i64::from(i32::MIN) {
            cpu.macl = i32::MIN as u32;
            cpu.mach |= 1;
        } else {
            cpu.macl = sum as i32 as u32;
        }
    } else {
        let mac64 = (u64::from(cpu.mach) << 32) | u64::from(cpu.macl);
        let res = mac64.wrapping_add(prod as u64);
        cpu.mach = (res >> 32) as u32;
        cpu.macl = res as u32;
    }
}

#[inline]
pub fn tst(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    cpu.set_t((cpu.r[rn] & cpu.r[rm]) == 0);
}

#[inline]
pub fn tst_imm(cpu: &mut Sh7305Cpu, imm: u8) {
    cpu.set_t((cpu.r[0] & u32::from(imm)) == 0);
}

#[inline]
pub fn and(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    cpu.r[rn] &= cpu.r[rm];
}

#[inline]
pub fn and_imm(cpu: &mut Sh7305Cpu, imm: u8) {
    cpu.r[0] &= u32::from(imm);
}

#[inline]
pub fn xor(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    cpu.r[rn] ^= cpu.r[rm];
}

#[inline]
pub fn xor_imm(cpu: &mut Sh7305Cpu, imm: u8) {
    cpu.r[0] ^= u32::from(imm);
}

#[inline]
pub fn or(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    cpu.r[rn] |= cpu.r[rm];
}

#[inline]
pub fn or_imm(cpu: &mut Sh7305Cpu, imm: u8) {
    cpu.r[0] |= u32::from(imm);
}

#[inline]
pub fn not(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    cpu.r[rn] = !cpu.r[rm];
}

#[inline]
pub fn shll(cpu: &mut Sh7305Cpu, rn: usize) {
    let val = cpu.r[rn];
    cpu.set_t((val >> 31) != 0);
    cpu.r[rn] = val << 1;
}

#[inline]
pub fn shlr(cpu: &mut Sh7305Cpu, rn: usize) {
    let val = cpu.r[rn];
    cpu.set_t((val & 1) != 0);
    cpu.r[rn] = val >> 1;
}

#[inline]
pub fn shal(cpu: &mut Sh7305Cpu, rn: usize) {
    shll(cpu, rn);
}

#[inline]
pub fn shar(cpu: &mut Sh7305Cpu, rn: usize) {
    let val = cpu.r[rn];
    cpu.set_t((val & 1) != 0);
    cpu.r[rn] = ((val as i32) >> 1) as u32;
}

#[inline]
pub fn rotl(cpu: &mut Sh7305Cpu, rn: usize) {
    let val = cpu.r[rn];
    let msb = (val >> 31) != 0;
    cpu.r[rn] = (val << 1) | u32::from(msb);
    cpu.set_t(msb);
}

#[inline]
pub fn rotr(cpu: &mut Sh7305Cpu, rn: usize) {
    let val = cpu.r[rn];
    let lsb = (val & 1) != 0;
    cpu.r[rn] = (val >> 1) | (u32::from(lsb) << 31);
    cpu.set_t(lsb);
}

#[inline]
pub fn rotcl(cpu: &mut Sh7305Cpu, rn: usize) {
    let val = cpu.r[rn];
    let msb = (val >> 31) != 0;
    cpu.r[rn] = (val << 1) | u32::from(cpu.t_bit());
    cpu.set_t(msb);
}

#[inline]
pub fn rotcr(cpu: &mut Sh7305Cpu, rn: usize) {
    let val = cpu.r[rn];
    let lsb = (val & 1) != 0;
    cpu.r[rn] = (val >> 1) | (u32::from(cpu.t_bit()) << 31);
    cpu.set_t(lsb);
}

#[inline]
pub fn shll2(cpu: &mut Sh7305Cpu, rn: usize) {
    cpu.r[rn] <<= 2;
}

#[inline]
pub fn shlr2(cpu: &mut Sh7305Cpu, rn: usize) {
    cpu.r[rn] >>= 2;
}

#[inline]
pub fn shll8(cpu: &mut Sh7305Cpu, rn: usize) {
    cpu.r[rn] <<= 8;
}

#[inline]
pub fn shlr8(cpu: &mut Sh7305Cpu, rn: usize) {
    cpu.r[rn] >>= 8;
}

#[inline]
pub fn shll16(cpu: &mut Sh7305Cpu, rn: usize) {
    cpu.r[rn] <<= 16;
}

#[inline]
pub fn shlr16(cpu: &mut Sh7305Cpu, rn: usize) {
    cpu.r[rn] >>= 16;
}

#[inline]
pub fn shad(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    let shift = cpu.r[rm] as i32;
    let amount = (shift & 0x1F) as u32;
    if shift >= 0 {
        cpu.r[rn] <<= amount;
    } else if amount == 0 {
        cpu.r[rn] = if (cpu.r[rn] as i32) < 0 {
            0xFFFF_FFFF
        } else {
            0
        };
    } else {
        cpu.r[rn] = ((cpu.r[rn] as i32) >> (32 - amount)) as u32;
    }
}

#[inline]
pub fn shld(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    let shift = cpu.r[rm] as i32;
    let amount = (shift & 0x1F) as u32;
    if shift >= 0 {
        cpu.r[rn] <<= amount;
    } else if amount == 0 {
        cpu.r[rn] = 0;
    } else {
        cpu.r[rn] >>= 32 - amount;
    }
}

#[inline]
pub fn swap_b(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    let v = cpu.r[rm];
    cpu.r[rn] = (v & 0xFFFF_0000) | ((v & 0x0000_00FF) << 8) | ((v & 0x0000_FF00) >> 8);
}

#[inline]
pub fn swap_w(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    cpu.r[rn] = cpu.r[rm].rotate_right(16);
}

#[inline]
pub fn xtrct(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    cpu.r[rn] = ((cpu.r[rm] & 0x0000_FFFF) << 16) | ((cpu.r[rn] & 0xFFFF_0000) >> 16);
}

#[inline]
pub fn extu_b(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    cpu.r[rn] = cpu.r[rm] & 0x0000_00FF;
}

#[inline]
pub fn extu_w(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    cpu.r[rn] = cpu.r[rm] & 0x0000_FFFF;
}

#[inline]
pub fn exts_b(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    cpu.r[rn] = (cpu.r[rm] as i8 as i32) as u32;
}

#[inline]
pub fn exts_w(cpu: &mut Sh7305Cpu, rn: usize, rm: usize) {
    cpu.r[rn] = (cpu.r[rm] as i16 as i32) as u32;
}

#[inline]
pub fn clips_b(cpu: &mut Sh7305Cpu, rn: usize) {
    let val = cpu.r[rn] as i32;
    cpu.r[rn] = val.clamp(-128, 127) as u32;
}

#[inline]
pub fn clips_w(cpu: &mut Sh7305Cpu, rn: usize) {
    let val = cpu.r[rn] as i32;
    cpu.r[rn] = val.clamp(-32768, 32767) as u32;
}

#[inline]
pub fn clipu_b(cpu: &mut Sh7305Cpu, rn: usize) {
    cpu.r[rn] = cpu.r[rn].min(0xFF);
}

#[inline]
pub fn clipu_w(cpu: &mut Sh7305Cpu, rn: usize) {
    cpu.r[rn] = cpu.r[rn].min(0xFFFF);
}
