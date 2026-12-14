#![deny(clippy::all)]

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

use napi::bindgen_prelude::*;
use napi::{JsUnknown, ValueType};
use napi_derive::napi;

use xmloxide::encoding::decode_to_utf8;
use xmloxide::error::{ErrorSeverity, ParseError};
use xmloxide::tree::NodeKind;
use xmloxide::validation::dtd::{parse_dtd, validate as validate_dtd, Dtd};
use xmloxide::validation::ValidationError;
use xmloxide::xpath::{evaluate, XPathValue};
use xmloxide::Document;
use uppsala::{parse as uppsala_parse, XsdValidator};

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

fn severity_to_level(severity: ErrorSeverity) -> i32 {
    match severity {
        ErrorSeverity::Warning => 1,
        ErrorSeverity::Error => 2,
        ErrorSeverity::Fatal => 3,
    }
}

fn build_xml_error_obj(env: &Env, err: &XmlError) -> Result<Object> {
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
    Ok(obj)
}

fn parse_error_to_js_array(env: &Env, err: &ParseError, file: Option<&str>) -> Result<Array> {
    let max = MAX_ERROR.load(Ordering::SeqCst) as usize;
    let items: Vec<XmlError> = if err.diagnostics.is_empty() {
        vec![XmlError {
            message: Some(err.message.clone()),
            level: 3,
            column: err.location.column as i32,
            file: file.map(ToString::to_string),
            line: err.location.line as i32,
            int1: None,
        }]
    } else {
        err.diagnostics
            .iter()
            .take(max)
            .map(|d| XmlError {
                message: Some(d.message.clone()),
                level: severity_to_level(d.severity),
                column: d.location.column as i32,
                file: file.map(ToString::to_string),
                line: d.location.line as i32,
                int1: None,
            })
            .collect()
    };

    let mut arr = env.create_array(items.len() as u32)?;
    for (idx, item) in items.iter().enumerate() {
        arr.set(idx as u32, build_xml_error_obj(env, item)?)?;
    }
    Ok(arr)
}

fn validation_errors_to_js_array(
    env: &Env,
    errors: &[ValidationError],
    file: Option<&str>,
) -> Result<Array> {
    let max = MAX_ERROR.load(Ordering::SeqCst) as usize;
    let count = errors.len().min(max);
    let mut arr = env.create_array(count as u32)?;
    for (idx, e) in errors.iter().take(count).enumerate() {
        let item = XmlError {
            message: Some(e.message.clone()),
            level: 2,
            column: e.column.unwrap_or(0) as i32,
            file: file.map(ToString::to_string),
            line: e.line.unwrap_or(0) as i32,
            int1: None,
        };
        arr.set(idx as u32, build_xml_error_obj(env, &item)?)?;
    }
    Ok(arr)
}

fn uppsala_errors_to_js_array(
    env: &Env,
    errors: &[uppsala::ValidationError],
    file: Option<&str>,
) -> Result<Array> {
    let max = MAX_ERROR.load(Ordering::SeqCst) as usize;
    let count = errors.len().min(max);
    let mut arr = env.create_array(count as u32)?;
    for (idx, e) in errors.iter().take(count).enumerate() {
        let item = XmlError {
            message: Some(e.message.clone()),
            level: 2,
            column: e.column.unwrap_or(0) as i32,
            file: file.map(ToString::to_string),
            line: e.line.unwrap_or(0) as i32,
            int1: None,
        };
        arr.set(idx as u32, build_xml_error_obj(env, &item)?)?;
    }
    Ok(arr)
}

fn read_and_decode_file(path: &str) -> std::result::Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("failed to read file {path}: {e}"))?;
    let utf8 = decode_to_utf8(&bytes).map_err(|e| e.message)?;
    Ok(utf8.strip_prefix('\u{FEFF}').unwrap_or(&utf8).to_string())
}

#[napi]
pub struct Libxml {
    doc: Option<Document>,
    xml_text: Option<String>,
    path: String,
    dtds: Vec<(String, Dtd)>,
    schemas: Vec<(String, XsdValidator)>,
}

#[napi]
impl Libxml {
    #[napi(constructor)]
    pub fn new() -> Self {
        Self {
            doc: None,
            xml_text: None,
            path: String::new(),
            dtds: Vec::new(),
            schemas: Vec::new(),
        }
    }

    #[napi]
    pub fn load_xml(&mut self, env: Env, mut this: This, url: String) -> Result<bool> {
        self.path = url.clone();
        self.doc = None;
        self.xml_text = None;

        match read_and_decode_file(&url) {
            Ok(text) => match Document::parse_str(&text) {
                Ok(doc) => {
                    self.doc = Some(doc);
                    self.xml_text = Some(text);
                    let _ = this.delete_named_property("wellformedErrors");
                    Ok(true)
                }
                Err(err) => {
                    this.set_named_property(
                        "wellformedErrors",
                        parse_error_to_js_array(&env, &err, Some(&url))?,
                    )?;
                    Ok(false)
                }
            },
            Err(msg) => {
                let mut arr = env.create_array(1)?;
                let item = XmlError {
                    message: Some(msg),
                    level: 3,
                    column: 0,
                    file: Some(url),
                    line: 0,
                    int1: None,
                };
                arr.set(0, build_xml_error_obj(&env, &item)?)?;
                this.set_named_property("wellformedErrors", arr)?;
                Ok(false)
            }
        }
    }

    #[napi]
    pub fn load_xml_from_string(&mut self, env: Env, mut this: This, content: String) -> Result<bool> {
        self.doc = None;
        self.xml_text = None;
        let text = content.strip_prefix('\u{FEFF}').unwrap_or(&content);

        match Document::parse_str(text) {
            Ok(doc) => {
                self.doc = Some(doc);
                self.xml_text = Some(text.to_string());
                let _ = this.delete_named_property("wellformedErrors");
                Ok(true)
            }
            Err(err) => {
                this.set_named_property(
                    "wellformedErrors",
                    parse_error_to_js_array(&env, &err, None)?,
                )?;
                Ok(false)
            }
        }
    }

    #[napi]
    pub fn load_dtds(&mut self, env: Env, mut this: This, dtds: Array) -> Result<()> {
        let max = MAX_ERROR.load(Ordering::SeqCst) as usize;
        let mut errors: Vec<String> = Vec::new();

        for i in 0..dtds.len() {
            let elem: JsUnknown = dtds
                .get(i)?
                .unwrap_or_else(|| env.get_undefined().unwrap().into_unknown());
            if elem.get_type()? == ValueType::String {
                let dtd_path = elem.coerce_to_string()?.into_utf8()?.into_owned()?;
                match read_and_decode_file(&dtd_path).and_then(|s| parse_dtd(&s).map_err(|e| e.message)) {
                    Ok(dtd) => self.dtds.push((dtd_path, dtd)),
                    Err(_) => {
                        if errors.len() < max {
                            errors.push(dtd_path);
                        }
                    }
                }
            }
        }

        if !errors.is_empty() {
            let mut arr = env.create_array(errors.len() as u32)?;
            for (idx, msg) in errors.iter().enumerate() {
                arr.set(idx as u32, env.create_string(msg)?)?;
            }
            this.set_named_property("dtdsLoadedErrors", arr)?;
        } else {
            let _ = this.delete_named_property("dtdsLoadedErrors");
        }
        Ok(())
    }

    #[napi]
    pub fn load_schemas(&mut self, env: Env, mut this: This, schemas: Array) -> Result<()> {
        let max = MAX_ERROR.load(Ordering::SeqCst) as usize;
        let mut errors: Vec<String> = Vec::new();

        for i in 0..schemas.len() {
            let elem: JsUnknown = schemas
                .get(i)?
                .unwrap_or_else(|| env.get_undefined().unwrap().into_unknown());
            if elem.get_type()? == ValueType::String {
                let schema_path = elem.coerce_to_string()?.into_utf8()?.into_owned()?;
                let base_dir = Path::new(&schema_path).parent();
                match read_and_decode_file(&schema_path).and_then(|s| {
                    let schema_doc = uppsala_parse(&s).map_err(|e| e.to_string())?;
                    XsdValidator::from_schema_with_base_path(&schema_doc, base_dir)
                        .map_err(|e| e.to_string())
                }) {
                    Ok(validator) => self.schemas.push((schema_path, validator)),
                    Err(_) => {
                        if errors.len() < max {
                            errors.push(schema_path);
                        }
                    }
                }
            }
        }

        if !errors.is_empty() {
            let mut arr = env.create_array(errors.len() as u32)?;
            for (idx, msg) in errors.iter().enumerate() {
                arr.set(idx as u32, env.create_string(msg)?)?;
            }
            this.set_named_property("schemasLoadedErrors", arr)?;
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
        if self.dtds.is_empty() {
            return Ok(Either3::A(Null));
        }

        let _guard = MaxErrorGuard::new(max_error_number)?;
        let mut one_valid = false;
        let mut valid_name = String::new();
        let mut errors_validations = env.create_object()?;

        match self.doc.as_mut() {
            None => {
                let no_doc_err = [ValidationError {
                    message: "No XML document loaded".to_string(),
                    line: None,
                    column: None,
                }];
                for (dtd_path, _) in &self.dtds {
                    errors_validations.set_named_property(
                        dtd_path,
                        validation_errors_to_js_array(&env, &no_doc_err, Some(dtd_path))?,
                    )?;
                }
            }
            Some(doc) => {
                for (dtd_path, dtd) in &self.dtds {
                    let result = validate_dtd(doc, dtd);
                    let filtered: Vec<ValidationError> = result
                        .errors
                        .into_iter()
                        .filter(|e| !e.message.contains("does not match DOCTYPE name"))
                        .collect();
                    if filtered.is_empty() {
                        one_valid = true;
                        valid_name = dtd_path.clone();
                        break;
                    }
                    errors_validations.set_named_property(
                        dtd_path,
                        validation_errors_to_js_array(&env, &filtered, Some(dtd_path))?,
                    )?;
                }
            }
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
        if self.schemas.is_empty() {
            return Ok(Either3::A(Null));
        }

        let _guard = MaxErrorGuard::new(max_error_number)?;
        let mut one_valid = false;
        let mut valid_name = String::new();
        let mut errors_validations = env.create_object()?;

        match self.xml_text.as_deref().and_then(|t| uppsala_parse(t).ok()) {
            None => {
                let no_doc_err = [uppsala::ValidationError {
                    message: "No XML document loaded".to_string(),
                    line: None,
                    column: None,
                }];
                for (schema_path, _) in &self.schemas {
                    errors_validations.set_named_property(
                        schema_path,
                        uppsala_errors_to_js_array(&env, &no_doc_err, Some(schema_path))?,
                    )?;
                }
            }
            Some(uppsala_doc) => {
                for (schema_path, validator) in &self.schemas {
                    let errors = validator.validate(&uppsala_doc);
                    if errors.is_empty() {
                        one_valid = true;
                        valid_name = schema_path.clone();
                        break;
                    }
                    errors_validations.set_named_property(
                        schema_path,
                        uppsala_errors_to_js_array(&env, &errors, Some(schema_path))?,
                    )?;
                }
            }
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
        let doc = self.doc.as_ref().ok_or_else(|| {
            Error::new(
                Status::GenericFailure,
                "Error: unable to create new XPath context",
            )
        })?;

        match evaluate(doc, doc.root(), &selector) {
            Ok(XPathValue::Boolean(b)) => Ok(Either4::B(b)),
            Ok(XPathValue::Number(n)) => Ok(Either4::C(n)),
            Ok(XPathValue::String(s)) => Ok(Either4::D(s)),
            Ok(XPathValue::NodeSet(_)) => Ok(Either4::A(Null)),
            Err(_) => Ok(Either4::B(false)),
        }
    }

    #[napi]
    pub fn get_dtd(&self) -> Option<XmlDtdResult> {
        let doc = self.doc.as_ref()?;
        for child in doc.children(doc.root()) {
            if let NodeKind::DocumentType {
                name,
                system_id,
                public_id,
                ..
            } = &doc.node(child).kind
            {
                return Some(XmlDtdResult {
                    name: Some(name.clone()),
                    external_id: public_id.clone(),
                    system_id: system_id.clone(),
                });
            }
        }
        None
    }

    #[napi]
    pub fn free_xml(&mut self, mut this: This) {
        let _ = this.delete_named_property("wellformedErrors");
        self.doc = None;
        self.xml_text = None;
    }

    #[napi]
    pub fn free_dtds(&mut self, mut this: This) {
        let _ = this.delete_named_property("dtdsLoadedErrors");
        let _ = this.delete_named_property("validationDtdErrors");
        self.dtds.clear();
    }

    #[napi]
    pub fn free_schemas(&mut self, mut this: This) {
        let _ = this.delete_named_property("schemasLoadedErrors");
        let _ = this.delete_named_property("validationSchemasErrors");
        let _ = this.delete_named_property("validationSchemaErrors");
        self.schemas.clear();
    }

    #[napi]
    pub fn clear_all(&mut self, this: This) {
        let mut this_xml = this;
        let _ = this_xml.delete_named_property("wellformedErrors");
        let _ = this_xml.delete_named_property("dtdsLoadedErrors");
        let _ = this_xml.delete_named_property("validationDtdErrors");
        let _ = this_xml.delete_named_property("schemasLoadedErrors");
        let _ = this_xml.delete_named_property("validationSchemasErrors");
        let _ = this_xml.delete_named_property("validationSchemaErrors");
        self.doc = None;
        self.xml_text = None;
        self.dtds.clear();
        self.schemas.clear();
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
