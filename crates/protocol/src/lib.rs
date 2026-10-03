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
#[serde(tag = "type")]
pub enum ServerMsg {
    Welcome { your_id: EntityId, tick_rate: u32, world_half_size: f32, player_speed: f32 },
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
}
