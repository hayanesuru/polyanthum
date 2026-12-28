use crate::net::{LoginState, NetworkState, NetworkWorker, oserr};
use alloc::sync::Arc;
use haya_collection::List;
use haya_protocol::ComponentJson;
use haya_protocol::clientbound::login::{LoginCompression, LoginDisconnect, LoginFinished};
use haya_protocol::profile::{
    GameProfile, GameProfileRef, PlayerSkinPatch, PropertyMapRef, PropertyRef,
};
use mser::Utf8;

pub fn handle_has_joined(nw: &mut NetworkWorker, user_data: u64, result: i32) {
    info!("handle_has_joined");
    let c = match nw.connections.get_mut(user_data as usize) {
        Some(x) => x,
        None => {
            warn!("invalid key entity={user_data}");
            return;
        }
    };
    let conn = &mut c.conn;
    let cb = match conn.has_joined.as_ref() {
        Some(x) => match x.get() {
            Some(c) => c,
            None => return,
        },
        None => return,
    };
    if conn.state == NetworkState::Disconnect || conn.unique_id != cb.id {
        return;
    }

    let callback = match conn.has_joined.take() {
        Some(take) => match Arc::into_inner(take) {
            Some(mut x) => match x.take() {
                Some(y) => y,
                None => return,
            },
            None => return,
        },
        None => return,
    };

    match callback.resp {
        Some(resp) if result >= 0 && conn.state == NetworkState::Login(LoginState::Auth) => {
            debug!("{} {:?}", resp.id, resp.name);
            let profile = GameProfile {
                name: resp.name,
                id: resp.id,
                properties: resp.properties,
                patch: PlayerSkinPatch {
                    texture: None,
                    cape: None,
                    elytra: None,
                    model: None,
                },
            };
            let properties = profile
                .properties
                .0
                .iter()
                .map(|x| PropertyRef {
                    name: Utf8(&x.name),
                    value: Utf8(&x.value),
                    signature: x.signature.as_deref().map(Utf8),
                })
                .collect::<Vec<_>>();

            if nw.c.network_compression_threshold >= 0 {
                c.send.write(
                    &LoginCompression {
                        compression_threshold: nw.c.network_compression_threshold as u32,
                    },
                    &mut nw.compressor,
                );
                c.send.enable_compress(nw.c.network_compression_threshold);
                c.recv.enable_compress();
            }

            c.send.write(
                &LoginFinished {
                    game_profile: GameProfileRef {
                        id: resp.id,
                        name: Utf8(&profile.name),
                        properties: PropertyMapRef(List::Borrowed(&properties)),
                    },
                    session_id: resp.id,
                },
                &mut nw.compressor,
            );
            conn.profile = Some(profile);

            conn.state = NetworkState::Login(LoginState::Switch);
        }
        _ => {
            debug!("authentication failed entity={user_data} {}", oserr(result));
            if conn.state == NetworkState::Login(LoginState::Auth) {
                c.send.write(
                    &LoginDisconnect {
                        reason: ComponentJson(Utf8(
                            "{\"translate\":\"multiplayer.disconnect.unverified_username\"}",
                        )),
                    },
                    &mut nw.compressor,
                );
            }
            conn.state = NetworkState::Disconnect;
        }
    }
}
