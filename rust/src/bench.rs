// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! The commands that "bench" and "speedtest" execute.

use crate::bench_positions::{BENCH, GAMES};
use crate::engine::{max_hash, max_threads, processors};

/// The commands for "bench". The arguments are the size of the hash table in
/// MiB, the number of threads, the limit, the positions ("default", "current"
/// or a file) and the type of the limit ("depth", "perft", "nodes", "movetime"
/// or "eval").
pub fn bench_commands<'a>(
    current_fen: &str,
    mut arguments: impl Iterator<Item = &'a str>,
) -> Vec<String> {
    let mut next = |default: &'a str| arguments.next().unwrap_or(default);
    let (hash, threads, limit) = (next("16"), next("1"), next("13"));
    let (positions, limit_type) = (next("default"), next("depth"));

    let go = if limit_type == "eval" { "eval".into() } else { format!("go {limit_type} {limit}") };
    let positions: Vec<String> = match positions {
        "default" => BENCH.iter().map(|&s| s.into()).collect(),
        "current" => vec![current_fen.into()],
        name => match std::fs::read_to_string(name) {
            Ok(text) => text.lines().filter(|line| !line.is_empty()).map(Into::into).collect(),
            Err(_) => {
                eprintln!("Unable to open file {name}");
                std::process::exit(1);
            }
        },
    };

    let mut commands = vec![
        format!("setoption name Threads value {threads}"),
        format!("setoption name Hash value {hash}"),
        "ucinewgame".into(),
    ];
    for position in positions {
        if position.contains("setoption") {
            commands.push(position);
        } else {
            commands.push(format!("position fen {position}"));
            commands.push(go.clone());
        }
    }
    commands
}

pub struct SpeedTest {
    pub threads: i64,
    pub hash: i64,
    pub seconds: i64,
    /// The arguments of the user after correction
    pub invocation: String,
    pub commands: Vec<String>,
}

impl SpeedTest {
    /// The arguments are the number of threads, the size of the hash table and
    /// the approximate duration in seconds.
    pub fn new(arguments: [Option<i64>; 3]) -> SpeedTest {
        // About half of this is used by a game
        const HASH_PER_THREAD: i64 = 128;
        const DEFAULT_SECONDS: i64 = 150;
        let [threads, hash, seconds] = arguments;
        let clamped = |what: &str, value: i64, max: i64| {
            let fixed = value.clamp(1, max);
            if fixed != value {
                eprintln!(
                    "info string speedtest: {what} {value} is outside [1, {max}]; using {fixed}"
                );
            }
            fixed
        };
        // Arguments after a missing one do not count
        let hash = threads.and(hash);
        let seconds = hash.and(seconds);
        let given = [threads, hash, seconds].iter().flatten().count();
        let threads = threads.map_or(processors() as i64, |n| clamped("threads", n, max_threads()));
        let hash = clamped("hash", hash.unwrap_or(HASH_PER_THREAD * threads), max_hash());
        let seconds =
            seconds.map_or(DEFAULT_SECONDS, |n| clamped("seconds", n, i32::MAX as i64 / 1000));
        let values = [threads, hash, seconds].map(|n| n.to_string());

        // The time per move is similar to that of games with a long time control
        let time = |ply: usize| 50000.0 / (ply as f64 + 15.0);
        let total = GAMES
            .iter()
            .flat_map(|game| 1..=game.len())
            .fold(0f32, |total, ply| total + time(ply) as f32);
        let scale = (seconds * 1000) as f32 / total;
        let mut commands = Vec::new();
        for game in GAMES {
            commands.push("ucinewgame".into());
            for (i, fen) in game.iter().enumerate() {
                commands.push(format!("position fen {fen}"));
                let time = (time(i + 1) * scale as f64) as i32;
                commands.push(format!("go movetime {time}"));
            }
        }
        SpeedTest { threads, hash, seconds, invocation: values[..given].join(" "), commands }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_commands() {
        let commands = bench_commands("", std::iter::empty());
        assert_eq!(commands[0], "setoption name Threads value 1");
        assert_eq!(commands[1], "setoption name Hash value 16");
        assert_eq!(commands.iter().filter(|c| *c == "go depth 13").count(), 51);
        assert!(commands.contains(&"setoption name UCI_Chess960 value true".to_string()));
    }

    #[test]
    fn speedtest_takes_the_given_time() {
        let test = SpeedTest::new([Some(2), Some(64), Some(100)]);
        assert_eq!((test.threads, test.hash, &*test.invocation), (2, 64, "2 64 100"));
        let times = test.commands.iter().filter_map(|c| c.strip_prefix("go movetime "));
        let total: i64 = times.map(|t| t.parse::<i64>().unwrap()).sum();
        assert!((99_000..=100_000).contains(&total), "{total}");
        assert_eq!(SpeedTest::new([None, Some(5), Some(5)]).seconds, 150);
    }
}
