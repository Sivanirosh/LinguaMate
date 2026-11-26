pub struct Example {
    pub passage: &'static str,
    pub phrase: &'static str,
    pub meaning: &'static str,
}

const OPENING: &str = "Als Gregor Samsa eines Morgens";

pub const EXAMPLES: &[Example] = &[
    Example {
        passage: OPENING,
        phrase: "eines Morgens",
        meaning: "one morning",
    },
    Example {
        passage: OPENING,
        phrase: "unruhigen Träumen",
        meaning: "uneasy, troubled dreams",
    },
    Example {
        passage: OPENING,
        phrase: "erwachte",
        meaning: "woke up",
    },
    Example {
        passage: OPENING,
        phrase: "fand er sich",
        meaning: "found himself; discovered that he was",
    },
    Example {
        passage: OPENING,
        phrase: "ungeheueren Ungeziefer",
        meaning: "a monstrous verminous creature; the German leaves the exact creature unspecified",
    },
    Example {
        passage: OPENING,
        phrase: "verwandelt",
        meaning: "transformed; changed into another form",
    },
    Example {
        passage: OPENING,
        phrase: "panzerartig harten Rücken",
        meaning: "a back as hard as armour",
    },
    Example {
        passage: OPENING,
        phrase: "gewölbten",
        meaning: "rounded; bulging outward",
    },
    Example {
        passage: OPENING,
        phrase: "Bettdecke",
        meaning: "bedcover; the blanket covering him",
    },
    Example {
        passage: OPENING,
        phrase: "zum gänzlichen Niedergleiten bereit",
        meaning: "about to slide off completely",
    },
    Example {
        passage: OPENING,
        phrase: "kläglich dünnen",
        meaning: "pitifully thin",
    },
    Example {
        passage: OPENING,
        phrase: "flimmerten",
        meaning: "flickered; moved in a trembling blur before his eyes",
    },
    Example {
        passage: OPENING,
        phrase: "hilflos",
        meaning: "helplessly",
    },
    Example {
        passage: "»Was ist",
        phrase: "Was ist mit mir geschehen?",
        meaning: "What has happened to me?",
    },
    Example {
        passage: "»Was ist",
        phrase: "wohlbekannten",
        meaning: "very familiar; well known to him",
    },
    Example {
        passage: "»Was ist",
        phrase: "Musterkollektion von Tuchwaren",
        meaning: "a collection of fabric samples for his sales work",
    },
    Example {
        passage: "»Was ist",
        phrase: "Reisender",
        meaning: "a travelling salesman, rather than a traveller on holiday",
    },
    Example {
        passage: "»Was ist",
        phrase: "vor kurzem",
        meaning: "a short time ago; recently",
    },
    Example {
        passage: "»Was ist",
        phrase: "vergoldeten Rahmen",
        meaning: "a gilded picture frame",
    },
    Example {
        passage: "»Was ist",
        phrase: "Pelzmuff",
        meaning: "a fur hand-warmer, worn with both hands inside",
    },
    Example {
        passage: "Gregors Blick",
        phrase: "das trübe Wetter",
        meaning: "the dull, gloomy weather",
    },
    Example {
        passage: "Gregors Blick",
        phrase: "weiterschliefe",
        meaning: "went back to sleep; continued sleeping",
    },
    Example {
        passage: "Gregors Blick",
        phrase: "gänzlich undurchführbar",
        meaning: "completely impossible to do",
    },
    Example {
        passage: "Gregors Blick",
        phrase: "ließ erst ab",
        meaning: "only stopped trying",
    },
    Example {
        passage: "»Ach Gott,",
        phrase: "Tag aus, Tag ein",
        meaning: "day in, day out; every single day",
    },
    Example {
        passage: "»Ach Gott,",
        phrase: "Zuganschlüsse",
        meaning: "train connections; the onward trains he needs to catch",
    },
    Example {
        passage: "»Ach Gott,",
        phrase: "Der Teufel soll das alles holen!",
        meaning: "To hell with it all! An expression of frustration.",
    },
    Example {
        passage: "»Ach Gott,",
        phrase: "Kälteschauer",
        meaning: "cold shivers; chills running through his body",
    },
];

pub fn normalize(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::{Book, SAMPLE};

    #[test]
    fn every_example_matches_its_actual_paragraph_in_the_epub() {
        let book = Book::from_epub(SAMPLE).unwrap();
        let resource = &book.resources[&book.contents[1].location.path];
        let doc =
            roxmltree::Document::parse(std::str::from_utf8(&resource.bytes).unwrap()).unwrap();
        let paragraphs: Vec<String> = doc
            .descendants()
            .filter(|n| n.has_tag_name("p"))
            .map(|n| {
                normalize(
                    &n.descendants()
                        .filter(|n| n.is_text())
                        .filter_map(|n| n.text())
                        .collect::<String>(),
                )
            })
            .collect();
        for example in EXAMPLES {
            let matches: Vec<_> = paragraphs
                .iter()
                .filter(|p| p.starts_with(example.passage) && p.contains(example.phrase))
                .collect();
            assert_eq!(
                matches.len(),
                1,
                "{} must match exactly one contextual passage",
                example.phrase
            );
        }
    }
}
