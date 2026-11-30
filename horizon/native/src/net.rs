//! All packets (Java `Payloads`). The server is authoritative: the client only sends intents,
//! the server checks them and answers with the new contents.
//!
//! Same channels, fields and order as the Java mod. Item stacks travel as their NBT (vanilla's
//! `ItemStack.CODEC` form in network NBT): a payload codec never sees the game, so the stack is
//! turned into NBT before encoding and back after decoding, with the host.

use mod_api::{
    Compound, Host, ItemStack, PayloadCodec, PayloadDecodeError, PayloadReader, PayloadWriter, Tag,
    payload_schema_leaf,
};

use crate::rule::RuleMode;
use crate::sorting::SortOrder;
use crate::tab::Tab;

pub const SYNC: &str = "bottomless_pockets:sync";
pub const NOTICE: &str = "bottomless_pockets:notice";
pub const ACTION: &str = "bottomless_pockets:action";
pub const VIEW: &str = "bottomless_pockets:view";
pub const RULE: &str = "bottomless_pockets:rule";

/// Vanilla's limit for a clientbound custom payload; also the bound of one stack's bytes.
const MAX_BYTES: usize = 1 << 20;
/// Most entries one sync carries.
const MAX_ENTRIES: usize = 1 << 16;
/// A rule's text: `writeUtf(text, 256)` (UTF-8 bytes of up to 256 characters).
const RULE_BYTES: usize = 3 * 256;

/// An item stack as network NBT bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackBytes(pub Vec<u8>);

impl StackBytes {
    pub fn of(host: &dyn Host, stack: &ItemStack) -> Option<Self> {
        Self::of_nbt(stack.to_nbt(host)?)
    }

    pub fn of_nbt(nbt: Compound) -> Option<Self> {
        Tag::Compound(nbt).to_network_bytes().ok().map(Self)
    }

    pub fn nbt(&self) -> Option<Compound> {
        match Tag::from_network_bytes(&self.0, None) {
            Ok((Tag::Compound(c), used)) if used == self.0.len() => Some(c),
            _ => None,
        }
    }

    pub fn stack(&self, host: &dyn Host) -> Option<ItemStack> {
        ItemStack::from_nbt(host, &self.nbt()?)
    }

    fn write(&self, out: &mut PayloadWriter) {
        out.bytes(&self.0, MAX_BYTES);
    }

    fn read(input: &mut PayloadReader<'_>) -> Result<Self, PayloadDecodeError> {
        Ok(Self(input.bytes(MAX_BYTES)?.to_vec()))
    }
}

fn read_enum<E: Copy>(
    input: &mut PayloadReader<'_>,
    values: &[E],
) -> Result<E, PayloadDecodeError> {
    let i = input.var_int()?;
    usize::try_from(i)
        .ok()
        .and_then(|i| values.get(i).copied())
        .ok_or(PayloadDecodeError::InvalidValue)
}

fn write_enum<E: PartialEq>(out: &mut PayloadWriter, values: &[E], value: &E) {
    let i = values.iter().position(|v| v == value).unwrap_or(0);
    out.var_int(i as i32);
}

/// One stored item kind: the item with count 1, the amount and its last-change counter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub stack: StackBytes,
    pub amount: i64,
    pub changed: i64,
}

/// Server → client: full contents and settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sync {
    pub entries: Vec<Entry>,
    pub mode: RuleMode,
    pub rules: Vec<String>,
    pub auto_store: bool,
    pub sort: SortOrder,
    pub reversed: bool,
    pub tab: Tab,
}

impl PayloadCodec for Sync {
    fn encode(&self, out: &mut PayloadWriter) {
        out.list(&self.entries, MAX_ENTRIES, |out, e| {
            e.stack.write(out);
            out.var_long(e.amount);
            out.var_long(e.changed);
        });
        write_enum(out, &RuleMode::VALUES, &self.mode);
        out.list(&self.rules, MAX_ENTRIES, |out, r| {
            out.str_within(r, RULE_BYTES)
        });
        out.bool(self.auto_store);
        write_enum(out, &SortOrder::VALUES, &self.sort);
        out.bool(self.reversed);
        write_enum(out, &Tab::VALUES, &self.tab);
    }

    fn decode(input: &mut PayloadReader<'_>) -> Result<Self, PayloadDecodeError> {
        let entries = input.list(MAX_ENTRIES, |input| {
            Ok(Entry {
                stack: StackBytes::read(input)?,
                amount: input.var_long()?,
                changed: input.var_long()?,
            })
        })?;
        let mode = read_enum(input, &RuleMode::VALUES)?;
        let rules = input.list(MAX_ENTRIES, |input| {
            Ok(input.str_within(RULE_BYTES)?.to_owned())
        })?;
        Ok(Self {
            entries,
            mode,
            rules,
            auto_store: input.bool()?,
            sort: read_enum(input, &SortOrder::VALUES)?,
            reversed: input.bool()?,
            tab: read_enum(input, &Tab::VALUES)?,
        })
    }

    fn schema(_: &mut Vec<std::any::TypeId>) -> u64 {
        payload_schema_leaf("bottomless_pockets:sync/1")
    }
}

/// Server → client: something was stored automatically (for the list at the bottom right).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub stack: StackBytes,
    pub count: i64,
}

impl PayloadCodec for Notice {
    fn encode(&self, out: &mut PayloadWriter) {
        self.stack.write(out);
        out.var_long(self.count);
    }

    fn decode(input: &mut PayloadReader<'_>) -> Result<Self, PayloadDecodeError> {
        Ok(Self {
            stack: StackBytes::read(input)?,
            count: input.var_long()?,
        })
    }

    fn schema(_: &mut Vec<std::any::TypeId>) -> u64 {
        payload_schema_leaf("bottomless_pockets:notice/1")
    }
}

/// What a click on the sidebar or a slot asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    TakeStack,
    TakeHalf,
    TakeToInventory,
    StoreCarried,
    StoreSlot,
    StoreMatching,
    ToggleAutoStore,
}

impl Action {
    pub const VALUES: [Action; 7] = [
        Action::TakeStack,
        Action::TakeHalf,
        Action::TakeToInventory,
        Action::StoreCarried,
        Action::StoreSlot,
        Action::StoreMatching,
        Action::ToggleAutoStore,
    ];
}

/// Client → server: an action; `key` for TAKE_*, `slot` for STORE_SLOT/STORE_MATCHING (a menu
/// slot).
///
/// Horizon only: a server's write to the cursor alone never reaches the client, so the client
/// goes through a main inventory slot (0..36, 0..9 the hotbar), whose writes do. `slot` is then
/// that slot instead of -1:
/// - TAKE_STACK/TAKE_HALF: take into that empty slot; the client picks the stack up from there
///   with a vanilla click.
/// - STORE_CARRIED: store `key`'s count (`key` with its count) of its item from that slot: the
///   cursor stack the client has put down there with a vanilla click, or the whole stack of a
///   Ctrl+click on an inventory slot. Needs no menu handle, so it works in workstations too.
///
/// -1 keeps the Java meaning (the cursor), so either side may be older.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionRequest {
    pub action: Action,
    pub key: Option<StackBytes>,
    pub slot: i32,
}

impl PayloadCodec for ActionRequest {
    fn encode(&self, out: &mut PayloadWriter) {
        write_enum(out, &Action::VALUES, &self.action);
        out.option(self.key.as_ref(), |out, k| k.write(out));
        out.var_int(self.slot);
    }

    fn decode(input: &mut PayloadReader<'_>) -> Result<Self, PayloadDecodeError> {
        Ok(Self {
            action: read_enum(input, &Action::VALUES)?,
            key: input.option(StackBytes::read)?,
            slot: input.var_int()?,
        })
    }

    fn schema(_: &mut Vec<std::any::TypeId>) -> u64 {
        payload_schema_leaf("bottomless_pockets:action/1")
    }
}

/// Client → server: sorting and tab (remembered per player).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewRequest {
    pub sort: SortOrder,
    pub reversed: bool,
    pub tab: Tab,
}

impl PayloadCodec for ViewRequest {
    fn encode(&self, out: &mut PayloadWriter) {
        write_enum(out, &SortOrder::VALUES, &self.sort);
        out.bool(self.reversed);
        write_enum(out, &Tab::VALUES, &self.tab);
    }

    fn decode(input: &mut PayloadReader<'_>) -> Result<Self, PayloadDecodeError> {
        Ok(Self {
            sort: read_enum(input, &SortOrder::VALUES)?,
            reversed: input.bool()?,
            tab: read_enum(input, &Tab::VALUES)?,
        })
    }

    fn schema(_: &mut Vec<std::any::TypeId>) -> u64 {
        payload_schema_leaf("bottomless_pockets:view/1")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleOp {
    Add,
    Remove,
    Whitelist,
    Blacklist,
}

impl RuleOp {
    pub const VALUES: [RuleOp; 4] = [
        RuleOp::Add,
        RuleOp::Remove,
        RuleOp::Whitelist,
        RuleOp::Blacklist,
    ];
}

/// Client → server: change the auto-store rules (`text` for ADD/REMOVE).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleRequest {
    pub op: RuleOp,
    pub text: String,
}

impl PayloadCodec for RuleRequest {
    fn encode(&self, out: &mut PayloadWriter) {
        write_enum(out, &RuleOp::VALUES, &self.op);
        out.str_within(&self.text, RULE_BYTES);
    }

    fn decode(input: &mut PayloadReader<'_>) -> Result<Self, PayloadDecodeError> {
        let op = read_enum(input, &RuleOp::VALUES)?;
        let text = input.str_within(RULE_BYTES)?;
        if text.chars().count() > 256 {
            return Err(PayloadDecodeError::InvalidValue);
        }
        Ok(Self {
            op,
            text: text.to_owned(),
        })
    }

    fn schema(_: &mut Vec<std::any::TypeId>) -> u64 {
        payload_schema_leaf("bottomless_pockets:rule/1")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::{decode_payload, encode_payload};

    fn round_trip<T: PayloadCodec + PartialEq + std::fmt::Debug>(value: T) {
        let bytes = encode_payload(&value, MAX_BYTES).unwrap();
        assert_eq!(decode_payload::<T>(&bytes).unwrap(), value);
    }

    fn stack_bytes() -> StackBytes {
        let mut nbt = Compound::new();
        nbt.insert("id".into(), Tag::String("minecraft:dirt".into()));
        nbt.insert("count".into(), Tag::Int(1));
        StackBytes::of_nbt(nbt).unwrap()
    }

    #[test]
    fn payloads_round_trip() {
        round_trip(Sync {
            entries: vec![Entry {
                stack: stack_bytes(),
                amount: i64::MAX,
                changed: 7,
            }],
            mode: RuleMode::Blacklist,
            rules: vec!["*_planks".into(), "!oak_planks".into()],
            auto_store: false,
            sort: SortOrder::Recent,
            reversed: true,
            tab: Tab::AutoStore,
        });
        round_trip(Notice {
            stack: stack_bytes(),
            count: 12,
        });
        for action in Action::VALUES {
            round_trip(ActionRequest {
                action,
                key: Some(stack_bytes()),
                slot: -1,
            });
        }
        round_trip(ActionRequest {
            action: Action::StoreSlot,
            key: None,
            slot: 44,
        });
        round_trip(ActionRequest {
            action: Action::TakeHalf,
            key: Some(stack_bytes()),
            slot: 35,
        });
        round_trip(ViewRequest {
            sort: SortOrder::Mod,
            reversed: false,
            tab: Tab::Books,
        });
        round_trip(RuleRequest {
            op: RuleOp::Add,
            text: "#minecraft:planks".into(),
        });
    }

    /// The Java layout: enum ordinals as VarInts, then the fields in order.
    #[test]
    fn view_request_bytes() {
        let bytes = encode_payload(
            &ViewRequest {
                sort: SortOrder::Name,
                reversed: true,
                tab: Tab::AutoStore,
            },
            64,
        )
        .unwrap();
        assert_eq!(bytes, [1, 1, 7]);
    }

    #[test]
    fn rejects_unknown_enum_values_and_long_rules() {
        assert!(decode_payload::<ViewRequest>(&[9, 0, 0]).is_err());
        let long = "a".repeat(257);
        let mut out = PayloadWriter::new(4096);
        out.var_int(0);
        out.str_within(&long, 4096);
        assert!(decode_payload::<RuleRequest>(&out.finish().unwrap()).is_err());
    }

    #[test]
    fn stack_bytes_keep_the_nbt() {
        let nbt = stack_bytes().nbt().unwrap();
        assert_eq!(
            crate::pocket_data::get(&nbt, "id"),
            Some(&Tag::String("minecraft:dirt".into()))
        );
    }
}
