//! Dumps the Rust Unicode data in the same shape as bench/ts-unicode.ts, for the expressions V8 accepts

use lagune_regex_core::syntax::codeset::range_set;
use lagune_regex_core::syntax::unicode::{
    case_closure, case_representative, emoji_components, property_set, space_set, string_property_singles, word_set,
};
use serde_json::json;

fn main() {
    let expressions = std::fs::read_to_string(std::env::args().nth(1).expect("expressions")).expect("readable");
    let accepted: std::collections::HashSet<String> = std::fs::read_to_string(std::env::args().nth(2).expect("accepted keys"))
        .expect("readable")
        .lines()
        .map(str::to_string)
        .collect();
    let write = |key: String, value: serde_json::Value| println!("{}", json!([key, value]));

    for expression in expressions.lines().filter(|line| accepted.contains(&format!("p:{line}"))) {
        write(format!("p:{expression}"), json!(property_set(expression).to_vec()));
    }

    write("space".into(), json!(space_set().to_vec()));
    write("word iu".into(), json!(word_set(true, true).to_vec()));
    write("emoji components".into(), json!(emoji_components().to_vec()));

    for name in ["Basic_Emoji", "RGI_Emoji", "RGI_Emoji_Flag_Sequence"] {
        write(format!("singles:{name}"), json!(string_property_singles(name).map(|set| set.to_vec())));
    }

    for unicode in [false, true] {
        let limit = if unicode { 0x110000 } else { 0x10000 };

        write(format!("closure all {unicode}"), json!(case_closure(&range_set(0, limit), unicode).len()));

        let representatives: Vec<u32> = (0..limit)
            .filter_map(|point| {
                let representative = case_representative(point, unicode);

                (representative != point).then_some([point, representative])
            })
            .flatten()
            .collect();

        write(format!("representatives {unicode}"), json!(representatives));
    }
}
