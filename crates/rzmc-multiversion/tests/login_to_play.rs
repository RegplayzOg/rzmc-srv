use rzmc_multiversion::data::{self, Dir, Phase};
use rzmc_multiversion::pipeline::raw;
use rzmc_multiversion::wire::Writer;
use rzmc_multiversion::{Pipeline, take_malformed};
use rzmc_protocol::{PacketTranslator, RawPacket};

fn cb_id(phase: Phase, name: &str) -> i32 {
    data::packet_id(data::LATEST, phase, Dir::Clientbound, name).unwrap()
}

fn sb_id(client: i32, phase: Phase, name: &str) -> i32 {
    data::packet_id(client, phase, Dir::Serverbound, name).unwrap()
}

fn send(p: &mut Pipeline, phase: Phase, name: &str, body: Vec<u8>) -> Vec<RawPacket> {
    let mut out = Vec::new();
    p.clientbound(raw(cb_id(phase, name), body), &mut out);
    out
}

fn container(bits: u8, value: i32) -> Vec<u8> {
    let mut w = Writer::new();
    w.u8(bits);
    w.varint(value);
    w.into_vec()
}

fn chunk(sections: usize) -> Vec<u8> {
    let mut data = Writer::new();
    for _ in 0..sections {
        data.i16(100);
        data.i16(0);
        data.bytes(&container(0, 1));
        data.bytes(&container(0, 1));
    }
    let mut w = Writer::new();
    w.i32(3);
    w.i32(-4);
    w.varint(0);
    w.varint(data.buf.len() as i32);
    w.bytes(&data.buf);
    w.varint(0);
    w.bytes(&[0; 12]);
    w.into_vec()
}

fn login_finished() -> Vec<u8> {
    let mut w = Writer::new();
    w.bytes(&[7; 16]);
    w.str("Tester");
    w.varint(0);
    w.bytes(&[9; 16]);
    w.u8(0);
    w.into_vec()
}

fn known_packs() -> Vec<u8> {
    let mut w = Writer::new();
    w.varint(1);
    w.str("minecraft");
    w.str("core");
    w.str("26.4.1");
    w.into_vec()
}

fn registry_data() -> Vec<u8> {
    let mut w = Writer::new();
    w.str("minecraft:worldgen/biome");
    w.varint(1);
    w.str("minecraft:plains");
    w.bool(false);
    w.into_vec()
}

fn play_login() -> Vec<u8> {
    let mut w = Writer::new();
    w.i32(5);
    w.bool(false);
    w.varint(1);
    w.str("minecraft:overworld");
    w.varint(20);
    w.varint(8);
    w.varint(8);
    w.bool(false);
    w.bool(true);
    w.bool(false);
    w.varint(0);
    w.str("minecraft:overworld");
    w.varint(1);
    w.varint(0);
    w.bool(false);
    w.bool(false);
    w.varint(0);
    w.varint(63);
    w.bool(true);
    w.bool(false);
    w.into_vec()
}

fn player_position() -> Vec<u8> {
    let mut w = Writer::new();
    w.varint(1);
    for v in [0.5f64, 64.0, 0.5, 0.0, 0.0, 0.0] {
        w.f64(v);
    }
    w.f32(0.0);
    w.f32(0.0);
    w.i32(0);
    w.into_vec()
}

#[test]
fn login_configuration_play_sequence_translates_down() {
    if !data::DATA_PRESENT {
        return;
    }
    for client in [777, 776, 775, 774, 773, 772, 771, 770, 769, 768, 767, 766] {
        let mut p = Pipeline::new(client, Phase::Login).unwrap();

        let out = send(&mut p, Phase::Login, "login_finished", login_finished());
        assert_eq!(out.len(), 1, "client {client} login_finished");
        let mut sink = Vec::new();
        p.serverbound(
            raw(sb_id(client, Phase::Login, "login_acknowledged"), vec![]),
            &mut sink,
        );
        assert_eq!(sink.len(), 1);
        assert_eq!(
            sink[0].id,
            sb_id(data::LATEST, Phase::Login, "login_acknowledged")
        );

        let out = send(
            &mut p,
            Phase::Configuration,
            "select_known_packs",
            known_packs(),
        );
        assert_eq!(out.len(), 1, "client {client} select_known_packs");
        let out = send(
            &mut p,
            Phase::Configuration,
            "registry_data",
            registry_data(),
        );
        assert_eq!(out.len(), 1, "client {client} registry_data");
        let out = send(&mut p, Phase::Configuration, "finish_configuration", vec![]);
        assert_eq!(out.len(), 1, "client {client} finish_configuration");
        let mut sink = Vec::new();
        p.serverbound(
            raw(
                sb_id(client, Phase::Configuration, "finish_configuration"),
                vec![],
            ),
            &mut sink,
        );
        assert_eq!(sink.len(), 1);
        assert_eq!(
            sink[0].id,
            sb_id(data::LATEST, Phase::Configuration, "finish_configuration")
        );

        let out = send(&mut p, Phase::Play, "login", play_login());
        assert_eq!(out.len(), 1, "client {client} play login");
        let out = send(&mut p, Phase::Play, "level_chunk_with_light", chunk(24));
        assert_eq!(out.len(), 1, "client {client} chunk");
        let out = send(&mut p, Phase::Play, "player_position", player_position());
        assert_eq!(out.len(), 1, "client {client} player_position");
        assert_eq!(
            out[0].id,
            data::packet_id(client, Phase::Play, Dir::Clientbound, "player_position").unwrap()
        );

        let mut sink = Vec::new();
        p.serverbound(
            raw(sb_id(client, Phase::Play, "keep_alive"), vec![0; 8]),
            &mut sink,
        );
        assert_eq!(sink.len(), 1);
        assert_eq!(sink[0].id, sb_id(data::LATEST, Phase::Play, "keep_alive"));

        let malformed = take_malformed();
        assert!(malformed.is_empty(), "client {client}: {malformed:?}");
    }
}
