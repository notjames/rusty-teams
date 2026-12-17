use std::collections::{BTreeMap, HashSet};

use chrono::{Datelike as _, Duration, Utc};
use gpui_kit::assets::IconName;
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use store::{ChannelNotifications, ChannelRecord, ChatRecord, SidebarTeam};

use super::super::avatar::{spec_avatar, with_presence};
use super::super::chat_menu::{ChatMenuTarget, MenuContext, chat_menu};
use super::super::widgets::{icon, menu_icon};
use super::{SidebarView, channel_menu};
use crate::app_state::{Selection, chat_title};
use crate::chat_filter::{ChatFilterPill, name_matches};
use crate::data::is_one_on_one;
use crate::sidebar_model::{DateGroupWindow, avatar_for, channel_shown, channel_shows_unread};
use crate::theme;

const COMPACT_ROW_HEIGHT: f32 = 28.;
const SECTION_HEADER_HEIGHT: f32 = 26.;
const COMPACT_AVATAR_SIZE: f32 = 20.;

struct UnifiedTeam {
    team_id: String,
    team_name: String,
    unread: bool,
    channels: Vec<UnifiedChannel>,
}

struct UnifiedChannel {
    channel: ChannelRecord,
    pinned: bool,
    unread: bool,
    notifications: ChannelNotifications,
}

impl SidebarView {
    pub(super) fn toggle_unified_section(&mut self, key: &'static str, cx: &mut Context<Self>) {
        if !self.collapsed_unified.remove(key) {
            self.collapsed_unified.insert(key);
        }
        cx.notify();
    }

    pub(super) fn set_date_group_overrides(
        &mut self,
        keys: &[String],
        expanded: bool,
        cx: &mut Context<Self>,
    ) {
        for key in keys {
            self.date_group_overrides.insert(key.clone(), expanded);
        }
        cx.notify();
    }

    pub(super) fn unified_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let show_done = self.chat_filter.has(ChatFilterPill::Done);
        let only_unread = self.chat_filter.has(ChatFilterPill::Unread);
        let only_direct = self.chat_filter.has(ChatFilterPill::Direct);
        let only_groups = self.chat_filter.has(ChatFilterPill::Groups);
        let only_meetings = self.chat_filter.has(ChatFilterPill::Meetings);
        let query = self.chat_filter.text.trim();
        let searching = !query.is_empty();

        let (selected, menu_context, teams, dms, meetings, done_list) = {
            let state = self.state.read(cx);
            let selected = state
                .selection
                .clone()
                .filter(|_| !state.new_chat && state.quick_view.is_none());
            let menu_context = MenuContext::new(&self.state, cx);

            let pinned_set: HashSet<&str> = state
                .directory
                .pinned_channels
                .iter()
                .map(String::as_str)
                .collect();
            let mut teams: Vec<UnifiedTeam> = Vec::new();
            for entry in &state.sidebar.teams {
                let mut team_channels = Vec::new();
                collect_team_channels(entry, &pinned_set, query, false, &mut team_channels);
                if team_channels.is_empty() {
                    continue;
                }
                team_channels.sort_by(|a, b| {
                    b.pinned.cmp(&a.pinned).then_with(|| {
                        a.channel
                            .name
                            .to_lowercase()
                            .cmp(&b.channel.name.to_lowercase())
                    })
                });
                let unread = team_channels.iter().any(|c| c.unread);
                teams.push(UnifiedTeam {
                    team_id: entry.team.id.clone(),
                    team_name: entry.team.name.clone(),
                    unread,
                    channels: team_channels,
                });
            }
            teams.sort_by(|a, b| a.team_name.to_lowercase().cmp(&b.team_name.to_lowercase()));

            let mut dms: Vec<ChatRecord> = Vec::new();
            let mut meetings: Vec<ChatRecord> = Vec::new();
            let mut done_list: Vec<ChatRecord> = Vec::new();

            for chat in &state.sidebar.chats {
                let title = chat_title(chat);
                if searching && !name_matches(query, &title) {
                    continue;
                }
                let is_done = self.done_chats.contains(&chat.id);
                if is_done {
                    if !only_unread || chat.unread {
                        done_list.push(chat.clone());
                    }
                    continue;
                }
                if show_done {
                    continue;
                }
                if only_unread && !chat.unread {
                    continue;
                }
                let is_meeting = chat.kind.eq_ignore_ascii_case("meeting");
                if is_meeting {
                    if !only_direct && !only_groups {
                        meetings.push(chat.clone());
                    }
                    continue;
                }
                if only_meetings {
                    continue;
                }
                let direct = is_one_on_one(chat);
                if only_direct && !direct {
                    continue;
                }
                if only_groups && direct {
                    continue;
                }
                dms.push(chat.clone());
            }

            let unread_first = self.unread_first;
            let sort_chats = |list: &mut Vec<ChatRecord>| {
                list.sort_by(|a, b| {
                    let unread_cmp = if unread_first {
                        b.unread.cmp(&a.unread)
                    } else {
                        std::cmp::Ordering::Equal
                    };
                    unread_cmp.then_with(|| b.last_message_at.cmp(&a.last_message_at))
                });
            };
            sort_chats(&mut dms);
            // Meetings are always sorted strictly by timestamp (newest first).
            meetings.sort_by(|a, b| b.last_message_at.cmp(&a.last_message_at));
            sort_chats(&mut done_list);
            (selected, menu_context, teams, dms, meetings, done_list)
        };

        let sidebar_entity = cx.entity().clone();
        let mut list = v_flex().w_full().py(px(4.)).gap(px(1.));

        // 1. Teams Channels section (hierarchical: Team -> Channels, always above filter pills)
        let total_channels: usize = teams.iter().map(|t| t.channels.len()).sum();
        list = list.child(self.unified_section_header(
            "channels",
            "Teams Channels",
            total_channels,
            cx,
        ));
        if !self.collapsed_unified.contains("channels") {
            if teams.is_empty() {
                list = list.child(empty_hint("No matching channels"));
            } else {
                for team in &teams {
                    let expanded = searching || !self.collapsed_teams.contains(&team.team_id);
                    list = list.child(self.unified_team_header(team, expanded, cx));
                    if !expanded {
                        continue;
                    }
                    for ch in &team.channels {
                        let is_sel = selected == Some(Selection::Channel(ch.channel.id.clone()));
                        list = list.child(self.unified_channel_row(ch, is_sel, "chan"));
                    }
                }
            }
        }

        // 2. Filter pills placed right above Direct Messages
        list = list.child(
            div()
                .mt(px(10.))
                .pt(px(8.))
                .border_t_1()
                .border_color(theme::border())
                .child(self.filter_pills_bar(cx)),
        );

        if show_done {
            list = list.child(self.unified_archive_section(
                &done_list,
                &selected,
                &menu_context,
                &sidebar_entity,
                true,
                searching || only_unread,
                false,
                cx,
            ));
        } else {
            // 3. DIRECT MESSAGES section (sorted & date-folded like the standard sidebar)
            if !only_meetings {
                let label = if only_direct {
                    "DIRECT MESSAGES"
                } else if only_groups {
                    "GROUP CHATS"
                } else {
                    "DIRECT MESSAGES"
                };
                list = list.child(self.unified_section_header("dms", label, dms.len(), cx));
                if !self.collapsed_unified.contains("dms") {
                    if dms.is_empty() {
                        list = list.child(empty_hint("No active conversations"));
                    } else if self.date_group_window != DateGroupWindow::Off {
                        let force_expand = searching || only_unread;
                        let now = Utc::now();
                        for year in group_chats_by_year_month(&dms, now, self.date_group_window) {
                            let year_expanded = force_expand
                                || self
                                    .date_group_overrides
                                    .get(&year.key)
                                    .copied()
                                    .unwrap_or(year.default_expanded);
                            let year_chat_ids: Vec<String> = year
                                .months
                                .iter()
                                .flat_map(|m| m.chats.iter().map(|c| c.id.clone()))
                                .collect();
                            list = list.child(self.unified_date_group_header(
                                year.key.clone(),
                                year.label,
                                year_expanded,
                                year.unread_chats,
                                false,
                                year_chat_ids,
                                true,
                                &sidebar_entity,
                                cx,
                            ));
                            if !year_expanded {
                                continue;
                            }
                            for month in year.months {
                                let month_expanded = force_expand
                                    || self
                                        .date_group_overrides
                                        .get(&month.key)
                                        .copied()
                                        .unwrap_or(month.default_expanded);
                                let month_chat_ids: Vec<String> =
                                    month.chats.iter().map(|c| c.id.clone()).collect();
                                list = list.child(self.unified_date_group_header(
                                    month.key.clone(),
                                    month.label.to_owned(),
                                    month_expanded,
                                    month.unread_chats,
                                    true,
                                    month_chat_ids,
                                    true,
                                    &sidebar_entity,
                                    cx,
                                ));
                                if !month_expanded {
                                    continue;
                                }
                                for chat in &month.chats {
                                    let is_sel = selected == Some(Selection::Chat(chat.id.clone()));
                                    list = list.child(self.unified_chat_row(
                                        chat,
                                        &self.state.read(cx).directory,
                                        &menu_context,
                                        is_sel,
                                        &sidebar_entity,
                                        "dm",
                                    ));
                                }
                            }
                        }
                    } else {
                        for chat in &dms {
                            let is_sel = selected == Some(Selection::Chat(chat.id.clone()));
                            list = list.child(self.unified_chat_row(
                                chat,
                                &self.state.read(cx).directory,
                                &menu_context,
                                is_sel,
                                &sidebar_entity,
                                "dm",
                            ));
                        }
                    }
                }
            }

            // 4. MEETINGS section (collapsed by default unless Meetings pill is active or searching)
            if !only_direct && !only_groups && (!meetings.is_empty() || only_meetings) {
                let expanded =
                    only_meetings || searching || !self.collapsed_unified.contains("meetings");
                list = list.child(self.unified_section_header_state(
                    "meetings",
                    "MEETINGS",
                    meetings.len(),
                    expanded,
                    cx,
                ));
                if expanded {
                    if meetings.is_empty() {
                        list = list.child(empty_hint("No meeting chats"));
                    } else if self.date_group_window != DateGroupWindow::Off {
                        let force_expand = searching || only_unread;
                        let now = Utc::now();
                        for year in group_chats_by_year_month(&meetings, now, self.date_group_window)
                        {
                            let year_key = format!("mtg-{}", year.key);
                            let year_expanded = force_expand
                                || self
                                    .date_group_overrides
                                    .get(&year_key)
                                    .copied()
                                    .unwrap_or(year.default_expanded);
                            let year_chat_ids: Vec<String> = year
                                .months
                                .iter()
                                .flat_map(|m| m.chats.iter().map(|c| c.id.clone()))
                                .collect();
                            list = list.child(self.unified_date_group_header(
                                year_key,
                                year.label,
                                year_expanded,
                                year.unread_chats,
                                false,
                                year_chat_ids,
                                true,
                                &sidebar_entity,
                                cx,
                            ));
                            if !year_expanded {
                                continue;
                            }
                            for month in year.months {
                                let month_key = format!("mtg-{}", month.key);
                                let month_expanded = force_expand
                                    || self
                                        .date_group_overrides
                                        .get(&month_key)
                                        .copied()
                                        .unwrap_or(month.default_expanded);
                                let month_chat_ids: Vec<String> =
                                    month.chats.iter().map(|c| c.id.clone()).collect();
                                let days = group_chats_by_day(&month.chats, now);
                                let day_keys: Vec<String> =
                                    days.iter().map(|d| format!("mtg-{}", d.key)).collect();
                                let any_day_expanded = days.iter().any(|d| {
                                    let dk = format!("mtg-{}", d.key);
                                    self.date_group_overrides
                                        .get(&dk)
                                        .copied()
                                        .unwrap_or(d.default_expanded)
                                });
                                let month_header = self.unified_date_group_header(
                                    month_key.clone(),
                                    month.label.to_owned(),
                                    month_expanded,
                                    month.unread_chats,
                                    true,
                                    month_chat_ids,
                                    true,
                                    &sidebar_entity,
                                    cx,
                                );
                                let toggle_btn = if month_expanded && !days.is_empty() {
                                    let btn_sidebar = sidebar_entity.clone();
                                    let btn_keys = day_keys.clone();
                                    let target_expanded = !any_day_expanded;
                                    let symbol = if any_day_expanded { "−" } else { "+" };
                                    Some(
                                        div()
                                            .id(SharedString::from(format!(
                                                "mtg-fold-days-{month_key}"
                                            )))
                                            .w(px(20.))
                                            .h(px(20.))
                                            .mr(px(10.))
                                            .flex()
                                            .flex_none()
                                            .items_center()
                                            .justify_center()
                                            .rounded(px(4.))
                                            .cursor_pointer()
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::text_muted())
                                            .hover(|el| {
                                                el.bg(theme::popup_hover())
                                                    .text_color(theme::text())
                                            })
                                            .child(symbol)
                                            .on_click(move |_, _, cx| {
                                                cx.stop_propagation();
                                                btn_sidebar.update(cx, |this, cx| {
                                                    this.set_date_group_overrides(
                                                        &btn_keys,
                                                        target_expanded,
                                                        cx,
                                                    );
                                                });
                                            }),
                                    )
                                } else {
                                    None
                                };
                                list = list.child(
                                    h_flex()
                                        .w_full()
                                        .items_center()
                                        .child(div().flex_1().min_w_0().child(month_header))
                                        .children(toggle_btn),
                                );
                                if !month_expanded {
                                    continue;
                                }
                                for day in days {
                                    let day_key = format!("mtg-{}", day.key);
                                    let day_expanded = force_expand
                                        || self
                                            .date_group_overrides
                                            .get(&day_key)
                                            .copied()
                                            .unwrap_or(day.default_expanded);
                                    let day_chat_ids: Vec<String> =
                                        day.chats.iter().map(|c| c.id.clone()).collect();
                                    list = list.child(div().pl(px(10.)).child(
                                        self.unified_date_group_header(
                                            day_key,
                                            day.label,
                                            day_expanded,
                                            day.unread_chats,
                                            true,
                                            day_chat_ids,
                                            true,
                                            &sidebar_entity,
                                            cx,
                                        ),
                                    ));
                                    if !day_expanded {
                                        continue;
                                    }
                                    for chat in &day.chats {
                                        let is_sel =
                                            selected == Some(Selection::Chat(chat.id.clone()));
                                        list = list.child(div().pl(px(10.)).child(
                                            self.unified_chat_row(
                                                chat,
                                                &self.state.read(cx).directory,
                                                &menu_context,
                                                is_sel,
                                                &sidebar_entity,
                                                "mtg",
                                            ),
                                        ));
                                    }
                                }
                            }
                        }
                    } else {
                        for chat in &meetings {
                            let is_sel = selected == Some(Selection::Chat(chat.id.clone()));
                            list = list.child(self.unified_chat_row(
                                chat,
                                &self.state.read(cx).directory,
                                &menu_context,
                                is_sel,
                                &sidebar_entity,
                                "mtg",
                            ));
                        }
                    }
                }
            }
            // 5. ARCHIVE section under a divider line (collapsed by default, date-folded)
            if !done_list.is_empty() {
                let archive_expanded = searching || !self.collapsed_unified.contains("archive");
                list = list.child(self.unified_archive_section(
                    &done_list,
                    &selected,
                    &menu_context,
                    &sidebar_entity,
                    archive_expanded,
                    searching || only_unread,
                    true,
                    cx,
                ));
            }
        }

        div()
            .id("unified-sidebar-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scrollbar()
            .track_scroll(&self.chats_scroll)
            .child(list)
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn unified_archive_section(
        &self,
        archived: &[ChatRecord],
        selected: &Option<Selection>,
        menu_context: &MenuContext,
        sidebar_entity: &Entity<Self>,
        expanded: bool,
        force_expand: bool,
        with_divider: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut section = v_flex().w_full().gap(px(1.));
        if with_divider {
            section = section
                .mt(px(10.))
                .pt(px(4.))
                .border_t_1()
                .border_color(theme::border());
        }
        section = section.child(self.unified_section_header_state(
            "archive",
            "ARCHIVE",
            archived.len(),
            expanded,
            cx,
        ));
        if expanded {
            if archived.is_empty() {
                section = section.child(empty_hint("No archived chats"));
            } else {
                let (archived_meetings, archived_dms): (Vec<ChatRecord>, Vec<ChatRecord>) =
                    archived
                        .iter()
                        .cloned()
                        .partition(|chat| chat.kind.eq_ignore_ascii_case("meeting"));
                let now = Utc::now();
                let window = if self.date_group_window == DateGroupWindow::Off {
                    DateGroupWindow::ThisMonth
                } else {
                    self.date_group_window
                };
                for (sub_key, sub_label, scope, group_chats) in [
                    ("archive-dms", "DIRECT MESSAGES", "arch-dm", archived_dms),
                    ("archive-meetings", "MEETINGS", "arch-mtg", archived_meetings),
                ] {
                    if group_chats.is_empty() {
                        continue;
                    }
                    let sub_expanded =
                        force_expand || !self.collapsed_unified.contains(sub_key);
                    section = section.child(
                        div().pl(px(8.)).child(self.unified_section_header_state(
                            sub_key,
                            sub_label,
                            group_chats.len(),
                            sub_expanded,
                            cx,
                        )),
                    );
                    if !sub_expanded {
                        continue;
                    }
                    for year in group_chats_by_year_month(&group_chats, now, window) {
                        let year_key = format!("{sub_key}-{}", year.key);
                        let year_expanded = force_expand
                            || self
                                .date_group_overrides
                                .get(&year_key)
                                .copied()
                                .unwrap_or(year.default_expanded);
                        let year_chat_ids: Vec<String> = year
                            .months
                            .iter()
                            .flat_map(|m| m.chats.iter().map(|c| c.id.clone()))
                            .collect();
                        section = section.child(self.unified_date_group_header(
                            year_key,
                            year.label,
                            year_expanded,
                            year.unread_chats,
                            false,
                            year_chat_ids,
                            false,
                            sidebar_entity,
                            cx,
                        ));
                        if !year_expanded {
                            continue;
                        }
                        for month in year.months {
                            let month_key = format!("{sub_key}-{}", month.key);
                            let month_expanded = force_expand
                                || self
                                    .date_group_overrides
                                    .get(&month_key)
                                    .copied()
                                    .unwrap_or(month.default_expanded);
                            let month_chat_ids: Vec<String> =
                                month.chats.iter().map(|c| c.id.clone()).collect();
                            section = section.child(self.unified_date_group_header(
                                month_key,
                                month.label.to_owned(),
                                month_expanded,
                                month.unread_chats,
                                true,
                                month_chat_ids,
                                false,
                                sidebar_entity,
                                cx,
                            ));
                            if !month_expanded {
                                continue;
                            }
                            for chat in &month.chats {
                                let is_sel = *selected == Some(Selection::Chat(chat.id.clone()));
                                section = section.child(self.unified_chat_row(
                                    chat,
                                    &self.state.read(cx).directory,
                                    menu_context,
                                    is_sel,
                                    sidebar_entity,
                                    scope,
                                ));
                            }
                        }
                    }
                }
            }
        }
        section.into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn unified_date_group_header(
        &self,
        key: String,
        label: String,
        expanded: bool,
        unread_chats: u32,
        indented: bool,
        chat_ids: Vec<String>,
        archive_action: bool,
        sidebar: &Entity<Self>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let count = chat_ids.len();
        let menu_label = if archive_action {
            format!("Archive all in {label} ({count})")
        } else {
            format!("Unarchive all in {label} ({count})")
        };
        let glyph = if archive_action {
            IconName::Check
        } else {
            IconName::Eye
        };
        let sidebar = sidebar.clone();
        div()
            .w_full()
            .child(self.date_group_header(key, label, expanded, unread_chats, indented, cx))
            .context_menu(move |popup, _, _| {
                let sidebar = sidebar.clone();
                let chat_ids = chat_ids.clone();
                popup.item(
                    PopupMenuItem::new(menu_label.clone())
                        .icon(menu_icon(glyph))
                        .on_click(move |_, _, cx| {
                            sidebar.update(cx, |this, cx| {
                                this.set_done_chats(&chat_ids, archive_action, cx);
                            });
                        }),
                )
            })
            .into_any_element()
    }

    fn unified_section_header(
        &self,
        key: &'static str,
        label: &'static str,
        count: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let expanded = !self.collapsed_unified.contains(key);
        self.unified_section_header_state(key, label, count, expanded, cx)
    }

    fn unified_section_header_state(
        &self,
        key: &'static str,
        label: &'static str,
        count: usize,
        expanded: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let chevron = if expanded {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        h_flex()
            .id(SharedString::from(format!("unified-sec-{key}")))
            .h(px(SECTION_HEADER_HEIGHT))
            .mt(px(8.))
            .px(px(12.))
            .gap(px(6.))
            .items_center()
            .cursor_pointer()
            .hover(|row| row.text_color(theme::text()))
            .child(icon(chevron, 12., theme::text_muted()))
            .child(
                div()
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::text_muted())
                    .child(label),
            )
            .when(count > 0, |row| {
                row.child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme::text_faint())
                        .child(count.to_string()),
                )
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.toggle_unified_section(key, cx);
            }))
            .into_any_element()
    }

    fn unified_team_header(
        &self,
        team: &UnifiedTeam,
        expanded: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let chevron = if expanded {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        let toggle_id = team.team_id.clone();
        h_flex()
            .id(SharedString::from(format!("unified-team-{}", team.team_id)))
            .h(px(COMPACT_ROW_HEIGHT))
            .mx(px(8.))
            .px(px(6.))
            .gap(px(6.))
            .items_center()
            .rounded(px(6.))
            .cursor_pointer()
            .hover(|row| row.bg(theme::popup_hover()))
            .child(icon(chevron, 12., theme::text_muted()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.))
                    .font_weight(if team.unread {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(if team.unread {
                        theme::text()
                    } else {
                        theme::text_soft()
                    })
                    .child(team.team_name.clone()),
            )
            .when(team.unread && !expanded, |row| row.child(unread_dot()))
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.collapsed_teams.remove(&toggle_id) {
                    this.collapsed_teams.insert(toggle_id.clone());
                }
                super::save_collapsed_teams(&this.state.read(cx).store, &this.collapsed_teams);
                cx.notify();
            }))
            .into_any_element()
    }

    fn unified_channel_row(
        &self,
        item: &UnifiedChannel,
        selected: bool,
        scope: &str,
    ) -> AnyElement {
        let state = self.state.clone();
        let menu_state = self.state.clone();
        let channel_id = item.channel.id.clone();
        let menu_channel_id = item.channel.id.clone();
        let notifications = item.notifications.clone();
        let selection = Selection::Channel(channel_id);
        let text_color = if selected || item.unread {
            theme::text()
        } else {
            theme::text_soft()
        };
        let weight = if item.unread {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        };

        h_flex()
            .id(SharedString::from(format!(
                "unified-{scope}-chan-{}",
                item.channel.id
            )))
            .h(px(COMPACT_ROW_HEIGHT))
            .mx(px(8.))
            .pl(px(22.))
            .pr(px(8.))
            .gap(px(6.))
            .items_center()
            .rounded(px(6.))
            .cursor_pointer()
            .when(selected, |row| row.bg(theme::surface_raised()))
            .when(!selected, |row| {
                row.hover(|row| row.bg(theme::popup_hover()))
            })
            .child(
                div()
                    .w(px(14.))
                    .flex_none()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if item.unread {
                        theme::accent_text()
                    } else {
                        theme::text_muted()
                    })
                    .child("#"),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.))
                    .font_weight(weight)
                    .text_color(text_color)
                    .child(item.channel.name.clone()),
            )
            .when(item.unread, |row| row.child(unread_dot()))
            .on_click(move |_, _, cx| {
                let selection = selection.clone();
                state.update(cx, |state, cx| state.select(selection, cx));
            })
            .context_menu(move |popup, window, cx| {
                channel_menu(
                    popup,
                    window,
                    cx,
                    menu_state.clone(),
                    &menu_channel_id,
                    notifications.clone(),
                )
            })
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn unified_chat_row(
        &self,
        chat: &ChatRecord,
        directory: &crate::data::Directory,
        menu: &MenuContext,
        selected: bool,
        sidebar: &Entity<Self>,
        scope: &str,
    ) -> AnyElement {
        let state = self.state.clone();
        let me = directory.me.as_ref();
        let chat_id = chat.id.clone();
        let title = chat_title(chat);
        let ring = if selected {
            theme::surface_raised()
        } else {
            theme::surface()
        };
        let avatar_spec = avatar_for(chat, me);
        let me_id = me.map(|person| person.user_id.as_str());
        let presence_user = if is_one_on_one(chat) {
            chat.members
                .iter()
                .filter_map(|member| member.user_id.as_deref())
                .find(|uid| Some(*uid) != me_id)
        } else {
            None
        };
        let avatar = spec_avatar(directory, &avatar_spec, COMPACT_AVATAR_SIZE, ring);
        let avatar: AnyElement = match presence_user {
            Some(uid) => with_presence(avatar, directory.presence_of(uid), COMPACT_AVATAR_SIZE, ring)
                .into_any_element(),
            None => avatar.into_any_element(),
        };
        let unread = chat.unread;
        let unread_count = directory.unread_counts.get(&chat.id).copied().unwrap_or(0);
        let text_color = if selected || unread {
            theme::text()
        } else {
            theme::text_soft()
        };
        let weight = if unread {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        };
        let menu_context = menu.clone();
        let target = ChatMenuTarget {
            id: chat.id.clone(),
            title: title.clone(),
            folder_id: None,
            unread,
            muted: chat.muted,
            is_group: !is_one_on_one(chat),
            member_count: chat.members.len(),
        };
        let sidebar_clone = sidebar.clone();
        let done_chat_id = chat.id.clone();
        let is_done = self.done_chats.contains(&done_chat_id);

        h_flex()
            .id(SharedString::from(format!("unified-{scope}-chat-{}", chat.id)))
            .h(px(COMPACT_ROW_HEIGHT))
            .mx(px(8.))
            .px(px(8.))
            .gap(px(8.))
            .items_center()
            .rounded(px(6.))
            .cursor_pointer()
            .when(selected, |row| row.bg(theme::surface_raised()))
            .when(!selected, |row| {
                row.hover(|row| row.bg(theme::popup_hover()))
            })
            .child(avatar)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.))
                    .font_weight(weight)
                    .text_color(text_color)
                    .child(title),
            )
            .when(unread && unread_count > 0, |row| {
                row.child(unread_pill(unread_count))
            })
            .when(unread && unread_count == 0, |row| row.child(unread_dot()))
            .on_click(move |_, _, cx| {
                let selection = Selection::Chat(chat_id.clone());
                state.update(cx, |state, cx| state.select(selection, cx));
            })
            .context_menu(move |popup, window, cx| {
                let label = if is_done {
                    "Unarchive (move to Inbox)"
                } else {
                    "Archive (local)"
                };
                let glyph = if is_done {
                    IconName::Eye
                } else {
                    IconName::Check
                };
                let sidebar = sidebar_clone.clone();
                let done_chat_id = done_chat_id.clone();
                chat_menu(popup, window, cx, &menu_context, &target)
                    .separator()
                    .item(
                        PopupMenuItem::new(label)
                            .icon(menu_icon(glyph))
                            .on_click(move |_, _, cx| {
                                sidebar.update(cx, |this, cx| {
                                    this.toggle_done_chat(&done_chat_id, cx);
                                });
                            }),
                    )
            })
            .into_any_element()
    }
}

fn collect_team_channels(
    entry: &SidebarTeam,
    pinned_set: &HashSet<&str>,
    query: &str,
    only_unread: bool,
    out: &mut Vec<UnifiedChannel>,
) {
    let searching = !query.is_empty();
    for channel in &entry.channels {
        if !searching && !channel_shown(entry, &channel.id) {
            continue;
        }
        let unread = channel_shows_unread(entry, channel);
        if only_unread && !unread {
            continue;
        }
        if searching
            && !name_matches(query, &channel.name)
            && !name_matches(query, &entry.team.name)
        {
            continue;
        }
        out.push(UnifiedChannel {
            channel: channel.clone(),
            pinned: pinned_set.contains(channel.id.as_str()),
            unread,
            notifications: entry.channel_notifications(&channel.id),
        });
    }
}

fn unread_dot() -> Div {
    div()
        .size(px(7.))
        .flex_none()
        .rounded_full()
        .bg(theme::accent())
}

fn unread_pill(count: u32) -> Div {
    let label = if count > 99 {
        "99+".to_owned()
    } else {
        count.to_string()
    };
    div()
        .h(px(16.))
        .min_w(px(18.))
        .px(px(5.))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(theme::accent())
        .text_color(theme::on_accent())
        .text_size(px(10.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(label)
}

struct UnifiedYearGroup {
    key: String,
    label: String,
    default_expanded: bool,
    unread_chats: u32,
    months: Vec<UnifiedMonthGroup>,
}

struct UnifiedMonthGroup {
    key: String,
    label: &'static str,
    default_expanded: bool,
    unread_chats: u32,
    chats: Vec<ChatRecord>,
}

fn month_name(month: u32) -> &'static str {
    match month {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "Unknown",
    }
}

fn group_chats_by_year_month(
    chats: &[ChatRecord],
    now: chrono::DateTime<Utc>,
    window: DateGroupWindow,
) -> Vec<UnifiedYearGroup> {
    let cutoff = now - Duration::days(30);
    let mut by_year: BTreeMap<i32, BTreeMap<u32, Vec<ChatRecord>>> = BTreeMap::new();
    for chat in chats {
        let dt = chat.last_message_at.unwrap_or(now);
        by_year
            .entry(dt.year())
            .or_default()
            .entry(dt.month())
            .or_default()
            .push(chat.clone());
    }
    by_year
        .into_iter()
        .rev()
        .map(|(year, months_map)| {
            let mut year_unread = 0u32;
            let mut year_expanded = false;
            let months: Vec<UnifiedMonthGroup> = months_map
                .into_iter()
                .rev()
                .map(|(month, items)| {
                    let unread_chats = items.iter().filter(|c| c.unread).count() as u32;
                    year_unread += unread_chats;
                    let default_expanded = match window {
                        DateGroupWindow::ThisMonth => year == now.year() && month == now.month(),
                        DateGroupWindow::Last30Days => items
                            .iter()
                            .any(|c| c.last_message_at.is_some_and(|dt| dt >= cutoff)),
                        DateGroupWindow::Off => true,
                    };
                    if default_expanded {
                        year_expanded = true;
                    }
                    UnifiedMonthGroup {
                        key: format!("unified-{year}-{month:02}"),
                        label: month_name(month),
                        default_expanded,
                        unread_chats,
                        chats: items,
                    }
                })
                .collect();
            UnifiedYearGroup {
                key: format!("unified-{year}"),
                label: year.to_string(),
                default_expanded: year_expanded,
                unread_chats: year_unread,
                months,
            }
        })
        .collect()
}

struct UnifiedDayGroup {
    key: String,
    label: String,
    default_expanded: bool,
    unread_chats: u32,
    chats: Vec<ChatRecord>,
}

fn group_chats_by_day(
    chats: &[ChatRecord],
    now: chrono::DateTime<Utc>,
) -> Vec<UnifiedDayGroup> {
    let today = now.date_naive();
    let recent_cutoff = today - Duration::days(7);
    let mut by_day: BTreeMap<chrono::NaiveDate, Vec<ChatRecord>> = BTreeMap::new();
    for chat in chats {
        let dt = chat.last_message_at.unwrap_or(now);
        by_day.entry(dt.date_naive()).or_default().push(chat.clone());
    }
    by_day
        .into_iter()
        .rev()
        .map(|(date, mut items)| {
            items.sort_by(|a, b| b.last_message_at.cmp(&a.last_message_at));
            let unread_chats = items.iter().filter(|c| c.unread).count() as u32;
            let label = if date == today {
                format!("Today · {}", date.format("%b %-d"))
            } else if date == today - Duration::days(1) {
                format!("Yesterday · {}", date.format("%b %-d"))
            } else {
                date.format("%a, %b %-d").to_string()
            };
            UnifiedDayGroup {
                key: format!("day-{}", date.format("%Y-%m-%d")),
                label,
                default_expanded: date >= recent_cutoff,
                unread_chats,
                chats: items,
            }
        })
        .collect()
}

fn empty_hint(text: &'static str) -> AnyElement {
    div()
        .px(px(20.))
        .py(px(6.))
        .text_size(px(12.))
        .text_color(theme::text_faint())
        .child(text)
        .into_any_element()
}
