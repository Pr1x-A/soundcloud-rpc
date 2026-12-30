// Офлайн-обучение крошечной нейросети (12 -> 6 tanh -> 1 sigmoid),
// которая оценивает, является ли разделитель в названии границей
// «Исполнитель — Название». Запуск: node tools/train_title_split_nn.mjs
// Признаки и их порядок должны совпадать с host/src/title_parse.rs.

const SPACED_SEPS = [
  [' // ', 0.75, 1],
  [' - ', 1.0, 1],
  [' – ', 1.0, 1],
  [' — ', 1.0, 1],
  [' ― ', 1.0, 1],
  [' − ', 1.0, 1],
  [' | ', 0.9, 1],
  [' / ', 0.5, 1],
];
const BARE_DASHES = new Map([['–', 0.9], ['—', 0.9]]);
const LEFT_KW = ['remix', 'prod', 'mix', 'version', 'official', 'lyrics', 'премьера', 'слив', 'mashup', 'bootleg', 'edit'];
const RIGHT_KW = [...LEFT_KW, 'feat', 'slowed', 'sped', 'nightcore', 'bass boosted'];

function findCandidates(text) {
  const chars = Array.from(text);
  const cands = [];
  let i = 0;
  while (i < chars.length) {
    let m = null;
    for (const [sep, strength, spaced] of SPACED_SEPS) {
      const sc = Array.from(sep);
      if (i + sc.length <= chars.length && chars.slice(i, i + sc.length).join('') === sep) {
        m = { len: sc.length, strength, spaced };
        break;
      }
    }
    if (!m && BARE_DASHES.has(chars[i])) {
      const prev = i > 0 ? chars[i - 1] : '';
      const next = i + 1 < chars.length ? chars[i + 1] : '';
      if (prev && next && !/\s/.test(prev) && !/\s/.test(next)) {
        m = { len: 1, strength: BARE_DASHES.get(chars[i]), spaced: 0 };
      }
    }
    if (m) {
      const left = chars.slice(0, i).join('').trim();
      const right = chars.slice(i + m.len).join('').trim();
      if (left && right && Array.from(left).length <= 64 && Array.from(right).length <= 200 &&
          /\p{L}/u.test(left) && /\p{L}|\p{N}/u.test(right)) {
        cands.push({ left, right, strength: m.strength, spaced: m.spaced });
      }
      i += m.len;
    } else {
      i++;
    }
  }
  return cands;
}

function normTokens(s) {
  return s.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, ' ').trim().split(/\s+/).filter(Boolean);
}
function sim(a, b) {
  const A = new Set(normTokens(a));
  const B = new Set(normTokens(b));
  if (!A.size || !B.size) return 0;
  let hit = 0;
  for (const t of A) if (B.has(t)) hit++;
  return Math.max(hit / A.size, hit / B.size);
}

function features(c, uploader) {
  const left = c.left;
  const right = c.right;
  const leftLen = Array.from(left).length;
  const rightLen = Array.from(right).length;
  const lowerL = left.toLowerCase();
  const lowerR = right.toLowerCase();
  return [
    c.strength,
    c.spaced,
    Math.min(leftLen, 40) / 40,
    Math.min(rightLen, 80) / 80,
    findCandidates(left).length > 0 ? 1 : 0,
    findCandidates(right).length > 0 ? 1 : 0,
    (/[?!»”"'&]\s*$/.test(left) || left.includes('&')) ? 1 : 0,
    /^\s*\d{1,2}\s*[.)\]]\s*/.test(left) ? 1 : 0,
    LEFT_KW.some((k) => lowerL.includes(k)) ? 1 : 0,
    RIGHT_KW.some((k) => lowerR.includes(k)) ? 1 : 0,
    sim(left, uploader),
    sim(right, uploader),
  ];
}

// ---------- Генерация синтетического датасета ----------
let seed = 123456789;
function rnd() {
  seed = (seed + 0x6d2b79f5) | 0;
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}
const pick = (a) => a[Math.floor(rnd() * a.length)];

const ARTISTS = [
  'Где Фантом?', 'Автоспорт', 'Linkin Park', 'Тима Белорусских', 'XXXTENTACION', 'The Weeknd',
  'Скриптонит', 'MiyaGi & Andy Panda', 'Пошлая Молли', 'System of a Down', 'Каспийский Груз',
  'Нервы', 'A$AP Rocky', '21 Savage', 'Daft Punk', 'Кино', 'ЛСП', 'МУККА', 'три дня дождя',
  'Джизус', 'Zivert', 'ANIVAR', 'Imagine Dragons', 'Bones', 'Eminem', 'Soda Luv', 'Корж',
  'Arcane', 'IC3PEAK', 'FACE', 'Oxxxymiron', 'Noize MC', 'The Kid LAROI', 'Juice WRLD',
  'Billie Eilish', 'Radiohead', 'Nirvana', 'Queen', 'Metallica', 'Rammstein', 'Muse',
  'AC / DC', 'Guns N\' Roses', 'Twenty One Pilots', 'Panic! At The Disco', 'Fall Out Boy',
];
const TITLES = [
  'Старик', 'Я не буду спать', 'In the End', 'Utopia', 'Плачу на техно', 'Back in Black',
  'Smells Like Teen Spirit', 'Bohemian Rhapsody', 'Blinding Lights', 'Группа крови', 'Тает лёд',
  'Демоны', 'Птичка', 'Пахнет гарью', 'Дождь', 'Любовь', 'Ночь', 'Океан', 'Мы не одни',
  'The Emptiness Machine', 'Enjoy the Silence', 'Знаешь ли ты', 'В диапазоне', 'Кайф',
  'Люби меня', 'Небо', 'Выдыхаю', 'Тени', 'Сумасшедшая', 'Вечно молодой', 'Покажи мне любовь',
  'Мой рок-н-ролл', 'I Hate Everything About You', 'Boulevard of Broken Dreams',
  'Песня о свободе', 'Розовое вино', 'Небо славян', 'Одинокая луна', 'Космос', 'Скорость',
];
const TITLE_SUFFIXES = ['', '', '', ' (Remix)', ' (Prod. by Noxi)', ' (feat. Мия)', ' [Official Audio]', ' (Slowed)', ' (Live)', ' — Bonus Track'];
const SEPS = [
  [' - ', 45], [' – ', 13], [' — ', 12], [' | ', 10], [' // ', 5], [' / ', 5], ['—', 5], ['–', 5],
];
function pickSep() {
  const total = SEPS.reduce((s, x) => s + x[1], 0);
  let r = rnd() * total;
  for (const [s, w] of SEPS) { if ((r -= w) <= 0) return s; }
  return ' - ';
}
const UPLOADERS = [
  'жаворонок кишок', 'best music', 'SoundCloud', 'slavnaya', 'music label', 'user12345',
  'night drive', 'random uploader', 'repost channel', 'vibe', 'музыка в машину', 'audio archive',
];

const samples = [];
for (let n = 0; n < 9000; n++) {
  const artist = pick(ARTISTS);
  let title = pick(TITLES) + pick(TITLE_SUFFIXES);
  // Иногда в самом названии трека есть разделитель.
  if (rnd() < 0.15) title += pickSep() + pick(TITLES);
  // Изредка «исполнитель» — мусор с ключевым словом (Prod. by ...).
  const badArtist = rnd() < 0.04;
  const left = badArtist ? pick(['Prod. by Noxi', 'Remix', 'Official Audio']) : artist;
  const sep = pickSep();
  const fullTitle = left + sep + title;

  let uploader;
  const r = rnd();
  if (r < 0.35 || badArtist) uploader = left;
  else if (r < 0.5) uploader = left + ' ' + pick(['Official', 'Music', 'fan page', 'label']);
  else if (r < 0.6) uploader = pick(UPLOADERS);
  else uploader = pick(ARTISTS);

  const cands = findCandidates(fullTitle);
  let posIdx = -1;
  if (!badArtist) {
    posIdx = cands.findIndex((c) => c.left === left.trim());
  }
  cands.forEach((c, idx) => samples.push({ x: features(c, uploader), y: idx === posIdx ? 1 : 0 }));
}

// Перемешиваем и делим на train/val.
for (let i = samples.length - 1; i > 0; i--) {
  const j = Math.floor(rnd() * (i + 1));
  [samples[i], samples[j]] = [samples[j], samples[i]];
}
const split = Math.floor(samples.length * 0.9);
const train = samples.slice(0, split);
const val = samples.slice(split);
console.log('samples:', samples.length, 'train:', train.length, 'val:', val.length,
  'pos:', samples.filter((s) => s.y === 1).length);

// ---------- Крошечная MLP: N -> H -> 1 ----------
const N = 12;
const H = 6;
let s2 = 987654321;
function rnd2() {
  s2 = (s2 + 0x6d2b79f5) | 0;
  let t = Math.imul(s2 ^ (s2 >>> 15), 1 | s2);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}
function randn() {
  return (rnd2() + rnd2() + rnd2() + rnd2() - 2) * 0.8;
}
const W1 = Array.from({ length: H }, () => Array.from({ length: N }, () => randn() * 0.5));
const B1 = new Array(H).fill(0);
const W2 = Array.from({ length: H }, () => randn() * 0.5);
let B2 = 0;

const sigmoid = (z) => 1 / (1 + Math.exp(-z));
function forward(x) {
  const h = new Array(H);
  for (let j = 0; j < H; j++) {
    let z = B1[j];
    for (let i = 0; i < N; i++) z += W1[j][i] * x[i];
    h[j] = Math.tanh(z);
  }
  let z = B2;
  for (let j = 0; j < H; j++) z += W2[j] * h[j];
  return { h, p: sigmoid(z) };
}

// SGD с моментом.
const vW1 = W1.map((r) => r.map(() => 0));
const vB1 = new Array(H).fill(0);
const vW2 = new Array(H).fill(0);
let vB2 = 0;
const EPOCHS = 30;
const BATCH = 32;
const LR = 0.02;
const MOM = 0.9;
const trainOrder = Array.from({ length: train.length }, (_, i) => i);
for (let ep = 0; ep < EPOCHS; ep++) {
  for (let i = trainOrder.length - 1; i > 0; i--) {
    const j = Math.floor(rnd2() * (i + 1));
    [trainOrder[i], trainOrder[j]] = [trainOrder[j], trainOrder[i]];
  }
  let loss = 0;
  for (let b = 0; b < trainOrder.length; b += BATCH) {
    const end = Math.min(b + BATCH, trainOrder.length);
    const gW1 = W1.map((r) => r.map(() => 0));
    const gB1 = new Array(H).fill(0);
    const gW2 = new Array(H).fill(0);
    let gB2 = 0;
    let cnt = 0;
    for (let k = b; k < end; k++) {
      const { x, y } = train[trainOrder[k]];
      const { h, p } = forward(x);
      const d = p - y;
      loss += -(y * Math.log(p + 1e-9) + (1 - y) * Math.log(1 - p + 1e-9));
      for (let j = 0; j < H; j++) {
        gW2[j] += d * h[j];
        const dh = d * W2[j] * (1 - h[j] * h[j]);
        gB1[j] += dh;
        for (let i = 0; i < N; i++) gW1[j][i] += dh * x[i];
      }
      gB2 += d;
      cnt++;
    }
    for (let j = 0; j < H; j++) {
      const gw2 = gW2[j] / cnt;
      vW2[j] = MOM * vW2[j] + LR * gw2;
      W2[j] -= vW2[j];
      const gb1 = gB1[j] / cnt;
      vB1[j] = MOM * vB1[j] + LR * gb1;
      B1[j] -= vB1[j];
      for (let i = 0; i < N; i++) {
        const gw1 = gW1[j][i] / cnt;
        vW1[j][i] = MOM * vW1[j][i] + LR * gw1;
        W1[j][i] -= vW1[j][i];
      }
    }
    const gb2 = gB2 / cnt;
    vB2 = MOM * vB2 + LR * gb2;
    B2 -= vB2;
  }
  let correct = 0;
  for (const s of val) { if ((forward(s.x).p >= 0.5 ? 1 : 0) === s.y) correct++; }
  console.log(`epoch ${ep + 1}: train_loss=${(loss / train.length).toFixed(4)} val_acc=${(correct / val.length).toFixed(4)}`);
}

// ---------- Проверка на ручных примерах ----------
function predict(text, uploader) {
  const cands = findCandidates(text);
  let best = null;
  for (const c of cands) {
    const p = forward(features(c, uploader)).p;
    if (!best || p > best.p) best = { p, left: c.left, right: c.right };
  }
  if (best && best.p >= 0.5) return { artist: best.left, title: best.right, p: +best.p.toFixed(3) };
  return { split: false, best: best ? +best.p.toFixed(3) : null };
}
const CASES = [
  ['Где Фантом? - Старик', 'жаворонок кишок'],
  ['Я не буду спать', 'Автоспорт'],
  ['Linkin Park - In the End', 'Linkin Park'],
  ['MiyaGi & Andy Panda — Utopia', 'MiyaGi'],
  ['Artist | Title', 'some label'],
  ['AC / DC - Back in Black', 'AC/DC'],
  ['Artist - Title - Remix', 'Artist'],
  ['25 - 30', 'Someone'],
  ['Artist - Title (Prod. by Noxi)', 'Artist'],
  ['Каспийский Груз – Тает лёд', 'Каспийский Груз'],
  ['Три дня дождя - Демоны', 'три дня дождя'],
  ['The Weeknd - Blinding Lights', 'The Weeknd'],
  ['Prod. by Noxi - Some Track', 'Noxi'],
  ['Artist—Title', 'Artist'],
  ['AC / DC', 'AC/DC'],
];
for (const [t, u] of CASES) console.log(t, '|', u, '=>', JSON.stringify(predict(t, u)));

// ---------- Экспорт весов для Rust ----------
const f = (v) => Number(v).toFixed(6);
console.log('\n// --- Rust weights ---');
console.log(`const W1: [[f32; ${N}]; ${H}] = [`);
for (let j = 0; j < H; j++) console.log('    [' + W1[j].map(f).join(', ') + '],');
console.log('];');
console.log('const B1: [f32; ' + H + '] = [' + B1.map(f).join(', ') + '];');
console.log('const W2: [f32; ' + H + '] = [' + W2.map(f).join(', ') + '];');
console.log('const B2: f32 = ' + f(B2) + ';');
