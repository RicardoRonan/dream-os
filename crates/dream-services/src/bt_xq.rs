use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

use anyhow::{Context, Result};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Card {
    pub name: String,
    #[serde(default)]
    pub active_profile: Option<String>,
    #[serde(default)]
    pub profiles: BTreeMap<String, serde_json::Value>,
}

pub const PROFILE: &str = "a2dp-sink-sbc_xq";

pub fn parse_cards(json: &str) -> Result<Vec<Card>> {
    let cards: Vec<Card> = serde_json::from_str(json).context("parsing pactl card JSON")?;
    Ok(cards)
}

pub fn is_bluez(card: &Card) -> bool {
    card.name.starts_with("bluez_card.")
}

pub fn needs_switch(card: &Card) -> bool {
    is_bluez(card)
        && card.profiles.contains_key(PROFILE)
        && card.active_profile.as_deref() != Some(PROFILE)
}

pub fn apply(cards: &[Card], runner: &dyn dream_core::process::Runner) -> Vec<String> {
    let mut switched = Vec::new();
    for card in cards.iter().filter(|card| needs_switch(card)) {
        let output = runner.run("pactl", &["set-card-profile", &card.name, PROFILE]);
        if output.map(|output| output.ok()).unwrap_or(false) {
            switched.push(card.name.clone());
            tracing::info!("{} -> {PROFILE}", card.name);
        }
    }
    switched
}

pub fn apply_current(runner: &dyn dream_core::process::Runner) -> Result<Vec<String>> {
    let output = runner.run("pactl", &["-f", "json", "list", "cards"])?;
    if !output.ok() {
        anyhow::bail!("pactl list cards failed: {}", output.stderr.trim());
    }
    let cards = parse_cards(&output.stdout)?;
    Ok(apply(&cards, runner))
}

pub fn run() -> Result<()> {
    let runner = dream_core::process::SystemRunner::default();
    let _ = apply_current(&runner);
    let mut child = Command::new("pactl")
        .arg("subscribe")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("starting pactl subscribe")?;
    let stdout = child.stdout.take().context("capturing pactl subscribe")?;
    let reader = BufReader::new(stdout);
    for line in reader.lines() {
        let line = match line {
            Ok(line) => line,
            Err(_) => break,
        };
        if line.contains("card") && (line.contains("'new'") || line.contains("'change'")) {
            std::thread::sleep(std::time::Duration::from_millis(800));
            if let Err(err) = apply_current(&runner) {
                tracing::warn!("{err:#}");
            }
        }
    }
    let _ = child.wait();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use dream_core::process::{FakeRunner, Output};

    const JSON: &str = r#"[{
        "name": "bluez_card.AC_FD_93_26_54_FC",
        "active_profile": "a2dp-sink",
        "profiles": {
            "a2dp-sink": {"description": "A2DP Sink", "available": true},
            "a2dp-sink-sbc_xq": {"description": "A2DP Sink (SBC-XQ)", "available": true}
        }
    }, {
        "name": "alsa_card.pci-0000_00_1f.3",
        "active_profile": "output:analog-stereo",
        "profiles": {"output:analog-stereo": {}}
    }]"#;

    #[test]
    fn parses_only_bluez_cards_that_offer_sbc_xq() {
        let cards = parse_cards(JSON).unwrap();
        assert_eq!(cards.len(), 2);
        assert!(needs_switch(&cards[0]));
        assert!(!needs_switch(&cards[1]));
    }

    #[test]
    fn leaves_an_already_active_profile_alone() {
        let mut card = parse_cards(JSON).unwrap().remove(0);
        card.active_profile = Some(PROFILE.to_string());
        assert!(!needs_switch(&card));
    }

    #[test]
    fn switches_through_the_runner() {
        let runner = FakeRunner::new().with(
            "pactl",
            &["set-card-profile", "bluez_card.AC_FD_93_26_54_FC", PROFILE],
            Output::success(""),
        );
        let switched = apply(&parse_cards(JSON).unwrap(), &runner);
        assert_eq!(switched, vec!["bluez_card.AC_FD_93_26_54_FC"]);
    }
}
