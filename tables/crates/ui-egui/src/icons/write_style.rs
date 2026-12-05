//! Home-tab icons drawn as Write draws its own (rounded line work on a 20×20 grid, a matte accent
//! and soft washes), so Table's Home tab reads like Write's. Original artwork, drawn in code.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

use super::Icon;

struct Pen<'a> {
    p: &'a Painter,
    r: Rect,
    c: Color32,
    w: f32,
}

impl Pen<'_> {
    fn s(&self) -> f32 {
        self.r.width().min(self.r.height()) / 20.0
    }
    fn pt(&self, x: f32, y: f32) -> Pos2 {
        let s = self.s();
        let o = self.r.center() - vec2(10.0 * s, 10.0 * s);
        pos2(o.x + x * s, o.y + y * s)
    }
    fn stroke(&self, c: Color32) -> Stroke {
        Stroke::new(self.w * self.s(), c)
    }
    fn line(&self, pts: &[(f32, f32)]) {
        self.line_c(pts, self.c);
    }
    fn line_c(&self, pts: &[(f32, f32)], c: Color32) {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| self.pt(x, y)).collect();
        let r = self.w * self.s() / 2.0;
        for q in &v {
            self.p.circle_filled(*q, r, c);
        }
        self.p.add(Shape::line(v, self.stroke(c)));
    }
    fn closed(&self, pts: &[(f32, f32)], c: Color32) {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| self.pt(x, y)).collect();
        self.p.add(Shape::closed_line(v, self.stroke(c)));
    }
    fn fill(&self, pts: &[(f32, f32)], c: Color32) {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| self.pt(x, y)).collect();
        self.p.add(Shape::convex_polygon(v, c, Stroke::NONE));
    }
    fn rrect(&self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, c: Color32) {
        let rect = Rect::from_min_max(self.pt(x0, y0), self.pt(x1, y1));
        self.p.rect_stroke(rect, r * self.s(), self.stroke(c), egui::StrokeKind::Middle);
    }
    fn frrect(&self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, c: Color32) {
        self.p.rect_filled(Rect::from_min_max(self.pt(x0, y0), self.pt(x1, y1)), r * self.s(), c);
    }
    fn tint(c: Color32) -> Color32 {
        c.linear_multiply(0.16)
    }
    fn arc(&self, cx: f32, cy: f32, r: f32, a0: f32, a1: f32, c: Color32) {
        let n = 16;
        let pts: Vec<(f32, f32)> = (0..=n)
            .map(|i| {
                let t = a0 + (a1 - a0) * i as f32 / n as f32;
                (cx + r * t.cos(), cy + r * t.sin())
            })
            .collect();
        self.line_c(&pts, c);
    }
    fn circle(&self, x: f32, y: f32, r: f32, c: Color32) {
        self.p.circle_stroke(self.pt(x, y), r * self.s(), self.stroke(c));
    }
    fn fcircle(&self, x: f32, y: f32, r: f32, c: Color32) {
        self.p.circle_filled(self.pt(x, y), r * self.s(), c);
    }
    fn text(&self, x: f32, y: f32, size: f32, t: &str, c: Color32, bold: bool) {
        let fam = if bold { crate::theme::CELL_BOLD } else { crate::theme::CELL };
        let font = egui::FontId::new(size * self.s(), egui::FontFamily::Name(fam.into()));
        self.p.text(self.pt(x, y), egui::Align2::CENTER_CENTER, t, font, c);
    }
    fn lines(&self, x0: f32, x1: f32, ys: &[f32]) {
        for y in ys {
            self.line(&[(x0, *y), (x1, *y)]);
        }
    }
}

/// Draws `icon` the way Write draws its counterpart and returns true, or returns false when
/// Write has no counterpart (the caller then draws Table's own).
pub(super) fn paint(p: &Painter, rect: Rect, icon: Icon, c: Color32, a: Color32, red: Color32, yellow: Color32) -> bool {
    let pen = Pen { p, r: rect, c, w: 1.15 };
    match icon {
        Icon::Paste => {
            let board = super::matte(Color32::from_rgb(0xC9, 0x8B, 0x5A));
            pen.frrect(2.5, 3.5, 14.0, 18.0, 2.2, board.linear_multiply(0.38));
            pen.rrect(2.5, 3.5, 14.0, 18.0, 2.2, c);
            pen.frrect(5.2, 2.2, 11.3, 5.6, 1.4, c);
            pen.circle(8.25, 1.9, 1.0, c);
            let paper = Color32::from_rgb(0xFF, 0xFC, 0xF6);
            let sheet = [(8.5, 7.5), (14.2, 7.5), (17.8, 11.1), (17.8, 18.8), (8.5, 18.8)];
            pen.fill(&sheet, paper);
            pen.fill(&sheet, Pen::tint(a));
            pen.closed(&sheet, a);
            pen.line_c(&[(14.2, 7.5), (14.2, 11.1), (17.8, 11.1)], a);
            pen.line_c(&[(10.8, 13.6), (15.4, 13.6)], c);
            pen.line_c(&[(10.8, 16.2), (14.0, 16.2)], c);
        }
        Icon::Cut => {
            pen.circle(6.0, 15.0, 2.6, c);
            pen.circle(14.0, 15.0, 2.6, a);
            pen.line(&[(7.6, 13.0), (14.5, 3.0)]);
            pen.line(&[(12.4, 13.0), (5.5, 3.0)]);
        }
        Icon::Copy => {
            pen.rrect(3.0, 3.0, 12.5, 12.5, 2.0, c);
            pen.frrect(7.5, 7.5, 17.0, 17.0, 2.0, Pen::tint(a));
            pen.rrect(7.5, 7.5, 17.0, 17.0, 2.0, a);
        }
        Icon::Brush => {
            pen.frrect(3.5, 3.0, 15.0, 8.0, 1.6, Pen::tint(a));
            pen.rrect(3.5, 3.0, 15.0, 8.0, 1.6, a);
            pen.line(&[(15.0, 5.5), (17.0, 5.5), (17.0, 10.5), (10.0, 10.5), (10.0, 12.5)]);
            pen.frrect(8.6, 12.5, 11.4, 18.5, 1.2, c);
        }
        Icon::Bold => pen.text(10.0, 10.5, 15.0, "B", c, true),
        Icon::Italic => {
            pen.line(&[(12.0, 4.0), (8.0, 16.0)]);
            pen.line(&[(9.0, 4.0), (15.0, 4.0)]);
            pen.line(&[(5.0, 16.0), (11.0, 16.0)]);
        }
        Icon::Underline => {
            pen.line(&[(6.0, 3.5), (6.0, 9.5)]);
            pen.line(&[(14.0, 3.5), (14.0, 9.5)]);
            pen.arc(10.0, 9.5, 4.0, 0.0, std::f32::consts::PI, c);
            pen.line_c(&[(4.5, 17.0), (15.5, 17.0)], a);
        }
        Icon::Strike => {
            pen.text(10.0, 10.0, 12.0, "ab", c, false);
            pen.line_c(&[(3.0, 10.5), (17.0, 10.5)], a);
        }
        Icon::FontColor => {
            pen.text(10.0, 9.0, 14.0, "A", c, false);
            pen.frrect(2.5, 16.5, 17.5, 19.0, 1.2, red);
        }
        Icon::Fill => {
            pen.fill(&[(4.0, 9.0), (10.0, 15.0), (16.0, 9.0)], Pen::tint(a));
            pen.closed(&[(4.0, 9.0), (10.0, 3.0), (16.0, 9.0), (10.0, 15.0)], c);
            pen.line_c(&[(17.0, 11.0), (17.0, 13.0)], a);
            pen.fcircle(17.0, 13.6, 1.3, a);
            pen.frrect(2.5, 16.5, 17.5, 19.0, 1.2, yellow);
        }
        Icon::Borders => {
            for y in [3.0, 10.0, 17.0] {
                for x in [3.0, 6.5, 10.0, 13.5, 17.0] {
                    pen.fcircle(x, y, 0.6, c);
                }
            }
            for x in [3.0, 10.0, 17.0] {
                for y in [6.5, 13.5] {
                    pen.fcircle(x, y, 0.6, c);
                }
            }
            pen.line_c(&[(3.0, 17.0), (17.0, 17.0)], a);
        }
        Icon::AlignLeft => {
            pen.lines(3.5, 16.5, &[4.0, 10.0, 16.0]);
            pen.lines(3.5, 11.5, &[7.0, 13.0]);
        }
        Icon::AlignCenter => {
            pen.lines(3.5, 16.5, &[4.0, 10.0, 16.0]);
            pen.lines(6.5, 13.5, &[7.0, 13.0]);
        }
        Icon::AlignRight => {
            pen.lines(3.5, 16.5, &[4.0, 10.0, 16.0]);
            pen.lines(8.5, 16.5, &[7.0, 13.0]);
        }
        Icon::IndentDec | Icon::IndentInc => {
            pen.lines(9.5, 16.5, &[7.5, 12.5]);
            pen.lines(3.5, 16.5, &[3.5, 16.5]);
            if icon == Icon::IndentInc {
                pen.line_c(&[(3.5, 7.0), (6.5, 10.0), (3.5, 13.0)], a);
            } else {
                pen.line_c(&[(6.5, 7.0), (3.5, 10.0), (6.5, 13.0)], a);
            }
        }
        Icon::Eraser => {
            pen.fill(&[(4.0, 13.0), (8.0, 9.0), (12.0, 13.0), (8.0, 17.0)], Pen::tint(a));
            pen.closed(&[(4.0, 13.0), (12.0, 5.0), (16.0, 9.0), (8.0, 17.0)], a);
            pen.line_c(&[(8.0, 9.0), (12.0, 13.0)], a);
            pen.line(&[(8.0, 17.0), (17.0, 17.0)]);
        }
        Icon::Find => {
            pen.frrect(3.0, 3.0, 13.0, 13.0, 5.0, Pen::tint(a));
            pen.circle(8.0, 8.0, 5.0, c);
            pen.line_c(&[(11.8, 11.8), (16.5, 16.5)], a);
        }
        Icon::SortFilter => {
            pen.text(6.0, 5.5, 7.0, "A", c, true);
            pen.text(6.0, 14.5, 7.0, "Z", c, true);
            pen.line_c(&[(14.0, 3.0), (14.0, 17.0)], a);
            pen.line_c(&[(11.5, 14.5), (14.0, 17.0), (16.5, 14.5)], a);
        }
        Icon::Sum => {
            pen.line(&[(15.0, 5.5), (15.0, 3.5), (4.5, 3.5), (10.5, 10.0), (4.5, 16.5), (15.0, 16.5), (15.0, 14.5)]);
            pen.fcircle(15.0, 10.0, 1.2, a);
        }
        _ => return false,
    }
    true
}
