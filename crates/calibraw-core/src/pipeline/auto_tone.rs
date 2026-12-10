//! Conservative, one-step tone suggestions from the displayed luminance
//! histogram. This is a relative correction of the current rendering, not a
//! reconstruction of clipped scene radiance. Repeated applications can refine
//! it after the preview has updated.

use super::ExposureParams;
use crate::color_math::srgb_decode;

/// Suggests Light controls from 256 display-encoded luminance bins. Empty,
/// nearly constant and wholly clipped images are deliberately left unchanged.
/// Percentile tails discard isolated hot pixels and specular highlights.
pub fn auto_tone(histogram: &[u32; 256], current: &ExposureParams) -> Option<ExposureParams> {
    let total: u64 = histogram.iter().map(|&count| u64::from(count)).sum();
    if total == 0 {
        return None;
    }
    let percentile = |fraction: f64| {
        let target = (total as f64 * fraction).ceil() as u64;
        let mut sum = 0_u64;
        for (index, &count) in histogram.iter().enumerate() {
            sum += u64::from(count);
            if sum >= target.max(1) {
                return index as f32 / 255.0;
            }
        }
        1.0
    };
    let low = percentile(0.005);
    let middle = percentile(0.5);
    let high = percentile(0.995);
    if high - low < 4.0 / 255.0 || middle <= 0.0 || middle >= 1.0 {
        return None;
    }
    let exposure_delta = (0.18 / srgb_decode(middle).max(1e-6)).log2();
    // A clipped upper tail must not prompt more exposure. An unclipped tail
    // permits at most 0.98 display white, with at most one EV per application.
    let headroom = (srgb_decode(0.98) / srgb_decode(high).max(1e-6)).log2();
    let delta = exposure_delta.min(headroom).clamp(-1.0, 1.0);
    let mut result = *current;
    result.exposure = (current.exposure + delta).clamp(-5.0, 5.0);
    result.contrast = (current.contrast + (0.75 - (high - low)) * 30.0).clamp(-100.0, 100.0);
    result.blacks = (current.blacks + (0.015 - low) * 100.0).clamp(-100.0, 100.0);
    result.whites = (current.whites + (0.98 - high) * 60.0).clamp(-100.0, 100.0);
    Some(result)
}
