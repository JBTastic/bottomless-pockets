//! The mod's hooks driven the way the game drives them: `dispatch_<hook>` against `FakeHost`.

use mod_api::testing::{FakeHost, with_mods};
use mod_api::{
    CommandArgument, CommandArgumentValue, CommandInvocation, CommandSource, ConfigFile,
    ConfigKind, DimensionKey, HostSide, ItemStack, ModEntry, PermissionLevel, ServerHost, Text,
    dispatch_config_loading, dispatch_register_commands, dispatch_register_configs,
    dispatch_run_mod_command,
};

use mod_api::prelude::PlayersHost;

use crate::config::PocketsConfig;
use crate::server::{self, test_files};
use crate::{Mod, config_store};

fn mods() -> mod_api::Mods {
    vec![ModEntry::new(crate::MOD_ID, Box::new(Mod))].into()
}

/// Feedback lines as plain text (translatable lines with their fallback filled in).
fn plain(text: &Text) -> String {
    use mod_api::text::TextContent;
    let mut out = match &text.content {
        TextContent::Literal(s) => s.clone(),
        TextContent::Translatable {
            key,
            fallback,
            arguments,
        } => {
            let mut s = fallback.clone().unwrap_or_else(|| key.clone());
            for a in arguments {
                s = s.replacen("%s", &plain(a), 1);
            }
            s
        }
        other => format!("{other:?}"),
    };
    for child in &text.children {
        out.push_str(&plain(child));
    }
    out
}

fn command(
    host: &mut FakeHost,
    source: &CommandSource,
    literals: &[&str],
    arguments: Vec<CommandArgument>,
) -> bool {
    host.commands.feedback.clear();
    let invocation = CommandInvocation::new(
        literals.iter().map(|s| s.to_string()).collect(),
        arguments,
        DimensionKey::OVERWORLD,
        [0.0; 3],
    );
    let mut cancelled = false;
    with_mods(mods(), || {
        dispatch_run_mod_command(host, source, &invocation, &mut cancelled);
    });
    cancelled
}

fn feedback(host: &FakeHost) -> Vec<String> {
    host.commands.feedback.iter().map(plain).collect()
}

fn player_source(host: &mut FakeHost, uuid: u128) -> CommandSource {
    host.join(uuid, uuid as u32);
    let player = host.player(uuid).expect("joined");
    CommandSource::Player {
        player,
        permission: PermissionLevel::All,
    }
}

#[test]
fn registers_every_pockets_usage() {
    let mut host = FakeHost::new();
    let mut usages = Vec::new();
    with_mods(mods(), || {
        dispatch_register_commands(&mut host, &mut usages)
    });
    let texts: Vec<&str> = usages.iter().map(|c| c.usage.as_str()).collect();
    for expected in [
        "pockets",
        "pockets store",
        "pockets autostore on",
        "pockets rule add <rule:word>",
        "pockets mode blacklist",
        "pockets admin <player:player> give <item:item> <count:bottomless_pockets:count>",
    ] {
        assert!(texts.contains(&expected), "{expected} missing in {texts:?}");
    }
    for c in &usages {
        let admin = c.usage.starts_with("pockets admin");
        assert_eq!(c.level, if admin { 2 } else { 0 }, "{}", c.usage);
    }
}

#[test]
fn rule_mode_and_autostore_commands() {
    test_files::install();
    let mut host = FakeHost::new();
    let uuid = 0x1111;
    let source = player_source(&mut host, uuid);
    let word = |s: &str| {
        vec![CommandArgument::new(
            "rule".into(),
            CommandArgumentValue::String(s.into()),
        )]
    };

    assert!(command(
        &mut host,
        &source,
        &["pockets", "rule", "add"],
        word("*_planks")
    ));
    assert_eq!(feedback(&host), ["Mode WHITELIST, rules: *_planks"]);
    assert!(command(
        &mut host,
        &source,
        &["pockets", "rule", "add"],
        word("$nope")
    ));
    assert_eq!(feedback(&host), ["Invalid rule: $nope"]);
    assert!(command(
        &mut host,
        &source,
        &["pockets", "mode", "blacklist"],
        Vec::new()
    ));
    assert_eq!(feedback(&host), ["Mode BLACKLIST, rules: *_planks"]);
    assert!(command(
        &mut host,
        &source,
        &["pockets", "rule", "remove"],
        word("*_planks")
    ));
    assert_eq!(feedback(&host), ["Mode BLACKLIST, rules: "]);
    assert!(command(
        &mut host,
        &source,
        &["pockets", "autostore", "off"],
        Vec::new()
    ));
    assert_eq!(feedback(&host), ["Auto-store: off"]);
    assert!(command(
        &mut host,
        &source,
        &["pockets", "autostore"],
        Vec::new()
    ));
    assert_eq!(feedback(&host), ["Auto-store: off"]);
    assert!(
        !command(&mut host, &source, &["give"], Vec::new()),
        "not ours"
    );
}

#[test]
fn store_command_puts_the_main_hand_away_and_list_shows_it() {
    test_files::install();
    let mut host = FakeHost::new();
    let dirt = mod_api::Identifier::parse("minecraft:dirt").unwrap();
    host.registries.resolve_items([dirt.clone()]).unwrap();
    let key = mod_api::prelude::ItemsHost::item_key(&host, &dirt).unwrap();
    let uuid = 0x2222;
    let source = player_source(&mut host, uuid);
    let p = host.players.get_mut(uuid).unwrap();
    p.slots.insert(0, ItemStack::new(key, 30).unwrap());
    p.selected_slot = 0;

    assert!(command(
        &mut host,
        &source,
        &["pockets", "store"],
        Vec::new()
    ));
    assert_eq!(feedback(&host), ["Stored 30"]);
    assert!(!host.players.get_mut(uuid).unwrap().slots.contains_key(&0));

    assert!(command(&mut host, &source, &["pockets"], Vec::new()));
    let lines = feedback(&host);
    assert!(
        lines[0].ends_with(": 1 kinds of items, 30 in total"),
        "{lines:?}"
    );
    assert_eq!(lines[1], "  30 × minecraft:dirt");
}

#[test]
fn admin_give_take_and_clear() {
    test_files::install();
    let mut host = FakeHost::new();
    let dirt = mod_api::Identifier::parse("minecraft:dirt").unwrap();
    host.registries.resolve_items([dirt.clone()]).unwrap();
    let key = mod_api::prelude::ItemsHost::item_key(&host, &dirt).unwrap();
    let admin = player_source(&mut host, 0x3333);
    let target_uuid = 0x4444;
    host.join(target_uuid, 0x4444);
    let target = host.player(target_uuid).unwrap();
    let args = |n: &str| {
        vec![
            CommandArgument::new("player".into(), CommandArgumentValue::Player(target)),
            CommandArgument::new(
                "item".into(),
                CommandArgumentValue::Item(ItemStack::new(key, 1).unwrap()),
            ),
            CommandArgument::new(
                "count".into(),
                CommandArgumentValue::Custom {
                    kind: "bottomless_pockets:count".into(),
                    value: n.into(),
                },
            ),
        ]
    };
    assert!(command(
        &mut host,
        &admin,
        &["pockets", "admin", "give"],
        args("5000000000")
    ));
    assert!(feedback(&host)[0].starts_with("Added 5000000000 × minecraft:dirt for "));
    assert!(command(
        &mut host,
        &admin,
        &["pockets", "admin", "take"],
        args("64")
    ));
    assert!(feedback(&host)[0].starts_with("Removed 64 × "));
    let amount = server::with_data(&host, target_uuid, |d| d.storage().total());
    assert_eq!(amount, 5_000_000_000 - 64);
    let player = vec![CommandArgument::new(
        "player".into(),
        CommandArgumentValue::Player(target),
    )];
    assert!(command(
        &mut host,
        &admin,
        &["pockets", "admin", "clear"],
        player
    ));
    assert!(feedback(&host)[0].starts_with("Cleared the infinite inventory of "));
    assert_eq!(
        server::with_data(&host, target_uuid, |d| d.storage().total()),
        0
    );
}

#[test]
fn logout_saves_and_login_loads_the_same_data() {
    let files = test_files::install();
    let mut host = FakeHost::new();
    let uuid = 0x5555;
    let source = player_source(&mut host, uuid);
    let word = vec![CommandArgument::new(
        "rule".into(),
        CommandArgumentValue::String("#planks".into()),
    )];
    command(&mut host, &source, &["pockets", "rule", "add"], word);
    server::player_logged_out(&mut host, uuid);
    assert!(!server::pockets().is_loaded(uuid));
    let bytes = files
        .0
        .borrow()
        .get(&uuid)
        .cloned()
        .expect("saved on logout");
    assert_eq!(&bytes[..2], [0x1f, 0x8b], "gzip like NbtIo.writeCompressed");
    let rules = server::with_data(&host, uuid, |d| d.rules().texts());
    assert_eq!(rules, ["#planks"]);
}

#[test]
fn count_argument_is_a_long_of_at_least_one() {
    use mod_api::CommandArgumentType;
    let c = crate::commands::CountArgument;
    assert_eq!(c.parse("1").unwrap(), "1");
    assert_eq!(
        c.parse("9223372036854775807").unwrap(),
        "9223372036854775807"
    );
    assert!(c.parse("0").is_err());
    assert!(c.parse("-3").is_err());
    assert!(c.parse("lots").is_err());
}

#[test]
fn config_file_is_declared_and_loaded() {
    let mut host = FakeHost::new();
    let mut configs = Vec::new();
    with_mods(mods(), || {
        dispatch_register_configs(HostSide::Server(&mut host), &mut configs)
    });
    assert_eq!(configs.len(), 1);
    assert_eq!(configs[0].file, "bottomless_pockets.json");
    assert_eq!(configs[0].kind, ConfigKind::Common);
    assert_eq!(
        crate::config_codec::parse(&configs[0].default).config,
        PocketsConfig::DEFAULT
    );

    let make = |mod_id: &str, text: &str| -> ConfigFile {
        mod_api::__private::built::ConfigFile {
            mod_id: mod_id.into(),
            kind: ConfigKind::Common,
            file: "bottomless_pockets.json".into(),
            text: text.into(),
        }
        .into()
    };
    let text =
        // no limits here: other tests share the config
        r##"{"showNotices": false, "blacklist": ["#minecraft:shulker_boxes", "$bad"]}"##;
    let file = make(crate::MOD_ID, text);
    let warnings = config_store::load(&file).expect("our file");
    assert_eq!(warnings.len(), 1);
    assert!(!config_store::get().show_notices());
    assert_eq!(
        config_store::get().blacklist(),
        ["#minecraft:shulker_boxes"]
    );
    let other = make("other", text);
    assert!(config_store::load(&other).is_none());
    with_mods(mods(), || {
        dispatch_config_loading(HostSide::Server(&mut host), &file)
    });
    config_store::set(PocketsConfig::DEFAULT);
}

#[test]
fn server_tick_runs_without_players() {
    let mut host = FakeHost::new();
    let host: &mut dyn ServerHost = &mut host;
    server::server_tick_end(host);
}
