//! Microphone capture via cpal. Records the input into an in-memory ring of
//! samples; on stop, downmixes to mono and resamples to 16 kHz, then encodes
//! a 16-bit PCM WAV that can be uploaded directly to the Groq Whisper API.
//!
//! The recorder runs on its own thread; control goes through the public
//! `Recorder` handle.

use anyhow::{anyhow, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Sample, SampleFormat};
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

const TARGET_SAMPLE_RATE: u32 = 16_000;

pub struct Recorder {
    inner: Arc<Inner>,
}

struct Inner {
    samples: Mutex<Vec<f32>>,
    /// Source sample rate while a stream is active.
    src_rate: Mutex<u32>,
    /// Source channel count while a stream is active.
    src_channels: Mutex<u16>,
    recording: AtomicBool,
    /// The cpal stream is held inside an Option; dropping the stream stops it.
    stream: Mutex<Option<cpal::Stream>>,
}

unsafe impl Send for Inner {}
unsafe impl Sync for Inner {}

impl Default for Recorder {
    fn default() -> Self {
        Self::new()
    }
}

impl Recorder {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Inner {
                samples: Mutex::new(Vec::with_capacity(16_000 * 60)),
                src_rate: Mutex::new(TARGET_SAMPLE_RATE),
                src_channels: Mutex::new(1),
                recording: AtomicBool::new(false),
                stream: Mutex::new(None),
            }),
        }
    }

    pub fn is_recording(&self) -> bool {
        self.inner.recording.load(Ordering::Relaxed)
    }

    /// Starts capturing from the named device, or the default if `device_name`
    /// is empty. Idempotent: a second call while recording is a no-op.
    pub fn start(&self, device_name: &str) -> Result<()> {
        if self.is_recording() {
            return Ok(());
        }

        let host = cpal::default_host();
        let device = if device_name.is_empty() {
            host.default_input_device()
                .context("no default input device")?
        } else {
            let mut found = None;
            for d in host.input_devices().context("enumerating input devices")? {
                if let Ok(name) = d.name() {
                    if name == device_name {
                        found = Some(d);
                        break;
                    }
                }
            }
            found.unwrap_or_else(|| {
                host.default_input_device()
                    .expect("no default input device")
            })
        };

        let config = device
            .default_input_config()
            .context("getting default input config")?;
        let sample_format = config.sample_format();
        let stream_config: cpal::StreamConfig = config.clone().into();

        {
            let mut samples = self.inner.samples.lock();
            samples.clear();
            *self.inner.src_rate.lock() = stream_config.sample_rate.0;
            *self.inner.src_channels.lock() = stream_config.channels;
        }

        let inner = Arc::clone(&self.inner);
        let err_fn = |e| tracing::error!(error = ?e, "audio stream error");

        let stream = match sample_format {
            SampleFormat::F32 => device.build_input_stream(
                &stream_config,
                move |data: &[f32], _| append_f32(&inner, data),
                err_fn,
                None,
            ),
            SampleFormat::I16 => device.build_input_stream(
                &stream_config,
                move |data: &[i16], _| append_i16(&inner, data),
                err_fn,
                None,
            ),
            SampleFormat::U16 => device.build_input_stream(
                &stream_config,
                move |data: &[u16], _| append_u16(&inner, data),
                err_fn,
                None,
            ),
            other => return Err(anyhow!("unsupported sample format: {other:?}")),
        }
        .context("building input stream")?;

        stream.play().context("starting input stream")?;
        *self.inner.stream.lock() = Some(stream);
        self.inner.recording.store(true, Ordering::Relaxed);
        Ok(())
    }

    /// Stops capturing and returns the recorded audio as a 16 kHz mono
    /// 16-bit PCM WAV file in memory.
    pub fn stop(&self) -> Result<Vec<u8>> {
        if !self.is_recording() {
            return Err(anyhow!("not recording"));
        }
        self.inner.recording.store(false, Ordering::Relaxed);
        // Drop the stream, which stops capture.
        *self.inner.stream.lock() = None;

        let raw = std::mem::take(&mut *self.inner.samples.lock());
        let src_rate = *self.inner.src_rate.lock();
        let src_channels = *self.inner.src_channels.lock();

        let mono = downmix_to_mono(&raw, src_channels);
        let resampled = if src_rate == TARGET_SAMPLE_RATE {
            mono
        } else {
            linear_resample(&mono, src_rate, TARGET_SAMPLE_RATE)
        };
        encode_wav_pcm16_mono(&resampled, TARGET_SAMPLE_RATE)
    }

}

pub fn list_input_devices() -> Result<Vec<String>> {
    let host = cpal::default_host();
    let mut out = Vec::new();
    for d in host.input_devices().context("enumerating input devices")? {
        if let Ok(name) = d.name() {
            out.push(name);
        }
    }
    Ok(out)
}

fn append_f32(inner: &Arc<Inner>, data: &[f32]) {
    if !inner.recording.load(Ordering::Relaxed) {
        return;
    }
    inner.samples.lock().extend_from_slice(data);
}

fn append_i16(inner: &Arc<Inner>, data: &[i16]) {
    if !inner.recording.load(Ordering::Relaxed) {
        return;
    }
    let mut buf = inner.samples.lock();
    buf.reserve(data.len());
    for &s in data {
        buf.push(s.to_sample::<f32>());
    }
}

fn append_u16(inner: &Arc<Inner>, data: &[u16]) {
    if !inner.recording.load(Ordering::Relaxed) {
        return;
    }
    let mut buf = inner.samples.lock();
    buf.reserve(data.len());
    for &s in data {
        buf.push(s.to_sample::<f32>());
    }
}

fn downmix_to_mono(samples: &[f32], channels: u16) -> Vec<f32> {
    if channels <= 1 {
        return samples.to_vec();
    }
    let n = channels as usize;
    let frames = samples.len() / n;
    let mut out = Vec::with_capacity(frames);
    for f in 0..frames {
        let start = f * n;
        let mut acc = 0.0f32;
        for c in 0..n {
            acc += samples[start + c];
        }
        out.push(acc / n as f32);
    }
    out
}

/// Simple linear interpolation resampler. Audio quality is good enough for
/// speech recognition at 16 kHz; replace with `rubato` if quality matters.
fn linear_resample(input: &[f32], src_rate: u32, dst_rate: u32) -> Vec<f32> {
    if input.is_empty() || src_rate == dst_rate {
        return input.to_vec();
    }
    let ratio = dst_rate as f64 / src_rate as f64;
    let out_len = ((input.len() as f64) * ratio).round() as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let src_pos = i as f64 / ratio;
        let lo = src_pos.floor() as usize;
        let hi = (lo + 1).min(input.len() - 1);
        let frac = src_pos - lo as f64;
        let s = input[lo] as f64 * (1.0 - frac) + input[hi] as f64 * frac;
        out.push(s as f32);
    }
    out
}

fn encode_wav_pcm16_mono(samples: &[f32], sample_rate: u32) -> Result<Vec<u8>> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut buf: Vec<u8> = Vec::with_capacity(samples.len() * 2 + 44);
    {
        let cursor = std::io::Cursor::new(&mut buf);
        let mut writer = hound::WavWriter::new(cursor, spec)?;
        for &s in samples {
            let clamped = s.clamp(-1.0, 1.0);
            let v = (clamped * i16::MAX as f32) as i16;
            writer.write_sample(v)?;
        }
        writer.finalize()?;
    }
    Ok(buf)
}
