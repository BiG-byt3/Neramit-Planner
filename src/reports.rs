//! Report tab: the standard built-in reports drawn as a page - dashboards (Project, Cost and Work
//! Overview, Upcoming Tasks, Burndown), resources (Resource Overview, Overallocated Resources),
//! costs (Cash Flow, Cost Overruns, Earned Value, Task / Resource Cost Overview), in progress
//! (Critical, Late and Slipping Tasks, Milestones), the task board's status and a custom table of
//! the current columns. The numbers come from the schedule; nothing is edited here.

use crate::app::App;
use crate::i18n::tr;
use crate::model::{ResourceType, Task};
use crate::theme;
use chrono::{Datelike, NaiveDate};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum ReportKind {
    ProjectOverview,
    CostOverview,
    WorkOverview,
    UpcomingTasks,
    Burndown,
    ResourceOverview,
    OverallocatedResources,
    CashFlow,
    CostOverruns,
    EarnedValue,
    TaskCostOverview,
    ResourceCostOverview,
    CriticalTasks,
    LateTasks,
    MilestoneReport,
    SlippingTasks,
    BoardStatus,
    GettingStarted,
    CustomTable,
    /// Report > Compare Projects
    Comparison,
    /// cumulative planned against actual progress, weighted (In Progress)
    SCurve,
    /// installments of the contract (Costs)
    Payments,
    /// DCMA-style schedule quality audit (Dashboards)
    ScheduleHealth,
    /// 2-4 week site lookahead schedule (In Progress)
    Lookahead,
    /// Project Risk Register & Issue Log (Dashboards)
    RiskRegister,
    /// Weekly site progress report for project owners (In Progress)
    WeeklyProgress,
    /// Subcontractor / Resource Group cost & work summary (Costs)
    GroupCostSummary,
    /// Line of Balance (LOB) / Location-Based phase progression view (In Progress)
    LineOfBalance,
}

impl ReportKind {
    pub fn label(self) -> &'static str {
        match self {
            ReportKind::ProjectOverview => "Project Overview",
            ReportKind::CostOverview => "Cost Overview",
            ReportKind::WorkOverview => "Work Overview",
            ReportKind::UpcomingTasks => "Upcoming Tasks",
            ReportKind::Burndown => "Burndown",
            ReportKind::ResourceOverview => "Resource Overview",
            ReportKind::OverallocatedResources => "Overallocated Resources",
            ReportKind::CashFlow => "Cash Flow",
            ReportKind::CostOverruns => "Cost Overruns",
            ReportKind::EarnedValue => "Earned Value Report",
            ReportKind::TaskCostOverview => "Task Cost Overview",
            ReportKind::ResourceCostOverview => "Resource Cost Overview",
            ReportKind::CriticalTasks => "Critical Tasks",
            ReportKind::LateTasks => "Late Tasks",
            ReportKind::MilestoneReport => "Milestone Report",
            ReportKind::SlippingTasks => "Slipping Tasks",
            ReportKind::BoardStatus => "Task Status",
            ReportKind::GettingStarted => "Getting Started",
            ReportKind::CustomTable => "Custom Report",
            ReportKind::Comparison => "Comparison Report",
            ReportKind::SCurve => "S-Curve",
            ReportKind::Payments => "Payment Schedule",
            ReportKind::ScheduleHealth => "Schedule Health Check",
            ReportKind::Lookahead => "Lookahead Schedule",
            ReportKind::RiskRegister => "Risk Register",
            ReportKind::WeeklyProgress => "Weekly Progress Report",
            ReportKind::GroupCostSummary => "Cost by Resource Group",
            ReportKind::LineOfBalance => "Line of Balance (LOB)",
        }
    }

    /// The Report tab menus: Dashboards, Resources, Costs, In Progress.
    pub fn menu(key: &str) -> &'static [ReportKind] {
        match key {
            "rep_dash" => &[ReportKind::Burndown, ReportKind::CostOverview, ReportKind::ProjectOverview, ReportKind::RiskRegister, ReportKind::ScheduleHealth, ReportKind::UpcomingTasks, ReportKind::WorkOverview],
            "rep_res" => &[ReportKind::OverallocatedResources, ReportKind::ResourceOverview],
            "rep_cost" => &[ReportKind::CashFlow, ReportKind::CostOverruns, ReportKind::EarnedValue, ReportKind::GroupCostSummary, ReportKind::Payments, ReportKind::ResourceCostOverview, ReportKind::TaskCostOverview],
            "rep_prog" => &[ReportKind::CriticalTasks, ReportKind::LateTasks, ReportKind::LineOfBalance, ReportKind::Lookahead, ReportKind::MilestoneReport, ReportKind::SCurve, ReportKind::SlippingTasks, ReportKind::WeeklyProgress],
            _ => &[],
        }
    }
}

const ORANGE: Color32 = Color32::from_rgb(0xED, 0x7D, 0x31);
const BLUE: Color32 = Color32::from_rgb(0x44, 0x72, 0xC4);
const GREY: Color32 = Color32::from_rgb(0xA5, 0xA5, 0xA5);

pub fn report_view(app: &mut App, ui: &mut Ui, area: Rect) {
    ui.painter().rect_filled(area, 0.0, theme::bg());
    let kind = app.report;
    let mut jump: Option<u32> = None;
    let mut do_export_pdf = false;
    let mut do_copy_line = false;
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area.shrink2(Vec2::new(24.0, 12.0))).layout(egui::Layout::top_down(egui::Align::LEFT)));
    egui::ScrollArea::both().id_salt(("report", kind as u8)).auto_shrink([false, false]).show(&mut child, |ui| {
        ui.add_space(6.0);
        let title = if crate::i18n::is_thai() { tr(kind.label()).to_string() } else { kind.label().to_uppercase() };
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).size(26.0).color(theme::accent()));
            ui.add_space(12.0);
            if ui.button(tr("Export PDF")).clicked() {
                do_export_pdf = true;
            }
            if ui.button(tr("Copy for LINE")).clicked() {
                do_copy_line = true;
            }
        });
        let title = if app.doc.title.trim().is_empty() { String::new() } else { crate::thai::shape(&app.doc.title).to_string() };
        ui.label(RichText::new(format!("{title}   {} - {}", app.fmt_date(app.doc.start), app.fmt_finish(app.doc.finish_date()))).color(theme::text_dim()));
        ui.add_space(10.0);
        jump = match kind {
            ReportKind::ProjectOverview => project_overview(app, ui),
            ReportKind::CostOverview => cost_overview(app, ui),
            ReportKind::WorkOverview => {
                work_overview(app, ui);
                None
            }
            ReportKind::UpcomingTasks => upcoming(app, ui),
            ReportKind::Burndown => {
                burndown(app, ui);
                None
            }
            ReportKind::ResourceOverview => {
                resource_overview(app, ui);
                None
            }
            ReportKind::OverallocatedResources => overallocated(app, ui),
            ReportKind::CashFlow => {
                cash_flow(app, ui);
                None
            }
            ReportKind::CostOverruns => cost_overruns(app, ui),
            ReportKind::EarnedValue => {
                earned_value(app, ui);
                None
            }
            ReportKind::TaskCostOverview => task_cost(app, ui),
            ReportKind::ResourceCostOverview => {
                resource_cost(app, ui);
                None
            }
            ReportKind::CriticalTasks => task_list(app, ui, "Critical tasks that are not complete.", |_, t| t.critical && t.percent_complete < 100 && !t.is_summary),
            ReportKind::LateTasks => {
                let today = app.status_instant().date();
                task_list(app, ui, "Tasks that should have finished by the status date.", move |_, t| !t.is_summary && t.percent_complete < 100 && t.finish < today)
            }
            ReportKind::MilestoneReport => milestones(app, ui),
            ReportKind::SlippingTasks => task_list(app, ui, "Tasks finishing after their baseline finish.", |_, t| {
                !t.is_summary && t.percent_complete < 100 && t.baseline(0).and_then(|b| b.finish).zip(t.finish_dt).map(|(b, f)| f > b).unwrap_or(false)
            }),
            ReportKind::BoardStatus => {
                board_status(app, ui);
                None
            }
            ReportKind::GettingStarted => {
                getting_started(ui);
                None
            }
            ReportKind::CustomTable => custom_table(app, ui),
            ReportKind::Comparison => {
                crate::compare::comparison_page(app, ui);
                None
            }
            ReportKind::SCurve => s_curve(app, ui),
            ReportKind::Payments => payment_schedule(app, ui),
            ReportKind::ScheduleHealth => schedule_health(app, ui),
            ReportKind::Lookahead => lookahead_schedule(app, ui),
            ReportKind::RiskRegister => risk_register_report(app, ui),
            ReportKind::WeeklyProgress => weekly_progress_report(app, ui),
            ReportKind::GroupCostSummary => {
                group_cost_summary(app, ui);
                None
            }
            ReportKind::LineOfBalance => line_of_balance(app, ui),
        };
        ui.add_space(30.0);
    });
    if do_export_pdf {
        app.cmd_export_report_pdf(kind);
    }
    if do_copy_line {
        let text = line_summary_text(&app.doc, app.status_instant().date(), crate::i18n::is_thai());
        ui.ctx().copy_text(text);
        app.status = tr("Copied LINE summary to clipboard").to_string();
    }
    if let Some(uid) = jump {
        app.jump_to_task_uid(uid);
    }
}

// ================================================================ building blocks

fn heading(ui: &mut Ui, s: &str) {
    ui.add_space(12.0);
    ui.label(RichText::new(tr(s)).size(16.0).strong().color(theme::text_color()));
    ui.add_space(4.0);
}

fn note(ui: &mut Ui, s: &str) {
    ui.label(RichText::new(tr(s)).color(theme::text_dim()));
}

/// A row of big numbers with their captions.
fn kpis(ui: &mut Ui, items: &[(String, &str)]) {
    ui.horizontal(|ui| {
        for (v, cap) in items {
            ui.vertical(|ui| {
                ui.set_min_width(150.0);
                ui.label(RichText::new(v).size(24.0).color(theme::accent()));
                ui.label(RichText::new(tr(cap)).color(theme::text_dim()));
            });
            ui.add_space(12.0);
        }
    });
}

/// A table with a header row (right-aligned columns after the first two).
fn table(ui: &mut Ui, id: &str, headers: &[&str], rows: &[Vec<String>]) {
    task_table(ui, id, headers, rows, &[]);
}

/// A table whose rows can optionally link to a task UID; clicking the first column jumps to that task.
fn task_table(ui: &mut Ui, id: &str, headers: &[&str], rows: &[Vec<String>], uids: &[Option<u32>]) -> Option<u32> {
    if rows.is_empty() {
        note(ui, "There is nothing to show.");
        return None;
    }
    let mut clicked_uid: Option<u32> = None;
    egui::Grid::new(id).striped(true).spacing([18.0, 4.0]).show(ui, |ui| {
        for h in headers {
            ui.label(RichText::new(tr(h)).strong().color(theme::accent()));
        }
        ui.end_row();
        for (row_idx, r) in rows.iter().take(500).enumerate() {
            let uid = uids.get(row_idx).copied().flatten();
            for (k, c) in r.iter().enumerate() {
                let text = crate::thai::shape(c).to_string();
                if k == 0 {
                    if let Some(u) = uid {
                        let resp = ui.add(egui::Label::new(RichText::new(text).color(theme::text_color())).sense(Sense::click()));
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            let ul = resp.rect;
                            ui.painter().line_segment([Pos2::new(ul.left(), ul.bottom()), Pos2::new(ul.right(), ul.bottom())], Stroke::new(1.0, theme::accent()));
                        }
                        if resp.on_hover_text(tr("Click to go to task")).clicked() {
                            clicked_uid = Some(u);
                        }
                    } else {
                        ui.label(text);
                    }
                } else if k >= 2 {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(text);
                    });
                } else {
                    ui.label(text);
                }
            }
            ui.end_row();
        }
    });
    clicked_uid
}

/// Draw a floating tooltip near the pointer for a hovered chart column or point.
fn chart_tooltip(ui: &Ui, id: egui::Id, title: &str, items: &[(&str, Color32, String)]) {
    egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), id, egui::PopupAnchor::Pointer).show(|ui| {
        ui.set_min_width(140.0);
        ui.label(RichText::new(crate::thai::shape(title).to_string()).strong().color(theme::TEXT));
        ui.add_space(2.0);
        for (name, col, val) in items {
            ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                ui.painter().rect_filled(dot.shrink(1.0), 2.0, *col);
                ui.label(RichText::new(format!("{}:", tr(name))).color(theme::TEXT_DIM));
                ui.label(RichText::new(crate::thai::shape(val).to_string()).strong().color(theme::TEXT));
            });
        }
    });
}

/// Grouped vertical bars: one group per label, one bar per series, with interactive hover tooltip.
fn bar_chart(ui: &mut Ui, h: f32, labels: &[String], series: &[(&str, Color32, Vec<f64>)], fmt: impl Fn(f64) -> String) {
    bar_chart_with_tip(ui, h, labels, series, &fmt, &fmt);
}

fn bar_chart_with_tip(ui: &mut Ui, h: f32, labels: &[String], series: &[(&str, Color32, Vec<f64>)], axis_fmt: &dyn Fn(f64) -> String, tip_fmt: &dyn Fn(f64) -> String) {
    let w = ui.available_width().min(960.0);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let p = ui.painter_at(r);
    let plot = Rect::from_min_max(Pos2::new(r.left() + 70.0, r.top() + 22.0), Pos2::new(r.right() - 10.0, r.bottom() - 46.0));
    // (an axis of 0 % - 100 % for percentages, at least 1 otherwise)
    let floor = if series.iter().any(|s| s.0.contains('%')) { 100.0 } else { 1.0 };
    let max = series.iter().flat_map(|s| s.2.iter().copied()).fold(0.0_f64, f64::max).max(floor);
    // legend
    let mut lx = plot.left();
    for (name, col, _) in series {
        p.rect_filled(Rect::from_min_size(Pos2::new(lx, r.top() + 4.0), Vec2::splat(10.0)), 1.0, *col);
        let g = p.layout_no_wrap(tr(name).to_string(), FontId::proportional(11.0), theme::TEXT);
        let gw = g.size().x;
        p.galley(Pos2::new(lx + 14.0, r.top() + 2.0), g, theme::TEXT);
        lx += gw + 30.0;
    }
    // axis and gridlines
    for k in 0..=4 {
        let v = max * k as f64 / 4.0;
        let y = plot.bottom() - plot.height() * k as f32 / 4.0;
        p.line_segment([Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)], Stroke::new(1.0_f32, Color32::from_rgb(0xE6, 0xE6, 0xE6)));
        p.text(Pos2::new(plot.left() - 6.0, y), Align2::RIGHT_CENTER, axis_fmt(v), FontId::proportional(10.0), theme::TEXT_DIM);
    }
    let n = labels.len().max(1);
    let gw = plot.width() / n as f32;
    let hovered_k = if !labels.is_empty() {
        resp.hover_pos().filter(|pos| plot.contains(*pos)).map(|pos| (((pos.x - plot.left()) / gw).floor() as isize).clamp(0, labels.len() as isize - 1) as usize)
    } else {
        None
    };
    if let Some(k) = hovered_k {
        let band = Rect::from_min_max(Pos2::new(plot.left() + gw * k as f32, plot.top()), Pos2::new(plot.left() + gw * (k + 1) as f32, plot.bottom()));
        p.rect_filled(band, 0.0, Color32::from_rgba_unmultiplied(0x2E, 0x77, 0x32, 0x14));
    }
    let bw = (gw * 0.7 / series.len().max(1) as f32).min(40.0);
    for (k, label) in labels.iter().enumerate() {
        let gx = plot.left() + gw * k as f32 + (gw - bw * series.len().max(1) as f32) / 2.0;
        for (s, (_, col, vals)) in series.iter().enumerate() {
            let v = vals.get(k).copied().unwrap_or(0.0).max(0.0);
            let bh = (v / max) as f32 * plot.height();
            let x = gx + bw * s as f32;
            p.rect_filled(Rect::from_min_max(Pos2::new(x, plot.bottom() - bh), Pos2::new(x + bw - 2.0, plot.bottom())), 0.0, *col);
        }
        let mut text = crate::thai::shape(label).to_string();
        if text.chars().count() > 18 {
            text = text.chars().take(17).collect::<String>() + "...";
        }
        let lp = p.with_clip_rect(Rect::from_min_max(Pos2::new(plot.left() + gw * k as f32, plot.bottom()), Pos2::new(plot.left() + gw * (k + 1) as f32, r.bottom())));
        lp.text(Pos2::new(plot.left() + gw * (k as f32 + 0.5), plot.bottom() + 6.0), Align2::CENTER_TOP, text, FontId::proportional(10.5), theme::TEXT);
    }
    p.line_segment([Pos2::new(plot.left(), plot.bottom()), Pos2::new(plot.right(), plot.bottom())], Stroke::new(1.0_f32, theme::TEXT_DIM));
    if let Some(k) = hovered_k {
        let items: Vec<(&str, Color32, String)> = series.iter().filter_map(|(name, col, vals)| vals.get(k).map(|v| (*name, *col, tip_fmt(*v)))).collect();
        chart_tooltip(ui, resp.id.with("bar_tip"), &labels[k], &items);
    }
}

/// Lines over time (one point per period label), with crosshair and hover tooltip.
fn line_chart(ui: &mut Ui, h: f32, labels: &[String], series: &[(&str, Color32, Vec<f64>)], fmt: impl Fn(f64) -> String) {
    line_chart_with_tip(ui, h, labels, series, &fmt, &fmt);
}

fn line_chart_with_tip(ui: &mut Ui, h: f32, labels: &[String], series: &[(&str, Color32, Vec<f64>)], axis_fmt: &dyn Fn(f64) -> String, tip_fmt: &dyn Fn(f64) -> String) {
    let w = ui.available_width().min(960.0);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let p = ui.painter_at(r);
    let plot = Rect::from_min_max(Pos2::new(r.left() + 70.0, r.top() + 22.0), Pos2::new(r.right() - 10.0, r.bottom() - 30.0));
    let max = series.iter().flat_map(|s| s.2.iter().copied()).fold(0.0_f64, f64::max).max(1e-9);
    let mut lx = plot.left();
    for (name, col, _) in series {
        p.line_segment([Pos2::new(lx, r.top() + 9.0), Pos2::new(lx + 14.0, r.top() + 9.0)], Stroke::new(2.5_f32, *col));
        let g = p.layout_no_wrap(tr(name).to_string(), FontId::proportional(11.0), theme::TEXT);
        let gw = g.size().x;
        p.galley(Pos2::new(lx + 18.0, r.top() + 2.0), g, theme::TEXT);
        lx += gw + 34.0;
    }
    for k in 0..=4 {
        let v = max * k as f64 / 4.0;
        let y = plot.bottom() - plot.height() * k as f32 / 4.0;
        p.line_segment([Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)], Stroke::new(1.0_f32, Color32::from_rgb(0xE6, 0xE6, 0xE6)));
        p.text(Pos2::new(plot.left() - 6.0, y), Align2::RIGHT_CENTER, axis_fmt(v), FontId::proportional(10.0), theme::TEXT_DIM);
    }
    let n = labels.len().max(2);
    let x_of = |k: usize| plot.left() + plot.width() * k as f32 / (n - 1) as f32;
    let y_of = |v: f64| plot.bottom() - (v / max) as f32 * plot.height();
    let step = (labels.len() / 12).max(1);
    for (k, l) in labels.iter().enumerate() {
        if k % step == 0 {
            let align = if k + 1 == labels.len() && labels.len() > 1 { Align2::RIGHT_TOP } else { Align2::CENTER_TOP };
            p.text(Pos2::new(x_of(k), plot.bottom() + 6.0), align, crate::thai::shape(l), FontId::proportional(10.0), theme::TEXT_DIM);
        }
    }
    for (_, col, vals) in series {
        let pts: Vec<Pos2> = vals.iter().enumerate().map(|(k, v)| Pos2::new(x_of(k), y_of(*v))).collect();
        if pts.len() >= 2 {
            p.add(egui::Shape::line(pts, Stroke::new(2.0_f32, *col)));
        } else if pts.len() == 1 {
            p.circle_filled(pts[0], 3.5, *col);
        }
    }
    p.line_segment([Pos2::new(plot.left(), plot.bottom()), Pos2::new(plot.right(), plot.bottom())], Stroke::new(1.0_f32, theme::TEXT_DIM));
    if !labels.is_empty() {
        if let Some(pos) = resp.hover_pos().filter(|pos| plot.expand2(Vec2::new(6.0, 4.0)).contains(*pos)) {
            let frac = ((pos.x - plot.left()) / plot.width().max(1.0)).clamp(0.0, 1.0);
            let k = (frac * (n - 1) as f32).round() as usize;
            let k = k.min(labels.len() - 1);
            let x = x_of(k);
            p.line_segment([Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())], Stroke::new(1.0_f32, Color32::from_rgb(0x99, 0x99, 0x99)));
            let mut items = Vec::new();
            for (name, col, vals) in series {
                if let Some(&v) = vals.get(k) {
                    let pt = Pos2::new(x, y_of(v));
                    p.circle_filled(pt, 4.5, Color32::WHITE);
                    p.circle_filled(pt, 3.2, *col);
                    items.push((*name, *col, tip_fmt(v)));
                }
            }
            if !items.is_empty() {
                chart_tooltip(ui, resp.id.with("line_tip"), &labels[k], &items);
            }
        }
    }
}

// ================================================================ numbers

fn leaves(app: &App) -> Vec<&Task> {
    app.doc.tasks.iter().filter(|t| !t.is_summary && t.active).collect()
}

fn top(app: &App) -> Vec<&Task> {
    app.doc.tasks.iter().filter(|t| t.outline_level == 1 && t.active).collect()
}

fn hours(m: i64) -> f64 {
    m as f64 / 60.0
}

fn hrs(v: f64) -> String {
    format!("{v:.0} {}", tr("hrs"))
}

fn money(v: f64) -> String {
    crate::util::fmt_money(v)
}

/// Chart axis amounts, short enough for the axis: "฿850,000", "฿4.3M" ("฿4.3 ล้าน").
fn money_axis(v: f64) -> String {
    let sym = crate::util::currency_symbol();
    let a = v.abs();
    let sign = if v < 0.0 { "-" } else { "" };
    if a >= 999_500.0 {
        let m = a / 1_000_000.0;
        let n = if m >= 100.0 { format!("{m:.0}") } else { format!("{m:.1}") };
        if crate::i18n::is_thai() { format!("{sign}{sym}{n} ล้าน") } else { format!("{sign}{sym}{n}M") }
    } else {
        crate::util::format_money(v, &sym, 0, 0)
    }
}

/// The amount in words under a total, for a Thai user working in baht ("(หนึ่งร้อยบาทถ้วน)").
fn baht_words(ui: &mut Ui, label: &str, v: f64) {
    if crate::i18n::is_thai() && crate::util::currency_symbol() == "฿" && v.abs() >= 0.005 {
        let s = format!("{} ({})", tr(label), crate::thai::baht_text(v));
        ui.label(RichText::new(crate::thai::shape(&s)).color(theme::TEXT_DIM));
    }
}

fn actual_work(t: &Task) -> f64 {
    hours(t.work_min) * t.percent_complete as f64 / 100.0
}

fn baseline_cost(t: &Task) -> f64 {
    t.baseline(0).and_then(|b| b.cost).unwrap_or(0.0)
}

fn baseline_work(t: &Task) -> f64 {
    t.baseline(0).and_then(|b| b.work_min).map(hours).unwrap_or(0.0)
}

/// Monthly periods from the project start to its finish (at most 60).
fn months(app: &App) -> Vec<NaiveDate> {
    let s = app.doc.tasks.iter().map(|t| t.start).min().unwrap_or(app.doc.start);
    let f = app.doc.tasks.iter().map(|t| t.finish).max().unwrap_or(s);
    let mut d = NaiveDate::from_ymd_opt(s.year(), s.month(), 1).unwrap_or(s);
    let mut out = Vec::new();
    while d <= f && out.len() < 60 {
        out.push(d);
        d = if d.month() == 12 { NaiveDate::from_ymd_opt(d.year() + 1, 1, 1).unwrap() } else { NaiveDate::from_ymd_opt(d.year(), d.month() + 1, 1).unwrap() };
    }
    out
}

/// Share of a task between two dates (its value spread evenly over its working days).
fn share(app: &App, t: &Task, a: NaiveDate, b: NaiveDate) -> f64 {
    let cal = &app.doc.calendar;
    let total: i64 = day_count(cal, t.start, t.finish);
    if total == 0 {
        return if t.start >= a && t.start < b { 1.0 } else { 0.0 };
    }
    let (x, y) = (t.start.max(a), t.finish.min(b - chrono::Duration::days(1)));
    if y < x {
        return 0.0;
    }
    day_count(cal, x, y) as f64 / total as f64
}

fn day_count(cal: &crate::model::Calendar, a: NaiveDate, b: NaiveDate) -> i64 {
    let mut n = 0;
    let mut d = a;
    while d <= b && n < 20_000 {
        if cal.is_working(d) {
            n += 1;
        }
        d += chrono::Duration::days(1);
    }
    n
}

/// "Jan 26" / "ม.ค. 69" (the year of the display calendar).
fn month_label(app: &App, d: NaiveDate) -> String {
    format!("{} {:02}", crate::thai::shape(app.loc.month_abbr(d)), app.loc.year(d).rem_euclid(100))
}

// ================================================================ reports

fn project_overview(app: &App, ui: &mut Ui) -> Option<u32> {
    let ps = app.project_summary();
    let lv = leaves(app);
    let today = app.status_instant().date();
    let late = lv.iter().filter(|t| t.percent_complete < 100 && t.finish < today).count();
    kpis(ui, &[(format!("{}%", ps.percent_complete), "% complete"), (lv.len().to_string(), "Tasks"), (lv.iter().filter(|t| t.percent_complete == 100).count().to_string(), "Completed"), (late.to_string(), "Late tasks"), (money(ps.cost), "Cost")]);
    baht_words(ui, "Cost", ps.cost);
    heading(ui, "% Complete");
    let tops = top(app);
    let labels: Vec<String> = tops.iter().map(|t| t.name.clone()).collect();
    bar_chart(ui, 240.0, &labels, &[("% Complete", theme::GREEN, tops.iter().map(|t| t.percent_complete as f64).collect())], |v| format!("{v:.0}%"));
    let mut jump = None;
    heading(ui, "Milestones due");
    let ms_tasks: Vec<&Task> = lv.iter().copied().filter(|t| t.is_milestone() && t.percent_complete < 100).take(20).collect();
    let rows: Vec<Vec<String>> = ms_tasks.iter().map(|t| vec![t.name.clone(), app.fmt_finish(t.finish)]).collect();
    let uids: Vec<Option<u32>> = ms_tasks.iter().map(|t| Some(t.uid)).collect();
    jump = jump.or(task_table(ui, "po_ms", &["Name", "Finish"], &rows, &uids));
    heading(ui, "Late tasks");
    let late_tasks: Vec<&Task> = lv.iter().copied().filter(|t| t.percent_complete < 100 && t.finish < today).take(20).collect();
    let rows: Vec<Vec<String>> = late_tasks
        .iter()
        .map(|t| vec![t.name.clone(), app.fmt_date(t.start), app.fmt_finish(t.finish), format!("{}%", t.percent_complete), app.doc.resource_names(t)])
        .collect();
    let uids: Vec<Option<u32>> = late_tasks.iter().map(|t| Some(t.uid)).collect();
    jump.or(task_table(ui, "po_late", &["Name", "Start", "Finish", "% Complete", "Resource Names"], &rows, &uids))
}

fn cost_overview(app: &App, ui: &mut Ui) -> Option<u32> {
    let ps = app.project_summary();
    kpis(ui, &[(money(ps.cost), "Cost"), (money(ps.cost - ps.actual_cost), "Remaining Cost"), (money(ps.actual_cost), "Actual Cost"), (format!("{}%", ps.percent_complete), "% complete")]);
    baht_words(ui, "Cost", ps.cost);
    heading(ui, "Cost status");
    let tops = top(app);
    let labels: Vec<String> = tops.iter().map(|t| t.name.clone()).collect();
    bar_chart_with_tip(
        ui,
        260.0,
        &labels,
        &[
            ("Actual Cost", BLUE, tops.iter().map(|t| t.actual_cost).collect()),
            ("Remaining Cost", ORANGE, tops.iter().map(|t| (t.cost - t.actual_cost).max(0.0)).collect()),
            ("Baseline Cost", GREY, tops.iter().map(|t| baseline_cost(t)).collect()),
        ],
        &money_axis,
        &money,
    );
    heading(ui, "Cost details");
    let rows: Vec<Vec<String>> = tops.iter().map(|t| vec![t.name.clone(), String::new(), money(t.actual_cost), money((t.cost - t.actual_cost).max(0.0)), money(baseline_cost(t)), money(t.cost), money(t.cost - baseline_cost(t))]).collect();
    let uids: Vec<Option<u32>> = tops.iter().map(|t| Some(t.uid)).collect();
    task_table(ui, "co_t", &["Name", "", "Actual Cost", "Remaining Cost", "Baseline Cost", "Cost", "Cost Variance"], &rows, &uids)
}

fn work_overview(app: &App, ui: &mut Ui) {
    let ps = app.project_summary();
    let aw = actual_work(&ps);
    kpis(ui, &[(hrs(hours(ps.work_min)), "Work"), (hrs(hours(ps.work_min) - aw), "Remaining Work"), (hrs(aw), "Actual Work"), (format!("{}%", ps.percent_complete), "% complete")]);
    heading(ui, "Work stats");
    let tops = top(app);
    let labels: Vec<String> = tops.iter().map(|t| t.name.clone()).collect();
    bar_chart(
        ui,
        260.0,
        &labels,
        &[
            ("Actual Work", BLUE, tops.iter().map(|t| actual_work(t)).collect()),
            ("Remaining Work", ORANGE, tops.iter().map(|t| hours(t.work_min) - actual_work(t)).collect()),
            ("Baseline Work", GREY, tops.iter().map(|t| baseline_work(t)).collect()),
        ],
        hrs,
    );
    heading(ui, "Resource stats");
    let res: Vec<&crate::model::Resource> = app.doc.resources.iter().filter(|r| r.rtype == ResourceType::Work).collect();
    let labels: Vec<String> = res.iter().map(|r| r.name.clone()).collect();
    bar_chart(ui, 220.0, &labels, &[("Work", theme::GREEN, res.iter().map(|r| hours(r.work_min)).collect())], hrs);
}

fn upcoming(app: &App, ui: &mut Ui) -> Option<u32> {
    let today = app.status_instant().date();
    let end = today + chrono::Duration::days(7);
    let lv = leaves(app);
    let mut jump = None;
    heading(ui, "Work completed this week");
    let done: Vec<&Task> = lv.iter().copied().filter(|t| t.actual_finish.map(|f| f.date() >= today - chrono::Duration::days(7) && f.date() <= today).unwrap_or(false)).collect();
    let rows: Vec<Vec<String>> = done.iter().map(|t| vec![t.name.clone(), app.fmt_finish(t.finish), "100%".into()]).collect();
    let uids: Vec<Option<u32>> = done.iter().map(|t| Some(t.uid)).collect();
    jump = jump.or(task_table(ui, "up_done", &["Name", "Finish", "% Complete"], &rows, &uids));
    heading(ui, "Tasks starting soon");
    let soon: Vec<&Task> = lv.iter().copied().filter(|t| t.percent_complete < 100 && t.start >= today && t.start <= end).collect();
    let rows: Vec<Vec<String>> = soon.iter().map(|t| vec![t.name.clone(), app.fmt_date(t.start), app.fmt_finish(t.finish), app.doc.resource_names(t)]).collect();
    let uids: Vec<Option<u32>> = soon.iter().map(|t| Some(t.uid)).collect();
    jump = jump.or(task_table(ui, "up_soon", &["Name", "Start", "Finish", "Resource Names"], &rows, &uids));
    heading(ui, "Tasks in progress");
    let prog: Vec<&Task> = lv.iter().copied().filter(|t| t.percent_complete > 0 && t.percent_complete < 100).collect();
    let rows: Vec<Vec<String>> = prog.iter().map(|t| vec![t.name.clone(), app.fmt_finish(t.finish), format!("{}%", t.percent_complete)]).collect();
    let uids: Vec<Option<u32>> = prog.iter().map(|t| Some(t.uid)).collect();
    jump.or(task_table(ui, "up_prog", &["Name", "Finish", "% Complete"], &rows, &uids))
}

fn burndown(app: &App, ui: &mut Ui) {
    let ms = months(app);
    let lv = leaves(app);
    let total: f64 = lv.iter().map(|t| hours(t.work_min)).sum();
    let base_total: f64 = lv.iter().map(|t| baseline_work(t)).sum();
    let today = app.status_instant().date();
    let mut planned = Vec::new();
    let mut actual = Vec::new();
    let mut base = Vec::new();
    for (k, m) in ms.iter().enumerate() {
        let end = ms.get(k + 1).copied().unwrap_or(*m + chrono::Duration::days(31));
        let done_by: f64 = lv.iter().map(|t| hours(t.work_min) * share(app, t, app.doc.start.min(t.start), end)).sum();
        planned.push((total - done_by).max(0.0));
        if *m <= today {
            let act: f64 = lv.iter().map(|t| actual_work(t) * share(app, t, app.doc.start.min(t.start), end.min(today + chrono::Duration::days(1)))).sum();
            actual.push((total - act).max(0.0));
        }
        let bdone: f64 = lv
            .iter()
            .filter_map(|t| {
                let b = t.baseline(0)?;
                let (bs, bf) = (b.start?.date(), b.finish?.date());
                let mut bt = (*t).clone();
                bt.start = bs;
                bt.finish = bf;
                Some(baseline_work(t) * share(app, &bt, bs.min(app.doc.start), end))
            })
            .sum();
        base.push((base_total - bdone).max(0.0));
    }
    let labels: Vec<String> = ms.iter().map(|d| month_label(app, *d)).collect();
    heading(ui, "Work burndown");
    note(ui, "Remaining work by month: as scheduled, as done so far, and as in the baseline.");
    let mut series = vec![("Remaining Work", ORANGE, planned), ("Remaining Actual Work", BLUE, actual)];
    if base_total > 0.0 {
        series.push(("Baseline Remaining Work", GREY, base));
    }
    line_chart(ui, 300.0, &labels, &series, hrs);
    heading(ui, "Task burndown");
    let mut rem_tasks = Vec::new();
    for (k, _) in ms.iter().enumerate() {
        let end = ms.get(k + 1).copied().unwrap_or(ms[k] + chrono::Duration::days(31));
        rem_tasks.push(lv.iter().filter(|t| t.finish >= end).count() as f64);
    }
    line_chart(ui, 240.0, &labels, &[("Remaining Tasks", ORANGE, rem_tasks)], |v| format!("{v:.0}"));
}

fn resource_overview(app: &App, ui: &mut Ui) {
    let res = &app.doc.resources;
    kpis(ui, &[(res.len().to_string(), "Resources"), (res.iter().filter(|r| r.overallocated).count().to_string(), "Overallocated")]);
    heading(ui, "Resource stats");
    let work: Vec<&crate::model::Resource> = res.iter().filter(|r| r.rtype == ResourceType::Work).collect();
    let labels: Vec<String> = work.iter().map(|r| r.name.clone()).collect();
    let actual = |r: &crate::model::Resource| -> f64 {
        app.doc.tasks.iter().filter(|t| !t.is_summary).flat_map(|t| t.assignments.iter().filter(|a| a.res_uid == r.uid).map(move |a| hours(a.work_min.max(0)) * t.percent_complete as f64 / 100.0)).sum()
    };
    bar_chart(
        ui,
        240.0,
        &labels,
        &[("Actual Work", BLUE, work.iter().map(|r| actual(r)).collect()), ("Remaining Work", ORANGE, work.iter().map(|r| hours(r.work_min) - actual(r)).collect())],
        hrs,
    );
    heading(ui, "Resource status");
    let rows: Vec<Vec<String>> = res
        .iter()
        .map(|r| {
            let w = hours(r.work_min);
            let a = actual(r);
            vec![r.name.clone(), tr(r.rtype.label()).to_string(), hrs(a), hrs(w - a), money(r.cost), if r.overallocated { tr("Yes").to_string() } else { tr("No").to_string() }]
        })
        .collect();
    table(ui, "ro_t", &["Name", "Type", "Actual Work", "Remaining Work", "Cost", "Overallocated"], &rows);

    // Weekly Resource Utilization Histogram (peak % allocation across work resources per week)
    if !work.is_empty() && !app.doc.tasks.is_empty() {
        let (wk_labels, wk_peaks, wk_caps) = compute_resource_histogram(&app.doc);
        if !wk_labels.is_empty() {
            heading(ui, "Resource Utilization Histogram (Weekly Peak %)");
            bar_chart(
                ui,
                220.0,
                &wk_labels,
                &[
                    ("Peak Load (%)", BLUE, wk_peaks),
                    ("Capacity (100%)", GREY, wk_caps),
                ],
                |v| format!("{v:.0}%"),
            );
        }
    }
}

/// Compute weekly peak resource utilization (%) across all Work resources (max 24 weeks).
pub fn compute_resource_histogram(doc: &crate::model::Project) -> (Vec<String>, Vec<f64>, Vec<f64>) {
    let work_res: Vec<&crate::model::Resource> = doc.resources.iter().filter(|r| r.rtype == ResourceType::Work).collect();
    if work_res.is_empty() {
        return (Vec::new(), Vec::new(), Vec::new());
    }
    let start = doc.start;
    let finish = doc.finish_date().max(start);
    let total_days = (finish - start).num_days().max(1);
    let step_days = ((total_days / 24).max(7)) as i64;
    let mut labels = Vec::new();
    let mut peaks = Vec::new();
    let mut caps = Vec::new();
    let mut d = start;
    while d <= finish && labels.len() < 24 {
        let end = (d + chrono::Duration::days(step_days - 1)).min(finish);
        let mut max_pct = 0.0_f64;
        for r in &work_res {
            let cap = r.max_units.max(1.0);
            let mut sum_units = 0.0_f64;
            for t in doc.tasks.iter().filter(|t| t.active && !t.is_summary && t.start <= end && t.finish >= d) {
                for a in t.assignments.iter().filter(|a| a.res_uid == r.uid) {
                    sum_units += a.units.max(0.0);
                }
            }
            let pct = sum_units / cap * 100.0;
            if pct > max_pct {
                max_pct = pct;
            }
        }
        labels.push(d.format("%d/%m").to_string());
        peaks.push(max_pct.round());
        caps.push(100.0);
        d += chrono::Duration::days(step_days);
    }
    (labels, peaks, caps)
}

fn overallocated(app: &App, ui: &mut Ui) -> Option<u32> {
    let res: Vec<&crate::model::Resource> = app.doc.resources.iter().filter(|r| r.overallocated).collect();
    if res.is_empty() {
        note(ui, "No resource is overallocated.");
        return None;
    }
    let mut jump = None;
    for r in res {
        heading(ui, &crate::thai::shape(&r.name));
        let tasks: Vec<&Task> = app.doc.tasks.iter().filter(|t| !t.is_summary && t.overallocated && t.assignments.iter().any(|a| a.res_uid == r.uid)).collect();
        let rows: Vec<Vec<String>> = tasks.iter().map(|t| vec![t.name.clone(), app.fmt_date(t.start), app.fmt_finish(t.finish), hrs(hours(t.work_min))]).collect();
        let uids: Vec<Option<u32>> = tasks.iter().map(|t| Some(t.uid)).collect();
        jump = jump.or(task_table(ui, &format!("oa_{}", r.uid), &["Name", "Start", "Finish", "Work"], &rows, &uids));
    }
    jump
}

#[derive(Clone, Debug)]
pub struct CashFlowRow {
    pub month: NaiveDate,
    pub cost_out: f64,
    pub cum_cost_out: f64,
    pub payment_in: f64,
    pub cum_payment_in: f64,
    pub net: f64,
    pub cum_net: f64,
}

#[derive(Clone, Debug)]
pub struct CashFlowData {
    pub rows: Vec<CashFlowRow>,
    pub has_payments: bool,
    pub total_cost: f64,
    pub total_payment_in: f64,
    pub net_total: f64,
    pub min_cum_net: f64,
}

/// Monthly Cash Flow Forecast: cost outflow from tasks + net payment inflows from Payment Schedule.
pub(crate) fn compute_cash_flow(doc: &crate::model::Project, status: NaiveDate) -> CashFlowData {
    let cal = &doc.calendar;
    let lv: Vec<&Task> = doc.tasks.iter().filter(|t| !t.is_summary && t.active).collect();
    let pay = crate::payments::schedule(doc, status);
    let has_payments = !pay.rows.is_empty();
    let mut lo = lv.iter().map(|t| t.start).min().unwrap_or(doc.start);
    let mut hi = lv.iter().map(|t| t.finish).max().unwrap_or(lo);
    if has_payments {
        lo = lo.min(doc.start);
        for r in &pay.rows {
            if let Some(d) = r.due {
                lo = lo.min(d);
                hi = hi.max(d);
            }
        }
    }
    let mut d = NaiveDate::from_ymd_opt(lo.year(), lo.month(), 1).unwrap_or(lo);
    let mut ms = Vec::new();
    while d <= hi && ms.len() < 60 {
        ms.push(d);
        d = if d.month() == 12 { NaiveDate::from_ymd_opt(d.year() + 1, 1, 1).unwrap() } else { NaiveDate::from_ymd_opt(d.year(), d.month() + 1, 1).unwrap() };
    }
    if ms.is_empty() {
        ms.push(NaiveDate::from_ymd_opt(doc.start.year(), doc.start.month(), 1).unwrap_or(doc.start));
    }
    let share_cal = |t: &Task, a: NaiveDate, b: NaiveDate| -> f64 {
        let total = day_count(cal, t.start, t.finish);
        if total == 0 {
            return if t.start >= a && t.start < b { 1.0 } else { 0.0 };
        }
        let (x, y) = (t.start.max(a), t.finish.min(b - chrono::Duration::days(1)));
        if y < x { 0.0 } else { day_count(cal, x, y) as f64 / total as f64 }
    };

    let mut rows = Vec::with_capacity(ms.len());
    let mut cum_cost = 0.0;
    let mut cum_in = 0.0;
    let mut min_cum_net = 0.0_f64;
    for (k, &m) in ms.iter().enumerate() {
        let end = ms.get(k + 1).copied().unwrap_or(if m.month() == 12 {
            NaiveDate::from_ymd_opt(m.year() + 1, 1, 1).unwrap()
        } else {
            NaiveDate::from_ymd_opt(m.year(), m.month() + 1, 1).unwrap()
        });
        let cost_out: f64 = lv.iter().map(|t| t.cost * share_cal(t, m, end)).sum();
        let mut payment_in = if k == 0 && has_payments { pay.advance_amount } else { 0.0 };
        if has_payments {
            payment_in += pay.rows.iter().filter(|r| r.due.is_some_and(|dd| dd >= m && dd < end)).map(|r| r.net).sum::<f64>();
        }
        cum_cost += cost_out;
        cum_in += payment_in;
        let net = payment_in - cost_out;
        let cum_net = cum_in - cum_cost;
        min_cum_net = min_cum_net.min(cum_net);
        rows.push(CashFlowRow { month: m, cost_out, cum_cost_out: cum_cost, payment_in, cum_payment_in: cum_in, net, cum_net });
    }
    CashFlowData {
        rows,
        has_payments,
        total_cost: cum_cost,
        total_payment_in: cum_in,
        net_total: cum_in - cum_cost,
        min_cum_net,
    }
}

fn cash_flow(app: &App, ui: &mut Ui) {
    let cf = compute_cash_flow(&app.doc, app.status_instant().date());
    if cf.has_payments {
        kpis(
            ui,
            &[
                (money(cf.total_cost), "Total Cost"),
                (money(cf.total_payment_in), "Total Payment In"),
                (money(cf.net_total), "Net Cash Flow"),
                (money(cf.min_cum_net), "Peak Cash Deficit"),
            ],
        );
    } else {
        kpis(ui, &[(money(cf.total_cost), "Total Cost")]);
    }
    let labels: Vec<String> = cf.rows.iter().map(|r| month_label(app, r.month)).collect();
    let cost: Vec<f64> = cf.rows.iter().map(|r| r.cost_out).collect();
    let cum_cost: Vec<f64> = cf.rows.iter().map(|r| r.cum_cost_out).collect();

    if cf.has_payments {
        let pay_in: Vec<f64> = cf.rows.iter().map(|r| r.payment_in).collect();
        let cum_in: Vec<f64> = cf.rows.iter().map(|r| r.cum_payment_in).collect();
        heading(ui, "Cash flow by month");
        bar_chart_with_tip(ui, 260.0, &labels, &[("Payment In", theme::GREEN, pay_in), ("Cost Out", BLUE, cost)], &money_axis, &money);
        heading(ui, "Cumulative Cash Flow");
        line_chart_with_tip(ui, 240.0, &labels, &[("Cumulative Payment In", theme::GREEN, cum_in), ("Cumulative Cost", ORANGE, cum_cost)], &money_axis, &money);
        heading(ui, "Monthly Cash Flow Forecast");
        let mut rows: Vec<Vec<String>> = cf
            .rows
            .iter()
            .map(|r| vec![month_label(app, r.month), String::new(), money(r.cost_out), money(r.cum_cost_out), money(r.payment_in), money(r.cum_payment_in), money(r.net), money(r.cum_net)])
            .collect();
        rows.push(vec![
            tr("Total").to_string(),
            String::new(),
            money(cf.total_cost),
            money(cf.total_cost),
            money(cf.total_payment_in),
            money(cf.total_payment_in),
            money(cf.net_total),
            money(cf.net_total),
        ]);
        let headers = ["Month", "", "Cost Out", "Cumulative Cost", "Payment In", "Cumulative Payment In", "Net Cash Flow", "Cumulative Net"];
        copy_button(ui, "cf_copy", &headers, &rows);
        table(ui, "cf_t", &headers, &rows);
    } else {
        heading(ui, "Cost by month");
        bar_chart_with_tip(ui, 260.0, &labels, &[("Cost", BLUE, cost)], &money_axis, &money);
        heading(ui, "Cumulative Cost");
        line_chart_with_tip(ui, 240.0, &labels, &[("Cumulative Cost", ORANGE, cum_cost)], &money_axis, &money);
        let mut rows: Vec<Vec<String>> = cf.rows.iter().map(|r| vec![month_label(app, r.month), String::new(), money(r.cost_out), money(r.cum_cost_out)]).collect();
        rows.push(vec![tr("Total").to_string(), String::new(), money(cf.total_cost), money(cf.total_cost)]);
        let headers = ["Month", "", "Cost", "Cumulative Cost"];
        copy_button(ui, "cf_copy", &headers, &rows);
        table(ui, "cf_t", &headers, &rows);
        note(ui, "Add installments in Project > Payment Schedule to see incoming payments and net cash flow.");
    }
}

fn cost_overruns(app: &App, ui: &mut Ui) -> Option<u32> {
    let lv = leaves(app);
    let over: Vec<&Task> = lv.iter().copied().filter(|t| t.cost - baseline_cost(t) > 0.005 && baseline_cost(t) > 0.0).collect();
    kpis(ui, &[(over.len().to_string(), "Tasks over budget"), (money(over.iter().map(|t| t.cost - baseline_cost(t)).sum()), "Cost Variance")]);
    heading(ui, "Task cost variance");
    let rows: Vec<Vec<String>> = over.iter().map(|t| vec![t.name.clone(), String::new(), money(baseline_cost(t)), money(t.cost), money(t.cost - baseline_cost(t))]).collect();
    let uids: Vec<Option<u32>> = over.iter().map(|t| Some(t.uid)).collect();
    let jump = task_table(ui, "ov_t", &["Name", "", "Baseline Cost", "Cost", "Cost Variance"], &rows, &uids);
    if lv.iter().all(|t| t.baseline(0).is_none()) {
        note(ui, "Set a baseline (Project > Set Baseline) to compare costs with it.");
    }
    jump
}

/// Share of a `[s..=f]` span completed before exclusive boundary `end_excl` (working days).
fn span_share_upto(cal: &crate::model::Calendar, s: NaiveDate, f: NaiveDate, end_excl: NaiveDate) -> f64 {
    let f = f.max(s);
    if end_excl <= s {
        return 0.0;
    }
    let finish_excl = f + chrono::Duration::days(1);
    if end_excl >= finish_excl {
        return 1.0;
    }
    let total = day_count(cal, s, f);
    if total == 0 {
        let all = (finish_excl - s).num_days().max(1) as f64;
        return ((end_excl - s).num_days().max(0) as f64 / all).min(1.0);
    }
    let upto = (end_excl - chrono::Duration::days(1)).min(f);
    if upto < s {
        0.0
    } else {
        day_count(cal, s, upto) as f64 / total as f64
    }
}

/// Actual execution span of a task for time-phased EV / AC distribution.
fn actual_span(t: &Task, status: NaiveDate) -> (NaiveDate, NaiveDate) {
    let s = t.actual_start.map(|d| d.date()).unwrap_or(t.start);
    let f = if t.percent_complete >= 100 { t.actual_finish.map(|d| d.date()).unwrap_or(t.finish) } else { status.max(s) };
    (s, f.max(s))
}

#[derive(Clone, Debug)]
pub(crate) struct EarnedValueData {
    pub months: Vec<NaiveDate>,
    pub pv: f64,
    pub ev: f64,
    pub ac: f64,
    pub bac: f64,
    pub spi: f64,
    pub cpi: f64,
    pub eac: f64,
    pub pvs: Vec<f64>,
    pub evs: Vec<f64>,
    pub acs: Vec<f64>,
}

/// Compute Earned Value KPIs and monthly cumulative PV / EV / AC curves.
pub(crate) fn compute_earned_value(doc: &crate::model::Project, status: NaiveDate) -> EarnedValueData {
    let lv: Vec<&Task> = doc.tasks.iter().filter(|t| !t.is_summary && t.active).collect();
    let cal = &doc.calendar;
    // span covers both scheduled/actual dates and baseline dates
    let mut lo = doc.start;
    let mut hi = doc.start;
    for t in &lv {
        lo = lo.min(t.start);
        hi = hi.max(t.finish);
        if let Some(a) = t.actual_start {
            lo = lo.min(a.date());
        }
        if let Some(a) = t.actual_finish {
            hi = hi.max(a.date());
        }
        if let Some(b) = t.baseline(0) {
            if let Some(bs) = b.start {
                lo = lo.min(bs.date());
            }
            if let Some(bf) = b.finish {
                hi = hi.max(bf.date());
            }
        }
    }
    let mut d = NaiveDate::from_ymd_opt(lo.year(), lo.month(), 1).unwrap_or(lo);
    let mut ms = Vec::new();
    while d <= hi && ms.len() < 60 {
        ms.push(d);
        d = if d.month() == 12 { NaiveDate::from_ymd_opt(d.year() + 1, 1, 1).unwrap() } else { NaiveDate::from_ymd_opt(d.year(), d.month() + 1, 1).unwrap() };
    }
    if ms.is_empty() {
        ms.push(NaiveDate::from_ymd_opt(doc.start.year(), doc.start.month(), 1).unwrap_or(doc.start));
    }

    let pv_at = |end_excl: NaiveDate| -> f64 {
        lv.iter()
            .filter_map(|t| {
                let b = t.baseline(0)?;
                let (bs, bf) = (b.start?.date(), b.finish?.date());
                Some(b.cost.unwrap_or(0.0) * span_share_upto(cal, bs, bf, end_excl))
            })
            .sum()
    };
    let ev_at = |end_excl: NaiveDate| -> f64 {
        lv.iter()
            .filter(|t| t.percent_complete > 0)
            .map(|t| {
                let (s, f) = actual_span(t, status);
                baseline_cost(t) * (t.percent_complete.min(100) as f64 / 100.0) * span_share_upto(cal, s, f, end_excl)
            })
            .sum()
    };
    let ac_at = |end_excl: NaiveDate| -> f64 {
        lv.iter()
            .filter(|t| t.actual_cost > 0.0)
            .map(|t| {
                let (s, f) = actual_span(t, status);
                t.actual_cost * span_share_upto(cal, s, f, end_excl)
            })
            .sum()
    };

    let after_status = status + chrono::Duration::days(1);
    let pv = pv_at(after_status);
    let ev: f64 = lv.iter().map(|t| baseline_cost(t) * t.percent_complete.min(100) as f64 / 100.0).sum();
    let ac: f64 = lv.iter().map(|t| t.actual_cost).sum();
    let bac: f64 = lv.iter().map(|t| baseline_cost(t)).sum();
    let spi = if pv > 0.0 { ev / pv } else { 0.0 };
    let cpi = if ac > 0.0 { ev / ac } else { 0.0 };
    let eac = if cpi > 0.0 { bac / cpi } else { bac };

    let next_m = |m: NaiveDate| {
        if m.month() == 12 { NaiveDate::from_ymd_opt(m.year() + 1, 1, 1).unwrap() } else { NaiveDate::from_ymd_opt(m.year(), m.month() + 1, 1).unwrap() }
    };
    let pvs: Vec<f64> = ms.iter().map(|&m| pv_at(next_m(m))).collect();
    let mut evs = Vec::new();
    let mut acs = Vec::new();
    for &m in &ms {
        if m > status {
            break;
        }
        let end_excl = next_m(m).min(after_status);
        evs.push(ev_at(end_excl));
        acs.push(ac_at(end_excl));
    }
    EarnedValueData { months: ms, pv, ev, ac, bac, spi, cpi, eac, pvs, evs, acs }
}

fn earned_value(app: &App, ui: &mut Ui) {
    let lv = leaves(app);
    if lv.iter().all(|t| t.baseline(0).is_none()) {
        note(ui, "Earned value needs a baseline: Project > Set Baseline.");
        return;
    }
    let status = app.status_instant().date();
    let data = compute_earned_value(&app.doc, status);
    kpis(ui, &[(money(data.pv), "Planned Value - PV (BCWS)"), (money(data.ev), "Earned Value - EV (BCWP)"), (money(data.ac), "AC (ACWP)")]);
    kpis(ui, &[(format!("{:.2}", data.spi), "SPI"), (format!("{:.2}", data.cpi), "CPI"), (money(data.ev - data.pv), "SV"), (money(data.ev - data.ac), "CV"), (money(data.eac), "EAC")]);
    heading(ui, "Earned value over time");
    let labels: Vec<String> = data.months.iter().map(|d| month_label(app, *d)).collect();
    line_chart_with_tip(
        ui,
        280.0,
        &labels,
        &[("Planned Value - PV (BCWS)", GREY, data.pvs), ("Earned Value - EV (BCWP)", BLUE, data.evs), ("AC (ACWP)", ORANGE, data.acs)],
        &money_axis,
        &money,
    );
}

fn task_cost(app: &App, ui: &mut Ui) -> Option<u32> {
    let ps = app.project_summary();
    kpis(ui, &[(money(ps.cost), "Cost"), (money(ps.actual_cost), "Actual Cost"), (money(ps.cost - ps.actual_cost), "Remaining Cost")]);
    baht_words(ui, "Cost", ps.cost);
    heading(ui, "Cost status");
    let tops = top(app);
    let rows: Vec<Vec<String>> = tops.iter().map(|t| vec![t.name.clone(), String::new(), money(t.fixed_cost), money(t.actual_cost), money((t.cost - t.actual_cost).max(0.0)), money(t.cost), money(baseline_cost(t)), money(t.cost - baseline_cost(t))]).collect();
    let uids: Vec<Option<u32>> = tops.iter().map(|t| Some(t.uid)).collect();
    let jump = task_table(ui, "tc_t", &["Name", "", "Fixed Cost", "Actual Cost", "Remaining Cost", "Cost", "Baseline Cost", "Cost Variance"], &rows, &uids);
    heading(ui, "Cost distribution");
    let labels: Vec<String> = tops.iter().map(|t| t.name.clone()).collect();
    bar_chart_with_tip(ui, 240.0, &labels, &[("Cost", BLUE, tops.iter().map(|t| t.cost).collect())], &money_axis, &money);
    jump
}

fn resource_cost(app: &App, ui: &mut Ui) {
    let res = &app.doc.resources;
    let total: f64 = res.iter().map(|r| r.cost).sum();
    kpis(ui, &[(money(total), "Cost"), (res.len().to_string(), "Resources")]);
    heading(ui, "Cost status");
    let labels: Vec<String> = res.iter().map(|r| r.name.clone()).collect();
    bar_chart_with_tip(ui, 240.0, &labels, &[("Cost", BLUE, res.iter().map(|r| r.cost).collect())], &money_axis, &money);
    let rows: Vec<Vec<String>> = res.iter().map(|r| vec![r.name.clone(), tr(r.rtype.label()).to_string(), money(r.std_rate), money(r.cost_per_use), money(r.cost)]).collect();
    table(ui, "rc_t", &["Name", "Type", "Standard Rate", "Cost/Use", "Cost"], &rows);
}

fn task_list(app: &App, ui: &mut Ui, what: &str, keep: impl Fn(&App, &Task) -> bool) -> Option<u32> {
    note(ui, what);
    let tasks: Vec<&Task> = app.doc.tasks.iter().filter(|t| keep(app, t)).collect();
    let rows: Vec<Vec<String>> = tasks
        .iter()
        .map(|t| vec![t.name.clone(), app.fmt_date(t.start), app.fmt_finish(t.finish), app.task_duration_text(t), format!("{}%", t.percent_complete), app.doc.resource_names(t)])
        .collect();
    let uids: Vec<Option<u32>> = tasks.iter().map(|t| Some(t.uid)).collect();
    kpis(ui, &[(rows.len().to_string(), "Tasks")]);
    task_table(ui, "tl_t", &["Name", "Start", "Finish", "Duration", "% Complete", "Resource Names"], &rows, &uids)
}

fn milestones(app: &App, ui: &mut Ui) -> Option<u32> {
    let today = app.status_instant().date();
    let ms: Vec<&Task> = app.doc.tasks.iter().filter(|t| t.is_milestone()).collect();
    let late: Vec<&Task> = ms.iter().copied().filter(|t| t.percent_complete < 100 && t.finish < today).collect();
    let soon: Vec<&Task> = ms.iter().copied().filter(|t| t.percent_complete < 100 && t.finish >= today).collect();
    let done: Vec<&Task> = ms.iter().copied().filter(|t| t.percent_complete == 100).collect();
    kpis(ui, &[(late.len().to_string(), "Late milestones"), (soon.len().to_string(), "Milestones upcoming"), (done.len().to_string(), "Completed milestones")]);
    let mut jump = None;
    for (title, list) in [("Late milestones", late), ("Milestones upcoming", soon), ("Completed milestones", done)] {
        heading(ui, title);
        let rows: Vec<Vec<String>> = list.iter().map(|t| vec![t.name.clone(), app.fmt_finish(t.finish), t.baseline(0).and_then(|b| b.finish).map(|f| app.fmt_finish(f.date())).unwrap_or_else(|| "NA".into())]).collect();
        let uids: Vec<Option<u32>> = list.iter().map(|t| Some(t.uid)).collect();
        jump = jump.or(task_table(ui, &format!("ms_{title}"), &["Name", "Finish", "Baseline Finish"], &rows, &uids));
    }
    jump
}

fn board_status(app: &App, ui: &mut Ui) {
    let lv = leaves(app);
    let counts: Vec<f64> = (0..4).map(|c| lv.iter().filter(|t| crate::board::column_of(t) == c).count() as f64).collect();
    let labels: Vec<String> = crate::board::COLUMNS.iter().map(|s| tr(s).to_string()).collect();
    kpis(ui, &[(lv.len().to_string(), "Tasks"), (format!("{:.0}", counts[3]), "Done")]);
    heading(ui, "Task status");
    bar_chart(ui, 240.0, &labels, &[("Tasks", theme::GREEN, counts)], |v| format!("{v:.0}"));
    heading(ui, "Work status");
    let work: Vec<f64> = (0..4).map(|c| lv.iter().filter(|t| crate::board::column_of(t) == c).map(|t| hours(t.work_min)).sum()).collect();
    bar_chart(ui, 240.0, &labels, &[("Work", BLUE, work)], hrs);
}

fn getting_started(ui: &mut Ui) {
    for (h, body) in [
        ("Reports", "The Report tab shows the project as charts and tables: dashboards for the whole project, its resources and costs, and the tasks in progress. Pick one from Dashboards, Resources, Costs or In Progress."),
        ("Keep them current", "Reports follow the schedule: update progress (Task > % Complete, Project > Update Project) and set a baseline (Project > Set Baseline) to see variances, slipping tasks and earned value."),
        ("Custom", "New Report > Table lists every task with the columns of the current table (View > Tables)."),
        ("Status date", "Late tasks, upcoming tasks and earned value are measured at the status date (Project > Status Date), or today when it is not set."),
    ] {
        heading(ui, h);
        note(ui, body);
    }
}

fn custom_table(app: &App, ui: &mut Ui) -> Option<u32> {
    let cols: Vec<crate::app::TCol> = app.task_cols.iter().map(|c| c.0).filter(|c| !matches!(c, crate::app::TCol::Indicators | crate::app::TCol::Mode)).collect();
    let headers: Vec<String> = cols.iter().map(|c| app.col_title(*c)).collect();
    let vis = app.visible_rows();
    let rows: Vec<(u32, Vec<String>)> = vis.into_iter().map(|i| (app.doc.tasks[i].uid, cols.iter().map(|c| app.cell_text(i, *c)).collect())).collect();
    let mut clicked = None;
    egui::Grid::new("custom_report").striped(true).spacing([18.0, 4.0]).show(ui, |ui| {
        for h in &headers {
            ui.label(RichText::new(h.as_str()).strong().color(theme::GREEN));
        }
        ui.end_row();
        for (uid, r) in rows.iter().take(2000) {
            for (k, c) in r.iter().enumerate() {
                let text = crate::thai::shape(c).to_string();
                if k == 0 {
                    let resp = ui.add(egui::Label::new(RichText::new(text).color(theme::TEXT)).sense(Sense::click()));
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        let ul = resp.rect;
                        ui.painter().line_segment([Pos2::new(ul.left(), ul.bottom()), Pos2::new(ul.right(), ul.bottom())], Stroke::new(1.0, theme::GREEN));
                    }
                    if resp.on_hover_text(tr("Click to go to task")).clicked() {
                        clicked = Some(*uid);
                    }
                } else {
                    ui.label(text);
                }
            }
            ui.end_row();
        }
    });
    clicked
}

// ================================================================ S-Curve

fn pct(v: f64) -> String {
    format!("{v:.2}%")
}

fn s_curve(app: &App, ui: &mut Ui) -> Option<u32> {
    let id = egui::Id::unique("scurve_opts_v2");
    let (mut basis, mut period, mut bl_num) = ui.data_mut(|d| *d.get_persisted_mut_or(id, (0u8, 0u8, 0u8)));
    let saved_bls = crate::scurve::saved_baselines(&app.doc);
    let bl_label = |n: u8| if n == 0 { tr("Baseline").to_string() } else { format!("{} {n}", tr("Baseline")) };
    ui.horizontal(|ui| {
        ui.label(tr("Weight by:"));
        egui::ComboBox::from_id_salt("sc_basis").selected_text(tr(["Automatic", "Cost", "Work", "Duration"][basis as usize % 4])).show_ui(ui, |ui| {
            for (k, l) in ["Automatic", "Cost", "Work", "Duration"].iter().enumerate() {
                ui.selectable_value(&mut basis, k as u8, tr(l));
            }
        });
        ui.add_space(12.0);
        ui.label(tr("Period:"));
        egui::ComboBox::from_id_salt("sc_period").selected_text(tr(["Automatic", "Weekly", "Monthly"][period as usize % 3])).show_ui(ui, |ui| {
            for (k, l) in ["Automatic", "Weekly", "Monthly"].iter().enumerate() {
                ui.selectable_value(&mut period, k as u8, tr(l));
            }
        });
        if !saved_bls.is_empty() {
            ui.add_space(12.0);
            ui.label(tr("Baseline:"));
            egui::ComboBox::from_id_salt("sc_bl").selected_text(bl_label(bl_num)).show_ui(ui, |ui| {
                for &n in &saved_bls {
                    ui.selectable_value(&mut bl_num, n, bl_label(n));
                }
            });
        }
    });
    ui.data_mut(|d| d.insert_persisted(id, (basis, period, bl_num)));
    if app.doc.tasks.iter().all(|t| t.is_summary || !t.active) {
        note(ui, "There is nothing to show.");
        return None;
    }
    let status = app.status_instant().date();
    let sc = crate::scurve::compute_with_baseline(&app.doc, status, basis, period, bl_num);
    let diff = sc.actual_at_status - sc.plan_at_status;
    let verdict = if diff.abs() < 0.005 { "On plan" } else if diff > 0.0 { "Ahead of plan" } else { "Behind plan" };
    ui.add_space(6.0);
    kpis(ui, &[(pct(sc.plan_at_status), "Planned progress to date"), (pct(sc.actual_at_status), "Actual progress to date"), (format!("{:+.2}%", diff), verdict)]);
    note(ui, &format!("{}  ·  {} {}", tr(sc.basis.label()), tr("Status date:"), app.fmt_date(status)));
    // labels: the start, then the last day of each period
    let label = |k: usize| -> String {
        let d = sc.ends[k];
        if k == 0 {
            app.loc.month_day(d)
        } else if sc.weekly {
            app.loc.month_day(d - chrono::Duration::days(1))
        } else {
            month_label(app, d - chrono::Duration::days(1))
        }
    };
    let labels: Vec<String> = (0..sc.ends.len()).map(label).collect();
    heading(ui, "Cumulative progress");
    let has_base = sc.current.is_some();
    let mut series = vec![(if has_base { "Plan (baseline)" } else { "Plan" }, GREY, sc.plan.clone()), ("Actual", BLUE, sc.actual.clone())];
    if let Some(c) = &sc.current {
        series.push(("Current schedule", ORANGE, c.clone()));
    }
    line_chart_with_tip(ui, 320.0, &labels, &series, &|v| format!("{v:.0}%"), &pct);
    if !has_base {
        note(ui, "Set a baseline (Project > Set Baseline) to keep the plan fixed while the schedule changes.");
    }

    heading(ui, "Progress by period");
    let mut rows = Vec::new();
    for k in 1..sc.ends.len() {
        let p_in = sc.plan[k] - sc.plan[k - 1];
        let (a_in, a_cum, var) = match (sc.actual.get(k), sc.actual.get(k - 1)) {
            // the period holding the status date compares with the plan at the status date
            (Some(a), Some(b)) => (pct(a - b), pct(*a), pct(a - sc.plan[k].min(sc.plan_at_status))),
            _ => (String::new(), String::new(), String::new()),
        };
        rows.push(vec![labels[k].clone(), String::new(), pct(p_in), pct(sc.plan[k]), a_in, a_cum, var]);
    }
    let headers = ["Period", "", "Planned", "Cumulative Planned", "Actual", "Cumulative Actual", "Variance"];
    copy_button(ui, "sc_copy_p", &headers, &rows);
    table(ui, "sc_t", &headers, &rows);

    heading(ui, "Weight and progress of each phase");
    let rows: Vec<Vec<String>> = sc.groups.iter().map(|g| vec![g.name.clone(), String::new(), pct(g.weight), pct(g.plan), pct(g.actual), pct(g.actual - g.plan)]).collect();
    let uids: Vec<Option<u32>> = sc.groups.iter().map(|g| Some(g.task_uid)).collect();
    let headers = ["Name", "", "Weight", "Planned", "Actual", "Variance"];
    copy_button(ui, "sc_copy_g", &headers, &rows);
    task_table(ui, "sc_g", &headers, &rows, &uids)
}

// ================================================================ Payment Schedule

fn payment_schedule(app: &App, ui: &mut Ui) -> Option<u32> {
    let status = app.status_instant().date();
    let s = crate::payments::schedule(&app.doc, status);
    if s.rows.is_empty() {
        note(ui, "There are no installments yet: Project > Payment Schedule.");
        return None;
    }
    kpis(ui, &[(money(s.contract), "Contract value"), (money(s.due_net), "Ready to bill (net)"), (money(s.paid_net), "Received (net)"), (money(s.net_total - s.paid_net), "Still to receive (net)")]);
    baht_words(ui, "Contract value", s.contract);
    if (s.pct_sum - 100.0).abs() > 0.01 {
        ui.label(RichText::new(crate::i18n::trf("The installments add up to {} of the contract.", &[&format!("{:.2}%", s.pct_sum)])).color(Color32::from_rgb(0xC4, 0x31, 0x4B)));
    }
    let plan = &app.doc.payments;
    if plan.advance_pct > 0.0 || plan.retention_pct > 0.0 || plan.vat_pct > 0.0 || plan.wht_pct > 0.0 {
        let mut parts = Vec::new();
        if plan.advance_pct > 0.0 {
            parts.push(format!("{} {:.2}%", tr("Advance payment"), plan.advance_pct));
        }
        if plan.retention_pct > 0.0 {
            parts.push(format!("{} {:.2}%", tr("Retention"), plan.retention_pct));
        }
        if plan.vat_pct > 0.0 {
            parts.push(format!("VAT {:.2}%", plan.vat_pct));
        }
        if plan.wht_pct > 0.0 {
            parts.push(format!("WHT {:.2}%", plan.wht_pct));
        }
        note(ui, &parts.join("   |   "));
    }
    if !app.doc.variations.is_empty() {
        heading(ui, "Variation Orders (VO)");
        note(
            ui,
            &format!(
                "{}: {}   |   VO: {:+.0}   |   {}: {}   |   EOT: {:+} d",
                tr("Original Contract"),
                money(s.base_contract),
                s.vo_total,
                tr("Revised Contract"),
                money(s.contract),
                s.eot_days
            ),
        );
        let vo_rows: Vec<Vec<String>> = app
            .doc
            .variations
            .iter()
            .map(|v| vec![v.code.clone(), v.title.clone(), money(v.amount), format!("{:+} d", v.days_impact), tr(v.status.label()).to_string()])
            .collect();
        table(ui, "vo_rep_tbl", &["Code", "Description", "Amount (+/-)", "EOT (days)", "Status"], &vo_rows);
    }
    heading(ui, "Installments");
    let show_tax = plan.vat_pct > 0.0 || plan.wht_pct > 0.0;
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut uids: Vec<Option<u32>> = Vec::new();
    if s.advance_amount > 0.0 {
        let mut r = vec![tr("Advance payment").to_string(), tr("Contract signed").to_string(), app.fmt_date(app.doc.start), pct(plan.advance_pct), money(s.advance_amount), String::new(), String::new()];
        if show_tax {
            r.push(String::new());
            r.push(String::new());
        }
        r.push(money(s.advance_amount));
        r.push(String::new());
        rows.push(r);
        uids.push(None);
    }
    for r in &s.rows {
        let due = match (r.due, r.baseline_due) {
            (Some(d), Some(b)) if b != d => format!("{} ({} {})", app.fmt_date(d), tr("baseline"), app.fmt_date(b)),
            (Some(d), _) => app.fmt_date(d),
            _ => String::new(),
        };
        let mut row = vec![r.name.clone(), r.condition.clone(), due, pct(r.pct), money(r.amount), money(-r.advance), money(-r.retention)];
        if show_tax {
            row.push(money(r.vat));
            row.push(money(-r.wht));
        }
        row.push(money(r.net));
        row.push(tr(r.status.label()).to_string());
        rows.push(row);
        uids.push(r.task.and_then(|idx| app.doc.tasks.get(idx).map(|t| t.uid)));
    }
    let mut tot = vec![tr("Total").to_string(), String::new(), String::new(), pct(s.pct_sum), money(s.rows.iter().map(|r| r.amount).sum()), money(-s.rows.iter().map(|r| r.advance).sum::<f64>()), money(-s.retention_total)];
    if show_tax {
        tot.push(money(s.vat_total));
        tot.push(money(-s.wht_total));
    }
    tot.push(money(s.net_total + s.advance_amount));
    tot.push(String::new());
    rows.push(tot);
    uids.push(None);
    let headers: Vec<&str> = if show_tax {
        vec!["Installment", "Due when this task is done", "Due", "Share of contract", "Amount", "Advance recovered", "Retention", "VAT", "WHT", "Net", "Status"]
    } else {
        vec!["Installment", "Due when this task is done", "Due", "Share of contract", "Amount", "Advance recovered", "Retention", "Net", "Status"]
    };
    copy_button(ui, "pay_copy", &headers, &rows);
    let jump = task_table(ui, "pay_t", &headers, &rows, &uids);
    if s.retention_total > 0.0 {
        note(ui, &crate::i18n::trf("Retention withheld in all: {} (returned after the warranty period).", &[&money(s.retention_total)]));
    }

    // money in (advance + net installments when their work is due) against the cost going out
    heading(ui, "Money in and out");
    let ms = months(app);
    let lv = leaves(app);
    let labels: Vec<String> = ms.iter().map(|d| month_label(app, *d)).collect();
    let (mut inc, mut out) = (Vec::new(), Vec::new());
    let (mut a, mut c) = (0.0, 0.0);
    for (k, m) in ms.iter().enumerate() {
        let end = ms.get(k + 1).copied().unwrap_or(*m + chrono::Duration::days(31));
        if k == 0 {
            a += s.advance_amount;
        }
        a += s.rows.iter().filter(|r| r.due.is_some_and(|d| d >= *m && d < end)).map(|r| r.net).sum::<f64>();
        c += lv.iter().map(|t| t.cost * share(app, t, *m, end)).sum::<f64>();
        inc.push(a);
        out.push(c);
    }
    line_chart_with_tip(ui, 280.0, &labels, &[("Cumulative income", theme::GREEN, inc), ("Cumulative Cost", ORANGE, out)], &money_axis, &money);
    note(ui, "Income counts each installment in the month its task is due to finish.");
    jump
}

/// "Copy table": tab-separated text that pastes into Excel as cells.
fn copy_button(ui: &mut Ui, id: &str, headers: &[&str], rows: &[Vec<String>]) {
    let resp = ui.push_id(id, |ui| ui.small_button(tr("Copy table"))).inner;
    if resp.clicked() {
        let keep: Vec<usize> = (0..headers.len()).filter(|&k| !headers[k].is_empty()).collect();
        let mut out = keep.iter().map(|&k| tr(headers[k]).to_string()).collect::<Vec<_>>().join("\t");
        for r in rows {
            out.push('\n');
            out.push_str(&keep.iter().map(|&k| r.get(k).cloned().unwrap_or_default()).collect::<Vec<_>>().join("\t"));
        }
        ui.ctx().copy_text(out);
    }
}

// ================================================================ Schedule Health Check

fn schedule_health(app: &App, ui: &mut Ui) -> Option<u32> {
    let status = app.status_instant().date();
    let h = crate::health::audit(&app.doc, status);
    let score_col = if h.score >= 80 {
        theme::accent()
    } else if h.score >= 60 {
        ORANGE
    } else {
        Color32::from_rgb(0xC4, 0x31, 0x4B)
    };
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_min_width(150.0);
            ui.label(RichText::new(format!("{}/100", h.score)).size(28.0).strong().color(score_col));
            ui.label(RichText::new(tr("Health Score")).color(theme::text_dim()));
        });
        ui.add_space(12.0);
        let fails = h.checks.iter().filter(|c| c.severity == crate::health::Severity::Fail).count();
        let warns = h.checks.iter().filter(|c| c.severity == crate::health::Severity::Warn).count();
        kpis(
            ui,
            &[
                (h.total_leaves.to_string(), "Tasks checked"),
                (fails.to_string(), "Failed checks"),
                (warns.to_string(), "Warnings"),
                (h.issues.len().to_string(), "Issues found"),
            ],
        );
    });

    heading(ui, "Audit Metrics");
    let mrows: Vec<Vec<String>> = h
        .checks
        .iter()
        .map(|m| {
            vec![
                tr(m.name).to_string(),
                tr(m.severity.label()).to_string(),
                format!("{} / {}", m.count, m.total),
                format!("{:.1}%", m.pct),
                m.target.to_string(),
            ]
        })
        .collect();
    let mheaders = ["Check", "Status", "Count", "%", "Target"];
    copy_button(ui, "sh_copy_m", &mheaders, &mrows);
    table(ui, "sh_m", &mheaders, &mrows);

    heading(ui, "Issues to Review");
    let irows: Vec<Vec<String>> = h
        .issues
        .iter()
        .map(|it| vec![it.task_name.clone(), tr(it.category).to_string(), tr(it.severity.label()).to_string(), it.detail.clone()])
        .collect();
    let uids: Vec<Option<u32>> = h.issues.iter().map(|it| it.task_uid).collect();
    let iheaders = ["Task / Resource", "Category", "Severity", "Detail"];
    copy_button(ui, "sh_copy_i", &iheaders, &irows);
    task_table(ui, "sh_i", &iheaders, &irows, &uids)
}

// ================================================================ Lookahead Schedule

pub fn lookahead_tasks<'a>(doc: &'a crate::model::Project, status: NaiveDate, weeks: u8) -> (NaiveDate, Vec<&'a Task>) {
    let horizon = status + chrono::Duration::days(weeks.clamp(1, 12) as i64 * 7);
    let mut list: Vec<&Task> = doc
        .tasks
        .iter()
        .filter(|t| !t.is_summary && t.active && t.external.is_none() && t.percent_complete < 100 && t.start <= horizon && t.finish >= status - chrono::Duration::days(7))
        .collect();
    list.sort_by_key(|t| (t.start, t.finish, t.uid));
    (horizon, list)
}

fn lookahead_schedule(app: &mut App, ui: &mut Ui) -> Option<u32> {
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Lookahead window:")).color(theme::text_dim()));
        for w in [1u8, 2, 3, 4, 6] {
            let lbl = crate::i18n::trf("{} weeks", &[&w.to_string()]);
            if ui.selectable_label(app.lookahead_weeks == w, lbl).clicked() {
                app.lookahead_weeks = w;
            }
        }
    });
    ui.add_space(6.0);
    let status = app.status_instant().date();
    let (horizon, list) = lookahead_tasks(&app.doc, status, app.lookahead_weeks);
    let in_prog = list.iter().filter(|t| t.percent_complete > 0 || t.start <= status).count();
    let starting = list.iter().filter(|t| t.start > status).count();
    let crit = list.iter().filter(|t| t.critical).count();
    kpis(
        ui,
        &[
            (list.len().to_string(), "Tasks in window"),
            (in_prog.to_string(), "Active / In Progress"),
            (starting.to_string(), "Starting Soon"),
            (crit.to_string(), "Critical"),
        ],
    );
    note(ui, &crate::i18n::trf("Window: {} to {}", &[&app.fmt_date(status), &app.fmt_date(horizon)]));
    heading(ui, "Lookahead Tasks");
    let rows: Vec<Vec<String>> = list
        .iter()
        .map(|t| {
            let st = if t.finish < status {
                tr("Late")
            } else if t.start <= status {
                tr("In Progress")
            } else {
                tr("Starting Soon")
            };
            vec![
                t.name.clone(),
                st.to_string(),
                app.fmt_date(t.start),
                app.fmt_finish(t.finish),
                app.task_duration_text(t),
                format!("{}%", t.percent_complete),
                if t.critical { tr("Yes").to_string() } else { String::new() },
                app.doc.resource_names(t),
            ]
        })
        .collect();
    let uids: Vec<Option<u32>> = list.iter().map(|t| Some(t.uid)).collect();
    let headers = ["Name", "Status", "Start", "Finish", "Duration", "% Complete", "Critical", "Resources"];
    copy_button(ui, "la_copy", &headers, &rows);
    task_table(ui, "la_t", &headers, &rows, &uids)
}

// ================================================================ Risk Register Report

fn risk_register_report(app: &mut App, ui: &mut Ui) -> Option<u32> {
    if ui.button(tr("Edit Risk Register...")).clicked() {
        app.dialog = Some(crate::dialogs::Dialog::Risks(crate::risks::RiskState::from_doc(&app.doc)));
    }
    ui.add_space(6.0);
    let open = app.doc.risks.iter().filter(|r| r.status == crate::model::RiskStatus::Open).count();
    let high = app.doc.risks.iter().filter(|r| r.status == crate::model::RiskStatus::Open && r.score() >= 15).count();
    let med = app.doc.risks.iter().filter(|r| r.status == crate::model::RiskStatus::Open && (6..15).contains(&r.score())).count();
    let closed = app.doc.risks.iter().filter(|r| r.status != crate::model::RiskStatus::Open).count();
    kpis(
        ui,
        &[
            (open.to_string(), "Open Risks"),
            (high.to_string(), "High Open Risks"),
            (med.to_string(), "Medium Risks"),
            (closed.to_string(), "Mitigated / Closed"),
        ],
    );
    if app.doc.risks.is_empty() {
        note(ui, "No risks recorded yet. Click 'Edit Risk Register...' to add risks.");
        return None;
    }
    heading(ui, "Risk Register & Issue Log");
    let mut sorted = app.doc.risks.clone();
    sorted.sort_by(|a, b| b.score().cmp(&a.score()));
    let rows: Vec<Vec<String>> = sorted
        .iter()
        .map(|r| {
            let task_name = r.task_uid.and_then(|u| app.doc.index_of_uid(u)).map(|i| app.doc.tasks[i].name.clone()).unwrap_or_default();
            vec![
                r.title.clone(),
                r.category.clone(),
                format!("{}x{} = {} ({})", r.probability, r.impact, r.score(), tr(r.level())),
                tr(r.status.label()).to_string(),
                r.owner.clone(),
                task_name,
                r.mitigation.clone(),
            ]
        })
        .collect();
    let uids: Vec<Option<u32>> = sorted.iter().map(|r| r.task_uid).collect();
    let headers = ["Title", "Category", "Risk Score", "Status", "Owner", "Linked Task", "Mitigation"];
    copy_button(ui, "rk_copy", &headers, &rows);
    task_table(ui, "rk_t", &headers, &rows, &uids)
}

// ================================================================ Weekly Site Progress Report

fn weekly_progress_report(app: &App, ui: &mut Ui) -> Option<u32> {
    let status = app.status_instant().date();
    let week_ago = status - chrono::Duration::days(7);
    let next_week = status + chrono::Duration::days(7);
    let sc = crate::scurve::compute(&app.doc, status, 0, 0);
    let pay = crate::payments::schedule(&app.doc, status);
    let lv = leaves(app);
    let completed: Vec<&Task> = lv.iter().copied().filter(|t| t.percent_complete >= 100 && t.finish >= week_ago && t.finish <= status).collect();
    let active: Vec<&Task> = lv.iter().copied().filter(|t| t.percent_complete < 100 && t.start <= status).collect();
    let late: Vec<&Task> = active.iter().copied().filter(|t| t.finish < status).collect();
    let upcoming: Vec<&Task> = lv.iter().copied().filter(|t| t.percent_complete < 100 && t.start > status && t.start <= next_week).collect();

    kpis(
        ui,
        &[
            (pct(sc.actual_at_status), "Actual"),
            (pct(sc.plan_at_status), "Planned"),
            (completed.len().to_string(), "Completed This Week"),
            (late.len().to_string(), "Late Tasks"),
            (money(pay.due_net), "Ready to bill (net)"),
        ],
    );
    note(ui, &crate::i18n::trf("Reporting week: {} to {}", &[&app.fmt_date(week_ago), &app.fmt_date(status)]));

    let mut jump = None;
    let render_sec = |ui: &mut Ui, title: &str, id: &str, list: &[&Task]| -> Option<u32> {
        heading(ui, title);
        let rows: Vec<Vec<String>> = list
            .iter()
            .map(|t| vec![t.name.clone(), app.fmt_date(t.start), app.fmt_finish(t.finish), format!("{}%", t.percent_complete), app.doc.resource_names(t)])
            .collect();
        let uids: Vec<Option<u32>> = list.iter().map(|t| Some(t.uid)).collect();
        let headers = ["Name", "Start", "Finish", "% Complete", "Resources"];
        copy_button(ui, &format!("{id}_c"), &headers, &rows);
        task_table(ui, id, &headers, &rows, &uids)
    };
    jump = jump.or(render_sec(ui, "Completed This Week", "wp_done", &completed));
    jump = jump.or(render_sec(ui, "Active & Late Tasks", "wp_act", &active));
    jump = jump.or(render_sec(ui, "Planned Next Week", "wp_next", &upcoming));
    jump
}

// ================================================================ Subcontractor / Resource Group Cost Summary

#[derive(Clone, Debug)]
pub struct GroupCostRow {
    pub group: String,
    pub tasks: usize,
    pub work_hours: f64,
    pub total_cost: f64,
    pub actual_cost: f64,
    pub remaining_cost: f64,
}

pub fn compute_group_costs(doc: &crate::model::Project) -> Vec<GroupCostRow> {
    let mut map: std::collections::BTreeMap<String, (usize, f64, f64, f64)> = std::collections::BTreeMap::new();
    let res_by_uid: std::collections::HashMap<u32, &crate::model::Resource> = doc.resources.iter().map(|r| (r.uid, r)).collect();
    for t in &doc.tasks {
        if t.is_summary || !t.active {
            continue;
        }
        if t.resources.is_empty() {
            let e = map.entry(crate::i18n::tr_raw("Unassigned / Fixed Cost").to_string()).or_default();
            e.0 += 1;
            e.1 += t.work_min as f64 / 60.0;
            e.2 += t.cost;
            e.3 += t.actual_cost;
        } else {
            let n = t.resources.len() as f64;
            for a in &t.resources {
                let grp = res_by_uid
                    .get(a)
                    .map(|r| if r.group.trim().is_empty() { r.name.clone() } else { r.group.trim().to_string() })
                    .unwrap_or_else(|| crate::i18n::tr_raw("General").to_string());
                let e = map.entry(grp).or_default();
                e.0 += 1;
                e.1 += (t.work_min as f64 / 60.0) / n;
                e.2 += t.cost / n;
                e.3 += t.actual_cost / n;
            }
        }
    }
    let mut out: Vec<GroupCostRow> = map
        .into_iter()
        .map(|(group, (tasks, work_hours, total_cost, actual_cost))| GroupCostRow {
            group,
            tasks,
            work_hours,
            total_cost,
            actual_cost,
            remaining_cost: (total_cost - actual_cost).max(0.0),
        })
        .collect();
    out.sort_by(|a, b| b.total_cost.partial_cmp(&a.total_cost).unwrap_or(std::cmp::Ordering::Equal));
    out
}

fn group_cost_summary(app: &App, ui: &mut Ui) {
    let groups = compute_group_costs(&app.doc);
    let tot: f64 = groups.iter().map(|g| g.total_cost).sum();
    let act: f64 = groups.iter().map(|g| g.actual_cost).sum();
    let rem: f64 = groups.iter().map(|g| g.remaining_cost).sum();
    kpis(
        ui,
        &[
            (groups.len().to_string(), "Groups / Subcontractors"),
            (money(tot), "Total Cost"),
            (money(act), "Actual Cost"),
            (money(rem), "Remaining Cost"),
        ],
    );
    if !groups.is_empty() {
        let labels: Vec<String> = groups.iter().take(12).map(|g| g.group.clone()).collect();
        let costs: Vec<f64> = groups.iter().take(12).map(|g| g.total_cost).collect();
        let actuals: Vec<f64> = groups.iter().take(12).map(|g| g.actual_cost).collect();
        heading(ui, "Cost by Resource Group");
        bar_chart_with_tip(ui, 250.0, &labels, &[("Total Cost", BLUE, costs), ("Actual Cost", theme::GREEN, actuals)], &money_axis, &money);
    }
    heading(ui, "Cost Breakdown by Group / Subcontractor");
    let mut rows: Vec<Vec<String>> = groups
        .iter()
        .map(|g| vec![g.group.clone(), g.tasks.to_string(), format!("{:.1} hrs", g.work_hours), money(g.total_cost), money(g.actual_cost), money(g.remaining_cost)])
        .collect();
    rows.push(vec![
        tr("Total").to_string(),
        groups.iter().map(|g| g.tasks).sum::<usize>().to_string(),
        format!("{:.1} hrs", groups.iter().map(|g| g.work_hours).sum::<f64>()),
        money(tot),
        money(act),
        money(rem),
    ]);
    let headers = ["Group / Subcontractor", "Tasks", "Work", "Total Cost", "Actual Cost", "Remaining Cost"];
    copy_button(ui, "gc_copy", &headers, &rows);
    table(ui, "gc_t", &headers, &rows);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Baseline, Project, Task};

    #[test]
    fn earned_value_curves_accumulate_over_time() {
        let mut p = Project::new();
        p.tasks.clear();
        let jan = NaiveDate::from_ymd_opt(2026, 1, 5).unwrap();
        let feb = NaiveDate::from_ymd_opt(2026, 2, 2).unwrap();
        let mar = NaiveDate::from_ymd_opt(2026, 3, 2).unwrap();
        p.start = jan;

        let mut add = |name: &str, start: NaiveDate, finish: NaiveDate, cost: f64, act_cost: f64, pc: u8| {
            let mut t = Task::new(p.next_uid, name, start);
            p.next_uid += 1;
            t.start = start;
            t.finish = finish;
            t.cost = cost;
            t.actual_cost = act_cost;
            t.percent_complete = pc;
            if pc > 0 {
                t.actual_start = Some(p.calendar.day_start(start));
            }
            if pc == 100 {
                t.actual_finish = Some(p.calendar.day_end(finish));
            }
            t.set_baseline(Baseline {
                number: 0,
                start: Some(p.calendar.day_start(start)),
                finish: Some(p.calendar.day_end(finish)),
                dur_min: Some(4800),
                work_min: Some(0),
                cost: Some(cost),
            });
            p.tasks.push(t);
        };

        // Jan task: 100% done; Feb task: 50% done; Mar task: 0% done
        add("Phase 1", jan, NaiveDate::from_ymd_opt(2026, 1, 23).unwrap(), 100_000.0, 110_000.0, 100);
        add("Phase 2", feb, NaiveDate::from_ymd_opt(2026, 2, 27).unwrap(), 200_000.0, 90_000.0, 50);
        add("Phase 3", mar, NaiveDate::from_ymd_opt(2026, 3, 27).unwrap(), 300_000.0, 0.0, 0);

        let status = NaiveDate::from_ymd_opt(2026, 2, 27).unwrap();
        let ev = compute_earned_value(&p, status);

        assert_eq!(ev.months.len(), 3);
        assert_eq!(ev.pvs.len(), 3);
        assert_eq!(ev.evs.len(), 2);
        assert_eq!(ev.acs.len(), 2);
        // Jan EV & AC must only include Phase 1 (not flat total EV/AC!)
        assert!((ev.evs[0] - 100_000.0).abs() < 1e-6, "Jan EV should be 100k, got {}", ev.evs[0]);
        assert!((ev.acs[0] - 110_000.0).abs() < 1e-6, "Jan AC should be 110k, got {}", ev.acs[0]);
        // Feb EV & AC accumulate Phase 1 + 50% of Phase 2
        assert!((ev.evs[1] - 200_000.0).abs() < 1e-6, "Feb EV should be 200k, got {}", ev.evs[1]);
        assert!((ev.acs[1] - 200_000.0).abs() < 1e-6, "Feb AC should be 200k, got {}", ev.acs[1]);
        // Strictly rising over time
        assert!(ev.evs[0] < ev.evs[1]);
        assert!(ev.acs[0] < ev.acs[1]);
        assert!((ev.pvs[2] - 600_000.0).abs() < 1e-6);
    }

    #[test]
    fn line_summary_formats_thai_and_english() {
        let start = NaiveDate::from_ymd_opt(2026, 1, 5).unwrap();
        let doc = crate::templates::build_template(10, start, true).unwrap();
        let status = NaiveDate::from_ymd_opt(2026, 2, 15).unwrap();
        let th = line_summary_text(&doc, status, true);
        assert!(th.contains("รายงานสรุปโครงการ"));
        assert!(th.contains("ความคืบหน้า"));
        assert!(th.contains("สุขภาพแผนงาน"));
        assert!(th.contains("Neramit Planner"));
        let en = line_summary_text(&doc, status, false);
        assert!(en.contains("Project Summary"));
        assert!(en.contains("Progress:"));
        assert!(en.contains("Schedule Health:"));
    }
}

/// Format a concise, chat/LINE-ready weekly project summary (Thai or English).
pub fn line_summary_text(doc: &crate::model::Project, status: NaiveDate, thai: bool) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    let title = if doc.title.trim().is_empty() {
        if thai { "โครงการไม่มีชื่อ" } else { "Untitled Project" }
    } else {
        doc.title.trim()
    };
    let finish = doc.finish_date();
    let sc = crate::scurve::compute(doc, status, 0, 0);
    let diff = sc.actual_at_status - sc.plan_at_status;
    let hc = crate::health::audit(doc, status);
    let leaves: Vec<&crate::model::Task> = doc.tasks.iter().filter(|t| !t.is_summary).collect();
    let done = leaves.iter().filter(|t| t.percent_complete >= 100).count();
    let total_cost: f64 = leaves.iter().map(|t| t.cost).sum();
    let fmt_d = |d: NaiveDate| d.format("%d/%m/%Y").to_string();
    let fmt_m = |v: f64| crate::util::fmt_money(v);

    if thai {
        let _ = writeln!(out, "📋 รายงานสรุปโครงการ: {title}");
        let _ = writeln!(out, "📅 ณ วันที่: {} | แผนงาน: {} - {}", fmt_d(status), fmt_d(doc.start), fmt_d(finish));
        let _ = writeln!(out, "📊 ความคืบหน้า: จริง {:.1}% / แผน {:.1}% ({:+.1}%)", sc.actual_at_status, sc.plan_at_status, diff);
        let _ = writeln!(out, "🩺 สุขภาพแผนงาน: {}/100 | งานเสร็จ {}/{} รายการ", hc.score, done, leaves.len());
        if total_cost > 0.0 {
            let _ = writeln!(out, "💰 งบประมาณรวม: {}", fmt_m(total_cost));
        }
    } else {
        let _ = writeln!(out, "📋 Project Summary: {title}");
        let _ = writeln!(out, "📅 Status Date: {} | Schedule: {} - {}", fmt_d(status), fmt_d(doc.start), fmt_d(finish));
        let _ = writeln!(out, "📊 Progress: Actual {:.1}% / Plan {:.1}% ({:+.1}%)", sc.actual_at_status, sc.plan_at_status, diff);
        let _ = writeln!(out, "🩺 Schedule Health: {}/100 | Completed {}/{} tasks", hc.score, done, leaves.len());
        if total_cost > 0.0 {
            let _ = writeln!(out, "💰 Total Budget: {}", fmt_m(total_cost));
        }
    }

    let late: Vec<&crate::model::Task> = leaves.iter().copied().filter(|t| t.percent_complete < 100 && t.finish < status).collect();
    if !late.is_empty() {
        let _ = writeln!(
            out,
            "{}",
            if thai { format!("⚠️ งานล่าช้า ({} รายการ):", late.len()) } else { format!("⚠️ Late Tasks ({}):", late.len()) }
        );
        for t in late.iter().take(5) {
            let _ = writeln!(out, "  • {} ({}%, {})", t.name.trim(), t.percent_complete, fmt_d(t.finish));
        }
        if late.len() > 5 {
            let _ = writeln!(out, "  ... +{}", late.len() - 5);
        }
    }

    let horizon = status + chrono::Duration::days(14);
    let upcoming: Vec<&crate::model::Task> = leaves
        .iter()
        .copied()
        .filter(|t| t.percent_complete < 100 && t.start <= horizon && t.finish >= status)
        .collect();
    if !upcoming.is_empty() {
        let _ = writeln!(
            out,
            "{}",
            if thai { "🎯 งานสำคัญ 14 วันข้างหน้า:" } else { "🎯 Next 14-Day Lookahead:" }
        );
        for t in upcoming.iter().take(5) {
            let _ = writeln!(out, "  • {} ({} - {})", t.name.trim(), fmt_d(t.start), fmt_d(t.finish));
        }
    }

    if !doc.payments.items.is_empty() {
        let sched = crate::payments::schedule(doc, status);
        let paid_cnt = sched.rows.iter().filter(|r| matches!(r.status, crate::payments::Status::Paid)).count();
        if thai {
            let _ = writeln!(out, "💳 งวดเงิน: รับแล้ว {}/{} งวด ({})", paid_cnt, sched.rows.len(), fmt_m(sched.paid_net));
        } else {
            let _ = writeln!(out, "💳 Payments: {}/{} paid ({})", paid_cnt, sched.rows.len(), fmt_m(sched.paid_net));
        }
    }

    let high_risks = doc.risks.iter().filter(|r| r.status == crate::model::RiskStatus::Open && r.score() >= 12).count();
    if high_risks > 0 {
        if thai {
            let _ = writeln!(out, "🚨 ความเสี่ยงสูงที่เปิดอยู่: {} รายการ", high_risks);
        } else {
            let _ = writeln!(out, "🚨 Open High Risks: {}", high_risks);
        }
    }

    let rain = doc.total_rain_delay_hours();
    if rain > 0.0 {
        if thai {
            let _ = writeln!(out, "🌧️ ฝนตก/หยุดงานสะสม: {:.1} ชม. ({} วัน)", rain, doc.site_logs.len());
        } else {
            let _ = writeln!(out, "🌧️ Rain Delay Logged: {:.1} h ({} days)", rain, doc.site_logs.len());
        }
    }

    let _ = write!(out, "— Neramit Planner {}", env!("CARGO_PKG_VERSION"));
    out
}

/// Line of Balance (LOB) / Location-Based Schedule view: plots each WBS Phase/Location along the
/// vertical axis against calendar time on the horizontal axis, showing progression slopes and overlaps.
fn line_of_balance(app: &App, ui: &mut Ui) -> Option<u32> {
    let status = app.status_instant().date();
    let summaries: Vec<(usize, &crate::model::Task)> = app
        .doc
        .tasks
        .iter()
        .enumerate()
        .filter(|(_, t)| t.active && t.is_summary && t.outline_level == 1)
        .collect();
    let phases: Vec<(u32, String, NaiveDate, NaiveDate, u8, bool)> = if !summaries.is_empty() {
        summaries
            .iter()
            .map(|(_, t)| (t.uid, t.name.clone(), t.start, t.finish, t.percent_complete, t.critical))
            .collect()
    } else {
        app.doc
            .tasks
            .iter()
            .filter(|t| t.active && !t.is_summary)
            .take(16)
            .map(|t| (t.uid, t.name.clone(), t.start, t.finish, t.percent_complete, t.critical))
            .collect()
    };
    if phases.is_empty() {
        note(ui, "There is nothing to show.");
        return None;
    }

    let min_d = phases.iter().map(|p| p.2).min().unwrap_or(app.doc.start);
    let max_d = phases.iter().map(|p| p.3).max().unwrap_or(min_d).max(min_d + chrono::Duration::days(1));
    let span_days = (max_d - min_d).num_days().max(1) as f32;

    heading(ui, "Phase / Location Progression (Time vs. Location)");
    let chart_h = (phases.len() as f32 * 34.0 + 48.0).clamp(180.0, 440.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width().min(920.0).max(460.0), chart_h), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 4.0, theme::card_bg());
    let left_m = 175.0_f32;
    let right_m = 20.0_f32;
    let top_m = 16.0_f32;
    let bot_m = 28.0_f32;
    let plot = Rect::from_min_max(egui::pos2(rect.left() + left_m, rect.top() + top_m), egui::pos2(rect.right() - right_m, rect.bottom() - bot_m));
    p.rect_stroke(plot, 0.0, Stroke::new(1.0, Color32::from_rgb(0xC8, 0xD0, 0xD8)), egui::StrokeKind::Inside);

    let x_of = |d: NaiveDate| -> f32 {
        let f = ((d - min_d).num_days() as f32 / span_days).clamp(0.0, 1.0);
        plot.left() + f * plot.width()
    };
    // Status date vertical line
    if status >= min_d && status <= max_d {
        let sx = x_of(status);
        p.line_segment([egui::pos2(sx, plot.top()), egui::pos2(sx, plot.bottom())], Stroke::new(1.5, ORANGE));
    }
    // Date axis labels (5 ticks)
    for k in 0..=4 {
        let d = min_d + chrono::Duration::days(((span_days * k as f32 / 4.0).round()) as i64);
        let x = x_of(d);
        p.line_segment([egui::pos2(x, plot.top()), egui::pos2(x, plot.bottom())], Stroke::new(0.5, Color32::from_rgba_unmultiplied(140, 140, 140, 60)));
        p.text(egui::pos2(x, plot.bottom() + 12.0), Align2::CENTER_CENTER, d.format("%d/%m").to_string(), FontId::proportional(10.5), theme::text_dim());
    }

    let n = phases.len();
    let row_h = plot.height() / n.max(1) as f32;
    let hover_pos = resp.hover_pos();
    let mut tip: Option<String> = None;
    for (idx, (_, name, s, f, pct_done, crit)) in phases.iter().enumerate() {
        // LOB plots location/phase bottom-to-top (Phase 1 at bottom -> Final phase at top)
        let y_bot = plot.bottom() - idx as f32 * row_h - 4.0;
        let y_top = (plot.bottom() - (idx + 1) as f32 * row_h + 4.0).min(y_bot - 6.0);
        let x0 = x_of(*s);
        let x1 = x_of(*f).max(x0 + 6.0);
        let col = if *pct_done >= 100 {
            theme::GREEN
        } else if *crit || (*f < status && *pct_done < 100) {
            Color32::from_rgb(0xC4, 0x31, 0x4B)
        } else {
            BLUE
        };
        // Sloped LOB band (start at bottom of band -> finish at top of band)
        p.line_segment([egui::pos2(x0, y_bot), egui::pos2(x1, y_top)], Stroke::new(4.0, col));
        p.circle_filled(egui::pos2(x0, y_bot), 3.5, col);
        p.circle_filled(egui::pos2(x1, y_top), 3.5, col);
        let lbl_rect = Rect::from_min_max(egui::pos2(rect.left() + 6.0, y_top), egui::pos2(plot.left() - 6.0, y_bot));
        p.with_clip_rect(lbl_rect).text(
            egui::pos2(plot.left() - 8.0, (y_top + y_bot) * 0.5),
            Align2::RIGHT_CENTER,
            crate::thai::shape(name).to_string(),
            FontId::proportional(11.0),
            theme::text_color(),
        );
        if let Some(hp) = hover_pos {
            let hit = Rect::from_min_max(egui::pos2(x0 - 6.0, y_top - 4.0), egui::pos2(x1 + 6.0, y_bot + 4.0));
            if hit.contains(hp) {
                tip = Some(format!("{}\n{} - {} ({}%)", name.trim(), app.fmt_date(*s), app.fmt_date(*f), pct_done));
            }
        }
    }
    if let Some(t) = tip {
        egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), egui::Id::unique("lob_tip"), egui::PopupAnchor::Pointer).show(|ui| {
            ui.label(crate::thai::shape(&t).to_string());
        });
    }

    let rows: Vec<Vec<String>> = phases
        .iter()
        .map(|(_, name, s, f, pct_done, _)| {
            let days = (*f - *s).num_days().max(1);
            vec![name.clone(), app.fmt_date(*s), app.fmt_date(*f), format!("{days} d"), format!("{pct_done}%")]
        })
        .collect();
    let uids: Vec<Option<u32>> = phases.iter().map(|p| Some(p.0)).collect();
    let headers = ["Phase / Location", "Start", "Finish", "Span", "% Complete"];
    copy_button(ui, "lob_copy", &headers, &rows);
    task_table(ui, "lob_tbl", &headers, &rows, &uids)
}


