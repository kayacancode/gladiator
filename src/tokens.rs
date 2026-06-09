//! Token metering + budget checks — daily-burn budgets and over-budget alerts.

use crate::store;
use crate::timeutil;

pub struct Budget {
    pub agent: String,
    pub spent_today: u64,
    pub budget: Option<u64>,
    pub over: bool,
}

pub fn record_usage(agent: &str, tokens: u64) -> u64 {
    let line = format!(
        "{}\t{}\t{}\t{}",
        timeutil::now_epoch(),
        timeutil::today(),
        agent,
        tokens
    );
    store::append_line(&store::usage_path(), &line);
    total_all(agent)
}

fn total_all(agent: &str) -> u64 {
    sum_where(|f| f[2] == agent)
}

fn sum_where<F: Fn(&[&str]) -> bool>(pred: F) -> u64 {
    let mut total = 0;
    if let Ok(text) = std::fs::read_to_string(store::usage_path()) {
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 4 {
                continue;
            }
            if pred(&f) {
                total += f[3].parse::<u64>().unwrap_or(0);
            }
        }
    }
    total
}

pub fn check_budget(agent: &str) -> Budget {
    let today = timeutil::today();
    let spent = sum_where(|f| f[1] == today && f[2] == agent);
    let budget = store::find_agent(agent).and_then(|a| a.budget);
    let over = budget.map(|b| spent > b).unwrap_or(false);
    Budget {
        agent: agent.into(),
        spent_today: spent,
        budget,
        over,
    }
}

pub fn report(agent: Option<&str>) -> Vec<Budget> {
    match agent {
        Some(a) => vec![check_budget(a)],
        None => store::load_agents().iter().map(|a| check_budget(&a.name)).collect(),
    }
}
