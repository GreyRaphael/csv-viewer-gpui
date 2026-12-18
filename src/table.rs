use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, h_flex,
    table::{Column, ColumnSort, TableDelegate, TableState},
};
use gpui_kit::*;

use crate::csv_data::{CsvData, compare_cells};

/// Virtualized table delegate backed by parsed CSV/TSV rows and index-based sorting.
#[derive(Default)]
pub struct CsvTableDelegate {
    headers: Vec<SharedString>,
    col_widths: Vec<f32>,
    rows: Vec<Vec<SharedString>>,
    row_order: Vec<usize>,
}

impl CsvTableDelegate {
    /// Replace table contents with newly parsed CSV/TSV data.
    pub fn load(&mut self, data: CsvData) {
        self.headers = data.headers.into_iter().map(Into::into).collect();
        self.col_widths = data.col_widths;
        self.rows = data
            .rows
            .into_iter()
            .map(|row| row.into_iter().map(Into::into).collect())
            .collect();
        self.row_order = (0..self.rows.len()).collect();
    }

    fn raw_cell(&self, real_row_ix: usize, col_ix: usize) -> &str {
        self.rows
            .get(real_row_ix)
            .and_then(|row| row.get(col_ix))
            .map(SharedString::as_str)
            .unwrap_or("")
    }

    fn cell(&self, row_ix: usize, col_ix: usize) -> SharedString {
        self.row_order
            .get(row_ix)
            .and_then(|&real_ix| self.rows.get(real_ix))
            .and_then(|row| row.get(col_ix))
            .cloned()
            .unwrap_or_default()
    }
}

impl TableDelegate for CsvTableDelegate {
    fn columns_count(&self, _: &App) -> usize {
        self.headers.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.row_order.len()
    }

    fn column(&self, col_ix: usize, _: &App) -> Column {
        let name = self.headers.get(col_ix).cloned().unwrap_or_default();
        let width = self.col_widths.get(col_ix).copied().unwrap_or(120.0);
        Column::new(format!("col-{col_ix}"), name)
            .width(px(width))
            .min_width(px(60.0))
            .sortable()
    }

    fn perform_sort(
        &mut self,
        col_ix: usize,
        sort: ColumnSort,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) {
        match sort {
            ColumnSort::Default => {
                self.row_order = (0..self.rows.len()).collect();
            }
            ColumnSort::Ascending => {
                self.row_order.sort_by(|&a, &b| {
                    compare_cells(self.raw_cell(a, col_ix), self.raw_cell(b, col_ix))
                });
            }
            ColumnSort::Descending => {
                self.row_order.sort_by(|&a, &b| {
                    compare_cells(self.raw_cell(b, col_ix), self.raw_cell(a, col_ix))
                });
            }
        }
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        div().w_full().truncate().child(self.cell(row_ix, col_ix))
    }

    fn cell_label(&self, row_ix: usize, col_ix: usize, _: &App) -> Option<SharedString> {
        Some(self.cell(row_ix, col_ix))
    }

    fn cell_text(&self, row_ix: usize, col_ix: usize, _: &App) -> String {
        self.cell(row_ix, col_ix).to_string()
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        h_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap_2()
            .text_color(cx.theme().muted_foreground)
            .child(Icon::new(IconName::Inbox))
            .child("No data rows")
    }
}
