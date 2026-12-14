// Linux measurement driver and delayed loopback fixture. Not part of either payload.
const assert = require('node:assert/strict');
const { spawn } = require('node:child_process');
const { readFileSync, statSync, readdirSync } = require('node:fs');
const { createServer } = require('node:http');
const { createInterface } = require('node:readline');
const { setTimeout: sleep } = require('node:timers/promises');
const { gzipSync } = require('node:zlib');
const { chromium } = require('playwright');
process.chdir(__dirname);
const assets = { 'index.html': 'text/html', 'app.js': 'text/javascript',
    'transport.js': 'text/javascript', 'app.wasm': 'application/wasm' };
let origin, received = 0, pending = 0, aborted = 0;
const server = createServer((req, res) => {
    // Count actual in-flight requests independently of the client task count.
    const [, dir, file] = req.url.split('/');
    res.setHeader('Cache-Control', 'no-store');
    if (dir === 'delay') {
        received++;
        pending++;
        res.setHeader('Connection', 'close');
        const timer = setTimeout(() => res.end('ok'), Number(file));
        res.on('close', () => {
            pending--;
            if (!res.writableFinished) aborted++;
            clearTimeout(timer);
        });
    } else if (['baseline', 'http'].includes(dir) && Object.hasOwn(assets, file)) {
        res.setHeader('Content-Type', assets[file]);
        res.end(readFileSync(`target/${dir}/${file}`));
    } else res.writeHead(404).end();
});

// Bound the wait even if the transport stops making progress.
async function until(test) {
    const end = performance.now() + 4000;
    while (!await test()) {
        assert(performance.now() < end, `deadline: ${test}, pending=${pending}`);
        await sleep(5);
    }
}

// Measure spawn to ready, then use the same pipe for simulated input.
async function native(dir) {
    const start = performance.now();
    const child = spawn(`target/${dir}/native`, { stdio: ['pipe', 'pipe', 'inherit'] });
    const lines = createInterface({ input: child.stdout })[Symbol.asyncIterator]();
    assert.equal((await lines.next()).value, 'ready');
    const ms = performance.now() - start;
    const proc = `/proc/${child.pid}`;
    return { ms,
        async command(...args) {
            // A blocked owner cannot acknowledge a read while I/O is pending.
            child.stdin.write(args.join(' ') + '\n');
            return (await lines.next()).value.split(' ').map(Number);
        },
        async stats() {
            // Linux reports RSS in KiB and counts the owner as a thread.
            const status = readFileSync(`${proc}/status`, 'utf8');
            return { rssKiB: +status.match(/VmRSS:\s+(\d+)/)[1],
                threads: +status.match(/Threads:\s+(\d+)/)[1], fds: readdirSync(`${proc}/fd`).length };
        },
        close: () => child.stdin.end(),
    };
}

// Measure navigation to WASM readiness, excluding browser process startup.
async function web(browser, dir) {
    const page = await browser.newPage();
    await page.goto(`${origin}/${dir}/index.html`);
    await page.waitForFunction(() => window.readyMs > 0);
    const cdp = await page.context().newCDPSession(page);
    return { ms: await page.evaluate(() => window.readyMs),
        command: (...args) => page.evaluate(args => window.command(args), args),
        async stats() {
            // Report live JS heap, not process RSS or browser network memory.
            await cdp.send('HeapProfiler.collectGarbage');
            const heap = await cdp.send('Runtime.getHeapUsage');
            return { heapKiB: Math.round(heap.usedSize / 1024), workers: page.workers().length };
        },
        close: () => page.close(),
    };
}

// Run identical lifecycle checks against both owner dispatchers.
async function lifecycle({ command, stats }) {
    const CLOSED = 0, IDLE = 1, PENDING = 2, SUCCESS = 3, TIMEOUT = 4;
    const visible = async (slot, expected) => assert.equal((await command('read', slot))[0], expected);
    const settled = async (slot, expected) => until(async () => {
        const [state, active] = await command('read', slot);
        return state === expected && !active && !pending;
    });
    const begin = async (slot, delay, timeout = 3000) => {
        // Wait for the server to see the request before cancelling it.
        assert.equal((await command('open', slot))[0], IDLE);
        const count = received;
        const [, , tag] = await command('start', slot, `${origin}/delay/${delay}`, timeout);
        await until(() => received > count);
        return tag;
    };
    const before = received, cancelled = aborted;
    const start = performance.now();
    await begin(0, 300);
    await visible(0, PENDING);
    const inputMs = performance.now() - start;
    assert(inputMs < 300);
    await settled(0, SUCCESS);
    await begin(0, 1000, 150);
    await settled(0, TIMEOUT);
    await begin(0, 100);
    await command('hide', 0);
    await settled(0, PENDING);
    await command('show', 0);
    await visible(0, SUCCESS);

    // Deliver a stale failure after a new request occupies the same slot.
    const stale = await begin(0, 1000);
    await begin(0, 120);
    await command('late', 0, stale);
    await visible(0, PENDING);
    await settled(0, SUCCESS);
    const closing = await begin(0, 1000);
    await begin(1, 150);
    assert.equal(pending, 2);
    await command('close', 0);
    await command('late', 0, closing);
    await settled(1, SUCCESS);
    await visible(0, CLOSED);
    await command('close', 1);

    const snapshots = [];
    for (let i = 1; i <= 100; i++) {
        await begin(0, 1000);
        await command('close', 0);
        await settled(0, CLOSED);
        if ([10, 50, 100].includes(i)) snapshots.push(await stats());
    }
    assert.equal(aborted - cancelled, 103);
    console.log({ inputMs, requests: received - before, aborted: aborted - cancelled, snapshots });
}

// Use the median of five fresh instances per startup and idle measurement.
async function measure(dir, launch) {
    const samples = [];
    for (let i = 0; i < 5; i++) {
        const host = await launch(dir);
        try {
            await sleep(100);
            samples.push({ ms: host.ms, ...await host.stats() });
            if (i === 4) {
                if (dir === 'http') await lifecycle(host);
                else {
                    await host.command('open', 0);
                    await host.command('start', 0, `${origin}/delay/300`, 3000);
                    await until(async () => (await host.command('read', 0))[0] === 3);
                }
            }
        } finally { await host.close(); }
    }
    const median = key => samples.map(s => s[key]).sort((a, b) => a - b)[2];
    console.log(dir, Object.fromEntries(Object.keys(samples[0]).map(k => [k, median(k)])));
}

// Gzip each served file separately. Do not include fixture or automation code.
async function main() {
    await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
    origin = `http://127.0.0.1:${server.address().port}`;
    const browser = await chromium.launch();
    try {
        console.log(process.version, browser.version());
        for (const dir of ['baseline', 'http']) {
            const gzip = Object.keys(assets).map(file => gzipSync(readFileSync(`target/${dir}/${file}`), { level: 9 }).length);
            console.log(dir, statSync(`target/${dir}/native`).size, gzip, gzip.reduce((a,b) => a+b));
            await measure(dir, native);
            await measure(dir, d => web(browser, d));
        }
    } finally { await browser.close(); }
}
const watchdog = setTimeout(() => { throw Error('trial stalled'); }, 60000);
main().finally(() => { clearTimeout(watchdog); server.close(); });
