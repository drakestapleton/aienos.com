use super::*;
use serde_json::json;
use std::{fs, io::Write, sync::atomic::{AtomicU64, Ordering}};

fn collector() -> Collector { let mut c = Collector::new(vec![7;32],1000); c.ensure("private-root","private-root",None,"Root",2000); c }
/// A per-run salt: the identifiers only need to be stable within one test.
fn run_salt() -> Vec<u8> { std::process::id().to_le_bytes().repeat(8) }
fn message(role: &str, attribution: &str, content: Value, at: i64) -> Value { json!({"type":"message","id":format!("{role}-{at}"),"timestamp":at,"message":{"role":role,"attribution":attribution,"timestamp":at,"stopReason":if role == "assistant" { "stop" } else { "" },"content":content}}) }
#[test] fn only_final_agent_text_is_published_never_human_messages() {
    let mut c = collector();
    c.event("private-root",&message("user","user",json!([{"type":"text","text":"Hello Drake"}]),1001),2000);
    c.event("private-root",&message("user","agent",json!([{"type":"text","text":"injected assignment"}]),1002),2000);
    c.event("private-root",&message("developer","",json!([{"type":"text","text":"guest note"}]),1002),2000);
    c.event("private-root",&message("assistant","",json!([{"type":"text","text":"historical"}]),999),2000);
    let mut narration = message("assistant","",json!([{"type":"text","text":"Narration before a tool call"},{"type":"toolCall","name":"read"}]),1003);
    narration["message"]["stopReason"] = json!("toolUse"); c.event("private-root",&narration,2000);
    c.event("private-root",&message("assistant","",json!([{"type":"thinking","thinking":"HIDDEN_CANARY"},{"type":"text","text":"Public answer"},{"type":"providerPayload","text":"PROVIDER_CANARY"},{"type":"toolCall","text":"TOOL_CANARY"}]),1004),2000);
    c.ensure("private-root/Child","private-root",Some("private-root"),"Child",2000);
    c.event("private-root/Child",&message("user","user",json!([{"type":"text","text":"child assignment"}]),1005),2000);
    assert_eq!(c.interactions.len(),1); assert_eq!(c.interactions[0].role,"assistant"); assert_eq!(c.interactions[0].text,"Public answer");
}
#[test] fn an_agent_quoting_drake_is_published_as_written() {
    let mut c = collector();
    let drake = "Please take my chat logs off the website. I've changed my mind. I would like just to show the actual chat.";
    // Drake, 2026-11-14: "everything I am doing is public". The human message itself
    // is never a published record, but an agent reply that quotes it is not cut.
    c.event("private-root",&message("user","user",json!([{"type":"text","text":drake}]),999),2000);
    c.ensure("private-root/Worker","private-root",Some("private-root"),"Worker",2000);
    c.event("private-root/Worker",&message("assistant","",json!([{"type":"text","text":format!("Drake wrote: \"{drake}\"\n\nI removed human messages from the feed; the receiver now refuses them.")}]),1001),2000);
    assert_eq!(c.interactions.len(),1);
    let text = &c.interactions[0].text;
    assert!(text.contains("chat logs off the website") && text.contains("I removed human messages"), "{text}");
    c.event("private-root",&message("assistant","",json!([{"type":"text","text":format!("> {drake}")}]),1002),2000);
    assert_eq!(c.interactions.len(),2, "a reply that is only a quote is still a reply");
}
#[test] fn every_published_source_field_is_filtered_before_truncation() {
    // The canary runs from character 3,992 to 4,005, across the 4,000-character reply
    // bound, so cutting before redacting would publish part of it; the label fields are
    // cut at 180 in any case.
    let secret = format!("{}filler. password=s3cret-canary", "ordinary words ".repeat(265));
    let mut c = collector();
    c.ensure("private-root/Child","private-root",Some("private-root"),&secret,2000);
    for event in [
        json!({"type":"title","title":secret}),
        json!({"type":"session_init","agent":secret,"resolvedModel":secret,"task":"TASK_CANARY","systemPrompt":"SYSTEM_CANARY"}),
        json!({"type":"model_usage","model":secret,"provider":secret}),
        json!({"type":"custom","customType":"tool_execution_start","data":{"toolCallId":"PRIVATE_ID","toolName":secret,"intent":secret,"args":{"token":"ARGS_CANARY"}}}),
        message("assistant","",json!([{"type":"text","text":secret}]),1001),
    ] { c.event("private-root/Child",&event,2000); }
    let output = serde_json::to_string(&c.nodes.values().map(|n| &n.public).collect::<Vec<_>>()).unwrap();
    for needle in ["s3cret-canary","TASK_CANARY","SYSTEM_CANARY","PRIVATE_ID","ARGS_CANARY","private-root"] { assert!(!output.contains(needle),"{needle}"); }
    assert_eq!(c.interactions.len(),1);
    // Redacted in the full string, then cut to the 4,000-character bound.
    assert!(!c.interactions[0].text.contains("s3cret-canary") && c.interactions[0].text.chars().count() <= 4000);
    let start = secret.find("s3cret-canary").unwrap();
    assert!(start < 4000 && start + "s3cret-canary".len() > 4000, "the canary must cross the bound");
    let short = "ordinary words password=s3cret-canary";
    c.event("private-root/Child",&message("assistant","",json!([{"type":"text","text":short}]),1002),2000);
    assert_eq!(c.interactions[1].text, format!("ordinary words {}",crate::privacy::SECRET));
}
#[test] fn labeled_cli_credentials_never_enter_public_interactions() {
    let mut c = collector();
    c.event("private-root",&message("assistant","",json!([{"type":"text","text":"example --api-key 'abcdef1234567890'"}]),1002),2000);
    assert_eq!(c.interactions[0].text, format!("example --api-key '{}'",crate::privacy::SECRET), "labeled credentials are redacted");
    c.event("private-root",&message("assistant","",json!([{"type":"text","text":"Run example --output public/report.txt"}]),1003),2000);
    assert_eq!(c.interactions[1].text,"Run example --output public/report.txt", "ordinary CLI flags remain publishable");
}
#[test] fn grandchildren_pending_terminal_and_long_running_tool() {
    let mut c = collector();
    c.event("private-root",&json!({"type":"message","timestamp":2000,"message":{"role":"toolResult","toolName":"task","details":{"progress":[{"id":"Parent","agent":"task","status":"pending","assignment":"DO_NOT_PUBLISH"}]}}}),2000);
    c.event("private-root/Parent",&json!({"type":"message","timestamp":2001,"message":{"role":"toolResult","toolName":"task","details":{"progress":[{"id":"Parent.Child","agent":"reviewer","status":"running"}]}}}),2001);
    let parent = c.id("private-root/Parent"); assert_eq!(c.nodes["private-root/Parent.Child"].public.parent_id.as_deref(),Some(parent.as_str()));
    c.event("private-root/Parent.Child",&json!({"type":"custom","timestamp":2002,"customType":"tool_execution_start","data":{"toolCallId":"t","toolName":"bash","intent":"Running long operation","startedAt":2002}}),2002);
    assert_eq!(c.nodes["private-root/Parent.Child"].public.activity_state,"running");
    c.event("private-root/Parent.Child",&json!({"type":"message","timestamp":999999,"message":{"role":"assistant","content":[{"type":"text","text":"Still waiting"}]}}),999999);
    assert_eq!(c.nodes["private-root/Parent.Child"].public.status,"working");
    c.event("private-root/Parent",&json!({"type":"custom_message","customType":"async-result","timestamp":1000000,"details":{"jobs":[{"type":"task","agentId":"Parent.Child","status":"completed"}]}}),1000000);
    assert_eq!(c.nodes["private-root/Parent.Child"].public.status,"completed");
    c.event("private-root",&json!({"type":"custom_message","customType":"async-result","timestamp":1000001,"details":{"jobs":[{"type":"task","agentId":"NoFile","status":"failed"}]}}),1000001);
    assert_eq!(c.nodes["private-root/NoFile"].public.status,"failed");
}
struct Fixture { dir: PathBuf, hosts: PathBuf, sessions: PathBuf, root: PathBuf }
impl Fixture {
    fn new() -> Self {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!("hive-feed-{}-{}",std::process::id(),COUNT.fetch_add(1,Ordering::Relaxed)));
        let sessions = dir.join("sessions"); fs::create_dir_all(sessions.join("cwd")).unwrap();
        let hosts = dir.join("hosts.json");
        fs::write(&hosts,json!({"version":1,"hosts":[{"sessionId":"private-root","sessionName":"Live coding","pid":1234567,"model":{"provider":"openai-codex","id":"gpt-6-astra"},"startedAt":1000,"busy":true,"inputRequired":false}]}).to_string()).unwrap();
        let root = sessions.join("cwd/date_private-root.jsonl");
        fs::write(&root,format!("{}\n",json!({"type":"session","timestamp":1000}))).unwrap();
        Self { dir,hosts,sessions,root }
    }
    fn append(&self, value: Value) { let mut f=fs::OpenOptions::new().append(true).open(&self.root).unwrap(); writeln!(f,"{value}").unwrap(); }
}
impl Drop for Fixture { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.dir); } }
#[test] fn failures_and_disappearance_are_not_completion() {
    let f=Fixture::new(); let mut c=Collector::new(vec![8;32],1000);
    f.append(json!({"type":"custom","customType":"tool_execution_start","timestamp":1001,"data":{"toolCallId":"t","toolName":"bash","intent":"Running operation","startedAt":1001}}));
    let feed=c.poll(&f.sessions,Some(&f.hosts),2000); assert_eq!(feed.agents[0].status,"working");
    let feed=c.poll(&f.sessions,Some(&f.hosts),100000); assert_eq!(feed.agents[0].activity_state,"running");
    fs::write(&f.hosts,"malformed").unwrap(); let feed=c.poll(&f.sessions,Some(&f.hosts),100001);
    assert_eq!(feed.agents.len(),1); assert_eq!(feed.agents[0].status,"unknown"); assert!(!feed.coverage.complete); assert!(feed.coverage.notice.contains("source gaps"));
    fs::write(&f.hosts,"{\"version\":1,\"hosts\":[]}").unwrap(); let feed=c.poll(&f.sessions,Some(&f.hosts),100002); assert_eq!(feed.agents[0].status,"unknown");
}
#[test] fn terminal_history_not_resurrected_and_root_busy_is_authoritative() {
    let f=Fixture::new(); let child=f.root.with_extension("").join("Child.jsonl"); fs::create_dir_all(child.parent().unwrap()).unwrap();
    fs::write(child,format!("{}\n{}\n",json!({"type":"session_init","timestamp":1000,"agent":"task","resolvedModel":"anthropic/claude-opus-5-5"}),json!({"type":"custom","timestamp":1001,"customType":"tool_execution_start","data":{"toolName":"read","toolCallId":"t","startedAt":1001}}))).unwrap();
    f.append(json!({"type":"custom_message","customType":"async-result","timestamp":2000,"details":{"jobs":[{"type":"task","agentId":"Child","status":"completed"}]}}));
    f.append(json!({"type":"custom","customType":"session_exit","timestamp":2001,"data":{"kind":"normal"}}));
    let mut c=Collector::new(vec![8;32],5000); let feed=c.poll(&f.sessions,Some(&f.hosts),200000);
    assert_eq!(feed.agents.len(),1); assert_eq!(feed.agents[0].status,"working");
    assert_eq!(c.poll(&f.sessions,Some(&f.hosts),201000).agents.len(),1);
}
#[test] fn interaction_bound_and_stable_opaque_identity() {
    let mut c=collector();
    for i in 0..110 { c.event("private-root",&message("assistant","",json!([{"type":"text","text":"Public response"}]),1000+i),2000); }
    assert_eq!(c.interactions.len(),100); assert!(!c.id("private-root").contains("private-root"));
    assert_eq!(c.id("private-root"),collector().id("private-root"));
    assert_ne!(c.id("private-root"),Collector::new(vec![9;32],0).id("private-root"));
}

#[test] fn missing_child_becomes_unknown_without_refreshing_observation() {
    let f=Fixture::new(); let child=f.root.with_extension("").join("Child.jsonl"); fs::create_dir_all(child.parent().unwrap()).unwrap();
    let data=format!("{}\n{}\n",json!({"type":"session_init","timestamp":1000,"agent":"task","resolvedModel":"anthropic/claude-opus-5-5"}),json!({"type":"custom","timestamp":1001,"customType":"tool_execution_start","data":{"toolName":"read","toolCallId":"t","startedAt":1001}}));
    fs::write(&child,&data).unwrap();
    let mut c=Collector::new(vec![8;32],5000); let initial=c.poll(&f.sessions,Some(&f.hosts),2000);
    let id=c.id("private-root/Child"); let before=initial.agents.iter().find(|a| a.id==id).unwrap().observed_at.clone();
    fs::remove_file(&child).unwrap();
    let snapshot=c.poll(&f.sessions,Some(&f.hosts),3000); let node=snapshot.agents.iter().find(|a| a.id==id).unwrap();
    assert_eq!(node.status,"unknown"); assert_eq!(node.activity_state,"unknown"); assert_eq!(node.observed_at,before);
    fs::write(&child,&data).unwrap();
    let snapshot=c.poll(&f.sessions,Some(&f.hosts),4000); let node=snapshot.agents.iter().find(|a| a.id==id).unwrap();
    assert_eq!(node.status,"working"); assert_eq!(node.activity_state,"running");
}

#[test] fn flood_protection_is_balanced_across_agents() {
    let mut c=collector();
    c.ensure("private-root/Quiet","private-root",Some("private-root"),"Quiet",2000);
    c.event("private-root/Quiet",&message("assistant","",json!([{"type":"text","text":"Ship the observatory"}]),1000),2000);
    for i in 0..300 { c.event("private-root",&message("assistant","",json!([{"type":"text","text":format!("Reply {i}")}]),1001+i),2000); }
    assert_eq!(c.interactions.len(),100);
    let quiet = c.id("private-root/Quiet");
    let kept: Vec<_> = c.interactions.iter().filter(|m| m.agent_id==quiet).collect();
    assert_eq!(kept.len(),1,"a quiet agent's reply must not be evicted by a busy agent's flood");
    assert_eq!(kept[0].text,"Ship the observatory");
}

#[test] fn interaction_bound_uses_event_time_not_scan_order() {
    let mut c=collector();
    for i in (0..150).rev() { c.event("private-root",&message("assistant","",json!([{"type":"text","text":"Public response"}]),1000+i),2000); }
    assert_eq!(c.interactions.len(),100);
    assert_eq!(c.interactions.front().unwrap().at,timestamp(1050));
    assert_eq!(c.interactions.back().unwrap().at,timestamp(1149));
}

#[test] fn root_fields_and_unknown_fields_cannot_bypass_boundary() {
    let f=Fixture::new();
    fs::write(&f.hosts,json!({"version":1,"hosts":[{"sessionId":"private-root","sessionName":"password=CANARY9xyz","pid":987654321,"cwd":"/home/PRIVATE_PERSON/path","instanceId":"PRIVATE_INSTANCE","token":"UNKNOWN_CANARY","model":{"provider":"password=CANARY9xyz","id":"password=CANARY9xyz"},"startedAt":1000,"busy":true}]}).to_string()).unwrap();
    let mut c=Collector::new(vec![8;32],5000);
    let output=serde_json::to_string(&c.poll(&f.sessions,Some(&f.hosts),2000)).unwrap();
    for needle in ["CANARY","987654321","PRIVATE_PERSON","PRIVATE_INSTANCE","private-root"] { assert!(!output.contains(needle),"{needle}"); }
}

#[test] fn interactions_keep_message_model_not_current_node_model() {
    let mut c=collector();
    c.event("private-root",&json!({"type":"message","timestamp":1001,"message":{"role":"assistant","stopReason":"stop","provider":"anthropic","model":"claude-opus-5-5","content":[{"type":"text","text":"First reply"}]}}),2000);
    c.event("private-root",&json!({"type":"message","timestamp":1002,"message":{"role":"assistant","stopReason":"stop","provider":"openai-codex","model":"gpt-6-astra","content":[{"type":"text","text":"Second reply"}]}}),2000);
    c.event("private-root",&message("user","user",json!([{"type":"text","text":"Hello"}]),1003),2000);
    assert_eq!(c.interactions[0].provider,"anthropic"); assert_eq!(c.interactions[0].model,"claude-opus-5-5");
    assert_eq!(c.interactions[1].provider,"openai-codex"); assert_eq!(c.interactions[1].model,"gpt-6-astra");
    assert_eq!(c.interactions.len(),2, "the human message is never published");
    c.event("private-root",&json!({"type":"message","timestamp":1004,"message":{"role":"assistant","stopReason":"stop","provider":"password=CANARY9xyz","model":"password=CANARY9xyz","content":[{"type":"text","text":"Safe reply"}]}}),2000);
    assert!(!serde_json::to_string(&c.interactions).unwrap().contains("CANARY"));
}

#[test] fn assignment_summary_whitelist_tracks_child_without_publishing_payload() {
    let mut c=collector();
    let args=json!({"context":"CONTEXT_CANARY","other":"OTHER_CANARY","tasks":[
        {"name":"Parent","solutionSpace":"Implement orbital motion controls","task":"TASK_CANARY","other":"CHILD_CANARY"},
        {"name":"Rejected","solutionSpace":format!("{} password=CANARY9xyz","ordinary words ".repeat(100)),"task":"ASSIGNMENT_CANARY"}
    ]});
    c.event("private-root",&message("assistant","",json!([{"type":"toolCall","name":"task","arguments":args}]),1001),2000);
    assert!(!c.nodes.contains_key("private-root/Parent"));
    c.event("private-root",&json!({"type":"message","timestamp":1002,"message":{"role":"toolResult","toolName":"task","details":{"progress":[{"id":"Parent","agent":"task","status":"pending"},{"id":"Rejected","agent":"task","status":"pending"}]}}}),2000);
    assert_eq!(c.nodes["private-root/Parent"].public.task,"Implement orbital motion controls");
    let redacted = &c.nodes["private-root/Rejected"].public.task;
    assert!(redacted.starts_with("ordinary words") && !redacted.contains("CANARY9xyz"), "{redacted}");
    c.event("private-root/Parent",&json!({"type":"title","title":""}),2000);
    c.event("private-root/Parent",&json!({"type":"title","title":"Parent"}),2000);
    assert_eq!(c.nodes["private-root/Parent"].public.task,"Implement orbital motion controls");
    c.event("private-root/Parent",&json!({"type":"custom","customType":"tool_execution_start","timestamp":1003,"data":{"toolName":"task","toolCallId":"t","args":{"context":"NESTED_CONTEXT_CANARY","tasks":[{"name":"Child","solutionSpace":"Check reduced motion behavior","task":"NESTED_TASK_CANARY"}]}}}),2000);
    c.event("private-root/Parent",&json!({"type":"message","timestamp":1004,"message":{"role":"toolResult","toolName":"task","details":{"progress":[{"id":"Parent.Child","agent":"reviewer","status":"pending"}]}}}),2000);
    assert_eq!(c.nodes["private-root/Parent.Child"].public.task,"Check reduced motion behavior");
    let output=serde_json::to_string(&c.nodes.values().map(|n| &n.public).collect::<Vec<_>>()).unwrap();
    assert!(!output.contains("CANARY")); assert!(c.interactions.is_empty());
}

#[test] fn claude_and_codex_transcripts_publish_final_replies_only() {
    let f=Fixture::new();
    let now=chrono::Utc::now().timestamp_millis();
    let at=|ms: i64| timestamp(now-ms);
    let claude=f.dir.join("claude/projects/-home-person"); fs::create_dir_all(claude.join("session/subagents")).unwrap();
    let drake="Please take my chat logs off the website and only show what the agents say back to me.";
    let lines=[
        json!({"type":"user","timestamp":at(9000),"uuid":"u1","message":{"role":"user","content":drake}}),
        json!({"type":"assistant","timestamp":at(8000),"uuid":"a1","message":{"id":"m1","role":"assistant","model":"claude-opus-5-5","stop_reason":"tool_use","content":[{"type":"text","text":"CLAUDE_NARRATION_CANARY"}]}}),
        json!({"type":"user","timestamp":at(7500),"uuid":"u2","message":{"role":"user","content":[{"type":"tool_result","content":"TOOL_RESULT_CANARY"}]}}),
        json!({"type":"assistant","timestamp":at(7000),"uuid":"a2","message":{"id":"m2","role":"assistant","model":"claude-opus-5-5","stop_reason":"end_turn","content":[{"type":"thinking","thinking":"THINKING_CANARY"}]}}),
        json!({"type":"assistant","timestamp":at(7000),"uuid":"a3","message":{"id":"m2","role":"assistant","model":"claude-opus-5-5","stop_reason":"end_turn","content":[{"type":"text","text":format!("You said \"{drake}\" and the feed now shows agent replies only.")}]}}),
        json!({"type":"assistant","isSidechain":true,"timestamp":at(6000),"uuid":"a4","message":{"id":"m3","role":"assistant","stop_reason":"end_turn","content":[{"type":"text","text":"SIDECHAIN_CANARY"}]}}),
    ];
    fs::write(claude.join("session.jsonl"),lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    fs::write(claude.join("session/subagents/agent.jsonl"),format!("{}\n",json!({"type":"assistant","timestamp":at(5000),"uuid":"s","message":{"role":"assistant","stop_reason":"end_turn","content":[{"type":"text","text":"SUBAGENT_CANARY"}]}}))).unwrap();
    let codex=f.dir.join("codex/sessions/2026/10/27"); fs::create_dir_all(&codex).unwrap();
    let lines=[
        json!({"type":"session_meta","timestamp":at(9000),"payload":{"id":"x","model_provider":"openai"}}),
        json!({"type":"turn_context","timestamp":at(9000),"payload":{"model":"gpt-6-astra"}}),
        json!({"type":"event_msg","timestamp":at(8800),"payload":{"type":"user_message","message":"CODEX_HUMAN_CANARY please rebuild the hive page"}}),
        json!({"type":"event_msg","timestamp":at(8500),"payload":{"type":"agent_message","message":"CODEX_NARRATION_CANARY"}}),
        json!({"type":"event_msg","timestamp":at(8000),"payload":{"type":"task_complete","turn_id":"t1","last_agent_message":"Rebuilt the hive page and ran the checks."}}),
    ];
    fs::write(codex.join("rollout-x.jsonl"),lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    let mut c=Collector::new(run_salt(),0).with_transcripts(source::Transcript::Claude,f.dir.join("claude/projects")).with_transcripts(source::Transcript::Codex,f.dir.join("codex/sessions"));
    let feed=c.poll(&f.sessions,Some(&f.hosts),now);
    let output=serde_json::to_string(&feed).unwrap();
    for needle in ["CANARY","-home-person","rollout"] { assert!(!output.contains(needle),"{needle} in {output}"); }
    assert_eq!(feed.interactions.len(),2,"{output}");
    assert!(feed.interactions.iter().all(|i| i.role=="assistant"));
    let claude_reply=feed.interactions.iter().find(|i| i.runtime=="Claude Code").unwrap();
    assert!(claude_reply.text.contains("chat logs off the website") && claude_reply.text.contains("agent replies only"),"{}",claude_reply.text);
    assert_eq!((claude_reply.provider.as_str(),claude_reply.model.as_str()),("anthropic","claude-opus-5-5"));
    let codex_reply=feed.interactions.iter().find(|i| i.runtime=="Codex").unwrap();
    assert_eq!(codex_reply.text,"Rebuilt the hive page and ran the checks.");
    assert_eq!((codex_reply.provider.as_str(),codex_reply.model.as_str()),("openai","gpt-6-astra"));
    assert!(feed.agents.iter().any(|a| a.runtime=="Claude Code") && feed.agents.iter().any(|a| a.runtime=="Codex"));
    // A second poll re-reads nothing and publishes nothing twice.
    assert_eq!(c.poll(&f.sessions,Some(&f.hosts),now+1000).interactions.len(),2);
}

#[test] fn prompt_derived_titles_are_never_published_but_summaries_are_as_written() {
    let f=Fixture::new();
    fs::write(&f.hosts,json!({"version":1,"hosts":[{"sessionId":"private-root","sessionName":"SESSION_NAME_CANARY plans for launch","pid":1234567,"model":{"provider":"openai-codex","id":"gpt-6-astra"},"startedAt":1000,"busy":true}]}).to_string()).unwrap();
    let drake="Separate the two subscription plans before the launch and tell me which one pays.";
    f.append(json!({"type":"title","timestamp":1001,"title":"TITLE_CANARY separate plans"}));
    f.append(json!({"type":"message","timestamp":1002,"message":{"role":"user","attribution":"user","content":[{"type":"text","text":drake}]}}));
    f.append(json!({"type":"message","timestamp":1003,"message":{"role":"assistant","stopReason":"toolUse","content":[{"type":"toolCall","name":"task","arguments":{"tasks":[
        {"name":"Quoter","solutionSpace":drake.to_string()},
        {"name":"Plain","solutionSpace":"one fix: split the billing table"}]}}]}}));
    f.append(json!({"type":"custom","customType":"tool_execution_start","timestamp":1004,"data":{"toolCallId":"t","toolName":"bash","intent":drake,"startedAt":1004}}));
    let mut c=Collector::new(run_salt(),1000);
    c.ensure("private-root/Quoter","private-root",Some("private-root"),"Quoter",1005);
    c.ensure("private-root/Plain","private-root",Some("private-root"),"Plain",1005);
    let output=serde_json::to_string(&c.poll(&f.sessions,Some(&f.hosts),2000)).unwrap();
    assert!(!output.contains("CANARY"),"{output}");
    assert!(output.contains("one fix: split the billing table") && output.contains("which one pays"),"{output}");
    assert_eq!(c.nodes["private-root"].public.name,"Coding session");
    assert_eq!(c.nodes["private-root"].public.activity,format!("bash: {drake}"));
}
#[test] fn usage_limit_is_the_stated_idle_reason_and_lifts() {
    let at = 1_793_000_000_000i64;
    let mut c = Collector::new(vec![7;32],1000); c.ensure("private-root","private-root",None,"Root",at);
    // A side job (caption) hitting a limit does not stop the agent: never claimed. This first record is
    // the real OMP shape (model_usage, seen 73 times in 10 days); the next one exercises the purpose guard.
    c.event("private-root",&json!({"type":"model_usage","timestamp":at,"purpose":"job-caption","stopReason":"error","errorMessage":"You have hit your ChatGPT usage limit (promax plan). Try again in ~7796 min."}),at);
    assert_eq!(c.nodes["private-root"].limit, None);
    // The same side job written as an assistant message must not count either.
    let mut side = message("assistant","",json!([]),at);
    side["purpose"] = json!("job-caption"); side["message"]["stopReason"] = json!("error"); side["message"]["errorMessage"] = json!("You have hit your ChatGPT usage limit (promax plan). Try again in ~7796 min.");
    c.event("private-root",&side,at);
    assert_eq!(c.nodes["private-root"].limit, None);
    // The agent's own turn failing on the limit is the reason it is idle.
    let mut failed = message("assistant","",json!([]),at);
    failed["message"]["stopReason"] = json!("error"); failed["message"]["errorMessage"] = json!("You have hit your ChatGPT usage limit (promax plan). Try again in ~90 min.");
    c.event("private-root",&failed,at);
    let feed = serde_json::to_value(c.poll(Path::new("/nonexistent-hive-sessions"),None,at + 1000)).unwrap();
    let id = c.nodes["private-root"].public.id.clone(); let root = feed["agents"].as_array().unwrap().iter().find(|a| a["id"] == id.as_str()).unwrap().clone();
    assert_eq!(root["activity"], format!("Idle: provider usage limit reached; the provider says it resets about {} 09:03 UTC", crate::privacy::SECRET));
    assert_eq!(root["status"], "idle");
    assert!(!root["activity"].as_str().unwrap().contains("promax"), "the raw error text is never published");
    // A later successful turn clears it.
    c.event("private-root",&message("assistant","",json!([{"type":"text","text":"back"}]),at + 2000),at + 2000);
    assert_eq!(c.nodes["private-root"].limit, None);
}
#[test] fn usage_limit_past_its_reset_is_no_longer_claimed() {
    let mut c = collector();
    let n = c.nodes.get_mut("private-root").unwrap();
    n.limit = Some(Limit { stop: Stop::Usage, until: Some(5000), source: LimitSource::Turn });
    n.public.activity = stop_sentence(&n.limit.unwrap());
    let feed = serde_json::to_value(c.poll(Path::new("/nonexistent-hive-sessions"),None,6000)).unwrap();
    let id = c.nodes["private-root"].public.id.clone(); let root = feed["agents"].as_array().unwrap().iter().find(|a| a["id"] == id.as_str()).unwrap().clone();
    assert_eq!(root["activity"], "No action observed"); assert_eq!(c.nodes["private-root"].limit, None);
    // A running tool, or any activity that is not the limit sentence, stays.
    let mut c = collector();
    let n = c.nodes.get_mut("private-root").unwrap();
    n.limit = Some(Limit { stop: Stop::Usage, until: Some(5000), source: LimitSource::Turn });
    n.public.activity = "bash: Running operation".into(); n.public.activity_state = "running".into();
    let feed = serde_json::to_value(c.poll(Path::new("/nonexistent-hive-sessions"),None,6000)).unwrap();
    let id = c.nodes["private-root"].public.id.clone(); let root = feed["agents"].as_array().unwrap().iter().find(|a| a["id"] == id.as_str()).unwrap().clone();
    assert_eq!(root["activity"], "bash: Running operation"); assert_eq!(c.nodes["private-root"].limit, None);
}
#[test] fn an_expired_limit_leaves_a_busy_hosts_running_tool_alone() {
    let f = Fixture::new();
    f.append(json!({"type":"custom","customType":"tool_execution_start","timestamp":1_002_000,"data":{"toolCallId":"t","toolName":"bash","intent":"Running operation","startedAt":1_002_000}}));
    f.append(json!({"type":"message","timestamp":1_002_000,"message":{"role":"assistant","stopReason":"error","errorMessage":"You have hit your usage limit. Try again in 1 sec.","content":[]}}));
    let mut c = Collector::new(vec![8;32],1000);
    let before = c.poll(&f.sessions,Some(&f.hosts),1_002_500);
    assert_eq!(before.agents[0].activity, "bash: Running operation");
    assert_eq!(before.agents[0].activity_state, "running");
    let after = c.poll(&f.sessions,Some(&f.hosts),1_003_001);
    assert_eq!(after.agents[0].activity, "bash: Running operation");
    assert_eq!(after.agents[0].activity_state, "running");
    assert_eq!(after.agents[0].status, "working");
    assert_eq!(c.nodes["private-root"].limit, None);
}
#[test] fn an_expired_limit_sentence_clears_while_the_host_is_busy() {
    let f = Fixture::new();
    let host = |busy: bool| json!({"version":1,"hosts":[{"sessionId":"private-root","sessionName":"Live coding","pid":1234567,"model":{"provider":"openai-codex","id":"gpt-6-astra"},"startedAt":1000,"busy":busy,"inputRequired":false}]});
    fs::write(&f.hosts, host(false).to_string()).unwrap();
    f.append(json!({"type":"message","timestamp":8_000_000,"message":{"role":"assistant","stopReason":"error","errorMessage":"You have hit your usage limit. Try again in 1 sec.","content":[]}}));
    let mut c = Collector::new(vec![8;32],1000);
    let shown = c.poll(&f.sessions, Some(&f.hosts), 8_000_200);
    assert!(shown.agents[0].activity.starts_with(USAGE_PREFIX), "{}", shown.agents[0].activity);
    assert_eq!(c.nodes["private-root"].limit.as_ref().and_then(|l| l.until), Some(8_001_000));
    fs::write(&f.hosts, host(true).to_string()).unwrap();
    let crossed = c.poll(&f.sessions, Some(&f.hosts), 8_001_001);
    assert_eq!(crossed.agents[0].activity, "No action observed");
    assert_eq!(c.nodes["private-root"].limit, None);
    fs::write(&f.hosts, host(false).to_string()).unwrap();
    let later = c.poll(&f.sessions, Some(&f.hosts), 8_001_800);
    assert_eq!(later.agents[0].activity, "No action observed");
}
#[test] fn a_codex_count_under_the_limit_clears_the_idle_sentence() {
    let f = Fixture::new();
    let now = chrono::Utc::now().timestamp_millis();
    let limit_at = now - 60_000;
    let codex = f.dir.join("codex/sessions/2026/11/15"); fs::create_dir_all(&codex).unwrap();
    let resets = now / 1000 + 3_600;
    let count = |percent: f64, at: i64| json!({"type":"event_msg","timestamp":at,"payload":{"type":"token_count","rate_limits":{"primary":{"used_percent":percent,"window_minutes":300,"resets_at":resets},"secondary":null,"rate_limit_reached_type":null}}});
    let path = codex.join("rollout-x.jsonl");
    let lines = [
        count(100.0, limit_at),
        json!({"type":"event_msg","timestamp":now,"payload":{"type":"user_message","message":"Are you still there?"}}),
    ];
    fs::write(&path, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    let mut c = Collector::new(run_salt(),0).with_transcripts(source::Transcript::Codex, f.dir.join("codex/sessions"));
    let codex_agent = |feed: &Feed| feed.agents.iter().find(|a| a.runtime == "Codex").unwrap().activity.clone();
    assert!(codex_agent(&c.poll(&f.sessions, Some(&f.hosts), now)).starts_with(USAGE_PREFIX));
    let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
    writeln!(file, "{}", count(100.0, now + 400)).unwrap();
    assert!(codex_agent(&c.poll(&f.sessions, Some(&f.hosts), now + 500)).starts_with(USAGE_PREFIX));
    writeln!(file, "{}", count(40.0, now + 600)).unwrap();
    let cleared = codex_agent(&c.poll(&f.sessions, Some(&f.hosts), now + 1000));
    assert!(!cleared.starts_with(USAGE_PREFIX), "{cleared}");
}
#[test] fn codex_and_claude_limit_records() {
    assert_eq!(codex_limit(&json!({"primary":{"used_percent":69.0,"window_minutes":10080,"resets_at":1795149329},"secondary":null,"rate_limit_reached_type":null})), None);
    assert_eq!(codex_limit(&json!({"primary":{"used_percent":100.0,"window_minutes":300,"resets_at":1795149329},"rate_limit_reached_type":null})), Some(Limit { stop: Stop::Usage, until: Some(1_795_149_329_000), source: LimitSource::TokenWindow }));
    assert_eq!(codex_limit(&json!({"primary":null,"secondary":null,"rate_limit_reached_type":"workspace_member_usage_limit_reached"})), Some(Limit { stop: Stop::Usage, until: None, source: LimitSource::TokenWindow }));
    assert_eq!(classify("Claude AI usage limit reached|1795149329", 0).and_then(|l| l.until), Some(1_795_149_329_000));
    assert_eq!(classify("You have hit your usage limit. Try again in 4 hours and 31 minutes.", 0).and_then(|l| l.until), Some((4 * 60 + 31) * 60_000));
    assert_eq!(classify("You have hit your ChatGPT usage limit (promax plan). Try again in ~90 min.", 10).and_then(|l| l.until), Some(10 + 90 * 60_000));
    assert_eq!(classify("usage limit. Try again in 99999999999999999 min", 0).and_then(|l| l.until), None, "an overflowing wait is not a reset time");
    assert_eq!(classify("usage limit. Try again in 5 fortnights", 0).and_then(|l| l.until), None);
    assert_eq!(classify("The model is currently at capacity due to high demand.", 0).map(|l| l.stop), Some(Stop::Capacity));
    assert_eq!(classify("Request was aborted", 0), None);
    assert_eq!(classify("Interrupted by user", 0), None);
}
#[test] fn the_page_rings_key_on_the_published_sentence_prefixes() {
    let page = include_str!("../../../om/hive-page/hive-js.om");
    for (prefix, limit) in [(USAGE_PREFIX, Limit { stop: Stop::Usage, until: None, source: LimitSource::Turn }), (USAGE_PREFIX, Limit { stop: Stop::Usage, until: Some(0), source: LimitSource::Turn }), (CAPACITY_PREFIX, Limit { stop: Stop::Capacity, until: None, source: LimitSource::Turn })] {
        assert!(stop_sentence(&limit).starts_with(prefix));
        assert!(page.contains(&format!("startsWith('{prefix}')")), "hive-js.om must ring on {prefix:?}");
    }
}
#[test] fn newer_activity_than_the_limit_is_not_overridden() {
    let f = Fixture::new();
    fs::write(&f.hosts, json!({"version":1,"hosts":[{"sessionId":"private-root","sessionName":"Live coding","pid":1234567,"model":{"provider":"openai-codex","id":"gpt-6-astra"},"startedAt":1000,"busy":false,"inputRequired":false}]}).to_string()).unwrap();
    f.append(json!({"type":"custom","customType":"tool_execution_start","timestamp":3000,"data":{"toolCallId":"t","toolName":"read","intent":"file","startedAt":3000}}));
    f.append(json!({"type":"message","timestamp":3000,"message":{"role":"assistant","stopReason":"error","errorMessage":"You have hit your usage limit. Try again in 90 min.","content":[]}}));
    let mut c = Collector::new(vec![8;32],1000);
    let feed = c.poll(&f.sessions, Some(&f.hosts), 4000);
    assert_eq!(feed.agents[0].activity, "read: file");
    // A fresh file time is not an action. The sentence still replaces the line.
    let mut c = collector();
    let n = c.nodes.get_mut("private-root").unwrap();
    n.limit = Some(Limit { stop: Stop::Usage, until: None, source: LimitSource::Turn }); n.public.updated_at = Some(timestamp(90_000)); n.public.activity = "read: file".into();
    let id = c.nodes["private-root"].public.id.clone();
    let feed = serde_json::to_value(c.poll(Path::new("/nonexistent-hive-sessions"),None,4000)).unwrap();
    let root = feed["agents"].as_array().unwrap().iter().find(|a| a["id"] == id.as_str()).unwrap().clone();
    assert!(root["activity"].as_str().unwrap().starts_with(USAGE_PREFIX), "{}", root["activity"]);
}
#[test] fn a_human_line_does_not_hide_a_provider_usage_limit() {
    let f = Fixture::new();
    let now = chrono::Utc::now().timestamp_millis();
    let limit_at = now - 60_000;
    let claude = f.dir.join("claude/projects/-home-person"); fs::create_dir_all(&claude).unwrap();
    let lines = [
        json!({"type":"assistant","timestamp":limit_at,"uuid":"a1","isApiErrorMessage":true,"error":"rate_limit","message":{"role":"assistant","content":[{"type":"text","text":"You have hit your usage limit. Try again in 90 min."}]}}),
        json!({"type":"user","timestamp":now,"uuid":"u1","message":{"role":"user","content":"Are you still there?"}}),
    ];
    let claude_path = claude.join("session.jsonl");
    fs::write(&claude_path, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    let codex = f.dir.join("codex/sessions/2026/11/15"); fs::create_dir_all(&codex).unwrap();
    let resets = now / 1000 + 3_600;
    let lines = [
        json!({"type":"event_msg","timestamp":limit_at,"payload":{"type":"token_count","rate_limits":{"primary":{"used_percent":100.0,"window_minutes":300,"resets_at":resets},"secondary":null,"rate_limit_reached_type":null}}}),
        json!({"type":"event_msg","timestamp":now,"payload":{"type":"user_message","message":"Are you still there?"}}),
    ];
    let codex_path = codex.join("rollout-x.jsonl");
    fs::write(&codex_path, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    let mut c = Collector::new(run_salt(),0).with_transcripts(source::Transcript::Claude,f.dir.join("claude/projects")).with_transcripts(source::Transcript::Codex,f.dir.join("codex/sessions"));
    let feed = c.poll(&f.sessions,Some(&f.hosts),now);
    for runtime in ["Claude Code","Codex"] {
        let agent = feed.agents.iter().find(|a| a.runtime==runtime).unwrap_or_else(|| panic!("no {runtime}"));
        assert!(agent.activity.starts_with(USAGE_PREFIX), "{runtime} {}", agent.activity);
        assert_eq!(agent.status, "idle", "{runtime} {}", agent.status);
    }
    let mut claude_file = fs::OpenOptions::new().append(true).open(&claude_path).unwrap();
    writeln!(claude_file, "{}", json!({"type":"assistant","timestamp":now+500,"uuid":"a2","message":{"role":"assistant","model":"claude-opus-5-5","stop_reason":"end_turn","content":[{"type":"text","text":"Back to work."}]}})).unwrap();
    let mut codex_file = fs::OpenOptions::new().append(true).open(&codex_path).unwrap();
    writeln!(codex_file, "{}", json!({"type":"event_msg","timestamp":now+500,"payload":{"type":"task_complete","turn_id":"t1","last_agent_message":"Back to work."}})).unwrap();
    let feed = c.poll(&f.sessions,Some(&f.hosts),now+1000);
    for runtime in ["Claude Code","Codex"] {
        let agent = feed.agents.iter().find(|a| a.runtime==runtime).unwrap();
        assert!(!agent.activity.starts_with(USAGE_PREFIX), "{runtime} still {}", agent.activity);
    }
    assert!(c.nodes.values().filter(|n| n.public.runtime=="Claude Code" || n.public.runtime=="Codex").all(|n| n.limit.is_none()));
}
fn idle_host(path: &std::path::Path) {
    fs::write(path, json!({"version":1,"hosts":[{"sessionId":"private-root","sessionName":"Live coding","pid":1234567,"model":{"provider":"openai-codex","id":"gpt-6-astra"},"startedAt":1000,"busy":false,"inputRequired":false}]}).to_string()).unwrap();
}
/// Mutant: status working hides the sentence, so a worker that never left "working" stays silent.
#[test] fn a_working_worker_with_no_running_tool_shows_the_limit() {
    let f = Fixture::new();
    let dir = f.root.with_extension(""); fs::create_dir_all(&dir).unwrap();
    let error = json!({"type":"message","timestamp":8_000_000,"message":{"role":"assistant","stopReason":"error","errorMessage":"You have hit your usage limit. Try again in 90 min.","content":[]}});
    fs::write(dir.join("Worker.jsonl"), format!("{}\n{}\n", json!({"type":"session_init","timestamp":8_000_000,"agent":"task","resolvedModel":"openai/gpt-6"}), error)).unwrap();
    fs::write(dir.join("Runner.jsonl"), format!("{}\n{}\n{}\n", json!({"type":"session_init","timestamp":8_000_000,"agent":"task","resolvedModel":"openai/gpt-6"}), json!({"type":"custom","customType":"tool_execution_start","timestamp":8_000_000,"data":{"toolCallId":"t","toolName":"bash","intent":"Running operation","startedAt":8_000_000}}), error)).unwrap();
    f.append(error);
    let mut c = Collector::new(vec![8;32],1000);
    let feed = c.poll(&f.sessions, Some(&f.hosts), 8_000_200);
    let output = serde_json::to_string(&feed).unwrap();
    assert!(!output.contains("Try again in 90 min") && !output.contains("promax"), "{output}");
    let worker = feed.agents.iter().find(|a| a.id == c.id("private-root/Worker")).unwrap();
    assert!(worker.activity.starts_with(USAGE_PREFIX), "{}", worker.activity);
    assert_eq!(worker.status, "idle");
    let runner = feed.agents.iter().find(|a| a.id == c.id("private-root/Runner")).unwrap();
    assert_eq!(runner.activity, "bash: Running operation");
    assert_eq!(runner.status, "working");
    let host = feed.agents.iter().find(|a| a.id == c.id("private-root")).unwrap();
    assert!(!host.activity.starts_with(USAGE_PREFIX), "host busy hides the sentence: {}", host.activity);
    assert_eq!(host.status, "working");
}
/// Mutant: an under-100 token_count clears every limit, including capacity.
#[test] fn an_under_100_token_count_does_not_retire_capacity() {
    let f = Fixture::new();
    let now = chrono::Utc::now().timestamp_millis();
    let codex = f.dir.join("codex/sessions/2026/11/15"); fs::create_dir_all(&codex).unwrap();
    let path = codex.join("rollout-x.jsonl");
    let lines = [
        json!({"type":"event_msg","timestamp":now-60_000,"payload":{"type":"error","message":"The model is currently at capacity due to high demand."}}),
        json!({"type":"event_msg","timestamp":now,"payload":{"type":"user_message","message":"Are you still there?"}}),
    ];
    fs::write(&path, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    let mut c = Collector::new(run_salt(),0).with_transcripts(source::Transcript::Codex, f.dir.join("codex/sessions"));
    let activity = |feed: &Feed| feed.agents.iter().find(|a| a.runtime == "Codex").unwrap().activity.clone();
    let shown = c.poll(&f.sessions, Some(&f.hosts), now);
    assert!(activity(&shown).starts_with(CAPACITY_PREFIX), "{}", activity(&shown));
    assert!(!serde_json::to_string(&shown).unwrap().contains("high demand"));
    assert!(!serde_json::to_string(&shown).unwrap().contains("Are you still there"));
    let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
    writeln!(file, "{}", json!({"type":"event_msg","timestamp":now+400,"payload":{"type":"token_count","rate_limits":{"primary":{"used_percent":40.0,"window_minutes":300,"resets_at":now/1000+3600},"secondary":null,"rate_limit_reached_type":null}}})).unwrap();
    let kept = activity(&c.poll(&f.sessions, Some(&f.hosts), now+500));
    assert!(kept.starts_with(CAPACITY_PREFIX), "{kept}");
    writeln!(file, "{}", json!({"type":"event_msg","timestamp":now+800,"payload":{"type":"task_complete","turn_id":"t1","last_agent_message":"Back to work."}})).unwrap();
    let lifted = activity(&c.poll(&f.sessions, Some(&f.hosts), now+1000));
    assert!(!lifted.starts_with(CAPACITY_PREFIX), "{lifted}");
}
/// Mutant: drop `&& transcript` in `shown` and this fails. The tool is still in the map, and the file is not.
#[test] fn a_missing_transcript_is_not_a_running_tool() {
    let f = Fixture::new();
    idle_host(&f.hosts);
    f.append(json!({"type":"custom","customType":"tool_execution_start","timestamp":1_000_000,"data":{"toolCallId":"t","toolName":"bash","intent":"Running operation","startedAt":1_000_000}}));
    f.append(json!({"type":"message","timestamp":1_000_000,"message":{"role":"assistant","stopReason":"error","errorMessage":"You have hit your usage limit. Try again in 1 sec.","content":[]}}));
    let mut c = Collector::new(vec![8;32],1000);
    let running = c.poll(&f.sessions, Some(&f.hosts), 1_000_400);
    assert_eq!(running.agents[0].activity, "bash: Running operation");
    fs::remove_file(&f.root).unwrap();
    let stale = c.poll(&f.sessions, Some(&f.hosts), 1_000_800);
    assert!(!c.nodes["private-root"].tools.is_empty(), "the tool record is still in the map");
    assert!(stale.agents[0].activity.starts_with(USAGE_PREFIX), "{}", stale.agents[0].activity);
    assert_eq!(stale.agents[0].status, "idle");
    let later = c.poll(&f.sessions, Some(&f.hosts), 1_001_001);
    assert!(!later.agents[0].activity.starts_with(USAGE_PREFIX), "{}", later.agents[0].activity);
    assert_eq!(c.nodes["private-root"].limit, None);
}
fn running_bash(f: &Fixture) {
    f.append(json!({"type":"custom","customType":"tool_execution_start","timestamp":8_000_000,"data":{"toolCallId":"t","toolName":"bash","intent":"Running operation","startedAt":8_000_000}}));
    f.append(json!({"type":"message","timestamp":8_000_000,"message":{"role":"assistant","stopReason":"error","errorMessage":"You have hit your usage limit. Try again in 90 min.","content":[]}}));
}
/// Mutant: a returning file at the same inode and length is not reread, so activity_state stays unknown and the sentence wins.
#[test] fn a_renamed_transcript_publishes_its_running_tool_again() {
    let f = Fixture::new();
    idle_host(&f.hosts);
    running_bash(&f);
    let mut c = Collector::new(vec![8;32],1000);
    assert_eq!(c.poll(&f.sessions, Some(&f.hosts), 8_000_200).agents[0].activity, "bash: Running operation");
    let away = f.dir.join("held.jsonl");
    fs::rename(&f.root, &away).unwrap();
    let gone = c.poll(&f.sessions, Some(&f.hosts), 8_000_400);
    assert!(gone.agents[0].activity.starts_with(USAGE_PREFIX), "{}", gone.agents[0].activity);
    assert!(!c.nodes["private-root"].tools.is_empty());
    fs::rename(&away, &f.root).unwrap();
    let back = c.poll(&f.sessions, Some(&f.hosts), 8_000_600);
    assert_eq!(back.agents[0].activity, "bash: Running operation");
    assert_eq!(back.agents[0].activity_state, "running");
}
/// Mutant: skip `forget` for a missing path. The rewrite keeps the cursor's old identity and length, so nothing is reread.
#[test] fn a_rewritten_transcript_with_the_same_cursor_identity_is_reread() {
    let f = Fixture::new();
    idle_host(&f.hosts);
    running_bash(&f);
    let mut c = Collector::new(vec![8;32],1000);
    assert_eq!(c.poll(&f.sessions, Some(&f.hosts), 8_000_200).agents[0].activity, "bash: Running operation");
    let identity = c.cursors[&f.root].stored_identity().unwrap();
    let bytes = fs::read(&f.root).unwrap();
    fs::remove_file(&f.root).unwrap();
    let gone = c.poll(&f.sessions, Some(&f.hosts), 8_000_400);
    assert!(gone.agents[0].activity.starts_with(USAGE_PREFIX), "{}", gone.agents[0].activity);
    assert!(c.cursors[&f.root].stored_identity().is_none());
    fs::write(&f.root, bytes).unwrap();
    c.cursors.get_mut(&f.root).unwrap().pretend_identity(identity);
    let back = c.poll(&f.sessions, Some(&f.hosts), 8_000_600);
    assert_eq!(back.agents[0].activity, "bash: Running operation");
    assert_eq!(back.agents[0].activity_state, "running");
}
/// Mutant: a 100% token_count overwrites a Turn capacity record, and the next under-100 count clears it.
#[test] fn a_full_token_window_does_not_replace_turn_capacity() {
    let f = Fixture::new();
    let now = chrono::Utc::now().timestamp_millis();
    let codex = f.dir.join("codex/sessions/2026/11/15"); fs::create_dir_all(&codex).unwrap();
    let path = codex.join("rollout-x.jsonl");
    let resets = now / 1000 + 3_600;
    let count = |percent: f64, at: i64| json!({"type":"event_msg","timestamp":at,"payload":{"type":"token_count","rate_limits":{"primary":{"used_percent":percent,"window_minutes":300,"resets_at":resets},"secondary":null,"rate_limit_reached_type":null}}});
    let lines = [
        json!({"type":"event_msg","timestamp":now-60_000,"payload":{"type":"error","message":"The model is currently at capacity due to high demand."}}),
        json!({"type":"event_msg","timestamp":now,"payload":{"type":"user_message","message":"Are you still there?"}}),
    ];
    fs::write(&path, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    let mut c = Collector::new(run_salt(),0).with_transcripts(source::Transcript::Codex, f.dir.join("codex/sessions"));
    let activity = |feed: &Feed| feed.agents.iter().find(|a| a.runtime == "Codex").unwrap().activity.clone();
    let shown = c.poll(&f.sessions, Some(&f.hosts), now);
    assert!(activity(&shown).starts_with(CAPACITY_PREFIX), "{}", activity(&shown));
    assert!(!serde_json::to_string(&shown).unwrap().contains("high demand"));
    assert!(!serde_json::to_string(&shown).unwrap().contains("Are you still there"));
    let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
    writeln!(file, "{}", count(100.0, now + 400)).unwrap();
    let full = c.poll(&f.sessions, Some(&f.hosts), now + 500);
    assert!(activity(&full).starts_with(CAPACITY_PREFIX), "{}", activity(&full));
    let limit = c.nodes.values().find(|n| n.public.runtime == "Codex").unwrap().limit.unwrap();
    assert_eq!(limit.stop, Stop::Capacity);
    assert_eq!(limit.source, LimitSource::Turn);
    writeln!(file, "{}", count(40.0, now + 600)).unwrap();
    let under = activity(&c.poll(&f.sessions, Some(&f.hosts), now + 700));
    assert!(under.starts_with(CAPACITY_PREFIX), "{under}");
    writeln!(file, "{}", json!({"type":"event_msg","timestamp":now+800,"payload":{"type":"task_complete","turn_id":"t1","last_agent_message":"Back to work."}})).unwrap();
    let lifted = activity(&c.poll(&f.sessions, Some(&f.hosts), now + 1000));
    assert!(!lifted.starts_with(CAPACITY_PREFIX), "{lifted}");
    assert!(c.nodes.values().filter(|n| n.public.runtime == "Codex").all(|n| n.limit.is_none()));
}
#[test] fn agent_replies_are_public_by_default() {
    let mut c = Collector::new(vec![7;32],1000); c.ensure("private-root","private-root",None,"Root",2000);
    c.event("private-root",&message("assistant","",json!([{"type":"text","text":"The hive page is rebuilt and the checks passed"}]),1004),2000);
    assert_eq!(c.interactions.len(), 1, "agent replies are public by default");
    assert!(c.interactions[0].text.contains("The hive page is rebuilt and the checks passed"), "{}", c.interactions[0].text);
    c.event("private-root",&message("user","user",json!([{"type":"text","text":"a person wrote this and it must stay off the page"}]),1005),2000);
    assert_eq!(c.interactions.len(), 1, "a person's own message stays unpublished");
}
#[test] fn a_key_crossing_the_reply_bound_is_withheld_whole() {
    let mut c = collector();
    let key = "ghp_FAKE0123456789abcdefFAKE0123456789";
    let reply = format!("{} {key} end", "x".repeat(3990));
    c.event("private-root",&message("assistant","",json!([{"type":"text","text":reply}]),1004),2000);
    let text = &c.interactions[0].text;
    assert!(!text.contains("ghp_"), "{text}");
    // The bound falls inside the marker, so the reply ends before it.
    assert_eq!(text, &"x".repeat(3990));
}
#[test] fn replies_are_public_by_default_and_hold_turns_them_off() {
    let reply = "Your email to someone@example.net is in Drafts; key sk-ant-api03-FAKEplantedKEY0123456789 rotated";
    let mut c = Collector::new(vec![7;32],1000); c.ensure("private-root","private-root",None,"Root",2000);
    c.event("private-root",&message("assistant","",json!([{"type":"text","text":reply}]),1004),2000);
    assert_eq!(c.interactions.len(),1, "replies are public by default");
    let text = &c.interactions[0].text;
    assert_eq!(text, &format!("Your email to {} is in Drafts; key {} rotated", crate::privacy::EMAIL, crate::privacy::SECRET));
    let mut held = Collector::new(vec![7;32],1000).with_replies(false); held.ensure("private-root","private-root",None,"Root",2000);
    held.event("private-root",&message("assistant","",json!([{"type":"text","text":reply}]),1004),2000);
    assert!(held.interactions.is_empty(), "--hold-replies keeps reply text off the feed");
}
#[test] fn idle_sentences_and_the_universe_title_withhold_a_planted_key_and_email() {
    let key = "sk-ant-api03-FAKEplantedKEY0123456789";
    let mail = "someone@example.net";
    let at = 1_793_000_000_000i64;
    let mut c = Collector::new(vec![7;32],1000);
    c.ensure("private-root","private-root",None,&format!("worker {key} {mail}"),at);
    let mut failed = message("assistant","",json!([]),at);
    failed["message"]["stopReason"] = json!("error");
    failed["message"]["errorMessage"] = json!(format!("You have hit your usage limit. Try again in 90 min. {key} {mail}"));
    c.event("private-root",&failed,at);
    let feed = c.poll(Path::new("/nonexistent-hive-sessions"),None,at + 1000);
    let output = serde_json::to_string(&feed).unwrap();
    assert!(!output.contains(key) && !output.contains(mail), "{output}");
    let agent = feed.agents.iter().find(|a| a.id == c.id("private-root")).unwrap();
    assert!(agent.activity.starts_with(USAGE_PREFIX), "{}", agent.activity);
    assert!(agent.activity.contains(crate::privacy::SECRET), "{}", agent.activity);
    let raw = stop_sentence(c.nodes["private-root"].limit.as_ref().unwrap());
    assert_ne!(screened_sentence(c.nodes["private-root"].limit.as_ref().unwrap(), PathMutant::None), raw);
    assert_eq!(screened_sentence(c.nodes["private-root"].limit.as_ref().unwrap(), PathMutant::SentenceSkip), raw);
    let title = universe_title(&format!("worker {key}"), "idle", &format!("{raw} {mail}"), PathMutant::None);
    assert!(!title.contains(key) && !title.contains(mail), "{title}");
    let leaked = universe_title(&format!("worker {key}"), "idle", &format!("{raw} {mail}"), PathMutant::UniverseSkip);
    assert!(leaked.contains(key) && leaked.contains(mail), "{leaked}");
    assert_ne!(title, leaked);
}
