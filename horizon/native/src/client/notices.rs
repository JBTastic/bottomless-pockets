//! Small list at the bottom right: what auto-store just put away. Same items are merged (Java
//! `NoticeHud`).

use std::collections::VecDeque;

use mod_api::{DrawContext, ItemStack};

use crate::amount_format;

pub const SHOW_MS: u64 = 4000;
pub const MAX: usize = 6;

#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    pub stack: ItemStack,
    pub count: i64,
    pub until: u64,
}

#[derive(Debug, Default)]
pub struct Notices {
    list: VecDeque<Notice>,
}

impl Notices {
    pub fn add(&mut self, stack: ItemStack, count: i64, now: u64) {
        let until = now + SHOW_MS;
        if let Some(n) = self
            .list
            .iter_mut()
            .find(|n| n.stack.is_stackable_with(&stack))
        {
            n.count = n.count.saturating_add(count);
            n.until = until;
            return;
        }
        self.list.push_front(Notice {
            stack,
            count,
            until,
        });
        self.list.truncate(MAX);
    }

    pub fn clear(&mut self) {
        self.list.clear();
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Drops expired notices and draws the rest, newest at the bottom.
    pub fn draw(&mut self, draw: &mut dyn DrawContext, now: u64, show: bool) {
        self.list.retain(|n| n.until >= now);
        if self.list.is_empty() || !show {
            return;
        }
        let [width, height] = draw.size();
        let mut y = height as i32 - 20;
        for n in &self.list {
            let text = format!("+{}", amount_format::compact(n.count));
            let w = 18 + draw.text_width(&text) as i32;
            let x = width as i32 - w - 4;
            draw.fill(
                [(x - 2) as f32, (y - 1) as f32, (w + 4) as f32, 18.0],
                0x9000_0000,
            );
            draw.item_stack(&n.stack, [x as f32, y as f32], 16.0);
            draw.text(&text, [(x + 18) as f32, (y + 4) as f32], 0xFFFF_FFFF, true);
            y -= 19;
        }
    }
}
