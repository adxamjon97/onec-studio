//! Links of a table as a diagram: the table in the middle, the tables it refers to on the right, the tables that
//! refer to it on the left. Blocks can be dragged; the view pans with the mouse and zooms with the wheel.
use crate::i18n::{tr, trf};
use crate::theme::{self, Look};
use crate::{icons, kit};
use eframe::egui::{self, pos2, vec2, Color32, Id, Pos2, Rect, Sense, Shape, Stroke};
use onec_1cd::refs::Link;

const NODE_W: f32 = 260.0;
const HEAD_H: f32 = 46.0;
const ROW_H: f32 = 24.0;
const GAP_X: f32 = 170.0;
const GAP_Y: f32 = 22.0;

pub struct Node {
    pub table: usize,
    pub title: String,
    pub raw: String,
    /// Fields of this table shown in the block (the ones that make a link).
    pub rows: Vec<String>,
    pub pos: Pos2,
}

/// A link: from a field row of one block to the head of another.
pub struct Edge {
    pub from: usize,
    pub row: usize,
    pub to: usize,
}

/// The diagram of one table, with the places of its blocks (kept while the table is shown).
pub struct Graph {
    pub center: usize,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    /// Fields of the middle table that refer to itself (`Родитель`).
    pub self_rows: Vec<usize>,
    pub scene: Rect,
    /// Built with the 1C names (rebuilt once they are read).
    pub named: bool,
}

impl Graph {
    /// `title(table)` is the name to show, `field(table, field index)` the name of a field.
    pub fn build(
        center: usize,
        links: &[Link],
        raw: &dyn Fn(usize) -> String,
        title: &dyn Fn(usize) -> String,
        field: &dyn Fn(usize, usize) -> String,
    ) -> Graph {
        let mut nodes = vec![Node {
            table: center,
            title: title(center),
            raw: raw(center),
            rows: vec![],
            pos: Pos2::ZERO,
        }];
        let mut edges = Vec::new();
        let mut self_rows = Vec::new();
        let node_of =
            |nodes: &mut Vec<Node>, t: usize| match nodes.iter().position(|n| n.table == t) {
                Some(i) => i,
                None => {
                    nodes.push(Node {
                        table: t,
                        title: title(t),
                        raw: raw(t),
                        rows: vec![],
                        pos: Pos2::ZERO,
                    });
                    nodes.len() - 1
                }
            };
        let row_of = |n: &mut Node, f: String| match n.rows.iter().position(|r| *r == f) {
            Some(i) => i,
            None => {
                n.rows.push(f);
                n.rows.len() - 1
            }
        };
        // what the table refers to
        let mut right = Vec::new();
        for l in links.iter().filter(|l| l.from == center) {
            let row = row_of(&mut nodes[0], field(l.from, l.field));
            if l.to == center {
                self_rows.push(row);
                continue;
            }
            let to = node_of(&mut nodes, l.to);
            if !right.contains(&to) {
                right.push(to);
            }
            edges.push(Edge { from: 0, row, to });
        }
        // what refers to the table
        let mut left = Vec::new();
        for l in links.iter().filter(|l| l.to == center && l.from != center) {
            let from = node_of(&mut nodes, l.from);
            // a table on both sides is drawn once, on the right
            if !right.contains(&from) && !left.contains(&from) {
                left.push(from);
            }
            let row = row_of(&mut nodes[from], field(l.from, l.field));
            edges.push(Edge { from, row, to: 0 });
        }
        let mut g = Graph {
            center,
            nodes,
            edges,
            self_rows,
            scene: Rect::NOTHING,
            named: false,
        };
        g.place(&left, &right);
        g
    }

    fn height(n: &Node) -> f32 {
        if n.rows.is_empty() {
            HEAD_H
        } else {
            HEAD_H + n.rows.len() as f32 * ROW_H + 8.0
        }
    }

    /// Columns: left, middle, right; each column centred on the middle block.
    fn place(&mut self, left: &[usize], right: &[usize]) {
        let column = |nodes: &mut [Node], ids: &[usize], x: f32| {
            let total: f32 = ids
                .iter()
                .map(|&i| Self::height(&nodes[i]) + GAP_Y)
                .sum::<f32>()
                - GAP_Y;
            let mut y = -total / 2.0;
            for &i in ids {
                nodes[i].pos = pos2(x, y);
                y += Self::height(&nodes[i]) + GAP_Y;
            }
        };
        let h = Self::height(&self.nodes[0]);
        self.nodes[0].pos = pos2(-NODE_W / 2.0, -h / 2.0);
        column(&mut self.nodes, left, -NODE_W / 2.0 - GAP_X - NODE_W);
        column(&mut self.nodes, right, NODE_W / 2.0 + GAP_X);
        let mut r = Rect::NOTHING;
        for n in &self.nodes {
            r = r.union(Rect::from_min_size(n.pos, vec2(NODE_W, Self::height(n))));
        }
        self.scene = r.expand(40.0);
    }

    fn rect(&self, i: usize) -> Rect {
        Rect::from_min_size(
            self.nodes[i].pos,
            vec2(NODE_W, Self::height(&self.nodes[i])),
        )
    }
}

/// Draws the diagram; returns the table whose block was double-clicked (or whose open button was pressed).
pub fn show(ui: &mut egui::Ui, g: &mut Graph, l: &Look) -> Option<usize> {
    let mut open = None;
    let mut scene = g.scene;
    egui::Scene::new()
        .zoom_range(0.2..=2.0)
        .show(ui, &mut scene, |ui| {
            let p = ui.painter().clone();
            // links under the blocks
            for e in &g.edges {
                let a = g.rect(e.from);
                let b = g.rect(e.to);
                let y = a.top() + HEAD_H + (e.row as f32 + 0.5) * ROW_H;
                let (start, end, dir) = if b.center().x >= a.center().x {
                    (
                        pos2(a.right(), y),
                        pos2(b.left(), b.top() + HEAD_H / 2.0),
                        1.0,
                    )
                } else {
                    (
                        pos2(a.left(), y),
                        pos2(b.right(), b.top() + HEAD_H / 2.0),
                        -1.0,
                    )
                };
                let k = ((end.x - start.x).abs() * 0.5).max(40.0) * dir;
                let color = theme::alpha(l.accent, 0.55);
                p.add(Shape::CubicBezier(
                    egui::epaint::CubicBezierShape::from_points_stroke(
                        [start, start + vec2(k, 0.0), end - vec2(k, 0.0), end],
                        false,
                        Color32::TRANSPARENT,
                        Stroke::new(1.5, color),
                    ),
                ));
                p.circle_filled(start, 3.0, color);
                // arrow head at the target
                let t = vec2(dir, 0.0);
                let n = vec2(0.0, 1.0);
                p.add(Shape::convex_polygon(
                    vec![end, end - t * 8.0 + n * 4.5, end - t * 8.0 - n * 4.5],
                    color,
                    Stroke::NONE,
                ));
            }
            for i in 0..g.nodes.len() {
                let rect = g.rect(i);
                let id = Id::NULL.with(("graph-node", g.center, g.nodes[i].table));
                let r = ui.interact(rect, id, Sense::click_and_drag());
                if r.dragged() {
                    g.nodes[i].pos += r.drag_delta();
                }
                if r.double_clicked() && i != 0 {
                    open = Some(g.nodes[i].table);
                }
                let r = kit::tip(
                    r.on_hover_cursor(egui::CursorIcon::Grab),
                    tr("Перетащите блок; двойной щелчок открывает таблицу"),
                );
                let m = kit::motion(ui, &r);
                let n = &g.nodes[i];
                let radius = l.r_card().min(12.0);
                let middle = i == 0;
                p.rect(
                    rect,
                    radius,
                    theme::mix(
                        l.raised,
                        l.accent,
                        if middle { 0.10 } else { 0.03 * m.hover },
                    ),
                    Stroke::new(
                        if middle { 1.5 } else { 1.0 },
                        if middle {
                            theme::alpha(l.accent, 0.8)
                        } else {
                            l.hair
                        },
                    ),
                    egui::StrokeKind::Inside,
                );
                let x = rect.left() + 12.0;
                let w = NODE_W - 24.0;
                kit::line(
                    &p,
                    x,
                    rect.top() + 16.0,
                    &n.title,
                    kit::medium(theme::T_SMALL),
                    l.text,
                    w - 18.0,
                );
                kit::line(
                    &p,
                    x,
                    rect.top() + 33.0,
                    &n.raw,
                    kit::mono(10.5),
                    l.text3,
                    w,
                );
                if !middle {
                    kit::icon(
                        &p,
                        pos2(rect.right() - 16.0, rect.top() + 16.0),
                        icons::ARROW_UP_RIGHT,
                        13.0,
                        l.text3,
                    );
                }
                if !n.rows.is_empty() {
                    kit::hairline(&p, rect.x_range().shrink(1.0), rect.top() + HEAD_H - 4.0, l);
                }
                for (k, row) in n.rows.iter().enumerate() {
                    let y = rect.top() + HEAD_H + (k as f32 + 0.5) * ROW_H;
                    let looped = middle && g.self_rows.contains(&k);
                    let shown = if looped {
                        trf("{}  ↻ на себя", &[&row])
                    } else {
                        row.clone()
                    };
                    kit::line(&p, x, y, &shown, kit::sans(theme::T_META), l.text2, w);
                }
            }
        });
    g.scene = scene;
    open
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(from: usize, field: usize, to: usize) -> Link {
        Link {
            from,
            field,
            to,
            hits: 1,
        }
    }

    #[test]
    fn sides_and_self_links() {
        // 1 refers to itself (field 0) and to 2; 3 and 2 refer to 1
        let links = [
            link(1, 0, 1),
            link(1, 1, 2),
            link(3, 4, 1),
            link(2, 5, 1),
            link(3, 6, 2),
        ];
        let s = |i: usize| format!("t{i}");
        let f = |t: usize, f: usize| format!("t{t}.f{f}");
        let g = Graph::build(1, &links, &s, &s, &f);
        let tables: Vec<usize> = g.nodes.iter().map(|n| n.table).collect();
        assert_eq!(tables, vec![1, 2, 3]);
        assert_eq!(g.nodes[0].rows, vec!["t1.f0", "t1.f1"]);
        assert_eq!(g.self_rows, vec![0]);
        // 2 is on the right (1 refers to it) even though it also refers back; 3 is on the left
        assert!(g.nodes[1].pos.x > 0.0 && g.nodes[2].pos.x < 0.0);
        // a link not touching the middle table is not drawn
        assert_eq!(g.edges.len(), 3);
        assert!(g.scene.contains_rect(g.rect(2)));
    }
}
