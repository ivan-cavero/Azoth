//! pcapng statistics and passive network analysis (TLS SNI, DTLS, UDP flows).
//!
//! The pcapng input is untrusted: every block length, packet capture length and
//! TLS offset is bounds-checked. Ported from reverse/tools/wire/net.py and the
//! `pcapng_stats` helper of `nw_capture.py`.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::Path;

use crate::error::{Error, Result};
use crate::json::{PyJson, object};
use crate::patterns::role_for_host;

/// One IPv4 packet view.
struct L3<'a> {
    proto: u8,
    src: String,
    dst: String,
    l4: &'a [u8],
}

struct Counter {
    entries: Vec<(String, u64)>,
    index: HashMap<String, usize>,
}

impl Counter {
    fn new() -> Self {
        Self {
            entries: Vec::new(),
            index: HashMap::new(),
        }
    }

    fn add(&mut self, key: &str) {
        if let Some(&i) = self.index.get(key) {
            self.entries[i].1 += 1;
        } else {
            self.index.insert(key.to_string(), self.entries.len());
            self.entries.push((key.to_string(), 1));
        }
    }

    fn add_amount(&mut self, key: &str, amount: u64) {
        if let Some(&i) = self.index.get(key) {
            self.entries[i].1 += amount;
        } else {
            self.index.insert(key.to_string(), self.entries.len());
            self.entries.push((key.to_string(), amount));
        }
    }

    fn get(&self, key: &str) -> u64 {
        self.index.get(key).map_or(0, |&i| self.entries[i].1)
    }

    fn most_common(&self, limit: Option<usize>) -> Vec<(String, u64)> {
        let mut rows = self.entries.clone();
        rows.sort_by_key(|a| std::cmp::Reverse(a.1));
        if let Some(limit) = limit {
            rows.truncate(limit);
        }
        rows
    }
}

fn read_u32_le(data: &[u8], off: usize) -> Option<u32> {
    let slice = data.get(off..off + 4)?;
    let bytes: [u8; 4] = slice.try_into().ok()?;
    Some(u32::from_le_bytes(bytes))
}

fn read_u16_be(data: &[u8], off: usize) -> Option<u16> {
    let slice = data.get(off..off + 2)?;
    let bytes: [u8; 2] = slice.try_into().ok()?;
    Some(u16::from_be_bytes(bytes))
}

/// Visit each Enhanced Packet Block packet, stopping on any malformed header.
fn for_each_pcapng_packet(data: &[u8], mut visit: impl FnMut(&[u8])) {
    let total = data.len();
    let mut off = 0usize;
    while off + 8 <= total {
        let Some(btype) = read_u32_le(data, off) else {
            break;
        };
        let Some(blen_u32) = read_u32_le(data, off + 4) else {
            break;
        };
        let blen = blen_u32 as usize;
        let Some(next) = off.checked_add(blen) else {
            break;
        };
        if blen < 12 || next > total {
            break;
        }
        if btype == 6 && blen >= 32 {
            let caplen = read_u32_le(data, off + 20).unwrap_or(0) as usize;
            let start = off + 28;
            let end = start.saturating_add(caplen).min(total);
            let packet = if start <= total {
                &data[start..end]
            } else {
                &[]
            };
            visit(packet);
        }
        off = next;
        if blen == 0 {
            break;
        }
    }
}

fn find_ip_off(pkt: &[u8]) -> Option<usize> {
    if pkt.len() < 20 {
        return None;
    }
    let limit = std::cmp::min(pkt.len() - 20, 80);
    for i in 0..limit {
        let vi = pkt[i];
        if (vi & 0xF0) != 0x40 {
            continue;
        }
        let ihl = usize::from(vi & 0x0F) * 4;
        if ihl < 20 || i + ihl + 4 > pkt.len() {
            continue;
        }
        if !matches!(pkt[i + 9], 1 | 6 | 17) {
            continue;
        }
        return Some(i);
    }
    None
}

fn decode_l3(pkt: &[u8]) -> Option<L3<'_>> {
    let ip_off = find_ip_off(pkt)?;
    let ihl = usize::from(pkt[ip_off] & 0x0F) * 4;
    let proto = pkt[ip_off + 9];
    let src = format!(
        "{}.{}.{}.{}",
        pkt[ip_off + 12],
        pkt[ip_off + 13],
        pkt[ip_off + 14],
        pkt[ip_off + 15]
    );
    let dst = format!(
        "{}.{}.{}.{}",
        pkt[ip_off + 16],
        pkt[ip_off + 17],
        pkt[ip_off + 18],
        pkt[ip_off + 19]
    );
    let l4_start = ip_off + ihl;
    let l4 = pkt.get(l4_start..).unwrap_or(&[]);
    Some(L3 {
        proto,
        src,
        dst,
        l4,
    })
}

/// `ClientHello` SNI in one TLS segment, matching net.py `extract_sni`.
#[must_use]
pub(crate) fn extract_sni(payload: &[u8]) -> Option<String> {
    if payload.len() < 40 {
        return None;
    }
    let mut rec = payload;
    if rec[0] != 0x16 || rec[1] != 0x03 {
        let idx = rec.windows(2).position(|w| w == [0x16, 0x03])?;
        if idx + 40 > rec.len() {
            return None;
        }
        rec = &rec[idx..];
    }
    let mut i = 0usize;
    while i + 9 < rec.len() {
        if rec.get(i..i + 2) == Some(&[0x00, 0x00]) && rec.get(i + 6) == Some(&0x00) {
            let ext_len = usize::from(read_u16_be(rec, i + 2).unwrap_or(0));
            let list_len = usize::from(read_u16_be(rec, i + 4).unwrap_or(0));
            let name_len = usize::from(read_u16_be(rec, i + 7).unwrap_or(0));
            if ext_len == list_len + 2
                && name_len > 3
                && name_len < 253
                && list_len >= name_len + 3
                && i + 9 + name_len <= rec.len()
            {
                let host = &rec[i + 9..i + 9 + name_len];
                match std::str::from_utf8(host) {
                    Ok(s) if s.is_ascii() && s.contains('.') => return Some(s.to_string()),
                    _ => {
                        i += 1;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    None
}

/// DTLS handshake hello record (1.0 FE FF or 1.2 FE FD).
#[must_use]
pub(crate) fn is_dtls_hello(payload: &[u8]) -> bool {
    payload.len() >= 13
        && payload[0] == 0x16
        && payload[1] == 0xFE
        && matches!(payload[2], 0xFF | 0xFD)
}

/// pcapng connection statistics written to report.
#[derive(Debug, Clone)]
pub(crate) struct PcapStats {
    pub packets: u64,
    pub top_ips: Vec<(String, u64, u64)>,
    pub top_udp_endpoints: Vec<(String, u64)>,
    pub l4: Vec<(String, u64)>,
    pub top_ports: Vec<(String, u64)>,
}

impl PcapStats {
    /// JSON structure written to `network/pcap_stats.json`.
    #[must_use]
    pub(crate) fn to_json(&self) -> PyJson {
        let top_ips = self
            .top_ips
            .iter()
            .map(|(ip, pkts, bytes)| {
                object! {
                    "ip" => ip.as_str(),
                    "pkts" => *pkts,
                    "bytes" => *bytes,
                }
            })
            .collect();
        let top_udp = self
            .top_udp_endpoints
            .iter()
            .map(|(endpoint, pkts)| {
                object! {
                    "endpoint" => endpoint.as_str(),
                    "pkts" => *pkts,
                }
            })
            .collect();
        let l4 = self
            .l4
            .iter()
            .map(|(proto, count)| (proto.clone(), PyJson::from(*count)))
            .collect();
        let top_ports = self
            .top_ports
            .iter()
            .map(|(port, pkts)| {
                object! {
                    "port" => port.as_str(),
                    "pkts" => *pkts,
                }
            })
            .collect();
        object! {
            "packets" => self.packets,
            "top_ips" => PyJson::Array(top_ips),
            "top_udp_endpoints" => PyJson::Array(top_udp),
            "l4" => PyJson::Object(l4),
            "top_ports" => PyJson::Array(top_ports),
        }
    }

    /// Python `repr` of the l4 dict, e.g. `{'TCP': 5}`, for REPORT.md.
    #[must_use]
    pub(crate) fn l4_repr(&self) -> String {
        let inner: Vec<String> = self.l4.iter().map(|(k, v)| format!("'{k}': {v}")).collect();
        format!("{{{}}}", inner.join(", "))
    }
}

fn acc_packet(pkt: &[u8], stats: &mut StatsAcc) {
    let Some(ip_off) = find_ip_off(pkt) else {
        return;
    };
    let ihl = usize::from(pkt[ip_off] & 0x0F) * 4;
    let proto = pkt[ip_off + 9];
    let src = format!(
        "{}.{}.{}.{}",
        pkt[ip_off + 12],
        pkt[ip_off + 13],
        pkt[ip_off + 14],
        pkt[ip_off + 15]
    );
    let dst = format!(
        "{}.{}.{}.{}",
        pkt[ip_off + 16],
        pkt[ip_off + 17],
        pkt[ip_off + 18],
        pkt[ip_off + 19]
    );
    let plen = (pkt.len() - ip_off) as u64;
    for addr in [&src, &dst] {
        stats.ip_bytes.add_amount(addr, plen);
        stats.ip_pkts.add(addr);
    }
    let l4_off = ip_off + ihl;
    if proto == 6 {
        stats.proto.add("TCP");
        if l4_off + 4 <= pkt.len() {
            let sp = read_u16_be(pkt, l4_off).unwrap_or(0);
            let dp = read_u16_be(pkt, l4_off + 2).unwrap_or(0);
            stats.ports.add(&format!("TCP/{sp}"));
            stats.ports.add(&format!("TCP/{dp}"));
        }
    } else if proto == 17 {
        stats.proto.add("UDP");
        if l4_off + 4 <= pkt.len() {
            let sp = read_u16_be(pkt, l4_off).unwrap_or(0);
            let dp = read_u16_be(pkt, l4_off + 2).unwrap_or(0);
            stats.ports.add(&format!("UDP/{sp}"));
            stats.ports.add(&format!("UDP/{dp}"));
            stats.udp_endpoints.add(&format!("{src}:{sp}->{dst}:{dp}"));
        }
    }
}

struct StatsAcc {
    packets: u64,
    ip_bytes: Counter,
    ip_pkts: Counter,
    ports: Counter,
    proto: Counter,
    udp_endpoints: Counter,
}

/// Statistics for a pcapng, or None when it is absent or unreadable.
#[must_use]
pub(crate) fn pcapng_stats(path: &Path) -> Option<PcapStats> {
    if !path.exists() {
        return None;
    }
    let Ok(data) = fs::read(path) else {
        return None;
    };
    let mut acc = StatsAcc {
        packets: 0,
        ip_bytes: Counter::new(),
        ip_pkts: Counter::new(),
        ports: Counter::new(),
        proto: Counter::new(),
        udp_endpoints: Counter::new(),
    };
    for_each_pcapng_packet(&data, |pkt| {
        acc.packets += 1;
        acc_packet(pkt, &mut acc);
    });
    let top_ips = acc
        .ip_pkts
        .most_common(Some(30))
        .into_iter()
        .map(|(ip, pkts)| {
            let bytes = acc.ip_bytes.get(&ip);
            (ip, pkts, bytes)
        })
        .collect();
    let l4 = acc
        .proto
        .entries
        .iter()
        .map(|(k, v)| (k.clone(), *v))
        .collect();
    Some(PcapStats {
        packets: acc.packets,
        top_ips,
        top_udp_endpoints: acc.udp_endpoints.most_common(Some(20)),
        l4,
        top_ports: acc.ports.most_common(Some(20)),
    })
}

#[derive(Hash, Eq, PartialEq, Clone)]
struct Endpoint {
    ip: String,
    port: u16,
}

fn ordered_endpoints(a: Endpoint, b: Endpoint) -> (Endpoint, Endpoint) {
    if (&a.ip, a.port) <= (&b.ip, b.port) {
        (a, b)
    } else {
        (b, a)
    }
}

#[derive(Hash, Eq, PartialEq, Clone)]
struct FlowKey {
    pair: (Endpoint, Endpoint),
    proto: &'static str,
}

struct Flow {
    proto: &'static str,
    a: String,
    b: String,
    pkts: u64,
    bytes: u64,
    sni: BTreeSet<String>,
    dtls_hellos: u64,
    dtls_records: u64,
}

impl Flow {
    fn to_json(&self) -> PyJson {
        let sni: Vec<PyJson> = self.sni.iter().map(|s| PyJson::from(s.as_str())).collect();
        let roles: Vec<PyJson> = self
            .sni
            .iter()
            .map(|s| PyJson::from(role_for_host(s)))
            .collect();
        object! {
            "proto" => self.proto,
            "a" => self.a.as_str(),
            "b" => self.b.as_str(),
            "pkts" => self.pkts,
            "bytes" => self.bytes,
            "sni" => PyJson::Array(sni),
            "roles" => PyJson::Array(roles),
            "dtls_hellos" => self.dtls_hellos,
            "dtls_records" => self.dtls_records,
        }
    }
}

/// Result of analyze: the JSON plus the few rows the CLI prints.
#[derive(Debug, Clone)]
pub(crate) struct AnalyzeOutput {
    pub result: PyJson,
    pub packets: u64,
    pub sni: Vec<(String, u64, String)>,
    pub reps: Vec<(String, String, u64, u64)>,
}

/// Analyze a pcapng; the path string is kept as passed for the JSON "pcap" field.
///
/// # Errors
/// Returns an I/O error if the file cannot be read, or a JSON error writing output.
#[expect(
    clippy::too_many_lines,
    reason = "straight port of net.py analyze_pcap to keep packet accounting identical"
)]
pub(crate) fn analyze_pcap_string(pcap_string: &str, data: &[u8]) -> AnalyzeOutput {
    let mut flows: Vec<Flow> = Vec::new();
    let mut flow_index: HashMap<FlowKey, usize> = HashMap::new();
    let mut sni_hits = Counter::new();
    let mut udp_dtls = Counter::new();
    let mut n: u64 = 0;

    for_each_pcapng_packet(data, |pkt| {
        let Some(parsed) = decode_l3(pkt) else {
            return;
        };
        n += 1;
        if parsed.proto == 6 && parsed.l4.len() >= 20 {
            let sp = read_u16_be(parsed.l4, 0).unwrap_or(0);
            let dp = read_u16_be(parsed.l4, 2).unwrap_or(0);
            let hdr_len = if parsed.l4.len() > 12 {
                usize::from(parsed.l4[12] >> 4) * 4
            } else {
                20
            };
            let payload = parsed.l4.get(hdr_len..).unwrap_or(&[]);
            let pair = ordered_endpoints(
                Endpoint {
                    ip: parsed.src.clone(),
                    port: sp,
                },
                Endpoint {
                    ip: parsed.dst.clone(),
                    port: dp,
                },
            );
            let key = FlowKey { pair, proto: "TCP" };
            let idx = if let Some(&i) = flow_index.get(&key) {
                i
            } else {
                flows.push(Flow {
                    proto: "TCP",
                    a: String::new(),
                    b: String::new(),
                    pkts: 0,
                    bytes: 0,
                    sni: BTreeSet::new(),
                    dtls_hellos: 0,
                    dtls_records: 0,
                });
                let i = flows.len() - 1;
                flow_index.insert(key, i);
                i
            };
            let rec = &mut flows[idx];
            rec.pkts += 1;
            rec.bytes += pkt.len() as u64;
            rec.a = format!("{}:{sp}", parsed.src);
            rec.b = format!("{}:{dp}", parsed.dst);
            if let Some(sni) = extract_sni(payload) {
                rec.sni.insert(sni.clone());
                sni_hits.add(&sni);
            }
        } else if parsed.proto == 17 && parsed.l4.len() >= 8 {
            let sp = read_u16_be(parsed.l4, 0).unwrap_or(0);
            let dp = read_u16_be(parsed.l4, 2).unwrap_or(0);
            let payload = &parsed.l4[8..];
            let pair = ordered_endpoints(
                Endpoint {
                    ip: parsed.src.clone(),
                    port: sp,
                },
                Endpoint {
                    ip: parsed.dst.clone(),
                    port: dp,
                },
            );
            let key = FlowKey { pair, proto: "UDP" };
            let idx = if let Some(&i) = flow_index.get(&key) {
                i
            } else {
                flows.push(Flow {
                    proto: "UDP",
                    a: String::new(),
                    b: String::new(),
                    pkts: 0,
                    bytes: 0,
                    sni: BTreeSet::new(),
                    dtls_hellos: 0,
                    dtls_records: 0,
                });
                let i = flows.len() - 1;
                flow_index.insert(key, i);
                i
            };
            let rec = &mut flows[idx];
            rec.pkts += 1;
            rec.bytes += pkt.len() as u64;
            rec.a = format!("{}:{sp}", parsed.src);
            rec.b = format!("{}:{dp}", parsed.dst);
            let hello = is_dtls_hello(payload)
                || (payload.first() == Some(&0x16)
                    && payload.len() > 13
                    && payload.get(1) == Some(&0xFE));
            if hello {
                rec.dtls_hellos += 1;
                udp_dtls.add(&format!("{}:{sp}->{}:{dp}", parsed.src, parsed.dst));
            }
            if payload.len() > 13 && matches!(payload[0], 0x14..=0x17) && payload[1] == 0xFE {
                rec.dtls_records += 1;
            }
        }
    });

    let mut sorted: Vec<&Flow> = flows.iter().collect();
    sorted.sort_by_key(|a| std::cmp::Reverse(a.pkts));

    let sni: Vec<(String, u64, String)> = sni_hits
        .most_common(None)
        .into_iter()
        .map(|(host, hellos)| {
            let role = role_for_host(&host).to_string();
            (host, hellos, role)
        })
        .collect();
    let sni_json: Vec<PyJson> = sni
        .iter()
        .map(|(host, hellos, role)| {
            object! {
                "host" => host.as_str(),
                "hellos" => *hellos,
                "role" => role.as_str(),
            }
        })
        .collect();

    let reps: Vec<&Flow> = sorted
        .iter()
        .copied()
        .filter(|f| f.proto == "UDP" && (f.dtls_hellos > 0 || f.dtls_records > 0) && f.pkts >= 3)
        .collect();
    let rep_json: Vec<PyJson> = reps.iter().take(20).map(|f| f.to_json()).collect();
    let rep_print: Vec<(String, String, u64, u64)> = reps
        .iter()
        .take(10)
        .map(|f| (f.a.clone(), f.b.clone(), f.pkts, f.bytes))
        .collect();
    let top_json: Vec<PyJson> = sorted.iter().take(40).map(|f| f.to_json()).collect();
    let udp_json: Vec<PyJson> = udp_dtls
        .most_common(Some(15))
        .into_iter()
        .map(|(key, count)| PyJson::Array(vec![PyJson::from(key), PyJson::from(count)]))
        .collect();

    let result = object! {
        "pcap" => pcap_string,
        "packets" => n,
        "sni" => PyJson::Array(sni_json),
        "rep_candidates" => PyJson::Array(rep_json),
        "top_flows" => PyJson::Array(top_json),
        "udp_dtls_sample" => PyJson::Array(udp_json),
    };
    AnalyzeOutput {
        result,
        packets: n,
        sni,
        reps: rep_print,
    }
}

/// Read a pcapng and analyze it.
///
/// # Errors
/// Returns an error when the file cannot be read.
pub(crate) fn analyze_file(pcap: &Path) -> Result<AnalyzeOutput> {
    let data = fs::read(pcap).map_err(|e| Error(format!("{}: {e}", pcap.display())))?;
    let name = pcap.to_string_lossy().into_owned();
    Ok(analyze_pcap_string(&name, &data))
}

/// Analyze a pcapng and write its analysis JSON; returns the output rows.
///
/// # Errors
/// Returns read or write errors.
pub(crate) fn run_analyze(pcap: &Path, out: Option<&Path>) -> Result<AnalyzeOutput> {
    let output = analyze_file(pcap)?;
    let dest = out.map_or_else(|| pcap.with_extension("analysis.json"), Path::to_path_buf);
    crate::json::write_json(&dest, &output.result)?;
    println!("packets {}", output.packets);
    println!("SNI (HTTPS hosts the client named in the TLS handshake):");
    for (host, hellos, role) in output.sni.iter().take(25) {
        println!("  {role:22} {host}  hellos={hellos}");
    }
    println!("REP candidates (UDP+DTLS):");
    for (a, b, pkts, bytes) in output.reps.iter().take(10) {
        println!("  {a}  <->  {b}  pkts={pkts} bytes={bytes}");
    }
    println!("wrote {}", dest.display());
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server_name_extension(host: &[u8]) -> Vec<u8> {
        let mut entry = vec![0u8];
        entry.extend_from_slice(&(host.len() as u16).to_be_bytes());
        entry.extend_from_slice(host);
        let mut out = vec![0, 0];
        out.extend_from_slice(&((2 + entry.len()) as u16).to_be_bytes());
        out.extend_from_slice(&(entry.len() as u16).to_be_bytes());
        out.extend_from_slice(&entry);
        out
    }

    fn client_hello(host: Option<&[u8]>) -> Vec<u8> {
        let extensions = host.map_or_else(Vec::new, server_name_extension);
        let mut body = vec![0x03, 0x03];
        body.extend_from_slice(&[0u8; 32]);
        body.push(0);
        body.extend_from_slice(&[0x00, 0x02, 0x00, 0x2f]);
        body.extend_from_slice(&[0x01, 0x00]);
        body.extend_from_slice(&(extensions.len() as u16).to_be_bytes());
        body.extend_from_slice(&extensions);
        let mut handshake = vec![0x01, 0, 0, 0];
        handshake.push(body.len() as u8);
        handshake.extend_from_slice(&body);
        let mut record = vec![0x16, 0x03, 0x01];
        record.extend_from_slice(&(handshake.len() as u16).to_be_bytes());
        record.extend_from_slice(&handshake);
        record
    }

    #[test]
    fn names_the_host_of_a_real_client_hello() {
        let hello = client_hello(Some(b"tokenservice.amazongames.com"));
        assert_eq!(
            extract_sni(&hello),
            Some("tokenservice.amazongames.com".to_string())
        );
    }

    #[test]
    fn shorter_host_is_not_truncated_to_a_suffix() {
        assert_eq!(
            extract_sni(&client_hello(Some(b"a.io"))),
            Some("a.io".to_string())
        );
    }

    #[test]
    fn client_hello_without_sni_returns_none() {
        assert_eq!(extract_sni(&client_hello(None)), None);
    }

    #[test]
    fn non_tls_payload_returns_none() {
        let payload = b"GET / HTTP/1.1\r\nHost: x\r\n\r\n\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0";
        assert_eq!(extract_sni(payload), None);
    }

    #[test]
    fn dtls_hello_recognizes_records() {
        let mut hello = vec![0u8; 13];
        hello[0] = 0x16;
        hello[1] = 0xFE;
        hello[2] = 0xFD;
        assert!(is_dtls_hello(&hello));
        hello[2] = 0xFC;
        assert!(!is_dtls_hello(&hello));
    }

    #[test]
    fn truncated_blocks_and_packets_do_not_panic() {
        let data = vec![0x06, 0, 0, 0, 0xFF, 0xFF, 0, 0, 0, 0, 0];
        let out = analyze_pcap_string("x.pcapng", &data);
        assert_eq!(out.packets, 0);
        let short = [0x45u8, 0, 0, 20];
        assert!(decode_l3(&short).is_none());
    }
}
