//! Quiet sounds of cards and a few notes, made here as they are needed and
//! played on a thread of their own. Without a sound device the game is silent.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use log::{info, warn};

pub const RATE: u32 = 48_000;
/// Frames in one block.
const BLOCK: usize = 480;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Noise {
    /// A card put on the cloth.
    Card,
    /// A trick for the player's side, or for the others.
    Trick(bool),
    /// A contract that counts for the player's side, or against it.
    Score(bool),
    Win,
}

/// One sound still being heard.
struct Voice {
    /// Notes with their start in seconds; none is the rustle of a card.
    pitch: Option<f32>,
    start: f32,
    time: f32,
    loud: f32,
    low: f32,
}

pub struct Mixer {
    voices: Vec<Voice>,
    noise: u32,
}

impl Mixer {
    pub fn new() -> Self {
        Self {
            voices: Vec::new(),
            noise: 0x1234_5678,
        }
    }

    pub fn start(&mut self, noise: Noise) {
        let notes: &[f32] = match noise {
            Noise::Card => &[],
            Noise::Trick(true) => &[659.3, 880.0],
            Noise::Trick(false) => &[329.6],
            Noise::Score(true) => &[523.3, 659.3, 784.0],
            Noise::Score(false) => &[392.0, 311.1],
            Noise::Win => &[523.3, 659.3, 784.0, 1046.5, 784.0, 1046.5],
        };
        let mut add = |pitch, start, loud| {
            self.voices.push(Voice {
                pitch,
                start,
                time: 0.0,
                loud,
                low: 0.0,
            });
        };
        if notes.is_empty() {
            add(None, 0.0, 0.5);
        }
        for (i, &note) in notes.iter().enumerate() {
            add(Some(note), i as f32 * 0.11, 0.11);
        }
    }

    pub fn next(&mut self) -> f32 {
        let mut sum = 0.0;
        for voice in &mut self.voices {
            let t = voice.time - voice.start;
            voice.time += 1.0 / RATE as f32;
            if t < 0.0 {
                continue;
            }
            sum += voice.loud
                * match voice.pitch {
                    Some(pitch) => {
                        let turn = std::f32::consts::TAU * pitch * t;
                        let shape = (t * 200.0).min(1.0) * (-t * 7.0).exp();
                        (turn.sin() + 0.3 * (turn * 2.0).sin()) * shape
                    }
                    None => {
                        self.noise ^= self.noise << 13;
                        self.noise ^= self.noise >> 17;
                        self.noise ^= self.noise << 5;
                        let white = self.noise as f32 / u32::MAX as f32 * 2.0 - 1.0;
                        voice.low += (white - voice.low) * 0.25;
                        voice.low * (t * 900.0).min(1.0) * (-t * 60.0).exp()
                    }
                };
        }
        self.voices.retain(|voice| voice.time - voice.start < 1.2);
        sum.clamp(-0.9, 0.9)
    }

    #[cfg(target_os = "linux")]
    fn silent(&self) -> bool {
        self.voices.is_empty()
    }
}

/// All sounds one after the other, for checking them without playing them.
pub fn wav() -> Vec<u8> {
    let mut data = Vec::new();
    let mut mixer = Mixer::new();
    for noise in [
        Noise::Card,
        Noise::Trick(true),
        Noise::Trick(false),
        Noise::Score(true),
        Noise::Score(false),
        Noise::Win,
    ] {
        mixer.start(noise);
        for _ in 0..RATE * 2 {
            data.extend(((mixer.next() * 32_000.0) as i16).to_le_bytes());
        }
    }
    let mut out = Vec::from(*b"RIFF");
    out.extend((data.len() as u32 + 36).to_le_bytes());
    out.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 2).to_le_bytes());
    out.extend(b"\x02\0\x10\0data");
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    out
}

pub struct Sound {
    sender: Option<Sender<Noise>>,
    thread: Option<JoinHandle<()>>,
}

impl Sound {
    pub fn start() -> Self {
        let (sender, receiver) = channel();
        let thread = std::thread::Builder::new()
            .name("sound".into())
            .spawn(move || {
                if let Err(error) = play(&receiver) {
                    warn!("no sound: {error}");
                }
            })
            .ok();
        Self {
            sender: Some(sender),
            thread,
        }
    }

    pub fn play(&self, noise: Noise) {
        if let Some(sender) = &self.sender {
            // The thread has ended when there is no device.
            let _ = sender.send(noise);
        }
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        self.sender = None;
        if let Some(thread) = self.thread.take() {
            // A device that hangs must not hold up the end.
            let end = Instant::now() + Duration::from_millis(300);
            while !thread.is_finished() && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
}

/// Starts what was asked for; false when the game has ended.
#[cfg(target_os = "linux")]
fn listen(receiver: &Receiver<Noise>, mixer: &mut Mixer) -> bool {
    use std::sync::mpsc::TryRecvError;
    loop {
        match receiver.try_recv() {
            Ok(noise) => mixer.start(noise),
            Err(TryRecvError::Empty) => return true,
            Err(TryRecvError::Disconnected) => return false,
        }
    }
}

/// The device is open only while something is heard, and a little longer.
#[cfg(target_os = "linux")]
fn play(receiver: &Receiver<Noise>) -> Result<(), String> {
    let mut mixer = Mixer::new();
    let mut block = [0i16; BLOCK * crate::alsa::CHANNELS];
    while let Ok(noise) = receiver.recv() {
        mixer.start(noise);
        let mut device = crate::alsa::Output::open()?;
        info!("sound device open at {RATE} Hz");
        let mut quiet = 0;
        while quiet < 300 {
            if !listen(receiver, &mut mixer) {
                return Ok(());
            }
            quiet = if mixer.silent() { quiet + 1 } else { 0 };
            for frame in block.chunks_exact_mut(crate::alsa::CHANNELS) {
                frame.fill((mixer.next() * 32_000.0) as i16);
            }
            let mut rest = &block[..];
            while !rest.is_empty() {
                let taken = device.write(rest)?;
                rest = &rest[taken * crate::alsa::CHANNELS..];
                if taken == 0 {
                    std::thread::sleep(Duration::from_millis(3));
                    if !listen(receiver, &mut mixer) {
                        return Ok(());
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn play(receiver: &Receiver<Noise>) -> Result<(), String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use std::sync::{Arc, Mutex};
    let device = cpal::default_host()
        .default_output_device()
        .ok_or("no output device")?;
    // The device's own rate and channels: other ones may be refused.
    let usual = device
        .default_output_config()
        .map_err(|error| error.to_string())?;
    let (rate, channels) = (usual.sample_rate(), usize::from(usual.channels()).max(1));
    let config = cpal::StreamConfig {
        channels: usual.channels(),
        sample_rate: rate,
        buffer_size: cpal::BufferSize::Default,
    };
    let mixer = Arc::new(Mutex::new(Mixer::new()));
    let source = Arc::clone(&mixer);
    let step = f64::from(RATE) / f64::from(rate.max(1));
    let (mut place, mut sample) = (0.0, 0.0);
    let stream = device
        .build_output_stream(
            config,
            move |out: &mut [f32], _: &_| {
                let Ok(mut mixer) = source.lock() else { return };
                for frame in out.chunks_mut(channels) {
                    place += step;
                    while place >= 1.0 {
                        sample = mixer.next();
                        place -= 1.0;
                    }
                    frame.fill(sample);
                }
            },
            |error| warn!("sound: {error}"),
            None,
        )
        .map_err(|error| error.to_string())?;
    stream.play().map_err(|error| error.to_string())?;
    info!("sound device open at {rate} Hz, {channels} channels, blocks of {BLOCK}");
    while let Ok(noise) = receiver.recv() {
        if let Ok(mut mixer) = mixer.lock() {
            mixer.start(noise);
        }
    }
    Ok(())
}
