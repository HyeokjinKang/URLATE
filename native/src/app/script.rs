//! app/script.rs
//! Timed input from a file, for running the game without a person.
//!
//! Each line is `<ms> <command> [arguments]`, with times counted from the start of the game or, with a
//! leading `+`, from the line before:
//! `key <code> [label]`, `down <code>`, `up <code>`, `move <x%> <y%>`, `click [<x%> <y%>]`, `motion <dx> <dy>`,
//! `wheel <delta>`, `blur`, `focus`, `open <panel>`, `play <file> <difficulty 0-2> [auto]`, `shot <path>`,
//! `report`, `quit`

use super::What;
use std::collections::VecDeque;
use std::path::PathBuf;

#[derive(Debug)]
pub enum Step {
    Event(What),
    Open(String),
    Play {
        file: String,
        difficulty: usize,
        auto: bool,
    },
    Report,
}

enum Command {
    Step(Step),
    MoveTo(f32, f32),
    Shot(PathBuf),
}

pub struct Script {
    lines: VecDeque<(f64, Command)>,
    shots: VecDeque<PathBuf>,
    size: (f32, f32),
}

fn key(code: &str, label: Option<&str>, down: bool) -> What {
    let label = label.unwrap_or(code.strip_prefix("Key").unwrap_or(code)).to_string();
    What::Key {
        code: code.to_string(),
        label,
        down,
        repeat: false,
        alt: false,
    }
}

fn parse(text: &str) -> Vec<(f64, Command)> {
    let mut commands = vec![];
    let mut last = 0.0;
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let [time, name, rest @ ..] = words.as_slice() else {
            continue;
        };
        let Ok(value) = time.trim_start_matches('+').parse::<f64>() else {
            continue;
        };
        let at = if time.starts_with('+') { last + value } else { value };
        last = at;
        let number = |i: usize| rest.get(i).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
        let word = |i: usize| rest.get(i).copied().unwrap_or_default();
        let mut add = |delay: f64, step: Command| commands.push((at + delay, step));
        let event = |what| Command::Step(Step::Event(what));
        let button = |down| event(What::Button { number: 0, down });
        match *name {
            "key" => {
                add(0.0, event(key(word(0), rest.get(1).copied(), true)));
                add(40.0, event(key(word(0), rest.get(1).copied(), false)));
            }
            "down" => add(0.0, event(key(word(0), None, true))),
            "up" => add(0.0, event(key(word(0), None, false))),
            "move" => add(0.0, Command::MoveTo(number(0), number(1))),
            "click" => {
                if rest.len() >= 2 {
                    add(0.0, Command::MoveTo(number(0), number(1)));
                }
                add(40.0, button(true));
                add(80.0, button(false));
            }
            "motion" => add(0.0, event(What::Motion(number(0) as f64, number(1) as f64))),
            "wheel" => add(0.0, event(What::Wheel(number(0)))),
            "blur" => add(0.0, event(What::Focus(false))),
            "focus" => add(0.0, event(What::Focus(true))),
            "open" => add(0.0, Command::Step(Step::Open(word(0).to_string()))),
            "play" => add(
                0.0,
                Command::Step(Step::Play {
                    file: word(0).to_string(),
                    difficulty: (number(1) as usize).min(2),
                    auto: word(2) == "auto",
                }),
            ),
            "shot" => add(0.0, Command::Shot(PathBuf::from(rest.join(" ")))),
            "report" => add(0.0, Command::Step(Step::Report)),
            "quit" => add(0.0, event(What::Close)),
            other => eprintln!("Unknown script command: {other}"),
        }
    }
    commands.sort_by(|a, b| a.0.total_cmp(&b.0));
    commands
}

impl Script {
    pub fn open(path: &std::path::Path) -> Option<Script> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| eprintln!("{}: {e}", path.display()))
            .ok()?;
        Some(Script {
            lines: parse(&text).into(),
            shots: VecDeque::new(),
            size: (1.0, 1.0),
        })
    }

    pub fn resize(&mut self, w: f32, h: f32) {
        self.size = (w, h);
    }

    /// The next step that is due.
    pub fn next(&mut self, now: f64) -> Option<Step> {
        while self.lines.front().is_some_and(|(at, _)| *at <= now) {
            match self.lines.pop_front()?.1 {
                Command::Step(step) => return Some(step),
                Command::MoveTo(x, y) => {
                    let (w, h) = self.size;
                    return Some(Step::Event(What::Pointer(w * x / 100.0, h * y / 100.0)));
                }
                Command::Shot(path) => self.shots.push_back(path),
            }
        }
        None
    }

    pub fn take_shot(&mut self) -> Option<PathBuf> {
        self.shots.pop_front()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_add_up() {
        let lines = parse("100 key Tab\n+50 shot a b.png\n\n+0 nonsense\n+10 play yeah 1 auto");
        let times: Vec<f64> = lines.iter().map(|(at, _)| *at).collect();
        assert_eq!(times, [100.0, 140.0, 150.0, 160.0]);
        assert!(matches!(&lines[2].1, Command::Shot(path) if path == std::path::Path::new("a b.png")));
        assert!(matches!(
            &lines[3].1,
            Command::Step(Step::Play {
                difficulty: 1,
                auto: true,
                ..
            })
        ));
    }
}
