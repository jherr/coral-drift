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
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self { muted: false }
    }
}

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

fn make_source(assets: &mut Assets<AudioSource>, wav_bytes: Vec<u8>) -> Handle<AudioSource> {
    assets.add(AudioSource {
        bytes: Arc::from(wav_bytes.into_boxed_slice()),
    })
}

fn setup_procedural_audio(mut commands: Commands, mut audio_assets: ResMut<Assets<AudioSource>>) {
    let ocean_handle = make_source(&mut audio_assets, synth_ocean_ambience());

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

    // Start gentle continuous tropical ocean surf loop
    commands.spawn((
        OceanAmbienceAudio,
        AudioPlayer::new(ocean_handle),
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
    mut amb_q: Query<&mut AudioSink, With<OceanAmbienceAudio>>,
) {
    if keys.just_pressed(KeyCode::KeyV) {
        settings.muted = !settings.muted;
        for mut sink in &mut amb_q {
            if settings.muted {
                sink.mute();
            } else {
                sink.unmute();
            }
        }
    }
}
