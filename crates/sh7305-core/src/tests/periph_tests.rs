use crate::cpu::PowerMode;
use crate::error::{CpuException, SaveStateError};
use crate::flash::NorFlash;
use crate::mmu::{AccessKind, Mmu};
use crate::tests::make_tiny_rom;
use crate::{HostWallClock, Machine};

#[test]
fn mmu_tlb_and_nor_flash_cfi_cow_overlay() {
    let mut mmu = Mmu::new();
    mmu.write_ccn32(0xFF00_0000, 0x0040_0003);
    mmu.write_ccn32(0xFF00_0004, 0x0C02_0174);
    mmu.ldtlb();
    mmu.write_ccn32(0xFF00_0010, 0x0000_0001);
    assert_eq!(mmu.translate(0x0040_0123, AccessKind::Write, true, 0), Ok(0x0C02_0123));
    assert_eq!(mmu.translate(0xA44B_0000, AccessKind::Read, true, 0), Ok(0x044B_0000));
    mmu.write_ccn32(0xFF00_0000, 0x0040_0009);
    assert_eq!(mmu.translate(0x0040_0123, AccessKind::Read, true, 0), Err(CpuException::tlb_miss(false, 0x0040_0123)));
    mmu.write_ccn32(0xFF00_0000, 0x0040_0003);
    mmu.write_ccn32(0xFF00_0010, 0x0000_0005);
    assert_eq!(mmu.translate(0x0040_0123, AccessKind::Read, true, 0), Err(CpuException::tlb_miss(false, 0x0040_0123)));

    let rom = make_tiny_rom(&[0x0009, 0x001B]);
    let mut flash = NorFlash::new(rom.clone());
    flash.write16(0x00AA, 0x0098);
    assert_eq!((flash.read16(0x0020), flash.read16(0x0022), flash.read16(0x0024)), (0x51, 0x52, 0x59));
    flash.write16(0x0000, 0x00F0);
    for &(a, v) in &[(0x0AAA, 0xAA), (0x0554, 0x55), (0x0AAA, 0x80), (0x0AAA, 0xAA), (0x0554, 0x55), (0x0004_0000, 0x30)] {
        flash.write16(a, v);
    }
    assert_eq!(flash.read16(0x0004_0000), 0xFFFF);
    for &(a, v) in &[(0x0AAA, 0xAA), (0x0554, 0x55), (0x0AAA, 0xA0), (0x0004_0000, 0xC650)] {
        flash.write16(a, v);
    }
    assert_eq!((flash.read16(0x0004_0000), rom.base_byte(0x0004_0000)), (0xC650, 0xFF));
    for &(a, v) in &[(0x0AAA, 0xAA), (0x0554, 0x55), (0x0AAA, 0xA0), (0x0004_0000, 0x0FF0)] {
        flash.write16(a, v);
    }
    assert_eq!(flash.read16(0x0004_0000), 0x0650);
    let ovl = flash.export_overlay();
    let mut fresh = NorFlash::new(rom);
    fresh.import_overlay(&ovl).unwrap();
    assert_eq!(fresh.read16(0x0004_0000), 0x0650);
}

#[test]
fn dma_lcd_sleep_fast_forward_and_savestate_guards() {
    let rom = make_tiny_rom(&[0x001B, 0xAFFE, 0x0009]);
    let mut m = Machine::new(rom, HostWallClock::default());
    m.bus.write_phys(0x0C00_0000, 0xF800_07E0, 4);
    m.bus.write_phys(0x0405_013C, 0x00, 1);
    m.bus.write_phys(0x1400_0000, 0x0202, 2);
    m.bus.write_phys(0x0405_013C, 0x10, 1);
    m.bus.write_phys(0xFE00_8060, 0x0001, 2);
    m.bus.write_phys(0xFE00_8020, 0x0C00_0000, 4);
    m.bus.write_phys(0xFE00_8024, 0x1400_0000, 4);
    m.bus.write_phys(0xFE00_8028, 2, 4);
    m.bus.write_phys(0xFE00_802C, 0x0000_1011, 4);
    assert_eq!((m.bus.lcd.gram[0], m.bus.lcd.gram[1]), (0xF800, 0x07E0));

    let report = m.step_frame();
    assert!(report.lcd_dirty && report.fast_forwarded_cycles > 900_000);
    assert_eq!(m.cpu.power_mode, PowerMode::Sleep);
    assert_eq!(m.framebuffer_rgba()[0..8], [255, 0, 0, 255, 0, 255, 0, 255]);

    let snap = m.save_state();
    let saved_cycles = m.cpu.total_cycles;
    m.reset();
    assert_eq!(m.bus.lcd.gram[0], 0);
    m.load_state(&snap).unwrap();
    assert_eq!((m.cpu.total_cycles, m.bus.lcd.gram[0]), (saved_cycles, 0xF800));

    let mut bad = snap.clone();
    *bad.last_mut().unwrap() ^= 0xFF;
    assert!(matches!(m.load_state(&bad), Err(SaveStateError::PayloadChecksumMismatch { .. })));
    assert_eq!(m.bus.lcd.gram[0], 0xF800);

    let mut other = Machine::new(make_tiny_rom(&[0x0009, 0x001B]), HostWallClock::default());
    assert!(matches!(other.load_state(&snap), Err(SaveStateError::RomHashMismatch { .. })));
}
