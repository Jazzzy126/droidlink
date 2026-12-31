use super::format::{fmt_bytes, parent_remote_dir};
use super::*;
use crate::theme::{self, ActiveAntTheme as _};
use crate::tools::{self, RemoteFileEntry};
use crate::ui::{
    AntButton, AntChip, AntEmpty, ButtonSize, ButtonVariant, ant_input, focus_ring_shadow,
    is_activate_key, keyed_focus, ms_icon, zpx,
};
use gpui_kit::{
    AnyElement, FontWeight, InteractiveElement as _, KeyDownEvent, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _,
    component::{Sizable as _, h_flex, input::Input, spinner::Spinner, v_flex},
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
        let ant = cx.ant_theme().clone();
        let map = ant.map;
        let alias = ant.alias;
        let ring = map.color_primary;
        let serial = dev.serial.clone();
        let is_ready = dev.state == "device";

        let toolbar = h_flex()
            .w_full()
            .gap(map.size_xs)
            .items_center()
            .child(
                AntButton::new("files-up", "上级")
                    .icon("chevron_left")
                    .disabled(!is_ready)
                    .on_click(cx.listener({
                        let s = serial.clone();
                        move |this, _, _, cx| {
                            let parent = parent_remote_dir(&this.remote_dir);
                            this.load_remote_files(&s, &parent);
                            cx.notify();
                        }
                    })),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .h(map.control_height)
                    .px(map.size_sm)
                    .gap(map.size_xs)
                    .rounded(map.border_radius)
                    .bg(map.color_bg_container)
                    .border_1()
                    .border_color(map.color_border)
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
                    .child(ms_icon("folder_open", 16.).text_color(map.color_primary))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_family(theme::mono_font())
                            .child(Input::new(&self.remote_dir_input).appearance(false)),
                    ),
            )
            .child(
                AntButton::new("files-go", "前往")
                    .disabled(!is_ready)
                    .on_click(cx.listener({
                        let s = serial.clone();
                        move |this, _, _, cx| {
                            let dir = this.remote_dir_input.read(cx).value().to_string();
                            this.load_remote_files(&s, &dir);
                            cx.notify();
                        }
                    })),
            )
            .child(
                AntButton::new(
                    "files-push",
                    if self.file_transferring && self.file_transferring_path.is_none() {
                        "上传中"
                    } else {
                        "上传文件"
                    },
                )
                .icon("upload")
                .primary()
                .loading(self.file_transferring && self.file_transferring_path.is_none())
                .disabled(!is_ready || self.file_transferring)
                .on_click(cx.listener({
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
                })),
            );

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
                        .text_size(map.font_size_sm)
                        .text_color(map.color_text_tertiary)
                        .child("/")
                        .into_any_element(),
                );
            }
            let s = serial.clone();
            crumb_els.push(
                AntButton::new(("file-crumb", idx), label)
                    .variant(ButtonVariant::Text)
                    .size(ButtonSize::Small)
                    .disabled(!is_ready)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.load_remote_files(&s, &target);
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }

        let nav_bar = h_flex()
            .w_full()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(map.size_xs)
            .child(h_flex().items_center().gap(zpx(2.)).flex_wrap().children(crumb_els))
            .child(
                h_flex()
                    .items_center()
                    .gap(map.size_xxs)
                    .children(quick_dirs.into_iter().enumerate().map(|(i, (label, path))| {
                        let active = self.remote_dir.trim_end_matches('/') == path;
                        let s = serial.clone();
                        AntChip::new(("file-quick-dir", i), label, active).on_click(cx.listener(
                            move |this, _, _, cx| {
                                if is_ready {
                                    this.load_remote_files(&s, path);
                                    cx.notify();
                                }
                            },
                        ))
                    }))
                    .child(div().w(zpx(180.)).child(ant_input(&self.file_search_input, cx))),
            );

        let table: AnyElement = if !is_ready {
            h_flex()
                .gap(map.size_xs)
                .items_center()
                .p(map.size)
                .rounded(map.border_radius_lg)
                .bg(map.color_warning_bg)
                .border_1()
                .border_color(map.color_warning_border)
                .text_size(map.font_size_sm)
                .text_color(map.color_text)
                .child(ms_icon("error_outline", 18.).text_color(map.color_warning))
                .child("设备未就绪，请先在手机上允许 USB 调试")
                .into_any_element()
        } else if self.files_loading {
            h_flex()
                .gap(map.size_xs)
                .items_center()
                .p(map.size)
                .rounded(map.border_radius_lg)
                .bg(map.color_bg_container)
                .border_1()
                .border_color(map.color_border_secondary)
                .text_size(map.font_size_sm)
                .text_color(map.color_text_secondary)
                .child(Spinner::new().with_size(zpx(15.)))
                .child("正在加载目录")
                .into_any_element()
        } else if let Some(err) = &self.files_error {
            div()
                .p(map.size)
                .rounded(map.border_radius_lg)
                .bg(map.color_error_bg)
                .border_1()
                .border_color(map.color_error_border)
                .text_size(map.font_size_sm)
                .text_color(map.color_error_text)
                .child(err.clone())
                .into_any_element()
        } else {
            let query = self.file_search_input.read(cx).value().to_string();
            let entries =
                filter_and_sort_files(&self.remote_files, &query, self.file_sort_col, self.file_sort_asc);

            if entries.is_empty() {
                let (icon, title, desc) = if query.trim().is_empty() {
                    (
                        "folder_open",
                        "目录为空",
                        "可点击上方「上传文件」向当前目录推送文件",
                    )
                } else {
                    (
                        "search",
                        "没有匹配的文件",
                        "请尝试更换或清空搜索关键词",
                    )
                };
                div()
                    .w_full()
                    .rounded(map.border_radius_lg)
                    .bg(map.color_bg_container)
                    .border_1()
                    .border_color(map.color_border_secondary)
                    .child(AntEmpty::new(icon, title).description(desc))
                    .into_any_element()
            } else {
                let sort_col = self.file_sort_col;
                let sort_asc = self.file_sort_asc;
                let sort_icon = |col: FileSortCol| {
                    if sort_col == col {
                        Some(if sort_asc { "↑" } else { "↓" })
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
                        .cursor_pointer()
                        .when(right, |el| el.justify_end())
                        .rounded(map.border_radius_sm)
                        .when(focused, |el| el.shadow(focus_ring_shadow(ring)))
                        .hover(move |s| s.text_color(map.color_text))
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
                        .children(sort_icon(col).map(|ic| {
                            div()
                                .text_size(map.font_size_sm)
                                .text_color(map.color_primary)
                                .child(ic)
                        }))
                };

                let header_row = h_flex()
                    .w_full()
                    .px(map.size)
                    .py(map.size_xs)
                    .bg(map.color_fill_quaternary)
                    .border_b_1()
                    .border_color(alias.color_split)
                    .gap(map.size_xs)
                    .text_size(map.font_size_sm)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(map.color_text_secondary)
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
                        map.color_warning
                    } else if is_apk {
                        map.color_primary
                    } else {
                        alias.color_icon
                    };
                    let is_pulling_this =
                        self.file_transferring_path.as_deref() == Some(path.as_str());

                    row_els.push(
                        h_flex()
                            .id(("file-row", i))
                            .w_full()
                            .px(map.size)
                            .py(map.size_sm)
                            .when(i > 0, |el| el.border_t_1().border_color(alias.color_split))
                            .items_center()
                            .gap(map.size_xs)
                            .hover(move |s| s.bg(map.color_fill_quaternary))
                            .child(
                                h_flex()
                                    .id(("file-item-click", i))
                                    .flex_1()
                                    .min_w_0()
                                    .items_center()
                                    .gap(zpx(6.))
                                    .when(e.is_dir, |el| {
                                        let p = path.clone();
                                        let s = s_item.clone();
                                        el.cursor_pointer().on_click(cx.listener(move |this, _, _, cx| {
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
                                            .text_size(map.font_size)
                                            .text_color(map.color_text)
                                            .child(e.name),
                                    ),
                            )
                            .child(
                                div()
                                    .w(zpx(96.))
                                    .flex_shrink_0()
                                    .truncate()
                                    .font_family(theme::mono_font())
                                    .text_size(map.font_size_sm)
                                    .text_color(map.color_text_secondary)
                                    .child(e.permissions),
                            )
                            .child(
                                div()
                                    .w(zpx(84.))
                                    .flex_shrink_0()
                                    .flex()
                                    .justify_end()
                                    .font_family(theme::mono_font())
                                    .text_size(map.font_size_sm)
                                    .text_color(map.color_text_secondary)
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
                                    .text_size(map.font_size_sm)
                                    .text_color(map.color_text_secondary)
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
                                        AntButton::new(("file-open", i), "打开")
                                            .variant(ButtonVariant::Text)
                                            .size(ButtonSize::Small)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.load_remote_files(&s, &p);
                                                cx.notify();
                                            }))
                                    } else {
                                        let s_pull = s_item;
                                        let rp = path;
                                        let fname = name;
                                        let label = if is_pulling_this {
                                            "拉取中…"
                                        } else {
                                            "拉取…"
                                        };
                                        AntButton::new(("file-pull", i), label)
                                            .variant(ButtonVariant::Text)
                                            .size(ButtonSize::Small)
                                            .disabled(self.file_transferring)
                                            .on_click(cx.listener(move |this, _, _, cx| {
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
                                            }))
                                    }),
                            ),
                    );
                }

                v_flex()
                    .w_full()
                    .rounded(map.border_radius_lg)
                    .bg(map.color_bg_container)
                    .border_1()
                    .border_color(map.color_border_secondary)
                    .child(header_row)
                    .children(row_els)
                    .into_any_element()
            }
        };

        v_flex()
            .w_full()
            .gap(map.size_sm)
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
