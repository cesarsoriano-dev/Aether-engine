//! Strictly validated domain contracts for the native Screenshot & Annotation Studio.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::error::ProtocolError;
use crate::types::HexColor;

/// Validated non-empty crop rectangle in physical image pixels (`width > 0 && height > 0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "RawCropRect", into = "RawCropRect")]
pub struct CropRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct RawCropRect {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

impl CropRect {
    /// Validates and constructs a non-empty [`CropRect`].
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Result<Self, ProtocolError> {
        if width == 0 || height == 0 {
            return Err(ProtocolError::InvalidCropRect { width, height });
        }
        Ok(Self {
            x,
            y,
            width,
            height,
        })
    }

    /// Validates that the crop rectangle fits completely inside `image_width x image_height`.
    pub const fn validate_within(
        self,
        image_width: u32,
        image_height: u32,
    ) -> Result<Self, ProtocolError> {
        let Some(end_x) = self.x.checked_add(self.width) else {
            return Err(ProtocolError::CropRectOutOfBounds {
                width: image_width,
                height: image_height,
            });
        };
        let Some(end_y) = self.y.checked_add(self.height) else {
            return Err(ProtocolError::CropRectOutOfBounds {
                width: image_width,
                height: image_height,
            });
        };
        if end_x > image_width || end_y > image_height {
            return Err(ProtocolError::CropRectOutOfBounds {
                width: image_width,
                height: image_height,
            });
        }
        Ok(self)
    }
}

impl TryFrom<RawCropRect> for CropRect {
    type Error = ProtocolError;

    fn try_from(raw: RawCropRect) -> Result<Self, Self::Error> {
        Self::new(raw.x, raw.y, raw.width, raw.height)
    }
}

impl From<CropRect> for RawCropRect {
    fn from(value: CropRect) -> Self {
        Self {
            x: value.x,
            y: value.y,
            width: value.width,
            height: value.height,
        }
    }
}

/// Validated annotation stroke width in pixels (`2..=12`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "u8", into = "u8")]
pub struct AnnotationStrokeWidth(u8);

impl AnnotationStrokeWidth {
    /// Minimum allowed stroke width in physical pixels.
    pub const MIN_PX: u8 = 2;
    /// Maximum allowed stroke width in physical pixels.
    pub const MAX_PX: u8 = 12;
    /// Standard default stroke width in pixels.
    pub const DEFAULT_PX: u8 = 4;

    /// Validates and constructs an [`AnnotationStrokeWidth`] within `2..=12`.
    pub const fn new(px: u8) -> Result<Self, ProtocolError> {
        if px < Self::MIN_PX || px > Self::MAX_PX {
            return Err(ProtocolError::InvalidAnnotationStrokeWidth(px));
        }
        Ok(Self(px))
    }

    /// Returns the validated pixel thickness.
    #[must_use]
    pub const fn value(self) -> u8 {
        self.0
    }
}

impl Default for AnnotationStrokeWidth {
    fn default() -> Self {
        Self(Self::DEFAULT_PX)
    }
}

impl TryFrom<u8> for AnnotationStrokeWidth {
    type Error = ProtocolError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<AnnotationStrokeWidth> for u8 {
    fn from(value: AnnotationStrokeWidth) -> Self {
        value.0
    }
}

/// Curated annotation color palette anchored on the active theme's `primary` accent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct AnnotationColor(HexColor);

impl AnnotationColor {
    /// Alert red annotation color (`#f87171`).
    pub const ALERT_RED_HEX: &'static str = "#f87171";
    /// Warm amber annotation color (`#fbbf24`).
    pub const AMBER_HEX: &'static str = "#fbbf24";
    /// Pure white annotation color (`#ffffff`).
    pub const PURE_WHITE_HEX: &'static str = "#ffffff";

    /// Creates an annotation color from a validated [`HexColor`].
    #[must_use]
    pub const fn new(color: HexColor) -> Self {
        Self(color)
    }

    /// Returns the inner [`HexColor`].
    #[must_use]
    pub const fn as_hex(&self) -> &HexColor {
        &self.0
    }
}

/// Physical pixel point inside the captured image coordinate space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImagePoint {
    pub x: u32,
    pub y: u32,
}

/// Typed vector/raster annotation operation applied in physical pixels before export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum AnnotationOp {
    Rectangle {
        x: u32,
        y: u32,
        width: u32,
        height: u32,
        color: HexColor,
        #[serde(default)]
        stroke_width: AnnotationStrokeWidth,
    },
    Arrow {
        start_x: u32,
        start_y: u32,
        end_x: u32,
        end_y: u32,
        color: HexColor,
        #[serde(default)]
        stroke_width: AnnotationStrokeWidth,
    },
    Freehand {
        points: Vec<ImagePoint>,
        color: HexColor,
        #[serde(default)]
        stroke_width: AnnotationStrokeWidth,
    },
    Pixelate {
        x: u32,
        y: u32,
        width: u32,
        height: u32,
        #[serde(default = "default_pixelate_block")]
        block_size: u8,
    },
}

const fn default_pixelate_block() -> u8 {
    14
}

/// Final export destination chosen by the user in the native Screenshot Studio.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ScreenshotExportAction {
    CopyOnly,
    SaveOnly,
    #[default]
    SaveAndCopy,
}

/// Initial presentation mode of the native Screenshot Studio overlay.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ScreenshotCaptureMode {
    #[default]
    RegionEditor,
    FullScreenPreview,
}

/// Active ephemeral screenshot capture session hydrated into `ActiveState`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScreenshotSessionInfo {
    pub session_id: u64,
    pub image_path: String,
    pub image_width: u32,
    pub image_height: u32,
    pub mode: ScreenshotCaptureMode,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_rect_rejects_zero_width() {
        assert!(CropRect::new(10, 10, 0, 100).is_err());
    }

    #[test]
    fn crop_rect_rejects_zero_height() {
        assert!(CropRect::new(10, 10, 100, 0).is_err());
    }

    #[test]
    fn crop_rect_rejects_region_exceeding_image_bounds() -> Result<(), ProtocolError> {
        let crop = CropRect::new(100, 50, 200, 100)?;
        assert!(crop.validate_within(250, 200).is_err());
        Ok(())
    }

    #[test]
    fn crop_rect_accepts_region_within_image_bounds() -> Result<(), ProtocolError> {
        let crop = CropRect::new(50, 50, 150, 100)?;
        assert_eq!(crop.validate_within(200, 200).ok(), Some(crop));
        Ok(())
    }

    #[test]
    fn annotation_stroke_width_rejects_below_minimum() {
        assert!(AnnotationStrokeWidth::new(1).is_err());
    }

    #[test]
    fn annotation_stroke_width_rejects_above_maximum() {
        assert!(AnnotationStrokeWidth::new(13).is_err());
    }
}
