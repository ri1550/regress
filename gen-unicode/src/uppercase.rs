use std::collections::HashMap;

use crate::{DeltaBlock, FoldPair, GenUnicode};

impl GenUnicode {
    /// Generate the table used by `Canonicalize` in non-Unicode mode.
    ///
    /// Per https://tc39.es/ecma262/#sec-runtime-semantics-canonicalize-ch, a code
    /// unit maps to its full uppercase (`toUppercase`) only when that is a single
    /// code unit, and a non-ASCII code unit never maps to an ASCII one. So `ß`
    /// (uppercase `SS`), `ᾀ` (uppercase `ἈΙ`), `ſ` (uppercase `S`) and `ı`
    /// (uppercase `I`) map to themselves, and code points outside the BMP, which
    /// are two code units, are never mapped.
    pub(crate) fn generate_uppercase(&mut self) {
        let mut fold_pairs = Vec::new();

        let full_uppercase: HashMap<u32, Vec<u32>> = self
            .special_case_mappings
            .iter()
            .filter(|m| m.conditions.is_empty())
            .map(|m| {
                (
                    m.codepoint.value(),
                    m.uppercase.iter().map(|c| c.value()).collect(),
                )
            })
            .collect();

        for data in &self.data {
            let orig = data.codepoint.value();
            let upper = match full_uppercase.get(&orig) {
                Some(full) if full.len() == 1 => full[0],
                Some(_) => continue,
                None => match data.simple_uppercase_mapping {
                    Some(upper) => upper.value(),
                    None => continue,
                },
            };
            if upper == orig || orig > 0xFFFF || upper > 0xFFFF || (orig >= 128 && upper < 128) {
                continue;
            }
            fold_pairs.push(FoldPair {
                orig,
                folded: upper,
            });
        }

        let mut delta_blocks: Vec<DeltaBlock> = Vec::new();
        for fp in &fold_pairs {
            match delta_blocks.last_mut() {
                Some(ref mut db) if db.can_append(*fp) => db.append(*fp),
                _ => delta_blocks.push(DeltaBlock::create(*fp)),
            }
        }

        let mut lines = Vec::new();
        for db in &delta_blocks {
            lines.push(format!(
                "FoldRange::from({start:#04X}, {length}, {delta}, {modulo}),",
                start = db.first().orig,
                length = db.length(),
                delta = db.delta(),
                modulo = db.stride().unwrap_or(1),
            ));
        }

        self.scope.raw(format!(
            "pub(crate) const TO_UPPERCASE: [FoldRange; {}] = [\n    {}\n];",
            delta_blocks.len(),
            lines.join("\n    ")
        ));
    }
}
