let strExercises = [];
let strExerciseMap = {};
let strAnalytics = null;
let strSessions = [];
let strWeekAnchor = new Date();
let strRpShowAll = true;
let strSelectedMuscle = null;
let strE1rmChart = null;
let strTrendChart = null;
let strLibEquip = 'all';
let strLibSelectedExId = null;

// Logger state
let strEditingSessionId = null;
let strLinkMode = 'standalone';
let strLoggerItems = []; // [{ exercise_id, sets: [{ set_type, weight_kg, reps, rir, completed, notes }] }]
let strRestInterval = null;
let strRestRemaining = 0;

function fmtTonnage(kg) {
  const v = Number(kg) || 0;
  return v >= 1000 ? `${(v / 1000).toFixed(2)} t` : `${Math.round(v).toLocaleString()} kg`;
}

function switchStrengthSub(sub) {
  document.getElementById('strSubOverview').style.display = sub === 'overview' ? 'block' : 'none';
  document.getElementById('strSubLogger').style.display = sub === 'logger' ? 'block' : 'none';
  document.getElementById('strSubLibrary').style.display = sub === 'library' ? 'block' : 'none';
  document.getElementById('strWeekNav').style.display = sub === 'overview' ? 'flex' : 'none';
  document.querySelectorAll('#strengthSubTabs .str-subtab-btn').forEach(b => {
    b.classList.toggle('active', b.getAttribute('data-strsub') === sub);
  });
  if (sub === 'library') renderExerciseLibrary();
  if (sub === 'logger') {
    populateMiWorkoutDropdown();
    renderLoggerExercises();
  }
}

async function ensureStrengthLoaded() {
  if (!strengthLoaded) {
    strengthLoaded = true;
    document.getElementById('strHeatmapSvgs').innerHTML = buildMuscleSvgPair('sz-hero', true);
    document.getElementById('strLibPreviewSvgs').innerHTML = buildMuscleSvgPair('sz-lib', true);
    document.getElementById('exPickerPrevSvgs').innerHTML = buildMuscleSvgPair('sz-mini', false);
    bindBilateralHover(document.getElementById('strHeatmapSvgs'), (m) => {
      strSelectedMuscle = strSelectedMuscle === m ? null : m;
      renderRpLandmarks();
      const row = document.querySelector(`.rp-row[data-muscle="${m}"]`);
      if (row) row.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
    });
    bindBilateralHover(document.getElementById('strLibPreviewSvgs'));
    initStrengthControls();
    await Promise.all([loadStrengthExercises(), loadStrengthData(), cachedWorkouts.length ? Promise.resolve() : loadWorkouts()]);
  } else {
    await loadStrengthData();
  }
}

async function loadStrengthExercises() {
  const res = await fetch('/api/strength/exercises');
  if (!res.ok) return;
  const data = await res.json();
  strExercises = data.exercises || [];
  strExerciseMap = Object.fromEntries(strExercises.map(e => [e.id, e]));
  renderExerciseLibrary();
}

async function loadStrengthData() {
  const wk = strWeekAnchor.toLocaleDateString('sv-SE');
  const [anRes, sessRes] = await Promise.all([
    fetch(`/api/strength/analytics?week=${encodeURIComponent(wk)}`),
    fetch('/api/strength/sessions?limit=50'),
  ]);
  if (anRes.ok) strAnalytics = await anRes.json();
  if (sessRes.ok) {
    const sd = await sessRes.json();
    strSessions = sd.sessions || [];
  }
  renderStrengthOverview();
}

function renderStrengthOverview() {
  const an = strAnalytics;
  if (!an) return;
  document.getElementById('strWeekLabel').textContent = an.week_label || 'This Week';
  const wt = an.weekly_totals || {};
  const kpiHtml = `
    <div class="str-kpi-card">
      <div class="card-kicker" style="margin-bottom:0;"><span>Weekly Direct Sets ${infoTip('Total completed working/drop/failure sets counted directly on primary target muscles this ISO week.')}</span></div>
      <div class="str-kpi-val">${(wt.direct_sets || 0).toFixed(1)}</div>
      <div class="str-kpi-sub">${wt.working_sets || 0} working sets logged</div>
    </div>
    <div class="str-kpi-card">
      <div class="card-kicker" style="margin-bottom:0;"><span>Volume Load (Tonnage) ${infoTip('Sum of effective load × reps across all completed working sets (bodyweight exercises include your bodyweight multiplier).')}</span></div>
      <div class="str-kpi-val" style="color:#38bdf8;">${fmtTonnage(wt.tonnage_kg || 0)}</div>
      <div class="str-kpi-sub">Weekly mechanical work</div>
    </div>
    <div class="str-kpi-card">
      <div class="card-kicker" style="margin-bottom:0;"><span>Weekly Muscular Load ${infoTip('Cumulative 0–100 physiological muscular load from set count, proximity to failure (RIR), systemic muscle factor, and relative load.')}</span></div>
      <div class="str-kpi-val" style="color:#f59e0b;">${(wt.muscular_load || 0).toFixed(1)}</div>
      <div class="str-kpi-sub">${wt.avg_rir != null ? 'Avg RIR: ' + wt.avg_rir.toFixed(1) : 'Log RIR for intensity'}</div>
    </div>
    <div class="str-kpi-card">
      <div class="card-kicker" style="margin-bottom:0;"><span>Sessions Completed ${infoTip('Strength sessions recorded in the selected ISO week (Monday–Sunday).')}</span></div>
      <div class="str-kpi-val" style="color:#10b981;">${wt.sessions || 0}</div>
      <div class="str-kpi-sub">${an.week_start} → ${an.week_end}</div>
    </div>
  `;
  document.getElementById('strKpiGrid').innerHTML = kpiHtml;

  const mod = an.recovery_modifier || { multiplier: 1.0, inbody_deload_cap: false, factors: [], segmental_note: null };
  const modFactorsText = (mod.factors || []).length
    ? mod.factors.map(f => `${f.label} (${f.delta >= 0 ? '+' : ''}${Math.round(f.delta * 100)}%): ${f.detail}`).join(' • ')
    : 'Neutral recovery baseline (1.00×) — all sleep, RHR, diet, and InBody signals nominal.';
  const modTip = mod.segmental_note ? `${modFactorsText} • ${mod.segmental_note}` : modFactorsText;
  const modBadgeBg = mod.inbody_deload_cap
    ? 'rgba(239,68,68,0.18)'
    : mod.multiplier < 0.99
      ? 'rgba(245,158,11,0.16)'
      : mod.multiplier > 1.01
        ? 'rgba(16,185,129,0.16)'
        : 'rgba(148,163,184,0.14)';
  const modBadgeColor = mod.inbody_deload_cap
    ? '#f87171'
    : mod.multiplier < 0.99
      ? '#fbbf24'
      : mod.multiplier > 1.01
        ? '#34d399'
        : '#cbd5e1';
  const modBadgeLabel = mod.inbody_deload_cap
    ? `Deload Cap: ${mod.multiplier.toFixed(2)}×`
    : `Personal MRV: ${mod.multiplier.toFixed(2)}×`;
  const modBadgeHtml = `<span style="display:inline-flex;align-items:center;gap:4px;margin-left:8px;padding:2px 8px;border-radius:999px;font-size:0.72rem;font-weight:700;background:${modBadgeBg};color:${modBadgeColor};border:1px solid ${modBadgeColor}40;">${modBadgeLabel} ${infoTip(modTip)}</span>`;

  document.getElementById('strHeatmapTitle').innerHTML = `Weekly Muscle Heatmap ${infoTip('Colors each of the 16 canonical muscle groups by effective weekly sets (Direct 1.0× + Indirect 0.5×) relative to personalized RP MEV/MAV/MRV landmarks. Hover any muscle for breakdown; click to highlight its landmark row.')}`;
  document.getElementById('strLandmarksTitle').innerHTML = `RP Volume Landmarks (MEV / MAV / MRV) ${infoTip('Renaissance Periodization (Israetel) weekly hypertrophy set landmarks personalized by your sleep, RHR/Hooper, diet/EA, and InBody 570 guardrails.')}${modBadgeHtml}`;

  const colorMap = {};
  const tipMap = {};
  (an.muscle_volumes || []).forEach(mv => {
    colorMap[mv.muscle] = STR_ZONE_COLORS[mv.zone] || '#1e293b';
    const stimStr = mv.stimulus_weighted_sets != null ? ` • Stim-weighted ${mv.stimulus_weighted_sets.toFixed(1)}` : '';
    const baseStr = mv.base_mrv != null && Math.abs(mv.mrv - mv.base_mrv) > 0.05 ? ` (base ${mv.base_mrv})` : '';
    tipMap[mv.muscle] = `${mv.label}: ${mv.effective_sets.toFixed(1)} eff sets (Direct ${mv.direct_sets.toFixed(1)} + Indirect 0.5× ${mv.indirect_sets.toFixed(1)})${stimStr} • ${fmtTonnage(mv.tonnage_kg)} • MEV ${mv.mev} / MAV ${mv.mav_low}–${mv.mav_high} / Personalized MRV ${mv.mrv}${baseStr}`;
  });
  colorMuscleScope(document.getElementById('strHeatmapSvgs'), colorMap, tipMap);

  renderRpLandmarks();
  renderStrengthCharts();
  renderStrengthSessionsList();
}

function renderRpLandmarks() {
  const listEl = document.getElementById('strRpList');
  if (!listEl || !strAnalytics) return;
  const vols = (strAnalytics.muscle_volumes || []).filter(m => strRpShowAll || m.effective_sets > 0);
  if (!vols.length) {
    listEl.innerHTML = `<div style="font-size:0.84rem;color:var(--muted);padding:12px 0;">No muscles trained this week yet. Click <b>+ New Session</b> to log a workout.</div>`;
    return;
  }
  listEl.innerHTML = vols.map(mv => {
    const maxScale = Math.max(mv.mrv * 1.25, mv.effective_sets * 1.1, 20);
    const fillPct = Math.min(100, (mv.effective_sets / maxScale) * 100).toFixed(1);
    const mavLeft = ((mv.mav_low / maxScale) * 100).toFixed(1);
    const mavWidth = (((mv.mav_high - mv.mav_low) / maxScale) * 100).toFixed(1);
    const mrvLeft = ((mv.mrv / maxScale) * 100).toFixed(1);
    const c = STR_ZONE_COLORS[mv.zone] || '#1e293b';
    const isSel = strSelectedMuscle === mv.muscle;
    const actionMeta = {
      deload: { label: 'Deload', bg: 'rgba(239,68,68,0.18)', color: '#f87171' },
      add: { label: 'Add', bg: 'rgba(56,189,248,0.16)', color: '#38bdf8' },
      hold: { label: 'Hold', bg: 'rgba(16,185,129,0.16)', color: '#34d399' },
      start_mev: { label: 'MEV', bg: 'rgba(148,163,184,0.14)', color: '#94a3b8' },
    }[mv.action] || null;
    const actionChip = actionMeta && mv.action !== 'start_mev'
      ? `<span title="${escHtml(mv.action_reason || '')}" style="margin-left:5px;padding:1px 5px;border-radius:4px;font-size:0.65rem;font-weight:700;background:${actionMeta.bg};color:${actionMeta.color};">${actionMeta.label}</span>`
      : '';
    return `
      <div class="rp-row ${isSel ? 'active' : ''}" data-muscle="${mv.muscle}" title="MEV ${mv.mev} | MAV ${mv.mav_low}–${mv.mav_high} | MRV ${mv.mrv}${mv.action_reason ? ' — ' + mv.action_reason : ''}">
        <div style="font-size:0.8rem;font-weight:600;color:var(--text);display:flex;align-items:center;gap:6px;">
          <span style="width:7px;height:7px;border-radius:50%;background:${c};flex-shrink:0;"></span>
          <span>${escHtml(mv.label)}</span>
        </div>
        <div class="rp-bar-wrap">
          <div class="rp-mav-band" style="left:${mavLeft}%;width:${mavWidth}%;"></div>
          <div class="rp-mrv-mark" style="left:${mrvLeft}%;"></div>
          <div class="rp-fill" style="width:${fillPct}%;background:${c};"></div>
        </div>
        <div class="mono" style="text-align:right;font-size:0.78rem;color:${mv.effective_sets > 0 ? 'var(--text)' : 'var(--muted)'};display:flex;align-items:center;justify-content:flex-end;">${mv.effective_sets.toFixed(1)}<span style="color:var(--muted);font-size:0.68rem;">/${mv.mrv}</span>${actionChip}</div>
      </div>
    `;
  }).join('');
  listEl.querySelectorAll('.rp-row').forEach(r => {
    r.addEventListener('click', () => {
      const m = r.getAttribute('data-muscle');
      strSelectedMuscle = strSelectedMuscle === m ? null : m;
      renderRpLandmarks();
      const scope = document.getElementById('strHeatmapSvgs');
      scope.querySelectorAll('.muscle-svg').forEach(s => s.classList.toggle('has-hover', !!strSelectedMuscle));
      scope.querySelectorAll('.muscle-part').forEach(p => p.classList.toggle('is-hovered', p.getAttribute('data-muscle') === strSelectedMuscle));
    });
  });
}

function renderStrengthCharts() {
  const an = strAnalytics;
  if (!an || typeof Chart === 'undefined') return;
  document.getElementById('strE1rmTitle').innerHTML = `e1RM Progression ${infoTip('Estimated 1-Rep Max using the RIR-adjusted Epley formula: Weight × (1 + (Reps + RIR) / 30). Tracks top set per session over time.')}`;

  const prog = an.exercise_progress || [];
  const sel = document.getElementById('strE1rmSelect');
  const prevVal = sel.value;
  if (!prog.length) {
    sel.innerHTML = `<option value="">No trained exercises yet</option>`;
    document.getElementById('strE1rmStats').innerHTML = `<span>Log a strength session to track e1RM progression.</span>`;
    if (strE1rmChart) { strE1rmChart.destroy(); strE1rmChart = null; }
  } else {
    sel.innerHTML = prog.map(p => `<option value="${escHtml(p.exercise_id)}">${escHtml(p.exercise_name)}</option>`).join('');
    if (prevVal && prog.some(p => p.exercise_id === prevVal)) sel.value = prevVal;
    renderE1rmChartFor(sel.value || prog[0].exercise_id);
  }

  const trend = an.weekly_trend || [];
  const tCtx = document.getElementById('strTrendChart');
  if (strTrendChart) { strTrendChart.destroy(); strTrendChart = null; }
  if (tCtx && trend.length) {
    strTrendChart = new Chart(tCtx, {
      type: 'bar',
      data: {
        labels: trend.map(t => t.week_start.slice(5)),
        datasets: [
          { label: 'Tonnage (kg)', data: trend.map(t => Math.round(t.tonnage_kg)), backgroundColor: 'rgba(6,182,212,0.55)', borderRadius: 6, yAxisID: 'y' },
          { label: 'Muscular Load', data: trend.map(t => Number(t.muscular_load.toFixed(1))), type: 'line', borderColor: '#f59e0b', backgroundColor: '#f59e0b', tension: 0.3, yAxisID: 'y1' },
        ],
      },
      options: {
        responsive: true,
        maintainAspectRatio: false,
        plugins: { legend: { labels: { color: '#cbd5e1', font: { size: 11 } } } },
        scales: {
          x: { grid: { display: false }, ticks: { color: '#94a3b8', font: { family: 'JetBrains Mono', size: 10 } } },
          y: { position: 'left', beginAtZero: true, grid: { color: 'rgba(255,255,255,0.05)' }, ticks: { color: '#94a3b8', font: { family: 'JetBrains Mono', size: 10 } } },
          y1: { position: 'right', beginAtZero: true, grid: { display: false }, ticks: { color: '#f59e0b', font: { family: 'JetBrains Mono', size: 10 } } },
        },
      },
    });
  }
}

function renderE1rmChartFor(exerciseId) {
  const prog = (strAnalytics && strAnalytics.exercise_progress) || [];
  const item = prog.find(p => p.exercise_id === exerciseId);
  const statsEl = document.getElementById('strE1rmStats');
  const canvas = document.getElementById('strE1rmChart');
  if (strE1rmChart) { strE1rmChart.destroy(); strE1rmChart = null; }
  if (!item) return;
  statsEl.innerHTML = `
    <span>Best e1RM: <strong class="mono" style="color:#10b981;">${item.best_e1rm_kg != null ? item.best_e1rm_kg.toFixed(1) + ' kg' : '--'}</strong></span>
    <span>Heaviest Weight: <strong class="mono" style="color:#38bdf8;">${item.best_weight_kg.toFixed(1)} kg</strong></span>
  `;
  if (canvas && item.history && item.history.length) {
    strE1rmChart = new Chart(canvas, {
      type: 'line',
      data: {
        labels: item.history.map(h => h.date.slice(5)),
        datasets: [{
          label: 'e1RM (kg)',
          data: item.history.map(h => h.best_e1rm_kg != null ? Number(h.best_e1rm_kg.toFixed(1)) : null),
          borderColor: '#10b981',
          backgroundColor: 'rgba(16,185,129,0.14)',
          fill: true,
          tension: 0.28,
          pointRadius: 4,
        }],
      },
      options: {
        responsive: true,
        maintainAspectRatio: false,
        plugins: { legend: { display: false } },
        scales: {
          x: { grid: { display: false }, ticks: { color: '#94a3b8', font: { family: 'JetBrains Mono', size: 10 } } },
          y: { grid: { color: 'rgba(255,255,255,0.05)' }, ticks: { color: '#94a3b8', font: { family: 'JetBrains Mono', size: 10 } } },
        },
      },
    });
  }
}

function renderStrengthSessionsList() {
  const root = document.getElementById('strSessionsList');
  const pill = document.getElementById('strSessionCountPill');
  if (!root) return;
  if (pill) pill.textContent = `${strSessions.length} sessions`;
  if (!strSessions.length) {
    root.innerHTML = `<div style="font-size:0.84rem;color:var(--muted);padding:12px 0;">No strength sessions logged yet. Click <b>+ New Session</b> to start logging!</div>`;
    return;
  }
  root.innerHTML = strSessions.map(item => {
    const s = item.session;
    const m = item.metrics || {};
    const badge = s.mi_sport_record_id
      ? `<span class="pill" style="color:#38bdf8;border-color:rgba(56,189,248,0.4);">Linked Mi Fitness</span>`
      : `<span class="pill">Standalone</span>`;
    return `
      <div style="display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:10px;padding:12px 0;border-bottom:1px solid var(--border);">
        <div>
          <div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap;">
            <strong style="color:var(--text);font-size:0.95rem;">${escHtml(s.title)}</strong>
            ${badge}
          </div>
          <div class="mono" style="font-size:0.76rem;color:var(--muted);margin-top:4px;">
            ${escHtml(s.date)} • ${m.working_sets || 0} sets • ${fmtTonnage(m.tonnage_kg || 0)} • Load ${(m.muscular_load || 0).toFixed(1)}
          </div>
        </div>
        <div style="display:flex;gap:8px;">
          <button type="button" class="str-edit-sess-btn" data-sid="${escHtml(s.id)}" style="min-height:38px;padding:4px 12px;font-size:0.78rem;">Edit</button>
          <button type="button" class="str-del-sess-btn" data-sid="${escHtml(s.id)}" style="min-height:38px;padding:4px 12px;font-size:0.78rem;color:#f87171;">Delete</button>
        </div>
      </div>
    `;
  }).join('');

  root.querySelectorAll('.str-edit-sess-btn').forEach(btn => {
    btn.addEventListener('click', () => {
      const found = strSessions.find(x => x.session.id === btn.getAttribute('data-sid'));
      if (found) openStrengthLogger({ session: found.session });
    });
  });
  root.querySelectorAll('.str-del-sess-btn').forEach(btn => {
    btn.addEventListener('click', async () => {
      const sid = btn.getAttribute('data-sid');
      if (!confirm('Delete this strength session?')) return;
      const res = await fetch(`/api/strength/sessions/${encodeURIComponent(sid)}`, { method: 'DELETE' });
      if (res.ok) {
        await loadStrengthData();
        if (typeof loadWorkouts === 'function') loadWorkouts();
        if (typeof loadDashboard === 'function') loadDashboard(document.getElementById('dateSelect')?.value || '');
      }
    });
  });
}

function populateMiWorkoutDropdown(selectedId = null) {
  const sel = document.getElementById('strMiWorkoutSelect');
  if (!sel) return;
  const targetVal = selectedId !== null ? selectedId : sel.value;
  const linkedSet = new Set(strSessions.map(x => x.session && x.session.mi_sport_record_id).filter(Boolean));
  const opts = ['<option value="">-- Select a Mi Fitness workout --</option>'].concat(
    cachedWorkouts.slice(0, 80).map(w => {
      const dt = fmtWorkoutTime(w.start_time);
      const tag = linkedSet.has(w.id) ? ' [✓ Logged]' : '';
      return `<option value="${escHtml(w.id)}">${escHtml(fmtWorkoutCat(w.category))} • ${dt} • ${Math.round(w.duration_min || 0)}m • ${Math.round(w.calories || 0)} kcal${tag}</option>`;
    })
  );
  sel.innerHTML = opts.join('');
  if (targetVal) sel.value = targetVal;
}

function setLoggerLinkMode(mode) {
  strLinkMode = mode;
  document.querySelectorAll('#strLinkModeSeg .logger-link-btn').forEach(b => {
    b.classList.toggle('active', b.getAttribute('data-linkmode') === mode);
  });
  document.getElementById('strMiPickerRow').style.display = mode === 'mi' ? 'block' : 'none';
}

function openStrengthLogger({ session = null, miWorkout = null } = {}) {
  if (!session && miWorkout) {
    const existing = strSessions.find(x => x.session && x.session.mi_sport_record_id === miWorkout.id);
    if (existing) session = existing.session;
  }
  strEditingSessionId = session ? session.id : null;
  document.getElementById('strLoggerHeading').textContent = session ? 'Edit Strength Session' : 'Log Strength Session';
  document.getElementById('strLoggerStatus').textContent = '';
  stopRestTimer();

  if (session) {
    setLoggerLinkMode(session.mi_sport_record_id ? 'mi' : 'standalone');
    populateMiWorkoutDropdown(session.mi_sport_record_id || '');
    document.getElementById('strSessTitle').value = session.title || '';
    document.getElementById('strSessDate').value = session.date || new Date().toLocaleDateString('sv-SE');
    document.getElementById('strSessDur').value = session.duration_min != null ? session.duration_min : '';
    document.getElementById('strSessRpe').value = session.session_rpe != null ? session.session_rpe : '';
    document.getElementById('strSessNotes').value = session.notes || '';

    const grouped = [];
    const byOrder = new Map();
    (session.sets || []).forEach(st => {
      const k = `${st.exercise_order}:${st.exercise_id}`;
      if (!byOrder.has(k)) {
        const g = { exercise_id: st.exercise_id, sets: [] };
        byOrder.set(k, g);
        grouped.push(g);
      }
      byOrder.get(k).sets.push({
        set_type: st.set_type || 'working',
        weight_kg: st.weight_kg,
        reps: st.reps,
        rir: st.rir != null ? st.rir : '',
        completed: !!st.completed,
        notes: st.notes || '',
      });
    });
    strLoggerItems = grouped;
  } else if (miWorkout) {
    setLoggerLinkMode('mi');
    populateMiWorkoutDropdown(miWorkout.id);
    const dtStr = fmtWorkoutTime(miWorkout.start_time).slice(0, 10);
    document.getElementById('strSessTitle').value = `${fmtWorkoutCat(miWorkout.category)} Strength`;
    document.getElementById('strSessDate').value = dtStr || new Date().toLocaleDateString('sv-SE');
    document.getElementById('strSessDur').value = Math.round(miWorkout.duration_min || 0) || '';
    document.getElementById('strSessRpe').value = '';
    document.getElementById('strSessNotes').value = '';
    strLoggerItems = [];
  } else {
    setLoggerLinkMode('standalone');
    populateMiWorkoutDropdown('');
    document.getElementById('strSessTitle').value = 'Strength Session';
    document.getElementById('strSessDate').value = new Date().toLocaleDateString('sv-SE');
    document.getElementById('strSessDur').value = '';
    document.getElementById('strSessRpe').value = '';
    document.getElementById('strSessNotes').value = '';
    strLoggerItems = [];
  }
  switchStrengthSub('logger');
}

async function openStrengthLoggerFromMiWorkout(w) {
  switchTab('strength', true);
  await ensureStrengthLoaded();
  openStrengthLogger({ miWorkout: w });
}

function startRestTimer(seconds = 90) {
  stopRestTimer();
  strRestRemaining = Math.max(0, seconds);
  document.getElementById('strRestTimerBar').classList.add('show');
  updateRestDisplay();
  strRestInterval = setInterval(() => {
    strRestRemaining -= 1;
    if (strRestRemaining <= 0) {
      stopRestTimer();
    } else {
      updateRestDisplay();
    }
  }, 1000);
}

function stopRestTimer() {
  if (strRestInterval) { clearInterval(strRestInterval); strRestInterval = null; }
  strRestRemaining = 0;
  const bar = document.getElementById('strRestTimerBar');
  if (bar) bar.classList.remove('show');
}

function updateRestDisplay() {
  const m = String(Math.floor(strRestRemaining / 60)).padStart(2, '0');
  const s = String(strRestRemaining % 60).padStart(2, '0');
  document.getElementById('strRestCountdown').textContent = `${m}:${s}`;
}

function getLoadBasisMeta(ex) {
  const lb = (ex && ex.load_basis) || (ex && ex.is_bodyweight ? 'bodyweight_added' : 'total');
  if (lb === 'per_side') return { key: 'per_side', badge: 'KG / side ×2', col: 'KG/SIDE', mult: 2.0, cls: 'lb-side' };
  if (lb === 'per_hand') return { key: 'per_hand', badge: 'KG / hand ×2', col: 'KG/HAND', mult: 2.0, cls: 'lb-hand' };
  if (lb === 'bodyweight_added') return { key: 'bodyweight_added', badge: '+Added KG', col: '+KG', mult: 1.0, cls: 'lb-bw' };
  return { key: 'total', badge: 'Total KG', col: 'KG', mult: 1.0, cls: '' };
}

function effectiveLoadKgJs(ex, weightKg) {
  const external = Math.max(0, Number(weightKg) || 0);
  if (!ex) return external;
  const lb = ex.load_basis || (ex.is_bodyweight ? 'bodyweight_added' : 'total');
  if (lb === 'bodyweight_added' || ex.is_bodyweight) {
    const userBw = Number(lastDashboard && lastDashboard.profile && lastDashboard.profile.weight_kg) || 75;
    return external + userBw * (Number(ex.bw_multiplier) || 0);
  }
  if (lb === 'per_side' || lb === 'per_hand') return external * 2.0;
  return external;
}

function renderEquipmentGlyphSvg(eq, lb) {
  const stroke = '#38bdf8';
  const accent = lb === 'per_side' || lb === 'per_hand' ? '#f59e0b' : '#10b981';
  switch (eq) {
    case 'barbell':
      return `<svg viewBox="0 0 40 40" width="100%" height="100%" fill="none" stroke="${stroke}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="6" y1="20" x2="34" y2="20"/><rect x="8" y="13" width="3.5" height="14" rx="1" fill="rgba(56,189,248,0.2)"/><rect x="12.5" y="15.5" width="2.5" height="9" rx="0.8"/><rect x="28.5" y="13" width="3.5" height="14" rx="1" fill="rgba(56,189,248,0.2)"/><rect x="25" y="15.5" width="2.5" height="9" rx="0.8"/></svg>`;
    case 'dumbbell':
      return `<svg viewBox="0 0 40 40" width="100%" height="100%" fill="none" stroke="${stroke}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="13" y1="20" x2="27" y2="20"/><rect x="8" y="14" width="5" height="12" rx="1.5" fill="rgba(56,189,248,0.22)"/><rect x="27" y="14" width="5" height="12" rx="1.5" fill="rgba(56,189,248,0.22)"/><circle cx="32" cy="9" r="3" fill="${accent}" stroke="none"/></svg>`;
    case 'cable':
      return `<svg viewBox="0 0 40 40" width="100%" height="100%" fill="none" stroke="${stroke}" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="8" y="8" width="9" height="24" rx="1.5" fill="rgba(56,189,248,0.12)"/><line x1="10" y1="14" x2="15" y2="14"/><line x1="10" y1="19" x2="15" y2="19"/><line x1="10" y1="24" x2="15" y2="24"/><circle cx="23" cy="11" r="2.5"/><path d="M17 11 H20.5 M25.5 11 L30 22"/><path d="M27 22 H33" stroke="${accent}" stroke-width="2.2"/></svg>`;
    case 'machine':
      return `<svg viewBox="0 0 40 40" width="100%" height="100%" fill="none" stroke="${stroke}" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="22" height="22" rx="3" stroke="rgba(148,163,184,0.45)"/><path d="M14 26 V15 M26 26 V15" stroke="${accent}" stroke-width="2.2"/><circle cx="14" cy="14" r="2" fill="${accent}" stroke="none"/><circle cx="26" cy="14" r="2" fill="${accent}" stroke="none"/><line x1="12" y1="27" x2="28" y2="27"/></svg>`;
    case 'bodyweight':
      return `<svg viewBox="0 0 40 40" width="100%" height="100%" fill="none" stroke="${stroke}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="8" y1="10" x2="32" y2="10" stroke="rgba(148,163,184,0.6)"/><circle cx="20" cy="16" r="2.6" fill="rgba(56,189,248,0.25)"/><path d="M13 10 L16 20 L20 22 L24 20 L27 10"/><path d="M20 22 V31 M16 31 L20 27 L24 31" stroke="${accent}"/></svg>`;
    case 'kettlebell':
      return `<svg viewBox="0 0 40 40" width="100%" height="100%" fill="none" stroke="${stroke}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M15 16 V13 C15 10 25 10 25 13 V16"/><path d="M12 20 C12 16 28 16 28 20 L29 27 C29 30 25 32 20 32 C15 32 11 30 11 27 Z" fill="rgba(56,189,248,0.18)"/></svg>`;
    case 'band':
      return `<svg viewBox="0 0 40 40" width="100%" height="100%" fill="none" stroke="${stroke}" stroke-width="2" stroke-linecap="round"><ellipse cx="20" cy="20" rx="11" ry="7" transform="rotate(-25 20 20)" fill="rgba(56,189,248,0.12)"/><path d="M15 20 H25" stroke="${accent}"/></svg>`;
    default:
      return `<svg viewBox="0 0 40 40" width="100%" height="100%" fill="none" stroke="${stroke}" stroke-width="2"><circle cx="20" cy="20" r="10" fill="rgba(56,189,248,0.15)"/><circle cx="20" cy="20" r="3"/></svg>`;
  }
}

function renderExThumbHtml(ex, small) {
  const cls = small ? 'ex-thumb-sm' : 'ex-thumb';
  const eq = (ex && ex.equipment) || 'other';
  const lb = (ex && ex.load_basis) || 'total';
  const id = ex && ex.id ? String(ex.id) : '';
  const fallbackSvg = renderEquipmentGlyphSvg(eq, lb);
  if (!id) {
    return `<div class="${cls}" style="padding:3px;display:flex;align-items:center;justify-content:center;background:linear-gradient(145deg,#0d131d,#090d14);" title="${escHtml(ex ? ex.name : '')}">${fallbackSvg}</div>`;
  }
  return `<div class="${cls}" style="position:relative;overflow:hidden;display:flex;align-items:center;justify-content:center;background:radial-gradient(circle at 50% 45%, #2a3446 0%, #161d2b 100%);border:1px solid rgba(255,255,255,0.08);" title="${escHtml(ex ? ex.name : '')}"><div style="width:100%;height:100%;padding:3px;display:flex;align-items:center;justify-content:center;">${fallbackSvg}</div><img src="/static/exercises/${encodeURIComponent(id)}.webp" alt="${escHtml(ex ? ex.name : '')}" loading="lazy" decoding="async" style="position:absolute;inset:0;width:100%;height:100%;object-fit:contain;padding:2px;background:radial-gradient(circle at 50% 45%, #2a3446 0%, #161d2b 100%);" onerror="this.remove()" /></div>`;
}

function renderPatternVectorSvg(pattern) {
  const labels = {
    push: { txt: 'PUSH VECTOR', path: 'M20 44 V14 M13 21 L20 14 L27 21' },
    pull: { txt: 'PULL VECTOR', path: 'M20 14 V44 M13 37 L20 44 L27 37' },
    squat: { txt: 'SQUAT DRIVE', path: 'M20 44 V14 M14 20 L20 14 L26 20 M12 44 H28' },
    hinge: { txt: 'HIP HINGE', path: 'M12 40 Q20 14 28 24 M23 24 H29 V18' },
    lunge: { txt: 'SPLIT DRIVE', path: 'M15 44 V18 M10 23 L15 18 L20 23 M25 44 V28' },
    core: { txt: 'CORE BRACE', path: 'M11 29 H29 M20 19 V39 M14 24 L26 34' },
    carry: { txt: 'LOADED CARRY', path: 'M10 29 H30 M24 23 L30 29 L24 35' },
    isolation: { txt: 'JOINT ARC', path: 'M11 38 A16 16 0 0 1 29 18 M23 17 L29 18 L28 24' },
  };
  const cfg = labels[pattern] || labels.isolation;
  return `
    <div style="display:flex;flex-direction:column;align-items:center;justify-content:center;gap:6px;padding:10px;border-radius:10px;background:rgba(15,23,42,0.55);border:1px solid rgba(255,255,255,0.06);">
      <svg viewBox="0 0 40 54" width="44" height="54" fill="none" stroke="#f59e0b" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
        <path d="${cfg.path}"/>
      </svg>
      <span style="font-size:0.65rem;font-weight:700;letter-spacing:0.06em;color:var(--muted);">${cfg.txt}</span>
    </div>
  `;
}

function renderPhotoPairHtml(ex) {
  const lb = getLoadBasisMeta(ex);
  const eq = (ex && ex.equipment) || 'other';
  const pat = (ex && ex.movement_pattern) || 'isolation';
  const eqLabel = eq.replace(/_/g, ' ').toUpperCase();
  const id = ex && ex.id ? String(ex.id) : '';
  const schematic = `
    <div style="display:grid;grid-template-columns:1fr 1fr;gap:10px;margin-bottom:10px;">
      <div style="display:flex;flex-direction:column;align-items:center;justify-content:center;gap:6px;padding:10px;border-radius:10px;background:rgba(15,23,42,0.55);border:1px solid rgba(255,255,255,0.06);">
        <div style="width:52px;height:52px;">${renderEquipmentGlyphSvg(eq, (ex && ex.load_basis) || 'total')}</div>
        <span style="font-size:0.65rem;font-weight:700;letter-spacing:0.06em;color:#7dd3fc;">${escHtml(eqLabel)}</span>
      </div>
      ${renderPatternVectorSvg(pat)}
    </div>`;
  const heroImg = id ? `
    <div class="ex-3d-wrap" style="position:relative;border-radius:12px;overflow:hidden;border:1px solid rgba(255,255,255,0.08);background:radial-gradient(circle at 50% 45%, #2a3446 0%, #161d2b 100%);padding:8px;margin-bottom:10px;">
      <img src="/static/exercises/${encodeURIComponent(id)}.webp" alt="${escHtml(ex ? ex.name : '')}" loading="lazy" decoding="async" style="width:100%;max-height:220px;object-fit:contain;display:block;background:transparent;" onerror="this.parentElement.style.display='none'" />
    </div>` : '';
  const cue = ex && ex.setup_cue ? `<div class="setup-cue-box"><strong style="color:#7dd3fc;">Setup &amp; Load Guide:</strong> ${escHtml(ex.setup_cue)}</div>` : '';
  const badge = `<div style="margin-bottom:8px;display:flex;align-items:center;gap:8px;flex-wrap:wrap;"><span class="load-basis-pill ${lb.cls}">${lb.badge}</span></div>`;
  return badge + heroImg + schematic + cue;
}

function computeLiveSummary() {
  let workingSets = 0;
  let tonnage = 0;
  strLoggerItems.forEach(item => {
    const ex = strExerciseMap[item.exercise_id];
    item.sets.forEach(st => {
      if (st.completed && st.set_type !== 'warmup') {
        workingSets += 1;
        tonnage += effectiveLoadKgJs(ex, st.weight_kg) * (Number(st.reps) || 0);
      }
    });
  });
  document.getElementById('strLiveSets').textContent = String(workingSets);
  document.getElementById('strLiveTonnage').textContent = fmtTonnage(tonnage);
}

function renderLoggerExercises() {
  const root = document.getElementById('strLoggerExercises');
  if (!root) return;
  if (!strLoggerItems.length) {
    root.innerHTML = `<div class="card" style="text-align:center;color:var(--muted);padding:26px;">No exercises added yet. Click <b>+ Add Exercise</b> below to build your workout.</div>`;
    computeLiveSummary();
    return;
  }
  const prevMap = (strAnalytics && strAnalytics.previous_by_exercise) || {};
  const progMap = Object.fromEntries(((strAnalytics && strAnalytics.exercise_progress) || []).map(p => [p.exercise_id, p]));

  root.innerHTML = strLoggerItems.map((item, exIdx) => {
    const ex = strExerciseMap[item.exercise_id] || { name: item.exercise_id, equipment: '', primary_muscles: [], secondary_muscles: [] };
    const prevHints = prevMap[item.exercise_id] || [];
    const prog = progMap[item.exercise_id];
    const hasPr = item.sets.some(st => {
      if (!st.completed || st.set_type === 'warmup' || !prog) return false;
      const w = Number(st.weight_kg) || 0;
      const r = Number(st.reps) || 0;
      const rir = st.rir !== '' && st.rir != null ? Number(st.rir) : 0;
      const e1rm = w * (1 + (r + rir) / 30);
      return (prog.best_e1rm_kg && e1rm > prog.best_e1rm_kg) || (prog.best_weight_kg && w > prog.best_weight_kg);
    });

    let workNum = 0;
    const setRows = item.sets.map((st, sIdx) => {
      if (st.set_type === 'working') workNum += 1;
      const typeLabel = st.set_type === 'warmup' ? 'W' : st.set_type === 'drop' ? 'D' : st.set_type === 'failure' ? 'F' : String(workNum);
      const typeCls = st.set_type === 'warmup' ? 't-warmup' : st.set_type === 'drop' ? 't-drop' : st.set_type === 'failure' ? 't-failure' : '';
      const ph = prevHints[sIdx];
      const prevTxt = ph ? `${ph.weight_kg}×${ph.reps}${ph.rir != null ? '@' + ph.rir : ''}` : '—';
      return `
        <div class="logger-set-row ${st.completed ? 'done' : ''}" data-ex="${exIdx}" data-set="${sIdx}">
          <span class="mono" style="font-size:0.78rem;color:var(--muted);text-align:center;">${sIdx + 1}</span>
          <button type="button" class="set-type-btn ${typeCls}" title="Cycle set type (Working / Warmup / Drop / Failure)">${typeLabel}</button>
          <button type="button" class="prev-hint-btn" title="Click to autofill from previous session">${prevTxt}</button>
          <input type="number" step="0.5" min="0" max="1000" class="set-kg-in" value="${st.weight_kg > 0 ? st.weight_kg : ''}" placeholder="0" aria-label="Weight kg" />
          <input type="number" step="1" min="0" max="500" class="set-reps-in" value="${st.reps > 0 ? st.reps : ''}" placeholder="0" aria-label="Reps" />
          <input type="number" step="1" min="0" max="10" class="set-rir-in" value="${st.rir}" placeholder="RIR" aria-label="RIR" />
          <button type="button" class="set-done-btn ${st.completed ? 'checked' : ''}" aria-label="Mark set complete">&#10003;</button>
          <button type="button" class="set-del-btn" style="min-height:36px;padding:0;color:#94a3b8;background:transparent;border:none;cursor:pointer;" title="Remove set">&times;</button>
        </div>
      `;
    }).join('');

    const lb = getLoadBasisMeta(ex);
    return `
      <div class="ex-card" data-exidx="${exIdx}">
        <div class="ex-card-head">
          <div style="display:flex;align-items:center;gap:12px;">
            <button type="button" class="ex-thumb-btn" title="Toggle form photos & setup cue">${renderExThumbHtml(ex, false)}</button>
            <div class="ex-mini-svgs" id="exMiniSvg_${exIdx}">${buildMuscleSvgPair('sz-mini', false)}</div>
            <div>
              <div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap;">
                <strong style="font-family:'Space Grotesk',sans-serif;font-size:1.02rem;color:var(--text);">${escHtml(ex.name)}</strong>
                <span class="load-basis-pill ${lb.cls}">${lb.badge}</span>
                ${hasPr ? '<span class="pr-badge">&#127942; PR</span>' : ''}
              </div>
              <div style="font-size:0.75rem;color:var(--muted);margin-top:2px;">${escHtml(ex.equipment || '')} • ${(ex.primary_muscles || []).map(m => STR_MUSCLE_LABELS[m] || m).join(', ')}</div>
            </div>
          </div>
          <div style="display:flex;align-items:center;gap:6px;">
            <button type="button" class="ex-preview-toggle-btn" style="min-height:36px;padding:4px 10px;font-size:0.74rem;color:#7dd3fc;">Form</button>
            <button type="button" class="ex-remove-btn" style="min-height:36px;padding:4px 10px;font-size:0.76rem;color:#f87171;">Remove</button>
          </div>
        </div>
        <div class="ex-logger-preview">${renderPhotoPairHtml(ex)}</div>
        <div class="logger-set-head">
          <span style="text-align:center;">SET</span><span>TYPE</span><span>PREVIOUS</span><span style="text-align:center;">${lb.col}</span><span style="text-align:center;">REPS</span><span style="text-align:center;">RIR</span><span style="text-align:center;">DONE</span><span></span>
        </div>
        ${setRows}
        <div style="margin-top:10px;">
          <button type="button" class="ex-add-set-btn" style="min-height:38px;padding:4px 14px;font-size:0.8rem;">+ Add Set</button>
        </div>
      </div>
    `;
  }).join('');

  strLoggerItems.forEach((item, exIdx) => {
    const ex = strExerciseMap[item.exercise_id];
    colorExerciseScope(document.getElementById(`exMiniSvg_${exIdx}`), ex);
  });

  root.querySelectorAll('.ex-thumb-btn, .ex-preview-toggle-btn').forEach(btn => {
    btn.addEventListener('click', () => {
      const preview = btn.closest('.ex-card').querySelector('.ex-logger-preview');
      if (preview) preview.classList.toggle('open');
    });
  });

  root.querySelectorAll('.ex-remove-btn').forEach(btn => {
    btn.addEventListener('click', () => {
      const exIdx = parseInt(btn.closest('.ex-card').getAttribute('data-exidx'), 10);
      strLoggerItems.splice(exIdx, 1);
      renderLoggerExercises();
    });
  });

  root.querySelectorAll('.ex-add-set-btn').forEach(btn => {
    btn.addEventListener('click', () => {
      const exIdx = parseInt(btn.closest('.ex-card').getAttribute('data-exidx'), 10);
      const sets = strLoggerItems[exIdx].sets;
      const last = sets[sets.length - 1];
      sets.push({
        set_type: 'working',
        weight_kg: last ? last.weight_kg : 0,
        reps: last ? last.reps : 8,
        rir: last ? last.rir : 2,
        completed: false,
        notes: '',
      });
      renderLoggerExercises();
    });
  });

  const cycleOrder = ['working', 'warmup', 'drop', 'failure'];
  root.querySelectorAll('.logger-set-row').forEach(row => {
    const exIdx = parseInt(row.getAttribute('data-ex'), 10);
    const sIdx = parseInt(row.getAttribute('data-set'), 10);
    const st = strLoggerItems[exIdx].sets[sIdx];
    const prevHints = ((strAnalytics && strAnalytics.previous_by_exercise) || {})[strLoggerItems[exIdx].exercise_id] || [];

    row.querySelector('.set-type-btn').addEventListener('click', () => {
      st.set_type = cycleOrder[(cycleOrder.indexOf(st.set_type) + 1) % cycleOrder.length];
      renderLoggerExercises();
    });
    row.querySelector('.prev-hint-btn').addEventListener('click', () => {
      const ph = prevHints[sIdx];
      if (!ph) return;
      st.weight_kg = ph.weight_kg;
      st.reps = ph.reps;
      if (ph.rir != null) st.rir = ph.rir;
      renderLoggerExercises();
    });
    const kgIn = row.querySelector('.set-kg-in');
    const repsIn = row.querySelector('.set-reps-in');
    const rirIn = row.querySelector('.set-rir-in');
    [kgIn, repsIn, rirIn].forEach(el => {
      el.addEventListener('focus', () => el.select());
    });
    kgIn.addEventListener('input', (e) => { st.weight_kg = parseFloat(e.target.value) || 0; computeLiveSummary(); });
    kgIn.addEventListener('blur', (e) => { e.target.value = st.weight_kg > 0 ? String(st.weight_kg) : ''; });
    repsIn.addEventListener('input', (e) => { st.reps = parseInt(e.target.value, 10) || 0; computeLiveSummary(); });
    repsIn.addEventListener('blur', (e) => { e.target.value = st.reps > 0 ? String(st.reps) : ''; });
    rirIn.addEventListener('input', (e) => { st.rir = e.target.value === '' ? '' : parseInt(e.target.value, 10); });
    rirIn.addEventListener('blur', (e) => { e.target.value = st.rir === '' || st.rir == null || Number.isNaN(st.rir) ? '' : String(st.rir); });
    row.querySelector('.set-done-btn').addEventListener('click', () => {
      st.completed = !st.completed;
      if (st.completed && (st.set_type === 'working' || st.set_type === 'failure')) {
        const nextSet = strLoggerItems[exIdx].sets[sIdx + 1];
        if (!nextSet || nextSet.set_type !== 'drop') startRestTimer(90);
      }
      renderLoggerExercises();
    });
    row.querySelector('.set-del-btn').addEventListener('click', () => {
      strLoggerItems[exIdx].sets.splice(sIdx, 1);
      renderLoggerExercises();
    });
  });

  computeLiveSummary();
}

function addExerciseToLogger(exerciseId) {
  const prevHints = ((strAnalytics && strAnalytics.previous_by_exercise) || {})[exerciseId] || [];
  const first = prevHints[0];
  strLoggerItems.push({
    exercise_id: exerciseId,
    sets: [
      { set_type: 'working', weight_kg: first ? first.weight_kg : 0, reps: first ? first.reps : 8, rir: first && first.rir != null ? first.rir : 2, completed: false, notes: '' },
    ],
  });
  renderLoggerExercises();
}

function renderExerciseLibrary() {
  const listEl = document.getElementById('strLibList');
  const countPill = document.getElementById('strLibCountPill');
  if (!listEl) return;
  const q = (document.getElementById('strLibSearch')?.value || '').trim().toLowerCase();
  const muscleFilter = document.getElementById('strLibMuscleFilter')?.value || '';

  const filtered = strExercises.filter(ex => {
    if (strLibEquip !== 'all' && ex.equipment !== strLibEquip) return false;
    if (muscleFilter && !(ex.primary_muscles || []).includes(muscleFilter) && !(ex.secondary_muscles || []).includes(muscleFilter)) return false;
    if (q) {
      const hay = [ex.name, ...(ex.aliases || [])].join(' ').toLowerCase();
      if (!hay.includes(q)) return false;
    }
    return true;
  });
  if (muscleFilter) {
    filtered.sort((a, b) => {
      const aPri = (a.primary_muscles || []).includes(muscleFilter) ? 0 : 1;
      const bPri = (b.primary_muscles || []).includes(muscleFilter) ? 0 : 1;
      return aPri - bPri || String(a.name).localeCompare(String(b.name));
    });
  }

  if (countPill) countPill.textContent = `${filtered.length}`;
  if (!filtered.length) {
    listEl.innerHTML = `<div style="font-size:0.84rem;color:var(--muted);padding:12px;">No matching exercises found.</div>`;
    return;
  }
  if (!strLibSelectedExId || !filtered.some(e => e.id === strLibSelectedExId)) {
    strLibSelectedExId = filtered[0].id;
  }
  listEl.innerHTML = filtered.map(ex => {
    const lb = getLoadBasisMeta(ex);
    return `
    <div class="lib-item ${ex.id === strLibSelectedExId ? 'active' : ''}" data-exid="${escHtml(ex.id)}">
      <div style="display:flex;align-items:center;gap:10px;min-width:0;">
        ${renderExThumbHtml(ex, true)}
        <div style="min-width:0;">
          <div style="font-weight:600;font-size:0.88rem;color:var(--text);display:flex;align-items:center;gap:6px;flex-wrap:wrap;">
            <span>${escHtml(ex.name)}</span>
            <span class="load-basis-pill ${lb.cls}">${lb.badge}</span>
            ${ex.is_custom ? '<span class="pill" style="font-size:0.65rem;">Custom</span>' : ''}
          </div>
          <div style="font-size:0.74rem;color:var(--muted);margin-top:2px;">${escHtml(ex.equipment)} • ${(ex.primary_muscles || []).map(m => STR_MUSCLE_LABELS[m] || m).join(', ')}</div>
        </div>
      </div>
      <div style="display:flex;gap:6px;align-items:center;">
        ${ex.is_custom ? `<button type="button" class="lib-del-custom" data-exid="${escHtml(ex.id)}" style="min-height:34px;padding:2px 8px;font-size:0.72rem;color:#f87171;">Del</button>` : ''}
      </div>
    </div>
  `;
  }).join('');

  listEl.querySelectorAll('.lib-item').forEach(el => {
    const id = el.getAttribute('data-exid');
    el.addEventListener('mouseenter', () => updateLibPreview(id));
    el.addEventListener('click', () => {
      strLibSelectedExId = id;
      listEl.querySelectorAll('.lib-item').forEach(x => x.classList.toggle('active', x.getAttribute('data-exid') === id));
      updateLibPreview(id);
    });
  });
  listEl.querySelectorAll('.lib-del-custom').forEach(btn => {
    btn.addEventListener('click', async (e) => {
      e.stopPropagation();
      const id = btn.getAttribute('data-exid');
      if (!confirm('Delete this custom exercise?')) return;
      const res = await fetch(`/api/strength/exercises/${encodeURIComponent(id)}`, { method: 'DELETE' });
      if (res.ok) await loadStrengthExercises();
    });
  });
  updateLibPreview(strLibSelectedExId);
}

function updateLibPreview(exId) {
  const ex = strExerciseMap[exId];
  if (!ex) return;
  document.getElementById('strLibPrevName').textContent = ex.name;
  document.getElementById('strLibPrevMeta').textContent = `${ex.equipment} · ${ex.movement_pattern}`;
  const formEl = document.getElementById('strLibPrevForm');
  if (formEl) formEl.innerHTML = renderPhotoPairHtml(ex);
  colorExerciseScope(document.getElementById('strLibPreviewSvgs'), ex);
  const pChips = (ex.primary_muscles || []).map(m => `<span class="m-chip-primary">${escHtml(STR_MUSCLE_LABELS[m] || m)} (1.0×)</span>`).join(' ');
  const sChips = (ex.secondary_muscles || []).map(m => `<span class="m-chip-secondary">${escHtml(STR_MUSCLE_LABELS[m] || m)} (0.5×)</span>`).join(' ');
  document.getElementById('strLibPrevMuscles').innerHTML = `
    <div><div style="font-size:0.7rem;color:var(--muted);margin-bottom:4px;">PRIMARY TARGETS</div><div style="display:flex;flex-wrap:wrap;gap:6px;">${pChips || '—'}</div></div>
    ${sChips ? `<div><div style="font-size:0.7rem;color:var(--muted);margin-bottom:4px;">SECONDARY SYNERGISTS</div><div style="display:flex;flex-wrap:wrap;gap:6px;">${sChips}</div></div>` : ''}
  `;
}

function renderExercisePickerList() {
  const listEl = document.getElementById('exPickerList');
  const q = (document.getElementById('exPickerSearch')?.value || '').trim().toLowerCase();
  const filtered = strExercises.filter(ex => {
    if (!q) return true;
    return [ex.name, ...(ex.aliases || [])].join(' ').toLowerCase().includes(q);
  }).slice(0, 120);
  listEl.innerHTML = filtered.map(ex => {
    const lb = getLoadBasisMeta(ex);
    return `
    <button type="button" class="ex-pick-row" data-exid="${escHtml(ex.id)}" style="display:flex;justify-content:space-between;align-items:center;gap:10px;text-align:left;min-height:46px;padding:6px 10px;border-radius:8px;border:1px solid var(--border);background:rgba(255,255,255,0.02);color:var(--text);cursor:pointer;">
      <span style="display:flex;align-items:center;gap:8px;min-width:0;">
        ${renderExThumbHtml(ex, true)}
        <span style="display:flex;flex-direction:column;gap:2px;min-width:0;">
          <span><strong>${escHtml(ex.name)}</strong> <span style="font-size:0.74rem;color:var(--muted);">(${escHtml(ex.equipment)})</span></span>
          <span><span class="load-basis-pill ${lb.cls}" style="font-size:0.62rem;padding:1px 6px;">${lb.badge}</span></span>
        </span>
      </span>
      <span style="font-size:0.74rem;color:#38bdf8;flex-shrink:0;">+ Add</span>
    </button>
  `;
  }).join('');
  const updatePickerPreview = (ex) => {
    document.getElementById('exPickerPrevTitle').textContent = ex ? ex.name : 'Hover to preview';
    colorExerciseScope(document.getElementById('exPickerPrevSvgs'), ex);
    const imgBox = document.getElementById('exPickerPrevImg');
    if (!imgBox) return;
    if (!ex) {
      imgBox.innerHTML = `<span style="font-size:0.74rem;color:var(--muted);">No preview</span>`;
      return;
    }
    imgBox.innerHTML = `<img src="/static/exercises/${encodeURIComponent(ex.id)}.webp" alt="${escHtml(ex.name)}" loading="lazy" decoding="async" style="width:100%;max-height:190px;object-fit:contain;display:block;" onerror="this.parentElement.innerHTML='<span style=&quot;font-size:0.74rem;color:var(--muted);&quot;>No 3D preview</span>'" />`;
  };
  if (filtered.length) updatePickerPreview(filtered[0]);
  listEl.querySelectorAll('.ex-pick-row').forEach(btn => {
    const id = btn.getAttribute('data-exid');
    btn.addEventListener('mouseenter', () => updatePickerPreview(strExerciseMap[id]));
    btn.addEventListener('click', () => {
      const dlg = document.getElementById('exercisePickerDialog');
      if (dlg && dlg.open) dlg.close();
      addExerciseToLogger(id);
    });
  });
}

function initStrengthControls() {
  document.querySelectorAll('#strengthSubTabs .str-subtab-btn').forEach(btn => {
    btn.addEventListener('click', () => switchStrengthSub(btn.getAttribute('data-strsub')));
  });
  document.getElementById('strWeekPrev').addEventListener('click', () => { strWeekAnchor.setDate(strWeekAnchor.getDate() - 7); loadStrengthData(); });
  document.getElementById('strWeekNext').addEventListener('click', () => { strWeekAnchor.setDate(strWeekAnchor.getDate() + 7); loadStrengthData(); });
  document.getElementById('strWeekToday').addEventListener('click', () => { strWeekAnchor = new Date(); loadStrengthData(); });
  document.getElementById('strNewSessionBtn').addEventListener('click', () => openStrengthLogger());
  document.getElementById('strE1rmSelect').addEventListener('change', (e) => renderE1rmChartFor(e.target.value));

  document.getElementById('rpFilterTrained').addEventListener('click', () => {
    strRpShowAll = false;
    document.getElementById('rpFilterTrained').classList.add('primary');
    document.getElementById('rpFilterAll').classList.remove('primary');
    renderRpLandmarks();
  });
  document.getElementById('rpFilterAll').addEventListener('click', () => {
    strRpShowAll = true;
    document.getElementById('rpFilterAll').classList.add('primary');
    document.getElementById('rpFilterTrained').classList.remove('primary');
    renderRpLandmarks();
  });

  document.querySelectorAll('#strLinkModeSeg .logger-link-btn').forEach(btn => {
    btn.addEventListener('click', () => setLoggerLinkMode(btn.getAttribute('data-linkmode')));
  });
  document.getElementById('strMiWorkoutSelect').addEventListener('change', (e) => {
    const selectedId = e.target.value;
    if (!selectedId) {
      strEditingSessionId = null;
      strLoggerItems = [];
      document.getElementById('strLoggerHeading').textContent = 'Log Strength Session';
      document.getElementById('strSessRpe').value = '';
      document.getElementById('strSessNotes').value = '';
      renderLoggerExercises();
      return;
    }
    const existing = strSessions.find(x => x.session && x.session.mi_sport_record_id === selectedId);
    if (existing) {
      openStrengthLogger({ session: existing.session });
      return;
    }
    const w = cachedWorkouts.find(x => x.id === selectedId);
    if (!w) return;
    openStrengthLogger({ miWorkout: w });
  });

  document.querySelectorAll('.str-rest-preset').forEach(btn => {
    btn.addEventListener('click', () => startRestTimer(parseInt(btn.getAttribute('data-sec'), 10)));
  });
  document.getElementById('strRestMinus').addEventListener('click', () => { strRestRemaining = Math.max(0, strRestRemaining - 15); updateRestDisplay(); });
  document.getElementById('strRestPlus').addEventListener('click', () => { strRestRemaining += 15; updateRestDisplay(); });
  document.getElementById('strRestSkip').addEventListener('click', stopRestTimer);

  document.getElementById('strLoggerResetBtn').addEventListener('click', () => openStrengthLogger());
  document.getElementById('strCancelSessionBtn').addEventListener('click', () => { stopRestTimer(); switchStrengthSub('overview'); });
  document.getElementById('strOpenPickerBtn').addEventListener('click', () => {
    document.getElementById('exPickerSearch').value = '';
    renderExercisePickerList();
    document.getElementById('exercisePickerDialog').showModal();
  });
  document.getElementById('exPickerCloseBtn').addEventListener('click', () => document.getElementById('exercisePickerDialog').close());
  document.getElementById('exPickerSearch').addEventListener('input', renderExercisePickerList);

  document.getElementById('strSaveSessionBtn').addEventListener('click', async () => {
    const statusEl = document.getElementById('strLoggerStatus');
    const title = (document.getElementById('strSessTitle').value || '').trim();
    const date = document.getElementById('strSessDate').value;
    if (!title || !date) { statusEl.textContent = 'Title and date are required.'; statusEl.style.color = '#f87171'; return; }
    const flatSets = [];
    strLoggerItems.forEach((item, exIdx) => {
      item.sets.forEach((st, sIdx) => {
        flatSets.push({
          exercise_id: item.exercise_id,
          exercise_order: exIdx + 1,
          set_order: sIdx + 1,
          set_type: st.set_type || 'working',
          weight_kg: Number(st.weight_kg) || 0,
          reps: parseInt(st.reps, 10) || 0,
          rir: st.rir !== '' && st.rir != null ? parseInt(st.rir, 10) : null,
          rest_seconds: null,
          completed: !!st.completed,
          notes: st.notes || '',
        });
      });
    });
    const durRaw = document.getElementById('strSessDur').value;
    const rpeRaw = document.getElementById('strSessRpe').value;
    const miId = strLinkMode === 'mi' ? (document.getElementById('strMiWorkoutSelect').value || null) : null;
    const payload = {
      date,
      title,
      mi_sport_record_id: miId,
      duration_min: durRaw !== '' ? parseInt(durRaw, 10) : null,
      session_rpe: rpeRaw !== '' ? parseInt(rpeRaw, 10) : null,
      notes: document.getElementById('strSessNotes').value || '',
      sets: flatSets,
    };
    const saveBtn = document.getElementById('strSaveSessionBtn');
    const url = strEditingSessionId ? `/api/strength/sessions/${encodeURIComponent(strEditingSessionId)}` : '/api/strength/sessions';
    const method = strEditingSessionId ? 'PUT' : 'POST';
    statusEl.textContent = 'Saving...';
    statusEl.style.color = 'var(--muted)';
    if (saveBtn) saveBtn.disabled = true;
    try {
      const res = await fetch(url, { method, headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(payload) });
      if (!res.ok) {
        const err = await res.json().catch(() => ({}));
        statusEl.textContent = err.error || 'Failed to save session.';
        statusEl.style.color = '#f87171';
        return;
      }
      stopRestTimer();
      strEditingSessionId = null;
      statusEl.textContent = '';
      strWeekAnchor = new Date(date + 'T12:00:00');
      await Promise.all([
        loadStrengthData(),
        typeof loadWorkouts === 'function' ? loadWorkouts() : Promise.resolve(),
        typeof loadDashboard === 'function' ? loadDashboard(document.getElementById('dateSelect')?.value || '') : Promise.resolve(),
      ]);
      switchStrengthSub('overview');
    } catch (err) {
      statusEl.textContent = `Save error: ${err.message || err}`;
      statusEl.style.color = '#f87171';
    } finally {
      if (saveBtn) saveBtn.disabled = false;
    }
  });

  // Library filters & Custom Exercise modal
  const mf = document.getElementById('strLibMuscleFilter');
  mf.innerHTML = '<option value="">All Muscles (16)</option>' + STR_MUSCLES.map(m => `<option value="${m.key}">${m.label}</option>`).join('');
  mf.addEventListener('change', renderExerciseLibrary);
  document.getElementById('strLibSearch').addEventListener('input', renderExerciseLibrary);
  document.getElementById('strLibEquipChips').innerHTML = STR_EQUIPMENTS.map(eq => `
    <button type="button" class="lib-eq-chip" data-eq="${eq}" style="min-height:36px;padding:4px 12px;border-radius:999px;font-size:0.76rem;cursor:pointer;background:${eq === 'all' ? 'rgba(6,182,212,0.18)' : 'rgba(255,255,255,0.03)'};color:${eq === 'all' ? '#38bdf8' : 'var(--muted)'};border:1px solid ${eq === 'all' ? 'rgba(6,182,212,0.45)' : 'var(--border)'};">${eq === 'all' ? 'All Equipment' : eq.charAt(0).toUpperCase() + eq.slice(1)}</button>
  `).join('');
  document.querySelectorAll('.lib-eq-chip').forEach(btn => {
    btn.addEventListener('click', () => {
      strLibEquip = btn.getAttribute('data-eq');
      document.querySelectorAll('.lib-eq-chip').forEach(b => {
        const on = b.getAttribute('data-eq') === strLibEquip;
        b.style.background = on ? 'rgba(6,182,212,0.18)' : 'rgba(255,255,255,0.03)';
        b.style.color = on ? '#38bdf8' : 'var(--muted)';
        b.style.borderColor = on ? 'rgba(6,182,212,0.45)' : 'var(--border)';
      });
      renderExerciseLibrary();
    });
  });
  document.getElementById('strLibAddToLoggerBtn').addEventListener('click', () => {
    if (!strLibSelectedExId) return;
    addExerciseToLogger(strLibSelectedExId);
    switchStrengthSub('logger');
  });

  const mkChecks = (cls) => STR_MUSCLES.map(m => `<label style="display:flex;align-items:center;gap:4px;cursor:pointer;"><input type="checkbox" class="${cls}" value="${m.key}" /> ${m.label}</label>`).join('');
  document.getElementById('cePrimaryChecks').innerHTML = mkChecks('ce-prim-cb');
  document.getElementById('ceSecondaryChecks').innerHTML = mkChecks('ce-sec-cb');
  document.getElementById('strOpenCustomExBtn').addEventListener('click', () => {
    document.getElementById('customExerciseForm').reset();
    document.getElementById('ceStatus').textContent = '';
    document.getElementById('customExerciseDialog').showModal();
  });
  document.getElementById('customExCloseBtn').addEventListener('click', () => document.getElementById('customExerciseDialog').close());
  document.getElementById('customExerciseForm').addEventListener('submit', async (e) => {
    e.preventDefault();
    const st = document.getElementById('ceStatus');
    const primary = [...document.querySelectorAll('.ce-prim-cb:checked')].map(c => c.value);
    const secondary = [...document.querySelectorAll('.ce-sec-cb:checked')].map(c => c.value).filter(m => !primary.includes(m));
    if (!primary.length) { st.textContent = 'Select at least 1 primary muscle.'; return; }
    const aliases = (document.getElementById('ceAliases').value || '').split(',').map(s => s.trim()).filter(Boolean);
    const payload = {
      name: document.getElementById('ceName').value.trim(),
      equipment: document.getElementById('ceEquip').value,
      movement_pattern: document.getElementById('cePattern').value,
      primary_muscles: primary,
      secondary_muscles: secondary,
      aliases,
      load_basis: document.getElementById('ceLoadBasis').value,
      setup_cue: document.getElementById('ceSetupCue').value.trim(),
    };
    const res = await fetch('/api/strength/exercises', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(payload) });
    if (!res.ok) {
      const err = await res.json().catch(() => ({}));
      st.textContent = err.error || 'Failed to create exercise.';
      return;
    }
    document.getElementById('customExerciseDialog').close();
    await loadStrengthExercises();
  });
}
