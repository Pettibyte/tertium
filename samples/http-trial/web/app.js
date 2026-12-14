// Browser owner. Each transport completion posts a new task, not an inline mutation.
import { request } from './transport.js';
const { instance } = await WebAssembly.instantiateStreaming(fetch('app.wasm'));
const owner = instance.exports;
const jobs = new Map();
let active = 0;

// Match the native host protocol. The generation belongs to the Rust owner.
window.command = ([op, slot, arg, timeout]) => {
    let tag = 0;
    switch (op) {
        case 'open': case 'close':
            owner.reset(slot, op === 'close');
            jobs.get(slot)?.abort();
            jobs.delete(slot);
            break;
        case 'start': {
            tag = owner.start(slot);
            const job = new AbortController();
            jobs.set(slot, job);
            active++;
            request(arg, timeout, job).then(result => setTimeout(() => {
                if (jobs.get(slot) === job) jobs.delete(slot);
                owner.deliver(slot, tag, result);
                active--;
            }, 0));
            break;
        }
        case 'late': owner.deliver(slot, arg, 5); break;
        case 'hide': case 'show': owner.background(slot, op === 'hide'); break;
        case 'read': break;
        default: throw Error('unknown trial command');
    }
    return [owner.state(slot), active, tag];
};
window.readyMs = performance.now();
