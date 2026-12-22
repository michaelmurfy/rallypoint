"use strict";
// The music player: the soundtrack of the game on screen, read from the player's own files (`music_tracks` lists it,
// `music_audio` hands one track over as bytes). Loaded before app.js: it only defines things. app.js puts the Music
// page in the sidebar, mounts `musicMini()` under its nav item, pauses on a game launch and stops on a game switch.
//
// One <audio> element for the whole launcher, so playback carries on across pages. Its sound goes through a Web Audio
// analyser that feeds every visualiser on screen from one animation loop, which runs only while one is visible.
// (On Linux the element plays straight through GStreamer and the visualisers read a decoded copy of the track instead.)

const music = {
  audio: null, ctx: null, analyser: null, freq: null, wave: null, pcm: null,
  key: "", tracks: [], loading: null, error: "", index: -1, url: "", fetching: false,
  shuffle: false, repeat: "all", // "off" | "all" | "one"
  volume: 0.7, muted: false, gain: null,
  listeners: new Set(), canvases: new Set(), raf: 0, peaks: [], smooth: [],
};
const MUSIC_VIS = [["bars", "Bars"], ["scope", "Scope"], ["radar", "Radar"]];
const musicPref = (k, d) => { try { const v = localStorage.getItem("music." + k); return v == null ? d : JSON.parse(v); } catch { return d; } };
const musicSave = (k, v) => { try { localStorage.setItem("music." + k, JSON.stringify(v)); } catch { /* storage unavailable */ } };
music.shuffle = musicPref("shuffle", false);
music.repeat = musicPref("repeat", "all");
music.volume = musicPref("volume", 0.7);
music.muted = musicPref("muted", false);

const musicNow = () => music.tracks[music.index] || null;
const musicPlaying = () => !!music.audio && !music.audio.paused && !music.audio.ended;
const musicTime = (s) => (isFinite(s) && s >= 0 ? `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}` : "0:00");
function musicNotify() { music.listeners.forEach((f) => f()); }

/** What the track list depends on: the game and its folder (Zero Hour lists every installed mod). */
function musicArgs() {
  const ra2 = isRa2();
  return { game: ra2 ? "ra2" : "generals", gameDir: ra2 ? store.cfg.ra2.game_dir : store.cfg.game_dir };
}

/** The track list for the game on screen, read once per game, folder and mod set. */
function musicLoad() {
  const args = musicArgs();
  const key = JSON.stringify(args);
  if (key === music.key && (music.loading || music.tracks.length)) return music.loading || Promise.resolve();
  music.key = key; music.error = "";
  if (!args.gameDir) { music.tracks = []; music.index = -1; musicNotify(); return Promise.resolve(); }
  const playing = musicNow();
  music.loading = invoke("music_tracks", args).then((list) => {
    if (music.key !== key) return;
    music.tracks = list;
    music.index = playing ? list.findIndex((t) => t.id === playing.id) : -1;
  }).catch((e) => {
    if (music.key !== key) return;
    music.tracks = []; music.error = errText(e);
  }).finally(() => { if (music.key === key) { music.loading = null; musicNotify(); } });
  musicNotify();
  return music.loading;
}

function musicElement() {
  if (music.audio) return music.audio;
  const a = music.audio = new Audio();
  a.preload = "auto";
  a.volume = music.volume;
  a.muted = music.muted;
  a.addEventListener("ended", () => (music.repeat === "one" ? musicPlay(music.index) : musicNext(true)));
  for (const ev of ["play", "pause", "loadedmetadata"]) a.addEventListener(ev, musicNotify);
  a.addEventListener("error", () => { if (music.url) { toast("That track could not be played", "bad"); musicNotify(); } });
  if ("mediaSession" in navigator) {
    const ms = navigator.mediaSession;
    const on = (action, fn) => { try { ms.setActionHandler(action, fn); } catch { /* not supported here */ } };
    on("play", () => musicToggle()); on("pause", () => musicToggle());
    on("nexttrack", () => musicNext()); on("previoustrack", () => musicPrev());
  }
  return a;
}

/** The analyser graph, made on the first play (a user gesture, so the audio context may start). */
function musicGraph() {
  if (music.ctx) { if (music.ctx.state === "suspended") music.ctx.resume().catch(() => {}); return; }
  // Linux: WebKitGTK's Web Audio output buffers only about 15 ms and drops out on a busy machine (the element has 110),
  // so the element plays straight through GStreamer and the visualisers read a decoded copy of the track (`musicDecode`).
  if (store.cfg.os === "linux") return;
  const Ctx = window.AudioContext || window.webkitAudioContext;
  if (!Ctx) return;
  try {
    const ctx = new Ctx();
    const an = ctx.createAnalyser();
    an.fftSize = 2048; an.smoothingTimeConstant = 0.72;
    // Volume and mute are a gain after the analyser: the element's own volume and muted only take effect once its
    // buffered audio has gone through the graph, a noticeable delay, and the visualiser keeps moving while muted.
    const gain = ctx.createGain();
    ctx.createMediaElementSource(music.audio).connect(an);
    an.connect(gain).connect(ctx.destination);
    Object.assign(music, { ctx, analyser: an, gain, freq: new Uint8Array(an.frequencyBinCount), wave: new Uint8Array(an.fftSize) });
    musicApplyVolume();
  } catch { /* no visualiser, the music still plays */ }
}

let musicDecodeCtx = null;
/** Linux: decode a fetched track for the visualisers (the element still plays the bytes themselves). Decoding alone
 *  never touches the audio output, so it stays clean where the media-element bridge crackles; when it fails the
 *  visualisers rest and the music still plays. */
function musicDecode(bytes, track) {
  music.pcm = null;
  try {
    const Ctx = window.OfflineAudioContext || window.AudioContext || window.webkitAudioContext;
    if (!Ctx) return;
    if (!musicDecodeCtx) musicDecodeCtx = window.OfflineAudioContext ? new Ctx(1, 44100, 44100) : new Ctx();
    // decodeAudioData detaches its input, so hand it a copy; the bytes still make the blob for the element.
    const input = bytes instanceof ArrayBuffer ? bytes.slice(0) : Uint8Array.from(bytes).buffer;
    musicDecodeCtx.decodeAudioData(input).then((buf) => {
      if (musicNow() !== track || !buf || !buf.length) return;
      const left = buf.getChannelData(0), data = new Float32Array(buf.length);
      if (buf.numberOfChannels > 1) {
        const right = buf.getChannelData(1);
        for (let i = 0; i < buf.length; i++) data[i] = (left[i] + right[i]) / 2;
      } else data.set(left);
      music.pcm = { rate: buf.sampleRate, data };
    }, () => {});
  } catch { /* no visualiser, the music still plays */ }
}

/** Linux: fill the analyser arrays from the decoded track at the element's position, so every visualiser moves while
 *  the element plays straight through GStreamer. Sizes match the analyser's (fftSize 2048). */
const PCM_FFT = 2048;
const pcmRe = new Float64Array(PCM_FFT), pcmIm = new Float64Array(PCM_FFT);
function musicPcmFrame() {
  if (!music.freq) { music.freq = new Uint8Array(PCM_FFT / 2); music.wave = new Uint8Array(PCM_FFT); }
  if (!musicPlaying()) { music.freq.fill(0); music.wave.fill(128); return; } // paused: the bars fall back to rest
  const pcm = music.pcm, a = music.audio;
  const pos = Math.floor((a && isFinite(a.currentTime) ? a.currentTime : 0) * pcm.rate);
  pcmWave(pcm.data, pos, music.wave);
  pcmSpectrum(pcm.data, pos, music.freq);
}

/** The waveform around `pos`, as 0..255 bytes like `getByteTimeDomainData`. */
function pcmWave(data, pos, out) {
  const half = out.length / 2;
  for (let i = 0; i < out.length; i++) {
    const s = pos - half + i;
    const v = s >= 0 && s < data.length ? data[s] : 0;
    out[i] = Math.max(0, Math.min(255, Math.round((v * 0.5 + 0.5) * 255)));
  }
}

/** A 2048-point Hann-windowed spectrum ending at `pos`, as 0..255 bytes on the analyser's decibel scale. */
function pcmSpectrum(data, pos, out) {
  const N = PCM_FFT;
  for (let i = 0; i < N; i++) {
    const s = pos - N + i;
    pcmRe[i] = (s >= 0 && s < data.length ? data[s] : 0) * (0.5 - 0.5 * Math.cos((2 * Math.PI * i) / N));
    pcmIm[i] = 0;
  }
  for (let i = 1, j = 0; i < N; i++) {
    let bit = N >> 1;
    for (; j & bit; bit >>= 1) j &= ~bit;
    j |= bit;
    if (i < j) {
      const tr = pcmRe[i]; pcmRe[i] = pcmRe[j]; pcmRe[j] = tr;
      const ti = pcmIm[i]; pcmIm[i] = pcmIm[j]; pcmIm[j] = ti;
    }
  }
  for (let len = 2; len <= N; len <<= 1) {
    const ang = (-2 * Math.PI) / len, wr = Math.cos(ang), wi = Math.sin(ang);
    for (let i = 0; i < N; i += len) {
      let cwr = 1, cwi = 0;
      for (let j = 0; j < len / 2; j++) {
        const ur = pcmRe[i + j], ui = pcmIm[i + j];
        const vr = pcmRe[i + j + len / 2] * cwr - pcmIm[i + j + len / 2] * cwi;
        const vi = pcmRe[i + j + len / 2] * cwi + pcmIm[i + j + len / 2] * cwr;
        pcmRe[i + j] = ur + vr; pcmIm[i + j] = ui + vi;
        pcmRe[i + j + len / 2] = ur - vr; pcmIm[i + j + len / 2] = ui - vi;
        const nwr = cwr * wr - cwi * wi; cwi = cwr * wi + cwi * wr; cwr = nwr;
      }
    }
  }
  for (let k = 0; k < out.length; k++) {
    const mag = Math.sqrt(pcmRe[k] * pcmRe[k] + pcmIm[k] * pcmIm[k]) / N;
    out[k] = Math.max(0, Math.min(255, Math.round(((20 * Math.log10(mag + 1e-7) + 100) / 70) * 255)));
  }
}

/** Volume 0..1 and mute, remembered. A short ramp, so a mute does not click. */
function musicSetVolume(volume, muted) {
  music.volume = volume; music.muted = muted;
  musicSave("volume", volume); musicSave("muted", muted);
  musicApplyVolume();
  musicNotify();
}
function musicApplyVolume() {
  const a = musicElement(), level = music.muted ? 0 : music.volume;
  if (music.gain) { a.volume = 1; a.muted = false; music.gain.gain.setTargetAtTime(level, music.ctx.currentTime, 0.01); }
  else { a.volume = music.volume; a.muted = music.muted; }
}

/** Linux: a track as a `data:` URL. WebKitGTK streams a blob through a 2 MB ring buffer and reads it back wrong, so any
 *  bigger track jumped about and crackled; GStreamer reads a `data:` URL straight from memory. */
const musicDataUrl = (blob) => new Promise((ok, fail) => {
  const r = new FileReader();
  r.onload = () => ok(r.result); r.onerror = () => fail(r.error);
  r.readAsDataURL(blob);
});

async function musicPlay(i) {
  const t = music.tracks[i];
  if (!t || music.fetching) return;
  const a = musicElement();
  musicGraph();
  music.index = i; music.fetching = true; musicNotify();
  try {
    const args = { ...musicArgs(), id: t.id };
    const bytes = await invoke("music_audio", args);
    if (musicNow() !== t) return; // another track was picked meanwhile
    if (store.cfg.os === "linux") musicDecode(bytes, t);
    const blob = new Blob([bytes], { type: t.id.endsWith(".mp3") ? "audio/mpeg" : "audio/wav" });
    const url = store.cfg.os === "linux" ? await musicDataUrl(blob) : URL.createObjectURL(blob);
    if (musicNow() !== t) return; // stopped while it was being read
    if (music.url) URL.revokeObjectURL(music.url);
    a.src = music.url = url;
    await a.play();
    if ("mediaSession" in navigator && window.MediaMetadata) {
      navigator.mediaSession.metadata = new MediaMetadata({ title: t.title, album: t.album, artist: GAME_INFO[isRa2() ? "ra2" : "generals"].name });
    }
  } catch (e) {
    toast(`${t.title}: ${errText(e)}`, "bad");
  } finally {
    music.fetching = false; musicNotify();
  }
}

function musicToggle() {
  const a = musicElement();
  // `music.url`, not `a.src`: reading that back parses the whole URL, megabytes on Linux.
  if (music.index < 0 || !music.url) { musicLoad().then(() => music.tracks.length && musicPlay(music.shuffle ? musicRandom() : 0)); return; }
  musicGraph();
  if (a.paused) a.play().catch(() => {}); else a.pause();
}
const musicRandom = () => {
  if (music.tracks.length < 2) return 0;
  let n; do n = Math.floor(Math.random() * music.tracks.length); while (n === music.index);
  return n;
};
function musicNext(auto) {
  if (!music.tracks.length) return;
  if (music.shuffle) return musicPlay(musicRandom());
  const n = music.index + 1;
  if (n >= music.tracks.length) { if (auto && music.repeat === "off") { musicNotify(); return; } return musicPlay(0); }
  musicPlay(n);
}
function musicPrev() {
  if (!music.tracks.length) return;
  if (music.audio && music.audio.currentTime > 3) { music.audio.currentTime = 0; return; }
  musicPlay(music.index <= 0 ? music.tracks.length - 1 : music.index - 1);
}
/** A game is starting: it has its own music. */
function musicPause() { if (music.audio && !music.audio.paused) music.audio.pause(); }
/** The other game is on screen now: its tracks are not these. */
function musicStop() {
  if (music.audio) { music.audio.pause(); music.audio.removeAttribute("src"); music.audio.load(); }
  if (music.url) URL.revokeObjectURL(music.url);
  Object.assign(music, { url: "", index: -1, key: "", tracks: [], error: "", pcm: null });
  musicNotify();
}

// ---------------------------------------------------------------- visualisers
/** Register a canvas to be drawn every frame while it is in the document. `mode()` says how. */
function musicCanvas(canvas, mode) {
  const item = { canvas, mode };
  music.canvases.add(item);
  if (!music.raf) music.raf = requestAnimationFrame(musicFrame);
  return () => music.canvases.delete(item);
}

function musicFrame() {
  music.raf = 0;
  for (const item of [...music.canvases]) if (!item.canvas.isConnected) music.canvases.delete(item);
  if (!music.canvases.size) return;
  const live = (music.analyser || music.pcm) && musicPlaying();
  if (music.analyser) { music.analyser.getByteFrequencyData(music.freq); music.analyser.getByteTimeDomainData(music.wave); }
  else if (music.pcm) musicPcmFrame();
  const css = getComputedStyle(document.documentElement);
  const colors = { hue: css.getPropertyValue("--c-music").trim() || "#3dd6c6", line: css.getPropertyValue("--line").trim(), text: css.getPropertyValue("--text").trim() };
  const t = performance.now() / 1000;
  for (const { canvas, mode } of music.canvases) {
    const dpr = devicePixelRatio || 1, w = canvas.clientWidth, h = canvas.clientHeight;
    if (!w || !h) continue;
    if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) { canvas.width = Math.round(w * dpr); canvas.height = Math.round(h * dpr); }
    const g = canvas.getContext("2d");
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.clearRect(0, 0, w, h);
    const m = mode();
    if (m === "mini") drawMini(g, w, h, colors);
    else if (m === "scope") drawScope(g, w, h, colors, t);
    else if (m === "radar") drawRadar(g, w, h, colors, t);
    else drawBars(g, w, h, colors);
  }
  // Paused, the bars still fall back to rest; reduced motion gets a few frames a second.
  const slow = matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (slow || !live) setTimeout(() => { if (!music.raf) music.raf = requestAnimationFrame(musicFrame); }, slow ? 250 : 33);
  else music.raf = requestAnimationFrame(musicFrame);
}

/** `n` bands on a log scale from 40 Hz to 14 kHz, 0..1, smoothed so they rise fast and fall slowly. */
function musicBands(n, key = "main") {
  const out = new Array(n).fill(0);
  if (music.freq && (music.ctx || music.pcm)) {
    const nyq = (music.ctx ? music.ctx.sampleRate : music.pcm.rate) / 2, bins = music.freq.length, lo = Math.log(40), hi = Math.log(14000);
    for (let i = 0; i < n; i++) {
      const a = Math.max(1, Math.floor(Math.exp(lo + (hi - lo) * (i / n)) / nyq * bins));
      const b = Math.max(a + 1, Math.floor(Math.exp(lo + (hi - lo) * ((i + 1) / n)) / nyq * bins));
      let v = 0;
      for (let k = a; k < b && k < bins; k++) v = Math.max(v, music.freq[k]);
      out[i] = Math.pow(v / 255, 1.6) * (0.75 + 0.5 * (i / n)); // the top end is quieter: lift it a little
    }
  }
  const prev = music.smooth[key] || (music.smooth[key] = new Array(n).fill(0));
  for (let i = 0; i < n; i++) prev[i] = out[i] > prev[i] ? out[i] : prev[i] * 0.88 + out[i] * 0.12;
  return prev.map((v) => Math.min(1, v));
}

const withAlpha = (c, a) => `color-mix(in srgb, ${c} ${Math.round(a * 100)}%, transparent)`;
function rrect(g, x, y, w, h, r) { g.beginPath(); if (g.roundRect) g.roundRect(x, y, w, h, r); else g.rect(x, y, w, h); g.fill(); }

function drawGrid(g, w, h, c, cols, rows) {
  g.strokeStyle = c.line; g.lineWidth = 1;
  g.beginPath();
  for (let i = 1; i < rows; i++) { const y = Math.round(h * i / rows) + 0.5; g.moveTo(0, y); g.lineTo(w, y); }
  for (let i = 1; i < cols; i++) { const x = Math.round(w * i / cols) + 0.5; g.moveTo(x, 0); g.lineTo(x, h); }
  g.stroke();
}

/** Spectrum bars with falling peak caps over a faint reflection. */
function drawBars(g, w, h, c) {
  const n = Math.max(24, Math.min(72, Math.floor(w / 13)));
  const v = musicBands(n);
  const base = h * 0.78, slot = w / n, bw = Math.max(2, slot * 0.62);
  drawGrid(g, w, base, c, 1, 4);
  const grad = g.createLinearGradient(0, base, 0, 0);
  grad.addColorStop(0, withAlpha(c.hue, 0.55)); grad.addColorStop(0.6, c.hue); grad.addColorStop(1, `color-mix(in srgb, ${c.hue} 55%, white)`);
  const peaks = music.peaks.length === n ? music.peaks : (music.peaks = new Array(n).fill(0).map(() => ({ y: 0, hold: 0 })));
  for (let i = 0; i < n; i++) {
    const x = i * slot + (slot - bw) / 2, bh = Math.max(2, v[i] * (base - 8));
    g.fillStyle = grad; rrect(g, x, base - bh, bw, bh, Math.min(3, bw / 2));
    g.fillStyle = withAlpha(c.hue, 0.16); rrect(g, x, base + 3, bw, bh * 0.28, Math.min(3, bw / 2));
    const p = peaks[i];
    if (bh >= p.y) { p.y = bh; p.hold = 18; } else if (p.hold > 0) p.hold--; else p.y = Math.max(0, p.y - 1.6);
    if (p.y > 3) { g.fillStyle = c.text; g.globalAlpha = 0.85; g.fillRect(x, base - p.y - 4, bw, 2); g.globalAlpha = 1; }
  }
}

/** An oscilloscope trace on a tactical grid, with a glow. */
function drawScope(g, w, h, c, t) {
  drawGrid(g, w, h, c, 10, 4);
  g.strokeStyle = withAlpha(c.hue, 0.35); g.lineWidth = 1;
  g.beginPath(); g.moveTo(0, h / 2 + 0.5); g.lineTo(w, h / 2 + 0.5); g.stroke();
  const wave = music.wave;
  g.lineWidth = 2; g.strokeStyle = c.hue; g.shadowColor = c.hue; g.shadowBlur = 12; g.lineJoin = "round";
  g.beginPath();
  const pts = Math.min(w * 1.5, wave ? wave.length : 512);
  for (let i = 0; i < pts; i++) {
    const s = wave ? (wave[Math.floor(i / pts * wave.length)] - 128) / 128 : Math.sin(i / 40 + t * 2) * 0.02;
    const x = i / (pts - 1) * w, y = h / 2 + s * h * 0.44;
    i ? g.lineTo(x, y) : g.moveTo(x, y);
  }
  g.stroke();
  g.shadowBlur = 0;
}

/** Radial spectrum around a ring that breathes with the bass, under a rotating radar sweep. */
function drawRadar(g, w, h, c, t) {
  const n = 64, v = musicBands(n, "radar");
  const cx = w / 2, cy = h / 2, R = Math.min(w, h) / 2 - 6;
  const bass = (v[0] + v[1] + v[2] + v[3]) / 4;
  const r0 = R * (0.34 + bass * 0.08);
  g.strokeStyle = c.line; g.lineWidth = 1;
  g.setLineDash([3, 5]);
  for (const k of [0.55, 0.78, 1]) { g.beginPath(); g.arc(cx, cy, R * k, 0, Math.PI * 2); g.stroke(); }
  g.setLineDash([]);
  g.beginPath(); g.moveTo(cx - R, cy); g.lineTo(cx + R, cy); g.moveTo(cx, cy - R); g.lineTo(cx, cy + R); g.stroke();
  const a0 = (t * 0.9) % (Math.PI * 2);
  if (g.createConicGradient) {
    const sweep = g.createConicGradient(a0 - 0.9, cx, cy);
    sweep.addColorStop(0, "transparent"); sweep.addColorStop(0.14, withAlpha(c.hue, 0.32)); sweep.addColorStop(0.145, "transparent");
    g.fillStyle = sweep; g.beginPath(); g.arc(cx, cy, R, 0, Math.PI * 2); g.fill();
  }
  g.strokeStyle = withAlpha(c.hue, 0.8); g.lineWidth = 1.5;
  g.beginPath(); g.moveTo(cx, cy); g.lineTo(cx + Math.cos(a0 - 0.9 + 0.88) * R, cy + Math.sin(a0 - 0.9 + 0.88) * R); g.stroke();
  // mirrored left and right, low notes at the top
  g.lineCap = "round"; g.lineWidth = Math.max(2, (Math.PI * r0 / n) * 0.9); g.strokeStyle = c.hue; g.shadowColor = c.hue; g.shadowBlur = 8;
  g.beginPath();
  for (let i = 0; i < n; i++) {
    for (const side of [1, -1]) {
      const ang = -Math.PI / 2 + side * (i + 0.5) / n * Math.PI;
      const len = 3 + v[i] * (R - r0 - 4);
      g.moveTo(cx + Math.cos(ang) * r0, cy + Math.sin(ang) * r0);
      g.lineTo(cx + Math.cos(ang) * (r0 + len), cy + Math.sin(ang) * (r0 + len));
    }
  }
  g.stroke(); g.shadowBlur = 0;
  g.fillStyle = withAlpha(c.hue, 0.12 + bass * 0.3); g.beginPath(); g.arc(cx, cy, r0 - 4, 0, Math.PI * 2); g.fill();
}

/** The sidebar's few small bars. */
function drawMini(g, w, h, c) {
  const n = 5, v = musicBands(n * 3, "mini"), bw = 3, gap = (w - n * bw) / (n - 1);
  g.fillStyle = c.hue;
  for (let i = 0; i < n; i++) { const val = Math.max(v[i * 3], v[i * 3 + 1], v[i * 3 + 2]); const bh = Math.max(2, val * h); rrect(g, i * (bw + gap), h - bh, bw, bh, 1.5); }
}

// ---------------------------------------------------------------- the page
function musicIconBtn(ic, label, onclick, cls = "") {
  return h("button", { class: "mbtn " + cls, type: "button", "aria-label": label, title: label, onclick }, icon(ic));
}

function musicPage() {
  let mode = musicPref("vis", "bars");
  const canvas = h("canvas", { class: "mvis", "aria-hidden": "true" });
  const stopVis = musicCanvas(canvas, () => mode);
  const visPick = segmented("Visualiser", MUSIC_VIS, mode, (v) => { mode = v; musicSave("vis", v); });

  const album = h("span", { class: "malbum" }), title = h("h2", { class: "mtitle" });
  const cur = h("span", { class: "mtime" }, "0:00"), dur = h("span", { class: "mtime" }, "0:00");
  const seek = h("input", { type: "range", class: "mseek", min: "0", max: "1000", value: "0", "aria-label": "Position in the track" });
  let seeking = false;
  seek.addEventListener("input", () => { seeking = true; const a = music.audio; if (a && a.duration) cur.textContent = musicTime(seek.value / 1000 * a.duration); });
  seek.addEventListener("change", () => { const a = music.audio; if (a && isFinite(a.duration)) a.currentTime = seek.value / 1000 * a.duration; seeking = false; });

  const playBtn = h("button", { class: "mplay", type: "button", onclick: () => musicToggle() });
  const shuffleBtn = musicIconBtn("shuffle", "Shuffle", () => { music.shuffle = !music.shuffle; musicSave("shuffle", music.shuffle); musicNotify(); });
  const repeatBtn = musicIconBtn("repeat", "Repeat", () => { music.repeat = { off: "all", all: "one", one: "off" }[music.repeat]; musicSave("repeat", music.repeat); musicNotify(); });
  const muteBtn = musicIconBtn("volume", "Mute", () => musicSetVolume(music.volume || 0.7, !music.muted));
  const vol = h("input", { type: "range", class: "mvol", min: "0", max: "100", "aria-label": "Volume" });
  vol.addEventListener("input", () => musicSetVolume(vol.value / 100, false));

  const list = h("div", { class: "mlist", role: "list" });
  const count = h("p", { class: "head-sub" });
  const body = h("div", { class: "stack" });

  const player = h("div", { class: "card mplayer" },
    h("div", { class: "mstage" }, canvas, h("div", { class: "mvispick" }, visPick.el)),
    h("div", { class: "mnow" }, album, title),
    h("div", { class: "mseekrow" }, cur, seek, dur),
    h("div", { class: "mctrls" },
      h("div", { class: "mside" }, shuffleBtn),
      h("div", { class: "mmain" }, musicIconBtn("skipprev", "Previous track", () => musicPrev()), playBtn, musicIconBtn("skipnext", "Next track", () => musicNext())),
      h("div", { class: "mside end" }, repeatBtn, muteBtn, vol)));

  let listKey = "";
  function drawList() {
    const key = `${music.key}|${music.tracks.length}|${music.index}|${musicPlaying()}|${music.fetching}`;
    if (key === listKey) return;
    listKey = key;
    const rows = [];
    let lastAlbum = null, n = 0;
    music.tracks.forEach((t, i) => {
      if (t.album !== lastAlbum) { lastAlbum = t.album; n = 0; rows.push(h("div", { class: "malbumhead", role: "presentation" }, t.album)); }
      n++;
      const now = i === music.index;
      const mark = now && music.fetching ? h("span", { class: "spin", "aria-hidden": "true" })
        : now ? h("span", { class: "meq" + (musicPlaying() ? " on" : ""), "aria-hidden": "true" }, h("i"), h("i"), h("i"))
        : h("span", { class: "mnum" }, String(n));
      rows.push(h("button", { class: "mrow", type: "button", role: "listitem", "aria-current": now ? "true" : null, onclick: () => (now ? musicToggle() : musicPlay(i)) },
        h("span", { class: "mmark" }, mark), h("span", { class: "mrowtitle" }, t.title), t.note ? h("span", { class: "mnote" }, t.note) : null));
    });
    list.replaceChildren(...rows);
  }

  function draw() {
    const t = musicNow(), playing = musicPlaying();
    const albums = new Set(music.tracks.map((x) => x.album)).size;
    count.textContent = music.tracks.length ? `${music.tracks.length} tracks${albums > 1 ? ` from ${albums} albums` : ""}, from your own game files.` : "The soundtrack, from your own game files.";
    album.textContent = t ? [t.album, t.note].filter(Boolean).join(" \u00b7 ") : music.tracks.length ? "Ready" : "";
    title.textContent = t ? t.title : music.tracks.length ? "Pick a track, or press play" : "";
    fill(playBtn, icon(playing ? "pause" : "play"));
    playBtn.setAttribute("aria-label", playing ? "Pause" : "Play"); playBtn.title = playing ? "Pause" : "Play";
    playBtn.disabled = !music.tracks.length;
    shuffleBtn.setAttribute("aria-pressed", String(music.shuffle));
    repeatBtn.setAttribute("aria-pressed", String(music.repeat !== "off"));
    fill(repeatBtn, icon(music.repeat === "one" ? "repeatone" : "repeat"));
    repeatBtn.title = repeatBtn.ariaLabel = { off: "Repeat is off", all: "Repeating the list", one: "Repeating this track" }[music.repeat];
    vol.value = String(Math.round((music.muted ? 0 : music.volume) * 100));
    fill(muteBtn, icon(music.muted || music.volume === 0 ? "volmute" : "volume"));
    muteBtn.title = muteBtn.ariaLabel = music.muted ? "Unmute" : "Mute";
    player.classList.toggle("playing", playing);
    if (music.loading) body.replaceChildren(h("div", { class: "card" }, skeletonLines(6)));
    else if (music.error) body.replaceChildren(callout("bad", music.error, h("button", { class: "btn small", onclick: () => { music.key = ""; musicLoad(); } }, "Try again")));
    else if (!musicArgs().gameDir) body.replaceChildren(h("div", { class: "card" }, emptyState("music", "No game files yet", "The music comes from your own copy of the game.", h("button", { class: "btn", onclick: () => go("settings") }, "Find game files"))));
    else { drawList(); if (!list.parentNode || body.firstChild !== list.parentNode) body.replaceChildren(h("div", { class: "card mlistcard" }, list)); }
  }
  function tick() {
    const a = music.audio;
    dur.textContent = musicTime(a && a.duration); // here, not in draw(): WebKitGTK may only know it a moment after the start
    if (a && !seeking) { cur.textContent = musicTime(a.currentTime); seek.value = a.duration ? String(Math.round(a.currentTime / a.duration * 1000)) : "0"; }
    seek.style.setProperty("--p", `${seek.value / 10}%`);
  }
  const timer = setInterval(tick, 250);
  music.listeners.add(draw);
  const onKey = (e) => {
    if (e.code !== "Space" || e.target.closest("input, textarea, select, button") || !el.isConnected) return;
    e.preventDefault(); musicToggle();
  };
  document.addEventListener("keydown", onKey);

  const el = h("div", { class: "page" }, h("div", { class: "page-head" }, h("div", { class: "head-text" }, h("h1", {}, "Music"), count)), player, body);
  musicLoad();
  draw(); tick();
  return { el, dispose() { clearInterval(timer); music.listeners.delete(draw); stopVis(); document.removeEventListener("keydown", onKey); } };
}

// ---------------------------------------------------------------- the sidebar's now playing
/** Above the status box at the foot of the sidebar while a track is loaded: tiny bars, the title and album, play/pause
 *  and next, and the position as a line along the bottom edge. A click on the title opens the Music page. */
function musicMini() {
  const canvas = h("canvas", { class: "mminivis", "aria-hidden": "true" });
  const title = h("b"), sub = h("span");
  const play = h("button", { class: "mminibtn main", type: "button", onclick: () => musicToggle() });
  const next = h("button", { class: "mminibtn hide-narrow", type: "button", "aria-label": "Next track", title: "Next track", onclick: () => musicNext() }, icon("skipnext"));
  const bar = h("i");
  const el = h("div", { class: "mmini", role: "region", "aria-label": "Now playing", hidden: true },
    h("button", { class: "mminiinfo", type: "button", title: "Open the music player", onclick: () => go("music") }, canvas, h("span", { class: "mminitext" }, title, sub)),
    play, next, h("span", { class: "mminipos", "aria-hidden": "true" }, bar));
  let stopVis = null, timer = 0;
  const pos = () => { const a = music.audio; bar.style.setProperty("--p", a && a.duration ? `${(a.currentTime / a.duration) * 100}%` : "0%"); };
  function draw() {
    const t = musicNow(), playing = musicPlaying();
    const show = !!t && !!music.url;
    if (show && el.hidden) { el.hidden = false; el.classList.add("arriving"); setTimeout(() => el.classList.remove("arriving"), 260); }
    if (!show) el.hidden = true;
    if (show && !stopVis) { stopVis = musicCanvas(canvas, () => "mini"); timer = setInterval(pos, 500); }
    if (!show && stopVis) { stopVis(); stopVis = null; clearInterval(timer); }
    title.textContent = t ? t.title : "";
    sub.textContent = t ? t.album : "";
    el.querySelector(".mminiinfo").title = t ? `${t.title}, ${t.album}. Open the music player` : "";
    fill(play, icon(playing ? "pause" : "play"));
    play.setAttribute("aria-label", playing ? "Pause" : "Play"); play.title = playing ? "Pause" : "Play";
    el.classList.toggle("playing", playing);
    pos();
  }
  music.listeners.add(draw);
  draw();
  return el;
}
