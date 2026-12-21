//! How a reader lays out the pages of a chapter: the rules the client and the Web UI of the server share, so that a
//! chapter opens the same way in both.

use std::ops::{Range, RangeInclusive};

use serde::{Deserialize, Serialize};

use crate::dto::chapter::PageSizeDto;

/// Heights over widths of the pages of a printed book, which auto reads right to left.
const BOOK_RATIOS: RangeInclusive<f64> = 1.3..=1.7;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReadingMode {
    #[default]
    Auto,
    PagedLeftToRight,
    PagedRightToLeft,
    PagedVertical,
    LongStrip,
    LongStripGaps,
}

impl ReadingMode {
    /// In the order the reader lists them.
    pub const ALL: [Self; 6] = [
        Self::Auto,
        Self::PagedLeftToRight,
        Self::PagedRightToLeft,
        Self::PagedVertical,
        Self::LongStrip,
        Self::LongStripGaps,
    ];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|mode| *mode == self).unwrap_or(0)
    }

    /// One page on screen at a time.
    pub fn is_paged(self) -> bool {
        matches!(
            self,
            Self::PagedLeftToRight | Self::PagedRightToLeft | Self::PagedVertical
        )
    }

    /// Whether two pages can be shown side by side.
    pub fn can_pair(self) -> bool {
        matches!(self, Self::PagedLeftToRight | Self::PagedRightToLeft)
    }

    /// The mode a chapter of these pages is shown in: auto goes by the median shape of the pages of a known size.
    pub fn resolve(self, sizes: &[PageSizeDto]) -> Self {
        if self != Self::Auto {
            return self;
        }
        let mut ratios: Vec<f64> = sizes
            .iter()
            .filter(|size| size.width > 0 && size.height > 0)
            .map(|size| f64::from(size.height) / f64::from(size.width))
            .collect();
        ratios.sort_by(f64::total_cmp);
        let middle = ratios.len() / 2;
        let median = match ratios.len() {
            0 => return Self::LongStrip,
            count if count % 2 == 0 => (ratios[middle - 1] + ratios[middle]) / 2.0,
            _ => ratios[middle],
        };
        if BOOK_RATIOS.contains(&median) {
            Self::PagedRightToLeft
        } else {
            Self::LongStrip
        }
    }
}

/// The pages shown together when paired: the first alone, then two by two, a wide page always alone and the pairing
/// starting over after it. `shifted` moves it by one, after each wide page too.
pub fn spreads(sizes: &[PageSizeDto], shifted: bool) -> Vec<Range<usize>> {
    let wide = |page: usize| sizes[page].width > sizes[page].height;
    let mut spreads = Vec::new();
    let mut page = 0;
    let mut alone = !shifted;
    while page < sizes.len() {
        let pair = !alone && !wide(page) && page + 1 < sizes.len() && !wide(page + 1);
        let end = page + if pair { 2 } else { 1 };
        spreads.push(page..end);
        alone = wide(page) && shifted;
        page = end;
    }
    spreads
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pages(sizes: &[(u32, u32)]) -> Vec<PageSizeDto> {
        sizes
            .iter()
            .map(|(width, height)| {
                serde_json::from_value(serde_json::json!({"width": width, "height": height})).unwrap()
            })
            .collect()
    }

    fn auto(sizes: &[(u32, u32)]) -> ReadingMode {
        ReadingMode::Auto.resolve(&pages(sizes))
    }

    #[test]
    fn auto_reads_book_pages_right_to_left() {
        use ReadingMode::{LongStrip, PagedRightToLeft};
        for (height, mode) in [
            (1290, LongStrip),
            (1300, PagedRightToLeft),
            (1700, PagedRightToLeft),
            (1710, LongStrip),
        ] {
            assert_eq!(auto(&[(1000, height)]), mode, "{height}");
        }
        // The median, so a wide spread or a long credits page changes nothing.
        assert_eq!(auto(&[(2000, 1400), (1000, 1500), (1000, 9000)]), PagedRightToLeft);
        // Between the two middle ones.
        assert_eq!(auto(&[(1000, 1000), (1000, 2000)]), PagedRightToLeft);
        // Pages of an unknown size do not count.
        assert_eq!(auto(&[(0, 0), (0, 0), (1000, 3000)]), LongStrip);
        assert_eq!(auto(&[(0, 0)]), LongStrip);
    }

    #[test]
    fn a_chosen_mode_ignores_the_pages() {
        let mode = ReadingMode::PagedVertical.resolve(&pages(&[(1000, 9000)]));
        assert_eq!(mode, ReadingMode::PagedVertical);
    }

    fn sizes(widths: &[u32]) -> Vec<PageSizeDto> {
        widths
            .iter()
            .map(|width| PageSizeDto {
                width: *width,
                height: 1000,
            })
            .collect()
    }

    #[test]
    fn pages_pair_after_the_first_one() {
        let narrow = sizes(&[500; 6]);
        assert_eq!(spreads(&narrow, false), [0..1, 1..3, 3..5, 5..6]);
        assert_eq!(spreads(&narrow, true), [0..2, 2..4, 4..6]);
        assert!(spreads(&[], false).is_empty());
    }

    #[test]
    fn a_wide_page_is_alone() {
        // The third and sixth are wide.
        let pages = sizes(&[500, 500, 1500, 500, 500, 1500, 500]);
        assert_eq!(spreads(&pages, false), [0..1, 1..2, 2..3, 3..5, 5..6, 6..7]);
        // The shift holds after a wide page too.
        assert_eq!(spreads(&pages, true), [0..2, 2..3, 3..4, 4..5, 5..6, 6..7]);
        // An unknown size is not wide.
        assert_eq!(spreads(&sizes(&[500, 0, 0]), false), [0..1, 1..3]);
    }
}
