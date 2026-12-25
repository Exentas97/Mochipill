use crate::features::calendar::{self, Day};

// words and who said them, all old enough to belong to everyone
const QUOTES: [(&str, &str); 37] = [
    ("Fortune favours the bold.", "Virgil"),
    ("All's well that ends well.", "William Shakespeare"),
    ("To err is human, to forgive divine.", "Alexander Pope"),
    ("The unexamined life is not worth living.", "Socrates"),
    ("Actions speak louder than words.", "English proverb"),
    ("Lost time is never found again.", "Benjamin Franklin"),
    ("Simplify, simplify.", "Henry David Thoreau"),
    ("Seize the day.", "Horace"),
    ("Drop by drop, a lake is made.", "Turkish proverb"),
    ("The early bird catches the worm.", "English proverb"),
    ("Brevity is the soul of wit.", "William Shakespeare"),
    ("A thing of beauty is a joy for ever.", "John Keats"),
    ("The sun is new each day.", "Heraclitus"),
    ("Rome was not built in a day.", "Old proverb"),
    ("While we wait for life, life passes.", "Seneca"),
    ("Forever is composed of nows.", "Emily Dickinson"),
    ("I think, therefore I am.", "Ren\u{e9} Descartes"),
    ("Fall seven times, stand up eight.", "Japanese proverb"),
    ("Where there's a will, there's a way.", "English proverb"),
    ("Little strokes fell great oaks.", "Benjamin Franklin"),
    ("Trust thyself.", "Ralph Waldo Emerson"),
    ("Dripping water hollows out stone.", "Ovid"),
    ("Patience is the key to relief.", "Arabic proverb"),
    ("A rolling stone gathers no moss.", "Old proverb"),
    ("No legacy is so rich as honesty.", "William Shakespeare"),
    (
        "If winter comes, can spring be far behind?",
        "Percy Bysshe Shelley",
    ),
    ("Know thyself.", "Written at Delphi"),
    ("Great oaks from little acorns grow.", "English proverb"),
    ("Well done is better than well said.", "Benjamin Franklin"),
    ("Hope is the thing with feathers.", "Emily Dickinson"),
    ("I came, I saw, I conquered.", "Julius Caesar"),
    ("Even monkeys fall from trees.", "Japanese proverb"),
    ("Necessity is the mother of invention.", "English proverb"),
    ("Slow and steady wins the race.", "Aesop"),
    ("The child is father of the man.", "William Wordsworth"),
    ("Make haste slowly.", "Augustus"),
    ("Many hands make light work.", "English proverb"),
];

pub fn of(day: Day) -> (&'static str, &'static str) {
    QUOTES[calendar::number(day).rem_euclid(QUOTES.len() as i32) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_day_has_another_one_that_fits() {
        let day = |day| {
            of(Day {
                year: 2026,
                month: 12,
                day,
            })
        };
        assert!((1..31).all(|d| day(d) != day(d + 1)));
        assert_eq!(day(25), day(25));
        for (words, by) in QUOTES {
            assert!(words.len() <= 44 && by.len() <= 24, "{words}");
        }
    }
}
