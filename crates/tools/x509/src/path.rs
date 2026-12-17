use std::cell::OnceCell;
use std::ops::ControlFlow;

use hc_roots::Anchor;

use crate::cert::Certificate;
use crate::der::{self, OID, Reader};
use crate::{Error, constraints, signature, time};

const MAX_SUB_CA_COUNT: usize = 6;
const SERVER_AUTH: [u8; 8] = [0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x01];
const DISTRUSTED: [&[u8]; 8] = [
    include_bytes!("distrusted/EMDVTLSCAG3B.spki.der"),
    include_bytes!("distrusted/EMDVTLSCAG3C.spki.der"),
    include_bytes!("distrusted/EMEVTLSCAG3B.spki.der"),
    include_bytes!("distrusted/EMEVTLSCAG3C.spki.der"),
    include_bytes!("distrusted/EMOVTLSCAG3B.spki.der"),
    include_bytes!("distrusted/EMOVTLSCAG3C.spki.der"),
    include_bytes!("distrusted/EMOVCSCAG3B.spki.der"),
    include_bytes!("distrusted/EMOVCSCAG3C.spki.der"),
];

type Flow = ControlFlow<Error, Error>;

pub(crate) struct Budget {
    signatures: usize,
    build_calls: usize,
    name_comparisons: usize,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            signatures: 100,
            build_calls: 200_000,
            name_comparisons: 250_000,
        }
    }
}

impl Budget {
    pub(crate) fn check_signature(&mut self) -> Result<(), Error> {
        self.signatures = self
            .signatures
            .checked_sub(1)
            .ok_or(Error::MaximumSignatureChecksExceeded)?;
        Ok(())
    }

    fn build_call(&mut self) -> Result<(), Error> {
        self.build_calls = self
            .build_calls
            .checked_sub(1)
            .ok_or(Error::MaximumPathBuildCallsExceeded)?;
        Ok(())
    }

    pub(crate) fn compare_names(&mut self) -> Result<(), Error> {
        self.name_comparisons = self
            .name_comparisons
            .checked_sub(1)
            .ok_or(Error::MaximumNameConstraintComparisonsExceeded)?;
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    EndEntity,
    Issuer,
}

struct Path<'p, 'a> {
    certificates: [&'p Certificate<'a>; MAX_SUB_CA_COUNT + 1],
    len: usize,
}

impl<'p, 'a> Path<'p, 'a> {
    const fn head(&self) -> &'p Certificate<'a> {
        self.certificates[self.len - 1]
    }

    fn certificates(&self) -> &[&'p Certificate<'a>] {
        &self.certificates[..self.len]
    }
}

struct Builder<'p, 'a> {
    intermediates: &'p [&'a [u8]],
    parsed: &'p [OnceCell<Result<Certificate<'a>, Error>>],
    anchors: &'p [Anchor],
    now: u64,
}

pub(crate) fn verify(
    end_entity: &Certificate<'_>,
    intermediates: &[&[u8]],
    anchors: &[Anchor],
    now: u64,
) -> Result<(), Error> {
    let parsed: Vec<OnceCell<Result<Certificate<'_>, Error>>> =
        intermediates.iter().map(|_| OnceCell::new()).collect();
    let builder = Builder {
        intermediates,
        parsed: &parsed,
        anchors,
        now,
    };
    let mut path = Path {
        certificates: [end_entity; MAX_SUB_CA_COUNT + 1],
        len: 1,
    };
    match builder.build(&mut path, 0, &mut Budget::default()) {
        Ok(()) => Ok(()),
        Err(ControlFlow::Break(error) | ControlFlow::Continue(error)) => Err(error),
    }
}

impl<'p, 'a> Builder<'p, 'a> {
    fn build(
        &self,
        path: &mut Path<'p, 'a>,
        sub_ca_count: usize,
        budget: &mut Budget,
    ) -> Result<(), Flow> {
        let head = path.head();
        if DISTRUSTED.contains(&head.spki) {
            return Err(Error::CertDistrusted.into());
        }
        let role = if path.len == 1 {
            Role::EndEntity
        } else {
            Role::Issuer
        };
        check_properties(head, self.now, role, sub_ca_count)?;
        let mut error = Error::UnknownIssuer;
        for anchor in self.anchors {
            match try_anchor(path, anchor, budget) {
                Ok(()) => return Ok(()),
                Err(ControlFlow::Break(fatal)) => return Err(ControlFlow::Break(fatal)),
                Err(ControlFlow::Continue(other)) => error = error.most_specific(other),
            }
        }
        for index in 0..self.intermediates.len() {
            match self.try_intermediate(path, index, role, sub_ca_count, budget) {
                Ok(()) => return Ok(()),
                Err(ControlFlow::Break(fatal)) => return Err(ControlFlow::Break(fatal)),
                Err(ControlFlow::Continue(other)) => error = error.most_specific(other),
            }
        }
        Err(error.into())
    }

    fn try_intermediate(
        &self,
        path: &mut Path<'p, 'a>,
        index: usize,
        role: Role,
        sub_ca_count: usize,
        budget: &mut Budget,
    ) -> Result<(), Flow> {
        let candidate = match self.parsed[index]
            .get_or_init(|| Certificate::parse(self.intermediates[index]))
        {
            Ok(candidate) => candidate,
            Err(error) => return Err((*error).into()),
        };
        if candidate.subject != path.head().issuer {
            return Err(Error::UnknownIssuer.into());
        }
        if path.certificates().iter().any(|previous| {
            previous.spki == candidate.spki && previous.subject == candidate.subject
        }) {
            return Err(Error::UnknownIssuer.into());
        }
        let next_sub_ca_count = match role {
            Role::EndEntity => sub_ca_count,
            Role::Issuer => sub_ca_count + 1,
        };
        budget.build_call()?;
        if path.len > MAX_SUB_CA_COUNT {
            return Err(Error::MaximumPathDepthExceeded.into());
        }
        path.certificates[path.len] = candidate;
        path.len += 1;
        let result = self.build(path, next_sub_ca_count, budget);
        if result.is_err() {
            path.len -= 1;
        }
        result
    }
}

fn try_anchor(path: &Path<'_, '_>, anchor: &Anchor, budget: &mut Budget) -> Result<(), Flow> {
    if anchor.subject != path.head().issuer {
        return Err(Error::UnknownIssuer.into());
    }
    if DISTRUSTED.contains(&anchor.subject_public_key_info) {
        return Err(Error::CertDistrusted.into());
    }
    let mut spki: &[u8] = anchor.subject_public_key_info;
    for certificate in path.certificates().iter().rev() {
        signature::verify_signed_data(spki, &certificate.signed, budget)?;
        spki = certificate.spki;
    }
    let mut name_constraints: Option<&[u8]> = anchor.name_constraints;
    for index in (0..path.len).rev() {
        if let Some(name_constraints) = name_constraints {
            constraints::check(name_constraints, &path.certificates[..=index], budget)?;
        }
        name_constraints = path.certificates[index].name_constraints;
    }
    Ok(())
}

fn check_properties(
    certificate: &Certificate<'_>,
    now: u64,
    role: Role,
    sub_ca_count: usize,
) -> Result<(), Error> {
    time::check_validity(certificate.validity, now)?;
    match certificate.basic_constraints {
        Some(basic_constraints) => der::read_all(basic_constraints, Error::BadDer, |reader| {
            let is_ca = reader.boolean()?;
            let path_len = if reader.at_end() {
                None
            } else {
                Some(reader.small_integer()?)
            };
            check_basic_constraints(role, is_ca, path_len, sub_ca_count)
        })?,
        None => check_basic_constraints(role, false, None, sub_ca_count)?,
    }
    check_eku(certificate.eku)
}

fn check_basic_constraints(
    role: Role,
    is_ca: bool,
    path_len: Option<u8>,
    sub_ca_count: usize,
) -> Result<(), Error> {
    match (role, is_ca, path_len) {
        (Role::EndEntity, true, _) => Err(Error::CaUsedAsEndEntity),
        (Role::Issuer, false, _) => Err(Error::EndEntityUsedAsCa),
        (Role::Issuer, true, Some(path_len)) if sub_ca_count > usize::from(path_len) => {
            Err(Error::PathLenConstraintViolated)
        }
        _ => Ok(()),
    }
}

fn check_eku(eku: Option<&[u8]>) -> Result<(), Error> {
    let Some(eku) = eku else {
        return Ok(());
    };
    if eku.is_empty() {
        return Err(Error::EmptyEkuExtension);
    }
    let mut reader = Reader::new(eku);
    while !reader.at_end() {
        if reader.expect(OID)? == SERVER_AUTH {
            return Ok(());
        }
    }
    Err(Error::RequiredEkuNotFound)
}
