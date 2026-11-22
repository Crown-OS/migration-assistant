//! Findings and the report that carries them, worst first.

use std::borrow::Cow;

use super::Facts;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Note,
    Warning,
    Blocker,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub severity: Severity,
    pub title: Cow<'static, str>,
    /// What it means and, for a blocker, what the user can do about it.
    pub detail: Cow<'static, str>,
}

impl Finding {
    pub fn new(
        severity: Severity,
        title: impl Into<Cow<'static, str>>,
        detail: impl Into<Cow<'static, str>>,
    ) -> Self {
        Self {
            severity,
            title: title.into(),
            detail: detail.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    findings: Vec<Finding>,
    pub facts: Facts,
}

impl Report {
    pub fn new(mut findings: Vec<Finding>, facts: Facts) -> Self {
        findings.sort_by_key(|finding| std::cmp::Reverse(finding.severity));
        Self { findings, facts }
    }

    pub fn is_blocked(&self) -> bool {
        self.findings
            .first()
            .is_some_and(|finding| finding.severity == Severity::Blocker)
    }

    /// Findings at or above `severity`, worst first.
    pub fn at_least(&self, severity: Severity) -> impl Iterator<Item = &Finding> {
        self.findings
            .iter()
            .take_while(move |finding| finding.severity >= severity)
    }
}
