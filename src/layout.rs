//! Geometry of the carousel: a loop whose selected tile is centred, all tiles staying in view.

/// Largest gap between two tiles, in pixels.
const MAX_STEP: f64 = 380.0;
/// Size of the tiles that are not selected, compared with the centred one.
const SIDE_SCALE: f64 = 0.7;

#[derive(Debug, PartialEq)]
pub struct Place {
    /// Centre of the tile, in pixels from the centre of the carousel.
    pub x: f64,
    pub scale: f64,
    pub opacity: f64,
}

/// Where to draw tile `index` out of `count` (at least one) when the carousel is at `position`.
pub fn place(index: usize, count: usize, position: f64, width: f64, tile_width: f64) -> Place {
    let count = count as f64;
    // With an even count, one more tile sits on the right than on the left: hence half a step.
    let shift = if count % 2.0 == 0.0 { 0.5 } else { 0.0 };
    let step = MAX_STEP.min(width / (count + 2.0 * shift));
    // Distance to the centre in tiles, taking the shortest way round the loop.
    let offset = (index as f64 - position - shift + count / 2.0).rem_euclid(count) - count / 2.0 + shift;
    let aside = offset.abs().min(1.0);
    let fit = (step / (tile_width * SIDE_SCALE)).min(1.0);
    Place {
        x: offset * step,
        scale: fit * (1.0 - (1.0 - SIDE_SCALE) * aside),
        // A tile going from one end of the loop to the other fades out on the way.
        opacity: (4.0 * (count / 2.0 - (offset - shift).abs())).clamp(0.0, 1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: f64 = 2560.0;

    #[test]
    fn at_rest_every_tile_is_opaque_and_inside_the_screen() {
        for width in [1280.0, 1920.0, WIDTH] {
            for count in 1..=24 {
                for selected in 0..count {
                    for index in 0..count {
                        let p = place(index, count, selected as f64, width, 300.0);
                        assert_eq!(p.opacity, 1.0, "{index}/{count} at {selected}");
                        assert!(p.x.abs() + 150.0 * p.scale <= width / 2.0 + 1e-6, "{index}/{count}: {p:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_selected_tile_is_centred_and_the_largest() {
        for count in 2..=12 {
            let centre = place(1, count, 1.0, WIDTH, 300.0);
            assert_eq!(centre.x, 0.0);
            assert!(
                (0..count)
                    .filter(|i| *i != 1)
                    .all(|i| place(i, count, 1.0, WIDTH, 300.0).scale < centre.scale)
            );
        }
    }

    #[test]
    fn going_round_the_loop_leads_back_to_the_start() {
        for turns in [-3.0, -1.0, 2.0] {
            assert_eq!(place(2, 6, 4.0, WIDTH, 300.0), place(2, 6, 4.0 + 6.0 * turns, WIDTH, 300.0));
        }
    }

    #[test]
    fn a_tile_changing_ends_is_invisible() {
        let hidden = (0..6).filter(|i| place(*i, 6, 0.5, WIDTH, 300.0).opacity == 0.0).count();
        assert_eq!(hidden, 1);
    }
}
