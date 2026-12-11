use iced::widget::{button, column, container, horizontal_space, row, scrollable, text, text_input};
use iced::{Alignment, Element, Font, Length};
use naxios_design::{self as ds, icons, palette};
use naxios_git::{DiffLineKind, FileChangeKind};

use crate::{bold_font, GitSubTab, Message, NaxiosApp};

pub fn view_git_workspace(app: &NaxiosApp) -> Element<'_, Message> {
    let c = app.colors();
    let mut sub_tabs = row![].spacing(22);
    for st in GitSubTab::ALL {
        let active = app.git_sub_tab == st;
        sub_tabs = sub_tabs.push(
            button(
                column![
                    text(st.label())
                        .size(13)
                        .font(if active { bold_font() } else { Font::DEFAULT }),
                    container(horizontal_space())
                        .height(2)
                        .width(Length::Fill)
                        .style(if active {
                            ds::lime_underline_style
                        } else {
                            ds::canvas_style
                        }),
                ]
                .spacing(6),
            )
            .padding([2, 0])
            .style(ds::tab_button(active))
            .on_press(Message::SelectGitSubTab(st)),
        );
    }

    let body: Element<'_, Message> = match app.git_sub_tab {
        GitSubTab::Changes => view_changes_tab(app),
        GitSubTab::History => view_history_tab(app),
        GitSubTab::Branches => view_branches_tab(app),
        GitSubTab::PullRequests => view_prs_tab(app),
    };

    column![
        row![
            sub_tabs,
            horizontal_space(),
            text(&app.repo_status.remote)
                .size(12)
                .font(Font::MONOSPACE)
                .color(c.text_muted),
        ]
        .align_y(Alignment::Center),
        body,
    ]
    .spacing(16)
    .into()
}

fn view_changes_tab(app: &NaxiosApp) -> Element<'_, Message> {
    let unstaged = app.repo_status.unstaged_files();
    let staged = app.repo_status.staged_files();

    // Header row: Changes | branch pill | local changes indicator | remote
    let header = row![
        text("Changes")
            .size(22)
            .font(bold_font())
            .color(palette::TEXT_PRIMARY),
        container(
            row![
                icons::icon(icons::GIT_BRANCH, 13.0, palette::TEXT_MUTED),
                text(&app.repo_status.branch)
                    .size(12)
                    .font(Font::MONOSPACE)
                    .color(palette::TEXT_PRIMARY),
                icons::icon(icons::CHEVRON_DOWN, 13.0, palette::TEXT_MUTED),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        )
        .padding([7, 12])
        .style(ds::elevated_box_style),
        row![
            text("●").size(9).color(palette::WARNING),
            text(format!("{} local changes", app.repo_status.files.len()))
                .size(12)
                .color(palette::WARNING),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        horizontal_space(),
        text(&app.repo_status.remote)
            .size(12)
            .font(Font::MONOSPACE)
            .color(palette::TEXT_MUTED),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    // Left panel: Changed files & Staged
    let mut changed_col = column![
        row![
            text("Changed files")
                .size(13)
                .font(bold_font())
                .color(palette::TEXT_PRIMARY),
            horizontal_space(),
            text(unstaged.len().to_string())
                .size(12)
                .font(Font::MONOSPACE)
                .color(palette::TEXT_MUTED),
        ]
        .padding([4, 4])
        .align_y(Alignment::Center),
        container(horizontal_space())
            .height(1)
            .width(Length::Fill)
            .style(ds::divider_style),
    ]
    .spacing(4);

    if unstaged.is_empty() {
        changed_col = changed_col.push(
            container(text("No unstaged changes").size(12).color(palette::TEXT_MUTED))
                .padding([8, 6]),
        );
    } else {
        for f in unstaged {
            let selected = app.selected_diff_file.as_deref() == Some(f.path.as_str());
            let code_color = match f.kind {
                FileChangeKind::Added | FileChangeKind::Untracked => palette::SUCCESS,
                FileChangeKind::Deleted => palette::DANGER,
                _ => palette::WARNING,
            };
            changed_col = changed_col.push(
                row![
                    button(
                        row![
                            icons::icon(icons::FILE, 13.0, palette::TEXT_MUTED),
                            column![
                                text(&f.file_name)
                                    .size(13)
                                    .font(bold_font())
                                    .color(palette::TEXT_PRIMARY),
                                text(&f.dir_name).size(11).color(palette::TEXT_MUTED),
                            ]
                            .spacing(2),
                            horizontal_space(),
                            text(f.kind.short_code())
                                .size(12)
                                .font(Font::MONOSPACE)
                                .color(code_color),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center)
                    )
                    .width(Length::Fill)
                    .padding([8, 10])
                    .style(ds::row_button(selected))
                    .on_press(Message::SelectDiffFile(f.path.clone(), false)),
                    button(text("+").size(12).color(palette::TEXT_MUTED))
                        .padding([4, 7])
                        .style(ds::ghost_button)
                        .on_press(Message::StageFile(f.path.clone())),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            );
        }
    }

    let mut staged_col = column![
        container(horizontal_space())
            .height(1)
            .width(Length::Fill)
            .style(ds::divider_style),
        row![
            text("Staged")
                .size(13)
                .font(bold_font())
                .color(palette::TEXT_SECONDARY),
            horizontal_space(),
            text(format!("{} files", staged.len()))
                .size(12)
                .color(palette::TEXT_MUTED),
        ]
        .padding([8, 4])
        .align_y(Alignment::Center),
    ]
    .spacing(4);

    for f in staged {
        staged_col = staged_col.push(
            row![
                button(
                    row![
                        icons::icon(icons::FILE, 13.0, palette::SUCCESS),
                        text(&f.file_name)
                            .size(12)
                            .font(Font::MONOSPACE)
                            .color(palette::TEXT_PRIMARY),
                    ]
                    .spacing(8)
                )
                .width(Length::Fill)
                .padding([6, 8])
                .style(ds::row_button(false))
                .on_press(Message::SelectDiffFile(f.path.clone(), true)),
                button(text("−").size(12).color(palette::TEXT_MUTED))
                    .padding([4, 7])
                    .style(ds::ghost_button)
                    .on_press(Message::UnstageFile(f.path.clone())),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        );
    }

    let files_card = container(column![changed_col, staged_col].spacing(12))
        .padding(14)
        .width(Length::FillPortion(3))
        .style(ds::card_style);

    // Right panel: Unified diff viewer matching Figma 03 · Git workspace
    let mut diff_lines = column![].spacing(0);
    if app.current_diff.lines.is_empty() {
        diff_lines = diff_lines.push(
            container(
                text("No diff lines to display for the selected file.")
                    .size(13)
                    .color(palette::TEXT_MUTED),
            )
            .padding(20),
        );
    } else {
        for line in &app.current_diff.lines {
            let row_view: Element<'_, Message> = match line.kind {
                DiffLineKind::HunkHeader => container(
                    text(&line.content)
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(palette::INFO_BLUE),
                )
                .width(Length::Fill)
                .padding([7, 14])
                .style(ds::diff_hunk_row_style)
                .into(),
                DiffLineKind::Addition => container(
                    row![
                        container(text("").size(12).font(Font::MONOSPACE)).width(32),
                        container(
                            text(
                                line.new_line
                                    .map(|n| n.to_string())
                                    .unwrap_or_default()
                            )
                            .size(12)
                            .font(Font::MONOSPACE)
                            .color(palette::TEXT_MUTED)
                        )
                        .width(36),
                        text("+")
                            .size(12)
                            .font(Font::MONOSPACE)
                            .color(palette::SUCCESS),
                        text(&line.content)
                            .size(12)
                            .font(Font::MONOSPACE)
                            .color(palette::TEXT_PRIMARY),
                    ]
                    .spacing(10),
                )
                .width(Length::Fill)
                .padding([4, 14])
                .style(ds::diff_add_row_style)
                .into(),
                DiffLineKind::Deletion => container(
                    row![
                        container(
                            text(
                                line.old_line
                                    .map(|n| n.to_string())
                                    .unwrap_or_default()
                            )
                            .size(12)
                            .font(Font::MONOSPACE)
                            .color(palette::TEXT_MUTED)
                        )
                        .width(32),
                        container(text("").size(12).font(Font::MONOSPACE)).width(36),
                        text("-")
                            .size(12)
                            .font(Font::MONOSPACE)
                            .color(palette::DANGER),
                        text(&line.content)
                            .size(12)
                            .font(Font::MONOSPACE)
                            .color(palette::TEXT_PRIMARY),
                    ]
                    .spacing(10),
                )
                .width(Length::Fill)
                .padding([4, 14])
                .style(ds::diff_del_row_style)
                .into(),
                DiffLineKind::Context => container(
                    row![
                        container(
                            text(
                                line.old_line
                                    .map(|n| n.to_string())
                                    .unwrap_or_default()
                            )
                            .size(12)
                            .font(Font::MONOSPACE)
                            .color(palette::TEXT_MUTED)
                        )
                        .width(32),
                        container(
                            text(
                                line.new_line
                                    .map(|n| n.to_string())
                                    .unwrap_or_default()
                            )
                            .size(12)
                            .font(Font::MONOSPACE)
                            .color(palette::TEXT_MUTED)
                        )
                        .width(36),
                        text(" ").size(12).font(Font::MONOSPACE),
                        text(&line.content)
                            .size(12)
                            .font(Font::MONOSPACE)
                            .color(palette::TEXT_SECONDARY),
                    ]
                    .spacing(10),
                )
                .width(Length::Fill)
                .padding([4, 14])
                .into(),
            };
            diff_lines = diff_lines.push(row_view);
        }
    }

    let diff_card = container(
        column![
            row![
                text(&app.current_diff.path)
                    .size(13)
                    .font(bold_font())
                    .color(palette::TEXT_PRIMARY),
                horizontal_space(),
                text(format!("+{} additions", app.current_diff.additions))
                    .size(12)
                    .font(Font::MONOSPACE)
                    .color(palette::SUCCESS),
            ]
            .padding([12, 16])
            .align_y(Alignment::Center),
            container(horizontal_space())
                .height(1)
                .width(Length::Fill)
                .style(ds::divider_style),
            scrollable(diff_lines).height(Length::Fixed(310.0)),
        ],
    )
    .width(Length::FillPortion(7))
    .style(ds::card_style);

    // Suggested commit banner matching Figma 03 · Git workspace
    let suggested_msg = app
        .repo_status
        .suggestion
        .as_ref()
        .map(|s| s.message.as_str())
        .unwrap_or("feat: implement price comparison");
    let suggested_meta = match &app.repo_status.suggestion {
        Some(s) => match &s.linked_issue {
            Some(issue) => format!("{} files · Linked to {issue}", s.file_count),
            None => format!("{} files", s.file_count),
        },
        None => "Working tree clean".into(),
    };

    let commit_banner = container(
        column![
            row![
                column![
                    row![
                        icons::icon(icons::GIT_COMMIT, 14.0, palette::LIME),
                        text("Suggested commit")
                            .size(13)
                            .font(bold_font())
                            .color(palette::TEXT_PRIMARY),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    text(suggested_msg)
                        .size(13)
                        .font(Font::MONOSPACE)
                        .color(palette::TEXT_SECONDARY),
                    text(suggested_meta).size(12).color(palette::TEXT_MUTED),
                ]
                .spacing(6),
                horizontal_space(),
                button(text("Review commit").size(13).font(bold_font()))
                    .padding([8, 16])
                    .style(ds::secondary_button)
                    .on_press(Message::UseSuggestedCommit),
            ]
            .align_y(Alignment::Center),
            row![
                text_input("Commit message...", &app.commit_message_input)
                    .on_input(Message::CommitMessageChanged)
                    .padding(9)
                    .size(13)
                    .style(ds::input_style),
                button(text("Commit").size(13).font(bold_font()))
                    .padding([9, 18])
                    .style(ds::primary_button)
                    .on_press(Message::CommitChanges),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(12),
    )
    .padding(16)
    .width(Length::Fill)
    .style(ds::card_style);

    // Local repo connector bar
    let repo_bar = container(
        row![
            text(if app.using_real_repo {
                "Live Git repo:"
            } else {
                "Attach local Git repo:"
            })
            .size(12)
            .color(palette::TEXT_MUTED),
            text_input(
                "C:\\path\\to\\local\\git\\repo",
                &app.repo_path_input
            )
            .on_input(Message::RepoPathChanged)
            .padding(7)
            .size(12)
            .style(ds::input_style),
            button(text("Connect").size(12).font(bold_font()))
                .padding([7, 14])
                .style(ds::secondary_button)
                .on_press(Message::AttachRepoPath),
            button(text("Refresh").size(12))
                .padding([7, 12])
                .style(ds::secondary_button)
                .on_press(Message::RefreshGit),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding([10, 14])
    .width(Length::Fill)
    .style(ds::card_style);

    let mut content = column![
        header,
        row![files_card, diff_card].spacing(18),
        commit_banner,
        repo_bar,
    ]
    .spacing(16);

    if let Some(toast) = &app.git_toast {
        content = content.push(
            container(text(toast).size(12).color(palette::LIME))
                .padding([8, 12])
                .style(ds::elevated_box_style),
        );
    }

    content.into()
}

fn view_history_tab(app: &NaxiosApp) -> Element<'_, Message> {
    let c = app.colors();
    let mut list = column![
        row![
            text("Recent commits")
                .size(16)
                .font(bold_font())
                .color(c.text_primary),
            horizontal_space(),
            text(format!("{} commits", app.recent_commits.len()))
                .size(12)
                .font(Font::MONOSPACE)
                .color(c.text_muted),
        ]
        .align_y(Alignment::Center),
        container(horizontal_space())
            .height(1)
            .width(Length::Fill)
            .style(ds::divider_style),
    ]
    .spacing(6);

    for commit in &app.recent_commits {
        list = list.push(
            row![
                icons::icon(icons::GIT_COMMIT, 14.0, c.info_purple),
                container(
                    text(&commit.hash)
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(c.info_purple)
                )
                .width(72),
                text(&commit.subject).size(13).color(c.text_primary),
                horizontal_space(),
                text(&commit.author).size(12).color(c.text_secondary),
                text(&commit.relative_time).size(12).color(c.text_muted),
            ]
            .spacing(12)
            .padding([10, 4])
            .align_y(Alignment::Center),
        );
        list = list.push(
            container(horizontal_space())
                .height(1)
                .width(Length::Fill)
                .style(ds::divider_style),
        );
    }

    container(list)
        .padding(22)
        .width(Length::Fill)
        .style(ds::card_style)
        .into()
}

fn view_branches_tab(app: &NaxiosApp) -> Element<'_, Message> {
    let c = app.colors();
    let create_row = row![
        text_input("New branch name (e.g. feat/dark-mode)", &app.new_branch_input)
            .on_input(Message::NewBranchChanged)
            .padding(9)
            .size(13)
            .style(ds::input_style),
        button(text("Create branch").size(12).font(bold_font()))
            .padding([9, 18])
            .style(ds::primary_button)
            .on_press(Message::CreateBranch),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let mut rows = column![].spacing(0);
    for branch in &app.repo_status.branches {
        let is_current = branch == &app.repo_status.branch;
        rows = rows.push(
            row![
                icons::icon(
                    icons::GIT_BRANCH,
                    14.0,
                    if is_current { c.info_purple } else { c.text_muted }
                ),
                text(branch)
                    .size(13)
                    .font(Font::MONOSPACE)
                    .color(c.text_primary),
                horizontal_space(),
                if is_current {
                    container(text("Active").size(11).font(bold_font()).color(c.info_purple))
                        .padding([4, 12])
                        .style(ds::pf_badge_style)
                        .into()
                } else {
                    Element::from(
                        button(text("Checkout").size(12))
                            .padding([6, 14])
                            .style(ds::secondary_button)
                            .on_press(Message::SwitchBranch(branch.clone())),
                    )
                },
            ]
            .spacing(12)
            .padding([12, 4])
            .align_y(Alignment::Center),
        );
        rows = rows.push(
            container(horizontal_space())
                .height(1)
                .width(Length::Fill)
                .style(ds::divider_style),
        );
    }

    container(column![create_row, rows].spacing(14))
        .padding(20)
        .width(Length::Fill)
        .style(ds::card_style)
        .into()
}

fn view_prs_tab(app: &NaxiosApp) -> Element<'_, Message> {
    let c = app.colors();
    let mut rows = column![
        row![
            text("Pull Requests")
                .size(16)
                .font(bold_font())
                .color(c.text_primary),
            horizontal_space(),
            button(
                row![
                    icons::icon(icons::REFRESH, 13.0, c.text_primary),
                    text("Refresh").size(12),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
            )
            .padding([7, 14])
            .style(ds::secondary_button)
            .on_press(Message::SelectGitSubTab(GitSubTab::PullRequests)),
        ]
        .align_y(Alignment::Center),
        container(horizontal_space())
            .height(1)
            .width(Length::Fill)
            .style(ds::divider_style),
    ]
    .spacing(6);

    if app.pull_requests.is_empty() {
        rows = rows.push(
            container(
                text("Connect a local GitHub repository in Changes to inspect Pull Requests via gh CLI.")
                    .size(13)
                    .color(c.text_muted),
            )
            .padding([16, 4]),
        );
    } else {
        for pr in &app.pull_requests {
            let state_color = match pr.state.as_str() {
                "OPEN" => c.success,
                "MERGED" => c.info_purple,
                _ => c.text_muted,
            };
            rows = rows.push(
                row![
                    icons::icon(icons::GIT_PR, 15.0, state_color),
                    text(format!("#{}", pr.number))
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(c.text_muted),
                    column![
                        text(&pr.title)
                            .size(13)
                            .font(bold_font())
                            .color(c.text_primary),
                        text(&pr.branch)
                            .size(11)
                            .font(Font::MONOSPACE)
                            .color(c.text_muted),
                    ]
                    .spacing(2),
                    horizontal_space(),
                    text(&pr.state)
                        .size(11)
                        .font(bold_font())
                        .color(state_color),
                ]
                .spacing(12)
                .padding([12, 4])
                .align_y(Alignment::Center),
            );
            rows = rows.push(
                container(horizontal_space())
                    .height(1)
                    .width(Length::Fill)
                    .style(ds::divider_style),
            );
        }
    }

    container(rows)
        .padding(20)
        .width(Length::Fill)
        .style(ds::card_style)
        .into()
}
