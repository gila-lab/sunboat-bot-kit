//! A bot file: checking it, and asking it things.

use gila_bot::{MAX_BYTES, Meta, check_meta};
use wasmi::{Engine, Instance, Linker, Memory, Module, Store, TypedFunc};

pub struct BotFile {
    module: Module,
    pub meta: Meta,
}

/// The things a bot file must have, and what each is for.
const EXPORTS: [&str; 3] = ["memory", "gila_alloc", "gila_choose"];

impl BotFile {
    /// The same checks as on the site.
    pub fn check(bytes: &[u8]) -> Result<BotFile, String> {
        if bytes.len() > MAX_BYTES {
            return Err(format!("the file is {:.1} MB, and the limit is 8 MB.", bytes.len() as f64 / 1048576.0));
        }
        let module =
            Module::new(&Engine::default(), bytes).map_err(|e| format!("this isn't valid WebAssembly: {e}"))?;
        let imports: Vec<String> = module.imports().map(|i| format!("{}.{}", i.module(), i.name())).collect();
        if !imports.is_empty() {
            return Err(format!(
                "the bot asks for things outside the game: {}. A bot can't import anything. This usually comes from a \
                 crate that wants a clock, the system's random numbers or the browser: leave that crate out, or turn \
                 that feature of it off.",
                imports.join(", ")
            ));
        }
        for name in EXPORTS {
            if module.get_export(name).is_none() {
                return Err(format!("the file doesn't export {name}. Is the `gila_bot::export!(choose);` line there?"));
            }
        }
        let sections: Vec<&[u8]> =
            module.custom_sections().filter(|s| s.name() == "gila_bot").map(|s| s.data()).collect();
        let [section] = sections[..] else {
            return Err(format!("the file has {} bot.json files inside, and it needs 1.", sections.len()));
        };
        let json = str::from_utf8(section).map_err(|_| "bot.json isn't UTF-8 text.")?;
        let meta = check_meta(json).map_err(|problem| format!("bot.json: {problem}"))?;
        Ok(BotFile { module, meta })
    }

    pub fn start(&self) -> Result<RunningBot, String> {
        let mut store = Store::new(self.module.engine(), ());
        let instance = Linker::new(self.module.engine())
            .instantiate_and_start(&mut store, &self.module)
            .map_err(|e| format!("doesn't start: {e}"))?;
        RunningBot::new(store, instance).map_err(|e| format!("has the wrong functions: {e}"))
    }
}

/// One copy of the bot, for one seat in one game.
pub struct RunningBot {
    store: Store<()>,
    memory: Memory,
    alloc: TypedFunc<i32, i32>,
    choose: TypedFunc<(i32, i32), i32>,
}

impl RunningBot {
    fn new(store: Store<()>, instance: Instance) -> Result<RunningBot, wasmi::Error> {
        let memory = instance.get_memory(&store, "memory").ok_or(wasmi::Error::new("memory isn't a memory"))?;
        let alloc = instance.get_typed_func(&store, "gila_alloc")?;
        let choose = instance.get_typed_func(&store, "gila_choose")?;
        Ok(RunningBot { store, memory, alloc, choose })
    }

    /// Ask for a move, as the site does.
    pub fn choose(&mut self, input: &str) -> Result<u32, String> {
        let mut ask = || -> Result<i32, wasmi::Error> {
            let len = input.len() as i32;
            let at = self.alloc.call(&mut self.store, len)?;
            self.memory.write(&mut self.store, at as u32 as usize, input.as_bytes())?;
            self.choose.call(&mut self.store, (at, len))
        };
        ask().map(|action| action as u32).map_err(|e| format!("crashed ({e})."))
    }
}
