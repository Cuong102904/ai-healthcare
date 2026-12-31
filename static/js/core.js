let stepsChart, strainChart, sleepHistoryChart, inbodyTrendChart, currentProfile, latestDaySummary, cachedInbodyScans = [], lastOcrRaw = null;

function escHtml(s) {
  return String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
}
const CIRCUMFERENCE = 2 * Math.PI * 58;

function ringSvg(pct, color, mainText, subText) {
  const clamped = Math.max(0, Math.min(100, pct));
  const offset = CIRCUMFERENCE * (1 - clamped / 100);
  return `
    <div class="gauge-wrap">
      <svg viewBox="0 0 140 140">
        <circle class="gauge-bg" cx="70" cy="70" r="58"></circle>
        <circle class="gauge-fg" cx="70" cy="70" r="58"
          stroke="${color}"
          stroke-dasharray="${CIRCUMFERENCE.toFixed(1)}"
          stroke-dashoffset="${offset.toFixed(1)}"></circle>
      </svg>
      <div class="gauge-center">
        <div class="gauge-num" style="color:${color}">${mainText}</div>
        <div class="gauge-sub">${subText}</div>
      </div>
    </div>
  `;
}

function fmtHM(mins) {
  if (!mins || mins <= 0) return '—';
  const m = Math.round(mins);
  return `${Math.floor(m / 60)}h ${m % 60}m`;
}

function fmtClockVN(unixSec) {
  if (!unixSec) return '—';
  const d = new Date((unixSec + 7 * 3600) * 1000);
  const hh = String(d.getUTCHours()).padStart(2, '0');
  const mm = String(d.getUTCMinutes()).padStart(2, '0');
  return `${hh}:${mm}`;
}

function renderHypnogramSvg(day) {
  const segs = day.sleep_segments || [];
  const hasOverrideWindow = Boolean(day.sleep_is_override && day.sleep_bedtime && day.sleep_wakeup && day.sleep_wakeup > day.sleep_bedtime);
  if (!segs.length && !hasOverrideWindow) {
    return `<div style="color:var(--muted);font-size:0.85rem;padding:24px 0;">No sleep stage timeline recorded for ${day.date}.</div>`;
  }
  const minTs = segs.length
    ? Math.min(day.sleep_bedtime || segs[0].start_ts, segs[0].start_ts)
    : day.sleep_bedtime;
  const maxTs = segs.length
    ? Math.max(day.sleep_wakeup || segs[segs.length - 1].end_ts, segs[segs.length - 1].end_ts)
    : day.sleep_wakeup;
  const span = Math.max(1, maxTs - minTs);
  const W = 820, H = 156, padL = 58, padR = 16, padT = 14, padB = 28;
  const plotW = W - padL - padR;

  const stageMeta = {
    5: { label: 'Awake', y: padT + 6, color: '#f59e0b' },
    4: { label: 'REM', y: padT + 34, color: '#38bdf8' },
    3: { label: 'Light', y: padT + 62, color: '#6366f1' },
    2: { label: 'Deep', y: padT + 90, color: '#a855f7' },
  };

  const defs = `<defs>
    <pattern id="manualSleepHatch" width="8" height="8" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
      <rect width="8" height="8" fill="rgba(148,163,184,0.14)" />
      <line x1="0" y1="0" x2="0" y2="8" stroke="rgba(148,163,184,0.45)" stroke-width="2" />
    </pattern>
  </defs>`;

  let grid = '';
  for (const st of [5, 4, 3, 2]) {
    const m = stageMeta[st];
    grid += `<text x="${padL - 8}" y="${m.y + 14}" text-anchor="end" fill="#94a3b8" font-size="11">${m.label}</text>`;
    grid += `<line x1="${padL}" y1="${m.y + 10}" x2="${W - padR}" y2="${m.y + 10}" stroke="rgba(255,255,255,0.05)" />`;
  }

  let manualBars = '';
  const addManualSpan = (startTs, endTs) => {
    if (endTs - startTs < 300) return;
    const x = padL + ((startTs - minTs) / span) * plotW;
    const w = Math.max(4, ((endTs - startTs) / span) * plotW);
    const durMin = Math.round((endTs - startTs) / 60);
    const tip = `Manual Sleep Override (unmeasured by watch): ${fmtClockVN(startTs)}–${fmtClockVN(endTs)} (${durMin}m)`;
    manualBars += `<rect class="info-tip-svg" data-tip="${escHtml(tip)}" x="${x.toFixed(1)}" y="${padT + 6}" width="${w.toFixed(1)}" height="104" rx="4" fill="url(#manualSleepHatch)" stroke="#94a3b8" stroke-width="1.2" stroke-dasharray="4 3" style="cursor:pointer;"><title>${escHtml(tip)}</title></rect>`;
  };
  if (hasOverrideWindow) {
    if (!segs.length) {
      addManualSpan(day.sleep_bedtime, day.sleep_wakeup);
    } else {
      if (day.sleep_bedtime < segs[0].start_ts) {
        addManualSpan(day.sleep_bedtime, segs[0].start_ts);
      }
      if (day.sleep_wakeup > segs[segs.length - 1].end_ts) {
        addManualSpan(segs[segs.length - 1].end_ts, day.sleep_wakeup);
      }
    }
  }

  let bars = '';
  for (const s of segs) {
    const m = stageMeta[s.state] || stageMeta[3];
    const x = padL + ((s.start_ts - minTs) / span) * plotW;
    const w = Math.max(2, ((s.end_ts - s.start_ts) / span) * plotW);
    const durMin = Math.round((s.end_ts - s.start_ts) / 60);
    bars += `<rect class="info-tip-svg" data-tip="${m.label}: ${fmtClockVN(s.start_ts)}–${fmtClockVN(s.end_ts)} (${durMin}m)" x="${x.toFixed(1)}" y="${m.y}" width="${w.toFixed(1)}" height="20" rx="3" fill="${m.color}" opacity="0.92" style="cursor:pointer;"><title>${m.label}: ${fmtClockVN(s.start_ts)}–${fmtClockVN(s.end_ts)} (${durMin}m)</title></rect>`;
  }

  let ticks = '';
  const tickCount = 5;
  for (let i = 0; i <= tickCount; i++) {
    const ts = Math.round(minTs + (span * i) / tickCount);
    const x = padL + (plotW * i) / tickCount;
    ticks += `<text x="${x.toFixed(1)}" y="${H - 6}" text-anchor="middle" fill="#94a3b8" font-size="10">${fmtClockVN(ts)}</text>`;
  }

  return `<svg viewBox="0 0 ${W} ${H}" style="width:100%;height:auto;display:block;">${defs}${grid}${manualBars}${bars}${ticks}</svg>`;
}

function statusChipHtml(status) {
  const cls = status === 'Normal' ? 'chip-normal'
    : status === 'Late' ? 'chip-late'
    : status === 'High' ? 'chip-high'
    : 'chip-low';
  return `<span class="status-chip ${cls}">${status}</span>`;
}

function infoTip(text) {
  return `<button type="button" class="info-tip" aria-label="Metric explanation" data-tip="${escHtml(text)}">?</button>`;
}

(function initGlobalTooltip() {
  const tipEl = document.createElement('div');
  tipEl.id = 'globalTooltip';
  tipEl.className = 'global-tooltip';
  document.body.appendChild(tipEl);

  function showTip(target) {
    const text = target.getAttribute('data-tip');
    if (!text) return;
    tipEl.textContent = text;
    tipEl.classList.add('show');
    const rect = target.getBoundingClientRect();
    const tipRect = tipEl.getBoundingClientRect();
    let left = rect.left + rect.width / 2 - tipRect.width / 2;
    left = Math.max(12, Math.min(left, window.innerWidth - tipRect.width - 12));
    let top = rect.top - tipRect.height - 10;
    if (top < 12) top = rect.bottom + 10;
    tipEl.style.left = `${Math.round(left)}px`;
    tipEl.style.top = `${Math.round(top)}px`;
  }

  function hideTip() {
    tipEl.classList.remove('show');
  }

  document.addEventListener('mouseover', e => {
    const t = e.target.closest('.info-tip, .info-tip-svg');
    if (t) showTip(t);
  });
  document.addEventListener('mouseout', e => {
    if (e.target.closest('.info-tip, .info-tip-svg')) hideTip();
  });
  document.addEventListener('focusin', e => {
    const t = e.target.closest('.info-tip');
    if (t) showTip(t);
  });
  document.addEventListener('focusout', e => {
    if (e.target.closest('.info-tip')) hideTip();
  });
})();

function fmtStrainLevel(lvl) {
  if (!lvl) return 'Rest';
  return String(lvl).replace(/([a-z])([A-Z])/g, '$1 $2');
}

function fmtStepTier(tier) {
  if (!tier) return '';
  return String(tier).replace(/([a-z])([A-Z])/g, '$1 $2');
}

const VALID_TABS = ['overview', 'sleep', 'strength', 'inbody', 'labs'];
let activeMainTab = 'overview';
let inbodyLoaded = false;
let strengthLoaded = false;

function getTabFromHash() {
  const h = (window.location.hash || '').replace(/^#/, '').toLowerCase();
  return VALID_TABS.includes(h) ? h : 'overview';
}

function switchTab(tab, updateHash = true) {
  if (!VALID_TABS.includes(tab)) tab = 'overview';
  activeMainTab = tab;
  document.querySelectorAll('.tab-btn').forEach(b => {
    const isTarget = b.dataset.tab === tab;
    b.classList.toggle('active', isTarget);
    b.setAttribute('aria-selected', isTarget ? 'true' : 'false');
  });
  document.getElementById('overviewTab').style.display = tab === 'overview' ? 'block' : 'none';
  document.getElementById('sleepTab').style.display = tab === 'sleep' ? 'block' : 'none';
  document.getElementById('strengthTab').style.display = tab === 'strength' ? 'block' : 'none';
  document.getElementById('inbodyTab').style.display = tab === 'inbody' ? 'block' : 'none';
  const labsTabEl = document.getElementById('labsTab');
  if (labsTabEl) labsTabEl.style.display = tab === 'labs' ? 'block' : 'none';
  if (updateHash && window.location.hash !== '#' + tab) {
    history.replaceState(null, '', '#' + tab);
  }
  if (tab === 'sleep' && sleepHistoryChart) {
    requestAnimationFrame(() => {
      sleepHistoryChart.resize();
      sleepHistoryChart.update('none');
    });
  }
  if (tab === 'strength') {
    ensureStrengthLoaded();
  }
  if (tab === 'labs' && typeof ensureLabsLoaded === 'function') {
    ensureLabsLoaded();
  }
  if (tab === 'inbody') {
    if (!inbodyLoaded) {
      inbodyLoaded = true;
      loadInbodyScans();
      loadWorkouts();
    } else {
      renderWorkoutsList();
    }
  }
}

document.querySelectorAll('.tab-btn').forEach(btn => {
  btn.addEventListener('click', () => switchTab(btn.dataset.tab, true));
});

window.addEventListener('hashchange', () => switchTab(getTabFromHash(), false));

let cachedWorkouts = [];
let workoutAnchorDate = new Date();

async function loadDashboard(date = '') {
  const url = date ? `/api/dashboard?date=${encodeURIComponent(date)}` : '/api/dashboard';
  const res = await fetch(url);
  const data = await res.json();
  currentProfile = data.profile;

  document.getElementById('profileBtn').textContent =
    `${data.profile.age}y • ${data.profile.weight_kg}kg`;
  document.getElementById('goalPill').textContent =
    `Goal: ${data.profile.daily_step_goal.toLocaleString()}`;

  const select = document.getElementById('dateSelect');
  select.innerHTML = data.available_dates.length
    ? data.available_dates.map(d => `<option value="${d}">${d}</option>`).join('')
    : '<option value="">No dates</option>';
  if (data.selected) select.value = data.selected.date;
  syncDateCalendar(data.available_dates || [], data.selected ? data.selected.date : '');

  latestDaySummary = data.selected;
  window.__lastDash = data;
  renderMain(data.selected, data.profile, data);
  renderCharts(data.trend);
  renderSleepTab(data.selected, data.trend);
  if (cachedInbodyScans.length) renderInbodyTab(cachedInbodyScans, latestDaySummary);
}

async function refreshXiaomiStatus() {
  const res = await fetch('/api/xiaomi/status');
  const st = await res.json();
  const gate = document.getElementById('loginGate');
  const shell = document.getElementById('dashboardShell');
  const btn = document.getElementById('xiaomiBtn');
  const badge = document.getElementById('loginModeBadge');
  badge.textContent = st.imap_configured
    ? 'Auto-IMAP Configured • Local Mode'
    : 'Manual 2FA Mode • Web Release';

  if (st.connected) {
    gate.style.display = 'none';
    shell.style.display = 'block';
    btn.textContent = `Xiaomi: ${st.user_id} (${st.region})`;
    return true;
  } else {
    gate.style.display = 'flex';
    shell.style.display = 'none';
    btn.textContent = 'Connect Xiaomi';
    return false;
  }
}

document.getElementById('logoutBtn').addEventListener('click', async () => {
  await fetch('/api/xiaomi/logout', { method: 'POST' });
  await refreshXiaomiStatus();
});

function showLoginStep(step) {
  document.getElementById('gateLoginForm').style.display = step === 1 ? 'block' : 'none';
  document.getElementById('gateTwoFaForm').style.display = step === 2 ? 'block' : 'none';
  document.getElementById('gateTitle').textContent =
    step === 1 ? 'Sign in to AI-Healthcare' : 'Verify Your Identity';
  if (step === 2) {
    document.getElementById('g2faCode').focus();
  }
}

document.getElementById('gBackBtn').addEventListener('click', () => {
  document.getElementById('g2faErr').textContent = '';
  showLoginStep(1);
});

document.getElementById('gateLoginForm').addEventListener('submit', async e => {
  e.preventDefault();
  const errEl = document.getElementById('gErr');
  const btn = document.getElementById('gSubmit');
  errEl.textContent = '';
  btn.disabled = true;
  try {
    const userVal = document.getElementById('gUser').value.trim();
    const res = await fetch('/api/xiaomi/login', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        username: userVal,
        password: document.getElementById('gPass').value,
        region: document.getElementById('gRegion').value,
        captcha_code: document.getElementById('gCaptcha').value.trim() || null,
      }),
    });
    const body = await res.json();
    if (res.status === 202 && body.two_factor_required) {
      document.getElementById('gTwoFaHint').innerHTML =
        `We sent a 6-digit verification code via <b>${body.method}</b>${body.hint ? ' (' + body.hint + ')' : ' (' + userVal + ')'}. Enter it below to complete sign-in.`;
      showLoginStep(2);
    } else if (res.ok) {
      document.getElementById('gPass').value = '';
      showLoginStep(1);
      await refreshXiaomiStatus();
      await loadDashboard();
    } else {
      errEl.textContent = body.error || 'Login failed';
    }
  } finally {
    btn.disabled = false;
  }
});

document.getElementById('gateTwoFaForm').addEventListener('submit', async e => {
  e.preventDefault();
  const errEl = document.getElementById('g2faErr');
  const btn = document.getElementById('gVerify2faBtn');
  const code = document.getElementById('g2faCode').value.trim();
  if (!code) return;
  errEl.textContent = '';
  btn.disabled = true;
  try {
    const res = await fetch('/api/xiaomi/verify-2fa', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ code }),
    });
    const body = await res.json();
    if (res.ok) {
      document.getElementById('gPass').value = '';
      document.getElementById('g2faCode').value = '';
      showLoginStep(1);
      await refreshXiaomiStatus();
      await loadDashboard();
    } else {
      errEl.textContent = body.error || '2FA verification failed';
    }
  } finally {
    btn.disabled = false;
  }
});

const xDialog = document.getElementById('xiaomiDialog');
document.getElementById('xiaomiBtn').addEventListener('click', () => {
  document.getElementById('xiaomiErr').textContent = '';
  xDialog.showModal();
});
document.getElementById('closeXiaomi').addEventListener('click', () => xDialog.close());
document.getElementById('xiaomiForm').addEventListener('submit', async e => {
  e.preventDefault();
  const errEl = document.getElementById('xiaomiErr');
  const btn = document.getElementById('xiaomiSubmit');
  errEl.textContent = '';
  btn.disabled = true;
  try {
    const res = await fetch('/api/xiaomi/login', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        username: document.getElementById('xUser').value.trim(),
        password: document.getElementById('xPass').value,
        region: document.getElementById('xRegion').value,
        captcha_code: document.getElementById('xCaptcha').value.trim() || null,
      }),
    });
    const body = await res.json();
    if (res.status === 202 && body.two_factor_required) {
      document.getElementById('twoFaBox').style.display = 'block';
      document.getElementById('twoFaHint').textContent =
        `Verification code sent via ${body.method}${body.hint ? ' (' + body.hint + ')' : ''}. Enter the 6-digit code below:`;
    } else if (res.ok) {
      document.getElementById('xPass').value = '';
      document.getElementById('twoFaBox').style.display = 'none';
      xDialog.close();
      await refreshXiaomiStatus();
      document.getElementById('statusMsg').textContent = `Connected Xiaomi (${body.user_id}). Click Sync 30d.`;
    } else if (body.error === 'captcha_required') {
      errEl.innerHTML = `Captcha required: <a href="${body.captcha_url}" target="_blank" style="color:var(--cyan)">Open Captcha</a>`;
    } else {
      errEl.textContent = body.error || 'Login failed';
    }
  } finally {
    btn.disabled = false;
  }
});

document.getElementById('verify2faBtn').addEventListener('click', async () => {
  const errEl = document.getElementById('xiaomiErr');
  const code = document.getElementById('x2faCode').value.trim();
  if (!code) return;
  errEl.textContent = '';
  const res = await fetch('/api/xiaomi/verify-2fa', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ code }),
  });
  const body = await res.json();
  if (res.ok) {
    document.getElementById('xPass').value = '';
    document.getElementById('x2faCode').value = '';
    document.getElementById('twoFaBox').style.display = 'none';
    xDialog.close();
    await refreshXiaomiStatus();
    document.getElementById('statusMsg').textContent = `Connected Xiaomi (${body.user_id}). Click Sync 30d.`;
  } else {
    errEl.textContent = body.error || '2FA verification failed';
  }
});

async function runSync(days, triggerBtn) {
  const msg = document.getElementById('statusMsg');
  triggerBtn.disabled = true;
  msg.textContent = `Syncing last ${days} day(s) from Xiaomi Cloud...`;
  try {
    const res = await fetch(`/api/sync?days=${days}`, { method: 'POST' });
    const body = await res.json();
    msg.textContent = res.ok
      ? `Synced • ${new Date().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}`
      : `Sync error: ${body.error}`;
    await loadDashboard();
  } finally {
    triggerBtn.disabled = false;
  }
}

let calAvailableDates = [];
let calAvailableSet = new Set();
let calSelectedDate = '';
let calViewYear = new Date().getFullYear();
let calViewMonth = new Date().getMonth();

function selectDashboardDate(val) {
  if (!val) return;
  const select = document.getElementById('dateSelect');
  if (select) select.value = val;
  workoutAnchorDate = new Date(val + 'T12:00:00');
  if (inbodyLoaded) renderWorkoutsList();
  closeDateCalendar();
  loadDashboard(val);
}

function closeDateCalendar() {
  const pop = document.getElementById('dateCalPopover');
  const trig = document.getElementById('dateCalTrigger');
  if (pop) pop.classList.remove('open');
  if (trig) trig.setAttribute('aria-expanded', 'false');
}

function syncDateCalendar(dates, selected) {
  calAvailableDates = dates.slice();
  calAvailableSet = new Set(dates);
  calSelectedDate = selected || dates[0] || '';
  const lbl = document.getElementById('dateCalLabel');
  if (lbl) lbl.textContent = calSelectedDate || 'No dates';
  if (calSelectedDate) {
    const parts = calSelectedDate.split('-').map(Number);
    if (parts.length === 3 && parts[0] && parts[1]) {
      calViewYear = parts[0];
      calViewMonth = parts[1] - 1;
    }
  }
  const idx = calAvailableDates.indexOf(calSelectedDate);
  const prevBtn = document.getElementById('datePrevBtn');
  const nextBtn = document.getElementById('dateNextBtn');
  if (prevBtn) prevBtn.disabled = idx < 0 || idx >= calAvailableDates.length - 1;
  if (nextBtn) nextBtn.disabled = idx <= 0;
  renderDateCalendar();
}

function renderDateCalendar() {
  const grid = document.getElementById('calDaysGrid');
  const monthSel = document.getElementById('calMonthSelect');
  const yearSel = document.getElementById('calYearSelect');
  if (!grid || !monthSel || !yearSel) return;

  let minYear = calViewYear;
  let maxYear = calViewYear;
  for (const d of calAvailableDates) {
    const y = Number(d.slice(0, 4));
    if (y) {
      if (y < minYear) minYear = y;
      if (y > maxYear) maxYear = y;
    }
  }
  const startYear = Math.min(minYear - 1, calViewYear);
  const endYear = Math.max(maxYear + 1, calViewYear);
  const yearOptions = [];
  for (let y = startYear; y <= endYear; y++) {
    yearOptions.push(`<option value="${y}">${y}</option>`);
  }
  yearSel.innerHTML = yearOptions.join('');
  monthSel.value = String(calViewMonth);
  yearSel.value = String(calViewYear);

  const first = new Date(calViewYear, calViewMonth, 1);
  const startDow = (first.getDay() + 6) % 7;
  const daysInMonth = new Date(calViewYear, calViewMonth + 1, 0).getDate();
  const cells = [];
  for (let i = 0; i < startDow; i++) cells.push('<div class="date-cal-day empty"></div>');
  for (let day = 1; day <= daysInMonth; day++) {
    const iso = `${calViewYear}-${String(calViewMonth + 1).padStart(2, '0')}-${String(day).padStart(2, '0')}`;
    const has = calAvailableSet.has(iso);
    const active = iso === calSelectedDate;
    cells.push(
      `<button type="button" class="date-cal-day ${has ? 'has-data' : ''} ${active ? 'active' : ''}" ${has ? `data-iso="${iso}"` : 'disabled'}><span>${day}</span>${has ? '<span class="date-cal-dot"></span>' : ''}</button>`
    );
  }
  grid.innerHTML = cells.join('');
  grid.querySelectorAll('button[data-iso]').forEach(btn => {
    btn.addEventListener('click', () => selectDashboardDate(btn.getAttribute('data-iso')));
  });
}

document.getElementById('dateSelect').addEventListener('change', e => selectDashboardDate(e.target.value));
document.getElementById('dateCalTrigger')?.addEventListener('click', (e) => {
  e.stopPropagation();
  const pop = document.getElementById('dateCalPopover');
  const trig = document.getElementById('dateCalTrigger');
  const willOpen = !pop.classList.contains('open');
  pop.classList.toggle('open', willOpen);
  trig.setAttribute('aria-expanded', willOpen ? 'true' : 'false');
  if (willOpen) renderDateCalendar();
});
document.getElementById('datePrevBtn')?.addEventListener('click', () => {
  const idx = calAvailableDates.indexOf(calSelectedDate);
  if (idx >= 0 && idx + 1 < calAvailableDates.length) selectDashboardDate(calAvailableDates[idx + 1]);
});
document.getElementById('dateNextBtn')?.addEventListener('click', () => {
  const idx = calAvailableDates.indexOf(calSelectedDate);
  if (idx > 0) selectDashboardDate(calAvailableDates[idx - 1]);
});
document.getElementById('calMonthPrev')?.addEventListener('click', () => {
  calViewMonth -= 1;
  if (calViewMonth < 0) { calViewMonth = 11; calViewYear -= 1; }
  renderDateCalendar();
});
document.getElementById('calMonthNext')?.addEventListener('click', () => {
  calViewMonth += 1;
  if (calViewMonth > 11) { calViewMonth = 0; calViewYear += 1; }
  renderDateCalendar();
});
document.getElementById('calMonthSelect')?.addEventListener('change', (e) => {
  calViewMonth = Number(e.target.value);
  renderDateCalendar();
});
document.getElementById('calYearSelect')?.addEventListener('change', (e) => {
  calViewYear = Number(e.target.value);
  renderDateCalendar();
});
document.getElementById('calLatestBtn')?.addEventListener('click', () => {
  if (calAvailableDates.length) selectDashboardDate(calAvailableDates[0]);
});
document.addEventListener('click', (e) => {
  const wrap = document.getElementById('dateCalWrap');
  if (wrap && !wrap.contains(e.target)) closeDateCalendar();
});
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') closeDateCalendar();
});
document.getElementById('syncTodayBtn').addEventListener('click', e => runSync(1, e.currentTarget));
document.getElementById('syncBtn').addEventListener('click', e => runSync(30, e.currentTarget));

const dialog = document.getElementById('profileDialog');
document.getElementById('profileBtn').addEventListener('click', () => {
  if (!currentProfile) return;
  document.getElementById('pAge').value = currentProfile.age;
  document.getElementById('pSex').value = currentProfile.sex;
  document.getElementById('pHeight').value = currentProfile.height_cm;
  document.getElementById('pWeight').value = currentProfile.weight_kg;
  document.getElementById('pBmr').value = currentProfile.bmr_kcal;
  document.getElementById('pGoal').value = currentProfile.daily_step_goal;
  dialog.showModal();
});
document.getElementById('closeProfile').addEventListener('click', () => dialog.close());
document.getElementById('profileForm').addEventListener('submit', async e => {
  e.preventDefault();
  const payload = {
    ...currentProfile,
    age: Number(document.getElementById('pAge').value),
    sex: document.getElementById('pSex').value,
    height_cm: Number(document.getElementById('pHeight').value),
    weight_kg: Number(document.getElementById('pWeight').value),
    bmr_kcal: Number(document.getElementById('pBmr').value),
    daily_step_goal: Number(document.getElementById('pGoal').value),
  };
  await fetch('/api/profile', {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
  dialog.close();
  await loadDashboard();
});

document.addEventListener('DOMContentLoaded', async () => {
  const connected = await refreshXiaomiStatus();
  if (connected) {
    const initialDate = new URLSearchParams(window.location.search).get('date') || '';
    if (initialDate) {
      workoutAnchorDate = new Date(initialDate + 'T12:00:00');
    }
    await loadDashboard(initialDate);
    switchTab(getTabFromHash(), true);
  }
});
