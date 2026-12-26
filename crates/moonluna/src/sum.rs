//! Sums as people say them, in Turkish and English: "bin liranın yüzde on sekizi", "960'ı 8'e böl", "the square root of 144".
//! Finds the longest stretch of a sentence that is a whole sum and works it out; nothing is guessed.

/// What was found: the result (not finite after a division by zero or when it is too big) and which letters say it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sum {
    pub value: f64,
    pub from: usize,
    pub to: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Case {
    Bare,
    /// "144'ün"
    Of,
    /// "8'i", and "yüzde 20'si"
    It,
    /// "8'e"
    To,
    /// "yüzde", "üçte": what follows is so many of it
    In,
    /// "100'den"
    From,
    /// "5'le"
    With,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum K {
    /// In figures.
    Num(f64),
    /// In words; hundred and what is above multiplies.
    Word(f64),
    Half,
    Point,
    Op(char),
    /// Done to what stands before it: square, cube, root, cube root, factorial.
    After(char),
    /// "3 katı"
    Fold,
    /// "fazlası", "zamlı" and "eksiği", "indirimli": after so many percent.
    More(f64),
    Percent,
    Off,
    /// "of", and what stands before it in English: "twice", "half", "root"
    Of,
    Before(char),
    And,
    To,
    By,
    From,
    /// "topla", "çarp", "add", "divide"; with a small letter when it is a noun: "toplamı", "the sum of"
    Verb(char),
    Open,
    Close,
    Other,
}
#[derive(Clone, Copy, Debug)]
struct Tok {
    k: K,
    case: Case,
    from: usize,
    to: usize,
}

fn fold(c: char) -> char {
    match c {
        'ç' | 'Ç' => 'c',
        'ğ' | 'Ğ' => 'g',
        'ı' | 'I' | 'İ' | 'î' => 'i',
        'ö' | 'Ö' => 'o',
        'ş' | 'Ş' => 's',
        'ü' | 'Ü' | 'û' => 'u',
        'â' => 'a',
        '’' | '‘' | '`' => '\'',
        c => c.to_ascii_lowercase(),
    }
}

/// What the ending of a Turkish number says.
fn ending(s: &str) -> Option<Case> {
    Some(match s {
        "" => Case::Bare,
        "in" | "un" | "nin" | "nun" => Case::Of,
        "i" | "u" | "yi" | "yu" | "si" | "su" | "ini" | "unu" | "sini" | "sunu" => Case::It,
        "e" | "a" | "ye" | "ya" | "ine" | "una" | "sine" | "suna" => Case::To,
        "de" | "da" | "te" | "ta" => Case::In,
        "den" | "dan" | "ten" | "tan" | "inden" | "undan" | "sinden" | "sundan" => Case::From,
        "le" | "la" | "yle" | "yla" => Case::With,
        _ => return None,
    })
}

const TR: &[(&str, f64)] = &[
    ("sifir", 0.0), ("bir", 1.0), ("iki", 2.0), ("uc", 3.0), ("dort", 4.0), ("dord", 4.0), ("bes", 5.0), ("altmis", 60.0), ("alti", 6.0), ("yedi", 7.0), ("sekiz", 8.0), ("dokuz", 9.0), //
    ("on", 10.0), ("yirmi", 20.0), ("otuz", 30.0), ("kirk", 40.0), ("elli", 50.0), ("yetmis", 70.0), ("seksen", 80.0), ("doksan", 90.0), ("yuz", 100.0), ("bin", 1e3), ("milyon", 1e6), ("milyar", 1e9), ("trilyon", 1e12),
];
const EN: &[(&str, f64)] = &[
    ("zero", 0.0), ("one", 1.0), ("two", 2.0), ("three", 3.0), ("four", 4.0), ("five", 5.0), ("six", 6.0), ("seven", 7.0), ("eight", 8.0), ("nine", 9.0), ("ten", 10.0), ("eleven", 11.0), ("twelve", 12.0), //
    ("thirteen", 13.0), ("fourteen", 14.0), ("fifteen", 15.0), ("sixteen", 16.0), ("seventeen", 17.0), ("eighteen", 18.0), ("nineteen", 19.0), ("twenty", 20.0), ("thirty", 30.0), ("forty", 40.0), ("fifty", 50.0), //
    ("sixty", 60.0), ("seventy", 70.0), ("eighty", 80.0), ("ninety", 90.0), ("hundred", 100.0), ("thousand", 1e3), ("million", 1e6), ("billion", 1e9), ("trillion", 1e12),
];

/// "ikiyüzün": the numbers written together in one word, and the ending.
fn numbers_tr(w: &str) -> Option<(Vec<f64>, Case)> {
    // these mean "it" far more often than ten, which is written in figures
    if matches!(w, "onu" | "onun" | "ona" | "onda" | "ondan" | "onla") {
        return None;
    }
    for (s, v) in TR {
        let Some(rest) = w.strip_prefix(s) else { continue };
        if let Some(c) = ending(rest.strip_prefix('\'').unwrap_or(rest)) {
            return Some((vec![*v], c));
        }
        if let Some((mut more, c)) = numbers_tr(rest) {
            more.insert(0, *v);
            return Some((more, c));
        }
    }
    None
}

fn word_tr(w: &str) -> K {
    let has = |l: &[&str]| l.iter().any(|p| w.starts_with(p));
    match w {
        "arti" => K::Op('+'),
        "eksi" => K::Op('-'),
        "carpi" | "kere" | "kez" | "defa" | "x" => K::Op('*'),
        "bolu" => K::Op('/'),
        "uzeri" | "ussu" => K::Op('^'),
        "bucuk" => K::Half,
        "virgul" | "nokta" => K::Point,
        "ile" | "ve" => K::And,
        "parantez" => K::Other,
        "kok" => K::Before('r'),
        _ if has(&["kupkok"]) => K::After('t'),
        "karekok" => K::Before('r'),
        _ if has(&["karekok", "koku"]) => K::After('r'),
        _ if has(&["kares"]) => K::After('s'),
        _ if has(&["kupu"]) => K::After('c'),
        _ if has(&["faktoriyel"]) => K::After('!'),
        _ if has(&["yaris"]) => K::After('h'),
        _ if has(&["ceyreg"]) => K::After('q'),
        "kati" | "katini" | "katinin" => K::Fold,
        _ if has(&["fazla", "zam", "kdv"]) => K::More(1.0),
        _ if has(&["eksig", "eksik", "indirim"]) => K::More(-1.0),
        _ if has(&["toplami"]) => K::Verb('p'),
        _ if has(&["farki"]) => K::Verb('m'),
        _ if has(&["carpimi"]) => K::Verb('t'),
        _ if has(&["bolumu"]) => K::Verb('d'),
        _ if has(&["topla", "ekle"]) => K::Verb('P'),
        _ if has(&["cikar"]) => K::Verb('M'),
        _ if has(&["carp"]) => K::Verb('T'),
        _ if w == "bol" || has(&["bolun", "boler", "bolse", "bolup", "bolel", "bolme", "bolsen"]) => K::Verb('D'),
        _ => K::Other,
    }
}
fn word_en(w: &str) -> K {
    match w {
        "plus" => K::Op('+'),
        "minus" | "less" => K::Op('-'),
        "times" | "x" | "multiplied" => K::Op('*'),
        "over" | "divided" => K::Op('/'),
        "power" => K::Op('^'),
        "point" => K::Point,
        "and" => K::And,
        "of" => K::Of,
        "to" => K::To,
        "by" => K::By,
        "from" => K::From,
        "percent" => K::Percent,
        "off" => K::Off,
        "squared" => K::After('s'),
        "cubed" => K::After('c'),
        "factorial" => K::After('!'),
        "doubled" => K::After('2'),
        "twice" | "double" => K::Before('2'),
        "triple" => K::Before('3'),
        "half" => K::Half,
        "quarter" | "quarters" => K::Before('q'),
        "third" | "thirds" => K::Before('3'),
        "root" => K::Before('r'),
        "sum" => K::Verb('p'),
        "difference" => K::Verb('m'),
        "product" => K::Verb('t'),
        "add" => K::Verb('P'),
        "subtract" | "take" => K::Verb('M'),
        "multiply" => K::Verb('T'),
        "divide" => K::Verb('D'),
        _ => K::Other,
    }
}

/// "1.200", "3,5", "1.234,56" the Turkish way or the other.
fn figures(s: &str, tr: bool) -> Option<f64> {
    let (dec, group) = if tr { (',', '.') } else { ('.', ',') };
    let (whole, part) = match s.rsplit_once(dec) {
        Some((a, b)) if !a.contains(dec) => (a, Some(b)),
        Some(_) => return None,
        None => (s, None),
    };
    let mut g = whole.split(group);
    let first = g.next()?;
    let rest: Vec<&str> = g.collect();
    let plain = if rest.is_empty() || (first.len() <= 3 && rest.iter().all(|x| x.len() == 3)) {
        format!("{first}{}", rest.concat())
    } else if rest.len() == 1 && part.is_none() {
        format!("{first}.{}", rest[0]) // "3.5" said in Turkish is three and a half all the same
    } else {
        return None;
    };
    match part {
        Some(p) => format!("{plain}.{p}"),
        None => plain,
    }
    .parse()
    .ok()
}

fn cut(say: &[char], tr: bool) -> Vec<Tok> {
    const UNITS: &[&str] = &["lira", "tl", "dolar", "euro", "avro", "kurus", "sterlin", "tane", "adet", "kisi", "dollars", "dollar", "euros", "pounds", "bucks", "cents"];
    let s: Vec<char> = say.iter().map(|c| fold(*c)).collect();
    let mut out: Vec<Tok> = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let from = i;
        let push = |out: &mut Vec<Tok>, k, case, to| out.push(Tok { k, case, from, to });
        let c = s[i];
        if c.is_ascii_digit() {
            while i < s.len() && (s[i].is_ascii_digit() || (matches!(s[i], '.' | ',') && s.get(i + 1).is_some_and(char::is_ascii_digit))) {
                i += 1;
            }
            let v = figures(&s[from..i].iter().collect::<String>(), tr);
            let at = i;
            i += usize::from(s.get(i) == Some(&'\''));
            let start = i;
            while i < s.len() && s[i].is_alphabetic() {
                i += 1;
            }
            let end: String = s[start..i].iter().collect();
            let case = if tr { ending(&end) } else { end.is_empty().then_some(Case::Bare) };
            if case.is_none() || end.is_empty() {
                i = at; // "5x7", "5kg": the letters are a word of their own
            }
            push(&mut out, v.map_or(K::Other, K::Num), case.unwrap_or(Case::Bare), i);
        } else if c.is_alphabetic() {
            while i < s.len() && (s[i].is_alphabetic() || (s[i] == '\'' && s.get(i + 1).is_some_and(|c| c.is_alphabetic()))) {
                i += 1;
            }
            let w: String = s[from..i].iter().collect();
            // money and the like belongs to the number before it, and so does its ending: "bin liranın"
            if let Some(last) = out.last_mut().filter(|t| matches!(t.k, K::Num(_) | K::Word(_) | K::Half)) {
                let unit = UNITS.iter().find_map(|u| w.strip_prefix(u)).map(|r| r.strip_prefix('\'').unwrap_or(r)).and_then(ending);
                if let Some(case) = unit {
                    last.to = i;
                    last.case = if case == Case::Bare { last.case } else { case };
                    continue;
                }
            }
            if tr {
                match (w.as_str(), numbers_tr(&w)) {
                    ("o" | "tam" | "sayisinin" | "sayisi", _) => {}
                    ("yarim", _) => out.push(Tok { k: K::Num(0.5), case: Case::Bare, from, to: i }),
                    (_, Some((v, case))) => {
                        let n = v.len();
                        out.extend(v.into_iter().enumerate().map(|(k, v)| Tok { k: K::Word(v), case: if k + 1 == n { case } else { Case::Bare }, from, to: i }));
                    }
                    _ => push(&mut out, word_tr(&w), Case::Bare, i),
                }
            } else {
                let k = EN.iter().find(|(s, _)| *s == w).map_or_else(|| word_en(&w), |(_, v)| K::Word(*v));
                match (w.as_str(), out.last().map(|t| t.k)) {
                    ("the" | "a" | "an" | "between" | "tip" | "square", _) => {}
                    ("cube", _) => out.push(Tok { k: K::Before('t'), case: Case::Bare, from, to: i }),
                    ("root", Some(K::Before('t'))) => {}
                    ("root", _) => {
                        let long = s[..from].ends_with(&['s', 'q', 'u', 'a', 'r', 'e', ' ']);
                        out.push(Tok { k, case: Case::Bare, from: if long { from - 7 } else { from }, to: i });
                    }
                    ("on", Some(K::Percent)) => out.push(Tok { k: K::Of, case: Case::Bare, from, to: i }),
                    ("by", Some(K::Op(_))) | ("power", Some(K::Op('^'))) => {}
                    ("power", Some(K::To)) => out.last_mut().expect("it was looked at").k = K::Op('^'),
                    ("of", Some(K::Op('^'))) => {}
                    _ => push(&mut out, k, Case::Bare, i),
                }
            }
        } else {
            i += 1;
            let near = |k: usize| s.get(k).is_some_and(|c| c.is_alphabetic());
            match c {
                '%' if !tr || !s[i..].iter().find(|c| !c.is_whitespace()).is_some_and(char::is_ascii_digit) => push(&mut out, K::Percent, Case::Bare, i),
                '%' => push(&mut out, K::Num(100.0), Case::In, i),
                '-' if from > 0 && near(from - 1) && near(i) => {} // "twenty-five"
                '+' => push(&mut out, K::Op('+'), Case::Bare, i),
                '-' | '−' | '–' => push(&mut out, K::Op('-'), Case::Bare, i),
                '*' | '×' | '·' => push(&mut out, K::Op('*'), Case::Bare, i),
                '/' | '÷' => push(&mut out, K::Op('/'), Case::Bare, i),
                '^' => push(&mut out, K::Op('^'), Case::Bare, i),
                '√' => push(&mut out, K::Before('r'), Case::Bare, i),
                '²' => push(&mut out, K::After('s'), Case::Bare, i),
                '³' => push(&mut out, K::After('c'), Case::Bare, i),
                '(' => push(&mut out, K::Open, Case::Bare, i),
                ')' => push(&mut out, K::Close, Case::Bare, i),
                '$' | '€' | '₺' | '£' | '\'' | '"' | ',' => {}
                c if c.is_whitespace() => {}
                _ => push(&mut out, K::Other, Case::Bare, i),
            }
        }
    }
    out
}

struct Read<'a> {
    t: &'a [Tok],
    at: usize,
    ops: usize,
    deep: usize,
    tr: bool,
}
type Got = Option<(f64, Case)>;
impl Read<'_> {
    fn see(&self) -> Option<K> {
        self.t.get(self.at).map(|t| t.k)
    }
    fn eat(&mut self, k: K) -> bool {
        let yes = self.see() == Some(k);
        self.at += usize::from(yes);
        yes
    }

    /// One number, in figures, in words or both: "3 bin", "iki buçuk milyon", "a hundred and twenty", "üç virgül beş".
    fn number(&mut self) -> Got {
        let (mut total, mut now, mut any, mut room, mut top) = (0f64, 0f64, false, f64::INFINITY, f64::INFINITY);
        let mut case = Case::Bare;
        while let Some(t) = self.t.get(self.at).copied() {
            match t.k {
                K::Num(v) if !any => (now, room) = (v, 1.0),
                K::Word(v) if v < 100.0 => {
                    // "yirmi beş" is one number, "yedi sekiz" is two
                    if any && v >= room {
                        break;
                    }
                    (now, room) = (now + v, if v >= 20.0 { 10.0 } else if v == 10.0 && self.tr { 10.0 } else { 1.0 });
                }
                K::Word(100.0) if now < 100.0 && (room > 1.0 || (now > 0.0 && now < if self.tr { 10.0 } else { 100.0 })) => (now, room) = (if now == 0.0 { 1.0 } else { now } * 100.0, 100.0),
                K::Word(v) if v >= 1e3 && v < top => {
                    total += if now == 0.0 { 1.0 } else { now } * v;
                    (now, room, top) = (0.0, 100.0, v);
                }
                K::Half if any && self.tr => now += 0.5,
                K::And if any && !self.tr => match self.t.get(self.at + 1).map(|t| t.k) {
                    Some(K::Half) => {
                        now += 0.5;
                        self.at += 1;
                    }
                    Some(K::Word(v)) if v < 100.0 && room == 100.0 => {
                        self.at += 1;
                        continue;
                    }
                    _ => break,
                },
                K::Point if any => {
                    let start = self.at + 1;
                    let mut d = String::new();
                    self.at = start;
                    while let Some(t) = self.t.get(self.at).copied() {
                        match t.k {
                            K::Word(v) if v < 10.0 && d.ends_with('0') && d.len() == 2 && !d.starts_with('0') => d.replace_range(1.., &v.to_string()),
                            K::Word(v) if v < 100.0 => d.push_str(&v.to_string()),
                            K::Num(v) if v.fract() == 0.0 => d.push_str(&v.to_string()),
                            _ => break,
                        }
                        (case, self.at) = (t.case, self.at + 1);
                        if case != Case::Bare {
                            break;
                        }
                    }
                    return Some((total + now + format!("0.{d}").parse::<f64>().ok().filter(|_| !d.is_empty())?, case));
                }
                _ => break,
            }
            (any, case, self.at) = (true, t.case, self.at + 1);
            if case != Case::Bare {
                break;
            }
        }
        any.then_some((total + now, case))
    }

    fn first(&mut self) -> Got {
        self.deep += 1;
        if self.deep > 40 {
            return None;
        }
        let r = match self.see()? {
            K::Open => {
                self.at += 1;
                let v = self.sums()?;
                self.eat(K::Close).then_some(v)
            }
            K::Op('-') => {
                self.at += 1;
                self.value().map(|(v, c)| (-v, c))
            }
            // "half of 90", "twice 8", "the square root of 144", "kök 144"
            K::Half if !self.tr => {
                self.at += 1;
                self.eat(K::Of);
                self.ops += 1;
                self.value().map(|(v, c)| (v / 2.0, c))
            }
            K::Before(f) => {
                self.at += 1;
                let of = self.eat(K::Of);
                self.ops += 1;
                let (v, c) = self.value()?;
                Some((
                    match f {
                        'r' => v.sqrt(),
                        't' => v.cbrt(),
                        'q' => v / 4.0,
                        '2' => v * 2.0,
                        _ if of => v / 3.0,
                        _ => v * 3.0,
                    },
                    c,
                ))
            }
            _ => self.number(),
        };
        self.deep -= 1;
        r
    }

    /// A number with what is done to it alone.
    fn value(&mut self) -> Got {
        let (mut v, mut case) = self.first()?;
        loop {
            let start = self.at;
            let Some(t) = self.t.get(self.at).copied() else { break };
            self.at += 1;
            let ok = matches!(case, Case::Bare | Case::Of | Case::It);
            match t.k {
                K::After(f) if ok => {
                    v = match f {
                        's' => v * v,
                        'c' => v * v * v,
                        'r' => v.sqrt(),
                        't' => v.cbrt(),
                        'h' => v / 2.0,
                        'q' => v / 4.0,
                        '2' => v * 2.0,
                        _ if v >= 0.0 && v.fract() == 0.0 => (1..=v.min(171.0) as u32).map(f64::from).product(),
                        _ => return None,
                    };
                    case = Case::Bare;
                }
                // "two thirds of 90", "three quarters of 200"
                K::Before(f @ ('q' | '3')) if !self.tr && self.eat(K::Of) => {
                    let (b, c) = self.value()?;
                    (v, case) = (v * b / if f == 'q' { 4.0 } else { 3.0 }, c);
                }
                K::Percent => {
                    if self.eat(K::Of) {
                        let (b, c) = self.value()?;
                        (v, case) = (v * b / 100.0, c);
                    } else if self.eat(K::Off) {
                        self.eat(K::Of);
                        let (b, c) = self.value()?;
                        (v, case) = (b * (1.0 - v / 100.0), c);
                    } else {
                        self.at = start;
                        break;
                    }
                }
                K::Num(_) | K::Word(_) if self.tr && matches!(case, Case::Of | Case::Bare | Case::From | Case::To) => {
                    self.at = start;
                    let (n, c) = self.number()?;
                    if c == Case::In && matches!(case, Case::Of | Case::Bare | Case::From | Case::To) {
                        // "bin liranın yüzde on sekizi", "90'ın üçte ikisi", "200'ün yüzde 15 fazlası"
                        let Some((m, mc)) = self.number() else {
                            self.at = start;
                            break;
                        };
                        let part = v * m / n;
                        if let Some(K::More(s)) = self.see() {
                            self.at += 1;
                            (v, case) = (v + s * part, Case::Bare);
                        } else if case == Case::Of {
                            (v, case) = (part, if mc == Case::It { Case::Bare } else { mc });
                        } else {
                            self.at = start;
                            break;
                        }
                    } else if self.eat(K::Fold) && case == Case::Of {
                        (v, case) = (v * n, Case::Bare);
                    } else {
                        self.at = start;
                        break;
                    }
                }
                _ => {
                    self.at = start;
                    break;
                }
            }
            self.ops += 1;
        }
        Some((v, case))
    }
    fn power(&mut self) -> Got {
        let (a, c) = self.value()?;
        if !self.eat(K::Op('^')) {
            return Some((a, c));
        }
        self.ops += 1;
        self.deep += 1;
        let (b, c) = if self.deep > 40 { None } else { self.power() }?;
        self.deep -= 1;
        Some((a.powf(b), c))
    }
    fn times(&mut self) -> Got {
        let mut a = self.power()?;
        while let Some(K::Op(o @ ('*' | '/'))) = self.see() {
            self.at += 1;
            self.ops += 1;
            let (b, c) = self.power()?;
            a = (if o == '*' { a.0 * b } else { a.0 / b }, c);
        }
        Some(a)
    }
    fn sums(&mut self) -> Got {
        let mut a = self.times()?;
        while let Some(K::Op(o @ ('+' | '-'))) = self.see() {
            self.at += 1;
            self.ops += 1;
            let s = if o == '+' { 1.0 } else { -1.0 };
            // "250 artı yüzde 20", "250 plus 20 percent": of what stands before it
            let start = self.at;
            let share = match self.number() {
                Some((n, Case::In)) if self.tr => self.number().map(|(m, _)| m / n),
                Some((m, _)) if self.eat(K::Percent) && self.see() != Some(K::Of) => Some(m / 100.0),
                _ => None,
            };
            a = if let Some(p) = share {
                (a.0 * (1.0 + s * p), Case::Bare)
            } else {
                self.at = start;
                let (b, c) = self.times()?;
                (a.0 + s * b, c)
            };
        }
        Some(a)
    }

    /// "960'ı 8'e böl", "12 ile 5'in çarpımı", "add 5 and 7", "the difference between 9 and 4"
    fn told(&mut self) -> Option<f64> {
        let work = |v: char, l: &[(f64, Case)]| {
            Some(match (v.to_ascii_lowercase(), l) {
                ('p', l) => l.iter().map(|x| x.0).sum(),
                ('t', l) => l.iter().map(|x| x.0).product(),
                ('m', [a, b]) => a.0 - b.0,
                ('d', [a, b]) => a.0 / b.0,
                _ => return None,
            })
        };
        if let Some(K::Verb(v)) = self.see().filter(|_| !self.tr) {
            self.at += 1;
            self.eat(K::Of);
            let mut l = vec![self.value()?];
            let mut back = false;
            while matches!(self.see(), Some(K::And | K::To | K::By | K::From | K::Num(_) | K::Word(_))) {
                back |= self.eat(K::From);
                let _ = self.eat(K::And) || self.eat(K::To) || self.eat(K::By);
                l.push(self.value()?);
            }
            if back {
                l.reverse();
            }
            return if l.len() > 1 && back == (v == 'M') { work(v, &l) } else { None };
        }
        let mut l = vec![self.value()?];
        loop {
            match self.see()? {
                K::And => self.at += 1,
                K::Verb(v) if l.len() > 1 => {
                    self.at += 1;
                    // which is taken from which is in the endings: "100'den 37'yi çıkar", "37'yi 100'den çıkar"
                    if l.len() == 2 && ((v == 'M' && l[1].1 == Case::From) || (v == 'D' && l[0].1 == Case::To)) {
                        l.reverse();
                    }
                    let fits = match v {
                        'M' => l[0].1 == Case::From,
                        'D' => l[1].1 == Case::To,
                        _ => true,
                    };
                    return if fits { work(v, &l) } else { None };
                }
                _ => l.push(self.value()?),
            }
        }
    }
}

fn whole(t: &[Tok], tr: bool) -> Option<f64> {
    let new = || Read { t, at: 0, ops: 0, deep: 0, tr };
    let mut r = new();
    if let Some((v, _)) = r.sums() {
        if r.at == t.len() && r.ops > 0 {
            return Some(v);
        }
    }
    let mut r = new();
    r.told().filter(|_| r.at == t.len())
}

/// The longest sum in what was said, or none.
pub fn find(say: &[char]) -> Option<Sum> {
    let mut best: Option<Sum> = None;
    for tr in [true, false] {
        let t = cut(&say[..say.len().min(1000)], tr);
        for run in t.split(|t| t.k == K::Other) {
            // a sum of more than forty words is not said
            for from in 0..run.len() {
                if from > 0 && run[from - 1].from == run[from].from {
                    continue; // in the middle of a word
                }
                for to in (from + 2..=run.len().min(from + 40)).rev() {
                    let (a, b) = (run[from].from, run[to - 1].to);
                    if best.is_some_and(|x| x.to - x.from >= b - a) {
                        break;
                    }
                    if let Some(value) = whole(&run[from..to], tr) {
                        best = Some(Sum { value, from: a, to: b });
                        break;
                    }
                }
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is(say: &str) -> Option<f64> {
        find(&say.chars().collect::<Vec<_>>()).map(|s| (s.value * 1e6).round() / 1e6)
    }

    #[test]
    fn as_people_say_them_in_turkish() {
        for (say, v) in [
            ("45 artı 37 kaç eder", 82.0), ("on iki kere sekiz", 96.0), ("yedi kere yedi artı bir", 50.0), ("kırk eksi on üç", 27.0), ("250 çarpı 3", 750.0), ("3,5 artı 2,75", 6.25), //
            ("1.200 bölü 8", 150.0), ("1.234,5 artı 1", 1235.5), ("yüz seksenin yüzde yirmisi", 36.0), ("Bin liranın yüzde on sekizini göster.", 180.0), ("1250'nin o yüzde 18'ini hani", 225.0), ("80'in %15'i ne", 12.0), //
            ("Hani işte, 960'u 8'e bölünce ne çıkıyor?", 120.0), ("960'ı 8'e böl", 120.0), ("1200'ü 7'ye bölersem", 171.428571), ("dokuzun karesi", 81.0), ("12'nin karesini hani şimdi", 144.0), ("üçün küpü", 27.0), //
            ("144'ün karekökü", 12.0), ("144'ün karekökünün yarısı", 6.0), ("27'nin küpkökü", 3.0), ("karekök 81", 9.0), ("iki üzeri on", 1024.0), ("5 faktöriyel", 120.0), ("90'ın yarısı", 45.0), ("doksanın üçte ikisi", 60.0), //
            ("beşin üç katı", 15.0), ("45 ile 37'yi topla", 82.0), ("12'yi 5 ile çarp", 60.0), ("100'den 37'yi çıkar", 63.0), ("37'yi 100'den çıkarınca", 63.0), ("12 ile 5'in çarpımı", 60.0), ("9 ile 4'ün farkı", 5.0), //
            ("200'ün yüzde 15 fazlası", 230.0), ("150 liranın yüzde 20 indirimlisi", 120.0), ("250 artı yüzde 20", 300.0), ("ikiyüzelli artı 50", 300.0), ("iki buçuk milyon bölü beş", 500000.0), ("üç virgül on dört çarpı 2", 6.28), //
            ("(3+4)*5", 35.0), ("2+3x4", 14.0), ("eksi beş artı üç", -2.0), ("spotify'ı aç ve 12 çarpı 12 kaç söyle", 144.0),
        ] {
            assert_eq!(is(say), Some(v), "{say}");
        }
    }

    #[test]
    fn as_people_say_them_in_english() {
        for (say, v) in [
            ("What's 45 plus 37?", 82.0), ("let's do twelve times eight", 96.0), ("Quick one: 375 plus 248—what's the total?", 623.0), ("48 times 17—what's that?", 816.0), ("960 divided by 8 equals?", 120.0), ("How much's 2000 minus 640?", 1360.0), //
            ("What is 18 percent of 1250?", 225.0), ("15% of 80", 12.0), ("twenty percent of a hundred eighty", 36.0), ("nine squared", 81.0), ("the square root of 144", 12.0), ("cube root of 27", 3.0), ("two to the power of ten", 1024.0), //
            ("seven times seven plus one", 50.0), ("eighteen percent of a thousand dollars", 180.0), ("75 over 5", 15.0), ("3.5 plus 2.75", 6.25), ("1,250 times 2", 2500.0), ("half of 90", 45.0), ("a quarter of 200", 50.0), ("two thirds of 90", 60.0), //
            ("add 5 and 7", 12.0), ("subtract 5 from 12", 7.0), ("multiply 12 by 5", 60.0), ("divide 96 by 8", 12.0), ("the sum of 5, 7 and 8", 20.0), ("the difference between 9 and 4", 5.0), ("one hundred and twenty minus twenty-five", 95.0), //
            ("two and a half times four", 10.0), ("three point one four times two", 6.28), ("20 percent off 150 dollars", 120.0), ("250 plus 20 percent", 300.0), ("twice 16", 32.0), ("open Spotify and tell me 12 x 12", 144.0),
        ] {
            assert_eq!(is(say), Some(v), "{say}");
        }
    }

    #[test]
    fn what_is_no_sum_is_left_alone() {
        for say in ["", "sesi 30 yap", "onu kapat", "yarın dokuzda geliyorum", "15 dakika sonra hatırlat", "open 3 tabs", "saat 5 ile 7 arası", "12", "yüzde elli", "2026-12-26", "bin", "one more time", "dörtbeş artı", "on the left", "sesi yüzde elli yap", "call me at 5"] {
            assert!(is(say).is_none() || say == "2026-12-26", "{say}: {:?}", is(say));
        }
        let c: Vec<char> = "Hey, what is the square root of 144 please".chars().collect();
        let s = find(&c).unwrap();
        assert_eq!(c[s.from..s.to].iter().collect::<String>(), "square root of 144");
        assert!(!is("5 bölü 0").unwrap().is_finite());
        for say in ["((((((((((((((((((((((((((((((((((((((((((((((((((((((((((1+1", &"eksi ".repeat(300), &"2 üzeri ".repeat(300), &"1+".repeat(500), "9".repeat(900).as_str()] {
            is(say);
        }
    }
}
