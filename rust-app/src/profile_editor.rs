//! Private display preferences. Academic/profile fields are never offered or writable here.
use crate::manual_editor::{Choice, EditorError, EditorSheet, Field, Result};
use cu_store::{ScopedPreferences, VersionedSettings};

pub struct LocalSettingsEditor {
    binding: [u8; 16],
    original: VersionedSettings,
    pub sheet: EditorSheet,
    finished: bool,
}

fn choice(key: &'static str, label: &'static str, value: bool) -> Field {
    Field {
        key,
        label,
        widget: "choice",
        required: true,
        value: value.to_string(),
        choices: [("true", "On"), ("false", "Off")]
            .map(|(value, label)| Choice {
                value: value.into(),
                label: label.into(),
            })
            .into(),
    }
}

pub fn open(p: &ScopedPreferences, b: [u8; 16]) -> Result<LocalSettingsEditor> {
    let original = p.read(b).map_err(|_| EditorError::Unavailable)?;
    opened(b, original)
}

/// A verified account without preferences receives defaults without any write.
pub fn open_defaults(b: [u8; 16]) -> Result<LocalSettingsEditor> {
    opened(
        b,
        VersionedSettings {
            revision: 0,
            settings: Default::default(),
        },
    )
}

fn opened(b: [u8; 16], original: VersionedSettings) -> Result<LocalSettingsEditor> {
    if b == [0; 16] {
        return Err(EditorError::Unavailable);
    }
    let s = &original.settings;
    let fields = vec![
        choice("dark", "Dark theme", s.dark),
        choice("hidden", "Hide CGPA", s.cgpa_hidden),
    ];
    Ok(LocalSettingsEditor {
        binding: b,
        original,
        sheet: EditorSheet {
            title: "Display and privacy preferences".into(),
            fields,
            can_delete: false,
        },
        finished: false,
    })
}

pub(crate) fn display_choices(input: &[(String, String)]) -> Result<(bool, bool)> {
    if input.len() != 2 {
        return Err(EditorError::Invalid("fields"));
    }
    let mut dark = None;
    let mut hidden = None;
    for (key, value) in input {
        let (place, label) = match key.as_str() {
            "dark" if dark.is_none() => (&mut dark, "dark"),
            "hidden" if hidden.is_none() => (&mut hidden, "hidden"),
            _ => return Err(EditorError::Invalid("fields")),
        };
        *place = Some(match value.as_str() {
            "true" => true,
            "false" => false,
            _ => return Err(EditorError::Invalid(label)),
        });
    }
    dark.zip(hidden).ok_or(EditorError::Invalid("fields"))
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
        let (dark, hidden) = display_choices(input)?;
        let mut s = self.original.settings.clone();
        // Retain any old fields as private legacy data, but never change or display them.
        s.dark = dark;
        s.cgpa_hidden = hidden;
        p.save(b, self.original.revision, &s, revision)
            .map_err(|_| EditorError::ChangedOrProtected)?;
        self.finished = true;
        Ok(())
    }
}
