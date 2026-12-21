'use strict';
/*
 * Coding checklist section of the E-Sys MAX app (our own code; Node 8 on the head unit): the steps to take at the car before
 * coding with E-Sys MAX. Tap a step to tick it (tap again to untick); the count shows how many are done, and a line
 * says when the car is ready. Offline, no data file. The ticks live while the app runs; Start again clears them.
 */

var STEPS = 8;
var MARK = 'OK';

function start(ui) {
    var done = [];
    for (var i = 0; i < STEPS; i++) done.push(false);

    function count() { return done.filter(Boolean).length; }

    function refresh() {
        var n = count();
        var work = [ui.text('progress', n + ' / ' + STEPS), ui.visible('ready', n === STEPS)];
        for (var s = 1; s <= STEPS; s++) work.push(ui.text('step' + s, done[s - 1] ? MARK : ''));
        return Promise.all(work);
    }

    for (var s = 1; s <= STEPS; s++) {
        (function (index) {
            ui.onClick('step' + index, function () {
                done[index - 1] = !done[index - 1];
                return refresh();
            });
        })(s);
    }
    ui.onClick('restart', function () {
        for (var k = 0; k < STEPS; k++) done[k] = false;
        ui.log.info('checklist cleared');
        return refresh();
    });
    return refresh();
}

module.exports = { start: start };
