//! Modules and what instances export.

use crate::{Context, Failure, InstancePre, Linker, Store};
use upstream::{AsContext, AsContextMut, Mutability, Ref, RefType, Val, ValType};

#[cfg_attr(blood, blood::expose(traits = [InContext]))]
pub use upstream::Instance;
#[cfg_attr(blood, blood::expose(traits = [MemoryIn]))]
pub use upstream::Memory;
#[cfg_attr(blood, blood::expose(traits = [GlobalIn]))]
pub use upstream::Global;
#[cfg_attr(blood, blood::expose(traits = [TableIn]))]
pub use upstream::Table;
#[cfg_attr(blood, blood::expose(traits = [FuncIn]))]
pub use upstream::Func;
#[cfg_attr(blood, blood::expose)]
pub use upstream::Extern;

/// `Val` without references, which hold what Blood cannot see into.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(blood, blood::visible(data))]
pub enum Value {
    I32(i32),
    I64(i64),
    F32(f32),
    F64(f64),
    /// The lower half and the upper one.
    V128(u64, u64),
    Null,
    /// A reference that is not null.
    Reference,
}

/// `ValType`
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(blood, blood::visible(data))]
pub enum Kind {
    I32,
    I64,
    F32,
    F64,
    V128,
    FuncRef,
    ExternRef,
    Other,
}

/// Something that a module imports (`module` is not empty) or exports.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(blood, blood::visible(data))]
pub struct Item {
    pub module: String,
    pub name: String,
    pub what: What,
}

/// `ExternType`
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(blood, blood::visible(data))]
pub enum What {
    Func(Vec<Kind>, Vec<Kind>),
    /// Whether it can change.
    Global(Kind, bool),
    /// The least and the greatest number of pages.
    Memory(u64, Option<u64>),
    Table(Kind, u64, Option<u64>),
    Other,
}

impl From<&Val> for Value {
    fn from(value: &Val) -> Self {
        match value {
            Val::I32(x) => Value::I32(*x),
            Val::I64(x) => Value::I64(*x),
            Val::F32(bits) => Value::F32(f32::from_bits(*bits)),
            Val::F64(bits) => Value::F64(f64::from_bits(*bits)),
            Val::V128(x) => Value::V128(x.as_u128() as u64, (x.as_u128() >> 64) as u64),
            Val::FuncRef(None) | Val::ExternRef(None) | Val::AnyRef(None) | Val::ExnRef(None) | Val::ContRef(None) => Value::Null,
            _ => Value::Reference,
        }
    }
}

impl Value {
    /// For a place of this type: a null has one of its own for each.
    pub(crate) fn to_val(self, ty: &ValType) -> upstream::Result<Val> {
        Ok(match self {
            Value::I32(x) => Val::I32(x),
            Value::I64(x) => Val::I64(x),
            Value::F32(x) => Val::F32(x.to_bits()),
            Value::F64(x) => Val::F64(x.to_bits()),
            Value::V128(low, high) => Val::V128((u128::from(low) | u128::from(high) << 64).into()),
            Value::Null => match ty {
                ValType::Ref(ty) => Val::null_ref(ty.heap_type()),
                _ => upstream::bail!("a null where {ty} is wanted"),
            },
            Value::Reference => upstream::bail!("a reference cannot be made of a value"),
        })
    }
}

/// Values for these types. wasmtime compares the number of them itself, so one too many gets any type.
pub(crate) fn to_vals(values: &[Value], types: impl Iterator<Item = ValType>) -> upstream::Result<Vec<Val>> {
    let types = types.chain(std::iter::repeat(ValType::I32));
    values.iter().zip(types).map(|(value, ty)| value.to_val(&ty)).collect()
}

impl From<&ValType> for Kind {
    fn from(ty: &ValType) -> Self {
        match ty {
            ValType::I32 => Kind::I32,
            ValType::I64 => Kind::I64,
            ValType::F32 => Kind::F32,
            ValType::F64 => Kind::F64,
            ValType::V128 => Kind::V128,
            ValType::Ref(ty) => ty.into(),
        }
    }
}

impl From<&RefType> for Kind {
    fn from(ty: &RefType) -> Self {
        if RefType::eq(ty, &RefType::FUNCREF) {
            Kind::FuncRef
        } else if RefType::eq(ty, &RefType::EXTERNREF) {
            Kind::ExternRef
        } else {
            Kind::Other
        }
    }
}

impl Kind {
    fn to_type(self) -> upstream::Result<ValType> {
        Ok(match self {
            Kind::I32 => ValType::I32,
            Kind::I64 => ValType::I64,
            Kind::F32 => ValType::F32,
            Kind::F64 => ValType::F64,
            Kind::V128 => ValType::V128,
            Kind::FuncRef => ValType::FUNCREF,
            Kind::ExternRef => ValType::EXTERNREF,
            Kind::Other => upstream::bail!("a type cannot be made of `Other`"),
        })
    }
}

impl From<upstream::ExternType> for What {
    fn from(ty: upstream::ExternType) -> Self {
        use upstream::ExternType as E;
        match ty {
            E::Func(ty) => What::Func(ty.params().map(|t| (&t).into()).collect(), ty.results().map(|t| (&t).into()).collect()),
            E::Global(ty) => What::Global(ty.content().into(), ty.mutability() == Mutability::Var),
            E::Memory(ty) => What::Memory(ty.minimum(), ty.maximum()),
            E::Table(ty) => What::Table(ty.element().into(), ty.minimum(), ty.maximum()),
            _ => What::Other,
        }
    }
}

/// `Module::new` with the text format. By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn module(engine: &upstream::Engine, text: &str) -> Result<upstream::Module, Failure> {
    Ok(upstream::Module::new(engine, text)?)
}

/// `Module::from_binary`. By hand: its error would be a text alone.
#[cfg_attr(blood, blood::visible)]
pub fn module_from_bytes(engine: &upstream::Engine, bytes: &[u8]) -> Result<upstream::Module, Failure> {
    Ok(upstream::Module::from_binary(engine, bytes)?)
}

/// `wat::parse_str`, as `Module::new` does it.
#[cfg_attr(blood, blood::visible)]
pub fn to_binary(text: &str) -> Result<Vec<u8>, Failure> {
    Ok(wat::parse_str(text).map_err(upstream::Error::new)?)
}

/// `Module::imports`. By hand: trait-parameters (an `impl Iterator` whose items borrow).
#[cfg_attr(blood, blood::visible)]
pub fn imports(module: &upstream::Module) -> Vec<Item> {
    module.imports().map(|i| Item { module: i.module().into(), name: i.name().into(), what: i.ty().into() }).collect()
}

/// `Module::exports`. By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn exports(module: &upstream::Module) -> Vec<Item> {
    module.exports().map(|e| Item { module: String::new(), name: e.name().into(), what: e.ty().into() }).collect()
}

/// `FuncType::new`. By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn func_type(engine: &upstream::Engine, params: Vec<Kind>, results: Vec<Kind>) -> Result<upstream::FuncType, Failure> {
    let types = |kinds: Vec<Kind>| kinds.into_iter().map(Kind::to_type).collect::<upstream::Result<Vec<_>>>();
    Ok(upstream::FuncType::new(engine, types(params)?, types(results)?))
}

/// `Linker::instantiate`. By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn instantiate<T: 'static>(linker: &Linker<T>, store: &mut Store<T>, module: &upstream::Module) -> Result<Instance, Failure> {
    Ok(linker.instantiate(store, module)?)
}

/// `Linker::instantiate_pre`, with the reason of its error.
#[cfg_attr(blood, blood::visible)]
pub fn prepare<T: 'static>(linker: &Linker<T>, module: &upstream::Module) -> Result<InstancePre<T>, Failure> {
    Ok(linker.instantiate_pre(module)?)
}

/// `InstancePre::instantiate`. By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn instantiate_prepared<T: 'static>(pre: &InstancePre<T>, store: &mut Store<T>) -> Result<Instance, Failure> {
    Ok(pre.instantiate(store)?)
}

/// `Linker::define` for what a store has already. By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn define<T: 'static>(linker: &mut Linker<T>, store: &Store<T>, module: &str, name: &str, item: Extern) -> Result<(), Failure> {
    linker.define(store, module, name, item)?;
    Ok(())
}

/// `Linker::alias`. By hand: lent-generic-object.
#[cfg_attr(blood, blood::visible)]
pub fn alias<T: 'static>(linker: &mut Linker<T>, module: &str, name: &str, as_module: &str, as_name: &str) -> Result<(), Failure> {
    linker.alias(module, name, as_module, as_name)?;
    Ok(())
}

/// `Linker::allow_shadowing`. By hand: lent-generic-object.
#[cfg_attr(blood, blood::visible)]
pub fn allow_shadowing<T: 'static>(linker: &mut Linker<T>, allow: bool) {
    linker.allow_shadowing(allow);
}

/// `Linker::instance`. By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn define_instance<T: 'static>(linker: &mut Linker<T>, store: &mut Store<T>, name: &str, instance: Instance) -> Result<(), Failure> {
    linker.instance(store, name, instance)?;
    Ok(())
}

/// `Extern::from`. By hand: conversions.
#[cfg_attr(blood, blood::visible)]
pub fn extern_of_memory(memory: Memory) -> Extern {
    memory.into()
}

/// `Extern::from`. By hand: conversions.
#[cfg_attr(blood, blood::visible)]
pub fn extern_of_global(global: Global) -> Extern {
    global.into()
}

/// `Extern::from`. By hand: conversions.
#[cfg_attr(blood, blood::visible)]
pub fn extern_of_table(table: Table) -> Extern {
    table.into()
}

/// `Extern::from`. By hand: conversions.
#[cfg_attr(blood, blood::visible)]
pub fn extern_of_func(func: Func) -> Extern {
    func.into()
}

/// The methods of `Instance` with a context. By hand: trait-parameters.
pub trait InContext {
    fn func<T: 'static>(&self, context: &mut Context<'_, T>, name: &str) -> Option<Func>;
    fn memory<T: 'static>(&self, context: &mut Context<'_, T>, name: &str) -> Option<Memory>;
    fn global<T: 'static>(&self, context: &mut Context<'_, T>, name: &str) -> Option<Global>;
    fn table<T: 'static>(&self, context: &mut Context<'_, T>, name: &str) -> Option<Table>;
}

impl InContext for Instance {
    fn func<T: 'static>(&self, context: &mut Context<'_, T>, name: &str) -> Option<Func> {
        self.get_func(context, name)
    }
    fn memory<T: 'static>(&self, context: &mut Context<'_, T>, name: &str) -> Option<Memory> {
        self.get_memory(context, name)
    }
    fn global<T: 'static>(&self, context: &mut Context<'_, T>, name: &str) -> Option<Global> {
        self.get_global(context, name)
    }
    fn table<T: 'static>(&self, context: &mut Context<'_, T>, name: &str) -> Option<Table> {
        self.get_table(context, name)
    }
}

/// `Memory::new`. By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn new_memory<T: 'static>(context: &mut Context<'_, T>, minimum: u32, maximum: Option<u32>) -> Result<Memory, Failure> {
    Ok(Memory::new(context, upstream::MemoryType::new(minimum, maximum))?)
}

/// The methods of `Memory` with a context. By hand: trait-parameters.
pub trait MemoryIn {
    fn load<T: 'static>(&self, context: &Context<'_, T>, offset: usize, into: &mut [u8]) -> Result<(), Failure>;
    fn store<T: 'static>(&self, context: &mut Context<'_, T>, offset: usize, from: &[u8]) -> Result<(), Failure>;
    /// A view of the whole memory: nothing can run while it lives.
    fn bytes<'c, T: 'static>(&self, context: &'c Context<'_, T>) -> &'c [u8];
    fn pages<T: 'static>(&self, context: &Context<'_, T>) -> u64;
    fn grow_by<T: 'static>(&self, context: &mut Context<'_, T>, pages: u64) -> Result<u64, Failure>;
}

impl MemoryIn for Memory {
    fn load<T: 'static>(&self, context: &Context<'_, T>, offset: usize, into: &mut [u8]) -> Result<(), Failure> {
        Ok(self.read(context, offset, into).map_err(upstream::Error::new)?)
    }
    fn store<T: 'static>(&self, context: &mut Context<'_, T>, offset: usize, from: &[u8]) -> Result<(), Failure> {
        Ok(self.write(context, offset, from).map_err(upstream::Error::new)?)
    }
    fn bytes<'c, T: 'static>(&self, context: &'c Context<'_, T>) -> &'c [u8] {
        self.data(context.as_context())
    }
    fn pages<T: 'static>(&self, context: &Context<'_, T>) -> u64 {
        self.size(context)
    }
    fn grow_by<T: 'static>(&self, context: &mut Context<'_, T>, pages: u64) -> Result<u64, Failure> {
        Ok(self.grow(context, pages)?)
    }
}

/// `Global::new`. By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn new_global<T: 'static>(context: &mut Context<'_, T>, kind: Kind, mutable: bool, value: Value) -> Result<Global, Failure> {
    let (ty, mutability) = (kind.to_type()?, if mutable { Mutability::Var } else { Mutability::Const });
    let value = value.to_val(&ty)?;
    Ok(Global::new(context, upstream::GlobalType::new(ty, mutability), value)?)
}

/// The methods of `Global` with a context. By hand: trait-parameters.
pub trait GlobalIn {
    fn load<T: 'static>(&self, context: &mut Context<'_, T>) -> Value;
    fn store<T: 'static>(&self, context: &mut Context<'_, T>, value: Value) -> Result<(), Failure>;
}

impl GlobalIn for Global {
    fn load<T: 'static>(&self, context: &mut Context<'_, T>) -> Value {
        (&self.get(context)).into()
    }
    fn store<T: 'static>(&self, context: &mut Context<'_, T>, value: Value) -> Result<(), Failure> {
        let value = value.to_val(self.ty(&*context).content())?;
        Ok(self.set(context, value)?)
    }
}

/// `Table::new` for functions. By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn new_table<T: 'static>(context: &mut Context<'_, T>, minimum: u32, maximum: Option<u32>, fill: Option<Func>) -> Result<Table, Failure> {
    Ok(Table::new(context, upstream::TableType::new(RefType::FUNCREF, minimum, maximum), Ref::Func(fill))?)
}

/// The methods of `Table` with a context, for a table of functions. By hand: trait-parameters.
pub trait TableIn {
    /// Nothing if the index is too great, or what is there is null.
    fn load<T: 'static>(&self, context: &mut Context<'_, T>, index: u64) -> Option<Func>;
    fn store<T: 'static>(&self, context: &mut Context<'_, T>, index: u64, func: Option<Func>) -> Result<(), Failure>;
    fn len<T: 'static>(&self, context: &Context<'_, T>) -> u64;
    fn grow_by<T: 'static>(&self, context: &mut Context<'_, T>, count: u64, fill: Option<Func>) -> Result<u64, Failure>;
}

impl TableIn for Table {
    fn load<T: 'static>(&self, context: &mut Context<'_, T>, index: u64) -> Option<Func> {
        self.get(context, index)?.as_func()?.copied()
    }
    fn store<T: 'static>(&self, context: &mut Context<'_, T>, index: u64, func: Option<Func>) -> Result<(), Failure> {
        Ok(self.set(context, index, Ref::Func(func))?)
    }
    fn len<T: 'static>(&self, context: &Context<'_, T>) -> u64 {
        self.size(context)
    }
    fn grow_by<T: 'static>(&self, context: &mut Context<'_, T>, count: u64, fill: Option<Func>) -> Result<u64, Failure> {
        Ok(self.grow(context, count, Ref::Func(fill))?)
    }
}

/// The methods of `Func` with a context. By hand: trait-parameters.
pub trait FuncIn {
    /// `Func::call`, which makes as many results as the function's type has.
    fn invoke<T: 'static>(&self, context: &mut Context<'_, T>, params: Vec<Value>) -> Result<Vec<Value>, Failure>;
    fn signature<T: 'static>(&self, context: &Context<'_, T>) -> What;
}

impl FuncIn for Func {
    fn invoke<T: 'static>(&self, context: &mut Context<'_, T>, params: Vec<Value>) -> Result<Vec<Value>, Failure> {
        let ty = self.ty(&*context);
        let params = to_vals(&params, ty.params())?;
        let mut results = vec![Val::I32(0); ty.results().len()];
        self.call(context.as_context_mut(), &params, &mut results)?;
        Ok(results.iter().map(Value::from).collect())
    }
    fn signature<T: 'static>(&self, context: &Context<'_, T>) -> What {
        upstream::ExternType::Func(self.ty(context)).into()
    }
}
