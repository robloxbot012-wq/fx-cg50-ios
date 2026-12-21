use crate::bus::{BusView, MemoryBus};
use crate::cpu::{DelaySlotState, PowerMode, Sh7305Cpu};
use crate::error::SaveStateError;
use crate::flash::{MachineProfile, RomImage};
use crate::keymap::KeyId;
use crate::mmu::Mmu;
use crate::peripherals::intc::IrqSource;
use crate::peripherals::lcd_r61524::RGBA_FB_LEN;
use crate::peripherals::rtc::HostWallClock;
use crate::savestate;

#[derive(Debug, Clone, Copy, Default)]
pub struct FrameReport {
    pub ran_active_cycles: u64,
    pub fast_forwarded_cycles: u64,
    pub lcd_dirty: bool,
}

pub struct Machine {
    pub profile: MachineProfile,
    pub cpu: Sh7305Cpu,
    pub mmu: Mmu,
    pub bus: MemoryBus,
    pub rgba_fb: Box<[u8; RGBA_FB_LEN]>,
}

impl Machine {
    pub fn new(rom: RomImage, clock: HostWallClock) -> Self {
        let profile = rom.profile();
        let bus = MemoryBus::new(rom, clock);
        let mut rgba_fb = Box::new([0u8; RGBA_FB_LEN]);
        bus.lcd.render_rgba8888(&mut rgba_fb);
        Self {
            profile,
            cpu: Sh7305Cpu::new(),
            mmu: Mmu::new(),
            bus,
            rgba_fb,
        }
    }

    pub fn reset(&mut self) {
        self.cpu.reset();
        self.mmu.reset();
        self.bus.reset();
        self.bus.lcd.render_rgba8888(&mut self.rgba_fb);
    }

    pub fn sync_rtc(&mut self, clock: HostWallClock) {
        self.bus.rtc.sync_clock(clock);
    }

    pub fn set_key(&mut self, key: KeyId, pressed: bool) {
        self.bus.keysc.set_key(key, pressed);
        self.bus
            .intc
            .set_pending(IrqSource::Keysc, self.bus.keysc.irq_asserted());
        if self.bus.keysc.take_acon_wake() {
            self.bus.intc.set_pending(IrqSource::Irq0AcOn, true);
            self.cpu.power_mode = PowerMode::Running;
        }
    }

    pub fn rom_sha256(&self) -> [u8; 32] {
        self.bus.flash.rom().sha256()
    }

    pub fn overlay_revision(&self) -> u32 {
        self.bus.flash.dirty_revision
    }

    pub fn export_overlay(&self) -> Vec<u8> {
        self.bus.flash.export_overlay()
    }

    pub fn import_overlay(&mut self, data: &[u8]) -> Result<(), SaveStateError> {
        self.bus.flash.import_overlay(data)?;
        self.mmu.invalidate_fast_cache();
        Ok(())
    }

    pub fn save_state(&self) -> Vec<u8> {
        savestate::save_machine(self)
    }

    pub fn load_state(&mut self, data: &[u8]) -> Result<(), SaveStateError> {
        savestate::load_machine(self, data)
    }

    pub fn framebuffer_rgba(&self) -> &[u8; RGBA_FB_LEN] {
        &self.rgba_fb
    }

    pub fn read_ram_u32(&self, vaddr: u32) -> Option<u32> {
        let phys = (vaddr & 0x1FFF_FFFF).wrapping_sub(self.profile.ram_phys_base());
        let off = phys as usize;
        if off + 4 > self.bus.ram.len() {
            return None;
        }
        Some(u32::from_be_bytes([
            self.bus.ram[off],
            self.bus.ram[off + 1],
            self.bus.ram[off + 2],
            self.bus.ram[off + 3],
        ]))
    }

    pub fn step_frame(&mut self) -> FrameReport {
        let mut report = FrameReport::default();
        let frame_cycles = self.bus.cpg.cycles_per_frame();
        let mut remaining = frame_cycles;

        while remaining > 0 {
            match self.cpu.power_mode {
                PowerMode::Sleep | PowerMode::Standby => {
                    if self.poll_and_dispatch_irq() {
                        continue;
                    }
                    let skip = self
                        .bus
                        .cycles_until_next_timer_event()
                        .min(remaining)
                        .max(1);
                    self.cpu.total_cycles += skip;
                    self.bus.advance_peripherals(skip);
                    self.bus.trace.sleep_fast_forward_cycles += skip;
                    report.fast_forwarded_cycles += skip;
                    remaining -= skip;
                }
                PowerMode::Running => {
                    let mut view = BusView {
                        mmu: &mut self.mmu,
                        bus: &mut self.bus,
                    };
                    let mut burst_cycles = 0u64;
                    for _ in 0..64 {
                        if remaining == 0 || self.cpu.power_mode != PowerMode::Running {
                            break;
                        }
                        let c = self.cpu.step(&mut view);
                        burst_cycles += c;
                        remaining -= c;
                    }
                    self.bus.advance_peripherals(burst_cycles);
                    report.ran_active_cycles += burst_cycles;
                    self.poll_and_dispatch_irq();
                }
            }
        }

        if self.bus.lcd.dirty {
            self.bus.lcd.render_rgba8888(&mut self.rgba_fb);
            self.bus.lcd.dirty = false;
            report.lcd_dirty = true;
        }

        report
    }

    fn poll_and_dispatch_irq(&mut self) -> bool {
        if self.cpu.delay_slot == DelaySlotState::None && !self.cpu.is_blocked() {
            if let Some((src, intevt, _)) = self.bus.intc.highest_pending(self.cpu.imask()) {
                if src == IrqSource::Irq0AcOn {
                    self.bus.intc.set_pending(IrqSource::Irq0AcOn, false);
                }
                let mut view = BusView {
                    mmu: &mut self.mmu,
                    bus: &mut self.bus,
                };
                self.cpu.take_interrupt(&mut view, intevt);
                return true;
            }
        }
        false
    }
}