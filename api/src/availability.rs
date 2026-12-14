use crate::operation::Resource;
use crate::scenario::{Scenario, Supply, Team};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use time::{Date, Duration, OffsetDateTime, macros::format_description};

#[derive(Clone, Copy, Debug, PartialOrd, Ord, Eq, PartialEq, Hash)]
pub struct Day(Date);
impl Day {
    pub fn today() -> Self {
        Self((OffsetDateTime::now_utc() - Duration::hours(5)).date())
    }
    pub fn offset(self, days: i64) -> Option<Self> {
        self.0
            .checked_add(Duration::days(days))
            .filter(|d| (1900..=9999).contains(&d.year()))
            .map(Self)
    }
    pub fn distance(self, now: Self) -> i64 {
        (self.0 - now.0).whole_days()
    }
}
impl Serialize for Day {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0.to_string())
    }
}
impl<'de> Deserialize<'de> for Day {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        let date = Date::parse(&s, format_description!("[year]-[month]-[day]"))
            .map_err(serde::de::Error::custom)?;
        if date.year() < 1900 || date.to_string() != s {
            return Err(serde::de::Error::custom("invalid calendar date"));
        }
        Ok(Self(date))
    }
}

#[derive(Default, Serialize, Deserialize, Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    #[default]
    Logistics,
    Shelter,
    Tutoring,
    Companionship,
    Interpretation,
}
impl Role {
    pub fn goods(&self) -> bool {
        *self == Self::Logistics
    }
}
pub fn zero(n: &u32) -> bool {
    *n == 0
}

#[derive(Serialize, Deserialize, Copy, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    pub expires: Day,
    pub amount: u32,
}

#[derive(Serialize, Default)]
pub struct Availability {
    pub usable: u32,
    pub margin: u32,
    pub expired: u32,
    pub short_dated: u32,
    pub soon: u32,
    pub undated: u32,
    pub people: u32,
    pub hours: u32,
    pub picks: Vec<Batch>,
}
impl Team {
    pub fn valid_shift(&self) -> bool {
        if self.role.goods() {
            self.hours == 0 && (1..=1000).contains(&self.kg_per_person)
        } else {
            self.kg_per_person == 0 && (1..=12).contains(&self.hours)
        }
    }
}
impl Supply {
    pub fn valid_supply(&self) -> bool {
        if !self.role.goods() {
            return self.grams == 0
                && self.stock == 0
                && self.unit == "h"
                && self.batches.is_empty()
                && self.used_hours <= 72000;
        }
        self.used_hours == 0
            && (1..=100000).contains(&self.grams)
            && self.stock <= 10000
            && self.batches.len() <= 12
            && self.batches.iter().enumerate().all(|(i, b)| {
                (1..=10000).contains(&b.amount)
                    && !self.batches[..i]
                        .iter()
                        .any(|other| other.expires == b.expires)
            })
            && self.batches.iter().map(|b| b.amount).sum::<u32>() <= self.stock
    }
}
impl Scenario {
    pub fn available(&self, r: &Resource, i: usize, day: Day) -> Availability {
        let mut a = Availability::default();
        let role = self.supplies[i].role;
        if !role.goods() {
            for team in self.teams.iter().filter(|x| x.active && x.role == role) {
                a.people += team.people;
                a.hours += team.people * team.hours;
            }
            a.usable = a.hours.saturating_sub(r.used_hours);
            return a;
        }
        a.margin = self.margin(i);
        a.undated = r.stock;
        for b in &r.batches {
            a.undated -= b.amount;
            let days = b.expires.distance(day);
            if days < 0 {
                a.expired += b.amount
            } else if days < i64::from(a.margin) {
                a.short_dated += b.amount
            } else if days <= 7 {
                a.soon += b.amount
            }
        }
        a.usable = r.stock - a.expired - a.short_dated;
        a
    }
}
impl Resource {
    // Batches are sorted once on creation and on insertion. The undated balance is used last.
    pub fn pick(&self, day: Day, margin: u32, mut amount: u32) -> Vec<Batch> {
        let mut picks = Vec::new();
        for b in &self.batches {
            if amount == 0 {
                break;
            }
            if b.expires.distance(day) < i64::from(margin) {
                continue;
            }
            let take = amount.min(b.amount);
            picks.push(Batch { amount: take, ..*b });
            amount -= take;
        }
        picks
    }
    pub fn consume(&mut self, picks: &[Batch]) {
        for b in &mut self.batches {
            if let Some(take) = picks.iter().find(|p| p.expires == b.expires) {
                b.amount -= take.amount;
            }
        }
        self.batches.retain(|b| b.amount > 0);
    }
    pub fn add_batch(&mut self, day: Day, b: Batch) -> Result<(), u16> {
        if b.expires < day || b.amount == 0 || b.amount > 10000 - self.stock {
            return Err(422);
        }
        if let Some(entry) = self.batches.iter_mut().find(|x| x.expires == b.expires) {
            entry.amount += b.amount;
        } else if self.batches.len() < 12 {
            self.batches.push(b);
            self.batches.sort_by_key(|x| x.expires);
        } else {
            return Err(422);
        }
        self.stock += b.amount;
        Ok(())
    }
}
