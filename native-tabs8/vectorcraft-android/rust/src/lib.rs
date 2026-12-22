pub mod jni_bridge;
pub mod thermal;
pub mod vector_doc;
pub mod vulkan_renderer;

#[cfg(test)]
mod tests {
    use crate::vector_doc::{VectorDocument, VectorTool};

    #[test]
    fn lyon_tessellation_and_svg_export() {
        let mut doc = VectorDocument::new();
        doc.tool = VectorTool::Rect;
        doc.handle_pointer(0, 200.0, 200.0, 0, 1200.0, 800.0);
        doc.handle_pointer(1, 500.0, 420.0, 0, 1200.0, 800.0);
        doc.handle_pointer(2, 500.0, 420.0, 0, 1200.0, 800.0);
        assert_eq!(doc.shapes.len(), 4);

        let (verts, idx) = doc.tessellate(0.25);
        assert!(verts.len() > 30);
        assert!(idx.len() > 30);

        let svg = doc.export_svg_string();
        assert!(svg.contains("<svg"));
        assert!(svg.contains("<rect"));
        assert!(svg.contains("<ellipse"));
        assert!(svg.contains("<polygon"));
    }
}
