//! The Friends page's Active Now column: friends in server voice channels, grouped by channel.
//!
//! It reads only the voice roster the Gateway already delivers (READY, READY_SUPPLEMENTAL,
//! VOICE_STATE_UPDATE and PASSIVE_UPDATE_V2) and the retained friend list. It sends no request
//! and subscribes to nothing, so it cannot widen what this client asks Discord for.
use crate::{
	MessagingUi, design,
	icons::{self, Icon},
	profiles,
};
use client_core::{Command, State};
use egui::{RichText, vec2};
use model::Id;
use std::collections::BTreeMap;

/// Narrowest Friends page that keeps the column beside a usable list; below it the column hides.
pub(crate) const MIN_PAGE_WIDTH: f32 = 780.0;
pub(crate) const WIDTH: f32 = 330.0;
/// Cards drawn at most; a friend list has no use for a longer column.
const MAX_SPOTS: usize = 32;
/// Friends named on one card before the rest collapse into a count.
const MAX_NAMED: usize = 4;

/// One server voice channel holding at least one friend.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Spot {
	pub(crate) guild: Id,
	pub(crate) channel: Id,
	/// Friends in the channel, by display name; never the account itself.
	pub(crate) friends: Vec<Id>,
	/// Everyone the roster lists in the channel, friends included.
	pub(crate) total: usize,
}

/// Voice channels with friends in them, busiest first. Applies the same visibility rules as the
/// "In voice" badge: connected, the server and channel known, and the channel viewable.
pub(crate) fn spots(state: &State) -> Vec<Spot> {
	if !state.gateway_connected {
		return Vec::new();
	}
	let own = state.user.as_ref().map(|user| user.id);
	let mut channels: BTreeMap<Id, Spot> = BTreeMap::new();
	for entry in &state.voice.roster {
		let user = entry.participant.user;
		if Some(user) == own || state.friend(user).is_none() {
			continue;
		}
		let known = state.guild(entry.guild).is_some()
			&& state
				.channel(entry.channel)
				.is_some_and(|c| c.guild == Some(entry.guild) && c.kind == 2);
		if !known || !state.can_view(entry.channel) {
			continue;
		}
		channels
			.entry(entry.channel)
			.or_insert_with(|| Spot {
				guild: entry.guild,
				channel: entry.channel,
				friends: Vec::new(),
				total: 0,
			})
			.friends
			.push(user);
	}
	if channels.is_empty() {
		return Vec::new();
	}
	for entry in &state.voice.roster {
		if let Some(spot) = channels.get_mut(&entry.channel) {
			spot.total += 1;
		}
	}
	let mut spots: Vec<_> = channels.into_values().collect();
	for spot in &mut spots {
		spot.friends.sort_by_cached_key(|id| {
			state.friend(*id).map_or_else(String::new, |user| {
				state.user_display_name(user).to_lowercase()
			})
		});
		spot.friends.dedup();
	}
	spots.sort_by(|a, b| {
		b.friends
			.len()
			.cmp(&a.friends.len())
			.then(a.channel.cmp(&b.channel))
	});
	spots.truncate(MAX_SPOTS);
	spots
}

impl MessagingUi {
	/// Draws the column inside its panel: heading, then one card per channel or the empty state.
	pub(super) fn active_now_panel(
		&mut self,
		ui: &mut egui::Ui,
		state: &mut State,
		commands: &mut Vec<Command>,
	) {
		let colors = design::palette(ui);
		let language = self.language;
		ui.label(
			design::semibold(ui, language.text("friends-active-now"), 20.0)
				.color(colors.text_strong),
		);
		ui.add_space(12.0);
		let spots = spots(state);
		if spots.is_empty() {
			design::empty_state(
				ui,
				Icon::Speaker,
				&language.text("friends-active-now-empty"),
				&language.text("friends-active-now-empty-detail"),
			);
			return;
		}
		let session_block = self.calls_unavailable(state);
		let mut join = None;
		self.scroll
			.attach(
				ui,
				"friends-active-now",
				egui::ScrollArea::vertical().auto_shrink([false, false]),
			)
			.show(ui, |ui| {
				ui.spacing_mut().item_spacing.y = 10.0;
				for spot in &spots {
					let Some(guild) = state.guild(spot.guild) else {
						continue;
					};
					let Some(channel) = state.channel(spot.channel) else {
						continue;
					};
					let place = crate::i18n::translate_args(
						"friends-active-now-place",
						&[("channel", &channel.name), ("server", &guild.name)],
					);
					let blocked = profiles::join_blocked(state, spot.channel, session_block);
					ui.push_id(spot.channel.0, |ui| {
						let fill = design::mix(colors.base, colors.text, 0.04);
						egui::Frame::new()
							.fill(fill)
							.corner_radius(8)
							.inner_margin(12)
							.show(ui, |ui| {
								ui.set_width(ui.available_width());
								ui.spacing_mut().item_spacing.y = 4.0;
								ui.horizontal(|ui| {
									ui.spacing_mut().item_spacing.x = 6.0;
									icons::inline(ui, Icon::Speaker, 14.0, colors.positive);
									ui.add(
										egui::Label::new(
											design::semibold(ui, &place, 13.0)
												.color(colors.text_strong),
										)
										.truncate()
										.selectable(false),
									)
									.on_hover_text(&place);
								});
								ui.add_space(4.0);
								for id in spot.friends.iter().take(MAX_NAMED) {
									let Some(user) = state.friend(*id) else {
										continue;
									};
									self.friend_line(ui, state, user);
								}
								if spot.friends.len() > MAX_NAMED {
									ui.label(
										RichText::new(crate::i18n::translate_args(
											"friends-active-now-more",
											&[(
												"count",
												&(spot.friends.len() - MAX_NAMED).to_string(),
											)],
										))
										.size(12.0)
										.color(colors.muted),
									);
								}
								ui.add_space(6.0);
								let mut button = ui
									.add_enabled_ui(blocked.is_none(), |ui| {
										design::button(
											ui,
											&language.text("friends-active-now-join"),
											design::ButtonKind::Primary,
										)
									})
									.inner;
								if let Some(reason) = &blocked {
									button = button.on_disabled_hover_text(reason);
								}
								if button.clicked() {
									join = Some((spot.guild, spot.channel));
								}
							});
					});
				}
			});
		if let Some((guild, channel)) = join
			&& let Err(reason) = self.join_from_profile(state, guild, channel, commands)
		{
			self.toasts.push(design::Level::Error, reason);
		}
	}

	/// One friend on a card: avatar and name, opening their profile like any other person row.
	fn friend_line(&mut self, ui: &mut egui::Ui, state: &State, user: &model::User) {
		let colors = design::palette(ui);
		const HEIGHT: f32 = 32.0;
		let (rect, response) =
			ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), egui::Sense::click());
		let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
		let name = state.user_display_name(user);
		response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
		if response.hovered() || response.has_focus() {
			ui.painter()
				.rect_filled(rect, 6, design::row_highlight(ui, colors.hover, 1.0));
		}
		let avatar = egui::Rect::from_min_size(
			egui::pos2(rect.left() + 2.0, rect.center().y - 12.0),
			vec2(24.0, 24.0),
		);
		self.avatars.show_plain(
			&mut ui.new_child(egui::UiBuilder::new().max_rect(avatar)),
			user,
			24.0,
			state.demo,
		);
		let mut text = ui.new_child(
			egui::UiBuilder::new()
				.max_rect(egui::Rect::from_min_max(
					egui::pos2(avatar.right() + 8.0, rect.top()),
					rect.max,
				))
				.layout(egui::Layout::left_to_right(egui::Align::Center)),
		);
		text.add(
			egui::Label::new(RichText::new(name).size(14.0).color(colors.text_strong))
				.truncate()
				.selectable(false),
		);
		self.profile.person_click(ui, &response, None, user);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use client_core::voice::{Participant, RosterEntry};

	fn entry(user: u64, channel: u64) -> RosterEntry {
		RosterEntry {
			guild: Id(10),
			channel: Id(channel),
			participant: Participant {
				user: Id(user),
				muted: false,
				deafened: false,
				server_muted: false,
				server_deafened: false,
				video: false,
				streaming: false,
			},
			member: None,
		}
	}

	fn state() -> State {
		let mut state = test_support::friends_demo_state();
		state.gateway_connected = true;
		state.voice.roster.clear();
		state
	}

	#[test]
	fn groups_only_friends_by_channel_and_counts_everyone() {
		let mut state = state();
		// 1001 (Robin) and 1002 (Casey) are friends, listed by name; 5000 is a stranger and
		// Id(1) is the account itself.
		state.voice.roster = vec![
			entry(1001, 25),
			entry(1002, 25),
			entry(5000, 25),
			entry(1, 25),
		];
		let spots = spots(&state);
		assert_eq!(
			spots,
			vec![Spot {
				guild: Id(10),
				channel: Id(25),
				friends: vec![Id(1002), Id(1001)],
				total: 4,
			}]
		);
	}

	#[test]
	fn hides_channels_the_session_cannot_show() {
		let mut state = state();
		state.voice.roster = vec![entry(1001, 25)];
		assert_eq!(spots(&state).len(), 1);
		// A channel that is not a known server voice channel, a lost connection, and a friend
		// who has since been removed all drop out rather than leaving a card behind.
		state.voice.roster.push(entry(1002, 9999));
		assert_eq!(spots(&state).len(), 1);
		state.gateway_connected = false;
		assert!(spots(&state).is_empty());
		state.gateway_connected = true;
		state.voice.roster = vec![entry(5000, 25)];
		assert!(spots(&state).is_empty());
	}

	fn page_text(width: f32, state: &mut State) -> Vec<String> {
		let mut view = MessagingUi::default();
		let ctx = egui::Context::default();
		// The first frame only measures, so read the second.
		let mut texts = Vec::new();
		for _ in 0..2 {
			let output = ctx.run_ui(
				egui::RawInput {
					screen_rect: Some(egui::Rect::from_min_size(
						egui::Pos2::ZERO,
						vec2(width, 700.0),
					)),
					..Default::default()
				},
				|ui| view.friends_page(ui, state, &mut vec![]),
			);
			texts = output
				.shapes
				.iter()
				.filter_map(|shape| match &shape.shape {
					egui::Shape::Text(text) => {
						Some(text.galley.text().replace(['\u{2068}', '\u{2069}'], ""))
					}
					_ => None,
				})
				.collect();
			output.drop_without_applying_deltas();
		}
		texts
	}

	#[test]
	fn column_shows_cards_beside_a_wide_page_and_hides_on_a_narrow_one() {
		// The fixture's own roster: three friends in one room, one in another server.
		let mut state = test_support::friends_demo_state();
		let wide = page_text(MIN_PAGE_WIDTH + 200.0, &mut state);
		assert!(wide.iter().any(|t| t == "Active Now"));
		assert!(wide.iter().any(|t| t == "hangout in Synthetic workspace"));
		assert!(wide.iter().any(|t| t == "Raid night in North lab"));
		let narrow = page_text(MIN_PAGE_WIDTH - 200.0, &mut state);
		assert!(!narrow.iter().any(|t| t == "Active Now"));
		// With nobody in voice the wide page keeps the column and says so.
		state.voice.roster.clear();
		let empty = page_text(MIN_PAGE_WIDTH + 200.0, &mut state);
		assert!(empty.iter().any(|t| t == "Active Now"));
		assert!(empty.iter().any(|t| t == "It’s quiet for now…"));
		assert!(!empty.iter().any(|t| t == "Join voice"));
	}
}
