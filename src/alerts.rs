//! Status-bar Alert Center dialog (late tasks, missed/upcoming deadlines, ready-to-bill
//! installments, high open risks, and overallocated resources).

use crate::app::App;
use crate::i18n::{tr, trf};
use crate::theme;
use eframe::egui::{self, RichText, Vec2};

/// Render the Alert Center modal. Returns `true` when the dialog should close.
pub fn dialog(app: &mut App, ctx: &egui::Context) -> bool {
    let status = app.status_instant().date();
    let soon = status + chrono::Duration::days(7);
    let late_tasks: Vec<(u32, String, String)> = app
        .doc
        .tasks
        .iter()
        .filter(|t| !t.is_summary && t.active && t.percent_complete < 100 && t.finish < status)
        .map(|t| (t.uid, t.name.clone(), format!("{} ({}%)", app.fmt_finish(t.finish), t.percent_complete)))
        .collect();
    let deadline_tasks: Vec<(u32, String, String)> = app
        .doc
        .tasks
        .iter()
        .filter(|t| !t.is_summary && t.active && t.percent_complete < 100 && t.deadline.is_some_and(|dl| dl <= soon || t.finish > dl))
        .map(|t| (t.uid, t.name.clone(), app.fmt_date(t.deadline.unwrap())))
        .collect();
    let pay = crate::payments::schedule(&app.doc, status);
    let due_pays: Vec<(String, f64)> = pay.rows.iter().filter(|r| r.status == crate::payments::Status::Due).map(|r| (r.name.clone(), r.net)).collect();
    let high_risks: Vec<(Option<u32>, String, u8)> = app
        .doc
        .risks
        .iter()
        .filter(|r| r.status == crate::model::RiskStatus::Open && r.score() >= 15)
        .map(|r| (r.task_uid, r.title.clone(), r.score()))
        .collect();
    let over_res: Vec<String> = app.doc.resources.iter().filter(|r| r.overallocated).map(|r| r.name.clone()).collect();

    let mut close = false;
    let mut jump: Option<u32> = None;
    let mut open_report: Option<crate::reports::ReportKind> = None;
    crate::theme::modal(egui::Id::unique("alerts_center")).show(ctx, |ui| {
        crate::theme::dialog_spacing(ui);
        ui.set_width(540.0);
        ui.label(RichText::new(tr("Alert Center")).strong().size(15.0));
        ui.add_space(6.0);
        egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
            if late_tasks.is_empty() && deadline_tasks.is_empty() && due_pays.is_empty() && high_risks.is_empty() && over_res.is_empty() {
                ui.label(RichText::new(tr("Everything looks on track! No active alerts.")).color(theme::accent()));
            }
            if !late_tasks.is_empty() {
                ui.label(RichText::new(trf("Late Tasks ({})", &[&late_tasks.len().to_string()])).strong().color(egui::Color32::from_rgb(0xC4, 0x31, 0x4B)));
                for (u, name, info) in late_tasks.iter().take(20) {
                    ui.horizontal(|ui| {
                        if ui.link(crate::thai::shape(name).to_string()).clicked() {
                            jump = Some(*u);
                        }
                        ui.label(RichText::new(info).small().color(theme::text_dim()));
                    });
                }
                ui.add_space(6.0);
            }
            if !deadline_tasks.is_empty() {
                ui.label(RichText::new(trf("Upcoming / Missed Deadlines ({})", &[&deadline_tasks.len().to_string()])).strong().color(egui::Color32::from_rgb(0xC9, 0x7A, 0x00)));
                for (u, name, dl) in deadline_tasks.iter().take(20) {
                    ui.horizontal(|ui| {
                        if ui.link(crate::thai::shape(name).to_string()).clicked() {
                            jump = Some(*u);
                        }
                        ui.label(RichText::new(dl).small().color(theme::text_dim()));
                    });
                }
                ui.add_space(6.0);
            }
            if !due_pays.is_empty() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(trf("Ready-to-Bill Installments ({})", &[&due_pays.len().to_string()])).strong().color(theme::accent()));
                    if ui.small_button(tr("Open Payment Report")).clicked() {
                        open_report = Some(crate::reports::ReportKind::Payments);
                    }
                });
                for (name, net) in &due_pays {
                    ui.label(format!("• {} — {}", crate::thai::shape(name), crate::util::fmt_money(*net)));
                }
                ui.add_space(6.0);
            }
            if !high_risks.is_empty() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(trf("High Open Risks ({})", &[&high_risks.len().to_string()])).strong().color(egui::Color32::from_rgb(0xC4, 0x31, 0x4B)));
                    if ui.small_button(tr("Open Risk Register")).clicked() {
                        open_report = Some(crate::reports::ReportKind::RiskRegister);
                    }
                });
                for (u, title, sc) in &high_risks {
                    ui.horizontal(|ui| {
                        let txt = format!("[{sc}] {}", crate::thai::shape(title));
                        if let Some(uid) = u {
                            if ui.link(txt).clicked() {
                                jump = Some(*uid);
                            }
                        } else {
                            ui.label(txt);
                        }
                    });
                }
                ui.add_space(6.0);
            }
            if !over_res.is_empty() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(trf("Overallocated Resources ({})", &[&over_res.len().to_string()])).strong().color(egui::Color32::from_rgb(0xC9, 0x7A, 0x00)));
                    if ui.small_button(tr("Open Resource Report")).clicked() {
                        open_report = Some(crate::reports::ReportKind::OverallocatedResources);
                    }
                });
                for name in &over_res {
                    ui.label(format!("• {}", crate::thai::shape(name)));
                }
            }
        });
        ui.add_space(10.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add(egui::Button::new(tr("Close")).min_size(Vec2::new(76.0, 26.0))).clicked() {
                close = true;
            }
        });
    });

    if let Some(u) = jump {
        app.jump_to_task_uid(u);
        true
    } else if let Some(rk) = open_report {
        app.backstage = None;
        app.view = crate::app::View::Report;
        app.report = rk;
        true
    } else {
        close || ctx.input(|i| i.key_pressed(egui::Key::Escape))
    }
}
