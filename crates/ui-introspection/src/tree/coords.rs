//! Coordinate spaces and geometry primitives matching `docs/schema.md`.
//!
//! Provides [`Rect`], [`DisplayRect`], [`Origin`], and [`CoordSpace`].
//! All floating-point hashing is deterministic using canonical IEEE 754 bit representations.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::hash::{Hash, Hasher};

/// Canonicalizes floating point bits for deterministic comparison and hashing.
///
/// Ensures +0.0 and -0.0 share identical bits, and NaNs canonicalize to a fixed pattern.
#[inline]
pub(crate) fn canonical_f64_bits(val: f64) -> u64 {
    if val == 0.0 {
        0.0f64.to_bits()
    } else if val.is_nan() {
        0x7ff8_0000_0000_0000_u64
    } else {
        val.to_bits()
    }
}

/// A bounding rectangle in canonical or origin space: `[x, y, width, height]`.
///
/// Serialized as a 4-number JSON array matching `docs/schema.md` §2.
#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    /// Creates a new `Rect`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Converts to a `[x, y, width, height]` array.
    pub const fn to_array(&self) -> [f64; 4] {
        [self.x, self.y, self.width, self.height]
    }

    /// Creates a `Rect` from a `[x, y, width, height]` array.
    pub const fn from_array(arr: [f64; 4]) -> Self {
        Self {
            x: arr[0],
            y: arr[1],
            width: arr[2],
            height: arr[3],
        }
    }

    /// Returns `true` if the bounds are degenerate (width or height <= 0).
    /// Degenerate bounds mark a node as non-actionable.
    pub fn is_degenerate(&self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
}

impl PartialEq for Rect {
    fn eq(&self, other: &Self) -> bool {
        canonical_f64_bits(self.x) == canonical_f64_bits(other.x)
            && canonical_f64_bits(self.y) == canonical_f64_bits(other.y)
            && canonical_f64_bits(self.width) == canonical_f64_bits(other.width)
            && canonical_f64_bits(self.height) == canonical_f64_bits(other.height)
    }
}

impl Eq for Rect {}

impl Hash for Rect {
    fn hash<H: Hasher>(&self, state: &mut H) {
        canonical_f64_bits(self.x).hash(state);
        canonical_f64_bits(self.y).hash(state);
        canonical_f64_bits(self.width).hash(state);
        canonical_f64_bits(self.height).hash(state);
    }
}

impl Serialize for Rect {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        [self.x, self.y, self.width, self.height].serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Rect {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let [x, y, width, height] = <[f64; 4]>::deserialize(deserializer)?;
        Ok(Self {
            x,
            y,
            width,
            height,
        })
    }
}

impl From<[f64; 4]> for Rect {
    fn from(arr: [f64; 4]) -> Self {
        Self::from_array(arr)
    }
}

impl From<Rect> for [f64; 4] {
    fn from(r: Rect) -> Self {
        r.to_array()
    }
}

/// The bounds of the display describing this snapshot.
///
/// Serialized as a 4-number JSON array `[x, y, width, height]`.
#[derive(Clone, Copy, Debug)]
pub struct DisplayRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl DisplayRect {
    /// Creates a new `DisplayRect`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Converts to a `[x, y, width, height]` array.
    pub const fn to_array(&self) -> [f64; 4] {
        [self.x, self.y, self.width, self.height]
    }

    /// Creates a `DisplayRect` from an array.
    pub const fn from_array(arr: [f64; 4]) -> Self {
        Self {
            x: arr[0],
            y: arr[1],
            width: arr[2],
            height: arr[3],
        }
    }

    /// Converts into a [`Rect`].
    pub const fn to_rect(&self) -> Rect {
        Rect::new(self.x, self.y, self.width, self.height)
    }
}

impl PartialEq for DisplayRect {
    fn eq(&self, other: &Self) -> bool {
        canonical_f64_bits(self.x) == canonical_f64_bits(other.x)
            && canonical_f64_bits(self.y) == canonical_f64_bits(other.y)
            && canonical_f64_bits(self.width) == canonical_f64_bits(other.width)
            && canonical_f64_bits(self.height) == canonical_f64_bits(other.height)
    }
}

impl Eq for DisplayRect {}

impl Hash for DisplayRect {
    fn hash<H: Hasher>(&self, state: &mut H) {
        canonical_f64_bits(self.x).hash(state);
        canonical_f64_bits(self.y).hash(state);
        canonical_f64_bits(self.width).hash(state);
        canonical_f64_bits(self.height).hash(state);
    }
}

impl Serialize for DisplayRect {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        [self.x, self.y, self.width, self.height].serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for DisplayRect {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let [x, y, width, height] = <[f64; 4]>::deserialize(deserializer)?;
        Ok(Self {
            x,
            y,
            width,
            height,
        })
    }
}

impl From<Rect> for DisplayRect {
    fn from(r: Rect) -> Self {
        Self {
            x: r.x,
            y: r.y,
            width: r.width,
            height: r.height,
        }
    }
}

impl From<DisplayRect> for Rect {
    fn from(d: DisplayRect) -> Self {
        d.to_rect()
    }
}

/// Coordinate origin convention declared by the snapshot.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// Top-left origin (standard macOS accessibility, Windows logical).
    TopLeft,
    /// Physical pixels desktop coordinate space.
    PhysicalPx,
}

impl Origin {
    /// Returns the wire representation of this origin variant.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::TopLeft => "top_left",
            Self::PhysicalPx => "physical_px",
        }
    }
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Coordinate space declaration accompanying every snapshot, matching `docs/schema.md` §1.
#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub struct CoordSpace {
    /// Origin system: `"top_left"` | `"physical_px"`.
    #[serde(rename = "o")]
    pub origin: Origin,
    /// Logical -> physical pixel multiplier.
    #[serde(rename = "s")]
    pub scale: f64,
    /// The specific display this snapshot describes `[x, y, w, h]`.
    #[serde(rename = "d")]
    pub display: DisplayRect,
    /// Full desktop bounding box in `origin` space `[x, y, w, h]`.
    #[serde(rename = "b")]
    pub bounds: Rect,
}

impl CoordSpace {
    /// Creates a new `CoordSpace`.
    pub const fn new(origin: Origin, scale: f64, display: DisplayRect, bounds: Rect) -> Self {
        Self {
            origin,
            scale,
            display,
            bounds,
        }
    }
}

impl PartialEq for CoordSpace {
    fn eq(&self, other: &Self) -> bool {
        self.origin == other.origin
            && canonical_f64_bits(self.scale) == canonical_f64_bits(other.scale)
            && self.display == other.display
            && self.bounds == other.bounds
    }
}

impl Eq for CoordSpace {}

impl Hash for CoordSpace {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.origin.hash(state);
        canonical_f64_bits(self.scale).hash(state);
        self.display.hash(state);
        self.bounds.hash(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_deterministic_hashing_and_equality() {
        use std::collections::hash_map::DefaultHasher;

        let r1 = Rect::new(0.0, -0.0, 100.5, 200.0);
        let r2 = Rect::new(-0.0, 0.0, 100.5, 200.0);
        assert_eq!(r1, r2);

        let mut h1 = DefaultHasher::new();
        r1.hash(&mut h1);
        let mut h2 = DefaultHasher::new();
        r2.hash(&mut h2);
        assert_eq!(h1.finish(), h2.finish());
    }

    #[test]
    fn coord_space_wire_serialization() {
        let cs = CoordSpace::new(
            Origin::PhysicalPx,
            1.0,
            DisplayRect::new(0.0, 0.0, 2560.0, 1440.0),
            Rect::new(0.0, 0.0, 2560.0, 1440.0),
        );

        let json = serde_json::to_string(&cs).unwrap();
        assert_eq!(
            json,
            r#"{"o":"physical_px","s":1.0,"d":[0.0,0.0,2560.0,1440.0],"b":[0.0,0.0,2560.0,1440.0]}"#
        );

        let deserialized: CoordSpace = serde_json::from_str(&json).unwrap();
        assert_eq!(cs, deserialized);
    }
}
