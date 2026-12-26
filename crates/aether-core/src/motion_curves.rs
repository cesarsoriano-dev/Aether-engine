use std::fs;
use std::path::{Path, PathBuf};

use aether_protocol::{MotionCurveMode, StudioMotionPayload};
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::storage::{XdgPaths, write_atomic};

pub const STUDIO_MOTION_FILENAME: &str = "studio_motion.json";
pub const BEZIER_NEWTON_ITERATIONS: usize = 8;
pub const BEZIER_BISECTION_ITERATIONS: usize = 24;
pub const BEZIER_X_MIN: f64 = 0.0;
pub const BEZIER_X_MAX: f64 = 1.0;
pub const BEZIER_Y_MIN: f64 = -1.0;
pub const BEZIER_Y_MAX: f64 = 2.0;
pub const SPRING_STIFFNESS_MIN: f64 = 1.0;
pub const SPRING_STIFFNESS_MAX: f64 = 1000.0;
pub const SPRING_DAMPING_MIN: f64 = 1.0;
pub const SPRING_DAMPING_MAX: f64 = 100.0;
pub const SPRING_MASS_MIN: f64 = 0.1;
pub const SPRING_MASS_MAX: f64 = 10.0;
pub const STUDIO_DURATION_MIN_MS: u32 = 50;
pub const STUDIO_DURATION_MAX_MS: u32 = 3000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpringDampingRegime {
    Underdamped,
    CriticallyDamped,
    Overdamped,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CubicBezierCurve {
    #[serde(default = "default_x1")]
    pub x1: f64,
    #[serde(default = "default_y1")]
    pub y1: f64,
    #[serde(default = "default_x2")]
    pub x2: f64,
    #[serde(default = "default_y2")]
    pub y2: f64,
}

const fn default_x1() -> f64 {
    0.22
}
const fn default_y1() -> f64 {
    1.0
}
const fn default_x2() -> f64 {
    0.36
}
const fn default_y2() -> f64 {
    1.0
}

impl Default for CubicBezierCurve {
    fn default() -> Self {
        Self {
            x1: default_x1(),
            y1: default_y1(),
            x2: default_x2(),
            y2: default_y2(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpringParams {
    #[serde(default = "default_stiffness")]
    pub stiffness: f64,
    #[serde(default = "default_damping")]
    pub damping: f64,
    #[serde(default = "default_mass")]
    pub mass: f64,
}

const fn default_stiffness() -> f64 {
    280.0
}
const fn default_damping() -> f64 {
    24.0
}
const fn default_mass() -> f64 {
    1.0
}

impl Default for SpringParams {
    fn default() -> Self {
        Self {
            stiffness: default_stiffness(),
            damping: default_damping(),
            mass: default_mass(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StudioMotionConfig {
    #[serde(default)]
    pub mode: MotionCurveMode,
    #[serde(default)]
    pub bezier: CubicBezierCurve,
    #[serde(default)]
    pub spring: SpringParams,
    #[serde(default = "default_duration_ms")]
    pub duration_ms: u32,
}

const fn default_duration_ms() -> u32 {
    420
}

impl Default for StudioMotionConfig {
    fn default() -> Self {
        Self {
            mode: MotionCurveMode::Bezier,
            bezier: CubicBezierCurve::default(),
            spring: SpringParams::default(),
            duration_ms: default_duration_ms(),
        }
    }
}

pub fn validate_cubic_bezier(curve: &CubicBezierCurve) -> Result<(), CoreError> {
    let vals = [curve.x1, curve.y1, curve.x2, curve.y2];
    if !vals.iter().all(|v| v.is_finite()) {
        return Err(CoreError::CatalogError(
            "cubic bezier parameters must be finite".to_owned(),
        ));
    }
    if !(BEZIER_X_MIN..=BEZIER_X_MAX).contains(&curve.x1)
        || !(BEZIER_X_MIN..=BEZIER_X_MAX).contains(&curve.x2)
    {
        return Err(CoreError::CatalogError(
            "cubic bezier x1 and x2 must lie within [0, 1]".to_owned(),
        ));
    }
    if !(BEZIER_Y_MIN..=BEZIER_Y_MAX).contains(&curve.y1)
        || !(BEZIER_Y_MIN..=BEZIER_Y_MAX).contains(&curve.y2)
    {
        return Err(CoreError::CatalogError(
            "cubic bezier y1 and y2 must lie within [-1, 2]".to_owned(),
        ));
    }
    Ok(())
}

pub fn validate_spring_params(params: &SpringParams) -> Result<(), CoreError> {
    let vals = [params.stiffness, params.damping, params.mass];
    if !vals.iter().all(|v| v.is_finite()) {
        return Err(CoreError::CatalogError(
            "spring parameters must be finite".to_owned(),
        ));
    }
    if !(SPRING_STIFFNESS_MIN..=SPRING_STIFFNESS_MAX).contains(&params.stiffness) {
        return Err(CoreError::CatalogError(
            "spring stiffness must lie within [1, 1000]".to_owned(),
        ));
    }
    if !(SPRING_DAMPING_MIN..=SPRING_DAMPING_MAX).contains(&params.damping) {
        return Err(CoreError::CatalogError(
            "spring damping must lie within [1, 100]".to_owned(),
        ));
    }
    if !(SPRING_MASS_MIN..=SPRING_MASS_MAX).contains(&params.mass) {
        return Err(CoreError::CatalogError(
            "spring mass must lie within [0.1, 10]".to_owned(),
        ));
    }
    Ok(())
}

pub fn validate_studio_motion(config: &StudioMotionConfig) -> Result<(), CoreError> {
    validate_cubic_bezier(&config.bezier)?;
    validate_spring_params(&config.spring)?;
    if !(STUDIO_DURATION_MIN_MS..=STUDIO_DURATION_MAX_MS).contains(&config.duration_ms) {
        return Err(CoreError::CatalogError(
            "studio motion duration_ms must lie within [50, 3000]".to_owned(),
        ));
    }
    Ok(())
}

fn cubic_bezier_axis(p1: f64, p2: f64, u: f64) -> f64 {
    let inv = 1.0 - u;
    3.0 * inv * inv * u * p1 + 3.0 * inv * u * u * p2 + u * u * u
}

fn cubic_bezier_derivative(p1: f64, p2: f64, u: f64) -> f64 {
    let inv = 1.0 - u;
    3.0 * inv * inv * p1 + 6.0 * inv * u * (p2 - p1) + 3.0 * u * u * (1.0 - p2)
}

pub fn evaluate_cubic_bezier(curve: &CubicBezierCurve, t: f64) -> Result<f64, CoreError> {
    validate_cubic_bezier(curve)?;
    if !t.is_finite() {
        return Err(CoreError::CatalogError(
            "bezier evaluation t must be finite".to_owned(),
        ));
    }
    let clamped = t.clamp(0.0, 1.0);
    if clamped == 0.0 {
        return Ok(0.0);
    }
    if clamped == 1.0 {
        return Ok(1.0);
    }

    let mut u = clamped;
    let mut converged = false;
    for _ in 0..BEZIER_NEWTON_ITERATIONS {
        let err = cubic_bezier_axis(curve.x1, curve.x2, u) - clamped;
        if err.abs() < 1e-7 {
            converged = true;
            break;
        }
        let deriv = cubic_bezier_derivative(curve.x1, curve.x2, u);
        if deriv.abs() < 1e-6 {
            break;
        }
        let next = u - (err / deriv);
        if !(0.0..=1.0).contains(&next) {
            break;
        }
        u = next;
    }

    if !converged {
        let mut lo = 0.0;
        let mut hi = 1.0;
        u = 0.5;
        for _ in 0..BEZIER_BISECTION_ITERATIONS {
            let x = cubic_bezier_axis(curve.x1, curve.x2, u);
            if (x - clamped).abs() < 1e-7 {
                break;
            }
            if x < clamped {
                lo = u;
            } else {
                hi = u;
            }
            u = 0.5 * (lo + hi);
        }
    }

    Ok(cubic_bezier_axis(curve.y1, curve.y2, u))
}

pub fn classify_spring_regime(params: &SpringParams) -> Result<SpringDampingRegime, CoreError> {
    validate_spring_params(params)?;
    let zeta = params.damping / (2.0 * (params.stiffness * params.mass).sqrt());
    if zeta < 1.0 - 1e-6 {
        Ok(SpringDampingRegime::Underdamped)
    } else if zeta > 1.0 + 1e-6 {
        Ok(SpringDampingRegime::Overdamped)
    } else {
        Ok(SpringDampingRegime::CriticallyDamped)
    }
}

pub fn evaluate_spring_analytical(
    params: &SpringParams,
    elapsed_secs: f64,
) -> Result<f64, CoreError> {
    validate_spring_params(params)?;
    if !elapsed_secs.is_finite() {
        return Err(CoreError::CatalogError(
            "spring elapsed_secs must be finite".to_owned(),
        ));
    }
    if elapsed_secs <= 0.0 {
        return Ok(0.0);
    }

    let omega0 = (params.stiffness / params.mass).sqrt();
    let zeta = params.damping / (2.0 * (params.stiffness * params.mass).sqrt());
    let t = elapsed_secs;

    let value = if zeta < 1.0 - 1e-6 {
        let omega_d = omega0 * (1.0 - zeta * zeta).sqrt();
        let decay = (-zeta * omega0 * t).exp();
        1.0 - decay * ((omega_d * t).cos() + (zeta * omega0 / omega_d) * (omega_d * t).sin())
    } else if zeta > 1.0 + 1e-6 {
        let gamma = omega0 * (zeta * zeta - 1.0).sqrt();
        let r1 = -zeta * omega0 + gamma;
        let r2 = -zeta * omega0 - gamma;
        1.0 - (r2 * (r1 * t).exp() - r1 * (r2 * t).exp()) / (r2 - r1)
    } else {
        let decay = (-omega0 * t).exp();
        1.0 - decay * (1.0 + omega0 * t)
    };

    Ok(value)
}

#[must_use]
pub fn studio_motion_state_path(xdg: &XdgPaths) -> PathBuf {
    xdg.state_generated_dir().join(STUDIO_MOTION_FILENAME)
}

pub fn load_studio_motion_config(path: &Path) -> Result<StudioMotionConfig, CoreError> {
    if !path.exists() {
        return Ok(StudioMotionConfig::default());
    }
    let raw = fs::read_to_string(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let parsed: StudioMotionConfig =
        serde_json::from_str(&raw).map_err(aether_protocol::ProtocolError::from)?;
    validate_studio_motion(&parsed)?;
    Ok(parsed)
}

pub fn save_studio_motion_config_atomic(
    path: &Path,
    config: &StudioMotionConfig,
) -> Result<(), CoreError> {
    validate_studio_motion(config)?;
    let bytes = serde_json::to_vec_pretty(config).map_err(aether_protocol::ProtocolError::from)?;
    write_atomic(path, &bytes)
}

#[must_use]
pub fn studio_motion_to_payload(config: &StudioMotionConfig) -> StudioMotionPayload {
    StudioMotionPayload {
        mode: config.mode,
        x1_milli: (config.bezier.x1 * 1000.0).round() as i32,
        y1_milli: (config.bezier.y1 * 1000.0).round() as i32,
        x2_milli: (config.bezier.x2 * 1000.0).round() as i32,
        y2_milli: (config.bezier.y2 * 1000.0).round() as i32,
        stiffness_tenths: (config.spring.stiffness * 10.0).round().max(0.0) as u32,
        damping_tenths: (config.spring.damping * 10.0).round().max(0.0) as u32,
        mass_tenths: (config.spring.mass * 10.0).round().max(0.0) as u32,
        duration_ms: config.duration_ms,
    }
}

pub fn studio_motion_from_payload(
    payload: &StudioMotionPayload,
) -> Result<StudioMotionConfig, CoreError> {
    let config = StudioMotionConfig {
        mode: payload.mode,
        bezier: CubicBezierCurve {
            x1: f64::from(payload.x1_milli) / 1000.0,
            y1: f64::from(payload.y1_milli) / 1000.0,
            x2: f64::from(payload.x2_milli) / 1000.0,
            y2: f64::from(payload.y2_milli) / 1000.0,
        },
        spring: SpringParams {
            stiffness: f64::from(payload.stiffness_tenths) / 10.0,
            damping: f64::from(payload.damping_tenths) / 10.0,
            mass: f64::from(payload.mass_tenths) / 10.0,
        },
        duration_ms: payload.duration_ms,
    };
    validate_studio_motion(&config)?;
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_bezier_endpoints_linear_and_overshoot_cleanly()
    -> Result<(), Box<dyn std::error::Error>> {
        let linear = CubicBezierCurve {
            x1: 0.0,
            y1: 0.0,
            x2: 1.0,
            y2: 1.0,
        };
        assert_eq!(evaluate_cubic_bezier(&linear, 0.0)?, 0.0);
        assert_eq!(evaluate_cubic_bezier(&linear, 1.0)?, 1.0);
        assert!((evaluate_cubic_bezier(&linear, 0.35)? - 0.35).abs() < 1e-6);

        let overshoot = CubicBezierCurve {
            x1: 0.34,
            y1: 1.56,
            x2: 0.64,
            y2: 1.0,
        };
        assert!(evaluate_cubic_bezier(&overshoot, 0.5)? > 1.0);
        assert_eq!(evaluate_cubic_bezier(&overshoot, 0.0)?, 0.0);
        assert_eq!(evaluate_cubic_bezier(&overshoot, 1.0)?, 1.0);
        Ok(())
    }

    #[test]
    fn evaluates_underdamped_critically_damped_and_overdamped_springs()
    -> Result<(), Box<dyn std::error::Error>> {
        let under = SpringParams {
            stiffness: 300.0,
            damping: 10.0,
            mass: 1.0,
        };
        assert_eq!(
            classify_spring_regime(&under)?,
            SpringDampingRegime::Underdamped
        );
        let peak_under = (1..=40)
            .map(|i| evaluate_spring_analytical(&under, f64::from(i) * 0.02))
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .fold(0.0_f64, f64::max);
        assert!(peak_under > 1.05);
        assert!((evaluate_spring_analytical(&under, 2.0)? - 1.0).abs() < 1e-3);

        let critical = SpringParams {
            stiffness: 100.0,
            damping: 20.0,
            mass: 1.0,
        };
        assert_eq!(
            classify_spring_regime(&critical)?,
            SpringDampingRegime::CriticallyDamped
        );
        let crit_samples = (0..=40)
            .map(|i| evaluate_spring_analytical(&critical, f64::from(i) * 0.02))
            .collect::<Result<Vec<_>, _>>()?;
        assert!(crit_samples.iter().all(|&v| (0.0..=1.0001).contains(&v)));
        assert!((evaluate_spring_analytical(&critical, 2.0)? - 1.0).abs() < 1e-4);

        let over = SpringParams {
            stiffness: 100.0,
            damping: 50.0,
            mass: 1.0,
        };
        assert_eq!(
            classify_spring_regime(&over)?,
            SpringDampingRegime::Overdamped
        );
        let over_mid = evaluate_spring_analytical(&over, 0.25)?;
        let crit_mid = evaluate_spring_analytical(&critical, 0.25)?;
        assert!(over_mid > 0.0 && over_mid < crit_mid);
        assert!((evaluate_spring_analytical(&over, 4.0)? - 1.0).abs() < 1e-2);
        Ok(())
    }

    #[test]
    fn rejects_nan_infinity_and_out_of_range_parameters() {
        let bad_bezier_cases = [
            CubicBezierCurve {
                x1: f64::NAN,
                y1: 0.0,
                x2: 0.5,
                y2: 1.0,
            },
            CubicBezierCurve {
                x1: 0.2,
                y1: f64::INFINITY,
                x2: 0.5,
                y2: 1.0,
            },
            CubicBezierCurve {
                x1: -0.01,
                y1: 0.0,
                x2: 0.5,
                y2: 1.0,
            },
            CubicBezierCurve {
                x1: 0.5,
                y1: 0.0,
                x2: 1.01,
                y2: 1.0,
            },
            CubicBezierCurve {
                x1: 0.5,
                y1: -1.1,
                x2: 0.5,
                y2: 1.0,
            },
            CubicBezierCurve {
                x1: 0.5,
                y1: 0.0,
                x2: 0.5,
                y2: 2.1,
            },
        ];
        for case in bad_bezier_cases {
            assert!(validate_cubic_bezier(&case).is_err());
        }

        let bad_spring_cases = [
            SpringParams {
                stiffness: f64::NAN,
                damping: 20.0,
                mass: 1.0,
            },
            SpringParams {
                stiffness: f64::NEG_INFINITY,
                damping: 20.0,
                mass: 1.0,
            },
            SpringParams {
                stiffness: 0.5,
                damping: 20.0,
                mass: 1.0,
            },
            SpringParams {
                stiffness: 1001.0,
                damping: 20.0,
                mass: 1.0,
            },
            SpringParams {
                stiffness: 200.0,
                damping: 0.5,
                mass: 1.0,
            },
            SpringParams {
                stiffness: 200.0,
                damping: 101.0,
                mass: 1.0,
            },
            SpringParams {
                stiffness: 200.0,
                damping: 20.0,
                mass: 0.05,
            },
            SpringParams {
                stiffness: 200.0,
                damping: 20.0,
                mass: 10.5,
            },
        ];
        for case in bad_spring_cases {
            assert!(validate_spring_params(&case).is_err());
        }
    }

    #[test]
    fn supports_backward_compatible_json_and_refuses_to_overwrite_corrupt_file()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let legacy = tmp.path().join("legacy_motion.json");
        fs::write(&legacy, "{}")?;
        let loaded = load_studio_motion_config(&legacy)?;
        assert_eq!(loaded, StudioMotionConfig::default());

        let corrupt = tmp.path().join("corrupt_motion.json");
        let raw_bad = "{ broken";
        fs::write(&corrupt, raw_bad)?;
        assert!(load_studio_motion_config(&corrupt).is_err());
        assert_eq!(fs::read_to_string(&corrupt)?, raw_bad);

        let target = tmp.path().join("studio_motion.json");
        let custom = StudioMotionConfig {
            mode: MotionCurveMode::Spring,
            bezier: CubicBezierCurve {
                x1: 0.3,
                y1: 1.4,
                x2: 0.7,
                y2: 1.0,
            },
            spring: SpringParams {
                stiffness: 320.0,
                damping: 18.0,
                mass: 1.2,
            },
            duration_ms: 550,
        };
        save_studio_motion_config_atomic(&target, &custom)?;
        let reloaded = load_studio_motion_config(&target)?;
        assert_eq!(reloaded, custom);
        let payload = studio_motion_to_payload(&custom);
        assert_eq!(studio_motion_from_payload(&payload)?, custom);
        Ok(())
    }
}
