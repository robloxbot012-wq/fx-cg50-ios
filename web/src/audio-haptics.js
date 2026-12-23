export class AudioHaptics {
  constructor() {
    this.audioContext = null;
    this.enabled = true;
    this.hapticsEnabled = true;
    this.unlocked = false;
    this.hapticSwitch = null;
    this.hapticLabel = null;
    this.lastHapticAt = 0;
  }

  initHaptics() {
    if (!this.hapticSwitch) {
      this.hapticSwitch = document.getElementById('haptic-switch');
    }
    if (!this.hapticLabel) {
      this.hapticLabel = document.getElementById('haptic-label');
    }
    if (this.hapticSwitch) {
      this.hapticSwitch.disabled = !this.hapticsEnabled;
    }
  }

  unlock() {
    this.initHaptics();
    if (!this.audioContext) {
      const Ctx = window.AudioContext || window.webkitAudioContext;
      if (Ctx) {
        try { this.audioContext = new Ctx(); } catch (_) {}
      }
    }
    if (this.audioContext && this.audioContext.state === 'suspended') {
      try { this.audioContext.resume(); } catch (_) {}
    }
    this.unlocked = !!this.audioContext;
  }

  // Android immediate vibration on pointerdown (iOS keys use native <label for="haptic-switch">)
  triggerVibrate() {
    if (!this.hapticsEnabled) return;
    if (typeof navigator.vibrate === 'function') {
      try { navigator.vibrate(10); } catch (_) {}
    }
  }

  // Programmatic switch-label fallback for non-label targets like the LCD touch menu
  triggerHaptic() {
    if (!this.hapticsEnabled) return;
    const now = performance.now();
    if (now - this.lastHapticAt < 25) return;
    this.lastHapticAt = now;
    this.initHaptics();

    this.triggerVibrate();
    if (this.hapticLabel) {
      try { this.hapticLabel.click(); } catch (_) {}
    }
  }

  playClick() {
    if (!this.enabled) return;
    this.unlock();
    if (!this.audioContext) return;

    try {
      const now = this.audioContext.currentTime;
      const duration = 0.008;
      const sampleRate = this.audioContext.sampleRate;
      const buffer = this.audioContext.createBuffer(1, Math.max(1, Math.floor(duration * sampleRate)), sampleRate);
      const data = buffer.getChannelData(0);
      for (let i = 0; i < data.length; i++) {
        data[i] = (Math.random() * 2 - 1) * (1 - i / data.length);
      }

      const source = this.audioContext.createBufferSource();
      source.buffer = buffer;

      const filter = this.audioContext.createBiquadFilter();
      filter.type = 'bandpass';
      filter.frequency.value = 1400;
      filter.Q.value = 1.2;

      const gainNode = this.audioContext.createGain();
      gainNode.gain.setValueAtTime(0.18, now);
      gainNode.gain.exponentialRampToValueAtTime(0.005, now + duration);

      source.connect(filter);
      filter.connect(gainNode);
      gainNode.connect(this.audioContext.destination);
      source.start(now);
    } catch (_) {}
  }

  setEnabled(enabled) {
    this.enabled = enabled;
  }

  setHapticsEnabled(enabled) {
    this.hapticsEnabled = enabled;
    this.initHaptics();
    if (this.hapticSwitch) {
      this.hapticSwitch.disabled = !enabled;
    }
  }
}
