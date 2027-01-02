//! Data of other programs that a DXF save keeps (#4059). The files are our own synthetic ones,
//! written from the DXF Reference's group codes.
use cadcraft_doc::EntityKind;
use cadcraft_io::{read_dxf, write_dxf};
use craft_dxf::Tag;

type Record = (String, Vec<Tag>);

/// A DXF of the given CLASSES, TABLES, ENTITIES and OBJECTS records (the last after the root
/// dictionary).
fn file(classes: &str, tables: &str, entities: &str, objects: &str) -> String {
    format!(
        "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1032\n0\nENDSEC\n\
         0\nSECTION\n2\nCLASSES\n{classes}0\nENDSEC\n\
         0\nSECTION\n2\nTABLES\n{tables}0\nENDSEC\n\
         0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n\
         0\nSECTION\n2\nOBJECTS\n0\nDICTIONARY\n5\nC\n330\n0\n100\nAcDbDictionary\n{objects}0\nENDSEC\n0\nEOF\n"
    )
}

/// The records of one section of a DXF.
fn section(text: &str, name: &str) -> Vec<Record> {
    let tags = craft_dxf::parse(text.as_bytes()).unwrap();
    let sections = craft_dxf::sections(&tags);
    let found = sections.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("no {name}"));
    craft_dxf::records(&found.tags).iter().map(|(k, t)| (k.to_string(), t.to_vec())).collect()
}

fn value(r: &Record, code: i32) -> Option<String> {
    r.1.iter().find(|t| t.code == code).map(Tag::str)
}

/// The record of type `kind` whose group `code` is `is`.
fn find<'a>(records: &'a [Record], kind: &str, code: i32, is: &str) -> &'a Record {
    records.iter().find(|r| r.0 == kind && value(r, code).as_deref() == Some(is)).unwrap_or_else(|| panic!("no {kind} {code}={is}"))
}

/// Read and save `source` twice over, checking each written file.
fn resave(source: &str, check: impl Fn(&str)) {
    let mut text = source.to_string();
    for _ in 0..2 {
        let d = read_dxf(text.as_bytes()).expect("read");
        text = write_dxf(&d);
        check(&text);
    }
}

#[test]
fn a_viewports_sun_is_kept_with_its_pointer() {
    let viewport = "0\nVIEWPORT\n5\nA1\n100\nAcDbEntity\n67\n1\n8\n0\n100\nAcDbViewport\n10\n5\n20\n5\n30\n0\n40\n8\n41\n6\n\
                    68\n2\n69\n2\n12\n0\n22\n0\n45\n10\n361\nB1\n";
    let sun = "0\nSUN\n5\nB1\n330\nA1\n100\nAcDbSun\n90\n1\n290\n1\n63\n7\n40\n0.75\n291\n1\n91\n2461000\n92\n43200\n";
    resave(&file("", "", viewport, sun), |text| {
        let viewports = section(text, "ENTITIES");
        let viewport = viewports.iter().find(|r| r.0 == "VIEWPORT" && value(r, 361).is_some()).expect("the viewport keeps its sun");
        let objects = section(text, "OBJECTS");
        let sun = find(&objects, "SUN", 40, "0.75");
        assert_eq!(value(viewport, 361), value(sun, 5), "the pointer names the sun");
        assert_eq!(value(sun, 330), value(viewport, 5), "the sun is the viewport's");
    });
}

#[test]
fn empty_extension_dictionaries_of_views_and_block_records_are_kept() {
    let xdict = |h: &str| format!("102\n{{ACAD_XDICTIONARY\n360\n{h}\n102\n}}\n");
    let tables = format!(
        "0\nTABLE\n2\nVIEW\n5\n6\n70\n1\n0\nVIEW\n5\nA1\n{}100\nAcDbSymbolTableRecord\n100\nAcDbViewTableRecord\n2\nFRONT\n70\n0\n\
         40\n10\n10\n0\n20\n0\n41\n10\n11\n0\n21\n0\n31\n1\n12\n0\n22\n0\n32\n0\n42\n50\n0\nENDTAB\n\
         0\nTABLE\n2\nBLOCK_RECORD\n5\n1\n70\n1\n0\nBLOCK_RECORD\n5\nA2\n{}100\nAcDbSymbolTableRecord\n100\nAcDbBlockTableRecord\n2\nPART\n0\nENDTAB\n",
        xdict("B1"),
        xdict("B2"),
    );
    let blocks = "0\nENDSEC\n0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n5\n20\n8\n0\n2\nPART\n70\n0\n10\n0\n20\n0\n30\n0\n0\nENDBLK\n5\n21\n";
    let dictionary = |h: &str, owner: &str| format!("0\nDICTIONARY\n5\n{h}\n330\n{owner}\n100\nAcDbDictionary\n280\n1\n281\n1\n");
    let objects = dictionary("B1", "A1") + &dictionary("B2", "A2");
    resave(&file("", &format!("{tables}{blocks}"), "", &objects), |text| {
        let tables = section(text, "TABLES");
        let objects = section(text, "OBJECTS");
        for (kind, name) in [("VIEW", "FRONT"), ("BLOCK_RECORD", "PART")] {
            let record = find(&tables, kind, 2, name);
            let h = value(record, 360).unwrap_or_else(|| panic!("{kind} keeps its dictionary"));
            let dictionary = find(&objects, "DICTIONARY", 5, &h);
            assert_eq!(value(dictionary, 330), value(record, 5), "{kind}");
            assert_eq!(value(dictionary, 3), None, "{kind}: still empty");
        }
    });
}

#[test]
fn xdata_of_registered_application_records_is_kept() {
    let app = |h: &str, name: &str, xdata: &str| {
        format!("0\nAPPID\n5\n{h}\n100\nAcDbSymbolTableRecord\n100\nAcDbRegAppTableRecord\n2\n{name}\n70\n0\n{xdata}")
    };
    let tables = format!(
        "0\nTABLE\n2\nAPPID\n5\n9\n70\n2\n{}{}0\nENDTAB\n",
        app("A1", "ACME_TOOL", "1001\nACME_TOOL\n1000\nsettings\n"),
        // One of the records the writer makes itself keeps the file's xdata too.
        app("A2", "ACAD", "1001\nACME_TOOL\n1000\nhost\n"),
    );
    resave(&file("", &tables, "", ""), |text| {
        let tables = section(text, "TABLES");
        for (name, note) in [("ACME_TOOL", "settings"), ("ACAD", "host")] {
            let record = find(&tables, "APPID", 2, name);
            assert_eq!(value(record, 1001).as_deref(), Some("ACME_TOOL"), "{name}");
            assert_eq!(value(record, 1000).as_deref(), Some(note), "{name}");
            assert_eq!(tables.iter().filter(|r| r.0 == "APPID" && value(r, 2).as_deref() == Some(name)).count(), 1, "{name}");
        }
    });
}

#[test]
fn registered_classes_without_instances_or_proxies_are_kept() {
    let class = "0\nCLASS\n1\nACMEWIDGET\n2\nAcmeDbWidget\n3\nAcmeEnabler\n90\n1025\n91\n0\n280\n0\n281\n1\n";
    let tables = "0\nTABLE\n2\nAPPID\n5\n9\n70\n1\n0\nAPPID\n5\nA1\n2\nACME\n70\n0\n1001\nACME\n1000\nx\n0\nENDTAB\n";
    // With other kept data, and as the only thing the file has that CADCraft doesn't model.
    for tables in [tables, ""] {
        resave(&file(class, tables, "", ""), |text| {
            let classes = section(text, "CLASSES");
            let widget = find(&classes, "CLASS", 1, "ACMEWIDGET");
            for (code, is) in [(2, "AcmeDbWidget"), (3, "AcmeEnabler"), (90, "1025"), (281, "1")] {
                assert_eq!(value(widget, code).as_deref(), Some(is), "group {code}");
            }
            assert_eq!(classes.iter().filter(|r| value(r, 1).as_deref() == Some("TABLESTYLE")).count(), 1, "the writer's own classes once");
        });
    }
}

#[test]
fn a_viewports_sun_is_written_once_under_its_handle() {
    // A damaged file: two SUN records of one handle. The viewport spells it with leading zeros or not.
    let sun = |intensity: &str| format!("0\nSUN\n5\nB1\n330\nA1\n100\nAcDbSun\n90\n1\n290\n1\n40\n{intensity}\n");
    for pointer in ["B1", "00B1"] {
        let viewport = format!(
            "0\nVIEWPORT\n5\nA1\n100\nAcDbEntity\n67\n1\n8\n0\n100\nAcDbViewport\n10\n5\n20\n5\n30\n0\n40\n8\n41\n6\n\
             68\n2\n69\n2\n12\n0\n22\n0\n45\n10\n361\n{pointer}\n"
        );
        resave(&file("", "", &viewport, &(sun("0.75") + &sun("0.5"))), |text| {
            let entities = section(text, "ENTITIES");
            let viewport = entities.iter().find(|r| r.0 == "VIEWPORT" && value(r, 361).is_some()).expect("viewport");
            let objects = section(text, "OBJECTS");
            let suns: Vec<&Record> = objects.iter().filter(|r| r.0 == "SUN").collect();
            assert_eq!(suns.len(), 1, "{pointer}");
            assert_eq!(value(viewport, 361), value(suns[0], 5), "{pointer}");
            let handles: Vec<String> = entities.iter().chain(&objects).filter_map(|r| value(r, 5)).collect();
            let unique: std::collections::HashSet<&String> = handles.iter().collect();
            assert_eq!(unique.len(), handles.len(), "{pointer}: {handles:?}");
        });
    }
}

#[test]
fn a_proxy_from_another_drawing_takes_no_class_of_this_one() {
    let class = |name: &str| format!("0\nCLASS\n1\n{name}\n2\nAcmeDb{name}\n3\nAcmeEnabler\n90\n1025\n91\n1\n280\n0\n281\n1\n");
    let proxy =
        "0\nACAD_PROXY_ENTITY\n5\nA1\n100\nAcDbEntity\n8\n0\n100\nAcDbProxyEntity\n90\n498\n91\n500\n93\n9\n310\nA580\n94\n0\n95\n33\n70\n0\n";
    let source = read_dxf(file(&class("THEIRS"), "", proxy, "").as_bytes()).expect("source");
    let mut d = read_dxf(file(&class("OURS"), "", "", "").as_bytes()).expect("destination");
    let mut copy = source.model.iter().next().map(|e| (**e).clone()).expect("the proxy");
    copy.handle = d.new_handle();
    let tags = match &copy.kind {
        EntityKind::Unknown(u) => u.tags.clone(),
        other => panic!("not kept as read: {other:?}"),
    };
    d.model.push(copy);
    // What a DWG save counts as not saved: a proxy whose class the drawing can't name.
    assert_eq!(d.foreign.proxy_class(&tags), None);
    assert!(section(&write_dxf(&d), "ENTITIES").iter().all(|r| r.0 != "ACAD_PROXY_ENTITY"));
}

#[test]
fn a_copied_viewport_does_not_name_the_originals_sun() {
    let viewport = "0\nVIEWPORT\n5\nA1\n100\nAcDbEntity\n67\n1\n8\n0\n100\nAcDbViewport\n10\n5\n20\n5\n30\n0\n40\n8\n41\n6\n\
                    68\n2\n69\n2\n12\n0\n22\n0\n45\n10\n361\nB1\n";
    let sun = "0\nSUN\n5\nB1\n330\nA1\n100\nAcDbSun\n90\n1\n290\n1\n40\n0.75\n";
    let mut d = read_dxf(file("", "", viewport, sun).as_bytes()).expect("read");
    // As COPY does: the same viewport, its extra groups included, under a new handle.
    let handle = d.new_handle();
    let layout = d.layouts.iter_mut().find(|l| l.entities.iter().any(|e| e.handle.hex() == "A1")).expect("the viewport's layout");
    let mut copy = layout.entities.iter().find(|e| e.handle.hex() == "A1").map(|e| (**e).clone()).expect("the viewport");
    copy.handle = handle;
    layout.entities.push(copy);
    let text = write_dxf(&d);
    let entities = section(&text, "ENTITIES");
    let named = |h: &str| value(find(&entities, "VIEWPORT", 5, h), 361);
    let objects = section(&text, "OBJECTS");
    assert_eq!(named("A1"), value(find(&objects, "SUN", 40, "0.75"), 5), "the original keeps its sun");
    assert_eq!(named(&handle.hex()).as_deref(), Some("0"), "the copy names none");
}
