use crate::cpu::{CpuBus, Sh7305Cpu, SR_DSP, SR_RB};
use crate::error::CpuException;

struct FlatBus { mem: Vec<u8>, base: u32, last_expevt: u32, last_tra: u32 }
impl FlatBus {
    fn new(base: u32, size: usize) -> Self { Self { mem: vec![0; size], base, last_expevt: 0, last_tra: 0 } }
    fn put16(&mut self, a: u32, v: u16) { let o = (a - self.base) as usize; self.mem[o..o + 2].copy_from_slice(&v.to_be_bytes()); }
    fn put32(&mut self, a: u32, v: u32) { let o = (a - self.base) as usize; self.mem[o..o + 4].copy_from_slice(&v.to_be_bytes()); }
}
impl CpuBus for FlatBus {
    fn fetch16(&mut self, va: u32, _: bool) -> Result<u16, CpuException> { self.read16(va, true) }
    fn read8(&mut self, va: u32, _: bool) -> Result<u8, CpuException> { Ok(self.mem[va.wrapping_sub(self.base) as usize]) }
    fn read16(&mut self, va: u32, _: bool) -> Result<u16, CpuException> {
        let o = va.wrapping_sub(self.base) as usize; Ok(u16::from_be_bytes([self.mem[o], self.mem[o + 1]]))
    }
    fn read32(&mut self, va: u32, _: bool) -> Result<u32, CpuException> {
        let o = va.wrapping_sub(self.base) as usize;
        Ok(u32::from_be_bytes([self.mem[o], self.mem[o + 1], self.mem[o + 2], self.mem[o + 3]]))
    }
    fn write8(&mut self, va: u32, v: u8, _: bool) -> Result<(), CpuException> { self.mem[va.wrapping_sub(self.base) as usize] = v; Ok(()) }
    fn write16(&mut self, va: u32, v: u16, _: bool) -> Result<(), CpuException> {
        let o = va.wrapping_sub(self.base) as usize; self.mem[o..o + 2].copy_from_slice(&v.to_be_bytes()); Ok(())
    }
    fn write32(&mut self, va: u32, v: u32, _: bool) -> Result<(), CpuException> {
        let o = va.wrapping_sub(self.base) as usize; self.mem[o..o + 4].copy_from_slice(&v.to_be_bytes()); Ok(())
    }
    fn ldtlb(&mut self) {}
    fn pref(&mut self, _: u32, _: bool) -> Result<(), CpuException> { Ok(()) }
    fn synco(&mut self) {}
    fn record_exception(&mut self, e: CpuException) { self.last_expevt = e.expevt; if let Some(t) = e.tra { self.last_tra = t; } }
    fn record_interrupt(&mut self, _: u32) {}
}

#[test]
fn cpu_delay_slot_trapa_rte_bank_swap_div1_dsp_and_no_fpu() {
    let mut cpu = Sh7305Cpu::new();
    let mut bus = FlatBus::new(0xA000_0000, 4096);
    cpu.vbr = 0xA000_0800;
    for &(a, v) in &[(0xA000_0000, 0xE10A), (0xA000_0002, 0xA002), (0xA000_0004, 0x7105),
        (0xA000_000A, 0xC320), (0xA000_0900, 0xE207), (0xA000_0902, 0x002B), (0xA000_0904, 0x0009)] { bus.put16(a, v); }
    cpu.set_sr(cpu.sr() & !SR_RB); cpu.r[2] = 42;
    for _ in 0..3 { cpu.step(&mut bus); }
    assert_eq!((cpu.r[1], cpu.pc), (15, 0xA000_000A));
    cpu.step(&mut bus);
    assert_eq!((bus.last_expevt, bus.last_tra, cpu.spc), (CpuException::TRAPA, 0x80, 0xA000_000C));
    for _ in 0..3 { cpu.step(&mut bus); }
    assert_eq!((cpu.pc, cpu.r[2], cpu.r_bank[2]), (0xA000_000C, 42, 7));

    cpu.pc = 0xA000_0100; bus.put16(0xA000_0100, 0xA001); bus.put16(0xA000_0102, 0x000B);
    cpu.step(&mut bus); cpu.step(&mut bus);
    assert_eq!((bus.last_expevt, cpu.spc), (CpuException::SLOT_ILLEGAL_INSN, 0xA000_0100));

    cpu.pc = 0xA000_0200; cpu.r[1] = 100; cpu.r[2] = 7 << 16; bus.put16(0xA000_0200, 0x0019);
    for i in 0..16u32 { bus.put16(0xA000_0202 + i * 2, 0x3124); }
    bus.put16(0xA000_0222, 0x4124);
    for _ in 0..18 { cpu.step(&mut bus); }
    assert_eq!(cpu.r[1] & 0xFFFF, 14);

    cpu.pc = 0xA000_0300;
    for &(a, v) in &[(0xA000_0300, 0x8C02), (0xA000_0302, 0x8E01), (0xA000_0304, 0x8205),
        (0xA000_0306, 0xE100), (0xA000_0308, 0x7103), (0xA000_030A, 0xF000)] { bus.put16(a, v); }
    for _ in 0..9 { cpu.step(&mut bus); }
    assert_eq!(cpu.r[1], 15);
    cpu.step(&mut bus); assert_eq!(bus.last_expevt, CpuException::ILLEGAL_INSN);

    cpu.pc = 0xA000_0400; cpu.set_sr(cpu.sr() | SR_DSP); cpu.dsp.x0 = 1000; cpu.dsp.y0 = 234;
    bus.put16(0xA000_0400, 0xF800); bus.put16(0xA000_0402, 0xB070);
    cpu.step(&mut bus); assert_eq!(cpu.dsp.a0, 1234);

    bus.put32(0xA000_0500, 0x1122_3344); bus.put32(0xA000_0504, 0x5566_7788);
    cpu.pc = 0xA000_0410; cpu.r[1] = 0xA000_0501; cpu.r[2] = 0xA000_0500;
    for &(a, v) in &[(0xA000_0410, 0x41E9), (0xA000_0412, 0x0263), (0xA000_0414, 0x7001), (0xA000_0416, 0x0273)] { bus.put16(a, v); }
    cpu.step(&mut bus); assert_eq!(cpu.r[0], 0x2233_4455);
    for _ in 0..3 { cpu.step(&mut bus); }
    assert!(cpu.t_bit()); assert_eq!(bus.read32(0xA000_0500, true).unwrap(), 0x1122_3345);
}
