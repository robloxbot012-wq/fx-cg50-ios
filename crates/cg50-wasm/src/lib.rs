use std::alloc::{alloc, dealloc, Layout};
use std::sync::Mutex;
use std::slice;

use cg50_os::Cg50Engine;
use sh7305_core::{HostWallClock, KeyId, RomImage};
use sh7305_selftest_rom::build_selftest_rom;

const CG50_OK: i32 = 0;
const CG50_ERR_NULL_PTR: i32 = -1;
const CG50_ERR_INVALID_ROM: i32 = -2;
const CG50_ERR_SAVESTATE_INVALID: i32 = -3;
const CG50_ERR_ROM_HASH_MISMATCH: i32 = -4;

struct WasmState {
    machine: Cg50Engine,
    rom_sha256: [u8; 32],
    io_buf: Vec<u8>,
}

static STATE: Mutex<Option<WasmState>> = Mutex::new(None);

#[no_mangle]
pub extern "C" fn wasm_alloc(len: usize) -> *mut u8 {
    let layout = Layout::from_size_align(len.max(1), 8).unwrap();
    unsafe { alloc(layout) }
}

#[no_mangle]
pub extern "C" fn wasm_free(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        let layout = Layout::from_size_align(len.max(1), 8).unwrap();
        unsafe { dealloc(ptr, layout) }
    }
}

#[no_mangle]
pub extern "C" fn wasm_init_selftest(
    year: u16,
    month: u8,
    day: u8,
    weekday: u8,
    hour: u8,
    minute: u8,
    second: u8,
) -> i32 {
    let rom_bytes = build_selftest_rom();
    let rom = match RomImage::from_selftest_bytes(rom_bytes) {
        Ok(r) => r,
        Err(_) => return CG50_ERR_INVALID_ROM,
    };

    let clock = HostWallClock {
        year, month, day, weekday, hour, minute, second,
    };

    let machine = Cg50Engine::new_hardware(rom, clock);
    let rom_sha256 = machine.rom_sha256();

    let mut state = STATE.lock().unwrap();
    *state = Some(WasmState {
        machine,
        rom_sha256,
        io_buf: Vec::new(),
    });

    CG50_OK
}

#[no_mangle]
pub extern "C" fn wasm_init_builtin_os(
    year: u16,
    month: u8,
    day: u8,
    weekday: u8,
    hour: u8,
    minute: u8,
    second: u8,
) -> i32 {
    let clock = HostWallClock { year, month, day, weekday, hour, minute, second };
    let machine = Cg50Engine::new_builtin_os(clock);
    let rom_sha256 = machine.rom_sha256();
    let mut state = STATE.lock().unwrap();
    *state = Some(WasmState { machine, rom_sha256, io_buf: Vec::new() });
    CG50_OK
}

#[no_mangle]
pub extern "C" fn wasm_init_rom(
    ptr: *const u8,
    len: usize,
    year: u16,
    month: u8,
    day: u8,
    weekday: u8,
    hour: u8,
    minute: u8,
    second: u8,
) -> i32 {
    if ptr.is_null() {
        return CG50_ERR_NULL_PTR;
    }

    let rom_slice = unsafe { slice::from_raw_parts(ptr, len) };
    let rom = match RomImage::from_bytes(rom_slice.to_vec()) {
        Ok(r) => r,
        Err(_) => return CG50_ERR_INVALID_ROM,
    };

    let clock = HostWallClock {
        year, month, day, weekday, hour, minute, second,
    };

    let machine = Cg50Engine::new_hardware(rom, clock);
    let rom_sha256 = machine.rom_sha256();

    let mut state = STATE.lock().unwrap();
    *state = Some(WasmState {
        machine,
        rom_sha256,
        io_buf: Vec::new(),
    });

    CG50_OK
}

#[no_mangle]
pub extern "C" fn wasm_reset() -> i32 {
    let mut state = STATE.lock().unwrap();
    if let Some(s) = state.as_mut() {
        s.machine.reset();
        CG50_OK
    } else {
        CG50_ERR_NULL_PTR
    }
}

#[no_mangle]
pub extern "C" fn wasm_sync_rtc(
    year: u16,
    month: u8,
    day: u8,
    weekday: u8,
    hour: u8,
    minute: u8,
    second: u8,
) -> i32 {
    let mut state = STATE.lock().unwrap();
    if let Some(s) = state.as_mut() {
        let clock = HostWallClock {
            year, month, day, weekday, hour, minute, second,
        };
        s.machine.sync_rtc(clock);
        CG50_OK
    } else {
        CG50_ERR_NULL_PTR
    }
}

#[no_mangle]
pub extern "C" fn wasm_step_frame() -> i32 {
    let mut state = STATE.lock().unwrap();
    if let Some(s) = state.as_mut() {
        let dirty = s.machine.step_frame();
        if dirty { 1 } else { 0 }
    } else {
        CG50_ERR_NULL_PTR
    }
}

#[no_mangle]
pub extern "C" fn wasm_framebuffer_ptr() -> *const u8 {
    let state = STATE.lock().unwrap();
    if let Some(s) = state.as_ref() {
        s.machine.framebuffer_rgba().as_ptr()
    } else {
        std::ptr::null()
    }
}

#[no_mangle]
pub extern "C" fn wasm_set_key(key_id: u32, pressed: u32) -> i32 {
    let mut state = STATE.lock().unwrap();
    if let Some(s) = state.as_mut() {
        let key = match KeyId::from_u8(key_id as u8) {
            Some(k) => k,
            None => return CG50_ERR_INVALID_ROM,
        };
        s.machine.set_key(key, pressed != 0);
        CG50_OK
    } else {
        CG50_ERR_NULL_PTR
    }
}

#[no_mangle]
pub extern "C" fn wasm_touch_screen(lcd_x: u32, lcd_y: u32) -> i32 {
    let mut state = STATE.lock().unwrap();
    if let Some(s) = state.as_mut() {
        if s.machine.touch_screen(lcd_x as u16, lcd_y as u16) { 1 } else { 0 }
    } else {
        CG50_ERR_NULL_PTR
    }
}

#[no_mangle]
pub extern "C" fn wasm_rom_sha256_ptr() -> *const u8 {
    let state = STATE.lock().unwrap();
    if let Some(s) = state.as_ref() {
        s.rom_sha256.as_ptr()
    } else {
        std::ptr::null()
    }
}

#[no_mangle]
pub extern "C" fn wasm_io_buf_ptr() -> *const u8 {
    let state = STATE.lock().unwrap();
    if let Some(s) = state.as_ref() {
        s.io_buf.as_ptr()
    } else {
        std::ptr::null()
    }
}

#[no_mangle]
pub extern "C" fn wasm_save_state() -> i32 {
    let mut state = STATE.lock().unwrap();
    if let Some(s) = state.as_mut() {
        s.io_buf = s.machine.save_state();
        s.io_buf.len() as i32
    } else {
        CG50_ERR_NULL_PTR
    }
}

#[no_mangle]
pub extern "C" fn wasm_load_state(ptr: *const u8, len: usize) -> i32 {
    if ptr.is_null() {
        return CG50_ERR_NULL_PTR;
    }

    let mut state = STATE.lock().unwrap();
    if let Some(s) = state.as_mut() {
        let slice = unsafe { slice::from_raw_parts(ptr, len) };
        match s.machine.load_state(slice) {
            Ok(_) => CG50_OK,
            Err(e) => match e {
                sh7305_core::error::SaveStateError::RomHashMismatch { .. } => CG50_ERR_ROM_HASH_MISMATCH,
                _ => CG50_ERR_SAVESTATE_INVALID,
            }
        }
    } else {
        CG50_ERR_NULL_PTR
    }
}

#[no_mangle]
pub extern "C" fn wasm_overlay_revision() -> u32 {
    let state = STATE.lock().unwrap();
    if let Some(s) = state.as_ref() {
        s.machine.overlay_revision()
    } else {
        0
    }
}

#[no_mangle]
pub extern "C" fn wasm_export_overlay() -> i32 {
    let mut state = STATE.lock().unwrap();
    if let Some(s) = state.as_mut() {
        let data = s.machine.export_overlay();
        s.io_buf = data;
        s.io_buf.len() as i32
    } else {
        CG50_ERR_NULL_PTR
    }
}

#[no_mangle]
pub extern "C" fn wasm_import_overlay(ptr: *const u8, len: usize) -> i32 {
    if ptr.is_null() {
        return CG50_ERR_NULL_PTR;
    }

    let mut state = STATE.lock().unwrap();
    if let Some(s) = state.as_mut() {
        let slice = unsafe { slice::from_raw_parts(ptr, len) };
        match s.machine.import_overlay(slice) {
            Ok(_) => CG50_OK,
            Err(_) => CG50_ERR_SAVESTATE_INVALID,
        }
    } else {
        CG50_ERR_NULL_PTR
    }
}