/** A video or a sound file that can be searched inside (src-tauri/src/inside.rs). */
export const isFilm = (name: string) => /\.(mp4|mov|m4v|mkv|webm|avi|wmv|3gp|mts|mp3|m4a|aac|wav|flac|wma|ogg|opus)$/i.test(name);
