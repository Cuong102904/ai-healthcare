let workoutVolumeChart = null;
let workoutCategoryChart = null;
let activeWorkoutPeriod = 'week';
let activeWorkoutSport = 'all';

function fmtWorkoutCat(c) {
  return String(c || 'workout').replace(/_/g, ' ').replace(/\b\w/g, m => m.toUpperCase());
}
function fmtWorkoutTime(ts) {
  if (!ts) return '--';
  return new Date(ts * 1000).toLocaleString('sv-SE', { timeZone: 'Asia/Ho_Chi_Minh' }).slice(0, 16);
}

function openWorkoutDetail(w) {
  const dlg = document.getElementById('workoutDetailDialog');
  const title = document.getElementById('wdTitle');
  const body = document.getElementById('wdBody');
  if (!dlg || !body) return;
  title.textContent = `${fmtWorkoutCat(w.category)} — ${fmtWorkoutTime(w.start_time)}`;
  const z = w.hr_zones_sec || {};
  const segs = [
    { k: 'Relax', v: z.relax || 0, c: '#64748b' },
    { k: 'Warm-up', v: z.warmup || 0, c: '#38bdf8' },
    { k: 'Fat Burn', v: z.fat_burn || 0, c: '#10b981' },
    { k: 'Aerobic', v: z.aerobic || 0, c: '#f59e0b' },
    { k: 'Anaerobic', v: z.anaerobic || 0, c: '#f97316' },
    { k: 'Extreme', v: z.extreme || 0, c: '#ef4444' },
  ];
  const zTotal = Math.max(1, segs.reduce((a, s) => a + s.v, 0));
  const zoneRows = segs.map(s => {
    const pct = (s.v / zTotal * 100).toFixed(1);
    const mins = (s.v / 60).toFixed(1);
    return `
      <div style="display:grid;grid-template-columns:84px 1fr 78px;align-items:center;gap:10px;margin-bottom:8px;font-size:0.82rem;">
        <span style="color:var(--muted);">${s.k}</span>
        <div style="height:8px;border-radius:4px;background:rgba(255,255,255,0.06);overflow:hidden;">
          <div style="width:${pct}%;height:100%;background:${s.c};"></div>
        </div>
        <span class="mono" style="text-align:right;">${mins}m (${Math.round(pct)}%)</span>
      </div>
    `;
  }).join('');
  const distStr = w.distance_m > 0 ? `${(w.distance_m / 1000).toFixed(2)} km` : '--';
  body.innerHTML = `
    <div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(110px,1fr));gap:10px;margin-bottom:16px;">
      <div class="mini-box"><div class="mini-label">Duration</div><div class="mini-val">${w.duration_min.toFixed(1)} min</div></div>
      <div class="mini-box"><div class="mini-label">Calories</div><div class="mini-val">${Math.round(w.calories)} kcal</div></div>
      <div class="mini-box"><div class="mini-label">Avg / Max HR</div><div class="mini-val" style="color:#38bdf8;">${w.avg_hr ? Math.round(w.avg_hr) : '--'} / ${w.max_hr ? Math.round(w.max_hr) : '--'}</div></div>
      <div class="mini-box"><div class="mini-label">Min HR</div><div class="mini-val">${w.min_hr ? Math.round(w.min_hr) : '--'} bpm</div></div>
      <div class="mini-box"><div class="mini-label">Steps</div><div class="mini-val">${(w.steps || 0).toLocaleString()}</div></div>
      <div class="mini-box"><div class="mini-label">Distance</div><div class="mini-val">${distStr}</div></div>
    </div>
    <div style="font-size:0.78rem;color:var(--muted);text-transform:uppercase;letter-spacing:0.05em;margin-bottom:10px;">Heart Rate Zone Breakdown</div>
    ${zoneRows}
  `;
  dlg.showModal();
}

function getIsoWeekBounds(refDate) {
  const d = new Date(refDate.getFullYear(), refDate.getMonth(), refDate.getDate());
  const day = (d.getDay() + 6) % 7;
  const start = new Date(d);
  start.setDate(d.getDate() - day);
  start.setHours(0, 0, 0, 0);
  const end = new Date(start);
  end.setDate(start.getDate() + 6);
  end.setHours(23, 59, 59, 999);
  return { start, end };
}

function getWorkoutPeriodRange() {
  const d = workoutAnchorDate;
  if (activeWorkoutPeriod === 'week') {
    const { start, end } = getIsoWeekBounds(d);
    const fmt = (x) => x.toLocaleDateString('en-US', { month: 'short', day: 'numeric' });
    return { startSec: Math.floor(start.getTime() / 1000), endSec: Math.floor(end.getTime() / 1000), label: `${fmt(start)} – ${fmt(end)}, ${end.getFullYear()}` };
  }
  if (activeWorkoutPeriod === 'month') {
    const start = new Date(d.getFullYear(), d.getMonth(), 1, 0, 0, 0, 0);
    const end = new Date(d.getFullYear(), d.getMonth() + 1, 0, 23, 59, 59, 999);
    return { startSec: Math.floor(start.getTime() / 1000), endSec: Math.floor(end.getTime() / 1000), label: start.toLocaleDateString('en-US', { month: 'long', year: 'numeric' }) };
  }
  if (activeWorkoutPeriod === 'year') {
    const start = new Date(d.getFullYear(), 0, 1, 0, 0, 0, 0);
    const end = new Date(d.getFullYear(), 11, 31, 23, 59, 59, 999);
    return { startSec: Math.floor(start.getTime() / 1000), endSec: Math.floor(end.getTime() / 1000), label: String(d.getFullYear()) };
  }
  return { startSec: 0, endSec: Number.MAX_SAFE_INTEGER, label: 'All Time' };
}

function renderWorkoutsList() {
  const root = document.getElementById('workoutsRoot');
  const pill = document.getElementById('workoutCountPill');
  const strip = document.getElementById('workoutSummaryStrip');
  const rangeLbl = document.getElementById('wdRangeLabel');
  const calNav = document.getElementById('workoutCalNav');
  const sportBar = document.getElementById('workoutSportFilters');
  const jumpInput = document.getElementById('wdDateJump');
  if (!root) return;

  const { startSec, endSec, label } = getWorkoutPeriodRange();
  if (rangeLbl) rangeLbl.textContent = label;
  if (calNav) calNav.style.display = activeWorkoutPeriod === 'all' ? 'none' : 'flex';
  if (jumpInput) jumpInput.value = workoutAnchorDate.toLocaleDateString('sv-SE');

  const inPeriod = cachedWorkouts.filter(w => (w.start_time || 0) >= startSec && (w.start_time || 0) <= endSec);
  if (sportBar) {
    const cats = [...new Set(cachedWorkouts.map(w => w.category || 'workout'))];
    const chips = ['all', ...cats].map(c => {
      const on = activeWorkoutSport === c;
      const lbl = c === 'all' ? 'All Sports' : fmtWorkoutCat(c);
      return `<button type="button" class="sport-chip" data-sport="${c}" style="min-height:36px;padding:4px 12px;border-radius:999px;font-size:0.76rem;cursor:pointer;background:${on ? 'rgba(6,182,212,0.18)' : 'rgba(255,255,255,0.03)'};color:${on ? '#38bdf8' : 'var(--muted)'};border:1px solid ${on ? 'rgba(6,182,212,0.45)' : 'var(--border)'};">${lbl}</button>`;
    }).join('');
    sportBar.innerHTML = chips;
    sportBar.querySelectorAll('.sport-chip').forEach(btn => {
      btn.addEventListener('click', () => {
        activeWorkoutSport = btn.getAttribute('data-sport');
        renderWorkoutsList();
      });
    });
  }

  const filtered = activeWorkoutSport === 'all' ? inPeriod : inPeriod.filter(w => (w.category || 'workout') === activeWorkoutSport);
  if (pill) pill.textContent = `${filtered.length} sessions`;
  if (strip) {
    const totalMin = filtered.reduce((a, w) => a + (w.duration_min || 0), 0);
    const totalKcal = filtered.reduce((a, w) => a + (w.calories || 0), 0);
    const hrs = filtered.map(w => w.avg_hr).filter(v => v != null && v > 0);
    const avgHr = hrs.length ? Math.round(hrs.reduce((a, b) => a + b, 0) / hrs.length) : null;
    strip.innerHTML = `
      <div class="mini-box"><div class="mini-label">Sessions</div><div class="mini-val">${filtered.length}</div></div>
      <div class="mini-box"><div class="mini-label">Total Time</div><div class="mini-val">${(totalMin / 60).toFixed(1)} h <span style="font-size:0.72rem;color:var(--muted);">(${Math.round(totalMin)}m)</span></div></div>
      <div class="mini-box"><div class="mini-label">Total Burn</div><div class="mini-val">${Math.round(totalKcal).toLocaleString()} kcal</div></div>
      <div class="mini-box"><div class="mini-label">Avg HR</div><div class="mini-val" style="color:#38bdf8;">${avgHr ? avgHr + ' bpm' : '--'}</div></div>
    `;
  }
  if (!filtered.length) {
    if (workoutVolumeChart) { workoutVolumeChart.destroy(); workoutVolumeChart = null; }
    if (workoutCategoryChart) { workoutCategoryChart.destroy(); workoutCategoryChart = null; }
    root.innerHTML = `<div style="font-size:0.84rem;color:var(--muted);padding:14px 0;">No workouts recorded in <b>${label}</b>. Use ◀ / ▶ or switch period to browse other dates.</div>`;
    return;
  }

  const catCanvas = document.getElementById('workoutCategoryChart');
  if (catCanvas && typeof Chart !== 'undefined') {
    const byCat = {};
    filtered.forEach(w => {
      const k = fmtWorkoutCat(w.category);
      byCat[k] = (byCat[k] || 0) + (w.duration_min || 0);
    });
    const cLabels = Object.keys(byCat);
    const cData = cLabels.map(k => Number(byCat[k].toFixed(1)));
    const palette = ['#06b6d4', '#10b981', '#f59e0b', '#a855f7', '#f97316', '#ef4444', '#38bdf8'];
    if (workoutCategoryChart) workoutCategoryChart.destroy();
    workoutCategoryChart = new Chart(catCanvas, {
      type: 'doughnut',
      data: {
        labels: cLabels,
        datasets: [{ data: cData, backgroundColor: cLabels.map((_, i) => palette[i % palette.length]), borderWidth: 0 }],
      },
      options: {
        responsive: true,
        maintainAspectRatio: false,
        cutout: '62%',
        plugins: {
          legend: { position: 'right', labels: { color: '#cbd5e1', font: { size: 11 }, boxWidth: 10 } },
          tooltip: { callbacks: { label: (ctx) => `${ctx.label}: ${ctx.raw} min` } },
        },
      },
    });
  }

  const volCanvas = document.getElementById('workoutVolumeChart');
  if (volCanvas && typeof Chart !== 'undefined') {
    const asc = [...filtered].reverse();
    const vLabels = asc.map(w => fmtWorkoutTime(w.start_time).slice(5, 16));
    if (workoutVolumeChart) workoutVolumeChart.destroy();
    workoutVolumeChart = new Chart(volCanvas, {
      type: 'bar',
      data: {
        labels: vLabels,
        datasets: [
          { label: 'Duration (min)', data: asc.map(w => Number((w.duration_min || 0).toFixed(1))), backgroundColor: 'rgba(6,182,212,0.75)', borderRadius: 5, yAxisID: 'y' },
          { label: 'Calories (kcal)', data: asc.map(w => Math.round(w.calories || 0)), type: 'line', borderColor: '#f59e0b', backgroundColor: '#f59e0b', tension: 0.3, pointRadius: 3, yAxisID: 'y1' },
        ],
      },
      options: {
        responsive: true,
        maintainAspectRatio: false,
        plugins: { legend: { labels: { color: '#cbd5e1', font: { size: 11 } } } },
        scales: {
          x: { grid: { display: false }, ticks: { color: '#94a3b8', font: { family: 'JetBrains Mono', size: 10 }, maxRotation: 35 } },
          y: { position: 'left', beginAtZero: true, grid: { color: 'rgba(255,255,255,0.05)' }, title: { display: true, text: 'min', color: '#38bdf8', font: { size: 10 } }, ticks: { color: '#94a3b8', font: { family: 'JetBrains Mono', size: 10 } } },
          y1: { position: 'right', beginAtZero: true, grid: { display: false }, title: { display: true, text: 'kcal', color: '#f59e0b', font: { size: 10 } }, ticks: { color: '#f59e0b', font: { family: 'JetBrains Mono', size: 10 } } },
        },
      },
    });
  }

  const buildBar = (w) => {
    const z = w.hr_zones_sec || {};
    const zTotal = Math.max(1, (z.relax||0)+(z.warmup||0)+(z.fat_burn||0)+(z.aerobic||0)+(z.anaerobic||0)+(z.extreme||0));
    const segs = [
      { k: 'Relax', v: z.relax||0, c: '#64748b' },
      { k: 'Warm-up', v: z.warmup||0, c: '#38bdf8' },
      { k: 'Fat Burn', v: z.fat_burn||0, c: '#10b981' },
      { k: 'Aerobic', v: z.aerobic||0, c: '#f59e0b' },
      { k: 'Anaerobic', v: z.anaerobic||0, c: '#f97316' },
      { k: 'Extreme', v: z.extreme||0, c: '#ef4444' },
    ];
    return segs.filter(s => s.v > 0).map(s => `<div title="${s.k}: ${Math.round(s.v/60)}m" style="width:${(s.v/zTotal*100).toFixed(1)}%;background:${s.c};height:8px;"></div>`).join('') || '<div style="width:100%;height:8px;"></div>';
  };

  const rows = filtered.map((w, idx) => {
    const hrStr = w.avg_hr ? `${Math.round(w.avg_hr)} avg / ${Math.round(w.max_hr || 0)} max` : '--';
    const strAction = w.linked_strength
      ? `<span class="pill" style="color:#10b981;border-color:rgba(16,185,129,0.4);background:rgba(16,185,129,0.1);margin-right:6px;">Strength Logged</span>`
      : `<button type="button" class="log-strength-mi-btn" data-widx="${idx}" style="min-height:40px;padding:4px 10px;font-size:0.76rem;margin-right:6px;border-color:rgba(6,182,212,0.4);color:#38bdf8;">+ Log Strength</button>`;
    return `
      <tr class="workout-row" tabindex="0" role="button" data-widx="${idx}" style="border-bottom:1px solid var(--border);cursor:pointer;">
        <td class="mono" style="padding:10px 8px;white-space:nowrap;">${fmtWorkoutTime(w.start_time)}</td>
        <td style="padding:10px 8px;font-weight:600;color:var(--text);">${fmtWorkoutCat(w.category)}</td>
        <td class="mono" style="padding:10px 8px;">${w.duration_min.toFixed(0)} min</td>
        <td class="mono" style="padding:10px 8px;color:#38bdf8;">${hrStr} <span style="color:var(--muted);font-size:0.75rem;">bpm</span></td>
        <td class="mono" style="padding:10px 8px;">${Math.round(w.calories)} kcal</td>
        <td style="padding:10px 8px;min-width:120px;"><div style="display:flex;border-radius:4px;overflow:hidden;background:rgba(255,255,255,0.06);">${buildBar(w)}</div></td>
        <td style="padding:10px 8px;text-align:right;white-space:nowrap;">${strAction}<button type="button" style="min-height:40px;padding:4px 12px;font-size:0.78rem;">View</button></td>
      </tr>
    `;
  }).join('');

  const cards = filtered.map((w, idx) => {
    const hrStr = w.avg_hr ? `${Math.round(w.avg_hr)} / ${Math.round(w.max_hr || 0)} bpm` : '--';
    const strAction = w.linked_strength
      ? `<span class="pill" style="color:#10b981;border-color:rgba(16,185,129,0.4);background:rgba(16,185,129,0.1);">Strength Logged</span>`
      : `<button type="button" class="log-strength-mi-btn" data-widx="${idx}" style="min-height:36px;padding:4px 10px;font-size:0.74rem;border-color:rgba(6,182,212,0.4);color:#38bdf8;">+ Log Strength</button>`;
    return `
      <div class="workout-row mini-box" tabindex="0" role="button" data-widx="${idx}" style="cursor:pointer;padding:12px;">
        <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:6px;gap:8px;">
          <strong style="color:var(--text);font-size:0.9rem;">${fmtWorkoutCat(w.category)}</strong>
          <span class="mono" style="font-size:0.76rem;color:var(--muted);">${fmtWorkoutTime(w.start_time)}</span>
        </div>
        <div style="display:flex;justify-content:space-between;font-size:0.8rem;margin-bottom:8px;">
          <span class="mono">${w.duration_min.toFixed(0)} min</span>
          <span class="mono" style="color:#38bdf8;">${hrStr}</span>
          <span class="mono">${Math.round(w.calories)} kcal</span>
        </div>
        <div style="display:flex;border-radius:4px;overflow:hidden;background:rgba(255,255,255,0.06);margin-bottom:8px;">${buildBar(w)}</div>
        <div style="display:flex;justify-content:flex-end;">${strAction}</div>
      </div>
    `;
  }).join('');

  root.innerHTML = `
    <div class="workout-table-desktop" style="overflow-x:auto;">
      <table style="width:100%;border-collapse:collapse;font-size:0.84rem;">
        <thead>
          <tr style="border-bottom:1px solid var(--border);color:var(--muted);text-align:left;font-size:0.74rem;text-transform:uppercase;">
            <th style="padding:8px;">Date &amp; Time</th>
            <th style="padding:8px;">Workout</th>
            <th style="padding:8px;">Duration</th>
            <th style="padding:8px;">Heart Rate</th>
            <th style="padding:8px;">Calories</th>
            <th style="padding:8px;">HR Zones</th>
            <th style="padding:8px;text-align:right;">Detail</th>
          </tr>
        </thead>
        <tbody>${rows}</tbody>
      </table>
    </div>
    <div class="workout-cards-mobile">${cards}</div>
  `;

  root.querySelectorAll('.log-strength-mi-btn').forEach(btn => {
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      const i = parseInt(btn.getAttribute('data-widx'), 10);
      if (filtered[i]) openStrengthLoggerFromMiWorkout(filtered[i]);
    });
  });

  root.querySelectorAll('.workout-row').forEach(el => {
    const trigger = () => {
      const i = parseInt(el.getAttribute('data-widx'), 10);
      if (filtered[i]) openWorkoutDetail(filtered[i]);
    };
    el.addEventListener('click', trigger);
    el.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); trigger(); } });
  });
}

(function initWorkoutControls() {
  const subBar = document.getElementById('inbodySubTabs');
  if (subBar) {
    subBar.querySelectorAll('button[data-sub]').forEach(btn => {
      btn.addEventListener('click', () => {
        const sub = btn.getAttribute('data-sub');
        document.getElementById('trainingSubView').style.display = sub === 'training' ? 'block' : 'none';
        document.getElementById('inbodySubView').style.display = sub === 'inbody' ? 'block' : 'none';
        subBar.querySelectorAll('button[data-sub]').forEach(b => {
          const on = b === btn;
          b.classList.toggle('active', on);
          b.style.background = on ? 'rgba(6,182,212,0.18)' : 'transparent';
          b.style.color = on ? '#38bdf8' : 'var(--muted)';
          b.style.borderColor = on ? 'rgba(6,182,212,0.4)' : 'transparent';
        });
        if (sub === 'inbody' && cachedInbodyScans.length) renderInbodyTab(cachedInbodyScans, latestDaySummary);
      });
    });
  }

  const bar = document.getElementById('workoutPeriodTabs');
  if (bar) {
    bar.querySelectorAll('button[data-period]').forEach(btn => {
      btn.addEventListener('click', () => {
        activeWorkoutPeriod = btn.getAttribute('data-period');
        bar.querySelectorAll('button[data-period]').forEach(b => {
          const on = b === btn;
          b.classList.toggle('active', on);
          b.style.background = on ? 'rgba(6,182,212,0.18)' : 'transparent';
          b.style.color = on ? '#38bdf8' : 'var(--muted)';
          b.style.borderColor = on ? 'rgba(6,182,212,0.4)' : 'transparent';
        });
        renderWorkoutsList();
      });
    });
  }

  const shiftPeriod = (dir) => {
    const d = new Date(workoutAnchorDate);
    if (activeWorkoutPeriod === 'week') d.setDate(d.getDate() + dir * 7);
    else if (activeWorkoutPeriod === 'month') d.setMonth(d.getMonth() + dir);
    else if (activeWorkoutPeriod === 'year') d.setFullYear(d.getFullYear() + dir);
    workoutAnchorDate = d;
    renderWorkoutsList();
  };
  const prevBtn = document.getElementById('wdPrevBtn');
  const nextBtn = document.getElementById('wdNextBtn');
  const todayBtn = document.getElementById('wdTodayBtn');
  const jumpInput = document.getElementById('wdDateJump');
  if (prevBtn) prevBtn.addEventListener('click', () => shiftPeriod(-1));
  if (nextBtn) nextBtn.addEventListener('click', () => shiftPeriod(1));
  if (todayBtn) todayBtn.addEventListener('click', () => { workoutAnchorDate = new Date(); renderWorkoutsList(); });
  if (jumpInput) jumpInput.addEventListener('change', (e) => {
    if (e.target.value) {
      workoutAnchorDate = new Date(e.target.value + 'T12:00:00');
      renderWorkoutsList();
    }
  });

  const closeBtn = document.getElementById('wdCloseBtn');
  const dlg = document.getElementById('workoutDetailDialog');
  if (closeBtn && dlg) closeBtn.addEventListener('click', () => dlg.close());
})();

async function loadWorkouts() {
  const root = document.getElementById('workoutsRoot');
  if (!root) return;
  try {
    const res = await fetch('/api/workouts');
    const data = await res.json();
    cachedWorkouts = data.workouts || [];
    renderWorkoutsList();
  } catch (e) {
    root.innerHTML = `<div style="color:#ef4444;font-size:0.82rem;">Failed to load workouts: ${e.message}</div>`;
  }
}

async function loadInbodyScans() {
  const res = await fetch('/api/inbody');
  const data = await res.json();
  cachedInbodyScans = data.scans || [];
  renderInbodyTab(cachedInbodyScans, latestDaySummary);
}

function renderInbodyTab(scans, day) {
  const root = document.getElementById('inbodyRoot');
  if (!scans.length) {
    root.innerHTML = `<div class="card"><div style="color:var(--muted);font-size:0.86rem;">No InBody 570 scans saved yet. Upload a sheet above or use Manual Entry to unlock unified Cunningham BMR, ECW recovery, and training recommendations.</div></div>`;
    return;
  }
  const s = scans[0];
  const fullDays = (window.__lastDash?.trend || []).filter(d => !d.is_partial_day && (d.active_kcal || 0) > 0);
  const activeKcal = fullDays.length
    ? Math.round(fullDays.reduce((acc, d) => acc + d.active_kcal, 0) / fullDays.length)
    : (day ? Math.round(day.active_kcal || 0) : 0);
  const partialTag = fullDays.length
    ? ` (${fullDays.length}d full-day avg)`
    : (day && day.is_partial_day ? ' (partial day)' : '');
  const unifiedTdee = Math.round((s.bmr_kcal + activeKcal) / 0.90);
  const trainingDays = fullDays.filter(d => (d.strain_score || 0) >= 40);
  const restDays = fullDays.filter(d => (d.strain_score || 0) < 40);
  const sessionsPerWeek = fullDays.length ? (trainingDays.length / fullDays.length) * 7 : 0;
  const neatBaseline = restDays.length >= 2
    ? Math.round(restDays.reduce((acc, d) => acc + d.active_kcal, 0) / restDays.length)
    : Math.round(activeKcal * 0.45);
  const estEee = Math.max(0, activeKcal - neatBaseline);
  const eaFloor = s.ffm_kg ? Math.round(30 * s.ffm_kg + estEee) : Math.round(s.bmr_kcal);
  const safeCutFloor = Math.max(Math.round(s.bmr_kcal), eaFloor);
  const defaultGoal = (s.fat_control_kg || 0) < -0.5 && (s.muscle_control_kg || 0) >= -0.2
    ? 'recomp'
    : (s.muscle_control_kg || 0) > 0.5 ? 'bulk' : 'maintenance';
  const selectedGoal = localStorage.getItem('aih_training_goal') || defaultGoal;
  const cutTarget = Math.max(safeCutFloor, Math.max(unifiedTdee - 500, Math.round(unifiedTdee * 0.86)));
  const recompTarget = Math.max(safeCutFloor, Math.round(unifiedTdee * 0.94));
  const bulkTarget = Math.round(unifiedTdee * 1.07);
  const ecwStatus = !s.ecw_ratio ? 'N/A' : s.ecw_ratio <= 0.390 && s.ecw_ratio >= 0.360 ? 'Normal' : s.ecw_ratio > 0.390 ? 'High (Inflammation/Fatigue)' : 'Low (<0.360)';
  const leanPbfLimit = currentProfile && currentProfile.sex === 'female' ? 28 : 20;
  const bodyClass = (s.bmi >= 25 && s.pbf_pct < leanPbfLimit && (s.smi || 0) >= 8.0)
    ? 'Muscular / Athletic (BMI overstates fat)'
    : s.pbf_pct < leanPbfLimit ? 'Healthy / Lean' : 'Fat Loss Priority';

  const seg = s.segmental_lean || {};
  const armDiff = (seg.right_arm_kg && seg.left_arm_kg) ? Math.abs(seg.right_arm_kg - seg.left_arm_kg) / Math.max(seg.right_arm_kg, seg.left_arm_kg) * 100 : null;
  const legDiff = (seg.right_leg_kg && seg.left_leg_kg) ? Math.abs(seg.right_leg_kg - seg.left_leg_kg) / Math.max(seg.right_leg_kg, seg.left_leg_kg) * 100 : null;

  const goalConfig = {
    cut: {
      label: 'Lean Cut',
      kcal: cutTarget,
      delta: `−14% • Floor ≥ ${safeCutFloor}`,
      protein: Math.round(s.ffm_kg ? s.ffm_kg * 2.5 : s.weight_kg * 2.2),
      protSub: s.ffm_kg ? '2.5 g/kg FFM' : '2.2 g/kg BW',
      color: 'var(--amber)',
    },
    recomp: {
      label: 'Recomp',
      kcal: recompTarget,
      delta: `−6% vs ${unifiedTdee} TDEE`,
      protein: Math.round(s.weight_kg * 2.2),
      protSub: '2.2 g/kg BW',
      color: 'var(--cyan)',
    },
    maintenance: {
      label: 'Maintain',
      kcal: unifiedTdee,
      delta: '100% TDEE',
      protein: Math.round(s.weight_kg * 1.9),
      protSub: '1.9 g/kg BW',
      color: 'var(--text)',
    },
    bulk: {
      label: 'Lean Bulk',
      kcal: bulkTarget,
      delta: `+7% vs ${unifiedTdee} TDEE`,
      protein: Math.round(s.weight_kg * 2.0),
      protSub: '2.0 g/kg BW',
      color: 'var(--green)',
    },
  };
  const activeGoal = goalConfig[selectedGoal] || goalConfig.recomp;
  const statusRows = [];
  if (armDiff !== null) {
    const ok = armDiff < 5;
    statusRows.push({
      title: 'Upper Symmetry',
      detail: `RA ${seg.right_arm_kg} vs LA ${seg.left_arm_kg} kg`,
      badge: `${armDiff.toFixed(1)}% • ${ok ? 'Balanced' : 'Unilateral work'}`,
      color: ok ? 'var(--green)' : 'var(--amber)',
    });
  }
  if (legDiff !== null) {
    const ok = legDiff < 5;
    statusRows.push({
      title: 'Lower Symmetry',
      detail: `RL ${seg.right_leg_kg} vs LL ${seg.left_leg_kg} kg`,
      badge: `${legDiff.toFixed(1)}% • ${ok ? 'Balanced' : 'Single-leg work'}`,
      color: ok ? 'var(--green)' : 'var(--amber)',
    });
  }
  if (s.ecw_ratio) {
    const high = s.ecw_ratio > 0.390;
    const low = s.ecw_ratio < 0.360;
    statusRows.push({
      title: 'ECW Hydration',
      detail: high ? 'Elevated (>0.390) — prioritize deload & electrolytes' : low ? 'Below 0.360 — monitor hydration & sodium' : 'Optimal cellular hydration (0.360–0.390)',
      badge: `${s.ecw_ratio.toFixed(3)} • ${high ? 'Elevated' : low ? 'Low' : 'Optimal'}`,
      color: high ? 'var(--red)' : low ? 'var(--amber)' : 'var(--green)',
    });
  }

  const historyRows = scans.map((row, idx) => {
    const prev = scans[idx + 1];
    const wDelta = prev ? (row.weight_kg - prev.weight_kg).toFixed(1) : null;
    const smmDelta = prev ? (row.smm_kg - prev.smm_kg).toFixed(1) : null;
    const pbfDelta = prev ? (row.pbf_pct - prev.pbf_pct).toFixed(1) : null;
    const fmtD = v => v === null ? '' : ` <small style="color:${Number(v) >= 0 ? 'var(--cyan)' : 'var(--green)'}">(${Number(v) > 0 ? '+' : ''}${v})</small>`;
    return `
    <tr style="border-bottom:1px solid rgba(255,255,255,0.06);">
      <td style="padding:8px 6px;">${escHtml(row.test_date.replace('T', ' '))}</td>
      <td style="padding:8px 6px;text-align:right;">${row.weight_kg} kg${fmtD(wDelta)}</td>
      <td style="padding:8px 6px;text-align:right;">${row.smm_kg} kg${fmtD(smmDelta)}</td>
      <td style="padding:8px 6px;text-align:right;">${row.pbf_pct}%${fmtD(pbfDelta)}</td>
      <td style="padding:8px 6px;text-align:right;">${Math.round(row.bmr_kcal)}</td>
      <td style="padding:8px 6px;text-align:right;">${row.ecw_ratio ? row.ecw_ratio.toFixed(3) : '—'}</td>
      <td style="padding:8px 6px;text-align:right;">${row.inbody_score ?? '—'}</td>
      <td style="padding:8px 6px;text-align:right;white-space:nowrap;">
        <button type="button" class="link-btn" onclick="viewInbodyScan('${escHtml(row.test_date)}')" style="margin-right:10px;">View</button>
        <button type="button" class="link-btn" onclick="editInbodyScan('${escHtml(row.test_date)}')">Edit</button>
      </td>
    </tr>`;
  }).join('');

  const sf = s.segmental_fat || {};
  const segFatHtml = (sf.trunk_kg || sf.right_arm_kg || sf.right_leg_kg) ? `
    <section class="card" style="margin-bottom:18px;">
      <div class="card-kicker">
        <span>Segmental Fat Analysis (kg &amp; % of normal) <button type="button" class="info-tip" aria-label="Metric explanation" data-tip="Shows how body fat is distributed across your arms, trunk, and legs. 100% is the standard reference for your height; values above 120% (highlighted in amber) indicate excess fat stored in that region.">?</button></span>
        <span class="pill">Total Fat ${s.body_fat_mass_kg} kg (${s.pbf_pct}%)</span>
      </div>
      <div class="sleep-kpi-grid seg-fat-grid">
        <div><div style="color:var(--muted);font-size:0.76rem;">Right Arm</div><strong>${sf.right_arm_kg ?? '—'} kg</strong><div style="font-size:0.78rem;color:var(--cyan);">${sf.right_arm_pct ? sf.right_arm_pct + '%' : '—'}</div></div>
        <div><div style="color:var(--muted);font-size:0.76rem;">Left Arm</div><strong>${sf.left_arm_kg ?? '—'} kg</strong><div style="font-size:0.78rem;color:var(--cyan);">${sf.left_arm_pct ? sf.left_arm_pct + '%' : '—'}</div></div>
        <div><div style="color:var(--muted);font-size:0.76rem;">Trunk</div><strong style="color:${(sf.trunk_pct || 0) > 120 ? 'var(--amber)' : 'var(--text)'};">${sf.trunk_kg ?? '—'} kg</strong><div style="font-size:0.78rem;color:${(sf.trunk_pct || 0) > 120 ? 'var(--amber)' : 'var(--cyan)'};">${sf.trunk_pct ? sf.trunk_pct + '%' : '—'}</div></div>
        <div><div style="color:var(--muted);font-size:0.76rem;">Right Leg</div><strong>${sf.right_leg_kg ?? '—'} kg</strong><div style="font-size:0.78rem;color:var(--cyan);">${sf.right_leg_pct ? sf.right_leg_pct + '%' : '—'}</div></div>
        <div><div style="color:var(--muted);font-size:0.76rem;">Left Leg</div><strong>${sf.left_leg_kg ?? '—'} kg</strong><div style="font-size:0.78rem;color:var(--cyan);">${sf.left_leg_pct ? sf.left_leg_pct + '%' : '—'}</div></div>
      </div>
    </section>
  ` : '';

  root.innerHTML = `
    <section class="sleep-kpi-grid">
      <div class="card">
        <div class="card-kicker"><span>InBody Score <button type="button" class="info-tip" aria-label="Metric explanation" data-tip="Overall body composition score from InBody 570 based on muscle mass and body fat balance. 70–79 is average, 80–89 is athletic/strong, and 90+ is very muscular.">?</button></span><button type="button" class="link-btn" onclick="viewInbodyScan('${escHtml(s.test_date)}')">Full Report →</button></div>
        <div class="metric-big" style="color:var(--cyan);">${s.inbody_score ?? '—'}<span style="font-size:1rem;color:var(--muted);">/100</span></div>
        <div class="metric-sub">${escHtml(bodyClass)}</div>
      </div>
      <div class="card">
        <div class="card-kicker"><span>Daily Burn (TDEE) <button type="button" class="info-tip" aria-label="Metric explanation" data-tip="Total Daily Energy Expenditure = InBody Basal Metabolic Rate (calories burned at rest from your lean mass) + active calories tracked by your Xiaomi watch.">?</button></span><span class="pill">BMR + Active</span></div>
        <div class="metric-big">${unifiedTdee} <span style="font-size:0.9rem;color:var(--muted);">kcal</span></div>
        <div class="metric-sub">BMR ${Math.round(s.bmr_kcal)} + Active ${activeKcal} + 10% TEF${partialTag}</div>
      </div>
      <div class="card">
        <div class="card-kicker"><span>Muscle &amp; Body Fat <button type="button" class="info-tip" aria-label="Metric explanation" data-tip="SMM (Skeletal Muscle Mass) is the weight of muscle you can build through training. PBF (Percent Body Fat) is the share of your total weight that is fat (healthy male: 10–20%, female: 18–28%). SMI is muscle mass relative to height.">?</button></span><span class="pill">SMI ${s.smi ?? '—'}</span></div>
        <div class="metric-big">${s.smm_kg}kg <span style="font-size:1rem;color:var(--muted);">/ ${s.pbf_pct}%</span></div>
        <div class="metric-sub">Weight ${s.weight_kg}kg • Fat ${s.body_fat_mass_kg}kg</div>
      </div>
      <div class="card">
        <div class="card-kicker"><span>ECW Ratio <button type="button" class="info-tip" aria-label="Metric explanation" data-tip="Extracellular Water Ratio measures fluid outside vs. inside your cells. 0.360–0.390 is optimal. Above 0.390 can signal muscle inflammation, water retention, or overtraining fatigue.">?</button></span><span class="pill">${escHtml(ecwStatus)}</span></div>
        <div class="metric-big">${s.ecw_ratio ? s.ecw_ratio.toFixed(3) : '—'}</div>
        <div class="metric-sub">Ref 0.360–0.390 • Visceral Lvl ${s.visceral_fat_level ?? '—'}</div>
      </div>
    </section>

    <section class="charts-grid" style="margin-bottom:18px;">
      <div class="card">
        <div class="card-kicker">
          <span>${scans.length >= 2 ? `Body Composition Trend (${scans.length} scans)` : 'Current vs Target Composition'} <button type="button" class="info-tip" aria-label="Metric explanation" data-tip="Tracks 3 key metrics over time: Weight (total body weight in kg), SMM (Skeletal Muscle Mass in kg — higher is stronger), and PBF% (Percent Body Fat — lower means leaner). Ideal recomposition: SMM holds or rises while PBF% drops.">?</button></span>
          <span class="pill">${scans.length >= 2 ? 'Weight • Muscle • Fat%' : 'Add 2nd scan for trend'}</span>
        </div>
        ${scans.length >= 2 ? '<div class="chart-box"><canvas id="inbodyTrendChart" role="img" aria-label="Body composition trend line chart for weight, skeletal muscle mass, and body fat percentage"></canvas></div>' : `
        <div class="mini-stats" style="margin-top:12px;grid-template-columns:repeat(2,minmax(0,1fr));">
          <div class="mini-box"><div class="mini-label">Current Weight</div><div class="mini-val">${s.weight_kg} kg</div></div>
          <div class="mini-box"><div class="mini-label">Target Weight</div><div class="mini-val" style="color:var(--cyan)">${s.target_weight_kg ?? '—'} kg</div></div>
          <div class="mini-box"><div class="mini-label">Fat Control</div><div class="mini-val" style="color:var(--amber)">${s.fat_control_kg ?? 0} kg</div></div>
          <div class="mini-box"><div class="mini-label">Muscle Control</div><div class="mini-val" style="color:var(--green)">${s.muscle_control_kg ?? 0} kg</div></div>
        </div>`}
      </div>
      <div class="card">
        <div class="card-kicker" style="flex-wrap:wrap;gap:8px;">
          <span>Recovery &amp; Training Direction <button type="button" class="info-tip" aria-label="Metric explanation" data-tip="Rule-based recommendations using your selected goal, full-day average TDEE (+10% TEF), IOC REDs EA>=30 floor (EEE separated from NEAT), limb symmetry, and ECW ratio.">?</button></span>
          <div id="trainingGoalGroup" style="display:inline-flex;gap:4px;background:var(--surface-2);padding:3px;border-radius:999px;border:1px solid var(--border);">
            ${Object.entries(goalConfig).map(([k, cfg]) => `<button type="button" data-goal="${k}" style="border:none;border-radius:999px;padding:4px 10px;font-size:0.72rem;font-weight:600;cursor:pointer;background:${selectedGoal === k ? 'var(--cyan)' : 'transparent'};color:${selectedGoal === k ? '#07090d' : 'var(--muted)'};transition:all .15s;">${cfg.label}</button>`).join('')}
          </div>
        </div>
        <div class="mini-stats" style="margin-top:12px;grid-template-columns:repeat(3,minmax(0,1fr));gap:10px;">
          <div class="mini-box">
            <div class="mini-label">Daily Target</div>
            <div class="mini-val" style="color:${activeGoal.color};font-size:1.15rem;">${activeGoal.kcal.toLocaleString()} <span style="font-size:0.72rem;color:var(--muted);">kcal</span></div>
            <div style="font-size:0.7rem;color:var(--muted);margin-top:2px;">${activeGoal.delta}</div>
          </div>
          <div class="mini-box">
            <div class="mini-label">Protein Target</div>
            <div class="mini-val" style="color:var(--green);font-size:1.15rem;">${activeGoal.protein} <span style="font-size:0.72rem;color:var(--muted);">g/d</span></div>
            <div style="font-size:0.7rem;color:var(--muted);margin-top:2px;">${activeGoal.protSub}</div>
          </div>
          <div class="mini-box">
            <div class="mini-label">Training (${fullDays.length}d)</div>
            <div class="mini-val" style="color:var(--amber);font-size:1.15rem;">${sessionsPerWeek.toFixed(1)} <span style="font-size:0.72rem;color:var(--muted);">d/wk</span></div>
            <div style="font-size:0.7rem;color:var(--muted);margin-top:2px;">NEAT ${neatBaseline} • EEE ${estEee}</div>
          </div>
        </div>
        <div style="margin-top:12px;display:flex;flex-direction:column;gap:8px;">
          ${statusRows.map(r => `
            <div style="display:flex;justify-content:space-between;align-items:center;gap:10px;padding:8px 10px;border-radius:10px;background:rgba(255,255,255,0.025);border:1px solid var(--border);">
              <div>
                <div style="font-size:0.8rem;font-weight:600;color:var(--text);">${escHtml(r.title)}</div>
                <div style="font-size:0.73rem;color:var(--muted);">${escHtml(r.detail)}</div>
              </div>
              <span style="font-size:0.72rem;font-weight:600;color:${r.color};white-space:nowrap;padding:3px 9px;border-radius:999px;background:rgba(255,255,255,0.04);border:1px solid ${r.color}40;">${escHtml(r.badge)}</span>
            </div>`).join('')}
        </div>
      </div>
    </section>

    ${segFatHtml}

    <section class="card">
      <div class="card-kicker">
        <span>Saved InBody Scans (${scans.length})</span>
        <span class="pill">Click View for full sheet</span>
      </div>
      <div style="overflow-x:auto;">
        <table style="width:100%;border-collapse:collapse;font-size:0.84rem;color:var(--text);">
          <thead>
            <tr style="color:var(--muted);border-bottom:1px solid var(--border);text-align:right;">
              <th style="text-align:left;padding:8px 6px;">Date</th>
              <th style="padding:8px 6px;">Weight</th>
              <th style="padding:8px 6px;">SMM</th>
              <th style="padding:8px 6px;">PBF</th>
              <th style="padding:8px 6px;">BMR</th>
              <th style="padding:8px 6px;">ECW</th>
              <th style="padding:8px 6px;">Score</th>
              <th style="padding:8px 6px;">Action</th>
            </tr>
          </thead>
          <tbody>${historyRows}</tbody>
        </table>
      </div>
    </section>
  `;

  document.querySelectorAll('#trainingGoalGroup button[data-goal]').forEach(btn => {
    btn.addEventListener('click', () => {
      localStorage.setItem('aih_training_goal', btn.dataset.goal);
      renderInbodyTab(scans, day);
    });
  });

  const chrono = [...scans].reverse();
  if (inbodyTrendChart) { inbodyTrendChart.destroy(); inbodyTrendChart = null; }
  const ibCanvas = document.getElementById('inbodyTrendChart');
  if (ibCanvas && scans.length >= 2) {
    inbodyTrendChart = new Chart(ibCanvas, {
    type: 'line',
    data: {
      labels: chrono.map(r => r.test_date.replace('T', ' ').slice(5, 16)),
      datasets: [
        { label: 'Weight (kg)', data: chrono.map(r => r.weight_kg), borderColor: '#38bdf8', backgroundColor: 'rgba(56,189,248,0.12)', tension: 0.3, yAxisID: 'y' },
        { label: 'Muscle — SMM (kg)', data: chrono.map(r => r.smm_kg), borderColor: '#10b981', backgroundColor: 'rgba(16,185,129,0.12)', tension: 0.3, yAxisID: 'y' },
        { label: 'Body Fat — PBF (%)', data: chrono.map(r => r.pbf_pct), borderColor: '#f59e0b', borderDash: [4, 4], tension: 0.3, yAxisID: 'y1' },
      ],
    },
    options: {
      responsive: true,
      maintainAspectRatio: false,
      interaction: { mode: 'index', intersect: false },
      scales: {
        x: { ticks: { color: '#94a3b8', font: { size: 11 } }, grid: { display: false } },
        y: { position: 'left', ticks: { color: '#94a3b8', font: { size: 11 }, callback: v => `${v}kg` }, grid: { color: 'rgba(255,255,255,0.05)' } },
        y1: { position: 'right', title: { display: true, text: 'Body Fat %', color: '#f59e0b', font: { size: 10 } }, ticks: { color: '#f59e0b', font: { size: 11 }, callback: v => `${v}%` }, grid: { display: false } },
      },
      plugins: {
        legend: { labels: { color: '#94a3b8', font: { size: 11 } } },
        tooltip: {
          callbacks: {
            label: (ctx) => {
              const v = ctx.parsed.y;
              if (ctx.datasetIndex === 0) return `Total Weight: ${v} kg`;
              if (ctx.datasetIndex === 1) return `Skeletal Muscle Mass (SMM): ${v} kg`;
              return `Percent Body Fat (PBF): ${v}%`;
            },
          },
        },
      },
    },
  });
  }
}

window.viewInbodyScan = (dateStr) => {
  const s = cachedInbodyScans.find(x => x.test_date === dateStr);
  if (!s) return;
  const seg = s.segmental_lean || {};
  const sf = s.segmental_fat || {};
  const ecwStatus = !s.ecw_ratio ? 'N/A' : s.ecw_ratio <= 0.390 && s.ecw_ratio >= 0.360 ? 'Normal (0.360–0.390)' : s.ecw_ratio > 0.390 ? 'Elevated (>0.390)' : 'Low (<0.360)';
  document.getElementById('inbodyDetailSubtitle').textContent = `Scan Date: ${s.test_date.replace('T', ' ')} • InBody Score: ${s.inbody_score ?? '—'}/100`;
  document.getElementById('inbodyDetailBody').innerHTML = `
    <div style="display:grid;gap:14px;">
      <div>
        <div class="card-kicker" style="margin-bottom:8px;"><span>Body Composition</span></div>
        <div class="mini-stats" style="grid-template-columns:repeat(auto-fit, minmax(140px, 1fr));margin-top:0;">
          <div class="mini-box"><div class="mini-label">Weight</div><div class="mini-val">${s.weight_kg} kg</div></div>
          <div class="mini-box"><div class="mini-label">Muscle Mass (SMM)</div><div class="mini-val" style="color:var(--green)">${s.smm_kg} kg</div></div>
          <div class="mini-box"><div class="mini-label">Body Fat Mass</div><div class="mini-val" style="color:var(--amber)">${s.body_fat_mass_kg} kg</div></div>
          <div class="mini-box"><div class="mini-label">Percent Body Fat (PBF)</div><div class="mini-val" style="color:var(--amber)">${s.pbf_pct}%</div></div>
          <div class="mini-box"><div class="mini-label">Fat-Free Mass (FFM)</div><div class="mini-val">${s.ffm_kg} kg</div></div>
          <div class="mini-box"><div class="mini-label">BMI</div><div class="mini-val">${s.bmi}</div></div>
          <div class="mini-box"><div class="mini-label">Muscle Index (SMI)</div><div class="mini-val">${s.smi ?? '—'} kg/m²</div></div>
          <div class="mini-box"><div class="mini-label">InBody Score</div><div class="mini-val" style="color:var(--cyan)">${s.inbody_score ?? '—'}/100</div></div>
        </div>
      </div>

      <div>
        <div class="card-kicker" style="margin-bottom:8px;"><span>Metabolism, Recovery &amp; Targets</span></div>
        <div class="mini-stats" style="grid-template-columns:repeat(auto-fit, minmax(140px, 1fr));margin-top:0;">
          <div class="mini-box"><div class="mini-label">Basal Metabolic Rate</div><div class="mini-val">${Math.round(s.bmr_kcal)} kcal</div></div>
          <div class="mini-box"><div class="mini-label">ECW Ratio</div><div class="mini-val">${s.ecw_ratio ? s.ecw_ratio.toFixed(3) : '—'}</div><div style="font-size:0.72rem;color:var(--muted);">${escHtml(ecwStatus)}</div></div>
          <div class="mini-box"><div class="mini-label">Visceral Fat Level</div><div class="mini-val">${s.visceral_fat_level ?? '—'}</div><div style="font-size:0.72rem;color:var(--muted);">Normal: 1–9</div></div>
          <div class="mini-box"><div class="mini-label">Target Weight</div><div class="mini-val" style="color:var(--cyan)">${s.target_weight_kg ?? '—'} kg</div></div>
          <div class="mini-box"><div class="mini-label">Fat Control</div><div class="mini-val">${s.fat_control_kg ?? '—'} kg</div></div>
          <div class="mini-box"><div class="mini-label">Muscle Control</div><div class="mini-val">${s.muscle_control_kg ?? '—'} kg</div></div>
        </div>
      </div>

      <div>
        <div class="card-kicker" style="margin-bottom:8px;"><span>Segmental Lean Muscle &amp; Fat</span></div>
        <div style="overflow-x:auto;">
          <table style="width:100%;border-collapse:collapse;font-size:0.84rem;color:var(--text);">
            <thead>
              <tr style="color:var(--muted);border-bottom:1px solid var(--border);text-align:right;">
                <th style="text-align:left;padding:6px;">Segment</th>
                <th style="padding:6px;">Lean Mass (kg)</th>
                <th style="padding:6px;">Fat Mass (kg)</th>
                <th style="padding:6px;">Fat % of Normal</th>
              </tr>
            </thead>
            <tbody>
              <tr style="border-bottom:1px solid rgba(255,255,255,0.06);"><td style="padding:6px;">Right Arm</td><td style="text-align:right;padding:6px;">${seg.right_arm_kg ?? '—'}</td><td style="text-align:right;padding:6px;">${sf.right_arm_kg ?? '—'}</td><td style="text-align:right;padding:6px;">${sf.right_arm_pct ? sf.right_arm_pct + '%' : '—'}</td></tr>
              <tr style="border-bottom:1px solid rgba(255,255,255,0.06);"><td style="padding:6px;">Left Arm</td><td style="text-align:right;padding:6px;">${seg.left_arm_kg ?? '—'}</td><td style="text-align:right;padding:6px;">${sf.left_arm_kg ?? '—'}</td><td style="text-align:right;padding:6px;">${sf.left_arm_pct ? sf.left_arm_pct + '%' : '—'}</td></tr>
              <tr style="border-bottom:1px solid rgba(255,255,255,0.06);"><td style="padding:6px;">Trunk</td><td style="text-align:right;padding:6px;">${seg.trunk_kg ?? '—'}</td><td style="text-align:right;padding:6px;">${sf.trunk_kg ?? '—'}</td><td style="text-align:right;padding:6px;color:${(sf.trunk_pct || 0) > 120 ? 'var(--amber)' : 'inherit'};">${sf.trunk_pct ? sf.trunk_pct + '%' : '—'}</td></tr>
              <tr style="border-bottom:1px solid rgba(255,255,255,0.06);"><td style="padding:6px;">Right Leg</td><td style="text-align:right;padding:6px;">${seg.right_leg_kg ?? '—'}</td><td style="text-align:right;padding:6px;">${sf.right_leg_kg ?? '—'}</td><td style="text-align:right;padding:6px;">${sf.right_leg_pct ? sf.right_leg_pct + '%' : '—'}</td></tr>
              <tr><td style="padding:6px;">Left Leg</td><td style="text-align:right;padding:6px;">${seg.left_leg_kg ?? '—'}</td><td style="text-align:right;padding:6px;">${sf.left_leg_kg ?? '—'}</td><td style="text-align:right;padding:6px;">${sf.left_leg_pct ? sf.left_leg_pct + '%' : '—'}</td></tr>
            </tbody>
          </table>
        </div>
      </div>

      <div class="controls" style="justify-content:flex-end;margin-top:6px;">
        <button type="button" onclick="document.getElementById('inbodyDetailDialog').close(); editInbodyScan('${escHtml(s.test_date)}');">Edit This Scan</button>
        <button type="button" class="primary" onclick="document.getElementById('inbodyDetailDialog').close();">Done</button>
      </div>
    </div>
  `;
  document.getElementById('inbodyDetailDialog').showModal();
};
document.getElementById('closeInbodyDetail').addEventListener('click', () => {
  document.getElementById('inbodyDetailDialog').close();
});

function populateInbodyForm(d) {
  lastOcrRaw = d;
  document.getElementById('inbodyForm').style.display = 'block';
  const rawDate = d.test_date || new Date().toISOString().slice(0, 16);
  document.getElementById('ibDate').value = rawDate.length === 10 ? `${rawDate}T08:00` : rawDate.replace(' ', 'T').slice(0, 16);
  document.getElementById('ibWeight').value = d.weight_kg ?? '';
  document.getElementById('ibSmm').value = d.smm_kg ?? '';
  document.getElementById('ibBfm').value = d.body_fat_mass_kg ?? '';
  document.getElementById('ibPbf').value = d.pbf_pct ?? '';
  document.getElementById('ibBmi').value = d.bmi ?? '';
  document.getElementById('ibFfm').value = d.ffm_kg ?? '';
  document.getElementById('ibBmr').value = d.bmr_kcal ?? '';
  document.getElementById('ibEcw').value = d.ecw_ratio ?? '';
  document.getElementById('ibSmi').value = d.smi ?? '';
  document.getElementById('ibScore').value = d.inbody_score ?? '';
  document.getElementById('ibVisceral').value = d.visceral_fat_level ?? '';
  document.getElementById('ibRa').value = d.segmental_lean?.right_arm_kg ?? '';
  document.getElementById('ibLa').value = d.segmental_lean?.left_arm_kg ?? '';
  document.getElementById('ibTr').value = d.segmental_lean?.trunk_kg ?? '';
  document.getElementById('ibRl').value = d.segmental_lean?.right_leg_kg ?? '';
  document.getElementById('ibLl').value = d.segmental_lean?.left_leg_kg ?? '';
  document.getElementById('ibFatRa').value = d.segmental_fat?.right_arm_kg ?? '';
  document.getElementById('ibFatLa').value = d.segmental_fat?.left_arm_kg ?? '';
  document.getElementById('ibFatTr').value = d.segmental_fat?.trunk_kg ?? '';
  document.getElementById('ibFatRl').value = d.segmental_fat?.right_leg_kg ?? '';
  document.getElementById('ibFatLl').value = d.segmental_fat?.left_leg_kg ?? '';
  document.getElementById('ibTargetW').value = d.target_weight_kg ?? '';
  document.getElementById('ibFatCtrl').value = d.fat_control_kg ?? '';
  document.getElementById('ibMusCtrl').value = d.muscle_control_kg ?? '';
}

window.editInbodyScan = (dateStr) => {
  const found = cachedInbodyScans.find(s => s.test_date === dateStr);
  if (!found) return;
  populateInbodyForm(found);
  document.getElementById('inbodyOcrStatus').textContent = `Editing scan ${dateStr}. Modify values and click Save & Sync Profile.`;
  document.getElementById('inbodyForm').scrollIntoView({ behavior: 'smooth', block: 'nearest' });
};

document.getElementById('inbodyManualBtn').addEventListener('click', () => {
  const form = document.getElementById('inbodyForm');
  form.style.display = form.style.display === 'none' ? 'block' : 'none';
  if (!document.getElementById('ibDate').value) {
    document.getElementById('ibDate').value = new Date().toISOString().slice(0, 16);
  }
});

document.getElementById('inbodyOcrBtn').addEventListener('click', () => {
  document.getElementById('inbodyFile').click();
});

document.getElementById('inbodyFile').addEventListener('change', async () => {
  const btn = document.getElementById('inbodyOcrBtn');
  const file = document.getElementById('inbodyFile').files[0];
  const status = document.getElementById('inbodyOcrStatus');
  if (!file) return;
  btn.disabled = true;
  status.textContent = `Scanning ${file.name} with offline RapidOCR...`;
  const reader = new FileReader();
  reader.onerror = () => {
    status.textContent = 'Failed to read selected image file.';
    btn.disabled = false;
  };
  reader.onload = async () => {
    try {
      const res = await fetch('/api/inbody/ocr', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ image_base64: reader.result }),
      });
      const text = await res.text();
      let d = {};
      try { d = JSON.parse(text); } catch { d = { error: text || `HTTP ${res.status}` }; }
      if (!res.ok) { status.textContent = `OCR error: ${d.error || res.status}`; return; }
      populateInbodyForm(d);
      const mc = d.math_checks || {};
      document.getElementById('ibMathBadge').textContent =
        `Math Cross-Check: Weight residual = ${mc.weight_sum_diff_kg ?? '—'} kg • Cunningham BMR expected = ${mc.cunningham_bmr_expected ?? '—'} kcal (diff ${mc.bmr_diff_kcal ?? '—'})`;
      status.textContent = 'OCR complete. Review values below and click Save & Sync Profile.';
    } catch (err) {
      status.textContent = `OCR network error: ${err.message}`;
    } finally {
      btn.disabled = false;
      document.getElementById('inbodyFile').value = '';
    }
  };
  reader.readAsDataURL(file);
});

document.getElementById('inbodyForm').addEventListener('submit', async e => {
  e.preventDefault();
  const status = document.getElementById('inbodyOcrStatus');
  const numOrNull = id => { const v = document.getElementById(id).value; return v === '' ? null : Number(v); };
  const payload = {
    test_date: document.getElementById('ibDate').value,
    weight_kg: Number(document.getElementById('ibWeight').value),
    smm_kg: Number(document.getElementById('ibSmm').value),
    body_fat_mass_kg: Number(document.getElementById('ibBfm').value),
    pbf_pct: Number(document.getElementById('ibPbf').value),
    bmi: numOrNull('ibBmi'),
    ffm_kg: numOrNull('ibFfm'),
    tbw_l: lastOcrRaw?.tbw_l ?? null,
    icw_l: lastOcrRaw?.icw_l ?? null,
    ecw_l: lastOcrRaw?.ecw_l ?? null,
    ecw_ratio: numOrNull('ibEcw'),
    bmr_kcal: Number(document.getElementById('ibBmr').value),
    visceral_fat_level: numOrNull('ibVisceral'),
    whr: lastOcrRaw?.whr ?? null,
    smi: numOrNull('ibSmi'),
    inbody_score: numOrNull('ibScore'),
    target_weight_kg: numOrNull('ibTargetW'),
    weight_control_kg: lastOcrRaw?.weight_control_kg ?? null,
    fat_control_kg: numOrNull('ibFatCtrl'),
    muscle_control_kg: numOrNull('ibMusCtrl'),
    segmental_lean: {
      right_arm_kg: numOrNull('ibRa'),
      left_arm_kg: numOrNull('ibLa'),
      trunk_kg: numOrNull('ibTr'),
      right_leg_kg: numOrNull('ibRl'),
      left_leg_kg: numOrNull('ibLl'),
    },
    segmental_fat: {
      ...(lastOcrRaw?.segmental_fat ?? {}),
      right_arm_kg: numOrNull('ibFatRa'),
      left_arm_kg: numOrNull('ibFatLa'),
      trunk_kg: numOrNull('ibFatTr'),
      right_leg_kg: numOrNull('ibFatRl'),
      left_leg_kg: numOrNull('ibFatLl'),
    },
  };
  try {
    const res = await fetch('/api/inbody', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });
    const body = await res.json();
    if (!res.ok) {
      status.textContent = `Save failed: ${body.error || res.status}`;
      return;
    }
    status.textContent = 'Saved InBody scan & synced Weight + Cunningham BMR to profile!';
    document.getElementById('inbodyForm').style.display = 'none';
    await loadDashboard();
    await loadInbodyScans();
  } catch (err) {
    status.textContent = `Save error: ${err.message}`;
  }
});
