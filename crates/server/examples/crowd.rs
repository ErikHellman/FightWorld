//! A crowd of scripted players for playtesting alone. Each signs in with the dev login, joins a
//! running server and fights whoever is nearest with the balance harness's fighter (it rolls out
//! of telegraphed heavy moves, and Knights block shots), staying near a rally point: a player
//! named with `--near`, or the village plaza.
//!
//! cargo run -p fightworld-server --example crowd -- --url http://localhost:8080 --bots 12 [--near NAME]
//!
//! The server needs DEV_LOGIN=true. Ctrl-C stops the crowd; its characters stand for the reconnect
//! grace, then fall as anyone who quits outside the tavern does.

use std::collections::HashMap;
use std::time::Duration;

use fightworld_game::balance::{View, Windup, Windups, decide};
use fightworld_game::tavern::in_room;
use fightworld_game::world::MoveInput;
use fightworld_protocol::{
    Appearance, Character, ClassId, ClientMsg, EntityInfo, EntityState, Event, FLAG_DEAD, Gender, SelfState,
    ServerMsg, decode, encode,
};
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

/// Foes nearer than this to a bot are fought ...
const SIGHT: f32 = 20.0;
/// ... if they stand this close to the rally point; the tavern door, 21 m off, stays out of reach.
const LEASH: f32 = 15.0;
/// A bot with nobody to fight walks back until it is this close to the rally point.
const HOME: f32 = 5.0;
/// How long a bot whose connection failed waits before trying again.
const RETRY: Duration = Duration::from_secs(3);

struct Options {
    url: String,
    bots: usize,
    near: Option<String>,
}

fn options() -> Result<Options, String> {
    let mut options = Options { url: String::new(), bots: 12, near: None };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let value = args.next().ok_or_else(|| format!("{arg} needs a value"))?;
        match arg.as_str() {
            "--url" => options.url = value.trim_end_matches('/').to_string(),
            "--bots" => options.bots = value.parse().map_err(|_| format!("--bots takes a number, not {value}"))?,
            "--near" => options.near = Some(value),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    if options.url.is_empty() {
        return Err("--url is required".into());
    }
    Ok(options)
}

#[tokio::main]
async fn main() {
    let options = match options() {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}\nusage: crowd --url http://localhost:8080 [--bots 12] [--near NAME]");
            std::process::exit(2);
        }
    };
    let mut crowd = Vec::new();
    for (i, &class) in ClassId::ALL.iter().cycle().take(options.bots).enumerate() {
        let (url, near, name) = (options.url.clone(), options.near.clone(), format!("Crowd{}", i + 1));
        crowd.push(tokio::spawn(async move {
            loop {
                match play(&url, &name, class, near.as_deref()).await {
                    Ok(()) => eprintln!("{name}: the server closed the connection"),
                    Err(error) => eprintln!("{name}: {error}"),
                }
                tokio::time::sleep(RETRY).await;
            }
        }));
        // Arrivals a moment apart, so the server does not take a dozen sign-ins at once.
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    println!("{} bots playing at {}; Ctrl-C stops them", options.bots, options.url);
    for bot in crowd {
        let _ = bot.await;
    }
}

/// Signs in, joins, and plays until the connection ends.
async fn play(url: &str, name: &str, class: ClassId, near: Option<&str>) -> Result<(), String> {
    let http = reqwest::Client::new();
    let login = http
        .post(format!("{url}/auth/dev"))
        .json(&serde_json::json!({ "name": name }))
        .send()
        .await
        .map_err(|e| format!("cannot reach {url}: {e}"))?;
    if login.status() != reqwest::StatusCode::NO_CONTENT {
        return Err(format!("the dev login answered {} (is DEV_LOGIN=true?)", login.status()));
    }
    let cookie = login
        .headers()
        .get_all(reqwest::header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .filter_map(|value| value.split(';').next())
        .find(|pair| pair.starts_with("fw_session="))
        .ok_or("the dev login set no session cookie")?
        .to_string();
    let appearance = Appearance { class, color_scheme: 0, show_headgear: true, show_back: true };
    let character = Character { name: name.to_string(), gender: Gender::They, appearance };
    let saved = http
        .put(format!("{url}/api/character"))
        .header(reqwest::header::COOKIE, &cookie)
        .json(&character)
        .send()
        .await
        .map_err(|e| format!("cannot reach {url}: {e}"))?;
    if !saved.status().is_success() {
        return Err(format!("saving the character answered {}", saved.status()));
    }

    let mut request =
        format!("{}/ws", url.replacen("http", "ws", 1)).into_client_request().map_err(|e| e.to_string())?;
    request.headers_mut().insert("cookie", cookie.parse().map_err(|_| "the session cookie is not a header")?);
    let (ws, _) = tokio_tungstenite::connect_async(request).await.map_err(|e| format!("the game socket: {e}"))?;
    let (mut sink, mut stream) = ws.split();
    let mut mind = Mind::new(class, near);
    // One input a tick, as a client sends.
    let mut ticker = tokio::time::interval(Duration::from_millis(50));
    loop {
        tokio::select! {
            frame = stream.next() => match frame {
                Some(Ok(Message::Binary(bytes))) => match decode::<ServerMsg>(&bytes) {
                    Ok(ServerMsg::Rejected { reason }) => return Err(format!("turned away: {reason}")),
                    Ok(msg) => mind.learn(msg),
                    Err(e) => return Err(format!("a message it could not read: {e}")),
                },
                Some(Ok(Message::Close(_))) | None => return Ok(()),
                Some(Ok(_)) => {}
                Some(Err(e)) => return Err(e.to_string()),
            },
            _ = ticker.tick() => {
                if let Some(input) = mind.input() {
                    sink.send(Message::Binary(encode(&input).into())).await.map_err(|e| e.to_string())?;
                }
            }
        }
    }
}

/// What a bot knows of the world, and its next move.
struct Mind {
    class: ClassId,
    /// Whom it gathers round, lower-cased.
    near: Option<String>,
    id: u32,
    seq: u32,
    infos: HashMap<u32, EntityInfo>,
    seen: Vec<EntityState>,
    you: Option<SelfState>,
    /// Events heard since the last snapshot, read together with it.
    heard: Vec<Event>,
    windups: Windups,
}

impl Mind {
    fn new(class: ClassId, near: Option<&str>) -> Self {
        Self {
            class,
            near: near.map(str::to_lowercase),
            id: 0,
            seq: 0,
            infos: HashMap::new(),
            seen: Vec::new(),
            you: None,
            heard: Vec::new(),
            windups: Windups::default(),
        }
    }

    fn learn(&mut self, msg: ServerMsg) {
        match msg {
            ServerMsg::Welcome { your_id, .. } => self.id = your_id,
            ServerMsg::Spawned { info } | ServerMsg::Changed { info } => {
                self.infos.insert(info.id, info);
            }
            ServerMsg::Despawned { id } => {
                self.infos.remove(&id);
            }
            ServerMsg::Events { events } => self.heard.extend(events),
            ServerMsg::Snapshot { you, entities, .. } => {
                // A snapshot comes every tick, so the moves under way age by one.
                self.windups.hear(&std::mem::take(&mut self.heard), &entities);
                self.you = Some(you);
                self.seen = entities;
            }
            _ => {}
        }
    }

    /// Where it gathers: the named player when in sight and out of the tavern, else the plaza.
    fn rally(&self) -> (f32, f32) {
        let named = self.near.as_ref().and_then(|name| {
            self.seen.iter().find(|s| self.infos.get(&s.id).is_some_and(|info| info.name.to_lowercase() == *name))
        });
        match named {
            Some(s) if !in_room(s.x, s.z) => (s.x, s.z),
            _ => (0.0, 0.0),
        }
    }

    /// The next input; `None` until it has been placed, and while it lies dead.
    fn input(&mut self) -> Option<ClientMsg> {
        let you = self.you.as_ref()?;
        let me = self.seen.iter().find(|s| s.id == self.id)?;
        if me.flags & FLAG_DEAD != 0 {
            return None;
        }
        let rally = self.rally();
        let from = |x: f32, z: f32, s: &EntityState| (s.x - x).hypot(s.z - z);
        let foe = self
            .seen
            .iter()
            .filter(|s| s.id != self.id && s.flags & FLAG_DEAD == 0 && self.infos.contains_key(&s.id))
            .filter(|s| from(me.x, me.z, s) <= SIGHT && from(rally.0, rally.1, s) <= LEASH)
            .min_by(|a, b| from(me.x, me.z, a).total_cmp(&from(me.x, me.z, b)));
        let step = match foe {
            Some(foe) => {
                let max = self.infos.get(&self.id).map_or(me.hp, |info| info.max_hp).max(1) as f32;
                let threats: Vec<Windup> = self.windups.all().iter().filter(|t| t.by != self.id).copied().collect();
                decide(&View {
                    class: self.class,
                    me,
                    you,
                    health: me.hp as f32 / max,
                    foe: Some(foe),
                    allies: &[],
                    threats: &threats,
                    dodges: true,
                })
            }
            None => home(me, rally),
        };
        self.seq += 1;
        Some(ClientMsg::Input {
            seq: self.seq,
            move_x: step.move_x,
            move_z: step.move_z,
            aim_x: step.aim_x,
            aim_z: step.aim_z,
            action: step.action,
        })
    }
}

/// Walking back to the rally point, then waiting there.
fn home(me: &EntityState, (x, z): (f32, f32)) -> MoveInput {
    let (dx, dz) = (x - me.x, z - me.z);
    let distance = dx.hypot(dz);
    let (move_x, move_z) = if distance > HOME { (dx / distance, dz / distance) } else { (0.0, 0.0) };
    MoveInput { seq: 0, move_x, move_z, aim_x: move_x, aim_z: move_z, action: Default::default() }
}
