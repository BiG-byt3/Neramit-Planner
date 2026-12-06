//! Save As PDF and Excel.
//!
//! * PDF: the Gantt Chart view as printed — table (ID, Task Name, Duration, Start,
//!   Finish) on the left, timescale and bars on the right, fitted to the page width, paginated by rows,
//!   with header and "Page n of m" footer. Written directly (PDF 1.4) with the bundled Noto fonts
//!   embedded as subsetted CID TrueType fonts, so Thai prints exactly as on screen and copies as text.
//! * Excel: an .xlsx workbook with the task list (real dates, numbers, outline indent) and the
//!   resource sheet, written with rust_xlsxwriter.

use crate::app::{App, TCol};
use crate::gantt::{tiers, unit_label, unit_next, unit_start, Unit};
use crate::i18n::{tr, tr_raw, trf};
use crate::locale::Locale;
use crate::model::{LinkType, Project};
use chrono::{Datelike, Duration, NaiveDate};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::Path;

// ====================================================================== data

pub struct ExportRow {
    pub id: usize,
    pub level: u8,
    pub name: String,
    pub summary: bool,
    pub milestone: bool,
    pub critical: bool,
    pub manual: bool,
    pub active: bool,
    pub percent: u8,
    pub duration: String,
    pub start: NaiveDate,
    pub finish: NaiveDate,
    pub start_text: String,
    pub finish_text: String,
    pub bar_date: String,
    pub predecessors: String,
    pub resources: String,
    pub cost: f64,
    pub fixed_cost: f64,
    pub actual_cost: f64,
    pub baseline_start: Option<NaiveDate>,
    pub baseline_finish: Option<NaiveDate>,
    pub baseline_cost: Option<f64>,
    pub cost_variance: f64,
    pub notes: String,
    pub wbs: String,
    pub mode: String,
    pub constraint: String,
    pub deadline: Option<NaiveDate>,
    pub priority: u16,
    pub total_slack: String,
    /// (row index of the predecessor in `rows`, link type)
    pub links: Vec<(usize, LinkType)>,
}

pub struct ExportResource {
    pub id: usize,
    pub name: String,
    pub rtype: String,
    pub initials: String,
    pub group: String,
    pub max_units: f64,
    pub std_rate: f64,
    pub ovt_rate: f64,
    pub cost_per_use: f64,
}

pub struct ExportPayments {
    pub advance_pct: f64,
    pub retention_pct: f64,
    pub project_start: NaiveDate,
    pub schedule: crate::payments::Schedule,
}

pub struct ExportData {
    pub title: String,
    pub start: NaiveDate,
    pub finish: NaiveDate,
    pub status_date: NaiveDate,
    pub rows: Vec<ExportRow>,
    pub resources: Vec<ExportResource>,
    pub scurve: Option<crate::scurve::SCurve>,
    pub payments: Option<ExportPayments>,
    pub cash_flow: Option<crate::reports::CashFlowData>,
    pub risks: Vec<(String, String, u8, u8, u8, String, String, String, String)>,
    pub group_costs: Vec<crate::reports::GroupCostRow>,
    pub loc: Locale,
    pub show_critical: bool,
    pub calendar: crate::model::Calendar,
    pub printed: String,
    pub start_text: String,
    pub finish_text: String,
    /// page size in points (width, height)
    pub page_w: f32,
    pub page_h: f32,
    /// second header line: company, project manager, status date (empty: none)
    pub subtitle: String,
    /// signature boxes (Prepared by / Checked by / Approved by) at the end of the last page
    pub signoff: bool,
}

impl ExportData {
    pub fn build(doc: &Project, rows: &[usize], app: &App) -> ExportData {
        let pos: HashMap<u32, usize> = rows.iter().enumerate().map(|(k, &i)| (doc.tasks[i].uid, k)).collect();
        let numbers = doc.outline_numbers();
        let out_rows = rows
            .iter()
            .map(|&i| {
                let t = &doc.tasks[i];
                let b0 = t.baseline(0);
                let bcost = b0.and_then(|b| b.cost);
                ExportRow {
                    id: i + 1,
                    level: t.outline_level,
                    name: t.name.clone(),
                    summary: t.is_summary,
                    milestone: t.is_milestone(),
                    critical: t.critical,
                    manual: t.manual,
                    active: t.active,
                    percent: t.percent_complete,
                    duration: app.task_duration_text(t),
                    start: t.start,
                    finish: t.finish,
                    start_text: app.fmt_date(t.start),
                    finish_text: app.fmt_finish(t.finish),
                    bar_date: app.fmt_bar_date(t.start),
                    predecessors: app.cell_text(i, TCol::Predecessors),
                    resources: doc.resource_names(t),
                    cost: t.cost,
                    fixed_cost: t.fixed_cost,
                    actual_cost: t.actual_cost,
                    baseline_start: b0.and_then(|b| b.start).map(|d| d.date()),
                    baseline_finish: b0.and_then(|b| b.finish).map(|d| d.date()),
                    baseline_cost: bcost,
                    cost_variance: t.cost - bcost.unwrap_or(0.0),
                    notes: t.notes.clone(),
                    wbs: if t.wbs.is_empty() { numbers[i].clone() } else { t.wbs.clone() },
                    mode: tr_raw(if t.manual { "Manually Scheduled" } else { "Auto Scheduled" }).to_string(),
                    constraint: tr_raw(t.constraint_type.label()).to_string(),
                    deadline: t.deadline,
                    priority: t.priority,
                    total_slack: crate::fileio::format_duration(t.total_slack),
                    links: t.predecessors.iter().filter_map(|l| pos.get(&l.pred_uid).map(|&k| (k, l.kind))).collect(),
                }
            })
            .collect();
        let resources = doc
            .resources
            .iter()
            .enumerate()
            .map(|(k, r)| ExportResource {
                id: k + 1,
                name: r.name.clone(),
                rtype: tr_raw(r.rtype.label()).to_string(),
                initials: r.initials.clone(),
                group: r.group.clone(),
                max_units: r.max_units,
                std_rate: r.std_rate,
                ovt_rate: r.ovt_rate,
                cost_per_use: r.cost_per_use,
            })
            .collect();
        let title = if !doc.title.is_empty() {
            doc.title.clone()
        } else {
            app.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Project1".into())
        };
        let start = doc.tasks.iter().map(|t| t.start).min().unwrap_or(doc.start).min(doc.start);
        let finish = doc.finish_date().max(start);
        let today = chrono::Local::now().date_naive();
        let status_date = doc.status_date.unwrap_or(today);
        let scurve = doc.tasks.iter().any(|t| !t.is_summary && t.active).then(|| crate::scurve::compute(doc, status_date, 0, 0));
        let payments = (!doc.payments.items.is_empty()).then(|| ExportPayments {
            advance_pct: doc.payments.advance_pct,
            retention_pct: doc.payments.retention_pct,
            project_start: doc.start,
            schedule: crate::payments::schedule(doc, status_date),
        });
        let cash_flow = (!doc.tasks.is_empty()).then(|| crate::reports::compute_cash_flow(doc, status_date));
        let risks = doc
            .risks
            .iter()
            .map(|r| {
                let tn = r.task_uid.and_then(|u| doc.index_of_uid(u)).map(|i| doc.tasks[i].name.clone()).unwrap_or_default();
                (r.title.clone(), r.category.clone(), r.probability, r.impact, r.score(), tr_raw(r.status.label()).to_string(), r.owner.clone(), tn, r.mitigation.clone())
            })
            .collect();
        let group_costs = crate::reports::compute_group_costs(doc);
        let mut sub: Vec<String> = Vec::new();
        if !doc.company.trim().is_empty() {
            sub.push(doc.company.trim().to_string());
        }
        if !doc.manager.trim().is_empty() {
            sub.push(format!("{} {}", tr("Manager:"), doc.manager.trim()));
        }
        if let Some(sd) = doc.status_date {
            sub.push(crate::i18n::trf("Status as of {}", &[&app.loc.long_date(sd)]));
        }
        ExportData {
            title,
            start,
            finish,
            status_date,
            rows: out_rows,
            resources,
            scurve,
            payments,
            cash_flow,
            risks,
            group_costs,
            loc: app.loc.clone(),
            show_critical: doc.formatting.show_critical,
            calendar: doc.calendar.clone(),
            printed: app.loc.long_date(today),
            start_text: app.fmt_date(start),
            finish_text: app.fmt_finish(finish),
            page_w: A4.0,
            page_h: A4.1,
            subtitle: sub.join("   ·   "),
            signoff: app.print.signoff,
        }
    }
}

// ====================================================================== Excel

/// Excel worksheet names cannot exceed 31 characters or contain `\ / ? * [ ] :`.
fn excel_sheet_name(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| match c {
            '/' | '\\' => '-',
            '?' | '*' | '[' | ']' | ':' => ' ',
            _ => c,
        })
        .collect();
    cleaned.chars().take(31).collect()
}

pub fn write_xlsx(path: &Path, d: &ExportData) -> Result<(), String> {
    xlsx(path, d).map_err(|e| format!("Cannot write the Excel workbook: {e}"))
}

fn xlsx(path: &Path, d: &ExportData) -> Result<(), rust_xlsxwriter::XlsxError> {
    use rust_xlsxwriter::{Color, DocProperties, ExcelDateTime, Format, FormatAlign, FormatBorder, Workbook};
    let mut wb = Workbook::new();
    wb.set_properties(&DocProperties::new().set_title(d.title.clone()).set_comment("Exported by Neramit Planner"));
    // Calibri has no Thai glyphs (Excel falls back to a mismatched face); Leelawadee UI ships
    // with Windows and Office and suits both scripts at 11 pt
    let is_thai = |s: &str| s.chars().any(|c| ('\u{0E00}'..='\u{0E7F}').contains(&c));
    let thai = is_thai(&d.title) || d.rows.iter().any(|r| is_thai(&r.name)) || d.resources.iter().any(|r| is_thai(&r.name)) || crate::i18n::is_thai();
    let font = if thai { "Leelawadee UI" } else { "Calibri" };
    let base = Format::new().set_font_name(font).set_font_size(11);
    let header = base.clone().set_bold().set_font_color(Color::White).set_background_color(Color::RGB(0x31752F)).set_border(FormatBorder::Thin).set_border_color(Color::RGB(0xBFBFBF)).set_text_wrap().set_align(FormatAlign::VerticalCenter);
    let date_fmt = if d.loc.buddhist() {
        // Thai Buddhist calendar in Excel's number-format language: [$-calendar 07, locale th-TH]
        "[$-107041E]d/m/yyyy".to_string()
    } else {
        match d.loc.order {
            crate::locale::Order::Mdy => "m/d/yyyy".to_string(),
            crate::locale::Order::Ymd => "yyyy-mm-dd".to_string(),
            crate::locale::Order::Dmy => "d/m/yyyy".to_string(),
        }
    };
    let money_fmt = "#,##0.00";
    let pct_fmt = "0.00%";
    let to_xl = |dt: NaiveDate| ExcelDateTime::from_ymd(dt.year() as u16, dt.month() as u8, dt.day() as u8);

    // ---------------- Tasks
    {
        let ws = wb.add_worksheet();
        ws.set_name(excel_sheet_name(tr_raw("Tasks ")))?;
        let cols: [(&str, f64); 24] = [
            ("ID", 6.0),
            ("WBS", 9.0),
            ("Outline Level", 8.0),
            ("Task Mode", 16.0),
            ("Task Name", 48.0),
            ("Duration", 12.0),
            ("Start", 12.0),
            ("Finish", 12.0),
            ("% Complete", 11.0),
            ("Predecessors", 16.0),
            ("Resource Names", 24.0),
            ("Cost", 15.0),
            ("Fixed Cost", 15.0),
            ("Actual Cost", 15.0),
            ("Baseline Start", 13.0),
            ("Baseline Finish", 13.0),
            ("Baseline Cost", 15.0),
            ("Cost Variance", 15.0),
            ("Constraint Type", 22.0),
            ("Deadline", 12.0),
            ("Priority", 9.0),
            ("Critical", 9.0),
            ("Total Slack", 11.0),
            ("Notes", 40.0),
        ];
        for (c, (h, w)) in cols.iter().enumerate() {
            ws.write_string_with_format(0, c as u16, tr_raw(h), &header)?;
            ws.set_column_width(c as u16, *w)?;
        }
        ws.set_row_height(0, 30)?;
        for (k, r) in d.rows.iter().enumerate() {
            let row = (k + 1) as u32;
            let mut f = base.clone();
            if r.summary {
                f = f.set_bold();
            }
            if !r.active {
                f = f.set_font_color(Color::RGB(0x808080)).set_font_strikethrough();
            }
            let datef = f.clone().set_num_format(&date_fmt).set_align(FormatAlign::Right);
            let moneyf = f.clone().set_num_format(money_fmt).set_align(FormatAlign::Right);
            ws.write_number_with_format(row, 0, r.id as f64, &f)?;
            ws.write_string_with_format(row, 1, &r.wbs, &f)?;
            ws.write_number_with_format(row, 2, r.level as f64, &f)?;
            ws.write_string_with_format(row, 3, &r.mode, &f)?;
            ws.write_string_with_format(row, 4, &r.name, &f.clone().set_indent(r.level.saturating_sub(1).min(15)))?;
            ws.write_string_with_format(row, 5, &r.duration, &f.clone().set_align(FormatAlign::Right))?;
            ws.write_datetime_with_format(row, 6, to_xl(r.start)?, &datef)?;
            ws.write_datetime_with_format(row, 7, to_xl(r.finish)?, &datef)?;
            ws.write_number_with_format(row, 8, r.percent as f64 / 100.0, &f.clone().set_num_format("0%"))?;
            ws.write_string_with_format(row, 9, &r.predecessors, &f)?;
            ws.write_string_with_format(row, 10, &r.resources, &f)?;
            ws.write_number_with_format(row, 11, r.cost, &moneyf)?;
            ws.write_number_with_format(row, 12, r.fixed_cost, &moneyf)?;
            ws.write_number_with_format(row, 13, r.actual_cost, &moneyf)?;
            match r.baseline_start {
                Some(bs) => {
                    ws.write_datetime_with_format(row, 14, to_xl(bs)?, &datef)?;
                }
                None => {
                    ws.write_string_with_format(row, 14, "NA", &f)?;
                }
            }
            match r.baseline_finish {
                Some(bf) => {
                    ws.write_datetime_with_format(row, 15, to_xl(bf)?, &datef)?;
                }
                None => {
                    ws.write_string_with_format(row, 15, "NA", &f)?;
                }
            }
            match r.baseline_cost {
                Some(bc) => {
                    ws.write_number_with_format(row, 16, bc, &moneyf)?;
                    ws.write_number_with_format(row, 17, r.cost_variance, &moneyf)?;
                }
                None => {
                    ws.write_string_with_format(row, 16, "NA", &f)?;
                    ws.write_string_with_format(row, 17, "NA", &f)?;
                }
            }
            ws.write_string_with_format(row, 18, &r.constraint, &f)?;
            match r.deadline {
                Some(dl) => {
                    ws.write_datetime_with_format(row, 19, to_xl(dl)?, &datef)?;
                }
                None => {
                    ws.write_string_with_format(row, 19, "NA", &f)?;
                }
            }
            ws.write_number_with_format(row, 20, r.priority as f64, &f)?;
            ws.write_string_with_format(row, 21, tr_raw(if r.critical { "Yes" } else { "No" }), &f)?;
            ws.write_string_with_format(row, 22, &r.total_slack, &f)?;
            ws.write_string_with_format(row, 23, &r.notes.replace('\r', ""), &f)?;
        }
        ws.set_freeze_panes(1, 5)?;
        ws.autofilter(0, 0, d.rows.len().max(1) as u32, (cols.len() - 1) as u16)?;
        ws.set_landscape();
    }

    // ---------------- Resources
    {
        let ws = wb.add_worksheet();
        ws.set_name(excel_sheet_name(tr_raw("Resources")))?;
        let cols: [(&str, f64); 9] = [
            ("ID", 6.0),
            ("Resource Name", 32.0),
            ("Type", 12.0),
            ("Initials", 10.0),
            ("Group", 16.0),
            ("Max. Units", 12.0),
            ("Standard Rate", 14.0),
            ("Overtime Rate", 14.0),
            ("Cost/Use", 12.0),
        ];
        for (c, (h, w)) in cols.iter().enumerate() {
            ws.write_string_with_format(0, c as u16, tr_raw(h), &header)?;
            ws.set_column_width(c as u16, *w)?;
        }
        let money = base.clone().set_num_format(money_fmt);
        for (k, r) in d.resources.iter().enumerate() {
            let row = (k + 1) as u32;
            ws.write_number_with_format(row, 0, r.id as f64, &base)?;
            ws.write_string_with_format(row, 1, &r.name, &base)?;
            ws.write_string_with_format(row, 2, &r.rtype, &base)?;
            ws.write_string_with_format(row, 3, &r.initials, &base)?;
            ws.write_string_with_format(row, 4, &r.group, &base)?;
            ws.write_number_with_format(row, 5, r.max_units / 100.0, &base.clone().set_num_format("0%"))?;
            ws.write_number_with_format(row, 6, r.std_rate, &money)?;
            ws.write_number_with_format(row, 7, r.ovt_rate, &money)?;
            ws.write_number_with_format(row, 8, r.cost_per_use, &money)?;
        }
        ws.set_freeze_panes(1, 0)?;
    }

    // ---------------- S-Curve
    if let Some(sc) = &d.scurve {
        let ws = wb.add_worksheet();
        ws.set_name(excel_sheet_name(tr_raw("S-Curve")))?;
        let bold = base.clone().set_bold();
        let pctf = base.clone().set_num_format(pct_fmt).set_align(FormatAlign::Right);
        let datef = base.clone().set_num_format(&date_fmt).set_align(FormatAlign::Left);

        ws.set_column_width(0, 32.0)?;
        for c in 1..=5u16 {
            ws.set_column_width(c, 18.0)?;
        }
        ws.write_string_with_format(0, 0, tr_raw("Weight by:"), &bold)?;
        ws.write_string_with_format(0, 1, tr_raw(sc.basis.label()), &base)?;
        ws.write_string_with_format(1, 0, tr_raw("Status date:"), &bold)?;
        ws.write_datetime_with_format(1, 1, to_xl(d.status_date)?, &datef)?;
        ws.write_string_with_format(2, 0, tr_raw("Planned progress to date"), &bold)?;
        ws.write_number_with_format(2, 1, sc.plan_at_status / 100.0, &pctf)?;
        ws.write_string_with_format(3, 0, tr_raw("Actual progress to date"), &bold)?;
        ws.write_number_with_format(3, 1, sc.actual_at_status / 100.0, &pctf)?;
        ws.write_string_with_format(4, 0, tr_raw("Variance"), &bold)?;
        ws.write_number_with_format(4, 1, (sc.actual_at_status - sc.plan_at_status) / 100.0, &pctf)?;

        // Progress by period
        let mut r = 6u32;
        ws.write_string_with_format(r, 0, tr_raw("Progress by period"), &bold)?;
        r += 1;
        for (c, h) in ["Period", "Planned", "Cumulative Planned", "Actual", "Cumulative Actual", "Variance"].iter().enumerate() {
            ws.write_string_with_format(r, c as u16, tr_raw(h), &header)?;
        }
        ws.set_row_height(r, 26)?;
        r += 1;
        for k in 1..sc.ends.len() {
            let period_end = sc.ends[k] - Duration::days(1);
            let label = if sc.weekly { d.loc.month_day(period_end) } else { format!("{} {:02}", d.loc.month_abbr(period_end), d.loc.year(period_end).rem_euclid(100)) };
            let p_in = sc.plan[k] - sc.plan[k - 1];
            ws.write_string_with_format(r, 0, &label, &base)?;
            ws.write_number_with_format(r, 1, p_in / 100.0, &pctf)?;
            ws.write_number_with_format(r, 2, sc.plan[k] / 100.0, &pctf)?;
            if let (Some(&a), Some(&b)) = (sc.actual.get(k), sc.actual.get(k - 1)) {
                let var = a - sc.plan[k].min(sc.plan_at_status);
                ws.write_number_with_format(r, 3, (a - b) / 100.0, &pctf)?;
                ws.write_number_with_format(r, 4, a / 100.0, &pctf)?;
                ws.write_number_with_format(r, 5, var / 100.0, &pctf)?;
            }
            r += 1;
        }

        // Weight and progress of each phase
        r += 1;
        ws.write_string_with_format(r, 0, tr_raw("Weight and progress of each phase"), &bold)?;
        r += 1;
        for (c, h) in ["Name", "Weight", "Planned", "Actual", "Variance"].iter().enumerate() {
            ws.write_string_with_format(r, c as u16, tr_raw(h), &header)?;
        }
        ws.set_row_height(r, 26)?;
        r += 1;
        for g in &sc.groups {
            ws.write_string_with_format(r, 0, &g.name, &base)?;
            ws.write_number_with_format(r, 1, g.weight / 100.0, &pctf)?;
            ws.write_number_with_format(r, 2, g.plan / 100.0, &pctf)?;
            ws.write_number_with_format(r, 3, g.actual / 100.0, &pctf)?;
            ws.write_number_with_format(r, 4, (g.actual - g.plan) / 100.0, &pctf)?;
            r += 1;
        }
        ws.set_landscape();
    }

    // ---------------- Payment Schedule
    if let Some(pay) = &d.payments {
        let s = &pay.schedule;
        let ws = wb.add_worksheet();
        ws.set_name(excel_sheet_name(tr_raw("Payment Schedule")))?;
        let bold = base.clone().set_bold();
        let moneyf = base.clone().set_num_format(money_fmt).set_align(FormatAlign::Right);
        let moneyb = bold.clone().set_num_format(money_fmt).set_align(FormatAlign::Right);
        let pctf = base.clone().set_num_format(pct_fmt).set_align(FormatAlign::Right);
        let pctb = bold.clone().set_num_format(pct_fmt).set_align(FormatAlign::Right);
        let datef = base.clone().set_num_format(&date_fmt).set_align(FormatAlign::Right);

        let cols: [(&str, f64); 10] = [
            ("Installment", 18.0),
            ("Due when this task is done", 32.0),
            ("Due", 13.0),
            ("Baseline Finish", 13.0),
            ("Share of contract", 15.0),
            ("Amount", 16.0),
            ("Advance recovered", 16.0),
            ("Retention", 15.0),
            ("Net", 16.0),
            ("Status", 16.0),
        ];
        for (c, (_, w)) in cols.iter().enumerate() {
            ws.set_column_width(c as u16, *w)?;
        }
        ws.write_string_with_format(0, 0, tr_raw("Contract value"), &bold)?;
        ws.write_number_with_format(0, 1, s.contract, &moneyb)?;
        if crate::i18n::is_thai() && crate::util::currency_symbol() == "฿" && s.contract.abs() >= 0.005 {
            ws.write_string_with_format(0, 2, &format!("({})", crate::thai::baht_text(s.contract)), &base)?;
        }
        ws.write_string_with_format(1, 0, tr_raw("Advance payment:"), &bold)?;
        ws.write_number_with_format(1, 1, pay.advance_pct / 100.0, &pctf)?;
        ws.write_string_with_format(2, 0, tr_raw("Retention:"), &bold)?;
        ws.write_number_with_format(2, 1, pay.retention_pct / 100.0, &pctf)?;
        ws.write_string_with_format(3, 0, tr_raw("Ready to bill (net)"), &bold)?;
        ws.write_number_with_format(3, 1, s.due_net, &moneyf)?;
        ws.write_string_with_format(4, 0, tr_raw("Received (net)"), &bold)?;
        ws.write_number_with_format(4, 1, s.paid_net, &moneyf)?;
        ws.write_string_with_format(5, 0, tr_raw("Still to receive (net)"), &bold)?;
        ws.write_number_with_format(5, 1, s.net_total - s.paid_net, &moneyf)?;

        let mut r = 7u32;
        for (c, (h, _)) in cols.iter().enumerate() {
            ws.write_string_with_format(r, c as u16, tr_raw(h), &header)?;
        }
        ws.set_row_height(r, 28)?;
        r += 1;
        if s.advance_amount > 0.0 {
            ws.write_string_with_format(r, 0, tr_raw("Advance payment"), &base)?;
            ws.write_string_with_format(r, 1, tr_raw("Contract signed"), &base)?;
            ws.write_datetime_with_format(r, 2, to_xl(pay.project_start)?, &datef)?;
            ws.write_number_with_format(r, 4, pay.advance_pct / 100.0, &pctf)?;
            ws.write_number_with_format(r, 5, s.advance_amount, &moneyf)?;
            ws.write_number_with_format(r, 8, s.advance_amount, &moneyf)?;
            r += 1;
        }
        for row in &s.rows {
            ws.write_string_with_format(r, 0, &row.name, &base)?;
            ws.write_string_with_format(r, 1, &row.condition, &base)?;
            if let Some(due) = row.due {
                ws.write_datetime_with_format(r, 2, to_xl(due)?, &datef)?;
            }
            if let Some(bd) = row.baseline_due {
                ws.write_datetime_with_format(r, 3, to_xl(bd)?, &datef)?;
            }
            ws.write_number_with_format(r, 4, row.pct / 100.0, &pctf)?;
            ws.write_number_with_format(r, 5, row.amount, &moneyf)?;
            ws.write_number_with_format(r, 6, -row.advance, &moneyf)?;
            ws.write_number_with_format(r, 7, -row.retention, &moneyf)?;
            ws.write_number_with_format(r, 8, row.net, &moneyf)?;
            ws.write_string_with_format(r, 9, tr_raw(row.status.label()), &base)?;
            r += 1;
        }
        // Total row
        ws.write_string_with_format(r, 0, tr_raw("Total"), &bold)?;
        ws.write_number_with_format(r, 4, s.pct_sum / 100.0, &pctb)?;
        ws.write_number_with_format(r, 5, s.rows.iter().map(|x| x.amount).sum::<f64>(), &moneyb)?;
        ws.write_number_with_format(r, 6, -s.rows.iter().map(|x| x.advance).sum::<f64>(), &moneyb)?;
        ws.write_number_with_format(r, 7, -s.retention_total, &moneyb)?;
        ws.write_number_with_format(r, 8, s.net_total + s.advance_amount, &moneyb)?;
        ws.set_landscape();
    }

    // ---------------- Cash Flow Forecast
    if let Some(cf) = &d.cash_flow {
        let ws = wb.add_worksheet();
        ws.set_name(excel_sheet_name(tr_raw("Cash Flow")))?;
        let bold = base.clone().set_bold();
        let moneyf = base.clone().set_num_format(money_fmt).set_align(FormatAlign::Right);
        let moneyb = bold.clone().set_num_format(money_fmt).set_align(FormatAlign::Right);
        let datef = base.clone().set_num_format("mmm yyyy").set_align(FormatAlign::Center);
        let cols: &[(&str, f64)] = if cf.has_payments {
            &[
                ("Month", 14.0),
                ("Cost Out", 16.0),
                ("Cumulative Cost", 18.0),
                ("Payment In", 16.0),
                ("Cumulative Payment In", 20.0),
                ("Net Cash Flow", 16.0),
                ("Cumulative Net", 18.0),
            ]
        } else {
            &[("Month", 14.0), ("Cost Out", 16.0), ("Cumulative Cost", 18.0)]
        };
        for (c, (name, w)) in cols.iter().enumerate() {
            ws.set_column_width(c as u16, *w)?;
            ws.write_string_with_format(0, c as u16, tr_raw(name), &header)?;
        }
        ws.set_row_height(0, 22)?;
        ws.set_freeze_panes(1, 0)?;
        let mut r = 1u32;
        for row in &cf.rows {
            ws.write_datetime_with_format(r, 0, to_xl(row.month)?, &datef)?;
            ws.write_number_with_format(r, 1, row.cost_out, &moneyf)?;
            ws.write_number_with_format(r, 2, row.cum_cost_out, &moneyf)?;
            if cf.has_payments {
                ws.write_number_with_format(r, 3, row.payment_in, &moneyf)?;
                ws.write_number_with_format(r, 4, row.cum_payment_in, &moneyf)?;
                ws.write_number_with_format(r, 5, row.net, &moneyf)?;
                ws.write_number_with_format(r, 6, row.cum_net, &moneyf)?;
            }
            r += 1;
        }
        ws.write_string_with_format(r, 0, tr_raw("Total"), &bold)?;
        ws.write_number_with_format(r, 1, cf.total_cost, &moneyb)?;
        ws.write_number_with_format(r, 2, cf.total_cost, &moneyb)?;
        if cf.has_payments {
            ws.write_number_with_format(r, 3, cf.total_payment_in, &moneyb)?;
            ws.write_number_with_format(r, 4, cf.total_payment_in, &moneyb)?;
            ws.write_number_with_format(r, 5, cf.net_total, &moneyb)?;
            ws.write_number_with_format(r, 6, cf.net_total, &moneyb)?;
        }
        ws.set_landscape();
    }

    // ---------------- Lookahead Schedule (next 2 weeks from status date)
    {
        let horizon = d.status_date + chrono::Duration::days(14);
        let la: Vec<&ExportRow> = d
            .rows
            .iter()
            .filter(|r| !r.summary && r.active && r.percent < 100 && r.start <= horizon && r.finish >= d.status_date - chrono::Duration::days(7))
            .collect();
        if !la.is_empty() {
            let ws = wb.add_worksheet();
            ws.set_name(excel_sheet_name(tr_raw("Lookahead Schedule")))?;
            let datef = base.clone().set_num_format(&date_fmt).set_align(FormatAlign::Center);
            let pctf = base.clone().set_num_format("0%").set_align(FormatAlign::Right);
            let cols: [(&str, f64); 8] = [
                ("ID", 6.0),
                ("Task Name", 36.0),
                ("Status", 14.0),
                ("Start", 13.0),
                ("Finish", 13.0),
                ("Duration", 12.0),
                ("% Complete", 12.0),
                ("Resources", 24.0),
            ];
            for (c, (name, w)) in cols.iter().enumerate() {
                ws.set_column_width(c as u16, *w)?;
                ws.write_string_with_format(0, c as u16, tr_raw(name), &header)?;
            }
            ws.set_row_height(0, 22)?;
            ws.set_freeze_panes(1, 0)?;
            for (k, r) in la.iter().enumerate() {
                let row = (k + 1) as u32;
                let st = if r.finish < d.status_date {
                    tr_raw("Late")
                } else if r.start <= d.status_date {
                    tr_raw("In Progress")
                } else {
                    tr_raw("Starting Soon")
                };
                ws.write_number_with_format(row, 0, r.id as f64, &base)?;
                ws.write_string_with_format(row, 1, &r.name, &base)?;
                ws.write_string_with_format(row, 2, st, &base)?;
                ws.write_datetime_with_format(row, 3, to_xl(r.start)?, &datef)?;
                ws.write_datetime_with_format(row, 4, to_xl(r.finish)?, &datef)?;
                ws.write_string_with_format(row, 5, &r.duration, &base)?;
                ws.write_number_with_format(row, 6, r.percent as f64 / 100.0, &pctf)?;
                ws.write_string_with_format(row, 7, &r.resources, &base)?;
            }
            ws.set_landscape();
        }
    }

    // ---------------- Cost by Resource Group
    if !d.group_costs.is_empty() {
        let ws = wb.add_worksheet();
        ws.set_name(excel_sheet_name(tr_raw("Cost by Resource Group")))?;
        let bold = base.clone().set_bold();
        let moneyf = base.clone().set_num_format(money_fmt).set_align(FormatAlign::Right);
        let moneyb = bold.clone().set_num_format(money_fmt).set_align(FormatAlign::Right);
        let cols: [(&str, f64); 6] = [
            ("Group / Subcontractor", 30.0),
            ("Tasks", 10.0),
            ("Work", 12.0),
            ("Total Cost", 16.0),
            ("Actual Cost", 16.0),
            ("Remaining Cost", 16.0),
        ];
        for (c, (name, w)) in cols.iter().enumerate() {
            ws.set_column_width(c as u16, *w)?;
            ws.write_string_with_format(0, c as u16, tr_raw(name), &header)?;
        }
        ws.set_row_height(0, 22)?;
        ws.set_freeze_panes(1, 0)?;
        let mut r = 1u32;
        for g in &d.group_costs {
            ws.write_string_with_format(r, 0, &g.group, &base)?;
            ws.write_number_with_format(r, 1, g.tasks as f64, &base)?;
            ws.write_number_with_format(r, 2, (g.work_hours * 10.0).round() / 10.0, &base)?;
            ws.write_number_with_format(r, 3, g.total_cost, &moneyf)?;
            ws.write_number_with_format(r, 4, g.actual_cost, &moneyf)?;
            ws.write_number_with_format(r, 5, g.remaining_cost, &moneyf)?;
            r += 1;
        }
        ws.write_string_with_format(r, 0, tr_raw("Total"), &bold)?;
        ws.write_number_with_format(r, 1, d.group_costs.iter().map(|g| g.tasks).sum::<usize>() as f64, &bold)?;
        ws.write_number_with_format(r, 2, (d.group_costs.iter().map(|g| g.work_hours).sum::<f64>() * 10.0).round() / 10.0, &bold)?;
        ws.write_number_with_format(r, 3, d.group_costs.iter().map(|g| g.total_cost).sum::<f64>(), &moneyb)?;
        ws.write_number_with_format(r, 4, d.group_costs.iter().map(|g| g.actual_cost).sum::<f64>(), &moneyb)?;
        ws.write_number_with_format(r, 5, d.group_costs.iter().map(|g| g.remaining_cost).sum::<f64>(), &moneyb)?;
        ws.set_landscape();
    }

    // ---------------- Risk Register
    if !d.risks.is_empty() {
        let ws = wb.add_worksheet();
        ws.set_name(excel_sheet_name(tr_raw("Risk Register")))?;
        let cols: [(&str, f64); 9] = [
            ("Title", 28.0),
            ("Category", 16.0),
            ("P", 6.0),
            ("I", 6.0),
            ("Risk Score", 12.0),
            ("Status", 12.0),
            ("Owner", 16.0),
            ("Linked Task", 26.0),
            ("Mitigation", 36.0),
        ];
        for (c, (name, w)) in cols.iter().enumerate() {
            ws.set_column_width(c as u16, *w)?;
            ws.write_string_with_format(0, c as u16, tr_raw(name), &header)?;
        }
        ws.set_row_height(0, 22)?;
        ws.set_freeze_panes(1, 0)?;
        for (k, (title, cat, p, im, sc, st, owner, tn, mit)) in d.risks.iter().enumerate() {
            let row = (k + 1) as u32;
            ws.write_string_with_format(row, 0, title, &base)?;
            ws.write_string_with_format(row, 1, cat, &base)?;
            ws.write_number_with_format(row, 2, *p as f64, &base)?;
            ws.write_number_with_format(row, 3, *im as f64, &base)?;
            ws.write_number_with_format(row, 4, *sc as f64, &base)?;
            ws.write_string_with_format(row, 5, st, &base)?;
            ws.write_string_with_format(row, 6, owner, &base)?;
            ws.write_string_with_format(row, 7, tn, &base)?;
            ws.write_string_with_format(row, 8, mit, &base)?;
        }
        ws.set_landscape();
    }

    // ---------------- Project summary
    {
        let ws = wb.add_worksheet();
        ws.set_name(excel_sheet_name(tr_raw("Project")))?;
        let bold = base.clone().set_bold();
        let datef = base.clone().set_num_format(&date_fmt).set_align(FormatAlign::Left);
        let moneyf = base.clone().set_num_format(money_fmt).set_align(FormatAlign::Left);
        let total_cost: f64 = d.rows.iter().filter(|r| r.level == 1 && r.active).map(|r| r.cost).sum();
        ws.set_column_width(0, 24)?;
        ws.set_column_width(1, 48)?;
        ws.write_string_with_format(0, 0, tr_raw("Title"), &bold)?;
        ws.write_string_with_format(0, 1, &d.title, &base)?;
        ws.write_string_with_format(1, 0, tr_raw("Start Date"), &bold)?;
        ws.write_datetime_with_format(1, 1, to_xl(d.start)?, &datef)?;
        ws.write_string_with_format(2, 0, tr_raw("Finish Date"), &bold)?;
        ws.write_datetime_with_format(2, 1, to_xl(d.finish)?, &datef)?;
        ws.write_string_with_format(3, 0, tr_raw("Status Date"), &bold)?;
        ws.write_datetime_with_format(3, 1, to_xl(d.status_date)?, &datef)?;
        ws.write_string_with_format(4, 0, tr_raw("Tasks ").trim(), &bold)?;
        ws.write_number_with_format(4, 1, d.rows.len() as f64, &base.clone().set_align(FormatAlign::Left))?;
        ws.write_string_with_format(5, 0, tr_raw("Cost"), &bold)?;
        ws.write_number_with_format(5, 1, total_cost, &moneyf)?;
        ws.write_string_with_format(6, 0, tr_raw("Calendar"), &bold)?;
        ws.write_string_with_format(6, 1, &d.calendar.name, &base)?;
    }
    wb.save(path)
}

// ====================================================================== PDF: fonts

const LATIN: usize = 0;
const LATIN_BOLD: usize = 1;
const THAI: usize = 2;
const THAI_BOLD: usize = 3;

struct PdfFont {
    data: &'static [u8],
    name: &'static str,
    face: ttf_parser::Face<'static>,
    upem: f32,
    /// glyph id -> text it represents (ToUnicode)
    used: BTreeMap<u16, String>,
}

impl PdfFont {
    fn new(data: &'static [u8], name: &'static str) -> PdfFont {
        let face = ttf_parser::Face::parse(data, 0).expect("bundled font");
        let upem = face.units_per_em() as f32;
        PdfFont { data, name, face, upem, used: BTreeMap::new() }
    }

    fn glyph(&self, c: char) -> u16 {
        self.face.glyph_index(c).map(|g| g.0).unwrap_or(0)
    }

    fn advance(&self, gid: u16) -> f32 {
        self.face.glyph_hor_advance(ttf_parser::GlyphId(gid)).unwrap_or(0) as f32 / self.upem
    }

    /// Unicode character drawn by a pre-shaped glyph: the RD fonts build each Private Use glyph as a
    /// composite of one original Thai glyph, so follow the component back through the cmap.
    fn origin_of(&self, gid: u16) -> Option<char> {
        let comp = composite_component(self.data, gid)?;
        let by_cmap = |g: u16| ('\u{0E00}'..='\u{0E7F}').find(|c| self.face.glyph_index(*c).map(|x| x.0) == Some(g));
        by_cmap(comp).or_else(|| {
            // alternate forms ("uni0E49.small", "maiTho-thai.narrow") are not in the cmap: use the base glyph
            let name = self.face.glyph_name(ttf_parser::GlyphId(comp))?;
            let base = name.split('.').next()?;
            if let Some(hex) = base.strip_prefix("uni").filter(|h| h.len() == 4) {
                return u32::from_str_radix(hex, 16).ok().and_then(char::from_u32);
            }
            by_cmap(self.face.glyph_index_by_name(base)?.0)
        })
    }
}

/// First component glyph of a composite glyph (None for simple glyphs).
fn composite_component(data: &[u8], gid: u16) -> Option<u16> {
    let rd16 = |o: usize| data.get(o..o + 2).map(|b| u16::from_be_bytes([b[0], b[1]]));
    let rd32 = |o: usize| data.get(o..o + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    let n = rd16(4)? as usize;
    let find = |tag: &[u8; 4]| (0..n).find_map(|i| {
        let r = 12 + i * 16;
        (data.get(r..r + 4)? == tag).then(|| rd32(r + 8).map(|o| o as usize)).flatten()
    });
    let (head, loca, glyf) = (find(b"head")?, find(b"loca")?, find(b"glyf")?);
    let long = rd16(head + 50)? == 1;
    let at = |g: usize| if long { rd32(loca + g * 4).map(|v| v as usize) } else { rd16(loca + g * 2).map(|v| v as usize * 2) };
    let (a, b) = (at(gid as usize)?, at(gid as usize + 1)?);
    if b <= a || (rd16(glyf + a)? as i16) >= 0 {
        return None;
    }
    rd16(glyf + a + 12)
}

struct Fonts {
    f: Vec<PdfFont>,
}

fn is_thai_char(c: char) -> bool {
    ('\u{0E00}'..='\u{0E7F}').contains(&c) || ('\u{E100}'..='\u{E8FF}').contains(&c)
}

impl Fonts {
    fn new() -> Fonts {
        Fonts {
            f: vec![
                PdfFont::new(crate::theme::NOTO_SANS, "NotoSans"),
                PdfFont::new(crate::theme::NOTO_SANS_BOLD, "NotoSans-SemiBold"),
                PdfFont::new(crate::theme::NOTO_THAI, "NotoSansThai"),
                PdfFont::new(crate::theme::NOTO_THAI_BOLD, "NotoSansThai-Medium"),
            ],
        }
    }

    /// Split shaped display text into (font, glyphs) runs.
    fn runs(&self, s: &str, bold: bool) -> Vec<(usize, Vec<(u16, char)>)> {
        let mut out: Vec<(usize, Vec<(u16, char)>)> = Vec::new();
        let mut last_thai = false;
        for c in s.chars() {
            // spaces and punctuation stay with the surrounding script
            let thai = if is_thai_char(c) { true } else if c.is_alphanumeric() { false } else { last_thai };
            let mut fi = match (thai, bold) {
                (false, false) => LATIN,
                (false, true) => LATIN_BOLD,
                (true, false) => THAI,
                (true, true) => THAI_BOLD,
            };
            let mut gid = self.f[fi].glyph(c);
            if gid == 0 {
                // fall back to the other script's font (e.g. digits in a Thai run)
                let alt = match fi {
                    LATIN => THAI,
                    LATIN_BOLD => THAI_BOLD,
                    THAI => LATIN,
                    _ => LATIN_BOLD,
                };
                let g2 = self.f[alt].glyph(c);
                if g2 != 0 {
                    fi = alt;
                    gid = g2;
                }
            }
            last_thai = fi >= THAI;
            match out.last_mut() {
                Some((f, v)) if *f == fi => v.push((gid, c)),
                _ => out.push((fi, vec![(gid, c)])),
            }
        }
        out
    }

    fn width(&self, s: &str, size: f32, bold: bool) -> f32 {
        self.runs(s, bold).iter().map(|(f, g)| g.iter().map(|(gid, _)| self.f[*f].advance(*gid)).sum::<f32>()).sum::<f32>() * size
    }

    /// Text shortened with "…" to fit `max_w`.
    fn fit(&self, s: &str, size: f32, bold: bool, max_w: f32) -> String {
        if self.width(s, size, bold) <= max_w {
            return s.to_string();
        }
        let chars: Vec<char> = s.chars().collect();
        let mut n = chars.len();
        while n > 0 {
            n -= 1;
            // never cut between a Thai base and its marks
            while n > 0 && chars.get(n).map(|c| is_mark(*c)).unwrap_or(false) {
                n -= 1;
            }
            let t: String = chars[..n].iter().collect::<String>() + "…";
            if self.width(&t, size, bold) <= max_w {
                return t;
            }
        }
        String::new()
    }
}

fn is_mark(c: char) -> bool {
    matches!(c, '\u{0E31}' | '\u{0E34}'..='\u{0E3A}' | '\u{0E47}'..='\u{0E4E}')
}

/// TrueType subset: every glyph id keeps its number (so advances and the CID mapping stay valid) but
/// glyphs that are not used get empty outlines. Composite glyphs pull in their components.
fn subset_ttf(data: &[u8], keep: &BTreeSet<u16>) -> Vec<u8> {
    let rd16 = |o: usize| u16::from_be_bytes([data[o], data[o + 1]]);
    let rd32 = |o: usize| u32::from_be_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]]);
    let num_tables = rd16(4) as usize;
    let mut tables: BTreeMap<[u8; 4], (usize, usize)> = BTreeMap::new();
    for i in 0..num_tables {
        let r = 12 + i * 16;
        let tag = [data[r], data[r + 1], data[r + 2], data[r + 3]];
        tables.insert(tag, (rd32(r + 8) as usize, rd32(r + 12) as usize));
    }
    let (head_o, _) = tables[b"head"];
    let long_loca = rd16(head_o + 50) == 1;
    let (maxp_o, _) = tables[b"maxp"];
    let num_glyphs = rd16(maxp_o + 4) as usize;
    let (loca_o, _) = tables[b"loca"];
    let (glyf_o, _) = tables[b"glyf"];
    let loca = |g: usize| -> usize {
        if long_loca {
            rd32(loca_o + g * 4) as usize
        } else {
            rd16(loca_o + g * 2) as usize * 2
        }
    };
    // closure over composite components
    let mut all: BTreeSet<u16> = keep.clone();
    all.insert(0);
    let mut stack: Vec<u16> = all.iter().copied().collect();
    while let Some(g) = stack.pop() {
        let g = g as usize;
        if g >= num_glyphs {
            continue;
        }
        let (a, b) = (loca(g), loca(g + 1));
        if b <= a {
            continue;
        }
        let o = glyf_o + a;
        let contours = rd16(o) as i16;
        if contours >= 0 {
            continue;
        }
        let mut p = o + 10;
        loop {
            let flags = rd16(p);
            let comp = rd16(p + 2);
            if all.insert(comp) {
                stack.push(comp);
            }
            p += 4 + if flags & 0x1 != 0 { 4 } else { 2 };
            if flags & 0x8 != 0 {
                p += 2;
            } else if flags & 0x40 != 0 {
                p += 4;
            } else if flags & 0x80 != 0 {
                p += 8;
            }
            if flags & 0x20 == 0 {
                break;
            }
        }
    }
    // new glyf + long loca
    let mut glyf = Vec::new();
    let mut loca_new = Vec::with_capacity((num_glyphs + 1) * 4);
    for g in 0..num_glyphs {
        loca_new.extend_from_slice(&(glyf.len() as u32).to_be_bytes());
        if all.contains(&(g as u16)) {
            let (a, b) = (loca(g), loca(g + 1));
            if b > a {
                glyf.extend_from_slice(&data[glyf_o + a..glyf_o + b]);
                while glyf.len() % 4 != 0 {
                    glyf.push(0);
                }
            }
        }
    }
    loca_new.extend_from_slice(&(glyf.len() as u32).to_be_bytes());
    let mut head = data[head_o..head_o + 54].to_vec();
    head[50] = 0;
    head[51] = 1;
    head[8..12].copy_from_slice(&[0, 0, 0, 0]);
    let wanted: [&[u8; 4]; 10] = [b"OS/2", b"cmap", b"cvt ", b"fpgm", b"gasp", b"hhea", b"hmtx", b"maxp", b"name", b"prep"];
    let mut out_tables: Vec<([u8; 4], Vec<u8>)> = Vec::new();
    for t in wanted {
        if let Some(&(o, l)) = tables.get(t) {
            out_tables.push((*t, data[o..o + l].to_vec()));
        }
    }
    out_tables.push((*b"glyf", glyf));
    out_tables.push((*b"head", head));
    out_tables.push((*b"loca", loca_new));
    out_tables.sort_by(|a, b| a.0.cmp(&b.0));
    let n = out_tables.len();
    let mut es = 0;
    while (1 << (es + 1)) <= n {
        es += 1;
    }
    let sr = (1u16 << es) * 16;
    let mut out = Vec::new();
    out.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    out.extend_from_slice(&(n as u16).to_be_bytes());
    out.extend_from_slice(&sr.to_be_bytes());
    out.extend_from_slice(&(es as u16).to_be_bytes());
    out.extend_from_slice(&((n as u16) * 16 - sr).to_be_bytes());
    let mut offset = 12 + n * 16;
    let mut body = Vec::new();
    for (tag, d) in &out_tables {
        let mut sum: u32 = 0;
        for ch in d.chunks(4) {
            let mut w = [0u8; 4];
            w[..ch.len()].copy_from_slice(ch);
            sum = sum.wrapping_add(u32::from_be_bytes(w));
        }
        out.extend_from_slice(tag);
        out.extend_from_slice(&sum.to_be_bytes());
        out.extend_from_slice(&(offset as u32).to_be_bytes());
        out.extend_from_slice(&(d.len() as u32).to_be_bytes());
        body.extend_from_slice(d);
        while body.len() % 4 != 0 {
            body.push(0);
        }
        offset = 12 + n * 16 + body.len();
    }
    out.extend_from_slice(&body);
    out
}

// ====================================================================== PDF: page canvas

pub type Rgb = (f32, f32, f32);

fn rgb(r: u8, g: u8, b: u8) -> Rgb {
    (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

/// A drawing primitive of a printed page (page points, origin top left).
#[derive(Clone, Debug)]
pub enum PrevOp {
    Fill(f32, f32, f32, f32, Rgb),
    Stroke(f32, f32, f32, f32, Rgb, f32),
    Line(Vec<(f32, f32)>, Rgb, f32),
    Poly(Vec<(f32, f32)>, Rgb),
    /// x, baseline, size, bold, text (shaped), colour
    Text(f32, f32, f32, bool, String, Rgb),
}

struct Canvas<'a> {
    ops: String,
    page_h: f32,
    fonts: &'a mut Fonts,
    /// also keep the primitives (print preview)
    rec: Option<Vec<PrevOp>>,
}

impl<'a> Canvas<'a> {
    fn y(&self, y: f32) -> f32 {
        self.page_h - y
    }

    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgb) {
        if let Some(r) = self.rec.as_mut() {
            r.push(PrevOp::Fill(x, y, w, h, c));
        }
        let _ = writeln!(self.ops, "{:.3} {:.3} {:.3} rg {:.2} {:.2} {:.2} {:.2} re f", c.0, c.1, c.2, x, self.y(y + h), w, h);
    }

    fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgb, lw: f32) {
        if let Some(r) = self.rec.as_mut() {
            r.push(PrevOp::Stroke(x, y, w, h, c, lw));
        }
        let _ = writeln!(self.ops, "{:.3} {:.3} {:.3} RG {lw:.2} w [] 0 d {:.2} {:.2} {:.2} {:.2} re S", c.0, c.1, c.2, x, self.y(y + h), w, h);
    }

    fn line(&mut self, pts: &[(f32, f32)], c: Rgb, lw: f32, dash: Option<(f32, f32)>) {
        if pts.len() < 2 {
            return;
        }
        if let Some(r) = self.rec.as_mut() {
            r.push(PrevOp::Line(pts.to_vec(), c, lw));
        }
        let d = match dash {
            Some((a, b)) => format!("[{a:.1} {b:.1}] 0 d"),
            None => "[] 0 d".into(),
        };
        let _ = write!(self.ops, "{:.3} {:.3} {:.3} RG {lw:.2} w {d} ", c.0, c.1, c.2);
        for (k, (x, y)) in pts.iter().enumerate() {
            let _ = write!(self.ops, "{:.2} {:.2} {} ", x, self.y(*y), if k == 0 { "m" } else { "l" });
        }
        self.ops.push_str("S\n");
    }

    fn poly(&mut self, pts: &[(f32, f32)], c: Rgb) {
        if let Some(r) = self.rec.as_mut() {
            r.push(PrevOp::Poly(pts.to_vec(), c));
        }
        let _ = write!(self.ops, "{:.3} {:.3} {:.3} rg ", c.0, c.1, c.2);
        for (k, (x, y)) in pts.iter().enumerate() {
            let _ = write!(self.ops, "{:.2} {:.2} {} ", x, self.y(*y), if k == 0 { "m" } else { "l" });
        }
        self.ops.push_str("h f\n");
    }

    /// Draw display text (already shaped) with its left baseline at (x, baseline).
    fn text(&mut self, x: f32, baseline: f32, size: f32, bold: bool, s: &str, c: Rgb) {
        if s.is_empty() {
            return;
        }
        if let Some(r) = self.rec.as_mut() {
            r.push(PrevOp::Text(x, baseline, size, bold, s.to_string(), c));
        }
        let runs = self.fonts.runs(s, bold);
        let mut cx = x;
        let by = self.y(baseline);
        for (fi, glyphs) in runs {
            let mut hex = String::new();
            let mut adv = 0.0;
            for (gid, ch) in &glyphs {
                let _ = write!(hex, "{gid:04X}");
                let f = &mut self.fonts.f[fi];
                adv += f.advance(*gid);
                let orig = if ('\u{E100}'..='\u{E8FF}').contains(ch) { f.origin_of(*gid).unwrap_or(*ch) } else { *ch };
                f.used.entry(*gid).or_insert_with(|| orig.to_string());
            }
            let _ = writeln!(self.ops, "BT {:.3} {:.3} {:.3} rg /F{fi} {size:.2} Tf {cx:.2} {by:.2} Td <{hex}> Tj ET", c.0, c.1, c.2);
            cx += adv * size;
        }
    }

    /// Text aligned in a box: 0 left, 1 center, 2 right; vertically centred.
    fn text_in(&mut self, x: f32, y: f32, w: f32, h: f32, size: f32, bold: bool, s: &str, align: u8, c: Rgb) {
        let s = self.fonts.fit(s, size, bold, w - 4.0);
        let tw = self.fonts.width(&s, size, bold);
        let tx = match align {
            1 => x + (w - tw) / 2.0,
            2 => x + w - tw - 2.0,
            _ => x + 2.0,
        };
        let baseline = y + h / 2.0 + size * 0.35;
        self.text(tx, baseline, size, bold, &s, c);
    }
}

// ====================================================================== PDF: layout

/// A4 landscape (points)
pub const A4: (f32, f32) = (841.89, 595.28);
const MARGIN: f32 = 28.0;
const ROW_H: f32 = 13.0;
const HEAD_H: f32 = 26.0;
const FONT: f32 = 7.2;
/// height of the signature boxes with the space above them
const SIGN_H: f32 = 84.0;

/// Rows on each page: full pages, and a last page that keeps `reserve` points free (the
/// signature boxes) — when it cannot, its rows are shared with one more page.
fn paginate(n: usize, per_page: usize, reserve: f32) -> Vec<usize> {
    let mut pages = Vec::new();
    let mut left = n;
    while left > 0 {
        let take = left.min(per_page);
        pages.push(take);
        left -= take;
    }
    if pages.is_empty() {
        pages.push(0);
    }
    let cap = per_page.saturating_sub((reserve / ROW_H).ceil() as usize);
    let last = *pages.last().unwrap();
    if reserve > 0.0 && last > cap {
        let moved = (last / 2).clamp(1, cap.max(1)).min(last);
        *pages.last_mut().unwrap() = last - moved;
        pages.push(moved);
    }
    pages
}

/// Prepared by / Checked by / Approved by: signature line, name in brackets, date.
fn signature_boxes(cv: &mut Canvas, d: &ExportData, y: f32, ink: Rgb, grid: Rgb) {
    let labels = ["Prepared by", "Checked by", "Approved by"];
    let gap = 14.0;
    let w = ((d.page_w - 2.0 * MARGIN - gap * 2.0) / 3.0).min(220.0);
    let total = w * 3.0 + gap * 2.0;
    let x0 = d.page_w - MARGIN - total;
    let h = SIGN_H - 14.0;
    let dim = rgb(0x55, 0x55, 0x55);
    for (k, l) in labels.iter().enumerate() {
        let x = x0 + k as f32 * (w + gap);
        cv.stroke_rect(x, y, w, h, grid, 0.6);
        cv.text_in(x, y + 2.0, w, 12.0, 8.0, true, &shape(tr(l)), 1, ink);
        let sig = shape(&format!("{} ........................................", tr("Signature")));
        cv.text_in(x, y + 30.0, w, 12.0, 7.5, false, &sig, 1, dim);
        cv.text_in(x, y + 43.0, w, 12.0, 7.5, false, "( ........................................ )", 1, dim);
        let date = shape(&format!("{} ........ / ........ / ........", tr("Date")));
        cv.text_in(x, y + 56.0, w, 12.0, 7.5, false, &date, 1, dim);
    }
}
const BLUE: (u8, u8, u8) = (35, 118, 176);

pub fn write_pdf(path: &Path, d: &ExportData) -> Result<(), String> {
    let bytes = pdf_bytes(d);
    std::fs::write(path, bytes).map_err(|e| format!("Cannot write the PDF file: {e}"))
}

fn shape(s: &str) -> String {
    crate::thai::shape(s).into_owned()
}

pub fn pdf_bytes(d: &ExportData) -> Vec<u8> {
    let (fonts, contents, _) = layout_pages(d, false);
    assemble(&fonts, &contents, &d.title, d.page_w, d.page_h)
}

/// The pages as drawing primitives (page points, origin top left) for the print preview.
pub fn preview(d: &ExportData) -> Vec<Vec<PrevOp>> {
    layout_pages(d, true).2
}

fn layout_pages(d: &ExportData, record: bool) -> (Fonts, Vec<String>, Vec<Vec<PrevOp>>) {
    let mut fonts = Fonts::new();
    // table columns: ID, Task Name, Duration, Start, Finish
    let cols: [(&str, f32, u8); 5] = [("ID", 22.0, 1), ("Task Name", 178.0, 0), ("Duration", 50.0, 2), ("Start", 58.0, 2), ("Finish", 58.0, 2)];
    let table_w: f32 = cols.iter().map(|c| c.1).sum();
    let top = MARGIN + if d.subtitle.is_empty() { 34.0 } else { 44.0 };
    let footer_h = 22.0;
    let chart_x = MARGIN + table_w + 2.0;
    let chart_w = d.page_w - MARGIN - chart_x;
    let rows_per_page = (((d.page_h - MARGIN - footer_h) - (top + HEAD_H)) / ROW_H).floor().max(1.0) as usize;
    let page_rows = paginate(d.rows.len(), rows_per_page, if d.signoff { SIGN_H } else { 0.0 });
    let pages = page_rows.len();

    // timescale fitted to the page width
    let span_start = d.start - Duration::days(2);
    let span_end = d.finish + Duration::days(4);
    let days = ((span_end - span_start).num_days() + 1).max(7) as f32;
    let ppd = chart_w / days;
    let xd = |dt: NaiveDate| chart_x + (dt - span_start).num_days() as f32 * ppd;
    // tier units chosen as on screen (screen px are ~1.5x larger than these 6-7 pt labels)
    let (top_u, bot_u) = tiers(ppd * 1.6);

    let grid = rgb(0xD0, 0xD0, 0xD0);
    let ink = rgb(0x26, 0x26, 0x26);
    let header_bg = rgb(0xE6, 0xE6, 0xE6);
    let title_bg = rgb(0xD2, 0xD2, 0xD2);
    let link_c = rgb(0x2F, 0x5F, 0x9E);

    let mut contents: Vec<String> = Vec::new();
    let mut previews: Vec<Vec<PrevOp>> = Vec::new();
    for page in 0..pages {
        let mut cv = Canvas { ops: String::new(), page_h: d.page_h, fonts: &mut fonts, rec: record.then(Vec::new) };
        let first: usize = page_rows[..page].iter().sum();
        let last = first + page_rows[page];

        // ---- page header
        cv.text(MARGIN, MARGIN + 12.0, 13.0, true, &shape(&d.title), ink);
        let range = format!("{} - {}", d.start_text, d.finish_text);
        let rw = cv.fonts.width(&shape(&range), 8.0, false);
        cv.text(d.page_w - MARGIN - rw, MARGIN + 12.0, 8.0, false, &shape(&range), rgb(0x55, 0x55, 0x55));
        cv.line(&[(MARGIN, MARGIN + 20.0), (d.page_w - MARGIN, MARGIN + 20.0)], rgb(0x2E, 0x77, 0x32), 1.2, None);
        if !d.subtitle.is_empty() {
            cv.text(MARGIN, MARGIN + 31.0, 8.0, false, &shape(&d.subtitle), rgb(0x40, 0x40, 0x40));
        }

        // ---- table header
        let mut x = MARGIN;
        for (h, w, _) in cols.iter() {
            cv.fill_rect(x, top, *w, HEAD_H, title_bg);
            cv.stroke_rect(x, top, *w, HEAD_H, grid, 0.4);
            cv.text_in(x, top, *w, HEAD_H, FONT, true, tr(h), 1, ink);
            x += w;
        }

        // ---- timescale (two tiers)
        let tier_h = HEAD_H / 2.0;
        cv.fill_rect(chart_x, top, chart_w, HEAD_H, header_bg);
        for (k, u) in [top_u, bot_u].iter().enumerate() {
            let ty = top + k as f32 * tier_h;
            let mut dt = unit_start(span_start, *u);
            while dt <= span_end {
                let nx = unit_next(dt, *u);
                let (x0, x1) = (xd(dt).max(chart_x), xd(nx).min(chart_x + chart_w));
                if x1 > x0 {
                    cv.line(&[(x0, ty), (x0, ty + tier_h)], grid, 0.4, None);
                    let lbl = shape(&unit_label(dt, *u, k == 0, (x1 - x0) * 1.6, &d.loc));
                    if !matches!(u, Unit::Hour(_)) {
                        cv.text_in(x0, ty, x1 - x0, tier_h, 6.2, false, &lbl, if k == 0 { 0 } else { 1 }, ink);
                    }
                }
                dt = nx;
            }
            cv.line(&[(chart_x, ty + tier_h), (chart_x + chart_w, ty + tier_h)], grid, 0.4, None);
        }
        cv.stroke_rect(chart_x, top, chart_w, HEAD_H, grid, 0.4);

        let body_top = top + HEAD_H;
        let body_h = (last - first) as f32 * ROW_H;
        // ---- chart background: non-working days and top-tier lines
        if ppd >= 2.5 {
            let mut dt = span_start;
            while dt <= span_end {
                if !d.calendar.is_working(dt) {
                    cv.fill_rect(xd(dt), body_top, ppd, body_h, rgb(0xF2, 0xF2, 0xF2));
                }
                dt += Duration::days(1);
            }
        }
        let mut dt = unit_start(span_start, top_u);
        while dt <= span_end {
            let x = xd(dt);
            if x > chart_x && x < chart_x + chart_w {
                cv.line(&[(x, body_top), (x, body_top + body_h)], rgb(0xE0, 0xE0, 0xE0), 0.4, None);
            }
            dt = unit_next(dt, top_u);
        }

        // ---- rows
        let row_y = |k: usize| body_top + (k - first) as f32 * ROW_H;
        for k in first..last {
            let r = &d.rows[k];
            let y = row_y(k);
            let color = if !r.active { rgb(0x99, 0x99, 0x99) } else { ink };
            let bold = r.summary;
            let mut x = MARGIN;
            for (c, (_, w, align)) in cols.iter().enumerate() {
                let text = match c {
                    0 => r.id.to_string(),
                    1 => shape(&r.name),
                    2 => shape(&r.duration),
                    3 => shape(&r.start_text),
                    _ => shape(&r.finish_text),
                };
                if c == 0 {
                    cv.fill_rect(x, y, *w, ROW_H, header_bg);
                }
                if c == 1 {
                    let indent = (r.level.saturating_sub(1) as f32 * 8.0).min(80.0);
                    cv.text_in(x + indent, y, *w - indent, ROW_H, FONT, bold, &text, 0, color);
                } else {
                    cv.text_in(x, y, *w, ROW_H, FONT, bold, &text, *align, color);
                }
                cv.line(&[(x + w, y), (x + w, y + ROW_H)], grid, 0.3, None);
                x += w;
            }
            cv.line(&[(MARGIN, y + ROW_H), (MARGIN + table_w, y + ROW_H)], grid, 0.3, None);

            // ---- bar
            let cy = y + ROW_H / 2.0;
            let x0 = xd(r.start);
            let x1 = xd(r.finish) + ppd;
            if r.summary {
                let c = rgb(0x10, 0x10, 0x10);
                cv.fill_rect(x0, cy - 3.0, (x1 - x0).max(1.0), 2.6, c);
                cv.poly(&[(x0, cy - 0.5), (x0 + 3.0, cy - 0.5), (x0, cy + 3.0)], c);
                cv.poly(&[(x1 - 3.0, cy - 0.5), (x1, cy - 0.5), (x1, cy + 3.0)], c);
            } else if r.milestone {
                let c = rgb(0x10, 0x10, 0x10);
                let m = 3.6;
                cv.poly(&[(x0, cy - m), (x0 + m, cy), (x0, cy + m), (x0 - m, cy)], c);
                cv.text(x0 + m + 2.0, cy + 2.2, 6.0, false, &shape(&r.bar_date), ink);
            } else {
                let (fill, edge) = if !r.active {
                    (rgb(0xFF, 0xFF, 0xFF), rgb(0x99, 0x99, 0x99))
                } else if r.critical && d.show_critical {
                    (rgb(0xE0, 0x30, 0x30), rgb(0xB0, 0x20, 0x20))
                } else if r.manual {
                    (rgb(0x78, 0xBE, 0xD2), rgb(0x00, 0x80, 0x80))
                } else {
                    (rgb(BLUE.0, BLUE.1, BLUE.2), rgb(BLUE.0, BLUE.1, BLUE.2))
                };
                cv.fill_rect(x0, cy - 3.0, (x1 - x0).max(1.0), 6.0, fill);
                cv.stroke_rect(x0, cy - 3.0, (x1 - x0).max(1.0), 6.0, edge, 0.4);
                if r.percent > 0 {
                    let w = (x1 - x0) * r.percent as f32 / 100.0;
                    cv.fill_rect(x0, cy - 0.8, w, 1.6, rgb(0x10, 0x10, 0x10));
                }
                if !r.resources.is_empty() {
                    cv.text(x1 + 3.0, cy + 2.2, 6.0, false, &shape(&r.resources), ink);
                }
            }
        }

        // ---- links between rows on this page
        for k in first..last {
            let r = &d.rows[k];
            for (p, kind) in &r.links {
                if *p < first || *p >= last {
                    continue;
                }
                let pr = &d.rows[*p];
                let py = row_y(*p) + ROW_H / 2.0;
                let sy = row_y(k) + ROW_H / 2.0;
                let p_end = if pr.milestone { xd(pr.start) + 3.6 } else { xd(pr.finish) + ppd };
                let p_start = if pr.milestone { xd(pr.start) - 3.6 } else { xd(pr.start) };
                let s_start = if r.milestone { xd(r.start) - 3.6 } else { xd(r.start) };
                let s_end = if r.milestone { xd(r.start) + 3.6 } else { xd(r.finish) + ppd };
                let down = sy > py;
                let edge = if down { sy - 3.2 } else { sy + 3.2 };
                let (pts, tip, dir): (Vec<(f32, f32)>, (f32, f32), (f32, f32)) = match kind {
                    LinkType::FS if s_start >= p_end + 2.0 => {
                        let ax = s_start + 2.0;
                        (vec![(p_end, py), (ax, py), (ax, edge)], (ax, edge), (0.0, if down { 1.0 } else { -1.0 }))
                    }
                    LinkType::FS => {
                        let mid = if down { row_y(k) } else { row_y(k) + ROW_H };
                        (vec![(p_end, py), (p_end + 3.0, py), (p_end + 3.0, mid), (s_start - 4.0, mid), (s_start - 4.0, sy), (s_start, sy)], (s_start, sy), (1.0, 0.0))
                    }
                    LinkType::SS => {
                        let lx = p_start.min(s_start) - 4.0;
                        (vec![(p_start, py), (lx, py), (lx, sy), (s_start, sy)], (s_start, sy), (1.0, 0.0))
                    }
                    LinkType::FF => {
                        let rx = p_end.max(s_end) + 4.0;
                        (vec![(p_end, py), (rx, py), (rx, sy), (s_end, sy)], (s_end, sy), (-1.0, 0.0))
                    }
                    LinkType::SF => {
                        let rx = s_end + 4.0;
                        (vec![(p_start, py), (p_start - 4.0, py), (p_start - 4.0, (py + sy) / 2.0), (rx, (py + sy) / 2.0), (rx, sy), (s_end, sy)], (s_end, sy), (-1.0, 0.0))
                    }
                };
                cv.line(&pts, link_c, 0.5, None);
                let (tx, ty) = tip;
                let (dx, dy) = dir;
                let (nx, ny) = (-dy, dx);
                cv.poly(&[(tx, ty), (tx - dx * 2.6 + nx * 1.6, ty - dy * 2.6 + ny * 1.6), (tx - dx * 2.6 - nx * 1.6, ty - dy * 2.6 - ny * 1.6)], link_c);
            }
        }
        cv.stroke_rect(MARGIN, top, table_w, HEAD_H + body_h, grid, 0.5);
        cv.stroke_rect(chart_x, top, chart_w, HEAD_H + body_h, grid, 0.5);
        if d.signoff && page + 1 == pages {
            signature_boxes(&mut cv, d, top + HEAD_H + body_h + 10.0, ink, grid);
        }

        // ---- footer
        let fy = d.page_h - MARGIN - 6.0;
        cv.line(&[(MARGIN, fy - 12.0), (d.page_w - MARGIN, fy - 12.0)], grid, 0.5, None);
        cv.text(MARGIN, fy, 7.0, false, &shape(&d.title), rgb(0x55, 0x55, 0x55));
        let pg = trf("Page {} of {}", &[&(page + 1).to_string(), &pages.to_string()]);
        let pw = cv.fonts.width(&pg, 7.0, false);
        cv.text((d.page_w - pw) / 2.0, fy, 7.0, false, &pg, rgb(0x55, 0x55, 0x55));
        let printed = shape(&trf("Printed {}", &[&d.printed]));
        let prw = cv.fonts.width(&printed, 7.0, false);
        cv.text(d.page_w - MARGIN - prw, fy, 7.0, false, &printed, rgb(0x55, 0x55, 0x55));

        contents.push(std::mem::take(&mut cv.ops));
        if let Some(r) = cv.rec.take() {
            previews.push(r);
        }
    }
    (fonts, contents, previews)
}

// ====================================================================== PDF: file structure

fn deflate(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, 6)
}

fn pdf_text_string(s: &str) -> String {
    let mut hex = String::from("<FEFF");
    for u in s.encode_utf16() {
        let _ = write!(hex, "{u:04X}");
    }
    hex.push('>');
    hex
}

fn assemble(fonts: &Fonts, contents: &[String], title: &str, page_w: f32, page_h: f32) -> Vec<u8> {
    let mut objs: Vec<Vec<u8>> = Vec::new();
    // object numbers are 1-based; reserve catalog (1) and pages (2)
    objs.push(Vec::new());
    objs.push(Vec::new());
    let add = |o: Vec<u8>, objs: &mut Vec<Vec<u8>>| -> usize {
        objs.push(o);
        objs.len()
    };
    let stream = |dict: &str, data: &[u8]| -> Vec<u8> {
        let mut v = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
        v.extend_from_slice(data);
        v.extend_from_slice(b"\nendstream");
        v
    };

    // fonts actually used
    let mut font_refs: Vec<(usize, usize)> = Vec::new();
    for (fi, f) in fonts.f.iter().enumerate() {
        if f.used.is_empty() {
            continue;
        }
        let keep: BTreeSet<u16> = f.used.keys().copied().collect();
        let sub = subset_ttf(f.data, &keep);
        let comp = deflate(&sub);
        let file = add(stream(&format!("/Filter /FlateDecode /Length1 {}", sub.len()), &comp), &mut objs);
        let s = f.upem;
        let sc = |v: i16| (v as f32 * 1000.0 / s).round() as i32;
        let bb = f.face.global_bounding_box();
        // subset tag: six capital letters, unique per font
        let tag = format!("BRXP{}A+{}", (b'A' + fi as u8) as char, f.name);
        let desc = add(
            format!(
                "<< /Type /FontDescriptor /FontName /{tag} /Flags 32 /FontBBox [{} {} {} {}] /ItalicAngle 0 /Ascent {} /Descent {} /CapHeight {} /StemV 80 /FontFile2 {file} 0 R >>",
                sc(bb.x_min),
                sc(bb.y_min),
                sc(bb.x_max),
                sc(bb.y_max),
                sc(f.face.ascender()),
                sc(f.face.descender()),
                sc(f.face.capital_height().unwrap_or(f.face.ascender()))
            )
            .into_bytes(),
            &mut objs,
        );
        let mut w = String::from("[");
        for gid in f.used.keys() {
            let _ = write!(w, " {gid} [{}]", (f.advance(*gid) * 1000.0).round() as i32);
        }
        w.push_str(" ]");
        let cid = add(
            format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{tag} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {desc} 0 R /W {w} /DW 1000 /CIDToGIDMap /Identity >>").into_bytes(),
            &mut objs,
        );
        // ToUnicode
        let mut cmap = String::from("/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n");
        let entries: Vec<(&u16, &String)> = f.used.iter().collect();
        for chunk in entries.chunks(100) {
            let _ = writeln!(cmap, "{} beginbfchar", chunk.len());
            for (gid, text) in chunk {
                let mut u = String::new();
                for cu in text.encode_utf16() {
                    let _ = write!(u, "{cu:04X}");
                }
                let _ = writeln!(cmap, "<{:04X}> <{u}>", gid);
            }
            cmap.push_str("endbfchar\n");
        }
        cmap.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
        let tu = add(stream("/Filter /FlateDecode", &deflate(cmap.as_bytes())), &mut objs);
        let font = add(format!("<< /Type /Font /Subtype /Type0 /BaseFont /{tag} /Encoding /Identity-H /DescendantFonts [{cid} 0 R] /ToUnicode {tu} 0 R >>").into_bytes(), &mut objs);
        font_refs.push((fi, font));
    }
    let mut font_dict = String::from("<<");
    for (fi, o) in &font_refs {
        let _ = write!(font_dict, " /F{fi} {o} 0 R");
    }
    font_dict.push_str(" >>");

    let mut kids = Vec::new();
    for c in contents {
        let cs = add(stream("/Filter /FlateDecode", &deflate(c.as_bytes())), &mut objs);
        let page = add(
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page_w:.2} {page_h:.2}] /Resources << /Font {font_dict} >> /Contents {cs} 0 R >>").into_bytes(),
            &mut objs,
        );
        kids.push(page);
    }
    objs[0] = b"<< /Type /Catalog /Pages 2 0 R >>".to_vec();
    objs[1] = format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.iter().map(|k| format!("{k} 0 R")).collect::<Vec<_>>().join(" "), kids.len()).into_bytes();
    let now = chrono::Local::now();
    let info = add(
        format!("<< /Title {} /Producer (Neramit Planner {}) /Creator (Neramit Planner) /CreationDate (D:{}) >>", pdf_text_string(title), env!("CARGO_PKG_VERSION"), now.format("%Y%m%d%H%M%S")).into_bytes(),
        &mut objs,
    );

    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::with_capacity(objs.len());
    for (k, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", k + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offsets {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R /Info {info} 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

// ====================================================================== PDF: Reports

struct ReportPdf {
    fonts: Fonts,
    pages: Vec<String>,
    ops: String,
    y: f32,
    w: f32,
    h: f32,
    title: String,
    subtitle: String,
    printed: String,
}

impl ReportPdf {
    fn new(title: String, subtitle: String, printed: String) -> Self {
        let (w, h) = A4; // A4 landscape
        let mut r = ReportPdf { fonts: Fonts::new(), pages: Vec::new(), ops: String::new(), y: MARGIN, w, h, title, subtitle, printed };
        r.start_page();
        r
    }

    fn content_w(&self) -> f32 {
        self.w - MARGIN * 2.0
    }

    fn bottom_limit(&self) -> f32 {
        self.h - MARGIN - 24.0
    }

    fn draw(&mut self, f: impl FnOnce(&mut Canvas<'_>)) {
        let mut c = Canvas { ops: std::mem::take(&mut self.ops), page_h: self.h, fonts: &mut self.fonts, rec: None };
        f(&mut c);
        self.ops = c.ops;
    }

    fn start_page(&mut self) {
        let (w, title, sub) = (self.w, self.title.clone(), self.subtitle.clone());
        self.draw(|cv| {
            let green = rgb(0x14, 0x7A, 0x42);
            let dim = rgb(0x55, 0x55, 0x55);
            let grid = rgb(0xCF, 0xD6, 0xD1);
            cv.fill_rect(MARGIN, MARGIN, w - MARGIN * 2.0, 4.0, green);
            cv.text(MARGIN, MARGIN + 20.0, 14.0, true, &shape(&title), green);
            if !sub.is_empty() {
                cv.text(MARGIN, MARGIN + 33.0, 8.0, false, &shape(&sub), dim);
            }
            cv.line(&[(MARGIN, MARGIN + 40.0), (w - MARGIN, MARGIN + 40.0)], grid, 0.6, None);
        });
        self.y = MARGIN + 50.0;
    }

    fn finish_page(&mut self) {
        if !self.ops.is_empty() {
            self.pages.push(std::mem::take(&mut self.ops));
        }
    }

    fn ensure(&mut self, need: f32) {
        if self.y + need > self.bottom_limit() {
            self.finish_page();
            self.start_page();
        }
    }

    fn heading(&mut self, text: &str) {
        self.ensure(24.0);
        self.y += 6.0;
        let y = self.y;
        self.draw(|cv| {
            cv.text(MARGIN, y + 11.0, 10.5, true, &shape(text), rgb(0x1E, 0x24, 0x21));
        });
        self.y += 18.0;
    }

    fn note(&mut self, text: &str) {
        self.ensure(14.0);
        let y = self.y;
        self.draw(|cv| {
            cv.text(MARGIN, y + 9.0, 7.8, false, &shape(text), rgb(0x55, 0x55, 0x55));
        });
        self.y += 13.0;
    }

    fn kpis(&mut self, items: &[(String, String)]) {
        if items.is_empty() {
            return;
        }
        self.ensure(46.0);
        let n = items.len().max(1) as f32;
        let gap = 8.0;
        let card_w = (self.content_w() - gap * (n - 1.0)) / n;
        let card_h = 38.0;
        let y = self.y;
        self.draw(|cv| {
            for (k, (val, cap)) in items.iter().enumerate() {
                let x = MARGIN + k as f32 * (card_w + gap);
                cv.fill_rect(x, y, card_w, card_h, rgb(0xF4, 0xF7, 0xF5));
                cv.stroke_rect(x, y, card_w, card_h, rgb(0xD4, 0xDF, 0xD8), 0.5);
                cv.text_in(x + 6.0, y + 3.0, card_w - 12.0, 19.0, 12.0, true, &shape(val), 0, rgb(0x14, 0x7A, 0x42));
                cv.text_in(x + 6.0, y + 21.0, card_w - 12.0, 14.0, 7.5, false, &shape(cap), 0, rgb(0x55, 0x55, 0x55));
            }
        });
        self.y += card_h + 10.0;
    }

    fn line_chart(&mut self, h: f32, labels: &[String], series: &[(&str, Rgb, Vec<f64>)], fmt_y: &dyn Fn(f64) -> String) {
        if labels.is_empty() {
            return;
        }
        self.ensure(h + 26.0);
        let top = self.y;
        let cw = self.content_w();
        let left = MARGIN + 56.0;
        let right = MARGIN + cw - 12.0;
        let plot_top = top + 16.0;
        let plot_bot = top + h - 22.0;
        let plot_w = (right - left).max(40.0);
        let plot_h = (plot_bot - plot_top).max(40.0);
        let max_v = series.iter().flat_map(|s| s.2.iter().copied()).fold(0.0_f64, f64::max).max(1.0) * 1.1;
        let min_v = series.iter().flat_map(|s| s.2.iter().copied()).fold(0.0_f64, f64::min).min(0.0);
        let span = (max_v - min_v).max(1.0);

        self.draw(|cv| {
            cv.fill_rect(MARGIN, top, cw, h, rgb(0xFC, 0xFD, 0xFC));
            cv.stroke_rect(MARGIN, top, cw, h, rgb(0xDC, 0xE2, 0xDE), 0.5);

            let mut lx = left;
            for (name, c, _) in series {
                cv.fill_rect(lx, top + 5.0, 10.0, 5.0, *c);
                let t = shape(name);
                cv.text(lx + 13.0, top + 10.0, 7.2, false, &t, rgb(0x33, 0x33, 0x33));
                lx += 24.0 + cv.fonts.width(&t, 7.2, false);
            }

            for i in 0..=4 {
                let frac = i as f32 / 4.0;
                let py = plot_bot - frac * plot_h;
                let val = min_v + frac as f64 * span;
                cv.line(&[(left, py), (right, py)], rgb(0xE4, 0xE8, 0xE5), 0.4, None);
                cv.text_in(MARGIN + 2.0, py - 6.0, 50.0, 12.0, 6.8, false, &shape(&fmt_y(val)), 2, rgb(0x55, 0x55, 0x55));
            }

            let n = labels.len();
            let x_of = |i: usize| if n <= 1 { left + plot_w / 2.0 } else { left + plot_w * (i as f32 / (n - 1) as f32) };
            let y_of = |v: f64| plot_bot - (((v - min_v) / span) as f32).clamp(0.0, 1.0) * plot_h;

            let step = (n / 12).max(1);
            for (i, lab) in labels.iter().enumerate() {
                if i % step == 0 || i + 1 == n {
                    let x = x_of(i);
                    let t = shape(lab);
                    let tw = cv.fonts.width(&t, 6.6, false);
                    cv.text((x - tw / 2.0).clamp(left, right - tw), plot_bot + 12.0, 6.6, false, &t, rgb(0x55, 0x55, 0x55));
                }
            }

            for (_, c, vals) in series {
                if vals.len() >= 2 {
                    let pts: Vec<(f32, f32)> = vals.iter().enumerate().map(|(i, v)| (x_of(i), y_of(*v))).collect();
                    cv.line(&pts, *c, 1.5, None);
                } else if let Some(v) = vals.first() {
                    cv.fill_rect(x_of(0) - 2.0, y_of(*v) - 2.0, 4.0, 4.0, *c);
                }
            }
        });
        self.y += h + 10.0;
    }

    fn bar_chart(&mut self, h: f32, labels: &[String], series: &[(&str, Rgb, Vec<f64>)], fmt_y: &dyn Fn(f64) -> String) {
        if labels.is_empty() {
            return;
        }
        self.ensure(h + 26.0);
        let top = self.y;
        let cw = self.content_w();
        let left = MARGIN + 56.0;
        let right = MARGIN + cw - 12.0;
        let plot_top = top + 16.0;
        let plot_bot = top + h - 22.0;
        let plot_w = (right - left).max(40.0);
        let plot_h = (plot_bot - plot_top).max(40.0);
        let max_v = series.iter().flat_map(|s| s.2.iter().copied()).fold(0.0_f64, f64::max).max(1.0) * 1.1;

        self.draw(|cv| {
            cv.fill_rect(MARGIN, top, cw, h, rgb(0xFC, 0xFD, 0xFC));
            cv.stroke_rect(MARGIN, top, cw, h, rgb(0xDC, 0xE2, 0xDE), 0.5);

            let mut lx = left;
            for (name, c, _) in series {
                cv.fill_rect(lx, top + 5.0, 10.0, 5.0, *c);
                let t = shape(name);
                cv.text(lx + 13.0, top + 10.0, 7.2, false, &t, rgb(0x33, 0x33, 0x33));
                lx += 24.0 + cv.fonts.width(&t, 7.2, false);
            }

            for i in 0..=4 {
                let frac = i as f32 / 4.0;
                let py = plot_bot - frac * plot_h;
                cv.line(&[(left, py), (right, py)], rgb(0xE4, 0xE8, 0xE5), 0.4, None);
                cv.text_in(MARGIN + 2.0, py - 6.0, 50.0, 12.0, 6.8, false, &shape(&fmt_y(frac as f64 * max_v)), 2, rgb(0x55, 0x55, 0x55));
            }

            let n = labels.len();
            let ns = series.len().max(1);
            let group_w = plot_w / n as f32;
            let bw = ((group_w * 0.72) / ns as f32).clamp(2.0, 26.0);
            let step = (n / 12).max(1);
            for i in 0..n {
                let gx = left + i as f32 * group_w + (group_w - bw * ns as f32) / 2.0;
                for (s, (_, c, vals)) in series.iter().enumerate() {
                    let v = vals.get(i).copied().unwrap_or(0.0).max(0.0);
                    let bh = ((v / max_v) as f32).clamp(0.0, 1.0) * plot_h;
                    if bh > 0.3 {
                        cv.fill_rect(gx + s as f32 * bw, plot_bot - bh, (bw - 1.0).max(1.0), bh, *c);
                    }
                }
                if i % step == 0 || i + 1 == n {
                    let t = shape(&labels[i]);
                    let cx = left + (i as f32 + 0.5) * group_w;
                    let tw = cv.fonts.width(&t, 6.5, false);
                    cv.text((cx - tw / 2.0).clamp(left, right - tw), plot_bot + 12.0, 6.5, false, &t, rgb(0x55, 0x55, 0x55));
                }
            }
        });
        self.y += h + 10.0;
    }

    fn table(&mut self, headers: &[&str], weights: &[f32], aligns: &[u8], rows: &[Vec<String>]) {
        if rows.is_empty() || headers.is_empty() {
            return;
        }
        let cw = self.content_w();
        let wsum: f32 = weights.iter().sum::<f32>().max(1.0);
        let col_w: Vec<f32> = weights.iter().map(|w| cw * w / wsum).collect();
        let head_h = 16.0;
        let row_h = 13.5;

        let draw_header = |this: &mut Self| {
            let y = this.y;
            this.draw(|cv| {
                cv.fill_rect(MARGIN, y, cw, head_h, rgb(0x14, 0x7A, 0x42));
                let mut x = MARGIN;
                for (k, h) in headers.iter().enumerate() {
                    cv.text_in(x, y, col_w[k], head_h, 7.2, true, &shape(h), aligns.get(k).copied().unwrap_or(0), rgb(0xFF, 0xFF, 0xFF));
                    x += col_w[k];
                }
            });
            this.y += head_h;
        };

        self.ensure(head_h + row_h * 2.0);
        draw_header(self);

        for (ri, r) in rows.iter().enumerate() {
            if self.y + row_h > self.bottom_limit() {
                self.finish_page();
                self.start_page();
                draw_header(self);
            }
            let y = self.y;
            let is_total = ri + 1 == rows.len() && r.first().is_some_and(|s| s == tr_raw("Total") || s == tr("Total"));
            self.draw(|cv| {
                if is_total {
                    cv.fill_rect(MARGIN, y, cw, row_h, rgb(0xEA, 0xF2, 0xEC));
                } else if ri % 2 == 1 {
                    cv.fill_rect(MARGIN, y, cw, row_h, rgb(0xF7, 0xF9, 0xF8));
                }
                cv.line(&[(MARGIN, y + row_h), (MARGIN + cw, y + row_h)], rgb(0xE2, 0xE6, 0xE3), 0.35, None);
                let mut x = MARGIN;
                for (k, cell) in r.iter().enumerate().take(col_w.len()) {
                    cv.text_in(x, y, col_w[k], row_h, 7.0, is_total, &shape(cell), aligns.get(k).copied().unwrap_or(0), rgb(0x22, 0x22, 0x22));
                    x += col_w[k];
                }
            });
            self.y += row_h;
        }
        self.y += 8.0;
    }

    fn build(mut self) -> Vec<u8> {
        self.finish_page();
        let total = self.pages.len().max(1);
        let (w, h, title, printed) = (self.w, self.h, self.title.clone(), self.printed.clone());
        let grid = rgb(0xCF, 0xD6, 0xD1);
        let dim = rgb(0x55, 0x55, 0x55);
        for i in 0..self.pages.len() {
            let mut cv = Canvas { ops: std::mem::take(&mut self.pages[i]), page_h: h, fonts: &mut self.fonts, rec: None };
            let fy = h - MARGIN - 6.0;
            cv.line(&[(MARGIN, fy - 12.0), (w - MARGIN, fy - 12.0)], grid, 0.5, None);
            cv.text(MARGIN, fy, 7.0, false, &shape(&title), dim);
            let pg = shape(&trf("Page {} of {}", &[&(i + 1).to_string(), &total.to_string()]));
            let pw = cv.fonts.width(&pg, 7.0, false);
            cv.text((w - pw) / 2.0, fy, 7.0, false, &pg, dim);
            let pr = shape(&trf("Printed {}", &[&printed]));
            let prw = cv.fonts.width(&pr, 7.0, false);
            cv.text(w - MARGIN - prw, fy, 7.0, false, &pr, dim);
            self.pages[i] = std::mem::take(&mut cv.ops);
        }
        assemble(&self.fonts, &self.pages, &self.title, w, h)
    }
}

/// Export any built-in report (S-Curve, Payment Schedule, Earned Value, Cash Flow, Cost Overview, ...)
/// as a vector PDF with charts and tables.
pub fn write_report_pdf(path: &Path, app: &App, kind: crate::reports::ReportKind) -> Result<(), String> {
    let bytes = report_pdf_bytes(app, kind);
    std::fs::write(path, bytes).map_err(|e| format!("Cannot write the PDF file: {e}"))
}

pub fn report_pdf_bytes(app: &App, kind: crate::reports::ReportKind) -> Vec<u8> {
    use crate::reports::ReportKind;
    let doc = &app.doc;
    let today = chrono::Local::now().date_naive();
    let status = doc.status_date.unwrap_or(today);
    let money = |v: f64| crate::util::fmt_money(v);
    let pct = |v: f64| format!("{v:.2}%");
    let month_str = |d: NaiveDate| format!("{} {:02}", app.loc.month_abbr(d), app.loc.year(d).rem_euclid(100));
    let proj_title = if !doc.title.trim().is_empty() {
        doc.title.trim().to_string()
    } else {
        app.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Project1".into())
    };
    let report_title = format!("{} — {}", tr_raw(kind.label()), proj_title);
    let mut sub = vec![format!("{} - {}", app.fmt_date(doc.start), app.fmt_finish(doc.finish_date()))];
    if !doc.company.trim().is_empty() {
        sub.push(doc.company.trim().to_string());
    }
    if !doc.manager.trim().is_empty() {
        sub.push(format!("{} {}", tr_raw("Manager:"), doc.manager.trim()));
    }
    sub.push(trf("Status as of {}", &[&app.loc.long_date(status)]));

    let mut pdf = ReportPdf::new(report_title, sub.join("   ·   "), app.loc.long_date(today));
    let blue = rgb(0x2B, 0x6C, 0xB0);
    let green = rgb(0x14, 0x7A, 0x42);
    let orange = rgb(0xD9, 0x77, 0x06);
    let grey = rgb(0x70, 0x70, 0x70);

    match kind {
        ReportKind::SCurve => {
            let sc = crate::scurve::compute(doc, status, 0, 0);
            let var = sc.actual_at_status - sc.plan_at_status;
            pdf.kpis(&[
                (pct(sc.plan_at_status), tr_raw("Planned (to status date)").into()),
                (pct(sc.actual_at_status), tr_raw("Actual").into()),
                (format!("{:+.2}%", var), tr_raw(if var >= 0.0 { "Ahead of plan" } else { "Behind plan" }).into()),
                (tr_raw(sc.basis.label()).into(), tr_raw("Weight by:").into()),
            ]);
            let labels: Vec<String> = sc.ends.iter().enumerate().map(|(k, d)| {
                if k == 0 {
                    tr_raw("Start").to_string()
                } else {
                    let prev = *d - chrono::Duration::days(1);
                    if sc.weekly { app.fmt_date(prev) } else { month_str(prev) }
                }
            }).collect();
            let mut series: Vec<(&str, Rgb, Vec<f64>)> = vec![(tr_raw("Planned"), blue, sc.plan.clone())];
            if let Some(cur) = &sc.current {
                series.push((tr_raw("Current schedule"), grey, cur.clone()));
            }
            series.push((tr_raw("Actual"), green, sc.actual.clone()));
            pdf.heading(tr_raw("S-Curve"));
            pdf.line_chart(190.0, &labels, &series, &|v| format!("{v:.0}%"));

            pdf.heading(tr_raw("Progress by period"));
            let mut rows = Vec::new();
            for k in 1..sc.ends.len() {
                let p_cum = sc.plan[k];
                let p_per = p_cum - sc.plan[k - 1];
                let (a_per, a_cum, v_s) = if k < sc.actual.len() {
                    let ac = sc.actual[k];
                    (pct(ac - sc.actual[k - 1]), pct(ac), format!("{:+.2}%", ac - p_cum))
                } else {
                    (String::new(), String::new(), String::new())
                };
                rows.push(vec![labels[k].clone(), pct(p_per), pct(p_cum), a_per, a_cum, v_s]);
            }
            pdf.table(
                &[tr_raw("Period"), tr_raw("Planned"), tr_raw("Cumulative Planned"), tr_raw("Actual"), tr_raw("Cumulative Actual"), tr_raw("Variance")],
                &[1.4, 1.0, 1.2, 1.0, 1.2, 1.0],
                &[0, 2, 2, 2, 2, 2],
                &rows,
            );
            if !sc.groups.is_empty() {
                pdf.heading(tr_raw("Weight and progress of each phase"));
                let grows: Vec<Vec<String>> = sc.groups.iter().map(|g| vec![g.name.clone(), pct(g.weight), pct(g.plan), pct(g.actual), format!("{:+.2}%", g.actual - g.plan)]).collect();
                pdf.table(
                    &[tr_raw("Name"), tr_raw("Weight"), tr_raw("Planned"), tr_raw("Actual"), tr_raw("Variance")],
                    &[3.0, 1.0, 1.0, 1.0, 1.0],
                    &[0, 2, 2, 2, 2],
                    &grows,
                );
            }
        }
        ReportKind::Payments => {
            let s = crate::payments::schedule(doc, status);
            pdf.kpis(&[
                (money(s.contract), tr_raw("Contract value").into()),
                (money(s.due_net), tr_raw("Ready to bill (net)").into()),
                (money(s.paid_net), tr_raw("Received (net)").into()),
                (money(s.net_total - s.paid_net), tr_raw("Still to receive (net)").into()),
            ]);
            if crate::i18n::is_thai() && s.contract > 0.0 {
                pdf.note(&format!("({})", crate::thai::baht_text(s.contract)));
            }
            pdf.heading(tr_raw("Installments"));
            let mut rows = Vec::new();
            if s.advance_amount > 0.0 {
                rows.push(vec![tr_raw("Advance payment").into(), tr_raw("Contract signed").into(), app.fmt_date(doc.start), pct(doc.payments.advance_pct), money(s.advance_amount), String::new(), String::new(), money(s.advance_amount), String::new()]);
            }
            for r in &s.rows {
                let due = r.due.map(|d| app.fmt_date(d)).unwrap_or_default();
                rows.push(vec![r.name.clone(), r.condition.clone(), due, pct(r.pct), money(r.amount), money(-r.advance), money(-r.retention), money(r.net), tr_raw(r.status.label()).into()]);
            }
            rows.push(vec![
                tr_raw("Total").into(),
                String::new(),
                String::new(),
                pct(s.pct_sum),
                money(s.rows.iter().map(|r| r.amount).sum()),
                money(-s.rows.iter().map(|r| r.advance).sum::<f64>()),
                money(-s.retention_total),
                money(s.net_total + s.advance_amount),
                String::new(),
            ]);
            pdf.table(
                &[tr_raw("Installment"), tr_raw("Due when this task is done"), tr_raw("Due"), tr_raw("Share of contract"), tr_raw("Amount"), tr_raw("Advance recovered"), tr_raw("Retention"), tr_raw("Net"), tr_raw("Status")],
                &[1.2, 2.0, 0.9, 0.7, 1.0, 0.9, 0.9, 1.0, 1.0],
                &[0, 0, 1, 2, 2, 2, 2, 2, 1],
                &rows,
            );
            let cf = crate::reports::compute_cash_flow(doc, status);
            let labels: Vec<String> = cf.rows.iter().map(|r| month_str(r.month)).collect();
            pdf.heading(tr_raw("Money in and out"));
            pdf.line_chart(
                170.0,
                &labels,
                &[(tr_raw("Money in (net)"), green, cf.rows.iter().map(|r| r.cum_payment_in).collect()), (tr_raw("Cumulative Cost"), orange, cf.rows.iter().map(|r| r.cum_cost_out).collect())],
                &money,
            );
        }
        ReportKind::EarnedValue => {
            let ev = crate::reports::compute_earned_value(doc, status);
            pdf.kpis(&[
                (money(ev.pv), tr_raw("Planned Value (PV)").into()),
                (money(ev.ev), tr_raw("Earned Value (EV)").into()),
                (money(ev.ac), tr_raw("Actual Cost (AC)").into()),
                (format!("{:.2}", ev.spi), tr_raw("SPI").into()),
                (format!("{:.2}", ev.cpi), tr_raw("CPI").into()),
                (money(ev.eac), tr_raw("EAC").into()),
            ]);
            let labels: Vec<String> = ev.months.iter().map(|d| month_str(*d)).collect();
            pdf.heading(tr_raw("Earned Value over time"));
            pdf.line_chart(190.0, &labels, &[(tr_raw("PV (BCWS)"), blue, ev.pvs.clone()), (tr_raw("EV (BCWP)"), green, ev.evs.clone()), (tr_raw("AC (ACWP)"), orange, ev.acs.clone())], &money);
            pdf.heading(tr_raw("Earned Value by Month"));
            let rows: Vec<Vec<String>> = ev.months.iter().enumerate().map(|(k, d)| {
                let pv_v = ev.pvs.get(k).copied().unwrap_or(0.0);
                let ev_s = ev.evs.get(k).map(|v| money(*v)).unwrap_or_default();
                let ac_s = ev.acs.get(k).map(|v| money(*v)).unwrap_or_default();
                vec![month_str(*d), money(pv_v), ev_s, ac_s]
            }).collect();
            pdf.table(&[tr_raw("Month"), tr_raw("PV (BCWS)"), tr_raw("EV (BCWP)"), tr_raw("AC (ACWP)")], &[1.4, 1.2, 1.2, 1.2], &[0, 2, 2, 2], &rows);
        }
        ReportKind::CashFlow => {
            let cf = crate::reports::compute_cash_flow(doc, status);
            if cf.has_payments {
                pdf.kpis(&[
                    (money(cf.total_cost), tr_raw("Total Cost").into()),
                    (money(cf.total_payment_in), tr_raw("Total Payment In").into()),
                    (money(cf.net_total), tr_raw("Net Cash Flow").into()),
                    (money(cf.min_cum_net), tr_raw("Peak Cash Deficit").into()),
                ]);
            } else {
                pdf.kpis(&[(money(cf.total_cost), tr_raw("Total Cost").into())]);
            }
            let labels: Vec<String> = cf.rows.iter().map(|r| month_str(r.month)).collect();
            let cost: Vec<f64> = cf.rows.iter().map(|r| r.cost_out).collect();
            let cum_cost: Vec<f64> = cf.rows.iter().map(|r| r.cum_cost_out).collect();
            if cf.has_payments {
                let pin: Vec<f64> = cf.rows.iter().map(|r| r.payment_in).collect();
                let cum_in: Vec<f64> = cf.rows.iter().map(|r| r.cum_payment_in).collect();
                pdf.heading(tr_raw("Cash flow by month"));
                pdf.bar_chart(165.0, &labels, &[(tr_raw("Payment In"), green, pin), (tr_raw("Cost Out"), blue, cost)], &money);
                pdf.heading(tr_raw("Cumulative Cash Flow"));
                pdf.line_chart(165.0, &labels, &[(tr_raw("Cumulative Payment In"), green, cum_in), (tr_raw("Cumulative Cost"), orange, cum_cost)], &money);
                pdf.heading(tr_raw("Monthly Cash Flow Forecast"));
                let mut rows: Vec<Vec<String>> = cf.rows.iter().map(|r| vec![month_str(r.month), money(r.cost_out), money(r.cum_cost_out), money(r.payment_in), money(r.cum_payment_in), money(r.net), money(r.cum_net)]).collect();
                rows.push(vec![tr_raw("Total").into(), money(cf.total_cost), money(cf.total_cost), money(cf.total_payment_in), money(cf.total_payment_in), money(cf.net_total), money(cf.net_total)]);
                pdf.table(
                    &[tr_raw("Month"), tr_raw("Cost Out"), tr_raw("Cumulative Cost"), tr_raw("Payment In"), tr_raw("Cumulative Payment In"), tr_raw("Net Cash Flow"), tr_raw("Cumulative Net")],
                    &[1.1, 1.0, 1.1, 1.0, 1.2, 1.0, 1.1],
                    &[0, 2, 2, 2, 2, 2, 2],
                    &rows,
                );
            } else {
                pdf.heading(tr_raw("Cost by month"));
                pdf.bar_chart(170.0, &labels, &[(tr_raw("Cost"), blue, cost)], &money);
                pdf.heading(tr_raw("Cumulative Cost"));
                pdf.line_chart(165.0, &labels, &[(tr_raw("Cumulative Cost"), orange, cum_cost)], &money);
                let mut rows: Vec<Vec<String>> = cf.rows.iter().map(|r| vec![month_str(r.month), money(r.cost_out), money(r.cum_cost_out)]).collect();
                rows.push(vec![tr_raw("Total").into(), money(cf.total_cost), money(cf.total_cost)]);
                pdf.table(&[tr_raw("Month"), tr_raw("Cost"), tr_raw("Cumulative Cost")], &[1.4, 1.2, 1.2], &[0, 2, 2], &rows);
            }
        }
        ReportKind::CostOverview => {
            let lv: Vec<&crate::model::Task> = doc.tasks.iter().filter(|t| !t.is_summary && t.active).collect();
            let total: f64 = lv.iter().map(|t| t.cost).sum();
            let actual: f64 = lv.iter().map(|t| t.actual_cost).sum();
            let rem = (total - actual).max(0.0);
            let base: f64 = lv.iter().filter_map(|t| t.baseline(0).and_then(|b| b.cost)).sum();
            pdf.kpis(&[
                (money(total), tr_raw("Total Cost").into()),
                (money(actual), tr_raw("Actual Cost").into()),
                (money(rem), tr_raw("Remaining Cost").into()),
                (money(base), tr_raw("Baseline Cost").into()),
                (money(total - base), tr_raw("Cost Variance").into()),
            ]);
            let top: Vec<&crate::model::Task> = doc.tasks.iter().filter(|t| t.outline_level == 1 && t.active).take(12).collect();
            if !top.is_empty() {
                pdf.heading(tr_raw("Cost by Phase"));
                let labels: Vec<String> = top.iter().map(|t| t.name.clone()).collect();
                let vals: Vec<f64> = top.iter().map(|t| t.cost).collect();
                pdf.bar_chart(180.0, &labels, &[(tr_raw("Cost"), blue, vals)], &money);
            }
            pdf.heading(tr_raw("Task Cost Summary"));
            let rows: Vec<Vec<String>> = doc.tasks.iter().filter(|t| t.active).map(|t| {
                let bc = t.baseline(0).and_then(|b| b.cost).unwrap_or(0.0);
                vec![t.name.clone(), format!("{}%", t.percent_complete), money(t.cost), money(t.actual_cost), money(bc), money(t.cost - bc)]
            }).collect();
            pdf.table(&[tr_raw("Task Name"), tr_raw("% Complete"), tr_raw("Cost"), tr_raw("Actual Cost"), tr_raw("Baseline Cost"), tr_raw("Cost Variance")], &[2.8, 0.8, 1.1, 1.1, 1.1, 1.1], &[0, 2, 2, 2, 2, 2], &rows);
        }
        ReportKind::ScheduleHealth => {
            let h = crate::health::audit(doc, status);
            let fails = h.checks.iter().filter(|c| c.severity == crate::health::Severity::Fail).count();
            let warns = h.checks.iter().filter(|c| c.severity == crate::health::Severity::Warn).count();
            pdf.kpis(&[
                (format!("{}/100", h.score), tr_raw("Health Score").into()),
                (h.total_leaves.to_string(), tr_raw("Tasks checked").into()),
                (fails.to_string(), tr_raw("Failed checks").into()),
                (warns.to_string(), tr_raw("Warnings").into()),
                (h.issues.len().to_string(), tr_raw("Issues found").into()),
            ]);
            pdf.heading(tr_raw("Audit Metrics"));
            let mrows: Vec<Vec<String>> = h
                .checks
                .iter()
                .map(|m| vec![tr_raw(m.name).into(), tr_raw(m.severity.label()).into(), format!("{} / {}", m.count, m.total), format!("{:.1}%", m.pct), m.target.into()])
                .collect();
            pdf.table(&[tr_raw("Check"), tr_raw("Status"), tr_raw("Count"), "%", tr_raw("Target")], &[2.4, 0.9, 1.0, 0.8, 1.0], &[0, 1, 2, 2, 1], &mrows);
            if !h.issues.is_empty() {
                pdf.heading(tr_raw("Issues to Review"));
                let irows: Vec<Vec<String>> = h
                    .issues
                    .iter()
                    .map(|it| vec![it.task_name.clone(), tr_raw(it.category).into(), tr_raw(it.severity.label()).into(), it.detail.clone()])
                    .collect();
                pdf.table(&[tr_raw("Task / Resource"), tr_raw("Category"), tr_raw("Severity"), tr_raw("Detail")], &[2.4, 1.5, 0.8, 2.3], &[0, 0, 1, 0], &irows);
            }
        }
        ReportKind::Lookahead => {
            let (horizon, list) = crate::reports::lookahead_tasks(doc, status, app.lookahead_weeks);
            let in_prog = list.iter().filter(|t| t.percent_complete > 0 || t.start <= status).count();
            let starting = list.iter().filter(|t| t.start > status).count();
            let crit = list.iter().filter(|t| t.critical).count();
            pdf.kpis(&[
                (list.len().to_string(), tr_raw("Tasks in window").into()),
                (in_prog.to_string(), tr_raw("Active / In Progress").into()),
                (starting.to_string(), tr_raw("Starting Soon").into()),
                (crit.to_string(), tr_raw("Critical").into()),
            ]);
            pdf.note(&trf("Window: {} to {}", &[&app.fmt_date(status), &app.fmt_date(horizon)]));
            pdf.heading(tr_raw("Lookahead Tasks"));
            let rows: Vec<Vec<String>> = list
                .iter()
                .map(|t| {
                    let st = if t.finish < status {
                        tr_raw("Late")
                    } else if t.start <= status {
                        tr_raw("In Progress")
                    } else {
                        tr_raw("Starting Soon")
                    };
                    vec![
                        t.name.clone(),
                        st.into(),
                        app.fmt_date(t.start),
                        app.fmt_finish(t.finish),
                        app.task_duration_text(t),
                        format!("{}%", t.percent_complete),
                        if t.critical { tr_raw("Yes").into() } else { String::new() },
                        doc.resource_names(t),
                    ]
                })
                .collect();
            pdf.table(
                &[tr_raw("Name"), tr_raw("Status"), tr_raw("Start"), tr_raw("Finish"), tr_raw("Duration"), tr_raw("% Complete"), tr_raw("Critical"), tr_raw("Resources")],
                &[2.5, 1.0, 0.9, 0.9, 0.8, 0.7, 0.6, 1.6],
                &[0, 1, 1, 1, 2, 2, 1, 0],
                &rows,
            );
        }
        ReportKind::RiskRegister => {
            let open = doc.risks.iter().filter(|r| r.status == crate::model::RiskStatus::Open).count();
            let high = doc.risks.iter().filter(|r| r.status == crate::model::RiskStatus::Open && r.score() >= 15).count();
            pdf.kpis(&[
                (doc.risks.len().to_string(), tr_raw("Risks").into()),
                (open.to_string(), tr_raw("Open Risks").into()),
                (high.to_string(), tr_raw("High Open Risks").into()),
            ]);
            pdf.heading(tr_raw("Risk Register & Issue Log"));
            let mut sorted = doc.risks.clone();
            sorted.sort_by(|a, b| b.score().cmp(&a.score()));
            let rows: Vec<Vec<String>> = sorted
                .iter()
                .map(|r| {
                    let tn = r.task_uid.and_then(|u| doc.index_of_uid(u)).map(|i| doc.tasks[i].name.clone()).unwrap_or_default();
                    vec![r.title.clone(), r.category.clone(), format!("{}x{}={}", r.probability, r.impact, r.score()), tr_raw(r.status.label()).into(), r.owner.clone(), tn, r.mitigation.clone()]
                })
                .collect();
            pdf.table(&[tr_raw("Title"), tr_raw("Category"), tr_raw("Risk Score"), tr_raw("Status"), tr_raw("Owner"), tr_raw("Linked Task"), tr_raw("Mitigation")], &[1.8, 1.0, 0.8, 0.8, 1.0, 1.5, 2.2], &[0, 0, 1, 1, 0, 0, 0], &rows);
        }
        ReportKind::WeeklyProgress => {
            let week_ago = status - chrono::Duration::days(7);
            let next_week = status + chrono::Duration::days(7);
            let sc = crate::scurve::compute(doc, status, 0, 0);
            let pay = crate::payments::schedule(doc, status);
            let lv: Vec<&crate::model::Task> = doc.tasks.iter().filter(|t| !t.is_summary && t.active).collect();
            let completed: Vec<&crate::model::Task> = lv.iter().copied().filter(|t| t.percent_complete >= 100 && t.finish >= week_ago && t.finish <= status).collect();
            let active: Vec<&crate::model::Task> = lv.iter().copied().filter(|t| t.percent_complete < 100 && t.start <= status).collect();
            let upcoming: Vec<&crate::model::Task> = lv.iter().copied().filter(|t| t.percent_complete < 100 && t.start > status && t.start <= next_week).collect();
            pdf.kpis(&[
                (pct(sc.actual_at_status), tr_raw("Actual").into()),
                (pct(sc.plan_at_status), tr_raw("Planned").into()),
                (completed.len().to_string(), tr_raw("Completed This Week").into()),
                (active.iter().filter(|t| t.finish < status).count().to_string(), tr_raw("Late Tasks").into()),
                (money(pay.due_net), tr_raw("Ready to bill (net)").into()),
            ]);
            let to_rows = |list: &[&crate::model::Task]| -> Vec<Vec<String>> {
                list.iter().map(|t| vec![t.name.clone(), app.fmt_date(t.start), app.fmt_finish(t.finish), format!("{}%", t.percent_complete), doc.resource_names(t)]).collect()
            };
            for (h, list) in [(tr_raw("Completed This Week"), &completed), (tr_raw("Active & Late Tasks"), &active), (tr_raw("Planned Next Week"), &upcoming)] {
                if !list.is_empty() {
                    pdf.heading(h);
                    pdf.table(&[tr_raw("Name"), tr_raw("Start"), tr_raw("Finish"), tr_raw("% Complete"), tr_raw("Resources")], &[3.0, 1.0, 1.0, 0.8, 1.8], &[0, 1, 1, 2, 0], &to_rows(list));
                }
            }
        }
        ReportKind::GroupCostSummary => {
            let groups = crate::reports::compute_group_costs(doc);
            let tot: f64 = groups.iter().map(|g| g.total_cost).sum();
            let act: f64 = groups.iter().map(|g| g.actual_cost).sum();
            let rem: f64 = groups.iter().map(|g| g.remaining_cost).sum();
            pdf.kpis(&[
                (groups.len().to_string(), tr_raw("Groups / Subcontractors").into()),
                (money(tot), tr_raw("Total Cost").into()),
                (money(act), tr_raw("Actual Cost").into()),
                (money(rem), tr_raw("Remaining Cost").into()),
            ]);
            if !groups.is_empty() {
                let labels: Vec<String> = groups.iter().take(12).map(|g| g.group.clone()).collect();
                pdf.heading(tr_raw("Cost by Resource Group"));
                pdf.bar_chart(170.0, &labels, &[(tr_raw("Total Cost"), blue, groups.iter().take(12).map(|g| g.total_cost).collect()), (tr_raw("Actual Cost"), green, groups.iter().take(12).map(|g| g.actual_cost).collect())], &money);
            }
            let mut rows: Vec<Vec<String>> = groups
                .iter()
                .map(|g| vec![g.group.clone(), g.tasks.to_string(), format!("{:.1} hrs", g.work_hours), money(g.total_cost), money(g.actual_cost), money(g.remaining_cost)])
                .collect();
            rows.push(vec![tr_raw("Total").into(), groups.iter().map(|g| g.tasks).sum::<usize>().to_string(), format!("{:.1} hrs", groups.iter().map(|g| g.work_hours).sum::<f64>()), money(tot), money(act), money(rem)]);
            pdf.table(&[tr_raw("Group / Subcontractor"), tr_raw("Tasks"), tr_raw("Work"), tr_raw("Total Cost"), tr_raw("Actual Cost"), tr_raw("Remaining Cost")], &[2.6, 0.8, 1.0, 1.2, 1.2, 1.2], &[0, 2, 2, 2, 2, 2], &rows);
        }
        _ => {
            let lv: Vec<&crate::model::Task> = doc.tasks.iter().filter(|t| !t.is_summary && t.active).collect();
            let done = lv.iter().filter(|t| t.percent_complete >= 100).count();
            let total_cost: f64 = lv.iter().map(|t| t.cost).sum();
            let avg_pct = if lv.is_empty() { 0.0 } else { lv.iter().map(|t| t.percent_complete as f64).sum::<f64>() / lv.len() as f64 };
            pdf.kpis(&[
                (lv.len().to_string(), tr_raw("Tasks ").trim().into()),
                (done.to_string(), tr_raw("Complete").into()),
                (pct(avg_pct), tr_raw("% Complete").into()),
                (money(total_cost), tr_raw("Total Cost").into()),
            ]);
            let rows: Vec<Vec<String>> = doc.tasks.iter().filter(|t| t.active).map(|t| {
                vec![t.name.clone(), app.task_duration_text(t), app.fmt_date(t.start), app.fmt_finish(t.finish), format!("{}%", t.percent_complete), money(t.cost)]
            }).collect();
            pdf.table(&[tr_raw("Task Name"), tr_raw("Duration"), tr_raw("Start"), tr_raw("Finish"), tr_raw("% Complete"), tr_raw("Cost")], &[2.8, 0.9, 1.0, 1.0, 0.8, 1.1], &[0, 2, 1, 1, 2, 2], &rows);
        }
    }

    pdf.build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excel_sheet_names_are_valid() {
        assert_eq!(excel_sheet_name("งวดงาน/งวดเงิน"), "งวดงาน-งวดเงิน");
        assert_eq!(excel_sheet_name("a\\b?c"), "a-b c");
        assert_eq!(excel_sheet_name(&"x".repeat(40)).chars().count(), 31);
    }

    #[test]
    fn xlsx_exports_cost_baseline_scurve_and_payments() {
        use crate::model::{Baseline, Payment, PaymentPlan};
        let ctx = eframe::egui::Context::default();
        let mut app = App::with_ctx(&ctx, None);
        let mut p = Project::new();
        p.tasks.clear();
        let d = NaiveDate::from_ymd_opt(2026, 3, 2).unwrap();
        p.start = d;
        for (k, name) in ["Foundation", "Structure", "Roof"].iter().enumerate() {
            let mut t = p.new_task(name);
            t.start = d + chrono::Duration::days(k as i64 * 3);
            t.fixed_cost = 1000.0 * (k + 1) as f64;
            p.tasks.push(t);
        }
        crate::schedule::schedule(&mut p).unwrap();
        let t0 = &mut p.tasks[0];
        t0.set_baseline(Baseline { number: 0, start: Some(d.and_hms_opt(8, 0, 0).unwrap()), finish: Some(d.and_hms_opt(17, 0, 0).unwrap()), cost: Some(777.0), ..Default::default() });
        let target = p.tasks[1].uid;
        p.status_date = Some(d + chrono::Duration::days(4));
        p.payments = PaymentPlan {
            contract_value: 100_000.0,
            advance_pct: 10.0,
            retention_pct: 5.0,
            items: vec![Payment { name: "Installment 1".into(), percent: 40.0, task_uid: Some(target), ..Default::default() }, Payment { name: "Installment 2".into(), percent: 60.0, ..Default::default() }],
            ..Default::default()
        };
        app.doc = p;
        app.recalc();
        let data = app.export_data(false);
        assert!(data.scurve.is_some());
        assert!(data.payments.is_some());
        assert_eq!(data.rows[0].baseline_cost, Some(777.0));

        let path = std::env::temp_dir().join(format!("neramit-export-test-{}.xlsx", std::process::id()));
        write_xlsx(&path, &data).unwrap();
        let sheets = crate::boq::read_xlsx(&std::fs::read(&path).unwrap()).unwrap();
        let _ = std::fs::remove_file(&path);
        // Tasks, Resources, S-Curve, Payment Schedule, Cash Flow, Project
        assert!(sheets.len() >= 6, "{:?}", sheets.iter().map(|s| &s.name).collect::<Vec<_>>());
        let has_num = |s: &crate::boq::Sheet, v: f64| s.rows.iter().flatten().any(|c| matches!(c, crate::boq::Val::Num(x) if (*x - v).abs() < 1e-6));
        // the task sheet holds fixed costs and the baseline cost
        assert!(sheets.iter().any(|s| has_num(s, 3000.0) && has_num(s, 777.0)));
        // the payment sheet holds the contract value
        assert!(sheets.iter().any(|s| has_num(s, 100_000.0)));
        assert!(sheets.iter().all(|s| !s.name.contains('/')));

        // Vector Report PDF generation for all key report types
        for kind in [
            crate::reports::ReportKind::SCurve,
            crate::reports::ReportKind::Payments,
            crate::reports::ReportKind::EarnedValue,
            crate::reports::ReportKind::CashFlow,
            crate::reports::ReportKind::CostOverview,
        ] {
            let bytes = report_pdf_bytes(&app, kind);
            assert!(bytes.starts_with(b"%PDF-1.4"), "{kind:?} header");
            assert!(bytes.len() > 1000, "{kind:?} non-empty");
        }
    }

    #[test]
    fn last_page_keeps_room_for_signatures() {
        assert_eq!(paginate(0, 30, SIGN_H), vec![0]);
        assert_eq!(paginate(10, 30, SIGN_H), vec![10]);
        // 7 rows of 13 pt are reserved: a last page of 28 rows shares them with one more page
        assert_eq!(paginate(58, 30, SIGN_H), vec![30, 14, 14]);
        assert_eq!(paginate(58, 30, 0.0), vec![30, 28]);
        for n in 0..200 {
            let p = paginate(n, 30, SIGN_H);
            assert_eq!(p.iter().sum::<usize>(), n);
            assert!(*p.last().unwrap() <= 30 - 7, "{n}: {p:?}");
        }
    }

    #[test]
    fn subset_keeps_glyph_numbering() {
        let f = PdfFont::new(crate::theme::NOTO_THAI, "t");
        let g = f.glyph('ก');
        let keep: BTreeSet<u16> = [g].into_iter().collect();
        let sub = subset_ttf(f.data, &keep);
        let face = ttf_parser::Face::parse(&sub, 0).expect("subset parses");
        assert_eq!(face.number_of_glyphs(), f.face.number_of_glyphs());
        assert!(face.outline_glyph(ttf_parser::GlyphId(g), &mut NullOutline).is_some());
        assert!(sub.len() < f.data.len());
    }

    struct NullOutline;
    impl ttf_parser::OutlineBuilder for NullOutline {
        fn move_to(&mut self, _: f32, _: f32) {}
        fn line_to(&mut self, _: f32, _: f32) {}
        fn quad_to(&mut self, _: f32, _: f32, _: f32, _: f32) {}
        fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {}
        fn close(&mut self) {}
    }
}
