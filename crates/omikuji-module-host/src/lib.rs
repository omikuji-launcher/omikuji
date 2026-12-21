mod workshop;

use std::fmt::Display;
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, anyhow, bail};
use omikuji_module::folder::{Check, Entry, FileRead};
use omikuji_module::http::{Request, Response};
use omikuji_module::{API_VERSION, Call, frame};
use serde::Serialize;
use serde::de::DeserializeOwned;
use wasmtime::{
    AsContextMut, Cache, CacheConfig, Caller, Config, Engine, Error as WasmError, Extern, Instance,
    InstancePre, Linker, Memory, Module as Code, Store, StoreLimits, StoreLimitsBuilder, Trap,
    TypedFunc, WasmParams, WasmResults,
};
pub use workshop::{OnWrite, Workshop};

const TICK: Duration = Duration::from_millis(100);

pub trait Host: Send + Sync {
    fn fetch(&self, request: Request) -> Result<Response>;

    fn read_game_file(&self, read: FileRead) -> Result<Option<Vec<u8>>>;

    fn list_game_dir(&self, path: &str) -> Result<Option<Vec<Entry>>>;

    fn game_file_matches(&self, check: Check) -> Result<Option<bool>>;

    fn log(&self, message: &str);
}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub memory_bytes: usize,
    pub busy: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            memory_bytes: 256 << 20,
            busy: Duration::from_secs(30),
        }
    }
}

impl Limits {
    fn ticks(&self) -> u64 {
        (self.busy.as_millis() / TICK.as_millis()).max(1) as u64
    }
}

pub struct Runtime {
    engine: Engine,
    linker: Linker<State>,
    limits: Limits,
}

struct State {
    host: Arc<dyn Host>,
    workshop: Option<Workshop>,
    store_limits: StoreLimits,
    ticks: u64,
}

impl Runtime {
    pub fn new(limits: Limits, cache_dir: Option<&Path>) -> Result<Self> {
        let mut config = Config::new();
        config.epoch_interruption(true);
        if let Some(dir) = cache_dir {
            let mut cache = CacheConfig::new();
            cache.with_directory(dir);
            config.cache(Some(Cache::new(cache).map_err(plain)?));
        }
        let engine = Engine::new(&config).map_err(plain)?;
        let mut linker = Linker::new(&engine);
        linker
            .func_wrap("omikuji", "fetch", host_fetch)
            .map_err(plain)?
            .func_wrap("omikuji", "read_file", host_read_file)
            .map_err(plain)?
            .func_wrap("omikuji", "list_dir", host_list_dir)
            .map_err(plain)?
            .func_wrap("omikuji", "hash_matches", host_hash_matches)
            .map_err(plain)?
            .func_wrap("omikuji", "log", host_log)
            .map_err(plain)?
            .func_wrap("omikuji", "now", host_now)
            .map_err(plain)?
            .func_wrap("omikuji", "now_ms", host_now_ms)
            .map_err(plain)?
            .func_wrap("omikuji", "random", host_random)
            .map_err(plain)?
            .func_wrap("omikuji", "read_at", host_read_at)
            .map_err(plain)?
            .func_wrap("omikuji", "open_zstd", host_open_zstd)
            .map_err(plain)?
            .func_wrap("omikuji", "read_stream", host_read_stream)
            .map_err(plain)?
            .func_wrap("omikuji", "write", host_write)
            .map_err(plain)?;
        let ticking = engine.weak();
        thread::spawn(move || {
            while let Some(engine) = ticking.upgrade() {
                engine.increment_epoch();
                drop(engine);
                thread::sleep(TICK);
            }
        });
        Ok(Self {
            engine,
            linker,
            limits,
        })
    }

    pub fn load(&self, wasm: &[u8]) -> Result<Module> {
        let code = Code::new(&self.engine, wasm).map_err(plain)?;
        Ok(Module {
            ready: self.linker.instantiate_pre(&code).map_err(plain)?,
            limits: self.limits,
        })
    }
}

pub struct Module {
    ready: InstancePre<State>,
    limits: Limits,
}

impl Module {
    pub fn ask<T: DeserializeOwned>(&self, host: Arc<dyn Host>, call: &Call) -> Result<T> {
        self.run(host, call, &[], None).map(|(answer, _)| answer)
    }

    pub fn unpack(&self, host: Arc<dyn Host>, call: &Call, packed: &[u8]) -> Result<Vec<u8>> {
        self.run::<()>(host, call, packed, None)
            .map(|(_, body)| body)
    }

    pub fn build(&self, host: Arc<dyn Host>, call: &Call, workshop: Workshop) -> Result<()> {
        self.run::<()>(host, call, &[], Some(workshop)).map(|_| ())
    }

    fn run<T: DeserializeOwned>(
        &self,
        host: Arc<dyn Host>,
        call: &Call,
        body: &[u8],
        workshop: Option<Workshop>,
    ) -> Result<(T, Vec<u8>)> {
        let question = frame::encode(call, body)?;
        let ticks = self.limits.ticks();
        let state = State {
            host,
            workshop,
            store_limits: StoreLimitsBuilder::new()
                .memory_size(self.limits.memory_bytes)
                .build(),
            ticks,
        };
        let mut store = Store::new(self.ready.module().engine(), state);
        store.limiter(|s| &mut s.store_limits);
        store.set_epoch_deadline(ticks);

        let instance = self.ready.instantiate(&mut store).map_err(plain)?;
        let version = func::<(), u32>(&instance, &mut store, "api_version")?
            .call(&mut store, ())
            .map_err(plain)?;
        if version != API_VERSION {
            bail!("module speaks api {version}, this omikuji speaks {API_VERSION}");
        }
        let alloc = func::<u32, u32>(&instance, &mut store, "alloc")?;
        let answer = func::<(u32, u32), u64>(&instance, &mut store, "answer")?;
        let memory = instance
            .get_memory(&mut store, "memory")
            .context("module exports no memory")?;

        let len = u32::try_from(question.len())?;
        let ptr = alloc.call(&mut store, len).map_err(plain)?;
        memory.write(&mut store, ptr as usize, &question)?;
        let packed = answer.call(&mut store, (ptr, len)).map_err(plain)?;
        let bytes = slice(memory.data(&store), (packed >> 32) as u32, packed as u32)?;
        let (answer, body) =
            frame::decode::<Result<T, String>>(bytes).context("unreadable answer from module")?;
        Ok((answer.map_err(|e| anyhow!(e))?, body.to_vec()))
    }
}

fn func<P: WasmParams, R: WasmResults>(
    instance: &Instance,
    store: &mut Store<State>,
    name: &str,
) -> Result<TypedFunc<P, R>> {
    instance.get_typed_func(store, name).map_err(plain)
}

fn span(ptr: u32, len: u32) -> Range<usize> {
    ptr as usize..ptr as usize + len as usize
}

fn slice(memory: &[u8], ptr: u32, len: u32) -> Result<&[u8]> {
    memory
        .get(span(ptr, len))
        .context("module pointed outside its memory")
}

fn slice_mut(memory: &mut [u8], ptr: u32, len: u32) -> Result<&mut [u8]> {
    memory
        .get_mut(span(ptr, len))
        .context("module pointed outside its memory")
}

fn plain(e: WasmError) -> anyhow::Error {
    match e.downcast_ref::<Trap>() {
        Some(Trap::Interrupt) => anyhow!("module took too long"),
        _ => anyhow!("{e:#}"),
    }
}

fn refused(e: anyhow::Error) -> WasmError {
    WasmError::msg(format!("{e:#}"))
}

fn memory(caller: &mut Caller<'_, State>) -> Result<Memory> {
    caller
        .get_export("memory")
        .and_then(Extern::into_memory)
        .context("module exports no memory")
}

fn host_log(mut caller: Caller<'_, State>, ptr: u32, len: u32) -> wasmtime::Result<()> {
    let memory = memory(&mut caller).map_err(refused)?;
    let bytes = slice(memory.data(&caller), ptr, len).map_err(refused)?;
    caller.data().host.log(&String::from_utf8_lossy(bytes));
    Ok(())
}

fn since_epoch() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

fn host_now() -> u64 {
    since_epoch().as_secs()
}

fn host_now_ms() -> u64 {
    since_epoch().as_millis().try_into().unwrap_or(u64::MAX)
}

fn host_random(mut caller: Caller<'_, State>, ptr: u32, len: u32) -> wasmtime::Result<()> {
    let memory = memory(&mut caller).map_err(refused)?;
    let buffer = slice_mut(memory.data_mut(&mut caller), ptr, len).map_err(refused)?;
    getrandom::fill(buffer).map_err(|e| WasmError::msg(format!("no randomness: {e}")))
}

fn host_fetch(mut caller: Caller<'_, State>, ptr: u32, len: u32) -> wasmtime::Result<u64> {
    door(&mut caller, ptr, len, |host, sent| {
        let (mut request, body) = frame::decode::<Request>(sent)?;
        request.body = body.to_vec();
        let response = host.fetch(request);
        let body = response.as_ref().map_or(&[][..], |response| &response.body);
        reply(response.as_ref(), body)
    })
}

fn host_read_file(mut caller: Caller<'_, State>, ptr: u32, len: u32) -> wasmtime::Result<u64> {
    door(&mut caller, ptr, len, |host, sent| {
        let (read, _) = frame::decode::<FileRead>(sent)?;
        let found = host.read_game_file(read);
        let body = found.as_ref().ok().and_then(Option::as_deref);
        reply(
            found.as_ref().map(Option::is_some),
            body.unwrap_or_default(),
        )
    })
}

fn host_hash_matches(mut caller: Caller<'_, State>, ptr: u32, len: u32) -> wasmtime::Result<u64> {
    door(&mut caller, ptr, len, |host, sent| {
        let (check, _) = frame::decode::<Check>(sent)?;
        reply(host.game_file_matches(check), &[])
    })
}

fn host_list_dir(mut caller: Caller<'_, State>, ptr: u32, len: u32) -> wasmtime::Result<u64> {
    door(&mut caller, ptr, len, |host, sent| {
        reply(host.list_game_dir(str::from_utf8(sent)?), &[])
    })
}

fn door(
    caller: &mut Caller<'_, State>,
    ptr: u32,
    len: u32,
    answer: impl FnOnce(&dyn Host, &[u8]) -> Result<Vec<u8>>,
) -> wasmtime::Result<u64> {
    let memory = memory(caller).map_err(refused)?;
    let host = caller.data().host.clone();
    let reply = slice(memory.data(&caller), ptr, len)
        .and_then(|sent| answer(&*host, sent))
        .map_err(refused)?;
    hand_over(caller, &reply)
}

fn reply<T: Serialize, E: Display>(answer: Result<T, E>, body: &[u8]) -> Result<Vec<u8>> {
    frame::encode(&answer.map_err(|e| format!("{e:#}")), body)
}

fn hand_over(caller: &mut Caller<'_, State>, reply: &[u8]) -> wasmtime::Result<u64> {
    rest(caller);
    let alloc = caller
        .get_export("alloc")
        .and_then(Extern::into_func)
        .ok_or_else(|| WasmError::msg("module exports no alloc"))?
        .typed::<u32, u32>(&*caller)?;
    let len = u32::try_from(reply.len())?;
    let at = alloc.call(&mut *caller, len)?;
    memory(caller)
        .map_err(refused)?
        .write(&mut *caller, at as usize, reply)?;
    Ok(u64::from(at) << 32 | u64::from(len))
}

fn rest(caller: &mut Caller<'_, State>) {
    let ticks = caller.data().ticks;
    caller.as_context_mut().set_epoch_deadline(ticks);
}

fn in_workshop<T>(
    caller: &mut Caller<'_, State>,
    ptr: u32,
    len: u32,
    work: impl FnOnce(&mut Workshop, &mut [u8]) -> Result<T>,
) -> wasmtime::Result<T> {
    let memory = memory(caller).map_err(refused)?;
    let (bytes, state) = memory.data_and_store_mut(&mut *caller);
    let done = slice_mut(bytes, ptr, len)
        .and_then(|buf| {
            let workshop = state.workshop.as_mut().context("nothing is being built")?;
            work(workshop, buf)
        })
        .map_err(refused);
    rest(caller);
    done
}

fn host_read_at(
    mut caller: Caller<'_, State>,
    file: u32,
    offset: u64,
    ptr: u32,
    len: u32,
) -> wasmtime::Result<u32> {
    in_workshop(&mut caller, ptr, len, |shop, buf| {
        shop.read_at(file, offset, buf).map(|n| n as u32)
    })
}

fn host_open_zstd(
    mut caller: Caller<'_, State>,
    file: u32,
    offset: u64,
    len: u64,
) -> wasmtime::Result<u32> {
    in_workshop(&mut caller, 0, 0, |shop, _| {
        shop.open_zstd(file, offset, len)
    })
}

fn host_read_stream(
    mut caller: Caller<'_, State>,
    stream: u32,
    ptr: u32,
    len: u32,
) -> wasmtime::Result<u32> {
    in_workshop(&mut caller, ptr, len, |shop, buf| {
        shop.read_stream(stream, buf).map(|n| n as u32)
    })
}

fn host_write(
    mut caller: Caller<'_, State>,
    output: u32,
    ptr: u32,
    len: u32,
) -> wasmtime::Result<()> {
    in_workshop(&mut caller, ptr, len, |shop, buf| shop.write(output, buf))
}
