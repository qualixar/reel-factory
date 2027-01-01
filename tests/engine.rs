use live_editor::{compile, cutout, engine::*, media, model::*};
use std::path::Path;

fn words(list: &[(&str, f64, f64)]) -> Vec<Word> {
    list.iter().map(|(w, s, e)| Word { w: w.to_string(), s: *s, e: *e }).collect()
}

fn project(dir: &Path) -> Engine {
    let mut e = Engine::create(dir, Project::default()).unwrap();
    e.media.push(Media {
        name: "take1".into(), file: "take1.mp4".into(), dur: 10.0, width: 1920, height: 1080, has_audio: true, strip: 20, strip_step: 0.5, peaks: vec![], cutout: None, made: String::new(),
        words: words(&[("every", 1.0, 1.3), ("prompt", 1.3, 1.9), ("every", 5.0, 5.2), ("real", 5.2, 5.5), ("clip", 5.5, 5.9), ("you", 5.9, 6.1)]),
    });
    e.save_media().unwrap();
    e
}

fn go(e: &mut Engine, who: &str, text: &str) -> Result<Vec<Event>, String> {
    e.submit(who, "", parse_ops(text)?)
}

const TITLE: &str = r#"{"do":"add","id":"t1","track":"graphics","start":0,"dur":2,"fx":"title-rise","text":"Hello <b>"}"#;

#[test]
fn edits_survive_a_restart_and_rebuild_the_same_state() {
    let d = tempfile::tempdir().unwrap();
    let mut e = project(d.path());
    go(&mut e, "claude", TITLE).unwrap();
    go(&mut e, "claude", r#"{"do":"set","id":"t1","dur":3,"params":{"y":400}}"#).unwrap();
    let again = Engine::open(d.path()).unwrap();
    assert_eq!(again.state, e.state);
    assert_eq!(again.state.clips["t1"].dur, 3.0);
    assert_eq!(again.state.duration(), 3.0);
}

#[test]
fn one_bad_edit_keeps_the_whole_batch_out() {
    let d = tempfile::tempdir().unwrap();
    let mut e = project(d.path());
    let bad = format!("{TITLE}\n{}", r#"{"do":"add","id":"t2","track":"graphics","start":0,"dur":2,"fx":"nope","text":"x"}"#);
    let err = go(&mut e, "claude", &bad).unwrap_err();
    assert!(err.contains("edit 2") && err.contains("title-rise") && err.contains("Nothing was changed"), "{err}");
    assert!(e.state.clips.is_empty() && e.events.is_empty());
    assert!(Engine::open(d.path()).unwrap().events.is_empty());
}

#[test]
fn bad_edits_are_named_plainly() {
    let d = tempfile::tempdir().unwrap();
    let mut e = project(d.path());
    for (edit, want) in [
        (r#"{"do":"add","id":"a","track":"graphics","start":0,"dur":2,"fx":"pill","text":"x","colour":"red"}"#, "no field \"colour\""),
        (r#"{"do":"add","id":"A b","track":"graphics","start":0,"dur":2,"fx":"pill","text":"x"}"#, "bad id"),
        (r#"{"do":"add","id":"a","track":"graphics","start":-1,"dur":2,"fx":"pill","text":"x"}"#, "negative"),
        (r#"{"do":"add","id":"a","track":"graphics","start":599,"dur":2,"fx":"pill","text":"x"}"#, "limit"),
        (r#"{"do":"add","id":"a","track":"graphics","start":0,"dur":2,"fx":"pill"}"#, "needs text"),
        (r#"{"do":"add","id":"a","track":"graphics","start":0,"dur":2,"fx":"caption-pop","text":"x"}"#, "for this track"),
        (r#"{"do":"add","id":"a","track":"graphics","start":0,"dur":2,"fx":"block:../../etc","text":"x"}"#, "no effect"),
        (r#"{"do":"add","id":"a","track":"video","start":0,"dur":2,"src":"take9"}"#, "Sources: take1"),
        (r#"{"do":"add","id":"a","track":"video","start":0,"dur":5,"in":7,"src":"take1"}"#, "10.00s long"),
        (r#"{"do":"add","id":"a","track":"sound","start":0,"dur":1}"#, "needs src"),
        (r#"{"do":"fly"}"#, "must be add"),
        ("{oops", "line 1"),
    ] {
        let err = go(&mut e, "claude", edit).unwrap_err();
        assert!(err.contains(want), "{edit}\n  gave: {err}\n  want: {want}");
    }
    assert!(go(&mut e, "../x", TITLE).is_err());
}

#[test]
fn agents_keep_to_their_own_clips_but_the_person_can_change_any() {
    let d = tempfile::tempdir().unwrap();
    let mut e = project(d.path());
    go(&mut e, "claude", TITLE).unwrap();
    assert!(go(&mut e, "codex", r#"{"do":"remove","id":"t1"}"#).unwrap_err().contains("belongs to claude"));
    go(&mut e, HUMAN, r#"{"do":"set","id":"t1","start":1}"#).unwrap();
    assert_eq!(e.state.clips["t1"].start, 1.0);
    assert_eq!(e.state.clips["t1"].by, "claude");
}

#[test]
fn undo_takes_back_your_own_last_edit_only() {
    let d = tempfile::tempdir().unwrap();
    let mut e = project(d.path());
    go(&mut e, "claude", TITLE).unwrap();
    go(&mut e, "codex", r#"{"do":"add","id":"s1","track":"sound","start":0,"dur":0.4,"src":"whoosh"}"#).unwrap();
    go(&mut e, "claude", r#"{"do":"set","id":"t1","text":"Changed"}"#).unwrap();
    go(&mut e, "claude", r#"{"do":"undo"}"#).unwrap();
    assert_eq!(e.state.clips["t1"].text, "Hello <b>");
    go(&mut e, "claude", r#"{"do":"undo"}"#).unwrap();
    assert!(!e.state.clips.contains_key("t1") && e.state.clips.contains_key("s1"));
    assert!(go(&mut e, "claude", r#"{"do":"undo"}"#).is_err());
    let codex_edit = e.events[1].seq;
    assert!(go(&mut e, "claude", &format!(r#"{{"do":"undo","seq":{codex_edit}}}"#)).is_err());
    go(&mut e, HUMAN, &format!(r#"{{"do":"undo","seq":{codex_edit}}}"#)).unwrap();
    assert!(e.state.clips.is_empty());
    assert_eq!(Engine::open(d.path()).unwrap().state, e.state);
}

#[test]
fn captions_follow_the_cuts() {
    let d = tempfile::tempdir().unwrap();
    let mut e = project(d.path());
    assert!(go(&mut e, "claude", r#"{"do":"captions","src":"take1"}"#).unwrap_err().contains("video track first"));
    go(&mut e, "claude", "{\"do\":\"add\",\"id\":\"v1\",\"track\":\"video\",\"start\":0,\"dur\":1,\"in\":1,\"src\":\"take1\"}\n{\"do\":\"add\",\"id\":\"v2\",\"track\":\"video\",\"start\":1,\"dur\":2,\"in\":4.8,\"src\":\"take1\"}").unwrap();
    go(&mut e, "claude", r#"{"do":"captions","src":"take1"}"#).unwrap();
    let c = &e.state.clips;
    assert_eq!((c["cap-1"].text.as_str(), c["cap-1"].start), ("every prompt", 0.0));
    assert_eq!((c["cap-2"].text.as_str(), c["cap-2"].start), ("every real", 1.2), "four words share out two and two");
    assert_eq!(c["cap-2"].params["words"][1], serde_json::json!(["real", 0.2, 0.5]));
    assert_eq!(c["cap-3"].text, "clip you");
    assert!(c["cap-1"].end() <= 1.0 && c["cap-2"].end() <= c["cap-3"].start + 1e-9);
}

#[test]
fn a_custom_scene_waits_then_lands_and_is_checked() {
    let d = tempfile::tempdir().unwrap();
    let mut e = project(d.path());
    go(&mut e, "claude", r#"{"do":"add","id":"hero","track":"graphics","start":0,"dur":2,"fx":"custom"}"#).unwrap();
    assert!(!compile::index_html(&e.state, &e.media).contains("scenes/hero.html"));
    let scene = |html: &str| serde_json::json!({"do":"scene","id":"hero","html":html}).to_string();
    assert!(go(&mut e, "claude", &scene("<div>hi</div>")).unwrap_err().contains("<template>"));
    let good = "<template><div id=\"root\" data-composition-id=\"hero\"></div><script>window.__timelines[\"hero\"]=gsap.timeline({paused:true})</script></template>";
    assert!(go(&mut e, "claude", &scene(&good.replace("gsap.", "Math.random();gsap."))).unwrap_err().contains("Math.random"));
    go(&mut e, "claude", &scene(good)).unwrap();
    compile::write(d.path(), &e.state, &e.media).unwrap();
    assert!(compile::index_html(&e.state, &e.media).contains("data-composition-src=\"scenes/hero.html\""));
    assert!(d.path().join("scenes/hero.html").exists());
}

#[test]
fn the_film_page_escapes_text_and_ignores_unsafe_settings() {
    let d = tempfile::tempdir().unwrap();
    let mut e = project(d.path());
    go(&mut e, "claude", TITLE).unwrap();
    go(&mut e, "claude", r##"{"do":"set","id":"t1","params":{"color":"red;}</style><script>","y":"1;x","size":99999,"align":"left"}}"##).unwrap();
    go(&mut e, "claude", r#"{"do":"add","id":"v1","track":"video","start":0,"dur":2,"in":1.5,"src":"take1","params":{"zoom":1.2}}"#).unwrap();
    let html = compile::index_html(&e.state, &e.media);
    assert!(html.contains("&lt;b&gt;") && !html.contains("</style><script>\""));
    assert!(html.contains("--size:600px;--a:left;") && !html.contains("--c:"));
    assert!(html.contains("data-media-start=\"1.5\" src=\"media/take1.mp4\" muted playsinline"));
    assert!(html.contains("<audio id=\"v1-sound\"") && html.contains("data-duration=\"2\" data-width=\"1080\""));
}

#[test]
fn a_crash_mid_write_loses_only_the_torn_line() {
    use std::io::Write;
    let d = tempfile::tempdir().unwrap();
    let mut e = project(d.path());
    go(&mut e, "claude", TITLE).unwrap();
    let log = d.path().join("edits.jsonl");
    std::fs::OpenOptions::new().append(true).open(&log).unwrap().write_all(b"{\"seq\":2,\"t\":1,\"ag").unwrap();
    let mut again = Engine::open(d.path()).unwrap();
    assert_eq!(again.events.len(), 1);
    go(&mut again, "claude", r#"{"do":"set","id":"t1","dur":1}"#).unwrap();
    assert_eq!(Engine::open(d.path()).unwrap().events.len(), 2);
    std::fs::write(&log, "broken\n{}\n").unwrap();
    assert!(Engine::open(d.path()).err().unwrap().contains("line 1"));
}

#[test]
fn words_land_on_the_sound() {
    let text = r#"{"transcription":[{"tokens":[{"text":"[_BEG_]","t_dtw":-1},{"text":" Var","t_dtw":94},{"text":"un","t_dtw":104},{"text":" builds","t_dtw":215},{"text":" it","t_dtw":250}]}]}"#;
    let heard = media::parse_whisper(text).unwrap();
    assert_eq!(heard, [("Varun".to_string(), 0.94), ("builds".to_string(), 2.15), ("it".to_string(), 2.5)]);
    let mut loud = vec![0.01f32; 100];
    loud[25..40].fill(0.8);
    loud[50..70].fill(0.5);
    let w = media::place(&heard, &loud);
    assert_eq!((w[0].s, w[0].e), (1.0, 1.6), "starts with the sound and stops with it");
    assert_eq!((w[1].s, w[1].e), (2.0, 2.5), "stops where the next word starts");
    assert_eq!((w[2].s, w[2].e), (2.5, 2.8));
    assert_eq!(media::dtw_preset("/m/ggml-large-v3-turbo-q5_0.bin"), "large.v3.turbo");
}

#[test]
fn two_words_never_share_a_start_and_breaths_are_left_out() {
    let mut loud = vec![0.01f32; 100];
    for r in [10..15, 30..32, 50..54, 55..70] {
        loud[r].fill(0.6);
    }
    let heard = [("hey", 0.42), ("testing", 2.18), ("a", 2.36)].map(|(w, t)| (w.to_string(), t));
    let w = media::place(&heard, &loud);
    assert_eq!((w[0].s, w[0].e), (0.4, 0.6), "the breath at 1.2 s is not part of hey");
    assert_eq!((w[1].s, w[2].s), (2.0, 2.2));
}

#[test]
fn the_speaker_box_is_tight_and_faces_are_read() {
    let mut mask = vec![0u8; 100 * 100];
    for y in 30..100 { for x in 20..60 { mask[y * 100 + x] = 255; } }
    mask[5] = 40; // a faint speck is not the speaker
    let (x, y, w, h) = cutout::bounds(&mask, (100, 100)).unwrap();
    assert!((x - 0.18).abs() < 0.001 && (y - 0.27).abs() < 0.001 && (w - 0.44).abs() < 0.001 && (h - 0.73).abs() < 0.001, "{x} {y} {w} {h}");
    assert!(cutout::bounds(&[0u8; 10_000], (100, 100)).is_none());
    assert_eq!(cutout::faces("warning\nface 1.5 0.4 0.2 0.1 0.2\nface bad\n"), vec![[1.5, 0.4, 0.2, 0.1, 0.2]]);
}

#[test]
fn the_factory_needs_a_cutout_and_puts_every_part_on_the_page() {
    let d = tempfile::tempdir().unwrap();
    let mut e = project(d.path());
    let set = r#"{"do":"add","id":"set","track":"graphics","fx":"factory","text":"Brand </script>","start":0,"dur":5}"#;
    assert!(go(&mut e, "claude", set).unwrap_err().contains("reel cutout"));
    e.media[0].cutout = Some(Cutout { file: "take1-cutout.webm".into(), x: 0.25, y: 0.5, w: 0.5, h: 0.5, faces: vec![[1.0, 0.45, 0.5, 0.1, 0.2]], depth: String::new() });
    go(&mut e, "claude", r#"{"do":"add","id":"v1","track":"video","src":"take1","start":0,"dur":4}"#).unwrap();
    go(&mut e, "claude", set).unwrap();
    go(&mut e, "claude", r#"{"do":"add","id":"p","track":"graphics","fx":"factory-prompt","text":"make it","start":1,"dur":1}"#).unwrap();
    assert!(go(&mut e, "claude", r#"{"do":"add","track":"graphics","fx":"factory-mac","text":"nope","start":1,"dur":1}"#).unwrap_err().contains("video source"));
    let html = compile::index_html(&e.state, &e.media);
    let data = html.split("id=\"set-data\">").nth(1).unwrap().split("</script>").next().unwrap();
    let v: serde_json::Value = serde_json::from_str(data).unwrap();
    assert_eq!(v["brand"], "Brand </script>");
    assert_eq!(v["cuts"][0]["cut"], "v1-cutout");
    // A 16:9 source fills a 9:16 frame by height, so the face at the middle stays at the middle.
    assert!((v["cuts"][0]["face"].as_f64().unwrap() - 0.5).abs() < 0.001, "{v}");
    assert_eq!(v["beats"].as_array().unwrap().len(), 2);
    assert!(!html.contains("data-fx=\"factory"), "beats are drawn by the set, not as plain graphics");
}

#[test]
fn a_picture_is_a_file_name_never_a_path() {
    let d = tempfile::tempdir().unwrap();
    let mut e = project(d.path());
    let add = |name: &str| format!(r#"{{"do":"add","track":"graphics","fx":"picture","text":"{name}","start":0,"dur":1}}"#);
    for bad in ["../secret.png", "a/b.png", ".hidden.png", "notes.txt"] {
        assert!(go(&mut e, "claude", &add(bad)).unwrap_err().contains("images folder"), "{bad}");
    }
    go(&mut e, "claude", &add("My photo.JPG")).unwrap();
}

const TAKE: &str = r#"{"do":"add","id":"v1","track":"video","start":0,"dur":6,"in":1,"src":"take1"}"#;

#[test]
fn graphics_and_sounds_stay_on_their_word_when_the_cut_changes() {
    let d = tempfile::tempdir().unwrap();
    let mut e = project(d.path());
    go(&mut e, "antigravity", TAKE).unwrap();
    // "real" is said at 5.2 s of the source, so 4.2 s into the film.
    go(&mut e, "claude", r#"{"do":"add","id":"g","track":"graphics","start":4.2,"dur":1,"fx":"pill","text":"real"}"#).unwrap();
    go(&mut e, "codex", r#"{"do":"add","id":"m","track":"music","start":0,"dur":6.5,"src":"take1"}"#).unwrap();
    go(&mut e, "codex", r#"{"do":"add","id":"last","track":"sound","start":6.2,"dur":0.4,"src":"ding"}"#).unwrap();
    // Cut out the silence in the middle.
    go(&mut e, "antigravity", "{\"do\":\"set\",\"id\":\"v1\",\"dur\":1}\n{\"do\":\"add\",\"id\":\"v2\",\"track\":\"video\",\"start\":1,\"dur\":2,\"in\":5,\"src\":\"take1\"}").unwrap();
    let c = &e.state.clips;
    assert_eq!(c["g"].start, 1.2, "still on the word real");
    assert_eq!((c["m"].start, c["m"].dur), (0.0, 3.5), "music still covers the film, with its half second more");
    assert_eq!(c["last"].start, 3.2, "still just after the end");
    // Cut the word itself out: the graphic is parked, not left over the wrong words.
    go(&mut e, "antigravity", r#"{"do":"remove","id":"v2"}"#).unwrap();
    assert!(!e.state.clips.contains_key("g") && e.state.parked.contains_key("g"));
    go(&mut e, "antigravity", r#"{"do":"undo"}"#).unwrap();
    assert_eq!(e.state.clips["g"].start, 1.2);
    assert_eq!(Engine::open(d.path()).unwrap().state, e.state, "a restart gives the same film");
}

#[test]
fn a_moment_used_twice_keeps_each_graphic_on_its_own_copy() {
    let d = tempfile::tempdir().unwrap();
    let mut e = project(d.path());
    go(&mut e, "you", "{\"do\":\"add\",\"id\":\"a\",\"track\":\"video\",\"start\":0,\"dur\":2,\"in\":1,\"src\":\"take1\"}\n{\"do\":\"add\",\"id\":\"b\",\"track\":\"video\",\"start\":2,\"dur\":2,\"in\":1,\"src\":\"take1\"}").unwrap();
    go(&mut e, "claude", "{\"do\":\"add\",\"id\":\"ga\",\"track\":\"graphics\",\"start\":0.5,\"dur\":1,\"fx\":\"pill\",\"text\":\"a\"}\n{\"do\":\"add\",\"id\":\"gb\",\"track\":\"graphics\",\"start\":2.5,\"dur\":1,\"fx\":\"pill\",\"text\":\"b\"}").unwrap();
    go(&mut e, "you", r#"{"do":"set","id":"b","start":3}"#).unwrap();
    assert_eq!((e.state.clips["ga"].start, e.state.clips["gb"].start), (0.5, 3.5));
}

#[test]
fn times_are_read_from_the_cut_the_agent_was_shown() {
    let d = tempfile::tempdir().unwrap();
    let mut e = project(d.path());
    let seen = go(&mut e, "reel", TAKE).unwrap().last().unwrap().seq;
    go(&mut e, "you", r#"{"do":"set","id":"v1","in":3,"dur":4}"#).unwrap();
    let ops = parse_ops(r#"{"do":"add","id":"g","track":"graphics","start":4.2,"dur":1,"fx":"pill","text":"real"}"#).unwrap();
    e.submit_with(&Grant { agent: "claude", role: "graphics", lead: false, tracks: Some(&[Track::Graphics]), seen: Some(seen) }, ops).unwrap();
    assert_eq!(e.state.clips["g"].start, 2.2, "4.2 in the old cut is the word at 5.2, now at 2.2");
}

#[test]
fn an_agent_keeps_to_its_part_and_leaves_what_the_person_changed() {
    let d = tempfile::tempdir().unwrap();
    let mut e = project(d.path());
    go(&mut e, "reel", TAKE).unwrap();
    let send = |e: &mut Engine, tracks: &[Track], lead: bool, text: &str| e.submit_with(&Grant { agent: "antigravity", role: "cuts", lead, tracks: Some(tracks), seen: None }, parse_ops(text).unwrap());
    let cuts = [Track::Video, Track::Captions];
    assert!(send(&mut e, &cuts, false, TITLE).unwrap_err().contains("graphics is not your part"));
    send(&mut e, &cuts, false, r#"{"do":"set","id":"v1","dur":5}"#).unwrap();
    go(&mut e, "you", r#"{"do":"set","id":"v1","dur":4}"#).unwrap();
    assert!(send(&mut e, &cuts, false, r#"{"do":"set","id":"v1","dur":6}"#).unwrap_err().contains("changed v1 themselves"));
    send(&mut e, &cuts, true, r#"{"do":"set","id":"v1","dur":6}"#).unwrap();
}

#[test]
fn captions_are_written_again_after_a_cut_and_edited_ones_stay() {
    let d = tempfile::tempdir().unwrap();
    let mut e = project(d.path());
    go(&mut e, "reel", TAKE).unwrap();
    go(&mut e, "reel", r#"{"do":"captions","src":"take1","fx":"caption-clean"}"#).unwrap();
    assert_eq!((e.state.clips["cap-1"].text.as_str(), e.state.clips["cap-2"].start), ("every prompt", 4.0));
    go(&mut e, "you", r#"{"do":"set","id":"cap-1","text":"Every prompt"}"#).unwrap();
    go(&mut e, "antigravity", r#"{"do":"captions","src":"take1","fx":"caption-box"}"#).unwrap();
    assert_eq!(e.state.clips["cap-1"].text, "Every prompt");
    go(&mut e, "you", r#"{"do":"set","id":"v1","in":5,"dur":2}"#).unwrap();
    let left: Vec<_> = e.state.clips.values().filter(|c| c.track == Track::Captions).map(|c| (c.text.as_str(), c.start, c.fx.as_str())).collect();
    assert_eq!(left, [("every real", 0.0, "caption-box"), ("clip you", 0.5, "caption-box")]);
    assert_eq!(Engine::open(d.path()).unwrap().state, e.state);
}

#[test]
fn a_batch_is_one_line_and_damage_is_never_an_empty_film() {
    use std::io::Write;
    let d = tempfile::tempdir().unwrap();
    let mut e = project(d.path());
    go(&mut e, "claude", TITLE).unwrap();
    go(&mut e, "claude", "{\"do\":\"set\",\"id\":\"t1\",\"dur\":3}\n{\"do\":\"set\",\"id\":\"t1\",\"start\":1}").unwrap();
    let log = d.path().join("edits.jsonl");
    let text = std::fs::read_to_string(&log).unwrap();
    assert_eq!(text.lines().count(), 2);
    // A crash halfway through the batch, in the middle of a letter.
    let whole = text.lines().next().unwrap().len() + 1;
    let mut torn = text.as_bytes()[..whole + 40].to_vec();
    torn.extend([0xE2, 0x82]);
    std::fs::File::create(&log).unwrap().write_all(&torn).unwrap();
    assert_eq!(Engine::look(d.path()).unwrap().events.len(), 1);
    assert_eq!(std::fs::read(&log).unwrap(), torn, "looking changes nothing");
    assert_eq!(Engine::open(d.path()).unwrap().state.clips["t1"].dur, 2.0);
    assert_eq!(std::fs::read(&log).unwrap().len(), whole);
    std::fs::write(&log, [0xFF, 0xFE, b'\n']).unwrap();
    assert!(Engine::open(d.path()).err().unwrap().contains("damaged"));
    let held = lock(d.path()).unwrap();
    assert!(lock(d.path()).unwrap_err().contains("already open"));
    drop(held);
    lock(d.path()).unwrap();
}

#[test]
fn the_first_cut_drops_the_silence_at_both_ends() {
    let d = tempfile::tempdir().unwrap();
    let e = project(d.path());
    let Some(Op::Add { clip }) = live_editor::hold::first_cut("make an ad", &e.media) else { panic!("no cut") };
    assert_eq!((clip.src.as_str(), clip.from, clip.dur), ("take1", 0.75, 5.7));
}

#[test]
fn a_false_start_is_left_out_but_a_short_hello_is_kept() {
    let d = tempfile::tempdir().unwrap();
    let mut e = project(d.path());
    let start = |e: &Engine| { let Some(Op::Add { clip }) = live_editor::hold::first_cut("", &e.media) else { panic!() }; clip.from };
    e.media[0].words = words(&[("hey", 1.0, 1.3), ("this", 2.5, 2.7), ("is", 2.7, 2.8), ("a", 2.8, 2.9), ("real", 2.9, 3.2), ("test", 3.2, 3.5)]);
    assert_eq!(start(&e), 2.25);
    e.media[0].words[1].s = 1.6;
    assert_eq!(start(&e), 0.75);
}

#[test]
fn captions_that_already_fit_are_not_written_twice() {
    let d = tempfile::tempdir().unwrap();
    let mut e = project(d.path());
    let n = go(&mut e, "reel", &format!("{TAKE}\n{}", r#"{"do":"captions","src":"take1"}"#)).unwrap().len();
    assert_eq!(n, 1 + e.state.clips.values().filter(|c| c.track == Track::Captions).count());
}

#[test]
fn footage_added_at_the_end_does_not_push_what_was_planned_there() {
    let d = tempfile::tempdir().unwrap();
    let mut e = project(d.path());
    go(&mut e, "reel", r#"{"do":"add","id":"v1","track":"video","start":0,"dur":4,"in":1,"src":"take1"}"#).unwrap();
    go(&mut e, "claude", "{\"do\":\"add\",\"id\":\"show\",\"track\":\"graphics\",\"start\":4.2,\"dur\":1,\"fx\":\"pill\",\"text\":\"proof\"}\n{\"do\":\"add\",\"id\":\"wide\",\"track\":\"graphics\",\"start\":0,\"dur\":8,\"fx\":\"pill\",\"text\":\"set\"}").unwrap();
    go(&mut e, "antigravity", r#"{"do":"add","id":"v2","track":"video","start":4,"dur":4,"in":2,"src":"take1","params":{"mute":true}}"#).unwrap();
    assert_eq!((e.state.clips["show"].start, e.state.clips["wide"].dur), (4.2, 8.0));
    go(&mut e, "you", "{\"do\":\"set\",\"id\":\"v1\",\"dur\":3}\n{\"do\":\"set\",\"id\":\"v2\",\"start\":3}").unwrap();
    assert_eq!(Engine::open(d.path()).unwrap().state, e.state);
}

#[test]
fn silent_footage_gets_no_captions() {
    let d = tempfile::tempdir().unwrap();
    let mut e = project(d.path());
    go(&mut e, "reel", "{\"do\":\"add\",\"id\":\"v1\",\"track\":\"video\",\"start\":0,\"dur\":1,\"in\":1,\"src\":\"take1\"}\n{\"do\":\"add\",\"id\":\"v2\",\"track\":\"video\",\"start\":1,\"dur\":1,\"in\":1,\"src\":\"take1\",\"params\":{\"mute\":true}}\n{\"do\":\"captions\",\"src\":\"take1\"}").unwrap();
    assert_eq!(e.state.clips.values().filter(|c| c.track == Track::Captions).count(), 1);
}

#[test]
fn transparent_3d_plate_layers_on_graphics_and_checks_its_source() {
    let d = tempfile::tempdir().unwrap();
    let mut e = project(d.path());
    e.media.push(Media {
        name: "cup3d".into(), file: "cup3d.webm".into(), dur: 3.0, width: 1080, height: 1920,
        has_audio: false, strip: 6, strip_step: 0.5, peaks: vec![], words: vec![], cutout: None, made: String::new() });
    e.save_media().unwrap();
    assert!(go(&mut e, "claude", r#"{"do":"add","id":"p0","track":"graphics","start":0,"dur":2,"fx":"plate","text":"missing"}"#).unwrap_err().contains("plate text"));
    go(&mut e, "reel", r#"{"do":"add","id":"v1","track":"video","start":0,"dur":4,"in":0,"src":"take1"}"#).unwrap();
    go(&mut e, "claude", r#"{"do":"add","id":"p1","track":"graphics","start":0.5,"dur":2.0,"fx":"plate","text":"cup3d","params":{"y":220,"size":800,"in":0.2}}"#).unwrap();
    let html = compile::index_html(&e.state, &e.media);
    assert!(html.contains("id=\"p1-plate\"") && html.contains("src=\"media/cup3d.webm\"") && html.contains("data-media-start=\"0.2\""), "{html}");
    assert!(live_editor::check::problems(&e.state, &e.media).is_empty());
}
