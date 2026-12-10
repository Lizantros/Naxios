use iced::widget::{button, column, container, horizontal_space, row, text};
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

    let header = row![
        text(sprint_name)
            .size(22)
            .font(bold_font())
            .color(palette::TEXT_PRIMARY),
        text(format!("{} issues", app.issues.len()))
            .size(13)
            .color(palette::TEXT_MUTED),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let controls = row![
        container(
            row![
                text(sprint_name)
                    .size(13)
                    .font(bold_font())
                    .color(palette::TEXT_PRIMARY),
                icons::icon(icons::CHEVRON_DOWN, 13.0, palette::TEXT_MUTED),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
        )
        .padding([7, 12])
        .style(ds::elevated_box_style),
        container(
            row![
                icons::icon(icons::KANBAN, 13.0, palette::TEXT_MUTED),
                text("Group by status")
                    .size(13)
                    .color(palette::TEXT_SECONDARY),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        )
        .padding([7, 12])
        .style(ds::elevated_box_style),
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

    column![header, controls, body].spacing(18).into()
}

fn view_kanban_column(app: &NaxiosApp, status: IssueStatus) -> Element<'_, Message> {
    let items: Vec<&Issue> = app.issues.iter().filter(|i| i.status == status).collect();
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
        .padding(12)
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

    for issue in &app.issues {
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
