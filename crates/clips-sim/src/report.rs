//! Uma linha de JSON, sem dependência.

use std::fmt::Write;

use clip_core::capture::ProcessStats;

pub struct Report(String);

impl Report {
    pub fn new(command: &str) -> Self {
        Self(format!("{{\"command\":\"{command}\""))
    }

    /// Número inteiro ou booleano.
    pub fn value(mut self, key: &str, value: impl std::fmt::Display) -> Self {
        let _ = write!(self.0, ",\"{key}\":{value}");
        self
    }

    pub fn decimal(mut self, key: &str, value: f64) -> Self {
        let _ = write!(self.0, ",\"{key}\":{value:.2}");
        self
    }

    /// Só texto nosso (nome de enum, motivo fixo): não escapa aspas.
    pub fn text(mut self, key: &str, value: impl std::fmt::Display) -> Self {
        let _ = write!(self.0, ",\"{key}\":\"{value}\"");
        self
    }

    pub fn memory(self, prefix: &str, stats: ProcessStats) -> Self {
        const MB: f64 = 1024.0 * 1024.0;
        self.decimal(&format!("{prefix}_ws_mb"), stats.working_set as f64 / MB)
            .decimal(&format!("{prefix}_private_mb"), stats.private as f64 / MB)
    }

    pub fn print(self, passed: bool) {
        println!("{},\"pass\":{passed}}}", self.0);
    }
}
