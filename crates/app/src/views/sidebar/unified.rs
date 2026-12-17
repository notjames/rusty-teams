use std::collections::HashSet;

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
use crate::sidebar_model::{avatar_for, channel_shown, channel_shows_unread};
use crate::theme;

const COMPACT_ROW_HEIGHT: f32 = 28.;
const SECTION_HEADER_HEIGHT: f32 = 26.;
const COMPACT_AVATAR_SIZE: f32 = 20.;

struct UnifiedChannel {
    channel: ChannelRecord,
    team_name: String,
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

    pub(super) fn unified_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let show_done = self.chat_filter.has(ChatFilterPill::Done);
        let only_unread = self.chat_filter.has(ChatFilterPill::Unread);
        let only_direct = self.chat_filter.has(ChatFilterPill::Direct);
        let only_groups = self.chat_filter.has(ChatFilterPill::Groups);
        let only_meetings = self.chat_filter.has(ChatFilterPill::Meetings);
        let query = self.chat_filter.text.trim();
        let searching = !query.is_empty();

        let (selected, menu_context, channels, dms, meetings, done_list) = {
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
            let mut channels: Vec<UnifiedChannel> = Vec::new();
            if !show_done && !only_direct && !only_groups && !only_meetings {
                for entry in &state.sidebar.teams {
                    collect_team_channels(entry, &pinned_set, query, only_unread, &mut channels);
                }
                channels.sort_by(|a, b| {
                    b.pinned
                        .cmp(&a.pinned)
                        .then_with(|| b.unread.cmp(&a.unread))
                        .then_with(|| {
                            a.channel
                                .name
                                .to_lowercase()
                                .cmp(&b.channel.name.to_lowercase())
                        })
                });
            }

            let mut dms: Vec<ChatRecord> = Vec::new();
            let mut meetings: Vec<ChatRecord> = Vec::new();
            let mut done_list: Vec<ChatRecord> = Vec::new();

            for chat in &state.sidebar.chats {
                let title = chat_title(chat);
                if searching && !name_matches(query, &title) {
                    continue;
                }
                let is_done = self.done_chats.contains(&chat.id);
                if show_done {
                    if is_done {
                        done_list.push(chat.clone());
                    }
                    continue;
                }
                if is_done {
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

            dms.sort_by(|a, b| b.last_message_at.cmp(&a.last_message_at));
            meetings.sort_by(|a, b| b.last_message_at.cmp(&a.last_message_at));
            done_list.sort_by(|a, b| b.last_message_at.cmp(&a.last_message_at));
            (selected, menu_context, channels, dms, meetings, done_list)
        };

        let sidebar_entity = cx.entity().clone();
        let mut list = v_flex().w_full().py(px(4.)).gap(px(1.));

        if show_done {
            list = list.child(self.unified_section_header(
                "done",
                "DONE (LOCAL)",
                done_list.len(),
                cx,
            ));
            if !self.collapsed_unified.contains("done") {
                if done_list.is_empty() {
                    list = list.child(empty_hint("No locally hidden chats"));
                } else {
                    for chat in &done_list {
                        let is_sel = selected == Some(Selection::Chat(chat.id.clone()));
                        list = list.child(self.unified_chat_row(
                            chat,
                            &self.state.read(cx).directory,
                            &menu_context,
                            is_sel,
                            &sidebar_entity,
                            "done",
                        ));
                    }
                }
            }
        } else {
            // 1. UNREAD triage section (only when not filtering specifically by Meetings or Unread)
            if !only_meetings && !only_unread && !searching {
                let unread_channels: Vec<&UnifiedChannel> =
                    channels.iter().filter(|c| c.unread).collect();
                let unread_dms: Vec<&ChatRecord> = dms.iter().filter(|c| c.unread).collect();
                let unread_total = unread_channels.len() + unread_dms.len();
                if unread_total > 0 {
                    list = list.child(self.unified_section_header(
                        "unread",
                        "UNREAD",
                        unread_total,
                        cx,
                    ));
                    if !self.collapsed_unified.contains("unread") {
                        for ch in unread_channels {
                            let is_sel =
                                selected == Some(Selection::Channel(ch.channel.id.clone()));
                            list = list.child(self.unified_channel_row(ch, is_sel, "unread"));
                        }
                        for chat in unread_dms {
                            let is_sel = selected == Some(Selection::Chat(chat.id.clone()));
                            list = list.child(self.unified_chat_row(
                                chat,
                                &self.state.read(cx).directory,
                                &menu_context,
                                is_sel,
                                &sidebar_entity,
                                "unread",
                            ));
                        }
                    }
                }
            }

            // 2. CHANNELS section
            if !only_direct && !only_groups && !only_meetings {
                list = list.child(self.unified_section_header(
                    "channels",
                    "CHANNELS",
                    channels.len(),
                    cx,
                ));
                if !self.collapsed_unified.contains("channels") {
                    if channels.is_empty() {
                        list = list.child(empty_hint("No matching channels"));
                    } else {
                        for ch in &channels {
                            let is_sel =
                                selected == Some(Selection::Channel(ch.channel.id.clone()));
                            list = list.child(self.unified_channel_row(ch, is_sel, "chan"));
                        }
                    }
                }
            }

            // 3. DIRECT MESSAGES section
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
            .px(px(8.))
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
            .child(
                div()
                    .max_w(px(90.))
                    .flex_none()
                    .truncate()
                    .text_size(px(11.))
                    .text_color(theme::text_faint())
                    .child(item.team_name.clone()),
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
                    "Move back to Inbox (local)"
                } else {
                    "Mark done (hide locally)"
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
            team_name: entry.team.name.clone(),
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

fn empty_hint(text: &'static str) -> AnyElement {
    div()
        .px(px(20.))
        .py(px(6.))
        .text_size(px(12.))
        .text_color(theme::text_faint())
        .child(text)
        .into_any_element()
}
