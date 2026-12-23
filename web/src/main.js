import { WasmBridge } from './wasm-bridge.js';
import { Storage } from './storage.js';
import { AudioHaptics } from './audio-haptics.js';
import { Faceplate } from './faceplate.js';
import { renderRomList, renderStatesList } from './sheets.js';

const wasmBridge = new WasmBridge();
const storage = new Storage();
const audioHaptics = new AudioHaptics();
let faceplate = null;
let currentRomSha256 = 'builtin-os';
let currentRomLabel = 'fx-CG50 OS';
let lastOverlayRevision = 0;
let overlayFlushTimer = null;
let isDirty = false;
let canvasCtx = null;

function nowRtcArgs() {
  const now = new Date();
  return [
    now.getFullYear(),
    now.getMonth() + 1,
    now.getDate(),
    now.getDay(),
    now.getHours(),
    now.getMinutes(),
    now.getSeconds(),
  ];
}

function stateKey(slotName) {
  return `${currentRomSha256}:${slotName}`;
}

function showError(id, message) {
  const el = document.getElementById(id);
  el.textContent = message || '';
  el.hidden = !message;
}

function updateTopBar() {
  const btn = document.getElementById('btn-rom');
  if (btn) btn.textContent = `ROM Manager (${currentRomLabel})`;
}

async function init() {
  if ('serviceWorker' in navigator) {
    navigator.serviceWorker.register('./sw.js').catch(() => {});
  }

  await storage.init();
  await wasmBridge.init('./cg50_wasm.wasm');

  const layout = await (await fetch('./keypad-layout.json')).json();
  const canvasEl = document.getElementById('cg50-lcd');
  canvasCtx = canvasEl.getContext('2d');
  faceplate = new Faceplate(layout, document.getElementById('stage'), handleKeyChange, () => {
    audioHaptics.triggerHaptic();
  });

  let lcdTouchHit = false;
  canvasEl.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    const rect = canvasEl.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;
    const x = Math.max(0, Math.min(383, Math.floor(((e.clientX - rect.left) / rect.width) * 384)));
    const y = Math.max(0, Math.min(215, Math.floor(((e.clientY - rect.top) / rect.height) * 216)));
    if (wasmBridge.touchScreen(x, y) === 1) {
      lcdTouchHit = true;
      audioHaptics.unlock();
      audioHaptics.playClick();
      audioHaptics.triggerVibrate();
      isDirty = true;
    }
  });
  canvasEl.addEventListener('touchend', () => {
    if (lcdTouchHit) {
      lcdTouchHit = false;
      audioHaptics.triggerHaptic();
    }
  }, { passive: true });

  await restoreState();

  document.getElementById('btn-casio-menu').addEventListener('click', () => {
    document.getElementById('options-sheet').showModal();
  });
  document.getElementById('options-close').addEventListener('click', () => {
    document.getElementById('options-sheet').close();
  });

  document.getElementById('btn-rom').addEventListener('click', async () => {
    document.getElementById('options-sheet').close();
    showError('rom-error', '');
    await refreshRomSheet();
    document.getElementById('rom-sheet').showModal();
  });

  document.getElementById('btn-states').addEventListener('click', async () => {
    document.getElementById('options-sheet').close();
    showError('states-error', '');
    await refreshStatesSheet();
    document.getElementById('states-sheet').showModal();
  });

  document.getElementById('btn-reset').addEventListener('click', () => {
    if (confirm('Reset the calculator?')) {
      wasmBridge.reset();
      wasmBridge.syncRtc(...nowRtcArgs());
      document.getElementById('options-sheet').close();
      isDirty = true;
    }
  });

  document.getElementById('btn-sound').addEventListener('click', (e) => {
    audioHaptics.unlock();
    const next = !audioHaptics.enabled;
    audioHaptics.setEnabled(next);
    e.target.textContent = next ? 'Key Click Sound: On' : 'Key Click Sound: Off';
    e.target.setAttribute('aria-pressed', String(next));
    storage.put('meta', { key: 'soundEnabled', value: next });
  });

  document.getElementById('btn-haptics').addEventListener('click', (e) => {
    const next = !audioHaptics.hapticsEnabled;
    audioHaptics.setHapticsEnabled(next);
    if (next) audioHaptics.triggerHaptic();
    e.target.textContent = next ? 'Haptic Feedback: On' : 'Haptic Feedback: Off';
    e.target.setAttribute('aria-pressed', String(next));
    storage.put('meta', { key: 'hapticsEnabled', value: next });
  });

  document.getElementById('rom-close').addEventListener('click', () => {
    document.getElementById('rom-sheet').close();
  });
  document.getElementById('states-close').addEventListener('click', () => {
    document.getElementById('states-sheet').close();
  });
  document.getElementById('rom-input').addEventListener('change', handleRomUpload);
  document.addEventListener('visibilitychange', handleVisibilityChange);
  window.addEventListener('pagehide', persistSessionNow);

  requestAnimationFrame(gameLoop);
}

async function bootBuiltinOs() {
  wasmBridge.initBuiltinOs(...nowRtcArgs());
  currentRomSha256 = 'builtin-os';
  currentRomLabel = 'fx-CG50 OS';
  lastOverlayRevision = 0;
  const autoState = await storage.get('states', stateKey('auto'));
  if (autoState) wasmBridge.loadState(autoState.bytes);
  await storage.put('meta', { key: 'lastRomSha256', value: 'builtin-os' });
  updateTopBar();
  isDirty = true;
}

async function bootSelfTest() {
  wasmBridge.initSelfTest(...nowRtcArgs());
  currentRomSha256 = 'selftest';
  currentRomLabel = 'Self-Test ROM';
  lastOverlayRevision = wasmBridge.getOverlayRevision();
  const overlay = await storage.get('overlays', 'selftest');
  if (overlay) wasmBridge.importOverlay(overlay.bytes);
  const autoState = await storage.get('states', stateKey('auto'));
  if (autoState) wasmBridge.loadState(autoState.bytes);
  await storage.put('meta', { key: 'lastRomSha256', value: 'selftest' });
  updateTopBar();
  isDirty = true;
}

async function bootRomRecord(romData) {
  const status = wasmBridge.initRom(romData.bytes, ...nowRtcArgs());
  if (status !== 0) return false;
  currentRomSha256 = romData.sha256;
  currentRomLabel = romData.name || `ROM ${romData.sha256.slice(0, 8)}`;
  lastOverlayRevision = wasmBridge.getOverlayRevision();
  const overlay = await storage.get('overlays', currentRomSha256);
  if (overlay) wasmBridge.importOverlay(overlay.bytes);
  const autoState = await storage.get('states', stateKey('auto'));
  if (autoState) wasmBridge.loadState(autoState.bytes);
  await storage.put('meta', { key: 'lastRomSha256', value: currentRomSha256 });
  updateTopBar();
  isDirty = true;
  return true;
}

async function restoreState() {
  const soundEnabled = await storage.get('meta', 'soundEnabled');
  if (soundEnabled) {
    audioHaptics.setEnabled(soundEnabled.value);
    const btn = document.getElementById('btn-sound');
    btn.textContent = soundEnabled.value ? 'Key Click Sound: On' : 'Key Click Sound: Off';
    btn.setAttribute('aria-pressed', String(soundEnabled.value));
  }

  const hapticsEnabled = await storage.get('meta', 'hapticsEnabled');
  if (hapticsEnabled) {
    audioHaptics.setHapticsEnabled(hapticsEnabled.value);
    const btn = document.getElementById('btn-haptics');
    btn.textContent = hapticsEnabled.value ? 'Haptic Feedback: On' : 'Haptic Feedback: Off';
    btn.setAttribute('aria-pressed', String(hapticsEnabled.value));
  } else {
    audioHaptics.initHaptics();
  }

  const lastRom = await storage.get('meta', 'lastRomSha256');
  if (lastRom && lastRom.value === 'selftest') {
    await bootSelfTest();
    return;
  }
  if (lastRom && lastRom.value && lastRom.value !== 'builtin-os') {
    const romData = await storage.get('roms', lastRom.value);
    if (romData && (await bootRomRecord(romData))) {
      return;
    }
  }
  await bootBuiltinOs();
}

function handleKeyChange(keyId, pressed) {
  wasmBridge.setKey(keyId, pressed ? 1 : 0);
  if (pressed) {
    audioHaptics.unlock();
    audioHaptics.playClick();
    audioHaptics.triggerVibrate();
  }
  isDirty = true;
}

async function refreshRomSheet() {
  const roms = await storage.getAll('roms');
  renderRomList({
    listEl: document.getElementById('rom-list'),
    roms,
    activeId: currentRomSha256,
    onSelectBuiltinOs: async () => {
      await persistSessionNow();
      await bootBuiltinOs();
      document.getElementById('rom-sheet').close();
    },
    onSelectSelfTest: async () => {
      await persistSessionNow();
      await bootSelfTest();
      document.getElementById('rom-sheet').close();
    },
    onSelectRom: async (sha256) => {
      await persistSessionNow();
      const rec = await storage.get('roms', sha256);
      if (rec && (await bootRomRecord(rec))) {
        document.getElementById('rom-sheet').close();
      } else {
        showError('rom-error', 'Failed to boot stored ROM image.');
      }
    },
    onDeleteRom: async (sha256) => {
      await storage.delete('roms', sha256);
      await storage.delete('overlays', sha256);
      await storage.delete('states', `${sha256}:auto`);
      for (let s = 1; s <= 4; s++) await storage.delete('states', `${sha256}:slot-${s}`);
      if (currentRomSha256 === sha256) await bootSelfTest();
      await refreshRomSheet();
    },
  });
}

async function refreshStatesSheet() {
  const autoRecord = await storage.get('states', stateKey('auto'));
  const slotRecords = new Map();
  for (let slot = 1; slot <= 4; slot++) {
    const rec = await storage.get('states', stateKey(`slot-${slot}`));
    if (rec) slotRecords.set(slot, rec);
  }
  renderStatesList({
    listEl: document.getElementById('states-list'),
    autoStatusEl: document.getElementById('auto-resume-status'),
    autoRecord,
    slotRecords,
    onSave: async (slot) => {
      const bytes = wasmBridge.saveState();
      if (!bytes) {
        showError('states-error', 'Failed to capture save state.');
        return;
      }
      await storage.put('states', { slot: stateKey(`slot-${slot}`), bytes, updatedAt: Date.now() });
      showError('states-error', '');
      await refreshStatesSheet();
    },
    onLoad: async (slot) => {
      const rec = await storage.get('states', stateKey(`slot-${slot}`));
      if (!rec) return;
      if (wasmBridge.loadState(rec.bytes) !== 0) {
        showError('states-error', 'Save state is incompatible with the active ROM.');
        return;
      }
      isDirty = true;
      document.getElementById('states-sheet').close();
    },
    onDelete: async (slot) => {
      await storage.delete('states', stateKey(`slot-${slot}`));
      await refreshStatesSheet();
    },
  });
}

async function handleRomUpload(e) {
  const file = e.target.files[0];
  e.target.value = '';
  if (!file) return;
  showError('rom-error', '');

  const romBytes = new Uint8Array(await file.arrayBuffer());
  const status = wasmBridge.initRom(romBytes, ...nowRtcArgs());
  if (status !== 0) {
    showError('rom-error', 'Invalid ROM image. Provide an uncompressed 16 MiB (fx-CG20) or 32 MiB (fx-CG50) flash dump.');
    return;
  }

  const sha256Bytes = wasmBridge.getRomSha256();
  const sha256Hex = Array.from(sha256Bytes, (b) => b.toString(16).padStart(2, '0')).join('');
  await storage.put('roms', { sha256: sha256Hex, name: file.name, bytes: romBytes, addedAt: Date.now() });
  await storage.put('meta', { key: 'lastRomSha256', value: sha256Hex });

  currentRomSha256 = sha256Hex;
  currentRomLabel = file.name;
  lastOverlayRevision = wasmBridge.getOverlayRevision();
  const overlay = await storage.get('overlays', currentRomSha256);
  if (overlay) wasmBridge.importOverlay(overlay.bytes);

  updateTopBar();
  document.getElementById('rom-sheet').close();
  isDirty = true;
}

async function persistSessionNow() {
  const state = wasmBridge.saveState();
  if (state) {
    await storage.put('states', { slot: stateKey('auto'), bytes: state, updatedAt: Date.now() });
  }
  const overlay = wasmBridge.exportOverlay();
  if (overlay && currentRomSha256) {
    await storage.put('overlays', { sha256: currentRomSha256, bytes: overlay, updatedAt: Date.now() });
  }
}

function handleVisibilityChange() {
  if (document.visibilityState === 'hidden') {
    if (faceplate) faceplate.releaseAll();
    persistSessionNow();
  } else {
    wasmBridge.syncRtc(...nowRtcArgs());
  }
}

function gameLoop() {
  const res = wasmBridge.stepFrame();
  if (res === 1 || isDirty) {
    const framebuffer = wasmBridge.getFrameBuffer();
    if (framebuffer && canvasCtx) {
      canvasCtx.putImageData(new ImageData(framebuffer, 384, 216), 0, 0);
    }
    isDirty = false;
  }

  const currentRevision = wasmBridge.getOverlayRevision();
  if (currentRevision !== lastOverlayRevision) {
    lastOverlayRevision = currentRevision;
    clearTimeout(overlayFlushTimer);
    overlayFlushTimer = setTimeout(() => {
      const overlay = wasmBridge.exportOverlay();
      if (overlay && currentRomSha256) {
        storage.put('overlays', { sha256: currentRomSha256, bytes: overlay, updatedAt: Date.now() });
      }
    }, 2000);
  }

  requestAnimationFrame(gameLoop);
}

init().catch(console.error);