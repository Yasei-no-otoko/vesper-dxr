mod caps;
mod accel;
mod mesh;
mod camera;
mod arcade;
mod score;
mod gpu;
mod platform;
use std::{env,fs::{self,File},io::{BufWriter,Write},path::Path,time::Instant};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error>>;
const DURATION:u32=56;

fn write_wav(path:&Path,s:&[i16])->Result<()>{
    let mut f=BufWriter::new(File::create(path)?);
    let n=std::mem::size_of_val(s) as u32;
    f.write_all(b"RIFF")?;
    f.write_all(&(n+36).to_le_bytes())?;
    f.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x02\0")?;
    f.write_all(&score::RATE.to_le_bytes())?;
    f.write_all(&(score::RATE*4).to_le_bytes())?;
    f.write_all(b"\x04\0\x10\0data")?;
    f.write_all(&n.to_le_bytes())?;
    for v in s {f.write_all(&v.to_le_bytes())?;}
    f.flush()?;
    Ok(())
}

fn save(path:&Path,width:u32,height:u32,data:&[u8])->Result<()>{
    let mut enc=png::Encoder::new(BufWriter::new(File::create(path)?),width,height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer=enc.write_header()?;
    writer.write_image_data(data)?;
    writer.finish()?;
    Ok(())
}

fn run()->Result<()>{
    let args:Vec<_>=env::args().skip(1).collect();
    let has=|x:&str|args.iter().any(|a|a==x);
    let val=|x:&str|args.windows(2).find(|p|p[0]==x).map(|p|p[1].as_str());
    if has("--help"){
        println!("VESPER   [--windowed] [--mute] [--width 1920 --height 1080]\n         [--probe | --bench 300 | --still frame.png --time 37 | --gallery folder | --export folder --fps 30]");
        return Ok(())
    }
    if has("--probe"){println!("{}",unsafe{caps::open()?.2});return Ok(())}
    let w:u32=val("--width").unwrap_or("1920").parse()?;
    let h:u32=val("--height").unwrap_or("1080").parse()?;
    let fps:u32=val("--fps").unwrap_or("30").parse()?;
    if !(64..=7680).contains(&w) || w%64!=0 || !(36..=4320).contains(&h) || !(1..=120).contains(&fps){
        return Err("Width must be 64..7680 and a multiple of 64, height 36..4320, fps 1..120".into());
    }
    let capture=val("--still");
    let gallery=val("--gallery");
    let export=val("--export");
    let bench=val("--bench").map(str::parse::<u32>).transpose()?;
    let live=capture.is_none() && gallery.is_none() && export.is_none() && bench.is_none();
    let sound=(live && !has("--mute") || export.is_some()).then(||std::thread::spawn(score::render));
    let window=if live{Some(platform::Window::new(w,h,!has("--windowed"))?)}else{None};
    let mut gfx=unsafe{gpu::Renderer::new(w,h,window.as_ref().map(|v|v.hwnd()))?};
    let mut rgba=vec![0;w as usize*h as usize*4];
    if capture.is_some() || gallery.is_some(){
        let samples=if let Some(dir)=gallery{
            fs::create_dir_all(dir)?;
            [4.,12.,20.,28.,32.15,36.,44.,52.].into_iter().map(|t|(t,Path::new(dir).join(format!("shot-{t}.png")))).collect::<Vec<_>>()
        }else{vec![(val("--time").unwrap_or("36").parse()?,Path::new(capture.unwrap()).to_owned())]};
        for (time,path) in samples{
            for _ in 0..10{unsafe{gfx.draw(time,None)?;}}
            let ms=unsafe{gfx.draw(time,Some(&mut rgba))?};
            save(&path,w,h,&rgba)?;
            println!("{} | {ms:.2} GPU ms",path.display());
        }
        return Ok(())
    }
    let audio=sound.map(|s|s.join().expect("Audio synthesis failed"));
    let mut frames=if let Some(dir)=export{
        fs::create_dir_all(dir)?;
        let dir=Path::new(dir);
        write_wav(&dir.join("score.wav"),audio.as_ref().unwrap())?;
        Some(BufWriter::new(File::create(dir.join("frames.rgba"))?))
    }else{None};
    for _ in 0..4 {unsafe{gfx.draw(0.,None)?;}}
    if let Some(v)=&window{v.show();}
    let _music=if live{audio.and_then(|a|platform::play(a).map_err(|e|eprintln!("Audio unavailable: {e}")).ok())}else{None};
    let n=bench.unwrap_or(fps*DURATION).max(1);
    let mut times=Vec::new();
    let start=Instant::now();
    loop {
        let i=times.len() as u32;
        let t=if let Some(v)=&window{
            if !v.pump(){break;}
            let t=start.elapsed().as_secs_f32();
            if t>=DURATION as f32{break;}
            t
        }else{
            if i>=n{break;}
            i as f32*DURATION as f32/n as f32
        };
        let ms=unsafe{gfx.draw(t,frames.as_ref().map(|_|&mut rgba[..]))?};
        if let Some(f)=&mut frames{f.write_all(&rgba)?;}
        times.push(ms);
    }
    if let Some(f)=&mut frames{f.flush()?;}
    let elapsed=start.elapsed().as_secs_f64();
    if !times.is_empty(){
        times.sort_by(f64::total_cmp);
        let n=times.len();
        let avg=times.iter().sum::<f64>()/n as f64;
        println!("{n} frames | {elapsed:.3} s | {:.2} wall fps | GPU mean {avg:.2} ms, P50 {:.2}, P95 {:.2}, max {:.2}",n as f64/elapsed,times[n/2],times[n*95/100],times[n-1]);
    }
    Ok(())
}
fn main(){
    if let Err(e)=run(){eprintln!("VESPER: {e}");std::process::exit(1)}
}

#[no_mangle]
pub static D3D12SDKVersion: u32 = 621;
#[no_mangle]
pub static D3D12SDKPath: &[u8; 9] = b".\\D3D12\\\0";
