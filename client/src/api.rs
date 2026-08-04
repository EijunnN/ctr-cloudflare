use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub room_code: String,
    pub token: String,
    pub slot: u8,
    pub nickname: String,
}

#[derive(Serialize)]
struct NicknameRequest<'a> {
    nickname: &'a str,
}

#[derive(Deserialize)]
struct ErrorResponse {
    error: String,
}

#[derive(Debug)]
pub struct ApiError(pub String);

fn decode(response: reqwest::blocking::Response) -> Result<Session, ApiError> {
    let status = response.status();
    if status.is_success() {
        return response
            .json::<Session>()
            .map_err(|error| ApiError(format!("Respuesta inválida: {error}")));
    }
    let error = response
        .json::<ErrorResponse>()
        .map(|body| body.error)
        .unwrap_or_else(|_| format!("Error HTTP {status}"));
    Err(ApiError(error))
}

pub fn create_room(base_url: &str, nickname: &str) -> Result<Session, ApiError> {
    let response = reqwest::blocking::Client::new()
        .post(format!("{base_url}/v1/rooms"))
        .json(&NicknameRequest { nickname })
        .send()
        .map_err(|error| ApiError(format!("No se pudo conectar: {error}")))?;
    decode(response)
}

pub fn join_room(base_url: &str, room_code: &str, nickname: &str) -> Result<Session, ApiError> {
    let response = reqwest::blocking::Client::new()
        .post(format!(
            "{base_url}/v1/rooms/{}/join",
            room_code.trim().to_ascii_uppercase()
        ))
        .json(&NicknameRequest { nickname })
        .send()
        .map_err(|error| ApiError(format!("No se pudo conectar: {error}")))?;
    decode(response)
}
