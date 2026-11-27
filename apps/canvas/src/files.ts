import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type { Project } from "./project";

export function errorText(error: unknown): string {
  if (typeof error === "string") {
    return error;
  }
  if (error && typeof error === "object" && "message" in error) {
    return String((error as { message: unknown }).message);
  }
  return String(error);
}

export function readProjectFile(path: string): Promise<unknown> {
  return invoke("read_project_file", { path });
}

export function writeProjectFile(path: string, project: Project): Promise<void> {
  return invoke("write_project_file", { path, project });
}

export function projectFileStamp(path: string): Promise<string> {
  return invoke("project_file_stamp", { path });
}

export function defaultProjectPath(): Promise<string> {
  return invoke("default_project_path");
}

export async function pickProjectFile(): Promise<string | null> {
  const picked = await open({
    multiple: false,
    filters: [{ name: "建模项目", extensions: ["json"] }],
  });
  return typeof picked === "string" ? picked : null;
}
