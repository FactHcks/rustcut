use std::collections::VecDeque;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use rustcut_core::{us_to_secs, Project, TimeUs, TrackKind};
use tinyaudio::prelude::{run_output_device, OutputDevice, OutputDeviceParameters};

pub const PLAYBACK_SAMPLE_RATE: usize = 48_000;
pub const PLAYBACK_CHANNELS: usize = 2;
/// ~2.0 seconds stereo f32 ring capacity (~768 KB RAM).
const RING_CAPACITY_SAMPLES: usize = PLAYBACK_SAMPLE_RATE * PLAYBACK_CHANNELS * 2;
/// Feeder target cushion (~0.8s stereo buffered ahead of speakers).
const FEEDER_HIGH_WATER: usize = (PLAYBACK_SAMPLE_RATE * PLAYBACK_CHANNELS * 4) / 5;

#[derive(Debug, Clone)]
pub struct AudioClipSlice {
    pub path: PathBuf,
    pub seek_src_sec: f64,
    pub src_dur_sec: f64,
    pub delay_ms: u64,
    pub gain: f32,
    pub effective_speed: f64,
    pub pan: f32,
    pub fade_in_sec: f64,
    pub fade_out_sec: f64,
    pub tl_dur_sec: f64,
}

/// Real-time cross-platform (Linux PipeWire/PulseAudio/ALSA & Windows DirectSound/WASAPI)
/// multi-track timeline preview audio engine powered by `tinyaudio` + streaming `ffmpeg`.
pub struct TimelineAudioPlayer {
    _device: Option<OutputDevice>,
    device_ready: bool,
    ring: Arc<Mutex<VecDeque<f32>>>,
    playing: Arc<AtomicBool>,
    muted: Arc<AtomicBool>,
    master_volume_bits: Arc<AtomicU32>,
    session_id: Arc<AtomicU64>,
    feeder: Option<thread::JoinHandle<()>>,
    active_child: Arc<Mutex<Option<Child>>>,
}

impl Default for TimelineAudioPlayer {
    fn default() -> Self {
        Self::new()
    }
}

impl TimelineAudioPlayer {
    pub fn new() -> Self {
        let ring = Arc::new(Mutex::new(VecDeque::<f32>::with_capacity(
            RING_CAPACITY_SAMPLES,
        )));
        let playing = Arc::new(AtomicBool::new(false));
        let muted = Arc::new(AtomicBool::new(false));
        let master_volume_bits = Arc::new(AtomicU32::new(1.0_f32.to_bits()));

        let cb_ring = Arc::clone(&ring);
        let cb_playing = Arc::clone(&playing);
        let cb_muted = Arc::clone(&muted);
        let cb_vol = Arc::clone(&master_volume_bits);

        let params = OutputDeviceParameters {
            channels_count: PLAYBACK_CHANNELS,
            sample_rate: PLAYBACK_SAMPLE_RATE,
            channel_sample_count: 1024,
        };

        let device = match run_output_device(params, move |out: &mut [f32]| {
            if !cb_playing.load(Ordering::Relaxed) {
                out.fill(0.0);
                return;
            }
            let vol: f32 = if cb_muted.load(Ordering::Relaxed) {
                0.0
            } else {
                f32::from_bits(cb_vol.load(Ordering::Relaxed)).clamp(0.0, 2.0)
            };

            if let Ok(mut buf) = cb_ring.try_lock() {
                for slot in out.iter_mut() {
                    if let Some(s) = buf.pop_front() {
                        *slot = (s * vol).clamp(-1.0_f32, 1.0_f32);
                    } else {
                        *slot = 0.0;
                    }
                }
            } else {
                out.fill(0.0);
            }
        }) {
            Ok(dev) => Some(dev),
            Err(err) => {
                log::warn!("Audio output device unavailable ({err}); preview will run muted");
                None
            }
        };

        let device_ready = device.is_some();

        Self {
            _device: device,
            device_ready,
            ring,
            playing,
            muted,
            master_volume_bits,
            session_id: Arc::new(AtomicU64::new(0)),
            feeder: None,
            active_child: Arc::new(Mutex::new(None)),
        }
    }

    pub fn is_device_ready(&self) -> bool {
        self.device_ready
    }

    pub fn set_master_volume(&self, volume: f32) {
        self.master_volume_bits
            .store(volume.clamp(0.0, 1.5).to_bits(), Ordering::Relaxed);
    }

    pub fn master_volume(&self) -> f32 {
        f32::from_bits(self.master_volume_bits.load(Ordering::Relaxed))
    }

    pub fn set_muted(&self, is_muted: bool) {
        self.muted.store(is_muted, Ordering::Relaxed);
    }

    pub fn is_muted(&self) -> bool {
        self.muted.load(Ordering::Relaxed)
    }

    /// Starts streaming multi-track mixed audio from `start_us` at `playback_speed`.
    /// Reverse shuttle (`playback_speed <= 0`) cleanly silences preview audio.
    pub fn start(&mut self, project: &Project, start_us: TimeUs, playback_speed: f32) {
        self.stop();

        if playback_speed <= 0.05 || !self.device_ready {
            return;
        }

        let slices = collect_audio_slices(project, start_us, playback_speed);
        if slices.is_empty() {
            return;
        }

        let sid = self.session_id.fetch_add(1, Ordering::AcqRel) + 1;
        self.playing.store(true, Ordering::Release);

        let ring = Arc::clone(&self.ring);
        let session_ref = Arc::clone(&self.session_id);
        let active_child = Arc::clone(&self.active_child);

        self.feeder = thread::Builder::new()
            .name("rustcut-audio-feeder".to_string())
            .spawn(move || {
                run_audio_feeder(slices, sid, session_ref, ring, active_child);
            })
            .ok();
    }

    /// Immediately stops preview audio and flushes the ring buffer (< 1ms).
    pub fn stop(&mut self) {
        self.playing.store(false, Ordering::Release);
        self.session_id.fetch_add(1, Ordering::AcqRel);

        if let Ok(mut child_slot) = self.active_child.lock() {
            if let Some(mut child) = child_slot.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
        if let Ok(mut buf) = self.ring.lock() {
            buf.clear();
        }
        if let Some(h) = self.feeder.take() {
            let _ = h.join();
        }
    }
}

impl Drop for TimelineAudioPlayer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Collects all unmuted audio-bearing clip slices active at or after `start_us`.
pub fn collect_audio_slices(
    project: &Project,
    start_us: TimeUs,
    playback_speed: f32,
) -> Vec<AudioClipSlice> {
    let mut slices = Vec::new();
    let speed_mul = (playback_speed as f64).clamp(0.1, 8.0);

    for track in &project.timeline.tracks {
        if track.muted {
            continue;
        }
        if !matches!(
            track.kind,
            TrackKind::Audio | TrackKind::MainVideo | TrackKind::OverlayVideo
        ) {
            continue;
        }

        for clip in &track.clips {
            if clip.audio.muted || clip.freeze_frame_source_us.is_some() {
                continue;
            }
            let clip_end = clip.timeline_end_us();
            if clip_end <= start_us {
                continue;
            }
            let Some(mid) = clip.media_id else {
                continue;
            };
            let Some(asset) = project.media_pool.get(&mid) else {
                continue;
            };
            if !asset.has_audio || !asset.path.exists() {
                continue;
            }

            let clip_rate = clip.speed.effective_average_speed() as f64;
            let eff_speed = (clip_rate * speed_mul).clamp(0.25, 8.0);

            let (seek_src_us, rem_tl_us, delay_ms, fade_in_sec) =
                if clip.timeline_start_us < start_us {
                    let src_pos = clip.evaluate_source_time_us(start_us);
                    let rem = (clip_end - start_us).max(10_000);
                    (src_pos, rem, 0u64, 0.0)
                } else {
                    let delay = ((clip.timeline_start_us - start_us) as f64
                        / (1_000.0 * speed_mul))
                        .round()
                        .max(0.0) as u64;
                    (
                        clip.source_in_us,
                        clip.duration_us,
                        delay,
                        us_to_secs(clip.audio.fade_in_us) / speed_mul,
                    )
                };

            let tl_dur_sec = (us_to_secs(rem_tl_us) / speed_mul).max(0.02);
            let src_dur_sec = (us_to_secs(rem_tl_us) * clip_rate).max(0.02);

            slices.push(AudioClipSlice {
                path: asset.path.clone(),
                seek_src_sec: us_to_secs(seek_src_us).max(0.0),
                src_dur_sec,
                delay_ms,
                gain: clip.audio.linear_gain(),
                effective_speed: eff_speed,
                pan: clip.audio.pan.clamp(-1.0, 1.0),
                fade_in_sec,
                fade_out_sec: us_to_secs(clip.audio.fade_out_us) / speed_mul,
                tl_dur_sec,
            });
        }
    }

    slices
}

/// Builds the streaming `ffmpeg` command mixing all `slices` into 48 kHz stereo `f32le` PCM on stdout.
pub fn build_audio_mix_command(slices: &[AudioClipSlice]) -> Command {
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-v", "error", "-nostdin"]);

    for s in slices {
        cmd.args([
            "-ss",
            &format!("{:.4}", s.seek_src_sec),
            "-t",
            &format!("{:.4}", s.src_dur_sec),
            "-i",
        ])
        .arg(&s.path);
    }

    let mut filter_parts = Vec::with_capacity(slices.len());
    let mut labels = Vec::with_capacity(slices.len());

    for (idx, s) in slices.iter().enumerate() {
        let mut chain = vec![format!(
            "aformat=sample_fmts=fltp:sample_rates={PLAYBACK_SAMPLE_RATE}:channel_layouts=stereo"
        )];
        let atempo = build_atempo_chain(s.effective_speed);
        if atempo != "anull" {
            chain.push(atempo);
        }
        if (s.gain - 1.0).abs() > 0.005 {
            chain.push(format!("volume={:.4}", s.gain));
        }
        if s.pan.abs() > 0.02 {
            let left_g = (1.0 - s.pan.max(0.0)).clamp(0.0, 1.0);
            let right_g = (1.0 + s.pan.min(0.0)).clamp(0.0, 1.0);
            chain.push(format!("pan=stereo|c0={left_g:.3}*c0|c1={right_g:.3}*c1"));
        }
        if s.fade_in_sec > 0.01 {
            chain.push(format!("afade=t=in:st=0:d={:.3}", s.fade_in_sec));
        }
        if s.fade_out_sec > 0.01 && s.tl_dur_sec > s.fade_out_sec {
            let st = (s.tl_dur_sec - s.fade_out_sec).max(0.0);
            chain.push(format!("afade=t=out:st={st:.3}:d={:.3}", s.fade_out_sec));
        }
        if s.delay_ms > 0 {
            chain.push(format!("adelay={}|{}", s.delay_ms, s.delay_ms));
        }
        let lbl = format!("a{idx}");
        filter_parts.push(format!("[{idx}:a]{}[{lbl}]", chain.join(",")));
        labels.push(format!("[{lbl}]"));
    }

    let filter_complex = if labels.len() == 1 {
        filter_parts[0].clone()
    } else {
        format!(
            "{};{}amix=inputs={}:duration=longest:dropout_transition=0:normalize=0[aout]",
            filter_parts.join(";"),
            labels.join(""),
            labels.len()
        )
    };
    let out_map = if labels.len() == 1 { "[a0]" } else { "[aout]" };

    cmd.args([
        "-vn",
        "-sn",
        "-dn",
        "-filter_complex",
        &filter_complex,
        "-map",
        out_map,
        "-ac",
        "2",
        "-ar",
        &PLAYBACK_SAMPLE_RATE.to_string(),
        "-f",
        "f32le",
        "pipe:1",
    ])
    .stdout(Stdio::piped())
    .stderr(Stdio::null());

    cmd
}

fn run_audio_feeder(
    slices: Vec<AudioClipSlice>,
    sid: u64,
    session_ref: Arc<AtomicU64>,
    ring: Arc<Mutex<VecDeque<f32>>>,
    active_child: Arc<Mutex<Option<Child>>>,
) {
    let mut cmd = build_audio_mix_command(&slices);
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            log::warn!("Failed to spawn ffmpeg audio preview mixer: {e}");
            return;
        }
    };
    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        return;
    };

    if let Ok(mut slot) = active_child.lock() {
        *slot = Some(child);
    }

    let mut raw = [0u8; 8192];
    let mut rem = Vec::with_capacity(4);

    while session_ref.load(Ordering::Acquire) == sid {
        // Backpressure so ffmpeg never races ahead of speaker playback
        loop {
            if session_ref.load(Ordering::Acquire) != sid {
                break;
            }
            let len = ring.lock().map(|b| b.len()).unwrap_or(0);
            if len < FEEDER_HIGH_WATER {
                break;
            }
            thread::sleep(Duration::from_millis(8));
        }

        if session_ref.load(Ordering::Acquire) != sid {
            break;
        }

        let n = match stdout.read(&mut raw) {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) => break,
        };

        let mut samples = Vec::with_capacity((n + rem.len()) / 4);
        let mut idx = 0usize;
        if !rem.is_empty() {
            let need = 4 - rem.len();
            if n < need {
                rem.extend_from_slice(&raw[..n]);
                continue;
            }
            rem.extend_from_slice(&raw[..need]);
            samples.push(f32::from_le_bytes([rem[0], rem[1], rem[2], rem[3]]));
            rem.clear();
            idx = need;
        }

        let aligned_end = idx + ((n - idx) / 4) * 4;
        for chunk in raw[idx..aligned_end].chunks_exact(4) {
            samples.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        }
        if aligned_end < n {
            rem.extend_from_slice(&raw[aligned_end..n]);
        }

        if let Ok(mut buf) = ring.lock() {
            if session_ref.load(Ordering::Acquire) != sid {
                break;
            }
            for s in samples {
                if buf.len() >= RING_CAPACITY_SAMPLES {
                    buf.pop_front();
                }
                buf.push_back(s);
            }
        }
    }

    if let Ok(mut slot) = active_child.lock() {
        if let Some(mut c) = slot.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

fn build_atempo_chain(speed: f64) -> String {
    let mut rem = speed.clamp(0.1, 100.0);
    if (rem - 1.0).abs() < 1e-3 {
        return "anull".to_string();
    }
    let mut stages = Vec::new();
    while rem > 2.0 {
        stages.push("atempo=2.0".to_string());
        rem /= 2.0;
    }
    while rem < 0.5 {
        stages.push("atempo=0.5".to_string());
        rem /= 0.5;
    }
    stages.push(format!("atempo={rem:.4}"));
    stages.join(",")
}
