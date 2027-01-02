//! Someone's story as a timeline, for the app's Story Wrapped picture: which mission their saves stood at, how far
//! the story was, and when. It is put together from the saves in the emulators and the Time Machine's copies, so
//! it only knows the moments a save was kept from. Nothing is ever written.

use crate::inspect::{self, SaveInfo};
use crate::time_machine::{self as time, Place};
use crate::files;

/// One moment the story moved on.
#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    /// the save's name, without a percentage
    pub name: String,
    pub percent: u32,
    /// Unix seconds
    pub when: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Story {
    /// oldest first; the percentage never goes down
    pub stops: Vec<Stop>,
    /// different saves it was made from
    pub saves: usize,
    /// different days on which one of them was saved
    pub days: usize,
}

/// A save's name without a "(37%)" at its end.
pub fn without_percent(name: &str) -> String {
    let name = name.trim();
    let cut = name.strip_suffix("%)").and_then(|n| n.rsplit_once('(')).filter(|(_, n)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ','));
    cut.map_or(name, |(n, _)| n).trim().to_string()
}

/// The longest way through these saves (oldest first) on which the story only goes forward. Of two as long, the one
/// that gets further sooner.
fn way(all: &[Stop]) -> Vec<Stop> {
    let on = |a: &Stop, b: &Stop| a.percent < b.percent || (a.percent == b.percent && a.name != b.name && !b.name.is_empty());
    // for each save: how many stops the longest way to it has, and the stop before it
    let mut best: Vec<(usize, Option<usize>)> = Vec::with_capacity(all.len());
    for (i, s) in all.iter().enumerate() {
        let before = (0..i).filter(|&j| on(&all[j], s)).max_by_key(|&j| (best[j].0, all[j].percent, std::cmp::Reverse(j)));
        best.push((before.map_or(1, |j| best[j].0 + 1), before));
    }
    let mut at = (0..all.len()).max_by_key(|&i| (best[i].0, all[i].percent, std::cmp::Reverse(i)));
    let mut out = Vec::new();
    while let Some(i) = at {
        out.push(all[i].clone());
        at = best[i].1;
    }
    out.reverse();
    out
}

impl Story {
    /// None when there aren't two moments to tell about. The same save in several emulators or copies counts once.
    /// Loading an older save doesn't turn the story back, and a save that doesn't belong to it (somebody else's 100%,
    /// or a second game) is left out: see `way`.
    pub fn of<'a>(saves: impl IntoIterator<Item = &'a SaveInfo>) -> Option<Story> {
        let mut all: Vec<Stop> = saves
            .into_iter()
            .filter(|s| s.timestamp != 0 && !files::local_day(s.timestamp).is_empty())
            .filter_map(|s| Some(Stop { name: without_percent(&s.clean_title()), percent: inspect::menu_percent(s.percent?).min(100), when: s.timestamp }))
            .collect();
        all.sort_by(|a, b| (a.when, a.percent, &a.name).cmp(&(b.when, b.percent, &b.name)));
        all.dedup();
        let saves = all.len();
        let mut days: Vec<String> = all.iter().map(|s| files::local_day(s.when)).collect();
        days.dedup();
        let days = days.len();
        let stops = way(&all);
        (stops.len() > 1).then_some(Story { stops, saves, days })
    }

    pub fn first(&self) -> &Stop {
        &self.stops[0]
    }

    pub fn last(&self) -> &Stop {
        &self.stops[self.stops.len() - 1]
    }

    /// Up to `n` stops to write down: the first, the last, and those that are furthest apart in between. A name
    /// is there once, at the moment it was first reached (the first and the last stop always stay).
    pub fn highlights(&self, n: usize) -> Vec<&Stop> {
        let (first, last) = (self.first(), self.last());
        let mut left: Vec<&Stop> = Vec::new();
        for s in &self.stops[1..self.stops.len() - 1] {
            if !s.name.is_empty() && s.name != first.name && s.name != last.name && !left.iter().any(|x| x.name == s.name) {
                left.push(s);
            }
        }
        let mut out = vec![first, last];
        while out.len() < n && !left.is_empty() {
            let gap = |s: &Stop| out.iter().map(|o| (o.percent.abs_diff(s.percent), o.when.abs_diff(s.when))).min().unwrap_or_default();
            let best = (0..left.len()).max_by_key(|&i| (gap(left[i]), std::cmp::Reverse(i))).unwrap_or(0);
            out.push(left.remove(best));
        }
        out.sort_by_key(|s| (s.when, s.percent));
        out
    }

    /// The most the story moved on one day: (percent, the day's time). A day counts from the last save before it when
    /// that one is less than a day old, or else from its own first save: what was played in a longer gap isn't one day's.
    pub fn best_day(&self) -> Option<(u32, u64)> {
        let mut best: Option<(u32, u64)> = None;
        let (mut start, mut before) = (self.first(), self.first());
        for s in &self.stops {
            if files::local_day(s.when) != files::local_day(before.when) {
                start = if s.when - before.when < 86_400 { before } else { s };
            }
            let moved = s.percent - start.percent;
            if moved > best.map_or(0, |b| b.0) {
                best = Some((moved, s.when));
            }
            before = s;
        }
        best
    }
}

/// The saves of one place, now and in all of its copies.
pub fn saves_of(place: &Place) -> Vec<SaveInfo> {
    time::now(place).into_iter().chain(time::moments(place).into_iter().flat_map(|m| m.saves)).collect()
}

/// Every place on this PC with a story to tell: its name and its saves.
pub fn everywhere() -> Vec<(String, Vec<SaveInfo>)> {
    time::places().into_iter().map(|p| (p.label(), saves_of(&p))).filter(|(_, s)| !s.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{asav::Header, inspect::Platform};

    const DAY: u64 = 86_400;
    const T0: u64 = 1_795_000_000;

    fn save(title: &str, percent: Option<f32>, when: u64) -> SaveInfo {
        SaveInfo {
            slot: "SARC0000".into(),
            title: title.into(),
            percent,
            timestamp: when,
            platform: Platform::Xbox,
            autosave: false,
            source: String::new(),
            size: 0,
            image: None,
            header: Header { version: 2, kind: 0, mode: 0, flags: 0, clear: 0, decoded: 0, timestamp: when, title: title.into(), slot: "SARC0000".into(), checksum: 0, stored: 0, checksum_ok: true },
            check: None,
            other_copies: 0,
        }
    }

    #[test]
    fn a_story_goes_forward_and_counts_each_save_once() {
        let a = save("Welcome (3%)", Some(3.0), T0);
        let b = save("Second (10%)", Some(10.0), T0 + DAY);
        let saves = [
            save("Third", Some(20.0), T0 + 3 * DAY),
            b.clone(),
            a.clone(),
            b.clone(),                                      // the same save in another copy
            save("Welcome", Some(3.0), T0 + 2 * DAY),       // an older save, loaded again
            save("No time", Some(50.0), 0),
            save("No percentage", None, T0 + 4 * DAY),
        ];
        let s = Story::of(&saves).unwrap();
        assert_eq!(s.stops.iter().map(|s| (s.name.as_str(), s.percent)).collect::<Vec<_>>(), [("Welcome", 3), ("Second", 10), ("Third", 20)]);
        assert_eq!((s.saves, s.days), (4, 4));
        assert_eq!(s.best_day(), None);
    }

    #[test]
    fn a_save_that_isnt_part_of_the_story_doesnt_hide_it() {
        let percents = |list: &[f32]| {
            let saves: Vec<SaveInfo> = list.iter().enumerate().map(|(i, &p)| save(&format!("M{i}"), Some(p), T0 + i as u64 * DAY)).collect();
            Story::of(&saves).map(|s| s.stops.iter().map(|s| s.percent).collect::<Vec<_>>())
        };
        // somebody else's save first, or in between
        assert_eq!(percents(&[63.0, 17.0, 46.0, 48.0]), Some(vec![17, 46, 48]));
        assert_eq!(percents(&[5.0, 10.0, 100.0, 15.0, 20.0]), Some(vec![5, 10, 15, 20]));
        // finished, then started again: the longer one
        assert_eq!(percents(&[10.0, 60.0, 100.0, 2.0, 4.0]), Some(vec![10, 60, 100]));
        // an older save loaded in between
        assert_eq!(percents(&[10.0, 50.0, 20.0, 55.0]), Some(vec![10, 50, 55]));
    }

    #[test]
    fn one_moment_is_no_story() {
        assert_eq!(Story::of(&[]), None);
        assert_eq!(Story::of(&[save("A", Some(5.0), T0), save("A", Some(5.0), T0 + DAY)]), None);
        assert!(Story::of(&[save("A", Some(5.0), T0), save("B", Some(5.0), T0 + DAY)]).is_some());
    }

    #[test]
    fn the_best_day_is_within_one_day() {
        // noon in UTC, so an hour later is the same day in nearly every time zone
        let noon = T0 / DAY * DAY + DAY / 2;
        let s = Story::of(&[save("A", Some(1.0), noon), save("B", Some(4.0), noon + 60), save("C", Some(30.0), noon + 5 * DAY), save("D", Some(39.0), noon + 5 * DAY + 60)]).unwrap();
        assert_eq!(s.best_day(), Some((9, noon + 5 * DAY + 60)));
        // the evening before counts, a longer gap doesn't
        let s = Story::of(&[save("A", Some(1.0), noon), save("B", Some(8.0), noon + DAY - 3600), save("C", Some(50.0), noon + 3 * DAY)]).unwrap();
        assert_eq!(s.best_day(), Some((7, noon + DAY - 3600)));
    }

    #[test]
    fn highlights_keep_both_ends_and_spread_out() {
        let saves: Vec<SaveInfo> = (0..30u64).map(|i| save(&format!("Mission {i}"), Some(i as f32 * 3.0), T0 + i * DAY)).collect();
        let s = Story::of(&saves).unwrap();
        let h = s.highlights(6);
        assert_eq!(h.len(), 6);
        assert_eq!((h[0].percent, h[5].percent), (0, 87));
        assert!(h.windows(2).all(|w| w[1].percent - w[0].percent >= 9), "{h:?}");
        // few names: no name twice, never fewer than two
        let same = Story::of(&[save("A", Some(1.0), T0), save("A", Some(2.0), T0 + DAY), save("A", Some(3.0), T0 + 2 * DAY)]).unwrap();
        assert_eq!(same.highlights(6).iter().map(|s| s.percent).collect::<Vec<_>>(), [1, 3]);
        let round = Story::of(&[save("A", Some(1.0), T0), save("B", Some(2.0), T0 + DAY), save("B", Some(3.0), T0 + 2 * DAY), save("A", Some(9.0), T0 + 3 * DAY)]).unwrap();
        assert_eq!(round.highlights(6).iter().map(|s| s.percent).collect::<Vec<_>>(), [1, 2, 9]);
    }
}
