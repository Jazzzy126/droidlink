use super::format::{fmt_bytes, parent_remote_dir};
use super::*;
use crate::theme;
use crate::tools::{self, RemoteFileEntry};
use crate::ui::{
    FONT_CAPTION, FONT_ROW_TITLE, ICON_TEXT_GAP, RADIUS_MD, RADIUS_XL, SPACE_LG, SPACE_MD,
    SPACE_SM, SPACE_XL, SPACE_XS, WakeBtnStyle, chip_btn, is_activate_key, keyed_focus, ms_icon,
    wake_btn, wake_btn_loading, wake_btn_xs, wake_input_sm, zpx,
};
use gpui_kit::{
    AnyElement, FontWeight, InteractiveElement as _, KeyDownEvent, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _,
    component::{ActiveTheme as _, Sizable as _, h_flex, input::Input, spinner::Spinner, v_flex},
};
use std::cmp::Ordering;

pub(super) fn filter_and_sort_files(
    entries: &[RemoteFileEntry],
    query: &str,
    col: FileSortCol,
    asc: bool,
) -> Vec<RemoteFileEntry> {
    let q = query.trim().to_lowercase();
    let mut out: Vec<RemoteFileEntry> = entries
        .iter()
        .filter(|e| q.is_empty() || e.name.to_lowercase().contains(&q))
        .cloned()
        .collect();

    out.sort_by(|a, b| {
        // Directories always appear before files regardless of sort direction.
        match (a.is_dir, b.is_dir) {
            (true, false) => return Ordering::Less,
            (false, true) => return Ordering::Greater,
            _ => {}
        }
        let ord = match col {
            FileSortCol::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            FileSortCol::Size => a.size.unwrap_or(0).cmp(&b.size.unwrap_or(0)),
            FileSortCol::Modified => a.modified.cmp(&b.modified),
        };
        if asc { ord } else { ord.reverse() }
    });
    out
}

pub(super) fn path_breadcrumbs(dir: &str) -> Vec<(String, String)> {
    let trimmed = dir.trim().trim_end_matches('/');
    if trimmed.is_empty() || trimmed == "/" {
        return vec![("/".to_string(), "/".to_string())];
    }
    let mut result = vec![("/".to_string(), "/".to_string())];
    let mut acc = String::new();
    for seg in trimmed.split('/').filter(|s| !s.is_empty()) {
        acc.push('/');
        acc.push_str(seg);
        result.push((seg.to_string(), acc.clone()));
    }
    result
}

impl QuickLinkApp {
    pub(super) fn render_files_segment(
        &mut self,
        dev: &AdbDevice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let sort_focus = [
            keyed_focus("file-sort-focus:file-sort-name", true, window, cx),
            keyed_focus("file-sort-focus:file-sort-size", true, window, cx),
            keyed_focus("file-sort-focus:file-sort-mod", true, window, cx),
        ];
        let theme = cx.theme();
        let wb = theme::workbench(theme.mode.is_dark());
        let ring = theme.ring;
        let serial = dev.serial.clone();
        let is_ready = dev.state == "device";

        let toolbar = h_flex()
            .w_full()
            .gap(SPACE_SM)
            .items_center()
            .child(wake_btn(
                "files-up",
                Some("chevron_left"),
                "上级",
                WakeBtnStyle::Subtle,
                !is_ready,
                cx.listener({
                    let s = serial.clone();
                    move |this, _, _, cx| {
                        let parent = parent_remote_dir(&this.remote_dir);
                        this.load_remote_files(&s, &parent);
                        cx.notify();
                    }
                }),
                theme,
            ))
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .h(zpx(32.))
                    .px(SPACE_MD)
                    .gap(SPACE_SM)
                    .rounded(RADIUS_MD)
                    .bg(wb.surface_lowest)
                    .border_1()
                    .border_color(wb.outline_variant)
                    .items_center()
                    .on_key_down(cx.listener({
                        let s = serial.clone();
                        move |this, ev: &KeyDownEvent, _, cx| {
                            if is_ready && ev.keystroke.key.as_str() == "enter" {
                                let dir = this.remote_dir_input.read(cx).value().to_string();
                                this.load_remote_files(&s, &dir);
                                cx.notify();
                            }
                        }
                    }))
                    .child(ms_icon("folder_open", 16.).text_color(wb.primary))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_family(theme::mono_font())
                            .child(Input::new(&self.remote_dir_input).appearance(false)),
                    ),
            )
            .child(wake_btn(
                "files-go",
                None,
                "前往",
                WakeBtnStyle::Subtle,
                !is_ready,
                cx.listener({
                    let s = serial.clone();
                    move |this, _, _, cx| {
                        let dir = this.remote_dir_input.read(cx).value().to_string();
                        this.load_remote_files(&s, &dir);
                        cx.notify();
                    }
                }),
                theme,
            ))
            .child(wake_btn_loading(
                "files-push",
                Some("upload"),
                if self.file_transferring && self.file_transferring_path.is_none() {
                    "上传中"
                } else {
                    "上传文件"
                },
                WakeBtnStyle::Primary,
                self.file_transferring && self.file_transferring_path.is_none(),
                !is_ready || self.file_transferring,
                cx.listener({
                    let s = serial.clone();
                    move |this, _, _, _| {
                        let tx = this.event_tx.clone();
                        let rt = this.rt.clone();
                        let dest = format!("{}/", this.remote_dir.trim_end_matches('/'));
                        let serial_c = s.clone();
                        std::thread::spawn(move || {
                            if let Some(local) = rfd::FileDialog::new().pick_file() {
                                let _ = tx.send(AppEvent::FileTransferStarted);
                                let local_str = local.to_string_lossy().to_string();
                                rt.spawn(async move {
                                    let res = tools::push_file(serial_c, local_str, dest).await;
                                    let _ = tx.send(AppEvent::FileTransferResult {
                                        result: res,
                                        refresh_dir: true,
                                    });
                                });
                            }
                        });
                    }
                }),
                theme,
            ));

        let crumbs = path_breadcrumbs(&self.remote_dir);
        let quick_dirs = [
            ("/sdcard", "/sdcard"),
            ("Download", "/sdcard/Download"),
            ("DCIM", "/sdcard/DCIM"),
            ("Pictures", "/sdcard/Pictures"),
        ];

        let mut crumb_els = Vec::with_capacity(crumbs.len() * 2);
        for (idx, (label, target)) in crumbs.into_iter().enumerate() {
            if idx > 0 {
                crumb_els.push(
                    div()
                        .text_size(FONT_CAPTION)
                        .text_color(wb.outline)
                        .child("/")
                        .into_any_element(),
                );
            }
            let s = serial.clone();
            let t_key = target.clone();
            crumb_els.push(
                wake_btn_xs(
                    ("file-crumb", idx),
                    None,
                    label,
                    WakeBtnStyle::Ghost,
                    22.,
                    false,
                    !is_ready,
                    cx.listener(move |this, _, _, cx| {
                        this.load_remote_files(&s, &target);
                        cx.notify();
                    }),
                    theme,
                ),
            );
            let _ = t_key;
        }

        let nav_bar = h_flex()
            .w_full()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(SPACE_SM)
            .child(h_flex().items_center().gap(zpx(2.)).flex_wrap().children(crumb_els))
            .child(
                h_flex()
                    .items_center()
                    .gap(SPACE_XS)
                    .children(quick_dirs.into_iter().enumerate().map(|(i, (label, path))| {
                        let active = self.remote_dir.trim_end_matches('/') == path;
                        let s = serial.clone();
                        chip_btn(
                            ("file-quick-dir", i),
                            label,
                            active,
                            cx.listener(move |this, _, _, cx| {
                                if is_ready {
                                    this.load_remote_files(&s, path);
                                    cx.notify();
                                }
                            }),
                            theme,
                        )
                    }))
                    .child(div().w(zpx(180.)).child(wake_input_sm(&self.file_search_input))),
            );

        let table: AnyElement = if !is_ready {
            h_flex()
                .gap(SPACE_SM)
                .items_center()
                .p(SPACE_LG)
                .rounded(RADIUS_XL)
                .bg(wb.surface_low)
                .border_1()
                .border_color(wb.warning)
                .text_size(FONT_CAPTION)
                .text_color(wb.on_surface)
                .child(ms_icon("warning", 18.).text_color(wb.warning))
                .child("设备未就绪，请先在手机上允许 USB 调试")
                .into_any_element()
        } else if self.files_loading {
            h_flex()
                .gap(SPACE_SM)
                .items_center()
                .p(SPACE_LG)
                .rounded(RADIUS_XL)
                .bg(wb.surface_low)
                .border_1()
                .border_color(wb.outline_variant)
                .text_size(FONT_CAPTION)
                .text_color(wb.on_surface_variant)
                .child(Spinner::new().with_size(zpx(15.)))
                .child("正在加载目录")
                .into_any_element()
        } else if let Some(err) = &self.files_error {
            div()
                .p(SPACE_LG)
                .rounded(RADIUS_XL)
                .bg(wb.error_container)
                .border_1()
                .border_color(wb.error)
                .text_size(FONT_CAPTION)
                .text_color(wb.on_error_container)
                .child(err.clone())
                .into_any_element()
        } else {
            let query = self.file_search_input.read(cx).value().to_string();
            let entries =
                filter_and_sort_files(&self.remote_files, &query, self.file_sort_col, self.file_sort_asc);

            if entries.is_empty() {
                div()
                    .p(SPACE_XL)
                    .rounded(RADIUS_XL)
                    .bg(wb.surface_low)
                    .border_1()
                    .border_color(wb.outline_variant)
                    .text_size(FONT_CAPTION)
                    .text_color(wb.on_surface_variant)
                    .child(if query.trim().is_empty() {
                        "目录为空"
                    } else {
                        "当前目录下没有匹配的文件"
                    })
                    .into_any_element()
            } else {
                let sort_col = self.file_sort_col;
                let sort_asc = self.file_sort_asc;
                let sort_icon = |col: FileSortCol| {
                    if sort_col == col {
                        Some(if sort_asc {
                            "arrow_upward"
                        } else {
                            "arrow_downward"
                        })
                    } else {
                        None
                    }
                };

                let sort_header_btn = |id: &'static str, label: &'static str, col: FileSortCol, right: bool, focus_idx: usize| {
                    let (fh, focused) = sort_focus[focus_idx].clone();
                    h_flex()
                        .id(id)
                        .track_focus(&fh)
                        .gap(zpx(2.))
                        .items_center()
                        .when(right, |el| el.justify_end())
                        .rounded(RADIUS_MD)
                        .when(focused, |el| el.shadow(crate::ui::focus_ring_shadow(ring)))
                        .hover(move |s| s.text_color(wb.on_surface))
                        .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, _, cx| {
                            if is_activate_key(ev) {
                                cx.stop_propagation();
                                if this.file_sort_col == col {
                                    this.file_sort_asc = !this.file_sort_asc;
                                } else {
                                    this.file_sort_col = col;
                                    this.file_sort_asc = true;
                                }
                                cx.notify();
                            }
                        }))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if this.file_sort_col == col {
                                this.file_sort_asc = !this.file_sort_asc;
                            } else {
                                this.file_sort_col = col;
                                this.file_sort_asc = true;
                            }
                            cx.notify();
                        }))
                        .child(label)
                        .children(sort_icon(col).map(|ic| ms_icon(ic, 13.).text_color(wb.primary)))
                };

                let header_row = h_flex()
                    .w_full()
                    .px(SPACE_LG)
                    .py(SPACE_SM)
                    .bg(wb.surface_container)
                    .border_b_1()
                    .border_color(wb.outline_variant)
                    .gap(SPACE_SM)
                    .text_size(FONT_CAPTION)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(wb.on_surface_variant)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(sort_header_btn("file-sort-name", "名称", FileSortCol::Name, false, 0)),
                    )
                    .child(div().w(zpx(96.)).flex_shrink_0().child("权限"))
                    .child(
                        div()
                            .w(zpx(84.))
                            .flex_shrink_0()
                            .child(sort_header_btn("file-sort-size", "大小", FileSortCol::Size, true, 1)),
                    )
                    .child(
                        div()
                            .w(zpx(136.))
                            .flex_shrink_0()
                            .child(sort_header_btn("file-sort-mod", "修改时间", FileSortCol::Modified, false, 2)),
                    )
                    .child(div().w(zpx(88.)).flex_shrink_0());

                let mut row_els = Vec::with_capacity(entries.len());
                for (i, e) in entries.into_iter().enumerate() {
                    let s_item = serial.clone();
                    let path = e.path.clone();
                    let name = e.name.clone();
                    let is_apk = !e.is_dir && e.name.to_lowercase().ends_with(".apk");
                    let icon = if e.is_dir {
                        "folder"
                    } else if is_apk {
                        "android"
                    } else {
                        "description"
                    };
                    let icon_color = if e.is_dir {
                        wb.secondary
                    } else if is_apk {
                        wb.primary
                    } else {
                        wb.on_surface_variant
                    };
                    let is_pulling_this =
                        self.file_transferring_path.as_deref() == Some(path.as_str());

                    row_els.push(
                        h_flex()
                            .id(("file-row", i))
                            .w_full()
                            .px(SPACE_LG)
                            .py(SPACE_MD)
                            .when(i > 0, |el| {
                                el.border_t_1().border_color(wb.outline_variant)
                            })
                            .items_center()
                            .gap(SPACE_SM)
                            .hover(move |s| s.bg(wb.surface_container))
                            .child(
                                h_flex()
                                    .id(("file-item-click", i))
                                    .flex_1()
                                    .min_w_0()
                                    .items_center()
                                    .gap(ICON_TEXT_GAP)
                                    .when(e.is_dir, |el| {
                                        let p = path.clone();
                                        let s = s_item.clone();
                                        el.on_click(cx.listener(move |this, _, _, cx| {
                                            this.load_remote_files(&s, &p);
                                            cx.notify();
                                        }))
                                    })
                                    .child(ms_icon(icon, 18.).text_color(icon_color))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .font_family(theme::mono_font())
                                            .text_size(FONT_ROW_TITLE)
                                            .text_color(wb.on_surface)
                                            .child(e.name),
                                    ),
                            )
                            .child(
                                div()
                                    .w(zpx(96.))
                                    .flex_shrink_0()
                                    .truncate()
                                    .font_family(theme::mono_font())
                                    .text_size(FONT_CAPTION)
                                    .text_color(wb.on_surface_variant)
                                    .child(e.permissions),
                            )
                            .child(
                                div()
                                    .w(zpx(84.))
                                    .flex_shrink_0()
                                    .flex()
                                    .justify_end()
                                    .font_family(theme::mono_font())
                                    .text_size(FONT_CAPTION)
                                    .text_color(wb.on_surface_variant)
                                    .child(if e.is_dir {
                                        "-".to_string()
                                    } else {
                                        e.size.map(fmt_bytes).unwrap_or_else(|| "-".into())
                                    }),
                            )
                            .child(
                                div()
                                    .w(zpx(136.))
                                    .flex_shrink_0()
                                    .truncate()
                                    .font_family(theme::mono_font())
                                    .text_size(FONT_CAPTION)
                                    .text_color(wb.on_surface_variant)
                                    .child(e.modified),
                            )
                            .child(
                                div()
                                    .w(zpx(88.))
                                    .flex_shrink_0()
                                    .flex()
                                    .justify_end()
                                    .child(if e.is_dir {
                                        let p = path;
                                        let s = s_item;
                                        wake_btn_xs(
                                            ("file-open", i),
                                            None,
                                            "打开",
                                            WakeBtnStyle::Ghost,
                                            24.,
                                            false,
                                            false,
                                            cx.listener(move |this, _, _, cx| {
                                                this.load_remote_files(&s, &p);
                                                cx.notify();
                                            }),
                                            theme,
                                        )
                                    } else {
                                        let s_pull = s_item;
                                        let rp = path;
                                        let fname = name;
                                        let label = if is_pulling_this {
                                            "拉取中…"
                                        } else {
                                            "拉取…"
                                        };
                                        wake_btn_xs(
                                            ("file-pull", i),
                                            None,
                                            label,
                                            WakeBtnStyle::Ghost,
                                            24.,
                                            false,
                                            self.file_transferring,
                                            cx.listener(move |this, _, _, cx| {
                                                let tx = this.event_tx.clone();
                                                let rt = this.rt.clone();
                                                let serial_c = s_pull.clone();
                                                let remote_p = rp.clone();
                                                let fname_c = fname.clone();
                                                this.file_transferring_path = Some(rp.clone());
                                                std::thread::spawn(move || {
                                                    if let Some(save) = rfd::FileDialog::new()
                                                        .set_file_name(&fname_c)
                                                        .save_file()
                                                    {
                                                        let _ = tx.send(AppEvent::FileTransferStarted);
                                                        let lp = save.to_string_lossy().to_string();
                                                        rt.spawn(async move {
                                                            let res = tools::pull_file(
                                                                serial_c, remote_p, lp,
                                                            )
                                                            .await;
                                                            let _ = tx.send(
                                                                AppEvent::FileTransferResult {
                                                                    result: res,
                                                                    refresh_dir: false,
                                                                },
                                                            );
                                                        });
                                                    } else {
                                                        let _ = tx.send(
                                                            AppEvent::FileTransferResult {
                                                                result: Ok(
                                                                    crate::adb::CommandResult {
                                                                        success: true,
                                                                        message: String::new(),
                                                                    },
                                                                ),
                                                                refresh_dir: false,
                                                            },
                                                        );
                                                    }
                                                });
                                                cx.notify();
                                            }),
                                            theme,
                                        )
                                    }),
                            ),
                    );
                }

                v_flex()
                    .w_full()
                    .rounded(RADIUS_XL)
                    .bg(wb.surface_low)
                    .border_1()
                    .border_color(wb.outline_variant)
                    .child(header_row)
                    .children(row_els)
                    .into_any_element()
            }
        };

        v_flex()
            .w_full()
            .gap(SPACE_MD)
            .child(toolbar)
            .child(nav_bar)
            .child(table)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, is_dir: bool, size: Option<u64>, modified: &str) -> RemoteFileEntry {
        RemoteFileEntry {
            name: name.to_string(),
            path: format!("/sdcard/{name}"),
            is_dir,
            size,
            modified: modified.to_string(),
            permissions: String::new(),
        }
    }

    #[test]
    fn filter_and_sort_keeps_dirs_first() {
        let items = vec![
            entry("zebra.txt", false, Some(200), "2026-01-02"),
            entry("alpha.apk", false, Some(50), "2026-01-03"),
            entry("DCIM", true, None, "2026-01-01"),
            entry("Download", true, None, "2026-01-04"),
        ];

        let by_name = filter_and_sort_files(&items, "", FileSortCol::Name, true);
        let names: Vec<&str> = by_name.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["DCIM", "Download", "alpha.apk", "zebra.txt"]);

        let by_size_desc = filter_and_sort_files(&items, "", FileSortCol::Size, false);
        let names: Vec<&str> = by_size_desc.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["DCIM", "Download", "zebra.txt", "alpha.apk"]);

        let filtered = filter_and_sort_files(&items, "apk", FileSortCol::Name, true);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].name, "alpha.apk");
    }

    #[test]
    fn path_breadcrumbs_builds_cumulative_paths() {
        assert_eq!(
            path_breadcrumbs("/sdcard/Download/apk/"),
            vec![
                ("/".to_string(), "/".to_string()),
                ("sdcard".to_string(), "/sdcard".to_string()),
                ("Download".to_string(), "/sdcard/Download".to_string()),
                ("apk".to_string(), "/sdcard/Download/apk".to_string()),
            ]
        );
        assert_eq!(
            path_breadcrumbs("/"),
            vec![("/".to_string(), "/".to_string())]
        );
    }
}
