use iced::widget::{button, column, container, horizontal_space, row, text, text_input};
use iced::{Alignment, Element, Font, Length};
use naxios_core::{Issue, IssueStatus, Priority};
use naxios_design::{self as ds, icons};

use crate::views::overview::status_icon;
use crate::{bold_font, Message, NaxiosApp};

pub fn view_board(app: &NaxiosApp) -> Element<'_, Message> {
    let c = app.colors();
    let sprint_name = app
        .active_sprint()
        .map(|s| s.name.as_str())
        .unwrap_or("Sprint 03");

    let filtered_count = filtered_issues(app).len();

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
                    c.text_primary
                } else {
                    c.text_muted
                }
            ))
            .padding([7, 10])
            .style(ds::secondary_button)
            .on_press(Message::ToggleBoardViewMode(false)),
            button(icons::icon(
                icons::LIST,
                14.0,
                if app.board_list_mode {
                    c.text_primary
                } else {
                    c.text_muted
                }
            ))
            .padding([7, 10])
            .style(ds::secondary_button)
            .on_press(Message::ToggleBoardViewMode(true)),
        ]
        .spacing(6),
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
            container(
                row![
                    text(toast).size(12).color(c.text_primary),
                    horizontal_space(),
                    button(icons::icon(icons::CLOSE, 13.0, c.text_muted))
                        .padding([2, 4])
                        .style(ds::plain_button)
                        .on_press(Message::DismissToasts),
                ]
                .align_y(Alignment::Center),
            )
            .padding([8, 14])
            .width(Length::Fill)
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
    let c = app.colors();
    let items: Vec<&Issue> = filtered_issues(app)
        .into_iter()
        .filter(|i| i.status == status)
        .collect();
    let col_header = row![
        status_icon(status, c),
        text(status.label())
            .size(13)
            .font(bold_font())
            .color(if status == IssueStatus::Done {
                c.success
            } else {
                c.text_primary
            }),
        horizontal_space(),
        text(items.len().to_string())
            .size(12)
            .font(Font::MONOSPACE)
            .color(c.text_muted),
    ]
    .spacing(6)
    .padding([4, 2])
    .align_y(Alignment::Center);

    let mut col = column![col_header].spacing(10);

    if items.is_empty() {
        col = col.push(
            container(
                text(format!("No issues in {}", status.label().to_lowercase()))
                    .size(12)
                    .color(c.text_muted),
            )
            .padding([8, 4]),
        );
    } else {
        for issue in items {
            col = col.push(view_board_card(issue, c));
        }
    }

    col = col.push(
        button(
            row![
                icons::icon(icons::PLUS, 13.0, c.text_muted),
                text("Add issue").size(12).color(c.text_muted),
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

fn view_board_card(issue: &Issue, c: ds::Colors) -> Element<'_, Message> {
    let prio_color = priority_color(issue.priority, c);
    let next_status = issue.status.next();

    let mut labels_row = row![].spacing(6);
    if let Some(gh_num) = issue.github_issue_number {
        labels_row = labels_row.push(
            container(
                text(format!("GH #{gh_num}"))
                    .size(11)
                    .font(Font::MONOSPACE)
                    .color(c.success),
            )
            .padding([4, 8])
            .style(ds::pill_badge_style),
        );
    }
    for lbl in issue.labels.iter().take(3) {
        labels_row = labels_row.push(
            container(text(lbl).size(11).color(c.info_purple))
                .padding([4, 9])
                .style(ds::pill_badge_style),
        );
    }

    let card_body = column![
        row![
            text(&issue.id)
                .size(11)
                .font(Font::MONOSPACE)
                .color(c.text_muted),
            horizontal_space(),
            button(icons::icon(icons::ARROW_RIGHT, 13.0, c.text_muted))
                .padding([2, 4])
                .style(ds::ghost_button)
                .on_press(Message::MoveIssue(issue.id.clone(), next_status)),
        ]
        .align_y(Alignment::Center),
        text(&issue.title)
            .size(14)
            .font(bold_font())
            .color(c.text_primary),
        labels_row,
        row![
            text(issue.priority.label()).size(12).color(prio_color),
            horizontal_space(),
            text(format!("{} h", issue.estimate_hours))
                .size(12)
                .font(Font::MONOSPACE)
                .color(c.text_secondary),
        ]
        .padding([4, 0])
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
    let c = app.colors();
    let mut list = column![
        row![
            container(text("ID").size(12).color(c.text_muted)).width(92),
            container(text("Issue").size(12).color(c.text_muted)).width(Length::Fill),
            container(text("Status").size(12).color(c.text_muted)).width(140),
            container(text("Priority").size(12).color(c.text_muted)).width(90),
            container(text("Estimate").size(12).color(c.text_muted)).width(64),
        ]
        .padding([6, 12]),
    ]
    .spacing(6);

    for issue in filtered_issues(app) {
        let p_color = priority_color(issue.priority, c);
        list = list.push(
            button(
                row![
                    container(
                        text(&issue.id)
                            .size(12)
                            .font(Font::MONOSPACE)
                            .color(c.text_muted)
                    )
                    .width(92),
                    container(text(&issue.title).size(13).color(c.text_primary))
                        .width(Length::Fill),
                    container(
                        row![
                            status_icon(issue.status, c),
                            text(issue.status.label())
                                .size(12)
                                .color(c.text_secondary),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center)
                    )
                    .width(140),
                    container(text(issue.priority.label()).size(12).color(p_color)).width(90),
                    container(
                        text(format!("{} h", issue.estimate_hours))
                            .size(12)
                            .font(Font::MONOSPACE)
                            .color(c.text_secondary)
                    )
                    .width(64),
                ]
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([11, 12])
            .style(ds::row_button(false))
            .on_press(Message::OpenIssue(issue.id.clone())),
        );
    }

    container(list)
        .padding(16)
        .width(Length::Fill)
        .style(ds::card_style)
        .into()
}

pub fn priority_color(priority: Priority, c: ds::Colors) -> iced::Color {
    match priority {
        Priority::Urgent => c.danger,
        Priority::High => c.warning,
        Priority::Medium => c.info_purple,
        Priority::Low => c.text_muted,
    }
}
