//! These are personal date-level annotations. This editor cannot mutate CUIMS totals or official history.
use crate::manual_editor::{date, field, Choice, EditorError as E, EditorSheet, Result};
use cu_store::{AttendanceMark as Mark, RowVersion, ScopedStore};
use std::collections::BTreeMap;
pub fn command(a: &str) -> Option<(i64, bool)> {
    let (id, change) = if let Some(id) = a.strip_prefix("new-attendance-note-") {
        (id, false)
    } else {
        (a.strip_prefix("correct-attendance-note-")?, true)
    };
    if id.is_empty()
        || id.len() > 19
        || id.starts_with('0')
        || !id.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    Some((id.parse().ok()?, change))
}
pub struct NoteEditor {
    pub sheet: EditorSheet,
    parent: RowVersion,
    b: [u8; 16],
    existing: Option<BTreeMap<String, i64>>,
    done: bool,
}
impl NoteEditor {
    pub fn open(s: &ScopedStore, b: [u8; 16], id: i64, correct: bool) -> Result<Self> {
        let parent = s
            .manual_subject_revision(b, id)
            .map_err(|_| E::Unavailable)?
            .ok_or(E::ChangedOrProtected)?;
        let mut day = field(
            "date",
            if correct {
                "Saved note to correct"
            } else {
                "Date (YYYY-MM-DD)"
            },
            if correct { "choice" } else { "date" },
            true,
            "",
        );
        let existing = if correct {
            let mut revs = BTreeMap::new();
            for r in s.local_attendance_for(b, id).map_err(|_| E::Unavailable)? {
                if !date(&r.date) {
                    continue;
                }
                let mark = match r.mark {
                    Mark::Present => "Present",
                    Mark::Absent => "Absent",
                    Mark::Cancelled => "Cancelled",
                };
                revs.insert(r.date.clone(), r.updated_at);
                day.choices.push(Choice {
                    value: r.date.clone(),
                    label: format!("{} · {mark}", r.date),
                });
            }
            if revs.is_empty() {
                return Err(E::ChangedOrProtected);
            }
            Some(revs)
        } else {
            None
        };
        let mut mark = field(
            "mark",
            "Local attendance note (does not change CUIMS)",
            "choice",
            true,
            "",
        );
        mark.choices = [("P", "Present"), ("A", "Absent"), ("C", "Cancelled")]
            .into_iter()
            .map(|(k, v)| Choice {
                value: k.into(),
                label: v.into(),
            })
            .collect();
        let title = if correct {
            "Correct a saved local note"
        } else {
            "Add a local attendance note"
        };
        Ok(Self {
            sheet: EditorSheet {
                title: title.into(),
                fields: vec![day, mark],
                can_delete: false,
            },
            parent,
            b,
            existing,
            done: false,
        })
    }
    pub fn save(
        &mut self,
        s: &mut ScopedStore,
        b: [u8; 16],
        fields: &[(String, String)],
        at: i64,
    ) -> Result<()> {
        if self.done || self.b != b {
            return Err(E::ChangedOrProtected);
        }
        if fields.len() != 2 {
            return Err(E::Invalid("fields"));
        }
        let mut day = None;
        let mut mark = None;
        for (k, v) in fields {
            match k.as_str() {
                "date" if day.is_none() && date(v) => day = Some(v.as_str()),
                "mark" if mark.is_none() => {
                    mark = Some(match v.as_str() {
                        "P" => Mark::Present,
                        "A" => Mark::Absent,
                        "C" => Mark::Cancelled,
                        _ => return Err(E::Invalid("mark")),
                    })
                }
                "date" => return Err(E::Invalid("date")),
                _ => return Err(E::Invalid("fields")),
            }
        }
        let d = day.ok_or(E::Invalid("date"))?;
        let expected = match &self.existing {
            Some(m) => Some(*m.get(d).ok_or(E::Invalid("date"))?),
            None => None,
        };
        s.save_attendance_note(
            b,
            self.parent,
            d,
            mark.ok_or(E::Invalid("mark"))?,
            expected,
            at,
        )
        .map_err(|_| E::ChangedOrProtected)?;
        self.done = true;
        Ok(())
    }
}
