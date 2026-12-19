# Changelog

All notable fork features and bug fixes for [notjames/rusty-teams-nj](https://github.com/notjames/rusty-teams-nj) are documented here.

## [v1.0.2-rc.1] - 2026-12-19

### Features
- **Unified Inbox.** Single sidebar combining Chats, Teams/Channels, Meetings, Group Messages, and configurable **Recent** and **Favorites** (default off) sections, plus **Hidden** and **Archive** sections with unread highlighting.
  - Direct visibility toggle pills (DMs, Groups, Meetings, Teams, Unread) with mutually exclusive Meetings vs DMs/Groups filtering.
  - Drag-and-drop and context-menu section reordering; Recent items grouped by conversation type in user section order.
  - Meeting day folding and fixed-height unified inbox rows (`flex_none`).
- **Date format customization.** Settings → Appearance → **Date format** (above Time format) formats timestamps and quoted message timestamps using the selected regional format.
- **Right-click Call for 1:1 chats.** Added a **Call** option to the context menu of 1:1 person chats in the sidebar.
- **Image retry & diagnostics.** Failed inline images show a failed state with click-to-retry and log failures to diagnostics.
- **Upstream sync (through v0.11.0).** Includes upstream improvements such as Simplified Chinese localization, Linux primary selection copy/paste, wide table horizontal scrolling, calendar event body images, clearer call audio, Trouter reconnect link refresh, and dependency security updates.

### Bug Fixes
- **Meeting invites.** Allowed any participant in a live meeting (outside the lobby) to invite people, rather than restricting to organizers.
- **Live captions.** Replaced re-sent live caption lines from the same speaker instead of stacking duplicates, and allowed turning captions off when caption lines are still arriving after a failed start.
- **Inbox search & menu.** Bypassed the Unread filter while searching by text in Inbox, and removed the unused "New Section" entry from the Inbox hamburger menu.
- **Thread side pane.** Drew the Thread pane list in its own view to prevent re-entrant read panics, kept thread quote-reply/edit in the side pane, and opened Teams message links in-app.
- **US English spelling.** Updated English UI strings from `customise`/`customised` to `customize`/`customized`.
- **Packaging & security.** Regenerated Linux hicolor icons from the Rusty Teams NJ logo, updated release/changelog links to `notjames/rusty-teams-nj`, and pulled upstream fixes for MCP token permissions and bot card token handling.

## [v1.0.1] - 2026-12-16

### Infrastructure
- **Release CI hardening.** Gated release publishing on complete platform assets and added workflow automation to auto-rerun runner-starved macOS jobs.

## [v1.0.0] - 2026-12-15

### Features
- **Rusty Teams NJ branding.** Replaced the app icon with the Rusty Teams NJ logo and added a cobalt NJ badge to white symbolic tray icons.
- **Upstream sync (through v0.10.0).** Included upstream fixes for macOS launch crashes, Linux quit speed, GPU memory growth while scrolling images, keyboard shortcut search, Flatpak browser sign-in, and channel meeting thread messaging.

### Bug Fixes
- **Posts channel layout.** Kept a gap above the composer in Posts-style channels.
- **Screen share resolution tracking.** Tracked share resolution only for published frames and fixed frame-key binding in the video pump.

## [v0.9.0-fork.2] - 2026-12-15

### Features
- **Slack-style Threads channel layout (default).** Settings → Chats → "Channel layout" switches between `Threads (Slack-style)` (flat channel feed with a right-hand Thread side pane) and `Posts (Teams-style)` (framed post cards).
  - Themed Thread side pane matching the main pane's message bubbles, markdown, and code blocks.
  - Resizable vertical divider between the main channel pane and the Thread pane (persisted in local state; double-click resets to default width).
  - Standard chat-style composer in `Threads` mode (no subject field or "Post" button).
  - Replies in `Threads` mode keep the original post in its chronological position in the main channel pane.
  - Hover toolbar and right-click context menu both open the Thread side pane on any message (including historical posts with 0 replies).
- **Chat & Teams sidebar improvements.**
  - Added **DMs** and **Groups** filter pills to the Chat pane alongside Unread and Meeting chats.
  - Added **Unread first** and **Sort favorites by recent** sorting options in the Chat pane's `...` menu.
  - Added **Group by date** (`This month` / `Last 30 days` / `Off`) with collapsible Year/Month headers for older chats.
  - Always-visible chat search box below the filter pills.
  - Applied unread/recency sorting and auto-folding of inactive teams to the Teams pane.
  - Persisted chat and channel filter pill selections across restarts.
- **Clickable secondary-org sign-in.** Clicking the amber warning icon next to a secondary/guest org in the account menu opens that tenant's foreground browser sign-in/MFA window on demand.
- **Code block language detection.** Automatically detects the language of untagged fenced code blocks.
- **Themeable Join button.** Added `join_button_bg` and `join_button_fg` overrides in `~/.config/rustyteams/theme.toml`.

### Bug Fixes
- **Token-refresh refusal banner.** Surfaced `LoginRequired` when a live token refresh is refused, and cleared the `Connecting...` banner after headless sign-in succeeds.
- **Sidebar search.** Auto-expanded collapsed sections during search, stopped forcing the currently selected chat into unrelated search results, and suppressed older-chat paging/loaders while searching.
- **Markdown code blocks.** Closed code blocks properly on a closing fence and preserved fences in markdown mode.
- **Meeting regressions reverted.** Reverted upstream calling changes (#507, #511) that caused meeting screenshare/video regressions.
- **README screenshot.** Updated `.github/app-demo.png` to show the Threads layout and right-hand Thread pane in demo mode.

## [v0.9.0-fork.1]

### Features
- **Shorter @mentions.** Settings → General → "Truncate last name in @mentions" shows only the first name.
- **Cache refresh.** Settings → General → "Cache refresh interval" (15 minutes to 24 hours; default 6 hours) and "Update cache on start" (default off).
- **Quit with `Ctrl+Q`.** Quits the whole app, including from inside text fields.
- **Read channel posts fold.** Settings → Appearance → "Auto-fold read channel posts" collapses read posts in Posts-style channels (each post can still be toggled manually).
- **One highlight color.** Settings → Appearance → "Input & unread highlight" sets the color used for the reply/channel input outline, composer focus border, and unread post markers (default: cobalt blue).
- **Custom theme file.** Optional `~/.config/rustyteams/theme.toml` overrides palette colors per shade (`--gen-theme-config` writes a commented sample; **Reload** under Settings → Appearance → "Custom theme file").

### Bug Fixes
- **Screen share after the other side stops.** Kept a real `a=mid`, port 0, and `inactive` on rejected share lines so libwebrtc does not reject the whole renegotiation when Teams re-offers a rejected share line.
- **Incoming share that goes soft and stays soft.** Logged decoded shares that drop to half resolution and re-requested the higher layer from Teams.
- **Channel links.** Opened `teams.microsoft.com` channel links directly in the app.
- **Join on a running group-chat meeting.** Showed the header Join button while a meeting is already active.
- **Late joiners and invites.** Kept participants whose roster version trails the join answer visible, and stopped ringing on invites to an already-running call.
