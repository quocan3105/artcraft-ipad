use bytemuck::{Pod, Zeroable};
use lyon_tessellation::math::{Point, point};
use lyon_tessellation::path::Path;
use lyon_tessellation::{
    BuffersBuilder, FillOptions, FillTessellator, FillVertex, StrokeOptions, StrokeTessellator,
    StrokeVertex, VertexBuffers,
};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct VecVertex {
    pub pos: [f32; 2],
    pub color: [f32; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum VectorTool {
    Select = 0,
    Pen = 1,
    Pencil = 2,
    Rect = 3,
    Ellipse = 4,
    Star = 5,
    Hand = 6,
}

impl VectorTool {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Select,
            1 => Self::Pen,
            2 => Self::Pencil,
            3 => Self::Rect,
            4 => Self::Ellipse,
            5 => Self::Star,
            _ => Self::Hand,
        }
    }
}

#[derive(Debug, Clone)]
pub enum ShapeGeom {
    Rect { x: f32, y: f32, w: f32, h: f32 },
    Ellipse { cx: f32, cy: f32, rx: f32, ry: f32 },
    Star { cx: f32, cy: f32, outer_r: f32, inner_r: f32, spikes: u32 },
    Polyline { pts: Vec<[f32; 2]>, closed: bool },
}

#[derive(Debug, Clone)]
pub struct VectorShape {
    pub id: u32,
    pub geom: ShapeGeom,
    pub fill: Option<[f32; 4]>,
    pub stroke: Option<[f32; 4]>,
    pub stroke_width: f32,
}

impl VectorShape {
    pub fn bounds(&self) -> [f32; 4] {
        match &self.geom {
            ShapeGeom::Rect { x, y, w, h } => [*x, *y, *x + *w, *y + *h],
            ShapeGeom::Ellipse { cx, cy, rx, ry } => [*cx - *rx, *cy - *ry, *cx + *rx, *cy + *ry],
            ShapeGeom::Star { cx, cy, outer_r, .. } => {
                [*cx - *outer_r, *cy - *outer_r, *cx + *outer_r, *cy + *outer_r]
            }
            ShapeGeom::Polyline { pts, .. } => {
                if pts.is_empty() {
                    return [0.0; 4];
                }
                let mut x0 = f32::MAX;
                let mut y0 = f32::MAX;
                let mut x1 = f32::MIN;
                let mut y1 = f32::MIN;
                for p in pts {
                    x0 = x0.min(p[0]);
                    y0 = y0.min(p[1]);
                    x1 = x1.max(p[0]);
                    y1 = y1.max(p[1]);
                }
                [x0, y0, x1, y1]
            }
        }
    }

    pub fn translate(&mut self, dx: f32, dy: f32) {
        match &mut self.geom {
            ShapeGeom::Rect { x, y, .. } => {
                *x += dx;
                *y += dy;
            }
            ShapeGeom::Ellipse { cx, cy, .. } | ShapeGeom::Star { cx, cy, .. } => {
                *cx += dx;
                *cy += dy;
            }
            ShapeGeom::Polyline { pts, .. } => {
                for p in pts {
                    p[0] += dx;
                    p[1] += dy;
                }
            }
        }
    }

    pub fn to_lyon_path(&self) -> Path {
        let mut b = Path::builder();
        match &self.geom {
            ShapeGeom::Rect { x, y, w, h } => {
                b.begin(point(*x, *y));
                b.line_to(point(*x + *w, *y));
                b.line_to(point(*x + *w, *y + *h));
                b.line_to(point(*x, *y + *h));
                b.close();
            }
            ShapeGeom::Ellipse { cx, cy, rx, ry } => {
                let segs = 48;
                for i in 0..segs {
                    let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
                    let p = point(*cx + a.cos() * *rx, *cy + a.sin() * *ry);
                    if i == 0 {
                        b.begin(p);
                    } else {
                        b.line_to(p);
                    }
                }
                b.close();
            }
            ShapeGeom::Star {
                cx,
                cy,
                outer_r,
                inner_r,
                spikes,
            } => {
                let n = (*spikes).max(3) * 2;
                for i in 0..n {
                    let a = (i as f32 / n as f32) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                    let r = if i % 2 == 0 { *outer_r } else { *inner_r };
                    let p = point(*cx + a.cos() * r, *cy + a.sin() * r);
                    if i == 0 {
                        b.begin(p);
                    } else {
                        b.line_to(p);
                    }
                }
                b.close();
            }
            ShapeGeom::Polyline { pts, closed } => {
                if pts.len() >= 2 {
                    b.begin(point(pts[0][0], pts[0][1]));
                    for p in &pts[1..] {
                        b.line_to(point(p[0], p[1]));
                    }
                    if *closed {
                        b.close();
                    } else {
                        b.end(false);
                    }
                }
            }
        }
        b.build()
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
            zoom: 0.72,
            rotation_rad: 0.0,
            lock_rotation: false,
            lock_zoom: false,
            lock_frame: false,
        }
    }
}

pub struct VectorDocument {
    pub artboard_w: f32,
    pub artboard_h: f32,
    pub shapes: Vec<VectorShape>,
    pub selected: Option<usize>,
    pub tool: VectorTool,
    pub fill_enabled: bool,
    pub fill_color: [f32; 4],
    pub stroke_enabled: bool,
    pub stroke_color: [f32; 4],
    pub stroke_width: f32,
    pub viewport: Viewport,
    pub hover_world: Option<[f32; 2]>,
    pub mesh_dirty: bool,
    next_id: u32,
    undo_stack: Vec<Vec<VectorShape>>,
    redo_stack: Vec<Vec<VectorShape>>,
    drag_start: Option<[f32; 2]>,
    drag_current: Option<[f32; 2]>,
    pen_points: Vec<[f32; 2]>,
    pencil_points: Vec<[f32; 2]>,
    last_hand_screen: Option<(f32, f32)>,
}

impl VectorDocument {
    pub fn new() -> Self {
        let mut doc = Self {
            artboard_w: 1920.0,
            artboard_h: 1080.0,
            shapes: vec![
                VectorShape {
                    id: 1,
                    geom: ShapeGeom::Rect {
                        x: 240.0,
                        y: 200.0,
                        w: 480.0,
                        h: 320.0,
                    },
                    fill: Some([0.23, 0.56, 0.96, 1.0]),
                    stroke: Some([0.08, 0.14, 0.24, 1.0]),
                    stroke_width: 6.0,
                },
                VectorShape {
                    id: 2,
                    geom: ShapeGeom::Ellipse {
                        cx: 960.0,
                        cy: 540.0,
                        rx: 210.0,
                        ry: 210.0,
                    },
                    fill: Some([0.96, 0.42, 0.28, 0.92]),
                    stroke: Some([1.0, 1.0, 1.0, 1.0]),
                    stroke_width: 8.0,
                },
                VectorShape {
                    id: 3,
                    geom: ShapeGeom::Star {
                        cx: 1440.0,
                        cy: 520.0,
                        outer_r: 210.0,
                        inner_r: 92.0,
                        spikes: 5,
                    },
                    fill: Some([0.98, 0.78, 0.22, 1.0]),
                    stroke: Some([0.16, 0.12, 0.04, 1.0]),
                    stroke_width: 6.0,
                },
            ],
            selected: Some(1),
            tool: VectorTool::Pencil,
            fill_enabled: true,
            fill_color: [0.34, 0.70, 1.0, 0.90],
            stroke_enabled: true,
            stroke_color: [0.10, 0.12, 0.16, 1.0],
            stroke_width: 6.0,
            viewport: Viewport::default(),
            hover_world: None,
            mesh_dirty: true,
            next_id: 4,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            drag_start: None,
            drag_current: None,
            pen_points: Vec::new(),
            pencil_points: Vec::new(),
            last_hand_screen: None,
        };
        doc.mesh_dirty = true;
        doc
    }

    fn push_undo(&mut self) {
        if self.undo_stack.len() >= 40 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.shapes.clone());
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) -> bool {
        if let Some(prev) = self.undo_stack.pop() {
            let cur = std::mem::replace(&mut self.shapes, prev);
            self.redo_stack.push(cur);
            self.selected = None;
            self.mesh_dirty = true;
            return true;
        }
        false
    }

    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo_stack.pop() {
            let cur = std::mem::replace(&mut self.shapes, next);
            self.undo_stack.push(cur);
            self.selected = None;
            self.mesh_dirty = true;
            return true;
        }
        false
    }

    pub fn delete_selected(&mut self) {
        if let Some(idx) = self.selected {
            if idx < self.shapes.len() {
                self.push_undo();
                self.shapes.remove(idx);
                self.selected = None;
                self.mesh_dirty = true;
            }
        }
    }

    pub fn screen_to_world(&self, sx: f32, sy: f32, sw: f32, sh: f32) -> [f32; 2] {
        let cx = sx - sw * 0.5 - self.viewport.pan_x;
        let cy = sy - sh * 0.5 - self.viewport.pan_y;
        let c = (-self.viewport.rotation_rad).cos();
        let s = (-self.viewport.rotation_rad).sin();
        let rx = cx * c - cy * s;
        let ry = cx * s + cy * c;
        let inv = 1.0 / self.viewport.zoom.max(0.05);
        [rx * inv + self.artboard_w * 0.5, ry * inv + self.artboard_h * 0.5]
    }

    pub fn apply_pan_zoom_rotate(&mut self, dx: f32, dy: f32, scale: f32, d_rot: f32) {
        if !self.viewport.lock_frame {
            self.viewport.pan_x += dx;
            self.viewport.pan_y += dy;
        }
        if !self.viewport.lock_zoom {
            self.viewport.zoom = (self.viewport.zoom * scale).clamp(0.1, 64.0);
        }
        if !self.viewport.lock_rotation {
            self.viewport.rotation_rad += d_rot;
        }
    }

    pub fn reset_viewport(&mut self, sw: f32, sh: f32) {
        let fw = (sw * 0.88) / self.artboard_w;
        let fh = (sh * 0.88) / self.artboard_h;
        self.viewport.pan_x = 0.0;
        self.viewport.pan_y = 0.0;
        self.viewport.zoom = fw.min(fh).clamp(0.15, 4.0);
        self.viewport.rotation_rad = 0.0;
    }

    pub fn handle_pointer(&mut self, action: i32, sx: f32, sy: f32, buttons: i32, sw: f32, sh: f32) -> bool {
        let world = self.screen_to_world(sx, sy, sw, sh);
        if action == 3 {
            self.hover_world = Some(world);
            self.mesh_dirty = true;
            return true;
        }
        if action == 4 {
            self.hover_world = None;
            self.mesh_dirty = true;
            return true;
        }
        self.hover_world = if action == 2 { None } else { Some(world) };

        if self.tool == VectorTool::Hand {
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

        // Barrel button commits open Pen path cleanly
        if self.tool == VectorTool::Pen && (buttons & 1) != 0 && action == 0 && self.pen_points.len() >= 2 {
            self.commit_pen_path(true);
            return true;
        }

        match self.tool {
            VectorTool::Select => match action {
                0 => {
                    self.selected = self.hit_test(world);
                    self.drag_start = Some(world);
                    self.drag_current = Some(world);
                    if self.selected.is_some() {
                        self.push_undo();
                    }
                    self.mesh_dirty = true;
                }
                1 => {
                    if let (Some(idx), Some(prev)) = (self.selected, self.drag_current) {
                        if let Some(sh) = self.shapes.get_mut(idx) {
                            sh.translate(world[0] - prev[0], world[1] - prev[1]);
                            self.mesh_dirty = true;
                        }
                    }
                    self.drag_current = Some(world);
                }
                _ => {
                    self.drag_start = None;
                    self.drag_current = None;
                }
            },
            VectorTool::Pen => {
                if action == 0 {
                    // Close path if tapping near start point
                    if let Some(first) = self.pen_points.first() {
                        if self.pen_points.len() >= 3
                            && (first[0] - world[0]).hypot(first[1] - world[1]) < 24.0 / self.viewport.zoom.max(0.2)
                        {
                            self.commit_pen_path(true);
                            return true;
                        }
                    }
                    self.pen_points.push(world);
                    self.mesh_dirty = true;
                }
            }
            VectorTool::Pencil => match action {
                0 => {
                    self.pencil_points.clear();
                    self.pencil_points.push(world);
                    self.mesh_dirty = true;
                }
                1 => {
                    if let Some(last) = self.pencil_points.last() {
                        if (last[0] - world[0]).hypot(last[1] - world[1]) >= 2.5 {
                            self.pencil_points.push(world);
                            self.mesh_dirty = true;
                        }
                    }
                }
                _ => {
                    if self.pencil_points.len() >= 2 {
                        let simplified = rdp_simplify(&self.pencil_points, 2.2);
                        self.push_undo();
                        let id = self.next_id;
                        self.next_id += 1;
                        self.shapes.push(VectorShape {
                            id,
                            geom: ShapeGeom::Polyline {
                                pts: simplified,
                                closed: false,
                            },
                            fill: None,
                            stroke: Some(self.stroke_color),
                            stroke_width: self.stroke_width,
                        });
                        self.selected = Some(self.shapes.len() - 1);
                    }
                    self.pencil_points.clear();
                    self.mesh_dirty = true;
                }
            },
            VectorTool::Rect | VectorTool::Ellipse | VectorTool::Star => match action {
                0 => {
                    self.drag_start = Some(world);
                    self.drag_current = Some(world);
                    self.mesh_dirty = true;
                }
                1 => {
                    self.drag_current = Some(world);
                    self.mesh_dirty = true;
                }
                _ => {
                    if let (Some(a), Some(b)) = (self.drag_start.take(), self.drag_current.take()) {
                        if let Some(geom) = self.make_drag_geom(a, b) {
                            self.push_undo();
                            let id = self.next_id;
                            self.next_id += 1;
                            self.shapes.push(VectorShape {
                                id,
                                geom,
                                fill: if self.fill_enabled { Some(self.fill_color) } else { None },
                                stroke: if self.stroke_enabled { Some(self.stroke_color) } else { None },
                                stroke_width: self.stroke_width,
                            });
                            self.selected = Some(self.shapes.len() - 1);
                        }
                    }
                    self.mesh_dirty = true;
                }
            },
            VectorTool::Hand => {}
        }
        true
    }

    pub fn commit_pen_path(&mut self, closed: bool) {
        if self.pen_points.len() >= 2 {
            self.push_undo();
            let id = self.next_id;
            self.next_id += 1;
            let pts = std::mem::take(&mut self.pen_points);
            self.shapes.push(VectorShape {
                id,
                geom: ShapeGeom::Polyline { pts, closed },
                fill: if closed && self.fill_enabled { Some(self.fill_color) } else { None },
                stroke: if self.stroke_enabled { Some(self.stroke_color) } else { None },
                stroke_width: self.stroke_width,
            });
            self.selected = Some(self.shapes.len() - 1);
            self.mesh_dirty = true;
        }
    }

    fn make_drag_geom(&self, a: [f32; 2], b: [f32; 2]) -> Option<ShapeGeom> {
        let w = (b[0] - a[0]).abs();
        let h = (b[1] - a[1]).abs();
        if w < 4.0 && h < 4.0 {
            return None;
        }
        match self.tool {
            VectorTool::Rect => Some(ShapeGeom::Rect {
                x: a[0].min(b[0]),
                y: a[1].min(b[1]),
                w,
                h,
            }),
            VectorTool::Ellipse => Some(ShapeGeom::Ellipse {
                cx: (a[0] + b[0]) * 0.5,
                cy: (a[1] + b[1]) * 0.5,
                rx: (w * 0.5).max(2.0),
                ry: (h * 0.5).max(2.0),
            }),
            VectorTool::Star => {
                let r = (b[0] - a[0]).hypot(b[1] - a[1]).max(6.0);
                Some(ShapeGeom::Star {
                    cx: a[0],
                    cy: a[1],
                    outer_r: r,
                    inner_r: r * 0.44,
                    spikes: 5,
                })
            }
            _ => None,
        }
    }

    fn hit_test(&self, pt: [f32; 2]) -> Option<usize> {
        for (i, s) in self.shapes.iter().enumerate().rev() {
            let [x0, y0, x1, y1] = s.bounds();
            let pad = (s.stroke_width * 0.5).max(12.0);
            if pt[0] >= x0 - pad && pt[0] <= x1 + pad && pt[1] >= y0 - pad && pt[1] <= y1 + pad {
                return Some(i);
            }
        }
        None
    }

    /// Tessellate entire artboard + vector shapes + selection gizmos + S Pen hover cursor with Lyon.
    pub fn tessellate(&self, tolerance: f32) -> (Vec<VecVertex>, Vec<u32>) {
        let mut buffers: VertexBuffers<VecVertex, u32> = VertexBuffers::new();
        let mut fill_tess = FillTessellator::new();
        let mut stroke_tess = StrokeTessellator::new();

        // 1. Crisp Artboard background
        let art_shape = VectorShape {
            id: 0,
            geom: ShapeGeom::Rect {
                x: 0.0,
                y: 0.0,
                w: self.artboard_w,
                h: self.artboard_h,
            },
            fill: Some([0.97, 0.97, 0.98, 1.0]),
            stroke: Some([0.25, 0.28, 0.35, 1.0]),
            stroke_width: 2.0 / self.viewport.zoom.max(0.25),
        };
        tess_shape(&art_shape, tolerance, &mut fill_tess, &mut stroke_tess, &mut buffers);

        // 2. All committed vector shapes
        for sh in &self.shapes {
            tess_shape(sh, tolerance, &mut fill_tess, &mut stroke_tess, &mut buffers);
        }

        // 3. Live drag preview shape
        if let (Some(a), Some(b)) = (self.drag_start, self.drag_current) {
            if let Some(geom) = self.make_drag_geom(a, b) {
                let preview = VectorShape {
                    id: 0,
                    geom,
                    fill: if self.fill_enabled {
                        Some([self.fill_color[0], self.fill_color[1], self.fill_color[2], self.fill_color[3] * 0.65])
                    } else {
                        None
                    },
                    stroke: Some([0.25, 0.72, 1.0, 0.95]),
                    stroke_width: self.stroke_width.max(2.0),
                };
                tess_shape(&preview, tolerance, &mut fill_tess, &mut stroke_tess, &mut buffers);
            }
        }

        // 4. Live Pen / Pencil stroke preview
        if self.pencil_points.len() >= 2 {
            let p = VectorShape {
                id: 0,
                geom: ShapeGeom::Polyline {
                    pts: self.pencil_points.clone(),
                    closed: false,
                },
                fill: None,
                stroke: Some(self.stroke_color),
                stroke_width: self.stroke_width,
            };
            tess_shape(&p, tolerance, &mut fill_tess, &mut stroke_tess, &mut buffers);
        }
        if !self.pen_points.is_empty() {
            let mut pts = self.pen_points.clone();
            if let Some(hw) = self.hover_world {
                pts.push(hw);
            }
            if pts.len() >= 2 {
                let p = VectorShape {
                    id: 0,
                    geom: ShapeGeom::Polyline { pts, closed: false },
                    fill: None,
                    stroke: Some([0.22, 0.78, 1.0, 0.95]),
                    stroke_width: (2.5 / self.viewport.zoom.max(0.25)).clamp(0.5, 8.0),
                };
                tess_shape(&p, tolerance, &mut fill_tess, &mut stroke_tess, &mut buffers);
            }
        }

        // 5. Selection bounding box & corner handles
        if let Some(idx) = self.selected {
            if let Some(sh) = self.shapes.get(idx) {
                let [x0, y0, x1, y1] = sh.bounds();
                let inv_z = (1.0 / self.viewport.zoom.max(0.2)).clamp(0.2, 12.0);
                let sel_box = VectorShape {
                    id: 0,
                    geom: ShapeGeom::Rect {
                        x: x0 - 4.0 * inv_z,
                        y: y0 - 4.0 * inv_z,
                        w: (x1 - x0) + 8.0 * inv_z,
                        h: (y1 - y0) + 8.0 * inv_z,
                    },
                    fill: None,
                    stroke: Some([0.22, 0.72, 1.0, 1.0]),
                    stroke_width: 2.0 * inv_z,
                };
                tess_shape(&sel_box, tolerance, &mut fill_tess, &mut stroke_tess, &mut buffers);
            }
        }

        // 6. S Pen Hover precision reticle
        if let Some(hw) = self.hover_world {
            let r = (7.0 / self.viewport.zoom.max(0.2)).clamp(1.0, 40.0);
            let reticle = VectorShape {
                id: 0,
                geom: ShapeGeom::Ellipse {
                    cx: hw[0],
                    cy: hw[1],
                    rx: r,
                    ry: r,
                },
                fill: None,
                stroke: Some([0.30, 0.85, 1.0, 0.9]),
                stroke_width: (2.0 / self.viewport.zoom.max(0.2)).clamp(0.3, 8.0),
            };
            tess_shape(&reticle, tolerance, &mut fill_tess, &mut stroke_tess, &mut buffers);
        }

        (buffers.vertices, buffers.indices)
    }

    pub fn export_svg_string(&self) -> String {
        let mut svg = format!(
            r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {} {}">
  <rect width="100%" height="100%" fill="#f7f7fa"/>
"##,
            self.artboard_w, self.artboard_h, self.artboard_w, self.artboard_h
        );
        for sh in &self.shapes {
            let fill = sh.fill.map(rgba_hex).unwrap_or_else(|| "none".to_string());
            let stroke = sh.stroke.map(rgba_hex).unwrap_or_else(|| "none".to_string());
            let sw = sh.stroke_width;
            match &sh.geom {
                ShapeGeom::Rect { x, y, w, h } => {
                    svg.push_str(&format!(
                        "  <rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw:.2}\"/>\n"
                    ));
                }
                ShapeGeom::Ellipse { cx, cy, rx, ry } => {
                    svg.push_str(&format!(
                        "  <ellipse cx=\"{cx:.2}\" cy=\"{cy:.2}\" rx=\"{rx:.2}\" ry=\"{ry:.2}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw:.2}\"/>\n"
                    ));
                }
                ShapeGeom::Star {
                    cx,
                    cy,
                    outer_r,
                    inner_r,
                    spikes,
                } => {
                    let n = (*spikes).max(3) * 2;
                    let mut pts = String::new();
                    for i in 0..n {
                        let a = (i as f32 / n as f32) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                        let r = if i % 2 == 0 { *outer_r } else { *inner_r };
                        pts.push_str(&format!("{:.2},{:.2} ", cx + a.cos() * r, cy + a.sin() * r));
                    }
                    svg.push_str(&format!(
                        "  <polygon points=\"{}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw:.2}\"/>\n",
                        pts.trim()
                    ));
                }
                ShapeGeom::Polyline { pts, closed } => {
                    if pts.len() >= 2 {
                        let mut d = format!("M {:.2} {:.2}", pts[0][0], pts[0][1]);
                        for p in &pts[1..] {
                            d.push_str(&format!(" L {:.2} {:.2}", p[0], p[1]));
                        }
                        if *closed {
                            d.push_str(" Z");
                        }
                        svg.push_str(&format!(
                            "  <path d=\"{d}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>\n"
                        ));
                    }
                }
            }
        }
        svg.push_str("</svg>\n");
        svg
    }
}

fn tess_shape(
    sh: &VectorShape,
    tolerance: f32,
    fill_tess: &mut FillTessellator,
    stroke_tess: &mut StrokeTessellator,
    buffers: &mut VertexBuffers<VecVertex, u32>,
) {
    let path = sh.to_lyon_path();
    if let Some(fill_col) = sh.fill {
        let _ = fill_tess.tessellate_path(
            &path,
            &FillOptions::tolerance(tolerance),
            &mut BuffersBuilder::new(buffers, |v: FillVertex| {
                let p: Point = v.position();
                VecVertex {
                    pos: [p.x, p.y],
                    color: fill_col,
                }
            }),
        );
    }
    if let Some(stroke_col) = sh.stroke {
        if sh.stroke_width > 0.05 {
            let _ = stroke_tess.tessellate_path(
                &path,
                &StrokeOptions::tolerance(tolerance).with_line_width(sh.stroke_width),
                &mut BuffersBuilder::new(buffers, |v: StrokeVertex| {
                    let p: Point = v.position();
                    VecVertex {
                        pos: [p.x, p.y],
                        color: stroke_col,
                    }
                }),
            );
        }
    }
}

fn rgba_hex(c: [f32; 4]) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        (c[0] * 255.0).clamp(0.0, 255.0) as u8,
        (c[1] * 255.0).clamp(0.0, 255.0) as u8,
        (c[2] * 255.0).clamp(0.0, 255.0) as u8
    )
}

/// Ramer-Douglas-Peucker polyline simplification for silky S Pen freehand vector curves.
fn rdp_simplify(pts: &[[f32; 2]], eps: f32) -> Vec<[f32; 2]> {
    if pts.len() <= 2 {
        return pts.to_vec();
    }
    let a = pts[0];
    let b = pts[pts.len() - 1];
    let mut max_d = 0.0f32;
    let mut idx = 0usize;
    let abx = b[0] - a[0];
    let aby = b[1] - a[1];
    let len2 = abx * abx + aby * aby;
    for (i, p) in pts.iter().enumerate().skip(1).take(pts.len() - 2) {
        let d = if len2 < 1e-6 {
            (p[0] - a[0]).hypot(p[1] - a[1])
        } else {
            ((p[0] - a[0]) * aby - (p[1] - a[1]) * abx).abs() / len2.sqrt()
        };
        if d > max_d {
            max_d = d;
            idx = i;
        }
    }
    if max_d > eps {
        let mut left = rdp_simplify(&pts[..=idx], eps);
        let right = rdp_simplify(&pts[idx..], eps);
        left.pop();
        left.extend(right);
        left
    } else {
        vec![a, b]
    }
}
