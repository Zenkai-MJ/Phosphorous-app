use std::fs;
use std::process::Command;

use serde::{Deserialize, Serialize};

use super::devices::list_devices;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VirtualMicState {
    pub driver_installed: bool,
    pub branded_as_phosphorous: bool,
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

    // Find virtual capture endpoint (the recording device Discord / Valorant sees)
    let capture = devs
        .inputs
        .iter()
        .find(|d| d.is_virtual && d.name.to_ascii_lowercase().contains("phosphorous"))
        .or_else(|| devs.inputs.iter().find(|d| d.is_virtual));

    let driver_installed = render.is_some() && capture.is_some();
    let branded_as_phosphorous = capture
        .map(|d| d.name.to_ascii_lowercase().contains("phosphorous"))
        .unwrap_or(false);

    VirtualMicState {
        driver_installed,
        branded_as_phosphorous,
        routing_enabled: routing_enabled && render.is_some(),
        render_device_id: render.map(|d| d.id.clone()),
        render_device_name: render.map(|d| d.name.clone()),
        capture_device_name: capture.map(|d| d.name.clone()),
    }
}

/// Downloads the official Microsoft WHQL-signed VB-Audio Virtual Cable driver pack
/// (100% compatible with Windows Secure Boot and Riot Vanguard / Valorant) and
/// launches VBCABLE_Setup_x64.exe with standard Windows UAC elevation.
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

        Ok("Downloading official WHQL-signed Virtual Audio driver and launching setup (approve UAC prompt, click Install Driver, then click Refresh Hardware).".into())
    }
}

/// Renames the installed VB-Audio Virtual Cable endpoints in Windows Core Audio
/// so Discord, Valorant, OBS, and Windows display "Phosphorous Virtual Mic".
pub fn brand_virtual_mic_as_phosphorous() -> Result<String, String> {
    #[cfg(not(target_os = "windows"))]
    {
        return Err("Endpoint branding is currently supported on Windows.".into());
    }

    #[cfg(target_os = "windows")]
    {
        let temp_dir = std::env::temp_dir().join("PhosphorousVBCable");
        fs::create_dir_all(&temp_dir)
            .map_err(|e| format!("Failed to create temp directory: {e}"))?;

        let script_path = temp_dir.join("brand_phosphorous_mic.ps1");
        let ps_script = r#"
$ErrorActionPreference = 'Stop'

function Rename-Endpoints($regRoot, $matchSubstrings, $newFriendlyName, $newDeviceDesc) {
    if (-not (Test-Path $regRoot)) { return 0 }
    $count = 0
    foreach ($ep in Get-ChildItem -Path $regRoot) {
        $propsPath = Join-Path $ep.PSPath 'Properties'
        if (-not (Test-Path $propsPath)) { continue }
        $props = Get-ItemProperty -Path $propsPath -ErrorAction SilentlyContinue
        $friendly = $props.'{a45c254e-df1c-4efd-8020-67d146a850e0},2'
        $desc = $props.'{b3f8fa53-0004-438e-9003-51a46e139bfc},6'
        $combined = "$friendly $desc".ToLower()
        $matched = $false
        foreach ($sub in $matchSubstrings) {
            if ($combined.Contains($sub)) { $matched = $true; break }
        }
        if ($matched) {
            Set-ItemProperty -Path $propsPath -Name '{a45c254e-df1c-4efd-8020-67d146a850e0},2' -Value $newFriendlyName
            Set-ItemProperty -Path $propsPath -Name '{b3f8fa53-0004-438e-9003-51a46e139bfc},6' -Value $newDeviceDesc
            $count++
        }
    }
    return $count
}

$captureRoot = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Capture'
$renderRoot  = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render'

$c1 = Rename-Endpoints $captureRoot @('vb-audio', 'cable output', 'phosphorous virtual mic') 'Phosphorous Virtual Mic' 'Phosphorous Audio'
$c2 = Rename-Endpoints $renderRoot  @('vb-audio', 'cable input',  'phosphorous audio bus')  'Phosphorous Audio Bus'   'Phosphorous Audio'

if (($c1 + $c2) -gt 0) {
    Restart-Service -Name 'Audiosrv' -Force -ErrorAction SilentlyContinue
}
"#;

        fs::write(&script_path, ps_script)
            .map_err(|e| format!("Failed to write branding script: {e}"))?;

        let arg_str = format!(
            "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File \"{}\"",
            script_path.display()
        );

        Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &format!(
                    "Start-Process powershell.exe -Verb RunAs -Wait -ArgumentList '{}'",
                    arg_str.replace('\'', "''")
                ),
            ])
            .spawn()
            .map_err(|e| format!("Failed to request administrator rename: {e}"))?;

        Ok("Approve the UAC prompt to brand the endpoint as 'Phosphorous Virtual Mic', then click Refresh.".into())
    }
}
