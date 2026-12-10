use iced::widget::{button, column, container, horizontal_space, row, text};
use iced::{Alignment, Element, Font, Length};
use naxios_core::IssueStatus;
use naxios_design::{self as ds, icons, palette};

use crate::{bold_font, Message, NaxiosApp, ProjectTab};

pub fn view_projects_directory(app: &NaxiosApp) -> Element<'_, Message> {
    let mut cards = column![
        text("Projects")
            .size(32)
            .font(bold_font())
            .color(palette::TEXT_PRIMARY),
        text("Workspaces, local repositories, and active sprint progress.")
            .size(13)
            .color(palette::TEXT_MUTED),
    ]
    .spacing(8);

    for proj in &app.projects {
        let done = app
            .issues
            .iter()
            .filter(|i| i.project_id == proj.id && i.status == IssueStatus::Done)
            .count();
        let total = app
            .issues
            .iter()
            .filter(|i| i.project_id == proj.id)
            .count();

        cards = cards.push(
            button(
                container(
                    row![
                        container(text(&proj.key).size(13).font(bold_font()).color(palette::LIME))
                            .width(38)
                            .height(38)
                            .align_x(Alignment::Center)
                            .align_y(Alignment::Center)
                            .style(ds::pf_badge_style),
                        column![
                            text(&proj.name)
                                .size(16)
                                .font(bold_font())
                                .color(palette::TEXT_PRIMARY),
                            text(&proj.description)
                                .size(12)
                                .color(palette::TEXT_MUTED),
                        ]
                        .spacing(3),
                        horizontal_space(),
                        column![
                            text(format!("{done}/{total} issues done"))
                                .size(12)
                                .font(Font::MONOSPACE)
                                .color(palette::LIME),
                            text(&app.repo_status.branch)
                                .size(12)
                                .font(Font::MONOSPACE)
                                .color(palette::TEXT_MUTED),
                        ]
                        .spacing(3)
                        .align_x(Alignment::End),
                    ]
                    .spacing(14)
                    .align_y(Alignment::Center),
                )
                .padding(18)
                .width(Length::Fill)
                .style(ds::card_style),
            )
            .padding(0)
            .width(Length::Fill)
            .style(ds::ghost_button)
            .on_press(Message::SelectProject(proj.id.clone())),
        );
    }

    container(cards).padding([22, 0]).into()
}

pub fn view_inbox(app: &NaxiosApp) -> Element<'_, Message> {
    let mut items = column![
        text("Smart Inbox")
            .size(32)
            .font(bold_font())
            .color(palette::TEXT_PRIMARY),
        text("Local Git changes, AI recommendations, and pending MCP approvals.")
            .size(13)
            .color(palette::TEXT_MUTED),
    ]
    .spacing(12);

    items = items.push(
        container(
            row![
                column![
                    text("3 local changes detected on feature/PF-024")
                        .size(14)
                        .font(bold_font())
                        .color(palette::TEXT_PRIMARY),
                    text("Suggested commit: feat: implement price comparison")
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(palette::TEXT_MUTED),
                ]
                .spacing(4),
                horizontal_space(),
                button(text("Open Git").size(12).font(bold_font()))
                    .padding([7, 14])
                    .style(ds::primary_button)
                    .on_press(Message::SelectProjectTab(ProjectTab::Git)),
            ]
            .align_y(Alignment::Center),
        )
        .padding(16)
        .width(Length::Fill)
        .style(ds::card_style),
    );

    for ev in &app.activity {
        items = items.push(
            container(
                row![
                    text(&ev.time_label)
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(palette::TEXT_MUTED),
                    text(&ev.summary).size(13).color(palette::TEXT_PRIMARY),
                    horizontal_space(),
                    text(&ev.source).size(12).color(palette::TEXT_MUTED),
                ]
                .spacing(14)
                .align_y(Alignment::Center),
            )
            .padding([12, 16])
            .width(Length::Fill)
            .style(ds::card_style),
        );
    }

    container(items).padding([22, 0]).into()
}

pub fn view_roadmap(_app: &NaxiosApp) -> Element<'_, Message> {
    let milestones = [
        ("Week 1", "Architecture & Local-First Core", "Done", palette::SUCCESS),
        ("Week 2", "Retailer API Integration", "Done", palette::SUCCESS),
        ("Week 3", "Price Comparison Engine (Sprint 03)", "In progress", palette::LIME),
        ("Week 4", "User Favorites, Dark Mode & Export", "Planned", palette::TEXT_MUTED),
    ];

    let mut col = column![
        text("Roadmap")
            .size(24)
            .font(bold_font())
            .color(palette::TEXT_PRIMARY),
        text("4-week delivery milestones and sprint alignment.")
            .size(13)
            .color(palette::TEXT_MUTED),
    ]
    .spacing(12);

    for (week, title, state, color) in milestones {
        col = col.push(
            container(
                row![
                    container(
                        text(week)
                            .size(12)
                            .font(Font::MONOSPACE)
                            .color(palette::TEXT_MUTED)
                    )
                    .width(80),
                    text(title)
                        .size(14)
                        .font(bold_font())
                        .color(palette::TEXT_PRIMARY),
                    horizontal_space(),
                    text(state).size(12).font(bold_font()).color(color),
                ]
                .align_y(Alignment::Center),
            )
            .padding(16)
            .width(Length::Fill)
            .style(ds::card_style),
        );
    }

    col.into()
}

pub fn view_sprints(app: &NaxiosApp) -> Element<'_, Message> {
    let mut col = column![
        text("Sprints")
            .size(24)
            .font(bold_font())
            .color(palette::TEXT_PRIMARY),
    ]
    .spacing(14);

    for sprint in &app.sprints {
        let total = app.issues.len();
        let done = app
            .issues
            .iter()
            .filter(|i| i.status == IssueStatus::Done)
            .count();
        col = col.push(
            container(
                row![
                    column![
                        text(&sprint.name)
                            .size(16)
                            .font(bold_font())
                            .color(palette::TEXT_PRIMARY),
                        text(format!("{} · {}", sprint.date_range, sprint.goal))
                            .size(12)
                            .color(palette::TEXT_MUTED),
                    ]
                    .spacing(4),
                    horizontal_space(),
                    text(format!("{done}/{total} done"))
                        .size(13)
                        .font(Font::MONOSPACE)
                        .color(palette::LIME),
                    button(text("Open board →").size(12).font(bold_font()))
                        .padding([7, 14])
                        .style(ds::secondary_button)
                        .on_press(Message::SelectProjectTab(ProjectTab::Board)),
                ]
                .spacing(16)
                .align_y(Alignment::Center),
            )
            .padding(18)
            .width(Length::Fill)
            .style(ds::card_style),
        );
    }

    col.into()
}

pub fn view_docs(app: &NaxiosApp) -> Element<'_, Message> {
    let mut col = column![
        text("Documentation & Decisions")
            .size(22)
            .font(bold_font())
            .color(palette::TEXT_PRIMARY),
    ]
    .spacing(14);

    for doc in &app.docs {
        col = col.push(
            container(
                column![
                    row![
                        text(&doc.title)
                            .size(15)
                            .font(bold_font())
                            .color(palette::TEXT_PRIMARY),
                        horizontal_space(),
                        container(text(&doc.category).size(11).color(palette::LIME))
                            .padding([2, 8])
                            .style(ds::pf_badge_style),
                        text(&doc.updated_at).size(12).color(palette::TEXT_MUTED),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                    text(&doc.content)
                        .size(13)
                        .color(palette::TEXT_SECONDARY),
                ]
                .spacing(8),
            )
            .padding(18)
            .width(Length::Fill)
            .style(ds::card_style),
        );
    }

    col.into()
}

pub fn view_settings(app: &NaxiosApp) -> Element<'_, Message> {
    container(
        column![
            text("Settings")
                .size(32)
                .font(bold_font())
                .color(palette::TEXT_PRIMARY),
            container(
                column![
                    text("Local MCP Server")
                        .size(15)
                        .font(bold_font())
                        .color(palette::TEXT_PRIMARY),
                    text("Transport: stdio (local-only, no public network exposure)")
                        .size(13)
                        .color(palette::TEXT_SECONDARY),
                    text("Command: cargo run -p naxios-mcp")
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(palette::LIME),
                ]
                .spacing(8),
            )
            .padding(18)
            .width(Length::Fill)
            .style(ds::card_style),
            container(
                column![
                    row![
                        column![
                            text("Appearance & Renderer")
                                .size(15)
                                .font(bold_font())
                                .color(palette::TEXT_PRIMARY),
                            text(if app.light_theme {
                                "Theme: Light (Porcelain & Moss)"
                            } else {
                                "Theme: Dark Graphite & Lime (Figma Nexus · Refonte)"
                            })
                            .size(13)
                            .color(palette::TEXT_SECONDARY),
                            text("GPU Backend: Iced 0.13 + wgpu native rendering")
                                .size(12)
                                .color(palette::TEXT_MUTED),
                        ]
                        .spacing(6),
                        horizontal_space(),
                        button(
                            row![
                                icons::icon(
                                    if app.light_theme { icons::MOON } else { icons::SUN },
                                    14.0,
                                    palette::TEXT_PRIMARY
                                ),
                                text(if app.light_theme {
                                    "Switch to Dark"
                                } else {
                                    "Switch to Light"
                                })
                                .size(12)
                                .font(bold_font()),
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center)
                        )
                        .padding([8, 14])
                        .style(ds::secondary_button)
                        .on_press(Message::ToggleTheme),
                    ]
                    .align_y(Alignment::Center),
                ]
                .spacing(8),
            )
            .padding(18)
            .width(Length::Fill)
            .style(ds::card_style),
        ]
        .spacing(16),
    )
    .padding([22, 0])
    .into()
}
