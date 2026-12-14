//! The recorded sounds (`data/sounds`, cut and credited by `tools/sounds.py`, NOTICE.md there), compiled into the mod
//! and decoded once, off the audio thread, into memory: mono 16-bit at the file's own rate (some 2,300 seconds of
//! sound, about 200 MB for all of them: `the_bank_fits_in_memory` prints it). Until the bank is ready the sampled
//! layers are silent; nothing waits for it.
use std::sync::{Once, OnceLock};

#[path = "bank_files.rs"]
mod files;

/// One decoded file.
pub struct Clip {
    pub name: &'static str,
    pub pcm: Vec<i16>,
    pub rate: f32,
    /// A one-shot (played through once), else a bed (looped by crossfading its ends over `fade` seconds). (The tests
    /// check it; the mix knows which is which by name.)
    #[cfg_attr(not(test), allow(dead_code))]
    pub shot: bool,
    pub fade: f32,
}

pub struct Bank {
    pub clips: Vec<Clip>,
}

impl Bank {
    /// The clip called `name`.
    pub fn find(&self, name: &str) -> Option<u16> {
        self.clips.iter().position(|c| c.name == name).map(|i| i as u16)
    }
    /// The clips `name`, or `name_1`, `name_2`, ... (one sound's takes), in order.
    pub fn takes<'a>(&'a self, name: &'a str) -> impl Iterator<Item = u16> + 'a {
        self.clips.iter().enumerate().filter_map(move |(i, c)| {
            let rest = c.name.strip_prefix(name)?;
            (rest.is_empty() || rest.starts_with('_')).then_some(i as u16)
        })
    }
}

static BANK: OnceLock<Bank> = OnceLock::new();
static WARM: Once = Once::new();

/// The bank if it's decoded, else `None` (and nothing waits).
pub fn ready() -> Option<&'static Bank> {
    BANK.get()
}

/// Starts decoding on a thread of its own, once.
pub fn warm() {
    WARM.call_once(|| {
        let spawned = std::thread::Builder::new().name("wilds-sounds".to_owned()).spawn(|| {
            get();
        });
        if let Err(e) = spawned {
            log::warn!(target: "horizon_mod_wilds", "Horizon Wilds: no thread to decode the sounds on ({e}); decoding them here");
            get();
        }
    });
}

/// The bank, decoding it here if it isn't yet (the tests and the preview, which want it whole before they listen).
pub fn get() -> &'static Bank {
    BANK.get_or_init(load)
}

fn load() -> Bank {
    let started = std::time::Instant::now();
    // (a few at once: the files are independent, and it's done in well under a second)
    let jobs = std::thread::available_parallelism().map_or(2, |n| n.get().clamp(1, 6));
    let mut decoded: Vec<Option<(Vec<i16>, f32)>> = Vec::new();
    decoded.resize_with(files::FILES.len(), || None);
    std::thread::scope(|s| {
        for (k, chunk) in decoded.chunks_mut(files::FILES.len().div_ceil(jobs)).enumerate() {
            let at = k * files::FILES.len().div_ceil(jobs);
            s.spawn(move || {
                for (i, slot) in chunk.iter_mut().enumerate() {
                    let file = &files::FILES[at + i];
                    match decode(file.ogg) {
                        Ok(got) => *slot = Some(got),
                        Err(e) => log::warn!(target: "horizon_mod_wilds", "Horizon Wilds: the sound {} didn't decode ({e}); it stays silent", file.name),
                    }
                }
            });
        }
    });
    let clips: Vec<Clip> = files::FILES
        .iter()
        .zip(decoded)
        .map(|(f, d)| {
            let (pcm, rate) = d.unwrap_or((Vec::new(), 44_100.0));
            Clip { name: f.name, pcm, rate, shot: f.shot, fade: f.fade }
        })
        .collect();
    let samples: usize = clips.iter().map(|c| c.pcm.len()).sum();
    log::info!(
        target: "horizon_mod_wilds",
        "Horizon Wilds: {} sounds decoded in {:.2} s ({:.0} MB)",
        clips.len(),
        started.elapsed().as_secs_f32(),
        (samples * 2) as f32 / 1e6
    );
    Bank { clips }
}

/// An OGG Vorbis file as mono 16-bit samples (the first channel if there are more) and its rate.
pub fn decode(ogg: &'static [u8]) -> Result<(Vec<i16>, f32), String> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::DecoderOptions;
    use symphonia::core::errors::Error;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let stream = MediaSourceStream::new(Box::new(std::io::Cursor::new(ogg)), Default::default());
    let mut hint = Hint::new();
    hint.with_extension("ogg");
    let probed = symphonia::default::get_probe()
        .format(&hint, stream, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|e| e.to_string())?;
    let mut format = probed.format;
    let track = format.default_track().ok_or("no track")?;
    let (id, params) = (track.id, track.codec_params.clone());
    let rate = params.sample_rate.ok_or("no sample rate")? as f32;
    let mut decoder = symphonia::default::get_codecs().make(&params, &DecoderOptions::default()).map_err(|e| e.to_string())?;
    let mut pcm = Vec::with_capacity(params.n_frames.unwrap_or(0) as usize);
    let mut buffer: Option<SampleBuffer<i16>> = None;
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(Error::ResetRequired) => break,
            Err(e) => return Err(e.to_string()),
        };
        if packet.track_id() != id {
            continue;
        }
        let audio = match decoder.decode(&packet) {
            Ok(a) => a,
            // (a damaged packet: skip it)
            Err(Error::DecodeError(_)) => continue,
            Err(e) => return Err(e.to_string()),
        };
        let spec = *audio.spec();
        let channels = spec.channels.count().max(1);
        let buf = match &mut buffer {
            Some(b) if b.capacity() >= audio.capacity() * channels => b,
            _ => buffer.insert(SampleBuffer::new(audio.capacity() as u64, spec)),
        };
        buf.copy_interleaved_ref(audio);
        pcm.extend(buf.samples().iter().step_by(channels));
    }
    if pcm.is_empty() {
        return Err("no samples".to_owned());
    }
    Ok((pcm, rate))
}

#[cfg(test)]
mod tests {
    /// What the decoded bank holds in memory, printed (`--nocapture`), and kept under 300 MB.
    #[test]
    fn the_bank_fits_in_memory() {
        let bank = super::get();
        let bytes: usize = bank.clips.iter().map(|c| c.pcm.len() * 2).sum();
        let seconds: f32 = bank.clips.iter().map(|c| c.pcm.len() as f32 / c.rate).sum();
        println!("the sound bank: {} clips, {seconds:.0} s of sound, {:.0} MB decoded", bank.clips.len(), bytes as f64 / 1e6);
        assert!(bytes > 100_000_000 && bytes < 300_000_000, "{bytes} bytes");
    }
}
