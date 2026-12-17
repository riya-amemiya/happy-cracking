use crate::Error;
use crate::cert::Certificate;
use crate::der::{self, CONTEXT_0, CONTEXT_1, Reader, SEQUENCE};
use crate::dns::{self, Role};
use crate::name::{GeneralName, Names};
use crate::path::Budget;

pub(crate) fn check(
    constraints: &[u8],
    certificates: &[&Certificate<'_>],
    budget: &mut Budget,
) -> Result<(), Error> {
    der::read_all(constraints, Error::BadDer, |reader| {
        let permitted = subtrees(reader, CONTEXT_0)?;
        let excluded = subtrees(reader, CONTEXT_1)?;
        for certificate in certificates.iter().rev() {
            for name in Names::new(certificate.subject_alt_name) {
                conforms(name?, permitted, excluded, budget)?;
            }
            conforms(GeneralName::Directory, permitted, excluded, budget)?;
        }
        Ok(())
    })
}

fn subtrees<'a>(reader: &mut Reader<'a>, tag: u8) -> Result<Option<&'a [u8]>, Error> {
    if reader.peek(tag) {
        reader.expect(tag).map(Some)
    } else {
        Ok(None)
    }
}

fn conforms(
    name: GeneralName<'_>,
    permitted: Option<&[u8]>,
    excluded: Option<&[u8]>,
    budget: &mut Budget,
) -> Result<(), Error> {
    for (role, subtrees) in [(Role::Permitted, permitted), (Role::Excluded, excluded)] {
        let Some(subtrees) = subtrees else {
            continue;
        };
        let mut reader = Reader::new(subtrees);
        let mut inside = false;
        let mut outside = false;
        while !reader.at_end() {
            budget.compare_names()?;
            let base = der::read_all(reader.expect(SEQUENCE)?, Error::TrailingData, |subtree| {
                GeneralName::read(subtree)
            })?;
            let contained = match (name, base) {
                (GeneralName::Dns(name), GeneralName::Dns(base)) => dns::matches(name, role, base)?,
                (GeneralName::Directory, GeneralName::Directory)
                | (GeneralName::Uri, GeneralName::Uri) => role == Role::Excluded,
                (GeneralName::Ip(name), GeneralName::Ip(base)) => ip_matches(name, base)?,
                (GeneralName::Unsupported(name), GeneralName::Unsupported(base))
                    if name == base =>
                {
                    return Err(Error::NameConstraintViolation);
                }
                _ => continue,
            };
            match (role, contained) {
                (Role::Excluded, true) => return Err(Error::NameConstraintViolation),
                (Role::Permitted, true) => inside = true,
                (Role::Permitted, false) => outside = true,
                _ => {}
            }
        }
        if outside && !inside {
            return Err(Error::NameConstraintViolation);
        }
    }
    Ok(())
}

fn ip_matches(name: &[u8], constraint: &[u8]) -> Result<bool, Error> {
    match (name.len(), constraint.len()) {
        (4, 8) | (16, 32) => {}
        (4, 32) | (16, 8) => return Ok(false),
        (4 | 16, _) => return Err(Error::InvalidNetworkMaskConstraint),
        _ => return Err(Error::BadDer),
    }
    let (address, mask) = constraint.split_at(name.len());
    let mut seen_zero_bit = false;
    for ((&name, &address), &mask) in name.iter().zip(address).zip(mask) {
        if mask.leading_ones() + mask.trailing_zeros() != 8 || (seen_zero_bit && mask != 0) {
            return Err(Error::InvalidNetworkMaskConstraint);
        }
        if mask != 0xff {
            seen_zero_bit = true;
        }
        if (name ^ address) & mask != 0 {
            return Ok(false);
        }
    }
    Ok(true)
}
