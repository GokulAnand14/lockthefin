import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  AppRules,
  DURATIONS,
  SUBJECTS,
  UiStateSnapshot,
} from "./types";

type NavTab = "focus" | "log" | "rules" | "settings";

function formatClock(totalSeconds: number): string {
  const s = Math.max(0, Math.floor(totalSeconds));
  const m = Math.floor(s / 60);
  const rem = s % 60;
  return `${String(m).padStart(2, "0")}:${String(rem).padStart(2, "0")}`;
}

function breakCost(minutes: number): number {
  return Math.max(1, Math.floor((minutes + 7) / 8));
}

export default function App() {
  const [state, setState] = useState<UiStateSnapshot | null>(null);
  const [tab, setTab] = useState<NavTab>("focus");
  const [selectedSubject, setSelectedSubject] = useState<string>("physics");
  const [selectedMinutes, setSelectedMinutes] = useState<number>(45);

  const [jeeDateDraft, setJeeDateDraft] = useState<string>("");
  const [goalMinutesDraft, setGoalMinutesDraft] = useState<number>(480);
  const [warningSecsDraft, setWarningSecsDraft] = useState<number>(10);
  const [strictYtDraft, setStrictYtDraft] = useState<boolean>(true);
  const [alwaysGuardDraft, setAlwaysGuardDraft] = useState<boolean>(false);

  useEffect(() => {
    invoke<UiStateSnapshot>("get_state")
      .then((initial) => {
        setState(initial);
        setJeeDateDraft(initial.settings.jee_date);
        setGoalMinutesDraft(initial.settings.daily_goal_minutes);
        setWarningSecsDraft(initial.settings.warning_seconds);
        setStrictYtDraft(initial.settings.strict_youtube);
        setAlwaysGuardDraft(initial.settings.always_guard);
      })
      .catch(console.error);

    const unlistenPromise = listen<UiStateSnapshot>("state-update", (event) => {
      setState(event.payload);
    });

    return () => {
      unlistenPromise.then((unlisten) => unlisten());
    };
  }, []);

  // Automatically bring Focus view forward when an intervention triggers
  useEffect(() => {
    if (state?.intervention && tab !== "focus") {
      setTab("focus");
    }
  }, [state?.intervention, tab]);

  if (!state) {
    return (
      <div className="flex h-full items-center justify-center bg-[#0A0B0D] text-xs tracking-widest text-[#7B8290] uppercase">
        Loading local store
      </div>
    );
  }

  const daysText =
    state.days_until_jee > 0
      ? `${state.days_until_jee}d to JEE`
      : state.days_until_jee === 0
      ? "Exam day"
      : "Sprint complete";

  const detectorDotColor =
    state.detector.class === "productive"
      ? "bg-emerald-400"
      : state.detector.class === "distraction"
      ? "bg-[#E05252]"
      : "bg-[#525866]";

  const goalPct = Math.min(
    100,
    Math.round(
      (state.today.total_study_minutes /
        Math.max(1, state.settings.daily_goal_minutes)) *
        100
    )
  );

  async function runCmd(cmd: string, args?: Record<string, unknown>) {
    try {
      const next = await invoke<UiStateSnapshot>(cmd, args);
      setState(next);
    } catch (err) {
      console.error(cmd, err);
    }
  }

  if (state.mini_mode && !state.intervention) {
    return (
      <MiniCornerTimer
        state={state}
        selectedSubject={selectedSubject}
        selectedMinutes={selectedMinutes}
        onUnpin={() => runCmd("set_mini_mode", { enabled: false })}
        onStartIdle={() =>
          runCmd("start_focus", {
            subject: selectedSubject,
            minutes: selectedMinutes,
          })
        }
      />
    );
  }

  return (
    <div className="flex h-full flex-col border border-white/[0.06] bg-[#0A0B0D] text-[#EDEFF2]">
      {/* Custom Frameless Titlebar */}
      <header
        data-tauri-drag-region
        className="flex h-11 shrink-0 items-center justify-between border-b border-white/[0.06] px-5"
      >
        <div
          data-tauri-drag-region
          className="flex items-center gap-2.5 text-[13px]"
        >
          <span
            className={`h-1.5 w-1.5 rounded-full ${
              state.intervention
                ? "bg-[#E05252]"
                : state.active_session
                ? "bg-[#E5A93C]"
                : "bg-[#7B8290]"
            }`}
          />
          <span className="font-medium tracking-tight text-[#EDEFF2]">
            lockthefin
          </span>
          <span className="text-white/15">/</span>
          <span className="font-mono-num text-xs text-[#E5A93C]">
            {daysText}
          </span>
        </div>

        <nav className="flex items-center gap-6">
          {(
            [
              ["focus", "Focus"],
              ["log", "Log"],
              ["rules", "Rules"],
              ["settings", "Settings"],
            ] as const
          ).map(([id, label]) => {
            const active = tab === id;
            return (
              <button
                key={id}
                onClick={() => setTab(id)}
                className={`relative py-3 text-[12.5px] font-medium transition-colors duration-150 focus:outline-none ${
                  active
                    ? "text-[#EDEFF2]"
                    : "text-[#7B8290] hover:text-[#EDEFF2]"
                }`}
              >
                {label}
                {active && (
                  <span className="absolute right-0 bottom-0 left-0 h-[1.5px] bg-[#E5A93C]" />
                )}
              </button>
            );
          })}
        </nav>

        <div className="flex items-center gap-1">
          <button
            onClick={() => runCmd("set_mini_mode", { enabled: true })}
            title="Pin timer to corner (always on top)"
            className="flex h-7 w-7 items-center justify-center rounded text-[#7B8290] transition hover:bg-white/[0.06] hover:text-[#E5A93C]"
          >
            <svg width="12" height="12" viewBox="0 0 12 12" fill="none">
              <path
                d="M7.5 2L10 4.5L7.5 7L6.5 9.5L4.5 7.5L2 10M4.5 7.5L2.5 5.5L5 4.5L7.5 2Z"
                stroke="currentColor"
                strokeWidth="1.15"
                strokeLinecap="round"
                strokeLinejoin="round"
              />
            </svg>
          </button>
          <button
            onClick={() => invoke("minimize_window")}
            title="Minimize"
            className="flex h-7 w-7 items-center justify-center rounded text-[#7B8290] transition hover:bg-white/[0.06] hover:text-[#EDEFF2]"
          >
            <svg width="12" height="12" viewBox="0 0 12 12" fill="none">
              <path
                d="M2.5 6H9.5"
                stroke="currentColor"
                strokeWidth="1.25"
                strokeLinecap="round"
              />
            </svg>
          </button>
          <button
            onClick={() => invoke("hide_to_tray")}
            title="Hide to tray"
            className="flex h-7 w-7 items-center justify-center rounded text-[#7B8290] transition hover:bg-white/[0.06] hover:text-[#EDEFF2]"
          >
            <svg width="12" height="12" viewBox="0 0 12 12" fill="none">
              <path
                d="M3 3L9 9M9 3L3 9"
                stroke="currentColor"
                strokeWidth="1.25"
                strokeLinecap="round"
              />
            </svg>
          </button>
        </div>
      </header>

      {/* Quiet Toast Status Line */}
      {state.status && !state.intervention && (
        <div
          className={`flex shrink-0 items-center justify-between border-b border-white/[0.06] px-6 py-2 text-xs ${
            state.status.is_error
              ? "bg-[#E05252]/10 text-[#F4A6A6]"
              : "bg-[#121418] text-[#A8B0BE]"
          }`}
        >
          <span>{state.status.text}</span>
          <button
            onClick={() => runCmd("clear_status")}
            className="text-[#7B8290] hover:text-[#EDEFF2]"
          >
            Dismiss
          </button>
        </div>
      )}

      {/* Main Content */}
      <main className="flex-1 overflow-y-auto px-8 py-6">
        {tab === "focus" && (
          <FocusView
            state={state}
            selectedSubject={selectedSubject}
            setSelectedSubject={setSelectedSubject}
            selectedMinutes={selectedMinutes}
            setSelectedMinutes={setSelectedMinutes}
            onStart={() =>
              runCmd("start_focus", {
                subject: selectedSubject,
                minutes: selectedMinutes,
              })
            }
            onEndEarly={() => runCmd("end_focus_early")}
            onBreak={(mins) => runCmd("start_break", { minutes: mins })}
            onFinishBreak={() =>
              runCmd("finish_break_early", {
                subject: selectedSubject,
                minutes: selectedMinutes,
              })
            }
            onResisted={() => runCmd("mark_resisted")}
            onAllowLecture={() => runCmd("allow_lecture_once")}
            onPinCorner={() => runCmd("set_mini_mode", { enabled: true })}
          />
        )}

        {tab === "log" && <LogView state={state} />}

        {tab === "rules" && (
          <RulesView
            rules={state.settings.rules}
            onSave={(rules) => runCmd("update_rules", { rules })}
          />
        )}

        {tab === "settings" && (
          <SettingsView
            jeeDate={jeeDateDraft}
            setJeeDate={setJeeDateDraft}
            goalMinutes={goalMinutesDraft}
            setGoalMinutes={setGoalMinutesDraft}
            warningSecs={warningSecsDraft}
            setWarningSecs={setWarningSecsDraft}
            strictYt={strictYtDraft}
            setStrictYt={setStrictYtDraft}
            alwaysGuard={alwaysGuardDraft}
            setAlwaysGuard={setAlwaysGuardDraft}
            onSave={() =>
              runCmd("update_settings", {
                jeeDate: jeeDateDraft,
                dailyGoalMinutes: goalMinutesDraft,
                warningSeconds: warningSecsDraft,
                strictYoutube: strictYtDraft,
                alwaysGuard: alwaysGuardDraft,
              })
            }
          />
        )}
      </main>

      {/* Hairline Telemetry Footer */}
      <footer className="flex h-9 shrink-0 items-center justify-between border-t border-white/[0.06] px-5 text-[11.5px] text-[#7B8290]">
        <div className="flex min-w-0 items-center gap-2 pr-4">
          <span className={`h-1.5 w-1.5 shrink-0 rounded-full ${detectorDotColor}`} />
          <span className="truncate font-mono-num">
            {state.detector.exe_name || "Desktop"} · {state.detector.label}
          </span>
        </div>
        <div className="flex shrink-0 items-center gap-3 font-mono-num">
          <span>
            {state.today.total_study_minutes}/{state.settings.daily_goal_minutes}m ({goalPct}%)
          </span>
          <span className="text-white/15">·</span>
          <span>{state.wallet.tokens_balance} tokens</span>
          <span className="text-white/15">·</span>
          <span>{state.wallet.current_streak_days}d streak</span>
        </div>
      </footer>
    </div>
  );
}

function FocusView({
  state,
  selectedSubject,
  setSelectedSubject,
  selectedMinutes,
  setSelectedMinutes,
  onStart,
  onEndEarly,
  onBreak,
  onFinishBreak,
  onResisted,
  onAllowLecture,
  onPinCorner,
}: {
  state: UiStateSnapshot;
  selectedSubject: string;
  setSelectedSubject: (s: string) => void;
  selectedMinutes: number;
  setSelectedMinutes: (m: number) => void;
  onStart: () => void;
  onEndEarly: () => void;
  onBreak: (mins: number) => void;
  onFinishBreak: () => void;
  onResisted: () => void;
  onAllowLecture: () => void;
  onPinCorner: () => void;
}) {
  // 1. Intervention Takeover
  if (state.intervention) {
    const iv = state.intervention;
    const pct = Math.max(
      0,
      Math.min(100, (iv.remaining_seconds / Math.max(1, iv.total_seconds)) * 100)
    );
    return (
      <div className="flex h-full flex-col items-center justify-center text-center">
        <p className="text-[11px] font-medium tracking-[0.2em] text-[#E05252] uppercase">
          Distraction detected
        </p>

        <div className="font-mono-num mt-4 text-7xl font-light tracking-[-0.04em] text-[#EDEFF2]">
          {iv.remaining_seconds}s
        </div>

        <div className="mt-5 h-[2px] w-72 overflow-hidden rounded-full bg-white/[0.08]">
          <div
            className="h-full bg-[#E05252] transition-[width] duration-300 ease-out"
            style={{ width: `${pct}%` }}
          />
        </div>

        <p className="mt-6 max-w-md truncate text-sm font-medium text-[#EDEFF2]">
          {iv.target_name}
        </p>
        <p className="mt-1 max-w-md text-xs text-[#7B8290]">{iv.reason}</p>

        <div className="mt-8 flex items-center gap-3">
          <button
            onClick={onResisted}
            className="rounded-lg bg-[#EDEFF2] px-5 py-2.5 text-xs font-medium text-[#0A0B0D] transition hover:bg-white"
          >
            I closed it
          </button>
          {iv.allow_once_candidate && (
            <button
              onClick={onAllowLecture}
              className="rounded-lg border border-white/10 bg-[#121418] px-4 py-2.5 text-xs font-medium text-[#EDEFF2] transition hover:border-white/20 hover:bg-[#191C22]"
            >
              Allow lecture once
            </button>
          )}
        </div>
      </div>
    );
  }

  // 2. Active Study Session
  if (state.active_session) {
    const s = state.active_session;
    const pct = Math.max(0, Math.min(100, s.progress_ratio * 100));
    return (
      <div className="flex h-full flex-col items-center justify-center text-center">
        <p className="text-[11px] font-medium tracking-[0.2em] text-[#E5A93C] uppercase">
          {s.subject_label} · {s.planned_minutes} min block
        </p>

        <div className="font-mono-num mt-4 text-[84px] leading-none font-light tracking-[-0.04em] text-[#EDEFF2]">
          {formatClock(s.remaining_seconds)}
        </div>

        <div className="mt-7 h-[2px] w-80 overflow-hidden rounded-full bg-white/[0.08]">
          <div
            className="h-full bg-[#E5A93C] transition-[width] duration-500 ease-out"
            style={{ width: `${pct}%` }}
          />
        </div>

        <div className="mt-4 flex items-center gap-4 text-xs text-[#7B8290]">
          <span>Distractions hit: {s.distractions_hit}</span>
          <span className="text-white/15">·</span>
          <span>Integrity {state.today.integrity_percent}%</span>
        </div>

        <div className="mt-8 flex items-center gap-5">
          <button
            onClick={onPinCorner}
            className="rounded-lg border border-white/10 bg-[#121418] px-4 py-2 text-xs font-medium text-[#EDEFF2] transition hover:border-white/20 hover:bg-[#191C22]"
          >
            Pin to corner
          </button>
          <button
            onClick={onEndEarly}
            className="text-xs text-[#7B8290] transition hover:text-[#E05252]"
          >
            End block early
          </button>
        </div>
      </div>
    );
  }

  // 3. Earned Break
  if (state.active_break) {
    const b = state.active_break;
    return (
      <div className="flex h-full flex-col items-center justify-center text-center">
        <p className="text-[11px] font-medium tracking-[0.2em] text-emerald-400 uppercase">
          Earned break · {b.duration_minutes} min unlocked
        </p>
        <div className="font-mono-num mt-4 text-[80px] leading-none font-light tracking-[-0.04em] text-[#EDEFF2]">
          {formatClock(b.remaining_seconds)}
        </div>
        <p className="mt-4 text-xs text-[#7B8290]">
          Games and YouTube stay unlocked until the clock hits zero.
        </p>
        <div className="mt-8 flex items-center gap-4">
          <button
            onClick={onPinCorner}
            className="rounded-lg border border-white/10 bg-[#121418] px-4 py-2.5 text-xs font-medium text-[#EDEFF2] transition hover:bg-[#191C22]"
          >
            Pin to corner
          </button>
          <button
            onClick={onFinishBreak}
            className="text-xs text-[#7B8290] transition hover:text-[#EDEFF2]"
          >
            Return to study early
          </button>
        </div>
      </div>
    );
  }

  // 4. Idle Ready State
  return (
    <div className="flex h-full flex-col items-center justify-center text-center">
      {/* Subject Selector */}
      <div className="flex flex-wrap items-center justify-center gap-1.5">
        {SUBJECTS.map((subj) => {
          const active = selectedSubject === subj.key;
          return (
            <button
              key={subj.key}
              onClick={() => setSelectedSubject(subj.key)}
              className={`rounded-md px-3 py-1.5 text-xs font-medium transition ${
                active
                  ? "border border-white/10 bg-[#191C22] text-[#EDEFF2]"
                  : "border border-transparent text-[#7B8290] hover:text-[#EDEFF2]"
              }`}
            >
              {subj.label}
            </button>
          );
        })}
      </div>

      {/* Chronograph Preview */}
      <div className="font-mono-num mt-6 text-[84px] leading-none font-light tracking-[-0.04em] text-[#EDEFF2]">
        {formatClock(selectedMinutes * 60)}
      </div>

      {/* Duration Selector */}
      <div className="mt-5 flex items-center gap-2">
        {DURATIONS.map((mins) => {
          const active = selectedMinutes === mins;
          return (
            <button
              key={mins}
              onClick={() => setSelectedMinutes(mins)}
              className={`font-mono-num rounded-md px-2.5 py-1 text-xs transition ${
                active
                  ? "text-[#E5A93C]"
                  : "text-[#7B8290] hover:text-[#EDEFF2]"
              }`}
            >
              {mins}m
            </button>
          );
        })}
      </div>

      {/* Primary Action + Quiet Break Spend */}
      <div className="mt-8 flex items-center gap-4">
        <button
          onClick={onStart}
          className="rounded-lg bg-[#EDEFF2] px-6 py-2.5 text-xs font-semibold tracking-wide text-[#0A0B0D] transition hover:bg-white active:scale-[0.99]"
        >
          Start lock-in
        </button>

        {[15, 30].map((bMins) => {
          const cost = breakCost(bMins);
          const canAfford = state.wallet.tokens_balance >= cost;
          return (
            <button
              key={bMins}
              onClick={() => onBreak(bMins)}
              className={`font-mono-num text-xs transition ${
                canAfford
                  ? "text-[#7B8290] hover:text-[#EDEFF2]"
                  : "text-[#7B8290]/40"
              }`}
            >
              {bMins}m break ({cost}t)
            </button>
          );
        })}
      </div>
    </div>
  );
}

function LogView({ state }: { state: UiStateSnapshot }) {
  const maxSubjectMins = Math.max(
    60,
    ...state.today.subject_minutes.map((s) => s.minutes)
  );

  return (
    <div className="mx-auto max-w-2xl space-y-7">
      {/* Inline Metrics Strip */}
      <div className="grid grid-cols-5 border-b border-white/[0.06] pb-5">
        {[
          ["Study", `${state.today.total_study_minutes}m`],
          ["Blocks", String(state.today.completed_blocks)],
          ["Resisted", String(state.today.resisted_count)],
          ["Closed", String(state.today.auto_closed_count)],
          ["Integrity", `${state.today.integrity_percent}%`],
        ].map(([label, val]) => (
          <div key={label}>
            <div className="text-[11px] text-[#7B8290] uppercase tracking-wider">
              {label}
            </div>
            <div className="font-mono-num mt-1 text-xl font-normal text-[#EDEFF2]">
              {val}
            </div>
          </div>
        ))}
      </div>

      {/* Subject Breakdown */}
      <div>
        <h2 className="text-xs font-medium tracking-wider text-[#7B8290] uppercase">
          Subject distribution
        </h2>
        <div className="mt-3 space-y-3">
          {state.today.subject_minutes.map((item) => {
            const widthPct = Math.min(100, (item.minutes / maxSubjectMins) * 100);
            return (
              <div key={item.key} className="flex items-center gap-4 text-xs">
                <span className="w-24 text-[#EDEFF2]">{item.label}</span>
                <div className="h-[3px] flex-1 overflow-hidden rounded-full bg-white/[0.06]">
                  <div
                    className="h-full bg-[#E5A93C] transition-[width] duration-300"
                    style={{ width: `${widthPct}%` }}
                  />
                </div>
                <span className="font-mono-num w-14 text-right text-[#7B8290]">
                  {item.minutes}m
                </span>
              </div>
            );
          })}
        </div>
      </div>

      {/* Interventions */}
      <div>
        <h2 className="text-xs font-medium tracking-wider text-[#7B8290] uppercase">
          Recent interventions
        </h2>
        {state.today.recent_interventions.length === 0 ? (
          <p className="mt-3 text-xs text-[#7B8290]">
            No distractions triggered today.
          </p>
        ) : (
          <div className="mt-3 divide-y divide-white/[0.05] border-t border-b border-white/[0.05]">
            {state.today.recent_interventions.map((rec, idx) => (
              <div
                key={`${rec.timestamp}-${idx}`}
                className="flex items-center justify-between py-2 text-xs"
              >
                <div className="flex min-w-0 items-center gap-3 pr-4">
                  <span className="font-mono-num text-[#7B8290]">
                    {rec.timestamp}
                  </span>
                  <span className="truncate text-[#EDEFF2]">
                    {rec.target_name}
                  </span>
                </div>
                <span
                  className={`font-mono-num shrink-0 ${
                    rec.action_taken === "resisted"
                      ? "text-emerald-400"
                      : rec.action_taken === "auto_closed"
                      ? "text-[#E05252]"
                      : "text-[#7B8290]"
                  }`}
                >
                  {rec.action_taken}
                </span>
              </div>
            ))}
          </div>
        )}
      </div>

      <p className="font-mono-num truncate pt-2 text-[11px] text-[#7B8290]/70">
        Local store · {state.db_path}
      </p>
    </div>
  );
}

function RulesView({
  rules,
  onSave,
}: {
  rules: AppRules;
  onSave: (next: AppRules) => void;
}) {
  return (
    <div className="mx-auto max-w-2xl space-y-6 pb-4">
      <RuleSection
        title="Blocked apps (.exe)"
        placeholder="gta5.exe"
        items={rules.blocked_processes}
        onChange={(blocked_processes) =>
          onSave({ ...rules, blocked_processes })
        }
      />
      <RuleSection
        title="Blocked domains"
        placeholder="instagram.com"
        items={rules.blocked_domains}
        onChange={(blocked_domains) => onSave({ ...rules, blocked_domains })}
      />
      <RuleSection
        title="JEE YouTube allow keywords"
        placeholder="electrostatics"
        items={rules.youtube_study_allow_keywords}
        onChange={(youtube_study_allow_keywords) =>
          onSave({ ...rules, youtube_study_allow_keywords })
        }
      />
      <RuleSection
        title="YouTube distraction keywords"
        placeholder="vlog"
        items={rules.youtube_block_keywords}
        onChange={(youtube_block_keywords) =>
          onSave({ ...rules, youtube_block_keywords })
        }
      />
    </div>
  );
}

function RuleSection({
  title,
  placeholder,
  items,
  onChange,
}: {
  title: string;
  placeholder: string;
  items: string[];
  onChange: (next: string[]) => void;
}) {
  const [draft, setDraft] = useState("");

  function addItem() {
    const val = draft.trim().toLowerCase();
    if (!val || items.some((x) => x.toLowerCase() === val)) return;
    onChange([...items, val]);
    setDraft("");
  }

  return (
    <div className="border-b border-white/[0.06] pb-5">
      <div className="flex items-center justify-between">
        <h3 className="text-xs font-medium tracking-wider text-[#EDEFF2] uppercase">
          {title}
        </h3>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            addItem();
          }}
          className="flex items-center gap-2"
        >
          <input
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
            placeholder={placeholder}
            className="w-40 rounded border border-white/10 bg-[#121418] px-2.5 py-1 text-xs text-[#EDEFF2] placeholder-[#7B8290]/60 focus:border-[#E5A93C] focus:outline-none"
          />
          <button
            type="submit"
            className="rounded border border-white/10 bg-[#191C22] px-2.5 py-1 text-xs text-[#EDEFF2] transition hover:bg-white/10"
          >
            Add
          </button>
        </form>
      </div>
      <div className="mt-3 flex flex-wrap gap-1.5">
        {items.map((item) => (
          <button
            key={item}
            onClick={() => onChange(items.filter((x) => x !== item))}
            title="Click to remove"
            className="font-mono-num group flex items-center gap-1.5 rounded border border-white/[0.07] bg-[#121418] px-2.5 py-1 text-[11.5px] text-[#A8B0BE] transition hover:border-[#E05252]/40 hover:text-[#EDEFF2]"
          >
            <span>{item}</span>
            <span className="text-[#7B8290] group-hover:text-[#E05252]">×</span>
          </button>
        ))}
      </div>
    </div>
  );
}

function SettingsView({
  jeeDate,
  setJeeDate,
  goalMinutes,
  setGoalMinutes,
  warningSecs,
  setWarningSecs,
  strictYt,
  setStrictYt,
  alwaysGuard,
  setAlwaysGuard,
  onSave,
}: {
  jeeDate: string;
  setJeeDate: (v: string) => void;
  goalMinutes: number;
  setGoalMinutes: (v: number) => void;
  warningSecs: number;
  setWarningSecs: (v: number) => void;
  strictYt: boolean;
  setStrictYt: (v: boolean) => void;
  alwaysGuard: boolean;
  setAlwaysGuard: (v: boolean) => void;
  onSave: () => void;
}) {
  return (
    <div className="mx-auto max-w-xl divide-y divide-white/[0.06]">
      <div className="flex items-center justify-between py-4">
        <div>
          <div className="text-xs font-medium text-[#EDEFF2]">
            JEE attempt date
          </div>
          <div className="mt-0.5 text-[11.5px] text-[#7B8290]">
            Format YYYY-MM-DD
          </div>
        </div>
        <input
          value={jeeDate}
          onChange={(e) => setJeeDate(e.target.value)}
          className="font-mono-num w-32 rounded border border-white/10 bg-[#121418] px-2.5 py-1.5 text-right text-xs text-[#EDEFF2] focus:border-[#E5A93C] focus:outline-none"
        />
      </div>

      <div className="flex items-center justify-between py-4">
        <div>
          <div className="text-xs font-medium text-[#EDEFF2]">
            Daily study target
          </div>
          <div className="mt-0.5 text-[11.5px] text-[#7B8290]">
            Target focus minutes per day
          </div>
        </div>
        <div className="flex items-center gap-3">
          <input
            type="range"
            min={120}
            max={720}
            step={15}
            value={goalMinutes}
            onChange={(e) => setGoalMinutes(Number(e.target.value))}
            className="w-32"
          />
          <span className="font-mono-num w-14 text-right text-xs text-[#EDEFF2]">
            {goalMinutes}m
          </span>
        </div>
      </div>

      <div className="flex items-center justify-between py-4">
        <div>
          <div className="text-xs font-medium text-[#EDEFF2]">
            Warning countdown
          </div>
          <div className="mt-0.5 text-[11.5px] text-[#7B8290]">
            Seconds before auto-closing games or tabs
          </div>
        </div>
        <div className="flex items-center gap-3">
          <input
            type="range"
            min={5}
            max={30}
            step={1}
            value={warningSecs}
            onChange={(e) => setWarningSecs(Number(e.target.value))}
            className="w-32"
          />
          <span className="font-mono-num w-14 text-right text-xs text-[#EDEFF2]">
            {warningSecs}s
          </span>
        </div>
      </div>

      <ToggleRow
        title="Strict JEE YouTube mode"
        desc="Warn on unverified videos with an Allow lecture once option"
        checked={strictYt}
        onChange={setStrictYt}
      />

      <ToggleRow
        title="Always guard"
        desc="Enforce blocklist even when no focus block is running"
        checked={alwaysGuard}
        onChange={setAlwaysGuard}
      />

      <div className="flex items-center justify-between pt-5">
        <span className="text-[11.5px] text-[#7B8290]">
          Closing the window hides to the system tray.
        </span>
        <button
          onClick={onSave}
          className="rounded-lg bg-[#EDEFF2] px-4 py-2 text-xs font-semibold text-[#0A0B0D] transition hover:bg-white"
        >
          Save settings
        </button>
      </div>
    </div>
  );
}

function ToggleRow({
  title,
  desc,
  checked,
  onChange,
}: {
  title: string;
  desc: string;
  checked: boolean;
  onChange: (v: boolean) => void;
}) {
  return (
    <div className="flex items-center justify-between py-4">
      <div>
        <div className="text-xs font-medium text-[#EDEFF2]">{title}</div>
        <div className="mt-0.5 text-[11.5px] text-[#7B8290]">{desc}</div>
      </div>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        onClick={() => onChange(!checked)}
        className={`relative h-5 w-9 rounded-full transition-colors ${
          checked ? "bg-[#E5A93C]" : "bg-white/10"
        }`}
      >
        <span
          className={`absolute top-0.5 left-0.5 h-4 w-4 rounded-full bg-[#0A0B0D] transition-transform ${
            checked ? "translate-x-4" : "translate-x-0"
          }`}
        />
      </button>
    </div>
  );
}

function MiniCornerTimer({
  state,
  selectedSubject,
  selectedMinutes,
  onUnpin,
  onStartIdle,
}: {
  state: UiStateSnapshot;
  selectedSubject: string;
  selectedMinutes: number;
  onUnpin: () => void;
  onStartIdle: () => void;
}) {
  const session = state.active_session;
  const brk = state.active_break;

  let label = "READY";
  let dotColor = "bg-[#7B8290]";
  let barColor = "bg-white/20";
  let clock = formatClock(selectedMinutes * 60);
  let pct = 0;

  if (session) {
    label = session.subject_label.toUpperCase();
    dotColor = "bg-[#E5A93C]";
    barColor = "bg-[#E5A93C]";
    clock = formatClock(session.remaining_seconds);
    pct = Math.max(0, Math.min(100, session.progress_ratio * 100));
  } else if (brk) {
    label = "BREAK";
    dotColor = "bg-emerald-400";
    barColor = "bg-emerald-400";
    clock = formatClock(brk.remaining_seconds);
    pct = Math.max(
      0,
      Math.min(
        100,
        (1 - brk.remaining_seconds / Math.max(1, brk.duration_minutes * 60)) * 100
      )
    );
  } else {
    const subj = SUBJECTS.find((s) => s.key === selectedSubject);
    if (subj) label = subj.label.toUpperCase();
  }

  return (
    <div
      data-tauri-drag-region
      className="relative flex h-full w-full flex-col justify-between border border-white/[0.1] bg-[#0A0B0D] px-3.5 py-2.5 text-[#EDEFF2]"
    >
      <div
        data-tauri-drag-region
        className="flex items-center justify-between"
      >
        <div data-tauri-drag-region className="flex items-center gap-1.5">
          <span className={`h-1.5 w-1.5 rounded-full ${dotColor}`} />
          <span
            data-tauri-drag-region
            className="text-[10px] font-medium tracking-[0.16em] text-[#7B8290]"
          >
            {label}
          </span>
        </div>

        <button
          onClick={onUnpin}
          title="Expand window"
          className="flex h-5 w-5 items-center justify-center rounded text-[#7B8290] transition hover:bg-white/[0.08] hover:text-[#EDEFF2]"
        >
          <svg width="11" height="11" viewBox="0 0 12 12" fill="none">
            <path
              d="M7 2H10V5M10 2L6.5 5.5M5 10H2V7M2 10L5.5 6.5"
              stroke="currentColor"
              strokeWidth="1.2"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
          </svg>
        </button>
      </div>

      <div
        data-tauri-drag-region
        className="flex items-baseline justify-between"
      >
        <span
          data-tauri-drag-region
          className="font-mono-num text-[28px] leading-none font-light tracking-[-0.04em] text-[#EDEFF2]"
        >
          {clock}
        </span>

        {!session && !brk && (
          <button
            onClick={onStartIdle}
            className="rounded bg-[#EDEFF2] px-2 py-0.5 text-[10.5px] font-semibold text-[#0A0B0D] transition hover:bg-white"
          >
            Start
          </button>
        )}
      </div>

      <div className="absolute right-0 bottom-0 left-0 h-[2px] bg-white/[0.06]">
        <div
          className={`h-full transition-[width] duration-500 ${barColor}`}
          style={{ width: `${pct}%` }}
        />
      </div>
    </div>
  );
}
