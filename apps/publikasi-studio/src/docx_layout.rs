//! Layout Pubstat di dalam DOCX; konten Word tetap memakai objek Word yang bisa diedit.

use std::collections::BTreeMap;
use craft_opc::{Compression, Limits, Package, RelsOut, ZipOut};
use sha2::{Digest, Sha256};

const PART: &str = "customXml/pubstat-layout.xml";
const PROPS: &str = "customXml/pubstat-layout-props.xml";
const PART_RELS: &str = "customXml/_rels/pubstat-layout.xml.rels";
const DOC_RELS: &str = "word/_rels/document.xml.rels";
const NS: &str = "urn:pubstat:layout:1";
const MAX_LAYOUT: u64 = 256 << 20;
const LIMITS: Limits = Limits::new(20_000, 512 << 20, 1 << 30);

pub enum Restored {
    Absent,
    Current(Vec<u8>),
    WordChanged,
}

fn is_layout(bytes: &[u8]) -> bool {
    bytes[..bytes.len().min(2048)].windows(NS.len()).any(|s| s == NS.as_bytes())
}

/// Tembolok metadata lama tidak boleh ikut ditanam lagi di dalam snapshot berikutnya.
pub fn strip_template(word: &mut craft_wordmodel::Document) {
    word.passthrough.retain(|_, bytes| !is_layout(bytes));
}

fn digest<'a>(parts: impl IntoIterator<Item = (&'a str, &'a [u8])>) -> String {
    let mut hash = Sha256::new();
    for (name, bytes) in parts {
        if matches!(name, PART | PROPS | PART_RELS | "docProps/core.xml" | "docProps/app.xml") {
            continue;
        }
        hash.update((name.len() as u64).to_le_bytes());
        hash.update(name.as_bytes());
        hash.update((bytes.len() as u64).to_le_bytes());
        hash.update(bytes);
    }
    format!("{:x}", hash.finalize())
}

pub fn embed(word: &[u8], doc: &tataletak_doc::Document) -> Result<Vec<u8>, String> {
    let pkg = Package::open(word, &LIMITS).map_err(|e| e.to_string())?;
    let mut parts: BTreeMap<String, Vec<u8>> = pkg.names().filter_map(|n| pkg.get(n).map(|b| (n.to_string(), b.to_vec()))).collect();
    let mut rels = RelsOut::default();
    for r in pkg.rels("word/document.xml").list {
        if r.target == PART { continue; }
        rels.items.push(craft_opc::RelOut { id: r.id, ty: r.ty, target: r.target_raw, external: r.external });
    }
    // rId tidak diurut ulang: referensi gambar/gaya Word harus tetap sama.
    let mut id = String::from("rIdPubstatLayout");
    while rels.items.iter().any(|r| r.id == id) { id.push('_'); }
    rels.items.push(craft_opc::RelOut {
        id, ty: format!("{}customXml", craft_opc::RT_BASE), target: "../customXml/pubstat-layout.xml".into(), external: false,
    });
    parts.insert(DOC_RELS.into(), rels.to_xml());
    let mut types = craft_xml::parse(pkg.get("[Content_Types].xml").ok_or("DOCX tidak memiliki jenis konten")?).map_err(|e| e.to_string())?;
    types.children.retain(|n| !matches!(n, craft_xml::Node::El(e) if e.attr("PartName") == Some("/customXml/pubstat-layout-props.xml")));
    types.children.push(craft_xml::El {
        name: "Override".into(),
        attrs: vec![("PartName".into(), format!("/{PROPS}")), ("ContentType".into(), "application/vnd.openxmlformats-officedocument.customXmlProperties+xml".into())],
        children: Vec::new(),
    }.into());
    parts.insert("[Content_Types].xml".into(), types.to_xml().into_bytes());
    let fingerprint = digest(parts.iter().map(|(n, b)| (n.as_str(), b.as_slice())));
    let native = tataletak_engine::cmd::to_bytes(doc).map_err(|e| e.to_string())?;
    let encoded = tataletak_engine::cmd::base64_encode(&native);
    if encoded.len() as u64 > MAX_LAYOUT {
        return Err("Layout Pubstat di DOCX melebihi batas 256 MiB.".into());
    }
    let native_hash = format!("{:x}", Sha256::digest(&native));
    let mut xml = craft_xml::Writer::document();
    xml.open("pubstatLayout", &[("xmlns", NS), ("version", "1"), ("wordHash", &fingerprint), ("layoutHash", &native_hash)]);
    xml.text(&encoded);
    xml.close();
    parts.insert(PART.into(), xml.finish().into_bytes());
    parts.insert(PROPS.into(), br#"<?xml version="1.0" encoding="UTF-8"?><ds:datastoreItem ds:itemID="{E0561726-421C-4DC1-A9AD-6356136F2201}" xmlns:ds="http://schemas.openxmlformats.org/officeDocument/2006/customXml"><ds:schemaRefs><ds:schemaRef ds:uri="urn:pubstat:layout:1"/></ds:schemaRefs></ds:datastoreItem>"#.to_vec());
    let mut custom = RelsOut::default();
    custom.add("customXmlProps", "pubstat-layout-props.xml", false);
    parts.insert(PART_RELS.into(), custom.to_xml());
    let mut zip = ZipOut::new();
    for (name, bytes) in parts {
        zip.add(&name, &bytes, Compression::Deflate).map_err(|e| e.to_string())?;
    }
    zip.finish().map_err(|e| e.to_string())
}

pub fn restore(bytes: &[u8]) -> Result<Restored, String> {
    // Berkas Word biasa cukup diperiksa direktori ZIP-nya; tidak dibongkar dua kali.
    let mut lazy = craft_opc::LazyPackage::open(bytes, &LIMITS).map_err(|e| e.to_string())?;
    let Some(xml) = lazy.read_limited(PART, MAX_LAYOUT + 1024).map_err(|e| e.to_string())? else { return Ok(Restored::Absent) };
    let options = craft_xml::Options {
        strict: true,
        limits: craft_xml::Limits { max_input: (MAX_LAYOUT + 1024) as usize, max_depth: 8, max_nodes: 16, max_elements: 8, max_attrs: 16, max_attrs_total: 32 },
        ..Default::default()
    };
    let root = options.parse(&xml).map_err(|e| e.to_string())?;
    if root.name != "pubstatLayout" || root.attr("xmlns") != Some(NS) || root.attr("version") != Some("1") {
        return Err("Versi metadata layout Pubstat tidak didukung.".into());
    }
    let pkg = Package::open(bytes, &LIMITS).map_err(|e| e.to_string())?;
    let fingerprint = digest(pkg.names().filter_map(|n| pkg.get(n).map(|b| (n, b))));
    if root.attr("wordHash") != Some(fingerprint.as_str()) {
        return Ok(Restored::WordChanged);
    }
    let encoded = root.text();
    if encoded.len() as u64 > MAX_LAYOUT || !encoded.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/' | b'=' | b'\r' | b'\n')) {
        return Err("Metadata layout Pubstat tidak valid.".into());
    }
    let native = tataletak_engine::cmd::base64_decode(&encoded);
    let expected = format!("{:x}", Sha256::digest(&native));
    if root.attr("layoutHash") != Some(expected.as_str()) {
        return Err("Metadata layout Pubstat rusak.".into());
    }
    Ok(Restored::Current(native))
}
