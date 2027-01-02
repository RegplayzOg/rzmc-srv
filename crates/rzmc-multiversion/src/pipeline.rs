use crate::data::{self, Dir, LATEST, Phase};
use crate::hop::{HopTranslator, Pkt};
use crate::wire::{R, Reader, Writer};
use bytes::Bytes;
use rzmc_protocol::{PacketTranslator, RawPacket};

pub const SERVER_PACK_VERSION: &str = "26.4.1";

pub fn supported_protocols() -> &'static [i32] {
    &data::PROTOCOLS
}

pub fn version_names(protocol: i32) -> &'static [&'static str] {
    match protocol {
        766 => &["1.20.5", "1.20.6"],
        767 => &["1.21", "1.21.1"],
        768 => &["1.21.2", "1.21.3"],
        769 => &["1.21.4"],
        770 => &["1.21.5"],
        771 => &["1.21.6"],
        772 => &["1.21.7", "1.21.8"],
        773 => &["1.21.9", "1.21.10"],
        774 => &["1.21.11"],
        775 => &["26.1", "26.1.1", "26.1.2"],
        776 => &["26.2"],
        777 => &["26.3"],
        779 => &["26.4.1"],
        _ => &[],
    }
}

pub struct Pipeline {
    client: i32,
    phase_cb: Phase,
    phase_sb: Phase,
    hops: Vec<HopTranslator>,
}

impl Pipeline {
    pub fn new(client: i32, initial: Phase) -> Option<Self> {
        if !data::supported(client) || client == LATEST || !data::DATA_PRESENT {
            return None;
        }
        let hops = data::PROTOCOLS
            .windows(2)
            .filter(|pair| pair[0] >= client)
            .rev()
            .map(|pair| HopTranslator::new(pair[1], pair[0]))
            .collect();
        Some(Self {
            client,
            phase_cb: initial,
            phase_sb: initial,
            hops,
        })
    }

    pub fn client(&self) -> i32 {
        self.client
    }

    fn known_packs_down(&self, body: &[u8]) -> R<Vec<u8>> {
        let mut r = Reader::new(body);
        let mut w = Writer::new();
        let n = r.len()?;
        let mut packs: Vec<(String, String, String)> = Vec::new();
        for _ in 0..n {
            let ns = r.str()?.to_owned();
            let id = r.str()?.to_owned();
            let ver = r.str()?.to_owned();
            if ns == "minecraft" && id == "core" {
                for v in version_names(self.client) {
                    packs.push((ns.clone(), id.clone(), (*v).to_owned()));
                }
            } else {
                packs.push((ns, id, ver));
            }
        }
        w.varint(packs.len() as i32);
        for (a, b, c) in packs {
            w.str(&a);
            w.str(&b);
            w.str(&c);
        }
        Ok(w.into_vec())
    }

    fn known_packs_up(&self, body: &[u8]) -> R<Vec<u8>> {
        let mut r = Reader::new(body);
        let mut w = Writer::new();
        let n = r.len()?;
        let mut count = 0;
        let mut core_done = false;
        let mut tmp = Writer::new();
        for _ in 0..n {
            let ns = r.str()?;
            let id = r.str()?;
            let ver = r.str()?;
            if ns == "minecraft" && id == "core" && version_names(self.client).contains(&ver) {
                if core_done {
                    continue;
                }
                core_done = true;
                tmp.str(ns);
                tmp.str(id);
                tmp.str(SERVER_PACK_VERSION);
            } else {
                tmp.str(ns);
                tmp.str(id);
                tmp.str(ver);
            }
            count += 1;
        }
        w.varint(count);
        w.bytes(&tmp.buf);
        Ok(w.into_vec())
    }

    fn status_down(&self, body: &[u8]) -> R<Vec<u8>> {
        let mut r = Reader::new(body);
        let text = r.str()?;
        let patched = text
            .replacen(
                &format!("\"protocol\":{LATEST}"),
                &format!("\"protocol\":{}", self.client),
                1,
            )
            .replacen(
                &format!("\"protocol\": {LATEST}"),
                &format!("\"protocol\": {}", self.client),
                1,
            );
        let mut w = Writer::new();
        w.str(&patched);
        Ok(w.into_vec())
    }

    fn encode(&self, out: &mut Vec<RawPacket>, phase: Phase, dir: Dir, protocol: i32, pkt: Pkt) {
        if let Some(id) = data::packet_id(protocol, phase, dir, pkt.name) {
            out.push(RawPacket { id, body: pkt.body });
        }
    }
}

impl PacketTranslator for Pipeline {
    fn clientbound(&mut self, packet: RawPacket, out: &mut Vec<RawPacket>) {
        let phase = self.phase_cb;
        let Some(name) = data::packet_name(LATEST, phase, Dir::Clientbound, packet.id) else {
            out.push(packet);
            return;
        };
        match (phase, name) {
            (Phase::Configuration, "finish_configuration") => self.phase_cb = Phase::Play,
            (Phase::Play, "start_configuration") => self.phase_cb = Phase::Configuration,
            _ => {}
        }
        let mut pkts: Vec<Pkt> = Vec::with_capacity(1);
        match (phase, name) {
            (Phase::Status, "status_response") => match self.status_down(&packet.body) {
                Ok(b) => pkts.push(Pkt::new(name, b)),
                Err(_) => pkts.push(Pkt {
                    name,
                    body: packet.body,
                }),
            },
            (Phase::Configuration, "select_known_packs") => {
                if let Ok(b) = self.known_packs_down(&packet.body) {
                    pkts.push(Pkt::new(name, b));
                }
            }
            _ => pkts.push(Pkt {
                name,
                body: packet.body,
            }),
        }
        if matches!(phase, Phase::Status | Phase::Handshake) {
            for p in pkts {
                self.encode(out, phase, Dir::Clientbound, self.client, p);
            }
            return;
        }
        for hop in self.hops.iter_mut() {
            let mut next = Vec::with_capacity(pkts.len());
            for p in pkts {
                hop.down(phase, p.name, p.body, &mut next);
            }
            pkts = next;
            if pkts.is_empty() {
                return;
            }
        }
        for p in pkts {
            self.encode(out, phase, Dir::Clientbound, self.client, p);
        }
    }

    fn serverbound(&mut self, packet: RawPacket, out: &mut Vec<RawPacket>) {
        let phase = self.phase_sb;
        let Some(name) = data::packet_name(self.client, phase, Dir::Serverbound, packet.id) else {
            return;
        };
        match (phase, name) {
            (Phase::Handshake, "intention") => {
                let mut r = Reader::new(&packet.body);
                let _ = (|| -> R<()> {
                    r.varint()?;
                    r.str()?;
                    r.u16()?;
                    let intent = r.varint()?;
                    let next = if intent == 1 {
                        Phase::Status
                    } else {
                        Phase::Login
                    };
                    self.phase_sb = next;
                    self.phase_cb = next;
                    Ok(())
                })();
                out.push(packet);
                return;
            }
            (Phase::Login, "login_acknowledged") => {
                self.phase_sb = Phase::Configuration;
                self.phase_cb = Phase::Configuration;
            }
            (Phase::Configuration, "finish_configuration") => self.phase_sb = Phase::Play,
            (Phase::Play, "configuration_acknowledged") => self.phase_sb = Phase::Configuration,
            _ => {}
        }
        let mut pkts: Vec<Pkt> = Vec::with_capacity(1);
        match (phase, name) {
            (Phase::Configuration, "select_known_packs") => {
                if let Ok(b) = self.known_packs_up(&packet.body) {
                    pkts.push(Pkt::new(name, b));
                }
            }
            _ => pkts.push(Pkt {
                name,
                body: packet.body,
            }),
        }
        if matches!(phase, Phase::Status | Phase::Handshake) {
            for p in pkts {
                self.encode(out, phase, Dir::Serverbound, LATEST, p);
            }
            return;
        }
        for hop in self.hops.iter_mut().rev() {
            let mut next = Vec::with_capacity(pkts.len());
            for p in pkts {
                hop.up(phase, p.name, p.body, &mut next);
            }
            pkts = next;
            if pkts.is_empty() {
                return;
            }
        }
        for p in pkts {
            self.encode(out, phase, Dir::Serverbound, LATEST, p);
        }
    }
}

pub fn raw(id: i32, body: Vec<u8>) -> RawPacket {
    RawPacket {
        id,
        body: Bytes::from(body),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(protocol: i32, phase: Phase, dir: Dir, name: &str) -> i32 {
        data::packet_id(protocol, phase, dir, name).unwrap()
    }

    #[test]
    fn ids_are_translated_per_version() {
        if !data::DATA_PRESENT {
            return;
        }
        let mut p = Pipeline::new(774, Phase::Play).unwrap();
        let mut out = Vec::new();
        p.clientbound(
            raw(
                id(LATEST, Phase::Play, Dir::Clientbound, "keep_alive"),
                vec![0; 8],
            ),
            &mut out,
        );
        assert_eq!(out.len(), 1);
        assert_eq!(
            out[0].id,
            id(774, Phase::Play, Dir::Clientbound, "keep_alive")
        );
        assert_ne!(
            out[0].id,
            id(LATEST, Phase::Play, Dir::Clientbound, "keep_alive")
        );
    }

    #[test]
    fn supported_versions_skip_protocol_778() {
        assert_eq!(
            supported_protocols(),
            &[
                766, 767, 768, 769, 770, 771, 772, 773, 774, 775, 776, 777, 779
            ]
        );
        assert!(Pipeline::new(765, Phase::Play).is_none());
        assert!(data::supported(777) && data::supported(779) && !data::supported(778));
        assert!(Pipeline::new(778, Phase::Play).is_none());
        assert!(Pipeline::new(779, Phase::Play).is_none());
    }

    #[test]
    fn packet_names_map_between_26_4_and_26_3() {
        if !data::DATA_PRESENT {
            return;
        }
        assert_eq!(
            data::packet_name(779, Phase::Login, Dir::Clientbound, 1),
            Some("key")
        );
        assert_eq!(
            data::packet_name(777, Phase::Login, Dir::Clientbound, 1),
            Some("hello")
        );
        let mut p = Pipeline::new(777, Phase::Login).unwrap();
        let mut out = Vec::new();
        p.clientbound(
            raw(id(779, Phase::Login, Dir::Clientbound, "key"), vec![0]),
            &mut out,
        );
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, id(777, Phase::Login, Dir::Clientbound, "hello"));
    }

    #[test]
    fn serverbound_ids_map_up() {
        if !data::DATA_PRESENT {
            return;
        }
        let mut p = Pipeline::new(774, Phase::Play).unwrap();
        let mut out = Vec::new();
        p.serverbound(
            raw(
                id(774, Phase::Play, Dir::Serverbound, "keep_alive"),
                vec![0; 8],
            ),
            &mut out,
        );
        assert_eq!(out.len(), 1);
        assert_eq!(
            out[0].id,
            id(LATEST, Phase::Play, Dir::Serverbound, "keep_alive")
        );
    }

    #[test]
    fn status_reports_client_protocol() {
        if !data::DATA_PRESENT {
            return;
        }
        let mut p = Pipeline::new(775, Phase::Status).unwrap();
        let mut w = Writer::new();
        w.str("{\"version\":{\"name\":\"26.4.1\",\"protocol\":779}}");
        let mut out = Vec::new();
        p.clientbound(raw(0, w.into_vec()), &mut out);
        let mut r = Reader::new(&out[0].body);
        assert!(r.str().unwrap().contains("\"protocol\":775"));
    }

    #[test]
    fn known_packs_round_trip() {
        if !data::DATA_PRESENT {
            return;
        }
        let mut p = Pipeline::new(775, Phase::Configuration).unwrap();
        let mut w = Writer::new();
        w.varint(1);
        w.str("minecraft");
        w.str("core");
        w.str("26.4.1");
        let mut out = Vec::new();
        p.clientbound(
            raw(
                id(
                    LATEST,
                    Phase::Configuration,
                    Dir::Clientbound,
                    "select_known_packs",
                ),
                w.into_vec(),
            ),
            &mut out,
        );
        let mut r = Reader::new(&out[0].body);
        assert_eq!(r.varint(), Ok(3));
        let mut reply = Writer::new();
        reply.varint(1);
        reply.str("minecraft");
        reply.str("core");
        reply.str("26.1.2");
        let mut up = Vec::new();
        p.serverbound(
            raw(
                id(
                    775,
                    Phase::Configuration,
                    Dir::Serverbound,
                    "select_known_packs",
                ),
                reply.into_vec(),
            ),
            &mut up,
        );
        let mut r = Reader::new(&up[0].body);
        assert_eq!(r.varint(), Ok(1));
        r.str().unwrap();
        r.str().unwrap();
        assert_eq!(r.str(), Ok("26.4.1"));
    }

    #[test]
    fn phase_switches_follow_the_handshake() {
        if !data::DATA_PRESENT {
            return;
        }
        let mut p = Pipeline::new(776, Phase::Handshake).unwrap();
        let mut w = Writer::new();
        w.varint(776);
        w.str("localhost");
        w.u16(25565);
        w.varint(2);
        let mut out = Vec::new();
        p.serverbound(raw(0, w.into_vec()), &mut out);
        assert_eq!(out.len(), 1);
        p.serverbound(
            raw(
                id(776, Phase::Login, Dir::Serverbound, "login_acknowledged"),
                vec![],
            ),
            &mut out,
        );
        assert_eq!(p.phase_sb, Phase::Configuration);
        p.serverbound(
            raw(
                id(
                    776,
                    Phase::Configuration,
                    Dir::Serverbound,
                    "finish_configuration",
                ),
                vec![],
            ),
            &mut out,
        );
        assert_eq!(p.phase_sb, Phase::Play);
    }

    #[test]
    fn registry_data_drops_unknown_registries_and_entries() {
        if !data::DATA_PRESENT {
            return;
        }
        let mut p = Pipeline::new(776, Phase::Configuration).unwrap();
        let rid = id(
            LATEST,
            Phase::Configuration,
            Dir::Clientbound,
            "registry_data",
        );
        let mut w = Writer::new();
        w.str("minecraft:decorated_pot_pattern");
        w.varint(1);
        w.str("minecraft:angler");
        w.bool(false);
        let mut out = Vec::new();
        p.clientbound(raw(rid, w.into_vec()), &mut out);
        assert!(out.is_empty());
        let mut w = Writer::new();
        w.str("minecraft:worldgen/biome");
        w.varint(1);
        w.str("minecraft:plains");
        w.bool(false);
        p.clientbound(raw(rid, w.into_vec()), &mut out);
        assert_eq!(out.len(), 1);
    }
}
