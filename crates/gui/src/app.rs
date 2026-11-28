use clear_core::cleaner::targer_cleaner::TargetCleaner;
use clear_core::config::Config;
use clear_core::scanner::rust_project::RustProject;
use clear_core::scanner::rust_project_scaner::RustProjectScanner;
use clear_core::scanner::target_finder::TargetFinder;
use clear_core::util::format_bytes;
use gpui_kit::component::label::Label;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, ElementId, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Window, div, px, rgb,
};
use std::time::{Duration, SystemTime};

const BG: u32 = 0x16_16_18;
const PANEL: u32 = 0x1e_1e_22;
const TEXT: u32 = 0xe8_e8_ed;
const MUTED: u32 = 0x8e_8e_98;
const ACCENT: u32 = 0x4c_8f_56;
const DANGER: u32 = 0xc7_5d_4e;
const CHECKED: u32 = 0x3f_b9_50;
const HEADER: u32 = 0xa0_a0_ac;

/// Column the project list can be sorted by
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Name,
    Size,
    Age,
}

impl SortKey {
    const LABELS: [(SortKey, &'static str); 3] = [
        (SortKey::Name, "Name"),
        (SortKey::Size, "Size"),
        (SortKey::Age, "Last used"),
    ];
}

pub struct CleanerGui {
    pub config: Config,
    pub projects: Vec<RustProject>,
    pub selected: Vec<bool>,
    pub stale: Vec<bool>,
    pub scanning: bool,
    pub cleaning: bool,
    pub dry_run: bool,
    pub sort_key: SortKey,
    pub sort_asc: bool,
    pub spin: usize,
    pub progress_text: SharedString,
    pub status_color: u32,
    pub status: SharedString,
    pub filter_stale_only: bool,
    pub confirm_delete: bool,
}

impl CleanerGui {
    pub fn new(config: Config) -> Self {
        Self {
            config,
            projects: Vec::new(),
            selected: Vec::new(),
            stale: Vec::new(),
            scanning: true,
            cleaning: false,
            dry_run: true,
            sort_key: SortKey::Size,
            sort_asc: false,
            spin: 0,
            progress_text: "".into(),
            status_color: MUTED,
            status: "Scanning…".into(),
            filter_stale_only: false,
            confirm_delete: false,
        }
    }

    pub fn set_projects(&mut self, projects: Vec<RustProject>, cx: &mut Context<Self>) {
        let threshold = self.config.stale_threshold;
        self.stale = projects
            .iter()
            .map(|p| {
                p.target_info
                    .as_ref()
                    .map(|t| TargetFinder::is_stale(t, threshold).unwrap_or(false))
                    .unwrap_or(false)
            })
            .collect();
        self.selected = vec![false; projects.len()];
        self.projects = projects;
        self.scanning = false;
        let total: u64 = self
            .projects
            .iter()
            .filter_map(|p| p.target_info.as_ref().map(|t| t.size_bytes))
            .sum();
        self.status = format!(
            "Found {} projects — {} on disk",
            self.projects.len(),
            format_bytes(total)
        )
        .into();
        cx.notify();
    }

    fn selected_size(&self) -> u64 {
        self.projects
            .iter()
            .enumerate()
            .filter(|(i, _)| self.selected.get(*i).copied().unwrap_or(false))
            .filter_map(|(_, p)| p.target_info.as_ref().map(|t| t.size_bytes))
            .sum()
    }

    fn selected_count(&self) -> usize {
        self.selected.iter().filter(|s| **s).count()
    }

    fn stale_count(&self) -> usize {
        self.stale.iter().filter(|s| **s).count()
    }

    /// Space reclaimable from unused (stale) targets
    fn stale_size(&self) -> u64 {
        self.projects
            .iter()
            .zip(&self.stale)
            .filter(|(_, stale)| **stale)
            .filter_map(|(p, _)| p.target_info.as_ref().map(|t| t.size_bytes))
            .sum()
    }

    fn select_stale(&mut self, cx: &mut Context<Self>) {
        self.confirm_delete = false;
        for (flag, stale) in self.selected.iter_mut().zip(self.stale.iter()) {
            *flag = *stale;
        }
        cx.notify();
    }

    /// One-click flow: select every unused target and clean in the current mode
    fn clean_unused(&mut self, cx: &mut Context<Self>) {
        self.select_stale(cx);
        self.clean(cx);
    }

    /// Re-runs the disk scan in the background
    pub fn rescan(&mut self, cx: &mut Context<Self>) {
        if self.scanning || self.cleaning {
            return;
        }
        self.confirm_delete = false;
        self.scanning = true;
        self.status = "Scanning…".into();
        self.projects.clear();
        self.selected.clear();
        self.stale.clear();
        cx.notify();

        let config = self.config.clone();
        cx.spawn(async move |this, cx| {
            let projects = cx
                .background_executor()
                .spawn(async move { scan(&config).unwrap_or_else(|_| Vec::new()) })
                .await;
            let _ = this.update(cx, |this, cx| this.set_projects(projects, cx));
        })
        .detach();
    }

    /// Project indices in the current sort order
    fn sorted_indices(&self) -> Vec<usize> {
        let mut indices: Vec<usize> = (0..self.projects.len()).collect();
        let key = self.sort_key;
        let asc = self.sort_asc;
        indices.sort_by(|&a, &b| {
            let ord = match key {
                SortKey::Name => self.projects[a].name.cmp(&self.projects[b].name),
                SortKey::Size => self.projects[a]
                    .target_info
                    .as_ref()
                    .map(|t| t.size_bytes)
                    .cmp(&self.projects[b].target_info.as_ref().map(|t| t.size_bytes)),
                SortKey::Age => self.projects[a]
                    .target_info
                    .as_ref()
                    .map(|t| t.last_accessed)
                    .cmp(
                        &self.projects[b]
                            .target_info
                            .as_ref()
                            .map(|t| t.last_accessed),
                    ),
            };
            if asc { ord } else { ord.reverse() }
        });
        indices
    }

    fn toggle_sort(&mut self, key: SortKey, cx: &mut Context<Self>) {
        if self.sort_key == key {
            self.sort_asc = !self.sort_asc;
        } else {
            self.sort_key = key;
            // Names read best A→Z; sizes and dates read best biggest/newest first
            self.sort_asc = key == SortKey::Name;
        }
        cx.notify();
    }

    fn toggle(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(flag) = self.selected.get_mut(index) {
            *flag = !*flag;
            cx.notify();
        }
    }

    fn select_all(&mut self, value: bool, cx: &mut Context<Self>) {
        self.selected.iter_mut().for_each(|flag| *flag = value);
        cx.notify();
    }

    fn clean(&mut self, cx: &mut Context<Self>) {
        if self.cleaning || self.scanning || self.selected_count() == 0 {
            return;
        }
        let picks: Vec<RustProject> = self
            .projects
            .iter()
            .enumerate()
            .filter(|(i, _)| self.selected.get(*i).copied().unwrap_or(false))
            .filter(|(_, p)| p.target_info.is_some())
            .map(|(_, p)| p.clone())
            .collect();
        if picks.is_empty() {
            return;
        }
        let dry_run = self.dry_run;
        self.cleaning = true;
        self.confirm_delete = false;
        self.spin = 0;
        self.progress_text = if dry_run {
            format!("Dry run 0/{}…", picks.len()).into()
        } else {
            format!("Deleting 0/{}…", picks.len()).into()
        };
        self.status = self.progress_text.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            // Spinner animation task, runs until cleaning finishes
            this.update(cx, |_, cx| {
                cx.spawn(async move |this, cx| {
                    const FRAMES: [char; 10] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
                    loop {
                        let done = this
                            .update(cx, |this, cx| {
                                if !this.cleaning {
                                    return true;
                                }
                                this.spin = (this.spin + 1) % FRAMES.len();
                                this.status =
                                    format!("{} {}", FRAMES[this.spin], this.progress_text).into();
                                cx.notify();
                                false
                            })
                            .unwrap_or(true);
                        if done {
                            break;
                        }
                        cx.background_executor()
                            .timer(Duration::from_millis(120))
                            .await;
                    }
                })
                .detach();
            })
            .ok();

            let mut freed_total = 0u64;
            let mut errors = 0usize;
            let total = picks.len();

            for (done, project) in picks.into_iter().enumerate() {
                let name = project.name.clone();
                let path = project.path.clone();
                let target_path = project.target_info.as_ref().map(|t| t.path.clone());
                let verb = if dry_run { "Dry run" } else { "Deleting" };
                let _ = this.update(cx, |this, cx| {
                    this.progress_text =
                        format!("{} {}/{}: {}", verb, done + 1, total, name).into();
                    this.status = this.progress_text.clone();
                    cx.notify();
                });

                let result = cx
                    .background_executor()
                    .spawn(async move { TargetCleaner::clean_single(&project, dry_run) })
                    .await;

                match result {
                    Ok(freed) => {
                        freed_total += freed;
                        if !dry_run {
                            // Trust but verify: only drop the row if the dir is really gone
                            let gone = target_path.as_ref().map(|t| !t.exists()).unwrap_or(true);
                            let _ = this.update(cx, |this, cx| {
                                if gone {
                                    this.projects.retain(|p| p.path != path);
                                }
                                this.selected = vec![false; this.projects.len()];
                                this.stale = this
                                    .projects
                                    .iter()
                                    .map(|p| {
                                        p.target_info
                                            .as_ref()
                                            .map(|t| {
                                                TargetFinder::is_stale(
                                                    t,
                                                    this.config.stale_threshold,
                                                )
                                                .unwrap_or(false)
                                            })
                                            .unwrap_or(false)
                                    })
                                    .collect();
                                cx.notify();
                            });
                            if !gone {
                                errors += 1;
                            }
                        }
                    }
                    Err(_) => errors += 1,
                }
            }

            this.update(cx, |this, cx| {
                this.cleaning = false;
                if !dry_run {
                    this.selected = vec![false; this.projects.len()];
                    this.stale = this
                        .projects
                        .iter()
                        .map(|p| {
                            p.target_info
                                .as_ref()
                                .map(|t| {
                                    TargetFinder::is_stale(t, this.config.stale_threshold)
                                        .unwrap_or(false)
                                })
                                .unwrap_or(false)
                        })
                        .collect();
                }
                // Completion feedback: green ✅ summary that fades back after a moment
                this.status = format!(
                    "✅ {} {} freed in {} projects ({} errors)",
                    if dry_run { "Would free" } else { "Freed" },
                    format_bytes(freed_total),
                    total,
                    errors
                )
                .into();
                this.status_color = if errors > 0 { DANGER } else { ACCENT };
                cx.notify();

                let _reset = cx.entity();
                cx.spawn(async move |reset, cx| {
                    cx.background_executor().timer(Duration::from_secs(3)).await;
                    let _ = reset.update(cx, |this, cx| {
                        if !this.cleaning {
                            this.status_color = MUTED;
                            cx.notify();
                        }
                    });
                })
                .detach();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for CleanerGui {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.selected_count();

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .child(self.render_header(cx))
            .child(self.render_summary(cx))
            .child(
                div()
                    .id("list")
                    .flex_1()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .p_4()
                    .gap_2()
                    .child(self.render_column_headers(cx))
                    .children(self.render_rows(cx)),
            )
            .child(self.render_footer(count))
    }
}

impl CleanerGui {
    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let scanning = self.scanning;
        let cleaning = self.cleaning;
        let dry_run = self.dry_run;

        div()
            .flex()
            .items_center()
            .gap_2()
            .p_4()
            .bg(rgb(PANEL))
            .border_b_1()
            .border_color(rgb(0x2a_2a_30))
            .child(
                div().flex_1().child(
                    Label::new("Rust Target Cleaner")
                        .text_size(px(20.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(TEXT)),
                ),
            )
            .child(
                Label::new(if self.dry_run { "DRY RUN" } else { "LIVE" })
                    .text_size(px(13.0))
                    .text_color(rgb(MUTED)),
            )
            .child(button(
                "toggle-dry",
                if dry_run {
                    "Switch to LIVE"
                } else {
                    "Switch to DRY"
                },
                MUTED,
                {
                    let this = cx.entity();
                    move |_, _, cx| {
                        this.update(cx, |this, cx| {
                            this.dry_run = !this.dry_run;
                            cx.notify();
                        });
                    }
                },
            ))
            .child(button("select-stale", "Select stale", MUTED, {
                let this = cx.entity();
                move |_, _, cx| {
                    this.update(cx, |this, cx| {
                        for (flag, stale) in this.selected.iter_mut().zip(this.stale.iter()) {
                            *flag = *stale;
                        }
                        cx.notify();
                    });
                }
            }))
            .child(button("select-all", "Select all", MUTED, {
                let this = cx.entity();
                move |_, _, cx| {
                    this.update(cx, |this, cx| this.select_all(true, cx));
                }
            }))
            .child(button("clear", "Clear", MUTED, {
                let this = cx.entity();
                move |_, _, cx| {
                    this.update(cx, |this, cx| this.select_all(false, cx));
                }
            }))
            .child({
                // Armed confirm renders as a filled red button so it can't be missed
                let armed = !cleaning && !scanning && !dry_run && self.confirm_delete;
                if armed {
                    filled_button("clean", "Confirm delete?", DANGER, {
                        let this = cx.entity();
                        move |_, _, cx| {
                            this.update(cx, |this, cx| {
                                this.confirm_delete = false;
                                this.clean(cx);
                            });
                        }
                    })
                    .into_any_element()
                } else {
                    button(
                        "clean",
                        if cleaning {
                            "Working…"
                        } else if scanning {
                            "Scanning…"
                        } else if dry_run {
                            "Dry run"
                        } else {
                            "Delete"
                        },
                        if cleaning || scanning {
                            MUTED
                        } else if dry_run {
                            ACCENT
                        } else {
                            DANGER
                        },
                        {
                            let this = cx.entity();
                            move |_, _, cx| {
                                this.update(cx, |this, cx| {
                                    if this.dry_run {
                                        this.clean(cx);
                                    } else if !this.cleaning
                                        && !this.scanning
                                        && !this.confirm_delete
                                    {
                                        // First click in LIVE mode: arm confirmation.
                                        // It stays armed until clicked again or state changes.
                                        this.confirm_delete = true;
                                        cx.notify();
                                    }
                                });
                            }
                        },
                    )
                    .into_any_element()
                }
            })
    }

    /// Summary strip: how much is reclaimable from unused targets + one-click action
    fn render_summary(&mut self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let unused_count = self.stale_count();
        let unused_size = self.stale_size();
        let days = self.config.last_access_days;
        let scanning = self.scanning || self.cleaning;
        let filter_on = self.filter_stale_only;

        div()
            .flex()
            .items_center()
            .gap_3()
            .px_4()
            .py_2()
            .bg(rgb(PANEL))
            .border_b_1()
            .border_color(rgb(0x2a_2a_30))
            .child(
                Label::new("Unused targets")
                    .text_size(px(13.0))
                    .text_color(rgb(MUTED)),
            )
            .child(
                Label::new(SharedString::from(format!(
                    "{} · {} reclaimable",
                    unused_count,
                    format_bytes(unused_size)
                )))
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(if unused_count > 0 { ACCENT } else { MUTED })),
            )
            .child(
                Label::new(SharedString::from(format!("(no build for {} days)", days)))
                    .text_size(px(12.0))
                    .text_color(rgb(HEADER)),
            )
            .child(div().flex_1())
            .child(button(
                "filter-stale",
                if filter_on {
                    "✓ Unused only"
                } else {
                    "Unused only"
                },
                if filter_on { ACCENT } else { MUTED },
                {
                    let this = cx.entity();
                    move |_, _, cx| {
                        this.update(cx, |this, cx| {
                            this.filter_stale_only = !this.filter_stale_only;
                            cx.notify();
                        });
                    }
                },
            ))
            .child(button("rescan", "Rescan", MUTED, {
                let this = cx.entity();
                move |_, _, cx| {
                    this.update(cx, |this, cx| this.rescan(cx));
                }
            }))
            .child({
                let disabled = scanning || unused_count == 0;
                div()
                    .id("clean-unused")
                    .px_4()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgb(if disabled { 0x2a_2a_30 } else { ACCENT }))
                    .child(
                        Label::new(SharedString::from(format!(
                            "Clean unused ({})",
                            format_bytes(unused_size)
                        )))
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(if disabled {
                            MUTED
                        } else {
                            0x10_2a_14
                        })),
                    )
                    .when(!disabled, |el| {
                        el.hover(|s| s.bg(rgb(0x5f_a8_68))).on_click({
                            let this = cx.entity();
                            move |_: &ClickEvent, _, cx| {
                                this.update(cx, |this, cx| this.clean_unused(cx));
                            }
                        })
                    })
            })
    }

    /// Clickable column header row that drives sorting
    fn render_column_headers(&mut self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let active_key = self.sort_key;
        let asc = self.sort_asc;

        let mut row = div()
            .flex()
            .items_center()
            .gap_3()
            .px_3()
            .pb_1()
            .border_b_1()
            .border_color(rgb(0x2a_2a_30));

        // Spacer aligning with the checkbox column
        row = row.child(div().w_4());

        for (key, label) in SortKey::LABELS {
            let active = key == active_key;
            let arrow = if active {
                if asc { " ↑" } else { " ↓" }
            } else {
                ""
            };
            let color = if active { ACCENT } else { HEADER };
            let this = cx.entity();
            row = row.child(
                div()
                    .id(ElementId::NamedInteger("col".into(), key as u64))
                    .cursor_pointer()
                    .hover(|s| s.text_color(rgb(TEXT)))
                    .on_click(move |_: &ClickEvent, _, cx| {
                        this.update(cx, |this, cx| this.toggle_sort(key, cx));
                    })
                    .child(
                        Label::new(format!("{}{}", label, arrow))
                            .text_size(px(12.0))
                            .font_weight(if active {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(rgb(color)),
                    ),
            );
        }

        row
    }

    fn render_rows(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut rows = Vec::new();
        if self.scanning {
            rows.push(
                div()
                    .p_4()
                    .child(
                        Label::new("Scanning for Rust projects…")
                            .text_size(px(13.0))
                            .text_color(rgb(MUTED)),
                    )
                    .into_any_element(),
            );
            return rows;
        }
        if self.projects.is_empty() {
            rows.push(
                div()
                    .p_4()
                    .child(
                        Label::new("No projects with a target/ directory were found.")
                            .text_size(px(13.0))
                            .text_color(rgb(MUTED)),
                    )
                    .into_any_element(),
            );
            return rows;
        }

        let any_visible = self
            .sorted_indices()
            .iter()
            .any(|&i| !self.filter_stale_only || self.stale.get(i).copied().unwrap_or(false));
        if !any_visible {
            rows.push(
                div()
                    .p_4()
                    .child(
                        Label::new("No unused targets — everything was built recently. 🎉")
                            .text_size(px(13.0))
                            .text_color(rgb(MUTED)),
                    )
                    .into_any_element(),
            );
            return rows;
        }

        for i in self.sorted_indices() {
            let stale = self.stale.get(i).copied().unwrap_or(false);
            if self.filter_stale_only && !stale {
                continue;
            }
            let project = &self.projects[i];
            let checked = self.selected.get(i).copied().unwrap_or(false);
            let size = project
                .target_info
                .as_ref()
                .map(|t| format_bytes(t.size_bytes))
                .unwrap_or_else(|| "-".into());
            let age = project
                .target_info
                .as_ref()
                .map(|t| age_string(t.last_accessed))
                .unwrap_or_else(|| "-".into());
            let path = project.path.display().to_string();
            let this = cx.entity();

            rows.push(
                div()
                    .id(ElementId::NamedInteger("row".into(), i as u64))
                    .flex()
                    .items_center()
                    .gap_3()
                    .p_3()
                    .rounded_md()
                    .bg(rgb(if checked { PANEL } else { BG }))
                    .border_1()
                    .border_color(rgb(if checked { CHECKED } else { 0x2a_2a_30 }))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0x24_24_2a)))
                    .on_click(move |_: &ClickEvent, _, cx| {
                        this.update(cx, |this, cx| this.toggle(i, cx));
                    })
                    .child(
                        div()
                            .size_4()
                            .rounded_sm()
                            .border_1()
                            .border_color(rgb(if checked { CHECKED } else { MUTED }))
                            .bg(rgb(if checked { CHECKED } else { BG }))
                            .child(if checked {
                                div().text_size(px(11.0)).child("✓").into_any_element()
                            } else {
                                div().into_any_element()
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        Label::new(SharedString::from(project.name.clone()))
                                            .text_size(px(14.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(TEXT)),
                                    )
                                    .when(stale, |el| {
                                        el.child(
                                            div()
                                                .px_1()
                                                .rounded_sm()
                                                .border_1()
                                                .border_color(rgb(DANGER))
                                                .child(
                                                    Label::new("stale")
                                                        .text_size(px(10.0))
                                                        .text_color(rgb(DANGER)),
                                                ),
                                        )
                                    }),
                            )
                            .child(
                                Label::new(SharedString::from(path))
                                    .text_size(px(12.0))
                                    .text_color(rgb(MUTED)),
                            ),
                    )
                    .child(
                        Label::new(SharedString::from(size))
                            .text_size(px(13.0))
                            .text_color(rgb(if stale { DANGER } else { TEXT })),
                    )
                    .child(
                        Label::new(SharedString::from(age))
                            .text_size(px(12.0))
                            .text_color(rgb(if stale { DANGER } else { MUTED })),
                    )
                    .into_any_element(),
            );
        }
        rows
    }

    fn render_footer(&self, count: usize) -> impl IntoElement + use<> {
        div()
            .flex()
            .items_center()
            .gap_3()
            .p_3()
            .bg(rgb(PANEL))
            .border_t_1()
            .border_color(rgb(0x2a_2a_30))
            .child(
                Label::new(self.status.clone())
                    .text_size(px(13.0))
                    .text_color(rgb(self.status_color)),
            )
            .child(
                Label::new(SharedString::from(format!(
                    "{} selected — {} to free",
                    count,
                    format_bytes(self.selected_size())
                )))
                .text_size(px(13.0))
                .text_color(rgb(TEXT)),
            )
    }
}

/// Human-readable age of the last access time (e.g. "3d ago")
fn age_string(time: SystemTime) -> String {
    const SECS_PER_MIN: u64 = 60;
    const SECS_PER_HOUR: u64 = 60 * SECS_PER_MIN;
    const SECS_PER_DAY: u64 = 24 * SECS_PER_HOUR;

    let elapsed = SystemTime::now()
        .duration_since(time)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    if elapsed < SECS_PER_HOUR {
        format!("{}m ago", elapsed.max(1) / SECS_PER_MIN)
    } else if elapsed < SECS_PER_DAY {
        format!("{}h ago", elapsed / SECS_PER_HOUR)
    } else {
        format!("{}d ago", elapsed / SECS_PER_DAY)
    }
}

fn button<F>(id: &'static str, label: &str, color: u32, on_click: F) -> impl IntoElement + use<F>
where
    F: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    div()
        .id(ElementId::Name(SharedString::from(id)))
        .px_3()
        .py_1()
        .rounded_md()
        .border_1()
        .border_color(rgb(color))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(0x2a_2a_30)))
        .on_click(on_click)
        .child(
            Label::new(SharedString::from(label.to_string()))
                .text_size(px(13.0))
                .text_color(rgb(color)),
        )
}

/// Solid accent button for high-visibility actions (armed confirm, hero action)
fn filled_button<F>(
    id: &'static str,
    label: &str,
    bg_color: u32,
    on_click: F,
) -> impl IntoElement + use<F>
where
    F: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    const LABEL_ON_ACCENT: u32 = 0x10_2a_14;
    div()
        .id(ElementId::Name(SharedString::from(id)))
        .px_3()
        .py_1()
        .rounded_md()
        .bg(rgb(bg_color))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(0xe0_6a_5a)))
        .on_click(on_click)
        .child(
            Label::new(SharedString::from(label.to_string()))
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(LABEL_ON_ACCENT)),
        )
}

// make scanner accessible to main bootstrap
pub fn scan(config: &Config) -> Result<Vec<RustProject>, String> {
    let scanner = RustProjectScanner::new_with_ignores(
        &config.search_paths,
        &config.exclude_patterns,
        &config.ignore_paths,
    )
    .map_err(|e| e.to_string())?;
    scanner.find_projects().map_err(|e| e.to_string())
}
