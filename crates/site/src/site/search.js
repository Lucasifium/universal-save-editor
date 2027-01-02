// The game search on the home page. It ranks games the way the program's own list does
// (crates/games/src/game_search.rs): change both together. Each game's data-k holds its short names, other
// names, the short words of its series, and "1" for a well-known game, separated by "|".
(function () {
  var $ = function (id) { return document.getElementById(id); };
  var box = $('q'), only = $('only'), all = $('all'), found = $('found'), note = $('note'), none = $('none');
  var openList = function () { if (location.hash === '#games') all.open = true; };
  openList();
  window.addEventListener('hashchange', openList);

  var special = { 'ø': 'o', 'ł': 'l', 'ß': 'ss', 'æ': 'ae', 'œ': 'oe', 'ı': 'i' };
  function fold(s) {
    return s.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f'’‘`´.]/g, '').normalize('NFC')
      .replace(/[øłßæœı]/g, function (c) { return special[c]; })
      .replace(/&/g, ' and ').replace(/[^\p{L}\p{N}]+/gu, ' ').trim();
  }
  var numerals = ' i ii iii iv v vi vii viii ix x xi xii xiii xiv xv xvi xvii xviii xix xx'.split(' ');
  function digits(s) {
    return s.split(' ').map(function (w) {
      if (/^[0-9]{1,5}$/.test(w)) return String(+w);
      var n = w ? numerals.indexOf(w) : 0;
      return n > 0 ? String(n) : w;
    }).join(' ');
  }
  var isNumber = function (w) { return /^[0-9]+$/.test(w); };
  var length = function (w) { return Array.from(w).length; };
  var split = function (s, by) { return s ? s.split(by) : []; };

  var games;
  function read() {
    var seen = {};
    games = [];
    document.querySelectorAll('#list li').forEach(function (li) {
      var name = li.querySelector('span').textContent, k = (li.getAttribute('data-k') || '').split('|');
      if (seen[name]) { seen[name].groups.push(li.getAttribute('data-g'), li.getAttribute('data-t')); return; }
      var title = digits(fold(name.split('(')[0])), others = split(k[1], ',').map(function (o) { return digits(fold(o)); });
      games.push(seen[name] = {
        li: li, title: title, joined: title.replace(/ /g, ''), shorts: split(k[0], ' '), others: others, series: split(k[2], ' '),
        words: split(digits(fold(name)), ' ').concat(others.join(' ').split(' ')).filter(Boolean),
        known: k[3] === '1', console: !li.querySelector('a') && li.hasAttribute('data-c'), groups: [li.getAttribute('data-g'), li.getAttribute('data-t')]
      });
    });
  }

  // How well one typed word fits a game (lower is better), or -1 when it doesn't.
  function word(g, w) {
    var has = function (x) { return g.words.indexOf(x) >= 0; }, starts = function (x) { return x.startsWith(w); };
    if (isNumber(w)) return has(w) ? 0 : g.words.some(function (x) { return x.length === 4 && starts(x); }) ? 3 : -1;
    var inSeries = function (x) { return g.series.indexOf(x) >= 0; }, long = length(w);
    if (has(w) || w.length > 1 && inSeries(w)) return 0;
    if (g.words.some(starts)) return 1;
    var m = /^([^0-9]+)([0-9]+)$/.exec(w);
    if (m && has(m[2])) {
      if (inSeries(m[1])) return 0;
      if (has(m[1])) return 1;
    }
    if (w.length > 1 && g.shorts.indexOf(w) >= 0) return 1;
    if (long > 2 && g.shorts.some(starts)) return 2;
    return long > 2 && g.words.some(function (x) { return x.includes(w); }) || long > 3 && g.joined.includes(w) ? 3 : -1;
  }
  function score(g, q) {
    var j = q.joined;
    if (g.title === q.text || g.joined === j) return 0;
    if (g.others.some(function (o) { return o === q.text || o.replace(/ /g, '') === j; })) return 1;
    if (j.length > 1 && g.shorts.some(function (s) { return s === j || s === q.raw; })) return 2;
    var sum = 0;
    for (var i = 0; i < q.words.length && sum >= 0; i++) {
      var n = word(g, q.words[i]);
      sum = n < 0 ? -1 : sum + n;
    }
    if (sum >= 0) {
      var starts = g.title.startsWith(q.text) || g.title.replace(/^the /, '').startsWith(q.text);
      return starts ? (sum ? 4 : 3) : 5 + sum;
    }
    if (length(j) > 1 && g.shorts.some(function (s) { return s.startsWith(j) || s.startsWith(q.raw); })) return 20;
    return length(j) > 3 && g.joined.includes(j) ? 21 : -1;
  }

  // Small typos: only looked for when no name fits.
  var allowed = function (w) { var n = length(w); return isNumber(w) || n < 4 ? 0 : n < 7 ? 1 : 2; };
  function typos(typed, name, most) {
    var a = Array.from(typed), whole = Array.from(name), b = whole.slice(0, a.length + most), rows = [], i, j;
    if (b.length + most < a.length || a[0] !== b[0] && a[1] !== b[1]) return -1;
    for (i = 0; i <= a.length; i++) {
      rows.push([i]);
      for (j = 1; j <= b.length; j++) {
        if (!i) { rows[0].push(j); continue; }
        var best = Math.min(rows[i - 1][j] + 1, rows[i][j - 1] + 1, rows[i - 1][j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
        if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) best = Math.min(best, rows[i - 2][j - 2] + 1);
        rows[i].push(best);
      }
    }
    var last = rows[a.length], d = whole.length > a.length + most ? Math.min.apply(null, last) : last[b.length];
    return d <= most ? d : -1;
  }
  function typoScore(g, q) {
    var sum = 0, most, numbers = function (s) { return s.replace(/[^0-9]/g, ''); };
    q.words.forEach(function (w) {
      if (sum < 0) return;
      var n = word(g, w);
      if (n >= 0) { sum += Math.min(n, 1); return; }
      most = allowed(w);
      n = -1;
      if (most) g.words.forEach(function (x) { var d = typos(w, x, most); if (d >= 0 && (n < 0 || d < n)) n = d; });
      sum = n < 0 ? -1 : sum + n * 10;
    });
    most = allowed(q.joined);
    if (most && numbers(g.joined).startsWith(numbers(q.joined))) {
      var d = typos(q.joined, g.joined, most);
      if (d >= 0 && (sum < 0 || d * 10 + 1 < sum)) sum = d * 10 + 1;
    }
    return sum;
  }
  function rank(list, by, q, keep) {
    var hits = [];
    list.forEach(function (g, at) {
      var s = by(g, q);
      if (s >= 0) hits.push([s, g.known ? 0 : 1, g.console ? 1 : 0, at, g]);
    });
    hits.sort(function (a, b) { return a[0] - b[0] || a[1] - b[1] || a[2] - b[2] || a[3] - b[3]; });
    return hits.filter(function (h) { return h[0] <= hits[0][0] + keep; }).map(function (h) { return h[4]; });
  }

  function show() {
    if (!games) read();
    var typed = box.value.trim(), folded = fold(typed), text = digits(folded), group = only.value, guessed = false;
    var hits = group ? games.filter(function (g) { return g.groups.indexOf(group) >= 0; }) : games;
    if (typed) {
      var q = { text: text, joined: text.replace(/ /g, ''), raw: folded.replace(/ /g, ''), words: split(text, ' ') }, from = hits;
      hits = text ? rank(from, score, q, 1e9) : [];
      if (text && !hits.length) {
        hits = rank(from, typoScore, q, 9);
        guessed = hits.length > 0;
      }
    }
    var list = !!(typed || group);
    found.textContent = '';
    if (list) hits.forEach(function (g) { found.appendChild(g.li.cloneNode(true)); });
    all.hidden = list;
    note.textContent = !list || !hits.length ? '' : guessed ? 'No name matches exactly. Did you mean:' : hits.length === 1 ? '1 game found' : hits.length + ' games found';
    none.style.display = hits.length ? 'none' : 'block';
  }
  box.addEventListener('input', show);
  only.addEventListener('change', show);
  // The browser may bring back what was typed when the player returns to the page.
  window.addEventListener('pageshow', function () { if (box.value || only.value) show(); });
  box.addEventListener('keydown', function (e) {
    var first = e.key === 'Enter' && box.value.trim() && found.querySelector('a');
    if (first) { e.preventDefault(); first.focus(); }
  });
})();
