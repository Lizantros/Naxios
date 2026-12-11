use iced::widget::{button, column, container, horizontal_space, row, stack, text, vertical_space};
use iced::{Alignment, Element, Font, Length};
use naxios_core::{IssueStatus, Strings};
use naxios_design::{self as ds, icons};
use naxios_git::FileChangeKind;

use crate::views::board::priority_color;
use crate::views::ring::view_sprint_ring;
use crate::{bold_font, Message, NaxiosApp, ProjectTab, SidebarRoute};

/// Balanced, high-contrast Spatial Liquid Glass Overview (8px grid):
/// - Left (5/12): Hero frosted circular Sprint Progress Medallion + centered calm summary
/// - Right (7/12): Perfectly aligned 2×2 Frosted Glass Bento Grid (identical 200px height)
pub fn view_overview<'a>(app: &'a NaxiosApp, s: &Strings) -> Element<'a, Message> {
    let c = app.colors();
    let sprint = app.active_sprint();
    let sprint_name = sprint.map(|sp| sp.name.as_str()).unwrap_or("Sprint 03");
    let sprint_dates = sprint.map(|sp| sp.date_range.as_str()).unwrap_or("7–18 Dec");

    let total_issues = app.issues.len();
    let done_issues = app
        .issues
        .iter()
        .filter(|i| i.status == IssueStatus::Done)
        .count();
    let pct = if total_issues == 0 {
        0
    } else {
        (done_issues * 100) / total_issues
    };
    let remaining_hours: u32 = app
        .issues
        .iter()
        .filter(|i| i.status != IssueStatus::Done)
        .map(|i| i.estimate_hours)
        .sum();
    let in_progress: Vec<_> = app
        .issues
        .iter()
        .filter(|i| i.status == IssueStatus::InProgress)
        .collect();

    // ---- Left Column: Animated 60fps Canvas Sprint Progress Ring ----
    let target_ratio = if total_issues == 0 {
        0.0
    } else {
        done_issues as f32 / total_issues as f32
    };
    let eased = 1.0 - (1.0 - app.anim_t).powi(3);
    let animated_ratio = target_ratio * eased;
    let animated_pct = (pct as f32 * eased).round() as usize;

    let ring_overlay = container(
        column![
            text(format!("{animated_pct}%"))
                .size(50)
                .font(bold_font())
                .color(c.text_primary),
            text(s.sprint_health)
                .size(13)
                .font(bold_font())
                .color(c.text_secondary),
            text(format!("{done_issues} / {total_issues} {}", s.issues_done_suffix))
                .size(12)
                .color(c.text_muted),
        ]
        .spacing(4)
        .align_x(Alignment::Center),
    )
    .width(248)
    .height(248)
    .align_x(Alignment::Center)
    .align_y(Alignment::Center);

    let animated_medallion = stack![view_sprint_ring(animated_ratio, app.dark_glass), ring_overlay];

    let left_hero = column![
        container(animated_medallion)
            .width(Length::Fill)
            .align_x(Alignment::Center),
        vertical_space().height(24),
        column![
            text(format!("{sprint_name} · {sprint_dates}"))
                .size(12)
                .font(Font::MONOSPACE)
                .color(c.text_muted),
            text(s.calm_summary_ok)
                .size(20)
                .font(bold_font())
                .color(c.text_primary),
            text(s.calm_summary_hint)
                .size(13)
                .color(c.text_secondary),
        ]
        .spacing(8)
        .padding([0, 8]),
    ]
    .width(Length::FillPortion(5));

    // ---- Right Column: Perfectly Aligned 2×2 Frosted Glass Bento Grid ----

    // Card 1: Sprint Progress
    let segment_count = total_issues.max(1);
    let mut progress_segments = row![].spacing(4).width(Length::Fill);
    for idx in 0..segment_count {
        progress_segments = progress_segments.push(
            container(horizontal_space())
                .height(6)
                .width(Length::FillPortion(1))
                .style(if idx < done_issues {
                    ds::segment_done_style
                } else {
                    ds::segment_todo_style
                }),
        );
    }

    let card_sprint = container(
        column![
            row![
                text(s.sprint_health)
                    .size(13)
                    .font(bold_font())
                    .color(c.text_secondary),
                horizontal_space(),
                text(sprint_dates).size(11).color(c.text_muted),
            ]
            .align_y(Alignment::Center),
            row![
                text(format!("{remaining_hours} h"))
                    .size(32)
                    .font(bold_font())
                    .color(c.text_primary),
                text(s.remaining).size(13).color(c.text_muted),
            ]
            .spacing(8)
            .align_y(Alignment::End),
            progress_segments,
            vertical_space(),
            button(
                row![
                    text(s.open_board)
                        .size(12)
                        .font(bold_font())
                        .color(c.text_primary),
                    icons::icon(icons::ARROW_RIGHT, 13.0, c.text_primary),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
            )
            .padding([4, 0])
            .style(ds::plain_button)
            .on_press(Message::SelectProjectTab(ProjectTab::Board)),
        ]
        .spacing(10),
    )
    .padding(22)
    .width(Length::FillPortion(1))
    .height(204)
    .style(ds::card_style);

    // Card 2: Active Issues
    let mut active_list = column![].spacing(4);
    for issue in in_progress.iter().take(2) {
        active_list = active_list.push(
            button(
                row![
                    text(&issue.id)
                        .size(11)
                        .font(Font::MONOSPACE)
                        .color(c.text_muted),
                    text(&issue.title).size(13).color(c.text_primary),
                    horizontal_space(),
                    icons::icon(icons::CHEVRON_RIGHT, 13.0, c.text_muted),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([6, 8])
            .style(ds::row_button(false))
            .on_press(Message::OpenIssue(issue.id.clone())),
        );
    }

    let card_issues = container(
        column![
            row![
                text(s.active_issues)
                    .size(13)
                    .font(bold_font())
                    .color(c.text_secondary),
                horizontal_space(),
                text(format!("{}", in_progress.len()))
                    .size(13)
                    .font(Font::MONOSPACE)
                    .color(c.text_muted),
            ]
            .align_y(Alignment::Center),
            active_list,
            vertical_space(),
            button(
                row![
                    text(s.all_issues)
                        .size(12)
                        .font(bold_font())
                        .color(c.text_primary),
                    icons::icon(icons::ARROW_RIGHT, 13.0, c.text_primary),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
            )
            .padding([4, 0])
            .style(ds::plain_button)
            .on_press(Message::SelectProjectTab(ProjectTab::Issues)),
        ]
        .spacing(10),
    )
    .padding(22)
    .width(Length::FillPortion(1))
    .height(204)
    .style(ds::card_style);

    // Card 3: Working Tree (Git)
    let mut git_preview = column![].spacing(4);
    for f in app.repo_status.files.iter().take(2) {
        let code_color = match f.kind {
            FileChangeKind::Added | FileChangeKind::Untracked => c.success,
            FileChangeKind::Deleted => c.danger,
            _ => c.warning,
        };
        git_preview = git_preview.push(
            row![
                text(f.kind.short_code())
                    .size(11)
                    .font(Font::MONOSPACE)
                    .color(code_color),
                text(&f.file_name)
                    .size(12)
                    .font(Font::MONOSPACE)
                    .color(c.text_primary),
            ]
            .spacing(8),
        );
    }

    let card_git = container(
        column![
            row![
                text(s.working_tree)
                    .size(13)
                    .font(bold_font())
                    .color(c.text_secondary),
                horizontal_space(),
                icons::icon(icons::GIT_BRANCH, 12.0, c.text_muted),
                text(&app.repo_status.branch)
                    .size(11)
                    .font(Font::MONOSPACE)
                    .color(c.text_muted),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
            text(format!("{}", app.repo_status.files.len()))
                .size(28)
                .font(bold_font())
                .color(c.text_primary),
            git_preview,
            vertical_space(),
            button(
                row![
                    text(s.open_git)
                        .size(12)
                        .font(bold_font())
                        .color(c.text_primary),
                    icons::icon(icons::ARROW_RIGHT, 13.0, c.text_primary),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
            )
            .padding([4, 0])
            .style(ds::plain_button)
            .on_press(Message::SelectProjectTab(ProjectTab::Git)),
        ]
        .spacing(8),
    )
    .padding(22)
    .width(Length::FillPortion(1))
    .height(204)
    .style(ds::card_style);

    // Card 4: Local MCP Status
    let pending_count = app
        .approvals
        .iter()
        .filter(|a| a.status == naxios_core::ApprovalStatus::Pending)
        .count();

    let card_mcp = container(
        column![
            row![
                text(s.local_mcp)
                    .size(13)
                    .font(bold_font())
                    .color(c.text_secondary),
                horizontal_space(),
                icons::icon(icons::DOT, 8.0, c.success),
                text(s.server_online)
                    .size(12)
                    .font(bold_font())
                    .color(c.success),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            text(format!("{} {}", app.mcp_clients.len(), s.connected_clients))
                .size(18)
                .font(bold_font())
                .color(c.text_primary),
            text(format!("{pending_count} {}", s.approval_pending))
                .size(12)
                .color(if pending_count > 0 {
                    c.warning
                } else {
                    c.text_muted
                }),
            vertical_space(),
            button(text(s.open_mcp).size(12).font(bold_font()))
                .padding([8, 18])
                .style(ds::primary_button)
                .on_press(Message::SelectRoute(SidebarRoute::McpAgents)),
        ]
        .spacing(8),
    )
    .padding(22)
    .width(Length::FillPortion(1))
    .height(204)
    .style(ds::card_style);

    let bento_grid = column![
        row![card_sprint, card_issues].spacing(20),
        row![card_git, card_mcp].spacing(20),
    ]
    .spacing(20)
    .width(Length::FillPortion(7));

    // ---- Bottom Row: Full-height Sprint Backlog / Focus List (60%) + Recent Activity (40%) ----
    let mut sprint_issues_col = column![].spacing(4);
    if app.issues.is_empty() {
        sprint_issues_col = sprint_issues_col.push(
            container(
                row![
                    icons::icon(icons::CIRCLE_DASHED, 14.0, c.text_muted),
                    text("No issues yet in this project — create your first issue to get started.")
                        .size(13)
                        .color(c.text_muted),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding([14, 6]),
        );
    } else {
        for issue in app.issues.iter().take(6) {
            let p_color = priority_color(issue.priority, c);
            sprint_issues_col = sprint_issues_col.push(
                button(
                    row![
                        status_icon(issue.status, c),
                        text(&issue.id)
                            .size(11)
                            .font(Font::MONOSPACE)
                            .color(c.text_muted),
                        text(&issue.title)
                            .size(13)
                            .color(c.text_primary)
                            .width(Length::Fill),
                        text(issue.priority.label()).size(11).color(p_color),
                        text(format!("{} h", issue.estimate_hours))
                            .size(11)
                            .font(Font::MONOSPACE)
                            .color(c.text_muted),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([9, 10])
                .style(ds::row_button(false))
                .on_press(Message::OpenIssue(issue.id.clone())),
            );
        }
    }

    let sprint_list_card = container(
        column![
            row![
                text(format!("{sprint_name} · {}", s.all_issues))
                    .size(14)
                    .font(bold_font())
                    .color(c.text_primary),
                horizontal_space(),
                button(
                    row![
                        icons::icon(icons::PLUS, 13.0, c.accent_text),
                        text(s.new_issue).size(12).font(bold_font()),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                )
                .padding([7, 14])
                .style(ds::primary_button)
                .on_press(Message::OpenNewIssue(IssueStatus::Todo)),
            ]
            .align_y(Alignment::Center),
            sprint_issues_col,
        ]
        .spacing(12),
    )
    .padding(22)
    .width(Length::FillPortion(7))
    .style(ds::card_style);

    let mut activity_col = column![].spacing(8);
    if app.activity.is_empty() {
        activity_col = activity_col.push(
            text("No activity recorded yet.")
                .size(13)
                .color(c.text_muted),
        );
    } else {
        for ev in app.activity.iter().take(6) {
            activity_col = activity_col.push(
                row![
                    icons::icon(icons::DOT, 8.0, c.info_purple),
                    column![
                        text(&ev.summary).size(12).color(c.text_primary),
                        text(format!("{} · {}", ev.source, ev.time_label))
                            .size(11)
                            .color(c.text_muted),
                    ]
                    .spacing(2),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            );
        }
    }

    let activity_card = container(
        column![
            row![
                text("Recent activity")
                    .size(14)
                    .font(bold_font())
                    .color(c.text_primary),
                horizontal_space(),
                button(
                    row![
                        icons::icon(icons::BOOK_OPEN, 13.0, c.text_secondary),
                        text(s.nav_guide).size(12).color(c.text_secondary),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                )
                .padding([5, 10])
                .style(ds::secondary_button)
                .on_press(Message::SelectRoute(SidebarRoute::Guide)),
            ]
            .align_y(Alignment::Center),
            activity_col,
        ]
        .spacing(14),
    )
    .padding(22)
    .width(Length::FillPortion(5))
    .style(ds::card_style);

    column![
        row![left_hero, bento_grid]
            .spacing(32)
            .align_y(Alignment::Center),
        row![sprint_list_card, activity_card]
            .spacing(20)
            .align_y(Alignment::Start),
    ]
    .spacing(24)
    .padding([8, 0])
    .into()
}

/// Renders a real crisp Lucide SVG icon for every issue status (never relies on system font glyphs).
pub fn status_icon<'a>(status: IssueStatus, c: ds::Colors) -> Element<'a, Message> {
    let (svg, color) = match status {
        IssueStatus::Backlog => (icons::CIRCLE_DASHED, c.text_muted),
        IssueStatus::Todo => (icons::CIRCLE, c.text_secondary),
        IssueStatus::InProgress => (icons::CIRCLE_DOT, c.info_purple),
        IssueStatus::InReview => (icons::EYE, c.info_blue),
        IssueStatus::Done => (icons::CHECK_CIRCLE, c.success),
    };
    icons::icon(svg, 14.0, color).into()
}
