#![allow(non_camel_case_types, non_snake_case, dead_code)]

use std::os::raw::{c_char, c_double, c_int, c_void};

pub type xmlChar = u8;

pub const XML_PARSE_NOERROR: c_int = 1 << 5;
pub const XML_PARSE_NOWARNING: c_int = 1 << 6;
pub const XML_PARSE_NONET: c_int = 1 << 11;

pub const XPATH_BOOLEAN: c_int = 2;
pub const XPATH_NUMBER: c_int = 3;
pub const XPATH_STRING: c_int = 4;

#[repr(C)]
pub struct xmlError {
    pub domain: c_int,
    pub code: c_int,
    pub message: *mut c_char,
    pub level: c_int,
    pub file: *mut c_char,
    pub line: c_int,
    pub str1: *mut c_char,
    pub str2: *mut c_char,
    pub str3: *mut c_char,
    pub int1: c_int,
    pub int2: c_int,
    pub ctxt: *mut c_void,
    pub node: *mut c_void,
}

pub type xmlErrorPtr = *mut xmlError;
pub type xmlStructuredErrorFunc = Option<unsafe extern "C" fn(user_data: *mut c_void, error: xmlErrorPtr)>;

#[repr(C)]
pub struct xmlDtd {
    pub _private: *mut c_void,
    pub _type: c_int,
    pub name: *const xmlChar,
    pub children: *mut c_void,
    pub last: *mut c_void,
    pub parent: *mut xmlDoc,
    pub next: *mut c_void,
    pub prev: *mut c_void,
    pub doc: *mut xmlDoc,
    pub notations: *mut c_void,
    pub elements: *mut c_void,
    pub attributes: *mut c_void,
    pub entities: *mut c_void,
    pub ExternalID: *const xmlChar,
    pub SystemID: *const xmlChar,
    pub pentities: *mut c_void,
}

pub type xmlDtdPtr = *mut xmlDtd;

#[repr(C)]
pub struct xmlDoc {
    pub _private: *mut c_void,
    pub _type: c_int,
    pub name: *mut c_char,
    pub children: *mut c_void,
    pub last: *mut c_void,
    pub parent: *mut c_void,
    pub next: *mut c_void,
    pub prev: *mut c_void,
    pub doc: *mut xmlDoc,
    pub compression: c_int,
    pub standalone: c_int,
    pub intSubset: *mut xmlDtd,
    pub extSubset: *mut xmlDtd,
    pub oldNs: *mut c_void,
    pub version: *const xmlChar,
    pub encoding: *const xmlChar,
    pub ids: *mut c_void,
    pub refs: *mut c_void,
    pub URL: *const xmlChar,
}

pub type xmlDocPtr = *mut xmlDoc;

#[repr(C)]
pub struct xmlSchema {
    pub name: *const xmlChar,
    pub targetNamespace: *const xmlChar,
    pub version: *const xmlChar,
    pub id: *const xmlChar,
    pub doc: xmlDocPtr,
}

pub type xmlSchemaPtr = *mut xmlSchema;
pub type xmlSchemaParserCtxtPtr = *mut c_void;
pub type xmlSchemaValidCtxtPtr = *mut c_void;

#[repr(C)]
pub struct xmlValidCtxt {
    pub userData: *mut c_void,
    pub error: *mut c_void,
    pub warning: *mut c_void,
}

pub type xmlValidCtxtPtr = *mut xmlValidCtxt;

pub type xmlXPathContextPtr = *mut c_void;

#[repr(C)]
pub struct xmlXPathObject {
    pub _type: c_int,
    pub nodesetval: *mut c_void,
    pub boolval: c_int,
    pub floatval: c_double,
    pub stringval: *mut xmlChar,
}

pub type xmlXPathObjectPtr = *mut xmlXPathObject;

extern "C" {
    pub fn xmlInitParser();
    pub fn xmlCleanupParser();
    pub fn xmlResetLastError();
    pub fn xmlSetStructuredErrorFunc(ctx: *mut c_void, handler: xmlStructuredErrorFunc);

    pub fn xmlReadFile(URL: *const c_char, encoding: *const c_char, options: c_int) -> xmlDocPtr;
    pub fn xmlReadMemory(
        buffer: *const c_char,
        size: c_int,
        URL: *const c_char,
        encoding: *const c_char,
        options: c_int,
    ) -> xmlDocPtr;
    pub fn xmlFreeDoc(cur: xmlDocPtr);

    pub fn xmlParseDTD(ExternalID: *const xmlChar, SystemID: *const xmlChar) -> xmlDtdPtr;
    pub fn xmlFreeDtd(cur: xmlDtdPtr);
    pub fn xmlGetIntSubset(doc: *const xmlDoc) -> xmlDtdPtr;

    pub fn xmlNewValidCtxt() -> xmlValidCtxtPtr;
    pub fn xmlFreeValidCtxt(cur: xmlValidCtxtPtr);
    pub fn xmlValidateDtd(ctxt: xmlValidCtxtPtr, doc: xmlDocPtr, dtd: xmlDtdPtr) -> c_int;

    pub fn xmlSchemaNewParserCtxt(URL: *const c_char) -> xmlSchemaParserCtxtPtr;
    pub fn xmlSchemaParse(ctxt: xmlSchemaParserCtxtPtr) -> xmlSchemaPtr;
    pub fn xmlSchemaFreeParserCtxt(ctxt: xmlSchemaParserCtxtPtr);
    pub fn xmlSchemaFree(schema: xmlSchemaPtr);
    pub fn xmlSchemaNewValidCtxt(schema: xmlSchemaPtr) -> xmlSchemaValidCtxtPtr;
    pub fn xmlSchemaFreeValidCtxt(ctxt: xmlSchemaValidCtxtPtr);
    pub fn xmlSchemaSetValidErrors(
        ctxt: xmlSchemaValidCtxtPtr,
        err: *mut c_void,
        warn: *mut c_void,
        ctx: *mut c_void,
    );
    pub fn xmlSchemaValidateDoc(ctxt: xmlSchemaValidCtxtPtr, doc: xmlDocPtr) -> c_int;

    pub fn xmlXPathNewContext(doc: xmlDocPtr) -> xmlXPathContextPtr;
    pub fn xmlXPathFreeContext(ctxt: xmlXPathContextPtr);
    pub fn xmlXPathEvalExpression(str: *const xmlChar, ctxt: xmlXPathContextPtr) -> xmlXPathObjectPtr;
    pub fn xmlXPathFreeObject(obj: xmlXPathObjectPtr);
}
