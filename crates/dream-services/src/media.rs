use anyhow::{Context, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    PlayPause,
    Play,
    Pause,
    Next,
    Previous,
    Stop,
}

impl Command {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "play-pause" => Some(Self::PlayPause),
            "play" => Some(Self::Play),
            "pause" => Some(Self::Pause),
            "next" => Some(Self::Next),
            "previous" => Some(Self::Previous),
            "stop" => Some(Self::Stop),
            _ => None,
        }
    }

    fn method(self) -> &'static str {
        match self {
            Self::PlayPause => "PlayPause",
            Self::Play => "Play",
            Self::Pause => "Pause",
            Self::Next => "Next",
            Self::Previous => "Previous",
            Self::Stop => "Stop",
        }
    }
}

pub fn run(command: Command) -> Result<()> {
    let connection = zbus::blocking::Connection::session().context("connecting to session bus")?;
    let dbus = zbus::blocking::fdo::DBusProxy::new(&connection)?;
    let names = dbus.list_names()?;
    let mut playing = Vec::new();
    let mut paused = Vec::new();
    for name in names {
        let name = name.to_string();
        if !name.starts_with("org.mpris.MediaPlayer2.") {
            continue;
        }
        let proxy: zbus::blocking::Proxy<'_> = zbus::blocking::Proxy::new(
            &connection,
            name.clone(),
            "/org/mpris/MediaPlayer2",
            "org.mpris.MediaPlayer2.Player",
        )?;
        let status = proxy
            .get_property::<String>("PlaybackStatus")
            .unwrap_or_else(|_| "Stopped".to_string());
        if status == "Playing" {
            playing.push((name, proxy));
        } else {
            paused.push((name, proxy));
        }
    }

    for (name, proxy) in playing.into_iter().chain(paused) {
        match proxy.call::<_, _, ()>(command.method(), &()) {
            Ok(_) => {
                tracing::info!("{name}: {}", command.method());
                return Ok(());
            }
            Err(err) => tracing::debug!("{name}: {err}"),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_commands() {
        assert_eq!(Command::parse("play-pause"), Some(Command::PlayPause));
        assert_eq!(Command::parse("next"), Some(Command::Next));
        assert_eq!(Command::parse("bogus"), None);
    }
}
