//! `/pockets`: own infinite inventory (status, store held item, auto-store, rules; all players).
//! `/bottomlesspockets menu`: the config screen (all players; Horizon has none, so it says what to
//! use instead). `/bottomlesspockets ...`: administration (operator level 2): reload the config,
//! view and edit other players' inventories (Java `PocketCommands`).

use mod_api::text::{TextContent, TextStyle};
use mod_api::{
    Command, CommandArgumentError, CommandArgumentKind, CommandArgumentType, CommandArgumentValue,
    CommandInvocation, CommandSender, CommandSource, CommandSuggestion, Flow, Host, ItemStack,
    PlayerRef, ServerHost, Text,
};

use crate::actions;
use crate::amount_format;
use crate::config_store;
use crate::items::PocketKey;
use crate::rule::{Rule, RuleMode};
use crate::server::{self, item_name};
use crate::sorting::{self, SortEntry, SortOrder};

/// Level of `Commands.LEVEL_GAMEMASTERS`.
const GAMEMASTERS: u8 = 2;
pub const COUNT_ARGUMENT: &str = "count";

/// Every usage, as the Java mod's Brigadier tree has them; registered on each `register_commands`.
pub fn usages() -> Vec<Command> {
    let mut out: Vec<Command> = [
        "pockets",
        "pockets store",
        "pockets autostore",
        "pockets autostore on",
        "pockets autostore off",
        "pockets rules",
        "pockets rule add <rule:word>",
        "pockets rule remove <rule:word>",
        "pockets mode whitelist",
        "pockets mode blacklist",
        "bottomlesspockets menu",
    ]
    .into_iter()
    .map(Command::new)
    .collect();
    let count = format!("<count:{}:{COUNT_ARGUMENT}>", crate::MOD_ID);
    for admin in [
        "reload".to_owned(),
        "list <player:player>".to_owned(),
        "clear <player:player>".to_owned(),
        "inventory <player:player>".to_owned(),
        format!("give <player:player> <item:item> {count}"),
        format!("take <player:player> <item:item> {count}"),
    ] {
        out.push(Command::op(
            &format!("bottomlesspockets {admin}"),
            GAMEMASTERS,
        ));
    }
    out
}

/// `LongArgumentType.longArg(1)`.
pub struct CountArgument;

impl CommandArgumentType for CountArgument {
    fn kind(&self) -> CommandArgumentKind {
        CommandArgumentKind::Word
    }

    fn parse(&self, input: &str) -> Result<String, CommandArgumentError> {
        match input.parse::<i64>() {
            Ok(n) if n >= 1 => Ok(n.to_string()),
            Ok(n) => Err(CommandArgumentError::new(Text::translate(
                "argument.long.low",
                vec![Text::literal("1"), Text::literal(n.to_string())],
            ))),
            Err(_) => Err(CommandArgumentError::new(Text::translate(
                "parsing.long.invalid",
                vec![Text::literal(input)],
            ))),
        }
    }

    fn suggest(&self, _: Option<&CommandSender>, _: &str) -> Vec<CommandSuggestion> {
        Vec::new()
    }
}

fn tr(key: &str, fallback: &str, arguments: Vec<Text>) -> Text {
    Text::new(TextContent::Translatable {
        key: key.to_owned(),
        fallback: Some(fallback.to_owned()),
        arguments,
    })
}

fn lit(s: impl ToString) -> Text {
    Text::literal(s.to_string())
}

fn reply(host: &mut dyn ServerHost, text: Text) {
    let _ = host.commands().feedback(text);
}

fn fail(host: &mut dyn ServerHost, text: Text) {
    let mut style = TextStyle::default();
    style.color = Some("red".into());
    reply(host, text.with_style(style));
}

fn name_of(host: &dyn Host, player: PlayerRef) -> Text {
    Text::literal(player.name(host).unwrap_or_default())
}

/// `run_mod_command`: `Flow::Cancel` when the command was one of ours.
pub fn run(host: &mut dyn ServerHost, source: &CommandSource, command: &CommandInvocation) -> Flow {
    let lits: Vec<&str> = command.literals.iter().map(String::as_str).collect();
    match lits.first() {
        Some(&"pockets") => {}
        Some(&"bottomlesspockets") => return admin(host, &lits[1..], command, source),
        _ => return Flow::Continue,
    }
    let CommandSource::Player { player, .. } = source else {
        fail(
            host,
            Text::translate("permissions.requires.player", Vec::new()),
        );
        return Flow::Cancel;
    };
    let player = *player;
    match lits[1..] {
        [] => status(host, player),
        ["store"] => {
            let config = config_store::get();
            let n = server::with_side(host, player, |side, data| {
                actions::store_hand(side, data, &config)
            });
            reply(
                host,
                tr(
                    "command.bottomless_pockets.stored",
                    "Stored %s",
                    vec![lit(n)],
                ),
            );
        }
        ["autostore", ref rest @ ..] => {
            let value = match rest {
                ["on"] => Some(true),
                ["off"] => Some(false),
                _ => None,
            };
            let on = server::with_data(&*host, player.uuid(), |data| {
                if let Some(v) = value {
                    data.set_auto_store(v);
                }
                data.auto_store()
            });
            if value.is_some() {
                server::mark_sync(player.uuid());
            }
            reply(
                host,
                tr(
                    "command.bottomless_pockets.autostore",
                    "Auto-store: %s",
                    vec![lit(if on { "on" } else { "off" })],
                ),
            );
        }
        ["rules"] => rules(host, player),
        ["rule", op @ ("add" | "remove")] => {
            let Some(CommandArgumentValue::String(text)) = command.argument("rule") else {
                return Flow::Cancel;
            };
            if op == "add" && !Rule::is_valid(text) {
                fail(
                    host,
                    tr(
                        "command.bottomless_pockets.invalid_rule",
                        "Invalid rule: %s",
                        vec![lit(text)],
                    ),
                );
                return Flow::Cancel;
            }
            server::with_data(&*host, player.uuid(), |data| {
                if op == "add" {
                    data.add_rule(text);
                } else {
                    data.remove_rule(text);
                }
            });
            server::mark_sync(player.uuid());
            rules(host, player);
        }
        ["mode", mode @ ("whitelist" | "blacklist")] => {
            let mode = if mode == "whitelist" {
                RuleMode::Whitelist
            } else {
                RuleMode::Blacklist
            };
            server::with_data(&*host, player.uuid(), |data| data.set_mode(mode));
            server::mark_sync(player.uuid());
            rules(host, player);
        }
        _ => return Flow::Continue,
    }
    Flow::Cancel
}

fn list(host: &mut dyn ServerHost, player: PlayerRef) {
    let read: &dyn Host = &*host;
    let (count, total, top) = server::with_data(&*host, player.uuid(), |data| {
        let storage = data.storage();
        let entries: Vec<SortEntry<PocketKey>> = storage
            .keys()
            .into_iter()
            .map(|key| {
                let id = key.stack().item().id(read);
                let amount = storage.amount(&key);
                let changed = storage.changed(&key);
                SortEntry::new(key, id.clone(), id, amount, changed)
            })
            .collect();
        let top: Vec<(i64, ItemStack)> = sorting::sort(&entries, SortOrder::Amount, false)
            .into_iter()
            .take(20)
            .map(|e| (e.amount, e.value.stack().clone()))
            .collect();
        (entries.len(), storage.total(), top)
    });
    let header = tr(
        "command.bottomless_pockets.list",
        "%s: %s kinds of items, %s in total",
        vec![
            name_of(read, player),
            lit(count),
            lit(amount_format::compact(total)),
        ],
    );
    let lines: Vec<Text> = top
        .iter()
        .map(|(amount, stack)| lit(format!("  {amount} × ")).append(item_name(read, stack)))
        .collect();
    reply(host, header);
    for line in lines {
        reply(host, line);
    }
}

/// `/pockets`: the list plus auto-store and rule mode.
fn status(host: &mut dyn ServerHost, player: PlayerRef) {
    list(host, player);
    let (on, mode) = server::with_data(&*host, player.uuid(), |data| {
        (data.auto_store(), data.rules().mode)
    });
    reply(
        host,
        tr(
            "command.bottomless_pockets.status",
            "Auto-store: %s, rule mode: %s",
            vec![lit(if on { "on" } else { "off" }), lit(mode.name())],
        ),
    );
}

fn rules(host: &mut dyn ServerHost, player: PlayerRef) {
    let (mode, texts) = server::with_data(&*host, player.uuid(), |data| {
        (data.rules().mode, data.rules().texts())
    });
    reply(
        host,
        tr(
            "command.bottomless_pockets.rules",
            "Mode %s, rules: %s",
            vec![lit(mode.name()), lit(texts.join(", "))],
        ),
    );
}

/// `/bottomlesspockets ...`; `lits` without the first word.
fn admin(
    host: &mut dyn ServerHost,
    lits: &[&str],
    command: &CommandInvocation,
    source: &CommandSource,
) -> Flow {
    match lits {
        ["menu"] => {
            fail(
                host,
                tr(
                    "command.bottomless_pockets.menu_unavailable",
                    "Bottomless Pockets for Horizon has no config screen: use /pockets and /bottomlesspockets reload, list, clear, inventory, give and take, or edit config/bottomless_pockets.json",
                    Vec::new(),
                ),
            );
            return Flow::Cancel;
        }
        ["reload"] => {
            let warnings = config_store::reload(&*host);
            reply(
                host,
                tr(
                    "command.bottomless_pockets.reloaded",
                    "Bottomless Pockets config reloaded (%s warnings, see log)",
                    vec![lit(warnings.len())],
                ),
            );
            return Flow::Cancel;
        }
        ["list" | "clear" | "inventory" | "give" | "take"] => {}
        _ => return Flow::Continue,
    }
    let Some(CommandArgumentValue::Player(target)) = command.argument("player") else {
        return Flow::Cancel;
    };
    let target = *target;
    match lits {
        ["list"] => list(host, target),
        ["clear"] => {
            server::with_data(&*host, target.uuid(), |data| data.storage_mut().clear());
            server::mark_sync(target.uuid());
            let name = name_of(&*host, target);
            reply(
                host,
                tr(
                    "command.bottomless_pockets.cleared",
                    "Cleared the infinite inventory of %s",
                    vec![name],
                ),
            );
        }
        ["inventory"] => {
            let CommandSource::Player { player: admin, .. } = source else {
                fail(
                    host,
                    Text::translate("permissions.requires.player", Vec::new()),
                );
                return Flow::Cancel;
            };
            let title = tr(
                "container.bottomless_pockets.inventory_of",
                "Inventory of %s",
                vec![name_of(&*host, target)],
            );
            server::open_view(host, *admin, target, title);
        }
        [op @ ("give" | "take")] => {
            let (
                Some(CommandArgumentValue::Item(item)),
                Some(CommandArgumentValue::Custom { value, .. }),
            ) = (command.argument("item"), command.argument("count"))
            else {
                return Flow::Cancel;
            };
            let count: i64 = value.parse().unwrap_or(0);
            let key = PocketKey::of(item);
            let give = *op == "give";
            let n = server::with_data(&*host, target.uuid(), |data| {
                if give {
                    data.storage_mut().insert(key.clone(), count)
                } else {
                    data.storage_mut().extract(&key, count, i32::MAX)
                }
            });
            server::mark_sync(target.uuid());
            let read: &dyn Host = &*host;
            let args = vec![lit(n), item_name(read, item), name_of(read, target)];
            let text = if give {
                tr(
                    "command.bottomless_pockets.given",
                    "Added %s × %s for %s",
                    args,
                )
            } else {
                tr(
                    "command.bottomless_pockets.taken",
                    "Removed %s × %s from %s",
                    args,
                )
            };
            reply(host, text);
        }
        _ => {}
    }
    Flow::Cancel
}
