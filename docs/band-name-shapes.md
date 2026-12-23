> The patterns this report mentions were removed in M10.5 (ADR-47); it is kept as a record.
# The shapes of real band names

Written by `cargo run -p nameshapes` (M8.5, ADR-43); do not edit by hand. It counts how the
names of groups in a MusicBrainz data dump are built, word by word, with the generator's own
word lists, to choose the shapes the generator should make and how often (SPEC §6.5).

## The dump

- MusicBrainz sample dump 20261201-000001: `https://data.metabrainz.org/pub/musicbrainz/data/sample/20261201-000001/mbdump-sample.tar.xz`
- SHA-256 `6d8d19356acb727a38e9f3e45d107d49f153c177f05b34d7e8e4893e11a730eb`
- Core data, CC0. Only the `artist` table is read. 261769 artists, 51453 of them groups.
- A name is looked at once (case ignored) if it is 1 to 5 words of plain letters with an
  apostrophe at most: no accents, digits, punctuation or acronyms. **37985 names** are left.
- The sample dump holds only a part of MusicBrainz, and many of its names are not English, so
  the counts are small and the shares are for the shape of a name, not for how often a
  shape is used in the world. The share the patterns cover is for the patterns of this commit.

## How a word is tagged

Every word is lowercased and looked up in the generator's lists (`crates/core/words`):
`Noun` and `Nouns` (singular and plural; `Noun:creature` with the first kind in the fine
view), `Adj`, `Adv`, `Verb.base`, `Verb.3rd`, `Verb.past`, `Verb.ing`. Besides these:
`Pron` (I, we, you, they, she, he), `Num` and `Ord` (seven, seventh), `Noun's`, `Compound`
(two listed nouns in one word), and the words the lists have no form for, made from a
listed one: `Agent`/`Agents` (a verb with -er: wanderers), `Cmp` and `Sup` (an adjective with
-er and -est: colder, coldest), `Adjs` (an adjective with -s: hollows). Closed words (the, of,
and, than, who, nobody, …) stand for themselves, and a word in no list is `?`. A word in
several lists has all its tags and shows its first in a template (noun, adjective,
verb, then the made forms).

## What the patterns cover

- Names with every word tagged (no `?`): **2559** of 37985 (6.7%).
- Names that have the shape of at least one pattern of the generator: **758** (2.0%); among the
  tagged names **706** of 2559 (27.6%). A shape means the same words in the same order and forms;
  the kinds of noun and the uses of verb are not checked, so this is an upper bound.
- Different templates: 1783.

## The shapes M8.5 considers

| Shape | Names | Share of all | Examples |
|---|---:|---:|---|
| an adjective as a plural noun (`The Hollows`) | 24 | 0.1% | The Mavericks, Savages |
| a person noun made from a verb (`The Wanderers`) | 118 | 0.3% | The Coasters, Duster, Pretenders |
| a comparative (`Colder than the Harbor`) | 1 | 0.0% | Ruder Than You |
| an ordinal or a superlative (`The Seventh Harbor`) | 77 | 0.2% | Third World, Tenth Planet, Second Floor Daycare |
| a time of the creature (`Year of the Wolf`) | 1 | 0.0% | Year of the Cobra |
| `Nobody Verb` (`Nobody Sleeps`) | 0 | 0.0% |  |
| `Who Verb the Nouns` (`Who Wakes the Wolves`) | 0 | 0.0% |  |
| a single word that is in the lists (`Hollow`, `Wolves`) | 856 | 2.3% | Rainbow, Rush, Eternal |

## The top templates, all names

| Template | Names | Share | Examples |
|---|---:|---:|---|
| `?` | 9124 | 24.0% | Phish, Metallica, Eurythmics |
| `? ?` | 7553 | 19.9% | Le Tigre, Foo Fighters, Village People |
| `? ? ?` | 3491 | 9.2% | Yo La Tengo, Steve Kuhn Trio, Sonny Clark Trio |
| `the ?` | 2234 | 5.9% | The Beatles, The Doors, The Platters |
| `the ? ?` | 1518 | 4.0% | The Black Crowes, The Doobie Brothers, The Sweet Inspirations |
| `the ? ? ?` | 722 | 1.9% | The Peter Leitch Quartet, The Charlie Byrd Trio, The Dave Brubeck Quartet |
| `? Noun` | 691 | 1.8% | Green Day, Canadian Brass, Jack Frost |
| `Noun ?` | 583 | 1.5% | Dream Theater, Duck Sauce, Cloud Nothings |
| `? ? ? ?` | 577 | 1.5% | Charlie Haden Quartet West, New Orleans Rhythm Kings, McCoy Tyner Big Band |
| `? Noun ?` | 385 | 1.0% | World Saxophone Quartet, Brian Blade Fellowship, Eastman Wind Ensemble |
| `Noun` | 352 | 0.9% | Rainbow, Cameo, Oasis |
| `? Verb.base` | 322 | 0.8% | Alice Cooper, Company Flow, Team Sleep |
| `? Nouns` | 300 | 0.8% | Power Tools, Amen Dunes, Neon Trees |
| `? ? and ? ?` | 293 | 0.8% | Quincy Jones and His Orchestra, Chubby Jackson and his Orchestra, Tommy Dorsey and His Orchestra |
| `Adj ?` | 271 | 0.7% | Endless Boogie, Violent Femmes, Daft Punk |
| `Verb.base ?` | 251 | 0.7% | Crowd Deterrent, Groove Train, Jazz Contemporaries |
| `? of ?` | 228 | 0.6% | House of Pain, Roomful of Blues, Children of Bodom |
| `Verb.base` | 196 | 0.5% | Rush, Conjure, Parachute |
| `? ? ? ? ?` | 186 | 0.5% | Chano Pozo y su Conjunto, Conjunto Batiri de Antar Dali, Eva Ybarra y su Conjunto |
| `the Noun ?` | 186 | 0.5% | The Beach Boys, The Ink Spots, The Pigeon Detectives |
| `the ? Nouns` | 184 | 0.5% | The Swingle Singers, The Nutty Squirrels, The Ward Singers |
| `the Nouns` | 178 | 0.5% | The Bangles, The Drifters, The Crickets |
| `Noun ? ?` | 170 | 0.4% | John Coltrane Quartet, Ray Bryant Trio, Sun City Girls |
| `? Verb.base ?` | 166 | 0.4% | Elmo Hope Trio, Be Bop Boys, Columbia Jazz Combo |
| `Noun Noun` | 145 | 0.4% | Delta Spirit, Iron Butterfly, Porcupine Tree |
| `the ? Noun ?` | 108 | 0.3% | The Horace Silver Quintet, The Blue Sky Boys, The Washington Guitar Quintet |
| `Compound` | 102 | 0.3% | Firewater, Starship, Heatwave |
| `? and ?` | 100 | 0.3% | Butterbeans and Susie, Johnnie and Jack, Mickey and Kitty |
| `the ? ? ? ?` | 95 | 0.3% | The Buddy Rich Big Band, The Nat King Cole Trio, The Quincy Jones Big Band |
| `? ? and the ?` | 90 | 0.2% | Tom Petty and the Heartbreakers, Hank Ballard and the Midnighters, Carl Holmes and The Commanders |
| `Adj` | 89 | 0.2% | Eternal, Faithless, Divine |
| `Verb.base ? ?` | 85 | 0.2% | Crash Test Dummies, Pat Metheny Group, Bob Brookmeyer Quartet |
| `Verb.ing ?` | 80 | 0.2% | Traveling Wilburys, Dancing Hoods, Wailing Souls |
| `Nouns` | 77 | 0.2% | Scorpions, Swans, Eagles |
| `the Verb.base ?` | 77 | 0.2% | The Jazz Modes, The Blood Brothers, The Stray Gators |
| `the Adj ?` | 76 | 0.2% | The Merry Macs, The Moody Blues, The Righteous Brothers |
| `? ? Noun` | 75 | 0.2% | Pittsburgh Symphony Brass, Memphis May Fire, Hot Hot Heat |
| `? ? Noun ?` | 74 | 0.2% | Philip Jones Brass Ensemble, New York Trumpet Ensemble, Deutschland sucht den Superstar |
| `? Num` | 74 | 0.2% | Dirty Three, Alphabetical Four, Varsity Seven |
| `? Verb.3rd` | 74 | 0.2% | Baby Bumps, Techno Grooves, Buffy Fears |

## The top templates, names with every word tagged

| Template | Names | Share | Examples |
|---|---:|---:|---|
| `Noun` | 352 | 13.8% | Rainbow, Cameo, Oasis |
| `Verb.base` | 196 | 7.7% | Rush, Conjure, Parachute |
| `the Nouns` | 178 | 7.0% | The Bangles, The Drifters, The Crickets |
| `Noun Noun` | 145 | 5.7% | Delta Spirit, Iron Butterfly, Porcupine Tree |
| `Compound` | 102 | 4.0% | Firewater, Starship, Heatwave |
| `Adj` | 89 | 3.5% | Eternal, Faithless, Divine |
| `Nouns` | 77 | 3.0% | Scorpions, Swans, Eagles |
| `the Verb.3rd` | 61 | 2.4% | The Chords, The Steadies, The Kinks |
| `the Agents` | 59 | 2.3% | The Coasters, The Leaders, The Proclaimers |
| `Adj Noun` | 56 | 2.2% | Tangerine Dream, Golden Earring, Restless Heart |
| `the Verb.base` | 52 | 2.0% | The Clash, The Hunger, The Move |
| `the Noun` | 49 | 1.9% | The Chariot, The Anniversary, The Fall |
| `Noun Nouns` | 48 | 1.9% | Mystery Skulls, Ocean Ghosts, Crystal Castles |
| `Agent` | 45 | 1.8% | Duster, Thumper, Sleeper |
| `Noun Verb.base` | 44 | 1.7% | Stone Sour, Ram Jam, Paper Lace |
| `the Noun Nouns` | 35 | 1.4% | The Stone Roses, The Rooftop Singers, The Grass Roots |
| `Verb.base Noun` | 33 | 1.3% | Stray Dog, Dazzle Vision, Hope Mountain |
| `Verb.3rd` | 31 | 1.2% | Steps, Mars, Cords |
| `Verb.past` | 31 | 1.2% | Disturbed, Cast, Felt |
| `Adj Nouns` | 26 | 1.0% | Dire Straits, Doleful Lions, Brittle Stars |
| `Adj Verb.base` | 26 | 1.0% | Primal Scream, Savage Grace, Brave Belt |
| `the Adjs` | 22 | 0.9% | The Mavericks, The Frantics, The Mystics |
| `the Adj Nouns` | 17 | 0.7% | The Golden Palominos, The Dreadful Snakes, The Fiery Furnaces |
| `Verb.ing Noun` | 16 | 0.6% | Tripping Daisy, Melting Euphoria, Burning Rain |
| `Agents` | 13 | 0.5% | Pretenders, Troopers, Hookers |
| `Verb.ing Nouns` | 13 | 0.5% | Screaming Trees, Burning Brides, Weeping Willows |
| `the Adj` | 13 | 0.5% | The Faint, The Restless, The Coral |
| `Num Nouns` | 12 | 0.5% | Eighteen Visions, Two Gallants, Nine Days |
| `Verb.base Nouns` | 12 | 0.5% | Stray Cats, Blind Pigs, Jingle Cats |
| `the Verb.ing Nouns` | 12 | 0.5% | The Rolling Stones, The Screaming Jets, The Flying Lizards |
| `Adj Adj` | 10 | 0.4% | Evil Incarnate, Amber Pacific, Fragile Hollow |
| `Noun Num` | 10 | 0.4% | Delta Four, Tree Thirteen, Matchbox Twenty |
| `Noun Verb.3rd` | 10 | 0.4% | Bee Gees, Skull Snaps, Rose Chronicles |
| `the Adj Noun` | 10 | 0.4% | The Lonely Island, The Golden Pony, The Lucid Dream |
| `the Verb.base Nouns` | 10 | 0.4% | The Staple Singers, The Twinkle Stars, The Devil Dogs |
| `Nouns of Noun` | 9 | 0.4% | Jesters of Destiny, Days of Fate, Prophets of Rage |
| `Num` | 9 | 0.4% | Five, Eleven, Six |
| `Ord Noun` | 9 | 0.4% | Tenth Planet, Third Day, Twelfth Night |
| `the Noun Agents` | 9 | 0.4% | The Song Spinners, The Moon Loungers, The Circuit Riders |
| `the Verb.past` | 9 | 0.4% | The Wounded, The Defaced, The Wanted |

## The top templates no pattern covers (every word tagged)

| Template | Names | Share | Examples |
|---|---:|---:|---|
| `Verb.base` | 196 | 7.7% | Rush, Conjure, Parachute |
| `the Nouns` | 173 | 6.8% | The Bangles, The Crickets, The Clovers |
| `Noun Noun` | 125 | 4.9% | Delta Spirit, Porcupine Tree, Metal Church |
| `Adj` | 89 | 3.5% | Eternal, Faithless, Divine |
| `Nouns` | 77 | 3.0% | Scorpions, Swans, Eagles |
| `the Verb.3rd` | 61 | 2.4% | The Chords, The Steadies, The Kinks |
| `the Agents` | 54 | 2.1% | The Coasters, The Leaders, The Proclaimers |
| `the Verb.base` | 52 | 2.0% | The Clash, The Hunger, The Move |
| `the Noun` | 49 | 1.9% | The Chariot, The Anniversary, The Fall |
| `Agent` | 45 | 1.8% | Duster, Thumper, Sleeper |
| `Noun Verb.base` | 44 | 1.7% | Stone Sour, Ram Jam, Paper Lace |
| `Verb.base Noun` | 33 | 1.3% | Stray Dog, Dazzle Vision, Hope Mountain |
| `Verb.3rd` | 31 | 1.2% | Steps, Mars, Cords |
| `Verb.past` | 31 | 1.2% | Disturbed, Cast, Felt |
| `Adj Verb.base` | 26 | 1.0% | Primal Scream, Savage Grace, Brave Belt |
| `the Adjs` | 22 | 0.9% | The Mavericks, The Frantics, The Mystics |
| `Agents` | 13 | 0.5% | Pretenders, Troopers, Hookers |
| `Verb.ing Noun` | 13 | 0.5% | Tripping Daisy, Melting Euphoria, Moving Cloud |
| `Verb.ing Nouns` | 13 | 0.5% | Screaming Trees, Burning Brides, Weeping Willows |
| `Verb.base Nouns` | 12 | 0.5% | Stray Cats, Blind Pigs, Jingle Cats |
| `the Adj` | 12 | 0.5% | The Faint, The Coral, The Almighty |
| `the Verb.ing Nouns` | 12 | 0.5% | The Rolling Stones, The Screaming Jets, The Flying Lizards |
| `Adj Adj` | 10 | 0.4% | Evil Incarnate, Amber Pacific, Fragile Hollow |
| `Noun Num` | 10 | 0.4% | Delta Four, Tree Thirteen, Matchbox Twenty |
| `Noun Verb.3rd` | 10 | 0.4% | Bee Gees, Skull Snaps, Rose Chronicles |

## The shapes with a noun kind: the top of the fine view

| Template | Names | Share | Examples |
|---|---:|---:|---|
| `?` | 9124 | 24.0% | Phish, Metallica, Eurythmics |
| `? ?` | 7553 | 19.9% | Le Tigre, Foo Fighters, Village People |
| `? ? ?` | 3491 | 9.2% | Yo La Tengo, Steve Kuhn Trio, Sonny Clark Trio |
| `the ?` | 2234 | 5.9% | The Beatles, The Doors, The Platters |
| `the ? ?` | 1518 | 4.0% | The Black Crowes, The Doobie Brothers, The Sweet Inspirations |
| `the ? ? ?` | 722 | 1.9% | The Peter Leitch Quartet, The Charlie Byrd Trio, The Dave Brubeck Quartet |
| `? ? ? ?` | 577 | 1.5% | Charlie Haden Quartet West, New Orleans Rhythm Kings, McCoy Tyner Big Band |
| `? Verb.base` | 322 | 0.8% | Alice Cooper, Company Flow, Team Sleep |
| `? ? and ? ?` | 293 | 0.8% | Quincy Jones and His Orchestra, Chubby Jackson and his Orchestra, Tommy Dorsey and His Orchestra |
| `Adj ?` | 271 | 0.7% | Endless Boogie, Violent Femmes, Daft Punk |
| `Verb.base ?` | 251 | 0.7% | Crowd Deterrent, Groove Train, Jazz Contemporaries |
| `? of ?` | 228 | 0.6% | House of Pain, Roomful of Blues, Children of Bodom |
| `Verb.base` | 196 | 0.5% | Rush, Conjure, Parachute |
| `? ? ? ? ?` | 186 | 0.5% | Chano Pozo y su Conjunto, Conjunto Batiri de Antar Dali, Eva Ybarra y su Conjunto |
| `? Verb.base ?` | 166 | 0.4% | Elmo Hope Trio, Be Bop Boys, Columbia Jazz Combo |
| `? Noun:nature` | 161 | 0.4% | Sister Hazel, Canned Heat, Nashville Grass |
| `? Noun:object ?` | 145 | 0.4% | World Saxophone Quartet, Elton John Band, Incredible Bongo Band |
| `? Noun:creature` | 143 | 0.4% | Snarky Puppy, Morbid Angel, Death Angel |
| `Noun:nature ?` | 135 | 0.4% | Cloud Nothings, Cypress Hill, Rose Royce |
| `Noun:creature ?` | 114 | 0.3% | Duck Sauce, Buffalo Springfield, Queen Samantha |
| `? Nouns:creature` | 111 | 0.3% | Counting Crows, Old Dogs, Drugly Cats |
| `Compound` | 102 | 0.3% | Firewater, Starship, Heatwave |
| `? and ?` | 100 | 0.3% | Butterbeans and Susie, Johnnie and Jack, Mickey and Kitty |
| `the ? ? ? ?` | 95 | 0.3% | The Buddy Rich Big Band, The Nat King Cole Trio, The Quincy Jones Big Band |
| `Noun:material ?` | 93 | 0.2% | Indigo Girls, Earth Crisis, Iron Maiden |
| `? Noun:place` | 91 | 0.2% | Big Mountain, Mazzy Star, Big Star |
| `? ? and the ?` | 90 | 0.2% | Tom Petty and the Heartbreakers, Hank Ballard and the Midnighters, Carl Holmes and The Commanders |
| `Adj` | 89 | 0.2% | Eternal, Faithless, Divine |
| `Verb.base ? ?` | 85 | 0.2% | Crash Test Dummies, Pat Metheny Group, Bob Brookmeyer Quartet |
| `? Noun:object` | 84 | 0.2% | Ganda Sari, Edison Lighthouse, Different Gear |
| `Verb.ing ?` | 80 | 0.2% | Traveling Wilburys, Dancing Hoods, Wailing Souls |
| `? Noun:material` | 79 | 0.2% | Canadian Brass, Jack Frost, Black Ash |
| `the Verb.base ?` | 77 | 0.2% | The Jazz Modes, The Blood Brothers, The Stray Gators |
| `Noun:nature` | 76 | 0.2% | Rainbow, Cactus, Ivy |
| `the Adj ?` | 76 | 0.2% | The Merry Macs, The Moody Blues, The Righteous Brothers |
| `? Num` | 74 | 0.2% | Dirty Three, Alphabetical Four, Varsity Seven |
| `? Verb.3rd` | 74 | 0.2% | Baby Bumps, Techno Grooves, Buffy Fears |
| `? Nouns:person` | 73 | 0.2% | Butthole Surfers, Utah Saints, Jody Singers |
| `? ? Verb.base` | 72 | 0.2% | Lyn Murray Choir, Vienna Academy Chorus, Los del Mar |
| `Noun:place ?` | 72 | 0.2% | Sea Level, Jungle Brothers, Jungle Brown |

## How many names have the shape of each pattern

| Pattern | Names | Share |
|---|---:|---:|
| `single-noun` | 352 | 0.9% |
| `compound` | 102 | 0.3% |
| `adjective-noun` | 76 | 0.2% |
| `idiom-noun` | 51 | 0.1% |
| `noun-nouns` | 48 | 0.1% |
| `the-noun-nouns` | 35 | 0.1% |
| `adjective-nouns` | 31 | 0.1% |
| `the-adjective-nouns` | 22 | 0.1% |
| `the-idiom-nouns` | 21 | 0.1% |
| `the-agents` | 14 | 0.0% |
| `the-noun-agents` | 12 | 0.0% |
| `nouns-of-mass` | 9 | 0.0% |
| `number-nouns` | 9 | 0.0% |
| `verb-the-noun` | 9 | 0.0% |
| `the-ordinal-noun` | 3 | 0.0% |
| `the-adjective-plural` | 2 | 0.0% |
| `no-nouns` | 1 | 0.0% |
| `noun-and-the-nouns` | 1 | 0.0% |
| `verb-me-the-noun` | 1 | 0.0% |
| `verb-the-nouns` | 1 | 0.0% |
| `year-of-the-creature` | 1 | 0.0% |

## The most common words by class

- **adjectives** (Adj): golden 42, frank 30, mighty 25, orange 24, silent 20, evil 19, cool 18, pacific 18, velvet 18, eternal 17, liquid 17, holy 16, honey 16, divine 15, cherry 14, dizzy 14, wet 13, lonesome 12, tiny 12, crimson 11, lonely 11, mystic 11, ruby 11, savage 11, merry 10, pale 10, brave 9, jolly 9, moody 9, purple 9
- **nouns, singular** (Noun): brass 170, piano 82, wind 80, john 79, star 63, moon 62, rock 61, night 52, festival 51, mountain 49, sun 46, guitar 45, ray 44, dream 43, fire 43, dog 34, ghost 34, silver 34, bluegrass 33, steel 33, midnight 31, saxophone 31, sea 31, sky 31, stone 30, day 28, spirit 27, cat 26, heart 26, valley 26
- **nouns, plural** (Nouns): singers 184, stars 98, dogs 38, angels 30, cats 27, roots 23, days 22, flowers 22, birds 19, giants 18, hearts 18, lovers 18, rats 17, dreams 16, heroes 16, winds 16, rockets 15, queens 13, ghosts 12, spirits 12, waves 12, jets 11, lions 11, lords 11, years 11, bells 10, flames 10, musicians 9, playboys 9, rebels 9
- **verbs, any form** (Verb): jazz 309, love 98, choir 62, chorus 60, blood 46, swing 46, dance 42, bob 36, pop 34, jam 33, blind 31, concert 29, flying 29, groove 28, show 28, burning 26, circle 25, like 24, joy 21, devil 20, drive 19, run 19, crash 17, hope 17, league 17, mars 17, fear 16, left 16, cast 15, devils 15
- **plural agent nouns made from a verb** (Agents): rockers 27, stompers 13, serenaders 9, busters 7, riders 7, flyers 6, hustlers 6, swingers 6, runners 5, wailers 5, wranglers 5, bangers 4, jazzers 4, rappers 4, sanders 4, spinners 4, travellers 4, bumpers 3, crawlers 3, creepers 3, dodgers 3, drummers 3, hookers 3, jaywalkers 3, jumpers 3, leaders 3, loungers 3, millers 3, movers 3, preachers 3
- **comparatives made from an adjective** (Cmp): matter 4, brisker 1, gaudier 1, harsher 1, lusher 1, meeker 1, oranger 1, ruder 1
- **superlatives made from an adjective** (Sup): faintest 1, toughest 1
- **adjectives written as a plural** (Adjs): savages 3, daredevils 2, dissidents 2, honeys 2, velvets 2, belligerents 1, bittersweets 1, caramels 1, ephemerals 1, feebles 1, frantics 1, goldens 1, gruesomes 1, hopefuls 1, indecents 1, louds 1, lyrics 1, mavericks 1, mystics 1, obsoletes 1, oranges 1, pastels 1, primevals 1, renegades 1, sages 1, sapphires 1, sinisters 1, stiffs 1, straws 1, supernaturals 1
- **ordinals** (Ord): first 18, second 17, third 16, fifth 7, sixth 5, eleventh 3, fourth 3, seventh 3, tenth 3, eighth 2, eighteenth 1, twelfth 1, twentieth 1

## Idioms: words in front of a noun, and words in no list

- **before a noun** (`Word Noun`, `Word Nouns`, `The Word Noun`, any word): the 227, black 43, blue 24, white 16, wild 16, dark 13, golden 9, silver 9, big 8, burning 8, crystal 8, dead 8, four 8, king 8, little 8, new 8, red 8, love 7, young 7, celtic 6, electric 6, high 6, lemon 6, mountain 6, no 6, steel 6, bad 5, giant 5, green 5, jazz 5, living 5, purple 5, twin 5, yellow 5, american 4, cold 4, diamond 4, die 4, dirty 4, flying 4, future 4, ghost 4, good 4, in 4, leather 4, les 4, lost 4, midnight 4, mother 4, north 4, power 4, rhythm 4, shadow 4, sick 4, silent 4, state 4, texas 4, third 4, underground 4, winter 4, all 3, atomic 3, baby 3, beat 3, billy 3, blues 3, chocolate 3, christmas 3, coral 3, crazy 3, crimson 3, desert 3, eternal 3, fabulous 3, fallen 3, family 3, field 3, grass 3, grey 3, holy 3, hot 3, iron 3, last 3, liquid 3, lonely 3, neon 3, ocean 3, old 3, pacific 3, pale 3, pink 3, ruby 3, soul 3, space 3, stone 3, stray 3, street 3, sugar 3, team 3, teen 3, urban 3, violet 3, voodoo 3, witch 3, acoustic 2, after 2, albino 2, ancient 2, angel 2, arctic 2, atlantic 2, banjo 2, barking 2, bear 2, best 2, blood 2, bog 2, broken 2, brooklyn 2, brothers 2
- **before `of the`** (`Word of the Word`): sons 3, children 2, kings 2, lords 2, out 2, state 2, temple 2, academy 1, ascension 1, birdsongs 1, boys 1, brothers 1, caddy 1, center 1, chairmen 1, day 1, days 1, discharge 1, druglords 1, empire 1, explorers 1, eye 1, faces 1, family 1, federation 1, fields 1, flight 1, future 1, gift 1, hair 1
- **words in no list** (`?`, names of two words or more): trio 1148, band 1078, quartet 1042, orchestra 729, ensemble 702, quintet 377, his 349, new 279, brothers 278, string 252, big 244, black 244, de 221, boys 219, los 218, la 178, blue 168, les 160, duo 149, project 147, sextet 130, club 129, group 127, music 124, city 121, family 121, die 106, soul 106, blues 104, red 102, chamber 100, dead 99, sound 99, sisters 98, london 92, consort 86, university 85, little 84, machine 80, girls 79, et 76, quartett 76, young 73, king 72, kings 72, joe 70, players 70, white 68, hot 67, street 67, da 66, kids 66, art 65, gang 62, musica 62, electric 61, strings 61, jack 60, johnny 60, men 60
