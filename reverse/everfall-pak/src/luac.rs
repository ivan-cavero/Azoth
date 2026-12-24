//! Read and disassemble New World LyShine UI .luac scripts.
//!
//! Measured on client 1.460.6033.6024067: all 1,100 payloads are the 2-byte
//! prefix 04 00 followed by a standard little-endian Lua 5.1 dump. Header:
//! \x1bLua, version 0x51, format 0, endianness 1, sizes (int=4, size_t=8,
//! Instruction=4, lua_Number=8), integral=0. LoadFunction(5.1) stores source,
//! line range, nups/numparams/is_vararg/maxstacksize, code, constants (nil,
//! boolean, number f64, string), nested protos, debug lineinfo/locvars/upvalue
//! names. A string is a u64 length: 0 is NULL; otherwise the length includes
//! the trailing NUL, which is stripped. Opcodes are the public Lua 5.1
//! lopcodes.h encoding (op 6 bits, A 8, C 9, B 9; Bx/sBx 18 bits).

#![expect(
    clippy::cast_possible_wrap,
    clippy::doc_markdown,
    reason = "Lua 5.1 signed fields in the ported disassembler"
)]

use std::collections::BTreeSet;

use crate::error::{Error, Result};
use crate::pakread;
use crate::pyjson::{self, Json, repr_float};

const PREFIX: [u8; 2] = [0x04, 0x00];
const SIGNATURE: &[u8; 4] = b"\x1bLua";
const VERSION: u8 = 0x51;
const FORMAT: u8 = 0x00;
const ENDIANNESS: u8 = 0x01;
const SIZES: [u8; 4] = [4, 8, 4, 8];
const INTEGRAL: u8 = 0;
const HEADER_BYTES: usize = 12;
const MAX_DEPTH: usize = 512;

const OPCODES: [(&str, &str); 38] = [
    ("MOVE", "iABC"),
    ("LOADK", "iABx"),
    ("LOADBOOL", "iABC"),
    ("LOADNIL", "iABC"),
    ("GETUPVAL", "iABC"),
    ("GETGLOBAL", "iABx"),
    ("GETTABLE", "iABC"),
    ("SETGLOBAL", "iABx"),
    ("SETUPVAL", "iABC"),
    ("SETTABLE", "iABC"),
    ("NEWTABLE", "iABC"),
    ("SELF", "iABC"),
    ("ADD", "iABC"),
    ("SUB", "iABC"),
    ("MUL", "iABC"),
    ("DIV", "iABC"),
    ("MOD", "iABC"),
    ("POW", "iABC"),
    ("UNM", "iABC"),
    ("NOT", "iABC"),
    ("LEN", "iABC"),
    ("CONCAT", "iABC"),
    ("JMP", "iAsBx"),
    ("EQ", "iABC"),
    ("LT", "iABC"),
    ("LE", "iABC"),
    ("TEST", "iABC"),
    ("TESTSET", "iABC"),
    ("CALL", "iABC"),
    ("TAILCALL", "iABC"),
    ("RETURN", "iABC"),
    ("FORLOOP", "iAsBx"),
    ("FORPREP", "iAsBx"),
    ("TFORLOOP", "iABC"),
    ("SETLIST", "iABC"),
    ("CLOSE", "iABC"),
    ("CLOSURE", "iABx"),
    ("VARARG", "iABC"),
];

const BITRK: u32 = 1 << 8;
const MAXARG_SBX: i32 = 131_071;
const LFIELDS_PER_FLUSH: i32 = 50;

fn is_k(x: u32) -> bool {
    x & BITRK != 0
}

fn index_k(x: u32) -> u32 {
    x & !BITRK
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn read(&mut self, count: usize) -> Result<&'a [u8]> {
        let end = self
            .pos
            .checked_add(count)
            .ok_or_else(|| Error::invalid("truncated dump"))?;
        if end > self.data.len() {
            return Err(Error::invalid(format!(
                "truncated dump at {}: need {count} bytes, {} left",
                self.pos,
                self.data.len().saturating_sub(self.pos)
            )));
        }
        let chunk = &self.data[self.pos..end];
        self.pos = end;
        Ok(chunk)
    }

    fn u8(&mut self) -> Result<u8> {
        Ok(self.read(1)?[0])
    }

    fn u32(&mut self) -> Result<u32> {
        let bytes = self.read(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn i32(&mut self) -> Result<i32> {
        Ok(self.u32()? as i32)
    }

    fn u64(&mut self) -> Result<u64> {
        let bytes = self.read(8)?;
        Ok(u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]))
    }
}

fn read_string(reader: &mut Reader<'_>) -> Result<Option<String>> {
    let length = reader.u64()?;
    if length == 0 {
        return Ok(None);
    }
    let length = usize::try_from(length).map_err(|_| Error::invalid("string too long"))?;
    let mut raw = reader.read(length)?;
    if raw.ends_with(&[0]) {
        raw = &raw[..raw.len() - 1];
    }
    Ok(Some(String::from_utf8_lossy(raw).into_owned()))
}

/// A Lua constant value.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ConstantValue {
    /// nil.
    Nil,
    /// boolean.
    Bool(bool),
    /// lua_Number.
    Number(f64),
    /// string (NULL length becomes None).
    String(Option<String>),
}

/// One constant in a prototype.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Constant {
    /// Kind name: nil, boolean, number or string.
    pub(crate) kind: &'static str,
    /// Value.
    pub(crate) value: ConstantValue,
}

#[derive(Debug, Clone, PartialEq)]
struct LocalVar {
    name: Option<String>,
    startpc: i32,
    endpc: i32,
}

/// One Lua function prototype.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Function {
    /// Source name.
    pub(crate) source: Option<String>,
    /// First line.
    pub(crate) linedefined: i32,
    /// Last line.
    pub(crate) lastlinedefined: i32,
    /// Upvalue count.
    pub(crate) nups: u8,
    /// Parameter count.
    pub(crate) numparams: u8,
    /// Vararg flag.
    pub(crate) is_vararg: u8,
    /// Max stack size.
    pub(crate) maxstacksize: u8,
    /// Instructions.
    pub(crate) code: Vec<u32>,
    /// Constants.
    pub(crate) constants: Vec<Constant>,
    /// Nested prototypes.
    pub(crate) protos: Vec<Function>,
    /// Debug line info.
    pub(crate) lineinfo: Vec<i32>,
    /// Debug local names.
    locvars: Vec<LocalVar>,
    /// Debug upvalue names.
    pub(crate) upvalues: Vec<Option<String>>,
}

/// Dump header fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Header {
    /// Signature text.
    pub(crate) signature: String,
    /// Lua version.
    pub(crate) version: u8,
    /// Dump format.
    pub(crate) format: u8,
    /// Endianness.
    pub(crate) endianness: u8,
    /// sizeof(int).
    pub(crate) sizeof_int: u8,
    /// sizeof(size_t).
    pub(crate) sizeof_size_t: u8,
    /// sizeof(Instruction).
    pub(crate) sizeof_instruction: u8,
    /// sizeof(lua_Number).
    pub(crate) sizeof_lua_number: u8,
    /// Integral flag.
    pub(crate) integral: u8,
}

/// A parsed .luac payload.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Luac {
    /// Prefix hex string (always "0400").
    pub(crate) prefix: String,
    /// Dump header.
    pub(crate) header: Header,
    /// Root prototype.
    pub(crate) root: Function,
}

fn read_constant(reader: &mut Reader<'_>) -> Result<Constant> {
    let tag = reader.u8()?;
    match tag {
        0 => Ok(Constant {
            kind: "nil",
            value: ConstantValue::Nil,
        }),
        1 => Ok(Constant {
            kind: "boolean",
            value: ConstantValue::Bool(reader.u8()? != 0),
        }),
        3 => {
            let bytes = reader.read(8)?;
            let mut array = [0u8; 8];
            array.copy_from_slice(bytes);
            Ok(Constant {
                kind: "number",
                value: ConstantValue::Number(f64::from_le_bytes(array)),
            })
        }
        4 => Ok(Constant {
            kind: "string",
            value: ConstantValue::String(read_string(reader)?),
        }),
        _ => Err(Error::invalid(format!(
            "unknown constant type {tag} at {}",
            reader.pos.saturating_sub(1)
        ))),
    }
}

fn parse_function(reader: &mut Reader<'_>, depth: usize) -> Result<Function> {
    if depth > MAX_DEPTH {
        return Err(Error::invalid("function nesting too deep"));
    }
    let source = read_string(reader)?;
    let linedefined = reader.i32()?;
    let lastlinedefined = reader.i32()?;
    let nups = reader.u8()?;
    let numparams = reader.u8()?;
    let is_vararg = reader.u8()?;
    let maxstacksize = reader.u8()?;
    let code_count = reader.u32()?;
    let mut code = Vec::new();
    for _ in 0..code_count {
        code.push(reader.u32()?);
    }
    let constants_count = reader.u32()?;
    let mut constants = Vec::new();
    for _ in 0..constants_count {
        constants.push(read_constant(reader)?);
    }
    let protos_count = reader.u32()?;
    let mut protos = Vec::new();
    for _ in 0..protos_count {
        protos.push(parse_function(reader, depth + 1)?);
    }
    let lineinfo_count = reader.u32()?;
    let mut lineinfo = Vec::new();
    for _ in 0..lineinfo_count {
        lineinfo.push(reader.i32()?);
    }
    let locvars_count = reader.u32()?;
    let mut locvars = Vec::new();
    for _ in 0..locvars_count {
        locvars.push(LocalVar {
            name: read_string(reader)?,
            startpc: reader.i32()?,
            endpc: reader.i32()?,
        });
    }
    let upvalues_count = reader.u32()?;
    let mut upvalues = Vec::new();
    for _ in 0..upvalues_count {
        upvalues.push(read_string(reader)?);
    }
    Ok(Function {
        source,
        linedefined,
        lastlinedefined,
        nups,
        numparams,
        is_vararg,
        maxstacksize,
        code,
        constants,
        protos,
        lineinfo,
        locvars,
        upvalues,
    })
}

/// Parse a .luac payload into a tree of functions; malformed input fails.
pub(crate) fn parse(data: &[u8]) -> Result<Luac> {
    if data.len() < PREFIX.len() + HEADER_BYTES {
        return Err(Error::invalid(format!(
            "payload too short: {} bytes",
            data.len()
        )));
    }
    if data[..PREFIX.len()] != PREFIX {
        return Err(Error::invalid(format!("bad prefix {}, expected 0400", {
            use std::fmt::Write as _;
            let mut text = String::new();
            for byte in &data[..PREFIX.len()] {
                let _ = write!(text, "{byte:02x}");
            }
            text
        })));
    }
    let header_bytes = &data[PREFIX.len()..PREFIX.len() + HEADER_BYTES];
    if &header_bytes[..4] != SIGNATURE {
        return Err(Error::invalid(format!(
            "bad Lua signature {:?}, expected {:?}",
            &header_bytes[..4],
            SIGNATURE
        )));
    }
    let version = header_bytes[4];
    let format = header_bytes[5];
    let endianness = header_bytes[6];
    let sizes = [
        header_bytes[7],
        header_bytes[8],
        header_bytes[9],
        header_bytes[10],
    ];
    let integral = header_bytes[11];
    if version != VERSION {
        return Err(Error::invalid(format!(
            "unsupported Lua version {version:#x}, expected 0x51"
        )));
    }
    if format != FORMAT {
        return Err(Error::invalid(format!(
            "unsupported dump format {format}, expected 0"
        )));
    }
    if endianness != ENDIANNESS {
        return Err(Error::invalid(format!(
            "unsupported endianness {endianness}, expected little-endian 1"
        )));
    }
    if sizes != SIZES || integral != INTEGRAL {
        return Err(Error::invalid(format!(
            "unsupported type sizes {sizes:?} integral={integral}"
        )));
    }
    let body = &data[PREFIX.len()..];
    let mut reader = Reader::new(body);
    reader.pos = HEADER_BYTES;
    let root = parse_function(&mut reader, 0)?;
    if reader.pos != reader.data.len() {
        return Err(Error::invalid(format!(
            "{} trailing bytes after the dump",
            reader.data.len() - reader.pos
        )));
    }
    Ok(Luac {
        prefix: "0400".to_owned(),
        header: Header {
            signature: String::from_utf8_lossy(&header_bytes[..4]).into_owned(),
            version,
            format,
            endianness,
            sizeof_int: sizes[0],
            sizeof_size_t: sizes[1],
            sizeof_instruction: sizes[2],
            sizeof_lua_number: sizes[3],
            integral,
        },
        root,
    })
}

/// A decoded Lua instruction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Instruction {
    /// Raw word.
    pub(crate) word: u32,
    /// Opcode number.
    pub(crate) op: u32,
    /// Opcode name, or None beyond opcode 37.
    pub(crate) name: Option<&'static str>,
    /// Instruction format, or None beyond opcode 37.
    pub(crate) format: Option<&'static str>,
    /// A field.
    pub(crate) a: u32,
    /// B field.
    pub(crate) b: u32,
    /// C field.
    pub(crate) c: u32,
    /// Bx field.
    pub(crate) bx: u32,
    /// sBx field.
    pub(crate) sbx: i32,
}

/// Decode one instruction word.
pub(crate) fn decode_instruction(word: u32) -> Instruction {
    let op = word & 0x3f;
    let (name, format) = if (op as usize) < OPCODES.len() {
        let entry = OPCODES[op as usize];
        (Some(entry.0), Some(entry.1))
    } else {
        (None, None)
    };
    let bx = (word >> 14) & 0x3ffff;
    Instruction {
        word,
        op,
        name,
        format,
        a: (word >> 6) & 0xff,
        b: (word >> 23) & 0x1ff,
        c: (word >> 14) & 0x1ff,
        bx,
        sbx: bx as i32 - MAXARG_SBX,
    }
}

fn number_text(value: f64) -> String {
    if value.is_finite() && value.fract() == 0.0 && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        repr_float(value)
    }
}

fn const_repr(function: &Function, index: usize) -> String {
    let Some(constant) = function.constants.get(index) else {
        return "?".to_owned();
    };
    match &constant.value {
        ConstantValue::String(Some(value)) => format!("\"{value}\""),
        ConstantValue::String(None) => "\"None\"".to_owned(),
        ConstantValue::Number(value) => number_text(*value),
        ConstantValue::Bool(true) => "true".to_owned(),
        ConstantValue::Bool(false) => "false".to_owned(),
        ConstantValue::Nil => "nil".to_owned(),
    }
}

fn rk(function: &Function, x: u32) -> String {
    if is_k(x) {
        format!(
            "K{}({})",
            index_k(x),
            const_repr(function, index_k(x) as usize)
        )
    } else {
        format!("R{x}")
    }
}

fn global_name(function: &Function, bx: u32) -> String {
    if let Some(constant) = function
        .constants
        .get(bx as usize)
        .filter(|constant| constant.kind == "string")
    {
        return match &constant.value {
            ConstantValue::String(value) => value.clone().unwrap_or_else(|| "None".to_owned()),
            _ => format!("K{bx}"),
        };
    }
    format!("K{bx}")
}

fn upvalue(function: &Function, b: u32) -> String {
    match function.upvalues.get(b as usize) {
        Some(Some(name)) if !name.is_empty() => name.clone(),
        _ => format!("U{b}"),
    }
}

fn register_range(a: u32, b: u32) -> String {
    if b > a {
        format!("R{a}..R{b}")
    } else {
        format!("R{a}")
    }
}

fn py_bool(value: u32) -> &'static str {
    if value != 0 { "True" } else { "False" }
}

#[expect(clippy::too_many_lines, reason = "ported Lua 5.1 operand formatter")]
fn operands(inst: &Instruction, function: &Function, pc: u32) -> String {
    let name = inst.name.unwrap_or("");
    let a = inst.a;
    let b = inst.b;
    let c = inst.c;
    let bx = inst.bx;
    let sbx = inst.sbx;
    let binary = match name {
        "ADD" => Some("+"),
        "SUB" => Some("-"),
        "MUL" => Some("*"),
        "DIV" => Some("/"),
        "MOD" => Some("%"),
        "POW" => Some("^"),
        _ => None,
    };
    if let Some(op) = binary {
        return format!("R{a} := {} {op} {}", rk(function, b), rk(function, c));
    }
    let unary = match name {
        "UNM" => Some("-"),
        "NOT" => Some("not "),
        "LEN" => Some("#"),
        _ => None,
    };
    if let Some(op) = unary {
        return format!("R{a} := {op}{}", rk(function, b));
    }
    let compare = match name {
        "EQ" => Some("=="),
        "LT" => Some("<"),
        "LE" => Some("<="),
        _ => None,
    };
    if let Some(op) = compare {
        return format!(
            "if ({} {op} {}) == {} then pc++",
            rk(function, b),
            rk(function, c),
            py_bool(a)
        );
    }
    match name {
        "MOVE" => format!("R{a} := R{b}"),
        "LOADK" => format!("R{a} := K{bx}({})", const_repr(function, bx as usize)),
        "LOADBOOL" => format!(
            "R{a} := {}{}",
            py_bool(b),
            if c != 0 { "; pc++" } else { "" }
        ),
        "LOADNIL" => format!("{} := nil", register_range(a, b)),
        "GETUPVAL" => format!("R{a} := {}", upvalue(function, b)),
        "GETGLOBAL" => format!("R{a} := Gbl[{}]", global_name(function, bx)),
        "GETTABLE" => format!("R{a} := R{b}[{}]", rk(function, c)),
        "SETGLOBAL" => format!("Gbl[{}] := R{a}", global_name(function, bx)),
        "SETUPVAL" => format!("{} := R{a}", upvalue(function, b)),
        "SETTABLE" => format!("R{a}[{}] := {}", rk(function, b), rk(function, c)),
        "NEWTABLE" => format!("R{a} := {{}} (array {b}, hash {c})"),
        "SELF" => format!("R{} := R{b}; R{a} := R{b}[{}]", a + 1, rk(function, c)),
        "CONCAT" => format!("R{a} := {}", register_range(b, c)),
        "JMP" => format!("pc += {sbx} ; -> {}", pc as i32 + 1 + sbx),
        "TEST" => format!("if R{a} <=> {} then pc++", py_bool(c)),
        "TESTSET" => format!("if R{b} <=> {} then R{a} := R{b} else pc++", py_bool(c)),
        "CALL" => {
            let args = if b == 0 {
                "top".to_owned()
            } else {
                format!("R{}..R{}", a + 1, a + b - 1)
            };
            let results = if c == 0 {
                "mult".to_owned()
            } else if c == 1 {
                "none".to_owned()
            } else {
                format!("R{a}..R{}", a + c - 2)
            };
            format!("{results} := R{a}({args})")
        }
        "TAILCALL" => {
            let args = if b == 0 {
                "top".to_owned()
            } else {
                format!("R{}..R{}", a + 1, a + b - 1)
            };
            format!("return R{a}({args})")
        }
        "RETURN" => {
            if b == 1 {
                "return".to_owned()
            } else if b == 0 {
                format!("return R{a}..top")
            } else {
                format!("return {}", register_range(a, a + b - 2))
            }
        }
        "FORLOOP" => format!(
            "R{a} += R{}; if R{a} <= R{} then pc += {}; R{} := R{a}",
            a + 2,
            a + 1,
            sbx + 1,
            a + 3
        ),
        "FORPREP" => format!("R{a} -= R{}; pc += {sbx}", a + 2),
        "TFORLOOP" => format!(
            "if R{} ~= nil then R{a} := R{} else pc += {}",
            a + 1,
            a + 1,
            c + 1
        ),
        "SETLIST" => {
            let extra = if c == 0 {
                " (extra arg from next instruction)"
            } else {
                ""
            };
            format!(
                "R{a}[{}..] := R{}..R{}{extra}",
                c as i32 * LFIELDS_PER_FLUSH,
                a + 1,
                a + b
            )
        }
        "CLOSE" => format!("close upvalues >= R{a}"),
        "CLOSURE" => format!("R{a} := proto[{bx}]"),
        "VARARG" => {
            if b != 0 {
                format!("{} := ...", register_range(a, a + b - 2))
            } else {
                format!("R{a}..top := ...")
            }
        }
        _ => format!("op {}", inst.op),
    }
}

fn header_line(function: &Function, label: &str) -> String {
    let source = function.source.as_deref().unwrap_or("?");
    format!(
        "; function {label}  source={source}  lines {}-{}  params {}  vararg {}  maxstack {}  nups {}",
        function.linedefined,
        function.lastlinedefined,
        function.numparams,
        function.is_vararg,
        function.maxstacksize,
        function.nups
    )
}

/// Disassemble a function and its nested prototypes.
pub(crate) fn disassemble(function: &Function, label: &str) -> Vec<String> {
    let mut lines = vec![header_line(function, label)];
    for (pc, &word) in function.code.iter().enumerate() {
        let inst = decode_instruction(word);
        if inst.name.is_none() {
            lines.push(format!("{pc:4}  ???        {word:#010x}"));
        } else {
            lines.push(format!(
                "{pc:4}  {:<10} {}",
                inst.name.unwrap_or(""),
                operands(&inst, function, pc as u32)
            ));
        }
    }
    for (index, proto) in function.protos.iter().enumerate() {
        lines.push(String::new());
        lines.extend(disassemble(proto, &format!("{label}.{index}")));
    }
    lines
}

fn walk<'a>(function: &'a Function, out: &mut Vec<&'a Function>) {
    out.push(function);
    for proto in &function.protos {
        walk(proto, out);
    }
}

/// Every distinct string constant in the dump, sorted.
pub(crate) fn strings(luac: &Luac) -> Vec<String> {
    let mut functions = Vec::new();
    walk(&luac.root, &mut functions);
    let mut found = BTreeSet::new();
    for function in functions {
        for constant in &function.constants {
            if let ConstantValue::String(Some(value)) = &constant.value {
                found.insert(value.clone());
            }
        }
    }
    found.into_iter().collect()
}

/// Function/instruction/constant counts plus distinct string list.
pub(crate) fn summary(luac: &Luac) -> Json {
    let mut functions = Vec::new();
    walk(&luac.root, &mut functions);
    let text = strings(luac);
    Json::object(vec![
        ("function_count", Json::from(functions.len())),
        (
            "instruction_count",
            Json::from(functions.iter().map(|f| f.code.len()).sum::<usize>()),
        ),
        (
            "constant_count",
            Json::from(functions.iter().map(|f| f.constants.len()).sum::<usize>()),
        ),
        ("string_count", Json::from(text.len())),
        (
            "strings",
            Json::Array(text.into_iter().map(Json::Str).collect()),
        ),
    ])
}

fn read_summary(entry: &str, data: &[u8]) -> Result<String> {
    let ir = parse(data)?;
    let mut report = Json::object(vec![
        ("entry", Json::Str(entry.to_owned())),
        ("prefix", Json::Str(ir.prefix.clone())),
    ]);
    if let Json::Object(entries) = summary(&ir) {
        for (key, value) in entries {
            report.set(&key, value);
        }
    }
    Ok(pyjson::dumps_indent(&report, 1, true))
}

fn cmd_read(pak: &str, entry: &str) -> Result<i32> {
    let (data, _) = pakread::read_entry(pak, entry)?;
    println!("{}", read_summary(entry, &data)?);
    Ok(0)
}

fn cmd_dis(pak: &str, entry: &str) -> Result<i32> {
    let (data, _) = pakread::read_entry(pak, entry)?;
    let ir = parse(&data)?;
    println!("{}", disassemble(&ir.root, "0").join("\n"));
    Ok(0)
}

fn cmd_strings(pak: &str, entry: &str) -> Result<i32> {
    let (data, _) = pakread::read_entry(pak, entry)?;
    let ir = parse(&data)?;
    for value in strings(&ir) {
        println!("{value}");
    }
    Ok(0)
}

fn string_bytes(value: Option<&str>) -> Vec<u8> {
    match value {
        None => vec![0u8; 8],
        Some(text) => {
            let mut raw = text.as_bytes().to_vec();
            raw.push(0);
            let mut out = (raw.len() as u64).to_le_bytes().to_vec();
            out.extend_from_slice(&raw);
            out
        }
    }
}

fn synthetic_dump() -> Vec<u8> {
    let mut body = string_bytes(Some("@selftest.lua"));
    body.extend_from_slice(&1i32.to_le_bytes());
    body.extend_from_slice(&2i32.to_le_bytes());
    body.extend_from_slice(&[0, 0, 0, 2]);
    body.extend_from_slice(&1u32.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    body.extend_from_slice(&1u32.to_le_bytes());
    body.push(4);
    body.extend_from_slice(&string_bytes(Some("hi")));
    body.extend_from_slice(&0u32.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    let mut header = SIGNATURE.to_vec();
    header.extend_from_slice(&[VERSION, FORMAT, ENDIANNESS, 4, 8, 4, 8, INTEGRAL]);
    let mut out = PREFIX.to_vec();
    out.extend_from_slice(&header);
    out.extend_from_slice(&body);
    out
}

fn selftest_with_entry(pak_rel: &str, entry: &str) -> i32 {
    let mut checks: Vec<(String, bool)> = Vec::new();
    let synthetic = synthetic_dump();
    checks.push((
        "synthetic dump parses".to_owned(),
        parse(&synthetic).is_ok_and(|ir| ir.root.source.as_deref() == Some("@selftest.lua")),
    ));
    checks.push((
        "disassembly names the opcode".to_owned(),
        parse(&synthetic).is_ok_and(|ir| {
            disassemble(&ir.root, "0")
                .get(1)
                .is_some_and(|line| line.contains("MOVE"))
        }),
    ));
    match pakread::read_entry(pak_rel, entry) {
        Err(Error::NotFound(_)) => {
            println!("selftest: SKIP real read - install/PAK not present: {pak_rel}");
        }
        Err(error) => checks.push((format!("real read {pak_rel}::{entry}: {error}"), false)),
        Ok((data, _)) => match parse(&data) {
            Ok(ir) => {
                let text = strings(&ir);
                checks.push((
                    format!(
                        "real read {pak_rel}::{entry} parses ({} strings)",
                        text.len()
                    ),
                    !ir.root.code.is_empty(),
                ));
            }
            Err(error) => checks.push((format!("real read {pak_rel}::{entry}: {error}"), false)),
        },
    }
    let ok = checks.iter().all(|(_, value)| *value);
    for (name, value) in checks {
        println!("{} {name}", if value { "PASS" } else { "FAIL" });
    }
    println!("selftest: {}", if ok { "OK" } else { "FAIL" });
    i32::from(!ok)
}

const USAGE: &str = r"Usage:
    everfall-pak luac read <pak> <entry>
    everfall-pak luac dis <pak> <entry>
    everfall-pak luac strings <pak> <entry>
    everfall-pak luac selftest";

/// Run the `luac` command.
pub(crate) fn run(args: &[String]) -> i32 {
    if args.is_empty() {
        println!("{USAGE}");
        return 2;
    }
    let result = match args[0].as_str() {
        "selftest" => Ok(selftest_with_entry(
            "DataStrm-part3.pak",
            "lyshineui/_common/basescreen.luac",
        )),
        "read" if args.len() >= 3 => cmd_read(&args[1], &args[2]),
        "dis" if args.len() >= 3 => cmd_dis(&args[1], &args[2]),
        "strings" if args.len() >= 3 => cmd_strings(&args[1], &args[2]),
        _ => {
            println!("{USAGE}");
            return 2;
        }
    };
    match result {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PREFIX_TEST: [u8; 2] = [0x04, 0x00];
    const HEADER_TEST: [u8; 12] = [
        0x1b, b'L', b'u', b'a', 0x51, 0x00, 0x01, 0x04, 0x08, 0x04, 0x08, 0x00,
    ];
    const MOVE: u32 = 0;
    const LOADK: u32 = 1;
    const GETUPVAL: u32 = 4;
    const GETGLOBAL: u32 = 5;
    const GETTABLE: u32 = 6;
    const ADD: u32 = 12;
    const JMP: u32 = 22;
    const RETURN: u32 = 30;
    const CLOSURE: u32 = 36;

    fn lua_string(value: Option<&str>) -> Vec<u8> {
        match value {
            None => vec![0u8; 8],
            Some(text) => {
                let mut raw = text.as_bytes().to_vec();
                raw.push(0);
                let mut out = (raw.len() as u64).to_le_bytes().to_vec();
                out.extend_from_slice(&raw);
                out
            }
        }
    }

    fn c_nil() -> Vec<u8> {
        vec![0]
    }

    fn c_bool(value: u8) -> Vec<u8> {
        vec![1, value]
    }

    fn c_num(value: f64) -> Vec<u8> {
        let mut out = vec![3];
        out.extend_from_slice(&value.to_le_bytes());
        out
    }

    fn c_str(value: &str) -> Vec<u8> {
        let mut out = vec![4];
        out.extend_from_slice(&lua_string(Some(value)));
        out
    }

    fn abc(op: u32, a: u32, b: u32, c: u32) -> u32 {
        (op & 0x3f) | ((a & 0xff) << 6) | ((c & 0x1ff) << 14) | ((b & 0x1ff) << 23)
    }

    fn abx(op: u32, a: u32, bx: u32) -> u32 {
        (op & 0x3f) | ((a & 0xff) << 6) | ((bx & 0x3ffff) << 14)
    }

    fn asbx(op: u32, a: u32, sbx: i32) -> u32 {
        abx(op, a, (sbx + 131_071) as u32)
    }

    #[derive(Default)]
    struct FnSpec<'a> {
        source: Option<&'a str>,
        code: Vec<u32>,
        constants: Vec<Vec<u8>>,
        protos: Vec<Vec<u8>>,
        upnames: Vec<Option<&'a str>>,
        linedefined: i32,
        lastlinedefined: i32,
        nups: u8,
        numparams: u8,
        is_vararg: u8,
        maxstack: u8,
        lineinfo: Vec<i32>,
        locvars: Vec<(&'a str, i32, i32)>,
    }

    fn lua_function(spec: FnSpec<'_>) -> Vec<u8> {
        let maxstack = if spec.maxstack == 0 { 2 } else { spec.maxstack };
        let mut out = Vec::new();
        out.extend_from_slice(&lua_string(spec.source));
        out.extend_from_slice(&spec.linedefined.to_le_bytes());
        out.extend_from_slice(&spec.lastlinedefined.to_le_bytes());
        out.extend_from_slice(&[spec.nups, spec.numparams, spec.is_vararg, maxstack]);
        out.extend_from_slice(&(spec.code.len() as u32).to_le_bytes());
        for word in spec.code {
            out.extend_from_slice(&word.to_le_bytes());
        }
        out.extend_from_slice(&(spec.constants.len() as u32).to_le_bytes());
        for constant in spec.constants {
            out.extend_from_slice(&constant);
        }
        out.extend_from_slice(&(spec.protos.len() as u32).to_le_bytes());
        for proto in spec.protos {
            out.extend_from_slice(&proto);
        }
        out.extend_from_slice(&(spec.lineinfo.len() as u32).to_le_bytes());
        for line in spec.lineinfo {
            out.extend_from_slice(&line.to_le_bytes());
        }
        out.extend_from_slice(&(spec.locvars.len() as u32).to_le_bytes());
        for (name, start, end) in spec.locvars {
            out.extend_from_slice(&lua_string(Some(name)));
            out.extend_from_slice(&start.to_le_bytes());
            out.extend_from_slice(&end.to_le_bytes());
        }
        out.extend_from_slice(&(spec.upnames.len() as u32).to_le_bytes());
        for name in spec.upnames {
            out.extend_from_slice(&lua_string(name));
        }
        out
    }

    fn lua_dump(root: &[u8]) -> Vec<u8> {
        let mut out = PREFIX_TEST.to_vec();
        out.extend_from_slice(&HEADER_TEST);
        out.extend_from_slice(root);
        out
    }

    fn sample_dump() -> Vec<u8> {
        let inner = lua_function(FnSpec {
            source: Some("@inner.lua"),
            code: vec![abc(RETURN, 0, 1, 0)],
            ..FnSpec::default()
        });
        let root = lua_function(FnSpec {
            source: Some("@test.lua"),
            code: vec![
                abx(LOADK, 2, 0),
                abx(GETGLOBAL, 3, 1),
                asbx(JMP, 0, 2),
                abx(CLOSURE, 4, 0),
                abc(RETURN, 0, 1, 0),
            ],
            constants: vec![
                c_str("hello"),
                c_str("print"),
                c_num(3.5),
                c_bool(1),
                c_nil(),
            ],
            protos: vec![inner],
            upnames: vec![Some("_ENV")],
            linedefined: 1,
            lastlinedefined: 9,
            numparams: 2,
            is_vararg: 1,
            maxstack: 5,
            lineinfo: vec![1, 1, 2, 2, 3],
            locvars: vec![("x", 0, 3)],
            ..FnSpec::default()
        });
        lua_dump(&root)
    }

    #[test]
    fn prefix_and_header_recorded() {
        let ir = parse(&sample_dump()).expect("parse");
        assert_eq!(ir.prefix, "0400");
        assert_eq!(ir.header.version, 0x51);
        assert_eq!(ir.header.endianness, 1);
    }

    #[test]
    fn function_fields_round_trip() {
        let ir = parse(&sample_dump()).expect("parse");
        let root = &ir.root;
        assert_eq!(root.source.as_deref(), Some("@test.lua"));
        assert_eq!((root.linedefined, root.lastlinedefined), (1, 9));
        assert_eq!(root.numparams, 2);
        assert_eq!(root.is_vararg, 1);
        assert_eq!(root.maxstacksize, 5);
        assert_eq!(
            root.code,
            vec![
                abx(LOADK, 2, 0),
                abx(GETGLOBAL, 3, 1),
                asbx(JMP, 0, 2),
                abx(CLOSURE, 4, 0),
                abc(RETURN, 0, 1, 0)
            ]
        );
        assert_eq!(root.lineinfo, vec![1, 1, 2, 2, 3]);
        assert_eq!(root.locvars.len(), 1);
        assert_eq!(root.locvars[0].name.as_deref(), Some("x"));
        assert_eq!((root.locvars[0].startpc, root.locvars[0].endpc), (0, 3));
        assert_eq!(root.upvalues, vec![Some("_ENV".to_owned())]);
    }

    #[test]
    fn constants_of_all_four_kinds() {
        let ir = parse(&sample_dump()).expect("parse");
        let kinds: Vec<(&str, ConstantValue)> = ir
            .root
            .constants
            .iter()
            .map(|c| (c.kind, c.value.clone()))
            .collect();
        assert_eq!(
            kinds,
            vec![
                ("string", ConstantValue::String(Some("hello".to_owned()))),
                ("string", ConstantValue::String(Some("print".to_owned()))),
                ("number", ConstantValue::Number(3.5)),
                ("boolean", ConstantValue::Bool(true)),
                ("nil", ConstantValue::Nil),
            ]
        );
    }

    #[test]
    fn protos_nest() {
        let ir = parse(&sample_dump()).expect("parse");
        assert_eq!(ir.root.protos.len(), 1);
        assert_eq!(ir.root.protos[0].source.as_deref(), Some("@inner.lua"));
        assert_eq!(ir.root.protos[0].code, vec![abc(RETURN, 0, 1, 0)]);
    }

    #[test]
    fn summary_counts_functions_and_strings() {
        let ir = parse(&sample_dump()).expect("parse");
        let value = summary(&ir);
        assert_eq!(value.get("function_count"), Some(&Json::from(2usize)));
        assert_eq!(value.get("instruction_count"), Some(&Json::from(6usize)));
        assert_eq!(value.get("constant_count"), Some(&Json::from(5usize)));
        assert_eq!(
            value.get("strings"),
            Some(&Json::Array(vec![
                Json::Str("hello".to_owned()),
                Json::Str("print".to_owned())
            ]))
        );
    }

    #[test]
    fn instruction_fields_decode() {
        let inst = decode_instruction(abc(MOVE, 2, 3, 5));
        assert_eq!(
            (inst.op, inst.name, inst.format),
            (0, Some("MOVE"), Some("iABC"))
        );
        assert_eq!((inst.a, inst.b, inst.c), (2, 3, 5));
        let inst = decode_instruction(abx(LOADK, 1, 300));
        assert_eq!((inst.a, inst.bx), (1, 300));
        assert_eq!(inst.format, Some("iABx"));
        let jump = decode_instruction(asbx(JMP, 0, -3));
        assert_eq!(jump.sbx, -3);
        assert_eq!(jump.format, Some("iAsBx"));
    }

    #[test]
    fn bitrk_resolves_a_constant_operand() {
        assert!(is_k(BITRK));
        assert!(!is_k(2));
        assert_eq!(index_k(BITRK | 2), 2);
        let func = parse(&lua_dump(&lua_function(FnSpec {
            code: vec![abc(GETTABLE, 0, 1, BITRK | 1)],
            constants: vec![c_nil(), c_str("key")],
            ..FnSpec::default()
        })))
        .expect("parse")
        .root;
        let line = &disassemble(&func, "0")[1];
        assert!(line.contains("K1(\"key\")"));
    }

    #[test]
    fn strings_handle_null_and_trailing_nul() {
        let func = parse(&lua_dump(&lua_function(FnSpec {
            source: None,
            ..FnSpec::default()
        })))
        .expect("parse")
        .root;
        assert!(func.source.is_none());
        let func = parse(&lua_dump(&lua_function(FnSpec {
            source: None,
            constants: vec![c_str("RequireScript")],
            upnames: vec![None, Some("up")],
            ..FnSpec::default()
        })))
        .expect("parse")
        .root;
        assert_eq!(
            func.constants[0].value,
            ConstantValue::String(Some("RequireScript".to_owned()))
        );
        assert_eq!(func.upvalues, vec![None, Some("up".to_owned())]);
    }

    #[test]
    fn disassembly_names_opcodes_and_labels_protos() {
        let ir = parse(&sample_dump()).expect("parse");
        let lines = disassemble(&ir.root, "0");
        let body: Vec<&String> = lines
            .iter()
            .filter(|line| !line.is_empty() && !line.starts_with(';'))
            .collect();
        assert_eq!(body.len(), 6);
        assert!(body.iter().any(|line| line.contains("LOADK")));
        assert!(body.iter().any(|line| line.contains("R2 := K0(\"hello\")")));
        assert!(body.iter().any(|line| line.contains("Gbl[print]")));
        let headers: Vec<&String> = lines.iter().filter(|line| line.starts_with(';')).collect();
        assert_eq!(headers.len(), 2);
        assert!(headers.iter().any(|line| line.contains("0.0")));
        assert!(body.iter().any(|line| line.contains("pc +=")));
    }

    #[test]
    fn upvalue_and_arithmetic_render() {
        let func = parse(&lua_dump(&lua_function(FnSpec {
            code: vec![abc(GETUPVAL, 0, 0, 0)],
            upnames: vec![Some("self")],
            ..FnSpec::default()
        })))
        .expect("parse")
        .root;
        assert!(disassemble(&func, "0")[1].contains("R0 := self"));
        let func = parse(&lua_dump(&lua_function(FnSpec {
            code: vec![abc(ADD, 3, 1, 2)],
            ..FnSpec::default()
        })))
        .expect("parse")
        .root;
        assert!(disassemble(&func, "0")[1].contains("R3 := R1 + R2"));
    }

    #[test]
    fn malformed_dumps_fail_closed() {
        let mut bad = vec![3, 0];
        bad.extend_from_slice(&HEADER_TEST);
        bad.extend_from_slice(&lua_function(FnSpec::default()));
        assert!(parse(&bad).is_err());
        let mut bad = PREFIX_TEST.to_vec();
        bad.extend_from_slice(b"\x1bLux");
        bad.extend_from_slice(&HEADER_TEST[4..]);
        bad.extend_from_slice(&lua_function(FnSpec::default()));
        assert!(parse(&bad).is_err());
        let sample = sample_dump();
        assert!(parse(&sample[..sample.len() - 4]).is_err());
    }

    #[test]
    fn cli_read_summary_fails_closed_on_bad_dump() {
        assert!(read_summary("bad.luac", b"\x04\x00nope").is_err());
        assert_eq!(run(&[]), 2);
    }

    #[test]
    fn cli_without_arguments_reports_usage() {
        assert_eq!(run(&[]), 2);
    }

    #[test]
    fn absent_pak_selftest_skips() {
        assert_eq!(
            selftest_with_entry("definitely-absent-part99.pak", "lyshineui/x.luac"),
            0
        );
    }
}
