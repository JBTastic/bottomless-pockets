//! The sidebar on a container screen (Java `Sidebar`): tab and sort buttons, search field, item
//! grid with scrolling (like an ME terminal), the auto-store rules in their own tab. Also handles
//! modifier+click and modifier+double-click on slots to store items.

use std::collections::HashSet;

use mod_api::client::hud_layout::PoseOp;
use mod_api::client::widgets::{Button, Outcome, TextField, WidgetId, Widgets};
use mod_api::text::TextStyle;
use mod_api::{
    ClientHost, DrawContext, Flow, GuiDraw, ItemResource, ItemStack, ScreenView, Text,
    TooltipElement,
};

use super::geometry::{CELL, FRAME, Geometry, RULE_ROW, Rect, WidgetRects, contains, to_f32};
use super::{Client, ClientSync, Outgoing};
use crate::amount_format;
use crate::config::{PocketsConfig, StoreModifier};
use crate::item::{ItemFlag, ItemInfo};
use crate::items;
use crate::net::{Action, RuleOp, RuleRequest, ViewRequest};
use crate::rule::{Rule, RuleMode};
use crate::search::SearchQuery;
use crate::sorting::{self, SortEntry, SortOrder};
use crate::tab::Tab;

const BG: u32 = 0xF018_1818;
const BORDER: u32 = 0xFF5A_5A5A;
const CELL_BG: u32 = 0xFF2C_2C2C;
const CELL_EDGE: u32 = 0xFF11_1111;
const HOVER: u32 = 0x80FF_FFFF;
const GREY: u32 = 0xFF8B_8B8B;
const TEXT: u32 = 0xFFE0_E0E0;
const INVALID: u32 = 0xFFFF_5555;
const DOUBLE_CLICK_MS: u64 = 300;

const SHIFT: u32 = 1;
const CONTROL: u32 = 2;
const ALT: u32 = 4;

/// Which widget an id is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Tab,
    Sort,
    Mode,
    Collapse,
    Search,
    AddRule,
}

/// An entry's name and tab flags.
pub type EntryInfo = (String, HashSet<ItemFlag>);

/// What the sidebar of the open screen keeps between frames.
pub struct Sidebar {
    pub geometry: Geometry,
    pub scroll: i32,
    widgets: Widgets,
    ids: Vec<(Kind, WidgetId)>,
    /// What the widgets were built for: their rectangles and labels.
    built: Option<(WidgetRects, Vec<String>)>,
    /// Rule text the + button refused (red search text and a tooltip).
    invalid_rule: Option<String>,
    /// Names and flags per sync entry, for this sync version.
    infos: Option<(u64, Vec<EntryInfo>)>,
    /// Visible entry indices for (version, query, tab).
    visible: Option<((u64, String, Tab), Vec<usize>)>,
    /// Last known GUI size (input hooks have no draw context).
    size: [i32; 2],
}

/// Whether the sidebar goes on this screen: container screens (not creative), unless switched
/// off or the menu type is excluded.
pub fn applies(screen: &ScreenView<'_>, config: &PocketsConfig) -> bool {
    config.sidebar_enabled()
        && screen.id == "inventory"
        && !config
            .excluded_screens()
            .iter()
            .any(|s| s == screen.menu.unwrap_or("minecraft:inventory"))
}

fn panel_of(screen: &ScreenView<'_>) -> Rect {
    screen.rect.map(|v| v.round() as i32)
}

fn sort_label(order: SortOrder) -> &'static str {
    match order {
        SortOrder::Amount => "#",
        SortOrder::Name => "A",
        SortOrder::Recent => "⌚",
        SortOrder::Mod => "@",
    }
}

fn lower(s: &str) -> String {
    s.to_lowercase()
}

impl Sidebar {
    pub fn new(
        screen: &ScreenView<'_>,
        size: [i32; 2],
        collapsed: bool,
        config: &PocketsConfig,
    ) -> Self {
        Self {
            geometry: Geometry::compute(size, panel_of(screen), config.sidebar_side(), collapsed),
            scroll: 0,
            widgets: Widgets::new(),
            ids: Vec::new(),
            built: None,
            invalid_rule: None,
            infos: None,
            visible: None,
            size,
        }
    }

    /// The GUI size the sidebar was last laid out for.
    pub fn geometry_size(&self) -> [i32; 2] {
        self.size
    }

    fn id(&self, kind: Kind) -> Option<WidgetId> {
        self.ids.iter().find(|(k, _)| *k == kind).map(|(_, id)| *id)
    }

    fn kind(&self, id: WidgetId) -> Option<Kind> {
        self.ids.iter().find(|(_, i)| *i == id).map(|(k, _)| *k)
    }

    fn search_focused(&self) -> bool {
        self.id(Kind::Search).is_some() && self.widgets.focused() == self.id(Kind::Search)
    }

    fn rect(&self, kind: Kind) -> Option<Rect> {
        let r = self.built.as_ref()?.0;
        match kind {
            Kind::Tab => r.tab,
            Kind::Sort => r.sort,
            Kind::Mode => r.mode,
            Kind::Collapse => r.collapse,
            Kind::Search => r.search,
            Kind::AddRule => r.add_rule,
        }
    }

    fn over_widget(&self, x: f64, y: f64) -> bool {
        self.ids
            .iter()
            .any(|(k, _)| self.rect(*k).is_some_and(|r| contains(r, x, y)))
    }
}

impl Client {
    fn active(&self) -> bool {
        self.sync.is_some() && self.sidebar.as_ref().is_some_and(|s| !s.geometry.hidden())
    }

    /// Recomputes the placement and rebuilds the widgets when what they show changed (Java
    /// `placeWidgets`, run every tick there).
    pub fn refresh(
        &mut self,
        host: &dyn ClientHost,
        screen: &ScreenView<'_>,
        size: Option<[i32; 2]>,
        config: &PocketsConfig,
    ) {
        let collapsed = self.collapsed;
        let active = self.sync.is_some();
        let sync_view = self
            .sync
            .as_ref()
            .map(|s| (s.tab, s.sort, s.reversed, s.mode));
        let query = self.query.clone();
        let Some(sb) = self.sidebar.as_mut() else {
            return;
        };
        if let Some(size) = size {
            sb.size = size;
        }
        sb.geometry =
            Geometry::compute(sb.size, panel_of(screen), config.sidebar_side(), collapsed);
        let tab = sync_view.map_or(Tab::All, |v| v.0);
        let rects = sb.geometry.widgets(active, tab == Tab::AutoStore);
        let labels = match sync_view {
            Some((tab, sort, reversed, mode)) => vec![
                format!("bottomless_pockets.tab.{}", lower(tab.name())),
                format!("{}{}", sort_label(sort), if reversed { "↑" } else { "↓" }),
                (if mode == RuleMode::Whitelist {
                    "W"
                } else {
                    "B"
                })
                .to_owned(),
                (if collapsed { "+" } else { "–" }).to_owned(),
            ],
            None => Vec::new(),
        };
        if sb.built.as_ref() == Some(&(rects, labels.clone())) {
            return;
        }
        let had_focus = sb.search_focused();
        let mut widgets = Widgets::new();
        let mut ids = Vec::new();
        let label = |i: usize| labels.get(i).cloned().unwrap_or_default();
        if let Some(r) = rects.tab {
            ids.push((
                Kind::Tab,
                widgets.add_button(Button::new(
                    to_f32(r),
                    Text::translate(label(0), Vec::new()),
                )),
            ));
        }
        if let Some(r) = rects.sort {
            ids.push((
                Kind::Sort,
                widgets.add_button(Button::new(to_f32(r), Text::literal(label(1)))),
            ));
        }
        if let Some(r) = rects.mode {
            ids.push((
                Kind::Mode,
                widgets.add_button(Button::new(to_f32(r), Text::literal(label(2)))),
            ));
        }
        if let Some(r) = rects.collapse {
            ids.push((
                Kind::Collapse,
                widgets.add_button(Button::new(to_f32(r), Text::literal(label(3)))),
            ));
        }
        if let Some(r) = rects.search {
            let mut field = TextField::new(to_f32(r), 100);
            field.set_value(&query);
            field.text_color = if sb.invalid_rule.is_some() {
                INVALID
            } else {
                TEXT
            };
            field.message = host
                .text_string(&Text::translate("bottomless_pockets.search", Vec::new()))
                .unwrap_or_default();
            ids.push((Kind::Search, widgets.add_text_field(field)));
        }
        if let Some(r) = rects.add_rule {
            ids.push((
                Kind::AddRule,
                widgets.add_button(Button::new(to_f32(r), Text::literal("+"))),
            ));
        }
        sb.widgets = widgets;
        sb.ids = ids;
        sb.built = Some((rects, labels));
        if had_focus {
            let search = sb.id(Kind::Search);
            sb.widgets.set_focus(host, search);
        }
    }

    /// Names and tab flags of the sync's entries, cached per sync.
    fn infos(&mut self, host: &dyn ClientHost) {
        let version = self.version;
        let (Some(sync), Some(sb)) = (self.sync.as_ref(), self.sidebar.as_mut()) else {
            return;
        };
        if sb.infos.as_ref().is_some_and(|(v, _)| *v == version) {
            return;
        }
        let infos = sync
            .entries
            .iter()
            .map(|e| (host.hover_name(&e.stack), items::flags(host, &e.stack)))
            .collect();
        sb.infos = Some((version, infos));
    }

    /// Indices of the entries the tab and search show, sorted.
    fn visible(&mut self, host: &dyn ClientHost) -> Vec<usize> {
        self.infos(host);
        let key = (
            self.version,
            self.query.clone(),
            self.sync.as_ref().map_or(Tab::All, |s| s.tab),
        );
        let (Some(sync), Some(sb)) = (self.sync.as_ref(), self.sidebar.as_mut()) else {
            return Vec::new();
        };
        if let Some((k, v)) = &sb.visible
            && *k == key
        {
            return v.clone();
        }
        let list = filter(
            host,
            sync,
            &sb.infos.as_ref().expect("computed above").1,
            &self.query,
        );
        sb.visible = Some((key, list.clone()));
        list
    }

    // ---- drawing ------------------------------------------------------------------------------

    pub fn draw_background(&mut self, draw: &mut dyn DrawContext) {
        if !self.active() {
            return;
        }
        let auto = self.sync.as_ref().is_some_and(|s| s.tab == Tab::AutoStore);
        let collapsed = self.collapsed;
        let entries = self
            .sidebar
            .as_ref()
            .and_then(|s| s.visible.as_ref())
            .map_or(0, |v| v.1.len());
        let sb = self.sidebar.as_mut().expect("active");
        let g = sb.geometry;
        let [x, y, w, h] = g.panel();
        draw.fill(to_f32([x, y, w, h]), BG);
        outline(draw, [x, y, w, h], BORDER);
        if collapsed || auto {
            return;
        }
        for r in 0..g.rows() {
            for c in 0..g.columns() {
                let cx = g.grid_x() + c * CELL;
                let cy = g.grid_top() + r * CELL;
                draw.fill(to_f32([cx, cy, CELL, CELL]), CELL_EDGE);
                draw.fill(to_f32([cx + 1, cy + 1, CELL - 2, CELL - 2]), CELL_BG);
            }
        }
        // scrollbar
        let sx = g.grid_x() + g.columns() * CELL + 2;
        let track = g.rows() * CELL;
        draw.fill(to_f32([sx, g.grid_top(), 4, track]), CELL_EDGE);
        let max = g.max_scroll(entries);
        let thumb = if max == 0 {
            track
        } else {
            (track * g.rows() / (g.rows() + max)).max(8)
        };
        let thumb_y = if max == 0 {
            g.grid_top()
        } else {
            g.grid_top() + (track - thumb) * sb.scroll.min(max) / max
        };
        draw.fill(to_f32([sx, thumb_y, 4, thumb]), GREY);
    }

    pub fn draw_foreground(
        &mut self,
        host: &dyn ClientHost,
        draw: &mut dyn DrawContext,
        mouse: [f32; 2],
    ) {
        if !self.active() {
            return;
        }
        if !self.collapsed {
            if self.sync.as_ref().is_some_and(|s| s.tab == Tab::AutoStore) {
                self.draw_rules(host, draw, mouse);
            } else {
                self.draw_grid(host, draw, mouse);
            }
        }
        let sb = self.sidebar.as_mut().expect("active");
        let search = sb.id(Kind::Search);
        let focused = sb.widgets.focused();
        if let Some(id) = search
            && let Some(field) = sb.widgets.text_field_mut(id)
        {
            // the hint while empty and unfocused (EditBox.setHint)
            field.suggestion =
                (field.value().is_empty() && focused != Some(id)).then(|| field.message.clone());
        }
        let _ = sb.widgets.draw(draw, host, mouse);
    }

    fn draw_grid(&mut self, host: &dyn ClientHost, draw: &mut dyn DrawContext, mouse: [f32; 2]) {
        let visible = self.visible(host);
        let sync = self.sync.as_ref().expect("active");
        let sb = self.sidebar.as_mut().expect("active");
        let g = sb.geometry;
        sb.scroll = sb.scroll.min(g.max_scroll(visible.len()));
        let start = (sb.scroll * g.columns()) as usize;
        let page = (g.rows() * g.columns()) as usize;
        for (i, &index) in visible.iter().skip(start).take(page).enumerate() {
            let e = &sync.entries[index];
            let [cx, cy] = g.cell(i as i32);
            draw.item_stack(&e.stack, [cx as f32, cy as f32], 16.0);
            draw_amount(draw, &amount_format::compact(e.amount), cx, cy);
        }
        if let Some(hovered) = g.entry_at(
            f64::from(mouse[0]),
            f64::from(mouse[1]),
            sb.scroll,
            visible.len(),
        ) {
            let [cx, cy] = g.cell((hovered - start) as i32);
            draw.fill(to_f32([cx, cy, 16, 16]), HOVER);
        }
        if visible.is_empty() {
            let key = if sync.entries.is_empty() {
                "bottomless_pockets.empty"
            } else {
                "bottomless_pockets.no_match"
            };
            let _ = draw.gui_paint(&[GuiDraw::Text {
                text: Text::translate(key, Vec::new()),
                x: g.grid_x() + 2,
                y: g.grid_top() + 5,
                color: GREY,
                shadow: false,
            }]);
        }
    }

    fn draw_rules(&mut self, host: &dyn ClientHost, draw: &mut dyn DrawContext, mouse: [f32; 2]) {
        let sync = self.sync.as_ref().expect("active");
        let sb = self.sidebar.as_mut().expect("active");
        let g = sb.geometry;
        let x = g.grid_x();
        let y = g.grid_top();
        let max_w = g.layout.width - 2 * FRAME;
        if sync.rules.is_empty() {
            let hint = Text::translate("bottomless_pockets.rules_hint", Vec::new());
            let lines = host.text_split(&hint, max_w).unwrap_or_default();
            let ops: Vec<GuiDraw> = lines
                .into_iter()
                .enumerate()
                .map(|(i, text)| GuiDraw::Text {
                    text,
                    x,
                    y: y + 2 + 9 * i as i32,
                    color: GREY,
                    shadow: false,
                })
                .collect();
            let _ = draw.gui_paint(&ops);
        }
        let max = g.rule_rows();
        sb.scroll = sb.scroll.min((sync.rules.len() as i32 - max).max(0));
        for i in 0..max {
            let Some(rule) = sync.rules.get((sb.scroll + i) as usize) else {
                break;
            };
            let ry = y + i * RULE_ROW;
            let hover = contains(
                [x, ry, max_w, RULE_ROW],
                f64::from(mouse[0]),
                f64::from(mouse[1]),
            );
            let color = if rule.starts_with('!') {
                0xFFFF_7070
            } else {
                TEXT
            };
            let shown = substr_by_width(draw, rule, (max_w - 10) as f32);
            draw.text(&shown, [x as f32, (ry + 1) as f32], color, false);
            if hover {
                draw.text(
                    "✕",
                    [(x + max_w - 7) as f32, (ry + 1) as f32],
                    INVALID,
                    false,
                );
            }
        }
    }

    /// Tooltips, over everything else.
    pub fn draw_tooltips(
        &mut self,
        host: &dyn ClientHost,
        draw: &mut dyn DrawContext,
        mouse: [f32; 2],
    ) {
        if !self.active() || self.collapsed {
            return;
        }
        let (mx, my) = (f64::from(mouse[0]), f64::from(mouse[1]));
        let sb = self.sidebar.as_ref().expect("active");
        let sync = self.sync.as_ref().expect("active");
        let over = |kind| sb.rect(kind).is_some_and(|r| contains(r, mx, my));
        let line = if over(Kind::Sort) {
            Some(Text::translate(
                format!("bottomless_pockets.sort.{}", lower(sync.sort.name())),
                Vec::new(),
            ))
        } else if over(Kind::Mode) {
            Some(Text::translate(
                format!("bottomless_pockets.mode.{}", lower(sync.mode.name())),
                Vec::new(),
            ))
        } else if over(Kind::AddRule) {
            Some(Text::translate("bottomless_pockets.add_rule", Vec::new()))
        } else if over(Kind::Search) {
            sb.invalid_rule.as_ref().map(|r| {
                Text::translate(
                    "bottomless_pockets.invalid_rule",
                    vec![Text::literal(r.clone())],
                )
            })
        } else {
            None
        };
        if let Some(line) = line {
            let _ = draw.gui_tooltip(&[line], mouse);
            return;
        }
        if sync.tab == Tab::AutoStore || carried(host).is_some() {
            return;
        }
        let visible = self.visible(host);
        let sb = self.sidebar.as_ref().expect("active");
        let sync = self.sync.as_ref().expect("active");
        let Some(index) = sb.geometry.entry_at(mx, my, sb.scroll, visible.len()) else {
            return;
        };
        let e = &sync.entries[visible[index]];
        let mut lines: Vec<Text> = ItemResource::of(&e.stack)
            .tooltip(host, false, false)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|el| match el {
                TooltipElement::Text(t, _) => Some(t),
                _ => None,
            })
            .collect();
        let mut grey = TextStyle::default();
        grey.color = Some("gray".into());
        lines.push(
            Text::translate(
                "bottomless_pockets.stored",
                vec![Text::literal(grouped(e.amount))],
            )
            .with_style(grey),
        );
        let _ = draw.gui_tooltip(&lines, mouse);
    }

    // ---- input --------------------------------------------------------------------------------

    pub fn mouse_pressed(
        &mut self,
        host: &dyn ClientHost,
        screen: &ScreenView<'_>,
        button: i32,
        modifiers: u32,
        config: &PocketsConfig,
    ) -> Flow {
        if !self.active() {
            return Flow::Continue;
        }
        let at = screen.mouse;
        let (mx, my) = (f64::from(at[0]), f64::from(at[1]));
        let sb = self.sidebar.as_mut().expect("active");
        if sb.rect(Kind::Search).is_some_and(|r| contains(r, mx, my)) {
            sb.widgets.mouse_pressed(host, at, button, modifiers);
            return Flow::Cancel;
        }
        if sb.search_focused() {
            sb.widgets.set_focus(host, None);
        }
        if sb.over_widget(mx, my) {
            if let Outcome::Pressed(id) = sb.widgets.mouse_pressed(host, at, button, modifiers)
                && let Some(kind) = sb.kind(id)
            {
                self.press(host, kind, modifiers);
            }
            return Flow::Cancel;
        }
        if sb.geometry.inside(mx, my) {
            if !self.collapsed {
                self.click_panel(host, mx, my, button, modifiers);
            }
            return Flow::Cancel;
        }
        // modifier+click on a slot
        if button != 0 || !modifier_down(config.store_modifier(), modifiers | host.modifiers().bits)
        {
            return Flow::Continue;
        }
        let Some((slot, stack)) = slot_at(host, at) else {
            return Flow::Continue;
        };
        let now = host.millis();
        if let Some((then, last, reference)) = self.last_store.take()
            && last == slot
            && now.saturating_sub(then) < DOUBLE_CLICK_MS
        {
            self.outbox.push(Outgoing::StoreMatching {
                reference,
                slot: slot as i32,
            });
            return Flow::Cancel;
        }
        if let Some(stack) = stack {
            let one = crate::items::PocketKey::of(&stack).stack().clone();
            self.last_store = Some((now, slot, one));
            // an inventory slot by its inventory index: that needs no menu handle on the
            // server, so it also works in workstations
            match inventory_index(host, slot) {
                Some(inv) => self.send_action(host, Action::StoreCarried, Some(&stack), inv),
                None => self.send_action(host, Action::StoreSlot, None, slot as i32),
            }
            return Flow::Cancel;
        }
        Flow::Continue
    }

    /// Releasing the mouse over the sidebar with an item on the cursor must not throw it out.
    pub fn mouse_released(&mut self, screen: &ScreenView<'_>, button: i32) -> Flow {
        if !self.active() {
            return Flow::Continue;
        }
        let (mx, my) = (f64::from(screen.mouse[0]), f64::from(screen.mouse[1]));
        let sb = self.sidebar.as_mut().expect("active");
        sb.widgets.mouse_released(button);
        if sb.geometry.inside(mx, my) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    pub fn mouse_dragged(
        &mut self,
        host: &dyn ClientHost,
        screen: &ScreenView<'_>,
        button: i32,
    ) -> Flow {
        if !self.active() {
            return Flow::Continue;
        }
        let sb = self.sidebar.as_mut().expect("active");
        if sb.search_focused()
            && sb
                .widgets
                .mouse_dragged(host, screen.mouse, button)
                .handled()
        {
            return Flow::Cancel;
        }
        Flow::Continue
    }

    pub fn mouse_scrolled(&mut self, screen: &ScreenView<'_>, amount: f64) -> Flow {
        if !self.active() || self.collapsed {
            return Flow::Continue;
        }
        let (mx, my) = (f64::from(screen.mouse[0]), f64::from(screen.mouse[1]));
        let sync = self.sync.as_ref().expect("active");
        let sb = self.sidebar.as_ref().expect("active");
        if !sb.geometry.inside(mx, my) {
            return Flow::Continue;
        }
        let entries = sb.visible.as_ref().map_or(0, |v| v.1.len());
        let max = if sync.tab == Tab::AutoStore {
            (sync.rules.len() as i32 - 1).max(0)
        } else {
            sb.geometry.max_scroll(entries)
        };
        let sb = self.sidebar.as_mut().expect("active");
        sb.scroll = (sb.scroll - amount.signum() as i32).clamp(0, max);
        Flow::Cancel
    }

    pub fn key_pressed(
        &mut self,
        host: &dyn ClientHost,
        screen: &ScreenView<'_>,
        key: &str,
        modifiers: u32,
    ) -> Flow {
        if !self.active() {
            return Flow::Continue;
        }
        let auto = self.sync.as_ref().is_some_and(|s| s.tab == Tab::AutoStore);
        let sb = self.sidebar.as_mut().expect("active");
        if !sb.search_focused() {
            // the drop key over an entry throws one, with Ctrl a stack (vanilla's over a slot)
            if !auto && !self.collapsed && is_drop_key(host, key) {
                return self.drop_hovered(host, screen.mouse, modifiers);
            }
            return Flow::Continue;
        }
        if key == "key.keyboard.escape" {
            sb.widgets.set_focus(host, None);
            return Flow::Cancel;
        }
        if auto && matches!(key, "key.keyboard.enter" | "key.keyboard.keypad.enter") {
            self.add_rule_from_search(host);
            return Flow::Cancel;
        }
        let outcome = sb.widgets.key_pressed(host, key, modifiers);
        if let Outcome::Changed(_) = outcome {
            self.search_changed();
        }
        // typing must not close the screen (E) or trigger hotbar keys
        Flow::Cancel
    }

    /// The drop key: throws one of the entry under the mouse, with Ctrl a stack. Over no entry
    /// the key goes on to the screen.
    fn drop_hovered(&mut self, host: &dyn ClientHost, mouse: [f32; 2], modifiers: u32) -> Flow {
        let visible = self.visible(host);
        let sb = self.sidebar.as_ref().expect("active");
        let Some(index) = sb.geometry.entry_at(
            f64::from(mouse[0]),
            f64::from(mouse[1]),
            sb.scroll,
            visible.len(),
        ) else {
            return Flow::Continue;
        };
        let stack = self.sync.as_ref().expect("active").entries[visible[index]]
            .stack
            .clone();
        let count = if (modifiers | host.modifiers().bits) & CONTROL != 0 {
            items::ItemFacts::max_stack(&items::HostFacts(host), &stack).max(1) as i32
        } else {
            1
        };
        self.send_action(host, Action::Drop, Some(&stack), count);
        Flow::Cancel
    }

    pub fn char_typed(&mut self, host: &dyn ClientHost, c: char) -> Flow {
        if !self.active() {
            return Flow::Continue;
        }
        let sb = self.sidebar.as_mut().expect("active");
        if !sb.search_focused() {
            return Flow::Continue;
        }
        if let Outcome::Changed(_) = sb.widgets.char_typed(host, c) {
            self.search_changed();
        }
        Flow::Cancel
    }

    /// The area item-list mods (JEI-like) keep free.
    pub fn exclusion_area(&self) -> Option<[f32; 4]> {
        if !self.active() {
            return None;
        }
        Some(to_f32(self.sidebar.as_ref()?.geometry.panel()))
    }

    fn search_changed(&mut self) {
        let Some(sb) = self.sidebar.as_mut() else {
            return;
        };
        let Some(id) = sb.id(Kind::Search) else {
            return;
        };
        let value = sb
            .widgets
            .text_field(id)
            .map(|f| f.value().to_owned())
            .unwrap_or_default();
        if let Some(field) = sb.widgets.text_field_mut(id) {
            field.text_color = TEXT;
        }
        sb.invalid_rule = None;
        sb.scroll = 0;
        self.query = value;
    }

    fn press(&mut self, host: &dyn ClientHost, kind: Kind, modifiers: u32) {
        let shift = (modifiers | host.modifiers().bits) & SHIFT != 0;
        let Some(s) = self.sync.as_ref() else {
            return;
        };
        let (sort, reversed, tab, mode) = (s.sort, s.reversed, s.tab, s.mode);
        match kind {
            Kind::Tab => {
                let n = Tab::VALUES.len() as i32;
                let i = Tab::VALUES.iter().position(|t| *t == tab).unwrap_or(0) as i32;
                let next = Tab::VALUES[(i + if shift { -1 } else { 1 }).rem_euclid(n) as usize];
                if let Some(sb) = self.sidebar.as_mut() {
                    sb.scroll = 0;
                }
                self.outbox.push(Outgoing::View(ViewRequest {
                    sort,
                    reversed,
                    tab: next,
                }));
            }
            Kind::Sort => {
                let request = if shift {
                    ViewRequest {
                        sort,
                        reversed: !reversed,
                        tab,
                    }
                } else {
                    ViewRequest {
                        sort: sort.next(),
                        reversed,
                        tab,
                    }
                };
                self.outbox.push(Outgoing::View(request));
            }
            Kind::Mode => {
                let op = if mode == RuleMode::Whitelist {
                    RuleOp::Blacklist
                } else {
                    RuleOp::Whitelist
                };
                self.outbox.push(Outgoing::Rule(RuleRequest {
                    op,
                    text: String::new(),
                }));
            }
            Kind::AddRule => self.add_rule_from_search(host),
            Kind::Collapse => self.collapsed = !self.collapsed,
            Kind::Search => {}
        }
    }

    fn click_panel(
        &mut self,
        host: &dyn ClientHost,
        mx: f64,
        my: f64,
        button: i32,
        modifiers: u32,
    ) {
        let carried = carried(host);
        let sync = self.sync.as_ref().expect("active");
        let sb = self.sidebar.as_ref().expect("active");
        let g = sb.geometry;
        if sync.tab == Tab::AutoStore {
            // an item put in becomes a rule (the player keeps it); a click on a rule removes it
            if my < f64::from(g.grid_top()) {
                return;
            }
            let request = if let Some(c) = carried {
                RuleRequest {
                    op: RuleOp::Add,
                    text: c.item().id(host),
                }
            } else if let Some(rule) = g.rule_at(my, sb.scroll).and_then(|r| sync.rules.get(r)) {
                RuleRequest {
                    op: RuleOp::Remove,
                    text: rule.clone(),
                }
            } else {
                return;
            };
            self.outbox.push(Outgoing::Rule(request));
            return;
        }
        if carried.is_some() && my >= f64::from(g.grid_top()) {
            self.outbox.push(Outgoing::StoreCarried);
            return;
        }
        let scroll = sb.scroll;
        let visible = self.visible(host);
        let sb = self.sidebar.as_ref().expect("active");
        let Some(index) = sb.geometry.entry_at(mx, my, scroll, visible.len()) else {
            return;
        };
        let key = self.sync.as_ref().expect("active").entries[visible[index]]
            .stack
            .clone();
        if (modifiers | host.modifiers().bits) & SHIFT != 0 {
            self.send_action(host, Action::TakeToInventory, Some(&key), -1);
        } else {
            self.outbox.push(Outgoing::Take {
                half: button == 1,
                key,
            });
        }
    }

    fn add_rule_from_search(&mut self, host: &dyn ClientHost) {
        let text = self.query.trim().to_owned();
        let Some(sb) = self.sidebar.as_mut() else {
            return;
        };
        let search = sb.id(Kind::Search);
        if Rule::is_valid(&text) {
            self.outbox.push(Outgoing::Rule(RuleRequest {
                op: RuleOp::Add,
                text,
            }));
            self.query.clear();
            if let Some(field) = search.and_then(|id| sb.widgets.text_field_mut(id)) {
                field.set_value("");
                field.text_color = TEXT;
            }
            sb.invalid_rule = None;
        } else if !text.is_empty() {
            if let Some(field) = search.and_then(|id| sb.widgets.text_field_mut(id)) {
                field.text_color = INVALID;
            }
            sb.invalid_rule = Some(text);
        }
        let _ = host;
    }
}

/// Which entries the tab and the search show, sorted (Java `Sidebar.filter`).
pub fn filter(
    host: &dyn ClientHost,
    sync: &ClientSync,
    infos: &[EntryInfo],
    query: &str,
) -> Vec<usize> {
    if sync.tab == Tab::AutoStore {
        return Vec::new();
    }
    let q = SearchQuery::parse(query);
    let candidates = search_tags(query);
    let tooltips = query.contains('$');
    let facts = items::HostFacts(host);
    let mut list = Vec::new();
    for (i, e) in sync.entries.iter().enumerate() {
        let (name, flags) = &infos[i];
        if !sync.tab.shows(flags) {
            continue;
        }
        let tooltip = if tooltips {
            tooltip_lines(host, &e.stack)
        } else {
            Vec::new()
        };
        let info: ItemInfo = items::info(&facts, &e.stack, name.clone(), &candidates, tooltip);
        if q.matches(&info) {
            list.push(SortEntry::new(i, info.id, info.name, e.amount, e.changed));
        }
    }
    sorting::sort(&list, sync.sort, sync.reversed)
        .into_iter()
        .map(|e| e.value)
        .collect()
}

/// Tags the search's `#` terms name, as full ids (Horizon cannot list an item's tags).
pub fn search_tags(query: &str) -> Vec<String> {
    query
        .split_whitespace()
        .map(|t| t.strip_prefix('-').filter(|r| !r.is_empty()).unwrap_or(t))
        .filter_map(|t| t.strip_prefix('#'))
        .filter(|t| !t.is_empty())
        .map(|t| {
            let t = t.to_lowercase();
            if t.contains(':') {
                t
            } else {
                format!("minecraft:{t}")
            }
        })
        .collect()
}

fn tooltip_lines(host: &dyn ClientHost, stack: &ItemStack) -> Vec<String> {
    ItemResource::of(stack)
        .tooltip(host, false, false)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|el| match el {
            TooltipElement::Text(t, _) => host.text_string(&t).ok(),
            _ => None,
        })
        .collect()
}

/// Whether `key` (vanilla's key name, `key.keyboard.q`) is the key the drop mapping is bound
/// to. The API names the bound key only as Controls shows it, so both are compared as shown;
/// Q when the mapping cannot be read.
fn is_drop_key(host: &dyn ClientHost, key: &str) -> bool {
    let bound = host
        .mapping("key.drop")
        .ok()
        .flatten()
        .and_then(|m| host.text_string(&m.label).ok());
    match bound {
        Some(bound) => key_label(host, key).is_some_and(|shown| shown.eq_ignore_ascii_case(&bound)),
        None => key == "key.keyboard.q",
    }
}

/// A key as Controls shows it: its translation (`Delete`), or a letter key's letter (`Q`).
fn key_label(host: &dyn ClientHost, key: &str) -> Option<String> {
    let shown = host.text_string(&Text::translate(key, Vec::new())).ok()?;
    if shown != key {
        return Some(shown);
    }
    key.strip_prefix("key.keyboard.")
        .filter(|k| k.chars().count() == 1)
        .map(str::to_uppercase)
}

fn modifier_down(modifier: StoreModifier, bits: u32) -> bool {
    bits & match modifier {
        StoreModifier::Ctrl => CONTROL,
        StoreModifier::Alt => ALT,
        StoreModifier::Shift => SHIFT,
    } != 0
}

fn carried(host: &dyn ClientHost) -> Option<ItemStack> {
    let menu = host.local_player()?.container_menu(host)?;
    menu.carried(host).flatten()
}

/// The main inventory index menu slot `slot` shows.
fn inventory_index(host: &dyn ClientHost, slot: usize) -> Option<i32> {
    let menu = host.local_player()?.container_menu(host)?;
    super::cursor::inventory_slots(&menu.slot_kinds(host)?)
        .into_iter()
        .find(|&(menu_slot, _)| menu_slot == slot)
        .map(|(_, inv)| inv as i32)
}

/// The menu slot under the mouse and its item.
fn slot_at(host: &dyn ClientHost, at: [f32; 2]) -> Option<(usize, Option<ItemStack>)> {
    let menu = host.local_player()?.container_menu(host)?;
    let boxes = menu.slot_boxes(host)?;
    let index = boxes.iter().position(|b| {
        b.is_some_and(|[x, y, w, h]| {
            at[0] >= x - 1.0 && at[0] < x + w + 1.0 && at[1] >= y - 1.0 && at[1] < y + h + 1.0
        })
    })?;
    Some((index, menu.slot(host, index).flatten()))
}

fn outline(draw: &mut dyn DrawContext, [x, y, w, h]: Rect, color: u32) {
    draw.fill(to_f32([x, y, w, 1]), color);
    draw.fill(to_f32([x, y + h - 1, w, 1]), color);
    draw.fill(to_f32([x, y + 1, 1, h - 2]), color);
    draw.fill(to_f32([x + w - 1, y + 1, 1, h - 2]), color);
}

/// Amount at 3/4 size in the bottom right corner of the cell, so 4 characters fit.
fn draw_amount(draw: &mut dyn DrawContext, text: &str, x: i32, y: i32) {
    let width = draw.text_width(text).round() as i32;
    let _ = draw.gui_paint(&[
        GuiDraw::Push(vec![
            PoseOp::Translate((x + 17) as f32, (y + 17) as f32),
            PoseOp::Scale(0.75, 0.75),
        ]),
        GuiDraw::Text {
            text: Text::literal(text),
            x: -width,
            y: -8,
            color: 0xFFFF_FFFF,
            shadow: true,
        },
        GuiDraw::Pop,
    ]);
}

/// `Font.plainSubstrByWidth`: the longest prefix not wider than `width`.
fn substr_by_width(draw: &dyn DrawContext, text: &str, width: f32) -> String {
    let mut end = 0;
    for (i, c) in text.char_indices() {
        let next = i + c.len_utf8();
        if draw.text_width(&text[..next]) > width {
            break;
        }
        end = next;
    }
    text[..end].to_owned()
}

/// `String.format("%,d")` in English.
pub fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

#[cfg(test)]
mod tests;
