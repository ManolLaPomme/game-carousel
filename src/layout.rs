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
/// With fewer cards, a loop would show too little on each side.
const FEWEST_CARDS_IN_A_LOOP: f64 = 7.0;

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
        let zoom = zoom(width, height);
        // As wide as possible with every tile in view, even when the first or last one is selected.
        let step = (width / (2.0 * count - 1.0)).clamp(STEP.0 * zoom, STEP.1 * zoom);
        Self { count, zoom, step, loops: (count - 1.0) * step >= width }
    }

    /// Where to draw tile `index` when the carousel is at `position`.
    pub fn place(&self, index: usize, position: f64) -> Place {
        let offset = offset(index, position, self.count, self.loops);
        let aside = offset.abs().min(1.0);
        Place { x: offset * self.step, scale: self.zoom * (1.0 - (1.0 - SIDE_SCALE) * aside) }
    }
}

/// The same for cards. They touch each other, but for a gap, even while one closes and the next opens.
#[derive(Debug, Clone, Copy)]
pub struct Cards {
    count: f64,
    pub zoom: f64,
    pub height: f64,
    /// Widths of a closed card and of the open one, without what the slant adds.
    pub closed: f64,
    pub open: f64,
    gap: f64,
    /// How many cards there is room for on each side.
    reach: f64,
    pub loops: bool,
}

#[derive(Debug, PartialEq)]
pub struct CardPlace {
    /// Centre of the card, in pixels from the centre of the carousel.
    pub x: f64,
    pub width: f64,
    /// From 0, closed, to 1.
    pub open: f64,
    /// Cards fade away towards the edges of the screen.
    pub opacity: f64,
}

impl Cards {
    /// For `count` cards (at least one) on a carousel of this size.
    pub fn new(count: usize, width: f64, height: f64) -> Self {
        let zoom = zoom(width, height);
        let (closed, open, gap) = (176.0 * zoom, 900.0 * zoom, 16.0 * zoom);
        let count = count as f64;
        let reach = 1.0 + ((width / 2.0 - (open + closed) / 2.0 - gap) / (closed + gap)).max(0.0);
        // In a loop, a card changes sides once it has faded away: earlier on when there are few of them.
        let loops = count >= FEWEST_CARDS_IN_A_LOOP;
        let reach = if loops { reach.min(count / 2.0) } else { reach };
        Self { count, zoom, height: 480.0 * zoom, closed, open, gap, reach, loops }
    }

    /// Where to draw card `index` when the carousel is at `position`.
    pub fn place(&self, index: usize, position: f64) -> CardPlace {
        let offset = offset(index, position, self.count, self.loops);
        let away = offset.abs();
        let open = (1.0 - away).max(0.0);
        let first = (self.open + self.closed) / 2.0 + self.gap;
        let x = away.min(1.0) * first + (away - 1.0).max(0.0) * (self.closed + self.gap);
        CardPlace {
            x: x * offset.signum(),
            width: self.closed + (self.open - self.closed) * open,
            open,
            opacity: (self.reach - away).clamp(0.0, 1.0),
        }
    }
}

fn zoom(width: f64, height: f64) -> f64 {
    (width / REFERENCE.0).min(height / REFERENCE.1).max(MIN_ZOOM)
}

/// How far tile `index` is from the centre, in tiles: the shortest way round a loop.
fn offset(index: usize, position: f64, count: f64, loops: bool) -> f64 {
    let offset = index as f64 - position;
    if loops { (offset + count / 2.0).rem_euclid(count) - count / 2.0 } else { offset }
}

/// The position `steps` further than tile `from`. In a loop it goes on for ever, to turn the right way.
pub fn after(from: i64, steps: i64, count: usize, loops: bool) -> i64 {
    let to = from + steps;
    if loops { to } else { to.rem_euclid(count as i64) }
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
        assert_eq!((after(3, 1, 4, false), after(0, -1, 4, false), after(1, 1, 4, false)), (0, 3, 2));
        assert_eq!((after(19, 1, 20, true), after(0, -1, 20, true)), (20, -1));
        let endless = Layout::new(20, 2560.0, 1440.0);
        assert_eq!(endless.place(3, 5.0), endless.place(3, 45.0));
    }

    #[test]
    fn cards_never_overlap_nor_part_even_on_the_move() {
        for (width, height) in SCREENS {
            for count in 1..=40 {
                let cards = Cards::new(count, width, height);
                for step in 0..=20 {
                    let position = f64::from(step) / 20.0;
                    let mut places: Vec<_> = (0..count).map(|index| cards.place(index, position)).collect();
                    places.sort_by(|a, b| a.x.total_cmp(&b.x));
                    for pair in places.windows(2) {
                        let space = pair[1].x - pair[0].x - (pair[0].width + pair[1].width) / 2.0;
                        assert!((space - cards.gap).abs() < 0.01, "{space} for {count} on {width}");
                    }
                }
            }
        }
    }

    #[test]
    fn cards_change_sides_unseen() {
        for (width, height) in SCREENS {
            for count in 1..=40 {
                let cards = Cards::new(count, width, height);
                assert_eq!(cards.place(0, 0.0).opacity, 1.0);
                if cards.loops {
                    assert_eq!(cards.place(0, count as f64 / 2.0).opacity, 0.0, "{cards:?}");
                }
            }
        }
    }
}
