//! Chat commands: reports from players, and kick, mute and ban for the admins named in `ADMINS`.

use fightworld_game::chat::clean_message;

use crate::AppState;
use crate::game_loop::Command;
use crate::store::{Ban, StoreError};

/// What a kicked player is told.
pub const KICKED: &str = "A moderator removed you from the game.";
/// Reports kept to what an admin can read at a glance.
const REPORTS_SHOWN: u32 = 10;
/// The longest mute an admin can give, in minutes (one week).
const MAX_MUTE_MINUTES: u32 = 7 * 24 * 60;

const PLAYER_HELP: &[&str] = &[
    "/invite <name>: ask a player into your party (up to 4). /accept or /decline an invitation.",
    "/p <message>: talk to your party. /party: who is in it. /leave: leave it.",
    "/report <name> <what happened>: tell the moderators about a player.",
    "/block <name>, /unblock <name>, /blocked: hide a player's chat on this device.",
];
const ADMIN_HELP: &[&str] = &[
    "/kick <name>: remove a player from the game.",
    "/mute <name> [minutes]: silence a player's chat (60 minutes unless told).",
    "/unmute <name>",
    "/ban <name> [hours] <reason>: bar a player, for good unless hours are given.",
    "/unban <name>",
    "/reports: the latest reports.",
    "/stats: who has been playing, and whether newcomers come back.",
];

/// Whether an account is one of the admins, written in `ADMINS` as `provider:subject`.
pub fn is_admin(admins: &[String], provider: &str, subject: &str) -> bool {
    admins.iter().any(|entry| entry.split_once(':').is_some_and(|(p, s)| p == provider && s == subject))
}

/// The admins from the `ADMINS` setting: comma-separated `provider:subject` pairs.
pub fn parse_admins(setting: &str) -> Vec<String> {
    setting
        .split(',')
        .map(str::trim)
        .filter(|entry| entry.split_once(':').is_some_and(|(p, s)| !p.is_empty() && !s.is_empty()))
        .map(str::to_string)
        .collect()
}

/// How a ban reads to the player it keeps out.
pub fn ban_message(ban: &Ban) -> String {
    let span = match ban.seconds_left {
        None => "for good".to_string(),
        Some(secs) => format!("for {}", duration(secs)),
    };
    let reason = if ban.reason.is_empty() { String::new() } else { format!(" Reason: {}", ban.reason) };
    format!("You are banned {span}.{reason}")
}

/// A span of time in its largest whole unit, rounded up.
fn duration(secs: u64) -> String {
    let (n, unit) = if secs >= 86_400 {
        (secs.div_ceil(86_400), "day")
    } else if secs >= 3_600 {
        (secs.div_ceil(3_600), "hour")
    } else {
        (secs.div_ceil(60).max(1), "minute")
    };
    format!("{n} {unit}{}", if n == 1 { "" } else { "s" })
}

/// A whole number of minutes, as "1 minute" or "12 minutes".
fn minutes(m: f64) -> String {
    let n = m.round();
    format!("{n:.0} minute{}", if n == 1.0 { "" } else { "s" })
}

/// Splits a command into its name (without the slash, lowercased) and the rest.
fn split(text: &str) -> (String, &str) {
    let text = text.trim_start_matches('/');
    match text.split_once(char::is_whitespace) {
        Some((name, rest)) => (name.to_lowercase(), rest.trim()),
        None => (text.to_lowercase(), ""),
    }
}

/// The first word, and what follows it.
fn first_word(text: &str) -> (&str, &str) {
    match text.split_once(char::is_whitespace) {
        Some((word, rest)) => (word, rest.trim()),
        None => (text, ""),
    }
}

fn store_failed(error: StoreError) -> Vec<String> {
    tracing::error!("moderation: {error:?}");
    vec!["Something went wrong on the server. Try again later.".into()]
}

/// Commands the game itself answers (parties).
const GAME_COMMANDS: &[&str] = &["invite", "accept", "decline", "leave", "party", "p"];

/// Carries out a chat command from `account_id` and returns what to tell them; `None` when the
/// command is the game's to answer.
pub async fn run(state: &AppState, account_id: i64, text: &str) -> Option<Vec<String>> {
    if GAME_COMMANDS.contains(&split(text).0.as_str()) {
        return None;
    }
    Some(match run_inner(state, account_id, text).await {
        Ok(lines) => lines,
        Err(error) => store_failed(error),
    })
}

async fn run_inner(state: &AppState, account_id: i64, text: &str) -> Result<Vec<String>, StoreError> {
    let (name, rest) = split(text);
    let admin = match state.store.identity(account_id).await? {
        Some((provider, subject)) => is_admin(&state.admins, &provider, &subject),
        None => false,
    };
    if name == "help" {
        let mut lines: Vec<String> = PLAYER_HELP.iter().map(|s| s.to_string()).collect();
        if admin {
            lines.extend(ADMIN_HELP.iter().map(|s| s.to_string()));
        }
        return Ok(lines);
    }
    if name == "report" {
        let (target, reason) = first_word(rest);
        let Some(reason) = clean_message(reason) else {
            return Ok(vec!["Write it as /report <name> <what happened>.".into()]);
        };
        let Some((target_id, target_name)) = state.store.account_by_name(target).await? else {
            return Ok(vec![format!("Nobody here is called {target}.")]);
        };
        if target_id == account_id {
            return Ok(vec!["You cannot report yourself.".into()]);
        }
        state.store.add_report(account_id, Some(target_id), &target_name, &reason).await?;
        tracing::info!(target: "telemetry", event = "report", reporter = account_id, target = target_id);
        return Ok(vec![format!("Thank you. Your report about {target_name} was sent to the moderators.")]);
    }
    let admin_commands = ["kick", "mute", "unmute", "ban", "unban", "reports", "stats"];
    if !admin_commands.contains(&name.as_str()) {
        return Ok(vec![format!("There is no /{name} command. Type /help for the list.")]);
    }
    if !admin {
        return Ok(vec![format!("Only moderators can use /{name}.")]);
    }
    if name == "stats" {
        let s = state.store.play_stats().await?;
        let back = if s.newcomers == 0 {
            "no newcomers from 1 to 8 days ago yet".to_string()
        } else {
            format!("{} of {} newcomers from 1 to 8 days ago came back a day or more later", s.returned, s.newcomers)
        };
        return Ok(vec![
            format!("Last 24 hours: {} players, {} sessions.", s.players_day, s.sessions_day),
            format!("Last 7 days: {} players, median session {}.", s.players_week, minutes(s.median_minutes_week)),
            format!("Returning: {back}."),
        ]);
    }
    if name == "reports" {
        let reports = state.store.recent_reports(REPORTS_SHOWN).await?;
        if reports.is_empty() {
            return Ok(vec!["No reports.".into()]);
        }
        return Ok(reports
            .into_iter()
            .map(|r| format!("{} ago, {} about {}: {}", duration(r.seconds_ago), r.reporter, r.target, r.reason))
            .collect());
    }
    let (target, rest) = first_word(rest);
    if target.is_empty() {
        return Ok(vec![format!("Write it as /{name} <name>.")]);
    }
    let Some((target_id, target_name)) = state.store.account_by_name(target).await? else {
        return Ok(vec![format!("Nobody here is called {target}.")]);
    };
    let line = match name.as_str() {
        "kick" => {
            state.worlds.send_all(|| Command::Kick { account_id: target_id, reason: KICKED, forfeit: true }).await;
            format!("{target_name} was removed from the game.")
        }
        "mute" => {
            let minutes = if rest.is_empty() { Some(60) } else { first_word(rest).0.parse::<u32>().ok() };
            let Some(minutes) = minutes.filter(|m| (1..=MAX_MUTE_MINUTES).contains(m)) else {
                return Ok(vec![format!("Minutes run from 1 to {MAX_MUTE_MINUTES}.")]);
            };
            // Every world keeps the mute, so moving to another does not lift it.
            state.worlds.send_all(|| Command::Mute { account_id: target_id, seconds: minutes * 60 }).await;
            format!("{target_name} is muted for {}.", duration(u64::from(minutes) * 60))
        }
        "unmute" => {
            state.worlds.send_all(|| Command::Mute { account_id: target_id, seconds: 0 }).await;
            format!("{target_name} may speak again.")
        }
        "ban" => {
            let (first, after) = first_word(rest);
            let (hours, reason) = match first.parse::<u64>() {
                Ok(hours) if hours > 0 => (Some(hours), after),
                _ => (None, rest),
            };
            let reason = clean_message(reason).unwrap_or_default();
            state.store.ban(target_id, hours.map(|h| h * 3600), &reason).await?;
            let ban = Ban { seconds_left: hours.map(|h| h * 3600), reason };
            // A kick's reason is fixed text; the ban's length and reason show when they try to come back.
            state.worlds.send_all(|| Command::Kick { account_id: target_id, reason: BANNED, forfeit: true }).await;
            tracing::info!(target: "telemetry", event = "ban", by = account_id, account = target_id);
            match ban.seconds_left {
                None => format!("{target_name} is banned for good."),
                Some(secs) => format!("{target_name} is banned for {}.", duration(secs)),
            }
        }
        "unban" => {
            state.store.unban(target_id).await?;
            format!("{target_name} may play again.")
        }
        _ => unreachable!("listed in admin_commands"),
    };
    Ok(vec![line])
}

/// What a player banned while playing is told; the length and reason show when they come back.
pub const BANNED: &str = "A moderator banned you from the game.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admins_are_read_from_provider_subject_pairs() {
        let admins = parse_admins(" github:72444, dev:Erik ,nonsense, :x");
        assert_eq!(admins, vec!["github:72444", "dev:Erik"]);
        assert!(is_admin(&admins, "github", "72444"));
        assert!(!is_admin(&admins, "google", "72444"));
    }

    #[test]
    fn durations_read_in_their_largest_unit() {
        assert_eq!(duration(5), "1 minute");
        assert_eq!(duration(3600), "1 hour");
        assert_eq!(duration(3601), "2 hours");
        assert_eq!(duration(2 * 86_400), "2 days");
    }

    #[test]
    fn median_minutes_are_whole_and_counted_right() {
        assert_eq!(minutes(0.0), "0 minutes");
        assert_eq!(minutes(1.2), "1 minute");
        assert_eq!(minutes(12.6), "13 minutes");
    }

    #[test]
    fn a_ban_says_how_long_and_why() {
        let ban = Ban { seconds_left: None, reason: "griefing".into() };
        assert_eq!(ban_message(&ban), "You are banned for good. Reason: griefing");
        let ban = Ban { seconds_left: Some(7200), reason: String::new() };
        assert_eq!(ban_message(&ban), "You are banned for 2 hours.");
    }

    #[test]
    fn commands_split_into_a_name_and_the_rest() {
        assert_eq!(split("/Report  Bo said bad things"), ("report".into(), "Bo said bad things"));
        assert_eq!(split("/help"), ("help".into(), ""));
    }
}
