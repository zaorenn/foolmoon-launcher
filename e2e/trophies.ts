/** Achievements as the app tells them: some earned, one secret one not found. */
const goal = (id: string, group: string, icon: string, n: number, steps: number[], name: string, how: string, go: string) => ({ id, group, icon, steps, n, at: steps.filter(s => n >= s).map(() => 1_790_000_000), name, how, go });
export const TROPHIES = {
  off: false, silent: false, points: 185, phase: 2, phases: [0, 40, 120, 260, 480, 800, 1300, 2000],
  names: ['New moon', 'Crescent', 'First quarter', 'Gibbous', 'Full moon', 'Supermoon', 'Blood moon', 'Eclipse'], new: ['clip.2'], maker: false,
  months: { '2026-12': { days: 23, launch: 412, clip: 96, shot: 38, moon: 57, focus: 640, get: 21, say: 44, owl: 6 }, '2027-01': { days: 1, launch: 3 } },
  goals: [
    goal('days', 'start', 'moon', 41, [2, 30, 365], 'Fellow traveller', 'Use FoolMoon on different days', ''),
    goal('tour', 'start', 'bulb', 0, [1, 4, 8], 'Curious', 'Watch one of the short tours in the guide to its end', 'guide'),
    goal('launch', 'start', 'search', 2600, [10, 250, 2500], 'Speed of light', 'Press the Start key, type an app’s first letters, press Enter', 'launcher'),
    goal('clip', 'hands', 'clip', 130, [5, 100, 1000], 'Memory box', 'Paste something older from the clipboard history', 'keys'),
    goal('shot', 'hands', 'crop', 2, [3, 100, 1000], 'In frame', 'Take a picture of a part of the screen', 'keys'),
    goal('lock', 'safe', 'lock', 1, [1], 'Two locks', 'Add a second step to your account', 'account'),
    { ...goal('owl', 'secret', 'moon', 0, [1, 10, 50], 'Night owl', '', ''), how: '' },
  ],
  earned: [['ink', 'frost', 1], ['edge', 'tide', 1], ['effect', 'moons', 2], ['edge', 'phases', 2], ['ink', 'ember', 2], ['cover', 'tide', 2], ['ink', 'shine', 3], ['edge', 'comet', 3], ['effect', 'lanterns', 4], ['cover', 'nebula', 4], ['ink', 'aurora', 4], ['edge', 'constellation', 5], ['effect', 'stardust', 5], ['cover', 'eclipse', 6], ['edge', 'eclipse', 6], ['ink', 'eclipse', 7]].map(([kind, id, phase]) => ({ kind, id, phase, open: (phase as number) <= 2 })),
};
