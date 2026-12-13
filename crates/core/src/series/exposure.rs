//! Camera settings as a series key and a short tag such as `45mm f/4 1/250`.

use crate::metadata::Exposure;

/// Photos with equal keys were shot with the same settings. Focal length is
/// rounded to the millimetre; aperture and shutter snap to a third of a
/// stop. ISO is left out so auto-ISO does not split a series.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct SettingsKey {
    focal_mm: Option<u32>,
    aperture_thirds: Option<i32>,
    shutter_thirds: Option<i32>,
}

fn thirds(value: f64, per_doubling: f64) -> Option<i32> {
    (value.is_finite() && value > 0.0).then(|| (value.log2() * per_doubling).round() as i32)
}

pub fn settings_key(e: &Exposure) -> SettingsKey {
    SettingsKey {
        focal_mm: e
            .focal_length_mm
            .filter(|f| f.is_finite() && *f > 0.0)
            .map(|f| f.round() as u32),
        // f-number is a square root of the light: two stops per f-number doubling.
        aperture_thirds: e.f_number.and_then(|f| thirds(f64::from(f), 6.0)),
        shutter_thirds: e
            .exposure_time
            .filter(|t| t.numerator > 0 && t.denominator > 0)
            .and_then(|t| thirds(t.seconds(), 3.0)),
    }
}

fn trimmed(value: f64) -> String {
    let text = format!("{value:.1}");
    text.strip_suffix(".0").unwrap_or(&text).to_owned()
}

/// `45mm f/4 1/250`; missing parts are left out.
pub fn settings_tag(e: &Exposure) -> String {
    let mut parts = Vec::new();
    if let Some(f) = e.focal_length_mm.filter(|f| f.is_finite() && *f > 0.0) {
        parts.push(format!("{}mm", f.round() as u32));
    }
    if let Some(f) = e.f_number.filter(|f| f.is_finite() && *f > 0.0) {
        parts.push(format!("f/{}", trimmed(f64::from(f))));
    }
    if let Some(t) = e
        .exposure_time
        .filter(|t| t.numerator > 0 && t.denominator > 0)
    {
        let seconds = t.seconds();
        parts.push(if seconds < 1.0 {
            format!("1/{}", (1.0 / seconds).round() as u32)
        } else {
            format!("{}s", trimmed(seconds))
        });
    }
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata::ExposureTime;

    fn exposure(focal: Option<f32>, f: Option<f32>, time: Option<(u32, u32)>) -> Exposure {
        Exposure {
            iso: Some(100),
            f_number: f,
            exposure_time: time.map(|(numerator, denominator)| ExposureTime {
                numerator,
                denominator,
            }),
            focal_length_mm: focal,
        }
    }

    #[test]
    fn tags() {
        let cases = [
            (
                exposure(Some(45.0), Some(4.0), Some((1, 250))),
                "45mm f/4 1/250",
            ),
            (
                exposure(Some(17.0), Some(1.8), Some((1, 600))),
                "17mm f/1.8 1/600",
            ),
            (
                exposure(Some(24.4), Some(5.6), Some((5, 2))),
                "24mm f/5.6 2.5s",
            ),
            (exposure(None, Some(2.8), None), "f/2.8"),
            (exposure(Some(50.0), None, Some((0, 1))), "50mm"),
            (Exposure::default(), ""),
        ];
        for (e, tag) in cases {
            assert_eq!(settings_tag(&e), tag);
        }
    }

    #[test]
    fn keys_ignore_iso_and_rounding_noise_but_split_real_changes() {
        let base = exposure(Some(45.0), Some(4.0), Some((1, 250)));
        let mut other_iso = base;
        other_iso.iso = Some(6400);
        // 1/250 vs 1/248 and f/4 vs f/4.0 rounding: same third of a stop.
        let noisy = exposure(Some(45.3), Some(4.0), Some((1, 248)));
        assert_eq!(settings_key(&base), settings_key(&other_iso));
        assert_eq!(settings_key(&base), settings_key(&noisy));
        for different in [
            exposure(Some(17.0), Some(4.0), Some((1, 250))),
            exposure(Some(45.0), Some(2.8), Some((1, 250))),
            exposure(Some(45.0), Some(4.0), Some((1, 500))),
        ] {
            assert_ne!(settings_key(&base), settings_key(&different));
        }
    }
}
