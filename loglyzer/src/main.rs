use clap::{Parser, ValueEnum};
use colored::Colorize;
use once_cell::sync::Lazy;
use prettytable::{row, Table};
use rayon::prelude::*;
use regex::Regex;
use serde::Serialize;
use std::{
    collections::HashMap,
    fs::File,
    io::{BufRead, BufReader},
    path::PathBuf,
    time::Instant,
};

static LOG_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^(\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2}:\d{2})\s+\[(\w+)\]\s+(.+)$").unwrap()
});

#[derive(Parser, Debug)]
#[command(name = "loglyzer")]
#[command(about = "Analyze and extract patterns from log files")]
struct Cli {
    #[arg(value_name = "FILE")]
    input: PathBuf,

    #[arg(short, long, value_enum, default_value = "text")]
    format: OutputFormat,

    #[arg(short, long)]
    errors_only: bool,

    #[arg(short, long)]
    verbose: bool,

    #[arg(short, long)]
    top: Option<usize>,

    #[arg(long)]
    search: Option<String>,

    #[arg(long, value_name = "FILE")]
    output: Option<PathBuf>,

    #[arg(long)]
    parallel: bool,
}

#[derive(Debug, Clone, ValueEnum)]
enum OutputFormat {
    Text,
    Json,
    Csv,
}

#[derive(Debug, Clone)]
struct LogEntry {
    timestamp: String,
    level: LogLevel,
    message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum LogLevel {
    Info,
    Warning,
    Error,
    Debug,
}

impl LogLevel {
    fn from_str(s: &str) -> Option<Self> {
        match s.to_uppercase().as_str() {
            "INFO" => Some(Self::Info),
            "WARN" | "WARNING" => Some(Self::Warning),
            "ERROR" => Some(Self::Error),
            "DEBUG" => Some(Self::Debug),
            _ => None,
        }
    }
}

fn parse_line(line: &str) -> Option<LogEntry> {
    let caps = LOG_RE.captures(line)?;
    Some(LogEntry {
        timestamp: caps.get(1)?.as_str().to_string(),
        level: LogLevel::from_str(caps.get(2)?.as_str())?,
        message: caps.get(3)?.as_str().to_string(),
    })
}

fn read_logs(path: &PathBuf) -> Result<Vec<LogEntry>, std::io::Error> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    Ok(reader
        .lines()
        .filter_map(|l| parse_line(&l.ok()?))
        .collect())
}

fn read_logs_parallel(path: &PathBuf) -> Result<Vec<LogEntry>, std::io::Error> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let lines: Vec<String> = reader.lines().collect::<Result<_, _>>()?;

    Ok(lines
        .par_iter()
        .filter_map(|line| parse_line(line))
        .collect())
}

#[derive(Serialize)]
struct ErrorFrequency {
    message: String,
    count: usize,
}

#[derive(Serialize)]
struct LogStats {
    total: usize,
    by_level: HashMap<String, usize>,
    top_errors: Vec<ErrorFrequency>,
}

fn analyze(entries: &[LogEntry], top_n: usize) -> LogStats {
    let mut by_level = HashMap::new();
    let mut error_map = HashMap::new();

    for e in entries {
        let level = format!("{:?}", e.level);
        *by_level.entry(level).or_insert(0) += 1;
        if e.level == LogLevel::Error {
            *error_map.entry(e.message.clone()).or_insert(0) += 1;
        }
    }

    let mut top_errors: Vec<_> = error_map
        .into_iter()
        .map(|(message, count)| ErrorFrequency { message, count })
        .collect();

    top_errors.sort_by(|a, b| b.count.cmp(&a.count));
    top_errors.truncate(top_n);

    LogStats {
        total: entries.len(),
        by_level,
        top_errors,
    }
}

fn output_text(stats: &LogStats) {
    println!("\n Log Analysis\n==================\n");
    println!("Total entries: {}", stats.total);
    println!("\nBy level:\n");

    let mut table = Table::new();
    table.add_row(row!["Level", "Count", "Percentage"]);

    for (level, count) in &stats.by_level {
        let pct = (*count as f64 / stats.total as f64) * 100.0;

        // couleurs
        let colored_level = match level.as_str() {
            "Error" => level.red().bold(),
            "Warning" => level.yellow().bold(),
            _ => level.white(),
        };

        table.add_row(row![
            colored_level,
            count.to_string(),
            format!("{:.1}%", pct)
        ]);
    }

    table.printstd();

    if !stats.top_errors.is_empty() {
        println!("\nTop errors:\n");
        let mut e_table = Table::new();
        e_table.add_row(row!["Message", "Count"]);
        for e in &stats.top_errors {
            e_table.add_row(row![e.message, e.count]);
        }
        e_table.printstd();
    }
}

fn output_json(stats: &LogStats) {
    println!("{}", serde_json::to_string_pretty(stats).unwrap());
}

fn output_csv(stats: &LogStats) {
    println!("level,count");
    for (level, count) in &stats.by_level {
        println!("{},{}", level, count);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();

    let start = Instant::now();

    let entries = if cli.parallel {
        read_logs_parallel(&cli.input)?
    } else {
        read_logs(&cli.input)?
    };

    let mut entries = entries;

    if let Some(text) = &cli.search {
        entries.retain(|e| e.message.contains(text));
    }

    if cli.errors_only {
        entries.retain(|e| e.level == LogLevel::Error);
    }

    let stats = analyze(&entries, cli.top.unwrap_or(5));

    match cli.format {
        OutputFormat::Text => output_text(&stats),
        OutputFormat::Json => output_json(&stats),
        OutputFormat::Csv => output_csv(&stats),
    }

    if let Some(path) = cli.output {
        std::fs::write(path, serde_json::to_string_pretty(&stats)?)?;
    }

    if cli.verbose {
        eprintln!("Completed in {:?}", start.elapsed());
    }

    Ok(())
}
