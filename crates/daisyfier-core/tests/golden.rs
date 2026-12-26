//! Golden-tests voor de gegenereerde DAISY 2.02-bestanden met vaste fixturedata.

use daisyfier_core::daisy202::{ncc, smil};
use daisyfier_core::{BookMetadata, Section};

fn fixture() -> (BookMetadata, Vec<Section>) {
    let md = BookMetadata {
        title: "Café & Zo".to_string(),
        creator: Some("A. Auteur".to_string()),
        narrator: Some("V. Verteller".to_string()),
        language: "nl".to_string(),
        publisher: "Uitgeverij".to_string(),
        date: "2024-05-06".to_string(),
        identifier: "urn:uuid:1234".to_string(),
        description: Some("Een & ander".to_string()),
        subject: Some("Roman".to_string()),
        rights: Some("(c) 2024".to_string()),
        source: Some("ISBN 123".to_string()),
    };
    let mut s1 = Section::new("Eerste <deel> & zo", "/tmp/a.mp3", 0.0, 4.0);
    s1.output_file = Some("ch001.mp3".to_string());
    s1.output_duration = Some(4.0);
    let mut s2 = Section::new("Tweede", "/tmp/a.mp3", 4.0, 3.5);
    s2.output_file = Some("ch002.mp3".to_string());
    s2.output_duration = Some(3.5);
    (md, vec![s1, s2])
}

#[test]
fn golden_ncc_html() {
    let (md, sections) = fixture();
    let actual = ncc::render_ncc(&md, &sections, 7.5, 12);
    let expected = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.0 Transitional//EN" "http://www.w3.org/TR/xhtml1/DTD/xhtml1-transitional.dtd">
<html xmlns="http://www.w3.org/1999/xhtml" xml:lang="nl" lang="nl">
<head>
  <meta http-equiv="Content-Type" content="text/html; charset=utf-8" />
  <meta name="dc:title" content="Café &amp; Zo" />
  <meta name="dc:creator" content="A. Auteur" />
  <meta name="dc:date" content="2024-05-06" />
  <meta name="dc:format" content="Daisy 2.02" />
  <meta name="dc:identifier" content="urn:uuid:1234" />
  <meta name="dc:language" content="nl" />
  <meta name="dc:publisher" content="Uitgeverij" />
  <meta name="dc:description" content="Een &amp; ander" />
  <meta name="dc:subject" content="Roman" />
  <meta name="dc:rights" content="(c) 2024" />
  <meta name="dc:source" content="ISBN 123" />
  <meta name="ncc:narrator" content="V. Verteller" />
  <meta name="ncc:charset" content="utf-8" />
  <meta name="ncc:pageFront" content="0" />
  <meta name="ncc:pageNormal" content="0" />
  <meta name="ncc:pageSpecial" content="0" />
  <meta name="ncc:maxPageNormal" content="0" />
  <meta name="ncc:tocItems" content="3" />
  <meta name="ncc:depth" content="2" />
  <meta name="ncc:totalTime" content="00:00:08" />
  <meta name="ncc:multimediaType" content="audioNcc" />
  <meta name="ncc:files" content="7" />
  <meta name="ncc:kByteSize" content="12" />
  <meta name="ncc:generator" content="Daisyfier 0.1.0" />
  <meta name="ncc:prodNotes" content="0" />
  <meta name="ncc:footnotes" content="0" />
  <meta name="ncc:sidebars" content="0" />
  <title>Café &amp; Zo</title>
</head>
<body>
  <h1 class="title" id="titel"><a href="title.smil#titel-par">Café &amp; Zo</a></h1>
  <h2 id="sec-001"><a href="ch001.smil#par-001">Eerste &lt;deel&gt; &amp; zo</a></h2>
  <h2 id="sec-002"><a href="ch002.smil#par-002">Tweede</a></h2>
</body>
</html>
"#;
    assert_eq!(actual, expected);
}

#[test]
fn golden_title_smil() {
    let (md, _) = fixture();
    let actual = smil::render_title_smil(&md);
    let expected = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE smil PUBLIC "-//W3C//DTD SMIL 1.0//EN" "http://www.w3.org/TR/REC-smil/SMIL10.dtd">
<smil>
  <head>
    <meta name="dc:format" content="Daisy 2.02" />
    <meta name="dc:title" content="Café &amp; Zo" />
    <meta name="dc:identifier" content="urn:uuid:1234" />
    <meta name="ncc:generator" content="Daisyfier 0.1.0" />
    <title>Café &amp; Zo</title>
    <layout>
      <region id="txtView" />
    </layout>
  </head>
  <body>
    <seq dur="0.000s">
      <par endsync="last" id="titel-par">
        <text src="ncc.html#titel" id="titel-txt" />
      </par>
    </seq>
  </body>
</smil>
"#;
    assert_eq!(actual, expected);
}

#[test]
fn golden_chapter_smil() {
    let (md, sections) = fixture();
    let first = smil::render_chapter_smil(&md, 0, &sections[0], 0.0);
    let expected_first = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE smil PUBLIC "-//W3C//DTD SMIL 1.0//EN" "http://www.w3.org/TR/REC-smil/SMIL10.dtd">
<smil>
  <head>
    <meta name="dc:format" content="Daisy 2.02" />
    <meta name="dc:title" content="Café &amp; Zo" />
    <meta name="dc:identifier" content="urn:uuid:1234" />
    <meta name="ncc:totalElapsedTime" content="00:00:00" />
    <meta name="ncc:timeInThisSmil" content="00:00:04" />
    <meta name="ncc:generator" content="Daisyfier 0.1.0" />
    <title>Eerste &lt;deel&gt; &amp; zo</title>
    <layout>
      <region id="txtView" />
    </layout>
  </head>
  <body>
    <seq dur="4.000s">
      <par endsync="last" id="par-001">
        <text src="ncc.html#sec-001" id="txt-001" />
        <audio src="ch001.mp3" id="aud-001" clip-begin="npt=0.000s" clip-end="npt=4.000s" />
      </par>
    </seq>
  </body>
</smil>
"#;
    assert_eq!(first, expected_first);

    let second = smil::render_chapter_smil(&md, 1, &sections[1], 4.0);
    let expected_second = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE smil PUBLIC "-//W3C//DTD SMIL 1.0//EN" "http://www.w3.org/TR/REC-smil/SMIL10.dtd">
<smil>
  <head>
    <meta name="dc:format" content="Daisy 2.02" />
    <meta name="dc:title" content="Café &amp; Zo" />
    <meta name="dc:identifier" content="urn:uuid:1234" />
    <meta name="ncc:totalElapsedTime" content="00:00:04" />
    <meta name="ncc:timeInThisSmil" content="00:00:04" />
    <meta name="ncc:generator" content="Daisyfier 0.1.0" />
    <title>Tweede</title>
    <layout>
      <region id="txtView" />
    </layout>
  </head>
  <body>
    <seq dur="3.500s">
      <par endsync="last" id="par-002">
        <text src="ncc.html#sec-002" id="txt-002" />
        <audio src="ch002.mp3" id="aud-002" clip-begin="npt=0.000s" clip-end="npt=3.500s" />
      </par>
    </seq>
  </body>
</smil>
"#;
    assert_eq!(second, expected_second);
}

#[test]
fn golden_master_smil() {
    let (md, _) = fixture();
    let actual = smil::render_master_smil(&md, 2, 7.5);
    let expected = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE smil PUBLIC "-//W3C//DTD SMIL 1.0//EN" "http://www.w3.org/TR/REC-smil/SMIL10.dtd">
<smil>
  <head>
    <meta name="dc:title" content="Café &amp; Zo" />
    <meta name="dc:identifier" content="urn:uuid:1234" />
    <meta name="dc:format" content="Daisy 2.02" />
    <meta name="ncc:timeInThisSmil" content="00:00:08" />
    <meta name="ncc:generator" content="Daisyfier 0.1.0" />
    <title>Café &amp; Zo</title>
  </head>
  <body>
    <seq>
      <ref src="title.smil" />
      <ref src="ch001.smil" />
      <ref src="ch002.smil" />
    </seq>
  </body>
</smil>
"#;
    assert_eq!(actual, expected);
}
