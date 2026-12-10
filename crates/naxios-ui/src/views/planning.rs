use iced::widget::{button, column, container, horizontal_space, row, text, text_input};
use iced::{Alignment, Element, Font, Length};
use naxios_design::{self as ds, palette};

use crate::{bold_font, Message, NaxiosApp};

pub fn view_feature_planning(app: &NaxiosApp) -> Element<'_, Message> {
    let title = text("Feature planning")
        .size(22)
        .font(bold_font())
        .color(palette::TEXT_PRIMARY);

    // Left column: Describe the feature card + Context section
    let prompt_card = container(
        column![
            text("Describe the feature")
                .size(14)
                .font(bold_font())
                .color(palette::TEXT_PRIMARY),
            text_input(
                "Describe the feature you want to build...",
                &app.plan_prompt
            )
            .on_input(Message::PlanPromptChanged)
            .padding(14)
            .size(13)
            .style(ds::input_style),
            button(text("Generate plan").size(13).font(bold_font()))
                .padding([9, 18])
                .style(ds::secondary_button)
                .on_press(Message::GeneratePlan),
        ]
        .spacing(14),
    )
    .padding(18)
    .width(Length::Fill)
    .style(ds::card_style);

    let repo_slug = app
        .active_project()
        .map(|p| p.slug.as_str())
        .unwrap_or("panier-fute");

    let context_section = column![
        text("Context")
            .size(14)
            .font(bold_font())
            .color(palette::TEXT_PRIMARY),
        container(horizontal_space())
            .height(1)
            .width(Length::Fill)
            .style(ds::divider_style),
        row![
            text("◫").size(13).color(palette::TEXT_MUTED),
            text(repo_slug)
                .size(12)
                .font(Font::MONOSPACE)
                .color(palette::TEXT_SECONDARY),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        row![
            text("⎇").size(13).color(palette::TEXT_MUTED),
            text(&app.repo_status.branch)
                .size(12)
                .font(Font::MONOSPACE)
                .color(palette::TEXT_SECONDARY),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    ]
    .spacing(10);

    let left_col = column![prompt_card, context_section]
        .spacing(22)
        .width(Length::FillPortion(4));

    // Right column: Proposed epic table + Approve plan CTA matching Figma 06 · Feature planning
    let plan = &app.proposed_plan;
    let mut table = column![
        row![
            container(text("ID").size(12).color(palette::TEXT_MUTED)).width(96),
            container(text("Issue").size(12).color(palette::TEXT_MUTED)).width(Length::Fill),
            container(text("Estimate").size(12).color(palette::TEXT_MUTED)).width(72),
            container(text("").size(12)).width(24),
        ]
        .padding([8, 4]),
        container(horizontal_space())
            .height(1)
            .width(Length::Fill)
            .style(ds::divider_style),
    ]
    .spacing(2);

    for item in &plan.issues {
        table = table.push(
            row![
                container(
                    text(&item.id)
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(palette::TEXT_MUTED)
                )
                .width(96),
                container(text(&item.title).size(13).color(palette::TEXT_PRIMARY))
                    .width(Length::Fill),
                container(
                    text(format!("{} h", item.estimate_hours))
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(palette::TEXT_SECONDARY)
                )
                .width(72),
                container(text("⋯").size(14).color(palette::TEXT_MUTED)).width(24),
            ]
            .padding([12, 4])
            .align_y(Alignment::Center),
        );
        table = table.push(
            container(horizontal_space())
                .height(1)
                .width(Length::Fill)
                .style(ds::divider_style),
        );
    }

    let mut right_col = column![
        column![
            text("Proposed epic").size(12).color(palette::TEXT_MUTED),
            text(&plan.epic_name)
                .size(24)
                .font(bold_font())
                .color(palette::TEXT_PRIMARY),
            text(format!(
                "{} issues · {} h estimated",
                plan.issues.len(),
                plan.total_hours()
            ))
            .size(13)
            .color(palette::TEXT_MUTED),
        ]
        .spacing(4),
        table,
        row![
            text(format!(
                "Approval creates {} issues in the backlog.",
                plan.issues.len()
            ))
            .size(12)
            .color(palette::TEXT_MUTED),
            horizontal_space(),
            button(text("Approve plan").size(13).font(bold_font()))
                .padding([10, 20])
                .style(ds::primary_button)
                .on_press(Message::ApprovePlan),
        ]
        .padding([8, 0])
        .align_y(Alignment::Center),
    ]
    .spacing(16)
    .width(Length::FillPortion(7));

    if let Some(toast) = &app.plan_toast {
        right_col = right_col.push(
            container(text(toast).size(12).color(palette::LIME))
                .padding([10, 14])
                .style(ds::elevated_box_style),
        );
    }

    column![
        title,
        row![left_col, right_col]
            .spacing(32)
            .align_y(Alignment::Start),
    ]
    .spacing(20)
    .into()
}
