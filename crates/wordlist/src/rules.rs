//! The tables behind the lists (ADR-28): which WordNet categories become which kinds, which
//! fields and families of words are left out, and the rules for mass and plain nouns.

/// The frequency band: SCOWL levels, lowest (most common) to highest (rarest) kept. Below it
/// are the words everyone says all day (dull as a name), above it words few readers know.
pub const LEVEL_BAND: std::ops::RangeInclusive<u8> = 20..=35;

/// The length of a word, in letters.
pub const LENGTH: std::ops::RangeInclusive<usize> = 3..=12;

/// How many of a noun's first senses give it kinds. The first must survive the filters, or the
/// word is dropped (a body part with a rare artifact sense stays dropped); a later sense adds
/// kinds other than creature and person. Reading more than the first added more noise than
/// kinds (`barrel` a place, `squirrel` a material).
pub const NOUN_SENSES: usize = 1;

/// How many of a verb's first senses give it uses. The first must survive; a later one adds
/// the uses of its frames (a verb is often intransitive in one sense and transitive in
/// another).
pub const VERB_SENSES: usize = 3;

/// Noun lexicographer files and the kind each gives. Files not listed are left out:
/// `act`, `event` and `communication` (actions, happenings and messages read as noise),
/// `noun.Tops` (the roots), `body`, `food`, `group` (institutions, peoples), `possession`
/// (money, commerce), `quantity`, `relation`, `process`, `shape`.
pub const NOUN_KINDS: &[(&str, &str)] = &[
    ("noun.animal", "creature"),
    ("noun.person", "person"),
    ("noun.artifact", "object"),
    ("noun.location", "place"),
    ("noun.plant", "nature"),
    ("noun.object", "nature"),
    ("noun.phenomenon", "nature"),
    ("noun.substance", "material"),
    ("noun.time", "time"),
    ("noun.feeling", "abstract"),
];

/// An artifact below one of these is also a place (`tower`, `harbor`, `street`).
pub const PLACE_ARTIFACTS: &[&str] = &["structure", "building", "way", "room", "area"];

/// A natural object below one of these is also a place (`moon`, `sea`, `river`, `valley`).
pub const LARGE_NATURE: &[&str] = &[
    "body of water",
    "geological formation",
    "land",
    "celestial body",
    "forest",
];

/// Artifacts and built places below these are evocative, so not `plain`: they may head a
/// phrase ("Lanterns of Ash", "Daughters of the Tower"). Every other object or place is plain.
pub const EVOCATIVE: &[&str] = &[
    "musical instrument",
    "jewelry",
    "lamp",
    "light source",
    "bell",
    "timepiece",
    "mirror",
    "crown",
    "regalia",
    "ship",
    "sailing vessel",
    "sculpture",
    "monument",
    "castle",
    "tower",
    "temple",
    "church",
    "cathedral",
    "palace",
    "fortress",
    "bridge",
    "ruins",
    "lighthouse",
    "cemetery",
    "tomb",
    "garden",
    "harbor",
    "mill",
    "cave",
    "fountain",
    "scientific instrument",
    "ornament",
    "gate",
];

/// A time noun must be below one of these: a stretch or point of time, not every duration
/// or rate WordNet files under time.
pub const TIME_FAMILIES: &[&str] = &[
    "time period",
    "time of day",
    "cosmic time",
    "geological time",
    "time unit",
    "time interval",
    "point in time",
];

/// A time noun below one of these is a mass noun (`midnight`, `dusk`, `eon`, `equinox`);
/// every other time noun is countable (`hour`, `season`, `year`, `century`).
pub const MASS_TIME: &[&str] = &["time of day", "cosmic time", "geological time"];

/// A time noun below one of these is plain (`weekend`, `overtime`, `monday`).
pub const PLAIN_TIME: &[&str] = &[
    "weekday",
    "weekend",
    "day of the week",
    "working time",
    "workday",
    "holiday",
];

/// A phenomenon below one of these is countable (`storm`, `wave`); other phenomena are mass
/// nouns (`fog`, `snow`, `thunder`).
pub const COUNTABLE_PHENOMENA: &[&str] = &["storm", "wave", "flood", "wind", "bolt", "disturbance"];

/// Nouns below one of these are left out, whatever their file.
pub const EXCLUDED_NOUN_FAMILIES: &[&str] = &[
    "weapon",
    "weapon system",
    "explosive",
    "drug",
    "drug of abuse",
    "narcotic",
    "intoxicant",
    "alcohol",
    "poison",
    "disease",
    "illness",
    "symptom",
    "injury",
    "wound",
    "body fluid",
    "body waste",
    "excretion",
    "sexual activity",
    "sex organ",
    "money",
    "medium of exchange",
    "payment",
    "tax",
    "crime",
    "criminal",
    "offender",
    "contract",
    "legal document",
    "medical practitioner",
    "lawyer",
    "religion",
    "enemy",
    "oppressor",
    "person of color",
    "race",
    "foreigner",
    "ethnic group",
    "ghetto",
    "slum",
    "sweatshop",
    "prison",
    "penal institution",
    "brothel",
];

/// Fields of WordNet's domain topics whose words are left out, for every part of speech.
pub const EXCLUDED_DOMAINS: &[&str] = &[
    "law",
    "medicine",
    "pathology",
    "anatomy",
    "physiology",
    "obstetrics",
    "psychiatry",
    "psychology",
    "psychoanalysis",
    "economics",
    "finance",
    "banking",
    "commerce",
    "business",
    "computer science",
    "computing",
    "linguistics",
    "grammar",
    "phonetics",
    "mathematics",
    "statistics",
    "logic",
    "geometry",
    "chemistry",
    "biochemistry",
    "genetics",
    "physics",
    "electronics",
    "electricity",
    "sport",
    "military",
    "pharmacology",
    "surgery",
    "dentistry",
    "veterinary medicine",
    "religion",
];

/// A definition that starts with one of these labels in parentheses is left out: slang,
/// slurs, regional or dated words and trademarks.
pub const EXCLUDED_LABELS: &[&str] = &[
    "slang",
    "vulgar",
    "offensive",
    "derogatory",
    "slur",
    "disparaging",
    "pejorative",
    "insulting",
    "obscene",
    "informal",
    "euphemistic",
    "euphemism",
    "rude",
    "dialect",
    "dated",
    "trademark",
    "yiddish",
    "british",
    "scottish",
    "scots",
    "irish",
    "australian",
    "canadian",
    "south african",
    "military",
    "law",
];

/// WordNet lexicographer files of verbs that are left out: body functions, eating, buying and
/// selling, being and having, weather, contests, and the social and mental verbs (`arrest`,
/// `arbitrate`, `ascertain`), which read as legal or technical.
pub const EXCLUDED_VERB_FILES: &[&str] = &[
    "verb.consumption",
    "verb.possession",
    "verb.stative",
    "verb.weather",
    "verb.competition",
    "verb.social",
    "verb.cognition",
];

/// Frames (WordNet's `subcat`) of a verb with a thing as its object: `Somebody ----s
/// something`, `Something ----s something`.
pub const TRANSITIVE_FRAMES: &[&str] = &["vtai", "vtii"];

/// Frames of a verb with no object: `Somebody ----s`, `Something ----s`.
pub const INTRANSITIVE_FRAMES: &[&str] = &["via", "vii"];

/// Frames that mark a verb as one that gives (`Somebody ----s somebody something`,
/// `Somebody ----s something to somebody`: `give`, `send`, `convey`). They only make it
/// transitive: WordNet gives them to `convey`, `leak`, `acknowledge` and `forgive`, which read
/// wrong with "me" and a place ("Beam Me the Coast"), and gives none to `bring` or `sing`, which
/// read well. What decides is [`GIVING_VERBS`] (ADR-31).
pub const GIVING_FRAMES: &[&str] = &["ditransitive", "vtai-to"];

/// The verbs with the `giving` use, written by hand (ADR-31): they read well in "Send Me the
/// Mountain", which hands a place over. A verb on it that is a word of the lists gets `giving` and
/// `transitive`, and skips the frequency floor and the verb files left out above, which would
/// drop most of them (`give`, `show`, `tell`, `hand`, `lend`, `teach` are common or verbs of
/// possession and communication). Every other verb loses `giving` and keeps what its frames say.
/// Core's tests carry a copy of this list.
pub const GIVING_VERBS: &[&str] = &[
    "bring", "give", "show", "send", "tell", "sing", "hand", "lend", "offer", "teach", "grant",
    "fetch", "read", "write",
];

/// The rarest SCOWL level a plural may have to stay (ADR-31). SCOWL's levels run 10, 20, 35, 40,
/// 50, 55, 60, 70, 80: up to 40 are the words most dictionaries and writers use (`painters`,
/// `surfers`, `bagpipes`); from 50 on are the rare ones (`livestocks`, `furnitures`, `wartimes`,
/// `suburbias`, `aardvarks`). A noun whose plural is rarer is written without one, so it is
/// a mass noun.
pub const PLURAL_MAX_LEVEL: u8 = 40;

/// Nouns whose plural SCOWL rates as ordinary but nobody writes, as mass words (`cosmoses`,
/// `countrysides`, `decors`, `tinsels`). They get no plural, like the rare ones. Short on
/// purpose: a word that is only rare belongs to the level rule.
pub const NO_PLURAL: &[&str] = &[
    "cosmos",
    "countryside",
    "stratosphere",
    "decor",
    "tinsel",
    "filigree",
    "bedrock",
];

/// A person noun must be below one of these: the travelers, believers, performers and
/// fantastic beings that read well in a name, not every job and relation (`accountant`,
/// `colleague`, `tenant`). Persons are the likeliest place for a slur, so this list is
/// short on purpose.
pub const PERSON_FAMILIES: &[&str] = &[
    "traveler",
    "wayfarer",
    "religious",
    "entertainer",
    "poet",
    "artist",
    "occultist",
    "sailor",
    "mariner",
    "ruler",
    "aristocrat",
    "noble",
    "outcast",
    "orphan",
    "widow",
    "bride",
    "hunter",
    "shepherd",
    "champion",
    "hero",
    "saint",
    "wise man",
    "visionary",
    "dreamer",
    "imaginary being",
    "mythical being",
    "supernatural being",
    "spirit",
    "juvenile",
    "woman",
    "man",
    "hermit",
    "recluse",
    "lover",
    "mourner",
    "exile",
    "fugitive",
    "rebel",
    "musician",
];

/// An artifact or built place that is not evocative must be below one of these to be kept,
/// as a plain noun: the everyday things and places (`jacket`, `suitcase`, `street`, `motel`).
/// Other artifacts (`turbine`, `electrode`, `serviette`) are left out.
pub const EVERYDAY: &[&str] = &[
    "clothing",
    "furniture",
    "vehicle",
    "container",
    "tool",
    "toy",
    "building",
    "way",
    "room",
    "shop",
    "housing",
    "footwear",
    "covering",
];

/// A phenomenon must be below one of these: weather, light and fire, not every "force" or
/// "attraction".
pub const PHENOMENA: &[&str] = &[
    "atmospheric phenomenon",
    "weather",
    "precipitation",
    "wind",
    "light",
    "fire",
    "vapor",
    "flood",
    "natural phenomenon",
    "cloud",
    "radiance",
    "rainbow",
];

/// Plants below these are food crops, left out (`broccoli`, `banana`); flowers, trees and
/// herbs stay.
pub const EXCLUDED_PLANTS: &[&str] = &[
    "vegetable",
    "edible fruit",
    "edible nut",
    "legume",
    "cereal",
    "produce",
    "root vegetable",
    "grain",
    "oilseed",
];

/// Substances below these are chemistry, biology or animal parts, left out (`ammonia`,
/// `enzyme`, `cowhide`); metals, minerals and the like stay.
pub const EXCLUDED_SUBSTANCES: &[&str] = &[
    "protein",
    "enzyme",
    "hormone",
    "vitamin",
    "carbohydrate",
    "antibody",
    "pesticide",
    "detergent",
    "solvent",
    "fertilizer",
    "body substance",
    "fur",
    "leather",
    "pelt",
    "hide",
    "gas",
    "chemical",
    "drug",
];

/// Adjectives with one of these endings are left out: participles (`assigned`, `entangled`,
/// `exhausting`) and the `-able`, `-ive` and `-ical` families (`adjustable`, `disruptive`,
/// `astronomical`) read as report words, not as names.
pub const EXCLUDED_ADJECTIVE_ENDINGS: &[&str] = &[
    "ed", "ing", "able", "ible", "ive", "ical", "ular", "ary", "th",
];

/// Adverbs must end like this: the other manner adverbs (`flop`, `retail`, `piano`, `bareback`)
/// are clipped nouns or words from music and trade, not words to put before a verb.
pub const ADVERB_ENDING: &str = "ly";

/// Verbs with one of these endings are left out (`digitize`, `amalgamate`, `electrify`): the
/// Latin-based verbs that read as technical or legal.
pub const EXCLUDED_VERB_ENDINGS: &[&str] = &["ize", "ise", "ify", "ate"];

/// The band nouns are first read in: the common end is lowered to level 10, and
/// [`COMMON_KINDS`] decides who may stay there.
pub const NOUN_BAND: std::ops::RangeInclusive<u8> = 10..=40;

/// Nouns of these (main) kinds may be as common as level 10: `wolf`, `moon`, `fire`, `winter`.
/// Everyday objects, places, persons and feelings must be at level 20 or above, or they read as
/// dull.
pub const COMMON_KINDS: &[&str] = &["creature", "nature", "material", "time"];

/// The band verbs are read in: verbs may be as common as level 10, since a common verb
/// (`sleep`, `wake`, `fall`) is no duller than a rare one; the blocklist takes the bland ones
/// (`go`, `make`, `get`).
pub const VERB_BAND: std::ops::RangeInclusive<u8> = 10..=35;

/// Verbs at level 10 are kept only from these files: `sleep`, `fall`, `weep`, not `add`,
/// `call`, `look`.
pub const COMMON_VERB_FILES: &[&str] = &["verb.motion", "verb.body", "verb.emotion"];

/// A verb whose most common sense is defined like this is made from a noun (`submarine`,
/// `peroxide`, `glamour`), not a word for an action: left out.
pub const DENOMINAL_GLOSSES: &[&str] = &[
    "apply ",
    "provide ",
    "cover ",
    "furnish ",
    "treat ",
    "supply ",
    "fit ",
    "coat ",
    "convert ",
    "turn into",
    "make into",
    "equip ",
    "decorate ",
    "shape ",
    "give a ",
    "give the ",
    "cause to be",
    "become ",
    "form ",
];

/// An adjective whose definition has one of these words describes a body as fat, thin, soft or
/// ugly (`flabby`, `obese`, `scrawny`): body-shaming, left out. Illness of the mind stays
/// (`paranoid` is a band name).
pub const BODY_SHAMING_WORDS: &[&str] = &[
    "obese",
    "overweight",
    "fatty",
    "excess fat",
    "flabby",
    "out of condition",
    "scrawny",
    "skinny",
    "ugly",
    "unattractive",
    "unpleasing to the eye",
    "deformed",
    "misshapen",
];

/// What an adjective describes, in the order classes are written (ADR-30). Core's fit table
/// says which nouns each class goes with.
pub const CLASS_ORDER: [&str; 9] = [
    "light",
    "temperature",
    "texture",
    "sound",
    "age",
    "size",
    "mood",
    "character",
    "sacred",
];

/// First source of an adjective's classes: the attribute WordNet gives the adjective (`cold`
/// is a value of `temperature`), through its head when it is a satellite. Each attribute noun
/// maps to classes; an adjective with an attribute that is not here has none from this
/// source.
pub const ATTRIBUTE_CLASSES: &[(&str, &[&str])] = &[
    // light: colour and brightness
    ("color", &["light"]),
    ("colour", &["light"]),
    ("hue", &["light"]),
    ("chromaticity", &["light"]),
    ("luminosity", &["light"]),
    ("brightness", &["light"]),
    ("lightness", &["light"]),
    ("light", &["light"]),
    ("complexion", &["light"]),
    ("opacity", &["light"]),
    ("clearness", &["light"]),
    // temperature
    ("temperature", &["temperature"]),
    // texture: surface and substance
    ("texture", &["texture"]),
    ("hardness", &["texture"]),
    ("wetness", &["texture"]),
    ("solidity", &["texture"]),
    ("substantiality", &["texture"]),
    ("state of matter", &["texture"]),
    ("thickness", &["texture"]),
    ("curliness", &["texture"]),
    ("breakableness", &["texture"]),
    ("absorbency", &["texture"]),
    ("cleanness", &["texture"]),
    // sound
    ("pitch", &["sound"]),
    ("volume", &["sound"]),
    ("loudness", &["sound"]),
    ("audibility", &["sound"]),
    // age: time and decay
    ("age", &["age"]),
    ("maturity", &["age"]),
    ("staleness", &["age"]),
    ("currentness", &["age"]),
    ("permanence", &["age"]),
    ("timing", &["age"]),
    // size: size and shape
    ("size", &["size"]),
    ("stature", &["size"]),
    ("height", &["size"]),
    ("length", &["size"]),
    ("width", &["size"]),
    ("breadth", &["size"]),
    ("depth", &["size"]),
    ("shape", &["size"]),
    ("fullness", &["size"]),
    // mood: feeling and atmosphere
    ("emotionality", &["character"]),
    ("cheerfulness", &["mood"]),
    ("happiness", &["mood"]),
    ("fear", &["mood"]),
    ("alarm", &["mood"]),
    ("excitement", &["mood"]),
    ("animation", &["mood"]),
    ("liveliness", &["mood"]),
    ("playfulness", &["mood"]),
    ("pride", &["character"]),
    ("comfort", &["mood"]),
    // character: temperament and conduct
    ("boldness", &["character"]),
    ("courage", &["character"]),
    ("timidity", &["character"]),
    ("cowardice", &["character"]),
    ("honesty", &["character"]),
    ("sincerity", &["character"]),
    ("generosity", &["character"]),
    ("kindness", &["character"]),
    ("humaneness", &["character"]),
    ("loyalty", &["character"]),
    ("fidelity", &["character"]),
    ("obedience", &["character"]),
    ("courtesy", &["character"]),
    ("politeness", &["character"]),
    ("modesty", &["character"]),
    ("humility", &["character"]),
    ("ambition", &["character"]),
    ("acquisitiveness", &["character"]),
    ("intrusiveness", &["character"]),
    ("friendliness", &["character"]),
    ("sociability", &["character"]),
    ("gregariousness", &["character"]),
    ("carefulness", &["character"]),
    ("morality", &["character"]),
    ("evil", &["character"]),
    ("seriousness", &["character"]),
    ("honorableness", &["character"]),
    ("gluttony", &["character"]),
    // sacred: holy and profane
    ("piety", &["sacred"]),
    ("holiness", &["sacred"]),
    ("orthodoxy", &["sacred"]),
    ("virtue", &["sacred"]),
];

/// Second source: words in the definition of the adjective's first sense, for the ones whose
/// attribute gave no class. Only the part of the definition before the first `;` counts, without
/// what is in brackets, and at most the two classes whose words come first. A word ending in `*`
/// matches any word that starts with it. Few and plain on purpose: a wrong class puts an
/// adjective next to nouns it does not suit, a missing one only leaves the word out, and the
/// hand file settles the rest.
pub const DEFINITION_KEYWORDS: &[(&str, &[&str])] = &[
    (
        "light",
        &[
            "color",
            "colors",
            "colour",
            "colours",
            "colored",
            "coloured",
            "bright*",
            "dark",
            "darkness",
            "darkened",
            "glow*",
            "shining",
            "shimmer*",
            "gleam*",
            "sparkl*",
            "pale",
            "golden",
            "silver",
            "gold",
            "dim",
            "radiant",
            "luminous",
            "lustre",
            "luster",
            "sheen",
            "glitter*",
            "glisten*",
            "twilight",
            "sunlight",
            "moonlight",
            "illuminated",
            "shadow",
            "shadows",
            "shade",
            "shaded",
            "dusk",
            "gloom",
            "gloomy",
        ],
    ),
    (
        "temperature",
        &[
            "cold",
            "hot",
            "warm",
            "warmth",
            "cool",
            "cooled",
            "heat",
            "heated",
            "freezing",
            "frozen",
            "ice",
            "icy",
            "frost",
            "frosty",
            "chill",
            "chilly",
            "temperature",
            "snow",
            "snowy",
            "burning",
            "boiling",
            "scorching",
        ],
    ),
    (
        "texture",
        &[
            "rough",
            "smooth",
            "soft",
            "surface",
            "texture",
            "coarse",
            "liquid",
            "solid",
            "wet",
            "moist",
            "dry",
            "sticky",
            "slippery",
            "grease",
            "greasy",
            "sand",
            "sandy",
            "gritty",
            "rock",
            "rocks",
            "stone",
            "stones",
            "metal",
            "metallic",
            "wood",
            "wooden",
            "fur",
            "furry",
            "hair",
            "hairs",
            "hairy",
            "feather",
            "feathers",
            "brittle",
            "thick",
            "dust",
            "dusty",
            "mud",
            "muddy",
            "smoke",
            "foam",
            "bubbles",
            "juice",
            "lumps",
            "scales",
            "silk",
            "silky",
            "wool",
            "woolly",
            "crisp",
            "crumbling",
            "powder",
            "oil",
            "fluid",
            "glass",
            "glassy",
            "ash",
            "clay",
            "bark",
            "thorns",
            "thorny",
            "moss",
            "stuffed",
        ],
    ),
    (
        "sound",
        &[
            "sound",
            "sounds",
            "sounding",
            "noise",
            "noisy",
            "loud",
            "quiet",
            "silent",
            "silence",
            "voice",
            "voices",
            "music",
            "musical",
            "melody",
            "melodious",
            "tune",
            "song",
            "songs",
            "whisper",
            "whispering",
            "audible",
            "echo",
            "echoing",
            "roar",
            "roaring",
            "thunder",
            "hush",
            "hushed",
            "mute",
            "murmur",
        ],
    ),
    (
        "age",
        &[
            "old",
            "older",
            "young",
            "younger",
            "ancient",
            "age",
            "aged",
            "years",
            "decay",
            "decayed",
            "decaying",
            "rot",
            "rotten",
            "ruin",
            "ruined",
            "worn",
            "antique",
            "past",
            "prehistoric",
            "stale",
            "century",
            "centuries",
            "former",
            "primeval",
            "eternal",
            "everlasting",
            "elderly",
            "youthful",
            "juvenile",
            "outdated",
            "obsolete",
            "forgotten",
            "faded",
            "dated",
        ],
    ),
    (
        "size",
        &[
            "large", "small", "big", "tiny", "huge", "vast", "size", "sized", "long", "tall",
            "wide", "narrow", "shape", "shaped", "round", "rounded", "curved", "curving",
            "crooked", "bent", "flat", "square", "deep", "shallow", "enormous", "immense",
            "slender", "massive", "giant", "minute", "pointed", "oval", "twisted", "spiral",
            "angular", "slim",
        ],
    ),
    (
        "mood",
        &[
            "feeling",
            "feelings",
            "emotion",
            "emotions",
            "emotional",
            "sad",
            "sadness",
            "sorrow",
            "sorrowful",
            "happy",
            "happiness",
            "joy",
            "joyful",
            "anger",
            "angry",
            "fear",
            "fearful",
            "mood",
            "moody",
            "lonely",
            "lonesome",
            "calm",
            "tranquil",
            "peace",
            "peaceful",
            "anxiety",
            "anxious",
            "worry",
            "worried",
            "restless",
            "regret",
            "cheerful",
            "despair",
            "grief",
            "melancholy",
            "melancholic",
            "tender",
            "nostalgic",
            "wistful",
            "mournful",
            "weary",
            "sleepy",
            "dreamy",
            "eerie",
            "somber",
            "sombre",
            "mysterious",
            "uneasy",
            "serene",
            "gentle",
            "mellow",
            "delight",
            "weather",
            "storm",
            "stormy",
            "fog",
            "foggy",
            "mist",
            "misty",
            "rapture",
            "sullen",
            "dread",
            "horror",
            "excited",
            "excitement",
            "hopeful",
            "hope",
        ],
    ),
    (
        "character",
        &[
            "behavior",
            "behaviour",
            "conduct",
            "courage",
            "brave",
            "bravery",
            "bold",
            "boldly",
            "honest",
            "honesty",
            "cruel",
            "cruelty",
            "rude",
            "polite",
            "politeness",
            "deceive",
            "deceit",
            "deceitful",
            "deception",
            "dishonest",
            "arrogant",
            "arrogance",
            "greed",
            "greedy",
            "stubborn",
            "stubbornly",
            "loyal",
            "loyalty",
            "rebellious",
            "rebel",
            "defiant",
            "defiance",
            "curious",
            "boastful",
            "proud",
            "pride",
            "vain",
            "humble",
            "humility",
            "shy",
            "cunning",
            "wise",
            "foolish",
            "wicked",
            "evil",
            "devious",
            "mischievous",
            "insolent",
            "obedient",
            "obedience",
            "disobedient",
            "generous",
            "generosity",
            "selfish",
            "lazy",
            "kind",
            "kindness",
            "unkind",
            "reckless",
            "cowardly",
            "coward",
            "fearless",
            "temperament",
            "disposition",
        ],
    ),
    (
        "sacred",
        &[
            "holy",
            "sacred",
            "god",
            "gods",
            "divine",
            "saint",
            "saints",
            "religion",
            "religious",
            "blessed",
            "blessing",
            "curse",
            "cursed",
            "sin",
            "sins",
            "sinful",
            "profane",
            "profanity",
            "blasphemy",
            "blasphemous",
            "heaven",
            "heavenly",
            "hell",
            "hellish",
            "devil",
            "devilish",
            "demon",
            "demons",
            "angel",
            "angels",
            "angelic",
            "soul",
            "souls",
            "spiritual",
            "pious",
            "worship",
            "sacrilege",
            "sacrilegious",
            "hallowed",
            "holiness",
            "irreverent",
            "supernatural",
            "miracle",
            "miraculous",
            "immortal",
            "faith",
        ],
    ),
];

// --- Word scores (M8.2, ADR-37) -------------------------------------------------------------
//
// Every word of the four lists gets a score from 1 to 100. Core draws words by a weight made
// from it, so short, common, concrete words come up often and long, bookish ones rarely, but
// every word can still come up. The score is the sum of a base and one term per factor,
// kept to `SCORE_MIN..=SCORE_FORMULA_MAX`; a word on the boost list (`boost.txt`) gets
// `SCORE_BOOST` instead, whatever the formula says. The weights below were chosen by reading
// samples of the names they make (see the PR of M8.2).

/// The lowest score, so that no word has a weight of 0.
pub const SCORE_MIN: i32 = 1;

/// The highest score the formula gives. Only the boost list reaches [`SCORE_BOOST`].
pub const SCORE_FORMULA_MAX: i32 = 90;

/// The score of a word on the boost list: the top, over the formula.
pub const SCORE_BOOST: u8 = 100;

/// Where every word starts, before the factors.
pub const SCORE_BASE: i32 = 40;

/// SCOWL level: how known the word is. 10 is the thousand commonest words (dull, and kept only
/// for words whose kind makes them strong), 20 is common, 35 is known to most readers, 40 and
/// above is rare.
pub fn level_points(level: u8) -> i32 {
    match level {
        0..=10 => 5,
        11..=20 => 10,
        21..=35 => 0,
        _ => -10,
    }
}

/// Syllables: short words are strong in a name (`wolf`, `ash`, `velvet`).
pub fn syllable_points(syllables: usize) -> i32 {
    match syllables {
        0 | 1 => 15,
        2 => 10,
        3 => 0,
        4 => -15,
        _ => -25,
    }
}

/// Length in letters, on top of the syllables: `strength` is one syllable and long.
pub fn length_points(letters: usize) -> i32 {
    match letters {
        0..=5 => 10,
        6..=7 => 5,
        8..=9 => 0,
        10 => -10,
        _ => -15,
    }
}

/// Endings of Latin-based words (`ferocious`, `permanent`, `eternity`, `ironic`, `exhibition`,
/// `reluctance`, `argument`, `symbolism`, `solitude`) that read as bookish.
pub const LATINATE_ENDINGS: &[&str] = &[
    "ous", "ent", "ant", "ity", "ic", "ion", "ence", "ance", "ment", "ism", "ude", "ial",
];

/// The penalty of a Latinate ending.
pub const LATINATE_PENALTY: i32 = -15;

/// Whether the word ends like a Latin-based word.
pub fn is_latinate(word: &str) -> bool {
    LATINATE_ENDINGS.iter().any(|e| word.ends_with(e))
}

pub fn latinate_points(word: &str) -> i32 {
    if is_latinate(word) {
        LATINATE_PENALTY
    } else {
        0
    }
}

/// How concrete a noun is, by its kinds: something to see or touch is strong, a feeling or an
/// idea is not. The most concrete kind counts (`moon` is nature and a place).
pub fn kind_points(kinds: &[&str]) -> i32 {
    kinds
        .iter()
        .map(|kind| match *kind {
            "creature" | "object" | "place" | "nature" | "material" => 10,
            "abstract" => -20,
            _ => 0, // person, time
        })
        .max()
        .unwrap_or(0)
}

/// How concrete an adjective is, by its classes: colour, temperature, texture, sound and size
/// can be seen or felt, mood, character and holiness are ideas. The most concrete class counts.
pub fn class_points(classes: &[&str]) -> i32 {
    classes
        .iter()
        .map(|class| match *class {
            "light" | "temperature" | "texture" | "sound" | "size" => 10,
            "mood" | "character" | "sacred" => -10,
            _ => 0, // age
        })
        .max()
        .unwrap_or(0)
}

/// A rough syllable count: groups of vowels, not counting a final silent `e`. The same rule as
/// core's `syllables` (which the slot limits and the stats use), so that the score and the
/// limits agree on what a long word is.
pub fn syllables(word: &str) -> usize {
    let vowel = |b: u8| b"aeiouy".contains(&b);
    let bytes = word.as_bytes();
    let groups = bytes
        .iter()
        .enumerate()
        .filter(|&(i, &b)| vowel(b) && (i == 0 || !vowel(bytes[i - 1])))
        .count();
    let silent_e = groups > 1 && word.ends_with('e') && !word.ends_with("le");
    groups - usize::from(silent_e)
}

/// The score of a word by the formula: the base plus the points of its SCOWL `level`, its
/// syllables, its length and its Latinate ending, plus `concreteness` (from [`kind_points`] or
/// [`class_points`], 0 for verbs and adverbs), kept to 1..=90.
pub fn score(word: &str, level: u8, concreteness: i32) -> u8 {
    let raw = SCORE_BASE
        + level_points(level)
        + syllable_points(syllables(word))
        + length_points(word.len())
        + latinate_points(word)
        + concreteness;
    raw.clamp(SCORE_MIN, SCORE_FORMULA_MAX) as u8
}

#[cfg(test)]
mod score_tests {
    use super::*;

    #[test]
    fn a_rarer_word_scores_lower() {
        assert!(level_points(20) > level_points(35));
        assert!(level_points(35) > level_points(40));
        assert!(score("harbor", 20, 0) > score("harbor", 35, 0));
        assert!(score("harbor", 35, 0) > score("harbor", 40, 0));
    }

    #[test]
    fn more_syllables_score_lower() {
        let points: Vec<i32> = (1..=5).map(syllable_points).collect();
        assert!(
            points.windows(2).all(|pair| pair[0] > pair[1]),
            "{points:?}"
        );
        // Same length and level, one syllable against two.
        assert!(score("stone", 20, 0) > score("stoli", 20, 0));
    }

    #[test]
    fn syllables_are_counted_as_core_counts_them() {
        for (word, count) in [
            ("wolf", 1),
            ("stone", 1),
            ("velvet", 2),
            ("lantern", 2),
            ("candle", 2),
            ("harbinger", 3),
            ("inveterate", 4),
        ] {
            assert_eq!(syllables(word), count, "{word}");
        }
    }

    #[test]
    fn a_longer_word_scores_lower_at_the_same_syllables() {
        assert!(length_points(5) > length_points(8));
        assert!(length_points(8) > length_points(12));
        // One syllable each: `wolf` against `strengths`.
        assert!(score("wolf", 20, 0) > score("strengths", 20, 0));
    }

    #[test]
    fn a_latinate_ending_costs_points() {
        for word in ["ferocious", "permanent", "eternity", "ironic", "solitude"] {
            assert!(is_latinate(word), "{word}");
            assert_eq!(latinate_points(word), LATINATE_PENALTY, "{word}");
        }
        for word in ["wolf", "velvet", "lantern", "harbor"] {
            assert!(!is_latinate(word), "{word}");
            assert_eq!(latinate_points(word), 0, "{word}");
        }
        // Same length, level and syllables, one with the ending.
        assert!(score("velvet", 20, 0) > score("virent", 20, 0));
    }

    #[test]
    fn a_concrete_noun_scores_higher_than_an_abstract_one() {
        assert!(kind_points(&["creature"]) > kind_points(&["person"]));
        assert!(kind_points(&["person"]) > kind_points(&["abstract"]));
        // The most concrete kind counts.
        assert_eq!(kind_points(&["nature", "place"]), kind_points(&["nature"]));
        assert_eq!(
            kind_points(&["abstract", "object"]),
            kind_points(&["object"])
        );
        assert!(
            score("sorrow", 20, kind_points(&["abstract"]))
                < score("sorrow", 20, kind_points(&["nature"]))
        );
    }

    #[test]
    fn a_concrete_adjective_scores_higher_than_an_abstract_one() {
        assert!(class_points(&["light"]) > class_points(&["age"]));
        assert!(class_points(&["age"]) > class_points(&["mood"]));
        assert_eq!(
            class_points(&["mood", "texture"]),
            class_points(&["texture"])
        );
    }

    #[test]
    fn the_formula_stays_between_one_and_ninety() {
        // The best word: short, common, concrete.
        assert_eq!(score("ash", 20, 10), 85);
        assert!(score("ash", 10, 10) <= SCORE_FORMULA_MAX as u8);
        // The worst: long, rare, Latinate, abstract.
        assert_eq!(score("unintelligibility", 80, -20), SCORE_MIN as u8);
        assert!(i32::from(SCORE_BOOST) > SCORE_FORMULA_MAX);
    }
}
