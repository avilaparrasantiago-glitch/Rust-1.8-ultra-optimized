use crate::net::packets::Stack;
use fastnbt::Value;
use std::collections::{BTreeMap, HashMap};

#[derive(Default)]
pub(super) struct Tags(BTreeMap<String, Value>);
impl Tags {
    pub fn read(stack: &Stack) -> Option<Self> {
        if stack.tag.is_empty() {
            return Some(Self::default());
        }
        fastnbt::from_bytes(&stack.tag).ok().map(Self)
    }
    pub fn apply(self, stack: &mut Stack) -> Option<()> {
        stack.tag = fastnbt::to_bytes(&self.0).ok()?.into();
        Some(())
    }
    pub fn name(&self) -> Option<&str> {
        let Value::Compound(display) = self.0.get("display")? else {
            return None;
        };
        match display.get("Name")? {
            Value::String(s) => Some(s),
            _ => None,
        }
    }
    pub fn rename(&mut self, name: &str) {
        if name.trim().is_empty() {
            if let Some(Value::Compound(d)) = self.0.get_mut("display") {
                d.remove("Name");
                if d.is_empty() {
                    self.0.remove("display");
                }
            }
        } else {
            let display = self
                .0
                .entry("display".into())
                .or_insert_with(|| Value::Compound(HashMap::new()));
            if let Value::Compound(d) = display {
                d.insert("Name".into(), Value::String(name.into()));
            }
        }
    }
    pub fn penalty(&self) -> i32 {
        match self.0.get("RepairCost") {
            Some(Value::Int(n)) => (*n).max(0),
            _ => 0,
        }
    }
    pub fn set_penalty(&mut self, penalty: i32) {
        self.0.insert("RepairCost".into(), Value::Int(penalty));
    }
    pub fn unbreakable(&self) -> bool {
        matches!(self.0.get("Unbreakable"), Some(Value::Byte(v)) if *v != 0)
    }
    pub fn enchanted(&self) -> bool {
        self.0.contains_key("ench")
    }
    pub fn enchantments(&self, book: bool) -> Vec<(u8, i16)> {
        let Some(Value::List(list)) = self.0.get(if book { "StoredEnchantments" } else { "ench" })
        else {
            return Vec::new();
        };
        list.iter()
            .filter_map(|v| {
                let Value::Compound(c) = v else { return None };
                let (Value::Short(id), Value::Short(level)) = (c.get("id")?, c.get("lvl")?) else {
                    return None;
                };
                Some((u8::try_from(*id).ok()?, *level))
            })
            .collect()
    }
    pub fn set_enchants(&mut self, list: &[(u8, i16)], book: bool) {
        if list.is_empty() {
            return;
        }
        let entries = list
            .iter()
            .map(|&(id, lvl)| {
                Value::Compound(HashMap::from([
                    ("id".into(), Value::Short(id.into())),
                    ("lvl".into(), Value::Short(lvl)),
                ]))
            })
            .collect();
        self.0.insert(
            if book { "StoredEnchantments" } else { "ench" }.into(),
            Value::List(entries),
        );
    }
}
