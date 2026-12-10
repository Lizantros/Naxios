use iced::widget::{button, column, container, horizontal_space, row, text};
use iced::{Alignment, Element, Font, Length};
use naxios_core::IssueStatus;
use naxios_design::{self as ds, icons, palette};

use crate::views::board::priority_color;
use crate::views::overview::status_indicator;
use crate::{bold_font, Message, NaxiosApp, ProjectTab};

pub fn view_issue_detail<'a>(app: &'a NaxiosApp, issue_id: &'a str) -> Element<'a, Message> {
    let Some(issue) = app.issues.iter().find(|i| i.id == issue_id) else {
        return container(
            column![
                text(format!("Issue {issue_id} not found")).size(16),
                button(text("← Back to issues").size(13))
                    .padding([8, 14])
                    .style(ds::secondary_button)
                    .on_press(Message::CloseIssueDetail),
            ]
            .spacing(12),
        )
        .padding(20)
        .style(ds::card_style)
        .into();
    };

    let (dot, dot_color) = status_indicator(issue.status);
    let prio_color = priority_color(issue.priority);

    let breadcrumb = button(
        row![
            text("All issues")
                .size(13)
                .font(bold_font())
                .color(palette::TEXT_SECONDARY),
            icons::icon(icons::CHEVRON_RIGHT, 13.0, palette::TEXT_MUTED),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([2, 0])
    .style(ds::ghost_button)
    .on_press(Message::CloseIssueDetail);

    // Quick status switcher row
    let mut status_pills = row![].spacing(6);
    for st in IssueStatus::ALL {
        let active = issue.status == st;
        status_pills = status_pills.push(
            button(text(st.label()).size(11).color(if active {
                palette::LIME_TEXT
            } else {
                palette::TEXT_SECONDARY
            }))
            .padding([4, 9])
            .style(if active {
                ds::primary_button
            } else {
                ds::secondary_button
            })
            .on_press(Message::MoveIssue(issue.id.clone(), st)),
        );
    }

    // Acceptance criteria
    let completed = issue.criteria.iter().filter(|c| c.completed).count();
    let total = issue.criteria.len();
    let mut criteria_col = column![
        row![
            text("Acceptance criteria")
                .size(14)
                .font(bold_font())
                .color(palette::TEXT_PRIMARY),
            horizontal_space(),
            text(format!("{completed} of {total} complete"))
                .size(12)
                .color(palette::TEXT_MUTED),
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(6);

    if issue.criteria.is_empty() {
        criteria_col = criteria_col.push(
            text("No acceptance criteria defined yet.")
                .size(13)
                .color(palette::TEXT_MUTED),
        );
    } else {
        for crit in &issue.criteria {
            let check_box = container(
                text(if crit.completed { "✓" } else { "" })
                    .size(11)
                    .font(bold_font())
                    .color(palette::LIME_TEXT),
            )
            .width(18)
            .height(18)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(if crit.completed {
                ds::segment_done_style
            } else {
                ds::elevated_box_style
            });

            criteria_col = criteria_col.push(
                button(
                    row![
                        check_box,
                        text(&crit.text).size(13).color(palette::TEXT_PRIMARY),
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([10, 4])
                .style(ds::row_button(false))
                .on_press(Message::ToggleCriterion(issue.id.clone(), crit.id.clone())),
            );
            criteria_col = criteria_col.push(
                container(horizontal_space())
                    .height(1)
                    .width(Length::Fill)
                    .style(ds::divider_style),
            );
        }
    }

    // Related code card
    let branch_label = issue
        .branch
        .as_deref()
        .unwrap_or(&app.repo_status.branch);
    let related_code = container(
        column![
            text("Related code")
                .size(14)
                .font(bold_font())
                .color(palette::TEXT_PRIMARY),
            row![
                icons::icon(icons::GIT_BRANCH, 13.0, palette::TEXT_MUTED),
                text(branch_label)
                    .size(12)
                    .font(Font::MONOSPACE)
                    .color(palette::TEXT_SECONDARY),
                text(format!("{} changed files", app.repo_status.files.len()))
                    .size(12)
                    .color(palette::TEXT_MUTED),
                horizontal_space(),
                button(
                    text("View diff  →")
                        .size(13)
                        .font(bold_font())
                        .color(palette::LIME)
                )
                .padding([2, 0])
                .style(ds::link_lime_button)
                .on_press(Message::SelectProjectTab(ProjectTab::Git)),
            ]
            .spacing(14)
            .align_y(Alignment::Center),
        ]
        .spacing(12),
    )
    .padding(16)
    .width(Length::Fill)
    .style(ds::card_style);

    let left_col = column![
        breadcrumb,
        column![
            text(&issue.id)
                .size(12)
                .font(Font::MONOSPACE)
                .color(palette::TEXT_MUTED),
            text(&issue.title)
                .size(28)
                .font(bold_font())
                .color(palette::TEXT_PRIMARY),
            row![
                row![
                    text(dot).size(12).color(dot_color),
                    text(issue.status.label())
                        .size(13)
                        .color(palette::TEXT_SECONDARY),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                container(
                    text(format!("{} priority", issue.priority.label()))
                        .size(12)
                        .color(prio_color)
                )
                .padding([3, 10])
                .style(ds::pill_badge_style),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        ]
        .spacing(6),
        status_pills,
        container(horizontal_space())
            .height(1)
            .width(Length::Fill)
            .style(ds::divider_style),
        column![
            text("Description")
                .size(14)
                .font(bold_font())
                .color(palette::TEXT_PRIMARY),
            text(&issue.description)
                .size(13)
                .color(palette::TEXT_SECONDARY),
        ]
        .spacing(8),
        criteria_col,
        related_code,
    ]
    .spacing(20)
    .width(Length::FillPortion(7));

    // Right column: Properties card matching Figma 05 · Issue detail
    let repo_slug = app
        .active_project()
        .map(|p| p.slug.as_str())
        .unwrap_or("panier-fute");
    let sprint_name = app
        .active_sprint()
        .map(|s| s.name.as_str())
        .unwrap_or("Sprint 03");

    let props_card = container(
        column![
            text("Properties")
                .size(15)
                .font(bold_font())
                .color(palette::TEXT_PRIMARY),
            prop_row("Assignee", &issue.assignee, palette::TEXT_PRIMARY, false),
            prop_row("Priority", issue.priority.label(), prio_color, false),
            prop_row(
                "Estimate",
                &format!("{} hours", issue.estimate_hours),
                palette::TEXT_PRIMARY,
                false
            ),
            prop_row(
                "Difficulty",
                issue.difficulty.label(),
                palette::TEXT_PRIMARY,
                false
            ),
            prop_row("Sprint", sprint_name, palette::TEXT_PRIMARY, false),
            prop_row(
                "Epic",
                issue.epic.as_deref().unwrap_or("None"),
                palette::TEXT_PRIMARY,
                false
            ),
            prop_row("Repository", repo_slug, palette::TEXT_SECONDARY, true),
            prop_row(
                "Agent",
                issue.agent.as_deref().unwrap_or("Unassigned"),
                palette::TEXT_PRIMARY,
                false
            ),
        ]
        .spacing(2),
    )
    .padding(18)
    .width(Length::FillPortion(3))
    .style(ds::card_style);

    row![left_col, props_card]
        .spacing(32)
        .align_y(Alignment::Start)
        .into()
}

fn prop_row<'a>(
    label: &'a str,
    value: &str,
    value_color: iced::Color,
    mono: bool,
) -> Element<'a, Message> {
    let val_text = text(value.to_string())
        .size(13)
        .font(if mono { Font::MONOSPACE } else { bold_font() })
        .color(value_color);

    column![
        container(horizontal_space())
            .height(1)
            .width(Length::Fill)
            .style(ds::divider_style),
        row![
            container(text(label).size(12).color(palette::TEXT_MUTED)).width(104),
            val_text,
        ]
        .padding([10, 0])
        .align_y(Alignment::Center),
    ]
    .into()
}
