#![deny(clippy::all)]

mod ffi;

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};
use std::ptr;
use std::sync::atomic::{AtomicU32, Ordering};

use napi::bindgen_prelude::*;
use napi::{JsUnknown, ValueType};
use napi_derive::napi;

use ffi::*;

static MAX_ERROR: AtomicU32 = AtomicU32::new(100);

#[napi]
pub enum XmlErrorLevel {
    XmlErrNone = 0,
    XmlErrWarning = 1,
    XmlErrError = 2,
    XmlErrFatal = 3,
}

#[napi(object)]
#[derive(Clone)]
pub struct XmlError {
    pub message: Option<String>,
    pub level: i32,
    pub column: i32,
    pub file: Option<String>,
    pub line: i32,
    pub int1: Option<i32>,
}

#[napi(object)]
pub struct XmlDtdResult {
    pub name: Option<String>,
    pub external_id: Option<String>,
    pub system_id: Option<String>,
}

enum ErrorItem {
    Structured(XmlError),
    Message(String),
}

struct ErrorCollector {
    items: Vec<ErrorItem>,
    max_errors: u32,
}

impl ErrorCollector {
    fn new() -> Self {
        Self {
            items: Vec::new(),
            max_errors: MAX_ERROR.load(Ordering::SeqCst),
        }
    }

    fn push_message(&mut self, msg: String) {
        if self.items.len() < self.max_errors as usize {
            self.items.push(ErrorItem::Message(msg));
        }
    }

    fn to_js_array(&self, env: &Env) -> Result<Array> {
        let mut arr = env.create_array(self.items.len() as u32)?;
        for (idx, item) in self.items.iter().enumerate() {
            match item {
                ErrorItem::Structured(err) => {
                    let mut obj = env.create_object()?;
                    if let Some(ref msg) = err.message {
                        obj.set_named_property("message", env.create_string(msg)?)?;
                    }
                    obj.set_named_property("level", env.create_int32(err.level)?)?;
                    obj.set_named_property("column", env.create_int32(err.column)?)?;
                    if let Some(ref file) = err.file {
                        obj.set_named_property("file", env.create_string(file)?)?;
                    }
                    obj.set_named_property("line", env.create_int32(err.line)?)?;
                    if let Some(int1) = err.int1 {
                        obj.set_named_property("int1", env.create_int32(int1)?)?;
                    }
                    arr.set(idx as u32, obj)?;
                }
                ErrorItem::Message(msg) => {
                    arr.set(idx as u32, env.create_string(msg)?)?;
                }
            }
        }
        Ok(arr)
    }
}

unsafe fn c_str_to_string(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        None
    } else {
        Some(CStr::from_ptr(ptr).to_string_lossy().into_owned())
    }
}

unsafe fn xml_char_to_string(ptr: *const xmlChar) -> Option<String> {
    c_str_to_string(ptr as *const c_char)
}

unsafe extern "C" fn structured_error_handler(user_data: *mut c_void, error: xmlErrorPtr) {
    if user_data.is_null() || error.is_null() {
        return;
    }
    let collector = &mut *(user_data as *mut ErrorCollector);
    if collector.items.len() >= collector.max_errors as usize {
        return;
    }
    let err = &*error;
    let item = XmlError {
        message: c_str_to_string(err.message),
        level: err.level,
        column: err.int2,
        file: c_str_to_string(err.file),
        line: err.line,
        int1: if err.int1 != 0 { Some(err.int1) } else { None },
    };
    collector.items.push(ErrorItem::Structured(item));
}

struct MaxErrorGuard {
    prev: u32,
}

impl MaxErrorGuard {
    fn new(override_val: Option<JsUnknown>) -> Result<Self> {
        let prev = MAX_ERROR.load(Ordering::SeqCst);
        if let Some(val) = override_val {
            if val.get_type()? == ValueType::Number {
                let num = val.coerce_to_number()?.get_int32()?;
                MAX_ERROR.store(num as u32, Ordering::SeqCst);
            }
        }
        Ok(Self { prev })
    }
}

impl Drop for MaxErrorGuard {
    fn drop(&mut self) {
        MAX_ERROR.store(self.prev, Ordering::SeqCst);
    }
}

#[napi]
pub struct Libxml {
    doc_ptr: xmlDocPtr,
    path: String,
    dtds_paths: Vec<xmlDtdPtr>,
    schemas_paths: Vec<xmlSchemaPtr>,
}

impl Drop for Libxml {
    fn drop(&mut self) {
        unsafe {
            if !self.doc_ptr.is_null() {
                xmlFreeDoc(self.doc_ptr);
                self.doc_ptr = ptr::null_mut();
            }
            for dtd in self.dtds_paths.drain(..) {
                if !dtd.is_null() {
                    xmlFreeDtd(dtd);
                }
            }
            for schema in self.schemas_paths.drain(..) {
                if !schema.is_null() {
                    xmlSchemaFree(schema);
                }
            }
        }
    }
}

#[napi]
impl Libxml {
    #[napi(constructor)]
    pub fn new() -> Self {
        unsafe {
            xmlInitParser();
        }
        Self {
            doc_ptr: ptr::null_mut(),
            path: String::new(),
            dtds_paths: Vec::new(),
            schemas_paths: Vec::new(),
        }
    }

    #[napi]
    pub fn load_xml(&mut self, env: Env, mut this: This, url: String) -> Result<bool> {
        let c_path = CString::new(url.as_str())
            .map_err(|_| Error::new(Status::InvalidArg, "Invalid null byte in url"))?;
        self.path = url;

        let mut collector = ErrorCollector::new();
        let options = XML_PARSE_NOERROR | XML_PARSE_NOWARNING | XML_PARSE_NONET;

        unsafe {
            xmlResetLastError();
            xmlSetStructuredErrorFunc(
                &mut collector as *mut ErrorCollector as *mut c_void,
                Some(structured_error_handler),
            );
            if !self.doc_ptr.is_null() {
                xmlFreeDoc(self.doc_ptr);
                self.doc_ptr = ptr::null_mut();
            }
            self.doc_ptr = xmlReadFile(c_path.as_ptr(), ptr::null(), options);
            xmlSetStructuredErrorFunc(ptr::null_mut(), None);
        }

        if self.doc_ptr.is_null() {
            this.set_named_property("wellformedErrors", collector.to_js_array(&env)?)?;
            Ok(false)
        } else {
            let _ = this.delete_named_property("wellformedErrors");
            Ok(true)
        }
    }

    #[napi]
    pub fn load_xml_from_string(&mut self, env: Env, mut this: This, content: String) -> Result<bool> {
        let c_content = CString::new(content.as_str())
            .map_err(|_| Error::new(Status::InvalidArg, "Invalid null byte in content"))?;
        let byte_len = c_content.as_bytes().len() as c_int;

        let mut collector = ErrorCollector::new();
        let options = XML_PARSE_NOERROR | XML_PARSE_NOWARNING | XML_PARSE_NONET;

        unsafe {
            xmlResetLastError();
            xmlSetStructuredErrorFunc(
                &mut collector as *mut ErrorCollector as *mut c_void,
                Some(structured_error_handler),
            );
            if !self.doc_ptr.is_null() {
                xmlFreeDoc(self.doc_ptr);
                self.doc_ptr = ptr::null_mut();
            }
            self.doc_ptr = xmlReadMemory(c_content.as_ptr(), byte_len, ptr::null(), ptr::null(), options);
            xmlSetStructuredErrorFunc(ptr::null_mut(), None);
        }

        if self.doc_ptr.is_null() {
            this.set_named_property("wellformedErrors", collector.to_js_array(&env)?)?;
            Ok(false)
        } else {
            let _ = this.delete_named_property("wellformedErrors");
            Ok(true)
        }
    }

    #[napi]
    pub fn load_dtds(&mut self, env: Env, mut this: This, dtds: Array) -> Result<()> {
        let mut collector = ErrorCollector::new();
        let len = dtds.len();

        unsafe {
            xmlResetLastError();
            xmlSetStructuredErrorFunc(
                &mut collector as *mut ErrorCollector as *mut c_void,
                Some(structured_error_handler),
            );

            for i in 0..len {
                let elem: JsUnknown = dtds.get(i)?.unwrap_or_else(|| env.get_undefined().unwrap().into_unknown());
                if elem.get_type()? == ValueType::String {
                    let dtd_path = elem.coerce_to_string()?.into_utf8()?.into_owned()?;
                    if let Ok(c_path) = CString::new(dtd_path.as_str()) {
                        let dtd = xmlParseDTD(ptr::null(), c_path.as_ptr() as *const xmlChar);
                        if dtd.is_null() {
                            collector.push_message(dtd_path);
                            continue;
                        }
                        self.dtds_paths.push(dtd);
                    }
                }
            }

            xmlSetStructuredErrorFunc(ptr::null_mut(), None);
        }

        if !collector.items.is_empty() {
            this.set_named_property("dtdsLoadedErrors", collector.to_js_array(&env)?)?;
        } else {
            let _ = this.delete_named_property("dtdsLoadedErrors");
        }
        Ok(())
    }

    #[napi]
    pub fn load_schemas(&mut self, env: Env, mut this: This, schemas: Array) -> Result<()> {
        let mut collector = ErrorCollector::new();
        let len = schemas.len();

        unsafe {
            xmlResetLastError();
            xmlSetStructuredErrorFunc(
                &mut collector as *mut ErrorCollector as *mut c_void,
                Some(structured_error_handler),
            );

            for i in 0..len {
                let elem: JsUnknown = schemas.get(i)?.unwrap_or_else(|| env.get_undefined().unwrap().into_unknown());
                if elem.get_type()? == ValueType::String {
                    let schema_path = elem.coerce_to_string()?.into_utf8()?.into_owned()?;
                    if let Ok(c_path) = CString::new(schema_path.as_str()) {
                        let pctxt = xmlSchemaNewParserCtxt(c_path.as_ptr());
                        if pctxt.is_null() {
                            collector.push_message(schema_path);
                            continue;
                        }
                        let schema = xmlSchemaParse(pctxt);
                        xmlSchemaFreeParserCtxt(pctxt);
                        if schema.is_null() {
                            collector.push_message(schema_path);
                            continue;
                        }
                        self.schemas_paths.push(schema);
                    }
                }
            }

            xmlSetStructuredErrorFunc(ptr::null_mut(), None);
        }

        if !collector.items.is_empty() {
            this.set_named_property("schemasLoadedErrors", collector.to_js_array(&env)?)?;
        } else {
            let _ = this.delete_named_property("schemasLoadedErrors");
        }
        Ok(())
    }

    #[napi]
    pub fn validate_against_dtds(
        &mut self,
        env: Env,
        mut this: This,
        max_error_number: Option<JsUnknown>,
    ) -> Result<Either3<Null, bool, String>> {
        if self.dtds_paths.is_empty() {
            return Ok(Either3::A(Null));
        }

        let _guard = MaxErrorGuard::new(max_error_number)?;
        let mut one_valid = false;
        let mut valid_name = String::new();
        let mut errors_validations = env.create_object()?;

        for &dtd in &self.dtds_paths {
            let dtd_name = unsafe {
                if !dtd.is_null() {
                    xml_char_to_string((*dtd).SystemID).unwrap_or_default()
                } else {
                    String::new()
                }
            };

            let mut collector = ErrorCollector::new();
            unsafe {
                xmlResetLastError();
                xmlSetStructuredErrorFunc(
                    &mut collector as *mut ErrorCollector as *mut c_void,
                    Some(structured_error_handler),
                );
                let vctxt = xmlNewValidCtxt();
                if vctxt.is_null() {
                    xmlSetStructuredErrorFunc(ptr::null_mut(), None);
                    continue;
                }
                (*vctxt).userData = ptr::null_mut();
                (*vctxt).error = ptr::null_mut();
                (*vctxt).warning = ptr::null_mut();

                let result = xmlValidateDtd(vctxt, self.doc_ptr, dtd);
                xmlSetStructuredErrorFunc(ptr::null_mut(), None);
                xmlFreeValidCtxt(vctxt);

                if result != 0 {
                    one_valid = true;
                    valid_name = dtd_name;
                    break;
                }
            }

            errors_validations.set_named_property(&dtd_name, collector.to_js_array(&env)?)?;
        }

        if one_valid {
            let _ = this.delete_named_property("validationDtdErrors");
            if !valid_name.is_empty() {
                Ok(Either3::C(valid_name))
            } else {
                Ok(Either3::B(true))
            }
        } else {
            this.set_named_property("validationDtdErrors", errors_validations)?;
            Ok(Either3::B(false))
        }
    }

    #[napi]
    pub fn validate_against_schemas(
        &mut self,
        env: Env,
        mut this: This,
        max_error_number: Option<JsUnknown>,
    ) -> Result<Either3<Null, bool, String>> {
        if self.schemas_paths.is_empty() {
            return Ok(Either3::A(Null));
        }

        let _guard = MaxErrorGuard::new(max_error_number)?;
        let mut one_valid = false;
        let mut valid_name = String::new();
        let mut errors_validations = env.create_object()?;

        for &xsd in &self.schemas_paths {
            let xsd_name = unsafe {
                if !xsd.is_null() && !(*xsd).doc.is_null() {
                    xml_char_to_string((*(*xsd).doc).URL).unwrap_or_default()
                } else {
                    String::new()
                }
            };

            let mut collector = ErrorCollector::new();
            unsafe {
                xmlResetLastError();
                xmlSetStructuredErrorFunc(
                    &mut collector as *mut ErrorCollector as *mut c_void,
                    Some(structured_error_handler),
                );
                let vctxt = xmlSchemaNewValidCtxt(xsd);
                if vctxt.is_null() {
                    xmlSetStructuredErrorFunc(ptr::null_mut(), None);
                    continue;
                }
                xmlSchemaSetValidErrors(vctxt, ptr::null_mut(), ptr::null_mut(), ptr::null_mut());
                let result = xmlSchemaValidateDoc(vctxt, self.doc_ptr);
                xmlSetStructuredErrorFunc(ptr::null_mut(), None);
                xmlSchemaFreeValidCtxt(vctxt);

                if result == 0 {
                    one_valid = true;
                    valid_name = xsd_name;
                    break;
                }
            }

            errors_validations.set_named_property(&xsd_name, collector.to_js_array(&env)?)?;
        }

        if one_valid {
            let _ = this.delete_named_property("validationSchemaErrors");
            if !valid_name.is_empty() {
                Ok(Either3::C(valid_name))
            } else {
                Ok(Either3::B(true))
            }
        } else {
            this.set_named_property("validationSchemaErrors", errors_validations)?;
            Ok(Either3::B(false))
        }
    }

    #[napi]
    pub fn xpath_select(&self, selector: String) -> Result<Either4<Null, bool, f64, String>> {
        let c_selector = CString::new(selector.as_str())
            .map_err(|_| Error::new(Status::InvalidArg, "Invalid null byte in selector"))?;

        unsafe {
            let xpath_ctx = xmlXPathNewContext(self.doc_ptr);
            if xpath_ctx.is_null() {
                return Err(Error::new(
                    Status::GenericFailure,
                    "Error: unable to create new XPath context",
                ));
            }
            let xpath_obj = xmlXPathEvalExpression(c_selector.as_ptr() as *const xmlChar, xpath_ctx);
            if xpath_obj.is_null() {
                xmlXPathFreeContext(xpath_ctx);
                return Ok(Either4::B(false));
            }

            let res = match (*xpath_obj)._type {
                XPATH_BOOLEAN => Either4::B((*xpath_obj).boolval != 0),
                XPATH_NUMBER => Either4::C((*xpath_obj).floatval),
                XPATH_STRING => {
                    let s = xml_char_to_string((*xpath_obj).stringval).unwrap_or_default();
                    Either4::D(s)
                }
                _ => Either4::A(Null),
            };

            xmlXPathFreeObject(xpath_obj);
            xmlXPathFreeContext(xpath_ctx);
            Ok(res)
        }
    }

    #[napi]
    pub fn get_dtd(&self) -> Option<XmlDtdResult> {
        unsafe {
            let dtd = xmlGetIntSubset(self.doc_ptr);
            if dtd.is_null() {
                return None;
            }
            Some(XmlDtdResult {
                name: xml_char_to_string((*dtd).name),
                external_id: xml_char_to_string((*dtd).ExternalID),
                system_id: xml_char_to_string((*dtd).SystemID),
            })
        }
    }

    #[napi]
    pub fn free_xml(&mut self, mut this: This) {
        let _ = this.delete_named_property("wellformedErrors");
        unsafe {
            if !self.doc_ptr.is_null() {
                xmlFreeDoc(self.doc_ptr);
                self.doc_ptr = ptr::null_mut();
            }
        }
    }

    #[napi]
    pub fn free_dtds(&mut self, mut this: This) {
        let _ = this.delete_named_property("dtdsLoadedErrors");
        let _ = this.delete_named_property("validationDtdErrors");
        unsafe {
            for dtd in self.dtds_paths.drain(..) {
                if !dtd.is_null() {
                    xmlFreeDtd(dtd);
                }
            }
        }
    }

    #[napi]
    pub fn free_schemas(&mut self, mut this: This) {
        let _ = this.delete_named_property("schemasLoadedErrors");
        let _ = this.delete_named_property("validationSchemasErrors");
        let _ = this.delete_named_property("validationSchemaErrors");
        unsafe {
            for schema in self.schemas_paths.drain(..) {
                if !schema.is_null() {
                    xmlSchemaFree(schema);
                }
            }
        }
    }

    #[napi]
    pub fn clear_all(&mut self, this: This) {
        // Note: This is Copy or we can delete properties directly
        let mut this_xml = this;
        let _ = this_xml.delete_named_property("wellformedErrors");
        let _ = this_xml.delete_named_property("dtdsLoadedErrors");
        let _ = this_xml.delete_named_property("validationDtdErrors");
        let _ = this_xml.delete_named_property("schemasLoadedErrors");
        let _ = this_xml.delete_named_property("validationSchemasErrors");
        let _ = this_xml.delete_named_property("validationSchemaErrors");
        unsafe {
            if !self.doc_ptr.is_null() {
                xmlFreeDoc(self.doc_ptr);
                self.doc_ptr = ptr::null_mut();
            }
            for dtd in self.dtds_paths.drain(..) {
                if !dtd.is_null() {
                    xmlFreeDtd(dtd);
                }
            }
            for schema in self.schemas_paths.drain(..) {
                if !schema.is_null() {
                    xmlSchemaFree(schema);
                }
            }
            xmlCleanupParser();
        }
    }

    #[napi]
    pub fn get_max_error_number(&self) -> u32 {
        MAX_ERROR.load(Ordering::SeqCst)
    }

    #[napi]
    pub fn set_max_error_number(&self, max: Option<JsUnknown>) -> Result<u32> {
        if let Some(val) = max {
            if val.get_type()? == ValueType::Number {
                let num = val.coerce_to_number()?.get_double()?;
                if num >= 0.0 {
                    MAX_ERROR.store(num as u32, Ordering::SeqCst);
                }
            }
        }
        Ok(MAX_ERROR.load(Ordering::SeqCst))
    }
}
