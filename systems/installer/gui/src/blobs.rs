//! The live blobs background. cage has no background of its own (hecate draws its blobs in the
//! compositor), so the installer runs the design system's simulation itself, on the CPU, the
//! same way with or without a GPU: 6px cells, metaballs r²/(d²+0.01) summed within 3r, a 4x4
//! Bayer ramp into three tones, merges that keep area up to radius 24, and new blobs drifting in
//! from off-screen while there are fewer than 85% of the target. The kit's `blobs()` is the
//! still of the same thing, which is what reduced motion shows.

use std::f32::consts::TAU;

use haiiro_iced::iced::advanced::image::{FilterMethod, Handle};
use haiiro_iced::iced::widget::image;
use haiiro_iced::iced::{ContentFit, Element, Length};
use haiiro_iced::tokens::{BLOB_CELL, palette};

const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
const DENSITY: f32 = 700.;
const COUNT_MIN: usize = 6;
const COUNT_MAX: usize = 60;
const RADIUS_MAX: f32 = 24.;
const SPEED_MIN: f32 = 1.5;
const SPEED_MAX: f32 = 6.;

/// SplitMix64, seeded from the clock: every start draws a different sky.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
}

#[derive(Clone, Copy, Debug)]
struct Blob {
    x: f32,
    y: f32,
    r: f32,
    vx: f32,
    vy: f32,
}

/// The simulation and its last picture.
pub struct Sky {
    cols: usize,
    rows: usize,
    target: usize,
    blobs: Vec<Blob>,
    rng: Rng,
    field: Vec<f32>,
    picture: Option<Handle>,
}

impl Sky {
    /// An empty sky; [`Sky::resize`] gives it its size.
    pub fn new(seed: u64) -> Self {
        Self {
            cols: 0,
            rows: 0,
            target: 0,
            blobs: Vec::new(),
            rng: Rng(seed),
            field: Vec::new(),
            picture: None,
        }
    }

    /// Fits the grid to a window of `width` by `height` logical pixels and starts over. A still
    /// sky settles 300 steps first, as the design system's still does.
    pub fn resize(&mut self, width: f32, height: f32, still: bool) {
        let cols = (width / BLOB_CELL).ceil().max(1.) as usize;
        let rows = (height / BLOB_CELL).ceil().max(1.) as usize;
        if cols == self.cols && rows == self.rows && self.picture.is_some() {
            return;
        }
        self.cols = cols;
        self.rows = rows;
        self.field = vec![0.; cols * rows];
        self.target = ((cols * rows) as f32 / DENSITY)
            .round()
            .clamp(COUNT_MIN as f32, COUNT_MAX as f32) as usize;
        self.blobs.clear();
        for _ in 0..self.target {
            let x = self.rng.range(0., cols as f32);
            let y = self.rng.range(0., rows as f32);
            let r = self.radius();
            let angle = self.rng.range(0., TAU);
            self.add(x, y, r, angle);
        }
        if still {
            for _ in 0..300 {
                self.step(0.1);
            }
        }
        self.paint();
    }

    fn radius(&mut self) -> f32 {
        2. + self.rng.unit().powi(2) * 7.
    }

    fn add(&mut self, x: f32, y: f32, r: f32, angle: f32) {
        let speed = self.rng.range(SPEED_MIN, SPEED_MAX);
        self.blobs.push(Blob {
            x,
            y,
            r,
            vx: angle.cos() * speed,
            vy: angle.sin() * speed,
        });
    }

    fn spawn(&mut self) {
        let (w, h) = (self.cols as f32, self.rows as f32);
        let r = self.radius();
        let margin = 3. * r;
        let (x, y) = match self.rng.next() % 4 {
            0 => (-margin, self.rng.range(0., h)),
            1 => (w + margin, self.rng.range(0., h)),
            2 => (self.rng.range(0., w), -margin),
            _ => (self.rng.range(0., w), h + margin),
        };
        let angle = (h / 2. - y).atan2(w / 2. - x) + self.rng.range(-0.6, 0.6);
        self.add(x, y, r, angle);
    }

    /// Moves everything on by `dt` seconds and draws the new picture.
    pub fn advance(&mut self, dt: f32) {
        if self.cols == 0 {
            return;
        }
        self.step(dt.min(0.1));
        self.paint();
    }

    fn step(&mut self, dt: f32) {
        let (w, h) = (self.cols as f32, self.rows as f32);
        for b in &mut self.blobs {
            b.x += b.vx * dt;
            b.y += b.vy * dt;
        }
        let mut i = 0;
        while i < self.blobs.len() {
            let mut j = i + 1;
            while j < self.blobs.len() {
                let (a, c) = (self.blobs[i], self.blobs[j]);
                let distance = (a.x - c.x).hypot(a.y - c.y);
                let merged = (a.r * a.r + c.r * c.r).sqrt();
                if distance <= a.r.max(c.r) && merged <= RADIUS_MAX {
                    let (wa, wc) = (a.r * a.r, c.r * c.r);
                    let ww = wa + wc;
                    let mut vx = (a.vx * wa + c.vx * wc) / ww;
                    let mut vy = (a.vy * wa + c.vy * wc) / ww;
                    let mut speed = vx.hypot(vy);
                    if speed < 1e-3 {
                        let angle = self.rng.range(0., TAU);
                        (vx, vy, speed) = (angle.cos(), angle.sin(), 1.);
                    }
                    if speed < SPEED_MIN {
                        vx *= SPEED_MIN / speed;
                        vy *= SPEED_MIN / speed;
                    }
                    self.blobs[i] = Blob {
                        x: (a.x * wa + c.x * wc) / ww,
                        y: (a.y * wa + c.y * wc) / ww,
                        r: merged,
                        vx,
                        vy,
                    };
                    self.blobs.remove(j);
                } else {
                    j += 1;
                }
            }
            i += 1;
        }
        self.blobs.retain(|b| {
            let margin = 3. * b.r + 2.;
            !((b.x < -margin && b.vx <= 0.)
                || (b.x > w + margin && b.vx >= 0.)
                || (b.y < -margin && b.vy <= 0.)
                || (b.y > h + margin && b.vy >= 0.))
        });
        while (self.blobs.len() as f32) < self.target as f32 * 0.85 {
            self.spawn();
        }
    }

    /// The tone of every cell: 0 ground, 1 halo, 2 core.
    fn tones(&mut self) -> Vec<u8> {
        let (w, h) = (self.cols, self.rows);
        self.field.iter_mut().for_each(|v| *v = 0.);
        for b in &self.blobs {
            let reach = 3. * b.r;
            let r2 = b.r * b.r;
            let x0 = (b.x - reach).floor().max(0.) as usize;
            let y0 = (b.y - reach).floor().max(0.) as usize;
            let x1 = ((b.x + reach).ceil() as isize).min(w as isize - 1);
            let y1 = ((b.y + reach).ceil() as isize).min(h as isize - 1);
            if x1 < x0 as isize || y1 < y0 as isize {
                continue;
            }
            for y in y0..=y1 as usize {
                let dy = y as f32 + 0.5 - b.y;
                let row = y * w;
                for x in x0..=x1 as usize {
                    let dx = x as f32 + 0.5 - b.x;
                    self.field[row + x] += r2 / (dx * dx + dy * dy + 0.01);
                }
            }
        }
        self.field
            .iter()
            .enumerate()
            .map(|(index, value)| {
                let (x, y) = (index % w, index / w);
                let threshold = (f32::from(BAYER[(y % 4) * 4 + x % 4]) + 0.5) / 16.;
                if (value - 0.9) / 0.5 > threshold {
                    2
                } else if (value - 0.3) / 0.75 > threshold {
                    1
                } else {
                    0
                }
            })
            .collect()
    }

    fn paint(&mut self) {
        let rgba = |v: u32| [(v >> 16) as u8, (v >> 8) as u8, v as u8, 255];
        let colors = [
            rgba(palette::BASE),
            rgba(palette::OVERLAY),
            rgba(palette::HIGHLIGHT_MED),
        ];
        let px: Vec<u8> = self.tones().iter().flat_map(|t| colors[*t as usize]).collect();
        self.picture = Some(Handle::from_rgba(self.cols as u32, self.rows as u32, px));
    }

    /// The picture, one texel a cell, stretched with hard edges over `cols` x 6 by `rows` x 6
    /// pixels from the top left (a little past the window's edge, as the cells round up).
    pub fn view<'a, M: 'a>(&self) -> Element<'a, M> {
        match &self.picture {
            Some(handle) => image(handle.clone())
                .filter_method(FilterMethod::Nearest)
                .content_fit(ContentFit::Fill)
                .width(Length::Fixed(self.cols as f32 * BLOB_CELL))
                .height(Length::Fixed(self.rows as f32 * BLOB_CELL))
                .into(),
            None => haiiro_iced::iced::widget::Space::new().into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_its_blobs_on_screen() {
        let mut sky = Sky::new(7);
        sky.resize(1280., 800., false);
        assert_eq!((sky.cols, sky.rows), (214, 134));
        for _ in 0..600 {
            sky.advance(1. / 30.);
        }
        assert!(sky.blobs.len() as f32 >= sky.target as f32 * 0.85);
        let tones = sky.tones();
        assert!(tones.contains(&1), "no halo after 20s");
    }
}
