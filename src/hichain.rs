// HiChain ISO authentication, based on Gadgetbridge's Huawei implementation.
use anyhow::{Context, Result, ensure};
use openssl::{
    hash::MessageDigest,
    memcmp,
    pkey::PKey,
    sha::sha256,
    sign::Signer,
    symm::{self, Cipher},
};
use serde_json::{Value, json};
use zeroize::Zeroizing;

const GROUP: &str = "7B0BC0CBCE474F6C238D9661C63400B797B166EA7849B3A370FC73A9A236E989";
const APP: &str = "com.huawei.health";
const PIN_V1: [u8; 16] = [
    0x70, 0xfb, 0x6c, 0x24, 0x03, 0x5f, 0xdb, 0x55, 0x2f, 0x38, 0x89, 0x8a, 0xee, 0xde, 0x3f, 0x69,
];

pub fn random<const N: usize>() -> Result<[u8; N]> {
    let mut value = [0; N];
    getrandom::fill(&mut value).map_err(|_| {
        anyhow::anyhow!(tr!(
            "Could not generate secure random data.",
            "Güvenli rastgele değer üretilemedi."
        ))
    })?;
    Ok(value)
}

pub fn tlv(out: &mut Vec<u8>, tag: u8, value: &[u8]) {
    out.push(tag);
    let length = value.len();
    if length >= 128 * 128 {
        out.push((length >> 14) as u8 | 128);
    }
    if length >= 128 {
        out.push(((length >> 7) & 127) as u8 | 128);
    }
    out.push((length & 127) as u8);
    out.extend_from_slice(value);
}

pub fn decrypt_pin(data: &[u8], iv: &[u8], gcm: bool) -> Result<Zeroizing<Vec<u8>>> {
    let pin = if gcm {
        decrypt_gcm(
            &PIN_V1,
            iv.get(..12).context(tr!(
                "Missing PIN initialization vector.",
                "PIN başlangıç değeri eksik."
            ))?,
            &[],
            data,
        )?
    } else {
        Zeroizing::new(
            symm::decrypt(
                Cipher::aes_128_cbc(),
                &PIN_V1,
                Some(iv.get(..16).context(tr!(
                    "Missing PIN initialization vector.",
                    "PIN başlangıç değeri eksik."
                ))?),
                data,
            )
            .context(tr!(
                "Could not decrypt the PIN response.",
                "Bilekliğin PIN yanıtı çözülemedi."
            ))?,
        )
    };
    ensure!(
        !pin.is_empty() && pin.len() <= 32,
        tr!(
            "Invalid PIN response from the band.",
            "Bilekliğin PIN yanıtı geçersiz."
        )
    );
    Ok(pin)
}

fn hmac(key: &[u8], parts: &[&[u8]]) -> Result<Zeroizing<Vec<u8>>> {
    let key = PKey::hmac(key)?;
    let mut signer = Signer::new(MessageDigest::sha256(), &key)?;
    for part in parts {
        signer.update(part)?;
    }
    Ok(Zeroizing::new(signer.sign_to_vec()?))
}

fn hkdf(key: &[u8], salt: &[u8], info: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    let prk = hmac(salt, &[key])?;
    hmac(&prk, &[info, &[1]])
}

pub fn encrypt_gcm(key: &[u8], iv: &[u8], aad: &[u8], plain: &[u8]) -> Result<Vec<u8>> {
    let mut tag = [0; 16];
    let mut cipher =
        symm::encrypt_aead(Cipher::aes_256_gcm(), key, Some(iv), aad, plain, &mut tag)?;
    cipher.extend_from_slice(&tag);
    Ok(cipher)
}

pub fn decrypt_gcm(key: &[u8], iv: &[u8], aad: &[u8], data: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    ensure!(
        data.len() >= 16 && matches!(iv.len(), 12 | 16),
        tr!(
            "Incomplete encrypted HiChain response.",
            "HiChain şifreli yanıtı eksik."
        )
    );
    let (cipher, tag) = data.split_at(data.len() - 16);
    let algorithm = if key.len() == 16 {
        Cipher::aes_128_gcm()
    } else {
        Cipher::aes_256_gcm()
    };
    Ok(Zeroizing::new(
        symm::decrypt_aead(algorithm, key, Some(iv), aad, cipher, tag).context(tr!(
            "Could not verify encrypted HiChain response.",
            "HiChain şifreli yanıtı doğrulanamadı."
        ))?,
    ))
}

pub struct Exchange {
    client: String,
    request_id: i64,
    first: bool,
    salt: [u8; 16],
    seed: [u8; 32],
    psk: Zeroizing<Vec<u8>>,
}

impl Exchange {
    pub fn new(client: &str, secret: &[u8], first: bool) -> Result<Self> {
        let seed = random::<32>()?;
        let key = if first {
            let pin_hex = Zeroizing::new(hex::encode_upper(secret));
            Zeroizing::new(sha256(pin_hex.as_bytes()).to_vec())
        } else {
            Zeroizing::new(secret.to_vec())
        };
        Ok(Self {
            client: client.into(),
            request_id: i64::from_be_bytes(random::<8>()?) & i64::MAX,
            first,
            salt: random()?,
            seed,
            psk: hmac(&key, &[&seed])?,
        })
    }

    pub fn message(&self, step: u8, mut payload: Value) -> Result<Vec<u8>> {
        payload["version"] = json!({"minVersion":"1.0.0","currentVersion":"2.0.16"});
        let mut root = json!({"authForm":0,"payload":payload,"groupAndModuleVersion":"2.0.1",
            "message":if self.first { step } else { step | 16 }});
        if self.first {
            root["requestId"] = json!(self.request_id.to_string());
            root["groupId"] = json!(GROUP);
            root["groupName"] = json!("health_group_name");
            root["groupOp"] = json!(2);
            root["groupType"] = json!(256);
            root["peerDeviceId"] = json!(self.client);
            root["connDeviceId"] = json!(self.client);
            root["appId"] = json!(APP);
            root["ownerName"] = json!("");
        } else {
            root["isDeviceLevel"] = json!(false);
        }
        let mut out = Vec::new();
        tlv(&mut out, 1, &serde_json::to_vec(&root)?);
        tlv(&mut out, 2, &[self.operation()]);
        tlv(&mut out, 3, &self.request_id.to_be_bytes());
        Ok(out)
    }

    fn operation(&self) -> u8 {
        if self.first { 1 } else { 2 }
    }

    pub fn start(&self) -> Result<Vec<u8>> {
        let mut payload = json!({"isoSalt":hex::encode_upper(self.salt),
            "peerAuthId":hex::encode_upper(&self.client),"operationCode":self.operation(),
            "seed":hex::encode_upper(self.seed),"peerUserType":0});
        if !self.first {
            payload["pkgName"] = json!("com.huawei.devicegroupmanage");
            payload["serviceType"] = json!(GROUP);
            payload["keyLength"] = json!(32);
        }
        self.message(1, payload)
    }

    pub fn verify_peer(&self, payload: &Value) -> Result<(Vec<u8>, SessionKeys)> {
        let peer_salt = field(payload, "isoSalt")?;
        let peer_id = field(payload, "peerAuthId")?;
        ensure!(
            peer_salt.len() == 16 && !peer_id.is_empty() && peer_id.len() <= 128,
            tr!(
                "Invalid HiChain device ID.",
                "HiChain cihaz kimliği geçersiz."
            )
        );
        let supplied = field(payload, "token")?;
        let client = self.client.as_bytes();
        let expected = hmac(&self.psk, &[&peer_salt, &self.salt, client, &peer_id])?;
        ensure!(
            supplied.len() == expected.len() && memcmp::eq(&supplied, &expected),
            tr!(
                "Could not verify the band's HiChain identity.",
                "Bilekliğin HiChain kimliği doğrulanamadı."
            )
        );
        let token = hmac(&self.psk, &[&self.salt, &peer_salt, &peer_id, client])?;
        let salt = [&self.salt[..], &peer_salt].concat();
        let key = hkdf(&self.psk, &salt, b"hichain_iso_session_key")?;
        Ok((
            self.message(
                2,
                json!({"peerAuthId":hex::encode_upper(client),"token":hex::encode_upper(&*token)}),
            )?,
            SessionKeys { salt, key },
        ))
    }

    pub fn verify_status(&self, payload: &Value) -> Result<()> {
        let reply = field(payload, "returnCodeMac")?;
        let expected = hmac(&self.psk, &[&[0; 4]])?;
        ensure!(
            reply.len() == expected.len() && memcmp::eq(&reply, &expected),
            tr!(
                "Invalid HiChain status signature.",
                "Bilekliğin HiChain durum imzası geçersiz."
            )
        );
        Ok(())
    }

    pub fn finish(&self, keys: &SessionKeys) -> Result<Vec<u8>> {
        let nonce = random::<12>()?;
        let encrypted = encrypt_gcm(&keys.key, &nonce, b"hichain_iso_result", &[0; 4])?;
        self.message(
            if self.first { 4 } else { 3 },
            json!({"nonce":hex::encode_upper(nonce),
            "encResult":hex::encode_upper(encrypted),"operationCode":self.operation()}),
        )
    }
}

pub struct SessionKeys {
    salt: Vec<u8>,
    pub key: Zeroizing<Vec<u8>>,
}

impl SessionKeys {
    pub fn transaction_key(&self) -> Result<Zeroizing<Vec<u8>>> {
        hkdf(&self.key, &self.salt, b"hichain_return_key")
    }
}

pub fn field(value: &Value, name: &str) -> Result<Vec<u8>> {
    let encoded = value[name].as_str().context(tr!(
        "Missing required field in HiChain response.",
        "HiChain yanıtında beklenen alan eksik."
    ))?;
    hex::decode(encoded).context(tr!(
        "Invalid data in HiChain response.",
        "HiChain yanıtında geçersiz veri var."
    ))
}

pub fn parse_payload(raw: &[u8]) -> Result<Value> {
    let raw = raw.split(|byte| *byte == 0).next().unwrap_or_default();
    let root: Value = serde_json::from_slice(raw).map_err(|_| {
        anyhow::anyhow!(tr!(
            "Band declined the HiChain request.",
            "Bileklik HiChain isteğini kabul etmedi."
        ))
    })?;
    if let Some(error) = root["errorCode"].as_i64() {
        ensure!(
            error == 0,
            tr_format!(
                "The band returned a HiChain error ({error}).",
                "Bileklik HiChain hata kodu döndürdü ({error})."
            )
        );
    }
    ensure!(
        root.is_object(),
        tr!("Invalid HiChain response.", "HiChain yanıtı geçersiz.")
    );
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_peer_hmac_and_gcm_tag() -> Result<()> {
        let exchange = Exchange::new("1122334455667788", b"pin", true)?;
        let peer_salt = [9; 16];
        let peer_id = b"test-band";
        let proof = hmac(
            &exchange.psk,
            &[
                &peer_salt,
                &exchange.salt,
                exchange.client.as_bytes(),
                peer_id,
            ],
        )?;
        let mut peer = json!({"isoSalt":hex::encode(peer_salt), "peerAuthId":hex::encode(peer_id), "token":hex::encode(&*proof)});
        let (_, keys) = exchange.verify_peer(&peer)?;
        peer["token"] = json!(hex::encode([0; 32]));
        assert!(exchange.verify_peer(&peer).is_err());
        let iv = [1; 16];
        let key = keys.transaction_key()?;
        let mut data = encrypt_gcm(&key, &iv, b"a", b"example")?;
        assert_eq!(&**decrypt_gcm(&key, &iv, b"a", &data)?, b"example");
        data[0] ^= 1;
        assert!(decrypt_gcm(&key, &iv, b"a", &data).is_err());
        Ok(())
    }
}
