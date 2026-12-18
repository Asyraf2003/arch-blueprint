use std::path::{Path, PathBuf};

use blueprint_domain::helpme::{RawAction, RawKeybind};
use blueprint_domain::{DomainError, DomainResult};
use blueprint_ports::{FileSystem, LabwcConfigPort, LabwcSnapshot};

pub struct LabwcXmlAdapter<F: FileSystem> {
    fs: F,
    rc_xml_override: Option<PathBuf>,
}

impl<F: FileSystem> LabwcXmlAdapter<F> {
    pub fn new(fs: F) -> Self {
        Self {
            fs,
            rc_xml_override: None,
        }
    }

    pub fn with_rc_xml(fs: F, rc_xml: PathBuf) -> Self {
        Self {
            fs,
            rc_xml_override: Some(rc_xml),
        }
    }

    fn rc_xml_path(&self) -> DomainResult<(PathBuf, String)> {
        let home = self
            .fs
            .home_dir()
            .ok_or_else(|| DomainError::NotFound("HOME environment variable is unset".into()))?;
        let home_str = home.to_string_lossy().into_owned();
        let rc = match &self.rc_xml_override {
            Some(path) => path.clone(),
            None => home.join(".config/labwc/rc.xml"),
        };
        Ok((rc, home_str))
    }
}

impl<F: FileSystem> LabwcConfigPort for LabwcXmlAdapter<F> {
    fn load_snapshot(&self) -> DomainResult<LabwcSnapshot> {
        let (rc_path, home_dir) = self.rc_xml_path()?;
        let xml = self.fs.read_to_string(&rc_path)?;
        let keybinds = parse_labwc_keybinds(&xml);

        let autostart_path = rc_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("autostart");
        let copilot_watch_enabled = if self.fs.exists(&autostart_path) {
            self.fs
                .read_to_string(&autostart_path)
                .map(|text| text.contains("copilot-mode-watch"))
                .unwrap_or(false)
        } else {
            false
        };

        Ok(LabwcSnapshot {
            home_dir,
            keybinds,
            copilot_watch_enabled,
        })
    }
}

pub fn parse_labwc_keybinds(xml: &str) -> Vec<RawKeybind> {
    let cleaned = strip_xml_comments(xml);
    let Some(keyboard_body) = extract_first_element_body(&cleaned, "keyboard") else {
        return Vec::new();
    };

    let mut out = Vec::new();
    let mut cursor = 0usize;
    while let Some((open_attrs, inner, next_pos)) =
        find_next_element(keyboard_body, "keybind", cursor)
    {
        cursor = next_pos;
        let key = extract_attr(open_attrs, "key").unwrap_or_default();
        if key.is_empty() {
            continue;
        }
        let actions = parse_actions(inner);
        out.push(RawKeybind { key, actions });
    }
    out
}

fn parse_actions(keybind_inner: &str) -> Vec<RawAction> {
    let mut actions = Vec::new();
    let mut cursor = 0usize;
    while let Some((attrs, inner, next_pos)) = find_next_element(keybind_inner, "action", cursor) {
        cursor = next_pos;
        let name = extract_attr(attrs, "name").unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        if let Some(cmd) = extract_first_element_body(inner, "command")
            .map(unescape_xml)
            .or_else(|| extract_attr(attrs, "command"))
        {
            let trimmed = cmd.trim().to_string();
            if !trimmed.is_empty() {
                actions.push(RawAction::Execute { command: trimmed });
                continue;
            }
        }
        match name.as_str() {
            "GoToDesktop" => {
                let to = extract_first_element_body(inner, "to")
                    .map(|s| unescape_xml(s.trim()))
                    .or_else(|| extract_attr(attrs, "to"))
                    .unwrap_or_default();
                actions.push(RawAction::GoToDesktop { to });
            }
            "SendToDesktop" => {
                let to = extract_first_element_body(inner, "to")
                    .map(|s| unescape_xml(s.trim()))
                    .or_else(|| extract_attr(attrs, "to"))
                    .unwrap_or_default();
                actions.push(RawAction::SendToDesktop { to });
            }
            "SnapToEdge" => {
                let dir = extract_attr(attrs, "direction")
                    .or_else(|| {
                        extract_first_element_body(inner, "direction")
                            .map(|s| unescape_xml(s.trim()))
                    })
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                let label = match dir.as_str() {
                    "left" => "SnapToEdgeLeft",
                    "right" => "SnapToEdgeRight",
                    "up" | "top" => "SnapToEdgeUp",
                    "down" | "bottom" => "SnapToEdgeDown",
                    _ => "SnapToEdge",
                };
                actions.push(RawAction::Named(label.to_string()));
            }
            "SnapToRegion" => {
                let region = extract_attr(attrs, "region")
                    .or_else(|| {
                        extract_first_element_body(inner, "region").map(|s| unescape_xml(s.trim()))
                    })
                    .unwrap_or_default();
                let mapped = match region.as_str() {
                    "left-half" | "left" => Some(("0", "0", "50%", "100%")),
                    "right-half" | "right" => Some(("-0", "0", "50%", "100%")),
                    "top-half" | "top" => Some(("0", "0", "100%", "50%")),
                    "bottom-half" | "bottom" => Some(("0", "-0", "100%", "50%")),
                    "top-left" => Some(("0", "0", "50%", "50%")),
                    "top-right" => Some(("-0", "0", "50%", "50%")),
                    "bottom-left" => Some(("0", "-0", "50%", "50%")),
                    "bottom-right" => Some(("-0", "-0", "50%", "50%")),
                    _ => None,
                };
                if let Some((x, y, width, height)) = mapped {
                    actions.push(RawAction::MoveResizeTo {
                        x: x.to_string(),
                        y: y.to_string(),
                        width: width.to_string(),
                        height: height.to_string(),
                    });
                } else {
                    actions.push(RawAction::Named(name));
                }
            }
            "MoveResizeTo" => {
                let x = extract_first_element_body(inner, "x")
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default();
                let y = extract_first_element_body(inner, "y")
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default();
                let width = extract_first_element_body(inner, "width")
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default();
                let height = extract_first_element_body(inner, "height")
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default();
                actions.push(RawAction::MoveResizeTo {
                    x,
                    y,
                    width,
                    height,
                });
            }
            "If" => {
                let mut nested = Vec::new();
                if let Some(then_body) = extract_first_element_body(inner, "then") {
                    nested.extend(parse_actions(then_body));
                }
                if let Some(else_body) = extract_first_element_body(inner, "else") {
                    nested.extend(parse_actions(else_body));
                }
                if nested.is_empty() {
                    actions.push(RawAction::Named(name));
                } else {
                    actions.extend(nested);
                }
            }
            _ => actions.push(RawAction::Named(name)),
        }
    }
    actions
}

fn strip_xml_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("<!--") {
        out.push_str(&rest[..start]);
        if let Some(end) = rest[start + 4..].find("-->") {
            rest = &rest[start + 4 + end + 3..];
        } else {
            return out;
        }
    }
    out.push_str(rest);
    out
}

fn extract_first_element_body<'a>(input: &'a str, tag: &str) -> Option<&'a str> {
    find_next_element(input, tag, 0).map(|(_, inner, _)| inner)
}

fn find_next_element<'a>(
    input: &'a str,
    tag: &str,
    from: usize,
) -> Option<(&'a str, &'a str, usize)> {
    let open_prefix = format!("<{tag}");
    let close_tag = format!("</{tag}>");
    let mut search = from;

    while let Some(rel_start) = input[search..].find(&open_prefix) {
        let start = search + rel_start;
        let after_name = start + open_prefix.len();
        let next_char = input[after_name..].chars().next()?;
        if !matches!(next_char, ' ' | '\t' | '\n' | '\r' | '>' | '/') {
            search = after_name;
            continue;
        }
        let open_end_rel = input[after_name..].find('>')?;
        let open_end = after_name + open_end_rel;
        let attrs = &input[after_name..open_end];
        if attrs.trim_end().ends_with('/') {
            return Some((attrs.trim_end_matches('/'), "", open_end + 1));
        }

        // Handle nested tags of the same name cleanly.
        let body_start = open_end + 1;
        let mut depth = 1usize;
        let mut scan = body_start;
        while depth > 0 {
            let next_open = input[scan..].find(&open_prefix).map(|p| scan + p);
            let next_close = input[scan..].find(&close_tag).map(|p| scan + p)?;
            if let Some(o_pos) = next_open {
                if o_pos < next_close {
                    let o_after = o_pos + open_prefix.len();
                    if let Some(ch) = input[o_after..].chars().next() {
                        if matches!(ch, ' ' | '\t' | '\n' | '\r' | '>' | '/') {
                            if let Some(gt) = input[o_after..].find('>') {
                                let o_attrs = &input[o_after..o_after + gt];
                                if !o_attrs.trim_end().ends_with('/') {
                                    depth += 1;
                                }
                                scan = o_after + gt + 1;
                                continue;
                            }
                        }
                    }
                    scan = o_after;
                    continue;
                }
            }
            depth -= 1;
            if depth == 0 {
                return Some((attrs, &input[body_start..next_close], next_close + close_tag.len()));
            }
            scan = next_close + close_tag.len();
        }
    }
    None
}

fn extract_attr(attrs: &str, name: &str) -> Option<String> {
    let double_pat = format!("{name}=\"");
    if let Some(pos) = attrs.find(&double_pat) {
        let rest = &attrs[pos + double_pat.len()..];
        let end = rest.find('"')?;
        return Some(unescape_xml(&rest[..end]));
    }
    let single_pat = format!("{name}='");
    if let Some(pos) = attrs.find(&single_pat) {
        let rest = &attrs[pos + single_pat.len()..];
        let end = rest.find('\'')?;
        return Some(unescape_xml(&rest[..end]));
    }
    None
}

fn unescape_xml(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}
