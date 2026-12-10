use iced::widget::{button, column, container, horizontal_space, row, text};
use iced::{Alignment, Element, Font, Length};
use naxios_core::{ApprovalStatus, AuditResult, Capability, PermissionLevel};
use naxios_design::{self as ds, palette};

use crate::{bold_font, Message, NaxiosApp};

pub fn view_mcp_agents(app: &NaxiosApp) -> Element<'_, Message> {
    let header = row![
        column![
            text("MCP & Agents")
                .size(34)
                .font(bold_font())
                .color(palette::TEXT_PRIMARY),
            text("Connections and permissions for your local server.")
                .size(13)
                .color(palette::TEXT_MUTED),
        ]
        .spacing(4),
        horizontal_space(),
        button(text("Server settings").size(13).font(bold_font()))
            .padding([8, 16])
            .style(ds::secondary_button)
            .on_press(Message::SelectRoute(crate::SidebarRoute::Settings)),
    ]
    .padding([22, 0])
    .align_y(Alignment::Center);

    let rw_count = app.mcp_clients.iter().filter(|c| c.is_read_write()).count();
    let ro_count = app.mcp_clients.len().saturating_sub(rw_count);
    let pending_approvals: Vec<_> = app
        .approvals
        .iter()
        .filter(|a| a.status == ApprovalStatus::Pending)
        .collect();

    // Top 3-column status summary card matching Figma 04 · MCP & Agents
    let status_card = container(
        row![
            column![
                row![
                    text("●").size(10).color(palette::SUCCESS),
                    text("Server online")
                        .size(14)
                        .font(bold_font())
                        .color(palette::TEXT_PRIMARY),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                text("stdio · local")
                    .size(12)
                    .font(Font::MONOSPACE)
                    .color(palette::TEXT_MUTED),
            ]
            .spacing(10)
            .width(Length::FillPortion(1)),
            container(horizontal_space())
                .width(1)
                .height(48)
                .style(ds::divider_style),
            column![
                text(app.mcp_clients.len().to_string())
                    .size(26)
                    .font(bold_font())
                    .color(palette::TEXT_PRIMARY),
                row![
                    text("Connected clients")
                        .size(12)
                        .color(palette::TEXT_SECONDARY),
                    text(format!("{rw_count} read / write · {ro_count} read only"))
                        .size(12)
                        .color(palette::TEXT_MUTED),
                ]
                .spacing(12),
            ]
            .spacing(4)
            .width(Length::FillPortion(1)),
            container(horizontal_space())
                .width(1)
                .height(48)
                .style(ds::divider_style),
            column![
                text(pending_approvals.len().to_string())
                    .size(26)
                    .font(bold_font())
                    .color(palette::WARNING),
                row![
                    text("Approval pending")
                        .size(12)
                        .color(palette::TEXT_SECONDARY),
                    horizontal_space(),
                    text("Review →").size(12).color(palette::WARNING),
                ]
                .align_y(Alignment::Center),
            ]
            .spacing(4)
            .width(Length::FillPortion(1)),
        ]
        .spacing(24)
        .align_y(Alignment::Center),
    )
    .padding(20)
    .width(Length::Fill)
    .style(ds::card_style);

    // Pending approvals interactive strip (if any)
    let mut approvals_section = column![].spacing(8);
    for req in &pending_approvals {
        approvals_section = approvals_section.push(
            container(
                row![
                    column![
                        row![
                            text("Approval required:")
                                .size(12)
                                .font(bold_font())
                                .color(palette::WARNING),
                            text(format!("{} · {}", req.action, req.target))
                                .size(12)
                                .font(Font::MONOSPACE)
                                .color(palette::TEXT_PRIMARY),
                        ]
                        .spacing(8),
                        text(format!("{} — {}", req.client_name, req.reason))
                            .size(12)
                            .color(palette::TEXT_MUTED),
                    ]
                    .spacing(4),
                    horizontal_space(),
                    button(text("Reject").size(12))
                        .padding([6, 12])
                        .style(ds::secondary_button)
                        .on_press(Message::ResolveApproval(req.id.clone(), false)),
                    button(text("Approve").size(12).font(bold_font()))
                        .padding([6, 14])
                        .style(ds::primary_button)
                        .on_press(Message::ResolveApproval(req.id.clone(), true)),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding([12, 16])
            .width(Length::Fill)
            .style(ds::card_style),
        );
    }

    // Left panel: Connected clients
    let mut clients_col = column![
        text("Connected clients")
            .size(14)
            .font(bold_font())
            .color(palette::TEXT_PRIMARY),
        container(horizontal_space())
            .height(1)
            .width(Length::Fill)
            .style(ds::divider_style),
    ]
    .spacing(6);

    for client in &app.mcp_clients {
        let selected = client.id == app.selected_mcp_client_id;
        let avatar = container(
            text(&client.initials)
                .size(12)
                .font(bold_font())
                .color(palette::TEXT_PRIMARY),
        )
        .width(28)
        .height(28)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(ds::avatar_box_style);

        clients_col = clients_col.push(
            button(
                row![
                    avatar,
                    column![
                        text(&client.name)
                            .size(13)
                            .font(bold_font())
                            .color(palette::TEXT_PRIMARY),
                        text(&client.mode_label)
                            .size(12)
                            .color(palette::TEXT_MUTED),
                    ]
                    .spacing(2),
                    horizontal_space(),
                    text("●").size(8).color(palette::SUCCESS),
                    text("›").size(14).color(palette::TEXT_MUTED),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([10, 10])
            .style(ds::row_button(selected))
            .on_press(Message::SelectMcpClient(client.id.clone())),
        );
    }

    let clients_card = container(clients_col)
        .padding(16)
        .width(Length::FillPortion(4))
        .style(ds::card_style);

    // Right panel: Permissions table (click any policy to cycle Allowed -> Approval -> Blocked)
    let active_client = app
        .mcp_clients
        .iter()
        .find(|c| c.id == app.selected_mcp_client_id)
        .or_else(|| app.mcp_clients.first());

    let mut perms_col = column![].spacing(2);
    if let Some(client) = active_client {
        perms_col = perms_col.push(
            row![
                text(format!("{} · Permissions", client.name))
                    .size(14)
                    .font(bold_font())
                    .color(palette::TEXT_PRIMARY),
                horizontal_space(),
                text("Access policy (click to toggle)")
                    .size(12)
                    .color(palette::TEXT_MUTED),
            ]
            .padding([4, 4])
            .align_y(Alignment::Center),
        );

        for cap in Capability::ALL {
            let level = client
                .permissions
                .get(&cap)
                .copied()
                .unwrap_or(PermissionLevel::Blocked);
            let lvl_color = match level {
                PermissionLevel::Allowed => palette::SUCCESS,
                PermissionLevel::Approval => palette::WARNING,
                PermissionLevel::Blocked => palette::DANGER,
            };

            perms_col = perms_col.push(
                container(horizontal_space())
                    .height(1)
                    .width(Length::Fill)
                    .style(ds::divider_style),
            );
            perms_col = perms_col.push(
                button(
                    row![
                        text(cap.label()).size(13).color(palette::TEXT_SECONDARY),
                        horizontal_space(),
                        text(level.label())
                            .size(12)
                            .font(bold_font())
                            .color(lvl_color),
                    ]
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([10, 6])
                .style(ds::row_button(false))
                .on_press(Message::CyclePermission(client.id.clone(), cap)),
            );
        }
    }

    let perms_card = container(perms_col)
        .padding(16)
        .width(Length::FillPortion(7))
        .style(ds::card_style);

    // Audit log table matching Figma 04 · MCP & Agents
    let mut audit_col = column![
        text("Audit log")
            .size(15)
            .font(bold_font())
            .color(palette::TEXT_PRIMARY),
        row![
            container(text("Time").size(12).color(palette::TEXT_MUTED)).width(120),
            container(text("Action").size(12).color(palette::TEXT_MUTED)).width(Length::Fill),
            container(text("Client").size(12).color(palette::TEXT_MUTED)).width(160),
            container(text("Result").size(12).color(palette::TEXT_MUTED)).width(90),
        ]
        .padding([8, 4]),
        container(horizontal_space())
            .height(1)
            .width(Length::Fill)
            .style(ds::divider_style),
    ]
    .spacing(2);

    for entry in app.audit_log.iter().take(10) {
        let res_color = match entry.result {
            AuditResult::Success => palette::SUCCESS,
            AuditResult::Pending => palette::WARNING,
            AuditResult::Denied => palette::DANGER,
        };
        audit_col = audit_col.push(
            row![
                container(
                    text(&entry.time_label)
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(palette::TEXT_MUTED)
                )
                .width(120),
                container(
                    text(format!("{} · {}", entry.action, entry.target))
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(palette::TEXT_PRIMARY)
                )
                .width(Length::Fill),
                container(
                    text(&entry.client_name)
                        .size(13)
                        .color(palette::TEXT_SECONDARY)
                )
                .width(160),
                container(
                    text(entry.result.label())
                        .size(12)
                        .font(bold_font())
                        .color(res_color)
                )
                .width(90),
            ]
            .padding([10, 4])
            .align_y(Alignment::Center),
        );
        audit_col = audit_col.push(
            container(horizontal_space())
                .height(1)
                .width(Length::Fill)
                .style(ds::divider_style),
        );
    }

    let config_card = container(
        column![
            row![
                text("Client configuration (stdio)")
                    .size(14)
                    .font(bold_font())
                    .color(palette::TEXT_PRIMARY),
                horizontal_space(),
                text("Claude Code · Codex · Gemini CLI")
                    .size(12)
                    .color(palette::TEXT_MUTED),
            ]
            .align_y(Alignment::Center),
            container(
                text(
                    "{\n  \"mcpServers\": {\n    \"naxios\": {\n      \"command\": \"cargo\",\n      \"args\": [\"run\", \"--quiet\", \"-p\", \"naxios-mcp\"],\n      \"env\": { \"NAXIOS_MCP_CLIENT\": \"claude-code\" }\n    }\n  }\n}"
                )
                .size(12)
                .font(Font::MONOSPACE)
                .color(palette::LIME)
            )
            .padding(14)
            .width(Length::Fill)
            .style(ds::elevated_box_style),
        ]
        .spacing(10),
    )
    .padding(16)
    .width(Length::Fill)
    .style(ds::card_style);

    column![
        header,
        status_card,
        approvals_section,
        row![clients_card, perms_card]
            .spacing(20)
            .align_y(Alignment::Start),
        config_card,
        audit_col,
    ]
    .spacing(20)
    .into()
}
