//! Schedule Health Check (DCMA-inspired schedule audit) and What-If Delay Impact Simulator.

use crate::model::{ConstraintType, Project, Task};
use chrono::{Duration, NaiveDate};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Pass,
    Warn,
    Fail,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::Pass => "Pass",
            Severity::Warn => "Warning",
            Severity::Fail => "Fail",
        }
    }
}

#[derive(Clone, Debug)]
pub struct HealthMetric {
    pub name: &'static str,
    pub count: usize,
    pub total: usize,
    pub pct: f64,
    pub target: &'static str,
    pub severity: Severity,
}

#[derive(Clone, Debug)]
pub struct HealthIssue {
    pub task_uid: Option<u32>,
    pub task_name: String,
    pub category: &'static str,
    pub severity: Severity,
    pub detail: String,
}

#[derive(Clone, Debug)]
pub struct HealthCheck {
    pub score: u8,
    pub total_leaves: usize,
    pub checks: Vec<HealthMetric>,
    pub issues: Vec<HealthIssue>,
}

/// Run a DCMA-inspired schedule quality audit and compute an overall health score (0-100).
pub fn audit(doc: &Project, status: NaiveDate) -> HealthCheck {
    let leaves: Vec<(usize, &Task)> = doc
        .tasks
        .iter()
        .enumerate()
        .filter(|(_, t)| !t.is_summary && t.active && t.external.is_none())
        .collect();
    let total = leaves.len();
    if total == 0 {
        return HealthCheck { score: 100, total_leaves: 0, checks: Vec::new(), issues: Vec::new() };
    }

    let mpd = doc.calendar.minutes_per_day().max(1);
    let mut has_succ: std::collections::HashSet<u32> = std::collections::HashSet::new();
    for t in &doc.tasks {
        if t.active {
            for l in &t.predecessors {
                has_succ.insert(l.pred_uid);
            }
        }
    }

    let first_uid = leaves.first().map(|(_, t)| t.uid);
    let last_uid = leaves.last().map(|(_, t)| t.uid);

    let mut open_ends = 0usize;
    let mut hard_constraints = 0usize;
    let mut long_tasks = 0usize;
    let mut late_or_missed = 0usize;
    let mut high_float = 0usize;
    let mut invalid_progress = 0usize;
    let mut critical_count = 0usize;
    let mut issues: Vec<HealthIssue> = Vec::new();

    for &(_, t) in &leaves {
        // 1. Open ends (missing predecessor or missing successor, ignoring very first / very last task)
        let missing_pred = t.predecessors.is_empty() && Some(t.uid) != first_uid;
        let missing_succ = !has_succ.contains(&t.uid) && Some(t.uid) != last_uid;
        if missing_pred || missing_succ {
            open_ends += 1;
            let detail = match (missing_pred, missing_succ) {
                (true, true) => "No predecessor and no successor",
                (true, false) => "No predecessor",
                _ => "No successor",
            };
            issues.push(HealthIssue {
                task_uid: Some(t.uid),
                task_name: t.name.clone(),
                category: "Missing Logic",
                severity: Severity::Warn,
                detail: detail.into(),
            });
        }

        // 2. Hard constraints
        let hard = matches!(
            t.constraint_type,
            ConstraintType::Mso | ConstraintType::Mfo | ConstraintType::Snlt | ConstraintType::Fnlt
        );
        if hard {
            hard_constraints += 1;
            issues.push(HealthIssue {
                task_uid: Some(t.uid),
                task_name: t.name.clone(),
                category: "Hard Constraint",
                severity: Severity::Warn,
                detail: t.constraint_type.label().into(),
            });
        }

        // 3. Long duration (> 44 working days)
        let dur_days = t.dur_minutes(mpd) as f64 / mpd as f64;
        if !t.is_milestone() && dur_days > 44.0 {
            long_tasks += 1;
            issues.push(HealthIssue {
                task_uid: Some(t.uid),
                task_name: t.name.clone(),
                category: "Long Duration (>44d)",
                severity: Severity::Warn,
                detail: format!("{dur_days:.0}d"),
            });
        }

        // 4. Late tasks or missed deadlines
        let missed_deadline = t.deadline.is_some_and(|dl| t.finish > dl);
        let late = t.percent_complete < 100 && t.finish < status;
        if late || missed_deadline {
            late_or_missed += 1;
            let detail = if missed_deadline {
                format!("Finish {} > Deadline {}", t.finish, t.deadline.unwrap())
            } else {
                format!("Finish {} < Status {} ({}%)", t.finish, status, t.percent_complete)
            };
            issues.push(HealthIssue {
                task_uid: Some(t.uid),
                task_name: t.name.clone(),
                category: "Late / Missed Deadline",
                severity: Severity::Fail,
                detail,
            });
        }

        // 5. High float (> 44 working days)
        let slack_days = t.slack_min as f64 / mpd as f64;
        if slack_days > 44.0 {
            high_float += 1;
            issues.push(HealthIssue {
                task_uid: Some(t.uid),
                task_name: t.name.clone(),
                category: "High Float (>44d)",
                severity: Severity::Warn,
                detail: format!("{slack_days:.0}d"),
            });
        }

        // 6. Invalid progress (not started even though start < status, or actual_start in future)
        let future_actual = t.actual_start.is_some_and(|a| a.date() > status);
        let should_have_started = t.percent_complete == 0 && t.start < status && !t.is_milestone();
        if future_actual || should_have_started {
            invalid_progress += 1;
            let detail = if future_actual { "Actual start is after status date" } else { "Start date passed but 0% complete" };
            issues.push(HealthIssue {
                task_uid: Some(t.uid),
                task_name: t.name.clone(),
                category: "Invalid Progress",
                severity: Severity::Warn,
                detail: detail.into(),
            });
        }

        if t.critical {
            critical_count += 1;
        }
    }

    let over_res: Vec<&str> = doc.resources.iter().filter(|r| r.overallocated).map(|r| r.name.as_str()).collect();
    for r in &over_res {
        issues.push(HealthIssue {
            task_uid: None,
            task_name: (*r).into(),
            category: "Overallocated Resource",
            severity: Severity::Fail,
            detail: "Resource exceeds max units".into(),
        });
    }

    let pct_of = |c: usize, t: usize| if t == 0 { 0.0 } else { c as f64 * 100.0 / t as f64 };
    let grade = |p: f64, pass_max: f64, warn_max: f64| -> Severity {
        if p <= pass_max {
            Severity::Pass
        } else if p <= warn_max {
            Severity::Warn
        } else {
            Severity::Fail
        }
    };

    let crit_pct = pct_of(critical_count, total);
    let crit_sev = if crit_pct <= 40.0 {
        Severity::Pass
    } else if crit_pct <= 65.0 {
        Severity::Warn
    } else {
        Severity::Fail
    };

    let checks = vec![
        HealthMetric { name: "Missing Logic", count: open_ends, total, pct: pct_of(open_ends, total), target: "<= 5%", severity: grade(pct_of(open_ends, total), 5.0, 20.0) },
        HealthMetric { name: "Hard Constraints", count: hard_constraints, total, pct: pct_of(hard_constraints, total), target: "<= 5%", severity: grade(pct_of(hard_constraints, total), 5.0, 15.0) },
        HealthMetric { name: "Long Duration (>44d)", count: long_tasks, total, pct: pct_of(long_tasks, total), target: "<= 5%", severity: grade(pct_of(long_tasks, total), 5.0, 15.0) },
        HealthMetric { name: "Late / Missed Deadline", count: late_or_missed, total, pct: pct_of(late_or_missed, total), target: "0%", severity: grade(pct_of(late_or_missed, total), 0.0, 10.0) },
        HealthMetric { name: "High Float (>44d)", count: high_float, total, pct: pct_of(high_float, total), target: "<= 5%", severity: grade(pct_of(high_float, total), 5.0, 20.0) },
        HealthMetric { name: "Invalid Progress", count: invalid_progress, total, pct: pct_of(invalid_progress, total), target: "0%", severity: grade(pct_of(invalid_progress, total), 0.0, 10.0) },
        HealthMetric { name: "Critical Path Ratio", count: critical_count, total, pct: crit_pct, target: "<= 40%", severity: crit_sev },
        HealthMetric {
            name: "Overallocated Resources",
            count: over_res.len(),
            total: doc.resources.len(),
            pct: pct_of(over_res.len(), doc.resources.len()),
            target: "0",
            severity: if over_res.is_empty() { Severity::Pass } else { Severity::Fail },
        },
    ];

    // Weighted health score out of 100
    let mut deductions = 0.0_f64;
    for m in &checks {
        deductions += match m.severity {
            Severity::Pass => 0.0,
            Severity::Warn => 7.0,
            Severity::Fail => 15.0,
        };
    }
    let score = (100.0 - deductions).clamp(0.0, 100.0).round() as u8;
    // Put Fail issues first
    issues.sort_by_key(|i| match i.severity {
        Severity::Fail => 0,
        Severity::Warn => 1,
        Severity::Pass => 2,
    });
    HealthCheck { score, total_leaves: total, checks, issues }
}

// ====================================================================== What-If Delay Impact Simulator

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhatIfMode {
    ExtendDuration,
    DelayStart,
}

#[derive(Clone, Debug)]
pub struct AffectedTask {
    pub uid: u32,
    pub name: String,
    pub old_finish: NaiveDate,
    pub new_finish: NaiveDate,
    pub delta_days: i64,
    pub became_critical: bool,
}

#[derive(Clone, Debug)]
pub struct AffectedPayment {
    pub name: String,
    pub old_due: Option<NaiveDate>,
    pub new_due: Option<NaiveDate>,
    pub delta_days: i64,
    pub net: f64,
}

#[derive(Clone, Debug)]
pub struct WhatIfResult {
    pub task_uid: u32,
    pub task_name: String,
    pub delta_work_days: i64,
    pub old_project_finish: NaiveDate,
    pub new_project_finish: NaiveDate,
    pub project_delta_days: i64,
    pub affected_tasks: Vec<AffectedTask>,
    pub affected_payments: Vec<AffectedPayment>,
}

/// Apply a simulated delay/acceleration to `doc` in-place (used by both simulation and Apply).
pub fn apply_what_if(doc: &mut Project, task_uid: u32, delta_work_days: i64, mode: WhatIfMode) -> Result<(), String> {
    let idx = doc.index_of_uid(task_uid).ok_or_else(|| "Task not found.".to_string())?;
    if doc.tasks[idx].is_summary {
        return Err("Select a non-summary task to simulate.".into());
    }
    let mpd = doc.calendar.minutes_per_day().max(1);
    match mode {
        WhatIfMode::ExtendDuration => {
            let cur = doc.tasks[idx].dur_minutes(mpd);
            let next = (cur + delta_work_days * mpd).max(if doc.tasks[idx].is_milestone() { 0 } else { mpd });
            let unit = doc.tasks[idx].dur_unit;
            let el = doc.tasks[idx].dur_elapsed;
            doc.tasks[idx].set_duration_minutes(next, unit, el, mpd);
            if next > 0 {
                doc.tasks[idx].milestone = false;
            }
        }
        WhatIfMode::DelayStart => {
            let cur_s = doc.tasks[idx].start;
            let new_s = if delta_work_days >= 0 {
                doc.calendar.add_work(cur_s, delta_work_days.clamp(-10_000, 10_000) as i32)
            } else {
                cur_s + Duration::days(delta_work_days)
            };
            if doc.tasks[idx].manual {
                doc.tasks[idx].start = new_s;
                doc.tasks[idx].start_dt = Some(new_s.and_hms_opt(8, 0, 0).unwrap());
            } else {
                doc.tasks[idx].set_snet_at(new_s.and_hms_opt(8, 0, 0).unwrap());
            }
        }
    }
    crate::schedule::schedule(doc).map_err(|e| e.to_string())?;
    Ok(())
}

/// Non-destructive What-If simulation: clone `doc`, apply change, reschedule, and report impact.
pub fn simulate_delay(doc: &Project, task_uid: u32, delta_work_days: i64, mode: WhatIfMode, status: NaiveDate) -> Result<WhatIfResult, String> {
    let idx = doc.index_of_uid(task_uid).ok_or_else(|| "Task not found.".to_string())?;
    let task_name = doc.tasks[idx].name.clone();
    let old_finish = doc.finish_date();
    let old_pay = crate::payments::schedule(doc, status);

    let mut sim = doc.clone();
    apply_what_if(&mut sim, task_uid, delta_work_days, mode)?;
    let new_finish = sim.finish_date();
    let new_pay = crate::payments::schedule(&sim, status);

    let mut affected_tasks = Vec::new();
    for (a, b) in doc.tasks.iter().zip(sim.tasks.iter()) {
        if a.is_summary || !a.active {
            continue;
        }
        let d = (b.finish - a.finish).num_days();
        if d != 0 || (!a.critical && b.critical) {
            affected_tasks.push(AffectedTask {
                uid: a.uid,
                name: a.name.clone(),
                old_finish: a.finish,
                new_finish: b.finish,
                delta_days: d,
                became_critical: !a.critical && b.critical,
            });
        }
    }
    affected_tasks.sort_by(|x, y| y.delta_days.abs().cmp(&x.delta_days.abs()));

    let mut affected_payments = Vec::new();
    for (a, b) in old_pay.rows.iter().zip(new_pay.rows.iter()) {
        if a.due != b.due {
            let dd = match (a.due, b.due) {
                (Some(x), Some(y)) => (y - x).num_days(),
                _ => 0,
            };
            affected_payments.push(AffectedPayment {
                name: a.name.clone(),
                old_due: a.due,
                new_due: b.due,
                delta_days: dd,
                net: b.net,
            });
        }
    }

    Ok(WhatIfResult {
        task_uid,
        task_name,
        delta_work_days,
        old_project_finish: old_finish,
        new_project_finish: new_finish,
        project_delta_days: (new_finish - old_finish).num_days(),
        affected_tasks,
        affected_payments,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Link, LinkType, Payment, PaymentPlan};

    #[test]
    fn health_audit_and_what_if_simulation() {
        let mut p = Project::new();
        p.tasks.clear();
        let d = NaiveDate::from_ymd_opt(2026, 3, 2).unwrap();
        p.start = d;
        let mut t1 = p.new_task("Excavation");
        t1.set_duration_minutes(5 * 480, crate::model::DurUnit::Days, false, 480);
        let mut t2 = p.new_task("Structure");
        t2.set_duration_minutes(10 * 480, crate::model::DurUnit::Days, false, 480);
        t2.predecessors.push(Link::new(t1.uid, LinkType::FS));
        let mut t3 = p.new_task("Unlinked Extra");
        t3.set_duration_minutes(3 * 480, crate::model::DurUnit::Days, false, 480);
        t3.constraint_type = ConstraintType::Mso;
        t3.constraint_date = Some(d);
        p.tasks.extend([t1, t2, t3]);
        let u1 = p.tasks[0].uid;
        let u2 = p.tasks[1].uid;
        crate::schedule::schedule(&mut p).unwrap();
        p.payments = PaymentPlan {
            contract_value: 500_000.0,
            items: vec![Payment { name: "งวดที่ 1".into(), percent: 100.0, task_uid: Some(u2), ..Default::default() }],
            ..Default::default()
        };

        let h = audit(&p, d);
        assert_eq!(h.total_leaves, 3);
        assert!(h.score < 100, "should deduct for missing logic / hard constraint");
        assert!(h.issues.iter().any(|i| i.category == "Hard Constraint"));

        let res = simulate_delay(&p, u1, 5, WhatIfMode::ExtendDuration, d).unwrap();
        assert!(res.project_delta_days >= 5, "delaying critical task pushes finish: {}", res.project_delta_days);
        assert_eq!(res.affected_payments.len(), 1);
        assert!(res.affected_payments[0].delta_days >= 5);
    }
}
