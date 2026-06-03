//! The seven named tend-color tints and their RGB values.
//!
//! Both tend-color (the picker) and tend (the renderer) hardcode this same
//! table. Duplication is fine — seven entries, won't change.

use std::fmt;
use std::str::FromStr;

/// One of the seven named pip colors. `None` is represented by the absence of
/// a `Color`, not by a variant here — the on-disk convention is "file missing
/// = no color", so this enum only enumerates the colored choices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
    Gray,
}

impl Color {
    /// All variants in display order — the order the picker shows them.
    pub const ALL: [Color; 7] = [
        Color::Red,
        Color::Orange,
        Color::Yellow,
        Color::Green,
        Color::Blue,
        Color::Purple,
        Color::Gray,
    ];

    /// Lowercase name used in the on-disk file format.
    pub fn name(self) -> &'static str {
        match self {
            Color::Red => "red",
            Color::Orange => "orange",
            Color::Yellow => "yellow",
            Color::Green => "green",
            Color::Blue => "blue",
            Color::Purple => "purple",
            Color::Gray => "gray",
        }
    }

    /// RGB triple, tuned to harmonize with tend's One Dark-ish state palette.
    pub fn rgb(self) -> (u8, u8, u8) {
        match self {
            Color::Red => (0xE0, 0x6C, 0x75),
            Color::Orange => (0xE5, 0x96, 0x4B),
            Color::Yellow => (0xE5, 0xC0, 0x7B),
            Color::Green => (0x98, 0xC3, 0x79),
            Color::Blue => (0x61, 0xAF, 0xEF),
            Color::Purple => (0xC6, 0x78, 0xDD),
            Color::Gray => (0x5C, 0x63, 0x70),
        }
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for Color {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "red" => Ok(Color::Red),
            "orange" => Ok(Color::Orange),
            "yellow" => Ok(Color::Yellow),
            "green" => Ok(Color::Green),
            "blue" => Ok(Color::Blue),
            "purple" => Ok(Color::Purple),
            "gray" | "grey" => Ok(Color::Gray),
            _ => Err(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_name() {
        for c in Color::ALL {
            assert_eq!(c.name().parse::<Color>().unwrap(), c);
        }
    }

    #[test]
    fn parses_trimmed_and_case_insensitive() {
        assert_eq!("  RED \n".parse::<Color>().unwrap(), Color::Red);
        assert_eq!("Purple".parse::<Color>().unwrap(), Color::Purple);
    }

    #[test]
    fn accepts_grey_as_gray() {
        assert_eq!("grey".parse::<Color>().unwrap(), Color::Gray);
    }

    #[test]
    fn unknown_names_error() {
        assert!("magenta".parse::<Color>().is_err());
        assert!("".parse::<Color>().is_err());
    }
}
