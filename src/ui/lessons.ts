// The jobs the user taught by showing them (src-tauri/src/teach.rs), for the launcher and Settings.
import { invoke } from '@tauri-apps/api/core';

export type Lesson = { id: string; name: string; steps: string[] };
export const lessons = () => invoke<[boolean, Lesson[]] | null>('teach_list').then(r => r?.[1] ?? [], () => [] as Lesson[]);
