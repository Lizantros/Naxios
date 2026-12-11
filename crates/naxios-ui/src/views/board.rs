use iced::widget::{button, column, container, horizontal_space, row, text, text_input};
use iced::{Alignment, Element, Font, Length};
use naxios_core::{Issue, IssueStatus, Priority};
use naxios_design::{self as ds, icons, palette};

use crate::views::overview::status_indicator;
use crate::{bold_font, Message, NaxiosApp};

pub fn view_board(app: &NaxiosApp) -> Element<'_, Message> {
    let sprint_name = app
        .active_sprint()
        .map(|s| s.name.as_str())
        .unwrap_or("Sprint 03");

    let filtered_count = filtered_issues(app).len();

    let c = app.colors();
    let header = row![
        text(sprint_name)
            .size(20)
            .font(bold_font())
            .color(c.text_primary),
        text(format!("{filtered_count} issues"))
            .size(13)
            .color(c.text_muted),
        horizontal_space(),
        button(
            row![
                icons::icon(icons::REFRESH, 13.0, c.text_primary),
                text("Sync GitHub").size(12).font(bold_font()),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
        .padding([7, 14])
        .style(ds::secondary_button)
        .on_press(Message::SyncGitHubIssues),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let mut prio_filters = row![
        button(text("All").size(12))
            .padding([7, 14])
            .style(if app.issue_priority_filter.is_none() {
                ds::primary_button
            } else {
                ds::secondary_button
            })
            .on_press(Message::SetPriorityFilter(None)),
    ]
    .spacing(6);

    for p in Priority::ALL {
        let active = app.issue_priority_filter == Some(p);
        prio_filters = prio_filters.push(
            button(text(p.label()).size(12))
                .padding([7, 14])
                .style(if active {
                    ds::primary_button
                } else {
                    ds::secondary_button
                })
                .on_press(Message::SetPriorityFilter(Some(p))),
        );
    }

    let controls = row![
        text_input("Filter issues...", &app.issue_search)
            .on_input(Message::IssueSearchChanged)
            .width(220)
            .padding([7, 12])
            .size(13)
            .style(ds::input_style),
        prio_filters,
        horizontal_space(),
        row![
            button(icons::icon(
                icons::KANBAN,
                14.0,
                if !app.board_list_mode {
                    palette::LIME
                } else {
                    palette::TEXT_MUTED
                }
            ))
            .padding([7, 10])
            .style(ds::secondary_button)
            .on_press(Message::ToggleBoardViewMode(false)),
            button(icons::icon(
                icons::LIST,
                14.0,
                if app.board_list_mode {
                    palette::LIME
                } else {
                    palette::TEXT_MUTED
                }
            ))
            .padding([7, 10])
            .style(ds::secondary_button)
            .on_press(Message::ToggleBoardViewMode(true)),
        ]
        .spacing(4),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let body: Element<'_, Message> = if app.board_list_mode {
        view_issues_list(app)
    } else {
        let mut columns_row = row![].spacing(14).width(Length::Fill);
        for status in IssueStatus::ALL {
            columns_row = columns_row.push(view_kanban_column(app, status));
        }
        columns_row.into()
    };

    let mut out = column![header, controls, body].spacing(18);
    if let Some(toast) = &app.sync_toast {
        out = out.push(
            container(text(toast).size(12).color(c.text_primary))
                .padding([8, 14])
                .style(ds::elevated_box_style),
        );
    }
    out.into()
}

fn filtered_issues(app: &NaxiosApp) -> Vec<&Issue> {
    let q = app.issue_search.trim().to_lowercase();
    app.issues
        .iter()
        .filter(|i| {
            let matches_q = q.is_empty()
                || i.title.to_lowercase().contains(&q)
                || i.id.to_lowercase().contains(&q);
            let matches_p = app
                .issue_priority_filter
                .map(|p| i.priority == p)
                .unwrap_or(true);
            matches_q && matches_p
        })
        .collect()
}

fn view_kanban_column(app: &NaxiosApp, status: IssueStatus) -> Element<'_, Message> {
    let items: Vec<&Issue> = filtered_issues(app)
        .into_iter()
        .filter(|i| i.status == status)
        .collect();
    let (dot, dot_color) = status_indicator(status);

    let col_header = row![
        text(dot).size(12).color(dot_color),
        text(status.label())
            .size(13)
            .color(if status == IssueStatus::Done {
                palette::SUCCESS
            } else {
                palette::TEXT_PRIMARY
            }),
        horizontal_space(),
        text(items.len().to_string())
            .size(12)
            .font(Font::MONOSPACE)
            .color(palette::TEXT_MUTED),
        text("⋯").size(14).color(palette::TEXT_MUTED),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let mut col = column![
        col_header,
        container(horizontal_space())
            .height(1)
            .width(Length::Fill)
            .style(ds::divider_style),
    ]
    .spacing(10);

    if items.is_empty() {
        col = col.push(
            container(
                text(format!("No issues in {}", status.label().to_lowercase()))
                    .size(12)
                    .color(palette::TEXT_MUTED),
            )
            .padding([8, 2]),
        );
    } else {
        for issue in items {
            col = col.push(view_board_card(issue));
        }
    }

    col = col.push(
        button(
            row![
                text("Add issue").size(12).color(palette::TEXT_MUTED),
                text("+").size(13).color(palette::TEXT_MUTED),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([6, 4])
        .style(ds::ghost_button)
        .on_press(Message::OpenNewIssue(status)),
    );

    container(col).width(Length::FillPortion(1)).into()
}

fn view_board_card(issue: &Issue) -> Element<'_, Message> {
    let prio_color = priority_color(issue.priority);
    let next_status = issue.status.next();

    let mut labels_row = row![].spacing(4);
    if let Some(gh_num) = issue.github_issue_number {
        labels_row = labels_row.push(
            container(
                text(format!("GH #{gh_num}"))
                    .size(10)
                    .font(Font::MONOSPACE)
                    .color(palette::SUCCESS),
            )
            .padding([2, 6])
            .style(ds::pill_badge_style),
        );
    }
    for lbl in issue.labels.iter().take(3) {
        labels_row = labels_row.push(
            container(text(lbl).size(10).color(palette::INFO_PURPLE))
                .padding([2, 7])
                .style(ds::pill_badge_style),
        );
    }

    let card_body = column![
        row![
            text(&issue.id)
                .size(11)
                .font(Font::MONOSPACE)
                .color(palette::TEXT_MUTED),
            horizontal_space(),
            button(text("→").size(11).color(palette::TEXT_MUTED))
                .padding([1, 5])
                .style(ds::ghost_button)
                .on_press(Message::MoveIssue(issue.id.clone(), next_status)),
        ]
        .align_y(Alignment::Center),
        text(&issue.title)
            .size(14)
            .font(bold_font())
            .color(palette::TEXT_PRIMARY),
        labels_row,
        container(horizontal_space())
            .height(1)
            .width(Length::Fill)
            .style(ds::divider_style),
        row![
            text(issue.priority.label()).size(12).color(prio_color),
            horizontal_space(),
            text(format!("{} h", issue.estimate_hours))
                .size(12)
                .font(Font::MONOSPACE)
                .color(palette::TEXT_SECONDARY),
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(8);

    button(card_body)
        .padding(14)
        .width(Length::Fill)
        .style(ds::card_button)
        .on_press(Message::OpenIssue(issue.id.clone()))
        .into()
}

pub fn view_issues_list(app: &NaxiosApp) -> Element<'_, Message> {
    let mut list = column![
        row![
            container(text("ID").size(12).color(palette::TEXT_MUTED)).width(84),
            container(text("Issue").size(12).color(palette::TEXT_MUTED)).width(Length::Fill),
            container(text("Status").size(12).color(palette::TEXT_MUTED)).width(140),
            container(text("Priority").size(12).color(palette::TEXT_MUTED)).width(90),
            container(text("Estimate").size(12).color(palette::TEXT_MUTED)).width(64),
        ]
        .padding([8, 12]),
        container(horizontal_space())
            .height(1)
            .width(Length::Fill)
            .style(ds::divider_style),
    ]
    .spacing(2);

    for issue in filtered_issues(app) {
        let (dot, dot_color) = status_indicator(issue.status);
        let p_color = priority_color(issue.priority);
        list = list.push(
            button(
                row![
                    container(
                        text(&issue.id)
                            .size(12)
                            .font(Font::MONOSPACE)
                            .color(palette::TEXT_MUTED)
                    )
                    .width(84),
                    container(text(&issue.title).size(13).color(palette::TEXT_PRIMARY))
                        .width(Length::Fill),
                    container(
                        row![
                            text(dot).size(12).color(dot_color),
                            text(issue.status.label())
                                .size(12)
                                .color(palette::TEXT_SECONDARY),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center)
                    )
                    .width(140),
                    container(text(issue.priority.label()).size(12).color(p_color)).width(90),
                    container(
                        text(format!("{} h", issue.estimate_hours))
                            .size(12)
                            .font(Font::MONOSPACE)
                            .color(palette::TEXT_SECONDARY)
                    )
                    .width(64),
                ]
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([10, 12])
            .style(ds::row_button(false))
            .on_press(Message::OpenIssue(issue.id.clone())),
        );
        list = list.push(
            container(horizontal_space())
                .height(1)
                .width(Length::Fill)
                .style(ds::divider_style),
        );
    }

    list.into()
}

pub fn priority_color(priority: Priority) -> iced::Color {
    match priority {
        Priority::Urgent => palette::DANGER,
        Priority::High => palette::WARNING,
        Priority::Medium => palette::INFO_PURPLE,
        Priority::Low => palette::TEXT_MUTED,
    }
}
