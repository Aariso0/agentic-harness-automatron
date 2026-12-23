//! Coordinate spaces and geometry primitives matching `docs/api/schema.md`.
//!
//! Provides [`Rect`], [`DisplayRect`], [`Origin`], and [`CoordSpace`].
//! All floating-point hashing is deterministic using canonical IEEE 754 bit representations.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::hash::{Hash, Hasher};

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

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn to_array(&self) -> [f64; 4] {
        [self.x, self.y, self.width, self.height]
    }

    pub const fn from_array(arr: [f64; 4]) -> Self {
        Self {
            x: arr[0],
            y: arr[1],
            width: arr[2],
            height: arr[3],
        }
    }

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

#[derive(Clone, Copy, Debug)]
pub struct DisplayRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl DisplayRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn to_array(&self) -> [f64; 4] {
        [self.x, self.y, self.width, self.height]
    }

    pub const fn from_array(arr: [f64; 4]) -> Self {
        Self {
            x: arr[0],
            y: arr[1],
            width: arr[2],
            height: arr[3],
        }
    }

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

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    TopLeft,
    PhysicalPx,
}

impl Origin {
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

#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub struct CoordSpace {
    #[serde(rename = "o")]
    pub origin: Origin,
    #[serde(rename = "s")]
    pub scale: f64,
    #[serde(rename = "d")]
    pub display: DisplayRect,
    #[serde(rename = "b")]
    pub bounds: Rect,
}

impl CoordSpace {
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
