//! Selección de la ventana de análisis.
//!
//! La ventana `auto` termina en el último commit (no en hoy), cubre 12 meses,
//! se amplía hasta un mínimo de commits y se limita a un máximo.

use serde::Serialize;

use crate::history::Commit;
use crate::time::SECONDS_PER_DAY;

/// «12 meses» son 365 días: una constante que no depende del calendario.
pub const TWELVE_MONTHS_SECONDS: i64 = 365 * SECONDS_PER_DAY;

/// Mínimo de commits de la ventana `auto`.
pub const DEFAULT_MIN_COMMITS: usize = 100;

/// Máximo de commits de la ventana.
pub const DEFAULT_MAX_COMMITS: usize = 5000;

/// Cómo se pide la ventana.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowRequest {
    Auto,
    /// Intervalo indicado por el usuario, en instantes Unix inclusivos.
    Range {
        since: Option<i64>,
        until: Option<i64>,
    },
}

/// Parámetros de la selección.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowParams {
    pub request: WindowRequest,
    pub min_commits: usize,
    pub max_commits: usize,
}

impl Default for WindowParams {
    fn default() -> Self {
        Self {
            request: WindowRequest::Auto,
            min_commits: DEFAULT_MIN_COMMITS,
            max_commits: DEFAULT_MAX_COMMITS,
        }
    }
}

/// Por qué la ventana tiene estos límites.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum WindowReason {
    #[serde(rename = "last_12_months")]
    Last12Months,
    #[serde(rename = "extended_to_min_commits")]
    ExtendedToMinCommits,
    #[serde(rename = "whole_history")]
    WholeHistory,
    #[serde(rename = "capped_at_max_commits")]
    CappedAtMaxCommits,
    #[serde(rename = "user_range")]
    UserRange,
}

impl WindowReason {
    /// Nombre con el que el motivo se escribe en el informe.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Last12Months => "last_12_months",
            Self::ExtendedToMinCommits => "extended_to_min_commits",
            Self::WholeHistory => "whole_history",
            Self::CappedAtMaxCommits => "capped_at_max_commits",
            Self::UserRange => "user_range",
        }
    }
}

/// Ventana elegida, en instantes Unix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub since: i64,
    pub until: i64,
    pub reason: WindowReason,
}

/// Elige la ventana y los commits que contiene, del más reciente al más antiguo
/// (con el id como desempate). Devuelve `None` si no hay ningún commit.
pub fn select_window<'a>(
    commits: &'a [Commit],
    params: &WindowParams,
) -> Option<(Window, Vec<&'a Commit>)> {
    let mut sorted: Vec<&Commit> = commits.iter().collect();
    sorted.sort_by(|a, b| b.time.cmp(&a.time).then_with(|| a.id.cmp(&b.id)));
    let newest = sorted.first()?.time;

    Some(match params.request {
        WindowRequest::Auto => auto_window(sorted, newest, params),
        WindowRequest::Range { since, until } => range_window(sorted, newest, since, until, params),
    })
}

fn auto_window<'a>(
    mut sorted: Vec<&'a Commit>,
    newest: i64,
    params: &WindowParams,
) -> (Window, Vec<&'a Commit>) {
    let max = params.max_commits;
    let min = params.min_commits.min(max);
    let start_of_year = newest.saturating_sub(TWELVE_MONTHS_SECONDS);
    let in_last_year = sorted.partition_point(|commit| commit.time >= start_of_year);

    let (since, reason, count) = if in_last_year > max {
        (
            oldest_of(&sorted, max),
            WindowReason::CappedAtMaxCommits,
            max,
        )
    } else if in_last_year >= min {
        (start_of_year, WindowReason::Last12Months, in_last_year)
    } else if sorted.len() >= min {
        (
            oldest_of(&sorted, min),
            WindowReason::ExtendedToMinCommits,
            min,
        )
    } else {
        (
            oldest_of(&sorted, sorted.len()),
            WindowReason::WholeHistory,
            sorted.len(),
        )
    };
    sorted.truncate(count);
    (
        Window {
            since,
            until: newest,
            reason,
        },
        sorted,
    )
}

fn range_window<'a>(
    sorted: Vec<&'a Commit>,
    newest: i64,
    since: Option<i64>,
    until: Option<i64>,
    params: &WindowParams,
) -> (Window, Vec<&'a Commit>) {
    let until = until.unwrap_or(newest);
    let since = since.unwrap_or(until.saturating_sub(TWELVE_MONTHS_SECONDS));
    let mut inside: Vec<&Commit> = sorted
        .into_iter()
        .filter(|commit| commit.time >= since && commit.time <= until)
        .collect();

    if inside.len() > params.max_commits {
        inside.truncate(params.max_commits);
        let window = Window {
            since: oldest_of(&inside, inside.len()),
            until,
            reason: WindowReason::CappedAtMaxCommits,
        };
        return (window, inside);
    }
    let window = Window {
        since,
        until,
        reason: WindowReason::UserRange,
    };
    (window, inside)
}

/// Tiempo del commit en la posición `count` (contando desde 1) de una lista
/// ordenada de más reciente a más antiguo.
fn oldest_of(sorted: &[&Commit], count: usize) -> i64 {
    count
        .checked_sub(1)
        .and_then(|index| sorted.get(index))
        .map_or(0, |commit| commit.time)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::Author;
    use proptest::prelude::*;

    const DAY: i64 = SECONDS_PER_DAY;
    const NOW: i64 = 1_800_000_000;

    fn commit(id: usize, time: i64) -> Commit {
        Commit {
            id: format!("{id:05}"),
            time,
            author: Author {
                name: "Ana".to_string(),
                email: "ana@example.com".to_string(),
            },
            files_changed: 1,
            changes: Vec::new(),
        }
    }

    /// `count` commits repartidos uniformemente entre `newest` y `newest - span`.
    fn spread(first_id: usize, count: usize, newest: i64, span: i64) -> Vec<Commit> {
        let step = span / count.max(1) as i64;
        (0..count)
            .map(|index| commit(first_id + index, newest - step * index as i64))
            .collect()
    }

    fn auto(commits: &[Commit]) -> (Window, Vec<&Commit>) {
        select_window(commits, &WindowParams::default()).unwrap()
    }

    #[test]
    fn req_06_auto_in_a_live_repository_ends_at_the_last_commit_and_covers_12_months() {
        let mut commits = spread(0, 150, NOW, 300 * DAY);
        commits.extend(spread(1000, 10, NOW - 700 * DAY, 100 * DAY));
        let (window, used) = auto(&commits);
        assert_eq!(window.until, NOW);
        assert_eq!(window.since, NOW - 365 * DAY);
        assert_eq!(window.reason, WindowReason::Last12Months);
        assert_eq!(used.len(), 150);
    }

    #[test]
    fn req_06_auto_in_a_dormant_repository_ends_at_the_last_commit_not_at_today() {
        let three_years_ago = NOW - 3 * 365 * DAY;
        let commits = spread(0, 40, three_years_ago, 200 * DAY);
        let (window, used) = auto(&commits);
        assert_eq!(window.until, three_years_ago);
        assert_eq!(used.len(), 40);
        assert_eq!(window.reason, WindowReason::WholeHistory);
        assert_eq!(window.since, three_years_ago - 195 * DAY);
    }

    #[test]
    fn req_06_the_12_month_boundary_is_inclusive() {
        let mut commits = spread(0, 100, NOW, 100 * DAY);
        commits.push(commit(500, NOW - 365 * DAY));
        commits.push(commit(501, NOW - 365 * DAY - 1));
        let (window, used) = auto(&commits);
        assert_eq!(window.reason, WindowReason::Last12Months);
        assert_eq!(used.len(), 101);
        assert!(used.iter().any(|c| c.id == "00500"));
        assert!(used.iter().all(|c| c.id != "00501"));
    }

    #[test]
    fn req_06_auto_extends_to_the_minimum_when_the_last_year_has_too_few_commits() {
        let mut commits = spread(0, 30, NOW, 300 * DAY);
        commits.extend(spread(1000, 120, NOW - 400 * DAY, 400 * DAY));
        let (window, used) = auto(&commits);
        assert_eq!(window.reason, WindowReason::ExtendedToMinCommits);
        assert_eq!(used.len(), 100);
        assert_eq!(window.since, used.last().unwrap().time);
        assert!(window.since < NOW - 365 * DAY);
    }

    #[test]
    fn req_06_the_minimum_is_met_exactly_at_100_but_not_at_99() {
        let exactly = spread(0, 100, NOW, 100 * DAY);
        assert_eq!(auto(&exactly).0.reason, WindowReason::Last12Months);

        let mut short = spread(0, 99, NOW, 99 * DAY);
        short.push(commit(999, NOW - 500 * DAY));
        let (window, used) = auto(&short);
        assert_eq!(
            (window.reason, used.len()),
            (WindowReason::ExtendedToMinCommits, 100)
        );

        let few = spread(0, 99, NOW, 99 * DAY);
        let (window, used) = auto(&few);
        assert_eq!(
            (window.reason, used.len()),
            (WindowReason::WholeHistory, 99)
        );
    }

    #[test]
    fn req_06_auto_caps_the_commits_and_starts_at_the_oldest_kept() {
        let commits = spread(0, 6000, NOW, 300 * DAY);
        let (window, used) = auto(&commits);
        assert_eq!(window.reason, WindowReason::CappedAtMaxCommits);
        assert_eq!(used.len(), 5000);
        assert_eq!(window.since, used[4999].time);
        assert_eq!(used[0].time, NOW);

        let params = WindowParams {
            max_commits: 200,
            ..WindowParams::default()
        };
        let (_, used) = select_window(&commits, &params).unwrap();
        assert_eq!(used.len(), 200);
    }

    #[test]
    fn req_06_reasons_have_the_published_names() {
        assert_eq!(WindowReason::Last12Months.as_str(), "last_12_months");
        assert_eq!(
            WindowReason::ExtendedToMinCommits.as_str(),
            "extended_to_min_commits"
        );
        assert_eq!(WindowReason::WholeHistory.as_str(), "whole_history");
        assert_eq!(
            WindowReason::CappedAtMaxCommits.as_str(),
            "capped_at_max_commits"
        );
        assert_eq!(WindowReason::UserRange.as_str(), "user_range");
    }

    #[test]
    fn req_06_exactly_the_maximum_in_the_last_year_is_not_a_cap() {
        let commits = spread(0, 10, NOW, 100 * DAY);
        let params = WindowParams {
            max_commits: 10,
            ..WindowParams::default()
        };
        let (window, used) = select_window(&commits, &params).unwrap();
        assert_eq!(
            (window.reason, used.len()),
            (WindowReason::Last12Months, 10)
        );
        assert_eq!(window.since, NOW - 365 * DAY);

        let one_more = spread(0, 11, NOW, 100 * DAY);
        let (window, used) = select_window(&one_more, &params).unwrap();
        assert_eq!(
            (window.reason, used.len()),
            (WindowReason::CappedAtMaxCommits, 10)
        );
    }

    #[test]
    fn req_06_exactly_the_maximum_inside_a_user_range_is_not_a_cap() {
        let commits = spread(0, 10, 10_000, 1000);
        let range = |max_commits| WindowParams {
            request: WindowRequest::Range {
                since: Some(0),
                until: None,
            },
            max_commits,
            ..WindowParams::default()
        };
        let (window, used) = select_window(&commits, &range(10)).unwrap();
        assert_eq!(
            (window.reason, used.len(), window.since),
            (WindowReason::UserRange, 10, 0)
        );
        let (window, used) = select_window(&commits, &range(9)).unwrap();
        assert_eq!(
            (window.reason, used.len()),
            (WindowReason::CappedAtMaxCommits, 9)
        );
    }

    #[test]
    fn rnf_04_extreme_commit_times_do_not_overflow_the_window() {
        for time in [i64::MIN, i64::MAX, 0] {
            let commits = [commit(1, time)];
            let (window, used) = select_window(&commits, &WindowParams::default()).unwrap();
            assert_eq!((window.until, used.len()), (time, 1));
            let params = WindowParams {
                request: WindowRequest::Range {
                    since: None,
                    until: None,
                },
                ..WindowParams::default()
            };
            let (window, _) = select_window(&commits, &params).unwrap();
            assert_eq!(window.until, time);
            assert!(window.since <= window.until);
        }
    }

    #[test]
    fn req_06_a_single_commit_is_a_whole_history_window_of_zero_width() {
        let commits = [commit(1, NOW)];
        let (window, used) = auto(&commits);
        assert_eq!(
            window,
            Window {
                since: NOW,
                until: NOW,
                reason: WindowReason::WholeHistory
            }
        );
        assert_eq!(used.len(), 1);
    }

    #[test]
    fn req_06_without_commits_there_is_no_window() {
        assert!(select_window(&[], &WindowParams::default()).is_none());
    }

    #[test]
    fn req_06_a_minimum_above_the_maximum_never_exceeds_the_maximum() {
        let mut commits = spread(0, 3, NOW, 3 * DAY);
        commits.extend(spread(100, 7, NOW - 500 * DAY, 7 * DAY));
        let params = WindowParams {
            request: WindowRequest::Auto,
            min_commits: 50,
            max_commits: 5,
        };
        let (window, used) = select_window(&commits, &params).unwrap();
        assert_eq!(
            (window.reason, used.len()),
            (WindowReason::ExtendedToMinCommits, 5)
        );
    }

    #[test]
    fn req_06_ties_in_time_are_resolved_by_id() {
        let commits = [commit(3, NOW), commit(1, NOW), commit(2, NOW)];
        let params = WindowParams {
            max_commits: 2,
            ..WindowParams::default()
        };
        let (_, used) = select_window(&commits, &params).unwrap();
        let ids: Vec<&str> = used.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["00001", "00002"]);
    }

    fn range(since: Option<i64>, until: Option<i64>) -> WindowParams {
        WindowParams {
            request: WindowRequest::Range { since, until },
            ..WindowParams::default()
        }
    }

    #[test]
    fn req_06_a_user_range_is_inclusive_and_is_never_extended() {
        let commits = [
            commit(1, 100),
            commit(2, 200),
            commit(3, 300),
            commit(4, 400),
        ];
        let (window, used) = select_window(&commits, &range(Some(200), Some(300))).unwrap();
        assert_eq!(
            window,
            Window {
                since: 200,
                until: 300,
                reason: WindowReason::UserRange
            }
        );
        assert_eq!(used.len(), 2);
    }

    #[test]
    fn req_06_a_range_with_only_one_end_completes_the_other() {
        let commits = [
            commit(1, NOW),
            commit(2, NOW - 400 * DAY),
            commit(3, NOW - 100 * DAY),
        ];
        let (window, used) = select_window(&commits, &range(Some(NOW - 200 * DAY), None)).unwrap();
        assert_eq!((window.since, window.until), (NOW - 200 * DAY, NOW));
        assert_eq!(used.len(), 2);

        let (window, used) = select_window(&commits, &range(None, Some(NOW - 50 * DAY))).unwrap();
        assert_eq!(window.until, NOW - 50 * DAY);
        assert_eq!(window.since, NOW - 50 * DAY - 365 * DAY);
        assert_eq!(used.len(), 2);
    }

    #[test]
    fn req_06_a_range_that_matches_no_commit_gives_an_empty_window() {
        let commits = [commit(1, 100)];
        let (window, used) = select_window(&commits, &range(Some(500), Some(600))).unwrap();
        assert_eq!(window.reason, WindowReason::UserRange);
        assert!(used.is_empty());
    }

    #[test]
    fn req_06_a_range_is_capped_at_the_maximum_keeping_the_newest() {
        let commits = spread(0, 30, 10_000, 3000);
        let params = WindowParams {
            request: WindowRequest::Range {
                since: Some(0),
                until: None,
            },
            max_commits: 10,
            ..WindowParams::default()
        };
        let (window, used) = select_window(&commits, &params).unwrap();
        assert_eq!(window.reason, WindowReason::CappedAtMaxCommits);
        assert_eq!(used.len(), 10);
        assert_eq!(window.since, used[9].time);
    }

    proptest! {
        #[test]
        fn req_06_the_window_never_depends_on_the_order_of_the_input(
            times in proptest::collection::vec(0i64..4_000_000_000, 1..60),
            min in 0usize..20,
            max in 1usize..30,
        ) {
            let commits: Vec<Commit> = times.iter().enumerate().map(|(i, t)| commit(i, *t)).collect();
            let mut reversed = commits.clone();
            reversed.reverse();
            let params = WindowParams { request: WindowRequest::Auto, min_commits: min, max_commits: max };
            let (a, used_a) = select_window(&commits, &params).unwrap();
            let (b, used_b) = select_window(&reversed, &params).unwrap();
            prop_assert_eq!(a, b);
            let ids = |used: &[&Commit]| used.iter().map(|c| c.id.clone()).collect::<Vec<_>>();
            prop_assert_eq!(ids(&used_a), ids(&used_b));
        }

        #[test]
        fn req_06_auto_always_keeps_the_newest_commit_within_the_maximum(
            times in proptest::collection::vec(0i64..4_000_000_000, 1..60),
            min in 0usize..20,
            max in 1usize..30,
        ) {
            let commits: Vec<Commit> = times.iter().enumerate().map(|(i, t)| commit(i, *t)).collect();
            let params = WindowParams { request: WindowRequest::Auto, min_commits: min, max_commits: max };
            let (window, used) = select_window(&commits, &params).unwrap();
            let newest = *times.iter().max().unwrap();
            prop_assert!(!used.is_empty() && used.len() <= max);
            prop_assert_eq!(used[0].time, newest);
            prop_assert_eq!(window.until, newest);
            prop_assert!(used.iter().all(|c| c.time >= window.since && c.time <= window.until));
        }
    }
}
