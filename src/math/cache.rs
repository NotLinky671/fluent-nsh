//! What has already been laid out and drawn.
//!
//! A document can hold a hundred formulas and repaint them every frame, so
//! both steps are cached: parsing and layout by the expression, drawing by the
//! expression and the font size. Colour is not a key, because the painter
//! paints TeX black as `currentColor`: changing the theme re-uses the same
//! drawing.
//!
//! The caches are per thread and bounded: they hold the most recently used
//! formulas and drop the oldest, so a long scroll does not grow them without
//! end.

use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::Arc};

use nsh_core::prelude::Painter;

use super::error::MathError;
use super::expression::{MathDisplayMode, MathExpression, MathSyntax};
use super::layout::{MathLayout, typeset};
use super::renderer::draw;

/// How many formulas a cache holds.
pub const MATH_CACHE_CAPACITY: usize = 128;

/// A formula, by everything its layout depends on.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct MathKey {
    source: String,
    syntax: MathSyntax,
    display: MathDisplayMode,
}

impl MathKey {
    pub(crate) fn of(expression: &MathExpression) -> Self {
        Self {
            source: expression.trimmed().to_owned(),
            syntax: expression.math_syntax(),
            display: expression.mode(),
        }
    }
}

/// A drawing, by the formula and the size it was drawn at.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct PaintKey {
    formula: MathKey,
    /// The font size in points, by its bits: sizes are floats.
    size: u32,
}

/// A map that keeps its most recently used entries.
struct Bounded<K, V> {
    entries: HashMap<K, V>,
    /// The keys in use order, oldest first.
    order: Vec<K>,
}

impl<K: Clone + Eq + std::hash::Hash, V> Bounded<K, V> {
    fn new() -> Self {
        Self {
            entries: HashMap::new(),
            order: Vec::new(),
        }
    }

    fn get(&mut self, key: &K) -> Option<&V> {
        if self.entries.contains_key(key) {
            self.order.retain(|used| used != key);
            self.order.push(key.clone());
        }
        self.entries.get(key)
    }

    fn insert(&mut self, key: K, value: V) {
        if self.entries.insert(key.clone(), value).is_none() {
            self.order.push(key);
            while self.order.len() > MATH_CACHE_CAPACITY {
                let oldest = self.order.remove(0);
                self.entries.remove(&oldest);
            }
        }
    }

    fn len(&self) -> usize {
        self.entries.len()
    }

    fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
    }
}

thread_local! {
    static LAYOUTS: RefCell<Bounded<MathKey, Arc<MathLayout>>> = RefCell::new(Bounded::new());
    static PAINTERS: RefCell<Bounded<PaintKey, Rc<Painter>>> = RefCell::new(Bounded::new());
}

/// `expression` laid out, from the cache when it is there.
pub(crate) fn layout(expression: &MathExpression) -> Result<Arc<MathLayout>, MathError> {
    let key = MathKey::of(expression);
    if let Some(hit) = LAYOUTS.with(|cache| cache.borrow_mut().get(&key).cloned()) {
        return Ok(hit);
    }
    let layout = Arc::new(typeset(expression, expression.mode())?);
    LAYOUTS.with(|cache| cache.borrow_mut().insert(key, layout.clone()));
    Ok(layout)
}

/// `expression` drawn at `size` points per em, from the cache when it is
/// there, with the layout it was drawn from.
pub(crate) fn paint(
    expression: &MathExpression,
    size: f32,
) -> Result<(Arc<MathLayout>, Rc<Painter>), MathError> {
    let layout = layout(expression)?;
    let key = PaintKey {
        formula: MathKey::of(expression),
        size: size.to_bits(),
    };
    if let Some(hit) = PAINTERS.with(|cache| cache.borrow_mut().get(&key).cloned()) {
        return Ok((layout, hit));
    }
    let painter = Rc::new(draw(&layout, size));
    PAINTERS.with(|cache| cache.borrow_mut().insert(key, painter.clone()));
    Ok((layout, painter))
}

/// How many laid out formulas the current thread holds.
pub fn math_layout_cache_len() -> usize {
    LAYOUTS.with(|cache| cache.borrow().len())
}

/// How many formula drawings the current thread holds.
pub fn math_paint_cache_len() -> usize {
    PAINTERS.with(|cache| cache.borrow().len())
}

/// Drops every cached formula of the current thread.
pub fn clear_math_cache() {
    LAYOUTS.with(|cache| cache.borrow_mut().clear());
    PAINTERS.with(|cache| cache.borrow_mut().clear());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_formula_is_laid_out_once() {
        clear_math_cache();
        let expression = MathExpression::new("a + b");
        let first = layout(&expression).unwrap();
        let second = layout(&expression).unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(math_layout_cache_len(), 1);
    }

    #[test]
    fn another_expression_is_another_entry() {
        clear_math_cache();
        layout(&MathExpression::new("a")).unwrap();
        layout(&MathExpression::new("b")).unwrap();
        assert_eq!(math_layout_cache_len(), 2);
        // The mode is part of the key: display style sets differently.
        layout(&MathExpression::new("a").display_mode(MathDisplayMode::Block)).unwrap();
        assert_eq!(math_layout_cache_len(), 3);
    }

    #[test]
    fn a_drawing_is_re_used_until_its_size_changes() {
        clear_math_cache();
        let expression = MathExpression::new("x^2");
        let (_, small) = paint(&expression, 14.0).unwrap();
        let (_, again) = paint(&expression, 14.0).unwrap();
        assert!(Rc::ptr_eq(&small, &again));
        let (_, large) = paint(&expression, 28.0).unwrap();
        assert!(!Rc::ptr_eq(&small, &large));
        assert_eq!(math_paint_cache_len(), 2);
    }

    #[test]
    fn a_bad_formula_is_not_cached() {
        clear_math_cache();
        assert!(layout(&MathExpression::new("\\frac{a}")).is_err());
        assert_eq!(math_layout_cache_len(), 0);
    }

    #[test]
    fn the_cache_is_bounded() {
        clear_math_cache();
        for i in 0..(MATH_CACHE_CAPACITY + 8) {
            layout(&MathExpression::new(format!("x_{{{i}}}"))).unwrap();
        }
        assert_eq!(math_layout_cache_len(), MATH_CACHE_CAPACITY);
    }

    #[test]
    fn clearing_drops_everything() {
        layout(&MathExpression::new("q")).unwrap();
        paint(&MathExpression::new("q"), 12.0).unwrap();
        clear_math_cache();
        assert_eq!(math_layout_cache_len(), 0);
        assert_eq!(math_paint_cache_len(), 0);
    }
}
