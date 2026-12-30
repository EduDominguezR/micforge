//! Medición del efecto de Equalizer APO sobre una salida: tono de 1 kHz a
//! -30 dBFS y captura loopback de WASAPI. Solo se usa para comprobar el EQ de
//! música; no toca el camino del micrófono ni el DSP.

use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    SampleFormat,
};
use std::{
    ffi::c_void,
    ptr,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::{GUID, PCWSTR},
    Win32::{
        Foundation::RPC_E_CHANGED_MODE,
        Media::Audio::{
            IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator,
            AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
            WAVEFORMATEX,
        },
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
            COINIT_MULTITHREADED,
        },
    },
};

const FLOAT_GUID: GUID = GUID::from_u128(0x0000_0003_0000_0010_8000_00aa_0038_9b71);
const PCM_GUID: GUID = GUID::from_u128(0x0000_0001_0000_0010_8000_00aa_0038_9b71);
const WAVE_FORMAT_PCM: u32 = 1;
const WAVE_FORMAT_IEEE_FLOAT: u32 = 3;
const WAVE_FORMAT_EXTENSIBLE: u32 = 0xfffe;
pub const CANCELLED: &str = "Comprobación cancelada";
const TONE_HZ: f32 = 1000.0;
const TONE_AMPLITUDE: f32 = 0.031_622_8; // -30 dBFS
const BURST: f64 = 1.0;
const FADE: f64 = 0.05;
const CAPTURE: Duration = Duration::from_millis(1500);
const SKIP: Duration = Duration::from_millis(350);
const WINDOW: Duration = Duration::from_millis(100);

struct Com(bool);

struct MixFormat(*mut WAVEFORMATEX);

impl Drop for MixFormat {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0.cast::<c_void>())) };
    }
}

impl Com {
    fn acquire() -> Result<Self, String> {
        unsafe {
            let result = CoInitializeEx(None, COINIT_MULTITHREADED);
            if result == RPC_E_CHANGED_MODE {
                return Ok(Self(false));
            }
            result.ok().map_err(|e| e.to_string())?;
            Ok(Self(true))
        }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

/// Amplitud, en dBFS, del tono de 1 kHz capturado por loopback mientras suena.
pub fn tone_level(device_name: &str, guid: &str, cancel: &AtomicBool) -> Result<f32, String> {
    let stream = play_tone(device_name)?;
    let result = capture_tone(&endpoint_id(guid), cancel);
    drop(stream);
    result
}

fn endpoint_id(guid: &str) -> String {
    format!("{{0.0.0.00000000}}.{guid}")
}

fn play_tone(name: &str) -> Result<cpal::Stream, String> {
    let host = cpal::host_from_id(cpal::HostId::Wasapi).map_err(|e| e.to_string())?;
    let device = host
        .output_devices()
        .map_err(|e| e.to_string())?
        .find(|device| device.name().ok().as_deref() == Some(name))
        .ok_or_else(|| format!("No se encuentra la salida «{name}»"))?;
    let supported = device.default_output_config().map_err(|e| e.to_string())?;
    let config = supported.config();
    let channels = config.channels as usize;
    let rate = config.sample_rate.0 as f64;
    let step = std::f64::consts::TAU * f64::from(TONE_HZ) / rate;
    let mut phase = 0.0_f64;
    let mut elapsed = 0.0_f64;
    let mut sample = move || {
        // Un solo tono de 1 s con 50 ms de entrada y salida; el resto silencio.
        let envelope = if elapsed < BURST {
            (elapsed / FADE)
                .min(1.0)
                .min((BURST - elapsed) / FADE)
                .max(0.0)
        } else {
            0.0
        };
        let value = (phase.sin() * f64::from(TONE_AMPLITUDE) * envelope) as f32;
        phase += step;
        if phase > std::f64::consts::TAU {
            phase -= std::f64::consts::TAU;
        }
        elapsed += 1.0 / rate;
        value
    };
    let error = |e| eprintln!("MicForge prueba de música: {e}");
    let stream = match supported.sample_format() {
        SampleFormat::F32 => device.build_output_stream(
            &config,
            move |buffer: &mut [f32], _| {
                for frame in buffer.chunks_mut(channels) {
                    frame.fill(sample());
                }
            },
            error,
            None,
        ),
        SampleFormat::I16 => device.build_output_stream(
            &config,
            move |buffer: &mut [i16], _| {
                for frame in buffer.chunks_mut(channels) {
                    let value = (sample() * i16::MAX as f32) as i16;
                    frame.fill(value);
                }
            },
            error,
            None,
        ),
        other => return Err(format!("Formato de salida no compatible: {other:?}")),
    }
    .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

fn capture_tone(id: &str, cancel: &AtomicBool) -> Result<f32, String> {
    let _com = Com::acquire()?;
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| e.to_string())?;
        let wide = id.encode_utf16().chain([0]).collect::<Vec<_>>();
        let device = enumerator
            .GetDevice(PCWSTR(wide.as_ptr()))
            .map_err(|e| e.to_string())?;
        let client: IAudioClient = device
            .Activate(CLSCTX_INPROC_SERVER, None)
            .map_err(|e| e.to_string())?;
        let format = MixFormat(client.GetMixFormat().map_err(|e| e.to_string())?);
        let (rate, channels, kind) = parse_format(format.0)?;
        client
            .Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK,
                2_000_000,
                0,
                format.0,
                None,
            )
            .map_err(|e| e.to_string())?;
        let capture: IAudioCaptureClient = client.GetService().map_err(|e| e.to_string())?;
        client.Start().map_err(|e| e.to_string())?;
        let mut mono = Vec::new();
        let started = Instant::now();
        let mut cancelled = false;
        while started.elapsed() < CAPTURE {
            thread::sleep(Duration::from_millis(5));
            if cancel.load(Ordering::Relaxed) {
                cancelled = true;
                break;
            }
            let mut packet = capture.GetNextPacketSize().map_err(|e| e.to_string())?;
            while packet > 0 {
                let mut data: *mut u8 = ptr::null_mut();
                let mut frames = 0u32;
                let mut flags = 0u32;
                capture
                    .GetBuffer(&mut data, &mut frames, &mut flags, None, None)
                    .map_err(|e| e.to_string())?;
                let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
                let decoded = if silent {
                    mono.resize(mono.len() + frames as usize, 0.0);
                    Ok(())
                } else if data.is_null() {
                    Err("WASAPI devolvió un paquete sin datos".into())
                } else {
                    let stride = channels * kind.size();
                    match (frames as usize)
                        .checked_mul(stride)
                        .filter(|size| *size <= isize::MAX as usize)
                    {
                        Some(bytes) => {
                            let slice = std::slice::from_raw_parts(data, bytes);
                            decode_frames(slice, kind, channels, &mut mono)
                        }
                        None => Err("El paquete WASAPI supera el tamaño admitido".into()),
                    }
                };
                capture.ReleaseBuffer(frames).map_err(|e| e.to_string())?;
                decoded?;
                packet = capture.GetNextPacketSize().map_err(|e| e.to_string())?;
            }
        }
        client.Stop().map_err(|e| e.to_string())?;
        if cancelled {
            return Err(CANCELLED.into());
        }
        if mono.is_empty() {
            return Err("La captura loopback no devolvió audio".into());
        }
        let skip = (rate as f64 * SKIP.as_secs_f64()) as usize;
        let size = (rate as f64 * WINDOW.as_secs_f64()) as usize;
        if mono.len() < skip + size {
            return Err("La captura loopback fue demasiado corta".into());
        }
        let mut best = f32::NEG_INFINITY;
        for start in (skip..=mono.len() - size).step_by((size / 2).max(1)) {
            best = best.max(goertzel(&mono[start..start + size], rate));
        }
        if !best.is_finite() {
            return Err("No se pudo medir el tono".into());
        }
        Ok(best)
    }
}

fn goertzel(samples: &[f32], rate: u32) -> f32 {
    let omega = std::f64::consts::TAU * f64::from(TONE_HZ) / f64::from(rate);
    let coefficient = 2.0 * omega.cos();
    let (mut s1, mut s2) = (0.0_f64, 0.0_f64);
    for &sample in samples {
        let s0 = f64::from(sample) + coefficient * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    let real = s1 - s2 * omega.cos();
    let imaginary = s2 * omega.sin();
    let amplitude = 2.0 * real.hypot(imaginary) / samples.len() as f64;
    (amplitude.max(1e-9)).log10() as f32 * 20.0
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    F32,
    I16,
}

impl Kind {
    fn size(self) -> usize {
        match self {
            Self::F32 => 4,
            Self::I16 => 2,
        }
    }

    fn read(self, bytes: &[u8]) -> Result<f32, String> {
        match (self, bytes) {
            (Self::F32, &[a, b, c, d]) => Ok(f32::from_le_bytes([a, b, c, d])),
            (Self::I16, &[a, b]) => Ok(i16::from_le_bytes([a, b]) as f32 / 32768.),
            _ => Err("La muestra WASAPI no coincide con el formato de mezcla".into()),
        }
    }
}

fn decode_frames(
    bytes: &[u8],
    kind: Kind,
    channels: usize,
    mono: &mut Vec<f32>,
) -> Result<(), String> {
    let mut frames = bytes.chunks_exact(channels * kind.size());
    if !frames.remainder().is_empty() {
        return Err("El paquete WASAPI contiene una trama incompleta".into());
    }
    for frame in &mut frames {
        let mut sum = 0.0;
        for sample in frame.chunks_exact(kind.size()) {
            sum += kind.read(sample)?;
        }
        mono.push(sum / channels as f32);
    }
    Ok(())
}

unsafe fn parse_format(format: *const WAVEFORMATEX) -> Result<(u32, usize, Kind), String> {
    let format = format.as_ref().ok_or("Formato de mezcla vacío")?;
    let rate = format.nSamplesPerSec;
    let channels = format.nChannels as usize;
    if rate == 0 || channels == 0 {
        return Err("Formato de mezcla no válido".into());
    }
    let tag = format.wFormatTag as u32;
    let kind = if tag == WAVE_FORMAT_IEEE_FLOAT {
        Kind::F32
    } else if tag == WAVE_FORMAT_EXTENSIBLE && format.cbSize >= 22 {
        // WAVEFORMATEXTENSIBLE: SubFormat vive en el byte 24 y la estructura va empaquetada.
        let bytes = format as *const WAVEFORMATEX as *const u8;
        let subformat = ptr::read_unaligned(bytes.add(24).cast::<GUID>());
        if subformat == FLOAT_GUID {
            Kind::F32
        } else if subformat == PCM_GUID {
            Kind::I16
        } else {
            return Err("Formato de mezcla no compatible".into());
        }
    } else if tag == WAVE_FORMAT_PCM && format.wBitsPerSample == 16 {
        Kind::I16
    } else {
        return Err("Formato de mezcla no compatible".into());
    };
    if usize::from(format.wBitsPerSample) != kind.size() * 8
        || usize::from(format.nBlockAlign) != channels * kind.size()
    {
        return Err("El tamaño de muestra WASAPI no coincide con el formato".into());
    }
    Ok((rate, channels, kind))
}

#[cfg(test)]
#[test]
fn decodes_a_complete_frame_and_refuses_truncated_packets() {
    let mut mono = Vec::new();
    assert!(decode_frames(&[0, 0, 0], Kind::I16, 2, &mut mono).is_err());
    assert!(mono.is_empty());
    decode_frames(&[0, 64, 0, 0], Kind::I16, 2, &mut mono).unwrap();
    assert_eq!(mono, [0.25]);
}
