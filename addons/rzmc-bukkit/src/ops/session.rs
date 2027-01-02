use std::sync::atomic::Ordering;
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use pumpkin_core::entity::EntityBase;
use pumpkin_core::entity::player::{ChatMode, Player};
use pumpkin_protocol::Property;
use pumpkin_protocol::java::client::play::{CCustomPayload, CRemoveResourcePack};
use pumpkin_util::Hand;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use uuid::Uuid;

use super::Table;
use crate::codec::ret_unit;
use crate::facade::PumpkinFacade;

fn target(f: &PumpkinFacade, a: &[String]) -> Option<Arc<Player>> {
    f.player(Uuid::parse_str(a.first()?).ok()?)
}

fn textures(p: &Player) -> Option<(String, String)> {
    let properties = p.gameprofile.properties.load();
    let t = properties.iter().find(|x| &*x.name == "textures")?;
    Some((t.value.to_string(), t.signature.as_ref().map_or_else(String::new, ToString::to_string)))
}

fn with_textures(current: &[Property], value: &str, signature: &str) -> Vec<Property> {
    let mut next: Vec<Property> = current.iter().filter(|x| &*x.name != "textures").cloned().collect();
    if !value.is_empty() {
        next.push(Property { name: "textures".into(), value: value.into(), signature: (!signature.is_empty()).then(|| signature.into()) });
    }
    next
}

fn info(f: &PumpkinFacade, p: &Player) -> String {
    let config = p.config.load();
    let flag = |v: bool| if v { "1" } else { "0" }.to_string();
    let hand = match config.main_hand {
        Hand::Left => "0",
        Hand::Right => "1",
    };
    let chat = match config.chat_mode {
        ChatMode::Enabled => "0",
        ChatMode::CommandsOnly => "1",
        ChatMode::Hidden => "2",
    };
    let (host, address) = p.client.java().map_or_else(
        || (String::new(), String::new()),
        |c| {
            let host = c.server_address.split('\0').next().unwrap_or_default();
            let port = f.server.advanced_config.networking.java.address.port();
            let host = if host.is_empty() { String::new() } else { format!("{host}:{port}") };
            (host, c.address.to_string())
        },
    );
    [
        config.locale.clone(),
        chat.to_string(),
        flag(config.chat_colors),
        config.skin_parts.to_string(),
        hand.to_string(),
        config.view_distance.get().to_string(),
        flag(config.text_filtering),
        flag(config.server_listing),
        String::new(),
        flag(false),
        host,
        String::new(),
        String::new(),
        p.last_action_time.load().elapsed().as_millis().to_string(),
        (p.last_input.load(Ordering::Relaxed) as u8).to_string(),
        address,
    ]
    .join("\t")
}

fn load_data(f: &PumpkinFacade, p: &Arc<Player>) -> Option<String> {
    let nbt = f.server.player_data_storage.load_data(&p.gameprofile.id).ok()??;
    EntityBase::read_nbt_non_mut(p.as_ref(), &nbt);
    let entity = p.get_entity();
    p.request_teleport(entity.pos.load(), entity.yaw.load(), entity.pitch.load());
    p.send_abilities_update();
    p.last_sent_health.store(-1, Ordering::Relaxed);
    p.last_sent_food.store(u8::MAX, Ordering::Relaxed);
    p.last_sent_xp.store(-1, Ordering::Relaxed);
    p.sync_inventory_to_client();
    ret_unit()
}

pub fn register(t: &mut Table) {
    t.named("player.plugin_message", |f, a| {
        let p = target(f, a)?;
        let channel = a.get(1)?;
        let data = STANDARD.decode(a.get(2)?).ok()?;
        p.client.java()?.try_send_packet(&CCustomPayload::new(channel, &data));
        ret_unit()
    });
    t.named("player.clear_resource_packs", |f, a| {
        target(f, a)?.try_send_client_packet(&CRemoveResourcePack::new(None));
        ret_unit()
    });
    t.named("player.open_sign", |f, a| {
        let p = target(f, a)?;
        let position = BlockPos(Vector3::new(a.get(2)?.parse().ok()?, a.get(3)?.parse().ok()?, a.get(4)?.parse().ok()?));
        p.open_sign_editor(position, a.get(5)?.as_str() == "1");
        ret_unit()
    });
    t.named("player.profile_get", |f, a| {
        let (value, signature) = textures(&*target(f, a)?)?;
        Some(format!("{value}|{signature}"))
    });
    t.named("player.profile_set", |f, a| {
        let p = target(f, a)?;
        let value = a.get(1)?;
        let signature = a.get(2).map_or("", String::as_str);
        let next = with_textures(&p.gameprofile.properties.load(), value, signature);
        p.gameprofile.properties.store(Arc::new(next));
        f.run(p.refresh_profile());
        ret_unit()
    });
    t.named("player.refresh_profile", |f, a| {
        let p = target(f, a)?;
        f.run(p.refresh_profile());
        ret_unit()
    });
    t.named("player.info", |f, a| {
        let p = target(f, a)?;
        Some(info(f, &p))
    });
    t.named("player.load_data", |f, a| {
        let p = target(f, a)?;
        load_data(f, &p)
    });
}

#[cfg(test)]
mod tests {
    use super::with_textures;
    use pumpkin_protocol::Property;

    #[test]
    fn textures_replaced_and_other_properties_kept() {
        let current = vec![
            Property { name: "textures".into(), value: "old".into(), signature: None },
            Property { name: "other".into(), value: "keep".into(), signature: None },
        ];
        let next = with_textures(&current, "new", "sig");
        assert_eq!(next.len(), 2);
        assert!(next.iter().any(|p| &*p.name == "textures" && &*p.value == "new" && p.signature.is_some()));
        assert!(with_textures(&current, "", "").iter().all(|p| &*p.name != "textures"));
    }
}
