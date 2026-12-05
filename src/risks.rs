//! Risk Register & Issue Log modal editor and helpers.

use crate::app::App;
use crate::i18n::{tr, trf};
use crate::model::{RiskItem, RiskStatus};
use crate::theme;
use eframe::egui::{self, Color32, RichText, Vec2};

#[derive(Clone, Debug)]
pub struct RiskState {
    pub items: Vec<RiskItem>,
    pub sel: Option<usize>,
    pub next_id: u32,
}

impl RiskState {
    pub fn from_doc(doc: &crate::model::Project) -> Self {
        let next_id = doc.risks.iter().map(|r| r.id).max().unwrap_or(0) + 1;
        RiskState { items: doc.risks.clone(), sel: (!doc.risks.is_empty()).then_some(0), next_id }
    }
}

/// Risk Register modal dialog. Returns `Some(true)` when saved, `Some(false)` when cancelled, `None` while open.
pub fn dialog(app: &mut App, ctx: &egui::Context, st: &mut RiskState) -> Option<bool> {
    let mut done: Option<bool> = None;
    let task_choices: Vec<(Option<u32>, String)> = std::iter::once((None, tr("(None)").to_string()))
        .chain(
            app.doc
                .tasks
                .iter()
                .enumerate()
                .filter(|(_, t)| t.active)
                .map(|(k, t)| (Some(t.uid), format!("{}. {}", k + 1, crate::thai::shape(&t.name)))),
        )
        .collect();

    theme::modal(egui::Id::unique("risks_dlg")).show(ctx, |ui| {
        theme::dialog_spacing(ui);
        ui.set_width(700.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Risk Register & Issue Log")).strong().size(15.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(tr("+ Add Risk")).clicked() {
                    let id = st.next_id;
                    st.next_id += 1;
                    st.items.push(RiskItem {
                        id,
                        title: trf("Risk #{}", &[&id.to_string()]),
                        category: tr("Schedule").to_string(),
                        probability: 3,
                        impact: 3,
                        owner: String::new(),
                        mitigation: String::new(),
                        status: RiskStatus::Open,
                        task_uid: app.current_task().map(|i| app.doc.tasks[i].uid),
                    });
                    st.sel = Some(st.items.len() - 1);
                }
            });
        });
        ui.add_space(6.0);

        ui.columns(2, |cols| {
            // Left: list of risks sorted by display order
            cols[0].label(RichText::new(trf("Risks ({})", &[&st.items.len().to_string()])).strong());
            egui::ScrollArea::vertical().id_salt("risk_list").max_height(280.0).show(&mut cols[0], |ui| {
                if st.items.is_empty() {
                    ui.label(RichText::new(tr("No risks recorded yet. Click '+ Add Risk' to add one.")).color(theme::text_dim()));
                }
                for (k, r) in st.items.iter().enumerate() {
                    let sc = r.score();
                    let badge_col = match r.level() {
                        "High" => Color32::from_rgb(0xC4, 0x31, 0x4B),
                        "Medium" => Color32::from_rgb(0xD9, 0x77, 0x06),
                        _ => theme::accent(),
                    };
                    let selected = st.sel == Some(k);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("[{sc:2}]")).strong().color(badge_col));
                        let lbl = format!("{} ({})", crate::thai::shape(&r.title), tr(r.status.label()));
                        if ui.selectable_label(selected, lbl).clicked() {
                            st.sel = Some(k);
                        }
                    });
                }
            });

            // Right: editor for selected risk
            if let Some(k) = st.sel.filter(|&k| k < st.items.len()) {
                let mut delete = false;
                let r = &mut st.items[k];
                egui::Grid::new("risk_edit_grid").num_columns(2).spacing([8.0, 6.0]).show(&mut cols[1], |ui| {
                    ui.label(tr("Title:"));
                    ui.add(egui::TextEdit::singleline(&mut r.title).desired_width(210.0));
                    ui.end_row();

                    ui.label(tr("Category:"));
                    ui.add(egui::TextEdit::singleline(&mut r.category).desired_width(210.0));
                    ui.end_row();

                    ui.label(tr("Probability (1-5):"));
                    let mut p = r.probability as i32;
                    ui.add(egui::DragValue::new(&mut p).range(1..=5));
                    r.probability = p.clamp(1, 5) as u8;
                    ui.end_row();

                    ui.label(tr("Impact (1-5):"));
                    let mut im = r.impact as i32;
                    ui.add(egui::DragValue::new(&mut im).range(1..=5));
                    r.impact = im.clamp(1, 5) as u8;
                    ui.end_row();

                    ui.label(tr("Risk Score:"));
                    let sc = r.score();
                    ui.label(RichText::new(format!("{sc} ({})", tr(r.level()))).strong());
                    ui.end_row();

                    ui.label(tr("Status:"));
                    egui::ComboBox::from_id_salt("risk_status").selected_text(tr(r.status.label())).show_ui(ui, |ui| {
                        for s in [RiskStatus::Open, RiskStatus::Mitigated, RiskStatus::Closed] {
                            ui.selectable_value(&mut r.status, s, tr(s.label()));
                        }
                    });
                    ui.end_row();

                    ui.label(tr("Owner:"));
                    ui.add(egui::TextEdit::singleline(&mut r.owner).desired_width(210.0));
                    ui.end_row();

                    ui.label(tr("Linked Task:"));
                    let cur_t = task_choices.iter().find(|(u, _)| *u == r.task_uid).map(|(_, s)| s.clone()).unwrap_or_else(|| tr("(None)").to_string());
                    egui::ComboBox::from_id_salt("risk_task").width(210.0).selected_text(cur_t).show_ui(ui, |ui| {
                        for (u, lbl) in &task_choices {
                            ui.selectable_value(&mut r.task_uid, *u, lbl);
                        }
                    });
                    ui.end_row();

                    ui.label(tr("Mitigation:"));
                    ui.add(egui::TextEdit::multiline(&mut r.mitigation).desired_rows(3).desired_width(210.0));
                    ui.end_row();
                });
                cols[1].add_space(4.0);
                if cols[1].button(tr("Delete Risk")).clicked() {
                    delete = true;
                }
                if delete {
                    st.items.remove(k);
                    st.sel = if st.items.is_empty() { None } else { Some(k.min(st.items.len() - 1)) };
                }
            }
        });

        ui.add_space(10.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add(egui::Button::new(tr("Cancel")).min_size(Vec2::new(76.0, 26.0))).clicked() {
                done = Some(false);
            }
            if ui.add(egui::Button::new(RichText::new(tr("OK")).strong()).min_size(Vec2::new(76.0, 26.0))).clicked() {
                done = Some(true);
            }
        });
    });

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        done = Some(false);
    }
    if done == Some(true) {
        app.checkpoint();
        app.doc.risks = st.items.clone();
        app.status = trf("Saved {} risk(s)", &[&app.doc.risks.len().to_string()]);
    }
    done
}
