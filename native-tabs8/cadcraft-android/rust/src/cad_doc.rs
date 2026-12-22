use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct LineVertex {
    pub pos: [f32; 2],
    pub color: [f32; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum CadTool {
    Line = 0,
    Polyline = 1,
    Circle = 2,
    Rect = 3,
    Measure = 4,
    Erase = 5,
    Pan = 6,
}

impl CadTool {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Line,
            1 => Self::Polyline,
            2 => Self::Circle,
            3 => Self::Rect,
            4 => Self::Measure,
            5 => Self::Erase,
            _ => Self::Pan,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CadLayer {
    pub name: String,
    pub visible: bool,
    pub color: [f32; 4],
    pub aci: u16,
}

#[derive(Debug, Clone)]
pub enum CadEntity {
    Line { a: [f32; 2], b: [f32; 2], layer: usize },
    Circle { center: [f32; 2], radius: f32, layer: usize },
    Rect { a: [f32; 2], b: [f32; 2], layer: usize },
}

impl CadEntity {
    pub fn layer(&self) -> usize {
        match self {
            Self::Line { layer, .. } | Self::Circle { layer, .. } | Self::Rect { layer, .. } => *layer,
        }
    }

    pub fn snap_points(&self, out: &mut Vec<([f32; 2], u8)>) {
        // 0=Endpoint, 1=Midpoint, 2=Center
        match self {
            Self::Line { a, b, .. } => {
                out.push((*a, 0));
                out.push((*b, 0));
                out.push(([0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])], 1));
            }
            Self::Circle { center, radius, .. } => {
                out.push((*center, 2));
                out.push(([center[0] + *radius, center[1]], 0));
                out.push(([center[0] - *radius, center[1]], 0));
                out.push(([center[0], center[1] + *radius], 0));
                out.push(([center[0], center[1] - *radius], 0));
            }
            Self::Rect { a, b, .. } => {
                let c0 = *a;
                let c1 = [b[0], a[1]];
                let c2 = *b;
                let c3 = [a[0], b[1]];
                out.push((c0, 0));
                out.push((c1, 0));
                out.push((c2, 0));
                out.push((c3, 0));
                out.push(([0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])], 2));
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Viewport {
    pub pan_x: f32, // world origin screen offset in px
    pub pan_y: f32,
    pub scale: f32, // px per mm
    pub lock_zoom: bool,
    pub lock_frame: bool,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            pan_x: 0.0,
            pan_y: 0.0,
            scale: 4.0,
            lock_zoom: false,
            lock_frame: false,
        }
    }
}

pub struct CadDocument {
    pub layers: Vec<CadLayer>,
    pub active_layer: usize,
    pub entities: Vec<CadEntity>,
    pub tool: CadTool,
    pub osnap: bool,
    pub ortho: bool,
    pub grid_snap: bool,
    pub grid_step_mm: f32,
    pub viewport: Viewport,
    pub cursor_world: [f32; 2],
    pub cursor_active: bool,
    pub active_snap: Option<([f32; 2], u8)>,
    pub status_msg: String,
    pub geom_dirty: bool,
    anchor: Option<[f32; 2]>,
    undo_stack: Vec<Vec<CadEntity>>,
    redo_stack: Vec<Vec<CadEntity>>,
    last_pan_screen: Option<(f32, f32)>,
}

impl CadDocument {
    pub fn new() -> Self {
        let layers = vec![
            CadLayer { name: "0-Outline".into(), visible: true, color: [0.92, 0.95, 0.98, 1.0], aci: 7 },
            CadLayer { name: "Walls".into(), visible: true, color: [0.32, 0.86, 0.98, 1.0], aci: 4 },
            CadLayer { name: "Centerlines".into(), visible: true, color: [0.98, 0.42, 0.42, 1.0], aci: 1 },
            CadLayer { name: "Dimensions".into(), visible: true, color: [0.46, 0.94, 0.56, 1.0], aci: 3 },
        ];
        // Clean starter mechanical flange plate blueprint (mm units)
        let entities = vec![
            CadEntity::Rect { a: [-80.0, -50.0], b: [80.0, 50.0], layer: 1 },
            CadEntity::Circle { center: [0.0, 0.0], radius: 26.0, layer: 0 },
            CadEntity::Circle { center: [-55.0, -28.0], radius: 7.0, layer: 0 },
            CadEntity::Circle { center: [55.0, -28.0], radius: 7.0, layer: 0 },
            CadEntity::Circle { center: [55.0, 28.0], radius: 7.0, layer: 0 },
            CadEntity::Circle { center: [-55.0, 28.0], radius: 7.0, layer: 0 },
            CadEntity::Line { a: [-95.0, 0.0], b: [95.0, 0.0], layer: 2 },
            CadEntity::Line { a: [0.0, -65.0], b: [0.0, 65.0], layer: 2 },
        ];
        Self {
            layers,
            active_layer: 0,
            entities,
            tool: CadTool::Line,
            osnap: true,
            ortho: false,
            grid_snap: true,
            grid_step_mm: 5.0,
            viewport: Viewport::default(),
            cursor_world: [0.0, 0.0],
            cursor_active: false,
            active_snap: None,
            status_msg: "Ready — LINE (tap start point or type command e.g. L 0,0 100,0)".into(),
            geom_dirty: true,
            anchor: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            last_pan_screen: None,
        }
    }

    fn push_undo(&mut self) {
        if self.undo_stack.len() >= 50 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.entities.clone());
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) -> bool {
        if let Some(prev) = self.undo_stack.pop() {
            let cur = std::mem::replace(&mut self.entities, prev);
            self.redo_stack.push(cur);
            self.anchor = None;
            self.status_msg = "Undo".into();
            self.geom_dirty = true;
            return true;
        }
        false
    }

    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo_stack.pop() {
            let cur = std::mem::replace(&mut self.entities, next);
            self.undo_stack.push(cur);
            self.status_msg = "Redo".into();
            self.geom_dirty = true;
            return true;
        }
        false
    }

    pub fn screen_to_world(&self, sx: f32, sy: f32, sw: f32, sh: f32) -> [f32; 2] {
        let wx = (sx - sw * 0.5 - self.viewport.pan_x) / self.viewport.scale.max(0.05);
        // CAD Y-up coordinate system!
        let wy = -(sy - sh * 0.5 - self.viewport.pan_y) / self.viewport.scale.max(0.05);
        [wx, wy]
    }

    pub fn snap_world(&mut self, raw: [f32; 2]) -> [f32; 2] {
        let mut p = raw;
        self.active_snap = None;

        if self.osnap {
            let tol = 18.0 / self.viewport.scale.max(0.1);
            let mut best_d = tol;
            let mut pts = Vec::new();
            for e in &self.entities {
                if self.layers.get(e.layer()).map(|l| l.visible).unwrap_or(true) {
                    e.snap_points(&mut pts);
                }
            }
            for (sp, kind) in pts {
                let d = (sp[0] - raw[0]).hypot(sp[1] - raw[1]);
                if d < best_d {
                    best_d = d;
                    p = sp;
                    self.active_snap = Some((sp, kind));
                }
            }
        }

        if self.active_snap.is_none() && self.grid_snap && self.grid_step_mm > 0.01 {
            p[0] = (p[0] / self.grid_step_mm).round() * self.grid_step_mm;
            p[1] = (p[1] / self.grid_step_mm).round() * self.grid_step_mm;
        }

        if self.ortho {
            if let Some(a) = self.anchor {
                if (p[0] - a[0]).abs() >= (p[1] - a[1]).abs() {
                    p[1] = a[1];
                } else {
                    p[0] = a[0];
                }
            }
        }
        p
    }

    pub fn apply_pan_zoom(&mut self, dx: f32, dy: f32, scale_factor: f32) {
        if !self.viewport.lock_frame {
            self.viewport.pan_x += dx;
            self.viewport.pan_y += dy;
        }
        if !self.viewport.lock_zoom {
            self.viewport.scale = (self.viewport.scale * scale_factor).clamp(0.15, 250.0);
        }
        self.geom_dirty = true;
    }

    pub fn zoom_extents(&mut self, sw: f32, sh: f32) {
        self.viewport.pan_x = 0.0;
        self.viewport.pan_y = 0.0;
        self.viewport.scale = (sw.min(sh) / 240.0).clamp(1.0, 20.0);
        self.status_msg = "Zoom Extents".into();
        self.geom_dirty = true;
    }

    pub fn handle_pointer(&mut self, action: i32, sx: f32, sy: f32, buttons: i32, sw: f32, sh: f32) -> bool {
        let raw_w = self.screen_to_world(sx, sy, sw, sh);
        if action == 4 {
            self.cursor_active = false;
            self.geom_dirty = true;
            return true;
        }
        if action == 3 {
            self.cursor_active = true;
            self.cursor_world = self.snap_world(raw_w);
            self.geom_dirty = true;
            return true;
        }

        // S Pen barrel button cancels active chain cleanly
        if (buttons & 1) != 0 && action == 0 {
            self.anchor = None;
            self.status_msg = "Command finished (S Pen barrel)".into();
            self.geom_dirty = true;
            return true;
        }

        if self.tool == CadTool::Pan {
            match action {
                0 => self.last_pan_screen = Some((sx, sy)),
                1 => {
                    if let Some((lx, ly)) = self.last_pan_screen {
                        self.apply_pan_zoom(sx - lx, sy - ly, 1.0);
                    }
                    self.last_pan_screen = Some((sx, sy));
                }
                _ => self.last_pan_screen = None,
            }
            return true;
        }

        let snapped = self.snap_world(raw_w);
        self.cursor_world = snapped;
        self.cursor_active = action != 2;

        if action == 0 {
            match self.tool {
                CadTool::Line => {
                    if let Some(a) = self.anchor.take() {
                        self.push_undo();
                        let dist = (snapped[0] - a[0]).hypot(snapped[1] - a[1]);
                        self.entities.push(CadEntity::Line {
                            a,
                            b: snapped,
                            layer: self.active_layer,
                        });
                        self.status_msg = format!("LINE added: L = {dist:.2} mm");
                    } else {
                        self.anchor = Some(snapped);
                        self.status_msg = format!("LINE start ({:.1}, {:.1}) — tap endpoint", snapped[0], snapped[1]);
                    }
                }
                CadTool::Polyline => {
                    if let Some(a) = self.anchor {
                        self.push_undo();
                        self.entities.push(CadEntity::Line {
                            a,
                            b: snapped,
                            layer: self.active_layer,
                        });
                        self.anchor = Some(snapped);
                        self.status_msg = format!("PLINE next ({:.1}, {:.1}) — barrel btn to end", snapped[0], snapped[1]);
                    } else {
                        self.anchor = Some(snapped);
                        self.status_msg = format!("PLINE start ({:.1}, {:.1})", snapped[0], snapped[1]);
                    }
                }
                CadTool::Circle => {
                    if let Some(c) = self.anchor.take() {
                        let r = (snapped[0] - c[0]).hypot(snapped[1] - c[1]).max(0.5);
                        self.push_undo();
                        self.entities.push(CadEntity::Circle {
                            center: c,
                            radius: r,
                            layer: self.active_layer,
                        });
                        self.status_msg = format!("CIRCLE R = {r:.2} mm (Ø {:.2})", r * 2.0);
                    } else {
                        self.anchor = Some(snapped);
                        self.status_msg = format!("CIRCLE center ({:.1}, {:.1}) — tap radius", snapped[0], snapped[1]);
                    }
                }
                CadTool::Rect => {
                    if let Some(a) = self.anchor.take() {
                        self.push_undo();
                        self.entities.push(CadEntity::Rect {
                            a,
                            b: snapped,
                            layer: self.active_layer,
                        });
                        self.status_msg = format!(
                            "RECT {:.1} × {:.1} mm",
                            (snapped[0] - a[0]).abs(),
                            (snapped[1] - a[1]).abs()
                        );
                    } else {
                        self.anchor = Some(snapped);
                        self.status_msg = format!("RECT corner 1 ({:.1}, {:.1})", snapped[0], snapped[1]);
                    }
                }
                CadTool::Measure => {
                    if let Some(a) = self.anchor.take() {
                        let dx = snapped[0] - a[0];
                        let dy = snapped[1] - a[1];
                        let dist = dx.hypot(dy);
                        let ang = dy.atan2(dx).to_degrees();
                        self.status_msg = format!("DIST = {dist:.2} mm | ΔX={dx:.1}, ΔY={dy:.1}, ∠={ang:.1}°");
                    } else {
                        self.anchor = Some(snapped);
                        self.status_msg = format!("MEASURE p1 ({:.1}, {:.1}) — tap p2", snapped[0], snapped[1]);
                    }
                }
                CadTool::Erase => {
                    let tol = 16.0 / self.viewport.scale.max(0.1);
                    let mut best: Option<(usize, f32)> = None;
                    for (i, e) in self.entities.iter().enumerate() {
                        let d = entity_distance(e, raw_w);
                        if d < tol && best.map(|b| d < b.1).unwrap_or(true) {
                            best = Some((i, d));
                        }
                    }
                    if let Some((idx, _)) = best {
                        self.push_undo();
                        self.entities.remove(idx);
                        self.status_msg = "Erased 1 entity".into();
                    }
                }
                CadTool::Pan => {}
            }
            self.geom_dirty = true;
        } else if action == 1 {
            self.geom_dirty = true;
        }
        true
    }

    /// Execute AutoCAD-style keyboard commands from Book Cover Keyboard / DeX or quick chips.
    pub fn execute_command(&mut self, raw: &str, sw: f32, sh: f32) -> String {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            self.anchor = None;
            return "Canceled active command".into();
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        let cmd = parts[0].to_uppercase();
        let msg = match cmd.as_str() {
            "L" | "LINE" => {
                self.tool = CadTool::Line;
                if parts.len() >= 3 {
                    if let (Some(a), Some(b)) = (parse_xy(parts[1]), parse_xy(parts[2])) {
                        self.push_undo();
                        self.entities.push(CadEntity::Line { a, b, layer: self.active_layer });
                        format!("LINE ({:.1},{:.1}) -> ({:.1},{:.1})", a[0], a[1], b[0], b[1])
                    } else {
                        "Tool: LINE (usage: L x1,y1 x2,y2)".into()
                    }
                } else {
                    "Tool: LINE".into()
                }
            }
            "C" | "CIRCLE" => {
                self.tool = CadTool::Circle;
                if parts.len() >= 3 {
                    if let (Some(c), Ok(r)) = (parse_xy(parts[1]), parts[2].parse::<f32>()) {
                        self.push_undo();
                        self.entities.push(CadEntity::Circle {
                            center: c,
                            radius: r.abs().max(0.5),
                            layer: self.active_layer,
                        });
                        format!("CIRCLE ({:.1},{:.1}) R={:.1}", c[0], c[1], r.abs())
                    } else {
                        "Tool: CIRCLE (usage: C cx,cy r)".into()
                    }
                } else {
                    "Tool: CIRCLE".into()
                }
            }
            "REC" | "RECT" => {
                self.tool = CadTool::Rect;
                if parts.len() >= 3 {
                    if let (Some(a), Some(b)) = (parse_xy(parts[1]), parse_xy(parts[2])) {
                        self.push_undo();
                        self.entities.push(CadEntity::Rect { a, b, layer: self.active_layer });
                        format!("RECT ({:.1},{:.1}) -> ({:.1},{:.1})", a[0], a[1], b[0], b[1])
                    } else {
                        "Tool: RECT (usage: REC x1,y1 x2,y2)".into()
                    }
                } else {
                    "Tool: RECT".into()
                }
            }
            "U" | "UNDO" => {
                self.undo();
                "Undo".into()
            }
            "REDO" => {
                self.redo();
                "Redo".into()
            }
            "Z" | "ZOOM" => {
                self.zoom_extents(sw, sh);
                "Zoom Extents".into()
            }
            "ORTHO" => {
                self.ortho = !self.ortho;
                format!("ORTHO {}", if self.ortho { "ON" } else { "OFF" })
            }
            "OSNAP" => {
                self.osnap = !self.osnap;
                format!("OSNAP {}", if self.osnap { "ON" } else { "OFF" })
            }
            "GRID" => {
                self.grid_snap = !self.grid_snap;
                format!("GRID SNAP {}", if self.grid_snap { "ON" } else { "OFF" })
            }
            "CLEAR" => {
                self.push_undo();
                self.entities.clear();
                self.anchor = None;
                "Cleared drawing".into()
            }
            _ => format!("Unknown command: {cmd} (try L, C, REC, U, Z, ORTHO, OSNAP)"),
        };
        self.status_msg = msg.clone();
        self.geom_dirty = true;
        msg
    }

    /// Build GPU LineList vertices for infinite grid, UCS axis, entities, rubber-band preview, OSNAP & S Pen crosshair.
    pub fn build_line_vertices(&self, sw: f32, sh: f32) -> Vec<LineVertex> {
        let mut v = Vec::with_capacity(2048);
        let half_w = sw * 0.5 / self.viewport.scale.max(0.05);
        let half_h = sh * 0.5 / self.viewport.scale.max(0.05);
        let cx = -self.viewport.pan_x / self.viewport.scale.max(0.05);
        let cy = self.viewport.pan_y / self.viewport.scale.max(0.05);
        let min_x = cx - half_w;
        let max_x = cx + half_w;
        let min_y = cy - half_h;
        let max_y = cy + half_h;

        // 1. Adaptive engineering grid
        let mut step = self.grid_step_mm.max(1.0);
        while step * self.viewport.scale < 18.0 {
            step *= 2.0;
        }
        let gx0 = (min_x / step).floor() as i32;
        let gx1 = (max_x / step).ceil() as i32;
        let gy0 = (min_y / step).floor() as i32;
        let gy1 = (max_y / step).ceil() as i32;
        let minor = [0.14, 0.16, 0.20, 1.0];
        let major = [0.20, 0.24, 0.30, 1.0];
        for gx in gx0..=gx1 {
            let x = gx as f32 * step;
            let col = if gx % 5 == 0 { major } else { minor };
            push_seg(&mut v, [x, min_y], [x, max_y], col);
        }
        for gy in gy0..=gy1 {
            let y = gy as f32 * step;
            let col = if gy % 5 == 0 { major } else { minor };
            push_seg(&mut v, [min_x, y], [max_x, y], col);
        }

        // 2. Origin UCS X (red) and Y (green) axes
        push_seg(&mut v, [min_x, 0.0], [max_x, 0.0], [0.75, 0.25, 0.25, 0.85]);
        push_seg(&mut v, [0.0, min_y], [0.0, max_y], [0.25, 0.75, 0.35, 0.85]);

        // 3. Committed CAD entities
        for e in &self.entities {
            let layer = self.layers.get(e.layer());
            if let Some(l) = layer {
                if !l.visible {
                    continue;
                }
            }
            let col = layer.map(|l| l.color).unwrap_or([0.92, 0.95, 0.98, 1.0]);
            push_entity(&mut v, e, col);
        }

        // 4. Rubber-band live preview from anchor to cursor
        if let Some(a) = self.anchor {
            let b = self.cursor_world;
            let prev_col = [1.0, 0.85, 0.25, 0.95];
            match self.tool {
                CadTool::Line | CadTool::Polyline | CadTool::Measure => {
                    push_seg(&mut v, a, b, prev_col);
                }
                CadTool::Circle => {
                    let r = (b[0] - a[0]).hypot(b[1] - a[1]);
                    push_entity(&mut v, &CadEntity::Circle { center: a, radius: r, layer: 0 }, prev_col);
                    push_seg(&mut v, a, b, [0.7, 0.7, 0.25, 0.7]);
                }
                CadTool::Rect => {
                    push_entity(&mut v, &CadEntity::Rect { a, b, layer: 0 }, prev_col);
                }
                _ => {}
            }
        }

        // 5. OSNAP magnet glyph (square=Endpoint, triangle=Midpoint, diamond=Center)
        if let Some((sp, kind)) = self.active_snap {
            let r = 8.0 / self.viewport.scale.max(0.1);
            let col = [0.25, 1.0, 0.45, 1.0];
            match kind {
                0 => {
                    push_entity(&mut v, &CadEntity::Rect { a: [sp[0] - r, sp[1] - r], b: [sp[0] + r, sp[1] + r], layer: 0 }, col);
                }
                1 => {
                    push_seg(&mut v, [sp[0], sp[1] + r], [sp[0] - r, sp[1] - r], col);
                    push_seg(&mut v, [sp[0] - r, sp[1] - r], [sp[0] + r, sp[1] - r], col);
                    push_seg(&mut v, [sp[0] + r, sp[1] - r], [sp[0], sp[1] + r], col);
                }
                _ => {
                    push_entity(&mut v, &CadEntity::Circle { center: sp, radius: r, layer: 0 }, col);
                }
            }
        }

        // 6. Full-screen S Pen Hover CAD Crosshair
        if self.cursor_active {
            let p = self.cursor_world;
            let ch_col = [0.65, 0.85, 1.0, 0.55];
            push_seg(&mut v, [min_x, p[1]], [max_x, p[1]], ch_col);
            push_seg(&mut v, [p[0], min_y], [p[0], max_y], ch_col);
        }

        v
    }

    pub fn export_dxf_string(&self) -> String {
        let mut dxf = String::from("0\nSECTION\n2\nENTITIES\n");
        for e in &self.entities {
            let lname = self
                .layers
                .get(e.layer())
                .map(|l| l.name.as_str())
                .unwrap_or("0");
            match e {
                CadEntity::Line { a, b, .. } => {
                    dxf.push_str(&format!(
                        "0\nLINE\n8\n{lname}\n10\n{:.4}\n20\n{:.4}\n30\n0.0\n11\n{:.4}\n21\n{:.4}\n31\n0.0\n",
                        a[0], a[1], b[0], b[1]
                    ));
                }
                CadEntity::Circle { center, radius, .. } => {
                    dxf.push_str(&format!(
                        "0\nCIRCLE\n8\n{lname}\n10\n{:.4}\n20\n{:.4}\n30\n0.0\n40\n{:.4}\n",
                        center[0], center[1], radius
                    ));
                }
                CadEntity::Rect { a, b, .. } => {
                    let segs = [
                        (*a, [b[0], a[1]]),
                        ([b[0], a[1]], *b),
                        (*b, [a[0], b[1]]),
                        ([a[0], b[1]], *a),
                    ];
                    for (p0, p1) in segs {
                        dxf.push_str(&format!(
                            "0\nLINE\n8\n{lname}\n10\n{:.4}\n20\n{:.4}\n30\n0.0\n11\n{:.4}\n21\n{:.4}\n31\n0.0\n",
                            p0[0], p0[1], p1[0], p1[1]
                        ));
                    }
                }
            }
        }
        dxf.push_str("0\nENDSEC\n0\nEOF\n");
        dxf
    }

    pub fn import_dxf_string(&mut self, text: &str) -> usize {
        let lines: Vec<&str> = text.lines().map(|l| l.trim()).collect();
        let mut imported = Vec::new();
        let mut i = 0usize;
        while i + 1 < lines.len() {
            if lines[i] == "0" && (lines[i + 1] == "LINE" || lines[i + 1] == "CIRCLE") {
                let kind = lines[i + 1];
                i += 2;
                let (mut x10, mut y20, mut x11, mut y21, mut r40) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
                while i + 1 < lines.len() && lines[i] != "0" {
                    let code = lines[i];
                    let val = lines[i + 1];
                    match code {
                        "10" => x10 = val.parse().unwrap_or(x10),
                        "20" => y20 = val.parse().unwrap_or(y20),
                        "11" => x11 = val.parse().unwrap_or(x11),
                        "21" => y21 = val.parse().unwrap_or(y21),
                        "40" => r40 = val.parse().unwrap_or(r40),
                        _ => {}
                    }
                    i += 2;
                }
                if kind == "LINE" {
                    imported.push(CadEntity::Line { a: [x10, y20], b: [x11, y21], layer: 0 });
                } else if kind == "CIRCLE" && r40 > 0.0 {
                    imported.push(CadEntity::Circle { center: [x10, y20], radius: r40, layer: 0 });
                }
            } else {
                i += 1;
            }
        }
        let count = imported.len();
        if count > 0 {
            self.push_undo();
            self.entities = imported;
            self.status_msg = format!("Imported {count} DXF entities");
            self.geom_dirty = true;
        }
        count
    }

    pub fn layers_json(&self) -> String {
        let mut s = String::from("[");
        for (i, l) in self.layers.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!(
                r#"{{"index":{},"name":"{}","visible":{},"active":{}}}"#,
                i,
                l.name,
                l.visible,
                i == self.active_layer
            ));
        }
        s.push(']');
        s
    }
}

fn push_seg(v: &mut Vec<LineVertex>, a: [f32; 2], b: [f32; 2], color: [f32; 4]) {
    v.push(LineVertex { pos: a, color });
    v.push(LineVertex { pos: b, color });
}

fn push_entity(v: &mut Vec<LineVertex>, e: &CadEntity, col: [f32; 4]) {
    match e {
        CadEntity::Line { a, b, .. } => push_seg(v, *a, *b, col),
        CadEntity::Rect { a, b, .. } => {
            push_seg(v, *a, [b[0], a[1]], col);
            push_seg(v, [b[0], a[1]], *b, col);
            push_seg(v, *b, [a[0], b[1]], col);
            push_seg(v, [a[0], b[1]], *a, col);
        }
        CadEntity::Circle { center, radius, .. } => {
            let segs = 64;
            for i in 0..segs {
                let a0 = (i as f32 / segs as f32) * std::f32::consts::TAU;
                let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
                push_seg(
                    v,
                    [center[0] + a0.cos() * *radius, center[1] + a0.sin() * *radius],
                    [center[0] + a1.cos() * *radius, center[1] + a1.sin() * *radius],
                    col,
                );
            }
        }
    }
}

fn parse_xy(tok: &str) -> Option<[f32; 2]> {
    let (xs, ys) = tok.split_once(',')?;
    Some([xs.parse().ok()?, ys.parse().ok()?])
}

fn entity_distance(e: &CadEntity, p: [f32; 2]) -> f32 {
    match e {
        CadEntity::Line { a, b, .. } => seg_dist(*a, *b, p),
        CadEntity::Circle { center, radius, .. } => {
            ((p[0] - center[0]).hypot(p[1] - center[1]) - *radius).abs()
        }
        CadEntity::Rect { a, b, .. } => {
            let d1 = seg_dist(*a, [b[0], a[1]], p);
            let d2 = seg_dist([b[0], a[1]], *b, p);
            let d3 = seg_dist(*b, [a[0], b[1]], p);
            let d4 = seg_dist([a[0], b[1]], *a, p);
            d1.min(d2).min(d3).min(d4)
        }
    }
}

fn seg_dist(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> f32 {
    let abx = b[0] - a[0];
    let aby = b[1] - a[1];
    let l2 = abx * abx + aby * aby;
    if l2 < 1e-6 {
        return (p[0] - a[0]).hypot(p[1] - a[1]);
    }
    let t = (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / l2).clamp(0.0, 1.0);
    let px = a[0] + abx * t;
    let py = a[1] + aby * t;
    (p[0] - px).hypot(p[1] - py)
}
