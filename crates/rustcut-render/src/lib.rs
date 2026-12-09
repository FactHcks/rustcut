pub mod engine;
pub mod lut;
pub mod text_raster;
pub mod transform;

pub use engine::{FrameProvider, RenderEngine, RenderError, RgbaFrame, SyntheticFrameProvider};
pub use lut::{Lut3D, LutError};
pub use text_raster::rasterize_text_overlay;
pub use transform::build_inverse_transform_matrix;

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgba};
    use rustcut_core::{
        BlendMode, ClipMask, ColorGrade, MaskShape, Project, Transform2D, TransitionCategory,
        TransitionKind, VfxInstance, VfxKind,
    };

    #[test]
    fn test_headless_gpu_all_60_transitions_and_png_verification() {
        let mut engine = RenderEngine::new_headless().expect("Vulkan headless RenderEngine init");
        eprintln!("RustCut Vulkan GPU: {}", engine.adapter_summary());

        let w = 160u32;
        let h = 90u32;
        let frame_a = RgbaFrame::solid(w, h, [220, 40, 40, 255]); // Vibrant Red
        let frame_b = RgbaFrame::solid(w, h, [30, 120, 235, 255]); // Vibrant Blue

        let mut temp_files = Vec::new();

        // Verify ALL 42 transitions render valid frames at progress=0.0, 0.5, 1.0
        for kind in TransitionKind::ALL {
            let start = engine
                .render_transition_frames(&frame_a, &frame_b, kind, 0.0, 0.0, 1.0, w, h)
                .unwrap_or_else(|e| panic!("Transition {:?} at p=0 failed: {e}", kind));
            let mid = engine
                .render_transition_frames(&frame_a, &frame_b, kind, 0.5, 0.0, 1.0, w, h)
                .unwrap_or_else(|e| panic!("Transition {:?} at p=0.5 failed: {e}", kind));
            let end = engine
                .render_transition_frames(&frame_a, &frame_b, kind, 1.0, 0.0, 1.0, w, h)
                .unwrap_or_else(|e| panic!("Transition {:?} at p=1 failed: {e}", kind));

            let p_start = start.pixel(w / 2, h / 2);
            let p_end = end.pixel(w / 2, h / 2);
            assert!(
                p_start[0] > 200 && p_start[2] < 60,
                "Transition {:?} p=0 center should match A (red), got {:?}",
                kind,
                p_start
            );
            assert!(
                p_end[2] > 200 && p_end[0] < 60,
                "Transition {:?} p=1 center should match B (blue), got {:?}",
                kind,
                p_end
            );
            assert_eq!(mid.data.len(), (w * h * 4) as usize);
            assert!(
                mid.data.iter().skip(3).step_by(4).all(|&a| a == 255),
                "Transition {:?} alpha should remain opaque",
                kind
            );

            // Specific semantic checks
            match kind {
                TransitionKind::DipToBlack => {
                    let c = mid.pixel(w / 2, h / 2);
                    assert!(c[0] < 10 && c[1] < 10 && c[2] < 10, "DipToBlack midpoint should be black, got {:?}", c);
                }
                TransitionKind::DipToWhite => {
                    let c = mid.pixel(w / 2, h / 2);
                    assert!(c[0] > 245 && c[1] > 245 && c[2] > 245, "DipToWhite midpoint should be white, got {:?}", c);
                }
                TransitionKind::CrossDissolve => {
                    let c = mid.pixel(w / 2, h / 2);
                    assert!((c[0] as i32 - 125).abs() < 15 && (c[2] as i32 - 137).abs() < 15);
                }
                _ => {}
            }
        }

        // Write one sample PNG to /tmp for each of the 7 categories and verify PNG readback
        for cat in TransitionCategory::ALL {
            let sample_kind = TransitionKind::by_category(cat)[0];
            let mid = engine
                .render_transition_frames(&frame_a, &frame_b, sample_kind, 0.5, 0.0, 1.0, w, h)
                .unwrap();
            let path = std::env::temp_dir().join(format!(
                "rustcut_gpu_cat_{:?}_{}.png",
                cat,
                sample_kind.shader_id()
            ));
            let img: ImageBuffer<Rgba<u8>, Vec<u8>> =
                ImageBuffer::from_raw(w, h, mid.data.clone()).unwrap();
            img.save(&path).expect("Save PNG to /tmp");

            let reloaded = image::open(&path).expect("Reload PNG").to_rgba8();
            assert_eq!(reloaded.dimensions(), (w, h));
            assert_eq!(reloaded.get_pixel(w / 2, h / 2).0, mid.pixel(w / 2, h / 2));
            temp_files.push(path);
        }

        // Cleanup temporary /tmp PNG files
        for p in temp_files {
            let _ = std::fs::remove_file(p);
        }
    }

    #[test]
    fn test_color_grade_3d_lut_vfx_and_blend_modes() {
        let mut engine = RenderEngine::new_headless().expect("Vulkan RenderEngine");
        let w = 128u32;
        let h = 128u32;

        // 1. Parse a 2x2x2 .cube LUT that swaps Red and Blue channels
        let swap_rb_cube = "\
TITLE \"SwapRB\"
LUT_3D_SIZE 2
0.0 0.0 0.0
0.0 0.0 1.0
0.0 1.0 0.0
0.0 1.0 1.0
1.0 0.0 0.0
1.0 0.0 1.0
1.0 1.0 0.0
1.0 1.0 1.0
";
        let lut = Lut3D::from_cube_str(swap_rb_cube).expect("Parse .cube LUT");
        let red = RgbaFrame::solid(w, h, [255, 0, 0, 255]);
        let grade = ColorGrade {
            lut_intensity: 1.0,
            ..Default::default()
        };
        let graded = engine
            .render_color_grade_frame(&red, &grade, Some(&lut), 0.0)
            .unwrap();
        let px = graded.pixel(w / 2, h / 2);
        assert!(px[2] > 240 && px[0] < 15, "SwapRB LUT should turn red into blue, got {:?}", px);

        // 2. Chroma Key VFX on green screen frame should reduce alpha to ~0
        let green_screen = RgbaFrame::solid(w, h, [0, 217, 38, 255]);
        let ck = VfxInstance::new(VfxKind::ChromaKey);
        let keyed = engine.render_vfx_frame(&green_screen, &ck, 0.0).unwrap();
        assert!(
            keyed.pixel(w / 2, h / 2)[3] < 20,
            "ChromaKey should make green screen transparent, got {:?}",
            keyed.pixel(w / 2, h / 2)
        );

        // 3. Test all 12 VFX execute cleanly
        for kind in VfxKind::ALL {
            let vfx = VfxInstance::new(kind);
            let out = engine.render_vfx_frame(&red, &vfx, 1.25).unwrap();
            assert_eq!(out.data.len(), (w * h * 4) as usize);
        }

        // 4. Test GPU ClipMask (Circle mask reveals fg at center, bg at corner; invert flips it)
        let bg = RgbaFrame::solid(w, h, [20, 40, 220, 255]); // Blue BG
        let fg = RgbaFrame::solid(w, h, [230, 50, 40, 255]); // Red FG
        let mask = ClipMask {
            shape: MaskShape::Circle,
            center: [0.5, 0.5],
            size: [0.25, 0.25],
            rotation_deg: 0.0,
            feather: 0.02,
            invert: false,
        };
        let masked = engine
            .render_composite_masked_frames(&bg, &fg, &Transform2D::default(), &mask)
            .unwrap();
        assert!(masked.pixel(w / 2, h / 2)[0] > 200, "Center inside Circle mask should be FG red");
        assert!(masked.pixel(2, 2)[2] > 200, "Corner outside Circle mask should be BG blue");

        let mut inv_mask = mask;
        inv_mask.invert = true;
        let inv_masked = engine
            .render_composite_masked_frames(&bg, &fg, &Transform2D::default(), &inv_mask)
            .unwrap();
        assert!(inv_masked.pixel(w / 2, h / 2)[2] > 200, "Inverted Circle center should be BG blue");
        assert!(inv_masked.pixel(2, 2)[0] > 200, "Inverted Circle corner should be FG red");

        // 5. Test all 8 Blend Modes execute cleanly & Add brightens
        let bg = RgbaFrame::solid(w, h, [100, 100, 100, 255]);
        let fg = RgbaFrame::solid(w, h, [80, 60, 40, 255]);
        for mode in BlendMode::ALL {
            let tf = Transform2D {
                blend_mode: mode,
                ..Default::default()
            };
            let comp = engine.render_composite_frames(&bg, &fg, &tf).unwrap();
            if mode == BlendMode::Add {
                let p = comp.pixel(w / 2, h / 2);
                assert!((p[0] as i32 - 180).abs() <= 2 && (p[1] as i32 - 160).abs() <= 2);
            }
        }

        // 5. Full multi-track project render including transition + text overlay
        let project = Project::demo_project();
        let mut provider = SyntheticFrameProvider;
        let frame = engine
            .render_project_frame(&project, 1_000_000, 320, 180, &mut provider)
            .unwrap();
        assert_eq!(frame.data.len(), (320 * 180 * 4) as usize);
        let mid_trans = engine
            .render_project_frame(&project, 3_000_000, 320, 180, &mut provider)
            .unwrap();
        assert_eq!(mid_trans.data.len(), (320 * 180 * 4) as usize);
    }
}
