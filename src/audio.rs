use bevy::audio::{PlaybackMode, Volume};
use bevy::prelude::*;
use std::f32::consts::TAU;
use std::sync::Arc;

pub struct GameAudioPlugin;

impl Plugin for GameAudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<SfxEvent>()
            .init_resource::<AudioSettings>()
            .add_systems(Startup, setup_procedural_audio)
            .add_systems(Update, (handle_sfx_events, update_ocean_ambience));
    }
}

#[derive(Message, Clone, Copy, Debug)]
pub enum SfxEvent {
    CannonFire,
    HullHit,
    WaterSplash,
    PirateSunk,
    Coin,
    HarborBell,
    Pearl,
    Upgrade,
    PirateAlert,
    PlayerSunk,
}

#[derive(Resource)]
pub struct AudioSettings {
    pub muted: bool,
    pub music_enabled: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            muted: false,
            music_enabled: true,
        }
    }
}

#[derive(Component)]
struct TropicalMusicAudio;

#[derive(Resource)]
struct SfxBank {
    cannon_fire: Handle<AudioSource>,
    hull_hit: Handle<AudioSource>,
    water_splash: Handle<AudioSource>,
    pirate_sunk: Handle<AudioSource>,
    coin: Handle<AudioSource>,
    harbor_bell: Handle<AudioSource>,
    pearl: Handle<AudioSource>,
    upgrade: Handle<AudioSource>,
    pirate_alert: Handle<AudioSource>,
    player_sunk: Handle<AudioSource>,
}

#[derive(Component)]
struct OceanAmbienceAudio;

const SAMPLE_RATE: u32 = 44_100;

/// Encodes mono f32 samples (-1.0..1.0) into a standard 16-bit PCM WAV byte buffer.
fn encode_wav_mono(samples: &[f32]) -> Vec<u8> {
    let num_samples = samples.len() as u32;
    let data_bytes = num_samples * 2;
    let riff_size = 36 + data_bytes;

    let mut buf = Vec::with_capacity((44 + data_bytes) as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&riff_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    buf.extend_from_slice(&1u16.to_le_bytes()); // AudioFormat = PCM
    buf.extend_from_slice(&1u16.to_le_bytes()); // NumChannels = 1
    buf.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    buf.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes()); // ByteRate
    buf.extend_from_slice(&2u16.to_le_bytes()); // BlockAlign
    buf.extend_from_slice(&16u16.to_le_bytes()); // BitsPerSample
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());

    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let i = (clamped * 32767.0) as i16;
        buf.extend_from_slice(&i.to_le_bytes());
    }
    buf
}

/// Deterministic fast PRNG for clean procedural noise synthesis.
struct NoiseRng(u32);
impl NoiseRng {
    fn next_f32(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        let u = ((self.0 >> 8) as f32) / 16777215.0;
        u * 2.0 - 1.0
    }
}

/// Seamless 6-second warm tropical surf & gentle trade-wind ocean loop.
fn synth_ocean_ambience() -> Vec<u8> {
    let dur = 6.0_f32;
    let n = (SAMPLE_RATE as f32 * dur) as usize;
    let mut rng = NoiseRng(0x5EED_1234);
    let mut raw = vec![0.0_f32; n];

    // Low-pass filtered pink-ish noise
    let mut lp1 = 0.0_f32;
    let mut lp2 = 0.0_f32;
    for s in &mut raw {
        let white = rng.next_f32();
        lp1 = lp1 * 0.94 + white * 0.06;
        lp2 = lp2 * 0.88 + lp1 * 0.12;
        *s = lp2;
    }

    // Apply smooth periodic wave swell envelope + seamless crossfade at loop boundaries
    let mut out = vec![0.0_f32; n];
    for i in 0..n {
        let frac = i as f32 / n as f32;
        let swell = 0.55 + 0.30 * (frac * TAU * 1.0).sin() + 0.15 * (frac * TAU * 2.0 + 0.9).cos();
        out[i] = raw[i] * swell * 1.9;
    }

    // Crossfade last 0.4s with start for click-free infinite looping
    let fade_len = (SAMPLE_RATE as f32 * 0.4) as usize;
    for i in 0..fade_len {
        let t = i as f32 / fade_len as f32;
        let tail_idx = n - fade_len + i;
        out[i] = out[i] * t + out[tail_idx] * (1.0 - t);
    }
    out.truncate(n - fade_len);
    encode_wav_mono(&out)
}

/// Punchy cannon boom: sub-bass pitch drop + crisp black-powder crack + low rumble tail.
fn synth_cannon_fire() -> Vec<u8> {
    let dur = 0.72_f32;
    let n = (SAMPLE_RATE as f32 * dur) as usize;
    let mut rng = NoiseRng(0xC411_0111);
    let mut lp = 0.0_f32;
    let mut phase = 0.0_f32;
    let mut out = Vec::with_capacity(n);

    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let freq = 135.0 * (-t * 7.5).exp() + 34.0;
        phase += TAU * freq / SAMPLE_RATE as f32;
        let thump = phase.sin() * (-t * 6.2).exp() * 0.85;

        let white = rng.next_f32();
        lp = lp * 0.82 + white * 0.18;
        let crack = white * (-t * 36.0).exp() * 0.65;
        let rumble = lp * (-t * 4.0).exp() * 0.85;

        let sample = (thump + crack + rumble).tanh() * 0.85;
        out.push(sample);
    }
    encode_wav_mono(&out)
}

/// Woody hull crunch when a cannonball hits a ship.
fn synth_hull_hit() -> Vec<u8> {
    let dur = 0.34_f32;
    let n = (SAMPLE_RATE as f32 * dur) as usize;
    let mut rng = NoiseRng(0xB0A7_7777);
    let mut bp = 0.0_f32;
    let mut out = Vec::with_capacity(n);

    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let wood_knock = (TAU * 210.0 * t).sin() * (-t * 18.0).exp() * 0.55
            + (TAU * 430.0 * t).sin() * (-t * 24.0).exp() * 0.35;
        let white = rng.next_f32();
        bp = bp * 0.72 + white * 0.28;
        let splinter = (white - bp) * (-t * 15.0).exp() * 0.75;
        out.push(((wood_knock + splinter) * 1.1).tanh() * 0.78);
    }
    encode_wav_mono(&out)
}

/// Crisp water splash when a cannonball hits the ocean.
fn synth_water_splash() -> Vec<u8> {
    let dur = 0.45_f32;
    let n = (SAMPLE_RATE as f32 * dur) as usize;
    let mut rng = NoiseRng(0x5B1A_5400);
    let mut lp = 0.0_f32;
    let mut out = Vec::with_capacity(n);

    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (1.0 - (-t * 60.0).exp()) * (-t * 7.2).exp();
        let white = rng.next_f32();
        lp = lp * 0.76 + white * 0.24;
        let plop = (TAU * (260.0 + t * 380.0) * t).sin() * (-t * 22.0).exp() * 0.3;
        out.push((lp * env * 1.1 + plop) * 0.65);
    }
    encode_wav_mono(&out)
}

/// Bright double gold coin clink for trades & looting.
fn synth_coin() -> Vec<u8> {
    let dur = 0.32_f32;
    let n = (SAMPLE_RATE as f32 * dur) as usize;
    let mut out = Vec::with_capacity(n);

    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let n1 = ((TAU * 1318.5 * t).sin() + 0.35 * (TAU * 2637.0 * t).sin()) * (-t * 18.0).exp();
        let n2 = if t > 0.075 {
            let t2 = t - 0.075;
            ((TAU * 1760.0 * t2).sin() + 0.35 * (TAU * 3520.0 * t2).sin()) * (-t2 * 14.0).exp()
        } else {
            0.0
        };
        out.push((n1 * 0.36 + n2 * 0.42).clamp(-1.0, 1.0));
    }
    encode_wav_mono(&out)
}

/// Warm maritime brass harbor bell on docking.
fn synth_harbor_bell() -> Vec<u8> {
    let dur = 0.85_f32;
    let n = (SAMPLE_RATE as f32 * dur) as usize;
    let mut out = Vec::with_capacity(n);

    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let strike = |t0: f32| -> f32 {
            if t < t0 {
                return 0.0;
            }
            let dt = t - t0;
            let f = 587.33; // D5
            let s = (TAU * f * dt).sin() * 0.50
                + (TAU * f * 2.02 * dt).sin() * 0.28 * (-dt * 4.0).exp()
                + (TAU * f * 2.76 * dt).sin() * 0.16 * (-dt * 7.0).exp();
            s * (-dt * 4.8).exp()
        };
        out.push((strike(0.0) + strike(0.24) * 0.75) * 0.52);
    }
    encode_wav_mono(&out)
}

/// Shimmering tropical harp/marimba sparkle on Sea Pearl pickup.
fn synth_pearl() -> Vec<u8> {
    let dur = 0.55_f32;
    let n = (SAMPLE_RATE as f32 * dur) as usize;
    let notes = [523.25, 659.25, 783.99, 1046.50]; // C5 E5 G5 C6
    let mut out = Vec::with_capacity(n);

    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let mut sum = 0.0_f32;
        for (idx, &freq) in notes.iter().enumerate() {
            let t0 = idx as f32 * 0.075;
            if t >= t0 {
                let dt = t - t0;
                sum += ((TAU * freq * dt).sin() + 0.3 * (TAU * freq * 2.0 * dt).sin())
                    * (-dt * 10.5).exp();
            }
        }
        out.push((sum * 0.28).clamp(-1.0, 1.0));
    }
    encode_wav_mono(&out)
}

/// Triumphant pirate-sunk / victory brass triad flourish.
fn synth_pirate_sunk() -> Vec<u8> {
    let dur = 0.80_f32;
    let n = (SAMPLE_RATE as f32 * dur) as usize;
    let notes = [(392.0, 0.0), (493.88, 0.12), (587.33, 0.24), (783.99, 0.36)]; // G4 B4 D5 G5
    let mut out = Vec::with_capacity(n);

    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let mut sum = 0.0_f32;
        for &(freq, t0) in &notes {
            if t >= t0 {
                let dt = t - t0;
                let tone = (TAU * freq * dt).sin() * 0.55
                    + (TAU * freq * 2.0 * dt).sin() * 0.25
                    + (TAU * freq * 3.0 * dt).sin() * 0.12;
                sum += tone * (-dt * 5.2).exp();
            }
        }
        out.push((sum * 0.32).tanh() * 0.72);
    }
    encode_wav_mono(&out)
}

/// Ship / Cannon upgrade fanfare.
fn synth_upgrade() -> Vec<u8> {
    let dur = 0.75_f32;
    let n = (SAMPLE_RATE as f32 * dur) as usize;
    let notes = [(440.0, 0.0), (554.37, 0.10), (659.25, 0.20), (880.0, 0.32)]; // A major
    let mut out = Vec::with_capacity(n);

    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let mut sum = 0.0_f32;
        for &(freq, t0) in &notes {
            if t >= t0 {
                let dt = t - t0;
                sum += ((TAU * freq * dt).sin() + 0.28 * (TAU * freq * 2.0 * dt).sin())
                    * (-dt * 5.5).exp();
            }
        }
        out.push((sum * 0.30).clamp(-1.0, 1.0));
    }
    encode_wav_mono(&out)
}

/// Dramatic low brass pirate horn warning when a pirate spots you.
fn synth_pirate_alert() -> Vec<u8> {
    let dur = 0.72_f32;
    let n = (SAMPLE_RATE as f32 * dur) as usize;
    let mut out = Vec::with_capacity(n);

    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (t / 0.08).min(1.0) * (-((t - 0.18).max(0.0)) * 3.2).exp();
        let f = 146.83 * (1.0 - t * 0.06); // Deep D3 horn with menacing slight drop
        let brass = (TAU * f * t).sin() * 0.55
            + (TAU * f * 2.0 * t).sin() * 0.32
            + (TAU * f * 3.0 * t).sin() * 0.18;
        out.push((brass * env * 1.15).tanh() * 0.52);
    }
    encode_wav_mono(&out)
}

/// Descending somber chord when player ship is defeated and rescued back to harbor.
fn synth_player_sunk() -> Vec<u8> {
    let dur = 0.90_f32;
    let n = (SAMPLE_RATE as f32 * dur) as usize;
    let notes = [(329.63, 0.0), (293.66, 0.20), (246.94, 0.42)];
    let mut out = Vec::with_capacity(n);

    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let mut sum = 0.0_f32;
        for &(freq, t0) in &notes {
            if t >= t0 {
                let dt = t - t0;
                sum += ((TAU * freq * dt).sin() + 0.25 * (TAU * freq * 2.0 * dt).sin())
                    * (-dt * 4.2).exp();
            }
        }
        out.push((sum * 0.34).clamp(-1.0, 1.0));
    }
    encode_wav_mono(&out)
}

/// Synthesizes a cheerful, relaxing 8-bar (32-beat @ 112 BPM) tropical steel-drum & marimba loop!
fn synth_tropical_music() -> Vec<u8> {
    let bpm = 112.0_f32;
    let beat_sec = 60.0 / bpm;
    let eighth_sec = beat_sec * 0.5;
    let total_eighths = 64usize; // 8 bars of 4/4 in eighth-note steps
    let total_sec = total_eighths as f32 * eighth_sec;
    let n = (SAMPLE_RATE as f32 * total_sec) as usize;
    let mut buf = vec![0.0_f32; n];

    // Helper: MIDI note number -> frequency Hz
    let midi_hz = |m: i32| -> f32 { 440.0 * 2.0_f32.powf((m - 69) as f32 / 12.0) };

    // Add a steel-pan / steel-drum note with wrap-around for seamless loop!
    let add_steel_pan = |buf: &mut [f32], start_step: usize, midi: i32, amp: f32, decay: f32| {
        let f = midi_hz(midi);
        let start_idx = ((start_step as f32 * eighth_sec) * SAMPLE_RATE as f32) as usize;
        let dur_samples = (SAMPLE_RATE as f32 * 0.95) as usize;
        let len = buf.len();
        for i in 0..dur_samples {
            let t = i as f32 / SAMPLE_RATE as f32;
            let attack = (t / 0.009).min(1.0);
            let env = attack * (-t * decay).exp();
            // Steel-pan timbre: bright singing fundamental + prominent octave + warm 3rd harmonic shimmer
            let s = (TAU * f * t).sin() * 0.56
                + (TAU * f * 2.0 * t).sin() * 0.32 * (-t * 2.4).exp()
                + (TAU * f * 2.99 * t).sin() * 0.14 * (-t * 5.2).exp()
                + (TAU * f * 4.02 * t).sin() * 0.06 * (-t * 14.0).exp();
            buf[(start_idx + i) % len] += s * env * amp;
        }
    };

    // Add a warm rosewood marimba note (hollow fundamental + brief wooden mallet 4th-harmonic knock)
    let add_marimba = |buf: &mut [f32], start_step: usize, midi: i32, amp: f32, decay: f32| {
        let f = midi_hz(midi);
        let start_idx = ((start_step as f32 * eighth_sec) * SAMPLE_RATE as f32) as usize;
        let dur_samples = (SAMPLE_RATE as f32 * 0.65) as usize;
        let len = buf.len();
        for i in 0..dur_samples {
            let t = i as f32 / SAMPLE_RATE as f32;
            let attack = (t / 0.005).min(1.0);
            let env = attack * (-t * decay).exp();
            let s = (TAU * f * t).sin() * 0.78
                + (TAU * f * 4.0 * t).sin() * 0.22 * (-t * 32.0).exp();
            buf[(start_idx + i) % len] += s * env * amp;
        }
    };

    // 8-bar progression (each bar = 8 eighth-notes):
    // Bar 0-1: C maj (60,64,67) | Bar 2-3: F maj (65,69,72) | Bar 4-5: G maj (67,71,74) | Bar 6: Am (69,72,76) | Bar 7: G7 -> C (67,71,74)
    let bar_chords: [([i32; 3], i32, i32); 8] = [
        ([60, 64, 67], 48, 55), // C: bass C3 / G3
        ([60, 64, 67], 48, 55),
        ([65, 69, 72], 53, 60), // F: bass F3 / C4
        ([65, 69, 72], 53, 60),
        ([67, 71, 74], 55, 62), // G: bass G3 / D4
        ([67, 71, 74], 55, 62),
        ([69, 72, 76], 57, 64), // Am: bass A3 / E4
        ([67, 71, 74], 55, 59), // G turnaround
    ];

    for (bar, &(chord, bass_root, bass_fifth)) in bar_chords.iter().enumerate() {
        let base = bar * 8;
        // Warm marimba bass with tropical calypso bounce (beat 1, 2-and, 4)
        add_marimba(&mut buf, base + 0, bass_root, 0.28, 6.0);
        add_marimba(&mut buf, base + 3, bass_fifth, 0.24, 6.8);
        add_marimba(&mut buf, base + 6, bass_root, 0.22, 6.8);

        // Syncopated marimba chord strums on tropical off-beats (steps 2, 5, 7)
        for &n_midi in &chord {
            add_marimba(&mut buf, base + 2, n_midi, 0.085, 9.5);
            add_marimba(&mut buf, base + 5, n_midi, 0.075, 10.0);
        }
    }

    // Breezy, memorable syncopated steel-drum lead melody across the 64 eighth-note steps:
    // (step_idx, midi_note, amp)
    let melody: &[(usize, i32, f32)] = &[
        // Bars 0-1 (C major)
        (0, 76, 0.24),  // E5
        (2, 79, 0.25),  // G5
        (3, 81, 0.26),  // A5
        (5, 79, 0.22),  // G5
        (6, 76, 0.22),  // E5
        (8, 72, 0.24),  // C5
        (10, 74, 0.22), // D5
        (11, 76, 0.25), // E5
        (14, 79, 0.24), // G5
        // Bars 2-3 (F major)
        (16, 81, 0.26), // A5
        (18, 84, 0.25), // C6
        (19, 81, 0.24), // A5
        (21, 79, 0.22), // G5
        (22, 77, 0.23), // F5
        (24, 77, 0.24), // F5
        (26, 79, 0.23), // G5
        (27, 81, 0.25), // A5
        (30, 77, 0.22), // F5
        // Bars 4-5 (G major)
        (32, 79, 0.26), // G5
        (34, 83, 0.25), // B5
        (35, 86, 0.25), // D6
        (37, 83, 0.22), // B5
        (38, 79, 0.23), // G5
        (40, 79, 0.24), // G5
        (42, 81, 0.24), // A5
        (43, 83, 0.25), // B5
        (46, 79, 0.22), // G5
        // Bar 6 (A minor)
        (48, 81, 0.25), // A5
        (50, 84, 0.26), // C6
        (51, 81, 0.24), // A5
        (53, 79, 0.23), // G5
        (54, 76, 0.22), // E5
        // Bar 7 (G turnaround -> home to C)
        (56, 79, 0.25), // G5
        (58, 76, 0.23), // E5
        (59, 74, 0.25), // D5
        (61, 76, 0.22), // E5
        (62, 74, 0.23), // D5
    ];

    for &(step, midi, amp) in melody {
        add_steel_pan(&mut buf, step, midi, amp, 4.6);
    }

    // Soft island shaker tick on every eighth note (accented lightly on off-beats)
    let mut rng = NoiseRng(0x54A4_E123);
    for step in 0..total_eighths {
        let start_idx = ((step as f32 * eighth_sec) * SAMPLE_RATE as f32) as usize;
        let shaker_len = (SAMPLE_RATE as f32 * 0.045) as usize;
        let accent = if step % 2 == 1 { 0.042 } else { 0.022 };
        let mut prev = 0.0_f32;
        for i in 0..shaker_len {
            let t = i as f32 / SAMPLE_RATE as f32;
            let white = rng.next_f32();
            // High-pass diff for airy maraca/shaker hiss
            let hp = white - prev * 0.85;
            prev = white;
            let env = (-t * 68.0).exp();
            buf[(start_idx + i) % n] += hp * env * accent;
        }
    }

    // Soft warm mastering saturation so it sits gently behind ocean surf & SFX
    for s in &mut buf {
        *s = (*s * 0.88).tanh() * 0.72;
    }

    encode_wav_mono(&buf)
}

fn make_source(assets: &mut Assets<AudioSource>, wav_bytes: Vec<u8>) -> Handle<AudioSource> {
    assets.add(AudioSource {
        bytes: Arc::from(wav_bytes.into_boxed_slice()),
    })
}

fn setup_procedural_audio(mut commands: Commands, mut audio_assets: ResMut<Assets<AudioSource>>) {
    let ocean_handle = make_source(&mut audio_assets, synth_ocean_ambience());
    let music_handle = make_source(&mut audio_assets, synth_tropical_music());

    let bank = SfxBank {
        cannon_fire: make_source(&mut audio_assets, synth_cannon_fire()),
        hull_hit: make_source(&mut audio_assets, synth_hull_hit()),
        water_splash: make_source(&mut audio_assets, synth_water_splash()),
        pirate_sunk: make_source(&mut audio_assets, synth_pirate_sunk()),
        coin: make_source(&mut audio_assets, synth_coin()),
        harbor_bell: make_source(&mut audio_assets, synth_harbor_bell()),
        pearl: make_source(&mut audio_assets, synth_pearl()),
        upgrade: make_source(&mut audio_assets, synth_upgrade()),
        pirate_alert: make_source(&mut audio_assets, synth_pirate_alert()),
        player_sunk: make_source(&mut audio_assets, synth_player_sunk()),
    };

    commands.insert_resource(bank);

    // Gentle continuous tropical ocean surf loop
    commands.spawn((
        OceanAmbienceAudio,
        AudioPlayer::new(ocean_handle),
        PlaybackSettings {
            mode: PlaybackMode::Loop,
            volume: Volume::Linear(0.16),
            ..default()
        },
    ));

    // Sunlit tropical steel-drum & marimba island groove!
    commands.spawn((
        TropicalMusicAudio,
        AudioPlayer::new(music_handle),
        PlaybackSettings {
            mode: PlaybackMode::Loop,
            volume: Volume::Linear(0.18),
            ..default()
        },
    ));
}

fn handle_sfx_events(
    mut commands: Commands,
    mut events: MessageReader<SfxEvent>,
    bank: Res<SfxBank>,
    settings: Res<AudioSettings>,
) {
    if settings.muted {
        for _ in events.read() {}
        return;
    }

    for &ev in events.read() {
        let (handle, vol) = match ev {
            SfxEvent::CannonFire => (bank.cannon_fire.clone(), 0.48),
            SfxEvent::HullHit => (bank.hull_hit.clone(), 0.46),
            SfxEvent::WaterSplash => (bank.water_splash.clone(), 0.32),
            SfxEvent::PirateSunk => (bank.pirate_sunk.clone(), 0.45),
            SfxEvent::Coin => (bank.coin.clone(), 0.34),
            SfxEvent::HarborBell => (bank.harbor_bell.clone(), 0.32),
            SfxEvent::Pearl => (bank.pearl.clone(), 0.36),
            SfxEvent::Upgrade => (bank.upgrade.clone(), 0.42),
            SfxEvent::PirateAlert => (bank.pirate_alert.clone(), 0.40),
            SfxEvent::PlayerSunk => (bank.player_sunk.clone(), 0.46),
        };

        commands.spawn((
            AudioPlayer::new(handle),
            PlaybackSettings {
                mode: PlaybackMode::Despawn,
                volume: Volume::Linear(vol),
                ..default()
            },
        ));
    }
}

fn update_ocean_ambience(
    keys: Res<ButtonInput<KeyCode>>,
    mut settings: ResMut<AudioSettings>,
    mut amb_q: Query<&mut AudioSink, (With<OceanAmbienceAudio>, Without<TropicalMusicAudio>)>,
    mut music_q: Query<&mut AudioSink, (With<TropicalMusicAudio>, Without<OceanAmbienceAudio>)>,
) {
    let mut changed = false;
    if keys.just_pressed(KeyCode::KeyV) {
        settings.muted = !settings.muted;
        changed = true;
    }
    if keys.just_pressed(KeyCode::KeyN) {
        settings.music_enabled = !settings.music_enabled;
        changed = true;
    }

    if changed {
        for mut sink in &mut amb_q {
            if settings.muted {
                sink.mute();
            } else {
                sink.unmute();
            }
        }
        for mut sink in &mut music_q {
            if settings.muted || !settings.music_enabled {
                sink.mute();
            } else {
                sink.unmute();
            }
        }
    }
}
