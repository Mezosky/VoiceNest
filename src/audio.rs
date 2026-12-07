use anyhow::{anyhow, bail, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig, SupportedStreamConfig};
use crossbeam_channel::Sender;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;
use voicenest::mixer::Mixer;
use voicenest::room::{AudioPort, Captured};
use voicenest::{Frame, RATE, SAMPLES};

pub struct Audio { _input: Stream, _output: Stream }

pub fn devices(input: bool) -> Vec<String> {
    let host = cpal::default_host();
    let list = if input { host.input_devices() } else { host.output_devices() };
    list.into_iter().flatten().filter_map(|d| d.name().ok()).collect()
}

fn device(input: bool, choice: &str) -> Result<Device> {
    let host = cpal::default_host();
    let kind = if input { "micrófono" } else { "salida" };
    if choice.is_empty() {
        return (if input { host.default_input_device() } else { host.default_output_device() })
            .ok_or_else(|| anyhow!("Windows no tiene {kind} predeterminado."));
    }
    let mut list = if input { host.input_devices()? } else { host.output_devices()? };
    list.find(|d| d.name().ok().as_deref() == Some(choice))
        .ok_or_else(|| anyhow!("El dispositivo de {kind} ya no está disponible."))
}

impl Audio {
    pub fn start(port: AudioPort, input_name: &str, output_name: &str, delay: usize, errors: Sender<String>) -> Result<Self> {
        let input = device(true, input_name)?;
        let output = device(false, output_name)?;
        let out = open(&output, output.default_output_config()?, false, &port, delay, &errors)
            .context("No se pudo abrir la salida de audio")?;
        let mic = open(&input, input.default_input_config()?, true, &port, delay, &errors)
            .context("No se pudo abrir el micrófono. Revisa el permiso de micrófono de Windows")?;
        out.play()?;
        mic.play()?;
        Ok(Self { _input: mic, _output: out })
    }
}

fn open(device: &Device, supported: SupportedStreamConfig, input: bool, port: &AudioPort,
        delay: usize, errors: &Sender<String>) -> Result<Stream> {
    let mut config = supported.config();
    let frames = (config.sample_rate.0 / 200).max(1);
    if let cpal::SupportedBufferSize::Range { min, max } = supported.buffer_size() {
        config.buffer_size = cpal::BufferSize::Fixed(frames.clamp(*min, *max));
    }
    let build = |cfg: &StreamConfig| -> Result<Stream> {
        macro_rules! build_type {
            ($t:ty) => {
                if input { capture::<$t>(device, cfg, port.clone(), errors.clone()) }
                else { playback::<$t>(device, cfg, port.clone(), delay, errors.clone()) }
            };
        }
        Ok(match supported.sample_format() {
            SampleFormat::F32 => build_type!(f32),
            SampleFormat::F64 => build_type!(f64),
            SampleFormat::I8 => build_type!(i8),
            SampleFormat::I16 => build_type!(i16),
            SampleFormat::I32 => build_type!(i32),
            SampleFormat::I64 => build_type!(i64),
            SampleFormat::U8 => build_type!(u8),
            SampleFormat::U16 => build_type!(u16),
            SampleFormat::U32 => build_type!(u32),
            SampleFormat::U64 => build_type!(u64),
            other => bail!("Formato de audio incompatible: {other:?}"),
        }?)
    };
    match build(&config) {
        Ok(stream) => Ok(stream),
        Err(_) if matches!(config.buffer_size, cpal::BufferSize::Fixed(_)) => {
            config.buffer_size = cpal::BufferSize::Default;
            build(&config)
        }
        Err(err) => Err(err),
    }
}

fn capture<T>(device: &Device, cfg: &StreamConfig, port: AudioPort, errors: Sender<String>)
    -> Result<Stream, cpal::BuildStreamError>
where T: SizedSample, f32: FromSample<T> {
    let channels = cfg.channels as usize;
    let sample_rate = cfg.sample_rate.0 as u64;
    let mut phase = 0_u64;
    let mut prev = 0.0;
    let mut used = 0;
    let mut pcm = [0; SAMPLES];
    let gain = 1.0 / channels as f32;
    device.build_input_stream(cfg, move |data: &[T], _| {
        port.meters.capture_block_us.store(block_us(data.len(), channels, sample_rate), Relaxed);
        // Una lectura por bloque: el silencio no necesita precisión de muestra.
        let muted = port.meters.muted.load(Relaxed);
        for row in data.chunks_exact(channels) {
            let mono = row.iter().map(|&v| f32::from_sample_(v)).sum::<f32>() * gain;
            phase += RATE as u64;
            while phase >= sample_rate {
                phase -= sample_rate;
                let fraction = 1.0 - phase as f32 / RATE as f32;
                let sample = prev + (mono - prev) * fraction;
                pcm[used] = if muted { 0 } else { (sample.clamp(-1.0, 1.0) * 32767.0) as i16 };
                used += 1;
                if used == SAMPLES {
                    if port.capture.try_send(Captured { pcm, at: Instant::now() }).is_err() { port.meters.drops.fetch_add(1, Relaxed); }
                    used = 0;
                }
            }
            prev = mono;
        }
    }, move |e| { let _ = errors.try_send(format!("Micrófono: {e}")); }, None)
}

fn playback<T>(device: &Device, cfg: &StreamConfig, port: AudioPort, delay: usize, errors: Sender<String>)
    -> Result<Stream, cpal::BuildStreamError>
where T: SizedSample + FromSample<f32> {
    let channels = cfg.channels as usize;
    let sample_rate = cfg.sample_rate.0 as u64;
    let mut mixer = Mixer::new(delay);
    let mut pcm: Frame = [0; SAMPLES];
    let mut index = SAMPLES;
    let mut phase = 0_u64;
    let mut prev = 0.0;
    let mut next = 0.0;
    device.build_output_stream(cfg, move |out: &mut [T], _| {
        port.meters.playback_block_us.store(block_us(out.len(), channels, sample_rate), Relaxed);
        for row in out.chunks_exact_mut(channels) {
            let sample = prev + (next - prev) * (phase as f32 / sample_rate as f32);
            row.fill(T::from_sample_(sample));
            phase += RATE as u64;
            while phase >= sample_rate {
                phase -= sample_rate;
                if index == SAMPLES {
                    for _ in 0..port.playback.capacity() {
                        let Some(voice) = port.playback.pop() else { break };
                        mixer.push(voice);
                    }
                    for seat in 0..voicenest::SEATS { mixer.set_volume(seat, port.meters.volume(seat as u8)); }
                    port.meters.gaps.fetch_add(mixer.render(&mut pcm), Relaxed);
                    port.meters.cushion_ms.store(mixer.cushion_ms(), Relaxed);
                    index = 0;
                }
                prev = next;
                next = pcm[index] as f32 / 32768.0;
                index += 1;
            }
        }
    }, move |e| { let _ = errors.try_send(format!("Salida de audio: {e}")); }, None)
}

fn block_us(samples: usize, channels: usize, sample_rate: u64) -> u32 {
    ((samples / channels) as u64 * 1_000_000 / sample_rate) as u32
}
