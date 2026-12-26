"use client";

import { Button } from "@modalia/ui";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { FileArchive, FolderOpen } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { toast } from "@/components/toaster";
import { openModsFolder, splitError } from "@/lib/engine";
import { installArchive } from "@/lib/installs";

const ARCHIVES = ["zip", "7z", "rar"];
/** Thunderstore games also take a lone plugin, the player's own build. */
const WITH_PLUGINS = [...ARCHIVES, "dll"];

function installAll(appId: number, paths: string[], plugins: boolean) {
	const extensions = plugins ? WITH_PLUGINS : ARCHIVES;
	const files = paths.filter((p) => extensions.some((e) => p.toLowerCase().endsWith(`.${e}`)));
	if (files.length < paths.length) {
		toast({
			title: plugins ? "Only .zip, .7z, .rar and .dll files can be installed" : "Only .zip, .7z and .rar files can be installed",
			tone: "error",
		});
	}
	for (const path of files) {
		installArchive(appId, path).catch((e: unknown) => {
			const { message, details } = splitError(e);
			toast({ title: message, details: details ?? undefined, tone: "error" });
		});
	}
}

/**
 * Picks mod files already on the computer: archives downloaded by hand, or
 * with `plugins`, the player's own plugin. Added again under the same name,
 * a file updates its mod.
 */
export function AddFileButton({
	appId,
	plugins = false,
	variant = "outline",
}: {
	appId: number;
	plugins?: boolean;
	variant?: "outline" | "secondary";
}) {
	const pick = async () => {
		const paths = await open({
			multiple: true,
			title: "Pick your mod's file",
			filters: [{ name: plugins ? "Mods and plugins" : "Mod archives", extensions: plugins ? WITH_PLUGINS : ARCHIVES }],
		});
		if (paths) installAll(appId, paths, plugins);
	};

	return (
		<Button size="sm" variant={variant} leftIcon={<FileArchive className="size-3.5" />} onClick={() => void pick()}>
			Add from file
		</Button>
	);
}

/** Opens the game's mods folder in the file explorer. */
export function OpenFolderButton({ appId }: { appId: number }) {
	const openFolder = () =>
		openModsFolder(appId).catch((e: unknown) => {
			const { message, details } = splitError(e);
			toast({ title: message, details: details ?? undefined, tone: "error" });
		});
	return (
		<Button size="sm" variant="outline" leftIcon={<FolderOpen className="size-3.5" />} onClick={() => void openFolder()}>
			Open folder
		</Button>
	);
}

/** Files dropped on the window install in this game. Is one being dragged over it? */
export function useFileDrop(appId: number, active: boolean, plugins: boolean, onDrop: () => void): boolean {
	const [dragging, setDragging] = useState(false);
	const dropped = useRef(onDrop);
	dropped.current = onDrop;

	useEffect(() => {
		if (!active || !isTauri()) return;
		let stop: (() => void) | undefined;
		let gone = false;
		void getCurrentWebview()
			.onDragDropEvent(({ payload }) => {
				if (payload.type === "over") return;
				setDragging(payload.type === "enter");
				if (payload.type === "drop") {
					installAll(appId, payload.paths, plugins);
					dropped.current();
				}
			})
			.then((unlisten) => {
				if (gone) unlisten();
				else stop = unlisten;
			});
		return () => {
			gone = true;
			stop?.();
			setDragging(false);
		};
	}, [appId, active, plugins]);

	return dragging;
}
