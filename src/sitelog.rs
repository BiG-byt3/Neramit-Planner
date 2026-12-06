//! Daily Site & Weather Log (บันทึกประจำวันหน้างาน: สภาพอากาศ, ชั่วโมงฝนตก/หยุดงาน, กำลังคน, เครื่องจักร).

use crate::app::App;
use crate::i18n::tr;
use crate::model::{SiteLogEntry, WeatherKind};
use crate::theme;
use eframe::egui::{self, Color32, RichText};

#[derive(Clone, Debug)]
pub struct SiteLogState {
    pub logs: Vec<SiteLogEntry>,
    pub new_work: String,
    pub new_issues: String,
    pub new_weather: WeatherKind,
    pub new_rain_hrs: f64,
    pub new_workers: u32,
    pub new_equipment: u32,
}

pub fn open(app: &mut App) {
    app.dialog = Some(crate::dialogs::Dialog::SiteLog(SiteLogState {
        logs: app.doc.site_logs.clone(),
        new_work: String::new(),
        new_issues: String::new(),
        new_weather: WeatherKind::Clear,
        new_rain_hrs: 0.0,
        new_workers: 10,
        new_equipment: 1,
    }));
}

pub fn dialog(app: &mut App, ctx: &egui::Context, st: &mut SiteLogState) -> Option<bool> {
    let mut done = None;
    let today = app.status_instant().date();
    crate::theme::modal(egui::Id::unique("site_log_dlg")).show(ctx, |ui| {
        crate::theme::dialog_spacing(ui);
        ui.set_width(860.0);
        ui.label(RichText::new(tr("Daily Site & Weather Log")).strong().size(15.0));
        ui.add_space(4.0);

        let total_rain: f64 = st.logs.iter().map(|l| l.rain_delay_hours).sum();
        let peak_workers: u32 = st.logs.iter().map(|l| l.workers_count).max().unwrap_or(0);
        let avg_workers: f64 = if st.logs.is_empty() {
            0.0
        } else {
            st.logs.iter().map(|l| l.workers_count as f64).sum::<f64>() / st.logs.len() as f64
        };
        ui.label(
            RichText::new(format!(
                "{}: {}   |   {}: {:.1} h   |   {}: {} (avg {:.1})",
                tr("Logged Days"),
                st.logs.len(),
                tr("Rain Delay"),
                total_rain,
                tr("Peak Manpower"),
                peak_workers,
                avg_workers
            ))
            .strong()
            .color(theme::accent()),
        );
        ui.add_space(6.0);

        // Quick-add row
        ui.horizontal(|ui| {
            ui.label(tr("Weather"));
            egui::ComboBox::from_id_salt("sl_new_w").width(110.0).selected_text(tr(st.new_weather.label())).show_ui(ui, |ui| {
                for w in [WeatherKind::Clear, WeatherKind::Cloudy, WeatherKind::LightRain, WeatherKind::HeavyRain, WeatherKind::Storm] {
                    ui.selectable_value(&mut st.new_weather, w, tr(w.label()));
                }
            });
            ui.label(tr("Rain (h)"));
            ui.add(egui::DragValue::new(&mut st.new_rain_hrs).range(0.0..=24.0).speed(0.5));
            ui.label(tr("Workers"));
            ui.add(egui::DragValue::new(&mut st.new_workers).range(0..=5000));
            ui.label(tr("Equip."));
            ui.add(egui::DragValue::new(&mut st.new_equipment).range(0..=500));
        });
        ui.horizontal(|ui| {
            ui.add_sized([340.0, 22.0], egui::TextEdit::singleline(&mut st.new_work).hint_text(tr("Work performed today...")));
            ui.add_sized([280.0, 22.0], egui::TextEdit::singleline(&mut st.new_issues).hint_text(tr("Issues / delays / remarks...")));
            if ui.button(tr("+ Add Log")).clicked() {
                let id = st.logs.iter().map(|l| l.id).max().unwrap_or(0) + 1;
                st.logs.push(SiteLogEntry {
                    id,
                    date: today,
                    weather: st.new_weather,
                    rain_delay_hours: st.new_rain_hrs,
                    workers_count: st.new_workers,
                    equipment_count: st.new_equipment,
                    work_done: st.new_work.trim().to_string(),
                    issues: st.new_issues.trim().to_string(),
                });
                st.logs.sort_by(|a, b| b.date.cmp(&a.date).then(b.id.cmp(&a.id)));
                st.new_work.clear();
                st.new_issues.clear();
                st.new_rain_hrs = 0.0;
            }
        });
        ui.separator();

        let mut remove = None;
        egui::ScrollArea::vertical().id_salt("sl_scroll").max_height(300.0).auto_shrink([false, true]).show(ui, |ui| {
            if st.logs.is_empty() {
                ui.label(RichText::new(tr("No site logs yet. Add a daily log above.")).color(theme::text_dim()));
                return;
            }
            egui::Grid::new("sl_grid").striped(true).num_columns(7).spacing([8.0, 4.0]).show(ui, |ui| {
                for h in ["Date", "Weather", "Rain (h)", "Workers", "Work Performed", "Issues / Remarks", ""] {
                    ui.label(RichText::new(tr(h)).strong());
                }
                ui.end_row();
                for (k, entry) in st.logs.iter_mut().enumerate() {
                    ui.label(entry.date.format("%d/%m/%Y").to_string());
                    egui::ComboBox::from_id_salt(("sl_w", k)).width(105.0).selected_text(tr(entry.weather.label())).show_ui(ui, |ui| {
                        for w in [WeatherKind::Clear, WeatherKind::Cloudy, WeatherKind::LightRain, WeatherKind::HeavyRain, WeatherKind::Storm] {
                            ui.selectable_value(&mut entry.weather, w, tr(w.label()));
                        }
                    });
                    let rain_col = if entry.rain_delay_hours > 0.0 { Color32::from_rgb(0xC4, 0x31, 0x4B) } else { theme::text_color() };
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut entry.rain_delay_hours).range(0.0..=24.0).speed(0.5));
                        if entry.rain_delay_hours > 0.0 {
                            ui.label(RichText::new("!").strong().color(rain_col));
                        }
                    });
                    ui.add(egui::DragValue::new(&mut entry.workers_count).range(0..=5000));
                    ui.add_sized([220.0, 22.0], egui::TextEdit::singleline(&mut entry.work_done));
                    ui.add_sized([190.0, 22.0], egui::TextEdit::singleline(&mut entry.issues));
                    if ui.small_button("×").clicked() {
                        remove = Some(k);
                    }
                    ui.end_row();
                }
            });
        });
        if let Some(k) = remove {
            st.logs.remove(k);
        }

        ui.add_space(6.0);
        let (ok, cancel) = crate::dialogs::buttons(ui, "OK");
        if ok {
            done = Some(true);
        } else if cancel {
            done = Some(false);
        }
    });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        done = Some(false);
    }
    if done == Some(true) && app.doc.site_logs != st.logs {
        app.checkpoint();
        app.doc.site_logs = st.logs.clone();
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Project;
    use chrono::NaiveDate;

    #[test]
    fn site_log_rain_delay_sums_accurately() {
        let mut p = Project::new();
        let d = NaiveDate::from_ymd_opt(2026, 7, 10).unwrap();
        p.site_logs.push(SiteLogEntry {
            id: 1,
            date: d,
            weather: WeatherKind::HeavyRain,
            rain_delay_hours: 3.5,
            workers_count: 24,
            equipment_count: 2,
            work_done: "เทคอนกรีตเสาชั้น 2".into(),
            issues: "ฝนตกหนักบ่าย 2".into(),
        });
        p.site_logs.push(SiteLogEntry {
            id: 2,
            date: d + chrono::Duration::days(1),
            weather: WeatherKind::Clear,
            rain_delay_hours: 0.0,
            workers_count: 28,
            equipment_count: 3,
            work_done: "แกะแบบและบ่มคอนกรีต".into(),
            issues: String::new(),
        });
        assert!((p.total_rain_delay_hours() - 3.5).abs() < 1e-6);
    }
}
