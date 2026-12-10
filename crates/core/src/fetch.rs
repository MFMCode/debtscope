//! Lectura acotada de la historia: pide al adaptador solo los commits que la
//! ventana va a usar, en lugar de los `max_commits + 1` más recientes.
//!
//! El resultado es equivalente al de la lectura completa: `select_window` elige la
//! misma ventana y los mismos commits (lo comprueba una propiedad). Solo cambia
//! cuánto lee el adaptador.

use crate::history::{Commit, HistoryError, HistoryQuery, HistorySource};
use crate::window::{TWELVE_MONTHS_SECONDS, WindowParams, WindowRequest};

/// Lee de `source` los commits necesarios para la ventana de `window`.
///
/// Se pide siempre un commit más que el tope (`max_commits + 1`): con exactamente
/// el tope, la ventana no sabría si había más y no indicaría que se superó.
///
/// Con la ventana `auto` son hasta tres consultas:
/// 1. un commit de apoyo, el más reciente, para conocer el fin de la ventana;
/// 2. los commits de los 12 meses anteriores a ese instante;
/// 3. solo si hay menos del mínimo, los `mínimo` más recientes sin límite de fecha.
///
/// El intervalo de la consulta 2 contiene siempre el que usa `select_window`,
/// también con relojes desordenados, porque el instante de apoyo no supera al del
/// commit más reciente.
pub fn fetch_commits(
    source: &dyn HistorySource,
    window: &WindowParams,
    max_files_per_commit: usize,
) -> Result<Vec<Commit>, HistoryError> {
    let ask = window.max_commits.saturating_add(1);
    let query = |since, until, max_commits| HistoryQuery {
        since,
        until,
        max_commits,
        max_files_per_commit,
    };

    match window.request {
        WindowRequest::Range { since, until } => {
            // Sin `since`, la ventana empieza 12 meses antes del fin (ver `range_window`).
            let since = match (since, until) {
                (Some(since), _) => Some(since),
                (None, Some(until)) => Some(until.saturating_sub(TWELVE_MONTHS_SECONDS)),
                (None, None) => {
                    Some(newest_time(source, &query)?.saturating_sub(TWELVE_MONTHS_SECONDS))
                }
            };
            source.commits(&query(since, until, ask))
        }
        WindowRequest::Auto => {
            let newest = newest_time(source, &query)?;
            let since = Some(newest.saturating_sub(TWELVE_MONTHS_SECONDS));
            let commits = source.commits(&query(since, None, ask))?;

            let minimum = window.min_commits.min(window.max_commits);
            if commits.len() >= minimum {
                return Ok(commits);
            }
            source.commits(&query(None, None, minimum))
        }
    }
}

/// Instante del commit más reciente, con una consulta de un solo commit.
fn newest_time(
    source: &dyn HistorySource,
    query: &dyn Fn(Option<i64>, Option<i64>, usize) -> HistoryQuery,
) -> Result<i64, HistoryError> {
    let latest = source.commits(&query(None, None, 1))?;
    latest
        .iter()
        .map(|commit| commit.time)
        .max()
        .ok_or(HistoryError::NoCommits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::{Author, InMemoryHistory};
    use crate::time::SECONDS_PER_DAY;
    use crate::window::select_window;
    use proptest::prelude::*;
    use std::cell::RefCell;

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

    /// Fuente en memoria que registra las consultas recibidas.
    struct Spy {
        inner: InMemoryHistory,
        queries: RefCell<Vec<HistoryQuery>>,
    }

    impl Spy {
        fn new(commits: Vec<Commit>) -> Self {
            Self {
                inner: InMemoryHistory::new(commits),
                queries: RefCell::new(Vec::new()),
            }
        }

        fn log(&self) -> Vec<(Option<i64>, Option<i64>, usize)> {
            self.queries
                .borrow()
                .iter()
                .map(|q| (q.since, q.until, q.max_commits))
                .collect()
        }
    }

    impl HistorySource for Spy {
        fn commits(&self, query: &HistoryQuery) -> Result<Vec<Commit>, HistoryError> {
            self.queries.borrow_mut().push(query.clone());
            self.inner.commits(query)
        }
    }

    fn spread(first_id: usize, count: usize, newest: i64, span: i64) -> Vec<Commit> {
        let step = span / count.max(1) as i64;
        (0..count)
            .map(|index| commit(first_id + index, newest - step * index as i64))
            .collect()
    }

    fn auto() -> WindowParams {
        WindowParams::default()
    }

    #[test]
    fn req_06_a_live_repository_reads_one_support_commit_and_then_only_the_last_year() {
        let mut commits = spread(0, 400, NOW, 300 * DAY);
        commits.extend(spread(1000, 2600, NOW - 400 * DAY, 2000 * DAY));
        let spy = Spy::new(commits);
        let fetched = fetch_commits(&spy, &auto(), 50).unwrap();
        assert_eq!(
            spy.log(),
            [(None, None, 1), (Some(NOW - 365 * DAY), None, 5001)]
        );
        assert_eq!(fetched.len(), 400);
    }

    #[test]
    fn req_06_a_year_with_fewer_commits_than_the_minimum_reads_the_most_recent_ones_again() {
        let mut commits = spread(0, 30, NOW, 300 * DAY);
        commits.extend(spread(1000, 120, NOW - 400 * DAY, 400 * DAY));
        let spy = Spy::new(commits);
        let fetched = fetch_commits(&spy, &auto(), 50).unwrap();
        assert_eq!(
            spy.log(),
            [
                (None, None, 1),
                (Some(NOW - 365 * DAY), None, 5001),
                (None, None, 100)
            ]
        );
        assert_eq!(fetched.len(), 100);
        let (window, used) = select_window(&fetched, &auto()).unwrap();
        assert_eq!(used.len(), 100);
        assert_eq!(
            window.reason,
            crate::window::WindowReason::ExtendedToMinCommits
        );
    }

    #[test]
    fn req_06_exactly_the_minimum_in_the_last_year_needs_no_second_read() {
        let spy = Spy::new(spread(0, 100, NOW, 100 * DAY));
        fetch_commits(&spy, &auto(), 50).unwrap();
        assert_eq!(spy.log().len(), 2);

        let spy = Spy::new(spread(0, 99, NOW, 99 * DAY));
        fetch_commits(&spy, &auto(), 50).unwrap();
        assert_eq!(spy.log().len(), 3);
    }

    #[test]
    fn req_06_the_cap_is_requested_plus_one_and_a_minimum_above_the_cap_is_limited_to_it() {
        let spy = Spy::new(spread(0, 6000, NOW, 300 * DAY));
        let fetched = fetch_commits(&spy, &auto(), 50).unwrap();
        assert_eq!(fetched.len(), 5001);
        assert_eq!(spy.log().last().unwrap().2, 5001);

        let params = WindowParams {
            request: WindowRequest::Auto,
            min_commits: 50,
            max_commits: 5,
        };
        let mut commits = spread(0, 3, NOW, 3 * DAY);
        commits.extend(spread(100, 7, NOW - 500 * DAY, 7 * DAY));
        let spy = Spy::new(commits);
        let fetched = fetch_commits(&spy, &params, 50).unwrap();
        assert_eq!(spy.log().last().unwrap(), &(None, None, 5));
        assert_eq!(fetched.len(), 5);
    }

    #[test]
    fn req_06_limit_repositories_behave_as_with_the_full_read() {
        let spy = Spy::new(Vec::new());
        assert_eq!(
            fetch_commits(&spy, &auto(), 50),
            Err(HistoryError::NoCommits)
        );
        assert_eq!(spy.log(), [(None, None, 1)]);

        let spy = Spy::new(vec![commit(1, NOW)]);
        let fetched = fetch_commits(&spy, &auto(), 50).unwrap();
        let (window, used) = select_window(&fetched, &auto()).unwrap();
        assert_eq!((window.since, window.until, used.len()), (NOW, NOW, 1));

        let dormant = NOW - 3 * 365 * DAY;
        let spy = Spy::new(spread(0, 40, dormant, 200 * DAY));
        let fetched = fetch_commits(&spy, &auto(), 50).unwrap();
        assert_eq!(select_window(&fetched, &auto()).unwrap().0.until, dormant);
    }

    #[test]
    fn req_06_the_file_limit_reaches_every_query() {
        let spy = Spy::new(spread(0, 10, NOW, 10 * DAY));
        fetch_commits(&spy, &auto(), 7).unwrap();
        assert!(
            spy.queries
                .borrow()
                .iter()
                .all(|q| q.max_files_per_commit == 7)
        );
    }

    #[test]
    fn req_06_a_manual_range_is_passed_through_and_a_missing_start_is_a_year_before_the_end() {
        let commits = spread(0, 50, NOW, 600 * DAY);
        let range = |since, until| WindowParams {
            request: WindowRequest::Range { since, until },
            ..WindowParams::default()
        };

        let spy = Spy::new(commits.clone());
        fetch_commits(
            &spy,
            &range(Some(NOW - 200 * DAY), Some(NOW - 50 * DAY)),
            50,
        )
        .unwrap();
        assert_eq!(
            spy.log(),
            [(Some(NOW - 200 * DAY), Some(NOW - 50 * DAY), 5001)]
        );

        let spy = Spy::new(commits.clone());
        fetch_commits(&spy, &range(None, Some(NOW - 50 * DAY)), 50).unwrap();
        assert_eq!(
            spy.log(),
            [(Some(NOW - 415 * DAY), Some(NOW - 50 * DAY), 5001)]
        );

        let spy = Spy::new(commits.clone());
        fetch_commits(&spy, &range(Some(NOW - 200 * DAY), None), 50).unwrap();
        assert_eq!(spy.log(), [(Some(NOW - 200 * DAY), None, 5001)]);

        let spy = Spy::new(commits);
        fetch_commits(&spy, &range(None, None), 50).unwrap();
        assert_eq!(
            spy.log(),
            [(None, None, 1), (Some(NOW - 365 * DAY), None, 5001)]
        );
    }

    #[test]
    fn rnf_04_extreme_commit_times_do_not_overflow_the_queries() {
        for time in [i64::MIN, i64::MAX, 0] {
            let spy = Spy::new(vec![commit(1, time)]);
            assert!(fetch_commits(&spy, &auto(), 50).is_ok(), "{time}");
        }
    }

    #[test]
    fn req_06_errors_of_the_source_are_returned_unchanged() {
        struct Broken;
        impl HistorySource for Broken {
            fn commits(&self, _: &HistoryQuery) -> Result<Vec<Commit>, HistoryError> {
                Err(HistoryError::NotARepository)
            }
        }
        assert_eq!(
            fetch_commits(&Broken, &auto(), 50),
            Err(HistoryError::NotARepository)
        );
        let range = WindowParams {
            request: WindowRequest::Range {
                since: None,
                until: None,
            },
            ..WindowParams::default()
        };
        assert_eq!(
            fetch_commits(&Broken, &range, 50),
            Err(HistoryError::NotARepository)
        );
    }

    fn request_strategy() -> impl Strategy<Value = WindowRequest> {
        let day = proptest::option::of(0i64..1200);
        prop_oneof![
            Just(WindowRequest::Auto),
            (day.clone(), day).prop_map(|(since, until)| WindowRequest::Range {
                since: since.map(|d| d * DAY),
                until: until.map(|d| d * DAY + DAY - 1),
            }),
        ]
    }

    proptest! {
        /// La lectura acotada elige la misma ventana y los mismos commits que la completa
        /// (la de antes: los `max + 1` más recientes y, en ventana manual, el intervalo).
        #[test]
        fn req_06_the_bounded_read_selects_the_same_window_as_the_full_read(
            days in proptest::collection::vec(0i64..1200, 1..80),
            min in 0usize..30,
            max in 1usize..40,
            request in request_strategy(),
        ) {
            let commits: Vec<Commit> = days
                .iter()
                .enumerate()
                .map(|(index, day)| commit(index, day * DAY))
                .collect();
            let params = WindowParams { request, min_commits: min, max_commits: max };
            let source = InMemoryHistory::new(commits);

            let (since, until) = match request {
                WindowRequest::Auto => (None, None),
                WindowRequest::Range { since, until } => (since, until),
            };
            let full = source.commits(&HistoryQuery {
                since,
                until,
                max_commits: max + 1,
                max_files_per_commit: 50,
            });
            let bounded = fetch_commits(&source, &params, 50);

            prop_assert_eq!(outcome(full, &params), outcome(bounded, &params));
        }

        #[test]
        fn req_06_the_bounded_read_never_asks_for_more_than_the_full_read(
            days in proptest::collection::vec(0i64..1200, 1..80),
            max in 1usize..40,
        ) {
            let commits: Vec<Commit> = days.iter().enumerate().map(|(i, d)| commit(i, d * DAY)).collect();
            let spy = Spy::new(commits);
            let params = WindowParams { max_commits: max, ..WindowParams::default() };
            let fetched = fetch_commits(&spy, &params, 50).unwrap();
            prop_assert!(fetched.len() <= max + 1);
            prop_assert!(spy.log().iter().all(|(_, _, count)| *count <= max + 1));
        }
    }

    /// Ventana y commits elegidos. Una ventana sin commits equivale a `NoCommits`: la
    /// lectura completa con `--until` y sin `--since` daba una historia «disponible» con
    /// 0 commits, y cualquier otro intervalo vacío ya daba `NoCommits`.
    fn outcome(
        read: Result<Vec<Commit>, HistoryError>,
        params: &WindowParams,
    ) -> Result<(crate::window::Window, Vec<String>), HistoryError> {
        let commits = read?;
        match select_window(&commits, params) {
            Some((window, used)) if !used.is_empty() => {
                Ok((window, used.iter().map(|c| c.id.clone()).collect()))
            }
            _ => Err(HistoryError::NoCommits),
        }
    }

    #[test]
    fn req_06_a_range_without_commits_is_reported_as_no_commits_in_every_case() {
        let commits = spread(0, 10, NOW - 1000 * DAY, 100 * DAY);
        for (since, until) in [
            (Some(NOW - 100 * DAY), Some(NOW)),
            (None, Some(NOW)),
            (Some(NOW - 100 * DAY), None),
        ] {
            let params = WindowParams {
                request: WindowRequest::Range { since, until },
                ..WindowParams::default()
            };
            let spy = Spy::new(commits.clone());
            assert_eq!(
                fetch_commits(&spy, &params, 50),
                Err(HistoryError::NoCommits),
                "{since:?} {until:?}"
            );
        }
    }
}
