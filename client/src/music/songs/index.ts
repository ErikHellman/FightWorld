import type { Song, SongId } from "../song";
import { boss } from "./boss";
import { farm } from "./farm";
import { forestEdge } from "./forestEdge";
import { graveyard } from "./graveyard";
import { meadow } from "./meadow";
import { tavern } from "./tavern";
import { temple } from "./temple";
import { village } from "./village";
import { wilds } from "./wilds";

/** Every song, by the area it plays in (and the boss's). */
export const SONGS: Record<SongId, Song> = { village, meadow, farm, temple, graveyard, wilds, forestEdge, tavern, boss };
