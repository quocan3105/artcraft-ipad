use rayon::prelude::*;

#[derive(Debug, Clone, Copy)]
pub struct DevelopParams {
    pub exposure: f32,    // -4.0 .. +4.0 EV
    pub contrast: f32,    // -1.0 .. +1.0
    pub highlights: f32,  // -1.0 .. +1.0
    pub shadows: f32,     // -1.0 .. +1.0
    pub whites: f32,      // -1.0 .. +1.0
    pub blacks: f32,      // -1.0 .. +1.0
    pub temperature: f32, // -1.0 .. +1.0
    pub tint: f32,        // -1.0 .. +1.0
    pub vibrance: f32,    // -1.0 .. +1.0
    pub saturation: f32,  // -1.0 .. +1.0
    pub vignette: f32,    // -1.0 .. +1.0
    pub grain: f32,       // 0.0 .. 1.0
    pub film_preset: u32, // 0 Neutral, 1 Portra400, 2 ClassicChrome, 3 CineStill800T, 4 HP5 B&W, 5 TealOrange
    pub split_before_after: bool,
    pub split_pos: f32,   // 0.0 .. 1.0
}

impl Default for DevelopParams {
    fn default() -> Self {
        Self {
            exposure: 0.0,
            contrast: 0.0,
            highlights: 0.0,
            shadows: 0.0,
            whites: 0.0,
            blacks: 0.0,
            temperature: 0.0,
            tint: 0.0,
            vibrance: 0.0,
            saturation: 0.0,
            vignette: 0.0,
            grain: 0.0,
            film_preset: 0,
            split_before_after: false,
            split_pos: 0.5,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Viewport {
    pub pan_x: f32,
    pub pan_y: f32,
    pub zoom: f32,
    pub lock_zoom: bool,
    pub lock_frame: bool,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 0.9,
            lock_zoom: false,
            lock_frame: false,
        }
    }
}

pub struct LightcraftDocument {
    pub width: u32,
    pub height: u32,
    pub source_rgba: Vec<u8>,
    pub has_user_photo: bool,
    pub tex_dirty: bool,
    pub params: DevelopParams,
    pub viewport: Viewport,
    pub hist_r: [u32; 32],
    pub hist_g: [u32; 32],
    pub hist_b: [u32; 32],
}

impl LightcraftDocument {
    pub fn new() -> Self {
        // Clean studio calibrated gradient plate until user imports a photo via SAF
        let (w, h, pixels) = build_calibration_plate(1280, 854);
        let mut doc = Self {
            width: w,
            height: h,
            source_rgba: pixels,
            has_user_photo: false,
            tex_dirty: true,
            params: DevelopParams::default(),
            viewport: Viewport::default(),
            hist_r: [0; 32],
            hist_g: [0; 32],
            hist_b: [0; 32],
        };
        doc.recompute_histogram();
        doc
    }

    pub fn reset_develop(&mut self) {
        let split = self.params.split_before_after;
        let split_pos = self.params.split_pos;
        self.params = DevelopParams {
            split_before_after: split,
            split_pos,
            ..Default::default()
        };
        self.recompute_histogram();
    }

    pub fn apply_film_preset(&mut self, preset: u32) {
        self.params.film_preset = preset.min(5);
        match self.params.film_preset {
            1 => {
                // Warm Kodak Portra-inspired look
                self.params.temperature = 0.14;
                self.params.contrast = -0.06;
                self.params.shadows = 0.22;
                self.params.highlights = -0.18;
                self.params.vibrance = 0.15;
                self.params.grain = 0.14;
            }
            2 => {
                // Fuji Classic Chrome muted documentary look
                self.params.temperature = -0.06;
                self.params.contrast = 0.22;
                self.params.saturation = -0.20;
                self.params.shadows = -0.10;
                self.params.highlights = -0.12;
                self.params.grain = 0.10;
            }
            3 => {
                // CineStill 800T tungsten cinema
                self.params.temperature = -0.26;
                self.params.tint = 0.12;
                self.params.contrast = 0.18;
                self.params.highlights = 0.10;
                self.params.vignette = -0.25;
                self.params.grain = 0.22;
            }
            4 => {
                // Ilford HP5 monochrome
                self.params.contrast = 0.30;
                self.params.blacks = -0.15;
                self.params.whites = 0.18;
                self.params.saturation = -1.0;
                self.params.grain = 0.26;
            }
            5 => {
                // Teal & Orange cinema grade
                self.params.temperature = 0.10;
                self.params.contrast = 0.24;
                self.params.vibrance = 0.25;
                self.params.vignette = -0.20;
            }
            _ => self.reset_develop(),
        }
        self.recompute_histogram();
    }

    pub fn import_photo_bytes(&mut self, bytes: &[u8]) -> Result<(u32, u32), String> {
        let decoded = image::load_from_memory(bytes)
            .map_err(|e| format!("Decode failed: {e}"))?
            .to_rgba8();
        let (w, h) = decoded.dimensions();
        // Keep interactive GPU texture <= 4096 edge for fast upload on Tab S8 Adreno 730
        let (w, h, rgba) = if w > 4096 || h > 4096 {
            let s = (4096.0 / w.max(h) as f32).min(1.0);
            let nw = ((w as f32 * s).round() as u32).max(1);
            let nh = ((h as f32 * s).round() as u32).max(1);
            let r = image::imageops::resize(&decoded, nw, nh, image::imageops::FilterType::Triangle);
            (nw, nh, r.into_raw())
        } else {
            (w, h, decoded.into_raw())
        };
        self.width = w;
        self.height = h;
        self.source_rgba = rgba;
        self.has_user_photo = true;
        self.tex_dirty = true;
        self.recompute_histogram();
        Ok((w, h))
    }

    pub fn apply_pan_zoom(&mut self, dx: f32, dy: f32, scale: f32) {
        if !self.viewport.lock_frame {
            self.viewport.pan_x += dx;
            self.viewport.pan_y += dy;
        }
        if !self.viewport.lock_zoom {
            self.viewport.zoom = (self.viewport.zoom * scale).clamp(0.15, 16.0);
        }
    }

    pub fn reset_viewport(&mut self, surface_w: f32, surface_h: f32) {
        let fw = (surface_w * 0.92) / self.width.max(1) as f32;
        let fh = (surface_h * 0.92) / self.height.max(1) as f32;
        self.viewport.pan_x = 0.0;
        self.viewport.pan_y = 0.0;
        self.viewport.zoom = fw.min(fh).clamp(0.15, 4.0);
    }

    /// Fast downsampled 32-bin RGB histogram mirroring the GPU WGSL develop math.
    pub fn recompute_histogram(&mut self) {
        self.hist_r = [0; 32];
        self.hist_g = [0; 32];
        self.hist_b = [0; 32];
        let total = (self.width as usize) * (self.height as usize);
        let step = (total / 12_000).max(1);
        let p = self.params;
        for idx in (0..total).step_by(step) {
            let i = idx * 4;
            let x = (idx % self.width as usize) as f32 / self.width.max(1) as f32;
            let y = (idx / self.width as usize) as f32 / self.height.max(1) as f32;
            let rgb = eval_develop_cpu(
                [
                    self.source_rgba[i] as f32 / 255.0,
                    self.source_rgba[i + 1] as f32 / 255.0,
                    self.source_rgba[i + 2] as f32 / 255.0,
                ],
                x,
                y,
                &p,
            );
            let br = ((rgb[0] * 31.0).round() as usize).min(31);
            let bg = ((rgb[1] * 31.0).round() as usize).min(31);
            let bb = ((rgb[2] * 31.0).round() as usize).min(31);
            self.hist_r[br] += 1;
            self.hist_g[bg] += 1;
            self.hist_b[bb] += 1;
        }
    }

    /// Full-resolution parallel export matching GPU WGSL develop look.
    pub fn export_jpeg_bytes(&self) -> Result<Vec<u8>, String> {
        let w = self.width as usize;
        let h = self.height as usize;
        let p = self.params;
        let mut rgb_out = vec![0u8; w * h * 3];

        rgb_out
            .par_chunks_exact_mut(w * 3)
            .enumerate()
            .for_each(|(y, row)| {
                let fy = y as f32 / h.max(1) as f32;
                let src_base = y * w * 4;
                for x in 0..w {
                    let fx = x as f32 / w.max(1) as f32;
                    let si = src_base + x * 4;
                    let graded = eval_develop_cpu(
                        [
                            self.source_rgba[si] as f32 / 255.0,
                            self.source_rgba[si + 1] as f32 / 255.0,
                            self.source_rgba[si + 2] as f32 / 255.0,
                        ],
                        fx,
                        fy,
                        &p,
                    );
                    let di = x * 3;
                    row[di] = (graded[0] * 255.0).clamp(0.0, 255.0) as u8;
                    row[di + 1] = (graded[1] * 255.0).clamp(0.0, 255.0) as u8;
                    row[di + 2] = (graded[2] * 255.0).clamp(0.0, 255.0) as u8;
                }
            });

        let img = image::RgbImage::from_raw(self.width, self.height, rgb_out)
            .ok_or_else(|| "Invalid export buffer".to_string())?;
        let mut out = Vec::new();
        let mut cursor = std::io::Cursor::new(&mut out);
        img.write_to(&mut cursor, image::ImageFormat::Jpeg)
            .map_err(|e| format!("JPEG encode failed: {e}"))?;
        Ok(out)
    }
}

pub fn eval_develop_cpu(mut rgb: [f32; 3], u: f32, v: f32, p: &DevelopParams) -> [f32; 3] {
    // Exposure in EV stops
    let exp = 2.0_f32.powf(p.exposure);
    rgb[0] *= exp;
    rgb[1] *= exp;
    rgb[2] *= exp;

    // White balance Temp & Tint
    rgb[0] *= 1.0 + p.temperature * 0.28 + p.tint * 0.12;
    rgb[1] *= 1.0 - p.tint * 0.18;
    rgb[2] *= 1.0 - p.temperature * 0.28 + p.tint * 0.12;

    // Blacks & Whites lift/gain
    let black_lift = p.blacks * 0.14;
    let white_gain = 1.0 + p.whites * 0.25;
    for c in &mut rgb {
        *c = (*c + black_lift) * white_gain;
    }

    // Shadows & Highlights tone regions
    let luma = (0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]).clamp(0.0, 1.0);
    let shadow_w = (1.0 - luma).powi(2);
    let high_w = luma * luma;
    let tone_delta = p.shadows * 0.35 * shadow_w + p.highlights * 0.35 * high_w;
    for c in &mut rgb {
        *c += tone_delta;
    }

    // S-curve Contrast around mid-grey 0.5
    let c_fac = 1.0 + p.contrast * 0.65;
    for c in &mut rgb {
        *c = (*c - 0.5) * c_fac + 0.5;
    }

    // Teal & Orange cinematic split-tone preset (5)
    if p.film_preset == 5 {
        let l = (0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]).clamp(0.0, 1.0);
        rgb[0] += l * 0.09 - (1.0 - l) * 0.06;
        rgb[2] += (1.0 - l) * 0.10 - l * 0.05;
    }

    // Vibrance + Saturation
    let l = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
    let max_c = rgb[0].max(rgb[1]).max(rgb[2]);
    let min_c = rgb[0].min(rgb[1]).min(rgb[2]);
    let sat_now = (max_c - min_c).clamp(0.0, 1.0);
    let sat_scale = (1.0 + p.saturation + p.vibrance * (1.0 - sat_now)).max(0.0);
    for c in &mut rgb {
        *c = l + (*c - l) * sat_scale;
    }

    // Vignette
    let dx = u - 0.5;
    let dy = v - 0.5;
    let r2 = dx * dx + dy * dy;
    let vig = (1.0 + p.vignette * r2 * 2.1).clamp(0.25, 1.4);
    for c in &mut rgb {
        *c = (*c * vig).clamp(0.0, 1.0);
    }
    rgb
}

fn build_calibration_plate(w: u32, h: u32) -> (u32, u32, Vec<u8>) {
    let mut px = vec![255u8; (w as usize) * (h as usize) * 4];
    for y in 0..h {
        let v = y as f32 / h as f32;
        for x in 0..w {
            let u = x as f32 / w as f32;
            // Golden-hour mountain silhouette & sky gradient for immediate HDR testing
            let horizon = 0.58 + 0.06 * (u * 7.5).sin() + 0.03 * (u * 19.0).cos();
            let (r, g, b) = if v < horizon {
                let sky_t = (v / horizon).clamp(0.0, 1.0);
                let sun = (1.0 - ((u - 0.68).hypot(v - 0.34) * 3.2).min(1.0)).powi(2);
                (
                    (0.14 + sky_t * 0.72 + sun * 0.45).clamp(0.0, 1.0),
                    (0.24 + sky_t * 0.46 + sun * 0.32).clamp(0.0, 1.0),
                    (0.48 + (1.0 - sky_t) * 0.30 - sky_t * 0.18 + sun * 0.10).clamp(0.0, 1.0),
                )
            } else {
                let ground_t = ((v - horizon) / (1.0 - horizon)).clamp(0.0, 1.0);
                (
                    (0.08 + ground_t * 0.14).clamp(0.0, 1.0),
                    (0.13 + ground_t * 0.22).clamp(0.0, 1.0),
                    (0.18 + ground_t * 0.15).clamp(0.0, 1.0),
                )
            };
            let i = ((y * w + x) * 4) as usize;
            px[i] = (r * 255.0) as u8;
            px[i + 1] = (g * 255.0) as u8;
            px[i + 2] = (b * 255.0) as u8;
            px[i + 3] = 255;
        }
    }
    (w, h, px)
}
