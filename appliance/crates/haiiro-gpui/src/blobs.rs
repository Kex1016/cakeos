//! The blobs background, as one still frame.

use std::{f32::consts::TAU, sync::Arc};

use gpui::{App, Bounds, RenderImage, Window, canvas, div, point, prelude::*, px, size};
use image::{Frame as ImageFrame, RgbaImage};

use crate::tokens::{BLOB_CELL, palette};

/// The 4x4 Bayer matrix the three tones are dithered with.
const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

/// A small deterministic generator (SplitMix64): the same seed always draws the same picture.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A float in `0..1`.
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

/// Runs the design system's blob simulation on a `w` by `h` grid of cells for 40 simulated
/// seconds, as `theme/blobs.py` does, and returns where the blobs ended up.
fn simulate(w: f32, h: f32, rng: &mut Rng) -> Vec<Blob> {
    let target = ((w * h / 700.).round() as usize).clamp(6, 60);
    let mut blobs: Vec<Blob> = Vec::with_capacity(target);
    let radius = |rng: &mut Rng| 2. + rng.unit().powi(2) * 7.;
    let make = |x: f32, y: f32, r: f32, angle: f32, rng: &mut Rng| {
        let speed = rng.range(1.5, 6.);
        Blob {
            x,
            y,
            r,
            vx: angle.cos() * speed,
            vy: angle.sin() * speed,
        }
    };
    for _ in 0..target {
        let (x, y) = (rng.range(0., w), rng.range(0., h));
        let r = radius(rng);
        let angle = rng.range(0., TAU);
        blobs.push(make(x, y, r, angle, rng));
    }
    let dt = 0.1;
    for _ in 0..400 {
        for blob in &mut blobs {
            blob.x += blob.vx * dt;
            blob.y += blob.vy * dt;
        }
        // blobs that touch merge, conserving area, up to a radius of 24 cells
        let mut i = 0;
        while i < blobs.len() {
            let mut j = i + 1;
            while j < blobs.len() {
                let (a, c) = (blobs[i], blobs[j]);
                let distance = (a.x - c.x).hypot(a.y - c.y);
                let merged = (a.r * a.r + c.r * c.r).sqrt();
                if distance <= a.r.max(c.r) && merged <= 24. {
                    let (wa, wc) = (a.r * a.r, c.r * c.r);
                    let ww = wa + wc;
                    let mut vx = (a.vx * wa + c.vx * wc) / ww;
                    let mut vy = (a.vy * wa + c.vy * wc) / ww;
                    let mut speed = vx.hypot(vy);
                    if speed < 1e-3 {
                        let angle = rng.range(0., TAU);
                        (vx, vy, speed) = (angle.cos(), angle.sin(), 1.);
                    }
                    if speed < 1.5 {
                        vx *= 1.5 / speed;
                        vy *= 1.5 / speed;
                    }
                    blobs[i] = Blob {
                        x: (a.x * wa + c.x * wc) / ww,
                        y: (a.y * wa + c.y * wc) / ww,
                        r: merged,
                        vx,
                        vy,
                    };
                    blobs.remove(j);
                } else {
                    j += 1;
                }
            }
            i += 1;
        }
        blobs.retain(|blob| {
            let margin = 3. * blob.r + 2.;
            !((blob.x < -margin && blob.vx <= 0.)
                || (blob.x > w + margin && blob.vx >= 0.)
                || (blob.y < -margin && blob.vy <= 0.)
                || (blob.y > h + margin && blob.vy >= 0.))
        });
        while (blobs.len() as f32) < target as f32 * 0.85 {
            let r = radius(rng);
            let margin = 3. * r;
            let (x, y) = match rng.next() % 4 {
                0 => (-margin, rng.range(0., h)),
                1 => (w + margin, rng.range(0., h)),
                2 => (rng.range(0., w), -margin),
                _ => (rng.range(0., w), h + margin),
            };
            let angle = (h / 2. - y).atan2(w / 2. - x) + rng.range(-0.6, 0.6);
            blobs.push(make(x, y, r, angle, rng));
        }
    }
    blobs
}

/// The tone of every cell of a `w` by `h` grid: 0 ground (base), 1 halo (overlay), 2 core
/// (highlight-med).
pub(crate) fn cells(w: usize, h: usize, seed: u64) -> Vec<u8> {
    let mut rng = Rng(seed);
    let blobs = simulate(w as f32, h as f32, &mut rng);
    let mut field = vec![0f32; w * h];
    for blob in &blobs {
        let reach = 3. * blob.r;
        let x0 = (blob.x - reach).floor().max(0.) as usize;
        let y0 = (blob.y - reach).floor().max(0.) as usize;
        let x1 = ((blob.x + reach).ceil() as isize).min(w as isize - 1);
        let y1 = ((blob.y + reach).ceil() as isize).min(h as isize - 1);
        if x1 < x0 as isize || y1 < y0 as isize {
            continue;
        }
        for y in y0..=y1 as usize {
            for x in x0..=x1 as usize {
                let (dx, dy) = (x as f32 + 0.5 - blob.x, y as f32 + 0.5 - blob.y);
                field[y * w + x] += blob.r * blob.r / (dx * dx + dy * dy + 0.01);
            }
        }
    }
    field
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

#[derive(PartialEq, Eq, Clone, Copy)]
struct Key {
    w: usize,
    h: usize,
    cell: u32,
    seed: u64,
}

struct Cache {
    key: Key,
    image: Arc<RenderImage>,
}

fn picture(key: Key) -> Arc<RenderImage> {
    let tones = cells(key.w, key.h, key.seed);
    let bgra =
        |value: u32| image::Rgba([value as u8, (value >> 8) as u8, (value >> 16) as u8, 255]);
    let colors = [
        bgra(palette::BASE),
        bgra(palette::OVERLAY),
        bgra(palette::HIGHLIGHT_MED),
    ];
    let image = RgbaImage::from_fn(key.w as u32 * key.cell, key.h as u32 * key.cell, |x, y| {
        colors[tones[(y / key.cell) as usize * key.w + (x / key.cell) as usize] as usize]
    });
    Arc::new(RenderImage::new([ImageFrame::new(image)]))
}

/// Blobs: the haiiro background, drawn once. Base ground, overlay halos and highlight-med cores
/// on 6px cells, dithered with a 4x4 Bayer matrix. It is the still frame the design system asks
/// for under reduced motion: nothing moves, so an idle screen costs nothing.
///
/// It fills its parent, which must be `relative()`; put it first so everything else sits on it.
/// The same seed and size always give the same picture (it is not the picture `theme/blobs.py`
/// draws for that seed: the simulation is the same, the random numbers are not).
///
/// ```ignore
/// root(&self.focus).child(Blobs::new()).child(page)
/// ```
#[derive(IntoElement)]
pub struct Blobs {
    seed: u64,
}

impl Default for Blobs {
    fn default() -> Self {
        Self::new()
    }
}

impl Blobs {
    /// The default picture.
    pub fn new() -> Self {
        Self { seed: 7 }
    }

    /// Another picture.
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }
}

impl RenderOnce for Blobs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let cache = window.use_keyed_state("haiiro-blobs", cx, |_, _| None::<Cache>);
        let seed = self.seed;
        div().absolute().top_0().left_0().size_full().child(
            canvas(
                |_, _, _| (),
                move |bounds: Bounds<gpui::Pixels>, (), window, cx| {
                    let scale = window.scale_factor();
                    let cell = (BLOB_CELL * scale).round().max(1.) as u32;
                    let logical = cell as f32 / scale;
                    let key = Key {
                        w: (f32::from(bounds.size.width) / logical).ceil().max(1.) as usize,
                        h: (f32::from(bounds.size.height) / logical).ceil().max(1.) as usize,
                        cell,
                        seed,
                    };
                    let (image, stale) = cache.update(cx, |cache, _| match cache {
                        Some(cache) if cache.key == key => (cache.image.clone(), None),
                        _ => {
                            let image = picture(key);
                            let stale = cache.replace(Cache {
                                key,
                                image: image.clone(),
                            });
                            (image, stale.map(|stale| stale.image))
                        }
                    });
                    if let Some(stale) = stale {
                        // a resize: let go of the old picture's texture
                        let _ = window.drop_image(stale);
                    }
                    let whole = Bounds::new(
                        point(bounds.left(), bounds.top()),
                        size(px(key.w as f32 * logical), px(key.h as f32 * logical)),
                    );
                    let _ = window.paint_image(bounds, whole, Default::default(), image, 0, false);
                },
            )
            .size_full(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_draws_the_same_picture() {
        assert_eq!(cells(214, 134, 7), cells(214, 134, 7));
        assert_ne!(cells(214, 134, 7), cells(214, 134, 8));
    }

    #[test]
    fn a_screen_has_all_three_tones() {
        let tones = cells(214, 134, 7);
        assert_eq!(tones.len(), 214 * 134);
        for tone in 0..3u8 {
            assert!(tones.contains(&tone), "tone {tone} is missing");
        }
        // mostly night sky
        let ground = tones.iter().filter(|tone| **tone == 0).count();
        assert!(ground * 2 > tones.len());
    }
}
