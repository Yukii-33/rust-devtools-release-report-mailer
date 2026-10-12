use std::fmt::Write;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
pub struct BuildEvent {
    pub project: String,
    pub build_id: String,
    pub revision: String,
    pub status: BuildStatus,
    pub duration_ms: u64,
    pub release: ReleaseOperation,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BuildStatus {
    Succeeded,
    Failed,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReleaseOperation {
    pub environment: String,
    pub promoted: bool,
    pub version: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Diagnostic {
    pub level: DiagnosticLevel,
    pub tool: String,
    pub message: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticLevel {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportDecision {
    Send,
    Skip(&'static str),
}

#[derive(Debug, Clone, Serialize)]
pub struct DeliveryReceipt {
    pub message_id: String,
    pub build_id: String,
}

pub fn report_decision(event: &BuildEvent) -> ReportDecision {
    if event.status != BuildStatus::Succeeded {
        return ReportDecision::Skip("build did not succeed");
    }
    if !event.release.promoted {
        return ReportDecision::Skip("release was not promoted");
    }
    ReportDecision::Send
}

pub fn render_summary(event: &BuildEvent) -> String {
    let mut summary = format!(
        "{} release {}\nBuild: {}\nRevision: {}\nEnvironment: {}\nDuration: {} ms\n",
        event.project,
        event.release.version,
        event.build_id,
        event.revision,
        event.release.environment,
        event.duration_ms
    );
    summary.push_str("Diagnostics:\n");
    for diagnostic in &event.diagnostics {
        let _ = writeln!(
            summary,
            "- {:?} [{}] {}",
            diagnostic.level, diagnostic.tool, diagnostic.message
        );
    }
    summary
}

pub fn generate_pdf(summary: &str) -> Vec<u8> {
    let escaped = summary
        .replace('\\', "\\\\")
        .replace('(', "\\(")
        .replace(')', "\\)");
    let lines = escaped.lines().take(42).collect::<Vec<_>>();
    let mut stream = String::from("BT /F1 10 Tf 50 760 Td 13 TL ");
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            stream.push_str("T* ");
        }
        let _ = write!(stream, "({line}) Tj ");
    }
    stream.push_str("ET");

    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>".to_string(),
        format!("<< /Length {} >>\nstream\n{}\nendstream", stream.len(), stream),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>".to_string(),
    ];

    let mut pdf = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        let _ = write!(pdf, "{} 0 obj\n{}\nendobj\n", index + 1, object);
    }
    let xref = pdf.len();
    let _ = write!(pdf, "xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for offset in offsets {
        let _ = writeln!(pdf, "{offset:010} 00000 n ");
    }
    let _ = write!(
        pdf,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
        objects.len() + 1,
        xref
    );
    pdf.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(status: BuildStatus, promoted: bool) -> BuildEvent {
        BuildEvent {
            project: "forge".into(),
            build_id: "build-142".into(),
            revision: "9ac41de".into(),
            status,
            duration_ms: 8_420,
            release: ReleaseOperation {
                environment: "production".into(),
                promoted,
                version: "v1.8.0".into(),
            },
            diagnostics: vec![],
        }
    }

    #[test]
    fn sends_only_after_a_successful_promotion() {
        assert_eq!(
            report_decision(&event(BuildStatus::Succeeded, true)),
            ReportDecision::Send
        );
        assert!(matches!(
            report_decision(&event(BuildStatus::Failed, true)),
            ReportDecision::Skip(_)
        ));
        assert!(matches!(
            report_decision(&event(BuildStatus::Succeeded, false)),
            ReportDecision::Skip(_)
        ));
    }

    #[test]
    fn generated_report_is_a_pdf_with_build_context() {
        let bytes = generate_pdf(&render_summary(&event(BuildStatus::Succeeded, true)));
        assert!(bytes.starts_with(b"%PDF-1.4"));
        assert!(String::from_utf8_lossy(&bytes).contains("build-142"));
    }
}
