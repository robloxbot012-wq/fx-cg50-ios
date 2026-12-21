#ifndef CG50_FFI_H
#define CG50_FFI_H

#include <stdint.h>
#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

#define CG50_LCD_WIDTH 384
#define CG50_LCD_HEIGHT 216
#define CG50_RGBA_BYTES (384 * 216 * 4)

typedef struct Cg50Machine Cg50Machine;

typedef enum {
    CG50_OK = 0,
    CG50_ERR_NULL_PTR = -1,
    CG50_ERR_INVALID_ROM = -2,
    CG50_ERR_SAVESTATE_INVALID = -3,
    CG50_ERR_ROM_HASH_MISMATCH = -4,
    CG50_ERR_BUFFER_TOO_SMALL = -5,
    CG50_ERR_INTERNAL_PANIC = -99
} Cg50Status;

typedef struct {
    uint8_t *ptr;
    size_t len;
} Cg50OwnedBuffer;

Cg50Status cg50_create_with_rom(const uint8_t *rom_ptr, size_t rom_len, uint16_t year, uint8_t month, uint8_t day, uint8_t weekday, uint8_t hour, uint8_t minute, uint8_t second, Cg50Machine **out_machine);
Cg50Status cg50_create_selftest(uint16_t year, uint8_t month, uint8_t day, uint8_t weekday, uint8_t hour, uint8_t minute, uint8_t second, Cg50Machine **out_machine);
Cg50Status cg50_create_builtin_os(uint16_t year, uint8_t month, uint8_t day, uint8_t weekday, uint8_t hour, uint8_t minute, uint8_t second, Cg50Machine **out_machine);
void cg50_destroy(Cg50Machine *machine);
Cg50Status cg50_reset(Cg50Machine *machine);
Cg50Status cg50_sync_rtc(Cg50Machine *machine, uint16_t year, uint8_t month, uint8_t day, uint8_t weekday, uint8_t hour, uint8_t minute, uint8_t second);
Cg50Status cg50_step_frame(Cg50Machine *machine, uint8_t *out_lcd_dirty);
const uint8_t *cg50_framebuffer_ptr(const Cg50Machine *machine, size_t *out_len);
Cg50Status cg50_copy_rgba8888(const Cg50Machine *machine, uint8_t *dst_rgba, size_t dst_len);
Cg50Status cg50_set_key(Cg50Machine *machine, uint8_t key_id, uint8_t is_pressed);
Cg50Status cg50_touch_screen(Cg50Machine *machine, uint16_t lcd_x, uint16_t lcd_y, uint8_t *out_handled);
Cg50Status cg50_get_rom_sha256(const Cg50Machine *machine, uint8_t out_hash32[32]);
Cg50Status cg50_save_state(const Cg50Machine *machine, Cg50OwnedBuffer *out_buf);
Cg50Status cg50_load_state(Cg50Machine *machine, const uint8_t *data, size_t len);
uint32_t cg50_overlay_revision(const Cg50Machine *machine);
Cg50Status cg50_export_overlay(const Cg50Machine *machine, Cg50OwnedBuffer *out_buf);
Cg50Status cg50_import_overlay(Cg50Machine *machine, const uint8_t *data, size_t len);
void cg50_buffer_free(Cg50OwnedBuffer buf);

#ifdef __cplusplus
}
#endif

#endif /* CG50_FFI_H */