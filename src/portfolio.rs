//! Multi-Project Portfolio Roll-up Dashboard (รวมหลายไซต์งาน/หลายโครงการในหน้าเดียว + Export HTML).

use crate::app::App;
use crate::i18n::tr;
use crate::model::{Project, RiskStatus};
use crate::theme;
use chrono::NaiveDate;
use eframe::egui::{self, Color32, RichText};
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct ProjectSummaryRow {
    pub path: Option<PathBuf>,
    pub title: String,
    pub start: NaiveDate,
    pub finish: NaiveDate,
    pub plan_pct: f64,
    pub actual_pct: f64,
    pub health_score: u8,
    pub contract_value: f64,
    pub paid_net: f64,
    pub late_tasks: usize,
    pub high_risks: usize,
    pub rain_hours: f64,
}

#[derive(Clone, Debug, Default)]
pub struct PortfolioState {
    pub rows: Vec<ProjectSummaryRow>,
    pub error: Option<String>,
}

pub fn summarize_project(doc: &Project, path: Option<PathBuf>, status: NaiveDate) -> ProjectSummaryRow {
    let title = if doc.title.trim().is_empty() {
        path.as_ref()
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Untitled Project".to_string())
    } else {
        doc.title.trim().to_string()
    };
    let sc = crate::scurve::compute(doc, status, 0, 0);
    let hc = crate::health::audit(doc, status);
    let pay = crate::payments::schedule(doc, status);
    let late_tasks = doc.tasks.iter().filter(|t| t.active && !t.is_summary && t.percent_complete < 100 && t.finish < status).count();
    let high_risks = doc.risks.iter().filter(|r| r.status == RiskStatus::Open && r.score() >= 12).count();
    ProjectSummaryRow {
        path,
        title,
        start: doc.start,
        finish: doc.finish_date(),
        plan_pct: sc.plan_at_status,
        actual_pct: sc.actual_at_status,
        health_score: hc.score,
        contract_value: pay.contract,
        paid_net: pay.paid_net,
        late_tasks,
        high_risks,
        rain_hours: doc.total_rain_delay_hours(),
    }
}

pub fn open(app: &mut App) {
    let status = app.status_instant().date();
    let mut rows = Vec::new();
    if !app.doc.tasks.is_empty() {
        rows.push(summarize_project(&app.doc, app.path.clone(), status));
    }
    app.dialog = Some(crate::dialogs::Dialog::Portfolio(PortfolioState { rows, error: None }));
}

fn html_esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn export_portfolio_html(rows: &[ProjectSummaryRow], thai: bool) -> String {
    let total_val: f64 = rows.iter().map(|r| r.contract_value).sum();
    let total_paid: f64 = rows.iter().map(|r| r.paid_net).sum();
    let total_late: usize = rows.iter().map(|r| r.late_tasks).sum();
    let total_risks: usize = rows.iter().map(|r| r.high_risks).sum();
    let w_actual: f64 = if total_val > 0.0 {
        rows.iter().map(|r| r.actual_pct * r.contract_value).sum::<f64>() / total_val
    } else if !rows.is_empty() {
        rows.iter().map(|r| r.actual_pct).sum::<f64>() / rows.len() as f64
    } else {
        0.0
    };
    let mut body = String::new();
    for r in rows {
        let diff = r.actual_pct - r.plan_pct;
        let badge = if r.late_tasks > 0 || diff < -10.0 {
            "<span class='b bad'>At Risk</span>"
        } else if diff < -3.0 || r.high_risks > 0 {
            "<span class='b warn'>Watch</span>"
        } else {
            "<span class='b ok'>On Track</span>"
        };
        body.push_str(&format!(
            "<tr><td><strong>{}</strong></td><td>{} - {}</td><td>{:.1}%</td><td>{:.1}%</td><td>{:+.1}%</td><td>{}/100</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
            html_esc(&r.title),
            r.start.format("%d/%m/%Y"),
            r.finish.format("%d/%m/%Y"),
            r.plan_pct,
            r.actual_pct,
            diff,
            r.health_score,
            crate::util::fmt_money(r.contract_value),
            r.late_tasks,
            r.high_risks,
            badge
        ));
    }
    let heading = if thai { "แดชบอร์ดรวมหลายโครงการ (Executive Portfolio)" } else { "Executive Multi-Project Portfolio Dashboard" };
    format!(
        r#"<!doctype html><html lang="{lang}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{heading}</title><style>
body{{font-family:'Leelawadee UI','Segoe UI',system-ui,sans-serif;margin:0;background:#f4f6f8;color:#1f2937}}
header{{background:#1b5e20;color:#fff;padding:18px 24px}}
main{{max-width:1200px;margin:18px auto;padding:0 16px}}
.kpis{{display:grid;grid-template-columns:repeat(auto-fit,minmax(200px,1fr));gap:12px;margin-bottom:18px}}
.k{{background:#fff;padding:14px;border-radius:8px;box-shadow:0 1px 3px rgba(0,0,0,.08)}}
.k .v{{font-size:22px;font-weight:700;color:#1b5e20}}
.k .l{{font-size:12px;color:#6b7280}}
table{{width:100%;border-collapse:collapse;background:#fff;border-radius:8px;overflow:hidden;box-shadow:0 1px 3px rgba(0,0,0,.08)}}
th,td{{padding:10px 12px;border-bottom:1px solid #e5e7eb;font-size:13px;text-align:left}}
th{{background:#f9fafb}}
.b{{padding:3px 8px;border-radius:12px;font-size:11px;font-weight:600}}
.ok{{background:#dcfce7;color:#166534}}.warn{{background:#fef3c7;color:#92400e}}.bad{{background:#fee2e2;color:#991b1b}}
</style></head><body><header><h1>📊 {heading}</h1></header><main>
<div class="kpis">
  <div class="k"><div class="l">Projects</div><div class="v">{}</div></div>
  <div class="k"><div class="l">Total Contract Value</div><div class="v">{}</div></div>
  <div class="k"><div class="l">Weighted Progress</div><div class="v">{:.1}%</div></div>
  <div class="k"><div class="l">Total Received (Net)</div><div class="v">{}</div></div>
  <div class="k"><div class="l">Late Tasks / High Risks</div><div class="v">{} / {}</div></div>
</div>
<table><thead><tr><th>Project</th><th>Schedule</th><th>Plan %</th><th>Actual %</th><th>Var</th><th>Health</th><th>Contract</th><th>Late</th><th>Risks</th><th>Status</th></tr></thead>
<tbody>{body}</tbody></table>
</main></body></html>"#,
        rows.len(),
        crate::util::fmt_money(total_val),
        w_actual,
        crate::util::fmt_money(total_paid),
        total_late,
        total_risks,
        lang = if thai { "th" } else { "en" },
    )
}

pub fn dialog(app: &mut App, ctx: &egui::Context, st: &mut PortfolioState) -> Option<bool> {
    let mut done = None;
    let status = app.status_instant().date();
    crate::theme::modal(egui::Id::unique("portfolio_dlg")).show(ctx, |ui| {
        crate::theme::dialog_spacing(ui);
        ui.set_width(940.0);
        ui.label(RichText::new(tr("Multi-Project Portfolio Dashboard")).strong().size(15.0));
        ui.add_space(6.0);

        let total_val: f64 = st.rows.iter().map(|r| r.contract_value).sum();
        let total_paid: f64 = st.rows.iter().map(|r| r.paid_net).sum();
        let total_late: usize = st.rows.iter().map(|r| r.late_tasks).sum();
        let total_risks: usize = st.rows.iter().map(|r| r.high_risks).sum();
        let w_actual: f64 = if total_val > 0.0 {
            st.rows.iter().map(|r| r.actual_pct * r.contract_value).sum::<f64>() / total_val
        } else if !st.rows.is_empty() {
            st.rows.iter().map(|r| r.actual_pct).sum::<f64>() / st.rows.len() as f64
        } else {
            0.0
        };

        ui.label(
            RichText::new(format!(
                "{}: {}   |   {}: {}   |   {}: {:.1}%   |   {}: {}   |   Late: {} / Risks: {}",
                tr("Projects"),
                st.rows.len(),
                tr("Contract value"),
                crate::util::fmt_money(total_val),
                tr("Actual"),
                w_actual,
                tr("Received (net)"),
                crate::util::fmt_money(total_paid),
                total_late,
                total_risks
            ))
            .strong()
            .color(theme::accent()),
        );
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            if ui.button(tr("+ Add Project Files...")).clicked() {
                if let Some(files) = rfd::FileDialog::new()
                    .set_title(tr("Add Projects to Portfolio").to_string())
                    .add_filter("Project (*.neramit; *.mpp; *.xml)", &["neramit", "mpp", "xml"])
                    .pick_files()
                {
                    st.error = None;
                    for f in files {
                        match crate::fileio::load(&f) {
                            Ok(doc) => st.rows.push(summarize_project(&doc, Some(f), status)),
                            Err(e) => st.error = Some(format!("{}: {e}", f.display())),
                        }
                    }
                }
            }
            if !st.rows.is_empty() && ui.button(tr("Export Portfolio HTML")).clicked() {
                if let Some(p) = rfd::FileDialog::new()
                    .set_title(tr("Export Portfolio HTML").to_string())
                    .add_filter("HTML", &["html"])
                    .set_file_name("portfolio-dashboard.html")
                    .save_file()
                {
                    let html = export_portfolio_html(&st.rows, crate::i18n::is_thai());
                    match std::fs::write(&p, html) {
                        Ok(_) => app.status = format!("{}: {}", tr("Export Portfolio HTML"), p.display()),
                        Err(e) => st.error = Some(e.to_string()),
                    }
                }
            }
        });
        ui.add_space(4.0);

        let mut remove = None;
        egui::ScrollArea::vertical().id_salt("pf_scroll").max_height(320.0).auto_shrink([false, true]).show(ui, |ui| {
            if st.rows.is_empty() {
                ui.label(RichText::new(tr("Add project files above to view a consolidated executive portfolio.")).color(theme::text_dim()));
                return;
            }
            egui::Grid::new("pf_grid").striped(true).num_columns(9).spacing([10.0, 4.0]).show(ui, |ui| {
                for h in ["Project", "Finish", "Plan %", "Actual %", "Health", "Contract", "Late", "Risks", ""] {
                    ui.label(RichText::new(tr(h)).strong());
                }
                ui.end_row();
                for (k, r) in st.rows.iter().enumerate() {
                    ui.label(crate::thai::shape(&r.title).to_string());
                    ui.label(r.finish.format("%d/%m/%Y").to_string());
                    ui.label(format!("{:.1}%", r.plan_pct));
                    let var = r.actual_pct - r.plan_pct;
                    let col = if var < -5.0 { Color32::from_rgb(0xC4, 0x31, 0x4B) } else { theme::accent() };
                    ui.label(RichText::new(format!("{:.1}% ({:+.1}%)", r.actual_pct, var)).color(col));
                    ui.label(format!("{}/100", r.health_score));
                    ui.label(crate::util::fmt_money(r.contract_value));
                    ui.label(r.late_tasks.to_string());
                    ui.label(r.high_risks.to_string());
                    if ui.small_button("×").clicked() {
                        remove = Some(k);
                    }
                    ui.end_row();
                }
            });
        });
        if let Some(k) = remove {
            st.rows.remove(k);
        }
        crate::dialogs::error_line(ui, &st.error);
        ui.add_space(6.0);
        if ui.button(tr("Close")).clicked() {
            done = Some(false);
        }
    });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        done = Some(false);
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portfolio_rolls_up_multiple_projects_and_exports_html() {
        let start = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
        let p1 = crate::templates::build_template(10, start, true).unwrap();
        let p2 = crate::templates::build_template(11, start, true).unwrap();
        let status = NaiveDate::from_ymd_opt(2026, 7, 15).unwrap();
        let rows = vec![summarize_project(&p1, None, status), summarize_project(&p2, None, status)];
        assert_eq!(rows.len(), 2);
        assert!(rows[0].contract_value > 0.0 && rows[1].contract_value > 0.0);
        let html = export_portfolio_html(&rows, true);
        assert!(html.contains("Executive Portfolio"));
        assert!(html.contains(&rows[0].title));
        assert!(html.contains(&rows[1].title));
    }
}
