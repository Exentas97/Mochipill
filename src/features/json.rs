// just enough to walk through what another program answers
#[derive(Debug, PartialEq)]
pub enum Json {
    Text(String),
    List(Vec<Json>),
    Map(Vec<(String, Json)>),
    // numbers and the like, which nobody here needs
    Other,
}

const DEEPEST: usize = 64;

impl Json {
    pub fn read(text: &str) -> Option<Self> {
        let mut reader = Reader(text.trim_start_matches('\u{feff}'));
        let value = reader.value(0)?;
        reader.space();
        reader.0.is_empty().then_some(value)
    }

    pub fn get(&self, name: &str) -> &Self {
        match self {
            Self::Map(all) => all.iter().find(|(n, _)| n == name).map(|(_, v)| v),
            _ => None,
        }
        .unwrap_or(&Self::Other)
    }

    pub fn text(&self) -> &str {
        match self {
            Self::Text(text) => text,
            _ => "",
        }
    }

    pub fn list(&self) -> &[Self] {
        match self {
            Self::List(list) => list,
            _ => &[],
        }
    }
}

struct Reader<'a>(&'a str);

impl Reader<'_> {
    fn space(&mut self) {
        self.0 = self.0.trim_start();
    }

    fn eat(&mut self, sign: char) -> Option<()> {
        self.space();
        self.0 = self.0.strip_prefix(sign)?;
        Some(())
    }

    fn value(&mut self, deep: usize) -> Option<Json> {
        self.space();
        match self.0.chars().next()? {
            _ if deep > DEEPEST => None,
            '"' => self.text().map(Json::Text),
            '[' => self.items('[', ']', |r| r.value(deep + 1)).map(Json::List),
            '{' => {
                let pair = |r: &mut Self| {
                    r.space();
                    let name = r.text()?;
                    r.eat(':')?;
                    Some((name, r.value(deep + 1)?))
                };
                self.items('{', '}', pair).map(Json::Map)
            }
            _ => {
                let word = |c: char| c.is_ascii_alphanumeric() || "+-.".contains(c);
                let rest = self.0.trim_start_matches(word);
                let any = rest.len() < self.0.len();
                self.0 = rest;
                any.then_some(Json::Other)
            }
        }
    }

    fn items<T>(
        &mut self,
        open: char,
        close: char,
        mut item: impl FnMut(&mut Self) -> Option<T>,
    ) -> Option<Vec<T>> {
        self.eat(open)?;
        let mut all = Vec::new();
        if self.eat(close).is_some() {
            return Some(all);
        }
        loop {
            all.push(item(self)?);
            if self.eat(close).is_some() {
                return Some(all);
            }
            self.eat(',')?;
        }
    }

    fn text(&mut self) -> Option<String> {
        let mut letters = self.0.strip_prefix('"')?.chars();
        let mut text = String::new();
        loop {
            match letters.next()? {
                '"' => break,
                '\\' => text.push(match letters.next()? {
                    'n' => '\n',
                    't' => '\t',
                    'r' | 'b' | 'f' => ' ',
                    'u' => {
                        let code = letters.as_str().get(..4)?;
                        letters = letters.as_str()[4..].chars();
                        let code = u32::from_str_radix(code, 16).ok()?;
                        char::from_u32(code).unwrap_or('\u{fffd}')
                    }
                    other => other,
                }),
                other => text.push(other),
            }
        }
        self.0 = letters.as_str();
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_programs_answer() {
        let text =
            r#" {"Text":"a \"b\" \u00B0C","n":-1.5e3,"on":true,"Children":[{"Text":"in"},[]]} "#;
        let json = Json::read(text).unwrap();
        assert_eq!(json.get("Text").text(), "a \"b\" \u{b0}C");
        assert_eq!(json.get("n"), &Json::Other);
        assert_eq!(json.get("Children").list()[0].get("Text").text(), "in");
        assert_eq!(json.get("nothing").get("here").text(), "");
    }

    #[test]
    fn broken_text_is_turned_down() {
        for text in [
            "",
            "{",
            "[1,",
            "{\"a\"}",
            "\"\\u12",
            "\"\\u00é",
            "<html>",
            "[1] 2",
        ] {
            assert_eq!(Json::read(text), None, "{text}");
        }
        assert_eq!(Json::read(&"[".repeat(100_000)), None);
    }
}
