use super::{Problem, Result};
use icu_casemap::CaseMapper;

/// Excel's match is uncertain when simple and full case folding disagree.
pub(super) fn fold(text: &str) -> Result<String> {
    let mapper = CaseMapper::new();
    let mut folded = String::with_capacity(text.len());
    for c in text.chars() {
        let simple = mapper.simple_fold(c);
        if !c.is_ascii()
            && mapper
                .fold_string(c.encode_utf8(&mut [0; 4]))
                .chars()
                .ne([simple])
        {
            return Err(Problem::unsupported(format!(
                "文字 {c}（U+{:04X}）は単純な case folding と完全な case folding が異なり、Excel の照合結果は未確認です。",
                u32::from(c)
            )));
        }
        folded.push(simple);
    }
    Ok(folded)
}

/// The criterion was checked and folded once, before visiting any cells.
pub(super) fn matches_criterion(criterion: &str, cell: &str) -> Result<bool> {
    let reason = match fold(cell) {
        Ok(folded) => return Ok(folded == criterion),
        Err(reason) => reason,
    };

    // An unrelated ambiguous cell must not prevent counting other matches.
    // Use the possible spellings only to rule out a match. For dotted İ,
    // Excel's choice between i and i + COMBINING DOT ABOVE is also unknown.
    let mapper = CaseMapper::new();
    if cell
        .chars()
        .map(|c| mapper.simple_fold(c))
        .eq(criterion.chars())
        || mapper.fold_string(cell) == criterion
        || (cell.contains('İ') && mapper.fold_string(&cell.replace('İ', "i")) == criterion)
    {
        Err(reason)
    } else {
        Ok(false)
    }
}
