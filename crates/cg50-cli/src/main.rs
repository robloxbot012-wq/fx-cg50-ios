use std::env;
use std::fs;
use std::process;
use sha2::{Digest, Sha256};

use sh7305_core::{
    flash::MachineProfile,
    peripherals::lcd_r61524::{LCD_HEIGHT, LCD_WIDTH},
    HostWallClock, KeyId, Machine, RomImage,
};
use sh7305_selftest_rom::{
    build_selftest_rom, SELFTEST_FLAGS_ADDR, SELFTEST_KEY_IRQS_ADDR, SELFTEST_PASS_ADDR,
    SELFTEST_PASS_MAGIC, SELFTEST_SCRATCH_FLASH_OFFSET, SELFTEST_TICKS_ADDR,
};

mod png;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: cg50-cli [OPTIONS]");
        process::exit(1);
    }

    let mut self_test = false;
    let mut builtin_os = false;
    let mut rom_path: Option<String> = None;
    let mut frames = 120;
    let mut keys_str: Option<String> = None;
    let mut dump_lcd: Option<String> = None;
    let mut save_path: Option<String> = None;
    let mut load_path: Option<String> = None;
    let mut verify_savestate = false;
    let mut boot_report = false;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--self-test" => self_test = true,
            "--builtin-os" => builtin_os = true,
            "--rom" => {
                if i + 1 < args.len() {
                    rom_path = Some(args[i + 1].clone());
                    i += 1;
                } else {
                    eprintln!("Error: --rom requires a path");
                    process::exit(1);
                }
            }
            "--frames" => {
                if i + 1 < args.len() {
                    frames = args[i + 1].parse().unwrap_or(120);
                    i += 1;
                } else {
                    eprintln!("Error: --frames requires a number");
                    process::exit(1);
                }
            }
            "--keys" => {
                if i + 1 < args.len() {
                    keys_str = Some(args[i + 1].clone());
                    i += 1;
                } else {
                    eprintln!("Error: --keys requires a string");
                    process::exit(1);
                }
            }
            "--dump-lcd" => {
                if i + 1 < args.len() {
                    dump_lcd = Some(args[i + 1].clone());
                    i += 1;
                } else {
                    eprintln!("Error: --dump-lcd requires a path");
                    process::exit(1);
                }
            }
            "--save" => {
                if i + 1 < args.len() {
                    save_path = Some(args[i + 1].clone());
                    i += 1;
                } else {
                    eprintln!("Error: --save requires a path");
                    process::exit(1);
                }
            }
            "--load" => {
                if i + 1 < args.len() {
                    load_path = Some(args[i + 1].clone());
                    i += 1;
                } else {
                    eprintln!("Error: --load requires a path");
                    process::exit(1);
                }
            }
            "--verify-savestate" => verify_savestate = true,
            "--boot-report" => boot_report = true,
            _ => {
                eprintln!("Unknown option: {}", args[i]);
                process::exit(1);
            }
        }
        i += 1;
    }

    if builtin_os {
        let keys = parse_keys(keys_str.as_deref());
        let mut os = cg50_os::Cg50Os::new(HostWallClock::default());
        for frame in 0..frames {
            for (start, key_ids, dur) in &keys {
                if frame == *start { for &k in key_ids { os.set_key(k, true); } }
                else if frame == start.saturating_add(*dur) { for &k in key_ids { os.set_key(k, false); } }
            }
            os.step_frame();
        }
        if let Some(path) = dump_lcd {
            png::write_rgba_png(&path, LCD_WIDTH, LCD_HEIGHT, os.framebuffer_rgba()).expect("Failed to write PNG");
        }
        if verify_savestate {
            let snap = os.save_state();
            let fb_before = *os.framebuffer_rgba();
            os.reset();
            os.load_state(&snap).expect("Failed to load OS state");
            assert_eq!(os.framebuffer_rgba(), &fb_before, "OS save state mismatch");
            println!("Built-in OS Save-State Determinism: PASS ({} bytes)", snap.len());
        }
        return;
    }

    let rom = if self_test {
        let rom_bytes = build_selftest_rom();
        RomImage::from_selftest_bytes(rom_bytes).expect("Failed to build selftest ROM")
    } else if let Some(path) = rom_path {
        let rom_bytes = fs::read(path).expect("Failed to read ROM file");
        RomImage::from_bytes(rom_bytes).expect("Failed to load ROM")
    } else {
        eprintln!("Error: Must specify --self-test or --rom <path>");
        process::exit(1);
    };

    let clock = HostWallClock::default();
    let mut machine = Machine::new(rom.clone(), clock);

    if let Some(path) = load_path {
        let data = fs::read(path).expect("Failed to read save state");
        machine.load_state(&data).expect("Failed to load state");
    }

    let keys = parse_keys(keys_str.as_deref());

    if verify_savestate {
        verify_save_state(&mut machine, &rom, clock, frames, &keys);
    } else {
        run_range(&mut machine, 0, frames, &keys);
    }

    if let Some(path) = dump_lcd {
        let fb = machine.framebuffer_rgba();
        png::write_rgba_png(&path, LCD_WIDTH, LCD_HEIGHT, fb).expect("Failed to write PNG");
    }

    if let Some(path) = save_path {
        let data = machine.save_state();
        fs::write(path, data).expect("Failed to write save state");
    }

    if boot_report {
        print_boot_report(&machine);
    }
}

fn parse_keys(keys_str: Option<&str>) -> Vec<(usize, Vec<KeyId>, usize)> {
    let mut keys = Vec::new();
    if let Some(s) = keys_str {
        for part in s.split(',') {
            let parts: Vec<&str> = part.split(':').collect();
            if parts.len() == 3 {
                let frame = parts[0].parse().unwrap_or(0);
                let key_names: Vec<&str> = parts[1].split('+').collect();
                let mut key_ids = Vec::new();
                for name in key_names {
                    if let Some(id) = KeyId::from_name(name) {
                        key_ids.push(id);
                    }
                }
                let dur = parts[2].parse().unwrap_or(0);
                keys.push((frame, key_ids, dur));
            }
        }
    }
    keys
}

fn run_range(
    machine: &mut Machine,
    start_frame: usize,
    end_frame: usize,
    keys: &[(usize, Vec<KeyId>, usize)],
) {
    for frame in start_frame..end_frame {
        for (start, key_ids, dur) in keys {
            if frame == *start {
                for &k in key_ids {
                    machine.set_key(k, true);
                }
            } else if frame == start.saturating_add(*dur) {
                for &k in key_ids {
                    machine.set_key(k, false);
                }
            }
        }
        machine.step_frame();
    }
}

fn verify_save_state(
    machine: &mut Machine,
    rom: &RomImage,
    clock: HostWallClock,
    frames: usize,
    keys: &[(usize, Vec<KeyId>, usize)],
) {
    let midpoint = frames / 2;
    run_range(machine, 0, frames, keys);

    let mut restored = Machine::new(rom.clone(), clock);
    run_range(&mut restored, 0, midpoint, keys);
    let state = restored.save_state();
    restored.reset();
    restored.load_state(&state).expect("Failed to restore state");
    run_range(&mut restored, midpoint, frames, keys);

    if restored.framebuffer_rgba() != machine.framebuffer_rgba()
        || restored.cpu.pc != machine.cpu.pc
        || restored.cpu.r != machine.cpu.r
        || restored.cpu.total_cycles != machine.cpu.total_cycles
    {
        eprintln!("Error: Save state determinism verification failed");
        process::exit(1);
    }

    let ovl = machine.export_overlay();
    let mut clone = Machine::new(rom.clone(), clock);
    clone.import_overlay(&ovl).expect("Failed to import overlay");
    if clone.export_overlay() != ovl {
        eprintln!("Error: Overlay round-trip verification failed");
        process::exit(1);
    }
    if machine.profile == MachineProfile::SelfTest
        && clone.bus.flash.read16(SELFTEST_SCRATCH_FLASH_OFFSET) != 0xC650
    {
        eprintln!("Error: Self-test scratch flash overlay missing 0xC650");
        process::exit(1);
    }
    println!("Save-State Determinism: PASS ({} bytes)", state.len());
    println!("Flash Overlay Round-Trip: PASS ({} bytes)", ovl.len());
}

fn hex_lower(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

fn print_top_mmio(label: &str, map: &std::collections::BTreeMap<u32, u64>) {
    if map.is_empty() {
        println!("{}: none", label);
        return;
    }
    let mut entries: Vec<(u32, u64)> = map.iter().map(|(&a, &c)| (a, c)).collect();
    entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    println!("{}:", label);
    for (addr, count) in entries.into_iter().take(10) {
        println!("  0x{:08X} ({}x)", addr, count);
    }
}

fn print_boot_report(machine: &Machine) {
    let total = machine.cpu.total_cycles;
    let sleep = machine.bus.trace.sleep_fast_forward_cycles;
    let ratio = if total > 0 { (sleep as f64 / total as f64) * 100.0 } else { 0.0 };
    println!("Machine Profile: {:?}", machine.profile);
    println!("ROM SHA-256: {}", hex_lower(&machine.rom_sha256()));
    println!("Instructions Executed: {}", machine.cpu.instructions_executed);
    println!("Total Cycles: {}", total);
    println!("SLEEP Fast-Forward Cycles: {}", sleep);
    println!("SLEEP Ratio: {:.2}%", ratio);
    println!("Exceptions Taken: {}", machine.bus.trace.exceptions_taken);
    println!("Interrupts Taken: {}", machine.bus.trace.interrupts_taken);
    println!("DMAC Transfers: {}", machine.bus.trace.dma_transfers);
    println!("LCD GRAM Writes: {}", machine.bus.lcd.gram_writes);
    println!("Overlay Revision: {}", machine.overlay_revision());

    if machine.profile == MachineProfile::SelfTest {
        let marker = machine.read_ram_u32(SELFTEST_PASS_ADDR).unwrap_or(0);
        let ticks = machine.read_ram_u32(SELFTEST_TICKS_ADDR).unwrap_or(0);
        let key_irqs = machine.read_ram_u32(SELFTEST_KEY_IRQS_ADDR).unwrap_or(0);
        let flags = machine.read_ram_u32(SELFTEST_FLAGS_ADDR).unwrap_or(0);
        let ok = if marker == SELFTEST_PASS_MAGIC { "PASS" } else { "FAIL" };
        println!("SDRAM Self-Test Marker (0x8C00_0100): {:#010x} ({})", marker, ok);
        println!("Self-Test Flags: {:#06x} | Ticks: {} | Key IRQs: {}", flags, ticks, key_irqs);
    }

    let fb_hash = Sha256::digest(machine.framebuffer_rgba());
    println!("Framebuffer RGBA SHA-256: {}", hex_lower(&fb_hash));
    print_top_mmio("Top Unmapped MMIO Reads", &machine.bus.trace.unmapped_reads);
    print_top_mmio("Top Unmapped MMIO Writes", &machine.bus.trace.unmapped_writes);
}