//! Gesture FIFO datasets and direction detection.

/// Direction of a detected gesture.
///
/// The directions follow the sensor's photodiode layout: rotate the board if
/// they are mirrored in your mounting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Gesture {
    /// Hand moving up.
    Up,
    /// Hand moving down.
    Down,
    /// Hand moving left.
    Left,
    /// Hand moving right.
    Right,
}

/// One gesture FIFO dataset: the level seen by the four directional
/// photodiodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct GestureSample {
    /// Up photodiode.
    pub up: u8,
    /// Down photodiode.
    pub down: u8,
    /// Left photodiode.
    pub left: u8,
    /// Right photodiode.
    pub right: u8,
}

impl GestureSample {
    /// Builds a dataset from the four photodiode levels.
    pub const fn new(up: u8, down: u8, left: u8, right: u8) -> Self {
        Self {
            up,
            down,
            left,
            right,
        }
    }

    /// Decodes a FIFO dataset (`up`, `down`, `left`, `right`).
    pub const fn from_bytes(raw: [u8; 4]) -> Self {
        Self::new(raw[0], raw[1], raw[2], raw[3])
    }

    /// `true` if all four photodiodes are above `threshold`.
    pub const fn is_valid(&self, threshold: u8) -> bool {
        self.up > threshold
            && self.down > threshold
            && self.left > threshold
            && self.right > threshold
    }
}

/// Differential ratio in percent: `100 * (a - b) / (a + b)`.
const fn ratio(a: u8, b: u8) -> i32 {
    let (a, b) = (a as i32, b as i32);
    let sum = a + b;
    if sum == 0 { 0 } else { 100 * (a - b) / sum }
}

/// Finds the direction from the first and the last valid datasets of a
/// gesture. `sensitivity` is the minimum variation of the differential
/// ratio, in percent. The axis with the largest variation wins.
pub const fn detect(first: GestureSample, last: GestureSample, sensitivity: u8) -> Option<Gesture> {
    let ud = ratio(last.up, last.down) - ratio(first.up, first.down);
    let lr = ratio(last.left, last.right) - ratio(first.left, first.right);
    let sens = sensitivity as i32;

    if ud.abs() >= lr.abs() {
        if ud >= sens {
            Some(Gesture::Down)
        } else if ud <= -sens {
            Some(Gesture::Up)
        } else {
            None
        }
    } else if lr >= sens {
        Some(Gesture::Right)
    } else if lr <= -sens {
        Some(Gesture::Left)
    } else {
        None
    }
}

/// Detects a gesture from a sequence of FIFO datasets: datasets with a
/// photodiode at or below `threshold` are ignored, then the first and last
/// remaining ones are compared with [`detect`].
pub fn classify(samples: &[GestureSample], threshold: u8, sensitivity: u8) -> Option<Gesture> {
    let mut valid = samples.iter().filter(|s| s.is_valid(threshold));
    let first = *valid.next()?;
    let last = valid.next_back().copied().unwrap_or(first);
    detect(first, last, sensitivity)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(u: u8, d: u8, l: u8, r: u8) -> GestureSample {
        GestureSample::new(u, d, l, r)
    }

    #[test]
    fn vertical_motion() {
        let up = [s(100, 20, 50, 50), s(60, 60, 50, 50), s(20, 100, 50, 50)];
        assert_eq!(classify(&up, 10, 20), Some(Gesture::Up));
        let down = [s(20, 100, 50, 50), s(60, 60, 50, 50), s(100, 20, 50, 50)];
        assert_eq!(classify(&down, 10, 20), Some(Gesture::Down));
    }

    #[test]
    fn horizontal_motion() {
        let right = [s(50, 50, 20, 100), s(50, 50, 60, 60), s(50, 50, 100, 20)];
        assert_eq!(classify(&right, 10, 20), Some(Gesture::Right));
        let left = [s(50, 50, 100, 20), s(50, 50, 60, 60), s(50, 50, 20, 100)];
        assert_eq!(classify(&left, 10, 20), Some(Gesture::Left));
    }

    #[test]
    fn dominant_axis_wins() {
        let g = [s(90, 30, 55, 45), s(30, 90, 45, 55)];
        assert_eq!(classify(&g, 10, 20), Some(Gesture::Up));
    }

    #[test]
    fn weak_motion_is_ignored() {
        let g = [s(52, 48, 50, 50), s(48, 52, 50, 50)];
        assert_eq!(classify(&g, 10, 20), None);
    }

    #[test]
    fn low_datasets_are_ignored() {
        // The middle dataset is below the threshold and must not be used.
        let g = [s(100, 20, 50, 50), s(0, 0, 0, 0), s(20, 100, 50, 50)];
        assert_eq!(classify(&g, 10, 20), Some(Gesture::Up));
        let none = [s(5, 5, 5, 5), s(0, 0, 0, 0)];
        assert_eq!(classify(&none, 10, 20), None);
        assert_eq!(classify(&[], 10, 20), None);
    }

    #[test]
    fn single_dataset_gives_no_gesture() {
        assert_eq!(classify(&[s(100, 20, 50, 50)], 10, 20), None);
    }

    #[test]
    fn ratio_handles_zero_sum() {
        assert_eq!(ratio(0, 0), 0);
        assert_eq!(ratio(100, 0), 100);
        assert_eq!(ratio(0, 100), -100);
    }

    #[test]
    fn sample_decoding_and_validity() {
        let x = GestureSample::from_bytes([1, 2, 3, 4]);
        assert_eq!(x, s(1, 2, 3, 4));
        assert!(x.is_valid(0));
        assert!(!x.is_valid(1));
    }
}
