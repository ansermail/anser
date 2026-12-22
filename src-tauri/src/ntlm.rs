//! NTLMv2 客户端（MS-NLMP 子集）：为 EWS Exchange 账号提供 HTTP NTLM 认证。
//! 仅实现 Type1/Type2/Type3 消息与 NTOWFv2/NTLMv2 响应计算，不含会话签名。
#![allow(dead_code)] // 由后续 EWS SOAP 客户端任务接入；接入后移除本允许

use base64::Engine;
use hmac::{Hmac, Mac};
use md4::{Digest, Md4};
use md5::Md5;
type HmacMd5 = Hmac<Md5>;

fn hmac_md5(key: &[u8], data: &[u8]) -> [u8; 16] {
    let mut m = HmacMd5::new_from_slice(key).unwrap();
    m.update(data);
    let out = m.finalize().into_bytes();
    let mut r = [0u8; 16];
    r.copy_from_slice(&out);
    r
}
fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect()
}
pub fn ntowf_v2(password: &str, user: &str, domain: &str) -> [u8; 16] {
    let mut h = Md4::new();
    h.update(utf16(password));
    let nt_hash = h.finalize();
    hmac_md5(
        &nt_hash,
        &utf16(&format!("{}{}", user.to_uppercase(), domain)),
    )
}
pub fn ntlm_v2_response(key: &[u8; 16], server_challenge: &[u8; 8], blob: &[u8]) -> Vec<u8> {
    let mut data = server_challenge.to_vec();
    data.extend_from_slice(blob);
    let mut out = hmac_md5(key, &data).to_vec();
    out.extend_from_slice(blob);
    out
}
const F_UNICODE: u32 = 0x1;
const F_REQUEST_TARGET: u32 = 0x4;
const F_NTLM: u32 = 0x200;
const F_ALWAYS_SIGN: u32 = 0x8000;
const F_EXTENDED_SESSIONSECURITY: u32 = 0x80000;
const F_TARGET_INFO: u32 = 0x800000;
const F_VERSION: u32 = 0x02000000;
pub fn type1() -> Vec<u8> {
    let flags = F_UNICODE
        | F_REQUEST_TARGET
        | F_NTLM
        | F_ALWAYS_SIGN
        | F_EXTENDED_SESSIONSECURITY
        | F_TARGET_INFO;
    let mut v = b"NTLMSSP\0".to_vec();
    v.extend_from_slice(&1u32.to_le_bytes());
    v.extend_from_slice(&flags.to_le_bytes());
    v.extend_from_slice(&[0u8; 16]); // domain/workstation fields empty
    v
}
pub struct NtlmChallenge {
    pub server_challenge: [u8; 8],
    pub flags: u32,
    pub domain: String,
    pub target_info: Vec<u8>,
    pub timestamp: Option<u64>,
    pub mic_required: bool,
    pub raw_type2: Vec<u8>,
}
fn sec(raw: &[u8], off: usize) -> (usize, usize, usize) {
    let l = u16::from_le_bytes(raw[off..off + 2].try_into().unwrap()) as usize;
    let o = u32::from_le_bytes(raw[off + 4..off + 8].try_into().unwrap()) as usize;
    (l, 0, o)
}
pub fn parse_type2(raw: &[u8]) -> Result<NtlmChallenge, String> {
    if raw.len() < 48 || &raw[0..8] != b"NTLMSSP\0" {
        return Err("NTLM Type2 消息无效".into());
    }
    let kind = u32::from_le_bytes(raw[8..12].try_into().unwrap());
    if kind != 2 {
        return Err("NTLM 挑战类型错误".into());
    }
    let flags = u32::from_le_bytes(raw[20..24].try_into().unwrap());
    let mut server_challenge = [0u8; 8];
    server_challenge.copy_from_slice(&raw[24..32]);
    let (il, _, io) = sec(raw, 40);
    let info = raw
        .get(io..io + il)
        .ok_or("NTLM Type2 TargetInfo 越界")?
        .to_vec();
    let mut domain = String::new();
    let mut timestamp = None;
    let mut mic_required = false;
    let mut j = 0;
    while j + 4 <= info.len() {
        let avid = u16::from_le_bytes(info[j..j + 2].try_into().unwrap());
        let alen = u16::from_le_bytes(info[j + 2..j + 4].try_into().unwrap()) as usize;
        if avid == 0 {
            break;
        }
        let val = info.get(j + 4..j + 4 + alen).ok_or("NTLM AV 对越界")?;
        match avid {
            2 => {
                domain = String::from_utf16_lossy(
                    &val.chunks_exact(2)
                        .map(|c| u16::from_le_bytes([c[0], c[1]]))
                        .collect::<Vec<u16>>(),
                )
            }
            7 if alen == 8 => timestamp = Some(u64::from_le_bytes(val.try_into().unwrap())),
            6 if alen == 4 => mic_required = u32::from_le_bytes(val.try_into().unwrap()) & 0x2 != 0,
            _ => {}
        }
        j += 4 + alen;
    }
    Ok(NtlmChallenge {
        server_challenge,
        flags,
        domain,
        target_info: info,
        timestamp,
        mic_required,
        raw_type2: raw.to_vec(),
    })
}
fn filetime_now() -> u64 {
    (chrono::Utc::now().timestamp_millis() as u64 + 11644473600000) * 10000
}
fn rand8() -> [u8; 8] {
    let mut b = [0u8; 8];
    getrandom::getrandom(&mut b).expect("系统随机源不可用");
    b
}
fn put_sec(v: &mut Vec<u8>, fields_off: usize, payload: &[u8], payload_off: &mut usize) {
    v[fields_off..fields_off + 2].copy_from_slice(&(payload.len() as u16).to_le_bytes());
    v[fields_off + 2..fields_off + 4].copy_from_slice(&(payload.len() as u16).to_le_bytes());
    v[fields_off + 4..fields_off + 8].copy_from_slice(&(*payload_off as u32).to_le_bytes());
    *payload_off += payload.len();
}
pub fn type3(
    ch: &NtlmChallenge,
    user: &str,
    password: &str,
    workstation: &str,
) -> Result<Vec<u8>, String> {
    let key = ntowf_v2(password, user, &ch.domain);
    let client_challenge: [u8; 8] = rand8();
    let ts = ch.timestamp.unwrap_or_else(filetime_now);
    let mut blob = vec![1u8, 1, 0, 0];
    blob.extend_from_slice(&0u32.to_le_bytes());
    blob.extend_from_slice(&ts.to_le_bytes());
    blob.extend_from_slice(&client_challenge);
    blob.extend_from_slice(&0u32.to_le_bytes());
    let mut info = ch.target_info.clone();
    if ch.mic_required {
        // 在终止符前插入 MsvAvFlags(6, len 4, value 0x2)（MS-NLMP 2.2.2.1）
        let term = info.len().saturating_sub(4);
        let mut av = 6u16.to_le_bytes().to_vec();
        av.extend_from_slice(&4u16.to_le_bytes());
        av.extend_from_slice(&2u32.to_le_bytes());
        info.splice(term..term, av);
    }
    blob.extend_from_slice(&info);
    blob.extend_from_slice(&0u32.to_le_bytes());
    let nt = ntlm_v2_response(&key, &ch.server_challenge, &blob);
    let lm = {
        let mut d = ch.server_challenge.to_vec();
        d.extend_from_slice(&client_challenge);
        let mut r = hmac_md5(&key, &d)[..16].to_vec();
        r.extend_from_slice(&client_challenge);
        r
    };
    let dom = utf16(&ch.domain);
    let usr = utf16(user);
    let ws = utf16(workstation);
    let flags = (ch.flags | F_UNICODE | F_NTLM | F_EXTENDED_SESSIONSECURITY) & !F_VERSION;
    let mut v = b"NTLMSSP\0".to_vec();
    v.extend_from_slice(&3u32.to_le_bytes());
    v.extend_from_slice(&[0u8; 48]); // 6 个 security buffer fields
    v.extend_from_slice(&flags.to_le_bytes());
    let mut off = 64usize;
    put_sec(&mut v, 12, &lm, &mut off);
    put_sec(&mut v, 20, &nt, &mut off);
    put_sec(&mut v, 28, &dom, &mut off);
    put_sec(&mut v, 36, &usr, &mut off);
    put_sec(&mut v, 44, &ws, &mut off);
    put_sec(&mut v, 52, &[], &mut off);
    v.extend_from_slice(&lm);
    v.extend_from_slice(&nt);
    v.extend_from_slice(&dom);
    v.extend_from_slice(&usr);
    v.extend_from_slice(&ws);
    if ch.mic_required {
        let exported = hmac_md5(&key, &nt[..16]);
        v.extend_from_slice(&[0u8; 16]); // MIC 占位
        let mic_off = v.len() - 16;
        let mut m = HmacMd5::new_from_slice(&exported).unwrap();
        m.update(&type1());
        m.update(&ch.raw_type2);
        m.update(&v);
        let mic = m.finalize().into_bytes();
        v[mic_off..mic_off + 16].copy_from_slice(&mic);
    }
    Ok(v)
}
/// NTLM 握手：返回最终一腿的 (HTTP 状态码, 响应体)，任何状态码（200/401/500…）都以 Ok 返回，
/// 由调用方按状态码与 SOAP Fault 映射错误。Err 只保留给握手协议失败：
/// 首响应非 401/200、401 缺失或非 NTLM 的 WWW-Authenticate、base64 解码失败、Type2 畸形、传输 Err。
/// 首响应即 200 时直接返回该响应体（已认证连接复用），不再重发同一正文——避免 CreateItem 重复提交。
pub fn authenticate(
    mut post: impl FnMut(Option<String>) -> Result<(u16, Option<String>, Vec<u8>), String>,
    user: &str,
    password: &str,
) -> Result<(u16, Vec<u8>), String> {
    let b64e = |v: &[u8]| base64::engine::general_purpose::STANDARD.encode(v);
    let (s1, h1, b1) = post(Some(format!("NTLM {}", b64e(&type1()))))?;
    if s1 == 200 {
        return Ok((200, b1)); // 已认证连接复用：首腿响应即结果
    }
    if s1 != 401 {
        return Err(format!("EWS 认证首响应异常（{s1}）"));
    }
    let chal = h1.ok_or("EWS 401 缺少 WWW-Authenticate")?;
    let b64 = chal
        .strip_prefix("NTLM ")
        .ok_or("EWS 服务器未提供 NTLM 挑战")?
        .trim();
    let raw = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .map_err(|e| format!("NTLM 挑战解码失败：{e}"))?;
    let mut ch = parse_type2(&raw)?;
    ch.raw_type2 = raw;
    let t3 = type3(&ch, user, password, "")?;
    let (s2, _, body) = post(Some(format!("NTLM {}", b64e(&t3))))?;
    Ok((s2, body))
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;
    #[test]
    fn ntowf_v2_ms_nlmp_4_2_4_1_1() {
        // MS-NLMP 4.2.4.1.1: User/Domain/Password
        let k = ntowf_v2("Password", "User", "Domain");
        assert_eq!(hex(&k), "0c868a403bfd7a93a3001ef22ef02e3f");
    }
    #[test]
    fn type1_roundtrip_flags() {
        let t1 = type1();
        assert_eq!(&t1[0..8], b"NTLMSSP\0");
        assert_eq!(u32::from_le_bytes(t1[8..12].try_into().unwrap()), 1);
        let flags = u32::from_le_bytes(t1[12..16].try_into().unwrap());
        assert_ne!(flags & 0x200, 0); // NEGOTIATE_NTLM
        assert_ne!(flags & 0x800000, 0); // TARGET_INFO
    }
    #[test]
    fn type2_parse_and_type3_shape() {
        let ch = parse_type2(&scripted_type2()).unwrap();
        assert_eq!(ch.domain, "KINGDEE");
        assert!(!ch.mic_required);
        let t3 = type3(&ch, "zhang_mao", "pw", "").unwrap();
        assert_eq!(u32::from_le_bytes(t3[8..12].try_into().unwrap()), 3);
        let nt_len = u16::from_le_bytes(t3[20..22].try_into().unwrap()) as usize;
        assert!(nt_len > 24); // NTLMv2
        let flags = u32::from_le_bytes(t3[60..64].try_into().unwrap());
        assert_eq!(flags & 0x02000000, 0); // 不带 VERSION（服务器接受形态）
    }
    #[test]
    fn type2_av_flags_6_sets_mic_and_type3_appends_mic() {
        let ch = parse_type2(&scripted_type2_with_av_flags()).unwrap();
        assert!(
            ch.mic_required,
            "Type2 携带 MsvAvFlags(6)=0x2 时应检出 MIC 要求"
        );
        let t3 = type3(&ch, "zhang_mao", "pw", "").unwrap();
        // MIC 追加在全部 payload 之后：各 security buffer 的终点应比消息末尾少 16 字节
        let mut payload_end = 0usize;
        for off in [12, 20, 28, 36, 44, 52] {
            let (l, _, o) = sec(&t3, off);
            payload_end = payload_end.max(o + l);
        }
        assert_eq!(payload_end + 16, t3.len());
        // 不打印密码派生值：仅以布尔断言 MIC 已被填入（非全零占位）
        assert!(
            t3[t3.len() - 16..].iter().any(|&b| b != 0),
            "MIC 不应为全零占位"
        );
        // NTLMv2 blob（nt 响应去掉前 16 字节 proof）的 target_info 应含 MsvAvFlags(6, len 4, value 0x2)
        let (nl, _, no) = sec(&t3, 20);
        let blob = &t3[no + 16..no + nl];
        // blob 头：0x01 0x01 + 保留 4 + 时间戳 8 + 客户端挑战 8 + 保留 4 = 28 字节
        let info = &blob[28..];
        let mut found = false;
        let mut j = 0;
        while j + 4 <= info.len() {
            let id = u16::from_le_bytes(info[j..j + 2].try_into().unwrap());
            let len = u16::from_le_bytes(info[j + 2..j + 4].try_into().unwrap()) as usize;
            if id == 0 {
                break;
            }
            if id == 6
                && len == 4
                && j + 8 <= info.len()
                && info[j + 4..j + 8] == 2u32.to_le_bytes()
            {
                found = true;
            }
            j += 4 + len;
        }
        assert!(found, "blob target_info 缺少 MsvAvFlags(6)=0x2 AV 对");
    }
    #[test]
    fn handshake_three_legs() {
        let t2 = scripted_type2();
        let mut legs = 0;
        let (status, body) = authenticate(
            |auth| {
                legs += 1;
                match legs {
                    // 裁定 1：Step 3 代码为准——首腿携带 Type1（原稿断言 None 与实现矛盾）
                    1 => {
                        let t1 = b64d(auth.unwrap().strip_prefix("NTLM ").unwrap());
                        assert_eq!(u32::from_le_bytes(t1[8..12].try_into().unwrap()), 1);
                        Ok((401, Some(format!("NTLM {}", b64(&t2))), Vec::new()))
                    }
                    2 => {
                        let t3 = b64d(auth.unwrap().strip_prefix("NTLM ").unwrap());
                        assert_eq!(u32::from_le_bytes(t3[8..12].try_into().unwrap()), 3);
                        Ok((200, None, b"ok".to_vec()))
                    }
                    _ => panic!("too many legs"),
                }
            },
            "u",
            "p",
        )
        .unwrap();
        assert_eq!(status, 200);
        assert_eq!(body, b"ok");
        assert_eq!(legs, 2);
    }
    #[test]
    fn final_leg_401_returned_as_ok_not_err() {
        // 最终腿 401：原样返回 (401, body) 交给调用方映射，不发第三腿
        let t2 = scripted_type2();
        let mut legs = 0;
        let (status, body) = authenticate(
            |auth| {
                legs += 1;
                match legs {
                    1 => {
                        assert!(auth.unwrap().starts_with("NTLM "));
                        Ok((401, Some(format!("NTLM {}", b64(&t2))), Vec::new()))
                    }
                    2 => {
                        assert!(auth.unwrap().starts_with("NTLM "));
                        Ok((401, None, b"denied".to_vec()))
                    }
                    _ => panic!("不应发起第三腿"),
                }
            },
            "u",
            "p",
        )
        .unwrap();
        assert_eq!(status, 401);
        assert_eq!(body, b"denied");
        assert_eq!(legs, 2);
    }
    #[test]
    fn first_leg_200_returns_body_without_second_post() {
        // 首腿即 200（已认证连接复用）：恰好一次 post，直接返回该响应体，不重发正文
        let mut posts = 0;
        let (status, body) = authenticate(
            |auth| {
                posts += 1;
                assert_eq!(posts, 1, "首腿 200 后不应再次 POST 同一正文");
                assert!(auth.unwrap().starts_with("NTLM "));
                Ok((200, None, b"already-ok".to_vec()))
            },
            "u",
            "p",
        )
        .unwrap();
        assert_eq!(status, 200);
        assert_eq!(body, b"already-ok");
        assert_eq!(posts, 1);
    }
    #[test]
    #[ignore] // 本地校准：EWS_CALIBRATION_FILE 指向 /tmp 解析出的 json（含 type2/type3 base64 与密码），严禁提交向量
    fn calibration_against_server_accepted_type3() {
        let path = std::env::var("EWS_CALIBRATION_FILE").unwrap();
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let ch = parse_type2(&b64d(v["type2"].as_str().unwrap())).unwrap();
        let _t3 = type3(
            &ch,
            v["user"].as_str().unwrap(),
            v["password"].as_str().unwrap(),
            "",
        )
        .unwrap();
        // 比较 NTLMv2 response：用服务器接受 Type3 的 blob 重算必须逐字节相等。
        // 域取自接受 Type3 的 DomainName 字段（抓包客户端未携带域，为空串），
        // 而非挑战 AV 对的 NbDomain——NTOWFv2 必须用客户端实际使用的域才能对账。
        let accepted = b64d(v["type3"].as_str().unwrap());
        let (dl, _, doff) = sec(&accepted, 28);
        let dom_raw = &accepted[doff..doff + dl];
        let aflags = u32::from_le_bytes(accepted[60..64].try_into().unwrap());
        let domain = if aflags & 0x1 != 0 {
            String::from_utf16_lossy(
                &dom_raw
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect::<Vec<u16>>(),
            )
        } else {
            String::from_utf8_lossy(dom_raw).into_owned()
        };
        let (l, _, o) = sec(&accepted, 20);
        let nt = &accepted[o..o + l];
        let blob = &nt[16..];
        let mine = ntlm_v2_response(
            &ntowf_v2(
                v["password"].as_str().unwrap(),
                v["user"].as_str().unwrap(),
                &domain,
            ),
            &ch.server_challenge,
            blob,
        );
        // 断言失败时不打印任何密码派生值
        assert!(
            mine[..16] == nt[..16],
            "NTLMv2 response 与服务器接受值不一致"
        );
    }

    fn hex(v: &[u8]) -> String {
        v.iter().map(|b| format!("{b:02x}")).collect()
    }
    fn b64(v: &[u8]) -> String {
        base64::engine::general_purpose::STANDARD.encode(v)
    }
    fn b64d(s: &str) -> Vec<u8> {
        base64::engine::general_purpose::STANDARD.decode(s).unwrap()
    }
    // 固定 AV 对构造的 Type2：domain=KINGDEE、无 AvFlags
    fn scripted_type2() -> Vec<u8> {
        scripted_type2_impl(false)
    }
    // 同上，但在终止符前携带 MsvAvFlags(6, len 4, value 0x2)
    fn scripted_type2_with_av_flags() -> Vec<u8> {
        scripted_type2_impl(true)
    }
    fn scripted_type2_impl(with_av_flags: bool) -> Vec<u8> {
        let mut info = Vec::new();
        let mut push_av = |id: u16, val: Vec<u8>| {
            info.extend_from_slice(&id.to_le_bytes());
            info.extend_from_slice(&(val.len() as u16).to_le_bytes());
            info.extend_from_slice(&val);
        };
        push_av(2, utf16("KINGDEE")); // MsvAvNbDomainName
        push_av(4, utf16("kingdee.gbl")); // MsvAvDnsDomainName
        push_av(7, 132_500_000_000_000_000u64.to_le_bytes().to_vec()); // MsvAvTimestamp
        if with_av_flags {
            push_av(6, 2u32.to_le_bytes().to_vec()); // MsvAvFlags：要求 MIC
        }
        info.extend_from_slice(&[0u8; 4]); // MsvAvEOL
        let mut v = b"NTLMSSP\0".to_vec();
        v.extend_from_slice(&2u32.to_le_bytes());
        v.extend_from_slice(&[0u8; 8]); // TargetName fields 为空
        v.extend_from_slice(&0x0289_8206u32.to_le_bytes());
        v.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]); // 固定 server challenge
        v.extend_from_slice(&[0u8; 8]); // reserved
        v.extend_from_slice(&(info.len() as u16).to_le_bytes());
        v.extend_from_slice(&(info.len() as u16).to_le_bytes());
        v.extend_from_slice(&48u32.to_le_bytes());
        v.extend_from_slice(&info);
        v
    }
}
