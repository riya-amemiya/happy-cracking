use crate::Error;

const MAX_NAME_LENGTH: usize = 253;
const MAX_LABEL_LENGTH: usize = 63;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    Reference,
    Presented,
    Permitted,
    Excluded,
}

impl Role {
    const fn is_constraint(self) -> bool {
        matches!(self, Self::Permitted | Self::Excluded)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Label {
    Start,
    NonNumeric,
    AllNumeric,
    Zero,
    HexNumber,
    EndsInHyphen,
}

pub(crate) fn reference_name(text: &str) -> Option<&str> {
    let input = text.as_bytes();
    if input.is_empty() || input.len() > MAX_NAME_LENGTH {
        return None;
    }
    let mut start = 0;
    let mut state = Label::Start;
    let mut index = 0;
    loop {
        match input.get(index).copied() {
            Some(byte @ (b'a'..=b'z' | b'A'..=b'Z' | b'_')) => {
                state = match (state, byte) {
                    (Label::Zero, b'x' | b'X') | (Label::HexNumber, b'a'..=b'f' | b'A'..=b'F') => {
                        Label::HexNumber
                    }
                    _ => Label::NonNumeric,
                };
            }
            Some(byte @ b'0'..=b'9') => {
                state = match state {
                    Label::Start if byte == b'0' => Label::Zero,
                    Label::Start | Label::AllNumeric | Label::Zero => Label::AllNumeric,
                    Label::HexNumber => Label::HexNumber,
                    Label::NonNumeric | Label::EndsInHyphen => Label::NonNumeric,
                };
            }
            Some(b'.') | None => {
                let length = index - start;
                if length == 0 || length > MAX_LABEL_LENGTH || state == Label::EndsInHyphen {
                    return None;
                }
                if index + 1 >= input.len() {
                    break;
                }
                index += 1;
                start = index;
                state = Label::Start;
                continue;
            }
            Some(b'-') if index != start => state = Label::EndsInHyphen,
            _ => return None,
        }
        index += 1;
    }
    if matches!(state, Label::AllNumeric | Label::Zero | Label::HexNumber) {
        return None;
    }
    Some(text.strip_suffix('.').unwrap_or(text))
}

pub(crate) fn matches_reference(presented: &[u8], reference: &[u8]) -> Result<bool, Error> {
    matches(presented, Role::Reference, reference)
}

pub(crate) fn matches(presented: &[u8], role: Role, reference: &[u8]) -> Result<bool, Error> {
    if !is_valid(presented, Role::Presented, true) {
        return Err(Error::MalformedDnsIdentifier);
    }
    if !is_valid(reference, role, false) {
        return Err(if role.is_constraint() {
            Error::MalformedNameConstraint
        } else {
            Error::MalformedDnsIdentifier
        });
    }
    let mut p = 0;
    let mut r = 0;
    if role.is_constraint() && presented.len() > reference.len() {
        if reference.is_empty() {
            return Ok(true);
        }
        if reference[0] == b'.' {
            p = presented.len() - reference.len();
        } else {
            p = presented.len() - reference.len() - 1;
            if presented[p] != b'.' {
                return Ok(false);
            }
            p += 1;
        }
    }
    if presented.get(p) == Some(&b'*') && role != Role::Permitted {
        p += 1;
        loop {
            if r == reference.len() {
                return Ok(false);
            }
            r += 1;
            if reference.get(r) == Some(&b'.') {
                break;
            }
        }
    }
    loop {
        let (Some(&ours), Some(&theirs)) = (presented.get(p), reference.get(r)) else {
            return Ok(false);
        };
        p += 1;
        r += 1;
        if !ours.eq_ignore_ascii_case(&theirs) {
            return Ok(false);
        }
        if p == presented.len() {
            if ours == b'.' {
                return Err(Error::MalformedDnsIdentifier);
            }
            break;
        }
    }
    if r < reference.len() {
        if !role.is_constraint() {
            if reference[r] != b'.' {
                return Ok(false);
            }
            r += 1;
        }
        if r < reference.len() {
            return Ok(false);
        }
    }
    Ok(true)
}

fn is_valid(name: &[u8], role: Role, wildcards: bool) -> bool {
    if name.len() > MAX_NAME_LENGTH {
        return false;
    }
    if role.is_constraint() && name.is_empty() {
        return true;
    }
    let mut index = 0;
    let mut dots = 0;
    let mut label_length = 0;
    let mut all_numeric = false;
    let mut ends_with_hyphen = false;
    let wildcard = wildcards && name.first() == Some(&b'*');
    let mut first_byte = !wildcard;
    if wildcard {
        if name.get(1) != Some(&b'.') {
            return false;
        }
        index = 2;
        dots += 1;
    }
    loop {
        match name.get(index) {
            Some(b'-') => {
                if label_length == 0 {
                    return false;
                }
                all_numeric = false;
                ends_with_hyphen = true;
                label_length += 1;
            }
            Some(b'0'..=b'9') => {
                if label_length == 0 {
                    all_numeric = true;
                }
                ends_with_hyphen = false;
                label_length += 1;
            }
            Some(b'a'..=b'z' | b'A'..=b'Z' | b'_') => {
                all_numeric = false;
                ends_with_hyphen = false;
                label_length += 1;
            }
            Some(b'.') => {
                dots += 1;
                if label_length == 0 && (!role.is_constraint() || !first_byte) {
                    return false;
                }
                if ends_with_hyphen {
                    return false;
                }
                label_length = 0;
            }
            _ => return false,
        }
        if label_length > MAX_LABEL_LENGTH {
            return false;
        }
        first_byte = false;
        index += 1;
        if index == name.len() {
            break;
        }
    }
    if label_length == 0 && role != Role::Reference {
        return false;
    }
    if ends_with_hyphen || all_numeric {
        return false;
    }
    if wildcard {
        let labels = if label_length == 0 { dots } else { dots + 1 };
        if labels < 3 {
            return false;
        }
    }
    true
}
