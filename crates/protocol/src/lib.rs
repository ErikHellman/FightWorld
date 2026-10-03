//! Client <-> server messages.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub type EntityId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum ClassId {
    Knight,
    Barbarian,
    Rogue,
    Ranger,
    Engineer,
    Mage,
    Druid,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "type")]
pub enum ClientMsg {
    Hello { name: String, class: ClassId },
    Input { seq: u32, move_x: f32, move_z: f32, aim_x: f32, aim_z: f32 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EntityInfo {
    pub id: EntityId,
    pub name: String,
    pub class: ClassId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EntityState {
    pub id: EntityId,
    pub x: f32,
    pub z: f32,
    pub facing: f32,
    pub moving: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ModelDef {
    pub name: String,
    /// Tall enough to hide a player; the client fades it when it blocks the view.
    pub fade: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Placement {
    /// Index into `WorldData::models`.
    pub model: u16,
    pub x: f32,
    pub z: f32,
    pub rot: f32,
    pub scale: f32,
    /// Collision circle radius in world units; 0 means walk-through.
    pub collider: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WorldData {
    pub radius: f32,
    /// Heights form a `grid_size` x `grid_size` grid, row-major (z rows, x columns).
    pub grid_size: u32,
    pub cell: f32,
    /// World coordinate of grid index 0 on both axes.
    pub origin: f32,
    pub min_height: f32,
    pub max_height: f32,
    /// One little-endian u16 per grid vertex, mapping 0..=65535 to min_height..=max_height.
    #[serde(with = "serde_bytes")]
    #[ts(type = "Uint8Array")]
    pub heights: Vec<u8>,
    pub creeks: Vec<Vec<[f32; 2]>>,
    pub wade_half_width: f32,
    pub wade_speed_factor: f32,
    pub water_half_width: f32,
    pub water_above_bed: f32,
    pub player_radius: f32,
    pub models: Vec<ModelDef>,
    pub placements: Vec<Placement>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "type")]
pub enum ServerMsg {
    Welcome { your_id: EntityId, tick_rate: u32, world_half_size: f32, player_speed: f32 },
    World { world: WorldData },
    Spawned { info: EntityInfo },
    Despawned { id: EntityId },
    Snapshot { tick: u32, last_input_seq: u32, entities: Vec<EntityState> },
    Rejected { reason: String },
}

pub fn encode<T: Serialize>(msg: &T) -> Vec<u8> {
    rmp_serde::to_vec_named(msg).expect("protocol messages always serialise")
}

pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, rmp_serde::decode::Error> {
    rmp_serde::from_slice(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_msg_round_trips() {
        let msg = ClientMsg::Input { seq: 7, move_x: 1.0, move_z: -0.5, aim_x: 0.0, aim_z: 1.0 };
        assert_eq!(decode::<ClientMsg>(&encode(&msg)).unwrap(), msg);
    }

    #[test]
    fn server_msg_round_trips() {
        let msg = ServerMsg::Snapshot {
            tick: 3,
            last_input_seq: 9,
            entities: vec![EntityState { id: 1, x: 1.5, z: -2.0, facing: 0.3, moving: true }],
        };
        assert_eq!(decode::<ServerMsg>(&encode(&msg)).unwrap(), msg);
    }

    #[test]
    fn encoding_uses_named_fields_and_type_tag() {
        let bytes = encode(&ClientMsg::Hello { name: "Ada".into(), class: ClassId::Mage });
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("type") && text.contains("Hello") && text.contains("name"));
    }

    #[test]
    fn integers_are_accepted_for_float_fields() {
        // JavaScript encodes whole numbers such as 1 as MessagePack integers.
        #[derive(serde::Serialize)]
        struct JsInput {
            r#type: &'static str,
            seq: u32,
            move_x: i32,
            move_z: i32,
            aim_x: i32,
            aim_z: i32,
        }
        let js = JsInput { r#type: "Input", seq: 1, move_x: 1, move_z: 0, aim_x: 0, aim_z: 1 };
        let bytes = rmp_serde::to_vec_named(&js).unwrap();
        let msg: ClientMsg = decode(&bytes).unwrap();
        assert_eq!(msg, ClientMsg::Input { seq: 1, move_x: 1.0, move_z: 0.0, aim_x: 0.0, aim_z: 1.0 });
    }

    #[test]
    fn garbage_fails_to_decode() {
        assert!(decode::<ClientMsg>(&[0xff, 0x00, 0x13]).is_err());
    }

    fn sample_world() -> WorldData {
        WorldData {
            radius: 250.0,
            grid_size: 2,
            cell: 2.0,
            origin: -1.0,
            min_height: -3.0,
            max_height: 4.0,
            heights: vec![200; 1000],
            creeks: vec![vec![[0.0, 1.0], [2.0, 3.0]]],
            wade_half_width: 3.5,
            wade_speed_factor: 0.55,
            water_half_width: 4.2,
            water_above_bed: 0.95,
            player_radius: 0.5,
            models: vec![ModelDef { name: "crypt".into(), fade: true }],
            placements: vec![Placement { model: 0, x: 1.0, z: 2.0, rot: 0.5, scale: 1.0, collider: 4.2 }],
        }
    }

    #[test]
    fn world_msg_round_trips() {
        let msg = ServerMsg::World { world: sample_world() };
        assert_eq!(decode::<ServerMsg>(&encode(&msg)).unwrap(), msg);
    }

    #[test]
    fn heights_are_encoded_as_binary_not_as_an_integer_array() {
        // 1000 bytes of value 200 take 2000 bytes as an integer array but about 1000 as bin.
        let bytes = encode(&ServerMsg::World { world: sample_world() });
        assert!(bytes.len() < 1500, "encoded {} bytes", bytes.len());
    }
}
