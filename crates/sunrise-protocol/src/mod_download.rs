/// Kênh báo server có cho phép client tự tải mod hay không (configuration phase).
pub const CHANNEL: &str = "sunrise:mod_download_cap";
/// Client -> Server: yêu cầu tải mod theo id.
pub const REQ_CHANNEL: &str = "sunrise:mod_sync_req";
/// Server -> Client: gửi manifest, từng chunk file, và kết thúc.
pub const DATA_CHANNEL: &str = "sunrise:mod_sync_data";

/// 1 byte cờ: 0 = không cho tải, 1 = cho phép tải.
pub const DISABLED: &[u8] = &[0];
pub const ENABLED: &[u8] = &[1];

pub const CHUNK_SIZE: usize = 32 * 1024;

pub fn encode(allowed: bool) -> &'static [u8] {
    if allowed { ENABLED } else { DISABLED }
}

pub fn decode(data: &[u8]) -> Option<bool> {
    match data {
        [0] => Some(false),
        [1] => Some(true),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModOffer {
    pub id: String,
    pub version: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncRequest {
    GetMod { id: String },
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncData {
    Manifest(Vec<ModOffer>),
    Chunk {
        id: String,
        offset: u64,
        data: Vec<u8>,
        eof: bool,
    },
    Error {
        id: String,
        message: String,
    },
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    let b = s.as_bytes();
    out.extend_from_slice(&(b.len() as u32).to_be_bytes());
    out.extend_from_slice(b);
}

fn take_str<'a>(input: &mut &'a [u8]) -> Option<String> {
    let len_bytes: [u8; 4] = input.get(..4)?.try_into().ok()?;
    let len = u32::from_be_bytes(len_bytes) as usize;
    *input = &input[4..];
    let s = std::str::from_utf8(input.get(..len)?).ok()?.to_owned();
    *input = &input[len..];
    Some(s)
}

pub fn encode_req(req: &SyncRequest) -> Vec<u8> {
    let mut out = Vec::new();
    match req {
        SyncRequest::GetMod { id } => {
            out.push(1);
            put_str(&mut out, id);
        }
        SyncRequest::Done => out.push(2),
    }
    out
}

pub fn decode_req(mut data: &[u8]) -> Option<SyncRequest> {
    let tag = *data.first()?;
    data = &data[1..];
    match tag {
        1 => Some(SyncRequest::GetMod {
            id: take_str(&mut data)?,
        }),
        2 => Some(SyncRequest::Done),
        _ => None,
    }
}

pub fn encode_data(msg: &SyncData) -> Vec<u8> {
    let mut out = Vec::new();
    match msg {
        SyncData::Manifest(items) => {
            out.push(1);
            out.extend_from_slice(&(items.len() as u32).to_be_bytes());
            for item in items {
                put_str(&mut out, &item.id);
                put_str(&mut out, &item.version);
                out.extend_from_slice(&item.size.to_be_bytes());
                put_str(&mut out, &item.sha256);
            }
        }
        SyncData::Chunk {
            id,
            offset,
            data,
            eof,
        } => {
            out.push(2);
            put_str(&mut out, id);
            out.extend_from_slice(&offset.to_be_bytes());
            out.push(u8::from(*eof));
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            out.extend_from_slice(data);
        }
        SyncData::Error { id, message } => {
            out.push(3);
            put_str(&mut out, id);
            put_str(&mut out, message);
        }
    }
    out
}

pub fn decode_data(mut data: &[u8]) -> Option<SyncData> {
    let tag = *data.first()?;
    data = &data[1..];
    match tag {
        1 => {
            let count = u32::from_be_bytes(data.get(..4)?.try_into().ok()?) as usize;
            data = &data[4..];
            let mut items = Vec::with_capacity(count);
            for _ in 0..count {
                let id = take_str(&mut data)?;
                let version = take_str(&mut data)?;
                let size = u64::from_be_bytes(data.get(..8)?.try_into().ok()?);
                data = &data[8..];
                let sha256 = take_str(&mut data)?;
                items.push(ModOffer {
                    id,
                    version,
                    size,
                    sha256,
                });
            }
            Some(SyncData::Manifest(items))
        }
        2 => {
            let id = take_str(&mut data)?;
            let offset = u64::from_be_bytes(data.get(..8)?.try_into().ok()?);
            data = &data[8..];
            let eof = *data.first()? != 0;
            data = &data[1..];
            let len = u32::from_be_bytes(data.get(..4)?.try_into().ok()?) as usize;
            data = &data[4..];
            let chunk = data.get(..len)?.to_vec();
            Some(SyncData::Chunk {
                id,
                offset,
                data: chunk,
                eof,
            })
        }
        3 => {
            let id = take_str(&mut data)?;
            let message = take_str(&mut data)?;
            Some(SyncData::Error { id, message })
        }
        _ => None,
    }
}
