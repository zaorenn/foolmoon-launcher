// Edge tells Windows about every page it opens, hidden or not, so that Alt+Tab can show it, and Windows Explorer never lets go of it: a
// window and two icons stayed behind for every test, and after some 2400 of them Explorer was full (10,000 drawing objects) and froze.
// The switch takes the place of Playwright's own, so what that one turns off is here as well.
const OFF = ['msWindowTabManagerPublic', 'AvoidUnnecessaryBeforeUnloadCheckSync', 'DestroyProfileOnBrowserClose', 'HttpsUpgrades', 'HttpsFirstBalancedModeAutoEnable',
  'LensOverlay', 'MediaRouter', 'PaintHolding', 'ThirdPartyStoragePartitioning', 'AvoidCorsURLLoaderRestartOnRedirect', 'TcpPortRandomizationWin', 'OptimizationHints',
  'NetworkTimeServiceQuerying', 'AimEnabled', 'PreconnectToSearch', 'msForceBrowserSignIn', 'msEdgeUpdateLaunchServicesPreferredVersion'];
export const QUIET = `--disable-features=${OFF.join(',')}`;
