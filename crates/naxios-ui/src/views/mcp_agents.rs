use iced::widget::{button, column, container, horizontal_space, row, text};
use iced::{Alignment, Element, Font, Length};
use naxios_core::{ApprovalStatus, AuditResult, Capability, PermissionLevel};
use naxios_design::{self as ds, icons};

use crate::{bold_font, Message, NaxiosApp};

pub fn view_mcp_agents(app: &NaxiosApp) -> Element<'_, Message> {
    let c = app.colors();

    let header = row![
        column![
            text("MCP & Agents")
                .size(28)
                .font(bold_font())
                .color(c.text_primary),
            text("Connections and permissions for your local server.")
                .size(13)
                .color(c.text_secondary),
        ]
        .spacing(4),
        horizontal_space(),
        button(text("Server settings").size(13).font(bold_font()))
            .padding([8, 16])
            .style(ds::secondary_button)
            .on_press(Message::SelectRoute(crate::SidebarRoute::Settings)),
    ]
    .padding([8, 0])
    .align_y(Alignment::Center);

    let rw_count = app.mcp_clients.iter().filter(|cl| cl.is_read_write()).count();
    let ro_count = app.mcp_clients.len().saturating_sub(rw_count);
    let pending_approvals: Vec<_> = app
        .approvals
        .iter()
        .filter(|a| a.status == ApprovalStatus::Pending)
        .collect();

    let status_card = container(
        row![
            column![
                row![
                    icons::icon(icons::DOT, 9.0, c.success),
                    text("Server online")
                        .size(14)
                        .font(bold_font())
                        .color(c.text_primary),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                text("stdio · local")
                    .size(12)
                    .font(Font::MONOSPACE)
                    .color(c.text_muted),
            ]
            .spacing(8)
            .width(Length::FillPortion(1)),
            column![
                text(app.mcp_clients.len().to_string())
                    .size(26)
                    .font(bold_font())
                    .color(c.text_primary),
                row![
                    text("Connected clients")
                        .size(12)
                        .color(c.text_secondary),
                    text(format!("{rw_count} read / write · {ro_count} read only"))
                        .size(12)
                        .color(c.text_muted),
                ]
                .spacing(12),
            ]
            .spacing(4)
            .width(Length::FillPortion(1)),
            column![
                text(pending_approvals.len().to_string())
                    .size(26)
                    .font(bold_font())
                    .color(c.warning),
                text("Approval pending")
                    .size(12)
                    .color(c.text_secondary),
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
                                .color(c.warning),
                            text(format!("{} · {}", req.action, req.target))
                                .size(12)
                                .font(Font::MONOSPACE)
                                .color(c.text_primary),
                        ]
                        .spacing(8),
                        text(format!("{} — {}", req.client_name, req.reason))
                            .size(12)
                            .color(c.text_muted),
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

    let mut clients_col = column![
        text("Connected clients")
            .size(14)
            .font(bold_font())
            .color(c.text_primary),
    ]
    .spacing(8);

    for client in &app.mcp_clients {
        let selected = client.id == app.selected_mcp_client_id;
        let avatar = container(
            text(&client.initials)
                .size(12)
                .font(bold_font())
                .color(c.text_primary),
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
                            .color(c.text_primary),
                        text(&client.mode_label)
                            .size(12)
                            .color(c.text_muted),
                    ]
                    .spacing(2),
                    horizontal_space(),
                    icons::icon(icons::DOT, 8.0, c.success),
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
        .padding(18)
        .width(Length::FillPortion(4))
        .style(ds::card_style);

    let active_client = app
        .mcp_clients
        .iter()
        .find(|cl| cl.id == app.selected_mcp_client_id)
        .or_else(|| app.mcp_clients.first());

    let mut perms_col = column![].width(Length::Fill).spacing(4);
    if let Some(client) = active_client {
        perms_col = perms_col.push(
            row![
                text(format!("{} · Permissions", client.name))
                    .size(14)
                    .font(bold_font())
                    .color(c.text_primary),
                horizontal_space(),
                text("Click any rule to toggle")
                    .size(12)
                    .color(c.text_muted),
            ]
            .padding([0, 4])
            .align_y(Alignment::Center),
        );

        for cap in Capability::ALL {
            let level = client
                .permissions
                .get(&cap)
                .copied()
                .unwrap_or(PermissionLevel::Blocked);
            let lvl_color = match level {
                PermissionLevel::Allowed => c.success,
                PermissionLevel::Approval => c.warning,
                PermissionLevel::Blocked => c.danger,
            };

            perms_col = perms_col.push(
                button(
                    row![
                        text(cap.label()).size(13).color(c.text_secondary).width(Length::Fill),
                        text(level.label())
                            .size(12)
                            .font(bold_font())
                            .color(lvl_color),
                    ]
                    .width(Length::Fill)
                    .spacing(12)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([9, 8])
                .style(ds::row_button(false))
                .on_press(Message::CyclePermission(client.id.clone(), cap)),
            );
        }
    }

    let perms_card = container(perms_col)
        .padding(18)
        .width(Length::FillPortion(7))
        .style(ds::card_style);

    let config_card = container(
        column![
            row![
                text("Client configuration (stdio)")
                    .size(14)
                    .font(bold_font())
                    .color(c.text_primary),
                horizontal_space(),
                text("Claude Code · Codex · Gemini CLI")
                    .size(12)
                    .color(c.text_muted),
            ]
            .align_y(Alignment::Center),
            container(
                text(
                    "{\n  \"mcpServers\": {\n    \"naxios\": {\n      \"command\": \"cargo\",\n      \"args\": [\"run\", \"--quiet\", \"-p\", \"naxios-mcp\"],\n      \"env\": { \"NAXIOS_MCP_CLIENT\": \"claude-code\" }\n    }\n  }\n}"
                )
                .size(12)
                .font(Font::MONOSPACE)
                .color(c.text_primary)
            )
            .padding(14)
            .width(Length::Fill)
            .style(ds::elevated_box_style),
        ]
        .spacing(10),
    )
    .padding(18)
    .width(Length::Fill)
    .style(ds::card_style);

    let mut audit_col = column![
        text("Audit log")
            .size(15)
            .font(bold_font())
            .color(c.text_primary),
        row![
            container(text("Time").size(12).color(c.text_muted)).width(110),
            container(text("Action").size(12).color(c.text_muted)).width(Length::Fill),
            container(text("Client").size(12).color(c.text_muted)).width(150),
            container(text("Result").size(12).color(c.text_muted)).width(90),
        ]
        .padding([6, 4]),
    ]
    .spacing(4);

    for entry in app.audit_log.iter().take(10) {
        let res_color = match entry.result {
            AuditResult::Success => c.success,
            AuditResult::Pending => c.warning,
            AuditResult::Denied => c.danger,
        };
        audit_col = audit_col.push(
            row![
                container(
                    text(&entry.time_label)
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(c.text_muted)
                )
                .width(110),
                container(
                    text(format!("{} · {}", entry.action, entry.target))
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(c.text_primary)
                )
                .width(Length::Fill),
                container(
                    text(&entry.client_name)
                        .size(13)
                        .color(c.text_secondary)
                )
                .width(150),
                container(
                    text(entry.result.label())
                        .size(12)
                        .font(bold_font())
                        .color(res_color)
                )
                .width(90),
            ]
            .padding([8, 4])
            .align_y(Alignment::Center),
        );
    }

    let audit_card = container(audit_col)
        .padding(18)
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
        audit_card,
    ]
    .spacing(18)
    .into()
}
