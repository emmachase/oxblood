use super::*;

/// A program with a header of 1024 bytes and one section of 512 at 0x1000, with 4 bytes of data.
fn small_program() -> Vec<u8> {
    let mut exe = vec![0; 1536];
    exe[..2].copy_from_slice(b"MZ");
    exe[60] = 64;
    exe[64..66].copy_from_slice(b"PE");
    exe[70] = 1;
    exe[84] = 240;
    exe[88] = 0x0b;
    exe[89] = 0x02;
    // Steps in memory and in the file, the size in memory and that of the header
    put_u32(&mut exe, 120, 0x1000);
    put_u32(&mut exe, 124, 512);
    put_u32(&mut exe, 144, 0x2000);
    put_u32(&mut exe, 148, 1024);
    exe[156] = 3;
    // The section
    let at = 64 + 24 + 240;
    put_u32(&mut exe, at + 8, 4);
    put_u32(&mut exe, at + 12, 0x1000);
    put_u32(&mut exe, at + 16, 512);
    put_u32(&mut exe, at + 20, 1024);
    exe[1024..1028].fill(7);
    exe
}

/// An icon with a picture of 16 and one of 256, which are only some bytes here.
fn small_icon(first: u8) -> Vec<u8> {
    let mut ico = vec![0, 0, 1, 0, 2, 0];
    ico.extend([16, 16, 0, 0, 1, 0, 32, 0, 3, 0, 0, 0, 38, 0, 0, 0]);
    ico.extend([0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 41, 0, 0, 0]);
    ico.extend([first, 2, 3, 4, 5]);
    ico
}

fn resource(kind: u32, name: u32, data: &[u8]) -> Resource {
    Resource {
        kind: ResourceName::number(kind),
        name: ResourceName::number(name),
        language: 1033,
        data: data.to_vec(),
        ..Resource::default()
    }
}

/// Kinds, names, languages and data
fn shown(exe: &[u8]) -> String {
    resources_of(exe)
        .unwrap()
        .iter()
        .map(|r| format!("{}{:?}/{}{:?}/{} {:?}\n", r.kind.id, r.kind.text, r.name.id, r.name.text, r.language, r.data))
        .collect()
}

#[test]
fn a_program_gets_a_section_for_its_resources_and_keeps_it() {
    let exe = small_program();
    assert!(resources_of(&exe).unwrap().is_empty());
    let text = |text: &[u8]| ResourceName { id: 0, text: text.to_vec() };
    let named = Resource { kind: ResourceName::number(10), name: text(b"b\0"), data: vec![9], ..Resource::default() };
    let other =
        Resource { kind: text(b"a\0x\0"), name: ResourceName::number(5), data: vec![8, 8], ..Resource::default() };
    let first = with_resources(&exe, &[resource(24, 1, &[1, 2, 3]), named, resource(16, 1, &[4]), other]).unwrap();
    // Names come before numbers
    assert_eq!(
        shown(&first),
        "0[97, 0, 120, 0]/5[]/0 [8, 8]\n10[]/0[98, 0]/0 [9]\n16[]/1[]/1033 [4]\n24[]/1[]/1033 [1, 2, 3]\n"
    );
    // Two sections now, 0x1000 further in memory, behind the old end of the file
    assert!(first.len() == 2048 && first[70] == 2);
    assert_eq!(u32_at(&first, 144).unwrap(), 0x3000);
    assert_eq!(u32_at(&first, 216).unwrap(), 0x2000);
    assert_eq!(first[1024..1536], exe[1024..1536]);

    // The same place again, also when it needs less or more
    let less = with_resources(&first, &[resource(24, 1, &[1])]).unwrap();
    assert!(less.len() == 2048 && less[70] == 2 && shown(&less) == "24[]/1[]/1033 [1]\n");
    let more = with_resources(&less, &[resource(24, 1, &[1; 5000])]).unwrap();
    assert!(more[70] == 2 && u32_at(&more, 144).unwrap() == 0x4000 && more.len() == 1536 + 5120);
    assert_eq!(resources_of(&more).unwrap()[0].data.len(), 5000);
    // All initialized data counts what was added
    assert_eq!(u32_at(&more, 96).unwrap(), 5120);
}

#[test]
fn an_icon_replaces_the_one_before_and_nothing_else() {
    let old = [resource(24, 1, &[1]), resource(3, 7, &[1]), resource(14, 2, &[1])];
    let exe = with_resources(&small_program(), &old).unwrap();
    let done = with_icon(&with_icon(&exe, &small_icon(9)).unwrap(), &small_icon(1)).unwrap();
    assert_eq!(
        shown(&done),
        "3[]/1[]/0 [1, 2, 3]\n3[]/2[]/0 [4, 5]\n14[]/1[]/0 [0, 0, 1, 0, 2, 0, 16, 16, 0, 0, 1, 0, 32, 0, 3, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 32, 0, 2, 0, 0, 0, 2, 0]\n24[]/1[]/1033 [1]\n"
    );
}

#[test]
fn what_cant_get_an_icon_says_why_and_isnt_touched() {
    let exe = small_program();
    let ico = small_icon(1);
    assert!(with_icon(&exe, b"not an icon at all, but text").is_err());
    assert!(with_icon(&exe, &ico[..42]).is_err());
    assert!(with_icon(&ico, &ico).is_err());
    let changed = |change: &dyn Fn(&mut [u8])| {
        let mut exe = exe.clone();
        change(&mut exe);
        with_icon(&exe, &ico)
    };
    assert!(changed(&|_| {}).is_ok());
    // Signed
    assert!(changed(&|exe| put_u32(exe, 232, 5000)).is_err());
    // The table of sections reaches the end of the header, or something else is behind it
    assert!(changed(&|exe| put_u32(exe, 148, 400)).is_err());
    assert!(changed(&|exe| exe[370] = 1).is_err());
    // Resources that point to nowhere
    assert!(changed(&|exe| put_u32(exe, 216, 0x9000)).is_err());
}
