//! Measure CTA-861 content light levels over every frame of a 10-bit PQ master.
//! Input is tightly packed yuv420p10le, limited range, BT.2020 non-constant luminance.
//! Each chroma pair is shared by its source 2x2 block. Clamp quantization excursions
//! to the 1000-nit mastering volume used by the renderer.
use std::{fs::File,io::Read,sync::mpsc,thread};

const W:usize=3840;
const H:usize=2160;
const N:usize=W*H;
const SAMPLES:usize=N*3/2;
const FRAMES:usize=3360;

fn eotf(code:f64)->f64{
    let y=code.powf(32./2523.);
    let l=((y-3424./4096.).max(0.)/(2413./128.-2392./128.*y)).powf(16384./2610.);
    (10000.*l).min(1000.)
}

fn levels(frame:&[u16],pq:&[f32])->(f64,f64){
    let (y,c)=frame.split_at(N);
    let (u,v)=c.split_at(N/4);
    let mut max=0f32;
    let mut sum=0f64;
    for j in 0..H/2{
        let mut row=0f64;
        for i in 0..W/2{
            let k=j*(W/2)+i;
            let r=(v[k] as f32-512.)*(1.4746/896.);
            let b=(u[k] as f32-512.)*(1.8814/896.);
            let g=(-0.2627*r-0.0593*b)/0.678;
            let offset=(r.max(g).max(b)-64./876.)*65535.+0.5;
            let idx=j*(2*W)+i*2;
            for a in [idx,idx+1,idx+W,idx+W+1]{
                let encoded=y[a] as f32*(65535./876.)+offset;
                let l=pq[encoded as u16 as usize];
                max=max.max(l);
                row+=l as f64;
            }
        }
        sum+=row;
    }
    (max as f64,sum/N as f64)
}
fn main(){
    let mut input=File::open(std::env::args().nth(1).expect("frames.yuv")).unwrap();
    assert_eq!(input.metadata().unwrap().len(),(SAMPLES*2*FRAMES) as u64);
    let lut:Vec<_>=(0..=65535).map(|i|eotf(i as f64/65535.) as f32).collect();
    let workers=thread::available_parallelism().map(|n|n.get()).unwrap_or(8).clamp(2,16);
    thread::scope(|scope|{
        let mut tasks=Vec::new();
        let mut handles=Vec::new();
        let (recycle,pool)=mpsc::sync_channel(workers+2);
        for _ in 0..workers+2{recycle.send(vec![0u16;SAMPLES]).unwrap();}
        for _ in 0..workers{
            let (tx,rx)=mpsc::sync_channel::<Vec<u16>>(1);
            tasks.push(tx);
            let lut=&lut;
            let back=recycle.clone();
            handles.push(scope.spawn(move||{
                let mut cll=0f64;
                let mut fall=0f64;
                while let Ok(frame)=rx.recv(){
                    let (a,b)=levels(&frame,lut);
                    cll=cll.max(a);
                    fall=fall.max(b);
                    back.send(frame).unwrap();
                }
                (cll,fall)
            }));
        }
        for i in 0..FRAMES{
            let mut frame=pool.recv().unwrap();
            // Windows x64 is little-endian. The backing u16 allocation is fully initialized.
            let bytes=unsafe{std::slice::from_raw_parts_mut(frame.as_mut_ptr().cast::<u8>(),SAMPLES*2)};
            input.read_exact(bytes).unwrap();
            tasks[i%workers].send(frame).unwrap();
            if i%480==479{eprintln!("Measured {} / {FRAMES}",i+1);}
        }
        drop(tasks);
        let mut peak=0f64;
        let mut avg=0f64;
        for h in handles{
            let (p,a)=h.join().unwrap();peak=peak.max(p);avg=avg.max(a);
        }
        println!("MaxCLL {:.4}, MaxFALL {:.4} cd/m^2; rounded up {},{}",peak,avg,peak.ceil(),avg.ceil());
    });
}
