const studio = document.querySelector('.window');
const input = studio.querySelector('[data-input]');
const pads = [...studio.querySelectorAll('[data-play]')];
const caption = document.querySelector('[data-caption]');
const meter = studio.querySelector('[data-meter]');
const level = studio.querySelector('[data-db]');
const motion = matchMedia('(prefers-reduced-motion: reduce)');
const clipNames = ['Glass bell', 'Lift off', 'Pocket drums', 'Power down'];
const cues = [
  [[0, 830, .16, 'sine'], [0, 1245, .038, 'sine']],
  [[0, 392, .12, 'triangle'], [.12, 523, .12, 'triangle'], [.24, 659, .13, 'triangle']],
  [[0, 110, .16, 'triangle'], [.14, 160, .13, 'triangle'], [.29, 110, .15, 'triangle']],
  [[0, 440, .1, 'sine'], [.17, 330, .12, 'sine'], [.33, 220, .15, 'sine']],
];
const surfaces = [...studio.querySelectorAll('canvas')].map(canvas => ({
  canvas, context: canvas.getContext('2d')
}));

let audio;
let analyser;
let samples;
let voices = [];
let active = -1;
let request = 0;
let frame = 0;
let timer = 0;
let stopAt = 0;

function drawSignal(phase = 0, energy = 0) {
  const scale = Math.min(devicePixelRatio || 1, 2);
  for (const [index, {canvas, context}] of surfaces.entries()) {
    const w = canvas.clientWidth, h = canvas.clientHeight;
    if (!context || !w || !h) continue;
    const pw = Math.round(w * scale), ph = Math.round(h * scale);
    if (canvas.width !== pw || canvas.height !== ph) {
      canvas.width = pw;
      canvas.height = ph;
    }
    context.setTransform(scale, 0, 0, scale, 0, 0);
    context.clearRect(0, 0, w, h);

    if (canvas.dataset.art === 'mini') {
      context.fillStyle = canvas.dataset.color;
      const step = 3;
      for (let x = 0; x < w; x += step) {
        const progress = x / w;
        const shape = Math.abs(Math.sin(x * (.32 + index * .13)));
        const bar = (.24 + .76 * shape) * Math.exp(-progress * 2.4);
        context.fillRect(x, h * (.5 - .47 * bar), 1.5, Math.max(1, h * bar * .94));
      }
      continue;
    }

    context.globalAlpha = 1;
    context.strokeStyle = '#27292c';
    context.lineWidth = 1;
    for (let y = 16; y < h; y += 17) {
      context.beginPath(); context.moveTo(0, y); context.lineTo(w, y); context.stroke();
    }
    const colors = context.createLinearGradient(0, 0, w, 0);
    colors.addColorStop(0, '#ffa069');
    colors.addColorStop(.43, '#ff99b4');
    colors.addColorStop(.68, '#96e3ff');
    colors.addColorStop(1, '#60aafa');
    context.strokeStyle = colors;
    context.globalAlpha = .7;
    context.lineWidth = .8;
    for (let strand = 0; strand < 34; strand++) {
      const shift = (strand / 33 - .5) * 2;
      context.beginPath();
      for (let j = 0; j <= 132; j++) {
        const x = j / 132;
        const envelope = Math.pow(Math.sin(Math.PI * x), .9);
        const wave = Math.sin(x * 13 + shift * 1.7 + phase) * .58
          + Math.sin(x * 6 - shift * 2.2 - phase * .6) * .42;
        const y = h * (.5 + .44 * wave * envelope * (.8 + Math.min(.27, energy * 2)));
        if (j === 0) context.moveTo(0, y);
        else context.lineTo(x * w, y);
      }
      context.stroke();
    }
  }
}

function showLevel(energy) {
  meter.style.width = Math.max(3, Math.min(100, energy * 430)) + '%';
  level.textContent = energy > .001 ? Math.round(20 * Math.log10(energy)) + ' dB' : '— dB';
}

function setActive(index, message) {
  active = index;
  for (const [i, button] of pads.entries()) button.setAttribute('aria-pressed', String(i === index));
  caption.textContent = message || (index >= 0 ? 'Playing ' + clipNames[index] : 'Studio demo · play a pad to hear a sample');
}

function stopClip() {
  request++;
  cancelAnimationFrame(frame);
  clearTimeout(timer);
  for (const item of voices) {
    if (item.ended) continue;
    const now = audio.currentTime;
    item.gain.gain.cancelScheduledValues(now);
    item.gain.gain.setTargetAtTime(.0001, now, .009);
    item.oscillator.stop(now + .03);
  }
  voices = [];
  showLevel(0);
  drawSignal();
  setActive(-1);
}

function animate() {
  if (audio.currentTime >= stopAt) { stopClip(); return; }
  analyser.getFloatTimeDomainData(samples);
  const energy = Math.sqrt(samples.reduce((sum, v) => sum + v * v, 0) / samples.length);
  showLevel(energy);
  if (!motion.matches) drawSignal((1.2 - (stopAt - audio.currentTime)) * 2.8, energy);
  frame = requestAnimationFrame(animate);
}

async function play(index) {
  const toggleOff = active === index;
  stopClip();
  if (toggleOff) return;
  const id = request;
  try {
    if (!audio) {
      audio = new AudioContext();
      analyser = audio.createAnalyser();
      analyser.fftSize = 512;
      samples = new Float32Array(analyser.fftSize);
      analyser.connect(audio.destination);
    }
    await audio.resume();
  } catch {
    if (id === request) setActive(-1, 'This browser could not start the audio preview.');
    return;
  }
  if (id !== request) return;
  const start = audio.currentTime + .015;
  stopAt = start + 1.2;
  for (const [delay, frequency, volume, type] of cues[index]) {
    const oscillator = audio.createOscillator();
    const gain = audio.createGain();
    const time = start + delay;
    const item = { oscillator, gain, ended: false };
    oscillator.type = type;
    oscillator.frequency.value = frequency;
    gain.gain.setValueAtTime(.0001, time);
    gain.gain.exponentialRampToValueAtTime(volume, time + .024);
    gain.gain.exponentialRampToValueAtTime(.0001, time + .53);
    oscillator.connect(gain).connect(analyser);
    oscillator.onended = () => {
      item.ended = true;
      oscillator.disconnect();
      gain.disconnect();
    };
    oscillator.start(time);
    oscillator.stop(time + .54);
    voices.push(item);
  }
  setActive(index);
  animate();
  timer = setTimeout(() => { if (id === request) stopClip(); }, 1250);
}

input.addEventListener('click', () => {
  const phone = input.getAttribute('aria-pressed') !== 'true';
  input.setAttribute('aria-pressed', String(phone));
  input.textContent = phone ? 'Phone input' : 'PC mic';
});
input.disabled = false;
for (const [index, button] of pads.entries()) {
  button.addEventListener('click', () => { void play(index); });
  button.disabled = false;
}
window.addEventListener('resize', () => drawSignal());
window.addEventListener('pagehide', stopClip);
drawSignal();
showLevel(0);
