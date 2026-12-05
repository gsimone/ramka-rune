//! lucide 1.73.0 icons as Rune vector paths: 24×24 viewBox, no fill, stroke `currentColor`, stroke-width 2.25,
//! round caps/joins (UI-615). Owner: **D-DATA**.
//!
//! Source: lucide-react 1.73.0 `dist/esm/icons/{x,zoom-in,zoom-out,gallery-horizontal,rectangle-horizontal}.mjs`
//! (`D/_components/lightbox-chrome.tsx`: X at 18 px, the other four at 16 px, all `strokeWidth={2.25}`).
//! Lucide's default 24 px box is reproduced with `Shape::view_box(24, 24)`; the stroke width is given in points
//! as `2.25 · size / 24`, so it scales with the icon exactly like the SVG attribute (1.6875 px for X at 18,
//! 1.5 px for the rest at 16).

use rune::{Color, El, FillRule, LineCap, Shape, canvas};

/// lucide's viewBox unit size.
const VIEW_BOX: f32 = 24.0;
/// lucide's default stroke-width, in viewBox units (the demo overrides it to 2.25, UI-615).
const STROKE_WIDTH: f32 = 2.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconKind {
    X,
    ZoomIn,
    ZoomOut,
    GalleryHorizontal,
    RectangleHorizontal,
    /// The docs header's theme toggle (light scheme).
    Moon,
    /// The docs header's theme toggle (dark scheme).
    Sun,
}

/// One SVG node of a lucide icon, verbatim from 1.73.0. Lucide ships `path`, `circle`, `line` and
/// `rect` children; they are all stroked (fill none, stroke currentColor, round caps/joins).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Node {
    Path(&'static str),
    Circle {
        cx: f32,
        cy: f32,
        r: f32,
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
    },
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        rx: f32,
    },
}

/// `X`: `<path d="M18 6 6 18"/><path d="m6 6 12 12"/>`.
const X: &[Node] = &[Node::Path("M18 6 6 18"), Node::Path("m6 6 12 12")];

/// `ZoomOut`: `<circle cx="11" cy="11" r="8"/><line x1="21" x2="16.65" y1="21" y2="16.65"/>`
/// `<line x1="8" x2="14" y1="11" y2="11"/>`.
const ZOOM_OUT: &[Node] = &[
    Node::Circle {
        cx: 11.0,
        cy: 11.0,
        r: 8.0,
    },
    Node::Line {
        x1: 21.0,
        y1: 21.0,
        x2: 16.65,
        y2: 16.65,
    },
    Node::Line {
        x1: 8.0,
        y1: 11.0,
        x2: 14.0,
        y2: 11.0,
    },
];

/// `ZoomIn`: ZoomOut plus `<line x1="11" x2="11" y1="8" y2="14"/>` (the plus bar comes last).
const ZOOM_IN: &[Node] = &[
    Node::Circle {
        cx: 11.0,
        cy: 11.0,
        r: 8.0,
    },
    Node::Line {
        x1: 21.0,
        y1: 21.0,
        x2: 16.65,
        y2: 16.65,
    },
    Node::Line {
        x1: 11.0,
        y1: 8.0,
        x2: 11.0,
        y2: 14.0,
    },
    Node::Line {
        x1: 8.0,
        y1: 11.0,
        x2: 14.0,
        y2: 11.0,
    },
];

/// `GalleryHorizontal`: `<path d="M2 3v18"/><rect width="12" height="18" x="6" y="3" rx="2"/>`
/// `<path d="M22 3v18"/>`.
const GALLERY_HORIZONTAL: &[Node] = &[
    Node::Path("M2 3v18"),
    Node::Rect {
        x: 6.0,
        y: 3.0,
        w: 12.0,
        h: 18.0,
        rx: 2.0,
    },
    Node::Path("M22 3v18"),
];

/// `RectangleHorizontal`: `<rect width="20" height="12" x="2" y="6" rx="2"/>` — 1.73.0 geometry.
const RECTANGLE_HORIZONTAL: &[Node] = &[Node::Rect {
    x: 2.0,
    y: 6.0,
    w: 20.0,
    h: 12.0,
    rx: 2.0,
}];

/// `Moon` (lucide-static 1.73.0, `moon.svg`).
const MOON: &[Node] = &[Node::Path(
    "M20.985 12.486a9 9 0 1 1-9.473-9.472c.405-.022.617.46.402.803a6 6 0 0 0 8.268 8.268c.344-.215.825-.004.803.401",
)];

/// `Sun` (lucide-static 1.73.0, `sun.svg`).
const SUN: &[Node] = &[
    Node::Circle {
        cx: 12.0,
        cy: 12.0,
        r: 4.0,
    },
    Node::Path("M12 2v2"),
    Node::Path("M12 20v2"),
    Node::Path("m4.93 4.93 1.41 1.41"),
    Node::Path("m17.66 17.66 1.41 1.41"),
    Node::Path("M2 12h2"),
    Node::Path("M20 12h2"),
    Node::Path("m6.34 17.66-1.41 1.41"),
    Node::Path("m19.07 4.93-1.41 1.41"),
];

fn nodes(kind: IconKind) -> &'static [Node] {
    match kind {
        IconKind::X => X,
        IconKind::ZoomIn => ZOOM_IN,
        IconKind::ZoomOut => ZOOM_OUT,
        IconKind::GalleryHorizontal => GALLERY_HORIZONTAL,
        IconKind::RectangleHorizontal => RECTANGLE_HORIZONTAL,
        IconKind::Moon => MOON,
        IconKind::Sun => SUN,
    }
}

/// `circle` as two 180° arcs starting at the top (12 o'clock), the way lucide renders it.
fn circle_d(cx: f32, cy: f32, r: f32) -> String {
    let top = cy - r;
    format!(
        "M{cx} {top}a{r} {r} 0 1 0 0 {}a{r} {r} 0 1 0 0 -{}",
        2.0 * r,
        2.0 * r
    )
}

/// `line` as a single open move/line subpath.
fn line_d(x1: f32, y1: f32, x2: f32, y2: f32) -> String {
    format!("M{x1} {y1}L{x2} {y2}")
}

/// `rect rx` as a rounded-rectangle path: horizontal edges, then one 90° arc per corner.
fn rect_d(x: f32, y: f32, w: f32, h: f32, rx: f32) -> String {
    let (l, t, r, b) = (x, y, x + w, y + h);
    format!(
        "M{} {t}H{}A{rx} {rx} 0 0 1 {r} {}V{}A{rx} {rx} 0 0 1 {} {b}H{}A{rx} {rx} 0 0 1 {l} {}V{}A{rx} {rx} 0 0 1 {} {t}Z",
        l + rx,
        r - rx,
        t + rx,
        b - rx,
        r - rx,
        l + rx,
        b - rx,
        t + rx,
        l + rx,
    )
}

fn d(node: Node) -> String {
    match node {
        Node::Path(d) => d.to_string(),
        Node::Circle { cx, cy, r } => circle_d(cx, cy, r),
        Node::Line { x1, y1, x2, y2 } => line_d(x1, y1, x2, y2),
        Node::Rect { x, y, w, h, rx } => rect_d(x, y, w, h, rx),
    }
}

/// The icon's stroke geometry at `size` points, in the 24×24 lucide space (the shape's viewBox
/// stretches it to the element's box; stroke widths stay in points, hence the `size / 24` factor).
fn shape(kind: IconKind, size: f32, color: Color) -> Shape {
    let stroke = STROKE_WIDTH * (size / VIEW_BOX);
    let mut shape = Shape::new();
    for node in nodes(kind) {
        match *node {
            // A stroked circle drawn as one closed annulus fill: Rune paints every stroke segment as
            // its own capsule, so a 24-gon circle's overlapping antialiased joints read ~0.2 px
            // thicker than the SVG's single stroked contour at 16 px (AT-H09's SSIM gate). The ring
            // is the same geometry (outer r + w/2, inner r − w/2) with one antialiased boundary.
            Node::Circle { cx, cy, r } => {
                let half = STROKE_WIDTH / 2.0;
                let outer = circle_d(cx, cy, r + half);
                let inner = circle_d(cx, cy, (r - half).max(0.0));
                shape = shape.fill_svg_with(&format!("{outer}{inner}"), FillRule::EvenOdd, color);
            }
            node => shape = shape.stroke_svg(&d(node), stroke, LineCap::Round, color),
        }
    }
    shape.view_box(VIEW_BOX, VIEW_BOX)
}

/// An icon element of `size` px in `color`.
///
/// The icon is decorative in every consumer (lucide glyphs inside labelled buttons are
/// `aria-hidden`, UI-307), so the element is hidden from assistive tech.
pub fn icon(kind: IconKind, size: f32, color: Color) -> El {
    canvas(shape(kind, size, color))
        .size(size, size)
        .a11y_hidden()
}

/// The docs header's GitHub mark (`apps/docs/app/_components/github-icon.tsx`: filled, viewBox 16).
const GITHUB: &str = "M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27s1.36.09 2 .27c1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.01 8.01 0 0 0 16 8c0-4.42-3.58-8-8-8Z";

/// The GitHub mark at `size` points in `color` (decorative).
pub fn github_icon(size: f32, color: Color) -> El {
    canvas(
        Shape::new()
            .fill_svg_with(GITHUB, FillRule::NonZero, color)
            .view_box(16.0, 16.0),
    )
    .size(size, size)
    .a11y_hidden()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)]

    use super::*;
    use rune::shape::Op;

    fn strokes(s: &Shape) -> Vec<(&Vec<[f32; 2]>, f32, LineCap, Color)> {
        s.ops
            .iter()
            .filter_map(|op| match op {
                Op::Stroke {
                    points,
                    width,
                    cap,
                    color,
                    ..
                } => Some((points, *width, *cap, *color)),
                _ => None,
            })
            .collect()
    }

    /// UI-615, element for element, against lucide-react 1.73.0.
    #[test]
    fn ui_615_lucide_node_data() {
        assert_eq!(X.len(), 2);
        assert_eq!(ZOOM_OUT.len(), 3);
        assert_eq!(ZOOM_IN.len(), 4);
        assert_eq!(GALLERY_HORIZONTAL.len(), 3);
        assert_eq!(RECTANGLE_HORIZONTAL.len(), 1);

        // ZoomIn is ZoomOut plus the vertical plus bar, in lucide's order.
        assert_eq!(ZOOM_IN[0], ZOOM_OUT[0]);
        assert_eq!(ZOOM_IN[1], ZOOM_OUT[1]);
        assert_eq!(
            ZOOM_IN[2],
            Node::Line {
                x1: 11.0,
                y1: 8.0,
                x2: 11.0,
                y2: 14.0
            }
        );
        assert_eq!(ZOOM_IN[3], ZOOM_OUT[2]);
        // 1.73.0 RectangleHorizontal, not the later y=5 h=14 geometry.
        assert_eq!(
            RECTANGLE_HORIZONTAL[0],
            Node::Rect {
                x: 2.0,
                y: 6.0,
                w: 20.0,
                h: 12.0,
                rx: 2.0
            }
        );
    }

    /// UI-615: 18 px X, 16 px others, stroke 2.25 viewBox units ⇒ 1.6875 / 1.5 px on screen.
    #[test]
    fn ui_615_stroke_widths_scale_with_size() {
        let color = Color::WHITE;
        let x = shape(IconKind::X, 18.0, color);
        assert_eq!(x.view_box, Some([24.0, 24.0]));
        let sx = strokes(&x);
        assert_eq!(sx.len(), 2);
        for (_, width, cap, c) in &sx {
            assert_eq!(*width, 2.25 * (18.0 / 24.0));
            assert_eq!(*width, 1.6875);
            assert_eq!(*cap, LineCap::Round);
            assert_eq!(*c, color);
        }

        for kind in [
            IconKind::X,
            IconKind::ZoomIn,
            IconKind::ZoomOut,
            IconKind::GalleryHorizontal,
            IconKind::RectangleHorizontal,
        ] {
            let s = shape(kind, 16.0, color);
            // A circle is drawn as one annulus fill (the same stroked geometry, one AA boundary).
            let rings = matches!(kind, IconKind::ZoomIn | IconKind::ZoomOut) as usize;
            let strokes = strokes(&s);
            assert_eq!(strokes.len(), nodes(kind).len() - rings);
            for (_, width, _, _) in strokes {
                assert_eq!(width, 2.25 * (16.0 / 24.0));
                assert_eq!(width, 1.5);
            }
            assert_eq!(s.view_box, Some([24.0, 24.0]));
        }
    }

    /// The X is two strokes with lucide's endpoints, in order.
    #[test]
    fn x_geometry() {
        let s = shape(IconKind::X, 18.0, Color::WHITE);
        let sx = strokes(&s);
        assert_eq!(sx[0].0[0], [18.0, 6.0]);
        assert_eq!(*sx[0].0.last().unwrap(), [6.0, 18.0]);
        assert_eq!(sx[1].0[0], [6.0, 6.0]);
        assert_eq!(*sx[1].0.last().unwrap(), [18.0, 18.0]);
    }

    /// The magnifier circle is r = 8 about (11, 11); the handle ends at (16.65, 16.65).
    #[test]
    fn zoom_geometry() {
        let s = shape(IconKind::ZoomOut, 16.0, Color::WHITE);
        let mut contours = s.ops.iter().find_map(|op| match op {
            Op::FillCompound { contours, .. } => Some(contours.clone()),
            _ => None,
        });
        let ring = contours.take().expect("the circle is an annulus fill");
        assert_eq!(ring.len(), 2, "outer + inner contour");
        // The stroke is 2.25 viewBox units wide: outer r 8 + 1.125, inner r 8 − 1.125.
        for (contour, radius) in [(0usize, 9.125_f32), (1, 6.875)] {
            let points = &ring[contour];
            assert!(
                points.len() > 16,
                "circle flattened to {} points",
                points.len()
            );
            for p in points {
                let d = ((p[0] - 11.0f32).powi(2) + (p[1] - 11.0f32).powi(2)).sqrt();
                assert!(
                    (d - radius).abs() < 0.11,
                    "circle point {p:?} at radius {d}, expected {radius}"
                );
            }
        }
        let sx = strokes(&s);
        let handle = sx[0].0;
        assert_eq!(handle[0], [21.0, 21.0]);
        assert_eq!(*handle.last().unwrap(), [16.65, 16.65]);
        let minus = sx[1].0;
        assert_eq!(minus[0], [8.0, 11.0]);
        assert_eq!(*minus.last().unwrap(), [14.0, 11.0]);

        let s = shape(IconKind::ZoomIn, 16.0, Color::WHITE);
        let sx = strokes(&s);
        assert_eq!(sx[1].0[0], [11.0, 8.0]);
        assert_eq!(*sx[1].0.last().unwrap(), [11.0, 14.0]);
    }

    /// The rounded rects keep lucide's boxes; GalleryHorizontal's outer bars are at x = 2 and 22.
    #[test]
    fn layout_icon_geometry() {
        let check = |kind: IconKind, node_index: usize, x0: f32, y0: f32, x1: f32, y1: f32| {
            let s = shape(kind, 16.0, Color::WHITE);
            let rect = strokes(&s)[node_index].0;
            let mut lo = [f32::INFINITY; 2];
            let mut hi = [f32::NEG_INFINITY; 2];
            for p in rect {
                lo = [lo[0].min(p[0]), lo[1].min(p[1])];
                hi = [hi[0].max(p[0]), hi[1].max(p[1])];
            }
            assert!(
                (lo[0] - x0).abs() < 0.11 && (lo[1] - y0).abs() < 0.11,
                "{kind:?} lo {lo:?}"
            );
            assert!(
                (hi[0] - x1).abs() < 0.11 && (hi[1] - y1).abs() < 0.11,
                "{kind:?} hi {hi:?}"
            );
        };
        // GalleryHorizontal is path/rect/path: the centre rect (node 1) spans x 6…18, y 3…21;
        // RectangleHorizontal is the single rect x 2…22, y 6…18.
        check(IconKind::GalleryHorizontal, 1, 6.0, 3.0, 18.0, 21.0);
        check(IconKind::RectangleHorizontal, 0, 2.0, 6.0, 22.0, 18.0);

        let s = shape(IconKind::GalleryHorizontal, 16.0, Color::WHITE);
        let sx = strokes(&s);
        assert_eq!(sx[0].0, &vec![[2.0, 3.0], [2.0, 21.0]]);
        assert_eq!(sx[2].0, &vec![[22.0, 3.0], [22.0, 21.0]]);
    }
}
