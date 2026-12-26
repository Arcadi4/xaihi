//! Static providers for a selected roster. An edge does not imply a cast or a hit.
use crate::{PackError, xaip::Card};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Skill {
    #[serde(rename = "type")]
    kind: u8,
    #[serde(default)]
    ids: Vec<String>,
    #[serde(default)]
    facts: Vec<Facts>,
}

#[derive(Deserialize)]
struct Facts {
    mode: String,
    origin: String,
    trigger: Option<String>,
    events: Vec<Event>,
    outputs: Vec<Output>,
}

#[derive(Deserialize, Serialize, Default, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Event {
    pub event: String,
    pub state: Vec<String>,
    pub needs: Vec<String>,
    pub absent: Vec<String>,
    pub gate: String,
    pub stacks: String,
}

#[derive(Deserialize, Serialize, Clone)]
pub struct Output {
    pub event: String,
    pub state: String,
    pub seconds: Option<String>,
    pub offset: Option<usize>,
    #[serde(default)]
    pub conditional: bool,
    #[serde(default)]
    pub random: bool,
    #[serde(default)]
    pub delayed: bool,
    #[serde(default)]
    families: Vec<String>,
    #[serde(default)]
    consumes: Vec<String>,
}

#[derive(Serialize, Clone)]
pub struct Source<'a> {
    pub name: &'a str,
    pub id: &'a str,
    pub kind: u8,
    pub ids: Vec<String>,
    pub mode: String,
    pub origin: String,
}

#[derive(Serialize)]
pub struct Provider<'a> {
    pub source: Source<'a>,
    pub effect: Output,
}

#[derive(Serialize)]
pub struct Alternative<'a> {
    pub condition: Event,
    pub triggers: Vec<&'a Provider<'a>>,
    pub prerequisites: Vec<&'a Provider<'a>>,
    pub missing: Vec<String>,
}

#[derive(Serialize)]
pub struct Combo<'a> {
    pub source: Source<'a>,
    pub trigger: String,
    pub alternatives: Vec<Alternative<'a>>,
}

#[derive(Default)]
pub struct Team<'a> {
    providers: Vec<Provider<'a>>,
    combos: Vec<(Source<'a>, String, Vec<Event>)>,
    pub incomplete: Vec<&'a str>,
}

impl<'a> Team<'a> {
    pub fn select(
        cards: impl Iterator<Item = &'a Card>,
        combo_only: bool,
    ) -> Result<Self, PackError> {
        Self::from_records(
            cards.map(|c| (c, c.records.as_deref().unwrap_or("[]"))),
            combo_only,
        )
    }

    pub fn from_records(
        cards: impl Iterator<Item = (&'a Card, &'a str)>,
        combo_only: bool,
    ) -> Result<Self, PackError> {
        let mut team = Self::default();
        for (card, records) in cards {
            let skills: Vec<Skill> = serde_json::from_str(records)
                .map_err(|e| PackError::new(format!("invalid skill facts for {}: {e}", card.id)))?;
            let mut has_combo = false;
            for s in skills {
                if s.kind == 0 || (combo_only && s.kind != 3) {
                    continue;
                }
                for f in s.facts {
                    let source = Source {
                        name: &card.name,
                        id: &card.id,
                        kind: s.kind,
                        ids: s.ids.clone(),
                        mode: f.mode,
                        origin: f.origin,
                    };
                    if let Some(trigger) = f.trigger.filter(|_| s.kind == 3) {
                        has_combo = true;
                        team.combos.push((source.clone(), trigger, f.events));
                    }
                    for effect in f.outputs {
                        team.providers.push(Provider {
                            source: source.clone(),
                            effect,
                        });
                    }
                }
            }
            if !has_combo {
                team.incomplete.push(&card.name);
            }
        }
        Ok(team)
    }

    pub fn combos(&self) -> Vec<Combo<'_>> {
        self.combos
            .iter()
            .map(|(source, trigger, events)| Combo {
                source: source.clone(),
                trigger: trigger.clone(),
                alternatives: events.iter().map(|e| self.match_event(source, e)).collect(),
            })
            .collect()
    }

    fn match_event(&self, to: &Source, e: &Event) -> Alternative<'_> {
        let mut link = Alternative {
            condition: e.clone(),
            triggers: vec![],
            prerequisites: vec![],
            missing: vec![],
        };
        for p in &self.providers {
            let from = &p.source;
            // Another same-name form, the same combo, or an exclusive mode
            // cannot bootstrap this variant's combo.
            if from.name == to.name
                && (from.id != to.id
                    || from.kind == 3
                    || (!from.mode.is_empty() && !to.mode.is_empty() && from.mode != to.mode))
            {
                continue;
            }
            let effect = &p.effect;
            let supplies = |states: &[String]| states.iter().any(|s| effect.matches(s));
            if effect.event == "apply"
                && (supplies(&e.needs) || e.event == "joint" && supplies(&e.state))
            {
                link.prerequisites.push(p);
            }
            let candidate = match e.event.as_str() {
                "otherComboDamage" => from.kind == 3 && effect.event == "damage",
                "apply" | "enter" => effect.event == "apply" && supplies(&e.state),
                "consume" | "absorb" => effect.event == e.event && supplies(&e.state),
                "burst" => effect.event == "burst",
                _ => false,
            };
            if candidate {
                link.triggers.push(p);
            }
        }
        link.missing = link.missing_for(|_| true);
        link
    }
}

impl Alternative<'_> {
    /// Reuse the same condition when considering only previously scheduled inputs.
    pub fn missing_for(&self, included: impl Fn(&Provider) -> bool) -> Vec<String> {
        let mut missing = vec![];
        let e = &self.condition;
        let supplied = |state: &str| {
            self.prerequisites
                .iter()
                .any(|p| p.effect.matches(state) && included(p))
        };
        if e.event == "joint" {
            missing.extend(e.state.iter().filter(|s| !supplied(s)).cloned());
        }
        if !e.needs.is_empty() && !e.needs.iter().any(|s| supplied(s)) {
            missing.push(e.needs.join("或"));
        }
        if matches!(
            e.event.as_str(),
            "apply" | "enter" | "consume" | "absorb" | "burst" | "otherComboDamage"
        ) && !self.triggers.iter().any(|p| included(p))
        {
            missing.push("触发来源".into());
        }
        missing
    }
}

impl Output {
    fn matches(&self, state: &str) -> bool {
        self.state == state
            || self
                .families
                .iter()
                .chain(&self.consumes)
                .any(|s| s == state)
    }
}
