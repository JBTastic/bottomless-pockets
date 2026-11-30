//! The sidebar's pure parts and its drawing, against a recording draw context.

use mod_api::client::hud_layout::PoseOp;
use mod_api::{DrawContext, GuiDraw, TextFormError};

use super::*;

/// Records fills and texts; text is 6 pixels per character.
#[derive(Default)]
pub struct Recorder {
    pub fills: Vec<([f32; 4], u32)>,
    pub texts: Vec<(String, [f32; 2])>,
    pub paints: Vec<Vec<GuiDraw>>,
}

impl DrawContext for Recorder {
    fn size(&self) -> [f32; 2] {
        [427.0, 240.0]
    }
    fn fill(&mut self, rect: [f32; 4], argb: u32) {
        self.fills.push((rect, argb));
    }
    fn text(&mut self, text: &str, at: [f32; 2], _: u32, _: bool) {
        self.texts.push((text.to_owned(), at));
    }
    fn text_width(&self, text: &str) -> f32 {
        6.0 * text.chars().count() as f32
    }
    fn item_stack(&mut self, _: &ItemStack, _: [f32; 2], _: f32) -> bool {
        true
    }
    fn gui_paint(&mut self, draws: &[GuiDraw]) -> Result<(), TextFormError> {
        self.paints.push(draws.to_vec());
        Ok(())
    }
}

#[test]
fn grouped_like_java_format() {
    assert_eq!(grouped(0), "0");
    assert_eq!(grouped(999), "999");
    assert_eq!(grouped(1000), "1,000");
    assert_eq!(grouped(1_234_567), "1,234,567");
    assert_eq!(grouped(-12_345), "-12,345");
}

#[test]
fn search_tags_from_hash_terms() {
    assert_eq!(
        search_tags("oak #planks -#minecraft:logs #C:Ores # $x"),
        ["minecraft:planks", "minecraft:logs", "c:ores"]
    );
    assert!(search_tags("dirt @create").is_empty());
}

#[test]
fn store_modifier_bits() {
    assert!(modifier_down(StoreModifier::Ctrl, CONTROL));
    assert!(!modifier_down(StoreModifier::Ctrl, SHIFT | ALT));
    assert!(modifier_down(StoreModifier::Alt, ALT | SHIFT));
    assert!(modifier_down(StoreModifier::Shift, SHIFT));
}

#[test]
fn substring_by_width() {
    let r = Recorder::default();
    assert_eq!(substr_by_width(&r, "#minecraft:planks", 30.0), "#mine");
    assert_eq!(substr_by_width(&r, "dirt", 100.0), "dirt");
    assert_eq!(substr_by_width(&r, "dirt", 1.0), "");
}

#[test]
fn amount_is_drawn_at_three_quarters_right_aligned() {
    let mut r = Recorder::default();
    draw_amount(&mut r, "1.2k", 100, 50);
    let ops = &r.paints[0];
    assert_eq!(
        ops[0],
        GuiDraw::Push(vec![
            PoseOp::Translate(117.0, 67.0),
            PoseOp::Scale(0.75, 0.75)
        ])
    );
    match &ops[1] {
        GuiDraw::Text { x, y, shadow, .. } => assert_eq!((*x, *y, *shadow), (-24, -8, true)),
        other => panic!("{other:?}"),
    }
    assert_eq!(ops[2], GuiDraw::Pop);
}

#[test]
fn outline_is_four_edges() {
    let mut r = Recorder::default();
    outline(&mut r, [10, 20, 30, 40], 1);
    let total: f32 = r.fills.iter().map(|(rect, _)| rect[2] * rect[3]).sum();
    assert_eq!(total, 30.0 * 2.0 + 38.0 * 2.0);
}

#[test]
fn notices_merge_expire_and_draw_bottom_right() {
    let world = crate::actions::tests::World::new();
    let mut n = crate::client::notices::Notices::default();
    n.add(world.stack("dirt", 1), 5, 0);
    n.add(world.stack("oak_planks", 1), 2, 100);
    n.add(world.stack("dirt", 1), 1500, 200);
    assert_eq!(n.len(), 2);
    let mut r = Recorder::default();
    n.draw(&mut r, 1000, true);
    // the merged dirt notice keeps its place at the bottom
    assert_eq!(r.texts[0].0, "+2");
    assert_eq!(r.texts[1].0, "+1.5k");
    assert_eq!(r.texts[0].1[1], 240.0 - 20.0 + 4.0);
    n.draw(&mut Recorder::default(), 4150, true);
    assert_eq!(n.len(), 1, "dirt shown until 4200, planks expired at 4100");
    let mut hidden = Recorder::default();
    n.draw(&mut hidden, 4150, false);
    assert!(hidden.texts.is_empty());
}

#[test]
fn sidebar_applies_to_container_screens_only() {
    let screen = |id: &'static str, menu: Option<&'static str>| -> ScreenView<'static> {
        mod_api::__private::built::ScreenView {
            id,
            menu,
            title: None,
            rect: [125.0, 37.0, 176.0, 166.0],
            slots: 63,
            mouse: [0.0, 0.0],
            partial_tick: 0.0,
        }
        .into()
    };
    let c = PocketsConfig::DEFAULT;
    assert!(applies(
        &screen("inventory", Some("minecraft:generic_9x3")),
        &c
    ));
    assert!(applies(&screen("inventory", None), &c));
    assert!(!applies(&screen("creative", None), &c));
    assert!(!applies(&screen("paused", None), &c));
    let excluded = PocketsConfig::new(
        0,
        0,
        Vec::new(),
        true,
        true,
        crate::layout::Side::Right,
        true,
        StoreModifier::Ctrl,
        vec!["minecraft:furnace".into()],
    )
    .unwrap();
    assert!(!applies(
        &screen("inventory", Some("minecraft:furnace")),
        &excluded
    ));
    assert!(applies(
        &screen("inventory", Some("minecraft:generic_9x3")),
        &excluded
    ));
}
