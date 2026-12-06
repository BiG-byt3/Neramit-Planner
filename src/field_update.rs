//! Field Progress Round-Trip: export a mobile-ready single-file offline HTML form for site
//! foremen to update % Complete & notes, then import the resulting JSON back with a Preview Diff.

use crate::app::App;
use crate::i18n::{tr, trf};
use crate::model::Project;
use crate::theme;
use chrono::NaiveDate;
use eframe::egui::{self, Color32, RichText};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FieldUpdateItem {
    pub uid: u32,
    pub percent_complete: u8,
    #[serde(default)]
    pub note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FieldUpdatePayload {
    #[serde(default)]
    pub project: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub updates: Vec<FieldUpdateItem>,
}

#[derive(Clone, Debug)]
pub struct DiffRow {
    pub uid: u32,
    pub task_idx: usize,
    pub name: String,
    pub old_pct: u8,
    pub new_pct: u8,
    pub note: String,
    pub apply: bool,
}

#[derive(Clone, Debug)]
pub struct FieldImportState {
    pub source_name: String,
    pub rows: Vec<DiffRow>,
}

fn html_esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Generate a standalone mobile-friendly HTML form that exports a `.json` update file.
pub fn export_field_form_html(doc: &Project, status: NaiveDate, thai: bool) -> String {
    let title = if doc.title.trim().is_empty() {
        if thai { "อัปเดตความคืบหน้าหน้างาน" } else { "Site Progress Update" }
    } else {
        doc.title.trim()
    };
    let mut rows_html = String::new();
    for t in doc.tasks.iter().filter(|t| t.active && !t.is_summary) {
        let name = html_esc(t.name.trim());
        let dates = format!("{} - {}", t.start.format("%d/%m/%Y"), t.finish.format("%d/%m/%Y"));
        let note_ph = if thai { "หมายเหตุหน้างาน..." } else { "Site note..." };
        rows_html.push_str(&format!(
            r#"<tr data-uid="{uid}" data-old="{pct}">
<td><strong>{name}</strong><div class="sub">{dates}</div></td>
<td><input type="number" class="pct" min="0" max="100" value="{pct}"> %</td>
<td><input type="text" class="note" placeholder="{note_ph}"></td>
</tr>
"#,
            uid = t.uid,
            pct = t.percent_complete.min(100),
            name = name,
            dates = dates,
            note_ph = note_ph,
        ));
    }
    let h_title = html_esc(title);
    let lbl_btn = if thai { "ดาวน์โหลดไฟล์อัปเดต (.json)" } else { "Download Update (.json)" };
    let lbl_hint = if thai {
        "กรอก % ความคืบหน้าล่าสุดแล้วกดปุ่มด้านล่าง เพื่อส่งไฟล์ .json กลับให้ PM นำเข้าใน Neramit Planner"
    } else {
        "Update % Complete and notes below, then tap the button to download a .json file for Neramit Planner."
    };
    let col_task = if thai { "รายการงาน" } else { "Task" };
    let col_pct = if thai { "% เสร็จ" } else { "% Complete" };
    let col_note = if thai { "หมายเหตุหน้างาน" } else { "Site Note" };

    format!(
        r#"<!doctype html>
<html lang="{lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>{h_title} - Field Update</title>
<style>
body{{font-family:'Leelawadee UI','Segoe UI',system-ui,sans-serif;margin:0;background:#f4f6f8;color:#1f2937}}
header{{background:#217346;color:#fff;padding:16px 20px}}
header h1{{margin:0;font-size:18px}}
header p{{margin:4px 0 0;font-size:13px;opacity:.9}}
main{{max-width:900px;margin:16px auto;padding:0 12px 60px}}
.hint{{background:#e8f5e9;border-left:4px solid #217346;padding:10px 12px;border-radius:4px;font-size:13px;margin-bottom:12px}}
table{{width:100%;border-collapse:collapse;background:#fff;border-radius:8px;overflow:hidden;box-shadow:0 1px 3px rgba(0,0,0,.08)}}
th,td{{padding:10px;border-bottom:1px solid #e5e7eb;text-align:left;font-size:14px}}
th{{background:#f9fafb;font-weight:600}}
.sub{{font-size:11px;color:#6b7280;margin-top:2px}}
input.pct{{width:64px;padding:6px;font-size:14px;border:1px solid #cbd5e1;border-radius:4px}}
input.note{{width:100%;box-sizing:border-box;padding:6px;font-size:13px;border:1px solid #cbd5e1;border-radius:4px}}
.bar{{position:sticky;bottom:0;background:#fff;border-top:1px solid #e5e7eb;padding:12px;text-align:center}}
button{{background:#217346;color:#fff;border:0;padding:12px 24px;font-size:15px;font-weight:600;border-radius:8px;cursor:pointer}}
button:hover{{background:#185a36}}
</style>
</head>
<body>
<header>
  <h1>📋 {h_title}</h1>
  <p>Status Date: {status}</p>
</header>
<main>
  <div class="hint">{lbl_hint}</div>
  <table>
    <thead><tr><th>{col_task}</th><th>{col_pct}</th><th>{col_note}</th></tr></thead>
    <tbody>{rows_html}</tbody>
  </table>
</main>
<div class="bar"><button onclick="downloadJson()">{lbl_btn}</button></div>
<script>
function downloadJson(){{
  const updates=[];
  document.querySelectorAll('tbody tr').forEach(tr=>{{
    const uid=Number(tr.dataset.uid);
    const oldPct=Number(tr.dataset.old);
    const pct=Math.max(0,Math.min(100,Math.round(Number(tr.querySelector('.pct').value)||0)));
    const note=tr.querySelector('.note').value.trim();
    if(pct!==oldPct || note.length>0){{
      updates.push({{uid,percent_complete:pct,note}});
    }}
  }});
  const payload={{project:{proj_json},updated_at:new Date().toISOString().slice(0,10),updates}};
  const blob=new Blob([JSON.stringify(payload,null,2)],{{type:'application/json'}});
  const a=document.createElement('a');
  a.href=URL.createObjectURL(blob);
  a.download='field-update-'+payload.updated_at+'.json';
  a.click();
}}
</script>
</body>
</html>"#,
        lang = if thai { "th" } else { "en" },
        h_title = h_title,
        status = status.format("%d/%m/%Y"),
        lbl_hint = lbl_hint,
        col_task = col_task,
        col_pct = col_pct,
        col_note = col_note,
        rows_html = rows_html,
        lbl_btn = lbl_btn,
        proj_json = serde_json::to_string(title).unwrap_or_else(|_| "\"Project\"".into()),
    )
}

/// Parse a field update JSON string and compute the diff against the current project.
pub fn parse_and_diff(doc: &Project, json_text: &str) -> Result<Vec<DiffRow>, String> {
    let payload: FieldUpdatePayload = serde_json::from_str(json_text).map_err(|e| format!("Invalid field update JSON: {e}"))?;
    let mut rows = Vec::new();
    for u in payload.updates {
        if let Some((idx, t)) = doc.tasks.iter().enumerate().find(|(_, t)| t.uid == u.uid && !t.is_summary) {
            let new_pct = u.percent_complete.min(100);
            let note = u.note.trim().to_string();
            if new_pct != t.percent_complete || !note.is_empty() {
                rows.push(DiffRow {
                    uid: u.uid,
                    task_idx: idx,
                    name: t.name.clone(),
                    old_pct: t.percent_complete,
                    new_pct,
                    note,
                    apply: true,
                });
            }
        }
    }
    Ok(rows)
}

/// Apply approved diff rows to the project; returns the count of updated tasks.
pub fn apply_diff(doc: &mut Project, rows: &[DiffRow]) -> usize {
    let mut changed = 0;
    for r in rows.iter().filter(|r| r.apply) {
        if let Some(t) = doc.tasks.iter_mut().find(|t| t.uid == r.uid) {
            t.percent_complete = r.new_pct.min(100);
            if !r.note.is_empty() {
                if t.notes.is_empty() {
                    t.notes = r.note.clone();
                } else {
                    t.notes.push('\n');
                    t.notes.push_str(&r.note);
                }
            }
            changed += 1;
        }
    }
    changed
}

pub fn dialog(app: &mut App, ctx: &egui::Context, st: &mut FieldImportState) -> Option<bool> {
    let mut done = None;
    crate::theme::modal(egui::Id::unique("field_import_dlg")).show(ctx, |ui| {
        crate::theme::dialog_spacing(ui);
        ui.set_width(780.0);
        ui.label(RichText::new(tr("Import Field Progress Update (Preview Diff)")).strong().size(15.0));
        ui.label(RichText::new(&st.source_name).color(theme::text_dim()));
        ui.add_space(6.0);
        if st.rows.is_empty() {
            ui.label(RichText::new(tr("No matching task changes found in this file.")).color(theme::text_dim()));
        } else {
            let sel_cnt = st.rows.iter().filter(|r| r.apply).count();
            ui.label(RichText::new(trf("Selected {} of {} task updates", &[&sel_cnt.to_string(), &st.rows.len().to_string()])).color(theme::accent()).strong());
            ui.add_space(4.0);
            egui::ScrollArea::vertical().id_salt("fi_scroll").max_height(320.0).auto_shrink([false, true]).show(ui, |ui| {
                egui::Grid::new("fi_grid").striped(true).num_columns(5).spacing([10.0, 4.0]).show(ui, |ui| {
                    for h in ["Apply", "Task", "Old %", "New %", "Site Note"] {
                        ui.label(RichText::new(tr(h)).strong());
                    }
                    ui.end_row();
                    for r in &mut st.rows {
                        ui.checkbox(&mut r.apply, "");
                        ui.label(crate::thai::shape(&r.name).to_string());
                        ui.label(format!("{}%", r.old_pct));
                        let col = if r.new_pct > r.old_pct { theme::accent() } else { Color32::from_rgb(0xC9, 0x7A, 0x00) };
                        ui.label(RichText::new(format!("{}% ({:+})", r.new_pct, r.new_pct as i32 - r.old_pct as i32)).strong().color(col));
                        ui.label(crate::thai::shape(&r.note).to_string());
                        ui.end_row();
                    }
                });
            });
        }
        ui.add_space(8.0);
        let (ok, cancel) = crate::dialogs::buttons(ui, "Apply");
        if ok {
            done = Some(true);
        } else if cancel {
            done = Some(false);
        }
    });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        done = Some(false);
    }
    if done == Some(true) {
        let count = st.rows.iter().filter(|r| r.apply).count();
        if count > 0 {
            app.checkpoint();
            let applied = apply_diff(&mut app.doc, &st.rows);
            app.recalc();
            app.status = trf("Applied {} field progress updates", &[&applied.to_string()]);
        }
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_update_export_and_import_roundtrip() {
        let start = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
        let mut doc = crate::templates::build_template(10, start, true).unwrap();
        let html = export_field_form_html(&doc, start, true);
        assert!(html.contains("downloadJson()"));
        let leaf_uid = doc.tasks.iter().find(|t| !t.is_summary).unwrap().uid;
        let payload = serde_json::json!({
            "project": doc.title,
            "updated_at": "2026-06-15",
            "updates": [{ "uid": leaf_uid, "percent_complete": 75, "note": "เทปูนแล้วเสร็จ 75%" }]
        })
        .to_string();
        let diff = parse_and_diff(&doc, &payload).unwrap();
        assert_eq!(diff.len(), 1);
        assert_eq!(diff[0].new_pct, 75);
        let applied = apply_diff(&mut doc, &diff);
        assert_eq!(applied, 1);
        let t = doc.tasks.iter().find(|t| t.uid == leaf_uid).unwrap();
        assert_eq!(t.percent_complete, 75);
        assert!(t.notes.contains("เทปูนแล้วเสร็จ 75%"));
    }
}
