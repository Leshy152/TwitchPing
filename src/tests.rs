use super::*;
#[test]
fn channels() {
    for s in [
        "#Foo",
        "\u{feff} Foo ",
        "https://www.twitch.tv/Foo/?x",
        "m.twitch.tv/foo",
    ] {
        assert_eq!(channel(s).unwrap(), "foo")
    }
    for s in [
        "a b",
        "https://example.org/foo",
        "foo/videos",
        "foo\r\nPASS test",
        "",
    ] {
        assert!(channel(s).is_err())
    }
}
#[test]
fn gate_modes() {
    for passive in [true, false] {
        let mut s = defaults();
        s["seconds"] = json!(10);
        if !passive {
            s["mode"] = json!("Не чаще интервала")
        }
        let mut g = Gate::default();
        assert!(g.accept(0., &s));
        assert!(!g.accept(9., &s));
        assert_eq!(g.accept(10., &s), !passive);
        assert!(g.accept(21., &s))
    }
}
#[test]
fn parse_irc() {
    let Some(Line::Message {
        name,
        text,
        login,
        id,
    }) = irc::parse(
        "@display-name=Имя;id=123 :foo!a@b PRIVMSG #bar :a :b",
        "bar",
    )
    else {
        panic!()
    };
    assert_eq!(
        (name.as_str(), text.as_str(), login.as_str(), id.as_str()),
        ("Имя", "a :b", "foo", "123")
    );
    assert!(matches!(
        irc::parse("PING :tmi.twitch.tv", "bar"),
        Some(Line::Ping(_))
    ));
    assert!(
        matches!(irc::parse("@target-msg-id=23 :tmi CLEARMSG #bar :bad","bar"),Some(Line::Delete(x)) if x=="23")
    );
    assert!(
        matches!(irc::parse(":tmi CLEARCHAT #bar :foo","bar"),Some(Line::Clear(Some(x))) if x=="foo")
    );
}
#[test]
fn chat_queue() {
    let mut c = Chat::default();
    let mut s = defaults()["overlay"].clone();
    s["count"] = json!(1);
    s["overflow"] = json!("Очередь");
    s["queue_limit"] = json!(2);
    for name in ["a", "b", "c", "d"] {
        c.add(&s, 0., name, "user", "1", "Nick", name)
    }
    assert_eq!(c.view(&s)["dropped"], 1);
    c.advance(&s, 11.);
    assert_eq!(c.view(&s)["messages"][0]["text"], "c");
    c.remove("d", Some("1"), None);
    c.remove("c", None, Some("UsEr"));
    c.advance(&s, 12.);
    assert!(!c.busy())
}
#[test]
fn five_samples_are_staggered_and_respect_capacity() {
    let mut c = Chat::default();
    let mut s = defaults()["overlay"].clone();
    s["speed"] = json!(700);
    c.start_test(&s, 0., "Demo".into());
    for i in 0..5 {
        let t = i as f64 * 0.8;
        assert!(c.advance(&s, t));
        assert!(!c.advance(&s, t + 0.4));
        let view = c.view(&s);
        let list = view["messages"].as_array().unwrap();
        assert_eq!(list.len(), (i + 1).min(3));
        assert_eq!(list.last().unwrap()["id"], i + 1);
        assert_eq!(list.last().unwrap()["text"], s["sample_text"]);
    }
    assert!(!c.advance(&s, 4.1));
    assert!(c.advance(&s, 14.));
    assert!(!c.busy());
}
#[test]
fn test_queue_restart_and_clear() {
    let mut c = Chat::default();
    let mut s = defaults()["overlay"].clone();
    s["count"] = json!(1);
    s["overflow"] = json!("Очередь");
    c.add(&s, 0., "channel", "nick", "id", "Nick", "live");
    c.start_test(&s, 0., "Demo".into());
    for i in 0..5 {
        c.advance(&s, i as f64);
    }
    assert_eq!(c.view(&s)["queued"], 5);
    c.start_test(&s, 5., "Again".into());
    c.advance(&s, 5.);
    assert_eq!(c.view(&s)["queued"], 1);
    assert_eq!(c.view(&s)["messages"][0]["text"], "live");
    c.advance(&s, 10.);
    assert_eq!(c.view(&s)["messages"][0]["user"], "Again");
    c.clear();
    c.advance(&s, 11.);
    assert!(!c.busy());
    assert_eq!(c.view(&s)["queued"], 0);
}
#[test]
fn preview_only_samples_stay_local() {
    let mut c = Chat::default();
    let mut s = defaults()["overlay"].clone();
    s["enabled"] = json!(false);
    c.start_test(&s, 0., "Local".into());
    c.advance(&s, 0.);
    assert_eq!(c.view(&s)["messages"][0]["user"], "Local");
    s["enabled"] = json!(true);
    c.advance(&s, 1.);
    assert!(!c.busy());
    assert_eq!(c.view(&s)["messages"], json!([]));
}
#[test]
fn age_and_resize() {
    let mut c = Chat::default();
    let mut s = defaults()["overlay"].clone();
    s["count"] = json!(1);
    s["overflow"] = json!("Очередь");
    s["queue_age"] = json!(1);
    for _ in 0..2 {
        c.add(&s, 0., "a", "user", "1", "Nick", "abc")
    }
    c.advance(&s, 2.);
    assert_eq!(c.view(&s)["dropped"], 1);
    s["duration"] = json!(3);
    c.advance(&s, 3.);
    assert!(!c.busy())
}
#[test]
fn voting() {
    let mut v = Poll::default();
    let mut p = defaults()["voting"].clone();
    p["hide_results"] = json!(true);
    v.start(&p, 0., false).unwrap();
    assert!(v.start(&p, 1., true).is_err());
    for invalid in ["1", "да!", "да нет", "я за да"] {
        assert!(!v.vote(1., "a", "A", invalid))
    }
    assert!(v.vote(1., "a", "A", " Да "));
    assert!(!v.vote(2., "A", "A", "дА"));
    assert!(v.vote(2., "A", "A", "нет"));
    assert!(v.vote(3., "b", "B", "да"));
    let hidden = v.view(&p, 4.);
    assert!(hidden["counts"].is_null());
    assert_eq!(hidden["answers"], json!([]));
    assert!(!v.vote(60., "c", "C", "да"));
    assert_eq!(v.view(&p, 61.)["winners"], json!([0, 1]));
    assert_eq!(Poll::restore(&v.archive()).view(&p, 70.)["total"], 2);
    assert!(v.archive().get("answers").is_none());
    assert!(v.archive().get("votes").is_none())
}
#[test]
fn demo_csv() {
    let mut v = Poll::default();
    let mut p = defaults()["voting"].clone();
    p["options"] = json!(["=1", "2"]);
    v.start(&p, 0., true).unwrap();
    assert!(!v.vote(1., "a", "A", "2"));
    assert_eq!(v.view(&p, 2.)["total"], 6);
    assert!(v.csv().unwrap().contains("'=1"));
}
#[test]
fn feed() {
    let mut v = Poll::default();
    let mut p = defaults()["voting"].clone();
    p["allow_change"] = json!(false);
    v.start(&p, 0., false).unwrap();
    for i in 0..205 {
        assert!(v.vote(1., &i.to_string(), "User", "да"))
    }
    assert!(!v.vote(2., "0", "Test", "нет"));
    let s = v.view(&p, 2.);
    assert_eq!(s["total"], 205);
    assert_eq!(s["answers"].as_array().unwrap().len(), 200)
}
#[test]
fn migration() {
    let mut s = defaults();
    merge(
        &mut s,
        &json!({"seconds":"2,5","overlay":{"opacity":"55","font_size":23}}),
    );
    assert_eq!(num(&s["seconds"]), 2.5);
    assert_eq!(num(&s["overlay"]["opacity"]), 55.);
    assert_eq!(s["overlay"]["stripe"], 0);
}
