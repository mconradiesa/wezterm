//! Dragging a tab in the tab bar to move it to a new position.
//!
//! While a tab is being dragged, it is hidden in the tab bar and a
//! translucent copy of it follows the mouse pointer.  A marker shows the
//! gap between tabs that the tab will be moved to when the mouse button
//! is released.  Releasing the button anywhere else, pressing escape or
//! the window losing focus cancels the drag, leaving the tabs unchanged.
use crate::tabbar::{tab_drop_position, TabBarItem, TabDropPosition, TabExtent};
use crate::termwindow::box_model::*;
use crate::termwindow::modal::Modal;
use crate::termwindow::render::corners::{
    BOTTOM_LEFT_ROUNDED_CORNER, BOTTOM_RIGHT_ROUNDED_CORNER, TOP_LEFT_ROUNDED_CORNER,
    TOP_RIGHT_ROUNDED_CORNER,
};
use crate::termwindow::{DimensionContext, TermWindow, UIItem, UIItemType};
use crate::utilsprites::RenderMetrics;
use config::{Dimension, TabBarColors};
use mux::tab::TabId;
use mux::Mux;
use std::cell::{Ref, RefCell};
use wezterm_term::{KeyCode, KeyModifiers};
use window::{CursorIcon, MouseEvent, MouseEventKind as WMEK, MousePress, RectF, WindowOps};

/// How opaque the copy of the tab that follows the pointer is
const GHOST_OPACITY: f32 = 0.7;

pub struct TabDrag {
    tab_id: TabId,
    /// The text of the tab title, as it was shown in the tab bar
    title: String,
    /// The position and size of the tab when the drag started
    tab_bounds: UIItem,
    /// The offset of the pointer from the top left of the tab
    /// when the drag started
    grab_offset: (isize, isize),
    /// The most recent position of the pointer
    pointer: RefCell<(isize, isize)>,
    element: RefCell<Option<Vec<ComputedElement>>>,
}

impl TabDrag {
    pub fn new(
        tab_id: TabId,
        title: String,
        tab_bounds: UIItem,
        start_event: &MouseEvent,
        event: &MouseEvent,
    ) -> Self {
        Self {
            tab_id,
            title,
            grab_offset: (
                start_event.coords.x - tab_bounds.x as isize,
                start_event.coords.y - tab_bounds.y as isize,
            ),
            tab_bounds,
            pointer: RefCell::new((event.coords.x, event.coords.y)),
            element: RefCell::new(None),
        }
    }

    pub fn tab_id(&self) -> TabId {
        self.tab_id
    }

    /// Returns the current index of the dragged tab in the window
    fn tab_idx(&self, term_window: &TermWindow) -> Option<usize> {
        Mux::get()
            .get_window(term_window.mux_window_id)?
            .get_tab_idx_for_id(self.tab_id)
    }

    /// Returns the position of the tabs as they were last painted
    fn tab_extents(term_window: &TermWindow) -> Vec<TabExtent> {
        let mut extents: Vec<TabExtent> = term_window
            .ui_items
            .iter()
            .filter_map(|item| match item.item_type {
                UIItemType::TabBar(TabBarItem::Tab { tab_idx, .. }) => Some(TabExtent {
                    tab_idx,
                    x: item.x,
                    width: item.width,
                }),
                _ => None,
            })
            .collect();
        extents.sort_by_key(|extent| extent.tab_idx);
        extents
    }

    /// Computes where the tab would be placed if it were dropped now
    fn drop_position(&self, term_window: &TermWindow) -> Option<TabDropPosition> {
        let (x, y) = *self.pointer.borrow();

        // Allow some vertical slack around the tab bar, so that the
        // pointer doesn't have to be kept precisely within it
        let slack = self.tab_bounds.height as isize / 2;
        let top = self.tab_bounds.y as isize - slack;
        let bottom = (self.tab_bounds.y + self.tab_bounds.height) as isize + slack;
        if y < top || y > bottom {
            return None;
        }

        let tab_idx = self.tab_idx(term_window)?;
        tab_drop_position(&Self::tab_extents(term_window), tab_idx, x.max(0) as usize)
    }

    /// Ends the drag, moving the tab if `drop` is true and the
    /// pointer is at a valid position.
    fn finish(&self, term_window: &mut TermWindow, drop: bool) {
        let position = if drop {
            self.drop_position(term_window)
        } else {
            None
        };

        term_window.cancel_modal();
        if let Some(window) = term_window.window.as_ref() {
            window.set_cursor(Some(CursorIcon::Default));
        }

        if let Some(position) = position {
            // move_tab operates on the active tab, which became the
            // dragged tab when the mouse was pressed on it; don't move
            // anything if that has since changed.
            let active_tab_idx = Mux::get()
                .get_window(term_window.mux_window_id)
                .map(|window| window.get_active_tab_idx());
            if active_tab_idx.is_some() && active_tab_idx == self.tab_idx(term_window) {
                if let Err(err) = term_window.move_tab(position.tab_idx) {
                    log::error!("Failed to move tab to {}: {err:#}", position.tab_idx);
                }
            }
        }

        // Show the tab again
        term_window.update_title();
    }

    fn compute(&self, term_window: &mut TermWindow) -> anyhow::Result<Vec<ComputedElement>> {
        let font = if term_window.config.use_fancy_tab_bar {
            term_window.fonts.title_font()?
        } else {
            term_window.fonts.default_font()?
        };
        let metrics = RenderMetrics::with_font_metrics(&font.metrics());
        let colors = term_window
            .config
            .resolved_palette
            .tab_bar
            .clone()
            .unwrap_or_else(TabBarColors::default);
        let active_tab = colors.active_tab();

        let tab_width = self.tab_bounds.width as f32;
        let tab_height = self.tab_bounds.height as f32;
        let cell_height = metrics.cell_size.height as f32;
        let window_width = term_window.dimensions.pixel_width as f32;
        let window_height = term_window.dimensions.pixel_height as f32;

        let corner = |poly| SizedPoly {
            width: Dimension::Cells(0.25),
            height: Dimension::Cells(0.25),
            poly,
        };

        let ghost = Element::new(&font, ElementContent::Text(self.title.clone()))
            .colors(ElementColors {
                border: BorderColor::new(active_tab.fg_color.to_linear().mul_alpha(GHOST_OPACITY)),
                bg: active_tab
                    .bg_color
                    .to_linear()
                    .mul_alpha(GHOST_OPACITY)
                    .into(),
                text: active_tab
                    .fg_color
                    .to_linear()
                    .mul_alpha(GHOST_OPACITY)
                    .into(),
            })
            .padding(BoxDimension {
                left: Dimension::Pixels(0.),
                right: Dimension::Pixels(0.),
                // Vertically center the title within the tab height
                top: Dimension::Pixels(((tab_height - cell_height) / 2.).max(0.)),
                bottom: Dimension::Pixels(0.),
            })
            .border(BoxDimension::new(Dimension::Pixels(1.)))
            .border_corners(Some(Corners {
                top_left: corner(TOP_LEFT_ROUNDED_CORNER),
                top_right: corner(TOP_RIGHT_ROUNDED_CORNER),
                bottom_left: corner(BOTTOM_LEFT_ROUNDED_CORNER),
                bottom_right: corner(BOTTOM_RIGHT_ROUNDED_CORNER),
            }))
            .min_width(Some(Dimension::Pixels(tab_width)))
            .min_height(Some(Dimension::Pixels(tab_height)));

        // Keep the copy of the tab at the same position relative to the
        // pointer as when the drag started, but within the window
        let (pointer_x, pointer_y) = *self.pointer.borrow();
        let ghost_x = ((pointer_x - self.grab_offset.0) as f32)
            .min(window_width - tab_width)
            .max(0.);
        let ghost_y = ((pointer_y - self.grab_offset.1) as f32)
            .min(window_height - tab_height)
            .max(0.);

        let mut computed = vec![self.layout(
            term_window,
            &metrics,
            euclid::rect(ghost_x, ghost_y, tab_width, tab_height),
            &ghost,
        )?];

        if let Some(position) = self.drop_position(term_window) {
            let marker_width = (metrics.underline_height * 2).max(2) as f32;
            let marker = Element::new(&font, ElementContent::Text(String::new()))
                .colors(ElementColors {
                    border: BorderColor::default(),
                    bg: active_tab.fg_color.to_linear().into(),
                    text: active_tab.fg_color.to_linear().into(),
                })
                .min_width(Some(Dimension::Pixels(marker_width)))
                .min_height(Some(Dimension::Pixels(tab_height)));

            computed.push(self.layout(
                term_window,
                &metrics,
                euclid::rect(
                    (position.x as f32 - marker_width / 2.).max(0.),
                    self.tab_bounds.y as f32,
                    marker_width,
                    tab_height,
                ),
                &marker,
            )?);
        }

        Ok(computed)
    }

    fn layout(
        &self,
        term_window: &TermWindow,
        metrics: &RenderMetrics,
        bounds: RectF,
        element: &Element,
    ) -> anyhow::Result<ComputedElement> {
        let dimensions = term_window.dimensions;
        term_window.compute_element(
            &LayoutContext {
                height: DimensionContext {
                    dpi: dimensions.dpi as f32,
                    pixel_max: dimensions.pixel_height as f32,
                    pixel_cell: metrics.cell_size.height as f32,
                },
                width: DimensionContext {
                    dpi: dimensions.dpi as f32,
                    pixel_max: dimensions.pixel_width as f32,
                    pixel_cell: metrics.cell_size.width as f32,
                },
                bounds,
                metrics,
                gl_state: term_window.render_state.as_ref().unwrap(),
                zindex: 100,
            },
            element,
        )
    }
}

impl Modal for TabDrag {
    fn mouse_event(&self, event: MouseEvent, term_window: &mut TermWindow) -> anyhow::Result<bool> {
        match event.kind {
            WMEK::Move => {
                self.pointer.replace((event.coords.x, event.coords.y));
                self.element.borrow_mut().take();
                if let Some(window) = term_window.window.as_ref() {
                    window.set_cursor(Some(CursorIcon::Grabbing));
                    window.invalidate();
                }
            }
            WMEK::Release(MousePress::Left) => {
                self.pointer.replace((event.coords.x, event.coords.y));
                self.finish(term_window, true);
            }
            WMEK::Press(_) | WMEK::Release(_) => self.finish(term_window, false),
            WMEK::VertWheel(_) | WMEK::HorzWheel(_) => {}
        }
        // Nothing else should respond to the mouse while dragging
        Ok(true)
    }

    fn key_down(
        &self,
        key: KeyCode,
        mods: KeyModifiers,
        term_window: &mut TermWindow,
    ) -> anyhow::Result<bool> {
        if (key, mods) == (KeyCode::Escape, KeyModifiers::NONE) {
            self.finish(term_window, false);
        }
        // Swallow other keys, as key assignments could otherwise
        // change the tabs while one is being dragged
        Ok(true)
    }

    fn computed_element(
        &self,
        term_window: &mut TermWindow,
    ) -> anyhow::Result<Ref<'_, [ComputedElement]>> {
        if self.element.borrow().is_none() {
            let element = self.compute(term_window)?;
            self.element.borrow_mut().replace(element);
        }
        Ok(Ref::map(self.element.borrow(), |v| {
            v.as_ref().unwrap().as_slice()
        }))
    }

    fn reconfigure(&self, _term_window: &mut TermWindow) {
        self.element.borrow_mut().take();
    }
}
