export class Faceplate {
  constructor(layout, stageEl, onKeyChange, onHaptic = null) {
    this.layout = layout;
    this.stageEl = stageEl;
    this.onKeyChange = onKeyChange;
    this.onHaptic = onHaptic;
    this.activePointers = new Map();
    this.pressedCounts = new Map();
    this.keyElements = new Map();
    this.byName = new Map(layout.keys.map((k) => [k.name, k]));

    this.render();
    this.setupEvents();
  }

  render() {
    const fnStrip = document.getElementById('fn-strip');
    const keypad = document.getElementById('keypad');
    const leftRail = document.getElementById('left-rail');
    const rightRail = document.getElementById('right-rail');

    fnStrip.innerHTML = '';
    keypad.innerHTML = '';
    leftRail.innerHTML = '';
    rightRail.innerHTML = '';
    this.keyElements.clear();

    for (const key of this.keysBySection('fn')) {
      fnStrip.appendChild(this.createKeyCell(key));
    }

    const upperGrid = document.createElement('div');
    upperGrid.className = 'upper-grid';

    // Exact fx-CG50 6-column upper keypad:
    // Row 1 cols 1..4: SHIFT, OPTN, VARS, MENU | cols 5..6 rows 1..2: REPLAY D-Pad
    // Row 2 cols 1..4: ALPHA, x², ^, EXIT
    // Row 3 cols 1..6: X,θ,T, log, ln, sin, cos, tan
    // Row 4 cols 1..6: a b/c, S↔D, (, ), ,, →
    const ctrlKeys = this.keysBySection('control');
    for (const key of ctrlKeys) {
      const cell = this.createKeyCell(key);
      cell.style.gridColumn = String(key.gridCol + 1);
      cell.style.gridRow = String(key.gridRow + 1);
      upperGrid.appendChild(cell);
    }

    const dpadSlot = document.createElement('div');
    dpadSlot.className = 'dpad-slot';
    dpadSlot.appendChild(this.createDpadRing());
    upperGrid.appendChild(dpadSlot);

    for (const key of this.keysBySection('sci')) {
      const cell = this.createKeyCell(key);
      cell.style.gridColumn = String(key.gridCol + 1);
      cell.style.gridRow = String(key.gridRow + 3);
      upperGrid.appendChild(cell);
    }
    keypad.appendChild(upperGrid);

    const numGrid = document.createElement('div');
    numGrid.className = 'num-grid';
    for (const key of this.keysBySection('num')) {
      numGrid.appendChild(this.createKeyCell(key));
    }
    keypad.appendChild(numGrid);

    leftRail.appendChild(this.createDpadRing());
    const leftActions = document.createElement('div');
    leftActions.className = 'rail-pair';
    for (const name of ['MENU', 'EXIT']) {
      const k = this.byName.get(name);
      if (k) leftActions.appendChild(this.createKeyCell(k, true));
    }
    leftRail.appendChild(leftActions);

    const rightStack = document.createElement('div');
    rightStack.className = 'rail-stack';
    for (const name of ['SHIFT', 'ALPHA', 'AC_ON', 'EXE']) {
      const k = this.byName.get(name);
      if (k) rightStack.appendChild(this.createKeyCell(k, true));
    }
    rightRail.appendChild(rightStack);
  }

  keysBySection(section) {
    return this.layout.keys
      .filter((k) => k.section === section)
      .sort((a, b) => a.gridRow - b.gridRow || a.gridCol - b.gridCol);
  }

  createDpadRing() {
    const ring = document.createElement('div');
    ring.className = 'dpad-ring';
    const slots = [
      ['UP', 'dpad-up'],
      ['LEFT', 'dpad-left'],
      [null, 'dpad-center'],
      ['RIGHT', 'dpad-right'],
      ['DOWN', 'dpad-down'],
    ];
    for (const [name, cls] of slots) {
      if (!name) {
        const badge = document.createElement('div');
        badge.className = cls;
        badge.textContent = 'REPLAY';
        ring.appendChild(badge);
        continue;
      }
      const key = this.byName.get(name);
      if (!key) continue;
      const btn = this.createButton(key);
      btn.classList.add(cls);
      ring.appendChild(btn);
    }
    return ring;
  }

  createKeyCell(key, compact = false) {
    const cell = document.createElement('div');
    cell.className = compact ? 'key-cell compact' : 'key-cell';

    if (!compact) {
      const legends = document.createElement('div');
      legends.className = 'key-legends';
      const shift = document.createElement('span');
      shift.className = 'shift-legend';
      shift.textContent = key.shiftLegend || '';
      const alpha = document.createElement('span');
      alpha.className = 'alpha-legend';
      alpha.textContent = key.alphaLegend || '';
      legends.append(shift, alpha);
      cell.appendChild(legends);
    }

    cell.appendChild(this.createButton(key));
    return cell;
  }

  createButton(key) {
    // Use <label for="haptic-switch"> so direct iOS Safari/PWA taps trigger native Taptic Engine switch haptics
    const btn = document.createElement('label');
    btn.htmlFor = 'haptic-switch';
    btn.setAttribute('role', 'button');
    btn.tabIndex = 0;
    btn.className = `key key-${key.style}`;
    btn.dataset.keyId = String(key.id);
    btn.setAttribute('aria-label', key.name);
    if (key.name === 'FRAC') {
      btn.innerHTML = '<span class="frac-icon"><span class="frac-top"></span><span class="frac-bar"></span><span class="frac-bot"></span></span>';
    } else {
      btn.textContent = key.label;
    }

    if (!this.keyElements.has(key.id)) {
      this.keyElements.set(key.id, new Set());
    }
    this.keyElements.get(key.id).add(btn);
    return btn;
  }

  pressKey(keyId) {
    const prev = this.pressedCounts.get(keyId) || 0;
    this.pressedCounts.set(keyId, prev + 1);
    if (prev === 0) {
      this.setVisualPressed(keyId, true);
      this.onKeyChange(keyId, true);
    }
  }

  releaseKey(keyId) {
    const prev = this.pressedCounts.get(keyId) || 0;
    if (prev <= 1) {
      this.pressedCounts.delete(keyId);
      if (prev === 1) {
        this.setVisualPressed(keyId, false);
        this.onKeyChange(keyId, false);
      }
    } else {
      this.pressedCounts.set(keyId, prev - 1);
    }
  }

  releaseAll() {
    this.activePointers.clear();
    for (const keyId of Array.from(this.pressedCounts.keys())) {
      this.pressedCounts.delete(keyId);
      this.setVisualPressed(keyId, false);
      this.onKeyChange(keyId, false);
    }
  }

  setVisualPressed(keyId, pressed) {
    const els = this.keyElements.get(keyId);
    if (!els) return;
    for (const el of els) {
      el.classList.toggle('pressed', pressed);
    }
  }

  setupEvents() {
    this.stageEl.addEventListener('pointerdown', (e) => {
      const btn = e.target.closest('.key');
      if (!btn) return;
      const keyId = Number(btn.dataset.keyId);
      this.activePointers.set(e.pointerId, keyId);
      if (btn.setPointerCapture) {
        try { btn.setPointerCapture(e.pointerId); } catch (_) {}
      }
      this.pressKey(keyId);
    });

    const releasePointer = (e) => {
      const keyId = this.activePointers.get(e.pointerId);
      if (keyId === undefined) return;
      this.activePointers.delete(e.pointerId);
      this.releaseKey(keyId);
    };

    this.stageEl.addEventListener('pointerup', releasePointer);
    this.stageEl.addEventListener('pointercancel', releasePointer);
    window.addEventListener('blur', () => this.releaseAll());

    const heldCodes = new Map();
    window.addEventListener('keydown', (e) => {
      if (e.repeat || e.target.closest('dialog')) return;
      const key = this.layout.keys.find((k) => k.kbd === e.code);
      if (!key) return;
      e.preventDefault();
      heldCodes.set(e.code, key.id);
      this.pressKey(key.id);
    });

    window.addEventListener('keyup', (e) => {
      const keyId = heldCodes.get(e.code);
      if (keyId === undefined) return;
      heldCodes.delete(e.code);
      this.releaseKey(keyId);
    });
  }
}
