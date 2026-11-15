use crate::{privacy::{label, public_text}, quotes::Quotes, source::{self, Cursor}};
use chrono::{DateTime, SecondsFormat, Utc};
use hmac::{Hmac, Mac};
use serde::Serialize;
use serde_json::Value;
use sha2::Sha256;
use std::{collections::{BTreeMap, HashMap, HashSet, VecDeque}, path::{Path, PathBuf}};

pub fn timestamp(ms: i64) -> String { DateTime::<Utc>::from_timestamp_millis(ms).unwrap_or(DateTime::<Utc>::UNIX_EPOCH).to_rfc3339_opts(SecondsFormat::Millis, true) }
pub fn milliseconds(value: &Value) -> Option<i64> { value.as_i64().or_else(|| value.as_str().and_then(|s| DateTime::parse_from_rfc3339(s).ok()).map(|t| t.timestamp_millis())) }
fn text<'a>(v: &'a Value, key: &str) -> &'a str { v[key].as_str().unwrap_or("") }
fn safe_date(v: &Value) -> Option<String> { milliseconds(v).map(timestamp) }
/// Text parts only: tool calls, tool results, images and reasoning are never joined.
fn joined_text(content: &Value) -> String {
    if let Some(s) = content.as_str() { return s.to_owned(); }
    let mut joined = String::new();
    for part in content.as_array().into_iter().flatten() {
        if !matches!(text(part,"type"), "text" | "input_text" | "output_text") { continue; }
        if let Some(t) = part["text"].as_str() { if !joined.is_empty() { joined.push('\n'); } joined.push_str(t); }
    }
    joined
}

#[derive(Clone, Serialize)]
pub struct Agent {
    pub id: String, pub parent_id: Option<String>, pub name: String, pub runtime: String,
    pub provider: String, pub model: String, pub role: String, pub task: String, pub status: String,
    pub activity: String, pub activity_state: String, pub started_at: Option<String>, pub updated_at: Option<String>, pub observed_at: String,
}
/// Claude Code and Codex transcript directories are listed this often, and a
/// transcript counts as a live session while written within the active window.
const TRANSCRIPT_RESCAN_MS: i64 = 10_000;
const TRANSCRIPT_ACTIVE_MS: i64 = 15 * 60_000;
/// The receiver, the client validator and this collector share one window size.
const INTERACTION_WINDOW: usize = 100;
#[derive(Clone, Serialize)]
pub struct Interaction { pub id: String, pub agent_id: String, pub role: String, pub text: String, pub at: String, pub runtime: String, pub provider: String, pub model: String }
#[derive(Serialize)]
pub struct Coverage { label: &'static str, roots: usize, agents: usize, complete: bool, notice: String }
#[derive(Serialize)]
pub struct Feed { schema_version: u8, generated_at: String, sequence: String, poll_ms: u32, stale_after_ms: u32, coverage: Coverage, agents: Vec<Agent>, interactions: Vec<Interaction> }
/// Why an agent stopped making progress, read from its own runtime's error
/// record (never from human text). `until` is when the provider said it lifts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stop { Usage, Capacity }
/// Where the limit came from. A token window lifts on a later under-100 count.
/// A turn's usage or capacity limit lifts on a finished turn, or when `until` passes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LimitSource { TokenWindow, Turn }
/// The record only. The idle sentence is derived on each poll and never stored.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limit { pub stop: Stop, pub until: Option<i64>, pub source: LimitSource }
/// The two public sentence openings. The page's universe view keys its rings on these exact
/// prefixes; a test reads om/hive-page/hive-js.om so a wording change fails loudly.
pub const USAGE_PREFIX: &str = "Idle: provider usage limit";
pub const CAPACITY_PREFIX: &str = "Idle: provider at capacity";
/// Classify a runtime error message. Only fixed phrases and a number are read;
/// the message itself is never published.
pub fn classify(message: &str, at: i64) -> Option<Limit> {
    let m = message.to_ascii_lowercase();
    let stop = if m.contains("usage limit") || m.contains("hit your limit") || m.contains("limit reached") || m.contains("rate_limit_reached") { Stop::Usage }
        else if m.contains("at capacity") || m.contains("overloaded") { Stop::Capacity } else { return None; };
    // "try again in ~90 min", "try again in 4 hours and 31 minutes": every number must name its unit.
    let wait = m.find("try again in").and_then(|i| {
        let mut total = 0i64; let mut seen = false;
        for part in m[i + 12..].split(" and ") {
            let part = part.trim_start_matches(['~', ' ']);
            let digits: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
            let Ok(n) = digits.parse::<i64>() else { break; };
            let unit = part[digits.len()..].trim_start();
            let scale = if unit.starts_with("min") { 60_000 } else if unit.starts_with("hour") { 3_600_000 } else if unit.starts_with("sec") { 1000 } else if unit.starts_with("day") { 86_400_000 } else { return None; };
            total = total.checked_add(n.checked_mul(scale)?)?; seen = true;
        }
        if seen { at.checked_add(total) } else { None }
    });
    let epoch = m.find("limit reached|").and_then(|i| m[i + 14..].chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse::<i64>().ok()).and_then(|s| s.checked_mul(1000));
    Some(Limit { stop, until: wait.or(epoch), source: LimitSource::Turn })
}
/// Codex reports its windows with every token count: a window at 100 percent,
/// or a named reached type, is a usage limit until the latest such reset.
pub fn codex_limit(r: &Value) -> Option<Limit> {
    let full: Vec<&Value> = ["primary","secondary"].iter().map(|w| &r[*w]).filter(|w| w["used_percent"].as_f64().is_some_and(|u| u >= 100.0)).collect();
    let reached = r["rate_limit_reached_type"].as_str().is_some_and(|t| !t.is_empty());
    if full.is_empty() && !reached { return None; }
    let until = full.iter().filter_map(|w| w["resets_at"].as_i64()).max().and_then(|s| s.checked_mul(1000));
    Some(Limit { stop: Stop::Usage, until, source: LimitSource::TokenWindow })
}
/// The public sentence for a stop. Times are UTC minutes, from the provider's own number.
pub fn stop_sentence(limit: &Limit) -> String {
    let when = limit.until.and_then(DateTime::<Utc>::from_timestamp_millis).map(|t| t.format("%Y-%m-%d %H:%M UTC").to_string());
    match (limit.stop, when) {
        (Stop::Usage, Some(t)) => format!("{USAGE_PREFIX} reached; the provider says it resets about {t}"),
        (Stop::Usage, None) => format!("{USAGE_PREFIX} reached; reset time not reported"),
        (Stop::Capacity, _) => format!("{CAPACITY_PREFIX}; the agent's last request was refused"),
    }
}
struct Node { public: Agent, root: String, seen: i64, terminal: Option<i64>, tools: BTreeMap<String,(String,String)>, placeholder: bool, unavailable: Option<(String,String)>, limit: Option<Limit> }
pub struct Collector {
    salt: Vec<u8>, since: i64, sequence: u64, nodes: BTreeMap<String,Node>, cursors: HashMap<PathBuf,Cursor>,
    interactions: VecDeque<Interaction>, seen_events: HashSet<String>, known_hosts: HashMap<u32,String>, task_summaries: HashMap<String,String>,
    /// Recent human messages per session root, private, used only for quote elision.
    quotes: HashMap<String,Quotes>,
    /// Claude Code and Codex transcript directories, observed while recently written.
    transcripts: Vec<(source::Transcript, PathBuf)>, active_transcripts: Vec<(source::Transcript, PathBuf, i64)>, transcript_scan: Option<i64>,
}
impl Collector {
    pub fn new(salt: Vec<u8>, since: i64) -> Self { Self { salt, since, sequence: 0, nodes: BTreeMap::new(), cursors: HashMap::new(), interactions: VecDeque::new(), seen_events: HashSet::new(), known_hosts: HashMap::new(), task_summaries: HashMap::new(), quotes: HashMap::new(), transcripts: Vec::new(), active_transcripts: Vec::new(), transcript_scan: None } }
    /// Also observe Claude Code or Codex transcripts under `dir`.
    pub fn with_transcripts(mut self, kind: source::Transcript, dir: PathBuf) -> Self { self.transcripts.push((kind,dir)); self }
    fn id(&self, private: &str) -> String {
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.salt).expect("HMAC accepts any key length"); mac.update(private.as_bytes());
        let digest = mac.finalize().into_bytes(); let mut out = String::from("h");
        for byte in &digest[..16] { use std::fmt::Write; let _ = write!(out, "{byte:02x}"); } out
    }
    fn ensure(&mut self, key: &str, root: &str, parent: Option<&str>, name: &str, now: i64) {
        if self.nodes.contains_key(key) { return; }
        let id = self.id(key); let parent_id = parent.map(|p| self.id(p));
        let summary = self.task_summaries.get(key);
        self.nodes.insert(key.to_owned(), Node { public: Agent { id, parent_id, name: label(name, "Agent"), runtime: "OMP".into(), provider: "unknown".into(), model: "unknown".into(), role: if parent.is_some() { "worker" } else { "root" }.into(), task: summary.cloned().unwrap_or_else(|| label(name, "Task label withheld")), status: "unknown".into(), activity: "No action observed".into(), activity_state: "unknown".into(), started_at: None, updated_at: None, observed_at: timestamp(now) }, root: root.to_owned(), seen: now, terminal: None, tools: BTreeMap::new(), placeholder: true, unavailable: None, limit: None });
    }
    fn model(node: &mut Node, raw: &str, provider: Option<&str>) {
        let (p,m) = if let Some(p) = provider { (p,raw) } else { raw.split_once('/').unwrap_or(("unknown",raw)) };
        node.public.provider = label(p, "withheld"); node.public.model = label(m, "withheld");
    }
    fn child_key(root: &str, parent: &str, name: &str) -> String {
        if name.contains('.') || parent == root { format!("{root}/{name}") } else { format!("{parent}.{name}") }
    }
    fn assignment_summaries(&mut self, args: &Value, root: &str, parent: &str) {
        let Some(tasks) = args["tasks"].as_array() else { return; };
        for task in tasks {
            let name = text(task,"name");
            if name.trim().is_empty() { continue; }
            // This is the sole public assignment-summary field. Never use task,
            // context or any other tool argument as a display fallback.
            // Agent-written, but it can quote the human verbatim: a summary
            // that repeats a recent human message is withheld whole.
            let Some(summary) = public_text(text(task,"solutionSpace"),180).filter(|s| !self.quotes_human(root,s)) else { continue; };
            let key = Self::child_key(root,parent,name);
            if let Some(node) = self.nodes.get_mut(&key) {
                node.public.task = summary.clone();
            }
            // Do not create a live worker merely because a spawn was requested.
            self.task_summaries.insert(key,summary);
        }
    }
    /// True when `text` repeats a recent human message from session `root`.
    fn quotes_human(&self, root: &str, text: &str) -> bool {
        self.quotes.get(root).is_some_and(|q| q.elide(text).as_deref() != Some(text))
    }
    /// A finished turn lifts whatever limit is recorded. The sentence was never stored.
    fn finish_turn(node: &mut Node) { node.limit = None; }
    /// Activity and status for this poll. A tool still in the map counts only while its
    /// transcript is readable; a missing file is not a running tool. Host busy hides
    /// the sentence on that host session only. Anything else with a live limit is the
    /// sentence and idle.
    fn shown(node: &Node, now: i64, transcript: bool, host_busy: bool) -> (String, String) {
        let running = transcript && (node.public.activity_state == "running" || !node.tools.is_empty());
        if !running && !host_busy {
            if let Some(limit) = node.limit.filter(|l| l.until.is_none_or(|u| now < u)) {
                return (stop_sentence(&limit), "idle".into());
            }
        }
        let activity = if node.public.activity.starts_with(USAGE_PREFIX) || node.public.activity.starts_with(CAPACITY_PREFIX) { "No action observed" } else { node.public.activity.as_str() };
        (activity.to_owned(), node.public.status.clone())
    }
    fn terminal(&mut self, key: &str, status: &str, now: i64) {
        if let Some(node) = self.nodes.get_mut(key) {
            node.public.status = status.into(); node.public.activity_state = "finished".into(); node.tools.clear(); node.terminal = Some(now);
        }
    }
    fn event(&mut self, key: &str, value: &Value, now: i64) {
        let Some(root) = self.nodes.get(key).map(|n| n.root.clone()) else { return; };
        let kind = text(value,"type"); let custom = text(value,"customType");
        let at = safe_date(&value["timestamp"]);
        let event_time = milliseconds(&value["timestamp"]).unwrap_or(now);
        if let Some(node) = self.nodes.get_mut(key) {
            node.placeholder = false;
            // Session titles ("title" events, host sessionName) are generated from
            // the human's first prompt, so they are never published.
            if kind == "session" { node.public.started_at = at.clone(); }
            if kind == "session_init" {
                node.public.role = label(text(value,"agent"), "worker");
                Self::model(node, text(value,"resolvedModel"), None);
                node.public.status = "working".into();
            }
            if kind == "model_usage" {
                let data = value.get("data").unwrap_or(value);
                if let Some(model) = data["model"].as_str() { Self::model(node, model, data["provider"].as_str()); }
            }
            if custom == "tool_execution_start" {
                let d = &value["data"]; let tool = label(text(d,"toolName"), "tool");
                let action = public_text(text(d,"intent"), 180).map(|i| format!("{tool}: {i}")).unwrap_or_else(|| tool.clone());
                let quoted = self.quotes.get(&root).is_some_and(|q| q.elide(&action).as_deref() != Some(action.as_str()));
                let action = if quoted { tool } else { action };
                let date = safe_date(&d["startedAt"]).or(at.clone());
                node.tools.insert(text(d,"toolCallId").to_owned(), (action.clone(), date.clone().unwrap_or_default()));
                node.public.activity = action; node.public.activity_state = "running".into(); node.public.status = "working".into(); node.public.updated_at = date; node.terminal = None;
            }
        }
        if custom == "tool_execution_start" && value["data"]["toolName"] == "task" {
            self.assignment_summaries(&value["data"]["args"],&root,key);
        }
        if custom == "session_exit" {
            let d = &value["data"];
            let pending = d["pendingToolCalls"].as_array().is_some_and(|a| !a.is_empty());
            let state = if text(d,"kind") == "normal" && !pending { "completed" } else if matches!(text(d,"kind"), "fatal" | "signal" | "process_exit") { "failed" } else { "unknown" };
            self.terminal(key, state, event_time);
        }
        let m = value.get("message").unwrap_or(value);
        let role = text(m,"role");
        // Side jobs (captions, widgets, titles) carry a purpose; their failure does not stop the agent.
        if role == "assistant" && kind == "message" && text(value,"purpose").is_empty() && text(m,"purpose").is_empty() {
            let stop = text(m,"stopReason");
            if let Some(node) = self.nodes.get_mut(key) {
                if stop == "error" { if let Some(l) = classify(text(m,"errorMessage"), event_time) { node.limit = Some(l); } }
                else if !stop.is_empty() { Self::finish_turn(node); }
            }
        }
        if role == "assistant" {
            if let Some(parts) = m["content"].as_array() {
                for part in parts {
                    if part["type"] == "toolCall" && part["name"] == "task" {
                        self.assignment_summaries(&part["arguments"],&root,key);
                    }
                }
            }
        }
        if role == "toolResult" {
            if let Some(node) = self.nodes.get_mut(key) {
                let finished = node.tools.remove(text(m,"toolCallId"));
                node.public.updated_at = safe_date(&m["timestamp"]).or(at.clone());
                if let Some((_,(action,date))) = node.tools.iter().max_by_key(|(_,(_,date))| date) {
                    node.public.activity = action.clone(); node.public.activity_state = "running".into();
                    if !date.is_empty() { node.public.updated_at = Some(date.clone()); }
                } else {
                    node.public.activity = finished.map(|(a,_)| a).unwrap_or_else(|| label(text(m,"toolName"), "tool"));
                    if m["isError"] == true { node.public.activity.push_str(" (reported error)"); }
                    node.public.activity_state = "finished".into();
                }
            }
            if text(m,"toolName") == "task" {
                if let Some(progress) = m["details"]["progress"].as_array() {
                    for child in progress {
                        let name = text(child,"id"); if name.is_empty() { continue; }
                        let ck = Self::child_key(&root,key,name); self.ensure(&ck,&root,Some(key),name,now);
                        let n = self.nodes.get_mut(&ck).unwrap(); n.public.role = label(text(child,"agent"), "worker");
                        match text(child,"status") { "pending" | "running" => { if n.placeholder { n.public.status = "waiting".into(); } }, "completed" => self.terminal(&ck,"completed",event_time), "failed" | "error" | "cancelled" => self.terminal(&ck,"failed",event_time), _ => {} }
                    }
                }
            }
        }
        if text(m,"customType") == "async-result" || custom == "async-result" {
            let empty = Value::Null;
            let details = m.get("details").or_else(|| value.get("data")).unwrap_or(&empty);
            if let Some(jobs) = details["jobs"].as_array() {
                for job in jobs {
                    if text(job,"type") != "task" { continue; }
                    let name = text(job,"agentId"); if name.is_empty() { continue; }
                    let ck = Self::child_key(&root,key,name); self.ensure(&ck,&root,Some(key),name,now);
                    match text(job,"status") { "completed" => self.terminal(&ck,"completed",event_time), "failed" | "error" | "cancelled" => self.terminal(&ck,"failed",event_time), _ => {} }
                }
            }
        }
        // Human text is never published. It is kept privately, per session, only
        // so that an agent reply quoting it can be elided. Every human-side role
        // counts: Drake, collaboration guests, developer and custom injections.
        if role != "assistant" && role != "toolResult" && (key == root || m["attribution"] == "user") {
            let human = joined_text(&m["content"]);
            if !human.is_empty() { self.quotes.entry(root.clone()).or_default().add(&human); }
        }
        // Only the final text of a completed turn is a reply; narration before
        // tool calls, tool output and reasoning stay unpublished.
        if role != "assistant" || text(m,"stopReason") != "stop" { return; }
        let Some(time) = milliseconds(&m["timestamp"]).or_else(|| milliseconds(&value["timestamp"])) else { return; };
        let joined = joined_text(&m["content"]);
        let seed = format!("interaction:{key}:{}:{time}:{joined}", text(value,"id"));
        self.publish(key, &root, &joined, time, &seed, "OMP", label(text(m,"provider"),"unknown"), label(text(m,"model"),"unknown"));
    }
    /// Publish one agent reply after quote elision and the privacy screen. The
    /// public role is always "assistant"; no other role is ever emitted.
    #[allow(clippy::too_many_arguments)]
    fn publish(&mut self, key: &str, root: &str, reply: &str, time: i64, seed: &str, runtime: &str, provider: String, model: String) {
        if time < self.since || reply.trim().is_empty() { return; }
        let elided = match self.quotes.get(root) { Some(q) => q.elide(reply), None => Some(reply.to_owned()) };
        let Some(public) = elided.and_then(|r| public_text(&r,4000)) else { return; };
        let eid = self.id(seed);
        if !self.seen_events.insert(eid.clone()) { return; }
        self.interactions.push_back(Interaction { id: eid, agent_id: self.id(key), role: "assistant".into(), text: public, at: timestamp(time), runtime: runtime.into(), provider, model });
        self.interactions.make_contiguous().sort_by(|a,b| a.at.cmp(&b.at).then(a.id.cmp(&b.id)));
        // Flood protection balanced across agents: one busy agent must not push
        // every other agent out of the window. Evict the oldest reply of the
        // agent holding the most replies.
        while self.interactions.len() > INTERACTION_WINDOW {
            let mut counts: HashMap<&str,usize> = HashMap::new();
            for i in &self.interactions { *counts.entry(i.agent_id.as_str()).or_default() += 1; }
            let most = counts.values().copied().max().unwrap_or(0);
            let victim = self.interactions.iter().position(|i| counts[i.agent_id.as_str()] == most).unwrap_or(0);
            if let Some(old) = self.interactions.remove(victim) { self.seen_events.remove(&old.id); }
        }
    }
    fn read_transcript(&mut self, kind: source::Transcript, key: &str, path: &Path, now: i64) -> bool {
        let cursor = self.cursors.entry(path.to_owned()).or_default();
        let Ok(values) = cursor.read(path) else { return false; };
        if let Some(n) = self.nodes.get_mut(key) { n.placeholder = false; }
        for value in values {
            match kind { source::Transcript::Claude => self.claude_event(key,&value), source::Transcript::Codex => self.codex_event(key,&value,now) }
        }
        true
    }
    /// Claude Code: human prompts are `user` entries with text content (tool
    /// results excluded); a reply is the text of an `assistant` entry whose
    /// message ended the turn (`stop_reason` `end_turn`). Sidechains are skipped.
    fn claude_event(&mut self, key: &str, value: &Value) {
        if value["isSidechain"] == true { return; }
        let m = &value["message"];
        match text(value,"type") {
            "user" => {
                let human = joined_text(&m["content"]);
                if !human.is_empty() { self.quotes.entry(key.to_owned()).or_default().add(&human); }
            }
            "assistant" => {
                if let Some(n) = self.nodes.get_mut(key) {
                    if value["isApiErrorMessage"] == true {
                        let at = milliseconds(&value["timestamp"]).unwrap_or(0);
                        let code = if text(value,"error") == "rate_limit" { "usage limit" } else { "" };
                        if let Some(l) = classify(&format!("{code} {}", joined_text(&m["content"])), at) { n.limit = Some(l); }
                        return;
                    }
                    Self::finish_turn(n);
                    if let Some(model) = m["model"].as_str() { Self::model(n,model,Some("anthropic")); }
                }
                if text(m,"stop_reason") != "end_turn" { return; }
                let Some(time) = milliseconds(&value["timestamp"]) else { return; };
                let seed = format!("interaction:{key}:{}", text(value,"uuid"));
                self.publish(key,key,&joined_text(&m["content"]),time,&seed,"Claude Code","anthropic".into(),label(text(m,"model"),"unknown"));
            }
            _ => {}
        }
    }
    /// Codex: human prompts are `user_message` events and user response items;
    /// a reply is `task_complete.last_agent_message`, the final text of a turn.
    fn codex_event(&mut self, key: &str, value: &Value, _now: i64) {
        let p = &value["payload"];
        match (text(value,"type"), text(p,"type")) {
            ("session_meta", _) => if let Some(n) = self.nodes.get_mut(key) { n.public.provider = label(text(p,"model_provider"),"unknown"); },
            ("turn_context", _) => if let Some(n) = self.nodes.get_mut(key) { n.public.model = label(text(p,"model"),"unknown"); },
            ("event_msg", "token_count") => if let Some(n) = self.nodes.get_mut(key) {
                // A full window must not replace a turn's capacity record.
                if !n.limit.is_some_and(|l| l.stop == Stop::Capacity && l.source == LimitSource::Turn) {
                    if let Some(limit) = codex_limit(&p["rate_limits"]) { n.limit = Some(limit); }
                    else if n.limit.is_some_and(|l| l.source == LimitSource::TokenWindow) { n.limit = None; }
                }
            },
            ("event_msg", "error") => if let Some(n) = self.nodes.get_mut(key) { if let Some(l) = classify(text(p,"message"), milliseconds(&value["timestamp"]).unwrap_or(0)) { n.limit = Some(l); } },
            ("event_msg", "user_message") => { let human = text(p,"message"); if !human.is_empty() { self.quotes.entry(key.to_owned()).or_default().add(human); } }
            ("response_item", "message") if text(p,"role") != "assistant" => { let human = joined_text(&p["content"]); if !human.is_empty() { self.quotes.entry(key.to_owned()).or_default().add(&human); } }
            ("event_msg", "task_complete") => {
                let Some(time) = milliseconds(&value["timestamp"]) else { return; };
                if let Some(n) = self.nodes.get_mut(key) { Self::finish_turn(n); }
                let (provider,model) = self.nodes.get(key).map(|n| (n.public.provider.clone(),n.public.model.clone())).unwrap_or_else(|| ("unknown".into(),"unknown".into()));
                let seed = format!("interaction:{key}:{time}:{}", text(p,"turn_id"));
                self.publish(key,key,text(p,"last_agent_message"),time,&seed,"Codex",provider,model);
            }
            _ => {}
        }
    }
    fn read_node(&mut self, key: &str, path: &Path, now: i64) -> bool {
        let terminal = self.nodes.get(key).and_then(|n| n.terminal.map(|t| (t,n.public.status.clone())));
        let cursor = self.cursors.entry(path.to_owned()).or_default();
        let result = cursor.read(path); let damaged = cursor.damaged;
        match result {
            Ok(values) => {
                if !damaged {
                    if let Some(node) = self.nodes.get_mut(key) { if let Some((status,activity)) = node.unavailable.take() { node.public.status = status; node.public.activity_state = activity; } }
                }
                let latest = values.iter().filter(|v| v["customType"] == "tool_execution_start" || v["customType"] == "session_exit").filter_map(|v| milliseconds(&v["timestamp"])).max().unwrap_or(0);
                for value in values { self.event(key,&value,now); }
                if let Some((time,status)) = terminal { if latest <= time { self.terminal(key,&status,time); } }
                !damaged
            },
            Err(_) => false,
        }
    }
    pub fn poll(&mut self, sessions: &Path, fixture: Option<&Path>, now: i64) -> Feed {
        self.sequence += 1;
        let absent: Vec<_> = self.cursors.keys().filter(|p| !p.exists()).cloned().collect();
        for path in absent { if let Some(cursor) = self.cursors.get_mut(&path) { cursor.forget(); } }
        let mut faults = 0usize; let mut roots = HashSet::new(); let mut host_pids = HashMap::new(); let mut authoritative = HashMap::new();
        let mut observed = HashSet::new(); let mut readable = HashSet::new(); let mut host_busy = HashSet::new();
        let result = source::hosts(fixture);
        let source_ok = result.is_ok();
        if let Ok(source) = result {
            for host in source["hosts"].as_array().unwrap() {
                let key = text(host,"sessionId"); if key.is_empty() { faults += 1; continue; }
                roots.insert(key.to_owned()); self.ensure(key,key,None,"Coding session",now);
                observed.insert(key.to_owned());
                if let Some(pid) = host["pid"].as_u64() { host_pids.insert(pid as u32,key.to_owned()); }
                let n = self.nodes.get_mut(key).unwrap(); n.seen = now; n.terminal = None;
                n.public.task = "Coding session".into(); n.public.name = n.public.task.clone();
                n.public.started_at = safe_date(&host["startedAt"]);
                Self::model(n,text(&host["model"],"id"),host["model"]["provider"].as_str());
                n.public.status = if host["inputRequired"] == true { "waiting" } else { match host["busy"].as_bool() { Some(true) => "working", Some(false) => "idle", None => "unknown" } }.into();
                if host["busy"] == true { host_busy.insert(key.to_owned()); }
                authoritative.insert(key.to_owned(), (n.public.status.clone(), n.public.provider.clone(), n.public.model.clone(), n.public.task.clone()));
            }
            self.known_hosts = host_pids.clone();
        } else { faults += 1; host_pids = self.known_hosts.clone(); }
        let paths = source::root_paths(sessions,&roots);
        let mut found = HashSet::new();
        if let Ok(paths) = paths {
            for (root,path) in paths {
                found.insert(root.clone());
                if !self.read_node(&root,&path,now) {
                    faults += 1;
                    if let Some(n) = self.nodes.get_mut(&root) { n.public.activity_state = "unknown".into(); }
                } else { readable.insert(root.clone()); }
                let stem = path.with_extension("");
                match source::descendants(&stem) {
                    Ok(children) => for child in children {
                        let Some(name) = child.file_stem().and_then(|n| n.to_str()) else { continue; };
                        let key = format!("{root}/{name}");
                        let parent_name = child.parent().filter(|p| *p != stem.as_path()).and_then(|p| p.file_name()).and_then(|p| p.to_str());
                        let parent = parent_name.map(|p| format!("{root}/{p}")).unwrap_or_else(|| root.clone());
                        self.ensure(&key,&root,Some(&parent),name,now);
                        if !self.read_node(&key,&child,now) { faults += 1; } else {
                            observed.insert(key.clone()); readable.insert(key.clone());
                            if let Some(n) = self.nodes.get_mut(&key) { n.seen = now; }
                        }
                    }, Err(_) => faults += 1,
                }
            }
        } else { faults += 1; }
        faults += roots.difference(&found).count();
        // Process-only sessions are actual live processes, not historical transcript guesses.
        // Their task, activity and absent model metadata remain explicitly unknown.
        if fixture.is_none() {
            match source::processes() {
                Ok(processes) => {
                    let process_ids: HashMap<_,_> = processes.iter().map(|p| (p.pid,p.key.clone())).chain(host_pids.iter().map(|(p,k)| (*p,k.clone()))).collect();
                    for p in processes {
                        if host_pids.contains_key(&p.pid) { continue; }
                        let ancestor = source::nearest_parent(p.parent,&process_ids);
                        let parent = ancestor.as_deref();
                        self.ensure(&p.key,&p.key,parent,"Process-observed session",now);
                        observed.insert(p.key.clone());
                        let n = self.nodes.get_mut(&p.key).unwrap(); n.seen = now;
                        n.public.runtime = p.runtime.into(); n.public.role = if p.headless { "headless worker" } else { "process-observed session" }.into();
                        n.public.task = "Task unavailable from process metadata".into(); n.public.status = "unknown".into();
                        Self::model(n,&p.model,None); roots.insert(p.key);
                    }
                }, Err(_) => faults += 1,
            }
        }
        // Claude Code and Codex sessions are observed through their own
        // transcripts while those are being written. Only final replies publish.
        if !self.transcripts.is_empty() {
            if self.transcript_scan.is_none_or(|t| now - t >= TRANSCRIPT_RESCAN_MS) {
                self.transcript_scan = Some(now);
                let mut active = Vec::new();
                for (kind,dir) in &self.transcripts {
                    match source::recent_transcripts(*kind,dir,now,TRANSCRIPT_ACTIVE_MS) {
                        Ok(found) => active.extend(found.into_iter().map(|(p,m)| (*kind,p,m))),
                        Err(_) => faults += 1,
                    }
                }
                self.active_transcripts = active;
            }
            for (kind,path,_) in self.active_transcripts.clone() {
                let key = format!("{}:{}", kind.runtime(), path.display());
                self.ensure(&key,&key,None,&format!("{} session", kind.runtime()),now);
                if let Some(n) = self.nodes.get_mut(&key) { n.public.runtime = kind.runtime().into(); n.public.role = "transcript-observed session".into(); }
                if !self.read_transcript(kind,&key,&path,now) { faults += 1; continue; }
                observed.insert(key.clone()); readable.insert(key.clone()); roots.insert(key.clone());
                let modified = std::fs::metadata(&path).ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64);
                if let Some(n) = self.nodes.get_mut(&key) {
                    n.seen = now;
                    n.public.status = if modified.is_some_and(|m| now - m < 60_000) { "working" } else { "unknown" }.into();
                    n.public.updated_at = modified.map(timestamp);
                }
            }
        }
        for (key,node) in &mut self.nodes {
            if observed.contains(key) {
                node.public.observed_at = timestamp(now);
            } else if !(node.placeholder && roots.contains(&node.root) && source_ok) && (node.terminal.is_none() || !source_ok) {
                if node.unavailable.is_none() { node.unavailable = Some((node.public.status.clone(),node.public.activity_state.clone())); }
                node.public.status = "unknown".into(); node.public.activity_state = "unknown".into();
            }
            if let Some((status,provider,model,task)) = authoritative.get(key) {
                node.public.status = status.clone(); node.public.provider = provider.clone(); node.public.model = model.clone(); node.public.task = task.clone(); node.terminal = None;
                if !found.contains(key) { node.public.activity_state = "unknown".into(); }
            }
            if node.limit.as_ref().is_some_and(|l| l.until.is_some_and(|u| now >= u)) { node.limit = None; }
        }
        let interaction_agents: HashSet<_> = self.interactions.iter().map(|i| i.agent_id.clone()).collect();
        let mut visible: HashSet<String> = self.nodes.values().filter(|n| {
            (n.terminal.is_none_or(|t| now - t < 120_000) && ((n.placeholder && roots.contains(&n.root)) || now - n.seen < 120_000)) || interaction_agents.contains(&n.public.id)
        }).map(|n| n.public.id.clone()).collect();
        // Preserve ancestor identities so the public tree never contains dangling edges.
        loop {
            let before = visible.len();
            for n in self.nodes.values() { if visible.contains(&n.public.id) { if let Some(p) = &n.public.parent_id { visible.insert(p.clone()); } } }
            if visible.len() == before { break; }
        }
        self.nodes.retain(|_,n| roots.contains(&n.root) || visible.contains(&n.public.id));
        let agents: Vec<_> = self.nodes.iter().filter(|(_,n)| visible.contains(&n.public.id)).map(|(key,n)| {
            let mut agent = n.public.clone();
            let (activity, status) = Self::shown(n, now, readable.contains(key), host_busy.contains(key));
            agent.activity = activity; agent.status = status; agent
        }).collect();
        let mut interactions: Vec<_> = self.interactions.iter().cloned().collect(); interactions.sort_by(|a,b| a.at.cmp(&b.at));
        Feed { schema_version: 1, generated_at: timestamp(now), sequence: self.id(&format!("snapshot:{now}:{}",self.sequence)), poll_ms: 1000, stale_after_ms: 15000,
            coverage: Coverage { label: "Observed live coding sessions", roots: agents.iter().filter(|a| a.parent_id.is_none()).count(), agents: agents.len(), complete: false,
                notice: format!("OMP collaboration trees, Claude Code and Codex transcripts being written, and recognized live coding processes. Only agents' final replies are published; human messages never are. Process-only workers have limited metadata. Other runtimes and disconnected sessions may be unobserved. {faults} source gaps this snapshot. Disappearance is unknown, not completion.") }, agents, interactions }
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
