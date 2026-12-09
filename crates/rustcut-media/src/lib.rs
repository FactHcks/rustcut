pub mod cache;
pub mod decoder;
pub mod exporter;
pub mod probe;
pub mod proxy;

pub use cache::{FrameCacheKey, LruFrameCache, DEFAULT_MAX_CACHE_BYTES};
pub use decoder::{AsyncMediaDecoder, MediaDecoder};
pub use exporter::{
    export_project, ffmpeg_has_encoder, ExportError, ExportProgress, ExportSettings, VideoCodec,
};
pub use probe::{
    extract_waveform_peaks, extract_waveform_peaks_with_duration, probe_media, MediaError,
};
pub use proxy::{generate_edit_proxy, proxy_cache_dir};

#[cfg(test)]
mod tests {
    use super::*;
    use rustcut_core::{
        AspectRatio, Clip, ColorGrade, Project, ResolutionTier, TransitionKind,
    };
    use rustcut_render::{RenderEngine, RgbaFrame};
    use std::process::Command;
    use uuid::Uuid;

    #[test]
    fn test_bounded_lru_frame_cache_ceiling() {
        // Strict small ceiling (e.g., 100 KB) so we verify eviction precisely
        let frame_bytes = 64 * 64 * 4; // 16,384 bytes
        let max_bytes = frame_bytes * 3;
        let mut cache = LruFrameCache::new(max_bytes);
        let media = Uuid::new_v4();

        for i in 0..5i64 {
            let key = FrameCacheKey {
                media_id: media,
                frame_bucket_us: i * 33_333,
                width: 64,
                height: 64,
            };
            cache.insert(key, RgbaFrame::solid(64, 64, [i as u8 * 40, 100, 200, 255]));
            assert!(cache.current_bytes() <= max_bytes);
        }

        assert_eq!(cache.len(), 3);
        assert_eq!(cache.current_bytes(), max_bytes);

        // Oldest entries (0 and 1) must have been evicted; 2, 3, 4 remain
        assert!(cache
            .get(&FrameCacheKey {
                media_id: media,
                frame_bucket_us: 0,
                width: 64,
                height: 64,
            })
            .is_none());
        assert!(cache
            .get(&FrameCacheKey {
                media_id: media,
                frame_bucket_us: 4 * 33_333,
                width: 64,
                height: 64,
            })
            .is_some());
    }

    #[test]
    fn test_headless_probe_decode_waveform_and_mp4_export() {
        let tmp = std::env::temp_dir();
        let src_video = tmp.join("rustcut_test_src_input.mp4");
        let out_video = tmp.join("rustcut_test_export_output.mp4");

        // 1. Generate a 1.0s synthetic 320x180 24fps MP4 with sine wave audio via ffmpeg
        let gen_status = Command::new("ffmpeg")
            .args([
                "-y",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=320x180:rate=24:duration=1.0",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=1.0",
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
            ])
            .arg(&src_video)
            .status()
            .expect("spawn ffmpeg test generator");
        assert!(gen_status.success(), "ffmpeg failed generating test source clip");

        // 2. Probe media metadata
        let mut asset = probe_media(&src_video).expect("probe_media");
        assert_eq!(asset.width, 320);
        assert_eq!(asset.height, 180);
        assert!(asset.has_audio);
        assert!(asset.duration_us >= 900_000);

        // 3. Extract waveform peaks
        let peaks = extract_waveform_peaks(&src_video, 32).expect("extract_waveform_peaks");
        assert_eq!(peaks.len(), 32);
        assert!(
            peaks.iter().any(|&p| p > 0.08),
            "Sine wave should produce non-zero waveform peaks (peaks={:?})",
            &peaks[..4]
        );
        asset.waveform_peaks = peaks;

        // 4. Decode frames through bounded LRU MediaDecoder
        let mut decoder = MediaDecoder::new(DEFAULT_MAX_CACHE_BYTES);
        let f0 = decoder
            .decode_frame(&asset, 0, 320, 180)
            .expect("decode frame 0");
        assert_eq!(f0.data.len(), 320 * 180 * 4);
        assert_eq!(decoder.cache_len(), 1);
        assert!(decoder.cache_bytes() <= DEFAULT_MAX_CACHE_BYTES);

        // 5. Build a 2-clip project with a GPU transition & color grade and export MP4
        let mut project = Project::new("Headless Export Test");
        let media_id = project.import_media(asset);
        let main_track = project.timeline.main_video_track_id().unwrap();
        let mut c1 = Clip::new_video("Part A", Some(media_id), 0, 500_000);
        c1.source_out_us = 500_000;
        let mut c2 = Clip::new_video("Part B", Some(media_id), 500_000, 500_000);
        c2.source_in_us = 500_000;
        c2.source_out_us = 1_000_000;
        c2.color_grade = ColorGrade::preset_vivid();

        let id1 = project.timeline.add_clip(main_track, c1).unwrap();
        let id2 = project.timeline.add_clip(main_track, c2).unwrap();
        project
            .timeline
            .track_mut(main_track)
            .unwrap()
            .set_transition(id1, id2, TransitionKind::WhipPan, 250_000);

        let mut engine = RenderEngine::new_headless().expect("Vulkan RenderEngine");
        let settings = ExportSettings {
            output_path: out_video.clone(),
            resolution: ResolutionTier::P720,
            aspect_ratio: AspectRatio::Landscape16x9,
            fps: 24,
            codec: VideoCodec::H264Nvenc, // Tests NVENC with automatic libx264 fallback!
            bitrate_kbps: 4_000,
            audio_bitrate_kbps: 128,
        };

        let mut frames_reported = 0u64;
        let codec_used = export_project(&project, &settings, &mut engine, &mut decoder, |p| {
            frames_reported = p.frame_index;
        })
        .expect("Headless end-to-end MP4 export should succeed");

        eprintln!("Exported MP4 using codec: {:?}", codec_used);
        assert_eq!(frames_reported, 24);
        assert!(out_video.exists());

        // 6. Verify exported MP4 via ffprobe
        let exported = probe_media(&out_video).expect("probe exported MP4");
        assert_eq!(exported.width, 1280);
        assert_eq!(exported.height, 720);
        assert!(exported.duration_us >= 850_000);

        // 7. Verify non-blocking AsyncMediaDecoder delivers frames without blocking UI thread
        let mut async_dec = AsyncMediaDecoder::new(DEFAULT_MAX_CACHE_BYTES);
        async_dec.prefetch_mode = true;
        let test_asset = probe_media(&src_video).unwrap();
        let _ = rustcut_render::FrameProvider::fetch_frame(&mut async_dec, &test_asset, 0, 320, 180);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !async_dec.poll_new_frames() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        let cached = rustcut_render::FrameProvider::fetch_frame(&mut async_dec, &test_asset, 0, 320, 180);
        assert!(cached.is_some(), "AsyncMediaDecoder should populate cache on background worker");

        // 8. Verify 540p short-GOP editing proxy generation and cleanup
        let proxy_path = generate_edit_proxy(&src_video).expect("generate_edit_proxy");
        assert!(proxy_path.exists());
        let _ = std::fs::remove_file(&proxy_path);

        // 9. Cleanup temporary /tmp files
        let _ = std::fs::remove_file(&src_video);
        let _ = std::fs::remove_file(&out_video);
    }
}
