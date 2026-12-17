use hc_roots::Anchor;
use hc_tls_provider::verify::Algorithm;

use crate::der::{self, CONTEXT_0, CONTEXT_3, INTEGER, OCTET_STRING, OID, Reader, SEQUENCE};
use crate::name::ServerName;
use crate::{Error, name, path, signature};

const SCT_LIST: [u8; 10] = [0x2b, 0x06, 0x01, 0x04, 0x01, 0xd6, 0x79, 0x02, 0x04, 0x02];
const ID_CE: [u8; 2] = [0x55, 0x1d];

pub(crate) struct SignedData<'a> {
    pub(crate) data: &'a [u8],
    pub(crate) algorithm: &'a [u8],
    pub(crate) signature: &'a [u8],
}

pub struct Certificate<'a> {
    pub(crate) signed: SignedData<'a>,
    pub(crate) issuer: &'a [u8],
    pub(crate) validity: &'a [u8],
    pub(crate) subject: &'a [u8],
    pub(crate) spki: &'a [u8],
    pub(crate) basic_constraints: Option<&'a [u8]>,
    pub(crate) eku: Option<&'a [u8]>,
    pub(crate) name_constraints: Option<&'a [u8]>,
    pub(crate) subject_alt_name: Option<&'a [u8]>,
}

#[derive(Default)]
struct Seen {
    key_usage: bool,
    crl_distribution_points: bool,
    scts: bool,
}

struct Extension<'a> {
    id: &'a [u8],
    critical: bool,
    value: &'a [u8],
}

impl<'a> Certificate<'a> {
    pub fn parse(der: &'a [u8]) -> Result<Self, Error> {
        let (tbs, signed) = der::read_all(der, Error::TrailingData, |outer| {
            outer.nested(SEQUENCE, Error::TrailingData, |certificate| {
                let start = certificate.remaining();
                let tbs = certificate.expect(SEQUENCE)?;
                let data = &start[..start.len() - certificate.remaining().len()];
                let algorithm = certificate.expect(SEQUENCE)?;
                let signature = certificate.bit_string_without_unused_bits()?;
                Ok((
                    tbs,
                    SignedData {
                        data,
                        algorithm,
                        signature,
                    },
                ))
            })
        })?;
        der::read_all(tbs, Error::TrailingData, |tbs| {
            tbs.nested(CONTEXT_0, Error::UnsupportedCertVersion, |version| {
                if version.small_integer()? == 2 {
                    Ok(())
                } else {
                    Err(Error::UnsupportedCertVersion)
                }
            })?;
            tbs.expect(INTEGER)?;
            if tbs.expect(SEQUENCE)? != signed.algorithm {
                return Err(Error::SignatureAlgorithmMismatch);
            }
            let mut certificate = Self {
                signed,
                issuer: tbs.expect(SEQUENCE)?,
                validity: tbs.expect(SEQUENCE)?,
                subject: tbs.expect(SEQUENCE)?,
                spki: tbs.expect(SEQUENCE)?,
                basic_constraints: None,
                eku: None,
                name_constraints: None,
                subject_alt_name: None,
            };
            if !tbs.at_end() {
                let mut seen = Seen::default();
                tbs.nested(CONTEXT_3, Error::TrailingData, |tagged| {
                    tagged.nested(SEQUENCE, Error::TrailingData, |extensions| {
                        while !extensions.at_end() {
                            extensions.nested(SEQUENCE, Error::TrailingData, |extension| {
                                let extension = Extension {
                                    id: extension.expect(OID)?,
                                    critical: extension.boolean()?,
                                    value: extension.expect(OCTET_STRING)?,
                                };
                                certificate.remember(&extension, &mut seen)
                            })?;
                        }
                        Ok(())
                    })
                })?;
            }
            Ok(certificate)
        })
    }

    fn remember(&mut self, extension: &Extension<'a>, seen: &mut Seen) -> Result<(), Error> {
        if extension.id == SCT_LIST {
            return mark_once(&mut seen.scts, || {
                der::read_all(extension.value, Error::BadDer, |value| {
                    value.expect(OCTET_STRING)
                })
            });
        }
        let number = match *extension.id {
            [first, second, number] if [first, second] == ID_CE => number,
            _ => return unsupported(extension),
        };
        let slot = match number {
            15 => return mark_once(&mut seen.key_usage, || Ok(())),
            17 => &mut self.subject_alt_name,
            19 => &mut self.basic_constraints,
            30 => &mut self.name_constraints,
            31 => {
                return mark_once(&mut seen.crl_distribution_points, || {
                    sequence(extension.value)
                });
            }
            37 => &mut self.eku,
            _ => return unsupported(extension),
        };
        if slot.is_some() {
            return Err(Error::ExtensionValueInvalid);
        }
        *slot = Some(sequence(extension.value)?);
        Ok(())
    }

    pub fn verify_signature(
        &self,
        algorithm: &Algorithm,
        message: &[u8],
        signature: &[u8],
    ) -> Result<(), Error> {
        signature::verify(algorithm, self.spki, message, signature)
    }

    pub fn verify_for_server(
        &self,
        intermediates: &[&[u8]],
        anchors: &[Anchor],
        now: u64,
    ) -> Result<(), Error> {
        path::verify(self, intermediates, anchors, now)
    }

    pub fn verify_name(&self, name: &ServerName) -> Result<(), Error> {
        name::verify(self.subject_alt_name, name)
    }
}

fn mark_once<T>(seen: &mut bool, parse: impl FnOnce() -> Result<T, Error>) -> Result<(), Error> {
    if *seen {
        return Err(Error::ExtensionValueInvalid);
    }
    parse()?;
    *seen = true;
    Ok(())
}

fn sequence(value: &[u8]) -> Result<&[u8], Error> {
    der::read_all(value, Error::BadDer, |reader: &mut Reader<'_>| {
        reader.expect(SEQUENCE)
    })
}

const fn unsupported(extension: &Extension<'_>) -> Result<(), Error> {
    if extension.critical {
        Err(Error::UnsupportedCriticalExtension)
    } else {
        Ok(())
    }
}
