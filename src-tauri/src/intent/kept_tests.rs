use super::*;

fn seen(id: u64, at: u64, about: &str, title: &str, text: &str) -> Kept {
    Kept { id, at, what: What::Seen { app: "Chrome".into(), title: title.into(), about: about.into(), text: text.into() }, gone: 0 }
}
/// Noon of a day, as it is kept.
fn noon(day: i64) -> u64 {
    let ms = day * 86_400_000 + 43_200_000;
    let off = local_in(None, ms) - ms;
    (ms - off) as u64
}
/// 27 December 2026, a Sunday.
fn sunday() -> i64 {
    days_from_civil(2026, 12, 27)
}

#[test]
fn what_was_told_is_found_and_nothing_is_made_up() {
    let facts = vec![(1, "Kapının şifresi 4815.".to_string()), (2, "Ablamın adı Elif.".to_string()), (3, "Arabayı B2'ye park ettim.".to_string())];
    let ask = |q: &str| recalled(q, &facts, &[], sunday(), true).0.unwrap();
    assert_eq!(ask("kapı şifresi"), "Şunu söylemiştin: “Kapının şifresi 4815.”");
    assert_eq!(ask("sana kapının şifresi neydi demiştim"), "Şunu söylemiştin: “Kapının şifresi 4815.”");
    assert_eq!(ask("ablamın adı ne"), "Şunu söylemiştin: “Ablamın adı Elif.”");
    assert_eq!(ask("arabayı nereye park ettim"), "Şunu söylemiştin: “Arabayı B2'ye park ettim.”");
    assert_eq!(ask("wifi parolası"), "Bunu bana söylememiştin.");
    assert_eq!(ask("4816"), "Bunu bana söylememiştin.");
    // nothing named: the newest first
    assert!(ask("").starts_with("Şunu söylemiştin: “Arabayı"));
    assert_eq!(recalled("", &[], &[], sunday(), false).0.unwrap(), "I have nothing kept yet.");
}

#[test]
fn what_was_kept_from_the_screen_is_found_by_its_name_and_its_words() {
    let day = sunday();
    let all = vec![seen(4, noon(day - 1), "Fatura", "Hesabım - Chrome", "Elektrik\nSon ödeme 5 Ocak\nTutar 412,50 TL\nTeşekkürler"), seen(5, noon(day), "", "Tarifler", "Mercimek çorbası\n2 su bardağı mercimek")];
    let (r, pics) = recalled("faturanın son ödeme günü", &[], &all, day, true);
    assert_eq!((r.unwrap().as_str(), pics), ("Ekrandan sakladığın (Chrome, dün 12:00): “Fatura”\nSon ödeme 5 Ocak · Tutar 412,50 TL · Teşekkürler", vec![4]));
    let (r, pics) = recalled("ekrandan sakladığım mercimek", &[], &all, day, true);
    assert!(r.unwrap().contains("Mercimek çorbası") && pics == [5]);
}

#[test]
fn private_windows_are_known_by_their_title() {
    for t in ["Bank - [InPrivate] - Microsoft Edge", "New Tab - Google Chrome (Incognito)", "Zen Browser Private Browsing", "Haberler — Mozilla Firefox Gizli Gezinti", "x (Gizli) - Google Chrome"] {
        assert!(private_title(t), "{t}");
    }
    assert!(!private_title("Gizli Özne - Türkçe dersi - Chrome") && !private_title("Fatura.pdf"));
}

#[test]
fn amounts_of_a_habit_are_read_however_they_are_said() {
    for (s, tr, n, u) in [("2 bardak", true, 2.0, "bardak"), ("iki bardak", true, 2.0, "bardak"), ("yirmi beş dakika", true, 25.0, "dakika"), ("30dk", true, 30.0, "dk"), ("5 km", false, 5.0, "km"), ("", true, 1.0, ""), ("biraz", true, 1.0, "")] {
        assert_eq!(how_many(s, tr), (n, u.to_string()), "{s}");
    }
}

#[test]
fn a_habit_goes_on_under_its_name_and_counts_the_days() {
    let _t = keeps::fresh("habit");
    assert!(habit_show("", true).unwrap().contains("Henüz alışkanlık yazmadın"));
    assert_eq!(habit_log("su", "2 bardak", true).unwrap(), "Yazdım: su, 2 bardak. Bugün 2 bardak.");
    assert_eq!(habit_log("Su", "3 bardak", true).unwrap(), "Yazdım: su, 3 bardak. Bugün 5 bardak.");
    assert_eq!(habit_log("spor", "", true).unwrap(), "Yazdım: spor. Bugün 1 kez.");
    assert_eq!(habit_show("su", true).unwrap(), "Su: bugün 5 bardak, son 7 günde 5 bardak.");
    assert_eq!(habit_show("", true).unwrap().lines().count(), 2);
    assert!(habit_show("kitap", true).unwrap().contains("bir şey yazmamıştın"));
    // days one after another, today still to come
    let day = sunday();
    let did = |d: i64| Kept { id: d as u64, at: noon(d), what: What::Did { habit: "spor".into(), n: 1.0, unit: String::new() }, gone: 0 };
    assert_eq!(in_a_row(&[did(day - 3), did(day - 2), did(day - 1)], "spor", day), 3);
    assert_eq!(in_a_row(&[did(day - 3), did(day - 1), did(day)], "spor", day), 2);
    assert_eq!(in_a_row(&[did(day - 3)], "spor", day), 0);
}

#[test]
fn spending_is_summed_by_day_by_what_and_by_money() {
    let _t = keeps::fresh("spend");
    assert_eq!(spend_add("120 lira", "markete", true).unwrap().unwrap(), "Yazdım: 120 lira (markete). Bugünkü toplam 120 lira.");
    assert_eq!(spend_add("45,50 lira", "kahveye", true).unwrap().unwrap(), "Yazdım: 45,50 lira (kahveye). Bugünkü toplam 165,50 lira.");
    assert_eq!(spend_add("$10", "", false).unwrap().unwrap(), "Noted: 10 US dollars. Today's total is 165.50 Turkish lira + 10 US dollars.");
    assert!(spend_add("biraz", "markete", true).is_none());
    assert_eq!(spend_total("bugün", "market", true).unwrap().unwrap(), "Bugün (market): 120 lira.");
    assert_eq!(spend_total("", "", true).unwrap().unwrap(), "Bu ay: 165,50 lira + 10 dolar.");
    assert_eq!(spend_total("dün", "", true).unwrap().unwrap(), "Dün için yazılmış harcama yok.");
    let d = |s: &str, tr| days_asked(s, sunday(), tr).map(|(a, b, n)| (civil_from_days(a), civil_from_days(b), n));
    assert_eq!(d("geçen ay", true), Some(((2026, 11, 1), (2026, 11, 30), "Geçen ay".into())));
    assert_eq!(d("bu hafta", true), Some(((2026, 12, 21), (2026, 12, 27), "Bu hafta".into())));
    assert_eq!(d("last week", false), Some(((2026, 12, 14), (2026, 12, 20), "Last week".into())));
    assert_eq!(d("geçen yıl", true), Some(((2025, 1, 1), (2025, 12, 31), "Geçen yıl".into())));
    // a day by its name is read off the PC's own clock, so these two are asked from the real today
    let now = today();
    let (tue, to, _) = days_asked("salı", now, true).unwrap();
    assert!(tue == to && weekday_of(tue) == 1 && (0..=7).contains(&(now - tue)));
    let (dec, _, _) = days_asked("3 Aralık", now, true).unwrap();
    let (_, m, dd) = civil_from_days(dec);
    assert!((m, dd) == (12, 3) && dec <= now);
    // January looks back over the new year
    assert_eq!(days_asked("last month", days_from_civil(2027, 1, 4), false).map(|x| civil_from_days(x.0)), Some((2026, 12, 1)));
}

#[test]
fn birthdays_are_counted_to_and_told_once() {
    let day = sunday();
    assert_eq!(born_on("12 Mart", day), Some((3, 12, 0)));
    assert_eq!(born_on("12 Mart 1998", day), Some((3, 12, 1998)));
    assert_eq!(born_on("March 12", day), Some((3, 12, 0)));
    assert_eq!(born_on("yarın", day), Some((12, 28, 0)));
    assert_eq!(born_on("bir ara", day), None);
    assert_eq!((next_one(12, 27, 2000, day), next_one(12, 26, 0, day), next_one(1, 1, 2000, day)), ((0, 26), (364, 0), (5, 27)));
    // the 29th of February in a year without one
    assert_eq!(next_one(2, 29, 0, days_from_civil(2027, 2, 27)).0, 2);
    let born = |told| Kept { id: 9, at: 0, what: What::Born { who: "Ece".into(), month: 12, day: 27, year: 2000, told }, gone: 0 };
    assert_eq!(born_today(&[born(0)], day, true), [(9, "Ece bugün 26 yaşına giriyor.".to_string())]);
    assert!(born_today(&[born(day)], day, true).is_empty() && born_today(&[born(0)], day + 1, true).is_empty());

    let _t = keeps::fresh("birthday");
    assert_eq!(birthday_next("", true).unwrap(), "Henüz bir doğum günü söylemedin.");
    assert!(birthday_add("ayşe", "12 Mart", true).unwrap().unwrap().starts_with("Yazdım: Ayşe, 12 Mart ("));
    assert!(birthday_next("ayşe", true).unwrap().starts_with("Ayşe: 12 Mart ("));
    assert!(birthday_next("Can", true).unwrap().contains("söylememiştin"));
}

#[test]
fn a_screen_is_forgotten_by_its_name_and_not_by_a_word_on_it() {
    let _t = keeps::fresh("forget");
    let add = |about: &str, text: &str| keeps::add(What::Seen { app: "Chrome".into(), title: "x".into(), about: about.into(), text: text.into() }).unwrap();
    let (a, b) = (add("Fatura", "elektrik"), add("Tarif", "fatura kelimesi burada da geçiyor"));
    assert_eq!(forget_screens("faturayı"), [a]);
    assert_eq!(keeps::all().iter().map(|k| k.id).collect::<Vec<_>>(), [b]);
    assert!(forget_screens("elektrik").is_empty() && forget_screens("").is_empty());
}

#[test]
fn money_is_written_as_money_is() {
    use crate::convert::money_said;
    assert_eq!([money_said(1234.5, "TRY", true), money_said(120.0, "TRY", true), money_said(0.05, "USD", false), money_said(1.0, "USD", false)], ["1.234,50 lira", "120 lira", "0.05 US dollars", "1 US dollar"]);
}

#[test]
fn how_far_back_the_last_minutes_go() {
    for (said, secs) in [("son 30 saniyeyi", 30), ("son 5 dakikayı", 300), ("5 minutes", 300), ("son iki dakika", 120), ("minute", 60), ("son dakikayı", 60), ("", 30), ("20 minutes", 300), ("bir şey", 30), ("the last 45 seconds", 45)] {
        assert_eq!(how_far_back(said), secs, "{said}");
    }
    assert_eq!((length_said(30, true), length_said(65, false)), ("Son 30 saniyeyi kaydettim.".to_string(), "I saved the last 1 min 5 s.".to_string()));
}

#[test]
fn the_everyday_ways_of_asking_need_no_model() {
    let got = |s: &str| rule(s).map(|(id, p)| (id, p.into_iter().filter(|x| !x.1.is_empty()).collect::<Vec<_>>()));
    let p = |v: &[(&'static str, &str)]| v.iter().map(|(a, b)| (*a, b.to_string())).collect::<Vec<_>>();
    for (s, id, parts) in [
        ("Sabah özeti", "day.brief", p(&[])),
        ("bu ekranı sakla", "moon.keep_screen", p(&[])),
        ("Ekranı elektrik faturası diye sakla.", "moon.keep_screen", p(&[("about", "elektrik faturası")])),
        ("keep this screen as the invoice", "moon.keep_screen", p(&[("about", "the invoice")])),
        ("what did I tell you about the wifi?", "moon.recall", p(&[("about", "the wifi")])),
        ("alışkanlıklarımı göster", "habit.show", p(&[])),
        ("Bugün 2 bardak su içtim, yaz", "habit.log", p(&[("habit", "su"), ("amount", "2 bardak")])),
        ("30 dakika koştum yaz", "habit.log", p(&[("habit", "koşu"), ("amount", "30 dakika")])),
        ("20 sayfa kitap okudum, not et", "habit.log", p(&[("habit", "kitap"), ("amount", "20 sayfa")])),
        ("log 2 glasses of water", "habit.log", p(&[("habit", "water"), ("amount", "2 glasses")])),
        ("son 30 saniyeyi kaydet", "shot.replay", p(&[("for", "son 30 saniyeyi")])),
        ("save the last 5 minutes", "shot.replay", p(&[("for", "5 minutes")])),
        ("tekrar kaydını aç", "shot.replay_on/on", p(&[])),
        ("turn off instant replay", "shot.replay_on/off", p(&[])),
        ("markete 120 lira harcadım", "spend.add", p(&[("amount", "120 lira"), ("for", "markete")])),
        ("Bugün 45,50 lira kahveye harcadım", "spend.add", p(&[("amount", "45,50 lira"), ("for", "kahveye")])),
        ("I spent 20 dollars on coffee", "spend.add", p(&[("amount", "20 dollars"), ("for", "coffee")])),
        ("bu ay ne kadar harcadım", "spend.total", p(&[("day", "bu ay")])),
        ("geçen ay markete ne kadar harcadım", "spend.total", p(&[("day", "geçen ay"), ("for", "markete")])),
        ("how much did I spend on coffee this month", "spend.total", p(&[("day", "this month"), ("for", "coffee")])),
        ("Ayşe'nin doğum günü 12 Mart", "birthday.add", p(&[("who", "Ayşe"), ("day", "12 Mart")])),
        ("Ayşe'nin doğum günü ne zaman?", "birthday.next", p(&[("who", "Ayşe")])),
        ("when is Mark's birthday", "birthday.next", p(&[("who", "Mark")])),
        ("Mark's birthday is 5 March", "birthday.add", p(&[("who", "Mark"), ("day", "5 March")])),
    ] {
        assert_eq!(got(s), Some((id, parts)), "{s}");
    }
    for s in ["dün markete 50 lira harcadım", "ne harcadım", "saatlerimi harcadım", "ekranı kapat", "doğum günü pastası tarifi", "dosyayı masaüstüne kaydet", "bugün benim doğum günüm", "3 saat harcadım", "ekran görüntüsü al", "sana ne demiştim"] {
        assert!(got(s).is_none(), "{s}: {:?}", got(s));
    }
}

#[test]
fn what_is_to_be_thought_over_goes_past_everything_quick() {
    assert_eq!(to_think("Düşünen modele sor: hava nasıl olacak").as_deref(), Some("hava nasıl olacak"));
    assert_eq!(to_think("iyice düşün, bu işi bırakmalı mıyım").as_deref(), Some("bu işi bırakmalı mıyım"));
    assert_eq!(to_think("think hard about the plan for tomorrow").as_deref(), Some("the plan for tomorrow"));
    assert!(to_think("iyice düşündüm").is_none() && to_think("düşünen modele sor").is_none() && to_think("hava nasıl").is_none());
}

#[test]
fn the_summary_says_what_is_there_and_what_is_not() {
    assert_eq!(todos_said(&[], true), "Yapılacak bir şey yok.");
    let v: Vec<(bool, String)> = [(false, "süt al"), (true, "fatura"), (false, "a"), (false, "b")].iter().map(|(d, s)| (*d, s.to_string())).collect();
    assert_eq!(todos_said(&v, true), "Yapılacaklar (1 tanesinin günü geldi): fatura, süt al, a ve 1 iş daha.");
    let m: Vec<String> = ["Ali", "Ali", "Ece"].map(String::from).to_vec();
    assert_eq!((messages_said(&m, true).as_str(), messages_said(&[], false).as_str()), ("3 yeni mesaj var: Ali, Ece.", "No new messages."));
}
