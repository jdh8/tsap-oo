// Thin renderer over the engine.  The engine holds the whole game; JS asks
// it for one bot step at a time on a timer so each move can be followed, and
// sends the human's clicks straight through.  Every call returns the full
// snapshot and the page is rebuilt from it.
//
// The engine is the wasm in a browser and the native process in the desktop
// client (`tauri/`), behind one object: see loadEngine().

const NATIVE = '__TAURI__' in window; // the desktop client injects it

const PACE_MS = 550; // pause between bot steps, so they can be followed

// Seats are numbers in turn order.  Play runs counterclockwise, so counting
// on from you, the next player (下家) sits to your right; at a table of two
// the other player sits across.  By table size, counting on from you.
const SLOTS = {
  2: [null, 'top'],
  3: [null, 'right', 'left'],
  4: [null, 'right', 'top', 'left'],
};

let game; // every method answers a JSON string, or a promise of one: always await
let state;
let timer;
let logged = 0; // log lines already rendered

const id = (x) => document.getElementById(x);

// Settings are whatever the form in #settings holds: `{name: value}` per
// control, kept in localStorage and handed to the engine as JSON, which
// defaults anything missing or unreadable.  A new setting is one control
// there and one field of `Settings` in src/lib.rs.
const SETTINGS_KEY = 'tsap-oo-settings'; // github.io shares its storage across pages
let settings = {};
try {
  settings = JSON.parse(localStorage.getItem(SETTINGS_KEY)) ?? {};
} catch {} // no storage or junk in it: the defaults

// Whether a discard takes two taps: the first picks the card and shows what
// it leaves you waiting on, the second plays it.  The `tap` setting says so,
// or leaves it to the pointer last pressed: a finger covers a narrow card
// and cannot hover, a mouse can do both.
let touch = false;
document.addEventListener('pointerdown', (e) => (touch = e.pointerType !== 'mouse'), true);
// A phone, as style.css has it: claims go in a panel over the table, by
// the card they are for, instead of under the hand.
const PHONE = matchMedia('(max-width: 40rem), (max-height: 30rem)');
PHONE.onchange = () => state && render();

const twoTaps = () => (settings.tap ? settings.tap === 2 : touch);

function openSettings() {
  const form = id('settings').querySelector('form');
  for (const [name, value] of Object.entries(settings)) {
    const el = form.elements[name];
    if (el?.type === 'checkbox') el.checked = !!value;
    else if (el) el.value = value;
  }
  id('settings').showModal();
}

function applySettings(e) {
  // ponytail: every setting is a number; parse per control when one is not
  settings = Object.fromEntries([...new FormData(e.target)].map(([k, v]) => [k, Number(v)]));
  // An unticked box is not in the form's data.
  for (const box of e.target.querySelectorAll('[type=checkbox]')) settings[box.name] = Number(box.checked);
  try {
    localStorage.setItem(SETTINGS_KEY, JSON.stringify(settings));
  } catch {} // still applies to this visit
  // Scores under different tables do not add up; the rest is the page's own.
  const rules = ['threshold', 'base', 'flower', 'belly'];
  const table = rules.some((k) => settings[k] !== Number(state[k]));
  if (table || settings.players !== state.seats.length) newGame();
  else render();
}

// The engine's methods, named as `WebGame` exports them, with `new_game` for
// its constructor.
async function loadEngine() {
  if (NATIVE) {
    // One call at a time, in the order made: the native side has a single
    // engine thread, and a new game must not overtake a bot's step.
    let tail = Promise.resolve();
    const call = (cmd, args) => {
      const answer = tail.then(() => window.__TAURI__.core.invoke(cmd, args));
      tail = answer.catch(() => {});
      return answer;
    };
    return {
      new_game: (seed, settings) => call('new_game', { seed, settings }),
      step: () => call('step'),
      pass: () => call('pass'),
      pong: () => call('pong'),
      eat: (index) => call('eat', { index }),
      discard: (code) => call('discard', { code }),
      hint: () => call('hint'),
      next_round: () => call('next_round'),
    };
  }
  const wasm = await import('./pkg/tsap_oo_web.js');
  await wasm.default();
  let table;
  return {
    new_game: (seed, settings) => {
      table?.free();
      table = new wasm.WebGame(seed, settings);
      return table.snapshot();
    },
    step: () => table.step(),
    pass: () => table.pass(),
    pong: () => table.pong(),
    eat: (index) => table.eat(index),
    discard: (code) => table.discard(code),
    hint: () => table.hint(),
    next_round: () => table.next_round(),
  };
}

async function main() {
  game = await loadEngine();
  // A link out would leave the desktop window with no way back.
  if (NATIVE) document.querySelector('header a').remove();
  id('new').onclick = newGame;
  const toggleLog = () => {
    document.body.classList.toggle('log-hidden');
    id('logtoggle').textContent =
      document.body.classList.contains('log-hidden') ? '顯示紀錄' : '隱藏紀錄';
  };
  id('logtoggle').onclick = toggleLog;
  id('logtoggle').textContent = '顯示紀錄';
  id('help').onclick = () => id('rules').showModal();
  id('config').onclick = openSettings;
  id('settings').querySelector('form').onsubmit = applySettings;
  document.addEventListener('keydown', (e) => {
    if (e.metaKey || e.ctrlKey || document.querySelector('dialog[open]')) return;
    if (e.key === '?') id('rules').showModal();
    if (e.key === 's') openSettings();
    if (e.key === 'n') newGame();
    if (e.key === 'l') toggleLog();
    if (e.key === 'h') showHint();
  });
  newGame();
}

function newGame() {
  clearTimeout(timer);
  const fresh = game.new_game(String(Math.floor(Math.random() * 2 ** 53)), JSON.stringify(settings));
  // The log restarts with the new game's first snapshot, not before: a step
  // the old game still owes may answer first.
  show(fresh, () => {
    id('log').innerHTML = '<h2>紀錄</h2>';
    logged = 0;
  });
}

// Render a snapshot, then keep the bots moving unless it is your decision.
async function show(answer, before) {
  state = JSON.parse(await answer);
  before?.();
  render();
  clearTimeout(timer);
  if (state.phase !== 'finished' && state.actor !== state.human) {
    timer = setTimeout(() => show(game.step()), PACE_MS);
  }
}

// --- rendering ---------------------------------------------------------------

function cardEl(card, cls = '') {
  const el = document.createElement('div');
  el.className = `card ${card.color} ${cls}`.trim();
  el.textContent = card.glyph;
  el.dataset.code = card.code;
  return el;
}

function backEl() {
  const el = document.createElement('div');
  el.className = 'card back';
  return el;
}

// The 胡 in the cards you can see of a seat: its melds on the table, and the
// hand too where it shows (yours, and everyone's once the round is over).
// Yours also shows the 胡 to win.
function huEl(seat, goal) {
  const el = document.createElement('span');
  el.className = 'hu';
  el.textContent = goal ? `${seat.hu}/${goal} 胡` : `${seat.hu} 胡`;
  el.title = '看得到的牌目前的胡數';
  return el;
}

function meldEl(cards) {
  const el = document.createElement('div');
  el.className = 'meld';
  for (const c of cards) el.append(cardEl(c));
  return el;
}

function meldsEl(melds) {
  const el = document.createElement('div');
  el.className = 'melds';
  for (const m of melds) el.append(meldEl(m));
  return el;
}

function render() {
  const name = (seat) => state.seats[seat].name;
  const n = state.seats.length;
  const slot = (seat) => SLOTS[n][(seat - state.human + n) % n];
  const finished = state.phase === 'finished';

  // The threshold in force, in the help sheet.
  for (const el of document.querySelectorAll('.threshold')) el.textContent = state.threshold;
  // And the settlement in force.
  for (const el of document.querySelectorAll('.foul')) el.textContent = state.foul;
  for (const el of document.querySelectorAll('.pay')) {
    el.textContent = state.base
      ? `底 ${state.base} 加超過 ${state.threshold} 胡的部分（例如 ${state.threshold + 3} 胡付 ${state.base + 3}）`
      : '贏家的胡數';
  }
  for (const el of document.querySelectorAll('.dead')) el.textContent = state.dead;

  // Header: scores, the dealer marked.
  const scores = id('scores');
  scores.replaceChildren();
  state.scores.forEach((score, seat) => {
    const span = document.createElement('span');
    span.className = (seat === state.dealer ? 'dealer ' : '') + (seat === state.human ? 'me' : '');
    span.textContent = `${name(seat)} ${score}`;
    scores.append(span);
  });

  // Opponents, in their slots; a slot with nobody at it stays empty.
  for (const box of document.querySelectorAll('.opp')) box.replaceChildren();
  state.seats.forEach((s, seat) => {
    if (seat === state.human) return;
    const box = id(slot(seat));
    const label = document.createElement('div');
    label.className = 'name' + (state.actor === seat ? ' acting' : '');
    label.textContent = name(seat);
    if (seat === state.dealer) label.insertAdjacentHTML('beforeend', '<span class="dealer">莊</span>');
    label.append(huEl(s));
    box.append(label);
    const fan = document.createElement('div');
    fan.className = 'fan';
    if (finished && s.hand) for (const c of s.hand) fan.append(cardEl(c));
    else {
      for (let i = 0; i < s.concealed; i++) fan.append(backEl());
      fan.dataset.n = s.concealed; // a phone shows one back and this count
    }
    box.append(fan);
    if (s.exposed.length) box.append(meldsEl(s.exposed));
  });

  // The table: the card on offer, the discards, the pile.
  const offer = id('offer');
  offer.replaceChildren();
  if (state.offer) {
    const who = document.createElement('span');
    who.className = 'who';
    who.textContent = `${name(state.offer.source)}${state.offer.drawn ? '摸' : '打'}`;
    offer.append(who, cardEl(state.offer.card));
  }
  const discards = id('discards');
  discards.replaceChildren();
  for (const d of state.discards) discards.append(cardEl(d.card));
  id('pile').textContent = `可摸 ${state.pile - state.dead} 張`;

  // You.
  const me = state.seats[state.human];
  const status = id('status');
  status.className = 'status';
  if (finished) {
    status.textContent = '本局結束';
  } else if (state.actor === state.human) {
    status.classList.add('acting');
    status.textContent =
      state.phase !== 'claim' ? '請打一張牌' : state.options?.forced ? '將帥一定要吃' : '要吃碰嗎？';
  } else {
    status.textContent = `等${name(state.actor)}行動…`;
  }
  status.append(huEl(me, state.threshold));
  const exposed = id('exposed');
  exposed.replaceChildren();
  if (me.exposed.length) exposed.append(meldsEl(me.exposed));
  const hand = id('hand');
  hand.replaceChildren();
  hand.style.setProperty('--n', me.hand.length);
  const myDiscard = !finished && state.phase === 'discard' && state.actor === state.human;
  // In card order, the soldiers last.
  for (const c of me.hand) {
    const locked = state.locked.includes(c.code);
    const el = cardEl(c, locked ? 'locked' : myDiscard ? 'clickable' : '');
    if (myDiscard && !locked) {
      el.onclick = () => {
        if (!twoTaps() || el.classList.contains('picked')) return show(game.discard(c.code));
        hand.querySelector('.picked')?.classList.remove('picked');
        el.classList.add('picked');
        status.firstChild.textContent = '再點一次打出';
        picked = state.discard_waits.find((w) => w.code === c.code)?.waits ?? [];
        showWaits(picked);
      };
    }
    hand.append(el);
  }

  // Your waits (聽牌), each card that wins with the 胡 it wins at and the
  // copies you have not seen.  While you discard, a card whose discard
  // leaves you waiting is marked 聽, and pointing at it shows those waits;
  // the row keeps its room meanwhile so the buttons below stay put.
  const waits = id('waits');
  let picked = []; // the waits behind the card picked by a first tap
  const showWaits = (rows) => {
    waits.replaceChildren();
    if (!rows.length) return;
    waits.append('聽');
    for (const w of rows) {
      const item = document.createElement('div');
      item.className = w.left ? 'wait' : 'wait gone';
      const note = document.createElement('span');
      note.innerHTML = `${w.hu} 胡<br>${w.left} 張`;
      item.append(cardEl(w.card), note);
      waits.append(item);
    }
  };
  showWaits(state.waits);
  waits.classList.toggle('reserve', state.discard_waits.length > 0);
  for (const { code, waits: rows } of state.discard_waits) {
    for (const el of hand.querySelectorAll(`[data-code="${code}"]`)) {
      el.classList.add('tenpai');
      el.onmouseenter = () => showWaits(rows);
      el.onmouseleave = () => showWaits(picked);
    }
  }

  // Claim buttons: under the hand, or on a phone in the panel over the table
  // with a copy of the card on offer.
  id('actions').replaceChildren();
  const claims = id('claims');
  claims.replaceChildren();
  claims.hidden = !(state.options && PHONE.matches);
  let actions = id('actions');
  if (!claims.hidden) {
    const card = document.createElement('div');
    card.className = 'offer';
    card.append(...[...offer.childNodes].map((n) => n.cloneNode(true)));
    actions = document.createElement('div');
    actions.className = 'actions';
    claims.append(card, actions);
  }
  if (state.options) {
    // As in Tenhou, a button shows only the cards leaving your hand: the
    // meld minus the offered card.
    const offered = state.offer.card;
    const held = (meld) => {
      const rest = [...meld];
      rest.splice(rest.findIndex((c) => c.code === offered.code), 1);
      return rest;
    };
    const claim = (label, cards, onclick, key) => {
      const b = button(label, onclick, 'claim', key);
      for (const c of cards) b.append(cardEl(c));
      // Claims the rules forbid, shown so the reason is visible.
      if (!onclick) {
        b.disabled = true;
        b.title = '吃碰後會沒有牌可打（將帥不能打），所以不行';
      }
      actions.append(b);
    };
    const pair = [offered, offered];
    if (state.options.pong) claim('碰', pair, () => show(game.pong()), 'pong');
    state.options.eats.forEach((meld, i) => claim('吃', held(meld), () => show(game.eat(i)), `eat${i}`));
    if (state.options.blocked_pong) claim('碰', pair, null);
    for (const meld of state.options.blocked_eats) claim('吃', held(meld), null);
    // A drawn general must be eaten: alone (a bare 吃) or with the 士象.
    if (!state.options.forced) actions.append(button('過', () => show(game.pass()), '', 'pass'));
  }
  if (!finished && state.actor === state.human) {
    const b = button('提示', showHint);
    b.title = '電腦會怎麼做（h）';
    actions.append(b);
  }

  // The log grows by whatever happened since the last render.
  const log = id('log');
  for (; logged < state.log.length; logged++) {
    const line = document.createElement('div');
    line.textContent = state.log[logged];
    log.append(line);
  }
  log.scrollTop = log.scrollHeight;

  // The result sheet.
  const result = id('result');
  result.hidden = !finished;
  if (finished) {
    result.replaceChildren();
    const h2 = document.createElement('h2');
    const r = state.result;
    if (r.winner != null) {
      const how = r.from != null ? `${name(r.from)}${r.winning_card ? '放' : ''}` : r.winning_card ? '自摸' : '天胡';
      h2.textContent = `${name(r.winner)}胡牌，${r.hu} 胡（${how}）`;
      // As at a mahjong table: the melds on the table, then the hand with
      // the winning card by itself to its right.
      const hand = meldsEl([r.hand]);
      hand.classList.add('held');
      if (r.winning_card) hand.append(meldEl([r.winning_card]));
      result.append(h2, meldsEl(r.exposed), hand);
      // What each seat pays, where it is not simply the 胡.
      if (r.flower || r.pays !== r.hu) {
        const pay = document.createElement('div');
        pay.className = 'pays';
        if (r.flower) pay.append('點花 ', meldEl([r.flower]), ` 花胡 ${r.flower_hu}，`);
        pay.append(`每家付 ${r.pays}`);
        result.append(pay);
      }
    } else if (r.foul != null) {
      h2.textContent = `${name(r.foul)}相公：沒有牌可打，賠每家 ${r.pays} 胡`;
      result.append(h2);
    } else {
      h2.textContent = '流局';
      result.append(h2);
    }
    result.append(button('下一局', () => show(game.next_round())));
  }
}

// Ring what a bot would do here, a card in your hand or a claim button, and
// mark every move with what the bot makes of it.  The marks last until the
// next render, i.e. for this one decision.  Of several copies of the pick
// it rings the last.
async function showHint() {
  const shown = state;
  const rows = JSON.parse(await game.hint());
  // The answer may come after the decision it rates.
  if (shown !== state || !rows.length || document.querySelector('.grade')) return;
  const els = (code) => [
    ...document.querySelectorAll(
      `#hand [data-code="${code}"]:not(.locked), #actions [data-hint="${code}"], #claims [data-hint="${code}"]`,
    ),
  ];
  els(rows[0].code).at(-1)?.classList.add('hint');
  for (const { code, value, points, chance } of rows) {
    for (const el of els(code)) {
      const mark = document.createElement('span');
      mark.className = 'grade';
      // Where the bot searches, expected points, plus or minus; elsewhere, a
      // priority without a unit that orders the moves and prices nothing.
      mark.textContent = value == null ? '死' : points ? value.toFixed(2) : value;
      mark.title =
        value == null
          ? '走了這步，手牌再也湊不到胡牌要的胡數'
          : points
            ? `電腦估計走了這步，這局的期望值是 ${value.toFixed(2)} 點`
            : `電腦給這步的分數是 ${value}（只是排序用的分數，沒有單位）`;
      // The pick's chance to win, only where it was calibrated: the
      // default table, 14 cards or fewer, the hand solved whole.
      if (chance != null) {
        const percent = Math.round(chance * 100);
        mark.textContent += ` · ${percent}%`;
        mark.title += `；這局胡牌的機會約 ${percent}%`;
      }
      el.append(mark);
    }
  }
}

function button(label, onclick, cls = '', hint = '') {
  const b = document.createElement('button');
  b.className = `action ${cls}`.trim();
  if (hint) b.dataset.hint = hint;
  b.textContent = label;
  b.onclick = onclick;
  return b;
}

main();
