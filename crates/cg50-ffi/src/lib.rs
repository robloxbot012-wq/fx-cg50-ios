use std::panic::{catch_unwind, AssertUnwindSafe};
use std::slice;

use cg50_os::Cg50Engine;
use sh7305_core::{
    error::SaveStateError,
    peripherals::lcd_r61524::RGBA_FB_LEN,
    HostWallClock, KeyId, RomImage,
};
use sh7305_selftest_rom::build_selftest_rom;

pub type Cg50Machine = Cg50Engine;

fn owned_buffer_from_vec(vec: Vec<u8>) -> Cg50OwnedBuffer {
    let boxed = vec.into_boxed_slice();
    let len = boxed.len();
    let ptr = Box::into_raw(boxed) as *mut u8;
    Cg50OwnedBuffer { ptr, len }
}

const CG50_OK: i32 = 0;
const CG50_ERR_NULL_PTR: i32 = -1;
const CG50_ERR_INVALID_ROM: i32 = -2;
const CG50_ERR_SAVESTATE_INVALID: i32 = -3;
const CG50_ERR_ROM_HASH_MISMATCH: i32 = -4;
const CG50_ERR_BUFFER_TOO_SMALL: i32 = -5;
const CG50_ERR_INTERNAL_PANIC: i32 = -99;

#[repr(C)]
pub struct Cg50OwnedBuffer {
    pub ptr: *mut u8,
    pub len: usize,
}

#[no_mangle]
pub extern "C" fn cg50_create_with_rom(
    rom_ptr: *const u8,
    rom_len: usize,
    year: u16,
    month: u8,
    day: u8,
    weekday: u8,
    hour: u8,
    minute: u8,
    second: u8,
    out_machine: *mut *mut Cg50Machine,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if rom_ptr.is_null() || out_machine.is_null() {
            return CG50_ERR_NULL_PTR;
        }

        let rom_slice = unsafe { slice::from_raw_parts(rom_ptr, rom_len) };
        let rom = match RomImage::from_bytes(rom_slice.to_vec()) {
            Ok(r) => r,
            Err(_) => return CG50_ERR_INVALID_ROM,
        };

        let clock = HostWallClock {
            year, month, day, weekday, hour, minute, second,
        };

        let machine = Cg50Engine::new_hardware(rom, clock);
        unsafe {
            *out_machine = Box::into_raw(Box::new(machine));
        }
        CG50_OK
    })).unwrap_or(CG50_ERR_INTERNAL_PANIC)
}

#[no_mangle]
pub extern "C" fn cg50_create_selftest(
    year: u16,
    month: u8,
    day: u8,
    weekday: u8,
    hour: u8,
    minute: u8,
    second: u8,
    out_machine: *mut *mut Cg50Machine,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if out_machine.is_null() {
            return CG50_ERR_NULL_PTR;
        }

        let rom_bytes = build_selftest_rom();
        let rom = match RomImage::from_selftest_bytes(rom_bytes) {
            Ok(r) => r,
            Err(_) => return CG50_ERR_INVALID_ROM,
        };

        let clock = HostWallClock {
            year, month, day, weekday, hour, minute, second,
        };

        let machine = Cg50Engine::new_hardware(rom, clock);
        unsafe {
            *out_machine = Box::into_raw(Box::new(machine));
        }
        CG50_OK
    })).unwrap_or(CG50_ERR_INTERNAL_PANIC)
}

#[no_mangle]
pub extern "C" fn cg50_create_builtin_os(
    year: u16,
    month: u8,
    day: u8,
    weekday: u8,
    hour: u8,
    minute: u8,
    second: u8,
    out_machine: *mut *mut Cg50Machine,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if out_machine.is_null() {
            return CG50_ERR_NULL_PTR;
        }
        let clock = HostWallClock { year, month, day, weekday, hour, minute, second };
        let machine = Cg50Engine::new_builtin_os(clock);
        unsafe {
            *out_machine = Box::into_raw(Box::new(machine));
        }
        CG50_OK
    })).unwrap_or(CG50_ERR_INTERNAL_PANIC)
}

#[no_mangle]
pub extern "C" fn cg50_destroy(machine: *mut Cg50Machine) {
    catch_unwind(AssertUnwindSafe(|| {
        if !machine.is_null() {
            unsafe {
                drop(Box::from_raw(machine));
            }
        }
    })).unwrap_or(());
}

#[no_mangle]
pub extern "C" fn cg50_reset(machine: *mut Cg50Machine) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if machine.is_null() {
            return CG50_ERR_NULL_PTR;
        }
        let m = unsafe { &mut *machine };
        m.reset();
        CG50_OK
    })).unwrap_or(CG50_ERR_INTERNAL_PANIC)
}

#[no_mangle]
pub extern "C" fn cg50_sync_rtc(
    machine: *mut Cg50Machine,
    year: u16,
    month: u8,
    day: u8,
    weekday: u8,
    hour: u8,
    minute: u8,
    second: u8,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if machine.is_null() {
            return CG50_ERR_NULL_PTR;
        }
        let m = unsafe { &mut *machine };
        let clock = HostWallClock {
            year, month, day, weekday, hour, minute, second,
        };
        m.sync_rtc(clock);
        CG50_OK
    })).unwrap_or(CG50_ERR_INTERNAL_PANIC)
}

#[no_mangle]
pub extern "C" fn cg50_step_frame(
    machine: *mut Cg50Machine,
    out_lcd_dirty: *mut u8,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if machine.is_null() || out_lcd_dirty.is_null() {
            return CG50_ERR_NULL_PTR;
        }
        let m = unsafe { &mut *machine };
        let dirty = m.step_frame();
        unsafe {
            *out_lcd_dirty = if dirty { 1 } else { 0 };
        }
        CG50_OK
    })).unwrap_or(CG50_ERR_INTERNAL_PANIC)
}

#[no_mangle]
pub extern "C" fn cg50_framebuffer_ptr(
    machine: *const Cg50Machine,
    out_len: *mut usize,
) -> *const u8 {
    catch_unwind(AssertUnwindSafe(|| {
        if machine.is_null() || out_len.is_null() {
            return std::ptr::null();
        }
        let m = unsafe { &*machine };
        let fb = m.framebuffer_rgba();
        unsafe {
            *out_len = fb.len();
        }
        fb.as_ptr()
    })).unwrap_or(std::ptr::null())
}

#[no_mangle]
pub extern "C" fn cg50_copy_rgba8888(
    machine: *const Cg50Machine,
    dst_rgba: *mut u8,
    dst_len: usize,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if machine.is_null() || dst_rgba.is_null() {
            return CG50_ERR_NULL_PTR;
        }
        if dst_len < RGBA_FB_LEN {
            return CG50_ERR_BUFFER_TOO_SMALL;
        }
        let m = unsafe { &*machine };
        let fb = m.framebuffer_rgba();
        unsafe {
            std::ptr::copy_nonoverlapping(fb.as_ptr(), dst_rgba, RGBA_FB_LEN);
        }
        CG50_OK
    })).unwrap_or(CG50_ERR_INTERNAL_PANIC)
}

#[no_mangle]
pub extern "C" fn cg50_set_key(
    machine: *mut Cg50Machine,
    key_id: u8,
    is_pressed: u8,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if machine.is_null() {
            return CG50_ERR_NULL_PTR;
        }
        let m = unsafe { &mut *machine };
        let key = match KeyId::from_u8(key_id) {
            Some(k) => k,
            None => return CG50_ERR_INVALID_ROM, // Or some other error?
        };
        m.set_key(key, is_pressed != 0);
        CG50_OK
    })).unwrap_or(CG50_ERR_INTERNAL_PANIC)
}

#[no_mangle]
pub extern "C" fn cg50_touch_screen(
    machine: *mut Cg50Machine,
    lcd_x: u16,
    lcd_y: u16,
    out_handled: *mut u8,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if machine.is_null() || out_handled.is_null() {
            return CG50_ERR_NULL_PTR;
        }
        let m = unsafe { &mut *machine };
        let handled = m.touch_screen(lcd_x, lcd_y);
        unsafe { *out_handled = if handled { 1 } else { 0 }; }
        CG50_OK
    })).unwrap_or(CG50_ERR_INTERNAL_PANIC)
}

#[no_mangle]
pub extern "C" fn cg50_get_rom_sha256(
    machine: *const Cg50Machine,
    out_hash32: *mut u8,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if machine.is_null() || out_hash32.is_null() {
            return CG50_ERR_NULL_PTR;
        }
        let m = unsafe { &*machine };
        let hash = m.rom_sha256();
        unsafe {
            std::ptr::copy_nonoverlapping(hash.as_ptr(), out_hash32, 32);
        }
        CG50_OK
    })).unwrap_or(CG50_ERR_INTERNAL_PANIC)
}

#[no_mangle]
pub extern "C" fn cg50_save_state(
    machine: *const Cg50Machine,
    out_buf: *mut Cg50OwnedBuffer,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if machine.is_null() || out_buf.is_null() {
            return CG50_ERR_NULL_PTR;
        }
        let m = unsafe { &*machine };
        let buf = owned_buffer_from_vec(m.save_state());
        unsafe {
            *out_buf = buf;
        }
        CG50_OK
    })).unwrap_or(CG50_ERR_INTERNAL_PANIC)
}

#[no_mangle]
pub extern "C" fn cg50_load_state(
    machine: *mut Cg50Machine,
    data: *const u8,
    len: usize,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if machine.is_null() || data.is_null() {
            return CG50_ERR_NULL_PTR;
        }
        let m = unsafe { &mut *machine };
        let slice = unsafe { slice::from_raw_parts(data, len) };
        match m.load_state(slice) {
            Ok(_) => CG50_OK,
            Err(e) => match e {
                SaveStateError::RomHashMismatch { .. } => CG50_ERR_ROM_HASH_MISMATCH,
                _ => CG50_ERR_SAVESTATE_INVALID,
            }
        }
    })).unwrap_or(CG50_ERR_INTERNAL_PANIC)
}

#[no_mangle]
pub extern "C" fn cg50_overlay_revision(machine: *const Cg50Machine) -> u32 {
    catch_unwind(AssertUnwindSafe(|| {
        if machine.is_null() {
            return 0;
        }
        let m = unsafe { &*machine };
        m.overlay_revision()
    })).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn cg50_export_overlay(
    machine: *const Cg50Machine,
    out_buf: *mut Cg50OwnedBuffer,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if machine.is_null() || out_buf.is_null() {
            return CG50_ERR_NULL_PTR;
        }
        let m = unsafe { &*machine };
        let buf = owned_buffer_from_vec(m.export_overlay());
        unsafe {
            *out_buf = buf;
        }
        CG50_OK
    })).unwrap_or(CG50_ERR_INTERNAL_PANIC)
}

#[no_mangle]
pub extern "C" fn cg50_import_overlay(
    machine: *mut Cg50Machine,
    data: *const u8,
    len: usize,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if machine.is_null() || data.is_null() {
            return CG50_ERR_NULL_PTR;
        }
        let m = unsafe { &mut *machine };
        let slice = unsafe { slice::from_raw_parts(data, len) };
        match m.import_overlay(slice) {
            Ok(_) => CG50_OK,
            Err(_) => CG50_ERR_SAVESTATE_INVALID,
        }
    })).unwrap_or(CG50_ERR_INTERNAL_PANIC)
}

#[no_mangle]
pub extern "C" fn cg50_buffer_free(buf: Cg50OwnedBuffer) {
    catch_unwind(AssertUnwindSafe(|| {
        if !buf.ptr.is_null() {
            unsafe {
                let raw = std::ptr::slice_from_raw_parts_mut(buf.ptr, buf.len);
                drop(Box::from_raw(raw));
            }
        }
    })).unwrap_or(());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_full_lifecycle() {
        let mut machine_ptr: *mut Cg50Machine = std::ptr::null_mut();
        let res = cg50_create_selftest(2026, 1, 1, 4, 0, 0, 0, &mut machine_ptr);
        assert_eq!(res, CG50_OK);
        assert!(!machine_ptr.is_null());

        let res = cg50_sync_rtc(machine_ptr, 2026, 1, 1, 4, 12, 30, 45);
        assert_eq!(res, CG50_OK);

        let mut dirty: u8 = 0;
        let res = cg50_step_frame(machine_ptr, &mut dirty);
        assert_eq!(res, CG50_OK);

        let mut fb_len: usize = 0;
        let fb_ptr = cg50_framebuffer_ptr(machine_ptr, &mut fb_len);
        assert!(!fb_ptr.is_null());
        assert_eq!(fb_len, RGBA_FB_LEN);

        let mut dst = vec![0u8; RGBA_FB_LEN];
        let res = cg50_copy_rgba8888(machine_ptr, dst.as_mut_ptr(), dst.len());
        assert_eq!(res, CG50_OK);

        let res = cg50_set_key(machine_ptr, KeyId::F1 as u8, 1);
        assert_eq!(res, CG50_OK);

        let mut save_buf = Cg50OwnedBuffer { ptr: std::ptr::null_mut(), len: 0 };
        let res = cg50_save_state(machine_ptr, &mut save_buf);
        assert_eq!(res, CG50_OK);
        assert!(!save_buf.ptr.is_null());
        assert!(save_buf.len > 0);

        let res = cg50_reset(machine_ptr);
        assert_eq!(res, CG50_OK);

        let res = cg50_load_state(machine_ptr, save_buf.ptr, save_buf.len);
        assert_eq!(res, CG50_OK);

        let mut ovl_buf = Cg50OwnedBuffer { ptr: std::ptr::null_mut(), len: 0 };
        let res = cg50_export_overlay(machine_ptr, &mut ovl_buf);
        assert_eq!(res, CG50_OK);
        assert!(!ovl_buf.ptr.is_null());

        let res = cg50_import_overlay(machine_ptr, ovl_buf.ptr, ovl_buf.len);
        assert_eq!(res, CG50_OK);

        cg50_buffer_free(save_buf);
        cg50_buffer_free(ovl_buf);
        cg50_destroy(machine_ptr);
    }

    #[test]
    fn test_null_pointers() {
        let res = cg50_create_selftest(2026, 1, 1, 4, 0, 0, 0, std::ptr::null_mut());
        assert_eq!(res, CG50_ERR_NULL_PTR);

        let res = cg50_reset(std::ptr::null_mut());
        assert_eq!(res, CG50_ERR_NULL_PTR);

        let res = cg50_step_frame(std::ptr::null_mut(), std::ptr::null_mut());
        assert_eq!(res, CG50_ERR_NULL_PTR);
    }

    #[test]
    fn test_invalid_rom() {
        let mut machine_ptr: *mut Cg50Machine = std::ptr::null_mut();
        let bad_rom = vec![0u8; 10];
        let res = cg50_create_with_rom(bad_rom.as_ptr(), bad_rom.len(), 2026, 1, 1, 4, 0, 0, 0, &mut machine_ptr);
        assert_eq!(res, CG50_ERR_INVALID_ROM);
    }
}