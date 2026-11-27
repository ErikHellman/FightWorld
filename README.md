# FightWorld

A multiplayer PvPvE fighting game in a cute fantasy setting, built with KayKit models.

- `crates/protocol` — client/server messages (MessagePack); generates TypeScript types
- `crates/game` — the simulation, free of I/O
- `crates/server` — HTTP, WebSocket sessions and the 20 Hz game loop
- `client` — Three.js browser client
- `docs/superpowers` — design spec and implementation plans

## Run with Docker

```bash
cp .env.example .env
docker compose up --build
```

Open http://localhost:8080 in two browser tabs.

`.env.example` turns the dev login on, which lets anyone sign in under any name. Two tabs on the same address share one sign-in; open the second at http://127.0.0.1:8080 to play two characters. Set `DEV_LOGIN=false` before anyone else can reach the server.

## Host a playtest

1. Choose the address players will open and set it as `PUBLIC_URL` in `.env`, for example `https://fightworld.example.com`. Sign-in cookies are marked secure when it starts with `https://`.
2. Serve that address over HTTPS from something that forwards to port 8080 and passes WebSocket upgrades through; with Caddy that is `reverse_proxy localhost:8080`. Set `CLIENT_IP_HEADER=X-Forwarded-For` so the guest limit (see [Accounts and characters](#accounts-and-characters)) counts each player's address rather than the proxy's. Leave it empty when nothing sits in front of the server: players could then write the header themselves.
3. Set `DEV_LOGIN=false`, choose a new `POSTGRES_PASSWORD`, and set up at least one sign-in provider (below).

   A `db-data` volume that already exists keeps the password it was created with, so a new `POSTGRES_PASSWORD` locks the server out of its database. Pick one of these:
   - Keep the old password in `.env`.
   - Change it inside the database first, with `docker compose exec db psql -U fightworld -c "ALTER USER fightworld PASSWORD '…'"`, then set the same value in `.env`.
   - Start empty with `docker compose down -v`. This deletes the volume, and every character with it.
4. Run `docker compose up --build -d`. Characters live in the `db-data` volume and survive restarts and rebuilds.

A provider shows on the sign-in screen only when both of its values are set. After changing `.env`, run `docker compose up -d` again.

### Google sign-in

1. In the [Google Cloud console](https://console.cloud.google.com/) create a project, then set up its **OAuth consent screen** for **External** users. While the app is in testing, add each player's Google account as a test user, or publish the app.
2. Under **Credentials → Create credentials → OAuth client ID**, choose **Web application** and add `<PUBLIC_URL>/auth/google/callback` as an authorised redirect URI.
3. Put the client ID and secret in `GOOGLE_CLIENT_ID` and `GOOGLE_CLIENT_SECRET`.
4. Optionally, upload `client/public/brand/oauth-logo.png` as the app logo under **Branding**. Google may ask to verify the app before it shows a logo to users outside the test list.

### GitHub sign-in

1. Under **GitHub → Settings → Developer settings → OAuth Apps → New OAuth App**, set the homepage URL to `PUBLIC_URL` and the authorization callback URL to `<PUBLIC_URL>/auth/github/callback`.
2. Generate a client secret, then put the client ID and secret in `GITHUB_CLIENT_ID` and `GITHUB_CLIENT_SECRET`.
3. Optionally, upload `client/public/brand/oauth-logo.png` as the app logo.

The logo artwork is in `client/public/brand`: the `.svg` files are the masters, `logo-small.svg` is the shield-only version for 16 px, and `logo-wordmark.svg` adds the name.

## Deploy to Fly.io

`fly.toml` runs the Docker image on one [Fly.io](https://fly.io) Machine, served over HTTPS, and keeps characters in Fly Managed Postgres. You need [flyctl](https://fly.io/docs/flyctl/install/) and a Fly.io account (`fly auth login`).

Every world runs in a single server process (see [Worlds](#worlds)), so the app must run on exactly one Machine. Two Machines would be two separate servers, with players sent to either at random and the same character able to play on both at once.

1. Choose an app name; it must be unique across Fly.io. In `fly.toml`, set `app` to it and `PUBLIC_URL` to `https://<app>.fly.dev`. Then create the app:

   ```bash
   fly apps create <app>
   ```

2. Create the database in the app's region. Managed Postgres is only offered in some regions, which is why `fly.toml` uses `ams` (Amsterdam) and not `arn` (Stockholm). The smallest plan is plenty for a playtest; see [pricing](https://fly.io/docs/about/pricing/).

   ```bash
   fly mpg create --name <app>-db --region ams --pg-major-version 17
   ```

3. Attach the database, using the cluster ID from `fly mpg list`. This stores its address as the `DATABASE_URL` secret. Keep the cluster's PgBouncer pool mode at **Session** (the default): the server runs its migrations under an advisory lock and uses prepared statements, and neither works in Transaction mode.

   ```bash
   fly mpg attach <cluster-id> -a <app>
   ```

4. Set up at least one sign-in provider as in [Google sign-in](#google-sign-in) and [GitHub sign-in](#github-sign-in), using `https://<app>.fly.dev` as `PUBLIC_URL`, and store its values as secrets:

   ```bash
   fly secrets set --stage GITHUB_CLIENT_ID=… GITHUB_CLIENT_SECRET=…
   ```

5. Deploy. `--ha=false` stops Fly creating a second Machine on the first deploy.

   ```bash
   fly deploy --ha=false --build-arg FIGHTWORLD_VERSION=$(git describe --always --dirty)
   ```

   The build arg names the commit in the version line at the foot of every menu and panel. Without it the line still shows when the build was made.

6. Run `fly logs` and look for `database=true` and your providers in the startup line, then `fly open`.

Later deploys are just `fly deploy --build-arg FIGHTWORLD_VERSION=$(git describe --always --dirty)`. Each one restarts the server. Players online are told "The server is restarting. You'll be back in a moment.", saved where they stand (nobody pays the price of quitting), and disconnected with WebSocket close code 1012. Their game then shows "Reconnecting…" and keeps trying to come back with the same character into the same world, waiting from 1 up to 10 seconds between tries, for up to two minutes; most deploys are back well within that. What is not saved still starts over: the monsters, anything lying on the ground, parties, mutes, the champion and the world log, and characters return to where a saved character starts. A player who was mid-fight comes back with what they had at that moment. Without a database the restart also forgets every account, so players land at the sign-in screen instead. `kill_timeout` in `fly.toml` (30 s) leaves ample time for the saves; the server waits at most 5 seconds for them and 3 more for the goodbyes. If `fly status` ever shows more than one Machine, run `fly scale count 1`.

### Deploy from GitHub

`.github/workflows/release.yml` runs `fly deploy` each time a GitHub release is published, and can also be started by hand from the Actions tab. It needs a deploy token for the app, stored as the `FLY_API_TOKEN` secret of the `production` environment. Do the steps above once by hand first. The app's own secrets (`DATABASE_URL`, sign-in providers) stay in Fly and are not needed in GitHub.

```bash
gh api -X PUT repos/{owner}/{repo}/environments/production
```

```bash
fly tokens create deploy -a <app> -n github-actions -x 8760h | gh secret set FLY_API_TOKEN --env production
```

The token lasts a year; run the same command again to replace it. To release, set `version` in `Cargo.toml` to the new number (and run `cargo update --workspace` so `Cargo.lock` follows), merge that to `main`, then tag and publish:

```bash
gh release create v0.2.2 --generate-notes
```

Things to know:

- **Idle stop.** When nobody has been connected for a few minutes, Fly stops the Machine, and it starts again on the next visit after a few seconds. Characters are saved on the way down; the monsters and anything on the ground start over. To keep the world running, set `auto_stop_machines = "off"` and `auto_start_machines = false` in `fly.toml`.
- **Your own domain.** Run `fly certs add play.example.com` and follow its DNS instructions. Then set `PUBLIC_URL` in `fly.toml` to the new address, change the redirect URLs at each sign-in provider to match, and run `fly deploy`.
- **Machine size.** `shared-cpu-1x` with 512 MB is meant for a small playtest. If the Machine's metrics in the Fly dashboard show CPU throttling, or the game stutters with many players, run `fly scale vm shared-cpu-2x` (or a `performance` size) and `fly scale memory 1024`.
- **Another Postgres host.** Any PostgreSQL works: run `fly secrets set DATABASE_URL=postgres://…`. The server connects over TLS when the database offers it; add `?sslmode=require` to refuse unencrypted connections. With `require` it does not check the server's certificate.
- **Without a database** the server keeps characters in memory, and every idle stop or deploy wipes them.

## The world

The server generates the world (hills, creeks, forest edge, buildings) from `WORLD_SEED` and sends it to each client on join. The same seed always gives the same world. Movement rules exist twice, in `crates/game/src/map.rs` and `client/src/game/prediction.ts`; change them together.

## Worlds

One server can run several worlds side by side: `WORLDS` (1 to 8, default 1) sets how many. Each is the same land from `WORLD_SEED` with a game loop of its own, so it has its own players, monsters, champion, chat, parties and world log. They are named, in order, Ashvale, Brightmoor, Cinderfell, Dewhollow, Emberglen, Frostmere, Goldmeadow and Hollowbrook. Accounts, characters and saves are shared, and so is the leaderboard: it ranks every character, and its dot marks those online in any world.

With more than one world the lobby shows a picker with each world's name and how many are in it, and offers the world this browser last entered, or else the fullest one that still has room, so players find each other. `WORLD_CAPACITY` (default 60) is how many characters a world takes in; a full world cannot be picked, and the server turns away anyone who tries, except a character already in it. `GET /api/worlds` lists the worlds as `[{ id, name, online, capacity }]`, and the game socket is opened as `/ws?world=<id>` (the first world when no id is given; an unknown one is refused).

A character is in one world at a time. A second window in the same world takes the character over, as before; a window that asks for another world is refused while the character is still in the first, whether played or lingering after a dropped connection. Leaving from the tavern, or letting the 10-second grace run out, frees it; the next world then starts from exactly what it left with, even before that save has been written. The moderation commands reach a player in whichever world they are, and a mute holds in every world. With one world nothing of this shows: there is no picker, and everything works as it always has. The worlds live in `crates/server/src/worlds.rs`.

## Accounts and characters

Players sign in with Google or GitHub (or the dev login when `DEV_LOGIN=true`), or press **Play as guest**, and create one character: name, class, pronoun, colour scheme and whether headgear and a cape or pack are shown. Accounts, sessions and characters are stored in PostgreSQL, which `docker compose` starts alongside the server. Without `DATABASE_URL` the server keeps them in memory and forgets them on restart.

To offer Google or GitHub sign-in, see [Host a playtest](#host-a-playtest).

### Guests

**Play as guest** creates an account with provider `guest` and a random subject, and signs the browser in to it like any other sign-in. A guest's character is saved like anyone's, but only that browser's session cookie reaches it: sessions last 30 days, and signing out or clearing cookies loses the character (the lobby asks before signing a guest out).

The lobby offers a guest the sign-in providers under **Keep your character**. Signing in from the guest session moves the guest account onto that Google or GitHub identity, character and all. If the identity already has an account, the player is signed in to that one instead and the guest character stays behind; the menu says which happened.

- `GUEST_PLAY=false` removes the button and the `/auth/guest` route. It is on by default.
- One address may start 5 guests an hour (`GUESTS_PER_HOUR` in `crates/server/src/config.rs`); the count is kept in memory and forgotten on restart. IPv6 addresses count per /64. Behind a reverse proxy set `CLIENT_IP_HEADER` to the header that carries the player's address (`Fly-Client-IP` on Fly.io, which `fly.toml` sets; `X-Forwarded-For` behind Caddy or nginx, whose last entry is used).
- Every hour, and at startup, the server deletes guest accounts created over 30 days ago that have not played for 30 days and whose character is below level 5, with their characters and sessions (`crates/server/src/guest.rs`). Their session has expired by then, so nobody could have reached them. Guests at level 5 or above stay, so the leaderboard keeps them.
- Moderation treats guests like everyone else: `/ban`, `/kick`, `/mute` and `/report` work by character name, and `ADMINS` could name one as `guest:<subject>`. A banned guest can start a new guest, but only as often as the limit above allows; turn `GUEST_PLAY` off if that is being abused.

## Moderation and new players

Players under level 5 cannot hurt other players or be hurt by them, and players more than 10 levels apart cannot hurt each other; attacks and shots pass them by, and their nameplates read "safe". Monsters fight everyone. `PVP_MIN_LEVEL` and `PVP_MAX_LEVEL_GAP` change the numbers (`crates/game/src/pvp.rs`). A new character also gets a short "First steps" checklist, kept in the browser, until it reaches level 5 or the player hides it.

## Parties

Up to 4 players fight as a party: `/invite <name>` asks someone in, they `/accept` or `/decline` within a minute, `/p <message>` talks to the party alone, `/party` lists it and `/leave` leaves it. The first member leads; when they leave, the next one does, and a party left with one member ends. Members cannot hurt each other, see each other green on the minimap and their nameplates, and follow each other's health in a list under the minimap. The XP a member earns from a kill is pooled and split evenly among the members within 40 m of it (`crates/game/src/party.rs`), so a party earns what its members would alone, and the one who stayed back to heal gets a share too. Loot stays free for all. Parties last while their members are in the world; a member who leaves the game leaves the party.

Chat commands, listed in the game by `/help`:

| Command | Who | What it does |
|---|---|---|
| `/invite`, `/accept`, `/decline`, `/p`, `/party`, `/leave` | everyone | Parties, above |
| `/report <name> <what happened>` | everyone | Stores a report for the admins |
| `/block <name>`, `/unblock <name>`, `/blocked` | everyone | Hides a player's chat in this browser |
| `/kick <name>` | admins | Removes the player as if they quit outside the tavern |
| `/mute <name> [minutes]`, `/unmute <name>` | admins | Silences their chat (60 minutes by default) until the server restarts or the time is up |
| `/ban <name> [hours] <reason>`, `/unban <name>` | admins | Keeps the account out, for good unless hours are given |
| `/reports` | admins | The 10 latest reports |
| `/stats` | admins | Players and sessions in the last day and week, median session length, and how many newcomers came back |

Admins are named in `ADMINS` as comma-separated `provider:subject` pairs, for example `ADMINS=github:72444`. For GitHub the subject is the numeric user id (`https://api.github.com/users/<login>` shows it as `id`); for Google it is the account's `sub`; for the dev login it is the lowercased name; for a guest it is a random token. On Fly.io set it with `fly secrets set ADMINS=…`.

The server also writes `telemetry` lines to its log (`fly logs`): `session_start` and `session_end` with the account, level and seconds played, `death` with the level and what killed the player, `report` and `ban`, and `guest_created` and `guest_linked` (a guest who signed in to keep their character). Sessions are also stored in the `play_sessions` table that `/stats` reads.

### Crash reports, analytics and feedback (Vaka)

The game reports to [Vaka](https://vaka.fly.dev) in two projects: `fightworld-web` for the browser and `fightworld-server` for the server. Both are filed under the same release, the tag or commit in `FIGHTWORLD_VERSION`.

- **Browser** (`client/src/telemetry.ts`): uncaught errors with breadcrumbs, pageviews, page-load performance for one visit in ten, and the events `signed_in`, `character_created`, `enter_world` and `game_end`. Nothing is sent from `localhost`.
- **Feedback**: players send it from the menu, or from **Send feedback** at the foot of the in-game settings, with an optional email and a screenshot of the game they can leave out. After an uncaught error the game asks what happened, at most once every ten minutes.
- **Server** (`crates/server/src/vaka.rs`): panics, `error!` lines as errors, the rest of the log as breadcrumbs, and every `telemetry` line above as an analytics event with its fields. It reports only when `VAKA_KEY` is set, which `fly.toml` does; local runs and tests send nothing.
- **Source maps**: give the repository a `VAKA_TOKEN` secret (a Vaka API token with write access) and each release uploads the client's source maps, so browser stack traces point at the TypeScript. Without it, crash reports show minified code.

The store tests also run against PostgreSQL when a database is given:

```bash
TEST_DATABASE_URL=postgres://postgres:test@localhost:5433/postgres cargo test -p fightworld-server --test store
```

They delete idle guest accounts, so point them at a database of their own, not one players use.

## Playing

| Keyboard and mouse | Controller (Xbox / PlayStation) | Action |
|---|---|---|
| Click the game | n/a | Capture the mouse (Esc frees it) |
| Mouse | Right stick | Look around; the character faces where you look as soon as it moves or attacks |
| W A S D | Left stick | Move relative to the camera; A and D strafe. A light push on the stick walks slower |
| Left click (hold) | RT / R2 (hold) | Basic attack toward the crosshair |
| Right click, Q, E | LT, LB, RB / L2, L1, R1 | The three class skills, toward the crosshair |
| Space | A / ✕ | Dodge roll the way you move (brief invulnerability) |
| Mouse wheel | n/a | Zoom |
| F | X / □ | Pick up what lies at your feet |
| F (at the innkeeper) | X / □ (at the innkeeper) | Trade, or leave the game safely. On a pad the D-pad picks a ware, a bag cell or the leave button, A / ✕ buys, sells or leaves, B / ○ closes |
| I | Y / △ | Inventory, which frees the mouse: click to wear or drink, right-click to drop. On a pad the D-pad picks a cell, A / ✕ wears or drinks, X / □ drops, B / ○ closes |
| 1, 2 | D-pad ← / → | Drink a health or resource potion |
| Enter | n/a | Chat with everyone: type, Enter sends, Esc cancels. `/help` lists the chat commands |
| Tab | View / Share | Show or hide the leaderboard |
| M | n/a | Minimap: small, large, hidden |
| O | Menu / Options | Settings: volume (master, music, effects, ambience, interface), mute when the tab is hidden, screen shake, damage numbers; **Graphics**: quality Low / Medium / High (how sharp the picture is, how far you see before the fog; changes at once, except smoothed edges, which change on the next load; the first visit picks Low on a device with few cores, Medium otherwise) and a frames-per-second readout; **Controls**: click an action, then press its new key (Esc cancels). Every key in this table can be moved except Esc and the mouse buttons; a key another action has swaps with it, and the right-click skill can also get a key of its own (Backspace takes it off again). **Reset keys to defaults** puts them all back, and every hint on screen names your keys. On a pad the D-pad picks a row, ← / → turns a volume or the quality, A / ✕ ticks a box, B / ○ closes |
| T | n/a | Talents, which frees the mouse: click one to choose it |
| L, or click its header | D-pad ↓ | Collapse or open the world log, which lists who slew whom. Collapsed, it still shows each player's death and each boss brought down for a few seconds |

Any controller the browser reports through the Gamepad API works. The on-screen hints follow whatever you last touched: the key names for keyboard and mouse, the button names printed on an Xbox, PlayStation or Switch pad (other pads get Xbox names), or the on-screen buttons on a touch screen. In the lobby the D-pad moves between the buttons and A / ✕ presses one; signing in and creating a character still need a keyboard (on a phone, its on-screen one). Browsers only reveal a controller after one of its buttons is pressed while the page has focus.

On a phone or tablet the game switches to touch controls with the first touch (and starts with them on a screen without a mouse); nothing is captured and the page does not scroll or zoom under your fingers. A thumb on the left half of the screen brings up a stick where it lands: move it to walk, a light push walks slower, and dragging past the rim pulls the stick along. A finger dragged on the right half looks around like the mouse. The skill bar moves to the bottom right as buttons, with their cooldowns: **Attack** (hold), the three skills, **Dodge**, the two potions, **Use** (pick up, or trade at the innkeeper) and **Bag** (inventory). **☰** at the top left opens settings, chat, talents, the leaderboard, the minimap and the world log. Moving, looking and a button work at the same time. Menus are tapped: tap a bag cell to wear or drink it, hold a finger on it to drop it, and tap the world to close a menu or the chat. Landscape fits best on a phone.

Sound starts with your first click, tap or key press (browsers keep a page silent until then; a controller press does not count). Fights are heard where they happen on screen and fade out by 40 m; settings are saved in the browser. Music follows where you are (village, meadow, farm, temple, graveyard, wilds, forest edge, tavern), the time of day and the rain; it builds when monsters close in and in fights, turns to the boss song near the Skeleton Golem or the Black Knight, fills the tavern as players come in, and plays only the area's tune on a music box while you are dead. The songs are written as data in `client/src/music/songs/` and played by a small synth in the browser; there are no music files.

Skills cost the blue resource, which refills by itself, and unlock at levels 1, 3 and 6. Levels go to 30; XP from a kill is shared by everyone who hurt the victim, by damage dealt and by level difference. Monsters drop gold, potions, valuables and class gear; anything on the ground is free for all for two minutes. Dying costs half your gold, half your bag slots and one or two worn items (never your starter weapon); you respawn after 5 seconds with 3 seconds of protection that ends when you attack. If your connection drops, your character stands where it was for 10 seconds; come back in time and you carry on, otherwise it dies with the usual losses. Signing out outside the tavern counts as quitting. Level, XP, gold, kills and items are saved on death, every minute, when you leave and when the server stops. Numbers live in `crates/game/src/combat/defs.rs` (skills), `crates/game/src/items/` (items and loot) and `crates/game/src/progress.rs` (levels).

Bosses have a 4% chance per item they drop to drop a legendary instead (orange): a weapon for each class and the Golem Heart trinket, stronger than any epic. The shop never sells them. At levels 10 and 20 a talent opens: press T and pick Might (+8% damage), Vigor (+10% health) or Focus (+1.5 resource per second). The first pick at each tier is free anywhere; changing it is free but only in the tavern. Talents are saved with the character (`crates/game/src/talents.rs`).

The tavern on the south side of the village plaza is a safe place: walk in through its door and nobody can fight or be hurt, and monsters lose interest. The innkeeper behind the bar sells potions and common and rare gear for your class, and buys anything you carry for its value, and sells for twice that. Leaving from the tavern costs nothing, whether by **Leave the game** in the innkeeper's panel, by closing the tab or by signing out; it saves your character and ends the session with nothing lost. Quitting outside the tavern costs the death losses. Walking back out gives 3 seconds of protection. The room's layout lives in `crates/game/src/tavern.rs` and `layout.rs`; shop prices in `crates/game/src/items/defs.rs` (`ItemDef::price`).

## The world around you

A bridge crosses each creek near the village; on it nobody wades. A day lasts 24 minutes (dawn 3, day 12, dusk 3, night 6): the sky, the sun and the fog follow it, lanterns glow on the buildings after dark, and the clock at the top left shows the time, a day counted as 24 hours from dawn at 05:00. A few times an hour it rains for three to six minutes, which changes only how the world looks. The server keeps the time and the weather and tells every client. Day lengths live in `crates/game/src/clock.rs`, the weather in `crates/game/src/weather.rs`, bridges in `crates/game/src/bridges.rs`.

The minimap at the top right shows the whole world: hills, creeks, bridges, buildings (the tavern in gold), you as an arrow, and the players (white) and monsters (red) near you. Deaths are told at the top left: every player's, and the Necromancer's, the Skeleton Golem's and the Black Knight's when a player brings one down. The leaderboard lists the 20 highest characters by level and then XP, with class, player kills and a dot for those in a world now, whether or not they are online; it updates as it changes. Chat is one channel for everyone in the world: messages are cut to 200 characters, stripped of control and invisible characters, and limited to four at once and one more every two seconds (`crates/game/src/chat.rs`).

## Monsters

While anyone is online the world fills with monsters, about 40 with one player and up to 60 with more, a tenth more at night:

- **Graveyard:** Skeleton Minions, Rogues, Warriors and Mages, the occasional Necromancer and one Skeleton Golem.
- **Wilds:** Orc Raiders and Orc Brutes; at night, Werewolves.
- **Forest edge:** Plant Warriors.
- **Anywhere:** the Black Knight, rare and roaming.

Every 20 minutes while anyone is online, a champion arrives out of sight of every player: a Skeleton Golem or a Black Knight three levels above its kind, named "Champion …". Everyone is told which direction it came from, and it is marked in orange on the minimap, where it was last seen, until it falls. Only one is abroad at a time, and a joiner hears of the one already out (`crates/game/src/world/champions.rs`).

Monsters are stronger the farther from the village they live and a level higher at night. They notice players who come close, or who hit them, and fight until one side is dead or the player disappears. Every monster is slower than a player. A day lasts 24 minutes, six of them night. Monster numbers live in `crates/game/src/monsters/defs.rs`, spawning numbers in `crates/game/src/monsters/spawn.rs`. The flat test world (no `WORLD_SEED`) has no monsters.

### The Crypt

The western crypt in the graveyard has a door: walk into it and you go down into the Crypt, a walled room far beyond the world that belongs to you and your party alone. Each party (or a player on their own) that goes in gets a room of its own; party members who come to the door while their party's room is open join it, and nobody else ever can, so groups never meet inside. Monsters inside fight only those in their room, nothing outside reaches in, and players inside cannot hurt each other. The minimap is hidden there, the room is lit by cold torches, and the music is the graveyard's.

A run is three waves of graveyard monsters at the level of the highest player inside, then the Crypt Golem, a Skeleton Golem two levels above them; each player beyond the first adds one monster to every wave and half again to the Golem's health. The first wave rises 4 seconds after someone steps in and each next one 5 seconds after the last falls. When the Golem falls the room is cleared for good, and a hoard of boss loot spills where it stood besides the Golem's own (the legendary chance applies to both). XP is shared as in the world. The door out is in the south wall and leads back to the graveyard, with the usual 3 seconds of protection; dying inside rises outside as anywhere else, and quitting or a dropped connection inside costs what it costs outside the tavern.

There are 8 rooms in each world; when all are in use the door says so. A room that has stood empty for 30 seconds is shut: its monsters and whatever lies on its floor go. A character may come back into a room it has been in while that room is open, but going into any other room has to wait 10 minutes from the last time it went in, so the same character cannot clear one room after another. Inside, the server says what is coming in the chat. The numbers live in `crates/game/src/crypt.rs`, the runs in `crates/game/src/world/dungeon.rs` and the rooms' furniture in `crates/game/src/layout.rs`.

## Develop

```bash
DEV_LOGIN=true cargo run -p fightworld-server
```

```bash
cd client && npm install && npm run dev
```

Vite serves the client with hot reload and proxies `/ws` to the server on port 8080.

`http://localhost:5173/fx.html` (dev server only, not in the production build) is the effects gallery: dummy fighters play every move, projectile, status, death, respawn and level-up through the game's own effect code. `?play=Mage:2` plays one move on load and `?speed=0.25` slows time; in the browser console, `gallery.advance(0.3)` steps time by hand.

The gallery plays each move's sounds too, and its Sounds section has a button for every sound (ambience beds switch on and off); click the page once first.

`http://localhost:5173/music.html` (dev server only) is the jukebox: pick an area, set night, rain, intensity, boss, death and the tavern crowd, and fire the level-up fanfare or the boss's fall, to hear every song and arrangement without playing. Click the page once first. In the console, `jukebox.set({ area: 'farm', night: 1 })` turns the knobs and `jukebox.state()` says what is playing.

### Playtest alone

With a server running with `DEV_LOGIN=true`, a crowd of scripted players joins and brawls on the village plaza:

```bash
cargo run -p fightworld-server --example crowd -- --url http://localhost:8080 --bots 12
```

Start that server with `PVP_MIN_LEVEL=1`, or the level-1 bots cannot hurt each other (see [Moderation and new players](#moderation-and-new-players)). They play every class in turn as `Crowd1`, `Crowd2`, …, fight whoever is nearest (you too), roll out of telegraphed heavy moves and, as Knights, block shots. `--near <name>` gathers them round that player instead of the plaza. New characters start at level 1, so the crowd uses each class's attack, first skill and dodge until it levels. Ctrl-C stops them; their characters stand for the 10-second reconnect grace, then fall.

Add `?stats` to the game's address (`http://localhost:8080/?stats`) for a corner readout: frames a second, the slowest and 95th-percentile frame of the last 5 seconds, frames over 50 ms since joining, and what the renderer draws. `fightworldStats()` in the browser console returns the same numbers.

## Test

```bash
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --check
```

```bash
cd client && npm run typecheck && npm test
```

`crates/server/tests/bots.rs` plays the game over real sockets: bots fight, die, loot and crowd a living world. `cargo test -p fightworld-protocol` also regenerates `client/src/protocol/*.ts`; commit the result.

## Balance

The numbers are tuned against the targets in `docs/balance.md`, which also records every change made to reach them. `crates/game/tests/balance_bands.rs` checks the targets. When it fails after a change, regenerate the measured tables:

```bash
cargo run --release -p fightworld-game --example balance > docs/balance-report.md
```

## Assets

`node tools/import-assets/import.mjs` copies the files the game uses from the KayKit collection (set `KAYKIT_DIR` to its location) into `client/public/assets`. KayKit assets are by Kay Lousberg (www.kaylousberg.com), licensed CC0.

`node tools/import-assets/sounds.mjs` makes `client/public/assets/sounds` from the curated list in `tools/import-assets/sound-list.mjs`: it cuts each take, converts it to MP3 with `ffmpeg` and matches loudness, then writes `sounds.json` and `CREDITS.md`, which names each file's pack, author and licence. The packs (all CC0, linked in `sound-list.mjs`) are unpacked into `~/Documents/FightWorld Sound Packs`, one folder each as `PACKS` names them; set `SOUND_PACKS_DIR` to use another folder. To change a sound, edit its entry (a different take, or its `gain` in dB) and run the import again.

## UI style

The menus, panels and HUD follow the KayKit look: cream surfaces, thick brown outlines and a solid lip under anything raised. The colours and shapes are the custom properties at the top of `client/src/style.css`; use those rather than new hex values. Item pictures are drawn in the browser from each item's own model (`client/src/ui/itemIcons.ts`). The font is Fredoka (SIL Open Font License), bundled through `@fontsource-variable/fredoka`.

## License

FightWorld is licensed under the [Apache License 2.0](LICENSE). Copyright 2026 Erik Hellman. The bundled art, sounds and font keep their own licences, listed under [Assets](#assets) and [UI style](#ui-style).
