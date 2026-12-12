import { lang } from '../ui/bridge';
import { NAMES, WORDS } from '../i18n/launcher/wmcmds';

/** Window-management commands (ids match wm.rs), with their names in both languages and extra search words. */
export const WM = Object.keys(NAMES.en).map(id => ({ id, title: NAMES[lang()][id as keyof typeof NAMES.en], words: `${NAMES.tr[id as keyof typeof NAMES.tr]} ${WORDS[id]} ${NAMES.en[id as keyof typeof NAMES.en]} window` }));
