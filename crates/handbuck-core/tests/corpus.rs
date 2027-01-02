//! The properties of the document model over the whole corpus: every generated document and
//! every variant of it (`corpus/README.md`). Slow, so part of `cargo xtask slow-check`, which
//! generates the corpus first. A check that finds the corpus missing fails; it does not pass
//! on nothing.

mod common;

use std::path::{Path, PathBuf};

use common::{
    Counted, check_blocks, check_operation, check_rendering,
    comparing_and_applying_gives_the_new_list, every_block,
    merging_with_an_unchanged_side_gives_the_other, the_difference_gives_the_new_text,
};
use handbuck_core::document::{Document, LineEnding, parse};

/// How many documents the corpus holds: 247 generated ones, and each again in 9 variants.
const DOCUMENTS: usize = 247 * 10;
/// A document above this size, in bytes, is one of the nine of 20,000 lines.
const LARGE: usize = 1024 * 1024;

fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("corpus")
        .join("generated")
}

/// Every document under a folder, each named by the parts of its path below the corpus.
fn documents_under(
    folder: &Path,
    parts: &mut Vec<String>,
    found: &mut Vec<(Vec<String>, PathBuf)>,
) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        parts.push(entry.file_name().to_string_lossy().into_owned());
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            documents_under(&entry.path(), parts, found);
        } else if parts.last().is_some_and(|name| name.ends_with(".md")) {
            found.push((parts.clone(), entry.path()));
        }
        parts.pop();
    }
}

fn read(file: &Path) -> String {
    let bytes = std::fs::read(file).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
    let document = Document::from_bytes(bytes)
        .unwrap_or_else(|error| panic!("{}: {}", file.display(), error.code()));
    document.text().to_string()
}

/// What must hold for one document of the corpus. Returns how many blocks were edited.
fn check_document(parts: &[String], file: &Path) -> usize {
    let text = read(file);
    let mut document = Document::from_bytes(text.clone().into_bytes()).expect("a document");

    // T1: what was found in the text is what the variant was made with.
    let found = document.found();
    match parts
        .first()
        .map(String::as_str)
        .filter(|_| parts[0] == "variants")
        .and(parts.get(1))
    {
        Some(variant) => match variant.as_str() {
            "crlf" => assert!(found.line_ending == LineEnding::CrLf && !found.mixed_endings),
            "mixed-endings" => assert!(found.mixed_endings || text.lines().count() < 2),
            "byte-order-mark" => assert!(found.byte_order_mark),
            "no-last-ending" => assert!(!found.last_line_ends),
            _ => assert!(found.line_ending == LineEnding::Lf && !found.byte_order_mark),
        },
        None => assert!(found.last_line_ends && !found.mixed_endings && !found.byte_order_mark),
    }

    // T1: the blocks and the gaps are the text again.
    check_blocks(&text);

    // T6 and T9: every block renders, and the HTML holds only what is on the profile's lists.
    check_rendering(&text);

    // T2: every block, at every depth, is deleted, and every seventh is replaced as well. The
    // rest of the document is compared byte for byte each time, and the inverse undoes it.
    // In the nine documents of 20,000 lines, where one such edit reads 20 MB, it is every
    // top-level block and every tenth block inside one.
    let parsed = parse(&text);
    let top_level: Vec<usize> = parsed
        .blocks
        .iter()
        .map(|block| block.range.start)
        .collect();
    let large = text.len() > LARGE;
    let mut edited = 0;
    for (at, block) in every_block(&parsed.blocks).iter().enumerate() {
        let is_top_level = top_level.binary_search(&block.range.start).is_ok();
        if large && !is_top_level && at % 10 != 0 {
            continue;
        }
        edited += 1;
        check_operation(&mut document, &text, block.range.clone(), "");
        if at % 7 == 0 {
            check_operation(&mut document, &text, block.range.clone(), "🦌 changed\r\n");
        }
    }
    assert!(document.text() == text);

    // A variant against the document it was made from: the difference gives the variant, the
    // comparison of the two block lists gives the variant's list, and a merge of the variant
    // with the document unchanged on the other side is the variant, from either side and
    // without a conflict. The merged text is compared (finding 5 of the review of 0.1.2).
    if parts.first().is_some_and(|first| first == "variants") {
        let original = read(
            &parts[2..]
                .iter()
                .fold(corpus(), |path, part| path.join(part)),
        );
        the_difference_gives_the_new_text(&original, &text);
        comparing_and_applying_gives_the_new_list(&original, &text, &mut Counted(0));
        merging_with_an_unchanged_side_gives_the_other(&original, &text);
    }
    edited
}

/// Protects T1 and T2 over the whole corpus (the acceptance of the model): for each of its
/// 2,470 documents the blocks and gaps are the text, and every block of it can be deleted with
/// the rest unchanged, byte for byte.
#[test]
#[ignore = "slow"]
fn the_properties_hold_for_every_document_of_the_corpus() {
    let mut documents = Vec::new();
    documents_under(&corpus(), &mut Vec::new(), &mut documents);
    assert_eq!(
        documents.len(),
        DOCUMENTS,
        "the corpus in {} is not whole: make it with `node corpus/generate.mjs`",
        corpus().display()
    );
    let workers = std::thread::available_parallelism().map_or(4, std::num::NonZero::get);
    // The largest documents first, and dealt out in turn, so that no worker gets them all.
    documents.sort_by_key(|(_, file)| {
        std::cmp::Reverse(std::fs::metadata(file).map_or(0, |data| data.len()))
    });
    let blocks: usize = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|worker| {
                let documents = &documents;
                scope.spawn(move || {
                    documents
                        .iter()
                        .skip(worker)
                        .step_by(workers)
                        .map(|(parts, file)| check_document(parts, file))
                        .sum::<usize>()
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| {
                handle
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .sum()
    });
    println!(
        "the properties held for {} documents and {blocks} blocks",
        documents.len()
    );
    // The corpus is pinned by a hash, so the number of blocks is one number. A parser that
    // sees other blocks in it changes this on purpose.
    assert_eq!(blocks, 122_468, "the blocks that were edited");
}
