//! Built-in software synthesizer for `.sfx` (layered parametric sound effects) and `.song`
//! (tiny text tracker) files.
//!
//! Sound target: "Renaissance dance floor played by a chip" – plucked triangles for the lute,
//! narrow low-passed pulses for shawms, saw drones, sine recorders and noise drums.
//!
//! Everything is rendered offline into a [`Pcm`] buffer (interleaved stereo `f32`). Rendering is
//! fully deterministic: noise comes from a fixed-seed xorshift generator.
//!
//! See [`parse_sfx`] and [`parse_song`] for the text formats.

use std::f32::consts::TAU;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;

use anyhow::{Context, Result, anyhow, bail};

/// Default output sample rate.
pub const SAMPLE_RATE: u32 = 44_100;

/// Minimum attack time (s) to avoid clicks.
const MIN_ATTACK: f32 = 0.002;
/// Minimum release time (s) to avoid clicks.
const MIN_RELEASE: f32 = 0.002;
/// Steepness of the exponential decay/release curves.
const CURVE_K: f32 = 4.5;
/// Samples below this level at the end of a sound effect are trimmed.
const SILENCE: f32 = 1.0e-4;
/// Songs are scaled down if their peak (after master volume) would exceed this before soft clipping.
const MAX_DRIVE: f32 = 1.2;

// ---------------------------------------------------------------------------------------------
// PCM
// ---------------------------------------------------------------------------------------------

/// Rendered audio, interleaved stereo f32 (-1..1).
#[derive(Clone, Debug, Default)]
pub struct Pcm {
    pub rate: u32,
    /// Interleaved L,R.
    pub samples: Vec<f32>,
    /// Frame index (not sample index) where looping restarts, if the song loops.
    pub loop_start: Option<usize>,
    /// Frame index where each pattern row starts, in order of play (for hot-reload position mapping).
    pub row_starts: Vec<usize>,
}

impl Pcm {
    /// Number of stereo frames.
    pub fn frames(&self) -> usize {
        self.samples.len() / 2
    }

    /// Duration in seconds.
    pub fn duration(&self) -> f32 {
        if self.rate == 0 { 0.0 } else { self.frames() as f32 / self.rate as f32 }
    }

    /// Largest absolute sample value.
    pub fn peak(&self) -> f32 {
        self.samples.iter().fold(0.0f32, |m, s| m.max(s.abs()))
    }
}

// ---------------------------------------------------------------------------------------------
// Layers (shared by sfx and song instruments)
// ---------------------------------------------------------------------------------------------

/// Oscillator waveform.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Triangle,
    Square,
    Saw,
    Noise,
}

/// Drum presets (`drum=...`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drum {
    Kick,
    Snare,
    Hat,
    Frame,
    Tom,
    Clap,
}

/// One voice: oscillator + pitch modulation + envelope + filters.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub wave: Wave,
    /// Pulse width of the square wave (0..1).
    pub duty: f32,
    /// Start frequency in Hz (for noise: sample-and-hold rate).
    pub freq: f32,
    /// Linear pitch slide in Hz per second.
    pub slide: f32,
    /// Exponential glide target in Hz, reached at the end of the layer.
    pub to: Option<f32>,
    pub delay: f32,
    pub attack: f32,
    pub hold: f32,
    pub decay: f32,
    /// Sustain level 0..1.
    pub sustain: f32,
    pub sustain_time: f32,
    pub release: f32,
    /// (rate Hz, depth as fraction of freq).
    pub vibrato: (f32, f32),
    /// (rate Hz, depth 0..1).
    pub tremolo: (f32, f32),
    /// Arpeggio semitone offsets.
    pub arp: Vec<f32>,
    /// Seconds per arpeggio step.
    pub arp_step: f32,
    pub lowpass: Option<f32>,
    pub highpass: Option<f32>,
    /// Amount (0..1) of white noise mixed into a tonal wave (used by drum presets).
    pub noise: f32,
    pub volume: f32,
    /// -1 (left) .. 1 (right).
    pub pan: f32,
    /// Octave transposition.
    pub octave: i32,
    pub drum: Option<Drum>,
}

impl Default for Layer {
    fn default() -> Self {
        Layer {
            wave: Wave::Sine,
            duty: 0.5,
            freq: 440.0,
            slide: 0.0,
            to: None,
            delay: 0.0,
            attack: 0.005,
            hold: 0.0,
            decay: 0.2,
            sustain: 0.0,
            sustain_time: 0.0,
            release: 0.05,
            vibrato: (0.0, 0.0),
            tremolo: (0.0, 0.0),
            arp: Vec::new(),
            arp_step: 0.05,
            lowpass: None,
            highpass: None,
            noise: 0.0,
            volume: 1.0,
            pan: 0.0,
            octave: 0,
            drum: None,
        }
    }
}

impl Layer {
    /// A layer preset for the given drum.
    pub fn drum(drum: Drum) -> Layer {
        let base = Layer { drum: Some(drum), attack: 0.001, sustain: 0.0, release: 0.01, ..Layer::default() };
        match drum {
            Drum::Kick => Layer { freq: 150.0, to: Some(42.0), decay: 0.35, noise: 0.04, ..base },
            Drum::Snare => Layer {
                wave: Wave::Triangle,
                freq: 200.0,
                to: Some(140.0),
                noise: 0.7,
                decay: 0.16,
                highpass: Some(120.0),
                lowpass: Some(9000.0),
                volume: 0.8,
                ..base
            },
            Drum::Hat => Layer {
                wave: Wave::Noise,
                freq: 1.0e6,
                decay: 0.045,
                highpass: Some(7000.0),
                volume: 0.5,
                ..base
            },
            Drum::Frame => {
                Layer { freq: 125.0, to: Some(78.0), noise: 0.28, decay: 0.26, lowpass: Some(2200.0), ..base }
            }
            Drum::Tom => Layer { freq: 190.0, to: Some(115.0), noise: 0.08, decay: 0.3, ..base },
            Drum::Clap => Layer {
                wave: Wave::Noise,
                freq: 1.0e6,
                decay: 0.12,
                highpass: Some(900.0),
                lowpass: Some(5000.0),
                volume: 0.7,
                ..base
            },
        }
    }

    fn attack_eff(&self) -> f32 {
        self.attack.max(MIN_ATTACK)
    }

    fn release_eff(&self) -> f32 {
        self.release.max(MIN_RELEASE)
    }

    /// Seconds from note-on until the release phase starts when played as a one-shot.
    pub fn one_shot_gate(&self) -> f32 {
        self.attack_eff() + self.hold + self.decay + self.sustain_time
    }

    /// Length in seconds of the layer played as a one-shot, including `delay`.
    /// Layers without sustain are over when the decay ends.
    pub fn length(&self) -> f32 {
        if self.sustain <= 0.0 {
            self.delay + self.attack_eff() + self.hold + self.decay
        } else {
            self.delay + self.one_shot_gate() + self.release_eff()
        }
    }

    /// Envelope level while the gate is held, `t` seconds after note-on.
    fn shape(&self, t: f32) -> f32 {
        let a = self.attack_eff();
        if t < a {
            return t / a;
        }
        let t = t - a;
        if t < self.hold {
            return 1.0;
        }
        let t = t - self.hold;
        let s = self.sustain.clamp(0.0, 1.0);
        if t < self.decay { s + (1.0 - s) * curve(t / self.decay) } else { s }
    }
}

/// Exponential-ish falling curve from 1 (x=0) to 0 (x=1).
fn curve(x: f32) -> f32 {
    let e = (-CURVE_K).exp();
    ((-CURVE_K * x).exp() - e) / (1.0 - e)
}

// ---------------------------------------------------------------------------------------------
// Sound effects
// ---------------------------------------------------------------------------------------------

/// A parsed `.sfx` file.
#[derive(Clone, Debug, PartialEq)]
pub struct Sfx {
    pub layers: Vec<Layer>,
    /// Master volume.
    pub volume: f32,
    /// Explicit length in seconds; otherwise derived from the layer envelopes.
    pub length: Option<f32>,
}

impl Sfx {
    /// Length in seconds (explicit or derived from envelopes).
    pub fn length(&self) -> f32 {
        self.length.unwrap_or_else(|| self.layers.iter().map(Layer::length).fold(0.0, f32::max))
    }
}

/// Parses a `.sfx` file.
///
/// ```text
/// volume: 0.8           # optional master volume
/// length: 0.5           # optional, seconds
/// layer: wave=sine freq=220 decay=1.8 vibrato=4:0.01
/// layer: drum=snare volume=0.5
/// ```
pub fn parse_sfx(src: &str) -> Result<Sfx> {
    let mut sfx = Sfx { layers: Vec::new(), volume: 1.0, length: None };
    for (i, raw) in src.lines().enumerate() {
        let ln = i + 1;
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        let (key, value) = split_key(line);
        match key {
            "layer" => sfx.layers.push(parse_layer(value, ln, false)?),
            "volume" => sfx.volume = parse_num("volume", value.trim(), ln)?,
            "length" => {
                let len = parse_num("length", value.trim(), ln)?;
                if len <= 0.0 {
                    bail!("line {ln}: length must be positive");
                }
                sfx.length = Some(len);
            }
            _ => bail!("line {ln}: unknown key `{key}` (expected `layer:`, `volume:` or `length:`)"),
        }
    }
    if sfx.layers.is_empty() {
        bail!("sfx has no `layer:` lines");
    }
    Ok(sfx)
}

/// Renders a sound effect: stereo, no loop, trailing silence trimmed.
pub fn render_sfx(sfx: &Sfx, rate: u32) -> Pcm {
    let rate = rate.max(1);
    let len = sfx.length();
    let frames = ((len * rate as f32).ceil() as usize).max(1);
    let mut buf = vec![0.0f32; frames * 2];
    for (i, layer) in sfx.layers.iter().enumerate() {
        let voice = Voice {
            layer,
            start: 0.0,
            freq: layer.freq,
            gate: layer.one_shot_gate(),
            vel: 1.0,
            seed: 0x9E37_79B9_7F4A_7C15 ^ (i as u64 + 1),
        };
        render_voice(&voice, rate, &mut buf);
    }
    if let Some(forced) = sfx.length {
        let natural = sfx.layers.iter().map(Layer::length).fold(0.0, f32::max);
        if forced < natural {
            fade_out(&mut buf, (0.005 * rate as f32) as usize);
        }
    }
    for s in &mut buf {
        *s = soft_clip(*s * sfx.volume);
    }
    if sfx.length.is_none() {
        let last = buf.iter().rposition(|s| s.abs() > SILENCE).map_or(0, |i| i / 2 + 1);
        buf.truncate(last.max(1) * 2);
    }
    Pcm { rate, samples: buf, loop_start: None, row_starts: Vec::new() }
}

// ---------------------------------------------------------------------------------------------
// Songs
// ---------------------------------------------------------------------------------------------

/// A song instrument: one or more layers summed.
#[derive(Clone, Debug, PartialEq)]
pub struct Instrument {
    pub name: String,
    pub layers: Vec<Layer>,
}

impl Instrument {
    /// Drum instruments always play their full envelope, independent of following tokens.
    pub fn one_shot(&self) -> bool {
        self.layers.iter().any(|l| l.drum.is_some())
    }
}

/// One row of one track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cell {
    /// `-`: continue the previous note.
    Hold,
    /// `.`: release / rest.
    Off,
    /// A note with frequency (Hz, before instrument transposition) and velocity.
    Note { freq: f32, vel: f32 },
    /// `x`/`X`: one-shot trigger at the instrument's own frequency.
    Trigger { vel: f32 },
}

/// One track of a pattern.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    /// Index into [`Song::instruments`].
    pub instrument: usize,
    pub cells: Vec<Cell>,
}

/// A pattern: tracks with equal row counts.
#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    pub name: String,
    pub rows: usize,
    pub tracks: Vec<Track>,
}

/// A parsed `.song` file.
#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    /// Beats per minute.
    pub tempo: f32,
    pub rows_per_beat: u32,
    /// 0..0.5: odd rows are delayed by this fraction of a row.
    pub swing: f32,
    pub volume: f32,
    pub instruments: Vec<Instrument>,
    pub patterns: Vec<Pattern>,
    /// Indices into [`Song::patterns`].
    pub order: Vec<usize>,
    /// Order index to jump back to when looping.
    pub loop_to: Option<usize>,
}

impl Default for Song {
    fn default() -> Self {
        Song {
            tempo: 120.0,
            rows_per_beat: 2,
            swing: 0.0,
            volume: 0.8,
            instruments: Vec::new(),
            patterns: Vec::new(),
            order: Vec::new(),
            loop_to: None,
        }
    }
}

impl Song {
    /// Seconds per row.
    pub fn row_duration(&self) -> f64 {
        60.0 / (self.tempo as f64 * self.rows_per_beat as f64)
    }

    /// Total number of rows in play order.
    pub fn total_rows(&self) -> usize {
        self.order.iter().map(|&p| self.patterns[p].rows).sum()
    }

    /// Musical length in seconds (without release tails).
    pub fn duration(&self) -> f64 {
        self.total_rows() as f64 * self.row_duration()
    }
}

const RESERVED: &[&str] =
    &["tempo", "rows-per-beat", "swing", "volume", "order", "loop", "instrument", "pattern"];

/// Parses a `.song` file. Returns the song and a list of (non-fatal) warnings.
///
/// ```text
/// tempo: 132
/// rows-per-beat: 2
/// instrument lute: wave=triangle decay=0.25 volume=0.6
/// instrument drum: drum=frame
/// pattern A
///   lute: D3 A3 D4 A3 | F3 - . .
///   drum: X  .  x  x  | x  . x .
/// order: A A
/// loop: 0
/// ```
pub fn parse_song(src: &str) -> Result<(Song, Vec<String>)> {
    let mut song = Song::default();
    let mut warnings = Vec::new();
    let mut current: Option<usize> = None;
    // Per pattern: (instrument, cells, line).
    let mut raw_tracks: Vec<Vec<(usize, Vec<Cell>, usize)>> = Vec::new();
    let mut pattern_lines: Vec<usize> = Vec::new();
    let mut order_names: Vec<(String, usize)> = Vec::new();
    let mut loop_spec: Option<(usize, usize)> = None;

    for (i, raw) in src.lines().enumerate() {
        let ln = i + 1;
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        let first = line.split_whitespace().next().unwrap_or("");
        if first == "instrument" {
            current = None;
            let rest = line["instrument".len()..].trim();
            let (name, params) = match rest.split_once(':') {
                Some((n, p)) => (n.trim(), p),
                None => rest.split_once(char::is_whitespace).map_or((rest, ""), |(n, p)| (n, p)),
            };
            check_name(name, ln)?;
            if RESERVED.contains(&name) {
                bail!("line {ln}: `{name}` is a reserved word and cannot name an instrument");
            }
            let layer = parse_layer(params, ln, true)?;
            match song.instruments.iter_mut().find(|i| i.name == name) {
                Some(inst) => inst.layers.push(layer),
                None => song.instruments.push(Instrument { name: name.to_string(), layers: vec![layer] }),
            }
            continue;
        }
        if first == "pattern" {
            let name = line["pattern".len()..].trim().trim_end_matches(':').trim();
            check_name(name, ln)?;
            if song.patterns.iter().any(|p| p.name == name) {
                bail!("line {ln}: duplicate pattern `{name}`");
            }
            song.patterns.push(Pattern { name: name.to_string(), rows: 0, tracks: Vec::new() });
            raw_tracks.push(Vec::new());
            pattern_lines.push(ln);
            current = Some(song.patterns.len() - 1);
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            bail!("line {ln}: expected `key: value`, `instrument NAME: ...` or `pattern NAME`");
        };
        let key = key.trim();
        let value = value.trim();
        match key {
            "tempo" => {
                current = None;
                song.tempo = parse_num(key, value, ln)?;
                if !(1.0..=2000.0).contains(&song.tempo) {
                    bail!("line {ln}: tempo out of range");
                }
            }
            "rows-per-beat" => {
                current = None;
                song.rows_per_beat = value
                    .parse::<u32>()
                    .ok()
                    .filter(|&n| (1..=64).contains(&n))
                    .ok_or_else(|| anyhow!("line {ln}: bad rows-per-beat `{value}`"))?;
            }
            "swing" => {
                current = None;
                song.swing = parse_num(key, value, ln)?.clamp(0.0, 0.5);
            }
            "volume" => {
                current = None;
                song.volume = parse_num(key, value, ln)?;
            }
            "order" => {
                current = None;
                order_names.extend(value.split_whitespace().map(|s| (s.to_string(), ln)));
            }
            "loop" => {
                current = None;
                let idx =
                    value.parse::<usize>().map_err(|_| anyhow!("line {ln}: bad loop index `{value}`"))?;
                loop_spec = Some((idx, ln));
            }
            _ => {
                let Some(p) = current else {
                    bail!("line {ln}: unknown key `{key}` (track lines must follow `pattern NAME`)");
                };
                let inst = song
                    .instruments
                    .iter()
                    .position(|i| i.name == key)
                    .ok_or_else(|| anyhow!("line {ln}: unknown instrument `{key}`"))?;
                let cells = value
                    .replace('|', " ")
                    .split_whitespace()
                    .map(|tok| parse_cell(tok).ok_or_else(|| anyhow!("line {ln}: bad token `{tok}`")))
                    .collect::<Result<Vec<_>>>()?;
                raw_tracks[p].push((inst, cells, ln));
            }
        }
    }

    for (p, tracks) in raw_tracks.into_iter().enumerate() {
        let pat = &mut song.patterns[p];
        pat.rows = tracks.iter().map(|t| t.1.len()).max().unwrap_or(0);
        if tracks.is_empty() {
            warnings.push(format!("line {}: pattern `{}` has no tracks", pattern_lines[p], pat.name));
        }
        for (inst, mut cells, ln) in tracks {
            if cells.len() < pat.rows {
                warnings.push(format!(
                    "line {ln}: track `{}` in pattern `{}` has {} rows, padded to {}",
                    song.instruments[inst].name,
                    pat.name,
                    cells.len(),
                    pat.rows
                ));
                cells.resize(pat.rows, Cell::Hold);
            }
            pat.tracks.push(Track { instrument: inst, cells });
        }
    }

    for (name, ln) in &order_names {
        let p = song
            .patterns
            .iter()
            .position(|p| &p.name == name)
            .ok_or_else(|| anyhow!("line {ln}: unknown pattern `{name}` in order"))?;
        song.order.push(p);
    }
    if order_names.is_empty() && !song.patterns.is_empty() {
        warnings.push("no `order:` given, playing all patterns in definition order".to_string());
        song.order = (0..song.patterns.len()).collect();
    }
    if let Some((idx, ln)) = loop_spec {
        if idx >= song.order.len() {
            bail!("line {ln}: loop index {idx} out of range (order has {} entries)", song.order.len());
        }
        song.loop_to = Some(idx);
    }
    Ok((song, warnings))
}

/// A note that is currently sounding on a track.
#[derive(Clone, Copy)]
struct OpenNote {
    start: f64,
    freq: f32,
    vel: f32,
}

/// Renders the full order once. `loop_start` marks the frame where the `loop` order entry
/// begins; release tails at the end of a looping song are wrapped around into the loop region
/// so the loop is seamless.
pub fn render_song(song: &Song, rate: u32) -> Pcm {
    let rate = rate.max(1);
    let row_dur = song.row_duration();
    let to_frame = |t: f64| (t * rate as f64).round() as usize;

    // Voice events: (instrument, start, freq, gate, vel).
    let mut events: Vec<(usize, f64, f32, f32, f32)> = Vec::new();
    // Sounding notes per track key (instrument, occurrence within pattern).
    let mut open: Vec<((usize, usize), OpenNote)> = Vec::new();
    let mut row_starts = Vec::with_capacity(song.total_rows());
    let mut order_rows = Vec::with_capacity(song.order.len());
    let mut global = 0usize;

    let close = |events: &mut Vec<_>, inst: usize, note: OpenNote, t: f64| {
        events.push((inst, note.start, note.freq, (t - note.start) as f32, note.vel));
    };

    for &p in &song.order {
        let pat = &song.patterns[p];
        order_rows.push(global);
        let pat_start = global as f64 * row_dur;
        let mut keys = Vec::with_capacity(pat.tracks.len());
        for (i, t) in pat.tracks.iter().enumerate() {
            let occ = pat.tracks[..i].iter().filter(|o| o.instrument == t.instrument).count();
            keys.push((t.instrument, occ));
        }
        // Tracks that do not appear in this pattern fall silent.
        open.retain(|(key, note)| {
            let keep = keys.contains(key);
            if !keep {
                close(&mut events, key.0, *note, pat_start);
            }
            keep
        });
        for r in 0..pat.rows {
            let mut t = (global + r) as f64 * row_dur;
            if r % 2 == 1 {
                t += song.swing as f64 * row_dur;
            }
            row_starts.push(to_frame(t));
            for (track, &key) in pat.tracks.iter().zip(&keys) {
                let inst = &song.instruments[track.instrument];
                let (freq, vel) = match track.cells[r] {
                    Cell::Hold => continue,
                    Cell::Off => {
                        if let Some(pos) = open.iter().position(|(k, _)| *k == key) {
                            let (_, note) = open.swap_remove(pos);
                            close(&mut events, key.0, note, t);
                        }
                        continue;
                    }
                    Cell::Note { freq, vel } => (freq, vel),
                    Cell::Trigger { vel } => (f32::NAN, vel),
                };
                if let Some(pos) = open.iter().position(|(k, _)| *k == key) {
                    let (_, note) = open.swap_remove(pos);
                    close(&mut events, key.0, note, t);
                }
                if freq.is_nan() || inst.one_shot() {
                    // One-shot: gate determined by each layer's own envelope (NaN marker).
                    events.push((track.instrument, t, freq, f32::NAN, vel));
                } else {
                    open.push((key, OpenNote { start: t, freq, vel }));
                }
            }
        }
        global += pat.rows;
    }
    let end_t = global as f64 * row_dur;
    for (key, note) in std::mem::take(&mut open) {
        close(&mut events, key.0, note, end_t);
    }

    // Expand events into voices.
    let mut voices = Vec::new();
    for (n, &(inst, start, freq, gate, vel)) in events.iter().enumerate() {
        for (li, layer) in song.instruments[inst].layers.iter().enumerate() {
            // Triggers play at the layer's own frequency; notes keep any glide ratio.
            let freq = if freq.is_nan() { layer.freq } else { freq };
            let gate = if gate.is_nan() { layer.one_shot_gate() } else { gate };
            let seed = 0x2545_F491_4F6C_DD1D ^ ((n as u64) << 8 | li as u64);
            voices.push(Voice { layer, start, freq, gate, vel, seed });
        }
    }

    let end_frame = to_frame(end_t);
    let total = voices.iter().map(|v| voice_frames(v, rate).1).max().unwrap_or(0).max(end_frame).max(1);
    let mut buf = vec![0.0f32; total * 2];
    for v in &voices {
        render_voice(v, rate, &mut buf);
    }

    let loop_start = song.loop_to.map(|i| order_rows[i]).map(|row| row_starts.get(row).copied().unwrap_or(0));
    match loop_start {
        Some(ls) if ls < end_frame => {
            // Wrap the tail into the loop region.
            let region = end_frame - ls;
            for f in end_frame..total {
                let dst = ls + (f - end_frame) % region;
                buf[dst * 2] += buf[f * 2];
                buf[dst * 2 + 1] += buf[f * 2 + 1];
            }
            buf.truncate(end_frame * 2);
        }
        _ => {
            let last = buf.iter().rposition(|s| s.abs() > SILENCE).map_or(0, |i| i / 2 + 1);
            buf.truncate(last.max(end_frame).max(1) * 2);
        }
    }
    // Normalize hot mixes so the soft clipper only shaves peaks instead of distorting.
    let raw_peak = buf.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let gain = if raw_peak * song.volume > MAX_DRIVE { MAX_DRIVE / raw_peak } else { song.volume };
    for s in &mut buf {
        *s = soft_clip(*s * gain);
    }
    let loop_start = loop_start.filter(|&ls| ls < end_frame);
    Pcm { rate, samples: buf, loop_start, row_starts }
}

// ---------------------------------------------------------------------------------------------
// Files
// ---------------------------------------------------------------------------------------------

/// Convenience: parse+render depending on file extension "sfx" or "song".
pub fn render_file(path: &Path, rate: u32) -> Result<(Pcm, Vec<String>)> {
    let src = crate::vfs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "sfx" => {
            let sfx = parse_sfx(&src).with_context(|| format!("in {}", path.display()))?;
            Ok((render_sfx(&sfx, rate), Vec::new()))
        }
        "song" => {
            let (song, warnings) = parse_song(&src).with_context(|| format!("in {}", path.display()))?;
            Ok((render_song(&song, rate), warnings))
        }
        _ => bail!("{}: unknown audio file type (expected .sfx or .song)", path.display()),
    }
}

/// Writes 16-bit PCM WAV.
pub fn write_wav(pcm: &Pcm, path: &Path) -> Result<()> {
    let data_len = (pcm.frames() * 4) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&2u16.to_le_bytes()); // channels
    out.extend_from_slice(&pcm.rate.to_le_bytes());
    out.extend_from_slice(&(pcm.rate * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in &pcm.samples[..pcm.frames() * 2] {
        let v = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    let mut f = std::fs::File::create(path).with_context(|| format!("creating {}", path.display()))?;
    f.write_all(&out).with_context(|| format!("writing {}", path.display()))?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Parsing helpers
// ---------------------------------------------------------------------------------------------

fn strip_comment(line: &str) -> &str {
    line.split_once('#').map_or(line, |(a, _)| a)
}

/// Splits `key: value` or `key value`.
fn split_key(line: &str) -> (&str, &str) {
    let end = line.find(|c: char| c == ':' || c.is_whitespace()).unwrap_or(line.len());
    let key = &line[..end];
    let rest = line[end..].trim_start();
    (key, rest.strip_prefix(':').unwrap_or(rest))
}

fn check_name(name: &str, ln: usize) -> Result<()> {
    if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '\'') {
        bail!("line {ln}: bad name `{name}`");
    }
    Ok(())
}

fn parse_num(key: &str, value: &str, ln: usize) -> Result<f32> {
    value
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| anyhow!("line {ln}: bad number `{value}` for `{key}`"))
}

fn parse_pair(key: &str, value: &str, ln: usize) -> Result<(f32, f32)> {
    let (a, b) = value.split_once(':').ok_or_else(|| anyhow!("line {ln}: `{key}` expects rate:depth"))?;
    Ok((parse_num(key, a, ln)?, parse_num(key, b, ln)?))
}

fn parse_drum(value: &str, ln: usize) -> Result<Drum> {
    Ok(match value {
        "kick" => Drum::Kick,
        "snare" => Drum::Snare,
        "hat" => Drum::Hat,
        "frame" => Drum::Frame,
        "tom" => Drum::Tom,
        "clap" => Drum::Clap,
        _ => bail!("line {ln}: unknown drum `{value}` (kick, snare, hat, frame, tom, clap)"),
    })
}

/// Parses whitespace-separated `key=value` layer params.
fn parse_layer(params: &str, ln: usize, instrument: bool) -> Result<Layer> {
    let mut pairs = Vec::new();
    for tok in params.split_whitespace() {
        let (k, v) =
            tok.split_once('=').ok_or_else(|| anyhow!("line {ln}: expected key=value, got `{tok}`"))?;
        pairs.push((k, v));
    }
    let mut layer = Layer::default();
    if let Some((_, d)) = pairs.iter().rev().find(|(k, _)| *k == "drum") {
        layer = Layer::drum(parse_drum(d, ln)?);
    }
    let (mut freq_set, mut decay_set, mut sustain_set) = (false, false, false);
    for (k, v) in pairs {
        let num = || parse_num(k, v, ln);
        match k {
            "drum" => {}
            "wave" => {
                layer.wave = match v {
                    "sine" => Wave::Sine,
                    "triangle" | "tri" => Wave::Triangle,
                    "square" | "pulse" => Wave::Square,
                    "saw" => Wave::Saw,
                    "noise" => Wave::Noise,
                    _ => bail!("line {ln}: unknown wave `{v}` (sine, triangle, square, saw, noise)"),
                }
            }
            "duty" => layer.duty = num()?.clamp(0.01, 0.99),
            "freq" => {
                layer.freq = num()?.max(0.0);
                freq_set = true;
            }
            "slide" => {
                layer.slide = num()?;
                layer.to = None;
            }
            "to" => {
                layer.to = Some(num()?.max(1.0));
                layer.slide = 0.0;
            }
            "delay" => layer.delay = num()?.max(0.0),
            "attack" => layer.attack = num()?.max(0.0),
            "hold" => layer.hold = num()?.max(0.0),
            "decay" => {
                layer.decay = num()?.max(0.0);
                decay_set = true;
            }
            "sustain" => {
                layer.sustain = num()?.clamp(0.0, 1.0);
                sustain_set = true;
            }
            "sustain-time" | "sustain_time" => layer.sustain_time = num()?.max(0.0),
            "release" => layer.release = num()?.max(0.0),
            "vibrato" => layer.vibrato = parse_pair(k, v, ln)?,
            "tremolo" => layer.tremolo = parse_pair(k, v, ln)?,
            "arp" => {
                let (notes, step) = match v.split_once(':') {
                    Some((n, s)) => (n, Some(s)),
                    None => (v, None),
                };
                layer.arp = notes
                    .split(',')
                    .filter(|s| !s.is_empty())
                    .map(|s| parse_num(k, s, ln))
                    .collect::<Result<_>>()?;
                if let Some(s) = step {
                    layer.arp_step = parse_num(k, s, ln)?.max(0.001);
                }
            }
            "lowpass" => layer.lowpass = Some(num()?),
            "highpass" => layer.highpass = Some(num()?),
            "noise" => layer.noise = num()?.clamp(0.0, 1.0),
            "volume" => layer.volume = num()?,
            "pan" => layer.pan = num()?.clamp(-1.0, 1.0),
            "octave" => {
                layer.octave = v.parse::<i32>().map_err(|_| anyhow!("line {ln}: bad octave `{v}`"))?;
            }
            _ => bail!("line {ln}: unknown parameter `{k}`"),
        }
    }
    if layer.drum.is_none() {
        if instrument && !decay_set && !sustain_set {
            // Melodic instruments sustain while the note is held unless told otherwise.
            layer.sustain = 1.0;
        }
        if layer.wave == Wave::Noise && !freq_set {
            layer.freq = 1.0e6; // white noise
        }
    }
    Ok(layer)
}

/// Frequency in Hz of a note name like `A4`, `C#4`, `Db4` (A4 = 440 Hz, octaves 0–8).
pub fn note_freq(name: &str) -> Option<f32> {
    let b = name.as_bytes();
    let semis: i32 = match b.first()?.to_ascii_uppercase() {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => return None,
    };
    let mut i = 1;
    let mut acc = 0;
    while i < b.len() && (b[i] == b'#' || b[i] == b'b') && i <= 2 {
        acc += if b[i] == b'#' { 1 } else { -1 };
        i += 1;
    }
    let rest = &name[i..];
    if rest.len() != 1 {
        return None;
    }
    let octave: i32 = rest.parse().ok().filter(|o| (0..=8).contains(o))?;
    let midi = (octave + 1) * 12 + semis + acc;
    Some(440.0 * 2f32.powf((midi - 69) as f32 / 12.0))
}

fn parse_cell(tok: &str) -> Option<Cell> {
    Some(match tok {
        "-" => Cell::Hold,
        "." => Cell::Off,
        "x" => Cell::Trigger { vel: 1.0 },
        "X" => Cell::Trigger { vel: 1.4 },
        _ => {
            let (name, vel) = if let Some(n) = tok.strip_suffix('!') {
                (n, 1.4)
            } else if let Some(n) = tok.strip_suffix('?') {
                (n, 0.6)
            } else {
                (tok, 1.0)
            };
            Cell::Note { freq: note_freq(name)?, vel }
        }
    })
}

// ---------------------------------------------------------------------------------------------
// DSP
// ---------------------------------------------------------------------------------------------

/// One sounding layer instance.
struct Voice<'a> {
    layer: &'a Layer,
    /// Note-on time in seconds (layer `delay` is added on top).
    start: f64,
    /// Base frequency (before octave transposition).
    freq: f32,
    /// Seconds after note-on when the release starts.
    gate: f32,
    vel: f32,
    seed: u64,
}

/// (first frame, end frame) of a voice.
fn voice_frames(v: &Voice, rate: u32) -> (usize, usize) {
    let l = v.layer;
    let start = ((v.start + l.delay as f64) * rate as f64).round().max(0.0) as usize;
    let mut len = v.gate.max(0.0) + l.release_eff();
    if l.sustain <= 0.0 {
        len = len.min(l.attack_eff() + l.hold + l.decay);
    }
    (start, start + (len * rate as f32).ceil() as usize)
}

/// Deterministic xorshift64* noise.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.max(1))
    }

    /// Uniform in -1..1.
    fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        let r = x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40; // 24 bits
        r as f32 / (1u64 << 23) as f32 - 1.0
    }
}

/// RBJ biquad (transposed direct form II).
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn new(cutoff: f32, rate: u32, high: bool) -> Biquad {
        let fc = cutoff.clamp(10.0, 0.45 * rate as f32);
        let w0 = TAU * fc / rate as f32;
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / (2.0 * std::f32::consts::FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        let (b0, b1, b2) = if high {
            ((1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0)
        } else {
            ((1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0)
        };
        Biquad {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: -2.0 * cos / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

#[inline]
fn poly_blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let t = t / dt;
        t + t - t * t - 1.0
    } else if t > 1.0 - dt {
        let t = (t - 1.0) / dt;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

/// Renders one voice, adding into the interleaved stereo buffer (clipped to its length).
fn render_voice(v: &Voice, rate: u32, buf: &mut [f32]) {
    let l = v.layer;
    let (start, end) = voice_frames(v, rate);
    let end = end.min(buf.len() / 2);
    if start >= end {
        return;
    }
    let sr = rate as f32;
    let inv_sr = 1.0 / sr;
    let base = v.freq * 2f32.powi(l.octave);
    // Exponential glide over the layer's nominal length.
    let glide = l.to.filter(|_| l.freq > 0.0).map(|to| {
        let dur = (l.length() - l.delay).max(0.001);
        ((to / l.freq).ln(), dur)
    });
    let arp: Vec<f32> = l.arp.iter().map(|s| 2f32.powf(s / 12.0)).collect();
    let gate = v.gate.max(0.0);
    let gate_level = l.shape(gate);
    let release = l.release_eff();
    let decay_end = l.attack_eff() + l.hold + l.decay;
    let sustain = l.sustain.clamp(0.0, 1.0);
    let duty = l.duty.clamp(0.01, 0.99);
    let amp = l.volume * v.vel;
    let gain_l = amp * (1.0 - l.pan).min(1.0);
    let gain_r = amp * (1.0 + l.pan).min(1.0);
    let mut lp = l.lowpass.map(|f| Biquad::new(f, rate, false));
    let mut hp = l.highpass.filter(|&f| f > 1.0).map(|f| Biquad::new(f, rate, true));
    let mut rng = Rng::new(v.seed);
    let mut phase = 0.0f32;
    let mut held = rng.next();

    for (i, frame) in (start..end).enumerate() {
        let t = i as f32 * inv_sr;
        // Envelope.
        let env = if t < gate {
            if t >= decay_end { sustain } else { l.shape(t) }
        } else {
            let x = (t - gate) / release;
            if x >= 1.0 { 0.0 } else { gate_level * curve(x) }
        };
        // Pitch.
        let mut f = match glide {
            Some((ln_ratio, dur)) => base * (ln_ratio * (t / dur).min(1.0)).exp(),
            None => (base + l.slide * t).max(0.0),
        };
        if !arp.is_empty() {
            f *= arp[(t / l.arp_step) as usize % arp.len()];
        }
        if l.vibrato.1 != 0.0 {
            f *= 1.0 + l.vibrato.1 * (TAU * l.vibrato.0 * t).sin();
        }
        let raw_dt = f * inv_sr;
        let dt = raw_dt.min(0.5);
        // Oscillator.
        let mut s = match l.wave {
            Wave::Sine => (TAU * phase).sin(),
            Wave::Triangle => {
                let p = (phase + 0.25).fract();
                1.0 - 4.0 * (p - 0.5).abs()
            }
            Wave::Square => {
                let naive = if phase < duty { 1.0 } else { -1.0 };
                naive + poly_blep(phase, dt)
                    - poly_blep((phase + 1.0 - duty).fract(), dt)
                    - (2.0 * duty - 1.0)
            }
            Wave::Saw => {
                let p = (phase + 0.5).fract();
                2.0 * p - 1.0 - poly_blep(p, dt)
            }
            Wave::Noise => {
                if raw_dt >= 1.0 {
                    held = rng.next();
                }
                held
            }
        };
        phase += dt;
        if phase >= 1.0 {
            phase -= phase.floor();
            if l.wave == Wave::Noise {
                held = rng.next();
            }
        }
        if l.noise > 0.0 && l.wave != Wave::Noise {
            s = s * (1.0 - l.noise) + rng.next() * l.noise;
        }
        if let Some(f) = &mut hp {
            s = f.process(s);
        }
        if let Some(f) = &mut lp {
            s = f.process(s);
        }
        let mut a = env;
        if l.tremolo.1 != 0.0 {
            a *= 1.0 - l.tremolo.1 * (0.5 - 0.5 * (TAU * l.tremolo.0 * t).cos());
        }
        let s = s * a;
        buf[frame * 2] += s * gain_l;
        buf[frame * 2 + 1] += s * gain_r;
    }
}

/// Linear below 0.8, smoothly saturating (tanh) towards 1.0 above; never exceeds ±1.
fn soft_clip(x: f32) -> f32 {
    const KNEE: f32 = 0.8;
    let a = x.abs();
    if a <= KNEE { x } else { x.signum() * (KNEE + (1.0 - KNEE) * ((a - KNEE) / (1.0 - KNEE)).tanh()) }
}

fn fade_out(buf: &mut [f32], frames: usize) {
    let total = buf.len() / 2;
    let n = frames.min(total).max(1);
    for k in 0..n {
        let frame = total - n + k;
        let g = 1.0 - (k + 1) as f32 / n as f32;
        buf[frame * 2] *= g;
        buf[frame * 2 + 1] *= g;
    }
}

/// Human-readable summary of a song (handy for tools/debugging).
pub fn describe_song(song: &Song) -> String {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "tempo {} bpm, {} rows/beat, {} rows, {:.2} s, loop {:?}",
        song.tempo,
        song.rows_per_beat,
        song.total_rows(),
        song.duration(),
        song.loop_to
    );
    for inst in &song.instruments {
        let _ = writeln!(s, "  instrument {} ({} layer(s))", inst.name, inst.layers.len());
    }
    s
}

// ---------------------------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const R: u32 = SAMPLE_RATE;

    fn examples() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/examples/audio")
    }

    fn rms(pcm: &Pcm, from: usize, to: usize) -> f32 {
        let s = &pcm.samples[from * 2..to * 2];
        (s.iter().map(|x| x * x).sum::<f32>() / s.len().max(1) as f32).sqrt()
    }

    #[test]
    fn sfx_errors_carry_line_numbers() {
        let e = parse_sfx("# c\nlayer: wave=sine\n\nlayer: wave=foo\n").unwrap_err().to_string();
        assert!(e.contains("line 4"), "{e}");
        let e = parse_sfx("layer: wave=sine bogus=1").unwrap_err().to_string();
        assert!(e.contains("line 1") && e.contains("bogus"), "{e}");
        let e = parse_sfx("layer: wave=sine\nfoo: 1").unwrap_err().to_string();
        assert!(e.contains("line 2"), "{e}");
        let e = parse_sfx("layer: freq=abc").unwrap_err().to_string();
        assert!(e.contains("line 1"), "{e}");
        assert!(parse_sfx("# nothing\n").is_err());
    }

    #[test]
    fn song_errors_carry_line_numbers() {
        let src = "tempo: 120\ninstrument a: wave=sine\npattern P\n  a: C4 - - -\n  b: C4 - - -\n";
        let e = parse_song(src).unwrap_err().to_string();
        assert!(e.contains("line 5") && e.contains("unknown instrument"), "{e}");
        let e = parse_song("instrument a: wave=sine\npattern P\n a: C4 H9 - -\n").unwrap_err().to_string();
        assert!(e.contains("line 3") && e.contains("H9"), "{e}");
        let e =
            parse_song("instrument a: wave=sine\npattern P\n a: C4\norder: P Q\n").unwrap_err().to_string();
        assert!(e.contains("line 4") && e.contains("Q"), "{e}");
        let e = parse_song("instrument a: wave=sine\npattern P\n a: C4\norder: P\nloop: 3\n")
            .unwrap_err()
            .to_string();
        assert!(e.contains("line 5"), "{e}");
    }

    #[test]
    fn sfx_length_from_envelope() {
        let sfx = parse_sfx(
            "layer: wave=square freq=220 attack=0.01 hold=0.05 decay=0.1 sustain=0.5 sustain-time=0.2 release=0.1",
        )
        .unwrap();
        assert!((sfx.length() - 0.46).abs() < 1e-5, "{}", sfx.length());
        let pcm = render_sfx(&sfx, R);
        assert!((pcm.duration() - 0.46).abs() < 0.01, "{}", pcm.duration());
        assert_eq!(pcm.loop_start, None);

        // No sustain: over when the decay ends; delay counts; longest layer wins.
        let sfx = parse_sfx("layer: wave=sine attack=0.01 decay=0.3\nlayer: wave=sine delay=0.1 decay=0.5")
            .unwrap();
        assert!((sfx.length() - 0.605).abs() < 1e-5, "{}", sfx.length());
        // Explicit length.
        let sfx = parse_sfx("length: 0.1\nlayer: wave=sine decay=1").unwrap();
        assert_eq!(render_sfx(&sfx, R).frames(), 4410);
    }

    #[test]
    fn sfx_renders_audible_without_clipping() {
        let src = std::fs::read_to_string(examples().join("bellBong.sfx")).unwrap();
        let pcm = render_sfx(&parse_sfx(&src).unwrap(), R);
        let peak = pcm.peak();
        assert!(peak > 0.05 && peak <= 1.0, "peak {peak}");
        assert!(pcm.duration() > 1.0, "{}", pcm.duration());

        // Way too loud: soft clipping keeps it in range.
        let loud = "volume: 3\nlayer: wave=square freq=110 decay=0.3\nlayer: wave=saw freq=111 decay=0.3\n\
                    layer: drum=kick\nlayer: drum=snare\nlayer: drum=hat\nlayer: drum=clap\nlayer: drum=tom\n\
                    layer: drum=frame\nlayer: wave=noise freq=4000 arp=0,4,7:0.02 tremolo=8:0.5 vibrato=6:0.1\n\
                    layer: wave=triangle freq=880 to=220 lowpass=1000 highpass=200 pan=-1\n\
                    layer: wave=sine freq=300 slide=-2000 pan=1";
        let pcm = render_sfx(&parse_sfx(loud).unwrap(), R);
        let peak = pcm.peak();
        assert!(peak > 0.05 && peak <= 1.0, "peak {peak}");
        assert!(pcm.samples.iter().all(|s| s.is_finite()));
    }

    #[test]
    fn note_names() {
        let close = |a: f32, b: f32| (a - b).abs() < 1e-2;
        assert!(close(note_freq("A4").unwrap(), 440.0));
        assert!(close(note_freq("A5").unwrap(), 880.0));
        assert!(close(note_freq("A3").unwrap(), 220.0));
        assert!(close(note_freq("C4").unwrap(), 261.626));
        assert_eq!(note_freq("C#4"), note_freq("Db4"));
        assert!(close(note_freq("C#4").unwrap(), 277.183));
        assert!(close(note_freq("B3").unwrap(), note_freq("Cb4").unwrap()));
        assert!(close(note_freq("E#4").unwrap(), note_freq("F4").unwrap()));
        assert!(close(note_freq("C0").unwrap(), 16.3516));
        assert!(close(note_freq("G8").unwrap(), 6271.93));
        assert!(note_freq("H4").is_none());
        assert!(note_freq("C9").is_none());
        assert!(note_freq("C").is_none());
        assert!(note_freq("C44").is_none());
        assert_eq!(parse_cell("A4!"), Some(Cell::Note { freq: 440.0, vel: 1.4 }));
        assert_eq!(parse_cell("A4?"), Some(Cell::Note { freq: 440.0, vel: 0.6 }));
        assert_eq!(parse_cell("X"), Some(Cell::Trigger { vel: 1.4 }));
    }

    #[test]
    fn song_row_math() {
        let src = "tempo: 120\nrows-per-beat: 2\ninstrument a: wave=sine\n\
                   pattern A\n  a: A4 - - - | . . . .\norder: A A\nloop: 0\n";
        let (song, warnings) = parse_song(src).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!((song.row_duration() - 0.25).abs() < 1e-12);
        assert_eq!(song.total_rows(), 16);
        assert!((song.duration() - 4.0).abs() < 1e-9);
        let pcm = render_song(&song, R);
        assert_eq!(pcm.row_starts.len(), 16);
        assert_eq!(pcm.row_starts[1], 11025);
        assert_eq!(pcm.row_starts[8], 8 * 11025);
        // Looping: exactly the musical length, tails wrapped.
        assert_eq!(pcm.frames(), 16 * 11025);
        assert!((pcm.duration() - 4.0).abs() < 1e-4);

        // Not looping: musical length plus release tail.
        let (song, _) = parse_song(&src.replace("loop: 0\n", "")).unwrap();
        let pcm = render_song(&song, R);
        assert_eq!(pcm.loop_start, None);
        assert!(pcm.frames() >= 16 * 11025);

        // Swing delays odd rows.
        let (song, _) = parse_song(&src.replace("tempo: 120", "tempo: 120\nswing: 0.2")).unwrap();
        let pcm = render_song(&song, R);
        assert_eq!(pcm.row_starts[1], 11025 + 2205);
        assert_eq!(pcm.row_starts[2], 2 * 11025);
    }

    #[test]
    fn hold_versus_release() {
        let base = "tempo: 120\ninstrument a: wave=sine release=0.05\npattern A\n  a: ";
        let (held, _) = parse_song(&format!("{base}A4 - - - - - - -\n")).unwrap();
        let (cut, _) = parse_song(&format!("{base}A4 - . - - - - -\n")).unwrap();
        let held = render_song(&held, R);
        let cut = render_song(&cut, R);
        // Rows 0-1 identical.
        assert_eq!(&held.samples[..2 * 11025 * 2], &cut.samples[..2 * 11025 * 2]);
        // Rows 3..8: held still sounding, released one has decayed (`-` after `.` stays silent).
        let h = rms(&held, 3 * 11025, 8 * 11025);
        let c = rms(&cut, 3 * 11025, 8 * 11025);
        assert!(h > 0.2, "held rms {h}");
        assert!(c < 1e-4, "released rms {c}");
        // Right after the `.` the release is still fading (no hard cut).
        let edge = rms(&cut, 2 * 11025, 2 * 11025 + 400);
        assert!(edge > 0.01, "release tail {edge}");
        // A new note retriggers, `-` continues without retrigger.
        let (re, _) = parse_song(&format!("{base}A4 A4 A4 A4\n")).unwrap();
        let (cont, _) = parse_song(&format!("{base}A4 - - -\n")).unwrap();
        assert_ne!(render_song(&re, R).samples, render_song(&cont, R).samples);
    }

    #[test]
    fn loop_start_position() {
        let src = "tempo: 120\ninstrument a: wave=triangle decay=0.2\ninstrument d: drum=frame\n\
                   pattern I\n  d: x x x x\npattern A\n  a: C4 E4 G4 C5 | - - . .\n  d: X . x . | x . x .\n\
                   order: I A A\nloop: 1\n";
        let (song, _) = parse_song(src).unwrap();
        assert_eq!(song.loop_to, Some(1));
        let pcm = render_song(&song, R);
        assert_eq!(pcm.loop_start, Some(4 * 11025));
        assert_eq!(pcm.frames(), 20 * 11025);
        assert_eq!(pcm.row_starts.len(), 20);
        assert_eq!(pcm.row_starts[4], pcm.loop_start.unwrap());
    }

    #[test]
    fn uneven_tracks_are_padded_with_warning() {
        let src = "instrument a: wave=sine\ninstrument b: wave=saw\npattern A\n  a: C4 - - - - - - -\n  b: C3 - -\n";
        let (song, warnings) = parse_song(src).unwrap();
        assert_eq!(song.patterns[0].rows, 8);
        assert_eq!(song.patterns[0].tracks[1].cells.len(), 8);
        assert_eq!(song.patterns[0].tracks[1].cells[7], Cell::Hold);
        assert!(warnings.iter().any(|w| w.contains("line 5") && w.contains("padded")), "{warnings:?}");
        // No `order:` → all patterns, with a warning.
        assert_eq!(song.order, vec![0]);
        assert_eq!(warnings.len(), 2, "{warnings:?}");
    }

    #[test]
    fn multi_layer_instruments() {
        let src = "instrument lute: wave=triangle decay=0.3\ninstrument lute: wave=square decay=0.05 octave=+1\n\
                   pattern A\n lute: D3 A3\n";
        let (song, _) = parse_song(src).unwrap();
        assert_eq!(song.instruments.len(), 1);
        assert_eq!(song.instruments[0].layers.len(), 2);
        assert_eq!(song.instruments[0].layers[1].octave, 1);
        // Melodic instruments sustain by default, plucked ones (decay given) do not.
        let (song, _) =
            parse_song("instrument s: wave=square\ninstrument d: drum=snare decay=0.1\n").unwrap();
        assert_eq!(song.instruments[0].layers[0].sustain, 1.0);
        assert!(song.instruments[1].one_shot());
        assert_eq!(song.instruments[1].layers[0].decay, 0.1);
        assert_eq!(song.instruments[1].layers[0].wave, Wave::Triangle);
    }

    #[test]
    fn deterministic_output() {
        let src = std::fs::read_to_string(examples().join("tavern.song")).unwrap();
        let (song, _) = parse_song(&src).unwrap();
        let a = render_song(&song, R);
        let b = render_song(&song, R);
        assert_eq!(a.samples, b.samples);
        let sfx = parse_sfx("layer: drum=snare\nlayer: wave=noise freq=3000 decay=0.1").unwrap();
        assert_eq!(render_sfx(&sfx, R).samples, render_sfx(&sfx, R).samples);
    }

    #[test]
    fn example_files_parse_and_render() {
        let (pcm, warnings) = render_file(&examples().join("bellBong.sfx"), R).unwrap();
        assert!(warnings.is_empty());
        assert!(pcm.peak() > 0.05 && pcm.peak() <= 1.0);

        let started = std::time::Instant::now();
        let (pcm, warnings) = render_file(&examples().join("tavern.song"), R).unwrap();
        let elapsed = started.elapsed();
        assert!(warnings.is_empty(), "{warnings:?}");
        let peak = pcm.peak();
        assert!(peak > 0.05 && peak <= 1.0, "peak {peak}");
        assert!(pcm.duration() > 15.0 && pcm.duration() < 90.0, "{}", pcm.duration());
        assert!(pcm.loop_start.is_some());
        assert!(pcm.samples.iter().all(|s| s.is_finite()));
        eprintln!("tavern.song: {:.1} s rendered in {:?}, peak {peak:.3}", pcm.duration(), elapsed);

        let tmp = std::env::temp_dir().join(format!("gaukler-synth-test-{}.wav", std::process::id()));
        write_wav(&pcm, &tmp).unwrap();
        let bytes = std::fs::read(&tmp).unwrap();
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(&bytes[..4], b"RIFF");
        assert_eq!(&bytes[8..16], b"WAVEfmt ");
        assert_eq!(bytes.len(), 44 + pcm.frames() * 4);

        assert!(render_file(Path::new("foo.ogg"), R).is_err());
    }
}
