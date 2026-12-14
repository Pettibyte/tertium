/**
 * Upstream probe for basic-catalog items the Tertium compiler refuses to integrate.
 * Renders the ten web-unsupported components and exercises all fourteen catalog
 * functions against the pinned @a2ui packages. Not a Tertium pass.
 *
 * Playback media is generated in the browser at load time (no committed bulk):
 * Video records a canvas animation with MediaRecorder, AudioPlayer records an
 * oscillator, and both become small data: URLs because the upstream media URL
 * sanitizer only accepts http(s), relative, or data: sources.
 */
import { createRoot } from 'react-dom/client';
import { A2uiSurface } from '@a2ui/react';
import { MessageProcessor } from '@a2ui/web_core';
import { basicCatalog } from '@a2ui/web_core/catalogs/basic/v1';

const BASIC = 'https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json';

/** Turn a recorded blob into the data: URL the media sanitizer accepts. */
async function toDataUrl(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(blob);
  });
}

/** Pick the first codec the browser actually supports, or fail loudly. */
function supportedType(candidates: readonly string[]): string {
  for (const candidate of candidates) {
    if (MediaRecorder.isTypeSupported(candidate)) return candidate;
  }
  throw new Error(`no supported MediaRecorder type in ${candidates.join(', ')}`);
}

/** Record a ~1.2 s canvas animation to WebM so Video has real advancing frames. */
async function recordVideo(): Promise<string> {
  const canvas = document.createElement('canvas');
  canvas.width = 160;
  canvas.height = 120;
  const context = canvas.getContext('2d');
  if (!context) throw new Error('canvas 2d context unavailable');
  const type = supportedType(['video/webm;codecs=vp8', 'video/webm;codecs=vp9', 'video/webm']);
  const recorder = new MediaRecorder(canvas.captureStream(15), { mimeType: type });
  const chunks: Blob[] = [];
  recorder.ondataavailable = event => { if (event.data.size > 0) chunks.push(event.data); };
  const stopped = new Promise<void>(resolve => { recorder.onstop = () => resolve(); });
  recorder.start();
  // Draw a changing frame each animation step so the recording is not static.
  const started = performance.now();
  await new Promise<void>(resolve => {
    const tick = () => {
      const elapsed = (performance.now() - started) / 1000;
      context.fillStyle = `hsl(${(elapsed * 240) % 360} 80% 45%)`;
      context.fillRect(0, 0, canvas.width, canvas.height);
      context.fillStyle = '#ffffff';
      context.font = '20px monospace';
      context.fillText(elapsed.toFixed(2), 12, 64);
      if (elapsed < 1.2) requestAnimationFrame(tick);
      else resolve();
    };
    tick();
  });
  recorder.stop();
  await stopped;
  return toDataUrl(new Blob(chunks, { type }));
}

/** Record ~1 s of an oscillator to Opus WebM so AudioPlayer has real samples. */
async function recordAudio(): Promise<string> {
  const type = supportedType(['audio/webm;codecs=opus', 'audio/webm']);
  const audio = new AudioContext();
  await audio.resume().catch(() => {});
  const destination = audio.createMediaStreamDestination();
  const oscillator = audio.createOscillator();
  oscillator.connect(destination);
  oscillator.start();
  const recorder = new MediaRecorder(destination.stream, { mimeType: type });
  const chunks: Blob[] = [];
  recorder.ondataavailable = event => { if (event.data.size > 0) chunks.push(event.data); };
  const stopped = new Promise<void>(resolve => { recorder.onstop = () => resolve(); });
  recorder.start();
  await new Promise(resolve => setTimeout(resolve, 1000));
  recorder.stop();
  await stopped;
  oscillator.stop();
  await audio.close();
  return toDataUrl(new Blob(chunks, { type }));
}

/** One createSurface message covering every probe control and function binding. */
function buildMessages(videoUrl: string, audioUrl: string) {
  return [
    {
      version: '1.0',
      createSurface: {
        surfaceId: 'probe',
        catalogId: BASIC,
        components: [
          { id: 'root', component: 'Column', children: ['heading', 'img', 'icn', 'vid', 'aud', 'card1', 'tabs1', 'modal1', 'div1', 'slider1', 'dti', 'fstr', 'fnum', 'fcur', 'fdate', 'plur', 'plur1', 'aon', 'oor', 'ntt', 'vf1', 'vf2', 'vf3', 'openbtn'] },
          { id: 'heading', component: 'Text', text: 'Upstream probe: unsupported controls and functions' },
          { id: 'img', component: 'Image', url: 'probe.png', description: 'Probe image' },
          { id: 'icn', component: 'Icon', name: 'star' },
          { id: 'vid', component: 'Video', url: videoUrl, posterUrl: 'probe.png' },
          { id: 'aud', component: 'AudioPlayer', url: audioUrl, description: 'Probe tone' },
          { id: 'card1', component: 'Card', child: 'card_child' },
          { id: 'card_child', component: 'Text', text: 'Card child text' },
          { id: 'tabs1', component: 'Tabs', tabs: [ { title: 'Tab one', child: 'tab_a' }, { title: 'Tab two', child: 'tab_b' } ] },
          { id: 'tab_a', component: 'Text', text: 'Tab A content' },
          { id: 'tab_b', component: 'Text', text: 'Tab B content' },
          { id: 'modal1', component: 'Modal', trigger: 'modal_trigger', content: 'modal_content' },
          { id: 'modal_trigger', component: 'Button', child: 'modal_trigger_label', action: { event: { name: 'probe_event' } } },
          { id: 'modal_trigger_label', component: 'Text', text: 'Open modal' },
          { id: 'modal_content', component: 'Text', text: 'Modal content' },
          { id: 'div1', component: 'Divider' },
          { id: 'slider1', component: 'Slider', label: 'Volume', min: 0, max: 100, value: { '@path': '/volume' } },
          { id: 'dti', component: 'DateTimeInput', value: { '@path': '/when' }, enableDate: true, enableTime: true },
          { id: 'fstr', component: 'Text', text: { '@call': 'formatString', args: { value: 'Count: ${/count}' } } },
          { id: 'fnum', component: 'Text', text: { '@call': 'formatNumber', args: { value: { '@path': '/count' }, decimals: 1 } } },
          { id: 'fcur', component: 'Text', text: { '@call': 'formatCurrency', args: { value: { '@path': '/count' }, currency: 'USD' } } },
          { id: 'fdate', component: 'Text', text: { '@call': 'formatDate', args: { value: '2025-01-15T10:30:00Z', format: 'yyyy-MM-dd' } } },
          { id: 'plur', component: 'Text', text: { '@call': 'pluralize', args: { value: { '@path': '/count' }, one: 'item', other: 'items' } } },
          { id: 'plur1', component: 'Text', text: { '@call': 'pluralize', args: { value: 1, one: 'item', other: 'items' } } },
          { id: 'aon', component: 'Text', text: { '@call': 'and', args: { values: [true, true] } } },
          { id: 'oor', component: 'Text', text: { '@call': 'or', args: { values: [false, true] } } },
          { id: 'ntt', component: 'Text', text: { '@call': 'not', args: { value: false } } },
          {
            id: 'vf1', component: 'TextField', label: 'Alpha', value: { '@path': '/alpha' },
            '@checks': [
              { condition: { '@call': 'required', args: { value: { '@path': '/alpha' } } }, message: 'Alpha is required.' },
              { condition: { '@call': 'regex', args: { value: { '@path': '/alpha', }, pattern: '^[A-Z]+$' } }, message: 'Uppercase letters only.' },
            ],
          },
          {
            id: 'vf2', component: 'TextField', label: 'Digits', variant: 'number', value: { '@path': '/digits' },
            '@checks': [
              { condition: { '@call': 'numeric', args: { value: { '@path': '/digits' }, min: 0 } }, message: 'Digits must be numeric.' },
              { condition: { '@call': 'length', args: { value: { '@path': '/digits' }, min: 2, max: 4 } }, message: 'Length must be 2 to 4.' },
            ],
          },
          {
            id: 'vf3', component: 'TextField', label: 'Mail', value: { '@path': '/mail' },
            '@checks': [
              { condition: { '@call': 'email', args: { value: { '@path': '/mail' } } }, message: 'Enter a valid email.' },
            ],
          },
          { id: 'openbtn', component: 'Button', child: 'openbtn_label', action: { functionCall: { '@call': 'openUrl', args: { url: 'https://example.com/basic-catalog-probe' } } } },
          { id: 'openbtn_label', component: 'Text', text: 'Open URL' },
        ],
        dataModel: { count: 3, volume: 40, when: '2025-01-15T10:30:00Z', alpha: '', digits: '', mail: '' },
      },
    },
  ];
}

/** Surface every failure in the DOM so a broken probe cannot pass silently. */
function fail(error: unknown) {
  const note = document.createElement('p');
  note.dataset.probeError = 'true';
  note.textContent = error instanceof Error ? error.message : JSON.stringify(error);
  document.body.append(note);
}

try {
  // Both recordings take a couple of seconds; the surface renders after them.
  const [videoUrl, audioUrl] = await Promise.all([recordVideo(), recordAudio()]);
  const messages = buildMessages(videoUrl, audioUrl);
  const processor = new MessageProcessor([basicCatalog], (action) => {
    const note = document.createElement('p');
    note.dataset.probeAction = String(action.name);
    note.textContent = `action:${action.name}`;
    document.body.append(note);
  });
  const rejected = processor.processMessagesWithErrors(messages);
  if (rejected.length) fail(rejected);
  const surface = processor.getSurfaces().get('probe');
  if (!surface) throw new Error('probe surface missing');
  createRoot(document.querySelector('#app')).render(<A2uiSurface surface={surface} />);
} catch (error) {
  fail(error);
}