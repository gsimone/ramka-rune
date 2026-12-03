//! The homepage item table (UI-602, UI-603; `D/_components/landing-demo.tsx:57-191`; sizes verified with
//! `sips` on `D/_assets/photos/`). Assets in `demo/assets/ramka-{a…n}.jpg`. Owner: **D-DATA**.
//!
//! The table is the single source of truth for every layout number in §8: item order (viewer and
//! thumbnail order), the intrinsic sizes that drive slide/media geometry (MED-002, UI-610, UI-630),
//! the two tile aspect ratios (UI-603/UI-604), the forced column breaks, and the caption/alt copy.
//! It is a literal port of `visibleImages` + `hiddenImages` in `D/_components/landing-demo.tsx`.

/// One homepage item. Index in [`PHOTOS`] = viewer order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Photo {
    /// `itemId`.
    pub id: &'static str,
    /// File name under `demo/assets/`.
    pub file: &'static str,
    /// Intrinsic size (px) — layout comes from these, never from decode.
    pub width: u32,
    pub height: u32,
    /// Tile aspect (w/h) below md / at ≥md.
    pub aspect_sm: f64,
    pub aspect_md: f64,
    pub caption: &'static str,
    pub alt: &'static str,
    /// Forced column break before this tile (<md, ≥md), UI-603.
    pub break_before_sm: bool,
    pub break_before_md: bool,
    /// Has its own trigger tile (items 12–13 are behind "+2", UI-628).
    pub has_trigger: bool,
}

/// The 14 items, in viewer order (UI-602). Tile aspect classes are the Tailwind `aspect-*`
/// utilities of `D/_components/landing-demo.tsx` resolved to exact fractions (`aspect-square` =
/// 1/1, `aspect-video` = 16/9, `md:aspect-*` overriding below md only where the class says so).
/// `break_before_*` are the `break-before-column` / `md:break-before-column` utilities:
/// <md breaks before items 4 and 8, ≥md before items 3, 6 and 9 (UI-603).
///
/// Items 12–13 have no trigger (UI-628) and therefore no tile: their aspect fields carry their
/// intrinsic ratio and are never read by the page.
pub const PHOTOS: &[Photo] = &[
    Photo {
        id: "meadow",
        file: "ramka-a.jpg",
        width: 1200,
        height: 1600,
        aspect_sm: 3.0 / 2.0,
        aspect_md: 3.0 / 2.0,
        caption: "Golden hour in the meadow",
        alt: "Person standing in a sunlit meadow at golden hour",
        break_before_sm: false,
        break_before_md: false,
        has_trigger: true,
    },
    Photo {
        id: "seashells",
        file: "ramka-b.jpg",
        width: 1600,
        height: 1067,
        aspect_sm: 4.0 / 5.0,
        aspect_md: 4.0 / 5.0,
        caption: "Seashells on the shore",
        alt: "Seashells scattered along the shoreline",
        break_before_sm: false,
        break_before_md: false,
        has_trigger: true,
    },
    Photo {
        id: "beach-walk",
        file: "ramka-j.jpg",
        width: 1600,
        height: 900,
        aspect_sm: 12.0 / 7.0,
        aspect_md: 12.0 / 7.0,
        caption: "Beach walk, kid in tow",
        alt: "Father carrying a child along a sandy beach",
        break_before_sm: false,
        break_before_md: false,
        has_trigger: true,
    },
    Photo {
        id: "curved-facade",
        file: "ramka-c.jpg",
        width: 1600,
        height: 1000,
        aspect_sm: 1.0,
        aspect_md: 1.0,
        caption: "Curved facade, in monochrome",
        alt: "Curved building facade in black and white",
        break_before_sm: false,
        break_before_md: true,
        has_trigger: true,
    },
    Photo {
        id: "above-the-clouds",
        file: "ramka-d.jpg",
        width: 1200,
        height: 1600,
        aspect_sm: 16.0 / 9.0,
        aspect_md: 16.0 / 9.0,
        caption: "Above the clouds at dusk",
        alt: "Airplane crossing a purple sky above the clouds",
        break_before_sm: true,
        break_before_md: false,
        has_trigger: true,
    },
    Photo {
        id: "concrete-tower",
        file: "ramka-k.jpg",
        width: 1200,
        height: 1600,
        aspect_sm: 1.0,
        aspect_md: 16.0 / 15.0,
        caption: "Concrete against a pale sky",
        alt: "Brutalist concrete tower against a pale sky",
        break_before_sm: false,
        break_before_md: false,
        has_trigger: true,
    },
    Photo {
        id: "valley-fog",
        file: "ramka-e.jpg",
        width: 1200,
        height: 1600,
        aspect_sm: 16.0 / 11.0,
        aspect_md: 5.0 / 3.0,
        caption: "Fog rolling over the valley",
        alt: "Fog rolling over dark hills",
        break_before_sm: false,
        break_before_md: true,
        has_trigger: true,
    },
    Photo {
        id: "twin-tunnels",
        file: "ramka-f.jpg",
        width: 1600,
        height: 1000,
        aspect_sm: 4.0 / 5.0,
        aspect_md: 5.0 / 6.0,
        caption: "Twin tunnels from above",
        alt: "Aerial view of a road entering twin forest tunnels",
        break_before_sm: false,
        break_before_md: false,
        has_trigger: true,
    },
    Photo {
        id: "wedding-car",
        file: "ramka-g.jpg",
        width: 1600,
        height: 1000,
        aspect_sm: 4.0 / 3.0,
        aspect_md: 10.0 / 7.0,
        caption: "Through the wedding car window",
        alt: "Bride seen through the windows of a vintage car",
        break_before_sm: true,
        break_before_md: false,
        has_trigger: true,
    },
    Photo {
        id: "city-lights",
        file: "ramka-l.jpg",
        width: 1600,
        height: 1600,
        aspect_sm: 16.0 / 9.0,
        aspect_md: 16.0 / 9.0,
        caption: "City lights, out of focus",
        alt: "Out-of-focus city lights glowing at dusk",
        break_before_sm: false,
        break_before_md: true,
        has_trigger: true,
    },
    Photo {
        id: "husky",
        file: "ramka-n.jpg",
        width: 1200,
        height: 1600,
        aspect_sm: 4.0 / 5.0,
        aspect_md: 4.0 / 5.0,
        caption: "Husky on the lookout",
        alt: "Husky dog in a harness looking into the distance",
        break_before_sm: false,
        break_before_md: false,
        has_trigger: true,
    },
    Photo {
        id: "hoodoos",
        file: "ramka-h.jpg",
        width: 1200,
        height: 1500,
        aspect_sm: 16.0 / 15.0,
        aspect_md: 16.0 / 11.0,
        caption: "Hoodoos under a summer sky — Bryce Canyon",
        alt: "Sandstone hoodoos under a summer sky",
        break_before_sm: false,
        break_before_md: false,
        has_trigger: true,
    },
    Photo {
        id: "first-snow",
        file: "ramka-m.jpg",
        width: 1600,
        height: 1000,
        aspect_sm: 1600.0 / 1000.0,
        aspect_md: 1600.0 / 1000.0,
        caption: "First snow in the forest",
        alt: "Patches of snow on a mossy forest floor",
        break_before_sm: false,
        break_before_md: false,
        has_trigger: false,
    },
    Photo {
        id: "pisa",
        file: "ramka-i.jpg",
        width: 1600,
        height: 1600,
        aspect_sm: 1.0,
        aspect_md: 1.0,
        caption: "The leaning arches of Pisa",
        alt: "The Leaning Tower of Pisa at dusk",
        break_before_sm: false,
        break_before_md: false,
        has_trigger: false,
    },
];

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)]

    use super::*;

    /// UI-602, row for row: index, id, file and intrinsic size.
    const UI_602: [(usize, &str, &str, u32, u32); 14] = [
        (0, "meadow", "ramka-a.jpg", 1200, 1600),
        (1, "seashells", "ramka-b.jpg", 1600, 1067),
        (2, "beach-walk", "ramka-j.jpg", 1600, 900),
        (3, "curved-facade", "ramka-c.jpg", 1600, 1000),
        (4, "above-the-clouds", "ramka-d.jpg", 1200, 1600),
        (5, "concrete-tower", "ramka-k.jpg", 1200, 1600),
        (6, "valley-fog", "ramka-e.jpg", 1200, 1600),
        (7, "twin-tunnels", "ramka-f.jpg", 1600, 1000),
        (8, "wedding-car", "ramka-g.jpg", 1600, 1000),
        (9, "city-lights", "ramka-l.jpg", 1600, 1600),
        (10, "husky", "ramka-n.jpg", 1200, 1600),
        (11, "hoodoos", "ramka-h.jpg", 1200, 1500),
        (12, "first-snow", "ramka-m.jpg", 1600, 1000),
        (13, "pisa", "ramka-i.jpg", 1600, 1600),
    ];

    /// UI-602, caption and alt copy.
    const UI_602_COPY: [(&str, &str); 14] = [
        (
            "Golden hour in the meadow",
            "Person standing in a sunlit meadow at golden hour",
        ),
        (
            "Seashells on the shore",
            "Seashells scattered along the shoreline",
        ),
        (
            "Beach walk, kid in tow",
            "Father carrying a child along a sandy beach",
        ),
        (
            "Curved facade, in monochrome",
            "Curved building facade in black and white",
        ),
        (
            "Above the clouds at dusk",
            "Airplane crossing a purple sky above the clouds",
        ),
        (
            "Concrete against a pale sky",
            "Brutalist concrete tower against a pale sky",
        ),
        ("Fog rolling over the valley", "Fog rolling over dark hills"),
        (
            "Twin tunnels from above",
            "Aerial view of a road entering twin forest tunnels",
        ),
        (
            "Through the wedding car window",
            "Bride seen through the windows of a vintage car",
        ),
        (
            "City lights, out of focus",
            "Out-of-focus city lights glowing at dusk",
        ),
        (
            "Husky on the lookout",
            "Husky dog in a harness looking into the distance",
        ),
        (
            "Hoodoos under a summer sky — Bryce Canyon",
            "Sandstone hoodoos under a summer sky",
        ),
        (
            "First snow in the forest",
            "Patches of snow on a mossy forest floor",
        ),
        (
            "The leaning arches of Pisa",
            "The Leaning Tower of Pisa at dusk",
        ),
    ];

    /// The `aspect-*` utilities of `visibleImages` (UI-602 table columns <md / ≥md).
    const UI_602_ASPECTS: [(f64, f64); 12] = [
        (3.0 / 2.0, 3.0 / 2.0),
        (4.0 / 5.0, 4.0 / 5.0),
        (12.0 / 7.0, 12.0 / 7.0),
        (1.0, 1.0),
        (16.0 / 9.0, 16.0 / 9.0),
        (1.0, 16.0 / 15.0),
        (16.0 / 11.0, 5.0 / 3.0),
        (4.0 / 5.0, 5.0 / 6.0),
        (4.0 / 3.0, 10.0 / 7.0),
        (16.0 / 9.0, 16.0 / 9.0),
        (4.0 / 5.0, 4.0 / 5.0),
        (16.0 / 15.0, 16.0 / 11.0),
    ];

    fn approx(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
    }

    #[test]
    fn ui_602_table_has_fourteen_items_in_viewer_order() {
        assert_eq!(PHOTOS.len(), 14);
        for (i, row) in UI_602.iter().enumerate() {
            let p = &PHOTOS[i];
            assert_eq!(p.id, row.1, "id at {i}");
            assert_eq!(p.file, row.2, "file at {i}");
            assert_eq!((p.width, p.height), (row.3, row.4), "size at {i}");
        }
        // Ids are unique (they are the itemIds / trigger keys).
        for (i, a) in PHOTOS.iter().enumerate() {
            for b in &PHOTOS[i + 1..] {
                assert_ne!(a.id, b.id);
                assert_ne!(a.file, b.file);
            }
        }
    }

    #[test]
    fn ui_602_copy_matches_the_source() {
        for (i, (caption, alt)) in UI_602_COPY.iter().enumerate() {
            assert_eq!(PHOTOS[i].caption, *caption, "caption at {i}");
            assert_eq!(PHOTOS[i].alt, *alt, "alt at {i}");
        }
    }

    #[test]
    fn ui_602_tile_aspects_match_the_tailwind_classes() {
        for (i, (sm, md)) in UI_602_ASPECTS.iter().enumerate() {
            approx(PHOTOS[i].aspect_sm, *sm);
            approx(PHOTOS[i].aspect_md, *md);
        }
        // Hidden items have no tile; their fields carry the intrinsic ratio (UI-628).
        for p in &PHOTOS[12..] {
            approx(p.aspect_sm, p.width as f64 / p.height as f64);
            approx(p.aspect_md, p.aspect_sm);
        }
    }

    #[test]
    fn ui_628_only_the_first_twelve_items_have_triggers() {
        let triggered: Vec<&str> = PHOTOS
            .iter()
            .filter(|p| p.has_trigger)
            .map(|p| p.id)
            .collect();
        assert_eq!(triggered.len(), 12);
        assert_eq!(&triggered[11], &"hoodoos");
        assert!(!PHOTOS[12].has_trigger && !PHOTOS[13].has_trigger);
        // The "+2" tile (index 11) is the last trigger, so it holds the overflow count.
        assert_eq!(PHOTOS.len() - triggered.len(), 2);
    }

    /// UI-603 column assignment, driven by the break flags exactly as the column flow does:
    /// a break before item i starts a new column.
    fn columns(sm: bool) -> Vec<Vec<usize>> {
        let mut out: Vec<Vec<usize>> = Vec::new();
        let mut current: Vec<usize> = Vec::new();
        for (i, p) in PHOTOS.iter().take(12).enumerate() {
            let brk = if sm {
                p.break_before_sm
            } else {
                p.break_before_md
            };
            if brk && !current.is_empty() {
                out.push(std::mem::take(&mut current));
            }
            current.push(i);
        }
        if !current.is_empty() {
            out.push(current);
        }
        out
    }

    #[test]
    fn ui_603_forced_column_breaks() {
        assert_eq!(
            columns(true),
            vec![vec![0, 1, 2, 3], vec![4, 5, 6, 7], vec![8, 9, 10, 11]]
        );
        assert_eq!(
            columns(false),
            vec![vec![0, 1, 2], vec![3, 4, 5], vec![6, 7, 8], vec![9, 10, 11]]
        );
        // No break flags on the hidden items, and none before the first trigger.
        assert!(!PHOTOS[12].break_before_sm && !PHOTOS[12].break_before_md);
        assert!(!PHOTOS[13].break_before_sm && !PHOTOS[13].break_before_md);
        assert!(!PHOTOS[0].break_before_sm && !PHOTOS[0].break_before_md);
    }

    /// UI-630 grid: `S = min(viewport, 1024) − 48`, `c = (S − (n−1)·g)/n`, tile height `c/aspect`.
    fn tile_geometry(viewport: f64, sm: bool) -> (f64, f64, Vec<f64>, Vec<f64>) {
        let section = viewport.min(1024.0) - 48.0;
        let (n, gap) = if sm { (3.0, 8.0) } else { (4.0, 12.0) };
        let c = (section - (n - 1.0) * gap) / n;
        let heights: Vec<f64> = PHOTOS[..12]
            .iter()
            .map(|p| c / if sm { p.aspect_sm } else { p.aspect_md })
            .collect();
        let cols = columns(sm);
        let column_heights: Vec<f64> = cols
            .iter()
            .map(|col| col.iter().map(|&i| heights[i]).sum::<f64>() + (col.len() as f64) * gap)
            .collect();
        (c, gap, heights, column_heights)
    }

    #[test]
    fn ui_630_grid_at_1280() {
        let (c, gap, heights, column_heights) = tile_geometry(1280.0, false);
        approx(c, 235.0);
        approx(gap, 12.0);
        // Tile heights, row for row, from the worked geometry.
        let expected = [
            156.667, 293.75, 137.083, 235.0, 132.188, 220.313, 141.0, 282.0, 164.5, 132.188,
            293.75, 161.563,
        ];
        for (h, e) in heights.iter().zip(expected) {
            assert!((h - e).abs() < 0.001, "{h} != {e}");
        }
        // First-column y offsets: #0 0, #1 168.667, #2 474.417.
        approx(heights[0], 470.0 / 3.0);
        approx(heights[1], 1175.0 / 4.0);
        approx(heights[2], 1645.0 / 12.0);
        approx(heights[0] + 12.0, 168.66666666666666);
        approx(heights[0] + 12.0 + heights[1] + 12.0, 474.41666666666663);
        for ch in &column_heights {
            assert!((ch - 623.5).abs() < 1e-9, "{ch} != 623.5");
        }
        // ≥md column x offsets: 0, 247, 494, 741.
        for (k, x) in [0.0, 247.0, 494.0, 741.0].into_iter().enumerate() {
            approx(x, (c + gap) * k as f64);
        }
    }

    #[test]
    fn ui_630_grid_at_412() {
        let (c, gap, heights, column_heights) = tile_geometry(412.0, true);
        approx(c, 116.0);
        approx(gap, 8.0);
        let expected = [
            77.333, 145.0, 67.667, 116.0, 65.25, 116.0, 79.75, 145.0, 87.0, 65.25, 145.0, 108.75,
        ];
        for (h, e) in heights.iter().zip(expected) {
            assert!((h - e).abs() < 0.001, "{h} != {e}");
        }
        for ch in &column_heights {
            assert!((ch - 438.0).abs() < 1e-9, "{ch} != 438");
        }
        for (k, x) in [0.0, 124.0, 248.0].into_iter().enumerate() {
            approx(x, (c + gap) * k as f64);
        }
    }

    #[test]
    fn ui_630_viewer_slide_widths_at_1280x720() {
        // Snug ≥md: w(r) = min(Vw − 2·32, (Vh − top − bottom)·r) = min(1216, 510·r).
        let content_box_h = 510.0;
        let expected = [
            382.5, 764.76, 906.67, 816.0, 382.5, 382.5, 382.5, 816.0, 816.0, 510.0, 382.5, 408.0,
            816.0, 510.0,
        ];
        for (i, e) in expected.into_iter().enumerate() {
            let p = &PHOTOS[i];
            let r = p.width as f64 / p.height as f64;
            let w = (1280.0f64 - 2.0 * 32.0).min(content_box_h * r);
            assert!((w - e).abs() < 0.01, "slide {i}: {w} != {e}");
        }
        // Leading/trailing spacers: (Vw − w(edge ratio))/2 − 20.
        let leading = (1280.0 - 382.5) / 2.0 - 20.0;
        let trailing = (1280.0 - 510.0) / 2.0 - 20.0;
        approx(leading, 428.75);
        approx(trailing, 365.0);
    }

    #[test]
    fn ui_630_media_at_412x839() {
        // <md snug/bleed: slide width = viewport width; media box = min(412, 637·r) × that/r.
        let content_box_h = 637.0;
        let p = &PHOTOS[0];
        let r = p.width as f64 / p.height as f64;
        let w = 412.0f64.min(content_box_h * r);
        approx(w, 412.0);
        assert!((w / r - 549.333).abs() < 0.001);
        // Slide stride at <md: full width + the 20 px snug gap.
        approx(412.0 + 20.0, 432.0);
    }

    /// Dependency-free JPEG SOF reader: verifies the checked-in assets really have the sizes the
    /// table claims (UI-602; `sips -g pixelWidth -g pixelHeight` in the reference checkout).
    fn jpeg_size(bytes: &[u8]) -> Option<(u32, u32)> {
        if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
            return None;
        }
        let mut i = 2;
        while i + 1 < bytes.len() {
            if bytes[i] != 0xFF {
                return None;
            }
            let mut p = i + 1;
            let mut marker = bytes[p];
            while marker == 0xFF {
                p += 1;
                marker = *bytes.get(p)?;
            }
            i = p + 1;
            match marker {
                0xD8 | 0xD9 | 0x01 | 0xD0..=0xD7 => continue,
                _ => {}
            }
            let len = u16::from_be_bytes([*bytes.get(i)?, *bytes.get(i + 1)?]) as usize;
            if len < 2 || i + len > bytes.len() {
                return None;
            }
            if matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF) {
                if len < 7 {
                    return None;
                }
                let h = u16::from_be_bytes([bytes[i + 3], bytes[i + 4]]) as u32;
                let w = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]) as u32;
                return Some((w, h));
            }
            i += len;
        }
        None
    }

    #[test]
    fn assets_exist_and_match_the_intrinsic_sizes() {
        for p in PHOTOS {
            let path = format!("{}/assets/{}", env!("CARGO_MANIFEST_DIR"), p.file);
            let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
            // The reference files are the picsum originals, not empty placeholders.
            assert!(bytes.len() > 40_000, "{}: {} bytes", p.file, bytes.len());
            assert_eq!(jpeg_size(&bytes), Some((p.width, p.height)), "{}", p.file);
        }
    }
}
