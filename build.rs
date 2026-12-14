fn main() {
    napi_build::setup();

    println!("cargo:rerun-if-changed=vendor/libxml");

    let sources = [
        "vendor/libxml/buf.c",
        "vendor/libxml/catalog.c",
        "vendor/libxml/chvalid.c",
        "vendor/libxml/dict.c",
        "vendor/libxml/encoding.c",
        "vendor/libxml/entities.c",
        "vendor/libxml/error.c",
        "vendor/libxml/globals.c",
        "vendor/libxml/hash.c",
        "vendor/libxml/HTMLparser.c",
        "vendor/libxml/HTMLtree.c",
        "vendor/libxml/legacy.c",
        "vendor/libxml/list.c",
        "vendor/libxml/parser.c",
        "vendor/libxml/parserInternals.c",
        "vendor/libxml/pattern.c",
        "vendor/libxml/relaxng.c",
        "vendor/libxml/SAX2.c",
        "vendor/libxml/SAX.c",
        "vendor/libxml/tree.c",
        "vendor/libxml/threads.c",
        "vendor/libxml/uri.c",
        "vendor/libxml/valid.c",
        "vendor/libxml/xinclude.c",
        "vendor/libxml/xlink.c",
        "vendor/libxml/xmlIO.c",
        "vendor/libxml/xmlmemory.c",
        "vendor/libxml/xmlmodule.c",
        "vendor/libxml/xmlreader.c",
        "vendor/libxml/xmlregexp.c",
        "vendor/libxml/xmlsave.c",
        "vendor/libxml/xmlschemas.c",
        "vendor/libxml/xmlschemastypes.c",
        "vendor/libxml/xmlstring.c",
        "vendor/libxml/xmlunicode.c",
        "vendor/libxml/xmlwriter.c",
        "vendor/libxml/xpath.c",
        "vendor/libxml/xpointer.c",
    ];

    cc::Build::new()
        .include("vendor/libxml/include")
        .include("vendor/libxml")
        .files(sources)
        .warnings(false)
        .compile("libxml2_vendored");
}
