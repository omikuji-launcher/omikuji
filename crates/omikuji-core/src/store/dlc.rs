use serde::Serialize;

#[derive(Debug, Clone, Default, Serialize)]
pub struct Dlc {
    pub id: String,
    pub title: String,
    pub image: String,
    pub download_bytes: u64,
    pub install_bytes: u64,
}
