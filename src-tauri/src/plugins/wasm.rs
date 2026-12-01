//! Runs an external plugin without WASI or direct host resources.
use crate::models::Result;
use serde_json::Value;
use std::time::{Duration, Instant};
use wasmi::{
    Caller, Config, Engine, Extern, Linker, Module, Store, StoreLimits, StoreLimitsBuilder,
};

const MINUTE_LIMIT: Duration = Duration::from_secs(120);
const MAX_REQUEST: usize = 64 * 1024;
const MAX_RESPONSE: usize = 8 * 1024 * 1024;
const MAX_REQUESTS: usize = 850;
const FUEL: u64 = 500_000_000;
const MODULE_ERROR: &str = "plugin.invalidPackage";
const RUN_ERROR: &str = "plugin.executionFailed";

type Network<'a> = &'a mut dyn FnMut(Value, Duration) -> Result<Value>;

struct Context<'a> {
    network: Option<Network<'a>>,
    response: Vec<u8>,
    limits: StoreLimits,
    deadline: Instant,
    requests: usize,
}

fn request(mut caller: Caller<'_, Context<'_>>, ptr: u32, size: u32) -> i32 {
    let size = size as usize;
    let Some(memory) = caller.get_export("memory").and_then(Extern::into_memory) else {
        return -1;
    };
    if size == 0 || size > MAX_REQUEST || caller.data().requests >= MAX_REQUESTS {
        return -1;
    }
    let deadline = caller.data().deadline;
    let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
        return -1;
    };
    let mut bytes = vec![0; size];
    if memory.read(&caller, ptr as usize, &mut bytes).is_err() {
        return -1;
    }
    let Ok(command) = serde_json::from_slice(&bytes) else {
        return -1;
    };
    let state = caller.data_mut();
    state.response.clear();
    state.requests += 1;
    let Some(send) = state.network.as_mut() else {
        return -1;
    };
    let Ok(response) = send(command, remaining) else {
        return -1;
    };
    let Ok(response) = serde_json::to_vec(&response) else {
        return -1;
    };
    if response.len() > MAX_RESPONSE {
        return -1;
    }
    state.response = response;
    state.response.len() as i32
}

fn read_response(mut caller: Caller<'_, Context<'_>>, ptr: u32, size: u32) -> i32 {
    let Some(memory) = caller.get_export("memory").and_then(Extern::into_memory) else {
        return -1;
    };
    let response = std::mem::take(&mut caller.data_mut().response);
    if response.is_empty() || response.len() != size as usize {
        return -1;
    }
    match memory.write(&mut caller, ptr as usize, &response) {
        Ok(()) => size as i32,
        Err(_) => -1,
    }
}

fn instantiate<'a>(
    bytes: &[u8],
    network: Option<Network<'a>>,
) -> Result<(Store<Context<'a>>, wasmi::Instance)> {
    let mut config = Config::default();
    config
        .allow_start_fn(false)
        .consume_fuel(true)
        .ignore_custom_sections(true);
    let engine = Engine::new(&config);
    let module = Module::new(&engine, bytes).map_err(|_| MODULE_ERROR)?;
    let mut linker = Linker::new(&engine);
    linker
        .func_wrap("anser", "request", request)
        .map_err(|_| MODULE_ERROR)?;
    linker
        .func_wrap("anser", "read_response", read_response)
        .map_err(|_| MODULE_ERROR)?;
    let mut store = Store::new(
        &engine,
        Context {
            network,
            response: Vec::new(),
            limits: StoreLimitsBuilder::new()
                .memory_size(64 * 1024 * 1024)
                .instances(1)
                .memories(1)
                .tables(1)
                .table_elements(4096)
                .build(),
            deadline: Instant::now() + MINUTE_LIMIT,
            requests: 0,
        },
    );
    store.limiter(|state| &mut state.limits);
    store.set_fuel(FUEL).map_err(|_| MODULE_ERROR)?;
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .map_err(|_| MODULE_ERROR)?;
    instance.get_memory(&store, "memory").ok_or(MODULE_ERROR)?;
    instance
        .get_typed_func::<u32, u32>(&store, "alloc")
        .map_err(|_| MODULE_ERROR)?;
    instance
        .get_typed_func::<(u32, u32), u64>(&store, "run")
        .map_err(|_| MODULE_ERROR)?;
    Ok((store, instance))
}

pub(super) fn validate(bytes: &[u8]) -> Result<()> {
    instantiate(bytes, None).map(|_| ())
}

pub(super) fn run(bytes: &[u8], input: &Value, network: Network<'_>) -> Result<Value> {
    let (mut store, instance) = instantiate(bytes, Some(network))?;
    let encoded = serde_json::to_vec(input).map_err(|_| RUN_ERROR)?;
    if encoded.len() > MAX_REQUEST {
        return Err(RUN_ERROR.into());
    }
    let alloc = instance
        .get_typed_func::<u32, u32>(&store, "alloc")
        .map_err(|_| MODULE_ERROR)?;
    let run = instance
        .get_typed_func::<(u32, u32), u64>(&store, "run")
        .map_err(|_| MODULE_ERROR)?;
    let memory = instance.get_memory(&store, "memory").ok_or(MODULE_ERROR)?;
    let length = encoded.len() as u32;
    let ptr = alloc.call(&mut store, length).map_err(|_| RUN_ERROR)?;
    memory
        .write(&mut store, ptr as usize, &encoded)
        .map_err(|_| RUN_ERROR)?;
    let result = run.call(&mut store, (ptr, length)).map_err(|_| RUN_ERROR)?;
    let size = result as u32 as usize;
    let offset = (result >> 32) as usize;
    if size == 0 || size > MAX_RESPONSE || store.data().deadline < Instant::now() {
        return Err(RUN_ERROR.into());
    }
    let mut output = vec![0; size];
    memory
        .read(&store, offset, &mut output)
        .map_err(|_| RUN_ERROR)?;
    serde_json::from_slice(&output).map_err(|_| RUN_ERROR.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    #[ignore = "set ANSER_TEST_PLUGIN_WASM to the independently built plugin artifact"]
    fn external_provider_runs_through_the_scoped_fixture_transport() {
        let bytes = std::fs::read(std::env::var_os("ANSER_TEST_PLUGIN_WASM").unwrap()).unwrap();
        validate(&bytes).unwrap();
        let mut calls = Vec::new();
        let result = run(&bytes, &json!({ "action": "syncTags", "sessionPath": "/js6/main.jsp" }),
            &mut |req, _| {
                let func = req["query"]["func"].as_str().unwrap();
                calls.push(func.to_owned());
                let body = match func {
                    "mbox:listTags" => json!({"code":"S_OK","var":[["project",{"alias":"Project"}]]}),
                    "mbox:listMessages" => json!({"code":"S_OK","var":[{"id":"fixture","subject":"Example","messageId":"<fixture@example.test>","tag":["project"]}]}),
                    _ => panic!("unexpected request"),
                };
                Ok(json!({"status":200,"contentType":"application/json","body":body.to_string()}))
            }).unwrap();
        assert_eq!(calls, ["mbox:listTags", "mbox:listMessages"]);
        assert_eq!(result["ok"]["tags"][0]["name"], "Project");
        assert_eq!(result["ok"]["messages"][0]["tagIds"][0], "project");
    }
}
