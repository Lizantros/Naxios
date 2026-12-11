use iced::widget::{button, column, container, horizontal_space, row, text, text_input};
use iced::{Alignment, Element, Font, Length};
use naxios_core::{IssueStatus, Language, Strings};
use naxios_design::{self as ds, icons};

use crate::{bold_font, Message, NaxiosApp, ProjectTab};

pub fn view_projects_directory(app: &NaxiosApp) -> Element<'_, Message> {
    let c = app.colors();
    let header = row![
        column![
            text("Projects")
                .size(28)
                .font(bold_font())
                .color(c.text_primary),
            text("Switch between your projects or create a new local workspace.")
                .size(13)
                .color(c.text_secondary),
        ]
        .spacing(4),
        horizontal_space(),
        button(text("+ New project").size(13).font(bold_font()))
            .padding([10, 20])
            .style(ds::primary_button)
            .on_press(Message::OpenNewProject),
    ]
    .align_y(Alignment::Center);

    let mut rows = column![].spacing(0);
    for (idx, proj) in app.projects.iter().enumerate() {
        let is_active = proj.id == app.active_project_id;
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

        rows = rows.push(
            button(
                row![
                    container(text(&proj.key).size(12).font(bold_font()).color(c.text_primary))
                        .width(36)
                        .height(36)
                        .align_x(Alignment::Center)
                        .align_y(Alignment::Center)
                        .style(ds::pf_badge_style),
                    column![
                        row![
                            text(&proj.name)
                                .size(15)
                                .font(bold_font())
                                .color(c.text_primary),
                            if is_active {
                                Element::from(
                                    container(text("Active").size(10).font(bold_font()).color(c.success))
                                        .padding([2, 8])
                                        .style(ds::pf_badge_style),
                                )
                            } else {
                                Element::from(horizontal_space().width(0))
                            },
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                        text(&proj.description).size(12).color(c.text_muted),
                    ]
                    .spacing(3),
                    horizontal_space(),
                    column![
                        text(format!("{done}/{total} issues done"))
                            .size(12)
                            .font(Font::MONOSPACE)
                            .color(c.text_secondary),
                        text(proj.repo_path.as_deref().unwrap_or("Local only (no Git repo)"))
                            .size(11)
                            .font(Font::MONOSPACE)
                            .color(c.text_muted),
                    ]
                    .spacing(3)
                    .align_x(Alignment::End),
                    if app.projects.len() > 1 {
                        Element::from(
                            button(icons::icon(icons::TRASH, 14.0, c.danger))
                                .padding([6, 8])
                                .style(ds::danger_button)
                                .on_press(Message::DeleteProject(proj.id.clone())),
                        )
                    } else {
                        Element::from(horizontal_space().width(0))
                    },
                ]
                .spacing(14)
                .align_y(Alignment::Center),
            )
            .padding([14, 12])
            .width(Length::Fill)
            .style(ds::row_button(false))
            .on_press(Message::SelectProject(proj.id.clone())),
        );
        if idx + 1 < app.projects.len() {
            rows = rows.push(
                container(horizontal_space())
                    .height(1)
                    .width(Length::Fill)
                    .style(ds::divider_style),
            );
        }
    }

    column![
        header,
        container(rows)
            .padding([8, 12])
            .width(Length::Fill)
            .style(ds::card_style),
    ]
    .spacing(18)
    .into()
}

pub fn view_inbox(app: &NaxiosApp) -> Element<'_, Message> {
    let c = app.colors();
    let mut items = column![
        text("Smart Inbox")
            .size(28)
            .font(bold_font())
            .color(c.text_primary),
        text("Local Git changes, activity, and pending MCP approvals.")
            .size(13)
            .color(c.text_secondary),
    ]
    .spacing(12);

    items = items.push(
        container(
            row![
                column![
                    text("3 local changes detected on feature/PF-024")
                        .size(14)
                        .font(bold_font())
                        .color(c.text_primary),
                    text("Suggested commit: feat: implement price comparison")
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(c.text_muted),
                ]
                .spacing(4),
                horizontal_space(),
                button(text("Open Git").size(12).font(bold_font()))
                    .padding([8, 16])
                    .style(ds::primary_button)
                    .on_press(Message::SelectProjectTab(ProjectTab::Git)),
            ]
            .align_y(Alignment::Center),
        )
        .padding(18)
        .width(Length::Fill)
        .style(ds::card_style),
    );

    let mut feed = column![].spacing(6);
    for ev in &app.activity {
        feed = feed.push(
            row![
                text(&ev.time_label)
                    .size(12)
                    .font(Font::MONOSPACE)
                    .color(c.text_muted),
                text(&ev.summary).size(13).color(c.text_primary),
                horizontal_space(),
                text(&ev.source).size(12).color(c.text_muted),
            ]
            .spacing(14)
            .padding([8, 6])
            .align_y(Alignment::Center),
        );
    }

    items = items.push(
        container(feed)
            .padding(16)
            .width(Length::Fill)
            .style(ds::card_style),
    );

    container(items).padding([8, 0]).into()
}

pub fn view_roadmap(app: &NaxiosApp) -> Element<'_, Message> {
    let c = app.colors();
    let milestones = [
        ("Week 1", "Architecture & Local-First Core", "Done", c.success),
        ("Week 2", "Retailer API Integration", "Done", c.success),
        ("Week 3", "Price Comparison Engine (Sprint 03)", "In progress", c.info_purple),
        ("Week 4", "User Favorites, Dark Mode & Export", "Planned", c.text_muted),
    ];

    let mut rows = column![].spacing(10);
    for (week, title, state, color) in milestones {
        rows = rows.push(
            row![
                container(
                    text(week)
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(c.text_muted)
                )
                .width(80),
                text(title)
                    .size(14)
                    .font(bold_font())
                    .color(c.text_primary),
                horizontal_space(),
                text(state).size(12).font(bold_font()).color(color),
            ]
            .padding([8, 4])
            .align_y(Alignment::Center),
        );
    }

    column![
        text("Roadmap")
            .size(24)
            .font(bold_font())
            .color(c.text_primary),
        text("4-week delivery milestones and sprint alignment.")
            .size(13)
            .color(c.text_secondary),
        container(rows)
            .padding(20)
            .width(Length::Fill)
            .style(ds::card_style),
    ]
    .spacing(12)
    .into()
}

pub fn view_sprints(app: &NaxiosApp) -> Element<'_, Message> {
    let c = app.colors();
    let create_bar = row![
        text_input("New sprint name (e.g. Sprint 04)", &app.new_sprint_name)
            .on_input(Message::NewSprintNameChanged)
            .padding(9)
            .size(13)
            .style(ds::input_style),
        text_input("Sprint goal (optional)", &app.new_sprint_goal)
            .on_input(Message::NewSprintGoalChanged)
            .padding(9)
            .size(13)
            .style(ds::input_style),
        button(text("+ Create sprint").size(12).font(bold_font()))
            .padding([9, 18])
            .style(ds::primary_button)
            .on_press(Message::CreateSprint),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let mut rows = column![create_bar].spacing(14);
    for sprint in &app.sprints {
        let total = app.issues.len();
        let done = app
            .issues
            .iter()
            .filter(|i| i.status == IssueStatus::Done)
            .count();
        rows = rows.push(
            container(horizontal_space())
                .height(1)
                .width(Length::Fill)
                .style(ds::divider_style),
        );
        rows = rows.push(
            row![
                column![
                    row![
                        text(&sprint.name)
                            .size(15)
                            .font(bold_font())
                            .color(c.text_primary),
                        if sprint.active {
                            Element::from(
                                container(text("Active").size(10).font(bold_font()).color(c.success))
                                    .padding([2, 8])
                                    .style(ds::pf_badge_style),
                            )
                        } else {
                            Element::from(horizontal_space().width(0))
                        },
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    text(format!("{} · {}", sprint.date_range, sprint.goal))
                        .size(12)
                        .color(c.text_muted),
                ]
                .spacing(4),
                horizontal_space(),
                text(format!("{done}/{total} done"))
                    .size(12)
                    .font(Font::MONOSPACE)
                    .color(c.text_secondary),
                if !sprint.active {
                    Element::from(
                        button(text("Set active").size(12))
                            .padding([7, 14])
                            .style(ds::secondary_button)
                            .on_press(Message::ActivateSprint(sprint.id.clone())),
                    )
                } else {
                    Element::from(
                        button(text("Open board →").size(12).font(bold_font()))
                            .padding([7, 14])
                            .style(ds::secondary_button)
                            .on_press(Message::SelectProjectTab(ProjectTab::Board)),
                    )
                },
            ]
            .spacing(14)
            .padding([8, 4])
            .align_y(Alignment::Center),
        );
    }

    container(rows)
        .padding(22)
        .width(Length::Fill)
        .style(ds::card_style)
        .into()
}

pub fn view_docs(app: &NaxiosApp) -> Element<'_, Message> {
    let c = app.colors();
    let mut col = column![
        text("Documentation & Decisions")
            .size(22)
            .font(bold_font())
            .color(c.text_primary),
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
                            .color(c.text_primary),
                        horizontal_space(),
                        container(text(&doc.category).size(11).color(c.info_purple))
                            .padding([2, 8])
                            .style(ds::pf_badge_style),
                        text(&doc.updated_at).size(12).color(c.text_muted),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                    text(&doc.content).size(13).color(c.text_secondary),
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

pub fn view_guide<'a>(app: &'a NaxiosApp, s: &Strings) -> Element<'a, Message> {
    let c = app.colors();
    let chapters = naxios_core::doc_chapters(app.language);
    let active_idx = app.guide_chapter.min(chapters.len().saturating_sub(1));
    let active_chapter = &chapters[active_idx];

    let header = row![
        column![
            text(s.guide_title)
                .size(28)
                .font(bold_font())
                .color(c.text_primary),
            text(s.guide_subtitle)
                .size(14)
                .color(c.text_secondary),
        ]
        .spacing(6),
        horizontal_space(),
        button(text(s.start_tutorial).size(13).font(bold_font()))
            .padding([10, 20])
            .style(ds::primary_button)
            .on_press(Message::OpenTutorial),
    ]
    .align_y(Alignment::Center);

    // Left chapter navigation (2-column Documentation Center)
    let mut chapter_nav = column![].spacing(6);
    for (i, ch) in chapters.iter().enumerate() {
        let selected = i == active_idx;
        chapter_nav = chapter_nav.push(
            button(
                column![
                    text(ch.title)
                        .size(13)
                        .font(if selected { bold_font() } else { Font::DEFAULT })
                        .color(if selected {
                            c.text_primary
                        } else {
                            c.text_secondary
                        }),
                ]
                .spacing(2),
            )
            .width(Length::Fill)
            .padding([10, 12])
            .style(ds::row_button(selected))
            .on_press(Message::SelectGuideChapter(i)),
        );
    }

    let nav_card = container(chapter_nav)
        .padding(14)
        .width(Length::FillPortion(3))
        .style(ds::card_style);

    // Right rich documentation reader
    let mut article = column![
        column![
            text(active_chapter.title)
                .size(22)
                .font(bold_font())
                .color(c.text_primary),
            text(active_chapter.subtitle)
                .size(13)
                .color(c.text_muted),
        ]
        .spacing(4),
    ]
    .spacing(20);

    for sec in active_chapter.sections {
        article = article.push(
            column![
                text(sec.heading)
                    .size(15)
                    .font(bold_font())
                    .color(c.text_primary),
                text(sec.body).size(13).color(c.text_secondary),
            ]
            .spacing(8),
        );
    }

    let article_card = container(article)
        .padding(26)
        .width(Length::FillPortion(9))
        .style(ds::card_style);

    column![
        header,
        row![nav_card, article_card]
            .spacing(20)
            .align_y(Alignment::Start),
    ]
    .spacing(20)
    .into()
}

pub fn view_settings<'a>(app: &'a NaxiosApp, s: &Strings) -> Element<'a, Message> {
    let c = app.colors();
    let mut lang_row = row![].spacing(10);
    for lang in Language::ALL {
        let active = app.language == lang;
        lang_row = lang_row.push(
            button(text(lang.label()).size(13).font(if active {
                bold_font()
            } else {
                Font::DEFAULT
            }))
            .padding([9, 18])
            .style(if active {
                ds::primary_button
            } else {
                ds::secondary_button
            })
            .on_press(Message::SetLanguage(lang)),
        );
    }

    container(
        column![
            column![
                text(s.settings_title)
                    .size(28)
                    .font(bold_font())
                    .color(c.text_primary),
                text(s.settings_subtitle)
                    .size(13)
                    .color(c.text_secondary),
            ]
            .spacing(6),
            container(
                column![
                    row![
                        icons::icon(icons::GLOBE, 16.0, c.text_primary),
                        text(s.settings_language)
                            .size(15)
                            .font(bold_font())
                            .color(c.text_primary),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                    text(s.settings_language_desc)
                        .size(13)
                        .color(c.text_secondary),
                    lang_row,
                ]
                .spacing(12),
            )
            .padding(24)
            .width(Length::Fill)
            .style(ds::card_style),
            container(
                row![
                    column![
                        text(s.settings_appearance)
                            .size(15)
                            .font(bold_font())
                            .color(c.text_primary),
                        text(s.settings_appearance_desc)
                            .size(13)
                            .color(c.text_secondary),
                    ]
                    .spacing(6),
                    horizontal_space(),
                    button(
                        row![
                            icons::icon(
                                if app.dark_glass { icons::SUN } else { icons::MOON },
                                14.0,
                                c.accent_text
                            ),
                            text(if app.dark_glass {
                                s.settings_switch_light
                            } else {
                                s.settings_switch_dark
                            })
                            .size(12)
                            .font(bold_font()),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center)
                    )
                    .padding([10, 18])
                    .style(ds::primary_button)
                    .on_press(Message::ToggleTheme),
                ]
                .align_y(Alignment::Center),
            )
            .padding(24)
            .width(Length::Fill)
            .style(ds::card_style),
            container(
                column![
                    text(s.settings_mcp_title)
                        .size(15)
                        .font(bold_font())
                        .color(c.text_primary),
                    text("Transport: stdio (local-only, no public network exposure)")
                        .size(13)
                        .color(c.text_secondary),
                    text("Command: cargo run -p naxios-mcp")
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(c.text_primary),
                ]
                .spacing(8),
            )
            .padding(24)
            .width(Length::Fill)
            .style(ds::card_style),
        ]
        .spacing(20),
    )
    .padding([12, 0])
    .into()
}
