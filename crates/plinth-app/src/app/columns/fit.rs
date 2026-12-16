//! Manual Fit to contents. A lens can contain thousands of rows, so measure
//! a few at a time and commit the columns and window together at the end.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use plinth_core::layout::{FIT_AREA_LIMIT_PERCENT, fit_size};
use plinth_core::typography::Typography;
use plinth_core::{Item, Rect, Size};
use plinth_platform::work_area_at;

use super::{
    App, BASE_DPI, Command, FitColumnGeometry, ItemLayout, Space, SpaceId, SpaceView, Surface, Ui,
    details_cells, fit_columns_view, item_label_str, shown_details_columns, space_dpi,
};
use crate::app::Timer;
use crate::app::effect::Effect;
use crate::scene::details_columns;

const FIT_LABEL: &str = "Fit to contents";
const ROWS_PER_BATCH: usize = 32;
const MEASURE_BUDGET: Duration = Duration::from_millis(4);
const FIT_INTERVAL_MS: u32 = 10;

fn fit_question(requested: Size, work: Size) -> Option<String> {
    let area = |size: Size| i64::from(size.width) * i64::from(size.height);
    let capped = requested.width > work.width || requested.height > work.height;
    if !capped && area(requested) * 100 <= area(work) * FIT_AREA_LIMIT_PERCENT {
        return None;
    }
    let width = requested.width.min(work.width);
    let height = requested.height.min(work.height);
    let reason = if capped {
        "Some content will still need scrolling to keep the space on this screen.".to_owned()
    } else {
        format!("This will use more than {FIT_AREA_LIMIT_PERCENT}% of the available screen area.")
    };
    Some(format!(
        "Resize this space to {width} × {height} pixels?\n\n{reason}"
    ))
}

pub(in crate::app) struct LensFit {
    id: SpaceId,
    revision: u64,
    rect: Rect,
    view: SpaceView,
    extensions: bool,
    onedrive: bool,
    typography: Typography,
    geometry: FitColumnGeometry,
    headers: Vec<i32>,
    widest: Vec<i32>,
    next: usize,
}

impl LensFit {
    fn new(app: &App, space: &Space, measure: impl FnOnce(&[&str]) -> Vec<i32>) -> Self {
        let id = space.id;
        let onedrive = app.is_onedrive_lens(id);
        let labels: Vec<_> = shown_details_columns(space.view(), onedrive)
            .map(|(column, _)| column.label)
            .collect();
        Self {
            id,
            revision: space.items_revision(),
            rect: space.rect(),
            view: space.view().clone(),
            extensions: app.shows_extensions(Surface::Space(id)),
            onedrive,
            typography: app.config.typography.clone(),
            geometry: app.fit_column_geometry(id, space_dpi(id.0), app.metrics_of(id).header),
            headers: measure(&labels),
            widest: vec![0; labels.len()],
            next: 0,
        }
    }

    fn current(&self, app: &App, space: &Space) -> bool {
        space.can_fit()
            && space.is_lens()
            && self.revision == space.items_revision()
            && self.rect == space.rect()
            && self.view == *space.view()
            && self.extensions == app.shows_extensions(Surface::Space(self.id))
            && self.onedrive == app.is_onedrive_lens(self.id)
            && self.typography == app.config.typography
            && self.geometry
                == app.fit_column_geometry(
                    self.id,
                    space_dpi(self.id.0),
                    app.metrics_of(self.id).header,
                )
    }

    /// Format and measure only one batch at a time. Repeated types, dates
    /// and sizes need only one text layout per distinct value in the batch.
    fn batch(&mut self, items: &[Item], measure: impl FnOnce(&[&str]) -> Vec<i32>) -> bool {
        let end = (self.next + ROWS_PER_BATCH).min(items.len());
        let rows = &items[self.next..end];
        let mut cells = HashSet::new();
        for item in rows {
            for (column, value) in details_cells(&self.view, item, self.onedrive)
                .into_iter()
                .enumerate()
            {
                if !value.is_empty() {
                    cells.insert((column + 1, value));
                }
            }
        }
        let labels: Vec<_> = rows
            .iter()
            .map(|item| item_label_str(item, self.extensions))
            .chain(cells.iter().map(|(_, text)| text.as_str()))
            .collect();
        let widths = measure(&labels);
        for (column, width) in std::iter::repeat_n(0, rows.len())
            .chain(cells.iter().map(|(column, _)| *column))
            .zip(widths)
        {
            self.widest[column] = self.widest[column].max(width);
        }
        self.next = end;
        end == items.len()
    }

    fn command(self) -> Command {
        let fitted = fit_columns_view(
            &self.view,
            self.onedrive,
            &self.headers,
            &self.widest,
            self.geometry,
        );
        // Use the painter's per-column rounding, including the held Name width.
        // Details runs edge to edge, so the rightmost edge is the content width.
        let columns = details_columns(&fitted, 0, 0, 0, 0, self.geometry.scale, self.onedrive);
        let content_width = columns.last().map_or(0, |column| column.rect.right());
        Command::FitLensColumns {
            id: self.id,
            columns: fitted.columns,
            content_width,
        }
    }
}

impl App {
    pub(in crate::app) fn fit_space_to_contents(&mut self, ui: &mut Ui, id: SpaceId) {
        let Some(space) = self
            .config
            .desktop
            .space(id)
            .filter(|space| space.can_fit())
        else {
            return;
        };
        if !space.is_lens() {
            self.finish_fit(ui, id, self.fit_command(id));
            return;
        }
        let dpi = (space_dpi(id.0) * BASE_DPI).round() as u32;
        let size = self.theme_for(id).label_size;
        let fit = LensFit::new(self, space, |labels| {
            ui.measure_label_widths(labels, ItemLayout::Details, size, dpi)
        });
        self.pending_fits.retain(|job| job.id != id);
        self.pending_fits.push_front(fit);
        self.continue_fit(ui);
    }

    pub(in crate::app) fn continue_fit(&mut self, ui: &mut Ui) {
        Self::clear_timer(ui, Timer::FitColumns);
        if !self.undo.is_recording()
            && let Some(fit) = self.pending_fits.pop_front()
        {
            self.measure_fit(ui, fit);
        }
        if !self.pending_fits.is_empty() {
            Self::set_timer(ui, Timer::FitColumns, FIT_INTERVAL_MS);
        }
    }

    fn measure_fit(&mut self, ui: &mut Ui, mut fit: LensFit) {
        let id = fit.id;
        let Some(space) = self
            .config
            .desktop
            .space(id)
            .filter(|space| fit.current(self, space))
        else {
            return;
        };
        let dpi = (fit.geometry.scale * BASE_DPI).round() as u32;
        let size = self.theme_for(id).label_size;
        let start = Instant::now();
        while !fit.batch(space.items(), |labels| {
            ui.measure_label_widths(labels, ItemLayout::Details, size, dpi)
        }) {
            if start.elapsed() >= MEASURE_BUDGET {
                self.pending_fits.push_back(fit);
                return;
            }
        }
        self.finish_fit(ui, id, fit.command());
    }

    fn finish_fit(&mut self, ui: &mut Ui, id: SpaceId, command: Command) {
        let effects = self.record_fit(id, command, |question| {
            ui.choose(FIT_LABEL, question, &["Continue", "Cancel"], 1) == Some(0)
        });
        self.run(ui, effects);
        if self.settings_ui.is_open() {
            self.refresh_settings(ui);
        }
    }

    pub(in crate::app) fn record_fit(
        &mut self,
        id: SpaceId,
        command: Command,
        confirm: impl FnOnce(&str) -> bool,
    ) -> Vec<Effect> {
        let Some(space) = self
            .config
            .desktop
            .space(id)
            .filter(|space| space.can_fit())
        else {
            return Vec::new();
        };
        let rect = space.rect();
        let work = work_area_at(rect.center());
        let requested = match &command {
            Command::FitToContents {
                metrics, grouping, ..
            } => fit_size(space, *metrics, grouping.clone(), self.layout_for(id), work),
            Command::FitLensColumns { content_width, .. } => Size::new(
                content_width + space.unfolded_tab_chrome_width(),
                rect.height,
            ),
            _ => return Vec::new(),
        };
        if let Some(question) = fit_question(requested, work.size()) {
            let revision = space.items_revision();
            let view = space.view().clone();
            if !confirm(&question)
                || !self.config.desktop.space(id).is_some_and(|now| {
                    now.can_fit()
                        && now.rect() == rect
                        && now.items_revision() == revision
                        && now.view() == &view
                })
                || work_area_at(rect.center()) != work
            {
                return Vec::new();
            }
        }
        let columns = matches!(command, Command::FitLensColumns { .. });
        let effects = self.record_effects(FIT_LABEL, command, self.space_center(id), Vec::new());
        if !effects.is_empty() {
            self.view_cache.set_scroll_x(id, 0);
            if !columns {
                self.view_cache.set_scroll(id, 0);
            } else if let Some(session) = self.settings_ui.session_mut()
                && let Some(space) = self.config.desktop.space(id)
            {
                session.keep_column_widths(space);
            }
        }
        effects
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{apply, create_lens};
    use crate::settings::Session;
    use plinth_config::{Config, ConfigStore};
    use plinth_core::{Column, ItemFacts, ItemId, ViewMode};

    fn lens() -> (App, SpaceId) {
        let mut app = App::new(
            Config::new(),
            ConfigStore::with_path("C:/nowhere/plinth.toml"),
            false,
        );
        let id = create_lens(
            &mut app.config.desktop,
            "Downloads",
            Rect::new(10, 10, 350, 250),
            "C:/Downloads",
        );
        let view = SpaceView::default()
            .with_mode(ViewMode::Details)
            .with_column_toggled(Column::Kind)
            .with_column_toggled(Column::Modified);
        apply(&mut app.config.desktop, Command::SetSpaceView { id, view });
        (app, id)
    }

    fn widths(labels: &[&str]) -> Vec<i32> {
        labels.iter().map(|label| label.len() as i32 * 8).collect()
    }

    #[test]
    fn only_large_or_overflowing_fits_ask_and_report_the_actual_size() {
        let work = Size::new(1000, 800);
        assert_eq!(fit_question(Size::new(600, 400), work), None);
        for (requested, expected) in [
            (Size::new(601, 400), "601 × 400"),
            (Size::new(1001, 100), "1000 × 100"),
            (Size::new(100, 801), "100 × 800"),
        ] {
            assert!(fit_question(requested, work).unwrap().contains(expected));
        }
    }

    #[test]
    fn wide_values_in_the_final_batch_count_and_the_painted_columns_fit_at_fractional_dpi() {
        let (app, id) = lens();
        let space = app.config.desktop.space(id).unwrap();
        let mut fit = LensFit::new(&app, space, widths);
        fit.geometry.scale = 1.5;
        let mut items: Vec<_> = (0..ROWS_PER_BATCH * 3)
            .map(|index| Item::new(ItemId(index as u64), "iiiiiiiiii.txt", ItemFacts::default()))
            .collect();
        items.push(Item::new(
            ItemId(999),
            "WWW.txt",
            ItemFacts {
                size: Some(10_000_000),
                ..ItemFacts::default()
            },
        ));
        while !fit.batch(&items, |labels| {
            labels
                .iter()
                .map(|s| {
                    if s.starts_with("WWW") {
                        333
                    } else if s.starts_with('i') {
                        32
                    } else {
                        153
                    }
                })
                .collect()
        }) {}
        assert_eq!(fit.widest, [333, 153]);
        let geometry = fit.geometry;
        let Command::FitLensColumns {
            columns,
            content_width,
            ..
        } = fit.command()
        else {
            panic!()
        };
        let fitted = SpaceView {
            columns,
            ..space.view().clone()
        };
        let drawn = details_columns(&fitted, content_width, 0, 0, 30, 1.5, false);
        assert!(drawn[0].rect.width >= 333 + geometry.name_overhead);
        assert!(drawn[1].rect.width >= 153 + geometry.cell_overhead);
        assert_eq!(drawn[1].rect.right(), content_width);
    }

    #[test]
    fn a_replaced_listing_invalidates_incomplete_measurements_even_at_the_same_count() {
        let (mut app, id) = lens();
        let listing = |name: &str| Command::SyncLens {
            id,
            items: vec![Item::new(ItemId(1), name, ItemFacts::default())],
        };
        apply(&mut app.config.desktop, listing("short.txt"));
        let space = app.config.desktop.space(id).unwrap();
        let fit = LensFit::new(&app, space, widths);
        assert!(fit.current(&app, space));
        apply(&mut app.config.desktop, listing("much longer.txt"));
        assert!(!fit.current(&app, app.config.desktop.space(id).unwrap()));
    }

    #[test]
    fn cancel_keeps_geometry_scroll_and_history_and_continue_undoes_as_one_step() {
        let (mut app, id) = lens();
        let space = app.config.desktop.space(id).unwrap();
        let before = space.undo_snapshot();
        let work = work_area_at(space.rect().center());
        let fit = Command::FitLensColumns {
            id,
            columns: space.view().with_column_width(Column::Name, 500).columns,
            content_width: work.width + 10,
        };
        app.view_cache.set_scroll(id, 80);
        app.view_cache.set_scroll_x(id, 33);
        assert!(app.record_fit(id, fit.clone(), |_| false).is_empty());
        assert_eq!(
            app.config.desktop.space(id).unwrap().undo_snapshot(),
            before
        );
        assert_eq!(app.undo.undo_label(), None);
        assert_eq!(app.view_cache.scroll_x_of(id), 33);
        assert!(!app.record_fit(id, fit, |_| true).is_empty());
        let after = app.config.desktop.space(id).unwrap().undo_snapshot();
        assert_eq!(after.rect().width, work.width);
        assert_eq!(after.view().fitted_name_width, Some(500));
        assert_eq!(app.view_cache.scroll_x_of(id), 0);
        assert_eq!(app.view_cache.scroll_of(id), 80);
        assert_eq!(app.undo.undo_label(), Some(FIT_LABEL));
        app.apply_undo();
        assert_eq!(
            app.config.desktop.space(id).unwrap().undo_snapshot(),
            before
        );
        app.apply_redo();
        assert_eq!(app.config.desktop.space(id).unwrap().undo_snapshot(), after);
    }

    #[test]
    fn an_empty_lens_fits_its_headers_and_cancel_keeps_only_the_widths() {
        let (mut app, id) = lens();
        app.settings_ui
            .set_windowless(Some(Session::new(&app.config)));
        let mut view = app.config.desktop.space(id).unwrap().view().clone();
        view.status_bar = true;
        apply(&mut app.config.desktop, Command::SetSpaceView { id, view });
        let space = app.config.desktop.space(id).unwrap();
        let fit = LensFit::new(&app, space, widths);
        app.record_fit(id, fit.command(), |_| true);
        let space = app.config.desktop.space(id).unwrap();
        let saved = &app.settings_ui.session().unwrap().saved_spaces[0].view;
        assert!(!saved.status_bar);
        assert!(saved.fitted_name_width.is_some());
        assert_eq!(saved.fitted_name_width, space.view().fitted_name_width);
        assert_eq!(saved.columns, space.view().columns);
        assert!(space.rect().width < 350);
        assert_eq!(space.rect().height, 250);
    }
}
