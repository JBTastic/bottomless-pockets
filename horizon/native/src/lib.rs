//! Bottomless Pockets for Horizon: a 1:1 port of the Fabric mod (`java/`).
//!
//! The same sources build the native package (this folder) and the WebAssembly package
//! (`../wasm`, whose `Cargo.toml` points its library here).

// The game-independent core, a copy of `rust/core` (see `core_sync` in the tests).
#[path = "core/amount_format.rs"]
pub mod amount_format;
#[path = "core/config.rs"]
pub mod config;
#[path = "core/config_codec.rs"]
pub mod config_codec;
#[path = "core/error.rs"]
pub mod error;
#[path = "core/item.rs"]
pub mod item;
#[path = "core/jstring.rs"]
mod jstring;
#[path = "core/layout.rs"]
pub mod layout;
#[path = "core/rule.rs"]
pub mod rule;
#[path = "core/search.rs"]
pub mod search;
#[path = "core/sorting.rs"]
pub mod sorting;
#[path = "core/storage.rs"]
pub mod storage;
#[path = "core/tab.rs"]
pub mod tab;
#[path = "core/wildcard.rs"]
pub mod wildcard;

pub mod actions;
pub mod client;
pub mod commands;
pub mod config_store;
pub mod host_side;
pub mod items;
pub mod nbt_file;
pub mod net;
pub mod pocket_data;
pub mod server;

#[cfg(test)]
mod hook_tests;
#[cfg(test)]
mod tests;

use mod_api::{
    self, ClientHost, ClientPlayerLoggingOutEvent, ClientTickPostEvent, ConfigLoadingEvent,
    ConfigReloadingEvent, Flow, GuiRenderPostEvent, Hooks, HostSide, ItemPickedUpEvent,
    ItemPickedUpPartialEvent, ItemPickedUpPostEvent, KeyConflictContext, KeyRegistration,
    MenuClickedEvent, MenuClosedEvent, PayloadId, PlayerLoggedInEvent, PlayerLoggedOutEvent,
    RegisterCommandsEvent, RegisterConfigsEvent, Registrar, RegistrationContext,
    RunModCommandEvent, ScreenCharTypedPreEvent, ScreenClosingEvent, ScreenExclusionAreasEvent,
    ScreenInitPostEvent, ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent,
    ScreenMouseButtonReleasedPreEvent, ScreenMouseDraggedPreEvent, ScreenMouseScrolledPreEvent,
    ScreenRenderBackgroundEvent, ScreenRenderForegroundEvent, ScreenRenderPostEvent, ServerHost,
    ServerStoppingEvent, ServerTickEvent, ServerTickPhase,
};

pub const MOD_ID: &str = "bottomless_pockets";

#[derive(Default)]
struct Mod;

/// The screen's GUI size from a draw context.
fn gui_size(draw: &dyn mod_api::DrawContext) -> [i32; 2] {
    draw.size().map(|v| v as i32)
}

/// Registers the payloads; the handlers run on the main thread of their side.
fn register_payloads(r: &mut dyn Registrar) {
    let mut payloads = r.payload_handlers();
    // optional: players and servers without the mod still connect, the sidebar just stays hidden
    let mut v = payloads.registrar("1").optional();
    let sync = v.play_to_client_typed::<net::Sync>(PayloadId(net::SYNC.into()), client::on_sync);
    let notice =
        v.play_to_client_typed::<net::Notice>(PayloadId(net::NOTICE.into()), client::on_notice);
    let action = v.play_to_server_typed::<net::ActionRequest>(
        PayloadId(net::ACTION.into()),
        |request, cx| {
            let player = cx.player().map_err(|e| format!("{e:?}"))?;
            let host = cx.server_host().map_err(|e| format!("{e:?}"))?;
            server::handle_action(host, player, &request);
            Ok(())
        },
    );
    let view =
        v.play_to_server_typed::<net::ViewRequest>(PayloadId(net::VIEW.into()), |request, cx| {
            let player = cx.player().map_err(|e| format!("{e:?}"))?;
            let host = cx.server_host().map_err(|e| format!("{e:?}"))?;
            server::handle_view(host, player, &request);
            Ok(())
        });
    let rule =
        v.play_to_server_typed::<net::RuleRequest>(PayloadId(net::RULE.into()), |request, cx| {
            let player = cx.player().map_err(|e| format!("{e:?}"))?;
            let host = cx.server_host().map_err(|e| format!("{e:?}"))?;
            server::handle_rule(host, player, &request);
            Ok(())
        });
    let _ = server::SYNC_TX.set(sync);
    let _ = server::NOTICE_TX.set(notice);
    let _ = client::ACTION_TX.set(action);
    let _ = client::VIEW_TX.set(view);
    let _ = client::RULE_TX.set(rule);
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        register_payloads(r);
        r.register_command_argument(commands::COUNT_ARGUMENT, commands::CountArgument);
        r.register_key_mapping(
            KeyRegistration::new(client::TOGGLE_KEY, "key.keyboard.p")
                .label("key.bottomless_pockets.toggle_auto_store")
                .category("key.category.bottomless_pockets.keys")
                .context(KeyConflictContext::InGame),
        );
    }

    // ---- config ---------------------------------------------------------------------------------

    fn register_configs(&self, _host: HostSide, event: &mut RegisterConfigsEvent<'_>) {
        event.configs.push(config_store::declaration());
    }

    fn config_loading(&self, _host: HostSide, event: &mut ConfigLoadingEvent<'_>) {
        config_store::load(event.config);
    }

    fn config_reloading(&self, _host: HostSide, event: &mut ConfigReloadingEvent<'_>) {
        config_store::load(event.config);
    }

    // ---- server ---------------------------------------------------------------------------------

    fn register_commands(&self, _host: &mut dyn ServerHost, event: &mut RegisterCommandsEvent<'_>) {
        event.commands.extend(commands::usages());
    }

    fn run_mod_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut RunModCommandEvent<'_>,
    ) -> Flow {
        commands::run(host, event.source, event.command)
    }

    fn player_logged_in(&self, _host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        server::player_logged_in(event.player);
    }

    fn player_logged_out(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedOutEvent<'_>) {
        server::player_logged_out(host, event.player);
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if let ServerTickPhase::ServerTickEnd { .. } = event.phase {
            server::server_tick_end(host);
        }
    }

    fn server_stopping(&self, host: &mut dyn ServerHost, _event: &mut ServerStoppingEvent) {
        server::server_stopping(host);
    }

    fn item_picked_up(&self, host: &mut dyn ServerHost, event: &mut ItemPickedUpEvent<'_>) {
        if *event.can_pickup != mod_api::TriState::False {
            server::item_touched(host, event.player, event.item);
        }
    }

    fn item_picked_up_post(
        &self,
        host: &mut dyn ServerHost,
        event: &mut ItemPickedUpPostEvent<'_>,
    ) {
        server::item_picked_up(host, event.player, event.original, event.remaining);
    }

    fn item_picked_up_partial(
        &self,
        host: &mut dyn ServerHost,
        event: &mut ItemPickedUpPartialEvent<'_>,
    ) {
        server::item_picked_up(host, event.player, event.original, event.remaining);
    }

    fn menu_clicked(&self, host: &mut dyn ServerHost, event: &mut MenuClickedEvent) {
        server::menu_clicked(host, event.uuid, event.window, event.slot, event.mode);
    }

    fn menu_closed(&self, _host: &mut dyn ServerHost, event: &mut MenuClosedEvent) {
        server::menu_closed(event.uuid, event.window);
    }

    // ---- client ---------------------------------------------------------------------------------

    fn client_tick_post(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        client::tick(host);
    }

    fn client_player_logging_out(
        &self,
        _host: &mut dyn ClientHost,
        _event: &mut ClientPlayerLoggingOutEvent,
    ) {
        client::client().clear();
    }

    fn screen_init_post(&self, host: &dyn ClientHost, event: &mut ScreenInitPostEvent<'_>) {
        let config = config_store::get();
        let mut c = client::client();
        if client::sidebar::applies(event.screen, &config) {
            let size = c.sidebar.as_ref().map_or([0, 0], |s| s.geometry_size());
            let collapsed = c.collapsed;
            c.sidebar = Some(client::sidebar::Sidebar::new(
                event.screen,
                size,
                collapsed,
                &config,
            ));
            c.refresh(host, event.screen, None, &config);
        } else {
            c.sidebar = None;
        }
    }

    fn screen_closing(&self, _host: &dyn ClientHost, _event: &mut ScreenClosingEvent<'_>) {
        client::client().sidebar = None;
    }

    fn screen_render_background(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenRenderBackgroundEvent<'_>,
    ) {
        let config = config_store::get();
        let mut c = client::client();
        if c.sidebar.is_none() {
            return;
        }
        c.refresh(host, event.screen, Some(gui_size(event.draw)), &config);
        c.draw_background(event.draw);
    }

    fn screen_render_foreground(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenRenderForegroundEvent<'_>,
    ) {
        let mut c = client::client();
        if c.sidebar.is_some() {
            c.draw_foreground(host, event.draw, event.screen.mouse);
        }
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        let mut c = client::client();
        if c.sidebar.is_some() {
            c.draw_tooltips(host, event.draw, event.screen.mouse);
        }
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        let config = config_store::get();
        client::client().mouse_pressed(host, event.screen, event.button, event.modifiers, &config)
    }

    fn screen_mouse_button_released_pre(
        &self,
        _host: &dyn ClientHost,
        event: &mut ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> Flow {
        client::client().mouse_released(event.screen, event.button)
    }

    fn screen_mouse_dragged_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseDraggedPreEvent<'_>,
    ) -> Flow {
        client::client().mouse_dragged(host, event.screen, event.button)
    }

    fn screen_mouse_scrolled_pre(
        &self,
        _host: &dyn ClientHost,
        event: &mut ScreenMouseScrolledPreEvent<'_>,
    ) -> Flow {
        client::client().mouse_scrolled(event.screen, event.scroll[1])
    }

    fn screen_key_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenKeyPressedPreEvent<'_>,
    ) -> Flow {
        client::client().key_pressed(host, event.screen, event.key, event.modifiers)
    }

    fn screen_char_typed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenCharTypedPreEvent<'_>,
    ) -> Flow {
        client::client().char_typed(host, event.c)
    }

    fn screen_exclusion_areas(
        &self,
        _host: &dyn ClientHost,
        event: &mut ScreenExclusionAreasEvent<'_>,
    ) {
        if let Some(area) = client::client().exclusion_area() {
            event.areas.push(area);
        }
    }

    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        if event.gui_hidden {
            return;
        }
        let show = config_store::get().show_notices();
        let now = host.millis();
        client::client().notices.draw(event.batch, now, show);
    }
}
