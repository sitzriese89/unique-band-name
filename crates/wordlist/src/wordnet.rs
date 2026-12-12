//! Reads the Open English WordNet XML (WN-LMF) into the few facts the tool needs: for each
//! lexical entry its lemma, part of speech, irregular forms and senses; for each synset its
//! lexicographer file, definition, hypernyms, domain topics and, for adjectives, the attribute
//! and similar relations.

use std::collections::{HashMap, HashSet};
use std::io::BufRead;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

/// One word with one part of speech (`<LexicalEntry>`).
#[derive(Debug, Default)]
pub struct Entry {
    pub id: String,
    /// The written form of the lemma (`wolf`).
    pub lemma: String,
    /// `n`, `v`, `a` (adjectives, satellites included), `r` and a few more.
    pub pos: String,
    /// The extra forms WordNet lists: only irregular ones (`wolves`, `gave`, `given`,
    /// `stopped`, `stopping`).
    pub forms: Vec<String>,
    /// The senses, most common first.
    pub senses: Vec<Sense>,
}

#[derive(Debug, Default)]
pub struct Sense {
    pub synset: String,
    /// The verb frames of this sense (`vtai`, `via`, `ditransitive`, …); empty for other
    /// parts of speech.
    pub frames: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Synset {
    /// The lexicographer file: `noun.animal`, `verb.motion`, `adj.all`, …
    pub lexfile: String,
    pub definition: String,
    /// The ids of the lexical entries in it.
    pub members: Vec<String>,
    pub hypernyms: Vec<String>,
    /// The synsets naming the field of this one (`law`, `medicine`), as WordNet records it.
    pub domains: Vec<String>,
    /// For an adjective: the noun synsets naming the attribute it gives a value of (`cold` and
    /// `temperature`).
    pub attributes: Vec<String>,
    /// For an adjective: the synsets it is similar to. A satellite lists its head; a head lists
    /// its satellites.
    pub similar: Vec<String>,
}

#[derive(Debug, Default)]
pub struct WordNet {
    pub entries: Vec<Entry>,
    pub synsets: HashMap<String, Synset>,
    lemmas: HashMap<String, String>,
}

impl WordNet {
    /// The lemmas of the entries of a synset.
    pub fn lemmas(&self, synset: &Synset) -> impl Iterator<Item = &str> {
        synset
            .members
            .iter()
            .filter_map(|id| self.lemmas.get(id).map(String::as_str))
    }

    /// Whether the synset, or one of its ancestors through hypernyms, has one of `lemmas`.
    pub fn is_a(&self, synset: &str, lemmas: &[&str]) -> bool {
        let mut seen = HashSet::new();
        let mut todo = vec![synset];
        while let Some(id) = todo.pop() {
            if !seen.insert(id) {
                continue;
            }
            let Some(synset) = self.synsets.get(id) else {
                continue;
            };
            if self.lemmas(synset).any(|lemma| lemmas.contains(&lemma)) {
                return true;
            }
            todo.extend(synset.hypernyms.iter().map(String::as_str));
        }
        false
    }

    /// Whether the synset belongs to one of the fields (`law`, `medicine`).
    pub fn in_domain(&self, synset: &Synset, fields: &[&str]) -> bool {
        synset.domains.iter().any(|domain| {
            self.synsets
                .get(domain)
                .is_some_and(|d| self.lemmas(d).any(|lemma| fields.contains(&lemma)))
        })
    }
}

/// Reads a WN-LMF document.
pub fn read(input: impl BufRead) -> Result<WordNet, String> {
    let mut reader = Reader::from_reader(input);
    let mut buf = Vec::new();
    let mut wordnet = WordNet::default();
    let mut entry: Option<Entry> = None;
    let mut synset: Option<(String, Synset)> = None;
    let mut in_definition = false;
    loop {
        let event = reader
            .read_event_into(&mut buf)
            .map_err(|e| format!("XML error at byte {}: {e}", reader.buffer_position()))?;
        match &event {
            Event::Start(e) | Event::Empty(e) => match e.name().as_ref() {
                "LexicalEntry" => {
                    entry = Some(Entry {
                        id: attr(e, "id")?,
                        ..Entry::default()
                    });
                }
                "Lemma" => {
                    if let Some(entry) = &mut entry {
                        entry.lemma = attr(e, "writtenForm")?;
                        entry.pos = attr(e, "partOfSpeech")?;
                    }
                }
                "Form" => {
                    if let Some(entry) = &mut entry {
                        entry.forms.push(attr(e, "writtenForm")?);
                    }
                }
                "Sense" => {
                    if let Some(entry) = &mut entry {
                        entry.senses.push(Sense {
                            synset: attr(e, "synset")?,
                            frames: attr(e, "subcat")
                                .map(|s| s.split(' ').map(str::to_owned).collect())
                                .unwrap_or_default(),
                        });
                    }
                }
                "Synset" => {
                    synset = Some((
                        attr(e, "id")?,
                        Synset {
                            lexfile: attr(e, "lexfile")?,
                            members: attr(e, "members")
                                .map(|s| s.split(' ').map(str::to_owned).collect())
                                .unwrap_or_default(),
                            ..Synset::default()
                        },
                    ));
                }
                "Definition" => in_definition = true,
                "SynsetRelation" => {
                    if let Some((_, synset)) = &mut synset {
                        match attr(e, "relType")?.as_str() {
                            "hypernym" => synset.hypernyms.push(attr(e, "target")?),
                            "domain_topic" => synset.domains.push(attr(e, "target")?),
                            "attribute" => synset.attributes.push(attr(e, "target")?),
                            "similar" => synset.similar.push(attr(e, "target")?),
                            _ => {}
                        }
                    }
                }
                _ => {}
            },
            Event::Text(text) if in_definition => {
                if let Some((_, synset)) = &mut synset {
                    let text = text.xml10_content();
                    synset.definition.push_str(&unescape(&text)?);
                }
            }
            Event::GeneralRef(reference) if in_definition => {
                if let Some((_, synset)) = &mut synset {
                    let name = reference.xml10_content();
                    synset.definition.push_str(&unescape(&format!("&{name};"))?);
                }
            }
            Event::End(e) => match e.name().as_ref() {
                "LexicalEntry" => {
                    if let Some(entry) = entry.take() {
                        wordnet.lemmas.insert(entry.id.clone(), entry.lemma.clone());
                        wordnet.entries.push(entry);
                    }
                }
                "Synset" => {
                    if let Some((id, synset)) = synset.take() {
                        wordnet.synsets.insert(id, synset);
                    }
                }
                "Definition" => in_definition = false,
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(wordnet)
}

/// The value of an attribute, unescaped.
fn attr(element: &BytesStart, name: &str) -> Result<String, String> {
    match element.try_get_attribute(name) {
        Ok(Some(attribute)) => attribute
            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
            .map(|v| v.into_owned())
            .map_err(|e| e.to_string()),
        Ok(None) => Err(format!("a missing attribute {name:?}")),
        Err(e) => Err(e.to_string()),
    }
}

/// The few XML entities WordNet uses.
fn unescape(text: &str) -> Result<String, String> {
    quick_xml::escape::unescape(text)
        .map(|t| t.into_owned())
        .map_err(|e| e.to_string())
}

impl WordNet {
    /// The lemmas of a synset and of its ancestors, nearest first, following the first
    /// hypernym of each: where the word sits in the taxonomy (`--explain`).
    pub fn lineage(&self, synset: &str) -> Vec<String> {
        let mut path = Vec::new();
        let mut next = Some(synset);
        while let Some(id) = next.take() {
            let Some(synset) = self.synsets.get(id) else {
                break;
            };
            path.push(self.lemmas(synset).collect::<Vec<_>>().join("/"));
            next = synset.hypernyms.first().map(String::as_str);
            if path.len() > 30 {
                break;
            }
        }
        path
    }
}

/// The attribute an adjective gives a value of, and how it was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    /// The lemmas of the attribute nouns (`temperature`).
    pub lemmas: Vec<String>,
    /// The head synset it was found on, when the adjective is a satellite that reaches its
    /// head through `similar`; `None` when the adjective's own synset has it.
    pub head: Option<String>,
}

impl WordNet {
    /// The attribute nouns of an adjective synset: its own `attribute` relations, or else
    /// those of the head it is `similar` to (a satellite has none of its own). The first head
    /// that has any decides.
    pub fn attribute(&self, synset: &str) -> Option<Attribute> {
        let lemmas = |synset: &Synset| -> Vec<String> {
            synset
                .attributes
                .iter()
                .filter_map(|id| self.synsets.get(id))
                .flat_map(|noun| self.lemmas(noun))
                .map(str::to_owned)
                .collect()
        };
        let own = self.synsets.get(synset)?;
        let found = lemmas(own);
        if !found.is_empty() {
            return Some(Attribute {
                lemmas: found,
                head: None,
            });
        }
        own.similar.iter().find_map(|id| {
            let found = lemmas(self.synsets.get(id)?);
            (!found.is_empty()).then(|| Attribute {
                lemmas: found,
                head: Some(id.clone()),
            })
        })
    }
}
