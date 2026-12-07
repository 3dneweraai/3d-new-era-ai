//! One job: what it asks for, whether it is within the limits, and how it
//! is rendered.
//!
//! The limits are what bound a job's worst cost (section 12.3 of the plan):
//! a project no larger than [`PROJECT_MAX_BYTES`] (R-I4), an image no larger
//! than its quality allows, at most [`FRAMES_MAX`] frames, and a hard time
//! limit per quality (R-I3). They mirror the price table of the hosted
//! service (`newera-cloud/src/prices.rs`): a price is only safe for the time
//! limit it was set against.

use std::path::Path;
use std::time::{Duration, Instant};

use base64::Engine as _;
use serde::Deserialize;
use serde_json::{Value, json};

/// The largest project a job may bring, bytes.
pub(crate) const PROJECT_MAX_BYTES: u64 = 64 * 1024 * 1024;

/// The most frames one job renders: one second of video at 24 frames a
/// second. A longer video is several jobs, in parallel.
pub(crate) const FRAMES_MAX: usize = 24;

/// The largest video frame, pixels (1280 × 720).
pub(crate) const FRAME_MAX_PIXELS: u64 = 1280 * 720;

/// What to render.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Work {
    /// One photo of the project, as `render_photo` takes it: `view`, `cam`,
    /// `yaw`, `pitch` and `hour` choose the camera and the light.
    Photo {
        quality: String,
        w: u32,
        h: u32,
        #[serde(default)]
        camera: serde_json::Map<String, Value>,
    },
    /// Frames `from..to` of the project's video path, as JPEGs.
    Frames {
        quality: String,
        w: u32,
        h: u32,
        from: usize,
        to: usize,
    },
}

/// A job: where the project is, where the result goes, and what to render.
/// Both links are presigned by the hosted service, so the worker holds no
/// storage credential.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Job {
    pub(crate) project_url: String,
    pub(crate) output_url: String,
    pub(crate) work: Work,
}

/// The largest image a photo quality covers, and its time limit.
fn photo_limits(quality: &str) -> Option<(u64, Duration)> {
    Some(match quality {
        "draft" => (1280 * 960, Duration::from_secs(60)),
        "good" => (1200 * 800, Duration::from_secs(120)),
        "max" => (1920 * 1280, Duration::from_secs(300)),
        _ => return None,
    })
}

/// A stretch of video's time limit, by quality.
fn frames_limit(quality: &str) -> Option<Duration> {
    Some(match quality {
        "draft" => Duration::from_secs(120),
        "good" => Duration::from_secs(450),
        _ => return None,
    })
}

impl Job {
    /// Checks the job against the limits before anything is fetched, and
    /// answers its time limit.
    ///
    /// # Errors
    ///
    /// The limit it goes past, in words.
    pub(crate) fn check(&self) -> Result<Duration, String> {
        for url in [&self.project_url, &self.output_url] {
            if !url.starts_with("https://") {
                return Err("project_url and output_url are https links".into());
            }
        }
        match &self.work {
            Work::Photo { quality, w, h, .. } => {
                let (max, limit) = photo_limits(quality)
                    .ok_or_else(|| format!("quality {quality}: draft, good or max"))?;
                let pixels = u64::from(*w) * u64::from(*h);
                if *w < 16 || *h < 16 || pixels > max {
                    return Err(format!(
                        "{w} × {h} is outside what a {quality} photo covers ({max} pixels)"
                    ));
                }
                Ok(limit)
            }
            Work::Frames {
                quality,
                w,
                h,
                from,
                to,
            } => {
                let limit = frames_limit(quality)
                    .ok_or_else(|| format!("quality {quality}: draft or good"))?;
                if to <= from || to - from > FRAMES_MAX {
                    return Err(format!("frames: from < to, at most {FRAMES_MAX} at a time"));
                }
                let pixels = u64::from(*w) * u64::from(*h);
                if *w < 16 || *h < 16 || pixels > FRAME_MAX_PIXELS {
                    return Err(format!(
                        "{w} × {h} is larger than a video frame may be ({FRAME_MAX_PIXELS} pixels)"
                    ));
                }
                Ok(limit)
            }
        }
    }
}

/// Packs JPEG frames for the hosted service, which joins the stretches into
/// one video: `NEFR`, the count, and each frame's length and bytes (little
/// endian u32).
#[must_use]
pub(crate) fn pack_frames(frames: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + frames.iter().map(|f| f.len() + 4).sum::<usize>());
    out.extend_from_slice(b"NEFR");
    out.extend_from_slice(
        &u32::try_from(frames.len())
            .unwrap_or(u32::MAX)
            .to_le_bytes(),
    );
    for frame in frames {
        out.extend_from_slice(&u32::try_from(frame.len()).unwrap_or(u32::MAX).to_le_bytes());
        out.extend_from_slice(frame);
    }
    out
}

/// Renders the job on the project at `project` (an unpacked `.newera`),
/// within `limit`. Answers the bytes to upload.
///
/// # Errors
///
/// When the project does not open, the render fails, or it runs past its
/// time limit.
pub(crate) fn render(project: &Path, work: &Work, limit: Duration) -> Result<Vec<u8>, String> {
    let started = Instant::now();
    let mut doc = newera_core::Document::new(newera_core::Home::default());
    newera_sh3d::open_file(&mut doc, project)?;
    match work {
        Work::Photo {
            quality,
            w,
            h,
            camera,
        } => {
            let mut args = Value::Object(camera.clone());
            // The renderer stops by itself at `max_s`; what is left of the
            // limit after opening the project is what it gets.
            let left = limit
                .saturating_sub(started.elapsed())
                .as_secs_f64()
                .max(1.0);
            args["quality"] = json!(quality);
            args["w"] = json!(w);
            args["h"] = json!(h);
            args["max_s"] = json!(left);
            let doc = newera_core::SharedDocument::new(doc);
            let result = newera_mcp::call(doc, "render_photo", args)?;
            let value = serde_json::to_value(&result).map_err(|e| e.to_string())?;
            if value["isError"] == true {
                return Err(value["content"][0]["text"]
                    .as_str()
                    .unwrap_or("render_photo failed")
                    .to_owned());
            }
            let data = value["content"]
                .as_array()
                .and_then(|parts| parts.iter().find(|p| p["type"] == "image"))
                .and_then(|p| p["data"].as_str())
                .ok_or("render_photo answered no image")?;
            base64::engine::general_purpose::STANDARD
                .decode(data)
                .map_err(|e| e.to_string())
        }
        Work::Frames { w, h, from, to, .. } => {
            let home = doc.home().clone();
            let assets = doc.asset_dir();
            let video = &home.environment.video;
            let frames = newera_render::video::render_frame_range(
                &home,
                &home.environment.camera_path,
                video.frame_rate,
                video.speed,
                (*w, *h),
                assets.as_deref(),
                *from..*to,
                started + limit,
            )?;
            Ok(pack_frames(&frames))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(work: &Value) -> Job {
        serde_json::from_value(json!({
            "project_url": "https://r2.example/p.newera?sig=1",
            "output_url": "https://r2.example/o?sig=2",
            "work": work,
        }))
        .unwrap()
    }

    /// Every quality has its time limit, and nothing past the limits gets
    /// through to a render (R-I3, R-I4).
    #[test]
    fn the_limits_hold() {
        let good = job(&json!({"kind": "photo", "quality": "good", "w": 1200, "h": 800}));
        assert_eq!(good.check(), Ok(Duration::from_secs(120)));
        let big = job(&json!({"kind": "photo", "quality": "good", "w": 1920, "h": 1280}));
        assert!(big.check().is_err(), "a good photo stops at 1200 × 800");
        let odd = job(&json!({"kind": "photo", "quality": "ultra", "w": 100, "h": 100}));
        assert!(odd.check().is_err());
        let frames = job(
            &json!({"kind": "frames", "quality": "draft", "w": 1280, "h": 720, "from": 0, "to": 24}),
        );
        assert_eq!(frames.check(), Ok(Duration::from_secs(120)));
        let many = job(
            &json!({"kind": "frames", "quality": "draft", "w": 640, "h": 360, "from": 0, "to": 25}),
        );
        assert!(many.check().is_err(), "at most a second a job");
        let mut plain = good;
        plain.output_url = "http://r2.example/o".into();
        assert!(plain.check().is_err(), "links are https");
        assert!(
            serde_json::from_value::<Job>(json!({
                "project_url": "https://a", "output_url": "https://b",
                "work": {"kind": "photo", "quality": "draft", "w": 64, "h": 48, "shell": "rm -rf /"}
            }))
            .is_err(),
            "an unknown field is refused"
        );
    }

    /// Frames come packed with their count and lengths.
    #[test]
    fn frames_are_packed_with_their_lengths() {
        let packed = pack_frames(&[vec![1, 2, 3], vec![4]]);
        assert_eq!(&packed[..4], b"NEFR");
        assert_eq!(u32::from_le_bytes(packed[4..8].try_into().unwrap()), 2);
        assert_eq!(u32::from_le_bytes(packed[8..12].try_into().unwrap()), 3);
        assert_eq!(&packed[12..15], &[1, 2, 3]);
        assert_eq!(packed.len(), 8 + 4 + 3 + 4 + 1);
    }
}
