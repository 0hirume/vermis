use std::fs;
use std::path::Path;
use std::sync::LazyLock;

/// Zero-based line and byte column.
pub(crate) type Position = (usize, usize);

/// Half-open source range.
pub(crate) type Range = (Position, Position);

/// Luau's answers for one input.
pub(crate) struct Record {
    pub(crate) name: String,
    pub(crate) source: Vec<u8>,
    pub(crate) is_accepted: bool,
    pub(crate) rejection: String,
    pub(crate) nodes: Vec<(String, Range)>,
    pub(crate) tokens: Vec<(String, Range)>,
}

const REFERENCE: &str = "vendor/oracle/reference";

fn position(text: &str) -> Position {
    let (line, column) = text.split_once(':').expect("oracle position");

    (
        line.parse().expect("oracle line"),
        column.parse().expect("oracle column"),
    )
}

fn range(fields: &[&str]) -> Range {
    (position(fields[0]), position(fields[1]))
}

fn source(name: &str) -> Vec<u8> {
    fs::read(Path::new(REFERENCE).join("sources").join(name)).expect("oracle source")
}

fn mutate(fields: &[&str]) -> Vec<u8> {
    let base = source(fields[0]);
    let begin: usize = fields[2].parse().expect("mutation start");
    let end: usize = fields[3].parse().expect("mutation end");

    match fields[1] {
        "delete" => [&base[..begin], &base[end..]].concat(),
        "duplicate" => [&base[..end], &base[begin..end], &base[end..]].concat(),
        operation => panic!("unknown oracle mutation `{operation}`"),
    }
}

/// Every oracle record.
pub(crate) static RECORDS: LazyLock<Vec<Record>> = LazyLock::new(records);

fn records() -> Vec<Record> {
    let mut result = Vec::new();

    for set in ["files", "snippets"] {
        let text = fs::read_to_string(Path::new(REFERENCE).join(format!("{set}.txt")))
            .expect("oracle reference; run `git submodule update --init`");

        let mut current: Option<Record> = None;

        for line in text.lines() {
            let (tag, rest) = line.split_once(' ').unwrap_or((line, ""));
            let fields: Vec<&str> = rest.split(' ').collect();

            match tag {
                "input" => {
                    current = Some(Record {
                        name: rest.to_owned(),
                        source: if rest.contains('#') {
                            Vec::new()
                        } else {
                            source(rest)
                        },
                        is_accepted: false,
                        rejection: String::new(),
                        nodes: Vec::new(),
                        tokens: Vec::new(),
                    });
                }

                "mutation" => current.as_mut().expect("oracle record").source = mutate(&fields),
                "accepted" => current.as_mut().expect("oracle record").is_accepted = true,

                "rejected" => {
                    rest.clone_into(&mut current.as_mut().expect("oracle record").rejection);
                }

                "node" | "token" => {
                    let record = current.as_mut().expect("oracle record");
                    let entry = (fields[0].to_owned(), range(&fields[1..]));

                    if tag == "node" {
                        record.nodes.push(entry);
                    } else {
                        record.tokens.push(entry);
                    }
                }

                "end" => result.push(current.take().expect("oracle record")),
                _ => {}
            }
        }
    }

    result
}

/// Converts byte offsets to oracle positions.
pub(crate) struct Lines(Vec<usize>);

impl Lines {
    pub(crate) fn new(source: &[u8]) -> Self {
        let mut starts = vec![0];

        starts.extend(
            source
                .iter()
                .enumerate()
                .filter(|(_, byte)| **byte == b'\n')
                .map(|(index, _)| index + 1),
        );

        Self(starts)
    }

    pub(crate) fn position(&self, offset: usize) -> Position {
        let line = self.0.partition_point(|start| *start <= offset) - 1;

        (line, offset - self.0[line])
    }

    pub(crate) fn offset(&self, position: Position) -> usize {
        self.0[position.0] + position.1
    }

    pub(crate) fn range(&self, start: usize, end: usize) -> Range {
        (self.position(start), self.position(end))
    }
}
