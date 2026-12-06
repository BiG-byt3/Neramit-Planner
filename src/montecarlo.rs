//! Monte Carlo / PERT Schedule Risk Simulation (P50 / P80 / P90 finish dates & task criticality index).

use crate::app::App;
use crate::i18n::tr;
use crate::model::{LinkType, Project, RiskStatus};
use crate::theme;
use chrono::{Duration, NaiveDate};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct TaskCriticality {
    pub uid: u32,
    pub name: String,
    pub criticality_pct: f64,
    pub base_days: f64,
}

#[derive(Clone, Debug)]
pub struct SimResult {
    pub iterations: usize,
    pub base_finish: NaiveDate,
    pub base_days: f64,
    pub p50_days: f64,
    pub p80_days: f64,
    pub p90_days: f64,
    pub p50_finish: NaiveDate,
    pub p80_finish: NaiveDate,
    pub p90_finish: NaiveDate,
    pub on_time_prob_pct: f64,
    pub histogram: Vec<(String, usize)>,
    pub top_drivers: Vec<TaskCriticality>,
}

#[derive(Clone, Debug)]
pub struct MonteCarloState {
    pub iterations: usize,
    pub optimistic_pct: f64,
    pub pessimistic_pct: f64,
    pub include_risks: bool,
    pub result: Option<SimResult>,
}

impl Default for MonteCarloState {
    fn default() -> Self {
        Self {
            iterations: 500,
            optimistic_pct: 10.0,
            pessimistic_pct: 25.0,
            include_risks: true,
            result: None,
        }
    }
}

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn next_f64(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) / ((1u64 << 53) as f64)
    }
    /// Sample from a triangular distribution (a <= m <= b).
    fn triangular(&mut self, a: f64, m: f64, b: f64) -> f64 {
        if (b - a).abs() < 1e-9 {
            return m;
        }
        let u = self.next_f64();
        let fc = ((m - a) / (b - a)).clamp(0.0, 1.0);
        if u < fc {
            a + (u * (b - a) * (m - a)).max(0.0).sqrt()
        } else {
            b - ((1.0 - u) * (b - a) * (b - m)).max(0.0).sqrt()
        }
    }
}

/// Run a fast deterministic Monte Carlo CPM simulation on leaf tasks.
pub fn run_simulation(doc: &Project, iterations: usize, optimistic_pct: f64, pessimistic_pct: f64, include_risks: bool) -> SimResult {
    let iters = iterations.clamp(50, 5000);
    let mpd = doc.calendar.minutes_per_day().max(1) as f64;
    let leaves: Vec<usize> = (0..doc.tasks.len()).filter(|&i| doc.tasks[i].active && !doc.tasks[i].is_summary).collect();
    let base_finish = doc.finish_date();
    let n = leaves.len();
    if n == 0 {
        return SimResult {
            iterations: iters,
            base_finish,
            base_days: 0.0,
            p50_days: 0.0,
            p80_days: 0.0,
            p90_days: 0.0,
            p50_finish: base_finish,
            p80_finish: base_finish,
            p90_finish: base_finish,
            on_time_prob_pct: 100.0,
            histogram: Vec::new(),
            top_drivers: Vec::new(),
        };
    }

    let uid_to_local: HashMap<u32, usize> = leaves.iter().enumerate().map(|(li, &ti)| (doc.tasks[ti].uid, li)).collect();
    let base_dur: Vec<f64> = leaves.iter().map(|&ti| (doc.tasks[ti].dur_min.max(0) as f64) / mpd).collect();
    let remaining_frac: Vec<f64> = leaves.iter().map(|&ti| (100.0 - doc.tasks[ti].percent_complete.min(100) as f64) / 100.0).collect();

    // Build predecessor adjacency (pred_local, link_type, lag_days)
    let mut preds: Vec<Vec<(usize, LinkType, f64)>> = vec![Vec::new(); n];
    let mut succs: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut indeg = vec![0usize; n];
    for (li, &ti) in leaves.iter().enumerate() {
        for lk in &doc.tasks[ti].predecessors {
            if let Some(&pi) = uid_to_local.get(&lk.pred_uid) {
                if pi != li {
                    let lag_d = lk.lag_min.map(|m| m as f64 / mpd).unwrap_or(lk.lag as f64);
                    preds[li].push((pi, lk.kind, lag_d));
                    succs[pi].push(li);
                    indeg[li] += 1;
                }
            }
        }
    }

    // Topological order (Kahn's algorithm; gracefully appends any cycle remnants)
    let mut order = Vec::with_capacity(n);
    let mut q: std::collections::VecDeque<usize> = (0..n).filter(|&i| indeg[i] == 0).collect();
    while let Some(u) = q.pop_front() {
        order.push(u);
        for &v in &succs[u] {
            indeg[v] = indeg[v].saturating_sub(1);
            if indeg[v] == 0 {
                q.push_back(v);
            }
        }
    }
    if order.len() < n {
        let mut seen = vec![false; n];
        for &u in &order {
            seen[u] = true;
        }
        for i in 0..n {
            if !seen[i] {
                order.push(i);
            }
        }
    }

    // Open risks linked to tasks: (prob_0_to_1, extra_days)
    let mut task_risks: Vec<Vec<(f64, f64)>> = vec![Vec::new(); n];
    if include_risks {
        for r in doc.risks.iter().filter(|r| r.status == RiskStatus::Open) {
            if let Some(uid) = r.task_uid {
                if let Some(&li) = uid_to_local.get(&uid) {
                    let prob = (r.probability.clamp(1, 5) as f64) * 0.15;
                    let shock_days = (r.impact.clamp(1, 5) as f64) * 2.0;
                    task_risks[li].push((prob, shock_days));
                }
            }
        }
    }

    let eval_cpm = |durs: &[f64]| -> (f64, Vec<bool>) {
        let mut es = vec![0.0_f64; n];
        let mut ef = vec![0.0_f64; n];
        for &u in &order {
            let mut s = 0.0_f64;
            for &(p, lt, lag) in &preds[u] {
                let cand = match lt {
                    LinkType::FS => ef[p] + lag,
                    LinkType::SS => es[p] + lag,
                    LinkType::FF => (ef[p] + lag - durs[u]).max(0.0),
                    LinkType::SF => (es[p] + lag - durs[u]).max(0.0),
                };
                if cand > s {
                    s = cand;
                }
            }
            es[u] = s;
            ef[u] = s + durs[u];
        }
        let proj = ef.iter().copied().fold(0.0_f64, f64::max);
        let mut lf = vec![proj; n];
        let mut ls = vec![0.0_f64; n];
        for &u in order.iter().rev() {
            ls[u] = (lf[u] - durs[u]).max(0.0);
            for &(p, lt, lag) in &preds[u] {
                let bound = match lt {
                    LinkType::FS => ls[u] - lag,
                    LinkType::SS => ls[u] - lag + durs[p],
                    LinkType::FF => lf[u] - lag,
                    LinkType::SF => lf[u] - lag + durs[p],
                };
                if bound < lf[p] {
                    lf[p] = bound;
                }
            }
        }
        let crit = (0..n).map(|i| (lf[i] - ef[i]).abs() < 0.05 && durs[i] > 0.0).collect();
        (proj, crit)
    };

    let (base_days, _) = eval_cpm(&base_dur);
    let mut rng = Rng::new(0x9E37_79B9_7F4A_7C15 ^ (n as u64));
    let mut samples = Vec::with_capacity(iters);
    let mut crit_hits = vec![0usize; n];
    let mut cur_durs = vec![0.0_f64; n];
    let opt_f = (1.0 - optimistic_pct.clamp(0.0, 80.0) / 100.0).max(0.1);
    let pess_f = 1.0 + pessimistic_pct.clamp(0.0, 300.0) / 100.0;

    for _ in 0..iters {
        for i in 0..n {
            let d = base_dur[i];
            if d <= 0.0 || remaining_frac[i] <= 0.0 {
                cur_durs[i] = d;
            } else {
                let done_d = d * (1.0 - remaining_frac[i]);
                let rem_d = d * remaining_frac[i];
                let mut sampled = done_d + rng.triangular(rem_d * opt_f, rem_d, rem_d * pess_f);
                for &(prob, shock) in &task_risks[i] {
                    if rng.next_f64() < prob {
                        sampled += shock;
                    }
                }
                cur_durs[i] = sampled.max(0.0);
            }
        }
        let (proj_d, crit) = eval_cpm(&cur_durs);
        samples.push(proj_d);
        for (i, &c) in crit.iter().enumerate() {
            if c {
                crit_hits[i] += 1;
            }
        }
    }

    samples.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let pct_val = |q: f64| -> f64 {
        let idx = ((samples.len() as f64 - 1.0) * q).round() as usize;
        samples[idx.min(samples.len() - 1)]
    };
    let p50_days = pct_val(0.50);
    let p80_days = pct_val(0.80);
    let p90_days = pct_val(0.90);
    let on_time = samples.iter().filter(|&&v| v <= base_days + 0.05).count();
    let on_time_prob_pct = on_time as f64 / iters as f64 * 100.0;

    let work_to_date = |days: f64| -> NaiveDate {
        let delta = (days - base_days).round() as i64;
        // Convert working day delta to calendar days (~7/5.5)
        let cal_delta = ((delta as f64) * 1.25).round() as i64;
        base_finish + Duration::days(cal_delta)
    };
    let p50_finish = work_to_date(p50_days);
    let p80_finish = work_to_date(p80_days);
    let p90_finish = work_to_date(p90_days);

    // Build 10-bucket histogram
    let lo = *samples.first().unwrap_or(&0.0);
    let hi = *samples.last().unwrap_or(&0.0);
    let span = (hi - lo).max(1.0);
    let buckets = 10usize;
    let mut counts = vec![0usize; buckets];
    for &v in &samples {
        let b = (((v - lo) / span) * (buckets as f64 - 1e-6)).floor() as usize;
        counts[b.min(buckets - 1)] += 1;
    }
    let histogram = counts
        .into_iter()
        .enumerate()
        .map(|(k, c)| {
            let d_val = lo + (k as f64 + 0.5) * span / buckets as f64;
            (format!("{:.0}d", d_val), c)
        })
        .collect();

    let mut top_drivers: Vec<TaskCriticality> = (0..n)
        .filter(|&i| crit_hits[i] > 0)
        .map(|i| TaskCriticality {
            uid: doc.tasks[leaves[i]].uid,
            name: doc.tasks[leaves[i]].name.clone(),
            criticality_pct: crit_hits[i] as f64 / iters as f64 * 100.0,
            base_days: base_dur[i],
        })
        .collect();
    top_drivers.sort_by(|a, b| b.criticality_pct.partial_cmp(&a.criticality_pct).unwrap_or(std::cmp::Ordering::Equal));
    top_drivers.truncate(10);

    SimResult {
        iterations: iters,
        base_finish,
        base_days,
        p50_days,
        p80_days,
        p90_days,
        p50_finish,
        p80_finish,
        p90_finish,
        on_time_prob_pct,
        histogram,
        top_drivers,
    }
}

pub fn dialog(app: &mut App, ctx: &egui::Context, st: &mut MonteCarloState) -> Option<bool> {
    let mut done = None;
    if st.result.is_none() {
        st.result = Some(run_simulation(&app.doc, st.iterations, st.optimistic_pct, st.pessimistic_pct, st.include_risks));
    }
    crate::theme::modal(egui::Id::unique("montecarlo_dlg")).show(ctx, |ui| {
        crate::theme::dialog_spacing(ui);
        ui.set_width(820.0);
        ui.label(RichText::new(tr("Monte Carlo Schedule Risk Simulation")).strong().size(15.0));
        ui.add_space(4.0);
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label(tr("Optimistic (-%)"));
            changed |= ui.add(egui::DragValue::new(&mut st.optimistic_pct).range(0.0..=50.0).speed(1.0).suffix("%")).changed();
            ui.add_space(8.0);
            ui.label(tr("Pessimistic (+%)"));
            changed |= ui.add(egui::DragValue::new(&mut st.pessimistic_pct).range(0.0..=150.0).speed(1.0).suffix("%")).changed();
            ui.add_space(8.0);
            ui.label(tr("Iterations"));
            changed |= ui.add(egui::DragValue::new(&mut st.iterations).range(100..=2000).speed(50)).changed();
            ui.add_space(8.0);
            changed |= ui.checkbox(&mut st.include_risks, tr("Include Open Risks")).changed();
            if ui.button(tr("Run")).clicked() || changed {
                st.result = Some(run_simulation(&app.doc, st.iterations, st.optimistic_pct, st.pessimistic_pct, st.include_risks));
            }
        });
        ui.separator();

        if let Some(res) = &st.result {
            ui.horizontal(|ui| {
                for (lbl, val, sub, col) in [
                    ("Base Finish", app.fmt_date(res.base_finish), format!("{:.0}d ({:.0}% conf.)", res.base_days, res.on_time_prob_pct), theme::text_color()),
                    ("P50 (Median)", app.fmt_date(res.p50_finish), format!("{:.0}d", res.p50_days), Color32::from_rgb(0x2B, 0x6C, 0xB5)),
                    ("P80 (Target)", app.fmt_date(res.p80_finish), format!("{:.0}d", res.p80_days), Color32::from_rgb(0xD9, 0x77, 0x06)),
                    ("P90 (Conservative)", app.fmt_date(res.p90_finish), format!("{:.0}d", res.p90_days), Color32::from_rgb(0xC4, 0x31, 0x4B)),
                ] {
                    egui::Frame::NONE
                        .fill(theme::card_bg())
                        .stroke(Stroke::new(1.0, Color32::from_rgb(0xD0, 0xD7, 0xDE)))
                        .corner_radius(4.0)
                        .inner_margin(8.0)
                        .show(ui, |ui| {
                            ui.set_min_width(175.0);
                            ui.label(RichText::new(tr(lbl)).size(11.0).color(theme::text_dim()));
                            ui.label(RichText::new(val).strong().size(15.0).color(col));
                            ui.label(RichText::new(sub).size(11.0).color(theme::text_dim()));
                        });
                }
            });
            ui.add_space(8.0);

            // Distribution bar chart
            if !res.histogram.is_empty() {
                ui.label(RichText::new(tr("Duration Distribution")).strong());
                let (rect, _) = ui.allocate_exact_size(Vec2::new(780.0, 140.0), Sense::hover());
                let p = ui.painter();
                p.rect_filled(rect, 3.0, theme::card_bg());
                let max_c = res.histogram.iter().map(|(_, c)| *c).max().unwrap_or(1).max(1) as f32;
                let bw = (rect.width() - 24.0) / res.histogram.len() as f32;
                for (k, (lbl, cnt)) in res.histogram.iter().enumerate() {
                    let h = (*cnt as f32 / max_c) * (rect.height() - 34.0);
                    let x = rect.left() + 12.0 + k as f32 * bw;
                    let bar = Rect::from_min_max(Pos2::new(x + 4.0, rect.bottom() - 20.0 - h), Pos2::new(x + bw - 4.0, rect.bottom() - 20.0));
                    p.rect_filled(bar, 2.0, theme::accent());
                    p.text(Pos2::new(bar.center().x, rect.bottom() - 10.0), egui::Align2::CENTER_CENTER, lbl, egui::FontId::proportional(10.5), theme::text_dim());
                }
            }
            ui.add_space(8.0);

            // Top criticality drivers
            ui.label(RichText::new(tr("Top Risk-Driving Tasks (Criticality Index)")).strong());
            egui::ScrollArea::vertical().id_salt("mc_drv_scroll").max_height(180.0).auto_shrink([false, true]).show(ui, |ui| {
                egui::Grid::new("mc_drv_grid").striped(true).num_columns(3).spacing([16.0, 4.0]).show(ui, |ui| {
                    for h in ["Task", "Base Duration", "Criticality Index"] {
                        ui.label(RichText::new(tr(h)).strong());
                    }
                    ui.end_row();
                    for d in &res.top_drivers {
                        ui.label(crate::thai::shape(&d.name).to_string());
                        ui.label(format!("{:.1} d", d.base_days));
                        let col = if d.criticality_pct >= 75.0 { Color32::from_rgb(0xC4, 0x31, 0x4B) } else { theme::accent() };
                        ui.label(RichText::new(format!("{:.1}%", d.criticality_pct)).strong().color(col));
                        ui.end_row();
                    }
                });
            });
        }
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
    fn monte_carlo_produces_monotonic_percentiles() {
        let start = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
        let doc = crate::templates::build_template(10, start, true).unwrap();
        let res = run_simulation(&doc, 300, 10.0, 30.0, true);
        assert!(res.base_days > 0.0);
        assert!(res.p50_days <= res.p80_days);
        assert!(res.p80_days <= res.p90_days);
        assert!(res.p90_days > res.base_days);
        assert!(!res.top_drivers.is_empty());
        assert_eq!(res.histogram.len(), 10);
    }
}
