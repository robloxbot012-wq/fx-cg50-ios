export class WasmBridge {
  constructor() {
    this.instance = null;
    this.exports = null;
    this.memory = null;
  }

  async init(wasmUrl) {
    try {
      const response = await fetch(wasmUrl);
      const arrayBuffer = await response.arrayBuffer();
      const result = await WebAssembly.instantiate(arrayBuffer, {});
      this.instance = result.instance;
      this.exports = this.instance.exports;
      this.memory = this.exports.memory;
    } catch (e) {
      console.error('Failed to instantiate WASM', e);
      throw e;
    }
  }

  getFrameBuffer() {
    const ptr = this.exports.wasm_framebuffer_ptr();
    if (!ptr) return null;
    return new Uint8ClampedArray(this.memory.buffer, ptr, 384 * 216 * 4);
  }

  initSelfTest(year, month, day, weekday, hour, minute, second) {
    return this.exports.wasm_init_selftest(year, month, day, weekday, hour, minute, second);
  }

  initBuiltinOs(year, month, day, weekday, hour, minute, second) {
    return this.exports.wasm_init_builtin_os(year, month, day, weekday, hour, minute, second);
  }

  initRom(romBytes, year, month, day, weekday, hour, minute, second) {
    const len = romBytes.length;
    const ptr = this.exports.wasm_alloc(len);
    if (!ptr) return -1;
    try {
      const heap = new Uint8Array(this.memory.buffer, ptr, len);
      heap.set(romBytes);
      return this.exports.wasm_init_rom(ptr, len, year, month, day, weekday, hour, minute, second);
    } finally {
      this.exports.wasm_free(ptr, len);
    }
  }

  reset() {
    return this.exports.wasm_reset();
  }

  syncRtc(year, month, day, weekday, hour, minute, second) {
    return this.exports.wasm_sync_rtc(year, month, day, weekday, hour, minute, second);
  }

  stepFrame() {
    return this.exports.wasm_step_frame();
  }

  setKey(keyId, pressed) {
    return this.exports.wasm_set_key(keyId, pressed);
  }

  touchScreen(lcdX, lcdY) {
    return this.exports.wasm_touch_screen(lcdX, lcdY);
  }

  getRomSha256() {
    const ptr = this.exports.wasm_rom_sha256_ptr();
    if (!ptr) return null;
    return new Uint8Array(this.memory.buffer, ptr, 32).slice();
  }

  saveState() {
    const len = this.exports.wasm_save_state();
    if (len < 0) return null;
    const ptr = this.exports.wasm_io_buf_ptr();
    return new Uint8Array(this.memory.buffer, ptr, len).slice();
  }

  loadState(stateBytes) {
    const len = stateBytes.length;
    const ptr = this.exports.wasm_alloc(len);
    if (!ptr) return -1;
    try {
      const heap = new Uint8Array(this.memory.buffer, ptr, len);
      heap.set(stateBytes);
      return this.exports.wasm_load_state(ptr, len);
    } finally {
      this.exports.wasm_free(ptr, len);
    }
  }

  getOverlayRevision() {
    return this.exports.wasm_overlay_revision();
  }

  exportOverlay() {
    const len = this.exports.wasm_export_overlay();
    if (len < 0) return null;
    const ptr = this.exports.wasm_io_buf_ptr();
    return new Uint8Array(this.memory.buffer, ptr, len).slice();
  }

  importOverlay(overlayBytes) {
    const len = overlayBytes.length;
    const ptr = this.exports.wasm_alloc(len);
    if (!ptr) return -1;
    try {
      const heap = new Uint8Array(this.memory.buffer, ptr, len);
      heap.set(overlayBytes);
      return this.exports.wasm_import_overlay(ptr, len);
    } finally {
      this.exports.wasm_free(ptr, len);
    }
  }
}