//! The soundscape's way out: an output stream of the mod's own on the default sound device, filled by the synth as
//! it plays. The game's mixer plays recorded events, one at a time; a soundscape that follows the player from
//! moment to moment has to be made as it is heard, so the mod opens its own stream beside the game's (the system
//! mixes the two). It follows the game's Master and Ambient volumes all the same (lib.rs reads them).
//!
//! The stream lives on a thread of its own, which opens it when there is something to hear and lets it go after a
//! few seconds of silence (the title screen, the mod turned off), and opens it again if the device fails.
use crate::synth::{Scene, Synth};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub struct Audio {
    scene: Arc<Mutex<Scene>>,
    alive: Arc<AtomicBool>,
}

impl Audio {
    pub fn start() -> Self {
        let scene = Arc::new(Mutex::new(Scene::default()));
        let alive = Arc::new(AtomicBool::new(true));
        let (thread_scene, thread_alive) = (scene.clone(), alive.clone());
        let spawned = std::thread::Builder::new().name("wilds-audio".to_owned()).spawn(move || run(thread_scene, thread_alive));
        if let Err(e) = spawned {
            log::warn!(target: "horizon_mod_wilds", "[mod wilds] no soundscape: {e}");
        }
        Self { scene, alive }
    }

    /// The scene to play from now on.
    pub fn set(&self, scene: Scene) {
        if let Ok(mut s) = self.scene.lock() {
            *s = scene;
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Relaxed);
    }
}

fn run(scene: Arc<Mutex<Scene>>, alive: Arc<AtomicBool>) {
    let failed = Arc::new(AtomicBool::new(false));
    let mut stream: Option<cpal::Stream> = None;
    let mut quiet_since = Instant::now();
    let mut retry_at = Instant::now();
    while alive.load(Ordering::Relaxed) {
        let wanted = scene.lock().is_ok_and(|s| s.master > 0.0);
        let now = Instant::now();
        if wanted {
            quiet_since = now;
        }
        if failed.swap(false, Ordering::Relaxed) {
            // (the device went away: let go, and try the default one again in a moment)
            stream = None;
            retry_at = now + Duration::from_secs(2);
        }
        if stream.is_some() && now.duration_since(quiet_since) > Duration::from_secs(4) {
            stream = None;
        }
        if stream.is_none() && wanted && now >= retry_at {
            match open(scene.clone(), failed.clone()) {
                Ok(s) => stream = Some(s),
                Err(e) => {
                    static SAID: std::sync::Once = std::sync::Once::new();
                    SAID.call_once(|| log::warn!(target: "horizon_mod_wilds", "[mod wilds] no soundscape: {e}"));
                    retry_at = now + Duration::from_secs(10);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

fn open(scene: Arc<Mutex<Scene>>, failed: Arc<AtomicBool>) -> Result<cpal::Stream, String> {
    let device = cpal::default_host().default_output_device().ok_or("no sound device")?;
    let supported = device.default_output_config().map_err(|e| e.to_string())?;
    let format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    let stream = match format {
        cpal::SampleFormat::F32 => build::<f32>(&device, &config, scene, failed),
        cpal::SampleFormat::I16 => build::<i16>(&device, &config, scene, failed),
        cpal::SampleFormat::U16 => build::<u16>(&device, &config, scene, failed),
        cpal::SampleFormat::I32 => build::<i32>(&device, &config, scene, failed),
        other => return Err(format!("the sound device wants {other:?} samples")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    log::info!(
        target: "horizon_mod_wilds",
        "[mod wilds] the soundscape plays on {} ({} Hz, {} channels, {format:?})",
        device.name().unwrap_or_else(|_| "the default device".to_owned()),
        config.sample_rate.0,
        config.channels
    );
    Ok(stream)
}

fn build<T: cpal::SizedSample + cpal::FromSample<f32>>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    scene: Arc<Mutex<Scene>>,
    failed: Arc<AtomicBool>,
) -> Result<cpal::Stream, String> {
    let channels = usize::from(config.channels.max(1));
    let mut synth = Synth::new(config.sample_rate.0 as f32);
    let mut playing = Scene::default();
    // (room for any buffer the device asks for, so the callback never allocates)
    let mut stereo = vec![0.0f32; 2 * 16_384];
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _| {
                // (the game's thread holds this only to copy a scene in: never a wait worth hearing)
                if let Ok(s) = scene.try_lock() {
                    playing = *s;
                }
                for part in data.chunks_mut(channels * 16_384) {
                    let frames = part.len() / channels;
                    let rendered = &mut stereo[..frames * 2];
                    synth.render(&playing, rendered);
                    for (frame, s) in part.chunks_mut(channels).zip(rendered.chunks_exact(2)) {
                        if channels == 1 {
                            frame[0] = T::from_sample((s[0] + s[1]) * 0.5);
                        } else {
                            frame[0] = T::from_sample(s[0]);
                            frame[1] = T::from_sample(s[1]);
                            for rest in &mut frame[2..] {
                                *rest = T::EQUILIBRIUM;
                            }
                        }
                    }
                }
            },
            move |e| {
                log::debug!(target: "horizon_mod_wilds", "[mod wilds] soundscape: {e}");
                failed.store(true, Ordering::Relaxed);
            },
            None,
        )
        .map_err(|e| e.to_string())
}
