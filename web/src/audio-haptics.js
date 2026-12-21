export class AudioHaptics {
  constructor() {
    this.audioContext = null;
    this.enabled = true;
    this.unlocked = false;
  }

  async unlock() {
    if (this.unlocked) return;
    try {
      this.audioContext = new (window.AudioContext || window.webkitAudioContext)();
      if (this.audioContext.state === 'suspended') {
        await this.audioContext.resume();
      }
      this.unlocked = true;
    } catch (e) {
      console.error('Failed to unlock audio context', e);
    }
  }

  playClick() {
    if (!this.enabled || !this.unlocked || !this.audioContext) return;

    const duration = 0.005; // 5 ms
    const sampleRate = this.audioContext.sampleRate;
    const buffer = this.audioContext.createBuffer(1, duration * sampleRate, sampleRate);
    const data = buffer.getChannelData(0);

    for (let i = 0; i < buffer.length; i++) {
      data[i] = Math.random() * 2 - 1;
    }

    const source = this.audioContext.createBufferSource();
    source.buffer = buffer;

    const filter = this.audioContext.createBiquadFilter();
    filter.type = 'lowpass';
    filter.frequency.value = 1000;

    const gainNode = this.audioContext.createGain();
    gainNode.gain.setValueAtTime(0.1, this.audioContext.currentTime);
    gainNode.gain.exponentialRampToValueAtTime(0.01, this.audioContext.currentTime + duration);

    source.connect(filter);
    filter.connect(gainNode);
    gainNode.connect(this.audioContext.destination);

    source.start();
  }

  setEnabled(enabled) {
    this.enabled = enabled;
  }
}