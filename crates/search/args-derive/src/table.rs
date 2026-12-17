use std::fmt::Write as _;

use crate::case::{kebab, shouty};
use crate::item::{Attribute, Enum, Field, Shape, Variant};

const NONE: &str = "::core::option::Option::None";
const INTEGERS: [&str; 12] = [
    "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize",
];
const COMMAND_KEYS: [&str; 2] = ["about", "name"];
const ARG_KEYS: [&str; 7] = [
    "long",
    "short",
    "help",
    "default_value",
    "default_value_t",
    "value_enum",
    "required_unless_present",
];

fn value<'a>(attributes: &'a [Attribute], name: &str, key: &str) -> Option<&'a str> {
    attributes
        .iter()
        .filter(|attribute| attribute.name == name)
        .flat_map(|attribute| &attribute.items)
        .find(|(found, _)| found == key)
        .map(|(_, value)| value.as_str())
}

fn check(attributes: &[Attribute], name: &str, known: &[&str], owner: &str) -> Result<(), String> {
    attributes
        .iter()
        .filter(|attribute| attribute.name == name)
        .flat_map(|attribute| &attribute.items)
        .find(|(key, _)| !known.contains(&key.as_str()))
        .map_or(Ok(()), |(key, _)| {
            Err(format!("{owner} has the unknown key {key} in #[{name}]"))
        })
}

fn default(field: &Field) -> (String, String) {
    let id = &field.name;
    let ty = &field.ty;
    if let Some(text) = value(&field.attributes, "arg", "default_value") {
        return (
            format!("::core::option::Option::Some({text})"),
            format!("::hc_args::field_or::<{ty}>(&mut matches, {id:?}, {text})"),
        );
    }
    let Some(text) = value(&field.attributes, "arg", "default_value_t") else {
        return (
            NONE.to_owned(),
            format!("::hc_args::field::<{ty}>(&mut matches, {id:?})"),
        );
    };
    let shown = if INTEGERS.contains(&ty.trim()) {
        format!(
            "{{ const VALUE: {ty} = {text}; \
             const DIGITS: [u8; ::hc_args::width(VALUE as i128)] = \
             ::hc_args::decimal(VALUE as i128); \
             ::hc_args::ascii(&DIGITS) }}"
        )
    } else {
        let last = text
            .rsplit(|letter: char| !letter.is_alphanumeric() && letter != '_')
            .next()
            .unwrap_or(text);
        format!("{:?}", kebab(last))
    };
    (
        format!("::core::option::Option::Some({shown})"),
        format!("matches.take({id:?}).map_or({text}, <{ty} as ::hc_args::Field>::found)"),
    )
}

fn leaf(
    variant: &Variant,
    fields: &[Field],
    name: &str,
    about: &str,
) -> Result<(String, String), String> {
    let mut specs = String::new();
    let mut reads = String::new();
    let mut index = 0;
    for field in fields {
        check(&field.attributes, "arg", &ARG_KEYS, &field.name)?;
        check(&field.attributes, "command", &[], &field.name)?;
        let long = value(&field.attributes, "arg", "long");
        let short = value(&field.attributes, "arg", "short");
        let place = if long.is_none() && short.is_none() {
            index += 1;
            index
        } else {
            0
        };
        let long = match long {
            None => NONE.to_owned(),
            Some("") => format!("::core::option::Option::Some({:?})", kebab(&field.name)),
            Some(text) => format!("::core::option::Option::Some({text})"),
        };
        let (default, read) = default(field);
        let _ = write!(
            specs,
            "::hc_args::arg::<{}>({:?}, {place}, {long}, {:?}, {default})",
            field.ty,
            field.name,
            shouty(&field.name)
        );
        match short {
            None => {}
            Some("") => {
                let letter = field.name.chars().next().unwrap_or('-');
                let _ = write!(specs, ".short({letter:?})");
            }
            Some(text) => {
                let _ = write!(specs, ".short({text})");
            }
        }
        if let Some(help) = value(&field.attributes, "arg", "help") {
            let _ = write!(specs, ".help({help})");
        }
        if let Some(other) = value(&field.attributes, "arg", "required_unless_present") {
            let _ = write!(specs, ".unless(&[{other}])");
        }
        specs.push(',');
        let _ = write!(reads, "{}: {read},", field.name);
    }
    let made = match &variant.shape {
        Shape::Unit => format!("Self::{}", variant.name),
        _ => format!("Self::{} {{ {reads} }}", variant.name),
    };
    let taken = if fields.is_empty() {
        ""
    } else {
        "let mut matches = matches;"
    };
    Ok((
        format!("&::hc_args::Command::new({name}, {about}, &[{specs} ::hc_args::HELP]).unique(),"),
        format!("if name == {name} {{ {taken} return ::core::result::Result::Ok({made}); }}"),
    ))
}

fn group(variant: &Variant, field: &Field, name: &str, about: &str) -> (String, String) {
    let ty = &field.ty;
    (
        format!(
            "&::hc_args::Command::new({name}, {about}, &[::hc_args::HELP])\
             .subcommands(<{ty} as ::hc_args::Subcommand>::COMMANDS)\
             .bits(::hc_args::REQUIRED).help_command().help_when_empty().unique(),"
        ),
        format!(
            "if name == {name} {{ \
             let mut matches = matches; \
             return match <{ty} as ::hc_args::Subcommand>::from_matches(&mut matches) {{ \
             ::core::option::Option::Some(found) => \
             ::core::result::Result::Ok(Self::{} {{ {}: found }}), \
             ::core::option::Option::None => ::core::result::Result::Err(matches), \
             }}; }}",
            variant.name, field.name
        ),
    )
}

fn nested(item: &Enum) -> Result<String, String> {
    let mut commands = String::new();
    let mut picks = String::new();
    for variant in &item.variants {
        check(&variant.attributes, "command", &COMMAND_KEYS, &variant.name)?;
        let name = value(&variant.attributes, "command", "name")
            .map_or_else(|| format!("{:?}", kebab(&variant.name)), str::to_owned);
        let about = value(&variant.attributes, "command", "about").unwrap_or("\"\"");
        let fields: &[Field] = match &variant.shape {
            Shape::Named(fields) => fields,
            Shape::Unit => &[],
            Shape::Tuple(_) => {
                return Err(format!(
                    "the variant {} needs named fields or #[command(flatten)]",
                    variant.name
                ));
            }
        };
        let nests = |field: &&Field| value(&field.attributes, "command", "subcommand").is_some();
        let (command, pick) = match fields.iter().find(nests) {
            Some(field) if fields.len() == 1 => group(variant, field, &name, about),
            Some(_) => {
                return Err(format!(
                    "the subcommand field of {} stands alone",
                    variant.name
                ));
            }
            None => leaf(variant, fields, &name, about)?,
        };
        commands.push_str(&command);
        picks.push_str(&pick);
    }
    Ok(format!(
        "#[automatically_derived] \
         impl ::hc_args::Subcommand for {} {{ \
         const COMMANDS: &'static [&'static ::hc_args::Command] = &[{commands}]; \
         fn pick(name: &str, matches: ::hc_args::Matches) \
         -> ::core::result::Result<Self, ::hc_args::Matches> {{ \
         {picks} ::core::result::Result::Err(matches) }} }}",
        item.name
    ))
}

fn flattened(item: &Enum) -> Result<String, String> {
    let mut parts = String::new();
    let mut picks = String::new();
    for variant in &item.variants {
        let Shape::Tuple(ty) = &variant.shape else {
            return Err(format!(
                "the flattened variant {} holds one unnamed field",
                variant.name
            ));
        };
        let _ = write!(parts, "<{ty} as ::hc_args::Subcommand>::COMMANDS,");
        let _ = write!(
            picks,
            "let matches = match <{ty} as ::hc_args::Subcommand>::pick(name, matches) {{ \
             ::core::result::Result::Ok(found) => \
             return ::core::result::Result::Ok(Self::{}(found)), \
             ::core::result::Result::Err(matches) => matches, }};",
            variant.name
        );
    }
    Ok(format!(
        "#[automatically_derived] \
         impl ::hc_args::Subcommand for {} {{ \
         const COMMANDS: &'static [&'static ::hc_args::Command] = {{ \
         const PARTS: &[&[&::hc_args::Command]] = &[{parts}]; \
         const ALL: [&::hc_args::Command; ::hc_args::total(PARTS)] = ::hc_args::join(PARTS); \
         &ALL }}; \
         fn pick(name: &str, matches: ::hc_args::Matches) \
         -> ::core::result::Result<Self, ::hc_args::Matches> {{ \
         {picks} ::core::result::Result::Err(matches) }} }}",
        item.name
    ))
}

pub fn subcommand(item: &Enum) -> Result<String, String> {
    let flat = item
        .variants
        .iter()
        .filter(|variant| value(&variant.attributes, "command", "flatten").is_some())
        .count();
    if flat == 0 {
        nested(item)
    } else if flat == item.variants.len() {
        flattened(item)
    } else {
        Err(format!(
            "the enum {} flattens every variant or none",
            item.name
        ))
    }
}

pub fn value_enum(item: &Enum) -> Result<String, String> {
    let Some(first) = item.variants.first() else {
        return Err(format!("the enum {} has no variant", item.name));
    };
    let mut choices = String::new();
    let mut by_index = String::new();
    let mut by_name = String::new();
    for (i, variant) in item.variants.iter().enumerate() {
        if !matches!(variant.shape, Shape::Unit) {
            return Err(format!("the variant {} cannot have fields", variant.name));
        }
        let name = kebab(&variant.name);
        let _ = write!(choices, "::hc_args::choice({name:?}, &[]),");
        if i > 0 {
            let _ = write!(
                by_index,
                "if chosen == ::core::option::Option::Some({i}) {{ return Self::{}; }}",
                variant.name
            );
            let _ = write!(
                by_name,
                "if text == {name:?} {{ return Self::{}; }}",
                variant.name
            );
        }
    }
    let (values, chosen, text) = if by_index.is_empty() {
        ("_", "", "_")
    } else {
        (
            "values",
            "let chosen = values.into_iter().find_map(::hc_args::Value::choice);",
            "text",
        )
    };
    Ok(format!(
        "#[automatically_derived] \
         impl ::hc_args::Field for {} {{ \
         const KIND: ::hc_args::Kind = ::hc_args::Kind::Choice(&[{choices}]); \
         fn found({values}: ::std::vec::Vec<::hc_args::Value>) -> Self {{ \
         {chosen} {by_index} Self::{first} }} \
         fn text({text}: &str) -> Self {{ {by_name} Self::{first} }} \
         fn absent() -> Self {{ Self::{first} }} }}",
        item.name,
        first = first.name
    ))
}

#[cfg(test)]
mod tests {
    use super::{subcommand, value_enum};
    use crate::item::{Attribute, Enum, Field, Shape, Variant};

    fn attribute(name: &str, items: &[(&str, &str)]) -> Attribute {
        Attribute {
            name: name.to_owned(),
            items: items
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect(),
        }
    }

    fn field(name: &str, ty: &str, items: &[(&str, &str)]) -> Field {
        Field {
            attributes: vec![attribute("arg", items)],
            name: name.to_owned(),
            ty: ty.to_owned(),
        }
    }

    fn variant(name: &str, shape: Shape, items: &[(&str, &str)]) -> Variant {
        Variant {
            attributes: vec![attribute("command", items)],
            name: name.to_owned(),
            shape,
        }
    }

    fn item(variants: Vec<Variant>) -> Enum {
        Enum {
            name: "Action".to_owned(),
            variants,
        }
    }

    fn leaf(fields: Vec<Field>) -> Enum {
        item(vec![variant(
            "ForgeNone",
            Shape::Named(fields),
            &[("about", "\"Forge\"")],
        )])
    }

    fn refused(code: Result<String, String>) -> String {
        code.err().unwrap_or_else(|| "accepted".to_owned())
    }

    fn written(code: Result<String, String>) -> String {
        code.unwrap_or_else(|message| panic!("{message}"))
    }

    #[test]
    fn a_variant_is_a_command_with_its_kebab_case_name_and_its_about_text() {
        let code = written(subcommand(&leaf(Vec::new())));
        assert!(code.contains(
            "&::hc_args::Command::new(\"forge-none\", \"Forge\", &[ ::hc_args::HELP]).unique(),"
        ));
    }

    #[test]
    fn the_name_key_is_the_name_of_the_command() {
        let named = item(vec![variant(
            "HttpLoad",
            Shape::Unit,
            &[("name", "\"httpload\"")],
        )]);
        let code = written(subcommand(&named));
        assert!(code.contains("::hc_args::Command::new(\"httpload\", \"\","));
        assert!(code.contains("if name == \"httpload\" {  return"));
    }

    #[test]
    fn fields_without_a_long_or_short_key_are_numbered_as_positionals() {
        let code = written(subcommand(&leaf(vec![
            field("input", "String", &[("help", "\"Text\"")]),
            field("min_len", "usize", &[("long", "")]),
            field("output", "String", &[]),
        ])));
        assert!(code.contains(
            "::hc_args::arg::<String>(\"input\", 1, ::core::option::Option::None, \"INPUT\", \
             ::core::option::Option::None).help(\"Text\"),"
        ));
        assert!(code.contains(
            "::hc_args::arg::<usize>(\"min_len\", 0, ::core::option::Option::Some(\"min-len\"), \
             \"MIN_LEN\", ::core::option::Option::None),"
        ));
        assert!(code.contains("::hc_args::arg::<String>(\"output\", 2,"));
    }

    #[test]
    fn a_bare_short_key_is_the_first_letter_and_a_given_one_is_kept() {
        let code = written(subcommand(&leaf(vec![
            field("shift", "i32", &[("short", "")]),
            field("min_len", "usize", &[("short", "'n'")]),
        ])));
        assert!(code.contains(").short('s'),"));
        assert!(code.contains(").short('n'),"));
    }

    #[test]
    fn default_value_is_shown_as_written_and_parsed_when_the_field_is_absent() {
        let code = written(subcommand(&leaf(vec![field(
            "shift",
            "i32",
            &[("long", ""), ("default_value", "\"13\"")],
        )])));
        assert!(code.contains("\"SHIFT\", ::core::option::Option::Some(\"13\")),"));
        assert!(
            code.contains("shift: ::hc_args::field_or::<i32>(&mut matches, \"shift\", \"13\"),")
        );
    }

    #[test]
    fn default_value_t_of_an_integer_is_shown_in_decimal_digits() {
        let code = written(subcommand(&leaf(vec![field(
            "count",
            "usize",
            &[("long", ""), ("default_value_t", "4")],
        )])));
        assert!(code.contains("const VALUE: usize = 4;"));
        assert!(code.contains(
            "count: matches.take(\"count\").map_or(4, <usize as ::hc_args::Field>::found),"
        ));
    }

    #[test]
    fn default_value_t_of_a_variant_is_shown_as_its_kebab_case_name() {
        let code = written(subcommand(&leaf(vec![field(
            "encoding",
            "Encoding",
            &[("long", ""), ("default_value_t", "Encoding :: Utf16le")],
        )])));
        assert!(code.contains("\"ENCODING\", ::core::option::Option::Some(\"utf16le\")),"));
    }

    #[test]
    fn required_unless_present_names_the_other_argument() {
        let code = written(subcommand(&leaf(vec![field(
            "token",
            "Option<String>",
            &[("required_unless_present", "\"payload\"")],
        )])));
        assert!(code.contains(".unless(&[\"payload\"]),"));
    }

    #[test]
    fn a_subcommand_field_makes_a_command_that_nests_the_commands_of_its_type() {
        let nesting = item(vec![variant(
            "Text",
            Shape::Named(vec![Field {
                attributes: vec![attribute("command", &[("subcommand", "")])],
                name: "action".to_owned(),
                ty: "TextAction".to_owned(),
            }]),
            &[("about", "\"Text tools\"")],
        )]);
        let code = written(subcommand(&nesting));
        assert!(code.contains(
            "&::hc_args::Command::new(\"text\", \"Text tools\", &[::hc_args::HELP])\
             .subcommands(<TextAction as ::hc_args::Subcommand>::COMMANDS)\
             .bits(::hc_args::REQUIRED).help_command().help_when_empty().unique(),"
        ));
    }

    #[test]
    fn a_subcommand_field_beside_another_field_is_refused() {
        let crowded = item(vec![variant(
            "Text",
            Shape::Named(vec![
                Field {
                    attributes: vec![attribute("command", &[("subcommand", "")])],
                    name: "action".to_owned(),
                    ty: "TextAction".to_owned(),
                },
                field("input", "String", &[]),
            ]),
            &[],
        )]);
        assert_eq!(
            refused(subcommand(&crowded)),
            "the subcommand field of Text stands alone"
        );
    }

    #[test]
    fn an_unknown_key_of_an_arg_attribute_is_refused_with_the_field() {
        let code = subcommand(&leaf(vec![field("input", "String", &[("env", "\"X\"")])]));
        assert_eq!(refused(code), "input has the unknown key env in #[arg]");
    }

    #[test]
    fn an_unknown_key_of_a_command_attribute_is_refused_with_the_variant() {
        let odd = item(vec![variant("Encode", Shape::Unit, &[("alias", "\"e\"")])]);
        assert_eq!(
            refused(subcommand(&odd)),
            "Encode has the unknown key alias in #[command]"
        );
    }

    #[test]
    fn a_variant_with_unnamed_fields_needs_the_flatten_key() {
        let unnamed = item(vec![variant(
            "Text",
            Shape::Tuple("TextAction".to_owned()),
            &[],
        )]);
        assert_eq!(
            refused(subcommand(&unnamed)),
            "the variant Text needs named fields or #[command(flatten)]"
        );
    }

    #[test]
    fn flattened_variants_join_the_commands_of_their_types() {
        let flat = item(vec![
            variant(
                "Text",
                Shape::Tuple("TextAction".to_owned()),
                &[("flatten", "")],
            ),
            variant(
                "Number",
                Shape::Tuple("NumberAction".to_owned()),
                &[("flatten", "")],
            ),
        ]);
        let code = written(subcommand(&flat));
        assert!(code.contains(
            "const PARTS: &[&[&::hc_args::Command]] = &[\
             <TextAction as ::hc_args::Subcommand>::COMMANDS,\
             <NumberAction as ::hc_args::Subcommand>::COMMANDS,];"
        ));
        assert!(code.contains("return ::core::result::Result::Ok(Self::Number(found)),"));
    }

    #[test]
    fn an_enum_that_flattens_only_some_variants_is_refused() {
        let mixed = item(vec![
            variant(
                "Text",
                Shape::Tuple("TextAction".to_owned()),
                &[("flatten", "")],
            ),
            variant("List", Shape::Unit, &[]),
        ]);
        assert_eq!(
            refused(subcommand(&mixed)),
            "the enum Action flattens every variant or none"
        );
    }

    #[test]
    fn a_flattened_variant_without_one_unnamed_field_is_refused() {
        let unit = item(vec![variant("List", Shape::Unit, &[("flatten", "")])]);
        assert_eq!(
            refused(subcommand(&unit)),
            "the flattened variant List holds one unnamed field"
        );
    }

    #[test]
    fn a_value_enum_lists_its_variants_in_kebab_case() {
        let choices = item(vec![
            variant("Ascii", Shape::Unit, &[]),
            variant("Utf16le", Shape::Unit, &[]),
        ]);
        let code = written(value_enum(&choices));
        assert!(code.contains(
            "::hc_args::Kind::Choice(&[::hc_args::choice(\"ascii\", &[]),\
             ::hc_args::choice(\"utf16le\", &[]),]);"
        ));
        assert!(code.contains("if text == \"utf16le\" { return Self::Utf16le; }"));
        assert!(code.contains("fn absent() -> Self { Self::Ascii }"));
    }

    #[test]
    fn a_value_enum_with_one_variant_ignores_what_it_is_given() {
        let code = written(value_enum(&item(vec![variant("One", Shape::Unit, &[])])));
        assert!(code.contains("fn found(_: ::std::vec::Vec<::hc_args::Value>) -> Self {"));
        assert!(code.contains("fn text(_: &str) -> Self {"));
    }

    #[test]
    fn a_value_enum_without_variants_is_refused() {
        assert_eq!(
            refused(value_enum(&item(Vec::new()))),
            "the enum Action has no variant"
        );
    }

    #[test]
    fn a_value_enum_variant_with_fields_is_refused() {
        let fielded = item(vec![variant("Ascii", Shape::Named(Vec::new()), &[])]);
        assert_eq!(
            refused(value_enum(&fielded)),
            "the variant Ascii cannot have fields"
        );
    }
}
