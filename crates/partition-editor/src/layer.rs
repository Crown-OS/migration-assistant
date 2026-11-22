//! A geometry cache that redraws only when the value it was drawn from changes.

use iced::widget::canvas::{Cache, Frame, Geometry};
use iced::{Renderer, Size};
use std::cell::Cell;

pub struct Layer<Key: Copy + PartialEq> {
    cache: Cache,
    drawn_for: Cell<Option<Key>>,
}

impl<Key: Copy + PartialEq> Default for Layer<Key> {
    fn default() -> Self {
        Self {
            cache: Cache::new(),
            drawn_for: Cell::new(None),
        }
    }
}

impl<Key: Copy + PartialEq> Layer<Key> {
    pub fn draw(
        &self,
        renderer: &Renderer,
        size: Size,
        key: Key,
        paint: impl FnOnce(&mut Frame),
    ) -> Geometry {
        if self.drawn_for.replace(Some(key)) != Some(key) {
            self.cache.clear();
        }
        self.cache.draw(renderer, size, paint)
    }
}
