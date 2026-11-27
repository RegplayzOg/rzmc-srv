use crate::component;
use std::collections::HashMap;
use std::sync::OnceLock;
use washi_nbt::{Compound, List, Tag};

pub type TyId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldMode {
    Required,
    Optional,
    Default,
    Always,
}

#[derive(Debug, Clone)]
pub struct Field {
    pub name: String,
    pub ty: TyId,
    pub mode: FieldMode,
    pub default: Option<Tag>,
    pub mirror: Option<usize>,
    pub lenient: bool,
    pub drop_eq: Option<usize>,
    pub net_only: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Custom {
    Text,
    Patch,
    TypedEntity,
    TypedBlockEntity,
    GlobalPos,
    Container,
    Adventure,
    DebugStick,
    Bounds,
    CustomData,
    Profile,
    Snbt,
    ComponentMap,
    PredicateMap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ByteNet {
    Raw,
    Var,
    Unsigned,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Lower {
    Wrap(String),
    Rgb,
    List,
    MinMax,
}

#[derive(Debug, Clone)]
pub enum Ty {
    Bool,
    Byte { net: ByteNet },
    Short,
    Int { min: i32, max: i32, fixed: bool, check: bool, net_min: i32, net_max: i32 },
    Long { var: bool },
    Float { min: f32, max: f32 },
    Double,
    Str { max: u32 },
    Ident,
    Compound,
    AnyTag,
    Unit,
    List { elem: TyId, min: u32, max: u32, uniq: bool, fixed: bool },
    Map { key: TyId, val: TyId },
    Rec { fields: Vec<Field>, net_order: Option<Vec<usize>> },
    Enum { names: Vec<String>, ids: Vec<i32>, clamp: u8 },
    Holder { reg: String, nz: bool, plus: bool },
    HolderSet { reg: String },
    HolderInl { reg: String, inline: TyId },
    Either { a: TyId, b: TyId },
    Alt { a: TyId, b: TyId, lower: Lower },
    Dispatch { key: String, reg: String, variants: Vec<(String, TyId)> },
    IntList,
    Custom(Custom),
    Forward(String),
}

#[derive(Debug, Clone)]
pub struct CompDef {
    pub ty: TyId,
    pub net_nbt: bool,
}

pub struct Schemas {
    pub tys: Vec<Ty>,
    pub names: HashMap<String, TyId>,
    pub comps: Vec<Option<CompDef>>,
}

pub const DEFS: &str = include_str!("schemas.def");

pub fn schemas() -> &'static Schemas {
    static S: OnceLock<Schemas> = OnceLock::new();
    S.get_or_init(|| Parser::parse(DEFS).unwrap_or_else(|e| panic!("schema definition error: {e}")))
}

impl Schemas {
    pub fn ty(&self, id: TyId) -> &Ty {
        &self.tys[id as usize]
    }

    pub fn comp(&self, id: u16) -> Option<&CompDef> {
        self.comps.get(id as usize).and_then(|c| c.as_ref())
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Id(String),
    Num(String),
    Str(String),
    P(char),
    DotDot,
}

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
    tys: Vec<Ty>,
    names: HashMap<String, TyId>,
    comps: Vec<Option<CompDef>>,
}

fn is_id_char(b: &[char], i: usize) -> bool {
    let c = b[i];
    if c == '.' && b.get(i + 1) == Some(&'.') {
        return false;
    }
    if c == ':' {
        return b.get(i + 1).is_some_and(|n| n.is_alphanumeric() || *n == '_');
    }
    c.is_alphanumeric() || matches!(c, '_' | '/' | '@' | '#' | '.' | '-' | '!' | '+')
}

fn lex(src: &str) -> Result<Vec<Tok>, String> {
    let b: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < b.len() {
        let c = b[i];
        if c.is_whitespace() {
            i += 1;
        } else if c == '"' {
            let mut s = String::new();
            i += 1;
            while i < b.len() && b[i] != '"' {
                s.push(b[i]);
                i += 1;
            }
            i += 1;
            out.push(Tok::Str(s));
        } else if c == '.' && b.get(i + 1) == Some(&'.') {
            out.push(Tok::DotDot);
            i += 2;
        } else if c.is_ascii_digit() || (c == '-' && b.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            let mut s = String::new();
            s.push(c);
            i += 1;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || (b[i] == '.' && b.get(i + 1) != Some(&'.')) || (b[i] == '-' && matches!(b[i - 1], 'e' | 'E'))) {
                s.push(b[i]);
                i += 1;
            }
            out.push(Tok::Num(s));
        } else if c.is_alphabetic() || matches!(c, '_' | '@' | '#') {
            let mut s = String::new();
            while i < b.len() && is_id_char(&b, i) {
                s.push(b[i]);
                i += 1;
            }
            out.push(Tok::Id(s));
        } else {
            out.push(Tok::P(c));
            i += 1;
        }
    }
    Ok(out)
}

impl Parser {
    fn parse(src: &str) -> Result<Schemas, String> {
        let mut p = Parser {
            toks: lex(src)?,
            pos: 0,
            tys: Vec::new(),
            names: HashMap::new(),
            comps: vec![None; component::COUNT],
        };
        while p.pos < p.toks.len() {
            p.item()?;
        }
        Ok(Schemas { tys: p.tys, names: p.names, comps: p.comps })
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn next(&mut self) -> Result<Tok, String> {
        let t = self.toks.get(self.pos).cloned().ok_or("unexpected end")?;
        self.pos += 1;
        Ok(t)
    }

    fn expect(&mut self, c: char) -> Result<(), String> {
        match self.next()? {
            Tok::P(x) if x == c => Ok(()),
            t => Err(format!("expected {c} got {t:?} at {}", self.pos)),
        }
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(&Tok::P(c)) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn ident(&mut self) -> Result<String, String> {
        match self.next()? {
            Tok::Id(s) => Ok(s),
            t => Err(format!("expected identifier got {t:?} at {}", self.pos)),
        }
    }

    fn alloc(&mut self, t: Ty) -> TyId {
        self.tys.push(t);
        (self.tys.len() - 1) as TyId
    }

    fn item(&mut self) -> Result<(), String> {
        let kw = self.ident()?;
        let name = self.ident()?;
        let mut net_nbt = false;
        if self.eat('[') {
            let flag = self.ident()?;
            if flag == "nbtnet" {
                net_nbt = true;
            }
            self.expect(']')?;
        }
        self.expect('=')?;
        if kw == "def" {
            let slot = self.alloc(Ty::Forward(name.clone()));
            self.names.insert(name.clone(), slot);
            let t = self.ty()?;
            let body = self.tys[t as usize].clone();
            self.tys[slot as usize] = body;
            Ok(())
        } else if kw == "comp" {
            let id = component::id_of(&name).ok_or_else(|| format!("unknown component {name}"))?;
            let t = self.ty()?;
            self.comps[id as usize] = Some(CompDef { ty: t, net_nbt });
            Ok(())
        } else {
            Err(format!("unknown item keyword {kw}"))
        }
    }

    fn bound(&mut self) -> Result<Option<String>, String> {
        if let Some(Tok::Num(n)) = self.peek().cloned() {
            self.pos += 1;
            Ok(Some(n))
        } else {
            Ok(None)
        }
    }

    fn range_i(&mut self) -> Result<(i64, i64), String> {
        let lo = match self.bound()? {
            Some(n) => n.parse().map_err(|_| format!("bad int {n}"))?,
            None => i64::MIN,
        };
        match self.next()? {
            Tok::DotDot => {}
            t => return Err(format!("expected .. got {t:?}")),
        }
        let hi = match self.bound()? {
            Some(n) => n.parse().map_err(|_| format!("bad int {n}"))?,
            None => i64::MAX,
        };
        Ok((lo, hi))
    }

    fn range_f(&mut self) -> Result<(f64, f64), String> {
        let lo = match self.bound()? {
            Some(n) => n.parse().map_err(|_| format!("bad float {n}"))?,
            None => f64::NEG_INFINITY,
        };
        match self.next()? {
            Tok::DotDot => {}
            t => return Err(format!("expected .. got {t:?}")),
        }
        let hi = match self.bound()? {
            Some(n) => n.parse().map_err(|_| format!("bad float {n}"))?,
            None => f64::INFINITY,
        };
        Ok((lo, hi))
    }

    fn ty(&mut self) -> Result<TyId, String> {
        if self.eat('{') {
            let mut fields: Vec<Field> = Vec::new();
            let mut net_order = None;
            while !self.eat('}') {
                if matches!(self.peek(), Some(Tok::Id(x)) if x == "@") {
                    self.pos += 1;
                    self.expect('(')?;
                    let mut order = Vec::new();
                    while !self.eat(')') {
                        let n = self.ident()?;
                        let idx = fields
                            .iter()
                            .position(|f| f.name == n)
                            .ok_or_else(|| format!("net order names unknown field {n}"))?;
                        order.push(idx);
                        self.eat(',');
                    }
                    net_order = Some(order);
                    continue;
                }
                let fname = self.ident()?;
                let optional = self.eat('?');
                let lenient = optional && self.eat('~');
                let net_only = optional && !lenient && self.eat('^');
                self.expect(':')?;
                let t = self.ty()?;
                let mut drop_eq = None;
                if matches!(self.peek(), Some(Tok::Id(x)) if x == "dropeq") {
                    self.pos += 1;
                    let target = self.ident()?;
                    drop_eq = Some(
                        fields
                            .iter()
                            .position(|f| f.name == target)
                            .ok_or_else(|| format!("dropeq names unknown field {target}"))?,
                    );
                }
                let mut mode = if optional { FieldMode::Optional } else { FieldMode::Required };
                let mut default = None;
                let mut mirror = None;
                if self.eat('=') {
                    mode = FieldMode::Default;
                    if self.eat('!') {
                        mode = FieldMode::Always;
                    }
                    let at = match self.peek() {
                        Some(Tok::Id(x)) if x.starts_with('@') => Some(x[1..].to_owned()),
                        _ => None,
                    };
                    if let Some(target) = at {
                        self.pos += 1;
                        mirror = Some(
                            fields
                                .iter()
                                .position(|f| f.name == target)
                                .ok_or_else(|| format!("mirror names unknown field {target}"))?,
                        );
                    } else {
                        default = Some(self.literal(t)?);
                    }
                }
                fields.push(Field { name: fname, ty: t, mode, default, mirror, lenient, drop_eq, net_only });
                self.eat(',');
            }
            return Ok(self.alloc(Ty::Rec { fields, net_order }));
        }
        let head = self.ident()?;
        let t = match head.as_str() {
            "bool" => Ty::Bool,
            "byte" => Ty::Byte { net: ByteNet::Raw },
            "vbyte" => Ty::Byte { net: ByteNet::Var },
            "ubyte" => Ty::Byte { net: ByteNet::Unsigned },
            "short" => Ty::Short,
            "int" | "i32" | "cint" | "cint0" | "cmin" => {
                let fixed = head == "i32";
                let check = head == "cint" || head == "cint0" || head == "cmin";
                let net_open = head == "cmin";
                let net_zero = head == "cint0";
                let (lo, hi) = if self.eat('(') {
                    let r = self.range_i()?;
                    self.expect(')')?;
                    r
                } else {
                    (i64::MIN, i64::MAX)
                };
                Ty::Int { min: lo.max(i32::MIN as i64) as i32, max: hi.min(i32::MAX as i64) as i32, fixed, check, net_max: if net_open { i32::MAX } else { hi.min(i32::MAX as i64) as i32 }, net_min: if net_zero { 0 } else { lo.max(i32::MIN as i64) as i32 } }
            }
            "long" => Ty::Long { var: false },
            "vlong" => Ty::Long { var: true },
            "float" => {
                let mut lo_override = None;
                let (lo, hi) = if self.eat('(') {
                    let r = if self.eat('>') {
                        let b = match self.next()? {
                            Tok::Num(n) => n.parse::<f64>().map_err(|_| "bad float")?,
                            t => return Err(format!("bad bound {t:?}")),
                        };
                        if b == 0.0 {
                            lo_override = Some(f32::from_bits(1));
                        }
                        (b, f64::INFINITY)
                    } else {
                        self.range_f()?
                    };
                    self.expect(')')?;
                    r
                } else {
                    (f64::NEG_INFINITY, f64::INFINITY)
                };
                Ty::Float { min: lo_override.unwrap_or(lo as f32), max: hi as f32 }
            }
            "double" => Ty::Double,
            "str" => {
                let mut max = 32767;
                if self.eat('(') {
                    if let Tok::Num(n) = self.next()? {
                        max = n.parse().map_err(|_| "bad str max")?;
                    }
                    self.expect(')')?;
                }
                Ty::Str { max }
            }
            "id" => Ty::Ident,
            "compound" => Ty::Compound,
            "tag" => Ty::AnyTag,
            "unit" => Ty::Unit,
            "intlist" => Ty::IntList,
            "list" => {
                self.expect('(')?;
                let elem = self.ty()?;
                let mut min = 0u32;
                let mut max = u32::MAX;
                let mut fixed = false;
                if self.eat(',') {
                    let (lo, hi) = self.range_i()?;
                    min = lo.max(0) as u32;
                    max = hi.min(u32::MAX as i64) as u32;
                    if self.eat(',') {
                        let f = self.ident()?;
                        fixed = f == "fixed";
                    }
                }
                self.expect(')')?;
                Ty::List { elem, min, max, uniq: false, fixed }
            }
            "uniq" => {
                self.expect('(')?;
                let elem = self.ty()?;
                self.expect(')')?;
                Ty::List { elem, min: 0, max: u32::MAX, uniq: true, fixed: false }
            }
            "map" => {
                self.expect('(')?;
                let key = self.ty()?;
                self.expect(',')?;
                let val = self.ty()?;
                self.expect(')')?;
                Ty::Map { key, val }
            }
            "enum" => {
                self.expect('(')?;
                let mut names = Vec::new();
                let mut ids = Vec::new();
                while !self.eat(')') {
                    names.push(self.ident()?);
                    if self.eat('=') {
                        match self.next()? {
                            Tok::Num(n) => ids.push(n.parse::<i32>().map_err(|_| "bad enum id")?),
                            t => return Err(format!("bad enum id {t:?}")),
                        }
                    } else {
                        ids.push(ids.len() as i32);
                    }
                    self.eat(',');
                }
                let mut clamp = 0u8;
                if matches!(self.peek(), Some(Tok::Id(x)) if x == "clamp") {
                    clamp = 1;
                    self.pos += 1;
                } else if matches!(self.peek(), Some(Tok::Id(x)) if x == "wrap") {
                    clamp = 2;
                    self.pos += 1;
                }
                Ty::Enum { names, ids, clamp }
            }
            "holder" => {
                self.expect('(')?;
                let mut reg = self.ident()?;
                let nz = reg.ends_with('!');
                if nz {
                    reg.pop();
                }
                let plus = reg.ends_with('+');
                if plus {
                    reg.pop();
                }
                self.expect(')')?;
                Ty::Holder { reg, nz, plus }
            }
            "alt" => {
                self.expect('(')?;
                let a = self.ty()?;
                self.expect(',')?;
                let b = self.ty()?;
                self.expect(',')?;
                let kind = self.ident()?;
                let lower = if kind == "rgb" {
                    Lower::Rgb
                } else if kind == "list" {
                    Lower::List
                } else if kind == "minmax" {
                    Lower::MinMax
                } else if kind == "wrap" {
                    self.expect('(')?;
                    let f = self.ident()?;
                    self.expect(')')?;
                    Lower::Wrap(f)
                } else {
                    return Err(format!("unknown alt lowering {kind}"));
                };
                self.expect(')')?;
                Ty::Alt { a, b, lower }
            }
            "holderset" => {
                self.expect('(')?;
                let reg = self.ident()?;
                self.expect(')')?;
                Ty::HolderSet { reg }
            }
            "holderinl" => {
                self.expect('(')?;
                let reg = self.ident()?;
                self.expect(',')?;
                let inline = self.ty()?;
                self.expect(')')?;
                Ty::HolderInl { reg, inline }
            }
            "either" => {
                self.expect('(')?;
                let a = self.ty()?;
                self.expect(',')?;
                let b = self.ty()?;
                self.expect(')')?;
                Ty::Either { a, b }
            }
            "dispatch" => {
                self.expect('(')?;
                let key = self.ident()?;
                self.expect(',')?;
                let mut reg = self.ident()?;
                if reg == "enum" {
                    self.expect('(')?;
                    let mut names = Vec::new();
                    while !self.eat(')') {
                        names.push(self.ident()?);
                        self.eat(',');
                    }
                    reg = format!("enum:{}", names.join(","));
                }
                self.expect(')')?;
                self.expect('{')?;
                let mut variants = Vec::new();
                while !self.eat('}') {
                    let vn = self.ident()?;
                    self.expect('=')?;
                    let t = self.ty()?;
                    variants.push((vn, t));
                    self.eat(',');
                }
                Ty::Dispatch { key, reg, variants }
            }
            "@text" => Ty::Custom(Custom::Text),
            "@patch" => Ty::Custom(Custom::Patch),
            "@custom_data" => Ty::Custom(Custom::CustomData),
            "@typed_entity" => Ty::Custom(Custom::TypedEntity),
            "@typed_block_entity" => Ty::Custom(Custom::TypedBlockEntity),
            "@global_pos" => Ty::Custom(Custom::GlobalPos),
            "@container" => Ty::Custom(Custom::Container),
            "@adventure" => Ty::Custom(Custom::Adventure),
            "@debug_stick" => Ty::Custom(Custom::DebugStick),
            "@bounds" => Ty::Custom(Custom::Bounds),
            "@profile" => Ty::Custom(Custom::Profile),
            "@snbt" => Ty::Custom(Custom::Snbt),
            "@component_map" => Ty::Custom(Custom::ComponentMap),
            "@predicates" => Ty::Custom(Custom::PredicateMap),
            other => {
                if let Some(&id) = self.names.get(other) {
                    return Ok(id);
                }
                return Err(format!("unknown type {other} at token {}", self.pos));
            }
        };
        Ok(self.alloc(t))
    }

    fn literal(&mut self, t: TyId) -> Result<Tag, String> {
        let ty = self.tys[t as usize].clone();
        match self.next()? {
            Tok::Num(n) => Ok(match ty {
                Ty::Forward(_) => Tag::Int(n.parse::<i64>().map_err(|e| e.to_string())? as i32),
                Ty::Byte { .. } | Ty::Bool => Tag::Byte(n.parse::<i64>().map_err(|e| e.to_string())? as i8),
                Ty::Short => Tag::Short(n.parse::<i64>().map_err(|e| e.to_string())? as i16),
                Ty::Int { .. } => Tag::Int(n.parse::<i64>().map_err(|e| e.to_string())? as i32),
                Ty::Long { .. } => Tag::Long(n.parse::<i64>().map_err(|e| e.to_string())?),
                Ty::Float { .. } => Tag::Float(n.parse().map_err(|_| format!("bad float {n}"))?),
                Ty::Double => Tag::Double(n.parse().map_err(|_| format!("bad float {n}"))?),
                _ => return Err(format!("numeric default for non-numeric type: {n}")),
            }),
            Tok::Str(s) => Ok(Tag::String(s)),
            Tok::Id(s) => match s.as_str() {
                "true" => Ok(Tag::Byte(1)),
                "false" => Ok(Tag::Byte(0)),
                _ => Ok(Tag::String(s)),
            },
            Tok::P('[') => {
                let elem = match &ty {
                    Ty::List { elem, .. } => *elem,
                    _ => return Err("list default for non-list".into()),
                };
                let mut items = Vec::new();
                while !self.eat(']') {
                    items.push(self.literal(elem)?);
                    self.eat(',');
                }
                List::from_vec(items).map(Tag::List).map_err(|e| e.to_string())
            }
            Tok::P('{') => {
                let mut c = Compound::new();
                while !self.eat('}') {
                    let name = self.ident()?;
                    self.expect(':')?;
                    let ft = match &ty {
                        Ty::Rec { fields, .. } => fields
                            .iter()
                            .find(|f| f.name == name)
                            .map(|f| f.ty)
                            .ok_or("default names unknown field")?,
                        _ => self.alloc(Ty::Forward(String::new())),
                    };
                    let v = self.literal(ft)?;
                    c.insert(name, v);
                    self.eat(',');
                }
                Ok(Tag::Compound(c))
            }
            t => Err(format!("bad default literal {t:?}")),
        }
    }
}
