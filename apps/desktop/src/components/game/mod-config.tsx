"use client";

import {
	Button,
	SearchField,
	Select,
	SelectContent,
	SelectItem,
	SelectTrigger,
	SelectValue,
	Skeleton,
	Switch,
	cn,
} from "@modalia/ui";
import { FileCog, RotateCcw, SearchX } from "lucide-react";
import { useCallback, useEffect, useState } from "react";

import { Notice } from "@/components/notice";
import {
	type ConfigFile,
	type ConfigSetting,
	type ModConfig,
	type SteamGame,
	configLabel,
	modConfigs,
	readModConfig,
	setModConfig,
	splitError,
} from "@/lib/engine";
import { useGameStatus } from "@/lib/game-status";

const FIELD =
	"h-9 w-full rounded-md border border-line-strong bg-surface-strong px-3 text-sm text-fg outline-none transition-colors focus:border-white/30 focus:ring-2 focus:ring-white/20 disabled:cursor-not-allowed disabled:opacity-50";

type Failure = { message: string; details: string | null };

// Each game keeps the file it was left on until the app closes.
const lastFiles = new Map<number, string>();

/** Config tab of a BepInEx game: the settings files its mods write. */
export function ModConfigs({ game }: { game: SteamGame }) {
	const appId = game.appId;
	// `undefined`: loading.
	const [files, setFiles] = useState<ConfigFile[] | Failure | undefined>(undefined);
	const [picked, setPicked] = useState<string | null>(lastFiles.get(appId) ?? null);
	const [text, setText] = useState("");
	const running = useGameStatus(appId)?.running ?? false;

	const load = useCallback(() => {
		modConfigs(appId).then(setFiles, (error: unknown) => setFiles(splitError(error)));
	}, [appId]);

	// Read again when the game closes: it may have written new files.
	useEffect(() => {
		if (!running) load();
	}, [load, running]);

	if (files === undefined) {
		return (
			<div className="flex max-w-6xl gap-6">
				<div className="w-72 shrink-0 space-y-2">
					{[0, 1, 2, 3].map((i) => (
						<Skeleton key={i} className="h-12 rounded-lg" />
					))}
				</div>
				<Skeleton className="h-96 flex-1 rounded-xl" />
			</div>
		);
	}

	if (!Array.isArray(files)) {
		return (
			<div className="glass max-w-xl">
				<Notice
					icon={<FileCog className="size-5 text-fg-muted" />}
					title="Couldn't read the mods' settings"
					details={files.details ?? undefined}
					action={
						<Button size="sm" variant="secondary" onClick={load}>
							Try again
						</Button>
					}
				>
					{files.message}
				</Notice>
			</div>
		);
	}

	if (files.length === 0) {
		return (
			<div className="glass max-w-xl">
				<Notice
					icon={<FileCog className="size-5 text-fg-muted" />}
					title="No settings yet"
					action={
						<Button size="sm" variant="secondary" onClick={load}>
							Check again
						</Button>
					}
				>
					Most mods write their settings file the first time the game runs with them. Play once with your mods, then
					come back here.
				</Notice>
			</div>
		);
	}

	const words = text.toLowerCase().split(/\s+/).filter(Boolean);
	const shown = files.filter((f) => words.every((w) => `${configLabel(f)} ${f.name}`.toLowerCase().includes(w)));
	const current = files.find((f) => f.name === picked) ?? files[0];
	const pick = (name: string) => {
		lastFiles.set(appId, name);
		setPicked(name);
	};

	return (
		<div className="flex max-w-6xl items-start gap-6">
			<div className="sticky top-20 w-72 shrink-0">
				<SearchField
					value={text}
					onChange={(e) => setText(e.target.value)}
					placeholder="Search settings files"
					aria-label="Search settings files"
					className="h-10"
				/>
				<ul className="mt-3 max-h-[calc(100dvh-11rem)] space-y-0.5 overflow-y-auto pb-2">
					{shown.map((file, i) => (
						<li key={file.name} className="animate-row-in" style={{ animationDelay: `${Math.min(i, 10) * 30}ms` }}>
							<button
								type="button"
								onClick={() => pick(file.name)}
								aria-current={file.name === current?.name}
								className={cn(
									"w-full rounded-lg px-3 py-2 text-left transition-colors",
									file.name === current?.name ? "bg-surface-hover" : "hover:bg-surface",
								)}
							>
								<span className="block truncate pb-0.5 text-sm text-fg">{configLabel(file)}</span>
								<span className="block truncate font-tight text-[11px] text-fg-faint">
									{file.version ? `v${file.version} · ${file.name}` : file.name}
								</span>
							</button>
						</li>
					))}
					{shown.length === 0 && <li className="px-3 py-2 text-xs text-fg-subtle">No file matches “{text}”.</li>}
				</ul>
			</div>
			<div className="min-w-0 flex-1">
				{running && (
					<p className="mb-4 rounded-lg border border-warning/20 bg-warning/10 px-4 py-3 text-sm text-warning">
						Close {game.name} to change these settings: the game writes its own values while it runs.
					</p>
				)}
				{current && <ConfigEditor key={current.name} appId={appId} file={current} locked={running} />}
			</div>
		</div>
	);
}

function ConfigEditor({ appId, file, locked }: { appId: number; file: ConfigFile; locked: boolean }) {
	const [config, setConfig] = useState<ModConfig | Failure | undefined>(undefined);

	const load = useCallback(() => {
		readModConfig(appId, file.name).then(setConfig, (error: unknown) => setConfig(splitError(error)));
	}, [appId, file.name]);

	// Read again when the game closes, like the list.
	useEffect(() => {
		if (!locked) load();
	}, [load, locked]);

	if (config === undefined) return <Skeleton className="h-96 rounded-xl" />;

	if (!("sections" in config)) {
		return (
			<div className="glass">
				<Notice
					icon={<FileCog className="size-5 text-fg-muted" />}
					title={`Couldn't open ${configLabel(file)}`}
					details={config.details ?? undefined}
					action={
						<Button size="sm" variant="secondary" onClick={load}>
							Try again
						</Button>
					}
				>
					{config.message}
				</Notice>
			</div>
		);
	}

	const written = (section: string, setting: ConfigSetting) =>
		setConfig({
			...config,
			sections: config.sections.map((s) =>
				s.name === section ? { ...s, settings: s.settings.map((x) => (x.key === setting.key ? setting : x)) } : s,
			),
		});

	return (
		<div className="rounded-xl border border-line bg-surface">
			<header className="border-b border-line px-5 py-4">
				<h2 className="truncate pb-0.5 text-lg font-semibold tracking-tight">{configLabel(file)}</h2>
				<p className="font-tight text-xs text-fg-faint">BepInEx/config/{file.name}</p>
			</header>
			{config.sections.length === 0 ? (
				<Notice icon={<SearchX className="size-5 text-fg-muted" />} title="Nothing to set">
					This file has no setting Unalia can read.
				</Notice>
			) : (
				config.sections.map((section) => (
					<section key={section.name} className="px-5 py-4">
						<h3 className="text-[11px] font-medium tracking-wide text-fg-subtle uppercase">{section.name}</h3>
						<div className="mt-2 divide-y divide-line">
							{section.settings.map((setting) => (
								<SettingRow
									key={setting.key}
									setting={setting}
									locked={locked}
									save={(value) =>
										setModConfig(appId, file.name, section.name, setting.key, value).then((saved) =>
											written(section.name, saved),
										)
									}
								/>
							))}
						</div>
					</section>
				))
			)}
		</div>
	);
}

/** Same value for the plugin: case and spaces between flags don't count. */
function same(a: string, b: string) {
	const plain = (v: string) => v.toLowerCase().replace(/\s+/g, "");
	return plain(a) === plain(b);
}

/** A value as the player reads it: on and off for a switch. */
function shown(setting: ConfigSetting, value: string) {
	if (setting.kind.type === "toggle") return value.toLowerCase() === "true" ? "on" : "off";
	return value || "empty";
}

function SettingRow({
	setting,
	locked,
	save,
}: {
	setting: ConfigSetting;
	locked: boolean;
	save: (value: string) => Promise<void>;
}) {
	const [busy, setBusy] = useState(false);
	const [error, setError] = useState<string | null>(null);

	const change = (value: string) => {
		if (same(value, setting.value)) return;
		setBusy(true);
		setError(null);
		save(value)
			.catch((e: unknown) => setError(splitError(e).message))
			.finally(() => setBusy(false));
	};

	const changed = setting.default !== null && !same(setting.default, setting.value);
	const disabled = locked || busy;

	return (
		<div className="flex gap-6 py-3.5">
			<div className="min-w-0 flex-1">
				<p className="text-sm font-medium break-words text-fg">{setting.key}</p>
				{setting.description && (
					<p className="mt-0.5 text-xs leading-relaxed whitespace-pre-line text-fg-subtle">{setting.description}</p>
				)}
				{error && <p className="mt-1.5 text-xs text-danger">{error}</p>}
			</div>
			<div className="flex w-72 shrink-0 flex-col items-end gap-1.5">
				<Field setting={setting} disabled={disabled} onChange={change} />
				{changed && (
					<button
						type="button"
						disabled={disabled}
						onClick={() => change(setting.default ?? "")}
						title={`Default: ${shown(setting, setting.default ?? "")}`}
						className="flex items-center gap-1 text-[11px] text-fg-subtle transition-colors hover:text-fg disabled:pointer-events-none disabled:opacity-50"
					>
						<RotateCcw className="size-3 shrink-0" />
						Back to default
					</button>
				)}
			</div>
		</div>
	);
}

function Field({
	setting,
	disabled,
	onChange,
}: {
	setting: ConfigSetting;
	disabled: boolean;
	onChange: (value: string) => void;
}) {
	const { kind, value, key } = setting;
	switch (kind.type) {
		case "toggle":
			return (
				<Switch
					checked={value.toLowerCase() === "true"}
					label={key}
					disabled={disabled}
					onChange={(on) => onChange(on ? "true" : "false")}
				/>
			);
		case "choice":
			if (kind.several) {
				const on = value.split(",").map((v) => v.trim());
				const flip = (v: string) =>
					onChange(kind.values.filter((x) => (x === v ? !on.includes(x) : on.includes(x))).join(", "));
				return (
					<div className="flex flex-wrap justify-end gap-1.5">
						{kind.values.map((v) => (
							<button
								key={v}
								type="button"
								disabled={disabled}
								aria-pressed={on.includes(v)}
								onClick={() => flip(v)}
								className={cn(
									"rounded-md border px-2 py-0.5 font-tight text-xs transition-colors disabled:cursor-not-allowed disabled:opacity-50",
									on.includes(v)
										? "border-accent/20 bg-accent/10 text-accent"
										: "border-line text-fg-subtle hover:border-line-strong hover:text-fg-muted",
								)}
							>
								{v}
							</button>
						))}
					</div>
				);
			}
			return (
				<Select value={value} onValueChange={onChange} disabled={disabled} className="w-full">
					<SelectTrigger className="h-9 text-sm">
						<SelectValue />
					</SelectTrigger>
					<SelectContent>
						{kind.values.map((v) => (
							<SelectItem key={v} value={v} className="text-sm">
								{v}
							</SelectItem>
						))}
					</SelectContent>
				</Select>
			);
		case "number":
			return (
				<div className="w-full">
					<TextField value={value} label={key} disabled={disabled} numeric onCommit={onChange} />
					{(kind.min !== null || kind.max !== null) && (
						<p className="mt-1 text-right font-tight text-[11px] text-fg-faint">
							{kind.min !== null && kind.max !== null
								? `${kind.min} to ${kind.max}`
								: kind.min !== null
									? `${kind.min} or more`
									: `${kind.max} or less`}
						</p>
					)}
				</div>
			);
		case "text":
			return <TextField value={value} label={key} disabled={disabled} onCommit={onChange} />;
	}
}

/** Saved on Enter or when leaving the field; Escape puts the value back. */
function TextField({
	value,
	label,
	disabled,
	numeric = false,
	onCommit,
}: {
	value: string;
	label: string;
	disabled: boolean;
	numeric?: boolean;
	onCommit: (value: string) => void;
}) {
	const [draft, setDraft] = useState(value);
	useEffect(() => setDraft(value), [value]);
	return (
		<input
			value={draft}
			aria-label={label}
			disabled={disabled}
			inputMode={numeric ? "decimal" : undefined}
			spellCheck={false}
			onChange={(e) => setDraft(e.target.value)}
			onBlur={() => onCommit(draft)}
			onKeyDown={(e) => {
				if (e.key === "Enter") e.currentTarget.blur();
				if (e.key === "Escape") {
					setDraft(value);
					// Blur after the reset: nothing to save.
					requestAnimationFrame(() => (e.target as HTMLInputElement).blur());
				}
			}}
			className={cn(FIELD, numeric && "text-right font-tight")}
		/>
	);
}
