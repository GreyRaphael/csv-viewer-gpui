#![windows_subsystem = "windows"]

mod csv_data;
mod table;

use std::path::PathBuf;

use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, Theme, ThemeMode,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    h_flex,
    table::{DataTable, TableState},
    v_flex,
};
use gpui_kit::*;

use crate::csv_data::CsvData;
use crate::table::CsvTableDelegate;

struct CsvViewer {
    table: Entity<TableState<CsvTableDelegate>>,
    file_name: Option<SharedString>,
    row_count: usize,
    col_count: usize,
    striped: bool,
    resizable: bool,
    loading: bool,
    error: Option<SharedString>,
}

impl CsvViewer {
    fn new(initial_path: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let table = cx.new(|cx| {
            TableState::new(CsvTableDelegate::default(), window, cx)
                .col_movable(false)
                .col_resizable(true)
                .sortable(true)
        });

        let mut viewer = Self {
            table,
            file_name: None,
            row_count: 0,
            col_count: 0,
            striped: true,
            resizable: true,
            loading: false,
            error: None,
        };

        if let Some(path) = initial_path {
            viewer.load_path(path, cx);
        }

        viewer
    }

    fn open_file(&mut self, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }

        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open CSV".into()),
        });

        cx.spawn(async move |this, cx| match receiver.await {
            Ok(Ok(Some(paths))) => {
                if let Some(path) = paths.into_iter().next() {
                    let _ = this.update(cx, |view, cx| view.load_path(path, cx));
                }
            }
            Ok(Err(err)) => {
                let _ = this.update(cx, |view, cx| {
                    view.error = Some(format!("Failed to open file dialog: {err}").into());
                    cx.notify();
                });
            }
            Ok(Ok(None)) | Err(_) => {}
        })
        .detach();
    }

    fn load_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.loading = true;
        self.error = None;
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { CsvData::from_path(&path) });

        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |view, cx| {
                view.loading = false;
                match result {
                    Ok(data) => view.apply_data(data, cx),
                    Err(err) => {
                        view.error = Some(err.into());
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    fn apply_data(&mut self, data: CsvData, cx: &mut Context<Self>) {
        self.file_name = Some(data.file_name.clone().into());
        self.row_count = data.rows.len();
        self.col_count = data.headers.len();
        self.error = None;

        let has_rows = self.row_count > 0;
        self.table.update(cx, |table, cx| {
            table.delegate_mut().load(data);
            table.clear_selection(cx);
            table.refresh(cx);
            if has_rows {
                table.scroll_to_row(0, cx);
            }
            cx.notify();
        });

        cx.notify();
    }

    fn render_file_status(&self, cx: &Context<Self>) -> AnyElement {
        if let Some(err) = &self.error {
            return div()
                .min_w_0()
                .truncate()
                .text_sm()
                .text_color(cx.theme().danger)
                .child(err.clone())
                .into_any_element();
        }

        if let Some(name) = &self.file_name {
            return h_flex()
                .min_w_0()
                .gap_1p5()
                .items_center()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(Icon::new(IconName::FileText).small())
                .child(div().min_w_0().truncate().child(name.clone()))
                .into_any_element();
        }

        div()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child("No file loaded")
            .into_any_element()
    }

    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let is_dark = cx.theme().mode.is_dark();

        h_flex()
            .w_full()
            .px_3()
            .py_2()
            .gap_3()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .min_w_0()
                    .child(
                        Button::new("open-csv")
                            .primary()
                            .small()
                            .icon(IconName::FolderOpen)
                            .label("Open CSV")
                            .loading(self.loading)
                            .on_click(cx.listener(|this, _, _, cx| this.open_file(cx))),
                    )
                    .child(self.render_file_status(cx)),
            )
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .flex_shrink_0()
                    .child(
                        Checkbox::new("striped")
                            .small()
                            .label("Striped")
                            .checked(self.striped)
                            .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                this.striped = *checked;
                                cx.notify();
                            })),
                    )
                    .child(
                        Checkbox::new("resizable")
                            .small()
                            .label("Resizable")
                            .checked(self.resizable)
                            .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                this.resizable = *checked;
                                this.table.update(cx, |table, cx| {
                                    table.col_resizable = *checked;
                                    cx.notify();
                                });
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("toggle-theme")
                            .ghost()
                            .small()
                            .icon(if is_dark {
                                IconName::Sun
                            } else {
                                IconName::Moon
                            })
                            .on_click(cx.listener(|_, _, window, cx| {
                                let next = if cx.theme().mode.is_dark() {
                                    ThemeMode::Light
                                } else {
                                    ThemeMode::Dark
                                };
                                Theme::change(next, Some(window), cx);
                                cx.notify();
                            })),
                    ),
            )
    }

    fn render_content(&self, cx: &Context<Self>) -> AnyElement {
        if self.col_count == 0 {
            return v_flex()
                .flex_1()
                .min_h_0()
                .w_full()
                .items_center()
                .justify_center()
                .gap_2()
                .child(
                    Icon::new(IconName::Inbox)
                        .size_12()
                        .text_color(cx.theme().muted_foreground),
                )
                .child(div().text_lg().child("No CSV loaded"))
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child("Click \"Open CSV\" to get started"),
                )
                .into_any_element();
        }

        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(
                DataTable::new(&self.table)
                    .stripe(self.striped)
                    .bordered(true)
                    .small(),
            )
            .into_any_element()
    }

    fn render_statusbar(&self, cx: &Context<Self>) -> impl IntoElement {
        h_flex()
            .w_full()
            .px_3()
            .py_1p5()
            .items_center()
            .justify_between()
            .border_t_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().secondary)
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(format!(
                "Rows: {} | Columns: {}",
                self.row_count, self.col_count
            ))
            .child(if self.loading {
                "Loading..."
            } else {
                "Click column headers to sort · Drag borders to resize"
            })
    }
}

impl Render for CsvViewer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.render_toolbar(cx))
            .child(self.render_content(cx))
            .child(self.render_statusbar(cx))
    }
}

fn main() {
    let initial_path = std::env::args_os().nth(1).map(PathBuf::from);

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();

            let bounds = Bounds::centered(None, size(px(1080.), px(700.)), cx);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("CSV Viewer (GPUI)".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                cx,
                move |window, cx| cx.new(|cx| CsvViewer::new(initial_path, window, cx)),
            )
            .detach_and_log_err(cx);

            cx.activate(true);
        });
}
