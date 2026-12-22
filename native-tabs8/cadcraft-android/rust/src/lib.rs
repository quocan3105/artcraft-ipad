pub mod cad_doc;
pub mod jni_bridge;
pub mod thermal;
pub mod vulkan_renderer;

#[cfg(test)]
mod tests {
    use crate::cad_doc::CadDocument;

    #[test]
    fn cad_commands_osnap_and_dxf_roundtrip() {
        let mut doc = CadDocument::new();
        let before = doc.entities.len();
        doc.execute_command("L 0,0 100,0", 1200.0, 800.0);
        doc.execute_command("C 50,50 25", 1200.0, 800.0);
        assert_eq!(doc.entities.len(), before + 2);

        let dxf = doc.export_dxf_string();
        assert!(dxf.contains("LINE"));
        assert!(dxf.contains("CIRCLE"));

        let mut doc2 = CadDocument::new();
        let imported = doc2.import_dxf_string(&dxf);
        assert!(imported >= 8);
    }
}
