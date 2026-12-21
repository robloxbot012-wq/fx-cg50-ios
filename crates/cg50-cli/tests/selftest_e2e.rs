use sh7305_core::{HostWallClock, KeyId, Machine, RomImage};
use sh7305_selftest_rom::{
    build_selftest_rom, SELFTEST_FLAGS_ADDR, SELFTEST_KEY_IRQS_ADDR, SELFTEST_PASS_ADDR,
    SELFTEST_PASS_MAGIC, SELFTEST_SCRATCH_FLASH_OFFSET, SELFTEST_TICKS_ADDR,
};

#[test]
fn selftest_rom_boots_passes_all_tests_and_deterministically_restores() {
    let rom = RomImage::from_selftest_bytes(build_selftest_rom()).expect("valid selftest rom");
    let clock = HostWallClock::default();

    let mut reference = Machine::new(rom.clone(), clock);
    let mut tested = Machine::new(rom.clone(), clock);

    let key_events: &[(usize, usize, &[KeyId])] = &[
        (20, 30, &[KeyId::F1]),
        (50, 60, &[KeyId::Shift, KeyId::Menu]),
        (80, 90, &[KeyId::Exe]),
    ];

    let apply_keys = |m: &mut Machine, frame: usize| {
        for &(start, end, keys) in key_events {
            if frame == start {
                for &k in keys {
                    m.set_key(k, true);
                }
            } else if frame == end {
                for &k in keys {
                    m.set_key(k, false);
                }
            }
        }
    };

    for f in 0..120 {
        apply_keys(&mut reference, f);
        reference.step_frame();
    }

    let mut tested_sleep = 0u64;
    for f in 0..60 {
        apply_keys(&mut tested, f);
        tested_sleep += tested.step_frame().fast_forwarded_cycles;
    }
    let snapshot = tested.save_state();
    tested.reset();
    tested.load_state(&snapshot).expect("restore state");
    for f in 60..120 {
        apply_keys(&mut tested, f);
        tested_sleep += tested.step_frame().fast_forwarded_cycles;
    }

    assert_eq!(tested.read_ram_u32(SELFTEST_PASS_ADDR), Some(SELFTEST_PASS_MAGIC));
    assert_eq!(tested.read_ram_u32(SELFTEST_FLAGS_ADDR), Some(0x1F));
    assert!(tested.read_ram_u32(SELFTEST_TICKS_ADDR).unwrap_or(0) >= 115);
    assert!(tested.read_ram_u32(SELFTEST_KEY_IRQS_ADDR).unwrap_or(0) >= 3);
    assert!(reference.bus.trace.dma_transfers >= 115);
    assert!(reference.bus.lcd.gram_writes >= 115 * 384 * 216);
    assert!(reference.bus.trace.sleep_fast_forward_cycles > reference.cpu.total_cycles / 2);
    assert_eq!(tested_sleep, reference.bus.trace.sleep_fast_forward_cycles);

    assert_eq!(tested.framebuffer_rgba(), reference.framebuffer_rgba());
    assert_eq!(tested.cpu.pc, reference.cpu.pc);
    assert_eq!(tested.cpu.r, reference.cpu.r);
    assert_eq!(tested.cpu.total_cycles, reference.cpu.total_cycles);

    let ovl = tested.export_overlay();
    let mut overlay_check = Machine::new(rom, clock);
    overlay_check.import_overlay(&ovl).expect("import overlay");
    assert_eq!(
        overlay_check.bus.flash.read16(SELFTEST_SCRATCH_FLASH_OFFSET),
        0xC650
    );
}
