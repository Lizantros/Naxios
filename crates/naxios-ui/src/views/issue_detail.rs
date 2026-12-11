use iced::widget::{button, column, container, horizontal_space, row, text, text_input};
use iced::{Alignment, Element, Font, Length};
use naxios_core::IssueStatus;
use naxios_design::{self as ds, icons};

use crate::views::board::priority_color;
use crate::views::overview::status_icon;
use crate::{bold_font, Message, NaxiosApp, ProjectTab};

pub fn view_issue_detail<'a>(app: &'a NaxiosApp, issue_id: &'a str) -> Element<'a, Message> {
    let c = app.colors();
    let Some(issue) = app.issues.iter().find(|i| i.id == issue_id) else {
        return container(
            column![
                text(format!("Issue {issue_id} not found"))
                    .size(16)
                    .color(c.text_primary),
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

    let prio_color = priority_color(issue.priority, c);

    let breadcrumb = button(
        row![
            text("All issues")
                .size(13)
                .font(bold_font())
                .color(c.text_secondary),
            icons::icon(icons::CHEVRON_RIGHT, 13.0, c.text_muted),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([2, 0])
    .style(ds::ghost_button)
    .on_press(Message::CloseIssueDetail);

    let mut status_pills = row![].spacing(8);
    for st in IssueStatus::ALL {
        let active = issue.status == st;
        let label_color = if active { c.accent_text } else { c.text_primary };
        status_pills = status_pills.push(
            button(
                row![
                    status_icon(st, c),
                    text(st.label()).size(12).font(bold_font()).color(label_color),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([9, 14])
            .style(if active {
                ds::primary_button
            } else {
                ds::secondary_button
            })
            .on_press(Message::MoveIssue(issue.id.clone(), st)),
        );
    }

    // Acceptance criteria with crisp Lucide SVG CHECK icons
    let completed = issue.criteria.iter().filter(|cr| cr.completed).count();
    let total = issue.criteria.len();
    let mut criteria_col = column![
        row![
            text("Acceptance criteria")
                .size(14)
                .font(bold_font())
                .color(c.text_primary),
            horizontal_space(),
            text(format!("{completed} of {total} complete"))
                .size(12)
                .color(c.text_muted),
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(6);

    if issue.criteria.is_empty() {
        criteria_col = criteria_col.push(
            text("No acceptance criteria defined yet.")
                .size(13)
                .color(c.text_muted),
        );
    } else {
        for crit in &issue.criteria {
            let check_box: Element<'_, Message> = if crit.completed {
                container(icons::icon(icons::CHECK, 12.0, c.accent_text))
                    .width(18)
                    .height(18)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(ds::checkbox_checked_style)
                    .into()
            } else {
                container(horizontal_space())
                    .width(18)
                    .height(18)
                    .style(ds::checkbox_unchecked_style)
                    .into()
            };

            criteria_col = criteria_col.push(
                button(
                    row![
                        check_box,
                        text(&crit.text).size(13).color(c.text_primary),
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([9, 8])
                .style(ds::row_button(false))
                .on_press(Message::ToggleCriterion(issue.id.clone(), crit.id.clone())),
            );
        }
    }

    criteria_col = criteria_col.push(
        row![
            text_input("Add acceptance criterion...", &app.new_criterion_input)
                .on_input(Message::NewCriterionChanged)
                .on_submit(Message::AddCriterion(issue.id.clone()))
                .padding([10, 14])
                .size(13)
                .style(ds::input_style),
            button(icons::icon(icons::ARROW_RIGHT, 15.0, c.accent_text))
                .padding([10, 14])
                .style(ds::primary_button)
                .on_press(Message::AddCriterion(issue.id.clone())),
        ]
        .spacing(8)
        .padding([6, 0])
        .align_y(Alignment::Center),
    );

    let branch_label = issue.branch.as_deref().unwrap_or(&app.repo_status.branch);
    let related_code = container(
        column![
            text("Related code")
                .size(14)
                .font(bold_font())
                .color(c.text_primary),
            row![
                icons::icon(icons::GIT_BRANCH, 13.0, c.text_muted),
                text(branch_label)
                    .size(12)
                    .font(Font::MONOSPACE)
                    .color(c.text_secondary),
                text(format!("{} changed files", app.repo_status.files.len()))
                    .size(12)
                    .color(c.text_muted),
                horizontal_space(),
                button(
                    row![
                        text("View diff").size(13).font(bold_font()).color(c.info_purple),
                        icons::icon(icons::ARROW_RIGHT, 13.0, c.info_purple),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                )
                .padding([2, 0])
                .style(ds::link_lime_button)
                .on_press(Message::SelectProjectTab(ProjectTab::Git)),
            ]
            .spacing(14)
            .align_y(Alignment::Center),
        ]
        .spacing(10),
    )
    .padding(16)
    .width(Length::Fill)
    .style(ds::card_style);

    let title_and_desc: Element<'_, Message> = if app.editing_issue {
        container(
            column![
                text("Edit issue")
                    .size(13)
                    .font(bold_font())
                    .color(c.info_purple),
                text_input("Title", &app.edit_title)
                    .on_input(Message::EditTitleChanged)
                    .padding(10)
                    .size(15)
                    .style(ds::input_style),
                text_input("Description", &app.edit_desc)
                    .on_input(Message::EditDescChanged)
                    .padding(10)
                    .size(13)
                    .style(ds::input_style),
                row![
                    text("Estimate (h):").size(12).color(c.text_muted),
                    button(icons::icon(icons::MINUS, 13.0, c.text_primary))
                        .padding([9, 10])
                        .style(ds::secondary_button)
                        .on_press(Message::StepEditHours(-1)),
                    text_input("4", &app.edit_hours)
                        .on_input(Message::EditHoursChanged)
                        .width(64)
                        .padding([9, 10])
                        .size(13)
                        .style(ds::input_style),
                    button(icons::icon(icons::PLUS, 13.0, c.text_primary))
                        .padding([9, 10])
                        .style(ds::secondary_button)
                        .on_press(Message::StepEditHours(1)),
                    horizontal_space(),
                    button(text("Cancel").size(12))
                        .padding([8, 14])
                        .style(ds::secondary_button)
                        .on_press(Message::CancelEditIssue),
                    button(text("Save changes").size(12).font(bold_font()))
                        .padding([8, 16])
                        .style(ds::primary_button)
                        .on_press(Message::SaveEditIssue),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ]
            .spacing(10),
        )
        .padding(16)
        .width(Length::Fill)
        .style(ds::card_style)
        .into()
    } else {
        column![
            column![
                text(&issue.id)
                    .size(12)
                    .font(Font::MONOSPACE)
                    .color(c.text_muted),
                text(&issue.title)
                    .size(28)
                    .font(bold_font())
                    .color(c.text_primary),
                row![
                    row![
                        status_icon(issue.status, c),
                        text(issue.status.label())
                            .size(13)
                            .color(c.text_secondary),
                    ]
                    .spacing(8)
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
            column![
                text("Description")
                    .size(14)
                    .font(bold_font())
                    .color(c.text_primary),
                text(&issue.description)
                    .size(13)
                    .color(c.text_secondary),
            ]
            .spacing(8),
        ]
        .spacing(16)
        .into()
    };

    let mut labels_row = row![].spacing(8).align_y(Alignment::Center);
    for lbl in &issue.labels {
        let clean_lbl = lbl
            .trim_start_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '#' && ch != '@')
            .trim();
        let display = if clean_lbl.is_empty() {
            lbl.as_str()
        } else {
            clean_lbl
        };
        labels_row = labels_row.push(
            button(
                row![
                    icons::icon(icons::tag_svg(lbl), 12.0, c.info_purple),
                    text(display).size(12).font(bold_font()).color(c.info_purple),
                    icons::icon(icons::CLOSE, 11.0, c.text_muted),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([8, 12])
            .style(ds::secondary_button)
            .on_press(Message::RemoveLabel(issue.id.clone(), lbl.clone())),
        );
    }

    let tag_presets = row![
        text("Quick tags:").size(12).color(c.text_muted),
        button(
            row![
                icons::icon(icons::BUG, 12.0, c.danger),
                text("bug").size(12).color(c.text_primary),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
        .padding([8, 12])
        .style(ds::secondary_button)
        .on_press(Message::AddPresetLabel(issue.id.clone(), "bug")),
        button(
            row![
                icons::icon(icons::ROCKET, 12.0, c.info_purple),
                text("feat").size(12).color(c.text_primary),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
        .padding([8, 12])
        .style(ds::secondary_button)
        .on_press(Message::AddPresetLabel(issue.id.clone(), "feat")),
        button(
            row![
                icons::icon(icons::PALETTE, 12.0, c.info_blue),
                text("ui").size(12).color(c.text_primary),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
        .padding([8, 12])
        .style(ds::secondary_button)
        .on_press(Message::AddPresetLabel(issue.id.clone(), "ui")),
        button(
            row![
                icons::icon(icons::ZAP, 12.0, c.warning),
                text("perf").size(12).color(c.text_primary),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
        .padding([8, 12])
        .style(ds::secondary_button)
        .on_press(Message::AddPresetLabel(issue.id.clone(), "perf")),
        button(
            row![
                icons::icon(icons::SHIELD, 12.0, c.success),
                text("security").size(12).color(c.text_primary),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
        .padding([8, 12])
        .style(ds::secondary_button)
        .on_press(Message::AddPresetLabel(issue.id.clone(), "security")),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let labels_section = column![
        text("Labels")
            .size(13)
            .font(bold_font())
            .color(c.text_primary),
        labels_row,
        tag_presets,
        row![
            text_input("Add custom tag (e.g. hotfix, backend)...", &app.new_label_input)
                .on_input(Message::NewLabelChanged)
                .on_submit(Message::AddLabel(issue.id.clone()))
                .padding([10, 14])
                .size(13)
                .style(ds::input_style),
            button(icons::icon(icons::ARROW_RIGHT, 15.0, c.accent_text))
                .padding([10, 14])
                .style(ds::primary_button)
                .on_press(Message::AddLabel(issue.id.clone())),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    ]
    .spacing(10);

    let mut comments_col = column![
        text(format!("Comments ({})", app.issue_comments.len()))
            .size(14)
            .font(bold_font())
            .color(c.text_primary),
    ]
    .spacing(8);

    for cm in &app.issue_comments {
        comments_col = comments_col.push(
            container(
                column![
                    row![
                        text(&cm.author)
                            .size(12)
                            .font(bold_font())
                            .color(c.text_primary),
                        horizontal_space(),
                        text(&cm.created_at)
                            .size(11)
                            .font(Font::MONOSPACE)
                            .color(c.text_muted),
                    ],
                    text(&cm.body).size(13).color(c.text_secondary),
                ]
                .spacing(4),
            )
            .padding(12)
            .width(Length::Fill)
            .style(ds::elevated_box_style),
        );
    }

    comments_col = comments_col.push(
        row![
            text_input("Write a comment...", &app.new_comment_input)
                .on_input(Message::NewCommentChanged)
                .on_submit(Message::AddComment(issue.id.clone()))
                .padding([10, 14])
                .size(13)
                .style(ds::input_style),
            button(icons::icon(icons::ARROW_RIGHT, 15.0, c.accent_text))
                .padding([10, 14])
                .style(ds::primary_button)
                .on_press(Message::AddComment(issue.id.clone())),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    );

    let left_col = column![
        breadcrumb,
        title_and_desc,
        labels_section,
        criteria_col,
        related_code,
        comments_col,
    ]
    .spacing(20)
    .width(Length::FillPortion(7));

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
                .color(c.text_primary),
            prop_row("Assignee", &issue.assignee, c.text_primary, c.text_muted, false),
            prop_row("Priority", issue.priority.label(), prio_color, c.text_muted, false),
            prop_row("Estimate", &format!("{} hours", issue.estimate_hours), c.text_primary, c.text_muted, false),
            prop_row("Difficulty", issue.difficulty.label(), c.text_primary, c.text_muted, false),
            prop_row("Sprint", sprint_name, c.text_primary, c.text_muted, false),
            prop_row("Epic", issue.epic.as_deref().unwrap_or("None"), c.text_primary, c.text_muted, false),
            prop_row("Repository", repo_slug, c.text_secondary, c.text_muted, true),
            prop_row(
                "GitHub",
                &issue
                    .github_issue_number
                    .map(|n| format!("Issue #{n}"))
                    .unwrap_or_else(|| "Local only".into()),
                if issue.github_issue_number.is_some() {
                    c.success
                } else {
                    c.text_muted
                },
                c.text_muted,
                true
            ),
            prop_row("Agent", issue.agent.as_deref().unwrap_or("Unassigned"), c.text_primary, c.text_muted, false),
            container(
                button(
                    row![
                        icons::icon(icons::TRASH, 13.0, c.danger),
                        text("Delete issue").size(12).font(bold_font()),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center)
                )
                .padding([8, 14])
                .style(ds::danger_button)
                .on_press(Message::DeleteIssue(issue.id.clone()))
            )
            .padding([14, 0]),
        ]
        .spacing(6),
    )
    .padding(20)
    .width(Length::FillPortion(3))
    .style(ds::card_style);

    row![left_col, props_card]
        .spacing(28)
        .align_y(Alignment::Start)
        .into()
}

/// Distraction-free Focus Mode for the active issue.
pub fn view_focus_mode<'a>(app: &'a NaxiosApp, issue_id: &'a str) -> Element<'a, Message> {
    let c = app.colors();
    let Some(issue) = app.issues.iter().find(|i| i.id == issue_id) else {
        return button(text("Exit Focus Mode"))
            .on_press(Message::ToggleFocusMode)
            .into();
    };

    let completed = issue.criteria.iter().filter(|cr| cr.completed).count();
    let total = issue.criteria.len();

    let mut criteria_list = column![].spacing(6);
    for crit in &issue.criteria {
        let check_box: Element<'_, Message> = if crit.completed {
            container(icons::icon(icons::CHECK, 12.0, c.accent_text))
                .width(18)
                .height(18)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .style(ds::checkbox_checked_style)
                .into()
        } else {
            container(horizontal_space())
                .width(18)
                .height(18)
                .style(ds::checkbox_unchecked_style)
                .into()
        };

        criteria_list = criteria_list.push(
            button(
                row![
                    check_box,
                    text(&crit.text).size(14).color(c.text_primary),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([10, 8])
            .style(ds::row_button(false))
            .on_press(Message::ToggleCriterion(issue.id.clone(), crit.id.clone())),
        );
    }

    let branch_label = issue.branch.as_deref().unwrap_or(&app.repo_status.branch);

    container(
        column![
            row![
                row![
                    icons::icon(icons::TARGET, 16.0, c.info_purple),
                    text("FOCUS MODE")
                        .size(11)
                        .font(Font::MONOSPACE)
                        .color(c.info_purple),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                horizontal_space(),
                button(text("Exit Focus Mode").size(12).font(bold_font()))
                    .padding([7, 14])
                    .style(ds::secondary_button)
                    .on_press(Message::ToggleFocusMode),
            ]
            .align_y(Alignment::Center),
            column![
                text(&issue.id)
                    .size(13)
                    .font(Font::MONOSPACE)
                    .color(c.text_muted),
                text(&issue.title)
                    .size(30)
                    .font(bold_font())
                    .color(c.text_primary),
                text(&issue.description)
                    .size(14)
                    .color(c.text_secondary),
            ]
            .spacing(8),
            container(
                column![
                    row![
                        text("Acceptance criteria")
                            .size(14)
                            .font(bold_font())
                            .color(c.text_primary),
                        horizontal_space(),
                        text(format!("{completed} / {total}"))
                            .size(12)
                            .font(Font::MONOSPACE)
                            .color(c.info_purple),
                    ],
                    criteria_list,
                ]
                .spacing(10),
            )
            .padding(20)
            .width(Length::Fill)
            .style(ds::card_style),
            container(
                row![
                    icons::icon(icons::GIT_BRANCH, 14.0, c.info_purple),
                    text(branch_label)
                        .size(13)
                        .font(Font::MONOSPACE)
                        .color(c.text_primary),
                    text(format!("· {} changed files", app.repo_status.files.len()))
                        .size(12)
                        .color(c.text_muted),
                    horizontal_space(),
                    button(text("Mark Done").size(12).font(bold_font()))
                        .padding([8, 16])
                        .style(ds::primary_button)
                        .on_press(Message::MoveIssue(issue.id.clone(), IssueStatus::Done)),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding(16)
            .width(Length::Fill)
            .style(ds::card_style),
        ]
        .spacing(22)
        .max_width(760),
    )
    .width(Length::Fill)
    .align_x(Alignment::Center)
    .into()
}

fn prop_row<'a>(
    label: &'a str,
    value: &str,
    value_color: iced::Color,
    label_color: iced::Color,
    mono: bool,
) -> Element<'a, Message> {
    let val_text = text(value.to_string())
        .size(13)
        .font(if mono { Font::MONOSPACE } else { bold_font() })
        .color(value_color);

    row![
        container(text(label).size(12).color(label_color)).width(96),
        val_text,
    ]
    .padding([6, 0])
    .align_y(Alignment::Center)
    .into()
}
