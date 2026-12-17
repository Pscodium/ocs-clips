//! Abre o gamesim (jogo sintético) e mede o fps dele antes e durante a gravação.

use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

use clip_core::capture::{self, Window};

pub struct Gamesim {
    process: Child,
    pub window: Window,
    /// (quando, quadros apresentados no segundo que terminou ali)
    fps: Arc<Mutex<Vec<(Instant, u32)>>>,
}

impl Gamesim {
    pub fn start(exe: &str, load: u32, max_seconds: u32, borderless: bool) -> Result<Self, String> {
        if capture::find_window("gamesim").is_some() {
            return Err("já existe uma janela gamesim aberta".into());
        }
        let process = Command::new(exe)
            // `--seconds` é a garantia de que a janela fecha mesmo se esta simulação for morta.
            .args(["--fps", "60", "--load", &load.to_string(), "--seconds", &max_seconds.to_string()])
            .args(borderless.then_some("--borderless"))
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("{exe}: {e}"))?;
        let mut game = Self { process, window: Window::default(), fps: Arc::default() };

        let stdout = game.process.stdout.take().ok_or("gamesim sem stdout")?;
        let samples = Arc::clone(&game.fps);
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Some(Ok(fps)) = line.strip_prefix("gamesim fps=").map(str::parse) {
                    samples.lock().unwrap().push((Instant::now(), fps));
                }
            }
        });

        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            // Espera o primeiro segundo de jogo, não só a janela: o primeiro quadro compila shader.
            if !game.fps.lock().unwrap().is_empty() {
                if let Some(window) = capture::find_window("gamesim") {
                    game.window = window;
                    return Ok(game);
                }
            }
            thread::sleep(Duration::from_millis(50));
        }
        Err("a janela do gamesim não apareceu em 5 s".into())
    }

    /// Média de fps dos segundos que cabem inteiros no intervalo.
    pub fn average_fps(&self, from: Instant, to: Instant) -> f64 {
        let samples = self.fps.lock().unwrap();
        let inside: Vec<f64> = samples
            .iter()
            .filter(|(at, _)| *at >= from + Duration::from_secs(1) && *at <= to)
            .map(|(_, fps)| f64::from(*fps))
            .collect();
        inside.iter().sum::<f64>() / inside.len().max(1) as f64
    }
}

impl Drop for Gamesim {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}
