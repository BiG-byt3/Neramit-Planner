//! Self-contained, offline-ready Interactive Executive HTML Dashboard export.
//! Generates a single `.html` file (with inline CSS, SVG charts, and vanilla JS filtering)
//! that can be shared via LINE / Email and opened on any phone or browser without installing software.

use crate::app::App;
use crate::i18n::tr_raw;
use crate::model::RiskStatus;
use std::fmt::Write as _;
use std::path::Path;

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

fn svg_line_chart(labels: &[String], series: &[(&str, &str, Vec<f64>)], fmt_y: impl Fn(f64) -> String) -> String {
    if labels.is_empty() {
        return String::new();
    }
    let (w, h) = (760.0_f32, 230.0_f32);
    let (left, right, top, bot) = (64.0_f32, w - 16.0, 26.0_f32, h - 28.0);
    let (pw, ph) = (right - left, bot - top);
    let max_v = series.iter().flat_map(|s| s.2.iter().copied()).fold(0.0_f64, f64::max).max(1.0) * 1.1;
    let min_v = series.iter().flat_map(|s| s.2.iter().copied()).fold(0.0_f64, f64::min).min(0.0);
    let span = (max_v - min_v).max(1.0);
    let n = labels.len();
    let x_of = |i: usize| if n <= 1 { left + pw / 2.0 } else { left + pw * (i as f32 / (n - 1) as f32) };
    let y_of = |v: f64| bot - (((v - min_v) / span) as f32).clamp(0.0, 1.0) * ph;

    let mut s = format!("<svg viewBox=\"0 0 {w} {h}\" class=\"chart\" role=\"img\">");
    // legend
    let mut lx = left;
    for (name, col, _) in series {
        let _ = write!(s, "<rect x=\"{lx:.1}\" y=\"6\" width=\"12\" height=\"6\" rx=\"2\" fill=\"{col}\"/>");
        let _ = write!(s, "<text x=\"{:.1}\" y=\"13\" class=\"leg\">{}</text>", lx + 16.0, esc(name));
        lx += 130.0;
    }
    // gridlines
    for i in 0..=4 {
        let frac = i as f32 / 4.0;
        let py = bot - frac * ph;
        let val = min_v + frac as f64 * span;
        let _ = write!(s, "<line x1=\"{left:.1}\" y1=\"{py:.1}\" x2=\"{right:.1}\" y2=\"{py:.1}\" class=\"grid\"/>");
        let _ = write!(s, "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\" class=\"ax\">{}</text>", left - 6.0, py + 3.5, esc(&fmt_y(val)));
    }
    // x labels
    let step = (n / 10).max(1);
    for (i, lab) in labels.iter().enumerate() {
        if i % step == 0 || i + 1 == n {
            let _ = write!(s, "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" class=\"ax\">{}</text>", x_of(i), bot + 16.0, esc(lab));
        }
    }
    // polylines + points
    for (_, col, vals) in series {
        if vals.len() >= 2 {
            let pts: String = vals.iter().enumerate().map(|(i, v)| format!("{:.1},{:.1}", x_of(i), y_of(*v))).collect::<Vec<_>>().join(" ");
            let _ = write!(s, "<polyline fill=\"none\" stroke=\"{col}\" stroke-width=\"2.4\" points=\"{pts}\"/>");
        }
        for (i, v) in vals.iter().enumerate() {
            let _ = write!(s, "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"3\" fill=\"{col}\"><title>{}: {}</title></circle>", x_of(i), y_of(*v), esc(&labels[i]), esc(&fmt_y(*v)));
        }
    }
    s.push_str("</svg>");
    s
}

pub fn build_html(app: &App) -> String {
    let doc = &app.doc;
    let today = chrono::Local::now().date_naive();
    let status = doc.status_date.unwrap_or(today);
    let money = |v: f64| crate::util::fmt_money(v);
    let pct = |v: f64| format!("{v:.1}%");
    let month_str = |d: chrono::NaiveDate| format!("{} {:02}", app.loc.month_abbr(d), app.loc.year(d).rem_euclid(100));

    let title = if !doc.title.trim().is_empty() {
        doc.title.trim().to_string()
    } else {
        app.doc_name()
    };

    let sc = crate::scurve::compute(doc, status, 0, 0);
    let cf = crate::reports::compute_cash_flow(doc, status);
    let pay = crate::payments::schedule(doc, status);
    let health = crate::health::audit(doc, status);
    let (horizon, lookahead) = crate::reports::lookahead_tasks(doc, status, app.lookahead_weeks);
    let high_risks = doc.risks.iter().filter(|r| r.status == RiskStatus::Open && r.score() >= 15).count();

    let sc_labels: Vec<String> = sc
        .ends
        .iter()
        .enumerate()
        .map(|(k, d)| {
            if k == 0 {
                tr_raw("Start").to_string()
            } else {
                let prev = *d - chrono::Duration::days(1);
                if sc.weekly { app.fmt_date(prev) } else { month_str(prev) }
            }
        })
        .collect();
    let sc_svg = svg_line_chart(&sc_labels, &[(tr_raw("Planned"), "#2563EB", sc.plan.clone()), (tr_raw("Actual"), "#147A42", sc.actual.clone())], |v| format!("{v:.0}%"));

    let cf_labels: Vec<String> = cf.rows.iter().map(|r| month_str(r.month)).collect();
    let cf_series: Vec<(&str, &str, Vec<f64>)> = if cf.has_payments {
        vec![
            (tr_raw("Cumulative Payment In"), "#147A42", cf.rows.iter().map(|r| r.cum_payment_in).collect()),
            (tr_raw("Cumulative Cost"), "#EA580C", cf.rows.iter().map(|r| r.cum_cost_out).collect()),
        ]
    } else {
        vec![(tr_raw("Cumulative Cost"), "#EA580C", cf.rows.iter().map(|r| r.cum_cost_out).collect())]
    };
    let cf_svg = svg_line_chart(&cf_labels, &cf_series, |v| money(v));

    let mut html = String::with_capacity(24_000);
    let _ = write!(
        html,
        r#"<!DOCTYPE html>
<html lang="th">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title_esc} — Neramit Planner Dashboard</title>
<style>
:root{{--bg:#f5f7f6;--card:#fff;--ink:#1e293b;--dim:#64748b;--line:#e2e8f0;--accent:#147a42;--warn:#d97706;--bad:#dc2626}}
.dark{{--bg:#14181d;--card:#1e232a;--ink:#e6edf3;--dim:#94a3b8;--line:#2f3742;--accent:#3db86f}}
*{{box-sizing:border-box}}
body{{margin:0;font-family:system-ui,-apple-system,"Segoe UI","Noto Sans Thai",sans-serif;background:var(--bg);color:var(--ink);line-height:1.45}}
.wrap{{max-width:1180px;margin:0 auto;padding:20px 16px 48px}}
header{{display:flex;flex-wrap:wrap;justify-content:space-between;align-items:center;gap:12px;border-bottom:3px solid var(--accent);padding-bottom:14px;margin-bottom:20px}}
h1{{margin:0;font-size:1.55rem;color:var(--accent)}}
.sub{{color:var(--dim);font-size:.9rem;margin-top:4px}}
.btn{{border:1px solid var(--line);background:var(--card);color:var(--ink);padding:6px 12px;border-radius:6px;cursor:pointer;font-size:.85rem}}
.btn.active{{background:var(--accent);color:#fff;border-color:var(--accent)}}
.kpis{{display:grid;grid-template-columns:repeat(auto-fit,minmax(175px,1fr));gap:12px;margin-bottom:20px}}
.kpi{{background:var(--card);border:1px solid var(--line);border-radius:10px;padding:14px 16px}}
.kpi .v{{font-size:1.45rem;font-weight:700;color:var(--accent)}}
.kpi .l{{font-size:.82rem;color:var(--dim);margin-top:2px}}
.grid2{{display:grid;grid-template-columns:repeat(auto-fit,minmax(340px,1fr));gap:16px;margin-bottom:20px}}
.card{{background:var(--card);border:1px solid var(--line);border-radius:10px;padding:16px;margin-bottom:18px;overflow-x:auto}}
.card h2{{margin:0 0 10px;font-size:1.05rem}}
svg.chart{{width:100%;height:auto;display:block}}
svg .grid{{stroke:var(--line);stroke-width:1}}
svg .ax,svg .leg{{fill:var(--dim);font-size:11px}}
table{{width:100%;border-collapse:collapse;font-size:.86rem}}
th,td{{padding:7px 9px;border-bottom:1px solid var(--line);text-align:left;white-space:nowrap}}
th{{background:var(--bg);color:var(--accent);font-weight:600}}
td.num,th.num{{text-align:right}}
.tag{{display:inline-block;padding:2px 7px;border-radius:999px;font-size:.75rem;font-weight:600}}
.tag.high,.tag.late{{background:#fee2e2;color:#b91c1c}}
.tag.med{{background:#fef3c7;color:#b45309}}
.tag.ok{{background:#dcfce7;color:#15803d}}
.controls{{display:flex;flex-wrap:wrap;gap:8px;margin-bottom:10px;align-items:center}}
input.search{{padding:6px 10px;border:1px solid var(--line);border-radius:6px;background:var(--bg);color:var(--ink);min-width:220px}}
footer{{text-align:center;color:var(--dim);font-size:.8rem;margin-top:24px}}
</style>
</head>
<body>
<div class="wrap">
<header>
  <div>
    <h1>{title_esc}</h1>
    <div class="sub">{start} – {finish} &nbsp;·&nbsp; {status_lbl}: {status_str}</div>
  </div>
  <button class="btn" onclick="document.body.classList.toggle('dark')">🌓 Light / Dark</button>
</header>
<div class="kpis">
  <div class="kpi"><div class="v">{actual}</div><div class="l">{l_act} ({l_plan}: {plan})</div></div>
  <div class="kpi"><div class="v">{score}/100</div><div class="l">{l_health}</div></div>
  <div class="kpi"><div class="v">{total_cost}</div><div class="l">{l_cost}</div></div>
  <div class="kpi"><div class="v">{due_net}</div><div class="l">{l_bill}</div></div>
  <div class="kpi"><div class="v">{high_risks}</div><div class="l">{l_risks}</div></div>
</div>
<div class="grid2">
  <div class="card"><h2>{l_scurve}</h2>{sc_svg}</div>
  <div class="card"><h2>{l_cf}</h2>{cf_svg}</div>
</div>
"#,
        title_esc = esc(&title),
        start = esc(&app.fmt_date(doc.start)),
        finish = esc(&app.fmt_finish(doc.finish_date())),
        status_lbl = esc(tr_raw("Status Date")),
        status_str = esc(&app.loc.long_date(status)),
        actual = esc(&pct(sc.actual_at_status)),
        plan = esc(&pct(sc.plan_at_status)),
        l_act = esc(tr_raw("Actual")),
        l_plan = esc(tr_raw("Planned")),
        score = health.score,
        l_health = esc(tr_raw("Health Score")),
        total_cost = esc(&money(cf.total_cost)),
        l_cost = esc(tr_raw("Total Cost")),
        due_net = esc(&money(pay.due_net)),
        l_bill = esc(tr_raw("Ready to bill (net)")),
        high_risks = high_risks,
        l_risks = esc(tr_raw("High Open Risks")),
        l_scurve = esc(tr_raw("S-Curve")),
        sc_svg = sc_svg,
        l_cf = esc(tr_raw("Cumulative Cash Flow")),
        cf_svg = cf_svg,
    );

    // Payment Schedule card
    if !pay.rows.is_empty() {
        let _ = write!(html, "<div class=\"card\"><h2>{}</h2><table><thead><tr><th>{}</th><th>{}</th><th class=\"num\">{}</th><th class=\"num\">{}</th><th>{}</th></tr></thead><tbody>",
            esc(tr_raw("Payment Schedule")), esc(tr_raw("Installment")), esc(tr_raw("Due")), esc(tr_raw("Amount")), esc(tr_raw("Net")), esc(tr_raw("Status")));
        for r in &pay.rows {
            let due = r.due.map(|d| app.fmt_date(d)).unwrap_or_default();
            let _ = write!(html, "<tr><td>{}</td><td>{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td>{}</td></tr>",
                esc(&r.name), esc(&due), esc(&money(r.amount)), esc(&money(r.net)), esc(tr_raw(r.status.label())));
        }
        html.push_str("</tbody></table></div>");
    }

    // Lookahead card
    if !lookahead.is_empty() {
        let _ = write!(html, "<div class=\"card\"><h2>{} ({} – {})</h2><table><thead><tr><th>{}</th><th>{}</th><th>{}</th><th class=\"num\">{}</th><th>{}</th></tr></thead><tbody>",
            esc(tr_raw("Lookahead Schedule")), esc(&app.fmt_date(status)), esc(&app.fmt_date(horizon)),
            esc(tr_raw("Task Name")), esc(tr_raw("Start")), esc(tr_raw("Finish")), esc(tr_raw("% Complete")), esc(tr_raw("Resources")));
        for t in &lookahead {
            let _ = write!(html, "<tr><td>{}</td><td>{}</td><td>{}</td><td class=\"num\">{}%</td><td>{}</td></tr>",
                esc(&t.name), esc(&app.fmt_date(t.start)), esc(&app.fmt_finish(t.finish)), t.percent_complete, esc(&doc.resource_names(t)));
        }
        html.push_str("</tbody></table></div>");
    }

    // Risk Register card
    if !doc.risks.is_empty() {
        let _ = write!(html, "<div class=\"card\"><h2>{}</h2><table><thead><tr><th>{}</th><th>{}</th><th class=\"num\">{}</th><th>{}</th><th>{}</th><th>{}</th></tr></thead><tbody>",
            esc(tr_raw("Risk Register & Issue Log")), esc(tr_raw("Title")), esc(tr_raw("Category")), esc(tr_raw("Risk Score")), esc(tr_raw("Owner")), esc(tr_raw("Status")), esc(tr_raw("Mitigation")));
        for r in &doc.risks {
            let cls = match r.level() { "High" => "high", "Medium" => "med", _ => "ok" };
            let _ = write!(html, "<tr><td>{}</td><td>{}</td><td class=\"num\"><span class=\"tag {cls}\">{} ({})</span></td><td>{}</td><td>{}</td><td>{}</td></tr>",
                esc(&r.title), esc(&r.category), r.score(), esc(tr_raw(r.level())), esc(&r.owner), esc(tr_raw(r.status.label())), esc(&r.mitigation));
        }
        html.push_str("</tbody></table></div>");
    }

    // Interactive Task List
    let _ = write!(
        html,
        r#"<div class="card">
<h2>{tasks_h}</h2>
<div class="controls">
  <input class="search" id="q" placeholder="{ph}" oninput="filterTasks()">
  <button class="btn active" data-f="all" onclick="setF('all',this)">{f_all}</button>
  <button class="btn" data-f="crit" onclick="setF('crit',this)">{f_crit}</button>
  <button class="btn" data-f="late" onclick="setF('late',this)">{f_late}</button>
  <button class="btn" data-f="inc" onclick="setF('inc',this)">{f_inc}</button>
</div>
<table id="tt"><thead><tr><th>ID</th><th>{c_name}</th><th>{c_dur}</th><th>{c_s}</th><th>{c_f}</th><th class="num">{c_pct}</th><th class="num">{c_cost}</th></tr></thead><tbody>"#,
        tasks_h = esc(tr_raw("Tasks ").trim()),
        ph = esc(tr_raw("Search tasks...")),
        f_all = esc(tr_raw("All")),
        f_crit = esc(tr_raw("Critical")),
        f_late = esc(tr_raw("Late")),
        f_inc = esc(tr_raw("Incomplete")),
        c_name = esc(tr_raw("Task Name")),
        c_dur = esc(tr_raw("Duration")),
        c_s = esc(tr_raw("Start")),
        c_f = esc(tr_raw("Finish")),
        c_pct = esc(tr_raw("% Complete")),
        c_cost = esc(tr_raw("Cost")),
    );
    for (i, t) in doc.tasks.iter().enumerate() {
        if !t.active {
            continue;
        }
        let late = !t.is_summary && t.percent_complete < 100 && t.finish < status;
        let indent = "&nbsp;".repeat((t.outline_level.saturating_sub(1) as usize) * 3);
        let name_html = if t.is_summary { format!("<strong>{indent}{}</strong>", esc(&t.name)) } else { format!("{indent}{}", esc(&t.name)) };
        let _ = write!(
            html,
            "<tr data-crit=\"{}\" data-late=\"{}\" data-inc=\"{}\"><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td class=\"num\">{}%</td><td class=\"num\">{}</td></tr>",
            if t.critical { 1 } else { 0 },
            if late { 1 } else { 0 },
            if t.percent_complete < 100 { 1 } else { 0 },
            i + 1,
            name_html,
            esc(&app.task_duration_text(t)),
            esc(&app.fmt_date(t.start)),
            esc(&app.fmt_finish(t.finish)),
            t.percent_complete,
            esc(&money(t.cost)),
        );
    }
    let _ = write!(
        html,
        r#"</tbody></table></div>
<footer>Generated by Neramit Planner {} &nbsp;·&nbsp; {}</footer>
</div>
<script>
let mode='all';
function setF(m,btn){{mode=m;document.querySelectorAll('.controls .btn').forEach(b=>b.classList.remove('active'));btn.classList.add('active');filterTasks();}}
function filterTasks(){{const q=document.getElementById('q').value.toLowerCase();document.querySelectorAll('#tt tbody tr').forEach(tr=>{{const okQ=!q||tr.textContent.toLowerCase().includes(q);const okM=mode==='all'||(mode==='crit'&&tr.dataset.crit==='1')||(mode==='late'&&tr.dataset.late==='1')||(mode==='inc'&&tr.dataset.inc==='1');tr.style.display=(okQ&&okM)?'':'none';}});}}
</script>
</body></html>"#,
        env!("CARGO_PKG_VERSION"),
        esc(&app.loc.long_date(today)),
    );
    html
}

pub fn write_html(path: &Path, app: &App) -> Result<(), String> {
    let html = build_html(app);
    std::fs::write(path, html).map_err(|e| format!("Cannot write the HTML dashboard: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Project, RiskItem, RiskStatus};

    #[test]
    fn html_dashboard_is_self_contained_with_svg_and_risks() {
        let ctx = eframe::egui::Context::default();
        let mut app = App::with_ctx(&ctx, None);
        let mut p = Project::new();
        p.title = "Sky Tower".into();
        p.risks.push(RiskItem { id: 1, title: "Rain delay".into(), category: "Weather".into(), probability: 4, impact: 4, owner: "PM".into(), mitigation: "Buffer".into(), status: RiskStatus::Open, task_uid: None });
        app.doc = p;
        app.recalc();
        let html = build_html(&app);
        assert!(html.starts_with("<!DOCTYPE html>"));
        assert!(html.contains("Sky Tower"));
        assert!(html.contains("<svg "));
        assert!(html.contains("Rain delay"));
        assert!(html.contains("filterTasks"));
    }
}
