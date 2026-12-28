use crate::net::{Connection, NetworkState, PacketSender};
use haya_protocol::serverbound::{ConfigurationHandler, common, configuration, cookie};

pub struct Handler<'a> {
    pub w: PacketSender<'a>,
    pub conn: &'a mut Connection,
}

impl ConfigurationHandler for Handler<'_> {
    fn accept_code_of_conduct(&mut self, _: configuration::AcceptCodeOfConduct) {
        debug!("");
    }
    fn client_information(
        &mut self,
        common::ConfigurationClientInformation(..): common::ConfigurationClientInformation<'_>,
    ) {
        debug!("");
    }
    fn cookie_response(&mut self, _: cookie::ConfigurationCookieResponse<'_>) {
        debug!("");
    }
    fn custom_click_action(&mut self, _: common::CustomClickAction<'_>) {
        debug!("");
    }
    fn custom_payload(&mut self, _: common::ConfigurationCustomPayload<'_>) {
        debug!("");
    }
    fn finish_configuration(&mut self, _: configuration::FinishConfiguration) {
        let _ = self.w;
        self.conn.state = NetworkState::Play;
    }
    fn keep_alive(&mut self, _: common::ConfigurationKeepAlive) {
        debug!("");
    }
    fn pong(&mut self, _: common::ConfigurationPong) {
        debug!("");
    }
    fn resource_pack(&mut self, _: common::ConfigurationResourcePack) {
        debug!("");
    }
    fn select_known_packs(&mut self, _: configuration::SelectKnownPacks<'_>) {
        debug!("");
    }
}
