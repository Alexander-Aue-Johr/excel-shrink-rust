//! Centerline bounds for the two connector presets observed in Heat Pump.
//!
//! This is not a capture qualification. The caller must additionally bound
//! stroke, line markers and effects, close package metadata, match the complete
//! native census and contain every padded source/native path in measured areas.
use super::super::capture_layout::Geometry;
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};

const MAX_COORDINATE_POINTS: f64 = 1_000_000_000.0;
const MAX_ADJUSTMENT: u32 = 1_000_000;

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub(super) struct Transform {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
    pub rotation_degrees: u32,
    pub flip_horizontal: bool,
    pub flip_vertical: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(tag = "preset", rename_all = "snake_case")]
pub(super) enum Connector {
    Straight,
    Bent { adjustment: i32 },
}

pub(super) fn centerline_bounds(transform: Transform, connector: Connector) -> Result<Geometry> {
    ensure!(
        [
            transform.left,
            transform.top,
            transform.width,
            transform.height
        ]
        .iter()
        .all(|value| value.is_finite() && value.abs() <= MAX_COORDINATE_POINTS)
            && transform.width >= 0.0
            && transform.height >= 0.0
            && (transform.width > 0.0 || transform.height > 0.0),
        "Invalid connector transform extent"
    );
    ensure!(
        matches!(transform.rotation_degrees, 0 | 90 | 180 | 270),
        "Unsupported connector rotation"
    );
    let points = local_path(transform.width, transform.height, connector)?;
    let mut left = f64::INFINITY;
    let mut top = f64::INFINITY;
    let mut right = f64::NEG_INFINITY;
    let mut bottom = f64::NEG_INFINITY;
    for point in points {
        let (x, y) = transformed_point(point, transform);
        left = left.min(x);
        top = top.min(y);
        right = right.max(x);
        bottom = bottom.max(y);
    }
    Geometry {
        left,
        top,
        width: right - left,
        height: bottom - top,
    }
    .validate()
}

fn local_path(width: f64, height: f64, connector: Connector) -> Result<Vec<(f64, f64)>> {
    Ok(match connector {
        Connector::Straight => vec![(0.0, 0.0), (width, height)],
        Connector::Bent { adjustment } => {
            ensure!(
                adjustment.unsigned_abs() <= MAX_ADJUSTMENT,
                "Connector guide exceeds budget"
            );
            // DrawingML bentConnector3: x1 = w * adj1 / 100000. The guide
            // is not clamped to the frame; actual inputs use values outside it.
            let bend = width * f64::from(adjustment) / 100_000.0;
            vec![(0.0, 0.0), (bend, 0.0), (bend, height), (width, height)]
        }
    })
}

fn transformed_point((x, y): (f64, f64), transform: Transform) -> (f64, f64) {
    let mut x = x - transform.width / 2.0;
    let mut y = y - transform.height / 2.0;
    if transform.flip_horizontal {
        x = -x;
    }
    if transform.flip_vertical {
        y = -y;
    }
    let (x, y) = match transform.rotation_degrees {
        0 => (x, y),
        90 => (-y, x),
        180 => (-x, -y),
        270 => (y, -x),
        _ => unreachable!("Rotation was validated before transforming points"),
    };
    (
        transform.left + transform.width / 2.0 + x,
        transform.top + transform.height / 2.0 + y,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transform() -> Transform {
        Transform {
            left: 10.0,
            top: 20.0,
            width: 10.0,
            height: 20.0,
            rotation_degrees: 0,
            flip_horizontal: false,
            flip_vertical: false,
        }
    }

    #[test]
    fn out_of_frame_bends_are_not_clamped() -> Result<()> {
        assert_eq!(
            centerline_bounds(
                transform(),
                Connector::Bent {
                    adjustment: 200_000
                }
            )?,
            Geometry {
                left: 10.0,
                top: 20.0,
                width: 20.0,
                height: 20.0
            }
        );
        assert_eq!(
            centerline_bounds(
                transform(),
                Connector::Bent {
                    adjustment: -100_000
                }
            )?,
            Geometry {
                left: 0.0,
                top: 20.0,
                width: 20.0,
                height: 20.0
            }
        );
        let outside_sheet = Connector::Bent {
            adjustment: -200_000,
        };
        assert!(centerline_bounds(transform(), outside_sheet).is_err());
        Ok(())
    }

    #[test]
    fn flips_precede_the_quarter_turn_about_the_frame_center() -> Result<()> {
        let rotated = Transform {
            rotation_degrees: 90,
            ..transform()
        };
        let bent = Connector::Bent {
            adjustment: 200_000,
        };
        assert_eq!(
            centerline_bounds(rotated, bent)?,
            Geometry {
                left: 5.0,
                top: 25.0,
                width: 20.0,
                height: 20.0
            }
        );
        let flipped = Transform {
            flip_horizontal: true,
            flip_vertical: true,
            ..rotated
        };
        assert_eq!(
            centerline_bounds(flipped, bent)?,
            Geometry {
                left: 5.0,
                top: 15.0,
                width: 20.0,
                height: 20.0
            }
        );
        Ok(())
    }

    #[test]
    fn degenerate_lines_and_negative_pre_rotation_offsets_remain_observable() -> Result<()> {
        let horizontal = Transform {
            height: 0.0,
            ..transform()
        };
        assert_eq!(
            centerline_bounds(horizontal, Connector::Straight)?.height,
            0.0
        );
        let signed = Transform {
            left: 1051.125,
            top: -53.25,
            width: 21.75,
            height: 264.75,
            rotation_degrees: 90,
            flip_horizontal: true,
            flip_vertical: true,
        };
        let bounds = centerline_bounds(
            signed,
            Connector::Bent {
                adjustment: 172_727,
            },
        )?;
        assert!(bounds.top > 0.0 && bounds.top < 68.25);
        assert_eq!(bounds.width, 264.75);
        assert!(bounds.height > signed.width);
        Ok(())
    }

    #[test]
    fn unknown_rotations_extents_and_large_guides_reject() {
        for invalid in [
            Transform {
                rotation_degrees: 45,
                ..transform()
            },
            Transform {
                width: -1.0,
                ..transform()
            },
            Transform {
                top: f64::NAN,
                ..transform()
            },
            Transform {
                left: f64::INFINITY,
                ..transform()
            },
            Transform {
                width: 0.0,
                height: 0.0,
                ..transform()
            },
        ] {
            assert!(centerline_bounds(invalid, Connector::Straight).is_err());
        }
        for adjustment in [i32::MIN, i32::MAX, 1_000_001, -1_000_001] {
            assert!(centerline_bounds(transform(), Connector::Bent { adjustment }).is_err());
        }
    }
}
