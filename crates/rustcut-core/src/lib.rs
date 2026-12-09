pub mod capcut;
pub mod easing;
pub mod effects;
pub mod history;
pub mod project_io;
pub mod speed;
pub mod time;
pub mod timeline;
pub mod transitions;

pub use capcut::{import_capcut_draft_file, import_capcut_draft_str, CapCutImportError};
pub use easing::{AnimatableProperty, EasingCurve, Keyframe, KeyframeMap, KeyframeTrack};
pub use effects::{
    AudioSettings, BlendMode, CaptionAnimationStyle, ChromaKeyParams, ClipMask, ColorGrade,
    MaskShape, TextAlignment, TextStyle, Transform2D, VfxInstance, VfxKind,
};
pub use history::CommandHistory;
pub use project_io::{load_project, load_project_from_bytes, save_project, ProjectFormat};
pub use speed::{SpeedConfig, VelocityCurve, VelocityPoint};
pub use time::{
    format_timecode, frame_duration_us, frame_to_us, secs_to_us, us_to_frame, us_to_secs,
    AspectRatio, PreviewProxyQuality, ResolutionTier, TimeUs, US_PER_MS, US_PER_SEC,
};
pub use timeline::{
    ActiveTransition, Clip, ClipId, ClipKind, EvaluatedLayer, MediaAsset, MediaId, MediaKind,
    Project, Timeline, Track, TrackId, TrackKind,
};
pub use transitions::{
    AnimationDelta, ClipAnimationKind, ClipAnimationSlot, ClipAnimations, TransitionCategory,
    TransitionId, TransitionJunction, TransitionKind,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn test_60_transitions_across_8_categories() {
        assert_eq!(TransitionKind::ALL.len(), 60);
        assert_eq!(TransitionCategory::ALL.len(), 8);

        let ids: HashSet<u32> = TransitionKind::ALL.iter().map(|t| t.shader_id()).collect();
        assert_eq!(ids.len(), 60);
        for i in 0..60u32 {
            assert!(ids.contains(&i), "Missing shader_id {i}");
        }

        assert_eq!(TransitionKind::by_category(TransitionCategory::BasicAndFade).len(), 8);
        assert_eq!(TransitionKind::by_category(TransitionCategory::CameraAndWhip).len(), 9);
        assert_eq!(TransitionKind::by_category(TransitionCategory::ZoomAndWarp).len(), 8);
        assert_eq!(TransitionKind::by_category(TransitionCategory::SlideAndSplit).len(), 9);
        assert_eq!(TransitionKind::by_category(TransitionCategory::GlitchAndDigital).len(), 8);
        assert_eq!(TransitionKind::by_category(TransitionCategory::BlurAndLight).len(), 7);
        assert_eq!(TransitionKind::by_category(TransitionCategory::GeometricAndIris).len(), 7);
        assert_eq!(TransitionKind::by_category(TransitionCategory::LiquidAndOrganic).len(), 4);
    }

    #[test]
    fn test_freeze_frame_reverse_duplicate_trim_and_markers() {
        let mut project = Project::demo_project();
        let main_id = project.timeline.main_video_track_id().unwrap();
        let clip1_id = project.timeline.track(main_id).unwrap().clips[0].id;

        // Reverse playback maps start -> source_out and end -> source_in
        {
            let (_, c) = project.timeline.find_clip_mut(clip1_id).unwrap();
            c.reversed = true;
            assert_eq!(c.evaluate_source_time_us(0), c.source_out_us);
            assert_eq!(c.evaluate_source_time_us(c.duration_us), c.source_in_us);
            c.reversed = false;
        }

        // Freeze frame inserts frozen segment locked at source timestamp
        let freeze_id = project
            .timeline
            .insert_freeze_frame(clip1_id, 1_000_000, 1_500_000)
            .expect("freeze frame should insert");
        let (_, frozen) = project.timeline.find_clip(freeze_id).unwrap();
        assert_eq!(frozen.freeze_frame_source_us, Some(1_000_000));
        assert_eq!(frozen.evaluate_source_time_us(frozen.timeline_start_us + 500_000), 1_000_000);

        // Duplicate clip & Q/W trim
        let dup_id = project.timeline.duplicate_clip(freeze_id).expect("duplicate");
        let dup_start = project.timeline.find_clip(dup_id).unwrap().1.timeline_start_us;
        assert!(project.timeline.trim_end_to_playhead(dup_id, dup_start + 800_000));
        assert_eq!(project.timeline.find_clip(dup_id).unwrap().1.duration_us, 800_000);

        // Markers add & toggle off
        assert!(project.timeline.toggle_marker(2_000_000, "Beat Drop"));
        assert_eq!(project.timeline.markers.len(), 1);
        assert!(!project.timeline.toggle_marker(2_020_000, "Beat Drop"));
        assert!(project.timeline.markers.is_empty());
    }

    #[test]
    fn test_keyframe_evaluator_and_cubic_bezier() {
        let mut kf = KeyframeTrack::default();
        kf.set_keyframe(0, 0.0, EasingCurve::Linear);
        kf.set_keyframe(1_000_000, 100.0, EasingCurve::Linear);
        assert!((kf.evaluate(500_000, 0.0) - 50.0).abs() < 0.01);

        let ease_in = EasingCurve::EaseIn.evaluate(0.5);
        let ease_out = EasingCurve::EaseOut.evaluate(0.5);
        assert!(ease_in < 0.5, "EaseIn at 0.5 should be < 0.5, got {ease_in}");
        assert!(ease_out > 0.5, "EaseOut at 0.5 should be > 0.5, got {ease_out}");

        let custom = EasingCurve::CubicBezier {
            x1: 0.25,
            y1: 0.1,
            x2: 0.25,
            y2: 1.0,
        };
        assert!((custom.evaluate(0.0) - 0.0).abs() < 1e-5);
        assert!((custom.evaluate(1.0) - 1.0).abs() < 1e-5);
        let mid = custom.evaluate(0.5);
        assert!(mid > 0.6 && mid < 0.95, "Expected CSS ease mid ~0.8, got {mid}");
    }

    #[test]
    fn test_velocity_ramps_and_speed_mapping() {
        let mut spd = SpeedConfig {
            rate: 2.0,
            pitch_preserve: true,
            curve: VelocityCurve::None,
        };
        assert_eq!(
            spd.map_timeline_to_source_us(500_000, 1_000_000, 0, 2_000_000),
            1_000_000
        );
        assert_eq!(spd.ffmpeg_atempo_chain(), "atempo=2.0000");

        spd.rate = 8.0;
        assert!(spd.ffmpeg_atempo_chain().contains("atempo=2.0,atempo=2.0"));

        for preset in [
            VelocityCurve::Montage,
            VelocityCurve::Hero,
            VelocityCurve::Bullet,
            VelocityCurve::JumpCut,
            VelocityCurve::FlashIn,
            VelocityCurve::FlashOut,
        ] {
            let start = preset.integrate_normalized(0.0);
            let mid = preset.integrate_normalized(0.5);
            let end = preset.integrate_normalized(1.0);
            assert!((start - 0.0).abs() < 1e-4);
            assert!(mid > 0.0 && mid < 1.0, "Preset {:?} mid={mid}", preset);
            assert!((end - 1.0).abs() < 1e-3);
        }
    }

    #[test]
    fn test_timeline_split_ripple_snap_and_transitions() {
        let mut project = Project::demo_project();
        let main_id = project.timeline.main_video_track_id().unwrap();

        // Demo project starts with 2 adjacent clips + WhipPan transition at 3.0s
        let layers_at_junction = project.timeline.evaluate_visual_layers(3_000_000);
        assert!(
            layers_at_junction
                .iter()
                .any(|l| matches!(l, EvaluatedLayer::Transition { junction, progress, .. }
                    if junction.kind == TransitionKind::WhipPan && (*progress - 0.5).abs() < 0.05)),
            "Expected active WhipPan transition at 3.0s"
        );

        // Blade split clip 2 at 5.0s
        let clip2_id = project.timeline.track(main_id).unwrap().clips[1].id;
        let (left_id, right_id) = project
            .timeline
            .blade_split(clip2_id, 5_000_000)
            .expect("blade split should succeed");
        assert_eq!(left_id, clip2_id);
        assert_eq!(project.timeline.track(main_id).unwrap().clips.len(), 3);

        // Magnetic snap near 5.0s should snap to 5_000_000
        let snapped = project
            .timeline
            .snap_time_us(5_040_000, 100_000, 0, None);
        assert_eq!(snapped, 5_000_000);

        // Ripple delete middle clip closes gap on magnetic main track
        assert!(project.timeline.delete_clip(left_id, true));
        let clips = &project.timeline.track(main_id).unwrap().clips;
        assert_eq!(clips.len(), 2);
        assert_eq!(clips[1].id, right_id);
        assert_eq!(clips[1].timeline_start_us, clips[0].timeline_end_us());
    }

    #[test]
    fn test_undo_redo_and_project_io() {
        let mut project = Project::demo_project();
        let mut history = CommandHistory::default();

        let original_name = project.name.clone();
        history.execute("Rename Project", &mut project, |p| {
            p.name = "Edited Name".to_string();
            true
        });
        assert_eq!(project.name, "Edited Name");
        assert!(history.can_undo());

        history.undo(&mut project);
        assert_eq!(project.name, original_name);
        assert!(history.can_redo());

        history.redo(&mut project);
        assert_eq!(project.name, "Edited Name");

        // JSON & MessagePack round-trip in /tmp (cleaned up immediately)
        let json_path = std::env::temp_dir().join("rustcut_test_roundtrip.rustcut");
        let mpk_path = std::env::temp_dir().join("rustcut_test_roundtrip.mpk.rustcut");

        save_project(&project, &json_path, ProjectFormat::Json).unwrap();
        let loaded_json = load_project(&json_path).unwrap();
        assert_eq!(loaded_json, project);

        save_project(&project, &mpk_path, ProjectFormat::MessagePack).unwrap();
        let loaded_mpk = load_project(&mpk_path).unwrap();
        assert_eq!(loaded_mpk, project);

        let _ = std::fs::remove_file(&json_path);
        let _ = std::fs::remove_file(&mpk_path);
    }

    #[test]
    fn test_capcut_draft_importer() {
        let sample_draft = r#"{
            "name": "CapCut TikTok Edit",
            "fps": 60.0,
            "canvas_config": { "width": 1080, "height": 1920 },
            "materials": {
                "videos": [
                    { "id": "v1", "material_name": "clip_a.mp4", "path": "/videos/clip_a.mp4", "duration": 2000000, "width": 1080, "height": 1920, "type": "video" },
                    { "id": "v2", "material_name": "clip_b.mp4", "path": "/videos/clip_b.mp4", "duration": 3000000, "width": 1080, "height": 1920, "type": "video" }
                ],
                "texts": [
                    { "id": "t1", "content": "{\"text\":\"HELLO CAPCUT\"}", "font_size": 56.0 }
                ],
                "transitions": [
                    { "id": "tr1", "name": "RGB Glitch", "duration": 400000 }
                ]
            },
            "tracks": [
                {
                    "type": "video",
                    "segments": [
                        {
                            "material_id": "v1",
                            "extra_material_refs": ["tr1"],
                            "target_timerange": { "start": 0, "duration": 2000000 },
                            "source_timerange": { "start": 0, "duration": 2000000 },
                            "clip": { "alpha": 1.0, "rotation": 5.0, "scale": { "x": 1.1, "y": 1.1 }, "transform": { "x": 0.0, "y": 0.0 } }
                        },
                        {
                            "material_id": "v2",
                            "target_timerange": { "start": 2000000, "duration": 3000000 },
                            "source_timerange": { "start": 0, "duration": 3000000 },
                            "common_keyframes": [
                                { "property_type": "KFTypeScaleX", "keyframe_list": [ { "time_offset": 0, "values": [1.0] }, { "time_offset": 1000000, "values": [1.5] } ] }
                            ]
                        }
                    ]
                },
                {
                    "type": "text",
                    "segments": [
                        { "material_id": "t1", "target_timerange": { "start": 500000, "duration": 1500000 } }
                    ]
                }
            ]
        }"#;

        let project = import_capcut_draft_str(sample_draft).expect("CapCut import should succeed");
        assert_eq!(project.name, "CapCut TikTok Edit");
        assert_eq!(project.aspect_ratio, AspectRatio::Portrait9x16);
        assert_eq!(project.timeline.fps, 60.0);
        assert_eq!(project.timeline.tracks.len(), 2);

        let main = &project.timeline.tracks[0];
        assert_eq!(main.clips.len(), 2);
        assert_eq!(main.transitions.len(), 1);
        assert_eq!(main.transitions[0].kind, TransitionKind::RgbSplitGlitch);
        assert!((main.clips[1].evaluate_transform(2_500_000).scale[0] - 1.25).abs() < 0.05);

        let text_track = &project.timeline.tracks[1];
        assert_eq!(text_track.clips[0].text.as_ref().unwrap().content, "HELLO CAPCUT");
    }
}
