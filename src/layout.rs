//! Geometry of the carousel: the selected tile is centred, the others follow on both sides.
//!
//! Enough tiles to cover the screen make an endless loop, going past its edges. Fewer make a plain row that
//! slides under the centre, so that no tile ever jumps from one side to the other.

/// Screen for which tiles are drawn at their own size; they grow and shrink with the others.
const REFERENCE: (f64, f64) = (2560.0, 1440.0);
/// Tiles never get smaller than this, however small the screen: names must stay readable.
const MIN_ZOOM: f64 = 0.72;
/// Gap between two tiles, on the reference screen: at most when there is room, at least otherwise.
const STEP: (f64, f64) = (260.0, 380.0);
/// Widest tile on the reference screen: the selected one must not touch its neighbours.
pub const MAX_TILE_WIDTH: f64 = 290.0;
/// Size of the tiles that are not selected, compared with the centred one.
const SIDE_SCALE: f64 = 0.7;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    count: f64,
    zoom: f64,
    step: f64,
    /// Whether the tiles form an endless loop.
    pub loops: bool,
}

#[derive(Debug, PartialEq)]
pub struct Place {
    /// Centre of the tile, in pixels from the centre of the carousel.
    pub x: f64,
    pub scale: f64,
}

impl Layout {
    /// For `count` tiles (at least one) on a carousel of this size.
    pub fn new(count: usize, width: f64, height: f64) -> Self {
        let count = count as f64;
        let zoom = (width / REFERENCE.0).min(height / REFERENCE.1).max(MIN_ZOOM);
        // As wide as possible with every tile in view, even when the first or last one is selected.
        let step = (width / (2.0 * count - 1.0)).clamp(STEP.0 * zoom, STEP.1 * zoom);
        Self { count, zoom, step, loops: (count - 1.0) * step >= width }
    }

    /// Where to draw tile `index` when the carousel is at `position`.
    pub fn place(&self, index: usize, position: f64) -> Place {
        let half = self.count / 2.0;
        let offset = if self.loops {
            // The shortest way round the loop.
            (index as f64 - position + half).rem_euclid(self.count) - half
        } else {
            index as f64 - position
        };
        let aside = offset.abs().min(1.0);
        Place { x: offset * self.step, scale: self.zoom * (1.0 - (1.0 - SIDE_SCALE) * aside) }
    }

    /// The position `steps` further than tile `from`. In a loop it goes on for ever, to turn the right way.
    pub fn after(&self, from: i64, steps: i64) -> i64 {
        let to = from + steps;
        if self.loops { to } else { to.rem_euclid(self.count as i64) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREENS: [(f64, f64); 6] = [
        (1280.0, 720.0),
        (1366.0, 768.0),
        (1920.0, 1080.0),
        (2560.0, 1440.0),
        (3440.0, 1440.0),
        (3840.0, 2160.0),
    ];

    fn each(check: impl Fn(Layout, usize, f64)) {
        for (width, height) in SCREENS {
            for count in 1..=40 {
                check(Layout::new(count, width, height), count, width);
            }
        }
    }

    #[test]
    fn the_selected_tile_is_centred_the_largest_and_touches_no_other() {
        each(|layout, count, _| {
            for selected in 0..count {
                let centre = layout.place(selected, selected as f64);
                assert_eq!(centre.x, 0.0);
                for other in (0..count).filter(|other| *other != selected) {
                    let place = layout.place(other, selected as f64);
                    assert!(place.scale < centre.scale);
                    assert!(place.x.abs() >= MAX_TILE_WIDTH * (place.scale + centre.scale) / 2.0);
                }
            }
        });
    }

    #[test]
    fn a_loop_covers_the_screen_and_changes_ends_out_of_sight() {
        each(|layout, count, width| {
            if layout.loops {
                // Half a loop away: the furthest a tile can be, on one side then on the other.
                let end = layout.place(0, count as f64 / 2.0);
                assert!(end.x.abs() - MAX_TILE_WIDTH * end.scale / 2.0 >= width / 2.0, "{layout:?}");
            }
        });
    }

    #[test]
    fn a_short_row_does_not_loop_and_stays_in_view() {
        for (width, height) in SCREENS {
            for count in 1..=4 {
                let layout = Layout::new(count, width, height);
                assert!(!layout.loops);
                let last = layout.place(count - 1, 0.0);
                assert!(last.x + 104.0 * last.scale <= width / 2.0, "{count} on {width}: {last:?}");
            }
        }
    }

    #[test]
    fn going_past_an_end() {
        let row = Layout::new(4, 2560.0, 1440.0);
        assert_eq!((row.after(3, 1), row.after(0, -1), row.after(1, 1)), (0, 3, 2));
        let endless = Layout::new(20, 2560.0, 1440.0);
        assert_eq!((endless.after(19, 1), endless.after(0, -1)), (20, -1));
        assert_eq!(endless.place(3, 5.0), endless.place(3, 45.0));
    }
}
