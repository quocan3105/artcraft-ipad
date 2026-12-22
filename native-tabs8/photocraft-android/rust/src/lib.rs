pub mod engine;
pub mod jni_bridge;
pub mod thermal;
pub mod vulkan_renderer;

#[cfg(test)]
mod tests {
    use crate::engine::{BlendMode, PhotoDocument, ToolKind};
    use crate::thermal::{PowerProfile, ThermalGovernor, ThermalTier};

    #[test]
    fn thermal_governor_steps_down_for_tab_s8() {
        let mut g = ThermalGovernor::default();
        assert_eq!(g.target_fps(), 120);
        assert_eq!(g.worker_thread_budget(), 6);

        g.update_android_thermal(2, 0.65);
        assert_eq!(g.tier, ThermalTier::Warm);
        assert_eq!(g.target_fps(), 90);
        assert_eq!(g.worker_thread_budget(), 4);

        g.update_android_thermal(3, 0.88);
        assert_eq!(g.tier, ThermalTier::Hot);
        assert_eq!(g.target_fps(), 60);
        assert!(g.canvas_render_scale() < 0.8);

        g.profile = PowerProfile::Eco;
        assert_eq!(g.worker_thread_budget(), 2);
    }

    #[test]
    fn brush_stroke_undo_redo_and_png_roundtrip() {
        let mut doc = PhotoDocument::new(256, 256);
        doc.reset_viewport(512.0, 512.0);
        doc.brush.tool = ToolKind::Brush;
        doc.brush.color = [220, 40, 60, 255];
        doc.brush.size_px = 20.0;

        doc.handle_pointer(0, 256.0, 256.0, 0.9, 0.2, 0.0, 0, 1.0, 512.0, 512.0);
        doc.handle_pointer(1, 300.0, 280.0, 0.8, 0.2, 0.0, 0, 5.0, 512.0, 512.0);
        doc.handle_pointer(2, 300.0, 280.0, 0.0, 0.0, 0.0, 0, 9.0, 512.0, 512.0);

        assert!(doc.can_undo());
        assert!(doc.dirty_rect.valid);
        let center_idx = ((128 * 256 + 128) * 4) as usize;
        assert!(doc.layers[1].pixels[center_idx + 3] > 100);

        let png = doc.export_png_bytes().expect("PNG export");
        assert!(png.len() > 100);

        assert!(doc.undo());
        assert_eq!(doc.layers[1].pixels[center_idx + 3], 0);
        assert!(doc.redo());
        assert!(doc.layers[1].pixels[center_idx + 3] > 100);

        doc.set_layer_blend(1, BlendMode::Multiply);
        assert_eq!(doc.layers[1].blend, BlendMode::Multiply);
    }
}
