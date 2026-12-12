mod accel;
mod arcade;
mod camera;
mod caps;
mod gpu;
mod mesh;
mod platform;
mod score;
use std::{
    env,
    fs::{self, File},
    io::{BufWriter, Write},
    path::Path,
    time::Instant,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const DURATION: u32 = 56;

fn write_wav(path: &Path, s: &[i16]) -> Result<()> {
    let mut f = BufWriter::new(File::create(path)?);
    let n = std::mem::size_of_val(s) as u32;
    f.write_all(b"RIFF")?;
    f.write_all(&(n + 36).to_le_bytes())?;
    f.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x02\0")?;
    f.write_all(&score::RATE.to_le_bytes())?;
    f.write_all(&(score::RATE * 4).to_le_bytes())?;
    f.write_all(b"\x04\0\x10\0data")?;
    f.write_all(&n.to_le_bytes())?;
    for v in s {
        f.write_all(&v.to_le_bytes())?;
    }
    f.flush()?;
    Ok(())
}

fn save(path: &Path, width: u32, height: u32, data: &[u8]) -> Result<()> {
    let mut enc = png::Encoder::new(BufWriter::new(File::create(path)?), width, height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header()?;
    writer.write_image_data(data)?;
    writer.finish()?;
    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let has = |x: &str| args.iter().any(|a| a == x);
    let val = |x: &str| args.windows(2).find(|p| p[0] == x).map(|p| p[1].as_str());
    if has("--help") {
        println!("VESPER   [--windowed] [--display 2] [--mute] [--hdr | --sdr] [--width 3840 --height 2160]\n         [--probe | --bench 300 | --still frame.png --time 37 | --gallery folder | --export folder --fps 30 | --youtube folder --fps 60 | --validate-display | --rehearse] [--debug]");
        return Ok(());
    }
    if has("--probe") {
        println!("{}", unsafe { caps::open()?.2 });
        return Ok(());
    }
    let windowed = has("--windowed");
    let mut w: u32 = val("--width")
        .unwrap_or(if windowed { "1920" } else { "3840" })
        .parse()?;
    let mut h: u32 = val("--height")
        .map(str::parse)
        .transpose()?
        .unwrap_or(w.saturating_mul(9) / 16);
    let fps: u32 = val("--fps")
        .unwrap_or(if has("--youtube") { "60" } else { "30" })
        .parse()?;
    if !(64..=7680).contains(&w)
        || !w.is_multiple_of(64)
        || !(36..=4320).contains(&h)
        || !(1..=120).contains(&fps)
    {
        return Err(
            "Width must be 64..7680 and a multiple of 64, height 36..4320, fps 1..120".into(),
        );
    }
    let capture = val("--still");
    let gallery = val("--gallery");
    let youtube = has("--youtube");
    let export = val("--youtube").or_else(|| val("--export"));
    let bench = val("--bench").map(str::parse::<u32>).transpose()?;
    if youtube
        && (w != 3840
            || h != 2160
            || capture.is_some()
            || gallery.is_some()
            || bench.is_some()
            || export.is_none())
    {
        return Err("--youtube requires a folder and 3840x2160 output".into());
    }
    let live = capture.is_none() && gallery.is_none() && export.is_none() && bench.is_none();
    let validate = has("--validate-display");
    let rehearsal = has("--rehearse");
    let sound = (live && !validate && !has("--mute") || export.is_some())
        .then(|| std::thread::spawn(score::render));
    let display: u32 = val("--display").unwrap_or("0").parse()?;
    let window = if live {
        Some(platform::Window::new(w, h, !windowed, display)?)
    } else {
        None
    };
    if let Some(v) = &window {
        if !windowed && val("--width").is_none() && val("--height").is_none() {
            let mut rect = windows::Win32::Foundation::RECT::default();
            unsafe { windows::Win32::UI::WindowsAndMessaging::GetClientRect(v.hwnd(), &mut rect)? };
            w = ((rect.right as u32 + 32) / 64 * 64).clamp(64, 7680);
            h = (rect.bottom as u32).clamp(36, 4320);
        }
    }
    let hdr = if youtube {
        Some(true)
    } else if has("--sdr") || (!live && bench.is_none()) {
        Some(false)
    } else if has("--hdr") {
        Some(true)
    } else {
        None
    };
    let mut gfx = unsafe {
        gpu::Renderer::new(w, h, window.as_ref().map(|v| v.hwnd()), hdr, has("--debug"))?
    };
    if validate {
        for t in [4., 12., 20., 28., 32.15, 36., 44., 52.] {
            for _ in 0..3 {
                unsafe {
                    gfx.draw(t, None)?;
                }
            }
            unsafe {
                gfx.check_output(t)?;
            }
        }
        println!("Display validation complete");
        return Ok(());
    }
    if youtube {
        gfx.enable_pq_export();
    }
    let mut rgba = vec![0; w as usize * h as usize * if youtube { 3 } else { 4 }];
    if capture.is_some() || gallery.is_some() {
        let samples = if let Some(dir) = gallery {
            fs::create_dir_all(dir)?;
            [4., 12., 20., 28., 32.15, 36., 44., 52.]
                .into_iter()
                .map(|t| (t, Path::new(dir).join(format!("shot-{t}.png"))))
                .collect::<Vec<_>>()
        } else {
            vec![(
                val("--time").unwrap_or("36").parse()?,
                Path::new(capture.unwrap()).to_owned(),
            )]
        };
        for (time, path) in samples {
            for _ in 0..10 {
                unsafe {
                    gfx.draw(time, None)?;
                }
            }
            let ms = unsafe { gfx.draw(time, Some(&mut rgba))? };
            save(&path, w, h, &rgba)?;
            println!("{} | {ms:.2} GPU ms", path.display());
        }
        return Ok(());
    }
    let audio = sound.map(|s| s.join().expect("Audio synthesis failed"));
    let mut frames = if let Some(dir) = export {
        fs::create_dir_all(dir)?;
        let dir = Path::new(dir);
        write_wav(&dir.join("score.wav"), audio.as_ref().unwrap())?;
        Some(BufWriter::new(File::create(dir.join(if youtube {
            "frames.yuv"
        } else {
            "frames.rgba"
        }))?))
    } else {
        None
    };
    for _ in 0..4 {
        unsafe {
            gfx.draw(0., None)?;
        }
    }
    if let Some(v) = &window {
        if !rehearsal {
            v.show();
        }
    }
    let _music = if live {
        audio.and_then(|mut a| {
            // Exercise the real WinMM playback and cleanup path silently during QA.
            if rehearsal {
                a.fill(0);
            }
            platform::play(a)
                .inspect(|_| println!("WinMM 44100 Hz stereo playback started"))
                .map_err(|e| eprintln!("Audio unavailable: {e}"))
                .ok()
        })
    } else {
        None
    };
    let n = bench.unwrap_or(fps * DURATION).max(1);
    let mut times = Vec::new();
    let start = Instant::now();
    loop {
        let i = times.len() as u32;
        let t = if let Some(v) = &window {
            if !v.pump() {
                break;
            }
            let t = start.elapsed().as_secs_f32();
            if t >= DURATION as f32 {
                break;
            }
            t
        } else {
            if i >= n {
                break;
            }
            i as f32 * DURATION as f32 / n as f32
        };
        let ms = unsafe { gfx.draw(t, frames.as_ref().map(|_| &mut rgba[..]))? };
        if let Some(f) = &mut frames {
            f.write_all(&rgba)?;
            if (i + 1).is_multiple_of(fps * 8) {
                println!("Exported {} / {n} frames", i + 1);
            }
        }
        times.push(ms);
        if live && rehearsal {
            let deadline = std::time::Duration::from_secs_f64((i + 1) as f64 / 60.);
            std::thread::sleep(deadline.saturating_sub(start.elapsed()));
        }
    }
    if let Some(f) = &mut frames {
        f.flush()?;
    }
    let elapsed = start.elapsed().as_secs_f64();
    if !times.is_empty() {
        times.sort_by(f64::total_cmp);
        let n = times.len();
        let avg = times.iter().sum::<f64>() / n as f64;
        println!("{n} frames | {elapsed:.3} s | {:.2} wall fps | GPU mean {avg:.2} ms, P50 {:.2}, P95 {:.2}, max {:.2}",n as f64/elapsed,times[n/2],times[n*95/100],times[n-1]);
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("VESPER: {e}");
        std::process::exit(1)
    }
}

#[no_mangle]
pub static D3D12SDKVersion: u32 = 621;
#[no_mangle]
pub static D3D12SDKPath: &[u8; 9] = b".\\D3D12\\\0";
