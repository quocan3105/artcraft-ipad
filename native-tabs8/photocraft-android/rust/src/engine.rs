use std::collections::VecDeque;
use rayon::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BlendMode {
    Normal = 0,
    Multiply = 1,
    Screen = 2,
    Overlay = 3,
}

impl BlendMode {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Multiply,
            2 => Self::Screen,
            3 => Self::Overlay,
            _ => Self::Normal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ToolKind {
    Brush = 0,
    Eraser = 1,
    Eyedropper = 2,
    Hand = 3,
}

impl ToolKind {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Eraser,
            2 => Self::Eyedropper,
            3 => Self::Hand,
            _ => Self::Brush,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct DirtyRect {
    pub x0: u32,
    pub y0: u32,
    pub x1: u32,
    pub y1: u32,
    pub valid: bool,
}

impl DirtyRect {
    pub fn full(w: u32, h: u32) -> Self {
        Self {
            x0: 0,
            y0: 0,
            x1: w,
            y1: h,
            valid: w > 0 && h > 0,
        }
    }

    pub fn union_box(&mut self, x0: u32, y0: u32, x1: u32, y1: u32) {
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        if !self.valid {
            self.x0 = x0;
            self.y0 = y0;
            self.x1 = x1;
            self.y1 = y1;
            self.valid = true;
        } else {
            self.x0 = self.x0.min(x0);
            self.y0 = self.y0.min(y0);
            self.x1 = self.x1.max(x1);
            self.y1 = self.y1.max(y1);
        }
    }

    pub fn take(&mut self) -> Option<Self> {
        if self.valid {
            let out = *self;
            self.valid = false;
            Some(out)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone)]
pub struct RasterLayer {
    pub id: u32,
    pub name: String,
    pub visible: bool,
    pub opacity: f32,
    pub blend: BlendMode,
    pub pixels: Vec<u8>, // Straight RGBA8
}

#[derive(Debug, Clone, Copy)]
pub struct BrushSettings {
    pub tool: ToolKind,
    pub size_px: f32,
    pub opacity: f32,
    pub hardness: f32,
    pub spacing: f32,
    pub pressure_size: bool,
    pub pressure_opacity: bool,
    pub tilt_shading: bool,
    pub color: [u8; 4],
}

impl Default for BrushSettings {
    fn default() -> Self {
        Self {
            tool: ToolKind::Brush,
            size_px: 26.0,
            opacity: 0.92,
            hardness: 0.72,
            spacing: 0.16,
            pressure_size: true,
            pressure_opacity: true,
            tilt_shading: true,
            color: [235, 92, 68, 255],
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Viewport {
    pub pan_x: f32,
    pub pan_y: f32,
    pub zoom: f32,
    pub rotation_rad: f32,
    pub lock_rotation: bool,
    pub lock_zoom: bool,
    pub lock_frame: bool,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 0.85,
            rotation_rad: 0.0,
            lock_rotation: false,
            lock_zoom: false,
            lock_frame: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct HoverState {
    pub active: bool,
    pub screen_x: f32,
    pub screen_y: f32,
    pub barrel_pressed: bool,
}

#[derive(Debug, Clone, Copy)]
struct StrokeSample {
    x: f32,
    y: f32,
    pressure: f32,
    tilt: f32,
    orientation: f32,
    _time_ms: f64,
}

#[derive(Debug, Clone)]
struct UndoEntry {
    layer_idx: usize,
    pixels: Vec<u8>,
}

pub struct PhotoDocument {
    pub width: u32,
    pub height: u32,
    pub layers: Vec<RasterLayer>,
    pub active_layer: usize,
    pub composite: Vec<u8>, // Final flattened RGBA8 uploaded to Adreno 730
    pub dirty_rect: DirtyRect,
    pub doc_resized: bool,
    pub brush: BrushSettings,
    pub viewport: Viewport,
    pub hover: HoverState,
    pub picked_color: Option<[u8; 4]>,
    next_layer_id: u32,
    undo_stack: VecDeque<UndoEntry>,
    redo_stack: VecDeque<UndoEntry>,
    stroke_active: bool,
    last_sample: Option<StrokeSample>,
    prev_sample: Option<StrokeSample>,
    stroke_carry: f32,
    barrel_eraser_override: bool,
    last_hand_screen: Option<(f32, f32)>,
}

impl PhotoDocument {
    pub fn new(width: u32, height: u32) -> Self {
        let len = (width as usize) * (height as usize) * 4;
        let mut bg = vec![255u8; len];
        // Soft studio off-white paper canvas
        for px in bg.chunks_exact_mut(4) {
            px[0] = 248;
            px[1] = 247;
            px[2] = 244;
            px[3] = 255;
        }
        let paint = vec![0u8; len];
        let mut doc = Self {
            width,
            height,
            layers: vec![
                RasterLayer {
                    id: 1,
                    name: "Background".to_string(),
                    visible: true,
                    opacity: 1.0,
                    blend: BlendMode::Normal,
                    pixels: bg,
                },
                RasterLayer {
                    id: 2,
                    name: "Paint Layer 1".to_string(),
                    visible: true,
                    opacity: 1.0,
                    blend: BlendMode::Normal,
                    pixels: paint,
                },
            ],
            active_layer: 1,
            composite: vec![0u8; len],
            dirty_rect: DirtyRect::full(width, height),
            doc_resized: true,
            brush: BrushSettings::default(),
            viewport: Viewport::default(),
            hover: HoverState::default(),
            picked_color: None,
            next_layer_id: 3,
            undo_stack: VecDeque::with_capacity(24),
            redo_stack: VecDeque::with_capacity(24),
            stroke_active: false,
            last_sample: None,
            prev_sample: None,
            stroke_carry: 0.0,
            barrel_eraser_override: false,
            last_hand_screen: None,
        };
        doc.recomposite_region(0, 0, width, height);
        doc
    }

    pub fn add_layer(&mut self, name: String) -> usize {
        let len = (self.width as usize) * (self.height as usize) * 4;
        let id = self.next_layer_id;
        self.next_layer_id += 1;
        let insert_idx = (self.active_layer + 1).min(self.layers.len());
        self.layers.insert(
            insert_idx,
            RasterLayer {
                id,
                name,
                visible: true,
                opacity: 1.0,
                blend: BlendMode::Normal,
                pixels: vec![0u8; len],
            },
        );
        self.active_layer = insert_idx;
        self.mark_full_dirty();
        insert_idx
    }

    pub fn delete_active_layer(&mut self) -> bool {
        if self.layers.len() <= 1 {
            return false;
        }
        self.layers.remove(self.active_layer);
        if self.active_layer >= self.layers.len() {
            self.active_layer = self.layers.len() - 1;
        }
        self.mark_full_dirty();
        true
    }

    pub fn set_layer_visibility(&mut self, idx: usize, visible: bool) {
        if let Some(layer) = self.layers.get_mut(idx) {
            layer.visible = visible;
            self.mark_full_dirty();
        }
    }

    pub fn set_layer_opacity(&mut self, idx: usize, opacity: f32) {
        if let Some(layer) = self.layers.get_mut(idx) {
            layer.opacity = opacity.clamp(0.0, 1.0);
            self.mark_full_dirty();
        }
    }

    pub fn set_layer_blend(&mut self, idx: usize, blend: BlendMode) {
        if let Some(layer) = self.layers.get_mut(idx) {
            layer.blend = blend;
            self.mark_full_dirty();
        }
    }

    pub fn clear_active_layer(&mut self) {
        self.push_undo_snapshot();
        if let Some(layer) = self.layers.get_mut(self.active_layer) {
            layer.pixels.fill(0);
        }
        self.mark_full_dirty();
    }

    fn push_undo_snapshot(&mut self) {
        if let Some(layer) = self.layers.get(self.active_layer) {
            // Cap undo history at 20 snapshots (~240 MB max for 2048x1536) to stay Tab S8 RAM friendly
            if self.undo_stack.len() >= 20 {
                self.undo_stack.pop_front();
            }
            self.undo_stack.push_back(UndoEntry {
                layer_idx: self.active_layer,
                pixels: layer.pixels.clone(),
            });
            self.redo_stack.clear();
        }
    }

    pub fn undo(&mut self) -> bool {
        if let Some(entry) = self.undo_stack.pop_back() {
            if let Some(layer) = self.layers.get_mut(entry.layer_idx) {
                let current = std::mem::replace(&mut layer.pixels, entry.pixels);
                self.redo_stack.push_back(UndoEntry {
                    layer_idx: entry.layer_idx,
                    pixels: current,
                });
                self.mark_full_dirty();
                return true;
            }
        }
        false
    }

    pub fn redo(&mut self) -> bool {
        if let Some(entry) = self.redo_stack.pop_back() {
            if let Some(layer) = self.layers.get_mut(entry.layer_idx) {
                let current = std::mem::replace(&mut layer.pixels, entry.pixels);
                self.undo_stack.push_back(UndoEntry {
                    layer_idx: entry.layer_idx,
                    pixels: current,
                });
                self.mark_full_dirty();
                return true;
            }
        }
        false
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn mark_full_dirty(&mut self) {
        self.recomposite_region(0, 0, self.width, self.height);
        self.dirty_rect.union_box(0, 0, self.width, self.height);
    }

    /// Convert physical screen coordinates (pixels inside surface) to document pixel coordinates.
    pub fn screen_to_doc(&self, sx: f32, sy: f32, surface_w: f32, surface_h: f32) -> (f32, f32) {
        let cx = sx - surface_w * 0.5 - self.viewport.pan_x;
        let cy = sy - surface_h * 0.5 - self.viewport.pan_y;
        let cos_r = (-self.viewport.rotation_rad).cos();
        let sin_r = (-self.viewport.rotation_rad).sin();
        let rx = cx * cos_r - cy * sin_r;
        let ry = cx * sin_r + cy * cos_r;
        let inv_z = 1.0 / self.viewport.zoom.max(0.05);
        (
            rx * inv_z + self.width as f32 * 0.5,
            ry * inv_z + self.height as f32 * 0.5,
        )
    }

    pub fn apply_pan_zoom_rotate(
        &mut self,
        dx: f32,
        dy: f32,
        scale_factor: f32,
        delta_rotation_rad: f32,
    ) {
        if !self.viewport.lock_frame {
            self.viewport.pan_x += dx;
            self.viewport.pan_y += dy;
        }
        if !self.viewport.lock_zoom {
            self.viewport.zoom = (self.viewport.zoom * scale_factor).clamp(0.1, 32.0);
        }
        if !self.viewport.lock_rotation {
            self.viewport.rotation_rad += delta_rotation_rad;
        }
    }

    pub fn reset_viewport(&mut self, surface_w: f32, surface_h: f32) {
        let fit_w = (surface_w * 0.88) / self.width.max(1) as f32;
        let fit_h = (surface_h * 0.88) / self.height.max(1) as f32;
        self.viewport.pan_x = 0.0;
        self.viewport.pan_y = 0.0;
        self.viewport.zoom = fit_w.min(fit_h).clamp(0.15, 4.0);
        self.viewport.rotation_rad = 0.0;
    }

    /// Handle raw 240Hz S Pen / Pointer event directly from Kotlin JNI.
    /// `action`: 0=DOWN, 1=MOVE, 2=UP/CANCEL, 3=HOVER_MOVE, 4=HOVER_EXIT
    #[allow(clippy::too_many_arguments)]
    pub fn handle_pointer(
        &mut self,
        action: i32,
        sx: f32,
        sy: f32,
        pressure: f32,
        tilt: f32,
        orientation: f32,
        buttons: i32,
        time_ms: f64,
        surface_w: f32,
        surface_h: f32,
    ) -> bool {
        let barrel = (buttons & 1) != 0;
        match action {
            3 => {
                self.hover = HoverState {
                    active: true,
                    screen_x: sx,
                    screen_y: sy,
                    barrel_pressed: barrel,
                };
                return true;
            }
            4 => {
                self.hover.active = false;
                return true;
            }
            _ => {}
        }

        self.hover = HoverState {
            active: action != 2,
            screen_x: sx,
            screen_y: sy,
            barrel_pressed: barrel,
        };

        if self.brush.tool == ToolKind::Hand {
            match action {
                0 => self.last_hand_screen = Some((sx, sy)),
                1 => {
                    if let Some((lx, ly)) = self.last_hand_screen {
                        self.apply_pan_zoom_rotate(sx - lx, sy - ly, 1.0, 0.0);
                    }
                    self.last_hand_screen = Some((sx, sy));
                }
                _ => self.last_hand_screen = None,
            }
            return true;
        }

        let (dx, dy) = self.screen_to_doc(sx, sy, surface_w, surface_h);

        if self.brush.tool == ToolKind::Eyedropper {
            if action == 0 || action == 1 {
                self.pick_color_at(dx, dy);
            }
            return true;
        }

        let p = pressure.clamp(0.05, 1.0);
        let sample = StrokeSample {
            x: dx,
            y: dy,
            pressure: p,
            tilt: tilt.clamp(0.0, 1.4),
            orientation,
            _time_ms: time_ms,
        };

        match action {
            0 => {
                self.push_undo_snapshot();
                self.stroke_active = true;
                self.barrel_eraser_override = barrel;
                self.stroke_carry = 0.0;
                self.prev_sample = None;
                self.last_sample = Some(sample);
                self.stamp_dab(sample.x, sample.y, sample.pressure, sample.tilt, sample.orientation);
                true
            }
            1 => {
                if !self.stroke_active {
                    return false;
                }
                if let Some(last) = self.last_sample {
                    self.stamp_segment(last, sample);
                    self.prev_sample = Some(last);
                }
                self.last_sample = Some(sample);
                true
            }
            _ => {
                // Commit small predicted tail smooth finish if needed
                self.stroke_active = false;
                self.barrel_eraser_override = false;
                self.last_sample = None;
                self.prev_sample = None;
                true
            }
        }
    }

    fn pick_color_at(&mut self, dx: f32, dy: f32) {
        let ix = dx.floor() as i32;
        let iy = dy.floor() as i32;
        if ix >= 0 && iy >= 0 && (ix as u32) < self.width && (iy as u32) < self.height {
            let idx = ((iy as u32 * self.width + ix as u32) * 4) as usize;
            let c = [
                self.composite[idx],
                self.composite[idx + 1],
                self.composite[idx + 2],
                255,
            ];
            self.brush.color = c;
            self.picked_color = Some(c);
        }
    }

    fn stamp_segment(&mut self, a: StrokeSample, b: StrokeSample) {
        let vx = b.x - a.x;
        let vy = b.y - a.y;
        let dist = (vx * vx + vy * vy).sqrt();
        if dist < 0.01 {
            return;
        }
        let avg_p = (a.pressure + b.pressure) * 0.5;
        let eff_size = if self.brush.pressure_size {
            (self.brush.size_px * (0.18 + 0.82 * avg_p)).max(1.5)
        } else {
            self.brush.size_px.max(1.5)
        };
        let step = (eff_size * self.brush.spacing.clamp(0.08, 0.8)).max(1.0);
        let mut d = step - self.stroke_carry;
        while d <= dist {
            let t = (d / dist).clamp(0.0, 1.0);
            let x = a.x + vx * t;
            let y = a.y + vy * t;
            let p = a.pressure + (b.pressure - a.pressure) * t;
            let tilt = a.tilt + (b.tilt - a.tilt) * t;
            self.stamp_dab(x, y, p, tilt, b.orientation);
            d += step;
        }
        self.stroke_carry = (dist - (d - step)).max(0.0);
    }

    fn stamp_dab(&mut self, cx: f32, cy: f32, pressure: f32, tilt: f32, orientation: f32) {
        let is_eraser = self.brush.tool == ToolKind::Eraser || self.barrel_eraser_override;
        let size = if self.brush.pressure_size {
            (self.brush.size_px * (0.18 + 0.82 * pressure)).max(1.5)
        } else {
            self.brush.size_px.max(1.5)
        };
        let radius = size * 0.5;
        // Tilt broadens nib slightly like a graphite/marker pencil on S Pen
        let tilt_stretch = if self.brush.tilt_shading {
            1.0 + (tilt / 1.2).clamp(0.0, 1.0) * 0.85
        } else {
            1.0
        };
        let max_r = radius * tilt_stretch + 1.5;

        let x0 = ((cx - max_r).floor().max(0.0) as u32).min(self.width);
        let y0 = ((cy - max_r).floor().max(0.0) as u32).min(self.height);
        let x1 = ((cx + max_r).ceil().max(0.0) as u32).min(self.width);
        let y1 = ((cy + max_r).ceil().max(0.0) as u32).min(self.height);
        if x1 <= x0 || y1 <= y0 {
            return;
        }

        let eff_opacity = if self.brush.pressure_opacity {
            (self.brush.opacity * (0.20 + 0.80 * pressure)).clamp(0.02, 1.0)
        } else {
            self.brush.opacity.clamp(0.02, 1.0)
        };
        let hardness = self.brush.hardness.clamp(0.05, 0.99);
        let cos_o = orientation.cos();
        let sin_o = orientation.sin();
        let inv_rx = 1.0 / (radius * tilt_stretch).max(0.5);
        let inv_ry = 1.0 / radius.max(0.5);
        let src_r = self.brush.color[0] as f32 / 255.0;
        let src_g = self.brush.color[1] as f32 / 255.0;
        let src_b = self.brush.color[2] as f32 / 255.0;
        let doc_w = self.width as usize;

        if let Some(layer) = self.layers.get_mut(self.active_layer) {
            for y in y0..y1 {
                let dy = (y as f32 + 0.5) - cy;
                let row_base = (y as usize) * doc_w;
                for x in x0..x1 {
                    let dx = (x as f32 + 0.5) - cx;
                    let lx = (dx * cos_o + dy * sin_o) * inv_rx;
                    let ly = (-dx * sin_o + dy * cos_o) * inv_ry;
                    let dist = (lx * lx + ly * ly).sqrt();
                    if dist >= 1.0 {
                        continue;
                    }
                    let falloff = if dist <= hardness {
                        1.0
                    } else {
                        let t = (1.0 - dist) / (1.0 - hardness);
                        t * t * (3.0 - 2.0 * t)
                    };
                    let a = (falloff * eff_opacity).clamp(0.0, 1.0);
                    if a <= 0.001 {
                        continue;
                    }
                    let idx = (row_base + x as usize) * 4;
                    if is_eraser {
                        let da = layer.pixels[idx + 3] as f32 / 255.0;
                        let out_a = (da * (1.0 - a)).clamp(0.0, 1.0);
                        layer.pixels[idx + 3] = (out_a * 255.0) as u8;
                    } else {
                        let dr = layer.pixels[idx] as f32 / 255.0;
                        let dg = layer.pixels[idx + 1] as f32 / 255.0;
                        let db = layer.pixels[idx + 2] as f32 / 255.0;
                        let da = layer.pixels[idx + 3] as f32 / 255.0;
                        let out_a = a + da * (1.0 - a);
                        if out_a > 0.0001 {
                            let inv = 1.0 / out_a;
                            layer.pixels[idx] = (((src_r * a + dr * da * (1.0 - a)) * inv) * 255.0)
                                .clamp(0.0, 255.0) as u8;
                            layer.pixels[idx + 1] =
                                (((src_g * a + dg * da * (1.0 - a)) * inv) * 255.0)
                                    .clamp(0.0, 255.0) as u8;
                            layer.pixels[idx + 2] =
                                (((src_b * a + db * da * (1.0 - a)) * inv) * 255.0)
                                    .clamp(0.0, 255.0) as u8;
                            layer.pixels[idx + 3] = (out_a * 255.0).clamp(0.0, 255.0) as u8;
                        }
                    }
                }
            }
        }

        self.recomposite_region(x0, y0, x1, y1);
        self.dirty_rect.union_box(x0, y0, x1, y1);
    }

    /// Multi-threaded dirty-rect layer compositor (only recomposites touched pixels!).
    pub fn recomposite_region(&mut self, x0: u32, y0: u32, x1: u32, y1: u32) {
        let w = self.width as usize;
        let x0u = x0 as usize;
        let x1u = x1 as usize;
        let y0u = y0 as usize;
        let y1u = y1 as usize;
        if x1u <= x0u || y1u <= y0u {
            return;
        }
        let layers = &self.layers;
        let row_bytes = w * 4;
        let slice = &mut self.composite[y0u * row_bytes..y1u * row_bytes];
        let parallel = (y1u - y0u) * (x1u - x0u) >= 65_536;

        let blend_row = |local_y: usize, dst_row: &mut [u8]| {
            let gy = y0u + local_y;
            let row_off = gy * row_bytes;
            // Clear region to transparent
            dst_row[x0u * 4..x1u * 4].fill(0);

            for layer in layers {
                if !layer.visible || layer.opacity <= 0.001 {
                    continue;
                }
                let src_row = &layer.pixels[row_off..row_off + row_bytes];
                let lop = layer.opacity;
                for x in x0u..x1u {
                    let i = x * 4;
                    let sa = (src_row[i + 3] as f32 / 255.0) * lop;
                    if sa <= 0.001 {
                        continue;
                    }
                    let sr = src_row[i] as f32 / 255.0;
                    let sg = src_row[i + 1] as f32 / 255.0;
                    let sb = src_row[i + 2] as f32 / 255.0;

                    let da = dst_row[i + 3] as f32 / 255.0;
                    let dr = dst_row[i] as f32 / 255.0;
                    let dg = dst_row[i + 1] as f32 / 255.0;
                    let db = dst_row[i + 2] as f32 / 255.0;

                    let (br, bg, bb) = match layer.blend {
                        BlendMode::Normal => (sr, sg, sb),
                        BlendMode::Multiply => (sr * dr, sg * dg, sb * db),
                        BlendMode::Screen => (
                            1.0 - (1.0 - sr) * (1.0 - dr),
                            1.0 - (1.0 - sg) * (1.0 - dg),
                            1.0 - (1.0 - sb) * (1.0 - db),
                        ),
                        BlendMode::Overlay => (
                            overlay_ch(dr, sr),
                            overlay_ch(dg, sg),
                            overlay_ch(db, sb),
                        ),
                    };

                    let out_a = sa + da * (1.0 - sa);
                    if out_a > 0.0001 {
                        let inv = 1.0 / out_a;
                        let cr = (br * sa + dr * da * (1.0 - sa)) * inv;
                        let cg = (bg * sa + dg * da * (1.0 - sa)) * inv;
                        let cb = (bb * sa + db * da * (1.0 - sa)) * inv;
                        dst_row[i] = (cr * 255.0).clamp(0.0, 255.0) as u8;
                        dst_row[i + 1] = (cg * 255.0).clamp(0.0, 255.0) as u8;
                        dst_row[i + 2] = (cb * 255.0).clamp(0.0, 255.0) as u8;
                        dst_row[i + 3] = (out_a * 255.0).clamp(0.0, 255.0) as u8;
                    }
                }
            }
        };

        if parallel {
            slice
                .par_chunks_exact_mut(row_bytes)
                .enumerate()
                .for_each(|(ly, row)| blend_row(ly, row));
        } else {
            for (ly, row) in slice.chunks_exact_mut(row_bytes).enumerate() {
                blend_row(ly, row);
            }
        }
    }

    pub fn import_image_bytes(&mut self, bytes: &[u8]) -> Result<(u32, u32), String> {
        let decoded = image::load_from_memory(bytes)
            .map_err(|e| format!("Image decode failed: {e}"))?
            .to_rgba8();
        let (w, h) = decoded.dimensions();
        // Guard against extreme images exceeding Adreno max texture dim (8192)
        let (w, h, rgba) = if w > 4096 || h > 4096 {
            let scale = (4096.0 / w.max(h) as f32).min(1.0);
            let nw = ((w as f32 * scale).round() as u32).max(1);
            let nh = ((h as f32 * scale).round() as u32).max(1);
            let resized = image::imageops::resize(
                &decoded,
                nw,
                nh,
                image::imageops::FilterType::Triangle,
            );
            (nw, nh, resized.into_raw())
        } else {
            (w, h, decoded.into_raw())
        };

        self.width = w;
        self.height = h;
        let len = (w as usize) * (h as usize) * 4;
        self.layers = vec![
            RasterLayer {
                id: 1,
                name: "Imported Photo".to_string(),
                visible: true,
                opacity: 1.0,
                blend: BlendMode::Normal,
                pixels: rgba,
            },
            RasterLayer {
                id: 2,
                name: "Paint Overlay".to_string(),
                visible: true,
                opacity: 1.0,
                blend: BlendMode::Normal,
                pixels: vec![0u8; len],
            },
        ];
        self.active_layer = 1;
        self.next_layer_id = 3;
        self.composite = vec![0u8; len];
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.doc_resized = true;
        self.mark_full_dirty();
        Ok((w, h))
    }

    pub fn export_png_bytes(&self) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        let img = image::RgbaImage::from_raw(self.width, self.height, self.composite.clone())
            .ok_or_else(|| "Invalid composite buffer".to_string())?;
        let mut cursor = std::io::Cursor::new(&mut out);
        img.write_to(&mut cursor, image::ImageFormat::Png)
            .map_err(|e| format!("PNG encode failed: {e}"))?;
        Ok(out)
    }

    pub fn layers_json(&self) -> String {
        let mut s = String::from("[");
        for (i, l) in self.layers.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let escaped = l.name.replace('"', "\\\"");
            s.push_str(&format!(
                r#"{{"id":{},"index":{},"name":"{}","visible":{},"opacity":{:.2},"blend":{},"active":{}}}"#,
                l.id,
                i,
                escaped,
                l.visible,
                l.opacity,
                l.blend as u8,
                i == self.active_layer
            ));
        }
        s.push(']');
        s
    }
}

#[inline]
fn overlay_ch(base: f32, top: f32) -> f32 {
    if base < 0.5 {
        2.0 * base * top
    } else {
        1.0 - 2.0 * (1.0 - base) * (1.0 - top)
    }
}
