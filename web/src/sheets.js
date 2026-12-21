function formatBytes(bytes) {
  if (bytes >= 1048576) return `${(bytes / 1048576).toFixed(1)} MiB`;
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  return `${bytes} B`;
}

function formatTime(ts) {
  return ts ? new Date(ts).toLocaleString() : 'Empty';
}

function makeButton(label, cls, onClick, disabled = false) {
  const btn = document.createElement('button');
  btn.type = 'button';
  btn.className = cls ? `row-btn ${cls}` : 'row-btn';
  btn.textContent = label;
  btn.disabled = disabled;
  btn.addEventListener('click', onClick);
  return btn;
}

function makeRow(title, subtitle, buttons) {
  const row = document.createElement('div');
  row.className = 'sheet-row';
  const meta = document.createElement('div');
  meta.className = 'row-meta';
  const t = document.createElement('div');
  t.className = 'row-title';
  t.textContent = title;
  const s = document.createElement('div');
  s.className = 'row-sub';
  s.textContent = subtitle;
  meta.append(t, s);
  const actions = document.createElement('div');
  actions.className = 'row-actions';
  actions.append(...buttons);
  row.append(meta, actions);
  return row;
}

export function renderRomList({ listEl, roms, activeId, onSelectBuiltinOs, onSelectSelfTest, onSelectRom, onDeleteRom }) {
  listEl.innerHTML = '';
  const isBuiltin = activeId === 'builtin-os';
  listEl.appendChild(
    makeRow(
      'Built-in fx-CG50 OS (Default)',
      isBuiltin ? 'Active • Full Casio-compatible graphing OS' : 'Full Casio-compatible graphing OS',
      [makeButton(isBuiltin ? 'Active' : 'Boot', 'primary', onSelectBuiltinOs, isBuiltin)]
    )
  );
  const isSelfTest = activeId === 'selftest';
  listEl.appendChild(
    makeRow(
      'SH7305 Hardware Self-Test ROM',
      isSelfTest ? 'Active • Open-source CPU/MMU/LCD test' : 'Open-source CPU/MMU/LCD test',
      [makeButton(isSelfTest ? 'Active' : 'Boot', 'primary', onSelectSelfTest, isSelfTest)]
    )
  );
  for (const rom of roms) {
    const isActive = activeId === rom.sha256;
    const label = rom.name || `Flash ${rom.sha256.slice(0, 12)}`;
    const sizeInfo = rom.bytes ? formatBytes(rom.bytes.byteLength) : 'Stored';
    const sub = `${isActive ? 'Active • ' : ''}${sizeInfo} • ${rom.sha256.slice(0, 12)}`;
    listEl.appendChild(
      makeRow(label, sub, [
        makeButton(isActive ? 'Active' : 'Boot', 'primary', () => onSelectRom(rom.sha256), isActive),
        makeButton('Delete', 'danger', () => onDeleteRom(rom.sha256)),
      ])
    );
  }
}

export function renderStatesList({ listEl, autoStatusEl, autoRecord, slotRecords, onSave, onLoad, onDelete }) {
  autoStatusEl.textContent = autoRecord
    ? `Auto-Resume saved ${formatTime(autoRecord.updatedAt)} (${formatBytes(autoRecord.bytes.byteLength)}).`
    : 'Auto-Resume saves automatically when you switch apps.';
  listEl.innerHTML = '';
  for (let slot = 1; slot <= 4; slot++) {
    const rec = slotRecords.get(slot);
    const sub = rec ? `${formatTime(rec.updatedAt)} • ${formatBytes(rec.bytes.byteLength)}` : 'Empty slot';
    listEl.appendChild(
      makeRow(`Slot ${slot}`, sub, [
        makeButton('Save', 'primary', () => onSave(slot)),
        makeButton('Load', '', () => onLoad(slot), !rec),
        makeButton('Clear', 'danger', () => onDelete(slot), !rec),
      ])
    );
  }
}
