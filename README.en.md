# VESPER

**[Watch on YouTube](https://youtu.be/LLG2__LdU-0)** · **[Download for Windows](https://github.com/Yasei-no-otoko/vesper-dxr/releases/download/vesper-1.0-4k60-hdr/VESPER-Windows-x64.zip)** · [4K HDR film](https://github.com/Yasei-no-otoko/vesper-dxr/releases/download/vesper-1.0-4k60-hdr/VESPER-4K60-HDR.mp4) · [日本語](README.md)

VESPER is a 56-second real-time graphics demo built in Rust and Direct3D 12. The camera descends through an iron arcade to the surface of the sea. At 32 seconds, an eclipse turns the light over the observatory from gold to blue.

![Sunset over the reflecting pool and the observatory's armillary sphere](https://github.com/Yasei-no-otoko/vesper-dxr/releases/download/vesper-1.0-4k60-hdr/VESPER.png)

The program generates the architecture, orbits, waves, sky, camera moves and stereo score. The coastal architecture and water-level reflections draw inspiration from [this short film](https://x.com/ChatGPT/status/2131516978896703535). All imagery, models and audio in VESPER are original. OpenAI Codex assisted with development.

## Run the demo

Extract the [Windows x64 ZIP](https://github.com/Yasei-no-otoko/vesper-dxr/releases/latest) and launch **VESPER.exe**. Keep the `D3D12` folder next to the executable. The demo works offline and includes the runtime and compiled shaders.

The first launch prepares the GPU pipelines, builds the ray-tracing acceleration structures and synthesizes the soundtrack. Playback starts full screen on the primary display and ends automatically after 56 seconds. Press **Esc** to exit early.

**Light and sound advisory** — The eclipse sequence includes a bright flash and a strong bass hit at about 32 seconds. Start with a low volume or use `--mute`.

### Requirements

- Windows x64 with a Direct3D 12 feature level 12_2 GPU.
- DXR 1.1, Shader Model 6.8, native 16-bit shader arithmetic and Enhanced Barriers.
- Tested on Windows 11 Pro 26H2 with a Radeon RX 6900 XT. Use `--probe` to check your adapter. The renderer requires hardware ray tracing.

### Playback and capture

Run these commands from the extracted folder in PowerShell.

| Command | What it does |
|---|---|
| `.\VESPER.exe --display 2` | Play on the Windows display named DISPLAY2. |
| `.\VESPER.exe --windowed` | Open a 1920 × 1080 window. |
| `.\VESPER.exe --width 2560 --height 1440 --mute` | Render at 1440p with audio disabled. |
| `.\VESPER.exe --sdr` | Force 8-bit SDR output. |
| `.\VESPER.exe --hdr` | Request an FP16 scRGB swap chain. |
| `.\VESPER.exe --probe` | Print the GPU name and Direct3D 12 capabilities. |
| `.\VESPER.exe --still eclipse.png --time 36` | Save a 4K SDR PNG at 36 seconds. |
| `.\VESPER.exe --bench 600 --hdr` | Measure 600 evenly spaced frames without presenting them. |
| `.\VESPER.exe --validate-display` | Read back the display buffer at eight points in the sequence. |
| `.\VESPER.exe --rehearse` | Run the full timeline in a hidden window, capped at 60 fps, with silent samples sent through WinMM. |

Full-screen rendering follows the monitor's physical resolution. The renderer rounds the width to a multiple of 64 for row alignment. Explicit widths must be multiples of 64 from 64 to 7680. Heights can range from 36 to 4320. If you specify only a width, the renderer uses a 16:9 aspect ratio.

## HDR output

Enable **Use HDR** in Windows Settings → System → Display for the selected monitor before launching. VESPER checks `IDXGIOutput6::GetDesc1` and DXGI color-space support at startup. On an active HDR display it presents linear scRGB through a flip-model `R16G16B16A16_FLOAT` swap chain. On an SDR display it applies a separate tone curve. The application leaves Windows display settings unchanged. Forcing `--hdr` on an SDR desktop can result in clipped highlights.

Following [Microsoft's HDR guidance](https://learn.microsoft.com/en-us/windows/win32/direct3darticles/high-dynamic-range), scRGB 1.0 represents 80 cd/m². Diffuse white reaches up to 160 cd/m². The highlight curve uses the reported display peak, capped at 2000 cd/m², and assumes 800 cd/m² if the reported value is unavailable or below 250. The headless HDR benchmark and YouTube master target 1000 cd/m². PNGs and the `--export` preview use SDR.

## How it works

- **Device and shaders.** Rust calls Direct3D 12 and DXGI through the Windows bindings. The build pins [Agility SDK 1.621.0](https://devblogs.microsoft.com/directx/directx12agility/) and DXC 1.10.2611.19. It embeds Shader Model 6.8 DXIL in the executable. [ID3D12Device16::CheckFeatureSupport1](https://microsoft.github.io/DirectX-Specs/d3d/D3D12CheckFeatureSupportWithSDKVersion.html) queries feature support for SDK version 621.
- **Geometry and rays.** The arcade, armillary sphere and basalt headlands form a 268,506-triangle scene. At startup the renderer builds bottom-level and top-level acceleration structures. DXR 1.1 inline ray queries handle primary visibility, occlusion, reflections and shadows in the scattering pass. Moving planets, orbital bands and the sea surface use analytic intersections.
- **Frame pipeline.** Five compute passes handle scene radiance, low-resolution volumetric light, temporal reprojection, bloom and final output. Camera cuts reset the history. Enhanced Barriers synchronize the passes. Bloom uses native 16-bit arithmetic. The Shader Model 6.8 wave-size range allows 32 or 64 lanes and prefers 32.
- **Water and materials.** Ten dispersive wave components shape the sea surface. The eclipse sends a circular wave across it. Secondary rays trace reflections. The sky, foam, wet stone, bronze patina and solar corona use procedural shading.
- **Audio.** Rust synthesizes the score as 44.1 kHz, 16-bit stereo PCM. WinMM handles playback. If the audio device is unavailable, the demo continues silently.

## Performance on Radeon RX 6900 XT

| Test | Frames | Throughput | Mean GPU time | GPU p95 |
|---|---:|---:|---:|---:|
| 4K HDR, 56-second hidden rehearsal, capped at 60 fps | 3,323 | 59.33 fps | 8.51 ms | 10.42 ms |
| 4K HDR, headless | 600 | 102.20 fps | 9.34 ms | 11.24 ms |
| 1080p SDR, headless | 600 | 351.21 fps | 2.56 ms | 3.00 ms |

The benchmark renders four warm-up frames, then samples the full timeline. GPU timestamps cover the five compute passes. Headless throughput includes synchronization and excludes presentation, vertical sync, audio and file output. Normal playback uses `Present(1)`. The [validation report in Japanese](VALIDATION.md) lists the hardware, measurements and verification limits.

## Build from source

Install Rust for the x64 MSVC target, Visual Studio C++ Build Tools, a Windows SDK and PowerShell. Run these commands from the repository root.

```powershell
.\tools\setup.ps1
cargo test --locked --release
cargo run --locked --release -- --windowed
.\tools\package.ps1
```

Setup downloads the pinned SDK and DXC packages from NuGet into `work` and verifies their SHA-256 digests. The build copies the runtime alongside the executable. For `--debug`, copy the matching `d3d12SDKLayers.dll` into `target/release/D3D12`.

## Render the 4K HDR master

Use FFmpeg with 10-bit libx265 and AAC support. The raw intermediate needs about 83.6 GB of disk space. The verification script requires Python, PyAV and NumPy.

```powershell
.\target\release\vesper.exe --youtube work/master --fps 60
.\tools\youtube.ps1 -FFmpeg ffmpeg
python tools/verify_master.py outputs/VESPER-4K60-HDR.mp4
```

The GPU renders 3,360 frames at native 3840 × 2160. The final pass converts 1000-nit linear scRGB to BT.2020 primaries, applies the ST 2084 PQ transfer function and averages chroma over 2 × 2 blocks. The resulting frames use limited-range 10-bit Y′CbCr 4:2:0.

`tools/light_levels.rs` reconstructs each block's chroma and applies the inverse PQ curve to each pixel's largest RGB component. It clamps quantization overshoot to the mastering peak, then rounds up the largest pixel value and the largest frame average to obtain MaxCLL and MaxFALL. For the released master, MaxCLL is 1000 cd/m² and MaxFALL is 101 cd/m².

FFmpeg encodes HEVC Main 10 with a target video bitrate of 78 Mbps and muxes 48 kHz stereo AAC into MP4. The file carries PQ, BT.2020, mastering-display and content-light metadata. See [YouTube's HDR guidance](https://support.google.com/youtube/answer/7126552?hl=en) and [recommended upload settings](https://support.google.com/youtube/answer/1722171?hl=en). The verifier decodes every video frame and the full audio track.

## Make a smaller SDR preview

The following 1080p60 export requires Python, PyAV and about 28 GB of temporary storage.

```powershell
.\target\release\vesper.exe --export work/render --width 1920 --height 1080 --fps 60
python tools/preview.py work/render outputs/VESPER.mp4 --width 1920 --height 1080 --fps 60
```

The exporter uses fixed timestamps and writes `frames.rgba` and `score.wav`. Live playback generates the scene and music at runtime.

## Notices

See [NOTICE.txt](NOTICE.txt) for third-party notices. The Windows package includes Microsoft's terms for the runtime in `D3D12/LICENSE.txt`.
