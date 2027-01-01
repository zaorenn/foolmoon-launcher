// A beat that goes on while the window is out of sight; a page's own timers slow down to one a second there.
setInterval(() => postMessage(0), 1000 / 24);
