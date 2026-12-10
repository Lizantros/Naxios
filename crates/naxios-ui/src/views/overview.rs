use iced::widget::{button, column, container, horizontal_space, row, text};
use iced::{Alignment, Element, Font, Length};
use naxios_core::{ActivityKind, IssueStatus};
use naxios_design::{self as ds, palette};
use naxios_git::FileChangeKind;

use crate::{bold_font, Message, NaxiosApp, ProjectTab};

pub fn view_overview(app: &NaxiosApp) -> Element<'_, Message> {
    let sprint = app.active_sprint();
    let sprint_name = sprint.map(|s| s.name.as_str()).unwrap_or("Sprint 03");
    let sprint_dates = sprint.map(|s| s.date_range.as_str()).unwrap_or("7–18 Dec");
    let sprint_goal = sprint
        .map(|s| s.goal.as_str())
        .unwrap_or("Compare prices across retailers");

    let total_issues = app.issues.len();
    let done_issues = app
        .issues
        .iter()
        .filter(|i| i.status == IssueStatus::Done)
        .count();
    let remaining_hours: u32 = app
        .issues
        .iter()
        .filter(|i| i.status != IssueStatus::Done)
        .map(|i| i.estimate_hours)
        .sum();

    // Segmented progress bar matching Figma 01 · Overview
    let segment_count = total_issues.max(1);
    let mut progress_segments = row![].spacing(4).width(Length::Fill);
    for idx in 0..segment_count {
        let is_done = idx < done_issues;
        progress_segments = progress_segments.push(
            container(horizontal_space())
                .height(4)
                .width(Length::FillPortion(1))
                .style(if is_done {
                    ds::segment_done_style
                } else {
                    ds::segment_todo_style
                }),
        );
    }

    let sprint_header = column![
        row![
            column![
                text(sprint_name)
                    .size(22)
                    .font(bold_font())
                    .color(palette::TEXT_PRIMARY),
                text(sprint_dates).size(12).color(palette::TEXT_MUTED),
            ]
            .spacing(2),
            horizontal_space(),
            button(
                text("Open board  →")
                    .size(13)
                    .font(bold_font())
                    .color(palette::LIME)
            )
            .padding([4, 0])
            .style(ds::link_lime_button)
            .on_press(Message::SelectProjectTab(ProjectTab::Board)),
        ]
        .align_y(Alignment::Center),
        row![
            text(format!("{done_issues} of {total_issues} issues done"))
                .size(13)
                .font(bold_font())
                .color(palette::TEXT_PRIMARY),
            horizontal_space(),
            text(format!("{remaining_hours} h remaining"))
                .size(12)
                .color(palette::TEXT_MUTED),
        ]
        .align_y(Alignment::Center),
        progress_segments,
        text(sprint_goal).size(12).color(palette::TEXT_MUTED),
    ]
    .spacing(10);

    // Sprint issues table
    let mut issues_table = column![
        text("Sprint issues")
            .size(15)
            .font(bold_font())
            .color(palette::TEXT_PRIMARY),
        row![
            container(text("ID").size(12).color(palette::TEXT_MUTED)).width(80),
            container(text("Issue").size(12).color(palette::TEXT_MUTED)).width(Length::Fill),
            container(text("Status").size(12).color(palette::TEXT_MUTED)).width(160),
            container(text("Estimate").size(12).color(palette::TEXT_MUTED)).width(64),
        ]
        .padding([8, 12]),
        container(horizontal_space())
            .height(1)
            .width(Length::Fill)
            .style(ds::divider_style),
    ]
    .spacing(2);

    for (idx, issue) in app.issues.iter().take(5).enumerate() {
        let (dot, dot_color) = status_indicator(issue.status);
        let row_content = row![
            container(
                text(&issue.id)
                    .size(12)
                    .font(Font::MONOSPACE)
                    .color(palette::TEXT_MUTED)
            )
            .width(80),
            container(
                text(&issue.title)
                    .size(13)
                    .font(if idx == 0 { bold_font() } else { Font::DEFAULT })
                    .color(palette::TEXT_PRIMARY)
            )
            .width(Length::Fill),
            container(
                row![
                    text(dot).size(12).color(dot_color),
                    text(issue.status.label())
                        .size(13)
                        .color(if issue.status == IssueStatus::Done {
                            palette::SUCCESS
                        } else {
                            palette::TEXT_SECONDARY
                        }),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
            )
            .width(160),
            container(
                text(format!("{} h", issue.estimate_hours))
                    .size(12)
                    .font(Font::MONOSPACE)
                    .color(palette::TEXT_SECONDARY)
            )
            .width(64),
        ]
        .align_y(Alignment::Center);

        issues_table = issues_table.push(
            button(row_content)
                .width(Length::Fill)
                .padding([10, 12])
                .style(ds::row_button(idx == 0))
                .on_press(Message::OpenIssue(issue.id.clone())),
        );
        issues_table = issues_table.push(
            container(horizontal_space())
                .height(1)
                .width(Length::Fill)
                .style(ds::divider_style),
        );
    }

    // Recent activity
    let mut activity_col = column![
        text("Recent activity")
            .size(15)
            .font(bold_font())
            .color(palette::TEXT_PRIMARY),
        container(horizontal_space())
            .height(1)
            .width(Length::Fill)
            .style(ds::divider_style),
    ]
    .spacing(4);

    for ev in app.activity.iter().take(4) {
        let (icon, icon_color) = match ev.kind {
            ActivityKind::Git => ("⎇", palette::TEXT_SECONDARY),
            ActivityKind::Done => ("✓", palette::SUCCESS),
            ActivityKind::Planning => ("◷", palette::TEXT_MUTED),
            ActivityKind::Mcp => ("⚡", palette::LIME),
        };
        activity_col = activity_col.push(
            row![
                container(
                    text(&ev.time_label)
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(palette::TEXT_MUTED)
                )
                .width(88),
                text(icon).size(13).color(icon_color),
                text(&ev.summary).size(13).color(palette::TEXT_PRIMARY),
                horizontal_space(),
                text(&ev.source).size(12).color(palette::TEXT_MUTED),
            ]
            .spacing(10)
            .padding([10, 4])
            .align_y(Alignment::Center),
        );
        activity_col = activity_col.push(
            container(horizontal_space())
                .height(1)
                .width(Length::Fill)
                .style(ds::divider_style),
        );
    }

    let left_col = column![sprint_header, issues_table, activity_col]
        .spacing(28)
        .width(Length::FillPortion(7));

    // Right column: Repository + Working tree card + Suggested next step
    let mut file_rows = column![].spacing(2);
    for f in app.repo_status.files.iter().take(5) {
        let code_color = match f.kind {
            FileChangeKind::Added | FileChangeKind::Untracked => palette::SUCCESS,
            FileChangeKind::Deleted => palette::DANGER,
            _ => palette::WARNING,
        };
        file_rows = file_rows.push(
            row![
                container(
                    text(f.kind.short_code())
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(code_color)
                )
                .width(18),
                text("📄").size(12).color(palette::TEXT_MUTED),
                text(&f.file_name)
                    .size(13)
                    .font(Font::MONOSPACE)
                    .color(palette::TEXT_PRIMARY),
            ]
            .spacing(8)
            .padding([8, 2])
            .align_y(Alignment::Center),
        );
        file_rows = file_rows.push(
            container(horizontal_space())
                .height(1)
                .width(Length::Fill)
                .style(ds::divider_style),
        );
    }

    let working_tree_card = container(
        column![
            row![
                text("Working tree")
                    .size(14)
                    .font(bold_font())
                    .color(palette::TEXT_PRIMARY),
                horizontal_space(),
                text(format!("{} changes", app.repo_status.files.len()))
                    .size(12)
                    .color(palette::TEXT_MUTED),
            ]
            .align_y(Alignment::Center),
            file_rows,
            button(text("Open Git workspace").size(13).font(bold_font()))
                .padding([8, 16])
                .style(ds::secondary_button)
                .on_press(Message::SelectProjectTab(ProjectTab::Git)),
        ]
        .spacing(12),
    )
    .padding(16)
    .width(Length::Fill)
    .style(ds::card_style);

    let suggested = column![
        text("Suggested next step")
            .size(15)
            .font(bold_font())
            .color(palette::TEXT_PRIMARY),
        text("Review the price comparison changes")
            .size(13)
            .font(bold_font())
            .color(palette::TEXT_PRIMARY),
        text(format!(
            "{} local changes are linked to PF-024.",
            app.repo_status.files.len()
        ))
        .size(12)
        .color(palette::TEXT_MUTED),
        button(
            text("Open PF-024  ↗")
                .size(13)
                .font(bold_font())
                .color(palette::LIME)
        )
        .padding([4, 0])
        .style(ds::link_lime_button)
        .on_press(Message::OpenIssue("PF-024".into())),
    ]
    .spacing(8);

    let right_col = column![
        column![
            text("Repository")
                .size(18)
                .font(bold_font())
                .color(palette::TEXT_PRIMARY),
            row![
                text("⎇").size(12).color(palette::TEXT_MUTED),
                text(&app.repo_status.branch)
                    .size(12)
                    .font(Font::MONOSPACE)
                    .color(palette::TEXT_MUTED),
            ]
            .spacing(6),
        ]
        .spacing(4),
        working_tree_card,
        container(horizontal_space())
            .height(1)
            .width(Length::Fill)
            .style(ds::divider_style),
        suggested,
    ]
    .spacing(18)
    .width(Length::FillPortion(4));

    row![left_col, right_col].spacing(36).into()
}

pub fn status_indicator(status: IssueStatus) -> (&'static str, iced::Color) {
    match status {
        IssueStatus::Backlog => ("•", palette::TEXT_MUTED),
        IssueStatus::Todo => ("•", palette::TEXT_SECONDARY),
        IssueStatus::InProgress => ("○", palette::INFO_PURPLE),
        IssueStatus::InReview => ("•", palette::INFO_BLUE),
        IssueStatus::Done => ("✓", palette::SUCCESS),
    }
}

pub fn view_tab_placeholder(tab: ProjectTab) -> Element<'static, Message> {
    container(
        text(format!("{} view — coming in next feature PR", tab.label()))
            .size(14)
            .color(palette::TEXT_MUTED),
    )
    .padding(24)
    .style(ds::card_style)
    .into()
}

pub fn view_issue_placeholder<'a>(_app: &'a NaxiosApp, issue_id: &'a str) -> Element<'a, Message> {
    container(
        column![
            text(format!("Issue {issue_id}")).size(20).font(bold_font()),
            button(text("← Back to Overview").size(13))
                .padding([8, 14])
                .style(ds::secondary_button)
                .on_press(Message::CloseIssueDetail),
        ]
        .spacing(12),
    )
    .padding(24)
    .style(ds::card_style)
    .into()
}

pub fn view_route_placeholder(name: &'static str) -> Element<'static, Message> {
    container(
        column![
            text(name)
                .size(28)
                .font(bold_font())
                .color(palette::TEXT_PRIMARY),
            text("Coming in next feature PR.")
                .size(13)
                .color(palette::TEXT_MUTED),
        ]
        .spacing(8),
    )
    .padding([24, 0])
    .into()
}
