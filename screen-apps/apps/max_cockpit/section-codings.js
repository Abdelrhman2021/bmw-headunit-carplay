'use strict';
/*
 * Coding list section of MAX Cockpit (our own code; Node 8 on the head unit): pick a BMW or MINI model, see the
 * changes owners code most, which module each is in and what to know. Offline: the list ships with the
 * app (codings.json, from our coding list pages). It never talks to the car's modules.
 */

var MODEL_ROWS = 12;
var CHANGE_ROWS = 17;

function loadData(log) {
    try {
        var fs = require('fs');
        var path = require('path');
        var here = path.join(__dirname, 'codings.json');
        var file = fs.existsSync(here) ? here : path.join(__dirname, 'data', 'codings.json');
        var data = JSON.parse(fs.readFileSync(file, 'utf8'));
        return (data && Array.isArray(data.models)) ? data.models : [];
    } catch (e) {
        log.error('codings.json', e);
        return [];
    }
}

function start(ui) {
    var models = loadData(ui.log);
    var current = null;
    var steps = [];

    // the model buttons: one per model in the list, the rest hidden
    for (var m = 1; m <= MODEL_ROWS; m++) {
        var model = models[m - 1];
        steps.push(model ? ui.caption('model' + m, model.name) : ui.visible('model' + m, false));
        (function (index) {
            ui.onClick('model' + index, function () { return openModel(models[index - 1]); });
        })(m);
    }
    for (var c = 1; c <= CHANGE_ROWS; c++) {
        (function (index) {
            ui.onClick('change' + index, function () { return openChange(current && current.changes[index - 1]); });
        })(c);
    }

    function openModel(model) {
        if (!model) return Promise.resolve();
        current = model;
        var work = [ui.text('listModel', model.name)];
        for (var i = 1; i <= CHANGE_ROWS; i++) {
            var change = model.changes[i - 1];
            if (change) work.push(ui.caption('change' + i, change.name), ui.visible('change' + i, true));
            else work.push(ui.visible('change' + i, false));
        }
        ui.log.info('model ' + model.id);
        return Promise.all(work).then(function () { return ui.open('LIST'); });
    }

    function openChange(change) {
        if (!change) return Promise.resolve();
        var work = [
            ui.text('chName', change.name),
            ui.text('chModule', change.module || '-'),
            change.note ? ui.text('chNote', change.note) : Promise.resolve(),
            ui.visible('chNote', !!change.note),
        ];
        return Promise.all(work).then(function () { return ui.open('CHANGE'); });
    }

    if (!models.length) ui.log.error('no models in codings.json');
    return Promise.all(steps);
}

module.exports = { start: start };
