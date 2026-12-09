//! Contadores de líneas.

use std::ops::{Add, AddAssign};

use serde::Serialize;

/// Líneas de código, de comentario y en blanco.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct LineCounts {
    pub code: u64,
    pub comments: u64,
    pub blank: u64,
}

impl LineCounts {
    /// Número total de líneas.
    pub fn total(&self) -> u64 {
        self.code + self.comments + self.blank
    }
}

impl Add for LineCounts {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            code: self.code + other.code,
            comments: self.comments + other.comments,
            blank: self.blank + other.blank,
        }
    }
}

impl AddAssign for LineCounts {
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_counts_add_and_total() {
        let a = LineCounts {
            code: 3,
            comments: 2,
            blank: 1,
        };
        let b = LineCounts {
            code: 1,
            comments: 0,
            blank: 4,
        };
        let mut sum = a + b;
        assert_eq!(
            sum,
            LineCounts {
                code: 4,
                comments: 2,
                blank: 5
            }
        );
        assert_eq!(sum.total(), 11);
        sum += a;
        assert_eq!(sum.code, 7);
        assert_eq!(LineCounts::default().total(), 0);
    }
}
