use super::{DelaySlotState, Sh7305Cpu};

fn sign_extend_12(raw: u16) -> i32 {
    (((raw & 0x0FFF) as i32) << 20) >> 20
}

fn schedule_delay(cpu: &mut Sh7305Cpu, target_pc: u32, branch_pc: u32, restore_sr: Option<u32>) {
    cpu.delay_slot = DelaySlotState::Pending { target_pc, branch_pc, restore_sr };
}

pub fn bra(cpu: &mut Sh7305Cpu, op: u16, cur_pc: u32) {
    let target = cur_pc.wrapping_add(4).wrapping_add((sign_extend_12(op) << 1) as u32);
    schedule_delay(cpu, target, cur_pc, None);
}

pub fn bsr(cpu: &mut Sh7305Cpu, op: u16, cur_pc: u32) {
    let target = cur_pc.wrapping_add(4).wrapping_add((sign_extend_12(op) << 1) as u32);
    cpu.pr = cur_pc.wrapping_add(4);
    schedule_delay(cpu, target, cur_pc, None);
}

pub fn braf(cpu: &mut Sh7305Cpu, rm: usize, cur_pc: u32) {
    schedule_delay(cpu, cur_pc.wrapping_add(4).wrapping_add(cpu.r[rm]), cur_pc, None);
}

pub fn bsrf(cpu: &mut Sh7305Cpu, rm: usize, cur_pc: u32) {
    cpu.pr = cur_pc.wrapping_add(4);
    schedule_delay(cpu, cur_pc.wrapping_add(4).wrapping_add(cpu.r[rm]), cur_pc, None);
}

pub fn jmp(cpu: &mut Sh7305Cpu, rm: usize, cur_pc: u32) {
    schedule_delay(cpu, cpu.r[rm], cur_pc, None);
}

pub fn jsr(cpu: &mut Sh7305Cpu, rm: usize, cur_pc: u32) {
    cpu.pr = cur_pc.wrapping_add(4);
    schedule_delay(cpu, cpu.r[rm], cur_pc, None);
}

pub fn rts(cpu: &mut Sh7305Cpu, cur_pc: u32) {
    schedule_delay(cpu, cpu.pr, cur_pc, None);
}

pub fn rte(cpu: &mut Sh7305Cpu, cur_pc: u32) {
    schedule_delay(cpu, cpu.spc, cur_pc, Some(cpu.ssr));
}

pub fn bt(cpu: &Sh7305Cpu, disp8: u8, cur_pc: u32) -> u32 {
    if cpu.t_bit() {
        cur_pc.wrapping_add(4).wrapping_add((i32::from(disp8 as i8) << 1) as u32)
    } else {
        cur_pc.wrapping_add(2)
    }
}

pub fn bf(cpu: &Sh7305Cpu, disp8: u8, cur_pc: u32) -> u32 {
    if !cpu.t_bit() {
        cur_pc.wrapping_add(4).wrapping_add((i32::from(disp8 as i8) << 1) as u32)
    } else {
        cur_pc.wrapping_add(2)
    }
}

pub fn bt_s(cpu: &mut Sh7305Cpu, disp8: u8, cur_pc: u32) {
    if cpu.t_bit() {
        let target = cur_pc.wrapping_add(4).wrapping_add((i32::from(disp8 as i8) << 1) as u32);
        schedule_delay(cpu, target, cur_pc, None);
    }
}

pub fn bf_s(cpu: &mut Sh7305Cpu, disp8: u8, cur_pc: u32) {
    if !cpu.t_bit() {
        let target = cur_pc.wrapping_add(4).wrapping_add((i32::from(disp8 as i8) << 1) as u32);
        schedule_delay(cpu, target, cur_pc, None);
    }
}
