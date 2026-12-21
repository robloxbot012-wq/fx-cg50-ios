use cg50_ffi::*;

#[test]
fn ffi_builtin_os_boots_keys_and_savestate_roundtrip() {
    let mut machine: *mut Cg50Machine = std::ptr::null_mut();
    assert_eq!(cg50_create_builtin_os(2026, 12, 21, 1, 12, 0, 0, &mut machine), 0);
    assert!(!machine.is_null());

    // Open Graph (Key5=36? No: KeyId::Key5 = 36) then press F6 (5) to draw
    assert_eq!(cg50_set_key(machine, 36, 1), 0);
    assert_eq!(cg50_set_key(machine, 36, 0), 0);
    assert_eq!(cg50_set_key(machine, 5, 1), 0);
    assert_eq!(cg50_set_key(machine, 5, 0), 0);

    let mut dirty = 0u8;
    assert_eq!(cg50_step_frame(machine, &mut dirty), 0);
    assert_eq!(dirty, 1);

    let mut fb1 = vec![0u8; 384 * 216 * 4];
    assert_eq!(cg50_copy_rgba8888(machine, fb1.as_mut_ptr(), fb1.len()), 0);

    let mut buf = Cg50OwnedBuffer { ptr: std::ptr::null_mut(), len: 0 };
    assert_eq!(cg50_save_state(machine, &mut buf), 0);
    assert!(!buf.ptr.is_null() && buf.len > 32);

    assert_eq!(cg50_reset(machine), 0);
    assert_eq!(cg50_load_state(machine, buf.ptr, buf.len), 0);
    cg50_buffer_free(buf);

    let mut fb2 = vec![0u8; 384 * 216 * 4];
    assert_eq!(cg50_copy_rgba8888(machine, fb2.as_mut_ptr(), fb2.len()), 0);
    assert_eq!(fb1, fb2);

    cg50_destroy(machine);
}
