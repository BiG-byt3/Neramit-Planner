//! Automated Large-Project Stress Benchmarks & Export Regression Suite (Category G).

use crate::app::App;
use crate::model::{Link, LinkType, Project, RiskItem, RiskStatus, SiteLogEntry, VariationOrder, VoStatus, WeatherKind};
use crate::reports::ReportKind;
use chrono::NaiveDate;
use eframe::egui;
use std::time::Instant;

/// Build a realistic 2,000-task Thai construction project with WBS phases, FS chains, costs, and baselines.
fn build_large_project(leaf_count: usize) -> Project {
    let mut p = Project::new();
    p.tasks.clear();
    p.title = "Mega Infrastructure Benchmark (2,000 Tasks)".into();
    let start = NaiveDate::from_ymd_opt(2026, 1, 5).unwrap();
    p.start = start;
    let mpd = p.calendar.minutes_per_day().max(1);

    let phases = 20usize;
    let per_phase = (leaf_count / phases).max(1);
    let mut prev_uid: Option<u32> = None;
    for ph in 0..phases {
        let mut s = p.new_task(&format!("Phase {} - โซนงานที่ {}", ph + 1, ph + 1));
        s.outline_level = 1;
        p.tasks.push(s);
        for k in 0..per_phase {
            let mut t = p.new_task(&format!("Task {}-{}", ph + 1, k + 1));
            t.outline_level = 2;
            let days = ((k % 5) + 2) as i64;
            t.set_duration_minutes(days * mpd, crate::model::DurUnit::Days, false, mpd);
            t.fixed_cost = 15_000.0 + (k as f64) * 500.0;
            t.percent_complete = if ph < 6 { 100 } else if ph < 10 { 50 } else { 0 };
            if k > 0 {
                if let Some(pu) = prev_uid {
                    t.predecessors.push(Link::new(pu, LinkType::FS));
                }
            }
            prev_uid = Some(t.uid);
            p.tasks.push(t);
        }
    }
    p
}

#[test]
fn large_project_2000_tasks_schedule_scurve_health_montecarlo() {
    let mut p = build_large_project(2000);
    let status = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();

    let t0 = Instant::now();
    crate::schedule::schedule(&mut p).expect("CPM schedule must succeed");
    let sched_ms = t0.elapsed().as_millis();

    let t1 = Instant::now();
    let sc = crate::scurve::compute(&p, status, 0, 0);
    let scurve_ms = t1.elapsed().as_millis();

    let t2 = Instant::now();
    let hc = crate::health::audit(&p, status);
    let health_ms = t2.elapsed().as_millis();

    let t3 = Instant::now();
    let mc = crate::montecarlo::run_simulation(&p, 200, 10.0, 25.0, false);
    let mc_ms = t3.elapsed().as_millis();

    eprintln!(
        "[BENCH 2000 tasks] CPM={}ms | S-Curve={}ms | Health={}ms | MonteCarlo(200)={}ms",
        sched_ms, scurve_ms, health_ms, mc_ms
    );

    assert!(p.tasks.len() >= 2000);
    assert!(!sc.plan.is_empty());
    assert!(hc.total_leaves >= 2000);
    assert!(mc.p50_days <= mc.p80_days && mc.p80_days <= mc.p90_days);
    // Generous debug-mode + Wine budgets while still catching O(N^2) regressions
    assert!(sched_ms < 5_000, "CPM schedule too slow: {sched_ms}ms");
    assert!(scurve_ms < 3_000, "S-Curve too slow: {scurve_ms}ms");
    assert!(health_ms < 3_000, "Health audit too slow: {health_ms}ms");
    assert!(mc_ms < 10_000, "Monte Carlo too slow: {mc_ms}ms");
}

#[test]
fn export_regression_pdf_xlsx_html_all_reports() {
    crate::app::NO_PERSIST.store(true, std::sync::atomic::Ordering::Relaxed);
    let start = NaiveDate::from_ymd_opt(2026, 3, 2).unwrap();
    let status = NaiveDate::from_ymd_opt(2026, 5, 1).unwrap();
    let mut doc = crate::templates::build_template(10, start, true).unwrap();
    doc.status_date = Some(status);
    doc.payments.vat_pct = 7.0;
    doc.payments.wht_pct = 3.0;
    doc.variations.push(VariationOrder {
        id: 1,
        code: "VO-01".into(),
        title: "เพิ่มงานกันสาด".into(),
        amount: 120_000.0,
        days_impact: 7,
        status: VoStatus::Approved,
        date: Some(status),
        note: String::new(),
    });
    doc.risks.push(RiskItem {
        id: 1,
        title: "ฝนตกชุก".into(),
        category: "Weather".into(),
        probability: 4,
        impact: 4,
        owner: "PM".into(),
        mitigation: "เต็นท์คลุมงาน".into(),
        status: RiskStatus::Open,
        task_uid: doc.tasks.iter().find(|t| !t.is_summary).map(|t| t.uid),
    });
    doc.site_logs.push(SiteLogEntry {
        id: 1,
        date: status,
        weather: WeatherKind::HeavyRain,
        rain_delay_hours: 3.0,
        workers_count: 18,
        equipment_count: 2,
        work_done: "เทคานชั้น 2".into(),
        issues: "ฝนตกบ่าย".into(),
    });

    let ctx = egui::Context::default();
    let mut app = App::with_ctx(&ctx, None);
    app.doc = doc;
    app.recalc();

    // 1. Excel multi-sheet regression
    let dir = std::env::temp_dir().join(format!("neramit-reg-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let xlsx_path = dir.join("regression.xlsx");
    let data = app.export_data(false);
    crate::export::write_xlsx(&xlsx_path, &data).unwrap();
    let sheets = crate::boq::read_xlsx(&std::fs::read(&xlsx_path).unwrap()).unwrap();
    assert!(sheets.len() >= 5, "Expected multi-sheet workbook, got {} sheets", sheets.len());

    // 2. Vector PDF regression across all key report kinds
    for kind in [
        ReportKind::SCurve,
        ReportKind::Payments,
        ReportKind::EarnedValue,
        ReportKind::CashFlow,
        ReportKind::CostOverview,
        ReportKind::ScheduleHealth,
        ReportKind::Lookahead,
        ReportKind::WeeklyProgress,
        ReportKind::RiskRegister,
        ReportKind::GroupCostSummary,
    ] {
        let pdf = crate::export::report_pdf_bytes(&app, kind);
        assert!(pdf.starts_with(b"%PDF-1.4"), "Invalid PDF header for {:?}", kind);
        assert!(pdf.len() > 1000, "Suspiciously small PDF for {:?}: {} bytes", kind, pdf.len());
    }

    // 3. Offline Interactive Executive HTML Dashboard regression
    let html = crate::dashboard::build_html(&app);
    assert!(html.contains("<svg") && html.contains("ฝนตกชุก"));

    // 4. Field Update HTML Form & Portfolio HTML regression
    let form_html = crate::field_update::export_field_form_html(&app.doc, status, true);
    assert!(form_html.contains("downloadJson()"));
    let pf_row = crate::portfolio::summarize_project(&app.doc, None, status);
    let pf_html = crate::portfolio::export_portfolio_html(&[pf_row], true);
    assert!(pf_html.contains("Executive Portfolio"));

    // 5. LINE Summary includes VO/Rain/Health
    let line = crate::reports::line_summary_text(&app.doc, status, true);
    assert!(line.contains("3.0"));
    assert!(line.contains("สุขภาพแผนงาน"));

    let _ = std::fs::remove_dir_all(&dir);
}
