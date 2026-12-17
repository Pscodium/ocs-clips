//! Opções de linha de comando, sem dependência.

use std::str::FromStr;

pub struct Args(Vec<String>);

impl Args {
    pub fn from_env() -> Self {
        Self(std::env::args().skip(1).collect())
    }

    /// Próximo argumento solto. Chamar antes de ler opções que vêm depois dele.
    pub fn positional(&mut self) -> Option<String> {
        let first = self.0.first()?;
        (!first.starts_with("--")).then(|| self.0.remove(0))
    }

    pub fn flag(&mut self, name: &str) -> bool {
        let position = self.0.iter().position(|a| a == name);
        position.map(|i| self.0.remove(i)).is_some()
    }

    pub fn option(&mut self, name: &str) -> Result<Option<String>, String> {
        let Some(i) = self.0.iter().position(|a| a == name) else { return Ok(None) };
        if i + 1 >= self.0.len() {
            return Err(format!("{name} precisa de um valor"));
        }
        self.0.remove(i);
        Ok(Some(self.0.remove(i)))
    }

    pub fn number<T: FromStr>(&mut self, name: &str, default: T) -> Result<T, String> {
        match self.option(name)? {
            Some(value) => value.parse().map_err(|_| format!("{name}: número inválido: {value}")),
            None => Ok(default),
        }
    }

    /// Opção digitada errada não pode passar em silêncio: a medição sairia de outro cenário.
    pub fn finish(self) -> Result<(), String> {
        match self.0.first() {
            Some(extra) => Err(format!("opção desconhecida: {extra}")),
            None => Ok(()),
        }
    }
}
