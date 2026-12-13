//! A look and a listen without the game: writes the motes' sprite sheet (enlarged) as a PNG, and for each of a
//! few places twenty seconds of its soundscape as a WAV with a picture of its spectrum, and says how loud each is.
#![allow(dead_code)]

#[path = "../../mod/api/src/bank.rs"]
mod bank;
#[path = "../../mod/api/src/cave.rs"]
mod cave;
#[path = "../../mod/api/src/env.rs"]
mod env;
#[path = "../../mod/api/src/flight.rs"]
#[allow(dead_code)]
mod flight;
#[path = "../../mod/api/src/habitat.rs"]
mod habitat;
#[path = "../../mod/api/src/motes.rs"]
mod motes;
#[path = "../../mod/api/src/rivers.rs"]
mod rivers;
#[path = "../../mod/api/src/scan.rs"]
mod scan;
#[path = "../../mod/api/src/soundscape.rs"]
mod soundscape;
#[path = "../../mod/api/src/sprites.rs"]
mod sprites;
#[path = "../../mod/api/src/sampler.rs"]
mod sampler;
#[path = "../../mod/api/src/synth.rs"]
mod synth;
#[path = "../../mod/api/src/wind.rs"]
mod wind;

use std::f32::consts::PI;
use std::path::Path;

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (!(crc & 1)).wrapping_add(1));
        }
    }
    !crc
}

/// A PNG of `width` by `height` RGBA pixels (stored, not compressed: these are small).
fn png(path: &Path, width: usize, height: usize, rgba: &[u8]) {
    let mut raw = Vec::with_capacity((width * 4 + 1) * height);
    for row in rgba.chunks(width * 4) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut zlib = vec![0x78, 0x01];
    let mut blocks = raw.chunks(65_535).peekable();
    while let Some(block) = blocks.next() {
        zlib.push(u8::from(blocks.peek().is_none()));
        zlib.extend_from_slice(&(block.len() as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(block.len() as u16)).to_le_bytes());
        zlib.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &raw {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    zlib.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut chunk = |kind: &[u8; 4], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc32(&body).to_be_bytes());
    };
    let mut header = Vec::new();
    header.extend_from_slice(&(width as u32).to_be_bytes());
    header.extend_from_slice(&(height as u32).to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(b"IHDR", &header);
    chunk(b"IDAT", &zlib);
    chunk(b"IEND", &[]);
    std::fs::write(path, out).expect("write the png");
}

fn wav(path: &Path, rate: u32, stereo: &[f32]) {
    let data: Vec<u8> = stereo.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * 32_767.0) as i16).to_le_bytes()).collect();
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    std::fs::write(path, out).expect("write the wav");
}

fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let angle = -2.0 * PI / len as f32;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (c, s) = ((angle * k as f32).cos(), (angle * k as f32).sin());
                let (a, b) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        len <<= 1;
    }
}

/// The spectrum over time: left to right the seconds, bottom to top 0 to 12 kHz, brighter is louder (60 dB from
/// black to white-hot).
fn spectrogram(path: &Path, rate: f32, stereo: &[f32]) {
    const N: usize = 2048;
    let mono: Vec<f32> = stereo.chunks_exact(2).map(|f| (f[0] + f[1]) * 0.5).collect();
    let (width, height) = (1000usize, 256usize);
    let hop = (mono.len().saturating_sub(N)) / width;
    let top_bin = (12_000.0 / rate * N as f32) as usize;
    let mut pixels = vec![0u8; width * height * 4];
    for x in 0..width {
        let mut re: Vec<f32> = (0..N).map(|i| mono[x * hop + i] * (0.5 - 0.5 * (2.0 * PI * i as f32 / N as f32).cos())).collect();
        let mut im = vec![0.0; N];
        fft(&mut re, &mut im);
        for y in 0..height {
            let (from, to) = (y * top_bin / height, ((y + 1) * top_bin / height).max(y * top_bin / height + 1));
            let power = (from..to).map(|b| re[b] * re[b] + im[b] * im[b]).fold(0.0f32, f32::max);
            let db = 10.0 * (power / (N * N) as f32 * 16.0 + 1e-12).log10();
            let v = ((db + 90.0) / 60.0).clamp(0.0, 1.0);
            let i = ((height - 1 - y) * width + x) * 4;
            pixels[i..i + 4].copy_from_slice(&[(v * 2.0).min(1.0).mul_add(255.0, 0.0) as u8, (v * v * 255.0) as u8, ((v - 0.7).max(0.0) * 850.0) as u8, 255]);
        }
    }
    png(path, width, height, &pixels);
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "out".to_owned());
    let out = Path::new(&out);
    std::fs::create_dir_all(out).expect("make the folder");

    // the sprite sheet, each texel 12 pixels across, on a chequered ground so the clear parts show
    let sheet = sprites::sheet();
    let scale = 12;
    let (w, h) = (sprites::WIDTH * scale, sprites::HEIGHT * scale);
    let mut big = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let src = ((y / scale) * sprites::WIDTH + x / scale) * 4;
            let ground = if ((x / 24) + (y / 24)) % 2 == 0 { 70.0 } else { 100.0 };
            let ground = [ground * 0.6, ground * 0.9, ground * 0.7];
            let a = f32::from(sheet[src + 3]) / 255.0;
            let i = (y * w + x) * 4;
            for c in 0..3 {
                // (tinted as a butterfly would be, to see the body stay dark)
                let tint = [1.0, 0.75, 0.3][c];
                big[i + c] = (f32::from(sheet[src + c]) * tint * a + ground[c] * (1.0 - a)) as u8;
            }
            big[i + 3] = 255;
        }
    }
    png(&out.join("sprites.png"), w, h, &big);
    println!("sprites.png");

    let rate = 48_000.0;
    bank::get();
    for (name, biome, hour, mut tune) in soundscape::previews() {
        let mut e = env::Env { habitat: habitat::habitat(biome), ..env::Env::default() };
        (e.sun, e.dawn, e.dusk) = env::day_parts(hour);
        tune(&mut e);
        let scene = soundscape::scene(&e, 1.0, 0.0);
        let mut synth = synth::Synth::new(rate);
        let mut samples = vec![0.0f32; (20.0 * rate) as usize * 2];
        // (the gusts come and go as they would)
        for (i, chunk) in samples.chunks_mut(960).enumerate() {
            let seconds = i as f64 * 0.01 + 300.0;
            let (_, _, gust) = env::wind(seconds, e.rain, e.thunder, e.altitude);
            synth.render(&synth::Scene { gust, ..scene }, chunk);
        }
        let body = &samples[rate as usize * 4..];
        let rms = (body.iter().map(|s| s * s).sum::<f32>() / body.len() as f32).sqrt();
        let peak = body.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        println!("{name:<16} rms {:6.1} dB   peak {:6.1} dB", 20.0 * rms.max(1e-9).log10(), 20.0 * peak.max(1e-9).log10());
        wav(&out.join(format!("{name}.wav")), rate as u32, &samples);
        spectrogram(&out.join(format!("{name}.png")), rate, &samples);
    }
}
