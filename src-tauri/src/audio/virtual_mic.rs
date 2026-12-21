use std::fs;
use std::process::Command;

use serde::{Deserialize, Serialize};

use super::devices::list_devices;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VirtualMicState {
    pub driver_installed: bool,
    pub can_rename: bool,
    pub routing_enabled: bool,
    pub render_device_id: Option<String>,
    pub render_device_name: Option<String>,
    pub capture_device_name: Option<String>,
}

pub fn detect_virtual_mic(
    routing_enabled: bool,
    preferred_render_id: Option<&str>,
) -> VirtualMicState {
    let devs = list_devices();

    // Only match genuine virtual audio cable render endpoints (never physical speakers/headphones)
    let render = preferred_render_id
        .and_then(|id| devs.outputs.iter().find(|d| d.id == id && d.is_virtual))
        .or_else(|| {
            devs.outputs.iter().find(|d| {
                d.is_virtual && d.name.to_ascii_lowercase().contains("phosphorous")
            })
        })
        // Standard VB-CABLE also exposes an alternative 16-channel render
        // endpoint. Prefer the normal stereo endpoint on a fresh profile.
        .or_else(|| devs.outputs.iter().find(|d| {
            d.is_virtual && d.name.to_ascii_lowercase().starts_with("cable input (")
        }))
        .or_else(|| devs.outputs.iter().find(|d| d.is_virtual));

    // Both standard VB-CABLE render formats feed the same recording endpoint.
    let standard = render.is_some_and(|d| d.name.ends_with(CABLE_SUFFIX));
    let capture = if standard {
        devs.inputs.iter().find(|d| d.name.ends_with(CABLE_SUFFIX))
    } else {
        devs.inputs.iter().find(|d| d.is_virtual && !d.name.ends_with(CABLE_SUFFIX))
    };

    let driver_installed = render.is_some() && capture.is_some();
    VirtualMicState {
        driver_installed,
        can_rename: cfg!(windows) && standard && driver_installed,
        routing_enabled: routing_enabled && render.is_some(),
        render_device_id: render.map(|d| d.id.clone()),
        render_device_name: render.map(|d| d.name.clone()),
        capture_device_name: capture.map(|d| d.name.clone()),
    }
}

/// Launch the VB-CABLE installer on Windows.
pub fn install_virtual_mic_driver() -> Result<String, String> {
    #[cfg(not(target_os = "windows"))]
    {
        return Err("Automatic virtual mic driver setup is currently supported on Windows.".into());
    }

    #[cfg(target_os = "windows")]
    {
        let temp_dir = std::env::temp_dir().join("PhosphorousVBCable");
        fs::create_dir_all(&temp_dir)
            .map_err(|e| format!("Failed to create temp directory: {e}"))?;

        let script_path = temp_dir.join("install_vbcable.ps1");
        let ps_script = r#"
$ErrorActionPreference = 'Stop'
$workDir = Join-Path $env:TEMP 'PhosphorousVBCable'
New-Item -ItemType Directory -Force -Path $workDir | Out-Null
$zipPath = Join-Path $workDir 'vbcable.zip'
$extractDir = Join-Path $workDir 'extracted'

# Dynamically discover the latest official VB-Cable zip URL from vb-audio.com/Cable/
$zipUrl = 'https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack46.zip'
try {
    $page = Invoke-WebRequest -Uri 'https://vb-audio.com/Cable/' -UseBasicParsing -TimeoutSec 12
    $m = [regex]::Match($page.Content, 'https://download\.vb-audio\.com/Download_CABLE/VBCABLE_Driver_Pack\d+\.zip')
    if ($m.Success) {
        $zipUrl = $m.Value
    }
} catch {}

try {
    Invoke-WebRequest -Uri $zipUrl -OutFile $zipPath -UseBasicParsing -TimeoutSec 45
    if (Test-Path $extractDir) { Remove-Item -Recurse -Force $extractDir }
    Expand-Archive -Path $zipPath -DestinationPath $extractDir -Force
    $setup = Get-ChildItem -Path $extractDir -Filter 'VBCABLE_Setup_x64.exe' -Recurse | Select-Object -First 1
    if ($null -eq $setup) {
        throw 'VBCABLE_Setup_x64.exe not found in archive'
    }
    Start-Process -FilePath $setup.FullName -Verb RunAs
} catch {
    Start-Process 'https://vb-audio.com/Cable/'
    exit 1
}
"#;

        fs::write(&script_path, ps_script)
            .map_err(|e| format!("Failed to prepare installer script: {e}"))?;

        Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-WindowStyle",
                "Hidden",
                "-File",
                &script_path.to_string_lossy(),
            ])
            .spawn()
            .map_err(|e| format!("Failed to launch installer: {e}"))?;

        Ok("Approve the Windows prompt, install the driver, then refresh devices.".into())
    }
}

const CABLE_SUFFIX: &str = " (VB-Audio Virtual Cable)";

fn validate_name(name: &str) -> Result<&str, String> {
    if name.chars().any(char::is_control) || name.trim().is_empty() || name.trim().encode_utf16().count() > 48 {
        return Err("Enter a name of 1 to 48 characters on one line.".into());
    }
    Ok(name.trim())
}

pub fn rename_virtual_mic(current: String, name: String) -> Result<(), String> {
    let name = validate_name(&name)?;
    if !current.ends_with(CABLE_SUFFIX) {
        return Err("Select the standard VB-CABLE device first.".into());
    }
    #[cfg(windows)]
    {
        windows_name::with_capture(&current, |store| {
            use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_DeviceDesc;
            let value = windows_name::property(name)?;
            unsafe {
                store.SetValue(&PKEY_Device_DeviceDesc, &value)?;
                store.Commit()
            }
        }).map_err(|_| "Windows couldn’t rename this mic. Try renaming it in Windows Sound settings.".to_string())?;
        let expected = format!("{name}{CABLE_SUFFIX}");
        for _ in 0..10 {
            if list_devices().inputs.iter().any(|d| d.name == expected) {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        Err("Windows hasn’t confirmed the new name. Refresh devices to check.".into())
    }
    #[cfg(not(windows))]
    Err("Renaming is available on Windows.".into())
}

#[cfg(windows)]
mod windows_name {
    use windows::core::{Result, PROPVARIANT};
    use windows::Win32::{
        Devices::FunctionDiscovery::{PKEY_Device_FriendlyName, PKEY_DeviceInterface_FriendlyName},
        Media::Audio::{eCapture, IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE},
        System::{Com::{*, StructuredStorage::{PropVariantChangeType, PVCHF_DEFAULT}}, Variant::VT_LPWSTR},
        UI::Shell::PropertiesSystem::IPropertyStore,
    };

    pub fn property(name: &str) -> Result<PROPVARIANT> {
        let mut value = PROPVARIANT::default();
        unsafe { PropVariantChangeType(&mut value, &PROPVARIANT::from(name), PVCHF_DEFAULT, VT_LPWSTR)?; }
        Ok(value)
    }

    // Run on a dedicated thread so COM initialization and teardown are paired.
    // Only open the matching active recording endpoint for writing. Leave the
    // playback endpoint and driver name intact so device detection still works.
    pub fn with_capture(current: &str, apply: impl FnOnce(&IPropertyStore) -> Result<()>) -> Result<()> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let result = (|| {
                let manager: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let devices = manager.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
                let mut target = None;
                for i in 0..devices.GetCount()? {
                    let device = devices.Item(i)?;
                    let props = device.OpenPropertyStore(STGM_READ)?;
                    if props.GetValue(&PKEY_Device_FriendlyName)?.to_string() == current
                        && props.GetValue(&PKEY_DeviceInterface_FriendlyName)?.to_string() == "VB-Audio Virtual Cable"
                    {
                        if target.is_some() { return Err(windows::core::Error::from(windows::Win32::Foundation::E_FAIL)); }
                        target = Some(device);
                    }
                }
                let device = target.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?;
                apply(&device.OpenPropertyStore(STGM_READWRITE)?)
            })();
            CoUninitialize();
            result
        }
    }

    #[test]
    #[ignore = "Requires standard VB-CABLE. Opens the property store without changing it."]
    fn verify_rename_target_without_writing() {
        let state = super::detect_virtual_mic(false, None);
        assert!(state.can_rename);
        std::thread::spawn(move || with_capture(&state.capture_device_name.unwrap(), |_| {
            assert_eq!(property("Mika’s studio 🎙")?.to_string(), "Mika’s studio 🎙");
            Ok(())
        })).join().unwrap().unwrap();
    }
}

#[test]
fn mic_name_validation() {
    assert_eq!(validate_name("  My studio  ").unwrap(), "My studio");
    for name in [" ", "line\nbreak", "a\0b", &"x".repeat(49)] {
        assert!(validate_name(name).is_err());
    }
}
