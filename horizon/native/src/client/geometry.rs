//! Where the sidebar's parts are on a container screen (Java `Sidebar.computeLayout`,
//! `placeWidgets`, `entryAt`, `inside`): pure numbers, so it is tested without the game.

use crate::layout::{Side, SidebarLayout};

pub const FRAME: i32 = SidebarLayout::FRAME;
pub const CELL: i32 = SidebarLayout::CELL;
pub const HEADER: i32 = 44;
pub const RULE_ROW: i32 = 11;
/// Height of the collapsed panel.
pub const COLLAPSED_HEIGHT: i32 = 24;
pub const COLLAPSED_WIDTH: i32 = 16;

/// A rectangle `[x, y, w, h]` in GUI pixels.
pub type Rect = [i32; 4];

pub fn contains(r: Rect, x: f64, y: f64) -> bool {
    x >= f64::from(r[0])
        && x < f64::from(r[0] + r[2])
        && y >= f64::from(r[1])
        && y < f64::from(r[1] + r[3])
}

pub fn to_f32(r: Rect) -> [f32; 4] {
    r.map(|v| v as f32)
}

/// The sidebar's placement for one screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    pub layout: SidebarLayout,
    pub side: Side,
    pub top: i32,
    pub height: i32,
    pub collapsed: bool,
}

/// The widgets' rectangles; `None` = hidden.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WidgetRects {
    pub tab: Option<Rect>,
    pub sort: Option<Rect>,
    pub mode: Option<Rect>,
    pub collapse: Option<Rect>,
    pub search: Option<Rect>,
    pub add_rule: Option<Rect>,
}

impl Geometry {
    /// `screen` = GUI size, `panel` = the container's `[leftPos, topPos, imageWidth, imageHeight]`.
    pub fn compute(screen: [i32; 2], panel: Rect, side: Side, collapsed: bool) -> Self {
        let [left, top_pos, image_width, image_height] = panel;
        let layout = SidebarLayout::compute(screen[0], left, left + image_width, side);
        let top = top_pos.max(2);
        let height = (screen[1] - top - 2).min(image_height.max(HEADER + 3 * CELL + FRAME));
        Self {
            layout,
            side,
            top,
            height,
            collapsed,
        }
    }

    pub fn hidden(&self) -> bool {
        self.layout.hidden()
    }

    pub fn panel_x(&self) -> i32 {
        if self.collapsed && self.side == Side::Left {
            self.layout.x + self.layout.width - COLLAPSED_WIDTH
        } else {
            self.layout.x
        }
    }

    pub fn panel_width(&self) -> i32 {
        if self.collapsed {
            COLLAPSED_WIDTH
        } else {
            self.layout.width
        }
    }

    pub fn panel_height(&self) -> i32 {
        if self.collapsed {
            COLLAPSED_HEIGHT
        } else {
            self.height
        }
    }

    pub fn panel(&self) -> Rect {
        [
            self.panel_x(),
            self.top,
            self.panel_width(),
            self.panel_height(),
        ]
    }

    pub fn inside(&self, x: f64, y: f64) -> bool {
        !self.hidden() && contains(self.panel(), x, y)
    }

    pub fn grid_x(&self) -> i32 {
        self.layout.x + FRAME
    }

    pub fn grid_top(&self) -> i32 {
        self.top + HEADER
    }

    pub fn columns(&self) -> i32 {
        self.layout.columns
    }

    pub fn rows(&self) -> i32 {
        ((self.top + self.height - FRAME - self.grid_top()) / CELL).max(1)
    }

    /// Visible rule rows in the auto-store tab.
    pub fn rule_rows(&self) -> i32 {
        ((self.top + self.height - FRAME - self.grid_top()) / RULE_ROW).max(1)
    }

    pub fn max_scroll(&self, entries: usize) -> i32 {
        let columns = self.columns().max(1);
        let total = (entries as i32 + columns - 1) / columns;
        (total - self.rows()).max(0)
    }

    /// Entry index under the mouse, if any.
    pub fn entry_at(&self, x: f64, y: f64, scroll: i32, entries: usize) -> Option<usize> {
        let (gx, gy) = (self.grid_x(), self.grid_top());
        let grid = [gx, gy, self.columns() * CELL, self.rows() * CELL];
        if !contains(grid, x, y) {
            return None;
        }
        let col = ((x - f64::from(gx)) / f64::from(CELL)) as i32;
        let row = ((y - f64::from(gy)) / f64::from(CELL)) as i32;
        let index = ((scroll + row) * self.columns() + col) as usize;
        (index < entries).then_some(index)
    }

    /// Top left of cell `i` of the visible page (the item's 16×16 square).
    pub fn cell(&self, i: i32) -> [i32; 2] {
        [
            self.grid_x() + (i % self.columns()) * CELL + 1,
            self.grid_top() + (i / self.columns()) * CELL + 1,
        ]
    }

    /// Rule row under the mouse in the auto-store tab (the list index, scroll included).
    pub fn rule_at(&self, y: f64, scroll: i32) -> Option<usize> {
        if y < f64::from(self.grid_top()) {
            return None;
        }
        let row = ((y - f64::from(self.grid_top())) / f64::from(RULE_ROW)) as i32 + scroll;
        usize::try_from(row).ok()
    }

    pub fn widgets(&self, active: bool, auto_store_tab: bool) -> WidgetRects {
        if !active || self.hidden() {
            return WidgetRects::default();
        }
        let x = self.grid_x();
        let inner = self.layout.width - 2 * FRAME;
        let top = self.top;
        let open = !self.collapsed;
        let when = |v: bool, r: Rect| v.then_some([r[0], r[1], r[2].max(1), r[3]]);
        WidgetRects {
            tab: when(open, [x, top + 4, inner - 2 * 18, 16]),
            sort: when(
                open && !auto_store_tab,
                [x + inner - 2 * 18 + 1, top + 4, 17, 16],
            ),
            mode: when(
                open && auto_store_tab,
                [x + inner - 2 * 18 + 1, top + 4, 17, 16],
            ),
            collapse: Some(if self.collapsed {
                [self.panel_x() + 1, top + 4, 14, 16]
            } else {
                [x + inner - 17, top + 4, 17, 16]
            }),
            search: when(
                open,
                [
                    x + 1,
                    top + 25,
                    inner - if auto_store_tab { 20 } else { 2 },
                    12,
                ],
            ),
            add_rule: when(open && auto_store_tab, [x + inner - 17, top + 23, 17, 16]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A chest screen (176×166 at the centre of a 427×240 GUI).
    fn chest(side: Side, collapsed: bool) -> Geometry {
        Geometry::compute([427, 240], [125, 37, 176, 166], side, collapsed)
    }

    #[test]
    fn right_of_a_chest() {
        let g = chest(Side::Right, false);
        assert!(!g.hidden());
        assert_eq!(g.layout.x, 125 + 176 + 4);
        assert_eq!(g.top, 37);
        assert_eq!(g.height, 166);
        assert_eq!(g.grid_top(), 81);
        assert_eq!(g.rows(), (37 + 166 - 7 - 81) / 18);
        assert!(g.inside(f64::from(g.layout.x), 40.0));
        assert!(!g.inside(f64::from(g.layout.x - 1), 40.0));
    }

    #[test]
    fn collapsed_on_the_left_keeps_the_outer_edge() {
        let open = chest(Side::Left, false);
        let g = chest(Side::Left, true);
        assert_eq!(
            g.panel_x() + g.panel_width(),
            open.layout.x + open.layout.width
        );
        assert_eq!(g.panel_height(), COLLAPSED_HEIGHT);
        let w = g.widgets(true, false);
        assert!(w.search.is_none() && w.tab.is_none());
        assert_eq!(w.collapse.unwrap()[0], g.panel_x() + 1);
    }

    #[test]
    fn hidden_when_there_is_no_room() {
        let g = Geometry::compute([200, 240], [12, 37, 176, 166], Side::Right, false);
        assert!(g.hidden());
        assert!(!g.inside(195.0, 50.0));
        assert_eq!(g.widgets(true, false), WidgetRects::default());
    }

    #[test]
    fn entries_scroll_and_hit_test() {
        let g = chest(Side::Right, false);
        let cols = g.columns() as usize;
        let [x, y] = g.cell(0);
        assert_eq!(
            g.entry_at(f64::from(x + 3), f64::from(y + 3), 0, 5),
            Some(0)
        );
        let [x1, y1] = g.cell(cols as i32 + 1);
        assert_eq!(
            g.entry_at(f64::from(x1), f64::from(y1), 0, 100),
            Some(cols + 1)
        );
        assert_eq!(
            g.entry_at(f64::from(x1), f64::from(y1), 2, 100),
            Some(3 * cols + 1)
        );
        assert_eq!(g.entry_at(f64::from(x1), f64::from(y1), 0, 3), None);
        let rows = g.rows() as usize;
        assert_eq!(g.max_scroll(cols * rows), 0);
        assert_eq!(g.max_scroll(cols * rows + 1), 1);
    }

    #[test]
    fn widgets_by_tab() {
        let g = chest(Side::Right, false);
        let items = g.widgets(true, false);
        assert!(items.sort.is_some() && items.mode.is_none() && items.add_rule.is_none());
        let rules = g.widgets(true, true);
        assert!(rules.sort.is_none() && rules.mode.is_some() && rules.add_rule.is_some());
        assert_eq!(rules.search.unwrap()[2] + 18, items.search.unwrap()[2]);
        assert_eq!(g.widgets(false, false), WidgetRects::default());
    }

    #[test]
    fn rule_rows() {
        let g = chest(Side::Right, false);
        assert_eq!(g.rule_at(f64::from(g.grid_top() - 1), 0), None);
        assert_eq!(
            g.rule_at(f64::from(g.grid_top() + RULE_ROW * 2 + 1), 3),
            Some(5)
        );
    }
}
