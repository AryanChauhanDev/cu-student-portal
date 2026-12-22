//! App-private manual settings. Native forms never write verified identity, official
//! observations, session readiness, file paths or a photo reference.
use crate::manual_editor::{Choice, EditorError, EditorSheet, Field, Result};
use cu_store::{ScopedPreferences, VersionedSettings};
pub struct LocalSettingsEditor {
    binding: [u8; 16],
    original: VersionedSettings,
    pub sheet: EditorSheet,
    finished: bool,
}
fn f(key: &'static str, label: &'static str, widget: &'static str, value: String) -> Field {
    Field {
        key,
        label,
        widget,
        required: widget != "text",
        value,
        choices: if widget == "choice" {
            [("true", "On"), ("false", "Off")]
                .map(|(value, label)| Choice {
                    value: value.into(),
                    label: label.into(),
                })
                .into()
        } else {
            vec![]
        },
    }
}
pub fn open(p: &ScopedPreferences, b: [u8; 16]) -> Result<LocalSettingsEditor> {
    let original = p.read(b).map_err(|_| EditorError::Unavailable)?;
    opened(b, original)
}
/// For a verified account with no previous preferences file. Opening/cancelling writes nothing.
pub fn open_defaults(b: [u8; 16]) -> Result<LocalSettingsEditor> {
    if b == [0; 16] {
        return Err(EditorError::Unavailable);
    }
    opened(
        b,
        VersionedSettings {
            revision: 0,
            settings: Default::default(),
        },
    )
}
fn opened(b: [u8; 16], original: VersionedSettings) -> Result<LocalSettingsEditor> {
    let s = &original.settings;
    let fields = vec![
        f("name", "Local display name", "text", s.name.clone()),
        f("course", "Local course", "text", s.course.clone()),
        f("section", "Local section", "text", s.section.clone()),
        f("mentor", "Local mentor", "text", s.mentor.clone()),
        f(
            "target",
            "Default attendance target (%)",
            "integer",
            s.target.to_string(),
        ),
        f("dark", "Dark theme", "choice", s.dark.to_string()),
        f("hidden", "Hide CGPA", "choice", s.cgpa_hidden.to_string()),
    ];
    Ok(LocalSettingsEditor {
        binding: b,
        original,
        sheet: EditorSheet {
            title: "Edit local profile and preferences".into(),
            fields,
            can_delete: false,
        },
        finished: false,
    })
}
impl LocalSettingsEditor {
    pub fn cancel(self) {}
    pub fn submit(
        &mut self,
        p: &mut ScopedPreferences,
        b: [u8; 16],
        input: &[(String, String)],
        revision: i64,
    ) -> Result<()> {
        if b != self.binding || self.finished {
            return Err(EditorError::ChangedOrProtected);
        }
        if self.sheet.fields.len() != input.len() {
            return Err(EditorError::Invalid("fields"));
        }
        let mut s = self.original.settings.clone();
        let mut seen = std::collections::BTreeSet::new();
        for (k, v) in input {
            let v = v.trim();
            if v.len() > 512 || v.chars().any(char::is_control) || !seen.insert(k) {
                return Err(EditorError::Invalid("fields"));
            }
            match k.as_str() {
                "name" => s.name = v.into(),
                "course" => s.course = v.into(),
                "section" => s.section = v.into(),
                "mentor" => s.mentor = v.into(),
                "target" => {
                    let t = v
                        .parse::<u8>()
                        .ok()
                        .filter(|t| (60..=95).contains(t))
                        .ok_or(EditorError::Invalid("target"))?;
                    s.target = t;
                }
                "dark" => s.dark = v.parse().map_err(|_| EditorError::Invalid("dark"))?,
                "hidden" => {
                    s.cgpa_hidden = v.parse().map_err(|_| EditorError::Invalid("hidden"))?
                }
                _ => return Err(EditorError::Invalid("fields")),
            }
        }
        p.save(b, self.original.revision, &s, revision)
            .map_err(|_| EditorError::ChangedOrProtected)?;
        self.finished = true;
        Ok(())
    }
}
