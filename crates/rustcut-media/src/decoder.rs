use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

use rustcut_core::{frame_duration_us, us_to_secs, MediaAsset, MediaId, MediaKind, TimeUs};
use rustcut_render::{FrameProvider, RgbaFrame};

use crate::cache::{FrameCacheKey, LruFrameCache, DEFAULT_MAX_CACHE_BYTES};
use crate::probe::MediaError;

/// Persistent streaming `ffmpeg` video pipe so sequential playback and export read frames
/// continuously in ~1–2ms instead of spawning a fresh `ffmpeg` process on a 13 GB container per frame!
struct StreamingPipe {
    path: PathBuf,
    width: u32,
    height: u32,
    frame_dur_us: TimeUs,
    next_frame_us: TimeUs,
    fast_seek: bool,
    child: Child,
    reader: BufReader<ChildStdout>,
}

impl StreamingPipe {
    fn open(
        path: &Path,
        start_us: TimeUs,
        width: u32,
        height: u32,
        fps: f64,
        use_hwaccel: bool,
        fast_seek: bool,
    ) -> Result<Self, MediaError> {
        let ts_sec = format!("{:.6}", us_to_secs(start_us).max(0.0));
        let scale_filter = format!(
            "scale={width}:{height}:force_original_aspect_ratio=decrease:flags=fast_bilinear,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2:color=black"
        );
        let fps_val = fps.clamp(1.0, 120.0);
        let frame_dur_us = frame_duration_us(fps_val).max(8_333);

        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-v", "error", "-nostdin", "-threads", "4"]);
        if use_hwaccel {
            cmd.args(["-hwaccel", "auto"]);
        }
        if fast_seek {
            // Instant keyframe seek without decoding entire preceding GOP when scrubbing 13 GB files
            cmd.args(["-noaccurate_seek", "-flags2", "+fast"]);
        }
        cmd.args(["-ss", &ts_sec, "-i"])
            .arg(path)
            .args([
                "-an",
                "-sn",
                "-dn",
                "-vf",
                &scale_filter,
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "pipe:1",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        let mut child = cmd.spawn()?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| MediaError::FfmpegFailed("Failed to open decoder stdout".to_string()))?;

        let frame_bytes = (width as usize) * (height as usize) * 4;
        Ok(Self {
            path: path.to_path_buf(),
            width,
            height,
            frame_dur_us,
            next_frame_us: start_us,
            fast_seek,
            child,
            reader: BufReader::with_capacity(frame_bytes.clamp(65_536, 4 * 1024 * 1024), stdout),
        })
    }

    fn matches(&self, path: &Path, width: u32, height: u32, fast_seek: bool) -> bool {
        self.path == path
            && self.width == width
            && self.height == height
            && self.fast_seek == fast_seek
    }

    fn read_next_frame(&mut self) -> Result<(TimeUs, RgbaFrame), MediaError> {
        let frame_bytes = (self.width as usize) * (self.height as usize) * 4;
        let mut data = vec![0u8; frame_bytes];
        self.reader
            .read_exact(&mut data)
            .map_err(|e| MediaError::FfmpegFailed(format!("EOF/read error: {e}")))?;
        let ts = self.next_frame_us;
        self.next_frame_us += self.frame_dur_us;
        Ok((
            ts,
            RgbaFrame {
                width: self.width,
                height: self.height,
                data,
            },
        ))
    }

    /// Reads forward up to `max_skip` frames to reach `target_us` without respawning `ffmpeg`.
    fn advance_to(
        &mut self,
        target_us: TimeUs,
        max_skip: usize,
        mut on_intermediate: impl FnMut(TimeUs, RgbaFrame),
    ) -> Result<RgbaFrame, MediaError> {
        let mut steps = 0usize;
        loop {
            let (ts, frame) = self.read_next_frame()?;
            let reached = ts + (self.frame_dur_us / 2) >= target_us || steps >= max_skip;
            if reached {
                return Ok(frame);
            }
            on_intermediate(ts, frame);
            steps += 1;
        }
    }
}

impl Drop for StreamingPipe {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Synchronous hardware-accelerated streaming decoder backed by a bounded `<= 512 MB` LRU cache.
/// Ideal for deterministic full-quality MP4 export and headless tests.
pub struct MediaDecoder {
    cache: LruFrameCache,
    pipe: Option<StreamingPipe>,
    prefer_hwaccel: bool,
    use_proxy_paths: bool,
}

impl Default for MediaDecoder {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_CACHE_BYTES)
    }
}

impl MediaDecoder {
    pub fn new(max_cache_bytes: usize) -> Self {
        Self {
            cache: LruFrameCache::new(max_cache_bytes),
            pipe: None,
            prefer_hwaccel: true,
            use_proxy_paths: false,
        }
    }

    pub fn cache_bytes(&self) -> usize {
        self.cache.current_bytes()
    }

    pub fn cache_limit_bytes(&self) -> usize {
        self.cache.max_bytes()
    }

    pub fn cache_len(&self) -> usize {
        self.cache.len()
    }

    pub fn clear_cache(&mut self) {
        self.cache.clear();
        self.pipe = None;
    }

    pub fn decode_frame(
        &mut self,
        asset: &MediaAsset,
        source_time_us: TimeUs,
        target_w: u32,
        target_h: u32,
    ) -> Result<RgbaFrame, MediaError> {
        let path = if self.use_proxy_paths {
            asset.preview_path().to_path_buf()
        } else {
            asset.path.clone()
        };
        let fps = asset.fps.max(1.0);
        let frame_dur = frame_duration_us(fps).max(8_333);
        let clamped_us = source_time_us.clamp(0, asset.duration_us.max(0));
        let bucket_us = if asset.kind == MediaKind::Image {
            0
        } else {
            (clamped_us / frame_dur) * frame_dur
        };

        let key = FrameCacheKey {
            media_id: asset.id,
            frame_bucket_us: bucket_us,
            width: target_w,
            height: target_h,
        };

        if let Some(cached) = self.cache.get(&key) {
            return Ok((*cached).clone());
        }

        if asset.kind == MediaKind::Image {
            let decoded = decode_single_frame_fallback(&path, 0, target_w, target_h, self.prefer_hwaccel)?;
            let arc = self.cache.insert(key, decoded);
            return Ok((*arc).clone());
        }

        // Reuse open streaming pipe if target is sequentially within ~18 frames ahead!
        let max_ahead_us = frame_dur * 18;
        let can_reuse = self.pipe.as_ref().is_some_and(|p| {
            p.matches(&path, target_w, target_h, false)
                && bucket_us >= p.next_frame_us - (frame_dur / 2)
                && bucket_us <= p.next_frame_us + max_ahead_us
        });

        if !can_reuse {
            self.pipe = None;
            let opened = open_pipe_with_fallback(
                &path,
                bucket_us,
                target_w,
                target_h,
                fps,
                self.prefer_hwaccel,
                false,
            )?;
            self.pipe = Some(opened);
        }

        let media_id = asset.id;
        let cache = &mut self.cache;
        let pipe_res = self.pipe.as_mut().unwrap().advance_to(bucket_us, 18, |ts, f| {
            let b = (ts / frame_dur) * frame_dur;
            cache.insert(
                FrameCacheKey {
                    media_id,
                    frame_bucket_us: b,
                    width: target_w,
                    height: target_h,
                },
                f,
            );
        });

        let frame = match pipe_res {
            Ok(f) => f,
            Err(_) => {
                // Retry once with clean single-frame decode (e.g., near exact EOF)
                self.pipe = None;
                decode_single_frame_fallback(&path, bucket_us, target_w, target_h, self.prefer_hwaccel)?
            }
        };

        let arc = self.cache.insert(key, frame);
        Ok((*arc).clone())
    }
}

impl FrameProvider for MediaDecoder {
    fn fetch_frame(
        &mut self,
        asset: &MediaAsset,
        source_time_us: TimeUs,
        target_w: u32,
        target_h: u32,
    ) -> Option<RgbaFrame> {
        if !asset.path.exists() {
            return None;
        }
        self.decode_frame(asset, source_time_us, target_w, target_h)
            .ok()
    }
}

#[derive(Debug, Clone)]
struct DecodeRequest {
    media_id: MediaId,
    path: PathBuf,
    kind: MediaKind,
    fps: f64,
    bucket_us: TimeUs,
    width: u32,
    height: u32,
    /// When true, uses instant keyframe fast-seek (`-noaccurate_seek`) for buttery 13 GB scrubbing.
    scrub_fast: bool,
    /// When true, prefetches up to 6 sequential lookahead frames from the open streaming pipe.
    prefetch_ahead: bool,
}

/// Non-blocking, background-threaded streaming media decoder for interactive UI editing.
///
/// Key optimizations for massive 13+ GB video files:
/// - **Zero UI thread stalls**: `fetch_frame()` NEVER blocks on `ffmpeg`; on cache miss it returns
///   the temporally nearest cached frame immediately while scheduling a background decode.
/// - **Latest-wins scrub coalescing**: Dragging across a 2-hour 13 GB timeline atomically replaces
///   any stale queued request so `ffmpeg` never falls behind.
/// - **Persistent streaming pipe + lookahead prefetch**: Sequential playback reads frames at ~1–2ms
///   each from one open `ffmpeg` pipe and prefetches ahead into the bounded `<= 512 MB` LRU cache.
/// - **Automatic editing proxy preference**: Uses `asset.preview_path()` (540p short-GOP proxy if
///   generated) while full-resolution exports always use the original `asset.path`.
pub struct AsyncMediaDecoder {
    cache: Arc<Mutex<LruFrameCache>>,
    pending: Arc<(Mutex<Option<DecodeRequest>>, Condvar)>,
    shutdown: Arc<AtomicBool>,
    busy: Arc<AtomicBool>,
    generation: Arc<AtomicU64>,
    last_seen_gen: u64,
    pub scrub_fast_mode: bool,
    pub prefetch_mode: bool,
    worker: Option<thread::JoinHandle<()>>,
}

impl Default for AsyncMediaDecoder {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_CACHE_BYTES)
    }
}

impl AsyncMediaDecoder {
    pub fn new(max_cache_bytes: usize) -> Self {
        let cache = Arc::new(Mutex::new(LruFrameCache::new(max_cache_bytes)));
        let pending = Arc::new((Mutex::new(None::<DecodeRequest>), Condvar::new()));
        let shutdown = Arc::new(AtomicBool::new(false));
        let busy = Arc::new(AtomicBool::new(false));
        let generation = Arc::new(AtomicU64::new(0));

        let w_cache = Arc::clone(&cache);
        let w_pending = Arc::clone(&pending);
        let w_shutdown = Arc::clone(&shutdown);
        let w_busy = Arc::clone(&busy);
        let w_gen = Arc::clone(&generation);

        let worker = thread::Builder::new()
            .name("rustcut-decode-worker".to_string())
            .spawn(move || {
                run_decode_worker(w_cache, w_pending, w_shutdown, w_busy, w_gen);
            })
            .ok();

        Self {
            cache,
            pending,
            shutdown,
            busy,
            generation,
            last_seen_gen: 0,
            scrub_fast_mode: false,
            prefetch_mode: false,
            worker,
        }
    }

    /// Returns `true` if the background decoder has delivered one or more new frames since last check.
    pub fn poll_new_frames(&mut self) -> bool {
        let cur = self.generation.load(Ordering::Acquire);
        if cur != self.last_seen_gen {
            self.last_seen_gen = cur;
            true
        } else {
            false
        }
    }

    pub fn is_decoding(&self) -> bool {
        self.busy.load(Ordering::Relaxed)
    }

    pub fn clear_cache(&mut self) {
        if let Ok(mut c) = self.cache.lock() {
            c.clear();
        }
    }
}

impl Drop for AsyncMediaDecoder {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Release);
        let (lock, cvar) = &*self.pending;
        if let Ok(mut g) = lock.lock() {
            *g = None;
            cvar.notify_all();
        }
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}

impl FrameProvider for AsyncMediaDecoder {
    fn fetch_frame(
        &mut self,
        asset: &MediaAsset,
        source_time_us: TimeUs,
        target_w: u32,
        target_h: u32,
    ) -> Option<RgbaFrame> {
        let preview_path = asset.preview_path().to_path_buf();
        if !preview_path.exists() {
            return None;
        }

        let fps = asset.fps.max(1.0);
        let frame_dur = frame_duration_us(fps).max(8_333);
        let clamped_us = source_time_us.clamp(0, asset.duration_us.max(0));
        let bucket_us = if asset.kind == MediaKind::Image {
            0
        } else {
            (clamped_us / frame_dur) * frame_dur
        };

        let key = FrameCacheKey {
            media_id: asset.id,
            frame_bucket_us: bucket_us,
            width: target_w,
            height: target_h,
        };

        // 1. Instant exact cache hit?
        if let Ok(mut c) = self.cache.lock() {
            if let Some(exact) = c.get(&key) {
                // During playback, gently keep prefetching ahead if next frames aren't cached yet
                if self.prefetch_mode && asset.kind != MediaKind::Image {
                    let lookahead_key = FrameCacheKey {
                        media_id: asset.id,
                        frame_bucket_us: bucket_us + frame_dur * 3,
                        width: target_w,
                        height: target_h,
                    };
                    if c.get(&lookahead_key).is_none() {
                        drop(c);
                        let (lock, cvar) = &*self.pending;
                        if let Ok(mut slot) = lock.try_lock() {
                            if slot.is_none() {
                                *slot = Some(DecodeRequest {
                                    media_id: asset.id,
                                    path: preview_path,
                                    kind: asset.kind,
                                    fps,
                                    bucket_us: bucket_us + frame_dur,
                                    width: target_w,
                                    height: target_h,
                                    scrub_fast: false,
                                    prefetch_ahead: true,
                                });
                                cvar.notify_one();
                            }
                        }
                        return Some((*exact).clone());
                    }
                }
                return Some((*exact).clone());
            }

            // 2. Cache miss -> submit latest-wins background request & return nearest cached frame!
            let nearest = c
                .get_nearest(asset.id, bucket_us, target_w, target_h)
                .map(|f| (*f).clone());
            drop(c);

            let (lock, cvar) = &*self.pending;
            if let Ok(mut slot) = lock.lock() {
                *slot = Some(DecodeRequest {
                    media_id: asset.id,
                    path: preview_path,
                    kind: asset.kind,
                    fps,
                    bucket_us,
                    width: target_w,
                    height: target_h,
                    scrub_fast: self.scrub_fast_mode,
                    prefetch_ahead: self.prefetch_mode,
                });
                cvar.notify_one();
            }

            return nearest;
        }

        None
    }
}

fn run_decode_worker(
    cache: Arc<Mutex<LruFrameCache>>,
    pending: Arc<(Mutex<Option<DecodeRequest>>, Condvar)>,
    shutdown: Arc<AtomicBool>,
    busy: Arc<AtomicBool>,
    generation: Arc<AtomicU64>,
) {
    let mut pipe: Option<StreamingPipe> = None;

    loop {
        let req = {
            let (lock, cvar) = &*pending;
            let mut guard = match lock.lock() {
                Ok(g) => g,
                Err(_) => break,
            };
            while guard.is_none() && !shutdown.load(Ordering::Acquire) {
                guard = match cvar.wait(guard) {
                    Ok(g) => g,
                    Err(_) => return,
                };
            }
            if shutdown.load(Ordering::Acquire) {
                break;
            }
            guard.take()
        };

        let Some(req) = req else {
            continue;
        };

        busy.store(true, Ordering::Relaxed);
        let frame_dur = frame_duration_us(req.fps).max(8_333);

        if req.kind == MediaKind::Image {
            if let Ok(frame) = decode_single_frame_fallback(&req.path, 0, req.width, req.height, true) {
                if let Ok(mut c) = cache.lock() {
                    c.insert(
                        FrameCacheKey {
                            media_id: req.media_id,
                            frame_bucket_us: 0,
                            width: req.width,
                            height: req.height,
                        },
                        frame,
                    );
                }
                generation.fetch_add(1, Ordering::Release);
            }
            busy.store(false, Ordering::Relaxed);
            continue;
        }

        let max_ahead_us = frame_dur * 20;
        let can_reuse = pipe.as_ref().is_some_and(|p| {
            p.matches(&req.path, req.width, req.height, req.scrub_fast)
                && req.bucket_us >= p.next_frame_us - (frame_dur / 2)
                && req.bucket_us <= p.next_frame_us + max_ahead_us
        });

        if !can_reuse {
            pipe = None;
            if let Ok(opened) = open_pipe_with_fallback(
                &req.path,
                req.bucket_us,
                req.width,
                req.height,
                req.fps,
                true,
                req.scrub_fast,
            ) {
                pipe = Some(opened);
            }
        }

        if let Some(p) = pipe.as_mut() {
            let res = p.advance_to(req.bucket_us, 20, |ts, f| {
                let b = (ts / frame_dur) * frame_dur;
                if let Ok(mut c) = cache.lock() {
                    c.insert(
                        FrameCacheKey {
                            media_id: req.media_id,
                            frame_bucket_us: b,
                            width: req.width,
                            height: req.height,
                        },
                        f,
                    );
                }
            });

            match res {
                Ok(frame) => {
                    if let Ok(mut c) = cache.lock() {
                        c.insert(
                            FrameCacheKey {
                                media_id: req.media_id,
                                frame_bucket_us: req.bucket_us,
                                width: req.width,
                                height: req.height,
                            },
                            frame,
                        );
                    }
                    generation.fetch_add(1, Ordering::Release);

                    // Prefetch up to 6 lookahead frames during playback if no newer request arrived!
                    if req.prefetch_ahead {
                        for _ in 0..6 {
                            let newer_waiting = pending
                                .0
                                .try_lock()
                                .map(|g| g.is_some())
                                .unwrap_or(true);
                            if newer_waiting || shutdown.load(Ordering::Acquire) {
                                break;
                            }
                            match p.read_next_frame() {
                                Ok((ts, f)) => {
                                    let b = (ts / frame_dur) * frame_dur;
                                    if let Ok(mut c) = cache.lock() {
                                        c.insert(
                                            FrameCacheKey {
                                                media_id: req.media_id,
                                                frame_bucket_us: b,
                                                width: req.width,
                                                height: req.height,
                                            },
                                            f,
                                        );
                                    }
                                    generation.fetch_add(1, Ordering::Release);
                                }
                                Err(_) => {
                                    pipe = None;
                                    break;
                                }
                            }
                        }
                    }
                }
                Err(_) => {
                    pipe = None;
                    if let Ok(frame) = decode_single_frame_fallback(
                        &req.path,
                        req.bucket_us,
                        req.width,
                        req.height,
                        true,
                    ) {
                        if let Ok(mut c) = cache.lock() {
                            c.insert(
                                FrameCacheKey {
                                    media_id: req.media_id,
                                    frame_bucket_us: req.bucket_us,
                                    width: req.width,
                                    height: req.height,
                                },
                                frame,
                            );
                        }
                        generation.fetch_add(1, Ordering::Release);
                    }
                }
            }
        }

        busy.store(false, Ordering::Relaxed);
    }
}

fn open_pipe_with_fallback(
    path: &Path,
    start_us: TimeUs,
    width: u32,
    height: u32,
    fps: f64,
    prefer_hwaccel: bool,
    fast_seek: bool,
) -> Result<StreamingPipe, MediaError> {
    if prefer_hwaccel {
        StreamingPipe::open(path, start_us, width, height, fps, true, fast_seek)
            .or_else(|_| StreamingPipe::open(path, start_us, width, height, fps, false, fast_seek))
    } else {
        StreamingPipe::open(path, start_us, width, height, fps, false, fast_seek)
    }
}

fn decode_single_frame_fallback(
    path: &Path,
    timestamp_us: TimeUs,
    width: u32,
    height: u32,
    use_hwaccel: bool,
) -> Result<RgbaFrame, MediaError> {
    let run = |hw: bool| -> Result<RgbaFrame, MediaError> {
        let ts_sec = format!("{:.6}", us_to_secs(timestamp_us).max(0.0));
        let scale_filter = format!(
            "scale={width}:{height}:force_original_aspect_ratio=decrease:flags=fast_bilinear,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2:color=black"
        );
        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-v", "error", "-nostdin", "-threads", "4"]);
        if hw {
            cmd.args(["-hwaccel", "auto"]);
        }
        cmd.args(["-ss", &ts_sec, "-i"])
            .arg(path)
            .args([
                "-frames:v",
                "1",
                "-vf",
                &scale_filter,
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "pipe:1",
            ]);
        let out = cmd.output()?;
        let expected = (width as usize) * (height as usize) * 4;
        if !out.status.success() || out.stdout.len() < expected {
            return Err(MediaError::FfmpegFailed(format!(
                "Single-frame decode failed: {}",
                String::from_utf8_lossy(&out.stderr)
            )));
        }
        let mut data = out.stdout;
        data.truncate(expected);
        Ok(RgbaFrame {
            width,
            height,
            data,
        })
    };

    if use_hwaccel {
        run(true).or_else(|_| run(false))
    } else {
        run(false)
    }
}
