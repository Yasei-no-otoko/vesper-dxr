//! VESPER — original score in D minor, 120 BPM. One bar lasts two seconds.
//! Render once before starting the show. No samples, external synth or audio files.

use std::f32::consts::TAU;

pub const RATE: u32 = 44_100;
const HZ: f32 = RATE as f32;
const FRAMES: usize = RATE as usize * 56;
type Stereo = [f32; 2];

fn pitch(note: i32) -> f32 {
    440.0 * ((note - 69) as f32 / 12.0).exp2()
}

fn ramp(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

fn noise(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed as i32) as f32 * (1.0 / 2147483648.0)
}

// Damped quadrature oscillator. Strike a collection of these for a felt
// hammer, a brass chime or a cog engaging, depending on the modal ratios.
struct Mode {
    state: Stereo,
    step: Stereo,
}
impl Mode {
    fn new(freq: f32, weight: f32, decay: f32) -> Self {
        let (s, c) = (TAU * freq / HZ).sin_cos();
        let d = (-1. / (HZ * decay)).exp();
        Self {
            state: [weight, 0.],
            step: [d * c, d * s],
        }
    }

    fn next(&mut self) -> f32 {
        let [x, y] = self.state;
        let [a, b] = self.step;
        self.state = [x * a - y * b, y * a + x * b];
        y
    }
}

struct Mix {
    dry: Vec<Stereo>,
    room: Vec<Stereo>,
    echo: Vec<Stereo>,
    bow: [f32; 2048],
    seed: u32,
}

impl Mix {
    fn layer(
        &mut self,
        start: f32,
        length: f32,
        pan: f32,
        send: f32,
        delay: f32,
        mut sample: impl FnMut(f32) -> f32,
    ) {
        let at = (start * HZ).round() as usize;
        let count = ((length * HZ).round() as usize).min(FRAMES.saturating_sub(at));
        let balance = [(0.5 - 0.5 * pan).sqrt(), (0.5 + 0.5 * pan).sqrt()];
        for i in 0..count {
            let t = i as f32 / HZ;
            let mono = sample(t) * ((length - t) * 100.).min(1.);
            for (ch, gain) in balance.iter().enumerate() {
                let v = mono * gain;
                self.dry[at + i][ch] += v;
                self.room[at + i][ch] += v * send;
                self.echo[at + i][ch] += v * delay;
            }
        }
    }

    fn key(&mut self, start: f32, note: i32, amp: f32, sustain: f32, pan: f32) {
        let f = pitch(note);
        let mut modes = [
            Mode::new(f, 0.74, sustain * 0.62),
            Mode::new(f * 1.003, 0.26, sustain * 0.56),
            Mode::new(f * 2.002, 0.38, sustain * 0.38),
            Mode::new(f * 3.009, 0.21, sustain * 0.22),
            Mode::new(f * 4.028, 0.085, sustain * 0.23),
            Mode::new(f * 5.08, 0.09, 0.044),
            Mode::new(f * 7.21, 0.039, 0.023),
        ];
        self.layer(start, sustain * 2.8, pan, 0.59, 0.29, |t| {
            amp * ramp(t * 350.) * modes.iter_mut().map(Mode::next).sum::<f32>()
        });
    }

    fn choir(&mut self, start: f32, note: i32, amp: f32, hold: f32, attack: f32) {
        let wave = self.bow;
        let f = pitch(note) / HZ;
        for side in [-1., 1.] {
            let mut phase = [0.; 3];
            for p in &mut phase {
                *p = noise(&mut self.seed).abs();
            }
            let mut vibrato = Mode::new(3.5 + noise(&mut self.seed), 0.0013, 14.);
            let mut lp = 0.;
            self.layer(start, hold + 0.64, side * 0.84, 0.44, 0., |t| {
                let swell = ramp(t / attack) * ramp((hold + 0.64 - t) / 0.93);
                let v = vibrato.next() * swell;
                let mut sig = 0.;
                for (p, drift) in phase.iter_mut().zip([0.0007, -0.0034, 0.006]) {
                    *p += f * (1. + side * drift + v);
                    if *p >= 1. {
                        *p -= 1.;
                    }
                    sig += wave[(*p * 2048.) as usize & 2047];
                }
                lp += (0.047 + 0.24 * swell) * (sig - lp);
                amp * 0.47 * swell * lp
            });
        }
    }

    fn bass(&mut self, start: f32, note: i32, amp: f32, hold: f32, attack: f32) {
        let f = pitch(note);
        let mut modes = [
            Mode::new(f, 0.87, hold * 2.5),
            Mode::new(f * 2., 0.52, hold * 1.2),
            Mode::new(f * 3., 0.33, hold),
            Mode::new(f * 4.01, 0.23, hold * 0.67),
            Mode::new(f * 6.03, 0.17, hold * 0.43),
        ];
        self.layer(start, hold, 0., 0.052, 0., |t| {
            amp * ramp(t / attack)
                * ramp((hold - t) * 4.)
                * modes.iter_mut().map(Mode::next).sum::<f32>()
        });
    }

    fn drum(&mut self, start: f32, fundamental: f32, amp: f32, decay: f32, pan: f32) {
        let mut rng = self.seed ^ start.to_bits();
        let mut lp = 0.;
        self.layer(start, decay * 5., pan, 0.25, 0., |t| {
            let u = t / decay;
            let p = TAU
                * (fundamental * t
                    + 1.72 * (1. - (-53. * t).exp())
                    + 2.8 * (1. - (-3.4 * u).exp()));
            lp += 0.26 * (noise(&mut rng) - lp);
            let skin = p.sin() + 0.39 * (1.51 * p).sin() * (-u * 2.).exp();
            amp * ramp(t * 650.) * ((-u).exp() * skin + 0.78 * lp * (-u * 8.).exp())
        });
    }

    fn gear(&mut self, start: f32, amp: f32, pan: f32) {
        let f = 1. + noise(&mut self.seed) * 0.033;
        let mut rng = self.seed;
        let mut modes = [
            Mode::new(f * 547., 0.27, 0.021),
            Mode::new(f * 1385., 0.23, 0.022),
            Mode::new(f * 3220., 0.15, 0.084),
            Mode::new(f * 5350., 0.069, 0.067),
        ];
        let mut lp = 0.;
        self.layer(start, 0.39, pan, 0.81, 0.16, |t| {
            lp += 0.66 * (noise(&mut rng) - lp);
            amp * ramp(t * 1550.)
                * (lp * (-t * 143.).exp() + modes.iter_mut().map(Mode::next).sum::<f32>())
        });
    }

    // Two independent, slowly opening bands per side for spray, wind and risers.
    fn wash(&mut self, start: f32, duration: f32, crest: f32, amp: f32, bright: f32) {
        for pan in [-0.94, 0.94] {
            noise(&mut self.seed);
            let mut rng = self.seed;
            let (mut low, mut mid, mut high) = (0., 0., 0.);
            self.layer(start, duration, pan, 0.45, 0., |t| {
                let env = ramp(t / crest) * ramp((duration - t) / (duration - crest));
                let x = noise(&mut rng);
                low += 0.009 * (x - low);
                mid += (0.021 + 0.086 * env) * (x - mid);
                high += (0.11 + 0.61 * env * env) * (x - high);
                amp * env * (mid - low + bright * env * (high - mid))
            });
        }
    }
}

// Bass, then five notes shared by the bow section and the rotating arpeggio.
const DM: [i32; 6] = [26, 50, 53, 57, 60, 64];
const BB: [i32; 6] = [34, 46, 53, 57, 60, 62];
const F: [i32; 6] = [29, 48, 53, 57, 60, 67];
const C: [i32; 6] = [36, 48, 52, 55, 62, 67];
const GM: [i32; 6] = [31, 46, 50, 53, 57, 62];
const A: [i32; 6] = [33, 45, 52, 55, 61, 64];
const OPEN: [i32; 6] = [26, 50, 57, 62, 64, 69];

fn arrange(m: &mut Mix) {
    for (time, len, peak, gain, air) in [
        (0., 8.1, 2.8, 0.31, 0.20),
        (3.4, 5.8, 4.52, 0.33, 0.23),
        (8., 9.2, 5.4, 0.22, 0.17),
        (14.2, 4.6, 1.81, 0.46, 0.44),
        (20., 7., 3.99, 0.52, 0.33),
        (27., 5., 4.67, 0.83, 0.50),
        (32., 1.9, 0.013, 0.66, 0.46),
        (32.98, 4.7, 1.03, 0.61, 0.52),
        (38.1, 5.6, 1.96, 0.54, 0.53),
        (44.8, 5., 3.05, 0.45, 0.48),
        (48., 7.4, 2.6, 0.37, 0.19),
    ] {
        m.wash(time, len, peak, gain, air);
    }

    // A low D pedal under the opening. The bass gains a distinct pulse at 16 s.
    m.bass(0., 26, 0.41, 8., 1.1);
    m.choir(0., 45, 0.14, 7.83, 2.8);
    m.choir(0.4, 52, 0.085, 7., 2.);
    m.choir(2.2, 53, 0.09, 3.45, 1.35);
    m.choir(5.5, 58, 0.14, 2.6, 1.61);
    m.drum(0.3, 48., 0.55, 0.66, 0.);

    let bars = [
        DM, BB, GM, C, DM, BB, F, C, GM, BB, DM, A, OPEN, BB, F, C, DM, BB, F, C, DM, OPEN,
    ];
    for (i, chord) in bars.iter().enumerate() {
        let t = 8. + i as f32 * 2.;
        let [root, ..] = *chord;
        if i == 12 {
            continue;
        }
        let (level, attack) = match i {
            0..=3 => (0.088, 0.97),
            4..=7 => (0.119, 0.62),
            8..=11 => (0.153, 0.37),
            13..=19 => (0.188, 0.28),
            _ => (0.098, 1.14),
        };
        let hold = if i == 11 {
            1.36
        } else if i == 21 {
            4.4
        } else {
            2.0
        };
        for (j, note) in chord[1..].iter().enumerate() {
            m.choir(t, *note, level, hold, attack + j as f32 * 0.041);
        }
        if (4..=19).contains(&i) {
            m.bass(t, root, 0.68, hold, 0.083);
            m.bass(t + 0.75, root + 12, 0.29, 0.43, 0.019);
            m.bass(t + 1.25, root + 12, 0.38, 0.57, 0.021);
        } else {
            m.bass(t, root, 0.47, hold + 0.02, 0.24);
        }

        // Odd groupings of three, three and two against the four quarter notes.
        if i >= 20 {
            continue;
        }
        let steps = if i < 4 {
            4
        } else if (8..=11).contains(&i) {
            16
        } else {
            8
        };
        let order = [1, 3, 5, 2, 4, 3, 5, 3];
        for j in 0..steps {
            let at = t + j as f32 * (2. / steps as f32);
            if at > 31.63 {
                break;
            }
            let accent = [0.31, 0.14, 0.16, 0.24, 0.14, 0.18, 0.22, 0.16][j % 8];
            let amp = if i < 4 { accent * 0.64 } else { accent };
            let pan = [-0.44, 0.13, 0.52, -0.21][j % 4];
            let idx = order[j % 8];
            m.key(at, chord[idx] + if j > 7 { 12 } else { 0 }, amp, 0.26, pan);
        }
    }

    // Signature D-A-F-E figure; the last statement blooms an octave below.
    for (time, note, length, amp) in [
        (1.5, 74, 1.95, 0.30),
        (3., 69, 2., 0.30),
        (4.75, 77, 1.32, 0.27),
        (5.5, 76, 1.45, 0.29),
        (6.5, 74, 2.3, 0.32),
        (8., 62, 1.35, 0.39),
        (9., 69, 1.35, 0.29),
        (10., 65, 1.38, 0.39),
        (11.5, 64, 0.69, 0.29),
        (12., 62, 1.4, 0.33),
        (13., 57, 0.83, 0.32),
        (14., 60, 1.34, 0.44),
        (15.5, 67, 0.64, 0.33),
        (16., 74, 1.72, 0.48),
        (17., 69, 1.13, 0.34),
        (18., 77, 1.21, 0.43),
        (19.5, 76, 0.78, 0.35),
        (20., 72, 1.45, 0.45),
        (21., 69, 1.1, 0.37),
        (22., 67, 1.1, 0.41),
        (23.5, 64, 0.76, 0.31),
        (24., 65, 1.4, 0.42),
        (25., 69, 1.3, 0.41),
        (26., 70, 1.4, 0.42),
        (27., 72, 1.12, 0.42),
        (28., 74, 1.35, 0.50),
        (29., 76, 1.2, 0.41),
        (30., 81, 1.2, 0.41),
        (31., 79, 0.49, 0.31),
        (31.5, 76, 0.29, 0.32),
        (32.09, 86, 1.91, 0.19),
        (34., 74, 1.71, 0.57),
        (35.25, 69, 0.96, 0.41),
        (36., 77, 1.42, 0.54),
        (37.5, 76, 0.79, 0.42),
        (38., 79, 1.61, 0.48),
        (39., 76, 1.14, 0.42),
        (39.5, 72, 0.76, 0.34),
        (40., 81, 1.71, 0.56),
        (41.5, 79, 0.7, 0.42),
        (42., 77, 1.71, 0.49),
        (43., 74, 1.35, 0.42),
        (44., 72, 1.57, 0.46),
        (45.25, 69, 0.93, 0.41),
        (46., 67, 1.53, 0.47),
        (47., 76, 1.21, 0.43),
        (48., 74, 1.98, 0.49),
        (49.5, 69, 1.48, 0.37),
        (50.74, 77, 0.8, 0.26),
        (51.25, 76, 0.9, 0.25),
        (52., 74, 2.06, 0.34),
    ] {
        m.key(
            time,
            note,
            amp,
            length,
            ((note - 72) as f32 * 0.024).clamp(-0.28, 0.27),
        );
        if (34.0..48.0).contains(&time) {
            m.choir(time, note - 12, 0.25, length * 0.81, 0.2);
            m.key(time + 0.017, note - 12, amp * 0.59, length, -0.11);
        }
    }

    // Escapement, drums and the isolated eclipse impact.
    for i in 0..80 {
        let t = 8. + i as f32 * 0.5;
        if (31.6..34.).contains(&t) {
            continue;
        }
        let pan = if i % 2 == 0 { -0.42 } else { 0.39 };
        m.gear(t, if i % 4 == 0 { 0.35 } else { 0.17 }, pan);
        if t > 15. {
            m.gear(t + 0.251, 0.12, -pan);
            if i % 4 == 0 {
                m.drum(t, 48., 1.05, 0.25, 0.);
                m.drum(t + 0.774, 84., 0.42, 0.11, -0.2);
                if t < 30. || t >= 34. {
                    m.drum(t + 1.01, 102., 0.84, 0.18, 0.26);
                    m.wash(t + 1.009, 0.36, 0.007, 0.48, 0.46);
                    m.drum(t + 1.5, 68., 0.51, 0.15, -0.17);
                }
            }
        }
    }
    for i in 0..13 {
        let t = 30. + i as f32 * 0.125;
        let pan = if i % 2 == 0 { 0.52 } else { -0.47 };
        m.drum(t, 115. + 4. * i as f32, 0.27 + 0.044 * i as f32, 0.084, pan);
    }
    for t in [8., 16., 24., 32., 34., 40., 48.] {
        m.drum(t, 36.7, if t == 32. { 1.85 } else { 1.02 }, 0.51, 0.);
        m.drum(t + 0.036, 74., 0.66, 0.32, 0.11);
        m.drum(t + 0.055, 113., 0.51, 0.27, -0.26);
    }
    m.bass(32., 26, 0.76, 1.78, 0.18);
    m.key(32., 38, 0.71, 1.12, 0.);
    m.key(52.05, 50, 0.28, 1.91, 0.);
}

// Dotted eighth ping-pong delay and an eight-line feedback delay network.
// Reflect across the diagonal with a Householder matrix so the room scatters
// energy without adding it. Low-pass damping shortens the high-frequency tail.
fn space(m: &mut Mix) {
    let mut lines = [1493, 1777, 2017, 2371, 2683, 3023, 3463, 3761].map(|n| vec![0f32; n]);
    let mut pos = [0usize; 8];
    let mut smooth = [0.; 8];
    let mut delay_lp = [0.; 2];
    let mut low = [0.; 2];
    let delay = (RATE as usize * 3) / 8;
    for i in 0..FRAMES {
        let mut input = m.room[i];
        for ch in 0..2 {
            if i >= delay {
                delay_lp[ch] += 0.32 * (m.echo[i - delay][1 - ch] - delay_lp[ch]);
                m.echo[i][ch] += 0.42 * delay_lp[ch];
                m.dry[i][ch] += delay_lp[ch];
                input[ch] += 0.63 * delay_lp[ch];
            }
            low[ch] += 0.018 * (input[ch] - low[ch]);
            input[ch] -= low[ch];
        }
        let mut sum = 0.;
        for j in 0..8 {
            smooth[j] += 0.42 * (lines[j][pos[j]] - smooth[j]);
            sum += smooth[j];
        }
        for j in 0..8 {
            let feed = if j < 4 { 0.5 } else { -0.5 };
            let tap = if j & 2 == 0 { 0.31 } else { -0.31 };
            lines[j][pos[j]] = 0.88 * (smooth[j] - sum * 0.25) + feed * input[j & 1];
            m.dry[i][(j ^ (j >> 2)) & 1] += tap * smooth[j];
            pos[j] += 1;
            if pos[j] == lines[j].len() {
                pos[j] = 0;
            }
        }
    }
}

/// 56 seconds of signed 16-bit interleaved stereo, ready for waveOutWrite.
pub fn render() -> Vec<i16> {
    let mut mix = Mix {
        dry: vec![[0.; 2]; FRAMES],
        room: vec![[0.; 2]; FRAMES],
        echo: vec![[0.; 2]; FRAMES],
        seed: 0x632e7bf1,
        bow: [0.; 2048],
    };
    // Taper the highest partials and keep them below Nyquist for this voicing.
    for (i, v) in mix.bow.iter_mut().enumerate() {
        let x = i as f32 * (TAU / 2048.);
        for j in 1..=23 {
            let h = j as f32;
            *v += (x * h + 0.071 * h * h).sin() * (1. - h / 24.) / h;
        }
    }
    arrange(&mut mix);
    space(&mut mix);

    let mut out = Vec::with_capacity(FRAMES * 2);
    for (i, frame) in mix.dry.iter().enumerate() {
        let t = i as f32 / HZ;
        let cut = if t < 32. {
            ramp((31.89 - t) / 0.23)
        } else {
            ramp((t - 32.) * 525.)
        };
        let fade = ramp(t * 3.) * ramp((56. - t) / 3.4) * cut;
        for s in frame {
            let v = s * 0.51;
            out.push((fade * 30900. * v / (1. + v * v).sqrt()).round() as i16);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn score_timeline() {
        let samples = super::render();
        assert_eq!(samples.len(), 56 * 2 * super::RATE as usize);
        assert_eq!(samples[0], 0);
        assert_eq!(samples[samples.len() - 1], 0);
        assert!(samples.iter().all(|v| v.unsigned_abs() <= 30900));
        for bar in samples.as_chunks::<{ 4 * super::RATE as usize }>().0 {
            assert!(bar.iter().any(|v| v.unsigned_abs() > 300));
        }
    }
}
