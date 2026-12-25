//! A finding: rule key, where, how bad, what.

/// BSL LS severities as LSP reports them (Blocker/Critical -> Error, Major -> Warning,
/// Minor -> Information, Info -> Hint).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
    Information,
    Hint,
}

impl Severity {
    pub fn name(self) -> &'static str {
        match self {
            Severity::Error => "Error",
            Severity::Warning => "Warning",
            Severity::Information => "Information",
            Severity::Hint => "Hint",
        }
    }
}

/// What the finding asks of the developer: `Error` - must be fixed (a bug, a vulnerability, code 1C will
/// not run as meant), `Warning` - a suggestion (style, readability, things to review).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Error,
    Warning,
}

impl Level {
    /// By the rule's SonarQube type and severity: ERROR and VULNERABILITY, and anything BLOCKER, must be fixed;
    /// CODE_SMELL and SECURITY_HOTSPOT (to review) are suggestions.
    pub fn of(kind: &str, severity: &str) -> Level {
        match (kind, severity) {
            ("ERROR" | "VULNERABILITY", _) | (_, "BLOCKER") => Level::Error,
            _ => Level::Warning,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Level::Error => "error",
            Level::Warning => "warning",
        }
    }
}

/// Positions are 0-based lines and UTF-16 columns, as in LSP and BSL LS reports.
pub type Pos = (usize, usize);

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub code: &'static str,
    pub severity: Severity,
    pub range: (Pos, Pos),
    pub message: String,
    /// Other places that make the finding (LSP relatedInformation, BSL LS «+1»).
    pub related: Vec<(Pos, Pos)>,
}
