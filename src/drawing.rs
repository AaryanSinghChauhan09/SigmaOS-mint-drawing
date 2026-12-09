//! Drawing-application document model (Xournal++-inspired):
//! pages, layers, pressure-sensitive strokes, annotations,
//! and an undo stack.
#![forbid(unsafe_code)]

/// A point on a stroke with pressure (0.0–1.0) and optional speed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
    pub pressure: f32,
}

/// Stroke style: pen/highlighter/eraser-ish kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrokeKind {
    Pen,
    Highlighter,
    Eraser,
    Pencil,
    Unknown,
}

impl StrokeKind {
    pub fn parse(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "pen" => Self::Pen,
            "highlighter" | "marker" => Self::Highlighter,
            "eraser" => Self::Eraser,
            "pencil" => Self::Pencil,
            _ => Self::Unknown,
        }
    }
}

/// A drawn stroke on a layer.
#[derive(Debug, Clone)]
pub struct Stroke {
    pub id: u64,
    pub kind: StrokeKind,
    /// Color as #rrggbb or named.
    pub color: String,
    /// Width in page units.
    pub width: f64,
    pub points: Vec<Point>,
    /// Whether it was recognized as a shape (line/rect/ellipse).
    pub recognized: bool,
}

impl Stroke {
    /// Bounding box of the stroke.
    pub fn bounds(&self) -> Option<(f64, f64, f64, f64)> {
        if self.points.is_empty() {
            return None;
        }
        let mut min_x = f64::MAX;
        let mut min_y = f64::MAX;
        let mut max_x = f64::MIN;
        let mut max_y = f64::MIN;
        for p in &self.points {
            min_x = min_x.min(p.x);
            min_y = min_y.min(p.y);
            max_x = max_x.max(p.x);
            max_y = max_y.max(p.y);
        }
        Some((min_x, min_y, max_x, max_y))
    }

    /// Approximate length of the polyline.
    pub fn length(&self) -> f64 {
        self.points
            .windows(2)
            .map(|w| {
                let dx = w[1].x - w[0].x;
                let dy = w[1].y - w[0].y;
                (dx * dx + dy * dy).sqrt()
            })
            .sum()
    }
}

/// Non-stroke annotations: text, highlight rects, images.
#[derive(Debug, Clone)]
pub enum Annotation {
    Text {
        x: f64,
        y: f64,
        content: String,
        font_size: f64,
        color: String,
    },
    Rect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        color: String,
        filled: bool,
    },
    Image {
        path: String,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
    },
}

/// A layer containing strokes and annotations.
#[derive(Debug, Clone, Default)]
pub struct Layer {
    pub name: String,
    pub visible: bool,
    pub strokes: Vec<Stroke>,
    pub annotations: Vec<Annotation>,
}

/// A page with background (PDF/image) and layers.
#[derive(Debug, Clone)]
pub struct Page {
    pub width: f64,
    pub height: f64,
    /// Background path (pdf/image) if any.
    pub background: Option<String>,
    pub layers: Vec<Layer>,
}

impl Page {
    pub fn new(w: f64, h: f64) -> Self {
        Self {
            width: w,
            height: h,
            background: None,
            layers: vec![Layer {
                name: "Layer 1".into(),
                visible: true,
                strokes: Vec::new(),
                annotations: Vec::new(),
            }],
        }
    }

    /// All strokes across visible layers.
    pub fn visible_strokes(&self) -> Vec<&Stroke> {
        self.layers
            .iter()
            .filter(|l| l.visible)
            .flat_map(|l| l.strokes.iter())
            .collect()
    }
}

/// The whole document.
#[derive(Debug, Default)]
pub struct Document {
    pub title: String,
    pub pages: Vec<Page>,
    /// Undo stack: serialized page states.
    pub undo: Vec<Vec<Page>>,
    pub redo: Vec<Vec<Page>>,
    /// Max undo depth.
    pub max_undo: usize,
}

impl Document {
    pub fn new() -> Self {
        Self {
            title: String::new(),
            pages: vec![Page::new(595.0, 842.0)], // A4-ish
            undo: Vec::new(),
            redo: Vec::new(),
            max_undo: 100,
        }
    }

    /// Snapshot current pages onto undo stack (call before mutation).
    pub fn checkpoint(&mut self) {
        self.undo.push(self.pages.clone());
        if self.undo.len() > self.max_undo {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn undo(&mut self) -> bool {
        if let Some(prev) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.pages, prev));
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.pages, next));
            true
        } else {
            false
        }
    }

    /// Add a stroke to a page/layer (auto-checkpoint NOT done — caller's job).
    pub fn add_stroke(&mut self, page: usize, layer: usize, stroke: Stroke) {
        if let Some(p) = self.pages.get_mut(page) {
            if let Some(l) = p.layers.get_mut(layer) {
                l.strokes.push(stroke);
            }
        }
    }

    /// Erase strokes intersecting a rect on visible layers.
    /// Returns count erased.
    pub fn erase_rect(&mut self, page: usize, x: f64, y: f64, w: f64, h: f64) -> usize {
        let mut erased = 0;
        if let Some(p) = self.pages.get_mut(page) {
            for layer in p.layers.iter_mut().filter(|l| l.visible) {
                let before = layer.strokes.len();
                layer.strokes.retain(|s| {
                    match s.bounds() {
                        Some((sx, sy, ex, ey)) => {
                            // keep if no intersection with erase rect
                            !(sx < x + w && ex > x && sy < y + h && ey > y)
                        }
                        None => true,
                    }
                });
                erased += before - layer.strokes.len();
            }
        }
        erased
    }

    /// Total stroke count across document.
    pub fn stroke_count(&self) -> usize {
        self.pages
            .iter()
            .flat_map(|p| p.layers.iter())
            .map(|l| l.strokes.len())
            .sum()
    }
}

/// Load Xournal++-style `.xopp`-adjacent metadata? Keep it simple:
/// parse a stroke from "kind,color,width,x,y,p;x,y,p;..." line format.
pub fn parse_stroke_line(line: &str, id: u64) -> Option<Stroke> {
    let mut parts = line.splitn(4, '|');
    let kind = StrokeKind::parse(parts.next()?.trim());
    let color = parts.next()?.trim().to_string();
    let width: f64 = parts.next()?.trim().parse().ok()?;
    let pts_str = parts.next()?;
    let mut points = Vec::new();
    for chunk in pts_str.split(';') {
        let mut it = chunk.split(',');
        let x: f64 = it.next()?.trim().parse().ok()?;
        let y: f64 = it.next()?.trim().parse().ok()?;
        let p: f32 = it.next().and_then(|s| s.trim().parse().ok()).unwrap_or(0.5);
        points.push(Point { x, y, pressure: p });
    }
    if points.is_empty() {
        return None;
    }
    Some(Stroke {
        id,
        kind,
        color,
        width,
        points,
        recognized: false,
    })
}

/// Serialize a stroke to the same line format.
pub fn stroke_to_line(s: &Stroke) -> String {
    let kind = match s.kind {
        StrokeKind::Pen => "pen",
        StrokeKind::Highlighter => "highlighter",
        StrokeKind::Eraser => "eraser",
        StrokeKind::Pencil => "pencil",
        StrokeKind::Unknown => "unknown",
    };
    let pts: Vec<String> = s
        .points
        .iter()
        .map(|p| format!("{},{},{}", p.x, p.y, p.pressure))
        .collect();
    format!("{kind}|{}|{}|{}", s.color, s.width, pts.join(";"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stroke() -> Stroke {
        Stroke {
            id: 1,
            kind: StrokeKind::Pen,
            color: "#000000".into(),
            width: 2.0,
            points: vec![
                Point {
                    x: 0.0,
                    y: 0.0,
                    pressure: 0.5,
                },
                Point {
                    x: 10.0,
                    y: 0.0,
                    pressure: 0.8,
                },
                Point {
                    x: 10.0,
                    y: 10.0,
                    pressure: 0.3,
                },
            ],
            recognized: false,
        }
    }

    #[test]
    fn stroke_geometry() {
        let s = stroke();
        let b = s.bounds().unwrap();
        assert_eq!(b, (0.0, 0.0, 10.0, 10.0));
        assert!((s.length() - 20.0).abs() < 1e-9);
    }

    #[test]
    fn document_undo_redo() {
        let mut doc = Document::new();
        doc.checkpoint();
        doc.add_stroke(0, 0, stroke());
        assert_eq!(doc.stroke_count(), 1);
        assert!(doc.undo());
        assert_eq!(doc.stroke_count(), 0);
        assert!(doc.redo());
        assert_eq!(doc.stroke_count(), 1);
    }

    #[test]
    fn erase_rect_removes() {
        let mut doc = Document::new();
        doc.add_stroke(0, 0, stroke());
        let n = doc.erase_rect(0, 5.0, 5.0, 10.0, 10.0);
        assert_eq!(n, 1);
        assert_eq!(doc.stroke_count(), 0);
    }

    #[test]
    fn stroke_line_roundtrip() {
        let s = stroke();
        let line = stroke_to_line(&s);
        let s2 = parse_stroke_line(&line, 2).unwrap();
        assert_eq!(s2.kind, StrokeKind::Pen);
        assert_eq!(s2.points.len(), 3);
        assert_eq!(s2.points[1].pressure, 0.8);
    }
}
