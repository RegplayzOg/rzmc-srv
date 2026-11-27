use bytes::BytesMut;
use washi_protocol::*;

fn rt<T: Encode + Decode + PartialEq + std::fmt::Debug>(v: T) {
    let mut b = BytesMut::new();
    v.encode(&mut b);
    let out: T = decode_exact(&b).unwrap();
    assert_eq!(out, v);
}

fn enc<T: Encode>(v: &T) -> Vec<u8> {
    let mut b = BytesMut::new();
    v.encode(&mut b);
    b.to_vec()
}

#[test]
fn numbers() {
    rt(true);
    rt(false);
    rt(-5i8);
    rt(200u8);
    rt(-1234i16);
    rt(60000u16);
    rt(i32::MIN);
    rt(i64::MAX);
    rt(1.5f32);
    rt(-2.25f64);
    assert_eq!(enc(&0x0102i16), vec![1, 2]);
    assert_eq!(enc(&1i32), vec![0, 0, 0, 1]);
}

#[test]
fn varint_boundaries() {
    for v in [0, 1, 127, 128, 255, 2097151, i32::MAX, -1, i32::MIN] {
        rt(VarInt(v));
        assert_eq!(enc(&VarInt(v)).len(), VarInt(v).encoded_len());
    }
    assert_eq!(enc(&VarInt(-1)), vec![0xff, 0xff, 0xff, 0xff, 0x0f]);
    assert_eq!(enc(&VarInt(i32::MIN)), vec![0x80, 0x80, 0x80, 0x80, 0x08]);
    assert_eq!(enc(&VarInt(128)), vec![0x80, 0x01]);
    assert_eq!(VarInt(0).encoded_len(), 1);
}

#[test]
fn varint_overlong_and_truncated() {
    let mut s: &[u8] = &[0x80, 0x80, 0x80, 0x80, 0x80, 0x01];
    assert!(matches!(
        VarInt::decode(&mut s),
        Err(ProtocolError::VarIntTooLong)
    ));
    let mut s: &[u8] = &[0x80, 0x80];
    assert!(matches!(
        VarInt::decode(&mut s),
        Err(ProtocolError::UnexpectedEof)
    ));
    let mut s: &[u8] = &[];
    assert!(VarInt::decode(&mut s).is_err());
}

#[test]
fn varlong_boundaries() {
    for v in [0, 1, 127, 128, i64::MAX, -1, i64::MIN] {
        rt(VarLong(v));
        assert_eq!(enc(&VarLong(v)).len(), VarLong(v).encoded_len());
    }
    assert_eq!(enc(&VarLong(-1)).len(), 10);
    let over = [0x80u8; 11];
    let mut s: &[u8] = &over;
    assert!(matches!(
        VarLong::decode(&mut s),
        Err(ProtocolError::VarLongTooLong)
    ));
    let mut s: &[u8] = &[0x80];
    assert!(matches!(
        VarLong::decode(&mut s),
        Err(ProtocolError::UnexpectedEof)
    ));
}

#[test]
fn strings() {
    rt(String::from("hello"));
    rt(String::from("h\u{e9}llo \u{1F600}"));
    rt(String::new());
    let b = BoundedString::<5>::new("abcde").unwrap();
    rt(b);
    assert!(BoundedString::<5>::new("abcdef").is_err());
    let emoji = "\u{1F600}\u{1F600}\u{1F600}";
    assert!(BoundedString::<5>::new(emoji).is_err());
    assert!(BoundedString::<6>::new(emoji).is_ok());
    let wire = enc(&String::from("abcdef"));
    assert!(matches!(
        decode_exact::<BoundedString<5>>(&wire),
        Err(ProtocolError::StringTooLong { .. })
    ));
    let big = "\u{20AC}".repeat(6);
    let wire = enc(&big);
    assert!(decode_exact::<BoundedString<5>>(&wire).is_err());
    assert!(decode_exact::<BoundedString<6>>(&wire).is_ok());
    let mut bad = enc(&VarInt(2));
    bad.extend_from_slice(&[0xff, 0xfe]);
    assert!(matches!(
        decode_exact::<String>(&bad),
        Err(ProtocolError::InvalidUtf8)
    ));
    let mut trunc = enc(&VarInt(10));
    trunc.push(b'a');
    assert!(matches!(
        decode_exact::<String>(&trunc),
        Err(ProtocolError::UnexpectedEof)
    ));
    assert!(decode_exact::<String>(&enc(&VarInt(-1))).is_err());
}

#[test]
fn identifiers() {
    let i = Identifier::parse("stone").unwrap();
    assert_eq!(i.to_string(), "minecraft:stone");
    assert_eq!(
        Identifier::parse("washi:a/b.c-d_e").unwrap().path(),
        "a/b.c-d_e"
    );
    assert!(Identifier::parse("Bad:Path").is_err());
    assert!(Identifier::parse("a:b c").is_err());
    assert!(Identifier::parse("a/b:c").is_err());
    rt(Identifier::parse("washi:x/y").unwrap());
    let wire = enc(&String::from("UPPER:case"));
    assert!(decode_exact::<Identifier>(&wire).is_err());
}

#[test]
fn uuid_roundtrip() {
    let u = uuid::Uuid::from_u128(0x0123456789abcdef_fedcba9876543210);
    rt(u);
    let b = enc(&u);
    assert_eq!(&b[..8], &0x0123456789abcdefi64.to_be_bytes());
}

#[test]
fn position() {
    for p in [
        Position::new(0, 0, 0),
        Position::new(-1, -1, -1),
        Position::new(33554431, 2047, 33554431),
        Position::new(-33554432, -2048, -33554432),
        Position::new(-100, 64, 250),
    ] {
        rt(p);
    }
    let p = Position::new(18357644, 831, -20882616);
    assert_eq!(Position::unpack(p.pack()), p);
    assert_eq!(Position::new(1, 0, 0).pack(), 1i64 << 38);
    assert_eq!(Position::new(0, 0, 1).pack(), 1i64 << 12);
    assert_eq!(Position::new(0, -1, 0).pack(), 0xFFF);
}

#[test]
fn angle() {
    rt(Angle(200));
    assert_eq!(Angle::from_degrees(90.0), Angle(64));
    assert_eq!(Angle::from_degrees(-90.0), Angle(192));
    assert_eq!(Angle(64).to_degrees(), 90.0);
}

#[test]
fn bitsets() {
    let mut b = BitSet::default();
    b.set(0, true);
    b.set(70, true);
    assert!(b.get(70) && !b.get(1) && !b.get(1000));
    rt(b);
    rt(BitSet::default());
    let mut f = FixedBitSet::<20>::default();
    f.set(3, true);
    f.set(19, true);
    assert_eq!(enc(&f).len(), 3);
    assert!(f.get(19));
    rt(f);
    let mut s: &[u8] = &[1, 2];
    assert!(FixedBitSet::<20>::decode(&mut s).is_err());
    let mut s: &[u8] = &[2, 0, 0, 0, 0, 0, 0, 0, 1];
    assert!(BitSet::decode(&mut s).is_err());
    let wire = enc(&VarInt(i32::MAX));
    assert!(decode_exact::<BitSet>(&wire).is_err());
}

#[test]
fn collections() {
    rt(PrefixedArray::<i32, 10>(vec![1, 2, 3]));
    rt(PrefixedArray::<String, 10>(vec![]));
    let wire = enc(&PrefixedArray::<u8, 100>(vec![0; 11]));
    assert!(matches!(
        decode_exact::<PrefixedArray<u8, 10>>(&wire),
        Err(ProtocolError::LengthOutOfRange { .. })
    ));
    assert!(decode_exact::<PrefixedArray<u8, 10>>(&enc(&VarInt(-1))).is_err());
    let huge = enc(&VarInt(10));
    assert!(decode_exact::<PrefixedArray<i64, 10>>(&huge).is_err());
    rt(PrefixedBytes::<16>(bytes::Bytes::from_static(b"abc")));
    rt(RemainingBytes(bytes::Bytes::from_static(b"tail")));
    rt(Some(5i32));
    rt(None::<i32>);
    assert_eq!(enc(&None::<i32>), vec![0]);
}

#[test]
fn vectors() {
    rt(Vec3d::new(1.0, -2.0, 3.5));
    rt(Vec3f::new(1.0, -2.0, 3.5));
}

#[test]
fn id_or() {
    rt(IdOr::<String>::Id(0));
    rt(IdOr::<String>::Id(41));
    rt(IdOr::Inline(String::from("x")));
    assert_eq!(enc(&IdOr::<u8>::Id(4)), vec![5]);
    assert_eq!(enc(&IdOr::Inline(7u8)), vec![0, 7]);
    assert!(decode_exact::<IdOr<u8>>(&enc(&VarInt(-3))).is_err());
}

#[test]
fn lpvec3() {
    assert_eq!(enc(&LpVec3(Vec3d::default())), vec![0]);
    assert_eq!(
        decode_exact::<LpVec3>(&[0]).unwrap(),
        LpVec3(Vec3d::default())
    );
    for v in [
        Vec3d::new(0.1, -0.2, 0.3),
        Vec3d::new(2.5, -2.0, 1.0),
        Vec3d::new(100.0, -50.0, 3.0),
        Vec3d::new(-1000.7, 5.0, 999.0),
    ] {
        let wire = enc(&LpVec3(v));
        let out: LpVec3 = decode_exact(&wire).unwrap();
        let scale = v.x.abs().max(v.y.abs()).max(v.z.abs()).ceil();
        let tol = scale * 2.0 / 32766.0;
        assert!((out.0.x - v.x).abs() <= tol);
        assert!((out.0.y - v.y).abs() <= tol);
        assert!((out.0.z - v.z).abs() <= tol);
    }
    assert_eq!(enc(&LpVec3(Vec3d::new(0.5, 0.5, 0.5))).len(), 6);
    assert!(enc(&LpVec3(Vec3d::new(10.0, 0.0, 0.0))).len() > 6);
    let mut s: &[u8] = &[1, 2];
    assert!(LpVec3::decode(&mut s).is_err());
    let nan = enc(&LpVec3(Vec3d::new(f64::NAN, f64::INFINITY, 1.0)));
    assert!(decode_exact::<LpVec3>(&nan).is_ok());
}

#[test]
fn truncation_never_panics() {
    let mut full = BytesMut::new();
    Position::new(1, 2, 3).encode(&mut full);
    String::from("hello world").encode(&mut full);
    LpVec3(Vec3d::new(10.0, 2.0, 3.0)).encode(&mut full);
    BitSet(vec![1, 2, 3]).encode(&mut full);
    for cut in 0..full.len() {
        let mut s: &[u8] = &full[..cut];
        let _ = Position::decode(&mut s);
        let _ = String::decode(&mut s);
        let _ = LpVec3::decode(&mut s);
        let _ = BitSet::decode(&mut s);
        let mut s: &[u8] = &full[..cut];
        let _ = VarLong::decode(&mut s);
        let _ = Identifier::decode(&mut s);
        let _ = uuid::Uuid::decode(&mut s);
    }
}

#[test]
fn legacy() {
    assert!(is_legacy_ping(0xFE));
    assert!(!is_legacy_ping(0x10));
    assert_eq!(
        LegacyPing::detect(&[0xFE, 0x01, 0xFA, 0x00]),
        Some(LegacyPing::V1_6)
    );
    assert_eq!(LegacyPing::detect(&[0xFE, 0x01]), Some(LegacyPing::V1_4));
    assert_eq!(LegacyPing::detect(&[0xFE]), Some(LegacyPing::Beta));
    assert_eq!(LegacyPing::detect(&[0x10]), None);
    let k = legacy_kick(LegacyPing::V1_6, "Hi", 1, 20, 774, "26.3");
    assert_eq!(k[0], 0xFF);
    let n = u16::from_be_bytes([k[1], k[2]]) as usize;
    assert_eq!(k.len(), 3 + n * 2);
    let units: Vec<u16> = k[3..]
        .chunks(2)
        .map(|c| u16::from_be_bytes([c[0], c[1]]))
        .collect();
    assert_eq!(
        String::from_utf16(&units).unwrap(),
        "\u{a7}1\u{0}774\u{0}26.3\u{0}Hi\u{0}1\u{0}20"
    );
}

struct Ping(i64);

impl Encode for Ping {
    fn encode<B: bytes::BufMut>(&self, buf: &mut B) {
        self.0.encode(buf);
    }
}

impl Decode for Ping {
    fn decode(buf: &mut &[u8]) -> Result<Self, ProtocolError> {
        Ok(Ping(i64::decode(buf)?))
    }
}

impl Packet for Ping {
    const NAME: &'static str = "ping";
}

#[test]
fn packet_buffer() {
    let mut pb = PacketBuffer::new();
    let raw = pb.encode(0x25, &Ping(99));
    assert_eq!(raw.id, 0x25);
    assert_eq!(raw.decode_body::<Ping>().unwrap().0, 99);
    let raw2 = pb.encode(1, &Ping(-1));
    assert_eq!(raw2.body.len(), 8);
}
