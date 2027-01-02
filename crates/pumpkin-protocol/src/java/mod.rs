pub mod client;
pub mod packet_decoder;
pub mod packet_encoder;
pub mod server;

pub type SharedTranslator =
    std::sync::Arc<std::sync::Mutex<Box<dyn rzmc_protocol::PacketTranslator>>>;
