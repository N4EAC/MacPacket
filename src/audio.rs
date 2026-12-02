use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rustfft::{num_complex::Complex, FftPlanner};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Instant,
};
#[derive(Default)]
pub struct Samples {
    pub ring: VecDeque<f32>,
    pub rms: f32,
    pub peak: f32,
    pub clips: u64,
    pub total: u64,
    pub rate: u32,
    pub error: Option<String>,
    pub last: Option<Instant>,
}
pub struct Monitor {
    _stream: cpal::Stream,
    pub samples: Arc<Mutex<Samples>>,
}
pub fn inputs() -> Vec<String> {
    cpal::default_host()
        .input_devices()
        .map(|ds| ds.filter_map(|d| d.name().ok()).collect())
        .unwrap_or_default()
}
pub fn outputs() -> Vec<String> {
    cpal::default_host()
        .output_devices()
        .map(|ds| ds.filter_map(|d| d.name().ok()).collect())
        .unwrap_or_default()
}
/// Dire Wolf's macOS PortAudio backend requires real device names.
pub fn resolve_modem_devices(config: &mut crate::config::Config) -> Result<(), String> {
    let host = cpal::default_host();
    if config.input.is_empty() {
        config.input = host
            .default_input_device()
            .ok_or("No default audio input; select a receive device in Station setup")?
            .name()
            .map_err(|e| format!("Cannot identify default input: {e}"))?;
    }
    if config.output.is_empty() {
        config.output = host
            .default_output_device()
            .ok_or("No default audio output; select a transmit device in Station setup")?
            .name()
            .map_err(|e| format!("Cannot identify default output: {e}"))?;
    }
    Ok(())
}
impl Monitor {
    pub fn start(name: &str) -> Result<Self, String> {
        let host = cpal::default_host();
        let device = if name.is_empty() {
            host.default_input_device()
        } else {
            host.input_devices()
                .map_err(|e| e.to_string())?
                .find(|d| d.name().is_ok_and(|n| n == name))
        }
        .ok_or("Audio input not found")?;
        let cfg = device.default_input_config().map_err(|e| e.to_string())?;
        let samples = Arc::new(Mutex::new(Samples {
            rate: cfg.sample_rate().0,
            ring: VecDeque::with_capacity(2048),
            ..Default::default()
        }));
        let state = samples.clone();
        let errors = samples.clone();
        let err = move |e: cpal::StreamError| {
            if let Ok(mut s) = errors.try_lock() {
                s.error = Some(e.to_string());
            }
        };
        let channels = cfg.channels() as usize;
        fn capture<T: cpal::Sample>(data: &[T], ch: usize, state: &Arc<Mutex<Samples>>)
        where
            f32: cpal::FromSample<T>,
        {
            if let Ok(mut s) = state.try_lock() {
                let mut power = 0.0f32;
                let mut peak = 0.0f32;
                let mut n = 0;
                // First audio channel, matching the mono Dire Wolf channel.
                for frame in data.chunks(ch) {
                    let x = frame[0].to_sample::<f32>();
                    power += x * x;
                    peak = peak.max(x.abs());
                    if x.abs() >= 0.999 {
                        s.clips += 1;
                    }
                    s.total += 1;
                    n += 1;
                    if s.ring.len() == 2048 {
                        s.ring.pop_front();
                    }
                    s.ring.push_back(x);
                }
                if n > 0 {
                    s.rms = (power / n as f32).sqrt();
                    s.peak = peak;
                    s.last = Some(Instant::now());
                }
            }
        }
        let stream = match cfg.sample_format() {
            cpal::SampleFormat::F32 => device.build_input_stream(
                &cfg.into(),
                move |d: &[f32], _| capture(d, channels, &state),
                err,
                None,
            ),
            cpal::SampleFormat::I16 => device.build_input_stream(
                &cfg.into(),
                move |d: &[i16], _| capture(d, channels, &state),
                err,
                None,
            ),
            cpal::SampleFormat::U16 => device.build_input_stream(
                &cfg.into(),
                move |d: &[u16], _| capture(d, channels, &state),
                err,
                None,
            ),
            other => return Err(format!("Unsupported monitor sample format {other:?}")),
        }
        .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Self {
            _stream: stream,
            samples,
        })
    }
}
pub fn db(x: f32) -> f64 {
    20.0 * (x.max(0.000001) as f64).log10()
}
pub fn spectrum(samples: &VecDeque<f32>, rate: u32) -> Vec<[f64; 2]> {
    let n = 1024;
    if samples.len() < n {
        return Vec::new();
    }
    let mut buffer: Vec<Complex<f32>> = samples
        .iter()
        .skip(samples.len() - n)
        .enumerate()
        .map(|(i, x)| {
            Complex::new(
                x * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos()),
                0.0,
            )
        })
        .collect();
    FftPlanner::new().plan_fft_forward(n).process(&mut buffer);
    buffer[..n / 2]
        .iter()
        .enumerate()
        .map(|(i, x)| {
            [
                i as f64 * rate as f64 / n as f64,
                db(x.norm() * 4.0 / n as f32),
            ]
        })
        .collect()
}
