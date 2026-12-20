use cpal::traits::{DeviceTrait, HostTrait};
use cpal::{Device, Host};
use std::collections::HashMap;

use super::{AudioDeviceInfo, AudioDeviceList, AudioError};

pub fn default_host() -> Host {
    cpal::default_host()
}

pub fn list_devices() -> AudioDeviceList {
    let host = default_host();
    let host_name = format!("{:?}", host.id());

    let default_input_name = host
        .default_input_device()
        .and_then(|d| d.name().ok());
    let default_output_name = host
        .default_output_device()
        .and_then(|d| d.name().ok());

    let inputs = collect_devices(
        host.input_devices().ok(),
        "input",
        default_input_name.as_deref(),
        true,
    );
    let outputs = collect_devices(
        host.output_devices().ok(),
        "output",
        default_output_name.as_deref(),
        false,
    );

    AudioDeviceList {
        host_name,
        inputs,
        outputs,
    }
}

fn is_virtual_device_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("vb-audio")
        || lower.contains("cable input")
        || lower.contains("cable output")
        || lower.contains("voicemeeter")
        || lower.contains("virtual audio")
        || lower.contains("virtual mic")
        || lower.contains("blackhole")
        || lower.contains("phosphorous")
}

fn collect_devices<I>(
    iter: Option<I>,
    kind: &str,
    default_name: Option<&str>,
    is_input: bool,
) -> Vec<AudioDeviceInfo>
where
    I: Iterator<Item = Device>,
{
    let mut results = Vec::new();
    let mut seen_names: HashMap<String, usize> = HashMap::new();

    let Some(devices) = iter else {
        return results;
    };

    for device in devices {
        let Ok(raw_name) = device.name() else {
            continue;
        };

        let (sample_rate, channels) = if is_input {
            match device.default_input_config() {
                Ok(cfg) => (cfg.sample_rate().0, cfg.channels()),
                Err(_) => continue,
            }
        } else {
            match device.default_output_config() {
                Ok(cfg) => (cfg.sample_rate().0, cfg.channels()),
                Err(_) => continue,
            }
        };

        let count = seen_names.entry(raw_name.clone()).or_insert(0);
        *count += 1;

        let id = if *count == 1 {
            format!("{kind}:{raw_name}")
        } else {
            format!("{kind}:{raw_name}#{count}")
        };

        let is_default = default_name
            .map(|def| def == raw_name && *count == 1)
            .unwrap_or(false);

        results.push(AudioDeviceInfo {
            id,
            is_virtual: is_virtual_device_name(&raw_name),
            name: raw_name,
            kind: kind.to_string(),
            is_default,
            sample_rate,
            channels,
        });
    }

    // Put default device first for clean UX
    results.sort_by(|a, b| b.is_default.cmp(&a.is_default).then(a.name.cmp(&b.name)));
    results
}

pub fn resolve_input_device(device_id: Option<&str>) -> Result<(Device, AudioDeviceInfo), AudioError> {
    let host = default_host();
    let list = list_devices();

    if let Some(target_id) = device_id {
        if let Some(info) = list.inputs.iter().find(|d| d.id == target_id) {
            if let Ok(devices) = host.input_devices() {
                let mut seen: HashMap<String, usize> = HashMap::new();
                for dev in devices {
                    if let Ok(name) = dev.name() {
                        if dev.default_input_config().is_err() {
                            continue;
                        }
                        let c = seen.entry(name.clone()).or_insert(0);
                        *c += 1;
                        let id = if *c == 1 {
                            format!("input:{name}")
                        } else {
                            format!("input:{name}#{c}")
                        };
                        if id == target_id {
                            return Ok((dev, info.clone()));
                        }
                    }
                }
            }
        }
    }

    let dev = host.default_input_device().ok_or(AudioError::NoInputDevice)?;
    let name = dev.name().unwrap_or_else(|_| "Default Microphone".to_string());
    let cfg = dev
        .default_input_config()
        .map_err(|e| AudioError::StreamError(e.to_string()))?;

    let info = list
        .inputs
        .into_iter()
        .find(|d| d.is_default)
        .unwrap_or(AudioDeviceInfo {
            id: format!("input:{name}"),
            is_virtual: is_virtual_device_name(&name),
            name,
            kind: "input".to_string(),
            is_default: true,
            sample_rate: cfg.sample_rate().0,
            channels: cfg.channels(),
        });

    Ok((dev, info))
}

pub fn resolve_output_device(device_id: Option<&str>) -> Result<(Device, AudioDeviceInfo), AudioError> {
    let host = default_host();
    let list = list_devices();

    if let Some(target_id) = device_id {
        if let Some(info) = list.outputs.iter().find(|d| d.id == target_id) {
            if let Ok(devices) = host.output_devices() {
                let mut seen: HashMap<String, usize> = HashMap::new();
                for dev in devices {
                    if let Ok(name) = dev.name() {
                        if dev.default_output_config().is_err() {
                            continue;
                        }
                        let c = seen.entry(name.clone()).or_insert(0);
                        *c += 1;
                        let id = if *c == 1 {
                            format!("output:{name}")
                        } else {
                            format!("output:{name}#{c}")
                        };
                        if id == target_id {
                            return Ok((dev, info.clone()));
                        }
                    }
                }
            }
        }
    }

    let dev = host.default_output_device().ok_or(AudioError::NoOutputDevice)?;
    let name = dev.name().unwrap_or_else(|_| "Default Output".to_string());
    let cfg = dev
        .default_output_config()
        .map_err(|e| AudioError::StreamError(e.to_string()))?;

    let info = list
        .outputs
        .into_iter()
        .find(|d| d.is_default)
        .unwrap_or(AudioDeviceInfo {
            id: format!("output:{name}"),
            is_virtual: is_virtual_device_name(&name),
            name,
            kind: "output".to_string(),
            is_default: true,
            sample_rate: cfg.sample_rate().0,
            channels: cfg.channels(),
        });

    Ok((dev, info))
}

// A missing cable must never redirect a live voice stream to the default speakers.
pub fn resolve_virtual_output(id: Option<&str>) -> Result<(Device, AudioDeviceInfo), AudioError> {
    let requested = id.ok_or_else(|| AudioError::DeviceNotFound("Select a virtual cable".into()))?;
    let (device, info) = resolve_output_device(Some(requested))?;
    if !info.is_virtual || info.id != requested {
        return Err(AudioError::DeviceNotFound(format!("Virtual cable unavailable: {requested}")));
    }
    Ok((device, info))
}
