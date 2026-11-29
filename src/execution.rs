//! Comandos do painel enviados como teclas físicas, processados pela ROM.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Run,
    Pause,
    Stop,
    Step,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Interrupt { sent: bool },
    Reset,
    Drain,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct Job {
    pub command: Command,
    pub phase: Phase,
}
#[derive(Clone, Debug)]
pub struct Status {
    pub label: &'static str,
    pub run: bool,
    pub pause: bool,
    pub stop: bool,
    pub step: bool,
}
pub(crate) fn status(
    running: bool,
    ready: bool,
    interruptible: bool,
    job: Option<Job>,
    paused: bool,
) -> Status {
    let label = if let Some(job) = job {
        match job.command {
            Command::Run => "Iniciando…",
            Command::Pause => "Aguardando R/S…",
            Command::Stop => "Parando e voltando ao início…",
            Command::Step => "Executando SST…",
        }
    } else if running {
        "Executando"
    } else if paused {
        "Em pausa"
    } else {
        "Parado"
    };
    Status {
        label,
        run: job.is_none() && !running && ready,
        pause: job.is_none() && running && interruptible,
        stop: job.is_none() && (ready || running && interruptible),
        step: job.is_none() && !running && ready,
    }
}

/// Pontos do depurador: separados dos bytes do programa e das teclas da ROM.
#[derive(Default)]
pub struct Breakpoints {
    points: std::collections::BTreeSet<(u8, usize)>,
    pub hit: Option<(u8, usize)>,
}
impl Breakpoints {
    pub fn contains(&self, source: u8, address: usize) -> bool {
        self.points.contains(&(source, address))
    }
    pub fn toggle(&mut self, source: u8, address: usize) {
        if !self.points.remove(&(source, address)) {
            self.points.insert((source, address));
        }
    }
    pub fn clear(&mut self) {
        self.points.clear();
        self.hit = None;
    }
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }
}

/// Suspensão do depurador em um limite de instrução da ROM.
/// Nenhum registrador ou contador do processador é reescrito.
#[derive(Default)]
pub(crate) struct Debugger {
    pub suspended: Option<(u8, usize)>,
    pub stepping: bool,
    skip_once: bool,
}
impl Debugger {
    pub fn checkpoint(&mut self, location: (u8, usize), marked: bool) -> bool {
        if self.skip_once {
            self.skip_once = false;
            return false;
        }
        if marked || self.stepping {
            self.suspended = Some(location);
            self.stepping = false;
            return true;
        }
        false
    }
    pub fn resume(&mut self, step: bool) {
        self.suspended = None;
        self.stepping = step;
        self.skip_once = true;
    }
    pub fn monitoring(&self) -> bool {
        self.stepping || self.skip_once
    }
    pub fn cancel(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::Debugger;
    #[test]
    fn same_address_on_next_dispatch_is_not_suppressed() {
        let mut d = Debugger::default();
        assert!(d.checkpoint((0, 42), true));
        d.resume(false);
        assert!(!d.checkpoint((0, 42), true));
        assert!(d.checkpoint((0, 42), true));
    }
    #[test]
    fn step_suspends_next_dispatch_even_without_a_marker() {
        let mut d = Debugger::default();
        d.checkpoint((0, 42), true);
        d.resume(true);
        assert!(!d.checkpoint((0, 42), false));
        assert!(d.checkpoint((0, 42), false));
        assert_eq!(d.suspended, Some((0, 42)));
    }
}
