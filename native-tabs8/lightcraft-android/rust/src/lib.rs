pub mod develop;
pub mod jni_bridge;
pub mod thermal;
pub mod vulkan_renderer;

#[cfg(test)]
mod tests {
    use crate::develop::LightcraftDocument;

    #[test]
    fn develop_presets_histogram_and_jpeg_export() {
        let mut doc = LightcraftDocument::new();
        doc.apply_film_preset(1);
        assert_eq!(doc.params.film_preset, 1);
        assert!(doc.hist_r.iter().sum::<u32>() > 0);
        let jpg = doc.export_jpeg_bytes().expect("JPEG export");
        assert!(jpg.len() > 1000);
    }
}
