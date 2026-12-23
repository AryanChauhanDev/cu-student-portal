# Academic panel structure fixtures

Fresh synthetic data only. No student records, credentials, cookies or page
responses are included. These fixtures preserve the **structure** seen in the
primary public developer fixtures below, not the values. They are compatibility
evidence, not an official CUIMS specification or proof of a live user session.

Pinned public source revision: `Arshgill01/cuims-clear@77aa0364adf79e2dea4d7bb679d32cb93131a78a`.

- [Marks fixture](https://github.com/Arshgill01/cuims-clear/blob/77aa0364adf79e2dea4d7bb679d32cb93131a78a/tests/fixtures/cuims/marks-current.html#L11-L30): exact `frmStudentMarksView.aspx` form destination; no section heading; layout table wrapping `div#accordion`, direct `h3` course title/code and sibling panel with hidden input plus visible assessment table. Table columns explicitly name Exam Description, Max. Marks and Marks Obtd. Hidden input is not read.
- [Result fixture](https://github.com/Arshgill01/cuims-clear/blob/77aa0364adf79e2dea4d7bb679d32cb93131a78a/tests/fixtures/cuims/result.html#L28-L58): exact `result.aspx` destination, no section heading; `_dvResult` root, explicit CGPA label plus `_lblCGPA` span. Each outer result-table TD contains a `_div_sticky_N` semester block followed by the panel with matching `_Repeater1_N` course table. Semester is read from that owned visible `_lblSem_N`, never from a global selection, adjacent semester, SGPA or table order.
- [Author's parser](https://github.com/Arshgill01/cuims-clear/blob/77aa0364adf79e2dea4d7bb679d32cb93131a78a/outputs/cuims-clear-chrome/marks-model.js#L232-L277) and [result parser](https://github.com/Arshgill01/cuims-clear/blob/77aa0364adf79e2dea4d7bb679d32cb93131a78a/outputs/cuims-clear-chrome/marks-model.js#L351-L375) corroborate ownership relationships. Their weighting assumptions, fallback selection, hidden-data parsing and grade-point inference are **not** used.

Run `python qa/browser_grade_panels.py --chromium PATH --wire-dir DIR` from
`rust-app`. All browser URLs are locally intercepted; no CUIMS requests occur.
`--baseline` on the exact starting commit reproduces both unheaded-layout misses.
`cargo run --locked --example verify_grade_panels -- DIR` replays the captured
synthetic wires through the real native parser, including account mismatch
rejection. This does not claim database persistence, Android WebView behavior or
live CUIMS compatibility. Those remain separate integration checks.
