//! Session headers, onboarding guidance, and transcript cards.

use super::*;
use crate::line_truncation::line_width;
use crate::line_truncation::truncate_line_with_ellipsis_if_overflow;
use crate::style::accent_color;
use crate::width::display_width;

/// Render `lines` inside a border whose inner width is at least `inner_width`.
///
/// This is useful when callers have already clamped their content to a
/// specific width and want the border math centralized here instead of
/// duplicating padding logic in the TUI widgets themselves.
pub(crate) fn with_border_with_inner_width(
    lines: Vec<Line<'static>>,
    inner_width: usize,
) -> Vec<Line<'static>> {
    let max_line_width = lines.iter().map(line_width).max().unwrap_or(0);
    let content_width = inner_width.max(max_line_width);

    let mut out = Vec::with_capacity(lines.len() + 2);
    let border_inner_width = content_width + 2;
    out.push(vec![format!("╭{}╮", "─".repeat(border_inner_width)).dim()].into());

    for line in lines.into_iter() {
        let used_width = line_width(&line);
        let span_count = line.spans.len();
        let mut spans: Vec<Span<'static>> = Vec::with_capacity(span_count + 4);
        spans.push(Span::from("│ ").dim());
        spans.extend(line);
        if used_width < content_width {
            spans.push(Span::from(" ".repeat(content_width - used_width)).dim());
        }
        spans.push(Span::from(" │").dim());
        out.push(Line::from(spans));
    }

    out.push(vec![format!("╰{}╯", "─".repeat(border_inner_width)).dim()].into());

    out
}

/// Brand title shared by the session header and the status card; each owns its own indentation.
pub(crate) fn codex_title(version: &str) -> Vec<Span<'static>> {
    vec![
        ">_ ".fg(accent_color()),
        "Fikra Code".bold(),
        format!(" (v{version})").dim(),
    ]
}

#[derive(Debug)]
struct TooltipHistoryCell {
    tip: String,
    cwd: PathBuf,
}

impl TooltipHistoryCell {
    fn new(tip: String, cwd: &Path) -> Self {
        Self {
            tip,
            cwd: cwd.to_path_buf(),
        }
    }
}

impl HistoryCell for TooltipHistoryCell {
    fn display_lines(&self, width: u16) -> Vec<Line<'static>> {
        visible_lines(self.display_hyperlink_lines(width))
    }

    fn display_hyperlink_lines(&self, width: u16) -> Vec<HyperlinkLine> {
        let indent = "  ";
        let indent_width = display_width(indent);
        let wrap_width = usize::from(width.max(1))
            .saturating_sub(indent_width)
            .max(1);
        let lines = crate::tooltips::render_tooltip_lines(&self.tip, wrap_width, &self.cwd);

        prefix_hyperlink_lines(lines, indent.into(), indent.into())
    }

    fn transcript_hyperlink_lines(&self, width: u16) -> Vec<HyperlinkLine> {
        self.display_hyperlink_lines(width)
    }

    fn raw_lines(&self) -> Vec<Line<'static>> {
        vec![Line::from(format!("Tip: {}", self.tip))]
    }
}

/// Startup metadata, including prior-session summaries and available usage resets.
#[derive(Debug)]
pub(crate) struct SessionNoticeCell(pub(crate) PlainHistoryCell);

impl HistoryCell for SessionNoticeCell {
    fn display_lines(&self, width: u16) -> Vec<Line<'static>> {
        self.0.display_lines(width)
    }

    fn raw_lines(&self) -> Vec<Line<'static>> {
        self.0.raw_lines()
    }
}

/// Fork lineage that stays with the session header when older history is prepended.
#[derive(Debug)]
pub(crate) struct ForkedThreadHistoryCell(pub(crate) PlainHistoryCell);

impl HistoryCell for ForkedThreadHistoryCell {
    fn display_lines(&self, width: u16) -> Vec<Line<'static>> {
        self.0.display_lines(width)
    }

    fn raw_lines(&self) -> Vec<Line<'static>> {
        self.0.raw_lines()
    }
}

#[derive(Debug)]
pub struct SessionInfoCell(CompositeHistoryCell);

/// Fullscreen transcript presentation omits tips; scrollback retains the original cells.
pub(crate) fn fullscreen_session_lines(
    cell: &dyn HistoryCell,
    width: u16,
    detailed: bool,
    mode: HistoryRenderMode,
) -> Vec<HyperlinkLine> {
    if let Some(info) = cell.as_any().downcast_ref::<SessionInfoCell>() {
        let mut lines = Vec::new();
        for part in &info.0.parts {
            if part.as_any().is::<TooltipHistoryCell>() {
                continue;
            }
            let part_lines = fullscreen_session_lines(part.as_ref(), width, detailed, mode);
            if !part_lines.is_empty() {
                if !lines.is_empty() {
                    lines.push(HyperlinkLine::from(""));
                }
                lines.extend(part_lines);
            }
        }
        lines
    } else if detailed || mode == HistoryRenderMode::Rich {
        cell.retained_hyperlink_lines(width, detailed)
    } else {
        cell.display_hyperlink_lines_for_mode(width, mode)
    }
}

impl HistoryCell for SessionInfoCell {
    fn compact_hyperlink_lines(&self, width: u16) -> Vec<HyperlinkLine> {
        self.0.compact_hyperlink_lines(width)
    }

    fn display_lines(&self, width: u16) -> Vec<Line<'static>> {
        self.0.display_lines(width)
    }

    fn display_hyperlink_lines(&self, width: u16) -> Vec<HyperlinkLine> {
        self.0.display_hyperlink_lines(width)
    }

    fn desired_height(&self, width: u16) -> u16 {
        self.0.desired_height(width)
    }

    fn transcript_lines(&self, width: u16) -> Vec<Line<'static>> {
        self.0.transcript_lines(width)
    }

    fn transcript_hyperlink_lines(&self, width: u16) -> Vec<HyperlinkLine> {
        self.0.transcript_hyperlink_lines(width)
    }

    fn raw_lines(&self) -> Vec<Line<'static>> {
        self.0.raw_lines()
    }
}

/// Session-level cells that stay ahead of every loaded transcript page.
pub(crate) fn is_session_history_prefix_cell(cell: &dyn HistoryCell) -> bool {
    cell.as_any().is::<SessionInfoCell>()
        || cell.as_any().is::<SessionHeaderHistoryCell>()
        || cell.as_any().is::<ForkedThreadHistoryCell>()
}

#[expect(
    clippy::too_many_arguments,
    reason = "keep local preferences separate while the legacy Config parameter is still required"
)]
/// Fikra: first-run guidance. A brand new user sees a blank prompt with no
/// idea what to type. This inspects the directory and suggests three concrete
/// tasks, plus offers `fikra migrate` when another agent's rules are present.
fn fikra_first_run_lines(cwd: &std::path::Path) -> Option<Vec<Line<'static>>> {
    let has_project = cwd.join("Cargo.toml").exists()
        || cwd.join("package.json").exists()
        || cwd.join("pyproject.toml").exists()
        || cwd.join("go.mod").exists()
        || cwd.join("requirements.txt").exists()
        || cwd.join("Makefile").exists();
    let has_tests = cwd.join("tests").is_dir()
        || cwd.join("test").is_dir()
        || cwd.join("__tests__").is_dir();

    // Rules from another agent are the single most useful thing to offer,
    // because switching tools otherwise loses weeks of tuning.
    let foreign_rules: Vec<&str> = [
        ".cursorrules",
        ".cursor",
        "CLAUDE.md",
        "GEMINI.md",
        ".clinerules",
        ".roorules",
    ]
    .into_iter()
    .filter(|p| cwd.join(p).exists())
    .collect();

    if !has_project && foreign_rules.is_empty() {
        return None;
    }

    let accent = accent_color();
    let mut lines: Vec<Line<'static>> = vec![
        Line::default(),
        Line::from(vec!["  First time here? Three ways to start:".dim()]),
        Line::default(),
    ];

    let mut suggestions: Vec<(&str, &str)> = Vec::new();
    if has_project {
        suggestions.push((
            "fikra \"explain how this project is organised\"",
            "map the code before touching it",
        ));
    }
    if has_tests {
        suggestions.push((
            "fikra \"run the tests and fix whatever fails\"",
            "real work, end to end",
        ));
    }
    suggestions.push((
        "fikra review --staged",
        "check your changes before you commit",
    ));

    for (cmd, what) in suggestions.iter().take(3) {
        lines.push(Line::from(vec![
            "   ".into(),
            format!("{cmd}").fg(accent).bold(),
        ]));
        lines.push(Line::from(vec![
            "      ".into(),
            format!("{what}").dim(),
        ]));
    }

    if !foreign_rules.is_empty() {
        lines.push(Line::default());
        lines.push(Line::from(vec![
            "  Found rules from another agent (".dim(),
            foreign_rules.join(", ").fg(accent),
            ").".dim(),
        ]));
        lines.push(Line::from(vec![
            "  Bring them across with ".dim(),
            "fikra migrate".fg(accent).bold(),
            " — it writes one AGENTS.md and never overwrites.".dim(),
        ]));
    }
    Some(lines)
}

pub(crate) fn new_session_info(
    config: &Config,
    local_settings: &crate::local_settings::LocalSettings,
    requested_model: &str,
    model_display_name: &str,
    session: &ThreadSessionState,
    is_first_event: bool,
    tooltip_override: Option<String>,
    auth_plan: Option<PlanType>,
) -> SessionInfoCell {
    // Header rendered as history (so it appears at the very top).
    let header = SessionHeaderHistoryCell::new(
        model_display_name.to_string(),
        session.reasoning_effort.clone(),
        session.cwd.to_path_buf(),
        CODEX_CLI_VERSION,
    )
    .with_yolo_mode(has_yolo_permissions(
        session.approval_policy,
        &session.permission_profile,
    ));
    let mut parts: Vec<Box<dyn HistoryCell>> = vec![Box::new(header)];

    // Fikra: the quick-actions grid shows at the start of every session, not
    // only the very first run.
    if local_settings.tui.show_tooltips {
        // Help lines below the header (new copy and list)
        let actions: [(&str, &str); 8] = [
            ("/pr", "open a pull request"),
            ("/issue 42", "fix a GitHub issue"),
            ("/review", "review my changes"),
            ("/connect", "GitHub, Kaggle, Colab"),
            ("/kaggle", "data + starter notebook"),
            ("/colab", "Open in Colab link"),
            ("/model", "switch model"),
            ("/balance", "usage and free allowance"),
        ];
        let accent = accent_color();
        let mut help_lines: Vec<Line<'static>> = vec![
            Line::from(vec![
                "  Describe a task, or start with one of these:".dim(),
            ]),
            Line::default(),
        ];
        for pair in actions.chunks(2) {
            let mut spans: Vec<Span<'static>> = vec!["  ".into()];
            for (k, (cmd, what)) in pair.iter().enumerate() {
                spans.push(format!("{cmd:<10}").fg(accent).bold());
                spans.push(format!(" {what:<24}").dim());
                if k == 0 {
                    spans.push("  ".into());
                }
            }
            help_lines.push(Line::from(spans));
        }
        parts.push(Box::new(PlainHistoryCell { lines: help_lines }));
    }
    if !is_first_event {
        // The quick-actions grid replaces the single rotating tip line; keep
        // the tip only when someone turned tips off but passed an override.
        if !local_settings.tui.show_tooltips
            && let Some(tip) = tooltip_override.map(|tip| TooltipHistoryCell::new(tip, &config.cwd))
        {
            parts.push(Box::new(tip));
        }
        let _ = auth_plan;
        if requested_model != session.model.as_str() {
            let lines = vec![
                "model changed:".magenta().bold().into(),
                format!("requested: {requested_model}").into(),
                format!("used: {}", session.model).into(),
            ];
            parts.push(Box::new(PlainHistoryCell { lines }));
        }
    }

    // Fikra: first-run guidance, only on a brand new session.
    if is_first_event
        && let Some(lines) = fikra_first_run_lines(session.cwd.to_path_buf().as_path())
    {
        parts.push(Box::new(PlainHistoryCell { lines }));
    }

    SessionInfoCell(CompositeHistoryCell { parts })
}

pub(crate) fn is_yolo_mode(config: &Config) -> bool {
    has_yolo_permissions(
        AskForApproval::from(config.permissions.approval_policy.value()),
        &config.permissions.effective_permission_profile(),
    )
}

pub(crate) fn has_yolo_permissions(
    approval_policy: AskForApproval,
    permission_profile: &PermissionProfile,
) -> bool {
    approval_policy == AskForApproval::Never
        && matches!(
            permission_profile,
            PermissionProfile::Disabled
                | PermissionProfile::Managed {
                    file_system: ManagedFileSystemPermissions::Unrestricted,
                    network: NetworkSandboxPolicy::Enabled,
                }
        )
}
/// The fresh terminal header marks the start of visible scrollback after Ctrl+L.
/// It has no transcript representation because the original session header is still retained.
#[derive(Debug)]
pub(crate) struct ClearScreenHeader(pub(crate) SessionHeaderHistoryCell);

impl HistoryCell for ClearScreenHeader {
    fn display_lines(&self, width: u16) -> Vec<Line<'static>> {
        self.0.display_lines(width)
    }

    fn live_raw_lines(&self) -> Vec<Line<'static>> {
        self.0.raw_lines()
    }

    fn raw_lines(&self) -> Vec<Line<'static>> {
        Vec::new()
    }

    fn transcript_lines(&self, _width: u16) -> Vec<Line<'static>> {
        Vec::new()
    }
}

/// Session banner with a model label already resolved for presentation by its caller.
#[derive(Debug)]
pub(crate) struct SessionHeaderHistoryCell {
    version: &'static str,
    model: String,
    reasoning_effort: Option<ReasoningEffortConfig>,
    directory: PathBuf,
    yolo_mode: bool,
    connections: (bool, bool, bool),
}

impl SessionHeaderHistoryCell {
    pub(crate) fn new(
        model: String,
        reasoning_effort: Option<ReasoningEffortConfig>,
        directory: PathBuf,
        version: &'static str,
    ) -> Self {
        let connections = crate::fikra_commands::connection_flags(&directory);
        Self {
            version,
            model,
            reasoning_effort,
            directory,
            yolo_mode: false,
            connections,
        }
    }

    pub(crate) fn with_yolo_mode(mut self, yolo_mode: bool) -> Self {
        self.yolo_mode = yolo_mode;
        self
    }

    fn format_directory(&self, max_width: Option<usize>) -> String {
        Self::format_directory_inner(&self.directory, max_width)
    }

    pub(crate) fn format_directory_inner(directory: &Path, max_width: Option<usize>) -> String {
        let formatted = if let Some(rel) = relativize_to_home(directory) {
            if rel.as_os_str().is_empty() {
                "~".to_string()
            } else {
                format!("~{}{}", std::path::MAIN_SEPARATOR, rel.display())
            }
        } else {
            directory.display().to_string()
        };

        if let Some(max_width) = max_width {
            if max_width == 0 {
                return String::new();
            }
            if display_width(formatted.as_str()) > max_width {
                return crate::text_formatting::center_truncate_path(&formatted, max_width);
            }
        }

        formatted
    }

    fn reasoning_label(&self) -> Option<&str> {
        self.reasoning_effort
            .as_ref()
            .map(ReasoningEffortConfig::as_str)
    }
}

impl HistoryCell for SessionHeaderHistoryCell {
    fn display_lines(&self, width: u16) -> Vec<Line<'static>> {
        let width = usize::from(width);
        // Narrow terminals: the compact two-line header.
        if width < 44 {
            let mut title = vec!["  ".into()];
            title.extend(codex_title(self.version));
            return vec![
                Line::default(),
                Line::from(title),
                Line::from(vec!["     ".into(), self.format_directory(Some(width.saturating_sub(5))).dim()]),
            ]
            .into_iter()
            .map(|line| truncate_line_with_ellipsis_if_overflow(line, width))
            .collect();
        }
        let inner = width.saturating_sub(6).min(66);
        let accent = accent_color();
        let left: Vec<Span<'static>> = vec![
            "\u{25B2} ".fg(accent).bold(),
            "Fikra Code".fg(accent).bold(),
            format!("  v{}", self.version).dim(),
        ];
        let right = "Built in Nairobi";
        let left_w: usize = left.iter().map(|s| display_width(s.content.as_ref())).sum();
        let mut title = left;
        if left_w + display_width(right) + 2 <= inner {
            title.push(" ".repeat(inner - left_w - display_width(right)).into());
            title.push(right.dim());
        }
        // Any "-free" id is the free tier. Hardcoding one slug meant the
        // session panel labelled the new free model "paid", which reads as a
        // billing warning on a plan the user is not paying for.
        let free = self.model.ends_with("-free")
            || matches!(self.model.as_str(), "qwen3.8-27b-free" | "deepseek-v4.1-flash-free");
        let mut model_line: Vec<Span<'static>> = vec!["model    ".dim(), self.model.clone().bold()];
        if let Some(effort) = self.reasoning_label() {
            model_line.push(format!(" {effort}").dim());
        }
        model_line.push("  ".into());
        model_line.push(if free { " free ".black().on_green() } else { " paid ".dim().reversed() });
        // The free tier no longer trains on prompts; say so once on the model
        // line so a developer testing on a work repo does not have to guess.
        if free {
            model_line.push("  no training on your prompts ".dim());
        }
        let (gh, kaggle, colab) = self.connections;
        let mark = |ok: bool, name: &'static str| -> Vec<Span<'static>> {
            if ok {
                vec![name.into(), " \u{2713}".green()]
            } else {
                vec![name.dim(), " \u{2013}".dim()]
            }
        };
        let mut connect: Vec<Span<'static>> = vec!["connect  ".dim()];
        connect.extend(mark(gh, "GitHub"));
        connect.push("  \u{00B7}  ".dim());
        connect.extend(mark(kaggle, "Kaggle"));
        connect.push("  \u{00B7}  ".dim());
        connect.extend(mark(colab, "Colab"));
        connect.push("   /connect".dim());
        let mut body = vec![
            Line::from(title),
            Line::default(),
            Line::from(model_line),
            Line::from(vec![
                "folder   ".dim(),
                self.format_directory(Some(inner.saturating_sub(9))).into(),
            ]),
            Line::from(connect),
        ];
        if self.yolo_mode {
            body.push(Line::from(vec!["access   ".dim(), "YOLO mode".magenta().bold()]));
        }
        let body = body
            .into_iter()
            .map(|line| truncate_line_with_ellipsis_if_overflow(line, inner))
            .collect();
        let mut lines = vec![Line::default()];
        lines.extend(
            with_border_with_inner_width(body, inner)
                .into_iter()
                .map(|l| Line::from([vec![Span::from(" ")], l.spans].concat())),
        );
        lines
            .into_iter()
            .map(|line| truncate_line_with_ellipsis_if_overflow(line, width))
            .collect()
    }

    fn raw_lines(&self) -> Vec<Line<'static>> {
        let mut lines = vec![
            Line::from(format!("Fikra Code (v{})", self.version)),
            Line::from(format!(
                "model: {}{}",
                self.model,
                self.reasoning_label()
                    .map(|reasoning| format!(" {reasoning}"))
                    .unwrap_or_default()
            )),
            Line::from(format!(
                "directory: {}",
                self.format_directory(/*max_width*/ None)
            )),
        ];
        if self.yolo_mode {
            lines.push(Line::from("permissions: YOLO mode"));
        }
        lines
    }
}

#[cfg(test)]
#[path = "session_transcript_tests.rs"]
mod transcript_tests;
