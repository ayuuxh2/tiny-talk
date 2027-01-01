fn word(input: &str) -> String {
    let common = match input {
        "मैं" => "main",
        "में" => "mein",
        "है" => "hai",
        "हैं" => "hain",
        "हूँ" | "हूं" => "hoon",
        "नहीं" => "nahi",
        "और" => "aur",
        "यह" => "yeh",
        "वह" => "woh",
        "एक" => "ek",
        "भी" => "bhi",
        "क्या" => "kya",
        "क्यों" => "kyun",
        "लिए" => "liye",
        "मुझे" => "mujhe",
        "आप" => "aap",
        "कैसे" => "kaise",
        "हुआ" => "hua",
        "गया" => "gaya",
        "रहा" => "raha",
        "करना" => "karna",
        "करने" => "karne",
        "करो" => "karo",
        "अपना" => "apna",
        "अभी" => "abhi",
        "अच्छा" => "achha",
        "देना" => "dena",
        "भेज" => "bhej",
        "सुबह" => "subah",
        "बाद" => "baad",
        "आज" => "aaj",
        _ => "",
    };
    if !common.is_empty() {
        return common.into();
    }
    let mut out = String::new();
    let mut pending = false;
    let mut letters = input.chars().peekable();
    while let Some(c) = letters.next() {
        let consonant = match c {
            'क' => "k",
            'ख' => "kh",
            'ग' => "g",
            'घ' => "gh",
            'ङ' => "ng",
            'च' => "ch",
            'छ' => "chh",
            'ज' => "j",
            'झ' => "jh",
            'ञ' => "ny",
            'ट' | 'त' => "t",
            'ठ' | 'थ' => "th",
            'ड' | 'द' => "d",
            'ढ' | 'ध' => "dh",
            'ण' | 'न' => "n",
            'प' => "p",
            'फ' => "ph",
            'ब' => "b",
            'भ' => "bh",
            'म' => "m",
            'य' => "y",
            'र' => "r",
            'ल' | 'ळ' => "l",
            'व' => "v",
            'श' | 'ष' => "sh",
            'स' => "s",
            'ह' => "h",
            'क़' => "q",
            'ख़' => "kh",
            'ग़' => "gh",
            'ज़' => "z",
            'ड़' => "d",
            'ढ़' => "dh",
            'फ़' => "f",
            'य़' => "y",
            _ => "",
        };
        if !consonant.is_empty() {
            if pending {
                out.push('a')
            }
            let sound = if letters.peek() == Some(&'़') {
                letters.next();
                match c {
                    'फ' => "f",
                    'ज' => "z",
                    'क' => "q",
                    _ => consonant,
                }
            } else {
                consonant
            };
            out.push_str(sound);
            pending = true;
            continue;
        }
        if pending && matches!(c, 'अ'..='औ' | 'ं' | 'ँ' | 'ः') {
            out.push('a')
        }
        pending = false;
        out.push_str(match c {
            'अ' => "a",
            'आ' => "aa",
            'ा' => "a",
            'इ' | 'ि' | 'ी' | 'ई' => "i",
            'उ' | 'ु' => "u",
            'ऊ' | 'ू' => "oo",
            'ऋ' | 'ृ' => "ri",
            'ए' | 'े' | 'ॅ' | 'ऍ' => "e",
            'ऐ' | 'ै' => "ai",
            'ओ' | 'ो' | 'ॉ' | 'ऑ' => "o",
            'औ' | 'ौ' => "au",
            'ं' | 'ँ' => "n",
            'ः' => "h",
            '्' | '़' => "",
            '।' | '॥' => ".",
            'ॐ' => "om",
            '०'..='९' => {
                out.push((b'0' + (c as u32 - 0x966) as u8) as char);
                continue;
            }
            _ => {
                out.push(c);
                continue;
            }
        });
    }
    out
}

pub fn convert(text: &str) -> String {
    let mut out = String::new();
    let mut hindi = String::new();
    for c in text.chars() {
        if ('अ'..='ह').contains(&c) || ('़'..='य़').contains(&c) || matches!(c, 'ं' | 'ँ' | 'ः')
        {
            hindi.push(c);
        } else {
            out.push_str(&word(&hindi));
            hindi.clear();
            if ('।'..='९').contains(&c) {
                out.push_str(&word(&c.to_string()))
            } else {
                out.push(c)
            }
        }
    }
    out + &word(&hindi)
}

#[test]
fn mixed() {
    assert_eq!(
        convert("कल सुबह meeting के बाद मुझे report भेज देना।"),
        "kal subah meeting ke baad mujhe report bhej dena."
    );
}
