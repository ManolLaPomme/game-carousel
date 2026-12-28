//! The colour of an icon, to make a card that goes with it.

use gtk::prelude::*;
use gtk::{gdk, gsk};

const SIDE: i32 = 48;
/// Kinds of colours told apart, around the colour wheel.
const HUES: usize = 12;
/// Below this, a colour looks grey.
const DULL: f32 = 0.18;

/// The main colour of a picture, made deep enough for white text; `None` if it cannot be drawn.
pub fn of(picture: &gdk::Paintable) -> Option<gdk::RGBA> {
    let snapshot = gtk::Snapshot::new();
    picture.snapshot(snapshot.upcast_ref::<gdk::Snapshot>(), SIDE.into(), SIDE.into());
    let node = snapshot.to_node()?;
    let renderer = gsk::CairoRenderer::new();
    renderer.realize(None::<&gdk::Surface>).ok()?;
    let texture = renderer.render_texture(node, None);
    renderer.unrealize();
    let mut download = gdk::TextureDownloader::new(&texture);
    download.set_format(gdk::MemoryFormat::R8g8b8a8);
    let (bytes, stride) = download.download_bytes();
    let row = texture.width() as usize * 4;
    let pixels = bytes.chunks(stride).flat_map(|line| line[..row.min(line.len())].as_chunks::<4>().0);
    Some(main(pixels.copied()))
}

/// The most present vivid hue, or a grey when there is none.
fn main(pixels: impl Iterator<Item = [u8; 4]>) -> gdk::RGBA {
    // Weight, then hue (as a point on the wheel) and saturation of what falls in each part of it.
    let mut parts = [[0f32; 4]; HUES];
    let mut seen = 0.0;
    for [r, g, b, a] in pixels {
        let alpha = f32::from(a) / 255.0;
        seen += alpha;
        let (hue, saturation, value) = hsv(r, g, b);
        if saturation < DULL || value < 0.15 {
            continue;
        }
        let weight = alpha * saturation * value;
        let angle = hue * std::f32::consts::TAU;
        let part = &mut parts[(hue * HUES as f32) as usize % HUES];
        for (total, more) in part.iter_mut().zip([1.0, angle.cos(), angle.sin(), saturation]) {
            *total += more * weight;
        }
    }
    let best = parts.iter().max_by(|a, b| a[0].total_cmp(&b[0])).expect("there are parts");
    // A few coloured pixels do not make a coloured icon.
    if best[0] <= seen * 0.02 {
        return gdk::RGBA::new(0.30, 0.31, 0.34, 1.0);
    }
    let hue = (best[2].atan2(best[1]) / std::f32::consts::TAU).rem_euclid(1.0);
    let saturation = (best[3] / best[0]).clamp(0.35, 0.75);
    rgb(hue, saturation, 0.55)
}

/// Hue, saturation and value, from 0 to 1. GTK can do it, but only once it has a display.
fn hsv(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let [r, g, b] = [r, g, b].map(|part| f32::from(part) / 255.0);
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let range = most - least;
    if range == 0.0 {
        return (0.0, 0.0, most);
    }
    let sixth = if most == r {
        (g - b) / range
    } else if most == g {
        2.0 + (b - r) / range
    } else {
        4.0 + (r - g) / range
    };
    ((sixth / 6.0).rem_euclid(1.0), range / most, most)
}

fn rgb(hue: f32, saturation: f32, value: f32) -> gdk::RGBA {
    let part = |n: f32| {
        let k = (n + hue * 6.0).rem_euclid(6.0);
        value - value * saturation * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    gdk::RGBA::new(part(5.0), part(3.0), part(1.0), 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLEAR: [u8; 4] = [0, 0, 0, 0];

    #[test]
    fn the_vivid_colour_wins_over_white_and_transparency() {
        let icon = [[250, 250, 250, 255]; 60].into_iter().chain([[20, 60, 220, 255]; 30]).chain([CLEAR; 90]);
        let colour = main(icon);
        assert!(colour.blue() > 2.0 * colour.red(), "{colour}");
    }

    #[test]
    fn reds_on_both_ends_of_the_wheel_stay_red() {
        let colour = main([[230, 20, 40, 255], [230, 40, 20, 255], [230, 20, 40, 255]].into_iter());
        assert!(colour.red() > 2.0 * colour.green() && colour.red() > 2.0 * colour.blue(), "{colour}");
    }

    #[test]
    fn a_grey_or_empty_icon_gives_a_grey() {
        for icon in [vec![[90, 90, 92, 255]; 50], vec![CLEAR; 50], vec![]] {
            let colour = main(icon.into_iter());
            assert!((colour.red() - colour.blue()).abs() < 0.05, "{colour}");
        }
    }
}
