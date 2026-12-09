use std::fs;
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LutError {
    #[error("Failed to read .cube LUT file: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid .cube LUT format: {0}")]
    Parse(String),
}

/// Parsed 3D Look-Up Table ready for upload to a `wgpu::TextureDimension::D3` (`Rgba8Unorm`).
#[derive(Debug, Clone)]
pub struct Lut3D {
    pub title: String,
    pub size: u32,
    /// Packed `size * size * size` RGBA8 texels ordered by `r` fastest, then `g`, then `b`
    /// (matching the Adobe `.cube` specification and WebGPU 3D texture memory layout).
    pub data_rgba8: Vec<u8>,
}

impl Lut3D {
    /// Generates an identity 2x2x2 3D LUT (used as fallback when no `.cube` file is active).
    pub fn identity(size: u32) -> Self {
        let size = size.clamp(2, 65);
        let mut data = Vec::with_capacity((size * size * size * 4) as usize);
        let denom = (size - 1) as f32;
        for b in 0..size {
            for g in 0..size {
                for r in 0..size {
                    data.push(((r as f32 / denom) * 255.0).round() as u8);
                    data.push(((g as f32 / denom) * 255.0).round() as u8);
                    data.push(((b as f32 / denom) * 255.0).round() as u8);
                    data.push(255);
                }
            }
        }
        Self {
            title: "Identity".to_string(),
            size,
            data_rgba8: data,
        }
    }

    pub fn from_cube_file(path: impl AsRef<Path>) -> Result<Self, LutError> {
        let content = fs::read_to_string(path)?;
        Self::from_cube_str(&content)
    }

    /// Parses standard Adobe `.cube` 3D LUT syntax.
    pub fn from_cube_str(content: &str) -> Result<Self, LutError> {
        let mut title = String::from("Untitled LUT");
        let mut size: Option<u32> = None;
        let mut domain_min = [0.0_f32; 3];
        let mut domain_max = [1.0_f32; 3];
        let mut triplets: Vec<[f32; 3]> = Vec::new();

        for raw_line in content.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(rest) = line.strip_prefix("TITLE") {
                title = rest.trim().trim_matches('"').to_string();
                continue;
            }
            if let Some(rest) = line.strip_prefix("LUT_3D_SIZE") {
                let parsed: u32 = rest
                    .trim()
                    .parse()
                    .map_err(|_| LutError::Parse(format!("Invalid LUT_3D_SIZE: {line}")))?;
                if !(2..=129).contains(&parsed) {
                    return Err(LutError::Parse(format!(
                        "Unsupported LUT_3D_SIZE {parsed} (expected 2..=129)"
                    )));
                }
                size = Some(parsed);
                continue;
            }
            if let Some(rest) = line.strip_prefix("DOMAIN_MIN") {
                let vals = parse_vec3(rest)?;
                domain_min = vals;
                continue;
            }
            if let Some(rest) = line.strip_prefix("DOMAIN_MAX") {
                let vals = parse_vec3(rest)?;
                domain_max = vals;
                continue;
            }
            if line.starts_with("LUT_1D_SIZE") || line.starts_with("LUT_3D_INPUT_RANGE") {
                continue;
            }

            if let Ok(rgb) = parse_vec3(line) {
                triplets.push(rgb);
            }
        }

        let size = size.ok_or_else(|| LutError::Parse("Missing LUT_3D_SIZE".to_string()))?;
        let expected = (size as usize) * (size as usize) * (size as usize);
        if triplets.len() != expected {
            return Err(LutError::Parse(format!(
                "Expected {expected} RGB entries for size {size}, found {}",
                triplets.len()
            )));
        }

        let mut data_rgba8 = Vec::with_capacity(expected * 4);
        for rgb in triplets {
            for ch in 0..3 {
                let span = (domain_max[ch] - domain_min[ch]).max(1e-6);
                let norm = ((rgb[ch] - domain_min[ch]) / span).clamp(0.0, 1.0);
                data_rgba8.push((norm * 255.0).round() as u8);
            }
            data_rgba8.push(255);
        }

        Ok(Self {
            title,
            size,
            data_rgba8,
        })
    }
}

fn parse_vec3(s: &str) -> Result<[f32; 3], LutError> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() < 3 {
        return Err(LutError::Parse(format!("Expected 3 floats, got '{s}'")));
    }
    let a = parts[0]
        .parse::<f32>()
        .map_err(|_| LutError::Parse(format!("Bad float in '{s}'")))?;
    let b = parts[1]
        .parse::<f32>()
        .map_err(|_| LutError::Parse(format!("Bad float in '{s}'")))?;
    let c = parts[2]
        .parse::<f32>()
        .map_err(|_| LutError::Parse(format!("Bad float in '{s}'")))?;
    Ok([a, b, c])
}
