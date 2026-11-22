//! cpal input source and device listing (Phase 00 finding F10).
//!
//! Opens 16 kHz mono i16 directly (PipeWire through the ALSA plugin accepts
//! it on Omarchy) with a fixed 528-frame buffer, falling back to the device
//! default buffer. No resampler in v1.0: a device without 16 kHz mono i16 is
//! `E_UNSUPPORTED_DEVICE`.

use std::any::Any;
use std::sync::mpsc::{Sender, SyncSender};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, ErrorKind, SampleFormat, StreamConfig};
use serde::Serialize;

use super::recorder::{AudioError, BLOCK, InputSource};
use super::wav::SAMPLE_RATE;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InputDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

/// ALSA plugin/raw device names that only add noise to the list.
const NOISE: &[&str] = &[
    "null",
    "sysdefault",
    "front",
    "rear",
    "center_lfe",
    "side",
    "surround",
    "hw",
    "plughw",
    "dmix",
    "dsnoop",
    "iec958",
    "spdif",
    "hdmi",
    "usbstream",
    "lavrate",
    "samplerate",
    "speexrate",
    "jack",
    "oss",
    "upmix",
    "vdownmix",
];

/// Keep only devices a user would pick (`alsa:default`, `alsa:pipewire`, …).
pub fn is_useful(id: &str) -> bool {
    let name = id.split_once(':').map(|(_, n)| n).unwrap_or(id);
    let base = name.split([':', ',']).next().unwrap_or(name);
    !NOISE.contains(&base)
}

/// Sort: default first, then PipeWire, then the rest by name.
pub fn rank(devices: &mut [InputDevice]) {
    devices.sort_by_key(|d| {
        (
            !d.is_default,
            !d.id.contains("pipewire"),
            d.name.to_lowercase(),
        )
    });
}

fn map_err(kind: ErrorKind) -> AudioError {
    match kind {
        ErrorKind::DeviceNotAvailable | ErrorKind::HostUnavailable => AudioError::NoDevice,
        _ => AudioError::MicBusy,
    }
}

/// Input devices, filtered and ranked.
pub fn list() -> Result<Vec<InputDevice>, AudioError> {
    let host = cpal::default_host();
    let default_id = host
        .default_input_device()
        .and_then(|d| d.id().ok())
        .map(|i| i.to_string());
    let devices = host.input_devices().map_err(|e| map_err(e.kind()))?;
    let mut out: Vec<InputDevice> = devices
        .filter_map(|d| {
            let id = d.id().ok()?.to_string();
            let name = d
                .description()
                .map(|x| x.to_string())
                .unwrap_or_else(|_| id.clone());
            Some(InputDevice {
                is_default: Some(&id) == default_id.as_ref(),
                id,
                name,
            })
        })
        .filter(|d| d.is_default || is_useful(&d.id))
        .collect();
    rank(&mut out);
    Ok(out)
}

/// The real microphone through cpal.
pub struct CpalSource;

impl InputSource for CpalSource {
    fn open(
        &self,
        device: &str,
        data: SyncSender<Vec<i16>>,
        errors: Sender<()>,
    ) -> Result<Box<dyn Any>, AudioError> {
        let host = cpal::default_host();
        let dev = if device == "default" {
            host.default_input_device()
        } else {
            host.input_devices()
                .map_err(|e| map_err(e.kind()))?
                .find(|d| d.id().is_ok_and(|i| i.to_string() == device))
        }
        .ok_or(AudioError::NoDevice)?;

        let supported = dev
            .supported_input_configs()
            .map_err(|e| map_err(e.kind()))?
            .any(|c| {
                c.channels() == 1
                    && c.sample_format() == SampleFormat::I16
                    && c.min_sample_rate() <= SAMPLE_RATE
                    && SAMPLE_RATE <= c.max_sample_rate()
            });
        if !supported {
            return Err(AudioError::UnsupportedDevice);
        }

        let build = |buffer_size: BufferSize| {
            let (data, errors) = (data.clone(), errors.clone());
            dev.build_input_stream(
                StreamConfig {
                    channels: 1,
                    sample_rate: SAMPLE_RATE,
                    buffer_size,
                },
                move |d: &[i16], _: &cpal::InputCallbackInfo| {
                    // Copy only; the worker thread does everything else.
                    let _ = data.try_send(d.to_vec());
                },
                move |_e| {
                    let _ = errors.send(());
                },
                None,
            )
        };
        let stream = build(BufferSize::Fixed(BLOCK as u32))
            .or_else(|_| build(BufferSize::Default))
            .map_err(|e| map_err(e.kind()))?;
        stream.play().map_err(|e| map_err(e.kind()))?;
        Ok(Box::new(stream))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_alsa_noise() {
        for id in ["alsa:default", "alsa:pipewire", "alsa:pulse"] {
            assert!(is_useful(id), "{id}");
        }
        for id in [
            "alsa:null",
            "alsa:hw:CARD=PCH,DEV=0",
            "alsa:plughw:CARD=Device,DEV=0",
            "alsa:sysdefault:CARD=PCH",
            "alsa:front:CARD=PCH,DEV=0",
            "alsa:dsnoop:CARD=PCH,DEV=0",
        ] {
            assert!(!is_useful(id), "{id}");
        }
    }

    #[test]
    fn ranks_default_then_pipewire() {
        let d = |id: &str, def: bool| InputDevice {
            id: id.into(),
            name: id.into(),
            is_default: def,
        };
        let mut v = vec![
            d("alsa:pulse", false),
            d("alsa:pipewire", false),
            d("alsa:default", true),
        ];
        rank(&mut v);
        let ids: Vec<_> = v.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, ["alsa:default", "alsa:pipewire", "alsa:pulse"]);
    }

    #[test]
    fn error_kinds_map_to_contract_codes() {
        assert_eq!(map_err(ErrorKind::DeviceNotAvailable), AudioError::NoDevice);
        assert_eq!(map_err(ErrorKind::HostUnavailable), AudioError::NoDevice);
        assert_eq!(map_err(ErrorKind::DeviceBusy), AudioError::MicBusy);
        assert_eq!(map_err(ErrorKind::PermissionDenied), AudioError::MicBusy);
    }

    /// Real hardware: run with `cargo test -- --ignored real_microphone`.
    #[test]
    #[ignore]
    fn real_microphone_records() {
        use crate::audio::recorder::{RecorderEvent, start};
        let devs = list().unwrap();
        assert!(!devs.is_empty(), "no input devices");
        eprintln!("devices: {devs:?}");
        let t = tempfile::tempdir().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let s = start(Box::new(CpalSource), "default", t.path(), 60, tx).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1000));
        let r = s.stop().unwrap();
        let frames = rx
            .try_iter()
            .filter(|e| matches!(e, RecorderEvent::Frame(_)))
            .count();
        eprintln!("frames {frames}, duration {} ms", r.duration_ms);
        assert!(frames >= 25, "only {frames} frames");
    }
}
