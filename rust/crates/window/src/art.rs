use std::sync::{Arc, OnceLock};

use egui::{Image, ImageSource, load::Bytes};
use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt::Write;

pub const TOP: (f32, f32, f32, f32) = (0.0, 0.0, 244.0, 192.0);
pub const SIDE: (f32, f32, f32, f32) = (12.0, 0.0, 244.0, 140.0);
pub const DONE: (f32, f32, f32, f32) = (0.0, 0.0, 260.0, 150.0);

fn letter(cx: f32, cy: f32, big: f32) -> String {
    let x = |v: f32| cx + v * big;
    let y = |v: f32| cy - v * big;
    let r = 0.094 * big;
    let mut out = String::new();
    let mut bx = |x0: f32, y0: f32, x1: f32, y1: f32, c: [f32; 4]| {
        let (l, rt, top, b) = (round2(x(x0)), round2(x(x1)), round2(y(y1)), round2(y(y0)));
        let [tl, tr, br, bl] = c;
        let _ = write!(out, "M{} {}H{}", l + tl, top, rt - tr);
        if tr != 0.0 {
            let _ = write!(out, "A{tr} {tr} 0 0 1 {rt} {}", top + tr);
        }
        let _ = write!(out, "V{}", b - br);
        if br != 0.0 {
            let _ = write!(out, "A{br} {br} 0 0 1 {} {b}", rt - br);
        }
        let _ = write!(out, "H{}", l + bl);
        if bl != 0.0 {
            let _ = write!(out, "A{bl} {bl} 0 0 1 {l} {}", b - bl);
        }
        let _ = write!(out, "V{}", top + tl);
        if tl != 0.0 {
            let _ = write!(out, "A{tl} {tl} 0 0 1 {} {top}", l + tl);
        }
        out.push('Z');
    };
    bx(-0.505, -0.035, 0.1, 0.153, [r, 0.0, 0.0, r]);
    bx(-0.092, -0.435, 0.1, 0.153, [0.0, 0.0, r, r]);
    bx(0.1, 0.153, 0.5, 0.341, [r * 0.9, r, r, 0.0]);
    let fillet = |px: f32, py: f32, ax: f32, ay: f32| {
        let f = 0.05;
        format!(
            "M{:.2} {:.2}L{:.2} {:.2}Q{:.2} {:.2} {:.2} {:.2}Z",
            x(px),
            y(py),
            x(px + ax * f),
            y(py),
            x(px),
            y(py),
            x(px),
            y(py + ay * f)
        )
    };
    out.push_str(&fillet(0.1, 0.153, -1.0, 1.0));
    out.push_str(&fillet(0.1, 0.153, 1.0, -1.0));
    out.push_str(&fillet(-0.092, -0.035, -1.0, -1.0));
    out
}

fn round2(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

const DEFS: &str = r##"<defs>
  <radialGradient id="metal" cx=".38" cy=".3" r=".85"><stop offset="0" stop-color="#eef0f2"/><stop offset=".55" stop-color="#b9bcc1"/><stop offset="1" stop-color="#7d8186"/></radialGradient>
  <linearGradient id="skirt" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#d6d9dc"/><stop offset="1" stop-color="#83878c"/></linearGradient>
  <radialGradient id="face" cx=".42" cy=".3" r=".8"><stop offset="0" stop-color="#f4f5f6"/><stop offset=".6" stop-color="#c9ccd0"/><stop offset="1" stop-color="#9a9ea3"/></radialGradient>
  <linearGradient id="desk" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".015"/><stop offset="1" stop-color="#fff" stop-opacity=".07"/></linearGradient>
  <filter id="soft" x="-20%" y="-40%" width="140%" height="180%"><feGaussianBlur stdDeviation="3.5"/></filter>
  <marker id="tip" viewBox="0 0 10 10" refX="5" refY="5" markerWidth="5" markerHeight="5" orient="auto-start-reverse"><path d="M1 1.5 8 5 1 8.5" fill="none" stroke="#4dff8f" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></marker>
</defs>"##;

const LINE: &str = r##"fill="none" stroke="#6b7178" stroke-width="2" stroke-linecap="round" stroke-linejoin="round""##;
const TABLE: &str =
    r##"stroke="#fff" stroke-opacity=".22" stroke-width="2" stroke-linecap="round""##;
const ARROW: &str = r##"fill="none" stroke="#4dff8f" stroke-width="2.2" stroke-linecap="round""##;

fn wrap(view: (f32, f32, f32, f32), inside: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{} {} {} {}">{DEFS}{inside}</svg>"#,
        view.0, view.1, view.2, view.3
    )
}

pub const TOP_CAP: (f32, f32, f32, f32, f32) = (122.0, 106.0, 56.0, 31.0, 10.0);

fn layers() -> Vec<(&'static str, String)> {
    let (cx, cy, rx, ry, h) = TOP_CAP;
    let mut teeth = String::new();
    let n = 22;
    for i in 0..=n {
        let a = std::f32::consts::PI * i as f32 / n as f32;
        let _ = write!(
            teeth,
            "L{:.1} {:.1}",
            cx + a.cos() * rx,
            cy + h + a.sin() * ry - if i % 2 == 1 { 2.6 } else { 0.0 }
        );
    }
    let top_base = format!(
        r##"<path d="M58 66H186L238 176H6Z" fill="url(#desk)"/>
    <path {TABLE} d="M58 66H186M58 66 6 176M186 66l52 110" fill="none"/>
    <g {LINE}><rect x="70" y="6" width="104" height="50" rx="5" fill="#fff" fill-opacity=".03"/><path d="M122 56v8M108 65h28"/></g>"##
    );
    let shade = format!(
        r##"<ellipse cx="{cx}" cy="{}" rx="{}" ry="{}" fill="#000" opacity=".6" filter="url(#soft)"/>"##,
        cy + h + 4.0,
        rx * 1.02,
        ry * 0.95
    );
    let cap = format!(
        r##"<path d="M{} {cy}{teeth}L{} {cy}A{rx} {ry} 0 0 0 {} {cy}Z" fill="url(#skirt)"/>
      <ellipse cx="{cx}" cy="{cy}" rx="{rx}" ry="{ry}" fill="url(#face)" stroke="#fff" stroke-opacity=".6" stroke-width=".8"/>
      <path d="{}" fill="#141517" transform="translate(0 {cy}) scale(1 {}) translate(0 {})"/>"##,
        cx + rx,
        cx - rx,
        cx + rx,
        letter(cx, cy, rx * 1.02),
        ry / rx,
        -cy
    );
    let arrow = format!(
        r##"<path {ARROW} d="M{cx} {}V170" marker-end="url(#tip)"/>"##,
        cy + ry + h + 5.0
    );

    let mut side_teeth = String::new();
    let mut x = 163;
    while x > 97 {
        let _ = write!(side_teeth, "L{} 115L{} 120", x as f32 - 2.5, x - 5);
        x -= 5;
    }
    let side_base = format!(
        r##"<path {TABLE} d="M8 120H252" fill="none"/>
    <g {LINE}><rect x="30" y="22" width="9" height="62" rx="2.5"/><path d="M34.5 84v36M22 120h25"/></g>
    <g {LINE}><circle cx="230" cy="50" r="10"/><path d="M216 120V86c0-9 6-15 14-15s14 6 14 15v34"/><path d="M220 84c-10 10-24 18-46 20"/></g>"##
    );
    let side_lift = format!(
        r##"<path d="M95 106H165L163 120{side_teeth}L97 120Z" fill="url(#skirt)"/>
      <path d="M95.5 106.5c0-4 2.5-6.5 7-6.5h55c4.5 0 7 2.5 7 6.5z" fill="#e3e5e8"/>"##
    );
    let side_arrow =
        format!(r##"<path {ARROW} d="M180 92c6-10 6-20 0-30" marker-end="url(#tip)"/>"##);
    let done = r##"<circle cx="130" cy="75" r="42" fill="#4dff8f" fill-opacity=".12" stroke="#4dff8f" stroke-width="2.5"/>
    <path d="M110 76l14 14 27-28" fill="none" stroke="#4dff8f" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/>"##;
    vec![
        ("top_base", wrap(TOP, &top_base)),
        ("top_shade", wrap(TOP, &shade)),
        ("top_cap", wrap(TOP, &cap)),
        ("top_arrow", wrap(TOP, &arrow)),
        ("side_base", wrap(SIDE, &side_base)),
        ("side_lift", wrap(SIDE, &side_lift)),
        ("side_arrow", wrap(SIDE, &side_arrow)),
        ("done", wrap(DONE, done)),
    ]
}

type Cache = HashMap<&'static str, (&'static str, Arc<[u8]>)>;

fn cache() -> &'static Cache {
    static CACHE: OnceLock<Cache> = OnceLock::new();
    CACHE.get_or_init(|| {
        layers()
            .into_iter()
            .map(|(name, text)| {
                let uri: &'static str =
                    Box::leak(format!("bytes://align/{name}.svg").into_boxed_str());
                (name, (uri, Arc::from(text.into_bytes())))
            })
            .collect()
    })
}

pub fn layer(name: &str) -> Image<'static> {
    let (uri, bytes) = cache()
        .get(name)
        .cloned()
        .unwrap_or(("bytes://align/none.svg", Arc::from(Vec::new())));
    Image::new(ImageSource::Bytes {
        uri: Cow::Borrowed(uri),
        bytes: Bytes::Shared(bytes),
    })
}
